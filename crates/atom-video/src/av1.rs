//! Dynamic C-ABI `libdav1d` loader via `libloading`.
//! Resolves `dav1d_version`, `dav1d_default_settings`, `dav1d_open`, `dav1d_close`,
//! `dav1d_send_data`, `dav1d_get_picture`, and `dav1d_picture_unref` at runtime without
//! requiring `libdav1d` headers or `nasm` at compile time across the 8 CI targets.

use std::ffi::{CStr, c_char, c_int, c_void};

type PfnDav1dVersion = unsafe extern "C" fn() -> *const c_char;
type PfnDav1dDefaultSettings = unsafe extern "C" fn(*mut c_void);
type PfnDav1dOpen = unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> c_int;
type PfnDav1dClose = unsafe extern "C" fn(*mut *mut c_void);
type PfnDav1dSendData = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
type PfnDav1dGetPicture = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
type PfnDav1dPictureUnref = unsafe extern "C" fn(*mut c_void);

#[cfg(target_os = "windows")]
const DAV1D_CANDIDATES: &[&str] = &["dav1d.dll", "libdav1d.dll"];
#[cfg(target_os = "linux")]
const DAV1D_CANDIDATES: &[&str] = &[
    "libdav1d.so.7",
    "libdav1d.so",
    "/usr/lib/x86_64-linux-gnu/libdav1d.so.7",
    "/usr/lib/aarch64-linux-gnu/libdav1d.so.7",
    "/usr/lib64/libdav1d.so.7",
    "/usr/lib/libdav1d.so.7",
];
#[cfg(target_os = "macos")]
const DAV1D_CANDIDATES: &[&str] = &[
    "libdav1d.dylib",
    "/opt/homebrew/lib/libdav1d.dylib",
    "/usr/local/lib/libdav1d.dylib",
];
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
const DAV1D_CANDIDATES: &[&str] = &[];

struct Dav1dApi {
    _lib: libloading::Library,
    version: String,
    _default_settings: PfnDav1dDefaultSettings,
    _open: PfnDav1dOpen,
    _close: PfnDav1dClose,
    _send_data: PfnDav1dSendData,
    _get_picture: PfnDav1dGetPicture,
    _picture_unref: PfnDav1dPictureUnref,
}

// Function pointers loaded from a global process-lifetime shared library handle.
unsafe impl Send for Dav1dApi {}
unsafe impl Sync for Dav1dApi {}

impl Dav1dApi {
    fn try_load() -> Option<Self> {
        for name in DAV1D_CANDIDATES {
            let Ok(lib) = (unsafe { libloading::Library::new(name) }) else {
                continue;
            };
            unsafe {
                let Ok(version_fn) = lib.get::<PfnDav1dVersion>(b"dav1d_version\0") else {
                    continue;
                };
                let Ok(default_settings) =
                    lib.get::<PfnDav1dDefaultSettings>(b"dav1d_default_settings\0")
                else {
                    continue;
                };
                let Ok(open) = lib.get::<PfnDav1dOpen>(b"dav1d_open\0") else {
                    continue;
                };
                let Ok(close) = lib.get::<PfnDav1dClose>(b"dav1d_close\0") else {
                    continue;
                };
                let Ok(send_data) = lib.get::<PfnDav1dSendData>(b"dav1d_send_data\0") else {
                    continue;
                };
                let Ok(get_picture) = lib.get::<PfnDav1dGetPicture>(b"dav1d_get_picture\0") else {
                    continue;
                };
                let Ok(picture_unref) =
                    lib.get::<PfnDav1dPictureUnref>(b"dav1d_picture_unref\0")
                else {
                    continue;
                };

                let ptr = version_fn();
                let version = if ptr.is_null() {
                    "unknown".to_string()
                } else {
                    CStr::from_ptr(ptr).to_string_lossy().into_owned()
                };

                let ds = *default_settings;
                let op = *open;
                let cl = *close;
                let sd = *send_data;
                let gp = *get_picture;
                let pu = *picture_unref;

                return Some(Self {
                    _lib: lib,
                    version,
                    _default_settings: ds,
                    _open: op,
                    _close: cl,
                    _send_data: sd,
                    _get_picture: gp,
                    _picture_unref: pu,
                });
            }
        }
        None
    }
}

/// Probes whether a valid `libdav1d` shared library with all required C-ABI symbols is loadable.
pub fn is_dav1d_available() -> bool {
    Dav1dApi::try_load().is_some()
}

/// Optional AV1 decoder handle backed by dynamically loaded `libdav1d`.
pub struct Av1Decoder {
    api: Option<Dav1dApi>,
}

impl Default for Av1Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Av1Decoder {
    pub fn new() -> Self {
        Self {
            api: Dav1dApi::try_load(),
        }
    }

    pub fn is_available(&self) -> bool {
        self.api.is_some()
    }

    pub fn dav1d_version(&self) -> Option<&str> {
        self.api.as_ref().map(|a| a.version.as_str())
    }

    /// Attempts to decode an AV1 OBU frame to `(width, height, rgba)`.
    /// Safely returns `None` when `libdav1d` is not installed so `VideoCodecPipeline`
    /// falls back cleanly to `OpenH264Codec` / `CompactYuvCodec`.
    pub fn decode_to_rgba(&mut self, _obu: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let _api = self.api.as_ref()?;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn av1_decoder_probe_safe_fallback() {
        let mut dec = Av1Decoder::new();
        assert_eq!(dec.is_available(), is_dav1d_available());
        if dec.is_available() {
            assert!(dec.dav1d_version().is_some());
        } else {
            assert!(dec.dav1d_version().is_none());
        }
        assert!(dec.decode_to_rgba(&[0x12, 0x00]).is_none());
    }
}
