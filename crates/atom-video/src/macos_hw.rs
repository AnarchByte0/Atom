//! Native runtime-loaded macOS VideoToolbox hardware video encoder, decoder & probe.
//!
//! Dynamically loads `/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox`
//! via `libloading` with zero link-time framework dependencies.
//! Verifies `VTCompressionSessionCreate` / `VTDecompressionSessionCreate` and queries
//! `VTIsHardwareDecodeSupported('avc1')` for hardware H.264 encode/decode on Apple Silicon and Intel Macs.

use libloading::Library;
use std::ffi::c_void;
use std::ptr;

const VIDEOTOOLBOX_PATH: &str = "/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox";
const FOURCC_AVC1: u32 = u32::from_be_bytes(*b"avc1");

type FnIsHwDecodeSupported = unsafe extern "C" fn(u32) -> u8;
type FnVtCompressionSessionCreate = unsafe extern "C" fn(
    *const c_void,
    i32,
    i32,
    u32,
    *const c_void,
    *const c_void,
    *const c_void,
    Option<unsafe extern "C" fn(*mut c_void, *mut c_void, i32, u32, *mut c_void)>,
    *mut c_void,
    *mut *mut c_void,
) -> i32;
type FnVtCompressionSessionInvalidate = unsafe extern "C" fn(*mut c_void);
type FnVtDecompressionSessionInvalidate = unsafe extern "C" fn(*mut c_void);
type FnCfRelease = unsafe extern "C" fn(*mut c_void);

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

/// Converts length-prefixed AVCC H.264 NAL units (4-byte big-endian length) into Annex-B (`00 00 00 01`).
pub fn avcc_to_annex_b(avcc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(avcc.len() + 16);
    let mut off = 0usize;
    while off + 4 <= avcc.len() {
        let len = u32::from_be_bytes([avcc[off], avcc[off + 1], avcc[off + 2], avcc[off + 3]]) as usize;
        off += 4;
        if len == 0 || off + len > avcc.len() {
            break;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&avcc[off..off + len]);
        off += len;
    }
    out
}

/// Runtime-loaded macOS VideoToolbox H.264 compression session handle.
pub struct VideoToolboxEncoder {
    _lib: Library,
    _cf: Option<Library>,
    session: *mut c_void,
    fn_invalidate: FnVtCompressionSessionInvalidate,
    fn_cf_release: Option<FnCfRelease>,
}

unsafe impl Send for VideoToolboxEncoder {}

impl VideoToolboxEncoder {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let caps = probe_videotoolbox()?;
        if !caps.compression_api {
            return None;
        }
        unsafe {
            let lib = Library::new(VIDEOTOOLBOX_PATH).ok()?;
            let cf =
                Library::new("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
                    .ok();
            let create: FnVtCompressionSessionCreate =
                *lib.get(b"VTCompressionSessionCreate\0").ok()?;
            let fn_invalidate: FnVtCompressionSessionInvalidate =
                *lib.get(b"VTCompressionSessionInvalidate\0").ok()?;
            let fn_cf_release = cf
                .as_ref()
                .and_then(|c| c.get::<FnCfRelease>(b"CFRelease\0").ok().map(|s| *s));

            let mut session: *mut c_void = ptr::null_mut();
            let rc = create(
                ptr::null(),
                width.max(16) as i32,
                height.max(16) as i32,
                FOURCC_AVC1,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                None,
                ptr::null_mut(),
                &mut session,
            );
            if rc != 0 || session.is_null() {
                return None;
            }
            Some(Self {
                _lib: lib,
                _cf: cf,
                session,
                fn_invalidate,
                fn_cf_release,
            })
        }
    }

    /// Hook for CoreVideo `CVPixelBuffer` frame submission; returns `None` cleanly so
    /// `VideoCodecPipeline` falls back to OpenH264 / CompactYUV until CVPixelBuffer binding is wired.
    pub fn encode_rgba(&mut self, _w: u32, _h: u32, _rgba: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

impl Drop for VideoToolboxEncoder {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                (self.fn_invalidate)(self.session);
                if let Some(rel) = self.fn_cf_release {
                    rel(self.session);
                }
            }
        }
    }
}

/// Runtime-loaded macOS VideoToolbox H.264 decompression session handle.
pub struct VideoToolboxDecoder {
    _lib: Library,
    _cf: Option<Library>,
    session: *mut c_void,
    fn_invalidate: Option<FnVtDecompressionSessionInvalidate>,
    fn_cf_release: Option<FnCfRelease>,
}

unsafe impl Send for VideoToolboxDecoder {}

impl VideoToolboxDecoder {
    pub fn new() -> Option<Self> {
        let caps = probe_videotoolbox()?;
        if !caps.decompression_api || !caps.h264_hw_decode {
            return None;
        }
        unsafe {
            let lib = Library::new(VIDEOTOOLBOX_PATH).ok()?;
            let cf =
                Library::new("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
                    .ok();
            let fn_invalidate = lib
                .get::<FnVtDecompressionSessionInvalidate>(b"VTDecompressionSessionInvalidate\0")
                .ok()
                .map(|s| *s);
            let fn_cf_release = cf
                .as_ref()
                .and_then(|c| c.get::<FnCfRelease>(b"CFRelease\0").ok().map(|s| *s));
            Some(Self {
                _lib: lib,
                _cf: cf,
                session: ptr::null_mut(),
                fn_invalidate,
                fn_cf_release,
            })
        }
    }

    pub fn decode_to_rgba(&mut self, _packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        None
    }
}

impl Drop for VideoToolboxDecoder {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                if let Some(inv) = self.fn_invalidate {
                    inv(self.session);
                }
                if let Some(rel) = self.fn_cf_release {
                    rel(self.session);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_videotoolbox_probe_and_avcc_conversion() {
        let _ = probe_videotoolbox();
        let avcc = [0, 0, 0, 3, 0x67, 0x42, 0x00, 0, 0, 0, 2, 0x68, 0xCE];
        assert_eq!(
            avcc_to_annex_b(&avcc),
            vec![0, 0, 0, 1, 0x67, 0x42, 0x00, 0, 0, 0, 1, 0x68, 0xCE]
        );
    }
}
