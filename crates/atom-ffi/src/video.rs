use crate::status::{AtomStatus, ffi_guard, ffi_guard_ptr, ffi_guard_void};
use atom_video::{
    Av1Decoder, AvLipSync, CameraCapture, CompactYuvCodec, DynamicFpsController,
    InWorldScreenManager, LipSyncAction, OpenH264Codec, VideoCodecPipeline, detect_hw_backend,
    has_hw_av1_encode, list_camera_devices,
};
use std::collections::HashMap;
use std::ptr;
use std::sync::{Mutex, OnceLock};

pub struct CameraHandle {
    cam: CameraCapture,
    fps_ctrl: Mutex<DynamicFpsController>,
    fps_ctrl_low: Mutex<DynamicFpsController>,
    pipeline: Mutex<VideoCodecPipeline>,
    fallback_codec: Mutex<CompactYuvCodec>,
    luma_scratch: Mutex<Vec<u8>>,
    scaled_scratch: Mutex<Vec<u8>>,
}

#[derive(Default)]
struct PeerVideoDecoder {
    h264: OpenH264Codec,
    av1: Av1Decoder,
}

impl PeerVideoDecoder {
    fn decode_to_rgba(&mut self, data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let is_annex_b = data.starts_with(&[0, 0, 0, 1]) || data.starts_with(&[0, 0, 1]);
        if is_annex_b {
            self.h264
                .decode_to_rgba(data)
                .or_else(|| self.av1.decode_to_rgba(data))
        } else {
            self.av1
                .decode_to_rgba(data)
                .or_else(|| self.h264.decode_to_rgba(data))
        }
    }
}

fn peer_video_decoders() -> &'static Mutex<HashMap<u16, PeerVideoDecoder>> {
    static DEC: OnceLock<Mutex<HashMap<u16, PeerVideoDecoder>>> = OnceLock::new();
    DEC.get_or_init(|| Mutex::new(HashMap::new()))
}

fn peer_lipsync_map() -> &'static Mutex<HashMap<u16, AvLipSync>> {
    static LS: OnceLock<Mutex<HashMap<u16, AvLipSync>>> = OnceLock::new();
    LS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn in_world_screens() -> &'static Mutex<InWorldScreenManager> {
    static SCR: OnceLock<Mutex<InWorldScreenManager>> = OnceLock::new();
    SCR.get_or_init(|| Mutex::new(InWorldScreenManager::new()))
}

#[unsafe(no_mangle)]
pub extern "C" fn atom_camera_device_count() -> i32 {
    ffi_guard(|| list_camera_devices().len() as i32)
}

/// Copies the UTF-8 name of camera device `index` into `out_buf`. Returns bytes written or `<0`.
///
/// # Safety
/// `out_buf` must be valid for writes of `out_cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_camera_device_name(
    index: u32,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let list = list_camera_devices();
        let Some(name) = list.get(index as usize) else {
            return AtomStatus::InvalidArg as i32;
        };
        let bytes = name.as_bytes();
        let len = bytes.len().min(out_cap);
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf, len);
        }
        len as i32
    })
}

/// Starts a background webcam capture thread (`camera_idx < 0` selects index 0).
#[unsafe(no_mangle)]
pub extern "C" fn atom_camera_start(
    camera_idx: i32,
    target_w: u32,
    target_h: u32,
) -> *mut CameraHandle {
    ffi_guard_ptr(|| {
        let idx = (camera_idx >= 0).then_some(camera_idx as usize);
        match CameraCapture::start(idx, target_w, target_h) {
            Ok(cam) => Box::into_raw(Box::new(CameraHandle {
                cam,
                fps_ctrl: Mutex::new(DynamicFpsController::new(3, 20, 3.5)),
                fps_ctrl_low: Mutex::new(DynamicFpsController::new(3, 20, 3.5)),
                pipeline: Mutex::new(VideoCodecPipeline::new()),
                fallback_codec: Mutex::new(CompactYuvCodec::new()),
                luma_scratch: Mutex::new(Vec::new()),
                scaled_scratch: Mutex::new(Vec::new()),
            })),
            Err(_) => ptr::null_mut(),
        }
    })
}

/// Enables or disables the circular face-mask alpha vignette on captured frames.
///
/// # Safety
/// `handle` must be a valid pointer returned by `atom_camera_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_camera_set_face_mask(
    handle: *mut CameraHandle,
    enabled: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).cam.set_face_mask(enabled != 0);
        }
        AtomStatus::Ok as i32
    })
}

/// Polls for a newer RGBA8888 webcam frame.
/// Returns `0` if unchanged, bytes written `>0` if a new frame was copied, or `<0` on error.
///
/// # Safety
/// All non-null output pointers must be valid for writes; `out_rgba` must have `out_cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_camera_poll_frame(
    handle: *const CameraHandle,
    last_seq: u64,
    out_w: *mut u32,
    out_h: *mut u32,
    out_seq: *mut u64,
    out_rgba: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null()
            || out_w.is_null()
            || out_h.is_null()
            || out_seq.is_null()
            || out_rgba.is_null()
        {
            return AtomStatus::NullPtr as i32;
        }
        let slice = unsafe { std::slice::from_raw_parts_mut(out_rgba, out_cap) };
        let Some((w, h, seq)) = (unsafe { (*handle).cam.poll_latest_rgba(last_seq, slice) }) else {
            return 0;
        };
        let bytes = (w as usize) * (h as usize) * 4;
        unsafe {
            *out_w = w;
            *out_h = h;
            *out_seq = seq;
        }
        bytes as i32
    })
}

/// Encodes an RGBA8888 frame using `CompactYuvCodec` (YUV420p + RLE), gated by `DynamicFpsController`.
/// Returns `0` if skipped (static frame throttled), bytes written `>0`, or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[allow(clippy::too_many_arguments)]
unsafe fn encode_rgba_with_ctrl(
    handle: *mut CameraHandle,
    fps_ctrl: &Mutex<DynamicFpsController>,
    width: u32,
    height: u32,
    rgba_ptr: *const u8,
    rgba_len: usize,
    now_ms: u64,
    vad_active: u8,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || rgba_ptr.is_null() || out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let rgba = unsafe { std::slice::from_raw_parts(rgba_ptr, rgba_len) };
        let w = width as usize;
        let h = height as usize;
        if rgba.len() < w * h * 4 {
            return AtomStatus::InvalidArg as i32;
        }
        // Fast downsampled luma probe for DynamicFpsController (every 4th pixel, zero-alloc scratch reuse)
        let should_send = unsafe {
            let Ok(mut luma) = (*handle).luma_scratch.lock() else {
                return 0;
            };
            luma.clear();
            let chunks = rgba.as_chunks::<16>().0;
            luma.reserve(chunks.len());
            for px in chunks {
                luma.push(((px[0] as u16 + px[1] as u16 * 2 + px[2] as u16) >> 2) as u8);
            }
            fps_ctrl
                .lock()
                .ok()
                .map(|mut c| c.should_encode(&luma, now_ms, vad_active != 0))
                .unwrap_or(true)
        };
        if !should_send {
            return 0;
        }
        let encoded = unsafe {
            (*handle)
                .pipeline
                .lock()
                .ok()
                .and_then(|mut p| p.encode_rgba(width, height, rgba))
                .or_else(|| {
                    (*handle)
                        .fallback_codec
                        .lock()
                        .ok()
                        .and_then(|mut c| c.encode_rgba(width, height, rgba))
                })
        };
        let Some(bytes) = encoded else {
            return AtomStatus::InvalidArg as i32;
        };
        if bytes.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf, bytes.len());
        }
        bytes.len() as i32
    })
}

/// Encodes an RGBA8888 frame using `CompactYuvCodec` (YUV420p + RLE), gated by `DynamicFpsController`.
/// Returns `0` if skipped (static frame throttled), bytes written `>0`, or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_video_encode_rgba(
    handle: *mut CameraHandle,
    width: u32,
    height: u32,
    rgba_ptr: *const u8,
    rgba_len: usize,
    now_ms: u64,
    vad_active: u8,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    if handle.is_null() {
        return AtomStatus::NullPtr as i32;
    }
    unsafe {
        encode_rgba_with_ctrl(
            handle,
            &(*handle).fps_ctrl,
            width,
            height,
            rgba_ptr,
            rgba_len,
            now_ms,
            vad_active,
            out_buf,
            out_cap,
        )
    }
}

/// Encodes an RGBA8888 frame resized to `(dst_w, dst_h)` using `OpenH264Codec` (or `CompactYuvCodec` fallback),
/// gated by `DynamicFpsController`. Used for demand-driven `LOW` (128x96) / `MID` (192x144) scaling.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn atom_video_encode_scaled_rgba(
    handle: *mut CameraHandle,
    src_w: u32,
    src_h: u32,
    rgba_ptr: *const u8,
    rgba_len: usize,
    dst_w: u32,
    dst_h: u32,
    now_ms: u64,
    vad_active: u8,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || rgba_ptr.is_null() || out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        if dst_w == 0 || dst_h == 0 || dst_w == src_w && dst_h == src_h {
            return unsafe {
                atom_video_encode_rgba(
                    handle, src_w, src_h, rgba_ptr, rgba_len, now_ms, vad_active, out_buf, out_cap,
                )
            };
        }
        let rgba = unsafe { std::slice::from_raw_parts(rgba_ptr, rgba_len) };
        if rgba.len() < (src_w as usize) * (src_h as usize) * 4 {
            return AtomStatus::InvalidArg as i32;
        }
        let scaled_len = (dst_w as usize) * (dst_h as usize) * 4;
        unsafe {
            let Ok(mut scaled) = (*handle).scaled_scratch.lock() else {
                return AtomStatus::InvalidArg as i32;
            };
            if scaled.len() != scaled_len {
                scaled.resize(scaled_len, 0);
            }
            atom_video::resize_rgba_cover(rgba, src_w, src_h, dst_w, dst_h, &mut scaled);
            encode_rgba_with_ctrl(
                handle,
                &(*handle).fps_ctrl_low,
                dst_w,
                dst_h,
                scaled.as_ptr(),
                scaled.len(),
                now_ms,
                vad_active,
                out_buf,
                out_cap,
            )
        }
    })
}

/// Decodes a `CompactYuvCodec` or H.264 packet back into RGBA8888 pixels for a specific sender.
/// Returns bytes written `>0` or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_video_decode_abgr_for_peer(
    sender_id: u16,
    data_ptr: *const u8,
    data_len: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_abgr: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if data_ptr.is_null() || out_w.is_null() || out_h.is_null() || out_abgr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let data = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
        let decoded = if data.first() == Some(&CompactYuvCodec::MAGIC) {
            CompactYuvCodec::decode_to_rgba(data)
        } else {
            peer_video_decoders()
                .lock()
                .ok()
                .and_then(|mut map| map.entry(sender_id).or_default().decode_to_rgba(data))
        };
        let Some((w, h, mut abgr)) = decoded else {
            return AtomStatus::InvalidArg as i32;
        };
        if abgr.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        atom_video::rgba_to_abgr_in_place(&mut abgr);
        unsafe {
            *out_w = w;
            *out_h = h;
            ptr::copy_nonoverlapping(abgr.as_ptr(), out_abgr, abgr.len());
        }
        abgr.len() as i32
    })
}

/// Decodes an incoming video packet using an independent per-sender decoder (prevents DPB corruption
/// when multiple remote players stream H.264 concurrently).
///
/// # Safety
/// All pointers must be non-null and valid for the specified lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_video_decode_rgba_for_peer(
    sender_id: u16,
    data_ptr: *const u8,
    data_len: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_rgba: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if data_ptr.is_null() || out_w.is_null() || out_h.is_null() || out_rgba.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let data = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
        let decoded = if data.first() == Some(&CompactYuvCodec::MAGIC) {
            CompactYuvCodec::decode_to_rgba(data)
        } else {
            peer_video_decoders()
                .lock()
                .ok()
                .and_then(|mut map| map.entry(sender_id).or_default().decode_to_rgba(data))
        };
        let Some((w, h, rgba)) = decoded else {
            return AtomStatus::InvalidArg as i32;
        };
        if rgba.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            *out_w = w;
            *out_h = h;
            ptr::copy_nonoverlapping(rgba.as_ptr(), out_rgba, rgba.len());
        }
        rgba.len() as i32
    })
}

/// Decodes an H.264 frame into raw planar I420/YUV420 bytes (1.5 B/px, for GPU shader upload).
/// Returns bytes written `>0` or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_video_decode_yuv420_for_peer(
    sender_id: u16,
    data_ptr: *const u8,
    data_len: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_yuv: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if data_ptr.is_null() || out_w.is_null() || out_h.is_null() || out_yuv.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let data = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
        let decoded = peer_video_decoders().lock().ok().and_then(|mut map| {
            let dec = map.entry(sender_id).or_default();
            atom_video::VideoCodec::decode_to_i420(&mut dec.h264, data)
        });
        let Some((w, h, yuv)) = decoded else {
            return AtomStatus::InvalidArg as i32;
        };
        if yuv.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            *out_w = w;
            *out_h = h;
            ptr::copy_nonoverlapping(yuv.as_ptr(), out_yuv, yuv.len());
        }
        yuv.len() as i32
    })
}

/// Decodes a `CompactYuvCodec` or H.264 packet back into RGBA8888 pixels (peer 0 fallback).
/// Returns bytes written `>0` or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_video_decode_rgba(
    data_ptr: *const u8,
    data_len: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_rgba: *mut u8,
    out_cap: usize,
) -> i32 {
    unsafe {
        atom_video_decode_rgba_for_peer(0, data_ptr, data_len, out_w, out_h, out_rgba, out_cap)
    }
}

/// Evaluates A/V lip-sync for `peer_id`.
/// Returns `0` (`Display`), `1` (`Hold`), or `-1` (`Drop`).
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_lipsync_check(
    peer_id: u16,
    video_ts_us: u64,
    audio_ts_us: u64,
) -> i32 {
    ffi_guard(|| {
        let Ok(mut map) = peer_lipsync_map().lock() else {
            return 0;
        };
        let sync = map.entry(peer_id).or_default();
        sync.update_audio_ts(audio_ts_us as u32);
        match sync.classify_video_frame(video_ts_us as u32) {
            LipSyncAction::Display => 0,
            LipSyncAction::Hold => 1,
            LipSyncAction::Drop => -1,
        }
    })
}

/// Enables or disables GPU hardware video encoding (`0` = force CPU software OpenH264/CompactYUV).
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_set_hw_encode(enabled: u8) {
    ffi_guard_void(|| {
        atom_video::set_hw_encode_enabled(enabled != 0);
    });
}

/// Sets whether video encoding prefers AV1 (NVENC AV1 GPU -> rav1e CPU) over H.264.
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_set_prefer_av1(enabled: u8) {
    ffi_guard_void(|| {
        atom_video::set_prefer_av1(enabled != 0);
    });
}

/// Sets whether video decoding prefers AV1 (`libdav1d`) before H.264 fallback.
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_set_prefer_av1_decode(enabled: u8) {
    ffi_guard_void(|| {
        atom_video::set_prefer_av1_decode(enabled != 0);
    });
}

/// Returns the detected hardware/software video backend ID (`HwVideoBackend as i32`).
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_hw_backend() -> i32 {
    ffi_guard(|| detect_hw_backend() as i32)
}

/// Returns 1 if this camera sender's hardware encoder was disabled after sustained
/// failures (CPU fallback active), 0 otherwise or for a null handle.
///
/// # Safety
/// handle must be null or a valid pointer returned by atom_camera_start.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_video_hw_disabled(handle: *const CameraHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return 0;
        }
        let pipeline = unsafe { (*handle).pipeline.lock() };
        i32::from(pipeline.map(|p| p.is_hw_disabled()).unwrap_or(false))
    })
}

/// Returns `1` if the active GPU supports hardware AV1 encoding, `0` otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_hw_has_av1_encode() -> i32 {
    ffi_guard(|| if has_hw_av1_encode() { 1 } else { 0 })
}

/// Decodes a video frame into RGBA8888 pixels for an In-World screen keyed by `screen_id`.
/// Returns bytes written `>0` or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_screen_decode_rgba(
    screen_id: u32,
    data_ptr: *const u8,
    data_len: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_rgba: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if data_ptr.is_null() || out_w.is_null() || out_h.is_null() || out_rgba.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let data = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
        let decoded = in_world_screens()
            .lock()
            .ok()
            .and_then(|mut mgr| mgr.decode_screen_rgba(screen_id, data));
        let Some((w, h, rgba)) = decoded else {
            return AtomStatus::InvalidArg as i32;
        };
        if rgba.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            *out_w = w;
            *out_h = h;
            ptr::copy_nonoverlapping(rgba.as_ptr(), out_rgba, rgba.len());
        }
        rgba.len() as i32
    })
}

/// Removes and frees the decoder associated with `screen_id`.
#[unsafe(no_mangle)]
pub extern "C" fn atom_screen_remove(screen_id: u32) -> i32 {
    ffi_guard(|| {
        if let Ok(mut mgr) = in_world_screens().lock() {
            mgr.remove_screen(screen_id);
        }
        AtomStatus::Ok as i32
    })
}

/// Removes and frees the cached H.264 decoder for `sender_id`.
#[unsafe(no_mangle)]
pub extern "C" fn atom_video_remove_decoder(sender_id: u16) -> i32 {
    ffi_guard(|| {
        if let Ok(mut map) = peer_video_decoders().lock() {
            map.remove(&sender_id);
        }
        if let Ok(mut ls) = peer_lipsync_map().lock() {
            ls.remove(&sender_id);
        }
        AtomStatus::Ok as i32
    })
}

/// Forces the next encoded video frame to be a keyframe (IDR).
///
/// # Safety
/// `handle` must be a valid pointer returned by `atom_camera_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_camera_request_keyframe(handle: *mut CameraHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        if let Ok(mut pipeline) = unsafe { (*handle).pipeline.lock() } {
            pipeline.request_keyframe();
        }
        AtomStatus::Ok as i32
    })
}

/// Stops capture and frees the handle.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_camera_start` (called once).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_camera_stop(handle: *mut CameraHandle) {
    ffi_guard_void(|| {
        if handle.is_null() {
            return;
        }
        let _ = unsafe { Box::from_raw(handle) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_peer_h264_decoders_are_independent_and_cleaned_up() {
        let mut enc1 = OpenH264Codec::new();
        let mut enc2 = OpenH264Codec::new();
        if !enc1.is_encoder_available() || !enc2.is_encoder_available() {
            return;
        }
        let (w, h) = (64u32, 64u32);
        let mut frame1 = vec![0u8; (w * h * 4) as usize];
        let mut frame2 = vec![0u8; (w * h * 4) as usize];
        for px in frame1.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[240, 20, 20, 255]);
        }
        for px in frame2.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[20, 240, 20, 255]);
        }
        let bit1 = enc1.encode_rgba(w, h, &frame1).expect("enc1");
        let bit2 = enc2.encode_rgba(w, h, &frame2).expect("enc2");

        let mut out1 = vec![0u8; (w * h * 4) as usize];
        let mut out2 = vec![0u8; (w * h * 4) as usize];
        let (mut ow, mut oh) = (0u32, 0u32);

        let r1 = unsafe {
            atom_video_decode_rgba_for_peer(
                101,
                bit1.as_ptr(),
                bit1.len(),
                &mut ow,
                &mut oh,
                out1.as_mut_ptr(),
                out1.len(),
            )
        };
        assert_eq!(r1, out1.len() as i32);
        assert_eq!((ow, oh), (w, h));
        assert!(out1[0] > out1[1], "peer 101 should be red");

        let r2 = unsafe {
            atom_video_decode_rgba_for_peer(
                102,
                bit2.as_ptr(),
                bit2.len(),
                &mut ow,
                &mut oh,
                out2.as_mut_ptr(),
                out2.len(),
            )
        };
        assert_eq!(r2, out2.len() as i32);
        assert_eq!((ow, oh), (w, h));
        assert!(out2[1] > out2[0], "peer 102 should be green");

        {
            let map = peer_video_decoders().lock().unwrap();
            assert!(map.contains_key(&101));
            assert!(map.contains_key(&102));
        }

        assert_eq!(atom_video_remove_decoder(101), AtomStatus::Ok as i32);
        assert_eq!(atom_video_remove_decoder(102), AtomStatus::Ok as i32);
        let map = peer_video_decoders().lock().unwrap();
        assert!(!map.contains_key(&101));
        assert!(!map.contains_key(&102));
    }

    #[test]
    fn lipsync_ffi_returns_display_hold_drop() {
        assert_eq!(atom_video_lipsync_check(42, 1_020_000, 1_000_000), 0);
        assert_eq!(atom_video_lipsync_check(42, 1_090_000, 1_000_000), 1);
        assert_eq!(atom_video_lipsync_check(42, 900_000, 1_000_000), -1);
        assert_eq!(atom_video_remove_decoder(42), AtomStatus::Ok as i32);
    }

    #[test]
    fn hw_backend_and_in_world_screen_ffi_roundtrip() {
        let backend = atom_video_hw_backend();
        assert!((0..=9).contains(&backend));
        let av1 = atom_video_hw_has_av1_encode();
        assert!(av1 == 0 || av1 == 1);

        let (w, h) = (16u32, 16u32);
        let rgba = vec![128u8; (w * h * 4) as usize];
        let mut enc = CompactYuvCodec::new();
        let pkt = enc.encode_rgba(w, h, &rgba).expect("encode");

        let mut out = vec![0u8; rgba.len()];
        let (mut ow, mut oh) = (0u32, 0u32);
        let n = unsafe {
            atom_screen_decode_rgba(
                9,
                pkt.as_ptr(),
                pkt.len(),
                &mut ow,
                &mut oh,
                out.as_mut_ptr(),
                out.len(),
            )
        };
        assert_eq!(n, out.len() as i32);
        assert_eq!((ow, oh), (w, h));
        assert_eq!(atom_screen_remove(9), AtomStatus::Ok as i32);
    }
}
