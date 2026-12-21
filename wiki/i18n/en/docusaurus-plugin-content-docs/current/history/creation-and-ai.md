---
id: creation-and-ai
title: "Parhelio Creation History and AI Model Usage"
sidebar_label: "History & AI Models"
sidebar_position: 1
description: "Factual engineering timeline of Parhelio (September 2025 – December 21, 2026), the role of AI models and coding agents across Nintendo Wii U ports and native Apple Silicon software, and deterministic verification gates."
---

# Parhelio Creation History and AI Model Usage

This document records the factual engineering timeline of the **Parhelio** projects from **September 2025 through December 21, 2026**, the AI models and agentic coding environments used at each stage, and the structural reasons why multi-agent development worked on bare-metal and kernel-level targets (PowerPC 750CL / Cafe OS, macOS kexts, ARM64 EL2 hypervisors and Windows kernel drivers, static binary recompilation, and GPU/media compute pipelines).

:::note Evidence Boundary and Editorial Rigor
This record explicitly separates two categories of information:
1. **Verified repository and log evidence** — commit history, build numbers, session specifications (`Session.md`, `docs/overview.md`), bench measurements, and automated verification outputs.
2. **Tooling-era context** — the chronological availability and adoption of CLI/IDE coding agents that shaped iteration speed during each phase.

No promotional or speculative language is used: all claims are anchored to concrete dates, model identifiers, pipelines, and measurable acceptance criteria.
:::

---

## 1. Chronological Timeline (September 2025 – December 2026)

Parhelio's evolution spans four consecutive phases: establishing a local agentic tooling stack, delivering the first complete Nintendo Wii U port, building native Apple Silicon system software, and executing the November–December porting sprint and platform launch.

```mermaid
flowchart TD
    E1["Phase 1: Sep 2025 – Apr 2026\nTooling Foundation (Codex CLI, Cursor, Droid, Gemini CLI, Antigravity, Claude Code)"]
    E2["Phase 2: Apr – Jul 2026\nFirst Wii U Port: Buckshot Roulette (GDScript → C++20, 60 FPS in Cemu, first .wuhb)"]
    E3["Phase 3: Aug – Oct 2026\nNative macOS Apple Silicon Era: Kraken (Sep 14, 85-day live run) & Epidaurus (Oct 20)"]
    E4["Phase 4: Nov – Dec 2026\nWii U Porting Sprint (Slime Rancher, Subnautica, Minecraft, ACNH) + Parhelio Launch"]

    E1 --> E2
    E2 --> E3
    E3 --> E4

    E4 --> W1["Wii U Releases (BYOA): Minecraft v688, Buckshot Build 127/v55, Slime Rancher v46 NoLog, ACNH Wave W.10.5-safe (18.7–21.8 FPS)"]
    E4 --> W2["Wii U R&D: Subnautica v18"]
    E4 --> W3["Apple Silicon Bare-Metal: AsiWin / w11 (M4 T8132 + M2 T8112, Wave 11–13)"]
    E4 --> W4["Infrastructure: parhelio.ru, Docusaurus Wiki, Parhelio Launcher v1.5.3 + 4 Standalone Builders"]
```

### Phase 1. Tooling Foundation (September 2025 – April 2026)

Before the first console port began, a local stack of CLI and IDE coding agents was assembled directly on the development workstation with full access to cross-compilers, debuggers, and test harnesses:

- **September 2025:** adoption of **OpenAI Codex CLI** as the baseline terminal agent for compilation workflows, build scripting, and binary inspection.
- **October 2025:** use of **Cursor** and **Factory Droid** (notably running `claude-sonnet-4-5`) for multi-file refactoring and rapid prototyping.
- **February 2026:** integration of **Google Gemini CLI** and **Antigravity** for large-codebase analysis, architecture design, and technical documentation.
- **April 2026:** adoption of **Claude Code** as a primary execution agent for long-running sessions governed by strict invariants.

### Phase 2. First Nintendo Wii U Port — Buckshot Roulette (April – July 2026)

- **April 8–9, 2026:** initialization of `OpenBuckshotRoulette`. Early prototyping combined **Gemini CLI**, **ChatGPT / Codex**, and **Claude Code (`claude-sonnet-4-5`)**.
- **April 2026:** first working `openbr_wiiu.rpx` executable and first hardware GX2 triangle rendered on the Latte GPU.
- **June – July 2026:** shift from prototyping to strict 1:1 behavioral parity with the source game. The repository established `Session.md` and a Claude Code **"1:1 Prod, No MVP"** workflow that disallowed placeholder stubs or truncated gameplay logic.
- **July 18, 2026:** major milestone reached — a complete `GDScript → C++20` native runtime (`379` managers, steady `60 FPS` in Cemu, and the first packaged `.wuhb` build).

### Phase 3. Native macOS Apple Silicon Era (August – October 2026)

After validating low-level C++20 and WUT workflows on Wii U, development shifted to native `arm64` macOS system applications without heavy cross-platform runtimes:

- **Kraken (started September 14, 2026):** user-space transparent compression and BLAKE3 deduplication daemon (`kraken-core`, NFSv3 loopback, and optional `KrakenFS.kext`).
  - Live daily dogfooding on the primary workstation began on **September 16, 2026**: through **December 10, 2026**, the volume ran **85 consecutive days** (on `build 12`), compressing live data from `469.17 GB` down to `180.73 GB` (`2.60×` ratio) with **`0` lost or corrupted files**.
  - **September 26–29, 2026 (builds `1–12`) → December 17, 2026 (`build 13`):** kernel bring-up and iteration of `KrakenFS.kext` (`arm64e`, builds `1–13`) strictly against public macOS KPIs; the 85-day production run through Dec 10 ran on `build 12`, followed by the **December 17, 2026** `0.4.0` Open Core release shipping clean-room 100% BSD `build 13` (`246/246` KPI checks).
- **Epidaurus (formerly RealPlayer, started October 20, 2026):** native macOS 15+ media player pairing a Rust media core (`FFmpeg`, C ABI) and SwiftUI/AppKit UI with `VVdeC` (H.266), spatial Dolby Atmos TrueHD rendering, and direct `libtorrent` streaming. Initial release **`v0.2.0`** shipped on **November 22, 2026**, followed by the **December 17, 2026** `0.2.0` update (Dolby Vision Profile 5 Metal compute pipeline + clean LGPL-3.0-or-later FFmpeg `9.0.2`, `26.9 MB` DMG).

### Phase 4. November–December Porting Sprint & Platform Launch (November – December 21, 2026)

Stronger code-generation models (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6.2-sol`, `gpt-6.2-astra`, **Claude Opus 5.5**) combined with reusable in-house Wii U tooling (WUP packaging, GX2 shader pipelines, Cemu and console test harnesses) enabled parallel execution across multiple low-level targets:

- **Slime Rancher Wii U (November 11–28 → `v42` Nov 27 → `v45 NoLog` Dec 7 → `v46 NoLog` Dec 21):** migration from Unity `2017.1` to Nintendo Wii U Unity `5.6.5p4` with 100% Full-AOT (`50,736` methods), a native Core 2 Paired Singles SIMD library (`slime_wiiu.rpl`), and `4,184` GX2 shaders; `v46` fixes the intermittent `0/0 = NaN` boot hang after the Monomi Park logo on retail Wii U and restores the missing "Slime Rancher" loading-screen logo.
- **Subnautica Wii U (November 13–24, R&D `v18`):** experimental Full-AOT port (`45,582` AOT methods, Single-RT WBOIT water transparency) developed with **OpenAI Codex** (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`).
- **Minecraft: Wii U Edition DualScreen (November 18–22 → Dec 7 update):**
  - Per the upstream project's `docs/overview.md`, the base clean-room C++ decompilation was produced by a **Claude Opus 5.5** coordinator/worker setup and earlier **Sol / Fable / Luna / Opus 5** agents.
  - Parhelio's platform additions — `SeparateGamePad` DualScreen mode, `720p → 1080p` AMD CAS upscaling, and independent 2P Miles/AX audio — were built with **OpenAI Codex** (`gpt-6-luna`, `gpt-6.2-sol`).
- **Buckshot Roulette final release push (November 18–28 → `Build 116` Nov 27 → `Build 127 / v55` Dec 7):** completed with **OpenAI Codex** (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.2-sol`), adding local `1v1` multiplayer, VPAD/WPAD rumble, and `3 kHz` ADPCM audio playback through the Wii Remote speaker.
- **Parhelio Site, Wiki & Launcher (November 22–27):** initially launched as **REAL // LAB** and rebranded to **Parhelio** on **November 27, 2026**; built the Rust + Tauri v2 Launcher, dual-circuit `SmartMirror` delivery (Cloudflare R2 + Cloud.ru), and Docusaurus documentation using **OpenAI Codex** (`gpt-6.2-sol`, `gpt-6.2-astra`) and **Antigravity**.
- **Animal Crossing: New Horizons Wii U (November 25 → Wave 9 `Nov 27` → Wave Q10.5 `Dec 10` → `Wave W.10.5-safe` `Dec 18`):** static `AArch64 → PPC32` recompilation of Switch `v1.0.0` built with **OpenAI Codex** (`gpt-6.1-sol`, `gpt-6.2-astra`), **Claude**, and **Antigravity**. **`Wave W.10.5-safe`** ships `2,278` unique native C HLEs, `7,459` GX2 shaders, and opening/SaveMgr/audio SMP stability fixes, sustaining **`18.7–21.8 FPS`** on retail Wii U hardware (37-minute continuous run, `0` crashes), built locally from the user's Switch `v1.0.0` copy via `ACNH Wii U Builder 1.5.3` / `Parhelio Launcher 1.5.3` alongside the standalone open-source recompilation toolkit (`switch-wiiu-recomp`).
- **AsiWin (`w11`, native Windows 11 ARM64 on Apple Silicon — December 2026, `HEAD f107c09` Dec 16):** bare-metal dual-boot stack built under strict HASE+SDD wave discipline with **OpenAI Codex**, **Claude Code**, and **Antigravity** across live **M2 (`T8112`, Wave 32)** and **M4 (`T8132`, `Mac16,13` primary live-verified — `14.5 s` Quiet `RELEASE` UEFI cold boot, `0` PnP errors)** hardware. Spans **Wave 11** (42-bit AGX3 `G16G` 3D via `AppleAgxWddm` + 8 Mesa UMDs, DirectScanout/MPO3, `66×` GPU submit, Pure-UMA VRAM budget, Direct ICC vGIC, plus `AppleAne 2.0.7.2` MCDM NPU 0 and `AppleIsp 1.0.0.22`), **Wave 12** (ANS2 LBA-firewall + compacted virtual GPT, 64 MiB ChaCha20-Poly1305 AEAD Vault, DART DMA lockdown, 16 KiB `W^X`, fTPM 2.0 CRB + Secure Boot + Auth NVRAM `0xC6000040`, 4 MiB RAMOOPS `0xC6000041`, Ed25519 A/B `0xC6000042`), and **Wave 13** (`FEAT_NV2` nested virt `0xC6000043` with 4K→16K Shadow S2, `VMID 0` reserved for AGX UAT, and `ICH_LR0..7_EL2` mux), enforced by `specs/platform_abi.json` and `23` `tools/verify_specs.py` checks; published as a clean-room source-only repository at [github.com/Nikita56792/asiwin](https://github.com/Nikita56792/asiwin).
- **Epidaurus `0.2.0` update (December 17, 2026):** added the Metal GPU compute pipeline for Dolby Vision Profile 5 (`IPTPQc2`), migrated to a clean LGPL-3.0-or-later FFmpeg `9.0.2` build (`0` GPL dylibs), hardened audio/playback behavior, and reduced the portable DMG to **`26.9 MB`** (`103 / 103` `cargo test --release`).
- **Kraken `0.4.0` Open Core release (December 17, 2026):** formalized the Open Core split (`Apache-2.0` for `core/`, `nfs/`, `bench/`, `docs/`; 100% `BSD-3-Clause` / `BSD-2-Clause` for `kext/`; proprietary `Kraken.app` + `.pkg` under `LICENSE-COMMERCIAL.txt`), shipped clean-room BSD `KrakenFS.kext` **build 13** (reimplemented `fuse_locking.c` and `fuse_nodehash.{h,c}` over public KPIs with zero APSL-2.0, Apple DTS, or `libfuse`, passing **`246/246`** KPI checks), replaced GPL `jpegxl-sys` with **`jxl-codec-sys 0.2.1`** + **`libjxl 0.13.0`** and removed the legacy LGPL `fuse/` prototype (`0` GPL/LGPL/AGPL/APSL code), and rebuilt `Kraken-0.4.0.pkg` (`10.2 MB` / `10,743,471 B`, SHA-256 `d2982975...`, `minos 14.0`, `codesign --verify --deep --strict`, bundling `THIRD_PARTY_NOTICES.txt`; **`303`** automated tests with `0` failures + **`79/79`** crash/full-disk scenarios).
- **Parhelio Launcher `v1.5.1` & 4 Standalone Builders (December 18, 2026):** all direct downloads of prebuilt WUP/WUHB game archives were removed across the website, wiki, and launcher. Both the unified launcher ([parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher)) and 4 per-game standalone builders ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)) run on the pure-Rust local copy build engine (`src-tauri/src/byoa/`: `VirtualSource`, BPS1/VCDIFF patcher, `wuhb.rs`, rayon-parallel `wup_pack.rs`) and ship for macOS (`arm64.dmg`), Windows (`x64.exe`), and Linux (`x64.AppImage`, `x64.deb`).
- **Parhelio Launcher `v1.5.2` & ACNH Kit `1.5.2` (December 21, 2026):** fixed `bootMovie.h264` in ACNH Kit `1.5.2` (`W.10.5-safe-nolog`) eliminating Wii U Error `157-9999`, added 8 GB SD card support, fixed deterministic FST ordering and added uncached cryptographic readback verification in *Minecraft*, and added uncached readback verification plus macOS `._*` metadata cleanup in *Buckshot Roulette* and *Slime Rancher*.
- **Parhelio Launcher `v1.5.3`, 4 Standalone Builders & Slime Rancher `v46` (December 21, 2026):** shipped *Slime Rancher* `v46 NoLog` (`962,473,700` B / `917.9 MiB`, SHA-256 `689e5550...`), fixing the intermittent infinite boot hang after the Monomi Park logo on retail Wii U (`splashFadeInWaitTime = 0.0f` causing `0/0 = NaN` in `CompanyLogoScene::Update()` State 5 when `Time.deltaTime == 0`) and restoring the missing "Slime Rancher" logo on the loading screen by waiting 3 VSync-paced frames in `StandaloneStart` before synchronous `MainMenu` load; updated Parhelio Launcher and all 4 standalone builders to `v1.5.3` while preserving all `v1.5.2` fixes.

---

## 2. Per-Project Matrix: Dates, Stack, AI Models, and Verification Gates

| Project | Timeline & Key Milestones | Technical Stack | AI Models & Agentic Tools | Automated Verification Gates |
| :--- | :--- | :--- | :--- | :--- |
| **[Buckshot Roulette](/games/buckshot-roulette/)** | Apr 8 – Jul 18, 2026 (60 FPS runtime); Nov 18–28 → `Build 116` (Nov 27) → `Build 127 / v55` (Dec 7) | `gd2cpp-wiiu`, C++20 coroutines (`379` managers), `28` GX2 shaders, `AXAudioEngine`, IMA-ADPCM, Wii Remote `3 kHz` ADPCM | Apr–Jul: Gemini CLI, ChatGPT/Codex, Claude Code (`claude-sonnet-4-5`, `Session.md` "1:1 Prod, No MVP"); Nov–Dec: OpenAI Codex (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.2-sol`) | Host `ASan` / `UBSan` runs, `693` animation/physics curve reference samples, WUP crypto verification (`AES` / `TMD` / `H0–H3`), Cemu + physical Wii U tests |
| **[Kraken](/mac/kraken/)** | Sep 14, 2026 – present (live since Sep 16: `85` days on build 12; kext builds 1–13) → Dec 17, 2026 (`0.4.0` Open Core, `10.2 MB`) | Open Core: `Apache-2.0` Rust (`kraken-core`, `redb`, FastCDC, BLAKE3, LZ4/Zstd, Reed-Solomon, `jxl-codec-sys 0.2.1` + `libjxl 0.13.0`) & NFSv3 loopback, 100% BSD `KrakenFS.kext` build 13 (`arm64e`), proprietary SwiftUI `Kraken.app` | Multi-agent CLI/IDE sessions (Codex, Claude Code, Antigravity) with strict kernel-transport / storage-engine isolation | `303` automated tests (`0` failures), `79/79` crash/full-disk scenarios, `246/246` KPI checks, `codesign --verify --deep --strict`, `0` GPL/LGPL/APSL, `85`-day live volume scrub (`469.17 GB → 180.73 GB`, `2.60×`, `0` lost files) |
| **[Epidaurus](/mac/epidaurus/)** | Oct 20 – Nov 22, 2026 (`v0.2.0`) → Dec 17, 2026 (`0.2.0` update: DoVi P5 Metal + LGPL FFmpeg 9.0.2, `26.9 MB`) | Rust + LGPL FFmpeg 9.0.2 + C ABI, SwiftUI / AppKit, VVdeC (H.266), Metal DoVi P5, Dolby Atmos TrueHD → HRTF, `libtorrent 2.1.2` | CLI/IDE agents for C ABI bridging, decode/Metal pipelines, and SwiftUI client | `103 / 103` `cargo test --release`, `codesign --verify --deep --strict`, `0` GPL dylibs, NEON/VT profiling (`473.8 fps` HEVC, `418.1 fps` AV1, `302 fps` 4K10 VVC), `0.0 ms` A/V drift |
| **[Slime Rancher](/games/slime-rancher/)** | Nov 11–28 → `v42` (Nov 27) → `v45 NoLog` (Dec 7) → `v46 NoLog` (Dec 21) | Unity `2017.1 → 5.6.5p4` Full-AOT (`50,736` methods), `4,184` GX2 shaders, `slime_wiiu.rpl` (Paired Singles Core 2) | Agent-assisted asset migration, GX2 shader pipeline, and native `.rpl` offloading | 100% Full-AOT verification (zero JIT fallback), WUP crypto validation (`AES` / `TMD` / `H0–H3`), console MEM1/MEM2 profiling |
| **[Subnautica](/games/subnautica/)** | Nov 13–24, 2026 (`R&D v18`) | Unity `5.6.5p4` Full-AOT (`45,582` methods), `5,600` GX2 shaders, Single-RT WBOIT, `fmodstudio.rpl` | OpenAI Codex (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`) | Full-AOT build validation, `.rpl` link & WUP crypto checks (`AES` / `TMD` / `H0–H3`), separate Cemu and Wii U benchmarks |
| **[Minecraft: Wii U Edition](/games/minecraft/)** | Nov 18–22 → Dec 7 update (`Update v688`) | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p`, 2P Miles/AX | Upstream (per `docs/overview.md`): **Claude Opus 5.5** coordinator/workers and earlier **Sol / Fable / Luna / Opus 5**; Parhelio: OpenAI Codex (`gpt-6-luna`, `gpt-6.2-sol`) | Static `crscan.py` scanner (Cemu JIT condition-register safety), WUP crypto verification (`AES` / `TMD` / `H0–H3`), `.wuhb` and WUP console tests |
| **[Parhelio Site, Wiki & Launcher](/infrastructure/parhelio-launcher/)** | Nov 22–27 → `v1.2.4` (Dec 16) → `v1.5.1` (Dec 18) → `v1.5.2` → `v1.5.3` + 4 Standalone Builders (Dec 21, 2026; launched as REAL // LAB → rebranded Parhelio Nov 27) | React/Vite, Docusaurus (RU/EN), Rust + Tauri v2 (`v1.5.3`, pure-Rust `byoa/` local copy build engine, `parhelio-builders`, `decrypt.rs`), `SmartMirror` (Cloudflare R2 + Cloud.ru + Yandex OS) | OpenAI Codex (`gpt-6.2-sol`, `gpt-6.2-astra`) + Antigravity | `tsc --noEmit && vite build && docusaurus build`, `byoa/` & `decrypt.rs` verification (bit-exact builds, SHA-256 `.ppack` mirrors), broken-link & locale checks, CORS & mirror `HEAD` probes |
| **[Animal Crossing: NH](/games/animal-crossing/)** | Nov 25 → Wave 9 (Nov 27) → Wave Q10.5 (Dec 10) → **`Wave W.10.5-safe`** (Dec 18, 2026, BYOA) | Switch `v1.0.0` `AArch64 → PPC32` static recompilation (`switch-wiiu-recomp`), `13` Cafe OS modules, `2,278` C HLEs, `7,459` GX2 shaders | OpenAI Codex (`gpt-6.1-sol`, `gpt-6.2-astra`) + Claude + Antigravity | `Unicorn` `0-ULP` differential tests for HLE, `10/10` binary contracts, WUP crypto checks, 37-min retail Wii U run (`18.7–21.8 FPS`, `0` crashes) |
| **[AsiWin (`w11`)](/macwin/architecture/)** | Dec 2026 (`HEAD f107c09`, Dec 16, 2026): M2 (`T8112`) Wave 32 + M4 (`T8132`, `Mac16,13`) Wave 11–13; source-only on [GitHub](https://github.com/Nikita56792/asiwin) | Thin EL2 `m1n1` hypervisor + `hypervisor/el2_security/`, Quiet `RELEASE` EDK2 `AsiWinPkg` + `asi-acpigen` (7 SoCs), 10 in-repo ARM64 WDK drivers + 3 Borealis/Glass patched drivers (`AppleAgxWddm`, `AppleAne 2.0.7.2` MCDM NPU, `AppleIsp 1.0.0.22`) + 8 Mesa UMDs | OpenAI Codex + Claude Code + Antigravity (HASE+SDD wave discipline) | `tools/verify_specs.py` **`23`** SSOT & `platform_abi.json` checks, freestanding C11 ASan/UBSan + `evil_guest_test` suites, `iasl -d` 7-SoC roundtrip, QEMU/`tcg-el2`, live M4 `14.5 s` cold boot (`0` PnP errors) & M2 bare-metal validation |

---

## 3. Why Multi-Agent AI Engineering Worked on Bare-Metal Targets

Applying language models directly to low-level code (32-bit PowerPC, macOS kernel extensions, ARM64 EL2 hypervisors, Windows WDK drivers, static recompilers) typically fails through silent memory corruption, ABI mismatches, and regressions. Across Parhelio, these failure modes were controlled not through "prompt engineering," but through **explicit division of labor between human architecture, agentic implementation workers, and deterministic automated verification gates**.

```mermaid
flowchart LR
    Human["Human Engineer\nArchitecture, RAM/eDRAM budgets,\nhardware captures, and invariant design"]
    Spec["Specification & Constraints\n(Session.md, ABI contracts,\nplatform_abi.json / hardware_contracts.json)"]
    Agents["AI Implementation Workers\n(Codex / Claude Code / Antigravity:\nporting, HLE generation, shaders, kext, EL2/WDK)"]
    Gates["Automated Verification Gates\n(Unicorn 0-ULP, 10/10 contracts, crscan.py,\nASan/UBSan, WUP crypto, 303+79 tests, 246 KPI,\nAsiWin verify_specs.py 23 checks)"]
    HW["Real Hardware Test\n(Nintendo Wii U,\nApple Silicon Mac)"]

    Human --> Spec
    Spec --> Agents
    Agents --> Gates
    Gates -->|"Gate failure: exact diagnostic log"| Agents
    Gates -->|"All gates passed"| HW
    HW -->|"Telemetry, crash dumps, FPS, traces"| Human
```

### Core Engineering Mechanisms in the Loop

1. **Human ownership of architecture, hardware budgets, and bench validation.**
   Selecting the porting strategy (C++20 transpilation vs. Full-AOT vs. static recompilation), enforcing MEM1 (`32 MB`) and MEM2 (`1 GB`) budgets, and capturing real failure traces on physical Wii U and Apple Silicon hardware remain strictly human responsibilities. Agents do not guess console or silicon behavior — they operate on captured exception dumps, exact address tables, and testable invariants.
2. **Deterministic automated verification gates instead of manual line-by-line review.**
   Every high-risk codebase carries its own machine-checkable correctness oracle:
   - **Animal Crossing: NH:** differential HLE testing against the `Unicorn` CPU emulator at `0-ULP` tolerance plus `10/10` binary contracts that catch `AArch64` ↔ `PPC32` ABI drift before console deployment.
   - **Minecraft: Wii U Edition:** `crscan.py` static scanning to catch PowerPC condition-register (`CR`) patterns that trigger Cemu JIT miscompilation, combined with WUP cryptographic verification.
   - **Buckshot Roulette:** host-side `ASan` / `UBSan` runs and `693` curve reference samples checked against the original engine to eliminate timing and animation drift.
   - **WUP packaging across all Wii U ports:** independent verification of `AES-CBC` encryption, `TMD` metadata, and `H0–H3` hash trees prior to console install or mirror upload.
   - **Kraken:** `303` automated tests (`0` failures), `79/79` crash/full-disk scenarios validating `redb` and segment durability, and `246/246` KPI checks on `KrakenFS.kext` build 13, backed by `85` consecutive days of live scrubbing on a production workstation volume (`build 12`, `0` lost files).
   - **AsiWin (`w11`):** `tools/verify_specs.py` enforces **`23`** machine-checked SSOT contracts across `specs/hardware_contracts.json` and `specs/platform_abi.json` (HVC non-collision, zero FPU/unsafe C in kernel drivers, 16 KiB PA alignment, Q31 speaker protection, USB-C Port 0 `skip_mask`, PMU zero-write AST guards, Wave 12 ANS2/Vault/A-B security contracts, and Wave 13 `VMID 0` AGX UAT reservation), paired with freestanding C11 ASan/UBSan and adversarial `evil_guest_test` suites.
3. **Scoped wave execution and model handoffs over persisted state.**
   Large changes are broken into bounded waves (Wave cycles in ACNH, Waves 11–13 / Wave 32 in AsiWin, numbered kext builds in Kraken) with explicit state recorded in repository specs (`Session.md`, `specs/platform_abi.json`, and binary contracts). When one model hits a context or accuracy ceiling, another model picks up cleanly against the same automated test suite without losing verified progress.
4. **Mandatory closure on real hardware.**
   Host tests and emulators (Cemu, QEMU/`tcg-el2`) serve strictly as pre-flight gates, never as final proof. Every milestone — such as `18.7–21.8 FPS` over a 37-minute crash-free run in ACNH `Wave W.10.5-safe` on retail Wii U, `KrakenFS.kext` builds `1–13` on Apple Silicon, or AsiWin's `14.5 s` Quiet `RELEASE` cold boot with `0` PnP errors on physical M4 (`Mac16,13`) — is recorded only after verification on physical hardware.

---

## 4. Takeaways and Practical Boundaries

Fifteen months of development across Parhelio demonstrate that multi-agent coding workflows allow a single engineer to sustain parallel bare-metal, native macOS system software, and console porting tracks — **provided that every generation step is bounded by fast, deterministic verification oracles**. Where no automated oracle exists yet (such as a rare hardware timing race in a kernel extension or undocumented console GPU behavior), progress remains bounded by physical bench instrumentation, trace capture, and manual root-cause analysis.
