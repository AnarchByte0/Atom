use crate::status::{AtomStatus, ffi_guard, ffi_guard_ptr, ffi_guard_void};
use atom_compat::{BackendKind, CompatUdpClient};
use std::ptr;
use std::slice;

pub struct CompatClientHandle(CompatUdpClient);

/// Creates a live SVC (`kind=1`) or Plasmo Voice (`kind=2`) UDP compatibility client.
///
/// # Safety
/// `host_ptr` must point to `host_len` UTF-8 bytes; UUID pointers must point to 16 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_create(
    kind: u8,
    host_ptr: *const u8,
    host_len: usize,
    port: u16,
    player_uuid_ptr: *const u8,
    secret_uuid_ptr: *const u8,
) -> *mut CompatClientHandle {
    ffi_guard_ptr(|| {
        if host_ptr.is_null() || player_uuid_ptr.is_null() || secret_uuid_ptr.is_null() {
            return ptr::null_mut();
        }
        let host_bytes = unsafe { slice::from_raw_parts(host_ptr, host_len) };
        let Ok(host) = std::str::from_utf8(host_bytes) else {
            return ptr::null_mut();
        };
        let mut player_uuid = [0u8; 16];
        let mut secret_uuid = [0u8; 16];
        unsafe {
            player_uuid.copy_from_slice(slice::from_raw_parts(player_uuid_ptr, 16));
            secret_uuid.copy_from_slice(slice::from_raw_parts(secret_uuid_ptr, 16));
        }
        let backend_kind = match kind {
            2 => BackendKind::PlasmoCompat,
            _ => BackendKind::SvcCompat,
        };
        match CompatUdpClient::connect(backend_kind, host, port, player_uuid, secret_uuid) {
            Ok(client) => Box::into_raw(Box::new(CompatClientHandle(client))),
            Err(_) => ptr::null_mut(),
        }
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_send_keepalive(handle: *mut CompatClientHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        match unsafe { (*handle).0.send_keepalive() } {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// # Safety
/// `handle` and `payload_ptr` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_send_audio(
    handle: *mut CompatClientHandle,
    whispering: u8,
    payload_ptr: *const u8,
    payload_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || payload_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let payload = unsafe { slice::from_raw_parts(payload_ptr, payload_len) };
        match unsafe { (*handle).0.send_audio(whispering != 0, payload) } {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// Polls an incoming compat voice frame. Returns `0` if none, bytes written `>0`, or `<0` on error.
///
/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_poll_audio(
    handle: *mut CompatClientHandle,
    out_sender_uuid: *mut u8,
    out_buf: *mut u8,
    out_cap: usize,
    out_sequence: *mut i64,
    out_distance: *mut f32,
    out_whispering: *mut u8,
    out_position: *mut f64,
    out_has_position: *mut u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || out_sender_uuid.is_null() || out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let Some(frame) = (unsafe { (*handle).0.poll_audio() }) else {
            return 0;
        };
        if frame.opus_payload.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            ptr::copy_nonoverlapping(frame.sender_uuid.as_ptr(), out_sender_uuid, 16);
            ptr::copy_nonoverlapping(frame.opus_payload.as_ptr(), out_buf, frame.opus_payload.len());
            if !out_sequence.is_null() {
                *out_sequence = frame.sequence as i64;
            }
            if !out_distance.is_null() {
                *out_distance = frame.distance.unwrap_or(-1.0);
            }
            if !out_whispering.is_null() {
                *out_whispering = u8::from(frame.whispering);
            }
            if !out_position.is_null() && !out_has_position.is_null() {
                match frame.position {
                    Some(pos) => {
                        ptr::copy_nonoverlapping(pos.as_ptr(), out_position, 3);
                        *out_has_position = 1;
                    }
                    None => *out_has_position = 0,
                }
            }
        }
        frame.opus_payload.len() as i32
    })
}

/// Returns `1` if the compat UDP session completed authentication, `0` otherwise.
///
/// # Safety
/// `handle` must be a valid pointer returned by `atom_compat_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_is_authenticated(handle: *const CompatClientHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        i32::from(unsafe { (*handle).0.is_authenticated() })
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_compat_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_destroy(handle: *mut CompatClientHandle) {
    ffi_guard_void(|| {
        if handle.is_null() {
            return;
        }
        let _ = unsafe { Box::from_raw(handle) };
    });
}

/// Parses an SVC `voicechat-volumes.properties` buffer and returns the number of valid entries.
///
/// # Safety
/// `ptr` must point to `len` readable UTF-8 bytes when `len > 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_compat_count_svc_volumes(ptr: *const u8, len: usize) -> i32 {
    ffi_guard(|| {
        if len == 0 {
            return 0;
        }
        if ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        let Ok(text) = std::str::from_utf8(bytes) else {
            return AtomStatus::InvalidArg as i32;
        };
        atom_compat::migration::parse_svc_volumes(text).len() as i32
    })
}
