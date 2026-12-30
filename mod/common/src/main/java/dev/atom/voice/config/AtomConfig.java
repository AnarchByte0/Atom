package dev.atom.voice.config;

import dev.atom.voice.ui.AtomHudState;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;

/**
 * Persistent client configuration for Atom (zero external deps, stored as `config/atom.properties`).
 */
public final class AtomConfig {
    public enum HudPosition {
        HOTBAR_ONLY("Лише хотбар"),
        HOTBAR_DOCKED("У хотбарі"),
        ABOVE_HOTBAR("Над хотбаром"),
        BOTTOM_LEFT("Зліва внизу"),
        BOTTOM_RIGHT("Справа внизу"),
        TOP_LEFT("Зліва вгорі"),
        TOP_RIGHT("Справа вгорі"),
        HIDDEN("Сховано");

        private final String label;

        HudPosition(String label) {
            this.label = label;
        }

        public String label() {
            return label;
        }

        public HudPosition next() {
            HudPosition[] vals = values();
            return vals[(ordinal() + 1) % vals.length];
        }
    }

    public enum VideoTrackMode {
        BILLBOARD("До камери"),
        FOLLOW_HEAD("За головою"),
        FOLLOW_BODY("За гравцем");

        private final String label;

        VideoTrackMode(String label) {
            this.label = label;
        }

        public String label() {
            return label;
        }

        public VideoTrackMode next() {
            VideoTrackMode[] vals = values();
            return vals[(ordinal() + 1) % vals.length];
        }
    }

    public enum VideoAspectRatio {
        RATIO_4_3("4:3", 4.0f / 3.0f),
        RATIO_16_9("16:9", 16.0f / 9.0f),
        RATIO_1_1("1:1", 1.0f);

        private final String label;
        private final float ratio;

        VideoAspectRatio(String label, float ratio) {
            this.label = label;
            this.ratio = ratio;
        }

        public String label() {
            return label;
        }

        public float ratio() {
            return ratio;
        }

        public VideoAspectRatio next() {
            VideoAspectRatio[] vals = values();
            return vals[(ordinal() + 1) % vals.length];
        }
    }

    public enum VideoBorderStyle {
        VANILLA("Ванільна"),
        MINIMAL("Мінімал"),
        NONE("Без рамки");

        private final String label;

        VideoBorderStyle(String label) {
            this.label = label;
        }

        public String label() {
            return label;
        }

        public VideoBorderStyle next() {
            VideoBorderStyle[] vals = values();
            return vals[(ordinal() + 1) % vals.length];
        }
    }

    public int inputDeviceIndex = -1;  // -1 = OS default
    public int outputDeviceIndex = -1; // -1 = OS default
    public int cameraDeviceIndex = -1; // -1 = OS default
    public float microphoneGain = 1.0f;
    public float masterVolume = 1.0f;
    public float customAudioVolume = 1.0f; // multiplier for SVC LocationSound (AudioPlayer discs / radio)
    public float vadThreshold = 0.08f; // 0.0..1.0 normalized VU threshold
    public boolean voiceActivationAuto = true; // true = pure neural AI voice activation (no manual threshold)
    public boolean pushToTalk = false;
    public int pttHoldMs = 180;        // 0..500 ms release tail after releasing PTT key
    public boolean agcEnabled = false;
    public AtomHudState.DenoiserMode denoiserMode = AtomHudState.DenoiserMode.RNNOISE;

    // Optional single-slot multi-key chords ("" = use vanilla KeyMapping, "NONE" = unbound, "k1+k2+k3" = chord)
    public String keyOpenUi = "";
    public String keyToggleMute = "";
    public String keyToggleDeafen = "";
    public String keyToggleCamera = "";
    public String keyPushToTalk = "";
    public String keyWhisper = "";

    // Head-video settings
    public boolean disableAllVideo = false;
    public boolean videoEnabled = false;
    public VideoTrackMode videoTrackMode = VideoTrackMode.BILLBOARD;
    public VideoAspectRatio videoAspectRatio = VideoAspectRatio.RATIO_4_3;
    public VideoBorderStyle videoBorderStyle = VideoBorderStyle.VANILLA;
    public float videoOffsetX = 0.0f;       // -1.0..+1.0 blocks horizontal offset
    public float videoScale = 1.2f;        // 0.4..1.8
    public float videoHeightOffset = 0.50f; // 0.05..1.2 blocks above head (clears nametag)
    public int videoMaxDistance = 24;       // 4..64 blocks
    public float videoOpacity = 0.95f;      // 0.3..1.0
    public boolean videoMirrored = false;
    public boolean videoVoiceGlow = true;
    public int videoMaxFps = 20;        // 15 or 20 (motion); static scenes drop to ~3 FPS in the native DynamicFpsController
    public boolean showOwnVideoInThirdPerson = true;
    public boolean hideVideoWhenSneaking = false;
    public int maxVideoBitrateKbps = 250;
    public boolean backgroundFaceMask = false;
    public boolean dataSaverMode = false;

    public HudPosition hudPosition = HudPosition.HOTBAR_DOCKED;
    public boolean hudDockRight = false;  // false = left of hotbar, true = right of hotbar
    public int hudOffsetX = 0;            // -200..+200 px
    public int hudOffsetY = 0;            // -120..+120 px
    public float hudScale = 1.0f;         // 0.75..1.75
    public float hudIntensity = 1.0f;     // 0.30..2.00 glow/blink strength
    public boolean hudShowMic = true;
    public boolean hudShowCamera = true;
    public boolean hudBlinkRecDot = true;
    public boolean hudSpeakGlow = true;
    public boolean hudMuteTint = true;
    public boolean showOverheadVoiceIcons = true;
    public boolean hudShowGroupMembers = true;
    public boolean showDebugTelemetry = false;
    public boolean hardwareVideoEncode = true;
    public boolean preferAv1 = false;
    public boolean preferAv1Decode = true;

    public boolean autoCompatSvc = true;
    public boolean autoCompatPlasmo = true;

    // Immersive voice FX & addon ergonomics
    public boolean goatHornAmplifier = true;
    public boolean underwaterAudio = true;
    public boolean radioSquelch = false;
    public boolean autoDucking = true;

    /**
     * Whether the client reports real `distance_mm` / `max_audio_dist_mm` to the SFU
     * in visibility updates, enabling server-side audio fan-out filtering. When off,
     * the client sends legacy zeroed distance fields and is never server-filtered.
     */
    public boolean sendDistanceData = true;
    public boolean onboardingCompleted = false;

    public final Set<UUID> mutedPlayers = new HashSet<>();
    public final Set<UUID> hiddenVideoPlayers = new HashSet<>();
    public final Map<UUID, Float> playerVolumes = new HashMap<>();
    public final Map<String, Float> categoryVolumes = new LinkedHashMap<>();

    public float playerVolume(UUID id) {
        return playerVolumes.getOrDefault(id, 1.0f);
    }

    public void setPlayerVolume(UUID id, float vol) {
        playerVolumes.put(id, Math.max(0.0f, Math.min(2.0f, vol)));
    }

    public float categoryVolume(String id) {
        if (id == null || id.isBlank()) return 1.0f;
        return categoryVolumes.getOrDefault(id, 1.0f);
    }

    public void setCategoryVolume(String id, float vol) {
        if (id == null || id.isBlank()) return;
        categoryVolumes.put(id, Math.max(0.0f, Math.min(2.0f, vol)));
    }

    public boolean isCornerHud() {
        return hudPosition == HudPosition.BOTTOM_LEFT
                || hudPosition == HudPosition.BOTTOM_RIGHT
                || hudPosition == HudPosition.TOP_LEFT
                || hudPosition == HudPosition.TOP_RIGHT;
    }

    /** Applies a clean activity/HUD preset while preserving user preferences where sensible. */
    public void applyHudPreset(HudPosition pos) {
        hudPosition = pos;
        hudOffsetX = 0;
        hudOffsetY = 0;
        switch (pos) {
            case HOTBAR_ONLY -> {
                hudShowMic = false;
                hudShowCamera = false;
                hudScale = 1.0f;
                hudBlinkRecDot = true;
                hudSpeakGlow = true;
                hudMuteTint = true;
            }
            case ABOVE_HOTBAR -> {
                hudShowMic = true;
                hudShowCamera = true;
                hudScale = 0.80f;
                hudBlinkRecDot = true;
                hudSpeakGlow = true;
                hudMuteTint = true;
            }
            case HOTBAR_DOCKED -> {
                hudShowMic = true;
                hudShowCamera = true;
                hudScale = 1.0f;
                hudBlinkRecDot = true;
                hudSpeakGlow = true;
                hudMuteTint = true;
            }
            case BOTTOM_LEFT, BOTTOM_RIGHT, TOP_LEFT, TOP_RIGHT -> {
                hudShowMic = true;
                hudShowCamera = true;
                hudScale = 0.90f;
                hudBlinkRecDot = true;
                hudSpeakGlow = true;
                hudMuteTint = true;
            }
            case HIDDEN -> {}
        }
    }

    public void resetToDefaults() {
        inputDeviceIndex = -1;
        outputDeviceIndex = -1;
        cameraDeviceIndex = -1;
        microphoneGain = 1.0f;
        masterVolume = 1.0f;
        customAudioVolume = 1.0f;
        categoryVolumes.clear();
        vadThreshold = 0.08f;
        voiceActivationAuto = true;
        pushToTalk = false;
        pttHoldMs = 180;
        agcEnabled = false;
        denoiserMode = AtomHudState.DenoiserMode.RNNOISE;
        disableAllVideo = false;
        videoEnabled = false;
        videoTrackMode = VideoTrackMode.BILLBOARD;
        videoAspectRatio = VideoAspectRatio.RATIO_4_3;
        videoBorderStyle = VideoBorderStyle.VANILLA;
        videoOffsetX = 0.0f;
        videoScale = 1.2f;
        videoHeightOffset = 0.50f;
        videoMaxDistance = 24;
        videoOpacity = 0.95f;
        videoMirrored = false;
        videoVoiceGlow = true;
        videoMaxFps = 20;
        showOwnVideoInThirdPerson = true;
        hideVideoWhenSneaking = false;
        maxVideoBitrateKbps = 250;
        backgroundFaceMask = false;
        dataSaverMode = false;
        hudPosition = HudPosition.HOTBAR_DOCKED;
        hudDockRight = false;
        hudOffsetX = 0;
        hudOffsetY = 0;
        hudScale = 1.0f;
        hudIntensity = 1.0f;
        hudShowCamera = true;
        hudBlinkRecDot = true;
        hudSpeakGlow = true;
        hudMuteTint = true;
        showOverheadVoiceIcons = true;
        hudShowGroupMembers = true;
        showDebugTelemetry = false;
        hardwareVideoEncode = true;
        preferAv1 = false;
        preferAv1Decode = true;
        autoCompatSvc = true;
        autoCompatPlasmo = true;
        goatHornAmplifier = true;
        underwaterAudio = true;
        radioSquelch = false;
        autoDucking = true;
        sendDistanceData = true;
    }

    public void load(Path file) {
        if (!Files.isRegularFile(file)) {
            return;
        }
        Properties p = new Properties();
        try (InputStream in = Files.newInputStream(file)) {
            p.load(in);
            inputDeviceIndex = parseInt(p, "inputDeviceIndex", inputDeviceIndex);
            outputDeviceIndex = parseInt(p, "outputDeviceIndex", outputDeviceIndex);
            cameraDeviceIndex = parseInt(p, "cameraDeviceIndex", cameraDeviceIndex);
            microphoneGain = parseFloat(p, "microphoneGain", microphoneGain);
            masterVolume = parseFloat(p, "masterVolume", masterVolume);
            customAudioVolume = Math.max(0.0f, Math.min(2.0f, parseFloat(p, "customAudioVolume", customAudioVolume)));
            vadThreshold = parseFloat(p, "vadThreshold", vadThreshold);
            voiceActivationAuto = Boolean.parseBoolean(p.getProperty("voiceActivationAuto", String.valueOf(voiceActivationAuto)));
            pushToTalk = Boolean.parseBoolean(p.getProperty("pushToTalk", String.valueOf(pushToTalk)));
            pttHoldMs = Math.max(0, Math.min(500, parseInt(p, "pttHoldMs", pttHoldMs)));
            agcEnabled = Boolean.parseBoolean(p.getProperty("agcEnabled", String.valueOf(agcEnabled)));
            disableAllVideo = Boolean.parseBoolean(p.getProperty("disableAllVideo", String.valueOf(disableAllVideo)));
            videoEnabled = Boolean.parseBoolean(p.getProperty("videoEnabled", String.valueOf(videoEnabled)));
            videoOffsetX = parseFloat(p, "videoOffsetX", videoOffsetX);
            videoScale = parseFloat(p, "videoScale", videoScale);
            videoHeightOffset = parseFloat(p, "videoHeightOffset", videoHeightOffset);
            videoMaxDistance = parseInt(p, "videoMaxDistance", videoMaxDistance);
            videoOpacity = parseFloat(p, "videoOpacity", videoOpacity);
            videoMirrored = Boolean.parseBoolean(p.getProperty("videoMirrored", String.valueOf(videoMirrored)));
            videoVoiceGlow = Boolean.parseBoolean(p.getProperty("videoVoiceGlow", String.valueOf(videoVoiceGlow)));
            videoMaxFps = parseInt(p, "videoMaxFps", videoMaxFps) <= 15 ? 15 : 20;
            showOwnVideoInThirdPerson = Boolean.parseBoolean(p.getProperty("showOwnVideoInThirdPerson", String.valueOf(showOwnVideoInThirdPerson)));
            hideVideoWhenSneaking = Boolean.parseBoolean(p.getProperty("hideVideoWhenSneaking", String.valueOf(hideVideoWhenSneaking)));
            maxVideoBitrateKbps = parseInt(p, "maxVideoBitrateKbps", maxVideoBitrateKbps);
            backgroundFaceMask = false;
            dataSaverMode = Boolean.parseBoolean(p.getProperty("dataSaverMode", String.valueOf(dataSaverMode)));
            showDebugTelemetry = Boolean.parseBoolean(p.getProperty("showDebugTelemetry", String.valueOf(showDebugTelemetry)));
            hardwareVideoEncode = Boolean.parseBoolean(p.getProperty("hardwareVideoEncode", String.valueOf(hardwareVideoEncode)));
            preferAv1 = Boolean.parseBoolean(p.getProperty("preferAv1", String.valueOf(preferAv1)));
            preferAv1Decode = Boolean.parseBoolean(p.getProperty("preferAv1Decode", String.valueOf(preferAv1Decode)));
            hudDockRight = Boolean.parseBoolean(p.getProperty("hudDockRight", String.valueOf(hudDockRight)));
            hudOffsetX = parseInt(p, "hudOffsetX", hudOffsetX);
            hudOffsetY = parseInt(p, "hudOffsetY", hudOffsetY);
            hudScale = parseFloat(p, "hudScale", hudScale);
            hudIntensity = Math.max(0.30f, Math.min(2.0f, parseFloat(p, "hudIntensity", hudIntensity)));
            hudShowMic = Boolean.parseBoolean(p.getProperty("hudShowMic", String.valueOf(hudShowMic)));
            hudShowCamera = Boolean.parseBoolean(p.getProperty("hudShowCamera", String.valueOf(hudShowCamera)));
            hudBlinkRecDot = Boolean.parseBoolean(p.getProperty("hudBlinkRecDot", String.valueOf(hudBlinkRecDot)));
            hudSpeakGlow = Boolean.parseBoolean(p.getProperty("hudSpeakGlow", String.valueOf(hudSpeakGlow)));
            hudMuteTint = Boolean.parseBoolean(p.getProperty("hudMuteTint", String.valueOf(hudMuteTint)));
            showOverheadVoiceIcons = Boolean.parseBoolean(p.getProperty("showOverheadVoiceIcons", String.valueOf(showOverheadVoiceIcons)));
            hudShowGroupMembers = Boolean.parseBoolean(p.getProperty("hudShowGroupMembers", String.valueOf(hudShowGroupMembers)));
            keyOpenUi = p.getProperty("keyOpenUi", "").trim();
            keyToggleMute = p.getProperty("keyToggleMute", "").trim();
            keyToggleDeafen = p.getProperty("keyToggleDeafen", "").trim();
            keyToggleCamera = p.getProperty("keyToggleCamera", "").trim();
            keyPushToTalk = p.getProperty("keyPushToTalk", "").trim();
            keyWhisper = p.getProperty("keyWhisper", "").trim();
            autoCompatSvc = true;
            autoCompatPlasmo = true;
            goatHornAmplifier = Boolean.parseBoolean(p.getProperty("goatHornAmplifier", String.valueOf(goatHornAmplifier)));
            underwaterAudio = Boolean.parseBoolean(p.getProperty("underwaterAudio", String.valueOf(underwaterAudio)));
            radioSquelch = Boolean.parseBoolean(p.getProperty("radioSquelch", String.valueOf(radioSquelch)));
            autoDucking = Boolean.parseBoolean(p.getProperty("autoDucking", String.valueOf(autoDucking)));
            sendDistanceData = Boolean.parseBoolean(p.getProperty("sendDistanceData", String.valueOf(sendDistanceData)));
            onboardingCompleted = Boolean.parseBoolean(p.getProperty("onboardingCompleted", String.valueOf(onboardingCompleted)));
            try {
                denoiserMode = AtomHudState.DenoiserMode.valueOf(p.getProperty("denoiserMode", denoiserMode.name()));
            } catch (IllegalArgumentException ignored) {}
            try {
                hudPosition = HudPosition.valueOf(p.getProperty("hudPosition", hudPosition.name()));
                if (hudPosition == HudPosition.ABOVE_HOTBAR) {
                    hudPosition = HudPosition.HOTBAR_DOCKED;
                }
            } catch (IllegalArgumentException ignored) {}
            try {
                videoTrackMode = VideoTrackMode.valueOf(p.getProperty("videoTrackMode", videoTrackMode.name()));
            } catch (IllegalArgumentException ignored) {}
            try {
                videoAspectRatio = VideoAspectRatio.valueOf(p.getProperty("videoAspectRatio", videoAspectRatio.name()));
            } catch (IllegalArgumentException ignored) {}
            try {
                videoBorderStyle = VideoBorderStyle.valueOf(p.getProperty("videoBorderStyle", videoBorderStyle.name()));
            } catch (IllegalArgumentException ignored) {}

            parseUuidSet(p.getProperty("mutedPlayers", ""), mutedPlayers);
            parseUuidSet(p.getProperty("hiddenVideoPlayers", ""), hiddenVideoPlayers);
            playerVolumes.clear();
            String vols = p.getProperty("playerVolumes", "");
            if (!vols.isBlank()) {
                for (String pair : vols.split(",")) {
                    int eq = pair.indexOf('=');
                    if (eq > 0) {
                        try {
                            playerVolumes.put(UUID.fromString(pair.substring(0, eq).trim()),
                                    Float.parseFloat(pair.substring(eq + 1).trim()));
                        } catch (IllegalArgumentException ignored) {}
                    }
                }
            }
            categoryVolumes.clear();
            String catVols = p.getProperty("categoryVolumes", "");
            if (!catVols.isBlank()) {
                for (String pair : catVols.split(",")) {
                    int eq = pair.indexOf('=');
                    if (eq > 0) {
                        try {
                            String cid = pair.substring(0, eq).trim();
                            float cv = Math.max(0.0f, Math.min(2.0f, Float.parseFloat(pair.substring(eq + 1).trim())));
                            if (!cid.isEmpty()) categoryVolumes.put(cid, cv);
                        } catch (IllegalArgumentException ignored) {}
                    }
                }
            }
        } catch (IOException ignored) {}
    }

    public void save(Path file) {
        Properties p = new Properties();
        p.setProperty("inputDeviceIndex", String.valueOf(inputDeviceIndex));
        p.setProperty("outputDeviceIndex", String.valueOf(outputDeviceIndex));
        p.setProperty("cameraDeviceIndex", String.valueOf(cameraDeviceIndex));
        p.setProperty("microphoneGain", String.valueOf(microphoneGain));
        p.setProperty("masterVolume", String.valueOf(masterVolume));
        p.setProperty("customAudioVolume", String.valueOf(customAudioVolume));
        p.setProperty("vadThreshold", String.valueOf(vadThreshold));
        p.setProperty("voiceActivationAuto", String.valueOf(voiceActivationAuto));
        p.setProperty("pushToTalk", String.valueOf(pushToTalk));
        p.setProperty("pttHoldMs", String.valueOf(pttHoldMs));
        p.setProperty("agcEnabled", String.valueOf(agcEnabled));
        p.setProperty("denoiserMode", denoiserMode.name());
        p.setProperty("disableAllVideo", String.valueOf(disableAllVideo));
        p.setProperty("videoEnabled", String.valueOf(videoEnabled));
        p.setProperty("videoTrackMode", videoTrackMode.name());
        p.setProperty("videoAspectRatio", videoAspectRatio.name());
        p.setProperty("videoBorderStyle", videoBorderStyle.name());
        p.setProperty("videoOffsetX", String.valueOf(videoOffsetX));
        p.setProperty("videoScale", String.valueOf(videoScale));
        p.setProperty("videoHeightOffset", String.valueOf(videoHeightOffset));
        p.setProperty("videoMaxDistance", String.valueOf(videoMaxDistance));
        p.setProperty("videoOpacity", String.valueOf(videoOpacity));
        p.setProperty("videoMirrored", String.valueOf(videoMirrored));
        p.setProperty("videoVoiceGlow", String.valueOf(videoVoiceGlow));
        p.setProperty("videoMaxFps", String.valueOf(videoMaxFps));
        p.setProperty("showOwnVideoInThirdPerson", String.valueOf(showOwnVideoInThirdPerson));
        p.setProperty("hideVideoWhenSneaking", String.valueOf(hideVideoWhenSneaking));
        p.setProperty("maxVideoBitrateKbps", String.valueOf(maxVideoBitrateKbps));
        p.setProperty("backgroundFaceMask", String.valueOf(backgroundFaceMask));
        p.setProperty("dataSaverMode", String.valueOf(dataSaverMode));
        p.setProperty("hudPosition", hudPosition.name());
        p.setProperty("hudDockRight", String.valueOf(hudDockRight));
        p.setProperty("hudOffsetX", String.valueOf(hudOffsetX));
        p.setProperty("hudOffsetY", String.valueOf(hudOffsetY));
        p.setProperty("hudScale", String.valueOf(hudScale));
        p.setProperty("hudIntensity", String.valueOf(hudIntensity));
        p.setProperty("hudShowMic", String.valueOf(hudShowMic));
        p.setProperty("hudShowCamera", String.valueOf(hudShowCamera));
        p.setProperty("hudBlinkRecDot", String.valueOf(hudBlinkRecDot));
        p.setProperty("hudSpeakGlow", String.valueOf(hudSpeakGlow));
        p.setProperty("hudMuteTint", String.valueOf(hudMuteTint));
        p.setProperty("showOverheadVoiceIcons", String.valueOf(showOverheadVoiceIcons));
        p.setProperty("hudShowGroupMembers", String.valueOf(hudShowGroupMembers));
        p.setProperty("keyOpenUi", keyOpenUi == null ? "" : keyOpenUi);
        p.setProperty("keyToggleMute", keyToggleMute == null ? "" : keyToggleMute);
        p.setProperty("keyToggleDeafen", keyToggleDeafen == null ? "" : keyToggleDeafen);
        p.setProperty("keyToggleCamera", keyToggleCamera == null ? "" : keyToggleCamera);
        p.setProperty("keyPushToTalk", keyPushToTalk == null ? "" : keyPushToTalk);
        p.setProperty("keyWhisper", keyWhisper == null ? "" : keyWhisper);
        p.setProperty("showDebugTelemetry", String.valueOf(showDebugTelemetry));
        p.setProperty("hardwareVideoEncode", String.valueOf(hardwareVideoEncode));
        p.setProperty("preferAv1", String.valueOf(preferAv1));
        p.setProperty("preferAv1Decode", String.valueOf(preferAv1Decode));
        p.setProperty("autoCompatSvc", String.valueOf(autoCompatSvc));
        p.setProperty("autoCompatPlasmo", String.valueOf(autoCompatPlasmo));
        p.setProperty("goatHornAmplifier", String.valueOf(goatHornAmplifier));
        p.setProperty("underwaterAudio", String.valueOf(underwaterAudio));
        p.setProperty("radioSquelch", String.valueOf(radioSquelch));
        p.setProperty("autoDucking", String.valueOf(autoDucking));
        p.setProperty("sendDistanceData", String.valueOf(sendDistanceData));
        p.setProperty("onboardingCompleted", String.valueOf(onboardingCompleted));
        p.setProperty("mutedPlayers", joinUuids(mutedPlayers));
        p.setProperty("hiddenVideoPlayers", joinUuids(hiddenVideoPlayers));
        StringBuilder vb = new StringBuilder();
        for (Map.Entry<UUID, Float> e : playerVolumes.entrySet()) {
            if (!vb.isEmpty()) vb.append(',');
            vb.append(e.getKey()).append('=').append(e.getValue());
        }
        p.setProperty("playerVolumes", vb.toString());
        StringBuilder cb = new StringBuilder();
        for (Map.Entry<String, Float> e : categoryVolumes.entrySet()) {
            if (!cb.isEmpty()) cb.append(',');
            cb.append(e.getKey()).append('=').append(e.getValue());
        }
        p.setProperty("categoryVolumes", cb.toString());
        try {
            if (file.getParent() != null) {
                Files.createDirectories(file.getParent());
            }
            try (OutputStream out = Files.newOutputStream(file)) {
                p.store(out, "Atom Configuration");
            }
        } catch (IOException ignored) {}
    }

    private static void parseUuidSet(String csv, Set<UUID> target) {
        target.clear();
        if (csv == null || csv.isBlank()) return;
        for (String s : csv.split(",")) {
            try {
                target.add(UUID.fromString(s.trim()));
            } catch (IllegalArgumentException ignored) {}
        }
    }

    private static String joinUuids(Set<UUID> set) {
        StringBuilder sb = new StringBuilder();
        for (UUID id : set) {
            if (!sb.isEmpty()) sb.append(',');
            sb.append(id);
        }
        return sb.toString();
    }

    private static int parseInt(Properties p, String key, int fallback) {
        try {
            return Integer.parseInt(p.getProperty(key, String.valueOf(fallback)));
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private static float parseFloat(Properties p, String key, float fallback) {
        try {
            return Float.parseFloat(p.getProperty(key, String.valueOf(fallback)));
        } catch (NumberFormatException e) {
            return fallback;
        }
    }
}
