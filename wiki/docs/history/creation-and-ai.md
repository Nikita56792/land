---
id: creation-and-ai
title: "История создания Parhelio и использование ИИ-моделей"
sidebar_label: "История и ИИ-модели"
sidebar_position: 1
description: "Фактическая хронология создания проектов Parhelio (сентябрь 2025 — 21 декабря 2026), роль ИИ-моделей и агентных сред в разработке портов Nintendo Wii U и нативного ПО для Apple Silicon, а также автоматические гейты верификации."
---

# История создания Parhelio и использование ИИ-моделей

Данный документ фиксирует фактическую инженерную хронологию создания проектов **Parhelio** в период с **сентября 2025 по 21 декабря 2026 года**, состав применяемых ИИ-моделей и агентных сред, а также причины, по которым многоагентная разработка оказалась работоспособной на низкоуровневых задачах (PowerPC 750CL / Cafe OS, kext macOS, Metal/VideoToolbox, файловые системы и статическая рекомпиляция).

:::note Разграничение источников и методологическая строгость
В тексте намеренно разделяются:
1. **Верифицированные артефакты репозиториев и журналов** — коммиты, версии сборок, метаданные сессий (`Session.md`, `docs/overview.md`), результаты стендовых прогонов и журналы автоматических проверок.
2. **Контекст смены поколений инструментов** — хронология появления и внедрения агентных CLI/IDE-сред, определившая темп разработки на каждом этапе.

Оценочные и рекламные формулировки не используются: фиксируются конкретные даты, модели, составы конвейеров и измеримые критерии приёмки.
:::

---

## 1. Хронология создания (сентябрь 2025 — декабрь 2026)

История Parhelio распадается на четыре последовательных этапа: формирование локальной агентной среды, первый полный порт под Nintendo Wii U, цикл нативного системного ПО для Apple Silicon и ноябрьско-декабрьский спринт портирования и запуска платформы.

```mermaid
flowchart TD
    E1["Этап 1: Сентябрь 2025 – Апрель 2026\nИнструментальная база (Codex CLI, Cursor, Droid, Gemini CLI, Antigravity, Claude Code)"]
    E2["Этап 2: Апрель – Июль 2026\nПервый порт Wii U: Buckshot Roulette (GDScript → C++20, 60 FPS в Cemu, первый .wuhb)"]
    E3["Этап 3: Август – Октябрь 2026\nЭра нативного macOS Apple Silicon: Kraken (14 сен, 85 дней live) и Epidaurus (20 окт)"]
    E4["Этап 4: Ноябрь – Декабрь 2026\nСпринт Wii U (Slime Rancher, Subnautica, Minecraft, ACNH) + AsiWin M2/M4 + запуск Parhelio"]

    E1 --> E2
    E2 --> E3
    E3 --> E4

    E4 --> W1["Релизы Wii U (BYOA): Minecraft v688, Buckshot Build 127/v55, Slime Rancher v46 NoLog, ACNH Wave W.10.5-safe (18.7–21.8 FPS)"]
    E4 --> W2["R&D Wii U: Subnautica v18"]
    E4 --> W3["Apple Silicon Bare-Metal: AsiWin (w11) — M4 T8132 (14.5 с, Wave 11–13) + M2 T8112"]
    E4 --> W4["Инфраструктура: parhelio.ru, Docusaurus Wiki, Parhelio Launcher v1.5.3 + 4 Standalone Builders"]
```

### Этап 1. Инструментальная база (сентябрь 2025 — апрель 2026)

До старта первого консольного проекта на рабочей станции постепенно сложился стек локальных CLI- и IDE-агентов, способных напрямую запускать кросс-компиляторы, отладчики и тестовые стенды:

- **Сентябрь 2025:** внедрение **OpenAI Codex CLI** как базового терминального агента для работы с компиляцией, скриптами и анализом бинарников.
- **Октябрь 2025:** использование **Cursor** и **Factory Droid** (в частности на модели `claude-sonnet-4-5`) для многофайлового рефакторинга и прототипирования.
- **Февраль 2026:** подключение **Google Gemini CLI** и среды **Antigravity** для анализа больших кодовых баз, проектирования архитектуры и работы с документацией.
- **Апрель 2026:** добавление **Claude Code** в качестве основного исполнительного агента для длительных сессий с жёстким контролем инвариантов.

### Этап 2. Первый порт на Nintendo Wii U — Buckshot Roulette (апрель — июль 2026)

- **8–9 апреля 2026:** старт репозитория `OpenBuckshotRoulette`. Первичное прототипирование выполнялось в связке **Gemini CLI**, **ChatGPT / Codex** и **Claude Code (`claude-sonnet-4-5`)**.
- **Апрель 2026:** собраны первый исполняемый файл `openbr_wiiu.rpx` и аппаратный рендер первого треугольника на GPU Latte через GX2.
- **Июнь — июль 2026:** переход от прототипа к строгому паритету с оригинальной игрой. В репозитории зафиксирован рабочий регламент `Session.md` и подход **«1:1 Prod, No MVP»** в Claude Code: отказ от заглушек, перенос всех систем без сокращения логики.
- **18 июля 2026:** достигнута ключевая веха — полноценный рантайм трансляции `GDScript → C++20` (`379` менеджеров, стабильные `60 FPS` в эмуляторе Cemu и первая рабочая сборка в формате `.wuhb`).

### Этап 3. Нативное системное ПО для Apple Silicon (август — октябрь 2026)

После отработки низкоуровневой разработки под C++20 и WUT фокус сместился на системные приложения для macOS (`arm64` / Apple Silicon) без тяжёлых кроссплатформенных сред исполнения:

- **Kraken (старт 14 сентября 2026):** пользовательский демон прозрачного сжатия и BLAKE3-дедупликации (`kraken-core`, NFSv3 loopback и опциональный `KrakenFS.kext`).
  - С **16 сентября 2026** запущена непрерывная ежедневная эксплуатация (live dogfooding) на основном рабочем компьютере: к **10 декабря 2026** система отработала **85 суток подряд** (на `build 12`), сжав живой том с `469.17 ГБ` до `180.73 ГБ` (коэффициент `2.60×`) при **`0` потерянных или повреждённых файлов**.
  - **26–29 сентября 2026 → 17 декабря 2026:** цикл сборки и аппаратной отладки ядрового модуля `KrakenFS.kext` (`arm64e`, сборки `builds 1–13`) поверх публичных KPI macOS, завершённый 17 декабря clean-room BSD-сборкой `build 13` и релизом Open Core `0.4.0`.
- **Epidaurus (ранее RealPlayer, старт 20 октября 2026):** нативный медиаплеер для macOS 15+ на базе ядра Rust (`FFmpeg`, C ABI), интерфейса SwiftUI/AppKit, декодера `VVdeC` (H.266), пространственного аудио Dolby Atmos TrueHD и потокового воспроизведения через `libtorrent`. Выход релиза **`v0.2.0`** зафиксирован **22 ноября 2026**, а **17 декабря 2026** выпущена обновлённая сборка `0.2.0` (`26.9 МБ`) с Metal GPU compute-пайплайном Dolby Vision Profile 5 и чистым LGPL FFmpeg `9.0.2`.

### Этап 4. Ноябрьско-декабрьский спринт и запуск платформы Parhelio (ноябрь — 21 декабря 2026)

Появление более сильных поколений кодовых моделей (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6.2-sol`, `gpt-6.2-astra`, **Claude Opus 5.5**) и накопленная библиотека собственных инструментов Wii U (WUP-упаковка, шейдерные пайплайны GX2, профили Cemu и физической консоли) позволили вести несколько сложных проектов параллельно:

- **Slime Rancher Wii U (11–28 ноября → `v42` 27 ноября → `v45 NoLog` 7 декабря → `v46 NoLog` 21 декабря):** перенос с Unity `2017.1` на Nintendo Wii U Unity `5.6.5p4` в режиме 100% Full-AOT (`50 736` методов), нативный SIMD-модуль `slime_wiiu.rpl` (Paired Singles на Core 2) и `4 184` шейдера GX2; в `v46` исправлены периодическое `0/0 = NaN` зависание после логотипа Monomi Park на реальной Wii U и пропажа логотипа «Slime Rancher» на экране загрузки.
- **Subnautica Wii U (13–24 ноября, R&D `v18`):** исследовательский Full-AOT порт (`45 582` AOT-метода, Single-RT WBOIT для прозрачности воды), выполненный с использованием **OpenAI Codex** (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`).
- **Minecraft: Wii U Edition DualScreen (18–22 ноября → обновление 7 декабря):**
  - Согласно `docs/overview.md` апстрим-проекта, базовая clean-room C++-декомпиляция оригинального бинарника строилась связкой координатора и воркеров на **Claude Opus 5.5**, а на более ранних этапах — агентами **Sol / Fable / Luna / Opus 5**.
  - Специфические для Parhelio доработки — режим раздельных экранов `SeparateGamePad` (`DualScreen`), апскейл `720p → 1080p` с AMD CAS и независимый 2P-звук Miles/AX — реализованы в **OpenAI Codex** (`gpt-6-luna`, `gpt-6.2-sol`).
- **Buckshot Roulette — финальный релизный цикл (18–28 ноября → `Build 116` 27 ноября → `Build 127 / v55` 7 декабря):** доведение до релизной версии в **OpenAI Codex** (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.2-sol`): добавлены локальный мультиплеер `1v1`, тактильная отдача VPAD/WPAD и воспроизведение звуков через встроенный `3 кГц` ADPCM-динамик Wii Remote.
- **Сайт, документация и Parhelio Launcher (22–27 ноября):** первичная публикация площадки под именем **REAL // LAB** с последующим ребрендингом в **Parhelio** (`27 ноября 2026`); разработка лаунчера на Rust + Tauri v2, двухконтурных зеркал `SmartMirror` (Cloudflare R2 + Cloud.ru) и документации Docusaurus в связке **OpenAI Codex** (`gpt-6.2-sol`, `gpt-6.2-astra`) и **Antigravity**.
- **Animal Crossing: New Horizons Wii U (25 ноября → Wave 9 `27 ноября` → Wave Q10.5 `10 декабря` → Wave W.10.5-safe `18 декабря`):** статическая рекомпиляция Switch `v1.0.0` `AArch64 → PPC32` в связке **OpenAI Codex** (`gpt-6.1-sol`, `gpt-6.2-astra`), **Claude** и **Antigravity**. В релизе **Wave W.10.5-safe** реализовано `2 278` нативных C HLE и `7 459` шейдеров GX2, устранены SMP-гонки в прологе, SaveMgr и аудио, выделен отдельный переиспользуемый тулкит [switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp), а пакет собирается локально из пользовательской копии Switch `v1.0.0` через `ACNH Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3`; 37-минутный прогон на розничной Wii U показал **`18.7–21.8 FPS`** при `0` вылетов.
- **AsiWin (`w11`, декабрь 2026 → `HEAD f107c09` `16 декабря 2026`):** открытый clean-room проект ([github.com/Nikita56792/asiwin](https://github.com/Nikita56792/asiwin), source-only без опубликованного `.dmg`) для нативного bare-metal запуска немодифицированной Windows 11 Pro ARM64 (`26300`) на Apple Silicon, построенный по методологии **HASE + SDD** в многоагентных сессиях **OpenAI Codex**, **Claude Code** и **Antigravity**. От первичного живого bring-up на MacBook Air M2 (`T8112` / Wave 32) проект вышел на основную live-verified платформу **MacBook Air 15" M4 (`T8132` / `Mac16,13`)**: Quiet RELEASE EDK2 UEFI (`PcdAsiWinQuietBoot` + stateless `AsiWinHvcSerialPortLib`, **`14.5 с`** cold boot, `0` ошибок PnP), `10` in-repo WDK ARM64 + `3` патченных Borealis/Glass драйвера (`AppleAgxWddm 0.1.895.14`, `AppleAne 2.0.7.2` MCDM NPU 0, `AppleIsp 1.0.0.22` AVStream) + `8` Mesa/Aurora ARM64X UMD, **Wave 11** (42-bit AGX3 G16G 3D, DirectScanout/MPO3, 66× GPU submit, Pure-UMA VRAM, Direct ICC vGIC), **Wave 12** (ANS2 LBA-firewall + compacted virtual GPT, 64 MiB ChaCha20-Poly1305 Vault, DART lockdown, 16 KiB `W^X`, fTPM 2.0 CRB + Secure Boot + Auth NVRAM `0xC6000040`, 4 MiB RAMOOPS `0xC6000041`, Ed25519 A/B `0xC6000042`) и **Wave 13** (`FEAT_NV2` 4K→16K Shadow Stage-2, резерв `VMID 0`, `ICH_LR0..7_EL2` мультиплексор, `HVC 0xC6000043`) под контролем **`23` контрактов `tools/verify_specs.py`** (`specs/platform_abi.json`).
- **Epidaurus `0.2.0` — декабрьское обновление (`17 декабря 2026`):** добавлен Metal GPU compute-конвейер Dolby Vision Profile 5 (`IPTPQc2 → LMS → BT.2020 PQ`), выполнен переход на чистую сборку `LGPL-3.0-or-later` FFmpeg `9.0.2` (`0` GPL-библиотек), пересобран портативный образ `Epidaurus-0.2.0.dmg` (`26.9 МБ`) и пройдено `103 / 103` теста `cargo test --release`.
- **Kraken `0.4.0` — релиз Open Core (`17 декабря 2026`):** оформлено разделение **Open Core** (`core/` + CLI `kraken`, `nfs/` `kraken-nfs`, `bench/`, `docs/` под `Apache-2.0`; `kext/` под 100% BSD `BSD-3-Clause` / `BSD-2-Clause`; настольное приложение `Kraken.app` и `.pkg` под проприетарной лицензией `LICENSE-COMMERCIAL.txt` с бесплатными бинарными сборками для личного использования). Выпущен **`KrakenFS.kext` `build 13`** с clean-room переписыванием `fuse_locking.c` и `fuse_nodehash.{h,c}` поверх публичных KPI macOS (`246/246` KPI, `0` APSL-2.0 / Apple DTS / `libfuse`); GPL-зависимость `jpegxl-sys` заменена на пермиссивный стек `jxl-codec-sys 0.2.1` + `libjxl 0.13.0`, удалён устаревший LGPL-прототип `fuse/`, пересобран `Kraken-0.4.0.pkg` (`10.2 МБ`, `10 743 471 Б`, `minos 14.0`, `codesign --verify --deep --strict`, SHA-256 `d2982975...`) с 60 КБ `THIRD_PARTY_NOTICES.txt`; пройдены `303` автотеста (`0` ошибок) + `79/79` crash/full-disk сценариев + `246/246` KPI.
- **Parhelio Launcher `v1.5.1` и 4 автономных сборщика (`18 декабря 2026`):** все прямые загрузки готовых WUP/WUHB-архивов полностью удалены с сайта, из документации и из лаунчера. Единый лаунчер ([parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher)) и 4 индивидуальных автономных сборщика ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)) построены поверх чистого Rust-движка локальной сборки из пользовательских копий (`src-tauri/src/byoa/`: `VirtualSource`, патчер BPS1/VCDIFF, `wuhb.rs` и `rayon`-параллельный `wup_pack.rs`) и выпускаются под macOS (`arm64.dmg`), Windows (`x64.exe`) и Linux (`x64.AppImage`, `x64.deb`).
- **Parhelio Launcher `v1.5.2` и ACNH Kit `1.5.2` (`21 декабря 2026`):** исправлена генерация `bootMovie.h264` в ACNH Kit `1.5.2` (`W.10.5-safe-nolog`), устраняющая ошибку Wii U `157-9999`, добавлена поддержка SD-карт на 8 ГБ, исправлен порядок записей FST и добавлена некешируемая криптографическая проверка обратного чтения в *Minecraft*, а в *Buckshot Roulette* и *Slime Rancher* добавлены некешируемая проверка чтения и очистка метафайлов macOS `._*`.
- **Parhelio Launcher `v1.5.3`, 4 автономных сборщика и Slime Rancher `v46` (`21 декабря 2026`):** выпущена сборка *Slime Rancher* `v46 NoLog` (`962 473 700` Б / `917.9 МиБ`, SHA-256 `689e5550...`), устраняющая периодическое бесконечное зависание после логотипа Monomi Park на реальной Wii U (`0/0 = NaN` в `CompanyLogoScene::Update()` State 5 при `splashFadeInWaitTime = 0.0f` и `Time.deltaTime == 0`) и возвращающая логотип «Slime Rancher» на экран загрузки (ожидание 3 VSync-кадров в `StandaloneStart` до синхронной загрузки `MainMenu`); лаунчер и все 4 автономных сборщика обновлены до `v1.5.3` с сохранением всех исправлений `v1.5.2`.

---

## 2. Матрица проектов: сроки, стек, модели ИИ и гейты верификации

| Проект | Период и ключевые вехи | Технологический стек | ИИ-модели и агентные среды | Автоматические гейты верификации |
| :--- | :--- | :--- | :--- | :--- |
| **[Buckshot Roulette](/games/buckshot-roulette/)** | 8 апр — 18 июл 2026 (рантайм 60 FPS); 18–28 ноя → `Build 116` (27 ноя) → `Build 127 / v55` (7 дек) | `gd2cpp-wiiu`, C++20-корутины (`379` менеджеров), `28` шейдеров GX2, `AXAudioEngine`, IMA-ADPCM, Wii Remote `3 кГц` ADPCM | Апр–июл: Gemini CLI, ChatGPT/Codex, Claude Code (`claude-sonnet-4-5`, `Session.md` «1:1 Prod, No MVP»); Ноя–дек: OpenAI Codex (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.2-sol`) | Санитайзеры `ASan` / `UBSan` на хосте, `693` контрольных сэмпла кривых анимации/физики, криптографическая проверка WUP (`AES` / `TMD` / `H0–H3`), прогоны в Cemu и на Wii U |
| **[Kraken](/mac/kraken/)** | 14 сен 2026 — н.в. (live с 16 сен: `85` дней на `build 12`; kext `builds 1–13`; Open Core `0.4.0`: 17 дек 2026) | Open Core: Rust (`Apache-2.0`: `kraken-core`, `redb`, FastCDC, BLAKE3, LZ4/Zstd, `jxl-codec-sys 0.2.1` / `libjxl 0.13.0`, Reed-Solomon, NFSv3 loopback), `KrakenFS.kext` `build 13` (`BSD-3-Clause` / `BSD-2-Clause`, `arm64e`), проприетарное `Kraken.app` (SwiftUI) | Многоагентные сессии CLI/IDE (Codex, Claude Code, Antigravity) с жёсткой изоляцией ядра от логики хранилища | `303` автотеста (`0` ошибок), `79/79` crash/full-disk сценариев, `246/246` проверок KPI, `0` GPL/LGPL/APSL, `codesign --verify --deep --strict`, побайтовый scrub `85` дней на реальном томе (`build 12`, `469.17 ГБ → 180.73 ГБ`, `2.60×`, `0` потерь) |
| **[Epidaurus](/mac/epidaurus/)** | 20 окт — 22 ноя 2026 (`v0.2.0`) → обновление 17 дек 2026 | Rust + LGPL FFmpeg 9.0.2 + C ABI, SwiftUI / AppKit, VVdeC (H.266), Dolby Vision Profile 5 Metal, Dolby Atmos TrueHD → HRTF / 7.1.4, `libtorrent 2.1.2` | CLI/IDE-агенты для C ABI, конвейера декодирования, Metal-шейдеров и UI SwiftUI | `103 / 103` `cargo test --release`, профилирование M4 Max (HEVC HDR10 `473.8 fps`, AV1 `418.1 fps`, VVC `302 / 167 fps`), `0.0 мс` дрейф A/V, `codesign --verify --deep --strict`, `0` GPL dylibs и `0` утечек `/opt/homebrew` |
| **[Slime Rancher](/games/slime-rancher/)** | 11–28 ноя → `v42` (27 ноя) → `v45 NoLog` (7 дек) → `v46 NoLog` (21 дек) | Unity `2017.1 → 5.6.5p4` Full-AOT (`50 736` методов), `4 184` шейдера GX2, `slime_wiiu.rpl` (Paired Singles Core 2) | Агентная автоматизация миграции ассетов, шейдерного пайплайна и нативного `.rpl` | Контроль 100% Full-AOT без JIT-фолбэков, криптографическая проверка WUP (`AES` / `TMD` / `H0–H3`), профилирование памяти MEM1/MEM2 на консоли |
| **[Subnautica](/games/subnautica/)** | 13–24 ноя 2026 (`R&D v18`) | Unity `5.6.5p4` Full-AOT (`45 582` метода), `5 600` шейдеров GX2, Single-RT WBOIT, `fmodstudio.rpl` | OpenAI Codex (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`) | Сборка Full-AOT, проверка линковки `.rpl` и криптографии WUP (`AES` / `TMD` / `H0–H3`), раздельные стендовые замеры Cemu и Wii U |
| **[Minecraft: Wii U Edition](/games/minecraft/)** | 18–22 ноя → обновление 7 дек (`Update v688`) | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p`, 2P Miles/AX | Апстрим (по `docs/overview.md`): **Claude Opus 5.5** координатор/воркеры и ранние **Sol / Fable / Luna / Opus 5**; Parhelio: OpenAI Codex (`gpt-6-luna`, `gpt-6.2-sol`) | Статический сканер `crscan.py` (безопасность JIT-перекомпиляции Cemu по регистрам CR), валидация WUP (`AES` / `TMD` / `H0–H3`), тесты `.wuhb` и WUP на Wii U |
| **[Parhelio Site, Wiki & Launcher](/infrastructure/parhelio-launcher/)** | 22–27 ноя → `v1.2.4` (16 дек) → `v1.5.1` (18 дек) → `v1.5.2` → `v1.5.3` + 4 Standalone Builders (21 дек 2026; старт REAL // LAB → ребрендинг Parhelio 27 ноя) | React/Vite, Docusaurus (RU/EN), Rust + Tauri v2 (`v1.5.3`: чистый Rust-движок локальной сборки из копий игр `byoa/`, автономные сборщики `parhelio-builders`, расшифровка WUP), `SmartMirror` (Cloudflare R2 + Cloud.ru + Yandex OS) | OpenAI Codex (`gpt-6.2-sol`, `gpt-6.2-astra`) + Antigravity | Сборка `tsc --noEmit && vite build && docusaurus build`, проверка SHA-256 `.ppack` и локальной сборки `byoa/`, тесты `decrypt.rs` на реальных WUP, проверка ссылок и локалей, контроль CORS и `HEAD`-проб зеркал |
| **[Animal Crossing: NH](/games/animal-crossing/)** | 25 ноя → Wave 9 (27 ноя) → **Wave W.10.5-safe** (18 дек 2026, BYOA) | Статическая рекомпиляция Switch `v1.0.0` `AArch64 → PPC32`, `13` модулей Cafe OS, `2 278` C HLE, `7 459` шейдеров GX2, тулкит `switch-wiiu-recomp` | OpenAI Codex (`gpt-6.1-sol`, `gpt-6.2-astra`) + Claude + Antigravity | Дифференциальные тесты `Unicorn` с допуском `0 ULP` для HLE, `10/10` бинарных контрактов, криптография WUP, 37-минутный прогон на розничной Wii U (`18.7–21.8 FPS`, `0` вылетов) |
| **[AsiWin (`w11`)](/macwin/architecture/)** | Дек 2026: M2 `T8112` (Wave 32) → **M4 `T8132` Wave 11–13** (`HEAD f107c09`, 16 дек 2026, `14.5 с` cold boot, `0` PnP ошибок; source-only) | EL2 `m1n1` + `hypervisor/el2_security/` (Wave 12–13), EDK2 `AsiWinPkg` (Quiet RELEASE), `asi-acpigen` (7 SoC), `10` in-repo WDK ARM64 + `3` Borealis/Glass (`AppleAgxWddm 0.1.895.14`, `AppleAne 2.0.7.2`, `AppleIsp 1.0.0.22`) + `8` Mesa/Aurora ARM64X UMD + `AsiWinAgent 1.1.1` / `AsiKbdBacklight` / `AsiWinHealthSvc` | Многоагентные сессии CLI/IDE (OpenAI Codex, Claude Code, Antigravity) по методологии HASE + SDD | `23/23` кросс-слойных контракта `tools/verify_specs.py` (`specs/hardware_contracts.json` + `specs/platform_abi.json`), freestanding C11 `ASan`/`UBSan` + `evil_guest_test`, `iasl -d` (7 SoC), `qemu-watari`/`tcg-el2`, живой стенд M2/M4 (Wave 12/13 multi-reboot soak в процессе) |

---

## 3. Почему многоагентная разработка сработала на bare-metal коде

Обычный опыт применения языковых моделей к системному коду (PowerPC 32-bit, расширения ядра macOS, статические рекомпиляторы) часто заканчивается скрытой порчей памяти, галлюцинацией ABI и регрессиями. В проектах Parhelio этот класс отказов системно подавлялся не «подбором удачных промптов», а **разделением ответственности между человеком, агентами и детерминированными автоматическими гейтами**.

```mermaid
flowchart LR
    Human["Инженер (человек)\nАрхитектура, бюджеты RAM/eDRAM,\nреальные дампы и постановка инвариантов"]
    Spec["Спецификация и ограничения\n(Session.md, ABI-контракты)"]
    Agents["ИИ-воркеры реализации\n(Codex / Claude Code / Antigravity:\nперенос, генерация HLE, шейдеры, kext, EL2/WDK)"]
    Gates["Автоматические гейты верификации\n(Unicorn 0-ULP, 10/10 контрактов, crscan.py,\nASan/UBSan, WUP crypto, 303+79 тестов, 246 KPI,\n23 контракта verify_specs.py)"]
    HW["Физическое железо\n(Nintendo Wii U,\nMac Apple Silicon)"]

    Human --> Spec
    Spec --> Agents
    Agents --> Gates
    Gates -->|"Отказ гейта: точный лог ошибки"| Agents
    Gates -->|"Все проверки пройдены"| HW
    HW -->|"Телеметрия, дампы падений, FPS, трассы"| Human
```

### Ключевые инженерные механизмы контура

1. **Человек удерживает архитектуру, ограничения железа и верификацию на стенде.**
   Выбор метода портирования (C++20-трансляция против Full-AOT или статической рекомпиляции), декомпозиция по бюджетам MEM1 (`32 МБ`) / MEM2 (`1 ГБ`) и снятие живых логов с физической Wii U и Mac Apple Silicon выполняются вручную. Агенты не «угадывают» поведение консоли — они получают конкретные трассы исключений, таблицы адресов и проверяемые инварианты.
2. **Детерминированные автоматические гейты вместо ручного чтения тысяч строк.**
   Каждый критичный проект опирается на собственный независимый оракул корректности:
   - **Animal Crossing: NH:** дифференциальное тестирование HLE-функций против эмулятора `Unicorn` с нулевым допуском отклонения (`0 ULP`) и матрица из `10/10` бинарных контрактов, исключающих рассинхронизацию ABI между `AArch64` и `PPC32`.
   - **Minecraft: Wii U Edition:** сканер `crscan.py`, автоматически выявляющий паттерны регистров условий `CR`, способные нарушить работу JIT-перекомпилятора Cemu, и проверка криптографической структуры WUP.
   - **Buckshot Roulette:** прогоны на хосте под `ASan`/`UBSan` и сверка `693` контрольных сэмплов кривых против оригинального движка, предотвращающая дрейф таймингов и физики.
   - **Упаковка WUP для всех портов Wii U:** независимая криптографическая верификация `AES-CBC`, `TMD` и дерева хешей `H0–H3` до заливки образа на консоль и зеркала.
   - **Kraken:** `303` автотеста (`0` ошибок), `79/79` сценариев аварийного завершения и заполнения диска (`crash/full-disk`) с проверкой целостности `redb`/сегментов и `246/246` проверок KPI для `KrakenFS.kext` `build 13`, подкреплённые `85`-дневным живым scrub-прогоном на рабочем томе (`build 12`) с `0` потерянных файлов.
   - **AsiWin (`w11`):** единый источник правды (`specs/hardware_contracts.json` + `specs/platform_abi.json`) и **`23` машинные проверки `tools/verify_specs.py`**, охватывающие все `10` канонических INF (DCH / `PnpLockdown = 1`), нулевой дрейф wire-ABI и реестра HVC (`0xC6000000..0xC6000043`), паритет EDK2 `DSC ↔ FDF` и порядок `APRIORI DXE`, запрет FPU/heap/опасных C-вызовов в драйверах ядра и `hypervisor/el2_security/`, жёсткую защиту USB-C Port 0 и PMU, а также инварианты Wave 12/13 (`ASISIG00`, резерв `VMID 0` за AGX UAT и `16K`/`4K` `W^X` для `FEAT_NV2`), дополненные хост-тестами `ASan`/`UBSan` и симуляцией `evil_guest_test`.
3. **Узкие специализированные сессии и смена моделей по задаче.**
   Крупные изменения не выполняются в одном неструктурированном чате: задачи делятся на изолированные волны (Wave-циклы в ACNH и AsiWin, отдельные сборки kext в Kraken) с фиксацией текущего состояния в файлах спецификаций (`Session.md`, `specs/platform_abi.json` и бинарных контрактах). Когда инструмент или модель упирается в предел контекста или точности, работа передаётся другой модели поверх уже формализованных тестов — без потери верифицируемого прогресса.
4. **Обязательное замыкание цикла на физическом оборудовании.**
   Прохождение хостовых тестов и эмуляторов (Cemu, `qemu-watari`) рассматривается лишь как допуск к стенду, но не как финальный результат. Окончательный статус каждой вехи (например, `18.7–21.8 FPS` за 37-минутный прогон без вылетов в ACNH `Wave W.10.5-safe` на розничной Wii U, `builds 1–13` `KrakenFS.kext` на Apple Silicon, `14.5 с` Quiet RELEASE cold boot и `0` ошибок PnP в AsiWin на MacBook Air M4 `Mac16,13`) подтверждается исключительно на реальном железе.

---

## 4. Итоги и границы применимости

Опыт Parhelio за 15 месяцев показывает, что многоагентная разработка с современными кодовыми моделями позволяет одиночному инженеру вести параллельно несколько проектов уровня системного ПО и консольного портирования — **при условии, что стоимость ошибки компенсирована автоматическими оракулами**. Там, где формального гейта ещё нет (например, редкая гонка в драйвере или аппаратная аномалия на реальной консоли), скорость по-прежнему определяется физическим стендом, трассировкой и инженерным анализом первопричин.
