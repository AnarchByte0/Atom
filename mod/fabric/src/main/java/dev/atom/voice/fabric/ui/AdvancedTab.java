package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.config.AtomMigration;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

import java.nio.file.Path;
import java.util.Locale;

/**
 * Advanced / diagnostics tab (`Додатково`): SFU distance filtering toggle,
 * HUD telemetry toggle, and live protocol/audio/network diagnostics.
 * <p>
 * All changes are persisted to {@code config/atom.properties} via {@link AtomFabricMod#saveConfig()}.
 */
public final class AdvancedTab implements AtomTab {

    private String migrationFeedback = "";

    @Override
    public String title() {
        return I18n.tr("Додатково");
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomConfig cfg = mod.config();

        int cx = x + 8;
        int cw = w - 16;
        int gap = 6;
        int btnW = (cw - gap * 2) / 3;
        int halfW = (cw - gap) / 2;

        // Card 1, Row 1: 3 equal toggles/actions
        int btnY = y + 10;
        ctx.addWidget().accept(AtomButton.toggleDot(cx, btnY, btnW, 20,
                () -> I18n.tr("Фільтр дистанції (SFU)"),
                () -> cfg.sendDistanceData,
                () -> { cfg.sendDistanceData = !cfg.sendDistanceData; mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.toggleDot(cx + btnW + gap, btnY, btnW, 20,
                () -> I18n.tr("Телеметрія HUD"),
                () -> cfg.showDebugTelemetry,
                () -> { cfg.showDebugTelemetry = !cfg.showDebugTelemetry; mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.danger(cx + (btnW + gap) * 2, btnY, cw - (btnW + gap) * 2, 20,
                () -> mod.isRecording() ? I18n.tr("Зупинити запис") : I18n.tr("Запис WAV"),
                mod::isRecording,
                () -> {
                    boolean nowRec = mod.toggleRecording();
                    if (nowRec) {
                        migrationFeedback = I18n.tr("Запис розпочато");
                    } else if (!mod.isRecordingAllowed()) {
                        migrationFeedback = I18n.tr("Запис заборонено сервером");
                    } else {
                        migrationFeedback = I18n.tr("Запис збережено");
                    }
                })
                .withEnabled(() -> mod.isRecording() || mod.isRecordingAllowed()));

        // Card 1, Row 2: Video encoder mode (GPU HW vs CPU SW) + codec selector (H.264 vs AV1)
        Path gameDir = FabricLoader.getInstance().getGameDir();
        boolean hasSvc = AtomMigration.hasSvcConfig(gameDir);
        boolean hasPlasmo = AtomMigration.hasPlasmoConfig(gameDir);
        int row2Y = y + 36;
        Runnable toggleHw = () -> {
            cfg.hardwareVideoEncode = !cfg.hardwareVideoEncode;
            mod.saveConfig();
            if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                mod.client().nativeApi().videoSetHwEncode(cfg.hardwareVideoEncode);
            }
        };
        Runnable toggleAv1 = () -> {
            cfg.preferAv1 = !cfg.preferAv1;
            mod.saveConfig();
            if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                mod.client().nativeApi().videoSetPreferAv1(cfg.preferAv1);
            }
        };
        Runnable toggleAv1Dec = () -> {
            cfg.preferAv1Decode = !cfg.preferAv1Decode;
            mod.saveConfig();
            if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                mod.client().nativeApi().videoSetPreferAv1Decode(cfg.preferAv1Decode);
            }
        };
        ctx.addWidget().accept(AtomButton.toggleDot(cx, row2Y, btnW, 20,
                () -> cfg.hardwareVideoEncode ? I18n.tr("Кодер: GPU (HW)") : I18n.tr("Кодер: CPU (SW)"),
                () -> cfg.hardwareVideoEncode, toggleHw));
        ctx.addWidget().accept(AtomButton.toggleDot(cx + btnW + gap, row2Y, btnW, 20,
                () -> cfg.preferAv1 ? I18n.tr("Енкодер: AV1") : I18n.tr("Енкодер: H.264"),
                () -> cfg.preferAv1, toggleAv1));
        ctx.addWidget().accept(AtomButton.toggleDot(cx + (btnW + gap) * 2, row2Y, cw - (btnW + gap) * 2, 20,
                () -> cfg.preferAv1Decode ? I18n.tr("Декодер: AV1") : I18n.tr("Декодер: H.264"),
                () -> cfg.preferAv1Decode, toggleAv1Dec));

        // Optional Row 3: 1-click migration from SVC / Plasmo Voice
        int row3Y = y + 62;
        if (hasSvc && hasPlasmo) {
            ctx.addWidget().accept(AtomButton.textPill(cx, row3Y, halfW, 20,
                    () -> I18n.tr("Імпорт із SVC"), false, () -> {
                        var res = mod.importFromSvc();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (SVC" + (res.importedVolumes() > 0 ? ", " + res.importedVolumes() : "") + ")")
                                : I18n.tr("Конфіг не знайдено");
                    }));
            ctx.addWidget().accept(AtomButton.textPill(cx + halfW + gap, row3Y, cw - halfW - gap, 20,
                    () -> I18n.tr("Імпорт із Plasmo"), false, () -> {
                        var res = mod.importFromPlasmo();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (Plasmo)")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasSvc) {
            ctx.addWidget().accept(AtomButton.textPill(cx, row3Y, cw, 20,
                    () -> I18n.tr("Імпорт із SVC"), false, () -> {
                        var res = mod.importFromSvc();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (SVC" + (res.importedVolumes() > 0 ? ", " + res.importedVolumes() : "") + ")")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasPlasmo) {
            ctx.addWidget().accept(AtomButton.textPill(cx, row3Y, cw, 20,
                    () -> I18n.tr("Імпорт із Plasmo"), false, () -> {
                        var res = mod.importFromPlasmo();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (Plasmo)")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        }
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        var hud = mod.client().hud;
        Path gameDir = FabricLoader.getInstance().getGameDir();
        boolean showMigration = AtomMigration.hasSvcConfig(gameDir) || AtomMigration.hasPlasmoConfig(gameDir);

        // Card 1: Controls container
        int card1H = showMigration ? 88 : 62;
        AtomUiDraw.drawMcSlot(g, x, y + 2, w, card1H);

        // Card 2: Compact 2-column diagnostics (always fits cleanly above footer)
        int boxY = y + 2 + card1H + 6;
        int boxH = (y + 190) - boxY;
        AtomUiDraw.drawMcSlot(g, x, boxY, w, boxH);

        int col1X = x + 8;
        int col2X = x + w / 2 + 4;
        int halfW = w / 2 - 14;
        int ty = boxY + 9;
        int line = 14;

        // Row 1 (full width): Diagnostics header / migration feedback
        String proto = "NONE".equals(hud.activeProtocol) ? I18n.tr("Офлайн") : hud.activeProtocol;
        String engine = mod.isNativeReady() ? I18n.tr("готовий") : I18n.tr("не завантажено");
        String header = !migrationFeedback.isEmpty()
                ? migrationFeedback
                : (I18n.tr("Протокол: ") + proto + " | ABI v" + mod.abiVersion() + " | " + I18n.tr("Рушій: ") + engine);
        int headerCol = !migrationFeedback.isEmpty()
                ? (migrationFeedback.startsWith(I18n.tr("Імпортовано!")) ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_AMBER)
                : AtomUiDraw.TEXT_PRIMARY;
        g.text(font, AtomUiDraw.truncate(font, header, w - 16), col1X, ty, headerCol, true);
        ty += line + 2;

        // Row 2 (full width): Live UDP connection status (never overflows)
        boolean offline = "NONE".equals(hud.activeProtocol);
        String udpLabel = offline
                ? I18n.tr("Локально")
                : (hud.udpConnected ? I18n.tr("Підключено") : I18n.tr("Очікування..."));
        int udpColor = offline
                ? AtomUiDraw.TEXT_MUTED
                : (hud.udpConnected ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_AMBER);
        String epSuffix = (!offline && hud.udpEndpoint != null && !hud.udpEndpoint.isEmpty())
                ? " (" + hud.udpEndpoint + ")"
                : "";
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("UDP-з'єднання: ") + udpLabel + epSuffix, w - 16), col1X, ty, udpColor, true);
        ty += line + 4;

        // Subtle divider inside diagnostics card
        g.fill(col1X, ty - 2, x + w - 8, ty - 1, AtomUiDraw.BORDER_OUTER);

        // Row 3: Mic level | AI speech detection
        float vu = mod.pollLiveVuLevel();
        float speech = mod.pollSpeechProbability();
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Рівень мікрофона: ") + Math.round(vu * 100) + "%", halfW),
                col1X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Розпізнавання голосу (AI): ") + Math.round(speech * 100) + "%", halfW),
                col2X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        ty += line + 2;

        // Row 4: Latency | Packet loss
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Затримка (UDP): ") + hud.udpPingMs + I18n.tr(" мс"), halfW),
                col1X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Втрати пакетів: ") + String.format(Locale.ROOT, "%.1f%%", hud.packetLossPercent), halfW),
                col2X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        ty += line + 2;

        // Row 5: Traffic | Video codec
        String hwLabel = !mod.config().hardwareVideoEncode
                ? "CPU (SW)"
                : switch (mod.isNativeReady() ? mod.client().nativeApi().videoHwBackend() : 0) {
            case 1 -> "OpenH264";
            case 2 -> "Vulkan";
            case 3 -> "VideoToolbox";
            case 4 -> "AV1 (dav1d)";
            case 5 -> "MediaFoundation";
            case 6 -> "NVENC";
            case 7 -> "AMD AMF";
            case 8 -> "Intel QSV";
            case 9 -> "VA-API";
            default -> "CompactYUV";
        };
        String codecDisplay = mod.config().preferAv1 ? "AV1" : hud.activeVideoCodec;
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Трафік (RX / TX): ") + hud.rxBitrateKbps + " / " + hud.txBitrateKbps + I18n.tr(" кб/с"), halfW),
                col1X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, AtomUiDraw.truncate(font, codecDisplay + " (" + hwLabel + ")", halfW),
                col2X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
    }
}
