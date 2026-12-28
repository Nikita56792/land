---
id: intro
slug: /
title: "Инженерная документация Parhelio"
sidebar_label: "Введение и карта знаний"
sidebar_position: 1
description: "Центральная техническая база знаний Parhelio: архитектура Nintendo Wii U, разборы всех 5 портов игр, Parhelio Launcher, автономные сборщики и инфраструктура зеркал."
---

# Инженерная документация Parhelio

Настоящий раздел представляет собой центральную техническую базу знаний проектов **Parhelio**. Документация охватывает три взаимосвязанных направления: аппаратную архитектуру и методы переноса игр на **Nintendo Wii U** (Cafe OS / PowerPC Espresso / Latte GX2), разбор всех пяти портов Wii U, а также клиентскую и серверную инфраструктуру доставки сборочных инструментов (**Parhelio Launcher**, автономные сборщики и двухконтурные зеркала).

---

## Назначение и редакционные принципы

Документация ведётся в формате формального инженерного справочника и подчиняется четырём обязательным правилам:

1. **Привязка к исходному коду и артефактам сборки.** Все указанные имена модулей, флаги компилятора, IPC-команды, конфигурации DNS/CORS и размеры бинарников верифицированы напрямую по репозиториям, `Cargo.toml`, скриптам развёртывания и манифесту `public/launcher-catalog.json`.
2. **Отсутствие маркетинговых формулировок.** Вместо оценочных характеристик приводятся измеримые параметры: целевое и внутреннее разрешение рендера, бюджеты eDRAM MEM1 (`32 МБ`) и игровой MEM2 (`1 ГБ`), число AOT-методов и шейдеров, задержки проходов GPU и реальные показатели кадровой частоты.
3. **Разделение замеров Cemu и физической Wii U.** Для проектов в стадии R&D (`Subnautica`) показатели на эмуляторе Cemu и на физическом оборудовании Wii U фиксируются отдельно с явным описанием текущих узких мест.
4. **Независимая доставка инструментов и BYOA-политика.** Установочные образы `Parhelio Launcher` и автономных сборщиков, а также чистые патч-пакеты распространяются через облачные зеркала Parhelio (`parhelio-dl.s3.cloud.ru` для РФ/СНГ и `dl.parhelio.ru` для остального мира) с клиентским выбором маршрута `SmartMirror`. Готовые игровые архивы WUP/WUHB не распространяются — порты собираются локально из легальной копии игры пользователя.

---

## Карта разделов базы знаний

```mermaid
flowchart LR
    Root["Документация Parhelio"] --> WiiU["Платформа Wii U"]
    Root --> Games["5 портов игр Wii U"]
    Root --> Infra["Инфраструктура"]
    Root --> Hist["История и методология"]

    WiiU --> HW["Архитектура Wii U"]
    WiiU --> Meth["4 метода портирования"]

    Games --> MC["Minecraft (RedHills C++)"]
    Games --> BR["Buckshot Roulette (C++20)"]
    Games --> SR["Slime Rancher (Unity AOT)"]
    Games --> AC["Animal Crossing: NH (Recomp)"]
    Games --> SN["Subnautica (Unity AOT R&D)"]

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
| [Minecraft](/games/minecraft/) | C++-реконструкция под оригинальный ABI | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p` (`SeparateGamePad` по умолчанию), 2P аудио Miles/AX, предзагрузка DLC | [minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) | `Minecraft Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → `.wuhb`, WUP | Релиз (`Update v688`) |
| [Buckshot Roulette](/games/buckshot-roulette/) | Трансляция скриптов в нативный C++20-рантайм | `gd2cpp-wiiu` (`co_task.h`), `.blayout` / `OBPK`, `28` шейдеров GX2 (`CafeGLSL`), `AXAudioEngine` + IMA-ADPCM + динамик Wii Remote, вибрация, 1v1 | [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) | `Buckshot Roulette Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → `.wuhb`, WUP | Релиз (`Build 127 / v55`) |
| [Slime Rancher](/games/slime-rancher/) | Full-AOT Unity `5.6.5p4` + нативный SIMD `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`50 736` методов), `4 184` шейдера GX2, `slime_wiiu.rpl` (Paired Singles Core 2), WPVS, GCADPCM | [slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) | `Slime Rancher Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → WUP | Релиз (`v46`) |
| [Animal Crossing: NH](/games/animal-crossing/) | Switch v1.0.0 → Wii U | 13 модулей Cafe OS, 3-ядерный SMP, 2 278 C HLE, 7 459 шейдеров GX2 + FXAA 3.11 | [acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) · [switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) | `ACNH Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → WUP | Релиз (`Wave W.10.5`, 18.7–21.8 FPS на Wii U) |
| [Subnautica](/games/subnautica/) | Full-AOT Unity `5.6.5p4` + нативный `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`45 582` метода), `5 600` шейдеров GX2, Single-RT WBOIT, `fmodstudio.rpl` | *(внутренний R&D)* | Внутренний R&D (планируется адаптер BYOA) | R&D (`v18`) |

:::note Локальная сборка из пользовательской копии (BYOA) и форматы Wii U
Все порты собираются локально на компьютере пользователя из его собственной легальной копии игры с помощью **[Parhelio Launcher 1.5.3](/infrastructure/parhelio-launcher/)** или отдельных **[автономных сборщиков 1.5.3](https://github.com/Nikita56792/parhelio-builders)** (готовые WUP/WUHB-архивы на сайте не распространяются). Одномодульные порты на базе WUT (`Minecraft`, `Buckshot Roulette`) могут собираться в `.wuhb` для среды Aroma (`sd:/wiiu/apps/`) или в шифрованный пакет WUP Installer (`sd:/install/<Title>/`). Многомодульные порты на базе `Unity-master.rpx` и статической рекомпиляции требуют системного загрузчика динамических `.rpl` и собираются исключительно в формат WUP Installer (или расшифрованную папку для Cemu; на консоли требуется CFW с sigpatches).
:::

---

## Инфраструктура, доставка релизов, лаунчер и история

| Документ | Охват и ключевые компоненты |
| :--- | :--- |
| [Parhelio Launcher](/infrastructure/parhelio-launcher/) | Нативное настольное приложение на **Rust + Tauri v2** (`v1.5.3`, исходный код: [parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher), MIT) и 4 автономных сборщика по играм ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)): локальная BYOA-сборка портов из пользовательских копий игр, загрузка чистых патч-паков с двунаправленным failover, кроссплатформенный детектор SD/USB (`diskutil` на macOS), локальная упаковка `.wuhb` / WUP, расшифровка WUP для Cemu и CI-сборка под macOS / Windows / Linux (`.AppImage` и `.deb`). |
| [Зеркала и деплой](/infrastructure/mirrors-and-deploy/) | Топология двух независимых контуров (`parhelio.ru` на Yandex Object Storage + Cloud.ru `parhelio-dl.s3.cloud.ru` против `global.parhelio.ru` на Cloudflare Workers + R2 `dl.parhelio.ru`), алгоритм `SmartMirror`, политика `Cache-Control` и CORS, публикация настольных установщиков и чистых BYOA-пакетов и прямой деплой без зависимости от GitHub. |
| [История создания и ИИ-модели](/history/creation-and-ai/) | Фактическая хронология Parhelio (сентябрь 2025 — декабрь 2026), применяемые ИИ-модели и агентные среды по каждому проекту, а также детерминированные автоматические гейты верификации (`Unicorn` 0-ULP, `crscan.py`, `ASan`/`UBSan`, WUP crypto). |

:::tip Поиск по техническим терминам
В шапке документации встроен локальный полнотекстовый индекс (`@easyops-cn/docusaurus-search-local`), поддерживающий русский и английский языки: можно искать напрямую по Title ID, именам `.rpl`, заголовкам HTTP, IPC-командам и флагам компиляции.
:::
