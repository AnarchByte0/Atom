# Atom Benchmarks & Test Results

All measurements below were collected on real hardware in **release** mode (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`).

## Test Environment

* **OS:** Windows (`x86_64`), PowerShell, Java 25 (`--enable-native-access=ALL-UNNAMED`)
* **GPU:** NVIDIA GeForce RTX 5070 (`nvEncodeAPI64.dll` = NVENC API 13.1) + AMD iGPU
* **Dedicated Server:** Fabric `26.4.1` + `fabric-api 0.170.1+26.4.1`, `-Xmx1G -Xms256M`

---

## 1. Dedicated Server Cold-Boot RAM & Footprint

Measured peak OS Working Set (`PeakWorkingSet64`) during cold boot through `Done (...)!` and SFU socket bind.

| Server Setup | Artifact Size | Peak RAM | Notes |
| :--- | :--- | ---: | :--- |
| **Atom Server (`atom_server_core` SFU-only)** | **`167 KB` JAR + `628 KB` native** | **`844.3 MB`** | Bounded 2-worker 512 KB Tokio runtime + `serverOnly` Panama FFM |
| Simple Voice Chat `2.6.28` | `5.43 MB` | `865.0 MB` | `+20.7 MB` vs Atom SFU-only |
| Baseline (vanilla Fabric + Fabric API) | — | `882.0 MB` | No voice mod installed |
| Plasmo Voice `2.2.2` | `13.73 MB` | `959.8 MB` | `+115.5 MB` vs Atom SFU-only |
| Atom Server (full `atom_core` client DLL) | `167 KB` JAR + `5.17 MB` native | `1,033.4 MB` | Superseded by `atom_server_core` |

---

## 2. Cryptography & Replay Protection (80 B voice packet, enc + dec)

| Primitive | Latency / Packet | Throughput | Notes |
| :--- | ---: | ---: | :--- |
| **`AES-128-GCM` (`MediaCipher::new_fast`)** | **`0.277 µs`** | **`3.61M pkt/s`** | Hardware AES-NI / ARMv8 Crypto |
| `AES-128-GCM` (explicit suite) | `0.280 µs` | `3.57M pkt/s` | Constant-time authenticated encryption |
| `ChaCha20-Poly1305` (fallback) | `2.421 µs` | `413k pkt/s` | Used when hardware AES is unavailable |
| `ReplayWindow` check | **`0.58 ns`** | — | Lock-free sliding bitmask |

---

## 3. Audio DSP (`atom-audio`, 20 ms frame @ 48 kHz)

| Operation | Latency | % of 20 ms Budget |
| :--- | ---: | ---: |
| SIMD 3D stereo mix — **10 speakers** | **`1.00 µs`** | `0.005%` |
| SIMD 3D stereo mix — **30 speakers** | **`3.00 µs`** | `0.015%` |
| SIMD 3D stereo mix — **100 speakers** | **`9.91 µs`** | `0.050%` |
| `RNNoise` AI noise suppression | **`34.26 µs`** | `0.171%` |
| `IMA-ADPCM` codec roundtrip | `4.73 µs` | `0.024%` |
| `compute_peer_spatial_3d` (100 peers) | **`2.31 µs`** | `0.012%` |

---

## 4. SFU Routing & Scaling (`atom-sfu`)

| Operation | Latency | Complexity |
| :--- | ---: | :--- |
| `SpatialHashGrid` query (`r = 48 m`) — **50 players** | **`0.672 µs`** | $O(1)$ cell lookup |
| `SpatialHashGrid` query (`r = 48 m`) — **200 players** | **`0.725 µs`** | $O(1)$ cell lookup |
| `SpatialHashGrid` query (`r = 48 m`) — **500 players** | **`0.801 µs`** | $O(1)$ cell lookup |
| `SpatialHashGrid` query (`r = 48 m`) — **1,000 players** | **`0.809 µs`** | $O(1)$ cell lookup |
| `SessionManager` join/broadcast/leave lifecycle | **`52.0 ns`** | In-memory |
| `atom-compat` packet framing | **`27.01 ns`** | Zero-copy slice |

---

## 5. Video Pipeline (RTX 5070)

| Operation | Latency | Notes |
| :--- | ---: | :--- |
| `resize_rgba_cover` (`640×480 → 192×144`) + face mask | `0.578 ms` | CPU preprocessing |
| `NVENC` encode (`192×144`, warmup frame) | `1.481 ms` | Initial session warmup |
| `NVENC` encode (`192×144`, steady state) | **`0.173 ms`** | Hardware H.264 / AV1 |

---

## 6. Java 25 Panama FFM Call Overhead (post-JIT)

| FFM Downcall | Latency / Call | Rate |
| :--- | ---: | ---: |
| `protocolVersion()` | **`9.4 ns`** | `106M calls/s` |
| `clientEngineIsSpeaking()` | **`16.6 ns`** | `60M calls/s` |
| `audioComputeSpatial3d()` | **`94.1 ns`** | `10.6M calls/s` |
| `audioHudAnimStep()` | **`109.1 ns`** | `9.2M calls/s` |

---

## 7. Automated Verification & Reproducing

1. **Rust unit & integration tests (all crates):**
   ```powershell
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
   Includes live RTX 5070 NVENC H.264/AV1 tests, Media Foundation H.264 decode fallback test, AES-128-GCM / ChaCha20 roundtrips, SFU E2E fanout, Opus PLC/FEC, and Plasmo v2 UDP loopback.

2. **Java 25 FFM + live 2-player SFU smoke test (`AtomSmokeTest`):**
   ```powershell
   cargo build --release -p atom-ffi
   javac --release 25 -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
   javac --release 25 -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
   java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/release/atom_ffi.dll
   ```
   Verifies SHA-256 download integrity, stale cache pruning, ABI version check, real OS audio/camera enumeration, 2-player encrypted audio & 2,500 B fragmented video roundtrip, protocol detection priority, server commands/zones/screens, Rust `SessionManager` / `AtomClientEngine` / `audioHudAnimStep`, and both `AtomVoiceClientApi` and `AtomVoiceServerApi`.

3. **Build-time note:** Live physical tests on macOS (VideoToolbox) and Linux AMD/Intel (VA-API) are not available on the Windows benchmark host; those backends are compile-verified and covered by safe fallback probes.
