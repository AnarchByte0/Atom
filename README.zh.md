<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Atom logo" width="96" height="96" />

# Atom Voice & Video

### 适用于 Minecraft 的 3D 近距离语音聊天与实时头顶摄像头

**清晰的双耳 3D 空间语音与实时头顶摄像头 — 轻量、隐私、免费开源。**

[![Latest Release](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Loaders](https://img.shields.io/badge/Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#快速安装)
[![Platform](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#快速安装)
[![License](https://img.shields.io/badge/MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#许可证)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[English](README.md) • [Українська](README.uk.md) • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • **中文**

</div>

---

## 核心特性

* **真实 3D 双耳空间音频** — 精准辨别左右、前后、上下方向，支持洞穴混响与 **Sound Physics Remastered** 联动。
* **实时头顶摄像头** — 随距离平滑淡出，支持 GPU 硬件加速，无人观看时自动暂停。
* **AI 智能降噪** — 内置 **RNNoise**、自动增益 (**AGC**) 与软限幅器，过滤键盘敲击等杂音。
* **群组、低语与分轨录音** — 支持加密群组、`Left Alt` 低语以及按玩家保存独立 WAV 音轨。
* **简洁 Dark Stone 界面与 56 种语言** — 原生风格菜单、可定制 HUD 与组合键绑定。
* **单一 JAR 通用** — 客户端同时支持 Fabric 与 NeoForge；服务端同时支持 Fabric、NeoForge、Paper 与 Velocity。

## 快速安装

* **玩家：** 从 **[Modrinth](https://modrinth.com/plugin/atom-voice-video)** 或 **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)** 下载 `atom-<version>+mc<mc>.jar` 放入 `mods/`，启动游戏后按 **`V`** 打开设置。
* **服主：** 将 `atom-<version>+mc<mc>-server.jar` 放入 `mods/` 或 `plugins/`，并开放 **UDP 端口 `24455`**。

## 默认按键

| 操作 | 按键 |
| :--- | :--- |
| **打开设置** | `V` |
| **麦克风开关** | `M` |
| **全部声音开关** | `H` |
| **摄像头开关** | `N` |
| **按键说话** | `Caps Lock` |
| **低语** | `Left Alt` |

## 性能表现

| 指标 | Atom |
| :--- | :--- |
| **服务端峰值内存** | **`844 MB`** |
| **服务端体积** | **`167 KB` JAR + `628 KB` SFU** |
| **3D 混音（30 人，20 ms）** | **`3.0 µs`** |
| **RNNoise AI 降噪（20 ms）** | **`34.3 µs`** |
| **GPU 视频编码（192×144，RTX 5070）** | **`0.17 ms`** |

## 许可证

采用 **[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)** 双重许可 — **AnarchByte**。
