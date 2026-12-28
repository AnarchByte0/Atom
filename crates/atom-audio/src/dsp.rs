use atom_protocol::AudioMode;

/// 1-pole IIR low-pass filter to muffle voices behind walls.
#[derive(Debug, Clone)]
pub struct OcclusionLowPass {
    prev: f32,
}

impl Default for OcclusionLowPass {
    fn default() -> Self {
        Self::new()
    }
}

impl OcclusionLowPass {
    pub fn new() -> Self {
        Self { prev: 0.0 }
    }

    /// `occlusion`: `0.0` (clear line of sight) to `1.0` (thick wall).
    pub fn process(&mut self, samples: &mut [f32], occlusion: f32) {
        let occ = occlusion.clamp(0.0, 1.0);
        if occ <= 0.001 {
            return;
        }
        // alpha goes from 1.0 (bypass) down to 0.05 (heavily muffled behind solid walls)
        let alpha = 1.0 - (occ * 0.95);
        let gain = 1.0 - (occ * 0.80);
        for s in samples.iter_mut() {
            self.prev += alpha * (*s - self.prev);
            *s = self.prev * gain;
        }
    }
}

/// 4-comb damped Schroeder reverb for warm, spacious caves and rooms (matches SPR feel).
#[derive(Debug, Clone)]
pub struct CaveReverb {
    bufs: [Vec<f32>; 4],
    idxs: [usize; 4],
    lp: [f32; 4],
}

impl CaveReverb {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        Self {
            bufs: [
                vec![0.0; (sr * 0.0297).max(1.0) as usize],
                vec![0.0; (sr * 0.0371).max(1.0) as usize],
                vec![0.0; (sr * 0.0411).max(1.0) as usize],
                vec![0.0; (sr * 0.0437).max(1.0) as usize],
            ],
            idxs: [0; 4],
            lp: [0.0; 4],
        }
    }

    /// `room_size`: `0.0` (open air) to `1.0` (deep cave).
    pub fn process(&mut self, samples: &mut [f32], room_size: f32) {
        let room = room_size.clamp(0.0, 1.0);
        if room <= 0.01 {
            return;
        }
        let feedback = 0.28 + room * 0.48;
        let damp = 0.32;
        let wet = room * 0.36;
        let dry = 1.0 - wet * 0.25;
        let decays = [1.0f32, 0.96, 0.92, 0.88];
        for s in samples.iter_mut() {
            let dry_in = *s;
            let mut sum = 0.0f32;
            for c in 0..4 {
                let idx = self.idxs[c];
                let out = self.bufs[c][idx];
                self.lp[c] = out * (1.0 - damp) + self.lp[c] * damp;
                self.bufs[c][idx] = dry_in + self.lp[c] * (feedback * decays[c]);
                self.idxs[c] = (idx + 1) % self.bufs[c].len();
                sum += out;
            }
            *s = dry_in * dry + (sum * 0.25) * wet;
        }
    }
}

/// True stereo decorrelated 4-comb damped Schroeder reverb + early reflections
/// for warm, wide 3D caves and rooms (matches Sound Physics Remastered ambience).
#[derive(Debug, Clone)]
pub struct StereoCaveReverb {
    bufs_l: [Vec<f32>; 4],
    bufs_r: [Vec<f32>; 4],
    idxs_l: [usize; 4],
    idxs_r: [usize; 4],
    lp_l: [f32; 4],
    lp_r: [f32; 4],
    early_buf: Vec<f32>,
    early_idx: usize,
}

impl StereoCaveReverb {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        Self {
            bufs_l: [
                vec![0.0; (sr * 0.0297).max(1.0) as usize],
                vec![0.0; (sr * 0.0371).max(1.0) as usize],
                vec![0.0; (sr * 0.0411).max(1.0) as usize],
                vec![0.0; (sr * 0.0437).max(1.0) as usize],
            ],
            bufs_r: [
                vec![0.0; (sr * 0.0313).max(1.0) as usize],
                vec![0.0; (sr * 0.0389).max(1.0) as usize],
                vec![0.0; (sr * 0.0427).max(1.0) as usize],
                vec![0.0; (sr * 0.0461).max(1.0) as usize],
            ],
            idxs_l: [0; 4],
            idxs_r: [0; 4],
            lp_l: [0.0; 4],
            lp_r: [0.0; 4],
            early_buf: vec![0.0; (sr * 0.022).max(2.0) as usize],
            early_idx: 0,
        }
    }

    /// Processes a mono source sample into stereo reverb send `(wet_l, wet_r)`.
    #[inline]
    pub fn process_stereo(&mut self, input: f32, room_size: f32) -> (f32, f32) {
        let room = room_size.clamp(0.0, 1.0);
        if room <= 0.01 {
            return (0.0, 0.0);
        }
        let elen = self.early_buf.len();
        let tap_l = (elen / 2).max(1);
        let tap_r = (elen * 3 / 4).max(1);
        let er_l = self.early_buf[(self.early_idx + elen - tap_l) % elen] * 0.30;
        let er_r = self.early_buf[(self.early_idx + elen - tap_r) % elen] * 0.30;
        self.early_buf[self.early_idx] = input;
        self.early_idx = (self.early_idx + 1) % elen;

        let feedback = 0.30 + room * 0.50;
        let damp = 0.34;
        let decays = [1.0f32, 0.96, 0.92, 0.88];
        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        for c in 0..4 {
            let il = self.idxs_l[c];
            let ol = self.bufs_l[c][il];
            self.lp_l[c] = ol * (1.0 - damp) + self.lp_l[c] * damp;
            self.bufs_l[c][il] = input + self.lp_l[c] * (feedback * decays[c]);
            self.idxs_l[c] = (il + 1) % self.bufs_l[c].len();
            sum_l += ol;

            let ir = self.idxs_r[c];
            let or_ = self.bufs_r[c][ir];
            self.lp_r[c] = or_ * (1.0 - damp) + self.lp_r[c] * damp;
            self.bufs_r[c][ir] = input + self.lp_r[c] * (feedback * decays[c]);
            self.idxs_r[c] = (ir + 1) % self.bufs_r[c].len();
            sum_r += or_;
        }
        let wet = room * 0.42;
        ((sum_l * 0.25 + er_l) * wet, (sum_r * 0.25 + er_r) * wet)
    }
}

/// Simple proximity attenuation and stereo panning.
#[derive(Debug, Clone, Copy)]
pub struct SpatialPanner;

impl SpatialPanner {
    pub fn max_distance(mode: AudioMode) -> f32 {
        match mode {
            AudioMode::Whisper => 6.0,
            AudioMode::Normal => 24.0,
            AudioMode::Shout => 64.0,
            AudioMode::Group => f32::INFINITY,
        }
    }

    /// Returns `(left_gain, right_gain)`. `pan` in `-1.0..=1.0` (left..right).
    pub fn compute_gains(mode: AudioMode, distance: f32, pan: f32) -> (f32, f32) {
        if mode == AudioMode::Group {
            return (1.0, 1.0);
        }
        let max_d = Self::max_distance(mode);
        if distance >= max_d {
            return (0.0, 0.0);
        }
        let norm = (distance / max_d).clamp(0.0, 1.0);
        let atten = (1.0 - norm) * (1.0 - norm);
        let p = pan.clamp(-1.0, 1.0);
        let left = atten * ((1.0 - p) * 0.5).sqrt();
        let right = atten * ((1.0 + p) * 0.5).sqrt();
        (left, right)
    }
}

/// Energy-based Voice Activity Detector (for DTX & Active Speaker Video Boost).
#[derive(Debug, Clone)]
pub struct Vad {
    threshold_rms: f32,
    hangover_frames: u32,
    remaining: u32,
}

impl Vad {
    pub fn new(threshold_rms: f32, hangover_frames: u32) -> Self {
        Self {
            threshold_rms,
            hangover_frames,
            remaining: 0,
        }
    }

    pub fn is_speech(&mut self, pcm: &[i16]) -> bool {
        if pcm.is_empty() {
            return false;
        }
        let sum_sq: f64 = pcm
            .iter()
            .map(|&s| {
                let x = s as f64 / 32768.0;
                x * x
            })
            .sum();
        let rms = (sum_sq / pcm.len() as f64).sqrt() as f32;
        if rms >= self.threshold_rms {
            self.remaining = self.hangover_frames;
            true
        } else if self.remaining > 0 {
            self.remaining -= 1;
            true
        } else {
            false
        }
    }
}

/// Full 3D binaural HRTF processor:
/// - Interaural Time Difference (ITD delay line ±0.65 ms)
/// - Interaural Level Difference (ILD equal-power pan)
/// - Contralateral head-shadow low-pass on the far ear
/// - Pinna front/back spectral notch/low-pass
/// - Pinna vertical elevation brightness/warmth cue
#[derive(Debug, Clone)]
pub struct BinauralHrtf {
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    idx_l: usize,
    idx_r: usize,
    rear_lp: f32,
    elev_lp: f32,
    shadow_l: f32,
    shadow_r: f32,
}

impl BinauralHrtf {
    pub fn new(sample_rate: u32) -> Self {
        let max_itd = ((sample_rate as f32) * 0.0007).ceil() as usize + 2;
        Self {
            delay_l: vec![0.0; max_itd],
            delay_r: vec![0.0; max_itd],
            idx_l: 0,
            idx_r: 0,
            rear_lp: 0.0,
            elev_lp: 0.0,
            shadow_l: 0.0,
            shadow_r: 0.0,
        }
    }

    /// Processes a mono sample into stereo `(left, right)`.
    /// `azimuth`: `-1.0` (left) .. `0.0` (center) .. `+1.0` (right).
    /// `front_dot`: `+1.0` (in front) .. `-1.0` (behind listener).
    pub fn process_sample(&mut self, sample: f32, azimuth: f32, front_dot: f32) -> (f32, f32) {
        self.process_sample_3d(sample, azimuth, front_dot, 0.0)
    }

    /// Full 3D HRTF with elevation cue (`elev_dot`: `-1.0` below .. `+1.0` above).
    pub fn process_sample_3d(
        &mut self,
        sample: f32,
        azimuth: f32,
        front_dot: f32,
        elev_dot: f32,
    ) -> (f32, f32) {
        let az = azimuth.clamp(-1.0, 1.0);
        let front = front_dot.clamp(-1.0, 1.0);
        let elev = elev_dot.clamp(-1.0, 1.0);

        // 1) Pinna front/back cue: voices behind the head lose upper mids & highs
        let rear_amt = ((1.0 - front) * 0.5) * 0.68;
        let rear_alpha = 1.0 - rear_amt;
        self.rear_lp += rear_alpha * (sample - self.rear_lp);
        let mut shaped = self.rear_lp * (1.0 - ((1.0 - front) * 0.5) * 0.14);

        // 2) Pinna elevation cue: slightly brighter above, warmer below
        self.elev_lp += 0.35 * (shaped - self.elev_lp);
        let high_band = shaped - self.elev_lp;
        shaped = (shaped + high_band * (elev * 0.45)).clamp(-1.5, 1.5);

        let max_d = (self.delay_l.len().saturating_sub(2)) as f32;
        // 3) ITD: sound on the right (az > 0) arrives at the right ear first and delays the left ear.
        let dl = (az.max(0.0) * max_d).round() as usize;
        let dr = ((-az).max(0.0) * max_d).round() as usize;

        self.delay_l[self.idx_l] = shaped;
        self.delay_r[self.idx_r] = shaped;

        let read_l = (self.idx_l + self.delay_l.len() - dl) % self.delay_l.len();
        let read_r = (self.idx_r + self.delay_r.len() - dr) % self.delay_r.len();
        self.idx_l = (self.idx_l + 1) % self.delay_l.len();
        self.idx_r = (self.idx_r + 1) % self.delay_r.len();

        // 4) Contralateral head-shadow low-pass on the far ear
        let sh_l_alpha = 1.0 - (az.max(0.0) * 0.72);
        let sh_r_alpha = 1.0 - ((-az).max(0.0) * 0.72);
        self.shadow_l += sh_l_alpha * (self.delay_l[read_l] - self.shadow_l);
        self.shadow_r += sh_r_alpha * (self.delay_r[read_r] - self.shadow_r);

        // 5) Equal-power ILD
        let ild_l = ((1.0 - az) * 0.5).sqrt();
        let ild_r = ((1.0 + az) * 0.5).sqrt();
        (self.shadow_l * ild_l, self.shadow_r * ild_r)
    }
}

/// 4-tap Catmull-Rom cubic resampler for artifact-free 44.1 kHz ↔ 48 kHz conversion.
#[derive(Debug, Clone, Default)]
pub struct CubicResampler;

impl CubicResampler {
    pub fn resample_mono(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
        if input.is_empty() || src_rate == 0 || dst_rate == 0 {
            return Vec::new();
        }
        if src_rate == dst_rate {
            return input.to_vec();
        }
        let ratio = src_rate as f64 / dst_rate as f64;
        let out_len = ((input.len() as f64) / ratio).round().max(1.0) as usize;
        let mut out = Vec::with_capacity(out_len);
        let max_i = input.len() as isize - 1;

        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let idx = pos.floor() as isize;
            let t = (pos - idx as f64) as f32;

            let p0 = input[(idx - 1).clamp(0, max_i) as usize];
            let p1 = input[idx.clamp(0, max_i) as usize];
            let p2 = input[(idx + 1).clamp(0, max_i) as usize];
            let p3 = input[(idx + 2).clamp(0, max_i) as usize];

            let a0 = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
            let a1 = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
            let a2 = -0.5 * p0 + 0.5 * p2;
            let a3 = p1;
            out.push(((a0 * t + a1) * t + a2) * t + a3);
        }
        out
    }
}

/// Automatic Microphone Gain Control (AGC) with soft-limiting to prevent clipping.
#[derive(Debug, Clone)]
pub struct AutomaticGainControl {
    gain: f32,
    target_rms: f32,
    noise_floor: f32,
    min_gain: f32,
    max_gain: f32,
}

impl Default for AutomaticGainControl {
    fn default() -> Self {
        Self::new()
    }
}

impl AutomaticGainControl {
    pub fn new() -> Self {
        Self {
            gain: 1.0,
            target_rms: 0.16,
            noise_floor: 0.008,
            min_gain: 0.25,
            max_gain: 3.5,
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
    }

    pub fn process_pcm16(&mut self, frame: &mut [i16]) {
        if frame.is_empty() {
            return;
        }
        let sum_sq: f64 = frame
            .iter()
            .map(|&s| {
                let x = s as f64 / 32_768.0;
                x * x
            })
            .sum();
        let rms = (sum_sq / frame.len() as f64).sqrt() as f32;
        if rms >= self.noise_floor {
            let desired = (self.target_rms / rms).clamp(self.min_gain, self.max_gain);
            let coeff = if desired < self.gain { 0.35 } else { 0.08 };
            self.gain += (desired - self.gain) * coeff;
        }
        for s in frame.iter_mut() {
            let x = *s as f32 / 32_768.0;
            *s = ((x * self.gain).tanh() * 32_767.0) as i16;
        }
    }
}

/// Soft-knee master output limiter: transparent below `0.75`, smoothly saturates
/// peaks above `0.75` toward `±0.985` so 10+ simultaneous speakers never hard-clip.
#[inline]
pub fn soft_limit_sample(x: f32) -> f32 {
    const KNEE: f32 = 0.75;
    const HEADROOM: f32 = 0.235; // KNEE + HEADROOM = 0.985 ceiling
    let abs = x.abs();
    if abs <= KNEE {
        x
    } else {
        let excess = (abs - KNEE) / HEADROOM;
        x.signum() * (KNEE + HEADROOM * excess.tanh())
    }
}

/// Shared HUD & 3D-frame smoothing state so Fabric and NeoForge animate identically.
#[derive(Debug, Clone, Copy)]
pub struct UiAnimState {
    speak: f32,
    mute: f32,
    deafen: f32,
}

impl Default for UiAnimState {
    fn default() -> Self {
        Self::new()
    }
}

impl UiAnimState {
    pub const fn new() -> Self {
        Self {
            speak: 0.0,
            mute: 0.0,
            deafen: 0.0,
        }
    }

    pub fn step(
        &mut self,
        dt_sec: f32,
        voice_strength: f32,
        mic_muted_only: bool,
        deafened: bool,
    ) -> (f32, f32, f32) {
        let dt = dt_sec.clamp(0.0, 0.1);
        let vs = voice_strength.clamp(0.0, 1.0);
        let speak_rate = if vs > 0.0 { 14.0 } else { 5.0 };
        self.speak += (vs - self.speak) * (dt * speak_rate).min(1.0);
        let mute_target = if mic_muted_only { 1.0 } else { 0.0 };
        let deafen_target = if deafened { 1.0 } else { 0.0 };
        self.mute += (mute_target - self.mute) * (dt * 8.0).min(1.0);
        self.deafen += (deafen_target - self.deafen) * (dt * 8.0).min(1.0);
        (self.speak, self.mute, self.deafen)
    }
}

#[cfg(test)]
mod tests {
    use super::{AutomaticGainControl, BinauralHrtf, CubicResampler, UiAnimState, soft_limit_sample};

    #[test]
    fn soft_limiter_passes_quiet_and_prevents_clipping() {
        assert!((soft_limit_sample(0.0) - 0.0).abs() < 1e-6);
        assert!((soft_limit_sample(0.5) - 0.5).abs() < 1e-6);
        assert!((soft_limit_sample(-0.75) - -0.75).abs() < 1e-6);
        let hot = soft_limit_sample(3.0);
        assert!(hot > 0.75 && hot < 0.99, "expected soft limit, got {hot}");
        let neg_hot = soft_limit_sample(-3.0);
        assert!(neg_hot < -0.75 && neg_hot > -0.99, "expected soft limit, got {neg_hot}");
    }

    #[test]
    fn hrtf_and_cubic_resampler_produce_expected_output() {
        let mut hrtf = BinauralHrtf::new(48_000);
        let (l, r) = hrtf.process_sample(1.0, 1.0, 1.0);
        assert!(r >= l, "right azimuth favors right ear");

        let src: Vec<f32> = (0..441)
            .map(|i| (i as f32 * 0.05).sin())
            .collect();
        let dst = CubicResampler::resample_mono(&src, 44_100, 48_000);
        assert_eq!(dst.len(), 480);
    }

    #[test]
    fn agc_boosts_quiet_attenuates_loud_and_ignores_silence() {
        // Quiet speech (~0.03 amplitude) should be boosted.
        let mut agc = AutomaticGainControl::new();
        let mut quiet = vec![1000i16; 480];
        let quiet_in = quiet[0];
        for _ in 0..10 {
            quiet.fill(quiet_in);
            agc.process_pcm16(&mut quiet);
        }
        assert!(quiet[0] > quiet_in, "AGC should boost quiet speech");

        // Loud speech (~0.95 amplitude) should be attenuated without clipping.
        let mut agc_loud = AutomaticGainControl::new();
        let mut loud = vec![31_000i16; 480];
        for _ in 0..10 {
            loud.fill(31_000);
            agc_loud.process_pcm16(&mut loud);
        }
        assert!(loud[0] < 31_000, "AGC should attenuate loud speech");
        assert!(loud[0] >= 0 && loud[0] < i16::MAX, "AGC must not clip");

        // Silence below noise floor should leave gain unchanged at 1.0.
        let mut agc_sil = AutomaticGainControl::new();
        let mut silence = vec![10i16; 480];
        agc_sil.process_pcm16(&mut silence);
        assert!((agc_sil.gain - 1.0).abs() < 1e-6, "AGC must hold gain during silence");
    }

    #[test]
    fn ui_anim_state_attacks_faster_than_decay() {
        let mut st = UiAnimState::new();
        let (attack_s, mute_s, deafen_s) = st.step(0.05, 1.0, true, false);
        assert!(attack_s > 0.6, "attack should be fast");
        assert!(mute_s > 0.0 && mute_s < 1.0, "mute should smooth in");
        assert_eq!(deafen_s, 0.0);

        let mut st_decay = UiAnimState::new();
        st_decay.step(0.1, 1.0, false, false);
        let before_decay = st_decay.speak;
        let (after_decay, _, _) = st_decay.step(0.05, 0.0, false, false);
        let attack_delta = before_decay; // from 0 -> 1.0 over 0.1s
        let decay_delta = before_decay - after_decay;
        assert!(
            attack_delta > decay_delta,
            "attack should rise faster than decay falls"
        );
    }
}
