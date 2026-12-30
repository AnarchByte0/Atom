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
import java.util.List;
import java.util.Locale;

/**
 * Advanced / diagnostics tab (`Додатково`): SFU distance filtering toggle,
 * HUD telemetry toggle, and live protocol/audio/network diagnostics.
 * <p>
 * All changes are persisted to {@code config/atom.properties} via {@link AtomFabricMod#saveConfig()}.
 */
public final class AdvancedTab implements AtomTab {

    /**
     * Codec label for the actually active hardware encode path.
     * Reports AV1 / AV1 NVENC whenever the GPU has AV1 encode or the active stream is AV1.
     */
    private static String activeEncodeCodecLabel(AtomFabricMod mod) {
        if (mod == null || mod.client() == null) return "H.264";
        boolean ready = mod.isNativeReady() && mod.client().nativeApi() != null;
        int backend = ready ? mod.client().nativeApi().videoHwBackend() : 0;
        boolean hasAv1Enc = ready && mod.client().nativeApi().videoHwHasAv1Encode();
        boolean isAv1 = hasAv1Enc || "AV1".equals(mod.client().hud.activeVideoCodec);
        if (isAv1) {
            return backend == 6 ? "AV1 NVENC" : "AV1";
        }
        return backend == 6 ? "H.264 NVENC" : "H.264";
    }

    /** Codec label for the active decode path (dav1d / HW AV1 decode is always available in GPU Auto mode). */
    private static String activeDecodeCodecLabel(AtomFabricMod mod) {
        if (mod != null && mod.isNativeReady() && mod.client() != null) {
            return "AV1";
        }
        return "H.264";
    }
    private static final String DD_MODE = "adv_codec_mode";
    private static final String DD_ENC = "adv_codec_enc";
    private static final String DD_DEC = "adv_codec_dec";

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

        // Card 1, Row 2: Dropdown selectors matching AudioTab style.
        // In GPU (HW) mode, hardware automatically prefers AV1 with H.264 fallback and locks Encoder/Decoder (greyed out).
        Path gameDir = FabricLoader.getInstance().getGameDir();
        boolean hasSvc = AtomMigration.hasSvcConfig(gameDir);
        boolean hasPlasmo = AtomMigration.hasPlasmoConfig(gameDir);
        AtomDropdown dd = ctx.dropdown();
        int row2Y = y + 36;
        int col3W = cw - (btnW + gap) * 2;
        ctx.addWidget().accept(AtomButton.textPill(cx, row2Y, btnW, 20,
                () -> (dd.isOpen(DD_MODE) ? "▴ " : "▾ ") + (cfg.hardwareVideoEncode ? "GPU (HW)" : "CPU (SW)"),
                true, () -> {
                    if (cfg.disableAllVideo) return;
                    List<AtomDropdown.Option> opts = List.of(
                            new AtomDropdown.Option("GPU (HW)", cfg.hardwareVideoEncode, () -> {
                                cfg.hardwareVideoEncode = true;
                                mod.saveConfig();
                                if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                                    mod.client().nativeApi().videoSetHwEncode(true);
                                }
                                dd.close();
                                ctx.rebuild().run();
                            }),
                            new AtomDropdown.Option("CPU (SW)", !cfg.hardwareVideoEncode, () -> {
                                cfg.hardwareVideoEncode = false;
                                mod.saveConfig();
                                if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                                    mod.client().nativeApi().videoSetHwEncode(false);
                                }
                                dd.close();
                                ctx.rebuild().run();
                            })
                    );
                    dd.toggle(DD_MODE, cx, row2Y + 22, btnW, ctx.screenW(), ctx.screenH(), opts);
                }).withEnabled(() -> !cfg.disableAllVideo));

        ctx.addWidget().accept(AtomButton.textPill(cx + btnW + gap, row2Y, btnW, 20,
                () -> cfg.hardwareVideoEncode
                        ? ("Auto (" + activeEncodeCodecLabel(mod) + ")")
                        : ((dd.isOpen(DD_ENC) ? "▴ " : "▾ ") + (cfg.preferAv1 ? I18n.tr("Енкодер: AV1") : I18n.tr("Енкодер: H.264"))),
                true, () -> {
                    if (cfg.disableAllVideo || cfg.hardwareVideoEncode) return;
                    List<AtomDropdown.Option> opts = List.of(
                            new AtomDropdown.Option("H.264", !cfg.preferAv1, () -> {
                                cfg.preferAv1 = false;
                                mod.saveConfig();
                                if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                                    mod.client().nativeApi().videoSetPreferAv1(false);
                                }
                                dd.close();
                            }),
                            new AtomDropdown.Option("AV1", cfg.preferAv1, () -> {
                                cfg.preferAv1 = true;
                                mod.saveConfig();
                                if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                                    mod.client().nativeApi().videoSetPreferAv1(true);
                                }
                                dd.close();
                            })
                    );
                    dd.toggle(DD_ENC, cx + btnW + gap, row2Y + 22, btnW, ctx.screenW(), ctx.screenH(), opts);
                }).withEnabled(() -> !cfg.disableAllVideo && !cfg.hardwareVideoEncode));

        ctx.addWidget().accept(AtomButton.textPill(cx + (btnW + gap) * 2, row2Y, col3W, 20,
                () -> cfg.hardwareVideoEncode
                        ? ("Auto (" + activeDecodeCodecLabel(mod) + ")")
                        : ((dd.isOpen(DD_DEC) ? "▴ " : "▾ ") + (cfg.preferAv1Decode ? I18n.tr("Декодер: AV1") : I18n.tr("Декодер: H.264"))),
                true, () -> {
                    if (cfg.disableAllVideo || cfg.hardwareVideoEncode) return;
                    List<AtomDropdown.Option> opts = List.of(
                            new AtomDropdown.Option("AV1", cfg.preferAv1Decode, () -> {
                                cfg.preferAv1Decode = true;
                                mod.saveConfig();
                                if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                                    mod.client().nativeApi().videoSetPreferAv1Decode(true);
                                }
                                dd.close();
                            }),
                            new AtomDropdown.Option("H.264", !cfg.preferAv1Decode, () -> {
                                cfg.preferAv1Decode = false;
                                mod.saveConfig();
                                if (mod.isNativeReady() && mod.client().nativeApi() != null) {
                                    mod.client().nativeApi().videoSetPreferAv1Decode(false);
                                }
                                dd.close();
                            })
                    );
                    dd.toggle(DD_DEC, cx + (btnW + gap) * 2, row2Y + 22, col3W, ctx.screenW(), ctx.screenH(), opts);
                }).withEnabled(() -> !cfg.disableAllVideo && !cfg.hardwareVideoEncode));

        // Row 3: Full video disable toggle + optional 1-click migration from SVC / Plasmo Voice
        int row3Y = y + 62;
        if (hasSvc && hasPlasmo) {
            ctx.addWidget().accept(AtomButton.toggleDot(cx, row3Y, btnW, 20,
                    () -> I18n.tr("Вимкнути все відео"),
                    () -> cfg.disableAllVideo,
                    () -> { mod.setAllVideoDisabled(!cfg.disableAllVideo); ctx.rebuild().run(); }));
            ctx.addWidget().accept(AtomButton.textPill(cx + btnW + gap, row3Y, btnW, 20,
                    () -> I18n.tr("Імпорт із SVC"), false, () -> {
                        var res = mod.importFromSvc();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (SVC" + (res.importedVolumes() > 0 ? ", " + res.importedVolumes() : "") + ")")
                                : I18n.tr("Конфіг не знайдено");
                    }));
            ctx.addWidget().accept(AtomButton.textPill(cx + (btnW + gap) * 2, row3Y, col3W, 20,
                    () -> I18n.tr("Імпорт із Plasmo"), false, () -> {
                        var res = mod.importFromPlasmo();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (Plasmo)")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasSvc) {
            ctx.addWidget().accept(AtomButton.toggleDot(cx, row3Y, halfW, 20,
                    () -> I18n.tr("Вимкнути все відео"),
                    () -> cfg.disableAllVideo,
                    () -> { mod.setAllVideoDisabled(!cfg.disableAllVideo); ctx.rebuild().run(); }));
            ctx.addWidget().accept(AtomButton.textPill(cx + halfW + gap, row3Y, cw - halfW - gap, 20,
                    () -> I18n.tr("Імпорт із SVC"), false, () -> {
                        var res = mod.importFromSvc();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (SVC" + (res.importedVolumes() > 0 ? ", " + res.importedVolumes() : "") + ")")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasPlasmo) {
            ctx.addWidget().accept(AtomButton.toggleDot(cx, row3Y, halfW, 20,
                    () -> I18n.tr("Вимкнути все відео"),
                    () -> cfg.disableAllVideo,
                    () -> { mod.setAllVideoDisabled(!cfg.disableAllVideo); ctx.rebuild().run(); }));
            ctx.addWidget().accept(AtomButton.textPill(cx + halfW + gap, row3Y, cw - halfW - gap, 20,
                    () -> I18n.tr("Імпорт із Plasmo"), false, () -> {
                        var res = mod.importFromPlasmo();
                        migrationFeedback = res.success()
                                ? (I18n.tr("Імпортовано!") + " (Plasmo)")
                                : I18n.tr("Конфіг не знайдено");
                    }));
        } else {
            ctx.addWidget().accept(AtomButton.toggleDot(cx, row3Y, cw, 20,
                    () -> I18n.tr("Вимкнути все відео"),
                    () -> cfg.disableAllVideo,
                    () -> { mod.setAllVideoDisabled(!cfg.disableAllVideo); ctx.rebuild().run(); }));
        }

        // Card 2 bottom row: 4 immersive voice FX toggles
        int fxY = y + 166;
        int fxGap = 4;
        int fxW = (cw - fxGap * 3) / 4;
        ctx.addWidget().accept(AtomButton.toggleDot(cx, fxY, fxW, 18,
                () -> I18n.tr("Козячий ріг"),
                () -> cfg.goatHornAmplifier,
                () -> { cfg.goatHornAmplifier = !cfg.goatHornAmplifier; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(cx + fxW + fxGap, fxY, fxW, 18,
                () -> I18n.tr("Підводний"),
                () -> cfg.underwaterAudio,
                () -> { cfg.underwaterAudio = !cfg.underwaterAudio; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(cx + (fxW + fxGap) * 2, fxY, fxW, 18,
                () -> I18n.tr("Рація"),
                () -> cfg.radioSquelch,
                () -> { cfg.radioSquelch = !cfg.radioSquelch; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(cx + (fxW + fxGap) * 3, fxY, cw - (fxW + fxGap) * 3, 18,
                () -> I18n.tr("Приглушення"),
                () -> cfg.autoDucking,
                () -> { cfg.autoDucking = !cfg.autoDucking; mod.saveConfig(); }));
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        var hud = mod.client().hud;
        Path gameDir = FabricLoader.getInstance().getGameDir();
        boolean showMigration = AtomMigration.hasSvcConfig(gameDir) || AtomMigration.hasPlasmoConfig(gameDir);

        // Card 1: Controls container
        int card1H = 88;
        AtomUiDraw.drawMcSlot(g, x, y + 2, w, card1H);

        // Card 2: Compact 2-column diagnostics (always fits cleanly above footer)
        int boxY = y + 2 + card1H + 6;
        int boxH = (y + 190) - boxY;
        AtomUiDraw.drawMcSlot(g, x, boxY, w, boxH);

        int col1X = x + 8;
        int col2X = x + w / 2 + 4;
        int halfW = w / 2 - 14;
        int ty = boxY + 6;
        int line = 12;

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
        ty += line + 1;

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
        ty += line + 2;

        // Subtle divider inside diagnostics card
        g.fill(col1X, ty - 1, x + w - 8, ty, AtomUiDraw.BORDER_OUTER);

        // Row 3: Mic level | AI speech detection
        float vu = mod.pollLiveVuLevel();
        float speech = mod.pollSpeechProbability();
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Рівень мікрофона: ") + Math.round(vu * 100) + "%", halfW),
                col1X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Розпізнавання голосу (AI): ") + Math.round(speech * 100) + "%", halfW),
                col2X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // Row 4: Latency | Packet loss
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Затримка (UDP): ") + hud.udpPingMs + I18n.tr(" мс"), halfW),
                col1X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Втрати пакетів: ") + String.format(Locale.ROOT, "%.1f%%", hud.packetLossPercent), halfW),
                col2X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        ty += line;

        // Row 5: Traffic | Video codec
        int hwBackend = mod.isNativeReady() ? mod.client().nativeApi().videoHwBackend() : 0;
        String hwLabel = !mod.config().hardwareVideoEncode
                ? "CPU (SW)"
                : switch (hwBackend) {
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
        boolean hasAv1Enc = mod.isNativeReady() && mod.client().nativeApi() != null
                && mod.client().nativeApi().videoHwHasAv1Encode();
        String baseCodec = (hasAv1Enc || "AV1".equals(hud.activeVideoCodec)) ? "AV1" : "H.264";
        String codecDisplay = mod.config().hardwareVideoEncode
                ? baseCodec
                : (mod.config().preferAv1 ? "AV1" : hud.activeVideoCodec);
        g.text(font, AtomUiDraw.truncate(font, I18n.tr("Трафік (RX / TX): ") + hud.rxBitrateKbps + " / " + hud.txBitrateKbps + I18n.tr(" кб/с"), halfW),
                col1X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
        String videoStatusText = mod.config().disableAllVideo
                ? I18n.tr("Вимкнено")
                : (codecDisplay + " (" + hwLabel + ")");
        g.text(font, AtomUiDraw.truncate(font, videoStatusText, halfW),
                col2X, ty + 2, AtomUiDraw.TEXT_MUTED, true);
    }
}
