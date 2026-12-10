---
id: creation-and-ai
title: "Parhelio Creation History and AI Model Usage"
sidebar_label: "History & AI Models"
sidebar_position: 1
description: "Factual engineering timeline of Parhelio (September 2025 – December 10, 2026), the role of AI models and coding agents across Nintendo Wii U ports and native Apple Silicon software, and deterministic verification gates."
---

# Parhelio Creation History and AI Model Usage

This document records the factual engineering timeline of the **Parhelio** projects from **September 2025 through December 10, 2026**, the AI models and agentic coding environments used at each stage, and the structural reasons why multi-agent development worked on bare-metal and kernel-level targets (PowerPC 750CL / Cafe OS, Apple Silicon EL2, macOS kexts, ARM64 WDK drivers, and static recompilation).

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
    E4["Phase 4: Nov – Dec 10, 2026\nWii U Porting Sprint (Slime Rancher, Subnautica, Minecraft, ACNH) + AsiWin + Parhelio Launch"]

    E1 --> E2
    E2 --> E3
    E3 --> E4

    E4 --> W1["Wii U Releases: Minecraft v688, Buckshot Build 127/v55, Slime Rancher v45 NoLog"]
    E4 --> W2["Wii U R&D: ACNH Wave Q10.5 (~21–24 FPS on Wii U) & Subnautica v18"]
    E4 --> W3["Apple Silicon R&D: AsiWin Wave 32 (M2 Air + live M4 T8132)"]
    E4 --> W4["Infrastructure: parhelio.ru, Docusaurus Wiki, Parhelio Launcher v1.0.0"]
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
  - Live daily dogfooding on the primary workstation began on **September 16, 2026**: through **December 10, 2026**, the volume ran **85 consecutive days**, compressing live data from `469.17 GB` down to `180.73 GB` (`2.60×` ratio) with **`0` lost or corrupted files**.
  - **September 26–29, 2026:** kernel bring-up and iteration of `KrakenFS.kext` (`arm64e`, builds `1–11`) strictly against public macOS KPIs.
- **Epidaurus (formerly RealPlayer, started October 20, 2026):** native macOS 15+ media player pairing a Rust media core (`FFmpeg`, C ABI) and SwiftUI/AppKit UI with `VVdeC` (H.266), spatial Dolby Atmos TrueHD rendering, and direct `libtorrent` streaming. Release **`v0.2.0`** shipped on **November 22, 2026**.

### Phase 4. November–December Porting Sprint & Platform Launch (November – December 10, 2026)

Stronger code-generation models (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6.2-sol`, `gpt-6.2-astra`, **Claude Opus 5.5**) combined with reusable in-house Wii U tooling (WUP packaging, GX2 shader pipelines, Cemu and console test harnesses) enabled parallel execution across multiple low-level targets:

- **Slime Rancher Wii U (November 11–28 → `v42` Nov 27 → `v45 NoLog` Dec 7):** migration from Unity `2017.1` to Nintendo Wii U Unity `5.6.5p4` with 100% Full-AOT (`50,736` methods), a native Core 2 Paired Singles SIMD library (`slime_wiiu.rpl`), and `4,184` GX2 shaders.
- **Subnautica Wii U (November 13–24, R&D `v18`):** experimental Full-AOT port (`45,582` AOT methods, Single-RT WBOIT water transparency) developed with **OpenAI Codex** (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`).
- **Minecraft: Wii U Edition DualScreen (November 18–22 → Dec 7 update):**
  - Per the upstream project's `docs/overview.md`, the base clean-room C++ decompilation was produced by a **Claude Opus 5.5** coordinator/worker setup and earlier **Sol / Fable / Luna / Opus 5** agents.
  - Parhelio's platform additions — `SeparateGamePad` DualScreen mode, `720p → 1080p` AMD CAS upscaling, and independent 2P Miles/AX audio — were built with **OpenAI Codex** (`gpt-6-luna`, `gpt-6.2-sol`).
- **Buckshot Roulette final release push (November 18–28 → `Build 116` Nov 27 → `Build 127 / v55` Dec 7):** completed with **OpenAI Codex** (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.2-sol`), adding local `1v1` multiplayer, VPAD/WPAD rumble, and `3 kHz` ADPCM audio playback through the Wii Remote speaker.
- **Parhelio Site, Wiki & Launcher (November 22–27):** initially launched as **REAL // LAB** and rebranded to **Parhelio** on **November 27, 2026**; built the Rust + Tauri v2 Launcher, dual-circuit `SmartMirror` delivery (Cloudflare R2 + Cloud.ru), and Docusaurus documentation using **OpenAI Codex** (`gpt-6.2-sol`, `gpt-6.2-astra`) and **Antigravity**.
- **Animal Crossing: New Horizons Wii U (November 25 → Wave 9 `Nov 27` → Wave Q10.5 `Dec 10`):** static `AArch64 → PPC32` recompilation of Switch `v1.0.0` built with **OpenAI Codex** (`gpt-6.1-sol`, `gpt-6.2-astra`), **Claude**, and **Antigravity**. By **Wave Q10.5**, the runtime comprises `78` HLE files and `2,131` override PCs, reaching **~21–24 FPS observed on real Wii U hardware**.
- **AsiWin / `w11` (November 25 → `1.0.0-dev.1` Dec 3 → Wave 32 M2 & live M4 `T8132` bring-up Dec 8–10):** native Windows 11 ARM64 boot stack for Apple Silicon (thin EL2 hypervisor `unified-m1n1-win`, EDK2 `AsiWinPkg`, and ARM64 WDK drivers) built under a Spec-Driven Development (SDD) workflow gated by `verify_specs.py` (`18/18` checks).

---

## 2. Per-Project Matrix: Dates, Stack, AI Models, and Verification Gates

| Project | Timeline & Key Milestones | Technical Stack | AI Models & Agentic Tools | Automated Verification Gates |
| :--- | :--- | :--- | :--- | :--- |
| **[Buckshot Roulette](/games/buckshot-roulette/)** | Apr 8 – Jul 18, 2026 (60 FPS runtime); Nov 18–28 → `Build 116` (Nov 27) → `Build 127 / v55` (Dec 7) | `gd2cpp-wiiu`, C++20 coroutines (`379` managers), `28` GX2 shaders, `AXAudioEngine`, IMA-ADPCM, Wii Remote `3 kHz` ADPCM | Apr–Jul: Gemini CLI, ChatGPT/Codex, Claude Code (`claude-sonnet-4-5`, `Session.md` "1:1 Prod, No MVP"); Nov–Dec: OpenAI Codex (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.2-sol`) | Host `ASan` / `UBSan` runs, `693` animation/physics curve reference samples, WUP crypto verification (`AES` / `TMD` / `H0–H3`), Cemu + physical Wii U tests |
| **[Kraken](/mac/kraken/)** | Sep 14, 2026 – present (live since Sep 16: `85` days; kext builds 1–11: Sep 26–29) | Rust (`kraken-core`, `redb`, FastCDC, BLAKE3, LZ4/Zstd, Reed-Solomon), NFSv3 loopback, `KrakenFS.kext` (`arm64e`), SwiftUI | Multi-agent CLI/IDE sessions (Codex, Claude Code, Antigravity) with strict kernel-transport / storage-engine isolation | `303` unit tests, `79` crash tests, `85`-day live volume scrub (`469.17 GB → 180.73 GB`, `2.60×`, `0` lost files) |
| **[Epidaurus](/mac/epidaurus/)** | Oct 20 – Nov 22, 2026 (`v0.2.0`) | Rust + FFmpeg 9 + C ABI, SwiftUI / AppKit, VVdeC (H.266), Dolby Atmos TrueHD → HRTF, `libtorrent 2.1.2` | CLI/IDE agents for C ABI bridging, decode pipeline, and SwiftUI client | C ABI verification, NEON decode profiling (`302 FPS` 4K10), HDR10 / EDR and torrent streaming checks on Apple Silicon |
| **[Slime Rancher](/games/slime-rancher/)** | Nov 11–28 → `v42` (Nov 27) → `v45 NoLog` (Dec 7) | Unity `2017.1 → 5.6.5p4` Full-AOT (`50,736` methods), `4,184` GX2 shaders, `slime_wiiu.rpl` (Paired Singles Core 2) | Agent-assisted asset migration, GX2 shader pipeline, and native `.rpl` offloading | 100% Full-AOT verification (zero JIT fallback), WUP crypto validation (`AES` / `TMD` / `H0–H3`), console MEM1/MEM2 profiling |
| **[Subnautica](/games/subnautica/)** | Nov 13–24, 2026 (`R&D v18`) | Unity `5.6.5p4` Full-AOT (`45,582` methods), `5,600` GX2 shaders, Single-RT WBOIT, `fmodstudio.rpl` | OpenAI Codex (`gpt-6-luna`, `gpt-6.1-sol`, `gpt-6.1-terra`) | Full-AOT build validation, `.rpl` link & WUP crypto checks (`AES` / `TMD` / `H0–H3`), separate Cemu and Wii U benchmarks |
| **[Minecraft: Wii U Edition](/games/minecraft/)** | Nov 18–22 → Dec 7 update (`Update v688`) | RedHills (Clang 19 / Green Hills ABI), LLVM 22, WUT; TV `720p→1080p` AMD CAS + DRC `480p`, 2P Miles/AX | Upstream (per `docs/overview.md`): **Claude Opus 5.5** coordinator/workers and earlier **Sol / Fable / Luna / Opus 5**; Parhelio: OpenAI Codex (`gpt-6-luna`, `gpt-6.2-sol`) | Static `crscan.py` scanner (Cemu JIT condition-register safety), WUP crypto verification (`AES` / `TMD` / `H0–H3`), `.wuhb` and WUP console tests |
| **[Parhelio Site, Wiki & Launcher](/infrastructure/parhelio-launcher/)** | Nov 22–27, 2026 (launched as REAL // LAB → rebranded Parhelio Nov 27) | React/Vite, Docusaurus (RU/EN), Rust + Tauri v2 (`v1.0.0`), `SmartMirror` (Cloudflare R2 + Cloud.ru + Yandex OS) | OpenAI Codex (`gpt-6.2-sol`, `gpt-6.2-astra`) + Antigravity | `tsc -b && vite build && docusaurus build`, broken-link and locale checks, CI build matrix (`macOS` / `Windows` / `Linux`), CORS & mirror `HEAD` probes |
| **[Animal Crossing: NH](/games/animal-crossing/)** | Nov 25 → Wave 9 (Nov 27) → **Wave Q10.5** (Dec 10) | Switch `v1.0.0` `AArch64 → PPC32` static recompilation, `13` Cafe OS modules, `78` HLE files (`2,131` override PCs) | OpenAI Codex (`gpt-6.1-sol`, `gpt-6.2-astra`) + Claude + Antigravity | `Unicorn` `0-ULP` differential tests for HLE, `10/10` binary contracts, WUP crypto checks, physical Wii U benchmarks (`~21–24 FPS`) |
| **[AsiWin (`w11`)](/macwin/architecture/)** | Nov 25 → `1.0.0-dev.1` (Dec 3) → Wave 32 M2 & live M4 `T8132` (Dec 8–10) | EL2 hypervisor `unified-m1n1-win`, EDK2 `AsiWinPkg`, `asi-acpigen` (7 SoCs), `7` ARM64 WDK drivers | Spec-Driven Development (SDD) multi-agent workflow separating specification from implementation | `verify_specs.py` (`18/18` checks), AST guard, `iasl -d` roundtrip across `7/7` SoC profiles, `AppleVgicSelfTestDxe` (`53/53`), live MacBook Air M2 & M4 `T8132` bring-up |

---

## 3. Why Multi-Agent AI Engineering Worked on Bare-Metal Targets

Applying language models directly to low-level code (32-bit PowerPC, ARM64 EL2, kernel extensions, WDK drivers, static recompilers) typically fails through silent memory corruption, ABI mismatches, and regressions. Across Parhelio, these failure modes were controlled not through "prompt engineering," but through **explicit division of labor between human architecture, agentic implementation workers, and deterministic automated verification gates**.

```mermaid
flowchart LR
    Human["Human Engineer\nArchitecture, RAM/eDRAM budgets,\nhardware captures, and invariant design"]
    Spec["Specification & Constraints\n(Session.md, SDD specs, ABI contracts)"]
    Agents["AI Implementation Workers\n(Codex / Claude Code / Antigravity:\nporting, HLE generation, shaders, drivers)"]
    Gates["Automated Verification Gates\n(Unicorn 0-ULP, 10/10 contracts, crscan.py,\nASan/UBSan, verify_specs.py 18/18, WUP crypto, 303+79 tests)"]
    HW["Real Hardware Test\n(Nintendo Wii U, MacBook Air M2,\nMacBook Pro M4 / M4 Max)"]

    Human --> Spec
    Spec --> Agents
    Agents --> Gates
    Gates -->|"Gate failure: exact diagnostic log"| Agents
    Gates -->|"All gates passed"| HW
    HW -->|"Telemetry, crash dumps, FPS, traces"| Human
```

### Core Engineering Mechanisms in the Loop

1. **Human ownership of architecture, hardware budgets, and bench validation.**
   Selecting the porting strategy (C++20 transpilation vs. Full-AOT vs. static recompilation), enforcing MEM1 (`32 MB`) and MEM2 (`1 GB`) budgets, defining the EL2 ↔ EL1 boundary in AsiWin, and capturing real failure traces on physical Wii U, MacBook Air M2, and M4 hardware remain strictly human responsibilities. Agents do not guess console or silicon behavior — they operate on captured exception dumps, exact address tables, and testable invariants.
2. **Deterministic automated verification gates instead of manual line-by-line review.**
   Every high-risk codebase carries its own machine-checkable correctness oracle:
   - **Animal Crossing: NH:** differential HLE testing against the `Unicorn` CPU emulator at `0-ULP` tolerance plus `10/10` binary contracts that catch `AArch64` ↔ `PPC32` ABI drift before console deployment.
   - **Minecraft: Wii U Edition:** `crscan.py` static scanning to catch PowerPC condition-register (`CR`) patterns that trigger Cemu JIT miscompilation, combined with WUP cryptographic verification.
   - **Buckshot Roulette:** host-side `ASan` / `UBSan` runs and `693` curve reference samples checked against the original engine to eliminate timing and animation drift.
   - **WUP packaging across all Wii U ports:** independent verification of `AES-CBC` encryption, `TMD` metadata, and `H0–H3` hash trees prior to console install or mirror upload.
   - **AsiWin (`w11`):** Spec-Driven Development enforced by `verify_specs.py` (`18/18` structural checks) and an AST guard preventing invariant drift between the EL2 hypervisor, generated ACPI tables, and ARM64 WDK drivers.
   - **Kraken:** `303` unit tests and `79` crash tests validating `redb` and segment durability, backed by `85` consecutive days of live scrubbing on a production workstation volume (`0` lost files).
3. **Scoped wave execution and model handoffs over persisted state.**
   Large changes are broken into bounded waves (Wave cycles in ACNH and AsiWin, numbered kext builds in Kraken) with explicit state recorded in repository specs (`Session.md`, SDD files, binary contracts). When one model hits a context or accuracy ceiling, another model picks up cleanly against the same automated test suite without losing verified progress.
4. **Mandatory closure on real hardware.**
   Host tests and emulators (Cemu, QEMU) serve strictly as pre-flight gates, never as final proof. Every milestone — such as `~21–24 FPS` in ACNH Wave Q10.5 on Wii U, `0 BugChecks` in AsiWin on MacBook Air M2, or `KrakenFS.kext` builds `1–11` on Apple Silicon — is recorded only after verification on physical hardware.

---

## 4. Takeaways and Practical Boundaries

Fifteen months of development across Parhelio demonstrate that multi-agent coding workflows allow a single engineer to sustain parallel bare-metal, hypervisor, and console porting tracks — **provided that every generation step is bounded by fast, deterministic verification oracles**. Where no automated oracle exists yet (such as initial bring-up of an undocumented SoC or a rare hardware race in a driver), progress remains bounded by physical bench instrumentation, trace capture, and manual root-cause analysis.
