use crate::status::{AtomStatus, ffi_guard, ffi_guard_ptr, ffi_guard_void};
use atom_video::{
    CameraCapture, CompactYuvCodec, DynamicFpsController, OpenH264Codec, list_camera_devices,
};
use std::ptr;
use std::sync::{Mutex, OnceLock};

pub struct CameraHandle {
    cam: CameraCapture,
    fps_ctrl: Mutex<DynamicFpsController>,
    h264: Mutex<OpenH264Codec>,
    fallback_codec: Mutex<CompactYuvCodec>,
}

fn shared_h264_decoder() -> &'static Mutex<OpenH264Codec> {
    static DEC: OnceLock<Mutex<OpenH264Codec>> = OnceLock::new();
    DEC.get_or_init(|| Mutex::new(OpenH264Codec::new()))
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
                fps_ctrl: Mutex::new(DynamicFpsController::new(3, 30, 3.5)),
                h264: Mutex::new(OpenH264Codec::new()),
                fallback_codec: Mutex::new(CompactYuvCodec::new()),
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
        // Fast downsampled luma probe for DynamicFpsController (every 4th pixel)
        let luma: Vec<u8> = rgba
            .as_chunks::<16>()
            .0
            .iter()
            .map(|px| ((px[0] as u16 + px[1] as u16 * 2 + px[2] as u16) >> 2) as u8)
            .collect();
        let should_send = unsafe {
            (*handle)
                .fps_ctrl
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
                .h264
                .lock()
                .ok()
                .and_then(|mut c| c.encode_rgba(width, height, rgba))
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

/// Decodes a `CompactYuvCodec` packet back into RGBA8888 pixels.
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
    ffi_guard(|| {
        if data_ptr.is_null() || out_w.is_null() || out_h.is_null() || out_rgba.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let data = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
        let decoded = if data.first() == Some(&CompactYuvCodec::MAGIC) {
            CompactYuvCodec::decode_to_rgba(data)
        } else {
            shared_h264_decoder()
                .lock()
                .ok()
                .and_then(|mut d| d.decode_to_rgba(data))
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
