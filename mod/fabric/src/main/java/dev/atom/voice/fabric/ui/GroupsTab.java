package dev.atom.voice.fabric.ui;

import com.mojang.blaze3d.platform.InputConstants;
import dev.atom.voice.config.AtomConfig;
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

import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.UUID;

/**
 * Clean 2-mode SVC-style voice groups tab (`Групи`):
 * - Mode A (Active Group): clean header banner + Invite/Leave + member list with speaking indicators,
 *   per-player Mute & Volume controls, and `Інші групи` switcher. No overlapping create form!
 * - Mode B (Browse & Create): 2-row create form + scrollable list of available rooms with inline
 *   password prompt for locked groups.
 */
public final class GroupsTab implements AtomTab {
    private static final int GROUP_ROW_H = 26;
    private static final int GROUP_ROW_STRIDE = 28;
    private static final int MEMBER_ROW_H = 24;
    private static final int MEMBER_ROW_STRIDE = 26;

    private EditBox nameBox;
    private EditBox passBox;
    private EditBox joinPassBox;

    private String newGroupName = "";
    private String newGroupPass = "";
    private GroupType newGroupType = GroupType.NORMAL;

    private String joiningGroupId = null;
    private String joinPass = "";
    private String feedback = "";
    private boolean browsingOtherGroups = false;
    private int scrollOffset = 0;
    private int memberScroll = 0;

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
        browsingOtherGroups = false;
        memberScroll = 0;
    }

    private void createGroupFromInputs(Context ctx) {
        ctx.mod().groupState().setLastError("");
        String requested = newGroupName.trim();
        ctx.mod().createGroup(requested, newGroupPass, newGroupType);
        newGroupName = "";
        newGroupPass = "";
        joiningGroupId = null;
        joinPass = "";
        browsingOtherGroups = false;
        memberScroll = 0;
        feedback = I18n.tr("Групу створено!");
        ctx.rebuild().run();
    }

    private void submitJoinPassword(Context ctx, String groupId) {
        ctx.mod().groupState().setLastError("");
        boolean ok = ctx.mod().joinGroup(groupId, joinPass);
        if (ok) {
            joiningGroupId = null;
            joinPass = "";
            browsingOtherGroups = false;
            memberScroll = 0;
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

    private boolean isActiveView(GroupInfo active) {
        return active != null && !browsingOtherGroups;
    }

    private int formStartY(int y, boolean hasActiveBar) {
        return y + (hasActiveBar ? 30 : 2);
    }

    private int browseListStartY(int y, boolean hasActiveBar) {
        return formStartY(y, hasActiveBar) + 52;
    }

    private int memberListStartY(int y) {
        return y + 60;
    }

    private int maxVisibleRows(int y, int h, int listY, int stride) {
        return Math.max(2, (h - (listY - y) - 2) / stride);
    }

    private void openInviteDropdown(Context ctx, int anchorX, int anchorY) {
        Minecraft mc = Minecraft.getInstance();
        Set<String> names = new LinkedHashSet<>();
        String selfName = (mc != null && mc.player != null) ? mc.player.getName().getString() : "";
        if (mc != null && mc.getConnection() != null) {
            for (var info : mc.getConnection().getOnlinePlayers()) {
                String n = info.getProfile().name();
                if (n != null && !n.isBlank() && !n.equalsIgnoreCase(selfName)) {
                    names.add(n);
                }
            }
        }
        if (names.isEmpty() && mc != null && mc.level != null && mc.player != null) {
            for (var p : mc.level.players()) {
                String n = p.getName().getString();
                if (n != null && !n.isBlank() && !n.equalsIgnoreCase(selfName)) {
                    names.add(n);
                }
            }
        }
        List<AtomDropdown.Option> opts = new ArrayList<>();
        for (String pName : names) {
            opts.add(new AtomDropdown.Option(pName, false, () -> {
                ctx.mod().invitePlayerToGroup(pName);
                feedback = I18n.tr("Запрошення надіслано!");
                ctx.rebuild().run();
            }));
        }
        if (opts.isEmpty()) {
            feedback = I18n.tr("Немає гравців поруч");
            ctx.rebuild().run();
        } else {
            ctx.dropdown().toggle("group_invite", anchorX, anchorY, 134, ctx.screenW(), ctx.screenH(), opts);
        }
    }

    private static float nextMemberVolume(float current) {
        if (current < 0.75f) return 1.0f;
        if (current < 1.25f) return 1.5f;
        if (current < 1.75f) return 2.0f;
        return 0.5f;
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
        if (active == null) {
            browsingOtherGroups = false;
            memberScroll = 0;
        }

        if (isActiveView(active)) {
            buildActiveGroupView(ctx, x, y, w, h, active);
        } else {
            buildBrowseAndCreateView(ctx, x, y, w, h, active);
        }
    }

    private void buildActiveGroupView(Context ctx, int x, int y, int w, int h, GroupInfo active) {
        nameBox = null;
        passBox = null;
        joinPassBox = null;

        AtomGroupState gs = ctx.mod().groupState();
        AtomConfig cfg = ctx.mod().config();

        // Header actions: Invite + Leave
        ctx.addWidget().accept(AtomButton.textPill(x + w - 144, y + 7, 74, 20,
                () -> I18n.tr("Запросити"), false,
                () -> openInviteDropdown(ctx, x + w - 144, y + 29)));
        ctx.addWidget().accept(AtomButton.danger(x + w - 66, y + 7, 62, 20,
                () -> I18n.tr("Вийти"), () -> true, () -> {
                    ctx.mod().leaveGroup();
                    gs.setLastError("");
                    browsingOtherGroups = false;
                    joiningGroupId = null;
                    joinPass = "";
                    feedback = "";
                    memberScroll = 0;
                    ctx.rebuild().run();
                }));

        // Sub-bar action: switch to browse/create view
        ctx.addWidget().accept(AtomButton.tab(x + w - 96, y + 36, 96, 20,
                () -> I18n.tr("Інші групи"), () -> false, () -> {
                    browsingOtherGroups = true;
                    feedback = "";
                    ctx.rebuild().run();
                }));

        // Member list controls (Mute + Volume % for other players)
        Minecraft mc = Minecraft.getInstance();
        UUID selfId = (mc != null && mc.player != null) ? mc.player.getUUID() : null;
        List<AtomFabricMod.GroupMemberHudEntry> members = ctx.mod().activeGroupMemberHudList();
        int listY = memberListStartY(y);
        int maxVisible = maxVisibleRows(y, h, listY, MEMBER_ROW_STRIDE);
        int maxScroll = Math.max(0, members.size() - maxVisible);
        if (memberScroll > maxScroll) memberScroll = maxScroll;
        if (memberScroll < 0) memberScroll = 0;

        boolean hasScrollbar = members.size() > maxVisible;
        int rowW = hasScrollbar ? (w - 8) : w;
        int visibleCount = Math.min(maxVisible, members.size() - memberScroll);

        for (int vis = 0; vis < visibleCount; vis++) {
            AtomFabricMod.GroupMemberHudEntry m = members.get(memberScroll + vis);
            if (m.uuid().equals(selfId)) continue;
            int ry = listY + vis * MEMBER_ROW_STRIDE;
            UUID uid = m.uuid();

            ctx.addWidget().accept(AtomButton.textPill(x + rowW - 72, ry + 3, 42, 18,
                    () -> Math.round(cfg.playerVolume(uid) * 100f) + "%", false, () -> {
                        cfg.setPlayerVolume(uid, nextMemberVolume(cfg.playerVolume(uid)));
                        ctx.mod().saveConfig();
                    }));
            ctx.addWidget().accept(AtomButton.danger(x + rowW - 26, ry + 3, 22, 18,
                    () -> cfg.mutedPlayers.contains(uid) ? "✕" : "♪",
                    () -> cfg.mutedPlayers.contains(uid), () -> {
                        if (!cfg.mutedPlayers.remove(uid)) {
                            cfg.mutedPlayers.add(uid);
                        }
                        ctx.mod().saveConfig();
                    }));
        }
    }

    private void buildBrowseAndCreateView(Context ctx, int x, int y, int w, int h, GroupInfo active) {
        AtomGroupState gs = ctx.mod().groupState();
        boolean hasActiveBar = active != null;
        int formY = formStartY(y, hasActiveBar);
        int listY = browseListStartY(y, hasActiveBar);
        int maxVisible = maxVisibleRows(y, h, listY, GROUP_ROW_STRIDE);

        if (hasActiveBar) {
            ctx.addWidget().accept(AtomButton.tab(x + w - 128, y + 4, 60, 20,
                    () -> I18n.tr("Назад"), () -> false, () -> {
                        browsingOtherGroups = false;
                        joiningGroupId = null;
                        joinPass = "";
                        feedback = "";
                        ctx.rebuild().run();
                    }));
            ctx.addWidget().accept(AtomButton.danger(x + w - 64, y + 4, 62, 20,
                    () -> I18n.tr("Вийти"), () -> true, () -> {
                        ctx.mod().leaveGroup();
                        gs.setLastError("");
                        browsingOtherGroups = false;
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
            int ry = listY + vis * GROUP_ROW_STRIDE;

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
                                if (ok) {
                                    browsingOtherGroups = false;
                                    memberScroll = 0;
                                    feedback = "";
                                } else {
                                    feedback = I18n.tr("Невірний пароль");
                                }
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
        if (isActiveView(active)) {
            renderActiveGroupView(g, font, mod, x, y, w, h, active);
        } else {
            renderBrowseAndCreateView(g, font, mod, x, y, w, h, active);
        }
    }

    private void renderActiveGroupView(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, GroupInfo active) {
        AtomGroupState gs = mod.groupState();

        // Active group header card
        AtomUiDraw.drawMcPanel(g, x, y + 2, w, 30,
                0xFF1E3A2A,
                AtomUiDraw.ACCENT_GREEN,
                AtomUiDraw.BORDER_LO);
        int ax = x + 8;
        if (active.passwordProtected()) {
            AtomUiDraw.drawLockIcon(g, ax, y + 12, AtomUiDraw.ACCENT_AMBER);
            ax += 13;
        }
        String badge = "[" + I18n.tr(active.type().label()) + "]";
        String countTxt = "• " + active.memberCount();
        int maxNameW = Math.max(40, w - 160 - font.width(badge) - font.width(countTxt) - (ax - x));
        String namePart = AtomUiDraw.truncate(font, active.name(), maxNameW);
        g.text(font, namePart, ax, y + 13, AtomUiDraw.TEXT_PRIMARY, true);
        int bx = ax + font.width(namePart) + 6;
        g.text(font, badge, bx, y + 13, typeColor(active.type()), true);
        g.text(font, countTxt, bx + font.width(badge) + 5, y + 13, AtomUiDraw.TEXT_MUTED, true);

        // Sub-bar: feedback / type hint + members label
        String statusText = !gs.lastError().isEmpty() ? I18n.tr(gs.lastError()) : feedback;
        int hintColor = AtomUiDraw.TEXT_MUTED;
        if (!statusText.isEmpty()) {
            hintColor = (statusText.equals(I18n.tr("Групу створено!")) || statusText.equals(I18n.tr("Запрошення надіслано!")))
                    ? AtomUiDraw.ACCENT_GREEN
                    : AtomUiDraw.ACCENT_AMBER;
        } else {
            statusText = I18n.tr("Учасники") + " • " + typeHint(active.type());
        }
        g.text(font, AtomUiDraw.truncate(font, statusText, Math.max(40, w - 106)), x + 2, y + 42, hintColor, true);

        // Member list rows
        Minecraft mc = Minecraft.getInstance();
        UUID selfId = (mc != null && mc.player != null) ? mc.player.getUUID() : null;
        List<AtomFabricMod.GroupMemberHudEntry> members = mod.activeGroupMemberHudList();
        int listY = memberListStartY(y);
        int maxVisible = maxVisibleRows(y, h, listY, MEMBER_ROW_STRIDE);
        boolean hasScrollbar = members.size() > maxVisible;
        int rowW = hasScrollbar ? (w - 8) : w;
        int visibleCount = Math.min(maxVisible, members.size() - memberScroll);

        for (int vis = 0; vis < visibleCount; vis++) {
            AtomFabricMod.GroupMemberHudEntry m = members.get(memberScroll + vis);
            int ry = listY + vis * MEMBER_ROW_STRIDE;
            boolean isSelf = m.uuid().equals(selfId);
            boolean muted = !isSelf && mod.config().mutedPlayers.contains(m.uuid());

            AtomUiDraw.drawMcPanel(g, x, ry, rowW, MEMBER_ROW_H,
                    m.speaking() ? 0xFF1A3324 : AtomUiDraw.BG_PANEL,
                    m.speaking() ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.BORDER_HI,
                    AtomUiDraw.BORDER_LO);

            int dotColor = muted ? AtomUiDraw.ACCENT_RED : (m.speaking() ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.TEXT_MUTED);
            g.fill(x + 8, ry + 9, x + 14, ry + 15, dotColor);

            String displayName = isSelf ? (m.name() + " " + I18n.tr("(ви)")) : m.name();
            int reservedRight = isSelf ? 12 : 82;
            g.text(font, AtomUiDraw.truncate(font, displayName, Math.max(40, rowW - reservedRight - 20)),
                    x + 20, ry + 8, muted ? AtomUiDraw.TEXT_MUTED : AtomUiDraw.TEXT_PRIMARY, true);
        }

        if (hasScrollbar) {
            int trackX = x + w - 5;
            int trackH = maxVisible * MEMBER_ROW_STRIDE - 2;
            g.fill(trackX, listY, trackX + 4, listY + trackH, AtomUiDraw.BG_SLOT);
            int thumbH = Math.max(14, Math.round(trackH * (visibleCount / (float) members.size())));
            int maxScroll = Math.max(1, members.size() - maxVisible);
            int thumbY = listY + Math.round((trackH - thumbH) * (memberScroll / (float) maxScroll));
            g.fill(trackX + 1, thumbY, trackX + 3, thumbY + thumbH, AtomUiDraw.BORDER_HI);
        }
    }

    private void renderBrowseAndCreateView(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, GroupInfo active) {
        AtomGroupState gs = mod.groupState();
        boolean hasActiveBar = active != null;
        int formY = formStartY(y, hasActiveBar);
        int row2Y = formY + 24;
        int listY = browseListStartY(y, hasActiveBar);
        int maxVisible = maxVisibleRows(y, h, listY, GROUP_ROW_STRIDE);

        if (hasActiveBar) {
            AtomUiDraw.drawMcPanel(g, x, y + 2, w, 24, 0xFF1E3A2A, AtomUiDraw.ACCENT_GREEN, AtomUiDraw.BORDER_LO);
            String label = I18n.tr("Активна: ") + active.name();
            g.text(font, AtomUiDraw.truncate(font, label, Math.max(40, w - 140)), x + 8, y + 10, AtomUiDraw.TEXT_PRIMARY, true);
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
            int ry = listY + vis * GROUP_ROW_STRIDE;
            boolean isActiveRow = active != null && active.id().equals(gi.id());
            boolean isJoiningRow = gi.id().equals(joiningGroupId);

            int fill = isActiveRow ? 0xFF1E3A2A : AtomUiDraw.BG_PANEL;
            int hi = isActiveRow ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.BORDER_HI;
            AtomUiDraw.drawMcPanel(g, x, ry, rowW, GROUP_ROW_H, fill, hi, AtomUiDraw.BORDER_LO);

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

        if (hasScrollbar) {
            int trackX = x + w - 5;
            int trackH = maxVisible * GROUP_ROW_STRIDE - 2;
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
        GroupInfo active = gs.activeGroup();
        int delta = scrollY > 0 ? -1 : 1;

        if (isActiveView(active)) {
            int listY = memberListStartY(y);
            int maxVisible = maxVisibleRows(y, h, listY, MEMBER_ROW_STRIDE);
            int total = ctx.mod().activeGroupMemberHudList().size();
            if (total <= maxVisible || my < listY || my > y + h) return false;
            int maxScroll = Math.max(0, total - maxVisible);
            int next = Math.max(0, Math.min(maxScroll, memberScroll + delta));
            if (next != memberScroll) {
                memberScroll = next;
                ctx.rebuild().run();
                return true;
            }
            return false;
        }

        boolean hasActiveBar = active != null;
        int listY = browseListStartY(y, hasActiveBar);
        int maxVisible = maxVisibleRows(y, h, listY, GROUP_ROW_STRIDE);
        int total = gs.listGroups().size();
        if (total <= maxVisible || my < listY || my > y + h) {
            return false;
        }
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
