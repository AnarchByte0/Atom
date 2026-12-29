package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.fabric.render.HeadVideoRenderLayer;
import dev.atom.voice.fabric.render.WebcamTextureManager;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomSlider;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.input.MouseButtonEvent;

import java.util.ArrayList;
import java.util.List;

/**
 * Minimalist Camera tab (`Камера`): live 3D Minecraft player demo with interactive
 * drag/resize webcam frame above the head + clean essential video settings.
 */
public final class CameraTab implements AtomTab {
    private static final String DD_CAMERA = "cam_dev";
    private static final String DD_TRACK = "cam_track";

    private static final int STAGE_W = 186;
    private static final int STAGE_H = 188;
    private static final int ENTITY_SCALE = 44;
    private static final float PX_PER_BLOCK = 35.5f;

    private static final int DRAG_NONE = 0;
    private static final int DRAG_MOVE = 1;
    private static final int DRAG_RESIZE = 2;

    private int dragMode = DRAG_NONE;
    private boolean autoStartedOnOpen = false;
    private double dragStartX;
    private double dragStartY;
    private float startOffsetX;
    private float startHeightOffset;
    private float startScale;

    @Override
    public String title() {
        return I18n.tr("Камера");
    }

    @Override
    public void onDeactivate() {
        dragMode = DRAG_NONE;
        autoStartedOnOpen = false;
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomConfig cfg = mod.config();
        AtomDropdown dd = ctx.dropdown();

        if (!autoStartedOnOpen && mod.isNativeReady() && mod.cameraCount() > 0 && !mod.webcam().isRunning()) {
            autoStartedOnOpen = true;
            mod.setCameraEnabled(true);
        }

        // Compact "Центр" reset button in bottom-right of stage
        ctx.addWidget().accept(AtomButton.textPill(x + STAGE_W - 48, y + STAGE_H - 18, 44, 16,
                () -> I18n.tr("Центр"), false, () -> {
                    cfg.videoOffsetX = 0.0f;
                    cfg.videoHeightOffset = 0.50f;
                    cfg.videoScale = 1.2f;
                    mod.saveConfig();
                }));

        // Right inspector column grouped into two standardized Dark Stone cards (matching General/Sound/Look)
        int cardX = x + STAGE_W + 6;
        int cardW = w - STAGE_W - 6;
        int rx = cardX + 6;
        int rw = cardW - 12;
        int halfW = (rw - 4) / 2;

        // Card 1 (y+2, h=74): Camera toggle + Device + Mode/FPS
        ctx.addWidget().accept(AtomButton.iconToggle(rx, y + 7, rw, 20,
                () -> mod.isCameraEnabled() ? I18n.tr("Камера: ON") : I18n.tr("Камера: OFF"),
                () -> mod.isCameraEnabled() ? AtomUiDraw.ICON_VIDEO : AtomUiDraw.ICON_VIDEO_OFF,
                () -> mod.isCameraEnabled() ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_RED,
                () -> true,
                () -> mod.setCameraEnabled(!mod.isCameraEnabled())));

        int refreshW = 20;
        int camW = rw - refreshW - 4;
        ctx.addWidget().accept(AtomButton.textPill(rx, y + 30, camW, 20,
                () -> (dd.isOpen(DD_CAMERA) ? "▴ " : "▾ ") + I18n.tr("Кам.: ") + mod.currentCameraLabel(),
                true, () -> {
                    List<AtomDropdown.Option> opts = new ArrayList<>();
                    opts.add(new AtomDropdown.Option(I18n.tr("За замовчуванням"), cfg.cameraDeviceIndex == -1,
                            () -> mod.selectCameraDevice(-1)));
                    List<String> cams = mod.cameraDevices();
                    for (int i = 0; i < cams.size(); i++) {
                        final int idx = i;
                        opts.add(new AtomDropdown.Option(cams.get(i), cfg.cameraDeviceIndex == idx,
                                () -> mod.selectCameraDevice(idx)));
                    }
                    dd.toggle(DD_CAMERA, rx, y + 52, Math.max(camW, 170), ctx.screenW(), ctx.screenH(), opts);
                }));

        ctx.addWidget().accept(AtomButton.vectorIcon(rx + rw - refreshW, y + 30, refreshW, 20,
                () -> false, false, AtomUiDraw::drawRefreshIcon, () -> { dd.close(); mod.refreshDevices(); }));

        int fpsW = 48;
        int trackW = rw - fpsW - 4;
        ctx.addWidget().accept(AtomButton.textPill(rx, y + 53, trackW, 20,
                () -> (dd.isOpen(DD_TRACK) ? "▴ " : "▾ ") + I18n.tr("Режим: ") + I18n.tr(cfg.videoTrackMode.label()),
                true, () -> {
                    List<AtomDropdown.Option> opts = new ArrayList<>();
                    for (AtomConfig.VideoTrackMode tm : AtomConfig.VideoTrackMode.values()) {
                        opts.add(new AtomDropdown.Option(I18n.tr(tm.label()), cfg.videoTrackMode == tm, () -> {
                            cfg.videoTrackMode = tm;
                            mod.saveConfig();
                        }));
                    }
                    dd.toggle(DD_TRACK, rx, y + 75, rw, ctx.screenW(), ctx.screenH(), opts);
                }));

        ctx.addWidget().accept(AtomButton.textPill(rx + trackW + 4, y + 53, fpsW, 20,
                () -> cfg.videoMaxFps + " FPS", false,
                () -> { cfg.videoMaxFps = (cfg.videoMaxFps == 15 ? 20 : 15); mod.saveConfig(); }));

        // Card 2 (y+80, h=110): Format/Border + Toggles + Opacity/Distance sliders
        ctx.addWidget().accept(AtomButton.textPill(rx, y + 85, halfW, 18,
                () -> I18n.tr("Формат: ") + I18n.tr(cfg.videoAspectRatio.label()), false,
                () -> { cfg.videoAspectRatio = cfg.videoAspectRatio.next(); mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.textPill(rx + halfW + 4, y + 85, rw - halfW - 4, 18,
                () -> I18n.tr("Рамка: ") + I18n.tr(cfg.videoBorderStyle.label()), false,
                () -> { cfg.videoBorderStyle = cfg.videoBorderStyle.next(); mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.toggleDot(rx, y + 106, halfW, 18,
                () -> I18n.tr("Дзеркало"), () -> cfg.videoMirrored,
                () -> { cfg.videoMirrored = !cfg.videoMirrored; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(rx + halfW + 4, y + 106, rw - halfW - 4, 18,
                () -> I18n.tr("Своє (F5)"), () -> cfg.showOwnVideoInThirdPerson,
                () -> { cfg.showOwnVideoInThirdPerson = !cfg.showOwnVideoInThirdPerson; mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.toggleDot(rx, y + 127, halfW, 18,
                () -> I18n.tr("Ховати (Shift)"), () -> cfg.hideVideoWhenSneaking,
                () -> { cfg.hideVideoWhenSneaking = !cfg.hideVideoWhenSneaking; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(rx + halfW + 4, y + 127, rw - halfW - 4, 18,
                () -> I18n.tr("Підсвітка"), () -> cfg.videoVoiceGlow,
                () -> { cfg.videoVoiceGlow = !cfg.videoVoiceGlow; mod.saveConfig(); }));

        ctx.addWidget().accept(new AtomSlider(rx, y + 148, rw, 20,
                I18n.tr("Прозорість"),
                () -> (cfg.videoOpacity - 0.3f) / 0.7f,
                () -> Math.round(cfg.videoOpacity * 100) + "%",
                f -> cfg.videoOpacity = 0.3f + (float) (f * 0.7),
                mod::saveConfig));

        ctx.addWidget().accept(new AtomSlider(rx, y + 169, rw, 20,
                I18n.tr("Дистанція"),
                () -> (cfg.videoMaxDistance - 4) / 60.0,
                () -> cfg.videoMaxDistance + I18n.tr(" бл."),
                f -> cfg.videoMaxDistance = 4 + (int) Math.round(f * 60.0),
                mod::saveConfig));
    }

    private int[] computePreviewRect(AtomConfig cfg, int sx, int sy, int mouseX, int mouseY) {
        int headTopY = sy + STAGE_H - 90;
        int centerX = sx + STAGE_W / 2;
        int swayX = 0;
        int swayY = 0;
        if (cfg.videoTrackMode == AtomConfig.VideoTrackMode.FOLLOW_HEAD) {
            float nx = Math.max(-1.0f, Math.min(1.0f, (mouseX - centerX) / 90.0f));
            float ny = Math.max(-1.0f, Math.min(1.0f, (mouseY - headTopY) / 90.0f));
            swayX = Math.round(nx * 8.0f);
            swayY = Math.round(ny * 3.0f);
        }
        // Match HeadVideoRenderLayer 1:1 (halfH = 0.36f * scale => fullH = 0.72f * scale blocks)
        int fh = Math.max(18, Math.round(0.72f * cfg.videoScale * PX_PER_BLOCK));
        int fw = Math.max(18, Math.round(fh * cfg.videoAspectRatio.ratio()));
        int px = centerX + Math.round(cfg.videoOffsetX * PX_PER_BLOCK) + swayX - fw / 2;
        // Match HeadVideoRenderLayer 1:1 (bottom-anchored above head & nametag)
        int py = headTopY - Math.round(cfg.videoHeightOffset * PX_PER_BLOCK) + swayY - fh;
        return new int[]{px, py, fw, fh};
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomConfig cfg = mod.config();
        WebcamTextureManager cam = mod.webcam();

        // Preview stage background (y+2..y+190 matching all other tabs)
        int sy = y + 2;
        AtomUiDraw.drawMcSlot(g, x, sy, STAGE_W, STAGE_H);
        // Right inspector standardized Dark Stone cards
        int cardX = x + STAGE_W + 6;
        int cardW = w - STAGE_W - 6;
        AtomUiDraw.drawMcSlot(g, cardX, y + 2, cardW, 74);
        AtomUiDraw.drawMcSlot(g, cardX, y + 80, cardW, 110);
        int centerX = x + STAGE_W / 2;

        g.enableScissor(x + 2, sy + 2, x + STAGE_W - 2, sy + STAGE_H - 2);
        try {
            for (int gx = x + 24; gx < x + STAGE_W; gx += 24) {
                g.fill(gx, sy + 2, gx + 1, sy + STAGE_H - 2, 0x16FFFFFF);
            }
            for (int gy = sy + 24; gy < sy + STAGE_H; gy += 24) {
                g.fill(x + 2, gy, x + STAGE_W - 2, gy + 1, 0x16FFFFFF);
            }
            boolean nearCenter = Math.abs(cfg.videoOffsetX) < 0.001f;
            int guideColor = (dragMode == DRAG_MOVE && nearCenter) ? 0xAA55FFFF : 0x2E55FFFF;
            g.fill(centerX, sy + 2, centerX + 1, sy + STAGE_H - 2, guideColor);

            // Live 3D Minecraft player model looking toward cursor.
            // Renders ONLY the real 3D HeadVideoRenderLayer (no duplicate 2D overlay).
            Minecraft mc = Minecraft.getInstance();
            if (mc.player != null) {
                HeadVideoRenderLayer.inGuiPreview = true;
                try {
                    McCompat.extractEntityPreview(
                            g, x + 2, sy + 2, x + STAGE_W - 2, sy + STAGE_H - 2,
                            ENTITY_SCALE, 0.65f, (float) mouseX, (float) mouseY, mc.player
                    );
                } finally {
                    HeadVideoRenderLayer.inGuiPreview = false;
                }
            }

        } finally {
            g.disableScissor();
        }

        // Only show status badge when camera is busy or OFF (no green LIVE spam)
        if (!cam.isLive()) {
            int badgeColor = (cam.isBusy() || cam.isRunning()) ? AtomUiDraw.ACCENT_AMBER : AtomUiDraw.TEXT_MUTED;
            String badge = cam.isBusy() ? I18n.tr("● Камера зайнята") : (cam.isRunning() ? "○ ..." : "○ OFF");
            g.fill(x + 4, sy + 4, x + 10 + font.width(badge), sy + 16, 0xBB101010);
            g.text(font, badge, x + 7, sy + 6, badgeColor, true);
        }

        // Compact scale readout in bottom-left of stage
        String coords = String.format("%.2fx", cfg.videoScale);
        g.fill(x + 4, sy + STAGE_H - 18, x + 10 + font.width(coords), sy + STAGE_H - 5, 0xBB101010);
        g.text(font, coords, x + 7, sy + STAGE_H - 15, AtomUiDraw.BORDER_ACCENT, true);
    }

    @Override
    public boolean mouseClicked(Context ctx, MouseButtonEvent event, boolean doubleClick, int x, int y, int w, int h) {
        if (event.button() != 0) return false;
        double mx = event.x();
        double my = event.y();
        if (!AtomUiDraw.hit(mx, my, x, y, STAGE_W, STAGE_H)) return false;

        AtomConfig cfg = ctx.mod().config();
        int[] r = computePreviewRect(cfg, x, y, (int) mx, (int) my);
        int px = r[0], py = r[1], fw = r[2], fh = r[3];

        if (doubleClick && AtomUiDraw.hit(mx, my, px, py, fw, fh)) {
            cfg.videoOffsetX = 0.0f;
            cfg.videoHeightOffset = 0.50f;
            cfg.videoScale = 1.2f;
            dragMode = DRAG_NONE;
            ctx.mod().saveConfig();
            return true;
        }

        dragStartX = mx;
        dragStartY = my;
        startOffsetX = cfg.videoOffsetX;
        startHeightOffset = cfg.videoHeightOffset;
        startScale = cfg.videoScale;

        if (AtomUiDraw.hit(mx, my, px + fw - 8, py + fh - 8, 16, 16)) {
            dragMode = DRAG_RESIZE;
            return true;
        }
        if (AtomUiDraw.hit(mx, my, px, py, fw, fh)) {
            dragMode = DRAG_MOVE;
            return true;
        }
        int centerX = x + STAGE_W / 2;
        int headTopY = y + STAGE_H - 90;
        float newOffX = clamp((float) ((mx - centerX) / PX_PER_BLOCK), -1.0f, 1.0f);
        cfg.videoOffsetX = Math.abs(newOffX) < 0.05f ? 0.0f : newOffX;
        cfg.videoHeightOffset = clamp((float) ((headTopY - (my + fh / 2.0)) / PX_PER_BLOCK), 0.05f, 1.20f);
        startOffsetX = cfg.videoOffsetX;
        startHeightOffset = cfg.videoHeightOffset;
        dragMode = DRAG_MOVE;
        return true;
    }

    @Override
    public boolean mouseDragged(Context ctx, MouseButtonEvent event, double dx, double dy, int x, int y, int w, int h) {
        if (dragMode == DRAG_NONE) return false;
        AtomConfig cfg = ctx.mod().config();
        double totalX = event.x() - dragStartX;
        double totalY = event.y() - dragStartY;
        if (dragMode == DRAG_MOVE) {
            float newOffsetX = clamp(startOffsetX + (float) (totalX / PX_PER_BLOCK), -1.0f, 1.0f);
            cfg.videoOffsetX = Math.abs(newOffsetX) < 0.05f ? 0.0f : newOffsetX;
            cfg.videoHeightOffset = clamp(startHeightOffset - (float) (totalY / PX_PER_BLOCK), 0.05f, 1.20f);
        } else if (dragMode == DRAG_RESIZE) {
            float delta = (float) ((totalX + totalY) * 0.01);
            cfg.videoScale = clamp(startScale + delta, 0.40f, 1.80f);
        }
        return true;
    }

    @Override
    public boolean mouseReleased(Context ctx, MouseButtonEvent event) {
        if (dragMode != DRAG_NONE) {
            dragMode = DRAG_NONE;
            ctx.mod().saveConfig();
            return true;
        }
        return false;
    }

    @Override
    public boolean mouseScrolled(Context ctx, double mx, double my, double scrollY, int x, int y, int w, int h) {
        if (AtomUiDraw.hit(mx, my, x, y, STAGE_W, STAGE_H)) {
            AtomConfig cfg = ctx.mod().config();
            cfg.videoScale = clamp(cfg.videoScale + (scrollY > 0 ? 0.05f : -0.05f), 0.40f, 1.80f);
            ctx.mod().saveConfig();
            return true;
        }
        return false;
    }

    private static float clamp(float v, float min, float max) {
        return Math.max(min, Math.min(max, v));
    }
}
