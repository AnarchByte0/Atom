# Atom — Development Roadmap

> Current feature status aligned with [ARCHITECTURE.md](./ARCHITECTURE.md) and [PROTOCOL.md](./PROTOCOL.md).

## 1. Multiplayer & Server Integration
- [x] 0-RTT handshake over Minecraft TCP (`atom:handshake`).
- [x] Universal 4-platform server JAR (`Fabric Server`, `NeoForge Server`, `Paper/Purpur`, `Velocity`) + standalone `atom-sfu-daemon`.
- [x] Authoritative voice groups sync (`Normal`, `Open`, `Isolated`, optional passwords).
- [x] Broadcast zones (`/atom zone`), server-wide broadcast (`/atom broadcast`), and speaking poll.
- [x] Scene scanner + periodic `VisibilityUpdate` (`screen_px`, occlusion).
- [x] Public addon APIs: `AtomVoiceClientApi` & `AtomVoiceServerApi` (custom volume categories, custom positional audio, events).
- [x] **56 localized in-game languages** with fallback to `en_us.json`.

## 2. Audio Codecs & DSP (`atom-audio`)
- [x] Pure-Rust `Opus` (`opus-pure`) with PLC/FEC/DTX + `IMA-ADPCM` / `PCM16` fallback.
- [x] `RNNoise` AI denoiser (`nnnoiseless`) + AGC + soft limiter + neural speech gate.
- [x] Fractional binaural 3D `HRTF` + stereo cave reverb + SIMD stereo mixer.
- [x] Streaming cubic resampler + adaptive jitter buffer with WSOLA time-stretching.
- [x] Separate self-monitoring (`set_monitor`) & per-player multi-track WAV recorder.
- [ ] Optional `libopus 1.5` **DRED** redundancy for extreme packet loss.
- [ ] Optional `DeepFilterNet` pro denoiser mode.

## 3. Video Codecs, Simulcast & Hardware Acceleration (`atom-video`)
- [x] `H.264` (`OpenH264`) + `AV1` (`rav1e` / `dav1d`) + `CompactYUV` fallback.
- [x] Runtime-loaded GPU hardware encoders: `NVENC` (AV1 & H.264, live-verified on RTX 5070), `AMF`, `QSV`, `VA-API`, `VideoToolbox`.
- [x] Hardware decode hooks (`Media Foundation` on Windows, `VideoToolbox` on macOS) with safe SW fallback.
- [x] Demand-driven simulcast + `PAUSE_VIDEO` (zero idle upload) + smooth distance fade.
- [x] `AvLipSync` and in-world screen manager.
- [ ] Live hardware verification on physical macOS (VideoToolbox) and Linux AMD/Intel (VA-API) machines.

## 4. Protocol & SFU Scaling (`atom-protocol`, `atom-sfu`)
- [x] Hardware-accelerated `AES-128-GCM` (AES-NI / ARMv8 Crypto) with `ChaCha20-Poly1305` fallback.
- [x] `O(1)` `SpatialHashGrid`, packet coalescing, key rotation (`RotatingCipher`), active-speaker boost, and Token Bucket rate limiting.
- [x] Minimal SFU-only `atom_server_core` (~628 KB) with bounded 2-worker Tokio runtime (`844.3 MB` server peak RAM).
- [x] Linux `sendmmsg` / `recvmmsg` batching module.

## 5. Loaders, Compatibility & Distribution
- [x] Client compatibility for `Simple Voice Chat` and `Plasmo Voice` servers + 1-click config import.
- [x] Unified Fabric + NeoForge client JAR with `mc26_2` / `mc26_3` / `mc26_4` compat shims.
- [x] NeoForge Dark Stone UI, HUD overlay (`RenderHudEvent.Post`), remote video cache, and Plasmo v2 support.
- [x] Automated GitHub Actions release pipeline (9 native targets + Java 25 mod/server JARs + Modrinth sync).
- [ ] Full 3D overhead webcam render layer on NeoForge.
