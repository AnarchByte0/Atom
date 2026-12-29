use atom_protocol::{
    AudioMeta, AudioMode, CoalescedBatch, Direction, MAX_UDP_PAYLOAD, MediaCipher, MediaMeta,
    PROTOCOL_VERSION, PacketEnvelope, PacketHeader, PacketType, ReplayWindow, SpatialLayer,
    StreamControl, StreamControlOpcode, StreamType, TemporalLayer, VideoCodecId, VideoMeta,
    VisibilityEntry, VisibilityUpdate,
};
use atom_video::VideoReassembler;
use atom_video::fragment::{MAX_FRAGS_PER_FRAME, MAX_VIDEO_FRAG_PAYLOAD};
use parking_lot::Mutex;
use rtrb::{Consumer, Producer, RingBuffer};
use rustc_hash::FxHashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("network I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid argument: {0}")]
    InvalidArg(&'static str),
    #[error("protocol error: {0}")]
    Protocol(#[from] atom_protocol::ProtocolError),
    #[error("video error: {0}")]
    Video(#[from] atom_video::VideoError),
}

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub server_addr: SocketAddr,
    pub sender_id: u16,
    pub media_key: [u8; 32],
    pub control_key: [u8; 32],
    pub key_epoch: u8,
    pub audio_ring_capacity: usize,
    pub video_ring_capacity: usize,
}

#[derive(Debug, Clone)]
pub struct ReceivedAudio {
    pub sender_id: u16,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ReceivedVideo {
    pub sender_id: u16,
    pub codec: u8,
    pub timestamp_us: u32,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ClientStats {
    pub udp_ping_ms: u32,
    pub packet_loss_pct: f32,
    pub rx_kbps: u32,
    pub tx_kbps: u32,
    pub active_video_codec: u8,
}

#[derive(Default)]
struct TelemetryCounters {
    tx_bytes_window: AtomicU64,
    rx_bytes_window: AtomicU64,
    tx_kbps: AtomicU32,
    rx_kbps: AtomicU32,
    ping_ms: AtomicU32,
    loss_pct_bits: AtomicU32,
    active_video_codec: AtomicU8,
    rx_packets_window: AtomicU64,
    lost_packets_window: AtomicU64,
    last_keepalive_sent_ms: AtomicU64,
    video_paused: AtomicBool,
    keyframe_requested: AtomicBool,
    target_video_mode: AtomicU8,
    /// Pending PLI target (peer_id + 1; 0 = none), set by the RX thread when the
    /// video reassembler evicts an incomplete frame.
    pli_target: AtomicU32,
    /// Elapsed ms (client start base) of the last PLI sent by the RX thread.
    pli_last_ms: AtomicU64,
    /// Elapsed ms when PauseVideo was last received (0 = not paused). Refreshed by
    /// every PauseVideo (the SFU re-confirms state every ~2 s) so the watchdog in
    /// is_video_paused can tell a lost Resume from a legitimate pause.
    video_paused_since_ms: AtomicU64,
    /// Elapsed ms of the last pause-transition log line (5 s rate limit).
    pause_log_ms: AtomicU64,
}

struct PeerCrypto {
    cipher: MediaCipher,
    audio_replay: ReplayWindow,
    video_replay: ReplayWindow,
    video_reasm: VideoReassembler,
    last_audio_seq: Option<u32>,
}

/// Pure-Rust Atom UDP client engine (zero `unsafe`, lock-free `rtrb` RX queues).
pub struct AtomClient {
    socket: UdpSocket,
    server_addr: SocketAddr,
    sender_id: u16,
    media_cipher: MediaCipher,
    control_cipher: MediaCipher,
    /// Per-stream sequence counters: audio, video and control are independent so
    /// interleaved streams no longer look like packet loss to the audio tracker.
    audio_seq: u32,
    video_seq: u32,
    /// Control sequence and the AEAD nonce are shared with the RX thread (PLI sends).
    control_seq: Arc<AtomicU32>,
    nonce: Arc<AtomicU64>,
    video_frame_id: u8,
    peer_keys: Arc<Mutex<FxHashMap<u16, PeerCrypto>>>,
    rx_audio_consumer: Consumer<ReceivedAudio>,
    rx_video_consumer: Consumer<ReceivedVideo>,
    running: Arc<AtomicBool>,
    rx_thread: Option<thread::JoinHandle<()>>,
    stats: Arc<TelemetryCounters>,
    start_instant: Instant,
    last_window_ms: u64,
}

impl AtomClient {
    pub fn connect(config: ClientConfig) -> Result<Self, ClientError> {
        let bind_addr: std::net::SocketAddr = if config.server_addr.is_ipv6() {
            "[::]:0".parse().unwrap()
        } else {
            "0.0.0.0:0".parse().unwrap()
        };
        // Large kernel buffers: video keyframes + coalesced audio arrive in bursts.
        let socket = atom_protocol::bind_udp(
            bind_addr,
            atom_protocol::DEFAULT_RECV_BUF,
            atom_protocol::DEFAULT_SEND_BUF,
        )?;
        socket.connect(config.server_addr)?;
        let rx_sock = socket.try_clone()?;
        let _ = rx_sock.set_read_timeout(Some(Duration::from_millis(50)));

        let (audio_prod, rx_audio_consumer) = RingBuffer::new(config.audio_ring_capacity.max(16));
        let (video_prod, rx_video_consumer) = RingBuffer::new(config.video_ring_capacity.max(8));
        let peer_keys = Arc::new(Mutex::new(FxHashMap::default()));
        let running = Arc::new(AtomicBool::new(true));
        let stats = Arc::new(TelemetryCounters::default());
        let start_instant = Instant::now();

        let rx_keys = peer_keys.clone();
        let rx_running = running.clone();
        let rx_stats = stats.clone();
        let rx_start = start_instant;
        let rx_ctrl_cipher = MediaCipher::new(&config.control_key, config.key_epoch);
        let rx_tx_ctrl_cipher = rx_ctrl_cipher.clone();
        let control_seq = Arc::new(AtomicU32::new(1));
        let nonce = Arc::new(AtomicU64::new(1));
        let rx_control_seq = Arc::clone(&control_seq);
        let rx_nonce = Arc::clone(&nonce);
        let rx_sender_id = config.sender_id;
        let rx_thread = thread::spawn(move || {
            rx_loop(
                rx_sock,
                rx_ctrl_cipher,
                rx_tx_ctrl_cipher,
                rx_keys,
                audio_prod,
                video_prod,
                rx_running,
                rx_stats,
                rx_start,
                rx_sender_id,
                rx_control_seq,
                rx_nonce,
            );
        });

        Ok(Self {
            socket,
            server_addr: config.server_addr,
            sender_id: config.sender_id,
            media_cipher: MediaCipher::new(&config.media_key, config.key_epoch),
            control_cipher: MediaCipher::new(&config.control_key, config.key_epoch),
            audio_seq: 1,
            video_seq: 1,
            control_seq,
            nonce,
            video_frame_id: 0,
            peer_keys,
            rx_audio_consumer,
            rx_video_consumer,
            running,
            rx_thread: Some(rx_thread),
            stats,
            start_instant,
            last_window_ms: 0,
        })
    }

    pub fn add_peer_key(&self, peer_id: u16, media_key: [u8; 32], key_epoch: u8) {
        self.peer_keys.lock().insert(
            peer_id,
            PeerCrypto {
                cipher: MediaCipher::new(&media_key, key_epoch),
                audio_replay: ReplayWindow::new(),
                video_replay: ReplayWindow::new(),
                video_reasm: VideoReassembler::new(),
                last_audio_seq: None,
            },
        );
    }

    pub fn remove_peer_key(&self, peer_id: u16) {
        self.peer_keys.lock().remove(&peer_id);
    }

    pub fn stats(&mut self) -> ClientStats {
        let now_ms = self.start_instant.elapsed().as_millis() as u64;
        let elapsed_ms = now_ms.saturating_sub(self.last_window_ms);
        if elapsed_ms >= 1000 {
            let tx = self.stats.tx_bytes_window.swap(0, Ordering::Relaxed);
            let rx = self.stats.rx_bytes_window.swap(0, Ordering::Relaxed);
            let tx_kbps = ((tx * 8) / elapsed_ms.max(1)) as u32;
            let rx_kbps = ((rx * 8) / elapsed_ms.max(1)) as u32;
            self.stats.tx_kbps.store(tx_kbps, Ordering::Relaxed);
            self.stats.rx_kbps.store(rx_kbps, Ordering::Relaxed);

            let rx_pkts = self.stats.rx_packets_window.swap(0, Ordering::Relaxed);
            let lost = self.stats.lost_packets_window.swap(0, Ordering::Relaxed);
            let total = rx_pkts + lost;
            let loss_pct = if total > 0 {
                (lost as f32 * 100.0) / total as f32
            } else {
                0.0
            };
            self.stats
                .loss_pct_bits
                .store(loss_pct.to_bits(), Ordering::Relaxed);
            self.last_window_ms = now_ms;
        }
        ClientStats {
            udp_ping_ms: self.stats.ping_ms.load(Ordering::Relaxed),
            packet_loss_pct: f32::from_bits(self.stats.loss_pct_bits.load(Ordering::Relaxed)),
            rx_kbps: self.stats.rx_kbps.load(Ordering::Relaxed),
            tx_kbps: self.stats.tx_kbps.load(Ordering::Relaxed),
            active_video_codec: self.stats.active_video_codec.load(Ordering::Relaxed),
        }
    }

    fn next_nonce(&self) -> u64 {
        // Nonce is transmitted explicitly in every packet and must never repeat for
        // a given key/direction/sender, so it comes from one shared atomic counter
        // (also used by the RX thread for PLI sends).
        self.nonce.fetch_add(1, Ordering::Relaxed)
    }

    fn next_control_seq(&self) -> u32 {
        self.control_seq.fetch_add(1, Ordering::Relaxed)
    }

    fn next_audio_seq(&mut self) -> u32 {
        let seq = self.audio_seq;
        self.audio_seq = self.audio_seq.wrapping_add(1);
        seq
    }

    fn next_video_seq(&mut self) -> u32 {
        let seq = self.video_seq;
        self.video_seq = self.video_seq.wrapping_add(1);
        seq
    }

    pub fn send_keepalive(&mut self) -> Result<(), ClientError> {
        let seq = self.next_control_seq();
        let nonce = self.next_nonce();
        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::KeepAlive,
            flags: 0,
            sender_id: self.sender_id,
            seq,
            media_meta: MediaMeta::Raw(0),
        };
        let pkt = PacketEnvelope::seal(
            &self.control_cipher,
            Direction::ClientToServer,
            &hdr,
            nonce,
            b"",
        )?;
        let sent_ms = self.start_instant.elapsed().as_millis() as u64;
        self.stats
            .last_keepalive_sent_ms
            .store(sent_ms, Ordering::Relaxed);
        self.stats
            .tx_bytes_window
            .fetch_add(pkt.len() as u64, Ordering::Relaxed);
        self.socket.send_to(&pkt, self.server_addr)?;
        Ok(())
    }

    pub fn send_visibility(
        &mut self,
        player_id: u16,
        screen_px: u16,
        occlusion: u8,
        flags: u8,
        distance_mm: u32,
        max_audio_dist_mm: u32,
    ) -> Result<(), ClientError> {
        let seq = self.next_control_seq();
        let nonce = self.next_nonce();
        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::VisibilityUpdate,
            flags: 0,
            sender_id: self.sender_id,
            seq,
            media_meta: MediaMeta::Raw(0),
        };
        let update = VisibilityUpdate {
            entries: vec![VisibilityEntry {
                player_id,
                screen_px,
                occlusion,
                flags,
                distance_mm,
                max_audio_dist_mm,
            }],
        };
        let pkt = PacketEnvelope::seal(
            &self.control_cipher,
            Direction::ClientToServer,
            &hdr,
            nonce,
            &update.encode(),
        )?;
        self.stats
            .tx_bytes_window
            .fetch_add(pkt.len() as u64, Ordering::Relaxed);
        self.socket.send_to(&pkt, self.server_addr)?;
        Ok(())
    }

    /// Asks the SFU to relay a RequestKeyframe (PLI) to the target peer.
    pub fn request_keyframe_from(&mut self, target_id: u16) -> Result<(), ClientError> {
        let seq = self.next_control_seq();
        let nonce = self.next_nonce();
        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::StreamControl,
            flags: 0,
            sender_id: self.sender_id,
            seq,
            media_meta: MediaMeta::Raw(0),
        };
        let payload = StreamControl {
            opcode: StreamControlOpcode::RequestKeyframe,
            target_player_id: target_id,
            param: 0,
        }
        .encode();
        let pkt = PacketEnvelope::seal(
            &self.control_cipher,
            Direction::ClientToServer,
            &hdr,
            nonce,
            &payload,
        )?;
        self.stats
            .tx_bytes_window
            .fetch_add(pkt.len() as u64, Ordering::Relaxed);
        self.socket.send_to(&pkt, self.server_addr)?;
        Ok(())
    }

    pub fn send_audio(&mut self, mode: AudioMode, payload: &[u8]) -> Result<(), ClientError> {
        let seq = self.next_audio_seq();
        let nonce = self.next_nonce();
        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::Audio,
            flags: 0,
            sender_id: self.sender_id,
            seq,
            media_meta: MediaMeta::Audio(AudioMeta {
                codec: 0, // Opus (RFC 6716)
                mode,
                vad_active: true,
                timestamp_delta: 20,
            }),
        };
        let pkt =
            PacketEnvelope::seal(&self.media_cipher, Direction::Media, &hdr, nonce, payload)?;
        self.stats
            .tx_bytes_window
            .fetch_add(pkt.len() as u64, Ordering::Relaxed);
        self.socket.send(&pkt)?;
        Ok(())
    }

    pub fn send_video_frame(
        &mut self,
        codec: VideoCodecId,
        spatial_layer: SpatialLayer,
        temporal_layer: TemporalLayer,
        is_keyframe: bool,
        timestamp_us: u32,
        data: Vec<u8>,
    ) -> Result<(), ClientError> {
        let total_len = 4usize.saturating_add(data.len());
        let max_frame_bytes = MAX_FRAGS_PER_FRAME * MAX_VIDEO_FRAG_PAYLOAD;
        if total_len > max_frame_bytes {
            return Err(ClientError::Video(atom_video::VideoError::FrameTooLarge {
                got: total_len,
                max: max_frame_bytes,
            }));
        }
        self.stats
            .active_video_codec
            .store(codec as u8, Ordering::Relaxed);

        let frag_cnt = total_len.div_ceil(MAX_VIDEO_FRAG_PAYLOAD).max(1) as u8;
        let frame_id = self.video_frame_id;
        self.video_frame_id = self.video_frame_id.wrapping_add(1);
        let ts_bytes = timestamp_us.to_be_bytes();
        let mut frag_buf = [0u8; MAX_VIDEO_FRAG_PAYLOAD];

        for idx in 0..frag_cnt {
            let chunk_start = idx as usize * MAX_VIDEO_FRAG_PAYLOAD;
            let chunk_end = (chunk_start + MAX_VIDEO_FRAG_PAYLOAD).min(total_len);
            let frag_len = chunk_end - chunk_start;
            let frag_slice = if idx == 0 {
                frag_buf[..4].copy_from_slice(&ts_bytes);
                let data_take = frag_len - 4;
                frag_buf[4..4 + data_take].copy_from_slice(&data[..data_take]);
                &frag_buf[..frag_len]
            } else {
                let d_start = chunk_start - 4;
                let d_end = chunk_end - 4;
                &data[d_start..d_end]
            };

            let seq = self.next_video_seq();
            let nonce = self.next_nonce();
            let hdr = PacketHeader {
                version: PROTOCOL_VERSION,
                packet_type: PacketType::Video,
                flags: 0,
                sender_id: self.sender_id,
                seq,
                media_meta: MediaMeta::Video(VideoMeta {
                    stream_type: StreamType::VideoHead,
                    codec,
                    spatial_layer,
                    temporal_layer,
                    is_keyframe,
                    frame_id,
                    frag_idx: idx,
                    frag_cnt,
                }),
            };
            let pkt = PacketEnvelope::seal(
                &self.media_cipher,
                Direction::Media,
                &hdr,
                nonce,
                frag_slice,
            )?;
            self.stats
                .tx_bytes_window
                .fetch_add(pkt.len() as u64, Ordering::Relaxed);
            self.socket.send(&pkt)?;
        }
        Ok(())
    }

    pub fn poll_audio(&mut self) -> Option<ReceivedAudio> {
        self.rx_audio_consumer.pop().ok()
    }

    pub fn poll_video_frame(&mut self) -> Option<ReceivedVideo> {
        self.rx_video_consumer.pop().ok()
    }

    pub fn is_video_paused(&self) -> bool {
        if !self.stats.video_paused.load(Ordering::Relaxed) {
            return false;
        }
        let since_ms = self.stats.video_paused_since_ms.load(Ordering::Relaxed);
        let now_ms = self.start_instant.elapsed().as_millis() as u64;
        // Watchdog: PauseVideo has not been refreshed for >5 s although the SFU
        // re-confirms state every ~2 s, so a ResumeVideo packet was almost
        // certainly lost. Never block the webcam forever on one lost packet.
        if since_ms > 0
            && now_ms.saturating_sub(since_ms) > 5000
            && self
                .stats
                .video_paused
                .compare_exchange(true, false, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            self.stats.video_paused_since_ms.store(0, Ordering::Relaxed);
            self.stats.keyframe_requested.store(true, Ordering::Relaxed);
            let last_log = self.stats.pause_log_ms.load(Ordering::Relaxed);
            if now_ms.saturating_sub(last_log) >= 5000 {
                self.stats.pause_log_ms.store(now_ms, Ordering::Relaxed);
                eprintln!("[AtomClient] video_paused watchdog: auto-resumed after >5s without PauseVideo refresh");
            }
            return false;
        }
        true
    }

    pub fn take_keyframe_request(&self) -> bool {
        self.stats.keyframe_requested.swap(false, Ordering::Relaxed)
    }

    /// Returns SFU-selected stream mode: `1` = single LOW (128x96), `2` = single MID (192x144),
    /// `3` = dual LOW+MID simulcast (only when >= 3 far viewers exist).
    pub fn target_video_mode(&self) -> u8 {
        match self.stats.target_video_mode.load(Ordering::Relaxed) {
            1 => 1,
            3 => 3,
            _ => 2,
        }
    }
}

impl Drop for AtomClient {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.rx_thread.take() {
            let _ = t.join();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rx_loop(
    sock: UdpSocket,
    control_cipher: MediaCipher,
    tx_ctrl_cipher: MediaCipher,
    peer_keys: Arc<Mutex<FxHashMap<u16, PeerCrypto>>>,
    mut audio_prod: Producer<ReceivedAudio>,
    mut video_prod: Producer<ReceivedVideo>,
    running: Arc<AtomicBool>,
    stats: Arc<TelemetryCounters>,
    start_instant: Instant,
    sender_id: u16,
    control_seq: Arc<AtomicU32>,
    nonce: Arc<AtomicU64>,
) {
    let mut buf = [0u8; MAX_UDP_PAYLOAD + 64];
    let mut control_replay = ReplayWindow::new();
    while running.load(Ordering::Relaxed) {
        let Ok(n) = sock.recv(&mut buf) else {
            continue;
        };
        stats.rx_bytes_window.fetch_add(n as u64, Ordering::Relaxed);
        let datagram = &buf[..n];
        let Ok((_, pkt_type)) = PacketHeader::peek_packet_type(datagram) else {
            continue;
        };

        match pkt_type {
            PacketType::Coalesced => {
                if let Ok(entries) = CoalescedBatch::unpack(datagram) {
                    for entry in entries {
                        try_accept_audio(entry, &peer_keys, &mut audio_prod, &stats);
                    }
                }
            }
            PacketType::Audio => try_accept_audio(datagram, &peer_keys, &mut audio_prod, &stats),
            PacketType::Video => {
                try_accept_video(datagram, &peer_keys, &mut video_prod, &stats);
                // Receiver-side PLI: the reassembler evicted an incomplete frame, so
                // ask the sender for a fresh keyframe (cooldown 1500 ms) instead of
                // freezing or causing a PLI/IDR storm.
                let pli = stats.pli_target.swap(0, Ordering::Relaxed);
                if pli > 0 {
                    let now_ms = start_instant.elapsed().as_millis() as u64;
                    if now_ms.saturating_sub(stats.pli_last_ms.load(Ordering::Relaxed)) >= 1500 {
                        stats.pli_last_ms.store(now_ms, Ordering::Relaxed);
                        let hdr = PacketHeader {
                            version: PROTOCOL_VERSION,
                            packet_type: PacketType::StreamControl,
                            flags: 0,
                            sender_id,
                            seq: control_seq.fetch_add(1, Ordering::Relaxed),
                            media_meta: MediaMeta::Raw(0),
                        };
                        let payload = StreamControl {
                            opcode: StreamControlOpcode::RequestKeyframe,
                            target_player_id: (pli - 1) as u16,
                            param: 0,
                        }
                        .encode();
                        if let Ok(pkt) = PacketEnvelope::seal(
                            &tx_ctrl_cipher,
                            Direction::ClientToServer,
                            &hdr,
                            nonce.fetch_add(1, Ordering::Relaxed),
                            &payload,
                        ) {
                            let _ = sock.send(&pkt);
                        }
                    }
                }
            }
            PacketType::StreamControl => {
                let sent_ms = stats.last_keepalive_sent_ms.load(Ordering::Relaxed);
                if sent_ms > 0 {
                    let now_ms = start_instant.elapsed().as_millis() as u64;
                    let rtt = now_ms.saturating_sub(sent_ms).min(9999) as u32;
                    stats.ping_ms.store(rtt, Ordering::Relaxed);
                }
                if let Ok((hdr, _, payload)) =
                    PacketEnvelope::open(&control_cipher, Direction::ServerToClient, datagram)
                    && control_replay.check_and_update(hdr.seq).is_ok()
                    && let Ok(ctrl) = StreamControl::decode(&payload)
                {
                    match ctrl.opcode {
                        StreamControlOpcode::PauseVideo => {
                            let was_paused = stats.video_paused.swap(true, Ordering::Relaxed);
                            let now_ms = start_instant.elapsed().as_millis() as u64;
                            stats.video_paused_since_ms.store(now_ms, Ordering::Relaxed);
                            if !was_paused {
                                let last_log = stats.pause_log_ms.load(Ordering::Relaxed);
                                if now_ms.saturating_sub(last_log) >= 5000 {
                                    stats.pause_log_ms.store(now_ms, Ordering::Relaxed);
                                    eprintln!("[AtomClient] video_paused false->true (PauseVideo from SFU)");
                                }
                            }
                        }
                        StreamControlOpcode::ResumeVideo => {
                            let was_paused = stats.video_paused.swap(false, Ordering::Relaxed);
                            stats.video_paused_since_ms.store(0, Ordering::Relaxed);
                            stats.keyframe_requested.store(true, Ordering::Relaxed);
                            if was_paused {
                                let now_ms = start_instant.elapsed().as_millis() as u64;
                                let last_log = stats.pause_log_ms.load(Ordering::Relaxed);
                                if now_ms.saturating_sub(last_log) >= 5000 {
                                    stats.pause_log_ms.store(now_ms, Ordering::Relaxed);
                                    eprintln!("[AtomClient] video_paused true->false (ResumeVideo from SFU)");
                                }
                            }
                        }
                        StreamControlOpcode::RequestKeyframe => {
                            stats.keyframe_requested.store(true, Ordering::Relaxed);
                        }
                        StreamControlOpcode::SetCodec => {
                            stats
                                .active_video_codec
                                .store(ctrl.param as u8, Ordering::Relaxed);
                        }
                        StreamControlOpcode::SetTargetBitrate => {
                            let mode = match ctrl.param {
                                1 => 1u8,
                                3 => 3u8,
                                _ => 2u8,
                            };
                            stats.target_video_mode.store(mode, Ordering::Relaxed);
                        }
                    }
                }
            }
            PacketType::KeepAlive => {
                let sent_ms = stats.last_keepalive_sent_ms.load(Ordering::Relaxed);
                if sent_ms > 0 {
                    let now_ms = start_instant.elapsed().as_millis() as u64;
                    let rtt = now_ms.saturating_sub(sent_ms).min(9999) as u32;
                    stats.ping_ms.store(rtt, Ordering::Relaxed);
                }
            }
            _ => {}
        }
    }
}

fn try_accept_audio(
    raw: &[u8],
    peer_keys: &Arc<Mutex<FxHashMap<u16, PeerCrypto>>>,
    prod: &mut Producer<ReceivedAudio>,
    stats: &TelemetryCounters,
) {
    let Ok(hdr) = PacketHeader::decode(raw) else {
        return;
    };
    let mut keys = peer_keys.lock();
    let Some(entry) = keys.get_mut(&hdr.sender_id) else {
        return;
    };
    let Ok((opened_hdr, _, payload)) =
        PacketEnvelope::open(&entry.cipher, Direction::Media, raw)
    else {
        return;
    };
    if entry.audio_replay.check_and_update(opened_hdr.seq).is_err() {
        return;
    }
    stats.rx_packets_window.fetch_add(1, Ordering::Relaxed);
    if let Some(prev) = entry.last_audio_seq {
        let diff = opened_hdr.seq.wrapping_sub(prev);
        if diff > 1 && diff < 128 {
            stats
                .lost_packets_window
                .fetch_add((diff - 1) as u64, Ordering::Relaxed);
        }
    }
    entry.last_audio_seq = Some(opened_hdr.seq);
    let _ = prod.push(ReceivedAudio {
        sender_id: opened_hdr.sender_id,
        payload,
    });
}

fn try_accept_video(
    raw: &[u8],
    peer_keys: &Arc<Mutex<FxHashMap<u16, PeerCrypto>>>,
    prod: &mut Producer<ReceivedVideo>,
    stats: &TelemetryCounters,
) {
    let Ok(hdr) = PacketHeader::decode(raw) else {
        return;
    };
    let mut keys = peer_keys.lock();
    let Some(entry) = keys.get_mut(&hdr.sender_id) else {
        return;
    };
    let Ok((opened_hdr, _, payload)) =
        PacketEnvelope::open(&entry.cipher, Direction::Media, raw)
    else {
        return;
    };
    if entry.video_replay.check_and_update(opened_hdr.seq).is_err() {
        return;
    }
    let MediaMeta::Video(vmeta) = opened_hdr.media_meta else {
        return;
    };
    let reassembled = entry.video_reasm.push(vmeta, payload);
    if entry.video_reasm.take_dropped() > 0 {
        stats
            .pli_target
            .store(opened_hdr.sender_id as u32 + 1, Ordering::Relaxed);
    }
    if let Ok(Some(frame)) = reassembled {
        stats
            .active_video_codec
            .store(frame.codec as u8, Ordering::Relaxed);
        let _ = prod.push(ReceivedVideo {
            sender_id: opened_hdr.sender_id,
            codec: frame.codec as u8,
            timestamp_us: frame.timestamp_us,
            payload: frame.data,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_control_pause_and_resume_video() {
        let server_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        server_sock
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let server_addr = server_sock.local_addr().unwrap();

        let control_key = [0x42u8; 32];
        let media_key = [0x24u8; 32];
        let mut client = AtomClient::connect(ClientConfig {
            server_addr,
            sender_id: 7,
            media_key,
            control_key,
            key_epoch: 0,
            audio_ring_capacity: 16,
            video_ring_capacity: 8,
        })
        .unwrap();

        client.send_keepalive().unwrap();
        let mut buf = [0u8; 256];
        let (_, client_addr) = server_sock.recv_from(&mut buf).unwrap();

        let cipher = MediaCipher::new(&control_key, 0);
        let send_ctrl = |seq: u32, opcode: StreamControlOpcode| {
            let hdr = PacketHeader {
                version: PROTOCOL_VERSION,
                packet_type: PacketType::StreamControl,
                flags: 0,
                sender_id: 7,
                seq,
                media_meta: MediaMeta::Raw(0),
            };
            let payload = StreamControl {
                opcode,
                target_player_id: 7,
                param: 0,
            }
            .encode();
            let pkt = PacketEnvelope::seal(
                &cipher,
                Direction::ServerToClient,
                &hdr,
                seq as u64,
                &payload,
            )
            .unwrap();
            server_sock.send_to(&pkt, client_addr).unwrap();
        };

        assert!(!client.is_video_paused());
        assert!(!client.take_keyframe_request());

        send_ctrl(1, StreamControlOpcode::PauseVideo);
        for _ in 0..40 {
            if client.is_video_paused() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(client.is_video_paused());

        send_ctrl(2, StreamControlOpcode::ResumeVideo);
        for _ in 0..40 {
            if !client.is_video_paused() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!client.is_video_paused());
        assert!(client.take_keyframe_request());
        assert!(!client.take_keyframe_request());
    }
}
