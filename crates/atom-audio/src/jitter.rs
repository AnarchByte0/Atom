use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JitterPop {
    Frame(Vec<u8>),
    PacketLoss,
    Buffering,
}

/// NetEQ-lite adaptive jitter buffer (reorders by sequence number, tracks jitter, adapts 20–120 ms).
#[derive(Debug)]
pub struct AdaptiveJitterBuffer {
    frames: BTreeMap<u32, Vec<u8>>,
    next_seq: Option<u32>,
    target_frames: usize, // 1 frame = 20 ms
    min_frames: usize,
    max_frames: usize,
    last_arrival_ms: Option<u64>,
    jitter_ms_ema: f32,
    buffering: bool,
}

impl AdaptiveJitterBuffer {
    pub fn new(min_ms: u32, max_ms: u32) -> Self {
        let min_frames = (min_ms / 20).max(1) as usize;
        let max_frames = (max_ms / 20).max(min_frames as u32) as usize;
        Self {
            frames: BTreeMap::new(),
            next_seq: None,
            target_frames: min_frames.min(max_frames),
            min_frames,
            max_frames,
            last_arrival_ms: None,
            jitter_ms_ema: 0.0,
            buffering: true,
        }
    }

    pub fn target_delay_ms(&self) -> u32 {
        (self.target_frames as u32) * 20
    }

    pub fn push(&mut self, seq: u32, payload: Vec<u8>, arrival_ms: u64) {
        if let Some(prev) = self.last_arrival_ms {
            let delta = arrival_ms.saturating_sub(prev) as f32;
            let deviation = (delta - 20.0).abs();
            self.jitter_ms_ema = self.jitter_ms_ema * 0.875 + deviation * 0.125;
            let desired = (self.jitter_ms_ema / 20.0).ceil() as usize + self.min_frames;
            self.target_frames = desired.clamp(self.min_frames, self.max_frames);
        }
        self.last_arrival_ms = Some(arrival_ms);

        if let Some(next) = self.next_seq
            && seq < next
        {
            return; // too late
        }
        self.frames.entry(seq).or_insert(payload);
        while self.frames.len() > self.max_frames * 2 {
            self.frames.pop_first();
        }
    }

    pub fn pop(&mut self) -> JitterPop {
        if self.buffering {
            if self.frames.len() < self.target_frames {
                return JitterPop::Buffering;
            }
            self.buffering = false;
            if self.next_seq.is_none() {
                self.next_seq = self.frames.keys().next().copied();
            }
        }

        let Some(seq) = self.next_seq else {
            self.buffering = true;
            return JitterPop::Buffering;
        };

        if let Some(frame) = self.frames.remove(&seq) {
            self.next_seq = Some(seq.wrapping_add(1));
            JitterPop::Frame(frame)
        } else if self.frames.is_empty() {
            self.buffering = true;
            JitterPop::Buffering
        } else {
            self.next_seq = Some(seq.wrapping_add(1));
            JitterPop::PacketLoss
        }
    }
}

/// Lightweight WSOLA (Waveform Similarity Overlap-Add) time-stretching for NetEQ-lite.
/// When `expand` is `true`, lengthens the signal by ~25% to conceal packet loss smoothly.
/// When `expand` is `false`, shortens by ~25% to drain excess jitter buffer latency without clicks.
pub fn wsola_time_stretch(prev: &[i16], curr: &[i16], expand: bool) -> Vec<i16> {
    if curr.is_empty() {
        return Vec::new();
    }
    let overlap = (curr.len() / 4).clamp(1, 240);
    if prev.len() < overlap || curr.len() <= overlap {
        return curr.to_vec();
    }
    let tail = &prev[prev.len() - overlap..];

    // Cross-correlation search within first half of `curr` for best phase match
    let search_limit = (curr.len() / 2).saturating_sub(overlap);
    let mut best_off = 0usize;
    let mut best_score = i64::MIN;
    for off in (0..=search_limit).step_by(4) {
        let mut score = 0i64;
        for i in (0..overlap).step_by(2) {
            score += (tail[i] as i64) * (curr[off + i] as i64);
        }
        if score > best_score {
            best_score = score;
            best_off = off;
        }
    }

    let extra = if expand { overlap } else { 0 };
    let out_len = if expand {
        curr.len() + extra
    } else {
        curr.len().saturating_sub(overlap)
    };
    let mut out = Vec::with_capacity(out_len);

    // Linear cross-fade overlap region
    for i in 0..overlap {
        let a = i as f32 / overlap as f32;
        let s = tail[i] as f32 * (1.0 - a) + curr[best_off + i] as f32 * a;
        out.push(s.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16);
    }

    if expand {
        out.extend_from_slice(curr);
    } else if overlap * 2 < curr.len() {
        out.extend_from_slice(&curr[overlap * 2..]);
    }
    out
}

#[cfg(test)]
mod wsola_tests {
    use super::wsola_time_stretch;

    #[test]
    fn wsola_expands_and_compresses_smoothly() {
        let prev: Vec<i16> = (0..480)
            .map(|i| ((i as f32 * 0.1).sin() * 8000.0) as i16)
            .collect();
        let curr: Vec<i16> = (480..960)
            .map(|i| ((i as f32 * 0.1).sin() * 8000.0) as i16)
            .collect();

        let expanded = wsola_time_stretch(&prev, &curr, true);
        let compressed = wsola_time_stretch(&prev, &curr, false);
        assert!(expanded.len() > curr.len());
        assert!(compressed.len() < curr.len());
    }
}
