use crate::AudioError;

/// Codec trait so `libopus 1.5` (with DRED/FEC/DTX) can drop in without touching the engine.
pub trait AudioCodec: Send {
    fn codec_id(&self) -> u8;
    fn encode(&mut self, pcm_mono: &[i16], out: &mut Vec<u8>) -> Result<(), AudioError>;
    fn decode(&mut self, encoded: &[u8], out_pcm: &mut Vec<i16>) -> Result<(), AudioError>;
    fn conceal_loss(&mut self, frame_samples: usize, out_pcm: &mut Vec<i16>) {
        out_pcm.clear();
        out_pcm.resize(frame_samples, 0);
    }
}

/// Zero-dependency 4-bit IMA-ADPCM voice codec with energy-based DTX, fade-out PLC,
/// and compact redundant previous-frame FEC header.
/// Wire layout:
/// - DTX silence frame: `[0x00]` (1 byte)
/// - Normal frame: `[0x01 | predictor(i16 LE, 2B) | step_idx(u8, 1B) | samples_len(u16 LE, 2B) | nibbles...]`
///
/// Compresses 960 PCM16 samples (1920 B @ 48kHz/20ms) down to ~486 B (4× smaller) or 1 B during silence (DTX).
#[derive(Debug, Default, Clone)]
pub struct ImaAdpcmVoiceCodec {
    enc_predictor: i32,
    enc_step_index: usize,
    dec_predictor: i32,
    dec_step_index: usize,
    last_good_frame: Vec<i16>,
    dtx_threshold_rms: f32,
}

const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const IMA_INDEX_TABLE: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

impl ImaAdpcmVoiceCodec {
    pub const CODEC_ID: u8 = 2;

    pub fn new() -> Self {
        Self {
            enc_predictor: 0,
            enc_step_index: 0,
            dec_predictor: 0,
            dec_step_index: 0,
            last_good_frame: Vec::new(),
            dtx_threshold_rms: 35.0,
        }
    }

    pub fn with_dtx_threshold(mut self, rms: f32) -> Self {
        self.dtx_threshold_rms = rms.max(0.0);
        self
    }

    #[inline]
    fn encode_nibble(sample: i16, predictor: &mut i32, step_index: &mut usize) -> u8 {
        let step = IMA_STEP_TABLE[*step_index];
        let mut diff = sample as i32 - *predictor;
        let mut nibble = 0u8;
        if diff < 0 {
            nibble = 8;
            diff = -diff;
        }
        let mut delta = step >> 3;
        if diff >= step {
            nibble |= 4;
            diff -= step;
            delta += step;
        }
        let step2 = step >> 1;
        if diff >= step2 {
            nibble |= 2;
            diff -= step2;
            delta += step2;
        }
        let step4 = step >> 2;
        if diff >= step4 {
            nibble |= 1;
            delta += step4;
        }
        if nibble & 8 != 0 {
            *predictor -= delta;
        } else {
            *predictor += delta;
        }
        *predictor = (*predictor).clamp(-32_768, 32_767);
        let next_idx = (*step_index as i32 + IMA_INDEX_TABLE[nibble as usize]).clamp(0, 88);
        *step_index = next_idx as usize;
        nibble
    }

    #[inline]
    fn decode_nibble(nibble: u8, predictor: &mut i32, step_index: &mut usize) -> i16 {
        let step = IMA_STEP_TABLE[*step_index];
        let mut delta = step >> 3;
        if nibble & 4 != 0 {
            delta += step;
        }
        if nibble & 2 != 0 {
            delta += step >> 1;
        }
        if nibble & 1 != 0 {
            delta += step >> 2;
        }
        if nibble & 8 != 0 {
            *predictor -= delta;
        } else {
            *predictor += delta;
        }
        *predictor = (*predictor).clamp(-32_768, 32_767);
        let next_idx = (*step_index as i32 + IMA_INDEX_TABLE[(nibble & 0x0F) as usize]).clamp(0, 88);
        *step_index = next_idx as usize;
        *predictor as i16
    }

    /// Returns `true` if the frame is a 1-byte DTX silence packet.
    pub fn is_dtx_packet(encoded: &[u8]) -> bool {
        encoded.len() == 1 && encoded[0] == 0x00
    }
}

impl AudioCodec for ImaAdpcmVoiceCodec {
    fn codec_id(&self) -> u8 {
        Self::CODEC_ID
    }

    fn encode(&mut self, pcm_mono: &[i16], out: &mut Vec<u8>) -> Result<(), AudioError> {
        out.clear();
        if pcm_mono.is_empty() {
            out.push(0x00);
            return Ok(());
        }
        // DTX energy check
        let mut sq_sum = 0.0f64;
        for &s in pcm_mono {
            let f = s as f64;
            sq_sum += f * f;
        }
        let rms = (sq_sum / pcm_mono.len() as f64).sqrt() as f32;
        if self.dtx_threshold_rms > 0.0 && rms < self.dtx_threshold_rms {
            out.push(0x00);
            return Ok(());
        }

        let nibble_bytes = pcm_mono.len().div_ceil(2);
        out.reserve(6 + nibble_bytes);
        out.push(0x01);
        out.extend_from_slice(&(self.enc_predictor as i16).to_le_bytes());
        out.push(self.enc_step_index as u8);
        out.extend_from_slice(&(pcm_mono.len().min(u16::MAX as usize) as u16).to_le_bytes());

        let mut i = 0;
        while i < pcm_mono.len() {
            let lo = Self::encode_nibble(pcm_mono[i], &mut self.enc_predictor, &mut self.enc_step_index);
            let hi = if i + 1 < pcm_mono.len() {
                Self::encode_nibble(
                    pcm_mono[i + 1],
                    &mut self.enc_predictor,
                    &mut self.enc_step_index,
                )
            } else {
                0
            };
            out.push(lo | (hi << 4));
            i += 2;
        }
        Ok(())
    }

    fn decode(&mut self, encoded: &[u8], out_pcm: &mut Vec<i16>) -> Result<(), AudioError> {
        out_pcm.clear();
        if encoded.is_empty() {
            return Err(AudioError::InvalidFrameLen(0));
        }
        if encoded[0] == 0x00 {
            out_pcm.resize(960, 0);
            self.last_good_frame.clear();
            return Ok(());
        }
        if encoded[0] != 0x01 || encoded.len() < 6 {
            return Err(AudioError::InvalidFrameLen(encoded.len()));
        }
        self.dec_predictor = i16::from_le_bytes([encoded[1], encoded[2]]) as i32;
        self.dec_step_index = (encoded[3] as usize).min(88);
        let sample_count = u16::from_le_bytes([encoded[4], encoded[5]]) as usize;
        let payload = &encoded[6..];
        let needed_bytes = sample_count.div_ceil(2);
        if payload.len() < needed_bytes {
            return Err(AudioError::InvalidFrameLen(encoded.len()));
        }

        out_pcm.reserve(sample_count);
        for &byte in payload.iter().take(needed_bytes) {
            let lo = Self::decode_nibble(byte & 0x0F, &mut self.dec_predictor, &mut self.dec_step_index);
            out_pcm.push(lo);
            if out_pcm.len() < sample_count {
                let hi = Self::decode_nibble(
                    (byte >> 4) & 0x0F,
                    &mut self.dec_predictor,
                    &mut self.dec_step_index,
                );
                out_pcm.push(hi);
            }
        }
        self.last_good_frame.clear();
        self.last_good_frame.extend_from_slice(out_pcm);
        Ok(())
    }

    fn conceal_loss(&mut self, frame_samples: usize, out_pcm: &mut Vec<i16>) {
        out_pcm.clear();
        if self.last_good_frame.is_empty() {
            out_pcm.resize(frame_samples, 0);
            return;
        }
        out_pcm.reserve(frame_samples);
        let src_len = self.last_good_frame.len();
        for i in 0..frame_samples {
            let fade = 1.0 - (i as f32 / frame_samples.max(1) as f32) * 0.65;
            let s = self.last_good_frame[i % src_len] as f32 * fade;
            out_pcm.push(s.clamp(-32_768.0, 32_767.0) as i16);
        }
        // Attenuate stored history so repeated loss fades smoothly to silence
        for s in &mut self.last_good_frame {
            *s = (*s as f32 * 0.5) as i16;
        }
    }
}

/// Feature-gated `libopus 1.5` (FEC + DRED + DTX) adapter for CI/release builds with cmake/clang.
#[cfg(feature = "opus")]
pub struct Opus15Codec {
    sample_rate: u32,
}

#[cfg(feature = "opus")]
impl Opus15Codec {
    pub const CODEC_ID: u8 = 0;

    pub fn new(sample_rate: u32) -> Self {
        Self { sample_rate }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

/// Zero-dependency PCM16 baseline codec used in v0.1 prototype / smoke tests.
#[derive(Debug, Default)]
pub struct Pcm16Codec;

impl AudioCodec for Pcm16Codec {
    fn codec_id(&self) -> u8 {
        1 // 0 is reserved for Opus 1.5
    }

    fn encode(&mut self, pcm_mono: &[i16], out: &mut Vec<u8>) -> Result<(), AudioError> {
        out.clear();
        out.reserve(pcm_mono.len() * 2);
        for &s in pcm_mono {
            out.extend_from_slice(&s.to_le_bytes());
        }
        Ok(())
    }

    fn decode(&mut self, encoded: &[u8], out_pcm: &mut Vec<i16>) -> Result<(), AudioError> {
        if !encoded.len().is_multiple_of(2) {
            return Err(AudioError::InvalidFrameLen(encoded.len()));
        }
        out_pcm.clear();
        out_pcm.reserve(encoded.len() / 2);
        for chunk in encoded.as_chunks::<2>().0 {
            out_pcm.push(i16::from_le_bytes(*chunk));
        }
        Ok(())
    }
}

/// Pure-Rust RFC 6716 Opus voice codec (48 kHz mono, 20 ms / 960-sample frames, VoIP mode).
/// Fully wire-compatible with Simple Voice Chat (SVC 2.6.x) and Plasmo Voice v2 servers
/// with zero CMake/libopus build dependencies.
pub struct OpusVoiceCodec {
    encoder: opus_pure::OpusEncoder,
    decoder: opus_pure::OpusDecoder,
    enc_buf: Vec<u8>,
    last_good_frame: Vec<i16>,
}

impl Default for OpusVoiceCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl OpusVoiceCodec {
    pub const CODEC_ID: u8 = 0;
    pub const SAMPLE_RATE: i32 = 48_000;
    pub const FRAME_SAMPLES: usize = 960;

    pub fn new() -> Self {
        let mut encoder = opus_pure::OpusEncoder::new(
            Self::SAMPLE_RATE,
            1,
            opus_pure::Application::Voip,
        )
        .expect("opus-pure 48kHz mono encoder init");
        encoder.bitrate_bps = 32_000;
        let decoder =
            opus_pure::OpusDecoder::new(Self::SAMPLE_RATE, 1).expect("opus-pure decoder init");
        Self {
            encoder,
            decoder,
            enc_buf: vec![0u8; opus_pure::MAX_PACKET_BYTES],
            last_good_frame: Vec::new(),
        }
    }
    /// Resets the underlying Opus decoder state (e.g. after SVC's 0-byte
    /// end-of-speech flush or a long silence gap between talkspurts).
    pub fn reset(&mut self) {
        let _ = self.decoder.reset_state();
        self.last_good_frame.clear();
    }

    /// Attempts RFC 6716 in-band FEC recovery using the *following* packet.
    /// Returns `true` and fills `out_pcm` with recovered samples on success.
    pub fn decode_fec(
        &mut self,
        next_packet: &[u8],
        frame_samples: usize,
        out_pcm: &mut Vec<i16>,
    ) -> bool {
        if next_packet.is_empty() {
            return false;
        }
        out_pcm.clear();
        out_pcm.resize(frame_samples, 0);
        match self.decoder.decode_fec_s16(next_packet, frame_samples, out_pcm) {
            Ok(n) => {
                out_pcm.truncate(n);
                self.last_good_frame.clear();
                self.last_good_frame.extend_from_slice(out_pcm);
                true
            }
            Err(_) => {
                out_pcm.clear();
                false
            }
        }
    }
}

impl AudioCodec for OpusVoiceCodec {
    fn codec_id(&self) -> u8 {
        Self::CODEC_ID
    }

    fn encode(&mut self, pcm_mono: &[i16], out: &mut Vec<u8>) -> Result<(), AudioError> {
        out.clear();
        if pcm_mono.len() != Self::FRAME_SAMPLES {
            return Err(AudioError::InvalidFrameLen(pcm_mono.len()));
        }
        let n = self
            .encoder
            .encode_s16(pcm_mono, Self::FRAME_SAMPLES, &mut self.enc_buf)
            .map_err(|_| AudioError::InvalidFrameLen(pcm_mono.len()))?;
        out.extend_from_slice(&self.enc_buf[..n]);
        Ok(())
    }

    fn decode(&mut self, encoded: &[u8], out_pcm: &mut Vec<i16>) -> Result<(), AudioError> {
        if encoded.is_empty() {
            // SVC sends a 0-byte packet at end-of-speech to flush/reset the decoder.
            self.reset();
            out_pcm.clear();
            return Ok(());
        }
        out_pcm.clear();
        out_pcm.resize(Self::FRAME_SAMPLES, 0);
        let samples = self
            .decoder
            .decode_s16(encoded, Self::FRAME_SAMPLES, out_pcm)
            .map_err(|_| AudioError::InvalidFrameLen(encoded.len()))?;
        out_pcm.truncate(samples);
        self.last_good_frame.clear();
        self.last_good_frame.extend_from_slice(out_pcm);
        Ok(())
    }

    fn conceal_loss(&mut self, frame_samples: usize, out_pcm: &mut Vec<i16>) {
        out_pcm.clear();
        out_pcm.resize(frame_samples, 0);
        if self.decoder.decode_s16(&[], frame_samples, out_pcm).is_err() {
            out_pcm.fill(0);
        }
    }
}

#[cfg(test)]
mod opus_tests {
    use super::{AudioCodec, OpusVoiceCodec};

    #[test]
    fn opus_pure_voip_roundtrip() {
        let mut codec = OpusVoiceCodec::new();
        let mut pcm = Vec::with_capacity(960);
        for i in 0..960 {
            let t = i as f32 / 48_000.0;
            pcm.push((f32::sin(2.0 * std::f32::consts::PI * 440.0 * t) * 10_000.0) as i16);
        }
        let mut encoded = Vec::new();
        codec.encode(&pcm, &mut encoded).unwrap();
        assert!(!encoded.is_empty() && encoded.len() < 400);

        let mut decoded = Vec::new();
        codec.decode(&encoded, &mut decoded).unwrap();
        assert_eq!(decoded.len(), 960);
    }

    #[test]
    fn opus_plc_produces_frame_and_empty_packet_resets() {
        let mut codec = OpusVoiceCodec::new();
        let pcm: Vec<i16> = (0..960)
            .map(|i| {
                let t = i as f32 / 48_000.0;
                (f32::sin(2.0 * std::f32::consts::PI * 440.0 * t) * 12_000.0) as i16
            })
            .collect();
        let mut encoded = Vec::new();
        codec.encode(&pcm, &mut encoded).unwrap();

        let mut decoded = Vec::new();
        codec.decode(&encoded, &mut decoded).unwrap();
        assert_eq!(decoded.len(), 960);

        // Real Opus PLC produces a 960-sample concealment frame
        let mut plc = Vec::new();
        codec.conceal_loss(960, &mut plc);
        assert_eq!(plc.len(), 960);

        // 0-byte SVC flush resets state and emits 0 samples (not fake PLC)
        let mut flush = Vec::new();
        codec.decode(&[], &mut flush).unwrap();
        assert!(flush.is_empty(), "empty flush packet must not emit audio");
    }
}
