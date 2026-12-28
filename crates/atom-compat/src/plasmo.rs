use crate::{BackendKind, CompatError, IncomingVoice, OutgoingVoice, TransportBackend};
use std::time::{SystemTime, UNIX_EPOCH};

/// Plasmo Voice v2 UDP magic (`1318061289` = `0x4E9004E9`).
pub const PLASMO_MAGIC: u32 = 0x4E90_04E9;
pub const MAX_PLASMO_OPUS_LEN: usize = 2048;
/// Plaintext header: `magic(4B BE) | type(u8) | secret(16B UUID) | timestamp_ms(i64 BE)`.
pub const PLASMO_UDP_HEADER_LEN: usize = 4 + 1 + 16 + 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PlasmoPacketType {
    Ping = 0x01,
    PlayerAudio = 0x02,
    SourceAudio = 0x03,
    SelfAudioInfo = 0x04,
}

impl TryFrom<u8> for PlasmoPacketType {
    type Error = CompatError;

    fn try_from(v: u8) -> Result<Self, Self::Error> {
        match v {
            0x01 => Ok(Self::Ping),
            0x02 => Ok(Self::PlayerAudio),
            0x03 => Ok(Self::SourceAudio),
            0x04 => Ok(Self::SelfAudioInfo),
            other => Err(CompatError::InvalidPacketType(other)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlasmoSessionConfig {
    pub player_uuid: [u8; 16],
    pub secret_uuid: [u8; 16],
}

/// Plasmo Voice 2.2.2 wire-accurate UDP transport backend matching
/// `su.plo.voice.proto.packets.udp.PacketUdpCodec`:
/// `[magic(4B BE)=0x4E9004E9 | type(u8) | secret(16B UUID) | timestamp_ms(i64 BE) | payload]`.
pub struct PlasmoCompatBackend {
    pub config: PlasmoSessionConfig,
}

impl PlasmoCompatBackend {
    pub fn new(config: PlasmoSessionConfig) -> Self {
        Self { config }
    }

    fn now_ms() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn write_header(&self, pkt_type: PlasmoPacketType, out: &mut Vec<u8>) {
        out.extend_from_slice(&PLASMO_MAGIC.to_be_bytes());
        out.push(pkt_type as u8);
        out.extend_from_slice(&self.config.secret_uuid);
        out.extend_from_slice(&Self::now_ms().to_be_bytes());
    }

    /// Encodes a `SourceAudioPacket` (`type = 3`, S2C) for unit/integration testing.
    pub fn encode_source_audio_for_test(
        &self,
        source_id: [u8; 16],
        sequence: u64,
        distance: i16,
        opus_payload: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(PLASMO_UDP_HEADER_LEN + 8 + 4 + opus_payload.len() + 19);
        self.write_header(PlasmoPacketType::SourceAudio, &mut out);
        out.extend_from_slice(&(sequence as i64).to_be_bytes());
        out.extend_from_slice(&(opus_payload.len() as i32).to_be_bytes());
        out.extend_from_slice(opus_payload);
        out.extend_from_slice(&source_id);
        out.push(0); // sourceState
        out.extend_from_slice(&distance.to_be_bytes());
        out
    }
}

impl TransportBackend for PlasmoCompatBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::PlasmoCompat
    }

    fn encode_audio(&mut self, frame: &OutgoingVoice) -> Result<Vec<u8>, CompatError> {
        if frame.opus_payload.len() > MAX_PLASMO_OPUS_LEN {
            return Err(CompatError::PayloadTooLarge {
                got: frame.opus_payload.len(),
                max: MAX_PLASMO_OPUS_LEN,
            });
        }
        // PlayerAudioPacket (type = 2, C2S):
        // [seq(i64 BE) | data_len(i32 BE) | data | activation_id(16B UUID) | distance(i16 BE) | stereo(u8)]
        let mut out = Vec::with_capacity(PLASMO_UDP_HEADER_LEN + 8 + 4 + frame.opus_payload.len() + 19);
        self.write_header(PlasmoPacketType::PlayerAudio, &mut out);
        out.extend_from_slice(&(frame.sequence as i64).to_be_bytes());
        out.extend_from_slice(&(frame.opus_payload.len() as i32).to_be_bytes());
        out.extend_from_slice(&frame.opus_payload);
        out.extend_from_slice(&self.config.player_uuid); // proximity activation ID fallback
        let distance: i16 = if frame.whispering { 16 } else { 48 };
        out.extend_from_slice(&distance.to_be_bytes());
        out.push(0); // mono
        Ok(out)
    }

    fn decode_packet(&mut self, raw: &[u8]) -> Result<Option<IncomingVoice>, CompatError> {
        if raw.len() < PLASMO_UDP_HEADER_LEN {
            return Err(CompatError::TooShort {
                got: raw.len(),
                min: PLASMO_UDP_HEADER_LEN,
            });
        }
        let magic = u32::from_be_bytes(raw[..4].try_into().unwrap());
        if magic != PLASMO_MAGIC {
            return Err(CompatError::InvalidVersion(raw[0]));
        }
        let pkt_type = PlasmoPacketType::try_from(raw[4])?;
        let payload = &raw[PLASMO_UDP_HEADER_LEN..];

        match pkt_type {
            PlasmoPacketType::Ping | PlasmoPacketType::SelfAudioInfo => Ok(None),
            PlasmoPacketType::PlayerAudio => {
                // [seq(i64 BE) | data_len(i32 BE) | data | activation_id(16B) | distance(i16 BE) | stereo(u8)]
                if payload.len() < 12 {
                    return Err(CompatError::TooShort {
                        got: payload.len(),
                        min: 12,
                    });
                }
                let sequence = i64::from_be_bytes(payload[..8].try_into().unwrap()) as u64;
                let data_len = i32::from_be_bytes(payload[8..12].try_into().unwrap()).max(0) as usize;
                let min_len = 12 + data_len + 19;
                if payload.len() < min_len {
                    return Err(CompatError::TooShort {
                        got: payload.len(),
                        min: min_len,
                    });
                }
                let opus_payload = payload[12..12 + data_len].to_vec();
                let mut activation_id = [0u8; 16];
                activation_id.copy_from_slice(&payload[12 + data_len..12 + data_len + 16]);
                let dist_off = 12 + data_len + 16;
                let dist_raw = i16::from_be_bytes([payload[dist_off], payload[dist_off + 1]]);
                let distance = (dist_raw > 0).then_some(dist_raw as f32);
                Ok(Some(IncomingVoice {
                    sender_uuid: activation_id,
                    sequence,
                    whispering: dist_raw > 0 && dist_raw <= 16,
                    distance,
                    position: None,
                    opus_payload,
                }))
            }
            PlasmoPacketType::SourceAudio => {
                // [seq(i64 BE) | data_len(i32 BE) | data | source_id(16B) | source_state(u8) | distance(i16 BE)]
                if payload.len() < 12 {
                    return Err(CompatError::TooShort {
                        got: payload.len(),
                        min: 12,
                    });
                }
                let sequence = i64::from_be_bytes(payload[..8].try_into().unwrap()) as u64;
                let data_len = i32::from_be_bytes(payload[8..12].try_into().unwrap()).max(0) as usize;
                let min_len = 12 + data_len + 19;
                if payload.len() < min_len {
                    return Err(CompatError::TooShort {
                        got: payload.len(),
                        min: min_len,
                    });
                }
                let opus_payload = payload[12..12 + data_len].to_vec();
                let mut source_id = [0u8; 16];
                source_id.copy_from_slice(&payload[12 + data_len..12 + data_len + 16]);
                let dist_off = 12 + data_len + 17; // skip sourceState (1B)
                let dist_raw = i16::from_be_bytes([payload[dist_off], payload[dist_off + 1]]);
                let distance = (dist_raw > 0).then_some(dist_raw as f32);
                Ok(Some(IncomingVoice {
                    sender_uuid: source_id,
                    sequence,
                    whispering: false,
                    distance,
                    position: None,
                    opus_payload,
                }))
            }
        }
    }

    fn encode_keepalive(&mut self) -> Result<Vec<u8>, CompatError> {
        // PingPacket (type = 1): [time_ms(i64 BE)]
        let mut out = Vec::with_capacity(PLASMO_UDP_HEADER_LEN + 8);
        self.write_header(PlasmoPacketType::Ping, &mut out);
        out.extend_from_slice(&Self::now_ms().to_be_bytes());
        Ok(out)
    }
}

/// Plasmo Voice v2 TCP UDP-secret handshake helper (`[port(u16 BE) | secret_uuid(16B) | player_uuid(16B)]`).
pub struct PlasmoTcpHandshake;

impl PlasmoTcpHandshake {
    pub const LEN: usize = 2 + 16 + 16;

    pub fn encode_udp_secret_response(port: u16, cfg: &PlasmoSessionConfig) -> [u8; Self::LEN] {
        let mut out = [0u8; Self::LEN];
        out[..2].copy_from_slice(&port.to_be_bytes());
        out[2..18].copy_from_slice(&cfg.secret_uuid);
        out[18..34].copy_from_slice(&cfg.player_uuid);
        out
    }

    pub fn decode_udp_secret_response(raw: &[u8]) -> Result<(u16, PlasmoSessionConfig), CompatError> {
        if raw.len() < Self::LEN {
            return Err(CompatError::TooShort {
                got: raw.len(),
                min: Self::LEN,
            });
        }
        let port = u16::from_be_bytes([raw[0], raw[1]]);
        let mut secret_uuid = [0u8; 16];
        secret_uuid.copy_from_slice(&raw[2..18]);
        let mut player_uuid = [0u8; 16];
        player_uuid.copy_from_slice(&raw[18..34]);
        Ok((
            port,
            PlasmoSessionConfig {
                player_uuid,
                secret_uuid,
            },
        ))
    }

    /// Parses either Plasmo v2 `ConnectionPacket` (`[id(1B) | secret(16B) | ip_len(u16 BE) | ip_utf8 | port(i32 BE)]`)
    /// or the compact 34-byte `[port(u16 BE) | secret(16B) | player_uuid(16B)]` format.
    pub fn decode_connection_packet(
        raw: &[u8],
        fallback_player_uuid: [u8; 16],
    ) -> Result<(String, u16, PlasmoSessionConfig), CompatError> {
        // Plasmo ConnectionPacket: 1 (id) + 16 (secret) + 2 (ipLen) + ipBytes + 4 (port)
        if raw.len() >= 23 {
            let ip_len = u16::from_be_bytes([raw[17], raw[18]]) as usize;
            if 19 + ip_len + 4 == raw.len()
                && let Ok(ip) = std::str::from_utf8(&raw[19..19 + ip_len])
            {
                let p_off = 19 + ip_len;
                let port_i32 = i32::from_be_bytes([
                    raw[p_off],
                    raw[p_off + 1],
                    raw[p_off + 2],
                    raw[p_off + 3],
                ]);
                if (1..=65535).contains(&port_i32) {
                    let mut secret_uuid = [0u8; 16];
                    secret_uuid.copy_from_slice(&raw[1..17]);
                    return Ok((
                        ip.to_string(),
                        port_i32 as u16,
                        PlasmoSessionConfig {
                            player_uuid: fallback_player_uuid,
                            secret_uuid,
                        },
                    ));
                }
            }
        }
        let (port, cfg) = Self::decode_udp_secret_response(raw)?;
        Ok((String::new(), port, cfg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plasmo_tcp_handshake_roundtrip() {
        let cfg = PlasmoSessionConfig {
            player_uuid: [0x11; 16],
            secret_uuid: [0x22; 16],
        };
        let encoded = PlasmoTcpHandshake::encode_udp_secret_response(24454, &cfg);
        let (port, decoded) =
            PlasmoTcpHandshake::decode_udp_secret_response(&encoded).expect("decode");
        assert_eq!(port, 24454);
        assert_eq!(decoded.player_uuid, cfg.player_uuid);
        assert_eq!(decoded.secret_uuid, cfg.secret_uuid);
        assert!(PlasmoTcpHandshake::decode_udp_secret_response(&encoded[..10]).is_err());
    }

    #[test]
    fn plasmo_connection_packet_roundtrip() {
        let ip = b"127.0.0.1";
        let mut raw = Vec::new();
        raw.push(0x01); // ConnectionPacket ID
        raw.extend_from_slice(&[0xAB; 16]); // secret UUID
        raw.extend_from_slice(&(ip.len() as u16).to_be_bytes());
        raw.extend_from_slice(ip);
        raw.extend_from_slice(&24454i32.to_be_bytes());

        let (host, port, cfg) =
            PlasmoTcpHandshake::decode_connection_packet(&raw, [0xCD; 16]).expect("decode");
        assert_eq!(host, "127.0.0.1");
        assert_eq!(port, 24454);
        assert_eq!(cfg.secret_uuid, [0xAB; 16]);
        assert_eq!(cfg.player_uuid, [0xCD; 16]);
    }
}
