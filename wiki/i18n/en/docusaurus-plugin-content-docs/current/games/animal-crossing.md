---
id: animal-crossing
title: "Animal Crossing: New Horizons (Wii U) — Static Recompilation AArch64 → PPC32"
sidebar_label: "Animal Crossing: NH (Wave 9)"
sidebar_position: 4
description: "Technical documentation of the static recompilation of Animal Crossing: New Horizons v1.0.0 from Nintendo Switch (ARM64/NVN) to Wii U (PowerPC32/GX2): 149,716 functions, 62 C HLEs, 4,299 shaders, and current Wave 9 bottlenecks."
---

# Animal Crossing: New Horizons (Wii U) — Static Recompilation AArch64 → PPC32

:::warning Project Status: Wave 9 (Active Development and Profiling)
This project is an experimental port of **Animal Crossing: New Horizons v1.0.0** from Nintendo Switch (AArch64 Little-Endian, Maxwell GPU / NVN API) to Nintendo Wii U (PowerPC 750CL Big-Endian, Latte R600 GPU / GX2 API) via **static recompilation** (AArch64 → C → PPC32) paired with a native graphics and audio runtime. At the **Wave 9** milestone, the build boots reliably, passes the boot screen and airport scene, and loads a saved 3D island in Cemu 2.6, and the WUP image passes cryptographic verification; however, performance on the heavy open island remains limited by the single-threaded `AcnhMain` budget (`10–14 FPS` in Cemu), and a full telemetry run on physical Wii U hardware is the next stage.
:::

## 1. Project Specification and Hardware Context

Unlike emulators relying on runtime JIT translation, the system translates the `main` binary and the reachable subset of `sdk` into native Cafe OS executable modules at offline build time. All work stays strictly within Wii U hardware quotas without memory expansion or dynamic code generation.

| Parameter | Value |
|---|---|
| **Documentation milestone** | Wave 9 (active development; further profiling waves in progress) |
| **Source build (Switch)** | Animal Crossing: New Horizons `v1.0.0` (`01006F8002326000`, AArch64 LE, NVN) |
| **Wii U Title ID / code** | `0005000021AC0001` / `WUP-P-ACNH` |
| **Target CPU** | Espresso PowerPC 750CL, 3 Big-Endian cores @ 1.24 GHz (L2: `2 MB` on Core 1, `512 KB` each on Core 0 and Core 2) |
| **Target GPU and memory** | Latte R600/R700 @ 550 MHz; `32 MB` MEM1 eDRAM + `~849 MB` available MEM2 DDR3 |
| **Guest arena in MEM2** | `838 MiB` (`heap_max = 786 MiB`), compact 32-bit guest VAs |
| **Executable modules (`code/`)** | 13 modules (~67 MB total): `acnh.rpx` + 12 `.rpl` |
| **RomFS / final WUP size** | `6.3 GB` (Switch) → `3.4 GB` (`WRFX v2` packs) / **`3.6 GB`** (crypto-verified WUP) |
| **Cafe OS WUP constraints** | `31` files in title (limit `256`), `00000000.app <= 32 KiB`, packs `<= 1.6 GiB`, `bootMovie.h264 = 80,696 B` |
| **Recompiler repository** | [Nikita56792/acnh-wiiu-recomp](https://github.com/Nikita56792/acnh-wiiu-recomp) (static recompiler, `runtime/`, 62 HLEs, NVN→GX2, WLZ4, no Switch dumps) |

---

## 2. Static Recompiler Architecture (AArch64 → C → PPC32)

The offline pipeline (`tools/recomp/`: `nso.py`, `analyze.py`, `lifter.py`, `simd_c.py`, `gen.py`, `rpl_pack.py`) decodes `149,716` functions from the `main` binary and reachable routines from `sdk`, lifts them into a C intermediate representation with explicit Little-Endian memory access emulation (`guest_mem.h`), and compiles them via `devkitPPC` into native PowerPC32 code.

```mermaid
flowchart TD
    subgraph OFFLINE["Offline Build Pipeline"]
        NSO["Switch NSO: main and sdk (149,716 functions)"] --> LIFT["AArch64 to C Recompiler (gen.py / lifter.py)"]
        LIFT --> MODS["13 PPC32 Modules: acnh.rpx + 12 .rpl"]
        SHD["4,299 Maxwell Shaders"] --> SCONV["maxwell_to_latte.py -> CafeGLSL -> r600_audit.py"]
        SCONV --> SPAK["wiiu_shaders.pak + wiiu_shader_cb1.bin"]
        ROM["Switch RomFS (66,793 files, 6.3 GB)"] --> RCONV["convert_romfs.py (WLZ4 + BC1-BC5) + convert_movie.py"]
        RCONV --> RPAK["WRFX v2: romfs_0..2.pak (3.4 GB)"]
    end

    subgraph RUNTIME["Runtime on Wii U SoC (3 Espresso Cores + Latte + AX)"]
        C1["Core 1 (2 MB L2): AcnhMain prio 14 + acnh_hot_0.rpl (1.22 MiB) + 62 C HLEs"]
        C0["Core 0 (512 KB L2): AcnhGx2Owner prio 10 (64-slot FIFO) + CondTimer"]
        C2["Core 2 (512 KB L2): audren:u / audout:u prio 11-12 + worker pool prio 17-23"]
        GPU["Latte GX2 (MEM1 32 MB): shadows 768x768 D16+HiZ, 3D DRS 432p-576p, Luma CAS -> 720p TV + 480p DRC"]
        AX["sndcore2 AX DSP: 48 kHz stereo (TV + DRC)"]

        C1 -->|"cmdbuf record + FIFO"| C0
        C0 -->|"GX2 replay + zero-copy UBO"| GPU
        C2 -->|"PCM16 / effects"| AX
        C1 <-->|"Direct-WLZ4 + WRFX v2"| RPAK
        C0 <-->|"R600 bytecode"| SPAK
    end

    MODS --> C1
```

### 2.1 Module Partitioning and L2 Cache Locality

A single monolithic `.rpx` exceeds linker constraints and degrades instruction locality on 32-bit PowerPC. Recompiled code is split into 13 modules with explicit hotness stratification:

| Module | On-disk Size | Purpose and Build Profile |
|---|---:|---|
| `acnh.rpx` | `848 KB` | Core runtime, scheduler, 62 C HLEs, `fontll`/AES, NVN → GX2, audio, FS |
| `acnh_rt.rpl` | `74 KB` | Runtime bridge for RPLs: fast `rt_dispatch`, `memcpy`/`memmove`/`memset` using `dcbz`/`dcbt`/`lfd`/`stfd` |
| `acnh_hot_0.rpl` | `1.4 MB` | PGO-ordered hot module (`1,400` functions); working set `t0 + t1 + t2 = 1.22 MiB` fits entirely inside Core 1's 2 MB L2; `zzz_slow` tail built with `-Os` |
| `acnh_main_0..8.rpl` | `6.3–7.9 MB` each | Cold and warm `main` functions (9 balanced segments) |
| `acnh_sdk_0.rpl` | `3.3 MB` | Reachable Nintendo SDK functions, including `61` hot Monotype `nn::fontll` functions built with `-O2` |

### 2.2 PPC32 Register Budget, Type Narrowing, and Invariants

The primary architectural mismatch between AArch64 and PowerPC 750CL is register width and count: 31 64-bit GPRs (`x0..x30`) and 32 128-bit SIMD registers on Switch versus 32-bit GPRs and 32 FPRs/Paired Singles on Espresso. Keeping all `x0..x30` in a memory-backed `Cpu *c` struct generates heavy load/store traffic. `gen.py` implements the following passes:

1. **Register-budgeted promotion (`10/18` PPC32 registers)**: local variables are promoted to registers based on whether the function makes calls (cap of `<= 8` local `float` values in non-leaf functions and `<= 10` in leaf functions). This cut stack spills by **`68.3%`**.
2. **Automatic 32-bit narrowing (`_wN` and `_sp32`)**: because the entire guest arena resides in the lower 32 bits of the address space (`upper32 == 0`), static analysis proves pointers and counters fit in 32 bits, eliminating 64-bit arithmetic on the 32-bit ALU.
3. **Inlining and cold bypasses**: `194` short leaf functions are inlined directly inside `acnh_hot_0.rpl`, and **`51,357` cold bypasses** are injected across `acnh_main_0..8.rpl` (`__cxa_guard_acquire`, `GetTlsValue`/`SetTlsValue`, and direct `libc` calls via `acnh_rt.rpl` without `errno`/`getreent` wrappers).
4. **Protection against `FTZ=1` (subnormal-to-zero)**: on Espresso with `FPSCR[NI]=1`, passing raw 32-bit integers in `0x00000001..0x007FFFFF` through `lfs -> stfs` zeroed out the `gridX` and `instance_count` fields in `f_1568360` and `f_28d0e30`, causing the 3D terrain to disappear (`draws = 232` instead of `2,383`). This was resolved by backward CFG analysis (`v_unsafe`, forbidding loading raw 32-bit words into `float`) and lifting `SCVTF`/`UCVTF` through integer `v_get32`.
5. **Strict build flags and WUP packaging invariants**: all 13 modules compile with `-fno-jump-tables -fno-if-conversion -fno-if-conversion2`. Automated binary auditing guarantees `0` `lwarx`/`stwcx.` instructions with `rA != 0` (working around a known PPC JIT bug in Cemu 2.6) and `0` unresolved `b .` branches across all 12 `.rpl` modules. To prevent system error `157-9999` on physical Wii U hardware, `pack_console.py` enforces Cafe OS limits (`<= 256` files per title, `00000000.app <= 32 KiB`, single `acnh.rpx`, automatic `max_codesize` calculation across the 13 modules, stripping AppleDouble `._*` files, and full cryptographic verification `CRYPTO-VERIFIED PASS!`).
6. **Clock synchronization (`mftb` clock-skew)**: reading the hardware timebase `mftbu`/`mftb` directly inside `acnh_rt.rpl::rt_ticks()` diverged from `OSGetSystemTime()`, causing spin loops in `TimedWaitLightEventImpl` and multi-fold save-load slowdowns. Reverting to `g_hooks.rt_ticks()` immediately restored `save_3` load time to `~9.5 s`.

### 2.3 Thread Distribution Across the 3 Espresso Cores

The scheduler in `runtime/core/kernel.c` pins subsystems to cores according to the L2 cache asymmetry:

- **Core 1 (`2 MB L2`)**: dedicated exclusively to the main game thread `AcnhMain` (`prio 14`) during 3D scenes so the active `acnh_hot_0.rpl` working set (`t0` — ~150 hottest functions of `<= 300` ARM64 instructions at `-O2`, plus `t1` and `t2`, totaling `1.22 MiB`) is not evicted from L2. The cold `zzz_slow` tail is placed at the end of `.text` and compiled with `-Os`.
- **Core 0 (`512 KB L2`)**: runs the graphics thread `AcnhGx2Owner` (`prio 10`), the condition-variable timer `AcnhCondTimer` (`prio 13`), and spare quanta for background workers.
- **Core 2 (`512 KB L2`)**: runs audio threads `ACNHAudrenC2` (`prio 11`), `ACNHAudoutC2` / `ACNHVsync` (`prio 12`), and the game worker thread pool (`prio 17–23`).
- **Dynamic worker affinity**: during loading (when `draws < 60`), worker threads receive mask `0x7` (`CPU0 | CPU1 | CPU2`) for parallel decompression and initialization; upon entering 3D (`draws >= 60`, with 15-frame hysteresis), the mask narrows to `0x6` (`CPU0 | CPU2`), freeing Core 1. Additionally, `g_arb_lock` was sharded and a Priority Inheritance leak in `svc_wait_process_wide_key()` was fixed.

---

## 3. Native C HLEs and Differential Verification

The hottest compute loops, where even optimized recompiled C falls behind hand-written code due to AArch64 NEON semantics, are reimplemented in native C (`runtime/hle/game_hot_hle[_t2..t5].c`).

### 3.1 Breakdown of 62 Game C HLEs and Paired Singles Usage

Wave 9 ships with **62 active game and worker C HLEs** (Tiers 1–5), organized across five rollout tiers:

| Tier | Function Count | Primary Subsystems Covered |
|---|---:|---|
| **Tier-1** (`game_hot_hle.c`) | 21 | `g3d` skeleton hierarchy, 2D wind-grid solver (`0x0172a300`, `0x01728800`), BCSV indexing (`0x02665ea0`), `GrowUp` flags |
| **Tier-2** (`game_hot_hle_t2.c`) | 12 | Hot scene object transformation and filtering loops |
| **Tier-3** (`game_hot_hle_t3.c`) | 16 | `g3d::SkeletonObj::CalculateWorldMatrix` (`0x02960c30`), `SkeletalAnimObj` Euler → Mat34 (`0x02959320`), wind-field queries (`0x0171dd40`), 3D AABB (`0x017956e0`) |
| **Tier-4** (`game_hot_hle_t4.c`) | 7 | 8-corner OBB (`0x02aa3e80`), frustum construction (`0x02a39990`, 626 instrs), cylindrical world curvature (`0x0173ca90`), 3D AABB grid (`0x0173f7b0`), occlusion polygon clipper (`0x02aa6f60`), UI2D hierarchy (`0x02d5cf30`), worker audio unpacker (`0x0201e810`) |
| **Tier-5** (`game_hot_hle_t5.c`) | 6 | `g3d::SkeletonObj::CalculateMtxBlock` (`0x02963080`), occlusion polygons (`0x02aa72f0`), scene traversal (`0x01202000`), foliage/wind (`0x0171abb0`), LiSPSM and occlusion 4×4 matrix builder (`0x02aa4a40`, 916 instrs / 574 SIMD/FP ops), `nn::vfx` particle loop (`0x028d8760` + 11 `memcpy` calls) |

:::note Engineering Trade-off: HLE Viability Boundary
Profiling showed that moving ultra-small leaf functions of 1–11 instructions (`0x029c4870`, `0x02904810`, `0x029dad00`, `0x02ce2d80`, `0x010019c0`) and the worker dispatcher `0x031fff60` (which performs 18 `guest_call` callbacks) into `hle_override` **degrades** performance: cross-RPL call overhead exceeds the function body itself and blocks inlining within `acnh_hot_0.rpl`. Such functions are intentionally kept in the recompiled hot module; only heavy compute kernels are lifted into C HLEs.
:::

To preserve 0-ULP accuracy, implicit FP contraction is disabled across all HLEs (`#pragma STDC FP_CONTRACT OFF`), and `fmla`/`fmls` operations are expressed with explicit `fmaf()`. On the target Wii U build (`__WIIU__`), Tier-5 vector helpers use Espresso's hardware **Paired Singles SIMD** (`psq_l`, `ps_mul`, `ps_muls0`, `ps_madd`, `ps_madds0`), executing two 32-bit floating-point operations per cycle while maintaining single-rounding FMA semantics:

```c
/* 4-element vector FMA snippet (runtime/hle/game_hot_hle_t5.c, __WIIU__) */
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

In addition to the 62 game functions, the runtime includes:
- **20 `nn::fontll::ScalableFontEngine` hooks** (`fontll_hle.c`): memoized `SetFont` with fast font switching, `CheckGlyphExist` and `GetKerning` caching, and native `AcquireOtfKerning*` table parsing;
- **Native cryptographic primitives** (`libc_hle.c`): 4 KB T-table implementations of `AES-128-CTR` and `CBC-MAC` (accelerating save-file decryption and verification);
- **Rumble HLE**: `VibrationNode::Update`.

### 3.2 Differential Testing (Unicorn ARM64 vs. C)

Every HLE function is validated by an automated differential harness (`tools/test_game_hot_hle*.py`, `test_fontll_hle.py`) that feeds identical randomized and boundary inputs to both the original ARM64 machine code under Unicorn and the native C implementation, comparing registers and memory bit-for-bit:

| Test Suite | Passed / Total | Max FP Error |
|---|---:|---:|
| Tier-1 (`test_game_hot_hle.py`) | `2,940 / 2,940` | `0 ULP` |
| Tier-2 (`test_game_hot_hle_t2.py`) | `1,780 / 1,780` | `0 ULP` |
| Tier-3 (`test_game_hot_hle_t3.py`) | `1,920 / 1,920` | `0 ULP` |
| Tier-4 (`test_game_hot_hle_t4.py`) | `1,800 / 1,800` | `0 ULP` |
| `nn::fontll` (`test_fontll_hle.py`) | `1,896 / 1,896` | `0 ULP` |
| `AES-128-CTR` + `CBC-MAC` | `42 / 42` | bit-exact |
| **Core Combined Suite (Tiers 1–4 + fontll + crypto)** | **`10,378 / 10,378 PASS`** | **`0 ULP`** |

All 6 Tier-5 functions additionally pass their own differential run (`tools/test_game_hot_hle_t5.py`) under the same `0-ULP exact` criterion.

---

## 4. Graphics Translator NVN → Latte GX2 (Core 0)

The graphics subsystem (`runtime/nvn/` and `runtime/nvn/gx2/`) translates Nintendo Switch NVN commands into Latte GX2 calls, decoupling command-buffer recording on Core 1 from replay on Core 0.

### 4.1 Offline Compilation of 4,299 Shaders (Maxwell → R600)

ACNH shaders are extracted from Maxwell binaries and processed through an offline pipeline (`tools/shaders/`):

`Maxwell bytecode` → `maxwell_cli` → `GLSL 420` → `CafeGLSL` → `R600 .gsh` → auto-patcher and auditor `r600_audit.py` → big-endian package **`wiiu_shaders.pak`** (`84 MB`).

- Validated **`4,299 / 4,299`** shader pairs: `ok: true`, `errors: 0`, `r123_collisions: 0` (eliminating black blotches on oak tree canopies), `zero_ubo_tex_ld_vs: 0`.
- Constant-buffer metadata is packaged separately in `wiiu_shader_cb1.bin` (`3,873` CB1 entries, `240 KB`).

### 4.2 Asynchronous GX2 Queue, Caches, and Zero-Copy UBOs

1. **Fast recording and 64-slot FIFO ring**: `cmdbuf.c` uses a `rec_try_fast()` fast path (removing a 168-byte stack spill during command recording) with intra-buffer state deduplication and dispatches packets into an asynchronous 64-slot queue drained by `AcnhGx2Owner` on Core 0.
2. **`GX2Invalidate` coalescing (-90%)**: iterative pre-staging via `prestage_scan_frames()` (supporting nested `CMD_CALL`) batches cache invalidations prior to render pass start. On the heavy 3D scene, `GX2Invalidate` calls dropped from **`788`** down to **`71–82`** per frame.
3. **Zero-copy coherent UBOs**: hardware-coherent constant buffers are passed without copying via a double-buffered ring `ubo_ring` (`6 MiB × 2`), yielding **`1,452–1,758`** zero-copy hits per frame (`czc`).
4. **Non-coherent BFRES cache and linear font atlases**:
   - A 2,048-slot `(ga, sz)` cache with a 128-byte sample hash in `gx2_textures.c` fixed white striping in the airport (`cDeparture`) caused by `ExpHeap` page reuse, while saving `10–16 MiB/frame` of DDR3 bandwidth.
   - A full-row 4×-unrolled hash scanner `hash_guest_linear_tex()` (`row_step <= 2`) and pre-pass sync `gx2_tex_sync_dirty_linear_outside_pass()` eliminated missing narrow glyphs (8–24 px) on the first frame of dialogue boxes.

### 4.3 MEM1 eDRAM Budget, DRS, and Luma CAS Upscaling

The small, high-bandwidth MEM1 pool (`32 MB eDRAM`) is allocated to minimize slow MEM2 DDR3 traffic:

- **Shadow map in MEM1**: the persistent surface `s_shadow_persist` (`768×768 D16 + HiZ`, `1,152 KiB`) is pinned in MEM1 (`MEM1=1`, `fb=0`, leaving `2.58–2.69 MiB` of free MEM1 headroom). Shadow updates are throttled to `15/10 Hz` with immediate forced redraws on rapid camera movement (triggered by `lightViewProj` deltas). The `ActorEnvMapField` environment map updates via time-slicing at cadence `16`.
- **3D-only Dynamic Resolution Scaling (DRS)**: the controller adjusts 3D render resolution via the `RScale` UBO without reallocating MEM1 buffers (`fb=0`). The base 5-step ladder spans **`75%–100%`** (`768×432`..`1024×576`) plus an emergency `68.75%` step (`704×396`). All steps are multiples of `64×36` for Latte hardware tiling (and yield exact integer dimensions for half-resolution `512×288` buffers):

| Step | Scale | 3D Resolution | Pixel Ratio vs. 576p | Switching Condition (Hysteresis) |
|---|---:|---:|---:|---|
| 0 (emergency) | `68.75%` | `704×396` | `47.3%` | 6 consecutive frames with GPU busy above `30.5 ms` |
| 1 | `75.00%` | `768×432` | `56.3%` | Base floor of the 5-step profile |
| 2 | `81.25%` | `832×468` | `66.0%` | Smooth stepped scaling |
| 3 | `87.50%` | `896×504` | `76.6%` | Smooth stepped scaling |
| 4 | `93.75%` | `960×540` | `87.9%` | Smooth stepped scaling |
| 5 (max) | `100.00%` | `1024×576` | `100.0%` | 30 consecutive frames below `24.0 ms` or `draws < 250` |

- **Luma AMD FidelityFX CAS and native 720p UI**: the 3D frame is upscaled to `1280×720` in a single pass by a Luma CAS shader, while all game UI (text, icons, dialogue windows) renders at native `1280×720` on top. Boot splash textures (`bootTvTex.tga` `1280×720` and `bootDrcTex.tga` `854×480`) are generated from full-frame 16:9 key art.

---

## 5. Audio, RomFS Repacking, and Off-TV Play

### 5.1 Audio Subsystem (`audren:u` / `audout:u` → `sndcore2` AX)

`runtime/services/audio_wiiu.c` implements Switch guest audio services `audren:u` and `audout:u` on top of the hardware `sndcore2` AX DSP (48 kHz stereo, synchronized TV and DRC output) on dedicated Core 2 (`prio 11/12`). Supported features include PCM16 and ADPCM formats, `SNDI` splitters (with the fixed structure stride `0x1C + n * 4`), submixes, and the DSP effects graph (`BufferMixer`, `Aux`, `Delay`, `Reverb`, `I3dl2Reverb`, `BiquadFilter`). Active runs confirm live mixing (`9–10` active voices, `36–42` splitter destinations, `12` effects, `peak = 2,907..10,450`).

### 5.2 RomFS Repacking (`6.3 GB → 3.4 GB`) and Video Transcoding

The original Switch RomFS (`66,793` files) contains thousands of Zstd/Yaz0 archives and ASTC/BC6H/BC7 textures in Tegra GOB tiling, which would take tens of seconds per scene to decode on the Espresso CPU. The offline asset pipeline (`tools/assets/convert_romfs.py`, `build_romfs_index.py`, `convert_movie.py`) rebuilds all resources:

1. **Archive repacking (`61,597` files)**: `.zs` (Zstd) and `.szs` (Yaz0) archives are repacked into **`WLZ4`** (`WLZ4` magic + 32-bit big-endian size + raw LZ4 block), which decodes 3–5× faster on Espresso. The runtime implements a **Direct-WLZ4 bypass** (`fs_rom_try_direct_wlz4`) that decompresses directly without four intermediate copies.
2. **Texture transcoding**: inside recursively parsed SARC → FRES (BFRES v9) → BNTX containers, ASTC/BC6H/BC7 textures are decoded via `texdecode_cli` and re-encoded (`etcpak`) into Latte-native **BC1–BC5** formats (with separate RGB and straight-alpha mipmap filtering). BRTI headers are updated to linear layout (`tile_mode = 1`, `flags |= 0x80`) so the Wii U CPU avoids software Tegra GOB deswizzling; `ResourceSizeTable.srsizetable` (RSTB) is recalculated automatically.
3. **`WRFX v2` packaging**: all `66,793` files are consolidated into three pack files — `romfs_0.pak` (`1.6 GB`), `romfs_1.pak` (`1.6 GB`), and `romfs_2.pak` (`233 MB`) — indexed by a binary hash table `romfs_index.bin` (`6.3 MB`, encoding types `ROM_ENC_RAW`, `WLZ4`, `WLZ4_ZS`, `WLZ4_SZS`). This eliminates recursive filesystem scanning at boot (index load takes `~0.02 s`) and satisfies Cafe OS per-title file-count and per-file size limits. At runtime, `64 KiB` `setvbuf` buffers and per-pak locks `g_pak_lock[]` with lock-free LZ4 are used. Save data is written to `/vol/save/common/acnh/`.
4. **Intro movie (`OpeningMovie`)**: the original `OpeningMovie.webm` (VP9 + Vorbis) is transcoded for the Wii U hardware `H264DEC` decoder into an **H.264 Main Profile Level 4.0 `1280×720@30fps` Annex-B** stream without B-frames (`-bf 0`, `-refs 2`, `34.3 MB`, 30-frame GOP, repeated SPS/PPS and AUD units for minimal DPB buffering) plus uncompressed `48 kHz` stereo `OpeningMovie.s16be.pcm` (`12.5 MB`, `3,134,528` samples, `65.3 s` duration) for direct AX DMA playback without byte swapping.

| RomFS / Media Artifact | Source Format (Switch) | Target Format (Wii U) | Final Size |
|---|---|---|---|
| Archives and assets (`66,793` files) | `61,597` Zstd/Yaz0 + Tegra ASTC/BC7 | `WRFX v2` (`WLZ4` + linear BC1–BC5) | `3.4 GB` (down from `6.3 GB`) |
| Filesystem index | RomFS directory hierarchy | `romfs_index.bin` (`WRFX v2` hash table) | `6.3 MB` (`~0.02 s` load) |
| `OpeningMovie` video | `OpeningMovie.webm` (VP9 + Vorbis) | `OpeningMovie.h264` (`720p30` Main L4.0) + `.s16be.pcm` | `34.3 MB` + `12.5 MB` |
| WUP installable image | Switch NSP | 31 files (13 `code/` modules + `content/` + `meta/`) | `3.6 GB` (`CRYPTO-VERIFIED`) |

### 5.3 Off-TV Play and Input Subsystem

Display output is mirrored to the Wii U GamePad at its native **`854×480`** resolution (DRC scanbuffer allocated from foreground heap), and `runtime/hle/input_wiiu.c` translates Wii U controllers (VPAD/KPAD) to `nn::hid`:
- GamePad and Pro Controller buttons, analog sticks, and rumble;
- calibrated resistive GamePad touchscreen mapped to Switch touch coordinates `0..1279 × 0..719`;
- 6-axis motion sensor (gyroscope + accelerometer).

---

## 6. Performance Benchmarks and Wave 9 Bottleneck Analysis

All measurements below were collected from reproducible Cemu 2.6 release runs (`ACNH_CPUPROF 0`, `acnh_bot` stripped from the release WUP, reference save `tools/test_save_3`, and a clean start in the `cDeparture` airport).

| Scene / Metric | Early Build (Wave 1) | Wave 8–9 Milestone (Cemu 2.6, Release Profile) | Notes |
|---|---|---|---|
| **Load `save_3` (`mount → Scene #2`)** | `~136.4 s` | **`9.49 s`** | WLZ4 + AES HLE + `rt_ticks()` revert |
| **Load to `System_GrowUp`** | `+107.0 s` | **`+40.81 s`** | `2.6×` speedup (projected `<= 60 s` on Wii U) |
| **`cTitle` scene transition** | `~35 s` | **`~10 s`** | Per-pak locks + Direct-WLZ4 |
| **`LLoadIsland` loading screen (`d = 41`)** | `0.26–0.93 FPS`, flickering | **`57–60 FPS`** | `cpu = 2.0–2.3 ms`, `rep = 0.6 ms`, `0` flickers |
| **`cDeparture` airport (clean start)** | Stripes behind counter | **`14.5–20.7 FPS`** | `cpu = 48.3–69.1 ms`, `rep = 1.8–2.4 ms`, `0` stripes or dropped glyphs |
| **Full 3D island (`cTitle` / Tom Nook, `d = 1,200–1,841`)** | `7.1 FPS` (`cpu = 141.4 ms`, `uinv = 788`) | **`10–14 FPS`** (avg `12.5–13.8 FPS`, peak **`24.3 FPS`**) | `min = 41.1 ms`, `cpu = 72.5–80.1 ms`, `rep = 6.9–7.2 ms`, `uinv = 71–82` (`-90%`), `czc = 1,452–1,758` |
| **DRS and MEM1 usage** | No DRS, shadows in MEM2 | **`drs = 81% → 94% → 100%`** | `s_shadow_persist` in MEM1 (`1,152 KiB`), `2.58–2.69 MiB` free, `fb = 0` |

### 6.1 Open Bottlenecks and Next Steps

1. **Single-threaded `AcnhMain` CPU budget on the open 3D island**:
   GX2 replay on Core 0 already takes only `6.9–7.2 ms`, whereas the main simulation and frame-submission thread `AcnhMain` spends **`72.5–80.1 ms`** (in Cemu). Compounded by `SwapInterval=2` quantization (`33.3 → 66.7 → 100 ms`) and `wait = 18–19 ms`, average frame rate stays at `10–14 FPS` even when peak frames hit `41.1 ms` (`24.3 FPS`). Driving frame times below the `33.3 ms` threshold requires lifting the remaining heavy scene-traversal, grass, tree, and worker loops (`0x01768dc0`, `0x02adc4e0`, `0x02b52790`, `0x01539a10`, `0x01619570`) into native C HLEs alongside further PGO regrouping of `acnh_hot_0.rpl`.
2. **Physical Nintendo Wii U console validation**:
   Cemu 2.6 executes PPC32 code through its own JIT on the host CPU and does not model the real behavior of Core 1's 2 MB L2 cache, MEM2 DDR3 bandwidth, or Latte rasterization throughput at 550 MHz. The packaged WUP (`3.6 GB`) already satisfies all Cafe OS structural and cryptographic invariants (`CRYPTO-VERIFIED PASS!`), but final real-hardware FPS measurements and DRS/throttling threshold calibration require a live console run and telemetry analysis from `/vol/external01/acnh_wiiu.log`.

### 6.2 Build Acceptance Criteria

Every Wave 9 release candidate must pass the following mandatory verification gate before packaging (zero regression tolerance):

```text
1. PPC32 code audit (13 modules): 0 lwarx/stwcx. with rA != 0; 0 unresolved b . in 12 .rpl.
2. Shader audit (r600_audit.py): 4,299 / 4,299 ok: true, errors: 0, r123_collisions: 0.
3. Unicorn differential harness: 10,378 / 10,378 PASS (0 ULP) + Tier-5 0-ULP PASS.
4. Release title hygiene: ACNH_CPUPROF 0, acnh_bot.txt absent, 0 ._* / .DS_Store files.
5. WUP packaging (pack_console.py): 31 files, 00000000.app <= 32 KiB, CRYPTO-VERIFIED PASS!
```
