<div align="center">

<img src="mod/fabric/src/main/resources/assets/atom/icon.png" alt="Логотип Atom" width="96" height="96" />

# Atom

### 3D Проксіміті-голосовий чат і живі веб-камери над головою для Minecraft

**Спілкуйтеся з кришталево чистим 3D-звуком і живими веб-камерами над головами гравців на Fabric, NeoForge, Paper/Purpur та Velocity (Minecraft 26.2–26.4.x) — без зайвих голосових модів.**

Безкоштовний open-source рушій на Rust + Java 25 із бінауральним 3D HRTF, інтеграцією **Sound Physics Remastered**, ШІ-шумозаглушенням **RNNoise** та прямою сумісністю з **Simple Voice Chat 2.6.x** і **Plasmo Voice v2**.

[![Останній реліз](https://img.shields.io/github/v/release/AnarchByte0/Atom?style=for-the-badge&color=blue&cacheSeconds=300)](https://github.com/AnarchByte0/Atom/releases/latest)
[![Minecraft](https://img.shields.io/badge/Minecraft-26.2%E2%80%9326.4.x-62B47A?style=for-the-badge)](#завантаження-та-встановлення)
[![Завантажувачі](https://img.shields.io/badge/Loaders-Fabric%20%7C%20NeoForge-lightgrey?style=for-the-badge)](#завантаження-та-встановлення)
[![Платформи](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey?style=for-the-badge)](#завантаження-та-встановлення)
[![Ліцензія: MIT / Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-green?style=for-the-badge)](#ліцензія)
<br>
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/anarchbyte)
[![Buy Me A Coffee](https://img.shields.io/badge/Buy%20Me%20A%20Coffee-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/anarchbyte)

[Завантаження](#завантаження-та-встановлення) • [Як користуватися](#як-користуватися) • [Чому обирають Atom](#чому-обирають-atom) • [Платформи та протоколи](#платформи-та-протоколи) • [Налаштування](#налаштування-та-діагностика) • [FAQ](#faq) • [Для розробників](#для-розробників)

[English](README.md) • **Українська**

</div>

---

## Завантаження та встановлення

Не потрібно нічого компілювати чи окремо встановлювати бібліотеки. Завантажте готовий JAR зі сторінки **[Modrinth](https://modrinth.com/project/atom-pro)** або **[GitHub Releases](https://github.com/AnarchByte0/Atom/releases/latest)**.

### Для гравців (Fabric & NeoForge)
1. Завантажте **`atom-<version>+mc<mc>.jar`** для вашої версії Minecraft (`26.2`, `26.3`, `26.4` або `26.4.1`).
2. Покладіть **один універсальний JAR** у папку `mods/` — він працює **одночасно на Fabric і NeoForge**.
3. Запустіть Minecraft. При першому старті Atom автоматично завантажить нативний рушій Rust (`atom_core.dll` / `.so` / `.dylib`) і перевірить його **SHA-256 контрольну суму**.
4. Натисніть **`V`** у грі, щоб відкрити налаштування Atom, вибрати мікрофон/камеру — і можна спілкуватися.

### Для власників серверів (Fabric, NeoForge, Paper/Purpur, Velocity)
1. Завантажте єдиний універсальний **`atom-<version>+mc<mc>-server.jar`**.
2. Покладіть його в **`mods/`** (Fabric / NeoForge) або **`plugins/`** (Paper / Purpur / Spigot / Bukkit / Folia / Velocity).
3. Відкрийте **UDP-порт `24455`** (або вкажіть виділений порт хостингу у `config/atom-server.properties`).
4. Перезапустіть сервер і за потреби налаштуйте ліміти, дистанції чи права у `config/atom-server.properties`.

Повна інструкція є в **[Гайді налаштування сервера](docs/SERVER_SETUP.md)** (Firewall, Pterodactyl, LuckPerms, Velocity та приклади аддонів `atom-api`).

---

## Як користуватися

### Клавіші за замовчуванням
Усі клавіші можна змінити в меню Atom (**`V`** → Загальні → **Клавіші...**), включно з **комбінаціями з 1–3 клавіш** (наприклад, `Ctrl + Mouse 5`) та кнопками миші.

| Дія | Клавіша |
| :--- | :--- |
| **Відкрити меню Atom** | `V` |
| **Вимкнути / увімкнути мікрофон** | `M` |
| **Вимкнути / увімкнути весь звук (Deafen)** | `H` |
| **Камера ON / OFF** | `N` |
| **Рація (Push-to-Talk)** | `Caps Lock` |
| **Шепіт** | `Left Alt` |

### Групи та шепіт
* Створюйте або приєднуйтесь до **Normal**, **Open** чи **Isolated** голосових груп (з паролем або без).
* **Міні-HUD учасників групи** в реальному часі показує, хто у вашій групі та хто зараз говорить.
* Використовуйте кнопку **Invite** у вкладці груп або команду `/atom invite <player>`.
* Утримуйте **`Left Alt`** для шепоту на малій дистанції або регулюйте гучність/мут кожного гравця у вкладці **Гравці**.

### Живі веб-камери над головою *(на серверах Atom)*
* Натисніть **`N`**, щоб увімкнути або вимкнути вашу камеру над головою персонажа.
* Зображення плавно зменшується та зникає з відстанню, автоматично підбирає якість і стає на паузу, коли на вас ніхто не дивиться.
* Будь-яку чужу камеру можна сховати окремо у вкладці **Гравці**.

### Швидкий перехід з SVC / Plasmo Voice
Уже граєте на сервері з **Simple Voice Chat**? Atom підключається напряму до **SVC 2.6.x** без встановлення додаткових модів і має **імпорт налаштувань в 1 клік** із Simple Voice Chat або Plasmo Voice.

### Команди адміністратора *(потрібен OP / `atom.admin`)*
* `/atom status` — порт SFU, кількість гравців, активні групи, зони та ліміти трафіку.
* `/atom reload` — перезавантажити `atom-server.properties` без рестарту.
* `/atom mute <player>` / `/atom unmute <player>` — серверний мут/розмут гравця.
* `/atom invite <player>` — запросити гравця у вашу поточну групу.
* `/atom zone add <name> <radius>` / `remove` / `list` — зони підвищеної чутності (сцени, івенти).

---

## Чому обирають Atom

* **Повноцінний бінауральний 3D HRTF-звук:** чуйте друзів з точного напрямку (ліво/право, спереду/ззаду, зверху/знизу) з дробовою ITD/ILD інтерполяцією, ефектом тіні голови, поглинанням повітря та стерео-реверберацією печер.
* **Інтеграція з Sound Physics Remastered:** автоматично підхоплює приглушення крізь стіни, відбиття печер і природне загасання гучності з відстанню.
* **ШІ-шумозаглушення, AGC і Soft Limiter:** вбудований **RNNoise**, автоматичне підсилення мікрофона (**AGC**), м'який лімітер (без хрипів навіть коли говорять 10+ людей) і розумний VAD, який ігнорує клавіатуру та стуки. Доступні режими **Auto AI**, **Threshold** та **Push-to-Talk**.
* **Живі камери та мультитрековий запис WAV:** адаптивне відео над головами на серверах Atom і вбудований запис **окремої WAV-доріжки на кожного гравця** (з урахуванням серверного права `allowRecording`).
* **Мінімалістичне меню Dark Stone та 46 мов:** 6 зрозумілих вкладок, налаштування яскравості підсвітки біля хотбару та охайні індикатори стану.
* **Наскрізне шифрування та легкий JAR:** `ChaCha20-Poly1305` на серверах Atom і `AES-128-GCM` на SVC/Plasmo. Один файл (~0.4 МБ) для Fabric і NeoForge на Java 25 **Panama FFM** (без JNI і без Mixin).

### Порівняння Atom з іншими голосовими модами

| Можливість | Atom | Simple Voice Chat / Plasmo Voice |
| :--- | :--- | :--- |
| **Ціна та ліцензія** | **Безкоштовний, Open-Source** (MIT / Apache-2.0) | Безкоштовний, Open-Source |
| **3D-просторовий звук** | **Бінауральний HRTF + Stereo Reverb + SPR** | Стандартне 3D-панорамування |
| **Живі веб-камери над головою** | **Вбудовано** (на серверах Atom) | Немає |
| **Єдиний клієнтський JAR** | **Fabric + NeoForge в одному JAR** | Окремі файли |
| **Універсальний серверний JAR** | **Fabric + NeoForge + Paper + Velocity** | Окремі файли |
| **Сумісність із SVC 2.6.x** | **Вбудований клієнт** | Нативно |

---

## Платформи та протоколи

| Категорія | Підтримується |
| :--- | :--- |
| **Версії Minecraft** | `26.2`, `26.3`, `26.4`, `26.4.1` (Java 25) |
| **Клієнтські лоадери** | **Fabric**, **NeoForge** *(єдиний універсальний JAR)* |
| **Серверні платформи** | **Fabric Server**, **NeoForge Server**, **Paper / Purpur / Spigot / Bukkit / Folia**, **Velocity Proxy** *(єдиний універсальний JAR)* |
| **Протоколи** | **Atom UDP (`ChaCha20-Poly1305`)**, **Simple Voice Chat 2.6.x (`AES-128-GCM`)**, **Plasmo Voice v2** *(експериментально)* |
| **Аудіорушій** | Rust `cpal` + pure-Rust RFC 6716 **Opus**, **RNNoise**, **AGC**, **Binaural HRTF**, **Soft Limiter**, **WAV-рекордер** |
| **Відеорушій** | **OpenH264** / **CompactYUV** із динамічним simulcast (`LOW` / `MID`), захоплення `nokhwa` |
| **ОС** | **Windows** (`x86_64`, `aarch64`), **Linux** (`x86_64`, `aarch64`, glibc & musl, `riscv64`), **macOS** (`aarch64`, `x86_64`) |

---

## Налаштування та діагностика

### Файли конфігурації
* **Клієнт:** `config/atom.properties` — пристрої, режим активації, гучність, HUD, клавіші, гучність по гравцях, мути та приховані камери.
* **Сервер:** `config/atom-server.properties` — UDP-порт, `bindAddress`, `maxVoiceDistance`, `whisperDistance`, `requireVoiceMod`, `allowVideo`, `maxPlayerBitrateKbps`, `maxServerBitrateMbps`, `keyRotationMinutes`.

### Поширені поради

| Проблема | Рішення |
| :--- | :--- |
| **Мікрофон із власним шумодавом (NVIDIA Broadcast / Krisp) глушиться** | Перемкніть режим активації на **Threshold** або знизьте поріг у **`V`** → Звук. |
| **Є підключення в чаті, але голосу немає** | Перевірте, чи відкрито **UDP-порт `24455`** (або ваш порт) на сервері/панелі Pterodactyl. |
| **Не вмикається камера** | Живі веб-камери працюють лише на **серверах Atom** з `allowVideo=true`. |
| **Нативний рушій офлайн** | Перевірте доступ до GitHub Releases або покладіть потрібний бінарник `atom_core` у папку кешу Atom. |

---

## FAQ

**Чи можна зайти з Atom на сервер із Simple Voice Chat?**
Так. Atom підключається напряму до серверів **Simple Voice Chat 2.6.x** (з групами, шепотом і Sound Physics Remastered) без встановлення SVC на клієнт.

**Чи дійсно Atom безкоштовний та відкритий?**
Так, подвійна ліцензія **MIT OR Apache-2.0**.

**Чи працює Atom із Sound Physics Remastered?**
Так. Якщо встановлено **Sound Physics Remastered**, приглушення крізь стіни, відбиття печер і крива загасання автоматично передаються у 3D-мікшер Atom.

**Чи передається камера або мікрофон без моєї згоди?**
Ні. Захоплення працює лише коли ви самі його вмикаєте, а трафік шифрується (`ChaCha20-Poly1305` / `AES-128-GCM`).

**Де залишити баг-репорт?**
Знайдіть рядки з `[Atom]` у `logs/latest.log` і [відкрийте issue на GitHub](https://github.com/AnarchByte0/Atom/issues/new/choose).

---

## Для розробників

<details>
<summary><b>Збірка з вихідного коду, тести та архітектура</b></summary>

* **Rust** (Edition 2024) + Cargo
* **Java 25** JDK (Panama FFM — `--enable-native-access=ALL-UNNAMED`)

```powershell
# Rust workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p atom-ffi

# Java 25 common module + smoke test
javac -d mod/build/classes/main (Get-ChildItem -Recurse -Filter *.java mod/common/src/main/java).FullName
javac -cp mod/build/classes/main -d mod/build/classes/test mod/common/src/test/java/dev/atom/voice/AtomSmokeTest.java
java --enable-native-access=ALL-UNNAMED -cp "mod/build/classes/main;mod/build/classes/test" dev.atom.voice.AtomSmokeTest target/release/atom_ffi.dll
```

* [Архітектура та Roadmap](docs/ARCHITECTURE.md)
* [Специфікація бінарного UDP-протоколу](docs/PROTOCOL.md)
* [Налаштування сервера та `atom-api`](docs/SERVER_SETUP.md)

</details>

---

## Ліцензія

Подвійна ліцензія **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** — **AnarchByte**.

<sub>Minecraft, Simple Voice Chat, Plasmo Voice та Sound Physics Remastered є торговими марками/проєктами їхніх відповідних власників. Atom є незалежним open-source проєктом.</sub>
