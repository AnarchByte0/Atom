# Atom vs Simple Voice Chat vs Plasmo Voice — Benchmarks & Comparison

Real release-mode measurements executed with:

```powershell
cargo run --release -p atom-ffi --example bench_comparison
```

Baseline: **64-byte Opus voice frame**, **50 pkt/s** (20 ms frames @ 48 kHz), `--release` profile, **Atom `v0.1.5`**.

---

## 1. Wire Overhead & Encryption Speed (100,000 encode+decode roundtrips)

| Protocol | Wire Size (64 B Opus) | Header + Auth Overhead | Latency (enc+dec) | Throughput |
| --- | ---: | ---: | ---: | ---: |
| **Atom Native** (`ChaCha20-Poly1305`) | **100 B** | **36 B** | 2,093.1 ns/pkt | 0.48M pkt/s |
| **SVC 2.6.x** (`AES-128-GCM`) | 121 B | 57 B | **352.4 ns/pkt** | **2.84M pkt/s** |
| **Plasmo Voice v2** (compat) | 123 B | 59 B | 361.0 ns/pkt | 2.77M pkt/s |

**Key takeaway:**
- Atom's custom binary header cuts protocol overhead by **36.8% vs SVC** and **39.0% vs Plasmo**.
- On x86_64 CPUs with AES-NI, `AES-128-GCM` is **~5.9× faster** than pure-Rust `ChaCha20-Poly1305`. Even so, Atom's `0.48M pkt/s` still covers ~9,600 concurrent active speakers on a single core (and `ChaCha20-Poly1305` wins on ARM/mobile CPUs without AES-NI).

---

## 2. Audio Wire Bandwidth (excl. IPv4/UDP 28 B headers)

| Protocol | 1 active speaker | 10 active speakers | 50 active speakers | Savings vs SVC |
| --- | ---: | ---: | ---: | ---: |
| **Atom Native** | **40.0 kbps** | **400.0 kbps** | **2,000.0 kbps** | **−17.4%** |
| **SVC 2.6.x** | 48.4 kbps | 484.0 kbps | 2,420.0 kbps | baseline |
| **Plasmo Voice v2** | 49.2 kbps | 492.0 kbps | 2,460.0 kbps | +1.7% |

---

## 3. Audio Pipeline CPU Cost (20 ms real-time budget @ 48 kHz)

| Stage | Time / 20 ms | % of 1 CPU Core (real-time) | Notes |
| --- | ---: | ---: | --- |
| **Opus encode + decode** (`opus-pure`) | 46.1 µs | **0.23%** | avg 81.0 B/frame (32.4 kbps raw) |
| **RNNoise AI Denoiser + VAD** (`nnnoiseless`) | 50.0 µs | **0.25%** | neural speech probability + noise suppression |
| **BinauralHrtf** (1 speaker) | 5.8 µs | **0.029%** | ITD + ILD 3D spatialization |
| **BinauralHrtf** (10 speakers) | 58.1 µs | **0.29%** | scales linearly in Rust |
| **BinauralHrtf** (50 speakers) | 290.6 µs | **1.45%** | 50 simultaneous 3D speakers < 1.5% core |

Total client voice stack (Opus + RNNoise + 10 3D speakers) uses **~0.77%** of a single core's 20 ms budget.

---

## 4. Video Pipeline (192×144 @ 15 FPS — Atom Exclusive)

| Codec / Mode | Time / frame (enc+dec) | Avg Frame Size | Bitrate @ 15 FPS |
| --- | ---: | ---: | ---: |
| **H.264** (`openh264`, per-peer decoder) | 1.21 ms | 3,567 B | 428.1 kbps |
| **CompactYUV** (pure-Rust fallback) | 170.9 µs | 7,933 B | 951.9 kbps |
| **`PAUSE_VIDEO` idle** (no viewers) | **0.00 ms** | **0 B** | **0.0 kbps** |

*Note: synthetic moving test pattern is high-entropy; real webcam video with static backgrounds typically compresses 2–4× smaller.*

---

## 5. Artifact Sizes (`v0.1.5`)

- `atom-0.1.5-fabric.jar`: **336,569 B** (~329 KB, thin pure-Java mod, zero bundled natives)
- `atom_core.dll` (`windows-x86_64`): **4,123,648 B** (~3.93 MB, monolithic Rust audio+video+compat engine)

---

## 6. Feature & Architecture Comparison

| Feature | Atom | Simple Voice Chat | Plasmo Voice v2 |
| --- | :---: | :---: | :---: |
| 3D Proximity Voice (Opus 48 kHz) | Yes | Yes | Yes |
| Binaural HRTF (ITD/ILD) in Rust | Yes | No (OpenAL) | No (OpenAL) |
| Live 3D Overhead Webcams | **Yes** | No | No |
| `PAUSE_VIDEO` Zero-Upload | **Yes** | No | No |
| AI Voice Activity Detection (RNNoise VAD) | **Yes** | Threshold / PTT | Optional addon |
| RNNoise Noise Suppression | Yes | Yes | Yes |
| Push-to-Talk & 1–3 Key Combo Hotkeys | **Yes** | Single key | Single key |
| Whispering | Yes | Yes | Yes |
| Password Groups + Normal/Open/Isolated | Yes | Yes | Yes |
| Standalone SVC & Plasmo Server Compat | **Yes** | SVC only | Plasmo only |
| Sound Physics Remastered Integration | Yes | Yes | Yes |
| Built-in Languages | **46** | Community | Community |
| Encryption | ChaCha20-Poly1305 / AES-128-GCM | AES-128-GCM | AES |
| Zero-GC Native Audio/Video Engine (FFM) | **Yes** | No (JVM/OpenAL) | No (JVM/OpenAL) |
| Automatic Mic Gain (AGC) | No (planned) | Yes | Optional |
| Multi-track Audio Recording | No | Yes (addon) | Yes (addon) |
| Legacy Loaders (Forge / Quilt / Bungee) | No | Yes | Yes |
| Addon Ecosystem | Early (`AtomVoiceApi`) | Large | Large |
