package dev.atom.voice.neoforge;

import dev.atom.voice.AtomClientCore;
import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.ClientHelloPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.GroupSyncPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.PeerKeyPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.SessionInitPayload;
import dev.atom.voice.net.AtomHandshake;
import dev.atom.voice.ui.AtomGroupState;
import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.neoforged.neoforge.client.event.ClientPlayerNetworkEvent;
import net.neoforged.neoforge.client.event.ClientTickEvent;
import net.neoforged.neoforge.common.NeoForge;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Client-side NeoForge 26.2–26.4.x runtime adapter for Atom.
 * Mirrors Fabric Client's live UDP audio TX/RX, RNNoise + neural speech gate, and telemetry.
 */
public final class AtomNeoForgeClient {
    private final AtomConfig config = new AtomConfig();
    private final AtomGroupState groups = new AtomGroupState();
    private final AtomClientCore core;
    private final Arena netArena = Arena.ofShared();
    private final MemorySegment txAudioScratch = netArena.allocate(4096);
    private volatile boolean nativeReady = false;
    private volatile MemorySegment udpClient = MemorySegment.NULL;
    private volatile MemorySegment loopback = MemorySegment.NULL;
    private int tickCounter = 0;

    public AtomNeoForgeClient(Path gameDir) {
        this.config.load(gameDir.resolve("config").resolve("atom.properties"));
        this.core = new AtomClientCore(gameDir);
        try {
            core.initLocalOrDownload();
            core.nativeApi().verifyAbiVersion();
            this.nativeReady = true;
        } catch (Throwable t) {
            System.out.println("[Atom NeoForge] Native engine unavailable: " + t.getMessage());
        }

        NeoForge.EVENT_BUS.addListener(this::onJoinServer);
        NeoForge.EVENT_BUS.addListener(this::onLeaveServer);
        NeoForge.EVENT_BUS.addListener(this::onClientTick);
    }

    private void onJoinServer(ClientPlayerNetworkEvent.LoggingIn event) {
        ensureLoopback();
        try {
            var conn = Minecraft.getInstance().getConnection();
            if (conn != null) {
                conn.send(new ServerboundCustomPayloadPacket(
                        new ClientHelloPayload(1, AtomHandshake.UNIVERSAL_BASELINE)));
            }
        } catch (Throwable ignored) {}
    }

    private void onLeaveServer(ClientPlayerNetworkEvent.LoggingOut event) {
        disconnectUdp();
        stopLoopback();
    }

    private void ensureLoopback() {
        if (!nativeReady || core.nativeApi() == null || !loopback.equals(MemorySegment.NULL)) return;
        try {
            MemorySegment h = core.nativeApi().loopbackStart(config.inputDeviceIndex, config.outputDeviceIndex);
            if (!h.equals(MemorySegment.NULL)) {
                this.loopback = h;
                boolean rnnoise = config.denoiserMode != AtomHudState.DenoiserMode.OFF;
                core.nativeApi().loopbackSetParams(h, config.microphoneGain, config.masterVolume, rnnoise, core.hud.micMuted);
                core.nativeApi().loopbackSetMonitor(h, false);
                core.nativeApi().loopbackSetAgc(h, config.agcEnabled);
            }
        } catch (Throwable ignored) {}
    }

    private void stopLoopback() {
        if (core.nativeApi() != null && !loopback.equals(MemorySegment.NULL)) {
            try { core.nativeApi().loopbackStop(loopback); } catch (Throwable ignored) {}
        }
        loopback = MemorySegment.NULL;
    }

    public void onSessionInit(SessionInitPayload init) {
        disconnectUdp();
        if (!nativeReady || core.nativeApi() == null) return;
        ensureLoopback();
        String host = init.udpHost();
        if (host == null || host.isBlank()) {
            ServerData data = Minecraft.getInstance().getCurrentServer();
            if (data != null && data.ip != null && !data.ip.isBlank()) {
                String raw = data.ip.trim();
                int colon = raw.lastIndexOf(':');
                host = (colon > 0 && !raw.contains("]")) ? raw.substring(0, colon) : raw;
            } else {
                host = "127.0.0.1";
            }
        }
        try {
            MemorySegment h = core.nativeApi().clientCreateAddr(
                    host, init.udpPort(), init.senderId(), init.mediaKey(), init.controlKey(), AtomHandshake.UNIVERSAL_BASELINE);
            if (!h.equals(MemorySegment.NULL)) {
                this.udpClient = h;
                core.hud.activeProtocol = "ATOM";
                core.nativeApi().clientSendKeepalive(h);
            }
        } catch (Throwable t) {
            System.out.println("[Atom NeoForge] UDP connect failed: " + t.getMessage());
        }
    }

    public void onPeerKey(PeerKeyPayload pk) {
        if (!nativeReady || core.nativeApi() == null || udpClient.equals(MemorySegment.NULL)) return;
        try {
            if (pk.removed()) {
                core.nativeApi().clientRemovePeerKey(udpClient, pk.peerId());
                if (!loopback.equals(MemorySegment.NULL)) {
                    core.nativeApi().loopbackRemovePeer(loopback, pk.peerId());
                }
            } else {
                core.nativeApi().clientAddPeerKey(udpClient, pk.peerId(), pk.mediaKey());
            }
        } catch (Throwable ignored) {}
    }

    public void onGroupSync(GroupSyncPayload sync) {
        List<AtomGroupState.GroupInfo> list = new ArrayList<>(sync.groups().size());
        for (var e : sync.groups()) {
            list.add(new AtomGroupState.GroupInfo(e.id(), e.name(), e.passwordProtected(), e.memberCount()));
        }
        groups.replaceFromServer(list, sync.activeGroupId());
    }

    private void onClientTick(ClientTickEvent.Post event) {
        if (!nativeReady || udpClient.equals(MemorySegment.NULL) || core.nativeApi() == null) return;
        AtomNative api = core.nativeApi();
        tickCounter++;

        // 1) Drain outgoing mic audio frames when speaking (neural speech gate + VAD threshold)
        if (!loopback.equals(MemorySegment.NULL) && !core.hud.micMuted && !core.hud.deafened) {
            try {
                boolean speaking = api.loopbackLevel(loopback) >= config.vadThreshold
                        && api.loopbackSpeechProb(loopback) >= 0.45f;
                byte mode = groups.activeGroup() != null ? AtomHandshake.AUDIO_MODE_GROUP : 1;
                for (int i = 0; i < 4; i++) {
                    int n = api.loopbackPollTxAudio(loopback, txAudioScratch, 4096);
                    if (n <= 0) break;
                    if (speaking) {
                        byte[] pkt = txAudioScratch.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE);
                        api.clientSendAudio(udpClient, mode, pkt);
                    }
                }
            } catch (Throwable ignored) {}
        }

        // 2) Poll incoming peer audio frames -> 3D spatial mixer
        if (!loopback.equals(MemorySegment.NULL) && !core.hud.deafened) {
            try {
                for (int i = 0; i < 16; i++) {
                    AtomNative.PolledAudio a = api.clientPollAudio(udpClient, 4096);
                    if (a == null) break;
                    api.loopbackPushRxAudio(loopback, a.senderId(), a.payload());
                }
            } catch (Throwable ignored) {}
        }

        // 3) Keepalive + telemetry every 20 ticks (~1 s)
        if (tickCounter % 20 == 0) {
            try {
                api.clientSendKeepalive(udpClient);
                AtomNative.ClientStats s = api.clientStats(udpClient);
                core.hud.udpPingMs = s.pingMs();
                core.hud.packetLossPercent = s.lossPct();
                core.hud.rxBitrateKbps = s.rxKbps();
                core.hud.txBitrateKbps = s.txKbps();
                core.hud.activeVideoCodec = s.videoCodec() == 1 ? "AV1" : "H.264";
            } catch (Throwable ignored) {}
        }
    }

    private void disconnectUdp() {
        if (core.nativeApi() != null && !udpClient.equals(MemorySegment.NULL)) {
            try { core.nativeApi().clientDestroy(udpClient); } catch (Throwable ignored) {}
        }
        udpClient = MemorySegment.NULL;
        core.hud.activeProtocol = "NONE";
    }

    public AtomClientCore core() { return core; }
    public AtomConfig config() { return config; }
    public AtomGroupState groupState() { return groups; }
}
