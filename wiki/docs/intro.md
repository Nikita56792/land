---
id: intro
slug: /
title: "Инженерная документация Parhelio"
sidebar_label: "Введение и карта знаний"
sidebar_position: 1
description: "Центральная техническая база знаний Parhelio: архитектура Nintendo Wii U, разборы всех 5 портов игр, 2 нативных приложений macOS, Parhelio Launcher и инфраструктуры зеркал."
---

# Инженерная документация Parhelio

Настоящий раздел представляет собой центральную техническую базу знаний проектов **Parhelio**. Документация охватывает четыре взаимосвязанных направления: аппаратную архитектуру и методы переноса игр на **Nintendo Wii U** (Cafe OS / PowerPC Espresso / Latte GX2), разбор всех пяти портов Wii U, архитектуру двух нативных приложений для **macOS (Apple Silicon)**, а также клиентскую и серверную инфраструктуру доставки релизов (**Parhelio Launcher** и двухконтурные зеркала).

---

## Назначение и редакционные принципы

Документация ведётся в формате формального инженерного справочника и подчиняется четырём обязательным правилам:

1. **Привязка к исходному коду и артефактам сборки.** Все указанные имена модулей, флаги компилятора, IPC-команды, конфигурации DNS/CORS и размеры бинарников верифицированы напрямую по репозиториям, `Cargo.toml`, скриптам развёртывания и манифесту `public/launcher-catalog.json`.
2. **Отсутствие маркетинговых формулировок.** Вместо оценочных характеристик приводятся измеримые параметры: целевое и внутреннее разрешение рендера, бюджеты eDRAM MEM1 (`32 МБ`) и игровой MEM2 (`1 ГБ`), число AOT-методов и шейдеров, задержки проходов GPU/ANE и реальные показатели кадровой частоты.
3. **Разделение замеров Cemu и физической Wii U.** Для проектов в стадии R&D (`Animal Crossing: New Horizons`, `Subnautica`) показатели на эмуляторе Cemu и на физическом оборудовании Wii U фиксируются отдельно с явным описанием текущих узких мест.
4. **Независимая доставка бинарников.** Все пользовательские установочные пакеты распространяются исключительно через облачные зеркала Parhelio (`parhelio-dl.s3.cloud.ru` для РФ/СНГ и `dl.parhelio.ru` для остального мира) с клиентским выбором маршрута `SmartMirror`. Ссылки на загрузку через GitHub Releases не используются.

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

    AsiWin --> AW["EL2 m1n1 + EDK2 + 7 драйверов"]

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

| Проект | Метод портирования | Стек и ключевые показатели | Исходный код | Формат поставки | Статус |
| :--- | :--- | :--- | :--- | :--- | :--- |
| [Minecraft](/games/minecraft/) | C++-реконструкция под оригинальный ABI | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p` (`SeparateGamePad` по умолчанию), 2P аудио Miles/AX, предзагрузка DLC | [minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) | `.wuhb` (`1.41 ГБ`), WUP `.zip` (`1.44 ГБ`) | Релиз (`Update v688`) |
| [Buckshot Roulette](/games/buckshot-roulette/) | Трансляция скриптов в нативный C++20-рантайм | `gd2cpp-wiiu` (`co_task.h`), `.blayout` / `OBPK`, `28` шейдеров GX2 (`CafeGLSL`), `AXAudioEngine` + IMA-ADPCM + динамик Wii Remote, вибрация, 1v1 | [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) | `.wuhb` (`303 МБ`), WUP `.zip` (`313 МБ`) | Релиз (`Build 127 / v55`) |
| [Slime Rancher](/games/slime-rancher/) | Full-AOT Unity `5.6.5p4` + нативный SIMD `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`50 736` методов), `4 184` шейдера GX2, `slime_wiiu.rpl` (Paired Singles Core 2), WPVS, GCADPCM | [slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) | Только WUP `.zip` (`918 МБ`) | Релиз WUP (`v45 NoLog`) |
| [Animal Crossing: NH](/games/animal-crossing/) | Switch v1.0.0 → Wii U | 13 модулей Cafe OS, 4 299 пар шейдеров GX2, 8 ступеней динамического разрешения | [acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) | Внутренний WUP | Wave Q10.5 · около 21–24 FPS на консоли |
| [Subnautica](/games/subnautica/) | Full-AOT Unity `5.6.5p4` + нативный `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`45 582` метода), `5 600` шейдеров GX2, Single-RT WBOIT, `fmodstudio.rpl` | *(внутренний R&D)* | Внутренний WUP (`9.2 ГБ`) | R&D (`v18`) |

:::note О форматах установки на Wii U
Одномодульные порты на базе WUT (`Minecraft`, `Buckshot Roulette`) публикуются в двух форматах: `.wuhb` для среды Aroma (`sd:/wiiu/apps/`) и шифрованный пакет WUP Installer (`sd:/install/<Title>/`). Многомодульные порты на базе `Unity-master.rpx` и статической рекомпиляции требуют системного загрузчика динамических `.rpl` и устанавливаются исключительно через WUP Installer GX2 или NUSspli (требуется CFW с sigpatches).
:::

---

## Сводная матрица приложений macOS (Apple Silicon)

Все приложения собираются под `arm64` macOS с прямым использованием системных подсистем (VideoToolbox, Metal, Core ML ANE, ScreenCaptureKit, NFSv3 loopback) без встраивания тяжёлых кроссплатформенных сред исполнения.

| Приложение | Версия и ОС | Стек | Ключевые подсистемы и метрики | Дистрибутив |
| :--- | :--- | :--- | :--- | :--- |
| [Epidaurus](/mac/epidaurus/) | `v0.2.0` · macOS 15+ | Rust + FFmpeg 9 + C ABI + SwiftUI / AppKit | Многопоточный декодер VVdeC H.266 (`302 FPS` NEON на 4K10), HDR10 / Dolby Vision в EDR, 16-канальный объектный Dolby Atmos TrueHD → Apple HRTF, HTDemucs 6-stem 3D upmix, прямой торрент-стриминг `libtorrent 2.1.2` | `Epidaurus-0.2.0.dmg` (`31 МБ`) |
| [Kraken](/mac/kraken/) | `v0.4.0` · macOS arm64 | Пользовательский демон хранения + NFSv3 loopback (+ опция kext build 12) + SwiftUI | Прозрачное сжатие (`2.1×–4.09×`) и BLAKE3-дедупликация без отключения SIP, Fast Compress (APFS), NFS `fast-unpack`, `boot-daemon`, чтение до `14–20 ГБ/с` за счёт распаковки в ОЗУ, побайтовая проверка целостности, Sunburst-карта тома и миграция «Free Up Space» | `Kraken-0.4.0.pkg` (`10.2 МБ`) |

---

## AsiWin — нативная загрузка Windows 11 ARM64 на Apple Silicon (R&D)

| Документ | Охват и ключевые компоненты |
| :--- | :--- |
| [Архитектура AsiWin](/macwin/architecture/) | Bare-metal стек запуска немодифицированной Windows 11 ARM64 на Apple Silicon (M1–M4 Max): тонкий EL2-гипервизор `unified-m1n1-win` (`vGICv3`, PSCI SMP, `VMID=1`, 30-бит blitter `0xc15`), прошивка EDK2 `AsiWinPkg` + генератор ACPI `asi-acpigen` (7 профилей SoC), 7 драйверов ARM64 WDK (`AppleAns`, `AppleInput`, `AppleAgx` + `AppleAgxVkIcd`, `AppleAudio`, `ApplePower`, `AppleWlanBt`, `AppleCamera`) и подтверждённые стендовые результаты на Apple M2 Air (`Mac14,2`, 8 ядер, 32.7 мин soak, 0 BugChecks). |

---

## Инфраструктура, доставка релизов, лаунчер и история

| Документ | Охват и ключевые компоненты |
| :--- | :--- |
| [Parhelio Launcher](/infrastructure/parhelio-launcher/) | Нативное настольное приложение на **Rust + Tauri v2** (`v1.0.0`): IPC-команды, 8-поточный HTTP Range загрузчик с живым failover между зеркалами, кроссплатформенный детектор SD/USB, потоковая распаковка WUP с защитой от Zip-Slip и `install/install/`, `sync_all()`, ad-hoc подпись macOS и матрица сборок CI. |
| [Зеркала и деплой](/infrastructure/mirrors-and-deploy/) | Топология двух независимых контуров (`parhelio.ru` на Yandex Object Storage + Cloud.ru `parhelio-dl.s3.cloud.ru` против `global.parhelio.ru` на Cloudflare Workers + R2 `dl.parhelio.ru`), алгоритм `SmartMirror`, политика `Cache-Control` и CORS, упаковка WUP в режиме Store (`zip -0 -r`) и прямой деплой без зависимости от GitHub. |
| [История создания и ИИ-модели](/history/creation-and-ai/) | Фактическая хронология Parhelio (сентябрь 2025 — 10 декабря 2026), применяемые ИИ-модели и агентные среды по каждому проекту, а также детерминированные автоматические гейты верификации (`Unicorn` 0-ULP, `crscan.py`, `ASan`/`UBSan`, `verify_specs.py`, WUP crypto, `303+79` тестов Kraken). |

:::tip Поиск по техническим терминам
В шапке документации встроен локальный полнотекстовый индекс (`@easyops-cn/docusaurus-search-local`), поддерживающий русский и английский языки: можно искать напрямую по Title ID, именам `.rpl`, заголовкам HTTP, IPC-командам и флагам компиляции.
:::
