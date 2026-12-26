/// Content-aware Dynamic FPS controller using fast SAD (Sum of Absolute Differences) on luma plane.
/// Static scenes drop to `low_fps` (2–4 FPS); motion/speech jumps immediately to `high_fps` (24–30 FPS).
#[derive(Debug, Clone)]
pub struct DynamicFpsController {
    prev_luma: Vec<u8>,
    motion_threshold_per_px: f32,
    low_interval_ms: u64,
    high_interval_ms: u64,
    last_sent_ms: Option<u64>,
}

impl DynamicFpsController {
    pub fn new(low_fps: u32, high_fps: u32, motion_threshold_per_px: f32) -> Self {
        Self {
            prev_luma: Vec::new(),
            motion_threshold_per_px,
            low_interval_ms: (1000 / low_fps.max(1)) as u64,
            high_interval_ms: (1000 / high_fps.max(1)) as u64,
            last_sent_ms: None,
        }
    }

    pub fn mean_abs_diff(prev: &[u8], curr: &[u8]) -> f32 {
        if prev.len() != curr.len() || curr.is_empty() {
            return f32::MAX;
        }
        let sum: u64 = prev
            .iter()
            .zip(curr.iter())
            .map(|(&a, &b)| a.abs_diff(b) as u64)
            .sum();
        sum as f32 / curr.len() as f32
    }

    /// Returns `true` if this frame should be encoded now.
    pub fn should_encode(&mut self, luma: &[u8], now_ms: u64, vad_active: bool) -> bool {
        let diff = Self::mean_abs_diff(&self.prev_luma, luma);
        let has_motion = vad_active || diff >= self.motion_threshold_per_px;
        let min_interval = if has_motion {
            self.high_interval_ms
        } else {
            self.low_interval_ms
        };

        let send = match self.last_sent_ms {
            None => true,
            Some(last) => now_ms.saturating_sub(last) >= min_interval,
        };

        if send {
            self.last_sent_ms = Some(now_ms);
            self.prev_luma.clear();
            self.prev_luma.extend_from_slice(luma);
        }
        send
    }
}
