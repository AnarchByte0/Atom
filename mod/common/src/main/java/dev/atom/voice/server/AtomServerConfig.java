package dev.atom.voice.server;

import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

/**
 * Persistent server-side configuration shared by Fabric, NeoForge, Paper/Purpur, and Velocity.
 * Stored as a clean, commented UTF-8 `atom-server.properties` file.
 */
public final class AtomServerConfig {
    // Network
    public String bindAddress = "0.0.0.0";
    public int udpPort = 24455;
    public String udpHost = "";

    // Voice & Groups
    public int maxVoiceDistance = 48;
    public int whisperDistance = 16;
    public boolean allowWhisper = true;
    public int maxSpeakersPerViewer = 12;
    public boolean allowGroups = true;
    public int maxGroupSize = 0;
    public boolean allowBroadcast = true;
    public boolean sculkActivation = false;

    // Video
    public boolean allowVideo = true;
    public int maxVideoDistance = 32;
    public int maxVideoFps = 30;
    public boolean allowAv1 = true;

    // Traffic Limits (0 = unlimited)
    public int maxPlayerBitrateKbps = 400;
    public int maxServerBitrateMbps = 50;

    // Moderation & Security
    public boolean requireVoiceMod = false;
    public String kickMessage = "This server requires the Atom Voice mod.";
    public int keyRotationMinutes = 20;
    public boolean logConnections = false;

    public void load(Path file) {
        if (file == null) return;
        if (!Files.exists(file)) {
            save(file);
            return;
        }
        Properties p = new Properties();
        try (InputStreamReader in = new InputStreamReader(Files.newInputStream(file), StandardCharsets.UTF_8)) {
            p.load(in);
            // Network
            bindAddress = trimOr(p.getProperty("bindAddress"), bindAddress);
            udpPort = clamp(parseInt(p, "udpPort", udpPort), 1, 65535);
            udpHost = trimOr(p.getProperty("udpHost"), udpHost);

            // Voice & Groups
            maxVoiceDistance = clamp(parseInt(p, "maxVoiceDistance", maxVoiceDistance), 4, 256);
            whisperDistance = clamp(parseInt(p, "whisperDistance", whisperDistance), 2, maxVoiceDistance);
            allowWhisper = parseBool(p, "allowWhisper", allowWhisper);
            maxSpeakersPerViewer = clamp(parseInt(p, "maxSpeakersPerViewer", maxSpeakersPerViewer), 1, 64);
            allowGroups = parseBool(p, "allowGroups", allowGroups);
            maxGroupSize = clamp(parseInt(p, "maxGroupSize", maxGroupSize), 0, 500);
            allowBroadcast = parseBool(p, "allowBroadcast", allowBroadcast);
            sculkActivation = parseBool(p, "sculkActivation", sculkActivation);

            // Video
            allowVideo = parseBool(p, "allowVideo", allowVideo);
            maxVideoDistance = clamp(parseInt(p, "maxVideoDistance", maxVideoDistance), 4, 128);
            maxVideoFps = clamp(parseInt(p, "maxVideoFps", maxVideoFps), 5, 60);
            allowAv1 = parseBool(p, "allowAv1", allowAv1);

            // Traffic Limits
            maxPlayerBitrateKbps = clamp(parseInt(p, "maxPlayerBitrateKbps", maxPlayerBitrateKbps), 0, 10_000);
            maxServerBitrateMbps = clamp(parseInt(p, "maxServerBitrateMbps", maxServerBitrateMbps), 0, 10_000);

            // Moderation & Security
            requireVoiceMod = parseBool(p, "requireVoiceMod", requireVoiceMod);
            kickMessage = trimOr(p.getProperty("kickMessage"), kickMessage);
            keyRotationMinutes = clamp(parseInt(p, "keyRotationMinutes", keyRotationMinutes), 0, 1440);
            logConnections = parseBool(p, "logConnections", logConnections);
        } catch (IOException ignored) {}
    }

    public void save(Path file) {
        if (file == null) return;
        String content = """
                # ==============================================================================
                # Atom Server Configuration (Fabric / NeoForge / Paper / Velocity)
                # Restart or reload after editing this file.
                # ==============================================================================

                # --- Network ---
                # Local interface IP to bind the UDP SFU socket (use 0.0.0.0 for all interfaces).
                bindAddress=%s
                # UDP port used by Atom voice & video traffic (1-65535).
                udpPort=%d
                # Public IP or domain sent to clients. Leave empty to auto-use the server address.
                udpHost=%s

                # --- Voice & Groups ---
                # Maximum proximity voice distance in blocks (4-256).
                maxVoiceDistance=%d
                # Maximum whisper distance in blocks (2-maxVoiceDistance).
                whisperDistance=%d
                # Allow players to use Whisper mode.
                allowWhisper=%s
                # Maximum simultaneous speakers forwarded to each player (1-64).
                maxSpeakersPerViewer=%d
                # Allow players to create and join voice groups.
                allowGroups=%s
                # Maximum members per voice group (0 = unlimited).
                maxGroupSize=%d
                # Allow admins / players with atom.broadcast to speak server-wide via /atom broadcast.
                allowBroadcast=%s
                # Trigger Sculk sensors and Warden from player voice activity (requires server integration).
                sculkActivation=%s

                # --- Video ---
                # Allow overhead webcam video streams.
                allowVideo=%s
                # Maximum distance in blocks at which player cameras are forwarded (4-128).
                maxVideoDistance=%d
                # Maximum camera frame rate cap (5-60).
                maxVideoFps=%d
                # Allow AV1 negotiation when sender HW-encodes and all viewers can decode AV1.
                allowAv1=%s

                # --- Traffic Limits (Video Shedding) ---
                # Audio is always prioritized; when caps are exceeded, video packets are shed first.
                # Per-player video upload cap in kbps (0 = unlimited, recommended: 250-600).
                maxPlayerBitrateKbps=%d
                # Total server-wide video egress cap in Mbps (0 = unlimited, recommended: 20-100).
                maxServerBitrateMbps=%d

                # --- Moderation & Security ---
                # Disconnect players who join without the Atom client mod.
                requireVoiceMod=%s
                # Message shown when a player is kicked due to requireVoiceMod=true.
                kickMessage=%s
                # Control-key rotation interval in minutes (0 = disabled, recommended: 15-30).
                keyRotationMinutes=%d
                # Log every UDP session connect/disconnect to the server console.
                logConnections=%s
                """.formatted(
                escape(bindAddress),
                udpPort,
                escape(udpHost),
                maxVoiceDistance,
                whisperDistance,
                allowWhisper,
                maxSpeakersPerViewer,
                allowGroups,
                maxGroupSize,
                allowBroadcast,
                sculkActivation,
                allowVideo,
                maxVideoDistance,
                maxVideoFps,
                allowAv1,
                maxPlayerBitrateKbps,
                maxServerBitrateMbps,
                requireVoiceMod,
                escape(kickMessage),
                keyRotationMinutes,
                logConnections
        );
        try {
            if (file.getParent() != null) {
                Files.createDirectories(file.getParent());
            }
            Files.writeString(file, content, StandardCharsets.UTF_8);
        } catch (IOException ignored) {}
    }

    private static int parseInt(Properties p, String key, int fallback) {
        try {
            return Integer.parseInt(p.getProperty(key, String.valueOf(fallback)).trim());
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private static boolean parseBool(Properties p, String key, boolean fallback) {
        String raw = p.getProperty(key);
        if (raw == null || raw.isBlank()) return fallback;
        return Boolean.parseBoolean(raw.trim());
    }

    private static String trimOr(String value, String fallback) {
        return value == null ? fallback : value.trim();
    }

    private static int clamp(int value, int min, int max) {
        return Math.max(min, Math.min(max, value));
    }

    private static String escape(String value) {
        if (value == null) return "";
        return value.replace("\\", "\\\\").replace("\r", "").replace("\n", "\\n");
    }
}
