---
id: subnautica
title: "Subnautica (Wii U R&D v18): Unity Full-AOT, Single-RT WBOIT, and FMOD RPL"
sidebar_label: "Subnautica (R&D v18)"
sidebar_position: 5
description: "Engineering report on the Subnautica v18 R&D port to Wii U: Full-AOT (45,582 methods), 5,600 GX2 shaders, Single-RT WBOIT in 32 MB MEM1, FMOD Studio RPL, and bottleneck analysis."
---

# Subnautica (Wii U R&D v18): Unity Full-AOT, Single-RT WBOIT, and FMOD RPL

:::caution R&D Status: Active Development, No Public Build Released
This document records the engineering state of the internal R&D port of **Subnautica** to Nintendo Wii U at milestone **v18** (incorporating physical hardware diagnostic data from subsequent iterations `v19–v22`). The port boots into live gameplay in Cemu (`24–30 FPS`), whereas on physical Wii U hardware performance is currently around **`~10 FPS`** (`8–12 FPS`), and loading heavy world batches hits the combined MEM2 + code area ceiling (`~825 MB`). No public build is released; given the WUP size (`9.2 GB`) and legal constraints, an adapter/patcher tool operating on top of a legitimate PC copy of the game is being evaluated.
:::

## 1. R&D Specification and Port Architecture

Unlike static binary recompilation of Switch titles, the Subnautica port is built by **replacing the native Unity engine core** with the official Wii U runtime (`Unity-master.rpx` version `5.6.5p4`), cross-compiling all managed C# code via **Mono Full-AOT** for Big-Endian PowerPC, translating all shaders offline into GX2 R600 format, and replacing missing native PC libraries (`FMOD`, `UnityUWE`) with custom Wii U `.rpl` modules.

| Parameter | Value |
|---|---|
| **Documentation milestone** | R&D `v18` (no public release; memory optimization iterations `v19–v22` in progress) |
| **Source build (PC)** | Subnautica PC build `61056` (custom Unity branch `5.6.2p4UnknownWorlds`) |
| **Donor Wii U engine** | Native `Unity-master.rpx` (`5.6.5p4`, built with Nintendo GHS for PowerPC Espresso) |
| **Wii U Title ID / code** | `0005000021000003` / `WUP-P-SUBN` |
| **`Assembly-CSharp` AOT coverage** | `45,582 / 45,582` methods (`100%` Full-AOT, zero JIT) |
| **GX2 shaders (Latte)** | `5,600` validated blobs (`4,571` in `Data` + `1,029` in `AssetBundles`; `0` register errors) |
| **Runtime memory profile** | `Alloc = 554–563 MB`, `GC = 160–179 MB`, `CompactOctrees = ~42 MB`, `RT = 23–29 MB` (inside `32 MB` MEM1) |
| **WUP package size** | **`9.2 GB`** (reduced from `13.07 GB` after removing unused `resources.assets.resS` `3.8 GB`) |
| **Distribution model (under study)** | Deterministic local patcher/adapter operating on a legitimate PC copy of the game |

```mermaid
flowchart TD
    subgraph PC["PC Build of Subnautica (build 61056, Unity 5.6.2p4)"]
        DLL["Managed DLLs (Assembly-CSharp and 11+ assemblies)"]
        ASSETS["SerializedFile + AssetBundles + GLCore GLSL"]
        BANKS["FMOD Studio .bank / FSB5 Vorbis"]
    end

    subgraph PIPE["Offline Adaptation Pipeline"]
        CECIL["Mono.Cecil IL Patches (RewriteWiiUPlatform + RewriteWiiUInput)"]
        AOT["mono-cross89 (GHS ABI, Big-Endian) -> *_dll.rpl"]
        SHPIPE["glslcompiler_mrt.rpl + patch_translated_r600 + Single-RT WBOIT + AMD CAS"]
        FMODIDX["build_fmod_index.py -> fmod_wiiu.idx (19 banks, 1,052 events)"]

        DLL --> CECIL --> AOT
        ASSETS --> SHPIPE
        BANKS --> FMODIDX
    end

    subgraph WIIU["Execution on Nintendo Wii U SoC"]
        C1["Core 1 (2 MB L2): Unity-master.rpx + Assembly-CSharp_dll.rpl (45,582 methods) + GX2 submit"]
        C0["Core 0 (512 KB L2): Cafe OS FS + up to 2 Unity workers / ClipMap meshing"]
        C2["Core 2 (512 KB L2): fmodstudio.rpl (486 exports, Vorbis -> 48 kHz mixer)"]
        MEM1["MEM1 eDRAM (32 MB): active RTs 23-29 MB, Single-RT WBOIT, 3D 768x432 -> CAS 720p"]
        MEM2["MEM2 DDR3 (1 GB quota): RPX/RPL, Boehm GC 160-179 MB, DXT/RGBA4444, CompactOctrees 42 MB"]
        AX["sndcore2 AX DSP: 2 hardware voices (TV + DRC)"]

        C1 --> MEM1
        C1 <--> MEM2
        C0 <--> MEM2
        C2 --> AX
    end

    AOT --> C1
    SHPIPE --> MEM1
    FMODIDX --> C2
```

---

## 2. Unity Full-AOT Compilation (`5.6.2 → 5.6.5p4`) and MEM2 Memory

### 2.1 Asset Format Compatibility (`5.6.2p4 ↔ 5.6.5p4`)

`Unity-master.rpx` (`5.6.5p4`) strictly validates every `SerializedFile` header for the version string `"5.6.5p4"` and `targetPlatform == 36` (Wii U). Typetree diffing showed that out of 77 classes used by the game, only three changed between versions:
- `PlayerSettings` (`classID 129`, +4 fields mid-struct) and `GraphicsSettings` (`classID 30`, `enableLPPV` added to `TierSettings`) — re-serialized to match the `5.6.5p4` schema;
- `Font` (`classID 128`, +1 trailing field) — safely padded with a zero tail (`+32 B`) without UnityPy reserialization, preventing 1-byte offset drift.

### 2.2 Mono Full-AOT (`corlib-89`), PowerPC ABI, and System Patches

Wii U does not support Mono JIT, so all managed code is compiled to PowerPC assembly by the `mono-cross89` cross-compiler (GHS ABI, Big-Endian) and packaged into native `.rpl` modules (`tools/mono89/run-aot.sh`, `tools/mono-pack/package.py`):

- **100% AOT coverage**: build `v18` compiles **`45,582 / 45,582`** methods into `Assembly-CSharp_dll.rpl` (`5.1 MB`), alongside companion assemblies (`Assembly-CSharp-firstpass_dll.rpl` `2.8 MB`, `Newtonsoft_Json_dll.rpl` `825 KB`, etc.). For valid loading, every companion DLL in the build directory must match the MVID of its installed `*_dll.rpl`.
- **PowerPC ABI and runtime fixes**:
  - `mono-cross89` was patched to fix Big-Endian `Int64` word offsets and reserve `NON_PLT_GOT = 2` slots so `init_plt` does not overwrite `&mscorlib_got` in `got[1]`;
  - `mscorlib_dll.rpl` trampoline tables were expanded from `128` to `4,096`;
  - `RewriteWiiUPlatform.cs` automatically devirtualizes `18` generic interface call sites (`3` in `Assembly-CSharp` and `15` in `Newtonsoft.Json`, including `IAssetBundleWrapper.LoadAssetAsync` with its type parameter) into direct `Dispatch_*` dispatchers to work around missing IMT trampolines in PowerPC Full-AOT;
  - constraints were enforced for the `CloneHelperType` IL injector (`WiiUInputHelper.cs` is built without `try/catch` blocks and without cross-calls between helper classes).
- **Big-Endian terrain and PhysX 3.3**:
  - `UWE.Utils.LoadRawU16SquareGrid` was rewritten for streaming reads in `128 KB` chunks with `LE → BE` byte-swapping;
  - native `CompactOctree.RasterizeNative` was routed to the Big-Endian-safe managed `CompactOctree.Rasterize`, and `SimplifyMesh` in `UnityUWE.rpl` (`9` exports) was fixed (`old2newVertIds[i] = i`), restoring 3D Safe Shallows terrain;
  - the `physx::Sq::SceneQueryManager` constructor inside donor `Unity-master.rpx` was binary-patched (4 instructions → `BucketPruner` `eNONE = 0` with `.text` CRC32 recalculation), fixing a quantized `SqAABBTree` bug where all raycasts returned `0` after ~100 ticks and `EscapePod` sank continuously at `-48.76 m/s`.

### 2.3 Memory Profile Within the 1 GB MEM2 Quota

In earlier builds (`v11–v15`), batch loading spikes and Seaglide traversal across 2–3 biomes caused OOM crashes (`Alloc` reached `618 MB`, `GC` hit `234.8 MB`, and `RT` consumed `> 116 MB`). Build `v18` achieves a stable working profile in Cemu:

| Memory Component | Pre-optimization (`v11–v15`) | `v18` Profile (Cemu, Live World) | Measures Applied |
|---|---|---|---|
| **Total `Alloc` (MEM2)** | Spikes `618+ MB` → OOM | **`554–563 MB`** (stable) | Combined restrictions below |
| **Boehm `GC` heap** | Up to `234.8 MB` | **`160–179 MB`** | Disabled `ArrayPool` pre-warming, tuned `WiiUMemoryOptimizer` |
| **Active `RenderTexture` pool** | `116 MB` (spilling to MEM2) | **`23–29 MB`** (entirely in MEM1) | 3D `768×432`, Single-RT WBOIT, `ARGBHalf` water, no 12-pass Bloom |
| **`CompactOctrees` (voxels)** | `72.7 MB` | **`~42.3 MB`** | Tightened `LargeWorldStreamer` rings + `streaming-low.json` (`budgetMBs = 16`) |
| **UI textures and leaks** | `RGBA32`, `17 MB` leak in `MenuSceneFadeIn` | **`-47.6 MB`** total savings | 35 UI textures converted to `DXT5`/`RGBA4444` (`-30.6 MB`), fixed `MenuSceneFadeIn` (`-17 MB`) |
| **World textures and meshes** | Original PC mips + `.resS` | `~76 MB` textures / `~63 MB` meshes | Inlined `.resS`, `MAX_DIM=256`, `MAX_CUBE_DIM=64`, stripped redundant `isReadable` |

The `Resources.UnloadUnusedAssets()` trigger in `WiiUMemoryOptimizer` was raised from `545 MB` to **`590 MB`** (with a `90 s` cooldown), and batched `GC.Collect()` runs only on actual heap growth (`> 34 MB` / `> 24 MB`). This eliminated periodic `1.03–1.08 s` stalls every ~40 seconds.

---

## 3. GX2 Graphics, Latte Validation, and Single-RT WBOIT

### 3.1 Translating 5,600 Shaders and Real Latte vs. Cemu Differences

Subnautica shaders are extracted from embedded GLCore GLSL (platform 15), compiled with a patched `glslcompiler_mrt.rpl` (a 2-instruction patch setting `key.ps.nr_cbufs = 1 → 8` inside `r600::FragmentShader` to restore `SV_Target1..3` outputs for Deferred PBR), and packaged into Unity's two-layer Wii U platform 17 container (outer envelope `0x0c044f32` + inner Cafe record `CA FE EF AC`).

Bringing the build onto physical hardware exposed critical divergences between Cemu emulation and the real Latte GPU:

| Latte GX2 Hardware Trait | Cemu Behavior (Vulkan) | Real Wii U Behavior | Universal Fix |
|---|---|---|---|
| `cb_shader_control` across `1,900` MRT shaders | Ignores mask, outputs all RTs | Drops `RT2..RT4` → dark blue unlit logo | Patched to `0x7 / 0xF / 0x1F` in `patch_translated_r600_shaders.py` |
| `num_spi_vs_out_id` (`696` shaders) | Ignores `16..17 > 10` | Vertex shader interpolator error/corruption | Clamped `4,267` entries to `ceil(n_exports / 4) <= 10` |
| `num_spi_ps_input_cntl` (`40` shaders) | Ignores mismatch | Inconsistency with `spi_ps_in_control_0 & 0x3F` | Aligned counters in `cafeglsl_to_cafe_record.py` |
| Bilinear filtering on `ARGBFloat` / `RGFloat` | Emulated via desktop Vulkan | Unsupported in hardware → black triangle instead of ocean | Switched `WaterDisplacement` (`256×256 ARGBHalf`), `WaterNormals` (`256×256 RGHalf, aniso=1`), `ClipCamera` (`512×512 RGHalf`) |

The final audit of all **`5,600` GX2 blobs** (`4,571` in `Data` + `1,029` in `AssetBundles`) confirms **`bad_nout = 0, bad_nin = 0, bad_cb = 0`**. Additionally, `BC6H` cubemaps are converted offline (`convert_bc6h_cubemaps.py`), and `RenderTexture.useMipMap` is disabled at 9 sites (`GenerateRenderSurfaceMips` is a no-op on Wii U). Moving water buffers to 16-bit `Half` not only resolved the black triangle on Latte, but also sped up wave simulation 4× while saving `8.5 MB` of RT RAM.

### 3.2 Single-RT WBOIT: Ocean Transparency, Fire, and Explosions

When `Unity-master.rpx` transitions from the Deferred G-Buffer to the Forward transparency pass, only `RT0` is bound. As a result, Subnautica's original WBOIT shaders — which wrote accumulation and revealage weights to `SV_Target1` / `SV_Target2` — were completely discarded, making Lifepod fire, smoke, and the Aurora explosion invisible.

`tools/cemu-debug/convert_wboit_single_rt.py` performs a systematic rewrite at the R600 bytecode and material levels:
- rewrote **`560` WBOIT R600 blobs** (`23` shaders, including `UWE/Particles/UBER`, `MarmosetUBER`, `FX/WBOIT-fireball-Triplanar*`, `basegeneratorpieces`) to output directly to `RT0` (`PIX1 → EXP_DONE PIX0`, `cb_shader_mask = 0xf`, `cb_shader_control = 0x1`);
- updated `19` blend passes and `166` materials (`_DstBlend: 1 → 10`);
- forced `_WBOIT_WeightToggle = 0f` globally and disabled the intermediate `WBOIT TexA / TexB` buffers.

Beyond restoring all transparent and fire effects, dropping dual-buffer WBOIT saved `6 MB` of `RenderTexture` memory and `3` fullscreen GPU passes per frame.

### 3.3 `768×432` 3D Rendering, AMD FidelityFX CAS, and Native 720p HUD

To keep all render targets inside `32 MB` MEM1 eDRAM and reduce Latte fillrate pressure:
- internal 3D resolution is locked to **`768×432`** (width multiple of 64 for GX2 tiling without row-stride padding; `64%` fewer pixels than 720p and `25%` less bandwidth than `854×480`);
- upscaling to `1280×720` runs in a single pass via `Hidden/WiiU/AMDCASUpscale` (**AMD FidelityFX CAS**, `sharp = 0.80`) with explicit `Graphics.SetRenderTarget(null)` and `GL.Viewport(0, 0, Screen.width, Screen.height)` (working around `Graphics.Blit` inheriting `Camera.pixelRect` and drawing into a quarter of the screen);
- all HUD/UI elements render via a separate overlay camera at native **`1280×720`**;
- heavy PC post-processing (AO, SSR, Motion Blur, AA, DOF, dithering, 12-pass Bloom) and dynamic shadows (`shadowDistance = 0f`) are disabled while retaining `ColorGrading`;
- dynamic spherical underwater layer culling (`Camera.layerCullDistances`: `75 m` small props, `85 m` transparents, `95 m` structures, `135 m` terrain; `1,500 m` preserved at the surface);
- physics tick rate lowered from 50 Hz to **30 Hz** (`Time.fixedDeltaTime = 0.0333333f`, roughly `-40%` PhysX CPU load).

---

## 4. Audio Subsystem (`fmodstudio.rpl`) and Controls

### 4.1 Native FMOD Studio → `sndcore2` AX DSP on Core 2

Because the PC distribution ships no native Wii U FMOD Studio binary, a custom **`fmodstudio.rpl`** (`141 KB`, **`486` exports** in `v18`, compiled with `devkitPPC -mcpu=750 -mhard-float -O2`) was built alongside an offline bank indexer (`build_fmod_index.py`):

- **`fmod_wiiu.idx` index** (`~115 KB`, Big-Endian): indexes `19` banks (including `MainMenu.bank`, `Player.bank`, `Env.bank`, `Pod.bank`, `music.bank`, `EnvBackground1.bank`), `1,052` events, and `2,479` FSB5 Vorbis samples with GUIDs, bus routing, 3D attenuation radii, and CRC32-verified Vorbis codebooks.
- **Core 2 isolation**: the `libvorbis` decoder and 48 kHz LPCM16 mixer are pinned to **Core 2** (`OS_THREAD_ATTRIB_AFFINITY_CPU2`) to avoid evicting the Unity main thread from Core 1's 2 MB L2 cache. Output uses 2 hardware AX DSP voices (TV + GamePad) with 64-byte alignment and `DCFlushRange`.
- **Priorities and crossfades**: supports up to `10` concurrent streams (`FMOD_MAX_STREAMS = 10`) with priority bus routing and background auto-ducking (`0.25f`), fixing dropped voice lines in the intro sequence, plus forced `is_loop = False` on one-shot events (`death_music`, `aurora_reveal`, `ship_explode*`):

| FMOD Bus (`bus`) | Role | Fade-in / Fade-out | Wii U Behavior |
|---|---|---|---|
| `bus = 3` | Voice / Cinematic | Instant start | Highest priority, auto-ducks background to `0.25f` |
| `bus = 1` | Biome music | `2.2 s` / `3.0 s` | Smooth 48 kHz crossfade via `STOP_ALLOWFADEOUT` |
| `bus = 4` | Ocean ambience | `2.2 s` / `3.0 s` | Smooth transitions on depth and biome changes |
| `bus = 2` | Gameplay SFX | `0.30 s` (loops) | 3D attenuation using radii from `fmod_wiiu.idx` |

- **Physical hardware telemetry**: `WiiU_LogLine` in `fmod_wiiu_audio.c` explicitly mounts the SD card via `FSGetMountSource(FS_MOUNT_SOURCE_SD)` + `FSMount` and writes structured logs to `SD:/subnautica_wiiu.log` (falling back to `/vol/save/common/subnautica_wiiu.log`) with tags `[WiiUCAS]`, `[WiiUFPS]`, `[WiiUMem]`, `[WiiUMem-RT]`, `[WiiUBatch]`, `[WiiUUnload]`, and `[WiiU-Rend]`.

### 4.2 Input, Saves, and Alterra PDA Plans

The `WiiUInputBridge` (injected into `Assembly-CSharp.dll`) unifies **Wii U GamePad** and **Wii U Pro Controller** input with a `0.08` deadzone and full Subnautica bindings (`Minus` for PDA, `Plus` for pause). For reliable saving on physical hardware, `IngameMenu.CaptureSaveScreenshot()` (which called `Texture2D.ReadPixels()` and hung on GX2) was replaced with a fast `64×36` thumbnail, and `SaveLoadManager` bypasses the file modification-time filter (`GetLastWriteTimeUtc`) that rejected saves when `/$SAVE` reported system date `0001/1970`.

In `v18`, the GamePad operates in TV mirror mode (`Core.gamePadSource = DisplayIndex.TV`). **Offloading the Alterra PDA interface to the GamePad touchscreen** remains planned but is deliberately deferred until baseline memory budgets and frame rates stabilize on physical hardware, since independent DRC rendering requires additional MEM1 `RenderTexture` allocations and a separate UI pass.

---

## 5. Verified Telemetry and Open Engineering Issues

A central finding of the R&D phase: **Cemu numbers do not reflect real Wii U performance**. Cemu runs recompiled PowerPC code and graphics on host CPUs and GPUs (x86 / Apple Silicon + Vulkan) without modeling the true latency of the 1.24 GHz Espresso CPU, 550 MHz Latte GPU, or MEM2 bus.

| Scene / Metric | Cemu 2.6 (PC / Apple Silicon) | Real Nintendo Wii U (`SD:/subnautica_wiiu.log`) | Status / Cause of Divergence |
|---|---:|---:|---|
| **Main menu (3D logo + ocean)** | `56–60 FPS` | **`8–12 FPS`** (`~10 FPS`) | Real Core 1 CPU latency + 550 MHz Latte fillrate/shader throughput |
| **Live gameplay (Lifepod 5 / Safe Shallows)** | **`24–30 FPS`** (early MRT: `21.7–24.7 FPS`) | World load stalls in `v18` before `#1` (see `~825 MB` ceiling below) | Cemu finishes world loading; console hits `Rsv + GC + max_codesize` ceiling |
| **In-world `Alloc` / `GC`** | `554–563 MB` / `160–179 MB` | `Rsv ~500–510 MB` + `GC 80–151 MB` during batch load | On console, Unity reserves all of MEM2 for its allocator; `max_codesize` subtracts from the shared pool |
| **Active `RenderTexture` (MEM1)** | `23–29 MB` (`<= 32 MB`) | `23–29 MB` (`<= 32 MB`) | Fits inside MEM1 eDRAM at `768×432` + Single-RT WBOIT |
| **FMOD → AX DSP audio** | Live streaming output (19 banks) | Verified on console | Isolated on Core 2; no Core 1 L2 cache impact |

### 5.1 Critical Unresolved Issues and Next-Stage Roadmap

1. **Physical Wii U total memory ceiling (`~825 MB` for `max_codesize + Rsv + GC`)**:
   Logs from four consecutive physical-hardware runs (`v18–v21`) established a reproducible hard ceiling where every megabyte reclaimed from `cos.xml::max_codesize` translates directly into usable batch-loading headroom:

| R&D Build | `max_codesize` | `Rsv` (Unity) | `GC` (Mono) | Total | Hang Point on Wii U |
|---|---:|---:|---:|---:|---|
| `v18` | `224 MB` | `~500 MB` | `80 MB` | `~804 MB` | Before `[WiiUBatch] #1` |
| `v19` | `180 MB` | `510 MB` | `138 MB` | `828 MB` | After `#9` |
| `v20` | `172 MB` | `506 MB` | `149 MB` | `827 MB` | After `#17` |
| `v21` | `168 MB` | `506 MB` | `151 MB` | `825 MB` | After `#17` |

   The `GC` heap growth (`~2 MB` per batch) consists of live world objects rather than garbage, so frequent `GC.Collect()` calls cannot reclaim it. In the experimental `v22` branch, `max_codesize` is reduced to `160 MB` (`0x0a000000` with actual code size `152 MB`), and the heavy Cyclops scene-prefab (`level6` + `sharedassets6`: `~29 MB` assets + `100 MB` `resS`) is removed from `LightmappedPrefabs.autoloadScenes` in favor of on-demand loading (`RequestScenePrefab`).

2. **Ocean voxel chunk streaming and I/O load**:
   In early build `v13`, aggressive grid reductions caused terrain seams, missing seafloors in the Mushroom Forest, and near-zero fauna (`Creatures = 0..2`). In `v18`, `clipmaps-low.json` and `streaming-low.json` (`maxFrameMs: 4`, `maxSubFrameMs: 4`, `maxInsideFrameMs: 3`, `budgetMBs: 16`) are balanced as follows:

| LOD Level (`clipmaps-low.json`) | Chunk Grid | `meshOverlap` | Creatures / Grass / Meshes |
|---|---|---:|---|
| `L0` (near zone) | `4×4×4` | `0` | Grass capped at `maxVerts: 4500`, `reduction: 0.65` |
| `L1` (mid zone) | `5×4×4` | `1` | Prevents geometry seams and gaps near the player |
| `L2` (far zone) | `4×4×4` | — | `entities: true` (preserves fish and creature spawns) |
| `L3` (horizon) | `4×3×3` | — | `ignoreMeshes: true`, `entities: false` |

   Even under these limits, `ClipMap` / `CompactOctrees` imposes heavy Core 0 and Core 1 load from USB/SD streaming and managed terrain mesh generation (`CompactOctree.Rasterize`). Moving critical voxel meshing loops into native C inside `UnityUWE.rpl` using Paired Singles remains one of the largest untapped speedup levers.

3. **Isolating CPU vs. GPU bottlenecks on physical hardware (`~10 FPS`)**:
   To avoid optimizing blindly against Cemu metrics, the diagnostic harness now records a main-thread frame breakdown `[WiiUFPS] ms U= R= W= max=` (`U` — gameplay `Update` scripts, `R` — 3D culling and submission, `W` — UI, Present, GPU/VSync wait, and physics) alongside renderer visibility auditing `[WiiU-Rend]`. Subsequent iterations will be driven strictly by `U/R/W` profiles from real hardware, evaluating lower internal resolutions (`704×396` / `640×360`), ocean mesh simplification, and targeted offloading of hot C# scripts.

4. **Transition to a local PC-copy adapter/patcher**:
   Once world loading is stabilized and acceptable frame rates are achieved on physical hardware, the build pipeline (`IL patches` + `AOT` + `GX2 shaders` + `fmod_wiiu.idx`) is slated to be packaged as a reproducible local adapter, avoiding distribution of `9.2 GB` of game assets.
