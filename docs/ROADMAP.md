# Atom — Майбутній план (Roadmap)

> Збережений список функціоналу з [ARCHITECTURE.md](./ARCHITECTURE.md) та [PROTOCOL.md](./PROTOCOL.md), який ще потрібно реалізувати.

## 1. Мультиплеєр і серверна інтеграція Minecraft *(пріоритет)*
- [ ] Реальний 0-RTT Handshake по MC TCP (`atom:handshake`: `ClientHello`, `ServerSessionInit`, роздача `(sender_id, media_key, key_epoch)` у радіусі).
- [ ] Серверний entrypoint `AtomServerCore` для Fabric / NeoForge.
- [ ] Серверна синхронізація вкладки «Групи» + права доступу та ролі.
- [ ] Клієнтський Scene Scanner: координати інших гравців, рейкаст стін (`occlusion`), розмір печер (`room_size`), `screen_px` для періодичної відправки `VisibilityUpdate`.
- [ ] Живий прийом інших гравців через UDP (`AtomClient`): 3D-відтворення голосу та окремі `DynamicTexture` для відео кожного гравця над головою.
- [ ] Реальні метрики у Debug Telemetry HUD (UDP-пінг, `% втрат`, RX/TX кбіт/с, активний кодек).

## 2. Аудіо-кодеки та Pro DSP (`atom-audio`)
- [ ] `libopus 1.5` (+ FEC, PLC, DTX, **DRED** для відновлення при 20–30% втрат) замість `Pcm16Codec`.
- [ ] Ресемплер `rubato` (44.1 ↔ 48 kHz).
- [ ] Шумодав `DeepFilterNet` (Pro-режим `DFN` / `Макс`).
- [ ] Бінауральний 3D `HRTF` (верх/низ/позаду).
- [ ] WSOLA time-stretching у `NetEQ-lite` (`AdaptiveJitterBuffer`).

## 3. Відео-кодеки, Simulcast і Lip-Sync (`atom-video`)
- [ ] Реальне кодування/декодування `H.264` (`openh264`) та `AV1` (`dav1d`).
- [ ] Апаратне прискорення: `Vulkan Video` (Win/Linux) і `VideoToolbox` (macOS).
- [ ] Spatial Simulcast (`LOW` 128×96 / `MID` 256×192 / `HIGH` 384×288) + Temporal шари (`7.5` / `15` / `30` FPS).
- [ ] Підключення `DynamicFpsController` (SIMD SAD) до реального захоплення камери.
- [ ] A/V Lip-Sync за спільним монотонним `timestamp_us` та Background Blur.

## 4. Протокол та масштабування SFU (`atom-protocol`, `atom-sfu`)
- [ ] Підтримка `AES-128-GCM` поруч із `ChaCha20-Poly1305`.
- [ ] Ротація ключів (`key_epoch` кожні 15–30 хв із коротким подвійним вікном).
- [ ] Повний Congestion Control у SFU (покрокова деградація за `Feedback`: `TL` → `SL` → `Pause farthest` → відновлення).
- [ ] Active Speaker Video Boost та Top-N Speaker Culling (50–500+ гравців).
- [ ] Фізичне вимкнення відео на SFU при `Hide Video` (`VisibilityUpdate` прапорець `hidden_by_user`).
- [ ] Standalone-демон `atom-sfu` (Velocity / BungeeCord) та Linux `sendmmsg`/`recvmmsg` batching.

## 5. Vulkan / Blaze3D рендер і продуктові фічі
- [ ] `YUV420`/`NV12` staging buffer + GPU-шейдер `YUV → RGB` (замість `RGBA` попіксельного копіювання).
- [ ] Bindless Textures + 1 Instanced Draw Call.
- [ ] Zero-copy `Vulkan Video` (`VK_KHR_external_memory` → `VkImage`).
- [ ] In-World Screens / Projectors (вивід відеопотоку на довільні екрани у світі).

## 6. Сумісність, модульне завантаження та лоадери
- [ ] Повна жива сумісність `SvcCompat` (handshake + AES) та `PlasmoCompat` із реальними серверами.
- [ ] Окрема збірка модулів у GitHub Releases (`atom-audio-pro`, `atom-video`, `atom-compat-svc`, `atom-compat-plasmo`) + Ed25519-підпис `manifest.json`.
- [ ] Порт на NeoForge та повноцінна Gradle-збірка (Loom / ModDevGradle).
