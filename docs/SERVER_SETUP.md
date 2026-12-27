# Atom Server Setup Guide

Atom ships a **single universal server JAR** (`atom-<ver>+mc<mc>-server.jar`) that works on:
- **Fabric Server**
- **NeoForge Server**
- **Paper / Purpur / Spigot / Bukkit / Folia**
- **Velocity Proxy**

Drop the JAR into your `mods/` (Fabric/NeoForge) or `plugins/` (Paper/Velocity) folder and start the server. Atom automatically downloads the matching native Rust SFU library (`atom_core.dll` / `.so` / `.dylib`) with SHA-256 verification and creates `config/atom-server.properties`.

---

## 1. Opening the UDP Port (`24455`)

Atom uses a dedicated UDP port (default **`24455`**) separate from Minecraft's TCP port (`25565`).

### Linux (`ufw` / `iptables`)
```bash
# UFW (Ubuntu / Debian)
sudo ufw allow 24455/udp

# iptables
sudo iptables -A INPUT -p udp --dport 24455 -j ACCEPT
```

### Windows Firewall
```powershell
New-NetFirewallRule -DisplayName "Atom Voice UDP" -Direction Inbound -Protocol UDP -LocalPort 24455 -Action Allow
```

### Pterodactyl / Hosting Panels
1. Open **Network → Allocations** and allocate a free port (e.g. `24455` or whatever port your host gives you).
2. Set `udpPort=<allocated_port>` in `config/atom-server.properties`.
3. If your server sits behind a proxy or NAT, set `udpHost=<public-ip-or-domain>`.
4. Restart the server or run `/atom reload`.

---

## 2. `config/atom-server.properties` Reference

The file is generated automatically with comments next to every setting:

| Key | Default | Description |
| --- | --- | --- |
| `bindAddress` | `0.0.0.0` | Local interface IP for the UDP SFU socket. |
| `udpPort` | `24455` | UDP port for voice & video traffic (`1-65535`). |
| `udpHost` | *(empty)* | Public IP/domain sent to clients (empty = auto). |
| `maxVoiceDistance` | `48` | Max proximity voice distance in blocks (`4-256`). |
| `whisperDistance` | `16` | Max whisper distance in blocks. |
| `allowWhisper` | `true` | Allow Whisper mode. |
| `maxSpeakersPerViewer` | `12` | Max simultaneous speakers forwarded per player (`1-64`). |
| `allowGroups` | `true` | Allow voice groups. |
| `maxGroupSize` | `0` | Max members per group (`0` = unlimited). |
| `allowVideo` | `true` | Allow overhead webcam streams. |
| `maxVideoDistance` | `32` | Max camera distance in blocks (`4-128`). |
| `maxVideoFps` | `30` | Max webcam FPS cap (`5-60`). |
| `allowAv1` | `true` | Allow AV1 codec negotiation when supported. |
| `maxPlayerBitrateKbps` | `400` | Per-player video upload cap in kbps (`0` = unlimited). |
| `maxServerBitrateMbps` | `50` | Server-wide video egress cap in Mbps (`0` = unlimited). |
| `requireVoiceMod` | `false` | Kick players joining without Atom. |
| `kickMessage` | *(text)* | Message shown when kicked by `requireVoiceMod`. |
| `keyRotationMinutes` | `20` | Control-key rotation interval (`0` = disabled). |
| `logConnections` | `false` | Log UDP session connect/disconnect events. |

> **Traffic Shedding:** Audio is always prioritized. When `maxPlayerBitrateKbps` or `maxServerBitrateMbps` is exceeded, only video packets are shed first so voice remains crystal clear.

---

## 3. Admin Commands

| Command | Description |
| --- | --- |
| `/atom reload` | Reload `atom-server.properties` and apply SFU limits live without restart. |
| `/atom status` | Show SFU port, connected peers, groups, muted players, zones, and caps. |
| `/atom mute <player>` | Server-mute a player in Atom voice chat. |
| `/atom unmute <player>` | Remove a server mute from a player. |
| `/atom zone add <name> <radius>` | Create a broadcast zone (e.g. event stage) at your current position. |
| `/atom zone remove <name>` | Remove a broadcast zone. |
| `/atom zone list` | List all active broadcast zones. |

---

## 4. Permissions (LuckPerms / Addon API)

Plugins and mods can bind a permission provider via `AtomApi.get().setPermissionProvider(...)`. Standard nodes:

- `atom.video` — allow enabling overhead webcam video.
- `atom.groups` — allow creating and joining voice groups.
- `atom.priority` — priority speaker status for admins / event hosts.
- `atom.admin` — access to `/atom` administrative commands.

---

## 5. Velocity Proxy Setup

1. Place the universal server JAR in Velocity's `plugins/` folder.
2. Open the allocated UDP port (`24455`) on the proxy host.
3. Configure `udpHost` in the proxy's Atom config to your public domain/IP.

---

## 6. Developer Quickstart (`atom-api`)

```java
AtomApi api = AtomApi.get();

// Hook LuckPerms or a custom permission backend
api.setPermissionProvider((uuid, node, def) -> myPerms.check(uuid, node, def));

// Listen to voice events
api.registerListener(new AtomEventListener() {
    @Override
    public void onPlayerMuteChanged(UUID playerId, boolean muted) {
        System.out.println(playerId + " muted=" + muted);
    }
});

// Register a custom 3D audio source (radio, speaker, music disc)
api.registerAudioSource(new AtomAudioSource(
        UUID.randomUUID(), "radio", 100.0, 64.0, -40.0, 24.0f, true
));
```
