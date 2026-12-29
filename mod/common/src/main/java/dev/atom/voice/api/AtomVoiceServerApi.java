package dev.atom.voice.api;

import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.BiConsumer;
import java.util.function.Consumer;

/**
 * Public server-side voice API for third-party addons and plugins (AudioPlayer,
 * custom music discs, horns, radios, Discord bridges, Replay/moderation tools).
 *
 * All methods are safe to call before the server session manager binds a provider.
 */
public final class AtomVoiceServerApi {
    private AtomVoiceServerApi() {}

    public record VolumeCategory(String id, String name, String description) {}

    public record CustomAudioEvent(
            String categoryId,
            String worldId,
            double x,
            double y,
            double z,
            float radius,
            byte[] opusFrame
    ) {}

    @FunctionalInterface
    public interface CustomAudioListener {
        void onCustomAudio(CustomAudioEvent event);
    }

    public interface Provider {
        boolean isPlayerConnected(UUID playerUuid);

        boolean isPlayerMuted(UUID playerUuid);

        boolean isPlayerBroadcasting(UUID playerUuid);

        String getPlayerGroup(UUID playerUuid);

        int getConnectedCount();

        void setPlayerMuted(UUID playerUuid, boolean muted);

        boolean registerVolumeCategory(String id, String name, String description);

        boolean unregisterVolumeCategory(String id);

        Map<String, String> getVolumeCategories();

        boolean broadcastCustomAudio(
                String categoryId,
                String worldId,
                double x,
                double y,
                double z,
                float radius,
                byte[] opusFrame
        );
    }

    private static volatile Provider provider;
    private static final List<Consumer<UUID>> CONNECT_LISTENERS = new CopyOnWriteArrayList<>();
    private static final List<Consumer<UUID>> DISCONNECT_LISTENERS = new CopyOnWriteArrayList<>();
    private static final List<BiConsumer<UUID, Boolean>> SPEAKING_LISTENERS = new CopyOnWriteArrayList<>();
    private static final List<CustomAudioListener> CUSTOM_AUDIO_LISTENERS = new CopyOnWriteArrayList<>();

    public static void bindProvider(Provider p) {
        provider = p;
    }

    public static boolean isBound() {
        return provider != null;
    }

    public static boolean isPlayerConnected(UUID playerUuid) {
        Provider p = provider;
        return p != null && playerUuid != null && p.isPlayerConnected(playerUuid);
    }

    public static boolean isPlayerMuted(UUID playerUuid) {
        Provider p = provider;
        return p != null && playerUuid != null && p.isPlayerMuted(playerUuid);
    }

    public static boolean isPlayerBroadcasting(UUID playerUuid) {
        Provider p = provider;
        return p != null && playerUuid != null && p.isPlayerBroadcasting(playerUuid);
    }

    public static String getPlayerGroup(UUID playerUuid) {
        Provider p = provider;
        return p != null && playerUuid != null ? p.getPlayerGroup(playerUuid) : "";
    }

    public static int getConnectedCount() {
        Provider p = provider;
        return p != null ? p.getConnectedCount() : 0;
    }

    public static void setPlayerMuted(UUID playerUuid, boolean muted) {
        Provider p = provider;
        if (p != null && playerUuid != null) {
            p.setPlayerMuted(playerUuid, muted);
        }
    }

    public static boolean registerVolumeCategory(String id, String name, String description) {
        Provider p = provider;
        return p != null && p.registerVolumeCategory(id, name, description);
    }

    public static boolean unregisterVolumeCategory(String id) {
        Provider p = provider;
        return p != null && p.unregisterVolumeCategory(id);
    }

    public static Map<String, String> getVolumeCategories() {
        Provider p = provider;
        return p != null ? p.getVolumeCategories() : Collections.emptyMap();
    }

    public static boolean broadcastCustomAudio(
            String categoryId,
            String worldId,
            double x,
            double y,
            double z,
            float radius,
            byte[] opusFrame
    ) {
        if (opusFrame == null || opusFrame.length == 0) {
            return false;
        }
        Provider p = provider;
        boolean ok = p != null && p.broadcastCustomAudio(categoryId, worldId, x, y, z, radius, opusFrame);
        CustomAudioEvent evt = new CustomAudioEvent(
                categoryId == null ? "addons" : categoryId,
                worldId == null ? "" : worldId,
                x, y, z, radius, opusFrame
        );
        for (CustomAudioListener listener : CUSTOM_AUDIO_LISTENERS) {
            try {
                listener.onCustomAudio(evt);
                ok = true;
            } catch (Throwable ignored) {}
        }
        return ok;
    }

    public static void registerConnectListener(Consumer<UUID> listener) {
        if (listener != null) CONNECT_LISTENERS.add(listener);
    }

    public static void unregisterConnectListener(Consumer<UUID> listener) {
        CONNECT_LISTENERS.remove(listener);
    }

    public static void registerDisconnectListener(Consumer<UUID> listener) {
        if (listener != null) DISCONNECT_LISTENERS.add(listener);
    }

    public static void unregisterDisconnectListener(Consumer<UUID> listener) {
        DISCONNECT_LISTENERS.remove(listener);
    }

    public static void registerSpeakingListener(BiConsumer<UUID, Boolean> listener) {
        if (listener != null) SPEAKING_LISTENERS.add(listener);
    }

    public static void unregisterSpeakingListener(BiConsumer<UUID, Boolean> listener) {
        SPEAKING_LISTENERS.remove(listener);
    }

    public static void registerCustomAudioListener(CustomAudioListener listener) {
        if (listener != null) CUSTOM_AUDIO_LISTENERS.add(listener);
    }

    public static void unregisterCustomAudioListener(CustomAudioListener listener) {
        CUSTOM_AUDIO_LISTENERS.remove(listener);
    }

    public static void notifyConnected(UUID playerUuid) {
        if (playerUuid == null) return;
        for (Consumer<UUID> listener : CONNECT_LISTENERS) {
            try {
                listener.accept(playerUuid);
            } catch (Throwable ignored) {}
        }
    }

    public static void notifyDisconnected(UUID playerUuid) {
        if (playerUuid == null) return;
        for (Consumer<UUID> listener : DISCONNECT_LISTENERS) {
            try {
                listener.accept(playerUuid);
            } catch (Throwable ignored) {}
        }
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
