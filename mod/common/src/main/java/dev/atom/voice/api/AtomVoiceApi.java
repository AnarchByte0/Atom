package dev.atom.voice.api;

import dev.atom.voice.net.ServerProtocolDetector;

import java.util.UUID;

/**
 * Public integration API for third-party Minecraft mods/plugins (radios, regions, events).
 */
public interface AtomVoiceApi {
    ServerProtocolDetector.ProtocolKind activeProtocol();

    boolean isPlayerMuted(UUID playerId);

    void setPlayerMuted(UUID playerId, boolean muted);

    boolean isPlayerVideoHidden(UUID playerId);

    void setPlayerVideoHidden(UUID playerId, boolean hidden);
}
