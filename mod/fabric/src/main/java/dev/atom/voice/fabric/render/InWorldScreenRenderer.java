package dev.atom.voice.fabric.render;

import com.mojang.blaze3d.platform.NativeImage;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.nativeapi.AtomNative;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Manages world-space In-World Screen textures decoded via Rust `atom_screen_decode_rgba`.
 */
public final class InWorldScreenRenderer {
    private static final long STALE_TIMEOUT_MS = 5000L;
    private static final int MAX_SCREEN_BYTES = 512 * 512 * 4;

    private final Arena decodeArena = Arena.ofShared();
    private final MemorySegment outW = decodeArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outH = decodeArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment rgbaBuf = decodeArena.allocate(MAX_SCREEN_BYTES);
    private final byte[] heapScratch = new byte[MAX_SCREEN_BYTES];

    private static final class ScreenEntry {
        final int screenId;
        final Identifier textureId;
        McCompat.DynTex texture;
        int texW;
        int texH;
        long lastFrameMs;

        ScreenEntry(int screenId) {
            this.screenId = screenId;
            this.textureId = Identifier.fromNamespaceAndPath("atom", "dynamic/screen_" + screenId);
        }
    }

    public record ScreenPlacement(int screenId, double x, double y, double z, float width, float height, float yaw) {}

    private final Map<Integer, ScreenEntry> screens = new ConcurrentHashMap<>();
    private final Map<Integer, ScreenPlacement> placements = new ConcurrentHashMap<>();
    private volatile AtomNative lastApi;

    public void registerScreen(int screenId) {
        screens.computeIfAbsent(screenId, ScreenEntry::new);
    }

    public void placeScreen(int screenId, double x, double y, double z, float width, float height, float yaw) {
        registerScreen(screenId);
        placements.put(screenId, new ScreenPlacement(screenId, x, y, z, width, height, yaw));
    }

    public ScreenPlacement placementFor(int screenId) {
        return placements.get(screenId);
    }

    public java.util.Collection<ScreenPlacement> placedScreens() {
        return java.util.Collections.unmodifiableCollection(placements.values());
    }

    public void removeScreen(int screenId) {
        placements.remove(screenId);
        AtomNative api = lastApi;
        if (api != null) {
            api.screenRemove(screenId);
        }
        ScreenEntry entry = screens.remove(screenId);
        if (entry != null && entry.texture != null) {
            Minecraft.getInstance().execute(() -> {
                try { entry.texture.close(); } catch (Throwable ignored) {}
            });
        }
    }

    public void onEncodedFrame(AtomNative api, int screenId, byte[] encoded) {
        if (api == null || encoded == null || encoded.length == 0) return;
        this.lastApi = api;
        ScreenEntry entry = screens.computeIfAbsent(screenId, ScreenEntry::new);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment in = arena.allocateFrom(ValueLayout.JAVA_BYTE, encoded);
            int bytes = api.screenDecodeRgba(screenId, in, encoded.length, outW, outH, rgbaBuf, MAX_SCREEN_BYTES);
            if (bytes <= 0) return;
            int w = outW.get(ValueLayout.JAVA_INT, 0);
            int h = outH.get(ValueLayout.JAVA_INT, 0);
            if (w <= 0 || h <= 0 || w * h * 4 > bytes) return;
            MemorySegment.copy(rgbaBuf, ValueLayout.JAVA_BYTE, 0, heapScratch, 0, bytes);

            if (entry.texture == null || entry.texW != w || entry.texH != h) {
                if (entry.texture != null) {
                    entry.texture.close();
                }
                entry.texture = McCompat.createDynamicTexture("atom_screen_" + screenId, entry.textureId, w, h);
                entry.texW = w;
                entry.texH = h;
            }
            NativeImage img = entry.texture.pixels();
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
            entry.texture.upload();
            entry.lastFrameMs = System.currentTimeMillis();
        } catch (Throwable ignored) {}
    }

    public Identifier textureForScreen(int screenId) {
        ScreenEntry entry = screens.get(screenId);
        if (entry == null || entry.texture == null) return null;
        if (System.currentTimeMillis() - entry.lastFrameMs > STALE_TIMEOUT_MS) return null;
        return entry.textureId;
    }

    public void clear() {
        for (Integer id : screens.keySet().toArray(new Integer[0])) {
            removeScreen(id);
        }
    }
}
