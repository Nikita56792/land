---
id: intro
slug: /
title: "Инженерная документация Parhelio"
sidebar_label: "Введение и карта знаний"
sidebar_position: 1
description: "Центральная техническая база знаний Parhelio: архитектура Nintendo Wii U, разборы всех 5 портов игр, 2 нативных приложений macOS, открытого проекта AsiWin (Windows 11 ARM64 на Apple Silicon), Parhelio Launcher и инфраструктуры зеркал."
---

# Инженерная документация Parhelio

Настоящий раздел представляет собой центральную техническую базу знаний проектов **Parhelio**. Документация охватывает пять взаимосвязанных направлений: аппаратную архитектуру и методы переноса игр на **Nintendo Wii U** (Cafe OS / PowerPC Espresso / Latte GX2), разбор всех пяти портов Wii U, архитектуру двух нативных приложений для **macOS (Apple Silicon)**, открытый проект **AsiWin (Windows 11 ARM64 на Apple Silicon)**, а также клиентскую и серверную инфраструктуру доставки релизов (**Parhelio Launcher** и двухконтурные зеркала).

---

## Назначение и редакционные принципы

Документация ведётся в формате формального инженерного справочника и подчиняется четырём обязательным правилам:

1. **Привязка к исходному коду и артефактам сборки.** Все указанные имена модулей, флаги компилятора, IPC-команды, конфигурации DNS/CORS и размеры бинарников верифицированы напрямую по репозиториям, `Cargo.toml`, скриптам развёртывания и манифесту `public/launcher-catalog.json`.
2. **Отсутствие маркетинговых формулировок.** Вместо оценочных характеристик приводятся измеримые параметры: целевое и внутреннее разрешение рендера, бюджеты eDRAM MEM1 (`32 МБ`) и игровой MEM2 (`1 ГБ`), число AOT-методов и шейдеров, задержки проходов GPU/ANE и реальные показатели кадровой частоты.
3. **Разделение замеров Cemu и физической Wii U.** Для проектов в стадии R&D (`Subnautica`) показатели на эмуляторе Cemu и на физическом оборудовании Wii U фиксируются отдельно с явным описанием текущих узких мест.
4. **Независимая доставка инструментов и BYOA-политика.** Установочные образы настольных приложений (`Parhelio Launcher`, автономных сборщиков и приложений macOS) и чистые патч-пакеты распространяются через облачные зеркала Parhelio (`parhelio-dl.s3.cloud.ru` для РФ/СНГ и `dl.parhelio.ru` для остального мира) с клиентским выбором маршрута `SmartMirror`. Готовые игровые архивы WUP/WUHB не распространяются — порты собираются локально из легальной копии игры пользователя.

---

## Карта разделов базы знаний

```mermaid
flowchart LR
    Root["Документация Parhelio"] --> WiiU["Платформа Wii U"]
    Root --> Games["5 портов игр Wii U"]
    Root --> Mac["2 приложения macOS"]
    Root --> AsiWin["AsiWin (Windows 11 ARM64)"]
    Root --> Infra["Инфраструктура"]
    Root --> Hist["История и методология"]

    WiiU --> HW["Архитектура Wii U"]
    WiiU --> Meth["4 метода портирования"]

    Games --> MC["Minecraft (RedHills C++)"]
    Games --> BR["Buckshot Roulette (C++20)"]
    Games --> SR["Slime Rancher (Unity AOT)"]
    Games --> AC["Animal Crossing: NH (Recomp)"]
    Games --> SN["Subnautica (Unity AOT R&D)"]

    Mac --> EP["Epidaurus (Rust + FFmpeg)"]
    Mac --> KR["Kraken (NFSv3 + BLAKE3)"]

    AsiWin --> AW["AsiWin (EL2 + UEFI + Wave 11–13)"]

    Infra --> LN["Parhelio Launcher (Rust + Tauri v2)"]
    Infra --> MR["Зеркала, SmartMirror и деплой"]

    Hist --> AI["История создания и ИИ-модели"]
```

---

## Платформа Nintendo Wii U

Перед переходом к разборам конкретных игр рекомендуется изучить аппаратный профиль консоли и сравнительный анализ четырёх применяемых пайплайнов переноса:

| Документ | Ключевые темы |
| :--- | :--- |
| [Архитектура Wii U](/wiiu/hardware-architecture/) | Устройство CPU Espresso (3 ядра PowerPC 750CL `1.24 ГГц`, асимметричный L2 `512 КБ / 2 МБ / 512 КБ`, Paired Singles SIMD), GPU Latte GX2 (R600/R700, `32 МБ` eDRAM MEM1), `1 ГБ` игровой MEM2, аудиопроцессор AX DSP `120 МГц`, подсистема GamePad DRC (`854×480`) и исполняемая модель Cafe OS (`.rpx` / `.rpl`). |
| [Методы портирования](/wiiu/porting-methodologies/) | Инженерное сопоставление C++-реконструкции под ABI Green Hills, трансляции GDScript в C++20-корутины, Full-AOT переноса Unity `5.6.5p4` и статической рекомпиляции Switch AArch64 → PPC32 с матрицей компромиссов и схемой выбора. |

---

## Сводная матрица портов Wii U

| Проект | Метод портирования | Стек и ключевые показатели | Исходный код | Сборка (BYOA) и формат вывода | Статус |
| :--- | :--- | :--- | :--- | :--- | :--- |
| [Minecraft](/games/minecraft/) | C++-реконструкция под оригинальный ABI | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p` (`SeparateGamePad` по умолчанию), 2P аудио Miles/AX, предзагрузка DLC | [minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) | `Minecraft Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → `.wuhb`, WUP | Релиз (`Update v688`) |
| [Buckshot Roulette](/games/buckshot-roulette/) | Трансляция скриптов в нативный C++20-рантайм | `gd2cpp-wiiu` (`co_task.h`), `.blayout` / `OBPK`, `28` шейдеров GX2 (`CafeGLSL`), `AXAudioEngine` + IMA-ADPCM + динамик Wii Remote, вибрация, 1v1 | [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) | `Buckshot Roulette Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → `.wuhb`, WUP | Релиз (`Build 127 / v55`) |
| [Slime Rancher](/games/slime-rancher/) | Full-AOT Unity `5.6.5p4` + нативный SIMD `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`50 736` методов), `4 184` шейдера GX2, `slime_wiiu.rpl` (Paired Singles Core 2), WPVS, GCADPCM | [slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) | `Slime Rancher Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → WUP | Релиз (`v45 NoLog`) |
| [Animal Crossing: NH](/games/animal-crossing/) | Switch v1.0.0 → Wii U | 13 модулей Cafe OS, 3-ядерный SMP, 2 278 C HLE, 7 459 шейдеров GX2 + FXAA 3.11 | [acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) · [switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) | `ACNH Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → WUP | Релиз (`Wave W.10.4-safe`, 18.7–21.8 FPS на Wii U) |
| [Subnautica](/games/subnautica/) | Full-AOT Unity `5.6.5p4` + нативный `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`45 582` метода), `5 600` шейдеров GX2, Single-RT WBOIT, `fmodstudio.rpl` | *(внутренний R&D)* | Внутренний R&D (планируется адаптер BYOA) | R&D (`v18`) |

:::note Локальная сборка из пользовательской копии (BYOA) и форматы Wii U
Все порты собираются локально на компьютере пользователя из его собственной легальной копии игры с помощью **[Parhelio Launcher 1.5.1](/infrastructure/parhelio-launcher/)** или отдельных **[автономных сборщиков 1.5.1](https://github.com/Nikita56792/parhelio-builders)** (готовые WUP/WUHB-архивы на сайте не распространяются). Одномодульные порты на базе WUT (`Minecraft`, `Buckshot Roulette`) могут собираться в `.wuhb` для среды Aroma (`sd:/wiiu/apps/`) или в шифрованный пакет WUP Installer (`sd:/install/<Title>/`). Многомодульные порты на базе `Unity-master.rpx` и статической рекомпиляции требуют системного загрузчика динамических `.rpl` и собираются исключительно в формат WUP Installer (или расшифрованную папку для Cemu; на консоли требуется CFW с sigpatches).
:::

---

## Сводная матрица приложений macOS (Apple Silicon)

Все приложения собираются под `arm64` macOS на Rust и Swift с прямым использованием системных подсистем (VideoToolbox, Metal, CoreAudio, NFSv3 loopback) без встраивания тяжёлых кроссплатформенных сред исполнения.

| Приложение | Версия и ОС | Стек | Ключевые подсистемы и метрики | Дистрибутив |
| :--- | :--- | :--- | :--- | :--- |
| [Epidaurus](/mac/epidaurus/) | `v0.2.0` · macOS 15+ | Rust + LGPL FFmpeg 9.0.2 + C ABI + SwiftUI / AppKit | Многопоточный декодер VVdeC H.266 (`302 FPS` NEON на 4K10), HDR10 и Dolby Vision Profile 5 (Metal GPU compute) в EDR, 16-канальный объектный Dolby Atmos TrueHD → Apple HRTF / 7.1.4, HTDemucs 6-stem 3D upmix, прямой торрент-стриминг `libtorrent 2.1.2` | `Epidaurus-0.2.0.dmg` (`26.9 МБ`) |
| [Kraken](/mac/kraken/) | `v0.4.0` · macOS 14+ arm64 (Open Core) | Open Core: `Apache-2.0` ядро/NFS + `BSD-3-Clause` `KrakenFS.kext` build 13 + проприетарное `Kraken.app` (SwiftUI) | Прозрачное сжатие (`2.1×–4.09×`) и BLAKE3-дедупликация без отключения SIP, Fast Compress (APFS), NFS `fast-unpack`, `boot-daemon`, чтение до `14–20 ГБ/с` за счёт распаковки в ОЗУ, `jxl-codec-sys` + `libjxl 0.13.0`, `0` GPL/LGPL/APSL, побайтовая проверка целостности, Sunburst-карта тома и миграция «Free Up Space» | `Kraken-0.4.0.pkg` (`10.2 МБ`) |

---

## AsiWin (Windows 11 ARM64 на Apple Silicon)

| Проект | Целевые платформы | Архитектура и ключевые вехи (Wave 11–13) | Исходный код | Статус |
| :--- | :--- | :--- | :--- | :--- |
| [AsiWin (MacWin)](/macwin/architecture/) | **M4 `T8132`** (`Mac16,13`, основная) · **M2 `T8112`** (`Mac14,2`, Wave 32) · staged: M4 Max `T6041` / M4 Pro `T6040` / M1 `T8103` / M2 Pro & Max | Тонкий EL2-гипервизор (`m1n1` + `hypervisor/el2_security/`), Quiet RELEASE EDK2 UEFI (`14.5 с` cold boot на M4, `0` ошибок PnP), `10` in-repo WDK ARM64 + `3` Borealis/Glass драйвера (`AppleAgxWddm 0.1.895.14`, `AppleAne 2.0.7.2`, `AppleIsp 1.0.0.22`) + `8` Mesa/Aurora ARM64X UMD; **Wave 11** (42-bit AGX3 G16G 3D, DirectScanout/MPO3, 66× submit, Pure-UMA, Direct ICC vGIC), **Wave 12** (ANS2 LBA-firewall + virtual GPT, 64 MiB AEAD Vault, DART/`W^X`, fTPM 2.0/Secure Boot/Auth NVRAM `0xC6000040`, RAMOOPS `0xC6000041`, Ed25519 A/B `0xC6000042`), **Wave 13** (`FEAT_NV2` 4K→16K Shadow Stage-2, резерв `VMID 0`, `ICH_LR` mux, `0xC6000043`), `23` контракта `verify_specs.py` | [Nikita56792/asiwin](https://github.com/Nikita56792/asiwin) (MIT / BSD-2-Clause-Patent / GPL-2.0-or-later OR MIT; clean-room, source-only) | Live-verified на M4 `T8132` и M2 `T8112`; Wave 12/13 multi-reboot soak в процессе; готовый `.dmg`-установщик не опубликован |

---

## Инфраструктура, доставка релизов, лаунчер и история

| Документ | Охват и ключевые компоненты |
| :--- | :--- |
| [Parhelio Launcher](/infrastructure/parhelio-launcher/) | Нативное настольное приложение на **Rust + Tauri v2** (`v1.5.1`, исходный код: [parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher), MIT) и 4 автономных сборщика по играм ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)): локальная BYOA-сборка портов из пользовательских копий игр, загрузка чистых патч-паков с двунаправленным failover, кроссплатформенный детектор SD/USB (`diskutil` на macOS), локальная упаковка `.wuhb` / WUP, расшифровка WUP для Cemu и CI-сборка под macOS / Windows / Linux (`.AppImage` и `.deb`). |
| [Зеркала и деплой](/infrastructure/mirrors-and-deploy/) | Топология двух независимых контуров (`parhelio.ru` на Yandex Object Storage + Cloud.ru `parhelio-dl.s3.cloud.ru` против `global.parhelio.ru` на Cloudflare Workers + R2 `dl.parhelio.ru`), алгоритм `SmartMirror`, политика `Cache-Control` и CORS, публикация настольных установщиков и чистых BYOA-пакетов и прямой деплой без зависимости от GitHub. |
| [История создания и ИИ-модели](/history/creation-and-ai/) | Фактическая хронология Parhelio (сентябрь 2025 — декабрь 2026), применяемые ИИ-модели и агентные среды по каждому проекту, а также детерминированные автоматические гейты верификации (`Unicorn` 0-ULP, `crscan.py`, `ASan`/`UBSan`, WUP crypto, `303+79` тестов и `246` KPI Kraken, `23` контракта `verify_specs.py` AsiWin). |

:::tip Поиск по техническим терминам
В шапке документации встроен локальный полнотекстовый индекс (`@easyops-cn/docusaurus-search-local`), поддерживающий русский и английский языки: можно искать напрямую по Title ID, именам `.rpl`, заголовкам HTTP, IPC-командам и флагам компиляции.
:::
