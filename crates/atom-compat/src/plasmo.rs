use crate::{BackendKind, CompatError, IncomingVoice, OutgoingVoice, TransportBackend};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Key, Nonce};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Plasmo Voice v2 UDP magic (`0x4E9004E9`).
pub const PLASMO_MAGIC: u32 = 0x4E90_04E9;
pub const MAX_PLASMO_OPUS_LEN: usize = 1024;
const NONCE_LEN: usize = 12;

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

/// Plasmo Voice v2 AES-128-GCM UDP transport backend.
/// Wire layout: `[MAGIC(4B BE)=0x4E9004E9 | nonce(12B) | AES128-GCM(type | payload)]`.
pub struct PlasmoCompatBackend {
    pub config: PlasmoSessionConfig,
    cipher: Aes128Gcm,
    nonce_counter: AtomicU64,
}

impl PlasmoCompatBackend {
    pub fn new(config: PlasmoSessionConfig) -> Self {
        let key = Key::<Aes128Gcm>::from(config.secret_uuid);
        let cipher = Aes128Gcm::new(&key);
        Self {
            config,
            cipher,
            nonce_counter: AtomicU64::new(1),
        }
    }

    fn next_nonce(&self) -> [u8; NONCE_LEN] {
        let ctr = self.nonce_counter.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut iv = [0u8; NONCE_LEN];
        iv[..4].copy_from_slice(&(nanos as u32).to_be_bytes());
        iv[4..12].copy_from_slice(&ctr.to_be_bytes());
        iv
    }

    fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CompatError> {
        let iv = self.next_nonce();
        let nonce = Nonce::from(iv);
        let ct = self
            .cipher
            .encrypt(&nonce, plaintext)
            .map_err(|_| CompatError::InvalidVersion(0xAE))?;
        let mut out = Vec::with_capacity(4 + NONCE_LEN + ct.len());
        out.extend_from_slice(&PLASMO_MAGIC.to_be_bytes());
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    fn decrypt(&self, raw: &[u8]) -> Result<Vec<u8>, CompatError> {
        if raw.len() < 4 + NONCE_LEN + 16 {
            return Err(CompatError::TooShort {
                got: raw.len(),
                min: 4 + NONCE_LEN + 16,
            });
        }
        let magic = u32::from_be_bytes(raw[..4].try_into().unwrap());
        if magic != PLASMO_MAGIC {
            return Err(CompatError::InvalidVersion(raw[0]));
        }
        let nonce_arr: [u8; NONCE_LEN] = raw[4..4 + NONCE_LEN]
            .try_into()
            .map_err(|_| CompatError::InvalidVersion(0xAD))?;
        let nonce = Nonce::from(nonce_arr);
        self.cipher
            .decrypt(&nonce, &raw[4 + NONCE_LEN..])
            .map_err(|_| CompatError::InvalidVersion(0xAD))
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
        let mut plain = Vec::with_capacity(27 + frame.opus_payload.len());
        plain.push(PlasmoPacketType::PlayerAudio as u8);
        plain.extend_from_slice(&self.config.player_uuid);
        plain.extend_from_slice(&frame.sequence.to_be_bytes());
        plain.extend_from_slice(&(frame.opus_payload.len() as u16).to_be_bytes());
        plain.extend_from_slice(&frame.opus_payload);
        self.encrypt(&plain)
    }

    fn decode_packet(&mut self, raw: &[u8]) -> Result<Option<IncomingVoice>, CompatError> {
        let plain = self.decrypt(raw)?;
        if plain.is_empty() {
            return Err(CompatError::TooShort { got: 0, min: 1 });
        }
        let pkt_type = PlasmoPacketType::try_from(plain[0])?;
        match pkt_type {
            PlasmoPacketType::Ping | PlasmoPacketType::SelfAudioInfo => Ok(None),
            PlasmoPacketType::PlayerAudio | PlasmoPacketType::SourceAudio => {
                const HDR_LEN: usize = 27;
                if plain.len() < HDR_LEN {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: HDR_LEN,
                    });
                }
                let mut sender_uuid = [0u8; 16];
                sender_uuid.copy_from_slice(&plain[1..17]);
                let sequence = u64::from_be_bytes(plain[17..25].try_into().unwrap());
                let opus_len = u16::from_be_bytes([plain[25], plain[26]]) as usize;
                if plain.len() < HDR_LEN + opus_len {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: HDR_LEN + opus_len,
                    });
                }
                Ok(Some(IncomingVoice {
                    sender_uuid,
                    sequence,
                    whispering: false,
                    distance: None,
                    position: None,
                    opus_payload: plain[HDR_LEN..HDR_LEN + opus_len].to_vec(),
                }))
            }
        }
    }

    fn encode_keepalive(&mut self) -> Result<Vec<u8>, CompatError> {
        let mut plain = Vec::with_capacity(17);
        plain.push(PlasmoPacketType::Ping as u8);
        plain.extend_from_slice(&self.config.secret_uuid);
        self.encrypt(&plain)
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
