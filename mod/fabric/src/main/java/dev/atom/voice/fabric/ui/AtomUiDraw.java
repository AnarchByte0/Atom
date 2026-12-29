package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.compat.McCompat;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.resources.Identifier;

/**
 * Vanilla-inspired Dark Stone Minecraft UI helpers:
 * crisp 3D stone bevels, recessed slots, 16x16 pixel-art icons, and shadowed text.
 */
public final class AtomUiDraw {
    private AtomUiDraw() {}

    public static final Identifier ICONS_TEXTURE =
            Identifier.fromNamespaceAndPath("atom", "textures/gui/icons.png");
    public static final int ICON_TEX_W = 128;
    public static final int ICON_TEX_H = 32;
    public static final int ICON_CELL = 16;

    public static final int ICON_MIC = 0;
    public static final int ICON_MIC_OFF = 1;
    public static final int ICON_HEADPHONES = 2;
    public static final int ICON_HEADPHONE_OFF = 3;
    public static final int ICON_VIDEO = 4;
    public static final int ICON_VIDEO_OFF = 5;

    // Authentic Vanilla Dark Stone Palette (ARGB)
    public static final int BG_CARD        = 0xE61E1E1E;
    public static final int BG_PANEL       = 0xFF323232;
    public static final int BG_HOVER       = 0xFF454545;
    public static final int BG_SLOT        = 0xFF101010;
    public static final int BORDER_OUTER   = 0xFF000000;
    public static final int BORDER_HI      = 0xFF5D5D5D;
    public static final int BORDER_LO      = 0xFF141414;
    public static final int BORDER_SUBTLE  = 0xFF404040;
    public static final int BORDER_ACCENT  = 0xFF55FFFF; // Diamond

    public static final int TEXT_PRIMARY   = 0xFFFFFFFF;
    public static final int TEXT_MUTED     = 0xFFA0A0A0;
    public static final int TEXT_YELLOW    = 0xFFFFFF55; // Vanilla hover yellow

    public static final int ACCENT_BLUE    = 0xFF2D6A4F; // Emerald/vanilla active button
    public static final int ACCENT_BLUE_HI = 0xFF55FF55; // Emerald highlight
    public static final int ACCENT_GREEN   = 0xFF55FF55; // Emerald
    public static final int ACCENT_RED     = 0xFFFF5555; // Redstone
    public static final int ACCENT_AMBER   = 0xFFFFAA00; // Gold

    /** Authentic Minecraft 3D beveled panel: 1px black border + top/left highlight + bottom/right shadow. */
    public static void drawMcPanel(GuiGraphicsExtractor g, int x, int y, int w, int h, int fill, int hi, int lo) {
        if (w <= 0 || h <= 0) return;
        g.fill(x, y, x + w, y + h, BORDER_OUTER);
        g.fill(x + 1, y + 1, x + w - 1, y + h - 1, fill);
        g.fill(x + 1, y + 1, x + w - 1, y + 2, hi);
        g.fill(x + 1, y + 1, x + 2, y + h - 1, hi);
        g.fill(x + 1, y + h - 2, x + w - 1, y + h - 1, lo);
        g.fill(x + w - 2, y + 1, x + w - 1, y + h - 1, lo);
    }

    /** Recessed vanilla slot (used for VU meter, slider track, list backgrounds). */
    public static void drawMcSlot(GuiGraphicsExtractor g, int x, int y, int w, int h) {
        drawMcPanel(g, x, y, w, h, BG_SLOT, 0xFF0A0A0A, 0xFF424242);
    }

    /** Vanilla-style beveled button with white focus border on hover. */
    public static void drawMcButton(
            GuiGraphicsExtractor g, int x, int y, int w, int h,
            int fill, int hi, int lo, boolean hovered, int hoverBorder
    ) {
        drawMcPanel(g, x, y, w, h, fill, hi, lo);
        if (hovered) {
            g.outline(x, y, w, h, hoverBorder);
        }
    }

    public static String truncate(Font font, String text, int maxWidth) {
        if (text == null || font.width(text) <= maxWidth) return text == null ? "" : text;
        String ellipsis = "...";
        return font.plainSubstrByWidth(text, Math.max(0, maxWidth - font.width(ellipsis))) + ellipsis;
    }

    public static final Identifier LOGO_TEXTURE =
            Identifier.fromNamespaceAndPath("atom", "icon.png");

    /** Draws the native 32x32 logo (transparent background). */
    public static void drawLogo(GuiGraphicsExtractor g, int x, int y) {
        McCompat.blitTextured(g, LOGO_TEXTURE, x, y, 0f, 0f, 32, 32, 32, 32, 32, 32, 0xFFFFFFFF);
    }

    public static void drawIcon(GuiGraphicsExtractor g, int iconIndex, int x, int y, int size, int argbTint) {
        float u = iconIndex * ICON_CELL;
        McCompat.blitTextured(
                g,
                ICONS_TEXTURE,
                x, y,
                u, 0f,
                size, size,
                ICON_CELL, ICON_CELL,
                ICON_TEX_W, ICON_TEX_H,
                argbTint
        );
    }

    /** Bold 10x10 pixel-art gear icon centered at `(cx, cy)` (2px thick strokes). */
    public static void drawGearIcon(GuiGraphicsExtractor g, int cx, int cy, int col) {
        int x0 = cx - 5;
        int y0 = cy - 5;
        // Cardinal teeth (2px thick)
        g.fill(x0 + 4, y0, x0 + 6, y0 + 2, col);
        g.fill(x0 + 4, y0 + 8, x0 + 6, y0 + 10, col);
        g.fill(x0, y0 + 4, x0 + 2, y0 + 6, col);
        g.fill(x0 + 8, y0 + 4, x0 + 10, y0 + 6, col);
        // Diagonal teeth (2x2 corner blocks)
        g.fill(x0 + 1, y0 + 1, x0 + 3, y0 + 3, col);
        g.fill(x0 + 7, y0 + 1, x0 + 9, y0 + 3, col);
        g.fill(x0 + 1, y0 + 7, x0 + 3, y0 + 9, col);
        g.fill(x0 + 7, y0 + 7, x0 + 9, y0 + 9, col);
        // Solid outer ring (6x6 with 2x2 center hole)
        g.fill(x0 + 2, y0 + 2, x0 + 8, y0 + 4, col);
        g.fill(x0 + 2, y0 + 6, x0 + 8, y0 + 8, col);
        g.fill(x0 + 2, y0 + 4, x0 + 4, y0 + 6, col);
        g.fill(x0 + 6, y0 + 4, x0 + 8, y0 + 6, col);
    }

    /** Crisp 11x11 pixel-art clockwise refresh arrow (↻) centered at `(cx, cy)`. */
    public static void drawRefreshIcon(GuiGraphicsExtractor g, int cx, int cy, int col) {
        int x0 = cx - 5;
        int y0 = cy - 5;
        // Top & bottom arcs (open circular ring with wide 5x5 center)
        g.fill(x0 + 3, y0,     x0 + 8, y0 + 2, col);
        g.fill(x0 + 2, y0 + 1, x0 + 4, y0 + 3, col);
        g.fill(x0 + 3, y0 + 9, x0 + 8, y0 + 11, col);
        g.fill(x0 + 2, y0 + 8, x0 + 4, y0 + 10, col);
        // Left vertical arc
        g.fill(x0,     y0 + 3, x0 + 2, y0 + 8, col);
        g.fill(x0 + 1, y0 + 2, x0 + 3, y0 + 4, col);
        g.fill(x0 + 1, y0 + 7, x0 + 3, y0 + 9, col);
        // Bottom-right tail (with clear gap above it)
        g.fill(x0 + 7, y0 + 8, x0 + 9, y0 + 10, col);
        g.fill(x0 + 8, y0 + 7, x0 + 10, y0 + 9, col);
        // Crisp top-right arrowhead pointing clockwise (down-right)
        g.fill(x0 + 7, y0 + 1, x0 + 9, y0 + 3, col);
        g.fill(x0 + 10, y0 + 1, x0 + 11, y0 + 5, col);
        g.fill(x0 + 9, y0 + 2, x0 + 11, y0 + 5, col);
        g.fill(x0 + 7, y0 + 4, x0 + 11, y0 + 5, col);
        g.fill(x0 + 8, y0 + 3, x0 + 10, y0 + 4, col);
    }

    /** Classic vanilla Minecraft Dark Stone slider with recessed groove and rectangular handle. */
    public static void drawSlider(
            GuiGraphicsExtractor g,
            Font font,
            int x, int y, int w,
            String label, String valueText,
            float fraction
    ) {
        float f = Math.max(0f, Math.min(1f, fraction));
        g.text(font, label, x, y, TEXT_MUTED, true);
        int vw = font.width(valueText);
        g.text(font, valueText, x + w - vw, y, TEXT_PRIMARY, true);

        int barY = y + 11;
        int barH = 7;
        drawMcSlot(g, x, barY, w, barH);
        int innerW = Math.max(0, Math.round((w - 4) * f));
        if (innerW > 0) {
            g.fill(x + 2, barY + 2, x + 2 + innerW, barY + barH - 2, 0xFF3E8E41);
            g.fill(x + 2, barY + 2, x + 2 + innerW, barY + 3, ACCENT_GREEN);
        }

        int knobW = 8;
        int knobX = x + Math.round((w - knobW) * f);
        drawMcPanel(g, knobX, barY - 2, knobW, barH + 4, 0xFF555555, 0xFF888888, 0xFF222222);
    }

    public static boolean hit(double mx, double my, int x, int y, int w, int h) {
        return mx >= x && mx <= x + w && my >= y && my <= y + h;
    }

    /**
     * Vertical side flare: draws a 4px vertical gradient on the left or right edge,
     * starting from `color` at the vertical center and fading out toward the top
     * and bottom edges. Gives the card a subtle "center-glowing" side light instead
     * of a flat top-to-bottom gradient.
     */
    public static void drawSideFlare(GuiGraphicsExtractor g, int x, int y, int h, int color, boolean left) {
        if (h <= 0) return;
        int cx = h / 2;
        int alpha = (color >>> 24) & 0xFF;
        int r = (color >>> 16) & 0xFF;
        int gg = (color >>> 8) & 0xFF;
        int b = color & 0xFF;
        for (int i = 0; i < cx; i++) {
            int a = (alpha * (cx - i)) / Math.max(1, cx); // strongest at center, fades outward
            if (a <= 0) continue;
            int col = (a << 24) | (r << 16) | (gg << 8) | b;
            int yyUp = cx - i;
            g.fill(x, y + yyUp, x + 4, y + yyUp + 1, col);
            int yyDown = cx + i;
            if (yyDown < h) {
                g.fill(x, y + yyDown, x + 4, y + yyDown + 1, col);
            }
        }
    }

    public static void drawLockIcon(GuiGraphicsExtractor g, int x, int y, int argb) {
        g.fill(x + 2, y, x + 6, y + 1, argb);
        g.fill(x + 1, y + 1, x + 2, y + 4, argb);
        g.fill(x + 6, y + 1, x + 7, y + 4, argb);
        g.fill(x, y + 4, x + 8, y + 9, BORDER_OUTER);
        g.fill(x + 1, y + 5, x + 7, y + 8, argb);
    }
}
