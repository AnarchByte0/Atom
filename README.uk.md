<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Логотип Atom" width="96" height="96" />

# Atom

### 3D Проксіміті-голосовий чат і живі веб-камери над головою для Minecraft

**Сучасний open-source голосовий і відеорушій для кришталево чистого 3D-звуку та живих веб-камер над головами гравців на Fabric, NeoForge, Paper/Purpur та Velocity — без Mixin і без зайвих голосових модів.**

Побудований на нативному ядрі **Rust** із бінауральним 3D HRTF, інтеграцією **Sound Physics Remastered**, ШІ-шумозаглушенням **RNNoise**, публічним серверним API для аддонів (**`AtomVoiceServerApi`**) та прямою сумісністю з **Simple Voice Chat** і **Plasmo Voice**.

[![Останній реліз](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-Modern-62B47A?style=for-the-badge)](#завантаження-та-встановлення)
[![Завантажувачі](https://img.shields.io/badge/Loaders-Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#завантаження-та-встановлення)
[![Платформи](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#завантаження-та-встановлення)
[![Ліцензія: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#ліцензія)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[Завантаження](#завантаження-та-встановлення) • [Як користуватися](#як-користуватися) • [Чому обирають Atom](#чому-обирають-atom) • [Платформи та протоколи](#платформи-та-протоколи) • [Налаштування](#налаштування-та-діагностика) • [FAQ](#faq) • [Для розробників](#для-розробників)

[English](README.md) • **Українська** • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## Про проєкт

Atom створений, щоб бути простим для гравців і максимально швидким для власників серверів. Замість важких JVM-бібліотек, Atom постачає компактний універсальний JAR і виносить усю реальну обробку звуку, мережу, шифрування та апаратне відео у легкий нативний рушій Rust через Panama FFM — без JNI, без Mixin і з меншим споживанням оперативної пам'яті на сервері, ніж традиційні голосові моди.

* **Один універсальний клієнтський JAR** для **Fabric** і **NeoForge** із повним паритетом UI, HUD і камер.
* **Один універсальний серверний JAR** для **Fabric**, **NeoForge**, **Paper / Purpur / Spigot / Bukkit / Folia** та **Velocity**.
* **Вбудована сумісність** на клієнті з існуючими серверами **Simple Voice Chat** та **Plasmo Voice**.

---

## Завантаження та встановлення

Не потрібно нічого компілювати чи окремо встановлювати бібліотеки. Завантажте актуальний JAR для вашої версії Minecraft зі сторінки **[Modrinth](https://modrinth.com/project/atom-pro)** або **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)**.

### Для гравців (Fabric & NeoForge)
1. Завантажте **`atom-<version>+mc<mc>.jar`** для вашої версії Minecraft.
2. Покладіть **один універсальний JAR** у папку `mods/` — він працює **одночасно на Fabric і NeoForge**.
3. Запустіть Minecraft. При першому старті Atom автоматично завантажить нативний рушій Rust (`atom_core.dll` / `.so` / `.dylib`) і перевірить його **SHA-256 контрольну суму**.
4. Натисніть **`V`** у грі, щоб відкрити налаштування Atom, вибрати мікрофон/камеру — і можна спілкуватися.

### Для власників серверів (Fabric, NeoForge, Paper/Purpur, Velocity)
1. Завантажте єдиний універсальний **`atom-<version>+mc<mc>-server.jar`**.
2. Покладіть його в **`mods/`** (Fabric / NeoForge) або **`plugins/`** (Paper / Purpur / Spigot / Bukkit / Folia / Velocity).
3. Відкрийте **UDP-порт `24455`** (або вкажіть виділений порт хостингу у `config/atom-server.properties`).
4. Перезапустіть сервер і за потреби налаштуйте ліміти, дистанції чи права у `config/atom-server.properties`.

Повна інструкція є в **[Гайді налаштування сервера](docs/SERVER_SETUP.md)**.

---

## Як користуватися

### Клавіші за замовчуванням
Усі клавіші можна змінити в меню Atom (**`V`** → Загальні → **Клавіші...**), включно з **комбінаціями з 1–3 клавіш** та кнопками миші.

| Дія | Клавіша |
| :--- | :--- |
| **Відкрити меню Atom** | `V` |
| **Вимкнути / увімкнути мікрофон** | `M` |
| **Вимкнути / увімкнути весь звук (Deafen)** | `H` |
| **Камера ON / OFF** | `N` |
| **Рація (Push-to-Talk)** | `Caps Lock` |
| **Шепіт** | `Left Alt` |

### Групи, шепіт і камери
* Створюйте або приєднуйтесь до **Normal**, **Open** чи **Isolated** голосових груп (з паролем або без).
* **Міні-HUD учасників групи** в реальному часі показує, хто у вашій групі та хто зараз говорить.
* Утримуйте **`Left Alt`** для шепоту на малій дистанції або регулюйте гучність/мут кожного гравця у вкладці **Гравці**.
* Натисніть **`N`** на серверах Atom, щоб увімкнути живу веб-камеру над головою персонажа.

### Команди адміністратора *(потрібен OP / `atom.admin`)*
* `/atom status` — порт SFU, кількість гравців, активні групи, зони та ліміти трафіку.
* `/atom reload` — перезавантажити `atom-server.properties` без рестарту.
* `/atom mute <player>` / `/atom unmute <player>` — серверний мут/розмут гравця.
* `/atom invite <player>` — запросити гравця у вашу поточну групу.
* `/atom broadcast` — трансляція голосу на весь сервер *(право `atom.broadcast`)*.
* `/atom zone add <name> <radius>` / `remove` / `list` — зони підвищеної чутності (сцени, івенти).

---

## Чому обирають Atom

* **Повноцінний бінауральний 3D HRTF-звук:** точне позиціонування (ліво/право, спереду/ззаду, зверху/знизу), ефект тіні голови, поглинання повітря та стерео-реверберація печер.
* **Інтеграція з Sound Physics Remastered:** автоматично підхоплює приглушення крізь стіни та відбиття печер.
* **ШІ-шумозаглушення, AGC і Soft Limiter:** вбудований **RNNoise**, автоматичне підсилення мікрофона (**AGC**), м'який лімітер та розумний VAD (**Auto AI**, **Threshold**, **Push-to-Talk**).
* **Публічні API для аддонів (`AtomVoiceClientApi` і `AtomVoiceServerApi`):** кастомні категорії гучності, платівки/радіо/горни, Discord-мости, події мовлення та анімації аватарів.
* **Апаратне GPU-прискорення відео:** без вбудованих пропрієтарних DLL — автоматично використовує **NVIDIA NVENC (H.264 і AV1)**, **AMD AMF**, **Intel QSV**, **Linux VA-API** та **macOS VideoToolbox**.
* **Наскрізне шифрування та мінімальна RAM:** апаратний **`AES-128-GCM`** із fallback на **`ChaCha20-Poly1305`**. Серверний JAR — **167 KB** (+ легкий **628 KB** SFU-only модуль `atom_server_core` з обмеженим Tokio-рантаймом — **менше RAM, ніж Simple Voice Chat і Plasmo Voice**).

### Реальні бенчмарки (Виділений Fabric-сервер + RTX 5070)

| Показник | Atom | Simple Voice Chat | Plasmo Voice |
| :--- | :--- | :--- | :--- |
| **Пік RAM сервера (холодний запуск)** | **`844.3 MB`** *(найменше)* | `865.0 MB` | `959.8 MB` |
| **Розмір серверного модуля** | **`167 KB` JAR + `628 KB` SFU** | `5.43 MB` | `13.73 MB` |
| **SIMD 3D-мікшер (30 / 100 спікерів, 20 ms)** | **`3.00 µs` / `9.91 µs`** *(0.015% / 0.05%)* | — | — |
| **ШІ-шумодав RNNoise (20 ms @ 48 kHz)** | **`34.26 µs`** *(0.171% бюджету)* | — | — |
| **SFU `SpatialHashGrid` (50 → 1 000 гравців)** | **`0.672 µs` → `0.809 µs`** *(O(1))* | — | — |
| **Шифрування (`AES-128-GCM` / `ChaCha20`)** | **`0.277 µs` / `2.421 µs`** | `0.209 µs` | — |
| **Затримка Panama FFM** | **`9.4 ns / виклик`** *(106M/s)* | — | — |
| **NVENC 192×144 відеоенкодер (RTX 5070)** | **`0.173 ms`** *(steady)* | — | — |

---

## Ліцензія

Подвійна ліцензія **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.

<sub>Minecraft, Simple Voice Chat, Plasmo Voice та Sound Physics Remastered є торговими марками/проєктами їхніх відповідних власників. Atom є незалежним open-source проєктом.</sub>
