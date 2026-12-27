use crate::hw_codec::VideoCodecPipeline;
use std::collections::HashMap;

/// Manages independent decoders for In-World video screens keyed by `screen_id`.
#[derive(Default)]
pub struct InWorldScreenManager {
    screens: HashMap<u32, VideoCodecPipeline>,
}

impl InWorldScreenManager {
    pub fn new() -> Self {
        Self {
            screens: HashMap::new(),
        }
    }

    pub fn decode_screen_rgba(
        &mut self,
        screen_id: u32,
        packet: &[u8],
    ) -> Option<(u32, u32, Vec<u8>)> {
        self.screens
            .entry(screen_id)
            .or_default()
            .decode_to_rgba(packet)
    }

    pub fn remove_screen(&mut self, screen_id: u32) {
        self.screens.remove(&screen_id);
    }

    pub fn active_screen_count(&self) -> usize {
        self.screens.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::CompactYuvCodec;

    #[test]
    fn independent_in_world_screens_decode_and_clean_up() {
        let (w, h) = (16u32, 16u32);
        let mut red = vec![0u8; (w * h * 4) as usize];
        let mut blue = vec![0u8; (w * h * 4) as usize];
        for px in red.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[220, 20, 20, 255]);
        }
        for px in blue.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[20, 20, 220, 255]);
        }
        let mut enc = CompactYuvCodec::new();
        let pkt_red = enc.encode_rgba(w, h, &red).expect("encode red");
        let pkt_blue = enc.encode_rgba(w, h, &blue).expect("encode blue");

        let mut mgr = InWorldScreenManager::new();
        let (w1, h1, out1) = mgr.decode_screen_rgba(1, &pkt_red).expect("screen 1");
        let (w2, h2, out2) = mgr.decode_screen_rgba(2, &pkt_blue).expect("screen 2");
        assert_eq!((w1, h1), (w, h));
        assert_eq!((w2, h2), (w, h));
        assert!(out1[0] > out1[2], "screen 1 should be red");
        assert!(out2[2] > out2[0], "screen 2 should be blue");
        assert_eq!(mgr.active_screen_count(), 2);

        mgr.remove_screen(1);
        assert_eq!(mgr.active_screen_count(), 1);
        mgr.remove_screen(2);
        assert_eq!(mgr.active_screen_count(), 0);
    }
}
