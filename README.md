# Atom

Next-generation **Voice + Video** mod for modern Minecraft (Java 25+, Vulkan / Blaze3D) built as a thin **Pure-Java multi-loader JAR** (Fabric & NeoForge) backed by a high-efficiency **Rust native engine** downloaded modularly from GitHub Releases with SHA-256 verification.

## Highlights

- **Custom WireGuard/SFrame-style UDP protocol** (`atom-protocol`): 12B authenticated header, `ChaCha20-Poly1305` AEAD, 64-bit replay window, zero-copy SFU fan-out, and audio packet coalescing.
- **Balanced video codec strategy** (`atom-video`): `AV1` (HW encode + GPU/`dav1d` decode) + `H.264` (HW + `openh264` fallback), zero server transcoding, no `H.265/HEVC`.
- **Spatial SFU** (`atom-sfu`): Screen-Space Resolution Scaling (`screen_px`), `PAUSE_VIDEO` / `RESUME_VIDEO`, dynamic `SET_CODEC`, Feedback congestion control, and Token Bucket Anti-DDoS.
- **Clean-room compat layer** (`atom-compat`): unified `TransportBackend` for native **Atom**, **Simple Voice Chat**, and **Plasmo Voice v2** servers.
- **Zero-JNI Java 25 FFM API** (`atom-client` + `atom-ffi`): panic-safe `extern "C"` ABI with version checks (`atom_abi_version`) and lock-free `rtrb` ring buffers.

## Documentation

- [Architecture & Roadmap](docs/ARCHITECTURE.md)
- [Binary UDP Protocol Specification](docs/PROTOCOL.md)

## Quick Build & Test

```powershell
# Rust workspace (lint, tests, cdylib)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p atom-ffi

# Java 25 common module + end-to-end smoke test
javac -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/debug/atom_ffi.dll
```
