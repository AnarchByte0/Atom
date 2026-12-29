//! Unified client state machine shared across Fabric and NeoForge adapters.
//! Owns peer speaking hold timers, distance-based video LOD scheduling,
//! off-screen culling, and round-robin acoustic raycast selection.

use rustc_hash::FxHashMap;

pub const SPEAKING_HOLD_MS: u64 = 300;
pub const OFF_SCREEN_GRACE_MS: u64 = 600;
pub const OFF_SCREEN_INTERVAL_MS: u64 = 500;
pub const LOD_MID_DIST_SQ: f64 = 25.0 * 25.0;
pub const LOD_FAR_DIST_SQ: f64 = 40.0 * 40.0;
pub const LOD_MID_INTERVAL_MS: u64 = 125;
pub const LOD_FAR_INTERVAL_MS: u64 = 250;

#[derive(Debug, Clone)]
pub struct ClientPeerState {
    pub sender_id: u16,
    pub uuid: [u8; 16],
    pub name: String,
    pub last_speaking_ms: u64,
    pub last_rendered_ms: u64,
    pub last_dist_sq: f64,
    pub last_upload_ms: u64,
    pub locally_muted: bool,
    pub volume: f32,
    pub in_group: bool,
}

#[derive(Debug, Default)]
pub struct AtomClientEngine {
    peers: FxHashMap<u16, ClientPeerState>,
    order: Vec<u16>,
    raycast_cursor: usize,
}

impl AtomClientEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_peer(&mut self, sender_id: u16, uuid: [u8; 16], name: String, now_ms: u64) {
        if !self.peers.contains_key(&sender_id) {
            self.order.push(sender_id);
        }
        self.peers.insert(
            sender_id,
            ClientPeerState {
                sender_id,
                uuid,
                name,
                last_speaking_ms: 0,
                last_rendered_ms: now_ms,
                last_dist_sq: 0.0,
                last_upload_ms: 0,
                locally_muted: false,
                volume: 1.0,
                in_group: false,
            },
        );
    }

    pub fn remove_peer(&mut self, sender_id: u16) {
        if self.peers.remove(&sender_id).is_some()
            && let Some(pos) = self.order.iter().position(|&id| id == sender_id)
        {
            self.order.swap_remove(pos);
            if self.raycast_cursor >= self.order.len() {
                self.raycast_cursor = 0;
            }
        }
    }

    pub fn mark_speaking(&mut self, sender_id: u16, now_ms: u64) {
        if let Some(p) = self.peers.get_mut(&sender_id) {
            p.last_speaking_ms = now_ms;
        }
    }

    pub fn is_speaking(&self, sender_id: u16, now_ms: u64) -> bool {
        self.peers
            .get(&sender_id)
            .is_some_and(|p| p.last_speaking_ms > 0 && now_ms.saturating_sub(p.last_speaking_ms) <= SPEAKING_HOLD_MS)
    }

    pub fn mark_rendered(&mut self, sender_id: u16, now_ms: u64) {
        if let Some(p) = self.peers.get_mut(&sender_id) {
            p.last_rendered_ms = now_ms;
        }
    }

    pub fn update_peer_distance(&mut self, sender_id: u16, dist_sq: f64) {
        if let Some(p) = self.peers.get_mut(&sender_id) {
            p.last_dist_sq = dist_sq;
        }
    }

    pub fn video_lod_interval_ms(&self, sender_id: u16, now_ms: u64) -> u64 {
        let Some(p) = self.peers.get(&sender_id) else {
            return OFF_SCREEN_INTERVAL_MS;
        };
        if now_ms.saturating_sub(p.last_rendered_ms) > OFF_SCREEN_GRACE_MS {
            OFF_SCREEN_INTERVAL_MS
        } else if p.last_dist_sq > LOD_FAR_DIST_SQ {
            LOD_FAR_INTERVAL_MS
        } else if p.last_dist_sq > LOD_MID_DIST_SQ {
            LOD_MID_INTERVAL_MS
        } else {
            0
        }
    }

    pub fn should_upload_video(&mut self, sender_id: u16, now_ms: u64) -> bool {
        let interval = self.video_lod_interval_ms(sender_id, now_ms);
        let Some(p) = self.peers.get_mut(&sender_id) else {
            return false;
        };
        if interval > 0 && now_ms.saturating_sub(p.last_upload_ms) < interval {
            return false;
        }
        p.last_upload_ms = now_ms;
        true
    }

    pub fn next_raycast_peers(&mut self, max_per_tick: usize, out: &mut Vec<u16>) {
        out.clear();
        if self.order.is_empty() || max_per_tick == 0 {
            return;
        }
        let n = max_per_tick.min(self.order.len());
        for _ in 0..n {
            let idx = self.raycast_cursor % self.order.len();
            out.push(self.order[idx]);
            self.raycast_cursor = (idx + 1) % self.order.len();
        }
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_speaking_lod_and_round_robin() {
        let mut eng = AtomClientEngine::new();
        eng.register_peer(1, [1; 16], "A".into(), 1000);
        eng.register_peer(2, [2; 16], "B".into(), 1000);
        eng.register_peer(3, [3; 16], "C".into(), 1000);
        eng.register_peer(4, [4; 16], "D".into(), 1000);

        eng.mark_speaking(1, 1000);
        assert!(eng.is_speaking(1, 1200));
        assert!(!eng.is_speaking(1, 1500));

        assert_eq!(eng.video_lod_interval_ms(1, 1100), 0);
        eng.update_peer_distance(1, 30.0 * 30.0);
        assert_eq!(eng.video_lod_interval_ms(1, 1100), LOD_MID_INTERVAL_MS);
        eng.update_peer_distance(1, 50.0 * 50.0);
        assert_eq!(eng.video_lod_interval_ms(1, 1100), LOD_FAR_INTERVAL_MS);
        assert_eq!(eng.video_lod_interval_ms(1, 2000), OFF_SCREEN_INTERVAL_MS);

        assert!(eng.should_upload_video(1, 2000));
        assert!(!eng.should_upload_video(1, 2200));

        let mut batch = Vec::new();
        eng.next_raycast_peers(3, &mut batch);
        assert_eq!(batch, vec![1, 2, 3]);
        eng.next_raycast_peers(3, &mut batch);
        assert_eq!(batch, vec![4, 1, 2]);
    }
}
