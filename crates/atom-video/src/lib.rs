pub mod camera;
pub mod codec;
pub mod fragment;
pub mod motion;
pub mod pipeline;
#[cfg(target_os = "windows")]
mod win_shared_camera;

pub use camera::{CameraCapture, apply_rgba_face_mask, list_camera_devices, resize_rgba_cover};
pub use codec::{CompactYuvCodec, EncodedFrame, OpenH264Codec, VideoCodec, select_best_codec};
pub use fragment::{VideoFragment, VideoFragmenter, VideoReassembler};
pub use motion::DynamicFpsController;
pub use pipeline::{Yuv420Frame, apply_circular_face_mask_and_blur};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum VideoError {
    #[error("frame too large to fragment ({got} bytes, max {max})")]
    FrameTooLarge { got: usize, max: usize },
    #[error("invalid fragment metadata")]
    InvalidFragment,
}
