use crate::{VideoError, codec::EncodedFrame};
use atom_protocol::{SpatialLayer, StreamType, TemporalLayer, VideoCodecId, VideoMeta};

/// Max payload bytes per UDP video fragment (fits under 1200B MTU with 36B header+nonce+tag + 4B timestamp).
pub const MAX_VIDEO_FRAG_PAYLOAD: usize = 1100;
pub const MAX_FRAGS_PER_FRAME: usize = 63;

#[derive(Debug, Clone)]
pub struct VideoFragment {
    pub meta: VideoMeta,
    pub payload: Vec<u8>, // first 4 bytes are `timestamp_us` (BE) on frag_idx == 0
}

pub struct VideoFragmenter {
    next_frame_id: u8,
}

impl Default for VideoFragmenter {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoFragmenter {
    pub fn new() -> Self {
        Self { next_frame_id: 0 }
    }

    pub fn fragment(
        &mut self,
        frame: &EncodedFrame,
        stream_type: StreamType,
    ) -> Result<Vec<VideoFragment>, VideoError> {
        let mut full = Vec::with_capacity(4 + frame.data.len());
        full.extend_from_slice(&frame.timestamp_us.to_be_bytes());
        full.extend_from_slice(&frame.data);

        let max_frame_bytes = MAX_FRAGS_PER_FRAME * MAX_VIDEO_FRAG_PAYLOAD;
        if full.len() > max_frame_bytes {
            return Err(VideoError::FrameTooLarge {
                got: full.len(),
                max: max_frame_bytes,
            });
        }

        let frag_cnt = full.len().div_ceil(MAX_VIDEO_FRAG_PAYLOAD).max(1) as u8;
        let frame_id = self.next_frame_id;
        self.next_frame_id = self.next_frame_id.wrapping_add(1);

        let mut out = Vec::with_capacity(frag_cnt as usize);
        for (idx, chunk) in full.chunks(MAX_VIDEO_FRAG_PAYLOAD).enumerate() {
            out.push(VideoFragment {
                meta: VideoMeta {
                    stream_type,
                    codec: frame.codec,
                    spatial_layer: frame.spatial_layer,
                    temporal_layer: frame.temporal_layer,
                    is_keyframe: frame.is_keyframe,
                    frame_id,
                    frag_idx: idx as u8,
                    frag_cnt,
                },
                payload: chunk.to_vec(),
            });
        }
        Ok(out)
    }
}

/// How many incomplete frames may be reassembled in parallel. UDP reordering and
/// interleaved LOW/MID simulcast fragments must not destroy each other; when the
/// window is full the oldest partial is evicted (counted in `dropped`).
pub const MAX_ACTIVE_PARTIALS: usize = 4;

struct PartialFrame {
    frame_id: u8,
    frag_cnt: u8,
    codec: VideoCodecId,
    spatial_layer: SpatialLayer,
    temporal_layer: TemporalLayer,
    is_keyframe: bool,
    received: usize,
    bytes: usize,
    order: u64,
    parts: Vec<Option<Vec<u8>>>,
}

#[derive(Default)]
pub struct VideoReassembler {
    partials: Vec<PartialFrame>,
    /// Reused assembly buffer: sized once from the tracked byte total instead of
    /// growing (and reallocating) incrementally for every completed frame.
    assembly: Vec<u8>,
    dropped: u64,
    next_order: u64,
}

impl VideoReassembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Total incomplete frames evicted so far (drives receiver-side PLI upstream).
    pub fn dropped_count(&self) -> u64 {
        self.dropped
    }

    /// Returns and resets the evicted-frame count since the last call.
    pub fn take_dropped(&mut self) -> u64 {
        std::mem::take(&mut self.dropped)
    }

    /// Feeds one decrypted video fragment. Returns Some(EncodedFrame) once all fragments arrive.
    /// Fragments of several frames (and both spatial layers) may interleave freely;
    /// slots are keyed by (frame_id, spatial_layer, frag_cnt).
    pub fn push(&mut self, meta: VideoMeta, payload: Vec<u8>) -> Result<Option<EncodedFrame>, VideoError> {
        if meta.frag_cnt == 0 || meta.frag_idx >= meta.frag_cnt || meta.frag_cnt as usize > MAX_FRAGS_PER_FRAME {
            return Err(VideoError::InvalidFragment);
        }

        let pos = match self.partials.iter().position(|p| {
            p.frame_id == meta.frame_id && p.spatial_layer == meta.spatial_layer && p.frag_cnt == meta.frag_cnt
        }) {
            Some(pos) => pos,
            None => {
                if self.partials.len() >= MAX_ACTIVE_PARTIALS {
                    let oldest = self
                        .partials
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, p)| p.order)
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    self.partials.remove(oldest);
                    self.dropped += 1;
                }
                let order = self.next_order;
                self.next_order = self.next_order.wrapping_add(1);
                self.partials.push(PartialFrame {
                    frame_id: meta.frame_id,
                    frag_cnt: meta.frag_cnt,
                    codec: meta.codec,
                    spatial_layer: meta.spatial_layer,
                    temporal_layer: meta.temporal_layer,
                    is_keyframe: meta.is_keyframe,
                    received: 0,
                    bytes: 0,
                    order,
                    parts: vec![None; meta.frag_cnt as usize],
                });
                self.partials.len() - 1
            }
        };

        let idx = meta.frag_idx as usize;
        {
            let cur = &mut self.partials[pos];
            if cur.parts[idx].is_none() {
                cur.bytes += payload.len();
                cur.parts[idx] = Some(payload);
                cur.received += 1;
            }
        }

        let complete = self.partials[pos].received == meta.frag_cnt as usize;
        if !complete {
            return Ok(None);
        }
        let done = self.partials.remove(pos);
        if done.bytes < 4 {
            return Err(VideoError::InvalidFragment);
        }
        self.assembly.clear();
        self.assembly.reserve(done.bytes);
        for p in done.parts {
            self.assembly.extend_from_slice(&p.unwrap());
        }
        let timestamp_us = u32::from_be_bytes([
            self.assembly[0],
            self.assembly[1],
            self.assembly[2],
            self.assembly[3],
        ]);
        let data = self.assembly[4..].to_vec();
        Ok(Some(EncodedFrame {
            codec: done.codec,
            spatial_layer: done.spatial_layer,
            temporal_layer: done.temporal_layer,
            is_keyframe: done.is_keyframe,
            timestamp_us,
            data,
        }))
    }
}
