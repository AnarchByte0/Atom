package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.compat.McCompat;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

import java.util.function.BooleanSupplier;
import java.util.function.DoubleConsumer;
import java.util.function.DoubleSupplier;
import java.util.function.IntSupplier;
import java.util.function.Supplier;

/**
 * Native Minecraft 26.3 `AbstractWidget` subclasses styled as authentic
 * Dark Deepslate 3D-beveled Minecraft buttons & sliders with 16x16 pixel-art icons.
 */
public final class AtomWidgets {
    private AtomWidgets() {}

    @FunctionalInterface
    public interface VectorIconDrawer {
        void draw(GuiGraphicsExtractor g, int cx, int cy, int color);
    }

    public enum Style {
        ICON_TOGGLE,
        TAB,
        TOGGLE_DOT,
        TEXT_PILL,
        PRIMARY,
        DANGER,
        ICON_ONLY,
        VECTOR_ICON
    }

    public static final class AtomButton extends McCompat.AtomBaseWidget {
        private final Style style;
        private final Supplier<String> labelSupplier;
        private final IntSupplier iconSupplier;
        private final IntSupplier accentSupplier;
        private final BooleanSupplier activeSupplier;
        private BooleanSupplier enabledSupplier = () -> true;
        private VectorIconDrawer vectorIconDrawer;
        private final Runnable onPress;

        public AtomButton(
                int x, int y, int w, int h,
                Style style,
                Supplier<String> labelSupplier,
                IntSupplier iconSupplier,
                IntSupplier accentSupplier,
                BooleanSupplier activeSupplier,
                Runnable onPress
        ) {
            super(x, y, w, h, Component.literal(labelSupplier.get()));
            this.style = style;
            this.labelSupplier = labelSupplier;
            this.iconSupplier = iconSupplier;
            this.accentSupplier = accentSupplier;
            this.activeSupplier = activeSupplier;
            this.onPress = onPress;
        }

        public static AtomButton iconToggle(int x, int y, int w, int h, Supplier<String> label, IntSupplier icon, IntSupplier accent, BooleanSupplier tinted, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.ICON_TOGGLE, label, icon, accent, tinted, onPress);
        }

        public static AtomButton tab(int x, int y, int w, int h, String label, BooleanSupplier active, Runnable onPress) {
            return tab(x, y, w, h, () -> label, active, onPress);
        }

        public static AtomButton tab(int x, int y, int w, int h, Supplier<String> label, BooleanSupplier active, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.TAB, label, () -> -1, () -> AtomUiDraw.ACCENT_BLUE, active, onPress);
        }

        public static AtomButton toggleDot(int x, int y, int w, int h, Supplier<String> label, BooleanSupplier on, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.TOGGLE_DOT, label, () -> -1, () -> AtomUiDraw.ACCENT_BLUE, on, onPress);
        }

        public static AtomButton textPill(int x, int y, int w, int h, Supplier<String> label, boolean leftAlign, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.TEXT_PILL, label, () -> leftAlign ? 1 : 0, () -> AtomUiDraw.BORDER_SUBTLE, () -> false, onPress);
        }

        public static AtomButton primary(int x, int y, int w, int h, Supplier<String> label, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.PRIMARY, label, () -> -1, () -> AtomUiDraw.ACCENT_BLUE, () -> true, onPress);
        }

        public static AtomButton danger(int x, int y, int w, int h, Supplier<String> label, BooleanSupplier isDanger, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.DANGER, label, () -> -1, () -> AtomUiDraw.ACCENT_RED, isDanger, onPress);
        }

        public static AtomButton iconOnly(int x, int y, int w, int h, IntSupplier icon, IntSupplier accent, BooleanSupplier active, Runnable onPress) {
            return new AtomButton(x, y, w, h, Style.ICON_ONLY, () -> "", icon, accent, active, onPress);
        }

        public static AtomButton vectorIcon(int x, int y, int w, int h, BooleanSupplier active, boolean isTab, VectorIconDrawer drawer, Runnable onPress) {
            AtomButton btn = new AtomButton(x, y, w, h, Style.VECTOR_ICON, () -> "", () -> isTab ? 1 : 0, () -> AtomUiDraw.ACCENT_GREEN, active, onPress);
            btn.vectorIconDrawer = drawer;
            return btn;
        }

        public AtomButton withEnabled(BooleanSupplier enabledSupplier) {
            this.enabledSupplier = enabledSupplier;
            return this;
        }

        @Override
        protected void renderAtomWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            Font font = Minecraft.getInstance().font;
            int x = this.getX();
            int y = this.getY();
            int w = this.getWidth();
            int h = this.getHeight();
            boolean enabled = enabledSupplier.getAsBoolean();
            boolean hovered = enabled && this.isHovered();
            boolean active = activeSupplier.getAsBoolean();
            String label = labelSupplier.get();

            switch (style) {
                case ICON_TOGGLE -> {
                    int accent = accentSupplier.getAsInt();
                    int fill;
                    int hi;
                    int iconTint;
                    int textColor;
                    if (!enabled) {
                        fill = 0xFF232323;
                        hi = 0xFF3A3A3A;
                        iconTint = 0x66FFFFFF;
                        textColor = 0xFF6B6B6B;
                    } else {
                        if (active) {
                            if (accent == AtomUiDraw.ACCENT_GREEN) {
                                fill = hovered ? 0xFF2B613F : 0xFF1F472E;
                            } else if (accent == AtomUiDraw.ACCENT_RED) {
                                fill = hovered ? 0xFF5C1F1F : 0xFF471818;
                            } else if (accent == AtomUiDraw.ACCENT_AMBER) {
                                fill = hovered ? 0xFF5C421A : 0xFF473314;
                            } else {
                                fill = hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL;
                            }
                        } else {
                            fill = hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL;
                        }
                        hi = active ? accent : AtomUiDraw.BORDER_HI;
                        iconTint = 0xFFFFFFFF;
                        textColor = hovered ? AtomUiDraw.TEXT_YELLOW : AtomUiDraw.TEXT_PRIMARY;
                    }
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, hi, AtomUiDraw.BORDER_LO, hovered, 0xFFFFFFFF);
                    int icon = iconSupplier.getAsInt();
                    String shown = truncate(font, label, w - 28);
                    int iconSpace = icon >= 0 ? 21 : 0;
                    int totalW = iconSpace + font.width(shown);
                    int startX = x + (w - totalW) / 2;
                    if (icon >= 0) {
                        AtomUiDraw.drawIcon(g, icon, startX, y + (h - 16) / 2, 16, iconTint);
                    }
                    g.text(font, shown, startX + iconSpace, y + (h - 8) / 2, textColor, true);
                }
                case TAB -> {
                    if (!enabled) {
                        AtomUiDraw.drawMcButton(g, x, y, w, h, 0xFF232323, 0xFF3A3A3A, AtomUiDraw.BORDER_LO, false, 0xFFFFFFFF);
                        g.text(font, label, x + (w - font.width(label)) / 2, y + (h - 8) / 2, 0xFF5A5A5A, true);
                    } else {
                        int fill = active ? 0xFF2D6A4F : (hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL);
                        int hi = active ? 0xFF55FF55 : AtomUiDraw.BORDER_HI;
                        int lo = active ? 0xFF1B4332 : AtomUiDraw.BORDER_LO;
                        AtomUiDraw.drawMcButton(g, x, y, w, h, fill, hi, lo, hovered, 0xFFFFFFFF);
                        g.text(font, label, x + (w - font.width(label)) / 2, y + (h - 8) / 2,
                                active ? 0xFFFFFFFF : (hovered ? AtomUiDraw.TEXT_YELLOW : AtomUiDraw.TEXT_MUTED), true);
                    }
                }
                case TOGGLE_DOT -> {
                    int fill = active ? 0xFF284234 : (hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL);
                    int hi = active ? AtomUiDraw.ACCENT_GREEN : AtomUiDraw.BORDER_HI;
                    int lo = AtomUiDraw.BORDER_LO;
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, hi, lo, hovered, 0xFFFFFFFF);
                    // Crisp pixel indicator square
                    int sx = x + 6;
                    int sy = y + (h - 6) / 2;
                    g.fill(sx, sy, sx + 6, sy + 6, AtomUiDraw.BORDER_OUTER);
                    g.fill(sx + 1, sy + 1, sx + 5, sy + 5, active ? AtomUiDraw.ACCENT_GREEN : 0xFF555555);
                    String shown = truncate(font, label, w - 18);
                    g.text(font, shown, x + 15, y + (h - 8) / 2,
                            active ? AtomUiDraw.TEXT_PRIMARY : (hovered ? AtomUiDraw.TEXT_YELLOW : AtomUiDraw.TEXT_MUTED), true);
                }
                case TEXT_PILL -> {
                    int fill = !enabled ? 0xFF232323 : (hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL);
                    int hi = !enabled ? 0xFF3A3A3A : AtomUiDraw.BORDER_HI;
                    int textCol = !enabled ? 0xFF6B6B6B : AtomUiDraw.TEXT_PRIMARY;
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, hi, AtomUiDraw.BORDER_LO, hovered, 0xFFFFFFFF);
                    boolean leftAlign = iconSupplier.getAsInt() == 1;
                    String shown = truncate(font, label, leftAlign ? (w - 10) : (w - 4));
                    int tx = leftAlign ? (x + 6) : (x + (w - font.width(shown)) / 2);
                    g.text(font, shown, tx, y + (h - 8) / 2, textCol, true);
                }
                case PRIMARY -> {
                    int fill = hovered ? 0xFF3A7D56 : 0xFF2D6A4F;
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, 0xFF55FF55, 0xFF1B4332, hovered, 0xFFFFFFFF);
                    g.text(font, label, x + (w - font.width(label)) / 2, y + (h - 8) / 2, hovered ? AtomUiDraw.TEXT_YELLOW : 0xFFFFFFFF, true);
                }
                case DANGER -> {
                    int fill = !enabled ? 0xFF232323 : (active ? (hovered ? 0xFFDC2626 : 0xFFB91C1C) : (hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL));
                    int hi = !enabled ? 0xFF3A3A3A : (active ? 0xFFFCA5A5 : AtomUiDraw.BORDER_HI);
                    int lo = (!enabled || !active) ? AtomUiDraw.BORDER_LO : 0xFF7F1D1D;
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, hi, lo, hovered, 0xFFFFFFFF);
                    g.text(font, label, x + (w - font.width(label)) / 2, y + (h - 8) / 2, enabled ? AtomUiDraw.TEXT_PRIMARY : 0xFF6B6B6B, true);
                }
                case ICON_ONLY -> {
                    int accent = accentSupplier.getAsInt();
                    int activeFill;
                    int activeHover;
                    if (accent == AtomUiDraw.ACCENT_AMBER) {
                        activeFill = 0xFF473314;
                        activeHover = 0xFF5C421A;
                    } else if (accent == AtomUiDraw.ACCENT_GREEN) {
                        activeFill = 0xFF1F472E;
                        activeHover = 0xFF2B613F;
                    } else {
                        activeFill = 0xFF471818;
                        activeHover = 0xFF5C1F1F;
                    }
                    int fill = active ? (hovered ? activeHover : activeFill) : (hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL);
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, active ? accent : AtomUiDraw.BORDER_HI, AtomUiDraw.BORDER_LO, hovered, 0xFFFFFFFF);
                    AtomUiDraw.drawIcon(g, iconSupplier.getAsInt(), x + (w - 16) / 2, y + (h - 16) / 2, 16, 0xFFFFFFFF);
                }
                case VECTOR_ICON -> {
                    boolean isTab = iconSupplier.getAsInt() == 1;
                    int fill = (isTab && active) ? 0xFF2D6A4F : (hovered ? AtomUiDraw.BG_HOVER : AtomUiDraw.BG_PANEL);
                    int hi = (isTab && active) ? 0xFF55FF55 : AtomUiDraw.BORDER_HI;
                    int lo = (isTab && active) ? 0xFF1B4332 : AtomUiDraw.BORDER_LO;
                    AtomUiDraw.drawMcButton(g, x, y, w, h, fill, hi, lo, hovered, 0xFFFFFFFF);
                    if (vectorIconDrawer != null) {
                        int col = (isTab && active) ? 0xFFFFFFFF : (hovered ? AtomUiDraw.TEXT_YELLOW : AtomUiDraw.TEXT_PRIMARY);
                        vectorIconDrawer.draw(g, x + w / 2, y + h / 2, col);
                    }
                }
            }
        }

        @Override
        public void onClick(MouseButtonEvent event, boolean doubleClick) {
            if (!enabledSupplier.getAsBoolean()) return;
            onPress.run();
        }

        @Override
        protected void updateWidgetNarration(NarrationElementOutput output) {
            this.defaultButtonNarrationText(output);
        }

        private static String truncate(Font font, String text, int maxWidth) {
            if (font.width(text) <= maxWidth) return text;
            String ellipsis = "...";
            return font.plainSubstrByWidth(text, Math.max(0, maxWidth - font.width(ellipsis))) + ellipsis;
        }
    }

    public static final class AtomSlider extends McCompat.AtomBaseWidget {
        private final String label;
        private final DoubleSupplier valueGetter;
        private final Supplier<String> valueText;
        private final DoubleConsumer valueSetter;
        private final Runnable onCommit;

        public AtomSlider(
                int x, int y, int w, int h,
                String label,
                DoubleSupplier valueGetter,
                Supplier<String> valueText,
                DoubleConsumer valueSetter,
                Runnable onCommit
        ) {
            super(x, y, w, h, Component.literal(label));
            this.label = label;
            this.valueGetter = valueGetter;
            this.valueText = valueText;
            this.valueSetter = valueSetter;
            this.onCommit = onCommit;
        }

        private void applyFromMouse(double mx) {
            double f = (mx - this.getX()) / Math.max(1.0, this.getWidth());
            valueSetter.accept(Math.max(0.0, Math.min(1.0, f)));
        }

        @Override
        protected void renderAtomWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            Font font = Minecraft.getInstance().font;
            AtomUiDraw.drawSlider(g, font, this.getX(), this.getY(), this.getWidth(),
                    label, valueText.get(), (float) valueGetter.getAsDouble());
        }

        @Override
        public void onClick(MouseButtonEvent event, boolean doubleClick) {
            applyFromMouse(event.x());
        }

        @Override
        protected void onDrag(MouseButtonEvent event, double dx, double dy) {
            applyFromMouse(event.x());
        }

        @Override
        public void onRelease(MouseButtonEvent event) {
            onCommit.run();
        }

        @Override
        protected void updateWidgetNarration(NarrationElementOutput output) {
            this.defaultButtonNarrationText(output);
        }
    }
}
