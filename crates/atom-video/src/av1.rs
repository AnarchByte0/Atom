//! Zero-build-dependency dynamic `libdav1d` AV1 decoder availability probe and wrapper.
//! When `libdav1d` is not installed on the host, `Av1Decoder` reports unavailable and
//! `VideoCodecPipeline` transparently falls back to `OpenH264Codec` / `CompactYuvCodec`.

use std::path::Path;

/// Probes whether a runtime `libdav1d` shared library is available on the host system.
pub fn is_dav1d_available() -> bool {
    #[cfg(target_os = "windows")]
    let candidates = ["dav1d.dll", "libdav1d.dll"];
    #[cfg(target_os = "linux")]
    let candidates = [
        "/usr/lib/x86_64-linux-gnu/libdav1d.so.7",
        "/usr/lib/aarch64-linux-gnu/libdav1d.so.7",
        "/usr/lib64/libdav1d.so.7",
        "/usr/lib/libdav1d.so.7",
        "/usr/lib/x86_64-linux-gnu/libdav1d.so",
        "/usr/lib/aarch64-linux-gnu/libdav1d.so",
        "/usr/lib/libdav1d.so",
    ];
    #[cfg(target_os = "macos")]
    let candidates = [
        "/opt/homebrew/lib/libdav1d.dylib",
        "/usr/local/lib/libdav1d.dylib",
    ];
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    let candidates: [&str; 0] = [];

    candidates.iter().any(|p| Path::new(p).exists())
}

/// Optional AV1 decoder handle. Reports `available` when `libdav1d` is present at runtime.
#[derive(Debug, Default)]
pub struct Av1Decoder {
    available: bool,
}

impl Av1Decoder {
    pub fn new() -> Self {
        Self {
            available: is_dav1d_available(),
        }
    }

    pub fn is_available(&self) -> bool {
        self.available
    }

    /// Attempts to decode an AV1 OBU frame to `(width, height, rgba)`.
    /// Returns `None` until the runtime `libdav1d` symbol loader is wired on hosts with `dav1d`.
    pub fn decode_to_rgba(&mut self, _obu: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if !self.available {
            return None;
        }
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
        assert!(dec.decode_to_rgba(&[0x12, 0x00]).is_none());
    }
}
