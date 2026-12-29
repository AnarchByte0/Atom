<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### Chat vocal 3D de proximité et webcams en direct pour Minecraft

**Un moteur moderne open-source pour un son spatial 3D cristallin et des webcams au-dessus de la tête sur Fabric, NeoForge, Paper/Purpur et Velocity — sans Mixins ni autre mod vocal.**

Propulsé par un cœur natif en **Rust** avec HRTF 3D binaural, intégration **Sound Physics Remastered**, réduction de bruit IA **RNNoise**, API serveur publique (**`AtomVoiceServerApi`**) et compatibilité directe avec **Simple Voice Chat** et **Plasmo Voice**.

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#téléchargement-et-installation)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#licence)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[English](README.md) • [Українська](README.uk.md) • [Deutsch](README.de.md) • [Español](README.es.md) • **Français** • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## Téléchargement et installation

1. **Joueurs (Fabric & NeoForge) :** Téléchargez `atom-<version>+mc<mc>.jar` sur **[Modrinth](https://modrinth.com/project/atom-pro)** ou **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)** et placez-le dans `mods/`. Le moteur Rust se télécharge automatiquement avec vérification **SHA-256**.
2. **Serveurs (Fabric, NeoForge, Paper/Purpur, Velocity) :** Placez le JAR universel `atom-<version>+mc<mc>-server.jar` (`167 KB`) dans `mods/` ou `plugins/` et ouvrez le **port UDP `24455`**.

---

## Raccourcis par défaut

| Action | Touche |
| :--- | :--- |
| **Ouvrir les paramètres Atom** | `V` |
| **Couper le microphone** | `M` |
| **Couper tout le son (Deafen)** | `H` |
| **Webcam ON / OFF** | `N` |
| **Appuyer pour parler (PTT)** | `Caps Lock` |
| **Chuchoter** | `Left Alt` |

---

## Points forts & benchmarks réels (Serveur Fabric + RTX 5070)

* **56 langues intégrées**, interface Dark Stone et parité complète entre Fabric et NeoForge.
* **APIs publiques :** `AtomVoiceClientApi` et `AtomVoiceServerApi` pour les addons (radios, disques personnalisés, ponts Discord).
* **Accélération GPU sans DLL propriétaire :** NVIDIA NVENC (H.264/AV1), AMD AMF, Intel QSV, Linux VA-API et macOS VideoToolbox.
* **Serveur ultra-léger :** `167 KB` JAR + `628 KB` module SFU `atom_server_core` — **moins de RAM que Simple Voice Chat et Plasmo Voice**.

| Mesure | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **RAM pic serveur** | **`844.3 MB`** *(la plus basse)* | `865.0 MB` | `959.8 MB` |
| **Taille du serveur** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **Mixage SIMD 3D (30 / 100 voix, 20 ms)** | **`3.00 µs` / `9.91 µs`** | — | — |
| **RNNoise IA (20 ms @ 48 kHz)** | **`34.26 µs`** *(0.171%)* | — | — |
| **SFU `SpatialHashGrid` (50 → 1 000 joueurs)** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **Chiffrement (`AES-128-GCM` / `ChaCha20`)** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Panama FFM** | **`9.4 ns / appel`** | — | — |
| **NVENC 192×144 (RTX 5070)** | **`0.173 ms`** *(steady)* | — | — |

---

## Licence

Double licence **[MIT](LICENSE-MIT) OU [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.
