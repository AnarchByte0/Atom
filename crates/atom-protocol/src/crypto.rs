use crate::ProtocolError;
use chacha20poly1305::{
    ChaCha20Poly1305, Key, Nonce,
    aead::{Aead, KeyInit, Payload},
};

pub fn generate_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).expect("OS CSPRNG failed");
    key
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    Media = 0x00,
    ClientToServer = 0x01,
    ServerToClient = 0x02,
}

#[derive(Clone)]
pub struct MediaCipher {
    cipher: ChaCha20Poly1305,
    key_epoch: u8,
}

impl MediaCipher {
    pub fn new(key: &[u8; 32], key_epoch: u8) -> Self {
        Self {
            cipher: ChaCha20Poly1305::new(Key::from_slice(key)),
            key_epoch,
        }
    }

    pub fn key_epoch(&self) -> u8 {
        self.key_epoch
    }

    #[inline]
    fn build_nonce(
        key_epoch: u8,
        direction: Direction,
        sender_id: u16,
        explicit_nonce: u64,
    ) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[0] = key_epoch;
        nonce[1] = direction as u8;
        nonce[2..4].copy_from_slice(&sender_id.to_be_bytes());
        nonce[4..12].copy_from_slice(&explicit_nonce.to_be_bytes());
        nonce
    }

    pub fn encrypt(
        &self,
        direction: Direction,
        sender_id: u16,
        explicit_nonce: u64,
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let nonce_bytes = Self::build_nonce(self.key_epoch, direction, sender_id, explicit_nonce);
        self.cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| ProtocolError::EncryptFailed)
    }

    pub fn decrypt(
        &self,
        direction: Direction,
        sender_id: u16,
        explicit_nonce: u64,
        aad: &[u8],
        ciphertext_with_tag: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let nonce_bytes = Self::build_nonce(self.key_epoch, direction, sender_id, explicit_nonce);
        self.cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: ciphertext_with_tag,
                    aad,
                },
            )
            .map_err(|_| ProtocolError::AuthFailed)
    }
}

/// WireGuard-style 64-bit sliding window anti-replay filter.
#[derive(Debug, Clone, Default)]
pub struct ReplayWindow {
    initialized: bool,
    max_seq: u32,
    bitmap: u64,
}

impl ReplayWindow {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `Ok(())` if `seq` is fresh and records it, or `Err(Replay)` if duplicate/too old.
    pub fn check_and_update(&mut self, seq: u32) -> Result<(), ProtocolError> {
        if !self.initialized {
            self.initialized = true;
            self.max_seq = seq;
            self.bitmap = 1;
            return Ok(());
        }

        let diff = seq.wrapping_sub(self.max_seq) as i32;
        if diff > 0 {
            let shift = diff as u32;
            if shift >= 64 {
                self.bitmap = 1;
            } else {
                self.bitmap = (self.bitmap << shift) | 1;
            }
            self.max_seq = seq;
            Ok(())
        } else {
            let behind = (-diff) as u32;
            if behind >= 64 {
                return Err(ProtocolError::Replay(seq));
            }
            let mask = 1u64 << behind;
            if (self.bitmap & mask) != 0 {
                return Err(ProtocolError::Replay(seq));
            }
            self.bitmap |= mask;
            Ok(())
        }
    }
}

/// Dual-epoch rotating cipher allowing seamless 15–30 min `key_epoch` rotation with zero drops.
#[derive(Clone)]
pub struct RotatingCipher {
    current: MediaCipher,
    previous: Option<MediaCipher>,
}

impl RotatingCipher {
    pub fn new(key: &[u8; 32], key_epoch: u8) -> Self {
        Self {
            current: MediaCipher::new(key, key_epoch),
            previous: None,
        }
    }

    pub fn current(&self) -> &MediaCipher {
        &self.current
    }

    pub fn rotate(&mut self, new_key: &[u8; 32], new_epoch: u8) {
        let old = std::mem::replace(&mut self.current, MediaCipher::new(new_key, new_epoch));
        self.previous = Some(old);
    }

    pub fn decrypt(
        &self,
        direction: Direction,
        sender_id: u16,
        explicit_nonce: u64,
        aad: &[u8],
        ciphertext_with_tag: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        if let Ok(pt) = self.current.decrypt(direction, sender_id, explicit_nonce, aad, ciphertext_with_tag) {
            return Ok(pt);
        }
        if let Some(prev) = &self.previous {
            return prev.decrypt(direction, sender_id, explicit_nonce, aad, ciphertext_with_tag);
        }
        Err(ProtocolError::AuthFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_cipher_accepts_previous_and_current_epoch() {
        let k1 = [0x11u8; 32];
        let k2 = [0x22u8; 32];
        let old_sender = MediaCipher::new(&k1, 1);
        let new_sender = MediaCipher::new(&k2, 2);

        let mut rx = RotatingCipher::new(&k1, 1);
        rx.rotate(&k2, 2);

        let ct1 = old_sender.encrypt(Direction::Media, 5, 1, b"aad", b"hello1").unwrap();
        let ct2 = new_sender.encrypt(Direction::Media, 5, 2, b"aad", b"hello2").unwrap();

        assert_eq!(rx.decrypt(Direction::Media, 5, 1, b"aad", &ct1).unwrap(), b"hello1");
        assert_eq!(rx.decrypt(Direction::Media, 5, 2, b"aad", &ct2).unwrap(), b"hello2");
    }
}
