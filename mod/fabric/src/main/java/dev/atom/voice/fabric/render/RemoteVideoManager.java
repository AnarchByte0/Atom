package dev.atom.voice.fabric.render;

import com.mojang.blaze3d.platform.NativeImage;
import dev.atom.voice.nativeapi.AtomNative;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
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
    private static final long STALE_TIMEOUT_MS = 2500L;
    private static final int MAX_DECODE_PIXELS = 256 * 256 * 4;

    private final Arena decodeArena = Arena.ofShared();
    private final MemorySegment outW = decodeArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outH = decodeArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment rgbaBuf = decodeArena.allocate(MAX_DECODE_PIXELS);
    private final byte[] heapScratch = new byte[MAX_DECODE_PIXELS];

    private static final class PeerVideo {
        final int senderId;
        final UUID uuid;
        final String name;
        final Identifier textureId;
        DynamicTexture texture;
        int texW;
        int texH;
        long lastFrameMs;

        PeerVideo(int senderId, UUID uuid, String name) {
            this.senderId = senderId;
            this.uuid = uuid;
            this.name = name;
            this.textureId = Identifier.fromNamespaceAndPath("atom", "dynamic/remote_" + senderId);
        }
    }

    private final Map<Integer, PeerVideo> peersBySender = new ConcurrentHashMap<>();
    private final Map<UUID, Integer> senderByUuid = new ConcurrentHashMap<>();
    private volatile AtomNative lastApi;

    public void registerPeer(int senderId, UUID uuid, String name) {
        peersBySender.put(senderId, new PeerVideo(senderId, uuid, name));
        senderByUuid.put(uuid, senderId);
    }

    public void removePeer(int senderId) {
        AtomNative api = lastApi;
        if (api != null) {
            try { api.videoRemoveDecoder(senderId); } catch (Throwable ignored) {}
        }
        PeerVideo pv = peersBySender.remove(senderId);
        if (pv != null) {
            senderByUuid.remove(pv.uuid);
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

    public void clear() {
        for (Integer id : peersBySender.keySet().toArray(new Integer[0])) {
            removePeer(id);
        }
        senderByUuid.clear();
    }

    public void onEncodedFrame(AtomNative api, int senderId, byte[] encoded) {
        PeerVideo pv = peersBySender.get(senderId);
        if (pv == null || api == null || encoded == null || encoded.length == 0) return;
        this.lastApi = api;
        try {
            int bytes = api.videoDecodeRgbaForPeer(senderId, encoded, outW, outH, rgbaBuf, MAX_DECODE_PIXELS);
            if (bytes <= 0) return;
            int w = outW.get(ValueLayout.JAVA_INT, 0);
            int h = outH.get(ValueLayout.JAVA_INT, 0);
            if (w <= 0 || h <= 0 || w * h * 4 > bytes) return;
            MemorySegment.copy(rgbaBuf, ValueLayout.JAVA_BYTE, 0, heapScratch, 0, bytes);

            Minecraft mc = Minecraft.getInstance();
            if (pv.texture == null || pv.texW != w || pv.texH != h) {
                if (pv.texture != null) {
                    pv.texture.close();
                }
                pv.texture = new DynamicTexture("atom_remote_" + senderId, w, h, false);
                pv.texW = w;
                pv.texH = h;
                mc.getTextureManager().register(pv.textureId, pv.texture);
            }
            NativeImage img = pv.texture.getPixels();
            if (img == null) return;
            int i = 0;
            for (int y = 0; y < h; y++) {
                for (int x = 0; x < w; x++) {
                    int r = heapScratch[i++] & 0xFF;
                    int g = heapScratch[i++] & 0xFF;
                    int b = heapScratch[i++] & 0xFF;
                    int a = heapScratch[i++] & 0xFF;
                    img.setPixelABGR(x, y, (a << 24) | (b << 16) | (g << 8) | r);
                }
            }
            pv.texture.upload();
            pv.lastFrameMs = System.currentTimeMillis();
        } catch (Throwable ignored) {}
    }

    /** Returns the active remote video texture for a player entity ID, or null if none / stale. */
    public Identifier textureForEntity(int entityId) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return null;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return null;
        Integer senderId = senderByUuid.get(p.getUUID());
        if (senderId == null) return null;
        PeerVideo pv = peersBySender.get(senderId);
        if (pv == null || pv.texture == null) return null;
        if (System.currentTimeMillis() - pv.lastFrameMs > STALE_TIMEOUT_MS) return null;
        return pv.textureId;
    }
}
