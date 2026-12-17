# Minecraft: Wii U Edition (DualScreen Co-op v688) — BYOA Provenance & Legal Verification Report

**Patch Pack:** `minecraft-dualscreen-v688.ppack` (`9,387,174` bytes / `8.95 MiB`)
**SHA-256:** `aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6`
**Target Release:** Minecraft: Wii U Edition — DualScreen Co-op · RedHills C++ · 1080p AMD CAS · Update v688

---

## 1. Executive Summary

This BYOA patch pack transforms the user's own legitimate retail copy of **Minecraft: Wii U Edition (Base + Update v688 — EUR `AUMP`, USA `AUME`, or JPN `AUMJ`)** into the full DualScreen Co-op build (both Aroma `.wuhb` and WUP Installer folder/package), preserving **100% of Parhelio's custom Wii U modifications** (DualScreen TV 1080p + GamePad 480p co-op, AMD CAS `gPixelShaderGammaCAS` sharpening shader, scaled GamePad touch UI, Core 2 AX audio routing, standalone WUP region-free XML patches) while hosting **ZERO Mojang/4J/Nintendo game assets, metadata, compiled GX2/FFL shaders, or crypto/NEX keys**.

---

## 2. File-by-File Comparison: Live DualScreen Build vs Retail v688

Every file in the proven live releases (`build/wiiu/Minecraft.WiiU.wuhb` and `downloads/staged-zips/Minecraft_WiiU-WUP.zip`) was audited byte-for-byte against retail Base (`00050000101D7500` EUR v1 & `00050000101D9D00` USA v48) + retail Update v688 (`0005000E101D7500` EUR v688):

| Component | Files | Total Size | Origin in Live Build | Included in `.ppack`? |
|---|---:|---:|---|---|
| `content/{Common,music,WiiU}/*` | 1,112 | 1,499,382,353 B (1.40 GiB) | **100% byte-identical** to retail Base (409) + Update v688 (703, overriding 100 base files). All 409 non-overridden base files are also 100% identical between EUR v1 and USA v48. | **NO (0 bytes)** — streamed from user's copy |
| `meta/*` (except `meta.xml`) | 26 | 8,337,271 B (7.95 MiB) | **100% byte-identical** to retail Update v688 (`bootTvTex.tga`, `bootDrcTex.tga`, `iconTex.tga`, `bootLogoTex.tga`, `bootMovie.h264`, `bootSound.btsnd`, `Manual.bfma`, 19 rating JPEGs). WUHB gzips `iconTex`/`bootTvTex`/`bootDrcTex.tga`. | **NO (0 bytes)** — taken from user's copy |
| `meta/meta.xml` | 1 | 9,980 B | Retail `update/meta/meta.xml` with `<region>` patched programmatically to `FFFFFFFF` (Region-Free). | **NO (0 bytes)** — patched in Rust from user's copy |
| `meta/meta.ini` (WUHB) | 1 | 93 B | Generated cleanly in Rust (`longname`, `shortname`, `author`). | **NO (0 bytes)** — generated in Rust |
| `code/cos.xml` | 1 | 4,173 B | **100% byte-identical** to retail `update/code/cos.xml`. | **NO (0 bytes)** — taken from user's copy |
| `code/app.xml` | 1 | 713 B | Retail `update/code/app.xml` with `<title_id>` set to standalone base ID (`00050000...`), `<title_version>` to `000002B0` (688), `<app_type>` to `80000000`. | **NO (0 bytes)** — patched in Rust from user's copy |
| `code/Minecraft.Client.rpx` | 1 | 9,380,635 B | Compiled from open-source RedHills C++ (`mcwiiu-reconstructed` + Parhelio DualScreen/CAS/Audio) **plus** 42,632 B of retail/Nintendo shaders & keys spliced from user's retail v688 RPX. | **Sanitized `template.rpx` ONLY** (all 42,632 B of retail/Nintendo shaders, keys & tables **ZEROED OUT to `0x00`**) |

---

## 3. Forensic Audit of `template.rpx` (Zero Retail Shaders / Keys / Tables)

Every compiled shader binary, cryptographic key, online access key, and lookup table extracted from retail v688 `Minecraft.Client.rpx` (both from `tools/gamedata/recipe-v688.json` **and** Nintendo FFL `FFLiCopySurfaceShaderObj` discovered during our deep audit) is **zeroed to `0x00`** inside `template.rpx` and reconstructed at build time directly from the user's retail v688 `Minecraft.Client.rpx`:

| Category | Items | Target Section | Bytes Zeroed & Spliced |
|---|---|---|---:|
| Mojang/4J GX2 Renderer Shaders (`RendererShaders.inc`) | 31 shaders (12 Vertex + 19 Pixel: microcode programs, GX2 register blocks, scalar struct fields, uniform/sampler/attrib metadata) | `.data` | 33,668 B |
| Nintendo FFL CopySurface GX2 Shaders (`FFLiCopySurfaceShaderObj`) | 2 shaders (VS + PS microcode programs, GX2 register blocks, scalar struct fields, attrib/sampler metadata) | `.rodata` (440 B) + `.data` (512 B) | 952 B |
| Nintendo FFL MiiIcon Gfx2 Shaders (`MiiIconDefaultShader.inc`, `MiiIconExtShader.inc`) | 2 Gfx2 binary shader containers | `.rodata` | 7,224 B |
| Nintendo PIA Monitoring Crypto Keys (`MonitoringCryptoKeys.inc`) | 256-byte key table | `.rodata` | 256 B |
| Nintendo PEAD Shift-JIS Index Table (`PeadSjisIndexTable.inc`) | 514-byte index table (`PeadSjisCodeTable` & `PeadFloatDigitTable` were dead-stripped by `--gc-sections` — 0 bytes present) | `.rodata` | 514 B |
| Nintendo NEX Online Access Key (`NexAccessKey.inc`) | 8-char UTF-16-BE NUL-terminated key | `.rodata` | 18 B |
| **TOTAL ZEROED & SPLICED** | **35 shaders + 3 keys/tables** | **`.rodata` (8,452 B) + `.data` (34,180 B)** | **42,632 B** |

> **Original Parhelio Shader Preserved:** `gPixelShaderGammaCAS` (`GammaCASShader.inc`, 920 B program + 164 B registers) is Parhelio's original 1080p AMD Contrast Adaptive Sharpening shader (`0` matches in retail RPX) and remains intact in `template.rpx`.

### Automated Leakage Audit Results (`audit_provenance.py`)
- Entries inside `minecraft-dualscreen-v688.ppack`: `manifest.json`, `splice-recipe.json`, `template.rpx` (3 files total)
- Forbidden retail needles scanned across raw `template.rpx`, all 39 inflated ELF sections, `manifest.json`, and `splice-recipe.json`: **809 needles** (every full shader program, every register block, every non-trivial 32-byte microcode slice, `Gfx2` & `BLK{` magics, all keys/tables)
- **Leaks found:** **`0`**
- **Non-zero bytes remaining in sanitized spans:** **`0`**
- **Non-trivial verbatim retail `.text` (>=64B) code runs in `template.rpx`:** **`0`** (retail was compiled with Green Hills MULTI; DualScreen was compiled with open-source RedHills Clang 16 + newlib + open-source WUT/libpng/zlib/boost/curl/stb — zero Nintendo Cafe SDK binaries).

### Transparent Legal & Provenance Disclosure
Per Parhelio's zero-BS legal standards:
1. The `.ppack` contains **zero** Mojang/4J/Nintendo content assets, **zero** retail meta/icons/video/audio/manuals, **zero** compiled retail GX2/Gfx2 GPU shaders, **zero** Nintendo crypto/NEX keys, **zero** Wii U Common Key / Nintendo certs, and **zero** Nintendo Cafe SDK static libraries.
2. `template.rpx` **cannot render or run** without the user's legitimate retail v688 `Minecraft.Client.rpx` (to splice the 35 shaders + 3 keys/tables) and retail Base + Update v688 game files (1.50 GB of content & meta).
3. `template.rpx`'s executable code (`.text`/`.rodata`/`.data`) is compiled from the public upstream C++ decompilation repository `mcwiiu-reconstructed` plus Parhelio's original DualScreen Co-op, 1080p AMD CAS, GamePad Touch UI, and Core 2 AX Audio code. As upstream `mcwiiu-reconstructed/docs/provenance.md` states, the reconstructed C++ source is a clean-text derivative reconstruction (similar in model to `sm64-decomp`, `Ship of Harkinian`, `2Ship2Harkinian`, and `Zelda64Recomp`) and grants no rights to Minecraft's trademarks or retail assets.

---

## 4. Multi-Region Support (EUR + USA + JPN)

| Region | Product Code | Base Title ID | Update v688 Title ID | Retail v688 RPX Resolution |
|---|---|---|---|---|
| **EUR** | `WUP-P-AUMP` | `00050000101D7500` | `0005000E101D7500` | Fast O(1) VA path (`SHA-256 = 1469512f...`) |
| **USA** | `WUP-P-AUME` | `00050000101D9D00` | `0005000E101D9D00` | Fast O(1) VA path (identical `1469512f...` binary!) |
| **JPN** | `WUP-P-AUMJ` | `00050000101DBE00` | `0005000E101DBE00` | Automatic region-agnostic structural + SHA-256 scanner |

*Note:* Retail Base v1 (`game-aump`) and Base v48 (`AUMEDU`) contain **0/31** matching v688 renderer shaders and lack 603 Update v688 content files; users must provide **Update v688** alongside their Base game (either as a single `.wua` / merged folder, or Base + Update v688 inputs).

---

## 5. Bit-Exact Round-Trip Verification (Python Audit + Pure-Rust Release Build)

Verified via BOTH `audit_provenance.py` AND `cargo test --release --lib byoa::games::minecraft -- --include-ignored --nocapture` against real local retail copies (`game-aump`, `Minecraft Wii U Edition [AUMEDU]`, `update-v688-aump`):

- **`code/Minecraft.Client.rpx` (`9,380,635` B):**
  - Fast Path (EUR + USA v688): **`332 ms`** (Rust) / `242.9 ms` (Python) → SHA-256 `1866a29c7b534c390347e557e1237a8c6548b86ffd8dc7eba55ad96d2a6a228f` — **100.000% BIT-EXACT MATCH** to `build/Minecraft.Client.rpx`, `Minecraft.WiiU.wuhb::code/root.rpx`, and `Minecraft_WiiU-WUP.zip::00000009.app`!
  - Region-Agnostic Scanner Path (simulating JPN/shifted VAs): **`599 ms`** (Rust) / `518.7 ms` (Python) → SHA-256 `1866a29c7b534c390347e557e1237a8c6548b86ffd8dc7eba55ad96d2a6a228f` — **100.000% BIT-EXACT MATCH**!
  - Every single one of the **39 uncompressed ELF sections**, `SHT_RPL_CRCS` (all 39 CRC-32 values), and `SHT_RPL_FILEINFO` are cryptographically verified against `splice-recipe.json` before and after repacking with statically-linked stock madler `zlib 1.3.1` (`flate2` + `libz-sys` static).
- **Aroma `.wuhb` (`Minecraft.WiiU.wuhb`, `1,510,064,148` B / `1.41 GiB`):**
  - EUR Base (`game-aump`) + Update v688: **`4.04 s`** → SHA-256 `939610601775feffee9638de88505d758f77a474766fa0bc45c78adcf7ca4075` — **100.000% BIT-EXACT MATCH** (all `1,510,064,148` bytes, 0 diff bytes) to the live release!
  - USA Base (`Minecraft Wii U Edition [AUMEDU]`) + Update v688: **`4.83 s`** → SHA-256 `939610601775feffee9638de88505d758f77a474766fa0bc45c78adcf7ca4075` — **100.000% BIT-EXACT MATCH**!
- **WUP Installer Package (`Minecraft_WiiU`, 21 files, `1,541,512,020` B):**
  - Build speed: **`3.7 s`** (`parhelio-minecraft-builder`, rayon-accelerated 256-block batched SHA-1 + AES-128-CBC!)
  - Exact encrypted SHA-256 match on `00000001.app` (`code/app.xml`), `00000002.app` (`code/cos.xml`), `00000003.app` + `.h3` (`meta/meta.xml`), `00000006.app` + `.h3` (`meta/bootLogoTex.tga`), `00000009.app` (`code/Minecraft.Client.rpx`, 9.38 MB), and `title.cert` (`d176a9e0...`).
  - All **1,142 / 1,142 decrypted files** (`code/*`, `meta/*`, `content/*`) verified **100.000% byte-for-byte SHA-256 identical** to live `Minecraft_WiiU-WUP.zip`! (Multi-block hashed `.app`s from legacy Java NUSPacker retain unzeroed final-block buffer slack past EOF, whereas `wup_pack.rs` cleanly zero-pads slack.)
- **Standalone Binary:** `parhelio-minecraft-builder` (`--no-default-features`, zero Tauri dep) compiles cleanly for macOS arm64 and cross-compiles to Windows x64 (`x86_64-pc-windows-gnu`).
