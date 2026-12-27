use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const WAV_HEADER_LEN: u64 = 44;

struct WavTrack {
    file: File,
    data_bytes: u64,
    sample_rate: u32,
}

impl WavTrack {
    fn create(path: &Path, sample_rate: u32) -> io::Result<Self> {
        let mut file = File::create(path)?;
        // Placeholder 44-byte RIFF/WAVE header, patched on finish/drop.
        file.write_all(&[0u8; 44])?;
        Ok(Self {
            file,
            data_bytes: 0,
            sample_rate,
        })
    }

    fn write_pcm16(&mut self, samples: &[i16]) -> io::Result<()> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for &s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        self.file.write_all(&bytes)?;
        self.data_bytes = self.data_bytes.saturating_add(bytes.len() as u64);
        Ok(())
    }

    fn finalize(&mut self) -> io::Result<()> {
        let data_len = self.data_bytes.min(u32::MAX as u64) as u32;
        let riff_size = data_len.saturating_add((WAV_HEADER_LEN - 8) as u32);
        let byte_rate = self.sample_rate.saturating_mul(2); // mono, 16-bit

        let mut header = [0u8; 44];
        header[0..4].copy_from_slice(b"RIFF");
        header[4..8].copy_from_slice(&riff_size.to_le_bytes());
        header[8..12].copy_from_slice(b"WAVE");
        header[12..16].copy_from_slice(b"fmt ");
        header[16..20].copy_from_slice(&16u32.to_le_bytes()); // PCM chunk size
        header[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM format
        header[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
        header[24..28].copy_from_slice(&self.sample_rate.to_le_bytes());
        header[28..32].copy_from_slice(&byte_rate.to_le_bytes());
        header[32..34].copy_from_slice(&2u16.to_le_bytes()); // block align
        header[34..36].copy_from_slice(&16u16.to_le_bytes()); // bits per sample
        header[36..40].copy_from_slice(b"data");
        header[40..44].copy_from_slice(&data_len.to_le_bytes());

        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header)?;
        self.file.flush()
    }
}

impl Drop for WavTrack {
    fn drop(&mut self) {
        let _ = self.finalize();
    }
}

/// Multi-track per-player WAV recorder (48 kHz mono 16-bit PCM).
/// Writes `local_mic.wav` and `peer_<id>.wav` inside the target session directory.
pub struct MultiTrackRecorder {
    dir: PathBuf,
    sample_rate: u32,
    local: Option<WavTrack>,
    peers: HashMap<u16, WavTrack>,
}

impl MultiTrackRecorder {
    pub fn start(dir: &Path, sample_rate: u32) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| format!("Failed to create recording dir: {e}"))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            sample_rate: sample_rate.max(8_000),
            local: None,
            peers: HashMap::new(),
        })
    }

    pub fn record_local(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        if self.local.is_none() {
            let path = self.dir.join("local_mic.wav");
            if let Ok(track) = WavTrack::create(&path, self.sample_rate) {
                self.local = Some(track);
            } else {
                return;
            }
        }
        if let Some(track) = self.local.as_mut() {
            let _ = track.write_pcm16(samples);
        }
    }

    pub fn record_peer(&mut self, peer_id: u16, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        let dir = &self.dir;
        let sample_rate = self.sample_rate;
        let entry = match self.peers.entry(peer_id) {
            std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => {
                let path = dir.join(format!("peer_{peer_id}.wav"));
                let Ok(track) = WavTrack::create(&path, sample_rate) else {
                    return;
                };
                v.insert(track)
            }
        };
        let _ = entry.write_pcm16(samples);
    }

    pub fn finish(mut self) {
        if let Some(mut local) = self.local.take() {
            let _ = local.finalize();
        }
        for (_, mut track) in self.peers.drain() {
            let _ = track.finalize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MultiTrackRecorder;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn writes_separate_local_and_peer_wav_tracks_with_valid_headers() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("atom_rec_test_{nanos}"));

        {
            let mut rec = MultiTrackRecorder::start(&dir, 48_000).expect("start recorder");
            rec.record_local(&[100i16; 480]);
            rec.record_peer(7, &[-200i16; 960]);
            rec.finish();
        }

        let local_bytes = fs::read(dir.join("local_mic.wav")).expect("local_mic.wav");
        assert_eq!(&local_bytes[0..4], b"RIFF");
        assert_eq!(&local_bytes[8..12], b"WAVE");
        assert_eq!(&local_bytes[36..40], b"data");
        assert_eq!(
            u32::from_le_bytes(local_bytes[40..44].try_into().unwrap()),
            480 * 2
        );
        assert_eq!(local_bytes.len(), 44 + 480 * 2);

        let peer_bytes = fs::read(dir.join("peer_7.wav")).expect("peer_7.wav");
        assert_eq!(&peer_bytes[0..4], b"RIFF");
        assert_eq!(&peer_bytes[8..12], b"WAVE");
        assert_eq!(&peer_bytes[36..40], b"data");
        assert_eq!(
            u32::from_le_bytes(peer_bytes[40..44].try_into().unwrap()),
            960 * 2
        );
        assert_eq!(peer_bytes.len(), 44 + 960 * 2);

        let _ = fs::remove_dir_all(&dir);
    }
}
