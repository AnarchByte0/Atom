use crate::{BackendKind, CompatError, IncomingVoice, OutgoingVoice, TransportBackend};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Key, Nonce};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Simple Voice Chat (SVC 2.6.x) UDP magic byte (`-1` signed = `0xFF`).
pub const SVC_MAGIC: u8 = 0xFF;
pub const MAX_SVC_OPUS_LEN: usize = 1024;
const NONCE_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SvcPacketType {
    Mic = 1,
    PlayerSound = 2,
    GroupSound = 3,
    LocationSound = 4,
    Authenticate = 5,
    AuthenticateAck = 6,
    Ping = 7,
    KeepAlive = 8,
    ConnectionCheck = 9,
    ConnectionCheckAck = 10,
}

impl TryFrom<u8> for SvcPacketType {
    type Error = CompatError;

    fn try_from(v: u8) -> Result<Self, Self::Error> {
        match v {
            1 => Ok(Self::Mic),
            2 => Ok(Self::PlayerSound),
            3 => Ok(Self::GroupSound),
            4 => Ok(Self::LocationSound),
            5 => Ok(Self::Authenticate),
            6 => Ok(Self::AuthenticateAck),
            7 => Ok(Self::Ping),
            8 => Ok(Self::KeepAlive),
            9 => Ok(Self::ConnectionCheck),
            10 => Ok(Self::ConnectionCheckAck),
            other => Err(CompatError::InvalidPacketType(other)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvcSessionConfig {
    pub player_uuid: [u8; 16],
    pub secret_uuid: [u8; 16],
}

/// Real SVC 2.6.x AES-128-GCM UDP transport backend.
///
/// - Client -> Server: `[0xFF | player_uuid(16B) | varint(enc_len) | nonce(12B) | AES128-GCM(type | payload)]`
/// - Server -> Client: `[nonce(12B) | AES128-GCM(type | payload)]`
pub struct SvcCompatBackend {
    pub config: SvcSessionConfig,
    cipher: Aes128Gcm,
    nonce_counter: AtomicU64,
    pub needs_connection_check: bool,
    pub authenticated: bool,
}

impl SvcCompatBackend {
    pub fn new(config: SvcSessionConfig) -> Self {
        let key = Key::<Aes128Gcm>::from(config.secret_uuid);
        let cipher = Aes128Gcm::new(&key);
        Self {
            config,
            cipher,
            nonce_counter: AtomicU64::new(1),
            needs_connection_check: false,
            authenticated: false,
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

    fn encrypt_c2s(&self, plaintext: &[u8]) -> Result<Vec<u8>, CompatError> {
        let iv = self.next_nonce();
        let nonce = Nonce::from(iv);
        let ct = self
            .cipher
            .encrypt(&nonce, plaintext)
            .map_err(|_| CompatError::InvalidVersion(0xAE))?;
        let enc_len = NONCE_LEN + ct.len();
        let mut out = Vec::with_capacity(1 + 16 + 5 + enc_len);
        out.push(SVC_MAGIC);
        out.extend_from_slice(&self.config.player_uuid);
        write_varint(enc_len as i32, &mut out);
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    /// Encrypts a server->client packet in exact SVC 2.6.x S2C format:
    /// `[0xFF | varint(enc_len) | nonce(12B) | AES128-GCM(type | payload)]`.
    pub fn encrypt_s2c_for_test(&self, plaintext: &[u8]) -> Vec<u8> {
        let iv = self.next_nonce();
        let nonce = Nonce::from(iv);
        let ct = self.cipher.encrypt(&nonce, plaintext).expect("encrypt");
        let enc_len = NONCE_LEN + ct.len();
        let mut out = Vec::with_capacity(1 + 5 + enc_len);
        out.push(SVC_MAGIC);
        write_varint(enc_len as i32, &mut out);
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        out
    }

    fn decrypt_raw_gcm(&self, enc: &[u8]) -> Result<Vec<u8>, CompatError> {
        if enc.len() < NONCE_LEN + 16 {
            return Err(CompatError::TooShort {
                got: enc.len(),
                min: NONCE_LEN + 16,
            });
        }
        let iv_slice = &enc[..NONCE_LEN];
        let nonce_arr: [u8; NONCE_LEN] = iv_slice
            .try_into()
            .map_err(|_| CompatError::InvalidVersion(0xAD))?;
        let nonce = Nonce::from(nonce_arr);
        self.cipher
            .decrypt(&nonce, &enc[NONCE_LEN..])
            .map_err(|_| CompatError::InvalidVersion(0xAD))
    }

    fn decrypt_payload(&self, raw: &[u8]) -> Result<Vec<u8>, CompatError> {
        if raw.first() == Some(&SVC_MAGIC) {
            // 1) Try exact SVC 2.6.x S2C framing: [0xFF | varint(len) | 12B nonce | ct]
            if let Ok((len, read)) = read_varint(&raw[1..]) {
                let len = len.max(0) as usize;
                let start = 1 + read;
                if start + len <= raw.len()
                    && let Ok(pt) = self.decrypt_raw_gcm(&raw[start..start + len])
                {
                    return Ok(pt);
                }
            }
            // 2) Fallback to C2S framing: [0xFF | uuid(16B) | varint(len) | 12B nonce | ct]
            if raw.len() >= 18
                && let Ok((len, read)) = read_varint(&raw[17..])
            {
                let len = len.max(0) as usize;
                let start = 17 + read;
                if start + len <= raw.len() {
                    return self.decrypt_raw_gcm(&raw[start..start + len]);
                }
            }
        }
        // 3) Raw [12B nonce | ct]
        self.decrypt_raw_gcm(raw)
    }

    /// Builds SVC `AuthenticatePacket` (type 5): `[5 | player_uuid(16B) | secret(16B)]`.
    pub fn encode_authenticate(&self) -> Result<Vec<u8>, CompatError> {
        let mut plain = Vec::with_capacity(33);
        plain.push(SvcPacketType::Authenticate as u8);
        plain.extend_from_slice(&self.config.player_uuid);
        plain.extend_from_slice(&self.config.secret_uuid);
        self.encrypt_c2s(&plain)
    }

    /// Builds SVC `ConnectionCheckPacket` (type 9): `[9]`.
    pub fn encode_connection_check(&self) -> Result<Vec<u8>, CompatError> {
        self.encrypt_c2s(&[SvcPacketType::ConnectionCheck as u8])
    }
}

impl TransportBackend for SvcCompatBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::SvcCompat
    }

    fn encode_audio(&mut self, frame: &OutgoingVoice) -> Result<Vec<u8>, CompatError> {
        if frame.opus_payload.len() > MAX_SVC_OPUS_LEN {
            return Err(CompatError::PayloadTooLarge {
                got: frame.opus_payload.len(),
                max: MAX_SVC_OPUS_LEN,
            });
        }
        // SVC MicPacket: [1 | varint(opus.len()) | opus | seq(i64 BE) | whispering(u8)]
        let mut plain = Vec::with_capacity(16 + frame.opus_payload.len());
        plain.push(SvcPacketType::Mic as u8);
        write_varint(frame.opus_payload.len() as i32, &mut plain);
        plain.extend_from_slice(&frame.opus_payload);
        plain.extend_from_slice(&(frame.sequence as i64).to_be_bytes());
        plain.push(u8::from(frame.whispering));
        self.encrypt_c2s(&plain)
    }

    fn decode_packet(&mut self, raw: &[u8]) -> Result<Option<IncomingVoice>, CompatError> {
        let plain = self.decrypt_payload(raw)?;
        if plain.is_empty() {
            return Err(CompatError::TooShort { got: 0, min: 1 });
        }
        let pkt_type = SvcPacketType::try_from(plain[0])?;
        let mut off = 1usize;

        match pkt_type {
            SvcPacketType::AuthenticateAck => {
                self.needs_connection_check = true;
                Ok(None)
            }
            SvcPacketType::ConnectionCheckAck => {
                self.authenticated = true;
                Ok(None)
            }
            SvcPacketType::KeepAlive
            | SvcPacketType::Ping
            | SvcPacketType::Authenticate
            | SvcPacketType::ConnectionCheck => Ok(None),
            SvcPacketType::PlayerSound => {
                // [channelId(16B) | sender(16B) | varint(len) | opus | seq(i64 BE) | dist(f32 BE) | flags(u8)]
                if plain.len() < off + 32 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + 32,
                    });
                }
                off += 16; // skip channelId
                let mut sender_uuid = [0u8; 16];
                sender_uuid.copy_from_slice(&plain[off..off + 16]);
                off += 16;

                let (opus_len, read) = read_varint(&plain[off..])?;
                off += read;
                let opus_len = opus_len.max(0) as usize;
                if plain.len() < off + opus_len + 13 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + opus_len + 13,
                    });
                }
                let opus_payload = plain[off..off + opus_len].to_vec();
                off += opus_len;
                let sequence = i64::from_be_bytes(plain[off..off + 8].try_into().unwrap()) as u64;
                off += 8;
                let distance_raw = f32::from_be_bytes(plain[off..off + 4].try_into().unwrap());
                off += 4;
                let flags = plain[off];
                let whispering = (flags & 0x01) != 0;
                let distance = if distance_raw.is_finite() && distance_raw > 0.0 {
                    Some(distance_raw)
                } else {
                    None
                };
                Ok(Some(IncomingVoice {
                    sender_uuid,
                    sequence,
                    whispering,
                    distance,
                    position: None,
                    opus_payload,
                }))
            }
            SvcPacketType::GroupSound => {
                // [channelId(16B) | sender(16B) | varint(len) | opus | seq(i64 BE) | flags(u8)]
                if plain.len() < off + 32 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + 32,
                    });
                }
                off += 16;
                let mut sender_uuid = [0u8; 16];
                sender_uuid.copy_from_slice(&plain[off..off + 16]);
                off += 16;

                let (opus_len, read) = read_varint(&plain[off..])?;
                off += read;
                let opus_len = opus_len.max(0) as usize;
                if plain.len() < off + opus_len + 9 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + opus_len + 9,
                    });
                }
                let opus_payload = plain[off..off + opus_len].to_vec();
                off += opus_len;
                let sequence = i64::from_be_bytes(plain[off..off + 8].try_into().unwrap()) as u64;
                Ok(Some(IncomingVoice {
                    sender_uuid,
                    sequence,
                    whispering: false,
                    distance: None,
                    position: None,
                    opus_payload,
                }))
            }
            SvcPacketType::LocationSound => {
                // [channelId(16B) | sender(16B) | x(f64) | y(f64) | z(f64) | varint(len) | opus | seq(i64) | dist(f32) | flags(u8)]
                if plain.len() < off + 32 + 24 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + 32 + 24,
                    });
                }
                off += 16; // skip channelId
                let mut sender_uuid = [0u8; 16];
                sender_uuid.copy_from_slice(&plain[off..off + 16]);
                off += 16;
                let mut position = [0f64; 3];
                for axis in position.iter_mut() {
                    *axis = f64::from_be_bytes(plain[off..off + 8].try_into().unwrap());
                    off += 8;
                }

                let (opus_len, read) = read_varint(&plain[off..])?;
                off += read;
                let opus_len = opus_len.max(0) as usize;
                if plain.len() < off + opus_len + 13 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + opus_len + 13,
                    });
                }
                let opus_payload = plain[off..off + opus_len].to_vec();
                off += opus_len;
                let sequence = i64::from_be_bytes(plain[off..off + 8].try_into().unwrap()) as u64;
                off += 8;
                let distance_raw = f32::from_be_bytes(plain[off..off + 4].try_into().unwrap());
                let distance = if distance_raw.is_finite() && distance_raw > 0.0 {
                    Some(distance_raw)
                } else {
                    None
                };
                Ok(Some(IncomingVoice {
                    sender_uuid,
                    sequence,
                    whispering: false,
                    distance,
                    position: Some(position),
                    opus_payload,
                }))
            }
            SvcPacketType::Mic => {
                let (opus_len, read) = read_varint(&plain[off..])?;
                off += read;
                let opus_len = opus_len.max(0) as usize;
                if plain.len() < off + opus_len + 9 {
                    return Err(CompatError::TooShort {
                        got: plain.len(),
                        min: off + opus_len + 9,
                    });
                }
                let opus_payload = plain[off..off + opus_len].to_vec();
                off += opus_len;
                let sequence = i64::from_be_bytes(plain[off..off + 8].try_into().unwrap()) as u64;
                off += 8;
                let whispering = plain[off] != 0;
                Ok(Some(IncomingVoice {
                    sender_uuid: self.config.player_uuid,
                    sequence,
                    whispering,
                    distance: None,
                    position: None,
                    opus_payload,
                }))
            }
        }
    }

    fn encode_keepalive(&mut self) -> Result<Vec<u8>, CompatError> {
        self.encrypt_c2s(&[SvcPacketType::KeepAlive as u8])
    }
}

pub fn write_varint(value: i32, out: &mut Vec<u8>) {
    let mut v = value as u32;
    loop {
        if (v & !0x7F) == 0 {
            out.push(v as u8);
            return;
        }
        out.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
}

pub fn read_varint(input: &[u8]) -> Result<(i32, usize), CompatError> {
    let mut num_read = 0usize;
    let mut result = 0i32;
    loop {
        if num_read >= input.len() {
            return Err(CompatError::TooShort {
                got: input.len(),
                min: num_read + 1,
            });
        }
        let read = input[num_read];
        let value = (read & 0x7F) as i32;
        result |= value << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            return Err(CompatError::InvalidVersion(0xFE));
        }
        if (read & 0x80) == 0 {
            return Ok((result, num_read));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransportBackend;

    fn test_backend() -> SvcCompatBackend {
        SvcCompatBackend::new(SvcSessionConfig {
            player_uuid: [1u8; 16],
            secret_uuid: [2u8; 16],
        })
    }

    #[test]
    fn location_sound_roundtrip() {
        // Exact SVC 2.6.x LocationSoundPacket.toBytes layout:
        // [4 | channelId | sender | x,y,z f64 BE | byteArray(opus) | seq i64 BE | dist f32 BE | flags | utf category]
        let sender = [9u8; 16];
        let opus = vec![0xAAu8, 0xBB, 0xCC, 0xDD];
        let mut plain = Vec::new();
        plain.push(SvcPacketType::LocationSound as u8);
        plain.extend_from_slice(&[7u8; 16]); // channelId
        plain.extend_from_slice(&sender);
        for v in [10.0f64, 64.0, -3.5] {
            plain.extend_from_slice(&v.to_be_bytes());
        }
        write_varint(opus.len() as i32, &mut plain);
        plain.extend_from_slice(&opus);
        plain.extend_from_slice(&42i64.to_be_bytes());
        plain.extend_from_slice(&17.5f32.to_be_bytes());
        plain.push(0); // flags
        write_varint(0, &mut plain); // empty category utf

        let mut backend = test_backend();
        let wire = backend.encrypt_s2c_for_test(&plain);
        let voice = backend
            .decode_packet(&wire)
            .expect("decode location sound")
            .expect("voice frame");
        assert_eq!(voice.sender_uuid, sender);
        assert_eq!(voice.sequence, 42);
        assert_eq!(voice.opus_payload, opus);
        assert_eq!(voice.distance, Some(17.5));
        assert_eq!(voice.position, Some([10.0, 64.0, -3.5]));
    }

    #[test]
    fn player_sound_roundtrip() {
        let sender = [5u8; 16];
        let opus = vec![1u8, 2, 3];
        let mut plain = Vec::new();
        plain.push(SvcPacketType::PlayerSound as u8);
        plain.extend_from_slice(&[7u8; 16]);
        plain.extend_from_slice(&sender);
        write_varint(opus.len() as i32, &mut plain);
        plain.extend_from_slice(&opus);
        plain.extend_from_slice(&7i64.to_be_bytes());
        plain.extend_from_slice(&24.0f32.to_be_bytes());
        plain.push(0x01); // whisper flag
        write_varint(0, &mut plain);

        let mut backend = test_backend();
        let wire = backend.encrypt_s2c_for_test(&plain);
        let voice = backend
            .decode_packet(&wire)
            .expect("decode player sound")
            .expect("voice frame");
        assert_eq!(voice.sender_uuid, sender);
        assert_eq!(voice.sequence, 7);
        assert!(voice.whispering);
        assert_eq!(voice.distance, Some(24.0));
    }
}

