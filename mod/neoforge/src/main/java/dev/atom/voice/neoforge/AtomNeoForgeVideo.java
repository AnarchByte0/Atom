package dev.atom.voice.neoforge;

import dev.atom.voice.nativeapi.AtomNative;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Remote peer video decoder cache for NeoForge parity with Fabric's `RemoteVideoManager`.
 * Decodes incoming H.264/AV1/CompactYUV frames directly into off-heap ABGR buffers via Rust FFI.
 */
public final class AtomNeoForgeVideo {
    private static final int MAX_ABGR_BYTES = 256 * 256 * 4;

    public record RemoteFrame(int width, int height, long updatedMs) {}

    private final Arena arena = Arena.ofShared();
    private final MemorySegment outW = arena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outH = arena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment abgrScratch = arena.allocate(MAX_ABGR_BYTES);
    private final Map<Integer, RemoteFrame> frames = new ConcurrentHashMap<>();

    public void pollIncomingFrames(AtomNative api, MemorySegment udpClient) {
        if (api == null || udpClient == null || udpClient.equals(MemorySegment.NULL)) return;
        try {
            for (int i = 0; i < 6; i++) {
                AtomNative.PolledVideo vf = api.clientPollVideoFrame(udpClient, 65536);
                if (vf == null) break;
                int bytes = api.videoDecodeAbgrForPeer(vf.senderId(), vf.payload(), outW, outH, abgrScratch, MAX_ABGR_BYTES);
                if (bytes > 0) {
                    int w = outW.get(ValueLayout.JAVA_INT, 0);
                    int h = outH.get(ValueLayout.JAVA_INT, 0);
                    if (w > 0 && h > 0) {
                        frames.put(vf.senderId(), new RemoteFrame(w, h, System.currentTimeMillis()));
                    }
                }
            }
        } catch (Throwable ignored) {}
    }

    public RemoteFrame frameForPeer(int senderId) {
        RemoteFrame f = frames.get(senderId);
        if (f == null) return null;
        if (System.currentTimeMillis() - f.updatedMs() > 3000L) {
            frames.remove(senderId);
            return null;
        }
        return f;
    }

    public int activeStreamCount() {
        long now = System.currentTimeMillis();
        frames.entrySet().removeIf(e -> now - e.getValue().updatedMs() > 3000L);
        return frames.size();
    }

    public void clear() {
        frames.clear();
    }
}
