use crate::rate_limit::{PeerRateLimiter, TokenBucket};
use atom_protocol::{
    AudioMeta, AudioMode, CodecCaps, CoalescedBatch, Direction, Feedback, HEADER_LEN,
    MAX_UDP_PAYLOAD, MediaCipher, MediaMeta, PROTOCOL_VERSION, PacketEnvelope, PacketHeader,
    PacketType, ReplayWindow, RotatingCipher, SpatialLayer, StreamControl, StreamControlOpcode,
    TemporalLayer, VideoCodecId, VisibilityEntry, VisibilityUpdate,
};
use atom_video::select_best_codec;
use parking_lot::RwLock;
use rustc_hash::FxHashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::sync::Notify;

#[derive(Debug, Clone)]
pub struct SfuConfig {
    pub bind_addr: SocketAddr,
    pub coalesce_interval: Duration,
    pub max_speakers_per_viewer: usize,
    pub high_px_threshold: u16,
    pub mid_px_threshold: u16,
    /// Per-player sustained video bitrate cap in kbps (`0` = unlimited).
    pub max_player_bitrate_kbps: u32,
    /// Total server-wide video egress cap in Mbps (`0` = unlimited).
    pub max_server_bitrate_mbps: u32,
}

impl Default for SfuConfig {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0:24454".parse().unwrap(),
            coalesce_interval: Duration::from_millis(15),
            max_speakers_per_viewer: 12,
            high_px_threshold: 120,
            mid_px_threshold: 56,
            max_player_bitrate_kbps: 1200,
            max_server_bitrate_mbps: 50,
        }
    }
}

struct PeerState {
    sender_id: u16,
    addr: Option<SocketAddr>,
    control_cipher: RotatingCipher,
    control_replay: ReplayWindow,
    ctrl_seq: u32,
    ctrl_nonce: u64,
    codec_caps: CodecCaps,
    limiter: parking_lot::Mutex<PeerRateLimiter>,
    /// Map of `target_player_id -> VisibilityEntry` reported by this viewer.
    visibility: FxHashMap<u16, VisibilityEntry>,
    /// Congestion level: 0 = full, 1 = drop TL2 (30->15), 2 = drop TL1+TL2 (7.5), 3 = cap SL at Low
    congestion_level: u8,
    /// Whether the SFU currently considers this sender's video paused (`PAUSE_VIDEO` sent).
    video_paused: bool,
    /// Elapsed ms (SFU start base) when ResumeVideo was last sent to this peer.
    last_resume_ms: u64,
    /// Elapsed ms (SFU start base) when PauseVideo was last sent to this peer.
    last_pause_ms: u64,
    /// Active video codec last commanded to this sender via `SET_CODEC`.
    active_video_codec: VideoCodecId,
    /// Demand-driven video stream mode:
    /// 1 = single LOW (128x96), 2 = single MID (192x144), 3 = dual LOW+MID simulcast.
    target_video_mode: u8,
    /// Elapsed ms since SFU start when this peer last transmitted audio (0 = never).
    last_audio_ms: std::sync::atomic::AtomicU64,
    /// Whether this sender is server-muted (`/atom mute`).
    muted: bool,
    /// Active voice group numeric ID (`0` = not in any group).
    group_id: u32,
    /// Active voice group type (`0 = Normal`, `1 = Open`, `2 = Isolated`).
    group_type: u8,
    /// Server-side audio radius override in mm (`0` = default, `u32::MAX` = server-wide broadcast).
    audio_radius_override_mm: u32,
    /// Pending sealed audio packets to coalesce and flush to this viewer (per-peer lock).
    pending_audio: parking_lot::Mutex<Vec<Vec<u8>>>,
    /// Optional media cipher for zero-transcode Atom <-> SVC audio bridging.
    media_cipher: Option<MediaCipher>,
    /// Player UUID (16 bytes) used as `sender_uuid` / `channel_id` in SVC `PlayerSound` packets.
    player_uuid: Option<[u8; 16]>,
    /// Present only for legacy SVC 2.6.x clients bridged on the same SFU UDP socket.
    svc_crypto: Option<Arc<crate::svc_bridge::SvcPeerCrypto>>,
    /// Monotonic sequence counter for bridged SVC->Atom audio packets.
    bridge_audio_seq: std::sync::atomic::AtomicU32,
    /// Monotonic nonce counter for bridged SVC->Atom audio packets.
    bridge_audio_nonce: std::sync::atomic::AtomicU64,
    /// World position in millimeters (updated by server tick when SVC peers or zones are active).
    pos_mm: Option<(i32, i32, i32)>,
    /// Dimension identifier hash (`0` when unset) used to isolate cross-dimension SVC bridging.
    dim_hash: u32,
}

impl PeerState {
    fn target_spatial_layer(&self, screen_px: u16, cfg: &SfuConfig) -> SpatialLayer {
        if self.congestion_level >= 3 {
            return SpatialLayer::Low;
        }
        if screen_px >= cfg.high_px_threshold {
            SpatialLayer::High
        } else if screen_px >= cfg.mid_px_threshold {
            SpatialLayer::Mid
        } else {
            SpatialLayer::Low
        }
    }

    fn max_temporal_layer(&self) -> TemporalLayer {
        match self.congestion_level {
            0 => TemporalLayer::Fps30,
            1 => TemporalLayer::Fps15,
            _ => TemporalLayer::Fps7_5,
        }
    }

    fn build_control(&mut self, opcode: StreamControlOpcode, target_player_id: u16, param: u32) -> Option<(SocketAddr, Vec<u8>)> {
        let addr = self.addr?;
        let seq = self.ctrl_seq;
        self.ctrl_seq = self.ctrl_seq.wrapping_add(1);
        let nonce = self.ctrl_nonce;
        self.ctrl_nonce = self.ctrl_nonce.wrapping_add(1);
        let header = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::StreamControl,
            flags: 0,
            sender_id: self.sender_id,
            seq,
            media_meta: MediaMeta::Raw(0),
        };
        let payload = StreamControl {
            opcode,
            target_player_id,
            param,
        }
        .encode();
        let pkt = PacketEnvelope::seal(
            self.control_cipher.current(),
            Direction::ServerToClient,
            &header,
            nonce,
            &payload,
        )
        .ok()?;
        Some((addr, pkt))
    }
}

/// Reusable packet buffer slab to eliminate per-packet heap allocations on the SFU hot path.
struct PacketPool {
    free: Vec<Vec<u8>>,
}

impl PacketPool {
    fn new(capacity: usize) -> Self {
        Self {
            free: (0..capacity).map(|_| Vec::with_capacity(MAX_UDP_PAYLOAD)).collect(),
        }
    }

    #[inline]
    fn acquire_copy(&mut self, src: &[u8]) -> Vec<u8> {
        let mut buf = self.free.pop().unwrap_or_else(|| Vec::with_capacity(src.len()));
        buf.clear();
        buf.extend_from_slice(src);
        buf
    }

    #[inline]
    fn recycle(&mut self, mut buf: Vec<u8>) {
        if self.free.len() < 1024 {
            buf.clear();
            self.free.push(buf);
        }
    }
}

struct SfuInner {
    socket: UdpSocket,
    config: SfuConfig,
    start_instant: Instant,
    max_speakers_per_viewer: std::sync::atomic::AtomicUsize,
    max_player_bitrate_kbps: std::sync::atomic::AtomicU32,
    server_video_limiter: parking_lot::Mutex<Option<TokenBucket>>,
    peers: RwLock<FxHashMap<u16, PeerState>>,
    svc_peers_by_uuid: RwLock<FxHashMap<[u8; 16], u16>>,
    svc_peer_count: std::sync::atomic::AtomicUsize,
    spatial: RwLock<crate::spatial::SpatialHashGrid>,
    pool: parking_lot::Mutex<PacketPool>,
    shutdown: Notify,
}

fn make_server_video_limiter(mbps: u32) -> Option<TokenBucket> {
    if mbps == 0 {
        None
    } else {
        let sustained = mbps as f64 * 125_000.0; // Mbps -> bytes/sec
        let burst = (sustained * 1.5).max(32_768.0);
        Some(TokenBucket::new(burst, sustained))
    }
}

#[derive(Clone)]
pub struct SfuServer {
    inner: Arc<SfuInner>,
}

impl SfuServer {
    pub async fn bind(config: SfuConfig) -> std::io::Result<Self> {
        // Bind through socket2 with large kernel buffers: with many viewers the
        // flush tick can emit a burst of coalesced datagrams in one go, and the
        // 64 KiB OS default receive buffer silently drops under such bursts.
        let std_sock = atom_protocol::bind_udp(
            config.bind_addr,
            atom_protocol::DEFAULT_RECV_BUF,
            atom_protocol::DEFAULT_SEND_BUF,
        )?;
        #[cfg(unix)]
        {
            let _ = crate::linux_batch::configure_reuse_port(&socket2::Socket::from(std_sock.try_clone()?));
        }
        std_sock.set_nonblocking(true)?;
        let socket = UdpSocket::from_std(std_sock)?;
        let max_speakers = config.max_speakers_per_viewer;
        let max_player_kbps = config.max_player_bitrate_kbps;
        let server_limiter = make_server_video_limiter(config.max_server_bitrate_mbps);
        Ok(Self {
            inner: Arc::new(SfuInner {
                socket,
                config,
                start_instant: Instant::now(),
                max_speakers_per_viewer: std::sync::atomic::AtomicUsize::new(max_speakers),
                max_player_bitrate_kbps: std::sync::atomic::AtomicU32::new(max_player_kbps),
                server_video_limiter: parking_lot::Mutex::new(server_limiter),
                peers: RwLock::new(FxHashMap::default()),
                svc_peers_by_uuid: RwLock::new(FxHashMap::default()),
                svc_peer_count: std::sync::atomic::AtomicUsize::new(0),
                spatial: RwLock::new(crate::spatial::SpatialHashGrid::default()),
                pool: parking_lot::Mutex::new(PacketPool::new(128)),
                shutdown: Notify::new(),
            }),
        })
    }

    /// Dynamically updates speaker limit, per-player video cap (kbps), and server-wide video cap (Mbps).
    pub fn update_limits(
        &self,
        max_speakers_per_viewer: usize,
        max_player_bitrate_kbps: u32,
        max_server_bitrate_mbps: u32,
    ) {
        use std::sync::atomic::Ordering;
        self.inner
            .max_speakers_per_viewer
            .store(max_speakers_per_viewer.max(1), Ordering::Relaxed);
        self.inner
            .max_player_bitrate_kbps
            .store(max_player_bitrate_kbps, Ordering::Relaxed);
        *self.inner.server_video_limiter.lock() =
            make_server_video_limiter(max_server_bitrate_mbps);
        let peers = self.inner.peers.read();
        for peer in peers.values() {
            peer.limiter.lock().set_video_kbps(max_player_bitrate_kbps);
        }
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.inner.socket.local_addr()
    }

    pub fn register_peer(&self, sender_id: u16, control_key: [u8; 32], key_epoch: u8, codec_caps: CodecCaps) {
        let player_kbps = self
            .inner
            .max_player_bitrate_kbps
            .load(std::sync::atomic::Ordering::Relaxed);
        let mut peers = self.inner.peers.write();
        peers.insert(
            sender_id,
            PeerState {
                sender_id,
                addr: None,
                control_cipher: RotatingCipher::new(&control_key, key_epoch),
                control_replay: ReplayWindow::new(),
                ctrl_seq: 1,
                ctrl_nonce: 1,
                codec_caps,
                limiter: parking_lot::Mutex::new(PeerRateLimiter::with_video_kbps(player_kbps)),
                visibility: FxHashMap::default(),
                congestion_level: 0,
                // Start unpaused: a fresh sender may stream immediately on connect;
                // the first visibility/keepalive evaluation pauses it if nobody watches.
                video_paused: false,
                last_resume_ms: 0,
                last_pause_ms: 0,
                active_video_codec: VideoCodecId::H264,
                target_video_mode: 2,
                last_audio_ms: std::sync::atomic::AtomicU64::new(0),
                muted: false,
                group_id: 0,
                group_type: 0,
                audio_radius_override_mm: 0,
                pending_audio: parking_lot::Mutex::new(Vec::new()),
                media_cipher: None,
                player_uuid: None,
                svc_crypto: None,
                bridge_audio_seq: std::sync::atomic::AtomicU32::new(1),
                bridge_audio_nonce: std::sync::atomic::AtomicU64::new(1),
                pos_mm: None,
                dim_hash: 0,
            },
        );
    }

    /// Stores the media key & UUID for an Atom peer so it can bridge audio with SVC peers.
    pub fn set_peer_media_key(
        &self,
        sender_id: u16,
        player_uuid: [u8; 16],
        media_key: [u8; 32],
        key_epoch: u8,
    ) {
        if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
            peer.player_uuid = Some(player_uuid);
            peer.media_cipher = Some(MediaCipher::new(&media_key, key_epoch));
        }
    }

    /// Registers a Simple Voice Chat (SVC 2.6.x) client on the same SFU UDP port for
    /// zero-transcode two-way Opus audio bridging with Atom clients and other SVC clients.
    pub fn register_svc_peer(
        &self,
        sender_id: u16,
        player_uuid: [u8; 16],
        secret_uuid: [u8; 16],
        media_key: [u8; 32],
        key_epoch: u8,
    ) {
        let player_kbps = self
            .inner
            .max_player_bitrate_kbps
            .load(std::sync::atomic::Ordering::Relaxed);
        let crypto = Arc::new(crate::svc_bridge::SvcPeerCrypto::new(
            player_uuid,
            secret_uuid,
        ));
        let mut peers = self.inner.peers.write();
        let was_svc = peers
            .get(&sender_id)
            .is_some_and(|p| p.svc_crypto.is_some());
        peers.insert(
            sender_id,
            PeerState {
                sender_id,
                addr: None,
                control_cipher: RotatingCipher::new(&media_key, key_epoch),
                control_replay: ReplayWindow::new(),
                ctrl_seq: 1,
                ctrl_nonce: 1,
                codec_caps: CodecCaps::default(),
                limiter: parking_lot::Mutex::new(PeerRateLimiter::with_video_kbps(player_kbps)),
                visibility: FxHashMap::default(),
                congestion_level: 0,
                video_paused: true,
                last_resume_ms: 0,
                last_pause_ms: 0,
                active_video_codec: VideoCodecId::H264,
                target_video_mode: 2,
                last_audio_ms: std::sync::atomic::AtomicU64::new(0),
                muted: false,
                group_id: 0,
                group_type: 0,
                audio_radius_override_mm: 0,
                pending_audio: parking_lot::Mutex::new(Vec::new()),
                media_cipher: Some(MediaCipher::new(&media_key, key_epoch)),
                player_uuid: Some(player_uuid),
                svc_crypto: Some(crypto),
                bridge_audio_seq: std::sync::atomic::AtomicU32::new(1),
                bridge_audio_nonce: std::sync::atomic::AtomicU64::new(1),
                pos_mm: None,
                dim_hash: 0,
            },
        );
        drop(peers);
        self.inner
            .svc_peers_by_uuid
            .write()
            .insert(player_uuid, sender_id);
        if !was_svc {
            self.inner
                .svc_peer_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Rotates a peer's control key epoch with zero drops (previous epoch remains accepted).
    pub fn rotate_peer_key(&self, sender_id: u16, new_key: [u8; 32], new_epoch: u8) {
        if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
            peer.control_cipher.rotate(&new_key, new_epoch);
        }
    }

    /// Server-mutes or unmutes a peer at the SFU hot path (0 fan-out when muted).
    pub fn set_peer_muted(&self, sender_id: u16, muted: bool) {
        if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
            peer.muted = muted;
        }
    }

    /// Updates a peer's active voice group (`group_id = 0` means none;
    /// `group_type`: `0 = Normal`, `1 = Open`, `2 = Isolated`).
    pub fn set_peer_group(&self, sender_id: u16, group_id: u32, group_type: u8) {
        if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
            peer.group_id = group_id;
            peer.group_type = group_type;
        }
    }

    /// Sets a server-side audio radius override in millimeters for a peer
    /// (`0` = use client cutoff, `u32::MAX` = server-wide broadcast).
    pub fn set_peer_audio_radius_mm(&self, sender_id: u16, radius_mm: u32) {
        if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
            peer.audio_radius_override_mm = radius_mm;
        }
    }

    /// Returns all non-muted peers that transmitted audio within the last `window_ms`.
    pub fn poll_speaking_peers(&self, window_ms: u64) -> Vec<u16> {
        let now_ms = self.inner.start_instant.elapsed().as_millis().max(1) as u64;
        let peers = self.inner.peers.read();
        peers
            .values()
            .filter(|p| {
                if p.muted {
                    return false;
                }
                let last = p.last_audio_ms.load(std::sync::atomic::Ordering::Relaxed);
                last > 0 && now_ms.saturating_sub(last) <= window_ms
            })
            .map(|p| p.sender_id)
            .collect()
    }

    pub fn remove_peer(&self, sender_id: u16) {
        let removed = self.inner.peers.write().remove(&sender_id);
        if let Some(peer) = removed
            && let Some(uuid) = peer.player_uuid
            && peer.svc_crypto.is_some()
        {
            self.inner.svc_peers_by_uuid.write().remove(&uuid);
            self.inner
                .svc_peer_count
                .fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        }
        self.inner.spatial.write().remove(sender_id);
    }

    /// Updates a peer's 3D world position (in millimeters) in the O(1) spatial hash grid.
    pub fn update_peer_position(&self, sender_id: u16, x_mm: i32, y_mm: i32, z_mm: i32) {
        self.update_peer_position_dim(sender_id, x_mm, y_mm, z_mm, 0);
    }

    /// Updates a peer's 3D world position (in millimeters) and dimension hash.
    pub fn update_peer_position_dim(
        &self,
        sender_id: u16,
        x_mm: i32,
        y_mm: i32,
        z_mm: i32,
        dim_hash: u32,
    ) {
        if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
            peer.pos_mm = Some((x_mm, y_mm, z_mm));
            peer.dim_hash = dim_hash;
        }
        self.inner.spatial.write().update(sender_id, x_mm, y_mm, z_mm);
    }

    /// Broadcasts a custom 3D positional Opus audio frame (e.g. discs, radio, AudioPlayer addons)
    /// to all in-range peers in the given dimension. Returns the number of peers queued/sent.
    #[allow(clippy::too_many_arguments)]
    pub fn broadcast_custom_audio(
        &self,
        channel_uuid: [u8; 16],
        x_mm: i32,
        y_mm: i32,
        z_mm: i32,
        dim_hash: u32,
        radius_blocks: f32,
        opus: &[u8],
    ) -> usize {
        if opus.is_empty() || radius_blocks <= 0.0 {
            return 0;
        }
        let x = x_mm as f32 / 1000.0;
        let y = y_mm as f32 / 1000.0;
        let z = z_mm as f32 / 1000.0;
        let mut sent = 0usize;
        let peers = self.inner.peers.read();
        for peer in peers.values() {
            let Some(addr) = peer.addr else {
                continue;
            };
            if !within_bridge_range(
                Some((x_mm, y_mm, z_mm)),
                dim_hash,
                peer.pos_mm,
                peer.dim_hash,
                radius_blocks,
            ) {
                continue;
            }
            if let Some(ref vc) = peer.svc_crypto
                && let Some(pkt) =
                    vc.encode_location_sound(&channel_uuid, x, y, z, opus, radius_blocks)
                && self.inner.socket.try_send_to(&pkt, addr).is_ok()
            {
                sent += 1;
            }
        }
        sent
    }

    /// Queries peer IDs within `radius_mm` of `(x_mm, y_mm, z_mm)` using the O(1) spatial hash grid.
    pub fn query_nearby_peers(&self, x_mm: i32, y_mm: i32, z_mm: i32, radius_mm: i32, out: &mut Vec<u16>) {
        self.inner.spatial.read().query_radius(x_mm, y_mm, z_mm, radius_mm, out);
    }

    pub fn shutdown(&self) {
        self.inner.shutdown.notify_waiters();
    }

    /// Runs the SFU receive loop + periodic audio coalescing flusher until `shutdown()` is called.
    pub async fn run(&self) {
        let mut buf = [0u8; MAX_UDP_PAYLOAD + 64];
        let mut flush_tick = tokio::time::interval(self.inner.config.coalesce_interval);
        flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut svc_keepalive_tick = tokio::time::interval(Duration::from_secs(1));
        svc_keepalive_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = self.inner.shutdown.notified() => break,
                _ = flush_tick.tick() => {
                    self.flush_coalesced_audio().await;
                }
                _ = svc_keepalive_tick.tick() => {
                    self.send_svc_keepalives().await;
                }
                recv = self.inner.socket.recv_from(&mut buf) => {
                    if let Ok((len, src)) = recv {
                        self.handle_datagram(&buf[..len], src).await;
                    }
                }
            }
        }
    }

    async fn send_svc_keepalives(&self) {
        if self
            .inner
            .svc_peer_count
            .load(std::sync::atomic::Ordering::Relaxed)
            == 0
        {
            return;
        }
        let outgoing: Vec<(SocketAddr, Vec<u8>)> = {
            let peers = self.inner.peers.read();
            let mut out = Vec::new();
            let ka_plain = crate::svc_bridge::encode_simple_ack(crate::svc_bridge::SVC_PKT_KEEPALIVE);
            for peer in peers.values() {
                if let (Some(addr), Some(crypto)) = (peer.addr, peer.svc_crypto.as_ref())
                    && let Some(pkt) = crypto.encrypt_s2c(&ka_plain)
                {
                    out.push((addr, pkt));
                }
            }
            out
        };
        if !outgoing.is_empty() {
            let _ = crate::linux_batch::send_batch_async(&self.inner.socket, &outgoing).await;
        }
    }

    async fn flush_coalesced_audio(&self) {
        let outgoing: Vec<(SocketAddr, Vec<u8>)> = {
            let peers = self.inner.peers.read();
            let mut out = Vec::new();
            for peer in peers.values() {
                let mut pending = peer.pending_audio.lock();
                if pending.is_empty() {
                    continue;
                }
                let Some(addr) = peer.addr else {
                    pending.clear();
                    continue;
                };
                if pending.len() == 1 {
                    if let Some(single) = pending.pop() {
                        out.push((addr, single));
                    }
                } else {
                    let batch = std::mem::take(&mut *pending);
                    drop(pending);
                    for datagram in CoalescedBatch::pack(&batch) {
                        out.push((addr, datagram));
                    }
                    let mut pool = self.inner.pool.lock();
                    for b in batch {
                        pool.recycle(b);
                    }
                }
            }
            out
        };

        if !outgoing.is_empty() {
            let _ = crate::linux_batch::send_batch_async(&self.inner.socket, &outgoing).await;
            let mut pool = self.inner.pool.lock();
            for (_, pkt) in outgoing {
                pool.recycle(pkt);
            }
        }
    }

    async fn handle_datagram(&self, raw: &[u8], src: SocketAddr) {
        if raw.first() == Some(&crate::svc_bridge::SVC_MAGIC) {
            self.handle_svc_datagram(raw, src).await;
            return;
        }
        // Zero-allocation early drop for oversized / malformed datagrams
        if raw.len() < HEADER_LEN || raw.len() > MAX_UDP_PAYLOAD {
            return;
        }
        let Ok(header) = PacketHeader::decode(&raw[..HEADER_LEN]) else {
            return;
        };

        match header.packet_type {
            PacketType::KeepAlive => self.handle_keepalive(header.sender_id, raw, src).await,
            PacketType::Audio => self.handle_audio(header, raw, src).await,
            PacketType::Video => self.handle_video(header, raw, src).await,
            PacketType::Feedback => self.handle_feedback(header.sender_id, raw, src),
            PacketType::VisibilityUpdate => self.handle_visibility(header.sender_id, raw, src).await,
            PacketType::StreamControl => self.handle_stream_control(header.sender_id, raw, src).await,
            PacketType::Coalesced => {}
        }
    }

    async fn handle_svc_datagram(&self, raw: &[u8], src: SocketAddr) {
        use crate::svc_bridge::{
            SVC_PKT_AUTHENTICATE, SVC_PKT_AUTHENTICATE_ACK, SVC_PKT_CONNECTION_CHECK,
            SVC_PKT_CONNECTION_CHECK_ACK, SVC_PKT_KEEPALIVE, SVC_PKT_MIC, SVC_PKT_PING,
            decode_mic, encode_simple_ack, parse_c2s_uuid,
        };
        let Some(uuid) = parse_c2s_uuid(raw) else {
            return;
        };
        let Some(&sender_id) = self.inner.svc_peers_by_uuid.read().get(&uuid) else {
            return;
        };
        let crypto = {
            let peers = self.inner.peers.read();
            let Some(peer) = peers.get(&sender_id) else {
                return;
            };
            let Some(c) = peer.svc_crypto.clone() else {
                return;
            };
            c
        };
        let Some(plain) = crypto.decrypt_c2s(raw) else {
            return;
        };
        let Some(&pkt_type) = plain.first() else {
            return;
        };
        match pkt_type {
            SVC_PKT_AUTHENTICATE => {
                // SVC 2.6.x sends empty body `[5]` (AES-128-GCM tag already proves secret);
                // also accept legacy `[5 | player_uuid(16B) | secret(16B)]`.
                let ok = if plain.len() == 1 {
                    true
                } else if plain.len() >= 33 {
                    plain[1..17] == uuid && plain[17..33] == crypto.secret
                } else {
                    false
                };
                if !ok {
                    return;
                }
                if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
                    peer.addr = Some(src);
                }
                if let Some(ack) = crypto.encrypt_s2c(&encode_simple_ack(SVC_PKT_AUTHENTICATE_ACK)) {
                    let _ = self.inner.socket.send_to(&ack, src).await;
                }
            }
            SVC_PKT_CONNECTION_CHECK => {
                if let Some(peer) = self.inner.peers.write().get_mut(&sender_id) {
                    peer.addr = Some(src);
                }
                if let Some(ack) =
                    crypto.encrypt_s2c(&encode_simple_ack(SVC_PKT_CONNECTION_CHECK_ACK))
                {
                    let _ = self.inner.socket.send_to(&ack, src).await;
                }
            }
            SVC_PKT_KEEPALIVE => {
                if let Some(ack) = crypto.encrypt_s2c(&encode_simple_ack(SVC_PKT_KEEPALIVE)) {
                    let _ = self.inner.socket.send_to(&ack, src).await;
                }
            }
            SVC_PKT_PING => {
                if let Some(echo) = crypto.encrypt_s2c(&plain) {
                    let _ = self.inner.socket.send_to(&echo, src).await;
                }
            }
            SVC_PKT_MIC => {
                let Some((opus, _seq, whispering)) = decode_mic(&plain) else {
                    return;
                };
                let now_ms = self.inner.start_instant.elapsed().as_millis().max(1) as u64;
                let max_speakers = self
                    .inner
                    .max_speakers_per_viewer
                    .load(std::sync::atomic::Ordering::Relaxed);
                let dist = if whispering { 16.0f32 } else { 48.0f32 };
                let svc_outgoing: Vec<(SocketAddr, Vec<u8>)> = {
                    let peers = self.inner.peers.read();
                    let Some(sender) = peers.get(&sender_id) else {
                        return;
                    };
                    if sender.muted || !sender.limiter.lock().audio_pps.allow(1.0) {
                        return;
                    }
                    sender
                        .last_audio_ms
                        .store(now_ms, std::sync::atomic::Ordering::Relaxed);
                    let atom_pkt = sender.media_cipher.as_ref().and_then(|cipher| {
                        let seq = sender
                            .bridge_audio_seq
                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let nonce = sender
                            .bridge_audio_nonce
                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let hdr = PacketHeader {
                            version: PROTOCOL_VERSION,
                            packet_type: PacketType::Audio,
                            flags: 0,
                            sender_id,
                            seq,
                            media_meta: MediaMeta::Audio(AudioMeta {
                                codec: 0,
                                mode: if whispering {
                                    AudioMode::Whisper
                                } else {
                                    AudioMode::Normal
                                },
                                vad_active: true,
                                timestamp_delta: 20,
                            }),
                        };
                        PacketEnvelope::seal(cipher, Direction::Media, &hdr, nonce, opus).ok()
                    });
                    let mut out = Vec::new();
                    let mut pool = self.inner.pool.lock();
                    for (vid, viewer) in peers.iter() {
                        if *vid == sender_id {
                            continue;
                        }
                        let Some(vaddr) = viewer.addr else {
                            continue;
                        };
                        let route = bridge_group_decision(
                            sender.group_id,
                            sender.group_type,
                            viewer.group_id,
                            viewer.group_type,
                        );
                        if matches!(route, BridgeRoute::Block) {
                            continue;
                        }
                        if matches!(route, BridgeRoute::Proximity)
                            && !within_bridge_range(
                                sender.pos_mm,
                                sender.dim_hash,
                                viewer.pos_mm,
                                viewer.dim_hash,
                                dist,
                            )
                        {
                            continue;
                        }
                        if let Some(ref vc) = viewer.svc_crypto {
                            let pkt = if matches!(route, BridgeRoute::Group) {
                                vc.encode_group_sound(&uuid, opus)
                            } else {
                                vc.encode_player_sound(&uuid, opus, dist, whispering)
                            };
                            if let Some(pkt) = pkt {
                                out.push((vaddr, pkt));
                            }
                        } else if let Some(ref ap) = atom_pkt {
                            let mut pending = viewer.pending_audio.lock();
                            if pending.len() < max_speakers {
                                pending.push(pool.acquire_copy(ap));
                            }
                        }
                    }
                    out
                };
                if !svc_outgoing.is_empty() {
                    let _ = crate::linux_batch::send_batch_async(&self.inner.socket, &svc_outgoing)
                        .await;
                }
            }
            _ => {}
        }
    }

    async fn handle_keepalive(&self, sender_id: u16, raw: &[u8], src: SocketAddr) {
        // Periodic state confirmation on the sender keepalive cadence (~1 s from
        // clients): a single lost ResumeVideo/PauseVideo UDP packet must never
        // wedge the webcam in the wrong state until visibility happens to change.
        let controls: Vec<(SocketAddr, Vec<u8>)> = {
            let mut peers = self.inner.peers.write();
            let accepted = {
                let Some(peer) = peers.get_mut(&sender_id) else {
                    return;
                };
                if !peer.limiter.lock().control_pps.allow(1.0) {
                    return;
                }
                let ok = PacketEnvelope::open_rotating(&peer.control_cipher, Direction::ClientToServer, raw)
                    .map(|(hdr, _, _)| hdr)
                    .ok()
                    .filter(|hdr| peer.control_replay.check_and_update(hdr.seq).is_ok());
                if ok.is_some() {
                    peer.addr = Some(src);
                }
                ok.is_some()
            };
            if !accepted {
                return;
            }
            let now_ms = self.inner.start_instant.elapsed().as_millis().max(1) as u64;
            let has_visible_viewer = peers.values().any(|v| {
                v.sender_id != sender_id
                    && v.visibility.get(&sender_id).is_some_and(|vis| {
                        vis.screen_px > 0 && (vis.flags & VisibilityEntry::FLAG_HIDDEN_BY_USER) == 0
                    })
            });
            let mut out = Vec::with_capacity(2);
            if let Some(peer) = peers.get_mut(&sender_id) {
                if has_visible_viewer {
                    if peer.video_paused
                        || peer.last_resume_ms == 0
                        || now_ms.saturating_sub(peer.last_resume_ms) >= 2000
                    {
                        peer.video_paused = false;
                        peer.last_resume_ms = now_ms;
                        if let Some(pkt) = peer.build_control(StreamControlOpcode::ResumeVideo, sender_id, 0b111) {
                            out.push(pkt);
                        }
                        if let Some(pkt) = peer.build_control(StreamControlOpcode::RequestKeyframe, sender_id, 0) {
                            out.push(pkt);
                        }
                    }
                } else if !peer.video_paused {
                    peer.video_paused = true;
                    peer.last_pause_ms = now_ms;
                    if let Some(pkt) = peer.build_control(StreamControlOpcode::PauseVideo, sender_id, 0) {
                        out.push(pkt);
                    }
                } else if peer.last_pause_ms == 0 || now_ms.saturating_sub(peer.last_pause_ms) >= 2000 {
                    peer.last_pause_ms = now_ms;
                    if let Some(pkt) = peer.build_control(StreamControlOpcode::PauseVideo, sender_id, 0) {
                        out.push(pkt);
                    }
                }
            }
            out
        };
        for (addr, pkt) in controls {
            let _ = self.inner.socket.send_to(&pkt, addr).await;
        }
    }

    /// Zero-copy audio fan-out under `peers.read()` on the steady-state fast path.
    async fn handle_audio(&self, header: PacketHeader, raw: &[u8], src: SocketAddr) {
        let now_ms = self.inner.start_instant.elapsed().as_millis().max(1) as u64;
        let max_speakers = self
            .inner
            .max_speakers_per_viewer
            .load(std::sync::atomic::Ordering::Relaxed);
        let has_svc = self
            .inner
            .svc_peer_count
            .load(std::sync::atomic::Ordering::Relaxed)
            > 0;

        let (needs_bind, svc_outgoing): (bool, Vec<(SocketAddr, Vec<u8>)>) = {
            let peers = self.inner.peers.read();
            let Some(sender) = peers.get(&header.sender_id) else {
                return;
            };
            if sender.muted {
                return;
            }
            if !sender.limiter.lock().audio_pps.allow(1.0) {
                return;
            }
            if sender.addr.is_none() {
                (true, Vec::new())
            } else if sender.addr != Some(src) {
                return;
            } else {
                sender
                    .last_audio_ms
                    .store(now_ms, std::sync::atomic::Ordering::Relaxed);
                let mut pool = self.inner.pool.lock();
                for (id, viewer) in peers.iter() {
                    if *id == header.sender_id || viewer.addr.is_none() || viewer.svc_crypto.is_some() {
                        continue;
                    }
                    if !should_forward_audio(
                        sender.group_id,
                        sender.group_type,
                        viewer.group_id,
                        viewer.group_type,
                        sender.audio_radius_override_mm,
                        viewer.visibility.get(&header.sender_id),
                    ) {
                        continue;
                    }
                    let mut pending = viewer.pending_audio.lock();
                    if pending.len() >= max_speakers {
                        continue;
                    }
                    pending.push(pool.acquire_copy(raw));
                }
                drop(pool);
                let mut svc_out = Vec::new();
                if has_svc
                    && let (Some(cipher), Some(sender_uuid)) =
                        (sender.media_cipher.as_ref(), sender.player_uuid.as_ref())
                    && let Ok((opened_hdr, _, opus)) =
                        PacketEnvelope::open(cipher, Direction::Media, raw)
                {
                    let whispering = matches!(
                        opened_hdr.media_meta,
                        MediaMeta::Audio(AudioMeta {
                            mode: AudioMode::Whisper,
                            ..
                        })
                    );
                    let dist = if whispering { 16.0f32 } else { 48.0f32 };
                    for (id, viewer) in peers.iter() {
                        if *id == header.sender_id {
                            continue;
                        }
                        let (Some(vaddr), Some(vc)) = (viewer.addr, viewer.svc_crypto.as_ref())
                        else {
                            continue;
                        };
                        let route = bridge_group_decision(
                            sender.group_id,
                            sender.group_type,
                            viewer.group_id,
                            viewer.group_type,
                        );
                        if matches!(route, BridgeRoute::Block) {
                            continue;
                        }
                        if matches!(route, BridgeRoute::Proximity)
                            && !within_bridge_range(
                                sender.pos_mm,
                                sender.dim_hash,
                                viewer.pos_mm,
                                viewer.dim_hash,
                                dist,
                            )
                        {
                            continue;
                        }
                        let pkt = if matches!(route, BridgeRoute::Group) {
                            vc.encode_group_sound(sender_uuid, &opus)
                        } else {
                            vc.encode_player_sound(sender_uuid, &opus, dist, whispering)
                        };
                        if let Some(pkt) = pkt {
                            svc_out.push((vaddr, pkt));
                        }
                    }
                }
                (false, svc_out)
            }
        };

        if !svc_outgoing.is_empty() {
            let _ = crate::linux_batch::send_batch_async(&self.inner.socket, &svc_outgoing).await;
            return;
        }
        if !needs_bind {
            return;
        }

        if needs_bind {
            let mut peers = self.inner.peers.write();
            let (sender_group_id, sender_group_type, sender_radius_override_mm) =
                if let Some(sender) = peers.get_mut(&header.sender_id) {
                    sender.addr = Some(src);
                    sender
                        .last_audio_ms
                        .store(now_ms, std::sync::atomic::Ordering::Relaxed);
                    (
                        sender.group_id,
                        sender.group_type,
                        sender.audio_radius_override_mm,
                    )
                } else {
                    (0, 0, 0)
                };
            let mut pool = self.inner.pool.lock();
            for (id, viewer) in peers.iter() {
                if *id == header.sender_id || viewer.addr.is_none() || viewer.svc_crypto.is_some() {
                    continue;
                }
                if !should_forward_audio(
                    sender_group_id,
                    sender_group_type,
                    viewer.group_id,
                    viewer.group_type,
                    sender_radius_override_mm,
                    viewer.visibility.get(&header.sender_id),
                ) {
                    continue;
                }
                let mut pending = viewer.pending_audio.lock();
                if pending.len() >= max_speakers {
                    continue;
                }
                pending.push(pool.acquire_copy(raw));
            }
        }
    }

    /// Zero-copy video fan-out with Screen-Space Resolution Scaling & Congestion Control filtering.
    /// Uses `peers.read()` on the steady-state fast path; only takes `peers.write()` to bind an unbound sender address.
    async fn handle_video(&self, header: PacketHeader, raw: &[u8], src: SocketAddr) {
        let MediaMeta::Video(vmeta) = header.media_meta else {
            return;
        };
        let now_ms = self.inner.start_instant.elapsed().as_millis().max(1) as u64;

        let (needs_bind, mut targets): (bool, Vec<SocketAddr>) = {
            let peers = self.inner.peers.read();
            let Some(sender) = peers.get(&header.sender_id) else {
                return;
            };
            if !sender.limiter.lock().video_bps.allow(raw.len() as f64) {
                return;
            }
            if sender.addr.is_none() {
                (true, Vec::new())
            } else if sender.addr != Some(src) {
                return;
            } else {
                let sender_mode = sender.target_video_mode;
                let last_ms = sender.last_audio_ms.load(std::sync::atomic::Ordering::Relaxed);
                let is_active_speaker = last_ms > 0 && now_ms.saturating_sub(last_ms) < 2000;

                let mut out = Vec::new();
                for (vid, viewer) in peers.iter() {
                    if *vid == header.sender_id {
                        continue;
                    }
                    let Some(addr) = viewer.addr else {
                        continue;
                    };
                    let Some(vis) = viewer.visibility.get(&header.sender_id) else {
                        continue;
                    };
                    if vis.screen_px == 0 || (vis.flags & VisibilityEntry::FLAG_HIDDEN_BY_USER) != 0 {
                        continue;
                    }
                    if vmeta.temporal_layer > viewer.max_temporal_layer() {
                        continue;
                    }
                    let base_sl = viewer.target_spatial_layer(vis.screen_px, &self.inner.config);
                    let Some(desired_sl) = effective_video_layer(
                        base_sl,
                        viewer.congestion_level,
                        vis.screen_px,
                        self.inner.config.mid_px_threshold,
                        is_active_speaker,
                    ) else {
                        continue;
                    };
                    // When sender runs single-stream MID (mode 2, <3 far viewers), let far viewers receive it
                    // instead of wasting upload bandwidth on a second stream.
                    let allow_mid_fallback = sender_mode == 2 && vmeta.spatial_layer == SpatialLayer::Mid;
                    if vmeta.spatial_layer > desired_sl && !allow_mid_fallback {
                        continue;
                    }
                    out.push(addr);
                }
                (false, out)
            }
        };

        if needs_bind {
            let mut peers = self.inner.peers.write();
            let Some((sender_mode, last_ms)) = peers.get_mut(&header.sender_id).map(|sender| {
                sender.addr = Some(src);
                (
                    sender.target_video_mode,
                    sender.last_audio_ms.load(std::sync::atomic::Ordering::Relaxed),
                )
            }) else {
                return;
            };
            let is_active_speaker = last_ms > 0 && now_ms.saturating_sub(last_ms) < 2000;
            for (vid, viewer) in peers.iter() {
                if *vid == header.sender_id {
                    continue;
                }
                let Some(addr) = viewer.addr else {
                    continue;
                };
                let Some(vis) = viewer.visibility.get(&header.sender_id) else {
                    continue;
                };
                if vis.screen_px == 0 || (vis.flags & VisibilityEntry::FLAG_HIDDEN_BY_USER) != 0 {
                    continue;
                }
                if vmeta.temporal_layer > viewer.max_temporal_layer() {
                    continue;
                }
                let base_sl = viewer.target_spatial_layer(vis.screen_px, &self.inner.config);
                let Some(desired_sl) = effective_video_layer(
                    base_sl,
                    viewer.congestion_level,
                    vis.screen_px,
                    self.inner.config.mid_px_threshold,
                    is_active_speaker,
                ) else {
                    continue;
                };
                let allow_mid_fallback = sender_mode == 2 && vmeta.spatial_layer == SpatialLayer::Mid;
                if vmeta.spatial_layer > desired_sl && !allow_mid_fallback {
                    continue;
                }
                targets.push(addr);
            }
        }

        if !targets.is_empty() {
            // Check server-wide egress video cap without holding the mutex across syscalls.
            let allowed_targets = {
                let mut srv_lim = self.inner.server_video_limiter.lock();
                if let Some(bucket) = srv_lim.as_mut() {
                    let mut count = 0usize;
                    while count < targets.len() && bucket.allow(raw.len() as f64) {
                        count += 1;
                    }
                    count
                } else {
                    targets.len()
                }
            };
            if allowed_targets > 0 {
                let _ = crate::linux_batch::send_same_payload_batch_async(
                    &self.inner.socket,
                    raw,
                    &targets[..allowed_targets],
                )
                .await;
            }
        }
    }

    fn handle_feedback(&self, sender_id: u16, raw: &[u8], src: SocketAddr) {
        let mut peers = self.inner.peers.write();
        let Some(peer) = peers.get_mut(&sender_id) else {
            return;
        };
        if !peer.limiter.lock().control_pps.allow(1.0) {
            return;
        }
        let Ok((hdr, _, pt)) = PacketEnvelope::open_rotating(&peer.control_cipher, Direction::ClientToServer, raw) else {
            return;
        };
        if peer.control_replay.check_and_update(hdr.seq).is_err() {
            return;
        }
        peer.addr = Some(src);
        let Ok(fb) = Feedback::decode(&pt) else {
            return;
        };

        if fb.loss_permille > 20 || fb.delay_gradient_us > 15_000 {
            peer.congestion_level = (peer.congestion_level + 1).min(3);
        } else if fb.loss_permille < 5 && fb.delay_gradient_us <= 2_000 {
            peer.congestion_level = peer.congestion_level.saturating_sub(1);
        }
    }

    async fn handle_visibility(&self, viewer_id: u16, raw: &[u8], src: SocketAddr) {
        let now_ms = self.inner.start_instant.elapsed().as_millis().max(1) as u64;
        let controls: Vec<(SocketAddr, Vec<u8>)> = {
            let mut peers = self.inner.peers.write();
            let Some(viewer) = peers.get_mut(&viewer_id) else {
                return;
            };
            if !viewer.limiter.lock().control_pps.allow(1.0) {
                return;
            }
            let Ok((hdr, _, pt)) = PacketEnvelope::open_rotating(&viewer.control_cipher, Direction::ClientToServer, raw) else {
                return;
            };
            if viewer.control_replay.check_and_update(hdr.seq).is_err() {
                return;
            }
            viewer.addr = Some(src);
            let Ok(update) = VisibilityUpdate::decode(&pt) else {
                return;
            };

            if update.entries.is_empty() {
                viewer.visibility.clear();
            } else {
                for e in update.entries {
                    viewer.visibility.insert(e.player_id, e);
                }
            }

            // Re-evaluate PAUSE_VIDEO / RESUME_VIDEO & dynamic SET_CODEC for every sender
            let sender_ids: Vec<u16> = peers.keys().copied().collect();
            let mut out = Vec::with_capacity(peers.len());
            let mut viewer_caps = Vec::with_capacity(peers.len());
            for sid in sender_ids {
                viewer_caps.clear();
                let mut near_viewers = 0usize;
                let mut far_viewers = 0usize;
                let mid_px = self.inner.config.mid_px_threshold;
                for (vid, v) in peers.iter() {
                    if *vid == sid {
                        continue;
                    }
                    if let Some(vis) = v.visibility.get(&sid)
                        && vis.screen_px > 0
                        && (vis.flags & VisibilityEntry::FLAG_HIDDEN_BY_USER) == 0
                    {
                        if vis.screen_px >= mid_px {
                            near_viewers += 1;
                        } else {
                            far_viewers += 1;
                        }
                        viewer_caps.push(v.codec_caps);
                    }
                }
                let has_visible_viewer = near_viewers > 0 || far_viewers > 0;
                // Demand-driven resolution:
                // - Only far viewers -> single LOW (128x96)
                // - Near viewers + <3 far viewers -> single MID (192x144) (no duplicate stream!)
                // - Near viewers + >=3 far viewers -> dual LOW+MID simulcast
                let desired_mode: u8 = if near_viewers == 0 && far_viewers > 0 {
                    1
                } else if near_viewers > 0 && far_viewers >= 3 {
                    3
                } else {
                    2
                };

                let Some(sender) = peers.get_mut(&sid) else {
                    continue;
                };
                if has_visible_viewer {
                    if desired_mode != sender.target_video_mode {
                        sender.target_video_mode = desired_mode;
                        if let Some(pkt) = sender.build_control(StreamControlOpcode::SetTargetBitrate, sid, desired_mode as u32) {
                            out.push(pkt);
                        }
                    }
                    let best_codec = select_best_codec(sender.codec_caps, viewer_caps.iter().copied());
                    if best_codec != sender.active_video_codec {
                        sender.active_video_codec = best_codec;
                        if let Some(pkt) = sender.build_control(StreamControlOpcode::SetCodec, sid, best_codec as u32) {
                            out.push(pkt);
                        }
                    }
                    if sender.video_paused {
                        sender.video_paused = false;
                        sender.last_resume_ms = now_ms;
                        if let Some(pkt) = sender.build_control(StreamControlOpcode::ResumeVideo, sid, 0b111) {
                            out.push(pkt);
                        }
                        // Guaranteed fresh keyframe on every (re)activation.
                        if let Some(pkt) = sender.build_control(StreamControlOpcode::RequestKeyframe, sid, 0) {
                            out.push(pkt);
                        }
                    } else if sender.last_resume_ms == 0 || now_ms.saturating_sub(sender.last_resume_ms) >= 1500 {
                        // ResumeVideo is a single UDP packet; if it was lost the sender
                        // stays paused forever while the SFU thinks it resumed. Re-send
                        // Resume + RequestKeyframe periodically while viewers exist.
                        sender.last_resume_ms = now_ms;
                        if let Some(pkt) = sender.build_control(StreamControlOpcode::ResumeVideo, sid, 0b111) {
                            out.push(pkt);
                        }
                        if let Some(pkt) = sender.build_control(StreamControlOpcode::RequestKeyframe, sid, 0) {
                            out.push(pkt);
                        }
                    }
                } else if !sender.video_paused {
                    sender.video_paused = true;
                    sender.last_pause_ms = now_ms;
                    if let Some(pkt) = sender.build_control(StreamControlOpcode::PauseVideo, sid, 0) {
                        out.push(pkt);
                    }
                } else if sender.last_pause_ms == 0 || now_ms.saturating_sub(sender.last_pause_ms) >= 2000 {
                    // Periodically re-confirm PauseVideo as well (single UDP packet):
                    // refreshes the client's pause watchdog timestamp so a legitimate
                    // pause is never mistaken for a lost Resume.
                    sender.last_pause_ms = now_ms;
                    if let Some(pkt) = sender.build_control(StreamControlOpcode::PauseVideo, sid, 0) {
                        out.push(pkt);
                    }
                }
            }
            out
        };

        for (addr, pkt) in controls {
            let _ = self.inner.socket.send_to(&pkt, addr).await;
        }
    }

    async fn handle_stream_control(&self, sender_id: u16, raw: &[u8], src: SocketAddr) {
        let forward: Option<(SocketAddr, Vec<u8>)> = {
            let mut peers = self.inner.peers.write();
            let Some(peer) = peers.get_mut(&sender_id) else {
                return;
            };
            if !peer.limiter.lock().control_pps.allow(1.0) {
                return;
            }
            let Ok((hdr, _, pt)) = PacketEnvelope::open_rotating(&peer.control_cipher, Direction::ClientToServer, raw) else {
                return;
            };
            if peer.control_replay.check_and_update(hdr.seq).is_err() {
                return;
            }
            peer.addr = Some(src);
            let Ok(ctrl) = StreamControl::decode(&pt) else {
                return;
            };

            if ctrl.opcode == StreamControlOpcode::RequestKeyframe {
                if !peer.limiter.lock().allow_pli() {
                    return;
                }
                if let Some(target) = peers.get_mut(&ctrl.target_player_id) {
                    target.build_control(StreamControlOpcode::RequestKeyframe, ctrl.target_player_id, ctrl.param)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some((addr, pkt)) = forward {
            let _ = self.inner.socket.send_to(&pkt, addr).await;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BridgeRoute {
    Group,
    Proximity,
    Block,
}

#[inline]
fn bridge_group_decision(
    sender_group: u32,
    sender_type: u8,
    viewer_group: u32,
    viewer_type: u8,
) -> BridgeRoute {
    if sender_group != 0 && sender_group == viewer_group {
        return BridgeRoute::Group;
    }
    if (sender_group != 0 && (sender_type == 0 || sender_type == 2))
        || (viewer_group != 0 && viewer_type == 2)
    {
        return BridgeRoute::Block;
    }
    BridgeRoute::Proximity
}

/// Conservative proximity check for Atom <-> SVC bridged audio.
/// Unknown positions always forward so bridging never silences players before the first position tick.
#[inline]
fn within_bridge_range(
    a: Option<(i32, i32, i32)>,
    a_dim: u32,
    b: Option<(i32, i32, i32)>,
    b_dim: u32,
    radius_blocks: f32,
) -> bool {
    let (Some((ax, ay, az)), Some((bx, by, bz))) = (a, b) else {
        return true;
    };
    if a_dim != b_dim {
        return false;
    }
    let dx = (ax - bx) as i64;
    let dy = (ay - by) as i64;
    let dz = (az - bz) as i64;
    let max_mm = (radius_blocks * 1000.0) as i64;
    dx * dx + dy * dy + dz * dz <= max_mm * max_mm
}

/// SVC-parity audio routing rule:
/// - Same non-zero group always forwards (ignores distance cutoff).
/// - Sender in a non-Open group (`Normal` = 0, `Isolated` = 2) is not heard by outsiders.
/// - Viewer in an `Isolated` group (2) does not hear outsiders.
/// - Otherwise fall back to conservative proximity check.
fn should_forward_audio(
    sender_group_id: u32,
    sender_group_type: u8,
    viewer_group_id: u32,
    viewer_group_type: u8,
    sender_radius_override_mm: u32,
    vis: Option<&VisibilityEntry>,
) -> bool {
    if sender_radius_override_mm == u32::MAX {
        return true;
    }
    if sender_group_id != 0 && sender_group_id == viewer_group_id {
        return true;
    }
    if sender_group_id != 0 && sender_group_type != 1 {
        return false;
    }
    if viewer_group_id != 0 && viewer_group_type == 2 {
        return false;
    }
    audio_within_range(vis, sender_radius_override_mm)
}

/// Whether audio from a sender should be forwarded to a viewer given the
/// viewer's last visibility report for that sender. Conservative by design:
/// unknown distance data always forwards, so filtering can never silence
/// audio a client would actually play (client volume is 0 beyond its cutoff).
fn audio_within_range(vis: Option<&VisibilityEntry>, radius_override_mm: u32) -> bool {
    match vis {
        Some(vis) => {
            if vis.max_audio_dist_mm == 0 {
                return true;
            }
            let effective_cutoff = vis.max_audio_dist_mm.max(radius_override_mm);
            vis.distance_mm <= effective_cutoff.saturating_mul(11) / 10
        }
        None => true,
    }
}

/// Computes the effective spatial layer for a sender->viewer pair, combining
/// Active Speaker Video Boost (LOW -> MID when speaking and uncongested) and
/// congestion-aware pause of distant non-speaking video.
fn effective_video_layer(
    base_sl: SpatialLayer,
    congestion_level: u8,
    screen_px: u16,
    mid_px: u16,
    is_active_speaker: bool,
) -> Option<SpatialLayer> {
    if congestion_level >= 3 && !is_active_speaker && screen_px < mid_px {
        return None;
    }
    if congestion_level == 0 && is_active_speaker && base_sl == SpatialLayer::Low {
        return Some(SpatialLayer::Mid);
    }
    Some(base_sl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use atom_protocol::MediaCipher;

    fn entry(distance_mm: u32, max_audio_dist_mm: u32) -> VisibilityEntry {
        VisibilityEntry {
            player_id: 1,
            screen_px: 10,
            occlusion: 0,
            flags: 0,
            distance_mm,
            max_audio_dist_mm,
        }
    }

    #[test]
    fn audio_distance_filter_is_conservative() {
        assert!(audio_within_range(None, 0), "no report -> forward");
        assert!(audio_within_range(Some(&entry(999_000, 0)), 0), "no cutoff -> forward");
        assert!(audio_within_range(Some(&entry(0, 80_000)), 0), "unknown distance -> forward");
        assert!(audio_within_range(Some(&entry(80_000, 80_000)), 0), "at cutoff -> forward");
        assert!(audio_within_range(Some(&entry(88_000, 80_000)), 0), "within 10% margin -> forward");
        assert!(!audio_within_range(Some(&entry(88_001, 80_000)), 0), "beyond margin -> skip");
        assert!(audio_within_range(Some(&entry(200_000, 80_000)), 200_000), "zone override -> forward");
    }

    #[test]
    fn active_speaker_boost_and_congestion_pause() {
        assert_eq!(
            effective_video_layer(SpatialLayer::Low, 0, 32, 56, true),
            Some(SpatialLayer::Mid)
        );
        assert_eq!(
            effective_video_layer(SpatialLayer::Low, 0, 32, 56, false),
            Some(SpatialLayer::Low)
        );
        assert_eq!(
            effective_video_layer(SpatialLayer::Low, 3, 32, 56, false),
            None
        );
        assert_eq!(
            effective_video_layer(SpatialLayer::Low, 3, 32, 56, true),
            Some(SpatialLayer::Low)
        );
        assert_eq!(
            effective_video_layer(SpatialLayer::Mid, 3, 80, 56, false),
            Some(SpatialLayer::Mid)
        );
    }

    #[tokio::test]
    async fn rotate_peer_key_accepts_both_epochs() {
        let sfu = SfuServer::bind(SfuConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            ..SfuConfig::default()
        })
        .await
        .unwrap();
        let k1 = [1u8; 32];
        let k2 = [2u8; 32];
        sfu.register_peer(7, k1, 1, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        sfu.rotate_peer_key(7, k2, 2);

        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::KeepAlive,
            flags: 0,
            sender_id: 7,
            seq: 1,
            media_meta: MediaMeta::Raw(0),
        };
        let p_old = PacketEnvelope::seal(&MediaCipher::new(&k1, 1), Direction::ClientToServer, &hdr, 1, b"old").unwrap();
        let p_new = PacketEnvelope::seal(&MediaCipher::new(&k2, 2), Direction::ClientToServer, &hdr, 2, b"new").unwrap();

        let peers = sfu.inner.peers.read();
        let peer = peers.get(&7).unwrap();
        assert_eq!(
            PacketEnvelope::open_rotating(&peer.control_cipher, Direction::ClientToServer, &p_old).unwrap().2,
            b"old"
        );
        assert_eq!(
            PacketEnvelope::open_rotating(&peer.control_cipher, Direction::ClientToServer, &p_new).unwrap().2,
            b"new"
        );
    }

    #[tokio::test]
    async fn update_limits_shapes_player_and_server_video() {
        let sfu = SfuServer::bind(SfuConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            max_player_bitrate_kbps: 100,
            max_server_bitrate_mbps: 1,
            ..SfuConfig::default()
        })
        .await
        .unwrap();
        sfu.register_peer(1, [3u8; 32], 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        sfu.update_limits(8, 250, 10);
        assert_eq!(
            sfu.inner.max_speakers_per_viewer.load(std::sync::atomic::Ordering::Relaxed),
            8
        );
        assert_eq!(
            sfu.inner.max_player_bitrate_kbps.load(std::sync::atomic::Ordering::Relaxed),
            250
        );
        assert!(sfu.inner.server_video_limiter.lock().is_some());

        sfu.update_limits(8, 0, 0);
        assert!(sfu.inner.server_video_limiter.lock().is_none());
    }

    #[tokio::test]
    async fn muted_peer_audio_is_dropped_until_unmuted() {
        let sfu = SfuServer::bind(SfuConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            ..SfuConfig::default()
        })
        .await
        .unwrap();
        sfu.register_peer(1, [1u8; 32], 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        sfu.register_peer(2, [2u8; 32], 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        let src1: SocketAddr = "127.0.0.1:40001".parse().unwrap();
        let src2: SocketAddr = "127.0.0.1:40002".parse().unwrap();
        {
            let mut peers = sfu.inner.peers.write();
            peers.get_mut(&1).unwrap().addr = Some(src1);
            peers.get_mut(&2).unwrap().addr = Some(src2);
        }

        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::Audio,
            flags: 0,
            sender_id: 1,
            seq: 1,
            media_meta: MediaMeta::Raw(0),
        };
        let raw = hdr.encode();

        sfu.set_peer_muted(1, true);
        sfu.handle_audio(hdr, &raw, src1).await;
        assert!(sfu.inner.peers.read().get(&2).unwrap().pending_audio.lock().is_empty());

        sfu.set_peer_muted(1, false);
        sfu.handle_audio(hdr, &raw, src1).await;
        assert_eq!(sfu.inner.peers.read().get(&2).unwrap().pending_audio.lock().len(), 1);
    }

    #[test]
    fn group_audio_routing_matches_svc_rules() {
        let far = Some(entry(200_000, 80_000));
        let near = Some(entry(10_000, 80_000));

        // Same group bypasses distance cutoff for all group types.
        assert!(should_forward_audio(1, 0, 1, 0, 0, far.as_ref()));
        assert!(should_forward_audio(1, 1, 1, 1, 0, far.as_ref()));
        assert!(should_forward_audio(1, 2, 1, 2, 0, far.as_ref()));

        // Normal (0): outsiders cannot hear group member; group member hears nearby outsiders.
        assert!(!should_forward_audio(1, 0, 0, 0, 0, near.as_ref()));
        assert!(should_forward_audio(0, 0, 1, 0, 0, near.as_ref()));
        assert!(!should_forward_audio(0, 0, 1, 0, 0, far.as_ref()));

        // Open (1): proximity works in both directions with outsiders.
        assert!(should_forward_audio(1, 1, 0, 0, 0, near.as_ref()));
        assert!(should_forward_audio(0, 0, 1, 1, 0, near.as_ref()));
        assert!(!should_forward_audio(1, 1, 0, 0, 0, far.as_ref()));

        // Isolated (2): blocks both directions with outsiders.
        assert!(!should_forward_audio(1, 2, 0, 0, 0, near.as_ref()));
        assert!(!should_forward_audio(0, 0, 1, 2, 0, near.as_ref()));
        assert!(!should_forward_audio(2, 1, 1, 2, 0, near.as_ref()));

        // Broadcast (u32::MAX) bypasses distance and group isolation.
        assert!(should_forward_audio(1, 2, 0, 0, u32::MAX, far.as_ref()));
        assert!(should_forward_audio(0, 0, 2, 2, u32::MAX, far.as_ref()));
        // Zone radius override (200m) forwards beyond default 80m client cutoff.
        assert!(should_forward_audio(0, 0, 0, 0, 200_000, far.as_ref()));
    }

    #[tokio::test]
    async fn sfu_set_peer_group_routes_and_isolates_audio() {
        let sfu = SfuServer::bind(SfuConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            ..SfuConfig::default()
        })
        .await
        .unwrap();
        sfu.register_peer(1, [1u8; 32], 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        sfu.register_peer(2, [2u8; 32], 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        sfu.register_peer(3, [3u8; 32], 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        let src1: SocketAddr = "127.0.0.1:41001".parse().unwrap();
        let src2: SocketAddr = "127.0.0.1:41002".parse().unwrap();
        let src3: SocketAddr = "127.0.0.1:41003".parse().unwrap();
        {
            let mut peers = sfu.inner.peers.write();
            peers.get_mut(&1).unwrap().addr = Some(src1);
            peers.get_mut(&2).unwrap().addr = Some(src2);
            peers.get_mut(&3).unwrap().addr = Some(src3);
            // Peer 2 is far beyond audio cutoff from peer 1.
            peers.get_mut(&2).unwrap().visibility.insert(1, entry(200_000, 80_000));
            // Peer 3 is near peer 1.
            peers.get_mut(&3).unwrap().visibility.insert(1, entry(5_000, 80_000));
            peers.get_mut(&1).unwrap().visibility.insert(3, entry(5_000, 80_000));
        }

        // Put peers 1 & 2 in Isolated group 42; peer 3 is an outsider.
        sfu.set_peer_group(1, 42, 2);
        sfu.set_peer_group(2, 42, 2);

        let hdr1 = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::Audio,
            flags: 0,
            sender_id: 1,
            seq: 1,
            media_meta: MediaMeta::Raw(0),
        };
        let raw1 = hdr1.encode();
        sfu.handle_audio(hdr1, &raw1, src1).await;
        assert_eq!(sfu.inner.peers.read().get(&2).unwrap().pending_audio.lock().len(), 1);
        assert!(sfu.inner.peers.read().get(&3).unwrap().pending_audio.lock().is_empty());

        // Outsider 3 audio must be dropped for isolated member 1.
        let hdr3 = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::Audio,
            flags: 0,
            sender_id: 3,
            seq: 1,
            media_meta: MediaMeta::Raw(0),
        };
        let raw3 = hdr3.encode();
        sfu.handle_audio(hdr3, &raw3, src3).await;
        assert!(sfu.inner.peers.read().get(&1).unwrap().pending_audio.lock().is_empty());
    }

    #[tokio::test]
    async fn svc_bridge_two_way_audio_on_same_sfu_port() {
        let sfu = SfuServer::bind(SfuConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            ..SfuConfig::default()
        })
        .await
        .unwrap();
        let sfu_addr = sfu.local_addr().unwrap();

        let atom_uuid = [0xA1u8; 16];
        let atom_media = [0x11u8; 32];
        let atom_ctrl = [0x12u8; 32];
        sfu.register_peer(1, atom_ctrl, 0, CodecCaps(CodecCaps::UNIVERSAL_BASELINE));
        sfu.set_peer_media_key(1, atom_uuid, atom_media, 0);

        let svc_uuid = [0xB2u8; 16];
        let svc_secret = [0x22u8; 16];
        let svc_media = [0x33u8; 32];
        sfu.register_svc_peer(2, svc_uuid, svc_secret, svc_media, 0);

        let atom_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        atom_sock.connect(sfu_addr).await.unwrap();
        let svc_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        svc_sock.connect(sfu_addr).await.unwrap();

        let bg = sfu.clone();
        let task = tokio::spawn(async move { bg.run().await });

        // Bind Atom peer address via KeepAlive
        let ka_hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::KeepAlive,
            flags: 0,
            sender_id: 1,
            seq: 1,
            media_meta: MediaMeta::Raw(0),
        };
        let ka_pkt = PacketEnvelope::seal(
            &MediaCipher::new(&atom_ctrl, 0),
            Direction::ClientToServer,
            &ka_hdr,
            1,
            b"",
        )
        .unwrap();
        atom_sock.send(&ka_pkt).await.unwrap();

        // Authenticate SVC peer on the SAME UDP port
        use aes_gcm::aead::KeyInit;
        let svc_cipher = aes_gcm::Aes128Gcm::new(&aes_gcm::Key::<aes_gcm::Aes128Gcm>::from(svc_secret));
        let seal_svc_c2s = |plain: &[u8], ctr: u8| -> Vec<u8> {
            use aes_gcm::aead::Aead;
            let iv = [ctr; 12];
            let ct = svc_cipher.encrypt(&aes_gcm::Nonce::from(iv), plain).unwrap();
            let mut out = vec![crate::svc_bridge::SVC_MAGIC];
            out.extend_from_slice(&svc_uuid);
            out.push((12 + ct.len()) as u8);
            out.extend_from_slice(&iv);
            out.extend_from_slice(&ct);
            out
        };
        // Test BOTH real SVC 2.6.28 33-byte AuthenticatePacket `[5 | uuid | secret]`
        // and compat >= 19 empty-body AuthenticatePacket `[5]`.
        let mut auth_v26 = vec![crate::svc_bridge::SVC_PKT_AUTHENTICATE];
        auth_v26.extend_from_slice(&svc_uuid);
        auth_v26.extend_from_slice(&svc_secret);
        svc_sock.send(&seal_svc_c2s(&auth_v26, 1)).await.unwrap();
        let mut buf = [0u8; 2048];
        use aes_gcm::aead::Aead;
        let auth_pt_v26 = loop {
            let n = tokio::time::timeout(Duration::from_secs(2), svc_sock.recv(&mut buf))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(buf[0], crate::svc_bridge::SVC_MAGIC);
            let enc_len = buf[1] as usize;
            let iv: [u8; 12] = buf[2..14].try_into().unwrap();
            let pt = svc_cipher
                .decrypt(&aes_gcm::Nonce::from(iv), &buf[14..2 + enc_len])
                .unwrap();
            if pt.first() == Some(&crate::svc_bridge::SVC_PKT_AUTHENTICATE_ACK) {
                break pt;
            }
            let _ = n;
        };
        assert_eq!(auth_pt_v26, vec![crate::svc_bridge::SVC_PKT_AUTHENTICATE_ACK]);

        let auth = vec![crate::svc_bridge::SVC_PKT_AUTHENTICATE];
        svc_sock.send(&seal_svc_c2s(&auth, 2)).await.unwrap();
        let auth_pt = loop {
            let n = tokio::time::timeout(Duration::from_secs(2), svc_sock.recv(&mut buf))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(buf[0], crate::svc_bridge::SVC_MAGIC);
            let enc_len = buf[1] as usize;
            let iv: [u8; 12] = buf[2..14].try_into().unwrap();
            let pt = svc_cipher
                .decrypt(&aes_gcm::Nonce::from(iv), &buf[14..2 + enc_len])
                .unwrap();
            if pt.first() == Some(&crate::svc_bridge::SVC_PKT_AUTHENTICATE_ACK) {
                break pt;
            }
            let _ = n;
        };
        assert_eq!(auth_pt, vec![crate::svc_bridge::SVC_PKT_AUTHENTICATE_ACK]);

        // Verify range + dimension gating helper
        assert!(within_bridge_range(Some((0, 0, 0)), 1, Some((47_000, 0, 0)), 1, 48.0));
        assert!(!within_bridge_range(Some((0, 0, 0)), 1, Some((49_000, 0, 0)), 1, 48.0));
        assert!(!within_bridge_range(Some((0, 0, 0)), 1, Some((0, 0, 0)), 2, 48.0));
        sfu.update_peer_position_dim(1, 0, 0, 0, 1);
        sfu.update_peer_position_dim(2, 10_000, 0, 0, 1);

        // 1) SVC -> Atom: Mic packet arrives sealed as Atom Audio
        let opus_from_svc = b"hello-from-svc";
        let mut mic = vec![crate::svc_bridge::SVC_PKT_MIC, opus_from_svc.len() as u8];
        mic.extend_from_slice(opus_from_svc);
        mic.extend_from_slice(&1i64.to_be_bytes());
        mic.push(0);
        svc_sock.send(&seal_svc_c2s(&mic, 2)).await.unwrap();

        let pt = loop {
            let n = tokio::time::timeout(Duration::from_secs(2), atom_sock.recv(&mut buf))
                .await
                .unwrap()
                .unwrap();
            if let Ok((_, PacketType::Audio)) = PacketHeader::peek_packet_type(&buf[..n]) {
                let (_, _, pt) = PacketEnvelope::open(
                    &MediaCipher::new(&svc_media, 0),
                    Direction::Media,
                    &buf[..n],
                )
                .unwrap();
                break pt;
            }
        };
        assert_eq!(pt, opus_from_svc);

        // 2) Atom -> SVC: Atom Audio arrives encrypted as SVC PlayerSound
        let opus_from_atom = b"hello-from-atom";
        let ahdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::Audio,
            flags: 0,
            sender_id: 1,
            seq: 1,
            media_meta: MediaMeta::Audio(atom_protocol::AudioMeta {
                codec: 0,
                mode: atom_protocol::AudioMode::Normal,
                vad_active: true,
                timestamp_delta: 20,
            }),
        };
        let apkt = PacketEnvelope::seal(
            &MediaCipher::new(&atom_media, 0),
            Direction::Media,
            &ahdr,
            2,
            opus_from_atom,
        )
        .unwrap();
        atom_sock.send(&apkt).await.unwrap();

        let pt = loop {
            let n = tokio::time::timeout(Duration::from_secs(2), svc_sock.recv(&mut buf))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(buf[0], crate::svc_bridge::SVC_MAGIC);
            let enc_len = buf[1] as usize;
            let iv: [u8; 12] = buf[2..14].try_into().unwrap();
            let pt = svc_cipher
                .decrypt(&aes_gcm::Nonce::from(iv), &buf[14..2 + enc_len])
                .unwrap();
            if pt.first() == Some(&crate::svc_bridge::SVC_PKT_PLAYER_SOUND) {
                break pt;
            }
            let _ = n;
        };
        assert_eq!(pt[0], crate::svc_bridge::SVC_PKT_PLAYER_SOUND);
        assert_eq!(&pt[17..33], &atom_uuid);
        let olen = pt[33] as usize;
        assert_eq!(&pt[34..34 + olen], opus_from_atom);

        sfu.shutdown();
        let _ = task.await;
    }

    #[tokio::test]
    async fn svc_bridge_group_sound_and_isolation() {
        let sfu = SfuServer::bind(SfuConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            coalesce_interval: Duration::from_millis(10),
            ..Default::default()
        })
        .await
        .unwrap();
        let sfu_addr = sfu.local_addr().unwrap();

        let atom_uuid = [0x10u8; 16];
        let atom_media = [0x20u8; 32];
        let atom_ctrl = [0x21u8; 32];
        let svc_uuid = [0x30u8; 16];
        let svc_secret = [0x40u8; 16];
        let svc_media = [0x41u8; 32];

        sfu.register_peer(1, atom_ctrl, 0, CodecCaps::default());
        sfu.set_peer_media_key(1, atom_uuid, atom_media, 0);
        sfu.register_svc_peer(2, svc_uuid, svc_secret, svc_media, 0);
        // Put them in different dimensions & >100m apart, but SAME group 7 (Isolated = 2)
        sfu.update_peer_position_dim(1, 0, 0, 0, 1);
        sfu.update_peer_position_dim(2, 200_000, 0, 0, 2);
        sfu.set_peer_group(1, 7, 2);
        sfu.set_peer_group(2, 7, 2);

        assert_eq!(bridge_group_decision(7, 2, 7, 2), BridgeRoute::Group);
        assert_eq!(bridge_group_decision(7, 0, 0, 0), BridgeRoute::Block);
        assert_eq!(bridge_group_decision(0, 0, 7, 2), BridgeRoute::Block);
        assert_eq!(bridge_group_decision(7, 1, 0, 0), BridgeRoute::Proximity);

        let atom_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        atom_sock.connect(sfu_addr).await.unwrap();
        let svc_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        svc_sock.connect(sfu_addr).await.unwrap();

        let bg = sfu.clone();
        let task = tokio::spawn(async move { bg.run().await });

        let ka_hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::KeepAlive,
            flags: 0,
            sender_id: 1,
            seq: 1,
            media_meta: MediaMeta::Raw(0),
        };
        let ka_pkt = PacketEnvelope::seal(
            &MediaCipher::new(&atom_ctrl, 0),
            Direction::ClientToServer,
            &ka_hdr,
            1,
            b"",
        )
        .unwrap();
        atom_sock.send(&ka_pkt).await.unwrap();

        use aes_gcm::aead::{Aead, KeyInit};
        let svc_cipher = aes_gcm::Aes128Gcm::new(&aes_gcm::Key::<aes_gcm::Aes128Gcm>::from(svc_secret));
        let seal_svc = |plain: &[u8], ctr: u8| -> Vec<u8> {
            let iv = [ctr; 12];
            let ct = svc_cipher.encrypt(&aes_gcm::Nonce::from(iv), plain).unwrap();
            let mut out = vec![crate::svc_bridge::SVC_MAGIC];
            out.extend_from_slice(&svc_uuid);
            out.push((12 + ct.len()) as u8);
            out.extend_from_slice(&iv);
            out.extend_from_slice(&ct);
            out
        };
        svc_sock
            .send(&seal_svc(&[crate::svc_bridge::SVC_PKT_AUTHENTICATE], 1))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;

        let opus = b"group-audio-ok";
        let ahdr = PacketHeader {
            version: PROTOCOL_VERSION,
            packet_type: PacketType::Audio,
            flags: 0,
            sender_id: 1,
            seq: 2,
            media_meta: MediaMeta::Audio(atom_protocol::AudioMeta {
                codec: 0,
                mode: atom_protocol::AudioMode::Normal,
                vad_active: true,
                timestamp_delta: 20,
            }),
        };
        let apkt = PacketEnvelope::seal(
            &MediaCipher::new(&atom_media, 0),
            Direction::Media,
            &ahdr,
            2,
            opus,
        )
        .unwrap();
        atom_sock.send(&apkt).await.unwrap();

        let mut buf = [0u8; 2048];
        let pt = loop {
            let _ = tokio::time::timeout(Duration::from_secs(2), svc_sock.recv(&mut buf))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(buf[0], crate::svc_bridge::SVC_MAGIC);
            let enc_len = buf[1] as usize;
            let iv: [u8; 12] = buf[2..14].try_into().unwrap();
            let pt = svc_cipher
                .decrypt(&aes_gcm::Nonce::from(iv), &buf[14..2 + enc_len])
                .unwrap();
            if pt.first() == Some(&crate::svc_bridge::SVC_PKT_GROUP_SOUND) {
                break pt;
            }
        };
        assert_eq!(&pt[17..33], &atom_uuid);
        let olen = pt[33] as usize;
        assert_eq!(&pt[34..34 + olen], opus);

        sfu.shutdown();
        let _ = task.await;
    }
}
