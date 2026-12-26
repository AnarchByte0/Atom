package dev.atom.voice.fabric.ui;

import dev.atom.voice.fabric.AtomFabricMod;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;

import java.util.function.Consumer;

/**
 * Modular tab contract for `AtomScreen`. Each tab owns its own layout, rendering, and input.
 */
public interface AtomTab {
    record Context(
            AtomFabricMod mod,
            Consumer<AbstractWidget> addWidget,
            AtomDropdown dropdown,
            Runnable rebuild,
            int screenW,
            int screenH
    ) {}

    String title();

    void build(Context ctx, int x, int y, int w, int h);

    void render(GuiGraphicsExtractor g, Font font, AtomFabricMod mod, int x, int y, int w, int h, int mouseX, int mouseY);

    default void onDeactivate() {}

    default boolean mouseClicked(Context ctx, MouseButtonEvent event, boolean doubleClick, int x, int y, int w, int h) {
        return false;
    }

    default boolean mouseDragged(Context ctx, MouseButtonEvent event, double dx, double dy, int x, int y, int w, int h) {
        return false;
    }

    default boolean mouseReleased(Context ctx, MouseButtonEvent event) {
        return false;
    }

    default boolean mouseScrolled(Context ctx, double mx, double my, double scrollY, int x, int y, int w, int h) {
        return false;
    }

    default boolean charTyped(Context ctx, CharacterEvent event) {
        return false;
    }

    default boolean keyPressed(Context ctx, KeyEvent event) {
        return false;
    }
}
