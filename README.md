# Atom

Crystal-clear **3D proximity voice chat** and **live overhead webcams** for Minecraft — built for natural conversations, ultra-low latency, and smooth FPS.

## What You Experience

- **Natural 3D Voice**: Hear players from the exact direction they are standing, with smart AI voice detection that filters out keyboard clicks and desk knocks. Switch easily between Auto AI, Voice Threshold, and Push-to-Talk.
- **Live Overhead Cameras** *(on Atom servers)*: See friends' webcams floating cleanly above their heads. Video smoothly shrinks and fades with distance and pauses automatically when nobody is looking at you.
- **Works With Popular Voice Servers**: Built-in compatibility with **Simple Voice Chat** and **Plasmo Voice** servers — no extra voice mods needed.
- **Clean Minecraft Interface**: Vanilla-styled Dark Stone menu with 6 focused tabs, multi-key combo hotkeys (like `Ctrl + Mouse 5`), adjustable hotbar glow, subtle status icons, and 46 built-in languages.
- **Lightweight & Automatic**: Tiny mod JAR with a high-performance Rust audio/video engine that downloads and verifies itself automatically on Windows, Linux, and macOS.

## Documentation

- [Architecture & Roadmap](docs/ARCHITECTURE.md)
- [Binary UDP Protocol Specification](docs/PROTOCOL.md)

## Quick Build & Test

```powershell
# Rust workspace (lint, tests, cdylib)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p atom-ffi

# Java common module + end-to-end smoke test
javac -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/debug/atom_ffi.dll
```
