//! Native runtime-loaded Intel QSV / oneVPL hardware H.264 encoder.
//!
//! Dynamically loads OS-installed Intel oneVPL / Media SDK runtimes
//! (`libvpl.dll`, `libmfx64-gen.dll`, `libmfxhw64.dll`) via `libloading` with zero
//! bundled proprietary DLLs and zero link-time SDK dependencies.
//! Falls back cleanly to `None` when the Intel runtime or hardware adapter is absent.

use crate::mf_hw::rgba_to_nv12;
use libloading::Library;
use std::ffi::c_void;
use std::ptr;

const MFX_ERR_NONE: i32 = 0;
const MFX_ERR_MORE_DATA: i32 = -10;
const MFX_WRN_IN_EXECUTION: i32 = 2;
const MFX_CODEC_AVC: u32 = u32::from_le_bytes(*b"AVC ");
const MFX_FOURCC_NV12: u32 = u32::from_le_bytes(*b"NV12");
const MFX_IOPATTERN_IN_SYSTEM_MEMORY: u16 = 0x20;
const MFX_RATECONTROL_CBR: u16 = 1;
const MFX_TARGETUSAGE_BEST_SPEED: u16 = 7;

#[repr(C)]
#[derive(Clone, Copy)]
struct MfxFrameInfo {
    reserved: [u32; 4],
    channel_id: u16,
    bit_depth_luma: u16,
    bit_depth_chroma: u16,
    shift: u16,
    frame_id: [u16; 3],
    fourcc: u32,
    width: u16,
    height: u16,
    crop_x: u16,
    crop_y: u16,
    crop_w: u16,
    crop_h: u16,
    buffer_size: u32,
    reserved5: u32,
    frame_rate_ext_n: u32,
    frame_rate_ext_d: u32,
    reserved3: u16,
    aspect_ratio_w: u16,
    aspect_ratio_h: u16,
    pic_struct: u16,
    chroma_format: u16,
    reserved2: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MfxInfoMfx {
    reserved: [u32; 7],
    low_power: u16,
    brc_param_multiplier: u16,
    frame_info: MfxFrameInfo,
    codec_id: u32,
    codec_profile: u16,
    codec_level: u16,
    num_thread: u16,
    target_usage: u16,
    gop_pic_size: u16,
    gop_ref_dist: u16,
    gop_opt_flag: u16,
    idr_interval: u16,
    rate_control_method: u16,
    initial_delay_in_kb: u16,
    qpi: u16,
    buffer_size_in_kb: u16,
    target_kbps: u16,
    qpp: u16,
    max_kbps: u16,
    qpb: u16,
    num_slice: u16,
    num_ref_frame: u16,
    encoded_order: u16,
    reserved2: [u16; 16],
}

#[repr(C)]
struct MfxVideoParam {
    alloc_id: u32,
    reserved: [u32; 2],
    reserved3: u16,
    async_depth: u16,
    mfx: MfxInfoMfx,
    protected: u16,
    io_pattern: u16,
    ext_param: *mut *mut c_void,
    num_ext_param: u16,
    reserved2: u16,
}

#[repr(C)]
struct MfxFrameData {
    ext_param: *mut *mut c_void,
    num_ext_param: u16,
    reserved: [u16; 9],
    mem_type: u16,
    pitch_high: u16,
    time_stamp: u64,
    frame_order: u32,
    locked: u16,
    pitch_low: u16,
    y: *mut u8,
    uv: *mut u8,
    v: *mut u8,
    a: *mut u8,
    mem_id: *mut c_void,
    corrupted: u16,
    data_flag: u16,
}

#[repr(C)]
struct MfxFrameSurface1 {
    reserved: [u32; 4],
    info: MfxFrameInfo,
    data: MfxFrameData,
}

#[repr(C)]
struct MfxBitstream {
    reserved: [u32; 6],
    decode_time_stamp: i64,
    time_stamp: u64,
    data: *mut u8,
    data_offset: u32,
    data_length: u32,
    max_length: u32,
    pic_struct: u16,
    frame_type: u16,
    data_flag: u16,
    reserved2: u16,
}

type FnMfxLoad = unsafe extern "C" fn() -> *mut c_void;
type FnMfxUnload = unsafe extern "C" fn(*mut c_void);
type FnMfxCreateSession = unsafe extern "C" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type FnMfxClose = unsafe extern "C" fn(*mut c_void) -> i32;
type FnMfxEncodeInit = unsafe extern "C" fn(*mut c_void, *mut MfxVideoParam) -> i32;
type FnMfxEncodeClose = unsafe extern "C" fn(*mut c_void) -> i32;
type FnMfxEncodeFrameAsync = unsafe extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut MfxFrameSurface1,
    *mut MfxBitstream,
    *mut *mut c_void,
) -> i32;
type FnMfxSyncOperation = unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> i32;

/// Live hardware H.264 encoder powered by OS-installed Intel oneVPL / QSV runtimes.
pub struct QsvHardwareEncoder {
    _lib: Library,
    loader: *mut c_void,
    session: *mut c_void,
    runtime_name: &'static str,
    width: u32,
    height: u32,
    fps: u32,
    nv12_scratch: Vec<u8>,
    bs_buf: Vec<u8>,
    fn_unload: Option<FnMfxUnload>,
    fn_close: FnMfxClose,
    fn_encode_close: FnMfxEncodeClose,
    fn_encode_frame: FnMfxEncodeFrameAsync,
    fn_sync: FnMfxSyncOperation,
}

unsafe impl Send for QsvHardwareEncoder {}

impl QsvHardwareEncoder {
    pub fn new(width: u32, height: u32, fps: u32, bitrate: u32) -> Option<Self> {
        const CANDIDATES: &[&str] = &["libvpl.dll", "libmfx64-gen.dll", "libmfxhw64.dll"];
        let width = (width & !1).max(16);
        let height = (height & !1).max(16);
        let fps = fps.max(1);
        let bitrate_kbps = (bitrate / 1000).clamp(64, u16::MAX as u32) as u16;

        for name in CANDIDATES {
            unsafe {
                let Ok(lib) = Library::new(*name) else {
                    continue;
                };
                let (Ok(load), Ok(create_session), Ok(close), Ok(enc_init), Ok(enc_close), Ok(enc_frame), Ok(sync)) = (
                    lib.get::<FnMfxLoad>(b"MFXLoad\0"),
                    lib.get::<FnMfxCreateSession>(b"MFXCreateSession\0"),
                    lib.get::<FnMfxClose>(b"MFXClose\0"),
                    lib.get::<FnMfxEncodeInit>(b"MFXVideoENCODE_Init\0"),
                    lib.get::<FnMfxEncodeClose>(b"MFXVideoENCODE_Close\0"),
                    lib.get::<FnMfxEncodeFrameAsync>(b"MFXVideoENCODE_EncodeFrameAsync\0"),
                    lib.get::<FnMfxSyncOperation>(b"MFXVideoCORE_SyncOperation\0"),
                ) else {
                    continue;
                };
                let fn_unload = lib.get::<FnMfxUnload>(b"MFXUnload\0").ok().map(|s| *s);
                let fn_close = *close;
                let fn_encode_close = *enc_close;
                let fn_encode_frame = *enc_frame;
                let fn_sync = *sync;

                let loader = load();
                if loader.is_null() {
                    continue;
                }
                let mut session: *mut c_void = ptr::null_mut();
                if create_session(loader, 0, &mut session) != MFX_ERR_NONE || session.is_null() {
                    if let Some(u) = fn_unload {
                        u(loader);
                    }
                    continue;
                }

                let aligned_w = ((width + 15) & !15) as u16;
                let aligned_h = ((height + 15) & !15) as u16;
                let info = MfxFrameInfo {
                    reserved: [0; 4],
                    channel_id: 0,
                    bit_depth_luma: 8,
                    bit_depth_chroma: 8,
                    shift: 0,
                    frame_id: [0; 3],
                    fourcc: MFX_FOURCC_NV12,
                    width: aligned_w,
                    height: aligned_h,
                    crop_x: 0,
                    crop_y: 0,
                    crop_w: width as u16,
                    crop_h: height as u16,
                    buffer_size: 0,
                    reserved5: 0,
                    frame_rate_ext_n: fps,
                    frame_rate_ext_d: 1,
                    reserved3: 0,
                    aspect_ratio_w: 1,
                    aspect_ratio_h: 1,
                    pic_struct: 1,
                    chroma_format: 1,
                    reserved2: 0,
                };
                let mut param = MfxVideoParam {
                    alloc_id: 0,
                    reserved: [0; 2],
                    reserved3: 0,
                    async_depth: 1,
                    mfx: MfxInfoMfx {
                        reserved: [0; 7],
                        low_power: 0,
                        brc_param_multiplier: 0,
                        frame_info: info,
                        codec_id: MFX_CODEC_AVC,
                        codec_profile: 66,
                        codec_level: 31,
                        num_thread: 0,
                        target_usage: MFX_TARGETUSAGE_BEST_SPEED,
                        gop_pic_size: (fps * 2) as u16,
                        gop_ref_dist: 1,
                        gop_opt_flag: 0,
                        idr_interval: 0,
                        rate_control_method: MFX_RATECONTROL_CBR,
                        initial_delay_in_kb: 0,
                        qpi: 0,
                        buffer_size_in_kb: bitrate_kbps / 2,
                        target_kbps: bitrate_kbps,
                        qpp: 0,
                        max_kbps: bitrate_kbps,
                        qpb: 0,
                        num_slice: 0,
                        num_ref_frame: 1,
                        encoded_order: 0,
                        reserved2: [0; 16],
                    },
                    protected: 0,
                    io_pattern: MFX_IOPATTERN_IN_SYSTEM_MEMORY,
                    ext_param: ptr::null_mut(),
                    num_ext_param: 0,
                    reserved2: 0,
                };
                let irc = enc_init(session, &mut param);
                if irc < 0 {
                    let _ = fn_close(session);
                    if let Some(u) = fn_unload {
                        u(loader);
                    }
                    continue;
                }

                return Some(Self {
                    _lib: lib,
                    loader,
                    session,
                    runtime_name: *name,
                    width,
                    height,
                    fps,
                    nv12_scratch: Vec::new(),
                    bs_buf: vec![0u8; 512 * 1024],
                    fn_unload,
                    fn_close,
                    fn_encode_close,
                    fn_encode_frame,
                    fn_sync,
                });
            }
        }
        None
    }

    pub fn runtime_name(&self) -> &'static str {
        self.runtime_name
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = w & !1;
        let h = h & !1;
        if w != self.width || h != self.height {
            // Fixed-size HW session: never destroy/recreate it on the encode path
            // (simulcast LOW/MID alternation would recreate it every frame).
            // The pipeline falls back to CPU for non-native sizes.
            return None;
        }
        rgba_to_nv12(w, h, rgba, &mut self.nv12_scratch);
        let y_len = (w * h) as usize;
        if self.nv12_scratch.len() < y_len + (w * h / 2) as usize {
            return None;
        }
        let aligned_w = ((w + 15) & !15) as u16;
        let aligned_h = ((h + 15) & !15) as u16;
        let (y_plane, uv_plane) = self.nv12_scratch.split_at_mut(y_len);

        let mut surface = MfxFrameSurface1 {
            reserved: [0; 4],
            info: MfxFrameInfo {
                reserved: [0; 4],
                channel_id: 0,
                bit_depth_luma: 8,
                bit_depth_chroma: 8,
                shift: 0,
                frame_id: [0; 3],
                fourcc: MFX_FOURCC_NV12,
                width: aligned_w,
                height: aligned_h,
                crop_x: 0,
                crop_y: 0,
                crop_w: w as u16,
                crop_h: h as u16,
                buffer_size: 0,
                reserved5: 0,
                frame_rate_ext_n: self.fps,
                frame_rate_ext_d: 1,
                reserved3: 0,
                aspect_ratio_w: 1,
                aspect_ratio_h: 1,
                pic_struct: 1,
                chroma_format: 1,
                reserved2: 0,
            },
            data: MfxFrameData {
                ext_param: ptr::null_mut(),
                num_ext_param: 0,
                reserved: [0; 9],
                mem_type: 0,
                pitch_high: 0,
                time_stamp: 0,
                frame_order: 0,
                locked: 0,
                pitch_low: w as u16,
                y: y_plane.as_mut_ptr(),
                uv: uv_plane.as_mut_ptr(),
                v: ptr::null_mut(),
                a: ptr::null_mut(),
                mem_id: ptr::null_mut(),
                corrupted: 0,
                data_flag: 0,
            },
        };

        let mut bs = MfxBitstream {
            reserved: [0; 6],
            decode_time_stamp: 0,
            time_stamp: 0,
            data: self.bs_buf.as_mut_ptr(),
            data_offset: 0,
            data_length: 0,
            max_length: self.bs_buf.len() as u32,
            pic_struct: 0,
            frame_type: 0,
            data_flag: 0,
            reserved2: 0,
        };

        unsafe {
            let mut syncp: *mut c_void = ptr::null_mut();
            let rc = (self.fn_encode_frame)(
                self.session,
                ptr::null_mut(),
                &mut surface,
                &mut bs,
                &mut syncp,
            );
            if rc == MFX_ERR_MORE_DATA || (rc < 0 && rc != MFX_WRN_IN_EXECUTION) {
                return None;
            }
            if !syncp.is_null() {
                let _ = (self.fn_sync)(self.session, syncp, 100);
            }
            if bs.data_length == 0 {
                return None;
            }
            let start = bs.data_offset as usize;
            let end = (start + bs.data_length as usize).min(self.bs_buf.len());
            Some(self.bs_buf[start..end].to_vec())
        }
    }
}

impl Drop for QsvHardwareEncoder {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                let _ = (self.fn_encode_close)(self.session);
                let _ = (self.fn_close)(self.session);
            }
            if !self.loader.is_null()
                && let Some(u) = self.fn_unload
            {
                u(self.loader);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qsv_hw_probe_and_init_does_not_panic() {
        let enc = QsvHardwareEncoder::new(192, 144, 15, 240_000);
        eprintln!(
            "[qsv_hw] Intel QSV/oneVPL available: {:?}",
            enc.as_ref().map(|e| e.runtime_name())
        );
    }
}
