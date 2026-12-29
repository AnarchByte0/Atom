#[cfg(target_os = "windows")]
pub mod amf_hw;
pub mod av1;
pub mod camera;
pub mod codec;
pub mod fragment;
pub mod hw_codec;
#[cfg(target_os = "windows")]
pub mod hw_vendors;
#[cfg(target_os = "linux")]
pub mod linux_hw;
pub mod lipsync;
#[cfg(target_os = "macos")]
pub mod macos_hw;
#[cfg(target_os = "windows")]
pub mod mf_hw;
pub mod motion;
#[cfg(target_os = "windows")]
pub mod nvenc_native;
pub mod pipeline;
#[cfg(target_os = "windows")]
pub mod qsv_hw;
pub mod screen;
pub mod simulcast;
pub mod vulkan_video;
#[cfg(target_os = "windows")]
mod win_shared_camera;

pub use av1::{Av1Decoder, SoftwareAv1Encoder, is_dav1d_available};
pub use camera::{CameraCapture, apply_rgba_face_mask, list_camera_devices, resize_rgba_cover};
pub use codec::{
    CompactYuvCodec, EncodedFrame, OpenH264Codec, VideoCodec, detect_platform_codec_caps,
    select_best_codec,
};
pub use fragment::{VideoFragment, VideoFragmenter, VideoReassembler};
pub use hw_codec::{
    HwVideoBackend, VideoCodecPipeline, detect_hw_backend, has_hw_av1_encode, is_hw_encode_enabled,
    is_prefer_av1, is_prefer_av1_decode, rgba_to_abgr_in_place, set_hw_encode_enabled,
    set_prefer_av1, set_prefer_av1_decode, yuv420_to_abgr_fast,
};
pub use lipsync::{AvLipSync, LipSyncAction};
pub use motion::DynamicFpsController;
pub use pipeline::{Yuv420Frame, apply_circular_face_mask_and_blur};
pub use screen::InWorldScreenManager;
pub use simulcast::{SimulcastEncoder, apply_background_blur_rgba};
pub use vulkan_video::{HwProbeResult, probe_hw_video};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum VideoError {
    #[error("frame too large to fragment ({got} bytes, max {max})")]
    FrameTooLarge { got: usize, max: usize },
    #[error("invalid fragment metadata")]
    InvalidFragment,
}
