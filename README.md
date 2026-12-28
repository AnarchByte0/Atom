<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### 3D Proximity Voice Chat & Live Overhead Webcams for Minecraft

**Talk with crystal-clear 3D spatial audio and live overhead webcams on Fabric, NeoForge, Paper/Purpur, and Velocity (Minecraft 26.2–26.4.x) — no extra voice mods required.**

Free, open-source Rust + Java 25 voice engine with binaural 3D HRTF, **Sound Physics Remastered** integration, **RNNoise** AI noise suppression, and direct **Simple Voice Chat 2.6.x** & **Plasmo Voice v2** compatibility.

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-26.2%E2%80%9326.4.x-62B47A?style=for-the-badge)](#download--install)
[![Loaders](https://img.shields.io/badge/Loaders-Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#download--install)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#download--install)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#license)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[Download & Install](#download--install) • [How to Use](#how-to-use) • [Why Players Use Atom](#why-players-use-atom) • [Supported Platforms & Protocols](#supported-platforms--protocols) • [Settings & Troubleshooting](#settings--troubleshooting) • [FAQ](#faq) • [For Developers](#for-developers)

**English** • [Українська](README.uk.md)

</div>

---

## Download & Install

No coding or separate native library install needed. Download the latest ready-to-use JAR from **[Modrinth](https://modrinth.com/project/atom-pro)** or the **[GitHub Releases page](https://github.com/AnarchByte0/Atom/releases/latest)**.

### For Players (Fabric & NeoForge)
1. Download **`atom-<version>+mc<mc>.jar`** for your Minecraft version (`26.2`, `26.3`, `26.4`, or `26.4.1`).
2. Drop the **single universal JAR** into your `mods/` folder — it works on **both Fabric and NeoForge**.
3. Launch Minecraft. On first startup, Atom automatically downloads its native Rust engine (`atom_core.dll` / `.so` / `.dylib`) and verifies its **SHA-256 checksum**.
4. Press **`V`** in-game to open Atom Settings, select your microphone/camera, and you're ready to talk.

### For Server Owners (Fabric, NeoForge, Paper/Purpur, Velocity)
1. Download the single universal **`atom-<version>+mc<mc>-server.jar`**.
2. Drop it into your **`mods/`** folder (Fabric / NeoForge) or **`plugins/`** folder (Paper / Purpur / Spigot / Bukkit / Folia / Velocity).
3. Open **UDP port `24455`** (or set your hosting panel allocation in `config/atom-server.properties`).
4. Restart the server and adjust limits, distances, or permissions in `config/atom-server.properties`.

See the full **[Server Setup Guide](docs/SERVER_SETUP.md)** for Firewall, Pterodactyl, LuckPerms permissions, Velocity setup, and `atom-api` addon examples.

---

## How to Use

### Default Controls
All keybinds can be customized inside Atom Settings (**`V`** → General → **Keys...**), including **1–3 key combos** (like `Ctrl + Mouse 5`) and mouse buttons.

| Action | Default Key |
| :--- | :--- |
| **Open Atom Settings** | `V` |
| **Mute / Unmute Microphone** | `M` |
| **Deafen / Undeafen All Sound** | `H` |
| **Toggle Webcam** | `N` |
| **Push-to-Talk** | `Caps Lock` |
| **Whisper** | `Left Alt` |

### Voice Groups & Whisper
* Create or join **Normal**, **Open**, or **Isolated** voice groups with optional passwords.
* Live-synced **Group Members Mini-HUD** shows who is in your group and who is currently speaking.
* Use **Invite** inside the Groups tab or `/atom invite <player>` to invite online friends.
* Hold **`Left Alt`** to whisper at reduced range, or mute/adjust volume per player in the **Players** tab.

### Live Overhead Webcams *(Atom Servers)*
* Press **`N`** to turn your webcam on or off above your player's head.
* Video smoothly shrinks and fades with distance, adapts quality automatically via demand-driven simulcast, and pauses when nobody is looking at you.
* Hide any player's webcam individually in the **Players** tab.

### 1-Click Migration from SVC / Plasmo Voice
Already have **Simple Voice Chat** or **Plasmo Voice** installed? Atom can join existing **SVC 2.6.x** servers right away and includes **1-click config import** inside Settings to copy your preferences cleanly.

### Server Admin Commands *(requires operator / `atom.admin`)*
* `/atom status` — view SFU port, connected players, active groups, zones, and traffic caps.
* `/atom reload` — reload `atom-server.properties` live without restarting.
* `/atom mute <player>` / `/atom unmute <player>` — mute or unmute a player server-side.
* `/atom invite <player>` — invite an online player to your current voice group.
* `/atom zone add <name> <radius>` / `remove` / `list` — manage wide-radius event or stage voice zones.

---

## Why Players Use Atom

* **Full 3D Binaural HRTF Audio:** Hear friends from their exact direction (left/right, front/back, above/below) with ITD/ILD, contralateral head-shadow low-pass, air absorption, and stereo cave reverb.
* **Sound Physics Remastered Bridge:** Works natively alongside **Sound Physics Remastered** for realistic wall occlusion, cave reflections, and perceptual distance attenuation.
* **Smart AI Noise Suppression & Voice Detection:** Built-in **RNNoise** filtering, automatic gain control (**AGC**), soft master limiter (prevents clipping with 10+ simultaneous speakers), and smart detection that ignores keyboard clicks and desk knocks. Choose **Auto AI**, **Threshold**, or **Push-to-Talk**.
* **Live Overhead Webcams & Multi-Track Recording:** Optional floating webcams on Atom servers with adaptive quality, plus built-in **per-player WAV recording** in the Advanced tab (respecting server `allowRecording` permissions).
* **Clean Dark Stone UI & 46 Languages:** Minimal Minecraft-style menu with 6 focused tabs, customizable hotbar glow brightness, and subtle connection/mic warning icons.
* **End-to-End Encrypted & Lightweight:** All audio/video is encrypted (`ChaCha20-Poly1305` on Atom servers, `AES-128-GCM` on SVC/Plasmo servers). One ~0.4 MB client JAR covers both Fabric and NeoForge using Java 25 **Panama FFM** (zero JNI, zero Mixins).

### Atom vs. Other Voice Mods

| Feature | Atom | Simple Voice Chat / Plasmo Voice |
| :--- | :--- | :--- |
| **Price & License** | **Free & Open-Source** (MIT / Apache-2.0) | Free & Open-Source |
| **3D Spatial Engine** | **Binaural HRTF + Stereo Reverb + SPR** | Standard OpenAL / 3D panning |
| **Live Overhead Webcams** | **Built-in** (on Atom servers) | Not included |
| **Unified Client JAR** | **Fabric + NeoForge in one JAR** | Separate loader JARs |
| **Universal Server JAR** | **Fabric + NeoForge + Paper + Velocity** | Separate server/plugin JARs |
| **SVC 2.6.x Compatibility** | **Built-in client support** | Native |

---

## Supported Platforms & Protocols

| Category | Supported |
| :--- | :--- |
| **Minecraft Versions** | `26.2`, `26.3`, `26.4`, `26.4.1` (Java 25) |
| **Client Loaders** | **Fabric**, **NeoForge** *(single unified JAR)* |
| **Server Platforms** | **Fabric Server**, **NeoForge Server**, **Paper / Purpur / Spigot / Bukkit / Folia**, **Velocity Proxy** *(single universal JAR)* |
| **Voice Protocols** | **Atom UDP (`ChaCha20-Poly1305`)**, **Simple Voice Chat 2.6.x (`AES-128-GCM`)**, **Plasmo Voice v2** *(experimental)* |
| **Audio Engine** | Rust `cpal` + pure-Rust RFC 6716 **Opus**, **RNNoise**, **AGC**, **Binaural HRTF**, **Soft Limiter**, **Per-Player WAV Recorder** |
| **Video Engine** | **OpenH264** / **CompactYUV** with demand-driven simulcast (`LOW` / `MID`), webcam capture via `nokhwa` |
| **Operating Systems** | **Windows** (`x86_64`, `aarch64`), **Linux** (`x86_64`, `aarch64`, glibc & musl, `riscv64`), **macOS** (`aarch64`, `x86_64`) |

---

## Settings & Troubleshooting

### Configuration Files
* **Client:** `config/atom.properties` — audio/camera devices, VAD mode, gain, HUD layout, keybinds, per-player volumes, muted players, and hidden cameras.
* **Server:** `config/atom-server.properties` — UDP port, `bindAddress`, `maxVoiceDistance`, `whisperDistance`, `requireVoiceMod`, `allowVideo`, `maxPlayerBitrateKbps`, `maxServerBitrateMbps`, and `keyRotationMinutes`.

### Common Tips

| Setting / Symptom | Fix |
| :--- | :--- |
| **Pre-denoised mic (NVIDIA Broadcast / Krisp) cuts out** | Switch activation to **Threshold** mode or lower the threshold in **`V`** → Sound. |
| **Connected in chat, but no voice traffic** | Verify **UDP port `24455`** (or your custom allocation) is forwarded on the server/Pterodactyl panel. |
| **Camera disabled on server** | Live webcams only run on **Atom servers** with `allowVideo=true` (disabled on SVC/Plasmo servers). |
| **Native engine offline / download blocked** | Check internet access to GitHub Releases or place the matching `atom_core` binary in the Atom cache directory. |

---

## FAQ

**Can I join a Simple Voice Chat server using Atom?**
Yes. Atom connects directly to **Simple Voice Chat 2.6.x** servers (including voice groups, whisper, and Sound Physics Remastered) without installing SVC on your client.

**Is Atom really free and open-source?**
Yes. Atom is dual-licensed under **MIT OR Apache-2.0**.

**Does Atom work with Sound Physics Remastered?**
Yes. When **Sound Physics Remastered** is installed alongside Atom, wall occlusion, cave reflections, and distance attenuation automatically bridge into Atom's 3D audio engine.

**Is my webcam or microphone ever sent without my permission?**
No. Capture only starts while enabled in-game, and media is only transmitted when connected to a voice server (`ChaCha20-Poly1305` on Atom servers, `AES-128-GCM` on SVC servers).

**Do server owners need separate JARs for Paper, Velocity, Fabric, and NeoForge?**
No. One universal `atom-<version>+mc<mc>-server.jar` supports all four server platforms.

**Something didn't work properly — how do I report it?**
Check `logs/latest.log` for lines starting with `[Atom]` and [open an issue on GitHub](https://github.com/AnarchByte0/Atom/issues/new/choose).

---

## For Developers

<details>
<summary><b>Building from Source, Smoke Tests & Architecture</b></summary>

### Prerequisites
* **Rust** (Edition 2024) with Cargo
* **Java 25** JDK (uses Panama FFM — `--enable-native-access=ALL-UNNAMED`)

### Build & Verify
```powershell
# Rust workspace (lint, unit/integration tests, native library)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p atom-ffi

# Java 25 common module + end-to-end smoke test
javac -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/release/atom_ffi.dll
```

### Documentation
* [Architecture & Roadmap](docs/ARCHITECTURE.md)
* [Binary UDP Protocol Specification](docs/PROTOCOL.md)
* [Server Setup & `atom-api` Quickstart](docs/SERVER_SETUP.md)

### Architecture Overview
* **`crates/atom-audio`** — Real-time `cpal` loopback, pure-Rust RFC 6716 Opus, RNNoise denoiser, AGC, fractional binaural HRTF, stereo cave reverb, soft limiter, and multi-track WAV recorder.
* **`crates/atom-video`** — `nokhwa` webcam capture, OpenH264 / CompactYUV codecs, demand-driven simulcast, and Vulkan Video capability probing.
* **`crates/atom-sfu`** — Async Rust UDP SFU with distance filtering, active-speaker boost, group routing, and bandwidth shaping.
* **`crates/atom-compat`** — Standalone wire-protocol clients for **Simple Voice Chat 2.6.x** and **Plasmo Voice v2**.
* **`crates/atom-protocol`** — Binary packet framing, replay window, and `ChaCha20-Poly1305` AEAD encryption.
* **`crates/atom-client` & `crates/atom-ffi`** — Session controller and stable C ABI exported to Java 25 Panama FFM.
* **`mod/common`, `mod/fabric`, `mod/neoforge`, `mod/server`** — Unified Fabric + NeoForge client adapters and 4-platform universal server JAR.

</details>

---

## License

Dual-licensed under **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** under **AnarchByte**.

<sub>Minecraft, Simple Voice Chat, Plasmo Voice, and Sound Physics Remastered are trademarks/projects of their respective owners. Atom is an independent open-source project.</sub>
