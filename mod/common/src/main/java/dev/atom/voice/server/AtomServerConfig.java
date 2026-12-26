package dev.atom.voice.server;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

/**
 * Persistent server-side configuration shared by Fabric, NeoForge, Paper/Purpur, and Velocity.
 * Stored as `config/atom-server.properties` (or plugin data folder).
 */
public final class AtomServerConfig {
    public int udpPort = 24455;
    public String udpHost = "";
    public int maxVoiceDistance = 48;
    public boolean allowVideo = true;
    public boolean allowGroups = true;

    public void load(Path file) {
        if (file == null) return;
        if (!Files.exists(file)) {
            save(file);
            return;
        }
        Properties p = new Properties();
        try (InputStream in = Files.newInputStream(file)) {
            p.load(in);
            udpPort = parseInt(p, "udpPort", udpPort);
            udpHost = p.getProperty("udpHost", udpHost).trim();
            maxVoiceDistance = Math.max(4, Math.min(256, parseInt(p, "maxVoiceDistance", maxVoiceDistance)));
            allowVideo = Boolean.parseBoolean(p.getProperty("allowVideo", String.valueOf(allowVideo)));
            allowGroups = Boolean.parseBoolean(p.getProperty("allowGroups", String.valueOf(allowGroups)));
        } catch (IOException ignored) {}
    }

    public void save(Path file) {
        if (file == null) return;
        Properties p = new Properties();
        p.setProperty("udpPort", String.valueOf(udpPort));
        p.setProperty("udpHost", udpHost == null ? "" : udpHost);
        p.setProperty("maxVoiceDistance", String.valueOf(maxVoiceDistance));
        p.setProperty("allowVideo", String.valueOf(allowVideo));
        p.setProperty("allowGroups", String.valueOf(allowGroups));
        try {
            if (file.getParent() != null) {
                Files.createDirectories(file.getParent());
            }
            try (OutputStream out = Files.newOutputStream(file)) {
                p.store(out, "Atom Server Configuration");
            }
        } catch (IOException ignored) {}
    }

    private static int parseInt(Properties p, String key, int fallback) {
        try {
            return Integer.parseInt(p.getProperty(key, String.valueOf(fallback)).trim());
        } catch (NumberFormatException e) {
            return fallback;
        }
    }
}
