package dev.atom.voice.neoforge;

import com.mojang.blaze3d.platform.InputConstants;
import dev.atom.voice.AtomClientCore;
import dev.atom.voice.api.AtomVoiceClientApi;
import dev.atom.voice.audio.AtomSpatialMath;
import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.config.AtomMigration;
import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.ClientHelloPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.GroupActionPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.GroupSyncPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.PeerKeyPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.PlasmoV2Payload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.SessionInitPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.SvcRequestSecretPayload;
import dev.atom.voice.neoforge.net.AtomNeoForgePayloads.SvcSecretPayload;
import dev.atom.voice.net.AtomHandshake;
import dev.atom.voice.server.AtomWireCodec;
import dev.atom.voice.ui.AtomGroupState;
import dev.atom.voice.ui.AtomHudState;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.resources.Identifier;
import net.minecraft.world.phys.Vec3;
import net.neoforged.neoforge.client.event.ClientPlayerNetworkEvent;
import net.neoforged.neoforge.client.event.ClientTickEvent;
import net.neoforged.neoforge.common.NeoForge;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;

/**
 * Client-side NeoForge 26.2-26.4.x runtime adapter for Atom.
 * Mirrors Fabric Client's live UDP audio TX/RX, RNNoise + AGC + neural speech gate,
 * keybinds (Mute/Deafen/Camera/PTT/Whisper), YUV420 decoder state, lip-sync hook, and telemetry.
 */
public final class AtomNeoForgeClient {
    private static final int MAX_DECODE_YUV = 256 * 256 * 3 / 2;

    private final Path configFile;
    private final AtomConfig config = new AtomConfig();
    private final AtomGroupState groups = new AtomGroupState();
    private final AtomClientCore core;
    private final Arena netArena = Arena.ofShared();
    private final MemorySegment txAudioScratch = netArena.allocate(4096);
    private final MemorySegment txVideoScratch = netArena.allocate(65536);
    private final MemorySegment camRgbaScratch = netArena.allocate(192 * 144 * 4);
    private final MemorySegment camOutW = netArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment camOutH = netArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment camOutSeq = netArena.allocate(ValueLayout.JAVA_LONG);
    private long lastCamSeq = 0L;
    private final MemorySegment outW = netArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment outH = netArena.allocate(ValueLayout.JAVA_INT);
    private final MemorySegment yuvScratch = netArena.allocate(MAX_DECODE_YUV);
    private final float[] uiAnimState = new float[4];

    private KeyMapping keyOpenUi;
    private KeyMapping keyMute;
    private KeyMapping keyDeafen;
    private KeyMapping keyCamera;
    private KeyMapping keyPtt;
    private KeyMapping keyWhisper;

    private final List<String> inputDevices = new ArrayList<>();
    private final List<String> outputDevices = new ArrayList<>();
    private final List<String> cameraDevices = new ArrayList<>();
    private volatile MemorySegment cameraHandle = MemorySegment.NULL;
    private final Map<UUID, Integer> peerUuidToId = new ConcurrentHashMap<>();
    private final Map<UUID, Integer> compatPeerIds = new ConcurrentHashMap<>();
    private final Set<UUID> activeGroupMembers = ConcurrentHashMap.newKeySet();
    private volatile int serverMaxVoiceDistance = 48;
    private volatile int serverWhisperDistance = 16;
    private volatile float svcVoiceChatDistance = 48.0f;
    private volatile boolean micTesting = false;
    private volatile boolean nativeReady = false;
    private volatile boolean speaking = false;
    private volatile boolean whispering = false;
    private volatile MemorySegment udpClient = MemorySegment.NULL;
    private volatile MemorySegment compatClient = MemorySegment.NULL;
    private volatile MemorySegment loopback = MemorySegment.NULL;
    private volatile MemorySegment rustClientEngine = MemorySegment.NULL;
    private final AtomNeoForgeVideo remoteVideo = new AtomNeoForgeVideo();
    private final AtomNeoForgeHud hudOverlay;
    private int tickCounter = 0;

    public AtomNeoForgeClient(Path gameDir) {
        this.configFile = gameDir.resolve("config").resolve("atom.properties");
        this.config.load(this.configFile);
        this.core = new AtomClientCore(gameDir);
        this.core.hud.denoiserMode = this.config.denoiserMode;
        if (this.config.disableAllVideo) {
            this.config.videoEnabled = false;
        }
        this.core.hud.cameraEnabled = this.config.videoEnabled;
        try {
            core.initLocalOrDownload();
            core.nativeApi().verifyAbiVersion();
            this.nativeReady = true;
            try {
                this.rustClientEngine = core.nativeApi().clientEngineCreate();
            } catch (Throwable ignored) {
                this.rustClientEngine = MemorySegment.NULL;
            }
            refreshDevices();
        } catch (Throwable t) {
            System.out.println("[Atom NeoForge] Native engine unavailable: " + t.getMessage());
        }

        this.hudOverlay = new AtomNeoForgeHud(this);
        NeoForge.EVENT_BUS.addListener(this::onJoinServer);
        NeoForge.EVENT_BUS.addListener(this::onLeaveServer);
        NeoForge.EVENT_BUS.addListener(this::onClientTick);
        NeoForge.EVENT_BUS.addListener(this.hudOverlay::onRenderGui);

        AtomVoiceClientApi.bindProvider(new AtomVoiceClientApi.Provider() {
            @Override public boolean isConnected() {
                return !udpClient.equals(MemorySegment.NULL) || !compatClient.equals(MemorySegment.NULL);
            }
            @Override public String activeProtocol() { return core.hud.activeProtocol; }
            @Override public boolean isLocalMuted() { return core.hud.micMuted; }
            @Override public boolean isLocalDeafened() { return core.hud.deafened; }
            @Override public boolean isLocalSpeaking() { return speaking; }
            @Override public float localVoiceLevel() {
                if (!nativeReady || core.nativeApi() == null || loopback.equals(MemorySegment.NULL)) return 0f;
                try { return core.nativeApi().loopbackLevel(loopback); } catch (Throwable t) { return 0f; }
            }
            @Override public boolean isPlayerSpeaking(UUID playerUuid) {
                if (!nativeReady || core.nativeApi() == null || rustClientEngine.equals(MemorySegment.NULL)) return false;
                Integer pid = peerUuidToId.get(playerUuid);
                if (pid == null) pid = compatPeerIds.get(playerUuid);
                if (pid == null) return false;
                try {
                    return core.nativeApi().clientEngineIsSpeaking(rustClientEngine, pid, System.currentTimeMillis());
                } catch (Throwable t) {
                    return false;
                }
            }
            @Override public boolean isPlayerConnected(UUID playerUuid) {
                return peerUuidToId.containsKey(playerUuid) || compatPeerIds.containsKey(playerUuid);
            }
            @Override public String activeGroupName() {
                AtomGroupState.GroupInfo g = groups.activeGroup();
                return g != null ? g.name() : "";
            }
        });
    }

    public void registerKeys(Consumer<KeyMapping> registrar) {
        KeyMapping.Category category = KeyMapping.Category.register(
                Identifier.fromNamespaceAndPath(AtomNeoForgeMod.MOD_ID, "category"));
        this.keyOpenUi = new KeyMapping("key.atom.open_ui", InputConstants.KEY_V, category);
        this.keyMute = new KeyMapping("key.atom.toggle_mute", InputConstants.KEY_M, category);
        this.keyDeafen = new KeyMapping("key.atom.toggle_deafen", InputConstants.KEY_H, category);
        this.keyCamera = new KeyMapping("key.atom.toggle_camera", InputConstants.KEY_N, category);
        this.keyPtt = new KeyMapping("key.atom.push_to_talk", InputConstants.KEY_CAPSLOCK, category);
        this.keyWhisper = new KeyMapping("key.atom.whisper", InputConstants.KEY_LALT, category);
        registrar.accept(keyOpenUi);
        registrar.accept(keyMute);
        registrar.accept(keyDeafen);
        registrar.accept(keyCamera);
        registrar.accept(keyPtt);
        registrar.accept(keyWhisper);
    }

    private void onJoinServer(ClientPlayerNetworkEvent.LoggingIn event) {
        ensureLoopback();
        try {
            var conn = Minecraft.getInstance().getConnection();
            if (conn != null) {
                conn.send(new ServerboundCustomPayloadPacket(
                        new ClientHelloPayload(1, AtomHandshake.UNIVERSAL_BASELINE)));
                if (!net.neoforged.fml.ModList.get().isLoaded("voicechat")) {
                    conn.send(new ServerboundCustomPayloadPacket(new SvcRequestSecretPayload(20)));
                }
                if (!net.neoforged.fml.ModList.get().isLoaded("plasmovoice")) {
                    conn.send(new ServerboundCustomPayloadPacket(new PlasmoV2Payload(
                            AtomHandshake.buildPlasmoPlayerInfoPacket("26.4.1"))));
                }
            }
        } catch (Throwable ignored) {}
    }

    private void onLeaveServer(ClientPlayerNetworkEvent.LoggingOut event) {
        stopWebcam();
        disconnectUdp();
        disconnectSvc();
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
        serverMaxVoiceDistance = Math.max(4, init.maxVoiceDistance());
        serverWhisperDistance = Math.max(2, init.whisperDistance());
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
                peerUuidToId.remove(pk.playerUuid());
                core.nativeApi().clientRemovePeerKey(udpClient, pk.peerId());
                if (!loopback.equals(MemorySegment.NULL)) {
                    core.nativeApi().loopbackRemovePeer(loopback, pk.peerId());
                }
            } else {
                peerUuidToId.put(pk.playerUuid(), pk.peerId());
                core.nativeApi().clientAddPeerKey(udpClient, pk.peerId(), pk.mediaKey());
            }
        } catch (Throwable ignored) {}
    }

    public void onGroupSync(GroupSyncPayload sync) {
        groups.setGroupsEnabled(sync.groupsEnabled());
        groups.setLastError(sync.wrongPassword() ? "Wrong password" : "");
        activeGroupMembers.clear();
        if (sync.activeGroupMembers() != null) {
            activeGroupMembers.addAll(sync.activeGroupMembers());
        }
        List<AtomGroupState.GroupInfo> list = new ArrayList<>(sync.groups().size());
        for (var e : sync.groups()) {
            list.add(new AtomGroupState.GroupInfo(
                    e.id(),
                    e.name(),
                    e.passwordProtected(),
                    e.memberCount(),
                    AtomGroupState.GroupType.fromCode(e.groupType()),
                    false
            ));
        }
        groups.replaceFromServer(list, sync.activeGroupId());
    }

    public AtomMigration.MigrationResult importFromSvc() {
        AtomMigration.MigrationResult res = AtomMigration.importFromSvc(configFile.getParent().getParent(), config);
        if (res.success()) {
            core.hud.denoiserMode = config.denoiserMode;
            syncLoopbackParams();
            config.save(configFile);
        }
        return res;
    }

    public AtomMigration.MigrationResult importFromPlasmo() {
        AtomMigration.MigrationResult res = AtomMigration.importFromPlasmo(configFile.getParent().getParent(), config);
        if (res.success()) {
            core.hud.denoiserMode = config.denoiserMode;
            syncLoopbackParams();
            config.save(configFile);
        }
        return res;
    }

    public void refreshDevices() {
        inputDevices.clear();
        outputDevices.clear();
        cameraDevices.clear();
        if (!nativeReady || core.nativeApi() == null) return;
        try {
            int inCount = core.nativeApi().audioInputDeviceCount();
            for (int i = 0; i < inCount; i++) inputDevices.add(core.nativeApi().audioInputDeviceName(i));
            int outCount = core.nativeApi().audioOutputDeviceCount();
            for (int i = 0; i < outCount; i++) outputDevices.add(core.nativeApi().audioOutputDeviceName(i));
            int camCount = core.nativeApi().cameraDeviceCount();
            for (int i = 0; i < camCount; i++) cameraDevices.add(core.nativeApi().cameraDeviceName(i));
        } catch (Throwable ignored) {}
    }

    public String currentCameraLabel() {
        if (cameraDevices.isEmpty() || config.cameraDeviceIndex < 0 || config.cameraDeviceIndex >= cameraDevices.size()) {
            return "Default";
        }
        return cameraDevices.get(config.cameraDeviceIndex);
    }

    public void cycleCameraDevice() {
        if (cameraDevices.isEmpty()) {
            config.cameraDeviceIndex = -1;
            return;
        }
        config.cameraDeviceIndex = (config.cameraDeviceIndex + 1 >= cameraDevices.size()) ? -1 : config.cameraDeviceIndex + 1;
        if (config.videoEnabled) {
            stopWebcam();
            startWebcam();
        }
        config.save(configFile);
    }

    private void startWebcam() {
        if (!nativeReady || core.nativeApi() == null || !cameraHandle.equals(MemorySegment.NULL)) return;
        try {
            MemorySegment h = core.nativeApi().cameraStart(config.cameraDeviceIndex, 192, 144);
            if (!h.equals(MemorySegment.NULL)) {
                this.lastCamSeq = 0L;
                this.cameraHandle = h;
                core.nativeApi().cameraSetFaceMask(h, config.backgroundFaceMask);
            }
        } catch (Throwable ignored) {}
    }

    private void stopWebcam() {
        if (core.nativeApi() != null && !cameraHandle.equals(MemorySegment.NULL)) {
            try { core.nativeApi().cameraStop(cameraHandle); } catch (Throwable ignored) {}
        }
        this.lastCamSeq = 0L;
        cameraHandle = MemorySegment.NULL;
    }

    public String currentInputDeviceLabel() {
        if (config.inputDeviceIndex < 0 || config.inputDeviceIndex >= inputDevices.size()) return "Default";
        return inputDevices.get(config.inputDeviceIndex);
    }

    public String currentOutputDeviceLabel() {
        if (config.outputDeviceIndex < 0 || config.outputDeviceIndex >= outputDevices.size()) return "Default";
        return outputDevices.get(config.outputDeviceIndex);
    }

    public void cycleInputDevice() {
        int next = config.inputDeviceIndex + 1;
        config.inputDeviceIndex = next >= inputDevices.size() ? -1 : next;
        stopLoopback();
        ensureLoopback();
        config.save(configFile);
    }

    public void cycleOutputDevice() {
        int next = config.outputDeviceIndex + 1;
        config.outputDeviceIndex = next >= outputDevices.size() ? -1 : next;
        stopLoopback();
        ensureLoopback();
        config.save(configFile);
    }

    public boolean isMicTesting() {
        return micTesting;
    }

    public void toggleMicTest() {
        ensureLoopback();
        micTesting = !micTesting;
        if (!loopback.equals(MemorySegment.NULL) && core.nativeApi() != null) {
            try { core.nativeApi().loopbackSetMonitor(loopback, micTesting); } catch (Throwable ignored) {}
        }
    }

    public void createQuickGroup() {
        if (!udpClient.equals(MemorySegment.NULL)) {
            sendGroupAction(AtomWireCodec.GROUP_OP_CREATE, "", "Squad", "", (short) 0);
        } else {
            groups.createGroup("Squad", "", AtomGroupState.GroupType.NORMAL);
        }
    }

    public void joinGroup(String groupId) {
        if (groupId == null || groupId.isBlank()) return;
        if (!udpClient.equals(MemorySegment.NULL)) {
            sendGroupAction(AtomWireCodec.GROUP_OP_JOIN, groupId, "", "", (short) 0);
        } else {
            groups.joinGroup(groupId, "");
        }
    }

    public void leaveGroup() {
        if (!udpClient.equals(MemorySegment.NULL)) {
            sendGroupAction(AtomWireCodec.GROUP_OP_LEAVE, "", "", "", (short) 0);
        }
        groups.leaveGroup();
    }

    private void sendGroupAction(byte op, String groupId, String name, String password, short groupType) {
        try {
            var conn = Minecraft.getInstance().getConnection();
            if (conn != null) {
                conn.send(new ServerboundCustomPayloadPacket(
                        new GroupActionPayload(op, groupId, name, password, groupType)));
            }
        } catch (Throwable ignored) {}
    }

    public boolean isPlayerMuted(UUID id) {
        return config.mutedPlayers.contains(id);
    }

    public void togglePlayerMute(UUID id) {
        if (id == null) return;
        if (!config.mutedPlayers.remove(id)) {
            config.mutedPlayers.add(id);
        }
        config.save(configFile);
    }

    public void cyclePlayerVolume(UUID id) {
        if (id == null) return;
        float cur = config.playerVolume(id);
        float next = cur >= 1.99f ? 0.25f : Math.min(2.0f, cur + 0.25f);
        config.setPlayerVolume(id, next);
        config.save(configFile);
    }

    public String hwBackendLabel() {
        if (!nativeReady || core.nativeApi() == null) return "Offline";
        return switch (core.nativeApi().videoHwBackend()) {
            case 2 -> "Vulkan Video";
            case 3 -> "VideoToolbox";
            case 4 -> "AV1 (SW)";
            case 1 -> "OpenH264 (CPU)";
            default -> "CompactYUV";
        };
    }

    public void toggleMute() {
        core.hud.micMuted = !core.hud.micMuted;
        syncLoopbackParams();
    }

    public void toggleDeafen() {
        core.hud.deafened = !core.hud.deafened;
        syncLoopbackParams();
    }

    public void setAllVideoDisabled(boolean disabled) {
        config.disableAllVideo = disabled;
        if (disabled) {
            config.videoEnabled = false;
            core.hud.cameraEnabled = false;
            stopWebcam();
            remoteVideo.clear();
        }
        config.save(configFile);
    }

    public void toggleCamera() {
        if (config.disableAllVideo) {
            config.videoEnabled = false;
            core.hud.cameraEnabled = false;
            stopWebcam();
            config.save(configFile);
            return;
        }
        config.videoEnabled = !config.videoEnabled;
        core.hud.cameraEnabled = config.videoEnabled;
        if (config.videoEnabled) {
            startWebcam();
        } else {
            stopWebcam();
        }
        config.save(configFile);
    }

    public void toggleRnnoise() {
        config.denoiserMode = (config.denoiserMode == AtomHudState.DenoiserMode.OFF)
                ? AtomHudState.DenoiserMode.RNNOISE
                : AtomHudState.DenoiserMode.OFF;
        core.hud.denoiserMode = config.denoiserMode;
        syncLoopbackParams();
        config.save(configFile);
    }

    public void toggleAgc() {
        config.agcEnabled = !config.agcEnabled;
        syncLoopbackParams();
        config.save(configFile);
    }

    private void handleKeybinds() {
        if (keyOpenUi != null) {
            while (keyOpenUi.consumeClick()) {
                Minecraft mc = Minecraft.getInstance();
                mc.setScreenAndShow(new AtomNeoForgeScreen(this, mc.gui.screen()));
            }
        }
        if (keyMute != null) {
            while (keyMute.consumeClick()) {
                toggleMute();
            }
        }
        if (keyDeafen != null) {
            while (keyDeafen.consumeClick()) {
                toggleDeafen();
            }
        }
        if (keyCamera != null) {
            while (keyCamera.consumeClick()) {
                toggleCamera();
            }
        }
        whispering = keyWhisper != null && keyWhisper.isDown();
    }

    private void syncLoopbackParams() {
        if (!nativeReady || core.nativeApi() == null || loopback.equals(MemorySegment.NULL)) return;
        try {
            boolean rnnoise = config.denoiserMode != AtomHudState.DenoiserMode.OFF;
            core.nativeApi().loopbackSetParams(loopback, config.microphoneGain, config.masterVolume, rnnoise, core.hud.micMuted || core.hud.deafened);
            core.nativeApi().loopbackSetAgc(loopback, config.agcEnabled);
        } catch (Throwable ignored) {}
    }

    public boolean isRecording() {
        if (!nativeReady || core.nativeApi() == null || loopback.equals(MemorySegment.NULL)) return false;
        return core.nativeApi().loopbackIsRecording(loopback);
    }

    public boolean toggleRecording() {
        if (!nativeReady || core.nativeApi() == null || loopback.equals(MemorySegment.NULL)) return false;
        if (isRecording()) {
            core.nativeApi().loopbackStopRecording(loopback);
            return false;
        }
        Path dir = configFile.getParent().getParent().resolve("atom_recordings").resolve("session-" + System.currentTimeMillis());
        return core.nativeApi().loopbackStartRecording(loopback, dir);
    }

    public void onSvcSecret(SvcSecretPayload secret) {
        if (!nativeReady || core.nativeApi() == null || secret == null) return;
        this.svcVoiceChatDistance = secret.voiceChatDistance() > 0 ? (float) secret.voiceChatDistance() : 48.0f;
        String host = secret.voiceHost() == null ? "" : secret.voiceHost().trim();
        int port = secret.serverPort();
        if (host.isEmpty() || "0.0.0.0".equals(host) || "::".equals(host) || "*".equals(host)) {
            ServerData data = Minecraft.getInstance().getCurrentServer();
            if (data != null && data.ip != null && !data.ip.isBlank()) {
                String raw = data.ip.trim();
                int colon = raw.lastIndexOf(':');
                host = (colon > 0 && !raw.contains("]")) ? raw.substring(0, colon) : raw;
            } else {
                host = "127.0.0.1";
            }
        }
        java.nio.ByteBuffer bb = java.nio.ByteBuffer.allocate(16);
        bb.putLong(secret.playerUuid().getMostSignificantBits());
        bb.putLong(secret.playerUuid().getLeastSignificantBits());
        ensureLoopback();
        if (!loopback.equals(MemorySegment.NULL)) {
            try { core.nativeApi().loopbackSetOpusMode(loopback, true); } catch (Throwable ignored) {}
        }
        connectSvc(host, port, bb.array(), secret.secret());
    }

    private void onClientTick(ClientTickEvent.Post event) {
        handleKeybinds();
        if (!nativeReady || core.nativeApi() == null) return;
        if (!compatClient.equals(MemorySegment.NULL)) {
            AtomNative api = core.nativeApi();
            tickCounter++;
            boolean pttDown = keyPtt != null && keyPtt.isDown();
            boolean voiceAllowed = !core.hud.micMuted && !core.hud.deafened;
            if (!loopback.equals(MemorySegment.NULL) && voiceAllowed) {
                try {
                    float lvl = api.loopbackLevel(loopback);
                    float prob = api.loopbackSpeechProb(loopback);
                    boolean isTalking = pttDown || (lvl >= config.vadThreshold && prob >= 0.45f);
                    this.speaking = isTalking;
                    for (int i = 0; i < 4; i++) {
                        int n = api.loopbackPollTxAudio(loopback, txAudioScratch, 4096);
                        if (n <= 0) break;
                        if (isTalking) {
                            api.compatSendAudio(compatClient, whispering, txAudioScratch, n);
                        }
                    }
                } catch (Throwable ignored) {}
            } else {
                this.speaking = false;
            }
            if (!loopback.equals(MemorySegment.NULL) && !core.hud.deafened) {
                try {
                    for (int i = 0; i < 16; i++) {
                        AtomNative.PolledCompatAudio a = api.compatPollAudio(compatClient, 4096);
                        if (a == null) break;
                        int peerId = java.util.Arrays.hashCode(a.senderUuid()) & 0x7FFF;
                        UUID senderUuid = uuidFromBytes(a.senderUuid());
                        if (senderUuid != null) {
                            compatPeerIds.put(senderUuid, peerId);
                        }
                        if (!rustClientEngine.equals(MemorySegment.NULL)) {
                            api.clientEngineMarkSpeaking(rustClientEngine, peerId, System.currentTimeMillis());
                        }
                        api.loopbackPushRxAudio(loopback, peerId, a.sequence(), a.payload());
                    }
                } catch (Throwable ignored) {}
            }
            if (tickCounter % 2 == 0) {
                runSpatialScanner(api, true);
            }
            if (tickCounter % 20 == 0) {
                try { api.compatSendKeepalive(compatClient); } catch (Throwable ignored) {}
            }
            return;
        }
        if (udpClient.equals(MemorySegment.NULL)) return;
        AtomNative api = core.nativeApi();
        tickCounter++;

        boolean pttDown = keyPtt != null && keyPtt.isDown();
        boolean voiceAllowed = !core.hud.micMuted && !core.hud.deafened;
        float voiceLevel = 0.0f;

        // 1) Drain outgoing mic audio frames when speaking (PTT or neural speech gate + VAD threshold)
        if (!loopback.equals(MemorySegment.NULL) && voiceAllowed) {
            try {
                float lvl = api.loopbackLevel(loopback);
                float prob = api.loopbackSpeechProb(loopback);
                boolean isTalking = pttDown || (lvl >= config.vadThreshold && prob >= 0.45f);
                this.speaking = isTalking;
                voiceLevel = isTalking ? Math.max(0.25f, Math.min(1.0f, lvl)) : 0.0f;
                byte mode = whispering
                        ? AtomHandshake.AUDIO_MODE_WHISPER
                        : (groups.activeGroup() != null ? AtomHandshake.AUDIO_MODE_GROUP : AtomHandshake.AUDIO_MODE_NORMAL);
                for (int i = 0; i < 4; i++) {
                    int n = api.loopbackPollTxAudio(loopback, txAudioScratch, 4096);
                    if (n <= 0) break;
                    if (isTalking) {
                        api.clientSendAudio(udpClient, mode, txAudioScratch, n);
                    }
                }
            } catch (Throwable ignored) {}
        } else {
            this.speaking = false;
        }

        // Update Rust-smoothed UI animation state (synced with Fabric).
        if (!loopback.equals(MemorySegment.NULL)) {
            api.uiPollState(loopback, 0.05f, voiceLevel, core.hud.micMuted, core.hud.deafened, uiAnimState);
        }

        // 1b) Capture & transmit webcam frame on Atom servers when camera is active
        if (!config.disableAllVideo && config.videoEnabled && !cameraHandle.equals(MemorySegment.NULL) && (tickCounter % Math.max(1, 20 / Math.max(1, config.videoMaxFps)) == 0)) {
            try {
                if (!api.clientIsVideoPaused(udpClient)) {
                    int n = api.cameraPollFrame(cameraHandle, lastCamSeq, camOutW, camOutH, camOutSeq, camRgbaScratch, 192L * 144L * 4L);
                    if (n > 0) {
                        lastCamSeq = camOutSeq.get(ValueLayout.JAVA_LONG, 0);
                        int cw = camOutW.get(ValueLayout.JAVA_INT, 0);
                        int ch = camOutH.get(ValueLayout.JAVA_INT, 0);
                        if (api.clientTakeKeyframeRequest(udpClient)) {
                            api.cameraRequestKeyframe(cameraHandle);
                        }
                        int encodedLen = api.videoEncodeRgba(
                                cameraHandle, cw, ch, camRgbaScratch, n,
                                System.currentTimeMillis(), speaking, txVideoScratch, 65536);
                        if (encodedLen > 0) {
                            api.clientSendVideoFrame(
                                    udpClient,
                                    AtomHandshake.VIDEO_CODEC_H264,
                                    AtomHandshake.SPATIAL_MID,
                                    AtomHandshake.TEMPORAL_15_FPS,
                                    true,
                                    (int) (System.nanoTime() / 1000L),
                                    txVideoScratch,
                                    encodedLen);
                        }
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
                    if (!rustClientEngine.equals(MemorySegment.NULL)) {
                        api.clientEngineMarkSpeaking(rustClientEngine, a.senderId(), System.currentTimeMillis());
                    }
                    api.loopbackPushRxAudio(loopback, a.senderId(), a.payload());
                }
            } catch (Throwable ignored) {}
        }

        if (tickCounter % 2 == 0) {
            runSpatialScanner(api, false);
        }

        // 2b) Decode incoming remote peer webcam frames into off-heap ABGR cache
        if (!config.disableAllVideo && config.videoEnabled) {
            remoteVideo.pollIncomingFrames(api, udpClient);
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

    private void runSpatialScanner(AtomNative api, boolean compatMode) {
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.player == null || mc.level == null) return;
        Vec3 eye = mc.player.getEyePosition();
        float yaw = mc.player.getYRot();
        float maxDist = compatMode
                ? svcVoiceChatDistance
                : (whispering ? (float) serverWhisperDistance : (float) serverMaxVoiceDistance);

        for (AbstractClientPlayer p : mc.level.players()) {
            UUID id = p.getUUID();
            if (id.equals(mc.player.getUUID())) continue;
            Integer peerId = compatMode ? compatPeerIds.get(id) : peerUuidToId.get(id);
            if (peerId == null) continue;
            Vec3 target = p.getEyePosition();
            boolean inGroup = !compatMode && activeGroupMembers.contains(id);
            AtomSpatialMath.SpatialResult res = AtomSpatialMath.computePeerSpatial(
                    eye.x, eye.y, eye.z, yaw,
                    target.x, target.y, target.z,
                    inGroup, compatMode, maxDist, 1.0f,
                    config.mutedPlayers.contains(id), config.playerVolume(id)
            );
            try {
                if (!loopback.equals(MemorySegment.NULL)) {
                    api.loopbackSetPeerSpatial(loopback, peerId, res.volume(), res.pan(), 0f, 0f);
                }
                if (!compatMode && !udpClient.equals(MemorySegment.NULL)) {
                    int distMm = config.sendDistanceData
                            ? (int) Math.min(Integer.MAX_VALUE, Math.round(res.distance() * 1000.0))
                            : 0;
                    int maxDistMm = config.sendDistanceData
                            ? (int) Math.min(Integer.MAX_VALUE, Math.round(maxDist * 1000.0))
                            : 0;
                    int screenPx = config.disableAllVideo ? 0 : res.screenPx();
                    int visFlags = config.disableAllVideo ? 1 : 0;
                    api.clientSendVisibility(udpClient, peerId, screenPx, 0, visFlags, distMm, maxDistMm);
                }
            } catch (Throwable ignored) {}
        }
    }

    private static UUID uuidFromBytes(byte[] bytes) {
        if (bytes == null || bytes.length < 16) return null;
        java.nio.ByteBuffer bb = java.nio.ByteBuffer.wrap(bytes);
        return new UUID(bb.getLong(), bb.getLong());
    }

    private void disconnectUdp() {
        if (core.nativeApi() != null && !udpClient.equals(MemorySegment.NULL)) {
            try { core.nativeApi().clientDestroy(udpClient); } catch (Throwable ignored) {}
        }
        udpClient = MemorySegment.NULL;
        peerUuidToId.clear();
        activeGroupMembers.clear();
        core.hud.activeProtocol = "NONE";
    }

    /** Connects standalone SVC 2.6.x (AES-128-GCM + Opus) compatibility backend via Rust FFI. */
    public boolean connectSvc(String host, int port, byte[] playerUuid, byte[] secretUuid) {
        disconnectSvc();
        if (!nativeReady || core.nativeApi() == null) return false;
        ensureLoopback();
        try {
            MemorySegment h = core.nativeApi().compatCreate(0, host, port, playerUuid, secretUuid);
            if (!h.equals(MemorySegment.NULL)) {
                this.compatClient = h;
                core.hud.activeProtocol = "SVC";
                core.nativeApi().compatSendKeepalive(h);
                return true;
            }
        } catch (Throwable t) {
            System.out.println("[Atom NeoForge] SVC connect failed: " + t.getMessage());
        }
        return false;
    }

    public void disconnectSvc() {
        if (core.nativeApi() != null && !compatClient.equals(MemorySegment.NULL)) {
            try { core.nativeApi().compatDestroy(compatClient); } catch (Throwable ignored) {}
        }
        compatClient = MemorySegment.NULL;
        compatPeerIds.clear();
        if ("SVC".equals(core.hud.activeProtocol) || "PLASMO".equals(core.hud.activeProtocol)) {
            core.hud.activeProtocol = "NONE";
        }
    }

    /** Connects standalone Plasmo Voice v2 compat backend when receiving server ConnectionPacket. */
    public void onPlasmoPacket(PlasmoV2Payload packet) {
        if (!nativeReady || core.nativeApi() == null || !compatClient.equals(MemorySegment.NULL) || packet == null || packet.raw() == null) {
            return;
        }
        byte[] raw = packet.raw();
        if (raw.length >= 1 && raw[0] == 0x02) {
            try {
                var conn = Minecraft.getInstance().getConnection();
                if (conn != null) {
                    conn.send(new ServerboundCustomPayloadPacket(new PlasmoV2Payload(
                            AtomHandshake.buildPlasmoPlayerInfoPacket("26.4.1"))));
                }
            } catch (Throwable ignored) {}
            return;
        }
        try {
            String host = "127.0.0.1";
            ServerData data = Minecraft.getInstance().getCurrentServer();
            if (data != null && data.ip != null && !data.ip.isBlank()) {
                String r = data.ip.trim();
                int colon = r.lastIndexOf(':');
                host = (colon > 0 && !r.contains("]")) ? r.substring(0, colon) : r;
            }
            int port = 0;
            byte[] secret = null;
            byte[] uuid = new byte[16];
            var player = Minecraft.getInstance().player;
            if (player != null) {
                java.nio.ByteBuffer ub = java.nio.ByteBuffer.allocate(16);
                ub.putLong(player.getUUID().getMostSignificantBits());
                ub.putLong(player.getUUID().getLeastSignificantBits());
                uuid = ub.array();
            }
            if (raw.length >= 23) {
                int ipLen = ((raw[17] & 0xFF) << 8) | (raw[18] & 0xFF);
                if (19 + ipLen + 4 == raw.length) {
                    String parsedHost = new String(raw, 19, ipLen, java.nio.charset.StandardCharsets.UTF_8).trim();
                    int pOff = 19 + ipLen;
                    int parsedPort = ((raw[pOff] & 0xFF) << 24)
                            | ((raw[pOff + 1] & 0xFF) << 16)
                            | ((raw[pOff + 2] & 0xFF) << 8)
                            | (raw[pOff + 3] & 0xFF);
                    if (parsedPort > 0 && parsedPort <= 65535) {
                        port = parsedPort;
                        secret = java.util.Arrays.copyOfRange(raw, 1, 17);
                        if (!parsedHost.isEmpty() && !"0.0.0.0".equals(parsedHost) && !"::".equals(parsedHost)) {
                            host = parsedHost;
                        }
                    }
                }
            }
            if (secret == null && raw.length >= 34) {
                int off = (raw.length == 35) ? 1 : 0;
                java.nio.ByteBuffer bb = java.nio.ByteBuffer.wrap(raw, off, 34);
                port = Short.toUnsignedInt(bb.getShort());
                secret = new byte[16];
                uuid = new byte[16];
                bb.get(secret);
                bb.get(uuid);
            }
            if (secret != null && port > 0 && port <= 65535) {
                ensureLoopback();
                if (!loopback.equals(MemorySegment.NULL)) {
                    core.nativeApi().loopbackSetOpusMode(loopback, true);
                }
                MemorySegment h = core.nativeApi().compatCreate(1, host, port, uuid, secret);
                if (!h.equals(MemorySegment.NULL)) {
                    this.compatClient = h;
                    core.hud.activeProtocol = "PLASMO";
                    core.nativeApi().compatSendKeepalive(h);
                }
            }
        } catch (Throwable t) {
            System.out.println("[Atom NeoForge] Plasmo connect failed: " + t.getMessage());
        }
    }

    public int sendSvcTxAudio(boolean isWhispering, byte[] payload) {
        if (!nativeReady || core.nativeApi() == null || compatClient.equals(MemorySegment.NULL)) return -1;
        try {
            return core.nativeApi().compatSendAudio(compatClient, isWhispering, payload);
        } catch (Throwable t) {
            return -1;
        }
    }

    public AtomNative.PolledCompatAudio pollSvcRxAudio() {
        if (!nativeReady || core.nativeApi() == null || compatClient.equals(MemorySegment.NULL)) return null;
        try {
            return core.nativeApi().compatPollAudio(compatClient, 4096);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Decodes a remote peer video frame into the reusable YUV420p off-heap buffer. */
    public int decodePeerYuv420(int senderId, byte[] encoded) {
        if (!nativeReady || core.nativeApi() == null || encoded == null || encoded.length == 0) return -1;
        try {
            return core.nativeApi().videoDecodeYuv420ForPeer(senderId, encoded, outW, outH, yuvScratch, MAX_DECODE_YUV);
        } catch (Throwable t) {
            return -1;
        }
    }

    public boolean isInActiveGroup(UUID playerUuid) {
        return playerUuid != null && activeGroupMembers.contains(playerUuid);
    }

    public boolean isPeerSpeaking(UUID playerUuid) {
        if (playerUuid == null || core.nativeApi() == null || rustClientEngine.equals(MemorySegment.NULL)) {
            return false;
        }
        Integer peerId = peerUuidToId.get(playerUuid);
        if (peerId == null) peerId = compatPeerIds.get(playerUuid);
        if (peerId == null) return false;
        try {
            return core.nativeApi().clientEngineIsSpeaking(rustClientEngine, peerId, System.currentTimeMillis());
        } catch (Throwable ignored) {
            return false;
        }
    }

    public AtomNeoForgeVideo remoteVideo() { return remoteVideo; }
    public boolean isSpeaking() { return speaking; }
    public boolean isWhispering() { return whispering; }
    public float[] uiAnimState() { return uiAnimState; }
    public AtomClientCore core() { return core; }
    public AtomConfig config() { return config; }
    public AtomGroupState groupState() { return groups; }
}
