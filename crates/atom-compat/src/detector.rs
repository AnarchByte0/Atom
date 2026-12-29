//! Server voice protocol detector and compact Atom handshake builder/parser.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DetectedProtocol {
    None = 0,
    Atom = 1,
    SimpleVoiceChat = 2,
    PlasmoVoice = 3,
}

/// Detects the highest-priority supported voice protocol from advertised Minecraft plugin channels.
/// Priority: `atom:*` > `voicechat:*` > `plasmo:voice*`.
pub fn detect_protocol(channels: &[&str]) -> DetectedProtocol {
    let mut best = DetectedProtocol::None;
    for ch in channels {
        let lower = ch.trim().to_ascii_lowercase();
        if lower.starts_with("atom:") {
            return DetectedProtocol::Atom;
        }
        if lower.starts_with("voicechat:") {
            best = DetectedProtocol::SimpleVoiceChat;
        } else if lower.starts_with("plasmo:voice") && best == DetectedProtocol::None {
            best = DetectedProtocol::PlasmoVoice;
        }
    }
    best
}

/// Builds a compact 5-byte Atom handshake payload: `[protocol_version: u8][codec_caps: u32 LE]`.
pub fn build_atom_handshake(protocol_version: u8, codec_caps: u32) -> [u8; 5] {
    let mut out = [0u8; 5];
    out[0] = protocol_version;
    out[1..5].copy_from_slice(&codec_caps.to_le_bytes());
    out
}

/// Parses a 5-byte Atom handshake payload produced by [`build_atom_handshake`].
pub fn parse_atom_handshake(buf: &[u8]) -> Option<(u8, u32)> {
    if buf.len() < 5 {
        return None;
    }
    let version = buf[0];
    let caps = u32::from_le_bytes([buf[1], buf[2], buf[3], buf[4]]);
    Some((version, caps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detector_respects_protocol_priority() {
        assert_eq!(detect_protocol(&[]), DetectedProtocol::None);
        assert_eq!(detect_protocol(&["plasmo:voice/v2"]), DetectedProtocol::PlasmoVoice);
        assert_eq!(
            detect_protocol(&["plasmo:voice/v2", "voicechat:secret"]),
            DetectedProtocol::SimpleVoiceChat
        );
        assert_eq!(
            detect_protocol(&["voicechat:secret", "atom:handshake"]),
            DetectedProtocol::Atom
        );
    }

    #[test]
    fn handshake_roundtrip() {
        let hs = build_atom_handshake(1, 0x0A0B_0C0D);
        assert_eq!(parse_atom_handshake(&hs), Some((1, 0x0A0B_0C0D)));
        assert_eq!(parse_atom_handshake(&hs[..4]), None);
    }
}
