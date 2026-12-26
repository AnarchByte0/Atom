# Atom — Архітектура медіа-двигуна (Voice + Video для Minecraft)

> **Статус:** Проєктна специфікація (v0.1)  
> **Цільова платформа:** Сучасний Minecraft (Java 21+, Vulkan-бекенд, без legacy OpenGL та JNI)  
> **Ключовий принцип:** Максимальна ефективність по трафіку, CPU та затримці завдяки власному Rust-ядру, SFrame/WireGuard-стилю шифрування та spatial SFU.

---

## 1. Огляд та цілі проєкту

**Atom** — це голосовий та відео-мод нового покоління для Minecraft, побудований за принципом **тонкий Java-мод + нативний Rust-двигун (`cdylib`)**.

### Чому відмовляємося від класичних технологій

| Від чого відмовляємося | Причина | Чим замінюємо в Atom |
| --- | --- | --- |
| **WebRTC (`libwebrtc`)** | Важкий (~30–50 МБ), багато legacy-коду (SDP, ICE/STUN/TURN, DTLS-SRTP, SCTP), високе навантаження на CPU | Власний мінімалістичний UDP-протокол (~2–5 МБ бінарник), 0-RTT старт через TCP Minecraft |
| **FFmpeg (для VoIP)** | Надлишкова обгортка навколо `libopus`, складніша крос-компіляція, LGPL/GPL-ризики при статичній лінковці | Прямі біндінги до `libopus` 1.5 (+ DRED) та гібридних кодеків `AV1` / `H.264` (`Vulkan Video` / `VideoToolbox` + `dav1d` / `openh264`) |
| **JNI** | Повільні переходи Java↔Native, багато boilerplate, вищий ризик крашу JVM | **Project Panama (`java.lang.foreign` / FFM API)** у Java 21+ із zero-copy `MemorySegment` |
| **OpenGL** | Гальмівне оновлення десятків текстур щокадру, ручна конвертація `YUV → RGB` на CPU | **Vulkan / Blaze3D** (async upload, апаратний `YCbCr`, bindless-текстури, перспектива `Vulkan Video`) |
| **QUIC для SFU fan-out** | TLS 1.3 змушує сервер розшифровувати й заново шифрувати кожен пакет під кожного отримувача (×N CPU) | Сирий UDP + **WireGuard/SFrame-модель**: один раз зашифровано відправником, zero-copy ретрансляція сервером |

---

## 2. Високорівнева архітектура

```mermaid
flowchart LR
    subgraph Client ["Клієнт Minecraft (Java 21+ / Vulkan)"]
        UI["UI / HUD / Settings / Keybinds"]
        Scene["Scene Scanner (погляд, screen_px, occlusion)"]
        Render["Vulkan / Blaze3D Renderer (Instanced Quads)"]
        FFM_C["Java FFM Bridge (MemorySegment)"]
    end

    subgraph EngineC ["Rust-двигун клієнта (cdylib)"]
        AudioC["atom-audio (cpal, nnnoiseless/DFN, Opus 1.5, HRTF)"]
        VideoC["atom-video (nokhwa, SIMD SAD, AV1 HW+dav1d / H.264)"]
        ProtoC["atom-protocol (AEAD, Replay Window, Coalescing)"]
        NetC["UDP Socket + Lock-Free Ring Buffers"]
    end

    subgraph Server ["Сервер Minecraft + SFU"]
        MC_S["Java MC Server (Handshake, ключі, ролі)"]
        SFU["atom-sfu (Zero-Copy Router, Culling, Anti-DDoS)"]
    end

    UI --> FFM_C
    Scene --> FFM_C
    FFM_C <-->|"C-ABI / rtrb"| EngineC
    VideoC -->|"Staging Buffer / YUV"| Render
    MC_S <-->|"Зашифрований TCP MC (0-RTT ключі)"| UI
    NetC <-->|"UDP (12B hdr + AEAD + Coalescing)"| SFU
    SFU -->|"Fan-out без перешифрування"| OtherClients["Інші клієнти"]
```

### Поділ відповідальності

- **Java (JAR-мод):**
  - Інтеграція з лоадером, UI, налаштування, бінди клавіш, індикатори та іконки над гравцями.
  - Збір ігрового контексту (позиція, напрямок камери, вимір, `screen_px` видимості, `occlusion`, `room_size`).
  - Безпечний handshake через зашифрований TCP-канал Minecraft (видача UDP-порту та ключів шифрування).
  - Рендеринг відео над головами / на внутрішньоігрових екранах через Vulkan / Blaze3D.
- **Rust (`cdylib`):**
  - Захоплення та відтворення звуку у real-time потоках без пауз JVM GC.
  - Шумодав (`DeepFilterNet`), ресемплінг (`rubato`), кодування/декодування (`libopus` 1.5 + DRED).
  - Просторова акустика (HRTF, Low-Pass occlusion через стіни, алгоритмічний Cave Reverb).
  - Захоплення вебкамери (`nokhwa`), аналіз руху (SIMD SAD), фон-блюр/кроп, кодування/декодування відео.
  - Шифрований UDP-транспорт, Jitter Buffer (`NetEQ-lite`), Congestion Control та серверна SFU-маршрутизація.

---

## 3. Структура репозиторію (Cargo workspace + Gradle)

```text
Atom/
├── docs/
│   ├── ARCHITECTURE.md      # Загальна архітектура, пайплайни та roadmap
│   └── PROTOCOL.md          # Специфікація бінарного UDP-протоколу та криптографії
├── Cargo.toml               # Rust workspace
├── crates/
│   ├── atom-protocol/       # Бінарні пакети, AEAD, replay window, packet coalescing
│   ├── atom-audio/          # cpal, nnnoiseless/DeepFilterNet, Opus 1.5 + DRED, rubato, NetEQ-lite, HRTF
│   ├── atom-video/          # nokhwa, AV1 (HW+dav1d) / H.264 (HW+openh264), Simulcast, SIMD SAD, A/V lip-sync
│   ├── atom-sfu/            # Zero-copy SFU-роутер, culling, Active Speaker, Token Bucket
│   ├── atom-compat/         # Clean-room адаптери Simple Voice Chat та Plasmo Voice v2
│   ├── atom-client/         # Чистий Rust UDP-клієнт (rtrb, шифрування, фрагментація)
│   └── atom-ffi/            # Тонкий panic-safe extern "C" ABI (AtomStatus, ABI version)
└── mod/                     # Gradle-проєкт (Java 21+ Minecraft мод)
    ├── src/main/java/       # FFM-біндінги, Vulkan/Blaze3D рендер, UI/HUD, Debug Telemetry
    └── src/main/resources/  # Шейдери (SPIR-V/GLSL), асети, метадані моду
```

### Призначення кожного крейту

- **`atom-protocol`** — єдина специфікація пакетів для клієнта та сервера (`no_alloc` у гарячому шляху): серіалізація заголовків, `ChaCha20-Poly1305` / `AES-128-GCM`, 64-бітне ковзне вікно проти replay-атак, агрегація аудіо-фреймів (Coalescing) і структури контрольних пакетів.
- **`atom-audio`** — повний аудіо-тракт:
  - Захоплення/відтворення: `cpal`.
  - Ресемплінг (44.1 kHz ↔ 48 kHz): `rubato`.
  - Шумодав (2 режими на вибір користувача): легкий **`nnnoiseless`** (RNNoise на чистому Rust, дефолт для слабких ПК, ~0% CPU) та Pro-режим **`DeepFilterNet`** (чистий Rust, ~10–20 мс затримки; краще прибирає клавіатуру й кулери).
  - Кодек: `libopus` 1.5 (`OPUS_APPLICATION_VOIP`, FEC, PLC, DTX, **DRED** для відновлення при 20–30% втрат).
  - Прийом: адаптивний Jitter Buffer (**NetEQ-lite**) із плавним time-stretching (WSOLA) без клацань.
  - Просторовість: бінауральний **HRTF**, **Low-Pass Filter** для occlusion через стіни, алгоритмічний **Cave Reverb** для печер/закритих кімнат.
- **`atom-video`** — повний відео-тракт:
  - Захоплення камери: `nokhwa` (Windows / Linux / macOS).
  - Кодування: збалансована пара **`AV1` + `H.264`** (без `H.265/HEVC`) — `AV1` тільки з апаратним енкодером + декодування через GPU або **`dav1d`**, `H.264` універсально (HW + **`openh264`** CPU fallback). Детально — у розділі 4 нижче.
  - Масштабування: Spatial Simulcast (`LOW` 128×96, `MID` 256×192, `HIGH` 384×288) + Temporal шари (7.5 / 15 / 30 FPS).
  - Препроцесинг: SIMD SAD аналіз руху для динамічного FPS, легкий фон-блюр або кругла маска по центру (краще стиснення обличчя).
  - Синхронізація: **A/V Lip-Sync** за спільним монотонним `timestamp_us`.
- **`atom-sfu`** — серверний рушій (може працювати як вбудована бібліотека в сервер Minecraft або як **окремий standalone-демон** для мереж Velocity / BungeeCord):
  - Zero-copy fan-out (читає лише 12-байтний заголовок, не розшифровує медіа-payload).
  - Screen-Space Culling, Active Speaker Boost, Top-N Speaker Culling.
  - Per-sender Token Bucket Anti-DDoS та швидкий drop пакетів із невідомим `sender_id` або невалідним тегом.
  - На Linux: батчева відправка через `sendmmsg` для мінімальної кількості `syscall`.
- **`atom-compat`** — clean-room адаптери сумісності (`TransportBackend`) для існуючих серверів на **Simple Voice Chat** (`SvcCompat`) та **Plasmo Voice v2** (`PlasmoCompat`). Увесь аудіо-тракт (`cpal`, шумодав, `Opus`, `NetEQ-lite`, 3D HRTF / Reverb) лишається спільним.
- **`atom-client`** — чистий Rust UDP-клієнт (без `unsafe`), який інкапсулює шифрування, replay window, фрагментацію/збірку відео та lock-free кільцеві буфери `rtrb`.
- **`atom-ffi`** — тонкий panic-safe `extern "C"` шар (`catch_unwind`, `AtomStatus`, `atom_abi_version`) для `java.lang.foreign`.

---

## 4. Стратегія відеокодеків (`AV1` + `H.264`, без `H.265`) та залежності

### Чому відмовляємося від `H.265 / HEVC`
- **Патенти та драйвери:** на Linux (Mesa / Fedora / Ubuntu) апаратний HEVC часто вимкнений із коробки через патентні обмеження; на Windows інколи потрібен окремий HEVC Video Extension.
- **Відсутність легкого не-GPL fallback:** `x265` поширюється під GPL і надто важкий для реального часу на слабких ПК.
- **Зайва складність:** пара **`AV1 + H.264`** повністю закриває 100% сценаріїв — від ноутбуків 2014 року до сучасних GPU.

### Асиметрична схема (0% перекодування на SFU)

| Кодек | Кодування (Encode) | Декодування (Decode) | Коли використовується |
| --- | --- | --- | --- |
| **`AV1`** | **Тільки GPU** (RTX 40+, RX 7000+, Intel Arc, Apple M3+) | GPU (`Vulkan Video` / `VideoToolbox`), або **`dav1d`** на CPU (для малих шарів `LOW`/`MID`) | За замовчуванням, коли відправник має HW AV1 і всі глядачі мають HW або `dav1d` (−35–45% трафіку vs H.264) |
| **`H.264`** | GPU (`Vulkan Video` / `VideoToolbox`), fallback — **`openh264`** (~2–4% CPU для 240p) | GPU, fallback — **`openh264`** | Універсальний базовий рівень для старіших ПК без HW AV1 |

- **Апаратні бекенди (0 КБ кодеків у JAR):**
  - **Windows / Linux:** `Vulkan Video` (`ash`) — єдиний кросплатформний API.
  - **macOS:** `VideoToolbox` (оскільки MoltenVK не має повної підтримки Vulkan Video).
- **Динамічний вибір кодека (`codec_caps` + `SET_CODEC`):**
  1. У `ClientHello` кожен клієнт передає свій `codec_caps` (підтримка HW encode та HW/SW decode).
  2. SFU рахує перетин `ENC(sender)` і `DEC(viewers)` для конкретної групи глядачів.
  3. За потреби SFU надсилає відправнику команду `SET_CODEC(H.264 | AV1)` (деталі — у [PROTOCOL.md](./PROTOCOL.md)). Сервер **ніколи не перекодує** потоки.

### Повний список залежностей (усе MIT / Apache-2.0 / BSD — без GPL)

| Крейт / Модуль | Залежності | Призначення |
| --- | --- | --- |
| **`atom-protocol`** | `chacha20poly1305` (або `ring` / `aws-lc-rs`), `zerocopy` / `bytes`, `getrandom` | AEAD (`ChaCha20-Poly1305` / `AES-128-GCM`), zero-alloc парсинг заголовків, CSPRNG |
| **`atom-audio`** | `cpal`, `libopus` 1.5 (`audiopus` / тонкі FFI з **DRED**), `rubato`, `nnnoiseless`, `df` (DeepFilterNet), `hrtf`, `rtrb` | Аудіо I/O, Opus 1.5 + DRED, ресемплінг, 2 режими шумодаву, бінауральний 3D-звук, lock-free буфери |
| **`atom-video`** | `nokhwa`, `ash` (+ `vk-video`, Win/Linux), `objc2` / `objc2-video-toolbox` (macOS), `dav1d`, `openh264` | Вебкамера, HW-кодеки (0 КБ у JAR), ультрашвидкий AV1 CPU-декодер (`dav1d`), універсальний H.264 fallback (`openh264`) |
| **`atom-sfu`** | `tokio`, `socket2`, `nix` / `libc` (Linux `sendmmsg`/`recvmmsg`), `rustc-hash` (`FxHashMap`), `tracing` | Високопродуктивний UDP-роутер, `SO_REUSEPORT`, batch syscall на Linux, метрики |
| **`atom-ffi`** | `rtrb`, `parking_lot`, `cbindgen` (у `build.rs` під `jextract`) | Тонкий `extern "C"` міст для Java FFM API |
| **`mod/` (Java 21+)** | Лише стандартний `java.lang.foreign` (FFM) + Vulkan / Blaze3D API Minecraft | Нуль зайвих Java-бібліотек |

---

## 5. Java FFM API + Vulkan рендер-пайплайн

### Zero-Copy міст (Java 21+ FFM)
- Rust виділяє фіксовані ring-буфери для аудіо-подій і декодованих відеокадрів.
- Java отримує прямий `MemorySegment` (без копіювання `byte[]` і без створення `NativeImage` щокадру → нуль навантаження на GC).
- Керуючі дані (позиції гравців, орієнтація слухача, список `(player_id, screen_px, occlusion)`) передаються одним компактним знімком через shared struct.

### Дворівнева стратегія рендеру у Vulkan

1. **Базовий шлях (Phase 2 — стабільність та кросплатформність):**
   - Rust декодує кадри в сирий `YUV420 / NV12` у **persistently mapped staging ring buffer** (у **2.6 раза менше даних**, ніж `RGBA`: 1.5 байта/піксель замість 4).
   - Java через сучасний Blaze3D API (`GpuDevice` / `CommandEncoder`) робить **async upload** (`vkCmdCopyBufferToImage`) без блокування рендер-потоку гри.
   - Шейдер (SPIR-V/GLSL) або апаратний семплер `VK_KHR_sampler_ycbcr_conversion` виконує конвертацію `YUV → RGB` прямо на GPU і в тому ж проході малює:
     - заокруглені кути / круглу маску,
     - легку віньєтку,
     - анімовану рамку-індикатор голосу (керується параметром `voice_level`).
   - Працює на всіх платформах, включно з **macOS через MoltenVK**.

2. **Pro-шлях (Phase 3–4 — ультимативна продуктивність):**
   - Використання **Bindless Textures** (descriptor indexing): усі відео різного розміру (128×96, 256×192, 384×288) лежать у власних слотах без перепакування атласу.
   - Усі голови гравців малюються за **1 Instanced Draw Call** (інстанс містить матрицю, `texture_index`, `voice_level`, `alpha`).
   - На підтримуваних GPU: декодування через **Vulkan Video** (`VK_KHR_video_decode_h264` / `av1`) прямо у `VkImage` із zero-copy шарингом (`VK_KHR_external_memory`) — кадр не повертається в RAM, що дозволяє тримати **30–50+ відео** майже з 0% навантаження на CPU. За відсутності підтримки — автоматичний відкат на базовий шлях.

---

## 6. Адаптивна економія трафіку та CPU

| Механізм | Як працює | Очікуваний виграш |
| --- | --- | --- |
| **Screen-Space Resolution Scaling** | Клієнт раз на 150–200 мс шле `(player_id, screen_px, occlusion)`. SFU обирає `LOW` (128×96), `MID` (256×192) або `HIGH` (384×288) за реальним розміром голови на екрані | До **70–85%** економії вхідного відео-трафіку |
| **Zero-Upload (`PAUSE_VIDEO`)** | Якщо на гравця ніхто не дивиться (немає поруч / усі відвернулись або за стіною), SFU шле `PAUSE_VIDEO` — енкодер зупиняється | **0 байт/с** upload у простої |
| **Content-Aware Dynamic FPS (SIMD SAD)** | Перед кодуванням Rust за ~0.05 мс рахує різницю кадрів. Нерухомий кадр → **2–4 FPS**; рух/мовлення → миттєво **24–30 FPS** | **40–70%** менше відео-трафіку без помітної втрати якості |
| **Active Speaker Video Boost** | Гравці з активним VAD отримують пріоритет FPS/шару; мовчазні поруч плавно знижуються до 5–8 FPS | Краща якість того, хто говорить, при тому ж бюджеті |
| **Background Blur / Circular Crop** | Легке розмиття фону або кругла маска *до* кодування віддає весь бітрейт у чітке обличчя | У **2–4 раза** краще стиснення фону |
| **UDP Packet Coalescing** | SFU пакує кілька аудіо-фреймів у 1–2 UDP-пакети (до MTU 1200 байт) за вікно 10–20 мс | У **5–10 разів** менше PPS і `syscall` |
| **Top-N Speaker Culling** | У натовпі 50–500+ гравців клієнт отримує лише Top-N (наприклад, 10–12) найближчих/найгучніших спікерів | Захист каналу клієнта і слуху на масових івентах |
| **NetEQ-lite + Opus 1.5 DRED** | Адаптивний jitter buffer + нейромережева надмірність Opus утримують голос розбірливим на поганій мережі | Стабільний голос навіть при **20–30%** втрат пакетів |

---

## 7. Геймплейні та продуктові фічі

### Аудіо-режими та простір
- **Proximity Audio:** бінауральний 3D HRTF (чітко чутно зліва/справа/зверху/знизу/позаду).
- **Occlusion & Cave Reverb:** глухий звук через стіни (Low-Pass) та реалістичне відлуння в печерах.
- **Режими гучності:** `Whisper` (шепіт, малий радіус), `Normal`, `Shout` (крик, більший радіус).
- **Groups / Party:** закриті кімнати (працюють глобально на сервері, незалежно від дистанції).

### Відео-функції
- **Відео над головами:** автоматична плавна зміна розміру/прозорості з відстанню та анімована рамка голосу.
- **In-World Screens / Projectors:** той самий відеопотік (на шарі `RESERVED / SCREEN`) можна виводити на довільний `WorldQuad` у світі (презентації, кінотеатри, сцени для івентів).

### Приватність, модерація та діагностика
- **Per-player Mute / Hide / Blur Video:** якщо гравець приховав чиєсь відео — SFU **фізично припиняє** слати йому ці пакети (економія трафіку, а не лише візуальне приховування).
- **Права доступу та ролі:** сервер контролює, хто має право вмикати відео, мікрофон або трансляцію на екран (інтеграція з permission-системою).
- **Захист від зловживань:** жорсткий Token Bucket rate-limiting на рівні SFU, обмеження максимального розміру кадру та PPS.
- **Debug Telemetry Overlay:** вбудований компактний HUD для відладки (UDP-пінг, `% втрат`, вхідний/вихідний бітрейт, активний spatial/temporal шар, FPS камери, час декодування).

---

## 8. Збірка, пакування та CI/CD

### Цільові платформи (`cdylib`)

| Платформа | Rust Target | Примітки |
| --- | --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` | Статична лінковкa CRT за можливості, мінімум зовнішніх DLL |
| Linux x64 | `x86_64-unknown-linux-gnu` | Збірка через `cargo-zigbuild` під старий **`glibc 2.28`** для максимальної сумісності |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | Актуально для ARM-серверів (Ampere, Graviton) |
| macOS Apple Silicon | `aarch64-apple-darwin` | Нативна збірка, MoltenVK на клієнті |
| macOS Intel | `x86_64-apple-darwin` | Для сумісності зі старішими Mac |

### Модульне завантаження з GitHub Releases (Pure-Java thin JAR)
Замість пакування всіх бінарників у `.jar` (що роздуває мод до 15–30 МБ), **Atom поширюється як легкий Pure-Java JAR (~100–300 КБ)** і довантажує потрібні нативні модулі **на вимогу з GitHub Releases**:

1. При першому старті клієнт/сервер завантажує `manifest.json` релізу (версія, платформи, URL, розмір і **SHA-256** кожного модуля).
2. Модулі завантажуються за потребою у локальний кеш `.atom/modules/<version>/<platform>/`:
   - **`atom-core`** — обов’язкове ядро (`atom-protocol` + `atom-sfu` + `atom-ffi` + базовий аудіо-тракт `cpal`/`nnnoiseless`).
   - **`atom-audio-pro`** *(опціонально)* — `libopus 1.5` (DRED) та `DeepFilterNet`.
   - **`atom-video`** *(опціонально)* — `nokhwa` + `openh264` + `dav1d` + `Vulkan Video` / `VideoToolbox` (не качається, якщо гравець використовує лише голос).
   - **`atom-compat-svc`** *(опціонально)* — clean-room адаптер сумісності для серверів Simple Voice Chat.
   - **`atom-compat-plasmo`** *(опціонально)* — clean-room адаптер сумісності для серверів Plasmo Voice v2.
3. Кожен файл качається у `.tmp`, перевіряється за **SHA-256**, атомарно переміщується в кеш і підвантажується через Java 21+/25 FFM `SymbolLookup.libraryLookup(...)`.
4. CI-пайплайн `.github/workflows/release-natives.yml` автоматично збирає матрицю під усі ОС/архітектури та публікує `manifest.json` і артефакти в GitHub Releases.

---

## 9. Сумісність зі сторонніми голосовими серверами (`TransportBackend`)

Щоб гравцям не доводилося ставити кілька конфліктуючих голосових модів, **Atom** підтримує єдиний інтерфейс `TransportBackend` у `crates/atom-compat`:

- **`Atom`** (пріоритет 1, канал `atom:handshake`) — повний нативний стек (голос + відео + AV1/H.264 + Spatial SFU).
- **`SvcCompat`** (пріоритет 2, канал `voicechat:secret`) — clean-room сумісність із серверами Simple Voice Chat (Opus, proximity, групи, whisper/locational) через Rust аудіо-двигун Atom.
- **`PlasmoCompat`** (пріоритет 3, канал `plasmo:voice/v2`) — clean-room сумісність із серверами Plasmo Voice v2 (Opus, player/source audio) через той самий Rust аудіо-двигун.

### Принципи
1. **Авто-детекція в Java (`ServerProtocolDetector`):** при вході на сервер мод перевіряє зареєстровані канали й автоматично обирає потрібний бекенд та довантажує відповідний compat-модуль із GitHub Releases (`atom-compat-svc` або `atom-compat-plasmo`).
2. **Clean-room реалізація:** жодного копіювання чужого вихідного коду — лише реалізація протоколу з нуля в Rust (MIT / Apache-2.0).
3. **Єдиний DSP-двигун:** навіть на SVC/Plasmo-серверах гравці отримують `nnnoiseless`/`DeepFilterNet`, `NetEQ-lite` та 3D HRTF без GC-фризів.

---

## 10. Roadmap реалізації

- **Phase 1 — MVP Аудіо + Транспорт**
  - `atom-protocol`: базовий заголовок, AEAD (`ChaCha20-Poly1305` / `AES-128-GCM`), replay window, handshake через MC TCP.
  - `atom-audio`: `cpal` + `rubato` + `libopus` 1.5 + `nnnoiseless` + простий jitter buffer + базовий 3D звук.
  - `atom-ffi` + Java FFM-міст і базовий UI (мікрофон, mute, групи, Whisper/Normal/Shout).
- **Phase 2 — Відео над головами (MVP) + Spatial SFU**
  - `atom-video`: `nokhwa` + `openh264` (2–3 spatial шари, temporal FPS) + SIMD SAD Dynamic FPS.
  - `atom-sfu`: zero-copy fan-out, Screen-Space Scaling (`screen_px`), `PAUSE_VIDEO` / `RESUME_VIDEO`, Packet Coalescing.
  - Vulkan/Blaze3D рендер через staging buffer + YUV-шейдер із заокругленням і рамкою голосу.
- **Phase 3 — Pro-оптимізації, AV1 та якість**
  - Додавання **`AV1`** у той самий трейт кодека: `Vulkan Video` (Win/Linux), `VideoToolbox` (macOS), **`dav1d`** (CPU decode fallback) + динамічний `SET_CODEC` на SFU.
  - `DeepFilterNet` (Pro-режим шумодаву), Opus DRED, NetEQ-lite, HRTF + Occlusion Low-Pass + Cave Reverb.
  - Active Speaker Video Boost, фон-блюр/кроп обличчя, A/V Lip-Sync, Debug Telemetry HUD.
  - Bindless Textures + 1 Instanced Draw Call.
- **Phase 4 — Масштабування та Hardware Acceleration**
  - Standalone `atom-sfu` демон (мультисерверна підтримка для Velocity).
  - Linux `sendmmsg` batching та Top-N Speaker Culling для івентів на 500+ гравців.
  - **Vulkan Video** zero-copy (`VK_KHR_video_decode_h264` / `av1` → `VkImage`) із автоматичним fallback.
  - In-World Screens / Projectors.
