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
