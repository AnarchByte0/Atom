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
 * hardware toggles (Mic / Sound / Camera), main volume sliders,
 * PTT/Denoiser/REC quick toggles, Mic Test, and Keybinds.
 */
public final class GeneralQuickTab implements AtomTab {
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

        // Row 1: Quick hardware toggles (Mic / Sound / optional Camera)
        int r1Y = y + 6;
        if (mod.isVideoSupportedOnServer()) {
            int bw = (w - gap * 2) / 3;
            ctx.addWidget().accept(AtomButton.iconToggle(x, r1Y, bw, 22,
                    () -> hud.micMuted ? I18n.tr("Мікрофон: OFF") : I18n.tr("Мікрофон: ON"),
                    () -> hud.micMuted ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC,
                    () -> hud.micMuted ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleMicMute)
                    .withEnabled(() -> !hud.deafened));
            ctx.addWidget().accept(AtomButton.iconToggle(x + bw + gap, r1Y, bw, 22,
                    () -> hud.deafened ? I18n.tr("Звук: OFF") : I18n.tr("Звук: ON"),
                    () -> hud.deafened ? AtomUiDraw.ICON_HEADPHONE_OFF : AtomUiDraw.ICON_HEADPHONES,
                    () -> hud.deafened ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleDeafen));
            ctx.addWidget().accept(AtomButton.iconToggle(x + (bw + gap) * 2, r1Y, w - (bw + gap) * 2, 22,
                    () -> mod.isCameraEnabled() ? I18n.tr("Камера: ON") : I18n.tr("Камера: OFF"),
                    () -> mod.isCameraEnabled() ? AtomUiDraw.ICON_VIDEO : AtomUiDraw.ICON_VIDEO_OFF,
                    () -> mod.isCameraEnabled() ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_RED,
                    () -> true,
                    () -> mod.setCameraEnabled(!mod.isCameraEnabled())));
        } else {
            int bw = (w - gap) / 2;
            ctx.addWidget().accept(AtomButton.iconToggle(x, r1Y, bw, 22,
                    () -> hud.micMuted ? I18n.tr("Мікрофон: OFF") : I18n.tr("Мікрофон: ON"),
                    () -> hud.micMuted ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC,
                    () -> hud.micMuted ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleMicMute)
                    .withEnabled(() -> !hud.deafened));
            ctx.addWidget().accept(AtomButton.iconToggle(x + bw + gap, r1Y, w - bw - gap, 22,
                    () -> hud.deafened ? I18n.tr("Звук: OFF") : I18n.tr("Звук: ON"),
                    () -> hud.deafened ? AtomUiDraw.ICON_HEADPHONE_OFF : AtomUiDraw.ICON_HEADPHONES,
                    () -> hud.deafened ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> true,
                    mod::toggleDeafen));
        }

        // Row 2: Two main volume sliders
        int r2Y = y + 38;
        int halfW = (w - gap) / 2;
        ctx.addWidget().accept(new AtomSlider(x, r2Y, halfW, 22,
                I18n.tr("Мікрофон"),
                () -> cfg.microphoneGain / 2.0,
                () -> Math.round(cfg.microphoneGain * 100) + "%",
                f -> { cfg.microphoneGain = (float) (f * 2.0); mod.syncLoopbackParams(); },
                mod::saveConfig));
        ctx.addWidget().accept(new AtomSlider(x + halfW + gap, r2Y, w - halfW - gap, 22,
                I18n.tr("Гучність"),
                () -> cfg.masterVolume / 2.0,
                () -> Math.round(cfg.masterVolume * 100) + "%",
                f -> { cfg.masterVolume = (float) (f * 2.0); mod.syncLoopbackParams(); },
                mod::saveConfig));

        // Row 3: Quick mode toggles (PTT/Voice, RNNoise, WAV Recording)
        int r3Y = y + 70;
        int thirdW = (w - gap * 2) / 3;
        ctx.addWidget().accept(AtomButton.toggleDot(x, r3Y, thirdW, 20,
                () -> cfg.pushToTalk ? I18n.tr("Клавіша") : I18n.tr("Голос"),
                () -> cfg.pushToTalk,
                () -> {
                    cfg.pushToTalk = !cfg.pushToTalk;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        ctx.addWidget().accept(AtomButton.toggleDot(x + thirdW + gap, r3Y, thirdW, 20,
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
        ctx.addWidget().accept(AtomButton.danger(x + (thirdW + gap) * 2, r3Y, w - (thirdW + gap) * 2, 20,
                () -> mod.isRecording() ? I18n.tr("Зупинити запис") : I18n.tr("Запис WAV"),
                mod::isRecording,
                mod::toggleRecording)
                .withEnabled(() -> mod.isRecording() || mod.isRecordingAllowed()));

        // Row 4: Mic test & Keybinds
        int r4Y = y + 100;
        ctx.addWidget().accept(AtomButton.danger(x, r4Y, halfW, 20,
                () -> mod.isMicTesting() ? I18n.tr("Зупинити") : I18n.tr("Тест мікро"),
                mod::isMicTesting,
                mod::toggleMicTest)
                .withEnabled(() -> mod.isMicTesting() || mod.canTestMic()));
        ctx.addWidget().accept(AtomButton.textPill(x + halfW + gap, r4Y, w - halfW - gap, 20,
                () -> I18n.tr("Клавіші..."), false, () -> {
                    Minecraft mc = Minecraft.getInstance();
                    mc.setScreenAndShow(new AtomKeyBindsScreen(mc.gui.screen()));
                }));
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomConfig cfg = mod.config();

        // Live VU meter bar
        int barY = y + 128;
        AtomUiDraw.drawMcSlot(g, x, barY, w, 12);
        float level = mod.pollLiveVuLevel();
        float speechProb = cfg.pushToTalk ? 1.0f : mod.pollSpeechProbability();
        float activeThr = cfg.voiceActivationAuto ? 0.015f : cfg.vadThreshold;
        boolean aboveThr = level >= activeThr;
        boolean isSpeech = cfg.pushToTalk || speechProb >= 0.45f;
        int fillW = Math.round((w - 4) * Math.max(0f, Math.min(1f, level)));
        if (fillW > 0) {
            int barColor = (aboveThr && isSpeech)
                    ? AtomUiDraw.ACCENT_GREEN
                    : (aboveThr ? AtomUiDraw.ACCENT_AMBER : 0xFF707888);
            g.fill(x + 2, barY + 2, x + 2 + fillW, barY + 10, barColor);
        }
        String badge = (aboveThr && isSpeech) ? I18n.tr("Голос") : (aboveThr ? I18n.tr("Шум") : I18n.tr("Тиша"));
        int badgeColor = (aboveThr && isSpeech) ? 0xFF66FF88 : (aboveThr ? 0xFFFFBB33 : AtomUiDraw.TEXT_MUTED);
        g.text(font, badge, x + w - font.width(badge) - 4, barY + 2, badgeColor, true);

        // Compact info strip (current mic device + active group)
        int infoY = y + 148;
        AtomUiDraw.drawMcSlot(g, x, infoY, w, 36);
        String micLine = I18n.tr("Вхід: ") + mod.currentInputDeviceLabel();
        var activeGroup = mod.groupState().activeGroup();
        String grpLine = activeGroup != null
                ? (I18n.tr("Група") + ": " + activeGroup.name())
                : I18n.tr("Група: —");
        g.text(font, AtomUiDraw.truncate(font, micLine, w - 12), x + 6, infoY + 7, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, AtomUiDraw.truncate(font, grpLine, w - 12), x + 6, infoY + 20,
                activeGroup != null ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.TEXT_MUTED, true);
    }
}
