package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import com.mojang.blaze3d.platform.InputConstants;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.ui.AtomGroupState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;
import net.minecraft.util.FormattedCharSequence;

import java.util.List;

/**
 * Voice groups / rooms tab (`Групи`).
 */
public final class GroupsTab implements AtomTab {
    private EditBox nameBox;
    private EditBox passBox;
    private String newGroupName = "";
    private String newGroupPass = "";
    private String feedback = "";

    @Override
    public String title() {
        return I18n.tr("Групи");
    }

    @Override
    public void onDeactivate() {
        nameBox = null;
        passBox = null;
        feedback = "";
    }

    private void createGroupFromInputs(Context ctx) {
        ctx.mod().createGroup(newGroupName, newGroupPass);
        newGroupName = "";
        newGroupPass = "";
        feedback = I18n.tr("Групу створено!");
        ctx.rebuild().run();
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomGroupState gs = ctx.mod().groupState();
        AtomGroupState.GroupInfo active = gs.activeGroup();
        boolean inGroup = active != null;
        int formY = y + (inGroup ? 36 : 2);
        int listY = formY + 26;
        int maxVisible = inGroup ? 4 : 5;
        int nameW = w - 192;

        if (active != null) {
            ctx.addWidget().accept(AtomButton.danger(x + w - 64, y + 6, 60, 20,
                    () -> I18n.tr("Вийти"), () -> true, () -> {
                        ctx.mod().leaveGroup();
                        feedback = "";
                        ctx.rebuild().run();
                    }));
        }

        Font font = Minecraft.getInstance().font;
        nameBox = new EditBox(font, x, formY, nameW, 20, Component.literal(I18n.tr("Назва групи")));
        nameBox.setMaxLength(24);
        nameBox.setHint(Component.literal(I18n.tr("Назва групи")));
        nameBox.setValue(newGroupName);
        nameBox.setResponder(v -> newGroupName = v);
        ctx.addWidget().accept(nameBox);

        passBox = new EditBox(font, x + nameW + 6, formY, 108, 20, Component.literal(I18n.tr("Пароль")));
        passBox.setMaxLength(16);
        passBox.setHint(Component.literal(I18n.tr("Пароль (опц.)")));
        passBox.setValue(newGroupPass);
        passBox.addFormatter((text, pos) -> FormattedCharSequence.forward("*".repeat(text.length()), Style.EMPTY));
        passBox.setResponder(v -> newGroupPass = v);
        ctx.addWidget().accept(passBox);

        ctx.addWidget().accept(AtomButton.primary(x + w - 72, formY, 72, 20, () -> I18n.tr("Створити"),
                () -> createGroupFromInputs(ctx)));

        List<AtomGroupState.GroupInfo> list = gs.listGroups();
        for (int i = 0; i < Math.min(maxVisible, list.size()); i++) {
            AtomGroupState.GroupInfo gi = list.get(i);
            if (active != null && active.id().equals(gi.id())) continue;
            int ry = listY + i * 30;
            ctx.addWidget().accept(AtomButton.primary(x + w - 64, ry + 3, 60, 20, () -> I18n.tr("Увійти"), () -> {
                boolean ok = ctx.mod().joinGroup(gi.id(), newGroupPass);
                feedback = ok ? "" : I18n.tr("Невірний пароль");
                ctx.rebuild().run();
            }));
        }
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomGroupState gs = mod.groupState();
        AtomGroupState.GroupInfo active = gs.activeGroup();
        boolean inGroup = active != null;
        int formY = y + (inGroup ? 36 : 2);
        int listY = formY + 26;
        int maxVisible = inGroup ? 4 : 5;

        if (active != null) {
            AtomUiDraw.drawMcPanel(g, x, y + 2, w, 28,
                    0xFF1E3A2A,
                    AtomUiDraw.ACCENT_GREEN,
                    AtomUiDraw.BORDER_LO);
            if (active.passwordProtected()) AtomUiDraw.drawLockIcon(g, x + 8, y + 11, AtomUiDraw.ACCENT_AMBER);
            g.text(font, AtomUiDraw.truncate(font, I18n.tr("Активна: ") + active.name() + " (" + active.memberCount() + ")", w - 90),
                    x + (active.passwordProtected() ? 21 : 8), y + 12, AtomUiDraw.TEXT_PRIMARY, true);
        }

        if (!feedback.isEmpty()) {
            g.text(font, feedback, x + 1, formY + 21, AtomUiDraw.ACCENT_AMBER, true);
        }

        List<AtomGroupState.GroupInfo> list = gs.listGroups();
        if (list.isEmpty()) {
            int slotH = 190 - (listY - y);
            AtomUiDraw.drawMcSlot(g, x, listY, w, slotH);
            String m = I18n.tr("Список груп порожній");
            g.text(font, m, x + (w - font.width(m)) / 2, listY + (slotH - 8) / 2, AtomUiDraw.TEXT_MUTED, true);
            return;
        }
        for (int i = 0; i < Math.min(maxVisible, list.size()); i++) {
            AtomGroupState.GroupInfo gi = list.get(i);
            int ry = listY + i * 30;
            AtomUiDraw.drawMcPanel(g, x, ry, w, 26, AtomUiDraw.BG_PANEL, AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO);
            int nx = x + 8;
            if (gi.passwordProtected()) {
                AtomUiDraw.drawLockIcon(g, nx, ry + 8, AtomUiDraw.ACCENT_AMBER);
                nx += 13;
            }
            g.text(font, AtomUiDraw.truncate(font, gi.name(), w - 110) + " • " + gi.memberCount(), nx, ry + 9, AtomUiDraw.TEXT_PRIMARY, true);
        }
    }

    @Override
    public boolean keyPressed(Context ctx, KeyEvent event) {
        if ((nameBox != null && nameBox.isFocused()) || (passBox != null && passBox.isFocused())) {
            if (event.key() == InputConstants.KEY_RETURN || event.key() == InputConstants.KEY_NUMPADENTER) {
                createGroupFromInputs(ctx);
                return true;
            }
        }
        return false;
    }
}
