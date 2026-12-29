package dev.atom.voice.neoforge;

import dev.atom.voice.neoforge.compat.NeoMcCompat;
import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * 6-tab Dark Stone zero-Fabric-dependency settings screen for NeoForge 26.2-26.4.x.
 * Uses {@link NeoMcCompat.NeoBaseScreen} for cross-version MC 26.2 / 26.3 / 26.4.x rendering.
 */
public final class AtomNeoForgeScreen extends NeoMcCompat.NeoBaseScreen {
    private static final String[] TABS = {"General", "Sound", "Camera", "Players", "Groups", "Advanced"};
    private static final int CARD_W = 360;
    private static final int CARD_H = 216;
    private static final int BG_CARD = 0xE61E1E1E;
    private static final int BORDER_OUTER = 0xFF000000;
    private static final int BORDER_HI = 0xFF5D5D5D;
    private static final int BORDER_LO = 0xFF141414;
    private static final int ACCENT_GREEN = 0xFF55FF55;
    private static final int TEXT_MUTED = 0xFFA0A0A0;

    private final AtomNeoForgeClient client;
    private final Screen parent;
    private int activeTab = 0;
    private long lastGroupsRevision = -1L;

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
        lastGroupsRevision = client.groupState().revision();
    }

    @Override
    public void tick() {
        super.tick();
        if (activeTab == 4 && client.groupState().revision() != lastGroupsRevision) {
            this.init();
        }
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
                Component.literal("Addons Vol: " + Math.round(client.config().customAudioVolume * 100) + "%"),
                btn -> {
                    float next = client.config().customAudioVolume >= 1.99f ? 0.25f : Math.min(2.0f, client.config().customAudioVolume + 0.25f);
                    client.config().customAudioVolume = next;
                    btn.setMessage(Component.literal("Addons Vol: " + Math.round(next * 100) + "%"));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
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
                    int next = client.config().videoMaxDistance >= 64 ? 8 : client.config().videoMaxDistance + 8;
                    client.config().videoMaxDistance = next;
                    btn.setMessage(Component.literal("Distance: " + next + " blocks"));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Device: " + shortLabel(client.currentCameraLabel())),
                btn -> {
                    client.cycleCameraDevice();
                    btn.setMessage(Component.literal("Device: " + shortLabel(client.currentCameraLabel())));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
    }

    private void initPlayers(int cx, int y, int bw, int bh, int gap) {
        addRenderableWidget(Button.builder(
                Component.literal("Protocol: " + client.core().hud.activeProtocol
                        + " | Speak: " + (client.isSpeaking() ? "YES" : "NO")),
                btn -> {}
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        Minecraft mc = Minecraft.getInstance();
        int shown = 0;
        if (mc.level != null && mc.player != null) {
            int nameW = 108;
            int muteW = 54;
            int volW = bw - nameW - muteW - 4;
            for (var p : mc.level.players()) {
                if (p.getUUID().equals(mc.player.getUUID())) continue;
                if (shown >= 5) break;
                final var uid = p.getUUID();
                addRenderableWidget(Button.builder(
                        Component.literal(shortLabel(p.getName().getString())),
                        btn -> {}
                ).bounds(cx - bw / 2, y, nameW, bh).build());
                addRenderableWidget(Button.builder(
                        Component.literal(client.isPlayerMuted(uid) ? "Muted" : "Mute"),
                        btn -> {
                            client.togglePlayerMute(uid);
                            btn.setMessage(Component.literal(client.isPlayerMuted(uid) ? "Muted" : "Mute"));
                        }
                ).bounds(cx - bw / 2 + nameW + 2, y, muteW, bh).build());
                addRenderableWidget(Button.builder(
                        Component.literal(Math.round(client.config().playerVolume(uid) * 100) + "%"),
                        btn -> {
                            client.cyclePlayerVolume(uid);
                            btn.setMessage(Component.literal(Math.round(client.config().playerVolume(uid) * 100) + "%"));
                        }
                ).bounds(cx - bw / 2 + nameW + muteW + 4, y, volW, bh).build());
                y += gap;
                shown++;
            }
        }
        if (shown == 0) {
            addRenderableWidget(Button.builder(
                    Component.literal("No other players nearby"),
                    btn -> {}
            ).bounds(cx - bw / 2, y, bw, bh).build());
        }
    }

    private void initGroups(int cx, int y, int bw, int bh, int gap) {
        var active = client.groupState().activeGroup();
        addRenderableWidget(Button.builder(
                Component.literal("Active Group: " + (active == null ? "None" : active.name())),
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
        y += gap;

        int shown = 0;
        for (var g : client.groupState().listGroups()) {
            if (shown >= 3) break;
            final String gid = g.id();
            addRenderableWidget(Button.builder(
                    Component.literal("Join: " + shortLabel(g.name()) + " (" + g.memberCount() + ")"),
                    btn -> {
                        client.joinGroup(gid);
                        this.init();
                    }
            ).bounds(cx - bw / 2, y, bw, bh).build());
            y += gap;
            shown++;
        }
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
                Component.literal("Disable All Video: " + (client.config().disableAllVideo ? "ON" : "OFF")),
                btn -> {
                    boolean next = !client.config().disableAllVideo;
                    client.setAllVideoDisabled(next);
                    btn.setMessage(Component.literal("Disable All Video: " + (next ? "ON" : "OFF")));
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        addRenderableWidget(Button.builder(
                Component.literal("Mode: " + (client.config().hardwareVideoEncode ? "GPU (HW)" : "CPU (SW)")),
                btn -> {
                    client.config().hardwareVideoEncode = !client.config().hardwareVideoEncode;
                    this.init();
                }
        ).bounds(cx - bw / 2, y, bw, bh).build());
        y += gap;

        int half = (bw - 6) / 2;
        boolean hw = client.config().hardwareVideoEncode;
        String encLabel = hw
                ? "Enc: Auto (" + ("AV1".equals(client.core().hud.activeVideoCodec) ? "AV1" : "H.264") + ")"
                : "Enc: " + (client.config().preferAv1 ? "AV1" : "H.264");
        String decLabel = hw
                ? "Dec: Auto"
                : "Dec: " + (client.config().preferAv1Decode ? "AV1" : "H.264");
        Button encBtn = Button.builder(
                Component.literal(encLabel),
                btn -> {
                    client.config().preferAv1 = !client.config().preferAv1;
                    btn.setMessage(Component.literal("Enc: " + (client.config().preferAv1 ? "AV1" : "H.264")));
                }
        ).bounds(cx - bw / 2, y, half, bh).build();
        encBtn.active = !hw;
        addRenderableWidget(encBtn);
        Button decBtn = Button.builder(
                Component.literal(decLabel),
                btn -> {
                    client.config().preferAv1Decode = !client.config().preferAv1Decode;
                    btn.setMessage(Component.literal("Dec: " + (client.config().preferAv1Decode ? "AV1" : "H.264")));
                }
        ).bounds(cx - bw / 2 + half + 6, y, bw - half - 6, bh).build();
        decBtn.active = !hw;
        addRenderableWidget(decBtn);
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
    protected void renderNeo(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        g.fill(0, 0, this.width, this.height, 0x77000000);
        int x = (this.width - CARD_W) / 2;
        int y = Math.max(12, this.height / 2 - 108);
        // Dark Stone 3D beveled card matching Fabric AtomUiDraw
        g.fill(x, y, x + CARD_W, y + CARD_H, BORDER_OUTER);
        g.fill(x + 1, y + 1, x + CARD_W - 1, y + CARD_H - 1, BG_CARD);
        g.fill(x + 1, y + 1, x + CARD_W - 1, y + 2, BORDER_HI);
        g.fill(x + 1, y + 1, x + 2, y + CARD_H - 1, BORDER_HI);
        g.fill(x + 1, y + CARD_H - 2, x + CARD_W - 1, y + CARD_H - 1, BORDER_LO);
        g.fill(x + CARD_W - 2, y + 1, x + CARD_W - 1, y + CARD_H - 1, BORDER_LO);

        // Header separator line
        g.fill(x + 8, y + 30, x + CARD_W - 8, y + 31, BORDER_HI);

        // Standardized inner Dark Stone content card matching Fabric tabs
        int ix = x + 8;
        int iy = y + 34;
        int iw = CARD_W - 16;
        int ih = CARD_H - 68;
        g.fill(ix, iy, ix + iw, iy + ih, BORDER_OUTER);
        g.fill(ix + 1, iy + 1, ix + iw - 1, iy + ih - 1, 0xFF121212);
        g.fill(ix + 1, iy + 1, ix + iw - 1, iy + 2, 0xFF2B2B2B);
        g.fill(ix + 1, iy + 1, ix + 2, iy + ih - 1, 0xFF2B2B2B);

        // Status indicator dot (top-right)
        boolean connected = !"NONE".equals(client.core().hud.activeProtocol);
        int dotColor = connected ? ACCENT_GREEN : TEXT_MUTED;
        g.fill(x + CARD_W - 14, y + 8, x + CARD_W - 8, y + 14, BORDER_OUTER);
        g.fill(x + CARD_W - 13, y + 9, x + CARD_W - 9, y + 13, dotColor);

        renderNeoSuper(g, mouseX, mouseY, partialTick);
    }

    @Override
    public void onClose() {
        Minecraft.getInstance().setScreenAndShow(parent);
    }
}
