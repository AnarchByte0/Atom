use crate::status::{AtomStatus, ffi_guard, ffi_guard_ptr, ffi_guard_void};
use atom_audio::{AudioDeviceManager, AudioLoopback, UiAnimState};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::Mutex;

static UI_ANIM_STATE: Mutex<UiAnimState> = Mutex::new(UiAnimState::new());

#[repr(C)]
pub struct AtomUiAnimState {
    pub speak: f32,
    pub mute: f32,
    pub deafen: f32,
    pub speech_prob: f32,
}

pub struct LoopbackHandle(AudioLoopback);

#[unsafe(no_mangle)]
pub extern "C" fn atom_audio_input_device_count() -> i32 {
    ffi_guard(|| AudioDeviceManager::list_input_devices().len() as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn atom_audio_output_device_count() -> i32 {
    ffi_guard(|| AudioDeviceManager::list_output_devices().len() as i32)
}

/// Copies the UTF-8 name of input device `index` into `out_buf`. Returns bytes written or `<0`.
///
/// # Safety
/// `out_buf` must be valid for writes of `out_cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_audio_input_device_name(
    index: u32,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let list = AudioDeviceManager::list_input_devices();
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

/// Copies the UTF-8 name of output device `index` into `out_buf`. Returns bytes written or `<0`.
///
/// # Safety
/// `out_buf` must be valid for writes of `out_cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_audio_output_device_name(
    index: u32,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let list = AudioDeviceManager::list_output_devices();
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

/// Starts a real-time `cpal` microphone -> RNNoise -> speakers loopback (`-1` = OS default device).
#[unsafe(no_mangle)]
pub extern "C" fn atom_loopback_start(input_idx: i32, output_idx: i32) -> *mut LoopbackHandle {
    ffi_guard_ptr(|| {
        let in_i = (input_idx >= 0).then_some(input_idx as usize);
        let out_i = (output_idx >= 0).then_some(output_idx as usize);
        match AudioLoopback::start(in_i, out_i) {
            Ok(lb) => Box::into_raw(Box::new(LoopbackHandle(lb))),
            Err(_) => ptr::null_mut(),
        }
    })
}

/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_params(
    handle: *mut LoopbackHandle,
    mic_gain: f32,
    master_vol: f32,
    rnnoise: u8,
    muted: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .0
                .set_params(mic_gain, master_vol, rnnoise != 0, muted != 0);
        }
        AtomStatus::Ok as i32
    })
}

/// Starts multi-track per-player WAV recording in the UTF-8 directory `dir_ptr[..dir_len]`.
///
/// # Safety
/// `handle` and `dir_ptr` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_start_recording(
    handle: *mut LoopbackHandle,
    dir_ptr: *const u8,
    dir_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || dir_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let bytes = unsafe { std::slice::from_raw_parts(dir_ptr, dir_len) };
        let Ok(dir_str) = std::str::from_utf8(bytes) else {
            return AtomStatus::InvalidArg as i32;
        };
        match unsafe { (*handle).0.start_recording(std::path::Path::new(dir_str)) } {
            Ok(()) => AtomStatus::Ok as i32,
            Err(_) => AtomStatus::InvalidArg as i32,
        }
    })
}

/// Stops and finalizes multi-track per-player WAV recording.
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_stop_recording(handle: *mut LoopbackHandle) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe { (*handle).0.stop_recording() };
        AtomStatus::Ok as i32
    })
}

/// Returns `1` if multi-track recording is active, else `0`.
///
/// # Safety
/// `handle` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_is_recording(handle: *const LoopbackHandle) -> i32 {
    if handle.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        if unsafe { (*handle).0.is_recording() } { 1 } else { 0 }
    }))
    .unwrap_or(0)
}

/// Enables/disables Automatic Microphone Gain Control (AGC).
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_agc(
    handle: *mut LoopbackHandle,
    enabled: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).0.set_agc(enabled != 0);
        }
        AtomStatus::Ok as i32
    })
}

/// Steps the shared HUD/3D-frame smoothing state in Rust and returns smoothed values.
///
/// # Safety
/// `handle` may be null; `out_state` must be valid for writing `AtomUiAnimState`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_ui_poll_state(
    handle: *const LoopbackHandle,
    dt_sec: f32,
    voice_strength: f32,
    mic_muted_only: u8,
    deafened: u8,
    out_state: *mut AtomUiAnimState,
) -> i32 {
    ffi_guard(|| {
        if out_state.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let (speak, mute, deafen) = UI_ANIM_STATE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .step(
                dt_sec,
                voice_strength,
                mic_muted_only != 0,
                deafened != 0,
            );
        let speech_prob = if handle.is_null() {
            0.0
        } else {
            unsafe { (*handle).0.speech_prob() }
        };
        unsafe {
            ptr::write(
                out_state,
                AtomUiAnimState {
                    speak,
                    mute,
                    deafen,
                    speech_prob,
                },
            );
        }
        AtomStatus::Ok as i32
    })
}

/// Switches the loopback TX/RX codec between IMA-ADPCM (`0`, Atom SFU) and Opus (`1`, SVC/Plasmo).
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_opus_mode(
    handle: *mut LoopbackHandle,
    enabled: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).0.set_opus_mode(enabled != 0);
        }
        AtomStatus::Ok as i32
    })
}

/// Enables/disables local microphone monitoring (hearing yourself in the speakers).
/// Independent of the master volume passed to `atom_loopback_set_params`, which
/// gates remote-peer playback.
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_monitor(
    handle: *mut LoopbackHandle,
    enabled: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).0.set_monitor(enabled != 0);
        }
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be null or a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_level(handle: *const LoopbackHandle) -> f32 {
    catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() {
            return 0.0;
        }
        unsafe { (*handle).0.vu_level() }
    }))
    .unwrap_or(0.0)
}

/// Returns the smoothed neural speech probability (0.0..=1.0) with impulse/thump rejection.
///
/// # Safety
/// `handle` must be null or a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_speech_prob(handle: *const LoopbackHandle) -> f32 {
    catch_unwind(AssertUnwindSafe(|| {
        if handle.is_null() {
            return 0.0;
        }
        unsafe { (*handle).0.speech_prob() }
    }))
    .unwrap_or(0.0)
}

/// Polls an encoded TX audio frame (IMA-ADPCM with DTX) captured from the microphone.
/// Returns `0` if none available, bytes written `>0`, or `<0` on error.
///
/// # Safety
/// `handle` and `out_buf` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_poll_tx_audio(
    handle: *mut LoopbackHandle,
    out_buf: *mut u8,
    out_cap: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || out_buf.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let Some(frame) = (unsafe { (*handle).0.poll_tx_audio() }) else {
            return 0;
        };
        if frame.len() > out_cap {
            return AtomStatus::BufferTooSmall as i32;
        }
        unsafe {
            ptr::copy_nonoverlapping(frame.as_ptr(), out_buf, frame.len());
        }
        frame.len() as i32
    })
}

/// Pushes an incoming peer audio frame into the 3D spatial playback mixer.
///
/// # Safety
/// `handle` and `data_ptr` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_push_rx_audio(
    handle: *mut LoopbackHandle,
    peer_id: u16,
    sequence: i64,
    data_ptr: *const u8,
    data_len: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || data_ptr.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        let data = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
        unsafe {
            (*handle).0.push_rx_audio_sequenced(peer_id, sequence, data);
        }
        AtomStatus::Ok as i32
    })
}

/// Updates 3D spatial audio parameters for a remote peer.
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_peer_spatial(
    handle: *mut LoopbackHandle,
    peer_id: u16,
    volume: f32,
    pan: f32,
    occlusion: f32,
    room_size: f32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .0
                .set_peer_spatial(peer_id, volume, pan, occlusion, room_size);
        }
        AtomStatus::Ok as i32
    })
}

/// Updates full 3D HRTF spatial parameters (including front/back & elevation cues).
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_peer_spatial_3d(
    handle: *mut LoopbackHandle,
    peer_id: u16,
    volume: f32,
    pan: f32,
    front_dot: f32,
    elev_dot: f32,
    occlusion: f32,
    room_size: f32,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle)
                .0
                .set_peer_spatial_3d(peer_id, volume, pan, front_dot, elev_dot, occlusion, room_size);
        }
        AtomStatus::Ok as i32
    })
}

/// Updates full 3D HRTF spatial parameters for a batch of peers in a single FFI call.
///
/// # Safety
/// `handle` must be valid, and `peers` must point to `count` initialized `PeerPoseInput` structs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_update_peers_batch(
    handle: *mut LoopbackHandle,
    lx: f32,
    ly: f32,
    lz: f32,
    yaw_deg: f32,
    peers: *const atom_audio::dsp::PeerPoseInput,
    count: usize,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() || (count > 0 && peers.is_null()) {
            return AtomStatus::NullPtr as i32;
        }
        let slice = if count == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(peers, count) }
        };
        let yaw = yaw_deg.to_radians();
        let fwd_x = -yaw.sin();
        let fwd_z = yaw.cos();
        let engine = unsafe { &(*handle).0 };
        for peer in slice {
            let (gain, pan) = atom_audio::dsp::compute_peer_spatial(lx, ly, lz, yaw_deg, peer);
            let dx = peer.x - lx;
            let dy = peer.y - ly;
            let dz = peer.z - lz;
            let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-4);
            let front_dot = ((dx * fwd_x + dz * fwd_z) / dist).clamp(-1.0, 1.0);
            let elev_dot = (dy / dist).clamp(-1.0, 1.0);
            engine.set_peer_spatial_3d(
                peer.peer_id,
                gain,
                pan,
                front_dot,
                elev_dot,
                peer.occlusion.clamp(0.0, 1.0),
                peer.reverb.clamp(0.0, 1.0),
            );
        }
        slice.len() as i32
    })
}

/// Removes a remote peer from the 3D spatial playback mixer.
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_remove_peer(
    handle: *mut LoopbackHandle,
    peer_id: u16,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe {
            (*handle).0.remove_peer(peer_id);
        }
        AtomStatus::Ok as i32
    })
}

/// Smooths per-peer acoustic occlusion and reverb targets using exponential attack/release curves.
///
/// # Safety
/// `out_occ` and `out_rev` must be valid for writes of one `f32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_audio_smooth_acoustics(
    prev_occ: f32,
    target_occ: f32,
    prev_rev: f32,
    target_rev: f32,
    dt_ms: f32,
    out_occ: *mut f32,
    out_rev: *mut f32,
) {
    ffi_guard_void(|| {
        if out_occ.is_null() || out_rev.is_null() {
            return;
        }
        let (occ, rev) = atom_audio::dsp::smooth_acoustics(prev_occ, target_occ, prev_rev, target_rev, dt_ms);
        unsafe {
            *out_occ = occ;
            *out_rev = rev;
        }
    });
}

/// Sets real-time voice FX bitflags (`1`=megaphone TX, `2`=underwater TX, `4`=underwater RX).
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_set_fx_flags(
    handle: *mut LoopbackHandle,
    flags: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe { (*handle).0.set_fx_flags(flags) };
        AtomStatus::Ok as i32
    })
}

/// Triggers a zero-allocation radio squelch chirp on output (`is_end != 0` for release tail).
///
/// # Safety
/// `handle` must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_trigger_squelch(
    handle: *mut LoopbackHandle,
    is_end: u8,
) -> i32 {
    ffi_guard(|| {
        if handle.is_null() {
            return AtomStatus::NullPtr as i32;
        }
        unsafe { (*handle).0.trigger_squelch(is_end != 0) };
        AtomStatus::Ok as i32
    })
}

/// # Safety
/// `handle` must be null or a valid pointer returned by `atom_loopback_start` (called once).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_loopback_stop(handle: *mut LoopbackHandle) {
    ffi_guard_void(|| {
        if handle.is_null() {
            return;
        }
        let _ = unsafe { Box::from_raw(handle) };
    });
}

/// Computes complete 3D spatial attenuation, pan, front/elevation dots, and screen pixel LOD in Rust.
///
/// # Safety
/// `out` must be a valid writable pointer to `atom_audio::dsp::Spatial3dOut`.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn atom_audio_compute_spatial_3d(
    lx: f64,
    ly: f64,
    lz: f64,
    yaw_deg: f32,
    pitch_deg: f32,
    tx: f64,
    ty: f64,
    tz: f64,
    radius: f32,
    atten_factor: f32,
    in_group: u8,
    out: *mut atom_audio::dsp::Spatial3dOut,
) {
    ffi_guard_void(|| {
        if out.is_null() {
            return;
        }
        let res = atom_audio::dsp::compute_peer_spatial_3d(
            lx,
            ly,
            lz,
            yaw_deg,
            pitch_deg,
            tx,
            ty,
            tz,
            radius,
            atten_factor,
            in_group != 0,
        );
        unsafe {
            *out = res;
        }
    });
}

/// Steps smoothed HUD animations (VU fast-attack/smooth-decay + pulsing REC dot alpha) in Rust.
///
/// # Safety
/// `out_vu` and `out_rec_alpha` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atom_audio_hud_anim_step(
    prev_vu: f32,
    target_vu: f32,
    dt_ms: f32,
    time_ms: u64,
    out_vu: *mut f32,
    out_rec_alpha: *mut f32,
) {
    ffi_guard_void(|| {
        if out_vu.is_null() || out_rec_alpha.is_null() {
            return;
        }
        let (vu, rec) = atom_audio::dsp::step_hud_anim(prev_vu, target_vu, dt_ms, time_ms);
        unsafe {
            *out_vu = vu;
            *out_rec_alpha = rec;
        }
    });
}
