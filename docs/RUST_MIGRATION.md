# Atom — Java-to-Rust Migration Notes

> Documents which subsystems live in Rust (`crates/*` + `atom-ffi`) via Java 25 Panama FFM, and which intentionally remain in Java (`mod/*`).

---

## 1. Architecture Boundary

```text
[Java: Minecraft API, UI, Render Hooks, Netty Payloads, Lang JSON]
                        │  Panama FFM (thin ABI, zero-copy MemorySegment)
                        ▼
[Rust atom_core: Audio, Video, DSP/VAD, Smoothing, Crypto, UDP, SFU]
```

- **Rule 1:** Move **hot audio/video processing**, **shared business logic** (Fabric & NeoForge), and **synchronized animation/session state** into Rust.
- **Rule 2:** Keep Minecraft-facing hooks in Java (`Screen`, `HudElementRegistry`, `RenderHudEvent`, `KeyMapping`, Netty payloads, `Language.getInstance()`).

---

## 2. Already Migrated to Rust

| Subsystem | Rust Location | Notes |
| --- | --- | --- |
| **Audio DSP, Opus, RNNoise, AGC, HRTF, Limiter** | `crates/atom-audio` | Real-time lock-free audio thread with SIMD stereo mixer |
| **Spatial 3D math & acoustic smoothing** | `crates/atom-audio/src/dsp.rs` | Exported as `atom_audio_compute_spatial_3d` & `atom_audio_smooth_acoustics` |
| **HUD animation smoothing** | `crates/atom-audio/src/dsp.rs` | Exported as `atom_audio_hud_anim_step` & `atom_ui_poll_state` |
| **Video codecs, HW encode/decode, YUV→ABGR** | `crates/atom-video` | NVENC/AMF/QSV/VA-API/VideoToolbox + OpenH264/AV1/CompactYUV |
| **Config parser & validator** | `crates/atom-protocol/src/config.rs` | Shared `atom.properties` / `atom-server.properties` roundtrip |
| **AEAD cryptography & replay protection** | `crates/atom-protocol/src/crypto.rs` | Hardware-accelerated `AES-128-GCM` + `ChaCha20-Poly1305` |
| **SFU routing, spatial grid, session manager** | `crates/atom-sfu` | `O(1)` `SpatialHashGrid`, `atom_session_mgr_*` |
| **Client engine state (speaking / LOD)** | `crates/atom-client/src/engine.rs` | Shared across Fabric and NeoForge via `atom_client_engine_*` |
| **Protocol detector, handshake, migration** | `crates/atom-compat` | `atom_compat_count_svc_volumes` + TCP packet parsers |

---

## 3. Intentionally Kept in Java

| Component | Why It Stays in Java |
| --- | --- |
| `AtomScreen` / `AudioTab` / `CameraTab` / `AtomNeoForgeScreen` | Direct integration with Minecraft GUI classes |
| `AtomHudOverlay` / `AtomNeoForgeHud` | Direct access to loader HUD render events |
| `KeyMapping` / `AtomKeyBindsScreen` | Vanilla Minecraft controls menu integration |
| `AtomPayloads` / `CompatPayloads` / `AtomNeoForgePayloads` | Minecraft Netty custom payload registration |
| `GitHubModuleManager` / `ModuleManifest` / `Platform` | Bootstraps and verifies the native Rust library before Rust loads |
| `assets/atom/lang/*.json` (56 locales) | Native Minecraft `Language.getInstance()` integration |

---

## 4. Verification Checklist

1. `cargo clippy --workspace --all-targets -- -D warnings`
2. `cargo test --workspace`
3. `cargo build --release -p atom-ffi` and `cargo build --release -p atom-ffi --no-default-features --features sfu`
4. `javac --release 25` + `AtomSmokeTest` against `target/release/atom_ffi.dll`
5. Local compile check of `mod/neoforge` across `mc26_2`, `mc26_3`, and `mc26_4`.
