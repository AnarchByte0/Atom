package dev.atom.voice.neoforge;

import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Lightweight zero-Fabric-dependency settings screen for NeoForge 26.2-26.4.x.
 * Provides quick toggles for Mute, Deafen, Camera, RNNoise, and AGC.
 */
public final class AtomNeoForgeScreen extends Screen {
    private final AtomNeoForgeClient client;
    private final Screen parent;

    public AtomNeoForgeScreen(AtomNeoForgeClient client, Screen parent) {
        super(Component.literal("Atom Settings"));
        this.client = client;
        this.parent = parent;
    }

    @Override
    protected void init() {
        int cx = this.width / 2;
        int y = this.height / 2 - 70;
        int bw = 200;
        int bh = 20;
        int gap = 24;

        addRenderableWidget(Button.builder(
                Component.literal("Microphone: " + (client.core().hud.micMuted ? "MUTED" : "ON")),
                btn -> {
                    client.toggleMute();
                    btn.setMessage(Component.literal("Microphone: " + (client.core().hud.micMuted ? "MUTED" : "ON")));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Sound: " + (client.core().hud.deafened ? "DEAFENED" : "ON")),
                btn -> {
                    client.toggleDeafen();
                    btn.setMessage(Component.literal("Sound: " + (client.core().hud.deafened ? "DEAFENED" : "ON")));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Camera: " + (client.config().videoEnabled ? "ON" : "OFF")),
                btn -> {
                    client.toggleCamera();
                    btn.setMessage(Component.literal("Camera: " + (client.config().videoEnabled ? "ON" : "OFF")));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("RNNoise: " + (client.config().denoiserMode != AtomHudState.DenoiserMode.OFF ? "ON" : "OFF")),
                btn -> {
                    client.toggleRnnoise();
                    btn.setMessage(Component.literal("RNNoise: " + (client.config().denoiserMode != AtomHudState.DenoiserMode.OFF ? "ON" : "OFF")));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("AGC: " + (client.config().agcEnabled ? "ON" : "OFF")),
                btn -> {
                    client.toggleAgc();
                    btn.setMessage(Component.literal("AGC: " + (client.config().agcEnabled ? "ON" : "OFF")));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap + 8;

        addRenderableWidget(Button.builder(
                Component.literal("Done"),
                btn -> onClose()
        ).bounds(cx - bw / 2, y, bw, bh).build());
    }

    @Override
    public void onClose() {
        Minecraft.getInstance().setScreen(parent);
    }
}
