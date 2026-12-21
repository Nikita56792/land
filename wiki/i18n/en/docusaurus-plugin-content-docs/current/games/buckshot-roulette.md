---
id: buckshot-roulette
title: "Buckshot Roulette (Wii U): GDScript-to-C++20 Transpilation, GX2, and AX DSP"
sidebar_label: "Buckshot Roulette"
sidebar_position: 2
description: "Engineering deep dive into the native Buckshot Roulette (Build 127 / v55) Wii U port without the Godot engine: C++20 coroutines, OBPK, 28 GX2 shaders, IMA-ADPCM, Wii Remote speaker, rumble, and local 1v1."
---

# Buckshot Roulette (Wii U): GDScript-to-C++20 Transpilation, GX2, and AX DSP

The Nintendo Wii U port of **Buckshot Roulette** (based on the Godot 4 **OpenBuckshotRoulette** codebase) is built without porting the Godot engine itself to PowerPC. Instead of bringing over a heavy runtime with a GDScript interpreter and an OpenGL/Vulkan backend, the project transpiles the original game scripts and scenes into a standalone native C++20 executable running directly on WUT/Cafe OS, the GX2 graphics API, and the hardware AX DSP audio processor.

## 1. Build Specification

| Parameter | Value (Build 127 / v55) |
|---|---|
| **Title ID / Product Code** | `000500001337B001` / `WUP-P-OBR0` |
| **Build / Package Version** | Build **127**, title version **55** (2026-12-07), Region Free |
| **Executable (`code/game.rpx`)** | `4,156,605` B (~`4.0 MB` / `3.96 MiB`), `-O3 -ffast-math -fno-exceptions` |
| **Output Format (WUP)** | `~313 MB` (`328,669,820` B), 17 installer files, 9 `.app`, 472 content files (local BYOA build) |
| **Output Format (Aroma WUHB)** | `~303 MB` (`318,170,452` B), single `.wuhb` bundle (local BYOA build) |
| **Frame Rate & Video Profile** | `30 FPS` cap; `1280×720` 3D render → `1920×1080` TV output (AMD CAS), `854×480` DRC |
| **Localization** | 17 languages (`BRLOC1` `.loc` catalogs, `247` keys + pre-built `.r8` font atlases) |
| **Save Data** | `SD:/save/openbr/` (`/vol/external01/save/openbr[/u_<pid>]`, fallback `/vol/save/openbr/playerdata.cfg`) |
| **Open Repositories** | Port integration: [buckshot-roulette-wiiu](https://github.com/Nikita56792/buckshot-roulette-wiiu) · Engine runtime: [cafe-gd-runtime](https://github.com/Nikita56792/cafe-gd-runtime) · Transpiler & asset pipeline: [gd2cpp-wiiu](https://github.com/Nikita56792/gd2cpp-wiiu) |
| **Wii U Gameplay** | [Watch on YouTube](https://www.youtube.com/watch?v=1WbnEluv--U) |

### Why Porting the Godot 4 Runtime to PowerPC Was Rejected

There is no official Godot 4 backend for Nintendo Wii U. Directly porting the engine hits three systemic constraints of the Espresso/Latte architecture:

1. **Graphics Stack**: Godot 4 targets Vulkan, Direct3D 12, or OpenGL ES 3. On Wii U, the only available graphics interface is the low-level proprietary **GX2** API (AMD TeraScale 2 / R600 GPU) with binary GFD shaders (`.gsh`) and split management of `32 MB` eDRAM MEM1 and `1 GB` DDR3 MEM2.
2. **Endianness (Big-Endian) & CPU**: The IBM Espresso is a tri-core big-endian PowerPC 750CL with in-order execution at `1.24 GHz`. Modern Godot 4 serialization subsystems and third-party dependencies do not support big-endian PowerPC.
3. **Runtime Overhead**: On a `1.24 GHz` in-order CPU, GDScript bytecode interpretation, dynamic scene-tree traversal, and software audio mixing incur excessive overhead—especially when rendering two displays simultaneously (TV + GamePad).

Instead, the project uses an offline pipeline (`tools/wiiu_port/`) and a dedicated C++20 runtime (`ports/wiiu/src/`) that reproduces the original scene, signal, coroutine, and animation semantics directly in native PowerPC machine code.

```mermaid
flowchart LR
    GD["Godot 4 Sources (.gd, .tscn, .gdshader, .wav)"] --> TR["gd_to_cpp_transpiler.py + postfix_generated.sh"]
    GD --> EX["Scene & Asset Export (layout, autoplay, mesh, skin)"]
    GD --> SH["CafeGLSL 1.0.0-rc1 (host compilation)"]
    GD --> AD["4-bit IMA-ADPCM Encoding (0x0011)"]
    TR --> CPP["210 C++20 Translation Units (src/generated/)"]
    CPP --> RPX["devkitPPC -> code/game.rpx (4.0 MB)"]
    EX --> BIN[".blayout (OBL1), .bautoplay (OBA1), OBPK v2 + LZ4"]
    SH --> GSH["28 Binary GX2 Shaders (.gsh)"]
    AD --> WAV["327 IMA-ADPCM Streams (128.7 MB)"]
    RPX --> WIIU["Wii U Runtime: GX2 + AXAudioEngine + Core 2 I/O"]
    BIN --> WIIU
    GSH --> WIIU
    WAV --> WIIU
```

## 2. GDScript-to-C++20 Transpilation and Binary Resource Formats

### Transpiler and C++20 Coroutines (`co_task.h`)

The entire scripted choreography of Buckshot Roulette (dealer timings, shots, item animations, defibrillation, scene transitions) relies on chains of asynchronous waits (`await get_tree().create_timer(t).timeout`) and nested coroutine calls. The transpiler `tools/wiiu_port/gd_to_cpp_transpiler.py`, paired with the `postfix_generated.sh` post-processing step, translates the source `.gd` files into **210** C++20 translation units under `ports/wiiu/src/generated/`, of which **91** `m_p__*.cpp` modules (plus `2` hybrid `*_mp.cpp` modules) implement multiplayer and the remainder cover the single-player campaign and shared logic.

The coroutine runtime is implemented in `ports/wiiu/src/core/co_task.h` (`co::BasicTask<Checked, Result>`, aliased as `co::Task`, `co::CheckedTask`, and `co::CheckedValueTask<T>`), designed specifically around quirks of the devkitPPC PowerPC toolchain:

- **Lazy Creation with Eager Start**: `initial_suspend()` returns `std::suspend_always`, after which `co::detach()` or `co_await` immediately invokes `resume()`, executing the coroutine body synchronously up to its first suspension point—matching GDScript semantics exactly.
- **Symmetric Transfer**: `FinalAwaiter::await_suspend()` returns the caller's `std::coroutine_handle<>`. Variants returning `bool` or `void` caused the target PowerPC GCC build to emit broken return code.
- **Custom Frame Allocator**: `promise_type::operator new` and `operator delete` force `std::malloc` and `std::free` (disabling HALO). External type-erased `handle.destroy()` calls on this PowerPC toolchain caused hangs and memory faults; therefore, for completed (`handle_.done()`) coroutines, `destroyIfOwned()` frees the frame directly via `std::free(handle_.address())`, since the compiler has already destroyed local variables before final suspend and `promise_type` is trivially destructible.
- **Cooperative Cancellation & Unified Timer Queue**: When a scene unloads or an owning node (`runtime_owner::Context`) is destroyed, registered waits (`WaitRegistration`) move into `cancelledWaits()` and are safely unwound to `co_return` via `drainDeferredDestroy()`. Delays from `co_await co::wait(t)` are scheduled in `TimerQueue` (`ports/wiiu/src/core/timer_queue.h`), which also defines the dynamic `Variant` type backed by `std::variant` (`bool`, `int64_t`, `double`, `std::string`, `Vec2/3/4`, `GdArray`, `GdDict`, `Node*`, `InputEvent*`).

```cpp
// Excerpt from the coroutine execution model in ports/wiiu/src/core/co_task.h
// GDScript: await get_tree().create_timer(t).timeout  ->  co_await co::wait(t)
// GDScript: obj.AsyncMethod(args)                     ->  co::detach(obj->AsyncMethod(args))
// GDScript: await obj.AsyncMethod(args)               ->  co_await obj->AsyncMethod(args)
void destroyIfOwned() noexcept {
    if (handle_ && handle_.done()) {
        std::free(handle_.address()); // workaround for broken external handle_.destroy() on devkitPPC
    }
    handle_ = {};
}
```

### Signal System (`scene_signal_bindings.h`)

Static signal connections from `.tscn` files are wired up through `SceneSignalBindings::bind()` (`ports/wiiu/src/scene/scene_signal_bindings.h`). Binding is atomic per scene: all emitters (`GodotSignal*`), receivers (`Node*`), and target methods are resolved and validated for final argument arity (`emittedArguments - unbindArguments + boundArguments.size()`) before any callbacks (`connect`, `connectOnce`, `connectDeferred`) are registered. Every dispatch is guarded by a receiver liveness check (`receiver.alive()`) and `runtime_owner::Guard`.

### Binary `.blayout`, `.bautoplay`, and `OBPK` Archives

Parsing text `.layout` files and opening thousands of tiny files through the Wii U filesystem (FSA/MLC) caused multi-second stalls. Release builds use three binary formats stored in native PowerPC big-endian byte order (`ports/wiiu/src/content/binary_io.h`):

1. **`.blayout` (magic `OBL1`)** — compiled scene and prefab tree (`layout_loader.cpp`): 3D and UI nodes (`main.layout` — `351` `ui_node`, `menu.layout` — `228` `ui_node`), materials, `OmniLight3D` and directional lights, colliders (`BOX`, `SPHERE`, `CAPSULE`, `CONCAVE`, `CYLINDER`), camera sockets, `AudioStreamPlayer` speakers, music tracks, manager `@export` bindings, and the signal table. Loaded in a single `fread()` call.
2. **`.bautoplay` (magic `OBA1`)** — pre-exported `AnimationPlayer` clips (`main.autoplay` contains `201` animations, `947` tracks, `40` `method_call`, and `58` `audio_call`; `menu.autoplay` contains `17` animations, `26` tracks, and `1` `method_call`), including `Skeleton3D:Bone` skeletal tracks and interpolation modes. Geometry verification confirms bit-exact parity across all `2,399` mesh surfaces and `153` skinned surfaces (`513,514` vertices).
3. **`OBPK` v1/v2 Archives (`ports/wiiu/src/content/asset_pack.h`)** — an indexed container that eliminates thousands of FSA `open`/`stat`/`close` syscalls when loading scenes and prefabs. A `512 KB` `setvbuf` read buffer accelerates sequential reads of scene-grouped assets.

| `OBPK` Section (Big-Endian) | Offset / Size | Fields & Purpose |
|---|---|---|
| Header | `16` bytes (`0..15`) | `magic = "OBPK"`, `version` (`1` or `2`), `entryCount`, `nameTableBytes` |
| Entry Directory | `entryCount × 24` bytes | `nameOffset` (u32), `nameLength` (u32), `dataOffset` (u64), `dataSize` (u32), `flags` (u32; bit `0` = raw **LZ4** block with 4-byte BE `rawSize`) |
| Name Table | `nameTableBytes` bytes | NUL-terminated UTF-8 asset keys |
| Payload | `4` B alignment (v2) / `64` B (v1) | Sorted by scene in v2 to minimize MLC/SD seeks |

In Build 127, static assets are packed into four archives under `content/assets/`: `textures.pack` (`95.8 MB`, `422` entries), `meshes.pack` (`31.6 MB`, `1,944` entries), `fonts.pack` (`15.9 MB`, `108` entries), and `skins.pack` (`11.4 MB`, `153` entries).

## 3. GX2 Graphics Pipeline and Shaders

Early port prototypes used an `SDL_RenderGeometry` wrapper with CPU painter's sorting and no Z-buffer, reaching only `11 FPS` in the main menu and `3 FPS` in the game room. The current renderer (`ports/wiiu/src/gfx/gx2_renderer.h`) runs directly on **GX2**.

### MEM1/MEM2 Buffer Placement and Frame Loop

| Resource | Memory Region | Rationale |
|---|---|---|
| `GX2ColorBuffer` TV (`1280×720×4` ≈ `3.7 MB`) | MEM1 (`32 MB` eDRAM) | High bandwidth (~`140 GB/s`) for ROP and post-processing passes |
| `GX2ColorBuffer` DRC (`854×480×4` ≈ `1.6 MB`) | MEM1 | Dedicated render target for the GamePad screen |
| `GX2DepthBuffer` `D24S8` (`1280×720×4` ≈ `3.7 MB`) | MEM1 | Hardware Z-test and GPU7 early-Z rejection |
| Post-processing buffers `postColor_[0..1]` | MEM1 | Registered with ProcUI `RELEASE`/`ACQUIRE` callbacks |
| Textures (`GX2Texture`, BC1–BC3 / R8) & VBO/IBO | MEM2 (`1 GB` DDR3) | Uploaded once (`mesh_gpu_buffer.h`); ~`12.8 GB/s` bandwidth is sufficient |

Static opaque geometry is merged into world batches keyed by `texture + layerMask`. Each frame sorts opaque objects front-to-back (depth-test ON, depth-write ON) and translucent geometry back-to-front (depth-test ON, depth-write OFF). WHB's forced end-of-frame `GX2DrawDone()` stall is disabled; resource reclamation is synchronized via three-frame timestamp fences.

```text
Frame sequence (ports/wiiu/src/gfx/gx2_renderer.h):
  1. Outside render pass: Core 2 promotion -> GX2CopySurface (tiled BC1/BC2/BC3 with full mip-chain)
  2. beginFrame()
  3. TV Pass (1280x720 -> postColor_[0] -> 1920x1080 CAS):
       - applyScreenPerspective(TV)  [in MP: P1 FP + P2 TP]
       - Opaque front-to-back (Z-test ON, Z-write ON) -> Sky (Z-test ON) -> Alpha back-to-front (Z-write OFF)
       - Post-processing (vignette + posterize + saturation + AMD CAS)
       - UI pass (uScreenSize = TV) + onOverlayTV (nn::swkbd when keyboard is open)
  4. DRC Pass (854x480 -> postColor_[1]):
       - applyScreenPerspective(DRC) [in MP: P2 FP + P1 TP]
       - Independent 3D/post/UI pass + onOverlayDRC (nn::swkbd)
  5. endFrame() -> timestamp fence + VSync swap (30 FPS cap)
```

### 28 Pre-Compiled CafeGLSL Shaders and Post-Processing

All **28** shader programs (`content/shaders/*.gsh`: **26** native shaders from the `native-shaders.json` manifest plus 2 legacy shaders `mesh.gsh` / `ui.gsh`) are compiled offline on the host with a pinned **CafeGLSL 1.0.0-rc1** build into GFD binaries with SHA-256 verification and register-count checks (`ps_gprs` from `1` to `15`; `ps_stack = 0` on `25/26` native shaders and `ps_stack = 1` on `native-procedural-sky.gsh`). This eliminates runtime shader compilation on the console.

| Shader Group | `.gsh` Files | Purpose |
|---|---|---|
| Base & UI | `mesh.gsh`, `ui.gsh`, `native-mesh.gsh`, `native-mesh-unshaded.gsh`, `native-ui.gsh`, `native-ui-solid.gsh` (6) | Unlit 3D geometry, 2D/3D UI, and text atlases |
| Specialized Lighting | `native-mesh-lit-0`, `lit-dir1`, `lit-fast`, `lit-fast2`, `lit-att1-{1,2,4,5,8}`, `lit-pow{2,4,8}` (12) | Pre-specialized variants by `OmniLight3D` count and attenuation exponent without dynamic branching |
| Sky & Panorama | `native-sky.gsh`, `native-sky-copy.gsh`, `native-procedural-sky.gsh` (3) | `1500×1500` starfield panorama and procedural sky (drawn behind opaque meshes with Z-test enabled) |
| Lobby Effects (VHS) | `native-lobby-bleed.gsh`, `native-lobby-grain.gsh` (2) | Ported lobby canvas shaders: chroma bleed and animated VHS grain with noise texture |
| Post-Processing & CAS | `native-post-cas`, `cas-light`, `cas-light-envonly`, `native-post-native`, `native-post-native-envonly` (5) | Combined pass: vignette, posterization, color grading / death desaturation, and **AMD CAS** upscaling (`720p → 1080p` TV) |

The default output profile renders 3D at `1280×720` and upscales to `1920×1080` on TV via **AMD CAS**. An optional `SD:/openbr_render.cfg` file allows forcing `720` (CAS), `1080` (native render), or `auto`.

### Asynchronous Tiled BC Texture Streaming on Core 2

Hardware logs from a physical console in Build 85 captured a Latte GPU timeout on frame `1826` (`smoking dude_cigarette`, shader `LitPow4`, submitted timestamp `1876`, retired `1875`). The root cause was a compressed BC1 texture (format `49`) using linear layout `GX2_TILE_MODE_LINEAR_ALIGNED` (tile mode `1`) with a single mip level. As documented in the Mesa driver (`r600_texture.c`), R600/Latte allows linear layout on BC textures only for staging copies, while shader sampling strictly requires **tiled** layout (an error Cemu silently tolerated).

Since Build 86, the texture loader (`ports/wiiu/src/gfx/gx2_texture_cache.h`, `texture_upload_policy.h`) enforces strict invariants:

- All **BC1/BC2/BC3** compressed materials are uploaded exclusively in tiled layout with their full source mip-chain.
- Disk I/O and `textures.pack` reads run asynchronously on a worker thread pinned to **Core 2** (`OS_THREAD_ATTRIB_AFFINITY_CPU2`).
- Textures requested inside an active render pass never trigger synchronous reads—they are queued for the next frame, where `GX2CopySurface` executes strictly before render targets are bound. Meshes with pending textures are withheld from static batches (preventing white placeholder geometry) and rebound once the GPU copy finishes.

### CPU Skinning Optimization on Espresso (Builds 118–120)

In scenes with multiple rigged characters (1v1 hands and club dancers), recomputing bone matrices and rewriting dynamic VBOs placed heavy load on Espresso Core 1. Builds 118–120 introduced three optimization tiers:

- **Rigid-Parent Invariance (`Node::localTransformVersion_`)**: Whenever skeleton bone local transforms have not changed, skinning recomputation is skipped completely—idle player hands incur **`0.00 ms`** of CPU skinning cost.
- **Shared `SkinDrawState` & VBO Reuse Across TV and DRC**: In dual-screen 1v1 mode, skinning output computed during the TV pass is reused directly on the DRC pass without re-deforming vertices, and off-screen rigs are skipped via updated pose bounds (`poseBounds` frustum reject).
- **Staggered Updates for Background Club Dancers**: Dance-floor dancer rigs update on phase-staggered cadences at reduced rates—**`15 Hz`** nearby and **`10 Hz`** at distances `> 14 m`.

## 4. Native `AXAudioEngine` and Wii Remote Speaker

The early `SDL2_mixer` audio backend performed software mixing on the Espresso CPU (~3–5% per channel). It has been completely replaced by **`AXAudioEngine`** (`ports/wiiu/src/audio/ax_audio_engine.h`) built directly on `sndcore2` (the Latte hardware DSP, `kAXNativeSampleRate = 48000` Hz, Q1.15 fixed-point volume `0x8000`, and mandatory `DCFlushRange` before submitting buffers to the DSP).

### 4-bit IMA-ADPCM with `O(1)` Seek and Package Compression

All **327** release audio files are encoded as **Microsoft 4-bit IMA-ADPCM** (`wFormatTag = 0x0011`), totaling **`128.7 MB`** (`134,927,378` B): `170` single-player SFX (`73.7 MB`), `9` SP music tracks (`11.6 MB`), and `148` multiplayer SFX/music files (`43.4 MB`). A custom big-endian-safe decoder (`ports/wiiu/src/audio/wav_decoder.h`) parses the `fmt ` header, reads exact sample counts from the `fact` chunk, and decodes mono/stereo blocks (a 4-byte per-channel header with 16-bit predictor and step index `0..88`, followed by interleaved 4-byte groups of 8 nibbles for L and R).

Because every block has a fixed size (`blockAlign`) and a known sample count (`samplesPerBlock`), `openbr_wav::decodeWavFramesAt()` seeks to any frame index in **`O(1)`** without decoding from the start of the file, and `WavDecodeCache` avoids re-decoding boundary blocks across consecutive refill requests. Combined with `OBPK`/LZ4 archives and BC textures, this reduced package size by more than 4×:

- **Build 95 (PCM16 WAV)**: `1,281,366,808` B (~`1.28 GB`, 19 installer files, 11 `.app`);
- **Build 127 (4-bit IMA-ADPCM + OBPK v2)**: `328,669,820` B (**`313 MB`** WUP / **`303 MB`** `.wuhb`, 17 installer files, 9 `.app`).

### Core 2 Streaming, TV/DRC Routing, and Wii Remote Speaker (Build 125)

| `AXAudioEngine` Parameter | Value |
|---|---|
| Short SFX Voice Pool (`kMaxSFXVoices`) | `14` stereo AX voice pairs (resident PCM16 in MEM2) |
| Streaming Threshold (`kStreamThresholdBytes`) | `512 KB` (tracks `>= 512 KB` stream from disk on Core 2) |
| Concurrent Streaming Slots | `10` SFX/ambient slots (`kMaxSFXStreamSlots = 10`) + `2` music voices (L+R) |
| Ring Half-Buffer Size (`kStreamHalfFrames`) | `16,384` samples (~`371 ms` at `44.1 kHz`, double-buffered) |
| Output Routing (`AXSetVoiceDeviceMix`) | `AudioRoute::Both`, `AudioRoute::TVOnly`, `AudioRoute::DRCOnly` |

Build 115 fixed a streaming-slot restart race (`R1` from the Build 114 review) where stopping a stream could reuse a slot before the Core 2 worker had marked it busy (`ports/wiiu/src/audio/stream_slot_sync.h`).

`AudioRoute` separation drives asymmetric 1v1 audio: music, room ambience, gunshots, and third-person sounds route to `AudioRoute::Both`, whereas private first-person cues (held-item foley, Burner Phone, defibrillator, UI clicks) route strictly to `AudioRoute::TVOnly` for Player 1 and `AudioRoute::DRCOnly` for Player 2. Independent `setDeviceGain(0/1, gain)` attenuation muffles and restores audio during death and resuscitation only on the eliminated player's device.

**Build 125** adds **`WiiRemoteSpeaker`** (`ports/wiiu/src/audio/wii_remote_speaker.h`): when Player 1 uses a Wii Remote, key tactile effects (gunshots, defibrillator shocks, pump-action racking, shell casing drops) mirror to the controller's built-in speaker. Downsampling to **`3 kHz`** runs on **Core 2**, followed by **4-bit Yamaha ADPCM** encoding (`WENCGetEncodeData`) and Bluetooth transmission via `WPADControlSpeaker` / `WPADSendStreamData` in **`20`-byte packets every `13.33 ms`**.

## 5. Local Asymmetric 1v1 Mode and Input Subsystem

### Independent Dual-Screen Runtime

The original online multiplayer (`mp_lobby.tscn`, `mp_main.tscn`, `91` `m_p__*.cpp` scripts + `2` hybrid `*_mp.cpp` scripts) has been adapted into local two-player play on a single console (`ports/wiiu/src/scene/mp_dual_screen_runtime.h`, `mp_view_visibility.h`):

- **In-Process Authority**: The Steam P2P networking stack is replaced with zero-latency local packet delivery (`MP_PacketManager`, `MP_MemberChecker`).
- **Split Cameras, FP/TP Perspectives, and Magnifying Glass Anti-Leak (Builds 117, 127)**: Both `user_instance_main_1` instances own their own `AutoplayRuntime`; Build 117 added `Node::boundAutoplay` so multiplayer hand prefabs bind reliably to their local animation player. Before rendering TV and DRC, `applyScreenPerspective()` sets visibility so TV renders Player 1 in first person and Player 2 in third person, while the GamePad renders the inverse—without clobbering original child `visible` flags (such as defibrillators hidden until damage is taken). Build 127 fixed a shell-type leak when using the Magnifying Glass: `inspecting_shell_fp` and `applyMagnifierTableShotgunVisibility()` conceal the exposed chambered shell on the opponent's screen. Mirrored FP/TP firing and item animations execute shared gameplay events (shell consumption, damage) strictly once.
- **Death & Pause Isolation**: Spectator desaturation (`screen_saturation[0/1]`) affects only the eliminated player's display; the in-game pause menu (`MP_IngameLobbyUI`) renders and accepts input solely on the screen of the player who opened pause (`pause_owner_screen`).
- **Wii U System Accounts (`wiiu_accounts.h`)**: Mii profiles are queried via `nn::act`; if only a single system account exists, a synthetic `Guest` profile is added with a guaranteed non-colliding positive MP identifier (the `0x80000002` collision was fixed in Build 115).

### Controllers, Rumble, Jitter Filtering, `nn::swkbd`, and ProcUI

The input subsystem (`ports/wiiu/src/input/input_manager.h`, `input_manager.cpp`) assigns the GamePad (`VPAD` + touchscreen calibrated via `VPADGetTPCalibratedPoint()`) to Player 2, and a **Wii U Pro Controller**, **Wii Classic Controller / Classic Controller Pro**, or **Wii Remote + Nunchuk** via `KPAD` (`WPADEnableURCC(1)`) to Player 1.

| Screen / Role | Supported Controllers | Wii U Input Details |
|---|---|---|
| **Player 1 (TV)** | Pro Controller, Classic Controller (Pro), Wii Remote + Nunchuk (`KPAD`) | Wii Remote IR pointer: `1.2 px` deadzone + adaptive smoothing (Build 126), `WPADControlMotor` rumble, Wii Remote speaker (Build 125); `L` cycles Mii profile in lobby |
| **Player 2 (GamePad DRC)** | GamePad (`VPAD`) + resistive touchscreen | `VPADGetTPCalibratedPoint()` calibration, `2.5 px` hold deadzone, `VPADControlMotor` rumble; `R` cycles Mii profile in lobby |
| **Shared Gameplay Features** | Both controllers independently | Free look (`L`/`ZL` + drift-free left/right stick), `KeyRebinding`, `VIBRATION` toggle in settings, `Node::pickingHoverOffset` ray hysteresis |

- **Haptic Feedback / Rumble (Builds 123–124, 127)**: Drives both GamePad (`VPADControlMotor`) and external controller (`WPADControlMotor`) motors with three pulse profiles—**`BlankShot`** (dry-fire click), **`LiveShot`** (live discharge), and **`PlayerHit`** (damage taken). In local 1v1, rumble routes per player (`TVOnly` / `DRCOnly`), and a **`VIBRATION`** toggle in the settings menu persists to `playerdata.cfg` (all `17` `.loc` localizations updated to `247` keys).
- **Sensor Debouncing & Picking Hysteresis (Build 126)**: Touch holds on the GamePad resistive screen keep a **`2.5 px`** deadzone (`dx² + dy² >= 2.5²`). For the Wii Remote IR pointer (`KPADStatus.pos`), Build 126 narrowed the deadzone from `3.0 px` to **`1.2 px`** and retuned the adaptive filter to `alpha = clamp(0.45 + (dist / 24.0) * 0.55, 0.45, 1.0)` for crisper targeting of small items. `ScenePicking` adds `Node::pickingHoverOffset`: while an item is lifted by its hover animation (`+0.24..0.43` along `+Y`), raycasting tests the union of resting and lifted poses, eliminating `BeginPickup() ↔ Revert()` oscillation on collider edges.
- **System Keyboard (`ports/wiiu/src/ui/wiiu_swkbd.h`)**: Player renaming in the MP lobby uses native `nn::swkbd` (`UTF-16 ↔ UTF-8` conversion, automatic region selection via `MCP_GetSysProdSettings`, and language selection via `UCReadSysConfig`). Length is capped at `kMaxPlayerNameChars = 14` with character-aware UTF-8 clamping (`clampUtf8Chars`) sized against actual `fonts_fake_receipt__39.fontatlas` glyph widths. Work memory (`memalign(0x40, GetWorkMemorySize(0))`) is allocated strictly while the keyboard is visible; rendering hooks into `onOverlayTV` / `onOverlayDRC` with full `GX2ContextState` restoration.
- **Clean ProcUI Lifecycle (`WIIU_PROCUI_EXIT_SOLUTION.md`)**: Build 104 eliminated an infinite hang when exiting to the Wii U Menu (via `HOME → Close Software` or in-game `EXIT`):
  1. Single-exit `WHBProcIsRunning()` contract—once it returns `FALSE`, it is never called again (calling it a second time on a stopped ProcUI permanently deadlocked `main()`).
  2. Passing `gpuActive = false` on shutdown—forbids `GX2DrawDone()` and `GX2CopySurface()` after `PROCUI_STATUS_RELEASE_FOREGROUND`.
  3. Callback registration for MEM1 `postColor_[0..1]` buffers: `PROCUI_CALLBACK_RELEASE` (priority `200`, strictly before WHB's `100`) and `PROCUI_CALLBACK_ACQUIRE` (priority `50`, strictly after WHB's `100`).
  4. Strict teardown order in `main.cpp`: `input.stopAllRumble()` → `saveManager.saveToDisk()` → scene and manager reset → `uiRend.shutdown()` → `audio.shutdown()` (`OSJoinThread` Core 2, including the Wii Remote speaker) → `gfx.shutdown(false)` → `AssetPackRegistry::closeAll()` → `deferred_files::shutdown()` → `SDL_Quit()` → `network_diagnostics::shutdown()` → close `openbr_debug.txt` → `WHBLogCafeDeinit()` → `WHBProcShutdown()`.

## 6. Local BYOA Building, Output Formats, Verification, and Limitations

### Building from Your PC Copy and `.wuhb` vs. WUP

The port is built locally from your own legally owned PC copy of *Buckshot Roulette* using **Buckshot Roulette Wii U Builder 1.5.3** ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)) or **[Parhelio Launcher 1.5.3](/infrastructure/parhelio-launcher/)** (prebuilt WUP/WUHB archives are not distributed; since `1.5.2` it includes uncached readback verification and macOS `._*` metadata cleanup). Because the port compiles into a single self-contained WUT executable `game.rpx` with no external dynamic `.rpl` modules, both output formats are supported:

- **Aroma WUHB (`~303 MB`)** — written to `SD:/wiiu/apps/` and launched directly from the Wii U Menu under Aroma with no installation to internal storage.
- **WUP Installer Package (`~313 MB`, 17 files)** — written to `SD:/install/BuckshotRoulette_WiiU/` to install via WUP Installer GX2 or NUSspli; includes boot logos and a 20-second boot jingle. After packaging, all 9 `.app` containers are independently decrypted and verified for `TMD`, `H0/H1/H2/H3` hash trees, `FST`, and byte-for-byte integrity across all `472` files.

Saves are stored as plain `key=value` text (`NativeSaveFileManager`, committed asynchronously via `deferred_file_store.h` on Core 2) under `SD:/save/openbr/` with per-account `u_<pid>` subdirectories, so package updates never overwrite save data.

### 17 Localizations and Test Coverage

`ports/wiiu/src/core/localization.h` loads binary `.loc` dictionaries (`BRLOC1`, **`247` keys**, including `VIBRATION`) covering all **17** original languages: `BR`, `DE`, `EE`, `EN`, `ES`, `ES LATAM`, `FR`, `IT`, `JA`, `KO`, `PL`, `PT`, `RU`, `TR`, `UA`, `ZHS`, and `ZHT`. Glyphs for all scripts including CJK are pre-rasterized into `.r8` font atlases inside `fonts.pack`.

Before releasing Build 127, the automated verification suite (`check_host.sh` under ASan/UBSan, `test_console_metadata.py`, `check_mesh_attributes.py`, and scripted Cemu runs) validates:

| Verification Scope | Coverage & Pass Criteria |
|---|---|
| Host C++ & Transpiler Tests (`ASan/UBSan`) | `checked-await` coroutines, signals, `Variant`, `ScenePicking` with `pickingHoverOffset` (`60` frames oscillation-free under `-90°` rotation), `693` reference Godot animation curve samples; Build 117–118 tests (`Node::boundAutoplay` on MP hand prefabs, `Node::localTransformVersion_` CPU skinning invariance, TV→DRC `SkinDrawState` reuse, and `poseBounds` frustum reject) |
| Geometry, Skinning & Localization | `2,399` mesh surfaces, `153` skinned surfaces (`513,514` vertices), all `17` `.loc` catalogs (`247` keys), `heaven.tscn` migration with `GPUParticles3D` |
| Scripted SP & MP Runs (Cemu) | Single-player endings (defeat/defibrillation, victory, `heaven`, Double or Nothing), full 3-round MP match (`25` shots, `25/25` raycast hits, pause isolation, and Magnifying Glass anti-leak `inspecting_shell_fp`), live `nn::swkbd` test |
| Review Fixes & Hardware Subsystems (Builds 115–127) | Stream-slot acquisition (`R1`), non-colliding account/`Guest` IDs (`R2`), late-spawn target re-resolution in `AutoplayRuntime` (`R3`), `Node*` type preservation (`R4`), post-processing formula validation (`R5`), strict aliasing in `node.h` (`R6`), SP `HealthCounter` (`R7`), TV/DRC rumble, 3 kHz ADPCM Wii Remote speaker, and `1.2 px` IR filter |
| WUP & Cemu Copy Crypto Verification | Independent AES decryption of all `9` `.app` files, `H0/H1/H2/H3`, `TMD`, `FST`, and byte-for-byte comparison of all `472` files |

:::note Reproducible Build
The entire build pipeline—host tests, offline compilation of all `28` `CafeGLSL` shaders, WUP cryptographic packaging, and `.wuhb` generation—is automated via `tools/wiiu_port/build_install_sd.sh` (supporting `--build-only` on the host and SHA-256 verification when copying to SD).
:::

:::warning Known Limitations of Build 127 / v55
- Local multiplayer runs on one Wii U using the TV and GamePad. In solo play the Dealer sometimes pauses before picking up certain items at the start of a round. In a local duel the item animation initially shows two items. A four-player mode is planned, with two people taking turns on each screen.
- **Load Spike & Hardware Verification**: Synchronous transition into `mp_main.layout` can produce a single load-frame hitch of ~`1.55 s`. Host ASan/UBSan checks, Build 118–120 CPU skinning optimizations, and scripted Cemu runs all pass; `VPAD`/`WPAD` rumble, the Wii Remote speaker stream (`3 kHz` Yamaha ADPCM), and sustained `30 FPS` stability in Build 127 / v55 still require validation on physical Wii U hardware with real controllers.
:::
