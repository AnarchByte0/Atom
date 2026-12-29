pub mod config;
pub mod crypto;
pub mod header;
pub mod net;
pub mod packet;

pub use config::{AtomClientConfig, AtomServerConfig};
pub use crypto::{Direction, MediaCipher, ReplayWindow, RotatingCipher, generate_key};
pub use header::{
    AudioMeta, AudioMode, HEADER_LEN, MAX_UDP_PAYLOAD, MediaMeta, NONCE_LEN, PacketHeader,
    PacketType, PROTOCOL_VERSION, SpatialLayer, StreamType, TAG_LEN, TemporalLayer, VideoCodecId,
    VideoMeta, flags,
};
pub use packet::{
    CodecCaps, CoalescedBatch, Feedback, PacketEnvelope, StreamControl, StreamControlOpcode,
    VisibilityEntry, VisibilityUpdate,
};
pub use net::{DEFAULT_RECV_BUF, DEFAULT_SEND_BUF, bind_udp};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("packet too short: got {got} bytes, expected at least {min}")]
    TooShort { got: usize, min: usize },
    #[error("packet exceeds max UDP payload ({MAX_UDP_PAYLOAD} bytes): got {got}")]
    TooLarge { got: usize },
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),
    #[error("invalid packet type: {0}")]
    InvalidPacketType(u8),
    #[error("invalid field value for {field}: {value}")]
    InvalidField { field: &'static str, value: u8 },
    #[error("aead encryption failed")]
    EncryptFailed,
    #[error("aead authentication failed")]
    AuthFailed,
    #[error("replay packet rejected (seq={0})")]
    Replay(u32),
    #[error("invalid coalesced packet: {0}")]
    InvalidCoalesced(&'static str),
}
