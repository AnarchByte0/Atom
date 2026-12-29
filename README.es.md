<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### Chat de voz 3D por proximidad y cámaras web en vivo para Minecraft

**Un motor moderno de código abierto para audio espacial 3D cristalino y cámaras web sobre la cabeza en Fabric, NeoForge, Paper/Purpur y Velocity — sin Mixins ni mods de voz adicionales.**

Impulsado por un núcleo nativo en **Rust** con HRTF 3D binaural, integración con **Sound Physics Remastered**, supresión de ruido IA **RNNoise**, API pública de servidor (**`AtomVoiceServerApi`**) y compatibilidad directa con **Simple Voice Chat** y **Plasmo Voice**.

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#descarga-e-instalación)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#licencia)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[English](README.md) • [Українська](README.uk.md) • [Deutsch](README.de.md) • **Español** • [Français](README.fr.md) • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## Descarga e instalación

1. **Jugadores (Fabric y NeoForge):** Descarga `atom-<version>+mc<mc>.jar` desde **[Modrinth](https://modrinth.com/project/atom-pro)** o **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)** y colócalo en `mods/`. El motor nativo en Rust se descarga automáticamente con verificación **SHA-256**.
2. **Servidores (Fabric, NeoForge, Paper/Purpur, Velocity):** Coloca el JAR universal `atom-<version>+mc<mc>-server.jar` (`167 KB`) en `mods/` o `plugins/` y abre el **puerto UDP `24455`**.

---

## Controles por defecto

| Acción | Tecla |
| :--- | :--- |
| **Abrir ajustes de Atom** | `V` |
| **Silenciar micrófono** | `M` |
| **Ensordecer todo el sonido** | `H` |
| **Cámara ON / OFF** | `N` |
| **Pulsar para hablar (PTT)** | `Caps Lock` |
| **Susurrar** | `Left Alt` |

---

## Características y benchmarks reales (Servidor Fabric + RTX 5070)

* **56 idiomas integrados**, interfaz Dark Stone y paridad completa entre Fabric y NeoForge.
* **APIs públicas:** `AtomVoiceClientApi` y `AtomVoiceServerApi` para addons (discos personalizados, radios, puentes de Discord).
* **Aceleración GPU sin DLLs propietarias:** NVIDIA NVENC (H.264/AV1), AMD AMF, Intel QSV, Linux VA-API y macOS VideoToolbox.
* **Servidor ultraligero:** `167 KB` JAR + `628 KB` módulo SFU `atom_server_core` — **menor consumo de RAM que Simple Voice Chat y Plasmo Voice**.

| Métrica | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **RAM pico del servidor** | **`844.3 MB`** *(el más bajo)* | `865.0 MB` | `959.8 MB` |
| **Tamaño del servidor** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **Mezcla SIMD 3D (30 / 100 voces, 20 ms)** | **`3.00 µs` / `9.91 µs`** | — | — |
| **RNNoise IA (20 ms @ 48 kHz)** | **`34.26 µs`** *(0.171%)* | — | — |
| **SFU `SpatialHashGrid` (50 → 1,000 jugadores)** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **Cifrado (`AES-128-GCM` / `ChaCha20`)** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Panama FFM** | **`9.4 ns / llamada`** | — | — |
| **NVENC 192×144 (RTX 5070)** | **`0.173 ms`** *(steady)* | — | — |

---

## Licencia

Doble licencia **[MIT](LICENSE-MIT) O [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.
