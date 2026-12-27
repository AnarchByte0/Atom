use crate::{
    Direction, HEADER_LEN, MAX_UDP_PAYLOAD, MediaCipher, NONCE_LEN, PROTOCOL_VERSION, PacketHeader,
    PacketType, ProtocolError, RotatingCipher, TAG_LEN,
};

/// Capability bitmask sent in `ClientHello` over MC TCP.
/// Note: H.265/HEVC is intentionally excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodecCaps(pub u32);

impl CodecCaps {
    pub const H264_HW_ENC: u32 = 1 << 0;
    pub const H264_SW_ENC: u32 = 1 << 1;
    pub const H264_HW_DEC: u32 = 1 << 2;
    pub const H264_SW_DEC: u32 = 1 << 3;
    pub const AV1_HW_ENC: u32 = 1 << 4;
    pub const AV1_HW_DEC: u32 = 1 << 5;
    pub const AV1_DAV1D_DEC: u32 = 1 << 6;
    pub const OPUS_DRED: u32 = 1 << 7;

    pub const UNIVERSAL_BASELINE: u32 =
        Self::H264_SW_ENC | Self::H264_SW_DEC | Self::AV1_DAV1D_DEC | Self::OPUS_DRED;

    #[inline]
    pub fn has(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }

    #[inline]
    pub fn can_encode_av1_hw(self) -> bool {
        self.has(Self::AV1_HW_ENC)
    }

    #[inline]
    pub fn can_decode_av1(self) -> bool {
        self.has(Self::AV1_HW_DEC) || self.has(Self::AV1_DAV1D_DEC)
    }
}

pub struct PacketEnvelope;

impl PacketEnvelope {
    pub fn seal(
        cipher: &MediaCipher,
        direction: Direction,
        header: &PacketHeader,
        explicit_nonce: u64,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let total = HEADER_LEN + NONCE_LEN + plaintext.len() + TAG_LEN;
        if total > MAX_UDP_PAYLOAD {
            return Err(ProtocolError::TooLarge { got: total });
        }
        let hdr_bytes = header.encode();
        let ct = cipher.encrypt(
            direction,
            header.sender_id,
            explicit_nonce,
            &hdr_bytes,
            plaintext,
        )?;
        let mut out = Vec::with_capacity(HEADER_LEN + NONCE_LEN + ct.len());
        out.extend_from_slice(&hdr_bytes);
        out.extend_from_slice(&explicit_nonce.to_be_bytes());
        out.extend_from_slice(&ct);
        Ok(out)
    }

    pub fn open(
        cipher: &MediaCipher,
        direction: Direction,
        packet: &[u8],
    ) -> Result<(PacketHeader, u64, Vec<u8>), ProtocolError> {
        if packet.len() > MAX_UDP_PAYLOAD {
            return Err(ProtocolError::TooLarge { got: packet.len() });
        }
        let min = HEADER_LEN + NONCE_LEN + TAG_LEN;
        if packet.len() < min {
            return Err(ProtocolError::TooShort {
                got: packet.len(),
                min,
            });
        }
        let header = PacketHeader::decode(&packet[..HEADER_LEN])?;
        let nonce_bytes: [u8; 8] = packet[HEADER_LEN..HEADER_LEN + NONCE_LEN]
            .try_into()
            .unwrap();
        let explicit_nonce = u64::from_be_bytes(nonce_bytes);
        let ct = &packet[HEADER_LEN + NONCE_LEN..];
        let pt = cipher.decrypt(
            direction,
            header.sender_id,
            explicit_nonce,
            &packet[..HEADER_LEN],
            ct,
        )?;
        Ok((header, explicit_nonce, pt))
    }

    /// Opens a packet using a dual-epoch [`RotatingCipher`], accepting both the
    /// current and previous `key_epoch` for zero-drop key rotation.
    pub fn open_rotating(
        cipher: &RotatingCipher,
        direction: Direction,
        packet: &[u8],
    ) -> Result<(PacketHeader, u64, Vec<u8>), ProtocolError> {
        if packet.len() > MAX_UDP_PAYLOAD {
            return Err(ProtocolError::TooLarge { got: packet.len() });
        }
        let min = HEADER_LEN + NONCE_LEN + TAG_LEN;
        if packet.len() < min {
            return Err(ProtocolError::TooShort {
                got: packet.len(),
                min,
            });
        }
        let header = PacketHeader::decode(&packet[..HEADER_LEN])?;
        let nonce_bytes: [u8; 8] = packet[HEADER_LEN..HEADER_LEN + NONCE_LEN]
            .try_into()
            .unwrap();
        let explicit_nonce = u64::from_be_bytes(nonce_bytes);
        let ct = &packet[HEADER_LEN + NONCE_LEN..];
        let pt = cipher.decrypt(
            direction,
            header.sender_id,
            explicit_nonce,
            &packet[..HEADER_LEN],
            ct,
        )?;
        Ok((header, explicit_nonce, pt))
    }
}

/// Coalesced audio batch:
/// `[OuterHeader(4B): Version(4b)|Type=0x3(4b), Flags(1B), Count(1B), Reserved(1B)]`
/// repeated: `[EntryLen(2B BE), SealedSenderAudioPacket...]`
pub struct CoalescedBatch;

impl CoalescedBatch {
    pub const OUTER_HEADER_LEN: usize = 4;

    pub fn pack(entries: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut datagrams = Vec::new();
        let mut current = Vec::with_capacity(MAX_UDP_PAYLOAD);
        let mut count: u8 = 0;

        let flush = |out: &mut Vec<Vec<u8>>, buf: &mut Vec<u8>, cnt: &mut u8| {
            if *cnt > 0 {
                buf[2] = *cnt;
                out.push(std::mem::take(buf));
                *cnt = 0;
            }
        };

        for entry in entries {
            if entry.len() > MAX_UDP_PAYLOAD - Self::OUTER_HEADER_LEN - 2 {
                continue;
            }
            if current.is_empty() {
                current.extend_from_slice(&[
                    (PROTOCOL_VERSION << 4) | (PacketType::Coalesced as u8),
                    0,
                    0,
                    0,
                ]);
            }
            if current.len() + 2 + entry.len() > MAX_UDP_PAYLOAD || count == u8::MAX {
                flush(&mut datagrams, &mut current, &mut count);
                current.extend_from_slice(&[
                    (PROTOCOL_VERSION << 4) | (PacketType::Coalesced as u8),
                    0,
                    0,
                    0,
                ]);
            }
            current.extend_from_slice(&(entry.len() as u16).to_be_bytes());
            current.extend_from_slice(entry);
            count += 1;
        }
        flush(&mut datagrams, &mut current, &mut count);
        datagrams
    }

    pub fn unpack(datagram: &[u8]) -> Result<Vec<&[u8]>, ProtocolError> {
        if datagram.len() < Self::OUTER_HEADER_LEN {
            return Err(ProtocolError::TooShort {
                got: datagram.len(),
                min: Self::OUTER_HEADER_LEN,
            });
        }
        let (_, pkt_type) = PacketHeader::peek_packet_type(datagram)?;
        if pkt_type != PacketType::Coalesced {
            return Err(ProtocolError::InvalidCoalesced("unexpected packet type"));
        }
        let count = datagram[2] as usize;
        let mut cursor = Self::OUTER_HEADER_LEN;
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            if cursor + 2 > datagram.len() {
                return Err(ProtocolError::InvalidCoalesced("truncated entry length"));
            }
            let len = u16::from_be_bytes([datagram[cursor], datagram[cursor + 1]]) as usize;
            cursor += 2;
            if cursor + len > datagram.len() {
                return Err(ProtocolError::InvalidCoalesced("truncated entry payload"));
            }
            out.push(&datagram[cursor..cursor + len]);
            cursor += len;
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Feedback {
    pub rtt_est_ms: u16,
    pub loss_permille: u16,
    pub jitter_us: u16,
    pub delay_gradient_us: i16,
    pub rx_budget_kbps: u16,
}

impl Feedback {
    pub const LEN: usize = 10;

    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut b = [0u8; Self::LEN];
        b[0..2].copy_from_slice(&self.rtt_est_ms.to_be_bytes());
        b[2..4].copy_from_slice(&self.loss_permille.to_be_bytes());
        b[4..6].copy_from_slice(&self.jitter_us.to_be_bytes());
        b[6..8].copy_from_slice(&self.delay_gradient_us.to_be_bytes());
        b[8..10].copy_from_slice(&self.rx_budget_kbps.to_be_bytes());
        b
    }

    pub fn decode(b: &[u8]) -> Result<Self, ProtocolError> {
        if b.len() < Self::LEN {
            return Err(ProtocolError::TooShort {
                got: b.len(),
                min: Self::LEN,
            });
        }
        Ok(Self {
            rtt_est_ms: u16::from_be_bytes([b[0], b[1]]),
            loss_permille: u16::from_be_bytes([b[2], b[3]]),
            jitter_us: u16::from_be_bytes([b[4], b[5]]),
            delay_gradient_us: i16::from_be_bytes([b[6], b[7]]),
            rx_budget_kbps: u16::from_be_bytes([b[8], b[9]]),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibilityEntry {
    pub player_id: u16,
    pub screen_px: u16,
    pub occlusion: u8,
    pub flags: u8, // bit 0: hidden_by_user, bit 1: world_screen
    /// Viewer-reported distance to this player in millimeters (0 = unknown).
    pub distance_mm: u32,
    /// Viewer's own audio cutoff distance in millimeters: beyond it the
    /// client's spatial volume is exactly 0, so the SFU may skip sending
    /// audio to this viewer entirely (0 = unknown / never filter).
    pub max_audio_dist_mm: u32,
}

impl VisibilityEntry {
    pub const LEN: usize = 14;
    /// Legacy wire size before distance fields were appended.
    pub const LEGACY_LEN: usize = 6;
    pub const FLAG_HIDDEN_BY_USER: u8 = 1 << 0;
    pub const FLAG_WORLD_SCREEN: u8 = 1 << 1;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VisibilityUpdate {
    pub entries: Vec<VisibilityEntry>,
}

impl VisibilityUpdate {
    pub fn encode(&self) -> Vec<u8> {
        let count = self.entries.len().min(u8::MAX as usize);
        let mut out = Vec::with_capacity(1 + count * VisibilityEntry::LEN);
        out.push(count as u8);
        for e in self.entries.iter().take(count) {
            out.extend_from_slice(&e.player_id.to_be_bytes());
            out.extend_from_slice(&e.screen_px.to_be_bytes());
            out.push(e.occlusion);
            out.push(e.flags);
            out.extend_from_slice(&e.distance_mm.to_be_bytes());
            out.extend_from_slice(&e.max_audio_dist_mm.to_be_bytes());
        }
        out
    }

    pub fn decode(b: &[u8]) -> Result<Self, ProtocolError> {
        if b.is_empty() {
            return Err(ProtocolError::TooShort { got: 0, min: 1 });
        }
        let count = b[0] as usize;
        // Accept both the current 14-byte entries and legacy 6-byte entries
        // (older clients send no distance fields -> never filtered server-side).
        let stride = if b.len() > count * VisibilityEntry::LEN {
            VisibilityEntry::LEN
        } else if b.len() > count * VisibilityEntry::LEGACY_LEN {
            VisibilityEntry::LEGACY_LEN
        } else {
            return Err(ProtocolError::TooShort {
                got: b.len(),
                min: 1 + count * VisibilityEntry::LEGACY_LEN,
            });
        };
        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let off = 1 + i * stride;
            let (distance_mm, max_audio_dist_mm) = if stride == VisibilityEntry::LEN {
                (
                    u32::from_be_bytes(b[off + 6..off + 10].try_into().unwrap()),
                    u32::from_be_bytes(b[off + 10..off + 14].try_into().unwrap()),
                )
            } else {
                (0, 0)
            };
            entries.push(VisibilityEntry {
                player_id: u16::from_be_bytes([b[off], b[off + 1]]),
                screen_px: u16::from_be_bytes([b[off + 2], b[off + 3]]),
                occlusion: b[off + 4],
                flags: b[off + 5],
                distance_mm,
                max_audio_dist_mm,
            });
        }
        Ok(Self { entries })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamControlOpcode {
    PauseVideo = 0x01,
    ResumeVideo = 0x02,
    RequestKeyframe = 0x03,
    SetTargetBitrate = 0x04,
    SetCodec = 0x05,
}

impl TryFrom<u8> for StreamControlOpcode {
    type Error = ProtocolError;

    fn try_from(v: u8) -> Result<Self, Self::Error> {
        match v {
            0x01 => Ok(Self::PauseVideo),
            0x02 => Ok(Self::ResumeVideo),
            0x03 => Ok(Self::RequestKeyframe),
            0x04 => Ok(Self::SetTargetBitrate),
            0x05 => Ok(Self::SetCodec),
            other => Err(ProtocolError::InvalidField {
                field: "stream_control_opcode",
                value: other,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamControl {
    pub opcode: StreamControlOpcode,
    pub target_player_id: u16,
    pub param: u32,
}

impl StreamControl {
    pub const LEN: usize = 7;

    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut b = [0u8; Self::LEN];
        b[0] = self.opcode as u8;
        b[1..3].copy_from_slice(&self.target_player_id.to_be_bytes());
        b[3..7].copy_from_slice(&self.param.to_be_bytes());
        b
    }

    pub fn decode(b: &[u8]) -> Result<Self, ProtocolError> {
        if b.len() < Self::LEN {
            return Err(ProtocolError::TooShort {
                got: b.len(),
                min: Self::LEN,
            });
        }
        Ok(Self {
            opcode: StreamControlOpcode::try_from(b[0])?,
            target_player_id: u16::from_be_bytes([b[1], b[2]]),
            param: u32::from_be_bytes([b[3], b[4], b[5], b[6]]),
        })
    }
}
