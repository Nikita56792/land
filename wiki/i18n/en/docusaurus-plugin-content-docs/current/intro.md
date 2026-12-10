---
id: intro
slug: /
title: "Parhelio Engineering Documentation"
sidebar_label: "Introduction & Knowledge Map"
sidebar_position: 1
description: "Central technical knowledge base for Parhelio: Nintendo Wii U architecture, deep dives into all 5 game ports, 2 native macOS apps, Parhelio Launcher, and mirror infrastructure."
---

# Parhelio Engineering Documentation

This section serves as the central technical knowledge base for **Parhelio** projects. The documentation covers four interconnected areas: hardware architecture and game porting methodologies for **Nintendo Wii U** (Cafe OS / PowerPC Espresso / Latte GX2), deep dives into all five Wii U ports, the architecture of two native **macOS (Apple Silicon)** applications, and client/server release delivery infrastructure (**Parhelio Launcher** and dual-circuit mirrors).

---

## Purpose and Editorial Principles

The documentation is maintained as a formal engineering reference governed by four mandatory rules:

1. **Grounded in source code and build artifacts.** Every module name, compiler flag, IPC command, DNS/CORS configuration, and binary size is verified directly against the repositories, `Cargo.toml`, deployment scripts, and the `public/launcher-catalog.json` manifest.
2. **No marketing language.** Instead of qualitative claims, the docs report measurable parameters: target and internal render resolutions, eDRAM MEM1 (`32 MB`) and game MEM2 (`1 GB`) budgets, AOT method and shader counts, GPU/ANE pass latencies, and real frame-rate measurements.
3. **Strict separation of Cemu and physical Wii U benchmarks.** For R&D projects (`Animal Crossing: New Horizons`, `Subnautica`), measurements on the Cemu emulator and on physical Wii U hardware are recorded separately with explicit documentation of current bottlenecks.
4. **Independent binary delivery.** All user installation packages are distributed exclusively through Parhelio cloud mirrors (`parhelio-dl.s3.cloud.ru` for RU/CIS and `dl.parhelio.ru` for global traffic) with client-side `SmartMirror` route selection. GitHub Releases download links are not used.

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

    AsiWin --> AW["EL2 m1n1 + EDK2 + 7 Drivers"]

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

| Project | Porting Methodology | Stack & Key Metrics | Source Code | Distribution Format | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| [Minecraft](/games/minecraft/) | C++ reconstruction targeting original ABI | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p` (`SeparateGamePad` enabled by default), 2P Miles/AX audio, DLC preloading | [minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) | `.wuhb` (`1.41 GB`), WUP `.zip` (`1.44 GB`) | Release (`Update v688`) |
| [Buckshot Roulette](/games/buckshot-roulette/) | Script transpilation to native C++20 runtime | `gd2cpp-wiiu` (`co_task.h`), `.blayout` / `OBPK`, `28` GX2 shaders (`CafeGLSL`), `AXAudioEngine` + IMA-ADPCM + Wii Remote speaker, rumble, 1v1 | [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) | `.wuhb` (`303 MB`), WUP `.zip` (`313 MB`) | Release (`Build 127 / v55`) |
| [Slime Rancher](/games/slime-rancher/) | Full-AOT Unity `5.6.5p4` + native SIMD `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`50,736` methods), `4,184` GX2 shaders, `slime_wiiu.rpl` (Paired Singles Core 2), WPVS, GCADPCM | [slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) | WUP `.zip` only (`918 MB`) | WUP Release (`v45 NoLog`) |
| [Animal Crossing: NH](/games/animal-crossing/) | Switch v1.0.0 → Wii U | 13 Cafe OS modules, 4,299 GX2 shader pairs, 8-step dynamic resolution | [acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) | Internal WUP | Wave Q10.5 · ~21–24 FPS on console |
| [Subnautica](/games/subnautica/) | Full-AOT Unity `5.6.5p4` + native `.rpl` | `Unity-master.rpx`, 100% Full-AOT (`45,582` methods), `5,600` GX2 shaders, Single-RT WBOIT, `fmodstudio.rpl` | *(internal R&D)* | Internal WUP (`9.2 GB`) | R&D (`v18`) |

:::note About Wii U Installation Formats
Single-module WUT-based ports (`Minecraft`, `Buckshot Roulette`) ship in two formats: `.wuhb` for the Aroma environment (`sd:/wiiu/apps/`) and encrypted WUP Installer packages (`sd:/install/<Title>/`). Multi-module ports built on `Unity-master.rpx` or static recompilation rely on the system dynamic `.rpl` loader and must be installed exclusively via WUP Installer GX2 or NUSspli (CFW with sigpatches required).
:::

---

## macOS Applications Summary Matrix (Apple Silicon)

All applications are built natively for `arm64` macOS using direct system frameworks (VideoToolbox, Metal, Core ML ANE, ScreenCaptureKit, NFSv3 loopback) without bundling heavy cross-platform runtimes.

| Application | Version & OS | Stack | Key Subsystems & Metrics | Package |
| :--- | :--- | :--- | :--- | :--- |
| [Epidaurus](/mac/epidaurus/) | `v0.2.0` · macOS 15+ | Rust + FFmpeg 9 + C ABI + SwiftUI / AppKit | Multi-threaded VVdeC H.266 decoder (`302 FPS` NEON at 4K10), HDR10 / Dolby Vision in EDR, 16-channel object-based Dolby Atmos TrueHD → Apple HRTF, HTDemucs 6-stem 3D upmix, direct torrent streaming via `libtorrent 2.1.2` | `Epidaurus-0.2.0.dmg` (`31 MB`) |
| [Kraken](/mac/kraken/) | `v0.4.0` · macOS arm64 | User-space storage daemon + NFSv3 loopback (+ optional kext build 12) + SwiftUI | Transparent compression (`2.1×–4.09×`) and BLAKE3 deduplication without disabling SIP, Fast Compress (APFS), NFS `fast-unpack`, `boot-daemon`, up to `14–20 GB/s` reads via in-RAM decompression, byte-exact integrity verification, Sunburst volume map, and "Free Up Space" migration | `Kraken-0.4.0.pkg` (`10.2 MB`) |

---

## AsiWin — Native Windows 11 ARM64 Boot on Apple Silicon (R&D)

| Document | Scope & Core Components |
| :--- | :--- |
| [AsiWin Architecture](/macwin/architecture/) | Bare-metal stack for booting unmodified Windows 11 ARM64 on Apple Silicon (M1–M4 Max): thin EL2 hypervisor `unified-m1n1-win` (`vGICv3`, PSCI SMP, `VMID=1`, 30-bit blitter `0xc15`), EDK2 firmware `AsiWinPkg` + ACPI generator `asi-acpigen` (7 SoC profiles), 7 ARM64 WDK drivers (`AppleAns`, `AppleInput`, `AppleAgx` + `AppleAgxVkIcd`, `AppleAudio`, `ApplePower`, `AppleWlanBt`, `AppleCamera`), and verified bench results on Apple M2 Air (`Mac14,2`, 8 cores, 32.7 min soak, 0 BugChecks). |

---

## Infrastructure, Release Delivery, Launcher, and History

| Document | Scope & Core Components |
| :--- | :--- |
| [Parhelio Launcher](/infrastructure/parhelio-launcher/) | Native desktop app built with **Rust + Tauri v2** (`v1.0.0`): IPC commands, 8-thread HTTP Range downloader with live mirror failover, cross-platform SD/USB detector, streaming WUP extraction with Zip-Slip and `install/install/` protection, `sync_all()`, macOS ad-hoc signing, and CI build matrix. |
| [Mirrors & Deployment](/infrastructure/mirrors-and-deploy/) | Dual-circuit topology (`parhelio.ru` on Yandex Object Storage + Cloud.ru `parhelio-dl.s3.cloud.ru` vs. `global.parhelio.ru` on Cloudflare Workers + R2 `dl.parhelio.ru`), `SmartMirror` selection, `Cache-Control` and CORS policies, Store-mode WUP packaging (`zip -0 -r`), and direct GitHub-independent deployment. |
| [History & AI Models](/history/creation-and-ai/) | Factual timeline of Parhelio (September 2025 – December 10, 2026), AI models and coding agents used per project, and the deterministic verification gates (`Unicorn` 0-ULP, `crscan.py`, `ASan`/`UBSan`, `verify_specs.py`, WUP crypto, Kraken `303+79` tests) behind bare-metal delivery. |

:::tip Searching by Technical Terms
The documentation header includes a local full-text search index (`@easyops-cn/docusaurus-search-local`) supporting both Russian and English: you can search directly by Title ID, `.rpl` module names, HTTP headers, IPC commands, and compiler flags.
:::
