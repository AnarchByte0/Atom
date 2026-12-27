use crate::av1::Av1Decoder;
use crate::codec::{CompactYuvCodec, OpenH264Codec, detect_platform_codec_caps};
use atom_protocol::CodecCaps;

/// Active video encoding/decoding backend selected for the current platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HwVideoBackend {
    CompactYuv = 0,
    OpenH264Cpu = 1,
    VulkanVideo = 2,
    VideoToolbox = 3,
    Av1Software = 4,
}

/// Detects the best available video backend from platform codec capabilities.
pub fn detect_hw_backend() -> HwVideoBackend {
    let caps = detect_platform_codec_caps();
    #[cfg(target_os = "macos")]
    if (caps.0 & (CodecCaps::AV1_HW_ENC | CodecCaps::H264_HW_ENC)) != 0 {
        return HwVideoBackend::VideoToolbox;
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    if (caps.0 & (CodecCaps::AV1_HW_ENC | CodecCaps::H264_HW_ENC)) != 0 {
        return HwVideoBackend::VulkanVideo;
    }
    if (caps.0 & CodecCaps::AV1_DAV1D_DEC) != 0 {
        return HwVideoBackend::Av1Software;
    }
    let h264 = OpenH264Codec::new();
    if h264.is_encoder_available() {
        HwVideoBackend::OpenH264Cpu
    } else {
        HwVideoBackend::CompactYuv
    }
}

/// Unified video codec pipeline with automatic fallback:
/// Hardware / AV1 (`Av1Decoder`) -> H.264 (`OpenH264Codec`) -> pure-Rust `CompactYuvCodec`.
pub struct VideoCodecPipeline {
    backend: HwVideoBackend,
    av1: Av1Decoder,
    h264: OpenH264Codec,
    compact: CompactYuvCodec,
}

impl Default for VideoCodecPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoCodecPipeline {
    pub fn new() -> Self {
        let av1 = Av1Decoder::new();
        let h264 = OpenH264Codec::new();
        let backend = if h264.is_encoder_available() {
            HwVideoBackend::OpenH264Cpu
        } else {
            HwVideoBackend::CompactYuv
        };
        Self {
            backend,
            av1,
            h264,
            compact: CompactYuvCodec::new(),
        }
    }

    pub fn active_backend(&self) -> HwVideoBackend {
        self.backend
    }

    pub fn is_av1_decode_available(&self) -> bool {
        self.av1.is_available()
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        if self.h264.is_encoder_available()
            && let Some(pkt) = self.h264.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        self.compact.encode_rgba(w, h, rgba)
    }

    pub fn decode_to_rgba(&mut self, packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if packet.first() == Some(&CompactYuvCodec::MAGIC) {
            return CompactYuvCodec::decode_to_rgba(packet);
        }
        if self.av1.is_available()
            && let Some(frame) = self.av1.decode_to_rgba(packet)
        {
            return Some(frame);
        }
        self.h264.decode_to_rgba(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hw_backend_detects_and_pipeline_roundtrips_with_fallback() {
        let _detected = detect_hw_backend();
        let mut pipe = VideoCodecPipeline::new();
        let (w, h) = (32u32, 32u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[30, 180, 90, 255]);
        }
        let pkt = pipe.encode_rgba(w, h, &rgba).expect("encode");
        let (dw, dh, decoded) = pipe.decode_to_rgba(&pkt).expect("decode");
        assert_eq!((dw, dh), (w, h));
        assert_eq!(decoded.len(), rgba.len());
    }
}
