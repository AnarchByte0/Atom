use crate::CompatError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Atom,
    SvcCompat,
    PlasmoCompat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingVoice {
    pub sequence: u64,
    pub whispering: bool,
    pub opus_payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IncomingVoice {
    pub sender_uuid: [u8; 16],
    pub sequence: u64,
    pub whispering: bool,
    /// Maximum hearing radius in blocks (SVC `voiceChatDistance` for proximity,
    /// `whisperDistance` for whispers, category distance for category sounds).
    /// This is NOT the current sender distance: client volume is
    /// `1 - min(actual_dist, radius) / radius`. `None` = group/static sound
    /// played at full volume regardless of distance.
    pub distance: Option<f32>,
    /// Absolute sender position (SVC LocationSoundPacket only).
    pub position: Option<[f64; 3]>,
    pub opus_payload: Vec<u8>,
}

/// Shared transport abstraction allowing Atom's Rust audio pipeline to talk to
/// native Atom SFU, Simple Voice Chat servers, or Plasmo Voice v2 servers.
pub trait TransportBackend: Send {
    fn kind(&self) -> BackendKind;
    fn encode_audio(&mut self, frame: &OutgoingVoice) -> Result<Vec<u8>, CompatError>;
    fn decode_packet(&mut self, raw: &[u8]) -> Result<Option<IncomingVoice>, CompatError>;
    fn encode_keepalive(&mut self) -> Result<Vec<u8>, CompatError>;
}
