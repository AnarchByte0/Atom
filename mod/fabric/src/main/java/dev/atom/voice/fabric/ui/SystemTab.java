package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomSlider;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/**
 * General client & HUD settings tab (`Загальні`) with zero duplicate controls:
 * hardware Mic / Sound / Camera toggles live exclusively in `Звук` and `Камера`.
 */
public final class SystemTab implements AtomTab {
    private static final String[] DEMO_LABELS = {"Авто", "Говорю", "Мут", "Звук OFF", "Камера"};
    private int demoMode = 0;

    @Override
    public String title() {
        return I18n.tr("Загальні");
    }

    private static String cornerArrow(AtomConfig.HudPosition pos) {
        return switch (pos) {
            case BOTTOM_LEFT -> "↙";
            case BOTTOM_RIGHT -> "↘";
            case TOP_LEFT -> "↖";
            case TOP_RIGHT -> "↗";
            default -> "↙";
        };
    }

    private static AtomConfig.HudPosition nextCorner(AtomConfig.HudPosition pos) {
        return switch (pos) {
            case BOTTOM_LEFT -> AtomConfig.HudPosition.BOTTOM_RIGHT;
            case BOTTOM_RIGHT -> AtomConfig.HudPosition.TOP_LEFT;
            case TOP_LEFT -> AtomConfig.HudPosition.TOP_RIGHT;
            default -> AtomConfig.HudPosition.BOTTOM_LEFT;
        };
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomConfig cfg = mod.config();

        // Single demo-state cycler inside the HUD preview box (avoid overlapping top-right icon)
        int demoX = cfg.hudPosition == AtomConfig.HudPosition.TOP_RIGHT ? (x + 6) : (x + w - 96);
        ctx.addWidget().accept(AtomButton.textPill(demoX, y + 6, 90, 16,
                () -> I18n.tr("Демо: ") + I18n.tr(DEMO_LABELS[demoMode]), false,
                () -> demoMode = (demoMode + 1) % DEMO_LABELS.length));

        // 4 one-click HUD presets (side & corner built right into the buttons — no duplicate pills)
        int pY = y + 63;
        int pGap = 6;
        int pW = (w - pGap * 3) / 4;
        String dockLabel = cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED
                ? (cfg.hudDockRight ? I18n.tr("Біля ▶") : I18n.tr("◀ Біля"))
                : I18n.tr("Біля хотб.");
        String cornerLabel = cfg.isCornerHud()
                ? (I18n.tr("Кут ") + cornerArrow(cfg.hudPosition))
                : I18n.tr("У куті");

        ctx.addWidget().accept(AtomButton.tab(x, pY, pW, 20, I18n.tr("Хотбар"),
                () -> cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_ONLY,
                () -> { cfg.applyHudPreset(AtomConfig.HudPosition.HOTBAR_ONLY); mod.saveConfig(); ctx.rebuild().run(); }));
        ctx.addWidget().accept(AtomButton.tab(x + (pW + pGap), pY, pW, 20, dockLabel,
                () -> cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED,
                () -> {
                    if (cfg.hudPosition == AtomConfig.HudPosition.HOTBAR_DOCKED) {
                        cfg.hudDockRight = !cfg.hudDockRight;
                    } else {
                        cfg.applyHudPreset(AtomConfig.HudPosition.HOTBAR_DOCKED);
                    }
                    mod.saveConfig();
                    ctx.rebuild().run();
                }));
        ctx.addWidget().accept(AtomButton.tab(x + (pW + pGap) * 2, pY, pW, 20, cornerLabel,
                cfg::isCornerHud,
                () -> {
                    AtomConfig.HudPosition next = cfg.isCornerHud()
                            ? nextCorner(cfg.hudPosition)
                            : AtomConfig.HudPosition.BOTTOM_LEFT;
                    cfg.applyHudPreset(next);
                    mod.saveConfig();
                    ctx.rebuild().run();
                }));
        ctx.addWidget().accept(AtomButton.tab(x + (pW + pGap) * 3, pY, w - (pW + pGap) * 3, 20, I18n.tr("Сховано"),
                () -> cfg.hudPosition == AtomConfig.HudPosition.HIDDEN,
                () -> { cfg.applyHudPreset(AtomConfig.HudPosition.HIDDEN); mod.saveConfig(); ctx.rebuild().run(); }));

        // 5 HUD element toggles under explicit "Елементи HUD" label
        int tY = y + 100;
        int tGap = 4;
        int tW = (w - tGap * 4) / 5;
        ctx.addWidget().accept(AtomButton.toggleDot(x, tY, tW, 20,
                () -> I18n.tr("Мік."), () -> cfg.hudShowMic,
                () -> { cfg.hudShowMic = !cfg.hudShowMic; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(x + (tW + tGap), tY, tW, 20,
                () -> I18n.tr("Кам."), () -> cfg.hudShowCamera,
                () -> { cfg.hudShowCamera = !cfg.hudShowCamera; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(x + (tW + tGap) * 2, tY, tW, 20,
                () -> I18n.tr("Голос"), () -> cfg.hudSpeakGlow,
                () -> { cfg.hudSpeakGlow = !cfg.hudSpeakGlow; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(x + (tW + tGap) * 3, tY, tW, 20,
                () -> I18n.tr("Мут"), () -> cfg.hudMuteTint,
                () -> { cfg.hudMuteTint = !cfg.hudMuteTint; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(x + (tW + tGap) * 4, tY, w - (tW + tGap) * 4, 20,
                () -> "REC", () -> cfg.hudBlinkRecDot,
                () -> { cfg.hudBlinkRecDot = !cfg.hudBlinkRecDot; mod.saveConfig(); }));

        // Fine-tune sliders (intensity always shown unless HIDDEN; position sliders shown for non-HOTBAR_ONLY)
        boolean showPositionSliders = cfg.hudPosition != AtomConfig.HudPosition.HOTBAR_ONLY
                && cfg.hudPosition != AtomConfig.HudPosition.HIDDEN;
        boolean showIntensitySlider = cfg.hudPosition != AtomConfig.HudPosition.HIDDEN;
        if (showPositionSliders) {
            int sY = y + 125;
            int sGap = 6;
            int sW = (w - sGap * 3) / 4;
            ctx.addWidget().accept(new AtomSlider(x, sY, sW, 22,
                    I18n.tr("Зсув X"),
                    () -> (cfg.hudOffsetX + 200) / 400.0,
                    () -> (cfg.hudOffsetX >= 0 ? "+" : "") + cfg.hudOffsetX,
                    f -> cfg.hudOffsetX = -200 + (int) Math.round(f * 400.0),
                    mod::saveConfig));
            ctx.addWidget().accept(new AtomSlider(x + sW + sGap, sY, sW, 22,
                    I18n.tr("Зсув Y"),
                    () -> (cfg.hudOffsetY + 120) / 240.0,
                    () -> (cfg.hudOffsetY >= 0 ? "+" : "") + cfg.hudOffsetY,
                    f -> cfg.hudOffsetY = -120 + (int) Math.round(f * 240.0),
                    mod::saveConfig));
            ctx.addWidget().accept(new AtomSlider(x + (sW + sGap) * 2, sY, sW, 22,
                    I18n.tr("Масштаб"),
                    () -> (cfg.hudScale - 0.75f) / 1.0f,
                    () -> Math.round(cfg.hudScale * 100) + "%",
                    f -> cfg.hudScale = 0.75f + (float) f,
                    mod::saveConfig));
            ctx.addWidget().accept(new AtomSlider(x + (sW + sGap) * 3, sY, w - (sW + sGap) * 3, 22,
                    I18n.tr("Яскравість"),
                    () -> (cfg.hudIntensity - 0.30f) / 1.70f,
                    () -> Math.round(cfg.hudIntensity * 100) + "%",
                    f -> cfg.hudIntensity = 0.30f + (float) f * 1.70f,
                    mod::saveConfig));
        } else if (showIntensitySlider) {
            int sY = y + 125;
            ctx.addWidget().accept(new AtomSlider(x, sY, w, 22,
                    I18n.tr("Яскравість підсвітки"),
                    () -> (cfg.hudIntensity - 0.30f) / 1.70f,
                    () -> Math.round(cfg.hudIntensity * 100) + "%",
                    f -> cfg.hudIntensity = 0.30f + (float) f * 1.70f,
                    mod::saveConfig));
        }

        // Client extras row: 3 equal buttons
        int eY = y + (showIntensitySlider ? 165 : 138);
        int eGap = 6;
        int eW = (w - eGap * 2) / 3;
        ctx.addWidget().accept(AtomButton.toggleDot(x, eY, eW, 20,
                () -> I18n.tr("Іконки над головами"), () -> cfg.showOverheadVoiceIcons,
                () -> { cfg.showOverheadVoiceIcons = !cfg.showOverheadVoiceIcons; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.toggleDot(x + eW + eGap, eY, eW, 20,
                () -> I18n.tr("Список групи HUD"), () -> cfg.hudShowGroupMembers,
                () -> { cfg.hudShowGroupMembers = !cfg.hudShowGroupMembers; mod.saveConfig(); }));
        ctx.addWidget().accept(AtomButton.textPill(x + (eW + eGap) * 2, eY, w - (eW + eGap) * 2, 20,
                () -> I18n.tr("Клавіші..."), false, () -> {
                    net.minecraft.client.Minecraft mc = net.minecraft.client.Minecraft.getInstance();
                    mc.setScreenAndShow(new AtomKeyBindsScreen(mc.gui.screen()));
                }));
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomConfig cfg = mod.config();
        boolean demoMicMuted = switch (demoMode) {
            case 2 -> true;
            case 1, 3, 4 -> false;
            default -> mod.client().hud.micMuted;
        };
        boolean demoDeafened = switch (demoMode) {
            case 3 -> true;
            case 1, 2, 4 -> false;
            default -> mod.client().hud.deafened;
        };
        boolean speaking = switch (demoMode) {
            case 1 -> true;
            case 2, 3, 4 -> false;
            default -> mod.isSpeaking();
        };
        boolean camOn = switch (demoMode) {
            case 4 -> true;
            default -> mod.isCameraEnabled();
        };

        boolean showIntensitySlider = cfg.hudPosition != AtomConfig.HudPosition.HIDDEN;
        int eY = y + (showIntensitySlider ? 165 : 138);
        AtomHudOverlay.renderHudDemo(g, font, x, y + 2, w, 56, cfg, demoMicMuted, demoDeafened, speaking, camOn);
        if (cfg.hudPosition != AtomConfig.HudPosition.TOP_LEFT && cfg.hudPosition != AtomConfig.HudPosition.TOP_RIGHT) {
            g.text(font, I18n.tr("Прев’ю HUD"), x + 6, y + 8, AtomUiDraw.TEXT_MUTED, true);
        }
        g.text(font, I18n.tr("Елементи HUD"), x + 1, y + 89, AtomUiDraw.TEXT_MUTED, true);
        g.text(font, I18n.tr("Клієнт"), x + 1, eY - 11, AtomUiDraw.TEXT_MUTED, true);
    }
}
