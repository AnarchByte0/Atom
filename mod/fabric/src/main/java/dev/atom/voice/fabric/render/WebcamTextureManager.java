package dev.atom.voice.fabric.render;

import dev.atom.voice.fabric.I18n;

import com.mojang.blaze3d.platform.NativeImage;
import dev.atom.voice.nativeapi.AtomNative;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;

/**
 * Zero-allocation Java 25 FFM -> Minecraft 26.3 DynamicTexture bridge for live webcam frames.
 */
public final class WebcamTextureManager {
    public static final Identifier LIVE_WEBCAM_TEXTURE =
            Identifier.fromNamespaceAndPath("atom", "dynamic/webcam_self");
    public static final int CAPTURE_W = 192;
    public static final int CAPTURE_H = 144;
    private static final int MAX_BYTES = CAPTURE_W * CAPTURE_H * 4;

    private final Arena pollArena = Arena.ofShared();
    private final MemorySegment outW = pollArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outH = pollArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outSeq = pollArena.allocate(ValueLayout.JAVA_LONG);
    private final MemorySegment rgbaBuf = pollArena.allocate(MAX_BYTES);
    private final byte[] heapScratch = new byte[MAX_BYTES];

    private MemorySegment cameraHandle = MemorySegment.NULL;
    private DynamicTexture dynamicTexture;
    private int texW = 0;
    private int texH = 0;
    private long lastSeq = 0;

    private volatile boolean running = false;
    private volatile boolean hasLiveFrame = false;
    private volatile String statusText = I18n.tr("Вимкнена");
    private volatile int liveFps = 0;

    private long fpsWindowStartMs = 0;
    private int fpsFramesInWindow = 0;
    private long startedAtMs = 0L;
    private long lastUploadMs = 0L;
    private int lastFrameW = 0;
    private int lastFrameH = 0;
    private int lastFrameBytes = 0;

    public boolean start(AtomNative api, int cameraIdx, boolean faceMask) {
        stop(api);
        if (api == null) {
            statusText = "Rust offline";
            return false;
        }
        try {
            MemorySegment h = api.cameraStart(cameraIdx, CAPTURE_W, CAPTURE_H);
            if (h.equals(MemorySegment.NULL)) {
                statusText = I18n.tr("Камеру не відкрито");
                return false;
            }
            this.cameraHandle = h;
            this.lastSeq = 0;
            this.hasLiveFrame = false;
            this.running = true;
            this.fpsWindowStartMs = System.currentTimeMillis();
            this.startedAtMs = this.fpsWindowStartMs;
            this.lastUploadMs = 0L;
            this.fpsFramesInWindow = 0;
            this.liveFps = 0;
            this.statusText = I18n.tr("Очікування кадру...");
            api.cameraSetFaceMask(h, faceMask);
            System.out.println("[Atom] Webcam started (idx=" + cameraIdx + ", " + CAPTURE_W + "x" + CAPTURE_H + ")");
            return true;
        } catch (Throwable t) {
            this.running = false;
            this.statusText = I18n.tr("Помилка: ") + t.getClass().getSimpleName();
            System.out.println("[Atom] Webcam start failed: " + t.getClass().getSimpleName() + ": " + t.getMessage());
            return false;
        }
    }

    public void stop(AtomNative api) {
        if (!cameraHandle.equals(MemorySegment.NULL) && api != null) {
            try {
                api.cameraStop(cameraHandle);
                System.out.println("[Atom] Webcam stopped");
            } catch (Throwable ignored) {}
        }
        this.cameraHandle = MemorySegment.NULL;
        this.running = false;
        this.hasLiveFrame = false;
        this.liveFps = 0;
        this.lastSeq = 0;
        this.startedAtMs = 0L;
        this.lastUploadMs = 0L;
        this.statusText = I18n.tr("Вимкнена");
    }

    public void setFaceMask(AtomNative api, boolean enabled) {
        if (!running || cameraHandle.equals(MemorySegment.NULL) || api == null) return;
        try {
            api.cameraSetFaceMask(cameraHandle, enabled);
        } catch (Throwable ignored) {}
    }

    public void tickUpload(AtomNative api) {
        tickUpload(api, 30);
    }

    public boolean tickUpload(AtomNative api, int maxFps) {
        if (!running || cameraHandle.equals(MemorySegment.NULL) || api == null) return false;
        long now = System.currentTimeMillis();
        if (!hasLiveFrame && startedAtMs > 0L && (now - startedAtMs) >= 3000L) {
            statusText = I18n.tr("Камера зайнята");
        }
        long minIntervalMs = 1000L / Math.max(15, Math.min(60, maxFps));
        if (lastUploadMs > 0L && (now - lastUploadMs) < minIntervalMs) {
            return false;
        }
        try {
            int bytes = api.cameraPollFrame(
                    cameraHandle, lastSeq, outW, outH, outSeq, rgbaBuf, MAX_BYTES);
            if (bytes <= 0) return false;

            int w = outW.get(ValueLayout.JAVA_INT, 0);
            int h = outH.get(ValueLayout.JAVA_INT, 0);
            long seq = outSeq.get(ValueLayout.JAVA_LONG, 0);
            if (w <= 0 || h <= 0 || w * h * 4 > bytes) return false;
            this.lastSeq = seq;
            this.lastUploadMs = now;
            this.lastFrameW = w;
            this.lastFrameH = h;
            this.lastFrameBytes = w * h * 4;

            MemorySegment.copy(rgbaBuf, ValueLayout.JAVA_BYTE, 0, heapScratch, 0, w * h * 4);
            ensureTexture(w, h);
            NativeImage img = dynamicTexture.getPixels();
            if (img == null) return false;

            int idx = 0;
            for (int y = 0; y < h; y++) {
                for (int x = 0; x < w; x++) {
                    int r = heapScratch[idx] & 0xFF;
                    int g = heapScratch[idx + 1] & 0xFF;
                    int b = heapScratch[idx + 2] & 0xFF;
                    int a = heapScratch[idx + 3] & 0xFF;
                    img.setPixelABGR(x, y, (a << 24) | (b << 16) | (g << 8) | r);
                    idx += 4;
                }
            }
            dynamicTexture.upload();
            this.hasLiveFrame = true;

            fpsFramesInWindow++;
            if (now - fpsWindowStartMs >= 1000) {
                liveFps = fpsFramesInWindow;
                fpsFramesInWindow = 0;
                fpsWindowStartMs = now;
                statusText = "LIVE " + liveFps + " fps";
            } else if (liveFps == 0) {
                statusText = "LIVE";
            }
            return true;
        } catch (Throwable ignored) {
            return false;
        }
    }

    public MemorySegment cameraHandle() {
        return cameraHandle;
    }

    public MemorySegment rgbaBuffer() {
        return rgbaBuf;
    }

    public int lastFrameW() {
        return lastFrameW;
    }

    public int lastFrameH() {
        return lastFrameH;
    }

    public int lastFrameBytes() {
        return lastFrameBytes;
    }

    private void ensureTexture(int w, int h) {
        if (dynamicTexture != null && texW == w && texH == h) {
            return;
        }
        Minecraft mc = Minecraft.getInstance();
        if (dynamicTexture != null) {
            try {
                dynamicTexture.close();
            } catch (Throwable ignored) {}
        }
        this.dynamicTexture = new DynamicTexture("atom_webcam_self", w, h, false);
        this.texW = w;
        this.texH = h;
        mc.getTextureManager().register(LIVE_WEBCAM_TEXTURE, this.dynamicTexture);
    }

    public Identifier activeTexture() {
        return (running && hasLiveFrame)
                ? LIVE_WEBCAM_TEXTURE
                : HeadVideoRenderLayer.VIDEO_FRAME_TEXTURE;
    }

    public boolean isRunning() {
        return running;
    }

    public boolean isLive() {
        return running && hasLiveFrame;
    }

    public boolean isBusy() {
        return running && !hasLiveFrame && startedAtMs > 0L && (System.currentTimeMillis() - startedAtMs) >= 3000L;
    }

    public int liveFps() {
        return liveFps;
    }

    public String statusText() {
        return statusText;
    }
}
