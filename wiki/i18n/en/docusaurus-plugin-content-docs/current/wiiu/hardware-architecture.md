---
id: hardware-architecture
title: "Nintendo Wii U Architecture: A Practical Analysis for Porting"
sidebar_label: "Wii U Architecture (Copetti)"
sidebar_position: 1
description: "Breakdown of Wii U subsystems (Espresso PPC750CL, Latte GPU7, MEM1/MEM2, AX DSP, DRH/GamePad, Cafe OS) from an engineering porting perspective."
---

# Nintendo Wii U Architecture: A Practical Analysis for Porting

The Nintendo Wii U (model WUP-001, 2012) is built around a multi-chip module (MCM) combining the tri-core PowerPC CPU **Espresso** and the graphics/system chip **Latte** in a single package. Unlike eighth-generation x86-64 consoles (PS4, Xbox One), the Wii U is a direct architectural evolution of the GameCube → Wii lineage, adding programmable AMD Radeon HD-class graphics (TeraScale, modern for 2012) and a dedicated wireless video pipeline for the GamePad controller.

For an engineer porting or reconstructing game engines on Wii U, the primary constraints are not peak GPU throughput, but the combination of an **asymmetric PowerPC cache hierarchy**, a **narrow 64-bit DDR3 bus (12.8 GB/s)**, a **tight eDRAM budget (MEM1 = 32 MB)**, and the requirement to drive two independent displays simultaneously (TV + DRC).

## 1. Platform Context and Hardware Continuity

Nintendo's home console family from 2001 to 2017 was based on a single IBM PowerPC 750 microarchitecture:

- **Gekko** (GameCube, 2001): single-core PPC 750CXe @ 486 MHz, 256 KB L2, Paired Singles SIMD extension, Flipper GPU.
- **Broadway** (Wii, 2006): single-core PPC 750CL @ 729 MHz, 256 KB L2, Hollywood GPU with an embedded ARM926EJ-S (Starlet) for OS and security.
- **Espresso** (Wii U, 2012): tri-core PPC 750CL @ 1.243125 GHz, asymmetric L2 (512 KB / 2 MB / 512 KB), MCM package with the **Latte** GPU and an ARM926EJ-S security coprocessor (**Starbuck**).

Backward compatibility with Wii is implemented in hardware via **vWii** mode: Latte includes a Hollywood (GX) fixed-function compatibility block, while Espresso disables Cores 0 and 2 and clocks Core 1 down to 729 MHz. In native **Cafe OS** mode, all three cores, the full MEM2 allocation, and the programmable GPU7 (GX2) are available.

```mermaid
flowchart TB
    subgraph MCM["Wii U Multi-Chip Module (MCM)"]
        subgraph Espresso["Espresso CPU (IBM 45 nm, Big-Endian)"]
            C0["Core 0: PPC 750CL (512 KB L2)"]
            C1["Core 1: PPC 750CL (2 MB L2)"]
            C2["Core 2: PPC 750CL (512 KB L2)"]
        end
        subgraph Latte["Latte SoC (AMD/Renesas 40 nm)"]
            GPU["GPU7 (TeraScale R600/R700, 320 ALUs @ 550 MHz)"]
            MEM1["MEM1: 32 MB eDRAM (on-die)"]
            MEM0["MEM0: 3 MB SRAM (IOSU / Starbuck)"]
            DSP["AX DSP (120 MHz, 96 hardware voices)"]
            ARM["Starbuck (ARM926EJ-S @ 243 MHz, IOSU)"]
            MEMCTRL["Memory Controller (64-bit DDR3-1600)"]
        end
    end

    MEM2["MEM2: 2 GB DDR3 (1 GB OS + 1 GB app, 12.8 GB/s)"]
    DRH["DRH: 5 GHz 802.11n Broadcom (H.264 854x480 @ 60 Hz)"]
    HDMI["TV Video Output (HDMI / AV, up to 1080p60)"]
    NAND["eMMC / SLC NAND + USB / SD"]

    C0 <--> MEMCTRL
    C1 <--> MEMCTRL
    C2 <--> MEMCTRL
    GPU <--> MEM1
    GPU <--> MEMCTRL
    MEMCTRL <--> MEM2
    ARM <--> MEM0
    ARM <--> NAND
    GPU --> HDMI
    GPU --> DRH
    DSP --> HDMI
    DSP --> DRH
```

## 2. Hardware Specifications Summary

| Subsystem | Component | Specification | Porting Engineering Constraint |
| :--- | :--- | :--- | :--- |
| **CPU** | IBM Espresso (3× PPC 750CL) | 1.243125 GHz, Out-of-Order (2-wide), Big-Endian | No SMT; no AltiVec; weak inter-core SMP scaling |
| **CPU Cache** | L1 / L2 per core | L1: 32 KB I + 32 KB D; L2: 512 KB / 2 MB / 512 KB | Main thread must run on Core 1 (2 MB L2) |
| **SIMD** | Paired Singles (Gekko/Broadway ISA) | 2× float32 in 64-bit FPRs (`ps_madd`, `psq_l`) | 2-component vectors only; requires manual or compiler vectorization |
| **GPU** | AMD Latte (GPU7 / RV770-class) | 320 ALUs (5-wide VLIW), 550 MHz, ~352 GFLOPS FP32 | Sensitive to scalar stalls and GPR pressure |
| **eDRAM** | MEM1 (on Latte die) | 32 MB (~22–32 MB available to app) | All active Color/Depth/Hi-Z buffers must fit in eDRAM |
| **RAM** | MEM2 (4× 512 MB DDR3-1600) | 2 GB total: 1 GB Cafe OS + 1 GB application | 64-bit bus (12.8 GB/s) — primary bottleneck on L2 misses |
| **SRAM** | MEM0 (internal IOSU memory) | 3 MB | Reserved for Starbuck/IOSU kernel, not directly accessible to apps |
| **Audio** | AX DSP (`sndcore2`) | 120 MHz, hardware GCADPCM / PCM16 | Requires strict buffer alignment and separate TV/DRC routing |
| **GamePad** | DRC + DRH host module | 854×480 @ 60 Hz, H.264 over 5 GHz 802.11n, VPAD | Hardware encoder reads the finished scan buffer; dual-screen rendering doubles draw calls |
| **Security** | Starbuck (ARM926EJ-S) | 243 MHz, runs IOSU | Handles FS, networking, cryptography, and `nn::save` via IPC |

## 3. Espresso CPU Compute Subsystem

The **Espresso** processor integrates three modified PowerPC 750CL cores clocked at `1.243125 GHz` (bus clock `248.625 MHz`, `5x` multiplier). Each core has a superscalar out-of-order pipeline capable of dispatching and retiring up to 2 instructions per cycle (plus a dedicated branch processing unit, BPU), two integer ALUs, one FPU supporting Paired Singles, and one Load/Store unit.

### L2 Cache Asymmetry and Threading Model

Espresso's most distinctive quirk is its asymmetric write-back L2 cache:

- **Core 0**: 512 KB L2 (shared with system background services when returning to HOME or overlays).
- **Core 1**: **2 MB L2** — the dedicated "primary" core for the game loop and render submission thread.
- **Core 2**: 512 KB L2 — auxiliary core (audio, streaming I/O, asynchronous jobs).

:::warning Lack of Modern SMP Scaling
Espresso has no shared L3 cache. Coherency across L1/L2 caches on different cores is maintained via MESI over the shared system bus. Frequent cache-line ping-ponging (false sharing) and heavy cross-core `lwarx`/`stwcx.` atomics sharply degrade throughput. Furthermore, Cafe OS uses a **cooperative priority-based scheduler** with fixed core affinity (`OS_THREAD_ATTRIB_AFFINITY_CPU0/1/2`): a thread pinned to one core does not automatically migrate to an idle core.
:::

### Endianness (Big-Endian) and Paired Singles SIMD

Espresso operates strictly in **Big-Endian** (MSB first). Porting code from x86-64/ARM64 requires:

1. Explicit byte-swapping for binary assets, network packets, and format headers (`__builtin_bswap16` / `__builtin_bswap32`, or hardware byte-reversed load/store instructions `lhbrx` / `lwbrx` / `sthbrx` / `stwbrx`).
2. Auditing all `union` type-punning, `bitfields`, and raw `memcpy` struct serialization to disk or over the network.
3. Accounting for 2-byte `wchar_t` in the standard Cafe SDK ABI (`-fshort-wchar`) when the source project uses wide strings.

Instead of the 128-bit AltiVec (VMX) unit found in Xbox 360 and PS3, Espresso inherits the **Paired Singles** (PS) extension from Gekko: 32 64-bit floating-point registers (`f0`–`f31`) interpreted as pairs of `float32` values (`ps0`, `ps1`).

```text
Key Paired Singles instructions (PPC 750CL):
  psq_l   frD, d(rA), W, I   ; load float/int8/int16 pair with hardware dequantization (GQR0..GQR7)
  psq_st  frS, d(rA), W, I   ; store pair with hardware quantization
  ps_madd frD, frA, frC, frB ; (A.ps0 * C.ps0 + B.ps0, A.ps1 * C.ps1 + B.ps1) at 1-cycle throughput
  frsqrte frD, frB           ; fast hardware 1/sqrt(x) estimate (~5-bit precision + 1 Newton iteration)
```

Practical thread placement on Espresso:

- **Core 1 (2 MB L2)**: main game loop, GX2 command buffer recording, UI/HUD, and scene logic with large working sets.
- **Core 0 (512 KB L2)**: server logic, physics, chunk generation, and background saving (`CStorage`, `zlib` compression).
- **Core 2 (512 KB L2)**: audio subsystem (`AXInit`, software mixing/decoding), async streaming I/O, and vertex/lighting buffer rebuilds.

## 4. Memory Subsystem: MEM0, MEM1, MEM2, and Coherency

The Wii U address space spans three physically distinct memory banks with fundamentally different latency and bandwidth profiles:

1. **MEM0 (3 MB embedded SRAM)**: used exclusively by the Starbuck ARM coprocessor (IOSU) for the microkernel, filesystem drivers, Wi-Fi/USB stacks, and cryptographic buffers. Not directly accessible to applications on Espresso.
2. **MEM1 (32 MB eDRAM on the Latte die)**: high-bandwidth, low-latency on-die memory dedicated to GPU7. Accessible to applications via `MEMGetBaseHeapHandle(MEM_BASE_HEAP_MEM1)` (usable capacity for application surfaces is ~22–32 MB depending on OS configuration). MEM1 holds active **Color Buffers**, **Depth/Stencil Buffers**, and **Hi-Z** tables. Placing a render target in MEM2 is technically possible, but causes a severe fillrate collapse due to DDR3 bus contention with the CPU.
3. **MEM2 (2 GB DDR3-1600, 64-bit bus)**: main system RAM with a theoretical peak bandwidth of **12.8 GB/s**. Exactly 1 GB is reserved for Cafe OS and system applets (HOME Menu, browser, Miiverse/eShop), leaving **1 GB** (with `max_size = 0x40000000` in `cos.xml`) for the application's code (RPX), heap (`MEM_BASE_HEAP_MEM2`), textures, vertex/index buffers, and audio data.
4. **Foreground Bucket (`MEM_BASE_HEAP_FG`)**: a separate ~64 MB region granted to the application only while it is in the foreground (between `ProcUI` Acquire and Release events). Intended for double-buffered TV (`GX2SetTVBuffer`) and DRC (`GX2SetDRCBuffer`) scan buffers, as well as temporary buffers such as save thumbnails. When transitioning to the background (HOME button press), the application must release MEM1 and the Foreground Bucket.

### CPU ↔ GPU Cache Coherency

Espresso and Latte **do not maintain automatic cache coherency** across MEM2 and MEM1. Any buffer written by the CPU (vertices, textures, uniforms, shader bytecode, GX2 command buffers) must be flushed from the CPU data cache before GPU access (cache line size is 32 bytes; 64-byte or 256-byte alignment is recommended):

- `DCFlushRange(ptr, size)` — forces dirty CPU L1/L2 lines out to RAM (DDR3).
- `DCInvalidateRange(ptr, size)` — invalidates CPU cache lines prior to reading data written by the GPU or DMA (e.g., capturing a screenshot or save thumbnail).
- `GX2Invalidate(mode, ptr, size)` — manages GPU7's internal caches:
  - `GX2_INVALIDATE_CPU` — flushes CPU cache for a buffer before GPU reads;
  - `GX2_INVALIDATE_CPU_SHADER` — mandatory flush after loading a shader program into memory;
  - `GX2_INVALIDATE_COLOR_BUFFER | GX2_INVALIDATE_TEXTURE` — barrier between writing a render target and subsequently sampling that same surface as a texture (e.g., before post-processing or resolve).

Missing `GX2Invalidate` calls are one of the most frequent causes of hard-to-reproduce visual artifacts on real hardware (since Cemu frequently masks missing cache invalidations).

## 5. Latte Graphics Pipeline (GPU7) and GX2 API

The **Latte (GPU7)** core is based on **AMD TeraScale (R600/R700 family, close to Radeon HD 4650/4670)** with custom hardware modifications for eDRAM and the console **GX2** API.

### GPU7 Compute Organization

- **4 SIMD engines × 16 stream processors × 5 ALUs (VLIW5)** = **320 stream cores** at `550 MHz`.
- Each 5-wide VLIW instruction bundle executes up to 4 `FMAD` operations (`x, y, z, w`) plus 1 transcendental operation (`t`: `RCP`, `RSQ`, `LOG`, `EXP`, `SIN`, `COS`) per cycle. Sequential scalar dependencies leave VLIW slots idle.
- **16 texture mapping units (TMUs)**, **8 render output units (ROPs)**, baseline R600-level hardware tessellation, geometry shaders, and a **Command Processor (CP)** that fetches command buffers from MEM2 via DMA.
- The internal shader register file is partitioned manually across pipeline stages via `GX2SetShaderModeEx(mode, numVsGprs, numVsStack, numGsGprs, numGsStack, numPsGprs, numPsStack)` — for example, `48` GPRs for VS and `200` GPRs for PS under `GX2_SHADER_MODE_UNIFORM_REGISTER`.

### MEM1 Budget, eDRAM Aliasing, and Early-Z / Hi-Z

eDRAM capacity is capped at 32 MB (~22–32 MB available to the application). For reference, a single uncompressed 1080p `RGBA8` color buffer consumes ~8.3 MB, a `D24_S8` depth buffer takes another ~8.3 MB, and a 720p 16-bit HDR `R16G16B16A16_FLOAT` buffer takes ~7.4 MB. When a game renders two screens (TV + DRC) alongside transparency and post-processing targets, allocating all surfaces concurrently will exhaust MEM1.

```mermaid
flowchart LR
    subgraph MEM1["MEM1 eDRAM (32 MB)"]
        CB["TV Color Buffer (720p RGBA8)"]
        DB["TV Depth + Hi-Z (720p D24_S8)"]
        DRC_CB["DRC Color Buffer (854x480 RGBA8)"]
        subgraph Alias["Shared Aliased Block (~22 MB)"]
            A1["Pass 1: Alpha / OIT Buffer (R16G16B16A16F)"]
            A2["Pass 2: TV Resolve / CAS Target (720p or 1080p)"]
            A3["Block Tail: DRC Resolved + DRC Depth/Hi-Z"]
        end
    end

    subgraph FG["Foreground Bucket (~64 MB DDR3)"]
        TVScan["TV Scan Buffer (Double Buffer)"]
        DRCScan["DRC Scan Buffer (Double Buffer)"]
    end

    CB -->|"GX2Invalidate + Post-Pass"| A2
    A1 -.->|"Shared memory (sequential passes)"| A2
    A2 -->|"GX2CopyColorBufferToScanBuffer"| TVScan
    DRC_CB -->|"Gamma / Resolve"| A3
    A3 -->|"GX2CopyColorBufferToScanBuffer"| DRCScan
```

Standard GPU7 and GX2 engineering techniques:

1. **eDRAM Aliasing (memory reuse)**: surfaces with non-overlapping lifetimes within a frame (e.g., a transparency accumulation buffer and the final TV post-processing target) point to the same base `imagePtr` in MEM1. A `GX2Invalidate` barrier is mandatory whenever switching buffer roles.
2. **Hi-Z (Hierarchical Z) and Early-Z**: enabling `GX2InitDepthBufferHiZEnable` allocates a compact hierarchical depth map (tens to hundreds of kilobytes in MEM1), allowing entire pixel tiles to be rejected prior to fragment shader execution. Drawing opaque geometry front-to-back and avoiding `discard`/`kill` (alpha test) where unnecessary is critical, as `discard` disables Early-Z.
3. **GrabPass and transparency constraints**: a traditional `GrabPass` (copying the current color buffer into a texture mid-frame for refraction/water) is expensive on GPU7 because it forces a ROP pipeline flush, cache invalidation, and an extra target. Bulk transparency (glass, water, particles) is typically handled via sorted passes or Order-Independent Transparency (OIT) using a 16-bit accumulation buffer in MEM1.
4. **Surface tiling**: GPU7 achieves peak efficiency only with tiled layouts (`GX2_TILE_MODE_2D_TILED_THIN1`, etc.). Linear layouts (`GX2_TILE_MODE_LINEAR_ALIGNED`) should be reserved for surfaces read directly by the CPU (such as save-slot thumbnails).

### Shader Compilation: GFD and CafeGLSL

GPU7 does not consume raw GLSL at runtime in production — the GX2 driver loads compiled R600/R700 microcode in `GX2VertexShader` / `GX2PixelShader` / `GX2GeometryShader` structures, typically packaged inside a **GFD (`.gsh`)** container.

- The official SDK used the proprietary offline compiler `gshCompile`.
- Open-source and homebrew ports rely on **`CafeGLSL`** (a wrapper around the `glslcompiler.rpl` library embedded in Wii U firmware / accessible under Aroma, or offline microcode generation serialized into `.inc`/`.gsh` `GX2PixelShader` structures).
- Every vertex shader requires a **Fetch Shader** (`GX2InitFetchShader`) describing vertex attribute layout, data formats, and endian swapping (`GX2_ENDIANSWAP_8IN32`, etc.).

## 6. Audio Subsystem: AX DSP and TV / DRC Routing

Audio processing is offloaded to a dedicated **AX DSP** running at `120 MHz` (an evolution of the GameCube/Wii DSP), controlled through **`sndcore2.rpl`** (`AXInit`, `AXAcquireVoice`, `MIXInit`, etc.; early titles also used the legacy `snd_core.rpl`).

Key subsystem properties:

- **Sample rate**: native AX output operates at **32 kHz** or **48 kHz** (configured at driver initialization; many multiplatform engines and Miles Sound System select 32 kHz to reduce CPU and memory overhead).
- **Hardware decoding**: the DSP natively decodes **PCM16**, **PCM8**, and **GCADPCM** (Nintendo's 4-bit ADPCM at ~3.5:1 compression) with zero Espresso CPU load. Other codecs (e.g., Bink Audio `.binka`, Vorbis, Opus, IMA-ADPCM) are decoded in software on Espresso (typically on **Core 2**), feeding PCM data to AX voices via ring buffers.
- **Hardware voices**: up to **96 simultaneous hardware voices**. When an engine (such as Miles) exposes more virtual voices (e.g., 128), a CPU software mixer mixes them down into final streams before submitting to AX.
- **Independent TV and DRC routing**: each AX voice carries separate gain matrices for the **TV** bus (up to 6-channel LPCM 5.1 over HDMI or stereo) and the **DRC** bus (stereo to the GamePad speakers or 3.5 mm jack). This enables completely distinct audio mixes on TV and GamePad — for instance, in dual-screen local co-op without split-screen.

## 7. Wii U GamePad (DRC) and DRH Wireless Link

The Wii U GamePad (**DRC — Display Remote Controller**) is a thin wireless client featuring a resistive **854×480 @ 60 Hz** (16:9) touchscreen, stereo speakers, microphone, camera, NFC reader, and 9-axis IMU (accelerometer, gyroscope, magnetometer).

### DRH Radio Link and Video Stream

Inside the console sits a dedicated **DRH (Display Remote Host)** Wi-Fi module based on a Broadcom BCM43362/BCM43237 chipset operating at **5 GHz (802.11n)** over a proprietary low-latency protocol (~1 frame / ~16–20 ms). Latte's hardware encoder reads the double-buffered scan buffer supplied to `GX2SetDRCBuffer`, compresses it into a low-latency **H.264** stream, and transmits it to the DRC.

Controller polling is handled via **`vpad.rpl`**:

- `VPADRead(VPAD_CHAN_0, buffers, count, &error)` returns up to 16 samples at ~60 Hz (buttons, analog sticks, accelerometer/gyroscope telemetry, and raw touchscreen coordinates).
- `VPADGetTPCalibratedPoint()` maps raw resistive panel coordinates (0..4095) into `854×480` (or `1280×720` depending on `VPADTPResolution`) screen space.

:::note Cost of Independent Dual-Screen Rendering
In mirrored mode (Off-TV Play), DRC output is cheap: a single fullscreen copy/downscale pass from 720p to 854×480. In **independent 3D rendering** for two players (TV + GamePad), both CPU work (scene traversal, frustum culling, GX2 command recording) and GPU work (vertex processing, depth and color fill) effectively double, and the MEM1 budget must simultaneously accommodate a dedicated DRC depth buffer (`D24_S8` + Hi-Z) and color target.
:::

## 8. Cafe OS Software Stack, Packaging Formats, and Save Quotas

### Cafe OS, IOSU, and RPX / RPL Dynamic Linking

The Wii U software environment is split across two privilege domains:

- **IOSU** (on ARM Starbuck): privileged microkernel, filesystem drivers (MLC NAND, SLC, USB, SD, ODD), networking stack, account management (`ACT`), and save quotas.
- **Cafe OS** (on PowerPC Espresso): user-space kernel (`coreinit.rpl`) and system dynamic libraries (**RPLs**: `gx2.rpl`, `sndcore2.rpl`, `vpad.rpl`, `padscore.rpl`, `nn_save.rpl`, `nn_ac.rpl`, `nn_swkbd.rpl`, `zlib125.rpl`, `nlibcurl.rpl`, etc.).

Wii U executables — **RPX** (main binary) and **RPL** (shared libraries) — use a modified **ELF32 PowerPC Big-Endian** format with zlib-compressed sections and `.fimport_*` / `.dimport_*` import tables. At launch, the Cafe OS loader decompresses sections into fixed virtual address ranges (code typically starting at `0x02000000`, data at `0x10000000`) and patches calls to system RPLs.

Open-source development uses **WUT (Wii U Toolchain)** on top of `devkitPPC` (GCC), or specialized compilers such as RedHills Clang when ABI compatibility with the original Green Hills C++ ABI is required. WUT provides Cafe OS headers, system RPL export lists (`.def`), and packaging tools (`elf2rpl`, `wuhbtool`).

### Delivery Format Comparison: Aroma (`.wuhb`) vs. WUP Installer

| Criterion | Aroma Bundle (`.wuhb`) | WUP Installer (`.app` / `.h3` / `TMD` / FST) |
| :--- | :--- | :--- |
| **Runtime Environment** | Aroma CFW (direct launch from Wii U Menu / homebrew) | Installed to NAND (MLC) or USB storage via WUP Installer |
| **Internal Structure** | Single container file (RPX + embedded RomFS + metadata/icons) | Encrypted content files (`00000000.app`..`N.app`), `.h3` hash trees, `title.tmd`, `title.tik`, `title.cert` |
| **Asset Mounting** | Via `wuhb`/RomFS (`/vol/content` backed by SD card) | Native WFS/FST filesystem via IOSU (`/vol/content`) |
| **Memory Limits (`cos.xml`)** | Inherited from host title (Mii Maker / Health & Safety, with Aroma patches) | Dedicated `app.xml` and `cos.xml` (full control over `max_size`, IOSU permissions, `Title ID`) |
| **Saves (`nn::save`)** | Often redirected to SD (`sd:/wiiu/apps/...`) or shared quota | Dedicated save directory per `Title ID` and account slot on MLC/USB |
| **I/O Throughput** | Limited by SD card controller (~10–20 MB/s) | Higher on MLC/USB; more stable for streaming large archives and audio |

### `nn::save` Subsystem and Quotas

Native Wii U titles store user data through **`nn_save.rpl`** layered on top of the `FS` file API. Quota sizes are statically declared in `meta/meta.xml`:

- `common_save_size` — shared directory accessible to all console profiles;
- `account_save_size` — per-profile quota (`nn::act::GetSlotNo()`).

Quota updates are **transactional**: file modifications (`SAVEOpenFile`, `FSWriteFile`, `FSCloseFile`) are only committed after an explicit `SAVEFlushQuota()` call. On write failure, out-of-space error, or abnormal interruption, the application invokes `SAVERollbackQuota()`, reverting the slot's filesystem to its last consistent state. When designing a port, this requires strict quota budgeting, accounting for NAND block granularity, and handling the `ProcUI` save lifecycle (`SaveCallback` → `OSSavesDone_ReadyToRelease()`) on exit.
