package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.I18n;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomButton;
import dev.atom.voice.fabric.ui.AtomWidgets.AtomSlider;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.network.chat.Component;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.UUID;

/**
 * Nearby players tab (`Гравці`): native EditBox search, per-player volume slider, Mute, and Hide Video.
 */
public final class PlayersTab implements AtomTab {
    private record NearbyPlayer(UUID id, String name, double distance) {}

    private EditBox searchBox;
    private String searchQuery = "";
    private List<UUID> lastRenderedIds = List.of();

    @Override
    public String title() {
        return I18n.tr("Гравці");
    }

    @Override
    public void onDeactivate() {
        searchBox = null;
    }

    private List<NearbyPlayer> collectNearbyPlayers() {
        List<NearbyPlayer> list = new ArrayList<>();
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null || mc.player == null) return list;
        String q = searchQuery.trim().toLowerCase(Locale.ROOT);
        for (AbstractClientPlayer p : mc.level.players()) {
            if (p.getUUID().equals(mc.player.getUUID())) continue;
            String name = p.getName().getString();
            if (!q.isEmpty() && !name.toLowerCase(Locale.ROOT).contains(q)) continue;
            list.add(new NearbyPlayer(p.getUUID(), name, p.distanceTo(mc.player)));
        }
        list.sort(Comparator.comparingDouble(NearbyPlayer::distance));
        return list;
    }

    @Override
    public void build(Context ctx, int x, int y, int w, int h) {
        AtomFabricMod mod = ctx.mod();
        AtomConfig cfg = mod.config();
        Font font = Minecraft.getInstance().font;

        boolean restoreFocus = searchBox != null && searchBox.isFocused();
        searchBox = new EditBox(font, x, y + 2, w, 20, Component.literal(I18n.tr("Пошук гравців")));
        searchBox.setMaxLength(24);
        searchBox.setHint(Component.literal(I18n.tr("Пошук гравців...")));
        searchBox.setValue(searchQuery);
        searchBox.setResponder(v -> {
            searchQuery = v;
            List<UUID> nextIds = collectNearbyPlayers().stream().limit(4).map(NearbyPlayer::id).toList();
            if (!nextIds.equals(lastRenderedIds)) {
                ctx.rebuild().run();
            }
        });
        if (restoreFocus) {
            searchBox.setFocused(true);
        }
        ctx.addWidget().accept(searchBox);

        List<NearbyPlayer> players = collectNearbyPlayers();
        lastRenderedIds = players.stream().limit(4).map(NearbyPlayer::id).toList();

        for (int i = 0; i < Math.min(4, players.size()); i++) {
            NearbyPlayer p = players.get(i);
            int ry = y + 28 + i * 38;
            ctx.addWidget().accept(new AtomSlider(x + 124, ry + 4, w - 186, 22,
                    I18n.tr("Гучн."),
                    () -> cfg.playerVolume(p.id()) / 2.0,
                    () -> Math.round(cfg.playerVolume(p.id()) * 100) + "%",
                    f -> cfg.setPlayerVolume(p.id(), (float) (f * 2.0)),
                    mod::saveConfig));

            ctx.addWidget().accept(AtomButton.iconOnly(x + w - 50, ry + 6, 20, 20,
                    () -> cfg.mutedPlayers.contains(p.id()) ? AtomUiDraw.ICON_MIC_OFF : AtomUiDraw.ICON_MIC,
                    () -> cfg.mutedPlayers.contains(p.id()) ? AtomUiDraw.ACCENT_RED : AtomUiDraw.ACCENT_GREEN,
                    () -> cfg.mutedPlayers.contains(p.id()),
                    () -> {
                        if (!cfg.mutedPlayers.remove(p.id())) cfg.mutedPlayers.add(p.id());
                        mod.saveConfig();
                    }));

            ctx.addWidget().accept(AtomButton.iconOnly(x + w - 26, ry + 6, 20, 20,
                    () -> cfg.hiddenVideoPlayers.contains(p.id()) ? AtomUiDraw.ICON_VIDEO_OFF : AtomUiDraw.ICON_VIDEO,
                    () -> cfg.hiddenVideoPlayers.contains(p.id()) ? AtomUiDraw.ACCENT_AMBER : AtomUiDraw.TEXT_MUTED,
                    () -> cfg.hiddenVideoPlayers.contains(p.id()),
                    () -> {
                        if (!cfg.hiddenVideoPlayers.remove(p.id())) cfg.hiddenVideoPlayers.add(p.id());
                        mod.saveConfig();
                    }));
        }
    }

    @Override
    public void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY) {
        List<NearbyPlayer> players = collectNearbyPlayers();
        if (players.isEmpty()) {
            AtomUiDraw.drawMcSlot(g, x, y + 28, w, 162);
            String msg = I18n.tr("Поруч немає інших гравців");
            g.text(font, msg, x + (w - font.width(msg)) / 2, y + 96, AtomUiDraw.TEXT_MUTED, true);
            String sub = I18n.tr("У мультиплеєрі тут з’являться гучність, Mute та Hide Video");
            g.text(font, AtomUiDraw.truncate(font, sub, w - 20), x + (w - font.width(AtomUiDraw.truncate(font, sub, w - 20))) / 2, y + 112, 0xFF707070, true);
            return;
        }
        for (int i = 0; i < Math.min(4, players.size()); i++) {
            NearbyPlayer p = players.get(i);
            int ry = y + 28 + i * 38;
            AtomUiDraw.drawMcPanel(g, x, ry, w, 32, AtomUiDraw.BG_PANEL, AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO);
            boolean showDisconnected = mod.isVoiceConnected() && !mod.isPlayerVoiceConnected(p.id());
            if (showDisconnected) {
                AtomUiDraw.drawIcon(g, AtomUiDraw.ICON_HEADPHONE_OFF, x + 8, ry + 6, 10, AtomUiDraw.ACCENT_RED);
                g.text(font, AtomUiDraw.truncate(font, p.name(), 92), x + 21, ry + 7, AtomUiDraw.TEXT_PRIMARY, true);
            } else {
                g.text(font, AtomUiDraw.truncate(font, p.name(), 106), x + 8, ry + 7, AtomUiDraw.TEXT_PRIMARY, true);
            }
            g.text(font, Math.round(p.distance()) + I18n.tr(" бл."), x + 8, ry + 18, AtomUiDraw.TEXT_MUTED, true);
        }
    }
}
