package dev.atom.voice.config;

import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.ui.AtomHudState;

import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Locale;
import java.util.Properties;
import java.util.UUID;

/**
 * Zero-dependency 1-click migration helper importing client settings and per-player volumes
 * from Simple Voice Chat (`config/voicechat/*.properties`) or Plasmo Voice (`config/plasmovoice/client.toml`).
 */
public final class AtomMigration {
    private static volatile AtomNative NATIVE;

    private AtomMigration() {}

    public static void bindNative(AtomNative api) {
        NATIVE = api;
    }

    public record MigrationResult(boolean success, String source, int importedVolumes) {}

    public static boolean hasSvcConfig(Path gameDir) {
        if (gameDir == null) return false;
        Path dir = gameDir.resolve("config").resolve("voicechat");
        return Files.isRegularFile(dir.resolve("voicechat-client.properties"))
                || Files.isRegularFile(dir.resolve("voicechat-volumes.properties"));
    }

    public static boolean hasPlasmoConfig(Path gameDir) {
        if (gameDir == null) return false;
        return Files.isRegularFile(gameDir.resolve("config").resolve("plasmovoice").resolve("client.toml"));
    }

    public static MigrationResult importFromSvc(Path gameDir, AtomConfig cfg) {
        if (gameDir == null || cfg == null) return new MigrationResult(false, "SVC", 0);
        Path dir = gameDir.resolve("config").resolve("voicechat");
        Path clientFile = dir.resolve("voicechat-client.properties");
        Path volumesFile = dir.resolve("voicechat-volumes.properties");
        boolean any = false;
        int importedVols = 0;

        if (Files.isRegularFile(clientFile)) {
            Properties p = new Properties();
            try (InputStreamReader in = new InputStreamReader(Files.newInputStream(clientFile), StandardCharsets.UTF_8)) {
                p.load(in);
                any = true;
                String vVol = p.getProperty("voice_chat_volume");
                if (vVol != null) {
                    cfg.masterVolume = clamp(parseFloat(vVol, cfg.masterVolume), 0.0f, 2.0f);
                }
                String mAmp = p.getProperty("microphone_amplification");
                if (mAmp != null) {
                    cfg.microphoneGain = clamp(parseFloat(mAmp, cfg.microphoneGain), 0.0f, 2.0f);
                }
                String thr = p.getProperty("voice_activation_threshold");
                if (thr != null) {
                    double db = parseDouble(thr, -50.0);
                    double linear = Math.pow(10.0, db / 20.0);
                    cfg.vadThreshold = clamp((float) linear, 0.01f, 0.95f);
                }
                String act = p.getProperty("microphone_activation_type");
                if (act != null) {
                    String up = act.trim().toUpperCase(Locale.ROOT);
                    if ("PTT".equals(up)) {
                        cfg.pushToTalk = true;
                    } else if ("VOICE".equals(up)) {
                        cfg.pushToTalk = false;
                    }
                }
                String den = p.getProperty("denoiser");
                if (den != null) {
                    cfg.denoiserMode = Boolean.parseBoolean(den.trim())
                            ? AtomHudState.DenoiserMode.RNNOISE
                            : AtomHudState.DenoiserMode.OFF;
                }
            } catch (IOException ignored) {}
        }

        if (Files.isRegularFile(volumesFile)) {
            Properties vp = new Properties();
            try (InputStreamReader in = new InputStreamReader(Files.newInputStream(volumesFile), StandardCharsets.UTF_8)) {
                vp.load(in);
                any = true;
                for (String key : vp.stringPropertyNames()) {
                    try {
                        UUID id = UUID.fromString(key.trim());
                        float vol = clamp(parseFloat(vp.getProperty(key), 1.0f), 0.0f, 2.0f);
                        cfg.playerVolumes.put(id, vol);
                        importedVols++;
                    } catch (IllegalArgumentException ignored) {}
                }
            } catch (IOException ignored) {}
            AtomNative api = NATIVE;
            if (api != null) {
                try {
                    String raw = Files.readString(volumesFile, StandardCharsets.UTF_8);
                    int rustCount = api.compatCountSvcVolumes(raw);
                    if (rustCount > 0) importedVols = rustCount;
                } catch (Throwable ignored) {}
            }
        }

        return new MigrationResult(any, "SVC", importedVols);
    }

    public static MigrationResult importFromPlasmo(Path gameDir, AtomConfig cfg) {
        if (gameDir == null || cfg == null) return new MigrationResult(false, "Plasmo", 0);
        Path file = gameDir.resolve("config").resolve("plasmovoice").resolve("client.toml");
        if (!Files.isRegularFile(file)) {
            return new MigrationResult(false, "Plasmo", 0);
        }
        try {
            List<String> lines = Files.readAllLines(file, StandardCharsets.UTF_8);
            boolean matched = false;
            for (String raw : lines) {
                String line = raw.trim();
                if (line.isEmpty() || line.startsWith("#") || line.startsWith("[")) continue;
                int eq = line.indexOf('=');
                if (eq <= 0) continue;
                String key = line.substring(0, eq).trim().toLowerCase(Locale.ROOT);
                String val = line.substring(eq + 1).trim();
                int comment = val.indexOf('#');
                if (comment >= 0) val = val.substring(0, comment).trim();
                if (val.startsWith("\"") && val.endsWith("\"") && val.length() >= 2) {
                    val = val.substring(1, val.length() - 1);
                }

                switch (key) {
                    case "volume", "voice_volume" -> {
                        cfg.masterVolume = clamp(parseFloat(val, cfg.masterVolume), 0.0f, 2.0f);
                        matched = true;
                    }
                    case "activation_threshold" -> {
                        double v = parseDouble(val, -30.0);
                        double linear = v <= 0.0 ? Math.pow(10.0, v / 20.0) : v;
                        cfg.vadThreshold = clamp((float) linear, 0.01f, 0.95f);
                        matched = true;
                    }
                    case "noise_suppression", "rnnoise" -> {
                        cfg.denoiserMode = Boolean.parseBoolean(val)
                                ? AtomHudState.DenoiserMode.RNNOISE
                                : AtomHudState.DenoiserMode.OFF;
                        matched = true;
                    }
                    case "push_to_talk" -> {
                        cfg.pushToTalk = Boolean.parseBoolean(val);
                        matched = true;
                    }
                    default -> {}
                }
            }
            return new MigrationResult(matched || !lines.isEmpty(), "Plasmo", 0);
        } catch (IOException e) {
            return new MigrationResult(false, "Plasmo", 0);
        }
    }

    private static float parseFloat(String s, float fallback) {
        try {
            return Float.parseFloat(s.trim());
        } catch (Exception e) {
            return fallback;
        }
    }

    private static double parseDouble(String s, double fallback) {
        try {
            return Double.parseDouble(s.trim());
        } catch (Exception e) {
            return fallback;
        }
    }

    private static float clamp(float v, float min, float max) {
        return Math.max(min, Math.min(max, v));
    }
}
