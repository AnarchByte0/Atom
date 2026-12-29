package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.ui.AtomHudState;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/**
 * Smooth, customizable activity HUD shared by both the live game overlay
 * and the interactive HUD preset demo inside `SystemTab`.
 *
 * Distinct visual states on `HOTBAR_ONLY` ("Лише хотбар"):
 * - Speaking (VAD or PTT): center-weighted vivid emerald gradient glow + outer bloom.
 * - Mic Muted only: vivid crimson border + outer bloom along top & bottom edges.
 * - All Sound OFF (Deafened): warm amber-crimson border + top-left amber L-bracket.
 * - Camera ON: pulsing crimson L-bracket on the top-right corner.
 */
public final class AtomHudOverlay {
    private static final int MARGIN = 8;
    private static final int HOTBAR_W = 182;
    private static final int HOTBAR_H = 22;
    private static final int ABOVE_HOTBAR_CLEARANCE = 44;

    private static final float[] UI_STATE_BUF = new float[4];
    private static final int[] SEL_X_BUF = new int[2];
    private static boolean smoothScrollChecked = false;
    private static boolean smoothScrollActive = false;
    private static java.lang.reflect.Field smoothSelectorPosField = null;
    private static java.lang.reflect.Field smoothStaticSelectorField = null;
    private static java.lang.reflect.Field smoothHotbarSmoothnessField = null;
    private static float speakAnim = 0.0f;
    private static float muteAnim = 0.0f;
    private static float deafenAnim = 0.0f;
    private static long lastFrameMs = 0L;
    private static String cachedTelemetryLoss = "";
    private static float cachedTelemetryLossValue = Float.NaN;
    private static long cachedTelemetryLossMs = 0L;

    public HudElement asHudElement() {
        return McCompat.wrapHud(this::extractRenderState);
    }

    public void extractRenderState(GuiGraphicsExtractor g) {
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod == null || mod.client() == null) {
            return;
        }
        AtomConfig cfg = mod.config();
        if (cfg.hudPosition == AtomConfig.HudPosition.HIDDEN) {
            return;
        }
        boolean usesHotbarIndicator = cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_ONLY
                || cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED;
        if (!usesHotbarIndicator && !cfg.hudShowMic && !cfg.hudShowCamera) {
            return;
        }

        long now = System.currentTimeMillis();
        float dt = lastFrameMs == 0L ? 0.016f : Math.min(0.1f, (now - lastFrameMs) / 1000.0f);
        lastFrameMs = now;

        AtomHudState hud = mod.client().hud;
        boolean deafened = hud.deafened;
        boolean micMutedOnly = hud.micMuted && !deafened;
        boolean videoSupported = mod.isVideoSupportedOnServer();
        boolean camOn = mod.isCameraEnabled() && videoSupported;
        boolean showCamIcon = cfg.hudShowCamera && videoSupported;
        float voiceStrength = mod.liveVoiceStrength();
        boolean speaking = voiceStrength > 0.0f;

        if (mod.pollUiAnimState(dt, voiceStrength, micMutedOnly, deafened, UI_STATE_BUF)) {
            speakAnim = UI_STATE_BUF[0];
            muteAnim = UI_STATE_BUF[1];
            deafenAnim = UI_STATE_BUF[2];
        } else {
            float speakRate = speaking ? 14.0f : 5.0f;
            speakAnim += ((speaking ? voiceStrength : 0.0f) - speakAnim) * Math.min(1.0f, dt * speakRate);
            muteAnim += ((micMutedOnly ? 1.0f : 0.0f) - muteAnim) * Math.min(1.0f, dt * 8.0f);
            deafenAnim += ((deafened ? 1.0f : 0.0f) - deafenAnim) * Math.min(1.0f, dt * 8.0f);
        }

        int hotbarLeft = (g.guiWidth() - HOTBAR_W) / 2;
        int hotbarTop = g.guiHeight() - HOTBAR_H;
        Minecraft mcRef = Minecraft.getInstance();
        boolean offhand = mcRef.player != null && !mcRef.player.getOffhandItem().isEmpty();

        int size = Math.max(10, Math.round(16 * Math.max(0.70f, Math.min(1.75f, cfg.hudScale))));
        int gap = cfg.hudPosition == AtomConfig.HudPosition.ABOVE_HOTBAR
                ? Math.max(2, Math.round(size * 0.22f))
                : Math.max(4, Math.round(size * 0.35f));
        int count = (cfg.hudShowMic ? 1 : 0) + (showCamIcon ? 1 : 0);
        int w = count == 0 ? 0 : count * size + (count - 1) * gap;
        int h = size;

        int baseX = switch (cfg.hudPosition) {
            case HOTBAR_DOCKED -> cfg.hudDockRight
                    ? (hotbarLeft + HOTBAR_W + 6)
                    : (hotbarLeft - 6 - w - (offhand ? 29 : 0));
            case ABOVE_HOTBAR, HOTBAR_ONLY -> (g.guiWidth() - w) / 2;
            case BOTTOM_RIGHT, TOP_RIGHT -> g.guiWidth() - w - MARGIN;
            default -> MARGIN;
        };
        int baseY = switch (cfg.hudPosition) {
            case HOTBAR_DOCKED -> hotbarTop + (HOTBAR_H - h) / 2;
            // With camera: above the held-item name text; mic only: closer to the hotbar.
            case ABOVE_HOTBAR, HOTBAR_ONLY -> showCamIcon
                    ? g.guiHeight() - 66 - h
                    : g.guiHeight() - 38 - h;
            case TOP_LEFT, TOP_RIGHT -> MARGIN;
            default -> g.guiHeight() - h - MARGIN;
        };

        int maxX = Math.max(2, g.guiWidth() - w - 2);
        int maxY = Math.max(2, g.guiHeight() - h - 2);
        int x = Math.max(2, Math.min(maxX, baseX + cfg.hudOffsetX));
        int y = Math.max(2, Math.min(maxY, baseY + cfg.hudOffsetY));

        if (cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_ONLY) {
            int selectedSlot = mcRef.player != null ? mcRef.player.getInventory().getSelectedSlot() : -1;
            int selCount = computeSelectorXPositions(mcRef, hotbarLeft, HOTBAR_W, selectedSlot, SEL_X_BUF);
            drawHotbarOnlyIndicator(g, hotbarLeft, hotbarTop, HOTBAR_W, HOTBAR_H, SEL_X_BUF, selCount, cfg, speakAnim, muteAnim, deafenAnim, camOn, now);
        } else if (cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED) {
            drawActivityGlowBar(g, hotbarLeft, hotbarTop - 1, HOTBAR_W, cfg, speakAnim, muteAnim, deafenAnim, now);
        } else if (cfg.hudPosition == AtomConfig.HudPosition.ABOVE_HOTBAR && count > 0) {
            drawActivityGlowBar(g, x - 2, y + h + 1, w + 4, cfg, speakAnim, muteAnim, deafenAnim, now);
        } else if (cfg.isCornerHud() && count > 0) {
            int barY = (cfg.hudPosition == AtomConfig.HudPosition.TOP_LEFT
                    || cfg.hudPosition == AtomConfig.HudPosition.TOP_RIGHT)
                    ? (y + h + 2) : (y - 3);
            drawActivityGlowBar(g, x - 2, barY, w + 4, cfg, speakAnim, muteAnim, deafenAnim, now);
        }

        if (count > 0) {
            drawIcons(g, x, y, size, gap, cfg, showCamIcon, micMutedOnly, deafened, camOn, speakAnim, muteAnim, deafenAnim, now);
        }

        drawStatusWarningBadges(g, hotbarLeft, hotbarTop, offhand, cfg, w, hud, mcRef.getCurrentServer() != null, now);
        drawGroupMembersHud(g, mcRef, mod, cfg);

        if (cfg.showDebugTelemetry) {
            Font font = mcRef.font;
            if (font != null) {
                if (Float.isNaN(cachedTelemetryLossValue)
                        || Math.abs(hud.packetLossPercent - cachedTelemetryLossValue) > 0.05f
                        || now - cachedTelemetryLossMs >= 1000L) {
                    cachedTelemetryLoss = String.format(java.util.Locale.ROOT, "%.1f%%", hud.packetLossPercent);
                    cachedTelemetryLossValue = hud.packetLossPercent;
                    cachedTelemetryLossMs = now;
                }
                String tel = "UDP " + hud.udpPingMs + "ms | "
                        + cachedTelemetryLoss
                        + " | " + hud.rxBitrateKbps + "/" + hud.txBitrateKbps + " kb/s"
                        + " | " + hud.activeVideoCodec;
                int tw = font.width(tel) + 12;
                int tx = switch (cfg.hudPosition) {
                    case HOTBAR_DOCKED, HOTBAR_ONLY -> hotbarLeft;
                    case ABOVE_HOTBAR -> (g.guiWidth() - tw) / 2;
                    case BOTTOM_RIGHT, TOP_RIGHT -> g.guiWidth() - tw - MARGIN;
                    default -> MARGIN;
                };
                int ty = (cfg.hudPosition == AtomConfig.HudPosition.TOP_LEFT
                        || cfg.hudPosition == AtomConfig.HudPosition.TOP_RIGHT)
                        ? y + h + 6
                        : ((cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED
                        || cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_ONLY) ? g.guiHeight() - 80 : Math.min(y - 18, g.guiHeight() - 80));
                AtomUiDraw.drawMcSlot(g, tx, ty, tw, 15);
                g.text(font, tel, tx + 6, ty + 4, AtomUiDraw.TEXT_MUTED, true);
            }
        }
    }

    /** Renders a live scaled preview of the active HUD preset inside the `HUD` settings tab. */
    public static void renderHudDemo(
            GuiGraphicsExtractor g, Font font,
            int bx, int by, int bw, int bh,
            AtomConfig cfg, boolean videoSupported,
            boolean demoMicMuted, boolean demoDeafened, boolean demoSpeaking, boolean demoCamOn
    ) {
        AtomUiDraw.drawMcSlot(g, bx, by, bw, bh);
        long now = System.currentTimeMillis();
        float sAnim = demoSpeaking ? (0.72f + 0.28f * (float) Math.sin(now / 220.0)) : 0.0f;
        float mAnim = (demoMicMuted && !demoDeafened) ? 1.0f : 0.0f;
        float dAnim = demoDeafened ? 1.0f : 0.0f;

        if (cfg.hudPosition == AtomConfig.HudPosition.HIDDEN) {
            String hidden = I18n.tr("HUD сховано");
            g.text(font, hidden, bx + (bw - font.width(hidden)) / 2, by + (bh - 8) / 2, AtomUiDraw.TEXT_MUTED, true);
            return;
        }

        // Miniature vanilla hotbar (9 slots, 16px each = 144x18)
        int hbW = 144;
        int hbH = 18;
        int hbX = bx + (bw - hbW) / 2;
        int hbY = by + bh - hbH - 6;
        g.fill(hbX - 1, hbY - 1, hbX + hbW + 1, hbY + hbH + 1, 0xFF000000);
        g.fill(hbX, hbY, hbX + hbW, hbY + hbH, 0xFF2B2B2B);
        for (int i = 0; i < 9; i++) {
            int sx = hbX + i * 16;
            g.outline(sx, hbY, 16, 18, i == 0 ? 0xFFFFFFFF : 0xFF4A4A4A);
        }

        if (cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_ONLY) {
            SEL_X_BUF[0] = hbX;
            drawHotbarOnlyIndicator(g, hbX, hbY, hbW, hbH, SEL_X_BUF, 1, cfg, sAnim, mAnim, dAnim, demoCamOn, now);
        }

        boolean showCamIcon = cfg.hudShowCamera && videoSupported;
        int count = (cfg.hudShowMic ? 1 : 0) + (showCamIcon ? 1 : 0);
        if (count == 0) {
            return;
        }

        int size = Math.max(10, Math.min(18, Math.round(13 * cfg.hudScale)));
        int gap = cfg.hudPosition == AtomConfig.HudPosition.ABOVE_HOTBAR
                ? Math.max(2, Math.round(size * 0.22f))
                : Math.max(3, Math.round(size * 0.30f));
        int w = count * size + (count - 1) * gap;

        int ix = switch (cfg.hudPosition) {
            case HOTBAR_DOCKED -> cfg.hudDockRight ? (hbX + hbW + 6) : (hbX - 6 - w);
            case ABOVE_HOTBAR, HOTBAR_ONLY -> bx + (bw - w) / 2;
            case BOTTOM_RIGHT, TOP_RIGHT -> bx + bw - w - 8;
            default -> bx + 8;
        };
        int iy = switch (cfg.hudPosition) {
            case HOTBAR_DOCKED -> hbY + (hbH - size) / 2;
            case ABOVE_HOTBAR, HOTBAR_ONLY -> hbY - size - 6;
            case TOP_LEFT, TOP_RIGHT -> by + 6;
            default -> by + bh - size - 6;
        };

        int previewOffX = Math.round(cfg.hudOffsetX * 0.35f);
        int previewOffY = Math.round(cfg.hudOffsetY * 0.25f);
        int minIx = bx + 2;
        int maxIx = Math.max(minIx, bx + bw - w - 2);
        int minIy = by + 2;
        int maxIy = Math.max(minIy, by + bh - size - 2);
        ix = Math.max(minIx, Math.min(maxIx, ix + previewOffX));
        iy = Math.max(minIy, Math.min(maxIy, iy + previewOffY));

        if (cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED) {
            drawActivityGlowBar(g, hbX, hbY - 2, hbW, cfg, sAnim, mAnim, dAnim, now);
        } else if (cfg.hudPosition == AtomConfig.HudPosition.ABOVE_HOTBAR) {
            drawActivityGlowBar(g, ix - 2, iy + size + 1, w + 4, cfg, sAnim, mAnim, dAnim, now);
        } else if (cfg.isCornerHud()) {
            int barY = (cfg.hudPosition == AtomConfig.HudPosition.TOP_LEFT
                    || cfg.hudPosition == AtomConfig.HudPosition.TOP_RIGHT)
                    ? (iy + size + 2) : (iy - 3);
            drawActivityGlowBar(g, ix - 2, barY, w + 4, cfg, sAnim, mAnim, dAnim, now);
        }

        drawIcons(g, ix, iy, size, gap, cfg, showCamIcon, demoMicMuted && !demoDeafened, demoDeafened, demoCamOn, sAnim, mAnim, dAnim, now);
    }

    /**
     * Refined pure-hotbar indicator:
     * - Speaking (VAD/PTT): center-weighted vivid emerald gradient glow + outer bloom.
     * - Mic Muted only: vivid center-weighted crimson border + outer bloom along top & bottom edges.
     * - All Sound OFF (Deafened): warm amber-crimson border + top-left amber L-bracket.
     * - Camera ON: pulsing top-right corner crimson viewfinder L-bracket.
     */
    private static void resolveSmoothScroll(Object hudInstance) {
        if (smoothScrollChecked || hudInstance == null) return;
        smoothScrollChecked = true;
        try {
            if (!net.fabricmc.loader.api.FabricLoader.getInstance().isModLoaded("smoothscroll")) {
                return;
            }
            Class<?> cls = hudInstance.getClass();
            while (cls != null) {
                try {
                    java.lang.reflect.Field f = cls.getDeclaredField("smoothSelectorPos");
                    f.setAccessible(true);
                    smoothSelectorPosField = f;
                    break;
                } catch (NoSuchFieldException ignored) {
                    cls = cls.getSuperclass();
                }
            }
            if (smoothSelectorPosField == null) return;
            try {
                Class<?> cfgCls = Class.forName("io.github.smajloslovakian.smoothscroll.cfg.SmScCfg");
                try {
                    java.lang.reflect.Field f = cfgCls.getDeclaredField("staticSelector");
                    f.setAccessible(true);
                    smoothStaticSelectorField = f;
                } catch (NoSuchFieldException ignored) {}
                try {
                    java.lang.reflect.Field f = cfgCls.getDeclaredField("hotbarSmoothness");
                    f.setAccessible(true);
                    smoothHotbarSmoothnessField = f;
                } catch (NoSuchFieldException ignored) {}
            } catch (Throwable ignored) {}
            smoothScrollActive = true;
        } catch (Throwable ignored) {
            smoothScrollActive = false;
        }
    }

    private static int computeSelectorXPositions(Minecraft mc, int hx, int hw, int selectedSlot, int[] outX) {
        if (selectedSlot < 0 || selectedSlot >= 9) return 0;
        if (hw != HOTBAR_W) {
            outX[0] = hx + selectedSlot * (hw / 9);
            return 1;
        }
        if (mc != null && mc.gui != null && mc.gui.hud != null) {
            Object hud = mc.gui.hud;
            if (!smoothScrollChecked) {
                resolveSmoothScroll(hud);
            }
            if (smoothScrollActive && smoothSelectorPosField != null) {
                try {
                    if (smoothHotbarSmoothnessField != null && smoothHotbarSmoothnessField.getFloat(null) == 0.0f) {
                        outX[0] = hx - 1 + selectedSlot * 20;
                        return 1;
                    }
                    boolean staticSel = smoothStaticSelectorField != null && smoothStaticSelectorField.getBoolean(null);
                    if (staticSel) {
                        outX[0] = hx - 1 + 4 * 20;
                        return 1;
                    }
                    int px = Math.round(smoothSelectorPosField.getFloat(hud));
                    outX[0] = hx - 1 + px;
                    if (px > 160) {
                        outX[1] = hx - 1 + px - 184;
                        return 2;
                    }
                    return 1;
                } catch (Throwable ignored) {}
            }
        }
        outX[0] = hx - 1 + selectedSlot * 20;
        return 1;
    }

    private static void drawSelectedSlotCapGradient(
            GuiGraphicsExtractor g, int hx, int hw, int hy, int[] selXs, int selCount, int selW,
            int rgb, int peakAlpha, float edgeFloor, float power
    ) {
        int clipMin = hx - 1;
        int clipMax = hx + hw + 1;
        for (int i = 0; i < selCount; i++) {
            int start = Math.max(clipMin, selXs[i]);
            int end = Math.min(clipMax, selXs[i] + selW);
            if (end > start) {
                drawHorizontalGradientSlice(g, hx, hw, start, end - start, hy - 1, rgb, peakAlpha, edgeFloor, power);
            }
        }
    }

    private static void drawHotbarOnlyIndicator(
            GuiGraphicsExtractor g, int hx, int hy, int hw, int hh, int[] selXs, int selCount,
            AtomConfig cfg, float speakA, float muteA, float deafenA, boolean camOn, long now
    ) {
        int hLen = Math.min(18, Math.max(10, hw / 10));
        int vLen = Math.min(11, Math.max(7, hh / 2));
        float mult = Math.max(0.30f, Math.min(2.0f, cfg.hudIntensity));
        int selW = (hw == HOTBAR_W) ? 24 : (hw / 9);

        float deafS = cfg.hudMuteTint ? smoothstep(deafenA) : 0.0f;
        float muteS = cfg.hudMuteTint ? smoothstep(muteA) * (1.0f - deafS) : 0.0f;
        float speakS = cfg.hudSpeakGlow ? smoothstep(speakA) * (1.0f - deafS) * (1.0f - muteS) : 0.0f;

        if (speakS > 0.005f) {
            float wave = 0.86f + 0.14f * (float) Math.sin(now / 180.0);
            float strength = Math.min(1.0f, speakS * wave);
            // Smooth 64-step emerald core + soft center mint highlight + 2-layer outer bloom
            drawHorizontalGradientRect(g, hx, hy, hw, 1, 0x3BFF7A, scaledAlpha(230 * strength, mult), 0.22f, 1.15f);
            drawHorizontalGradientRect(g, hx, hy, hw, 1, 0xB8FFD4, scaledAlpha(120 * strength, mult), 0.0f, 2.8f);
            drawHorizontalGradientRect(g, hx, hy + hh - 1, hw, 1, 0x24E062, scaledAlpha(205 * strength, mult), 0.20f, 1.15f);
            drawHorizontalGradientRect(g, hx, hy - 1, hw, 1, 0x3BFF7A, scaledAlpha(105 * strength, mult), 0.10f, 1.35f);
            drawHorizontalGradientRect(g, hx, hy - 2, hw, 1, 0x22FF66, scaledAlpha(38 * strength, mult), 0.0f, 1.7f);
            drawHorizontalGradientRect(g, hx, hy + hh, hw, 1, 0x1FDD55, scaledAlpha(85 * strength, mult), 0.10f, 1.35f);
            if (selCount > 0) {
                drawSelectedSlotCapGradient(g, hx, hw, hy, selXs, selCount, selW, 0x3BFF7A, scaledAlpha(230 * strength, mult), 0.22f, 1.15f);
                drawSelectedSlotCapGradient(g, hx, hw, hy, selXs, selCount, selW, 0xB8FFD4, scaledAlpha(120 * strength, mult), 0.0f, 2.8f);
            }
        }
        if (muteS > 0.005f) {
            drawHorizontalGradientRect(g, hx, hy, hw, 1, 0xFF5252, scaledAlpha(185 * muteS, mult), 0.04f, 1.85f);
            drawHorizontalGradientRect(g, hx, hy, hw, 1, 0xFFAAAA, scaledAlpha(72 * muteS, mult), 0.0f, 3.0f);
            drawHorizontalGradientRect(g, hx, hy + hh - 1, hw, 1, 0xE84040, scaledAlpha(155 * muteS, mult), 0.04f, 1.85f);
            drawHorizontalGradientRect(g, hx, hy - 1, hw, 1, 0xFF4040, scaledAlpha(58 * muteS, mult), 0.0f, 2.0f);
            drawHorizontalGradientRect(g, hx, hy + hh, hw, 1, 0xDD3333, scaledAlpha(44 * muteS, mult), 0.0f, 2.0f);
            if (selCount > 0) {
                drawSelectedSlotCapGradient(g, hx, hw, hy, selXs, selCount, selW, 0xFF5252, scaledAlpha(185 * muteS, mult), 0.04f, 1.85f);
                drawSelectedSlotCapGradient(g, hx, hw, hy, selXs, selCount, selW, 0xFFAAAA, scaledAlpha(72 * muteS, mult), 0.0f, 3.0f);
            }
        }
        if (deafS > 0.005f) {
            // Smooth cross-faded dual-tone amber + crimson border for All Sound OFF
            drawHorizontalGradientRect(g, hx, hy, hw, 1, 0xFFB02E, scaledAlpha(195 * deafS, mult), 0.22f, 1.2f);
            drawHorizontalGradientRect(g, hx, hy, hw, 1, 0xFFE299, scaledAlpha(95 * deafS, mult), 0.0f, 2.8f);
            drawHorizontalGradientRect(g, hx, hy + hh - 1, hw, 1, 0xE88A18, scaledAlpha(170 * deafS, mult), 0.20f, 1.2f);
            drawHorizontalGradientRect(g, hx, hy - 1, hw, 1, 0xFF5533, scaledAlpha(68 * deafS, mult), 0.08f, 1.4f);
            drawHorizontalGradientRect(g, hx, hy + hh, hw, 1, 0xCC3333, scaledAlpha(52 * deafS, mult), 0.08f, 1.4f);
            if (selCount > 0) {
                drawSelectedSlotCapGradient(g, hx, hw, hy, selXs, selCount, selW, 0xFFB02E, scaledAlpha(195 * deafS, mult), 0.22f, 1.2f);
                drawSelectedSlotCapGradient(g, hx, hw, hy, selXs, selCount, selW, 0xFFE299, scaledAlpha(95 * deafS, mult), 0.0f, 2.8f);
            }

            // Top-left amber L-bracket mirroring the camera's top-right red bracket
            int coreA = scaledAlpha(235 * deafS, mult);
            int glowA = scaledAlpha(80 * deafS, mult);
            g.fill(hx - 1, hy - 1, hx + hLen, hy, (glowA << 24) | 0xFF8800);
            g.fill(hx - 1, hy - 1, hx, hy + vLen, (glowA << 24) | 0xFF8800);
            g.fill(hx, hy, hx + hLen, hy + 1, (coreA << 24) | 0xFFBB33);
            g.fill(hx, hy, hx + 1, hy + vLen, (coreA << 24) | 0xFFBB33);
            g.fill(hx, hy, hx + 2, hy + 2, (coreA << 24) | 0xFFDD77);
        }

        // Top-right animated crimson camera viewfinder L-bracket
        if (camOn && cfg.hudBlinkRecDot) {
            float pulse = 0.25f + 0.75f * (0.5f + 0.5f * (float) Math.sin(now / 260.0));
            int coreA = scaledAlpha(245 * pulse, mult);
            int glowA = scaledAlpha(78 * pulse, mult);

            g.fill(hx + hw - hLen, hy - 1, hx + hw + 1, hy, (glowA << 24) | 0xFF3344);
            g.fill(hx + hw, hy - 1, hx + hw + 1, hy + vLen, (glowA << 24) | 0xFF3344);

            g.fill(hx + hw - hLen, hy, hx + hw, hy + 1, (coreA << 24) | 0xFF4D5E);
            g.fill(hx + hw - 1, hy, hx + hw, hy + vLen, (coreA << 24) | 0xFF4D5E);
            g.fill(hx + hw - 2, hy, hx + hw, hy + 2, (coreA << 24) | 0xFF8C96);
        }
    }

    private static void drawHorizontalGradientLine(
            GuiGraphicsExtractor g, int x, int y, int w, int rgb, int peakAlpha
    ) {
        drawHorizontalGradientRect(g, x, y, w, 1, rgb, peakAlpha, 0.25f, 1.0f);
    }

    private static void drawHorizontalGradientRect(
            GuiGraphicsExtractor g, int x, int y, int w, int h, int rgb, int peakAlpha, float edgeFloor, float power
    ) {
        if (peakAlpha <= 0 || w <= 0 || h <= 0) return;
        int segs = Math.min(w, 12);
        for (int i = 0; i < segs; i++) {
            int sx = x + (i * w) / segs;
            int ex = x + ((i + 1) * w) / segs;
            float norm = ((i + 0.5f) / segs) * 2.0f - 1.0f;
            float center = Math.max(0.0f, 1.0f - norm * norm);
            float shaped = (float) Math.pow(center, power);
            float weight = edgeFloor + (1.0f - edgeFloor) * shaped;
            int a = Math.max(0, Math.min(255, Math.round(peakAlpha * weight)));
            if (a > 0 && ex > sx) {
                g.fill(sx, y, ex, y + h, (a << 24) | rgb);
            }
        }
    }

    private static void drawHorizontalGradientSlice(
            GuiGraphicsExtractor g, int barX, int barW, int sliceX, int sliceW, int y,
            int rgb, int peakAlpha, float edgeFloor, float power
    ) {
        if (peakAlpha <= 0 || barW <= 0 || sliceW <= 0) return;
        int segs = Math.min(sliceW, 4);
        for (int i = 0; i < segs; i++) {
            int sx = sliceX + (i * sliceW) / segs;
            int ex = sliceX + ((i + 1) * sliceW) / segs;
            float norm = (((sx + ex) * 0.5f - barX) / barW) * 2.0f - 1.0f;
            float center = Math.max(0.0f, 1.0f - norm * norm);
            float shaped = (float) Math.pow(center, power);
            float weight = edgeFloor + (1.0f - edgeFloor) * shaped;
            int a = Math.max(0, Math.min(255, Math.round(peakAlpha * weight)));
            if (a > 0 && ex > sx) {
                g.fill(sx, y, ex, y + 1, (a << 24) | (rgb & 0x00FFFFFF));
            }
        }
    }

    private static float smoothstep(float t) {
        t = Math.max(0.0f, Math.min(1.0f, t));
        return t * t * (3.0f - 2.0f * t);
    }

    private static int scaledAlpha(float base, float mult) {
        return Math.max(0, Math.min(255, Math.round(base * mult)));
    }

    private static void drawActivityGlowBar(
            GuiGraphicsExtractor g, int x, int y, int w,
            AtomConfig cfg, float speakA, float muteA, float deafenA, long now
    ) {
        float mult = Math.max(0.30f, Math.min(2.0f, cfg.hudIntensity));
        float deafS = cfg.hudMuteTint ? smoothstep(deafenA) : 0.0f;
        float muteS = cfg.hudMuteTint ? smoothstep(muteA) * (1.0f - deafS) : 0.0f;
        float speakS = cfg.hudSpeakGlow ? smoothstep(speakA) * (1.0f - deafS) * (1.0f - muteS) : 0.0f;

        if (speakS > 0.005f) {
            float wave = 0.80f + 0.20f * (float) Math.sin(now / 180.0);
            int coreAlpha = scaledAlpha(200 * speakS * wave, mult);
            int auraAlpha = scaledAlpha(80 * speakS * wave, mult);
            drawHorizontalGradientLine(g, x, y, w, 0x2BFF66, coreAlpha);
            drawHorizontalGradientLine(g, x, y - 1, w, 0x2BFF66, auraAlpha);
            drawHorizontalGradientLine(g, x, y + 1, w, 0x22CC44, auraAlpha);
        }
        if (muteS > 0.005f) {
            drawHorizontalGradientRect(g, x, y, w, 1, 0xFF5252, scaledAlpha(155 * muteS, mult), 0.0f, 1.8f);
            drawHorizontalGradientRect(g, x, y - 1, w, 1, 0xFF3B3B, scaledAlpha(45 * muteS, mult), 0.0f, 2.0f);
        }
        if (deafS > 0.005f) {
            drawHorizontalGradientLine(g, x, y, w, 0xFFAA22, scaledAlpha(170 * deafS, mult));
            drawHorizontalGradientLine(g, x, y + 1, w, 0xFF4444, scaledAlpha(70 * deafS, mult));
        }
    }

    private static void drawIcons(
            GuiGraphicsExtractor g, int x, int y, int size, int gap,
            AtomConfig cfg, boolean showCamIcon, boolean micMutedOnly, boolean deafened, boolean camOn,
            float speakA, float muteA, float deafenA, long now
    ) {
        int cx = x;
        if (cfg.hudShowMic) {
            int iconId = (deafened || micMutedOnly) ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC;
            int iconTint = 0xFFFFFFFF;
            int shadowTint = 0x99000000;
            if (deafened && cfg.hudMuteTint) {
                iconTint = lerpColor(0xFFFFFFFF, 0xFFFFBB66, deafenA);
                shadowTint = 0x99401800;
            } else if (micMutedOnly && cfg.hudMuteTint) {
                iconTint = lerpColor(0xFFFFFFFF, 0xFFFF9A9A, muteA);
                shadowTint = 0x99400000;
            } else if (speakA > 0.02f && cfg.hudSpeakGlow) {
                iconTint = lerpColor(0xFFFFFFFF, 0xFF66FF66, speakA);
                int shA = Math.round(150 * speakA);
                shadowTint = (shA << 24) | 0x1B7A2C;
            }
            AtomUiDraw.drawIcon(g, iconId, cx + 1, y + 1, size, shadowTint);
            AtomUiDraw.drawIcon(g, iconId, cx, y, size, iconTint);
            cx += size + gap;
        }

        if (showCamIcon) {
            int camIcon = camOn ? AtomUiDraw.ICON_VIDEO : AtomUiDraw.ICON_VIDEO_OFF;
            AtomUiDraw.drawIcon(g, camIcon, cx + 1, y + 1, size, 0x99000000);
            AtomUiDraw.drawIcon(g, camIcon, cx, y, size, 0xFFFFFFFF);

            if (camOn && cfg.hudBlinkRecDot) {
                float pulse = 0.35f + 0.65f * (0.5f + 0.5f * (float) Math.sin(now / 260.0));
                int dotSize = Math.max(3, Math.round(size * 0.22f));
                int dx = cx + size - dotSize;
                int dy = y;
                int haloA = Math.round(115 * pulse);
                int coreA = Math.round(255 * pulse);
                g.fill(dx - 1, dy - 1, dx + dotSize + 1, dy + dotSize + 1, (haloA << 24) | 0xFF2222);
                g.fill(dx, dy, dx + dotSize, dy + dotSize, (coreA << 24) | 0xFF4444);
            }
        }
    }

    private static void drawStatusWarningBadges(
            GuiGraphicsExtractor g, int hotbarLeft, int hotbarTop,
            boolean offhand, AtomConfig cfg, int hudIconsWidth,
            AtomHudState hud, boolean inMultiplayer, long now
    ) {
        boolean disconnected = inMultiplayer && !"NONE".equals(hud.activeProtocol) && !hud.udpConnected;
        boolean micErr = hud.micUnavailable;
        boolean camErr = hud.cameraBusy;
        boolean highLoss = hud.udpConnected && hud.packetLossPercent >= 15.0f;
        if (!disconnected && !micErr && !camErr && !highLoss) {
            return;
        }
        float pulse = 0.55f + 0.45f * (0.5f + 0.5f * (float) Math.sin(now / 260.0));
        int leftClearance = (offhand ? 29 : 0)
                + (cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED && !cfg.hudDockRight && hudIconsWidth > 0
                ? hudIconsWidth + 8 : 0);
        int bx = Math.max(4, hotbarLeft - 20 - leftClearance);
        int by = hotbarTop + 4;
        if (disconnected) {
            drawDisconnectedPlugIcon(g, bx, by, pulse);
            bx -= 18;
        }
        if (micErr) {
            drawWarningGlyphBadge(g, bx, by, AtomUiDraw.ICON_MIC_OFF, 0xFFAA33, pulse);
            bx -= 18;
        }
        if (camErr) {
            drawWarningGlyphBadge(g, bx, by, AtomUiDraw.ICON_VIDEO_OFF, 0xFF5555, pulse);
            bx -= 18;
        }
        if (highLoss && bx >= 4) {
            drawLossWarningBadge(g, bx, by, pulse);
        }
    }

    /** Clean floating 14x14 Minecraft-style pixel-art disconnected plug with pulsing crimson slash. */
    private static void drawDisconnectedPlugIcon(GuiGraphicsExtractor g, int x, int y, float pulse) {
        int plug = 0xFFF2F2F2;
        int dark = 0xCC000000;
        // 1px dark outline/shadow
        g.fill(x + 3, y + 1, x + 6, y + 5, dark);
        g.fill(x + 8, y + 1, x + 11, y + 5, dark);
        g.fill(x + 2, y + 4, x + 12, y + 10, dark);
        g.fill(x + 5, y + 9, x + 9, y + 13, dark);
        // Prongs + body + cord
        g.fill(x + 4, y + 1, x + 5, y + 4, plug);
        g.fill(x + 9, y + 1, x + 10, y + 4, plug);
        g.fill(x + 3, y + 4, x + 11, y + 8, plug);
        g.fill(x + 4, y + 8, x + 10, y + 9, plug);
        g.fill(x + 6, y + 9, x + 8, y + 12, plug);
        // Outlined pulsing crimson diagonal slash
        int slashA = Math.round(255 * pulse);
        int slash = (slashA << 24) | 0xFF3B3B;
        int slashShadow = (Math.round(180 * pulse) << 24);
        for (int i = 0; i < 12; i++) {
            int sx = x + 1 + i;
            int sy = y + 12 - i;
            g.fill(sx, sy + 1, sx + 2, sy + 2, slashShadow);
        }
        for (int i = 0; i < 12; i++) {
            int sx = x + 1 + i;
            int sy = y + 12 - i;
            g.fill(sx, sy, sx + 2, sy + 1, slash);
        }
    }

    private static void drawWarningGlyphBadge(
            GuiGraphicsExtractor g, int x, int y, int iconId, int accentRgb, float pulse
    ) {
        int tint = (Math.round(230 * pulse) << 24) | accentRgb;
        AtomUiDraw.drawIcon(g, iconId, x + 1, y + 1, 12, 0xCC000000);
        AtomUiDraw.drawIcon(g, iconId, x, y, 12, tint);
        // Tiny exclamation dot in top-right corner with drop shadow
        int exA = Math.round(255 * pulse);
        g.fill(x + 13, y + 1, x + 15, y + 5, 0xAA000000);
        g.fill(x + 13, y + 6, x + 15, y + 8, 0xAA000000);
        g.fill(x + 12, y, x + 14, y + 4, (exA << 24) | 0xFFCC22);
        g.fill(x + 12, y + 5, x + 14, y + 7, (exA << 24) | 0xFFCC22);
    }

    private static void drawLossWarningBadge(GuiGraphicsExtractor g, int x, int y, float pulse) {
        int amber = (Math.round(240 * pulse) << 24) | 0xFFAA22;
        int dim = 0x77555555;
        g.fill(x + 3, y + 10, x + 5, y + 13, 0xAA000000);
        g.fill(x + 2, y + 9, x + 4, y + 12, amber);
        g.fill(x + 6, y + 6, x + 8, y + 12, dim);
        g.fill(x + 10, y + 3, x + 12, y + 12, dim);
        g.fill(x + 13, y + 1, x + 15, y + 5, 0xAA000000);
        g.fill(x + 13, y + 6, x + 15, y + 8, 0xAA000000);
        g.fill(x + 12, y, x + 14, y + 4, (Math.round(255 * pulse) << 24) | 0xFF4444);
        g.fill(x + 12, y + 5, x + 14, y + 7, (Math.round(255 * pulse) << 24) | 0xFF4444);
    }

    private static void drawGroupMembersHud(GuiGraphicsExtractor g, Minecraft mc, AtomFabricMod mod, AtomConfig cfg) {
        if (!cfg.hudShowGroupMembers || mc.font == null) return;
        var active = mod.groupState().activeGroup();
        if (active == null) return;
        var members = mod.activeGroupMemberHudList();
        if (members.isEmpty()) return;

        Font font = mc.font;
        int maxShow = Math.min(8, members.size());
        int rowH = 13;
        int panelW = 104;
        for (int i = 0; i < maxShow; i++) {
            panelW = Math.max(panelW, Math.min(168, font.width(members.get(i).name()) + 26));
        }
        String header = AtomUiDraw.truncate(font, active.name(), panelW - 14);
        int panelH = 14 + maxShow * rowH + 4;
        boolean placeRight = cfg.hudPosition == AtomConfig.HudPosition.TOP_LEFT;
        int px = placeRight ? (g.guiWidth() - panelW - MARGIN) : MARGIN;
        int py = MARGIN;

        g.fill(px, py, px + panelW, py + panelH, 0x66000000);
        g.text(font, header, px + 6, py + 4, AtomUiDraw.ACCENT_GREEN, true);
        var conn = mc.getConnection();
        int ry = py + 15;
        for (int i = 0; i < maxShow; i++) {
            var m = members.get(i);
            var info = conn != null ? conn.getPlayerInfo(m.uuid()) : null;
            if (info != null) {
                if (m.speaking()) {
                    g.outline(px + 5, ry - 1, 11, 11, 0xFF55FF55);
                }
                net.minecraft.client.gui.components.PlayerFaceExtractor.extractRenderState(g, info.getSkin(), px + 6, ry, 9);
            } else {
                int dotCol = m.speaking() ? 0xFF55FF55 : 0xFF777777;
                g.fill(px + 7, ry + 2, px + 12, ry + 7, dotCol);
            }
            int nameCol = m.speaking() ? AtomUiDraw.TEXT_PRIMARY : AtomUiDraw.TEXT_MUTED;
            g.text(font, AtomUiDraw.truncate(font, m.name(), panelW - 24), px + 19, ry + 1, nameCol, true);
            ry += rowH;
        }
    }

    private static int lerpColor(int a, int b, float t) {
        t = Math.max(0.0f, Math.min(1.0f, t));
        int ar = (a >> 16) & 0xFF, ag = (a >> 8) & 0xFF, ab = a & 0xFF;
        int br = (b >> 16) & 0xFF, bg = (b >> 8) & 0xFF, bb = b & 0xFF;
        int rr = Math.round(ar + (br - ar) * t);
        int rg = Math.round(ag + (bg - ag) * t);
        int rb = Math.round(ab + (bb - ab) * t);
        return 0xFF000000 | (rr << 16) | (rg << 8) | rb;
    }
}
