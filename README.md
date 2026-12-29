<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### 3D Proximity Voice Chat & Live Overhead Webcams for Minecraft

**A modern, open-source voice & video engine built for crystal-clear 3D spatial audio and live overhead webcams across Fabric, NeoForge, Paper/Purpur, and Velocity — with zero Mixins and zero extra voice mods required.**

Powered by a native **Rust** media core with binaural 3D HRTF, **Sound Physics Remastered** integration, **RNNoise** AI noise suppression, a public server addon API (**`AtomVoiceServerApi`**), and built-in **Simple Voice Chat** & **Plasmo Voice** compatibility.

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#download--install)
[![Loaders](https://img.shields.io/badge/Loaders-Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#download--install)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#download--install)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#license)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[Download & Install](#download--install) • [How to Use](#how-to-use) • [Why Players Use Atom](#why-players-use-atom) • [Supported Platforms & Protocols](#supported-platforms--protocols) • [Settings & Troubleshooting](#settings--troubleshooting) • [FAQ](#faq) • [For Developers](#for-developers)

**English** • [Українська](README.uk.md) • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## About Atom

Atom is designed to feel effortless for players and fast for server owners. Instead of heavy JVM audio/video libraries, Atom ships a tiny universal mod JAR and delegates real-time DSP, networking, encryption, and hardware-accelerated video directly to a lightweight native Rust engine via Panama FFM — zero JNI overhead, zero Mixins, and lower server memory usage than traditional voice chat mods.

* **One unified client JAR** for both **Fabric** and **NeoForge** with full UI, HUD, and camera parity.
* **One universal server JAR** for **Fabric**, **NeoForge**, **Paper / Purpur / Spigot / Bukkit / Folia**, and **Velocity**.
* **Drop-in compatibility** with existing **Simple Voice Chat** and **Plasmo Voice** servers on the client side.

---

## Download & Install

No coding or separate native library install needed. Download the latest ready-to-use JAR for your Minecraft release from **[Modrinth](https://modrinth.com/project/atom-pro)** or the **[GitHub Releases page](https://github.com/AnarchByte0/Atom/releases/latest)**.

### For Players (Fabric & NeoForge)
1. Download **`atom-<version>+mc<mc>.jar`** matching your Minecraft release.
2. Drop the **single universal JAR** into your `mods/` folder — it works on **both Fabric and NeoForge**.
3. Launch Minecraft. On first startup, Atom automatically downloads its native Rust engine (`atom_core.dll` / `.so` / `.dylib`) and verifies its **SHA-256 checksum**.
4. Press **`V`** in-game to open Atom Settings, select your microphone/camera, and you're ready to talk.

### For Server Owners (Fabric, NeoForge, Paper/Purpur, Velocity)
1. Download the single universal **`atom-<version>+mc<mc>-server.jar`**.
2. Drop it into your **`mods/`** folder (Fabric / NeoForge) or **`plugins/`** folder (Paper / Purpur / Spigot / Bukkit / Folia / Velocity).
3. Open **UDP port `24455`** (or set your hosting panel allocation in `config/atom-server.properties`).
4. Restart the server and adjust limits, distances, or permissions in `config/atom-server.properties`.

See the full **[Server Setup Guide](docs/SERVER_SETUP.md)** for Firewall, Pterodactyl, LuckPerms permissions, Velocity setup, and addon examples.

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
Already have **Simple Voice Chat** or **Plasmo Voice** installed? Atom joins existing compatible servers right away and includes **1-click config import** inside Settings to copy your preferences cleanly.

### Server Admin Commands *(requires operator / `atom.admin`)*
* `/atom status` — view SFU port, connected players, active groups, zones, and traffic caps.
* `/atom reload` — reload `atom-server.properties` live without restarting.
* `/atom mute <player>` / `/atom unmute <player>` — mute or unmute a player server-side.
* `/atom invite <player>` — invite an online player to your current voice group.
* `/atom broadcast` — toggle server-wide voice broadcast *(requires `atom.broadcast`)*.
* `/atom zone add <name> <radius>` / `remove` / `list` — manage wide-radius event or stage voice zones.

---

## Why Players & Servers Choose Atom

* **Full 3D Binaural HRTF Audio:** Hear friends from their exact direction (left/right, front/back, above/below) with ITD/ILD, contralateral head-shadow low-pass, air absorption, and stereo cave reverb.
* **Sound Physics Remastered Bridge:** Works natively alongside **Sound Physics Remastered** for realistic wall occlusion, cave reflections, and perceptual distance attenuation.
* **Smart AI Noise Suppression & Voice Detection:** Built-in **RNNoise** filtering, automatic gain control (**AGC**), soft master limiter (prevents clipping with 10+ simultaneous speakers), and smart detection that ignores keyboard clicks and desk knocks. Choose **Auto AI**, **Threshold**, or **Push-to-Talk**.
* **Live Overhead Webcams & Multi-Track Recording:** Optional floating webcams on Atom servers with adaptive quality, plus built-in **per-player WAV recording** in the Advanced tab (respecting server `allowRecording` permissions).
* **Public Addon APIs (`AtomVoiceClientApi` & `AtomVoiceServerApi`):** Build custom audio discs, radios, horns, Discord bridges, speaking indicators, and avatar animations without internal hooks.
* **Clean Dark Stone UI & 56 Languages:** Minimal Minecraft-style menu with focused tabs, customizable hotbar glow brightness, and crisp pixel-art status/settings icons.
* **Hardware GPU Video Acceleration:** Zero bundled proprietary DLLs — dynamically uses **NVIDIA NVENC (H.264 & AV1)**, **AMD AMF**, **Intel QSV**, **Linux VA-API**, and **macOS VideoToolbox**, with automatic `GPU (HW) Auto AV1 → H.264` selection and `CPU (SW)` (`AV1` / `H.264`) fallback.
* **End-to-End Encrypted & Ultra-Lightweight:** Hardware-accelerated **`AES-128-GCM`** (AES-NI / ARMv8 Crypto) with **`ChaCha20-Poly1305`** fallback. The server JAR is just **167 KB** (+ lightweight **628 KB** SFU-only `atom_server_core` native module with a bounded Tokio runtime and server-only FFM bindings — **lower cold-boot RAM than both Simple Voice Chat and Plasmo Voice**).

### Real-World Benchmarks (Dedicated Fabric Server + RTX 5070)

| Metric | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **Server Peak RAM (cold boot)** | **`844.3 MB`** *(lowest)* | `865.0 MB` | `959.8 MB` |
| **Server Footprint** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **SIMD 3D Mix (30 / 100 speakers, 20 ms)** | **`3.00 µs` / `9.91 µs`** *(0.015% / 0.05%)* | — | — |
| **RNNoise AI Denoiser (20 ms @ 48 kHz)** | **`34.26 µs`** *(0.171% budget)* | — | — |
| **SFU `SpatialHashGrid` (50 → 1,000 players)** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **Packet Crypto (`AES-128-GCM` / `ChaCha20`)** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Panama FFM Call Overhead** | **`9.4 ns / call`** *(106M calls/s)* | — | — |
| **NVENC 192×144 Video Encode (RTX 5070)** | **`0.173 ms`** *(steady)* | — | — |

### Atom vs. Other Voice Mods

| Feature | Atom | Simple Voice Chat / Plasmo Voice |
| :--- | :--- | :--- |
| **Price & License** | **Free & Open-Source** (MIT / Apache-2.0) | Free & Open-Source |
| **3D Spatial Engine** | **Binaural HRTF + Stereo Reverb + SPR** | Standard OpenAL / 3D panning |
| **Live Overhead Webcams** | **Built-in** (on Atom servers) | Not included |
| **Unified Client JAR** | **Fabric + NeoForge in one JAR** | Separate loader JARs |
| **Universal Server JAR** | **Fabric + NeoForge + Paper + Velocity** | Separate server/plugin JARs |
| **Client & Server Addon APIs** | **`AtomVoiceClientApi` & `AtomVoiceServerApi`** | Built-in |
| **SVC / Plasmo Compatibility** | **Built-in client support** | Native |

---

## Supported Platforms & Protocols

| Category | Supported |
| :--- | :--- |
| **Client Loaders** | **Fabric**, **NeoForge** *(single unified JAR, full HUD/UI/camera parity)* |
| **Server Platforms** | **Fabric Server**, **NeoForge Server**, **Paper / Purpur / Spigot / Bukkit / Folia**, **Velocity Proxy** *(single universal JAR)* |
| **Voice Protocols** | **Atom UDP (`AES-128-GCM` / `ChaCha20-Poly1305`)**, **Simple Voice Chat**, **Plasmo Voice** *(client compat)* |
| **Audio Engine** | Rust `cpal` + pure-Rust RFC 6716 **Opus**, **RNNoise**, **AGC**, **Binaural HRTF**, **Soft Limiter**, **Per-Player WAV Recorder** |
| **Video Engine** | **Hardware NVENC (H.264/AV1), AMF, QSV, VA-API, VideoToolbox** + **OpenH264** / **rav1e AV1** / **CompactYUV** fallback, webcam capture via `nokhwa` |
| **Operating Systems** | **Windows** (`x86_64`, `aarch64`), **Linux** (`x86_64`, `aarch64`, glibc & musl, `riscv64`), **macOS** (`aarch64`, `x86_64`) |

---

## Settings & Troubleshooting

### Configuration Files
* **Client:** `config/atom.properties` — audio/camera devices, VAD mode, gain, HUD layout, keybinds, per-player volumes, muted players, and hidden cameras.
* **Server:** `config/atom-server.properties` — UDP port, `bindAddress`, `maxVoiceDistance`, `whisperDistance`, `requireVoiceMod`, `allowVideo`, `allowBroadcast`, `maxPlayerBitrateKbps`, `maxServerBitrateMbps`, and `keyRotationMinutes`.

### Common Tips

| Setting / Symptom | Fix |
| :--- | :--- |
| **Pre-denoised mic (NVIDIA Broadcast / Krisp) cuts out** | Switch activation to **Threshold** mode or lower the threshold in **`V`** → Sound. |
| **Connected in chat, but no voice traffic** | Verify **UDP port `24455`** (or your custom allocation) is forwarded on the server/Pterodactyl panel. |
| **Camera disabled on server** | Live webcams only run on **Atom servers** with `allowVideo=true` (disabled on SVC/Plasmo servers). |
| **Native engine offline / download blocked** | Check internet access to GitHub Releases or place the matching `atom_core` binary in `.atom/modules/`. |

---

## FAQ

**Can I join a Simple Voice Chat or Plasmo Voice server using Atom?**
Yes. Atom connects directly to compatible **Simple Voice Chat** and **Plasmo Voice** servers without installing extra voice mods on your client.

**Is Atom really free and open-source?**
Yes. Atom is dual-licensed under **MIT OR Apache-2.0**.

**Does Atom work with Sound Physics Remastered?**
Yes. When **Sound Physics Remastered** is installed alongside Atom, wall occlusion, cave reflections, and distance attenuation automatically bridge into Atom's 3D audio engine.

**Is my webcam or microphone ever sent without my permission?**
No. Capture only starts while enabled in-game, and media is only transmitted when connected to a voice server (`AES-128-GCM` / `ChaCha20-Poly1305`).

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
* **Modern JDK** with Panama FFM support (`--enable-native-access=ALL-UNNAMED`)

### Build & Verify
```powershell
# Rust workspace (lint, unit/integration tests, full & SFU-only native libraries)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p atom-ffi
cargo build --release -p atom-ffi --no-default-features --features sfu

# Common Java module + end-to-end smoke test
javac -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/release/atom_ffi.dll
```

### Documentation
* [Architecture & Roadmap](docs/ARCHITECTURE.md)
* [Binary UDP Protocol Specification](docs/PROTOCOL.md)
* [Server Setup & Addon Quickstart](docs/SERVER_SETUP.md)

### Architecture Overview
* **`crates/atom-audio`** — Real-time `cpal` loopback, pure-Rust RFC 6716 Opus, RNNoise denoiser, AGC, fractional binaural HRTF, stereo cave reverb, soft limiter, and multi-track WAV recorder.
* **`crates/atom-video`** — `nokhwa` webcam capture, hardware NVENC/AMF/QSV/VA-API/VideoToolbox + OpenH264 / rav1e AV1 / CompactYUV codecs, demand-driven simulcast, and Media Foundation HW decode.
* **`crates/atom-sfu`** — Async Rust UDP SFU with `O(1)` spatial hash grid, distance filtering, active-speaker boost, group routing, and bandwidth shaping.
* **`crates/atom-compat`** — Standalone wire-protocol clients for **Simple Voice Chat** and **Plasmo Voice**.
* **`crates/atom-protocol`** — Binary packet framing, replay window, and hardware-accelerated `AES-128-GCM` / `ChaCha20-Poly1305` AEAD encryption.
* **`crates/atom-client` & `crates/atom-ffi`** — Session controller and stable C ABI exported to Panama FFM (including minimal SFU-only `atom_server_core`).
* **`mod/common`, `mod/fabric`, `mod/neoforge`, `mod/server`** — Unified Fabric + NeoForge client adapters and 4-platform universal server JAR.

</details>

---

## License

Dual-licensed under **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** under **AnarchByte**.

<sub>Minecraft, Simple Voice Chat, Plasmo Voice, and Sound Physics Remastered are trademarks/projects of their respective owners. Atom is an independent open-source project.</sub>
