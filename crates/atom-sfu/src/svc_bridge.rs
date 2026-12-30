//! Lightweight, zero-transcode Simple Voice Chat (SVC 2.6.x) UDP bridge for `SfuServer`.
//!
//! Shares the SFU's single UDP socket: Atom datagrams never touch this module beyond a
//! single byte check (`raw.first() == Some(&SVC_MAGIC)`), and Atom->Atom forwarding stays
//! zero-copy. SVC peers speak AES-128-GCM + Opus directly on the same port.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Key, Nonce};
use std::sync::atomic::{AtomicU64, Ordering};

/// SVC 2.6.x UDP magic byte (`-1` signed = `0xFF`).
pub const SVC_MAGIC: u8 = 0xFF;
pub const SVC_PKT_MIC: u8 = 1;
pub const SVC_PKT_PLAYER_SOUND: u8 = 2;
pub const SVC_PKT_GROUP_SOUND: u8 = 3;
pub const SVC_PKT_LOCATION_SOUND: u8 = 4;
pub const SVC_PKT_AUTHENTICATE: u8 = 5;
pub const SVC_PKT_AUTHENTICATE_ACK: u8 = 6;
pub const SVC_PKT_PING: u8 = 7;
pub const SVC_PKT_KEEPALIVE: u8 = 8;
pub const SVC_PKT_CONNECTION_CHECK: u8 = 9;
pub const SVC_PKT_CONNECTION_CHECK_ACK: u8 = 10;

const NONCE_LEN: usize = 12;

/// Per-SVC-peer AES-128-GCM cipher and monotonic counters.
pub struct SvcPeerCrypto {
    pub uuid: [u8; 16],
    pub secret: [u8; 16],
    cipher: Aes128Gcm,
    tx_nonce: AtomicU64,
    tx_seq: AtomicU64,
}

impl SvcPeerCrypto {
    pub fn new(uuid: [u8; 16], secret: [u8; 16]) -> Self {
        let key = Key::<Aes128Gcm>::from(secret);
        Self {
            uuid,
            secret,
            cipher: Aes128Gcm::new(&key),
            tx_nonce: AtomicU64::new(1),
            tx_seq: AtomicU64::new(1),
        }
    }

    /// Decrypts a client->server SVC 2.6.x datagram:
    /// `[0xFF | player_uuid(16B) | varint(enc_len) | nonce(12B) | AES128-GCM(type | payload)]`.
    pub fn decrypt_c2s(&self, raw: &[u8]) -> Option<Vec<u8>> {
        if raw.len() < 18 || raw[0] != SVC_MAGIC {
            return None;
        }
        let (enc_len, read) = read_varint(&raw[17..])?;
        let enc_len = usize::try_from(enc_len).ok()?;
        let start = 17 + read;
        let end = start.checked_add(enc_len)?;
        if end > raw.len() || enc_len < NONCE_LEN + 16 {
            return None;
        }
        let enc = &raw[start..end];
        let nonce_arr: [u8; NONCE_LEN] = enc[..NONCE_LEN].try_into().ok()?;
        let nonce = Nonce::from(nonce_arr);
        self.cipher.decrypt(&nonce, &enc[NONCE_LEN..]).ok()
    }

    /// Encrypts a server->client SVC 2.6.x datagram:
    /// `[0xFF | varint(enc_len) | nonce(12B) | AES128-GCM(type | payload)]`.
    pub fn encrypt_s2c(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
        let ctr = self.tx_nonce.fetch_add(1, Ordering::Relaxed);
        let mut iv = [0u8; NONCE_LEN];
        iv[..4].copy_from_slice(&0x5356_4353u32.to_be_bytes());
        iv[4..12].copy_from_slice(&ctr.to_be_bytes());
        let nonce = Nonce::from(iv);
        let ct = self.cipher.encrypt(&nonce, plaintext).ok()?;
        let enc_len = NONCE_LEN + ct.len();
        let mut out = Vec::with_capacity(1 + 5 + enc_len);
        out.push(SVC_MAGIC);
        write_varint(enc_len as i32, &mut out);
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        Some(out)
    }

    /// Encodes and encrypts an SVC 2.6.x `PlayerSound` (type `2`) S2C packet:
    /// `[2 | channel_id(16B) | sender_uuid(16B) | varint(opus.len) | opus | seq(i64 BE) | dist(f32 BE) | flags(u8)]`.
    pub fn encode_player_sound(
        &self,
        sender_uuid: &[u8; 16],
        opus: &[u8],
        distance: f32,
        whispering: bool,
    ) -> Option<Vec<u8>> {
        let seq = self.tx_seq.fetch_add(1, Ordering::Relaxed) as i64;
        let mut plain = Vec::with_capacity(1 + 32 + 5 + opus.len() + 8 + 4 + 1);
        plain.push(SVC_PKT_PLAYER_SOUND);
        plain.extend_from_slice(sender_uuid); // channel_id = sender_uuid
        plain.extend_from_slice(sender_uuid);
        write_varint(opus.len() as i32, &mut plain);
        plain.extend_from_slice(opus);
        plain.extend_from_slice(&seq.to_be_bytes());
        plain.extend_from_slice(&distance.to_be_bytes());
        plain.push(u8::from(whispering));
        self.encrypt_s2c(&plain)
    }

    /// Encodes and encrypts an SVC 2.6.x `GroupSound` (type `3`) S2C packet:
    /// `[3 | channel_id(16B) | sender_uuid(16B) | varint(opus.len) | opus | seq(i64 BE) | flags(0)]`.
    pub fn encode_group_sound(&self, sender_uuid: &[u8; 16], opus: &[u8]) -> Option<Vec<u8>> {
        let seq = self.tx_seq.fetch_add(1, Ordering::Relaxed) as i64;
        let mut plain = Vec::with_capacity(1 + 32 + 5 + opus.len() + 8 + 1);
        plain.push(SVC_PKT_GROUP_SOUND);
        plain.extend_from_slice(sender_uuid); // channel_id = sender_uuid
        plain.extend_from_slice(sender_uuid);
        write_varint(opus.len() as i32, &mut plain);
        plain.extend_from_slice(opus);
        plain.extend_from_slice(&seq.to_be_bytes());
        plain.push(0);
        self.encrypt_s2c(&plain)
    }

    /// Encodes and encrypts an SVC 2.6.x `LocationSound` (type `4`) S2C packet:
    /// `[4 | channel_id(16B) | sender_uuid(16B) | x(f32 BE) | y(f32 BE) | z(f32 BE) | varint(opus.len) | opus | seq(i64 BE) | dist(f32 BE) | flags(0)]`.
    pub fn encode_location_sound(
        &self,
        channel_uuid: &[u8; 16],
        x: f32,
        y: f32,
        z: f32,
        opus: &[u8],
        distance: f32,
    ) -> Option<Vec<u8>> {
        let seq = self.tx_seq.fetch_add(1, Ordering::Relaxed) as i64;
        let mut plain = Vec::with_capacity(1 + 32 + 12 + 5 + opus.len() + 8 + 4 + 1);
        plain.push(SVC_PKT_LOCATION_SOUND);
        plain.extend_from_slice(channel_uuid);
        plain.extend_from_slice(channel_uuid);
        plain.extend_from_slice(&x.to_be_bytes());
        plain.extend_from_slice(&y.to_be_bytes());
        plain.extend_from_slice(&z.to_be_bytes());
        write_varint(opus.len() as i32, &mut plain);
        plain.extend_from_slice(opus);
        plain.extend_from_slice(&seq.to_be_bytes());
        plain.extend_from_slice(&distance.to_be_bytes());
        plain.push(0);
        self.encrypt_s2c(&plain)
    }
}

/// Extracts the 16-byte player UUID from an SVC C2S datagram header in O(1).
#[inline]
pub fn parse_c2s_uuid(raw: &[u8]) -> Option<[u8; 16]> {
    if raw.len() < 18 || raw[0] != SVC_MAGIC {
        return None;
    }
    raw[1..17].try_into().ok()
}

/// Decodes an SVC 2.6.x `Mic` (type `1`) plaintext payload:
/// `[1 | varint(opus.len) | opus | seq(i64 BE) | whispering(u8)]`.
pub fn decode_mic(plain: &[u8]) -> Option<(&[u8], i64, bool)> {
    if plain.first() != Some(&SVC_PKT_MIC) {
        return None;
    }
    let (opus_len, read) = read_varint(&plain[1..])?;
    let opus_len = usize::try_from(opus_len).ok()?;
    let opus_start = 1 + read;
    let opus_end = opus_start.checked_add(opus_len)?;
    if plain.len() < opus_end + 9 {
        return None;
    }
    let opus = &plain[opus_start..opus_end];
    let seq = i64::from_be_bytes(plain[opus_end..opus_end + 8].try_into().ok()?);
    let whispering = (plain[opus_end + 8] & 0x01) != 0;
    Some((opus, seq, whispering))
}

#[inline]
pub fn encode_simple_ack(pkt_type: u8) -> [u8; 1] {
    [pkt_type]
}

fn read_varint(bytes: &[u8]) -> Option<(i32, usize)> {
    let mut num_read = 0usize;
    let mut result = 0i32;
    loop {
        let b = *bytes.get(num_read)?;
        let value = i32::from(b & 0x7F);
        result |= value << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            return None;
        }
        if (b & 0x80) == 0 {
            return Some((result, num_read));
        }
    }
}

fn write_varint(mut value: i32, out: &mut Vec<u8>) {
    loop {
        let mut temp = (value & 0x7F) as u8;
        value = ((value as u32) >> 7) as i32;
        if value != 0 {
            temp |= 0x80;
        }
        out.push(temp);
        if value == 0 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mic_decode_and_player_sound_roundtrip() {
        let uuid = [0x11u8; 16];
        let secret = [0x22u8; 16];
        let crypto = SvcPeerCrypto::new(uuid, secret);

        // Build C2S Mic packet
        let opus_in = b"opus-frame-123";
        let mut mic_plain = Vec::new();
        mic_plain.push(SVC_PKT_MIC);
        write_varint(opus_in.len() as i32, &mut mic_plain);
        mic_plain.extend_from_slice(opus_in);
        mic_plain.extend_from_slice(&42i64.to_be_bytes());
        mic_plain.push(1); // whispering
        let (opus_out, seq, whisper) = decode_mic(&mic_plain).expect("decode_mic");
        assert_eq!(opus_out, opus_in);
        assert_eq!(seq, 42);
        assert!(whisper);

        // Encrypt C2S and decrypt back
        let iv = [0xAAu8; NONCE_LEN];
        let ct = crypto
            .cipher
            .encrypt(&Nonce::from(iv), mic_plain.as_slice())
            .unwrap();
        let mut raw_c2s = Vec::new();
        raw_c2s.push(SVC_MAGIC);
        raw_c2s.extend_from_slice(&uuid);
        write_varint((NONCE_LEN + ct.len()) as i32, &mut raw_c2s);
        raw_c2s.extend_from_slice(&iv);
        raw_c2s.extend_from_slice(&ct);
        assert_eq!(parse_c2s_uuid(&raw_c2s), Some(uuid));
        assert_eq!(crypto.decrypt_c2s(&raw_c2s).as_deref(), Some(mic_plain.as_slice()));

        // Encode S2C PlayerSound and decrypt back
        let s2c = crypto
            .encode_player_sound(&uuid, opus_in, 48.0, false)
            .expect("encode_player_sound");
        assert_eq!(s2c[0], SVC_MAGIC);
        let (enc_len, read) = read_varint(&s2c[1..]).unwrap();
        let enc = &s2c[1 + read..1 + read + enc_len as usize];
        let pt = crypto
            .cipher
            .decrypt(&Nonce::from(<[u8; NONCE_LEN]>::try_from(&enc[..NONCE_LEN]).unwrap()), &enc[NONCE_LEN..])
            .unwrap();
        assert_eq!(pt[0], SVC_PKT_PLAYER_SOUND);
        assert_eq!(&pt[1..17], &uuid);
        assert_eq!(&pt[17..33], &uuid);
        let (olen, oread) = read_varint(&pt[33..]).unwrap();
        assert_eq!(&pt[33 + oread..33 + oread + olen as usize], opus_in);
    }
}
