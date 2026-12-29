//! Pure-Rust parsers for migrating client settings from Simple Voice Chat (SVC)
//! and Plasmo Voice without pulling in any external TOML/properties dependencies.

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SvcMigratedConfig {
    pub microphone_gain: Option<f32>,
    pub master_volume: Option<f32>,
    pub vad_threshold: Option<f32>,
    pub denoiser_enabled: Option<bool>,
    pub push_to_talk: Option<bool>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PlasmoMigratedConfig {
    pub master_volume: Option<f32>,
    pub microphone_gain: Option<f32>,
    pub vad_threshold: Option<f32>,
    pub push_to_talk: Option<bool>,
}

/// Parses `voicechat-client.properties` from Simple Voice Chat.
pub fn parse_svc_client_props(text: &str) -> SvcMigratedConfig {
    let mut out = SvcMigratedConfig::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "microphone_amplification" => {
                if let Ok(f) = val.parse::<f32>() {
                    out.microphone_gain = Some(f.clamp(0.0, 2.0));
                }
            }
            "voice_chat_volume" => {
                if let Ok(f) = val.parse::<f32>() {
                    out.master_volume = Some(f.clamp(0.0, 2.0));
                }
            }
            "voice_activation_threshold" => {
                if let Ok(db) = val.parse::<f32>() {
                    // Convert dB (-127..0) to linear 0..1 threshold
                    let lin = 10.0f32.powf(db / 20.0).clamp(0.0, 1.0);
                    out.vad_threshold = Some(lin);
                }
            }
            "denoiser" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.denoiser_enabled = Some(b);
                }
            }
            "microphone_activation_type" => {
                out.push_to_talk = Some(val.eq_ignore_ascii_case("PTT"));
            }
            _ => {}
        }
    }
    out
}

/// Parses `voicechat-volumes.properties` (`<uuid>=<volume>`) pairs.
pub fn parse_svc_volumes(text: &str) -> Vec<(String, f32)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.len() < 8 {
            continue;
        }
        if let Ok(vol) = v.trim().parse::<f32>()
            && vol.is_finite()
        {
            out.push((key.to_string(), vol.clamp(0.0, 4.0)));
        }
    }
    out
}

/// Parses relevant fields from Plasmo Voice's `client.toml`.
pub fn parse_plasmo_toml(text: &str) -> PlasmoMigratedConfig {
    let mut out = PlasmoMigratedConfig::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.split('#').next().unwrap_or("").trim().trim_matches('"');
        match key {
            "voice_volume" => {
                if let Ok(f) = val.parse::<f32>() {
                    out.master_volume = Some(f.clamp(0.0, 2.0));
                }
            }
            "mic_gain" | "microphone_volume" => {
                if let Ok(f) = val.parse::<f32>() {
                    out.microphone_gain = Some(f.clamp(0.0, 2.0));
                }
            }
            "activation_threshold" => {
                if let Ok(f) = val.parse::<f32>() {
                    out.vad_threshold = Some(f.clamp(0.0, 1.0));
                }
            }
            "push_to_talk" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.push_to_talk = Some(b);
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_svc_client_and_volumes() {
        let cfg = parse_svc_client_props(
            "# comment\nmicrophone_amplification=1.25\nvoice_chat_volume=0.8\ndenoiser=true\nmicrophone_activation_type=PTT\n",
        );
        assert_eq!(cfg.microphone_gain, Some(1.25));
        assert_eq!(cfg.master_volume, Some(0.8));
        assert_eq!(cfg.denoiser_enabled, Some(true));
        assert_eq!(cfg.push_to_talk, Some(true));

        let vols = parse_svc_volumes("# vols\n12345678-1234-1234-1234-1234567890ab=1.5\nbad=xyz\n");
        assert_eq!(vols.len(), 1);
        assert_eq!(vols[0].1, 1.5);
    }

    #[test]
    fn parses_plasmo_toml_fields() {
        let cfg = parse_plasmo_toml(
            "[voice]\nvoice_volume = 1.1 # comment\nmic_gain = 0.9\nactivation_threshold = 0.05\npush_to_talk = false\n",
        );
        assert_eq!(cfg.master_volume, Some(1.1));
        assert_eq!(cfg.microphone_gain, Some(0.9));
        assert_eq!(cfg.vad_threshold, Some(0.05));
        assert_eq!(cfg.push_to_talk, Some(false));
    }
}
