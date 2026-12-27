package dev.atom.voice.api;

import java.util.Collection;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * Public Java addon API entrypoint for Atom (permissions, events, custom 3D audio sources).
 */
public final class AtomApi {
    private static final AtomApi INSTANCE = new AtomApi();

    private volatile AtomPermissionProvider permissionProvider = (id, node, def) -> def;
    private final List<AtomEventListener> listeners = new CopyOnWriteArrayList<>();
    private final Map<UUID, AtomAudioSource> audioSources = new ConcurrentHashMap<>();

    private AtomApi() {}

    public static AtomApi get() {
        return INSTANCE;
    }

    public void setPermissionProvider(AtomPermissionProvider provider) {
        this.permissionProvider = (provider != null) ? provider : (id, node, def) -> def;
    }

    public AtomPermissionProvider permissionProvider() {
        return permissionProvider;
    }

    public boolean hasPermission(UUID playerId, String node, boolean defaultValue) {
        return permissionProvider.hasPermission(playerId, node, defaultValue);
    }

    public void registerListener(AtomEventListener listener) {
        if (listener != null) {
            listeners.add(listener);
        }
    }

    public void unregisterListener(AtomEventListener listener) {
        listeners.remove(listener);
    }

    public Collection<AtomEventListener> listeners() {
        return Collections.unmodifiableList(listeners);
    }

    public void registerAudioSource(AtomAudioSource source) {
        if (source != null && source.id() != null) {
            audioSources.put(source.id(), source);
        }
    }

    public void removeAudioSource(UUID sourceId) {
        if (sourceId != null) {
            audioSources.remove(sourceId);
        }
    }

    public Collection<AtomAudioSource> audioSources() {
        return Collections.unmodifiableCollection(audioSources.values());
    }
}
