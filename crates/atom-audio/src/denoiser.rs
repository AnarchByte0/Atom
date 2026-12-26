use nnnoiseless::DenoiseState;

pub const RNNOISE_FRAME_SIZE: usize = DenoiseState::FRAME_SIZE; // 480 samples (10 ms @ 48 kHz)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DenoiserMode {
    Off = 0,
    RnNoise = 1,
    DeepFilterPro = 2,
}

pub trait AudioDenoiser: Send {
    fn mode(&self) -> DenoiserMode;
    /// Processes mono 48 kHz PCM16 samples in place. Returns last VAD probability (0.0..=1.0).
    fn process_pcm16(&mut self, samples: &mut [i16]) -> f32;
}

/// Pure-Rust RNNoise denoiser via `nnnoiseless` (lightweight default, ~0% CPU).
pub struct RnNoiseDenoiser {
    state: Box<DenoiseState<'static>>,
    in_buf: Vec<f32>,
    out_buf: Vec<f32>,
}

impl Default for RnNoiseDenoiser {
    fn default() -> Self {
        Self::new()
    }
}

impl RnNoiseDenoiser {
    pub fn new() -> Self {
        Self {
            state: DenoiseState::new(),
            in_buf: vec![0.0; RNNOISE_FRAME_SIZE],
            out_buf: vec![0.0; RNNOISE_FRAME_SIZE],
        }
    }
}

impl AudioDenoiser for RnNoiseDenoiser {
    fn mode(&self) -> DenoiserMode {
        DenoiserMode::RnNoise
    }

    fn process_pcm16(&mut self, samples: &mut [i16]) -> f32 {
        let mut last_vad = 0.0;
        for chunk in samples.chunks_mut(RNNOISE_FRAME_SIZE) {
            // nnnoiseless expects f32 scaled to i16 range (-32768.0..32767.0)
            self.in_buf.fill(0.0);
            for (i, &s) in chunk.iter().enumerate() {
                self.in_buf[i] = s as f32;
            }
            last_vad = self.state.process_frame(&mut self.out_buf, &self.in_buf);
            for (i, s) in chunk.iter_mut().enumerate() {
                *s = self.out_buf[i].round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            }
        }
        last_vad
    }
}
