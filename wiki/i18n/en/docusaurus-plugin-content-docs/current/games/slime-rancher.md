---
id: slime-rancher
title: "Slime Rancher (Wii U): Full-AOT Unity 5.6, Core 2 SIMD, and WPVS"
sidebar_label: "Slime Rancher"
sidebar_position: 3
description: "Technical breakdown of porting Slime Rancher v1.2.2 to Wii U (v46 NoLog): 100% Full-AOT (50,736 methods), Paired Singles SIMD RPL, static batching, WPVS, 4,184 GX2 shaders, GCADPCM, and console boot fixes."
---

# Slime Rancher (Wii U): Full-AOT Unity 5.6, Core 2 SIMD, and WPVS

The Nintendo Wii U port of **Slime Rancher v1.2.2** (**v46 NoLog** release) brings a commercial 3D title from the PC **Unity 2017.1.3f1** branch onto the console **Unity 5.6.5p4 (`cafe_master_WiiU`)** runtime. Sustaining `28–30 FPS` on stock Wii U hardware (`1.24 GHz` in-order Espresso, `550 MHz` Latte, `849 MB` usable MEM2) required 100% Full-AOT compilation of all `50,736` methods in `Assembly-CSharp.dll` (`54,343` methods across 4 game DLLs), offloading hot math to a native Paired Singles SIMD plugin on Core 2, offline reconstruction of world geometry/PVS/shaders, and moving 100% of audio decoding onto the hardware 120 MHz AX DSP.

## 1. Build Specification and Hardware Envelope

| Parameter | Value (v46 NoLog) |
|---|---|
| **Title ID / Product Code** | `0005000021000002` / `WUP-P-SLIM` |
| **Source / Target Platform** | Slime Rancher `v1.2.2` (`Unity 2017.1.3f1`) → `Unity 5.6.5p4` Wii U (`targetPlatform = 36`) |
| **Release Profile** | **v46 NoLog** (real Wii U startup fixes: `0/0 = NaN` boot hang fix in `CompanyLogoScene::Update()` State 5 and 3 VSync-paced frames in `StandaloneStart` restoring the loading-screen logo; plus `Safe2ndSaveRAM`, `FastAnimAsyncLoad`, `OnscreenTV-CAS`, `DrcMapLive+ZoomFix`, `StdBootSound`, no SD logs or `seed_save`), Region Free (`FFFFFFFF`), `drc_use = 1` |
| **Output WUP Package (BYOA)** | `917.9 MiB` (`962,473,700` B, archive `SlimeRancher_WiiU_NoLog-WUP.zip`, SHA-256 `689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94`), `22` `.app` files (largest chunk `00000015.app` = `875.5 MB` / `918,028,288` B), `30` files in WUP directory (`57` content files in FST) — built locally from your PC `v1.2.2` copy via **Slime Rancher Wii U Builder 1.5.3** / **Parhelio Launcher 1.5.3** |
| **Executable Code (`title/code/`)** | `Unity-master.rpx` (`21 MB`) + **12** Mono AOT `.rpl` + **1** native `slime_wiiu.rpl` (`14.2 KB` / `14,554` B) |
| **Boot Audio (`meta/`)** | Standard `meta/bootSound.btsnd` (`2.91 MB`, `StdBootSound` since v45) |
| **Code Reservation (`cos.xml`)** | `max_codesize = 0x09400000` (`148 MB`), total usable MEM2 budget ~`849 MB` |
| **Video Output & Frame Rate** | `30 FPS` (`vSyncCount = 2`), TV `1280×720` (DRS `720p → 648p → 576p` + `OnscreenTV-CAS`), DRC `854×480` |
| **Port Repository** | [Nikita56792/slime-rancher-wiiu-port](https://github.com/Nikita56792/slime-rancher-wiiu-port) (wrapper, `slime_wiiu.c` SIMD RPL, and pipeline without game code or assets) |
| **Wii U Gameplay** | [Watch on YouTube](https://www.youtube.com/watch?v=jZNtVjceTlU) |

### Core Allocation and `Unity-master.rpx` Constraints

| Wii U Subsystem | Specifications & Role in the Port |
|---|---|
| **Core 0** (`512 KB` L2) | Cafe OS system services, `UnityGfxDeviceWorker` (GX2); in debug builds, `SlimeLogWriter` (priority `28`) |
| **Core 1** (`2 MB` L2) | Unity main thread, Mono Full-AOT, single-threaded PhysX 3.3, culling, uGUI |
| **Core 2** (`512 KB` L2) | `AxTunnel` (priority `1`), minimal FMOD mixer (`GCADPCM`), native `SlimeSpatialC2` worker (priority `20`) |
| **AMD Latte GPU** (`550 MHz`) | `320` VLIW5 ALUs, `16` TMUs, `8` ROPs; bottlenecks are TMU samples, fillrate/overdraw, and draw call count (target `<= 280–350`/frame) |
| **MEM1 eDRAM / MEM2 DDR3** | `32 MB` ultra-fast eDRAM for framebuffers and active RT; `1 GB` shared MEM2 (`12.8 GB/s`), ~`849 MB` available to the game |
| **AX DSP** (`120 MHz`) | Hardware **GCADPCM** decoding (`3.5×` compression), reducing CPU audio decode overhead to nearly `0%` |

The `Unity-master.rpx` binary imposes hard platform limits: there are no `graphicsJobs`, no `Graphics.DrawMeshInstanced`, no custom GX2 Display Lists from C#, no multi-threaded PhysX, and no `gl_FrontFacing` in pixel shaders; `Cursor.lockState` is stubbed to `None`, `Display.RelativeMouseAt` always returns zero, and `System.IO.File.Copy` / `File.Move` on `/$SAVE` fail with Win32 error `50`.

### Why Only WUP Installation Works (Why `.wuhb` Is Impossible)

Unlike single-module WUT homebrew apps, a console Unity title consists of the main `Unity-master.rpx` (`22,054,988` bytes) plus **13** companion dynamic `.rpl` libraries in `/vol/code/`:

| Module in `title/code/` | Size | Purpose |
|---|---|---|
| `Unity-master.rpx` | `21 MB` | Unity 5.6.5p4 Wii U engine core (GX2, PhysX `SqAABBTree`, FMOD, Cafe OS) |
| `Assembly-CSharp_dll.rpl` | `4.8 MB` | Full-AOT code for core Slime Rancher gameplay and `SlimeWiiUHelper` |
| `UnityEngine_dll.rpl` / `mscorlib_dll.rpl` | `2.6 MB` / `2.2 MB` | Core Unity libraries and BCL (with `4096` IMT/RGCTX trampolines) |
| `System_Xml_dll.rpl` / `System_dll.rpl` / `System_Core_dll.rpl` | `1.0 MB` / `971 KB` / `392 KB` | Standard .NET assemblies, MVID-restamped |
| `UnityEngine_Networking_dll.rpl` / `UnityEngine_UI_dll.rpl` | `747 KB` / `580 KB` | Networking and uGUI subsystems |
| `Assembly-CSharp-firstpass_dll.rpl` / `Mono_Security_dll.rpl` | `331 KB` / `294 KB` | Auxiliary game assemblies and Mono security |
| `Logger_dll.rpl` / `Assembly-UnityScript_dll.rpl` | `5.1 KB` / `4.4 KB` | Supporting game assemblies |
| `slime_wiiu.rpl` (`slime_wiiu_nolog.rpl`) | `14.2 KB` (`14,554` B, NoLog) | Native C/PPC plugin with Core 2 SIMD and `WiiU_RubberBoneStep4` (39 exports) |

`OSDynLoad` resolves all 13 `.rpl` modules from `/vol/code/` of an installed title under a `cos.xml` reservation of `max_codesize = 0x09400000` (`148 MB`), while saves depend on the quota-managed `/$SAVE` partition (`SaveCommand.FlushQuota()`). Aroma's `.wuhb` format supports neither multi-module `/vol/code/` loading with a 148 MB `max_codesize` nor native `/$SAVE`, so **Slime Rancher Wii U Builder 1.5.3** / **[Parhelio Launcher 1.5.3](/infrastructure/parhelio-launcher/)** builds your PC `v1.2.2` copy strictly into a universal WUP package (`console_id = 0`, encrypted with the retail Wii U Common Key, with independent uncached AES-CBC + TMD + H0–H3 + FST readback verification and macOS `._*` cleanup; prebuilt game archives are not distributed on the website).

```mermaid
flowchart LR
    PC["PC Slime Rancher v1.2.2 (Unity 2017.1)"] --> IL["RewriteSlimeWiiU.cs (API IL rewrite + devirtualization)"]
    PC --> AST["convert_slime_assets.py + merge_static_meshes.py + optimize_level3_world.py"]
    PC --> SHD["extract_slime_shaders.py + compile_slime_wiiu_shaders.py"]
    PC --> AUD["convert_slime_audio.py + gcadpcm_enc.c"]
    IL --> AOT["mono-cross89 Full-AOT -> 12 .rpl (50,736 methods)"]
    CPLUG["slime_wiiu.c (-Wa,-m750cl, -DWIIU_NO_LOG)"] --> RPL["slime_wiiu_nolog.rpl (39 exports)"]
    AST --> WUP["WUP Package 0005000021000002 (917.9 MB, 22 .app)"]
    SHD --> WUP
    AUD --> WUP
    AOT --> WUP
    RPL --> WUP
    RPX["Unity-master.rpx (SqAABBTree + AX DRC nop)"] --> WUP
```

## 2. Unity 2017.1 → 5.6.5p4 Migration and 100% Full-AOT Compilation

### IL Rewriting and API Compatibility

`tools/slime-compat/RewriteSlimeWiiU.cs` (built on `Mono.Cecil`) adapts the Unity 2017.1.3f1 managed assemblies to the Unity 5.6.5p4 runtime ABI:

- Replaces missing APIs: `System.IO.InvalidDataException → IOException`, `Environment.ProcessorCount → SystemInfo.processorCount`, a no-op `UnityEngine.ScreenCapture` stub, and a local `UnityEngine.Analytics` stub (`UnsupportedPlatform = 7`);
- Strips PC-only dependencies (`System.Web.Services`/`MantisConnect`, Steam, Discord, GifRecorder, InControlNative, XInput) and replaces `UnityInputDeviceManager` with `WiiUInControlDevice` (simultaneous GamePad and Pro Controller support on channels `0..1`, software `vp_Utility.LockCursor`);
- Replaces the slow Regex localization parser with a single-pass `O(N)` `WiiUFastLocalization` (~100× faster on PowerPC, saving `3–4 s` at boot) and swaps `iTween` for a zero-GC `WiiUFastTween` with a `< 0.002` micro-oscillation cutoff (stopping per-frame PhysX collider rebuilds on crops);
- **Retail Wii U boot fixes (v46):** eliminates the intermittent infinite boot hang after the Monomi Park logo (`splashFadeInWaitTime = 0.0f` causing `0/0 = NaN` in `CompanyLogoScene::Update()` State 5 when `Time.deltaTime == 0`) and restores the missing "Slime Rancher" logo on the loading screen by waiting 3 VSync-paced frames in `StandaloneStart` before starting synchronous `MainMenu` load;
- Enforces a strict invariant on the injected `SlimeWiiUHelper.cs`: zero `try`/`catch`/`finally`/`foreach`/`using`/`lock` blocks and zero direct cross-class calls (communicating solely via `Type.GetType` + `AddComponent` + `SendMessage`), because the type cloner and Mono AOT v67 on PowerPC corrupt exception handler tables.

### 100% Full-AOT, Trampolines, and the `NoLog` Build

JIT compilation is disabled on Wii U. `tools/build_slime_aot.py` compiles the game DLLs through `mono-cross89` (Docker image `subnautica-mono-debug`) into the PowerPC GHS ABI with **50,736 of 50,736 methods in `Assembly-CSharp.dll` (100%)** (`54,343` methods total across the 4 compiled game DLLs), and restamps MVIDs, versions, and metadata tokens on the 8 donor BCL/Unity `.rpl` modules. To eliminate Full-AOT IMT trampoline exhaustion, `mscorlib_dll.rpl` tables are expanded to **`4096` specific / `4096` rgctx / `4096` imt**, and `RewriteSlimeWiiU.cs` runs an automatic `DevirtualizeGenericVirtualCalls` pass.

RPX binaries are strictly separated (`tools/patch_slime_rpx.py`): retail console packages ship only `Unity-master.rpx` with the stock PhysX `SqAABBTree` BVH (`O(log N)`), whereas `Unity-master-cemu.rpx` built with `--cemu-bucket-pruner` (a workaround for a Cemu 2.6 recompiler bug that runs 10× slower on real Espresso hardware with `26,050` colliders) is reserved strictly for emulator testing. In the **v46 NoLog** release build, `slime_wiiu.c` is compiled with `-DWIIU_NO_LOG`: all `FS*`/`OSReport` imports and the `/vol/external01/slime_wiiu.log` writer thread are stripped from `slime_wiiu_nolog.rpl` (`14.2 KB` / `14,554` B) while preserving all `39` exports.

## 3. Native C/PPC Plugin `slime_wiiu.rpl` on Core 2

`tools/native-plugins/slime_wiiu.c` compiles with `-Wa,-m750cl` to emit **Espresso Paired Singles** SIMD instructions (2× `float32` per cycle), offloading two heavy workloads from Core 1:

1. **512-Actor Spatial Culling on Core 2 (`SlimeSpatialC2`)**: Pinned to `OS_THREAD_ATTRIB_AFFINITY_CPU2` at priority `20` (strictly below system `AxTunnel` at priority `1`). Positions and radii cross from Core 1 in a single P/Invoke via pinned `GCHandle` arrays (`WiiU_SpatialSetBulk` + `WiiU_SpatialPollAll`) into double-buffered 32-byte-aligned SoA buffers (`SpatialInBuf` / `SpatialOutBuf`). At `10 Hz`, the worker classifies up to `512` slimes, largos, hens, and props into `SP_MASK_IN_FRONT`, `SP_MASK_ANIM_ACT` (`16 m` slimes / `20 m` largos), `SP_MASK_NEAR_PHYS` (`18 m`), and `SP_MASK_FAR_CULL` (`35 m`), sleeping `Animator` and `RubberBoneEffect` without disabling physics or AI.
2. **Spring-Bone Physics (`WiiU_RubberBoneStep4`)**: Updates 4 slime bones in a single P/Invoke, eliminating ~`56` cross-module Mono PLT calls per slime. `XY` integration and matrix math use `psq_l` / `ps_madds0` / `ps_muls0`, while max-displacement clamping uses hardware `frsqrte` plus two Newton–Raphson iterations (`ppc_rsqrtf`, full `fp32` precision with zero `libm` calls).

```c
/* Hot kernel spatial_compute_pairs_ps (tools/native-plugins/slime_wiiu.c):
 * 2 actors per iteration on Core 2; the "b" constraint forbids r0 (prevents DSI). */
__asm__ __volatile__(
    "dcbt    %[pf], %[px]\n\t"          /* prefetch 32-byte cache lines (+64 B) */
    "psq_l   6,  0(%[px]), 0, 0\n\t"    /* fr6 = (px[i], px[i+1]) */
    "psq_l   7,  0(%[py]), 0, 0\n\t"    /* fr7 = (py[i], py[i+1]) */
    "psq_l   8,  0(%[pz]), 0, 0\n\t"    /* fr8 = (pz[i], pz[i+1]) */
    "ps_sub  6, 6, 0\n\t"               /* dx */
    "ps_sub  7, 7, 1\n\t"               /* dy */
    "ps_sub  8, 8, 2\n\t"               /* dz */
    "ps_mul  9, 6, 6\n\t"               /* dx*dx */
    "ps_madd 9, 7, 7, 9\n\t"            /* + dy*dy */
    "ps_madd 9, 8, 8, 9\n\t"            /* distSq */
    "ps_mul  10, 6, 3\n\t"              /* dx*fwd_x */
    "ps_madd 10, 7, 4, 10\n\t"          /* + dy*fwd_y */
    "ps_madd 10, 8, 5, 10\n\t"          /* dotFwd */
    "psq_st  9,  0(%[d2]), 0, 0\n\t"
    "psq_st  10, 0(%[dt]), 0, 0\n\t"
    /* ... */
);
```

In debug builds, the same `.rpl` provides a hardware profiler powered by `OSGetSystemTime()` (~`5 ns`, zero C# allocations) backed by a `32 KB` ring buffer (flushed to SD every `2 s` by `SlimeLogWriter` on Core 0 without blocking Core 1), breaking each frame into sub-phases:

| Label | Measured Frame Phase |
|---|---|
| `F` | `FixedUpdate` and PhysX 3.3 simulation step |
| `U1` | `Update`, coroutines, `Animator`, particle startup |
| `U2l` / `U2c` | `LateUpdate` before `Canvas.willRenderCanvases` (`U2l`) and uGUI rebuild / GPU `BeginFrame` wait (`U2c`) |
| `Rc` / `Rd` | `FPSCamera` CPU culling (`Rc`) and GX2 command submission / CPU skinning (`Rd`) |
| `Rcas` / `Rw` | `WiiUAMDCAS` pass (`Rcas`) and secondary `WeaponCamera` / `HeldCamera` passes (`Rw`) |
| `W` | Vertical sync wait (`VSync`) and buffer swap |

In the **v46 NoLog** release build, SD logging and all `FS*`/`OSReport` imports are compiled out via `-DWIIU_NO_LOG`, while `g_ema_work_ms` timers remain active to drive dynamic resolution scaling and adaptive physics stepping.

## 4. Geometry, Occlusion, and GX2 Pipeline Optimizations

### Offline Batching, Float16 VBOs, and Dual-Volume WPVS v2

`merge_static_meshes.py`, `optimize_level3_world.py`, and `convert_slime_assets.py` rebuild static world assets before packaging:

| Transformation | Original State | Port Result | Measured Impact |
|---|---|---|---|
| Static batching of `level3` (`worldGenerated`) | `26,280` submeshes | `2,988` batches | `-23,292` draw calls (+ v44 solid-LOD0 fix for Ancient Ruins, Glass Desert, and Vaults) |
| Static batching of `MainMenu` & prefabs | `342` draws (`MainMenu`), `34` (`patchOcaoca04`) | `63` draws (`-81.6%`), `6` (`patchOcaoca04`) | Plus `147` shadow-only `castShadows == 3` renderers disabled |
| Step 7 Dead-Object Pruning | `106,570` orphaned nodes | Removed (`0`) | Lower RAM footprint and faster `level3` load times |
| VBO Compression + Tom Forsyth | `Float32`, unsorted indices | `Float16` (4 B aligned) + `32`-vertex cache | Applied to `level3` and `779` meshes (`sharedassets2`/`3`), reducing MEM2 traffic |
| `PlayerSettings.gpuSkinning` | `True` (GX2 StreamOut) | `False` (CPU skinning) | `BeginRP/f` `-27%` (`22 → 16`), `Barriers/f` `-28.6%` (`21 → 15`) |
| **Dual-Volume WPVS v2** (`wiiu_pvs.bin`, `4,527.6 KB`) | None | `12,742` cells, `2,757 / 2,757` batches | Culls **`31.5%`** of batches in ~`0.001 ms` (Vol 0 `80×14×81`, Vol 1 `19×11×49`) |

Non-colliding decorative objects are assigned spherical `Camera.layerCullDistances`: `L11` flowers (`30 m`), `L15` actors (`58 m`), `L24` grass (`26 m`), `L25` props/canopies (`60 m`), and `L29` AirNet (`45 m`). Convex props are converted from `MeshCollider` to `SphereCollider`/`BoxCollider`, while non-convex terrain and cliffs remain untouched. Texture mipmaps scale RGB and Alpha independently (`_resize_rgba_straight`), eliminating color bleed on textures packing smoothness maps in alpha (`objWoodKit01`).

### GX2 Shaders (3,169 PS + 1,015 VS) and Single-RT Luma AMD CAS (`OnscreenTV-CAS`)

`extract_slime_shaders.py` + `compile_slime_wiiu_shaders.py` translate DX11 shaders into binary GX2 CAFE blobs (`platform = 17`): **3,169** pixel shaders and **1,015** vertex shaders (**4,184** shaders total, `11,378` R600 stages with `0` compile errors), plus a `704`-byte `Hidden/WiiU/AMDCASUpscale` pixel shader:

- **Eliminating Infinite Loops**: Unrolled all ShaderForge `while(true)` loops (`47 PS + 19 VS`); converted 4–8-octave fBM with `uint` division into unrolled 2-octave `float` math.
- **Removing `GrabPass`**: Every `GrabPass` flushes MEM1 eDRAM out to MEM2. Replaced `Vac Cone (Refract) → SR/FX/Vac Cone`, `Dialogue ScreenBlur → UI/Unlit/Transparent`, and neutralized `SR/FX/Glitch`.
- **Restoring Early-Z / Hi-Z (`KILL_ENABLE = 0`)**: On TeraScale 2, `discard` disables Hi-Z for the entire material. Stripped dead `discard` instructions from `SR/Actor/Recolor x8` (`1,117` structures), and replaced `discard` with `alpha = 0.0` in `ZWrite Off` shaders (`Vac Cone`, `Tornado Low`).
- **Cutting TEX Fetches**: In `SR/Paintlight/Triplanar Topper` (`30/30` variants), removed `3` dead `_TopperDetailTex` lookups and added early branches plus smooth distance fades (`25–42 m` for `_Depth`, `55–65 m` for `SandSea`)—cutting `25–31` TEX fetches down to `5–12`. In projector decals (`SR/Slime/Splat`), degenerate zero tangents are reconstructed and sampling switches to mip-less `textureLod(..., 0.0)`.
- **Single-RT MEM1 Luma-Only 5-Tap AMD CAS (`OnscreenTV-CAS`, since v45)**: Three DRS tiers with a hard `576p` floor—`Tier 0` `1280×720` (`0 MB` RT, 0 CAS passes) → `Tier 1` `1152×648` (CAS `0.70`) → `Tier 2` `1024×576` (CAS `0.78`). Uses a single recycled MEM1 RT (`4.5–5.7 MB` at `576p`/`648p`, saving up to `10.7 MB` of MEM1 over double buffering) with hysteresis (`workMs > 26.5 ms` steps down in `0.15–0.35 s`; `< 19.5 ms` steps up after `5.0 s`). Since v45, CAS presentation runs through a dedicated `WiiUCasPresentBlit` / `WiiUCasPresentCam` pair targeting the TV display exclusively (`OnscreenTV-CAS`), preventing any CAS buffer bleed onto the GamePad. In `MainMenu` and full-screen menus, the RT is released.

## 5. Hardware GCADPCM Audio and the `Unity-master.rpx` Patch

Using the custom `tools/gcadpcm_enc.c` encoder and `tools/convert_slime_audio.py`, **583 of 583** `AudioClip` assets are transcoded to hardware **GCADPCM** inside FSB5 (`mode = 6`, `chunk = 7`, `m_CompressionFormat = 8` → `FMOD_HARDWARE` on the `120 MHz` AX DSP): **536** `DecompressOnLoad` clips (`46.71 MB`) and **47** `Streaming` clips (`430.95 MB`). Starting in v44, audio memory follows a three-tier layout:

1. **97 boot-preload clips** (`2.90 MB`) — loaded at startup (UI, core vacpack, and ranch cues);
2. **439 deferred world SFX** — streamed in hitch-free batches via `PumpDeferredAudioClips(16)` after entering the world;
3. **47 `Streaming` tracks** (`430.95 MB`) — music and long ambiences streamed from disk and decoded in hardware on the AX DSP.

Voice limits are capped at `32` real / `128` virtual, `SECTR_AudioSystem` pools are capped at `MaxInstances <= 48` and `LowpassInstances <= 4`, and audio occlusion plus `LogWarning` spam are stripped out.

Because `AudioSourceOutput.SetMainAudioOutput(TV | GamePad)` only affects the `FMOD_SOFTWARE` mixer, hardware AX DSP voices inside `FMOD::ChannelWiiU::updateMix` (`0x0465cb70`) defaulted to `mControllerSpeaker = 0` and skipped GamePad output via `beq 0x0465d2b4`. A single-instruction patch in `tools/patch_slime_rpx.py` enables simultaneous hardware mixing to both TV and GamePad:

```text
0x0465D2AC: 41820008 (beq +8)  ->  60000000 (nop)
```

## 6. GamePad Touch Map, 849 MB RAM Budget, FastAnimAsyncLoad, and `/$SAVE`

### Interactive `MapUI` on the GamePad Screen (`DrcMapLive+ZoomFix`, since v45)

With the DRC buffer active (`IsDRCBufferDisabled = 0`), the world map runs on the GamePad independently from the TV:

- `MapUI` is isolated on layer `30` (preserving the hardware stencil `Mask` required by the 4 `SR/UI/Map*` shaders—unlike other menus where `Mask` is swapped for `RectMask2D`, and `AchievementsUI` where 57 nested masks are replaced with direct `Image.Type.Filled`) and switched to `ScreenSpaceCamera` on `_drcMapCam`.
- Since v45, map rendering targets a native **`RenderTexture(854, 480, 24, ARGB32)`** (`-0.4 MB` MEM1 vs. the previous `1024×576` RT) with a three-tier adaptive cadence: **`7.5 Hz`** idle, **`15 Hz`** on touch (plus `0.60 s` coasting), and **`30 Hz`** while holding zoom or pan controls, before blitting to Display 1 (`_drcPresentCam`, `CameraClearFlags.Nothing`, `0.05 ms` GPU).
- `_drcMapCam.targetTexture = _drcMapRt` now stays permanently bound, with rendering gated via `_drcMapCam.enabled` in `LateUpdate()`. Zoom and pan buttons (`+`/`-`/`N`/`S`/`E`/`W`) perform dual-space hit-testing (`854×480` and `1280×720`), while `InControl.MouseBindingSource.GetValue/ButtonIsPressed` is suppressed whenever `_drcMapActive == true`—completely isolating map taps from vacpack firing and camera rotation on TV.
- Full-screen menus (`AchievementsUI`, `PediaUI`) still capture a single frozen frame into `RenderTexture(1024, 576)` on `WiiUFrozenBgCanvas` (`sortingOrder = -10`) before disabling the 3D camera, and release the RT immediately upon closing.
- `SRStandaloneInputModule.ProcessMouseEvent` is skipped whenever there is no active touch (`ShouldProcessMouse`), eliminating a 93-graphic per-frame `RaycastAll`, and `WiiUInputFieldGate` prevents accidental SWKBD keyboard popups when hovering over an `InputField`.

```mermaid
flowchart TD
    T["GamePad Touch Input (VPAD)"] --> M{"_drcMapActive == true?"}
    M -- "Yes" --> B["Suppress InControl.MouseBindingSource + dual-space hit-test 854x480 / 1280x720"]
    B --> R["Render MapUI (Layer 30, Stencil Mask) to RT 854x480 (30 Hz zoom / 15 Hz touch / 7.5 Hz idle)"]
    R --> D["_drcPresentCam (Display 1, 0.05 ms GPU) -> GamePad Screen 854x480"]
    M -- "No" --> TV["TV Mirror (DisplayIndex.TV) + Standard Controller Input"]
```

### Memory (849 MB), Zero-GC, FastAnimAsyncLoad, Proxy-Vista, and `/$SAVE`

On a retail Wii U, usable MEM2 totals ~`849 MB` (`Alloc ≈ 542–554 MB`, `Rsv ≈ 561–573 MB`, `GC ≈ 20–25 MB`, `max_codesize = 148 MB`, keeping `Rsv + GC + max_codesize <= 825 MB`). To prevent OOM crashes and micro-stutters, the port implements:

- **Zero-GC & `Safe2ndSaveRAM` (since v45)**: Allocation rate on a heavy Day 87–91 save dropped from `+410..680 KB/s` to **`+123 KB/s`** (eliminating Mono 2.6 `enum` boxing, replacing LINQ and `Dictionary.Values/Keys` with struct enumerators and pooled lists, early-exiting on `relativeVelocity.sqrMagnitude` before allocating `Collision.contacts`, and adding pause guards). Since v45, **Boehm slab pre-expansion was removed (`Safe2ndSaveRAM`)** to preserve MEM2 headroom when loading a second save in a row; `GC.Collect()` runs only on pause or before saving (emergency threshold `180 MB`). `SavedGame.PushActorData` preserves 100% of ranch actors, everything within `70 m` of any `LandPlot` and `120 m` of the player, toys, Gordos, and Gold Slimes, while pruning distant wild mobs (respawned on biome re-entry).
- **One-Shot Pre-Registration Instead of `FindObjectsOfType`**: World `Canvas` (`262`), `ParticleSystem` (`1,022`), and `PointLight` (`426`) objects are registered once on load via `Resources.FindObjectsOfTypeAll<T>()` (filtered by `scene.buildIndex == 3`) plus spawn hooks—eliminating `116–162 ms` stutter spikes.
- **4-Stage `FastAnimAsyncLoad` (since v45) & `FastSyncLoadMainMenu` (since v43)**: The older 3-stage synchronous `FastSyncLoad` is replaced by a **4-stage `FastAnimAsyncLoad`** keeping the animated `LoadingUI` and AX DSP music running smoothly (when `Alloc < 380 MB`, `Resources.UnloadUnusedAssets()` is skipped to retain the `128.7 MB` `sharedassets2.assets` in RAM). Returning to the title screen is accelerated via `FastSyncLoadMainMenu` (v43).
- **Reliable Boot & Loading-Screen Title (v46)**: Fixes the intermittent infinite boot hang after the Monomi Park logo (`splashFadeInWaitTime = 0.0f` causing `0/0 = NaN` in `CompanyLogoScene::Update()` State 5 when `Time.deltaTime == 0`), and waits 3 VSync-paced frames in `StandaloneStart` before synchronous `MainMenu` load so the "Slime Rancher" logo renders reliably on the loading screen.
- **Proxy-Vista (since v42) & HUD Canvas Layout**: `RegionLoader` keeps a tight active window (`LoadSize = (100, 115, 100)`, `WakeSize = (30, 42, 30)`, `UnloadBuffer = 0.25`) while `farClipPlane` extends to `260–440 m` (`>= 440 m` in the Glass Desert), drawing all **114** official 1-draw-call `Region *_Proxy` meshes out to the horizon with zero `U1`/`Rd` CPU increase. The HUD uses exactly **3** sub-Canvases (`Ammo Slots`, `MailIcon`, and the energy/health `StatusBar`), plus one dedicated sub-Canvas for `InputField` in `NewGameUI` (10 sub-Canvases in v41 had doubled `U2c` from `3.6` to `7.3 ms`).
- **Reliable `/$SAVE` I/O**: All `File.Copy` / `File.Move` calls route through streaming copies (`WiiUFileOps`), directory creation uses `WiiUIO.SafeCreateDirectory`, and every write, delete, or settings save concludes with an unconditional `SaveCommand.FlushQuota(FSRetFlag.All)`.

## 7. Engineering Trade-Offs, Time-Slicing, and FPS Progression

Holding **`28–30 FPS`** on stock Wii U hardware in v46 relies on deliberate graphics pipeline constraints and update-rate scheduling for secondary systems.

### Locked v46 Quality Profile

```text
TV Display:         1280x720 (DRS 1024x576 -> 1152x648 -> 1280x720 + OnscreenTV-CAS)
GamePad DRC:        854x480 (DisplayIndex.TV by default; DisplayIndex.GamePad for MapUI)
Frame Cap:          QualitySettings.vSyncCount = 2, Application.targetFrameRate = 30
Physics:            30..40 Hz adaptive (30 Hz floor), Time.maximumDeltaTime = 0.035f
Render & Textures:  masterTextureLimit = 0 (locked), pixelLightCount = 0 (locked), antiAliasing = 0,
                    anisotropicFiltering = Disable, blendWeights = TwoBones, lodBias = 0.72f,
                    Shader.globalMaximumLOD = 400, Shadows = NONE, Water = LOW, AO/Bloom = false
Skinning:           PlayerSettings.gpuSkinning = False (CPU skinning -> 0 GX2 StreamOut stalls)
Audio:              583/583 GCADPCM (97 preload + 439 deferred + 47 streaming, 120 MHz AX DSP), 32 real / 128 virtual
Memory & RPX:       cos.xml max_codesize = 0x09400000 (148 MB), SqAABBTree BVH + DRC ON
```

Real-time shadows (`Shadows = NONE`), `SSAOPro`, `Bloom` / `SENaturalBloomAndDirtyLens`, `CameraMotionBlur`, `Antialiasing`, `StylizedFog`, `EnableCameraDepthInForward`, `allowMSAA`, and `allowHDR` are all disabled—avoiding extra depth pre-passes and `32 MB` MEM1 eDRAM overflow. Console-irrelevant tabs (`Video`, `Keyboard`, `GIF`, `Overscan`, `Screenshot`, `Bug Report`) are hidden in `OptionsUI` and `PauseMenu`.

### Subsystem Time-Slicing Schedule

| System / Method | Stock Rate | Wii U Rate (v46) | Responsiveness Invariant |
|---|---|---|---|
| World Physics (`Time.fixedDeltaTime`) | `50 Hz` (`0.02 s`) | **`30–40 Hz`** adaptive (`maxDt = 0.035 s`) | `30 Hz` floor in-world (prevents jump breakage; `20 Hz` only in `MainMenu`) |
| `SlimeSpatialC2` (Core 2 SIMD) | — | **`10 Hz`** (every 3rd frame) | Asynchronous on Core 2, zero Core 1 stalls |
| `UpdatePvs` (WPVS v2) | — | **`7.5 Hz`** (every 4th frame) | Immediate recompute on cell transition |
| World Cullers (Canvas / PS / Light / Props) | — | **`3.75 Hz`** (every 8th frame) | `22/24 m` hysteresis; `TreasurePod` excluded from sleeping |
| `SlimeSubbehaviourPlexer` / `SlimeFace` / `SlimeSim` | `30–50 Hz` | Distant (`> 20–24 m`): **`7.5–15 Hz`** | Nearby slimes and `PuddleSlimeScoot <= 24 m` run at full rate |
| `RegionMember` / `SECTR LateUpdate` / `vp_FP` | `30 Hz` | **`15 Hz`** | Visually seamless at `30 FPS` |
| `AmmoSlotUI.Update` | `30 Hz` | **`10 Hz`** | Immediate out-of-band refresh on any click or slot change |
| `HudUI` / `TotemLinker` / `RadSlimeExpand` | `30 Hz` | **`6 Hz`** | `RadSlimeExpand` compensates `dt` by `×5` |
| `AmbianceZone` / `SECTR_AudioEnvironmentZone` | `30 Hz` | **`7.5 Hz`** | Smooth `3 s` crossfade sounds identical |
| `SiloSlotUI` / `FireColumn` / `Teleport` / `GordoEat` | `30 Hz` | **`3–5 Hz`** (`GordoEat` culled `> 22 m`) | `OnTriggerEnter` triggers fire without drops |
| `SpawnResource` / `GardenCountdownUI` / `Extractor` | `30 Hz` | **`1–2 Hz`** + minute dirty-check | Zero string allocations until the displayed minute changes |
| GamePad Map (`MapUI`) | `30 Hz` | **`7.5 Hz`** (idle) / **`15 Hz`** (touch + `0.60 s`) / **`30 Hz`** (zoom/pan hold) | Live player marker and smooth zoom in native `854×480` RT |

### Performance Evolution (Heavy Save, Day 87–91)

| Metric (Heavy Day 87–91 Save) | `v34` (Wii U) | `v36` (Wii U) | `v38` (Wii U) | `v40–v46` (Cemu + Wii U Sim) |
|---|---|---|---|---|
| **MainMenu (`1280×720` native)** | `19.5 FPS` (`45.8 ms`) | `30.0 FPS` (`12.5 ms`) | `30.0 FPS` | `30.0 FPS` |
| **The Ranch (incl. GamePad map)** | `25.6 FPS` (`35.2 ms`) | `29.6–29.9 FPS` | `29.5–30.1 FPS` | `29.9–30.1 FPS` |
| **Moss Blanket** | `15.1 FPS` (`61.4 ms`) | `25.9 FPS` (`31.9 ms`) | `28.0–29.9 FPS` | `28.5–30.0 FPS` |
| **Sprint Frame Spikes (`max`)** | `69–90 ms` | `116–162 ms` | `33–47 ms` (`0` freezes) | `33–55 ms` (`0` freezes) |
| **GC Allocations / Shader, FMOD, C# Errors** | `+410..680 KB/s` | `+147 KB/s` | `+123 KB/s` (`0/0/0`) | `+123 KB/s` (`0/0/0`) |

:::note Installation and Usage Requirements
Installing the WUP package requires CFW with active `sigpatches` (Aroma `01_sigpatches.rpx` or Tiramisu/Mocha) and roughly `930–950 MB` of free space on NAND or USB storage. When copying from macOS to a FAT32 SD card, always strip AppleDouble metadata files `._*` (`dot_clean -m`) to prevent read errors in WUP Installer GX2.
:::

## Known issues and plans

In some areas the frame rate drops to **20–26 FPS**. In rare spots an object’s texture can disappear while collision remains active. An update from game version 1.2.2 to **1.3.0** is planned.
