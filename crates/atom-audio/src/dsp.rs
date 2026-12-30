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
        // 3) Fractional ITD: sound on the right (az > 0) arrives at the right ear first
        // and delays the left ear with linear interpolation to avoid zipper clicks.
        let dl_f = (az.max(0.0) * max_d).clamp(0.0, max_d);
        let dr_f = ((-az).max(0.0) * max_d).clamp(0.0, max_d);

        self.delay_l[self.idx_l] = shaped;
        self.delay_r[self.idx_r] = shaped;

        let len_l = self.delay_l.len();
        let dl_floor = dl_f.floor() as usize;
        let dl_ceil = (dl_floor + 1).min(len_l - 1);
        let dl_frac = dl_f - dl_floor as f32;
        let l0 = self.delay_l[(self.idx_l + len_l - dl_floor) % len_l];
        let l1 = self.delay_l[(self.idx_l + len_l - dl_ceil) % len_l];
        let delayed_l = l0 + (l1 - l0) * dl_frac;

        let len_r = self.delay_r.len();
        let dr_floor = dr_f.floor() as usize;
        let dr_ceil = (dr_floor + 1).min(len_r - 1);
        let dr_frac = dr_f - dr_floor as f32;
        let r0 = self.delay_r[(self.idx_r + len_r - dr_floor) % len_r];
        let r1 = self.delay_r[(self.idx_r + len_r - dr_ceil) % len_r];
        let delayed_r = r0 + (r1 - r0) * dr_frac;

        self.idx_l = (self.idx_l + 1) % len_l;
        self.idx_r = (self.idx_r + 1) % len_r;

        // 4) Contralateral head-shadow low-pass on the far ear
        let sh_l_alpha = 1.0 - (az.max(0.0) * 0.72);
        let sh_r_alpha = 1.0 - ((-az).max(0.0) * 0.72);
        self.shadow_l += sh_l_alpha * (delayed_l - self.shadow_l);
        self.shadow_r += sh_r_alpha * (delayed_r - self.shadow_r);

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

/// Stateful 4-tap Catmull-Rom cubic resampler that keeps a 4-sample history tail
/// and fractional phase across consecutive 20 ms frames for seamless rate conversion
/// (e.g. 48 kHz -> 44.1 kHz / 96 kHz) with zero 50 Hz frame-boundary clicks.
#[derive(Debug, Clone)]
pub struct StreamingResampler {
    history: [f32; 4],
    pos: f64,
    primed: bool,
}

impl Default for StreamingResampler {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingResampler {
    pub fn new() -> Self {
        Self {
            history: [0.0; 4],
            pos: 0.0,
            primed: false,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; 4];
        self.pos = 0.0;
        self.primed = false;
    }

    pub fn process(&mut self, input: &[f32], src_rate: u32, dst_rate: u32, out: &mut Vec<f32>) {
        if input.is_empty() || src_rate == 0 || dst_rate == 0 {
            return;
        }
        if src_rate == dst_rate {
            out.extend_from_slice(input);
            return;
        }
        if !self.primed {
            self.history = [input[0]; 4];
            self.pos = 0.0;
            self.primed = true;
        }

        let ratio = src_rate as f64 / dst_rate as f64;
        let in_len = input.len();
        let total_virtual = 4 + in_len;
        let est_out = ((in_len as f64) / ratio).ceil() as usize + 2;
        out.reserve(est_out);

        let sample_at = |idx: isize| -> f32 {
            let clamped = idx.clamp(0, total_virtual as isize - 1) as usize;
            if clamped < 4 {
                self.history[clamped]
            } else {
                input[clamped - 4]
            }
        };

        // Keep 2 samples of lookahead before advancing into the next frame
        // so p2/p3 always read real samples rather than clamping at the tail.
        let limit = in_len as f64;
        while self.pos < limit {
            let base = 4.0 + self.pos;
            let idx = base.floor() as isize;
            let t = (base - idx as f64) as f32;

            let p0 = sample_at(idx - 1);
            let p1 = sample_at(idx);
            let p2 = sample_at(idx + 1);
            let p3 = sample_at(idx + 2);

            let a0 = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
            let a1 = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
            let a2 = -0.5 * p0 + 0.5 * p2;
            let a3 = p1;
            out.push(((a0 * t + a1) * t + a2) * t + a3);

            self.pos += ratio;
        }
        self.pos -= in_len as f64;

        // Shift the last 4 samples of [history..., input...] into history.
        let mut new_hist = [0.0f32; 4];
        for (i, slot) in new_hist.iter_mut().enumerate() {
            let v_idx = total_virtual - 4 + i;
            *slot = if v_idx < 4 {
                self.history[v_idx]
            } else {
                input[v_idx - 4]
            };
        }
        self.history = new_hist;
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

/// C-ABI peer pose & acoustic descriptor for single-call batch 3D spatial updates.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PeerPoseInput {
    pub peer_id: u16,
    pub _pad: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub volume: f32,
    pub occlusion: f32,
    pub reverb: f32,
    pub max_distance: f32,
}

/// Computes smoothed 3D `(gain, pan)` for a single peer relative to listener pose & yaw.
pub fn compute_peer_spatial(
    lx: f32,
    ly: f32,
    lz: f32,
    yaw_deg: f32,
    peer: &PeerPoseInput,
) -> (f32, f32) {
    let dx = peer.x - lx;
    let dy = peer.y - ly;
    let dz = peer.z - lz;
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    let max_d = peer.max_distance.max(1.0);
    if dist >= max_d {
        return (0.0, 0.0);
    }
    let norm = (dist / max_d).clamp(0.0, 1.0);
    // Smooth cosine rolloff to zero at max_distance (no hard cutoff pop).
    let atten = 0.5 * (1.0 + (norm * std::f32::consts::PI).cos());
    let occ_gain = 1.0 - peer.occlusion.clamp(0.0, 1.0) * 0.65;
    let gain = (peer.volume.clamp(0.0, 4.0) * atten * occ_gain).clamp(0.0, 4.0);
    if dist < 1e-4 {
        return (gain, 0.0);
    }
    let yaw = yaw_deg.to_radians();
    let right_x = -yaw.cos();
    let right_z = -yaw.sin();
    let pan = ((dx * right_x + dz * right_z) / dist).clamp(-1.0, 1.0);
    (gain, pan)
}

/// Exponentially smooths per-peer acoustic occlusion & reverb targets without zipper noise.
/// `dt_ms` is clamped to `[0.0, 250.0]` ms so tab-switches never overshoot.
pub fn smooth_acoustics(
    prev_occ: f32,
    target_occ: f32,
    prev_rev: f32,
    target_rev: f32,
    dt_ms: f32,
) -> (f32, f32) {
    let dt = dt_ms.clamp(0.0, 250.0);
    let t_occ = target_occ.clamp(0.0, 1.0);
    let t_rev = target_rev.clamp(0.0, 1.0);
    let tau_occ = if t_occ > prev_occ { 45.0 } else { 110.0 };
    let tau_rev = if t_rev > prev_rev { 80.0 } else { 180.0 };
    let a_occ = 1.0 - (-dt / tau_occ).exp();
    let a_rev = 1.0 - (-dt / tau_rev).exp();
    let occ = (prev_occ + (t_occ - prev_occ) * a_occ).clamp(0.0, 1.0);
    let rev = (prev_rev + (t_rev - prev_rev) * a_rev).clamp(0.0, 1.0);
    (occ, rev)
}

#[cfg(test)]
mod tests {
    use super::{
        AutomaticGainControl, BinauralHrtf, CubicResampler, StreamingResampler, UiAnimState,
        soft_limit_sample,
    };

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

    #[test]
    fn fractional_hrtf_sweep_has_no_discontinuous_jump() {
        let mut hrtf = BinauralHrtf::new(48_000);
        let mut prev_l = 0.0f32;
        let mut prev_r = 0.0f32;
        let mut max_dl = 0.0f32;
        let mut max_dr = 0.0f32;
        for i in 0..480 {
            let s = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin();
            let az = -1.0 + 2.0 * (i as f32 / 479.0);
            let (l, r) = hrtf.process_sample_3d(s, az, 1.0, 0.0);
            if i > 2 {
                max_dl = max_dl.max((l - prev_l).abs());
                max_dr = max_dr.max((r - prev_r).abs());
            }
            prev_l = l;
            prev_r = r;
        }
        assert!(max_dl < 0.25, "left ear had click jump: {max_dl}");
        assert!(max_dr < 0.25, "right ear had click jump: {max_dr}");
    }

    #[test]
    fn streaming_resampler_is_smooth_across_frame_boundaries() {
        let mut rs = StreamingResampler::new();
        let frame1: Vec<f32> = (0..960)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let frame2: Vec<f32> = (960..1920)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut out = Vec::new();
        rs.process(&frame1, 48_000, 44_100, &mut out);
        let boundary = out.len();
        rs.process(&frame2, 48_000, 44_100, &mut out);
        assert!(
            out.len() >= 1760 && out.len() <= 1768,
            "expected ~1764 samples, got {}",
            out.len()
        );
        // Check smoothness around frame boundary (expected max delta for 440 Hz @ 44.1kHz is ~0.063)
        let mut max_delta = 0.0f32;
        for i in boundary.saturating_sub(4)..(boundary + 4).min(out.len()) {
            if i > 0 {
                max_delta = max_delta.max((out[i] - out[i - 1]).abs());
            }
        }
        assert!(
            max_delta < 0.12,
            "frame boundary had click jump: {max_delta} (boundary={boundary})"
        );
    }

    #[test]
    fn smooth_acoustics_converges_without_overshoot() {
        let (occ1, rev1) = super::smooth_acoustics(0.0, 1.0, 0.0, 0.8, 50.0);
        assert!(occ1 > 0.5 && occ1 <= 1.0);
        assert!(rev1 > 0.3 && rev1 <= 0.8);
        let (occ2, rev2) = super::smooth_acoustics(occ1, 0.0, rev1, 0.0, 50.0);
        assert!(occ2 >= 0.0 && occ2 < occ1);
        assert!(rev2 >= 0.0 && rev2 < rev1);
    }

    #[test]
    fn compute_peer_spatial_rolls_off_and_pans() {
        let p = super::PeerPoseInput {
            peer_id: 7,
            _pad: 0,
            x: 10.0,
            y: 0.0,
            z: 0.0,
            volume: 1.0,
            occlusion: 0.0,
            reverb: 0.0,
            max_distance: 48.0,
        };
        let (gain_near, pan_near) = super::compute_peer_spatial(0.0, 0.0, 0.0, 0.0, &p);
        assert!(gain_near > 0.85 && gain_near <= 1.0);
        assert!(pan_near.abs() > 0.9);
        let p_far = super::PeerPoseInput { x: 60.0, ..p };
        let (gain_far, _) = super::compute_peer_spatial(0.0, 0.0, 0.0, 0.0, &p_far);
        assert_eq!(gain_far, 0.0);
    }

    #[test]
    fn compute_peer_spatial_3d_matches_falloff_and_lod() {
        let out = super::compute_peer_spatial_3d(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 48.0, 1.0, false);
        assert!(out.volume > 0.6 && out.volume < 1.0);
        assert!(out.front_dot > 0.99);
        assert_eq!(out.screen_px, 18);
        let grp = super::compute_peer_spatial_3d(0.0, 0.0, 0.0, 0.0, 0.0, 100.0, 0.0, 100.0, 48.0, 1.0, true);
        assert_eq!(grp.volume, 1.0);
        assert_eq!(grp.pan, 0.0);
    }

    #[test]
    fn step_hud_anim_attacks_fast_and_pulses_rec() {
        let (vu_up, rec0) = super::step_hud_anim(0.0, 1.0, 16.0, 0);
        let (vu_down, rec500) = super::step_hud_anim(vu_up, 0.0, 16.0, 500);
        assert!(vu_up > 0.3 && vu_up <= 1.0);
        assert!(vu_down < vu_up && vu_down >= 0.0);
        assert!((0.25..=1.0).contains(&rec0));
        assert!((0.25..=1.0).contains(&rec500));
    }
}

/// Computes smoothed HUD animation values `(vu_level, rec_dot_alpha)` in Rust.
/// VU uses fast attack (~35 ms) and smooth decay (~140 ms); REC dot pulses at ~1 Hz (`0.25..=1.0`).
pub fn step_hud_anim(prev_vu: f32, target_vu: f32, dt_ms: f32, time_ms: u64) -> (f32, f32) {
    let dt = dt_ms.clamp(0.0, 200.0);
    let tau = if target_vu > prev_vu { 35.0 } else { 140.0 };
    let alpha = (1.0 - (-dt / tau).exp()).clamp(0.0, 1.0);
    let vu = (prev_vu + (target_vu.clamp(0.0, 1.0) - prev_vu) * alpha).clamp(0.0, 1.0);
    let phase = (time_ms % 1000) as f32 / 1000.0 * std::f32::consts::TAU;
    let rec_alpha = 0.625 + 0.375 * phase.sin();
    (vu, rec_alpha)
}

/// Complete 3D spatial output matching Java's former `AtomSpatialMath`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Spatial3dOut {
    pub volume: f32,
    pub pan: f32,
    pub front_dot: f32,
    pub elev_dot: f32,
    pub screen_px: i32,
}

#[allow(clippy::too_many_arguments)]
pub fn compute_peer_spatial_3d(
    lx: f64,
    ly: f64,
    lz: f64,
    yaw_deg: f32,
    pitch_deg: f32,
    tx: f64,
    ty: f64,
    tz: f64,
    radius: f32,
    atten_factor: f32,
    in_group: bool,
) -> Spatial3dOut {
    let dx = tx - lx;
    let dy = ty - ly;
    let dz = tz - lz;
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    let screen_px = (180.0 / dist.max(1.0)).clamp(0.0, 480.0) as i32;
    if in_group {
        return Spatial3dOut {
            volume: 1.0,
            pan: 0.0,
            front_dot: 1.0,
            elev_dot: 0.0,
            screen_px,
        };
    }
    let (pan, front_dot, elev_dot) = if dist <= 0.01 {
        (0.0, 1.0, 0.0)
    } else {
        let yaw = (yaw_deg as f64).to_radians();
        let pitch = (pitch_deg as f64).to_radians();
        let right_x = -yaw.cos();
        let right_z = -yaw.sin();
        let pan = ((dx * right_x + dz * right_z) / dist).clamp(-1.0, 1.0) as f32;
        let cos_p = pitch.cos();
        let look_x = -yaw.sin() * cos_p;
        let look_y = -pitch.sin();
        let look_z = yaw.cos() * cos_p;
        let front = ((dx * look_x + dy * look_y + dz * look_z) / dist).clamp(-1.0, 1.0) as f32;
        let elev = (dy / dist).clamp(-1.0, 1.0) as f32;
        (pan, front, elev)
    };
    let volume = if radius <= 0.0 || dist <= 2.0 {
        1.0
    } else if dist >= radius as f64 {
        0.0
    } else {
        let norm = (dist - 2.0) / (radius as f64 - 2.0).max(1.0);
        let power = 1.85 * (atten_factor.max(0.25) as f64);
        (1.0 - norm).powf(power) as f32
    };
    Spatial3dOut {
        volume,
        pan,
        front_dot,
        elev_dot,
        screen_px,
    }
}

/// Goat Horn megaphone bandpass filter (~400 Hz HPF + ~3400 Hz LPF + gentle horn saturation).
#[derive(Debug, Clone, Copy)]
pub struct MegaphoneFilter {
    hp_prev_in: f32,
    hp_prev_out: f32,
    lp_prev: f32,
    hp_alpha: f32,
    lp_alpha: f32,
}

impl Default for MegaphoneFilter {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl MegaphoneFilter {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000) as f32;
        let hp_rc = 1.0 / (2.0 * std::f32::consts::PI * 400.0);
        let dt = 1.0 / sr;
        let hp_alpha = hp_rc / (hp_rc + dt);
        let lp_rc = 1.0 / (2.0 * std::f32::consts::PI * 3400.0);
        let lp_alpha = dt / (lp_rc + dt);
        Self {
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            lp_prev: 0.0,
            hp_alpha,
            lp_alpha,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let hp = self.hp_alpha * (self.hp_prev_out + x - self.hp_prev_in);
        self.hp_prev_in = x;
        self.hp_prev_out = hp;
        self.lp_prev += self.lp_alpha * (hp - self.lp_prev);
        (self.lp_prev * 1.45).tanh() * 0.92
    }

    pub fn process_pcm16(&mut self, frame: &mut [i16]) {
        for s in frame.iter_mut() {
            let y = self.process_sample(*s as f32 / 32_768.0);
            *s = (y * 32_767.0).clamp(-32_768.0, 32_767.0) as i16;
        }
    }

    pub fn reset(&mut self) {
        self.hp_prev_in = 0.0;
        self.hp_prev_out = 0.0;
        self.lp_prev = 0.0;
    }
}

/// Submerged underwater 1-pole low-pass filter (~600 Hz cutoff).
#[derive(Debug, Clone, Copy)]
pub struct UnderwaterLowPass {
    prev: f32,
    alpha: f32,
}

impl Default for UnderwaterLowPass {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl UnderwaterLowPass {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000) as f32;
        let rc = 1.0 / (2.0 * std::f32::consts::PI * 600.0);
        let dt = 1.0 / sr;
        Self {
            prev: 0.0,
            alpha: dt / (rc + dt),
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        self.prev += self.alpha * (x - self.prev);
        self.prev
    }

    pub fn process_pcm16(&mut self, frame: &mut [i16]) {
        for s in frame.iter_mut() {
            let y = self.process_sample(*s as f32 / 32_768.0);
            *s = (y * 32_767.0).clamp(-32_768.0, 32_767.0) as i16;
        }
    }

    pub fn reset(&mut self) {
        self.prev = 0.0;
    }
}

/// Zero-allocation radio squelch chirp synthesizer (35 ms, ~−16 dB).
#[derive(Debug, Clone, Copy)]
pub struct RadioSquelchSynth {
    remaining: u32,
    total: u32,
    phase: f32,
    is_end: bool,
    rng: u32,
    sample_rate: f32,
}

impl Default for RadioSquelchSynth {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl RadioSquelchSynth {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000) as f32;
        Self {
            remaining: 0,
            total: (sr * 0.035) as u32,
            phase: 0.0,
            is_end: false,
            rng: 0x9E37_79B9,
            sample_rate: sr,
        }
    }

    #[inline]
    pub fn trigger(&mut self, is_end: bool) {
        self.total = (self.sample_rate * 0.035).max(1.0) as u32;
        self.remaining = self.total;
        self.phase = 0.0;
        self.is_end = is_end;
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.remaining == 0 {
            return 0.0;
        }
        let elapsed = (self.total - self.remaining) as f32 / self.total.max(1) as f32;
        self.remaining -= 1;
        let freq = if self.is_end {
            1200.0 - 300.0 * elapsed
        } else {
            950.0 + 350.0 * elapsed
        };
        self.phase += 2.0 * std::f32::consts::PI * freq / self.sample_rate;
        let env = (1.0 - elapsed).clamp(0.0, 1.0) * (elapsed * 12.0).min(1.0);
        // xorshift32 noise
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        let noise = ((x & 0xFFFF) as f32 / 32_768.0) - 1.0;
        (self.phase.sin() * 0.65 + noise * 0.35) * env * 0.16
    }
}

#[cfg(test)]
mod fx_tests {
    use super::*;

    fn sine_rms<F: FnMut(f32) -> f32>(freq: f32, sr: f32, mut f: F) -> f32 {
        let mut sq = 0.0f32;
        let n = 4800usize;
        for i in 0..n {
            let x = (2.0 * std::f32::consts::PI * freq * i as f32 / sr).sin() * 0.5;
            let y = f(x);
            if i >= 1200 {
                sq += y * y;
            }
        }
        (sq / (n - 1200) as f32).sqrt()
    }

    #[test]
    fn megaphone_bandpass_passes_mid_and_attenuates_extremes() {
        let mut f1 = MegaphoneFilter::new(48_000);
        let r100 = sine_rms(100.0, 48_000.0, |x| f1.process_sample(x));
        let mut f2 = MegaphoneFilter::new(48_000);
        let r1k = sine_rms(1000.0, 48_000.0, |x| f2.process_sample(x));
        let mut f3 = MegaphoneFilter::new(48_000);
        let r8k = sine_rms(8000.0, 48_000.0, |x| f3.process_sample(x));
        assert!(r1k > r100 * 2.0, "expected 1kHz ({r1k}) >> 100Hz ({r100})");
        assert!(r1k > r8k * 1.8, "expected 1kHz ({r1k}) >> 8kHz ({r8k})");
    }

    #[test]
    fn underwater_lowpass_attenuates_highs() {
        let mut f1 = UnderwaterLowPass::new(48_000);
        let r200 = sine_rms(200.0, 48_000.0, |x| f1.process_sample(x));
        let mut f2 = UnderwaterLowPass::new(48_000);
        let r4k = sine_rms(4000.0, 48_000.0, |x| f2.process_sample(x));
        assert!(r200 > r4k * 3.0, "expected 200Hz ({r200}) >> 4kHz ({r4k})");
    }

    #[test]
    fn radio_squelch_produces_bounded_burst() {
        let mut s = RadioSquelchSynth::new(48_000);
        assert_eq!(s.next_sample(), 0.0);
        s.trigger(true);
        let mut peak = 0.0f32;
        for _ in 0..2000 {
            let v = s.next_sample();
            assert!(v.abs() <= 0.25);
            peak = peak.max(v.abs());
        }
        assert!(peak > 0.01);
        assert_eq!(s.next_sample(), 0.0);
    }
}
