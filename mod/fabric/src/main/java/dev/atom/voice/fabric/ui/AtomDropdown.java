package dev.atom.voice.fabric.ui;

import com.mojang.blaze3d.platform.InputConstants;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;

import java.util.List;

/**
 * Reusable Vanilla Dark Stone floating dropdown overlay rendered on top of widgets.
 */
public final class AtomDropdown {
    private static final int ITEM_H = 18;
    private static final int MAX_VISIBLE = 6;

    public record Option(String label, boolean selected, Runnable onSelect) {}

    private String openId = null;
    private int x;
    private int y;
    private int w;
    private int scroll = 0;
    private List<Option> options = List.of();

    public boolean isOpen() {
        return openId != null && !options.isEmpty();
    }

    public boolean isOpen(String id) {
        return openId != null && openId.equals(id);
    }

    public void close() {
        this.openId = null;
        this.options = List.of();
        this.scroll = 0;
    }

    public void toggle(String id, int anchorX, int anchorY, int minWidth, int screenW, int screenH, List<Option> opts) {
        if (isOpen(id)) {
            close();
            return;
        }
        this.openId = id;
        this.options = opts;
        this.scroll = 0;
        this.w = Math.min(Math.max(minWidth, 168), screenW - 16);
        this.x = Math.max(8, Math.min(anchorX, screenW - this.w - 8));
        int visible = Math.min(MAX_VISIBLE, Math.max(1, opts.size()));
        int ddH = visible * ITEM_H + 6;
        if (anchorY + ddH > screenH - 8) {
            this.y = Math.max(8, anchorY - 22 - ddH);
        } else {
            this.y = anchorY;
        }
    }

    public void render(GuiGraphicsExtractor g, Font font, int mouseX, int mouseY) {
        if (!isOpen()) return;
        g.nextStratum();
        int visible = Math.min(MAX_VISIBLE, options.size());
        int ddH = visible * ITEM_H + 6;
        AtomUiDraw.drawMcPanel(g, x, y, w, ddH, 0xF8181818, AtomUiDraw.BORDER_ACCENT, AtomUiDraw.BORDER_LO);

        for (int i = 0; i < visible; i++) {
            int idx = i + scroll;
            if (idx >= options.size()) break;
            Option opt = options.get(idx);
            int iy = y + 3 + i * ITEM_H;
            boolean hover = AtomUiDraw.hit(mouseX, mouseY, x + 3, iy, w - 6, ITEM_H);
            if (hover || opt.selected()) {
                g.fill(x + 3, iy, x + w - 3, iy + ITEM_H - 1,
                        hover ? AtomUiDraw.BG_HOVER : 0xFF284234);
            }
            int dotColor = opt.selected() ? AtomUiDraw.ACCENT_GREEN : 0xFF555555;
            g.fill(x + 8, iy + 6, x + 13, iy + 11, AtomUiDraw.BORDER_OUTER);
            g.fill(x + 9, iy + 7, x + 12, iy + 10, dotColor);
            g.text(font, AtomUiDraw.truncate(font, opt.label(), w - 22), x + 18, iy + 5,
                    opt.selected() ? AtomUiDraw.TEXT_PRIMARY : (hover ? AtomUiDraw.TEXT_YELLOW : AtomUiDraw.TEXT_MUTED), true);
        }
    }

    public boolean mouseClicked(MouseButtonEvent event) {
        if (!isOpen()) return false;
        double mx = event.x();
        double my = event.y();
        int visible = Math.min(MAX_VISIBLE, options.size());
        int ddH = visible * ITEM_H + 6;
        if (AtomUiDraw.hit(mx, my, x, y, w, ddH)) {
            int rel = (int) ((my - (y + 3)) / ITEM_H);
            int idx = rel + scroll;
            if (rel >= 0 && rel < visible && idx >= 0 && idx < options.size()) {
                AbstractWidget.playButtonClickSound(Minecraft.getInstance().getSoundManager());
                options.get(idx).onSelect().run();
            }
            close();
            return true;
        }
        close();
        return true;
    }

    public boolean mouseScrolled(double scrollY) {
        if (!isOpen() || options.size() <= MAX_VISIBLE) return false;
        int maxScroll = options.size() - MAX_VISIBLE;
        scroll = Math.max(0, Math.min(maxScroll, scroll - (scrollY > 0 ? 1 : -1)));
        return true;
    }

    public boolean keyPressed(KeyEvent event) {
        if (isOpen() && event.key() == InputConstants.KEY_ESCAPE) {
            close();
            return true;
        }
        return false;
    }
}
