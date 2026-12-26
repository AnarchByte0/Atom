#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LipSyncAction {
    Display,
    Hold,
    Drop,
}

/// Lightweight per-peer A/V lip-sync tracker keyed on monotonic `timestamp_us`.
#[derive(Debug, Clone)]
pub struct AvLipSync {
    last_audio_ts_us: Option<u32>,
    tolerance_us: u32,
}

impl Default for AvLipSync {
    fn default() -> Self {
        Self::new(40_000) // ±40 ms perceptual sync window
    }
}

impl AvLipSync {
    pub fn new(tolerance_us: u32) -> Self {
        Self {
            last_audio_ts_us: None,
            tolerance_us,
        }
    }

    pub fn update_audio_ts(&mut self, ts_us: u32) {
        self.last_audio_ts_us = Some(ts_us);
    }

    pub fn classify_video_frame(&self, video_ts_us: u32) -> LipSyncAction {
        let Some(audio_ts) = self.last_audio_ts_us else {
            return LipSyncAction::Display;
        };
        let delta = video_ts_us.wrapping_sub(audio_ts) as i32;
        let tol = self.tolerance_us as i32;
        if delta.abs() <= tol {
            LipSyncAction::Display
        } else if delta > tol {
            LipSyncAction::Hold
        } else {
            LipSyncAction::Drop
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lipsync_classifies_display_hold_drop() {
        let mut sync = AvLipSync::new(40_000);
        assert_eq!(sync.classify_video_frame(100_000), LipSyncAction::Display);
        sync.update_audio_ts(1_000_000);
        assert_eq!(sync.classify_video_frame(1_020_000), LipSyncAction::Display);
        assert_eq!(sync.classify_video_frame(1_090_000), LipSyncAction::Hold);
        assert_eq!(sync.classify_video_frame(900_000), LipSyncAction::Drop);
    }
}
