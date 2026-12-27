package dev.atom.voice.api;

import java.util.UUID;

/**
 * Event listener interface for third-party Atom addons and server integrations.
 */
public interface AtomEventListener {
    default void onPlayerConnected(UUID playerId, String playerName) {}
    default void onPlayerDisconnected(UUID playerId, String playerName) {}
    default void onPlayerMuteChanged(UUID playerId, boolean muted) {}
    default void onConfigReloaded() {}
}
