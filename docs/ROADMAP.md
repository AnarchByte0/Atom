# Atom — План розробки (Roadmap)

> Актуальний стан функціоналу з [ARCHITECTURE.md](./ARCHITECTURE.md) та [PROTOCOL.md](./PROTOCOL.md).

## 1. Мультиплеєр і серверна інтеграція Minecraft
- [x] Реальний 0-RTT Handshake по MC TCP (`atom:handshake`: `ClientHello`, `ServerSessionInit`, роздача `(sender_id, media_key, key_epoch)`).
- [x] Універсальний серверний модуль (`mod/server`: Fabric Server, Paper/Purpur, Velocity, NeoForge Server) + standalone-демон `atom-sfu-daemon`.
- [x] Серверна синхронізація вкладки «Групи» (створення/вхід/вихід/пароль).
- [x] Клієнтський Scene Scanner + періодична відправка `VisibilityUpdate` (`screen_px`, оклюзія).
- [x] Живий прийом інших гравців через UDP (`AtomClient`): 3D-голос (`BinauralHrtf`) та окремі `DynamicTexture` для відео над головами.
- [x] Реальні метрики у Debug Telemetry HUD (UDP-пінг, `% втрат`, RX/TX кбіт/с, активний кодек) + індикатори помилок (відсутній UDP, мікрофон, камера, втрати).
- [x] Повна локалізація на **46 мов** (включно з 5 варіаціями англійської, `uk_ua`, усією основною Європою, Азією та Америками) з fallback на `en_us.json`.

## 2. Аудіо-кодеки та Pro DSP (`atom-audio`)
- [x] `Opus` (`opus-pure`) + розумний нейронний **DTX** (0% CPU у тиші) + `IMA-ADPCM` / `PCM16` fallback.
- [x] Шумодав `RNNoise` (`nnnoiseless`) + AI-визначення голосу (`Авто` / `Поріг` / `Клавіша`).
- [x] Бінауральний 3D `HRTF` (`BinauralHrtf`) у живому мікшері.
- [ ] `libopus 1.5` з **DRED** (нейронне відновлення голосу при 20–30% втрат).
- [ ] Pro-шумодав `DeepFilterNet` (зараз лише легкий `RNNoise`).
- [ ] Підключення `CubicResampler` / `rubato` та `wsola_time_stretch` у живий тракт (модулі вже написані й протестовані).

## 3. Відео-кодеки, Simulcast і Lip-Sync (`atom-video`)
- [x] Реальне кодування/декодування `H.264` (`openh264`) з окремим декодером на кожного гравця + `CompactYuvCodec` fallback.
- [x] Demand-driven Simulcast (`LOW` 128×96 / `MID` 192×144) + `PAUSE_VIDEO` (Zero-Upload).
- [x] Плавне зменшення та згасання відео на дистанції (`HeadVideoRenderLayer`).
- [x] Переговори кодеків `AV1 ↔ H.264` (`select_best_codec` + живе `SET_CODEC` від SFU).
- [ ] Власне кодування/декодування `AV1` (HW encode + `dav1d`/`rav1d` decode).
- [ ] Апаратне прискорення: `Vulkan Video` (`VK_KHR_video_encode/decode`) на Win/Linux та `VideoToolbox` на macOS.
- [ ] Підключення `AvLipSync` за спільним монотонним `timestamp_us` та `Background Blur` у живий тракт.

## 4. Протокол та масштабування SFU (`atom-protocol`, `atom-sfu`)
- [x] `ChaCha20-Poly1305` (Atom SFU) та `AES-128-GCM` (SVC 2.6.x compat).
- [x] Пул буферів `PacketPool` і standalone-демон `atom-sfu-daemon`.
- [ ] Ротація ключів (`key_epoch` кожні 15–30 хв) у живому циклі (`RotatingCipher` уже готовий).
- [ ] Повний Congestion Control у SFU (`TL` → `SL` → `Pause farthest` → відновлення), Active Speaker Video Boost та Top-N Speaker Culling (50–500+ гравців).
- [ ] Linux `sendmmsg` / `recvmmsg` + `SO_REUSEPORT` batching.

## 5. Vulkan / Blaze3D рендер і продуктові фічі
- [x] Базовий YUV420 FFI (`atom_video_decode_yuv420_for_peer`) та шейдер `atom_video_yuv.fsh`.
- [ ] Переведення `RemoteVideoManager` на `YUV420` + GPU-шейдер + 1 Instanced Draw Call (замість `RGBA` `DynamicTexture`).
- [ ] Zero-copy `Vulkan Video` (`VK_KHR_external_memory` → `VkImage`).
- [ ] In-World Screens / Projectors (вивід відеопотоку на екрани у світі).

## 6. Сумісність, дистрибуція та лоадери
- [x] Жива сумісність `SvcCompat` 2.6.x (підтверджено на реальному сервері).
- [x] Об'єднаний GitHub Actions реліз (Rust **10 платформ** + `manifest.json` + Ed25519 verify + Java 25 JARs + Modrinth).
- [x] Єдина монолітна `atom_core.dll` (~4.1 МБ — оптимально без зайвого розбиття на дрібні DLL).
- [ ] Повна перевірка й тести `NeoForge`-клієнта, `Paper/Purpur` та `Velocity` через Gradle/CI.
