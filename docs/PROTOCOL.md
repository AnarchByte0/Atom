# Atom — Binary UDP Protocol Specification (`atom-protocol`)

> **Protocol version:** `1` (`0x01`)  
> **Byte order:** Network Byte Order (**Big-Endian**)  
> **Maximum UDP payload:** `1200` bytes (safely below typical 1280/1500 MTU)

This document specifies the binary wire protocol used for audio, video, and control traffic between an Atom client and `atom-sfu`.

---

## 1. Handshake & Key Exchange (0-RTT)

Because players are already connected to the Minecraft server over an encrypted TCP channel, Atom avoids SDP, ICE/STUN/TURN, and separate DTLS/Noise handshakes.

### Session Establishment Flow

1. **`ClientHello` (MC TCP):** Client sends its protocol version and `codec_caps` bitmask (supported ciphers, `H.264` HW/SW encode/decode, `AV1` HW encode, `AV1` HW/`dav1d` decode). `H.265/HEVC` is intentionally omitted.
2. **`ServerSessionInit` (MC TCP):** Server generates CSPRNG keys and returns:
   - `udp_host`, `udp_port` (embedded or standalone SFU address),
   - `session_id` / `sender_id` (`u16` unique within the SFU instance),
   - `media_key` (32 bytes — sender's media encryption key),
   - `control_key` (32 bytes — key for `Client ↔ SFU` control packets),
   - `cipher_id` (negotiated AEAD suite),
   - `key_epoch` (`u8` for seamless key rotation).
3. **Peer Key Distribution (MC TCP):** When player `A` joins player `B`'s session range, the server sends `(sender_id = A, media_key_A, key_epoch)` to `B` over encrypted TCP.
4. **NAT Binding (UDP):** Client transmits a short `KeepAlive` or media packet so the SFU records its external `(IP, port)`. Media begins immediately with **0-RTT**.

### Key Rotation
- Keys rotate periodically (configurable via `keyRotationMinutes`) or on reconnect.
- During rotation, both `epoch` and `epoch - 1` are accepted briefly so audio/video never drops.

---

## 2. Cryptographic Model (WireGuard + SFrame Style)

### Zero Re-Encryption on the SFU
- Every media packet (audio/video) is encrypted with the **sender's `media_key`**.
- The SFU inspects only the **unencrypted 12-byte header** (sender, stream type, spatial/temporal layer, keyframe flag) and forwards the **exact encrypted buffer** to viewers.
- This reduces SFU CPU usage by **5–10×** compared to terminating TLS/DTLS-SRTP per viewer.

### Cipher Suites & AAD
- Supported AEAD suites:
  - **`AES-128-GCM`** — preferred on CPUs with hardware AES-NI / ARMv8 Crypto (`0.277 µs` per 80 B packet).
  - **`ChaCha20-Poly1305`** — portable fallback when hardware AES is unavailable.
- **12-byte AEAD Nonce:** `[key_epoch (1B) | direction (1B) | sender_id (2B) | explicit_nonce (8B)]`.
- **AAD (Associated Data):** All **12 bytes of the plaintext header** are authenticated as AAD. Modifying `sender_id`, `seq`, `spatial_layer`, or `flags` in transit fails tag verification immediately.

### Replay Protection
- Receivers maintain a **64-bit sliding replay window** per `(sender_id, stream_type)`:
  - `seq > max_seq`: accept and advance window.
  - `max_seq - seq >= 64`: drop as too old.
  - bit already set: drop as duplicate.

---

## 3. Binary Packet Format

### 3.1. Media Packet Layout

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|Version|PktType|     Flags     |           Sender ID           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                      Sequence Number (seq)                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                          Media Meta                           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Explicit Nonce (high 32)                  |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Explicit Nonce (low 32)                   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Encrypted Payload (...)                   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                       Auth Tag (16 bytes)                     |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

| Field | Size | Description |
| --- | --- | --- |
| `Version` | 4 bits | Protocol version (`0x1`) |
| `PktType` | 4 bits | Packet type (see table below) |
| `Flags` | 1 byte | Bit flags (`0x01` = DRED present, `0x02` = Marker/last fragment, `0x04` = KeyEpoch parity) |
| `Sender ID` | 2 bytes | `u16` sender identifier within the SFU |
| `seq` | 4 bytes | `u32` monotonic sequence number for replay window & loss tracking |
| `Media Meta` | 4 bytes | Plaintext routing metadata (section 3.2) |
| `Explicit Nonce` | 8 bytes | Monotonic counter used to build the 12-byte AEAD nonce |
| `Encrypted Payload` | variable | Ciphertext (up to ~1164 B to stay within 1200 B UDP) |
| `Auth Tag` | 16 bytes | GCM / Poly1305 authentication tag |

**Per-packet overhead (excluding IP/UDP):** `12 (hdr) + 8 (nonce) + 16 (tag) = 36 bytes`.

### Packet Types (`PktType`)

| Code | Name | Direction | Key | Description |
| --- | --- | --- | --- | --- |
| `0x0` | `KeepAlive` | `C → S` | `control_key` | NAT keepalive & RTT measurement |
| `0x1` | `Audio` | `C → S → C` | `media_key` | Single Opus voice frame |
| `0x2` | `Video` | `C → S → C` | `media_key` | Video frame or fragment |
| `0x3` | `Coalesced` | `S → C` | Nested `media_key` | Bundles multiple encrypted audio frames into one UDP packet |
| `0x4` | `Feedback` | `C → S` | `control_key` | Loss, jitter, and delay statistics for congestion control |
| `0x5` | `VisibilityUpdate` | `C → S` | `control_key` | Visible players, `screen_px`, and `occlusion` |
| `0x6` | `StreamControl` | `S ↔ C` | `control_key` | `PAUSE_VIDEO`, `RESUME_VIDEO`, `PLI`, `SET_TARGET_BITRATE`, `SET_CODEC` |

---

### 3.2. `Media Meta` Layout (4 bytes)

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|ST |Codec|SL |TL |K|  FrameID (8)  | FragIdx(6)|  FragCnt(6)   |  <- Video
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|ST |Codec| Mode  |R|          Timestamp Delta (20)             |  <- Audio
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`ST` (2 bits, `stream_type`):** `0` = Audio, `1` = Video (Head), `2` = Video (World Screen), `3` = Reserved.
- **`Codec` (3 bits):** Audio `0` = Opus; Video `0` = `H.264`, `1` = `AV1`.
- **Video fields:** `SL` (`0` = `LOW` 128×96, `1` = `MID` 192×144, `2` = `HIGH` 384×288, `3` = `SCREEN`), `TL` (`0` = 7.5 FPS, `1` = 15 FPS, `2` = 30 FPS), `K` (`1` = keyframe), `FrameID` (8-bit wrap), `FragIdx` / `FragCnt` (up to 63 fragments).
- **Audio fields:** `Mode` (`0` = Whisper, `1` = Normal, `2` = Shout, `3` = Group/Party), `R` (reserved), `Timestamp Delta` (20 bits).

---

### 3.3. `Coalesced` Packet Format

To avoid sending 1,000+ PPS when 20+ players speak simultaneously, the SFU concatenates already-encrypted audio packets inside a single UDP datagram (≤ 1200 B):

```text
[Outer Header (4B): Version(4b) | PktType=0x3(4b) | Flags(1B) | Count(1B) | Reserved(1B)]
  ├── [EntryLen (2B)] [Original Sender Audio Packet #1 (Header + Nonce + Ciphertext + Tag)]
  ├── [EntryLen (2B)] [Original Sender Audio Packet #2 (Header + Nonce + Ciphertext + Tag)]
  └── ...
```

---

## 4. Control Plane Packets (UDP)

All control packets are encrypted with the per-client symmetric `control_key`.

### 4.1. `Feedback` (`PktType = 0x4`)
```text
[rtt_est_ms (u16)] [loss_permille (u16)] [jitter_us (u16)] [delay_gradient_us (i16)] [rx_budget_kbps (u16)]
```

### 4.2. `VisibilityUpdate` (`PktType = 0x5`)
```text
[entry_count (u8)]
  └── repeat entry_count: [player_id (u16)] [screen_px (u16)] [occlusion (u8)] [flags (u8)]
```
- `screen_px = 0` indicates the player is off-screen, behind a wall, or hidden by the viewer.
- `flags`: bit `0` = `hidden_by_user`, bit `1` = `world_screen`.

### 4.3. `StreamControl` (`PktType = 0x6`)
```text
[opcode (u8)] [target_player_id (u16)] [param (u32)]
```

| Opcode | Name | Direction | `param` | Action |
| --- | --- | --- | --- | --- |
| `0x01` | `PAUSE_VIDEO` | `S → C` | `0` | Stop video encoder (0 bytes/s idle) |
| `0x02` | `RESUME_VIDEO` | `S → C` | `layer_mask` | Resume requested spatial layers + emit keyframe |
| `0x03` | `REQUEST_KEYFRAME` | `S ↔ C` | `spatial_layer` | Request new keyframe (PLI) |
| `0x04` | `SET_TARGET_BITRATE` | `S → C` | `kbps` | Adjust encoder target bitrate |
| `0x05` | `SET_CODEC` | `S → C` | `codec_id` | Switch video codec (`0` = `H.264`, `1` = `AV1`) |
