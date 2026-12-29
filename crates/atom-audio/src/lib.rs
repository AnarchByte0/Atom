pub mod codec;
pub mod denoiser;
pub mod device;
pub mod dsp;
pub mod jitter;
pub mod loopback;
pub mod recorder;
pub mod simd;

pub use codec::{AudioCodec, ImaAdpcmVoiceCodec, Pcm16Codec};
pub use denoiser::{AudioDenoiser, DenoiserMode, ProDenoiser, RNNOISE_FRAME_SIZE, RnNoiseDenoiser};
pub use device::AudioDeviceManager;
pub use dsp::{
    AutomaticGainControl, BinauralHrtf, CaveReverb, CubicResampler, OcclusionLowPass,
    SpatialPanner, UiAnimState, Vad,
};
pub use jitter::{AdaptiveJitterBuffer, JitterPop, wsola_time_stretch};
pub use loopback::AudioLoopback;
pub use recorder::MultiTrackRecorder;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("invalid encoded frame length: {0}")]
    InvalidFrameLen(usize),
    #[error("buffer too small")]
    BufferTooSmall,
}
