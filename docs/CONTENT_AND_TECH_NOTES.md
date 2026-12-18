# Инженерные заметки по проектам Parhelio

Фактическая сводка технологий, реализованных в каждом из 5 портов Wii U и 4 приложений macOS (все цифры и пути сверены напрямую по исходным репозиториям и сборочным логам).

---

## Порты для Nintendo Wii U

### 1. Minecraft: Wii U Edition (`Update v688` · `00050000101D7500`)
- **Источник:** `/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main`
- **Стек:** C++ декомпиляция (3 753 `.cpp`, 4 016 `.hpp`), RedHills (Clang 19 / Green Hills C++ ABI), LLVM 22, WUT. Чистый `Minecraft.Client.rpx` (`9.38 МБ`, 0% оригинального бинарника).
- **Ключевые решения:**
  - `SeparateGamePad`: Игрок 1 на TV (`720p→1080p` fused-шейдер `GammaCASShader` с **AMD FidelityFX CAS, sharpness=0.38**), Игрок 2 на GamePad (`854×480` с отдельным D24_S8 + HiZ в 22 МБ MEM1).
  - `DualScreenUI`: масштабирование меню P2 (`1.14×` для сундуков/зельеварения, `1.35×` для инвентаря/верстака/печи) с точным ремаппингом касаний `VPADGetTPCalibratedPoint`.
  - Раздельное аудио Miles + BinkA на **Core 2** (`AXInit`, 128 голосов 32 кГц): два 3D-слушателя и два музыкальных потока (HDMI vs GamePad 3.5 мм).
  - 60 FPS vsync + 20 TPS, `nn::save` (51 МБ квота, до 99 миров), `nn::swkbd`, GamePad + до 4 Pro / Classic / Wii Remote.
- **Выходные форматы (локальная сборка BYOA):** Aroma `.wuhb` (`~1.41 ГБ`) и WUP Installer (`~1.44 ГБ`).

### 2. Buckshot Roulette (`Build 116 / v44` · `000500001337B001` · `WUP-P-OBR0`)
- **Источник:** `/Users/nikitasyzdykov/Kraken Disk/Desktop/what-to-do/OpenBuckshotRoulette-main`
- **Стек:** Собственный нативный **C++20 / PowerPC / WUT** рантайм (без Godot на консоли): `gd_to_cpp_transpiler.py` (корутины `co_task.h`), бинарные сцены `.blayout`, пакеты `OBPK`, единый `game.rpx` (`4.17 МБ`).
- **Ключевые решения:**
  - **28 нативных GX2-шейдеров** (CafeGLSL 1.0.0-rc1), 3D 720p → **1080p AMD CAS** на TV (`SD:/openbr_render.cfg`), GamePad 854×480, лок **30 FPS**, tiled BC-текстуры вне render pass на Core 2.
  - Нативный **`AXAudioEngine`** + **4-bit IMA-ADPCM** (сжатие с ~1.28 ГБ до **303–313 МБ**), фоновый стриминг >512 КБ на Core 2, маршрутизация `TVOnly` / `DRCOnly` / `Both`.
  - Полный SP + локальный PvP **1v1 (TV ↔ GamePad)** с раздельной FP/TP-видимостью предметов, личной паузой и звуком.
  - GamePad (антидребезг 2.5 px), Pro Controller, Classic, Wii Remote + IR-указатель (3.0 px), `nn::swkbd`, 17 языков, подтверждённый чистый ProcUI-выход.
- **Выходные форматы (локальная сборка BYOA):** Aroma `.wuhb` (`~303 МБ`) и WUP Installer (`~313 МБ`, AES/TMD/H0–H3/FST PASS).

### 3. Slime Rancher (`v42 NoLog` · `0005000021000002` · `WUP-P-SLIM`)
- **Источник:** `/Users/nikitasyzdykov/Kraken Disk/Downloads/slime-wiiu-sprint`
- **Стек:** PC v1.2.2 (`Unity 2017.1`) → консольный **`Unity-master.rpx` (5.6.5p4)** + **100% Full-AOT** (`50 719 / 50 719` методов в 12 `.rpl`) + собственный C/PPC плагин **`slime_wiiu_nolog.rpl`** (`-DWIIU_NO_LOG`, Core 2 Paired Singles SIMD куллинг 512 акторов).
- **Ключевые решения:**
  - **2 821 PS + 965 VS** скомпилированы под GX2, вырезаны `GrabPass` и `while(true)` fBM, восстановлен аппаратный Early-Z (`KILL_ENABLE=0`).
  - Статический батчинг `level3` (`24 434 → 2 686` батчей, `-70 436` объектов), Float16 VBO + Tom Forsyth, **Dual-Volume WPVS** (`12 742` ячеек, отсечение >32% батчей), Single-RT **Luma-only AMD CAS** + DRS (`720p→648p→576p`).
  - 100% AudioClip (`583/583`) в аппаратном **GCADPCM** (AX DSP 120 МГц, ~0% CPU) + патч вывода одновременно на TV и GamePad.
  - Интерактивная карта **`MapUI` на GamePad** (рендер 3–15 Гц, ~0.05 мс GPU, без паузы TV, тач изолирован от вакпака), Zero-GC, FastSyncLoad v42, безопасный `/$SAVE`.
- **Выходной формат (локальная сборка BYOA):** **только WUP Installer** (`~918 МБ`, AES/TMD/H0–H3/FST PASS; `.wuhb` не поддерживается).

### 4. Animal Crossing: New Horizons (Wave Q10.5, 10 декабря 2026)

- По наблюдениям разработчика на физической Wii U работают все сцены, частота кадров составляет около 21–24 FPS. Идут финальные проверки и оптимизация. Цель — стабильные 24–30 FPS. База порта — New Horizons 1.0.0, перенос последнего обновления игры запланирован.
- Исходные отчёты находятся в `~/Desktop/animal-crossing/acnh-wiiu/docs/ARCHITECTURE_AND_STATUS.md` и `STATUS_2026-12-10.md` в той же папке. В сборке 13 модулей Cafe OS, 4 299 пар шейдеров GX2 и три пакета WRFX v2 с 66 793 файлами. 3D-сцена использует восемь ступеней разрешения от 324p до 576p, HUD — 720p. На плотном острове упрощена анимация дальних жителей, сохранены отражения неба и скал в воде.
- Исходные кадры взяты из `~/Desktop/animal-crossing/acnh-wiiu/build/diagnostics/wave_q10_5_fixed/`. В `result.json` зафиксирован успешный прогон Cemu с выходом на открытый остров. Для сайта обрезаны поля окна и служебная телеметрия. Физическую консоль повторно не замеряли.
- Образ остаётся внутренним. В опубликованном формате каталога у проекта статус `wip`, список пакетов пуст.

Карточка Animal Crossing в каталоге и страница порта используют стандартную обложку `public/media/art/acnh-cover.webp`. Галерею открывает официальный кадр Nintendo у ратуши (`public/media/art/acnh-scene.webp`), в середине — рыбалка (`public/media/art/gallery/acnh-02.webp`). Остальные четыре кадра сняты в Cemu и обрезаны до 1120×630.

| Исходный снимок | Сцена | Файл в `public/media/art/gallery/` |
|---|---|---|
| `t110s_tv.png` | Стойка регистрации | `acnh-q10-counter.webp` |
| `t275s_tv.png` | Причал аэропорта | `acnh-q10-dock.webp` |
| `t340s_tv.png` | Встреча на площади | `acnh-q10-camp.webp` |
| `t460s_tv.png` | Разговор с жительницей | `acnh-q10-villager.webp` |

### 5. Subnautica (`R&D v18` · `0005000021000003` · `WUP-P-SUBN`)
- **Источник:** `/Users/nikitasyzdykov/Downloads/subnautica-wiiu-sprint`
- **Стек:** Unity 5.6.2p4 → `Unity-master.rpx`, 100% Full-AOT (`45 582` метода), 5 600 GX2-шейдеров, Single-RT WBOIT, `768×432→1280×720` AMD CAS (`sharp=0.80`) + нативный 720p UI, `RT ~23–29 МБ` в 32 МБ MEM1, стабильная память `554–563 МБ`, `fmodstudio.rpl` на Core 2.
- **Статус:** R&D (Cemu 24–30 FPS, реальная Wii U ~10 FPS в океане, полный WUP 9.2 ГБ — прорабатывается формат адаптера).

---

## Приложения для macOS (Apple Silicon)

- **Epidaurus 0.2.0.** Источники в `~/Kraken Disk/Desktop/what-to-do/realgame/`. В `SHOWCASE.md` приведены замеры vbench на M4 Max с 48 ГБ памяти: 4K HEVC Main 10 — 473,8 кадра/с, 4K AV1 10 бит — 418,1 кадра/с через VideoToolbox. Перемотка в плеере до возобновления звука и видео — 55 мс. Замер 4K60 VVC, 104 Мбит/с, 167 кадров/с через VVdeC взят из `README.md`. В разделе «Интерфейс» три снимка из `docs/screenshots/`: `06_cinema_playback_no_subs.png`, `05_playlist_chapters.png` и `09_audio_stereo_off.png`. На сайте это `public/media/apps/epidaurus-{playback,playlist,audio}.webp`.
- **Kraken 0.4.0.** Источник `~/Kraken Disk/Desktop/kraken/docs/METRICS.md`, разделы 3 и 4. На M4 Max при холодном чтении в один поток и сжимаемости около 2,2× KrakenFS kext build 12 даёт 6,4–6,7 ГБ/с, NFS — 3,7–4,7 ГБ/с, обычный APFS — 5,0–5,75 ГБ/с. Для 7,09 ГБ файлов Office коэффициент FastCDC + zstd-3 составил 4,41×, для уже сжатых HEVC и ZIP обычно 1,00–1,05×.
- **Real3D (`v1.2.0`, 857 МБ `.dmg`):** ScreenCaptureKit IOSurface → Core ML Depth Anything V2/V3 Split (GPU ∥ ANE @ 60 FPS) → Metal DIBR (1.9 мс/кадр) → Full SBS 3840×1080 для XREAL.
- **Fovea (`v1.0.0`, 164 МБ `.dmg`):** Swift 6 + Core ML ANE + Metal GPU 3D eye tracking по обычной камере (60–120 Гц ProMotion, 6DoF EPnP/ESKF, Zero-Calibration с `LidAngleSensor`, MAGIC/Absolute/Dwell, жесты веками и Music Control Mode).

## Передача изменений сайта от 10 декабря 2026

| Что изменилось | Где продолжать |
|---|---|
| Четвёртый порт в цикле главной страницы, обложка в каталоге | `src/FeaturedProjects.tsx`, `src/Library.tsx`, `src/data/catalog.ts` |
| Страницы игр и приложений, замеры, галереи, известные проблемы и планы | `src/Details.tsx`, `src/index.css`, `src/data/catalog.ts`, `src/data/editorial.ts`, `src/data/copy.ts` |
| Переводы пяти языков и вывод выбранной локали | `src/data/translations-ports.ts`, `src/i18n.tsx` |
| Метаданные тестовой сборки Animal Crossing для лаунчера | `public/launcher-catalog.json` |
| Документация и сводная таблица портов | `wiki/docs/games/`, `wiki/docs/intro.md` и соответствующие файлы в `wiki/i18n/en/docusaurus-plugin-content-docs/current/` |

В Buckshot Roulette текущий режим рассчитан на двух игроков на одной Wii U. Режим на четверых с двумя игроками на каждом экране запланирован. На странице перечислены задержка Дилера в одиночной игре и показ двух предметов в начале анимации в дуэли. Для Slime Rancher указаны локальные просадки до 20–26 FPS, редкие пропавшие текстуры при работающих коллизиях и план перехода с 1.2.2 на 1.3.0.

Для локальной проверки из корня проекта выполните `npm run build` и `npm run preview`. Витрина открывается по адресу `http://127.0.0.1:4317/#home`. Страницы этой редакции — `#games/acnh`, `#games/buckshot`, `#games/slime`, `#apps/kraken`, `#apps/epidaurus`.
