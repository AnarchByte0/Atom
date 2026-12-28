package dev.atom.voice.neoforge;

import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * 6-tab zero-Fabric-dependency settings screen for NeoForge 26.2-26.4.x.
 * Tabs: General, Sound, Camera, Players, Groups, Advanced.
 */
public final class AtomNeoForgeScreen extends Screen {
    private static final String[] TABS = {"General", "Sound", "Camera", "Players", "Groups", "Advanced"};

    private final AtomNeoForgeClient client;
    private final Screen parent;
    private int activeTab = 0;

    public AtomNeoForgeScreen(AtomNeoForgeClient client, Screen parent) {
        super(Component.literal("Atom Settings"));
        this.client = client;
        this.parent = parent;
    }

    @Override
    protected void init() {
        this.clearWidgets();
        int cx = this.width / 2;
        int topY = Math.max(20, this.height / 2 - 96);

        // Tab bar across the top
        int tabW = 54;
        int tabGap = 2;
        int totalW = TABS.length * tabW + (TABS.length - 1) * tabGap;
        int startX = cx - totalW / 2;
        for (int i = 0; i < TABS.length; i++) {
            final int idx = i;
            String label = (i == activeTab) ? "[" + TABS[i] + "]" : TABS[i];
            addRenderableWidget(Button.builder(Component.literal(label), btn -> {
                this.activeTab = idx;
                this.init();
            }).bounds(startX + i * (tabW + tabGap), topY, tabW, 18).build());
        }

        int y = topY + 28;
        int bw = 220;
        int bh = 20;
        int gap = 24;

        switch (activeTab) {
            case 0 -> initGeneral(cx, y, bw, bh, gap);
            case 1 -> initSound(cx, y, bw, bh, gap);
            case 2 -> initCamera(cx, y, bw, bh, gap);
            case 3 -> initPlayers(cx, y, bw, bh, gap);
            case 4 -> initGroups(cx, y, bw, bh, gap);
            default -> initAdvanced(cx, y, bw, bh, gap);
        }

        addRenderableWidget(Button.builder(Component.literal("Done"), btn -> onClose())
                .bounds(cx - 60, topY + 172, 120, 20).build());
    }

    private void initGeneral(int cx, int y, int bw, int bh, int gap) {
        addRenderableWidget(Button.builder(
                Component.literal("HUD: " + client.config().hudPosition.name()),
                btn -> {
                    client.config().hudPosition = client.config().hudPosition.next();
                    btn.setMessage(Component.literal("HUD: " + client.config().hudPosition.name()));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Protocol: " + client.core().hud.activeProtocol),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        int half = (bw - 6) / 2;
        addRenderableWidget(Button.builder(
                Component.literal("Import SVC"),
                btn -> {
                    var res = client.importFromSvc();
                    btn.setMessage(Component.literal(res.success() ? "Imported!" : "Not found"));
                }
        ).bounds(cx - bw / 2, y, half, bh).build());
        addRenderableWidget(Button.builder(
                Component.literal("Import Plasmo"),
                btn -> {
                    var res = client.importFromPlasmo();
                    btn.setMessage(Component.literal(res.success() ? "Imported!" : "Not found"));
                }
        ).bounds(cx - bw / 2 + half + 6, y, bw - half - 6, bh).build());
    }

    private void initSound(int cx, int y, int bw, int bh, int gap) {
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
                Component.literal("RNNoise: " + onOff(client.config().denoiserMode != AtomHudState.DenoiserMode.OFF)),
                btn -> {
                    client.toggleRnnoise();
                    btn.setMessage(Component.literal("RNNoise: " + onOff(client.config().denoiserMode != AtomHudState.DenoiserMode.OFF)));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("AGC: " + onOff(client.config().agcEnabled)),
                btn -> {
                    client.toggleAgc();
                    btn.setMessage(Component.literal("AGC: " + onOff(client.config().agcEnabled)));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Master Volume: " + Math.round(client.config().masterVolume * 100) + "%"),
                btn -> {
                    float next = client.config().masterVolume >= 1.99f ? 0.25f : Math.min(2.0f, client.config().masterVolume + 0.25f);
                    client.config().masterVolume = next;
                    btn.setMessage(Component.literal("Master Volume: " + Math.round(next * 100) + "%"));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        int half = (bw - 6) / 2;
        addRenderableWidget(Button.builder(
                Component.literal("In: " + shortLabel(client.currentInputDeviceLabel())),
                btn -> {
                    client.cycleInputDevice();
                    btn.setMessage(Component.literal("In: " + shortLabel(client.currentInputDeviceLabel())));
                }
        ).bounds(cx - bw / 2, y, half, bh).build());
        addRenderableWidget(Button.builder(
                Component.literal("Out: " + shortLabel(client.currentOutputDeviceLabel())),
                btn -> {
                    client.cycleOutputDevice();
                    btn.setMessage(Component.literal("Out: " + shortLabel(client.currentOutputDeviceLabel())));
                }
        ).bounds(cx - bw / 2 + half + 6, y, bw - half - 6, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal(client.isMicTesting() ? "Stop Mic Test" : "Test Microphone"),
                btn -> {
                    client.toggleMicTest();
                    btn.setMessage(Component.literal(client.isMicTesting() ? "Stop Mic Test" : "Test Microphone"));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
    }

    private static String shortLabel(String s) {
        if (s == null) return "Default";
        return s.length() > 11 ? s.substring(0, 10) + ".." : s;
    }

    private void initCamera(int cx, int y, int bw, int bh, int gap) {
        addRenderableWidget(Button.builder(
                Component.literal("Camera: " + onOff(client.config().videoEnabled)),
                btn -> {
                    client.toggleCamera();
                    btn.setMessage(Component.literal("Camera: " + onOff(client.config().videoEnabled)));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("FPS: " + client.config().videoMaxFps),
                btn -> {
                    client.config().videoMaxFps = (client.config().videoMaxFps >= 30) ? 15 : 30;
                    btn.setMessage(Component.literal("FPS: " + client.config().videoMaxFps));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Mirror: " + onOff(client.config().videoMirrored)),
                btn -> {
                    client.config().videoMirrored = !client.config().videoMirrored;
                    btn.setMessage(Component.literal("Mirror: " + onOff(client.config().videoMirrored)));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Own (F5): " + onOff(client.config().showOwnVideoInThirdPerson)),
                btn -> {
                    client.config().showOwnVideoInThirdPerson = !client.config().showOwnVideoInThirdPerson;
                    btn.setMessage(Component.literal("Own (F5): " + onOff(client.config().showOwnVideoInThirdPerson)));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Distance: " + client.config().videoMaxDistance + " blocks"),
                btn -> {
                    int next = client.config().videoMaxDistance >= 32 ? 8 : client.config().videoMaxDistance + 8;
                    client.config().videoMaxDistance = next;
                    btn.setMessage(Component.literal("Distance: " + next + " blocks"));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
    }

    private void initPlayers(int cx, int y, int bw, int bh, int gap) {
        addRenderableWidget(Button.builder(
                Component.literal("Active Protocol: " + client.core().hud.activeProtocol),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Speaking: " + (client.isSpeaking() ? "YES" : "NO")),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Whisper: " + onOff(client.isWhispering())),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
    }

    private void initGroups(int cx, int y, int bw, int bh, int gap) {
        var active = client.groupState().activeGroup();
        addRenderableWidget(Button.builder(
                Component.literal("Active Group: " + (active == null ? "None" : active.name())),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Available Groups: " + client.groupState().listGroups().size()),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        int half = (bw - 6) / 2;
        addRenderableWidget(Button.builder(
                Component.literal("Create Squad"),
                btn -> {
                    client.createQuickGroup();
                    this.init();
                }
        ).bounds(cx - bw / 2, y, half, bh).build());
        addRenderableWidget(Button.builder(
                Component.literal("Leave Group"),
                btn -> {
                    client.leaveGroup();
                    this.init();
                }
        ).bounds(cx - bw / 2 + half + 6, y, bw - half - 6, bh).build());
    }

    private void initAdvanced(int cx, int y, int bw, int bh, int gap) {
        var hud = client.core().hud;
        addRenderableWidget(Button.builder(
                Component.literal("Codec: " + hud.activeVideoCodec + " | Ping: " + hud.udpPingMs + " ms"),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Loss: " + String.format("%.1f%%", hud.packetLossPercent)),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("TX: " + hud.txBitrateKbps + " kbps | RX: " + hud.rxBitrateKbps + " kbps"),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("HW Backend: " + client.hwBackendLabel()),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal(client.isRecording() ? "Stop WAV Recording" : "Record WAV"),
                btn -> {
                    boolean rec = client.toggleRecording();
                    btn.setMessage(Component.literal(rec ? "Stop WAV Recording" : "Record WAV"));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
    }

    private static String onOff(boolean v) {
        return v ? "ON" : "OFF";
    }

    @Override
    public void onClose() {
        Minecraft.getInstance().setScreenAndShow(parent);
    }
}
