use atom_protocol::{CodecCaps, SpatialLayer, TemporalLayer, VideoCodecId};

#[derive(Debug, Clone)]
pub struct EncodedFrame {
    pub codec: VideoCodecId,
    pub spatial_layer: SpatialLayer,
    pub temporal_layer: TemporalLayer,
    pub is_keyframe: bool,
    pub timestamp_us: u32,
    pub data: Vec<u8>,
}

/// Unified video codec trait for `openh264`, `dav1d`, `Vulkan Video` (Win/Linux), and `VideoToolbox` (macOS).
pub trait VideoCodec: Send {
    fn codec_id(&self) -> VideoCodecId;
    fn request_keyframe(&mut self);
    fn set_target_bitrate_kbps(&mut self, kbps: u32);
    fn encode_i420(
        &mut self,
        width: u32,
        height: u32,
        i420: &[u8],
        timestamp_us: u32,
    ) -> Option<EncodedFrame>;
    fn decode_to_i420(&mut self, encoded: &[u8]) -> Option<(u32, u32, Vec<u8>)>;
}

/// Zero-dependency compact YUV420p + RLE video codec for MSVC / pure-Rust builds
/// without `cmake`/`nasm`/`clang` (`openh264` and `dav1d` drop into the same `VideoCodec` trait in CI).
/// Wire format: `[magic='A' | ver=1 | width(u16 LE) | height(u16 LE) | rle_yuv420_bytes...]`.
/// Quantizes luma/chroma slightly so static webcam frames compress ~8–15× smaller than raw RGBA.
#[derive(Debug, Default)]
pub struct CompactYuvCodec {
    force_keyframe: bool,
    target_kbps: u32,
}

impl CompactYuvCodec {
    pub const MAGIC: u8 = b'A';
    pub const VERSION: u8 = 1;

    pub fn new() -> Self {
        Self {
            force_keyframe: true,
            target_kbps: 250,
        }
    }

    pub fn encode_rgba(&mut self, width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = width as usize;
        let h = height as usize;
        if w == 0 || h == 0 || w > u16::MAX as usize || h > u16::MAX as usize {
            return None;
        }
        if rgba.len() < w * h * 4 {
            return None;
        }
        let cw = w.div_ceil(2);
        let ch = h.div_ceil(2);
        let mut yuv = Vec::with_capacity(w * h + cw * ch * 2);

        // Y plane (quantized to 5-bit steps for strong RLE on webcam backgrounds)
        for py in 0..h {
            let row = py * w * 4;
            for px in 0..w {
                let i = row + px * 4;
                let r = rgba[i] as i32;
                let g = rgba[i + 1] as i32;
                let b = rgba[i + 2] as i32;
                let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
                yuv.push((y.clamp(0, 255) as u8) & 0xF8);
            }
        }
        // U plane (4:2:0)
        for cy in 0..ch {
            let py = (cy * 2).min(h - 1);
            for cx in 0..cw {
                let px = (cx * 2).min(w - 1);
                let i = (py * w + px) * 4;
                let r = rgba[i] as i32;
                let g = rgba[i + 1] as i32;
                let b = rgba[i + 2] as i32;
                let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
                yuv.push((u.clamp(0, 255) as u8) & 0xF0);
            }
        }
        // V plane (4:2:0)
        for cy in 0..ch {
            let py = (cy * 2).min(h - 1);
            for cx in 0..cw {
                let px = (cx * 2).min(w - 1);
                let i = (py * w + px) * 4;
                let r = rgba[i] as i32;
                let g = rgba[i + 1] as i32;
                let b = rgba[i + 2] as i32;
                let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
                yuv.push((v.clamp(0, 255) as u8) & 0xF0);
            }
        }

        let mut out = Vec::with_capacity(6 + yuv.len() / 2);
        out.push(Self::MAGIC);
        out.push(Self::VERSION);
        out.extend_from_slice(&(width as u16).to_le_bytes());
        out.extend_from_slice(&(height as u16).to_le_bytes());
        rle_compress(&yuv, &mut out);
        self.force_keyframe = false;
        Some(out)
    }

    pub fn decode_to_rgba(encoded: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if encoded.len() < 6 || encoded[0] != Self::MAGIC || encoded[1] != Self::VERSION {
            return None;
        }
        let w = u16::from_le_bytes([encoded[2], encoded[3]]) as usize;
        let h = u16::from_le_bytes([encoded[4], encoded[5]]) as usize;
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            return None;
        }
        let cw = w.div_ceil(2);
        let ch = h.div_ceil(2);
        let expected = w * h + cw * ch * 2;
        let yuv = rle_decompress(&encoded[6..], expected)?;
        let u_off = w * h;
        let v_off = u_off + cw * ch;

        let mut rgba = vec![255u8; w * h * 4];
        for py in 0..h {
            let cy = py / 2;
            for px in 0..w {
                let cx = px / 2;
                let y = yuv[py * w + px] as i32 - 16;
                let u = yuv[u_off + cy * cw + cx] as i32 - 128;
                let v = yuv[v_off + cy * cw + cx] as i32 - 128;
                let c = y.max(0) * 298;
                let r = ((c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
                let g = ((c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
                let b = ((c + 516 * u + 128) >> 8).clamp(0, 255) as u8;
                let o = (py * w + px) * 4;
                rgba[o] = r;
                rgba[o + 1] = g;
                rgba[o + 2] = b;
                rgba[o + 3] = 255;
            }
        }
        Some((w as u32, h as u32, rgba))
    }

    pub fn target_bitrate_kbps(&self) -> u32 {
        self.target_kbps
    }
}

fn rle_compress(input: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < input.len() {
        let mut run = 1;
        while i + run < input.len() && run < 128 && input[i + run] == input[i] {
            run += 1;
        }
        if run >= 3 {
            out.push(0x80 | ((run - 1) as u8));
            out.push(input[i]);
            i += run;
        } else {
            let lit_start = i;
            let mut lit = 0;
            while i < input.len() && lit < 128 {
                if i + 2 < input.len()
                    && input[i] == input[i + 1]
                    && input[i] == input[i + 2]
                {
                    break;
                }
                i += 1;
                lit += 1;
            }
            out.push((lit - 1) as u8);
            out.extend_from_slice(&input[lit_start..lit_start + lit]);
        }
    }
}

fn rle_decompress(input: &[u8], max_out: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(max_out);
    let mut i = 0;
    while i < input.len() && out.len() < max_out {
        let ctrl = input[i];
        i += 1;
        if ctrl & 0x80 != 0 {
            let count = (ctrl & 0x7F) as usize + 1;
            if i >= input.len() {
                return None;
            }
            let val = input[i];
            i += 1;
            let n = count.min(max_out - out.len());
            out.resize(out.len() + n, val);
        } else {
            let count = (ctrl & 0x7F) as usize + 1;
            if i + count > input.len() {
                return None;
            }
            let n = count.min(max_out - out.len());
            out.extend_from_slice(&input[i..i + n]);
            i += count;
        }
    }
    if out.len() == max_out {
        Some(out)
    } else {
        None
    }
}

/// Detects baseline platform codec capabilities (`H.264` SW always available; HW & `dav1d` probed at runtime).
pub fn detect_platform_codec_caps() -> CodecCaps {
    let mut caps = CodecCaps(CodecCaps::H264_SW_ENC | CodecCaps::H264_SW_DEC);
    let hw = crate::vulkan_video::probe_hw_video();
    if hw.h264_hw_enc {
        caps.0 |= CodecCaps::H264_HW_ENC;
    }
    if hw.h264_hw_dec {
        caps.0 |= CodecCaps::H264_HW_DEC;
    }
    if hw.av1_hw_enc {
        caps.0 |= CodecCaps::AV1_HW_ENC;
    }
    if hw.av1_hw_dec {
        caps.0 |= CodecCaps::AV1_HW_DEC;
    }
    if crate::av1::is_dav1d_available() {
        caps.0 |= CodecCaps::AV1_DAV1D_DEC;
    }
    caps
}

/// Zero-transcode SFU codec negotiation (`AV1` + `H.264`, never `H.265/HEVC`).
/// Selects `AV1` only when the sender has HW AV1 encode AND every active viewer can decode AV1 (HW or `dav1d`).
pub fn select_best_codec(
    sender_caps: CodecCaps,
    viewer_caps: impl IntoIterator<Item = CodecCaps>,
) -> VideoCodecId {
    if !sender_caps.can_encode_av1_hw() {
        return VideoCodecId::H264;
    }
    for v in viewer_caps {
        if !v.can_decode_av1() {
            return VideoCodecId::H264;
        }
    }
    VideoCodecId::Av1
}

/// Real OpenH264 (BSD-2-Clause) Annex-B H.264 codec for 50+ player scalability.
/// Encodes RGBA8888 / I420 frames into compact H.264 NAL units and decodes them back.
pub struct OpenH264Codec {
    encoder: Option<openh264::encoder::Encoder>,
    decoder: Option<openh264::decoder::Decoder>,
    force_keyframe: bool,
    target_kbps: u32,
    i420_scratch: Vec<u8>,
}

impl Default for OpenH264Codec {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenH264Codec {
    pub fn new() -> Self {
        let encoder = openh264::encoder::Encoder::new().ok();
        let decoder = openh264::decoder::Decoder::new().ok();
        Self {
            encoder,
            decoder,
            force_keyframe: true,
            target_kbps: 250,
            i420_scratch: Vec::new(),
        }
    }

    pub fn is_encoder_available(&self) -> bool {
        self.encoder.is_some()
    }

    pub fn encode_rgba(&mut self, width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = width as usize;
        let h = height as usize;
        if w == 0 || h == 0 || !w.is_multiple_of(2) || !h.is_multiple_of(2) || rgba.len() < w * h * 4
        {
            return None;
        }
        let enc = self.encoder.as_mut()?;
        if self.force_keyframe {
            enc.force_intra_frame();
            self.force_keyframe = false;
        }
        let src = openh264::formats::RgbaSliceU8::new(rgba, (w, h));
        let yuv = openh264::formats::YUVBuffer::from_rgb_source(src);
        let bitstream = enc.encode(&yuv).ok()?;
        let bytes = bitstream.to_vec();
        (!bytes.is_empty()).then_some(bytes)
    }

    pub fn decode_to_rgba(&mut self, encoded: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let dec = self.decoder.as_mut()?;
        let mut last = None;
        for nal in openh264::nal_units(encoded) {
            if let Ok(Some(yuv)) = dec.decode(nal) {
                let (w, h) = openh264::formats::YUVSource::dimensions(&yuv);
                let mut rgba = vec![255u8; w * h * 4];
                yuv.write_rgba8(&mut rgba);
                last = Some((w as u32, h as u32, rgba));
            }
        }
        last
    }
}

impl VideoCodec for OpenH264Codec {
    fn codec_id(&self) -> VideoCodecId {
        VideoCodecId::H264
    }

    fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    fn set_target_bitrate_kbps(&mut self, kbps: u32) {
        self.target_kbps = kbps.clamp(60, 2_000);
    }

    fn encode_i420(
        &mut self,
        width: u32,
        height: u32,
        i420: &[u8],
        timestamp_us: u32,
    ) -> Option<EncodedFrame> {
        let enc = self.encoder.as_mut()?;
        if self.force_keyframe {
            enc.force_intra_frame();
            self.force_keyframe = false;
        }
        let yuv = openh264::formats::YUVBuffer::from_vec(
            i420.to_vec(),
            width as usize,
            height as usize,
        );
        let bitstream = enc.encode(&yuv).ok()?;
        let is_keyframe = matches!(bitstream.frame_type(), openh264::encoder::FrameType::IDR);
        let data = bitstream.to_vec();
        (!data.is_empty()).then_some(EncodedFrame {
            codec: VideoCodecId::H264,
            spatial_layer: SpatialLayer::Mid,
            temporal_layer: TemporalLayer::Fps15,
            is_keyframe,
            timestamp_us,
            data,
        })
    }

    fn decode_to_i420(&mut self, encoded: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let dec = self.decoder.as_mut()?;
        let mut last = None;
        for nal in openh264::nal_units(encoded) {
            if let Ok(Some(yuv)) = dec.decode(nal) {
                let (w, h) = openh264::formats::YUVSource::dimensions(&yuv);
                let (ys, us, vs) = openh264::formats::YUVSource::strides(&yuv);
                let y_plane = openh264::formats::YUVSource::y(&yuv);
                let u_plane = openh264::formats::YUVSource::u(&yuv);
                let v_plane = openh264::formats::YUVSource::v(&yuv);
                self.i420_scratch.clear();
                self.i420_scratch.reserve(w * h * 3 / 2);
                for row in 0..h {
                    self.i420_scratch.extend_from_slice(&y_plane[row * ys..row * ys + w]);
                }
                for row in 0..h / 2 {
                    self.i420_scratch.extend_from_slice(&u_plane[row * us..row * us + w / 2]);
                }
                for row in 0..h / 2 {
                    self.i420_scratch.extend_from_slice(&v_plane[row * vs..row * vs + w / 2]);
                }
                last = Some((w as u32, h as u32, self.i420_scratch.clone()));
            }
        }
        last
    }
}

#[cfg(test)]
mod h264_tests {
    use super::OpenH264Codec;

    #[test]
    fn openh264_encode_decode_roundtrip() {
        let mut codec = OpenH264Codec::new();
        if !codec.is_encoder_available() {
            return;
        }
        let (w, h) = (192u32, 144u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = (x % 255) as u8;
                rgba[i + 1] = (y % 255) as u8;
                rgba[i + 2] = 128;
                rgba[i + 3] = 255;
            }
        }
        let bit = codec.encode_rgba(w, h, &rgba).expect("h264 encode");
        assert!(!bit.is_empty());
        let (dw, dh, out) = codec.decode_to_rgba(&bit).expect("h264 decode");
        assert_eq!((dw, dh), (w, h));
        assert_eq!(out.len(), rgba.len());
    }
}
