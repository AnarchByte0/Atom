package dev.atom.voice.fabric.ui;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.config.AtomMigration;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.I18n;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

import java.util.ArrayList;
import java.util.List;

/**
 * Compact single-screen first-run setup shown once when the player first opens Atom.
 * Covers privacy defaults, microphone selection + live VU check, activation mode, and default keys.
 */
public final class AtomOnboardingScreen extends McCompat.AtomBaseScreen {
    private static final int CARD_W = 420;
    private static final int CARD_H = 248;
    private static final int PAD = 14;
    private static final String DD_INPUT = "onboard_in";

    private final Screen parent;
    private final AtomDropdown dropdown = new AtomDropdown();
    private int cardX;
    private int cardY;
    private boolean finished = false;
    private String importFeedback = "";

    public AtomOnboardingScreen(Screen parent) {
        super(Component.literal("Atom"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        this.cardX = (this.width - CARD_W) / 2;
        this.cardY = (this.height - CARD_H) / 2;
        rebuildUi();
    }

    @Override
    protected void repositionElements() {
        this.cardX = (this.width - CARD_W) / 2;
        this.cardY = (this.height - CARD_H) / 2;
        rebuildUi();
    }

    private void rebuildUi() {
        this.clearWidgets();
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod == null || mod.client() == null) return;
        AtomConfig cfg = mod.config();

        int x = cardX + PAD;
        int w = CARD_W - PAD * 2;

        // Microphone picker + refresh + test button
        int micY = cardY + 92;
        int refreshW = 20;
        int testW = 132;
        int ddW = w - refreshW - testW - 12;

        addRenderableWidget(AtomButton.textPill(x, micY, ddW, 20,
                () -> (dropdown.isOpen(DD_INPUT) ? "▴ " : "▾ ") + I18n.tr("Вхід: ") + mod.currentInputDeviceLabel(),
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
                    dropdown.toggle(DD_INPUT, x, micY + 22, ddW, this.width, this.height, opts);
                }));

        addRenderableWidget(AtomButton.vectorIcon(x + ddW + 6, micY, refreshW, 20,
                () -> false, false, AtomUiDraw::drawRefreshIcon, () -> { dropdown.close(); mod.refreshDevices(); }));

        addRenderableWidget(AtomButton.danger(x + w - testW, micY, testW, 20,
                () -> mod.isMicTesting() ? I18n.tr("Зупинити") : I18n.tr("Тест мікро"),
                mod::isMicTesting,
                mod::toggleMicTest)
                .withEnabled(() -> mod.isMicTesting() || mod.canTestMic()));

        // Activation mode (Auto AI / Threshold / PTT)
        int actY = cardY + 150;
        int gap = 6;
        int segW = (w - gap * 2) / 3;
        addRenderableWidget(AtomButton.tab(x, actY, segW, 20, I18n.tr("Авто (AI)"),
                () -> !cfg.pushToTalk && cfg.voiceActivationAuto,
                () -> {
                    cfg.pushToTalk = false;
                    cfg.voiceActivationAuto = true;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        addRenderableWidget(AtomButton.tab(x + segW + gap, actY, segW, 20, I18n.tr("Поріг"),
                () -> !cfg.pushToTalk && !cfg.voiceActivationAuto,
                () -> {
                    cfg.pushToTalk = false;
                    cfg.voiceActivationAuto = false;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));
        addRenderableWidget(AtomButton.tab(x + (segW + gap) * 2, actY, w - (segW + gap) * 2, 20, I18n.tr("Клавіша (PTT)"),
                () -> cfg.pushToTalk,
                () -> {
                    cfg.pushToTalk = true;
                    mod.syncLoopbackParams();
                    mod.saveConfig();
                }));

        // Footer buttons
        int footY = cardY + CARD_H - 28;
        java.nio.file.Path gameDir = net.fabricmc.loader.api.FabricLoader.getInstance().getGameDir();
        boolean hasSvc = AtomMigration.hasSvcConfig(gameDir);
        boolean hasPlasmo = AtomMigration.hasPlasmoConfig(gameDir);
        int leftBtnX = x;
        addRenderableWidget(AtomButton.textPill(leftBtnX, footY, 72, 20,
                () -> I18n.tr("Пропустити"), false, () -> finish(false)));
        leftBtnX += 76;
        if (hasSvc) {
            addRenderableWidget(AtomButton.textPill(leftBtnX, footY, 82, 20,
                    () -> importFeedback.isEmpty() ? I18n.tr("Імпорт із SVC") : importFeedback,
                    false, () -> {
                        var res = mod.importFromSvc();
                        importFeedback = res.success() ? I18n.tr("Імпортовано!") : I18n.tr("Конфіг не знайдено");
                    }));
        } else if (hasPlasmo) {
            addRenderableWidget(AtomButton.textPill(leftBtnX, footY, 92, 20,
                    () -> importFeedback.isEmpty() ? I18n.tr("Імпорт із Plasmo") : importFeedback,
                    false, () -> {
                        var res = mod.importFromPlasmo();
                        importFeedback = res.success() ? I18n.tr("Імпортовано!") : I18n.tr("Конфіг не знайдено");
                    }));
        }
        addRenderableWidget(AtomButton.textPill(x + w - 166, footY, 90, 20,
                () -> I18n.tr("Налаштування"), false, () -> finish(true)));
        addRenderableWidget(AtomButton.primary(x + w - 72, footY, 72, 20,
                () -> I18n.tr("Готово"), () -> finish(false)));
    }

    private void finish(boolean openSettings) {
        if (finished) return;
        finished = true;
        dropdown.close();
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod != null) {
            mod.stopMicTest();
            mod.config().onboardingCompleted = true;
            mod.saveConfig();
        }
        Minecraft mc = Minecraft.getInstance();
        if (openSettings) {
            mc.setScreenAndShow(new AtomScreen(this.parent));
        } else {
            mc.setScreenAndShow(this.parent);
        }
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void onClose() {
        finish(false);
    }

    @Override
    protected void renderAtom(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        g.fill(0, 0, this.width, this.height, 0x77000000);

        AtomFabricMod mod = AtomFabricMod.get();
        Font font = this.font;
        int x = cardX;
        int y = cardY;
        int innerX = x + PAD;
        int innerW = CARD_W - PAD * 2;

        AtomUiDraw.drawMcPanel(g, x, y, CARD_W, CARD_H, AtomUiDraw.BG_CARD, AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO);

        // Header
        AtomUiDraw.drawLogo(g, x + 10, y + 4);
        g.text(font, "Atom - " + I18n.tr("Швидкий старт"), x + 46, y + 17, AtomUiDraw.TEXT_PRIMARY, true);
        g.fill(x + 12, y + 38, x + CARD_W - 12, y + 39, AtomUiDraw.BORDER_LO);
        g.fill(x + 12, y + 39, x + CARD_W - 12, y + 40, AtomUiDraw.BORDER_HI);

        // Privacy & defaults box
        AtomUiDraw.drawMcSlot(g, innerX, y + 48, innerW, 34);
        g.text(font,
                AtomUiDraw.truncate(font, I18n.tr("Камера вимкнена за замовчуванням — вмикається лише вручну."), innerW - 14),
                innerX + 8, y + 54, AtomUiDraw.ACCENT_GREEN, true);
        g.text(font,
                AtomUiDraw.truncate(font, I18n.tr("Голос і відео зашифровані та передаються лише на сервер гри."), innerW - 14),
                innerX + 8, y + 67, AtomUiDraw.TEXT_MUTED, true);

        // Live VU meter under microphone picker
        int vuY = y + 118;
        int vuH = 12;
        AtomUiDraw.drawMcSlot(g, innerX, vuY, innerW, vuH);
        float level = mod != null ? Math.max(0.0f, Math.min(1.0f, mod.liveVoiceStrength())) : 0.0f;
        int fillW = Math.round((innerW - 4) * level);
        if (fillW > 0) {
            int barColor = (mod != null && mod.isSpeaking()) ? AtomUiDraw.ACCENT_GREEN : 0xFF2D6A4F;
            g.fill(innerX + 2, vuY + 2, innerX + 2 + fillW, vuY + vuH - 2, barColor);
        }

        // Activation mode label
        g.text(font, I18n.tr("Активація голосу"), innerX, y + 138, AtomUiDraw.TEXT_MUTED, true);

        // Quick keys summary bar
        int keysY = y + 180;
        AtomUiDraw.drawMcSlot(g, innerX, keysY, innerW, 22);
        String keysText = AtomUiDraw.truncate(font,
                I18n.tr("Клавіші: V Меню · M Мут · H Звук · N Камера · Alt Шепіт"), innerW - 12);
        g.text(font, keysText, innerX + (innerW - font.width(keysText)) / 2, keysY + 7, AtomUiDraw.TEXT_PRIMARY, true);

        // Footer divider
        int footY = y + CARD_H - 28;
        g.fill(x + 12, footY - 8, x + CARD_W - 12, footY - 7, AtomUiDraw.BORDER_LO);
        g.fill(x + 12, footY - 7, x + CARD_W - 12, footY - 6, AtomUiDraw.BORDER_HI);

        renderAtomSuper(g, mouseX, mouseY, partialTick);
        dropdown.render(g, font, mouseX, mouseY);
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (dropdown.mouseClicked(event)) return true;
        return super.mouseClicked(event, doubleClick);
    }

    @Override
    public boolean mouseScrolled(double mx, double my, double scrollX, double scrollY) {
        if (dropdown.mouseScrolled(scrollY)) return true;
        return super.mouseScrolled(mx, my, scrollX, scrollY);
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (dropdown.keyPressed(event)) return true;
        return super.keyPressed(event);
    }
}
