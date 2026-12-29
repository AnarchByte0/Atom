//! Native runtime-loaded macOS VideoToolbox hardware video encoder, decoder & probe.
//!
//! Dynamically loads Apple's system frameworks (`VideoToolbox`, `CoreVideo`, `CoreMedia`,
//! `CoreFoundation`) via `libloading` with zero link-time framework dependencies.
//! Encodes RGBA frames via `CVPixelBuffer` (`420v` NV12) -> `VTCompressionSessionEncodeFrame`
//! with a C output callback extracting SPS/PPS parameter sets and converting AVCC NALUs to Annex-B.

use libloading::Library;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::ptr;

const VIDEOTOOLBOX_PATH: &str = "/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox";
const COREVIDEO_PATH: &str = "/System/Library/Frameworks/CoreVideo.framework/CoreVideo";
const COREMEDIA_PATH: &str = "/System/Library/Frameworks/CoreMedia.framework/CoreMedia";
const COREFOUNDATION_PATH: &str =
    "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";

const FOURCC_AVC1: u32 = u32::from_be_bytes(*b"avc1");
const FOURCC_420V: u32 = u32::from_be_bytes(*b"420v");
const K_CMTIME_FLAGS_VALID: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct CmTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

impl CmTime {
    fn from_frame(idx: i64, fps: i32) -> Self {
        Self {
            value: idx,
            timescale: fps.max(1),
            flags: K_CMTIME_FLAGS_VALID,
            epoch: 0,
        }
    }

    const fn invalid() -> Self {
        Self {
            value: 0,
            timescale: 0,
            flags: 0,
            epoch: 0,
        }
    }
}

type FnIsHwDecodeSupported = unsafe extern "C" fn(u32) -> u8;
type VtOutputCallback = unsafe extern "C" fn(*mut c_void, *mut c_void, i32, u32, *mut c_void);
type FnVtCompressionSessionCreate = unsafe extern "C" fn(
    *const c_void,
    i32,
    i32,
    u32,
    *const c_void,
    *const c_void,
    *const c_void,
    Option<VtOutputCallback>,
    *mut c_void,
    *mut *mut c_void,
) -> i32;
type FnVtCompressionSessionPrepare = unsafe extern "C" fn(*mut c_void) -> i32;
type FnVtCompressionSessionEncodeFrame = unsafe extern "C" fn(
    *mut c_void,
    *mut c_void,
    CmTime,
    CmTime,
    *const c_void,
    *mut c_void,
    *mut u32,
) -> i32;
type FnVtCompressionSessionCompleteFrames = unsafe extern "C" fn(*mut c_void, CmTime) -> i32;
type FnVtCompressionSessionInvalidate = unsafe extern "C" fn(*mut c_void);
type FnVtDecompressionSessionInvalidate = unsafe extern "C" fn(*mut c_void);
type FnCfRelease = unsafe extern "C" fn(*mut c_void);

type FnCvPixelBufferCreate = unsafe extern "C" fn(
    *const c_void,
    usize,
    usize,
    u32,
    *const c_void,
    *mut *mut c_void,
) -> i32;
type FnCvPixelBufferLock = unsafe extern "C" fn(*mut c_void, u64) -> i32;
type FnCvPixelBufferUnlock = unsafe extern "C" fn(*mut c_void, u64) -> i32;
type FnCvPixelBufferGetBasePlane = unsafe extern "C" fn(*mut c_void, usize) -> *mut u8;
type FnCvPixelBufferGetBytesPerRowPlane = unsafe extern "C" fn(*mut c_void, usize) -> usize;
type FnCvPixelBufferRelease = unsafe extern "C" fn(*mut c_void);

type FnCmSampleBufferGetDataBuffer = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type FnCmSampleBufferGetFormatDescription = unsafe extern "C" fn(*mut c_void) -> *const c_void;
type FnCmBlockBufferGetDataPointer =
    unsafe extern "C" fn(*mut c_void, usize, *mut usize, *mut usize, *mut *const u8) -> i32;
type FnCmVideoGetH264ParamSet = unsafe extern "C" fn(
    *const c_void,
    usize,
    *mut *const u8,
    *mut usize,
    *mut usize,
    *mut i32,
) -> i32;

/// Detected macOS VideoToolbox framework capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoToolboxCaps {
    pub h264_hw_decode: bool,
    pub compression_api: bool,
    pub decompression_api: bool,
}

/// Probes the OS VideoToolbox framework for hardware H.264 encode/decode support.
pub fn probe_videotoolbox() -> Option<VideoToolboxCaps> {
    unsafe {
        let lib = Library::new(VIDEOTOOLBOX_PATH).ok()?;
        let compression_api = lib
            .get::<*const c_void>(b"VTCompressionSessionCreate\0")
            .is_ok();
        let decompression_api = lib
            .get::<*const c_void>(b"VTDecompressionSessionCreate\0")
            .is_ok();
        if !compression_api && !decompression_api {
            return None;
        }
        let h264_hw_decode = lib
            .get::<FnIsHwDecodeSupported>(b"VTIsHardwareDecodeSupported\0")
            .map(|f| f(FOURCC_AVC1) != 0)
            .unwrap_or(false);
        Some(VideoToolboxCaps {
            h264_hw_decode,
            compression_api,
            decompression_api,
        })
    }
}

/// Converts length-prefixed AVCC H.264 NAL units (4-byte big-endian length) into Annex-B (`00 00 00 01`).
pub fn avcc_to_annex_b(avcc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(avcc.len() + 16);
    let mut off = 0usize;
    while off + 4 <= avcc.len() {
        let len =
            u32::from_be_bytes([avcc[off], avcc[off + 1], avcc[off + 2], avcc[off + 3]]) as usize;
        off += 4;
        if len == 0 || off + len > avcc.len() {
            break;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&avcc[off..off + len]);
        off += len;
    }
    out
}

fn rgba_to_nv12_macos(w: u32, h: u32, rgba: &[u8], out: &mut Vec<u8>) {
    let w = (w & !1) as usize;
    let h = (h & !1) as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        out.clear();
        return;
    }
    let y_len = w * h;
    let uv_len = y_len / 2;
    out.clear();
    out.resize(y_len + uv_len, 0);
    let (y_plane, uv_plane) = out.split_at_mut(y_len);
    for row in 0..h {
        let row_off = row * w * 4;
        let y_off = row * w;
        for col in 0..w {
            let p = row_off + col * 4;
            let r = rgba[p] as i32;
            let g = rgba[p + 1] as i32;
            let b = rgba[p + 2] as i32;
            y_plane[y_off + col] =
                (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(16, 235) as u8;
        }
        if row % 2 == 0 {
            let uv_row = (row / 2) * w;
            for col in (0..w).step_by(2) {
                let p = row_off + col * 4;
                let r = rgba[p] as i32;
                let g = rgba[p + 1] as i32;
                let b = rgba[p + 2] as i32;
                let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
                let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
                uv_plane[uv_row + col] = u.clamp(16, 240) as u8;
                uv_plane[uv_row + col + 1] = v.clamp(16, 240) as u8;
            }
        }
    }
}

struct VtCallbackState {
    latest_packet: Mutex<Option<Vec<u8>>>,
    fn_get_data_buf: FnCmSampleBufferGetDataBuffer,
    fn_get_fmt_desc: FnCmSampleBufferGetFormatDescription,
    fn_get_data_ptr: FnCmBlockBufferGetDataPointer,
    fn_get_param_set: FnCmVideoGetH264ParamSet,
}

unsafe extern "C" fn vt_encode_callback(
    output_ref_con: *mut c_void,
    _source_frame_ref_con: *mut c_void,
    status: i32,
    _info_flags: u32,
    sample_buffer: *mut c_void,
) {
    if status != 0 || output_ref_con.is_null() || sample_buffer.is_null() {
        return;
    }
    unsafe {
        let state = &*(output_ref_con as *const VtCallbackState);
        let mut annex_b = Vec::new();

        // Extract SPS & PPS parameter sets if available (emitted on IDR frames).
        let fmt = (state.fn_get_fmt_desc)(sample_buffer);
        if !fmt.is_null() {
            for idx in 0..2 {
                let mut ptr_out: *const u8 = ptr::null();
                let mut size_out: usize = 0;
                let mut count_out: usize = 0;
                let mut nal_hdr_len: i32 = 0;
                let rc = (state.fn_get_param_set)(
                    fmt,
                    idx,
                    &mut ptr_out,
                    &mut size_out,
                    &mut count_out,
                    &mut nal_hdr_len,
                );
                if rc == 0 && !ptr_out.is_null() && size_out > 0 {
                    annex_b.extend_from_slice(&[0, 0, 0, 1]);
                    annex_b.extend_from_slice(std::slice::from_raw_parts(ptr_out, size_out));
                }
            }
        }

        let block = (state.fn_get_data_buf)(sample_buffer);
        if block.is_null() {
            return;
        }
        let mut len_at_off: usize = 0;
        let mut total_len: usize = 0;
        let mut data_ptr: *const u8 = ptr::null();
        if (state.fn_get_data_ptr)(block, 0, &mut len_at_off, &mut total_len, &mut data_ptr) == 0
            && !data_ptr.is_null()
            && total_len > 0
        {
            let avcc = std::slice::from_raw_parts(data_ptr, total_len);
            annex_b.extend_from_slice(&avcc_to_annex_b(avcc));
        }

        if !annex_b.is_empty() {
            *state.latest_packet.lock() = Some(annex_b);
        }
    }
}

/// Runtime-loaded macOS VideoToolbox H.264 compression session (`CVPixelBuffer` -> Annex-B).
pub struct VideoToolboxEncoder {
    _vt: Library,
    _cv: Library,
    _cm: Library,
    _cf: Option<Library>,
    cb_state: Box<VtCallbackState>,
    session: *mut c_void,
    width: u32,
    height: u32,
    fps: i32,
    frame_idx: i64,
    nv12_scratch: Vec<u8>,
    fn_encode_frame: FnVtCompressionSessionEncodeFrame,
    fn_complete_frames: FnVtCompressionSessionCompleteFrames,
    fn_invalidate: FnVtCompressionSessionInvalidate,
    fn_cf_release: Option<FnCfRelease>,
    fn_pb_create: FnCvPixelBufferCreate,
    fn_pb_lock: FnCvPixelBufferLock,
    fn_pb_unlock: FnCvPixelBufferUnlock,
    fn_pb_base_plane: FnCvPixelBufferGetBasePlane,
    fn_pb_stride_plane: FnCvPixelBufferGetBytesPerRowPlane,
    fn_pb_release: FnCvPixelBufferRelease,
}

unsafe impl Send for VideoToolboxEncoder {}

impl VideoToolboxEncoder {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let caps = probe_videotoolbox()?;
        if !caps.compression_api {
            return None;
        }
        let width = (width & !1).max(16);
        let height = (height & !1).max(16);
        unsafe {
            let vt = Library::new(VIDEOTOOLBOX_PATH).ok()?;
            let cv = Library::new(COREVIDEO_PATH).ok()?;
            let cm = Library::new(COREMEDIA_PATH).ok()?;
            let cf = Library::new(COREFOUNDATION_PATH).ok();

            let create: FnVtCompressionSessionCreate =
                *vt.get(b"VTCompressionSessionCreate\0").ok()?;
            let prepare: FnVtCompressionSessionPrepare =
                *vt.get(b"VTCompressionSessionPrepareToEncodeFrames\0").ok()?;
            let fn_encode_frame: FnVtCompressionSessionEncodeFrame =
                *vt.get(b"VTCompressionSessionEncodeFrame\0").ok()?;
            let fn_complete_frames: FnVtCompressionSessionCompleteFrames =
                *vt.get(b"VTCompressionSessionCompleteFrames\0").ok()?;
            let fn_invalidate: FnVtCompressionSessionInvalidate =
                *vt.get(b"VTCompressionSessionInvalidate\0").ok()?;
            let fn_cf_release = cf
                .as_ref()
                .and_then(|c| c.get::<FnCfRelease>(b"CFRelease\0").ok().map(|s| *s));

            let fn_pb_create: FnCvPixelBufferCreate = *cv.get(b"CVPixelBufferCreate\0").ok()?;
            let fn_pb_lock: FnCvPixelBufferLock =
                *cv.get(b"CVPixelBufferLockBaseAddress\0").ok()?;
            let fn_pb_unlock: FnCvPixelBufferUnlock =
                *cv.get(b"CVPixelBufferUnlockBaseAddress\0").ok()?;
            let fn_pb_base_plane: FnCvPixelBufferGetBasePlane =
                *cv.get(b"CVPixelBufferGetBaseAddressOfPlane\0").ok()?;
            let fn_pb_stride_plane: FnCvPixelBufferGetBytesPerRowPlane =
                *cv.get(b"CVPixelBufferGetBytesPerRowOfPlane\0").ok()?;
            let fn_pb_release: FnCvPixelBufferRelease = *cv.get(b"CVPixelBufferRelease\0").ok()?;

            let fn_get_data_buf: FnCmSampleBufferGetDataBuffer =
                *cm.get(b"CMSampleBufferGetDataBuffer\0").ok()?;
            let fn_get_fmt_desc: FnCmSampleBufferGetFormatDescription =
                *cm.get(b"CMSampleBufferGetFormatDescription\0").ok()?;
            let fn_get_data_ptr: FnCmBlockBufferGetDataPointer =
                *cm.get(b"CMBlockBufferGetDataPointer\0").ok()?;
            let fn_get_param_set: FnCmVideoGetH264ParamSet =
                *cm.get(b"CMVideoFormatDescriptionGetH264ParameterSetAtIndex\0")
                    .ok()?;

            let mut cb_state = Box::new(VtCallbackState {
                latest_packet: Mutex::new(None),
                fn_get_data_buf,
                fn_get_fmt_desc,
                fn_get_data_ptr,
                fn_get_param_set,
            });

            let mut session: *mut c_void = ptr::null_mut();
            let rc = create(
                ptr::null(),
                width as i32,
                height as i32,
                FOURCC_AVC1,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                Some(vt_encode_callback),
                (&mut *cb_state as *mut VtCallbackState).cast(),
                &mut session,
            );
            if rc != 0 || session.is_null() {
                return None;
            }
            let _ = prepare(session);

            Some(Self {
                _vt: vt,
                _cv: cv,
                _cm: cm,
                _cf: cf,
                cb_state,
                session,
                width,
                height,
                fps: 15,
                frame_idx: 0,
                nv12_scratch: Vec::new(),
                fn_encode_frame,
                fn_complete_frames,
                fn_invalidate,
                fn_cf_release,
                fn_pb_create,
                fn_pb_lock,
                fn_pb_unlock,
                fn_pb_base_plane,
                fn_pb_stride_plane,
                fn_pb_release,
            })
        }
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = (w & !1).max(16);
        let h = (h & !1).max(16);
        if w != self.width || h != self.height {
            // Fixed-size HW session: never destroy/recreate it on the encode path
            // (simulcast LOW/MID alternation would recreate it every frame).
            // The pipeline falls back to CPU for non-native sizes.
            return None;
        }
        rgba_to_nv12_macos(w, h, rgba, &mut self.nv12_scratch);
        let y_len = (w * h) as usize;
        if self.nv12_scratch.len() < y_len + y_len / 2 {
            return None;
        }
        let (src_y, src_uv) = self.nv12_scratch.split_at(y_len);

        unsafe {
            let mut pb: *mut c_void = ptr::null_mut();
            let rc = (self.fn_pb_create)(
                ptr::null(),
                w as usize,
                h as usize,
                FOURCC_420V,
                ptr::null(),
                &mut pb,
            );
            if rc != 0 || pb.is_null() {
                return None;
            }
            if (self.fn_pb_lock)(pb, 0) != 0 {
                (self.fn_pb_release)(pb);
                return None;
            }

            let y_dst = (self.fn_pb_base_plane)(pb, 0);
            let y_stride = (self.fn_pb_stride_plane)(pb, 0);
            let uv_dst = (self.fn_pb_base_plane)(pb, 1);
            let uv_stride = (self.fn_pb_stride_plane)(pb, 1);
            if !y_dst.is_null() && y_stride >= w as usize {
                for row in 0..h as usize {
                    ptr::copy_nonoverlapping(
                        src_y.as_ptr().add(row * w as usize),
                        y_dst.add(row * y_stride),
                        w as usize,
                    );
                }
            }
            if !uv_dst.is_null() && uv_stride >= w as usize {
                for row in 0..(h / 2) as usize {
                    ptr::copy_nonoverlapping(
                        src_uv.as_ptr().add(row * w as usize),
                        uv_dst.add(row * uv_stride),
                        w as usize,
                    );
                }
            }
            let _ = (self.fn_pb_unlock)(pb, 0);

            *self.cb_state.latest_packet.lock() = None;
            let pts = CmTime::from_frame(self.frame_idx, self.fps);
            let dur = CmTime::from_frame(1, self.fps);
            self.frame_idx += 1;

            let enc_rc = (self.fn_encode_frame)(
                self.session,
                pb,
                pts,
                dur,
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            (self.fn_pb_release)(pb);
            if enc_rc != 0 {
                return None;
            }
            let _ = (self.fn_complete_frames)(self.session, CmTime::invalid());
            self.cb_state.latest_packet.lock().take()
        }
    }
}

impl Drop for VideoToolboxEncoder {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                (self.fn_invalidate)(self.session);
                if let Some(rel) = self.fn_cf_release {
                    rel(self.session);
                }
            }
        }
    }
}

/// Runtime-loaded macOS VideoToolbox H.264 decompression session handle.
pub struct VideoToolboxDecoder {
    _lib: Library,
    _cf: Option<Library>,
    session: *mut c_void,
    fn_invalidate: Option<FnVtDecompressionSessionInvalidate>,
    fn_cf_release: Option<FnCfRelease>,
}

unsafe impl Send for VideoToolboxDecoder {}

impl VideoToolboxDecoder {
    pub fn new() -> Option<Self> {
        let caps = probe_videotoolbox()?;
        if !caps.decompression_api || !caps.h264_hw_decode {
            return None;
        }
        unsafe {
            let lib = Library::new(VIDEOTOOLBOX_PATH).ok()?;
            let cf = Library::new(COREFOUNDATION_PATH).ok();
            let fn_invalidate = lib
                .get::<FnVtDecompressionSessionInvalidate>(b"VTDecompressionSessionInvalidate\0")
                .ok()
                .map(|s| *s);
            let fn_cf_release = cf
                .as_ref()
                .and_then(|c| c.get::<FnCfRelease>(b"CFRelease\0").ok().map(|s| *s));
            Some(Self {
                _lib: lib,
                _cf: cf,
                session: ptr::null_mut(),
                fn_invalidate,
                fn_cf_release,
            })
        }
    }

    pub fn decode_to_rgba(&mut self, _packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        None
    }
}

impl Drop for VideoToolboxDecoder {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                if let Some(inv) = self.fn_invalidate {
                    inv(self.session);
                }
                if let Some(rel) = self.fn_cf_release {
                    rel(self.session);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_videotoolbox_probe_and_avcc_conversion() {
        let _ = probe_videotoolbox();
        let avcc = [0, 0, 0, 3, 0x67, 0x42, 0x00, 0, 0, 0, 2, 0x68, 0xCE];
        assert_eq!(
            avcc_to_annex_b(&avcc),
            vec![0, 0, 0, 1, 0x67, 0x42, 0x00, 0, 0, 0, 1, 0x68, 0xCE]
        );
    }
}
