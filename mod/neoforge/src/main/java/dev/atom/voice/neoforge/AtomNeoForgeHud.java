package dev.atom.voice.neoforge;

import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.ui.AtomGroupState;
import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.player.AbstractClientPlayer;
import net.neoforged.neoforge.client.event.RenderGuiEvent;

import java.util.UUID;

/**
 * NeoForge live HUD overlay mirroring Fabric's `AtomHudOverlay`:
 * renders mic/deafen/camera status indicator (hotbar/corner) and active group members list.
 */
public final class AtomNeoForgeHud {
    private static final int MARGIN = 8;
    private static final int HOTBAR_W = 182;
    private static final int HOTBAR_H = 22;

    private final AtomNeoForgeClient client;

    public AtomNeoForgeHud(AtomNeoForgeClient client) {
        this.client = client;
    }

    public void onRenderGui(RenderGuiEvent.Post event) {
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.player == null || mc.level == null) return;
        AtomConfig cfg = client.config();
        if (cfg.hudPosition == AtomConfig.HudPosition.HIDDEN) return;

        GuiGraphicsExtractor g = event.getGuiGraphics();
        Font font = mc.font;
        AtomHudState hud = client.core().hud;

        boolean deafened = hud.deafened;
        boolean micMuted = hud.micMuted;
        boolean camOn = cfg.videoEnabled && hud.cameraEnabled;
        boolean speaking = client.isSpeaking();

        int color;
        String badge;
        if (deafened) {
            color = 0xFFFF9F1C;
            badge = "X";
        } else if (micMuted) {
            color = 0xFFFF5555;
            badge = "M";
        } else if (speaking) {
            color = 0xFF39FF14;
            badge = "●";
        } else {
            color = 0xFFAAAAAA;
            badge = "○";
        }

        int w = camOn ? 38 : 20;
        int h = 16;
        int hotbarLeft = (g.guiWidth() - HOTBAR_W) / 2;
        int hotbarTop = g.guiHeight() - HOTBAR_H;

        int x = switch (cfg.hudPosition) {
            case HOTBAR_DOCKED -> cfg.hudDockRight ? (hotbarLeft + HOTBAR_W + 6) : (hotbarLeft - 6 - w);
            case ABOVE_HOTBAR, HOTBAR_ONLY -> (g.guiWidth() - w) / 2;
            case BOTTOM_RIGHT, TOP_RIGHT -> g.guiWidth() - w - MARGIN;
            default -> MARGIN;
        };
        int y = switch (cfg.hudPosition) {
            case HOTBAR_DOCKED, HOTBAR_ONLY -> hotbarTop + 3;
            case ABOVE_HOTBAR -> hotbarTop - 44 - h;
            case BOTTOM_LEFT, BOTTOM_RIGHT -> g.guiHeight() - h - MARGIN;
            default -> MARGIN;
        };

        // Dark Stone pill background
        g.fill(x, y, x + w, y + h, 0xCC161616);
        g.fill(x, y, x + w, y + 1, speaking ? 0xFF39FF14 : (micMuted ? 0xFFFF5555 : 0xFF3E3E3E));
        g.fill(x, y + h - 1, x + w, y + h, 0xFF0A0A0A);
        g.text(font, badge, x + 6, y + 4, color, true);
        if (camOn) {
            g.text(font, "C", x + 22, y + 4, 0xFFFF4D6D, true);
        }

        // Active group members list with colored speaking dot
        AtomGroupState.GroupInfo active = client.groupState().activeGroup();
        if (active != null && cfg.hudShowGroupMembers) {
            int gx = MARGIN;
            int gy = MARGIN;
            g.text(font, active.name(), gx, gy, 0xFF39FF14, true);
            gy += 11;
            int shown = 0;
            for (AbstractClientPlayer p : mc.level.players()) {
                UUID id = p.getUUID();
                if (!client.isInActiveGroup(id)) continue;
                if (shown++ >= 8) break;
                boolean pSpeak = id.equals(mc.player.getUUID()) ? speaking : client.isPeerSpeaking(id);
                g.fill(gx, gy + 2, gx + 5, gy + 7, pSpeak ? 0xFF39FF14 : 0xFF666666);
                g.text(font, p.getName().getString(), gx + 9, gy, pSpeak ? 0xFFFFFFFF : 0xFFCCCCCC, true);
                gy += 10;
            }
        }
    }
}
