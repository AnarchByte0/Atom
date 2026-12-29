package dev.atom.voice.neoforge.compat;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * NeoForge compat shim for Minecraft 26.2 (4-arg {@code extractRenderState}).
 */
public final class NeoMcCompat {
    private NeoMcCompat() {}

    public abstract static class NeoBaseScreen extends Screen {
        protected NeoBaseScreen(Component title) {
            super(title);
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            renderNeo(g, mouseX, mouseY, partialTick);
        }

        protected final void renderNeoSuper(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            super.extractRenderState(g, mouseX, mouseY, partialTick);
        }

        protected abstract void renderNeo(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);
    }
}
