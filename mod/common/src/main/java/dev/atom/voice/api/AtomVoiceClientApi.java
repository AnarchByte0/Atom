package dev.atom.voice.api;

import java.util.List;
import java.util.UUID;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.BiConsumer;

/**
 * Public client-side voice state API for third-party mods such as Figura,
 * TalkingHeads, Flashback, HUD addons, and avatar animation scripts.
 *
 * All methods are safe to call before the client initializes or when offline.
 */
public final class AtomVoiceClientApi {
    private AtomVoiceClientApi() {}

    public interface Provider {
        boolean isConnected();

        String activeProtocol();

        boolean isLocalMuted();

        boolean isLocalDeafened();

        boolean isLocalSpeaking();

        float localVoiceLevel();

        boolean isPlayerSpeaking(UUID playerUuid);

        boolean isPlayerConnected(UUID playerUuid);

        String activeGroupName();
    }

    private static volatile Provider provider;
    private static final List<BiConsumer<UUID, Boolean>> SPEAKING_LISTENERS = new CopyOnWriteArrayList<>();

    public static void bindProvider(Provider p) {
        provider = p;
    }

    public static boolean isConnected() {
        Provider p = provider;
        return p != null && p.isConnected();
    }

    public static String activeProtocol() {
        Provider p = provider;
        return p != null ? p.activeProtocol() : "NONE";
    }

    public static boolean isLocalMuted() {
        Provider p = provider;
        return p != null && p.isLocalMuted();
    }

    public static boolean isLocalDeafened() {
        Provider p = provider;
        return p != null && p.isLocalDeafened();
    }

    public static boolean isLocalSpeaking() {
        Provider p = provider;
        return p != null && p.isLocalSpeaking();
    }

    public static float localVoiceLevel() {
        Provider p = provider;
        return p != null ? p.localVoiceLevel() : 0.0f;
    }

    public static boolean isPlayerSpeaking(UUID playerUuid) {
        Provider p = provider;
        return p != null && playerUuid != null && p.isPlayerSpeaking(playerUuid);
    }

    public static boolean isPlayerConnected(UUID playerUuid) {
        Provider p = provider;
        return p != null && playerUuid != null && p.isPlayerConnected(playerUuid);
    }

    public static String activeGroupName() {
        Provider p = provider;
        return p != null ? p.activeGroupName() : "";
    }

    public static void registerSpeakingListener(BiConsumer<UUID, Boolean> listener) {
        if (listener != null) {
            SPEAKING_LISTENERS.add(listener);
        }
    }

    public static void unregisterSpeakingListener(BiConsumer<UUID, Boolean> listener) {
        SPEAKING_LISTENERS.remove(listener);
    }

    public static void notifySpeakingState(UUID playerUuid, boolean speaking) {
        if (playerUuid == null) return;
        for (BiConsumer<UUID, Boolean> listener : SPEAKING_LISTENERS) {
            try {
                listener.accept(playerUuid, speaking);
            } catch (Throwable ignored) {}
        }
    }
}
