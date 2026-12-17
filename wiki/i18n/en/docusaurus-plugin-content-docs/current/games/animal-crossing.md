---
id: animal-crossing
title: "Animal Crossing: New Horizons (Wii U) — Static Recompilation AArch64 → PPC32"
sidebar_label: "Animal Crossing: NH"
sidebar_position: 4
description: "Technical documentation of the static recompilation of Animal Crossing: New Horizons v1.0.0 from Nintendo Switch (ARM64/NVN) to Wii U (PowerPC32/GX2): Wave W.10.3-safe release, 149,716 functions, 2,278 C HLEs, 7,459 GX2 shaders, and retail Wii U benchmarks."
---

# Animal Crossing: New Horizons (Wii U) — Static Recompilation AArch64 → PPC32

:::info Published Release · Wave W.10.3-safe & Clean-Room Builder
The published WUP package **`ACNH_WiiU_NoLog-WUP.zip`** (`3.54 GB` / `3,802,936,766 B`, install path `sd:/install/ACNH_WiiU_WUP_NoLog/`, Title ID `0005000021AC0001`, 31 files: `22 .app` + `6 .h3` + `title.tmd`/`title.tik`/`title.cert`) installs on a Wii U running CFW with sigpatches via **WUP Installer GX2** or **NUSspli**. A clean-room local builder pipeline from your own Nintendo Switch `v1.0.0` copy is also available through **Parhelio Launcher 1.4.1**, the standalone **ACNH Wii U Builder 1.4.1** app, and the headless **`acnh-wiiu-builder`** CLI (Section 7).

The release builds on the **Wave W.9** core plus 4 **W.10.2-safe** user fixes, the **W.10.3-safe** Tent-exit UI Draw/Worker1 fix, and the `[partitions.cemu]` memory budget fix for default `30 FPS` Cemu operation. A continuous 37-minute gameplay run on retail Wii U hardware verified `18.70 FPS` average outdoors in `MainField` (up to `20.55 FPS`), `21.75 FPS` indoors/tent, `21.10 FPS` on the Title Screen, `0` crashes, and `23 MiB` free MEM2 (`0 ORANGE`).
:::

## 1. Project Specification and Hardware Context

Unlike emulators relying on runtime JIT translation, the system translates the `main` binary and the reachable subset of `sdk` into native Cafe OS executable modules at offline build time. All work stays strictly within Wii U hardware quotas without memory expansion or dynamic code generation. The reusable core of this pipeline is also published as a standalone toolkit at [switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp).

| Parameter | Value |
|---|---|
| **Release milestone** | **Wave W.10.3-safe** (Wave W.9 core + 4 W.10.2-safe user fixes + W.10.3-safe Tent-exit UI Draw/Worker1 fix) |
| **Source build (Switch)** | Animal Crossing: New Horizons `v1.0.0` (`01006F8002326000`, AArch64 LE, NVN, 14 languages) |
| **Wii U Title ID / code** | `0005000021AC0001` / `WUP-P-ACNH` |
| **Target CPU** | Espresso PowerPC 750CL, 3-core Big-Endian SMP @ 1.24 GHz (L2: `2 MB` on Core 1, `512 KB` each on Core 0 and Core 2) |
| **Target GPU and memory** | Latte R600/R700 @ 550 MHz; `32 MB` MEM1 eDRAM + MEM2 DDR3 + `29.7 MiB` Foreground Bucket heap (`23 MiB` free MEM2, `0 ORANGE`) |
| **Executable modules (`code/`)** | `13` Cafe OS modules (`acnh.rpx` + 12 `.rpl`); `149,716` lifted functions; `5,648,639` dead `R_PPC_NONE` relocations stripped (`92.03%`, `-64.64 MiB` boot zlib); `100%` vtable coverage (`76,042 / 76,042`) |
| **Native HLEs and shaders** | `2,278` unique native C HLEs (`0-ULP` Unicorn verified, `5,655+` Paired-Singles SIMD); `7,459` translated GX2 shaders (`0` R600 audit errors) |
| **RomFS / published WUP size** | `66,793` files in 3 `WRFX v2` `.pak` archives (`3,352.8 MiB`) → **`ACNH_WiiU_NoLog-WUP.zip`** (`3.54 GB` / `3,802,936,766 B`) |
| **WUP layout & installation** | `31` files (`22 .app` + `6 .h3` + `title.tmd`/`title.tik`/`title.cert`), path `sd:/install/ACNH_WiiU_WUP_NoLog/`, WUP Installer GX2 or NUSspli (CFW + sigpatches); local clean-room build via **Parhelio Launcher 1.4.1**, **ACNH Wii U Builder 1.4.1**, or **`acnh-wiiu-builder`** CLI |
| **Port repository** | [Nikita56792/acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) (ACNH port sources, runtime, HLEs, NVN→GX2, WLZ4, no Switch dumps) |
| **Recompilation toolkit** | [Nikita56792/switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) (reusable Switch AArch64/NVN → Wii U PPC32/GX2 static recompilation toolkit, ~165 files / ~183K LOC, GPL-3.0) |

---

## 2. Static Recompiler Architecture (AArch64 → C → PPC32)

The offline pipeline (`tools/recomp/`: `nso.py`, `analyze.py`, `lifter.py`, `simd_c.py`, `gen.py`, `rpl_pack.py`) decodes `149,716` functions from the `main` binary and reachable routines from `sdk`, lifts them into a C intermediate representation with explicit Little-Endian memory access emulation (`guest_mem.h`), and compiles them via `devkitPPC` into native PowerPC32 code. The reusable static recompilation core is maintained in the companion open-source repository [Nikita56792/switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) (~165 files / ~183K LOC, GPL-3.0).

```mermaid
flowchart TD
    subgraph OFFLINE["Offline Build Pipeline (acnh-wiiu-recomp / switch-wiiu-recomp)"]
        NSO["Switch NSO: main and sdk (149,716 functions, 76,042 vtables)"] --> LIFT["AArch64 to C Recompiler + 5,648,639 R_PPC_NONE stripped"]
        LIFT --> MODS["13 Cafe OS Modules: acnh.rpx + 12 .rpl (-64.64 MiB boot zlib)"]
        SHD["7,459 Maxwell Shaders"] --> SCONV["maxwell_to_latte.py -> CafeGLSL -> r600_audit.py (0 errors)"]
        SCONV --> SPAK["wiiu_shaders.pak + CB1 metadata"]
        ROM["Switch RomFS (66,793 files, 14 languages)"] --> RCONV["convert_romfs.py (WLZ4 + BC1-BC5) + 582 .bars IMA-ADPCM"]
        RCONV --> RPAK["WRFX v2: 3 .pak (3,352.8 MiB) + romfs_index.bin"]
    end

    subgraph RUNTIME["Runtime on Wii U SoC (3-Core Espresso SMP + Latte + AX)"]
        C1["Core 1 (2 MB L2): AcnhMain + acnh_hot_0.rpl + 2,278 C HLEs (5,655+ PS SIMD)"]
        C0["Core 0 (512 KB L2): AcnhGx2Owner (async GX2) + SMP workers"]
        C2["Core 2 (512 KB L2): 48 kHz AX DSP + async save (0.33-0.43 s) + SMP workers"]
        GPU["Latte GX2 (MEM1 32 MB): 8-step 3D DRS 324p-576p, Luma-FXAA 3.11, Direct 576p HW Scanout + 720p HUD"]
        AX["sndcore2 AX DSP: 48 kHz stereo + 582/582 .bars IMA-ADPCM"]

        C1 -->|"cmdbuf record + FIFO"| C0
        C0 -->|"GX2 replay + zero-copy UBO"| GPU
        C2 -->|"PCM16 / IMA-ADPCM / effects"| AX
        C1 <-->|"Direct-WLZ4 + WRFX v2"| RPAK
        C0 <-->|"R600 bytecode"| SPAK
    end

    MODS --> C1
```

### 2.1 Partitioning into 13 Cafe OS Modules, Vtables, and Relocation Stripping

A single monolithic `.rpx` exceeds linker constraints and degrades instruction locality on 32-bit PowerPC. Recompiled code is split into `13` Cafe OS modules with explicit hotness stratification:

| Module | Purpose and Build Profile |
|---|---|
| `acnh.rpx` | Core runtime, SMP scheduler, `2,278` unique C HLEs, `fontll`/AES/`nn_nfp`, NVN → GX2, audio, FS |
| `acnh_rt.rpl` | Runtime bridge for RPLs: fast `rt_dispatch`, `memcpy`/`memmove`/`memset` using `dcbz`/`dcbt`/`lfd`/`stfd` |
| `acnh_hot_0.rpl` | PGO-ordered hot module; active working set fits inside Core 1's 2 MB L2, with the cold `zzz_slow` tail built with `-Os` |
| `acnh_main_0..8.rpl` | Cold and warm `main` functions (9 balanced segments) |
| `acnh_sdk_0.rpl` | Reachable Nintendo SDK functions, including hot Monotype `nn::fontll` routines built with `-O2` |

The final RPL linking and packaging pipeline resolves two systemic static-recompilation bottlenecks:
- **Dead `R_PPC_NONE` relocation stripping**: **`5,648,639`** dead relocation entries (`92.03%`) are stripped across the 13 modules, cutting compressed boot payload size (`boot zlib`) by **`64.64 MiB`** and reducing Cafe OS module load overhead.
- **Complete virtual table coverage**: **`100%` vtable coverage (`76,042 / 76,042`)** eliminates unresolved indirect dispatch targets across game and SDK C++ hierarchies.

### 2.2 PPC32 Register Budget, Type Narrowing, and Invariants

The primary architectural mismatch between AArch64 and PowerPC 750CL is register width and count: 31 64-bit GPRs (`x0..x30`) and 32 128-bit SIMD registers on Switch versus 32-bit GPRs and 32 FPRs/Paired Singles on Espresso. Keeping all `x0..x30` in a memory-backed `Cpu *c` struct generates heavy load/store traffic. `gen.py` implements the following passes:

1. **Register-budgeted promotion (`10/18` PPC32 registers)**: local variables are promoted to registers based on whether the function makes calls (cap of `<= 8` local `float` values in non-leaf functions and `<= 10` in leaf functions), cutting stack spills by `68.3%`.
2. **Automatic 32-bit narrowing (`_wN` and `_sp32`)**: because the guest arena resides in the lower 32 bits of the address space (`upper32 == 0`), static analysis proves pointers and counters fit in 32 bits, eliminating 64-bit arithmetic on the 32-bit ALU.
3. **Inlining and cold bypasses**: short leaf functions are inlined directly inside `acnh_hot_0.rpl`, and direct cold bypasses (`__cxa_guard_acquire`, `GetTlsValue`/`SetTlsValue`, and `libc` calls via `acnh_rt.rpl` without `errno`/`getreent` wrappers) are injected across `acnh_main_0..8.rpl`.
4. **Protection against `FTZ=1` (subnormal-to-zero)**: on Espresso with `FPSCR[NI]=1`, passing raw 32-bit integers in `0x00000001..0x007FFFFF` through `lfs -> stfs` zeroed out `gridX` and `instance_count`, causing 3D terrain to disappear. Backward CFG analysis (`v_unsafe`) forbids loading raw 32-bit words into `float`, and `SCVTF`/`UCVTF` lift through integer `v_get32`.
5. **Memory headroom via Foreground Bucket heap**: allocating a **`29.7 MiB` Foreground Bucket heap** leaves **`23 MiB` of free MEM2** (`0 ORANGE` memory pressure events) across continuous 37-minute gameplay on retail Wii U hardware.
6. **Strict build flags and WUP packaging invariants**: all 13 modules compile with `-fno-jump-tables -fno-if-conversion -fno-if-conversion2`; automated binary auditing guarantees `0` `lwarx`/`stwcx.` instructions with `rA != 0` and `0` unresolved `b .` branches across all 12 `.rpl` modules. Packaging enforces Cafe OS limits (`31` files in title under the `256` cap: `22 .app` + `6 .h3` + `title.tmd`/`title.tik`/`title.cert`, no `._*` metadata files, and cryptographic verification).
7. **Clock synchronization (`mftb` clock-skew)**: routing guest timers through `g_hooks.rt_ticks()` (aligned with `OSGetSystemTime()`) avoids clock drift and spin loops in `TimedWaitLightEventImpl`.

### 2.3 Workload Distribution Across 3-Core Espresso SMP

The scheduler in `runtime/core/kernel.c` assigns subsystems across the three Espresso cores according to L2 cache asymmetry:

- **Core 1 (`2 MB L2`)**: runs the main game thread (`AcnhMain`) and the hot working set in `acnh_hot_0.rpl` so simulation code is not evicted from the 2 MB L2 cache.
- **Core 0 (`512 KB L2`)**: runs the dedicated asynchronous GX2 owner (`AcnhGx2Owner`) plus SMP workers during spare quanta.
- **Core 2 (`512 KB L2`)**: runs the `48 kHz` AX DSP audio pipeline, asynchronous save writes (**`0.33–0.43 s`** without stalling the main loop), and SMP workers.
- **Scene transition synchronization (W.10.3-safe)**: fixes the Tent-exit UI Draw / Worker1 synchronization issue, preventing hangs or draw corruption when leaving indoor/tent scenes back to `MainField`.

---

## 3. Native C HLEs and Differential Verification

The hottest compute loops, where even optimized recompiled C falls behind hand-written code due to AArch64 NEON semantics, are reimplemented in native C. **Wave W.10.3-safe** ships **`2,278` unique native C HLEs** utilizing **`5,655+` Paired-Singles SIMD** instructions on Espresso (`__WIIU__`).

### 3.1 Scope of the 2,278 Native C HLEs and Paired-Singles SIMD

The native C HLE library covers performance-critical game and SDK workloads:
- `g3d` skeletal animation (`CalculateWorldMatrix`, `CalculateMtxBlock`, Euler → Mat34), scene-object transform and culling loops;
- foliage physics and 2D/3D wind-grid solvers, cylindrical world curvature, 8-corner OBB, frustum building, occlusion polygon clipping, and LiSPSM 4×4 matrix builders;
- `nn::vfx` particle updates, UI2D hierarchy traversal, BCSV indexing, and worker audio unpacking;
- `nn::fontll::ScalableFontEngine` (memoized `SetFont`, `CheckGlyphExist`/`GetKerning` caching, native `AcquireOtfKerning*` table parsing);
- native cryptographic primitives (`AES-128-CTR` and `CBC-MAC` using 4 KB T-tables for save data), rumble (`VibrationNode::Update`), and NFC/amiibo (`nn_nfp`).

:::note Engineering Trade-off: HLE Viability Boundary
Profiling showed that moving ultra-small leaf functions of 1–11 instructions or dispatchers with heavy `guest_call` callbacks into `hle_override` degrades performance: cross-module call overhead exceeds the function body itself and blocks inlining within `acnh_hot_0.rpl`. Such routines remain in the recompiled hot module; only genuine compute kernels are lifted into C HLEs.
:::

To preserve bit-exact accuracy, implicit FP contraction is disabled across all HLEs (`#pragma STDC FP_CONTRACT OFF`), and `fmla`/`fmls` operations are expressed with explicit `fmaf()`. On the target Wii U build (`__WIIU__`), vector kernels leverage Espresso's hardware **Paired-Singles SIMD** (`psq_l`, `ps_mul`, `ps_muls0`, `ps_madd`, `ps_madds0` — **`5,655+`** operations total), executing two 32-bit floating-point operations per cycle while maintaining single-rounding FMA semantics:

```c
/* 4-element vector FMA snippet (runtime/hle/, __WIIU__) */
__asm__ volatile (
    "psq_l     %[va0], 0(%[a]), 0, 0\n\t"
    "psq_l     %[va1], 8(%[a]), 0, 0\n\t"
    "psq_l     %[vc0], 0(%[acc]), 0, 0\n\t"
    "psq_l     %[vc1], 8(%[acc]), 0, 0\n\t"
    "ps_madds0 %[vr0], %[va0], %[s], %[vc0]\n\t"
    "ps_madds0 %[vr1], %[va1], %[s], %[vc1]\n\t"
    ...
);
```

On the host build (for Unicorn verification), the same helpers compile to scalar `fmaf()` calls, guaranteeing bit-for-bit equivalence between the AArch64 reference and PowerPC 750CL code.

### 3.2 Differential Testing (Unicorn ARM64 vs. C)

All **`2,278`** unique native C HLEs are validated by an automated differential harness running the original Switch ARM64 machine code under Unicorn against the native C implementation on identical randomized and boundary inputs, comparing registers and memory buffers bit-for-bit. Every compute HLE meets the **`0-ULP`** acceptance criterion.

---

## 4. Graphics Translator NVN → Latte GX2 (Core 0)

The graphics subsystem (`runtime/nvn/` and `runtime/nvn/gx2/`) translates Nintendo Switch NVN commands into Latte GX2 calls, decoupling command-buffer recording on Core 1 from asynchronous replay on Core 0.

### 4.1 Offline Compilation of 7,459 Shaders (Maxwell → R600)

ACNH shaders are extracted from Maxwell binaries and processed through an offline pipeline (`tools/shaders/`):

`Maxwell bytecode` → `maxwell_cli` → `GLSL 420` → `CafeGLSL` → `R600 .gsh` → auto-patcher and auditor `r600_audit.py` → big-endian package **`wiiu_shaders.pak`** and constant-buffer metadata.

- **`7,459`** translated GX2 shaders validated with **`0` R600 audit errors** (`errors: 0`, `r123_collisions: 0`, `zero_ubo_tex_ld_vs: 0`).

### 4.2 Asynchronous GX2 Queue, Caches, and Zero-Copy UBOs

1. **Fast recording and asynchronous FIFO ring**: `cmdbuf.c` uses a `rec_try_fast()` fast path with intra-buffer state deduplication and dispatches packets into an asynchronous queue drained by `AcnhGx2Owner` on Core 0.
2. **`GX2Invalidate` coalescing**: iterative pre-staging via `prestage_scan_frames()` (supporting nested `CMD_CALL`) batches cache invalidations prior to render pass start, cutting per-frame `GX2Invalidate` calls by roughly `90%`.
3. **Zero-copy coherent UBOs**: hardware-coherent constant buffers are passed without copying via a double-buffered `ubo_ring`.
4. **Non-coherent BFRES cache and linear font atlases**: a 2,048-slot `(ga, sz)` cache with a 128-byte sample hash in `gx2_textures.c` eliminates `ExpHeap` page-reuse artifacts and saves DDR3 bandwidth, while a full-row hash scanner (`hash_guest_linear_tex()`) with pre-pass sync prevents dropped narrow glyphs on the first frame of dialogue boxes.

### 4.3 MEM1 eDRAM Budget, 8-Step DRS, Luma-FXAA 3.11, and Direct 576p HW Scanout

The high-bandwidth MEM1 pool (`32 MB eDRAM`) keeps hot render targets off slow MEM2 DDR3:

- **Shadow map in MEM1**: the persistent shadow surface (`D16 + HiZ`) stays pinned in MEM1 without reallocation across 3D resolution changes, using throttled updates with immediate forced redraws on rapid camera movement.
- **8-step 3D-only Dynamic Resolution Scaling (DRS `324–576p`)**: the controller adjusts 3D render resolution via the `RScale` UBO across 8 hardware-aligned `64×36` steps without reallocating MEM1 surfaces:

| Step | Scale | 3D Resolution | Notes |
|---|---:|---:|---|
| 1 (min) | `56.25%` | `576×324` | Floor of the 8-step 3D-only DRS ladder |
| 2 | `62.50%` | `640×360` | 1-pass **Luma-FXAA 3.11** activation threshold (`DRS >= 62.5%`) |
| 3 | `68.75%` | `704×396` | Stepped scaling with Luma-FXAA 3.11 |
| 4 | `75.00%` | `768×432` | Stepped scaling with Luma-FXAA 3.11 |
| 5 | `81.25%` | `832×468` | Stepped scaling with Luma-FXAA 3.11 |
| 6 | `87.50%` | `896×504` | Tent recovery target (`87.5%`) |
| 7 | `93.75%` | `960×540` | Stepped scaling with Luma-FXAA 3.11 |
| 8 (max) | `100.00%` | `1024×576` | Full 3D resolution (`576p`) |

- **1-pass Luma-FXAA 3.11, native 720p HUD, and Direct 576p HW Scanout**: anti-aliasing runs as a single-pass **Luma-FXAA 3.11** pass whenever `DRS >= 62.5%` (with tent recovery at `87.5%`), 3D output uses **Direct 576p HW Scanout**, and all HUD/UI elements (text, icons, dialogues) render at native **`1280×720`** on top.

---

## 5. Audio, RomFS Repacking, Off-TV Play, and amiibo/NFC

### 5.1 Audio Subsystem (`48 kHz` AX DSP and `582/582` `.bars` IMA-ADPCM)

`runtime/services/audio_wiiu.c` implements Switch guest audio services `audren:u` and `audout:u` over the hardware **`sndcore2` AX DSP** (`48 kHz` stereo, synchronized TV and DRC output) on Core 2 alongside asynchronous save writes (`0.33–0.43 s`). Supported features include PCM16, `SNDI` splitters, submixes, the DSP effects graph (`BufferMixer`, `Aux`, `Delay`, `Reverb`, `I3dl2Reverb`, `BiquadFilter`), and full **`.bars` IMA-ADPCM** bank playback: all **`582 / 582`** banks verified with `stale=0`.

### 5.2 RomFS Repacking (`66,793` Files → `3,352.8 MiB`) and Media

The original Switch RomFS (`66,793` files, **14 languages**) contains thousands of Zstd/Yaz0 archives and ASTC/BC6H/BC7 textures in Tegra GOB tiling. The offline asset pipeline rebuilds all resources for Wii U hardware:

1. **Archive repacking to `WLZ4`**: `.zs` (Zstd) and `.szs` (Yaz0) archives are repacked into `WLZ4`, decompressed at runtime via the **Direct-WLZ4 bypass** (`fs_rom_try_direct_wlz4`).
2. **Texture transcoding**: inside SARC → FRES (BFRES v9) → BNTX containers, ASTC/BC6H/BC7 textures are transcoded into Latte-native **BC1–BC5** formats with linear layout (`tile_mode = 1`, `flags |= 0x80`) and automatic `ResourceSizeTable.srsizetable` (RSTB) recalculation.
3. **`WRFX v2` packaging**: all **`66,793` files** are packed into **3 `WRFX v2` `.pak` archives** totaling **`3,352.8 MiB`** with a binary hash index `romfs_index.bin`, eliminating boot-time directory scans and meeting Cafe OS title limits. Save writes run asynchronously on Core 2 in **`0.33–0.43 s`**.
4. **Intro movie (`OpeningMovie`)**: `OpeningMovie.webm` (VP9 + Vorbis) is transcoded for the Wii U hardware `H264DEC` decoder into an **H.264 Main Profile Level 4.0 `1280×720@30fps` Annex-B** stream without B-frames plus uncompressed `48 kHz` stereo `OpeningMovie.s16be.pcm` for direct AX DMA playback.

| RomFS / Release Artifact | Source Format (Switch) | Target Format (Wii U) | Final Size / Count |
|---|---|---|---|
| Archives and assets (`66,793` files, 14 languages) | Zstd/Yaz0 + Tegra ASTC/BC6H/BC7 | 3 `WRFX v2` `.pak` (`WLZ4` + linear BC1–BC5) | **`3,352.8 MiB`** |
| Audio banks | Switch `.bars` | IMA-ADPCM for `48 kHz` AX DSP | **`582 / 582`** (`stale=0`) |
| `OpeningMovie` video | `OpeningMovie.webm` (VP9 + Vorbis) | `OpeningMovie.h264` (`720p30` Main L4.0) + `.s16be.pcm` | `34.3 MB` + `12.5 MB` |
| Published WUP release | Switch NSP (`v1.0.0`) | **`ACNH_WiiU_NoLog-WUP.zip`** (`sd:/install/ACNH_WiiU_WUP_NoLog/`) | **`3.54 GB`** (`3,802,936,766 B`), `31` files (`22 .app` + `6 .h3` + `title.tmd`/`tik`/`cert`) |

### 5.3 Off-TV Play, Input, and amiibo/NFC (`nn_nfp`)

Display output mirrors to the Wii U GamePad at its native **`854×480`** resolution (Off-TV Play), and `runtime/hle/input_wiiu.c` plus `nn_nfp` provide:
- buttons, analog sticks, and rumble on the **Wii U GamePad** and **Wii U Pro Controller**;
- calibrated resistive GamePad touchscreen mapped to Switch **`1280×720`** touch coordinates;
- **amiibo / NFC** support via the GamePad's built-in NFC reader (`nn_nfp`).

---

## 6. Retail Wii U Benchmarks and Wave W.10.3-safe Verification

The metrics below were verified across a **continuous 37-minute gameplay session on retail Nintendo Wii U hardware** running the **Wave W.9** core plus 4 **W.10.2-safe** user fixes and the **W.10.3-safe** Tent-exit UI Draw/Worker1 fix.

| Scene / Metric | Retail Wii U Result (Wave W.10.3-safe) | Notes |
|---|---|---|
| **Outdoor (`MainField`)** | **`18.70 FPS`** avg (up to **`20.55 FPS`**) | 8-step 3D-only DRS (`324–576p`) + 1-pass Luma-FXAA 3.11 + Direct 576p HW Scanout |
| **Indoor / Tent** | **`21.75 FPS`** | `87.5%` tent DRS recovery + Tent-exit UI Draw/Worker1 fix |
| **Title Screen** | **`21.10 FPS`** | Native `720p` HUD composited over 3D scene |
| **Stability (37-min continuous run)** | **`0` crashes** | Uninterrupted gameplay session |
| **MEM2 headroom** | **`23 MiB` free (`0 ORANGE`)** | Enabled by the **`29.7 MiB` Foreground Bucket heap** |
| **Async save time** | **`0.33–0.43 s`** | Offloaded to Core 2 without main-thread stalls |
| **Audio banks (`.bars`)** | **`582 / 582` (`stale=0`)** | 48 kHz AX DSP + IMA-ADPCM |
| **Hardware-Twin predictive model** | **`RMSE = 0.611 FPS`** | Offline hardware performance prediction against retail Wii U |

### 6.1 Hardware-Twin Model, Release Installation, and Companion Toolkit

1. **Hardware-Twin predictive model (`RMSE = 0.611 FPS`)**: to evaluate HLE, L2 cache, and DRS changes before every full WUP repack/install cycle on hardware, performance is predicted using a calibrated Hardware-Twin model with **`RMSE = 0.611 FPS`** against retail Wii U measurements.
2. **Installing `ACNH_WiiU_NoLog-WUP.zip` or building locally from a Switch `v1.0.0` copy**:
   - extract `ACNH_WiiU_NoLog-WUP.zip` (`3.54 GB` / `3,802,936,766 B`) to `sd:/install/ACNH_WiiU_WUP_NoLog/` and install (`Title ID: 0005000021AC0001`, 31 files: `22 .app` + `6 .h3` + `title.tmd`/`title.tik`/`title.cert`) using **WUP Installer GX2** or **NUSspli** (Wii U with CFW and sigpatches required);
   - or build a WUP package or unpacked `code/`/`content/`/`meta/` folder locally from your legal Switch `v1.0.0` copy using **Parhelio Launcher 1.4.1**, standalone **ACNH Wii U Builder 1.4.1**, or the **`acnh-wiiu-builder`** CLI (see Section 7).
3. **Reusable toolkit repository**: the game-agnostic Switch AArch64/NVN → Wii U PPC32/GX2 static recompilation toolchain is published separately at [Nikita56792/switch-wiiu-recomp](https://github.com/Nikita56792/switch-wiiu-recomp) (~165 files / ~183K LOC, GPL-3.0), alongside the ACNH port repository [Nikita56792/acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp).

### 6.2 Wave W.10.3-safe Release Acceptance Criteria

The published build satisfies the following verified invariants:

```text
1. PPC32 modules (13 Cafe OS modules): 149,716 lifted functions, 5,648,639 dead R_PPC_NONE stripped (92.03%, -64.64 MiB boot zlib),
   100% vtable coverage (76,042 / 76,042), 0 lwarx/stwcx. with rA != 0, 0 unresolved b . in 12 .rpl.
2. GX2 shaders (r600_audit.py): 7,459 translated shaders, 0 R600 audit errors.
3. Native C HLEs (Unicorn ARM64 vs. C): 2,278 unique HLEs, 0-ULP verified, 5,655+ Paired-Singles SIMD.
4. Assets, audio, and localization: 66,793 files in 3 WRFX v2 .pak (3,352.8 MiB), 582/582 .bars IMA-ADPCM (stale=0),
   14 languages, nn_nfp amiibo/NFC support.
5. Retail Wii U validation (37 min): MainField 18.70 FPS (up to 20.55), Indoor/Tent 21.75 FPS, Title 21.10 FPS,
   0 crashes, 23 MiB free MEM2 (0 ORANGE) via 29.7 MiB Foreground Bucket heap, Hardware-Twin RMSE = 0.611 FPS.
6. Published WUP package: ACNH_WiiU_NoLog-WUP.zip (3.54 GB / 3,802,936,766 B), Title ID 0005000021AC0001,
   31 files (22 .app + 6 .h3 + title.tmd/tik/cert), sd:/install/ACNH_WiiU_WUP_NoLog/.
```

---

## 7. Clean-Room Local Builder (`Parhelio Launcher 1.4.1`, `ACNH Wii U Builder`, and CLI)

To build the Wii U port locally from a user's legal *Animal Crossing: New Horizons* `v1.0.0` copy without distributing Nintendo game assets, a shared clean-room builder core (`launcher/src-tauri/src/acnh_builder/`) powers three delivery targets:

| Target | Bundle ID / Binary | Purpose & Interface |
|---|---|---|
| **Parhelio Launcher 1.4.1** | `ru.parhelio.launcher` | Built-in module (`AcnhBuilderPanel.tsx`) inside the main launcher library, sharing SD-card detection, queue, and mirror infrastructure |
| **ACNH Wii U Builder 1.4.1** | `ru.parhelio.acnh-builder` (`tauri.acnh.conf.json`) | Standalone single-game desktop GUI (`ACNH-WiiU-Builder-1.4.1-{macos-arm64.dmg, windows-x64.exe, linux-x64.AppImage}`) |
| **`acnh-wiiu-builder` CLI** | `--no-default-features --features cli-bins --bin acnh-wiiu-builder` | Headless Rust CLI without Tauri/WebView: `inspect`, `build`, `update-runtime`, `cache-status`, `clear-cache`, `drives`, `eject`, plus `--json` NDJSON streaming |

### 7.1 Clean-Room Kit Separation & Cross-OS CI Matrix

`tools/packaging/build_acnh_kit.py` separates clean-room tooling from Nintendo binaries and enforces a `--audit` security gate before finalizing any archive (rejecting Switch ExeFS/RomFS files, keys, generated game `.rpl`s, magic headers `NSO0`/`Yaz0`/`SARC`/`BNTX`/`FRES`/`BARS`/`FSAR`/`WSPK`/`WCB1`/`BIMA`/`WRFX`, and developer home paths):

- **Runtime Pack (`ACNH_WiiU_Runtime_W.10.3-safe-nolog.zip`, `4.13 MiB` / `4,332,824 B`, SHA-256 `b73687f98582882a2c14b4a8d584a1805bc8eeb6cde3188bab0352210f1cfaa4`)**: `58` files — prebuilt NoLog `acnh.rpx`, `acnh_rt.rpl`, `acnh_rt.def`, `51` runtime C headers (`include/**/*.h`, including `include/generated/memory_budget_gen.h`), clean XML `templates/{app.xml, cos.xml, meta.xml}`, and `runtime_manifest.json`.
- **OS Builder Kits (`acnh-builder-kit-<os>-<arch>`, `v1.4.1`)**: bundle `tools/{recomp,shaders,assets,packaging}/`, hex-only address lists (`hot_main_addrs.txt`, `sdk_reachable_addrs.txt`), a byte-identical copy of `runtime_pack/`, native host CLIs (`texdecode_cli`, `bars_ima_baker`, `maxwell_cli`, CafeGLSL `glslcompiler`), minimal relocatable `devkitPPC` + `wut-tools` (`elf2rpl`, `rplexportgen`, `rplimportgen`, `readrpl`), and bundled portable **Python 3.12.10** with 6 pinned binary wheels (`etcpak`, `lz4`, `numpy`, `Pillow`, `unicorn`, `zstandard`). All three OSes are published in the unified `acnh-builder-kit-manifest.json` across both mirrors:
  - **macOS Apple Silicon**: `acnh-builder-kit-macos-arm64.tar.gz` (`64.34 MiB` / `67,466,035 B`, SHA-256 `a4fda3025a3ec28c40d311fec3ef2b823d9ea98fb8973abd1b3b6764a20b6429` — CafeGLSL built from source with `minos 11.0` & `-Dzstd=disabled`, 0 Mach-O audit violations).
  - **Windows x64**: `acnh-builder-kit-windows-x64.zip` (`84.69 MiB` / `88,802,959 B`, SHA-256 `fd19bcbd668e50445144472aec717a1bf2b59654d8a9dbc47e3aaa7461e725c3` — static MinGW-w64 host CLIs, PE DLL import audit, and clean-PATH `PATH=C:\Windows\System32` smoke test).
  - **Linux x64**: `acnh-builder-kit-linux-x64.tar.gz` (`93.02 MiB` / `97,534,329 B`, SHA-256 `f2b4b0e6d58d2a73816b3da4d14f398410b53be2ab90eeb18a7bd110128aab25` — static `musl-gcc` host CLIs, `patchelf` `$ORIGIN`, and clean-container `debian:12-slim` smoke test).

### 7.2 Pure-Rust Switch v1.0.0 Ingest (`switch_ingest.rs`) & Pure-Rust WUP Packer (`wup_pack.rs`)

1. **Pure-Rust Switch v1.0.0 ingest (`switch_ingest.rs`)**:
   - Zero external binaries (`hactool`/`nstool` not needed) and zero key logging.
   - Supports unpacked folders (`exefs/` + `romfs/` or `0/` + `1/`), `.nsp`, `.xci`, `.nsz`, `.xcz`, loose `.nca`/`.ncz` files or folders, `.zip`, and `.7z` archives (via `sevenz-rust`).
   - Auto-discovers or accepts user-supplied `prod.keys` / `title.keys` and validates extracted ExeFS binaries against `v1.0.0` SHA-256 checksums:
     - `main`: `f8d248109ff72999b4600ae3749f8c7397fb960f7ad3ab8dee3018ae9e14e900`
     - `sdk`: `31ce67e8701584ba812dceeae9b590d7a6ad642bcb5aa74d2fe3ea5c5474250d`
2. **Pure-Rust WUP packer (`wup_pack.rs`, no Java)**:
   - Replaces Java `NUSPacker` with streaming AES-128-CBC encryption and SHA-1 hashing (`title.tmd`, `title.tik`, `title.cert`, `.app`, `.h3`) using zero multi-GB `.dec` temp files (`32 KiB` RAM for `0x2001` unhashed contents, `64 KiB` + H0–H3 RAM for `0x2003` hashed contents).
   - Verifies `title.cert` SHA-256 and enforces Cafe OS Error `157-9999` limits (`staged_files <= 256`, `00000000.app <= 32,768 B`, `content_count <= 256`, every `.app < 4 GiB`).
   - Accepts either a `1,024`-byte console `otp.bin` (auto-discovered or user-selected; reads `bytes[0xE0..0xF0]`) or a 32-hex Wii U Common Key with zero secret logging; in unpacked `decrypt` mode, outputs `code/`, `content/`, `meta/` for Cemu or Loadiine without requiring console keys.

### 7.3 ~10-Second Runtime Updates (`~4.1 MB`), 16:9 Splash + `BGM_Title.bwav`, and Default Cemu 30 FPS Memory Fix

- **~10-second runtime-only updates (`--runtime-only` / `update-runtime`)**: after the first full build caches the 11 game `.rpl`s, `wiiu_shaders.pak`, 3 `WRFX v2` `.pak`s, ExeFS, and `meta/` in the ASCII-safe workspace, subsequent updates fetch only **`ACNH_WiiU_Runtime_<ver>.zip`** (`~4.11 MiB` / `4.31 MB`) when the `acnh_rt.def` ABI SHA-256 matches, swap `acnh.rpx` + `acnh_rt.rpl` + XML templates, recompute `cos.xml max_codesize`, and re-pack in roughly **10 seconds** without re-lifting code or re-converting RomFS.
- **Authentic 16:9 beach/logo splash & `BGM_Title.bwav` boot audio (`acnh_build_pipeline.py`)**:
  - `bootTvTex.tga` (`1280×720`, 24 bpp) and `bootDrcTex.tga` (`854×480`, 24 bpp) are built from the user's own Switch dump: the `1920×1080` tropical beach & sky frame at `t=58.0s` from `OpeningMovie.webm` composited with the transparent ACNH title crest decoded from `Layout/LTitleUSEU.Nin_NX_NVN.zs` (or fallback `MovieTitleLogo.Nin_NX_NVN.zs`) plus a subtle edge vignette (falling back to Control NCA full-bleed art or a clean procedural horizon).
  - `bootSound.btsnd` (`48 kHz` stereo s16be PCM) extracts `15.0 s` (`720,000` frames, `0.3 s` fade-in, `1.2 s` fade-out, `0.85` gain) in pure Python directly from `<romfs>/Sound/Resource/Stream/BGM_Title.bwav` without requiring `ffmpeg` (with `OpeningMovie.webm` via `ffmpeg` and procedural island chord fallbacks).
- **Default Cemu 30 FPS memory budget fix (`specs/memory_budget.toml` `[partitions.cemu]`)**:
  - Inside the Cemu `838 MiB` guest arena (`786 MiB` heap max → `778.00 MiB` across the top-6 partitions, verified by `tools/gen_memory_budget.py` into `runtime/include/generated/memory_budget_gen.h`), **`24.00 MiB` is shifted from `cGfx` to `cOthers`**: `cSys = 117.00 MiB` (`122,683,392 B`), `cGfx = 77.75 MiB` (`81,526,784 B`, still `+43.25 MiB` above retail `34.50 MiB`), `cRes = 68.00 MiB` (`71,303,168 B`), `cSnd = 31.25 MiB` (`32,768,000 B`), `cScene = 122.00 MiB` (`127,926,272 B`), and `cOthers = 362.00 MiB` (`379,584,512 B`, raising `AppStaticHeap` to `358.00 MiB`). This prevents `NetHeapRoot` OOM on default Cemu boot across all 14 languages and enables default `30 FPS` Cemu operation without manual memory tweaks.
