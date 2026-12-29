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
            // TODO(neoforge-parity): remote head-video rendering is not implemented on
            // NeoForge yet (no player render layer / texture upload path). Drain the
            // queue without decoding: decoding here burned tick-thread CPU for frames
            // that were thrown away, since nothing ever rendered them.
            for (int i = 0; i < 6; i++) {
                if (api.clientPollVideoFrame(udpClient, 65536) == null) break;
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
