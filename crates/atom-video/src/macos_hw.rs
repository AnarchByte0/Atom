//! Native runtime-loaded macOS VideoToolbox hardware video probe.
//!
//! Dynamically loads `/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox`
//! via `libloading` with zero link-time framework dependencies.
//! Verifies `VTCompressionSessionCreate` / `VTDecompressionSessionCreate` and queries
//! `VTIsHardwareDecodeSupported('avc1')` for hardware H.264 decode support on Apple Silicon and Intel Macs.

use libloading::Library;
use std::ffi::c_void;

const VIDEOTOOLBOX_PATH: &str = "/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox";
const FOURCC_AVC1: u32 = u32::from_be_bytes(*b"avc1");

type FnIsHwDecodeSupported = unsafe extern "C" fn(u32) -> u8;

/// Detected macOS VideoToolbox framework capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoToolboxCaps {
    pub h264_hw_decode: bool,
    pub compression_api: bool,
    pub decompression_api: bool,
}

/// Probes the OS VideoToolbox framework for hardware H.264 encode/decode support.
/// Returns `None` cleanly if the framework or session symbols are unavailable.
pub fn probe_videotoolbox() -> Option<VideoToolboxCaps> {
    unsafe {
        let lib = Library::new(VIDEOTOOLBOX_PATH).ok()?;
        let compression_api = lib
            .get::<*const c_void>(b"VTCompressionSessionCreate\0")
            .is_ok();
        let decompression_api = lib
            .get::<*const c_void>(b"VTDecompressionSessionCreate\0")
            .is_ok();
        if !compression_api && !decompression_api {
            return None;
        }
        let h264_hw_decode = lib
            .get::<FnIsHwDecodeSupported>(b"VTIsHardwareDecodeSupported\0")
            .map(|f| f(FOURCC_AVC1) != 0)
            .unwrap_or(false);
        Some(VideoToolboxCaps {
            h264_hw_decode,
            compression_api,
            decompression_api,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_videotoolbox_probe_does_not_panic() {
        let _ = probe_videotoolbox();
    }
}
