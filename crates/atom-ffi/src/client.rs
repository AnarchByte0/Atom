use crate::status::{AtomStatus, ffi_guard, ffi_guard_ptr, ffi_guard_void};
use atom_client::{AtomClient, ClientConfig};
use atom_protocol::{AudioMode, SpatialLayer, TemporalLayer, VideoCodecId};
use std::net::{SocketAddr, ToSocketAddrs};
use std::slice;

pub struct ClientHandle(AtomClient);

/// # Safety
/// `media_key_ptr` and `control_key_ptr` must each point to 32 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_create(
    server_port: u16,
    sender_id: u16,
    media_key_ptr: *const u8,
    control_key_ptr: *const u8,
    _codec_caps: u32,
) -> *mut ClientHandle {
    ffi_guard_ptr(|| {
        if media_key_ptr.is_null() || control_key_ptr.is_null() {
            return std::ptr::null_mut();
        }
        let mut media_key = [0u8; 32];
        let mut control_key = [0u8; 32];
        unsafe {
            media_key.copy_from_slice(slice::from_raw_parts(media_key_ptr, 32));
            control_key.copy_from_slice(slice::from_raw_parts(control_key_ptr, 32));
        }
        let server_addr: SocketAddr = format!("127.0.0.1:{server_port}").parse().unwrap();
        let cfg = ClientConfig {
            server_addr,
            sender_id,
            media_key,
            control_key,
            key_epoch: 0,
            audio_ring_capacity: 256,
            video_ring_capacity: 64,
        };
        match AtomClient::connect(cfg) {
            Ok(client) => Box::into_raw(Box::new(ClientHandle(client))),
            Err(_) => std::ptr::null_mut(),
        }
    })
}

/// # Safety
/// `handle` must be valid, `media_key_ptr` must point to 32 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_add_peer_key(
    handle: *mut ClientHandle,
    peer_id: u16,
    media_key_ptr: *const u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || media_key_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let mut key = [0u8; 32];
        unsafe {
            key.copy_from_slice(slice::from_raw_parts(media_key_ptr, 32));
            (*handle).0.add_peer_key(peer_id, key, 0);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_send_keepalive(handle: *mut ClientHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let client = unsafe { &mut (*handle).0 };
        match client.send_keepalive() {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_send_visibility(
    handle: *mut ClientHandle,
    player_id: u16,
    screen_px: u16,
    occlusion: u8,
    vis_flags: u8,
    distance_mm: u32,
    max_audio_dist_mm: u32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let client = unsafe { &mut (*handle).0 };
        match client.send_visibility(player_id, screen_px, occlusion, vis_flags, distance_mm, max_audio_dist_mm) {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// # Safety
/// `handle` must be valid; `payload_ptr` must point to `payload_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_send_audio(
    handle: *mut ClientHandle,
    mode: u8,
    payload_ptr: *const u8,
    payload_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || payload_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let Ok(audio_mode) = AudioMode::try_from(mode) else {
            return AtomStatus::InvalidArg as i32;
        };
        let payload = unsafe { slice::from_raw_parts(payload_ptr, payload_len) };
        let client = unsafe { &mut (*handle).0 };
        match client.send_audio(audio_mode, payload) {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// # Safety
/// `handle` must be valid; `data_ptr` must point to `data_len` readable bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn atom_client_send_video_frame(
    handle: *mut ClientHandle,
    codec: u8,
    spatial_layer: u8,
    temporal_layer: u8,
    is_keyframe: u8,
    timestamp_us: u32,
    data_ptr: *const u8,
    data_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || data_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let Ok(codec_id) = VideoCodecId::try_from(codec) else {
            return AtomStatus::InvalidArg as i32;
        };
        let data = unsafe { slice::from_raw_parts(data_ptr, data_len) }.to_vec();
        let client = unsafe { &mut (*handle).0 };
        match client.send_video_frame(
            codec_id,
            SpatialLayer::from(spatial_layer),
            TemporalLayer::from(temporal_layer),
            is_keyframe != 0,
            timestamp_us,
            data,
        ) {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// # Safety
/// `handle`, `out_sender_id`, and `out_buf` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_poll_audio(
    handle: *mut ClientHandle,
    out_sender_id: *mut u16,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || out_sender_id.is_null() || out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let client = unsafe { &mut (*handle).0 };
        let Some(item) = client.poll_audio() else {
            return 0;
        };
        if item.payload.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            *out_sender_id = item.sender_id;
            std::ptr::copy_nonoverlapping(item.payload.as_ptr(), out_buf, item.payload.len());
        }
        item.payload.len() as i32
    })
}

/// # Safety
/// All output pointers must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_poll_video_frame(
    handle: *mut ClientHandle,
    out_sender_id: *mut u16,
    out_codec: *mut u8,
    out_ts_us: *mut u32,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null()
            || out_sender_id.is_null()
            || out_codec.is_null()
            || out_ts_us.is_null()
            || out_buf.is_null()
        {
            return AtomStatus::NullPtr as i32;
        }
        let client = unsafe { &mut (*handle).0 };
        let Some(item) = client.poll_video_frame() else {
            return 0;
        };
        if item.payload.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            *out_sender_id = item.sender_id;
            *out_codec = item.codec;
            *out_ts_us = item.timestamp_us;
            std::ptr::copy_nonoverlapping(item.payload.as_ptr(), out_buf, item.payload.len());
        }
        item.payload.len() as i32
    })
}

/// Creates a UDP client connected to `host:server_port` (IPv4, IPv6, or hostname).
///
/// # Safety
/// `host_ptr` must point to `host_len` valid UTF-8 bytes; `media_key_ptr` and `control_key_ptr`
/// must each point to 32 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_create_addr(
    host_ptr: *const u8,
    host_len: usize,
    server_port: u16,
    sender_id: u16,
    media_key_ptr: *const u8,
    control_key_ptr: *const u8,
    _codec_caps: u32,
) -> *mut ClientHandle {
    ffi_guard_ptr(|| {
        if host_ptr.is_null() || media_key_ptr.is_null() || control_key_ptr.is_null() {
            return std::ptr::null_mut();
        }
        let host_bytes = unsafe { slice::from_raw_parts(host_ptr, host_len) };
        let Ok(host) = std::str::from_utf8(host_bytes) else {
            return std::ptr::null_mut();
        };
        let host = host.trim();
        let host = if host.is_empty() { "127.0.0.1" } else { host };
        let Ok(mut addrs) = (host, server_port).to_socket_addrs() else {
            return std::ptr::null_mut();
        };
        let Some(server_addr) = addrs.next() else {
            return std::ptr::null_mut();
        };
        let mut media_key = [0u8; 32];
        let mut control_key = [0u8; 32];
        unsafe {
            media_key.copy_from_slice(slice::from_raw_parts(media_key_ptr, 32));
            control_key.copy_from_slice(slice::from_raw_parts(control_key_ptr, 32));
        }
        let cfg = ClientConfig {
            server_addr,
            sender_id,
            media_key,
            control_key,
            key_epoch: 0,
            audio_ring_capacity: 256,
            video_ring_capacity: 64,
        };
        match AtomClient::connect(cfg) {
            Ok(client) => Box::into_raw(Box::new(ClientHandle(client))),
            Err(_) => std::ptr::null_mut(),
        }
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_remove_peer_key(
    handle: *mut ClientHandle,
    peer_id: u16,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).0.remove_peer_key(peer_id);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// All pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_stats(
    handle: *mut ClientHandle,
    out_ping_ms: *mut u32,
    out_loss_pct: *mut f32,
    out_rx_kbps: *mut u32,
    out_tx_kbps: *mut u32,
    out_video_codec: *mut u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null()
            || out_ping_ms.is_null()
            || out_loss_pct.is_null()
            || out_rx_kbps.is_null()
            || out_tx_kbps.is_null()
            || out_video_codec.is_null()
        {
            return AtomStatus::NullPtr as i32;
        }
        let s = unsafe { (*handle).0.stats() };
        unsafe {
            *out_ping_ms = s.udp_ping_ms;
            *out_loss_pct = s.packet_loss_pct;
            *out_rx_kbps = s.rx_kbps;
            *out_tx_kbps = s.tx_kbps;
            *out_video_codec = s.active_video_codec;
        }
        AtomStatus::Ok as i32
    })
}

/// Returns `1` if the SFU has paused this client's outgoing video (`PAUSE_VIDEO`), `0` otherwise.
///
/// # Safety
/// `handle` must be a valid pointer returned by `atom_client_create` or `atom_client_create_addr`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_is_video_paused(handle: *const ClientHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        i32::from(unsafe { (*handle).0.is_video_paused() })
    })
}

/// Sends a RequestKeyframe (PLI) for the target peer to the SFU (receiver-side recovery).
///
/// # Safety
/// handle must be a valid pointer returned by atom_client_create or atom_client_create_addr.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_request_keyframe(handle: *mut ClientHandle, target_id: u16) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let client = unsafe { &mut (*handle).0 };
        match client.request_keyframe_from(target_id) {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::NetworkError as i32,
        }
    })
}

/// Returns `1` if the SFU requested a keyframe (e.g. after `RESUME_VIDEO`), clearing the flag.
///
/// # Safety
/// `handle` must be a valid pointer returned by `atom_client_create` or `atom_client_create_addr`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_take_keyframe_request(handle: *mut ClientHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        i32::from(unsafe { (*handle).0.take_keyframe_request() })
    })
}

/// Returns SFU-selected video mode: `1` = single LOW (128x96), `2` = single MID (192x144),
/// `3` = dual LOW+MID simulcast.
///
/// # Safety
/// `handle` must be a valid pointer returned by `atom_client_create` or `atom_client_create_addr`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_target_video_mode(handle: *const ClientHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe { (*handle).0.target_video_mode() as i32 }
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_client_create` (called at most once).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_destroy(handle: *mut ClientHandle) {
    ffi_guard_void(|| {
        if handle.is_null() {
            return;
        }
        let _ = unsafe { Box::from_raw(handle) };
    });
}

/// Opaque handle to the unified Rust client state machine (`AtomClientEngine`).
pub struct ClientEngineHandle(std::sync::Mutex<atom_client::AtomClientEngine>);

#[unsafe(no_mangle)]
pub extern "C" fn atom_client_engine_create() -> *mut ClientEngineHandle {
    Box::into_raw(Box::new(ClientEngineHandle(std::sync::Mutex::new(
        atom_client::AtomClientEngine::new(),
    ))))
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_client_engine_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_engine_destroy(handle: *mut ClientEngineHandle) {
    ffi_guard_void(|| {
        if !handle.is_null() {
            let _ = unsafe { Box::from_raw(handle) };
        }
    });
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_engine_mark_speaking(
    handle: *mut ClientEngineHandle,
    sender_id: u16,
    now_ms: u64,
) {
    ffi_guard_void(|| {
        if !handle.is_null()
            && let Ok(mut eng) = unsafe { (*handle).0.lock() }
        {
            eng.mark_speaking(sender_id, now_ms);
        }
    });
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_engine_is_speaking(
    handle: *const ClientEngineHandle,
    sender_id: u16,
    now_ms: u64,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return 0;
        }
        unsafe {
            (*handle)
                .0
                .lock()
                .map(|eng| i32::from(eng.is_speaking(sender_id, now_ms)))
                .unwrap_or(0)
        }
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_client_engine_video_lod_ms(
    handle: *const ClientEngineHandle,
    sender_id: u16,
    now_ms: u64,
) -> u64 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if handle.is_null() {
            return atom_client::engine::OFF_SCREEN_INTERVAL_MS;
        }
        unsafe {
            (*handle)
                .0
                .lock()
                .map(|eng| eng.video_lod_interval_ms(sender_id, now_ms))
                .unwrap_or(atom_client::engine::OFF_SCREEN_INTERVAL_MS)
        }
    }))
    .unwrap_or(atom_client::engine::OFF_SCREEN_INTERVAL_MS)
}
