package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/**
 * Clean Vanilla Dark Stone shell hosting 6 focused, zero-duplicate tabs:
 * `Загальні` | `Звук` | `Камера` | `Гравці` | `Групи` | `Додатково`.
 */
public final class AtomScreen extends McCompat.AtomBaseScreen {
    private static final int CARD_W = 460;
    private static final int CARD_H = 276;
    private static final int BODY_PAD = 12;
    private static final int BODY_TOP = 46;
    private static final int BODY_BOTTOM_RESERVE = 34;

    private final Screen parent;
    private final AtomDropdown dropdown = new AtomDropdown();
    private final AtomTab[] tabs = {
            new GeneralQuickTab(),
            new AudioTab(),
            new CameraTab(),
            new SystemTab(),
            new PlayersTab(),
            new GroupsTab(),
            new AdvancedTab()
    };

    private int cardX;
    private int cardY;
    private int activeTab = 0;
    private int camTabX, camTabY, camTabW, camTabH;
    private long resetConfirmUntilMs = 0L;
    private long lastGroupsRevision = -1L;

    public AtomScreen(Screen parent) {
        super(Component.literal("Atom"));
        this.parent = parent;
    }

    private int bodyX() { return cardX + BODY_PAD; }
    private int bodyY() { return cardY + BODY_TOP; }
    private int bodyW() { return CARD_W - BODY_PAD * 2; }
    private int bodyH() { return CARD_H - BODY_TOP - BODY_BOTTOM_RESERVE; }

    private AtomTab.Context makeContext(AtomFabricMod mod) {
        return new AtomTab.Context(mod, this::addRenderableWidget, dropdown, this::rebuildUi, this.width, this.height);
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

    private void switchTab(int index) {
        if (index == activeTab) return;
        tabs[activeTab].onDeactivate();
        activeTab = index;
        dropdown.close();
        rebuildUi();
    }

    private void rebuildUi() {
        this.clearWidgets();
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod == null || mod.client() == null) return;

        if (activeTab == 2 && !mod.isVideoSupportedOnServer()) {
            activeTab = 0;
        }

        // Header: 6 named tabs (52x20) + compact gear tab (22x20) for AdvancedTab
        int tx = cardX + 74;
        int ty = cardY + 11;
        for (int i = 0; i < tabs.length; i++) {
            final int idx = i;
            boolean isGear = (i == 6);
            int tabW = isGear ? 22 : 52;
            AtomButton tabBtn = isGear
                    ? AtomButton.vectorIcon(tx, ty, tabW, 20, () -> activeTab == idx, true, AtomUiDraw::drawGearIcon, () -> switchTab(idx))
                    : AtomButton.tab(tx, ty, tabW, 20, tabs[i].title(), () -> activeTab == idx, () -> switchTab(idx));
            if (i == 2) {
                camTabX = tx;
                camTabY = ty;
                camTabW = tabW;
                camTabH = 20;
                tabBtn.withEnabled(mod::isVideoSupportedOnServer);
            }
            addRenderableWidget(tabBtn);
            tx += tabW + 3;
        }

        // Footer buttons (uniform 68x20, 6px gap)
        int footY = cardY + CARD_H - 27;
        addRenderableWidget(AtomButton.danger(cardX + CARD_W - 154, footY, 68, 20,
                () -> System.currentTimeMillis() < resetConfirmUntilMs ? I18n.tr("Точно?") : I18n.tr("Скинути"),
                () -> System.currentTimeMillis() < resetConfirmUntilMs,
                () -> {
                    long now = System.currentTimeMillis();
                    if (now < resetConfirmUntilMs) {
                        resetConfirmUntilMs = 0L;
                        mod.resetConfig();
                        dropdown.close();
                        rebuildUi();
                    } else {
                        resetConfirmUntilMs = now + 3000L;
                    }
                }));
        addRenderableWidget(AtomButton.primary(cardX + CARD_W - 80, footY, 68, 20, () -> I18n.tr("Готово"), this::onClose));

        tabs[activeTab].build(makeContext(mod), bodyX(), bodyY(), bodyW(), bodyH());
        lastGroupsRevision = mod.groupState().revision();
    }

    @Override
    public void tick() {
        super.tick();
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod != null && activeTab == 5 && mod.groupState().revision() != lastGroupsRevision) {
            rebuildUi();
        }
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void onClose() {
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod != null) {
            mod.stopMicTest();
            mod.saveConfig();
        }
        Minecraft.getInstance().setScreenAndShow(this.parent);
    }

    @Override
    protected void renderAtom(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        g.fill(0, 0, this.width, this.height, 0x77000000);

        AtomFabricMod mod = AtomFabricMod.get();
        AtomConfig cfg = mod.config();
        Font font = this.font;
        int x = cardX;
        int y = cardY;

        AtomUiDraw.drawMcPanel(g, x, y, CARD_W, CARD_H, AtomUiDraw.BG_CARD, AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO);

        // Vertical side flares: center-glowing gradients inside left/right panel borders
        AtomUiDraw.drawSideFlare(g, x + 1, y + 1, CARD_H - 2, 0xFF3A3A3A, true);
        AtomUiDraw.drawSideFlare(g, x + CARD_W - 5, y + 1, CARD_H - 2, 0xFF3A3A3A, false);

        // Header logo + title + engine status square
        AtomUiDraw.drawLogo(g, x + 8, y + 4);
        g.text(font, "Atom", x + 42, y + 17, AtomUiDraw.TEXT_PRIMARY, true);
        g.fill(x + CARD_W - 19, y + 17, x + CARD_W - 11, y + 25, AtomUiDraw.BORDER_OUTER);
        g.fill(x + CARD_W - 18, y + 18, x + CARD_W - 12, y + 24,
                mod.isNativeReady() ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.ACCENT_RED);
        g.fill(x + 12, y + 38, x + CARD_W - 12, y + 39, AtomUiDraw.BORDER_LO);
        g.fill(x + 12, y + 39, x + CARD_W - 12, y + 40, AtomUiDraw.BORDER_HI);

        // Active tab body background/custom visuals
        tabs[activeTab].render(g, font, mod, bodyX(), bodyY(), bodyW(), bodyH(), mouseX, mouseY);

        // Footer divider & status text
        int footY = y + CARD_H - 27;
        g.fill(x + 12, footY - 6, x + CARD_W - 12, footY - 5, AtomUiDraw.BORDER_LO);
        g.fill(x + 12, footY - 5, x + CARD_W - 12, footY - 4, AtomUiDraw.BORDER_HI);

        String proto = mod.client().hud.activeProtocol;
        boolean inServer = Minecraft.getInstance().getCurrentServer() != null;
        boolean udpConn = mod.client().hud.udpConnected;
        String footLeft = !mod.lastError().isEmpty()
                ? mod.lastError()
                : (mod.isMicTesting()
                ? I18n.tr("● Тест мікрофона")
                : (mod.webcam().isBusy()
                ? I18n.tr("● Камера зайнята")
                : (!"NONE".equals(proto)
                ? (udpConn ? I18n.tr("● Підключено (") + proto + ")" : I18n.tr("● Підключення (") + proto + ")...")
                : (inServer ? I18n.tr("○ Не підключено") : (mod.isNativeReady() ? I18n.tr("● Готово") : I18n.tr("○ Рушій не завантажено"))))));
        int footColor = !mod.lastError().isEmpty()
                ? AtomUiDraw.ACCENT_RED
                : (mod.webcam().isBusy() || (!"NONE".equals(proto) && !udpConn)
                ? AtomUiDraw.ACCENT_AMBER
                : (("NONE".equals(proto) && inServer)
                ? AtomUiDraw.ACCENT_RED
                : ((mod.isMicTesting() || udpConn || mod.isNativeReady()) ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.TEXT_MUTED)));
        boolean showDisconnectedIcon = inServer && !udpConn && mod.lastError().isEmpty() && !mod.isMicTesting() && !mod.webcam().isBusy();
        if (showDisconnectedIcon) {
            AtomUiDraw.drawIcon(g, AtomUiDraw.ICON_HEADPHONE_OFF, x + 14, footY + 5, 10, footColor);
            g.text(font, AtomUiDraw.truncate(font, footLeft, 235), x + 27, footY + 6, footColor, true);
        } else {
            g.text(font, AtomUiDraw.truncate(font, footLeft, 248), x + 14, footY + 6, footColor, true);
        }

        renderAtomSuper(g, mouseX, mouseY, partialTick);
        if (!mod.isVideoSupportedOnServer() && AtomUiDraw.hit(mouseX, mouseY, camTabX, camTabY, camTabW, camTabH)) {
            g.nextStratum();
            String tip = I18n.tr("Сервер (") + mod.client().hud.activeProtocol + I18n.tr(") не підтримує камеру");
            int tipW = font.width(tip) + 12;
            int tipX = Math.max(4, Math.min(this.width - tipW - 4, camTabX + (camTabW - tipW) / 2));
            int tipY = camTabY + camTabH + 4;
            AtomUiDraw.drawMcPanel(g, tipX, tipY, tipW, 18, 0xF0181818, AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO);
            g.text(font, tip, tipX + 6, tipY + 5, AtomUiDraw.ACCENT_AMBER, true);
        }
        dropdown.render(g, font, mouseX, mouseY);
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (dropdown.mouseClicked(event)) return true;
        if (super.mouseClicked(event, doubleClick)) return true;
        return tabs[activeTab].mouseClicked(makeContext(AtomFabricMod.get()), event, doubleClick, bodyX(), bodyY(), bodyW(), bodyH());
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        if (tabs[activeTab].mouseDragged(makeContext(AtomFabricMod.get()), event, dx, dy, bodyX(), bodyY(), bodyW(), bodyH())) {
            return true;
        }
        return super.mouseDragged(event, dx, dy);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (tabs[activeTab].mouseReleased(makeContext(AtomFabricMod.get()), event)) {
            return true;
        }
        return super.mouseReleased(event);
    }

    @Override
    public boolean mouseScrolled(double mx, double my, double scrollX, double scrollY) {
        if (dropdown.mouseScrolled(scrollY)) return true;
        if (tabs[activeTab].mouseScrolled(makeContext(AtomFabricMod.get()), mx, my, scrollY, bodyX(), bodyY(), bodyW(), bodyH())) {
            return true;
        }
        return super.mouseScrolled(mx, my, scrollX, scrollY);
    }

    @Override
    public boolean charTyped(CharacterEvent event) {
        if (tabs[activeTab].charTyped(makeContext(AtomFabricMod.get()), event)) return true;
        return super.charTyped(event);
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (dropdown.keyPressed(event)) return true;
        if (tabs[activeTab].keyPressed(makeContext(AtomFabricMod.get()), event)) return true;
        return super.keyPressed(event);
    }
}
