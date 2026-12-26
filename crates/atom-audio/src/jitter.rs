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
