<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### Czat głosowy 3D zbliżeniowy i kamery internetowe na żywo dla Minecraft

**Nowoczesny silnik open-source zapewniający krystalicznie czysty dźwięk przestrzenny 3D i kamery nad głową na Fabric, NeoForge, Paper/Purpur i Velocity — bez Mixins i bez dodatkowych modów głosowych.**

Zasilany natywnym rdzeniem **Rust** z binauralnym 3D HRTF, integracją **Sound Physics Remastered**, redukcją szumów AI **RNNoise**, publicznym API serwerowym (**`AtomVoiceServerApi`**) oraz wbudowaną kompatybilnością z **Simple Voice Chat** i **Plasmo Voice**.

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#pobieranie-i-instalacja)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#licencja)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[English](README.md) • [Українська](README.uk.md) • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • **Polski** • [中文](README.zh.md)

</div>

---

## Pobieranie i instalacja

1. **Gracze (Fabric i NeoForge):** Pobierz `atom-<version>+mc<mc>.jar` z **[Modrinth](https://modrinth.com/project/atom-pro)** lub **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)** i wrzuć do folderu `mods/`. Natywny silnik Rust pobierze się automatycznie z weryfikacją **SHA-256**.
2. **Serwery (Fabric, NeoForge, Paper/Purpur, Velocity):** Wrzuć uniwersalny `atom-<version>+mc<mc>-server.jar` (`167 KB`) do `mods/` lub `plugins/` i otwórz **port UDP `24455`**.

---

## Domyślne skróty klawiszowe

| Akcja | Klawisz |
| :--- | :--- |
| **Otwórz ustawienia Atom** | `V` |
| **Wycisz mikrofon** | `M` |
| **Wycisz cały dźwięk (Deafen)** | `H` |
| **Kamera ON / OFF** | `N` |
| **Push-to-Talk** | `Caps Lock` |
| **Szept** | `Left Alt` |

---

## Najważniejsze funkcje i benchmarki (Serwer Fabric + RTX 5070)

* **56 wbudowanych języków**, interfejs Dark Stone i pełna zgodność funkcji między Fabric i NeoForge.
* **Publiczne API:** `AtomVoiceClientApi` i `AtomVoiceServerApi` dla dodatków (radia, płyty, mosty Discord).
* **Akceleracja GPU bez własnościowych bibliotek DLL:** NVIDIA NVENC (H.264/AV1), AMD AMF, Intel QSV, Linux VA-API oraz macOS VideoToolbox.
* **Ultralekki serwer SFU:** `167 KB` JAR + `628 KB` moduł `atom_server_core` — **mniejsze zużycie RAM niż Simple Voice Chat i Plasmo Voice**.

| Pomiar | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **Szczytowy RAM serwera** | **`844.3 MB`** *(najniższy)* | `865.0 MB` | `959.8 MB` |
| **Rozmiar serwera** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **Mikser SIMD 3D (30 / 100 głosów, 20 ms)** | **`3.00 µs` / `9.91 µs`** | — | — |
| **RNNoise AI (20 ms @ 48 kHz)** | **`34.26 µs`** *(0.171%)* | — | — |
| **SFU `SpatialHashGrid` (50 → 1 000 graczy)** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **Szyfrowanie (`AES-128-GCM` / `ChaCha20`)** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Panama FFM** | **`9.4 ns / wywołanie`** | — | — |
| **NVENC 192×144 (RTX 5070)** | **`0.173 ms`** *(steady)* | — | — |

---

## Licencja

Podwójna licencja **[MIT](LICENSE-MIT) LUB [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.
