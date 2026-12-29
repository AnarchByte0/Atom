<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### 3D-Proximity-Voice-Chat & Live-Webcams über dem Kopf für Minecraft

**Eine moderne Open-Source-Voice-&-Video-Engine für glasklaren 3D-Raumklang und Live-Webcams auf Fabric, NeoForge, Paper/Purpur und Velocity — ohne Mixins und ohne zusätzliche Voice-Mods.**

Angetrieben von einer nativen **Rust**-Engine mit binauralem 3D-HRTF, **Sound Physics Remastered**-Integration, **RNNoise**-KI-Rauschunterdrückung, öffentlicher Server-Addon-API (**`AtomVoiceServerApi`**) sowie integrierter Kompatibilität zu **Simple Voice Chat** und **Plasmo Voice**.

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#download--installation)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#lizenz)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[English](README.md) • [Українська](README.uk.md) • **Deutsch** • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## Download & Installation

1. **Spieler (Fabric & NeoForge):** Lade `atom-<version>+mc<mc>.jar` von **[Modrinth](https://modrinth.com/project/atom-pro)** oder **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)** herunter und lege die Datei in `mods/`. Die native Rust-Engine wird beim ersten Start automatisch mit **SHA-256**-Prüfung geladen.
2. **Server (Fabric, NeoForge, Paper/Purpur, Velocity):** Lege die universelle `atom-<version>+mc<mc>-server.jar` (`167 KB`) in `mods/` oder `plugins/` und öffne **UDP-Port `24455`**.

---

## Steuerung

| Aktion | Standardtaste |
| :--- | :--- |
| **Atom-Menü öffnen** | `V` |
| **Mikrofon stummschalten** | `M` |
| **Gesamten Ton stummschalten (Deafen)** | `H` |
| **Webcam EIN / AUS** | `N` |
| **Push-to-Talk** | `Caps Lock` |
| **Flüstern** | `Left Alt` |

---

## Highlights & Reale Benchmarks (Fabric-Server + RTX 5070)

* **56 integrierte Sprachen**, dunkles Dark-Stone-UI und voller Fabric/NeoForge-Parität (HUD, Gruppen, Remote-Video-Cache).
* **Öffentliche APIs:** `AtomVoiceClientApi` & `AtomVoiceServerApi` für Addons (AudioPlayer, Radio, Discord-Bridges).
* **GPU-Hardwarebeschleunigung ohne proprietäre DLLs:** NVIDIA NVENC (H.264/AV1), AMD AMF, Intel QSV, Linux VA-API und macOS VideoToolbox.
* **Ultraleichter SFU-Server:** `167 KB` Server-JAR + `628 KB` SFU-Modul `atom_server_core` — **geringerer RAM-Verbrauch als Simple Voice Chat & Plasmo Voice**.

| Messwert | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **Server-RAM (Peak, Kaltstart)** | **`844.3 MB`** *(am niedrigsten)* | `865.0 MB` | `959.8 MB` |
| **Server-Größe** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **SIMD 3D-Mixer (30 / 100 Sprecher, 20 ms)** | **`3.00 µs` / `9.91 µs`** | — | — |
| **RNNoise KI-Rauschunterdrückung (20 ms)** | **`34.26 µs`** *(0.171%)* | — | — |
| **SFU `SpatialHashGrid` (50 → 1.000 Spieler)** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **Verschlüsselung (`AES-128-GCM` / `ChaCha20`)** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Panama FFM** | **`9.4 ns / Aufruf`** | — | — |
| **NVENC 192×144 (RTX 5070)** | **`0.173 ms`** *(steady)* | — | — |

---

## Lizenz

Dual-lizenziert unter **[MIT](LICENSE-MIT) ODER [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.
