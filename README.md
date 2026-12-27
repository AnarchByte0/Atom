<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

**Crystal-clear 3D proximity voice chat & live overhead webcams for Minecraft.**
Built for natural conversations, ultra-low latency, and smooth FPS.

![Mod Loader: Fabric](https://img.shields.io/badge/Mod%20Loader-Fabric-dbd0b4?style=flat-square&logo=fabric&logoColor=white&labelColor=555555)
![Mod Loader: NeoForge](https://img.shields.io/badge/Mod%20Loader-NeoForge-d97736?style=flat-square&labelColor=555555)
![Environment: Client & Server](https://img.shields.io/badge/Environment-Client%20%26%20Server-9c27b0?style=flat-square&labelColor=555555)
![Modrinth Downloads](https://img.shields.io/modrinth/dt/atom-pro?style=flat-square&logo=modrinth&label=downloads&color=1bd96a&labelColor=555555)
<br>
[![GitHub Sponsors](https://img.shields.io/badge/GitHub%20Sponsors-Support-EA4AAA?style=flat-square&logo=github-sponsors&logoColor=white)](https://github.com/sponsors/AnarchByte0)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-Support-F16061?style=flat-square&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-Support-FFDD00?style=flat-square&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[**Download on Modrinth**](https://modrinth.com/project/atom-pro) · [**GitHub Releases**](https://github.com/AnarchByte0/Atom/releases) · [**Server Setup Guide**](docs/SERVER_SETUP.md)

</div>

---

## Why Atom?

- **Natural 3D Proximity Voice** — Hear friends from the exact direction they are standing, with **binaural spatial audio**, optional **Sound Physics Remastered** integration, and smooth distance falloff.
- **Smart AI Noise Suppression & Voice Detection** — Built-in **RNNoise** filtering, automatic microphone gain (**AGC**), and smart speech detection that ignores keyboard clicks and desk knocks. Choose between **Auto AI**, **Threshold**, or **Push-to-Talk**.
- **Live Overhead Webcams** *(on Atom servers)* — See players' webcams floating cleanly above their heads. Video smoothly shrinks and fades with distance, adapts quality automatically, and pauses when nobody is looking at you.
- **Voice Groups & Whisper** — Create normal or password-protected groups, adjust per-player volume, mute or hide individual cameras, and hold Whisper when you want to talk quietly.
- **Works on Simple Voice Chat Servers** — Join existing **Simple Voice Chat** servers right away with Atom installed — no extra voice mod needed.
- **Clean Minecraft-Style Menu & 46 Languages** — Dark Stone UI with 6 focused tabs, customizable hotbar glow brightness, subtle connection/mic warning icons, and multi-key combo binds (like `Ctrl + Mouse 5`).
- **One Tiny Universal Download** — **Fabric and NeoForge live inside a single client JAR** (~0.4 MB). The native Rust audio/video engine downloads automatically with SHA-256 verification on Windows, Linux, and macOS.

---

## Quick Start (For Players)

1. Download the Atom JAR for your Minecraft version from [**Modrinth**](https://modrinth.com/project/atom-pro) or [**GitHub Releases**](https://github.com/AnarchByte0/Atom/releases).
2. Drop the single JAR into your `mods/` folder (**works on both Fabric and NeoForge**).
3. Launch Minecraft and press **`V`** to open Atom settings, pick your microphone/camera, and you're ready to talk!

---

## Default Controls

All keys can be customized inside Atom Settings (**`V`** → General → **Keys...**), including **1–3 key combos** and mouse buttons.

| Action | Default Key |
| --- | --- |
| Open Atom Settings | `V` |
| Mute / Unmute Microphone | `M` |
| Deafen / Undeafen All Sound | `H` |
| Toggle Webcam | `N` |
| Push-to-Talk | `Caps Lock` |
| Whisper | `Left Alt` |

---

## For Server Owners

Atom ships **one universal server JAR** that runs on **Fabric Server**, **NeoForge Server**, **Paper / Purpur / Spigot / Bukkit / Folia**, and **Velocity Proxy**.

1. Drop the server JAR into your `mods/` (Fabric/NeoForge) or `plugins/` (Paper/Velocity) folder.
2. Open UDP port **`24455`** (or configure your hosting panel allocation in `config/atom-server.properties`).
3. Edit `config/atom-server.properties` — every setting includes clear comments, including **per-player** (`maxPlayerBitrateKbps`) and **server-wide** (`maxServerBitrateMbps`) video traffic limits so voice always stays smooth.

**Built-in Admin Commands** (requires operator / `atom.admin`):
- `/atom status` — check SFU port, connected players, groups, zones, and traffic caps.
- `/atom reload` — reload `atom-server.properties` live without restarting.
- `/atom mute <player>` / `/atom unmute <player>` — mute or unmute a player server-side.
- `/atom zone add <name> <radius>` / `remove` / `list` — create wide-radius event or stage voice zones.

See the full [**Server Setup Guide**](docs/SERVER_SETUP.md) for Firewall, Pterodactyl, LuckPerms permissions, Velocity, and addon examples.

---

## Privacy & Native Engine

- All voice and video traffic is **end-to-end encrypted** (`ChaCha20-Poly1305` on Atom servers; `AES-128-GCM` on compatible Simple Voice Chat servers).
- Your camera and microphone are **only used while you enable them** — nothing is sent until you connect to a voice server.
- Atom downloads a prebuilt native Rust engine (`atom_core.dll` / `.so` / `.dylib`) on first launch from [GitHub Releases](https://github.com/AnarchByte0/Atom/releases) and verifies its **SHA-256 checksum** before loading.

---

## Support Atom

If you enjoy Atom and want to support ongoing development:

[![GitHub Sponsors](https://img.shields.io/badge/GitHub%20Sponsors-Support%20Atom-EA4AAA?style=for-the-badge&logo=github-sponsors&logoColor=white)](https://github.com/sponsors/AnarchByte0)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20Atom-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-Support%20Atom-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

---

<details>
<summary><b>For Developers & Building from Source</b></summary>

- [Architecture & Roadmap](docs/ARCHITECTURE.md)
- [Binary UDP Protocol Specification](docs/PROTOCOL.md)
- [Server Setup & `atom-api` Quickstart](docs/SERVER_SETUP.md)

```powershell
# Rust workspace (lint, tests, native library)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p atom-ffi

# Java 25 common module + end-to-end smoke test
javac -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/release/atom_ffi.dll
```

</details>
