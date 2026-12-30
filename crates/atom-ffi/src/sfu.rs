use crate::status::{AtomStatus, ffi_guard, ffi_guard_ptr, ffi_guard_void};
use atom_protocol::CodecCaps;
use atom_sfu::{SfuConfig, SfuServer};
use std::net::SocketAddr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::slice;
use std::time::Duration;
use tokio::runtime::Runtime;

pub struct SfuHandle {
    runtime: Runtime,
    server: SfuServer,
    local_port: u16,
}

#[unsafe(no_mangle)]
pub extern "C" fn atom_sfu_start(bind_port: u16) -> *mut SfuHandle {
    unsafe { atom_sfu_start_addr(std::ptr::null(), 0, bind_port) }
}

/// Starts the embedded Rust SFU bound to `bind_addr:bind_port` (falling back to `0.0.0.0`
/// if `bind_addr_ptr` is null, empty, or invalid UTF-8 / IP).
///
/// # Safety
/// If `bind_addr_ptr` is non-null, it must point to `bind_addr_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_start_addr(
    bind_addr_ptr: *const u8,
    bind_addr_len: usize,
    bind_port: u16,
) -> *mut SfuHandle {
    ffi_guard_ptr(|| {
        let host = if !bind_addr_ptr.is_null() && bind_addr_len > 0 {
            let raw = unsafe { slice::from_raw_parts(bind_addr_ptr, bind_addr_len) };
            std::str::from_utf8(raw).unwrap_or("0.0.0.0").trim()
        } else {
            "0.0.0.0"
        };
        let host = if host.is_empty() { "0.0.0.0" } else { host };
        let bind_addr: SocketAddr = format!("{host}:{bind_port}")
            .parse()
            .unwrap_or_else(|_| format!("0.0.0.0:{bind_port}").parse().unwrap());
        let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_stack_size(512 * 1024)
            .thread_name("atom-sfu")
            .enable_all()
            .build()
        else {
            return std::ptr::null_mut();
        };
        let cfg = SfuConfig {
            bind_addr,
            coalesce_interval: Duration::from_millis(5),
            ..Default::default()
        };
        let Ok(server) = runtime.block_on(SfuServer::bind(cfg)) else {
            return std::ptr::null_mut();
        };
        let Ok(local_addr) = server.local_addr() else {
            return std::ptr::null_mut();
        };
        let srv_bg = server.clone();
        runtime.spawn(async move {
            srv_bg.run().await;
        });
        Box::into_raw(Box::new(SfuHandle {
            runtime,
            server,
            local_port: local_addr.port(),
        }))
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_sfu_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_set_limits(
    handle: *mut SfuHandle,
    max_speakers: u32,
    max_player_kbps: u32,
    max_server_mbps: u32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .server
                .update_limits(max_speakers as usize, max_player_kbps, max_server_mbps);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_sfu_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_set_peer_muted(
    handle: *mut SfuHandle,
    sender_id: u16,
    muted: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).server.set_peer_muted(sender_id, muted != 0);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_sfu_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_set_peer_group(
    handle: *mut SfuHandle,
    sender_id: u16,
    group_id: u32,
    group_type: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .server
                .set_peer_group(sender_id, group_id, group_type);
        }
        AtomStatus::Ok as i32
    })
}

/// Sets a peer's server-side audio radius override in millimeters
/// (`0` = default client cutoff, `u32::MAX` = server-wide broadcast).
///
/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_sfu_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_set_peer_audio_radius(
    handle: *mut SfuHandle,
    sender_id: u16,
    radius_mm: u32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .server
                .set_peer_audio_radius_mm(sender_id, radius_mm);
        }
        AtomStatus::Ok as i32
    })
}

/// Writes up to `max_ids` non-muted peers that transmitted audio within `window_ms`
/// into `out_ids` and returns the number of entries written.
///
/// # Safety
/// `handle` must be null or valid; if `max_ids > 0`, `out_ids` must be writable for `max_ids` `u16`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_poll_speaking_peers(
    handle: *mut SfuHandle,
    window_ms: u32,
    out_ids: *mut u16,
    max_ids: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() || out_ids.is_null() || max_ids == 0 {
            return 0;
        }
        let speaking = unsafe { (*handle).server.poll_speaking_peers(window_ms as u64) };
        let count = speaking.len().min(max_ids);
        let dst = unsafe { slice::from_raw_parts_mut(out_ids, count) };
        dst.copy_from_slice(&speaking[..count]);
        count as i32
    }))
    .unwrap_or(0)
}

/// # Safety
/// `handle` must be valid; `new_key_ptr` must point to 32 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_rotate_peer_key(
    handle: *mut SfuHandle,
    sender_id: u16,
    new_key_ptr: *const u8,
    new_epoch: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || new_key_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let key_slice = unsafe { slice::from_raw_parts(new_key_ptr, 32) };
        let mut key = [0u8; 32];
        key.copy_from_slice(key_slice);
        unsafe {
            (*handle).server.rotate_peer_key(sender_id, key, new_epoch);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_sfu_start`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_local_port(handle: *const SfuHandle) -> u16 {
    catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() {
            return 0;
        }
        unsafe { (*handle).local_port }
    }))
    .unwrap_or(0)
}

/// # Safety
/// `handle` must be valid, `control_key_ptr` must point to 32 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_register_peer(
    handle: *mut SfuHandle,
    sender_id: u16,
    control_key_ptr: *const u8,
    codec_caps: u32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || control_key_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let key_slice = unsafe { slice::from_raw_parts(control_key_ptr, 32) };
        let mut key = [0u8; 32];
        key.copy_from_slice(key_slice);
        unsafe {
            (*handle)
                .server
                .register_peer(sender_id, key, 0, CodecCaps(codec_caps));
        }
        AtomStatus::Ok as i32
    })
}

/// Updates a peer's 3D world position (in millimeters) and dimension hash in the SFU.
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_update_peer_position(
    handle: *mut SfuHandle,
    sender_id: u16,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    dim_hash: u32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .server
                .update_peer_position_dim(sender_id, x_mm, y_mm, z_mm, dim_hash);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_remove_peer(handle: *mut SfuHandle, sender_id: u16) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).server.remove_peer(sender_id);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_sfu_start` (called at most once).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_stop(handle: *mut SfuHandle) {
    ffi_guard_void(|| {
        if handle.is_null() {
            return;
        }
        let boxed = unsafe { Box::from_raw(handle) };
        boxed.server.shutdown();
        boxed.runtime.shutdown_timeout(Duration::from_millis(200));
    });
}

/// Opaque handle to a Rust-managed authoritative `SessionManager`.
pub struct SessionMgrHandle(std::sync::Mutex<atom_sfu::SessionManager>);

#[unsafe(no_mangle)]
pub extern "C" fn atom_session_mgr_create() -> *mut SessionMgrHandle {
    Box::into_raw(Box::new(SessionMgrHandle(std::sync::Mutex::new(
        atom_sfu::SessionManager::new(),
    ))))
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_session_mgr_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_session_mgr_destroy(handle: *mut SessionMgrHandle) {
    ffi_guard_void(|| {
        if !handle.is_null() {
            let _ = unsafe { Box::from_raw(handle) };
        }
    });
}

/// # Safety
/// `handle` must be valid; `uuid_ptr` must point to 16 bytes; `name_ptr` must point to `name_len` UTF-8 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_session_mgr_join(
    handle: *mut SessionMgrHandle,
    uuid_ptr: *const u8,
    name_ptr: *const u8,
    name_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || uuid_ptr.is_null() || (name_len > 0 && name_ptr.is_null()) {
            return AtomStatus::NullPtr as i32;
        }
        let mut uuid = [0u8; 16];
        let name = unsafe {
            std::ptr::copy_nonoverlapping(uuid_ptr, uuid.as_mut_ptr(), 16);
            if name_len == 0 {
                String::new()
            } else {
                String::from_utf8_lossy(std::slice::from_raw_parts(name_ptr, name_len)).into_owned()
            }
        };
        let sid = unsafe {
            (*handle)
                .0
                .lock()
                .map(|mut m| m.join_player(uuid, name))
                .unwrap_or(0)
        };
        sid as i32
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_session_mgr_leave(
    handle: *mut SessionMgrHandle,
    sender_id: u16,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let removed = unsafe {
            (*handle)
                .0
                .lock()
                .map(|mut m| m.leave_player(sender_id).is_some())
                .unwrap_or(false)
        };
        i32::from(removed)
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_session_mgr_toggle_broadcast(
    handle: *mut SessionMgrHandle,
    sender_id: u16,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        i32::from(unsafe {
            (*handle)
                .0
                .lock()
                .map(|mut m| m.toggle_broadcast(sender_id))
                .unwrap_or(false)
        })
    })
}

/// Stores the media key & UUID for an Atom peer so the SFU can bridge audio with SVC peers.
///
/// # Safety
/// `handle`, `uuid_ptr` (16B), and `media_key_ptr` (32B) must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_set_peer_media_key(
    handle: *mut SfuHandle,
    sender_id: u16,
    uuid_ptr: *const u8,
    media_key_ptr: *const u8,
    key_epoch: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || uuid_ptr.is_null() || media_key_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let mut uuid = [0u8; 16];
        let mut media_key = [0u8; 32];
        unsafe {
            std::ptr::copy_nonoverlapping(uuid_ptr, uuid.as_mut_ptr(), 16);
            std::ptr::copy_nonoverlapping(media_key_ptr, media_key.as_mut_ptr(), 32);
            (*handle)
                .server
                .set_peer_media_key(sender_id, uuid, media_key, key_epoch);
        }
        AtomStatus::Ok as i32
    })
}

/// Registers a Simple Voice Chat (SVC 2.6.x) peer on the same SFU UDP port for
/// zero-transcode two-way Opus bridging with Atom clients and other SVC clients.
///
/// # Safety
/// `handle`, `uuid_ptr` (16B), `secret_ptr` (16B), and `media_key_ptr` (32B) must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_register_svc_peer(
    handle: *mut SfuHandle,
    sender_id: u16,
    uuid_ptr: *const u8,
    secret_ptr: *const u8,
    media_key_ptr: *const u8,
    key_epoch: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null()
            || uuid_ptr.is_null()
            || secret_ptr.is_null()
            || media_key_ptr.is_null()
        {
            return AtomStatus::NullPtr as i32;
        }
        let mut uuid = [0u8; 16];
        let mut secret = [0u8; 16];
        let mut media_key = [0u8; 32];
        unsafe {
            std::ptr::copy_nonoverlapping(uuid_ptr, uuid.as_mut_ptr(), 16);
            std::ptr::copy_nonoverlapping(secret_ptr, secret.as_mut_ptr(), 16);
            std::ptr::copy_nonoverlapping(media_key_ptr, media_key.as_mut_ptr(), 32);
            (*handle)
                .server
                .register_svc_peer(sender_id, uuid, secret, media_key, key_epoch);
        }
        AtomStatus::Ok as i32
    })
}

/// Broadcasts a custom 3D positional Opus audio frame (custom discs, radio, AudioPlayer addons).
///
/// # Safety
/// `handle`, `channel_uuid_ptr` (16B), and `opus_ptr` (`opus_len` bytes) must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_sfu_broadcast_custom_audio(
    handle: *mut SfuHandle,
    channel_uuid_ptr: *const u8,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    dim_hash: u32,
    radius_blocks: f32,
    opus_ptr: *const u8,
    opus_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || channel_uuid_ptr.is_null() || (opus_len > 0 && opus_ptr.is_null()) {
            return AtomStatus::NullPtr as i32;
        }
        if opus_len == 0 {
            return 0;
        }
        let mut uuid = [0u8; 16];
        let opus = unsafe {
            std::ptr::copy_nonoverlapping(channel_uuid_ptr, uuid.as_mut_ptr(), 16);
            slice::from_raw_parts(opus_ptr, opus_len)
        };
        let sent = unsafe {
            (*handle).server.broadcast_custom_audio(
                uuid,
                x_mm,
                y_mm,
                z_mm,
                dim_hash,
                radius_blocks,
                opus,
            )
        };
        sent as i32
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_session_mgr_peer_count(handle: *const SessionMgrHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .0
                .lock()
                .map(|m| m.peer_count() as i32)
                .unwrap_or(0)
        }
    })
}
