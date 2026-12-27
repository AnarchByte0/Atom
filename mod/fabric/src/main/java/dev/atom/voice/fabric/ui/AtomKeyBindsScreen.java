package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import com.mojang.blaze3d.platform.InputConstants;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.AtomFabricMod.KeyAction;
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
 * Single-slot multi-key chord recorder for Atom hotkeys.
 * Click a row's button, hold 1–3 keys or mouse buttons (e.g. Left Ctrl + Mouse 5),
 * and release to save the exact combo directly in one slot.
 */
public final class AtomKeyBindsScreen extends McCompat.AtomBaseScreen {
    private static final int CARD_W = 380;
    private static final int CARD_H = 242;

    private final Screen parent;
    private int cardX;
    private int cardY;

    private KeyAction recordingAction = null;
    private final List<InputConstants.Key> recorded = new ArrayList<>();

    public AtomKeyBindsScreen(Screen parent) {
        super(Component.literal(I18n.tr("Atom — Гарячі клавіші")));
        this.parent = parent;
    }

    @Override
    protected void init() {
        this.cardX = (this.width - CARD_W) / 2;
        this.cardY = (this.height - CARD_H) / 2;
        rebuildUi();
    }

    private void rebuildUi() {
        this.clearWidgets();
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod == null) return;

        KeyAction[] actions = KeyAction.values();
        int rowStartY = cardY + 46;
        int rowStride = 26;
        for (int i = 0; i < actions.length; i++) {
            final KeyAction action = actions[i];
            int ry = rowStartY + i * rowStride;
            addRenderableWidget(AtomButton.tab(cardX + CARD_W - 228, ry, 150, 20,
                    () -> formatButtonText(mod, action),
                    () -> recordingAction == action,
                    () -> {
                        if (recordingAction == action) {
                            recordingAction = null;
                            recorded.clear();
                        } else {
                            recordingAction = action;
                            recorded.clear();
                        }
                    }));
            addRenderableWidget(AtomButton.textPill(cardX + CARD_W - 72, ry, 60, 20,
                    () -> I18n.tr("Скинути"), false,
                    () -> {
                        recordingAction = null;
                        recorded.clear();
                        mod.resetActionBind(action);
                    }));
        }

        addRenderableWidget(AtomButton.primary(cardX + CARD_W - 80, cardY + CARD_H - 27, 68, 20,
                () -> I18n.tr("Готово"), this::onClose));
    }

    private String formatButtonText(AtomFabricMod mod, KeyAction action) {
        if (recordingAction == action) {
            if (recorded.isEmpty()) return I18n.tr("> Затисніть клавіші <");
            StringBuilder sb = new StringBuilder("> ");
            for (int i = 0; i < recorded.size(); i++) {
                if (i > 0) sb.append(" + ");
                sb.append(recorded.get(i).getDisplayName().getString());
            }
            sb.append(" <");
            return sb.toString();
        }
        return mod.actionBindLabel(action);
    }

    private void commitRecording() {
        if (recordingAction == null) return;
        AtomFabricMod mod = AtomFabricMod.get();
        if (mod != null && !recorded.isEmpty()) {
            mod.setActionChord(recordingAction, new ArrayList<>(recorded));
        }
        recordingAction = null;
        recorded.clear();
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void onClose() {
        recordingAction = null;
        recorded.clear();
        Minecraft.getInstance().setScreenAndShow(this.parent);
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (recordingAction != null) {
            if (event.key() == InputConstants.KEY_ESCAPE) {
                AtomFabricMod mod = AtomFabricMod.get();
                if (mod != null) {
                    mod.setActionChord(recordingAction, List.of());
                }
                recordingAction = null;
                recorded.clear();
                return true;
            }
            InputConstants.Key k = McCompat.keyTypeKeyboard().getOrCreate(event.key());
            if (!recorded.contains(k) && recorded.size() < 3) {
                recorded.add(k);
            }
            return true;
        }
        return super.keyPressed(event);
    }

    @Override
    public boolean keyReleased(KeyEvent event) {
        if (recordingAction != null && !recorded.isEmpty()) {
            commitRecording();
            return true;
        }
        return super.keyReleased(event);
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (recordingAction != null) {
            InputConstants.Key k = InputConstants.Type.MOUSE.getOrCreate(event.button());
            if (!recorded.contains(k) && recorded.size() < 3) {
                recorded.add(k);
            }
            return true;
        }
        return super.mouseClicked(event, doubleClick);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (recordingAction != null && !recorded.isEmpty()) {
            commitRecording();
            return true;
        }
        return super.mouseReleased(event);
    }

    @Override
    protected void renderAtom(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        g.fill(0, 0, this.width, this.height, 0x77000000);
        AtomUiDraw.drawMcPanel(g, cardX, cardY, CARD_W, CARD_H,
                AtomUiDraw.BG_CARD, AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO);

        Font font = this.font;
        g.text(font, I18n.tr("Atom — Гарячі клавіші"), cardX + 14, cardY + 12, AtomUiDraw.TEXT_PRIMARY, true);
        String hint = I18n.tr("Затисніть 1–3 клавіші разом (напр. Ctrl + Mouse 5), ESC — очистити");
        g.text(font, AtomUiDraw.truncate(font, hint, CARD_W - 28), cardX + 14, cardY + 26, AtomUiDraw.TEXT_MUTED, true);
        g.fill(cardX + 12, cardY + 38, cardX + CARD_W - 12, cardY + 39, AtomUiDraw.BORDER_LO);
        g.fill(cardX + 12, cardY + 39, cardX + CARD_W - 12, cardY + 40, AtomUiDraw.BORDER_HI);

        KeyAction[] actions = KeyAction.values();
        int rowStartY = cardY + 46;
        int rowStride = 26;
        for (int i = 0; i < actions.length; i++) {
            int ry = rowStartY + i * rowStride;
            g.text(font, I18n.tr(actions[i].label()), cardX + 14, ry + 6, AtomUiDraw.TEXT_PRIMARY, true);
        }

        int footY = cardY + CARD_H - 27;
        g.fill(cardX + 12, footY - 6, cardX + CARD_W - 12, footY - 5, AtomUiDraw.BORDER_LO);
        g.fill(cardX + 12, footY - 5, cardX + CARD_W - 12, footY - 4, AtomUiDraw.BORDER_HI);
        renderAtomSuper(g, mouseX, mouseY, partialTick);
    }
}
