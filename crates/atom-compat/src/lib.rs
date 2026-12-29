pub mod backend;
pub mod client;
pub mod detector;
pub mod migration;
pub mod plasmo;
pub mod svc;
pub mod tcp_packets;

pub use backend::{BackendKind, IncomingVoice, OutgoingVoice, TransportBackend};
pub use client::CompatUdpClient;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CompatError {
    #[error("packet too short: got {got} bytes, expected at least {min}")]
    TooShort { got: usize, min: usize },
    #[error("invalid packet type byte: {0:#x}")]
    InvalidPacketType(u8),
    #[error("unexpected protocol version: {0}")]
    InvalidVersion(u8),
    #[error("payload exceeds wire limit ({got} > {max})")]
    PayloadTooLarge { got: usize, max: usize },
}
