# Atom Addon APIs

Atom exposes two zero-dependency public Java APIs in `mod/common` so third-party mods and server plugins can integrate without internal hooks or Mixins:

* **`dev.atom.voice.api.AtomVoiceClientApi`** — client-side voice state (avatars, speaking animations, Replay/Flashback mods, custom HUDs).
* **`dev.atom.voice.api.AtomVoiceServerApi`** — server-side voice state, custom volume categories, and custom audio dispatch (music discs, horns, radios, Discord bridges, moderation tools).

All methods are safe to call before Atom finishes initializing or when offline.

---

## Client API (`AtomVoiceClientApi`)

```java
import dev.atom.voice.api.AtomVoiceClientApi;
import java.util.UUID;

boolean connected = AtomVoiceClientApi.isConnected();
String proto = AtomVoiceClientApi.activeProtocol(); // "ATOM", "SVC", "PLASMO", or "NONE"
boolean muted = AtomVoiceClientApi.isLocalMuted();
boolean deafened = AtomVoiceClientApi.isLocalDeafened();
boolean speaking = AtomVoiceClientApi.isLocalSpeaking();
float level = AtomVoiceClientApi.localVoiceLevel();
String group = AtomVoiceClientApi.activeGroupName();

boolean otherSpeaking = AtomVoiceClientApi.isPlayerSpeaking(playerUuid);
boolean otherConnected = AtomVoiceClientApi.isPlayerConnected(playerUuid);

AtomVoiceClientApi.registerSpeakingListener((UUID id, Boolean isSpeaking) -> {
    // Trigger avatar lip-sync, nametag indicator, or recording marker
});
```

---

## Server API (`AtomVoiceServerApi`)

```java
import dev.atom.voice.api.AtomVoiceServerApi;
import java.util.Map;
import java.util.UUID;

// Player state & moderation
boolean connected = AtomVoiceServerApi.isPlayerConnected(playerUuid);
boolean muted = AtomVoiceServerApi.isPlayerMuted(playerUuid);
boolean broadcasting = AtomVoiceServerApi.isPlayerBroadcasting(playerUuid);
String group = AtomVoiceServerApi.getPlayerGroup(playerUuid);
int count = AtomVoiceServerApi.getConnectedCount();
AtomVoiceServerApi.setPlayerMuted(playerUuid, true);

// Custom volume categories (for discs, radios, horns, etc.)
AtomVoiceServerApi.registerVolumeCategory("music_discs", "Music Discs", "Custom disc audio");
Map<String, String> categories = AtomVoiceServerApi.getVolumeCategories();
AtomVoiceServerApi.unregisterVolumeCategory("music_discs");

// Dispatch custom positional Opus audio
AtomVoiceServerApi.broadcastCustomAudio(
        "music_discs",
        "minecraft:overworld",
        x, y, z,
        32.0f,
        opusFrameBytes
);

// Event listeners
AtomVoiceServerApi.registerConnectListener(uuid -> { /* player joined voice */ });
AtomVoiceServerApi.registerDisconnectListener(uuid -> { /* player left voice */ });
AtomVoiceServerApi.registerSpeakingListener((uuid, speaking) -> { /* speaking state changed */ });
AtomVoiceServerApi.registerCustomAudioListener(evt -> {
    // Intercept or relay custom positional audio (evt.categoryId(), evt.x(), evt.opusFrame(), ...)
});
```
