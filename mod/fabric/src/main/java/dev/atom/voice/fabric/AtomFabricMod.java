package dev.atom.voice.fabric;

import com.mojang.blaze3d.platform.InputConstants;
import dev.atom.voice.AtomClientCore;
import dev.atom.voice.api.AtomVoiceClientApi;
import dev.atom.voice.audio.AtomSpatialMath;
import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.config.AtomMigration;
import dev.atom.voice.fabric.compat.McCompat;
import dev.atom.voice.fabric.compat.SoundPhysicsBridge;
import dev.atom.voice.fabric.net.AtomPayloads;
import dev.atom.voice.fabric.net.AtomPayloads.ClientHelloPayload;
import dev.atom.voice.fabric.net.AtomPayloads.GroupActionPayload;
import dev.atom.voice.fabric.net.AtomPayloads.GroupSyncPayload;
import dev.atom.voice.fabric.net.AtomPayloads.PeerKeyPayload;
import dev.atom.voice.fabric.net.AtomPayloads.SessionInitPayload;
import dev.atom.voice.fabric.net.CompatPayloads;
import dev.atom.voice.fabric.net.CompatPayloads.PlasmoV2Payload;
import dev.atom.voice.fabric.net.CompatPayloads.SvcAddGroupPayload;
import dev.atom.voice.fabric.net.CompatPayloads.SvcJoinedGroupPayload;
import dev.atom.voice.fabric.net.CompatPayloads.SvcRemoveGroupPayload;
import dev.atom.voice.fabric.net.CompatPayloads.SvcSecretPayload;
import dev.atom.voice.fabric.render.HeadVideoRenderLayer;
import dev.atom.voice.fabric.render.InWorldScreenRenderer;
import dev.atom.voice.fabric.render.RemoteVideoManager;
import dev.atom.voice.fabric.render.WebcamTextureManager;
import dev.atom.voice.fabric.ui.AtomHudOverlay;
import dev.atom.voice.fabric.ui.AtomOnboardingScreen;
import dev.atom.voice.fabric.ui.AtomScreen;
import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.net.AtomHandshake;
import dev.atom.voice.ui.AtomGroupState;
import dev.atom.voice.ui.AtomHudState;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.client.rendering.v1.LivingEntityRenderLayerRegistrationCallback;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.core.BlockPos;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.ClipContext;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.net.InetSocketAddress;
import java.net.SocketAddress;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * Thin Fabric 26.3 adapter wiring keybinds (V/M/G/N/CAPS), HUD pill + Telemetry,
 * modular 5-tab AtomScreen, config persistence, groups, real `cpal` audio devices,
 * live mic loopback, and live `nokhwa` webcam capture into a `DynamicTexture`.
 */
public final class AtomFabricMod implements ClientModInitializer {
    public static final String MOD_ID = "atom";
    private static final String[] VOICE_MODES = {"Whisper", "Normal", "Shout", "Group"};
    private static AtomFabricMod instance;

    private AtomClientCore client;
    private Path configFile;
    private final AtomConfig config = new AtomConfig();
    private final AtomGroupState groups = new AtomGroupState();

    private volatile boolean nativeReady = false;
    private volatile int abiVersion = 0;
    private volatile int voiceModeIdx = 1;
    private final List<String> inputDevices = new ArrayList<>();
    private final List<String> outputDevices = new ArrayList<>();
    private final List<String> cameraDevices = new ArrayList<>();

    private MemorySegment loopbackHandle = MemorySegment.NULL;
    private MemorySegment udpClientHandle = MemorySegment.NULL;
    private MemorySegment compatClientHandle = MemorySegment.NULL;
    private final Map<UUID, Integer> compatPeerIds = new HashMap<>();
    private final Map<UUID, Boolean> remoteVoiceConnected = new HashMap<>();
    private final Map<UUID, Long> remoteSpeakingUntilMs = new HashMap<>();
    private int handshakeRetryTicks = 0;
    private int handshakeAttempts = 0;
    private final Map<Integer, UUID> compatUuidByPeer = new HashMap<>();
    private final Map<UUID, AtomGroupState.GroupInfo> svcGroups = new LinkedHashMap<>();
    private final Map<String, CompatPayloads.SvcAddCategoryPayload> svcCategories = new LinkedHashMap<>();
    private final Map<UUID, UUID> svcPlayerGroups = new HashMap<>();
    private final java.util.Set<UUID> atomGroupMembers = new java.util.HashSet<>();
    private UUID svcActiveGroupId = null;
    private int nextCompatPeerId = 10000;
    private long compatRxPackets = 0;
    private long compatTxPackets = 0;
    private boolean wasCompatSpeaking = false;
    /** Per-peer SVC hearing radius (packet distance field; whisper packets carry the smaller radius). */
    private final Map<Integer, Float> compatRadiusByPeer = new HashMap<>();
    /** Peers heard via SVC GroupSoundPacket: always full volume, centered (like SVC). */
    private final java.util.Set<Integer> compatGroupPeers = new java.util.HashSet<>();
    private final Map<Integer, Float> cachedOcclusionByPeer = new HashMap<>();
    private volatile float cachedRoomSize = 0f;
    /** Server voiceChatDistance from the SVC secret payload (default 48). */
    private float svcVoiceChatDistance = 48f;
    private boolean svcAllowRecording = true;
    private int serverMaxVoiceDistance = 48;
    private int serverWhisperDistance = 16;
    private boolean serverAllowWhisper = true;
    private boolean serverAllowVideo = true;
    private int serverMaxVideoDistance = 32;
    private int serverMaxVideoFps = 30;
    private volatile boolean serverSyncedGroups = false;
    private final RemoteVideoManager remoteVideo = new RemoteVideoManager();
    // Receiver-side PLI tracking: consecutive decode failures per sender.
    private final Map<Integer, Integer> videoDecodeFailures = new HashMap<>();
    private final Map<Integer, Long> lastPeerPliMs = new HashMap<>();
    private final Map<Integer, Long> lastPeerDecodeErrLogMs = new HashMap<>();
    private long pliRequestsSent = 0L;
    // Transition logging for server pause / HW-encoder fallback (counters, not spam).
    private boolean lastVideoPausedState = false;
    private boolean lastHwDisabledState = false;
    private long videoPauseTransitions = 0L;
    private long hwDisabledTransitions = 0L;
    // TX-stuck diagnostics: last time an encoded webcam frame was actually sent.
    private volatile long lastVideoTxMs = System.currentTimeMillis();
    private volatile long lastVideoDiagLogMs = 0L;
    private final InWorldScreenRenderer inWorldScreens = new InWorldScreenRenderer();
    private final SoundPhysicsBridge soundPhysics = new SoundPhysicsBridge();
    private final Arena netArena = Arena.ofShared();
    private final MemorySegment txAudioScratch = netArena.allocate(4096);
    private final MemorySegment txVideoScratch = netArena.allocate(65536);
    // Background webcam encoding: the Rust codec pipeline is mutex-protected, but the
    // Rust client handle is not thread-safe, so only encoding moves off the tick thread
    // and encoded frames are sent by the tick thread on the next tick.
    private final MemorySegment encodeRgbaCopy = netArena.allocate(192 * 144 * 4);
    private final MemorySegment encodeOutCopy = netArena.allocate(65536);
    private final java.util.concurrent.ExecutorService videoEncodeExec =
            java.util.concurrent.Executors.newSingleThreadExecutor(runnable -> {
                Thread thread = new Thread(runnable, "atom-video-encode");
                thread.setDaemon(true);
                return thread;
            });
    private final java.util.concurrent.atomic.AtomicBoolean videoEncodeBusy =
            new java.util.concurrent.atomic.AtomicBoolean(false);
    private final Object cameraHandleLock = new Object();
    private volatile EncodedWebcamFrame pendingEncodedFrame;

    private record EncodedWebcamFrame(byte[] low, byte[] mid, int tsUs) {}

    private void stopWebcamSafely() {
        pendingEncodedFrame = null;
        synchronized (cameraHandleLock) {
            webcam.stop(client.nativeApi());
        }
    }

    private boolean startWebcamSafely() {
        pendingEncodedFrame = null;
        synchronized (cameraHandleLock) {
            return webcam.start(client.nativeApi(), config.cameraDeviceIndex, config.backgroundFaceMask);
        }
    }
    private int tickCounter = 0;
    private final WebcamTextureManager webcam = new WebcamTextureManager();
    private volatile boolean micTesting = false;
    private boolean micMutedBeforeDeafen = false;
    private volatile boolean pttActive = false;
    private volatile boolean whisperActive = false;
    private volatile long lastPttDownMs = 0L;
    private volatile long lastVadSpeakMs = 0L;
    private boolean webcamAutoInitTried = false;
    private boolean micMonitorAutoInitTried = false;
    private int lastFxFlags = -1;
    private boolean wasRadioTxActive = false;
    private float duckFactor = 1.0f;
    private volatile String lastError = "";

    public enum KeyAction {
        OPEN_UI("Меню Atom", InputConstants.KEY_V),
        TOGGLE_MUTE("Мут мікрофона", InputConstants.KEY_M),
        TOGGLE_DEAFEN("Вимкнути звук", InputConstants.KEY_H),
        TOGGLE_CAMERA("Камера ON/OFF", InputConstants.KEY_N),
        PUSH_TO_TALK("Рація (PTT)", InputConstants.KEY_CAPSLOCK),
        WHISPER("Шепіт", InputConstants.KEY_LALT);

        private final String label;
        private final int defaultKey;

        KeyAction(String label, int defaultKey) {
            this.label = label;
            this.defaultKey = defaultKey;
        }

        public String label() { return label; }
        public int defaultKey() { return defaultKey; }
    }

    private static final class ChordBinding {
        final KeyAction action;
        final KeyMapping vanilla;
        boolean prevDown = false;

        ChordBinding(KeyAction action, KeyMapping vanilla) {
            this.action = action;
            this.vanilla = vanilla;
        }
    }

    private final java.util.EnumMap<KeyAction, ChordBinding> bindings = new java.util.EnumMap<>(KeyAction.class);

    public static AtomFabricMod get() {
        return instance;
    }

    @Override
    public void onInitializeClient() {
        instance = this;
        Path gameDir = FabricLoader.getInstance().getGameDir();
        this.configFile = gameDir.resolve("config").resolve("atom.properties");
        this.config.load(this.configFile);
        this.soundPhysics.init();
        this.client = new AtomClientCore(gameDir);
        this.client.hud.denoiserMode = this.config.denoiserMode;
        this.client.hud.cameraEnabled = this.config.videoEnabled;

        KeyMapping.Category category = KeyMapping.Category.register(
                Identifier.fromNamespaceAndPath(MOD_ID, "category"));
        bindings.put(KeyAction.OPEN_UI, new ChordBinding(KeyAction.OPEN_UI,
                KeyMappingHelper.registerKeyMapping(new KeyMapping("key.atom.open_ui", InputConstants.KEY_V, category))));
        bindings.put(KeyAction.TOGGLE_MUTE, new ChordBinding(KeyAction.TOGGLE_MUTE,
                KeyMappingHelper.registerKeyMapping(new KeyMapping("key.atom.toggle_mute", InputConstants.KEY_M, category))));
        bindings.put(KeyAction.TOGGLE_DEAFEN, new ChordBinding(KeyAction.TOGGLE_DEAFEN,
                KeyMappingHelper.registerKeyMapping(new KeyMapping("key.atom.toggle_deafen", InputConstants.KEY_H, category))));
        bindings.put(KeyAction.TOGGLE_CAMERA, new ChordBinding(KeyAction.TOGGLE_CAMERA,
                KeyMappingHelper.registerKeyMapping(new KeyMapping("key.atom.toggle_camera", InputConstants.KEY_N, category))));
        bindings.put(KeyAction.PUSH_TO_TALK, new ChordBinding(KeyAction.PUSH_TO_TALK,
                KeyMappingHelper.registerKeyMapping(new KeyMapping("key.atom.push_to_talk", InputConstants.KEY_CAPSLOCK, category))));
        bindings.put(KeyAction.WHISPER, new ChordBinding(KeyAction.WHISPER,
                KeyMappingHelper.registerKeyMapping(new KeyMapping("key.atom.whisper", InputConstants.KEY_LALT, category))));

        HudElementRegistry.attachElementAfter(
                VanillaHudElements.CHAT,
                Identifier.fromNamespaceAndPath(MOD_ID, "hud_pill"),
                new AtomHudOverlay().asHudElement()
        );

        // Register native 3D above-head video RenderLayer on player avatars
        LivingEntityRenderLayerRegistrationCallback.EVENT.register((entityType, renderer, helper, context) -> {
            if (renderer instanceof AvatarRenderer<?> avatarRenderer) {
                helper.register(new HeadVideoRenderLayer(avatarRenderer));
            }
        });

        AtomPayloads.register();
        CompatPayloads.register(
                secret -> onSvcSecret(Minecraft.getInstance(), secret),
                this::onSvcAddGroup,
                this::onSvcRemoveGroup,
                this::onSvcJoinedGroup,
                this::onSvcPlayerStates,
                this::onPlasmoPacket,
                cat -> {
                    if (cat != null && cat.id() != null && !cat.id().isBlank()) {
                        svcCategories.put(cat.id(), cat);
                    }
                },
                rem -> {
                    if (rem != null && rem.id() != null) {
                        svcCategories.remove(rem.id());
                    }
                }
        );

        AtomVoiceClientApi.bindProvider(new AtomVoiceClientApi.Provider() {
            @Override public boolean isConnected() { return isVoiceConnected(); }
            @Override public String activeProtocol() { return client != null ? client.hud.activeProtocol : "NONE"; }
            @Override public boolean isLocalMuted() { return client != null && client.hud.micMuted; }
            @Override public boolean isLocalDeafened() { return client != null && client.hud.deafened; }
            @Override public boolean isLocalSpeaking() { return isSpeaking(); }
            @Override public float localVoiceLevel() { return pollLiveVuLevel(); }
            @Override public boolean isPlayerSpeaking(UUID playerUuid) {
                Long until = remoteSpeakingUntilMs.get(playerUuid);
                return until != null && System.currentTimeMillis() <= until;
            }
            @Override public boolean isPlayerConnected(UUID playerUuid) { return isPlayerVoiceConnected(playerUuid); }
            @Override public String activeGroupName() {
                AtomGroupState.GroupInfo g = groups.activeGroup();
                return g != null ? g.name() : "";
            }
        });

        ClientPlayNetworking.registerGlobalReceiver(SessionInitPayload.TYPE, (payload, context) ->
                context.client().execute(() -> onSessionInit(context.client(), payload)));
        ClientPlayNetworking.registerGlobalReceiver(PeerKeyPayload.TYPE, (payload, context) ->
                context.client().execute(() -> onPeerKey(payload)));
        ClientPlayNetworking.registerGlobalReceiver(GroupSyncPayload.TYPE, (payload, context) ->
                context.client().execute(() -> onGroupSync(payload)));

        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> {
            serverSyncedGroups = false;
            handshakeRetryTicks = 0;
            handshakeAttempts = 0;
            try {
                if (ClientPlayNetworking.canSend(ClientHelloPayload.TYPE)) {
                    ClientPlayNetworking.send(new ClientHelloPayload(1, computeLocalCodecCaps()));
                } else {
                    detectCompatProtocol();
                    if (CompatPayloads.canSendSvcRequest()) {
                        CompatPayloads.sendSvcRequestSecret();
                    } else if (CompatPayloads.canSendPlasmo()) {
                        CompatPayloads.sendPlasmoPlayerInfo();
                    }
                }
            } catch (Throwable ignored) {}
        });

        ClientPlayConnectionEvents.DISCONNECT.register((handler, mc) -> disconnectMultiplayer());

        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            if (nativeReady) {
                if (mc.player == null) {
                    if (webcam.isRunning()) {
                        stopWebcamSafely();
                    }
                    stopMicMonitor();
                    disconnectMultiplayer();
                    webcamAutoInitTried = false;
                    micMonitorAutoInitTried = false;
                    return;
                }
                if (!webcamAutoInitTried) {
                    webcamAutoInitTried = true;
                    if (isCameraEnabled() && isVideoSupportedOnServer() && !webcam.isRunning()) {
                        startWebcamSafely();
                    }
                }
                if (!micMonitorAutoInitTried) {
                    micMonitorAutoInitTried = true;
                    ensureMicMonitorRunning();
                }
                boolean needSelfTexture = (mc.gui.screen() instanceof AtomScreen)
                        || (mc.player != null && config.showOwnVideoInThirdPerson && !mc.options.getCameraType().isFirstPerson());
                boolean newCamFrame = webcam.tickUpload(client.nativeApi(), config.videoMaxFps, needSelfTexture);
                tickMultiplayer(mc, newCamFrame);
            }
            if (mc.player == null) {
                return;
            }
            boolean noScreen = (mc.gui.screen() == null);
            if (consumeAction(KeyAction.OPEN_UI, noScreen)) {
                if (!config.onboardingCompleted) {
                    mc.setScreenAndShow(new AtomOnboardingScreen(null));
                } else {
                    mc.setScreenAndShow(new AtomScreen(null));
                }
            }
            if (consumeAction(KeyAction.TOGGLE_MUTE, noScreen)) {
                toggleMicMute();
            }
            if (consumeAction(KeyAction.TOGGLE_DEAFEN, noScreen)) {
                toggleDeafen();
            }
            if (consumeAction(KeyAction.TOGGLE_CAMERA, noScreen) && isVideoSupportedOnServer()) {
                setCameraEnabled(!isCameraEnabled());
            }
            pollPttActive(mc);
            pollWhisperActive();
        });

        try {
            if (Files.isRegularFile(client.localCorePath())) {
                boolean fromCache = client.initLocalOrDownload();
                finishNativeInit(client.nativeApi(), fromCache);
            } else {
                // Downloading the native engine can take tens of seconds; never block
                // game startup on it. Tick handlers already gate on nativeReady.
                Thread initThread = new Thread(() -> {
                    try {
                        client.initCore();
                        finishNativeInit(client.nativeApi(), false);
                    } catch (Throwable t) {
                        nativeReady = false;
                        lastError = t.getClass().getSimpleName();
                        System.out.println("[Atom] Native engine download/init failed: " + t);
                    }
                }, "atom-native-init");
                initThread.setDaemon(true);
                initThread.start();
            }
        } catch (Throwable t) {
            this.nativeReady = false;
            this.lastError = t.getClass().getSimpleName();
            System.out.println("[Atom] Native engine unavailable during test init: "
                    + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }

    private void finishNativeInit(AtomNative api, boolean fromCache) throws Throwable {
        api.videoSetHwEncode(config.hardwareVideoEncode);
        api.videoSetPreferAv1(config.preferAv1);
        api.videoSetPreferAv1Decode(config.preferAv1Decode);
        int proto = api.protocolVersion();
        this.abiVersion = api.abiVersion();
        refreshDevices();
        this.nativeReady = true;

        MemorySegment sfu = api.sfuStart(0);
        int sfuPort = 0;
        if (!sfu.equals(MemorySegment.NULL)) {
            sfuPort = api.sfuLocalPort(sfu);
            api.sfuStop(sfu);
        }

        System.out.println("[Atom] Initialized successfully (source="
                + (fromCache ? "local-cache" : "github-release")
                + ", proto=v" + proto
                + ", abi=v" + this.abiVersion
                + ", audioDevs=" + inputDevices.size() + "/" + outputDevices.size()
                + ", cameras=" + cameraDevices.size()
                + ", sfuSelfTestPort=" + sfuPort + ")");
    }

    public void refreshDevices() {
        inputDevices.clear();
        outputDevices.clear();
        cameraDevices.clear();
        AtomNative api = client.nativeApi();
        if (api == null) return;
        try {
            int inCount = api.audioInputDeviceCount();
            for (int i = 0; i < inCount; i++) {
                inputDevices.add(api.audioInputDeviceName(i));
            }
            int outCount = api.audioOutputDeviceCount();
            for (int i = 0; i < outCount; i++) {
                outputDevices.add(api.audioOutputDeviceName(i));
            }
            int camCount = api.cameraDeviceCount();
            for (int i = 0; i < camCount; i++) {
                cameraDevices.add(api.cameraDeviceName(i));
            }
            if (config.inputDeviceIndex >= inputDevices.size()) config.inputDeviceIndex = -1;
            if (config.outputDeviceIndex >= outputDevices.size()) config.outputDeviceIndex = -1;
            if (config.cameraDeviceIndex >= cameraDevices.size()) config.cameraDeviceIndex = -1;
        } catch (Throwable ignored) {}
    }

    public String currentInputDeviceLabel() {
        if (config.inputDeviceIndex < 0 || config.inputDeviceIndex >= inputDevices.size()) return I18n.tr("За замовч.");
        return inputDevices.get(config.inputDeviceIndex);
    }

    public String currentOutputDeviceLabel() {
        if (config.outputDeviceIndex < 0 || config.outputDeviceIndex >= outputDevices.size()) return I18n.tr("За замовч.");
        return outputDevices.get(config.outputDeviceIndex);
    }

    public String currentCameraLabel() {
        if (cameraDevices.isEmpty() || config.cameraDeviceIndex < 0 || config.cameraDeviceIndex >= cameraDevices.size()) {
            return I18n.tr("За замовч.");
        }
        return cameraDevices.get(config.cameraDeviceIndex);
    }

    public List<String> inputDevices() {
        return java.util.Collections.unmodifiableList(inputDevices);
    }

    public List<String> outputDevices() {
        return java.util.Collections.unmodifiableList(outputDevices);
    }

    public List<String> cameraDevices() {
        return java.util.Collections.unmodifiableList(cameraDevices);
    }

    public void selectInputDevice(int index) {
        if (index < -1 || index >= inputDevices.size()) index = -1;
        config.inputDeviceIndex = index;
        if (!loopbackHandle.equals(MemorySegment.NULL)) {
            boolean wasTesting = micTesting;
            stopMicMonitor();
            ensureMicMonitorRunning();
            micTesting = wasTesting;
            syncLoopbackParams();
        }
        saveConfig();
    }

    public void selectOutputDevice(int index) {
        if (index < -1 || index >= outputDevices.size()) index = -1;
        config.outputDeviceIndex = index;
        if (!loopbackHandle.equals(MemorySegment.NULL)) {
            boolean wasTesting = micTesting;
            stopMicMonitor();
            ensureMicMonitorRunning();
            micTesting = wasTesting;
            syncLoopbackParams();
        }
        saveConfig();
    }

    public void selectCameraDevice(int index) {
        if (index < -1 || index >= cameraDevices.size()) index = -1;
        config.cameraDeviceIndex = index;
        if (isCameraEnabled() && nativeReady && client.nativeApi() != null) {
            startWebcamSafely();
        }
        saveConfig();
    }

    public boolean isCameraEnabled() {
        return config.videoEnabled || client.hud.cameraEnabled;
    }

    public boolean isVideoSupportedOnServer() {
        if (config.disableAllVideo) return false;
        if (client == null) return true;
        String proto = client.hud.activeProtocol;
        if ("SVC".equals(proto) || "PLASMO".equals(proto)) return false;
        if (!udpClientHandle.equals(MemorySegment.NULL) && !serverAllowVideo) return false;
        return true;
    }

    public boolean isRecordingAllowed() {
        if (client != null && "SVC".equals(client.hud.activeProtocol)) {
            return svcAllowRecording;
        }
        return true;
    }

    public boolean startRecording(Path dir) {
        if (!isRecordingAllowed()) {
            lastError = I18n.tr("Запис заборонено сервером");
            return false;
        }
        if (loopbackHandle.equals(MemorySegment.NULL) || client == null || client.nativeApi() == null) {
            return false;
        }
        return client.nativeApi().loopbackStartRecording(loopbackHandle, dir);
    }

    public void stopRecording() {
        if (loopbackHandle.equals(MemorySegment.NULL) || client == null || client.nativeApi() == null) {
            return;
        }
        client.nativeApi().loopbackStopRecording(loopbackHandle);
    }

    public boolean isRecording() {
        if (loopbackHandle.equals(MemorySegment.NULL) || client == null || client.nativeApi() == null) {
            return false;
        }
        return client.nativeApi().loopbackIsRecording(loopbackHandle);
    }

    public boolean toggleRecording() {
        if (isRecording()) {
            stopRecording();
            return false;
        }
        Path dir = FabricLoader.getInstance().getGameDir()
                .resolve("atom_recordings")
                .resolve("session-" + System.currentTimeMillis());
        return startRecording(dir);
    }

    public boolean isEntityMuted(int entityId) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return false;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return false;
        return config.mutedPlayers.contains(p.getUUID());
    }

    public boolean isEntityVoiceConnected(int entityId) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return false;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return false;
        return isPlayerVoiceConnected(p.getUUID());
    }

    public int entityNameWidthPx(int entityId) {
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.level == null || mc.font == null) return 48;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return 48;
        return mc.font.width(p.getDisplayName());
    }

    public record GroupMemberHudEntry(UUID uuid, String name, boolean speaking) {}

    public List<GroupMemberHudEntry> activeGroupMemberHudList() {
        AtomGroupState.GroupInfo active = groups.activeGroup();
        if (active == null) return List.of();
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.player == null) return List.of();
        Map<UUID, String> namesById = new HashMap<>();
        namesById.put(mc.player.getUUID(), mc.player.getName().getString());
        if (mc.getConnection() != null) {
            for (var info : mc.getConnection().getOnlinePlayers()) {
                namesById.put(info.getProfile().id(), info.getProfile().name());
            }
        }
        List<GroupMemberHudEntry> out = new ArrayList<>();
        long now = System.currentTimeMillis();
        if (!compatClientHandle.equals(MemorySegment.NULL) && svcActiveGroupId != null) {
            for (Map.Entry<UUID, UUID> e : svcPlayerGroups.entrySet()) {
                if (svcActiveGroupId.equals(e.getValue())) {
                    UUID id = e.getKey();
                    boolean sp = id.equals(mc.player.getUUID())
                            ? isSpeaking()
                            : (remoteSpeakingUntilMs.getOrDefault(id, 0L) > now);
                    out.add(new GroupMemberHudEntry(id, namesById.getOrDefault(id, id.toString().substring(0, 8)), sp));
                }
            }
        } else {
            for (UUID id : atomGroupMembers) {
                boolean sp = id.equals(mc.player.getUUID())
                        ? isSpeaking()
                        : (remoteSpeakingUntilMs.getOrDefault(id, 0L) > now);
                out.add(new GroupMemberHudEntry(id, namesById.getOrDefault(id, id.toString().substring(0, 8)), sp));
            }
        }
        if (out.isEmpty()) {
            out.add(new GroupMemberHudEntry(mc.player.getUUID(), mc.player.getName().getString(), isSpeaking()));
        }
        out.sort((a, b) -> a.name().compareToIgnoreCase(b.name()));
        return out;
    }

    public void invitePlayerToGroup(String playerName) {
        if (playerName == null || playerName.isBlank()) return;
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.getConnection() == null) return;
        String clean = playerName.trim();
        // Never interpolate unvalidated (potentially server-supplied) names into a command.
        if (!clean.matches("[A-Za-z0-9_]{3,16}")) return;
        if (!compatClientHandle.equals(MemorySegment.NULL)) {
            mc.getConnection().sendCommand("voicechat invite " + clean);
        } else {
            mc.getConnection().sendCommand("atom invite " + clean);
        }
    }

    public AtomMigration.MigrationResult importFromSvc() {
        Path gameDir = FabricLoader.getInstance().getGameDir();
        AtomMigration.MigrationResult res = AtomMigration.importFromSvc(gameDir, config);
        if (res.success()) {
            if (client != null) client.hud.denoiserMode = config.denoiserMode;
            syncLoopbackParams();
            saveConfig();
        }
        return res;
    }

    public AtomMigration.MigrationResult importFromPlasmo() {
        Path gameDir = FabricLoader.getInstance().getGameDir();
        AtomMigration.MigrationResult res = AtomMigration.importFromPlasmo(gameDir, config);
        if (res.success()) {
            if (client != null) client.hud.denoiserMode = config.denoiserMode;
            syncLoopbackParams();
            saveConfig();
        }
        return res;
    }

    private void sendCameraOffSignal() {
        // Never signal "camera off" while the camera is (again) enabled: setCameraEnabled
        // also reaches this path when enabling without the native engine ready.
        if (config.videoEnabled) return;
        if (client == null || client.nativeApi() == null || udpClientHandle.equals(MemorySegment.NULL)) return;
        try {
            byte[] sig = RemoteVideoManager.CAMERA_OFF_SENTINEL;
            MemorySegment.copy(sig, 0, txVideoScratch, ValueLayout.JAVA_BYTE, 0L, sig.length);
            int tsUs = (int) (System.nanoTime() / 1000L);
            for (int i = 0; i < 2; i++) {
                client.nativeApi().clientSendVideoFrame(
                        udpClientHandle,
                        AtomHandshake.VIDEO_CODEC_H264,
                        AtomHandshake.SPATIAL_LOW,
                        AtomHandshake.TEMPORAL_7_5_FPS,
                        true, tsUs, txVideoScratch, sig.length
                );
            }
        } catch (Throwable ignored) {}
    }

    public void setAllVideoDisabled(boolean disabled) {
        config.disableAllVideo = disabled;
        if (disabled) {
            setCameraEnabled(false);
            remoteVideo.clearAllVideo(client != null ? client.nativeApi() : null);
        }
        saveConfig();
    }

    public void setCameraEnabled(boolean enabled) {
        if (enabled && config.disableAllVideo) {
            enabled = false;
        }
        config.videoEnabled = enabled;
        client.hud.cameraEnabled = enabled;
        if (enabled) lastVideoTxMs = System.currentTimeMillis();
        if (enabled && nativeReady && client.nativeApi() != null) {
            if (!startWebcamSafely()) {
                lastError = webcam.statusText();
            } else {
                lastError = "";
            }
        } else {
            stopWebcamSafely();
            sendCameraOffSignal();
            if (enabled && !nativeReady) {
                lastError = "Rust engine offline";
            }
        }
        saveConfig();
    }

    public void setFaceMask(boolean enabled) {
        config.backgroundFaceMask = enabled;
        webcam.setFaceMask(client.nativeApi(), enabled);
        saveConfig();
    }

    public boolean canTestMic() {
        return nativeReady && client != null;
    }

    public void toggleMicMute() {
        if (client == null || client.hud.deafened) {
            return;
        }
        client.hud.micMuted = !client.hud.micMuted;
        syncLoopbackParams();
    }

    public void toggleDeafen() {
        if (client == null) {
            return;
        }
        if (!client.hud.deafened) {
            micMutedBeforeDeafen = client.hud.micMuted;
            client.hud.deafened = true;
            client.hud.micMuted = true;
        } else {
            client.hud.deafened = false;
            client.hud.micMuted = micMutedBeforeDeafen;
        }
        syncLoopbackParams();
    }

    public void toggleMicTest() {
        if (micTesting) {
            micTesting = false;
            syncLoopbackParams();
        } else {
            if (!canTestMic()) {
                return;
            }
            ensureMicMonitorRunning();
            if (!loopbackHandle.equals(MemorySegment.NULL)) {
                micTesting = true;
                syncLoopbackParams();
            }
        }
    }

    private void ensureMicMonitorRunning() {
        if (!nativeReady || client.nativeApi() == null || !loopbackHandle.equals(MemorySegment.NULL)) {
            return;
        }
        try {
            MemorySegment h = client.nativeApi().loopbackStart(config.inputDeviceIndex, config.outputDeviceIndex);
            if (h.equals(MemorySegment.NULL)) {
                lastError = I18n.tr("Не вдалося відкрити мікро");
                return;
            }
            loopbackHandle = h;
            lastError = "";
            syncLoopbackParams();
            System.out.println("[Atom] Live mic VAD monitor started (in=" + currentInputDeviceLabel()
                    + ", out=" + currentOutputDeviceLabel() + ")");
        } catch (Throwable t) {
            lastError = t.getClass().getSimpleName();
            System.out.println("[Atom] Mic monitor failed: " + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }

    public void stopMicTest() {
        micTesting = false;
        syncLoopbackParams();
    }

    private void stopMicMonitor() {
        if (client != null && client.nativeApi() != null && !loopbackHandle.equals(MemorySegment.NULL)) {
            try {
                client.nativeApi().loopbackStop(loopbackHandle);
                System.out.println("[Atom] Mic monitor stopped");
            } catch (Throwable ignored) {}
        }
        loopbackHandle = MemorySegment.NULL;
        micTesting = false;
    }

    public void syncLoopbackParams() {
        if (loopbackHandle.equals(MemorySegment.NULL) || client.nativeApi() == null) return;
        try {
            boolean rnnoise = config.denoiserMode != AtomHudState.DenoiserMode.OFF;
            boolean pttBlocked = config.pushToTalk && !pttActive;
            // Allow local mic testing even when muted or fully deafened (network TX still checks mute/deafen)
            boolean muted = !micTesting && (client.hud.micMuted || client.hud.deafened || pttBlocked);
            // Master volume gates REMOTE peers and must always be the configured
            // value. Self-hearing (mic monitoring) is gated separately and only
            // during the explicit "Тест мікро" test. Previously outVol=0 outside
            // the test silenced every remote player in the native mixer.
            client.nativeApi().loopbackSetParams(loopbackHandle, config.microphoneGain, config.masterVolume, rnnoise, muted);
            client.nativeApi().loopbackSetMonitor(loopbackHandle, micTesting);
            client.nativeApi().loopbackSetAgc(loopbackHandle, config.agcEnabled);
            boolean opus = !compatClientHandle.equals(MemorySegment.NULL) || !udpClientHandle.equals(MemorySegment.NULL);
            client.nativeApi().loopbackSetOpusMode(loopbackHandle, opus);
        } catch (Throwable ignored) {}
    }

    public boolean pollUiAnimState(float dtSec, float voiceStrength, boolean micMutedOnly, boolean deafened, float[] out4) {
        if (client == null || client.nativeApi() == null) return false;
        return client.nativeApi().uiPollState(loopbackHandle, dtSec, voiceStrength, micMutedOnly, deafened, out4);
    }

    public float pollLiveVuLevel() {
        if (!micTesting && client != null && (client.hud.micMuted || client.hud.deafened)) return 0f;
        if (loopbackHandle.equals(MemorySegment.NULL) || client.nativeApi() == null) return 0f;
        try {
            return client.nativeApi().loopbackLevel(loopbackHandle);
        } catch (Throwable t) {
            return 0f;
        }
    }

    public float pollSpeechProbability() {
        if (!micTesting && client != null && (client.hud.micMuted || client.hud.deafened)) return 0f;
        if (loopbackHandle.equals(MemorySegment.NULL) || client.nativeApi() == null) return 0f;
        try {
            return client.nativeApi().loopbackSpeechProb(loopbackHandle);
        } catch (Throwable t) {
            return 1f;
        }
    }

    public void resetConfig() {
        config.resetToDefaults();
        client.hud.denoiserMode = config.denoiserMode;
        setCameraEnabled(config.videoEnabled);
        syncLoopbackParams();
        saveConfig();
    }

    private String rawChord(KeyAction action) {
        return switch (action) {
            case OPEN_UI -> config.keyOpenUi;
            case TOGGLE_MUTE -> config.keyToggleMute;
            case TOGGLE_DEAFEN -> config.keyToggleDeafen;
            case TOGGLE_CAMERA -> config.keyToggleCamera;
            case PUSH_TO_TALK -> config.keyPushToTalk;
            case WHISPER -> config.keyWhisper;
        };
    }

    private void setRawChord(KeyAction action, String value) {
        String v = value == null ? "" : value;
        switch (action) {
            case OPEN_UI -> config.keyOpenUi = v;
            case TOGGLE_MUTE -> config.keyToggleMute = v;
            case TOGGLE_DEAFEN -> config.keyToggleDeafen = v;
            case TOGGLE_CAMERA -> config.keyToggleCamera = v;
            case PUSH_TO_TALK -> config.keyPushToTalk = v;
            case WHISPER -> config.keyWhisper = v;
        }
    }

    private static boolean isModifierKey(InputConstants.Key key) {
        if (key == null || key.getType() != McCompat.keyTypeKeyboard()) return false;
        int c = key.getValue();
        return c == InputConstants.KEY_LCONTROL || c == InputConstants.KEY_RCONTROL
                || c == InputConstants.KEY_LSHIFT || c == InputConstants.KEY_RSHIFT
                || c == InputConstants.KEY_LALT || c == InputConstants.KEY_RALT
                || c == McCompat.KEY_LWIN_CODE || c == McCompat.KEY_RWIN_CODE;
    }

    private List<InputConstants.Key> parseChord(KeyAction action) {
        String raw = rawChord(action);
        if (raw == null || raw.isBlank()) return List.of();
        if ("NONE".equalsIgnoreCase(raw.trim())) return List.of();
        List<InputConstants.Key> list = new ArrayList<>();
        for (String part : raw.split("\\+")) {
            String trimmed = part.trim();
            if (trimmed.isEmpty()) continue;
            try {
                InputConstants.Key k = InputConstants.getKey(trimmed);
                if (k != null && !k.equals(InputConstants.UNKNOWN) && !list.contains(k)) {
                    list.add(k);
                }
            } catch (Throwable ignored) {}
        }
        return list;
    }

    private boolean isKeyDown(InputConstants.Key key, KeyMapping vanilla) {
        if (key == null || key.equals(InputConstants.UNKNOWN)) return false;
        try {
            if (key.getType() == McCompat.keyTypeKeyboard()) {
                return McCompat.isKeyDown(key.getValue());
            }
            if (vanilla != null && key.equals(KeyMappingHelper.getBoundKeyOf(vanilla))) {
                return vanilla.isDown();
            }
            return McCompat.isMouseButtonDown(Minecraft.getInstance(), key.getValue());
        } catch (Throwable t) {
            return false;
        }
    }

    private boolean consumeAction(KeyAction action, boolean noScreen) {
        ChordBinding b = bindings.get(action);
        if (b == null) return false;
        String raw = rawChord(action);
        if ("NONE".equalsIgnoreCase(raw)) {
            while (b.vanilla.consumeClick()) {}
            b.prevDown = false;
            return false;
        }
        List<InputConstants.Key> chord = parseChord(action);
        if (chord.size() <= 1) {
            b.prevDown = false;
            return b.vanilla.consumeClick();
        }
        while (b.vanilla.consumeClick()) {}
        if (!noScreen) {
            b.prevDown = false;
            return false;
        }
        boolean allDown = true;
        for (InputConstants.Key k : chord) {
            if (!isKeyDown(k, b.vanilla)) {
                allDown = false;
                break;
            }
        }
        boolean triggered = allDown && !b.prevDown;
        b.prevDown = allDown;
        return triggered;
    }

    public String actionBindLabel(KeyAction action) {
        String raw = rawChord(action);
        if ("NONE".equalsIgnoreCase(raw)) return I18n.tr("Не признач.");
        List<InputConstants.Key> chord = parseChord(action);
        if (!chord.isEmpty()) {
            StringBuilder sb = new StringBuilder();
            for (InputConstants.Key k : chord) {
                if (!sb.isEmpty()) sb.append(" + ");
                sb.append(k.getDisplayName().getString());
            }
            return sb.toString();
        }
        ChordBinding b = bindings.get(action);
        if (b == null) return I18n.tr("Не признач.");
        try {
            return b.vanilla.getTranslatedKeyMessage().getString();
        } catch (Throwable t) {
            return I18n.tr("Не признач.");
        }
    }

    public void setActionChord(KeyAction action, List<InputConstants.Key> keys) {
        ChordBinding b = bindings.get(action);
        if (b == null) return;
        List<InputConstants.Key> sorted = new ArrayList<>();
        for (InputConstants.Key k : keys) {
            if (isModifierKey(k) && !sorted.contains(k)) sorted.add(k);
        }
        for (InputConstants.Key k : keys) {
            if (!isModifierKey(k) && !sorted.contains(k)) sorted.add(k);
        }
        if (sorted.size() > 3) {
            sorted = sorted.subList(0, 3);
        }
        if (sorted.isEmpty()) {
            setRawChord(action, "NONE");
            try {
                b.vanilla.setKey(InputConstants.UNKNOWN);
                KeyMapping.resetMapping();
            } catch (Throwable ignored) {}
        } else {
            StringBuilder sb = new StringBuilder();
            for (InputConstants.Key k : sorted) {
                if (!sb.isEmpty()) sb.append('+');
                sb.append(k.getName());
            }
            setRawChord(action, sb.toString());
            // Sync last key (typically the main key or Mouse 4/5) to vanilla KeyMapping for SDL3 mouse tracking
            try {
                b.vanilla.setKey(sorted.get(sorted.size() - 1));
                KeyMapping.resetMapping();
            } catch (Throwable ignored) {}
        }
        saveConfig();
        try { Minecraft.getInstance().options.save(); } catch (Throwable ignored) {}
    }

    public void resetActionBind(KeyAction action) {
        ChordBinding b = bindings.get(action);
        if (b == null) return;
        setRawChord(action, "");
        try {
            b.vanilla.setKey(McCompat.keyTypeKeyboard().getOrCreate(action.defaultKey()));
            KeyMapping.resetMapping();
        } catch (Throwable ignored) {}
        saveConfig();
        try { Minecraft.getInstance().options.save(); } catch (Throwable ignored) {}
    }

    public void saveConfig() {
        if (configFile != null) config.save(configFile);
    }

    public AtomClientCore client() { return client; }
    public AtomConfig config() { return config; }
    public AtomGroupState groupState() { return groups; }
    public boolean isNativeReady() { return nativeReady; }
    public boolean isSoundPhysicsActive() { return soundPhysics.isActive(); }
    public boolean isMicTesting() { return micTesting; }
    /**
     * Direct hardware key polling (sub-millisecond latency) with a configurable release tail
     * so the last syllable is never clipped when releasing Push-to-Talk.
     */
    private boolean pollPttActive(net.minecraft.client.Minecraft mc) {
        ChordBinding b = bindings.get(KeyAction.PUSH_TO_TALK);
        if (b == null) return false;
        String raw = rawChord(KeyAction.PUSH_TO_TALK);
        boolean down = false;
        if (!"NONE".equalsIgnoreCase(raw)) {
            List<InputConstants.Key> chord = parseChord(KeyAction.PUSH_TO_TALK);
            if (chord.size() >= 2) {
                down = true;
                for (InputConstants.Key k : chord) {
                    if (!isKeyDown(k, b.vanilla)) {
                        down = false;
                        break;
                    }
                }
            } else {
                try {
                    InputConstants.Key bound = KeyMappingHelper.getBoundKeyOf(b.vanilla);
                    if (bound != null && bound.getType() == McCompat.keyTypeKeyboard()) {
                        int code = bound.getValue();
                        boolean isPrintable = code >= InputConstants.KEY_SPACE && code <= InputConstants.KEY_Z;
                        if (code > 0 && (!isPrintable || b.vanilla.isDown())) {
                            down = McCompat.isKeyDown(code);
                        }
                    } else {
                        down = b.vanilla.isDown();
                    }
                } catch (Throwable t) {
                    down = b.vanilla.isDown();
                }
            }
        }
        long now = System.currentTimeMillis();
        if (down) {
            lastPttDownMs = now;
        }
        boolean next = down || (lastPttDownMs > 0L && (now - lastPttDownMs) <= Math.max(0, config.pttHoldMs));
        if (next != pttActive) {
            pttActive = next;
            if (config.pushToTalk) {
                syncLoopbackParams();
            }
        }
        return next;
    }

    private boolean pollWhisperActive() {
        ChordBinding b = bindings.get(KeyAction.WHISPER);
        if (b == null) return false;
        String raw = rawChord(KeyAction.WHISPER);
        boolean down = false;
        if (!"NONE".equalsIgnoreCase(raw)) {
            List<InputConstants.Key> chord = parseChord(KeyAction.WHISPER);
            if (chord.size() >= 2) {
                down = true;
                for (InputConstants.Key k : chord) {
                    if (!isKeyDown(k, b.vanilla)) {
                        down = false;
                        break;
                    }
                }
            } else {
                try {
                    InputConstants.Key bound = KeyMappingHelper.getBoundKeyOf(b.vanilla);
                    if (bound != null && bound.getType() == McCompat.keyTypeKeyboard()) {
                        int code = bound.getValue();
                        boolean isPrintable = code >= InputConstants.KEY_SPACE && code <= InputConstants.KEY_Z;
                        if (code > 0 && (!isPrintable || b.vanilla.isDown())) {
                            down = McCompat.isKeyDown(code);
                        }
                    } else {
                        down = b.vanilla.isDown();
                    }
                } catch (Throwable t) {
                    down = b.vanilla.isDown();
                }
            }
        }
        if (!serverAllowWhisper && !udpClientHandle.equals(MemorySegment.NULL)) {
            whisperActive = false;
            if (client != null) client.hud.whispering = false;
            return false;
        }
        whisperActive = down;
        if (client != null) {
            client.hud.whispering = down;
        }
        return down;
    }

    public boolean isSpeaking() {
        if (client == null || client.hud.micMuted || client.hud.deafened) return false;
        net.minecraft.client.Minecraft mc = net.minecraft.client.Minecraft.getInstance();
        if (config.pushToTalk) {
            return pollPttActive(mc);
        }
        long now = System.currentTimeMillis();
        float vu = pollLiveVuLevel();
        if (!config.voiceActivationAuto) {
            // Threshold mode: trigger purely on VU threshold (never blocked by RNNoise)
            if (vu >= config.vadThreshold) {
                lastVadSpeakMs = now;
                return true;
            }
            return lastVadSpeakMs > 0L && (now - lastVadSpeakMs) <= 240L;
        }
        // Auto mode: relax neural gate for pre-denoised mics (NVIDIA Broadcast / Krisp)
        // and allow clear strong speech (vu >= 0.055) even if RNNoise prob lags.
        if ((vu >= 0.015f && pollSpeechProbability() >= 0.30f) || vu >= 0.055f) {
            lastVadSpeakMs = now;
            return true;
        }
        // Smooth 240 ms VAD hangover so the indicator doesn't stutter between words
        return lastVadSpeakMs > 0L && (now - lastVadSpeakMs) <= 240L;
    }

    /** Normalized speaking intensity (0..1) driving dynamic HUD glow strength. */
    public float liveVoiceStrength() {
        if (!isSpeaking()) return 0.0f;
        float vu = pollLiveVuLevel();
        if (config.pushToTalk && vu < config.vadThreshold) {
            return 0.55f; // clear gentle glow while holding PTT even before loud speech
        }
        float norm = vu / Math.max(0.05f, config.vadThreshold * 2.5f);
        return Math.max(0.35f, Math.min(1.0f, norm));
    }
    public String lastError() { return lastError; }
    public int abiVersion() { return abiVersion; }
    public int audioInCount() { return inputDevices.size(); }
    public int audioOutCount() { return outputDevices.size(); }
    public int cameraCount() { return cameraDevices.size(); }
    public RemoteVideoManager remoteVideo() { return remoteVideo; }
    public InWorldScreenRenderer inWorldScreens() { return inWorldScreens; }

    public boolean isEntityVideoHidden(int entityId) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return false;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return false;
        return config.hiddenVideoPlayers.contains(p.getUUID());
    }

    public boolean isEntitySpeaking(int entityId) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return false;
        if (!(mc.level.getEntity(entityId) instanceof Player p)) return false;
        Long until = remoteSpeakingUntilMs.get(p.getUUID());
        return until != null && System.currentTimeMillis() <= until;
    }

    public void createGroup(String name, String password) {
        createGroup(name, password, AtomGroupState.GroupType.NORMAL);
    }

    public void createGroup(String name, String password, AtomGroupState.GroupType type) {
        AtomGroupState.GroupType gt = type == null ? AtomGroupState.GroupType.NORMAL : type;
        String cleanName = (name == null || name.isBlank()) ? ("Group " + (groups.listGroups().size() + 1)) : name.trim();
        if (!compatClientHandle.equals(MemorySegment.NULL) && CompatPayloads.isSvcRegistered()) {
            CompatPayloads.sendSvcCreateGroup(cleanName, password, gt.code());
            return;
        }
        if (serverSyncedGroups && !udpClientHandle.equals(MemorySegment.NULL)) {
            try {
                ClientPlayNetworking.send(new GroupActionPayload(GroupActionPayload.OP_CREATE, "", cleanName, password, gt.code()));
                return;
            } catch (Throwable ignored) {}
        }
        groups.createGroup(cleanName, password, gt);
    }

    public boolean joinGroup(String groupId, String password) {
        if (!compatClientHandle.equals(MemorySegment.NULL) && CompatPayloads.isSvcRegistered()) {
            try {
                CompatPayloads.sendSvcJoinGroup(UUID.fromString(groupId), password);
                return true;
            } catch (IllegalArgumentException ignored) {}
        }
        if (serverSyncedGroups && !udpClientHandle.equals(MemorySegment.NULL)) {
            try {
                ClientPlayNetworking.send(new GroupActionPayload(GroupActionPayload.OP_JOIN, groupId, "", password, (short) 0));
                return true;
            } catch (Throwable ignored) {}
        }
        return groups.joinGroup(groupId, password);
    }

    public void leaveGroup() {
        if (!compatClientHandle.equals(MemorySegment.NULL) && CompatPayloads.isSvcRegistered()) {
            CompatPayloads.sendSvcLeaveGroup();
            return;
        }
        if (serverSyncedGroups && !udpClientHandle.equals(MemorySegment.NULL)) {
            try {
                ClientPlayNetworking.send(new GroupActionPayload(GroupActionPayload.OP_LEAVE, "", "", "", (short) 0));
                return;
            } catch (Throwable ignored) {}
        }
        groups.leaveGroup();
    }

    private static String resolveServerHost(Minecraft mc) {
        try {
            if (mc != null && mc.getConnection() != null && mc.getConnection().getConnection() != null) {
                SocketAddress sa = mc.getConnection().getConnection().getRemoteAddress();
                if (sa instanceof InetSocketAddress isa && isa.getAddress() != null) {
                    String ip = isa.getAddress().getHostAddress();
                    if (ip != null && !ip.isBlank()) {
                        return ip;
                    }
                }
            }
        } catch (Throwable ignored) {}
        if (mc != null) {
            ServerData data = mc.getCurrentServer();
            if (data != null && data.ip != null && !data.ip.isBlank()) {
                String raw = data.ip.trim();
                if (raw.startsWith("[")) {
                    int end = raw.indexOf(']');
                    if (end > 1) return raw.substring(1, end);
                }
                int colon = raw.lastIndexOf(':');
                return (colon > 0 && raw.indexOf(':') == colon) ? raw.substring(0, colon) : raw;
            }
        }
        return "127.0.0.1";
    }

    private void onSessionInit(Minecraft mc, SessionInitPayload init) {
        disconnectMultiplayer();
        if (!nativeReady || client == null || client.nativeApi() == null) return;
        String host = init.udpHost();
        if (host == null || host.isBlank()) {
            host = resolveServerHost(mc);
        }
        try {
            MemorySegment h = client.nativeApi().clientCreateAddr(
                    host, init.udpPort(), init.senderId(), init.mediaKey(), init.controlKey(), AtomHandshake.UNIVERSAL_BASELINE);
            if (!h.equals(MemorySegment.NULL)) {
                this.udpClientHandle = h;
                this.serverMaxVoiceDistance = Math.max(4, init.maxVoiceDistance());
                this.serverWhisperDistance = Math.max(2, init.whisperDistance());
                this.serverAllowWhisper = init.allowWhisper();
                this.serverAllowVideo = init.allowVideo();
                this.serverMaxVideoDistance = Math.max(4, init.maxVideoDistance());
                this.serverMaxVideoFps = Math.max(5, Math.min(60, init.maxVideoFps()));
                this.client.hud.activeProtocol = "ATOM";
                this.client.hud.udpEndpoint = host + ":" + init.udpPort();
                this.client.hud.udpConnected = true;
                if (!serverAllowVideo && webcam.isRunning()) {
                    stopWebcamSafely();
                }
                if (!loopbackHandle.equals(MemorySegment.NULL)) {
                    client.nativeApi().loopbackSetOpusMode(loopbackHandle, true);
                }
                client.nativeApi().clientSendKeepalive(h);
                System.out.println("[Atom] Connected UDP to " + host + ":" + init.udpPort() + " (senderId=" + init.senderId() + ", Opus+DTX)");
            }
        } catch (Throwable t) {
            System.out.println("[Atom] UDP connect failed: " + t.getMessage());
        }
    }

    private void onPeerKey(PeerKeyPayload pk) {
        if (!nativeReady || client == null || client.nativeApi() == null) return;
        AtomNative api = client.nativeApi();
        if (pk.removed()) {
            remoteVideo.removePeer(pk.peerId());
            remoteVoiceConnected.remove(pk.playerUuid());
            if (!udpClientHandle.equals(MemorySegment.NULL)) {
                try { api.clientRemovePeerKey(udpClientHandle, pk.peerId()); } catch (Throwable ignored) {}
            }
            if (!loopbackHandle.equals(MemorySegment.NULL)) {
                try { api.loopbackRemovePeer(loopbackHandle, pk.peerId()); } catch (Throwable ignored) {}
            }
        } else {
            remoteVideo.registerPeer(pk.peerId(), pk.playerUuid(), pk.playerName());
            remoteVoiceConnected.put(pk.playerUuid(), true);
            if (!udpClientHandle.equals(MemorySegment.NULL)) {
                try { api.clientAddPeerKey(udpClientHandle, pk.peerId(), pk.mediaKey()); } catch (Throwable ignored) {}
            }
            if (!loopbackHandle.equals(MemorySegment.NULL)) {
                // Prevent newly-joined peers far outside entity tracking range from playing
                // at default volume=1.0 before the next runSceneScanner() pass runs.
                boolean inGroup = atomGroupMembers.contains(pk.playerUuid());
                float initVol = inGroup
                        ? (config.mutedPlayers.contains(pk.playerUuid()) ? 0f : config.playerVolume(pk.playerUuid()))
                        : 0f;
                try { api.loopbackSetPeerSpatial3d(loopbackHandle, pk.peerId(), initVol, 0f, 1f, 0f, 0f, 0f); } catch (Throwable ignored) {}
            }
        }
    }

    private void onGroupSync(GroupSyncPayload sync) {
        serverSyncedGroups = true;
        groups.setGroupsEnabled(sync.groupsEnabled());
        groups.setLastError(sync.wrongPassword() ? "Невірний пароль" : "");
        List<AtomGroupState.GroupInfo> list = new ArrayList<>(sync.groups().size());
        for (AtomPayloads.GroupEntry e : sync.groups()) {
            list.add(new AtomGroupState.GroupInfo(
                    e.id(),
                    e.name(),
                    e.passwordProtected(),
                    e.memberCount(),
                    AtomGroupState.GroupType.fromCode(e.groupType()),
                    false
            ));
        }
        atomGroupMembers.clear();
        if (sync.activeGroupMembers() != null) {
            atomGroupMembers.addAll(sync.activeGroupMembers());
        }
        groups.replaceFromServer(list, sync.activeGroupId());
    }

    private void detectCompatProtocol() {
        try {
            var sendable = ClientPlayNetworking.getSendable();
            for (Identifier id : sendable) {
                String s = id.toString();
                if (s.startsWith("voicechat:")) {
                    client.hud.activeProtocol = "SVC";
                    if (webcam.isRunning() && client.nativeApi() != null) {
                        stopWebcamSafely();
                    }
                    return;
                }
                if (s.startsWith("plasmo:voice")) {
                    client.hud.activeProtocol = "PLASMO";
                    if (webcam.isRunning() && client.nativeApi() != null) {
                        stopWebcamSafely();
                    }
                    return;
                }
            }
        } catch (Throwable ignored) {}
        if (client != null) client.hud.activeProtocol = "NONE";
    }

    private void onSvcSecret(Minecraft mc, SvcSecretPayload secret) {
        if (!nativeReady || client == null || client.nativeApi() == null) return;
        disconnectMultiplayer();
        String host = secret.voiceHost() == null ? "" : secret.voiceHost().trim();
        int port = secret.serverPort();
        if (!host.isEmpty()) {
            if (host.startsWith("[")) {
                int end = host.indexOf(']');
                if (end > 1) {
                    String hostPart = host.substring(1, end);
                    if (end + 2 <= host.length() && host.charAt(end + 1) == ':') {
                        try {
                            int parsed = Integer.parseInt(host.substring(end + 2).trim());
                            if (parsed > 0 && parsed <= 65535) port = parsed;
                        } catch (NumberFormatException ignored) {}
                    }
                    host = hostPart;
                }
            } else {
                int colon = host.lastIndexOf(':');
                if (colon > 0 && host.indexOf(':') == colon) {
                    try {
                        int parsed = Integer.parseInt(host.substring(colon + 1).trim());
                        if (parsed > 0 && parsed <= 65535) {
                            port = parsed;
                            host = host.substring(0, colon).trim();
                        }
                    } catch (NumberFormatException ignored) {}
                }
            }
        }
        if (host.isEmpty() || "0.0.0.0".equals(host) || "::".equals(host) || "*".equals(host)) {
            host = resolveServerHost(mc);
        }
        try {
            if (secret.voiceChatDistance() > 0) {
                svcVoiceChatDistance = (float) secret.voiceChatDistance();
            }
            svcAllowRecording = secret.allowRecording();
            groups.setGroupsEnabled(secret.groupsEnabled());
            MemorySegment h = client.nativeApi().compatCreate(
                    0, host, port, uuidToBytes(secret.playerUuid()), secret.secret());
            if (!h.equals(MemorySegment.NULL)) {
                this.compatClientHandle = h;
                this.client.hud.activeProtocol = "SVC";
                this.client.hud.udpEndpoint = host + ":" + port;
                this.client.hud.udpConnected = false;
                if (webcam.isRunning()) {
                    stopWebcamSafely();
                }
                if (!loopbackHandle.equals(MemorySegment.NULL)) {
                    client.nativeApi().loopbackSetOpusMode(loopbackHandle, true);
                }
                client.nativeApi().compatSendKeepalive(h);
                System.out.println("[Atom] Connected standalone SVC 2.6.x (AES-128-GCM + Opus) to "
                        + host + ":" + port);
            }
        } catch (Throwable t) {
            System.out.println("[Atom] SVC compat connect failed: " + t.getMessage());
        }
    }

    private void onSvcAddGroup(SvcAddGroupPayload g) {
        if (g.hidden()) return;
        serverSyncedGroups = true;
        svcGroups.put(g.id(), new AtomGroupState.GroupInfo(
                g.id().toString(),
                g.name(),
                g.hasPassword(),
                1,
                AtomGroupState.GroupType.fromCode(g.groupType()),
                g.persistent()
        ));
        syncSvcGroupsToState();
    }

    private void onSvcRemoveGroup(SvcRemoveGroupPayload g) {
        svcGroups.remove(g.groupId());
        if (g.groupId().equals(svcActiveGroupId)) {
            svcActiveGroupId = null;
        }
        syncSvcGroupsToState();
    }

    private void onSvcJoinedGroup(SvcJoinedGroupPayload g) {
        if (g.wrongPassword()) {
            groups.setLastError("Невірний пароль");
        } else {
            groups.setLastError("");
            svcActiveGroupId = g.groupId();
            Minecraft mc = Minecraft.getInstance();
            if (mc != null && mc.player != null) {
                if (g.groupId() != null) {
                    svcPlayerGroups.put(mc.player.getUUID(), g.groupId());
                } else {
                    svcPlayerGroups.remove(mc.player.getUUID());
                }
            }
            syncSvcGroupsToState();
        }
    }

    private void syncSvcGroupsToState() {
        Map<UUID, Integer> counts = new HashMap<>();
        for (UUID gid : svcPlayerGroups.values()) {
            if (gid != null) {
                counts.merge(gid, 1, Integer::sum);
            }
        }
        Minecraft mc = Minecraft.getInstance();
        UUID selfId = (mc != null && mc.player != null) ? mc.player.getUUID() : null;
        if (svcActiveGroupId != null && (selfId == null || !svcActiveGroupId.equals(svcPlayerGroups.get(selfId)))) {
            counts.merge(svcActiveGroupId, 1, Integer::sum);
        }
        List<AtomGroupState.GroupInfo> updated = new ArrayList<>(svcGroups.size());
        for (Map.Entry<UUID, AtomGroupState.GroupInfo> entry : svcGroups.entrySet()) {
            AtomGroupState.GroupInfo gi = entry.getValue();
            int count = counts.getOrDefault(entry.getKey(), 0);
            updated.add(new AtomGroupState.GroupInfo(
                    gi.id(), gi.name(), gi.passwordProtected(), count, gi.type(), gi.persistent()));
        }
        groups.replaceFromServer(updated,
                svcActiveGroupId == null ? "" : svcActiveGroupId.toString());
    }

    private void onSvcPlayerStates(List<CompatPayloads.SvcPlayerState> states) {
        if (states == null) return;
        boolean groupChanged = false;
        for (CompatPayloads.SvcPlayerState st : states) {
            if (st.uuid() != null) {
                remoteVoiceConnected.put(st.uuid(), !st.disconnected() && !st.disabled());
                if (st.group() != null && !st.disconnected()) {
                    UUID prev = svcPlayerGroups.put(st.uuid(), st.group());
                    if (!st.group().equals(prev)) groupChanged = true;
                } else {
                    if (svcPlayerGroups.remove(st.uuid()) != null) groupChanged = true;
                }
            }
        }
        if (groupChanged && !svcGroups.isEmpty()) {
            syncSvcGroupsToState();
        }
    }

    public boolean isVoiceConnected() {
        return client != null && client.hud.udpConnected;
    }

    public boolean isPlayerVoiceConnected(UUID id) {
        return id != null && Boolean.TRUE.equals(remoteVoiceConnected.get(id));
    }

    private void onPlasmoPacket(PlasmoV2Payload packet) {
        if (client == null || client.nativeApi() == null) return;
        if ("NONE".equals(client.hud.activeProtocol)) {
            client.hud.activeProtocol = "PLASMO";
            if (webcam.isRunning()) {
                stopWebcamSafely();
            }
        }
        if (compatClientHandle.equals(MemorySegment.NULL) && packet != null && packet.raw() != null) {
            byte[] raw = packet.raw();
            // Reply to Plasmo Voice 2.2.2 PlayerInfoRequestPacket (PacketTcpCodec ID = 0x02)
            if (raw.length >= 1 && raw[0] == 0x02) {
                CompatPayloads.sendPlasmoPlayerInfo();
                return;
            }
            Minecraft mc = Minecraft.getInstance();
            try {
                String host = resolveServerHost(mc);
                int port = 0;
                byte[] secret = null;
                byte[] uuid = (mc != null && mc.player != null) ? uuidToBytes(mc.player.getUUID()) : new byte[16];

                // 1) Plasmo v2 ConnectionPacket: [id(1B) | secret(16B) | ipLen(u16 BE) | ip_utf8 | port(i32 BE)]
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
                // 2) Fallback compact format: [port(u16 BE) | secret(16B) | player_uuid(16B)]
                if (secret == null) {
                    int offset = (raw.length == 35) ? 1 : 0;
                    if (raw.length >= offset + 34) {
                        ByteBuffer bb = ByteBuffer.wrap(raw, offset, 34);
                        port = Short.toUnsignedInt(bb.getShort());
                        secret = new byte[16];
                        uuid = new byte[16];
                        bb.get(secret);
                        bb.get(uuid);
                    }
                }
                if (secret != null && port > 0 && port <= 65535) {
                    MemorySegment h = client.nativeApi().compatCreate(1, host, port, uuid, secret);
                    if (!h.equals(MemorySegment.NULL)) {
                        this.compatClientHandle = h;
                        this.client.hud.activeProtocol = "PLASMO";
                        this.client.hud.udpEndpoint = host + ":" + port;
                        this.client.hud.udpConnected = false;
                        if (!loopbackHandle.equals(MemorySegment.NULL)) {
                            client.nativeApi().loopbackSetOpusMode(loopbackHandle, true);
                        }
                        client.nativeApi().compatSendKeepalive(h);
                        System.out.println("[Atom] Connected standalone Plasmo Voice v2 to " + host + ":" + port);
                    }
                }
            } catch (Throwable t) {
                System.out.println("[Atom] Plasmo compat connect failed: " + t.getMessage());
            }
        }
    }

    private static byte[] uuidToBytes(UUID id) {
        ByteBuffer bb = ByteBuffer.allocate(16);
        bb.putLong(id.getMostSignificantBits());
        bb.putLong(id.getLeastSignificantBits());
        return bb.array();
    }

    private static UUID bytesToUuid(byte[] bytes) {
        if (bytes == null || bytes.length < 16) return new UUID(0L, 0L);
        ByteBuffer bb = ByteBuffer.wrap(bytes, 0, 16);
        return new UUID(bb.getLong(), bb.getLong());
    }

    private int compatPeerIdFor(UUID uuid) {
        return compatPeerIds.computeIfAbsent(uuid, k -> {
            int id = nextCompatPeerId++;
            compatUuidByPeer.put(id, k);
            return id;
        });
    }

    private void disconnectMultiplayer() {
        serverSyncedGroups = false;
        remoteVideo.clear();
        inWorldScreens.clear();
        compatPeerIds.clear();
        remoteVoiceConnected.clear();
        remoteSpeakingUntilMs.clear();
        handshakeRetryTicks = 0;
        handshakeAttempts = 0;
        compatUuidByPeer.clear();
        compatRadiusByPeer.clear();
        compatGroupPeers.clear();
        cachedOcclusionByPeer.clear();
        acousticCache.clear();
        cachedRoomSize = 0f;
        svcGroups.clear();
        svcCategories.clear();
        svcPlayerGroups.clear();
        atomGroupMembers.clear();
        svcActiveGroupId = null;
        svcAllowRecording = true;
        serverMaxVoiceDistance = 48;
        serverWhisperDistance = 16;
        serverAllowWhisper = true;
        serverAllowVideo = true;
        serverMaxVideoDistance = 32;
        serverMaxVideoFps = 30;
        groups.setGroupsEnabled(true);
        groups.setLastError("");
        if (client != null && client.nativeApi() != null) {
            if (!udpClientHandle.equals(MemorySegment.NULL)) {
                try { client.nativeApi().clientDestroy(udpClientHandle); } catch (Throwable ignored) {}
            }
            if (!compatClientHandle.equals(MemorySegment.NULL)) {
                try { client.nativeApi().compatDestroy(compatClientHandle); } catch (Throwable ignored) {}
            }
        }
        udpClientHandle = MemorySegment.NULL;
        compatClientHandle = MemorySegment.NULL;
        if (client != null) {
            client.hud.activeProtocol = "NONE";
            client.hud.udpEndpoint = "";
            client.hud.udpConnected = false;
            client.hud.udpPingMs = 0;
            client.hud.packetLossPercent = 0f;
            client.hud.rxBitrateKbps = 0;
            client.hud.txBitrateKbps = 0;
        }
    }

    private void tickMultiplayer(Minecraft mc, boolean newCamFrame) {
        if (client == null || client.nativeApi() == null) return;
        AtomNative api = client.nativeApi();

        // Standalone SVC / Plasmo Voice compat loop (Opus 48 kHz + AES-128-GCM + 3D mixer + SPR)
        if (!compatClientHandle.equals(MemorySegment.NULL)) {
            tickCounter++;
            final long tickNowMs = System.currentTimeMillis();
            if (!loopbackHandle.equals(MemorySegment.NULL)) {
                try {
                    boolean speaking = isSpeaking();
                    boolean whisper = whisperActive || (voiceModeIdx == 0);
                    int drained = 0;
                    while (drained++ < 4) {
                        int n = api.loopbackPollTxAudio(loopbackHandle, txAudioScratch, 4096);
                        if (n <= 0) break;
                        if (speaking && !client.hud.micMuted && !client.hud.deafened) {
                            api.compatSendAudio(compatClientHandle, whisper, txAudioScratch, n);
                            compatTxPackets++;
                            if (compatTxPackets <= 5 || compatTxPackets % 250 == 0) {
                                System.out.println("[Atom][TX] compat audio len=" + n
                                        + " whisper=" + whisper + " total=" + compatTxPackets
                                        + " vu=" + String.format("%.3f", pollLiveVuLevel())
                                        + " prob=" + String.format("%.2f", pollSpeechProbability()));
                            }
                            wasCompatSpeaking = true;
                        }
                    }
                    if (!speaking && wasCompatSpeaking) {
                        // Flush remote SVC decoder cleanly on end-of-speech (mirrors SVC MicThread)
                        api.compatSendAudio(compatClientHandle, whisper, txAudioScratch, 0);
                        wasCompatSpeaking = false;
                    }
                } catch (Throwable ignored) {}
            }
            try {
                for (int i = 0; i < 16; i++) {
                    AtomNative.PolledCompatAudio a = api.compatPollAudio(compatClientHandle, 4096);
                    if (a == null) break;
                    if (client.hud.deafened || loopbackHandle.equals(MemorySegment.NULL)) continue;
                    UUID senderUuid = bytesToUuid(a.senderUuid());
                    if (config.mutedPlayers.contains(senderUuid)) continue;
                    remoteVoiceConnected.put(senderUuid, true);
                    remoteSpeakingUntilMs.put(senderUuid, tickNowMs + 300L);
                    int peerId = compatPeerIdFor(senderUuid);
                    compatRxPackets++;
                    if (compatRxPackets <= 5 || compatRxPackets % 250 == 0) {
                        System.out.println("[Atom][RX] compat audio peer=" + peerId + " uuid=" + senderUuid
                                + " len=" + a.payload().length + " total=" + compatRxPackets
                                + " dist=" + a.distance() + " whisper=" + a.whispering() + " seq=" + a.sequence());
                    }
                    boolean groupPacket = a.distance() < 0f;
                    if (groupPacket) {
                        compatGroupPeers.add(peerId);
                        compatRadiusByPeer.remove(peerId);
                    } else if (a.distance() > 0f) {
                        compatGroupPeers.remove(peerId);
                        compatRadiusByPeer.put(peerId, a.distance());
                    }
                    applyCompatPacketSpatial(mc, api, peerId, senderUuid, a, groupPacket);
                    api.loopbackPushRxAudio(loopbackHandle, peerId, a.sequence(), a.payload());
                }
            } catch (Throwable ignored) {}
            if (tickCounter % 2 == 0 && mc.level != null && mc.player != null) {
                runSceneScanner(mc, api);
            }
            if (tickCounter % 20 == 0) {
                try { api.compatSendKeepalive(compatClientHandle); } catch (Throwable ignored) {}
            }
            try {
                client.hud.udpConnected = api.compatIsAuthenticated(compatClientHandle);
            } catch (Throwable ignored) {}
            client.hud.micUnavailable = loopbackHandle.equals(MemorySegment.NULL) && nativeReady;
            client.hud.cameraBusy = false;
            return;
        }

        if (udpClientHandle.equals(MemorySegment.NULL)) {
            if (mc.getCurrentServer() != null && handshakeAttempts < 10) {
                handshakeRetryTicks++;
                if (handshakeRetryTicks >= 40) {
                    handshakeRetryTicks = 0;
                    handshakeAttempts++;
                    try {
                        if (ClientPlayNetworking.canSend(ClientHelloPayload.TYPE)) {
                            ClientPlayNetworking.send(new ClientHelloPayload(1, computeLocalCodecCaps()));
                        } else {
                            detectCompatProtocol();
                            if (CompatPayloads.canSendSvcRequest()) {
                                CompatPayloads.sendSvcRequestSecret();
                            }
                        }
                    } catch (Throwable ignored) {}
                }
            }
            return;
        }
        tickCounter++;

        // Surface SFU pause / HW-encoder fallback transitions instead of silently
        // dropping webcam frames (transition-only log + counters).
        try {
            boolean pausedNow = api.clientIsVideoPaused(udpClientHandle);
            if (pausedNow != lastVideoPausedState) {
                lastVideoPausedState = pausedNow;
                videoPauseTransitions++;
                System.out.println("[Atom] Server video pause " + (pausedNow ? "ON (no viewers)" : "OFF (resumed)")
                        + " (transitions=" + videoPauseTransitions + ")");
            }
            if (webcam.isRunning() && !webcam.cameraHandle().equals(MemorySegment.NULL)) {
                boolean hwDisabledNow = api.videoIsHwDisabled(webcam.cameraHandle());
                if (hwDisabledNow != lastHwDisabledState) {
                    lastHwDisabledState = hwDisabledNow;
                    hwDisabledTransitions++;
                    System.out.println("[Atom] HW video encoder "
                            + (hwDisabledNow ? "disabled after sustained failures, CPU fallback active" : "re-enabled")
                            + " (transitions=" + hwDisabledTransitions + ")");
                }
            }
        } catch (Throwable ignored) {}

        // TX-stuck diagnostic: at most once per 10 s, only when the camera is on
        // and no encoded frame reached the SFU for >5 s.
        if (isCameraEnabled() && !udpClientHandle.equals(MemorySegment.NULL)) {
            long diagNow = System.currentTimeMillis();
            if (diagNow - lastVideoDiagLogMs >= 10_000L) {
                lastVideoDiagLogMs = diagNow;
                if (diagNow - lastVideoTxMs >= 5_000L) {
                    int mode = 0;
                    try {
                        mode = api.clientTargetVideoMode(udpClientHandle);
                    } catch (Throwable ignored) {}
                    System.out.println("[Atom] Video TX stuck? paused=" + lastVideoPausedState
                            + ", camLive=" + webcam.isLive()
                            + ", fps=" + webcam.liveFps()
                            + ", mode=" + mode
                            + ", hwDisabled=" + lastHwDisabledState
                            + ", sinceTxMs=" + (diagNow - lastVideoTxMs));
                }
            }
        }

        // 1) Drain outgoing mic audio frames when speaking
        if (!loopbackHandle.equals(MemorySegment.NULL)) {
            try {
                boolean speaking = isSpeaking();
                byte mode = groups.activeGroup() != null ? AtomHandshake.AUDIO_MODE_GROUP : (byte) voiceModeIdx;
                int drained = 0;
                while (drained++ < 4) {
                    int n = api.loopbackPollTxAudio(loopbackHandle, txAudioScratch, 4096);
                    if (n <= 0) break;
                    if (speaking && !client.hud.micMuted && !client.hud.deafened) {
                        api.clientSendAudio(udpClientHandle, mode, txAudioScratch, n);
                    }
                }
            } catch (Throwable ignored) {}
        }

        // 2) Drain any completed background-encoded frame every tick (no extra frame delay).
        if (isCameraEnabled() && webcam.isLive()) {
            try {
                EncodedWebcamFrame done = pendingEncodedFrame;
                if (done != null) {
                    pendingEncodedFrame = null;
                    lastVideoTxMs = System.currentTimeMillis();
                    if (done.low() != null && done.low().length > 0) {
                        MemorySegment.copy(done.low(), 0, txVideoScratch, ValueLayout.JAVA_BYTE, 0L, done.low().length);
                        api.clientSendVideoFrame(
                                udpClientHandle,
                                AtomHandshake.VIDEO_CODEC_H264,
                                AtomHandshake.SPATIAL_LOW,
                                AtomHandshake.TEMPORAL_15_FPS,
                                true, done.tsUs(), txVideoScratch, done.low().length
                        );
                    }
                    if (done.mid() != null && done.mid().length > 0) {
                        MemorySegment.copy(done.mid(), 0, txVideoScratch, ValueLayout.JAVA_BYTE, 0L, done.mid().length);
                        api.clientSendVideoFrame(
                                udpClientHandle,
                                AtomHandshake.VIDEO_CODEC_H264,
                                AtomHandshake.SPATIAL_MID,
                                AtomHandshake.TEMPORAL_15_FPS,
                                true, done.tsUs(), txVideoScratch, done.mid().length
                        );
                    }
                }
            } catch (Throwable ignored) {}
        }

        // 2b) Submit demand-driven compressed webcam frame(s) to the background encoder:
        //    mode 1 = single LOW (128x96) when all viewers are far
        //    mode 2 = single MID (192x144) when near viewers + <3 far viewers (no wasted 2nd stream!)
        //    mode 3 = dual LOW+MID simulcast only when near viewers + >=3 far viewers exist
        if (newCamFrame && isCameraEnabled() && webcam.isLive() && !webcam.cameraHandle().equals(MemorySegment.NULL)) {
            try {
                if (!api.clientIsVideoPaused(udpClientHandle)) {
                    if (api.clientTakeKeyframeRequest(udpClientHandle)) {
                        synchronized (cameraHandleLock) {
                            MemorySegment h = webcam.cameraHandle();
                            if (!h.equals(MemorySegment.NULL)) {
                                api.cameraRequestKeyframe(h);
                            }
                        }
                    }
                    int mode = api.clientTargetVideoMode(udpClientHandle);
                    // Encode on a background thread (Rust codec pipeline is mutex-protected);
                    // drop the frame if encoding is still busy. Snapshot the shared rgba
                    // buffer first because the next webcam tick overwrites it.
                    if (videoEncodeBusy.compareAndSet(false, true)) {
                        MemorySegment.copy(webcam.rgbaBuffer(), 0L, encodeRgbaCopy, 0L, webcam.lastFrameBytes());
                        int frameW = webcam.lastFrameW();
                        int frameH = webcam.lastFrameH();
                        int frameBytes = webcam.lastFrameBytes();
                        long nowMs = System.currentTimeMillis();
                        boolean speaking = isSpeaking();
                        int tsUs = (int) (System.nanoTime() / 1000L);
                        MemorySegment camHandle = webcam.cameraHandle();
                        videoEncodeExec.execute(() -> {
                            try {
                                byte[] low = null;
                                byte[] mid = null;
                                synchronized (cameraHandleLock) {
                                    if (!webcam.isRunning()
                                            || camHandle.equals(MemorySegment.NULL)
                                            || !camHandle.equals(webcam.cameraHandle())) {
                                        return;
                                    }
                                    if (mode == 1 || mode == 3) {
                                        int lowLen = api.videoEncodeScaledRgba(
                                                camHandle, frameW, frameH,
                                                encodeRgbaCopy, frameBytes,
                                                128, 96, nowMs, speaking, encodeOutCopy, 65536);
                                        if (lowLen > 0) {
                                            low = encodeOutCopy.asSlice(0, lowLen).toArray(ValueLayout.JAVA_BYTE);
                                        }
                                    }
                                    if (mode == 2 || mode == 3) {
                                        int midLen = api.videoEncodeRgba(
                                                camHandle, frameW, frameH,
                                                encodeRgbaCopy, frameBytes,
                                                nowMs, speaking, encodeOutCopy, 65536);
                                        if (midLen > 0) {
                                            mid = encodeOutCopy.asSlice(0, midLen).toArray(ValueLayout.JAVA_BYTE);
                                        }
                                    }
                                }
                                if (low != null || mid != null) {
                                    pendingEncodedFrame = new EncodedWebcamFrame(low, mid, tsUs);
                                }
                            } catch (Throwable ignored) {
                            } finally {
                                videoEncodeBusy.set(false);
                            }
                        });
                    }
                }
            } catch (Throwable ignored) {}
        }

        // 3) Poll incoming peer audio frames -> 3D spatial mixer
        try {
            for (int i = 0; i < 16; i++) {
                AtomNative.PolledAudio a = api.clientPollAudio(udpClientHandle, 4096);
                if (a == null) break;
                if (client.hud.deafened || loopbackHandle.equals(MemorySegment.NULL)) continue;
                UUID peerUuid = remoteVideo.uuidForSender(a.senderId());
                if (peerUuid != null && config.mutedPlayers.contains(peerUuid)) continue;
                if (peerUuid != null) {
                    remoteSpeakingUntilMs.put(peerUuid, System.currentTimeMillis() + 300L);
                }
                api.loopbackPushRxAudio(loopbackHandle, a.senderId(), a.payload());
            }
        } catch (Throwable ignored) {}

        // 4) Poll incoming peer video frames -> RemoteVideoManager
        try {
            for (int i = 0; i < 4; i++) {
                AtomNative.PolledVideo v = api.clientPollVideoFrame(udpClientHandle, 65536);
                if (v == null) break;
                if (config.disableAllVideo) continue;
                UUID peerUuid = remoteVideo.uuidForSender(v.senderId());
                if (peerUuid != null && config.hiddenVideoPlayers.contains(peerUuid)) continue;
                int decodeResult = remoteVideo.onEncodedFrame(api, v.senderId(), v.payload());
                if (decodeResult < 0) {
                    // Receiver-side PLI: after 3 consecutive decode failures ask the
                    // sender for a fresh keyframe via the SFU (1500 ms per-peer cooldown)
                    // instead of causing a PLI/IDR storm.
                    int fails = videoDecodeFailures.merge(v.senderId(), 1, Integer::sum);
                    if (fails >= 3) {
                        videoDecodeFailures.remove(v.senderId());
                        long nowMs = System.currentTimeMillis();
                        long lastPli = lastPeerPliMs.getOrDefault(v.senderId(), 0L);
                        if (nowMs - lastPli >= 1500L) {
                            lastPeerPliMs.put(v.senderId(), nowMs);
                            pliRequestsSent++;
                            try {
                                api.clientRequestKeyframeFrom(udpClientHandle, v.senderId());
                            } catch (Throwable ignored) {}
                            long lastErrLog = lastPeerDecodeErrLogMs.getOrDefault(v.senderId(), 0L);
                            if (nowMs - lastErrLog >= 10_000L) {
                                lastPeerDecodeErrLogMs.put(v.senderId(), nowMs);
                                byte[] p = v.payload();
                                int n = Math.min(8, p.length);
                                StringBuilder hex = new StringBuilder(n * 3);
                                for (int bi = 0; bi < n; bi++) {
                                    if (bi > 0) hex.append(' ');
                                    hex.append(String.format("%02x", p[bi] & 0xFF));
                                }
                                System.out.println("[Atom] Remote video decode failing for peer "
                                        + v.senderId() + " (codec=" + v.codec() + ", len=" + p.length
                                        + ", head=" + hex + "); requested keyframe (PLI total=" + pliRequestsSent + ")");
                            }
                        }
                    }
                } else if (decodeResult > 0) {
                    videoDecodeFailures.remove(v.senderId());
                }
            }
        } catch (Throwable ignored) {}

        // 5) Scene Scanner every 2 ticks (~100 ms): distance, pan, occlusion, cave reverb, screen_px
        if (tickCounter % 2 == 0 && mc.level != null && mc.player != null) {
            runSceneScanner(mc, api);
        }

        // 5b) Immersive DSP FX flags (Goat Horn Megaphone + Underwater TX/RX), Radio Squelch & Auto-Ducking
        if (mc.player != null && !loopbackHandle.equals(MemorySegment.NULL)) {
            boolean hornHeld = config.goatHornAmplifier
                    && (mc.player.getMainHandItem().is(net.minecraft.world.item.Items.GOAT_HORN)
                    || mc.player.getOffhandItem().is(net.minecraft.world.item.Items.GOAT_HORN));
            boolean submerged = config.underwaterAudio && mc.player.isUnderWater();
            int fxFlags = (hornHeld ? 1 : 0) | (submerged ? 6 : 0);
            if (fxFlags != lastFxFlags) {
                lastFxFlags = fxFlags;
                api.loopbackSetFxFlags(loopbackHandle, fxFlags);
            }
            if (config.radioSquelch) {
                boolean radioMode = config.pushToTalk || !atomGroupMembers.isEmpty();
                boolean txNow = radioMode && !client.hud.micMuted && (pttActive || (System.currentTimeMillis() - lastVadSpeakMs) < 350L);
                if (txNow != wasRadioTxActive) {
                    wasRadioTxActive = txNow;
                    api.loopbackTriggerSquelch(loopbackHandle, !txNow);
                }
            } else {
                wasRadioTxActive = false;
            }
        }
        updateAutoDucking(mc);

        // 6) Keepalive + real telemetry every 20 ticks (~1 s)
        client.hud.micUnavailable = loopbackHandle.equals(MemorySegment.NULL) && nativeReady;
        client.hud.cameraBusy = isCameraEnabled() && isVideoSupportedOnServer() && !webcam.isLive();
        if (tickCounter % 20 == 0) {
            try {
                api.clientSendKeepalive(udpClientHandle);
                AtomNative.ClientStats s = api.clientStats(udpClientHandle);
                client.hud.udpPingMs = s.pingMs();
                client.hud.packetLossPercent = s.lossPct();
                client.hud.rxBitrateKbps = s.rxKbps();
                client.hud.txBitrateKbps = s.txKbps();
                client.hud.activeVideoCodec = s.videoCodec() == 1 ? "AV1" : "H.264";
            } catch (Throwable ignored) {}
        }
    }

    /**
     * Applies SVC packet-driven spatial audio immediately on packet arrival
     * (mirrors SVC client): group sounds are full-volume and centered;
     * proximity/whisper volume is {@code 1 - min(dist, radius)/radius} using
     * the packet position (LocationSound) or the sender entity position.
     * The scene scanner later refines pan/occlusion every 2 ticks.
     */
    private void applyCompatPacketSpatial(Minecraft mc, AtomNative api, int peerId, UUID senderUuid,
                                          AtomNative.PolledCompatAudio a, boolean groupPacket) {
        if (mc == null || mc.player == null || loopbackHandle.equals(MemorySegment.NULL)) return;
        try {
            float playerVol = config.playerVolume(senderUuid);
            if (groupPacket) {
                api.loopbackSetPeerSpatial(loopbackHandle, peerId, playerVol, 0f, 0f, 0f);
                return;
            }
            Vec3 eye = mc.player.getEyePosition();
            double dx = 0;
            double dy = 0;
            double dz = 0;
            double dist = -1;
            if (a.position() != null && a.position().length >= 3) {
                dx = a.position()[0] - eye.x;
                dy = a.position()[1] - eye.y;
                dz = a.position()[2] - eye.z;
                dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
            } else if (mc.level != null) {
                for (AbstractClientPlayer p : mc.level.players()) {
                    if (p.getUUID().equals(senderUuid)) {
                        Vec3 target = p.getEyePosition();
                        dx = target.x - eye.x;
                        dy = target.y - eye.y;
                        dz = target.z - eye.z;
                        dist = eye.distanceTo(target);
                        break;
                    }
                }
            }
            if (dist < 0) {
                // Unknown source position (out of tracking range and no LocationSound coords):
                // silence instead of leaving a stale loud volume from an earlier close packet.
                api.loopbackSetPeerSpatial3d(loopbackHandle, peerId, 0f, 0f, 1f, 0f, 0f, 0f);
                return;
            }
            float radius = compatRadiusByPeer.getOrDefault(peerId, svcVoiceChatDistance);
            AtomSpatialMath.FullSpatial3d sp = AtomSpatialMath.computeFullSpatial3d(
                    eye.x, eye.y, eye.z, mc.player.getYRot(), mc.player.getXRot(),
                    eye.x + dx, eye.y + dy, eye.z + dz,
                    radius, soundPhysics.attenuationFactor(), false);
            float vol = sp.volume();
            // Apply custom addon audio volume multiplier for SVC LocationSound packets
            // (AudioPlayer music discs, goat horns, note blocks, radio speakers).
            if (a.position() != null && a.position().length >= 3) {
                vol *= config.customAudioVolume;
            }
            float occ = cachedOcclusionByPeer.getOrDefault(peerId, 0f);
            float room = cachedRoomSize;
            api.loopbackSetPeerSpatial3d(loopbackHandle, peerId, vol * playerVol, sp.pan(), sp.frontDot(), sp.elevDot(), occ, room);
        } catch (Throwable ignored) {}
    }

    private static final class AcousticCache {
        double lx, ly, lz;
        double px, py, pz;
        float occ;
        float reverb;
        long lastTick = Long.MIN_VALUE / 2;
    }

    private final java.util.Map<UUID, AcousticCache> acousticCache = new java.util.concurrent.ConcurrentHashMap<>();
    private double lastListenerReverbX = Double.NaN, lastListenerReverbY, lastListenerReverbZ;
    private long lastListenerReverbTick = Long.MIN_VALUE / 2;
    private long acousticTick = 0L;
    private int acousticCursor = 0;

    private void runSceneScanner(Minecraft mc, AtomNative api) {
        Vec3 eye = mc.player.getEyePosition();
        float listenerYaw = mc.player.getYRot();
        float listenerPitch = mc.player.getXRot();
        long tick = ++acousticTick;
        boolean sendVis = (tickCounter % 4 == 0);
        // Compat mode uses SVC packet radii (see per-peer volume below);
        // maxDist only drives the native Atom SFU attenuation curve.
        boolean compatMode = !compatClientHandle.equals(MemorySegment.NULL);
        float maxDist = compatMode
                ? Math.max(64f, config.videoMaxDistance * 2.5f)
                : (whisperActive ? (float) serverWhisperDistance : (float) serverMaxVoiceDistance);
        float attenFactor = soundPhysics.attenuationFactor();

        double ldx = eye.x - lastListenerReverbX;
        double ldy = eye.y - lastListenerReverbY;
        double ldz = eye.z - lastListenerReverbZ;
        boolean listenerMoved = Double.isNaN(lastListenerReverbX) || (ldx * ldx + ldy * ldy + ldz * ldz) >= 0.0625;
        float roomSize = cachedRoomSize;
        if (listenerMoved || (tick - lastListenerReverbTick) >= 10L) {
            roomSize = soundPhysics.evaluateReverbRoomSize(mc, eye);
            if (roomSize < 0f) {
                roomSize = estimateCaveRoomSize(mc, mc.player.blockPosition());
            }
            cachedRoomSize = roomSize;
            lastListenerReverbX = eye.x;
            lastListenerReverbY = eye.y;
            lastListenerReverbZ = eye.z;
            lastListenerReverbTick = tick;
        }

        java.util.List<? extends AbstractClientPlayer> players = mc.level.players();
        int playerCount = players.size();
        int startIdx = playerCount == 0 ? 0 : Math.floorMod(acousticCursor, playerCount);
        int raycastsDone = 0;
        int nextCursor = startIdx;
        java.util.HashSet<Integer> seenSenderIds = new java.util.HashSet<>();

        for (int i = 0; i < playerCount; i++) {
            int idx = (startIdx + i) % playerCount;
            AbstractClientPlayer p = players.get(idx);
            if (p.getUUID().equals(mc.player.getUUID())) continue;
            Integer senderId = !compatClientHandle.equals(MemorySegment.NULL)
                    ? compatPeerIds.get(p.getUUID())
                    : remoteVideo.senderIdForUuid(p.getUUID());
            if (senderId == null) continue;
            seenSenderIds.add(senderId);

            Vec3 targetEye = p.getEyePosition();
            double dx = targetEye.x - eye.x;
            double dy = targetEye.y - eye.y;
            double dz = targetEye.z - eye.z;
            double distSq = dx * dx + dy * dy + dz * dz;
            double dist = Math.sqrt(distSq);

            remoteVideo.updatePeerDistance(p.getUUID(), distSq);

            boolean inAtomGroup = !compatMode && atomGroupMembers.contains(p.getUUID());
            boolean inGroup = (compatMode && compatGroupPeers.contains(senderId)) || inAtomGroup;
            boolean peerHorn = config.goatHornAmplifier
                    && (p.getMainHandItem().is(net.minecraft.world.item.Items.GOAT_HORN)
                    || p.getOffhandItem().is(net.minecraft.world.item.Items.GOAT_HORN));
            float effRadius = compatMode
                    ? compatRadiusByPeer.getOrDefault(senderId, svcVoiceChatDistance)
                    : (peerHorn ? Math.max(maxDist, 120f) : maxDist);
            AtomSpatialMath.FullSpatial3d sp = AtomSpatialMath.computeFullSpatial3d(
                    eye.x, eye.y, eye.z, listenerYaw, listenerPitch,
                    targetEye.x, targetEye.y, targetEye.z,
                    effRadius, attenFactor, inGroup);
            float pan = sp.pan();
            float frontDot = sp.frontDot();
            float elevDot = sp.elevDot();
            float vol = config.mutedPlayers.contains(p.getUUID()) ? 0f : sp.volume() * config.playerVolume(p.getUUID());

            float occlusion = 0f;
            float peerRoom = inAtomGroup ? 0f : roomSize;
            if (!inAtomGroup) {
                AcousticCache cache = acousticCache.computeIfAbsent(p.getUUID(), ignored -> new AcousticCache());
                double cldx = eye.x - cache.lx, cldy = eye.y - cache.ly, cldz = eye.z - cache.lz;
                double cpdx = targetEye.x - cache.px, cpdy = targetEye.y - cache.py, cpdz = targetEye.z - cache.pz;
                boolean moved = (cldx * cldx + cldy * cldy + cldz * cldz) >= 0.0625
                        || (cpdx * cpdx + cpdy * cpdy + cpdz * cpdz) >= 0.0625;
                boolean stale = (tick - cache.lastTick) >= 10L;
                if ((moved || stale || cache.lastTick < 0L) && raycastsDone < 3) {
                    raycastsDone++;
                    nextCursor = (idx + 1) % playerCount;
                    float occ = soundPhysics.evaluateOcclusion(mc, eye, targetEye);
                    if (occ < 0f) {
                        occ = 0f;
                        try {
                            BlockHitResult hit = mc.level.clip(new ClipContext(eye, targetEye, ClipContext.Block.COLLIDER, ClipContext.Fluid.NONE, mc.player));
                            if (hit.getType() == HitResult.Type.BLOCK) {
                                occ = 0.72f;
                            }
                        } catch (Throwable ignored) {}
                    }
                    float pr = roomSize;
                    if (dist < 24.0) {
                        float speakerRoom = soundPhysics.evaluateReverbRoomSize(mc, targetEye);
                        if (speakerRoom >= 0f) {
                            pr = Math.max(pr, speakerRoom * 0.85f);
                        }
                    }
                    cache.lx = eye.x; cache.ly = eye.y; cache.lz = eye.z;
                    cache.px = targetEye.x; cache.py = targetEye.y; cache.pz = targetEye.z;
                    cache.occ = occ;
                    cache.reverb = pr;
                    cache.lastTick = tick;
                }
                occlusion = cache.occ;
                peerRoom = cache.reverb;
            }

            int screenPx = config.disableAllVideo ? 0 : sp.screenPx();
            int visFlags = (config.disableAllVideo || config.hiddenVideoPlayers.contains(p.getUUID())) ? 1 : 0;

            try {
                cachedOcclusionByPeer.put(senderId, occlusion);
                if (!loopbackHandle.equals(MemorySegment.NULL)) {
                    api.loopbackSetPeerSpatial3d(loopbackHandle, senderId, vol, pan, frontDot, elevDot, occlusion, peerRoom);
                }
                if (sendVis && !udpClientHandle.equals(MemorySegment.NULL)) {
                    // Report actual distance + own audio cutoff so the SFU can skip
                    // fan-out to viewers who cannot hear this sender anyway. When the
                    // user disabled distance reporting (Advanced tab), send legacy
                    // zeroed fields so this client is never server-filtered.
                    int distMm = config.sendDistanceData
                            ? (int) Math.min(Integer.MAX_VALUE, Math.round(dist * 1000.0))
                            : 0;
                    int maxDistMm = config.sendDistanceData
                            ? (int) Math.min(Integer.MAX_VALUE, Math.round(maxDist * 1000.0))
                            : 0;
                    api.clientSendVisibility(udpClientHandle, senderId, screenPx, Math.round(occlusion * 255f), visFlags, distMm, maxDistMm);
                }
            } catch (Throwable ignored) {}
        }
        acousticCursor = nextCursor;

        // Silence peers outside client entity tracking range / in another dimension
        // (and tell the SFU they are out of range so it stops wasting bandwidth).
        if (!compatMode) {
            int maxDistMm = config.sendDistanceData
                    ? (int) Math.min(Integer.MAX_VALUE, Math.round(maxDist * 1000.0))
                    : 0;
            for (java.util.Map.Entry<Integer, UUID> entry : remoteVideo.registeredPeersSnapshot().entrySet()) {
                int sid = entry.getKey();
                if (seenSenderIds.contains(sid)) continue;
                UUID peerUuid = entry.getValue();
                boolean inGroup = atomGroupMembers.contains(peerUuid);
                try {
                    if (!loopbackHandle.equals(MemorySegment.NULL)) {
                        float vol = inGroup
                                ? (config.mutedPlayers.contains(peerUuid) ? 0f : config.playerVolume(peerUuid))
                                : 0f;
                        api.loopbackSetPeerSpatial3d(loopbackHandle, sid, vol, 0f, 1f, 0f, 0f, 0f);
                    }
                    if (sendVis && !inGroup && !udpClientHandle.equals(MemorySegment.NULL)) {
                        api.clientSendVisibility(udpClientHandle, sid, 0, 255, 0, Integer.MAX_VALUE, maxDistMm);
                    }
                } catch (Throwable ignored) {}
            }
        }
    }

    private int computeLocalCodecCaps() {
        int caps = AtomHandshake.UNIVERSAL_BASELINE;
        if (nativeReady && client != null && client.nativeApi() != null) {
            var api = client.nativeApi();
            if (api.videoHwBackend() >= 2) {
                caps |= AtomHandshake.H264_HW_ENC;
            }
            if (config.hardwareVideoEncode && api.videoHwHasAv1Encode()) {
                caps |= AtomHandshake.AV1_HW_ENC | AtomHandshake.AV1_HW_DEC;
            }
        }
        return caps;
    }

    private void updateAutoDucking(Minecraft mc) {
        if (mc == null || mc.options == null || mc.getSoundManager() == null) return;
        boolean someoneSpeaking = false;
        if (config.autoDucking && !remoteSpeakingUntilMs.isEmpty()) {
            long now = System.currentTimeMillis();
            for (Long until : remoteSpeakingUntilMs.values()) {
                if (until != null && until > now) {
                    someoneSpeaking = true;
                    break;
                }
            }
        }
        float target = someoneSpeaking ? 0.45f : 1.0f;
        float prev = duckFactor;
        if (target < prev) {
            duckFactor = Math.max(target, prev - 0.12f);
        } else if (target > prev) {
            duckFactor = Math.min(target, prev + 0.04f);
        }
        if (Math.abs(duckFactor - prev) > 0.005f) {
            try {
                float baseMusic = mc.options.getSoundSourceVolume(net.minecraft.sounds.SoundSource.MUSIC);
                float baseRecords = mc.options.getSoundSourceVolume(net.minecraft.sounds.SoundSource.RECORDS);
                mc.getSoundManager().updateCategoryVolume(net.minecraft.sounds.SoundSource.MUSIC, baseMusic * duckFactor);
                mc.getSoundManager().updateCategoryVolume(net.minecraft.sounds.SoundSource.RECORDS, baseRecords * duckFactor);
            } catch (Throwable ignored) {}
        }
    }

    private float estimateCaveRoomSize(Minecraft mc, BlockPos pos) {
        if (mc.level == null) return 0f;
        try {
            if (mc.level.canSeeSky(pos.above())) return 0f;
            int solid = 0;
            for (int dx = -2; dx <= 2; dx += 2) {
                for (int dz = -2; dz <= 2; dz += 2) {
                    if (!mc.level.getBlockState(pos.offset(dx, 2, dz)).isAir()) solid++;
                }
            }
            return Math.min(1f, solid / 9f);
        } catch (Throwable t) {
            return 0f;
        }
    }

    public WebcamTextureManager webcam() { return webcam; }
    public String voiceModeLabel() { return VOICE_MODES[voiceModeIdx]; }
    public void cycleVoiceMode() { voiceModeIdx = (voiceModeIdx + 1) % VOICE_MODES.length; }
}
