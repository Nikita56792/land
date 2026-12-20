---
id: intro
slug: /
title: "Parhelio Engineering Documentation"
sidebar_label: "Introduction & Knowledge Map"
sidebar_position: 1
description: "Central technical knowledge base for Parhelio: Nintendo Wii U architecture, deep dives into all 5 game ports, 2 native macOS apps, AsiWin (native Windows 11 ARM64 on Apple Silicon), Parhelio Launcher, and mirror infrastructure."
---

# Parhelio Engineering Documentation

This section serves as the central technical knowledge base for **Parhelio** projects. The documentation covers five interconnected areas: hardware architecture and game porting methodologies for **Nintendo Wii U** (Cafe OS / PowerPC Espresso / Latte GX2), deep dives into all five Wii U ports, the architecture of two native **macOS (Apple Silicon)** applications, **AsiWin** (native bare-metal Windows 11 ARM64 on Apple Silicon), and client/server release delivery infrastructure (**Parhelio Launcher** and dual-circuit mirrors).

---

## Purpose and Editorial Principles

The documentation is maintained as a formal engineering reference governed by four mandatory rules:

1. **Grounded in source code and build artifacts.** Every module name, compiler flag, IPC command, DNS/CORS configuration, and binary size is verified directly against the repositories, `Cargo.toml`, deployment scripts, and the `public/launcher-catalog.json` manifest.
2. **No marketing language.** Instead of qualitative claims, the docs report measurable parameters: target and internal render resolutions, eDRAM MEM1 (`32 MB`) and game MEM2 (`1 GB`) budgets, AOT method and shader counts, GPU/ANE pass latencies, and real frame-rate measurements.
3. **Strict separation of Cemu and physical Wii U benchmarks.** For R&D projects (`Subnautica`), measurements on the Cemu emulator and on physical Wii U hardware are recorded separately with explicit documentation of current bottlenecks.
4. **Independent tool delivery and BYOA policy.** Desktop application installers (`Parhelio Launcher`, standalone builders, and macOS apps) and clean patch packs are distributed through Parhelio cloud mirrors (`parhelio-dl.s3.cloud.ru` for RU/CIS and `dl.parhelio.ru` for global traffic) with client-side `SmartMirror` route selection. Prebuilt WUP/WUHB game archives are not distributed — ports are built locally from the user's own legally owned game copy.

---

## Knowledge Base Map

```mermaid
flowchart LR
    Root["Parhelio Documentation"] --> WiiU["Wii U Platform"]
    Root --> Games["5 Wii U Game Ports"]
    Root --> Mac["2 macOS Applications"]
    Root --> AsiWin["AsiWin (Windows 11 ARM64)"]
    Root --> Infra["Infrastructure"]
    Root --> Hist["History & Methodology"]

    WiiU --> HW["Wii U Architecture"]
    WiiU --> Meth["4 Porting Methodologies"]

    Games --> MC["Minecraft (RedHills C++)"]
    Games --> BR["Buckshot Roulette (C++20)"]
    Games --> SR["Slime Rancher (Unity AOT)"]
    Games --> AC["Animal Crossing: NH (Recomp)"]
    Games --> SN["Subnautica (Unity AOT R&D)"]

    Mac --> EP["Epidaurus (Rust + FFmpeg)"]
    Mac --> KR["Kraken (NFSv3 + BLAKE3)"]

    AsiWin --> AW["AsiWin Architecture (M4 / M2, Wave 11–13)"]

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
| [Minecraft](/games/minecraft/) | C++ reconstruction targeting original ABI | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p` (`SeparateGamePad` enabled by default), 2P Miles/AX audio, DLC preloading | [minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) | `Minecraft Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → `.wuhb`, WUP | Release (`Update v688`) |
| [Buckshot Roulette](/games/buckshot-roulette/) | Script transpilation to native C++20 runtime | `gd2cpp-wiiu` (`co_task.h`), `.blayout` / `OBPK`, `28` GX2 shaders (`CafeGLSL`), `AXAudioEngine` + IMA-ADPCM + Wii Remote speaker, rumble, 1v1 | [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) | `Buckshot Roulette Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → `.wuhb`, WUP | Release (`Build 127 / v55`) |
| [Slime Rancher](/games/slime-rancher/) | Full-AOT Unity `5.6.5p4` + native SIMD `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`50,736` methods), `4,184` GX2 shaders, `slime_wiiu.rpl` (Paired Singles Core 2), WPVS, GCADPCM | [slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) | `Slime Rancher Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → WUP | Release (`v45 NoLog`) |
| [Animal Crossing: NH](/games/animal-crossing/) | Switch v1.0.0 → Wii U | 13 Cafe OS modules, 3-core SMP, 2,278 C HLEs, 7,459 GX2 shaders + FXAA 3.11 | [acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) · [switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) | `ACNH Wii U Builder 1.5.1` / `Parhelio Launcher 1.5.1` → WUP | Release (`Wave W.10.5-safe`, 18.7–21.8 FPS on Wii U) |
| [Subnautica](/games/subnautica/) | Full-AOT Unity `5.6.5p4` + native `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`45,582` methods), `5,600` GX2 shaders, Single-RT WBOIT, `fmodstudio.rpl` | *(internal R&D)* | Internal R&D (BYOA adapter planned) | R&D (`v18`) |

:::note Local Building (BYOA) and Wii U Output Formats
All ports are built locally on your computer from your own legally owned copy of the game using **[Parhelio Launcher 1.5.1](/infrastructure/parhelio-launcher/)** or the individual **[Standalone Builders 1.5.1](https://github.com/Nikita56792/parhelio-builders)** (prebuilt WUP/WUHB archives are not distributed on the website). Single-module WUT-based ports (`Minecraft`, `Buckshot Roulette`) can output either `.wuhb` for Aroma (`sd:/wiiu/apps/`) or an encrypted WUP Installer directory (`sd:/install/<Title>/`). Multi-module ports built on `Unity-master.rpx` or static recompilation rely on the system dynamic `.rpl` loader and output strictly WUP Installer packages (or decrypted folders for Cemu; retail Wii U requires CFW with sigpatches).
:::

---

## macOS Applications Summary Matrix (Apple Silicon)

All applications are built natively for `arm64` macOS using Rust, Swift, and direct system frameworks (VideoToolbox, Metal, CoreAudio, NFSv3 loopback) without bundling heavy cross-platform runtimes.

| Application | Version & OS | Stack | Key Subsystems & Metrics | Package |
| :--- | :--- | :--- | :--- | :--- |
| [Epidaurus](/mac/epidaurus/) | `v0.2.0` · macOS 15+ | Rust + LGPL FFmpeg 9.0.2 + C ABI + SwiftUI / AppKit | Multi-threaded VVdeC H.266 decoder (`302 FPS` NEON at 4K10), HDR10 / Dolby Vision Profile 5 Metal in EDR, 16-channel object-based Dolby Atmos TrueHD → Apple HRTF / 7.1.4, HTDemucs 6-stem 3D upmix, direct torrent streaming via `libtorrent 2.1.2` | `Epidaurus-0.2.0.dmg` (`26.9 MB`) |
| [Kraken](/mac/kraken/) | `v0.4.0` · macOS 14+ arm64 (Open Core) | Open Core: `Apache-2.0` Rust core/NFS + `BSD-3-Clause` `KrakenFS.kext` build 13 + proprietary `Kraken.app` (SwiftUI) | Transparent compression (`2.1×–4.09×`) and BLAKE3 deduplication without disabling SIP, Fast Compress (APFS), NFS `fast-unpack`, `boot-daemon`, up to `14–20 GB/s` reads via in-RAM decompression, `jxl-codec-sys` + `libjxl 0.13.0`, zero GPL/LGPL/APSL, byte-exact integrity verification, Sunburst volume map, and "Free Up Space" migration | `Kraken-0.4.0.pkg` (`10.2 MB`) |

---

## AsiWin (Native Windows 11 ARM64 on Apple Silicon)

| Project | Target Silicon | Stack & Wave 11–13 Highlights | Source Code | Distribution |
| :--- | :--- | :--- | :--- | :--- |
| [AsiWin Architecture](/macwin/architecture/) | **M4 (`T8132`, `Mac16,13`)** live-verified primary (`14.5 s` cold boot, `0` PnP errors) · **M2 (`T8112`, `Mac14,2`)** live-verified (Wave 32) · M4 Max (`T6041`) staged | Thin EL2 `m1n1` hypervisor, Quiet `RELEASE` EDK2 `AsiWinPkg` + `asi-acpigen`, 10 in-repo ARM64 WDK drivers + 3 Borealis/Glass patched drivers (`AppleAgxWddm`, `AppleAne` MCDM NPU, `AppleIsp`) + 8 Mesa UMDs; **Wave 11** (42-bit AGX3 3D, DirectScanout/MPO3, Direct ICC vGIC), **Wave 12** (ANS2 LBA-firewall + compacted virtual GPT, 64 MiB AEAD Vault, DART lockdown, 16 KiB `W^X`, fTPM 2.0 + Secure Boot, RAMOOPS, Ed25519 A/B), **Wave 13** (M4 `FEAT_NV2` nested virt) | [Nikita56792/asiwin](https://github.com/Nikita56792/asiwin) (`MIT` / `BSD-2-Clause-Patent` / `GPL-2.0-or-later OR MIT`) | Source-only (no prebuilt installer published yet) |

---

## Infrastructure, Release Delivery, Launcher, and History

| Document | Scope & Core Components |
| :--- | :--- |
| [Parhelio Launcher](/infrastructure/parhelio-launcher/) | Native desktop app built with **Rust + Tauri v2** (`v1.5.1`, source: [parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher), MIT) plus 4 dedicated per-game standalone builders ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)): local BYOA port building from your own game copies, clean patch-pack downloads with bidirectional failover, cross-platform SD/USB detection (`diskutil` on macOS), local `.wuhb` / WUP packaging, WUP decryption for Cemu, and CI builds for macOS / Windows / Linux (`.AppImage` and `.deb`). |
| [Mirrors & Deployment](/infrastructure/mirrors-and-deploy/) | Dual-circuit topology (`parhelio.ru` on Yandex Object Storage + Cloud.ru `parhelio-dl.s3.cloud.ru` vs. `global.parhelio.ru` on Cloudflare Workers + R2 `dl.parhelio.ru`), `SmartMirror` selection, `Cache-Control` and CORS policies, desktop installer & clean BYOA pack hosting, and direct GitHub-independent deployment. |
| [History & AI Models](/history/creation-and-ai/) | Factual timeline of Parhelio (September 2025 – December 2026), AI models and coding agents used per project, and the deterministic verification gates (`Unicorn` 0-ULP, `crscan.py`, `ASan`/`UBSan`, WUP crypto, Kraken `303` tests + `79/79` crash + `246/246` KPI checks, AsiWin `verify_specs.py` `23` checks) behind bare-metal delivery. |

:::tip Searching by Technical Terms
The documentation header includes a local full-text search index (`@easyops-cn/docusaurus-search-local`) supporting both Russian and English: you can search directly by Title ID, `.rpl` module names, HTTP headers, IPC commands, and compiler flags.
:::
