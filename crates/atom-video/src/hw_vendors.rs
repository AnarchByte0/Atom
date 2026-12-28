//! Native runtime-loaded hardware vendor probes for AMD AMF and Intel QSV / oneVPL.
//!
//! Uses `libloading` to query OS-installed GPU driver runtimes directly with zero bundled
//! proprietary DLLs and zero link-time SDK dependencies. Falls back cleanly to `None`
//! when a vendor runtime is absent so `VideoCodecPipeline` seamlessly selects the next
//! available GPU backend or universal CPU fallback (`OpenH264` / `CompactYUV`).

use libloading::Library;
use std::ffi::c_void;

type FnAmfQueryVersion = unsafe extern "C" fn(*mut u64) -> i32;
type FnMfxLoad = unsafe extern "C" fn() -> *mut c_void;
type FnMfxUnload = unsafe extern "C" fn(*mut c_void);

/// Probes the OS-installed AMD Advanced Media Framework runtime (`amfrt64.dll`).
/// Returns the packed AMF runtime version when present and valid.
pub fn probe_amd_amf() -> Option<u64> {
    unsafe {
        let lib = Library::new("amfrt64.dll").ok()?;
        let query: libloading::Symbol<'_, FnAmfQueryVersion> =
            lib.get(b"AMFQueryVersion\0").ok()?;
        let _init: libloading::Symbol<'_, unsafe extern "C" fn(u64, *mut *mut c_void) -> i32> =
            lib.get(b"AMFInit\0").ok()?;
        let mut version: u64 = 0;
        if query(&mut version) == 0 && version > 0 {
            Some(version)
        } else {
            None
        }
    }
}

/// Probes OS-installed Intel oneVPL / Quick Sync Video runtimes
/// (`libvpl.dll`, `libmfx64-gen.dll`, `libmfxhw64.dll`).
/// Returns the loaded runtime library name when present.
pub fn probe_intel_qsv() -> Option<&'static str> {
    const CANDIDATES: &[&str] = &["libvpl.dll", "libmfx64-gen.dll", "libmfxhw64.dll"];
    for name in CANDIDATES {
        unsafe {
            let Ok(lib) = Library::new(*name) else {
                continue;
            };
            if let Ok(load) = lib.get::<FnMfxLoad>(b"MFXLoad\0") {
                let handle = load();
                if !handle.is_null() {
                    if let Ok(unload) = lib.get::<FnMfxUnload>(b"MFXUnload\0") {
                        unload(handle);
                    }
                    return Some(*name);
                }
                continue;
            }
            if lib
                .get::<unsafe extern "C" fn(i32, *mut c_void, *mut *mut c_void) -> i32>(b"MFXInit\0")
                .is_ok()
            {
                return Some(*name);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_probes_do_not_panic() {
        let amf = probe_amd_amf();
        let qsv = probe_intel_qsv();
        eprintln!("[hw_vendors] AMD AMF={amf:?}, Intel QSV/oneVPL={qsv:?}");
    }
}
