package dev.atom.voice.fabric.ui;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.I18n;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomSlider;
import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/**
 * Everyday quick-access tab (`Загальні`) opened by default:
 * Card 1: Hardware toggles (Mic / Sound / optional Camera) + main volume sliders.
 * Card 2: Activation mode, RNNoise, Mic test + live device label & VU meter.
 * Footer row: WAV recording & Keybinds.
 */
public final class GeneralQuickTab implements AtomTab {
    private static final int CARD_PAD = 8;
    private static final int CARD1_Y = 2;
    private static final int CARD1_H = 68;
    private static final int CARD2_Y = 76;
    private static final int CARD2_H = 74;
    private static final int FOOTER_Y = 158;

    @Override
    public String title() {
        return I18n.tr("Загальні");
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomHudState hud = mod.client().hud;
        AtomConfig cfg = mod.config();
        int gap = 6;
        int cx = x + CARD_PAD;
        int cw = w - CARD_PAD * 2;
        int halfW = (cw - gap) / 2;
        int thirdW = (cw - gap * 2) / 3;

        // Card 1, Row 1: Quick hardware toggles (Mic / Sound / optional Camera)
        int r1Y = y + CARD1_Y + 6;
        if (mod.isVideoSupportedOnServer()) {
            ctx.addWidget().accept(AtomButton.iconToggle(cx, r1Y, thirdW, 22,
                    () -> hud.micMuted ? I18n.tr("Мікрофон: OFF") : I18n.tr("Мікрофон: ON"),
                    () -> hud.micMuted ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC,
                    () -> hud.micMuted ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleMicMute)
                    .withEnabled(() -> !hud.deafened));
            ctx.addWidget().accept(AtomButton.iconToggle(cx + thirdW + gap, r1Y, thirdW, 22,
                    () -> hud.deafened ? I18n.tr("Звук: OFF") : I18n.tr("Звук: ON"),
                    () -> hud.deafened ? AtomUiDraw.ICON_HEADPHONE_OFF : AtomUiDraw.ICON_HEADPHONES,
                    () -> hud.deafened ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleDeafen));
            ctx.addWidget().accept(AtomButton.iconToggle(cx + (thirdW + gap) * 2, r1Y, cw - (thirdW + gap) * 2, 22,
                    () -> mod.isCameraEnabled() ? I18n.tr("Камера: ON") : I18n.tr("Камера: OFF"),
                    () -> mod.isCameraEnabled() ? AtomUiDraw.ICON_VIDEO : AtomUiDraw.ICON_VIDEO_OFF,
                    () -> mod.isCameraEnabled() ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_RED,
                    () -> true,
                    () -> mod.setCameraEnabled(!mod.isCameraEnabled())));
        } else {
            ctx.addWidget().accept(AtomButton.iconToggle(cx, r1Y, halfW, 22,
                    () -> hud.micMuted ? I18n.tr("Мікрофон: OFF") : I18n.tr("Мікрофон: ON"),
                    () -> hud.micMuted ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC,
                    () -> hud.micMuted ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleMicMute)
                    .withEnabled(() -> !hud.deafened));
            ctx.addWidget().accept(AtomButton.iconToggle(cx + halfW + gap, r1Y, cw - halfW - gap, 22,
                    () -> hud.deafened ? I18n.tr("Звук: OFF") : I18n.tr("Звук: ON"),
                    () -> hud.deafened ? AtomUiDraw.ICON_HEADPHONE_OFF : AtomUiDraw.ICON_HEADPHONES,
                    () -> hud.deafened ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleDeafen));
        }

        // Card 1, Row 2: Main volume sliders aligned directly below their toggles
        int r2Y = y + CARD1_Y + 36;
        ctx.addWidget().accept(new AtomSlider(cx, r2Y, halfW, 22,
                I18n.tr("Мікрофон"),
                () -> cfg.microphoneGain / 2.0,
                () -> Math.round(cfg.microphoneGain * 100) + "%",
                f -> { cfg.microphoneGain = (float) (f * 2.0); mod.syncLoopbackParams(); },
                mod::saveConfig));
        ctx.addWidget().accept(new AtomSlider(cx + halfW + gap, r2Y, cw - halfW - gap, 22,
                I18n.tr("Гучність"),
                () -> cfg.masterVolume / 2.0,
                () -> Math.round(cfg.masterVolume * 100) + "%",
                f -> { cfg.masterVolume = (float) (f * 2.0); mod.syncLoopbackParams(); },
                mod::saveConfig));

        // Card 2, Row 1: Activation mode (always highlighted), RNNoise, and Mic Test
        int c2r1Y = y + CARD2_Y + 6;
        ctx.addWidget().accept(AtomButton.toggleDot(cx, c2r1Y, thirdW, 20,
                () -> cfg.pushToTalk ? I18n.tr("Клавіша") : I18n.tr("Голос"),
                () -> true,
                () -> {
                    cfg.pushToTalk = !cfg.pushToTalk;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        ctx.addWidget().accept(AtomButton.toggleDot(cx + thirdW + gap, c2r1Y, thirdW, 20,
                () -> "RNNoise",
                () -> cfg.denoiserMode != AtomHudState.DenoiserMode.OFF,
                () -> {
                    AtomHudState.DenoiserMode next = cfg.denoiserMode == AtomHudState.DenoiserMode.OFF
                            ? AtomHudState.DenoiserMode.RNNOISE
                            : AtomHudState.DenoiserMode.OFF;
                    cfg.denoiserMode = next;
                    hud.denoiserMode = next;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        ctx.addWidget().accept(AtomButton.danger(cx + (thirdW + gap) * 2, c2r1Y, cw - (thirdW + gap) * 2, 20,
                () -> mod.isMicTesting() ? I18n.tr("Зупинити") : I18n.tr("Тест мікро"),
                mod::isMicTesting,
                mod::toggleMicTest)
                .withEnabled(() -> mod.isMicTesting() || mod.canTestMic()));

        // Footer Row: WAV Recording & Keybinds
        int fullHalfW = (w - gap) / 2;
        int footY = y + FOOTER_Y;
        ctx.addWidget().accept(AtomButton.danger(x, footY, fullHalfW, 20,
                () -> mod.isRecording() ? I18n.tr("Зупинити запис") : I18n.tr("Запис WAV"),
                mod::isRecording,
                mod::toggleRecording)
                .withEnabled(() -> mod.isRecording() || mod.isRecordingAllowed()));
        ctx.addWidget().accept(AtomButton.textPill(x + fullHalfW + gap, footY, w - fullHalfW - gap, 20,
                () -> I18n.tr("Клавіші..."), false, () -> {
                    Minecraft mc = Minecraft.getInstance();
                    mc.setScreenAndShow(new AtomKeyBindsScreen(mc.gui.screen()));
                }));
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomConfig cfg = mod.config();
        int cx = x + CARD_PAD;
        int cw = w - CARD_PAD * 2;

        // Card containers drawn behind widgets
        AtomUiDraw.drawMcSlot(g, x, y + CARD1_Y, w, CARD1_H);
        AtomUiDraw.drawMcSlot(g, x, y + CARD2_Y, w, CARD2_H);

        // Card 2: Input device label + live status badge + VU meter bar
        float level = mod.pollLiveVuLevel();
        float speechProb = cfg.pushToTalk ? 1.0f : mod.pollSpeechProbability();
        float activeThr = cfg.voiceActivationAuto ? 0.015f : cfg.vadThreshold;
        boolean aboveThr = level >= activeThr;
        boolean isSpeech = cfg.pushToTalk || speechProb >= 0.45f;
        String badge = (aboveThr && isSpeech) ? I18n.tr("Голос") : (aboveThr ? I18n.tr("Шум") : I18n.tr("Тиша"));
        int badgeColor = (aboveThr && isSpeech) ? 0xFF66FF88 : (aboveThr ? 0xFFFFBB33 : AtomUiDraw.TEXT_MUTED);
        int badgeW = font.width(badge);

        int labelY = y + CARD2_Y + 34;
        String micLine = I18n.tr("Вхід: ") + mod.currentInputDeviceLabel();
        g.text(font, AtomUiDraw.truncate(font, micLine, cw - badgeW - 8), cx, labelY, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, badge, cx + cw - badgeW, labelY, badgeColor, true);

        int barY = y + CARD2_Y + 48;
        int barH = 12;
        AtomUiDraw.drawMcSlot(g, cx, barY, cw, barH);
        int fillW = Math.round((cw - 4) * Math.max(0f, Math.min(1f, level)));
        if (fillW > 0) {
            int barColor = (aboveThr && isSpeech)
                    ? AtomUiDraw.ACCENT_GREEN
                    : (aboveThr ? AtomUiDraw.ACCENT_AMBER : 0xFF707888);
            g.fill(cx + 2, barY + 2, cx + 2 + fillW, barY + barH - 2, barColor);
        }

        // Subtle inline group hint only when actively inside a group
        var activeGroup = mod.groupState().activeGroup();
        if (activeGroup != null) {
            String grpLine = I18n.tr("Група") + ": " + activeGroup.name();
            g.text(font, AtomUiDraw.truncate(font, grpLine, cw), cx, y + CARD2_Y + 63, AtomUiDraw.ACCENT_GREEN, true);
        }
    }
}
