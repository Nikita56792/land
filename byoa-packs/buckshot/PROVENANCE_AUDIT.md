# Buckshot Roulette Wii U (Build 127 / v55) — Byte-Level Legal Provenance & BYOA Audit

**Audited Release:** `OpenBuckshotRoulette_WiiU` Build 127 / Title Version 55 (`2026-12-07_Build127_v55`)  
**Title ID:** `000500001337B001` · **Product Code:** `WUP-P-OBR0`  
**Live Shipped Reference Artifacts (READ-ONLY audited):**
- `BuckshotRoulette.wuhb`: `318,170,452` bytes (SHA-256 `0c51a1ff76119ea8eb87c22bff1385ea16115233e9a1e6b7f21e841a7d48efa4`)
- `BuckshotRoulette_WiiU-WUP.zip`: `328,669,820` bytes (17 files, 9 encrypted `.app` contents, 472 verified payload files)
- Decrypted title root: `/Users/nikitasyzdykov/Kraken Disk/Downloads/openbr-wiiu-work/build/title/OpenBuckshotRoulette_WiiU/`

---

## 1. Executive Legal Verdict (Zero Loopholes, Honest Engineering)

Parhelio's BYOA rule is absolute: **zero third-party copyrighted assets, zero copyrighted derivative code, zero proprietary SDK/retail donor files, and zero fake "encrypted asset" loopholes may ever be hosted on Parhelio servers.**

Our byte-level audit of all **472 files** in Build 127 v55 proves:

1. **98.6% of the title (`313.8 MB` of `318.2 MB` WUHB)** is Mike Klubnika / Critical Reflex game content (audio, textures, 3D meshes, skins, fonts, scenes, animations, localization, game balance JSON, title art/music). **100% of this content MUST be extracted and converted locally on the user's PC from their own legally owned Steam / itch.io copy of *Buckshot Roulette* using our pure-Rust converter (`byoa/games/buckshot.rs`)** — zero bytes hosted on Parhelio servers.
2. **🚨 GENUINE LEGAL WALL #1 — `code/game.rpx` (`openbr_wiiu.rpx`, `4,156,605` bytes) CANNOT be hosted as-is on Parhelio servers:**
   - Measuring all compiled ELF object files (`build/CMakeFiles/openbr_wiiu.dir/src/**/*.o`):
     - **`ports/wiiu/src/generated/*.cpp` (196 TUs):** **`6,980,004` B `.text` + `365,720` B `.rodata` = `7,345,724` B (70.6%)** — direct 1:1 mechanical transpilation (`tools/wiiu_port/gd_to_cpp_transpiler.py`) of Mike Klubnika's **218 `.gd` scripts (`845,803` bytes)** (`scripts/*.gd`, `multiplayer/scripts/*.gd`), preserving variable names, timers, branches, animation names, and dialogue/audio identifiers verbatim.
     - **Hand-written Wii U C++20/GX2/AX/WUT engine (17 TUs):** **`2,725,132` B `.text` + `335,151` B `.rodata` = `3,060,283` B (29.4%)** — 100% original clean-room runtime.
     - Additionally, `openbr_wiiu.rpx` embeds `ports/wiiu/src/ui/font_embedded.cpp` (`49,206` bytes rasterized from `DOTMATRI.TTF`) and `ports/wiiu/src/gfx/runtime_post_source.h` (translated from `vignette.gdshader` and `posterization test.gdshader`).
   - **Legal reality:** Compiling/transpiling copyrighted GDScript into PowerPC machine code produces a **copyrighted derivative work**. Neither hosting `openbr_wiiu.rpx` verbatim nor "encrypting/XOR-delta-ing" it against `.pck` is legal.
   - **Clean-room engineering path to unblock Parhelio-hosted `game.rpx`:**
     - **Option A (Recommended — Clean-Room GDScript VM):** Strip `ports/wiiu/src/generated/` from `openbr_wiiu.rpx`, replace `font_embedded.cpp` with a CC0/public-domain 8×8 VGA bitmap font, remove `runtime_post_source.h` (use clean-room GX2 post shaders), and embed a clean-room GDScript 4 interpreter/bytecode VM inside the 29.4% Wii U C++ engine that executes `.gd` / `.gdc` scripts extracted locally from the user's own `Buckshot Roulette.pck` into `content/scripts.pack`.
     - **Option B (Clean-Room Gameplay Reimplementation):** Clean-room rewrite of the gameplay controllers in C++ without mechanical transpilation of `.gd` sources.
     - **Meanwhile in `byoa/games/buckshot.rs`:** We ship **zero** tainted RPX in `byoa-packs/buckshot/`, report this blocker transparently in `InputInspection.legal_blockers`, AND provide a clean **optional local `.rpx` hook** (`ctx.extra_paths` / `ctx.extra_sources`) so developers or users who compile `openbr_wiiu.rpx` locally (or future builds once a clean-room RPX ships) immediately produce verified `.wuhb` / WUP / Decrypted Cemu bundles!
3. **🚨 GENUINE LEGAL WALL #2 — `ports/wiiu/packaging/` Donor Files:**
   - `app.xml.in`, `cos.xml.in`, and `meta.xml.in` were copied from a **Subnautica Wii U** template (`WUP-P-SUBN`, `Unity-master.rpx`, `Unknown Worlds`).
   - `bootLogoTex.tga` (`28,604` B) and `bootMovie.h264` (`80,696` B) were copied verbatim from that donor package.
   - **Resolved in BYOA:** `byoa-packs/buckshot/` and `buckshot.rs` generate **100% clean-room Parhelio XMLs** (`000500001337B001`, `WUP-P-OBR0`, v55, zero Subnautica strings), omit donor `bootLogoTex.tga` / `bootMovie.h264` completely (Aroma `.wuhb` never uses them; WUP `wup_pack.rs` handles optional boot media cleanly), and synthesize `iconTex.tga`, `bootTvTex.tga`, `bootDrcTex.tga`, and `bootSound.btsnd` locally from the user's PC copy.
4. **✅ LEGAL WALL #3 — RESOLVED via Clean-Room GLSL Rewrites (All 28 `.gsh` Shaders Now Clean-Room):**
   - **22 `.gsh` shaders** were already 100% clean-room original Wii U GX2 shaders (`mesh.gsh`, `ui.gsh`, 14× `native-mesh*.gsh`, 2× `native-ui*.gsh`, `native-sky.gsh`, `native-sky-copy.gsh`, `native-post-native-envonly.gsh`, `native-post-cas-light-envonly.gsh`).
   - **6 previously excluded `.gsh` shaders** (`native-post-native.gsh`, `native-post-cas.gsh`, `native-post-cas-light.gsh`, `native-procedural-sky.gsh`, `native-lobby-bleed.gsh`, `native-lobby-grain.gsh`) originally derived from PC `.gdshader` files (`vignette.gdshader`, `posterization test.gdshader`, `mp_shader_sky.gdshader`, `vhs_shader.gdshader`, `vhs3.gdshader`).
   - **Clean-room replacement shipped in `byoa-packs/buckshot/shaders/`:** Rewritten from scratch in GLSL `#version 450` strictly against the C++ UBO/sampler ABIs in `gx2_renderer.h` (`PostUniforms`, `SkyUniforms`, `LobbyUniforms`) plus MIT AMD FidelityFX CAS (`ffx_a.h` + `ffx_cas.h`), compiled with CafeGLSL `--uniform-mode block`, verified R700-safe (`ps_stack=0`, zero `ELSE`, zero UBO `VFETCH`), so **all 26 `native-*.gsh` precompiled pairs (+2 legacy = 28 `.gsh`)** ship cleanly with zero fallback to `glslcompiler.rpl`!

---

## 2. Complete 472-File Provenance & Conversion Table

| Title Path | Size | Files | Format / Endianness | Source Provenance | BYOA Strategy |
|---|---:|---:|---|---|---|
| `content/assets/audio/**/*.wav` | 129.0 MB | 327 | RIFF WAVE Microsoft 4-bit IMA-ADPCM (`0x0011`, `blockAlign=1024`; 311 × 44.1kHz stereo, 16 × 22.05kHz mono) | Mike Klubnika PC `.ogg`/`.wav` (`.oggvorbisstr`/`.sample` in `.pck`) | **Pure-Rust converter** (`symphonia` → resample → IMA-ADPCM WAV + PCM16 guard) |
| `content/assets/textures.pack` | 96.0 MB | 1 (422 entries) | `OBPK v2` BE + 4B-aligned raw LZ4 (`302 GXT1` [187 BC1, 41 BC3, 74 RGBA8], `70 .bmp`, `50 .tga`) | Mike Klubnika `.ctex` (`GST2`) / `.png` / `.jpg` | **Pure-Rust converter** (`.ctex` zero-loss DXT1/DXT5 passthrough + pure-Rust WebP/PNG→BC1/BC3/RGBA8 `GXT1` + `OBPK v2` LZ4) |
| `content/assets/meshes.pack` | 32.0 MB | 1 (1,944 entries) | `OBPK v2` BE + LZ4; `.mesh` BE (36B `Vertex`, `u16` indices, texture tail) | Mike Klubnika `.glb`/`.tscn`/`.scn` + cup vertex AO bake | **Pure-Rust converter** (`.glb` + `.tscn` parser → `.mesh` + cup self-shadow bake + `OBPK v2`) |
| `content/assets/fonts.pack` | 16.0 MB | 1 (108 entries) | `OBPK v2` BE + LZ4 (`54 .fontatlas` UTF-8 + `54 OBR8` BE R8 alpha) | Bundled PC `.ttf`/`.otf` (`.fontdata` `RSCC` Zstd in `.pck`) | **Pure-Rust converter** (`ruzstd` + `fontdue` rasterizer + SHA-256 glyph dedup + shelf pack → `OBR8` + `.fontatlas`) |
| `content/scenes/*.blayout`, `*.bautoplay`, `prefabs.json` | 12.0 MB | 75 (37+37+1) | `OBL1` BE `.blayout`, `OBA1` BE `.bautoplay`, JSON | Mike Klubnika `.tscn`/`.scn` + declarative Wii U overlays | **Pure-Rust serializer & overlay engine** (`wiiu_overrides.json` applied deterministically!) |
| `content/assets/skins.pack` | 11.0 MB | 1 (153 entries) | `OBPK v2` BE + LZ4; `SKN1` BE (4 or 8 bone influences) | Mike Klubnika skinned meshes (`dealer head rigged1` excluded) | **Pure-Rust `SKN1` encoder + `OBPK v2` packer** |
| `meta/` | 7.7 MB | 7 | TGA 2.0 (`iconTex` 128² BGRA32, `bootTvTex` 1280×720 BGR24, `bootDrcTex` 854×480 BGR24), `bootSound.btsnd` (48kHz stereo PCM16BE), `meta.xml` | Game art/audio + tainted Subnautica XML/`bootLogoTex`/`bootMovie` | **Clean-room XMLs** + **pure-Rust TGA 2.0 & BTSND generator** from user's PC copy media |
| `code/game.rpx` | 4.15 MB | 1 | Wii U RPX (PowerPC ELF zlib sections) | **70.6% transpiled `.gd` scripts (`src/generated/`)** + 29.4% clean-room C++ engine | **BLOCKED (Legal Wall #1)** — excluded from `.ppack`; optional user-supplied local `.rpx` hook supported |
| `code/app.xml`, `code/cos.xml` | 4.6 KB | 2 | UTF-8 XML | Tainted Subnautica template | **100% clean-room generated** in `.ppack` & `buckshot.rs` |
| `content/assets/avatars/*.tga` | 780 KB | 3 | 256×256 BGRA32 TGA 2.0 (`mp_avatar_head_{2,3,4}.tga`) | Rendered from MP player head meshes | **Derived locally** from user's PC copy (never hosted) |
| `content/assets/fonts_test/` | 308 KB | 3 | Unused test fontatlas/tga | Unused debug relic | Omitted cleanly |
| `content/localization/*.loc` | 216 KB | 17 | **`BRLOC1` LITTLE-ENDIAN** (17 locales, 247 keys) | Mike Klubnika `multiplayer24` + `Sheet47` + Wii U `VIBRATION` row | **Pure-Rust converter** (`.csv` + `.translation` `OptimizedTranslation` + SMAZ) — **100% bit-exact SHA-256 verified!** |
| `content/shaders/*.gsh` + `clean-shaders.json` | ~180 KB | 30 | Nintendo GFD (`Gfx2`/`BLK{`) CafeGLSL R700 shaders | **22 clean-room GX2 shaders** + **6 clean-room GLSL rewrites** | **All 28 clean-room `.gsh` + manifests hosted in `.ppack`** |
| `content/ui/font.bmp` | 49 KB | 1 | 128×128 24-bit RGB BMP (16×16 8×8 cells on `#FF00FF`) | Rasterized from `DOTMATRI.TTF` | **Pure-Rust `fontdue` rasterizer** from user's `DOTMATRI.TTF` |
| `content/resources/default_gambling.json` | 2.7 KB | 1 | UTF-8 JSON | Mike Klubnika round balance table | **Direct extract** from user's PC copy (**100% bit-exact SHA-256 verified!**) |
| `content/assets/licenses/FidelityFX-CAS.txt` | 1.3 KB | 1 | MIT License text | AMD FidelityFX CAS (MIT) | **Hosted in `.ppack`** |
| `content/wiiu_content_bundle.txt` | 0.2 KB | 1 | UTF-8 JSON metadata | Clean-room Wii U port manifest | **Generated in pure Rust** |

---

## 3. Preserving All Wii U-Specific Modifications (3-Layer Delta)

Auditing `OpenBuckshotRoulette-main` against vanilla Steam PC `Buckshot Roulette.pck` revealed a **3-layer stack**:
1. **Vanilla Steam PC `Buckshot Roulette.pck`** (Mike Klubnika, Godot 4.x)
2. **Upstream 1503Dev `OpenBuckshotRoulette`** (added Android/FPS/update UI nodes plus `text_env_filter`, `Checkbox_EnvFilter`, `credits_main OpenBR`, `Label_JoinGame`, `Label_Test`)
3. **Nikita56792 Wii U Port** (hides almost all 1503Dev nodes, **repurposes `text_env_filter` + `Checkbox_EnvFilter` into the Wii U `VIBRATION` toggle**, replaces `credits_main OpenBR` with Wii U port credits, adds `VIBRATION` across 17 locales in `Sheet47.csv`, applies `--scale-from-960` `4/3` UI scaling to `multiplayer/*`, bakes ray-traced soft shadows + contact AO into `backroom visual parent/cup` vertex colors, excludes `dealer model parent/dealer head rigged1/*` from `.skin` export, preserves `material_override` on `menu.tscn` & `*/shotgun cut segment`, renders 3 MP avatars `mp_avatar_head_{2,3,4}.tga`, and runs full dual-screen TV+GamePad 1v1 multiplayer + Wii Remote speaker + VPAD/WPAD rumble + `nn::act` Mii profiles + `nn::swkbd` in the Wii U C++ engine).

Every single asset/scene/localization/mesh/texture/font/audio/packaging Wii U modification is captured declaratively with **zero copyrighted bytes** in [`wiiu_overrides.json`](file:///Users/nikitasyzdykov/Desktop/reallanding/byoa-packs/buckshot/wiiu_overrides.json) and applied deterministically by `launcher/src-tauri/src/byoa/games/buckshot.rs`.

---

## 4. Clean-Room `.ppack` Contents (`buckshot-wiiu-clean-v55.ppack`)

Hosted on Parhelio mirrors (`Cloud.ru` + `Cloudflare R2`) and verified by SHA-256:
- `manifest.json` (Parhelio `PatchPackManifest` v1)
- `wiiu_overrides.json` (all clean declarative Wii U scene/localization/mesh/texture/font/audio rules)
- `clean/code/app.xml`, `clean/code/cos.xml`, `clean/meta/meta.xml` (100% clean-room Parhelio XMLs)
- `clean/content/assets/licenses/FidelityFX-CAS.txt` (MIT)
- `clean/content/shaders/` (**ALL 28 verified clean-room GX2 `.gsh` shaders**: 22 original + 6 clean-room GLSL replacements, plus `clean-shaders.json` & `native-shaders.json`)
- **Copyrighted third-party bytes inside `.ppack`: `0` bytes.**
