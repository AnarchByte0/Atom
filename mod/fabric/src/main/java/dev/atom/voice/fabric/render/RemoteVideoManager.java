package dev.atom.voice.fabric.render;

import com.mojang.blaze3d.platform.NativeImage;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.nativeapi.AtomNative;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.player.Player;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Manages per-remote-player `DynamicTexture` video frames decoded from incoming UDP packets.
 */
public final class RemoteVideoManager {
    /** 4-byte UDP video sentinel emitted when a sender explicitly turns their camera off. */
    public static final byte[] CAMERA_OFF_SENTINEL = new byte[] { 'A', 'T', 'O', 0 };

    public static boolean isCameraOffSentinel(byte[] data) {
        return data != null && data.length == 4
                && data[0] == 'A' && data[1] == 'T' && data[2] == 'O' && data[3] == 0;
    }

    private static final java.util.concurrent.atomic.AtomicLong LAST_ERROR_LOG_MS =
            new java.util.concurrent.atomic.AtomicLong(0L);
    private static final int MAX_DECODE_PIXELS = 256 * 256 * 4;
    // Packed planar YUV420p (I420) is 1.5 bytes/pixel (2.67x smaller than RGBA8888).
    private static final int MAX_DECODE_YUV = 256 * 256 * 3 / 2;

    private final Arena decodeArena = Arena.ofShared();
    private final MemorySegment outW = decodeArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outH = decodeArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment yuvBuf = decodeArena.allocate(MAX_DECODE_YUV);
    private final byte[] yuvScratch = new byte[MAX_DECODE_YUV];
    private final MemorySegment rgbaBuf = decodeArena.allocate(MAX_DECODE_PIXELS);

    private static final class PeerVideo {
        final int senderId;
        final UUID uuid;
        final String name;
        final Identifier textureId;
        McCompat.DynTex texture;
        int texW;
        int texH;
        long lastFrameMs;
        volatile long lastRenderedMs;
        volatile double lastDistSq;
        volatile long lastUploadMs;

        PeerVideo(int senderId, UUID uuid, String name) {
            this.senderId = senderId;
            this.uuid = uuid;
            this.name = name;
            this.textureId = Identifier.fromNamespaceAndPath("atom", "dynamic/remote_" + senderId);
            this.lastRenderedMs = System.currentTimeMillis();
        }
    }

    private static final double LOD_MID_DIST_SQ = 25.0 * 25.0;
    private static final double LOD_FAR_DIST_SQ = 40.0 * 40.0;
    private static final long LOD_MID_INTERVAL_MS = 125L; // ~8 FPS
    private static final long LOD_FAR_INTERVAL_MS = 250L; // ~4 FPS
    private static final long OFF_SCREEN_GRACE_MS = 600L;
    private static final long OFF_SCREEN_INTERVAL_MS = 500L;

    /** Updates cached squared distance from listener to this peer for adaptive video FPS LOD. */
    public void updatePeerDistance(UUID uuid, double distSq) {
        Integer senderId = senderByUuid.get(uuid);
        if (senderId == null) return;
        PeerVideo pv = peersBySender.get(senderId);
        if (pv != null) {
            pv.lastDistSq = distSq;
        }
    }

    private final Map<Integer, PeerVideo> peersBySender = new ConcurrentHashMap<>();
    private final Map<UUID, Integer> senderByUuid = new ConcurrentHashMap<>();
    private final Map<Integer, PeerVideo> peerByEntityId = new ConcurrentHashMap<>();
    private volatile AtomNative lastApi;

    public void registerPeer(int senderId, UUID uuid, String name) {
        PeerVideo previous = peersBySender.put(senderId, new PeerVideo(senderId, uuid, name));
        if (previous != null) {
            // Re-registration (new session reusing the sender id): release the old
            // GPU/native texture instead of leaking it.
            peerByEntityId.values().removeIf(v -> v == previous);
            if (previous.texture != null) {
                try { previous.texture.close(); } catch (Throwable ignored) {}
            }
        }
        senderByUuid.put(uuid, senderId);
    }

    public void clearAllVideo(AtomNative api) {
        for (Integer id : peersBySender.keySet().toArray(new Integer[0])) {
            clearPeerVideo(api, id);
        }
    }

    public void clearPeerVideo(AtomNative api, int senderId) {
        if (api != null) {
            try { api.videoRemoveDecoder(senderId); } catch (Throwable ignored) {}
        }
        PeerVideo pv = peersBySender.get(senderId);
        if (pv != null) {
            peerByEntityId.values().removeIf(v -> v == pv);
            if (pv.texture != null) {
                try { pv.texture.close(); } catch (Throwable ignored) {}
                pv.texture = null;
            }
            pv.texW = 0;
            pv.texH = 0;
            pv.lastFrameMs = 0L;
        }
    }

    public void removePeer(int senderId) {
        AtomNative api = lastApi;
        if (api != null) {
            try { api.videoRemoveDecoder(senderId); } catch (Throwable ignored) {}
        }
        PeerVideo pv = peersBySender.remove(senderId);
        if (pv != null) {
            senderByUuid.remove(pv.uuid);
            peerByEntityId.values().removeIf(v -> v == pv);
            if (pv.texture != null) {
                Minecraft mc = Minecraft.getInstance();
                mc.execute(() -> {
                    try {
                        pv.texture.close();
                    } catch (Throwable ignored) {}
                });
            }
        }
    }

    public Integer senderIdForUuid(UUID uuid) {
        return senderByUuid.get(uuid);
    }

    public UUID uuidForSender(int senderId) {
        PeerVideo pv = peersBySender.get(senderId);
        return pv == null ? null : pv.uuid;
    }

    /** Returns a snapshot of all registered {@code senderId -> UUID} peers. */
    public Map<Integer, UUID> registeredPeersSnapshot() {
        Map<Integer, UUID> out = new java.util.HashMap<>(peersBySender.size());
        for (PeerVideo pv : peersBySender.values()) {
            out.put(pv.senderId, pv.uuid);
        }
        return out;
    }

    public void clear() {
        for (Integer id : peersBySender.keySet().toArray(new Integer[0])) {
            removePeer(id);
        }
        senderByUuid.clear();
        peerByEntityId.clear();
    }

    /**
     * Decodes one encoded remote frame.
     * @return 1 = decoded OK, 0 = skipped (no peer / camera-off sentinel), -1 = decode failed on all paths
     */
    public int onEncodedFrame(AtomNative api, int senderId, byte[] encoded) {
        PeerVideo pv = peersBySender.get(senderId);
        if (pv == null || api == null || encoded == null || encoded.length == 0) return 0;
        if (isCameraOffSentinel(encoded)) {
            clearPeerVideo(api, senderId);
            return 0;
        }
        this.lastApi = api;
        long now = System.currentTimeMillis();
        long minIntervalMs = 0L;
        if (now - pv.lastRenderedMs > OFF_SCREEN_GRACE_MS) {
            minIntervalMs = OFF_SCREEN_INTERVAL_MS;
        } else if (pv.lastDistSq > LOD_FAR_DIST_SQ) {
            minIntervalMs = LOD_FAR_INTERVAL_MS;
        } else if (pv.lastDistSq > LOD_MID_DIST_SQ) {
            minIntervalMs = LOD_MID_INTERVAL_MS;
        }
        boolean shouldUpload = (minIntervalMs == 0L) || (now - pv.lastUploadMs >= minIntervalMs);
        try {
            // Fast path: Rust decodes straight to packed little-endian ABGR in off-heap MemorySegment
            // (zero Java YUV420p->ABGR math, zero intermediate heap byte[] copy).
            // Always decode incoming frames so H.264/AV1 reference frames and IDR keyframes are never dropped;
            // only throttle GPU texture uploads for far / off-screen peers.
            int abgrBytes = api.videoDecodeAbgrForPeer(senderId, encoded, outW, outH, rgbaBuf, MAX_DECODE_PIXELS);
            if (abgrBytes > 0) {
                int w = outW.get(ValueLayout.JAVA_INT, 0);
                int h = outH.get(ValueLayout.JAVA_INT, 0);
                int byteLen = w * h * 4;
                if (w > 0 && h > 0 && byteLen <= abgrBytes) {
                    pv.lastFrameMs = now;
                    if (shouldUpload || pv.texture == null) {
                        ensureTexture(pv, senderId, w, h);
                        NativeImage img = pv.texture.pixels();
                        if (img != null) {
                            if (!McCompat.copyAbgrToNativeImage(img, rgbaBuf, byteLen)) {
                                long off = 0L;
                                for (int y = 0; y < h; y++) {
                                    for (int x = 0; x < w; x++) {
                                        img.setPixelABGR(x, y, rgbaBuf.get(ValueLayout.JAVA_INT_UNALIGNED, off));
                                        off += 4L;
                                    }
                                }
                            }
                            pv.texture.upload();
                            pv.lastUploadMs = now;
                        }
                    }
                    return 1;
                }
                // Decoder recognized the packet but reported inconsistent dimensions:
                // do not pointlessly retry the same packet through YUV/RGBA decoders.
                return -1;
            }

            int yuvBytes = api.videoDecodeYuv420ForPeer(senderId, encoded, outW, outH, yuvBuf, MAX_DECODE_YUV);
            if (yuvBytes > 0) {
                int w = outW.get(ValueLayout.JAVA_INT, 0);
                int h = outH.get(ValueLayout.JAVA_INT, 0);
                int cw = (w + 1) / 2;
                int ch = (h + 1) / 2;
                int expectedYuv = w * h + cw * ch * 2;
                if (w > 0 && h > 0 && yuvBytes >= expectedYuv) {
                    pv.lastFrameMs = now;
                    if (shouldUpload || pv.texture == null) {
                        MemorySegment.copy(yuvBuf, ValueLayout.JAVA_BYTE, 0, yuvScratch, 0, expectedYuv);
                        uploadYuv420(pv, senderId, w, h, cw, ch, yuvScratch);
                        pv.lastUploadMs = now;
                    }
                    return 1;
                }
            }

            // Fallback to RGBA decoder reading straight from off-heap MemorySegment (no heapScratch copy).
            int bytes = api.videoDecodeRgbaForPeer(senderId, encoded, outW, outH, rgbaBuf, MAX_DECODE_PIXELS);
            if (bytes <= 0) return -1;
            int w = outW.get(ValueLayout.JAVA_INT, 0);
            int h = outH.get(ValueLayout.JAVA_INT, 0);
            int byteLen = w * h * 4;
            if (w <= 0 || h <= 0 || byteLen > bytes) return -1;

            pv.lastFrameMs = now;
            if (shouldUpload || pv.texture == null) {
                ensureTexture(pv, senderId, w, h);
                NativeImage img = pv.texture.pixels();
                if (img == null) return 0;
                if (!McCompat.copyAbgrToNativeImage(img, rgbaBuf, byteLen)) {
                    long off = 0L;
                    for (int y = 0; y < h; y++) {
                        for (int x = 0; x < w; x++) {
                            img.setPixelABGR(x, y, rgbaBuf.get(ValueLayout.JAVA_INT_UNALIGNED, off));
                            off += 4L;
                        }
                    }
                }
                pv.texture.upload();
                pv.lastUploadMs = now;
            }
            return 1;
        } catch (Throwable t) {
            long nowMs = System.currentTimeMillis();
            long lastLog = LAST_ERROR_LOG_MS.get();
            if (nowMs - lastLog >= 5000L && LAST_ERROR_LOG_MS.compareAndSet(lastLog, nowMs)) {
                System.out.println("[Atom] Remote video decode error: " + t);
            }
            return -1;
        }
    }

    private void ensureTexture(PeerVideo pv, int senderId, int w, int h) {
        if (pv.texture == null || pv.texW != w || pv.texH != h) {
            if (pv.texture != null) {
                pv.texture.close();
            }
            pv.texture = McCompat.createDynamicTexture("atom_remote_" + senderId, pv.textureId, w, h);
            pv.texW = w;
            pv.texH = h;
        }
    }

    // Precomputed BT.601 integer LUTs to eliminate per-pixel multiplications during YUV420p upload.
    private static final int[] Y_LUT = new int[256];
    private static final int[] RV_LUT = new int[256];
    private static final int[] GU_LUT = new int[256];
    private static final int[] GV_LUT = new int[256];
    private static final int[] BU_LUT = new int[256];

    static {
        for (int i = 0; i < 256; i++) {
            int y = Math.max(0, i - 16);
            int c = i - 128;
            Y_LUT[i] = y * 298 + 128;
            RV_LUT[i] = 409 * c;
            GU_LUT[i] = -100 * c;
            GV_LUT[i] = -208 * c;
            BU_LUT[i] = 516 * c;
        }
    }

    /** LUT-accelerated BT.601 YUV420p (I420) -> ABGR CPU upload into the RGBA texture. */
    private void uploadYuv420(PeerVideo pv, int senderId, int w, int h, int cw, int ch, byte[] yuv) {
        ensureTexture(pv, senderId, w, h);
        NativeImage img = pv.texture.pixels();
        if (img == null) return;
        int uOff = w * h;
        int vOff = uOff + cw * ch;
        for (int py = 0; py < h; py++) {
            int yRow = py * w;
            int cRow = (py >> 1) * cw;
            for (int px = 0; px < w; px++) {
                int c = Y_LUT[yuv[yRow + px] & 0xFF];
                int cIdx = cRow + (px >> 1);
                int u = yuv[uOff + cIdx] & 0xFF;
                int v = yuv[vOff + cIdx] & 0xFF;
                int r = (c + RV_LUT[v]) >> 8;
                int g = (c + GU_LUT[u] + GV_LUT[v]) >> 8;
                int b = (c + BU_LUT[u]) >> 8;
                if (r < 0) r = 0; else if (r > 255) r = 255;
                if (g < 0) g = 0; else if (g > 255) g = 255;
                if (b < 0) b = 0; else if (b > 255) b = 255;
                img.setPixelABGR(px, py, 0xFF000000 | (b << 16) | (g << 8) | r);
            }
        }
        pv.texture.upload();
        pv.lastFrameMs = System.currentTimeMillis();
    }

    /** Returns the actual aspect ratio (width / height) of the remote player's decoded frame, or <=0 if unknown. */
    public float aspectRatioForEntity(int entityId) {
        PeerVideo pv = peerByEntityId.get(entityId);
        if (pv == null || pv.texW <= 0 || pv.texH <= 0) return -1.0f;
        float r = (float) pv.texW / (float) pv.texH;
        return Math.max(0.5f, Math.min(2.5f, r));
    }

    /** Returns the active remote video texture for a player entity ID, or null if none / stale. */
    public Identifier textureForEntity(int entityId) {
        PeerVideo cached = peerByEntityId.get(entityId);
        if (cached != null) {
            if (cached.texture == null) return null;
            // Entity ids are reused after despawn: never trust the cache blindly,
            // otherwise a departed player's video can stick to a new player.
            Minecraft mcNow = Minecraft.getInstance();
            if (mcNow.level != null && mcNow.level.getEntity(entityId) instanceof Player currentPlayer) {
                Integer currentSender = senderByUuid.get(currentPlayer.getUUID());
                if (currentSender == null || currentSender.intValue() != cached.senderId) {
                    peerByEntityId.remove(entityId, cached);
                    cached = null;
                }
            }
            if (cached != null) {
                cached.lastRenderedMs = System.currentTimeMillis();
                return cached.textureId;
            }
        }
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return null;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return null;
        Integer senderId = senderByUuid.get(p.getUUID());
        if (senderId == null) return null;
        PeerVideo pv = peersBySender.get(senderId);
        if (pv == null || pv.texture == null) return null;
        pv.lastRenderedMs = System.currentTimeMillis();
        peerByEntityId.put(entityId, pv);
        return pv.textureId;
    }
}
