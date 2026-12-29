//! Shared client & server `.properties` configuration parser and validator.
//! Works identically for `atom-sfu-daemon` and Minecraft client/server mods.

use std::fmt::Write;

/// Client configuration (`config/atom.properties`).
#[derive(Debug, Clone, PartialEq)]
pub struct AtomClientConfig {
    pub microphone_gain: f32,
    pub master_volume: f32,
    pub custom_audio_volume: f32,
    pub vad_threshold: f32,
    pub voice_activation_auto: bool,
    pub push_to_talk: bool,
    pub ptt_hold_ms: u32,
    pub rnnoise_enabled: bool,
    pub agc_enabled: bool,
    pub hardware_video_encode: bool,
    pub prefer_av1: bool,
    pub prefer_av1_decode: bool,
    pub send_distance_data: bool,
    pub show_debug_telemetry: bool,
    pub video_max_distance: f32,
}

impl Default for AtomClientConfig {
    fn default() -> Self {
        Self {
            microphone_gain: 1.0,
            master_volume: 1.0,
            custom_audio_volume: 1.0,
            vad_threshold: 0.08,
            voice_activation_auto: true,
            push_to_talk: false,
            ptt_hold_ms: 150,
            rnnoise_enabled: true,
            agc_enabled: true,
            hardware_video_encode: true,
            prefer_av1: false,
            prefer_av1_decode: true,
            send_distance_data: true,
            show_debug_telemetry: false,
            video_max_distance: 48.0,
        }
    }
}

impl AtomClientConfig {
    pub fn from_properties(text: &str) -> Self {
        let mut cfg = Self::default();
        for (k, v) in parse_properties(text) {
            match k {
                "microphoneGain" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.microphone_gain = f.clamp(0.0, 2.0);
                    }
                }
                "masterVolume" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.master_volume = f.clamp(0.0, 2.0);
                    }
                }
                "customAudioVolume" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.custom_audio_volume = f.clamp(0.0, 2.0);
                    }
                }
                "vadThreshold" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.vad_threshold = f.clamp(0.0, 1.0);
                    }
                }
                "voiceActivationAuto" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.voice_activation_auto = b;
                    }
                }
                "pushToTalk" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.push_to_talk = b;
                    }
                }
                "pttHoldMs" => {
                    if let Ok(n) = v.parse::<u32>() {
                        cfg.ptt_hold_ms = n.clamp(0, 500);
                    }
                }
                "rnnoiseEnabled" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.rnnoise_enabled = b;
                    }
                }
                "agcEnabled" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.agc_enabled = b;
                    }
                }
                "hardwareVideoEncode" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.hardware_video_encode = b;
                    }
                }
                "preferAv1" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.prefer_av1 = b;
                    }
                }
                "preferAv1Decode" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.prefer_av1_decode = b;
                    }
                }
                "sendDistanceData" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.send_distance_data = b;
                    }
                }
                "showDebugTelemetry" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.show_debug_telemetry = b;
                    }
                }
                "videoMaxDistance" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.video_max_distance = f.clamp(4.0, 256.0);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn to_properties(&self) -> String {
        let mut s = String::with_capacity(512);
        let _ = writeln!(s, "# Atom client configuration");
        let _ = writeln!(s, "microphoneGain={}", self.microphone_gain);
        let _ = writeln!(s, "masterVolume={}", self.master_volume);
        let _ = writeln!(s, "customAudioVolume={}", self.custom_audio_volume);
        let _ = writeln!(s, "vadThreshold={}", self.vad_threshold);
        let _ = writeln!(s, "voiceActivationAuto={}", self.voice_activation_auto);
        let _ = writeln!(s, "pushToTalk={}", self.push_to_talk);
        let _ = writeln!(s, "pttHoldMs={}", self.ptt_hold_ms);
        let _ = writeln!(s, "rnnoiseEnabled={}", self.rnnoise_enabled);
        let _ = writeln!(s, "agcEnabled={}", self.agc_enabled);
        let _ = writeln!(s, "hardwareVideoEncode={}", self.hardware_video_encode);
        let _ = writeln!(s, "preferAv1={}", self.prefer_av1);
        let _ = writeln!(s, "preferAv1Decode={}", self.prefer_av1_decode);
        let _ = writeln!(s, "sendDistanceData={}", self.send_distance_data);
        let _ = writeln!(s, "showDebugTelemetry={}", self.show_debug_telemetry);
        let _ = writeln!(s, "videoMaxDistance={}", self.video_max_distance);
        s
    }
}

/// Server configuration (`atom-server.properties`).
#[derive(Debug, Clone, PartialEq)]
pub struct AtomServerConfig {
    pub udp_port: u16,
    pub public_host: String,
    pub max_voice_distance: f32,
    pub whisper_distance: f32,
    pub allow_video: bool,
    pub allow_recording: bool,
    pub allow_broadcast: bool,
    pub sculk_activation: bool,
    pub require_voice_mod: bool,
    pub max_player_bitrate_kbps: u32,
    pub max_server_bitrate_mbps: u32,
    pub key_rotation_secs: u64,
}

impl Default for AtomServerConfig {
    fn default() -> Self {
        Self {
            udp_port: 24454,
            public_host: String::new(),
            max_voice_distance: 48.0,
            whisper_distance: 12.0,
            allow_video: true,
            allow_recording: true,
            allow_broadcast: true,
            sculk_activation: false,
            require_voice_mod: false,
            max_player_bitrate_kbps: 400,
            max_server_bitrate_mbps: 50,
            key_rotation_secs: 300,
        }
    }
}

impl AtomServerConfig {
    pub fn from_properties(text: &str) -> Self {
        let mut cfg = Self::default();
        for (k, v) in parse_properties(text) {
            match k {
                "udpPort" => {
                    if let Ok(p) = v.parse::<u16>()
                        && p > 0
                    {
                        cfg.udp_port = p;
                    }
                }
                "publicHost" => cfg.public_host = v.to_string(),
                "maxVoiceDistance" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.max_voice_distance = f.clamp(4.0, 512.0);
                    }
                }
                "whisperDistance" => {
                    if let Ok(f) = v.parse::<f32>()
                        && f.is_finite()
                    {
                        cfg.whisper_distance = f.clamp(1.0, 128.0);
                    }
                }
                "allowVideo" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.allow_video = b;
                    }
                }
                "allowRecording" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.allow_recording = b;
                    }
                }
                "allowBroadcast" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.allow_broadcast = b;
                    }
                }
                "sculkActivation" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.sculk_activation = b;
                    }
                }
                "requireVoiceMod" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.require_voice_mod = b;
                    }
                }
                "maxPlayerBitrateKbps" => {
                    if let Ok(n) = v.parse::<u32>() {
                        cfg.max_player_bitrate_kbps = n;
                    }
                }
                "maxServerBitrateMbps" => {
                    if let Ok(n) = v.parse::<u32>() {
                        cfg.max_server_bitrate_mbps = n;
                    }
                }
                "keyRotationSecs" => {
                    if let Ok(n) = v.parse::<u64>() {
                        cfg.key_rotation_secs = n.max(30);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn to_properties(&self) -> String {
        let mut s = String::with_capacity(512);
        let _ = writeln!(s, "# Atom server configuration");
        let _ = writeln!(s, "udpPort={}", self.udp_port);
        let _ = writeln!(s, "publicHost={}", self.public_host);
        let _ = writeln!(s, "maxVoiceDistance={}", self.max_voice_distance);
        let _ = writeln!(s, "whisperDistance={}", self.whisper_distance);
        let _ = writeln!(s, "allowVideo={}", self.allow_video);
        let _ = writeln!(s, "allowRecording={}", self.allow_recording);
        let _ = writeln!(s, "allowBroadcast={}", self.allow_broadcast);
        let _ = writeln!(s, "sculkActivation={}", self.sculk_activation);
        let _ = writeln!(s, "requireVoiceMod={}", self.require_voice_mod);
        let _ = writeln!(s, "maxPlayerBitrateKbps={}", self.max_player_bitrate_kbps);
        let _ = writeln!(s, "maxServerBitrateMbps={}", self.max_server_bitrate_mbps);
        let _ = writeln!(s, "keyRotationSecs={}", self.key_rotation_secs);
        s
    }
}

fn parse_properties(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|raw| {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            return None;
        }
        let (k, v) = line.split_once('=')?;
        Some((k.trim(), v.trim()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_config_roundtrip_and_clamps() {
        let cfg = AtomClientConfig {
            microphone_gain: 1.4,
            prefer_av1: true,
            ptt_hold_ms: 250,
            ..Default::default()
        };
        let props = cfg.to_properties();
        assert_eq!(AtomClientConfig::from_properties(&props), cfg);

        let clamped = AtomClientConfig::from_properties("# bad values\nmicrophoneGain=99.0\npttHoldMs=9999\n");
        assert_eq!(clamped.microphone_gain, 2.0);
        assert_eq!(clamped.ptt_hold_ms, 500);
    }

    #[test]
    fn server_config_roundtrip_and_clamps() {
        let cfg = AtomServerConfig {
            udp_port: 24455,
            public_host: "play.example.com".into(),
            allow_video: false,
            sculk_activation: true,
            ..Default::default()
        };
        let props = cfg.to_properties();
        assert_eq!(AtomServerConfig::from_properties(&props), cfg);

        let clamped = AtomServerConfig::from_properties("keyRotationSecs=5\nmaxVoiceDistance=1000\n");
        assert_eq!(clamped.key_rotation_secs, 30);
        assert_eq!(clamped.max_voice_distance, 512.0);
    }
}
