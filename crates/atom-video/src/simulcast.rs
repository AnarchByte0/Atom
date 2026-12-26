use crate::camera::resize_rgba_cover;
use crate::codec::{EncodedFrame, OpenH264Codec};
use atom_protocol::{SpatialLayer, TemporalLayer, VideoCodecId};

/// Dual-layer spatial simulcast encoder (`LOW` 128x96 + `MID` 192x144) with temporal layer tagging.
pub struct SimulcastEncoder {
    low: OpenH264Codec,
    mid: OpenH264Codec,
    frame_counter: u64,
    scratch_low: Vec<u8>,
    scratch_mid: Vec<u8>,
}

impl Default for SimulcastEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulcastEncoder {
    pub const LOW_W: u32 = 128;
    pub const LOW_H: u32 = 96;
    pub const MID_W: u32 = 192;
    pub const MID_H: u32 = 144;

    pub fn new() -> Self {
        Self {
            low: OpenH264Codec::new(),
            mid: OpenH264Codec::new(),
            frame_counter: 0,
            scratch_low: vec![0u8; (Self::LOW_W * Self::LOW_H * 4) as usize],
            scratch_mid: vec![0u8; (Self::MID_W * Self::MID_H * 4) as usize],
        }
    }

    pub fn is_available(&self) -> bool {
        self.low.is_encoder_available() && self.mid.is_encoder_available()
    }

    /// Assigns temporal layer for 30 fps input (`Fps7_5` base, `Fps15` mid, `Fps30` top).
    pub fn classify_temporal(frame_idx: u64) -> TemporalLayer {
        if frame_idx.is_multiple_of(4) {
            TemporalLayer::Fps7_5
        } else if frame_idx.is_multiple_of(2) {
            TemporalLayer::Fps15
        } else {
            TemporalLayer::Fps30
        }
    }

    /// Encodes `LOW` (always) and `MID` (when `emit_mid` is true) from an RGBA8888 source frame.
    pub fn encode_layers(
        &mut self,
        src_w: u32,
        src_h: u32,
        rgba: &[u8],
        timestamp_us: u32,
        emit_mid: bool,
    ) -> Vec<EncodedFrame> {
        let mut out = Vec::with_capacity(if emit_mid { 2 } else { 1 });
        let temporal_layer = Self::classify_temporal(self.frame_counter);
        let is_keyframe = self.frame_counter.is_multiple_of(30);
        self.frame_counter = self.frame_counter.wrapping_add(1);

        resize_rgba_cover(
            rgba,
            src_w,
            src_h,
            Self::LOW_W,
            Self::LOW_H,
            &mut self.scratch_low,
        );
        if let Some(data) = self
            .low
            .encode_rgba(Self::LOW_W, Self::LOW_H, &self.scratch_low)
        {
            out.push(EncodedFrame {
                codec: VideoCodecId::H264,
                spatial_layer: SpatialLayer::Low,
                temporal_layer,
                is_keyframe,
                timestamp_us,
                data,
            });
        }

        if emit_mid {
            resize_rgba_cover(
                rgba,
                src_w,
                src_h,
                Self::MID_W,
                Self::MID_H,
                &mut self.scratch_mid,
            );
            if let Some(data) = self
                .mid
                .encode_rgba(Self::MID_W, Self::MID_H, &self.scratch_mid)
            {
                out.push(EncodedFrame {
                    codec: VideoCodecId::H264,
                    spatial_layer: SpatialLayer::Mid,
                    temporal_layer,
                    is_keyframe,
                    timestamp_us,
                    data,
                });
            }
        }
        out
    }
}

/// Fast radial background blur (box 3x3 blend outside an inner oval) to cut background bitrate 2–4x
/// while keeping the speaker's face sharp before H.264 / AV1 encoding.
pub fn apply_background_blur_rgba(rgba: &mut [u8], width: usize, height: usize) {
    if width < 3 || height < 3 || rgba.len() < width * height * 4 {
        return;
    }
    let src = rgba.to_vec();
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.48;
    let inv_rx = 1.0 / (width as f32 * 0.34).max(1.0);
    let inv_ry = 1.0 / (height as f32 * 0.42).max(1.0);

    for y in 1..height - 1 {
        let dy = (y as f32 - cy) * inv_ry;
        for x in 1..width - 1 {
            let dx = (x as f32 - cx) * inv_rx;
            let dist2 = dx * dx + dy * dy;
            if dist2 <= 0.85 {
                continue;
            }
            let blend = ((dist2 - 0.85) / 0.75).clamp(0.0, 1.0);
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            for ky in y - 1..=y + 1 {
                for kx in x - 1..=x + 1 {
                    let si = (ky * width + kx) * 4;
                    r += src[si] as u32;
                    g += src[si + 1] as u32;
                    b += src[si + 2] as u32;
                }
            }
            let di = (y * width + x) * 4;
            let br = (r / 9) as f32;
            let bg = (g / 9) as f32;
            let bb = (b / 9) as f32;
            rgba[di] = (src[di] as f32 * (1.0 - blend) + br * blend) as u8;
            rgba[di + 1] = (src[di + 1] as f32 * (1.0 - blend) + bg * blend) as u8;
            rgba[di + 2] = (src[di + 2] as f32 * (1.0 - blend) + bb * blend) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_blur_preserves_center_and_smooths_corners() {
        let (w, h) = (32usize, 24usize);
        let mut img = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let v = if (x + y) % 2 == 0 { 255u8 } else { 0u8 };
                img[i] = v;
                img[i + 1] = v;
                img[i + 2] = v;
                img[i + 3] = 255;
            }
        }
        let before = img.clone();
        apply_background_blur_rgba(&mut img, w, h);

        let center = ((h / 2) * w + (w / 2)) * 4;
        assert_eq!(img[center], before[center], "center face pixel untouched");

        let corner = (w + 1) * 4;
        assert_ne!(img[corner], before[corner], "corner background blurred");
    }

    #[test]
    fn simulcast_encoder_produces_low_and_mid_layers() {
        let mut enc = SimulcastEncoder::new();
        if !enc.is_available() {
            return;
        }
        let src = vec![128u8; 192 * 144 * 4];
        let layers = enc.encode_layers(192, 144, &src, 1_000, true);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].spatial_layer, SpatialLayer::Low);
        assert_eq!(layers[1].spatial_layer, SpatialLayer::Mid);
        assert_eq!(layers[0].temporal_layer, TemporalLayer::Fps7_5);
    }
}
