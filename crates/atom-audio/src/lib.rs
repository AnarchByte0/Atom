pub mod codec;
pub mod denoiser;
pub mod device;
pub mod dsp;
pub mod jitter;
pub mod loopback;

pub use codec::{AudioCodec, ImaAdpcmVoiceCodec, Pcm16Codec};
pub use denoiser::{AudioDenoiser, DenoiserMode, RNNOISE_FRAME_SIZE, RnNoiseDenoiser};
pub use device::AudioDeviceManager;
pub use dsp::{CaveReverb, OcclusionLowPass, SpatialPanner, Vad};
pub use jitter::{AdaptiveJitterBuffer, JitterPop};
pub use loopback::AudioLoopback;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("invalid encoded frame length: {0}")]
    InvalidFrameLen(usize),
    #[error("buffer too small")]
    BufferTooSmall,
}
