# Atom — Media Engine Architecture (Voice + Video for Minecraft)

> **Status:** Design specification  
> **Target platform:** Modern Minecraft (Java 25, Vulkan-ready backend, zero legacy OpenGL, zero JNI)  
> **Core principle:** Maximum bandwidth, CPU, and latency efficiency through a native Rust core, WireGuard/SFrame-style encryption, and a spatial SFU.

---

## 1. Project Overview & Goals

**Atom** is a next-generation voice and video mod for Minecraft built as a **thin Java adapter + native Rust engine (`cdylib`)**.

### Why We Avoid Legacy Stacks

| Replaced Technology | Reason | Atom Replacement |
| --- | --- | --- |
| **WebRTC (`libwebrtc`)** | Heavy (~30–50 MB), lots of legacy code (SDP, ICE/STUN/TURN, DTLS-SRTP, SCTP), high CPU usage | Custom minimal UDP protocol (~2–5 MB binary), 0-RTT startup via Minecraft TCP |
| **FFmpeg (for VoIP)** | Heavy wrapper around `libopus`, harder cross-compilation, LGPL/GPL static linking risks | Pure-Rust / direct `libopus` + hybrid `AV1` / `H.264` (`NVENC` / `AMF` / `QSV` / `VA-API` / `VideoToolbox` + `dav1d` / `openh264`) |
| **JNI** | Slow Java↔Native transitions, verbose boilerplate, higher JVM crash risk | **Project Panama (`java.lang.foreign` / FFM API)** with zero-copy `MemorySegment` |
| **OpenGL** | Slow per-frame uploads of dozens of textures, manual CPU `YUV → RGB` conversion | **Modern Blaze3D / Vulkan** pipeline (async upload, GPU `YCbCr`, instanced quads) |
| **QUIC for SFU fan-out** | TLS 1.3 forces the server to decrypt and re-encrypt every packet per viewer (×N CPU) | Raw UDP + **WireGuard/SFrame model**: encrypted once by the sender, zero-copy forwarded by the SFU |

---

## 2. High-Level Architecture

```mermaid
flowchart LR
    subgraph Client ["Minecraft Client (Java 25 / Panama FFM)"]
        UI["UI / HUD / Settings / Keybinds"]
        Scene["Scene Scanner (look vector, screen_px, occlusion)"]
        Render["3D / Blaze3D Renderer"]
        FFM_C["Java FFM Bridge (MemorySegment)"]
    end

    subgraph EngineC ["Rust Client Engine (cdylib)"]
        AudioC["atom-audio (cpal, RNNoise, Opus, HRTF)"]
        VideoC["atom-video (nokhwa, SIMD SAD, AV1 / H.264)"]
        ProtoC["atom-protocol (AEAD, Replay Window, Coalescing)"]
        NetC["UDP Socket + Lock-Free Ring Buffers"]
    end

    subgraph Server ["Minecraft Server + SFU"]
        MC_S["Java MC Server (Handshake, keys, permissions)"]
        SFU["atom-sfu (Zero-Copy Router, Culling, Anti-DDoS)"]
    end

    UI --> FFM_C
    Scene --> FFM_C
    FFM_C <-->|"C-ABI / rtrb"| EngineC
    VideoC -->|"Staging Buffer / YUV"| Render
    MC_S <-->|"Encrypted MC TCP (0-RTT keys)"| UI
    NetC <-->|"UDP (12B hdr + AEAD + Coalescing)"| SFU
    SFU -->|"Fan-out without re-encryption"| OtherClients["Other Clients"]
```

### Separation of Responsibilities

- **Java (thin JAR):**
  - Loader integration, UI, settings, keybinds, HUD indicators, and icons above players.
  - Game context collection (position, camera orientation, dimension, `screen_px` visibility, `occlusion`).
  - Secure 0-RTT handshake over Minecraft's encrypted TCP channel (UDP port + encryption keys).
  - Rendering overhead webcams and in-world screens via Blaze3D.
- **Rust (`cdylib`):**
  - Real-time audio capture and playback off the JVM GC heap.
  - Noise suppression (`RNNoise`), AGC, resampling, and Opus encoding/decoding.
  - Spatial acoustics (binaural HRTF, wall-occlusion low-pass filter, algorithmic stereo cave reverb).
  - Webcam capture (`nokhwa`), motion analysis (SIMD SAD), face masking, and video encoding/decoding.
  - Encrypted UDP transport, jitter buffer (`NetEQ-lite`), congestion control, and server-side SFU routing.

---

## 3. Repository Layout (Cargo Workspace + Multi-Loader Java)

```text
Atom/
├── docs/
│   ├── README.md            # Documentation index & test commands
│   ├── ARCHITECTURE.md      # High-level architecture & pipelines
│   ├── PROTOCOL.md          # Binary UDP protocol & cryptography spec
│   ├── BENCHMARKS.md        # Real-hardware benchmark & test results
│   ├── ADDON_API.md         # AtomVoiceClientApi & AtomVoiceServerApi guide
│   ├── COMPATIBILITY.md     # External protocols, SPR bridge & GPU backends
│   ├── SERVER_SETUP.md      # Server setup, firewall, Pterodactyl & Velocity
│   ├── ROADMAP.md           # Implementation roadmap
│   └── RUST_MIGRATION.md    # Java-to-Rust migration notes
├── Cargo.toml               # Rust workspace
├── crates/
│   ├── atom-protocol/       # Binary headers, AEAD (AES-128-GCM / ChaCha20), replay window, config
│   ├── atom-audio/          # cpal, RNNoise, AGC, Opus, HRTF, reverb, WAV recorder, SIMD mixer
│   ├── atom-video/          # nokhwa, AV1/H.264 HW+SW codecs, simulcast, lip-sync, in-world screens
│   ├── atom-sfu/            # Zero-copy SFU router, O(1) spatial hash grid, groups, Token Bucket
│   ├── atom-compat/         # Clean-room Simple Voice Chat & Plasmo Voice client adapters
│   ├── atom-client/         # Pure-Rust client engine (UDP, speaking/LOD state, fragmentation)
│   └── atom-ffi/            # Panic-safe extern "C" ABI (full client + SFU-only atom_server_core)
└── mod/
    ├── common/              # Shared config, wire codec, public APIs, FFM bridge, smoke tests
    ├── fabric/              # Fabric client adapter + Dark Stone UI + 56 locale JSONs
    ├── neoforge/            # NeoForge client adapter + mc26_2/mc26_3/mc26_4 compat shims
    └── server/              # Universal 4-platform server JAR (Fabric, NeoForge, Paper, Velocity)
```

### Crate Responsibilities

- **`atom-protocol`** — Shared packet format for client and server: header serialization, hardware-accelerated `AES-128-GCM` (AES-NI / ARMv8 Crypto) with `ChaCha20-Poly1305` fallback, 64-bit sliding replay window, packet coalescing, and shared `.properties` config parsing/validation.
- **`atom-audio`** — Complete audio pipeline: `cpal` I/O, `opus-pure` (RFC 6716 Opus with PLC/FEC/DTX), `nnnoiseless` (RNNoise), AGC, soft master limiter, streaming cubic resampler, fractional binaural HRTF, stereo cave reverb, SIMD stereo mixer, and multi-track WAV recorder.
- **`atom-video`** — Complete video pipeline: `nokhwa` webcam capture, native runtime-loaded GPU encoders (`NVENC` AV1/H.264, `AMF`, `QSV`, `VA-API`, `VideoToolbox`), `Media Foundation` / `VideoToolbox` HW decode, `OpenH264` / `rav1e` / `dav1d` / `CompactYUV` fallbacks, demand-driven simulcast, A/V lip-sync, and in-world screen management.
- **`atom-sfu`** — Async UDP SFU router (embedded via `atom_server_core` or standalone `atom-sfu-daemon`): zero-copy fan-out, `O(1)` `SpatialHashGrid`, group routing (`Normal`, `Open`, `Isolated`), broadcast zones, active-speaker boost, key rotation, and per-sender Token Bucket rate limiting.
- **`atom-compat`** — Clean-room client compatibility adapters for Simple Voice Chat and Plasmo Voice servers, sharing the exact same Rust DSP/HRTF audio engine.
- **`atom-client`** — Client-side UDP session state, speaking/LOD timers, and round-robin acoustic scheduling.
- **`atom-ffi`** — Thin panic-safe `extern "C"` boundary (`catch_unwind`, `AtomStatus`, ABI version checks) exported to Java 25 Panama FFM. Supports both the full client binary (`atom_core`) and the minimal SFU-only server binary (`atom_server_core`).

---

## 4. Video Codec Strategy (`AV1` + `H.264`, No `H.265`)

### Why We Exclude `H.265 / HEVC`
- **Patents & drivers:** Hardware HEVC is frequently disabled out of the box on Linux (Mesa/Fedora/Ubuntu), and Windows sometimes requires a separate store extension.
- **No lightweight non-GPL fallback:** `x265` is GPL and too heavy for real-time use on lower-end PCs.
- **Simpler matrix:** `AV1 + H.264` covers every target system cleanly from older laptops to modern GPUs.

### Asymmetric Model (0% Transcoding on SFU)

| Codec | Encode | Decode | When Used |
| --- | --- | --- | --- |
| **`AV1`** | Hardware GPU (`NVENC AV1`) or optional `rav1e` CPU | Hardware GPU or **`dav1d`** CPU | Default HW choice when sender GPU and viewers support AV1 (−35–45% bandwidth vs H.264) |
| **`H.264`** | Hardware GPU (`NVENC` / `AMF` / `QSV` / `VA-API` / `VideoToolbox`) or **`OpenH264`** CPU | Hardware GPU (`Media Foundation` / `VideoToolbox`) or **`OpenH264`** CPU | Universal baseline for maximum compatibility |

All codec libraries are dynamically probed from the host OS at runtime — **zero proprietary DLLs or shared libraries are bundled**.

---

## 5. Adaptive Bandwidth & CPU Savings

| Mechanism | How It Works | Expected Benefit |
| --- | --- | --- |
| **Screen-Space Resolution Scaling** | Client sends `(player_id, screen_px, occlusion)` periodically; SFU chooses `LOW` / `MID` / `HIGH` | Up to **70–85%** video bandwidth savings |
| **Zero-Upload (`PAUSE_VIDEO`)** | When nobody is looking at a player, SFU sends `PAUSE_VIDEO` and stops the encoder | **0 bytes/s** idle upload |
| **Content-Aware Dynamic FPS** | Motion-based frame diff throttles static webcams down and boosts active speakers | **40–70%** lower video traffic |
| **Active Speaker Boost** | Speaking players receive higher layer/FPS priority under congestion | Clearer focus on the active speaker |
| **UDP Packet Coalescing** | SFU bundles multiple encrypted audio frames into one UDP packet (≤ 1200 B MTU) | **5–10×** fewer packets per second & syscalls |
| **Spatial Hash Grid** | Server queries neighbors in chunk cells instead of $O(N^2)$ pair scans | Constant $O(1)$ routing lookup |

---

## 6. Modular Native Distribution (Thin Pure-Java JAR)

Rather than bundling every OS binary inside a single bloated JAR, Atom ships as a tiny pure-Java JAR and downloads the matching native module on first launch from GitHub Releases:

1. Fetches the release `manifest.json` (version, platform ID, URL, byte size, **SHA-256** checksum).
2. Downloads into `.atom/modules/<version>/<platform>/`, verifies **SHA-256**, and atomically moves into place.
3. Automatically prunes older cached version folders (`pruneOldVersions`).
4. Servers can load the minimal SFU-only **`atom_server_core`** (~628 KB) instead of the full client **`atom_core`** (~5.17 MB) for lower RAM usage (`844.3 MB` cold boot).

---

## 7. Target Platforms (`cdylib`)

| Platform | Rust Target |
| --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |
| Linux x64 (glibc / musl) | `x86_64-unknown-linux-gnu` / `x86_64-unknown-linux-musl` |
| Linux ARM64 (glibc / musl) | `aarch64-unknown-linux-gnu` / `aarch64-unknown-linux-musl` |
| Linux RISC-V 64 | `riscv64gc-unknown-linux-gnu` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| macOS Intel | `x86_64-apple-darwin` |

---

## 8. Licensing

Dual-licensed under **MIT OR Apache-2.0** under **AnarchByte**. All core dependencies are MIT / Apache-2.0 / BSD compatible (zero GPL).
