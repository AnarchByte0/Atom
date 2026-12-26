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
        // alpha goes from 1.0 (bypass) down to 0.08 (heavily muffled)
        let alpha = 1.0 - (occ * 0.92);
        let gain = 1.0 - (occ * 0.55);
        for s in samples.iter_mut() {
            self.prev += alpha * (*s - self.prev);
            *s = self.prev * gain;
        }
    }
}

/// Lightweight Schroeder-inspired cave reverb (parallel delay feedback + wet mix).
#[derive(Debug, Clone)]
pub struct CaveReverb {
    buf_a: Vec<f32>,
    buf_b: Vec<f32>,
    idx_a: usize,
    idx_b: usize,
}

impl CaveReverb {
    pub fn new(sample_rate: u32) -> Self {
        let len_a = ((sample_rate as f32) * 0.0297) as usize;
        let len_b = ((sample_rate as f32) * 0.0371) as usize;
        Self {
            buf_a: vec![0.0; len_a.max(1)],
            buf_b: vec![0.0; len_b.max(1)],
            idx_a: 0,
            idx_b: 0,
        }
    }

    /// `room_size`: `0.0` (open air) to `1.0` (deep cave).
    pub fn process(&mut self, samples: &mut [f32], room_size: f32) {
        let room = room_size.clamp(0.0, 1.0);
        if room <= 0.01 {
            return;
        }
        let feedback = 0.25 + room * 0.5;
        let wet = room * 0.35;
        let dry = 1.0 - wet * 0.3;
        for s in samples.iter_mut() {
            let dry_in = *s;
            let da = self.buf_a[self.idx_a];
            let db = self.buf_b[self.idx_b];
            self.buf_a[self.idx_a] = dry_in + da * feedback;
            self.buf_b[self.idx_b] = dry_in + db * (feedback * 0.92);
            self.idx_a = (self.idx_a + 1) % self.buf_a.len();
            self.idx_b = (self.idx_b + 1) % self.buf_b.len();
            *s = dry_in * dry + (da + db) * 0.5 * wet;
        }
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

/// Lightweight binaural 3D HRTF processor (ITD delay line ±0.65 ms + ILD + rear/elevation shelf).
#[derive(Debug, Clone)]
pub struct BinauralHrtf {
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    idx_l: usize,
    idx_r: usize,
    rear_lp: f32,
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
        }
    }

    /// Processes a mono sample into stereo `(left, right)`.
    /// `azimuth`: `-1.0` (left) .. `0.0` (center) .. `+1.0` (right).
    /// `front_dot`: `+1.0` (in front) .. `-1.0` (behind listener).
    pub fn process_sample(&mut self, sample: f32, azimuth: f32, front_dot: f32) -> (f32, f32) {
        let az = azimuth.clamp(-1.0, 1.0);
        // Subtle head-shadow low-pass when speaker is behind the listener
        let rear_amt = ((1.0 - front_dot.clamp(-1.0, 1.0)) * 0.5) * 0.55;
        let alpha = 1.0 - rear_amt;
        self.rear_lp += alpha * (sample - self.rear_lp);
        let filtered = self.rear_lp;

        let max_d = (self.delay_l.len().saturating_sub(2)) as f32;
        let dl = ((-az).max(0.0) * max_d).round() as usize;
        let dr = (az.max(0.0) * max_d).round() as usize;

        self.delay_l[self.idx_l] = filtered;
        self.delay_r[self.idx_r] = filtered;

        let read_l = (self.idx_l + self.delay_l.len() - dl) % self.delay_l.len();
        let read_r = (self.idx_r + self.delay_r.len() - dr) % self.delay_r.len();
        self.idx_l = (self.idx_l + 1) % self.delay_l.len();
        self.idx_r = (self.idx_r + 1) % self.delay_r.len();

        let ild_l = ((1.0 - az) * 0.5).sqrt();
        let ild_r = ((1.0 + az) * 0.5).sqrt();
        (self.delay_l[read_l] * ild_l, self.delay_r[read_r] * ild_r)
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

#[cfg(test)]
mod tests {
    use super::{BinauralHrtf, CubicResampler};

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
}
