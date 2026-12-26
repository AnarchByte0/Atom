use crate::codec::{AudioCodec, ImaAdpcmVoiceCodec, OpusVoiceCodec};
use crate::denoiser::{AudioDenoiser, RNNOISE_FRAME_SIZE, RnNoiseDenoiser};
use crate::device::AudioDeviceManager;
use crate::dsp::{BinauralHrtf, CaveReverb, OcclusionLowPass};
use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, StreamTrait};
use parking_lot::Mutex;
use rtrb::{Consumer, RingBuffer};
use rustc_hash::FxHashMap;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy)]
struct PeerSpatial {
    volume: f32,
    pan: f32,
    occlusion: f32,
    room_size: f32,
}

impl Default for PeerSpatial {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            occlusion: 0.0,
            room_size: 0.0,
        }
    }
}

struct PeerPlayback {
    codec: ImaAdpcmVoiceCodec,
    opus_codec: OpusVoiceCodec,
    lowpass: OcclusionLowPass,
    reverb: CaveReverb,
    hrtf: BinauralHrtf,
    spatial: PeerSpatial,
    samples: VecDeque<f32>,
}

impl PeerPlayback {
    fn new(sample_rate: u32) -> Self {
        Self {
            codec: ImaAdpcmVoiceCodec::new(),
            opus_codec: OpusVoiceCodec::new(),
            lowpass: OcclusionLowPass::new(),
            reverb: CaveReverb::new(sample_rate),
            hrtf: BinauralHrtf::new(sample_rate),
            spatial: PeerSpatial::default(),
            samples: VecDeque::with_capacity(960 * 6),
        }
    }
}

#[derive(Default)]
struct SharedParams {
    mic_gain_bits: AtomicU32,
    master_vol_bits: AtomicU32,
    rnnoise_enabled: AtomicBool,
    opus_mode: AtomicBool,
    muted: AtomicBool,
    monitor_enabled: AtomicBool,
    vu_level_bits: AtomicU32,
    speech_prob_bits: AtomicU32,
    stop: AtomicBool,
}

impl SharedParams {
    fn new() -> Self {
        Self {
            mic_gain_bits: AtomicU32::new(1.0f32.to_bits()),
            master_vol_bits: AtomicU32::new(1.0f32.to_bits()),
            rnnoise_enabled: AtomicBool::new(true),
            opus_mode: AtomicBool::new(true),
            muted: AtomicBool::new(false),
            monitor_enabled: AtomicBool::new(false),
            vu_level_bits: AtomicU32::new(0.0f32.to_bits()),
            speech_prob_bits: AtomicU32::new(0.0f32.to_bits()),
            stop: AtomicBool::new(false),
        }
    }
}

/// Lightweight 1st-order high-pass filter (~100 Hz @ 48 kHz) used on the analysis path
/// to suppress sub-bass desk thumps from spiking the VU meter.
#[derive(Default)]
struct HighPass100Hz {
    prev_in: f32,
    prev_out: f32,
}

impl HighPass100Hz {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = 0.987 * (self.prev_out + x - self.prev_in);
        self.prev_in = x;
        self.prev_out = y;
        y
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

/// Requires sustained neural speech probability across consecutive 10 ms frames
/// so short desk knocks, mouse clicks, and keyboard taps are rejected.
#[derive(Default)]
struct SpeechGate {
    streak: u8,
    smoothed_prob: f32,
}

impl SpeechGate {
    fn update(&mut self, raw_vad_prob: f32) -> f32 {
        let vad = raw_vad_prob.clamp(0.0, 1.0);
        if vad >= 0.50 {
            self.streak = self.streak.saturating_add(1);
        } else if vad < 0.30 {
            self.streak = 0;
        }
        // Require >= 4 consecutive 10 ms frames (40 ms) to reject impulses/thumps
        let target = if self.streak >= 4 { vad } else { 0.0 };
        if target > self.smoothed_prob {
            self.smoothed_prob = (self.smoothed_prob * 0.45 + target * 0.55).clamp(0.0, 1.0);
        } else {
            self.smoothed_prob = (self.smoothed_prob * 0.80).clamp(0.0, 1.0);
        }
        self.smoothed_prob
    }

    fn reset(&mut self) {
        self.streak = 0;
        self.smoothed_prob = 0.0;
    }
}

/// Real-time microphone -> optional RNNoise -> speakers loopback + 3D multi-peer mixer over `cpal`.
/// Owns both streams on a dedicated thread so the handle is always `Send` across all OSes.
pub struct AudioLoopback {
    params: Arc<SharedParams>,
    peers: Arc<Mutex<FxHashMap<u16, PeerPlayback>>>,
    tx_consumer: Consumer<Vec<u8>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AudioLoopback {
    pub fn start(input_idx: Option<usize>, output_idx: Option<usize>) -> Result<Self, String> {
        let params = Arc::new(SharedParams::new());
        let peers = Arc::new(Mutex::new(FxHashMap::default()));
        let (tx_producer, tx_consumer) = RingBuffer::<Vec<u8>>::new(64);
        let worker_params = params.clone();
        let worker_peers = peers.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let worker = thread::spawn(move || {
            if let Err(err) = run_loopback_thread(
                input_idx,
                output_idx,
                worker_params,
                worker_peers,
                tx_producer,
                ready_tx.clone(),
            ) {
                let _ = ready_tx.send(Err(err));
            }
        });

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => Ok(Self {
                params,
                peers,
                tx_consumer,
                worker: Some(worker),
            }),
            Ok(Err(e)) => {
                let _ = worker.join();
                Err(e)
            }
            Err(_) => {
                params.stop.store(true, Ordering::Relaxed);
                let _ = worker.join();
                Err("Timed out starting audio loopback".to_string())
            }
        }
    }

    pub fn set_params(&self, mic_gain: f32, master_vol: f32, rnnoise_enabled: bool, muted: bool) {
        self.params
            .mic_gain_bits
            .store(mic_gain.clamp(0.0, 2.5).to_bits(), Ordering::Relaxed);
        self.params
            .master_vol_bits
            .store(master_vol.clamp(0.0, 2.5).to_bits(), Ordering::Relaxed);
        self.params
            .rnnoise_enabled
            .store(rnnoise_enabled, Ordering::Relaxed);
        self.params.muted.store(muted, Ordering::Relaxed);
        self.params.monitor_enabled.store(!muted, Ordering::Relaxed);
    }

    /// Switches the TX/RX voice codec between IMA-ADPCM (`false`, Atom SFU) and real RFC 6716 Opus (`true`, SVC/Plasmo).
    pub fn set_opus_mode(&self, enabled: bool) {
        self.params.opus_mode.store(enabled, Ordering::Relaxed);
    }

    pub fn vu_level(&self) -> f32 {
        f32::from_bits(self.params.vu_level_bits.load(Ordering::Relaxed))
    }

    /// Smoothed neural speech probability (0.0..=1.0), gated to reject short impulses/thumps.
    pub fn speech_prob(&self) -> f32 {
        f32::from_bits(self.params.speech_prob_bits.load(Ordering::Relaxed))
    }

    /// Pops the next encoded TX audio frame (IMA-ADPCM with DTX) captured from the microphone.
    pub fn poll_tx_audio(&mut self) -> Option<Vec<u8>> {
        self.tx_consumer.pop().ok()
    }

    /// Decodes an incoming peer audio packet (Opus when `opus_mode`, else IMA-ADPCM / PCM16)
    /// and queues it for 3D spatial playback.
    pub fn push_rx_audio(&self, peer_id: u16, encoded: &[u8]) {
        let use_opus = self.params.opus_mode.load(Ordering::Relaxed);
        let mut peers = self.peers.lock();
        let entry = peers
            .entry(peer_id)
            .or_insert_with(|| PeerPlayback::new(48_000));
        if entry.spatial.volume <= 0.001 {
            return;
        }
        let mut pcm_i16 = Vec::with_capacity(960);
        if use_opus {
            if entry.opus_codec.decode(encoded, &mut pcm_i16).is_err() {
                pcm_i16.clear();
                if entry.codec.decode(encoded, &mut pcm_i16).is_err() {
                    return;
                }
            }
        } else if entry.codec.decode(encoded, &mut pcm_i16).is_err() {
            // Fallback: try raw PCM16 if peer sent legacy frame
            if encoded.len() >= 2 && encoded.len().is_multiple_of(2) {
                for chunk in encoded.as_chunks::<2>().0 {
                    pcm_i16.push(i16::from_le_bytes(*chunk));
                }
            } else {
                return;
            }
        }
        let mut samples: Vec<f32> = pcm_i16.iter().map(|&s| s as f32 / 32_768.0).collect();
        entry.lowpass.process(&mut samples, entry.spatial.occlusion);
        entry.reverb.process(&mut samples, entry.spatial.room_size);
        for s in samples {
            if entry.samples.len() >= 48_000 {
                entry.samples.pop_front();
            }
            entry.samples.push_back(s);
        }
    }

    pub fn set_peer_spatial(
        &self,
        peer_id: u16,
        volume: f32,
        pan: f32,
        occlusion: f32,
        room_size: f32,
    ) {
        let mut peers = self.peers.lock();
        let entry = peers
            .entry(peer_id)
            .or_insert_with(|| PeerPlayback::new(48_000));
        entry.spatial = PeerSpatial {
            volume: volume.clamp(0.0, 2.5),
            pan: pan.clamp(-1.0, 1.0),
            occlusion: occlusion.clamp(0.0, 1.0),
            room_size: room_size.clamp(0.0, 1.0),
        };
    }

    pub fn remove_peer(&self, peer_id: u16) {
        self.peers.lock().remove(&peer_id);
    }
}

impl Drop for AudioLoopback {
    fn drop(&mut self) {
        self.params.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

fn run_loopback_thread(
    input_idx: Option<usize>,
    output_idx: Option<usize>,
    params: Arc<SharedParams>,
    peers: Arc<Mutex<FxHashMap<u16, PeerPlayback>>>,
    mut tx_producer: rtrb::Producer<Vec<u8>>,
    ready_tx: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let in_dev = AudioDeviceManager::input_device_by_index(input_idx)
        .ok_or_else(|| "No input audio device available".to_string())?;
    let out_dev = AudioDeviceManager::output_device_by_index(output_idx)
        .ok_or_else(|| "No output audio device available".to_string())?;

    let in_cfg = in_dev
        .default_input_config()
        .map_err(|e| format!("Input config error: {e}"))?;
    let out_cfg = out_dev
        .default_output_config()
        .map_err(|e| format!("Output config error: {e}"))?;

    let in_ch = in_cfg.channels() as usize;
    let out_ch = out_cfg.channels() as usize;
    let in_rate = in_cfg.sample_rate().0 as f32;
    let out_rate = out_cfg.sample_rate().0 as f32;
    let rate_ratio = (in_rate / out_rate).max(0.1);

    let (mut prod, mut cons) = RingBuffer::<f32>::new(16_384);
    let mut denoiser = RnNoiseDenoiser::new();
    let mut vad_analyzer = RnNoiseDenoiser::new();
    let mut vad_copy: Vec<i16> = Vec::with_capacity(RNNOISE_FRAME_SIZE);
    let mut hp_meter = HighPass100Hz::default();
    let mut speech_gate = SpeechGate::default();
    let mut frame_acc: Vec<i16> = Vec::with_capacity(RNNOISE_FRAME_SIZE);
    let mut tx_acc: Vec<i16> = Vec::with_capacity(960);
    let mut tx_codec = ImaAdpcmVoiceCodec::new();
    let mut tx_opus = OpusVoiceCodec::new();
    let mut silent_frames: u32 = 0;
    let p_in = params.clone();

    let mut push_mono = move |sample: f32| {
        if p_in.muted.load(Ordering::Relaxed) {
            p_in.vu_level_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
            p_in.speech_prob_bits
                .store(0.0f32.to_bits(), Ordering::Relaxed);
            speech_gate.reset();
            hp_meter.reset();
            frame_acc.clear();
            tx_acc.clear();
            silent_frames = 0;
            return;
        }
        let gain = f32::from_bits(p_in.mic_gain_bits.load(Ordering::Relaxed));
        let boosted = (sample * gain).clamp(-1.0, 1.0);
        let rnnoise_on = p_in.rnnoise_enabled.load(Ordering::Relaxed);
        let pcm_s = (boosted * 32_767.0) as i16;
        frame_acc.push(pcm_s);

        if !rnnoise_on {
            // Pass raw audio directly when denoiser is disabled; VAD still runs on frame_acc copy
            let _ = prod.push(boosted);
            tx_acc.push(pcm_s);
        }

        if frame_acc.len() >= RNNOISE_FRAME_SIZE {
            let vad_prob = if rnnoise_on {
                let v = denoiser.process_pcm16(&mut frame_acc);
                for &s in &frame_acc {
                    let f = s as f32 / 32_768.0;
                    let _ = prod.push(f);
                    tx_acc.push(s);
                }
                v
            } else {
                vad_copy.clear();
                vad_copy.extend_from_slice(&frame_acc);
                vad_analyzer.process_pcm16(&mut vad_copy)
            };

            let mut sq = 0.0f32;
            for &s in &frame_acc {
                let f = s as f32 / 32_768.0;
                let hp = hp_meter.process(f);
                sq += hp * hp;
            }
            let rms = (sq / frame_acc.len() as f32).sqrt();
            let prev = f32::from_bits(p_in.vu_level_bits.load(Ordering::Relaxed));
            let level = (prev * 0.72 + (rms * 4.5).clamp(0.0, 1.0) * 0.28).clamp(0.0, 1.0);
            p_in.vu_level_bits.store(level.to_bits(), Ordering::Relaxed);

            let speech_prob = speech_gate.update(vad_prob);
            p_in.speech_prob_bits
                .store(speech_prob.to_bits(), Ordering::Relaxed);
            frame_acc.clear();
        }

        if tx_acc.len() >= 960 {
            let mut enc = Vec::with_capacity(512);
            if p_in.opus_mode.load(Ordering::Relaxed) {
                let peak = tx_acc[..960]
                    .iter()
                    .map(|&s| s.saturating_abs())
                    .max()
                    .unwrap_or(0);
                let speech_prob = f32::from_bits(p_in.speech_prob_bits.load(Ordering::Relaxed));
                // Smart Zero-Upload DTX: skip Opus encoding completely when neural SpeechGate
                // sees no voice and peak is quiet for >12 consecutive 20 ms frames (~240 ms hangover).
                if peak < 12 || (speech_prob < 0.20 && peak < 64) {
                    silent_frames = silent_frames.saturating_add(1);
                } else {
                    silent_frames = 0;
                }
                if silent_frames <= 12
                    && tx_opus.encode(&tx_acc[..960], &mut enc).is_ok()
                    && !enc.is_empty()
                {
                    let _ = tx_producer.push(enc);
                }
            } else if tx_codec.encode(&tx_acc[..960], &mut enc).is_ok()
                && !ImaAdpcmVoiceCodec::is_dtx_packet(&enc)
            {
                let _ = tx_producer.push(enc);
            }
            tx_acc.drain(..960);
        }
    };

    let err_fn = |_err| {};
    let in_stream = match in_cfg.sample_format() {
        SampleFormat::F32 => in_dev.build_input_stream(
            &in_cfg.into(),
            move |data: &[f32], _| {
                for frame in data.chunks(in_ch.max(1)) {
                    let mono = frame.iter().copied().sum::<f32>() / frame.len().max(1) as f32;
                    push_mono(mono);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => in_dev.build_input_stream(
            &in_cfg.into(),
            move |data: &[i16], _| {
                for frame in data.chunks(in_ch.max(1)) {
                    let mono = frame.iter().map(|&s| s as f32 / 32_768.0).sum::<f32>()
                        / frame.len().max(1) as f32;
                    push_mono(mono);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => in_dev.build_input_stream(
            &in_cfg.into(),
            move |data: &[u16], _| {
                for frame in data.chunks(in_ch.max(1)) {
                    let mono = frame
                        .iter()
                        .map(|&s| (s as f32 - 32_768.0) / 32_768.0)
                        .sum::<f32>()
                        / frame.len().max(1) as f32;
                    push_mono(mono);
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Unsupported input sample format: {other:?}")),
    }
    .map_err(|e| format!("Failed to open input stream: {e}"))?;

    let p_out = params.clone();
    let out_peers = peers;
    let mut frac = 0.0f32;
    let mut last_sample = 0.0f32;
    let mut pull_stereo = move || -> (f32, f32) {
        let vol = f32::from_bits(p_out.master_vol_bits.load(Ordering::Relaxed));
        let mut mon = 0.0f32;
        if p_out.monitor_enabled.load(Ordering::Relaxed) && !p_out.muted.load(Ordering::Relaxed) {
            if (rate_ratio - 1.0).abs() < 0.01 {
                if let Ok(s) = cons.pop() {
                    last_sample = s;
                } else {
                    last_sample *= 0.92;
                }
            } else {
                frac += rate_ratio;
                while frac >= 1.0 {
                    frac -= 1.0;
                    if let Ok(s) = cons.pop() {
                        last_sample = s;
                    } else {
                        last_sample *= 0.92;
                        break;
                    }
                }
            }
            mon = last_sample;
        }
        let mut left = mon;
        let mut right = mon;
        if let Some(mut map) = out_peers.try_lock() {
            for peer in map.values_mut() {
                if let Some(ps) = peer.samples.pop_front() {
                    let v = peer.spatial.volume;
                    let pan = peer.spatial.pan.clamp(-1.0, 1.0);
                    let (hl, hr) = peer.hrtf.process_sample(ps, pan, 1.0);
                    left += hl * v;
                    right += hr * v;
                }
            }
        }
        ((left * vol).clamp(-1.0, 1.0), (right * vol).clamp(-1.0, 1.0))
    };

    let out_stream = match out_cfg.sample_format() {
        SampleFormat::F32 => out_dev.build_output_stream(
            &out_cfg.into(),
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(out_ch.max(1)) {
                    let (l, r) = pull_stereo();
                    if frame.len() >= 2 {
                        frame[0] = l;
                        frame[1] = r;
                        for ch in &mut frame[2..] {
                            *ch = (l + r) * 0.5;
                        }
                    } else if let Some(ch) = frame.first_mut() {
                        *ch = (l + r) * 0.5;
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => out_dev.build_output_stream(
            &out_cfg.into(),
            move |data: &mut [i16], _| {
                for frame in data.chunks_mut(out_ch.max(1)) {
                    let (l, r) = pull_stereo();
                    let li = (l * 32_767.0) as i16;
                    let ri = (r * 32_767.0) as i16;
                    if frame.len() >= 2 {
                        frame[0] = li;
                        frame[1] = ri;
                    } else if let Some(ch) = frame.first_mut() {
                        *ch = ((l + r) * 0.5 * 32_767.0) as i16;
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => out_dev.build_output_stream(
            &out_cfg.into(),
            move |data: &mut [u16], _| {
                for frame in data.chunks_mut(out_ch.max(1)) {
                    let (l, r) = pull_stereo();
                    let lu = (l * 32_767.0 + 32_768.0).clamp(0.0, 65_535.0) as u16;
                    let ru = (r * 32_767.0 + 32_768.0).clamp(0.0, 65_535.0) as u16;
                    if frame.len() >= 2 {
                        frame[0] = lu;
                        frame[1] = ru;
                    } else if let Some(ch) = frame.first_mut() {
                        *ch = ((l + r) * 0.5 * 32_767.0 + 32_768.0).clamp(0.0, 65_535.0) as u16;
                    }
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Unsupported output sample format: {other:?}")),
    }
    .map_err(|e| format!("Failed to open output stream: {e}"))?;

    in_stream
        .play()
        .map_err(|e| format!("Failed to play input stream: {e}"))?;
    out_stream
        .play()
        .map_err(|e| format!("Failed to play output stream: {e}"))?;

    let _ = ready_tx.send(Ok(()));

    while !params.stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(20));
    }

    drop(in_stream);
    drop(out_stream);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::SpeechGate;

    #[test]
    fn speech_gate_rejects_short_impulses_and_accepts_sustained_speech() {
        let mut gate = SpeechGate::default();
        // 3 consecutive high-VAD frames (30 ms knock/tap) must stay rejected at 0.0
        for _ in 0..3 {
            assert_eq!(gate.update(0.95), 0.0);
        }
        // Drop resets the streak
        assert_eq!(gate.update(0.10), 0.0);
        assert_eq!(gate.update(0.90), 0.0);
        assert_eq!(gate.update(0.90), 0.0);
        assert_eq!(gate.update(0.90), 0.0);
        // 4th consecutive frame (40 ms sustained speech) begins ramping up
        let p4 = gate.update(0.95);
        assert!(p4 > 0.50, "expected p4 > 0.50, got {p4}");
        let p5 = gate.update(0.95);
        assert!(p5 > p4, "expected monotonic ramp: {p5} > {p4}");
    }
}
