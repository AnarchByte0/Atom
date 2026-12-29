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

        // Row 1: 3 equal toggles/actions
        int btnY = y + 4;
        int gap = 6;
        int btnW = (w - gap * 2) / 3;
        int halfW = (w - gap) / 2;
        ctx.addWidget().accept(AtomButton.toggleDot(x, btnY, btnW, 20,
                () -> I18n.tr("Фільтр дистанції (SFU)"),
                () -> cfg.sendDistanceData,
                () -> { cfg.sendDistanceData = !cfg.sendDistanceData; mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.toggleDot(x + btnW + gap, btnY, btnW, 20,
                () -> I18n.tr("Телеметрія HUD"),
                () -> cfg.showDebugTelemetry,
                () -> { cfg.showDebugTelemetry = !cfg.showDebugTelemetry; mod.saveConfig(); }));

        ctx.addWidget().accept(AtomButton.danger(x + (btnW + gap) * 2, btnY, w - (btnW + gap) * 2, 20,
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

        // Row 2: Video encoder mode (GPU HW vs CPU SW) + codec selector (H.264 vs AV1)
        Path gameDir = FabricLoader.getInstance().getGameDir();
        boolean hasSvc = AtomMigration.hasSvcConfig(gameDir);
        boolean hasPlasmo = AtomMigration.hasPlasmoConfig(gameDir);
        int row2Y = y + 30;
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
        ctx.addWidget().accept(AtomButton.toggleDot(x, row2Y, btnW, 20,
                () -> cfg.hardwareVideoEncode ? I18n.tr("Кодер: GPU (HW)") : I18n.tr("Кодер: CPU (SW)"),
                () -> cfg.hardwareVideoEncode, toggleHw));
        ctx.addWidget().accept(AtomButton.toggleDot(x + btnW + gap, row2Y, btnW, 20,
                () -> cfg.preferAv1 ? I18n.tr("Енкодер: AV1") : I18n.tr("Енкодер: H.264"),
                () -> cfg.preferAv1, toggleAv1));
        ctx.addWidget().accept(AtomButton.toggleDot(x + (btnW + gap) * 2, row2Y, w - (btnW + gap) * 2, 20,
                () -> cfg.preferAv1Decode ? I18n.tr("Декодер: AV1") : I18n.tr("Декодер: H.264"),
                () -> cfg.preferAv1Decode, toggleAv1Dec));

        // Optional Row 3: 1-click migration from SVC / Plasmo Voice
        int row3Y = y + 54;
        if (hasSvc && hasPlasmo) {
            ctx.addWidget().accept(AtomButton.textPill(x, row3Y, halfW, 20,
                    () -> I18n.tr("Імпорт із SVC"), false, () -> {
                        var res = mod.importFromSvc();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (SVC" + (res.importedVolumes() > 0 ? ", " + res.importedVolumes() : "") + ")")
                                : I18n.tr("Конфіг не знайдено");
                    }));
            ctx.addWidget().accept(AtomButton.textPill(x + halfW + gap, row3Y, w - halfW - gap, 20,
                    () -> I18n.tr("Імпорт із Plasmo"), false, () -> {
                        var res = mod.importFromPlasmo();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (Plasmo)")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasSvc) {
            ctx.addWidget().accept(AtomButton.textPill(x, row3Y, w, 20,
                    () -> I18n.tr("Імпорт із SVC"), false, () -> {
                        var res = mod.importFromSvc();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (SVC" + (res.importedVolumes() > 0 ? ", " + res.importedVolumes() : "") + ")")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasPlasmo) {
            ctx.addWidget().accept(AtomButton.textPill(x, row3Y, w, 20,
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
        int boxY = showMigration ? (y + 80) : (y + 56);
        int boxH = showMigration ? 110 : 134;
        AtomUiDraw.drawMcSlot(g, x, boxY, w, boxH);

        int tx = x + 8;
        int ty = boxY + 8;
        int line = 14;

        // Diagnostics header
        String proto = "NONE".equals(hud.activeProtocol) ? I18n.tr("Офлайн") : hud.activeProtocol;
        String engine = mod.isNativeReady() ? I18n.tr("готовий") : I18n.tr("не завантажено");
        String header = !migrationFeedback.isEmpty()
                ? migrationFeedback
                : (I18n.tr("Протокол: ") + proto + " | ABI v" + mod.abiVersion() + " | " + I18n.tr("Рушій: ") + engine);
        int headerCol = !migrationFeedback.isEmpty()
                ? (migrationFeedback.startsWith(I18n.tr("Імпортовано!")) ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_AMBER)
                : AtomUiDraw.TEXT_PRIMARY;
        g.text(font, AtomUiDraw.truncate(font, header, w - 16), tx, ty, headerCol, true);
        ty += line + 3;

        // Microphone level
        float vu = mod.pollLiveVuLevel();
        g.text(font, I18n.tr("Рівень мікрофона: ") + Math.round(vu * 100) + "%", tx, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // AI speech detection probability
        float speech = mod.pollSpeechProbability();
        g.text(font, I18n.tr("Розпізнавання голосу (AI): ") + Math.round(speech * 100) + "%", tx, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // UDP stats from client.hud
        g.text(font, I18n.tr("Затримка (UDP): ") + hud.udpPingMs + I18n.tr(" мс"), tx, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;
        g.text(font, I18n.tr("Втрати пакетів: ") + String.format(Locale.ROOT, "%.1f%%", hud.packetLossPercent), tx, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;
        g.text(font, I18n.tr("Трафік (RX / TX): ") + hud.rxBitrateKbps + " / " + hud.txBitrateKbps + I18n.tr(" кб/с"), tx, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;
        String hwLabel = !mod.config().hardwareVideoEncode
                ? "CPU (Software)"
                : switch (mod.isNativeReady() ? mod.client().nativeApi().videoHwBackend() : 0) {
            case 1 -> "OpenH264 (CPU)";
            case 2 -> "Vulkan Video";
            case 3 -> "VideoToolbox";
            case 4 -> "AV1 (dav1d)";
            case 5 -> "MediaFoundation";
            case 6 -> "NVIDIA NVENC";
            case 7 -> "AMD AMF";
            case 8 -> "Intel QSV";
            case 9 -> "Linux VA-API";
            default -> "CompactYUV";
        };
        String codecDisplay = mod.config().preferAv1 ? "AV1" : hud.activeVideoCodec;
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Кодек відео: ") + codecDisplay + " (" + hwLabel + ")", w - 16), tx, ty, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // Live UDP connection status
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
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("UDP-з'єднання: ") + udpLabel + epSuffix, w - 16), tx, ty, udpColor, true);
    }
}
