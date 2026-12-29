use std::time::{Duration, Instant};

/// Simple per-sender token bucket for Anti-DDoS rate limiting.
#[derive(Debug, Clone)]
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_refill: Instant,
}

impl TokenBucket {
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            capacity,
            tokens: capacity,
            refill_per_sec,
            last_refill: Instant::now(),
        }
    }

    pub fn allow(&mut self, cost: f64) -> bool {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        if elapsed > 0.0 {
            self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(self.capacity);
            self.last_refill = now;
        }
        if self.tokens >= cost {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone)]
pub struct PeerRateLimiter {
    pub audio_pps: TokenBucket,
    pub video_bps: TokenBucket,
    pub control_pps: TokenBucket,
    pub last_pli: Option<Instant>,
    pub pli_cooldown: Duration,
}

impl Default for PeerRateLimiter {
    fn default() -> Self {
        Self::with_video_kbps(1200)
    }
}

impl PeerRateLimiter {
    /// Creates a rate limiter whose video bucket enforces `kbps` sustained bitrate
    /// (`0` = effectively unlimited).
    pub fn with_video_kbps(kbps: u32) -> Self {
        let video_bps = if kbps == 0 {
            TokenBucket::new(100_000_000.0, 100_000_000.0)
        } else {
            let sustained = kbps as f64 * 125.0; // kbps -> bytes/sec
            let burst = (sustained * 1.5).max(8_192.0);
            TokenBucket::new(burst, sustained)
        };
        Self {
            audio_pps: TokenBucket::new(120.0, 80.0), // up to 80 audio pkts/sec
            video_bps,
            control_pps: TokenBucket::new(240.0, 120.0),
            last_pli: None,
            pli_cooldown: Duration::from_millis(500),
        }
    }

    pub fn set_video_kbps(&mut self, kbps: u32) {
        self.video_bps = if kbps == 0 {
            TokenBucket::new(100_000_000.0, 100_000_000.0)
        } else {
            let sustained = kbps as f64 * 125.0;
            let burst = (sustained * 1.5).max(8_192.0);
            TokenBucket::new(burst, sustained)
        };
    }

    pub fn allow_pli(&mut self) -> bool {
        let now = Instant::now();
        match self.last_pli {
            Some(prev) if now.duration_since(prev) < self.pli_cooldown => false,
            _ => {
                self.last_pli = Some(now);
                true
            }
        }
    }
}
