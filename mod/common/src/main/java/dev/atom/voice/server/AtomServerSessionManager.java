package dev.atom.voice.server;

import dev.atom.voice.AtomClientCore;
import dev.atom.voice.api.AtomApi;
import dev.atom.voice.api.AtomEventListener;
import dev.atom.voice.api.AtomPermissionProvider;
import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.server.AtomWireCodec.GroupEntry;
import dev.atom.voice.server.AtomWireCodec.GroupSync;
import dev.atom.voice.server.AtomWireCodec.PeerKey;
import dev.atom.voice.server.AtomWireCodec.SessionInit;

import java.lang.foreign.MemorySegment;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Shared loader-agnostic server session manager for Fabric, NeoForge, Paper/Purpur, and Velocity.
 * Owns the embedded Rust SFU lifecycle, 0-RTT key exchange, and authoritative voice groups.
 */
public final class AtomServerSessionManager {
    private static final SecureRandom RNG = new SecureRandom();

    private record PeerSession(int senderId, UUID uuid, String name, byte[] mediaKey, byte[] controlKey, int codecCaps) {}

    private static final class ServerGroup {
        final String id;
        final int numericId;
        final String name;
        final String password;
        final short type;
        final List<UUID> members = new ArrayList<>();

        ServerGroup(String id, int numericId, String name, String password, short type) {
            this.id = id;
            this.numericId = numericId;
            this.name = name;
            this.password = password;
            this.type = type;
        }
    }

    public record HelloResult(
            SessionInit sessionInit,
            List<PeerKey> existingPeersForJoiner,
            PeerKey announceNewToOthers,
            GroupSync groupsForJoiner
    ) {}

    private final AtomServerConfig config = new AtomServerConfig();
    private final Map<UUID, PeerSession> sessions = new ConcurrentHashMap<>();
    private final Map<String, ServerGroup> groups = new ConcurrentHashMap<>();
    private final Map<UUID, String> playerGroup = new ConcurrentHashMap<>();
    private final java.util.Set<UUID> mutedPlayers = ConcurrentHashMap.newKeySet();
    private final java.util.Set<UUID> svcPeers = ConcurrentHashMap.newKeySet();
    private final java.util.Set<UUID> broadcastingPlayers = ConcurrentHashMap.newKeySet();
    private final Map<String, BroadcastZone> broadcastZones = new ConcurrentHashMap<>();
    private final Map<String, WorldScreen> worldScreens = new ConcurrentHashMap<>();
    private final Map<String, String> volumeCategories = new ConcurrentHashMap<>();
    private final Map<UUID, Long> pendingVoiceCheck = new ConcurrentHashMap<>();
    private final AtomicInteger nextSenderId = new AtomicInteger(1);
    private final AtomicInteger nextGroupNumericId = new AtomicInteger(1);
    private final AtomicInteger nextScreenId = new AtomicInteger(1);
    private volatile long lastKeyRotationMs = System.currentTimeMillis();
    private int keyEpoch = 0;

    public record BroadcastZone(String name, double x, double y, double z, double radiusBlocks) {}
    public record WorldScreen(int screenId, String name, double x, double y, double z, float width, float height, float yaw) {}

    private volatile AtomNative nativeApi;
    private volatile MemorySegment sfuHandle = MemorySegment.NULL;
    private volatile MemorySegment rustSessionMgr = MemorySegment.NULL;
    private final Map<UUID, Integer> rustPeerIds = new ConcurrentHashMap<>();
    private volatile int sfuPort = 0;
    private volatile Path configFile;

    public AtomServerSessionManager() {
        bindServerApi();
    }

    private void bindServerApi() {
        dev.atom.voice.api.AtomVoiceServerApi.bindProvider(new dev.atom.voice.api.AtomVoiceServerApi.Provider() {
            @Override
            public boolean isPlayerConnected(UUID playerUuid) {
                return isConnected(playerUuid);
            }

            @Override
            public boolean isPlayerMuted(UUID playerUuid) {
                return isMuted(playerUuid);
            }

            @Override
            public boolean isPlayerBroadcasting(UUID playerUuid) {
                return isBroadcasting(playerUuid);
            }

            @Override
            public String getPlayerGroup(UUID playerUuid) {
                String g = activeGroupNameFor(playerUuid);
                return g == null ? "" : g;
            }

            @Override
            public int getConnectedCount() {
                return sessions.size();
            }

            @Override
            public void setPlayerMuted(UUID playerUuid, boolean muted) {
                if (muted) {
                    mutedPlayers.add(playerUuid);
                } else {
                    mutedPlayers.remove(playerUuid);
                }
                PeerSession ps = sessions.get(playerUuid);
                AtomNative api = nativeApi;
                MemorySegment h = sfuHandle;
                if (ps != null && api != null && !h.equals(MemorySegment.NULL)) {
                    try {
                        api.sfuSetPeerMuted(h, ps.senderId(), muted);
                    } catch (Throwable ignored) {}
                }
            }

            @Override
            public boolean registerVolumeCategory(String id, String name, String description) {
                if (id == null || id.isBlank()) return false;
                volumeCategories.put(id.trim(), name == null || name.isBlank() ? id.trim() : name.trim());
                return true;
            }

            @Override
            public boolean unregisterVolumeCategory(String id) {
                return id != null && volumeCategories.remove(id.trim()) != null;
            }

            @Override
            public Map<String, String> getVolumeCategories() {
                return java.util.Collections.unmodifiableMap(volumeCategories);
            }

            @Override
            public boolean broadcastCustomAudio(String categoryId, String worldId, double x, double y, double z, float radius, byte[] opusFrame) {
                AtomNative api = nativeApi;
                MemorySegment h = sfuHandle;
                if (!isRunning() || api == null || h.equals(MemorySegment.NULL) || opusFrame == null || opusFrame.length == 0) {
                    return false;
                }
                UUID ch = UUID.nameUUIDFromBytes((categoryId == null ? "atom:custom" : categoryId)
                        .getBytes(java.nio.charset.StandardCharsets.UTF_8));
                int dimHash = (worldId == null || worldId.isEmpty()) ? 0 : worldId.hashCode();
                int sent = api.sfuBroadcastCustomAudio(
                        h,
                        uuidToBytes(ch),
                        (int) Math.round(x * 1000.0),
                        (int) Math.round(y * 1000.0),
                        (int) Math.round(z * 1000.0),
                        dimHash,
                        Math.max(1.0f, radius),
                        opusFrame
                );
                return sent >= 0;
            }
        });
    }

    public AtomServerConfig config() {
        return config;
    }

    public int sfuPort() {
        return sfuPort;
    }

    public boolean isRunning() {
        return sfuPort > 0 && nativeApi != null && !sfuHandle.equals(MemorySegment.NULL);
    }

    /** Starts the embedded Rust SFU and loads `config/atom-server.properties`. */
    public boolean start(Path serverDir) {
        this.configFile = serverDir.resolve("config").resolve("atom-server.properties");
        config.load(this.configFile);
        try {
            AtomClientCore core = new AtomClientCore(serverDir);
            core.initServerOrDownload();
            AtomNative api = core.nativeApi();
            if (api == null) {
                System.out.println("[Atom Server] Native module unavailable; SFU disabled.");
                return false;
            }
            api.verifyAbiVersion();
            MemorySegment h = api.sfuStartAddr(config.bindAddress, config.udpPort);
            if (h.equals(MemorySegment.NULL)) {
                h = api.sfuStartAddr(config.bindAddress, 0);
            }
            if (h.equals(MemorySegment.NULL)) {
                System.out.println("[Atom Server] Failed to bind Rust SFU UDP socket.");
                return false;
            }
            this.nativeApi = api;
            this.sfuHandle = h;
            this.sfuPort = api.sfuLocalPort(h);
            try {
                this.rustSessionMgr = api.sessionMgrCreate();
            } catch (Throwable ignored) {
                this.rustSessionMgr = MemorySegment.NULL;
            }
            applySfuLimits();
            System.out.println("[Atom Server] Rust SFU started on UDP port " + this.sfuPort
                    + " (maxSpeakers=" + config.maxSpeakersPerViewer
                    + ", playerCap=" + config.maxPlayerBitrateKbps + "kbps"
                    + ", serverCap=" + config.maxServerBitrateMbps + "Mbps)");
            return true;
        } catch (Throwable t) {
            System.out.println("[Atom Server] SFU init error: " + t.getClass().getSimpleName() + ": " + t.getMessage());
            return false;
        }
    }

    /** Reloads `atom-server.properties` and pushes updated limits into the running Rust SFU. */
    public boolean reloadConfig() {
        if (this.configFile == null) return false;
        config.load(this.configFile);
        applySfuLimits();
        System.out.println("[Atom Server] Reloaded atom-server.properties"
                + " (maxSpeakers=" + config.maxSpeakersPerViewer
                + ", playerCap=" + config.maxPlayerBitrateKbps + "kbps"
                + ", serverCap=" + config.maxServerBitrateMbps + "Mbps)");
        for (AtomEventListener listener : AtomApi.get().listeners()) {
            try { listener.onConfigReloaded(); } catch (Throwable ignored) {}
        }
        return true;
    }

    public boolean hasPermission(UUID uuid, String node, boolean defaultValue) {
        return AtomApi.get().hasPermission(uuid, node, defaultValue);
    }

    public void mutePlayer(UUID uuid) {
        if (uuid == null) return;
        mutedPlayers.add(uuid);
        syncPeerMuteToSfu(uuid, true);
        for (AtomEventListener listener : AtomApi.get().listeners()) {
            try { listener.onPlayerMuteChanged(uuid, true); } catch (Throwable ignored) {}
        }
    }

    public void unmutePlayer(UUID uuid) {
        if (uuid == null) return;
        mutedPlayers.remove(uuid);
        syncPeerMuteToSfu(uuid, false);
        for (AtomEventListener listener : AtomApi.get().listeners()) {
            try { listener.onPlayerMuteChanged(uuid, false); } catch (Throwable ignored) {}
        }
    }

    private void syncPeerMuteToSfu(UUID uuid, boolean muted) {
        PeerSession session = sessions.get(uuid);
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (session != null && api != null && !h.equals(MemorySegment.NULL)) {
            api.sfuSetPeerMuted(h, session.senderId(), muted);
        }
    }

    private void syncPeerGroupToSfu(UUID uuid, int groupNumericId, byte groupType) {
        PeerSession session = sessions.get(uuid);
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (session != null && api != null && !h.equals(MemorySegment.NULL)) {
            api.sfuSetPeerGroup(h, session.senderId(), groupNumericId, groupType);
        }
    }

    public record SvcHelloResult(
            byte[] secret,
            int udpPort,
            String udpHost,
            int maxVoiceDistance,
            boolean allowRecording,
            PeerKey announceToAtomPeers
    ) {}

    public boolean hasSvcPeers() {
        return !svcPeers.isEmpty();
    }

    public record ConnectedPeerInfo(UUID uuid, String name, boolean muted) {}

    /** Snapshot of all currently connected voice peers (Atom + SVC) for `voicechat:states`. */
    public List<ConnectedPeerInfo> connectedPeersSnapshot() {
        List<ConnectedPeerInfo> out = new ArrayList<>(sessions.size());
        for (PeerSession ps : sessions.values()) {
            out.add(new ConnectedPeerInfo(ps.uuid(), ps.name(), isMuted(ps.uuid())));
        }
        return out;
    }

    private static byte[] uuidToBytes(UUID uuid) {
        java.nio.ByteBuffer ub = java.nio.ByteBuffer.allocate(16);
        ub.putLong(uuid.getMostSignificantBits());
        ub.putLong(uuid.getLeastSignificantBits());
        return ub.array();
    }

    public boolean isMuted(UUID uuid) {
        return uuid != null && mutedPlayers.contains(uuid);
    }

    public boolean isConnected(UUID uuid) {
        return uuid != null && sessions.containsKey(uuid);
    }

    public boolean isBroadcasting(UUID uuid) {
        return uuid != null && broadcastingPlayers.contains(uuid);
    }

    public boolean toggleBroadcast(UUID uuid) {
        if (uuid == null) return false;
        String zoneKey = "__broadcast_" + uuid;
        boolean enabled;
        AtomNative api = this.nativeApi;
        MemorySegment rm = this.rustSessionMgr;
        Integer rustId = rustPeerIds.get(uuid);
        if (api != null && !rm.equals(MemorySegment.NULL) && rustId != null) {
            try {
                enabled = api.sessionMgrToggleBroadcast(rm, rustId);
                if (enabled) {
                    broadcastingPlayers.add(uuid);
                    broadcastZones.put(zoneKey, new BroadcastZone(zoneKey, 0.0, 0.0, 0.0, 10_000.0));
                } else {
                    broadcastingPlayers.remove(uuid);
                    broadcastZones.remove(zoneKey);
                }
                syncPeerAudioRadius(uuid, enabled ? -1 : 0);
                return enabled;
            } catch (Throwable ignored) {}
        }
        if (broadcastingPlayers.remove(uuid)) {
            broadcastZones.remove(zoneKey);
            enabled = false;
        } else {
            broadcastingPlayers.add(uuid);
            broadcastZones.put(zoneKey, new BroadcastZone(zoneKey, 0.0, 0.0, 0.0, 10_000.0));
            enabled = true;
        }
        syncPeerAudioRadius(uuid, enabled ? -1 : 0);
        return enabled;
    }

    /** Updates a player's 3D world position and SFU audio radius override based on active `/atom zone` areas. */
    public void updatePlayerPosition(UUID uuid, double x, double y, double z) {
        updatePlayerPosition(uuid, x, y, z, 0);
    }

    /** Updates a player's 3D world position + dimension hash in the SFU and applies `/atom zone` radius overrides. */
    public void updatePlayerPosition(UUID uuid, double x, double y, double z, int dimHash) {
        updatePlayerPosition(uuid, x, y, z, dimHash, false);
    }

    /** Updates a player's 3D world position, dimension hash, and optional Goat Horn megaphone boost (120 m). */
    public void updatePlayerPosition(UUID uuid, double x, double y, double z, int dimHash, boolean megaphoneActive) {
        if (uuid == null) return;
        PeerSession session = sessions.get(uuid);
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (session != null && api != null && !h.equals(MemorySegment.NULL)) {
            try {
                api.sfuUpdatePeerPosition(
                        h,
                        session.senderId(),
                        (int) Math.round(x * 1000.0),
                        (int) Math.round(y * 1000.0),
                        (int) Math.round(z * 1000.0),
                        dimHash
                );
            } catch (Throwable ignored) {}
        }
        if (broadcastingPlayers.contains(uuid)) return;
        double radius = effectiveVoiceRadius(x, y, z);
        if (megaphoneActive) {
            radius = Math.max(radius, 120.0);
        }
        int overrideMm = radius > config.maxVoiceDistance
                ? (int) Math.min(Integer.MAX_VALUE, Math.round(radius * 1000.0))
                : 0;
        syncPeerAudioRadius(uuid, overrideMm);
    }

    /** Returns UUIDs of all non-muted players who transmitted voice within {@code windowMs}. */
    public List<UUID> pollSpeakingPlayers(int windowMs) {
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (api == null || h.equals(MemorySegment.NULL) || sessions.isEmpty()) {
            return List.of();
        }
        int[] ids = api.sfuPollSpeakingPeers(h, windowMs);
        if (ids.length == 0) return List.of();
        List<UUID> result = new ArrayList<>(ids.length);
        for (int sid : ids) {
            for (PeerSession ps : sessions.values()) {
                if (ps.senderId() == sid) {
                    result.add(ps.uuid());
                    break;
                }
            }
        }
        return result;
    }

    private void syncPeerAudioRadius(UUID uuid, int radiusMm) {
        PeerSession session = sessions.get(uuid);
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (session != null && api != null && !h.equals(MemorySegment.NULL)) {
            api.sfuSetPeerAudioRadius(h, session.senderId(), radiusMm);
        }
    }

    public void addZone(String name, double x, double y, double z, double radiusBlocks) {
        if (name == null || name.isBlank()) return;
        double clamped = Math.max(4.0, Math.min(512.0, radiusBlocks));
        broadcastZones.put(name.trim().toLowerCase(), new BroadcastZone(name.trim(), x, y, z, clamped));
    }

    public boolean removeZone(String name) {
        if (name == null) return false;
        return broadcastZones.remove(name.trim().toLowerCase()) != null;
    }

    public List<BroadcastZone> listZones() {
        return new ArrayList<>(broadcastZones.values());
    }

    public WorldScreen addWorldScreen(String name, double x, double y, double z, float width, float height, float yaw) {
        if (name == null || name.isBlank()) return null;
        String key = name.trim().toLowerCase(java.util.Locale.ROOT);
        WorldScreen existing = worldScreens.get(key);
        int id = existing != null ? existing.screenId() : nextScreenId.getAndIncrement();
        WorldScreen ws = new WorldScreen(id, name.trim(), x, y, z,
                Math.max(0.5f, Math.min(32.0f, width)),
                Math.max(0.5f, Math.min(32.0f, height)),
                yaw);
        worldScreens.put(key, ws);
        return ws;
    }

    public boolean removeWorldScreen(String name) {
        if (name == null) return false;
        return worldScreens.remove(name.trim().toLowerCase(java.util.Locale.ROOT)) != null;
    }

    public List<WorldScreen> listWorldScreens() {
        return new ArrayList<>(worldScreens.values());
    }

    /** Returns the largest active voice radius covering `(x, y, z)`, falling back to `config.maxVoiceDistance`. */
    public double effectiveVoiceRadius(double x, double y, double z) {
        double best = config.maxVoiceDistance;
        for (BroadcastZone zone : broadcastZones.values()) {
            double dx = x - zone.x();
            double dy = y - zone.y();
            double dz = z - zone.z();
            if (dx * dx + dy * dy + dz * dz <= zone.radiusBlocks() * zone.radiusBlocks()) {
                best = Math.max(best, zone.radiusBlocks());
            }
        }
        return best;
    }

    public int tickKeyRotation() {
        if (config.keyRotationMinutes <= 0 || !isRunning()) return 0;
        long now = System.currentTimeMillis();
        long intervalMs = config.keyRotationMinutes * 60_000L;
        if (now - lastKeyRotationMs < intervalMs) return 0;
        lastKeyRotationMs = now;
        keyEpoch = (keyEpoch + 1) & 0xFF;
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (api == null || h.equals(MemorySegment.NULL)) return 0;
        int rotated = 0;
        byte[] newKey = new byte[32];
        for (PeerSession session : sessions.values()) {
            RNG.nextBytes(newKey);
            if (api.sfuRotatePeerKey(h, session.senderId(), newKey, (byte) keyEpoch) == AtomNative.STATUS_OK) {
                rotated++;
            }
        }
        return rotated;
    }

    public String statusSummary() {
        return String.format(
                "[Atom] SFU=%s port=%d | peers=%d | groups=%d | muted=%d | broadcast=%d | zones=%d | screens=%d | sculk=%s | caps=%dkbps/player, %dMbps/server",
                isRunning() ? "UP" : "DOWN",
                sfuPort,
                sessions.size(),
                groups.size(),
                mutedPlayers.size(),
                broadcastingPlayers.size(),
                broadcastZones.size(),
                worldScreens.size(),
                config.sculkActivation ? "ON" : "OFF",
                config.maxPlayerBitrateKbps,
                config.maxServerBitrateMbps
        );
    }

    private void applySfuLimits() {
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        if (api != null && !h.equals(MemorySegment.NULL)) {
            api.sfuSetLimits(h, config.maxSpeakersPerViewer, config.maxPlayerBitrateKbps, config.maxServerBitrateMbps);
        }
    }

    /** Stops the embedded Rust SFU and clears all active sessions and groups. */
    public void stop() {
        sessions.clear();
        svcPeers.clear();
        groups.clear();
        playerGroup.clear();
        broadcastingPlayers.clear();
        rustPeerIds.clear();
        AtomNative api = this.nativeApi;
        MemorySegment h = this.sfuHandle;
        MemorySegment rm = this.rustSessionMgr;
        this.sfuHandle = MemorySegment.NULL;
        this.rustSessionMgr = MemorySegment.NULL;
        this.sfuPort = 0;
        if (api != null && !rm.equals(MemorySegment.NULL)) {
            try { api.sessionMgrDestroy(rm); } catch (Throwable ignored) {}
        }
        if (api != null && !h.equals(MemorySegment.NULL)) {
            try {
                api.sfuStop(h);
                System.out.println("[Atom Server] Rust SFU stopped.");
            } catch (Throwable ignored) {}
        }
    }

    public void onPlayerJoin(UUID uuid) {
        if (uuid != null && config.requireVoiceMod) {
            pendingVoiceCheck.put(uuid, System.currentTimeMillis());
        }
    }

    public List<UUID> drainUnverifiedPlayers(long graceMs) {
        if (!config.requireVoiceMod || pendingVoiceCheck.isEmpty()) {
            return List.of();
        }
        long now = System.currentTimeMillis();
        List<UUID> kick = new ArrayList<>();
        for (Map.Entry<UUID, Long> e : pendingVoiceCheck.entrySet()) {
            UUID id = e.getKey();
            if (sessions.containsKey(id)) {
                pendingVoiceCheck.remove(id);
            } else if (now - e.getValue() >= graceMs) {
                pendingVoiceCheck.remove(id);
                kick.add(id);
            }
        }
        return kick;
    }

    public String activeGroupNameFor(UUID uuid) {
        if (uuid == null) return null;
        String gid = playerGroup.get(uuid);
        if (gid == null) return null;
        ServerGroup g = groups.get(gid);
        return g == null ? null : g.name;
    }

    /** Deterministic SVC-compatible UUID for an Atom group ID. */
    public static UUID svcGroupUuid(String atomGroupId) {
        return UUID.nameUUIDFromBytes(("atom-group:" + atomGroupId).getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }

    /** Returns the deterministic SVC UUID of the player's active group, or {@code null}. */
    public UUID activeSvcGroupUuidFor(UUID uuid) {
        if (uuid == null) return null;
        String gid = playerGroup.get(uuid);
        if (gid == null || gid.isEmpty()) return null;
        return svcGroupUuid(gid);
    }

    /** Resolves an SVC group UUID back to its Atom group ID, or {@code null} if unknown. */
    public String atomGroupIdForSvcUuid(UUID svcId) {
        if (svcId == null) return null;
        for (ServerGroup g : groups.values()) {
            if (svcGroupUuid(g.id).equals(svcId)) {
                return g.id;
            }
        }
        return null;
    }

    /** Handles a player handshake (`ClientHello`). Returns `null` if SFU is not running. */
    public HelloResult onClientHello(UUID uuid, String name, int protocolVersion, int codecCaps) {
        pendingVoiceCheck.remove(uuid);
        if (isRunning()) {
            // Register peer inside native Rust SFU when active
        }
        int senderId = (nextSenderId.getAndIncrement() & 0xFFFF);
        if (senderId == 0) senderId = nextSenderId.getAndIncrement() & 0xFFFF;

        byte[] mediaKey = new byte[32];
        byte[] controlKey = new byte[32];
        RNG.nextBytes(mediaKey);
        RNG.nextBytes(controlKey);

        PeerSession session = new PeerSession(senderId, uuid, name, mediaKey, controlKey, codecCaps);
        sessions.put(uuid, session);

        AtomNative api = this.nativeApi;
        MemorySegment sfu = this.sfuHandle;
        MemorySegment rm = this.rustSessionMgr;
        if (api != null && !rm.equals(MemorySegment.NULL)) {
            try {
                java.nio.ByteBuffer ub = java.nio.ByteBuffer.allocate(16);
                ub.putLong(uuid.getMostSignificantBits());
                ub.putLong(uuid.getLeastSignificantBits());
                int rsid = api.sessionMgrJoin(rm, ub.array(), name);
                if (rsid > 0) rustPeerIds.put(uuid, rsid);
            } catch (Throwable ignored) {}
        }
        if (api != null && !sfu.equals(MemorySegment.NULL)) {
            try {
                api.sfuRegisterPeer(sfu, senderId, controlKey, codecCaps);
                api.sfuSetPeerMediaKey(sfu, senderId, uuidToBytes(uuid), mediaKey, (byte) 0);
                if (isMuted(uuid)) {
                    api.sfuSetPeerMuted(sfu, senderId, true);
                }
            } catch (Throwable t) {
                System.out.println("[Atom Server] sfuRegisterPeer failed: " + t.getMessage());
                sessions.remove(uuid);
                return null;
            }
        }
        if (config.logConnections) {
            System.out.println("[Atom Server] Player connected: " + name + " (senderId=" + senderId + ")");
        }

        SessionInit init = new SessionInit(
                config.udpHost, sfuPort, senderId, mediaKey, controlKey, (byte) 0,
                config.maxVoiceDistance, config.whisperDistance, config.allowWhisper,
                config.allowVideo, config.maxVideoDistance, config.maxVideoFps
        );
        List<PeerKey> existing = new ArrayList<>();
        for (PeerSession other : sessions.values()) {
            if (other.uuid().equals(uuid)) continue;
            existing.add(new PeerKey(other.senderId(), other.uuid(), other.name(), other.mediaKey(), (byte) 0, false));
        }
        PeerKey announce = new PeerKey(senderId, uuid, name, mediaKey, (byte) 0, false);
        dev.atom.voice.api.AtomVoiceServerApi.notifyConnected(uuid);
        return new HelloResult(init, existing, announce, groupSyncFor(uuid));
    }

    /**
     * Registers a Simple Voice Chat (SVC 2.6.x) client on the Atom SFU UDP port for
     * zero-transcode two-way Opus voice bridging alongside Atom Voice & Video clients.
     */
    public SvcHelloResult onSvcRequestSecret(UUID uuid, String name, int compatVersion) {
        if (!isRunning()) return null;
        pendingVoiceCheck.remove(uuid);
        int senderId = (nextSenderId.getAndIncrement() & 0xFFFF);
        if (senderId == 0) senderId = nextSenderId.getAndIncrement() & 0xFFFF;

        byte[] secret = new byte[16];
        byte[] mediaKey = new byte[32];
        byte[] controlKey = new byte[32];
        RNG.nextBytes(secret);
        RNG.nextBytes(mediaKey);
        RNG.nextBytes(controlKey);

        PeerSession session = new PeerSession(senderId, uuid, name, mediaKey, controlKey, 0);
        sessions.put(uuid, session);
        svcPeers.add(uuid);

        AtomNative api = this.nativeApi;
        MemorySegment sfu = this.sfuHandle;
        if (api != null && !sfu.equals(MemorySegment.NULL)) {
            try {
                api.sfuRegisterSvcPeer(sfu, senderId, uuidToBytes(uuid), secret, mediaKey, (byte) 0);
                if (isMuted(uuid)) {
                    api.sfuSetPeerMuted(sfu, senderId, true);
                }
            } catch (Throwable t) {
                System.out.println("[Atom Server] sfuRegisterSvcPeer failed: " + t.getMessage());
                sessions.remove(uuid);
                svcPeers.remove(uuid);
                return null;
            }
        }
        if (config.logConnections) {
            System.out.println("[Atom Server] SVC bridge client connected: " + name
                    + " (senderId=" + senderId + ", compat=" + compatVersion + ")");
        }
        PeerKey announce = new PeerKey(senderId, uuid, name, mediaKey, (byte) 0, false);
        dev.atom.voice.api.AtomVoiceServerApi.notifyConnected(uuid);
        return new SvcHelloResult(secret, sfuPort, config.udpHost, config.maxVoiceDistance, true, announce);
    }

    /** Removes a player from SFU and groups. Returns `PeerKey(removed=true)` if they had an active session. */
    public PeerKey onPlayerDisconnect(UUID uuid, String name) {
        pendingVoiceCheck.remove(uuid);
        svcPeers.remove(uuid);
        broadcastingPlayers.remove(uuid);
        broadcastZones.remove("__broadcast_" + uuid);
        removePlayerFromGroup(uuid);
        PeerSession removed = sessions.remove(uuid);
        if (removed == null) return null;
        dev.atom.voice.api.AtomVoiceServerApi.notifyDisconnected(uuid);
        if (config.logConnections) {
            System.out.println("[Atom Server] Player disconnected: " + name + " (senderId=" + removed.senderId() + ")");
        }
        AtomNative api = this.nativeApi;
        MemorySegment sfu = this.sfuHandle;
        MemorySegment rm = this.rustSessionMgr;
        Integer rustId = rustPeerIds.remove(uuid);
        if (api != null && !rm.equals(MemorySegment.NULL) && rustId != null) {
            try { api.sessionMgrLeave(rm, rustId); } catch (Throwable ignored) {}
        }
        if (api != null && !sfu.equals(MemorySegment.NULL)) {
            try {
                api.sfuRemovePeer(sfu, removed.senderId());
            } catch (Throwable ignored) {}
        }
        return new PeerKey(removed.senderId(), uuid, name, new byte[0], (byte) 0, true);
    }

    /**
     * Applies an authoritative group action (`CREATE`, `JOIN`, `LEAVE`).
     * Returns `false` when `JOIN` fails due to a wrong password.
     */
    public boolean onGroupAction(UUID uuid, byte op, String groupId, String name, String password, short groupType) {
        if (!config.allowGroups) return true;
        if (op != AtomWireCodec.GROUP_OP_LEAVE && !hasPermission(uuid, AtomPermissionProvider.PERM_GROUPS, true)) {
            return true;
        }
        switch (op) {
            case AtomWireCodec.GROUP_OP_CREATE -> {
                removePlayerFromGroup(uuid);
                String trimmed = name == null ? "" : name.trim();
                if (trimmed.isEmpty()) trimmed = "Group " + (groups.size() + 1);
                String pw = password == null ? "" : password.trim();
                String id = UUID.randomUUID().toString().substring(0, 8);
                int numericId = nextGroupNumericId.getAndIncrement();
                if (numericId == 0) numericId = nextGroupNumericId.getAndIncrement();
                short clampedType = (groupType >= 0 && groupType <= 2) ? groupType : 0;
                ServerGroup g = new ServerGroup(id, numericId, trimmed, pw, clampedType);
                g.members.add(uuid);
                groups.put(id, g);
                playerGroup.put(uuid, id);
                syncPeerGroupToSfu(uuid, g.numericId, (byte) g.type);
                return true;
            }
            case AtomWireCodec.GROUP_OP_JOIN -> {
                ServerGroup target = groups.get(groupId);
                if (target != null) {
                    if (config.maxGroupSize > 0 && !target.members.contains(uuid) && target.members.size() >= config.maxGroupSize) {
                        return true;
                    }
                    String given = password == null ? "" : password.trim();
                    if (!target.password.isEmpty() && !target.password.equals(given)) {
                        return false;
                    }
                    removePlayerFromGroup(uuid);
                    if (!target.members.contains(uuid)) target.members.add(uuid);
                    playerGroup.put(uuid, target.id);
                    syncPeerGroupToSfu(uuid, target.numericId, (byte) target.type);
                }
                return true;
            }
            case AtomWireCodec.GROUP_OP_LEAVE -> {
                removePlayerFromGroup(uuid);
                syncPeerGroupToSfu(uuid, 0, (byte) 0);
                return true;
            }
            default -> {
                return true;
            }
        }
    }

    private void removePlayerFromGroup(UUID uuid) {
        String gid = playerGroup.remove(uuid);
        if (gid == null) return;
        syncPeerGroupToSfu(uuid, 0, (byte) 0);
        ServerGroup g = groups.get(gid);
        if (g == null) return;
        g.members.remove(uuid);
        if (g.members.isEmpty()) {
            groups.remove(gid);
        }
    }

    public List<GroupEntry> snapshotGroups() {
        List<GroupEntry> out = new ArrayList<>(groups.size());
        for (ServerGroup g : groups.values()) {
            out.add(new GroupEntry(g.id, g.name, !g.password.isEmpty(), g.members.size(), g.type));
        }
        return out;
    }

    public GroupSync groupSyncFor(UUID uuid) {
        return groupSyncFor(uuid, false);
    }

    public GroupSync groupSyncFor(UUID uuid, boolean wrongPassword) {
        String activeId = playerGroup.getOrDefault(uuid, "");
        List<UUID> members = List.of();
        if (!activeId.isEmpty()) {
            ServerGroup g = groups.get(activeId);
            if (g != null) {
                members = new ArrayList<>(g.members);
            }
        }
        return new GroupSync(snapshotGroups(), activeId, config.allowGroups, wrongPassword, members);
    }
}
