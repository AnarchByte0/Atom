package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.fabric.ui.AtomUiDraw;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

import java.util.Locale;

/**
 * Advanced / experimental settings tab (`Додатково`): opts into server-side audio
 * fan-out distance filtering, debug telemetry, and protocol diagnostics.
 * <p>
 * All changes are persisted to {@code config/atom.properties} via {@link AtomFabricMod#saveConfig()}.
 */
public final class AdvancedTab implements AtomTab {

    @Override
    public String title() {
        return I18n.tr("Додатково");
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomConfig cfg = mod.config();

        // Row 1: distance reporting opt-in (controls server-side audio fan-out filtering)
        int btnY = y + 6;
        int btnW = (w - 6) / 2;
        ctx.addWidget().accept(AtomButton.toggleDot(x, btnY, btnW, 20,
                () -> I18n.tr("Надсилати відстань серверу"),
                () -> cfg.sendDistanceData,
                () -> { cfg.sendDistanceData = !cfg.sendDistanceData; mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.toggleDot(x + btnW + 6, btnY, w - btnW - 6, 20,
                () -> I18n.tr("Дебаг-телеметрія"),
                () -> cfg.showDebugTelemetry,
                () -> { cfg.showDebugTelemetry = !cfg.showDebugTelemetry; mod.saveConfig(); }));

        // Row 2: read-only protocol diagnostics
        int infoY = y + 34;
        ctx.addWidget().accept(AtomButton.textPill(x, infoY, w, 16,
                () -> I18n.tr("Протокол: ") + I18n.tr("Atom SVC/Plasmo") + "  |  " +
                        I18n.tr("ABI: ") + mod.abiVersion() +
                        "  |  " + I18n.tr("Нативна бібліотека: ") + (mod.isNativeReady() ? I18n.tr("готова") : I18n.tr("не готова")),
                true, () -> {}));

        // Row 3: reset to defaults
        ctx.addWidget().accept(AtomButton.danger(x, y + 60, 120, 20,
                () -> I18n.tr("Скинути до типових"),
                () -> true,
                () -> {
                    mod.resetConfig();
                    mod.saveConfig();
                    ctx.rebuild().run();
                }));
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomConfig cfg = mod.config();

        int ty = y + 84;
        int line = 13;

        // Telemetry header
        g.text(font, I18n.tr("Жива телеметрія"), x, ty, AtomUiDraw.TEXT_PRIMARY, true);
        ty += line;

        // Microphone VU level
        float vu = mod.pollLiveVuLevel();
        g.text(font, I18n.tr("Мікрофон VU: ") + String.format(Locale.ROOT, "%.2f", vu), x, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // Speech probability
        float speech = mod.pollSpeechProbability();
        g.text(font, I18n.tr("Ймовірність мовлення: ") + String.format(Locale.ROOT, "%.2f", speech), x, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // Network stats from client.hud (polled via atom_client_stats each tick)
        var hud = mod.client().hud;
        g.text(font, I18n.tr("Пінг: ") + hud.udpPingMs + I18n.tr(" мс"), x, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;
        g.text(font, I18n.tr("Втрати пакетів: ") + String.format(Locale.ROOT, "%.1f%%", hud.packetLossPercent), x, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;
        g.text(font, I18n.tr("Вх./Вих.: ") + hud.rxBitrateKbps + "/" + hud.txBitrateKbps + I18n.tr(" кб/с"), x, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // Distance reporting status
        g.text(font, I18n.tr("Відстань на сервер: ") + (cfg.sendDistanceData ? I18n.tr("УВІМКНЕНО") : I18n.tr("ВИМКНЕНО")),
                x, ty, cfg.sendDistanceData ? 0xFF00FF00 : 0xFFFF5555, true);
        ty += line;

        // Debug telemetry overlay status
        g.text(font, I18n.tr("Телеметрія на екрані: ") + (cfg.showDebugTelemetry ? I18n.tr("УВІМКНЕНО") : I18n.tr("ВИМКНЕНО")),
                x, ty, cfg.showDebugTelemetry ? 0xFF00FF00 : 0xFFFF5555, true);
    }
}
