package dev.atom.voice.fabric.ui;

import com.mojang.blaze3d.platform.InputConstants;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.I18n;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.ui.AtomGroupState;
import dev.atom.voice.ui.AtomGroupState.GroupInfo;
import dev.atom.voice.ui.AtomGroupState.GroupType;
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
 * Polished voice groups / rooms tab (`Групи`):
 * - Active group banner with type badge & lock icon
 * - 2-row creation form with password + group type (`Звичайна` / `Відкрита` / `Ізольована`)
 * - Scrollable group list with inline password prompt for locked rooms
 * - Server `groupsEnabled` & `wrongPassword` feedback
 */
public final class GroupsTab implements AtomTab {
    private static final int ROW_H = 26;
    private static final int ROW_STRIDE = 28;

    private EditBox nameBox;
    private EditBox passBox;
    private EditBox joinPassBox;

    private String newGroupName = "";
    private String newGroupPass = "";
    private GroupType newGroupType = GroupType.NORMAL;

    private String joiningGroupId = null;
    private String joinPass = "";
    private String feedback = "";
    private int scrollOffset = 0;

    @Override
    public String title() {
        return I18n.tr("Групи");
    }

    @Override
    public void onDeactivate() {
        nameBox = null;
        passBox = null;
        joinPassBox = null;
        joiningGroupId = null;
        joinPass = "";
        feedback = "";
    }

    private void createGroupFromInputs(Context ctx) {
        ctx.mod().groupState().setLastError("");
        ctx.mod().createGroup(newGroupName, newGroupPass, newGroupType);
        newGroupName = "";
        newGroupPass = "";
        joiningGroupId = null;
        joinPass = "";
        feedback = I18n.tr("Групу створено!");
        ctx.rebuild().run();
    }

    private void submitJoinPassword(Context ctx, String groupId) {
        ctx.mod().groupState().setLastError("");
        boolean ok = ctx.mod().joinGroup(groupId, joinPass);
        if (ok) {
            joiningGroupId = null;
            joinPass = "";
            feedback = "";
        } else {
            feedback = I18n.tr("Невірний пароль");
        }
        ctx.rebuild().run();
    }

    private static int typeColor(GroupType type) {
        return switch (type) {
            case OPEN -> AtomUiDraw.BORDER_ACCENT;      // Diamond cyan
            case ISOLATED -> AtomUiDraw.ACCENT_AMBER;   // Gold amber
            case NORMAL -> AtomUiDraw.ACCENT_GREEN;     // Emerald green
        };
    }

    private static String typeHint(GroupType type) {
        return switch (type) {
            case OPEN -> I18n.tr("Усі поруч чують вас");
            case ISOLATED -> I18n.tr("Лише учасники групи");
            case NORMAL -> I18n.tr("Група + поруч");
        };
    }

    private int listStartY(int y, boolean inGroup) {
        return y + (inGroup ? 34 : 2) + 50;
    }

    private int maxVisibleRows(int y, int h, int listY) {
        return Math.max(2, (h - (listY - y) - 2) / ROW_STRIDE);
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomGroupState gs = ctx.mod().groupState();
        if (!gs.groupsEnabled()) {
            nameBox = null;
            passBox = null;
            joinPassBox = null;
            return;
        }

        GroupInfo active = gs.activeGroup();
        boolean inGroup = active != null;
        int formY = y + (inGroup ? 34 : 2);
        int listY = listStartY(y, inGroup);
        int maxVisible = maxVisibleRows(y, h, listY);

        if (active != null) {
            ctx.addWidget().accept(AtomButton.textPill(x + w - 144, y + 5, 74, 20,
                    () -> I18n.tr("Запросити"), false, () -> {
                        Minecraft mc = Minecraft.getInstance();
                        List<AtomDropdown.Option> opts = new java.util.ArrayList<>();
                        if (mc.level != null && mc.player != null) {
                            for (var p : mc.level.players()) {
                                if (p.getUUID().equals(mc.player.getUUID())) continue;
                                String pName = p.getName().getString();
                                opts.add(new AtomDropdown.Option(pName, false, () -> {
                                    ctx.mod().invitePlayerToGroup(pName);
                                    feedback = I18n.tr("Запрошення надіслано!");
                                    ctx.rebuild().run();
                                }));
                            }
                        }
                        if (opts.isEmpty()) {
                            feedback = I18n.tr("Немає гравців поруч");
                            ctx.rebuild().run();
                        } else {
                            ctx.dropdown().toggle("group_invite", x + w - 144, y + 27, 130, ctx.screenW(), ctx.screenH(), opts);
                        }
                    }));
            ctx.addWidget().accept(AtomButton.danger(x + w - 66, y + 5, 62, 20,
                    () -> I18n.tr("Вийти"), () -> true, () -> {
                        ctx.mod().leaveGroup();
                        gs.setLastError("");
                        joiningGroupId = null;
                        joinPass = "";
                        feedback = "";
                        ctx.rebuild().run();
                    }));
        }

        Font font = Minecraft.getInstance().font;
        // Row 1: Group name + optional password
        int passW = 128;
        int nameW = w - passW - 6;
        nameBox = new EditBox(font, x, formY, nameW, 20, Component.literal(I18n.tr("Назва групи")));
        nameBox.setMaxLength(24);
        nameBox.setHint(Component.literal(I18n.tr("Назва групи")));
        nameBox.setValue(newGroupName);
        nameBox.setResponder(v -> newGroupName = v);
        ctx.addWidget().accept(nameBox);

        passBox = new EditBox(font, x + nameW + 6, formY, passW, 20, Component.literal(I18n.tr("Пароль")));
        passBox.setMaxLength(16);
        passBox.setHint(Component.literal(I18n.tr("Пароль (опц.)")));
        passBox.setValue(newGroupPass);
        passBox.addFormatter((text, pos) -> FormattedCharSequence.forward("*".repeat(text.length()), Style.EMPTY));
        passBox.setResponder(v -> newGroupPass = v);
        ctx.addWidget().accept(passBox);

        // Row 2: Group type cycler + Create button
        int row2Y = formY + 24;
        ctx.addWidget().accept(AtomButton.tab(x, row2Y, 128, 20,
                () -> I18n.tr("Тип: ") + I18n.tr(newGroupType.label()),
                () -> false,
                () -> {
                    newGroupType = newGroupType.next();
                    ctx.rebuild().run();
                }));

        ctx.addWidget().accept(AtomButton.primary(x + w - 76, row2Y, 76, 20,
                () -> I18n.tr("Створити"),
                () -> createGroupFromInputs(ctx)));

        // Group list rows
        List<GroupInfo> list = gs.listGroups();
        int maxScroll = Math.max(0, list.size() - maxVisible);
        if (scrollOffset > maxScroll) scrollOffset = maxScroll;
        if (scrollOffset < 0) scrollOffset = 0;

        boolean hasScrollbar = list.size() > maxVisible;
        int rowW = hasScrollbar ? (w - 8) : w;
        joinPassBox = null;

        for (int vis = 0; vis < Math.min(maxVisible, list.size() - scrollOffset); vis++) {
            GroupInfo gi = list.get(scrollOffset + vis);
            int ry = listY + vis * ROW_STRIDE;

            if (active != null && active.id().equals(gi.id())) {
                continue;
            }

            if (gi.id().equals(joiningGroupId)) {
                int jBoxW = 112;
                int okW = 34;
                int cancelW = 20;
                int controlsX = x + rowW - (jBoxW + okW + cancelW + 10);
                joinPassBox = new EditBox(font, controlsX, ry + 3, jBoxW, 20, Component.literal(I18n.tr("Введіть пароль")));
                joinPassBox.setMaxLength(16);
                joinPassBox.setHint(Component.literal(I18n.tr("Введіть пароль")));
                joinPassBox.setValue(joinPass);
                joinPassBox.addFormatter((text, pos) -> FormattedCharSequence.forward("*".repeat(text.length()), Style.EMPTY));
                joinPassBox.setResponder(v -> joinPass = v);
                joinPassBox.setFocused(true);
                ctx.addWidget().accept(joinPassBox);

                ctx.addWidget().accept(AtomButton.primary(controlsX + jBoxW + 3, ry + 3, okW, 20,
                        () -> "OK", () -> submitJoinPassword(ctx, gi.id())));
                ctx.addWidget().accept(AtomButton.danger(controlsX + jBoxW + okW + 6, ry + 3, cancelW, 20,
                        () -> "✕", () -> true, () -> {
                            joiningGroupId = null;
                            joinPass = "";
                            feedback = "";
                            ctx.rebuild().run();
                        }));
            } else {
                ctx.addWidget().accept(AtomButton.primary(x + rowW - 64, ry + 3, 60, 20,
                        () -> I18n.tr("Увійти"), () -> {
                            gs.setLastError("");
                            if (gi.passwordProtected()) {
                                joiningGroupId = gi.id();
                                joinPass = "";
                                feedback = "";
                                ctx.rebuild().run();
                            } else {
                                boolean ok = ctx.mod().joinGroup(gi.id(), "");
                                feedback = ok ? "" : I18n.tr("Невірний пароль");
                                ctx.rebuild().run();
                            }
                        }));
            }
        }
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        AtomGroupState gs = mod.groupState();
        if (!gs.groupsEnabled()) {
            AtomUiDraw.drawMcSlot(g, x, y + 6, w, Math.max(80, h - 12));
            String msg = I18n.tr("Групи вимкнено на цьому сервері");
            g.text(font, msg, x + (w - font.width(msg)) / 2, y + h / 2 - 4, AtomUiDraw.TEXT_MUTED, true);
            return;
        }

        GroupInfo active = gs.activeGroup();
        boolean inGroup = active != null;
        int formY = y + (inGroup ? 34 : 2);
        int row2Y = formY + 24;
        int listY = listStartY(y, inGroup);
        int maxVisible = maxVisibleRows(y, h, listY);

        // Active group banner
        if (active != null) {
            AtomUiDraw.drawMcPanel(g, x, y + 2, w, 26,
                    0xFF1E3A2A,
                    AtomUiDraw.ACCENT_GREEN,
                    AtomUiDraw.BORDER_LO);
            int ax = x + 8;
            if (active.passwordProtected()) {
                AtomUiDraw.drawLockIcon(g, ax, y + 10, AtomUiDraw.ACCENT_AMBER);
                ax += 13;
            }
            String badge = "[" + I18n.tr(active.type().label()) + "]";
            String namePart = AtomUiDraw.truncate(font, active.name(), w - 190);
            g.text(font, namePart, ax, y + 11, AtomUiDraw.TEXT_PRIMARY, true);
            int bx = ax + font.width(namePart) + 6;
            g.text(font, badge, bx, y + 11, typeColor(active.type()), true);
            g.text(font, "• " + active.memberCount(), bx + font.width(badge) + 5, y + 11, AtomUiDraw.TEXT_MUTED, true);
        }

        // Row 2 hint or error/feedback message
        String statusText = !gs.lastError().isEmpty() ? I18n.tr(gs.lastError()) : feedback;
        int hintColor = AtomUiDraw.TEXT_MUTED;
        if (!statusText.isEmpty()) {
            hintColor = (statusText.equals(I18n.tr("Групу створено!")) || statusText.equals(I18n.tr("Запрошення надіслано!")))
                    ? AtomUiDraw.ACCENT_GREEN
                    : AtomUiDraw.ACCENT_AMBER;
        } else {
            statusText = typeHint(newGroupType);
        }
        int maxHintW = Math.max(40, w - 128 - 84);
        g.text(font, AtomUiDraw.truncate(font, statusText, maxHintW), x + 134, row2Y + 6, hintColor, true);

        // Group list
        List<GroupInfo> list = gs.listGroups();
        if (list.isEmpty()) {
            int slotH = Math.max(48, h - (listY - y) - 2);
            AtomUiDraw.drawMcSlot(g, x, listY, w, slotH);
            String m = I18n.tr("Список груп порожній");
            g.text(font, m, x + (w - font.width(m)) / 2, listY + (slotH - 8) / 2, AtomUiDraw.TEXT_MUTED, true);
            return;
        }

        boolean hasScrollbar = list.size() > maxVisible;
        int rowW = hasScrollbar ? (w - 8) : w;
        int visibleCount = Math.min(maxVisible, list.size() - scrollOffset);

        for (int vis = 0; vis < visibleCount; vis++) {
            GroupInfo gi = list.get(scrollOffset + vis);
            int ry = listY + vis * ROW_STRIDE;
            boolean isActiveRow = active != null && active.id().equals(gi.id());
            boolean isJoiningRow = gi.id().equals(joiningGroupId);

            int fill = isActiveRow ? 0xFF1E3A2A : AtomUiDraw.BG_PANEL;
            int hi = isActiveRow ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.BORDER_HI;
            AtomUiDraw.drawMcPanel(g, x, ry, rowW, ROW_H, fill, hi, AtomUiDraw.BORDER_LO);

            int nx = x + 8;
            if (gi.passwordProtected()) {
                AtomUiDraw.drawLockIcon(g, nx, ry + 8, AtomUiDraw.ACCENT_AMBER);
                nx += 13;
            }

            if (isJoiningRow) {
                int maxNameW = Math.max(40, rowW - 196);
                g.text(font, AtomUiDraw.truncate(font, gi.name(), maxNameW), nx, ry + 9, AtomUiDraw.TEXT_PRIMARY, true);
            } else {
                String badge = "[" + I18n.tr(gi.type().label()) + "]";
                String countTxt = "• " + gi.memberCount();
                int reservedRight = 72 + font.width(badge) + font.width(countTxt) + 16;
                String nameStr = AtomUiDraw.truncate(font, gi.name(), Math.max(40, rowW - reservedRight - (nx - x)));
                g.text(font, nameStr, nx, ry + 9, AtomUiDraw.TEXT_PRIMARY, true);
                int bx = nx + font.width(nameStr) + 6;
                g.text(font, badge, bx, ry + 9, typeColor(gi.type()), true);
                g.text(font, countTxt, bx + font.width(badge) + 5, ry + 9, AtomUiDraw.TEXT_MUTED, true);

                if (isActiveRow) {
                    String activeLbl = I18n.tr("Активна");
                    g.text(font, activeLbl, x + rowW - font.width(activeLbl) - 10, ry + 9, AtomUiDraw.ACCENT_GREEN, true);
                }
            }
        }

        // Scrollbar when list exceeds visible rows
        if (hasScrollbar) {
            int trackX = x + w - 5;
            int trackH = maxVisible * ROW_STRIDE - 2;
            g.fill(trackX, listY, trackX + 4, listY + trackH, AtomUiDraw.BG_SLOT);
            int thumbH = Math.max(14, Math.round(trackH * (visibleCount / (float) list.size())));
            int maxScroll = Math.max(1, list.size() - maxVisible);
            int thumbY = listY + Math.round((trackH - thumbH) * (scrollOffset / (float) maxScroll));
            g.fill(trackX + 1, thumbY, trackX + 3, thumbY + thumbH, AtomUiDraw.BORDER_HI);
        }
    }

    @Override
    public boolean mouseScrolled(Context ctx, double mx, double my, double scrollY, int x, int y, int w, int h) {
        AtomGroupState gs = ctx.mod().groupState();
        boolean inGroup = gs.activeGroup() != null;
        int listY = listStartY(y, inGroup);
        int maxVisible = maxVisibleRows(y, h, listY);
        int total = gs.listGroups().size();
        if (total <= maxVisible || my < listY || my > y + h) {
            return false;
        }
        int delta = scrollY > 0 ? -1 : 1;
        int maxScroll = Math.max(0, total - maxVisible);
        int next = Math.max(0, Math.min(maxScroll, scrollOffset + delta));
        if (next != scrollOffset) {
            scrollOffset = next;
            ctx.rebuild().run();
            return true;
        }
        return false;
    }

    @Override
    public boolean keyPressed(Context ctx, KeyEvent event) {
        if (joinPassBox != null && joinPassBox.isFocused() && joiningGroupId != null) {
            if (event.key() == InputConstants.KEY_RETURN || event.key() == InputConstants.KEY_NUMPADENTER) {
                submitJoinPassword(ctx, joiningGroupId);
                return true;
            }
            if (event.key() == InputConstants.KEY_ESCAPE) {
                joiningGroupId = null;
                joinPass = "";
                feedback = "";
                ctx.rebuild().run();
                return true;
            }
        }
        if ((nameBox != null && nameBox.isFocused()) || (passBox != null && passBox.isFocused())) {
            if (event.key() == InputConstants.KEY_RETURN || event.key() == InputConstants.KEY_NUMPADENTER) {
                createGroupFromInputs(ctx);
                return true;
            }
        }
        return false;
    }
}
