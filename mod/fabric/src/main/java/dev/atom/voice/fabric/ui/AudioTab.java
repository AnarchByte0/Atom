package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomSlider;
import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

import java.util.ArrayList;
import java.util.List;

/**
 * Dedicated Audio settings tab (`Звук`): mic/sound toggles, mic test + VU meter,
 * device pickers, gain/volume/VAD sliders, denoiser, and activation mode.
 * All hotkeys (including 2-key / 3-key combos) are configured in vanilla Controls -> Atom.
 */
public final class AudioTab implements AtomTab {
    private static final String DD_INPUT = "audio_in";
    private static final String DD_OUTPUT = "audio_out";

    @Override
    public String title() {
        return I18n.tr("Звук");
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomHudState hud = mod.client().hud;
        AtomConfig cfg = mod.config();
        AtomDropdown dd = ctx.dropdown();

        // Row 1: 2 unified audio hardware toggles (y+4, h=20, w=195 matching CameraTab)
        int btnY = y + 4;
        int btnW = (w - 6) / 2;

        ctx.addWidget().accept(AtomButton.iconToggle(x, btnY, btnW, 20,
                () -> hud.micMuted ? I18n.tr("Мікрофон: OFF") : I18n.tr("Мікрофон: ON"),
                () -> hud.micMuted ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC,
                () -> hud.micMuted ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                () -> true,
                mod::toggleMicMute)
                .withEnabled(() -> !hud.deafened));

        ctx.addWidget().accept(AtomButton.iconToggle(x + btnW + 6, btnY, w - btnW - 6, 20,
                () -> hud.deafened ? I18n.tr("Звук: OFF") : I18n.tr("Звук: ON"),
                () -> hud.deafened ? AtomUiDraw.ICON_HEADPHONE_OFF : AtomUiDraw.ICON_HEADPHONES,
                () -> hud.deafened ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                () -> true,
                mod::toggleDeafen));

        // Row 2: Mic test button (y+32, h=20)
        ctx.addWidget().accept(AtomButton.danger(x, y + 32, 88, 20,
                () -> mod.isMicTesting() ? I18n.tr("Зупинити") : I18n.tr("Тест мікро"),
                mod::isMicTesting,
                mod::toggleMicTest)
                .withEnabled(() -> mod.isMicTesting() || mod.canTestMic()));

        // Row 3: Audio device dropdowns + refresh button (y+60, h=20)
        int devY = y + 60;
        int refreshW = 20;
        int devW = (w - 12 - refreshW) / 2;
        ctx.addWidget().accept(AtomButton.textPill(x, devY, devW, 20,
                () -> (dd.isOpen(DD_INPUT) ? "▴ " : "▾ ") + I18n.tr("Вхід: ") + mod.currentInputDeviceLabel(),
                true, () -> {
                    List<AtomDropdown.Option> opts = new ArrayList<>();
                    opts.add(new AtomDropdown.Option(I18n.tr("За замовчуванням (ОС)"), cfg.inputDeviceIndex == -1,
                            () -> mod.selectInputDevice(-1)));
                    List<String> devs = mod.inputDevices();
                    for (int i = 0; i < devs.size(); i++) {
                        final int idx = i;
                        opts.add(new AtomDropdown.Option(devs.get(i), cfg.inputDeviceIndex == idx,
                                () -> mod.selectInputDevice(idx)));
                    }
                    dd.toggle(DD_INPUT, x, devY + 22, devW, ctx.screenW(), ctx.screenH(), opts);
                }));

        ctx.addWidget().accept(AtomButton.textPill(x + devW + 6, devY, devW, 20,
                () -> (dd.isOpen(DD_OUTPUT) ? "▴ " : "▾ ") + I18n.tr("Вихід: ") + mod.currentOutputDeviceLabel(),
                true, () -> {
                    List<AtomDropdown.Option> opts = new ArrayList<>();
                    opts.add(new AtomDropdown.Option(I18n.tr("За замовчуванням (ОС)"), cfg.outputDeviceIndex == -1,
                            () -> mod.selectOutputDevice(-1)));
                    List<String> devs = mod.outputDevices();
                    for (int i = 0; i < devs.size(); i++) {
                        final int idx = i;
                        opts.add(new AtomDropdown.Option(devs.get(i), cfg.outputDeviceIndex == idx,
                                () -> mod.selectOutputDevice(idx)));
                    }
                    dd.toggle(DD_OUTPUT, x + devW + 6, devY + 22, devW, ctx.screenW(), ctx.screenH(), opts);
                }));

        ctx.addWidget().accept(AtomButton.textPill(x + w - refreshW, devY, refreshW, 20,
                () -> "↻", false, () -> { dd.close(); mod.refreshDevices(); }));

        // Row 4: Mic gain + Master volume + Addons/Custom audio volume sliders (y+88, h=22)
        int slGap = 6;
        int slThirdW = (w - slGap * 2) / 3;
        ctx.addWidget().accept(new AtomSlider(x, y + 88, slThirdW, 22,
                I18n.tr("Мікрофон"),
                () -> cfg.microphoneGain / 2.0,
                () -> Math.round(cfg.microphoneGain * 100) + "%",
                f -> { cfg.microphoneGain = (float) (f * 2.0); mod.syncLoopbackParams(); },
                mod::saveConfig));

        ctx.addWidget().accept(new AtomSlider(x + slThirdW + slGap, y + 88, slThirdW, 22,
                I18n.tr("Гучність"),
                () -> cfg.masterVolume / 2.0,
                () -> Math.round(cfg.masterVolume * 100) + "%",
                f -> { cfg.masterVolume = (float) (f * 2.0); mod.syncLoopbackParams(); },
                mod::saveConfig));

        ctx.addWidget().accept(new AtomSlider(x + (slThirdW + slGap) * 2, y + 88, w - (slThirdW + slGap) * 2, 22,
                I18n.tr("Аддони"),
                () -> cfg.customAudioVolume / 2.0,
                () -> Math.round(cfg.customAudioVolume * 100) + "%",
                f -> cfg.customAudioVolume = (float) (f * 2.0),
                mod::saveConfig));

        // Row 5: PTT tail / manual VAD threshold / Auto AI indicator (y+118, h=22)
        if (cfg.pushToTalk) {
            ctx.addWidget().accept(new AtomSlider(x, y + 118, w, 22,
                    I18n.tr("Хвіст PTT"),
                    () -> cfg.pttHoldMs / 500.0,
                    () -> cfg.pttHoldMs + I18n.tr(" мс"),
                    f -> cfg.pttHoldMs = (int) Math.round(f * 500.0),
                    mod::saveConfig));
        } else if (!cfg.voiceActivationAuto) {
            ctx.addWidget().accept(new AtomSlider(x, y + 118, w, 22,
                    I18n.tr("Поріг голосу"),
                    () -> cfg.vadThreshold,
                    () -> Math.round(cfg.vadThreshold * 100) + "%",
                    f -> cfg.vadThreshold = (float) f,
                    mod::saveConfig));
        }

        // Row 6: Denoiser (Вимк / RNNoise / АРУ) + Activation (Авто / Поріг / Клавіша) at y+162, h=20
        int denY = y + 162;
        int denTotalW = (w - 6) / 2;
        int denGap = 3;
        int segW = (denTotalW - denGap * 2) / 3;
        ctx.addWidget().accept(AtomButton.tab(x, denY, segW, 20, I18n.tr("Вимк"),
                () -> cfg.denoiserMode == AtomHudState.DenoiserMode.OFF,
                () -> {
                    cfg.denoiserMode = AtomHudState.DenoiserMode.OFF;
                    hud.denoiserMode = AtomHudState.DenoiserMode.OFF;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        ctx.addWidget().accept(AtomButton.tab(x + segW + denGap, denY, segW, 20, "RNNoise",
                () -> cfg.denoiserMode != AtomHudState.DenoiserMode.OFF,
                () -> {
                    cfg.denoiserMode = AtomHudState.DenoiserMode.RNNOISE;
                    hud.denoiserMode = AtomHudState.DenoiserMode.RNNOISE;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        ctx.addWidget().accept(AtomButton.tab(x + (segW + denGap) * 2, denY, denTotalW - (segW + denGap) * 2, 20, I18n.tr("АРУ"),
                () -> cfg.agcEnabled,
                () -> {
                    cfg.agcEnabled = !cfg.agcEnabled;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));

        int actX = x + denTotalW + 6;
        int actW = w - denTotalW - 6;
        int actGap = 3;
        int actSegW = (actW - actGap * 2) / 3;
        ctx.addWidget().accept(AtomButton.tab(actX, denY, actSegW, 20, I18n.tr("Авто"),
                () -> !cfg.pushToTalk && cfg.voiceActivationAuto,
                () -> {
                    cfg.pushToTalk = false;
                    cfg.voiceActivationAuto = true;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                    ctx.rebuild().run();
                }));
        ctx.addWidget().accept(AtomButton.tab(actX + actSegW + actGap, denY, actSegW, 20, I18n.tr("Поріг"),
                () -> !cfg.pushToTalk && !cfg.voiceActivationAuto,
                () -> {
                    cfg.pushToTalk = false;
                    cfg.voiceActivationAuto = false;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                    ctx.rebuild().run();
                }));
        ctx.addWidget().accept(AtomButton.tab(actX + (actSegW + actGap) * 2, denY, actW - (actSegW + actGap) * 2, 20, I18n.tr("Клавіша"),
                () -> cfg.pushToTalk,
                () -> { cfg.pushToTalk = true; mod.syncLoopbackParams(); mod.saveConfig(); ctx.rebuild().run(); }));
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomConfig cfg = mod.config();
        // Live VU meter next to Mic Test button
        int barX = x + 94;
        int barW = w - 94;
        int barY = y + 36;
        AtomUiDraw.drawMcSlot(g, barX, barY, barW, 12);
        float level = mod.pollLiveVuLevel();
        float speechProb = cfg.pushToTalk ? 1.0f : mod.pollSpeechProbability();
        float activeThr = cfg.voiceActivationAuto ? 0.015f : cfg.vadThreshold;
        boolean aboveThr = level >= activeThr;
        boolean isSpeech = cfg.pushToTalk || speechProb >= 0.45f;
        int fillW = Math.round((barW - 4) * Math.max(0f, Math.min(1f, level)));
        if (fillW > 0) {
            int barColor = (aboveThr && isSpeech)
                    ? AtomUiDraw.ACCENT_GREEN
                    : (aboveThr ? AtomUiDraw.ACCENT_AMBER : 0xFF707888);
            g.fill(barX + 2, barY + 2, barX + 2 + fillW, barY + 10, barColor);
        }
        if (!cfg.pushToTalk) {
            if (!cfg.voiceActivationAuto) {
                int thrX = barX + 2 + Math.round((barW - 4) * Math.max(0f, Math.min(1f, cfg.vadThreshold)));
                g.fill(thrX, barY - 1, thrX + 2, barY + 13, AtomUiDraw.ACCENT_AMBER);
            }
            String badge = (aboveThr && isSpeech) ? I18n.tr("Голос") : (aboveThr ? I18n.tr("Шум") : I18n.tr("Тиша"));
            int badgeColor = (aboveThr && isSpeech) ? 0xFF66FF88 : (aboveThr ? 0xFFFFBB33 : AtomUiDraw.TEXT_MUTED);
            g.text(font, badge, barX + barW - font.width(badge) - 4, barY + 2, badgeColor, true);
        }
        if (!cfg.pushToTalk && cfg.voiceActivationAuto) {
            g.text(font, I18n.tr("Розпізнавання голосу"), x + 1, y + 118, AtomUiDraw.TEXT_MUTED, true);
            String val = isSpeech && aboveThr ? I18n.tr("AI · голос") : I18n.tr("AI · авто");
            g.text(font, val, x + w - font.width(val) - 1, y + 118, AtomUiDraw.ACCENT_GREEN, true);
            AtomUiDraw.drawMcSlot(g, x, y + 130, w, 10);
            int pw = Math.round((w - 4) * Math.max(0f, Math.min(1f, speechProb)));
            if (pw > 0) {
                g.fill(x + 2, y + 132, x + 2 + pw, y + 138, AtomUiDraw.ACCENT_GREEN);
            }
        }

        // Compact section labels above denoiser/activation row
        int actX = x + (w - 6) / 2 + 6;
        g.text(font, I18n.tr("Шумодав"), x + 1, y + 150, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, I18n.tr("Активація"), actX + 1, y + 150, AtomUiDraw.TEXT_MUTED, true);
    }
}
