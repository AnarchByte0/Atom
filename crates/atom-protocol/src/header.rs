use crate::ProtocolError;

pub const PROTOCOL_VERSION: u8 = 0x1;
pub const HEADER_LEN: usize = 12;
pub const NONCE_LEN: usize = 8;
pub const TAG_LEN: usize = 16;
pub const PACKET_OVERHEAD: usize = HEADER_LEN + NONCE_LEN + TAG_LEN; // 36 bytes
pub const MAX_UDP_PAYLOAD: usize = 1200;
pub const MAX_CIPHERTEXT_LEN: usize = MAX_UDP_PAYLOAD - PACKET_OVERHEAD; // 1164 bytes

pub mod flags {
    pub const DRED_PRESENT: u8 = 0x01;
    pub const MARKER: u8 = 0x02;
    pub const KEY_EPOCH_PARITY: u8 = 0x04;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketType {
    KeepAlive = 0x0,
    Audio = 0x1,
    Video = 0x2,
    Coalesced = 0x3,
    Feedback = 0x4,
    VisibilityUpdate = 0x5,
    StreamControl = 0x6,
}

impl TryFrom<u8> for PacketType {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x0 => Ok(Self::KeepAlive),
            0x1 => Ok(Self::Audio),
            0x2 => Ok(Self::Video),
            0x3 => Ok(Self::Coalesced),
            0x4 => Ok(Self::Feedback),
            0x5 => Ok(Self::VisibilityUpdate),
            0x6 => Ok(Self::StreamControl),
            other => Err(ProtocolError::InvalidPacketType(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamType {
    Audio = 0,
    VideoHead = 1,
    VideoScreen = 2,
    Reserved = 3,
}

impl From<u8> for StreamType {
    fn from(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Audio,
            1 => Self::VideoHead,
            2 => Self::VideoScreen,
            _ => Self::Reserved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioMode {
    Whisper = 0,
    Normal = 1,
    Shout = 2,
    Group = 3,
}

impl TryFrom<u8> for AudioMode {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Whisper),
            1 => Ok(Self::Normal),
            2 => Ok(Self::Shout),
            3 => Ok(Self::Group),
            other => Err(ProtocolError::InvalidField {
                field: "audio_mode",
                value: other,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VideoCodecId {
    H264 = 0,
    Av1 = 1,
}

impl TryFrom<u8> for VideoCodecId {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::H264),
            1 => Ok(Self::Av1),
            other => Err(ProtocolError::InvalidField {
                field: "video_codec",
                value: other,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum SpatialLayer {
    Low = 0,    // 128x96
    Mid = 1,    // 256x192
    High = 2,   // 384x288
    Screen = 3, // In-world screen / projector
}

impl From<u8> for SpatialLayer {
    fn from(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Low,
            1 => Self::Mid,
            2 => Self::High,
            _ => Self::Screen,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum TemporalLayer {
    Fps7_5 = 0,
    Fps15 = 1,
    Fps30 = 2,
    Reserved = 3,
}

impl From<u8> for TemporalLayer {
    fn from(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Fps7_5,
            1 => Self::Fps15,
            2 => Self::Fps30,
            _ => Self::Reserved,
        }
    }
}

/// Video MediaMeta bit layout (32 bits, big-endian):
/// `[ST(2) | Codec(3) | SL(2) | TL(2) | K(1) | Reserved(2) | FrameID(8) | FragIdx(6) | FragCnt(6)]`
/// Note: packs cleanly in 32 bits with identical field ordering to PROTOCOL.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoMeta {
    pub stream_type: StreamType,
    pub codec: VideoCodecId,
    pub spatial_layer: SpatialLayer,
    pub temporal_layer: TemporalLayer,
    pub is_keyframe: bool,
    pub frame_id: u8,
    pub frag_idx: u8,
    pub frag_cnt: u8,
}

impl VideoMeta {
    pub fn to_u32(self) -> u32 {
        ((self.stream_type as u32 & 0x03) << 30)
            | ((self.codec as u32 & 0x07) << 27)
            | ((self.spatial_layer as u32 & 0x03) << 25)
            | ((self.temporal_layer as u32 & 0x03) << 23)
            | ((self.is_keyframe as u32 & 0x01) << 22)
            | ((self.frame_id as u32) << 12)
            | ((self.frag_idx as u32 & 0x3F) << 6)
            | (self.frag_cnt as u32 & 0x3F)
    }

    pub fn from_u32(raw: u32) -> Result<Self, ProtocolError> {
        let stream_type = StreamType::from(((raw >> 30) & 0x03) as u8);
        let codec = VideoCodecId::try_from(((raw >> 27) & 0x07) as u8)?;
        let spatial_layer = SpatialLayer::from(((raw >> 25) & 0x03) as u8);
        let temporal_layer = TemporalLayer::from(((raw >> 23) & 0x03) as u8);
        let is_keyframe = ((raw >> 22) & 0x01) == 1;
        let frame_id = ((raw >> 12) & 0xFF) as u8;
        let frag_idx = ((raw >> 6) & 0x3F) as u8;
        let frag_cnt = (raw & 0x3F) as u8;
        Ok(Self {
            stream_type,
            codec,
            spatial_layer,
            temporal_layer,
            is_keyframe,
            frame_id,
            frag_idx,
            frag_cnt,
        })
    }
}

/// Audio MediaMeta bit layout (32 bits, big-endian):
/// `[ST(2) | Codec(3) | Mode(4) | VadActive(1) | Reserved(2) | TimestampDelta(20)]`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioMeta {
    pub codec: u8, // 0 = Opus 1.5, 1 = PCM16 baseline
    pub mode: AudioMode,
    pub vad_active: bool,
    pub timestamp_delta: u32, // 20 bits
}

impl AudioMeta {
    pub fn to_u32(self) -> u32 {
        ((StreamType::Audio as u32) << 30)
            | ((self.codec as u32 & 0x07) << 27)
            | ((self.mode as u32 & 0x0F) << 23)
            | ((self.vad_active as u32 & 0x01) << 22)
            | (self.timestamp_delta & 0x000F_FFFF)
    }

    pub fn from_u32(raw: u32) -> Result<Self, ProtocolError> {
        let codec = ((raw >> 27) & 0x07) as u8;
        let mode = AudioMode::try_from(((raw >> 23) & 0x0F) as u8)?;
        let vad_active = ((raw >> 22) & 0x01) == 1;
        let timestamp_delta = raw & 0x000F_FFFF;
        Ok(Self {
            codec,
            mode,
            vad_active,
            timestamp_delta,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaMeta {
    Audio(AudioMeta),
    Video(VideoMeta),
    Raw(u32),
}

impl MediaMeta {
    pub fn to_u32(self) -> u32 {
        match self {
            Self::Audio(a) => a.to_u32(),
            Self::Video(v) => v.to_u32(),
            Self::Raw(r) => r,
        }
    }

    pub fn from_raw(packet_type: PacketType, raw: u32) -> Result<Self, ProtocolError> {
        match packet_type {
            PacketType::Audio => Ok(Self::Audio(AudioMeta::from_u32(raw)?)),
            PacketType::Video => Ok(Self::Video(VideoMeta::from_u32(raw)?)),
            _ => Ok(Self::Raw(raw)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub version: u8,
    pub packet_type: PacketType,
    pub flags: u8,
    pub sender_id: u16,
    pub seq: u32,
    pub media_meta: MediaMeta,
}

impl PacketHeader {
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[0] = ((self.version & 0x0F) << 4) | (self.packet_type as u8 & 0x0F);
        out[1] = self.flags;
        out[2..4].copy_from_slice(&self.sender_id.to_be_bytes());
        out[4..8].copy_from_slice(&self.seq.to_be_bytes());
        out[8..12].copy_from_slice(&self.media_meta.to_u32().to_be_bytes());
        out
    }

    pub fn decode(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() < HEADER_LEN {
            return Err(ProtocolError::TooShort {
                got: buf.len(),
                min: HEADER_LEN,
            });
        }
        let version = buf[0] >> 4;
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        let packet_type = PacketType::try_from(buf[0] & 0x0F)?;
        let flags = buf[1];
        let sender_id = u16::from_be_bytes([buf[2], buf[3]]);
        let seq = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let raw_meta = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let media_meta = MediaMeta::from_raw(packet_type, raw_meta)?;
        Ok(Self {
            version,
            packet_type,
            flags,
            sender_id,
            seq,
            media_meta,
        })
    }

    pub fn peek_packet_type(buf: &[u8]) -> Result<(u8, PacketType), ProtocolError> {
        if buf.is_empty() {
            return Err(ProtocolError::TooShort { got: 0, min: 1 });
        }
        let version = buf[0] >> 4;
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        Ok((version, PacketType::try_from(buf[0] & 0x0F)?))
    }
}
