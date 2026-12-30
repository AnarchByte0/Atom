use crate::codec::{AudioCodec, ImaAdpcmVoiceCodec, OpusVoiceCodec};
use crate::denoiser::{AudioDenoiser, RNNOISE_FRAME_SIZE, RnNoiseDenoiser};
use crate::device::AudioDeviceManager;
use crate::dsp::{
    AutomaticGainControl, BinauralHrtf, MegaphoneFilter, OcclusionLowPass, RadioSquelchSynth,
    StereoCaveReverb, StreamingResampler, UnderwaterLowPass,
};
use crate::recorder::MultiTrackRecorder;
use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, StreamTrait};
use parking_lot::Mutex;
use rtrb::{Consumer, RingBuffer};
use rustc_hash::FxHashMap;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy)]
struct PeerSpatial {
    volume: f32,
    pan: f32,
    front_dot: f32,
    elev_dot: f32,
    occlusion: f32,
    room_size: f32,
}

impl Default for PeerSpatial {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            front_dot: 1.0,
            elev_dot: 0.0,
            occlusion: 0.0,
            room_size: 0.0,
        }
    }
}

/// Decode, reorder, PLC/FEC, occlusion low-pass, and resampling state for one peer.
/// Stored under its own `decoders` mutex so heavy Opus decoding never blocks the
/// real-time `cpal` output callback.
struct PeerDecoder {
    codec: ImaAdpcmVoiceCodec,
    opus_codec: OpusVoiceCodec,
    lowpass: OcclusionLowPass,
    resampler: StreamingResampler,
    last_seq: Option<u64>,
    /// Out-of-order sequenced packets held for reordering (SVC AudioPacketBuffer analogue).
    pending: Vec<(u64, Vec<u8>)>,
    last_occlusion: f32,
}

impl PeerDecoder {
    fn new() -> Self {
        Self {
            codec: ImaAdpcmVoiceCodec::new(),
            opus_codec: OpusVoiceCodec::new(),
            lowpass: OcclusionLowPass::new(),
            resampler: StreamingResampler::new(),
            last_seq: None,
            pending: Vec::new(),
            last_occlusion: 0.0,
        }
    }

    fn reset_stream(&mut self) {
        self.opus_codec.reset();
        self.resampler.reset();
        self.pending.clear();
        self.last_seq = None;
    }
}

/// Lightweight real-time playback state mixed in the `cpal` output callback.
struct PeerPlayback {
    stereo_reverb: StereoCaveReverb,
    hrtf: BinauralHrtf,
    spatial: PeerSpatial,
    smoothed_vol: f32,
    smoothed_pan: f32,
    smoothed_front: f32,
    air_lp: f32,
    last_out_l: f32,
    last_out_r: f32,
    samples: VecDeque<f32>,
    /// Jitter-buffer state: playback starts after adaptive prebuffer (20–80 ms), resets after starvation.
    started: bool,
    starve_frames: u32,
    target_prebuffer_samples: usize,
    clean_frames: u32,
    /// Consecutive near-silent samples for DTX / silence fast-path DSP bypass.
    silence_samples: u32,
}

impl PeerPlayback {
    fn new(sample_rate: u32) -> Self {
        let min_prebuf = (sample_rate as usize / 50).max(1); // 20 ms
        Self {
            stereo_reverb: StereoCaveReverb::new(sample_rate),
            hrtf: BinauralHrtf::new(sample_rate),
            spatial: PeerSpatial::default(),
            smoothed_vol: 1.0,
            smoothed_pan: 0.0,
            smoothed_front: 1.0,
            air_lp: 0.0,
            last_out_l: 0.0,
            last_out_r: 0.0,
            samples: VecDeque::with_capacity(960 * 10),
            started: false,
            starve_frames: 0,
            target_prebuffer_samples: min_prebuf,
            clean_frames: 0,
            silence_samples: 0,
        }
    }

    fn queue(&mut self, samples: Vec<f32>, max_queue: usize) {
        for s in samples {
            if self.samples.len() >= max_queue {
                self.samples.pop_front();
            }
            self.samples.push_back(s);
        }
    }
}

#[derive(Default)]
struct SharedParams {
    mic_gain_bits: AtomicU32,
    master_vol_bits: AtomicU32,
    /// Output device sample rate, set by the loopback thread at startup.
    /// Peer Opus frames are decoded at 48 kHz and resampled to this rate.
    out_rate_hz: AtomicU32,
    rnnoise_enabled: AtomicBool,
    agc_enabled: AtomicBool,
    opus_mode: AtomicBool,
    muted: AtomicBool,
    monitor_enabled: AtomicBool,
    vu_level_bits: AtomicU32,
    speech_prob_bits: AtomicU32,
    /// Bitflags: 1 = megaphone TX, 2 = underwater TX, 4 = underwater RX.
    fx_flags: AtomicU8,
    /// One-shot trigger: 0 = none, 1 = start chirp, 2 = end chirp.
    squelch_trigger: AtomicU8,
    stop: AtomicBool,
}

impl SharedParams {
    fn new() -> Self {
        Self {
            mic_gain_bits: AtomicU32::new(1.0f32.to_bits()),
            master_vol_bits: AtomicU32::new(1.0f32.to_bits()),
            out_rate_hz: AtomicU32::new(48_000),
            rnnoise_enabled: AtomicBool::new(true),
            agc_enabled: AtomicBool::new(false),
            opus_mode: AtomicBool::new(true),
            muted: AtomicBool::new(false),
            monitor_enabled: AtomicBool::new(false),
            vu_level_bits: AtomicU32::new(0.0f32.to_bits()),
            speech_prob_bits: AtomicU32::new(0.0f32.to_bits()),
            fx_flags: AtomicU8::new(0),
            squelch_trigger: AtomicU8::new(0),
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
        if vad >= 0.35 {
            self.streak = self.streak.saturating_add(1);
        } else if vad < 0.20 {
            self.streak = 0;
        }
        // Require >= 2 consecutive 10 ms frames (20 ms) to reject 1-frame clicks
        // without swallowing words on pre-denoised mics (NVIDIA Broadcast / Krisp).
        let target = if self.streak >= 2 { vad } else { 0.0 };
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
    decoders: Arc<Mutex<FxHashMap<u16, PeerDecoder>>>,
    peers: Arc<Mutex<FxHashMap<u16, PeerPlayback>>>,
    recorder: Arc<Mutex<Option<MultiTrackRecorder>>>,
    recording_active: Arc<AtomicBool>,
    tx_consumer: Consumer<Vec<u8>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AudioLoopback {
    pub fn start(input_idx: Option<usize>, output_idx: Option<usize>) -> Result<Self, String> {
        let params = Arc::new(SharedParams::new());
        let decoders = Arc::new(Mutex::new(FxHashMap::default()));
        let peers = Arc::new(Mutex::new(FxHashMap::default()));
        let recorder = Arc::new(Mutex::new(None));
        let recording_active = Arc::new(AtomicBool::new(false));
        let (tx_producer, tx_consumer) = RingBuffer::<Vec<u8>>::new(64);
        let worker_params = params.clone();
        let worker_peers = peers.clone();
        let worker_rec = recorder.clone();
        let worker_rec_active = recording_active.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let worker = thread::spawn(move || {
            if let Err(err) = run_loopback_thread(
                input_idx,
                output_idx,
                worker_params,
                worker_peers,
                worker_rec,
                worker_rec_active,
                tx_producer,
                ready_tx.clone(),
            ) {
                let _ = ready_tx.send(Err(err));
            }
        });

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => Ok(Self {
                params,
                decoders,
                peers,
                recorder,
                recording_active,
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
        // NOTE: monitor (self-hearing) is controlled separately via `set_monitor`.
        // Deriving it from `muted` here forced callers to zero the master volume
        // to silence the monitor, which also silenced all remote peers.
    }

    /// Enables/disables local microphone monitoring (hearing yourself).
    /// Independent of `master_vol`, which gates remote-peer playback.
    pub fn set_monitor(&self, enabled: bool) {
        self.params
            .monitor_enabled
            .store(enabled, Ordering::Relaxed);
    }

    /// Starts multi-track per-player WAV recording in `dir`.
    pub fn start_recording(&self, dir: &std::path::Path) -> Result<(), String> {
        let rec = MultiTrackRecorder::start(dir, 48_000)?;
        *self.recorder.lock() = Some(rec);
        self.recording_active.store(true, Ordering::Release);
        Ok(())
    }

    /// Stops and finalizes all open multi-track WAV files.
    pub fn stop_recording(&self) {
        self.recording_active.store(false, Ordering::Release);
        if let Some(rec) = self.recorder.lock().take() {
            rec.finish();
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording_active.load(Ordering::Acquire)
    }

    /// Enables/disables Automatic Microphone Gain Control (AGC).
    pub fn set_agc(&self, enabled: bool) {
        self.params.agc_enabled.store(enabled, Ordering::Relaxed);
    }

    /// Switches the TX/RX voice codec between IMA-ADPCM (`false`, Atom SFU) and real RFC 6716 Opus (`true`, SVC/Plasmo).
    /// Enables or disables real-time voice FX bitflags (`1`=megaphone, `2`=underwater TX, `4`=underwater RX).
    pub fn set_fx_flags(&self, flags: u8) {
        self.params.fx_flags.store(flags, Ordering::Relaxed);
    }

    /// Triggers a zero-allocation radio squelch chirp on the audio output (`is_end=true` for release tail).
    pub fn trigger_squelch(&self, is_end: bool) {
        self.params
            .squelch_trigger
            .store(if is_end { 2 } else { 1 }, Ordering::Relaxed);
    }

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
        self.push_rx_audio_sequenced(peer_id, -1, encoded);
    }

    /// Like `push_rx_audio`, but with the sender packet sequence for loss
    /// concealment (mirrors SVC's AudioPacketBuffer): sequence gaps insert
    /// faded PLC frames, duplicates/late packets are dropped.
    /// `sequence < 0` disables sequence handling.
    pub fn push_rx_audio_sequenced(&self, peer_id: u16, sequence: i64, encoded: &[u8]) {
        let use_opus = self.params.opus_mode.load(Ordering::Relaxed);
        let out_rate = self.params.out_rate_hz.load(Ordering::Relaxed).max(8_000);
        let mut out_samples = Vec::with_capacity(960);

        // Perform all reordering, Opus decoding, FEC/PLC, occlusion low-pass,
        // and streaming resampling under `decoders.lock()` so the real-time
        // `cpal` output callback never stalls waiting on Opus decode.
        {
            let mut decoders = self.decoders.lock();
            let entry = decoders
                .entry(peer_id)
                .or_insert_with(PeerDecoder::new);

            // SVC sends a 0-byte packet at end-of-speech to flush the decoder.
            if encoded.is_empty() {
                entry.reset_stream();
                return;
            }

            if sequence < 0 {
                self.decode_into(entry, encoded, use_opus, peer_id, out_rate, &mut out_samples);
            } else {
                // Sequenced path (mirrors SVC AudioPacketBuffer): hold slightly
                // out-of-order packets, release in sequence order, conceal small gaps.
                const REORDER_MAX: usize = 4;
                let seq = sequence as u64;
                if let Some(last) = entry.last_seq
                    && last.saturating_sub(seq) > 50
                {
                    entry.reset_stream();
                }
                if entry.last_seq.is_some_and(|last| seq <= last) {
                    return; // duplicate or late packet, already played past it
                }
                if entry.pending.iter().any(|(s, _)| *s == seq) {
                    return; // already buffered
                }
                let pos = entry.pending.partition_point(|(s, _)| *s < seq);
                entry.pending.insert(pos, (seq, encoded.to_vec()));
                while let Some((next_seq, _)) = entry.pending.first() {
                    let next_seq = *next_seq;
                    let flush = match entry.last_seq {
                        None => true,
                        Some(last) => next_seq == last + 1 || entry.pending.len() > REORDER_MAX,
                    };
                    if !flush {
                        break;
                    }
                    let (_, data) = entry.pending.remove(0);
                    self.flush_sequenced(
                        entry,
                        next_seq,
                        &data,
                        use_opus,
                        peer_id,
                        out_rate,
                        &mut out_samples,
                    );
                }
            }
        }

        if out_samples.is_empty() {
            return;
        }
        // Brief lock (~200 ns) to enqueue ready PCM samples and refresh occlusion.
        let max_queue = (out_rate as f32 * 0.28).max(960.0) as usize;
        let occ = {
            let mut peers = self.peers.lock();
            let playback = peers
                .entry(peer_id)
                .or_insert_with(|| PeerPlayback::new(out_rate));
            playback.queue(out_samples, max_queue);
            playback.spatial.occlusion
        };
        if let Some(mut decoders) = self.decoders.try_lock()
            && let Some(dec) = decoders.get_mut(&peer_id)
        {
            dec.last_occlusion = occ;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn flush_sequenced(
        &self,
        entry: &mut PeerDecoder,
        seq: u64,
        encoded: &[u8],
        use_opus: bool,
        peer_id: u16,
        out_rate: u32,
        out_samples: &mut Vec<f32>,
    ) {
        if let Some(last) = entry.last_seq {
            let gap = seq.saturating_sub(last + 1);
            if gap > 5 {
                // >100 ms gap (e.g. lost 0-byte end-of-speech flush between sentences):
                // treat as a new talkspurt — reset cleanly without injecting fake PLC.
                entry.opus_codec.reset();
                entry.resampler.reset();
            } else if gap == 1 && use_opus && !encoded.is_empty() {
                let mut pcm_i16 = Vec::with_capacity(960);
                if !entry.opus_codec.decode_fec(encoded, 960, &mut pcm_i16) {
                    entry.opus_codec.conceal_loss(960, &mut pcm_i16);
                }
                Self::process_pcm(entry, &pcm_i16, out_rate, out_samples);
            } else if gap > 0 {
                let plc_frames = gap.min(3) as usize;
                for _ in 0..plc_frames {
                    let mut pcm_i16 = Vec::with_capacity(960);
                    if use_opus {
                        entry.opus_codec.conceal_loss(960, &mut pcm_i16);
                    } else {
                        pcm_i16.resize(960, 0);
                    }
                    Self::process_pcm(entry, &pcm_i16, out_rate, out_samples);
                }
            }
        }
        self.decode_into(entry, encoded, use_opus, peer_id, out_rate, out_samples);
        entry.last_seq = Some(seq);
    }

    fn process_pcm(
        entry: &mut PeerDecoder,
        pcm_i16: &[i16],
        out_rate: u32,
        out_samples: &mut Vec<f32>,
    ) {
        if pcm_i16.is_empty() {
            return;
        }
        let mut samples: Vec<f32> = pcm_i16.iter().map(|&s| s as f32 / 32_768.0).collect();
        entry.lowpass.process(&mut samples, entry.last_occlusion);
        entry.resampler.process(&samples, 48_000, out_rate, out_samples);
    }

    fn decode_into(
        &self,
        entry: &mut PeerDecoder,
        encoded: &[u8],
        use_opus: bool,
        peer_id: u16,
        out_rate: u32,
        out_samples: &mut Vec<f32>,
    ) {
        let mut pcm_i16 = Vec::with_capacity(960);
        if use_opus {
            if let Err(e) = entry.opus_codec.decode(encoded, &mut pcm_i16) {
                eprintln!("[Atom][AUDIO-RX] opus decode failed (peer={peer_id}, {}B): {e:?}", encoded.len());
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
        if pcm_i16.is_empty() {
            return;
        }
        if self.recording_active.load(Ordering::Relaxed)
            && let Some(rec) = self.recorder.lock().as_mut()
        {
            rec.record_peer(peer_id, &pcm_i16);
        }
        Self::process_pcm(entry, &pcm_i16, out_rate, out_samples);
    }

    pub fn set_peer_spatial(
        &self,
        peer_id: u16,
        volume: f32,
        pan: f32,
        occlusion: f32,
        room_size: f32,
    ) {
        self.set_peer_spatial_3d(peer_id, volume, pan, 1.0, 0.0, occlusion, room_size);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_peer_spatial_3d(
        &self,
        peer_id: u16,
        volume: f32,
        pan: f32,
        front_dot: f32,
        elev_dot: f32,
        occlusion: f32,
        room_size: f32,
    ) {
        let out_rate = self.params.out_rate_hz.load(Ordering::Relaxed).max(8_000);
        let mut peers = self.peers.lock();
        let entry = peers
            .entry(peer_id)
            .or_insert_with(|| PeerPlayback::new(out_rate));
        entry.spatial = PeerSpatial {
            volume: volume.clamp(0.0, 2.5),
            pan: pan.clamp(-1.0, 1.0),
            front_dot: front_dot.clamp(-1.0, 1.0),
            elev_dot: elev_dot.clamp(-1.0, 1.0),
            occlusion: occlusion.clamp(0.0, 1.0),
            room_size: room_size.clamp(0.0, 1.0),
        };
    }

    pub fn remove_peer(&self, peer_id: u16) {
        self.decoders.lock().remove(&peer_id);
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

#[allow(clippy::too_many_arguments)]
fn run_loopback_thread(
    input_idx: Option<usize>,
    output_idx: Option<usize>,
    params: Arc<SharedParams>,
    peers: Arc<Mutex<FxHashMap<u16, PeerPlayback>>>,
    recorder: Arc<Mutex<Option<MultiTrackRecorder>>>,
    recording_active: Arc<AtomicBool>,
    mut tx_producer: rtrb::Producer<Vec<u8>>,
    ready_tx: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let out_dev = AudioDeviceManager::output_device_by_index(output_idx)
        .ok_or_else(|| "No output audio device available".to_string())?;
    let out_cfg = out_dev
        .default_output_config()
        .map_err(|e| format!("Output config error: {e}"))?;
    let out_ch = out_cfg.channels() as usize;
    let out_rate = out_cfg.sample_rate().0 as f32;
    params.out_rate_hz.store(out_cfg.sample_rate().0, Ordering::Relaxed);

    let (mut prod, mut cons) = RingBuffer::<f32>::new(16_384);
    let err_fn = |_err| {};
    let mut rate_ratio = 1.0f32;
    let mut in_stream: Option<cpal::Stream> = None;

    match AudioDeviceManager::input_device_by_index(input_idx)
        .ok_or_else(|| "No input audio device available".to_string())
        .and_then(|dev| {
            let cfg = dev
                .default_input_config()
                .map_err(|e| format!("Input config error: {e}"))?;
            Ok((dev, cfg))
        }) {
        Ok((in_dev, in_cfg)) => {
            let in_ch = in_cfg.channels() as usize;
            let in_rate = in_cfg.sample_rate().0 as f32;
            rate_ratio = (in_rate / out_rate).max(0.1);
            eprintln!(
                "[Atom][AUDIO] loopback rates: in={}Hz/{}ch out={}Hz/{}ch (peer frames resampled 48000->{})",
                in_cfg.sample_rate().0,
                in_ch,
                out_cfg.sample_rate().0,
                out_ch,
                out_cfg.sample_rate().0
            );
            let mut denoiser = RnNoiseDenoiser::new();
            let mut vad_analyzer = RnNoiseDenoiser::new();
            let mut agc = AutomaticGainControl::new();
            let mut megaphone_tx = MegaphoneFilter::new(in_cfg.sample_rate().0);
            let mut underwater_tx = UnderwaterLowPass::new(in_cfg.sample_rate().0);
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
            agc.reset();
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

        if frame_acc.len() >= RNNOISE_FRAME_SIZE {
            let vad_prob = if rnnoise_on {
                denoiser.process_pcm16(&mut frame_acc)
            } else {
                vad_copy.clear();
                vad_copy.extend_from_slice(&frame_acc);
                vad_analyzer.process_pcm16(&mut vad_copy)
            };

            if p_in.agc_enabled.load(Ordering::Relaxed) {
                agc.process_pcm16(&mut frame_acc);
            }

            let fx = p_in.fx_flags.load(Ordering::Relaxed);
            if (fx & 1) != 0 {
                megaphone_tx.process_pcm16(&mut frame_acc);
            } else {
                megaphone_tx.reset();
            }
            if (fx & 2) != 0 {
                underwater_tx.process_pcm16(&mut frame_acc);
            } else {
                underwater_tx.reset();
            }

            if recording_active.load(Ordering::Relaxed)
                && let Some(rec) = recorder.lock().as_mut()
            {
                rec.record_local(&frame_acc);
            }

            for &s in &frame_acc {
                let f = s as f32 / 32_768.0;
                let _ = prod.push(f);
                tx_acc.push(s);
            }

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
                // Only drop dead digital silence so Java's PTT / Threshold / Auto VAD
                // is the single authoritative TX gate (never swallow NVIDIA Broadcast voices).
                if peak < 10 {
                    silent_frames = silent_frames.saturating_add(1);
                } else {
                    silent_frames = 0;
                }
                if silent_frames <= 15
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

            let built = match in_cfg.sample_format() {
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
                other => {
                    eprintln!("[Atom][AUDIO] input mic unsupported format ({other:?}), continuing in listen-only mode");
                    Err(cpal::BuildStreamError::StreamConfigNotSupported)
                }
            };
            match built {
                Ok(s) => {
                    if let Err(e) = s.play() {
                        eprintln!("[Atom][AUDIO] input mic unavailable (play error: {e}), continuing in listen-only mode");
                    } else {
                        in_stream = Some(s);
                    }
                }
                Err(e) => {
                    eprintln!("[Atom][AUDIO] input mic unavailable ({e}), continuing in listen-only mode");
                }
            }
        }
        Err(e) => {
            eprintln!("[Atom][AUDIO] input mic unavailable ({e}), continuing in listen-only mode");
        }
    }

    let p_out = params.clone();
    let out_peers = peers;
    let mut frac = 0.0f32;
    let mut last_sample = 0.0f32;
    let mut last_raw = (0.0f32, 0.0f32);
    let mut underwater_rx_l = UnderwaterLowPass::new(out_rate as u32);
    let mut underwater_rx_r = UnderwaterLowPass::new(out_rate as u32);
    let mut squelch = RadioSquelchSynth::new(out_rate as u32);
    // Adaptive jitter prebuffer bounds (20 ms .. 80 ms at device output rate).
    let min_prebuffer = (out_rate * 0.02).max(1.0) as usize;
    let max_prebuffer = (out_rate * 0.08).max(min_prebuffer as f32) as usize;
    let step_up = min_prebuffer;
    let step_down = (out_rate * 0.01).max(1.0) as usize;
    let clean_threshold = (out_rate * 5.0).max(1.0) as u32; // ~5 s clean audio
    let silence_bypass_samples = (out_rate * 0.1).max(1.0) as u32; // 100 ms reverb tail cleared
    let starve_limit = (out_rate / 10.0).max(1.0) as u32;
    let mut pull_stereo = move |map_opt: &mut Option<parking_lot::MutexGuard<'_, FxHashMap<u16, PeerPlayback>>>| -> (f32, f32) {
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
        if let Some(map) = map_opt.as_deref_mut() {
            for peer in map.values_mut() {
                if !peer.started {
                    if peer.samples.len() >= peer.target_prebuffer_samples.clamp(min_prebuffer, max_prebuffer) {
                        peer.started = true;
                        peer.starve_frames = 0;
                    } else {
                        continue;
                    }
                }
                if let Some(ps) = peer.samples.pop_front() {
                    peer.starve_frames = 0;
                    peer.clean_frames = peer.clean_frames.saturating_add(1);
                    if peer.clean_frames >= clean_threshold {
                        peer.clean_frames = 0;
                        peer.target_prebuffer_samples = peer
                            .target_prebuffer_samples
                            .saturating_sub(step_down)
                            .max(min_prebuffer);
                    }
                    // DTX / silence fast-path: skip HRTF & reverb once tail decays.
                    if ps.abs() < 1e-4 {
                        peer.silence_samples = peer.silence_samples.saturating_add(1);
                        if peer.silence_samples > silence_bypass_samples {
                            peer.last_out_l *= 0.9;
                            peer.last_out_r *= 0.9;
                            continue;
                        }
                    } else {
                        peer.silence_samples = 0;
                    }
                    peer.smoothed_vol += (peer.spatial.volume - peer.smoothed_vol) * 0.004;
                    peer.smoothed_pan += (peer.spatial.pan - peer.smoothed_pan) * 0.004;
                    peer.smoothed_front += (peer.spatial.front_dot - peer.smoothed_front) * 0.004;
                    let v = peer.smoothed_vol;
                    let pan = peer.smoothed_pan.clamp(-1.0, 1.0);
                    let front = peer.smoothed_front.clamp(-1.0, 1.0);
                    let elev = peer.spatial.elev_dot.clamp(-1.0, 1.0);
                    // Distance air absorption: gentle high-frequency rolloff for far speakers
                    let air_amt = (1.0 - v.clamp(0.0, 1.0)) * 0.45;
                    peer.air_lp += (1.0 - air_amt) * (ps - peer.air_lp);
                    let shaped = peer.air_lp;
                    let (hl, hr) = peer.hrtf.process_sample_3d(shaped, pan, front, elev);
                    let (rl, rr) = peer
                        .stereo_reverb
                        .process_stereo(shaped * (v.min(1.0) * 0.90 + 0.10 * peer.spatial.room_size), peer.spatial.room_size);
                    let pl = hl * v;
                    let pr = hr * v;
                    peer.last_out_l = pl;
                    peer.last_out_r = pr;
                    left += pl + rl;
                    right += pr + rr;
                } else {
                    // Brief underrun: decay last output smoothly to zero (no click)
                    // and keep reverb tail ringing naturally.
                    peer.last_out_l *= 0.94;
                    peer.last_out_r *= 0.94;
                    let (rl, rr) = peer
                        .stereo_reverb
                        .process_stereo(0.0, peer.spatial.room_size);
                    left += peer.last_out_l + rl;
                    right += peer.last_out_r + rr;
                    peer.starve_frames = peer.starve_frames.saturating_add(1);
                    peer.clean_frames = 0;
                    if peer.starve_frames > starve_limit {
                        peer.target_prebuffer_samples = peer
                            .target_prebuffer_samples
                            .saturating_add(step_up)
                            .min(max_prebuffer);
                        peer.started = false;
                        peer.starve_frames = 0;
                        peer.last_out_l = 0.0;
                        peer.last_out_r = 0.0;
                    }
                }
            }
            last_raw = (left, right);
        } else {
            // Rare lock miss: smoothly decay instead of holding constant DC.
            last_raw.0 *= 0.97;
            last_raw.1 *= 0.97;
            left = last_raw.0 + mon;
            right = last_raw.1 + mon;
        }
        let trig = p_out.squelch_trigger.swap(0, Ordering::Relaxed);
        if trig != 0 {
            squelch.trigger(trig == 2);
        }
        let sq = squelch.next_sample();
        if (p_out.fx_flags.load(Ordering::Relaxed) & 4) != 0 {
            left = underwater_rx_l.process_sample(left);
            right = underwater_rx_r.process_sample(right);
        } else {
            underwater_rx_l.reset();
            underwater_rx_r.reset();
        }
        left += sq;
        right += sq;
        (
            crate::dsp::soft_limit_sample(left * vol),
            crate::dsp::soft_limit_sample(right * vol),
        )
    };

    let out_stream = match out_cfg.sample_format() {
        SampleFormat::F32 => out_dev.build_output_stream(
            &out_cfg.into(),
            move |data: &mut [f32], _| {
                let mut map_opt = out_peers.try_lock();
                for frame in data.chunks_mut(out_ch.max(1)) {
                    let (l, r) = pull_stereo(&mut map_opt);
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
                let mut map_opt = out_peers.try_lock();
                for frame in data.chunks_mut(out_ch.max(1)) {
                    let (l, r) = pull_stereo(&mut map_opt);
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
                let mut map_opt = out_peers.try_lock();
                for frame in data.chunks_mut(out_ch.max(1)) {
                    let (l, r) = pull_stereo(&mut map_opt);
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
    use super::*;

    #[test]
    fn push_rx_audio_queues_frame_even_at_zero_spatial_volume() {
        // Regression: frames were silently dropped while spatial volume was 0
        // (peer outside the Java attenuation radius), so SVC/Plasmo peers
        // beyond that radius were never heard even when the server sent them.
        let params = Arc::new(SharedParams::new());
        let peers = Arc::new(Mutex::new(FxHashMap::default()));
        let (_prod, tx_consumer) = RingBuffer::<Vec<u8>>::new(4);
        let lb = AudioLoopback {
            params,
            decoders: Arc::new(Mutex::new(FxHashMap::default())),
            peers: peers.clone(),
            recorder: Arc::new(Mutex::new(None)),
            recording_active: Arc::new(AtomicBool::new(false)),
            tx_consumer,
            worker: None,
        };
        lb.set_peer_spatial(7, 0.0, 0.0, 0.0, 0.0);

        let mut enc = OpusVoiceCodec::new();
        let pcm: Vec<i16> = (0..960)
            .map(|i| (f32::sin(2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0) * 10_000.0) as i16)
            .collect();
        let mut opus = Vec::new();
        enc.encode(&pcm, &mut opus).unwrap();

        lb.push_rx_audio(7, &opus);
        let map = peers.lock();
        let entry = map.get(&7).expect("peer entry");
        assert_eq!(entry.samples.len(), 960, "decoded frame must be queued");
    }

    #[test]
    fn sequenced_push_conceals_gaps_and_drops_duplicates() {
        let params = Arc::new(SharedParams::new());
        let peers = Arc::new(Mutex::new(FxHashMap::default()));
        let (_prod, tx_consumer) = RingBuffer::<Vec<u8>>::new(4);
        let lb = AudioLoopback {
            params,
            decoders: Arc::new(Mutex::new(FxHashMap::default())),
            peers: peers.clone(),
            recorder: Arc::new(Mutex::new(None)),
            recording_active: Arc::new(AtomicBool::new(false)),
            tx_consumer,
            worker: None,
        };
        let mut enc = OpusVoiceCodec::new();
        let pcm: Vec<i16> = (0..960)
            .map(|i| (f32::sin(2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0) * 10_000.0) as i16)
            .collect();
        let mut opus = Vec::new();
        enc.encode(&pcm, &mut opus).unwrap();

        lb.push_rx_audio_sequenced(9, 10, &opus); // first packet: flushes immediately
        lb.push_rx_audio_sequenced(9, 10, &opus); // duplicate: dropped
        lb.push_rx_audio_sequenced(9, 9, &opus); // late: dropped
        lb.push_rx_audio_sequenced(9, 13, &opus); // out of order: held in reorder buffer
        {
            let map = peers.lock();
            assert_eq!(map.get(&9).unwrap().samples.len(), 960, "seq 13 must be held, not played");
        }
        lb.push_rx_audio_sequenced(9, 11, &opus); // releases 11 only
        lb.push_rx_audio_sequenced(9, 12, &opus); // releases 12, then buffered 13
        {
            let map = peers.lock();
            assert_eq!(map.get(&9).unwrap().samples.len(), 4 * 960, "10..13 in order, no conceal");
        }
        // Long gap (>5 frames): treated as a new talkspurt — resets cleanly without fake PLC.
        for seq in [20, 21, 22, 23, 24] {
            lb.push_rx_audio_sequenced(9, seq, &opus);
        }
        let map = peers.lock();
        let entry = map.get(&9).expect("peer entry");
        assert_eq!(
            entry.samples.len(),
            4 * 960 + 5 * 960,
            "long gap must reset cleanly without inserting fake PLC frames"
        );
    }

    #[test]
    fn speech_gate_rejects_short_impulses_and_accepts_sustained_speech() {
        let mut gate = SpeechGate::default();
        // 1-frame impulse (10 ms click/tap) must stay rejected at 0.0
        assert_eq!(gate.update(0.95), 0.0);
        // Drop resets the streak
        assert_eq!(gate.update(0.10), 0.0);
        assert_eq!(gate.update(0.90), 0.0);
        // 2nd consecutive frame (20 ms sustained speech) begins ramping up
        let p2 = gate.update(0.95);
        assert!(p2 > 0.45, "expected p2 > 0.45, got {p2}");
        let p3 = gate.update(0.95);
        assert!(p3 > p2, "expected monotonic ramp: {p3} > {p2}");
    }
}
