//! Native runtime-loaded Linux hardware video probes:
//! - NVIDIA NVENC via `libnvidia-encode.so.1`
//! - AMD (Mesa) & Intel VA-API via `libva.so.2` + `libva-drm.so.2`
//!
//! Zero bundled proprietary `.so` libraries and zero link-time SDK dependencies.
//! Falls back cleanly to `None` when a driver runtime or DRM render node is absent.

use libloading::Library;
use std::ffi::c_void;
use std::path::Path;

const NV_ENC_SUCCESS: u32 = 0;

type FnGetMaxVersion = unsafe extern "C" fn(*mut u32) -> u32;
type FnCreateInstance = unsafe extern "C" fn(*mut c_void) -> u32;

/// Probes the OS-installed NVIDIA driver NVENC runtime (`libnvidia-encode.so.1`).
/// Returns `Some((major, minor))` for the highest supported NVENC API version.
pub fn probe_linux_nvenc() -> Option<(u32, u32)> {
    unsafe {
        let lib = Library::new("libnvidia-encode.so.1").ok()?;
        let get_max: libloading::Symbol<'_, FnGetMaxVersion> =
            lib.get(b"NvEncodeAPIGetMaxSupportedVersion\0").ok()?;
        let _create_inst: libloading::Symbol<'_, FnCreateInstance> =
            lib.get(b"NvEncodeAPICreateInstance\0").ok()?;
        let mut max_ver: u32 = 0;
        if get_max(&mut max_ver) == NV_ENC_SUCCESS {
            Some((max_ver >> 4, max_ver & 0xF))
        } else {
            None
        }
    }
}

/// Probes OS-installed VA-API runtimes (`libva.so.2` + `libva-drm.so.2`) and
/// checks for an accessible DRM render node (`/dev/dri/renderD128` or `renderD129`).
pub fn probe_linux_vaapi() -> Option<&'static str> {
    let render_node = ["/dev/dri/renderD128", "/dev/dri/renderD129"]
        .into_iter()
        .find(|p| Path::new(p).exists())?;
    unsafe {
        let libva = Library::new("libva.so.2").ok()?;
        let libva_drm = Library::new("libva-drm.so.2").ok()?;
        let _init = libva
            .get::<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> i32>(b"vaInitialize\0")
            .ok()?;
        let _term = libva
            .get::<unsafe extern "C" fn(*mut c_void) -> i32>(b"vaTerminate\0")
            .ok()?;
        let _create_cfg = libva
            .get::<unsafe extern "C" fn(*mut c_void, i32, i32, *mut c_void, i32, *mut u32) -> i32>(
                b"vaCreateConfig\0",
            )
            .ok()?;
        let _get_drm = libva_drm
            .get::<unsafe extern "C" fn(i32) -> *mut c_void>(b"vaGetDisplayDRM\0")
            .ok()?;
        Some(render_node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_hw_probes_do_not_panic() {
        let _ = probe_linux_nvenc();
        let _ = probe_linux_vaapi();
    }
}
