<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Логотип Atom" width="96" height="96" />

# Atom Voice & Video

### 3D Проксіміті-голосовий чат і живі веб-камери над головою для Minecraft

**Кришталево чистий 3D-голос і живі веб-камери прямо над головами гравців — швидко, приватно та безкоштовно.**

[![Останній реліз](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Loaders](https://img.shields.io/badge/Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#швидке-встановлення)
[![Platform](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#швидке-встановлення)
[![Ліцензія](https://img.shields.io/badge/MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#ліцензія)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[Що всередині](#що-всередині) • [Швидке встановлення](#швидке-встановлення) • [Керування](#керування) • [Продуктивність](#продуктивність) • [FAQ](#faq)

[English](README.md) • **Українська** • [Deutsch](README.de.md) • [Español](README.es.md) • [Français](README.fr.md) • [Polski](README.pl.md) • [中文](README.zh.md)

</div>

---

## Що всередині

* **Справжній 3D бінауральний звук** — чуй друзів із точного напрямку (ліво/право, спереду/ззаду, зверху/знизу) з природним загасанням, реверберацією печер та підтримкою **Sound Physics Remastered**.
* **Живі веб-камери над головою** — показуй камеру над своїм персонажем на серверах Atom із плавним зникненням на відстані, апаратним GPU-прискоренням і автопаузою.
* **ШІ-шумозаглушення** — вбудований **RNNoise**, автоматичне підсилення (**AGC**) і м'який лімітер тримають голос чистим, прибираючи клавіатуру й сторонні шуми.
* **Групи, шепіт і запис** — створюй звичайні, відкриті або ізольовані групи (з паролем), шепочи на `Left Alt`, регулюй кожного гравця окремо та записуй окремі WAV-доріжки.
* **Чистий інтерфейс Dark Stone і 56 мов** — охайне меню в стилі Minecraft із гнучким HUD, підсвіткою хотбару та комбінаціями клавіш.
* **Один JAR для всього** — єдиний клієнтський файл для **Fabric** і **NeoForge**, та єдиний серверний файл для **Fabric**, **NeoForge**, **Paper/Purpur** і **Velocity**.

---

## Швидке встановлення

Завантажуй актуальний реліз на **[Modrinth](https://modrinth.com/plugin/atom-voice-video)** або **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)**.

### Для гравців
1. Поклади `atom-<version>+mc<mc>.jar` у папку `mods/` *(працює і на Fabric, і на NeoForge)*.
2. Запусти Minecraft — Atom сам завантажить легкий нативний рушій Rust і перевірить **SHA-256**.
3. Натисни **`V`** у грі, щоб обрати мікрофон, камеру та вигляд HUD.

### Для власників серверів
1. Поклади `atom-<version>+mc<mc>-server.jar` у `mods/` *(Fabric / NeoForge)* або `plugins/` *(Paper / Purpur / Velocity)*.
2. Відкрий **UDP-порт `24455`** (або вкажи свій порт у `config/atom-server.properties`).
3. Перезапусти сервер. Повний гайд — **[docs/SERVER_SETUP.md](docs/SERVER_SETUP.md)**.

---

## Керування

| Дія | Клавіша |
| :--- | :--- |
| **Відкрити меню Atom** | `V` |
| **Мікрофон ON / OFF** | `M` |
| **Весь звук ON / OFF** | `H` |
| **Камера ON / OFF** | `N` |
| **Push-to-Talk** | `Caps Lock` |
| **Шепіт** | `Left Alt` |

---

## Продуктивність

Нативне ядро на **Rust** через Panama FFM — без JNI, без Mixins, із наскрізним шифруванням (`AES-128-GCM` / `ChaCha20-Poly1305`).

| Показник | Atom |
| :--- | :--- |
| **Пік RAM сервера** | **`844 MB`** |
| **Розмір сервера** | **`167 KB` JAR + `628 KB` SFU** |
| **3D-мікшер (30 спікерів, 20 ms)** | **`3.0 µs`** *(0.015%)* |
| **ШІ-шумодав RNNoise (20 ms)** | **`34.3 µs`** *(0.17%)* |
| **GPU-енкодер (192×144, RTX 5070)** | **`0.17 ms`** *(steady)* |
| **Виклик FFM** | **`9.4 ns`** *(106M/s)* |

---

## FAQ

**Чи можна підключатися до вже існуючих голосових серверів?**
Так — Atom має вбудовану клієнтську сумісність із популярними серверами проксіміті-чату та імпорт налаштувань в 1 клік.

**Чи безпечно це для приватності?**
Так — мікрофон і камера працюють лише коли ти сам їх вмикаєш, а весь трафік зашифровано.

**Де подивитися API для аддонів?**
Доступні публічні **`AtomVoiceClientApi`** та **`AtomVoiceServerApi`** (категорії гучності, радіо/платівки, події мовлення).

---

## Ліцензія

Подвійна ліцензія **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.
