//! Zero-build-dependency runtime probing for Vulkan Video (`VK_KHR_video_encode_queue` /
//! `VK_KHR_video_decode_queue` on Windows/Linux) and `VideoToolbox.framework` (macOS).
//! Keeps all 8 CI targets green without requiring the Vulkan SDK at compile time.

use std::path::Path;

/// Result of probing host hardware video acceleration libraries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HwProbeResult {
    pub vulkan_loader_present: bool,
    pub videotoolbox_present: bool,
    pub h264_hw_enc: bool,
    pub h264_hw_dec: bool,
    pub av1_hw_enc: bool,
    pub av1_hw_dec: bool,
}

/// Probes host hardware video APIs without linking SDK headers at build time.
pub fn probe_hw_video() -> HwProbeResult {
    #[cfg(target_os = "windows")]
    {
        let vulkan = probe_windows_vulkan_loader();
        HwProbeResult {
            vulkan_loader_present: vulkan,
            videotoolbox_present: false,
            // Actual queue capability negotiation runs inside the Vulkan instance when enabled.
            h264_hw_enc: false,
            h264_hw_dec: false,
            av1_hw_enc: false,
            av1_hw_dec: false,
        }
    }
    #[cfg(target_os = "linux")]
    {
        let vulkan = probe_linux_vulkan_loader();
        HwProbeResult {
            vulkan_loader_present: vulkan,
            videotoolbox_present: false,
            h264_hw_enc: false,
            h264_hw_dec: false,
            av1_hw_enc: false,
            av1_hw_dec: false,
        }
    }
    #[cfg(target_os = "macos")]
    {
        let vt = Path::new("/System/Library/Frameworks/VideoToolbox.framework").exists();
        HwProbeResult {
            vulkan_loader_present: false,
            videotoolbox_present: vt,
            h264_hw_enc: false,
            h264_hw_dec: vt,
            av1_hw_enc: false,
            av1_hw_dec: false,
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        HwProbeResult::default()
    }
}

#[cfg(target_os = "windows")]
fn probe_windows_vulkan_loader() -> bool {
    let candidates = [
        r"C:\Windows\System32\vulkan-1.dll",
        r"C:\Windows\SysWOW64\vulkan-1.dll",
    ];
    candidates.iter().any(|p| Path::new(p).exists())
}

#[cfg(target_os = "linux")]
fn probe_linux_vulkan_loader() -> bool {
    let candidates = [
        "/usr/lib/x86_64-linux-gnu/libvulkan.so.1",
        "/usr/lib/aarch64-linux-gnu/libvulkan.so.1",
        "/usr/lib64/libvulkan.so.1",
        "/usr/lib/libvulkan.so.1",
    ];
    candidates.iter().any(|p| Path::new(p).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hw_video_probe_does_not_panic() {
        let res = probe_hw_video();
        // On non-macOS, videotoolbox must never be reported present.
        #[cfg(not(target_os = "macos"))]
        assert!(!res.videotoolbox_present);
        #[cfg(target_os = "macos")]
        assert!(!res.vulkan_loader_present);
    }
}
