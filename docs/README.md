# Atom Documentation

Technical reference, benchmarks, test guides, and addon API documentation for **Atom**.

## Contents

| Document | Description |
| :--- | :--- |
| **[BENCHMARKS.md](BENCHMARKS.md)** | Full real-hardware benchmark suite: server RAM/startup, Rust DSP, SFU scaling, crypto, GPU video encode, and Panama FFM overhead |
| **[ADDON_API.md](ADDON_API.md)** | Public Java APIs (`AtomVoiceClientApi` & `AtomVoiceServerApi`) for third-party mods, plugins, audio discs, radios, and Discord bridges |
| **[COMPATIBILITY.md](COMPATIBILITY.md)** | External voice protocol compatibility (`SVC`, `Plasmo Voice`), 1-click config migration, Sound Physics Remastered bridge, and GPU video backends |
| **[SERVER_SETUP.md](SERVER_SETUP.md)** | Dedicated server installation, UDP port forwarding, Pterodactyl setup, LuckPerms permissions, and Velocity proxy configuration |
| **[ARCHITECTURE.md](ARCHITECTURE.md)** | Rust workspace + Java 25 Panama FFM architecture (zero JNI, zero Mixins) |
| **[PROTOCOL.md](PROTOCOL.md)** | Binary UDP packet format, replay window, and AEAD encryption specification |
| **[ROADMAP.md](ROADMAP.md)** | Planned milestones and future enhancements |
| **[RUST_MIGRATION.md](RUST_MIGRATION.md)** | Notes on logic migrated from Java to Rust |

## Running the Test Suite

```powershell
# Rust workspace lint + unit/integration tests
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Release native libraries (full client + minimal SFU-only server)
cargo build --release -p atom-ffi
cargo build --release -p atom-ffi --no-default-features --features sfu

# Java 25 common module + end-to-end smoke test
javac --release 25 -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac --release 25 -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/release/atom_ffi.dll
```
