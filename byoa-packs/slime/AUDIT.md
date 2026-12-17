# Slime Rancher Wii U (`0005000021000002` / `WUP-P-SLIM`) — Complete Byte-by-Byte Legal & Technical BYOA Provenance Audit

> **Audit Verdict: CASE B — HARD LEGAL, SDK & TOOLCHAIN BLOCKERS EXIST.**
>
> **Parhelio MUST NOT host `SlimeRancher_WiiU_NoLog-WUP.zip` (nor any AES-encrypted wrapper/patch containing its compiled `.rpx`, `.rpl`, or shader blobs).**
> Achieving 100% legal, zero-copyright, pure-Rust BYOA for Slime Rancher Wii U is **not currently possible** without resolving **three concrete blockers** (proprietary Unity 5.6.5p4/Cafe SDK runtime donor, proprietary `CafeGLSL` shader compilation, and external C#/Mono/PPC AOT compilation) plus **one user-copy version constraint** (modern Steam/GOG copies are `v1.4.3` / Unity `2019.4.29f1`, whereas the Wii U port requires legacy `v1.2.2` / Unity `2017.1.3f1`).

---

## 1. Executive Summary & Package Accounting

| Artifact | Path (Read-Only Reference) | Files | Total Bytes | SHA-256 |
|---|---|---:|---:|---|
| **Staged Unpacked Title** | `slime-wiiu-sprint/out/wiiu-console-stage/` | **57** | **947,426,691** (903.54 MiB) | Per-file below |
| **Encrypted WUP Folder** | `slime-wiiu-sprint/out/SlimeRancher_WiiU_NoLog/` | **30** (`tik`/`tmd`/`cert` + 22 `.app` + 5 `.h3`) | **962,469,140** (917.88 MiB) | `package-verification.json` |
| **Staged Release ZIP** | `reallanding/downloads/staged-zips/SlimeRancher_WiiU_NoLog-WUP.zip` | **30** files (+1 dir entry = 31 ZIP entries) | **962,475,312** (917.89 MiB) | `4223bd3541c0b33e4e4f799cdb30c4e3a46019a07c7b915458598d70742ae937` |
| **Local GOG PC Copy** | `ios_crossover/games/Slime_Rancher/slime_rancher-gog.exe` | **763** (Inno Setup `5.6.2 (u)`) | **650,932,352** (620.78 MiB) | `bfc4427dd849471a8c8c6ce9dcafb708b93c92bc0bfb11259186276ca9c2ca0b` |

### Verified Byte-Level Parity Against Live `SlimeRancher_WiiU_NoLog-WUP.zip`
- **30/30 payload files** inside `reallanding/downloads/staged-zips/SlimeRancher_WiiU_NoLog-WUP.zip` (`962,469,140` uncompressed payload bytes) were independently hashed and confirmed **100% SHA-256 bit-identical** to `slime-wiiu-sprint/out/SlimeRancher_WiiU_NoLog/`, `SlimeRancher_WiiU_NoLog_SHA256SUMS.txt`, and `package-verification.json` (which itself crypto-verified AES-CBC decryption, TMD SHA-256, H0/H1/H2/H3 hash trees, FST, and byte-exact parity against all **57** unpacked files in `out/wiiu-console-stage/`).
- Universal ticket & TMD header verification directly on the live ZIP: `TitleID = 0005000021000002` (`title.tik == title.tmd`), `console_id = 0`, `eshop_acct = 0`, `common_key_idx = 0`, `contents = 22` (`00000000.app` .. `00000015.app`, max chunk `918,028,288` bytes < 4 GiB FAT32).
- **Clean-room hosting conclusion:** Of the 57 verified files (`947,426,691` bytes) packed inside `SlimeRancher_WiiU_NoLog-WUP.zip`, **only `code/slime_wiiu.rpl` (14,554 bytes, SHA-256 `12a5a86c5b942ed39c8783ccdc16a55fcee20d68d68114beb53ec6a957e327eb`) + the 3 XML manifests + empty `boot.config` (29,214 bytes total, 0.003%) are legally hostable on Parhelio servers.** The remaining `947,397,477` bytes (99.997%) are copyrighted by Unity Technologies, Nintendo, Monomi Park, NVIDIA, Firelight, or derived from them.
- **Standalone / Launcher Architecture:** `launcher/src-tauri/src/byoa/games/slime_rancher.rs` is written **100% Tauri-independent** (`std` + pure-Rust crates only) so its validator, Inno Setup 5.6.2 inspector, Unity `SerializedFile` / ECMA-335 MVID parser, `GCADPCM`/FSB5 encoder, Wii U XML/TGA/BTSND generators, and `Unity-master.rpx` inspector/patcher compile and execute identically in BOTH Parhelio Launcher and a standalone CLI binary.

### Byte-Level Breakdown by Legal Provenance (All 57 Staged Files = `947,426,691` Bytes)

| Provenance Category | File Count | Bytes | Share | Can Parhelio Host? | Reproducible on User PC in Pure Rust Today? |
|---|---:|---:|---:|:---:|:---:|
| **A. 100% Original / Clean-Room Port Code & XMLs** (`slime_wiiu.rpl`, `app.xml`, `cos.xml`, `meta.xml`, `boot.config`) | 5 | 29,214 | 0.003% | **YES** | **YES** |
| **B. Proprietary Unity 5.6.5p4 + Nintendo Cafe SDK Runtime** (`Unity-master.rpx`, 8 donor `.rpl`, 3 `UnityEngine*.dll`, 5 donor BCL `.dll`, `unity default resources`) | 18 | 39,262,876 | 4.144% | **NO** | **NO** (requires legal retail Wii U Unity 5.6.5p4 donor dump; current donor is unofficial `Cuphead_v130_decrypted`) |
| **C. Nintendo Wii U SDK Default Meta Assets** (`bootLogoTex.tga`, `bootMovie.h264`, `bootSound.btsnd`) | 3 | 3,016,032 | 0.318% | **NO** | **YES — trivially replaceable** with clean original/PC-derived assets |
| **D. Monomi Park C# Game Logic Rewritten + Full-AOT PPC Compiled** (`4 × *_dll.rpl`, `4 × Managed/*.dll`) | 8 | 9,115,362 | 0.962% | **NO** | **NO in pure Rust** (legally clean via open-source `mono-cross89` + `Mono.Cecil` + `devkitPPC`, but requires external C#/Docker/GCC toolchains) |
| **E. Monomi Park PC v1.2.2 Assets + Shaders + GCADPCM Audio + PVS + Meta Art** (`level0..3`, `sharedassets0..3.*`, `resources.assets`, `globalgamemanagers*`, `unity_builtin_extra`, `StreamingAssets/*`, `app.info`, `bootTvTex`/`bootDrcTex`/`iconTex`) | 23 | 896,003,207 | 94.572% | **NO** | **PARTIAL** — Audio (`GCADPCM`/FSB5), textures, meshes, `WPVS v2`, meta TGA, and TypeTree downgrades are pure-Rust-viable from user's PC v1.2.2 copy; **247 shaders (4,184 GX2 R600 stages) are BLOCKED** by proprietary `CafeGLSL` (`glslcompiler_mrt.rpl`) & donor builtin blobs |
| **TOTAL** | **57** | **947,426,691** | **100.00%** | **5 / 57 clean** | **Blocked by B + D + E (shaders)** |

---

## 2. The Four Verified Blockers (Forensic Findings)

### Blocker #1 — Proprietary Unity 5.6.5p4 + Nintendo Cafe SDK Runtime (`code/Unity-master.rpx` + 8 `.rpl` + 8 `.dll` + `unity default resources`)
- **Exact binary inspection of `code/Unity-master.rpx` (22,054,988 bytes):**
  - Embedded build path in binary: `G:\Git\CupheadLibrary\Builds\salt\_Intermediate\Unity-master.rpx`
  - Embedded engine version in `.rodata`: `5.6.5p4` / `5.6.5p4_682f67754856`, `GHS Build` (Green Hills Software C++ compiler), `CafeOSDynLoad`, `UnityEngine.WiiU`, PhysX 3.3 (`C:\buildslave\physx\build\Source\...`), FMOD Ex Wii U, and Mono AOT v67 runtime.
  - Dynamic Cafe OS imports: `coreinit`, `gx2`, `sndcore2`, `snduser2`, `vpad`, `padscore`, `nn_save`, `nn_act`, `nn_ac`, `nsyskbd`, `h264`, `sysapp`, `camera`, `mic`.
  - Port modification (`tools/patch_slime_rpx.py`): Applies a **single 4-byte instruction patch** at VA `0x0465D2AC` (`FMOD::ChannelWiiU::updateMix`: `41 82 00 08 -> 60 00 00 00` `nop`, routing hardware AX DSP audio to both TV and GamePad DRC) and recomputes `SHT_RPL_CRCS`.
- **CRITICAL DONOR PROVENANCE FINDING:**
  - The donor directory `Cuphead_v130_decrypted` is **NOT a retail Nintendo eShop / disc Wii U game**. Cuphead was never officially released on Nintendo Wii U. Its `meta.xml` carries placeholder SDK metadata (`product_code = WUP-P-ABCD`, `company_code = ZZZZ`, `title_id = 0005000021000000`, `mastering_date = 2012-04-02 12.34.56`) and homebrew plugins (`RebootFuckery.rpl`, `SDCardPlugin.rpl`). It was compiled with a leaked Unity 5.6.5p4 Wii U + Nintendo Cafe SDK + GHS toolchain.
  - **Legal consequence:**
    1. Parhelio **cannot** host `Unity-master.rpx`, the 8 BCL/Unity `.rpl`s, the 3 `UnityEngine*.dll`s, or `unity default resources` — not plaintext, not compressed, and **not AES-encrypted** ("encrypting someone else's copyrighted binaries on our server is NOT legal").
    2. A user **cannot** legally dump `Cuphead_v130_decrypted` from a retail Wii U disc or eShop purchase because no retail Wii U Cuphead exists.
    3. **To unblock legally:** The port would need to be verified and adapted against a **specific, commercially released retail Wii U eShop/disc game** shipping an ABI-compatible Unity 5.6.5p4 (or 5.6.x) `Unity-master.rpx` + BCL/Unity `.rpl`s + `unity default resources`, allowing users who legitimately own and dump that retail Wii U title to supply the engine runtime cleanly. (Even then, `patch_slime_rpx.py`'s hardcoded VA `0x0465D2AC` and `expand_mscorlib_trampolines.py`'s offsets must be verified or pattern-matched against that specific retail title.)

### Blocker #2 — Full-AOT Game `.rpl` Compilation (`Assembly-CSharp_dll.rpl` + 3 game `.rpl`s = 5,390,050 bytes)
- **What `mono-cross89` actually is (verified on binary `tools/mono-toolchain/aotbuild/mono89/ghs-abi-build/mono-cross89`):**
  - `ELF 32-bit LSB executable, Intel 80386, dynamically linked ... with debug_info, not stripped`
  - Embedded copyright & build metadata: `Copyright (C) 2002-2010 Novell, Inc and Contributors. www.mono-project.com`, `GCC: (Ubuntu 4.8.4-2ubuntu1~14.04.4) 4.8.4`, source tree `/work/build/mono/{mini,metadata,io-layer,utils}`.
  - **Key positive finding:** `mono-cross89` is **NOT proprietary Nintendo or Unity SDK software**! It is **open-source Mono 2.8 (`MONO_AOT_FILE_VERSION = "67"`, LGPLv2.1 / MIT)** cross-compiled by the port author inside an Ubuntu 14.04 Docker container (`subnautica-mono-debug`) with clean-room patches for the Wii U GHS PowerPC ABI (`BE Int64`, `VTable+40`).
  - Similarly, `tools/slime-compat/RewriteSlimeWiiU.cs` (270 KB) and `SlimeWiiUHelper.cs` (307 KB) are **100% original clean-room C# source**, and `package.py` uses open-source **`devkitPPC`** (`powerpc-eabi-as`, `powerpc-eabi-g++`) + **`wut`** (`rplexportgen`, `elf2rpl`).
- **Why this is STILL a hard blocker for Parhelio Launcher:**
  1. **Cannot host precompiled `.rpl`s or CIL->PPC "patches":** `Assembly-CSharp_dll.rpl` (5,041,104 bytes; `Compiled 50736 out of 50736 methods (100%)`), `Assembly-CSharp-firstpass_dll.rpl` (339,311 bytes; `3583/3583`), `Logger_dll.rpl` (5,172 bytes; `17/17`), and `Assembly-UnityScript_dll.rpl` (4,463 bytes; `7/7`) are **compiled PowerPC derivative works of Monomi Park's copyrighted C# game code**. A binary delta from x86/MSIL `Assembly-CSharp.dll` to PowerPC `Assembly-CSharp_dll.rpl` would contain ~100% of the compiled PowerPC machine code and is NOT legally distributable.
  2. **Cannot compile in pure Rust on the user's PC:** Reproducing these 4 `.rpl`s locally from the user's `Assembly-CSharp.dll` is **100% legal**, but currently requires `mcs` + `Mono.Cecil` + Linux i386 `mono-cross89` (Docker + `qemu-i386`) + `devkitPPC` + `wut` (`elf2rpl`). Porting an entire optimizing Mono 2.8 PowerPC Full-AOT compiler + C# IL rewriter + PPC assembler + RPL linker into pure Rust is not feasible inside the launcher; legally, the realistic path is either a cross-compiled open-source native helper toolchain (outside the pure-Rust constraint) or a dedicated local open-source builder CLI.

### Blocker #3 — Proprietary Wii U GX2 R600 Shader Compiler (`CafeGLSL` / `glslcompiler_mrt.rpl`)
- **Exact shader pipeline verified in `extract_slime_shaders.py`, `compile_slime_wiiu_shaders.py`, and `convert_slime_assets.py`:**
  - PC Slime Rancher v1.2.2 contains **247 Shaders** (`7,600` DX11 subprograms, `3,871` unique RDEF-DXBC blobs).
  - Step 1 (`extract_slime_shaders.py`): Injects DXBC `RDEF` chunks and translates DXBC -> OpenGL Core GLSL via open-source **`HLSLcc`** (`hlslcc_cli.cpp`), producing `946` unique VS + `2,551` unique PS (expanded with variants to `1,019` VS + `3,169` PS).
  - Step 2 (`compile_slime_wiiu_shaders.py`): Compiles preprocessed GLSL -> Wii U GX2 R600 microcode (`4,184` compiled stages: `1,015` VS + `3,169` PS, plus `Hidden/WiiU/AMDCASUpscale`) by **launching `Cemu.app` with `subnautica_cafeglsl_probe.rpx` + `glslcompiler_mrt.rpl`** — where `glslcompiler_mrt.rpl` is **Nintendo/AMD's proprietary Cafe SDK GLSL-to-R600 shader compiler**.
  - Step 3 (`convert_slime_assets.py`): Replaces Unity engine builtin shaders (`Hidden/*`, `UI/Default`, `Sprites/Default`, `GUI/Text Shader`, `UI/Default Font`, `UI/Unlit/Transparent`) directly with `Cuphead_v130_decrypted` donor `platform=17` CAFE blobs, and packs compiled CafeGLSL stages into `0xCAFEEFAC` CAFE envelopes.
- **Legal & technical consequence:**
  - Parhelio **cannot** host the 4,184 precompiled Slime Rancher shader blobs (compiled derivatives of Monomi Park's proprietary DXBC/ShaderForge shaders, plus Unity donor builtin shaders).
  - Parhelio **cannot** bundle `glslcompiler_mrt.rpl` (proprietary Nintendo/AMD binary) or require Cemu on user PCs.
  - **To unblock legally in pure Rust / open-source:** Requires an open-source DXBC/GLSL -> R600/TeraScale 2 (Latte GX2 `0xCAFEEFAC`) compiler backend (e.g., open-source Mesa R600/NIR adapted to emit GX2 `GX2VertexShader`/`GX2PixelShader` + Unity `0xCAFEEFAC` envelopes — which does not exist in pure Rust today).

### Blocker #4 — PC Game Version Mismatch (Verified Against Real Local `slime_rancher-gog.exe`)
- **Forensic inspection of `/Users/nikitasyzdykov/Kraken Disk/ios_crossover/games/Slime_Rancher/slime_rancher-gog.exe`:**
  - Container: PE32 Windows installer, **Inno Setup `5.6.2 (u)`** (`rDlPtS` v1 `SetupLdrOffsetTable` at `0x2e36c`, CRC32 `0x9f402bf4`; LZMA1-compressed `SetupData` Block 0 = `129,616 -> 1,146,583 B`, Block 1 = `24,611 -> 62,604 B`; `zlb\x1a` zlib payload stream at `0x2f000`).
  - File size: `650,932,352` bytes; SHA-256: `bfc4427dd849471a8c8c6ce9dcafb708b93c92bc0bfb11259186276ca9c2ca0b`.
  - GOG Metadata (`goggame-1459259227.info`): Game ID **`1459259227`**, Build ID **`59048694720250552`**, 64-bit Windows (`en-US`, 763 files).
  - Extracted `SlimeRancher_Data/app.info`: `Monomi Park\nSlime Rancher` (25 bytes).
  - Extracted `SlimeRancher_Data/globalgamemanagers` (191,692 bytes):
    - Unity `SerializedFile` format version: **`21`** (`0x00000015`)
    - Unity engine version: **`2019.4.29f1`**
    - Game `bundleVersion`: **`1.4.3`**
  - Extracted `SlimeRancher_Data/Managed/Assembly-CSharp.dll` (2,939,904 bytes):
    - SHA-256: `89da29f875f17291cba47c90dbeaad52f1d7521a562e29cef0f063419f1006d4`
    - ECMA-335 `#GUID` MVID: **`D6C74E9F-3D65-49D7-9370-F55F30487405`** (vs required v1.2.2 MVID `90AFA105-7511-4B87-AB5F-CAED38CC3435`)
  - Runtime layout: `UnityPlayer.dll` (24.8 MiB), `UnityCrashHandler64.exe`, **`MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll`** (.NET 4.x), and **40+ modular `UnityEngine.*Module.dll` assemblies** + `Unity.TextMeshPro.dll` + `Unity.Timeline.dll`.
- **Required PC source for the Wii U port:**
  - **Slime Rancher PC `v1.2.2`** (Steam Depot **`433342`**, **Unity `2017.1.3f1`**, `SerializedFile` format **`17`**, Mono 2.0, monolithic `UnityEngine.dll`, `Assembly-CSharp.dll` MVID `90AFA105-7511-4B87-AB5F-CAED38CC3435`).
- **Why `v1.4.3` is incompatible:**
  - Unity `2019.4.29f1` (`v21`) vs `2017.1.3f1` (`v17`) changes serialized class schemas across dozens of engine classes, splits `UnityEngine.dll` into 40+ `*Module.dll` assemblies (incompatible with Unity 5.6.5p4's monolithic `UnityEngine.dll`), targets `.NET 4.x / MonoBleedingEdge` (incompatible with Mono 2.8 AOT v67), and includes post-1.2.2 content/scripts (`Viktor's Experimental Update`, `Secret Style`, `TextMeshPro`, etc.) that `RewriteSlimeWiiU.cs` and `convert_slime_assets.py` do not support.
  - Today, both Steam and GOG default to `v1.4.3`/`v1.4.4`; only Steam owners using legacy depot download (`download_depot 433340 433342 <manifest>`) or archived `v1.2.2` backups have the exact `v1.2.2` tree.

---

## 3. Complete Byte-by-Byte Inventory of All 57 Staged Files

Every single file in `out/wiiu-console-stage/` (`947,426,691` bytes across 57 files) is audited below.

### 3.1 `code/` — 16 Files (`36,697,751` bytes)

| # | Relative Path | Exact Bytes | SHA-256 (first 16 hex) | Legal Owner(s) | Exact Provenance | Hostable? | Prerequisite for 100% Legal BYOA |
|---:|---|---:|---|---|---|:---:|---|
| 1 | `code/Unity-master.rpx` | 22,054,988 | `8528df737957e4ea` | Unity Technologies, Nintendo (Cafe SDK), NVIDIA (PhysX), Firelight (FMOD), GHS | Patched 4 bytes (`0x0465D2AC` `AX_DRC_MIX_PATCH`) from unofficial `Cuphead_v130_decrypted/code/Unity-master.rpx` (22,055,040 B) | **NO** | User's own dump of a verified **retail** Wii U Unity 5.6.5p4 title + clean 4-byte pure-Rust pattern patch |
| 2 | `code/Assembly-CSharp_dll.rpl` | 5,041,104 | `6d5b25353f17b419` | Monomi Park (game code) + Port Author (`SlimeWiiUHelper.cs`) | Full-AOT (`50,736/50,736` methods) via open-source `mono-cross89` + `devkitPPC`/`wut` from patched PC v1.2.2 `Assembly-CSharp.dll` | **NO** | Compile locally from user's PC v1.2.2 `Assembly-CSharp.dll` (needs pure-Rust or bundled open-source Mono AOT + PPC assembler) |
| 3 | `code/UnityEngine_dll.rpl` | 2,777,696 | `066fda03445fe13e` | Unity Technologies (+ Nintendo/GHS AOT) | Restamped MVID/token/ver from `Cuphead_v130_decrypted/code/UnityEngine_dll.rpl` (2,778,048 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + clean pure-Rust MVID/version restamper |
| 4 | `code/mscorlib_dll.rpl` | 2,307,584 | `08f783e7ba312acd` | Novell/Mono (MIT/LGPL) + Unity/GHS AOT | Expanded (`expand_mscorlib_trampolines.py` -> 4096×3 trampolines) + restamped from `Cuphead_v130_decrypted` (2,249,344 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump (or open-source `mono-cross89` rebuild) + clean pure-Rust trampoline expander |
| 5 | `code/System_Xml_dll.rpl` | 1,092,096 | `29781ff923b7558f` | Novell/Mono + Unity/GHS AOT | Restamped from `Cuphead_v130_decrypted/code/System_Xml_dll.rpl` (1,092,352 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + pure-Rust restamper |
| 6 | `code/System_dll.rpl` | 994,560 | `c7320383a8ca41f1` | Novell/Mono + Unity/GHS AOT | Restamped from `Cuphead_v130_decrypted/code/System_dll.rpl` (994,880 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + pure-Rust restamper |
| 7 | `code/UnityEngine_Networking_dll.rpl` | 764,832 | `af81437b61d6b07e` | Unity Technologies + GHS AOT | Restamped from `Cuphead_v130_decrypted/code/UnityEngine_Networking_dll.rpl` (765,184 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + pure-Rust restamper |
| 8 | `code/UnityEngine_UI_dll.rpl` | 593,984 | `9a58448c1ca2725d` | Unity Technologies + GHS AOT | Restamped from `Cuphead_v130_decrypted/code/UnityEngine_UI_dll.rpl` (594,304 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + pure-Rust restamper |
| 9 | `code/System_Core_dll.rpl` | 401,792 | `f08a962904c6d982` | Novell/Mono + Unity/GHS AOT | Restamped from `Cuphead_v130_decrypted/code/System_Core_dll.rpl` (402,112 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + pure-Rust restamper |
| 10 | `code/Assembly-CSharp-firstpass_dll.rpl` | 339,311 | `c2dc1d8875f60fec` | Monomi Park / Unity Standard Assets (game code) | Full-AOT (`3,583/3,583` methods) via `mono-cross89` + `devkitPPC`/`wut` from PC v1.2.2 | **NO** | Compile locally from user's PC v1.2.2 `Assembly-CSharp-firstpass.dll` |
| 11 | `code/Mono_Security_dll.rpl` | 300,736 | `cbd2cf5002db253b` | Novell/Mono + Unity/GHS AOT | Restamped from `Cuphead_v130_decrypted/code/Mono_Security_dll.rpl` (300,992 B) | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump + pure-Rust restamper |
| 12 | `code/slime_wiiu.rpl` | 14,554 | `12a5a86c5b942ed3` | **Parhelio / Port Author (100% Original)** | Built from `tools/native-plugins/slime_wiiu.c` (`-DWIIU_NO_LOG`) with open-source `devkitPPC` + `wut` (39 exports, zero SDK/game bytes) | **YES** | Already 100% clean & hostable |
| 13 | `code/Logger_dll.rpl` | 5,172 | `c5c15f988d7267c4` | Monomi Park (game assembly) | Full-AOT (`17/17` methods) via `mono-cross89` + `devkitPPC`/`wut` from PC v1.2.2 `Logger.dll` | **NO** | Compile locally from user's PC v1.2.2 `Logger.dll` |
| 14 | `code/Assembly-UnityScript_dll.rpl` | 4,463 | `5bb47882686cda65` | Monomi Park (game assembly) | Full-AOT (`7/7` methods) via `mono-cross89` + `devkitPPC`/`wut` from PC v1.2.2 `Assembly-UnityScript.dll` | **NO** | Compile locally from user's PC v1.2.2 `Assembly-UnityScript.dll` |
| 15 | `code/cos.xml` | 4,169 | `28b387018e1ce822` | Clean XML manifest (Cafe OS schema) | Currently edited from Cuphead template (`argstr=Unity-master.rpx`, `max_codesize=09400000`) | **YES** | Generate cleanly from scratch in pure Rust (`slime_rancher.rs` / `wup_pack.rs`) |
| 16 | `code/app.xml` | 710 | `0ab03800f3f30a4d` | Clean XML manifest (Cafe OS schema) | Currently edited from Cuphead template (`title_id=0005000021000002`, `sdk_version=21301`) | **YES** | Generate cleanly from scratch in pure Rust |

---

### 3.2 `content/Data/Managed/` — 12 Files (`10,963,456` bytes)

| # | Relative Path | Exact Bytes | SHA-256 (first 16 hex) | Legal Owner(s) | Exact Provenance | Hostable? | Prerequisite for 100% Legal BYOA |
|---:|---|---:|---|---|---|:---:|---|
| 17 | `content/Data/Managed/Assembly-CSharp.dll` | 3,394,560 | `3d4c6119bd079823` | Monomi Park + Port Author (`SlimeWiiUHelper.cs`) | PC v1.2.2 `Assembly-CSharp.dll` rewritten via `RewriteSlimeWiiU.cs` | **NO** | Rewrite locally from user's PC v1.2.2 DLL (or apply clean IL-level patcher) |
| 18 | `content/Data/Managed/mscorlib.dll` | 2,515,456 | `ee7e7bd905096234` | Novell/Mono (MIT/X11) via Unity 5.6.5p4 Wii U | `Cuphead_v130_decrypted` `mscorlib.dll` stamped to Slime MVID `2D51870E-...` / v2.0.0.0 | **NO*** | User's Wii U Unity 5.6.5p4 donor (must match `mscorlib_dll.rpl` bit-for-bit metadata!) |
| 19 | `content/Data/Managed/UnityEngine.dll` | 1,358,336 | `9a8248cde0b27485` | Unity Technologies | **Byte-identical** to `Cuphead_v130_decrypted/content/Data/Managed/UnityEngine.dll` | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump |
| 20 | `content/Data/Managed/System.Xml.dll` | 1,233,408 | `0d8db63714065096` | Novell/Mono via Unity 5.6.5p4 Wii U | `Cuphead_v130_decrypted` stamped to Slime MVID `7ED30E8D-...` | **NO*** | User's Wii U Unity 5.6.5p4 donor (must match `System_Xml_dll.rpl`) |
| 21 | `content/Data/Managed/System.dll` | 1,072,640 | `7dfb5388e6a4a2d6` | Novell/Mono via Unity 5.6.5p4 Wii U | `Cuphead_v130_decrypted` stamped to Slime MVID `59F51C63-...` | **NO*** | User's Wii U Unity 5.6.5p4 donor (must match `System_dll.rpl`) |
| 22 | `content/Data/Managed/Assembly-CSharp-firstpass.dll` | 321,024 | `11c18d99688152c2` | Monomi Park / Unity Standard Assets | PC v1.2.2 DLL rewritten via `RewriteSlimeWiiU.cs` | **NO** | Rewrite locally from user's PC v1.2.2 DLL |
| 23 | `content/Data/Managed/Mono.Security.dll` | 291,328 | `8ce6a57cb6306e9f` | Novell/Mono via Unity 5.6.5p4 Wii U | `Cuphead_v130_decrypted` stamped to Slime MVID `DF4F2705-...` | **NO*** | User's Wii U Unity 5.6.5p4 donor (must match `Mono_Security_dll.rpl`) |
| 24 | `content/Data/Managed/System.Core.dll` | 267,264 | `8393497ffa1f7176` | Novell/Mono via Unity 5.6.5p4 Wii U | `Cuphead_v130_decrypted` stamped to Slime MVID `C39821BF-...` | **NO*** | User's Wii U Unity 5.6.5p4 donor (must match `System_Core_dll.rpl`) |
| 25 | `content/Data/Managed/UnityEngine.Networking.dll` | 253,952 | `40d978b09d93a976` | Unity Technologies | **Byte-identical** to `Cuphead_v130_decrypted/content/Data/Managed/UnityEngine.Networking.dll` | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump |
| 26 | `content/Data/Managed/UnityEngine.UI.dll` | 245,760 | `7d8093c850bd6d03` | Unity Technologies | **Byte-identical** to `Cuphead_v130_decrypted/content/Data/Managed/UnityEngine.UI.dll` | **NO** | User's legal retail Wii U Unity 5.6.5p4 donor dump |
| 27 | `content/Data/Managed/Logger.dll` | 6,144 | `48e4fa49f49ac35e` | Monomi Park | PC v1.2.2 `Logger.dll` rewritten via `RewriteSlimeWiiU.cs` | **NO** | Rewrite locally from user's PC v1.2.2 DLL |
| 28 | `content/Data/Managed/Assembly-UnityScript.dll` | 3,584 | `ca4fc31333c20b56` | Monomi Park | PC v1.2.2 `Assembly-UnityScript.dll` rewritten via `RewriteSlimeWiiU.cs` | **NO** | Rewrite locally from user's PC v1.2.2 DLL |

*\*Note: Although upstream Mono BCL source is MIT/X11, these 5 exact binaries were extracted from `Cuphead_v130_decrypted` and must match the donor BCL `.rpl` metadata/tokens exactly.*

---

### 3.3 `content/Data/Resources/`, `StreamingAssets/`, and Root Asset Files — 22 Files (`892,679,443` bytes)

| # | Relative Path | Exact Bytes | SHA-256 (first 16 hex) | Legal Owner(s) | Exact Provenance | Hostable? | Pure-Rust BYOA Feasibility |
|---:|---|---:|---|---|---|:---:|---|
| 29 | `content/Data/Resources/unity default resources` | 736,464 | `7dd7806107cb1032` | Unity Technologies (+ Monotype Arial font) | **Byte-identical** to `Cuphead_v130_decrypted/content/Data/Resources/unity default resources` | **NO** | Must come from user's legal retail Wii U Unity 5.6.5p4 donor dump |
| 30 | `content/Data/Resources/unity_builtin_extra` | 386,560 | `9bd103e5296437bd` | Unity Technologies + CafeGLSL/donor shaders | PC v1.2.2 `unity_builtin_extra` downgraded to 5.6.5p4 with Cuphead donor & CafeGLSL shaders | **NO** | Blocked by shader compilation (`CafeGLSL` / donor blobs) |
| 31 | `content/Data/sharedassets2.resource` | 476,324,288 | `29a78da0d9f20d43` | Monomi Park (audio recordings) | PC v1.2.2 FSB5 Vorbis -> Wii U hardware `GCADPCM` FSB5 (`convert_slime_audio.py` + `gcadpcm_enc.c`) | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy (FSB5 Vorbis decode + clean-room `GCADPCM` encoder in `slime_rancher.rs`) |
| 32 | `content/Data/level3` | 139,551,168 | `150743683b74dd72` | Monomi Park (world scene/meshes/colliders) | PC v1.2.2 `level3` downgraded 2017.1->5.6.5p4 + `merge_static_meshes.py` (2,988 batches) + `optimize_level3_world.py` | **NO** | **Viable in pure Rust** (SerializedFile + TypeTree + mesh merging) *except* embedded shader refs if any |
| 33 | `content/Data/sharedassets2.assets` | 134,928,240 | `dd5ea69d2c8a9917` | Monomi Park + CafeGLSL/donor shaders | PC v1.2.2 downgraded + inlined `.resS` textures (DXT1/DXT5/Crunch/BC7) + translated GX2 shaders | **NO** | Textures/meshes viable in pure Rust; **embedded Shader (ClassID 48) objects BLOCKED by CafeGLSL** |
| 34 | `content/Data/sharedassets3.assets` | 69,558,840 | `1d4d440b12a90643` | Monomi Park + CafeGLSL/donor shaders | PC v1.2.2 downgraded + inlined `.resS` textures + translated GX2 shaders | **NO** | Textures/meshes viable; **Shader objects BLOCKED by CafeGLSL** |
| 35 | `content/Data/sharedassets3.resource` | 24,544,512 | `46865ca48d0e090f` | Monomi Park (audio recordings) | PC v1.2.2 FSB5 Vorbis -> Wii U hardware `GCADPCM` FSB5 (`convert_slime_audio.py`) | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy |
| 36 | `content/Data/resources.assets` | 11,396,344 | `3cd05fbef9a988fd` | Monomi Park + AMD CAS (MIT) + CafeGLSL/donor shaders | PC v1.2.2 downgraded + injected `Hidden/WiiU/AMDCASUpscale` (PathID 53, compiled via CafeGLSL) | **NO** | **Shader objects BLOCKED by CafeGLSL** |
| 37 | `content/Data/StreamingAssets/credits` | 10,908,758 | `c676d3233ad286b9` | Monomi Park + CafeGLSL/donor shaders | PC v1.2.2 `UnityFS` AssetBundle downgraded to 5.6.5p4, `.resS` inlined, LZ4 packed | **NO** | Assets viable in pure Rust; **Shader objects BLOCKED by CafeGLSL** |
| 38 | `content/Data/sharedassets0.assets` | 8,018,464 | `941a17f96047703f` | Monomi Park + CafeGLSL/donor shaders | PC v1.2.2 downgraded + textures + shaders | **NO** | **Shader objects BLOCKED by CafeGLSL** |
| 39 | `content/Data/globalgamemanagers.assets` | 6,347,456 | `f0e17f96da457789` | Monomi Park + CafeGLSL/donor shaders | PC v1.2.2 downgraded + builtin/game shaders | **NO** | **Shader objects BLOCKED by CafeGLSL** |
| 40 | `content/Data/StreamingAssets/wiiu_pvs.bin` | 4,636,256 | `c7085f86ba41020c` | Derived from Monomi Park `level3` geometry (port algorithm `WPVS v2`) | Baked visibility grid (2 volumes, 12,742 cells, 2,757 batches) by `optimize_level3_world.py` | **NO*** | **100% VIABLE in pure Rust** directly from user's `level3` geometry (should be baked locally, not hosted) |
| 41 | `content/Data/level2` | 3,568,664 | `eced59347be1f587` | Monomi Park (MainMenu scene) | PC v1.2.2 `level2` downgraded 2017.1->5.6.5p4 | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy |
| 42 | `content/Data/sharedassets1.assets` | 1,537,624 | `1c92b949b8e4fa64` | Monomi Park | PC v1.2.2 downgraded + textures | **NO** | **Viable in pure Rust** (except any embedded shaders) |
| 43 | `content/Data/globalgamemanagers` | 151,024 | `327c7339ef2d8942` | Monomi Park + Unity PlayerSettings/QualitySettings | PC v1.2.2 downgraded + Wii U `PlayerSettings` merged from Cuphead donor | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy |
| 44 | `content/Data/level1` | 38,960 | `942c3c0ee1642e77` | Monomi Park | PC v1.2.2 downgraded 2017.1->5.6.5p4 | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy |
| 45 | `content/Data/level0` | 38,576 | `1f6934c2adcf60ac` | Monomi Park | PC v1.2.2 downgraded 2017.1->5.6.5p4 | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy |
| 46 | `content/Data/StreamingAssets/credits.manifest` | 5,711 | `882e9bfd0d6e5724` | Monomi Park | Copied verbatim from PC v1.2.2 `StreamingAssets/credits.manifest` | **NO** | **100% VIABLE** (copied directly from user's PC v1.2.2 copy) |
| 47 | `content/Data/StreamingAssets/StreamingAssets` | 1,375 | `8d18a5c4cc54dabe` | Monomi Park | PC v1.2.2 AssetBundle manifest downgraded to 5.6.5p4 | **NO** | **100% VIABLE in pure Rust** from user's PC v1.2.2 copy |
| 48 | `content/Data/StreamingAssets/StreamingAssets.manifest` | 134 | `81c50702e48dd615` | Monomi Park | Copied verbatim from PC v1.2.2 | **NO** | **100% VIABLE** (copied directly from user's PC v1.2.2 copy) |
| 49 | `content/Data/app.info` | 25 | `9c2af21148b42369` | Monomi Park (trivial text: `Monomi Park\nSlime Rancher`) | Copied verbatim from PC v1.2.2 | **NO** | **100% VIABLE** (copied directly from user's PC copy) |
| 50 | `content/Data/boot.config` | 0 | `e3b0c44298fc1c14` | Empty file (0 bytes) | Empty file | **YES** | Trivially generated (0 bytes) |

---

### 3.4 `meta/` — 7 Files (`7,086,041` bytes)

| # | Relative Path | Exact Bytes | SHA-256 (first 16 hex) | Legal Owner(s) | Exact Provenance | Hostable? | Prerequisite for 100% Legal BYOA |
|---:|---|---:|---|---|---|:---:|---|
| 51 | `meta/bootSound.btsnd` | 2,906,732 | `646b01a4953cc1a4` | **Nintendo** (standard Wii U Menu boot sound) | Copied from `tools/wiiu_default_bootSound.btsnd` | **NO** | Replace with clean pure-Rust `BTSND` v2 generated from user's PC Slime Rancher MainMenu music (or original synth chime) |
| 52 | `meta/bootTvTex.tga` | 2,764,844 | `42e5bfe397c68de2` | Monomi Park (derived artwork) | 1280×720 24-bit TGA2 composited from PC `sharedassets0.assets` `loading_bg` + `sharedassets1.assets` `logoTitle` | **NO** | **100% VIABLE in pure Rust** from user's PC textures (`write_wiiu_tga` in `slime_rancher.rs`) |
| 53 | `meta/bootDrcTex.tga` | 1,229,804 | `506fa40a101c6e80` | Monomi Park (derived artwork) | 854×480 24-bit TGA2 composited from PC `loading_bg` + `logoTitle` | **NO** | **100% VIABLE in pure Rust** from user's PC textures |
| 54 | `meta/bootMovie.h264` | 80,696 | `069fd8c5713f4b23` | **Nintendo** (Wii U SDK default boot movie) | **Byte-identical** to `Cuphead_v130_decrypted/meta/bootMovie.h264` | **NO** | Replace with clean original open-source minimal H.264 stream (or user's retail Wii U donor) |
| 55 | `meta/iconTex.tga` | 65,580 | `20da6f9602e00fef` | Monomi Park (promotional artwork) | 128×128 32-bit TGA2 resized from `tools/slime-icon-src.jpg` | **NO** | **100% VIABLE in pure Rust** by compositing `iconSlimePink` directly from user's PC `sharedassets2.assets` |
| 56 | `meta/bootLogoTex.tga` | 28,604 | `91b63d9c03f7f915` | **Nintendo** (Wii U SDK default boot logo) | **Byte-identical** to `Cuphead_v130_decrypted/meta/bootLogoTex.tga` (170×42 32-bit TGA2) | **NO** | Replace with clean original 170×42 TGA2 ("Parhelio" / blank) |
| 57 | `meta/meta.xml` | 9,781 | `7bdc571973ec2f61` | Clean XML metadata (Cafe OS schema) | Region-free (`FFFFFFFF`), `Title ID = 0005000021000002`, `WUP-P-SLIM`, `drc_use = 1` | **YES** | Generate cleanly from scratch in pure Rust (`slime_rancher.rs`) |

---

## 4. Complete Inventory of Custom Wii U Scene, World, Shader, Audio & Code Modifications (100% Original Engineering — Must Be Preserved)

Even though Slime Rancher Wii U is currently **Case B (blocked by proprietary Unity 5.6.5p4/Cafe SDK runtime, CafeGLSL shader compiler, and external Mono AOT toolchain)**, **~22,000+ lines of 100% original Wii U port engineering** live in `slime-wiiu-sprint/tools/`. Every single custom scene, world, runtime, shader, audio, and RPX modification below MUST be preserved in any future legal BYOA build pipeline so zero port engineering is lost:

| Component / Source File | Size / Lines | SHA-256 (16 hex) | Legal Ownership | Exact Custom Wii U Modifications Preserved |
|---|---:|---|---|---|
| `tools/slime-compat/SlimeWiiUHelper.cs` | 307,347 B / 7,071 L | `122c7b902c30a9c7` | **100% Original (Port Author)** | 11 injected runtime classes: `WiiUInControlDevice` (GamePad + Pro Controller driver, software `vp_Utility.LockCursor`, `UsingGamepad`), `WiiUSlimeRuntime` (**independent 854×480 GamePad Live Map** on Display 1 via Layer 30 isolation + 1024×576 RT + 3/15 Hz demand blit + touch routing + `MouseBindingSource` lock; 2-stage `FastLoadWorldScene` OOM prevention; Dynamic 40/35/30 Hz PhysX governor w/ `maximumDeltaTime=0.035f`; `AchievementsUI` `Image.Type.Filled` replacing 57 stencil masks; `WiiUFrozenBgCanvas`; `OptionsUI` navigation + toggle event fix; `SavedGame.PushActorData` wild-actor pruning; zero-`FindObjectsOfType` preregistration; `WPVS v2` runtime culler; Core 2 SIMD P/Invoke bridge), **`WiiUAMDCAS` + `WiiUCasPresentBlit` (OnscreenTV-CAS** 1024×576/1152×648/1280×720 DRS suspended in MainMenu/House/Chat/Sleep/Credits to fit 32 MB MEM1 eDRAM), `WiiUDrcBlit`, `WiiUFastLocalization`, `WiiUFileOps` (`/$SAVE` `FileStream` copy/move + `FlushQuota(FSRetFlag.All)`), `WiiUInputFieldGate` (SWKBD gate), `WiiUFastRuntime` (`FaceMainCameraCached`, particle caps, `SetOpacity` dirty-check, `PuddleSlimeScoot` exemption, `WiiU_RubberBoneStep4` bridge), `WiiUFastTween`, `WiiUDiag`. |
| `tools/slime-compat/RewriteSlimeWiiU.cs` | 270,066 B / 4,184 L | `45c50de120263195` | **100% Original (Port Author)** | Mono.Cecil IL rewriter bridging Unity `2017.1.3f1 -> 5.6.5p4`: `InvalidDataException -> IOException`, `UnityEngine.Analytics` stub, `ScreenCapture` no-op, strips `MantisConnect`/`System.Web.Services`, disables Steam/Discord/GifRecorder/NativeInput/XInput, redirects `Environment.ProcessorCount`, disables `RenderTexture.useMipMap`, clones all 11 `SlimeWiiUHelper` classes into `Assembly-CSharp.dll`, hooks `GameContext.Awake`/`InputManager.SetupInternal`/`FileStorageProvider`/`CreditsUI`/`SECTR_AudioSystem`/`LandPlot.Awake`/`Gadget.Awake`/`PooledSceneParticle.InitParticle`, and runs `DevirtualizeGenericVirtualCalls` (prevents PPC Full-AOT IMT traps). |
| `tools/native-plugins/slime_wiiu.c` + `exports.def` -> `code/slime_wiiu.rpl` | 48,156 B / 1,306 L (RPL: 14,554 B) | `321cc02f59c5e4af` (RPL: `12a5a86c5b942ed3`) | **100% Original (Port Author, `devkitPPC` + `wut`)** | 39-export native PowerPC 750CL Paired-Singles SIMD (`-Wa,-m750cl`) Cafe OS plugin (`-DWIIU_NO_LOG` strips all `FS*`/`OSReport`, only 11 `coreinit` thread/time/barrier imports): Core 2 worker `SlimeSpatialC2` (priority 20 < `AxTunnel` priority 1) computing frustum/distance/hysteresis for 512 actors using `psq_l`/`ps_sub`/`ps_mul`/`ps_madd`/`ps_sum0` + `frsqrte` (`ppc_rsqrtf`) + `dcbt` via lock-free double-buffered `GCHandle` P/Invoke; `WiiU_RubberBoneStep4` 4-bone slime spring-damper physics (eliminates 56 cross-RPL PLT calls/slime); `OSGetSystemTime` (~5 ns) zero-alloc U/R/W profiler. |
| `tools/merge_static_meshes.py` | 111,719 B / 2,569 L | `a2b673df4722cfa3` | **100% Original (Port Author)** | Offline `level3` static mesh batcher: merges `26,280` MeshRenderers into `2,988` `WiiUBatch_level3_*` batches (`102.4 MB`) across Ranch/Reef/Moss/Quarry/Ruins/Desert/Mochi/Ogden/Wilds/Valley/Sea/Oasis/Upgrades; preserves `Recolorizer` (Ranch Chroma packs) and per-Oasis root hierarchy (`Oasis::Awake()` bloom); excludes `landPlot`/`patchEmpty`/`Build Sites`; collapses `2,282` `GrassLOD` (-> LOD3 Layer 24) and `1,498` `RuinArchLOD` (-> LOD2); Float16 VBO quantization (`4f16` Normal/Tangent, `2f16` UV) + Tom Forsyth 32-entry vertex cache optimization; prunes `22,401` leaf GOs + `8,483` MF/MR pairs (`106,570` total objects pruned, `5.46 MB` reclaimed, zero dangling PathIDs). |
| `tools/optimize_level3_world.py` | 33,092 B / 778 L | `eac038d829b2299d` | **100% Original (Port Author)** | Offline `level3` world optimizer & **`WPVS v2` occlusion baker**: (1) Primitive collider substitution (convex props only; mountains/cliffs untouched): `424` foliage `MeshCollider`s disabled, `1,229` -> `SphereCollider`, `2,873` -> `BoxCollider`, `4,526` `MeshCollider`s deleted (`566,802` physics triangles saved); (2) Pure-visual layer culling (`Camera.layerCullDistances`): `16,209` MRs -> Layer 24 (`68 m`), `9,308` MRs -> Layer 25 (`145 m`); (3) **Dual-Volume `WPVS v2` (`StreamingAssets/wiiu_pvs.bin`, `4,636,256` bytes)**: Volume 0 Ground (`10,219` cells, `31.1%` occluded) + Volume 1 Glass Desert (`2,523` cells, `33.3%` occluded) = `12,742` cells across `2,757` batches (`31.5%` average occlusion). |
| `tools/convert_slime_assets.py` | 116,157 B / 2,497 L | `f6d144ee493e12ba` | **100% Original (Port Author)** | 25-ClassID Unity `2017.1.3f1 -> 5.6.5p4` TypeTree downgrade; `.resS` texture/cubemap inlining; straight-alpha mip resize (`_resize_rgba_straight` fixing `objWoodKit01` artifacts); Crunch/BC7/BC6H -> Wii U DXT1/DXT5/RGBA32 with VRAM caps; `LayoutElement` `m_LayoutPriority` strip (`61`); `Animator` culling (`292` culled, `6` UI kept); `PlayerSettings`/`QualitySettings` Wii U tuning (`1280×720`, `antiAliasing=0`, `vSyncCount=1`, `gpuSkinning=False`). |
| `tools/extract_slime_shaders.py` + `aotbuild/shader-port/amdcas/luma_cas.frag` | 120,740 B / 1,913 L + 1,647 B / 47 L | `023e5aa320b5e804` / `1da4da716481f6e4` | **100% Original + MIT AMD CAS** | DX11 -> HLSLcc GLSL extraction + Latte GX2 shader fixes: Reversed-Z clip-space fog decode fix (`80` VS + `856` PS), `Ocean Water Low` `GrabPass` removal, ShaderForge 2-octave fBM loop unrolling, `SR/Slime/Splat` tangent synthesis + `textureLod(..., 0.0)`, triplanar distance fade, `gl_FrontFacing` rewrite, and single-pass 5-tap Luma **OnscreenTV-CAS** shader (`luma_cas.frag` -> `Hidden/WiiU/AMDCASUpscale`, PathID 53 in `resources.assets`, ~26 -> ~11 VLIW5 bundles). |
| `tools/convert_slime_audio.py` + `tools/gcadpcm_enc.c` | 21,472 B / 556 L + 21,864 B / 660 L | `1ff45d3d244964bc` / `5128ade874c36781` | **100% Original (Port Author)** | 583/583 AudioClips transcoded to Wii U hardware AX DSP **`GCADPCM`** (`FSB5` mode=6, `CHUNK_DSPCOEFF` type=7 46B/ch BE, 2-byte stereo interleave, `m_CompressionFormat=8`, `m_LoadType=0`): short 3D SFX at `24 kHz Mono`, music/UI/ambience at `48 kHz`, `128 KB` streaming threshold, contiguous MainMenu boot-preload layout at offset 0 of `sharedassets2.resource`. *(Already ported to pure Rust in `slime_rancher.rs`!)* |
| `tools/patch_slime_rpx.py` | 6,688 B / 143 L | `557d142a76e7fa75` | **100% Original (Port Author)** | Console `Unity-master.rpx` patch: **`AX_DRC_MIX_PATCH`** (`VA 0x0465D2AC`: `41 82 00 08 -> 60 00 00 00` `nop` in `FMOD::ChannelWiiU::updateMix` so 100% hardware AX DSP audio outputs to TV + GamePad DRC), keeps stock PhysX 3.3 `SqAABBTree` BVH (no `--cemu-bucket-pruner`), keeps `IsDRCBufferDisabled = 0` (`VA 0x1027CEEE`) for independent 854×480 GamePad live map, recomputes `SHT_RPL_CRCS`. *(Already ported to pure Rust in `slime_rancher.rs`!)* |
| `tools/mono-toolchain/tools/mono-pack/expand_mscorlib_trampolines.py` | 10,416 B / 247 L | — | **100% Original (Port Author)** | Expands Wii U `mscorlib_dll.rpl` Full-AOT trampoline tables (`1024/1024/128` -> `4096` specific / `4096` static RGCTX / `4096` IMT thunks) + `.bss` GOT slots + `.fexports`/`.rela.fexports`/`.symtab`/`SHT_RPL_FILEINFO`/`SHT_RPL_CRCS`. |

---

## 5. Concrete Roadmap to Achieve 100% Legal BYOA in the Future

If Parhelio wishes to legally support Slime Rancher Wii U in a future release, **every single one** of these 4 steps must be completed:

1. **Retail Wii U Unity 5.6.x Donor Migration (Unblocks Blocker #1):**
   - Identify a **commercially sold retail Wii U eShop/disc title** compiled on Unity `5.6.5p4` (or port the offsets/ABI to a verified retail Unity 5.6.x Wii U title).
   - Require the user to supply BOTH their own PC Slime Rancher copy AND their own legal dump of that retail Wii U Unity donor title (supplying `Unity-master.rpx`, the 8 BCL/Unity `.rpl`s, the 8 BCL/Unity `.dll`s, and `Resources/unity default resources`).
   - Replace hardcoded VA `0x0465D2AC` in `patch_slime_rpx.py` with signature-matched pure-Rust patching (already prototyped in `launcher/src-tauri/src/byoa/games/slime_rancher.rs`).
2. **Open-Source GX2 R600 Shader Compiler (Unblocks Blocker #3):**
   - Build a clean open-source DXBC/GLSL -> R600/TeraScale 2 (`GX2VertexShader`/`GX2PixelShader` + Unity `0xCAFEEFAC`) compiler (e.g., based on Mesa's MIT-licensed R600/NIR backend, compiled as a clean library or pure-Rust rewrite) so the 247 PC shaders compile locally without `Cemu.app` or Nintendo's `glslcompiler_mrt.rpl`.
3. **Local Open-Source Mono Full-AOT Compilation (Unblocks Blocker #2):**
   - Package a clean, open-source cross-platform local build pipeline (open-source `RewriteSlimeWiiU.cs` + `SlimeWiiUHelper.cs` + cross-compiled native macOS/Windows/Linux builds of open-source Mono 2.8 `mono-cross89` [LGPLv2.1/MIT] + open-source PPC assembler/RPL linker) — OR port the Mono IL->PPC AOT emitter to Rust. Note that **Zero** proprietary SDK code is needed here because `mono-cross89` is open-source Mono 2.8!
4. **PC Version Support (`v1.4.3` / Unity `2019.4.29f1` OR Steam Legacy Depot `433342` Guide):**
   - Either document how legitimate Steam owners legally download legacy `v1.2.2` (Steam depot `433342`) via Steam's official console, OR update `RewriteSlimeWiiU.cs` and `convert_slime_assets.py` to support modern `v1.4.3` (`Unity 2019.4.29f1`, `SerializedFile v21`, `MonoBleedingEdge`).
5. **Clean-Room Replacement of the 3 Nintendo SDK Meta Files:**
   - Generate `bootLogoTex.tga` (170×42 clean original TGA2), `bootMovie.h264` (clean minimal H.264), and `bootSound.btsnd` (converted in pure Rust from user's PC Slime Rancher audio or original chime).

---

## 6. What Is Implemented Today in `launcher/src-tauri/src/byoa/games/slime_rancher.rs`

Per Case B rules (zero copyrighted bytes, 100% pure Rust, zero external tools, 100% honest user feedback):

1. **Pure-Rust PC Copy Validator & Deep Inspector** (supports unpacked Steam/GOG folder, `.zip`, and **GOG Inno Setup `5.6.2 (u)` `.exe`** directly in pure Rust using `crc32fast` + `lzma-rust2` + `flate2`):
   - Verifies `SlimeRancher_Data/app.info` (`Monomi Park / Slime Rancher`), parses Unity `SerializedFile` header (`v15`/`v17`/`v21`/`v22`, endianness, exact `unity_version` string, `bundleVersion`), parses PE/CLI ECMA-335 `#GUID` stream for exact `Assembly-CSharp.dll` MVID, and computes SHA-256.
   - Accurately distinguishes:
     - **Authentic `v1.2.2` (`Unity 2017.1.3f1`, `SerializedFile v17`, MVID `90AFA105-7511-4B87-AB5F-CAED38CC3435`)** -> Valid PC copy, honestly surfaces the 3 legal/SDK blockers preventing automated WUP generation.
     - **Authentic `v1.4.3` (`Unity 2019.4.29f1`, `SerializedFile v21`, `UnityPlayer.dll`/`MonoBleedingEdge`, GOG ID `1459259227`)** — *verified directly against `slime_rancher-gog.exe`* -> Recognized as authentic Slime Rancher `v1.4.3`, clearly marked **version-incompatible** (requires `v1.2.2`) AND surfaces the legal/SDK blockers.
     - **Early Access `v0.2.2` (`Unity 5.2.2f1`, `SerializedFile v15`)** -> Recognized as incompatible early build.
2. **Clean-Room Pure-Rust Wii U Building Blocks (Zero Copyrighted Bytes, Unit-Tested):**
   - **Pure-Rust Wii U `GCADPCM` (4-bit Nintendo DSP-ADPCM) Encoder + `FSB5` Mode-6 Container Builder** (clean-room Rust port of `tools/gcadpcm_enc.c` + `convert_slime_audio.py`, verified with exact round-trip decoder SNR tests).
   - **Pure-Rust Wii U `meta.xml` / `app.xml` / `cos.xml` + TGA 2.0 + `BTSND` v2 Generators** matching Cafe OS specs (`0005000021000002`, `WUP-P-SLIM`, `max_codesize = 09400000`, region-free `FFFFFFFF`, `drc_use = 1`).
   - **Pure-Rust Wii U Unity 5.6.5p4 Donor RPX Inspector & 4-Byte `AX_DRC_MIX_PATCH` Patcher** (inspects a user-supplied `Unity-master.rpx`, checks `5.6.5p4` engine string, verifies VA `0x0465D2AC`, and updates `SHT_RPL_CRCS` cleanly).
