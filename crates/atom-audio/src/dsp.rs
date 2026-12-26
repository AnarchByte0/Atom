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
