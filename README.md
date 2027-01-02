<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom Voice & Video

### 3D Proximity Voice Chat & Live Overhead Webcams for Minecraft

**Crystal-clear 3D voice chat and live floating webcams right above players' heads — fast, private, and free.**

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Loaders](https://img.shields.io/badge/Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#quick-install)
[![Platform](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#quick-install)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#license)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[What You Get](#what-you-get) • [Quick Install](#quick-install) • [Controls](#controls) • [Performance](#performance) • [FAQ](#faq) • [For Developers](#for-developers)

**English** • [Українська](README.uk.md) • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## What You Get

* **True 3D Binaural Audio** — hear friends from their exact direction (left/right, front/back, above/below) with natural distance fade, head-shadow filtering, cave reverb, and **Sound Physics Remastered** support.
* **Live Overhead Webcams** — show your camera above your avatar on Atom servers with smooth distance fade, GPU hardware acceleration, and automatic pause when no one is looking.
* **Smart AI Noise Suppression** — built-in **RNNoise**, automatic gain control (**AGC**), and a soft limiter keep voices crisp while ignoring keyboard clicks and desk knocks.
* **Voice Groups, Whisper & Recording** — create Normal, Open, or Isolated groups (with optional passwords), whisper with `Left Alt`, mute or adjust anyone individually, and record separate WAV tracks per player.
* **Clean Dark Stone UI & 56 Languages** — minimal Minecraft-style settings menu with customizable HUD layout, hotbar glow, and keybind combos.
* **One JAR for Everything** — a single client JAR works on both **Fabric** and **NeoForge**, and a single server JAR supports **Fabric**, **NeoForge**, **Paper/Purpur**, and **Velocity**.

---

## Quick Install

Download the latest release from **[Modrinth](https://modrinth.com/plugin/atom-voice-video)** or **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)**.

### For Players
1. Put `atom-<version>+mc<mc>.jar` into your `mods/` folder *(works on both Fabric and NeoForge)*.
2. Launch Minecraft — Atom automatically downloads its lightweight native Rust engine and verifies its **SHA-256** checksum.
3. Press **`V`** in-game to pick your mic, camera, and HUD layout.

### For Server Owners
1. Put `atom-<version>+mc<mc>-server.jar` into `mods/` *(Fabric / NeoForge)* or `plugins/` *(Paper / Purpur / Velocity)*.
2. Open **UDP port `24455`** (or set your custom port in `config/atom-server.properties`).
3. Restart the server. See the **[Server Setup Guide](docs/SERVER_SETUP.md)** for permissions, firewall rules, and hosting panels.

---

## Controls

All controls can be rebound in **`V`** → General → **Keys...**, including mouse buttons and key combos.

| Action | Default Key |
| :--- | :--- |
| **Open Atom Settings** | `V` |
| **Mute / Unmute Mic** | `M` |
| **Deafen / Undeafen** | `H` |
| **Toggle Webcam** | `N` |
| **Push-to-Talk** | `Caps Lock` |
| **Whisper** | `Left Alt` |

---

## Performance

Built on a native **Rust** core linked directly via Panama FFM — zero JNI, zero Mixins, end-to-end encrypted (`AES-128-GCM` / `ChaCha20-Poly1305`).

| Metric | Atom |
| :--- | :--- |
| **Server Peak RAM (cold boot)** | **`844 MB`** |
| **Server Footprint** | **`167 KB` JAR + `628 KB` SFU** |
| **3D Audio Mix (30 speakers, 20 ms)** | **`3.0 µs`** *(0.015% of frame)* |
| **AI Noise Suppression (RNNoise, 20 ms)** | **`34.3 µs`** *(0.17% of frame)* |
| **GPU Video Encode (192×144, RTX 5070)** | **`0.17 ms`** *(steady state)* |
| **Native Call Overhead** | **`9.4 ns`** *(106M calls/s)* |

---

## FAQ

**Is Atom free and open-source?**
Yes — dual-licensed under **MIT OR Apache-2.0**.

**Can I join existing servers that use other voice chat protocols?**
Yes — Atom includes built-in client compatibility with popular proximity voice chat servers and 1-click config import.

**Is my mic or camera ever sent without permission?**
No — capture only runs when you enable it in-game, and all voice/video traffic is encrypted.

**Does Atom support Sound Physics Remastered?**
Yes — wall occlusion, cave reflections, and distance attenuation integrate automatically when installed together.

**Where do I report a bug?**
Check `logs/latest.log` for `[Atom]` lines and [open an issue on GitHub](https://github.com/AnarchByte0/Atom/issues/new/choose).

---

## For Developers

<details>
<summary><b>Build from Source, Addon APIs & Docs</b></summary>

* **Public Addon APIs:** `AtomVoiceClientApi` (speaking events, voice state) and `AtomVoiceServerApi` (custom volume categories, audio discs/radios/horns, connect/disconnect listeners).
* **Docs:** [Documentation Index](docs/README.md) • [Benchmarks & Tests](docs/BENCHMARKS.md) • [Addon APIs](docs/ADDON_API.md) • [Compatibility](docs/COMPATIBILITY.md) • [Architecture](docs/ARCHITECTURE.md) • [UDP Protocol](docs/PROTOCOL.md) • [Server Setup](docs/SERVER_SETUP.md)

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p atom-ffi
cargo build --release -p atom-ffi --no-default-features --features sfu
```

</details>

---

## License

Dual-licensed under **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.
