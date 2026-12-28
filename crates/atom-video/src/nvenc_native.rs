//! Native runtime-loaded NVIDIA NVENC driver integration (`nvEncodeAPI64.dll`).
//!
//! Loads the OS-installed NVIDIA display driver's `nvEncodeAPI64.dll` dynamically via
//! `libloading` — zero bundled proprietary DLLs, zero SDK link-time dependencies.
//! Negotiates the highest supported NVENC API version with `NvEncodeAPIGetMaxSupportedVersion`
//! and populates the native `NV_ENCODE_API_FUNCTION_LIST` via `NvEncodeAPICreateInstance`.

use libloading::Library;
use std::ffi::c_void;

pub const NV_ENC_SUCCESS: u32 = 0;

#[inline]
pub const fn nvencapi_version(major: u32, minor: u32) -> u32 {
    major | (minor << 24)
}

#[inline]
pub const fn nvencapi_struct_version(struct_ver: u32, major: u32, minor: u32) -> u32 {
    nvencapi_version(major, minor) | (struct_ver << 16) | (0x7 << 28)
}

/// Minimal `#[repr(C)]` layout matching `NV_ENCODE_API_FUNCTION_LIST` (v11–v13 ABI).
/// Contains the full 282-pointer function table capacity so `NvEncodeAPICreateInstance`
/// never writes past the struct boundary on newer Blackwell/Ada drivers.
#[repr(C)]
pub struct NvEncodeApiFunctionList {
    pub version: u32,
    pub reserved: u32,
    pub nv_enc_open_encode_session: Option<unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> u32>,
    pub nv_enc_get_encode_guid_count: *mut c_void,
    pub nv_enc_get_encode_profile_guid_count: *mut c_void,
    pub nv_enc_get_encode_profile_guids: *mut c_void,
    pub nv_enc_get_encode_guids: *mut c_void,
    pub nv_enc_get_input_format_count: *mut c_void,
    pub nv_enc_get_input_formats: *mut c_void,
    pub nv_enc_get_encode_caps: *mut c_void,
    pub nv_enc_get_encode_preset_count: *mut c_void,
    pub nv_enc_get_encode_preset_guids: *mut c_void,
    pub nv_enc_get_encode_preset_config: *mut c_void,
    pub nv_enc_initialize_encoder: *mut c_void,
    pub nv_enc_create_input_buffer: *mut c_void,
    pub nv_enc_destroy_input_buffer: *mut c_void,
    pub nv_enc_create_bitstream_buffer: *mut c_void,
    pub nv_enc_destroy_bitstream_buffer: *mut c_void,
    pub nv_enc_encode_picture: *mut c_void,
    pub nv_enc_lock_bitstream: *mut c_void,
    pub nv_enc_unlock_bitstream: *mut c_void,
    pub nv_enc_lock_input_buffer: *mut c_void,
    pub nv_enc_unlock_input_buffer: *mut c_void,
    pub nv_enc_get_encode_stats: *mut c_void,
    pub nv_enc_get_sequence_params: *mut c_void,
    pub nv_enc_register_async_event: *mut c_void,
    pub nv_enc_unregister_async_event: *mut c_void,
    pub nv_enc_map_input_resource: *mut c_void,
    pub nv_enc_unmap_input_resource: *mut c_void,
    pub nv_enc_destroy_encoder: Option<unsafe extern "system" fn(*mut c_void) -> u32>,
    pub nv_enc_invalidate_ref_frames: *mut c_void,
    pub nv_enc_open_encode_session_ex: Option<unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> u32>,
    pub reserved_ptrs: [*mut c_void; 253],
}

impl NvEncodeApiFunctionList {
    pub fn zeroed(version: u32) -> Self {
        Self {
            version,
            reserved: 0,
            nv_enc_open_encode_session: None,
            nv_enc_get_encode_guid_count: std::ptr::null_mut(),
            nv_enc_get_encode_profile_guid_count: std::ptr::null_mut(),
            nv_enc_get_encode_profile_guids: std::ptr::null_mut(),
            nv_enc_get_encode_guids: std::ptr::null_mut(),
            nv_enc_get_input_format_count: std::ptr::null_mut(),
            nv_enc_get_input_formats: std::ptr::null_mut(),
            nv_enc_get_encode_caps: std::ptr::null_mut(),
            nv_enc_get_encode_preset_count: std::ptr::null_mut(),
            nv_enc_get_encode_preset_guids: std::ptr::null_mut(),
            nv_enc_get_encode_preset_config: std::ptr::null_mut(),
            nv_enc_initialize_encoder: std::ptr::null_mut(),
            nv_enc_create_input_buffer: std::ptr::null_mut(),
            nv_enc_destroy_input_buffer: std::ptr::null_mut(),
            nv_enc_create_bitstream_buffer: std::ptr::null_mut(),
            nv_enc_destroy_bitstream_buffer: std::ptr::null_mut(),
            nv_enc_encode_picture: std::ptr::null_mut(),
            nv_enc_lock_bitstream: std::ptr::null_mut(),
            nv_enc_unlock_bitstream: std::ptr::null_mut(),
            nv_enc_lock_input_buffer: std::ptr::null_mut(),
            nv_enc_unlock_input_buffer: std::ptr::null_mut(),
            nv_enc_get_encode_stats: std::ptr::null_mut(),
            nv_enc_get_sequence_params: std::ptr::null_mut(),
            nv_enc_register_async_event: std::ptr::null_mut(),
            nv_enc_unregister_async_event: std::ptr::null_mut(),
            nv_enc_map_input_resource: std::ptr::null_mut(),
            nv_enc_unmap_input_resource: std::ptr::null_mut(),
            nv_enc_destroy_encoder: None,
            nv_enc_invalidate_ref_frames: std::ptr::null_mut(),
            nv_enc_open_encode_session_ex: None,
            reserved_ptrs: [std::ptr::null_mut(); 253],
        }
    }
}

/// Detected NVIDIA driver NVENC API version after successful `NvEncodeAPICreateInstance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NvencDriverInfo {
    pub driver_max_major: u32,
    pub driver_max_minor: u32,
    pub active_major: u32,
    pub active_minor: u32,
}

type FnGetMaxVersion = unsafe extern "system" fn(*mut u32) -> u32;
type FnCreateInstance = unsafe extern "system" fn(*mut NvEncodeApiFunctionList) -> u32;

/// Dynamically loads the system `nvEncodeAPI64.dll` and initializes the native NVENC function table.
/// Returns `None` cleanly on systems without an NVIDIA GPU/driver.
pub fn probe_nvenc_driver() -> Option<NvencDriverInfo> {
    unsafe {
        let lib = Library::new("nvEncodeAPI64.dll").ok()?;
        let get_max: libloading::Symbol<'_, FnGetMaxVersion> =
            lib.get(b"NvEncodeAPIGetMaxSupportedVersion\0").ok()?;
        let create_inst: libloading::Symbol<'_, FnCreateInstance> =
            lib.get(b"NvEncodeAPICreateInstance\0").ok()?;

        let mut max_ver: u32 = 0;
        if get_max(&mut max_ver) != NV_ENC_SUCCESS {
            return None;
        }
        let max_major = max_ver >> 4;
        let max_minor = max_ver & 0xF;

        let candidates = [
            (max_major, max_minor),
            (13, 0),
            (12, 2),
            (12, 1),
            (12, 0),
            (11, 1),
        ];

        for (maj, min) in candidates {
            if (maj, min) > (max_major, max_minor) {
                continue;
            }
            let struct_ver = nvencapi_struct_version(2, maj, min);
            let mut fns = NvEncodeApiFunctionList::zeroed(struct_ver);
            if create_inst(&mut fns) == NV_ENC_SUCCESS
                && fns.nv_enc_open_encode_session_ex.is_some()
                && fns.nv_enc_destroy_encoder.is_some()
            {
                return Some(NvencDriverInfo {
                    driver_max_major: max_major,
                    driver_max_minor: max_minor,
                    active_major: maj,
                    active_minor: min,
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvenc_native_driver_probe_and_instance() {
        let Some(info) = probe_nvenc_driver() else {
            eprintln!("[nvenc_native] nvEncodeAPI64.dll not available — skipping.");
            return;
        };
        eprintln!(
            "[nvenc_native] Loaded native driver NVENC API {}.{} (active struct {}.{}, function table OK)",
            info.driver_max_major, info.driver_max_minor, info.active_major, info.active_minor
        );
        assert!(info.active_major >= 11);
    }
}
