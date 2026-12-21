---
id: minecraft
title: "Minecraft: Wii U Edition — C++ Reconstruction, DualScreen, and AMD CAS"
sidebar_label: "Minecraft: Wii U Edition"
sidebar_position: 1
description: "Technical breakdown of the Minecraft: Wii U Edition (Update v688) C++ reconstruction: RedHills ABI, dual-screen rendering in MEM1, AMD FidelityFX CAS 1080p, and 2P Miles/AX audio."
---

# Minecraft: Wii U Edition — C++ Reconstruction, DualScreen, and AMD CAS

This document details the engineering architecture of the **Minecraft: Wii U Edition** C++ reconstruction (4J Studios Legacy Console Edition codebase, **Update v688**) and the features engineered on top of it: independent dual-screen local co-op (**DualScreen / SeparateGamePad**), 720p → 1080p upscaling powered by **AMD FidelityFX CAS**, and split 3D audio routing between the TV and Wii U GamePad.

This project is a **decompilation (C++ source reconstruction)** rather than a static recompilation: the `Minecraft.Client.rpx` executable is built entirely from C++ source code with no binary fragments of the original executable. Only compiled shaders, conversion tables, keys, and game assets are extracted from a legitimate user dump during the `tools/prepare.py` step.

## 1. Project Passport

| Parameter | Value |
| :--- | :--- |
| **Title ID (EUR)** | Base: `00050000101D7500` · Update: `0005000E101D7500` (`WUP-P-AUMP`) |
| **Title ID (US)** | Base: `00050000101D9D00` · Update: `0005000E101D9D00` |
| **Target Version** | Update **v688** (`title_version = 0x02B0`, Cafe SDK `21301`) |
| **Source Codebase** | `3,753` `.cpp`, `3,873` `.hpp`, and `143` `.h` files (C++11 / C99), separated across a platform seam |
| **Executable Binary** | `Minecraft.Client.rpx` (`8.95 MB` / `9,380,635` B) |
| **Original Shaders** | 31 renderer shader objects (`RendererShaders.inc`) + 2 FFL (Mii) shaders |
| **Custom Shader** | `GammaCASShader.inc` (`gPixelShaderGammaCAS`, 230 words / `0x398` bytes) |
| **Memory Limit (`cos.xml`)** | `max_size = 0x40000000` (1 GB MEM2), `max_codesize = 0x0E000000` (224 MB) |
| **Output Formats (BYOA)** | `.wuhb` (`~1.41 GB` for Aroma) and WUP directory (`~1.44 GB`: `00000000.app`–`0000000A.app` + `.h3`/TMD) — built locally from your retail copy |
| **Modifications Repository** | [Nikita56792/minecraft-wiiu-dualscreen](https://github.com/Nikita56792/minecraft-wiiu-dualscreen) (DualScreen + AMD CAS + 2P Miles/AX patch layer) |

### Source Tree Structure

The codebase enforces a strict **platform seam**: no file under `source/game/` calls Cafe OS or GX2 APIs directly.

- `source/game/` — platform-independent core (`core`, `world`, `entity`, `item`, `network`, `server`, `minigame`, `ui`, `client/render`, `client/audio`).
- `source/platform/wiiu/` — implementations of `C4J*`/`C*` interfaces (`Renderer.cpp`, `Main.cpp`, `C4JThreadImpl.cpp`, `CStorage.cpp`, `CInput.cpp`, `CProfile.cpp`, `NQRNetworkManager_WiiU.cpp`, `pead.cpp`).
- `source/vendor/` — reconstructed third-party libraries linked statically into the RPX: Miles Sound System (`Miles*.cpp`), Bink Audio decoder (`BinkA*.cpp`), voice codec (`VCT*`), `dlmalloc.cpp`, `stb_truetype`.
- `source/nn/` — reconstructed Nintendo libraries (`nex`, `pia`, `save`, `swkbd`, `erreula`, `crypto`, `ffl` v1.5.6 submodule for Mii icons).
- `source/cafe/` — GX2/GFD declarations, matrix math (`mtx`, `mtx44`), `libsys` system layer, and `libsedg` C++ ABI support (`operator new`/`delete`, RTTI, `__call_dtors`).

## 2. Build Toolchain, ABI, and Memory Management

### RedHills Clang 19 and the Green Hills C++ ABI

The original `Minecraft.Client.rpx` binary was compiled with the proprietary Green Hills Software (GHS) compiler, whose C++ ABI differs from the Itanium ABI (GCC / standard Clang) in `vptr` placement, virtual base layouts, RTTI structures, and constructor/destructor calling conventions. Because system libraries and engine structures depend on this ABI, builds use the **RedHills** fork (Clang 19, `ghs-rtti-vbases` branch) paired with **LLVM 22** linking tools (`ld.lld`, `llvm-ar`, `llvm-nm`) and **WUT** headers/exports (`legacy-console-recon`).

Key compiler flags in `tools/rpx/build_redhills.py`:

```text
-target powerpc-eabi -mcpu=750 -O2 -ffunction-sections -fdata-sections
-fno-delete-null-pointer-checks -std=gnu++11 -fshort-wchar -fsigned-char
-frtti -fno-exceptions -fno-threadsafe-statics
-DCAFE=2 -DPLATFORM=CAFE -DESPRESSO -D__WIIU__ -D__WUT__
-DBOOST_SP_ENABLE_THREADS -DBOOST_SP_NO_SYNC -DBOOST_NO_EXCEPTIONS
```

RPX build stages:

1. C/C++ runtime compilation (`tools/redhills/build_runtime16.py`): `newlib 4.6.0` and `libstdc++` (GCC 16.1.0) with 2-byte `wchar_t`; `libstdc++` and `libm` are rebuilt with RedHills to eliminate condition-register (`CR`) patterns mishandled by Cemu's recompiler.
2. Static provider builds: `libpng 1.6.2` and a private `zlib 1.2.5` copy for NEX with symbols prefixed by `quazal_` (the game's own zlib calls resolve against system `zlib125.rpl`).
3. Two-pass `ld.lld` linking using `tools/redhills/cafe.ld`: `.syscall` and `.text` start at `0x02000000`, while `.rodata`/`.data`/`.bss` start at `0x10000000`. Pass 1 identifies imported symbols, `tools/rpx/imports.py` generates `.fimport_*`/`.dimport_*` stubs, and Pass 2 links `minecraft.elf`.
4. Binary verification with `tools/redhills/crscan.py` and conversion to `Minecraft.Client.rpx` (`tools/rpx/elf2rpx.py`).

### Thread Placement Across Espresso Cores

The `C4JThreadImpl` abstraction (`source/platform/wiiu/C4JThreadImpl.cpp`) configures a scheduler quantum of `OSSetThreadRunQuantum(..., 8000)` and pins threads to cores via `SetProcessor(0 | 1 | 2)`:

| Espresso Core | L2 Cache | Assigned Subsystems & Threads |
| :--- | :--- | :--- |
| **Core 1** | 2 MB | Main thread `s_mainThread` (`Main.cpp`): `Minecraft::run_middle()` loop, GX2 rendering, FUI/HUD, `ProcUI`, VPAD/WPAD input |
| **Core 0** | 512 KB | Integrated server (`CGameNetworkManager.cpp` → `serverThread`), background chunk saving (`McRegionChunkStorage`, `ClientChunkCache`), skin loading (`ConsoleUIController::m_skinThread`), biome preview generation, and progress screens |
| **Core 2** | 512 KB | Audio subsystem (`PlatformSoundEngineImpl::initAX` → `AXInitThread`, music stream openers `OpenStreamThreadProc`), background render updates (`GameRenderer::sRenderUpdateThread`), block updates (`ServerLevel::sBlockUpdateThread`), worldgen post-processing (`MinecraftServer::postProcessThread`), `CPlatformNetworkManagerNintendo` networking threads |

### Custom `dlmalloc` Allocator in MEM2

In the `__preinit_user` hook (`source/platform/wiiu/Main.cpp`), invoked by the Cafe OS loader before `main()`, the application claims the entire allocatable MEM2 system heap as a single arena block (`MEMGetAllocatableSizeForExpHeapEx(*mem2, 4)`), page-aligns the upper boundary `gHeapTop` to 4096 bytes, and redirects `MEMAllocFromDefaultHeap`, `MEMAllocFromDefaultHeapEx` (rounding to 64-byte cache lines when `alignment == 64`), `MEMFreeToDefaultHeap`, and `OSDynLoad_SetAllocator` to an embedded `dlmalloc` (`source/vendor/dlmalloc.cpp`, compiled as C). This eliminates fragmentation and system `ExpHeap` overhead under the engine's frequent small allocations.

## 3. GX2 Graphics Pipeline, MEM1 Budget, and AMD CAS

GX2 initialization (`source/platform/wiiu/Renderer.cpp`) allocates a `COMMAND_BUFFER_POOL_SIZE = 0x400000` (4 MB) command pool and three `0x200000` (2 MB each, triple-buffered via `mDynamicVertexBufferIndex % 3`) dynamic vertex buffers in MEM2, and configures shader registers:

```cpp
GX2SetShaderModeEx(GX2_SHADER_MODE_UNIFORM_REGISTER, 48, 64, 0, 0, 200, 192);
```

### MEM1 Budget and Buffer Aliasing Layout

`Renderer::MemoryInit()` claims all free `MEM_BASE_HEAP_MEM1` into `mMEM1Heap` and all `MEM_BASE_HEAP_FG` into `mBucketHeap`. Inside `Renderer::Initialise()`, allocation order is designed so 1080p CAS and DualScreen can never fail catastrophically on real hardware:

1. **Foreground Bucket (`mBucketHeap`)**: the double-buffered `mDRCScanBuffer` (854×480 `RGBA8`) is allocated first so the GamePad is guaranteed memory. Only then does the renderer check whether a 1080p `mTVScanBuffer` (1920×1080 `RGBA8`, `GX2_TV_RENDER_1080`) fits; if space is insufficient or the system TV scan mode is not `GX2_TV_SCAN_MODE_1080P`, it falls back cleanly to `GX2_TV_RENDER_720`.
2. **Persistent surfaces in MEM1**:
   - `mColourBuffer` — primary TV color buffer (`1280×720`, `TCS_R8_G8_B8_A8_UNORM`);
   - `mDepthBuffer` + `hiZPtr` — TV depth buffer (`1280×720`, `D_D24_S8_UNORM` + Hi-Z);
   - `mDRCColourBuffer` — primary DRC color buffer (`854×480`, `TCS_R8_G8_B8_A8_UNORM`).
3. **Reserved block `reservedSize = 0x1600000` (~22 MB) in MEM1**:
   - The start of the block (`alphaImage`) is **aliased** across three strictly sequential surfaces: the TV OIT transparency buffer (`mAlphaColourBuffer`, 1280×720 `R16G16B16A16_FLOAT`), the DRC OIT transparency buffer (`mDRCAlphaColourBuffer`, 854×480 `R16G16B16A16_FLOAT`), and the final TV output buffer (`mTVColourBuffer`, 1280×720 or 1920×1080 `RGBA8`).
   - Immediately following `sharedSize = max(mTVColourBuffer, mAlphaColourBuffer, mDRCAlphaColourBuffer)` with hardware alignment, **non-overlapping** DualScreen surfaces are placed:
     - `mDRCResolvedBuffer` (854×480 `RGBA8`) — final gamma-corrected DRC frame;
     - `mDRCDepthBuffer` (854×480 `D_D24_S8_UNORM`) — independent GamePad depth buffer;
     - `mDRCDepthBuffer.hiZPtr` — independent Hi-Z table for the GamePad.

Before enabling `mTVUpscale1080p`, `Renderer::Initialise()` analytically verifies that `mTVColourBuffer` (1920×1080) + `mDRCResolvedBuffer` + `mDRCDepthBuffer` + `drcHiZSize` fit completely inside `0x1600000` bytes.

```mermaid
flowchart TD
    P1["P1 Pass (TV World 1280x720)"] --> CB["MEM1: mColourBuffer + mDepthBuffer/HiZ"]
    P2["P2 Pass (DRC World 854x480, if SeparateGamePad)"] --> DCB["MEM1: mDRCColourBuffer + mDRCDepthBuffer/HiZ"]
    CB --> TVUI["TV Player UI + Fullscreen UI"]
    TVUI --> CAS{"mTVUpscale1080p == true?"}
    CAS -->|"Yes (1080p)"| GCAS["gPixelShaderGammaCAS (AMD CAS 0.38 + Gamma -> 1920x1080)"]
    CAS -->|"No (720p)"| G720["gPixelShaderGamma (720p)"]
    GCAS --> TVBUF["MEM1 Alias: mTVColourBuffer"]
    G720 --> TVBUF
    TVBUF --> TVSCAN["FG Bucket: GX2_SCAN_TARGET_TV"]

    DCB --> DRCUI["StartSeparateGamePadUI() -> Scaled P2 UI"]
    DRCUI --> GDR["GammaCorrect(true) -> mDRCResolvedBuffer"]
    GDR --> DRCSCAN["FG Bucket: GX2_SCAN_TARGET_DRC_FIRST"]

    CB -.->|"Mirror mode (1P): CopyFrameToDRC()"| DDOWN["Direct sampling 720p -> 854x480 (1.5x bilinear + Gamma)"]
    DDOWN -.-> DRCSCAN
```

### Fused `GammaCASShader` (720p → 1080p) and Direct DRC Sampling

In `Renderer::GammaCorrect(bool gamePad)`, when `mTVUpscale1080p == true`, the standard TV gamma-correction pass is replaced by the fused fragment shader **`gPixelShaderGammaCAS`** (`source/platform/wiiu/shaders/GammaCASShader.inc`, 230 words of GPU7 microcode, a single `vec4` uniform `cas_params` in register `0`, and `screen_texture` with bilinear sampler `mTVUpscaleSampler`).

The shader combines **quasi-linear AMD FidelityFX Contrast Adaptive Sharpening (CAS)** for 1280×720 → 1920×1080 upscaling with gamma correction in a **single pass** with zero intermediate buffers:

```cpp
// Renderer::GammaCorrect (source/platform/wiiu/Renderer.cpp)
const float casSharpness = 0.38f;
float casParams[4];
casParams[0] = 1.0f / (float)mScreenWidth[0];   // 1 / 1280
casParams[1] = 1.0f / (float)mScreenHeight[0];  // 1 / 720
casParams[2] = -1.0f / (8.0f - 3.0f * casSharpness);
casParams[3] = 0.5f * gammaVal;
GX2SetPixelUniformReg(0, 4, casParams);
```

`casSharpness = 0.38f` was tuned empirically: it improves sharpness on UI fonts and 16×16 pixel-art textures without introducing ringing halos along high-contrast block edges.

:::tip Respecting the Nyquist Limit When Copying to the GamePad
In standard (mirrored) mode with 1080p CAS active, `Renderer::CopyFrameToDRC()` does **not** sample the upscaled `mTVTexture` (1920×1080 → 854×480 would impose a `2.25x` downscale factor, exceeding the `2x` Nyquist limit for a bilinear filter and causing moiré and shimmer). Instead, `mGammaPixelShader` samples the original 720p `mColourTexture` directly (`1.5x` bilinear downscale + gamma), keeping the DRC image clean and stable.
:::

## 4. Dual-Screen Co-op Architecture (SeparateGamePad)

Independent dual-screen mode is controlled by `eGameSetting_SeparateGamePad` (`UIScene_SettingsListMenu.cpp`, checkbox ID `33`). In the December 7, 2026 build, this option is **enabled by default** for profiles where the user has not explicitly toggled it: in `GameSettings.cpp`, bit `17` (`0x20000`) records whether the setting was explicitly chosen, and bit `6` (`0x40`) sets the default enabled state for uninitialized profiles. Active status is evaluated every frame by `Minecraft::findSeparateGamePadPlayer()`:

- `gApp.GetSeparateGamePadEnabled()` is enabled;
- a local game session is active (`CGameNetworkManager::sInstance.IsLocalGame()`);
- the renderer successfully allocated the DRC buffers (`Renderer::CanRenderSeparateGamePad()` verifies `mForegroundAcquired && mDRCResolvedBuffer.surface.imagePtr != NULL`);
- exactly **2 local players** are in the game, both controllers are connected, and one of them is the Wii U GamePad (`g_pInput->IsPadDRCController(i)`).

Seamless Player 2 drop-in is supported even while GamePad Off-TV mode is active: `IsDrcPreventingSplitscreen()` no longer blocks P2 join when `SeparateGamePad` is enabled, and `ShowGamePadMirrorWhileJoining()` maintains mirrored output on the DRC during join until transitioning to independent 2P rendering.

### Independent Cameras, Viewports, and Render Loop

When `mSeparateGamePadPlayer >= 0` is active, `Minecraft::updatePlayerViewportAssignments()` assigns **both** players a full-screen viewport (`mViewport = 0`) instead of split-screen (`1`/`2` or `3`/`4`), eliminating split-screen FOV and aspect-ratio compression. In `GameRenderer::getFovAndAspect()`, the GamePad player receives the exact `854.0f / 480.0f` aspect ratio.

In the main `Minecraft::run_middle()` loop, rendering iterates across active local players:

1. For the TV player, the world renders into `mColourBuffer` / `mDepthBuffer` (1280×720).
2. For `gamePadPlayer`, `gRenderer->StartGamePadWorld()` switches render targets to `mDRCColourBuffer` and `mDRCDepthBuffer` (854×480 viewport), renders P2's world, and `gRenderer->StartFrame()` restores the TV context.
3. Next, `ConsoleUIController::renderScenes()` draws the TV player's FUI scenes and `EUIGroup_Fullscreen` into the TV buffer, calls `gRenderer->StartSeparateGamePadUI()` (running `GammaCorrect()` for TV, switching output to DRC, setting `mSeparateGamePadFrame = true`, and clearing DRC depth), and renders P2's HUD/menus into `mDRCColourBuffer`.
4. During `Renderer::Present()` when `mSeparateGamePadFrame == true`, `GammaCorrect(true)` resolves `mDRCColourBuffer` → `mDRCResolvedBuffer`, after which `mDRCResolvedBuffer` is copied to `GX2_SCAN_TARGET_DRC_FIRST` and `mTVColourBuffer` to `GX2_SCAN_TARGET_TV`.

### P2 Menu Scaling and VPAD Touch Coordinate Remapping

Because FUI scenes are authored in a logical `1280×720` space, inventory grids and small icons become hard to read at native scale on the physical 6.2-inch 854×480 screen. To preserve a single unified FUI coordinate system:

- `Renderer::StateSetScissorRect()` proportionally remaps scissor rectangles from `1280×720` to `854×480` whenever `mSeparateGamePadFrame && mScreen == 1`.
- `ConsoleUIController::GetGamePadSceneTransform(UIScene*, scale, pivotX, pivotY)` provides per-scene scaling factors and pivot points for GamePad player menus (`UIScene::render()` forwards them to `gFui->render`):

| P2 Scene Group (FUI) | Scale Factor (`scale`) | Pivot Point `(pivotX, pivotY)` |
| :--- | :--- | :--- |
| Inventory, horse inventory (`EUIScene_HorseInventoryMenu`), classic crafting table, furnace, dispenser, hopper, anvil, enchanting table, trading, single chest | `1.35` | `(640.0, 390.0)` |
| 2×2 / 3×3 crafting, creative menu | `1.20` | `(640.0, 400.0)` |
| Pause menu, settings, host/player options, sign, dialogs, teleport | `1.20` | `(640.0, 385.0)` |
| Settings lists, language select, help | `1.18` | `(640.0, 350.0)` |
| Large chest (`isLargeChest`), brewing stand, beacon | `1.14` | `(640.0, 445.0)` |

To ensure VPAD touch input hits scaled UI widgets accurately, `ConsoleUIController::TouchBoxHit()` and the touch handler apply the inverse transform `ConsoleUIController::TransformGamePadTouch()`:

```text
x' = floor((x - pivotX) / scale + pivotX + 0.5)
y' = floor((y - pivotY) / scale + pivotY + 0.5)
```

## 5. Core 2 Audio Subsystem: Miles, BinkA, and 2P Routing

The audio engine is reconstructed around **Miles Sound System** and the **Bink Audio decoder (`BinkADec_RIB_Main`)** running on top of the system **AX DSP** (`source/game/client/audio/PlatformSoundEngineImpl.cpp`, `SoundEngine.cpp`, `source/vendor/MilesMem.cpp`).

### Initialization and Threading Model

At startup, `PlatformSoundEngineImpl::init()`:

1. Registers the static `BinkADec` provider.
2. Spawns a one-shot `AXInitThread` pinned with **`SetProcessor(2)`** that calls `AXInit()` on Core 2 — guaranteeing that AX interrupts and its service thread execute on Core 2 without competing with the main render thread on Core 1.
3. Initializes `MIXInit()`, file I/O callbacks (`WiiUMilesFileSystem.cpp`), `AIL_startup()`, and opens the digital driver:

```cpp
pProvider = AIL_output_ax(3);
m_pDigitalDriver = AIL_open_generic_digital_driver(32000, 16, 128, 0, pProvider);
```

Driver parameters: **32 kHz** sample rate, **16-bit PCM**, **128 virtual voices**, sound bank `WiiU/Sound/Minecraft.msscmp` (event queue buffer `0x20000`, pool `0x40000`). Streaming `.binka` music tracks (`music/` and `cds/`) are opened asynchronously in `OpenStreamThreadProc`, also pinned to **Core 2** (`SetProcessor(2)`).

### Split 3D Audio for Two Players (TV vs. DRC)

Original Miles supports only a single global 3D listener (`AIL_set_listener_3D_position`). For DualScreen mode, the reconstruction introduces a dual-listener pipeline:

1. **Dual listeners**: in `SoundEngine::tick()`, when 2 valid players are present and `getSeparateGamePadPlayer()` is active, `m_tvListener` and `m_gamePadListener` indices are recorded.
2. **Event cloning**: in `SoundEngine::play()` and `SoundEngine::playUI()`, each world sound (or UI click) spawns paired instances with `info.routeToDRC = true` and `info.routeToDRC = false` (tracked via `instance->drcClone` on `SoundInstance`).
3. **Listener-local coordinate transform**: in `SoundEngine::UpdateSound()`, each instance translates and rotates the source position `(info->x, info->y, info->z)` into its target listener's local frame (TV or GamePad), while the global Miles listener stays pinned at the origin `(0, 0, 0)`:

```cpp
const float dx = info->x - listener.x;
const float dz = listener.z - info->z;
*x = dx * listener.forwardZ + dz * listener.forwardX;
*y = info->y - listener.y;
*z = dz * listener.forwardZ - dx * listener.forwardX;
```

4. **Miles mixer bus isolation**: in `MilesMem.cpp`, each sample receives `pSample->outputToDRC` and `pSample->separateOutputs` flags. When `separateOutputs == true`:
   - mixer matrix rows above `MERGE_DRC_DOWNMIX_ROW` (the DRC bus) are zeroed for TV samples, and TV rows are zeroed for DRC samples;
   - 3D DRC samples are downmixed from 5.1 to stereo L/R (`(pLevels[0] + pLevels[4] + pLevels[2] * 0.5) / 3`);
   - sends to the shared reverb bus are forced to zero (`fWet = ZERO`), because Miles's legacy effects bus is physically shared between TV and GamePad and would otherwise bleed across screens.
5. **Dual independent music streams**: `PlatformSoundEngineImpl::openStream()` opens two separate handles, `m_pStream` (TV) and `m_pStreamDRC` (DRC), enabling independent 3D positioning even for Jukebox music discs (`is3D = true`) relative to each player.

## 6. Save Subsystem and Distribution Formats

### `nn::save` Integration, World Layout, and Async DLC Preloading

In `meta/meta.xml`, the title declares a system quota of `account_save_size = 0x20000000` (**512 MB** per user profile, `common_save_size = 0`), while the engine (`CStorage.hpp` / `CStorage.cpp`) enforces an effective limit of `SAVE_DATA_QUOTA = 0x1E000000` (**480 MB**). At boot, `Main.cpp` initializes storage via:

```cpp
gStorage->Init(0, L10N::GetString(0xc0b26be6), "savegame.dat", 51000000,
               CConsoleMinecraftApp::DisplaySavingMessageWiiU, &gApp, "", &noSpaceForSaveQuota);
gStorage->SetMaxSaves(99);
```

The fourth argument (`51000000`) is a legacy parameter of the cross-platform `C4JStorage` interface and is ignored on Wii U — free-space calculations are computed strictly against `SAVE_DATA_QUOTA` (`0x1E000000`).

`CStorage` (`source/platform/wiiu/CStorage.cpp`) wraps `SAVEInit()` / `SAVEInitSaveDir(nn::act::GetSlotNo())` across **6 dedicated background threads** (`m_saveThreads[0..5]`: `Save`, `Load`, `GetSavesInfo`, `Delete`, `Rename`, `Copy`) and guarantees atomic commits via `SAVEFlushQuota()` / `SAVERollbackQuota()`:

- **Worlds**: each world consists of a pair of files — the primary binary save file and `<name>.ext` metadata holding a 256-byte (`0x100`) world title header plus a 64×64 PNG thumbnail (downsampled through a chain of 4 linear buffers `mThumbnailColourBuffer[0..3]` from 512×512 down to 64×64 in the Foreground Bucket). Up to **99 saves** are supported.
- **Profile settings**: stored in `options_<XUID>` files with a 2-byte version header (`m_profileVersion`) and migration support for older formats (`m_oldProfileVersionCallback`).
- **NAND quota accounting**: `CStorage::GetFileNANDSize()` rounds each file size up to real Wii U filesystem cluster sizes (8 KB for files under 40 KB, 64 KB up to 320 KB, and 512 KB for larger files).
- **Background DLC preloading**: when mounting packages in `CStorage::MountInstalledDLC_thread()`, a dedicated `m_dlcFsClient` asynchronously reads installed DLC payloads in `64 KB` chunks (`s_dlcReadChunk`, up to a `16 MB` preload buffer). When `CMinecraftApp::HandleDLC()` processes DLC, ready buffers are claimed via `TakePreloadedDLCFile()` without re-reading storage.

### Output Formats and Local Building from a Retail Copy (BYOA)

Prebuilt WUP/WUHB archives are not distributed on the website or mirrors. Bit-exact DualScreen `v688` packages (`.wuhb`, WUP Installer directory, or decrypted folder for Cemu) are assembled locally from your own retail *Minecraft: Wii U Edition* dump (Base + Update `v688`, EUR/USA/JPN):

- **Standalone `Minecraft Wii U Builder 1.5.3`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders)) or **[Parhelio Launcher 1.5.3](/infrastructure/parhelio-launcher/)**: automatically downloads the clean patch pack `byoa/minecraft-dualscreen-v688.ppack` (`8.95 MB` / `9,387,174 B`, SHA-256 `aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6`) from Parhelio mirrors, patches your own copy (directory, `.wua`, `.wuhb`, encrypted WUP with `keys.txt`/`otp.bin`, `.wud`/`.wux`), and writes the output to your SD card or chosen folder (since `1.5.2` it includes deterministic FST ordering and uncached cryptographic readback verification).
- **`.wuhb` output (`~1.41 GB`)**: self-contained Aroma CFW bundle for quick launching directly from SD card (`sd:/wiiu/apps/`) without installing to system storage.
- **WUP output (`sd:/install/Minecraft_WiiU/`, `~1.44 GB`)**: encrypted content files `00000000.app`–`0000000A.app` (`00000009.app` holds `Minecraft.Client.rpx` `8.95 MB` / `9,380,635` B), `.h3` hash trees, `title.tmd`, `title.tik`, `title.cert`. Installing WUP to NAND/USB delivers maximum world-load and `.binka` streaming throughput plus native `nn::save` quota handling under the title's own `Title ID`.
- **Standalone CLI `parhelio-minecraft-builder`**: published separately in release [`v688-byoa-1.0.0`](https://github.com/Nikita56792/minecraft-wiiu-dualscreen/releases/tag/v688-byoa-1.0.0) of `minecraft-wiiu-dualscreen` for headless CLI builds.

## 7. Known Limitations, Tradeoffs, and Verification

- **Decompilation parity status**: the reconstruction covers 100% of executable code (linking with zero original object files), while byte-for-byte matching of individual functions continues to be refined and tracked with `tools/measure/parity.py`.
- **Protection against Cemu recompiler bugs**: every build runs the static scanner `tools/redhills/crscan.py`, failing the build if any PowerPC instruction sequence known to be miscompiled by stock Cemu 2.6 is emitted.
- **2P DualScreen effects-bus tradeoff**: in split TV/DRC audio mode, Miles's global reverb bus is forced off (`fWet = ZERO`) to prevent acoustic crosstalk between players.
- **1080p CAS activation criteria**: `GammaCASShader` activates automatically only when the console outputs `GX2_TV_SCAN_MODE_1080P` and both MEM1 (`0x1600000`) and Foreground Bucket budget checks pass; at 720p/480p or under memory pressure, the renderer seamlessly falls back to native 720p output.
- **Online features**: Nintendo Network servers for Wii U shut down in April 2024; `nn::nex`/`nn::pia` modules are reconstructed for structural integrity and local play, but interoperability with Nintendo's original servers has not been verified.
- **Save backups**: despite using the native transactional `nn::save` layer (`SAVEFlushQuota`), backing up your save directory before running modified builds on physical hardware is strongly recommended.
