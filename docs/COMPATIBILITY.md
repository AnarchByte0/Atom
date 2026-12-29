# Compatibility & Hardware Backends

This page documents external protocol compatibility, third-party mod integrations, and native GPU video backends supported by Atom.

## Client-Side Voice Server Compatibility

Atom's client automatically detects the server protocol using priority order **`Atom > Simple Voice Chat > Plasmo Voice`** (`atom-compat::detector`):

| Protocol | Status | Notes |
| :--- | :--- | :--- |
| **Atom UDP** | Full native support | `AES-128-GCM` (AES-NI / ARMv8) with `ChaCha20-Poly1305` fallback, groups, whisper, broadcast zones, live overhead webcams, `AtomVoiceServerApi` |
| **Simple Voice Chat 2.6.x** | Built-in client support | AES-128-GCM + Opus, groups, whisper, volume categories (`voicechat:add_category` / `remove_category`), `LocationSound` addons (AudioPlayer, discs, horns) |
| **Plasmo Voice v2** | Experimental client support | Handshake + UDP loopback verified; live dedicated server boot verified (`NioDatagramChannel`) |

> **Note:** Atom Server stays intentionally Atom-native (no server-side SVC/Plasmo bridge) to keep the SFU core tiny (`628 KB`), fast, and lower RAM (`844.3 MB`).

## 1-Click Config Migration

Inside Atom Settings (**`V`** → Advanced), players can import preferences from existing **Simple Voice Chat** or **Plasmo Voice** installations with one click (`atom-compat::migration`).

## Sound Physics Remastered

When **Sound Physics Remastered** is installed alongside Atom, wall occlusion, cave reflections, and distance attenuation integrate automatically into Atom's 3D binaural mixer. Acoustics smoothing is offloaded to Rust (`atom_audio_smooth_acoustics`).

## Hardware GPU Video Backends

Atom bundles **zero proprietary DLLs/SOs**. It dynamically probes installed OS/driver libraries at runtime:

| OS | Backend Priority | Notes |
| :--- | :--- | :--- |
| **Windows** | **NVIDIA NVENC (AV1 → H.264)** → **AMD AMF** → **Intel QSV/oneVPL** → **Media Foundation** → OpenH264 / CompactYUV | Live-verified on RTX 5070 (NVENC API 13.1, `0.173 ms` steady) |
| **Linux** | **NVIDIA NVENC** → **VA-API** (AMD Mesa / Intel) → OpenH264 / CompactYUV | Compile-verified; requires physical AMD/Intel/NVIDIA Linux host for live output verification |
| **macOS** | **VideoToolbox** → OpenH264 / CompactYUV | Compile-verified; requires physical Mac for live output verification |

Hardware decoding is wired through **Media Foundation (`mf_dec`)** on Windows and **VideoToolbox (`vt_dec`)** on macOS, falling back cleanly to `libdav1d` (AV1) / `OpenH264` (H.264) when unavailable.
