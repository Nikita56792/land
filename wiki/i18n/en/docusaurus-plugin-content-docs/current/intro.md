---
id: intro
slug: /
title: "Parhelio Engineering Documentation"
sidebar_label: "Introduction & Knowledge Map"
sidebar_position: 1
description: "Central technical knowledge base for Parhelio: Nintendo Wii U architecture, deep dives into all 5 game ports, Parhelio Launcher, standalone builders, and mirror infrastructure."
---

# Parhelio Engineering Documentation

This section serves as the central technical knowledge base for **Parhelio** projects. The documentation covers three interconnected areas: hardware architecture and game porting methodologies for **Nintendo Wii U** (Cafe OS / PowerPC Espresso / Latte GX2), deep dives into all five Wii U ports, and client/server build-tool delivery infrastructure (**Parhelio Launcher**, standalone builders, and dual-circuit mirrors).

---

## Purpose and Editorial Principles

The documentation is maintained as a formal engineering reference governed by four mandatory rules:

1. **Grounded in source code and build artifacts.** Every module name, compiler flag, IPC command, DNS/CORS configuration, and binary size is verified directly against the repositories, `Cargo.toml`, deployment scripts, and the `public/launcher-catalog.json` manifest.
2. **No marketing language.** Instead of qualitative claims, the docs report measurable parameters: target and internal render resolutions, eDRAM MEM1 (`32 MB`) and game MEM2 (`1 GB`) budgets, AOT method and shader counts, GPU pass latencies, and real frame-rate measurements.
3. **Strict separation of Cemu and physical Wii U benchmarks.** For R&D projects (`Subnautica`), measurements on the Cemu emulator and on physical Wii U hardware are recorded separately with explicit documentation of current bottlenecks.
4. **Independent tool delivery and BYOA policy.** `Parhelio Launcher` and standalone builder installers, along with clean patch packs, are distributed through Parhelio cloud mirrors (`parhelio-dl.s3.cloud.ru` for RU/CIS and `dl.parhelio.ru` for global traffic) with client-side `SmartMirror` route selection. Prebuilt WUP/WUHB game archives are not distributed — ports are built locally from the user's own legally owned game copy.

---

## Knowledge Base Map

```mermaid
flowchart LR
    Root["Parhelio Documentation"] --> WiiU["Wii U Platform"]
    Root --> Games["5 Wii U Game Ports"]
    Root --> Infra["Infrastructure"]
    Root --> Hist["History & Methodology"]

    WiiU --> HW["Wii U Architecture"]
    WiiU --> Meth["4 Porting Methodologies"]

    Games --> MC["Minecraft (RedHills C++)"]
    Games --> BR["Buckshot Roulette (C++20)"]
    Games --> SR["Slime Rancher (Unity AOT)"]
    Games --> AC["Animal Crossing: NH (Recomp)"]
    Games --> SN["Subnautica (Unity AOT R&D)"]

    Infra --> LN["Parhelio Launcher (Rust + Tauri v2)"]
    Infra --> MR["Mirrors, SmartMirror & Deploy"]

    Hist --> AI["Creation History & AI Models"]
```

---

## Nintendo Wii U Platform

Before reading individual game breakdowns, review the console hardware profile and the comparative analysis of the four porting pipelines in use:

| Document | Key Topics |
| :--- | :--- |
| [Wii U Architecture](/wiiu/hardware-architecture/) | Espresso CPU layout (3 PowerPC 750CL cores at `1.24 GHz`, asymmetric L2 `512 KB / 2 MB / 512 KB`, Paired Singles SIMD), Latte GX2 GPU (R600/R700, `32 MB` eDRAM MEM1), `1 GB` game MEM2, `120 MHz` AX DSP audio processor, GamePad DRC subsystem (`854×480`), and the Cafe OS executable model (`.rpx` / `.rpl`). |
| [Porting Methodologies](/wiiu/porting-methodologies/) | Engineering comparison of C++ reconstruction targeting the Green Hills ABI, GDScript-to-C++20 coroutine transpilation, Full-AOT Unity `5.6.5p4` porting, and static Switch AArch64 → PPC32 recompilation, with a tradeoff matrix and decision flowchart. |

---

## Wii U Ports Summary Matrix

| Project | Porting Methodology | Stack & Key Metrics | Source Code | Local Build (BYOA) & Output | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| [Minecraft](/games/minecraft/) | C++ reconstruction targeting original ABI | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p` (`SeparateGamePad` enabled by default), 2P Miles/AX audio, DLC preloading | [minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) | `Minecraft Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → `.wuhb`, WUP | Release (`Update v688`) |
| [Buckshot Roulette](/games/buckshot-roulette/) | Script transpilation to native C++20 runtime | `gd2cpp-wiiu` (`co_task.h`), `.blayout` / `OBPK`, `28` GX2 shaders (`CafeGLSL`), `AXAudioEngine` + IMA-ADPCM + Wii Remote speaker, rumble, 1v1 | [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) | `Buckshot Roulette Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → `.wuhb`, WUP | Release (`Build 127 / v55`) |
| [Slime Rancher](/games/slime-rancher/) | Full-AOT Unity `5.6.5p4` + native SIMD `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`50,736` methods), `4,184` GX2 shaders, `slime_wiiu.rpl` (Paired Singles Core 2), WPVS, GCADPCM | [slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) | `Slime Rancher Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → WUP | Release (`v46`) |
| [Animal Crossing: NH](/games/animal-crossing/) | Switch v1.0.0 → Wii U | 13 Cafe OS modules, 3-core SMP, 2,278 C HLEs, 7,459 GX2 shaders + FXAA 3.11 | [acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) · [switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) | `ACNH Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` → WUP | Release (`Wave W.10.5`, 18.7–21.8 FPS on Wii U) |
| [Subnautica](/games/subnautica/) | Full-AOT Unity `5.6.5p4` + native `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`45,582` methods), `5,600` GX2 shaders, Single-RT WBOIT, `fmodstudio.rpl` | *(internal R&D)* | Internal R&D (BYOA adapter planned) | R&D (`v18`) |

:::note Local Building (BYOA) and Wii U Output Formats
All ports are built locally on your computer from your own legally owned copy of the game using **[Parhelio Launcher 1.5.3](/infrastructure/parhelio-launcher/)** or the individual **[Standalone Builders 1.5.3](https://github.com/Nikita56792/parhelio-builders)** (prebuilt WUP/WUHB archives are not distributed on the website). Single-module WUT-based ports (`Minecraft`, `Buckshot Roulette`) can output either `.wuhb` for Aroma (`sd:/wiiu/apps/`) or an encrypted WUP Installer directory (`sd:/install/<Title>/`). Multi-module ports built on `Unity-master.rpx` or static recompilation rely on the system dynamic `.rpl` loader and output strictly WUP Installer packages (or decrypted folders for Cemu; retail Wii U requires CFW with sigpatches).
:::

---

## Infrastructure, Release Delivery, Launcher, and History

| Document | Scope & Core Components |
| :--- | :--- |
| [Parhelio Launcher](/infrastructure/parhelio-launcher/) | Native desktop app built with **Rust + Tauri v2** (`v1.5.3`, source: [parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher), MIT) plus 4 dedicated per-game standalone builders ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)): local BYOA port building from your own game copies, clean patch-pack downloads with bidirectional failover, cross-platform SD/USB detection (`diskutil` on macOS), local `.wuhb` / WUP packaging, WUP decryption for Cemu, and CI builds for macOS / Windows / Linux (`.AppImage` and `.deb`). |
| [Mirrors & Deployment](/infrastructure/mirrors-and-deploy/) | Dual-circuit topology (`parhelio.ru` on Yandex Object Storage + Cloud.ru `parhelio-dl.s3.cloud.ru` vs. `global.parhelio.ru` on Cloudflare Workers + R2 `dl.parhelio.ru`), `SmartMirror` selection, `Cache-Control` and CORS policies, desktop installer & clean BYOA pack hosting, and direct GitHub-independent deployment. |
| [History & AI Models](/history/creation-and-ai/) | Factual timeline of Parhelio (September 2025 – December 2026), AI models and coding agents used per project, and the deterministic verification gates (`Unicorn` 0-ULP, `crscan.py`, `ASan`/`UBSan`, WUP crypto) behind bare-metal Wii U delivery. |

:::tip Searching by Technical Terms
The documentation header includes a local full-text search index (`@easyops-cn/docusaurus-search-local`) supporting both Russian and English: you can search directly by Title ID, `.rpl` module names, HTTP headers, IPC commands, and compiler flags.
:::
