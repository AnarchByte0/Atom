<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom

### 适用于 Minecraft 的 3D 近距离语音聊天与实时头顶摄像头

**面向 Fabric、NeoForge、Paper/Purpur 与 Velocity 的现代开源语音与视频引擎 — 零 Mixin、无需额外语音模组，即可享受清晰的双耳 3D 空间音频与实时头顶摄像头。**

基于原生 **Rust** 引擎打造，内置双耳 3D HRTF、**Sound Physics Remastered** 联动、**RNNoise** AI 降噪、公开服务端插件 API（**`AtomVoiceServerApi`**），并直接兼容 **Simple Voice Chat** 与 **Plasmo Voice**。

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#下载与安装)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#许可证)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[English](README.md) • [Українська](README.uk.md) • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • **中文**

</div>

---

## 下载与安装

1. **玩家（Fabric 与 NeoForge）：** 从 **[Modrinth](https://modrinth.com/project/atom-pro)** 或 **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)** 下载 `atom-<version>+mc<mc>.jar` 并放入 `mods/`。首次启动时会自动下载原生 Rust 引擎并校验 **SHA-256**。
2. **服务器（Fabric、NeoForge、Paper/Purpur、Velocity）：** 将通用服务端 JAR `atom-<version>+mc<mc>-server.jar`（`167 KB`）放入 `mods/` 或 `plugins/`，并开放 **UDP 端口 `24455`**。

---

## 默认按键

| 操作 | 按键 |
| :--- | :--- |
| **打开 Atom 设置** | `V` |
| **静音 / 取消静音麦克风** | `M` |
| **关闭 / 开启全部声音** | `H` |
| **摄像头开关** | `N` |
| **按键说话 (PTT)** | `Caps Lock` |
| **低语模式** | `Left Alt` |

---

## 亮点与实测基准测试（Fabric 服务端 + RTX 5070）

* **内置 56 种语言**、Dark Stone 界面，Fabric 与 NeoForge 功能全面对齐。
* **公开 API：** 提供 `AtomVoiceClientApi` 与 `AtomVoiceServerApi`，方便接入自定义唱片、电台、Discord 桥接与动画模组。
* **零捆绑闭源 DLL 的 GPU 硬件加速：** NVIDIA NVENC（H.264/AV1）、AMD AMF、Intel QSV、Linux VA-API 与 macOS VideoToolbox。
* **超轻量 SFU 服务端：** `167 KB` 服务端 JAR + `628 KB` `atom_server_core` 模块 — **内存占用低于 Simple Voice Chat 与 Plasmo Voice**。

| 指标 | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **服务端峰值内存** | **`844.3 MB`** *（最低）* | `865.0 MB` | `959.8 MB` |
| **服务端体积** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **SIMD 3D 混音（30 / 100 人，20 ms）** | **`3.00 µs` / `9.91 µs`** | — | — |
| **RNNoise AI 降噪（20 ms @ 48 kHz）** | **`34.26 µs`** *（0.171%）* | — | — |
| **SFU `SpatialHashGrid`（50 → 1,000 玩家）** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **数据包加密（`AES-128-GCM` / `ChaCha20`）** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Panama FFM 调用延迟** | **`9.4 ns / 次`** | — | — |
| **NVENC 192×144 编码（RTX 5070）** | **`0.173 ms`** *（稳态）* | — | — |

---

## 许可证

采用 **[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)** 双重许可 — **AnarchByte**。
