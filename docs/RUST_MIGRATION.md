# Atom — Детальний план перенесення логіки з Java у Rust

> Цей документ описує, **що саме** варто перенести з Java (`mod/common`, `mod/fabric`, `mod/neoforge`) у Rust (`crates/*` + `atom-ffi`), **як** це зробити безпечно через Java 25 Panama FFM, і **що має залишитись у Java**.

---

## 1. Архітектурний принцип

```
[Java: Minecraft API, UI, Render Hooks, Netty Payloads, Lang JSON]
                        │  Panama FFM (thin ABI, zero-copy MemorySegment)
                        ▼
[Rust atom_core: Audio, Video, YUV420/NV12, DSP/VAD, Smoothing, Crypto, UDP, SFU]
```

- **Правило №1:** у Rust переносимо **гарячі шляхи обробки пікселів/аудіо**, **спільну бізнес-логіку** між Fabric і NeoForge та **стан, який має бути синхронним** (наприклад, рівень голосу для HUD і 3D-рамки).
- **Правило №2:** у Java лишаються всі хуки Minecraft, які не мають сенсу через FFM (`HudElementRegistry`, `LivingEntityRenderLayerRegistrationCallback`, `KeyMapping`, `EditBox`, `AtomScreen`, `GuiGraphicsExtractor`, `atom:handshake` Netty payloads, `Language.getInstance()`).

---

## 2. Пріоритет №1 — Відеокадри (`YUV420` + GPU-шейдер замість CPU RGBA)

### Поточний стан
- `WebcamTextureManager.java` і `RemoteVideoManager.java` отримують `RGBA` (`4 байти/піксель`) із Rust і попіксельно копіюють у `NativeImage` / `DynamicTexture`.
- У Rust вже є `atom_video_decode_yuv420_for_peer` (`crates/atom-ffi/src/video.rs`) та GLSL-шейдер `mod/fabric/src/main/resources/assets/atom/shaders/core/atom_video_yuv.fsh`.

### Що перенести в Rust
1. **Масштабування, дзеркалення та орієнтація** кадру прямо в `atom-video` до запису в staging-буфер.
2. **Прямий `YUV420p` (`1.5 байти/піксель`) вивід** — у `2.6×` менше трафіку пам'яті, ніж `RGBA`.
3. **Опційне маскування/заокруглення/підсвітка** — краще робити у фрагментному шейдері `atom_video_yuv.fsh` на GPU (0% CPU).

### Контракт FFM (орієнтовний)
```c
// Повертає 1, якщо записано новий кадр для peer_id у три планарні буфери (Y, U, V).
int32_t atom_video_decode_yuv420_for_peer(
    uint16_t peer_id,
    uint8_t* out_y,  uint32_t y_cap,
    uint8_t* out_u,  uint32_t u_cap,
    uint8_t* out_v,  uint32_t v_cap,
    uint32_t* out_w, uint32_t* out_h,
    uint64_t* out_ts_us
);
```

### План переходу (кроки)
1. Виділити в Java **постійні** `MemorySegment` (off-heap `Arena.ofConfined()` або `Arena.ofShared()`) під `Y`, `U`, `V` на кожного активного піра — без алокацій на кожен кадр.
2. Перевести `RemoteVideoManager` на 3 одноканальні (`R8`) GPU-текстури (або 1 текстуру-атлас) і підключити `atom_video_yuv.fsh`.
3. Після успішного тесту видалити старий `RGBA`-шлях із `RemoteVideoManager` (але залишити `atom_video_decode_rgba_for_peer` для тестів або як fallback, доки обидва лоадери не перевірені).
4. Наступним кроком (v0.3+): замінити `R8` upload на **Vulkan Video** + `VK_KHR_external_memory` (zero-copy прямо у `VkImage`).

---

## 3. Пріоритет №2 — Згладжування голосу та стану HUD/3D-рамки

### Поточний стан
- `AtomHudOverlay.java` рахує `speakAnim`, `muteAnim`, `deafenAnim` із `dt` на стороні Java.
- `HeadVideoRenderLayer.java` окремо читає стан голосу для підсвітки 3D-рамки.

### Що перенести в Rust
- Додати легку структуру згладжування (`UiAnimState`) усередину `atom-audio` / `atom-ffi`:
  - `speak_level` (0.0..1.0, швидка атака `14/s`, плавний спад `5/s`);
  - `mute_blend` (0.0..1.0, smoothstep);
  - `deafen_blend` (0.0..1.0, smoothstep);
  - `speech_prob` (0.0..1.0, із RNNoise VAD).
- Експортувати **один** компактний виклик раз на кадр:
```c
int32_t atom_ui_poll_state(float dt_sec, AtomUiAnimState* out_state);
```

### Ефект
- Хотбар-підсвітка, 3D-рамка над головою і вкладка «Звук» (VU-метр + `AI · голос`) будуть **ідеально синхронними** на обох лоадерах (Fabric і NeoForge).

---

## 4. Пріоритет №3 — Спільна конфігурація та бізнес-логіка (Fabric ↔ NeoForge)

### Що перенести в Rust (опційно, коли робитимеш активний NeoForge-порт)
- Валідацію і збереження `config/atom.properties` (або `atom.toml`) — дефолти, обмеження слайдерів (`hudIntensity`, `videoMaxDistance`, `vadThreshold`).
- Фільтрацію та сортування списку гравців і груп (пошук, дистанція, `mute`, `hide_video`).
- Логіку `dataSaverMode` (який макс. `screen_px` / FPS / шар запитувати у SFU).

### Навіщо це потрібно
- Гарантує **100% однакову поведінку** у `mod/fabric` і `mod/neoforge` без дублювання коду.

---

## 5. Пріоритет №4 — `AV1`, `Vulkan Video` і `In-World Screens`

Ці компоненти **з першого дня** слід писати виключно в Rust:
1. **AV1 decode (`dav1d` / `rav1d`) + HW encode:**
   - Використовувати існуючу інфраструктуру `CodecCaps`, `select_best_codec()` і `SET_CODEC` fallback на `H.264`.
2. **`AvLipSync` (`crates/atom-video/src/lipsync.rs`):**
   - Синхронізувати віддачу відеокадру з аудіобуфером за `timestamp_us` прямо в Rust перед FFM-викликом.
3. **`In-World Screens`:**
   - Окремий `screen_id` у Rust-декодері, Java лише малює квад у світі з текстурою.

---

## 6. Чого НЕ переносити в Rust

| Компонент | Чому лишається в Java |
| --- | --- |
| `AtomScreen`, `AudioTab`, `CameraTab`, `SystemTab`, `GroupsTab`, `PlayersTab` | Використовують нативні класи Minecraft (`Screen`, `EditBox`, `GuiGraphicsExtractor`, `nextStratum()`). |
| `AtomHudOverlay` (малювання) | Прямий доступ до `HudElementRegistry` і `guiWidth()` / `guiHeight()`. |
| `KeyMapping` / `AtomKeyBindsScreen` | Інтеграція з ванільним меню керування Minecraft. |
| `AtomPayloads`, `CompatPayloads` | Працюють поверх Netty-з'єднання Minecraft. |
| `assets/atom/lang/*.json` + `I18n.java` | Ванільний `Language.getInstance()` вже підтримує **46 мов** + fallback на `en_us.json`. |

---

## 7. Чекліст перед і після перенесення

1. Прогнати Rust-перевірки:
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
2. Перезібрати `target\release\atom_ffi.dll` (`cargo build --release -p atom-ffi`).
3. Перевірити `AtomSmokeTest` та `AtomLiveE2eTest`.
4. Зібрати `mod/fabric` і задеплоїти в `JVT Play` (перевірити FPS, CPU, синхронність голосу/відео та відсутність витоків `MemorySegment`).
5. Залишити `atom_core.dll` **одним монолітним файлом** (~4.1 МБ) — не розбивати без реальної потреби (напр., великих ML-моделей на 20–40 МБ).
