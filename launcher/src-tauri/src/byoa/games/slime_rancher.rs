//! Slime Rancher Wii U (`0005000021000002` / `WUP-P-SLIM`) BYOA Validator, Inspector & Clean-Room Utilities.
//!
//! 100% Tauri-independent and 100% pure Rust (zero external tools / zero copyrighted bytes).
//! Works identically inside Parhelio Launcher (`--features gui`) and standalone headless CLI binaries
//! (`--no-default-features`).
//!
//! ## Legal & Technical Status (Case B — see `byoa-packs/slime/AUDIT.md`)
//! Complete 57-file byte-by-byte provenance auditing (`947,426,691` unpacked bytes verified against
//! live `SlimeRancher_WiiU_NoLog-WUP.zip`) established that automated zero-copyright BYOA packaging
//! is currently blocked by three concrete legal/SDK/toolchain walls:
//! 1. **Proprietary Unity 5.6.5p4 + Nintendo Cafe SDK Runtime (`Unity-master.rpx` + 8 BCL/Unity
//!    `.rpl` + 8 BCL/Unity `.dll` + `unity default resources`, 39.26 MB):** Derived from unofficial
//!    `Cuphead_v130_decrypted` rather than a commercially released retail Wii U title; cannot be hosted
//!    by Parhelio (not even AES-encrypted).
//! 2. **Proprietary Wii U Shader Compiler (`CafeGLSL` / `glslcompiler_mrt.rpl`):** All 247 PC DX11
//!    shaders (4,184 GX2 R600 stages) were compiled via Cemu running Nintendo/AMD's proprietary
//!    `glslcompiler_mrt.rpl` plus donor builtin blobs.
//! 3. **Full-AOT C# -> PPC `.rpl` External Toolchain (`Assembly-CSharp_dll.rpl` + 3 game `.rpl`, 5.39 MB):**
//!    Precompiled `.rpl`s are compiled derivatives of Monomi Park's C# code and cannot be hosted.
//!    While `mono-cross89` (open-source Mono 2.8 LGPLv2.1/MIT with GHS ABI patches), `RewriteSlimeWiiU.cs`,
//!    `devkitPPC`, and `wut` are legally clean, running them requires external non-Rust toolchains.
//!
//! What this module DOES provide cleanly, honestly, and with bit-exact unit-tested parity:
//! - Pure-Rust PC copy validator for Steam/GOG folders, `.zip`, and **GOG Inno Setup 5.6.x `.exe`**
//!   (direct `rDlPtS` + LZMA1 Block 0/1 + O(1) seekable `zlb\x1a` zlib reader, zero `innoextract`).
//! - Pure-Rust Unity `SerializedFile` header parser (`v15`/`v17`/`v21`/`v22`) & PE/CLI ECMA-335 `#GUID`
//!   MVID extractor distinguishing authentic `v1.2.2` (`Unity 2017.1.3f1`, MVID `90AFA105-...`) from
//!   incompatible `v1.4.3` (`Unity 2019.4.29f1`, GOG `1459259227`, MVID `D6C74E9F-...`) and `v0.2.2`.
//! - Pure-Rust clean-room Wii U metadata generators (`app.xml`, `cos.xml`, `meta.xml` bit-exact with
//!   live `SlimeRancher_WiiU_NoLog-WUP.zip`, plus TGA 2.0 and `BTSND` v2 encoders).
//! - Pure-Rust Nintendo Wii U `GCADPCM` (4-bit DSP-ADPCM) encoder, hardware-exact decoder, and `FSB5`
//!   mode-6 container builder (clean-room port of `tools/gcadpcm_enc.c` + `convert_slime_audio.py`).
//! - Pure-Rust Wii U Unity 5.6.5p4 donor `Unity-master.rpx` inspector & 4-byte `AX_DRC_MIX_PATCH`
//!   patcher (preserving stock PhysX `SqAABBTree` BVH and `IsDRCBufferDisabled = 0` for the GamePad map).

use crate::byoa::inputs::{InputKind, VirtualEntry, VirtualSource};
use crate::byoa::{
    clear_readonly_tree, remove_existing_entry, unique_backup_path, BuildContext, BuiltArtifact,
    ByoaBuilder, ByoaGameInfo, InputInspection, InspectContext, InspectionStatus, OutputFormat,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use lzma_rust2::LzmaReader;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Cursor, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

// ============================================================================
// Constants & Verified Provenance Fingerprints
// ============================================================================

pub const TITLE_ID: &str = "0005000021000002";
pub const PRODUCT_CODE: &str = "WUP-P-SLIM";
pub const MAX_CODESIZE_HEX: &str = "09400000";

/// Verified Parhelio Wii U v45 package archive hosted on both mirrors.
pub const SLIME_WUP_ARCHIVE_NAME: &str = "SlimeRancher_WiiU_NoLog-WUP.zip";
pub const SLIME_WUP_ARCHIVE_SIZE: u64 = 962_475_312;
pub const SLIME_WUP_ARCHIVE_SHA256: &str =
    "4223bd3541c0b33e4e4f799cdb30c4e3a46019a07c7b915458598d70742ae937";

/// Exact SHA-256 of the 100% original clean-room native C/WUT plugin `code/slime_wiiu.rpl` (`-DWIIU_NO_LOG`).
pub const SLIME_WIIU_RPL_BYTES: usize = 14_554;
pub const SLIME_WIIU_RPL_SHA256: &str =
    "12a5a86c5b942ed39c8783ccdc16a55fcee20d68d68114beb53ec6a957e327eb";

/// Exact SHA-256 hashes of the clean XML manifests inside live `SlimeRancher_WiiU_NoLog-WUP.zip`.
pub const LIVE_APP_XML_SHA256: &str =
    "0ab03800f3f30a4d8724d19f05e8495651750338d1440ac481be3eb3da56f9e7";
pub const LIVE_COS_XML_SHA256: &str =
    "28b387018e1ce822eae988570176552e58f75217554cd4c9440c7e5ceeef6a01";
pub const LIVE_META_XML_SHA256: &str =
    "7bdc571973ec2f619e597fcd5a0bcabe390c1844dde3e0c570de89371a70fab5";

/// Required PC Slime Rancher v1.2.2 fingerprints (Steam Depot `433342`).
pub const REQUIRED_GAME_VERSION: &str = "1.2.2";
pub const REQUIRED_UNITY_VERSION: &str = "2017.1.3f1";
pub const REQUIRED_SERIALIZED_FORMAT: u32 = 17;
pub const V122_ASSEMBLY_CSHARP_MVID: &str = "90AFA105-7511-4B87-AB5F-CAED38CC3435";
pub const V122_FIRSTPASS_MVID: &str = "9BC0691C-9798-4829-9816-573280F6F28B";
pub const V122_UNITYSCRIPT_MVID: &str = "10F14FCA-5FA4-4549-A41B-9974AAC2772E";
pub const V122_LOGGER_MVID: &str = "78764C3D-5BE7-43E2-98D9-2DA27C663653";

/// Known incompatible PC versions verified during forensic audit.
pub const V143_GOG_GAME_ID: &str = "1459259227";
pub const V143_UNITY_VERSION: &str = "2019.4.29f1";
pub const V143_ASSEMBLY_CSHARP_MVID: &str = "D6C74E9F-3D65-49D7-9370-F55F30487405";
pub const V022_UNITY_VERSION: &str = "5.2.2f1";
pub const V022_ASSEMBLY_CSHARP_MVID: &str = "3B0694AE-BAB5-4642-9A4B-7B3A64593207";

/// Console `Unity-master.rpx` patch constants (matching `tools/patch_slime_rpx.py`).
pub const AX_DRC_MIX_PATCH_VA: u32 = 0x0465_D2AC;
pub const AX_DRC_MIX_ORIGINAL: [u8; 4] = [0x41, 0x82, 0x00, 0x08]; // beq +8 (skip DRC AXPBCHMIX)
pub const AX_DRC_MIX_PATCHED: [u8; 4] = [0x60, 0x00, 0x00, 0x00]; // nop (enable TV + GamePad DRC)
pub const DRC_BUFFER_DISABLED_VA: u32 = 0x1027_CEEE; // Must remain 0x00 for GamePad live map!

const SHF_RPL_ZLIB: u32 = 0x0800_0000;
const SHT_PROGBITS: u32 = 1;
const SHT_NOBITS: u32 = 8;
const SHT_RPL_CRCS: u32 = 0x8000_0003;
const TGA_FOOTER: &[u8; 26] = b"\x00\x00\x00\x00\x00\x00\x00\x00TRUEVISION-XFILE.\x00";

/// Exact canonical 25-byte `content/Data/app.info` matching live Wii U staged build parity.
const CANONICAL_SLIME_APP_INFO: &[u8] = b"Monomi Park\nSlime Rancher";

/// Safety bounds protecting against crafted/malformed `.rpx`, Inno Setup, and WUP ZIP inputs.
const MAX_RPX_PREALLOC_BYTES: usize = 64 * 1024 * 1024; // 64 MiB
const MAX_RPX_SECTION_BYTES: usize = 256 * 1024 * 1024; // 256 MiB
const MAX_INNO_PREALLOC_BYTES: usize = 16 * 1024 * 1024; // 16 MiB
const MAX_INNO_BLOCK_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB
const MAX_INNO_FILE_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB
const MAX_WUP_TOTAL_BYTES: u64 = 8 * 1024 * 1024 * 1024; // 8 GiB
const TRANSIENT_IO_MAX_ATTEMPTS: usize = 10;

/// Legal & technical blockers surfaced transparently in `ByoaGameInfo`, `InputInspection`, and `build()`.
pub fn legal_blocker_descriptions() -> Vec<String> {
    vec![
        "Proprietary Unity 5.6.5p4 + Nintendo Cafe SDK Runtime (39.26 MB, 18 files: Unity-master.rpx, 8 BCL/Unity .rpl, 8 BCL/Unity .dll, unity default resources): current donor (Cuphead_v130_decrypted) is an unofficial build rather than a retail Wii U eShop/disc title; Parhelio cannot host Unity/Nintendo SDK binaries even if encrypted.".to_string(),
        "Proprietary Shader Compiler (CafeGLSL / glslcompiler_mrt.rpl): all 247 PC DX11 shaders (4,184 GX2 R600 VS/PS stages) require Nintendo/AMD's proprietary shader compiler plus donor builtin blobs; precompiled Monomi Park shaders cannot be hosted and no pure-Rust GLSL->GX2 R600 compiler exists.".to_string(),
        "Full-AOT C# -> PowerPC .rpl Compilation (5.39 MB, 4 game .rpl modules / 54,343 methods): precompiled Assembly-CSharp_dll.rpl is a derivative of Monomi Park's C# code and cannot be hosted; local compilation via open-source mono-cross89 (Mono 2.8 LGPLv2.1/MIT) + Mono.Cecil + devkitPPC/wut is legally clean but requires external non-Rust toolchains.".to_string(),
        "Nintendo Wii U SDK Default Meta Assets (3.02 MB: bootLogoTex.tga, bootMovie.h264, bootSound.btsnd): must be replaced with clean-room original logo/video and PC-derived BTSND audio.".to_string(),
    ]
}

/// Complete inventory of 100% original custom Wii U scene, world, shader, audio, and code modifications
/// that MUST be preserved in any future legalized BYOA pipeline.
pub fn custom_wiiu_modifications_inventory() -> serde_json::Value {
    serde_json::json!({
        "csharpRuntimeHelper": {
            "source": "tools/slime-compat/SlimeWiiUHelper.cs",
            "lines": 7071,
            "classes": [
                "WiiUInControlDevice",
                "WiiUSlimeRuntime",
                "WiiUAMDCAS",
                "WiiUCasPresentBlit",
                "WiiUDrcBlit",
                "WiiUFastLocalization",
                "WiiUFileOps",
                "WiiUInputFieldGate",
                "WiiUFastRuntime",
                "WiiUFastTween",
                "WiiUDiag"
            ],
            "features": [
                "Independent 854x480 GamePad live map on Display 1 (Layer 30 isolation, 1024x576 RT, 3/15 Hz demand blit)",
                "OnscreenTV-CAS dynamic resolution scaling (1024x576 / 1152x648 / 1280x720) with MEM1 eDRAM overlay suspend",
                "Dynamic 40/35/30 Hz PhysX governor (maximumDeltaTime=0.035f) & 2-stage FastLoadWorldScene OOM prevention",
                "Cafe OS /$SAVE FileStream copy/move + SaveCommand.FlushQuota(FSRetFlag.All)",
                "WPVS v2 runtime occlusion loader + Core 2 SIMD spatial culler P/Invoke bridge"
            ]
        },
        "csharpIlRewriter": {
            "source": "tools/slime-compat/RewriteSlimeWiiU.cs",
            "lines": 4184,
            "features": [
                "Unity 2017.1.3f1 -> 5.6.5p4 API shims + Steam/Discord/MantisConnect stripping",
                "DevirtualizeGenericVirtualCalls pass preventing PowerPC Full-AOT IMT traps"
            ]
        },
        "nativeSimdPlugin": {
            "source": "tools/native-plugins/slime_wiiu.c",
            "outputPath": "code/slime_wiiu.rpl",
            "bytes": SLIME_WIIU_RPL_BYTES,
            "sha256": SLIME_WIIU_RPL_SHA256,
            "exports": 39,
            "features": [
                "Core 2 Espresso Paired-Singles SIMD spatial culler (SlimeSpatialC2, priority 20 < AxTunnel)",
                "Native WiiU_RubberBoneStep4 4-bone slime spring-damper physics",
                "Zero-alloc hardware OSGetSystemTime U/R/W profiler (-DWIIU_NO_LOG strips all FS*/OSReport)"
            ]
        },
        "level3StaticMeshBatching": {
            "source": "tools/merge_static_meshes.py",
            "mergedRenderers": 26280,
            "batches": 2988,
            "batchDataMb": 102.4,
            "prunedObjects": 106570,
            "grassLodCollapsed": 2282,
            "ruinLodCollapsed": 1498
        },
        "level3WorldAndWpvsV2": {
            "source": "tools/optimize_level3_world.py",
            "wpvsFile": "content/Data/StreamingAssets/wiiu_pvs.bin",
            "wpvsVersion": 2,
            "wpvsVolumes": 2,
            "wpvsCells": 12742,
            "wpvsBatches": 2757,
            "wpvsOccludedPct": 31.5,
            "meshCollidersDeleted": 4526,
            "colliderTrisSaved": 566802,
            "layer24CullRenderers": 16209,
            "layer25CullRenderers": 9308
        },
        "onscreenTvCasShader": {
            "source": "aotbuild/shader-port/amdcas/luma_cas.frag",
            "shaderName": "Hidden/WiiU/AMDCASUpscale",
            "targetFile": "resources.assets",
            "targetPathId": 53
        },
        "gcadpcmHardwareAudio": {
            "sources": ["tools/convert_slime_audio.py", "tools/gcadpcm_enc.c"],
            "clipsConverted": 583,
            "fsb5Mode": 6,
            "unityCompressionFormat": 8,
            "shortSfxFormat": "24000 Hz Mono",
            "musicUiFormat": "48000 Hz Native Channels"
        },
        "rpxConsolePatch": {
            "name": "AX_DRC_MIX_PATCH",
            "vaHex": "0465D2AC",
            "preserveStockPhysxBvh": true,
            "preserveDrcBufferEnabled": true
        }
    })
}

// ============================================================================
// 0. Cross-Platform Long-Path, Segment-Safe Join & Transient AV-Lock I/O Helpers
// ============================================================================

#[cfg(windows)]
fn long_path(path: &Path) -> Cow<'_, Path> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::Component;

    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.len() >= 4
        && wide[0] == b'\\' as u16
        && wide[1] == b'\\' as u16
        && (wide[2] == b'?' as u16 || wide[2] == b'.' as u16)
        && wide[3] == b'\\' as u16
    {
        if wide.contains(&(b'/' as u16)) {
            let fixed: Vec<u16> = wide
                .into_iter()
                .map(|u| if u == b'/' as u16 { b'\\' as u16 } else { u })
                .collect();
            return Cow::Owned(PathBuf::from(OsString::from_wide(&fixed)));
        }
        return Cow::Borrowed(path);
    }

    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        return Cow::Borrowed(path);
    };

    let mut normalized = PathBuf::new();
    let mut normal_depth = 0usize;
    for comp in abs.components() {
        match comp {
            Component::Prefix(p) => normalized.push(p.as_os_str()),
            Component::RootDir => normalized.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if normal_depth > 0 && normalized.pop() {
                    normal_depth -= 1;
                }
            }
            Component::Normal(c) => {
                normalized.push(c);
                normal_depth += 1;
            }
        }
    }

    let norm_wide: Vec<u16> = normalized
        .as_os_str()
        .encode_wide()
        .map(|u| if u == b'/' as u16 { b'\\' as u16 } else { u })
        .collect();

    if norm_wide.len() >= 4
        && norm_wide[0] == b'\\' as u16
        && norm_wide[1] == b'\\' as u16
        && (norm_wide[2] == b'?' as u16 || norm_wide[2] == b'.' as u16)
        && norm_wide[3] == b'\\' as u16
    {
        Cow::Owned(PathBuf::from(OsString::from_wide(&norm_wide)))
    } else if norm_wide.len() >= 2 && norm_wide[0] == b'\\' as u16 && norm_wide[1] == b'\\' as u16 {
        let mut prefixed: Vec<u16> = "\\\\?\\UNC\\".encode_utf16().collect();
        prefixed.extend_from_slice(&norm_wide[2..]);
        Cow::Owned(PathBuf::from(OsString::from_wide(&prefixed)))
    } else if norm_wide.len() >= 3
        && u8::try_from(norm_wide[0]).is_ok_and(|b| b.is_ascii_alphabetic())
        && norm_wide[1] == b':' as u16
        && norm_wide[2] == b'\\' as u16
    {
        let mut prefixed: Vec<u16> = "\\\\?\\".encode_utf16().collect();
        prefixed.extend_from_slice(&norm_wide);
        Cow::Owned(PathBuf::from(OsString::from_wide(&prefixed)))
    } else {
        Cow::Borrowed(path)
    }
}

#[cfg(not(windows))]
#[inline]
fn long_path(path: &Path) -> Cow<'_, Path> {
    Cow::Borrowed(path)
}

/// Joins a `/`-separated relative path onto `root` segment-by-segment so `/` is
/// never embedded inside a Windows `\\?\` extended-length path.
fn join_rel_segments(root: &Path, norm_rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    for seg in norm_rel.split('/') {
        if !seg.is_empty() {
            p.push(seg);
        }
    }
    p
}

fn is_transient_slime_io_error(err: &io::Error) -> bool {
    if err.kind() == ErrorKind::Interrupted {
        return true;
    }
    #[cfg(windows)]
    {
        if err.kind() == ErrorKind::PermissionDenied {
            return true;
        }
        // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32),
        // ERROR_LOCK_VIOLATION (33), ERROR_USER_MAPPED_FILE (1224)
        if matches!(err.raw_os_error(), Some(5 | 32 | 33 | 1224)) {
            return true;
        }
    }
    false
}

/// Retries transient I/O errors (`Interrupted`, Windows AV/Indexer codes `5 | 32 | 33 | 1224`)
/// with capped exponential backoff (`25ms..=500ms`), respecting cancellation.
fn retry_io_slime<T, F>(cancel: Option<&AtomicBool>, mut op: F) -> io::Result<T>
where
    F: FnMut() -> io::Result<T>,
{
    for attempt in 0..TRANSIENT_IO_MAX_ATTEMPTS {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(io::Error::new(
                ErrorKind::Interrupted,
                "Build cancelled by user (cancelled)",
            ));
        }
        match op() {
            Ok(val) => return Ok(val),
            Err(err) => {
                if attempt + 1 < TRANSIENT_IO_MAX_ATTEMPTS && is_transient_slime_io_error(&err) {
                    let delay_ms = (25u64 << attempt.min(5)).min(500);
                    let mut slept = 0u64;
                    while slept < delay_ms {
                        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                            return Err(io::Error::new(
                                ErrorKind::Interrupted,
                                "Build cancelled by user (cancelled)",
                            ));
                        }
                        let slice = (delay_ms - slept).min(25);
                        std::thread::sleep(Duration::from_millis(slice));
                        slept += slice;
                    }
                    continue;
                }
                return Err(err);
            }
        }
    }
    unreachable!("TRANSIENT_IO_MAX_ATTEMPTS >= 1")
}

fn open_file_long(path: &Path, cancel: Option<&AtomicBool>) -> io::Result<File> {
    let lp = long_path(path);
    retry_io_slime(cancel, || File::open(&lp))
}

fn create_file_long(path: &Path, cancel: Option<&AtomicBool>) -> io::Result<File> {
    let lp = long_path(path);
    retry_io_slime(cancel, || File::create(&lp))
}

fn create_dir_all_long(path: &Path, cancel: Option<&AtomicBool>) -> io::Result<()> {
    let effective = if path.as_os_str().is_empty() {
        Path::new(".")
    } else {
        path
    };
    let lp = long_path(effective);
    retry_io_slime(cancel, || fs::create_dir_all(&lp))
}

fn metadata_long(path: &Path) -> io::Result<fs::Metadata> {
    let lp = long_path(path);
    retry_io_slime(None, || fs::metadata(&lp))
}

fn is_file_long(path: &Path) -> bool {
    metadata_long(path).is_ok_and(|m| m.is_file())
}

fn is_dir_long(path: &Path) -> bool {
    metadata_long(path).is_ok_and(|m| m.is_dir())
}

/// Finds a direct child in `dir` matching `expected` ASCII case-insensitively (preferring exact match).
fn find_child_ci(dir: &Path, expected: &str) -> Option<PathBuf> {
    let lp = long_path(dir);
    let rd = retry_io_slime(None, || fs::read_dir(&lp)).ok()?;
    let mut fallback: Option<PathBuf> = None;
    for entry in rd.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str == expected {
            return Some(dir.join(&name));
        }
        if fallback.is_none() && name_str.eq_ignore_ascii_case(expected) {
            fallback = Some(dir.join(&name));
        }
    }
    fallback
}

fn effective_parent_dir(path: &Path) -> Result<&Path> {
    match path.parent() {
        Some(p) if p.as_os_str().is_empty() => Ok(Path::new(".")),
        Some(p) => Ok(p),
        None => bail!("Destination path '{}' has no parent directory", path.display()),
    }
}

/// Removes an existing file, symlink, or directory tree with `long_path`, read-only clearing,
/// and transient Windows AV/Indexer retries so 918 MiB staging/backup trees are never stranded.
fn remove_entry_resilient(path: &Path, cancel: Option<&AtomicBool>) -> Result<()> {
    let lp = long_path(path);
    let meta = match retry_io_slime(cancel, || fs::symlink_metadata(&lp)) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(_) => return remove_existing_entry(path, cancel),
    };

    if meta.file_type().is_symlink() {
        match retry_io_slime(cancel, || fs::remove_file(&lp)) {
            Ok(()) => Ok(()),
            Err(file_err) => retry_io_slime(cancel, || fs::remove_dir(&lp))
                .map_err(|_| anyhow!("Failed removing symlink {}: {file_err}", path.display())),
        }
    } else if meta.file_type().is_dir() {
        clear_readonly_tree(&lp);
        retry_io_slime(cancel, || {
            clear_readonly_tree(&lp);
            match fs::remove_dir_all(&lp) {
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                other => other,
            }
        })
        .or_else(|_| remove_existing_entry(path, cancel))
        .with_context(|| format!("Failed removing directory {}", path.display()))
    } else {
        clear_readonly_tree(&lp);
        retry_io_slime(cancel, || {
            clear_readonly_tree(&lp);
            match fs::remove_file(&lp) {
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                other => other,
            }
        })
        .or_else(|_| remove_existing_entry(path, cancel))
        .with_context(|| format!("Failed removing file {}", path.display()))
    }
}

/// Staging directory RAII guard that cleans up with `long_path` + `clear_readonly_tree` + retries
/// on drop, and disarms cleanly once atomically renamed into `dest`.
struct ResilientStageDir {
    path: Option<PathBuf>,
}

impl ResilientStageDir {
    fn new_in(parent: &Path, prefix: &str, cancel: &AtomicBool) -> Result<Self> {
        let effective = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        create_dir_all_long(effective, Some(cancel))?;
        let parent_lp = long_path(effective);
        let stage = retry_io_slime(Some(cancel), || {
            tempfile::Builder::new()
                .prefix(prefix)
                .tempdir_in(&parent_lp)
        })
        .with_context(|| {
            format!(
                "Failed to create staging directory in {}",
                effective.display()
            )
        })?;
        Ok(Self {
            path: Some(stage.keep()),
        })
    }

    fn path(&self) -> &Path {
        self.path.as_deref().expect("ResilientStageDir active")
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for ResilientStageDir {
    fn drop(&mut self) {
        if let Some(p) = self.path.take() {
            let _ = remove_entry_resilient(&p, None);
        }
    }
}

// ============================================================================
// 1. Pure-Rust GOG Inno Setup 5.6.x `.exe` Reader
// ============================================================================

const SETUP_LDR_MAGIC: &[u8; 12] = b"rDlPtS\xcd\xe6\xd7{\x0b*";

#[derive(Debug, Clone)]
struct InnoLocationEntry {
    start_offset: u32,
    original_size: u64,
    #[allow(dead_code)]
    flags: u16,
}

/// Pure-Rust reader for GOG Galaxy Inno Setup 5.x `.exe` installers (verified on `slime_rancher-gog.exe`
/// = Inno Setup `5.6.2 (u)`). Uses O(1) seekable `zlb\x1a` chunks without extracting the full 650 MB installer.
#[derive(Debug)]
pub struct GogInnoArchive {
    path: PathBuf,
    pub setup_version: String,
    pub app_name: Option<String>,
    pub gog_game_id: Option<String>,
    data_offset: u64,
    locations: Vec<InnoLocationEntry>,
    /// Normalized lowercase relative path -> (canonical path, ordered Block-1 location indices).
    files: HashMap<String, (String, Vec<usize>)>,
}

impl GogInnoArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = open_file_long(path, None)
            .with_context(|| format!("Failed to open Inno Setup executable {}", path.display()))?;
        let file_len = f.metadata()?.len();

        // Locate `TSetupLdrOffsetTable` (v1, 44 bytes) in the PE stub header (< 2 MiB)
        let scan_len = file_len.min(2 * 1024 * 1024) as usize;
        let mut head = vec![0u8; scan_len];
        f.read_exact(&mut head)?;

        let tbl_off = head
            .windows(SETUP_LDR_MAGIC.len())
            .position(|w| w == SETUP_LDR_MAGIC)
            .ok_or_else(|| anyhow!("Not a supported Inno Setup 5.1.5+ installer (rDlPtS magic missing)"))?;
        ensure!(
            tbl_off + 44 <= head.len(),
            "Truncated Inno Setup SetupLdrOffsetTable"
        );
        let tbl = &head[tbl_off..tbl_off + 44];
        let stored_crc = u32::from_le_bytes(tbl[40..44].try_into().unwrap());
        let calc_crc = crc32fast::hash(&tbl[..40]);
        ensure!(
            stored_crc == calc_crc,
            "Inno Setup SetupLdrOffsetTable CRC32 mismatch ({calc_crc:#010x} != {stored_crc:#010x})"
        );

        let off0 = u32::from_le_bytes(tbl[32..36].try_into().unwrap()) as u64;
        let off1 = u32::from_le_bytes(tbl[36..40].try_into().unwrap()) as u64;
        ensure!(
            off0.checked_add(64).is_some_and(|e| e <= file_len) && off1 < file_len,
            "Inno Setup offsets out of range (off0={off0:#x}, off1={off1:#x}, len={file_len:#x})"
        );

        f.seek(SeekFrom::Start(off0))?;
        let mut ver_buf = [0u8; 64];
        f.read_exact(&mut ver_buf)?;
        let ver_end = ver_buf.iter().position(|&b| b == 0).unwrap_or(64);
        let setup_version = String::from_utf8_lossy(&ver_buf[..ver_end]).to_string();
        ensure!(
            setup_version.starts_with("Inno Setup Setup Data"),
            "Unexpected Inno Setup header version string: {setup_version:?}"
        );

        let block0 = read_inno_compressed_block(&mut f)
            .context("Failed to decompress Inno Setup Block 0 (Setup Header)")?;
        let block1 = read_inno_compressed_block(&mut f)
            .context("Failed to decompress Inno Setup Block 1 (File Location Table)")?;

        // Parse 74-byte `TSetupFileLocationEntry` records (Inno Setup 5.3.9+ Unicode layout)
        let mut locations = Vec::new();
        if block1.len().is_multiple_of(74) && !block1.is_empty() {
            for chunk in block1.as_chunks::<74>().0 {
                let start_offset = u32::from_le_bytes(chunk[8..12].try_into().unwrap());
                let original_size = u64::from_le_bytes(chunk[20..28].try_into().unwrap());
                let flags = u16::from_le_bytes(chunk[72..74].try_into().unwrap());
                locations.push(InnoLocationEntry {
                    start_offset,
                    original_size,
                    flags,
                });
            }
        }

        // Index all GOG Galaxy `before_install('<md5>', '<rel_path>', <part>)` entries -> LocationEntry
        let files = parse_gog_before_install_index(&block0, locations.len());

        // Extract app_name (first length-prefixed UTF-16LE string in Block 0) and GOG Game ID
        let app_name = read_u16le_len_prefixed(&block0, 0);
        let gog_game_id = extract_gog_game_id_from_files(&files)
            .or_else(|| extract_gog_game_id_from_block0(&block0));

        Ok(Self {
            path: path.to_path_buf(),
            setup_version,
            app_name,
            gog_game_id,
            data_offset: off1,
            locations,
            files,
        })
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn contains_ci(&self, rel_path: &str) -> bool {
        let key = rel_path.replace('\\', "/").to_ascii_lowercase();
        self.files.contains_key(&key)
    }

    pub fn list_paths(&self) -> Vec<String> {
        let mut out: Vec<String> = self.files.values().map(|(canon, _)| canon.clone()).collect();
        out.sort();
        out
    }

    /// Directly seek & decompress a single file (or multi-chunk file) from the installer in O(1) time.
    pub fn read_file_ci(&self, rel_path: &str) -> Result<Vec<u8>> {
        let key = rel_path.replace('\\', "/").to_ascii_lowercase();
        let (_, loc_indices) = self
            .files
            .get(&key)
            .ok_or_else(|| anyhow!("File '{rel_path}' not found in GOG Inno Setup archive"))?;

        let mut f = open_file_long(&self.path, None)?;
        let file_len = f.metadata()?.len();
        let mut out = Vec::new();
        for &loc_idx in loc_indices {
            let loc = self
                .locations
                .get(loc_idx)
                .ok_or_else(|| anyhow!("LocationEntry {loc_idx} out of range"))?;
            let chunk_pos = self
                .data_offset
                .checked_add(u64::from(loc.start_offset))
                .context("Inno Setup chunk offset overflow")?;
            ensure!(
                loc.original_size <= MAX_INNO_FILE_BYTES,
                "Inno Setup chunk {loc_idx} of '{rel_path}' exceeds 256 MiB safety cap"
            );
            ensure!(
                chunk_pos
                    .checked_add(4)
                    .and_then(|p| p.checked_add(loc.original_size))
                    .is_some_and(|e| e <= file_len),
                "Inno Setup chunk {loc_idx} of '{rel_path}' extends past EOF"
            );
            f.seek(SeekFrom::Start(chunk_pos))?;
            let mut magic = [0u8; 4];
            f.read_exact(&mut magic)?;
            ensure!(
                &magic == b"zlb\x1a",
                "Unsupported Inno Setup chunk magic {:?} at {chunk_pos:#x} for '{rel_path}'",
                magic
            );
            let comp_len = usize::try_from(loc.original_size)
                .context("Inno Setup chunk size exceeds addressable memory")?;
            let mut comp = vec![0u8; comp_len];
            f.read_exact(&mut comp)?;
            let remaining_cap = MAX_INNO_FILE_BYTES.saturating_sub(out.len() as u64);
            let mut dec = ZlibDecoder::new(Cursor::new(&comp)).take(remaining_cap.saturating_add(1));
            dec.read_to_end(&mut out)
                .with_context(|| format!("Failed to zlib-decompress GOG chunk {loc_idx} of '{rel_path}'"))?;
            ensure!(
                (out.len() as u64) <= MAX_INNO_FILE_BYTES,
                "Decompressed GOG file '{rel_path}' exceeds 256 MiB safety cap"
            );
        }
        Ok(out)
    }
}

fn read_inno_compressed_block(f: &mut File) -> Result<Vec<u8>> {
    let mut hdr = [0u8; 9];
    f.read_exact(&mut hdr)?;
    let stored_hdr_crc = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
    let calc_hdr_crc = crc32fast::hash(&hdr[4..9]);
    ensure!(
        stored_hdr_crc == calc_hdr_crc,
        "Inno Setup block header CRC32 mismatch ({calc_hdr_crc:#010x} != {stored_hdr_crc:#010x})"
    );
    let stored_size = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
    ensure!(
        (stored_size as u64) <= MAX_INNO_BLOCK_BYTES,
        "Inno Setup block size ({stored_size} B) exceeds 64 MiB safety cap"
    );
    let compressed = hdr[8] != 0;

    let mut raw = Vec::with_capacity(stored_size.min(MAX_INNO_PREALLOC_BYTES));
    let mut rem = stored_size;
    while rem > 0 {
        ensure!(rem >= 4, "Truncated Inno Setup chunk CRC");
        let mut crc_buf = [0u8; 4];
        f.read_exact(&mut crc_buf)?;
        let chunk_crc = u32::from_le_bytes(crc_buf);
        rem -= 4;
        let take = rem.min(4096);
        let mut chunk = vec![0u8; take];
        f.read_exact(&mut chunk)?;
        rem -= take;
        let actual_crc = crc32fast::hash(&chunk);
        ensure!(
            actual_crc == chunk_crc,
            "Inno Setup block chunk CRC32 mismatch ({actual_crc:#010x} != {chunk_crc:#010x})"
        );
        raw.extend_from_slice(&chunk);
    }

    if !compressed {
        return Ok(raw);
    }

    // Standard zlib header check (Inno Setup 4.x/5.x zlib mode)
    if raw.len() >= 2 && raw[0] == 0x78 && matches!(raw[1], 0x01 | 0x5E | 0x9C | 0xDA) {
        let mut dec = ZlibDecoder::new(Cursor::new(&raw)).take(MAX_INNO_BLOCK_BYTES + 1);
        let mut out = Vec::new();
        dec.read_to_end(&mut out)?;
        ensure!(
            (out.len() as u64) <= MAX_INNO_BLOCK_BYTES,
            "Inno Setup decompressed zlib block exceeds 64 MiB safety cap"
        );
        return Ok(out);
    }

    // Raw LZMA1 stream (5-byte properties: 1B props + 4B LE dict_size, end-of-payload marker)
    ensure!(raw.len() > 5, "Truncated Inno Setup LZMA1 block");
    let props_byte = raw[0];
    let dict_size = u32::from_le_bytes(raw[1..5].try_into().unwrap());
    ensure!(
        u64::from(dict_size) <= MAX_INNO_BLOCK_BYTES,
        "Inno Setup LZMA1 dictionary size ({dict_size} B) exceeds 64 MiB safety cap"
    );
    let mut reader = LzmaReader::new_with_props(
        Cursor::new(&raw[5..]),
        u64::MAX,
        props_byte,
        dict_size,
        None,
    )
    .map_err(|e| anyhow!("Failed to initialize pure-Rust LZMA1 decoder: {e}"))?;
    reader.set_relaxed_end_condition(true);
    let mut out = Vec::new();
    reader
        .take(MAX_INNO_BLOCK_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|e| anyhow!("Failed to decompress Inno Setup LZMA1 block: {e}"))?;
    ensure!(
        (out.len() as u64) <= MAX_INNO_BLOCK_BYTES,
        "Inno Setup decompressed LZMA1 block exceeds 64 MiB safety cap"
    );
    Ok(out)
}

fn read_u16le_len_prefixed(buf: &[u8], off: usize) -> Option<String> {
    if off + 4 > buf.len() {
        return None;
    }
    let byte_len = u32::from_le_bytes(buf[off..off + 4].try_into().ok()?) as usize;
    if byte_len == 0 || byte_len > 512 || !byte_len.is_multiple_of(2) || off + 4 + byte_len > buf.len() {
        return None;
    }
    decode_utf16le(&buf[off + 4..off + 4 + byte_len])
}

fn decode_utf16le(bytes: &[u8]) -> Option<String> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    String::from_utf16(&units).ok()
}

fn encode_utf16le_ascii(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 2);
    for b in s.bytes() {
        out.push(b);
        out.push(0);
    }
    out
}

fn extract_gog_game_id_from_files(files: &HashMap<String, (String, Vec<usize>)>) -> Option<String> {
    for key in files.keys() {
        let fname = key.rsplit('/').next().unwrap_or(key);
        if let Some(rest) = fname.strip_prefix("goggame-") {
            if let Some(digits) = rest.strip_suffix(".info") {
                if digits.len() >= 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Some(digits.to_string());
                }
            }
        }
    }
    None
}

fn extract_gog_game_id_from_block0(block0: &[u8]) -> Option<String> {
    // Look for UTF-16LE `goggame-<digits>.info` in Block 0
    let needle = encode_utf16le_ascii("goggame-");
    let pos = block0.windows(needle.len()).position(|w| w == needle.as_slice())?;
    let mut cur = pos + needle.len();
    let mut digits = String::new();
    while cur + 1 < block0.len() {
        let ch = u16::from_le_bytes([block0[cur], block0[cur + 1]]);
        if (b'0' as u16..=b'9' as u16).contains(&ch) {
            digits.push(ch as u8 as char);
            cur += 2;
        } else {
            break;
        }
    }
    if digits.len() >= 6 {
        Some(digits)
    } else {
        None
    }
}

fn parse_gog_before_install_index(
    block0: &[u8],
    num_locations: usize,
) -> HashMap<String, (String, Vec<usize>)> {
    let mut staged: HashMap<String, (String, Vec<(u32, usize, usize)>)> = HashMap::new();
    let pat = encode_utf16le_ascii("before_install('");
    let mut cursor = 0usize;
    let mut seq = 0usize;

    while cursor + pat.len() <= block0.len() {
        let Some(rel_hit) = block0[cursor..]
            .windows(pat.len())
            .position(|w| w == pat.as_slice())
        else {
            break;
        };
        let str_start = cursor + rel_hit;
        if str_start < 4 {
            cursor = str_start + pat.len();
            continue;
        }
        let slen = u32::from_le_bytes(block0[str_start - 4..str_start].try_into().unwrap()) as usize;
        if slen < pat.len()
            || slen > 2048
            || !slen.is_multiple_of(2)
            || str_start
                .checked_add(slen)
                .and_then(|v| v.checked_add(24))
                .is_none_or(|e| e > block0.len())
        {
            cursor = str_start + pat.len();
            continue;
        }
        if let Some(s) = decode_utf16le(&block0[str_start..str_start + slen]) {
            let parts: Vec<&str> = s.split('\'').collect();
            if parts.len() >= 4 {
                let canon = parts[3].replace('\\', "/");
                let key = canon.to_ascii_lowercase();
                let part_idx = parts
                    .get(4)
                    .and_then(|tail| {
                        let digits: String = tail
                            .chars()
                            .skip_while(|c| !c.is_ascii_digit())
                            .take_while(|c| c.is_ascii_digit())
                            .collect();
                        digits.parse::<u32>().ok()
                    })
                    .unwrap_or(u32::MAX);
                let loc_off = str_start + slen + 20; // After MinVersion(10) + OnlyBelowVersion(10)
                let loc_entry =
                    i32::from_le_bytes(block0[loc_off..loc_off + 4].try_into().unwrap());
                if loc_entry >= 0 && (loc_entry as usize) < num_locations {
                    staged
                        .entry(key)
                        .or_insert_with(|| (canon, Vec::new()))
                        .1
                        .push((part_idx, seq, loc_entry as usize));
                    seq += 1;
                }
            }
        }
        cursor = str_start + slen + 24;
    }

    staged
        .into_iter()
        .map(|(key, (canon, mut entries))| {
            entries.sort_unstable_by_key(|&(part_idx, order, _)| (part_idx, order));
            let locs = entries.into_iter().map(|(_, _, loc)| loc).collect();
            (key, (canon, locs))
        })
        .collect()
}

// ============================================================================
// 2. Pure-Rust Unity SerializedFile Header & PE/CLI ECMA-335 MVID Parsers
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitySerializedHeader {
    pub metadata_size: u64,
    pub file_size: u64,
    pub format_version: u32,
    pub data_offset: u64,
    pub big_endian: bool,
    pub unity_version: String,
    pub target_platform: i32,
    pub detected_bundle_version: Option<String>,
}

/// Parse a Unity `SerializedFile` header (v9..v22, little-endian or big-endian) from `globalgamemanagers` / `mainData`.
pub fn parse_unity_serialized_header(data: &[u8]) -> Result<UnitySerializedHeader> {
    ensure!(data.len() >= 32, "Unity SerializedFile too small ({} bytes)", data.len());

    let meta_size_u32 = u32::from_be_bytes(data[0..4].try_into().unwrap());
    let file_size_u32 = u32::from_be_bytes(data[4..8].try_into().unwrap());
    let format_version = u32::from_be_bytes(data[8..12].try_into().unwrap());
    let data_offset_u32 = u32::from_be_bytes(data[12..16].try_into().unwrap());

    ensure!(
        (9..=30).contains(&format_version),
        "Unsupported or invalid Unity SerializedFile version: {format_version}"
    );

    let (metadata_size, file_size, data_offset, big_endian, mut cur) = if format_version >= 22 {
        ensure!(data.len() >= 56, "Truncated Unity SerializedFile v22+ header");
        let be = data[16] != 0;
        let ms = u32::from_be_bytes(data[20..24].try_into().unwrap()) as u64;
        let fs = u64::from_be_bytes(data[24..32].try_into().unwrap());
        let doff = u64::from_be_bytes(data[32..40].try_into().unwrap());
        (ms, fs, doff, be, 48usize)
    } else {
        let be = data[16] != 0;
        (
            u64::from(meta_size_u32),
            u64::from(file_size_u32),
            u64::from(data_offset_u32),
            be,
            20usize,
        )
    };

    // Read null-terminated Unity version string (e.g. "2017.1.3f1", "2019.4.29f1", "5.6.5p4")
    let nul_pos = data[cur..]
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| anyhow!("Missing null terminator on Unity version string"))?;
    ensure!(nul_pos <= 64, "Implausibly long Unity version string ({nul_pos} bytes)");
    let unity_version = String::from_utf8_lossy(&data[cur..cur + nul_pos]).to_string();
    cur += nul_pos + 1;

    ensure!(
        cur.checked_add(4).is_some_and(|e| e <= data.len()),
        "Truncated targetPlatform field"
    );
    let target_platform = if big_endian {
        i32::from_be_bytes(data[cur..cur + 4].try_into().unwrap())
    } else {
        i32::from_le_bytes(data[cur..cur + 4].try_into().unwrap())
    };

    let detected_bundle_version = extract_slime_bundle_version(data, &unity_version, big_endian);

    Ok(UnitySerializedHeader {
        metadata_size,
        file_size,
        format_version,
        data_offset,
        big_endian,
        unity_version,
        target_platform,
        detected_bundle_version,
    })
}

/// Extract the Unity `PlayerSettings.bundleVersion` string (e.g. `"1.2.2"`, `"1.4.3"`, `"0.2.2"`)
/// from a `globalgamemanagers` / `mainData` binary.
fn extract_slime_bundle_version(
    data: &[u8],
    unity_version: &str,
    big_endian: bool,
) -> Option<String> {
    // In Unity PlayerSettings, `companyName` ("Monomi Park") and `productName` ("Slime Rancher")
    // appear as length-prefixed UTF-8 strings right near `bundleVersion` (e.g., "1.2.2" or "1.4.3").
    let search_anchor = data
        .windows(b"Slime Rancher".len())
        .position(|w| w == b"Slime Rancher")
        .unwrap_or(0);
    let start = search_anchor;
    let end = start.saturating_add(4096).min(data.len());
    let slice = &data[start..end];

    // Look for 4-byte length-prefixed 3-part semantic version string `X.Y.Z` (min 5 bytes -> 4+5=9 bytes)
    for i in 0..slice.len().saturating_sub(8) {
        let len_bytes: [u8; 4] = slice[i..i + 4].try_into().ok()?;
        let len = if big_endian {
            u32::from_be_bytes(len_bytes) as usize
        } else {
            u32::from_le_bytes(len_bytes) as usize
        };
        if !(5..=16).contains(&len) || i + 4 + len > slice.len() {
            continue;
        }
        let Ok(cand) = std::str::from_utf8(&slice[i + 4..i + 4 + len]) else {
            continue;
        };
        if cand == unity_version || !looks_like_game_semver(cand) {
            continue;
        }
        // Unity 4-byte string alignment check: trailing padding bytes up to 4-byte boundary must be 0
        let padded = (len + 3) & !3;
        let padding_ok = if i + 4 + padded <= slice.len() {
            slice[i + 4 + len..i + 4 + padded].iter().all(|&b| b == 0)
        } else {
            i + 4 + len == slice.len()
        };
        if padding_ok {
            return Some(cand.to_string());
        }
    }
    None
}

fn looks_like_game_semver(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    // Reject Unity engine versions like 2019.4.29f1 or 5.6.5p4
    if s.contains('f') || s.contains('p') || s.contains('a') || s.contains('b') {
        return false;
    }
    let Ok(major) = parts[0].parse::<u32>() else {
        return false;
    };
    if major > 9 {
        return false;
    }
    parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Pure-Rust PE32/PE32+ CLI (ECMA-335) `#GUID` stream parser — returns the uppercase canonical MVID
/// (e.g., `"90AFA105-7511-4B87-AB5F-CAED38CC3435"`).
pub fn extract_pe_cli_mvid(dll: &[u8]) -> Result<String> {
    ensure!(dll.len() >= 0x40 && &dll[0..2] == b"MZ", "Not a valid PE/CLI assembly");
    let pe_off = u32::from_le_bytes(dll[0x3C..0x40].try_into().unwrap()) as usize;
    let opt_off = pe_off
        .checked_add(24)
        .context("PE header offset overflow")?;
    ensure!(
        opt_off <= dll.len() && &dll[pe_off..pe_off + 4] == b"PE\0\0",
        "Invalid PE signature"
    );

    let num_sections = u16::from_le_bytes(dll[pe_off + 6..pe_off + 8].try_into().unwrap()) as usize;
    let opt_hdr_size =
        u16::from_le_bytes(dll[pe_off + 20..pe_off + 22].try_into().unwrap()) as usize;
    let sec_table_off = opt_off
        .checked_add(opt_hdr_size)
        .context("PE optional header size overflow")?;
    ensure!(
        opt_hdr_size >= 2 && sec_table_off <= dll.len(),
        "Truncated PE optional header"
    );

    let opt_magic = u16::from_le_bytes(dll[opt_off..opt_off + 2].try_into().unwrap());
    let clr_dir_rel = match opt_magic {
        0x010B => 208usize, // PE32: DataDirectory[14] (COM/CLR Descriptor)
        0x020B => 224usize, // PE32+: DataDirectory[14]
        other => bail!("Unsupported PE optional header magic {other:#06x}"),
    };
    let clr_dir_off = opt_off
        .checked_add(clr_dir_rel)
        .context("PE CLR directory offset overflow")?;
    let clr_dir_end = clr_dir_off
        .checked_add(8)
        .context("PE CLR directory end overflow")?;
    ensure!(
        clr_dir_end <= sec_table_off && clr_dir_end <= dll.len(),
        "Truncated PE CLR data directory"
    );
    let clr_rva = u32::from_le_bytes(dll[clr_dir_off..clr_dir_off + 4].try_into().unwrap());
    ensure!(clr_rva != 0, "PE binary has no CLR/.NET metadata header");

    let sec_table_bytes = num_sections
        .checked_mul(40)
        .context("PE section table size overflow")?;
    let sec_table_end = sec_table_off
        .checked_add(sec_table_bytes)
        .context("PE section table end overflow")?;
    ensure!(sec_table_end <= dll.len(), "Truncated PE section table");

    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let s = sec_table_off + i * 40;
        let vaddr = u32::from_le_bytes(dll[s + 12..s + 16].try_into().unwrap());
        let rsize = u32::from_le_bytes(dll[s + 16..s + 20].try_into().unwrap());
        let roff = u32::from_le_bytes(dll[s + 20..s + 24].try_into().unwrap());
        sections.push((vaddr, rsize, roff));
    }

    let rva_to_off = |rva: u32| -> Result<usize> {
        for &(va, rsize, roff) in &sections {
            if rsize == 0 {
                continue;
            }
            if let Some(delta) = rva.checked_sub(va) {
                if delta < rsize {
                    let file_off = u64::from(roff)
                        .checked_add(u64::from(delta))
                        .context("PE RVA file offset overflow")?;
                    let off_usize = usize::try_from(file_off)
                        .context("PE RVA file offset exceeds addressable range")?;
                    ensure!(
                        off_usize < dll.len(),
                        "PE RVA {rva:#010x} resolves past end of file"
                    );
                    return Ok(off_usize);
                }
            }
        }
        bail!("Could not resolve PE RVA {rva:#010x}")
    };

    let clr_off = rva_to_off(clr_rva)?;
    ensure!(
        clr_off.checked_add(16).is_some_and(|e| e <= dll.len()),
        "Truncated CLR header"
    );
    let meta_rva = u32::from_le_bytes(dll[clr_off + 8..clr_off + 12].try_into().unwrap());
    let meta_off = rva_to_off(meta_rva)?;
    ensure!(
        meta_off.checked_add(16).is_some_and(|e| e <= dll.len())
            && &dll[meta_off..meta_off + 4] == b"BSJB",
        "Missing ECMA-335 BSJB metadata root"
    );

    let ver_len = u32::from_le_bytes(dll[meta_off + 12..meta_off + 16].try_into().unwrap()) as usize;
    let stream_hdr_off = meta_off
        .checked_add(16)
        .and_then(|v| v.checked_add(ver_len))
        .and_then(|v| v.checked_add(2))
        .context("BSJB stream header offset overflow")?;
    ensure!(
        stream_hdr_off.checked_add(2).is_some_and(|e| e <= dll.len()),
        "Truncated BSJB stream count"
    );
    let num_streams =
        u16::from_le_bytes(dll[stream_hdr_off..stream_hdr_off + 2].try_into().unwrap()) as usize;
    let mut cur = stream_hdr_off + 2;

    for _ in 0..num_streams {
        let name_start = cur
            .checked_add(8)
            .context("BSJB stream header offset overflow")?;
        ensure!(name_start <= dll.len(), "Truncated BSJB stream header");
        let s_off = u32::from_le_bytes(dll[cur..cur + 4].try_into().unwrap()) as usize;
        let s_sz = u32::from_le_bytes(dll[cur + 4..cur + 8].try_into().unwrap()) as usize;
        let nul = dll
            .get(name_start..)
            .and_then(|tail| tail.iter().position(|&b| b == 0))
            .ok_or_else(|| anyhow!("Unterminated BSJB stream name"))?;
        let name = std::str::from_utf8(&dll[name_start..name_start + nul]).unwrap_or("");
        // ECMA-335 II.24.2.2: stream name is padded with NULs to the next 4-byte boundary
        // relative to the BSJB metadata root (`meta_off`), NOT file offset 0.
        let rel_next = (name_start - meta_off)
            .checked_add(nul)
            .and_then(|v| v.checked_add(4))
            .context("BSJB stream name alignment overflow")?
            & !3;
        cur = meta_off
            .checked_add(rel_next)
            .context("BSJB stream cursor overflow")?;

        if name == "#GUID" {
            let g_start = meta_off
                .checked_add(s_off)
                .context("ECMA-335 #GUID stream offset overflow")?;
            let g_end = g_start
                .checked_add(16)
                .context("ECMA-335 #GUID stream end overflow")?;
            ensure!(
                s_sz >= 16 && g_end <= dll.len(),
                "Truncated ECMA-335 #GUID stream"
            );
            return Ok(format_microsoft_guid(&dll[g_start..g_end]));
        }
    }

    bail!("ECMA-335 #GUID stream not found in assembly")
}

fn format_microsoft_guid(raw: &[u8]) -> String {
    let d1 = u32::from_le_bytes(raw[0..4].try_into().unwrap());
    let d2 = u16::from_le_bytes(raw[4..6].try_into().unwrap());
    let d3 = u16::from_le_bytes(raw[6..8].try_into().unwrap());
    format!(
        "{d1:08X}-{d2:04X}-{d3:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        raw[8], raw[9], raw[10], raw[11], raw[12], raw[13], raw[14], raw[15]
    )
}

// ============================================================================
// 3. Pure-Rust Wii U Clean Metadata Generators (Bit-Exact XML + TGA 2.0 + BTSND v2)
// ============================================================================

/// Generate `code/app.xml` bit-identically matching live `SlimeRancher_WiiU_NoLog-WUP.zip`
/// (`710` bytes, SHA-256 `0ab03800f3f30a4d8724d19f05e8495651750338d1440ac481be3eb3da56f9e7`).
pub fn generate_app_xml() -> String {
    concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<app type=\"complex\" access=\"777\">\n",
        "  <version type=\"unsignedInt\" length=\"4\">16</version>\n",
        "  <os_version type=\"hexBinary\" length=\"8\">000500101000400A</os_version>\n",
        "  <title_id type=\"hexBinary\" length=\"8\">0005000021000002</title_id>\n",
        "  <title_version type=\"hexBinary\" length=\"2\">0000</title_version>\n",
        "  <sdk_version type=\"unsignedInt\" length=\"4\">21301</sdk_version>\n",
        "  <app_type type=\"hexBinary\" length=\"4\">80000000</app_type>\n",
        "  <group_id type=\"hexBinary\" length=\"4\">00010000</group_id>\n",
        "  <os_mask type=\"hexBinary\" length=\"32\">0000000000000000000000000000000000000000000000000000000000000000</os_mask>\n",
        "  <common_id type=\"hexBinary\" length=\"8\">0000000000000000</common_id>\n",
        "</app>\n",
    )
    .to_string()
}

/// Generate `code/cos.xml` bit-identically matching live `SlimeRancher_WiiU_NoLog-WUP.zip`
/// (`4,169` bytes, SHA-256 `28b387018e1ce822eae988570176552e58f75217554cd4c9440c7e5ceeef6a01`).
pub fn generate_cos_xml() -> String {
    let perms: &[(&str, &str, &str)] = &[
        (" 1", "000000000000FF00", "BSP"),
        (" 3", "0000000000000007", "DK "),
        (" 9", "FFFFFFFFFFFFFFFF", "USB CLS DRV"),
        ("12", "0000000000000001", "UHS"),
        ("11", "0000000030BB3001", "FS "),
        ("13", "0000000000000011", "MCP"),
        ("14", "0000000000004000", "NIM"),
        ("15", "0000000000000003", "ACT (account)"),
        ("16", "0000000000000003", "FPD"),
        ("17", "0000000000000001", "BOSS"),
        ("18", "0000000000000001", "ACP"),
        ("19", "0000000000000001", "PDM"),
        ("20", "0000000000000003", "AC"),
        ("21", "0000000000000001", "NDM"),
        ("22", "0000000000000001", "NSEC"),
    ];
    let mut s = String::with_capacity(4200);
    s.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    s.push_str("<app type=\"complex\" access=\"777\">\n");
    s.push_str("  <version type=\"unsignedInt\" length=\"4\">20</version>\n");
    s.push_str("  <cmdFlags type=\"unsignedInt\" length=\"4\">0</cmdFlags>\n");
    s.push_str("  <argstr type=\"string\" length=\"4096\">Unity-master.rpx</argstr>\n");
    s.push_str("  <avail_size type=\"hexBinary\" length=\"4\">00000000</avail_size>\n");
    s.push_str("  <codegen_size type=\"hexBinary\" length=\"4\">00000000</codegen_size>\n");
    s.push_str("  <codegen_core type=\"hexBinary\" length=\"4\">00000001</codegen_core>\n");
    s.push_str("  <max_size type=\"hexBinary\" length=\"4\">80000000</max_size>\n");
    s.push_str("  <max_codesize type=\"hexBinary\" length=\"4\">");
    s.push_str(MAX_CODESIZE_HEX);
    s.push_str("</max_codesize>\n");
    s.push_str("  <overlay_arena type=\"hexBinary\" length=\"4\">00000000</overlay_arena>\n");
    s.push_str("  <permissions type=\"complex\">\n");
    for (idx, (grp, mask, comment)) in perms.iter().enumerate() {
        s.push_str(&format!("    <p{idx} type=\"complex\">\n"));
        s.push_str(&format!("      <group type=\"unsignedInt\" length=\"4\">{grp}</group>\n"));
        s.push_str(&format!("      <mask type=\"hexBinary\" length=\"8\">{mask}</mask>\n"));
        s.push_str(&format!("    </p{idx}>\n"));
        s.push_str(&format!("    <!--{comment}-->\n"));
    }
    s.push_str("  </permissions>\n");
    for tag in [
        "default_stack0_size",
        "default_stack1_size",
        "default_stack2_size",
        "default_redzone0_size",
        "default_redzone1_size",
        "default_redzone2_size",
    ] {
        s.push_str(&format!("  <{tag} type=\"hexBinary\" length=\"4\">00000000</{tag}>\n"));
    }
    for tag in [
        "exception_stack0_size",
        "exception_stack1_size",
        "exception_stack2_size",
    ] {
        s.push_str(&format!("  <{tag} type=\"hexBinary\" length=\"4\">00001000</{tag}>\n"));
    }
    s.push_str("  <num_codearea_heap_blocks type=\"unsignedInt\" length=\"4\">0</num_codearea_heap_blocks>\n");
    s.push_str("  <num_workarea_heap_blocks type=\"unsignedInt\" length=\"4\">0</num_workarea_heap_blocks>\n");
    s.push_str("</app>\n");
    s
}

/// Generate `meta/meta.xml` bit-identically matching live `SlimeRancher_WiiU_NoLog-WUP.zip`
/// (`9,781` bytes, SHA-256 `7bdc571973ec2f619e597fcd5a0bcabe390c1844dde3e0c570de89371a70fab5`).
pub fn generate_meta_xml() -> String {
    let langs = [
        "ja", "en", "fr", "de", "it", "es", "zhs", "ko", "nl", "pt", "ru", "zht",
    ];
    let mut s = String::with_capacity(9850);
    s.push_str(concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<menu type=\"complex\" access=\"777\">\n",
        "  <version type=\"unsignedInt\" length=\"4\">33</version>\n",
        "  <product_code type=\"string\" length=\"32\">WUP-P-SLIM</product_code>\n",
        "  <content_platform type=\"string\" length=\"32\">WUP</content_platform>\n",
        "  <company_code type=\"string\" length=\"8\">ZZZZ</company_code>\n",
        "  <mastering_date type=\"string\" length=\"32\">2012-04-02 12.34.56</mastering_date>\n",
        "  <logo_type type=\"unsignedInt\" length=\"4\">0</logo_type>\n",
        "  <app_launch_type type=\"hexBinary\" length=\"4\">00000000</app_launch_type>\n",
        "  <invisible_flag type=\"hexBinary\" length=\"4\">00000000</invisible_flag>\n",
        "  <no_managed_flag type=\"hexBinary\" length=\"4\">00000000</no_managed_flag>\n",
        "  <no_event_log type=\"hexBinary\" length=\"4\">00000000</no_event_log>\n",
        "  <no_icon_database type=\"hexBinary\" length=\"4\">00000000</no_icon_database>\n",
        "  <launching_flag type=\"hexBinary\" length=\"4\">00000004</launching_flag>\n",
        "  <install_flag type=\"hexBinary\" length=\"4\">00000000</install_flag>\n",
        "  <closing_msg type=\"unsignedInt\" length=\"4\">0</closing_msg>\n",
        "  <title_version type=\"unsignedInt\" length=\"4\">0</title_version>\n",
        "  <title_id type=\"hexBinary\" length=\"8\">0005000021000002</title_id>\n",
        "  <group_id type=\"hexBinary\" length=\"4\">00010000</group_id>\n",
        "  <boss_id type=\"hexBinary\" length=\"8\">0000000000000000</boss_id>\n",
        "  <os_version type=\"hexBinary\" length=\"8\">000500101000400A</os_version>\n",
        "  <app_size type=\"hexBinary\" length=\"8\">0000000000000000</app_size>\n",
        "  <common_save_size type=\"hexBinary\" length=\"8\">0000000004000000</common_save_size>\n",
        "  <account_save_size type=\"hexBinary\" length=\"8\">0000000004000000</account_save_size>\n",
        "  <common_boss_size type=\"hexBinary\" length=\"8\">0000000000000000</common_boss_size>\n",
        "  <account_boss_size type=\"hexBinary\" length=\"8\">0000000000000000</account_boss_size>\n",
        "  <save_no_rollback type=\"unsignedInt\" length=\"4\">0</save_no_rollback>\n",
        "  <join_game_id type=\"hexBinary\" length=\"4\">00000000</join_game_id>\n",
        "  <join_game_mode_mask type=\"hexBinary\" length=\"8\">0000000000000000</join_game_mode_mask>\n",
        "  <bg_daemon_enable type=\"unsignedInt\" length=\"4\">1</bg_daemon_enable>\n",
        "  <olv_accesskey type=\"unsignedInt\" length=\"4\">0</olv_accesskey>\n",
        "  <wood_tin type=\"unsignedInt\" length=\"4\">0</wood_tin>\n",
        "  <e_manual type=\"unsignedInt\" length=\"4\">0</e_manual>\n",
        "  <e_manual_version type=\"unsignedInt\" length=\"4\">0</e_manual_version>\n",
        "  <region type=\"hexBinary\" length=\"4\">FFFFFFFF</region>\n",
        "  <pc_cero type=\"unsignedInt\" length=\"4\">0</pc_cero>\n",
        "  <pc_esrb type=\"unsignedInt\" length=\"4\">0</pc_esrb>\n",
        "  <pc_bbfc type=\"unsignedInt\" length=\"4\">192</pc_bbfc>\n",
        "  <pc_usk type=\"unsignedInt\" length=\"4\">0</pc_usk>\n",
        "  <pc_pegi_gen type=\"unsignedInt\" length=\"4\">0</pc_pegi_gen>\n",
        "  <pc_pegi_fin type=\"unsignedInt\" length=\"4\">192</pc_pegi_fin>\n",
        "  <pc_pegi_prt type=\"unsignedInt\" length=\"4\">0</pc_pegi_prt>\n",
        "  <pc_pegi_bbfc type=\"unsignedInt\" length=\"4\">0</pc_pegi_bbfc>\n",
        "  <pc_cob type=\"unsignedInt\" length=\"4\">0</pc_cob>\n",
        "  <pc_grb type=\"unsignedInt\" length=\"4\">192</pc_grb>\n",
        "  <pc_cgsrr type=\"unsignedInt\" length=\"4\">192</pc_cgsrr>\n",
        "  <pc_oflc type=\"unsignedInt\" length=\"4\">0</pc_oflc>\n",
        "  <pc_reserved0 type=\"unsignedInt\" length=\"4\">192</pc_reserved0>\n",
        "  <pc_reserved1 type=\"unsignedInt\" length=\"4\">192</pc_reserved1>\n",
        "  <pc_reserved2 type=\"unsignedInt\" length=\"4\">192</pc_reserved2>\n",
        "  <pc_reserved3 type=\"unsignedInt\" length=\"4\">192</pc_reserved3>\n",
        "  <ext_dev_nunchaku type=\"unsignedInt\" length=\"4\">0</ext_dev_nunchaku>\n",
        "  <ext_dev_classic type=\"unsignedInt\" length=\"4\">0</ext_dev_classic>\n",
        "  <ext_dev_urcc type=\"unsignedInt\" length=\"4\">1</ext_dev_urcc>\n",
        "  <ext_dev_board type=\"unsignedInt\" length=\"4\">0</ext_dev_board>\n",
        "  <ext_dev_usb_keyboard type=\"unsignedInt\" length=\"4\">0</ext_dev_usb_keyboard>\n",
        "  <ext_dev_etc type=\"unsignedInt\" length=\"4\">0</ext_dev_etc>\n",
        "  <ext_dev_etc_name type=\"string\" length=\"512\">EtcDevice</ext_dev_etc_name>\n",
        "  <eula_version type=\"unsignedInt\" length=\"4\">0</eula_version>\n",
        "  <drc_use type=\"unsignedInt\" length=\"4\">1</drc_use>\n",
        "  <network_use type=\"unsignedInt\" length=\"4\">0</network_use>\n",
        "  <online_account_use type=\"unsignedInt\" length=\"4\">0</online_account_use>\n",
        "  <direct_boot type=\"unsignedInt\" length=\"4\">0</direct_boot>\n",
        "  <reserved_flag0 type=\"hexBinary\" length=\"4\">00000000</reserved_flag0>\n",
        "  <reserved_flag1 type=\"hexBinary\" length=\"4\">00000000</reserved_flag1>\n",
        "  <reserved_flag2 type=\"hexBinary\" length=\"4\">00000000</reserved_flag2>\n",
        "  <reserved_flag3 type=\"hexBinary\" length=\"4\">00000000</reserved_flag3>\n",
        "  <reserved_flag4 type=\"hexBinary\" length=\"4\">00000000</reserved_flag4>\n",
        "  <reserved_flag5 type=\"hexBinary\" length=\"4\">00000000</reserved_flag5>\n",
        "  <reserved_flag6 type=\"hexBinary\" length=\"4\">00000003</reserved_flag6>\n",
        "  <reserved_flag7 type=\"hexBinary\" length=\"4\">00000000</reserved_flag7>\n",
    ));
    for lang in langs {
        s.push_str(&format!(
            "  <longname_{lang} type=\"string\" length=\"512\">Slime Rancher</longname_{lang}>\n"
        ));
    }
    for lang in langs {
        s.push_str(&format!(
            "  <shortname_{lang} type=\"string\" length=\"256\">Slime Rancher</shortname_{lang}>\n"
        ));
    }
    for lang in langs {
        s.push_str(&format!(
            "  <publisher_{lang} type=\"string\" length=\"256\">Monomi Park</publisher_{lang}>\n"
        ));
    }
    for i in 0..32 {
        s.push_str(&format!(
            "  <add_on_unique_id{i} type=\"hexBinary\" length=\"4\">00000000</add_on_unique_id{i}>\n"
        ));
    }
    s.push_str("</menu>\n");
    s
}

/// Encode uncompressed bottom-left-origin TGA 2.0 matching Wii U Cafe OS `meta/*.tga` specs
/// (`iconTex.tga`: 128×128×32 = 65,580 B; `bootTvTex.tga`: 1280×720×24 = 2,764,844 B;
/// `bootDrcTex.tga`: 854×480×24 = 1,229,804 B; `bootLogoTex.tga`: 170×42×32 = 28,604 B).
pub fn encode_wiiu_tga2(rgba: &[u8], width: u16, height: u16, with_alpha: bool) -> Result<Vec<u8>> {
    let w = usize::from(width);
    let h = usize::from(height);
    ensure!(
        rgba.len() == w * h * 4,
        "Expected {} RGBA bytes for {}x{}, got {}",
        w * h * 4,
        width,
        height,
        rgba.len()
    );
    let bpp: u8 = if with_alpha { 32 } else { 24 };
    let desc: u8 = if with_alpha { 0x08 } else { 0x00 };
    let bytes_per_px = usize::from(bpp / 8);

    let mut out = Vec::with_capacity(18 + w * h * bytes_per_px + TGA_FOOTER.len());
    out.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.push(bpp);
    out.push(desc);

    for y in 0..h {
        let src_row = (h - 1 - y) * w * 4;
        for x in 0..w {
            let p = src_row + x * 4;
            out.push(rgba[p + 2]); // B
            out.push(rgba[p + 1]); // G
            out.push(rgba[p]); // R
            if with_alpha {
                out.push(rgba[p + 3]); // A
            }
        }
    }
    out.extend_from_slice(TGA_FOOTER);
    Ok(out)
}

/// Encode Wii U Cafe OS `bootSound.btsnd` (v2, 48 kHz 16-bit big-endian stereo PCM).
pub fn encode_wiiu_btsnd(stereo_s16: &[i16], loop_frame: u32) -> Result<Vec<u8>> {
    ensure!(
        stereo_s16.len() >= 2 && stereo_s16.len().is_multiple_of(2),
        "BTSND requires non-empty interleaved stereo PCM"
    );
    let frames = (stereo_s16.len() / 2) as u32;
    ensure!(
        frames <= 1_920_000 && loop_frame < frames,
        "BTSND frame count/loop out of Wii U Menu bounds (frames={frames}, loop={loop_frame})"
    );
    let mut out = Vec::with_capacity(8 + stereo_s16.len() * 2);
    out.extend_from_slice(&2u32.to_be_bytes());
    out.extend_from_slice(&loop_frame.to_be_bytes());
    for &sample in stereo_s16 {
        out.extend_from_slice(&sample.to_be_bytes());
    }
    Ok(out)
}

// ============================================================================
// 4. Pure-Rust Wii U Hardware GCADPCM Encoder, AX DSP Decoder & FSB5 Builder
//    (Clean-room port of `tools/gcadpcm_enc.c` + `tools/convert_slime_audio.py`)
// ============================================================================

const FSB5_MODE_GCADPCM: u32 = 6;
const FSB5_CHUNK_CHANNELS: u32 = 1;
const FSB5_CHUNK_FREQUENCY: u32 = 2;
const FSB5_CHUNK_DSPCOEFF: u32 = 7;

const FALLBACK_GCADPCM_COEFS: [[i16; 2]; 8] = [
    [0, 0],
    [2048, 0],
    [3072, -1024],
    [3584, -1536],
    [3840, -1792],
    [2560, -1024],
    [1536, -512],
    [3328, -1408],
];

#[derive(Clone, Copy, Default)]
struct AutoCorr2 {
    r0: f64,
    r1: f64,
    r2: f64,
}

#[derive(Clone, Copy, Default)]
struct LpcPred {
    a1: f64,
    a2: f64,
    c1: i16,
    c2: i16,
}

#[derive(Debug, Clone)]
pub struct GcadpcmEncoded {
    /// `46 * channels` bytes big-endian (`AXPBADPCM` + `AXPBADPCMLOOP` per channel).
    pub dspcoeff: Vec<u8>,
    /// 32-byte aligned GCADPCM frame payload (mono sequential / stereo 2-byte interleaved).
    pub payload: Vec<u8>,
    pub num_samples: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fsb5Info {
    pub mode: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub num_samples: u32,
    pub dspcoeff_len: usize,
    pub data_size: u32,
}

fn solve_lpc2(r0: f64, r1: f64, r2: f64) -> LpcPred {
    if r0 <= 1e-9 {
        return LpcPred::default();
    }
    let k1 = (-r1 / r0).clamp(-0.99, 0.99);
    let e1 = r0 * (1.0 - k1 * k1);
    let k2 = if e1 > 1e-9 {
        (-(r2 + k1 * r1) / e1).clamp(-0.99, 0.99)
    } else {
        0.0
    };
    let a1 = k1 + k2 * k1;
    let a2 = k2;
    let c1 = (-a1 * 2048.0).round().clamp(-32768.0, 32767.0) as i16;
    let c2 = (-a2 * 2048.0).round().clamp(-32768.0, 32767.0) as i16;
    LpcPred { a1, a2, c1, c2 }
}

fn lpc_error(ac: &AutoCorr2, p: &LpcPred) -> f64 {
    ac.r0 * (1.0 + p.a1 * p.a1 + p.a2 * p.a2)
        + 2.0 * ac.r1 * (p.a1 + p.a1 * p.a2)
        + 2.0 * ac.r2 * p.a2
}

fn compute_gcadpcm_coefs(pcm: &[i16]) -> [[i16; 2]; 8] {
    let num_samples = pcm.len();
    let num_frames = num_samples.div_ceil(14);
    if num_frames == 0 {
        return FALLBACK_GCADPCM_COEFS;
    }

    let mut frames = Vec::with_capacity(num_frames);
    for f in 0..num_frames {
        let base = f * 14;
        let (mut r0, mut r1, mut r2) = (0.0f64, 0.0f64, 0.0f64);
        for j in 0..14 {
            let idx = base + j;
            if idx >= num_samples {
                break;
            }
            let x0 = f64::from(pcm[idx]);
            let x1 = if idx >= 1 { f64::from(pcm[idx - 1]) } else { 0.0 };
            let x2 = if idx >= 2 { f64::from(pcm[idx - 2]) } else { 0.0 };
            r0 += x0 * x0;
            r1 += x0 * x1;
            r2 += x0 * x2;
        }
        if r0 > 10.0 {
            frames.push(AutoCorr2 { r0, r1, r2 });
        }
    }

    let active = frames.len();
    if active < 8 {
        let mut coefs = FALLBACK_GCADPCM_COEFS;
        if active > 0 {
            let (s0, s1, s2) = frames
                .iter()
                .fold((0.0, 0.0, 0.0), |a, x| (a.0 + x.r0, a.1 + x.r1, a.2 + x.r2));
            let p = solve_lpc2(s0, s1, s2);
            coefs[0] = [p.c1, p.c2];
        }
        return coefs;
    }

    let stride = if active > 65_536 {
        (active / 65_536).max(1)
    } else {
        1
    };

    let mut cb = [LpcPred::default(); 8];
    let mut k_cur = 1usize;
    {
        let (mut s0, mut s1, mut s2) = (0.0, 0.0, 0.0);
        let mut i = 0;
        while i < active {
            s0 += frames[i].r0;
            s1 += frames[i].r1;
            s2 += frames[i].r2;
            i += stride;
        }
        cb[0] = solve_lpc2(s0, s1, s2);
    }

    for _split in 0..3 {
        for k in 0..k_cur {
            cb[k + k_cur] = cb[k];
            let eps = 0.015;
            cb[k].a1 -= eps;
            cb[k + k_cur].a1 += eps;
            cb[k].a2 += eps * 0.5;
            cb[k + k_cur].a2 -= eps * 0.5;
        }
        k_cur *= 2;
        let iters = if k_cur == 8 { 8 } else { 4 };

        for _ in 0..iters {
            let mut sum_r0 = [0.0f64; 8];
            let mut sum_r1 = [0.0f64; 8];
            let mut sum_r2 = [0.0f64; 8];
            let mut cnt = [0u32; 8];
            let mut worst_err = -1.0f64;
            let mut worst_idx = 0usize;

            let mut i = 0;
            while i < active {
                let mut best_k = 0usize;
                let mut best_e = lpc_error(&frames[i], &cb[0]);
                for (k, pred) in cb.iter().enumerate().take(k_cur).skip(1) {
                    let e = lpc_error(&frames[i], pred);
                    if e < best_e {
                        best_e = e;
                        best_k = k;
                    }
                }
                sum_r0[best_k] += frames[i].r0;
                sum_r1[best_k] += frames[i].r1;
                sum_r2[best_k] += frames[i].r2;
                cnt[best_k] += 1;
                if best_e > worst_err {
                    worst_err = best_e;
                    worst_idx = i;
                }
                i += stride;
            }

            for k in 0..k_cur {
                if cnt[k] > 0 && sum_r0[k] > 1e-9 {
                    cb[k] = solve_lpc2(sum_r0[k], sum_r1[k], sum_r2[k]);
                } else {
                    cb[k] = solve_lpc2(frames[worst_idx].r0, frames[worst_idx].r1, frames[worst_idx].r2);
                }
            }
        }
    }

    let mut out = [[0i16; 2]; 8];
    for k in 0..8 {
        out[k] = [cb[k].c1, cb[k].c2];
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn try_encode_gcadpcm_frame(
    frame_pcm: &[i16],
    c1: i16,
    c2: i16,
    scale: i32,
    yn1_in: i16,
    yn2_in: i16,
    out_nibs: &mut [u8; 14],
) -> (f64, i16, i16, bool) {
    let step_fp = 2048i32 << scale;
    let half_step = step_fp >> 1;
    let mut h1 = yn1_in;
    let mut h2 = yn2_in;
    let mut mse = 0.0f64;
    let mut overflow = false;

    for (j, nib_slot) in out_nibs.iter_mut().enumerate() {
        let target = if j < frame_pcm.len() {
            i32::from(frame_pcm[j])
        } else {
            0
        };
        let pred_fp = i32::from(c1) * i32::from(h1) + i32::from(c2) * i32::from(h2);
        let diff_fp = (target << 11) - pred_fp;
        let mut nib = if diff_fp >= 0 {
            (diff_fp + half_step) / step_fp
        } else {
            -((-diff_fp + half_step) / step_fp)
        };
        if nib > 7 {
            nib = 7;
            overflow = true;
        } else if nib < -8 {
            nib = -8;
            overflow = true;
        }
        let dec = ((nib * step_fp + 1024 + pred_fp) >> 11).clamp(-32768, 32767) as i16;
        if j < frame_pcm.len() {
            let d = f64::from(target - i32::from(dec));
            mse += d * d;
        }
        h2 = h1;
        h1 = dec;
        *nib_slot = (nib & 0xF) as u8;
    }
    (mse, h1, h2, overflow)
}

fn encode_gcadpcm_channel(pcm: &[i16], coefs: &[[i16; 2]; 8]) -> (Vec<u8>, u8) {
    let num_samples = pcm.len();
    let num_frames = num_samples.div_ceil(14);
    let mut frames_out = vec![0u8; num_frames * 8];
    let mut yn1 = 0i16;
    let mut yn2 = 0i16;
    let mut first_ps = 0u8;

    for f in 0..num_frames {
        let base = f * 14;
        let valid = (num_samples - base).min(14);
        let fpcm = &pcm[base..base + valid];

        let mut best_mse = f64::INFINITY;
        let mut best_p = 0usize;
        let mut best_scale = 0i32;
        let mut best_nibs = [0u8; 14];
        let mut best_h1 = 0i16;
        let mut best_h2 = 0i16;

        for (p, &[c1, c2]) in coefs.iter().enumerate() {
            let (mut max_pos, mut max_neg) = (0i32, 0i32);
            let (mut ph1, mut ph2) = (yn1, yn2);
            for &s in fpcm {
                let pred = (i32::from(c1) * i32::from(ph1) + i32::from(c2) * i32::from(ph2) + 1024) >> 11;
                let err = i32::from(s) - pred;
                if err > max_pos {
                    max_pos = err;
                }
                if -err > max_neg {
                    max_neg = -err;
                }
                ph2 = ph1;
                ph1 = s;
            }
            let mut est_scale = 0i32;
            while est_scale < 12 && (max_pos > (7 << est_scale) || max_neg > (8 << est_scale)) {
                est_scale += 1;
            }
            let s_lo = (est_scale - 1).max(0);
            let s_hi = (est_scale + 1).min(12);

            for s in s_lo..=12 {
                let mut nibs = [0u8; 14];
                let (mse, h1, h2, ovf) =
                    try_encode_gcadpcm_frame(fpcm, c1, c2, s, yn1, yn2, &mut nibs);
                if mse < best_mse {
                    best_mse = mse;
                    best_p = p;
                    best_scale = s;
                    best_nibs = nibs;
                    best_h1 = h1;
                    best_h2 = h2;
                }
                if s >= s_hi && !ovf {
                    break;
                }
            }
        }

        let ps = (((best_p & 7) << 4) | ((best_scale as usize) & 0xF)) as u8;
        if f == 0 {
            first_ps = ps;
        }
        let dst = &mut frames_out[f * 8..f * 8 + 8];
        dst[0] = ps;
        for j in 0..7 {
            dst[1 + j] = (best_nibs[2 * j] << 4) | (best_nibs[2 * j + 1] & 0xF);
        }
        yn1 = best_h1;
        yn2 = best_h2;
    }

    (frames_out, first_ps)
}

/// Encode 16-bit interleaved PCM (1 or 2 channels) into Nintendo Wii U AX hardware GCADPCM
/// matching `tools/gcadpcm_enc.c` and Unity 5.6.5p4 `FMOD_SOUND_FORMAT_GCADPCM`.
pub fn encode_gcadpcm(interleaved_pcm: &[i16], channels: u16) -> Result<GcadpcmEncoded> {
    ensure!(
        channels == 1 || channels == 2,
        "GCADPCM encoder supports 1 or 2 channels (got {channels})"
    );
    let ch = usize::from(channels);
    ensure!(
        interleaved_pcm.len().is_multiple_of(ch),
        "Interleaved PCM sample count not divisible by channels"
    );
    let real_samples = interleaved_pcm.len() / ch;
    let num_samples = real_samples.max(1);
    let num_frames = num_samples.div_ceil(14);
    let ch_bytes = num_frames * 8;

    let mut ch_enc = Vec::with_capacity(ch);
    let mut dspcoeff = vec![0u8; ch * 46];

    for c in 0..ch {
        let mut mono = vec![0i16; num_samples];
        for i in 0..real_samples {
            mono[i] = interleaved_pcm[i * ch + c];
        }
        let coefs = compute_gcadpcm_coefs(&mono);
        let (enc, first_ps) = encode_gcadpcm_channel(&mono, &coefs);
        ch_enc.push(enc);

        let cb = &mut dspcoeff[c * 46..c * 46 + 46];
        for (k, &[c1, c2]) in coefs.iter().enumerate() {
            cb[k * 4..k * 4 + 2].copy_from_slice(&c1.to_be_bytes());
            cb[k * 4 + 2..k * 4 + 4].copy_from_slice(&c2.to_be_bytes());
        }
        cb[32..34].copy_from_slice(&0u16.to_be_bytes()); // gain
        cb[34..36].copy_from_slice(&u16::from(first_ps).to_be_bytes()); // pred_scale
        cb[36..38].copy_from_slice(&0i16.to_be_bytes()); // yn1
        cb[38..40].copy_from_slice(&0i16.to_be_bytes()); // yn2
        cb[40..42].copy_from_slice(&u16::from(first_ps).to_be_bytes()); // loop_pred_scale
        cb[42..44].copy_from_slice(&0i16.to_be_bytes()); // loop_yn1
        cb[44..46].copy_from_slice(&0i16.to_be_bytes()); // loop_yn2
    }

    let raw_payload_sz = ch_bytes * ch;
    let padded_payload_sz = (raw_payload_sz + 31) & !31;
    let mut payload = vec![0u8; padded_payload_sz];
    if ch == 1 {
        payload[..ch_bytes].copy_from_slice(&ch_enc[0]);
    } else {
        // 2-byte stereo interleave matching FMOD::Sample::unlock
        let words = ch_bytes / 2;
        for w in 0..words {
            payload[w * 4] = ch_enc[0][w * 2];
            payload[w * 4 + 1] = ch_enc[0][w * 2 + 1];
            payload[w * 4 + 2] = ch_enc[1][w * 2];
            payload[w * 4 + 3] = ch_enc[1][w * 2 + 1];
        }
    }

    Ok(GcadpcmEncoded {
        dspcoeff,
        payload,
        num_samples: num_samples as u32,
        channels,
    })
}

/// Exact Wii U Latte AX hardware DSP GCADPCM decoder (for verification & round-trip SNR checks).
pub fn decode_gcadpcm_channel(frames: &[u8], num_samples: u32, coeff_block: &[u8]) -> Result<Vec<i16>> {
    ensure!(coeff_block.len() >= 46, "GCADPCM coeff block must be 46 bytes");
    let mut coefs = [[0i16; 2]; 8];
    for (i, pair) in coefs.iter_mut().enumerate() {
        pair[0] = i16::from_be_bytes([coeff_block[i * 4], coeff_block[i * 4 + 1]]);
        pair[1] = i16::from_be_bytes([coeff_block[i * 4 + 2], coeff_block[i * 4 + 3]]);
    }
    let mut h1 = i16::from_be_bytes([coeff_block[36], coeff_block[37]]);
    let mut h2 = i16::from_be_bytes([coeff_block[38], coeff_block[39]]);

    let num_frames = (num_samples as usize).div_ceil(14);
    ensure!(frames.len() >= num_frames * 8, "Truncated GCADPCM frame buffer");
    let mut out = Vec::with_capacity(num_samples as usize);

    for f in 0..num_frames {
        let src = &frames[f * 8..f * 8 + 8];
        let hdr = src[0];
        let pred = ((hdr >> 4) & 7) as usize;
        let scale = i32::from(hdr & 0xF);
        let c1 = i32::from(coefs[pred][0]);
        let c2 = i32::from(coefs[pred][1]);
        let step_fp = 2048i32 << scale;

        for j in 0..14 {
            if out.len() >= num_samples as usize {
                break;
            }
            let b = src[1 + (j >> 1)];
            let mut nib = if (j & 1) == 0 {
                i32::from((b >> 4) & 0xF)
            } else {
                i32::from(b & 0xF)
            };
            if nib >= 8 {
                nib -= 16;
            }
            let s = ((nib * step_fp + 1024 + c1 * i32::from(h1) + c2 * i32::from(h2)) >> 11)
                .clamp(-32768, 32767) as i16;
            out.push(s);
            h2 = h1;
            h1 = s;
        }
    }
    Ok(out)
}

fn fsb5_freq_index(freq: u32) -> Option<u64> {
    match freq {
        4000 => Some(0),
        8000 => Some(1),
        11000 => Some(2),
        12000 => Some(3),
        16000 => Some(4),
        22050 => Some(5),
        24000 => Some(6),
        32000 => Some(7),
        44100 => Some(8),
        48000 => Some(9),
        96000 => Some(10),
        _ => None,
    }
}

fn fsb5_freq_from_index(idx: u64) -> u32 {
    match idx {
        0 => 4000,
        1 => 8000,
        2 => 11000,
        3 => 12000,
        4 => 16000,
        5 => 22050,
        6 => 24000,
        7 => 32000,
        8 => 44100,
        9 => 48000,
        10 => 96000,
        _ => 0,
    }
}

/// Build a 32-byte aligned Wii U FMOD `FSB5` v1 `GCADPCM` (`mode=6`) single-sample container
/// bit-exact with `tools/convert_slime_audio.py::build_fsb5`.
pub fn build_fsb5_gcadpcm(
    encoded: &GcadpcmEncoded,
    sample_rate: u32,
    unique_key: &str,
) -> Result<Vec<u8>> {
    ensure!(
        encoded.dspcoeff.len() == usize::from(encoded.channels) * 46,
        "Invalid DSPCOEFF length"
    );
    let mut payload = encoded.payload.clone();
    if !payload.len().is_multiple_of(32) {
        payload.resize((payload.len() + 31) & !31, 0);
    }

    let mut chunks: Vec<(u32, Vec<u8>)> = Vec::new();
    let freq_idx = match fsb5_freq_index(sample_rate) {
        Some(idx) => idx,
        None => {
            chunks.push((FSB5_CHUNK_FREQUENCY, sample_rate.to_le_bytes().to_vec()));
            0
        }
    };
    let ch_idx: u64 = match encoded.channels {
        1 => 0,
        2 => 1,
        other => {
            chunks.push((FSB5_CHUNK_CHANNELS, vec![other as u8]));
            0
        }
    };
    chunks.push((FSB5_CHUNK_DSPCOEFF, encoded.dspcoeff.clone()));

    let sample_hdr: u64 = 1u64
        | ((freq_idx & 0xF) << 1)
        | ((ch_idx & 0x3) << 5)
        | ((u64::from(encoded.num_samples) & 0x3FFF_FFFF) << 34);

    let mut shdr = Vec::with_capacity(128);
    shdr.extend_from_slice(&sample_hdr.to_le_bytes());
    for (i, (ctype, cdata)) in chunks.iter().enumerate() {
        let more: u32 = if i + 1 < chunks.len() { 1 } else { 0 };
        let cval = (more & 1) | (((cdata.len() as u32) & 0x00FF_FFFF) << 1) | ((ctype & 0x7F) << 25);
        shdr.extend_from_slice(&cval.to_le_bytes());
        shdr.extend_from_slice(cdata);
    }
    let pad = (32 - ((60 + shdr.len()) % 32)) % 32;
    shdr.resize(shdr.len() + pad, 0);

    let key_hash = Sha256::digest(unique_key.as_bytes());
    let mut out = Vec::with_capacity(60 + shdr.len() + payload.len());
    out.extend_from_slice(b"FSB5");
    out.extend_from_slice(&1u32.to_le_bytes()); // version = 1
    out.extend_from_slice(&1u32.to_le_bytes()); // num_samples = 1
    out.extend_from_slice(&(shdr.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // name_table_size = 0
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&FSB5_MODE_GCADPCM.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // zero + compat_hash
    out.extend_from_slice(&key_hash[..16]);
    out.extend_from_slice(&shdr);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Validate and inspect an `FSB5` v1 single-sample container.
pub fn inspect_fsb5(data: &[u8]) -> Result<Fsb5Info> {
    ensure!(data.len() >= 68 && &data[0..4] == b"FSB5", "Not a valid FSB5 blob");
    let ver = u32::from_le_bytes(data[4..8].try_into().unwrap());
    let ntracks = u32::from_le_bytes(data[8..12].try_into().unwrap());
    let shdr_sz = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    let name_sz = u32::from_le_bytes(data[16..20].try_into().unwrap()) as usize;
    let data_sz = u32::from_le_bytes(data[20..24].try_into().unwrap());
    let mode = u32::from_le_bytes(data[24..28].try_into().unwrap());
    ensure!(
        ver == 1 && ntracks == 1 && name_sz == 0 && 60 + shdr_sz + (data_sz as usize) == data.len(),
        "Invalid FSB5 header geometry"
    );
    ensure!(
        (60 + shdr_sz).is_multiple_of(32) && data_sz.is_multiple_of(32),
        "FSB5 is not 32-byte aligned"
    );

    let shdr = &data[60..60 + shdr_sz];
    let sval = u64::from_le_bytes(shdr[0..8].try_into().unwrap());
    let has_chunks = (sval & 1) != 0;
    let mut sample_rate = fsb5_freq_from_index((sval >> 1) & 0xF);
    let mut channels: u16 = match (sval >> 5) & 0x3 {
        0 => 1,
        1 => 2,
        2 => 6,
        _ => 8,
    };
    let num_samples = ((sval >> 34) & 0x3FFF_FFFF) as u32;

    let mut dspcoeff_len = 0usize;
    let mut p = 8usize;
    while has_chunks && p + 4 <= shdr.len() {
        let chdr = u32::from_le_bytes(shdr[p..p + 4].try_into().unwrap());
        let more = (chdr & 1) != 0;
        let csz = ((chdr >> 1) & 0x00FF_FFFF) as usize;
        let ctype = (chdr >> 25) & 0x7F;
        ensure!(p + 4 + csz <= shdr.len(), "Truncated FSB5 chunk");
        let cdata = &shdr[p + 4..p + 4 + csz];
        if ctype == FSB5_CHUNK_FREQUENCY && csz == 4 {
            sample_rate = u32::from_le_bytes(cdata.try_into().unwrap());
        } else if ctype == FSB5_CHUNK_CHANNELS && csz == 1 {
            channels = u16::from(cdata[0]);
        } else if ctype == FSB5_CHUNK_DSPCOEFF {
            dspcoeff_len = csz;
        }
        p += 4 + csz;
        if !more {
            break;
        }
    }

    Ok(Fsb5Info {
        mode,
        sample_rate,
        channels,
        num_samples,
        dspcoeff_len,
        data_size: data_sz,
    })
}

// ============================================================================
// 5. Pure-Rust Wii U Unity 5.6.5p4 Donor RPX Inspector & Console Patcher
//    (Clean-room port of `tools/patch_slime_rpx.py` — zero copyrighted bytes!)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WiiuUnityRpxReport {
    pub size_bytes: usize,
    pub sha256: String,
    pub detected_unity_version: Option<String>,
    pub crcs_valid: bool,
    pub ax_drc_patch_state: String,
    pub drc_buffer_enabled: Option<bool>,
    pub is_unofficial_cuphead_donor: bool,
}

fn decompress_rpx_section(flags: u32, raw: &[u8]) -> Result<Vec<u8>> {
    if (flags & SHF_RPL_ZLIB) != 0 {
        let len_hdr = raw.get(0..4).context("Truncated zlib RPX section")?;
        let uncomp_len = u32::from_be_bytes(len_hdr.try_into().unwrap()) as usize;
        ensure!(
            uncomp_len <= MAX_RPX_SECTION_BYTES,
            "RPX zlib section declared size ({uncomp_len} B) exceeds 256 MiB safety cap"
        );
        let limit = (uncomp_len as u64)
            .checked_add(1)
            .context("RPX zlib length limit overflow")?;
        let mut dec = ZlibDecoder::new(Cursor::new(&raw[4..])).take(limit);
        let mut out = Vec::with_capacity(uncomp_len.min(MAX_RPX_PREALLOC_BYTES));
        dec.read_to_end(&mut out)?;
        ensure!(
            out.len() == uncomp_len,
            "RPX zlib section length mismatch ({} != {uncomp_len})",
            out.len()
        );
        Ok(out)
    } else {
        ensure!(
            raw.len() <= MAX_RPX_SECTION_BYTES,
            "RPX uncompressed section size ({} B) exceeds 256 MiB safety cap",
            raw.len()
        );
        Ok(raw.to_vec())
    }
}

fn compress_rpx_section(flags: u32, plain: &[u8]) -> Result<Vec<u8>> {
    if (flags & SHF_RPL_ZLIB) != 0 {
        let plain_len_u32 = u32::try_from(plain.len())
            .context("RPX section uncompressed size exceeds u32")?;
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::new(6));
        enc.write_all(plain)?;
        let comp = enc.finish()?;
        let mut buf = Vec::with_capacity(4 + comp.len());
        buf.extend_from_slice(&plain_len_u32.to_be_bytes());
        buf.extend_from_slice(&comp);
        Ok(buf)
    } else {
        Ok(plain.to_vec())
    }
}

fn rpx_section_slice<'a>(data: &'a [u8], sh: &[u32; 10]) -> Result<&'a [u8]> {
    let off = usize::try_from(sh[4]).context("RPX section offset overflow")?;
    let sz = usize::try_from(sh[5]).context("RPX section size overflow")?;
    let end = off.checked_add(sz).context("RPX section bounds overflow")?;
    data.get(off..end).ok_or_else(|| {
        anyhow!(
            "RPX section slice [{off:#x}..{end:#x}] out of bounds (file len {:#x})",
            data.len()
        )
    })
}

fn parse_rpx_shdrs(data: &[u8]) -> Result<(usize, Vec<[u32; 10]>)> {
    ensure!(
        data.len() >= 52 && data.get(0..4) == Some(b"\x7fELF".as_slice()),
        "Not a Wii U ELF/RPX file"
    );
    let e_shoff = u32::from_be_bytes(data[32..36].try_into().unwrap()) as usize;
    let e_shentsize = u16::from_be_bytes(data[46..48].try_into().unwrap()) as usize;
    let e_shnum = u16::from_be_bytes(data[48..50].try_into().unwrap()) as usize;
    ensure!(
        e_shentsize == 40,
        "Invalid RPX section header entry size: {e_shentsize}"
    );
    let table_bytes = e_shnum
        .checked_mul(40)
        .context("RPX section header table size overflow")?;
    let table_end = e_shoff
        .checked_add(table_bytes)
        .context("RPX section header table offset overflow")?;
    ensure!(table_end <= data.len(), "Invalid RPX section header table");
    let mut shdrs = Vec::with_capacity(e_shnum);
    for i in 0..e_shnum {
        let base = e_shoff + i * 40;
        let row = data
            .get(base..base + 40)
            .context("Truncated RPX section header")?;
        let mut sh = [0u32; 10];
        for (j, slot) in sh.iter_mut().enumerate() {
            *slot = u32::from_be_bytes(row[j * 4..j * 4 + 4].try_into().unwrap());
        }
        shdrs.push(sh);
    }
    Ok((e_shoff, shdrs))
}

/// Inspect a user-supplied Wii U `Unity-master.rpx` without requiring any external tools.
pub fn inspect_wiiu_unity_rpx(data: &[u8]) -> Result<WiiuUnityRpxReport> {
    let (_, shdrs) = parse_rpx_shdrs(data)?;
    let crc_idx = shdrs
        .iter()
        .position(|sh| sh[1] == SHT_RPL_CRCS)
        .ok_or_else(|| anyhow!("Missing SHT_RPL_CRCS section in RPX"))?;
    let crc_sh = shdrs[crc_idx];
    let crc_raw = rpx_section_slice(data, &crc_sh)?;
    let crc_bytes = decompress_rpx_section(crc_sh[2], crc_raw)?;

    let mut detected_unity_version = None;
    let mut crcs_valid = true;
    let mut ax_drc_patch_state = "not_found".to_string();
    let mut drc_buffer_enabled = None;
    let mut is_unofficial_cuphead_donor = false;

    if data
        .windows(b"CupheadLibrary".len())
        .any(|w| w == b"CupheadLibrary")
    {
        is_unofficial_cuphead_donor = true;
    }

    for (i, sh) in shdrs.iter().enumerate() {
        let (sh_type, sh_flags, sh_addr, sh_off, sh_sz) = (sh[1], sh[2], sh[3], sh[4], sh[5]);
        if sh_type == SHT_NOBITS || sh_off == 0 || sh_sz == 0 {
            continue;
        }
        let raw = rpx_section_slice(data, sh)?;
        let sec = decompress_rpx_section(sh_flags, raw)?;

        if i != crc_idx {
            if let Some(crc_slice) = i
                .checked_mul(4)
                .and_then(|o| o.checked_add(4).and_then(|e| crc_bytes.get(o..e)))
            {
                let expected_crc = u32::from_be_bytes(crc_slice.try_into().unwrap());
                if expected_crc != 0 && crc32fast::hash(&sec) != expected_crc {
                    crcs_valid = false;
                }
            }
        }

        if sh_type == SHT_PROGBITS {
            if detected_unity_version.is_none() {
                if let Some(pos) = sec.windows(b"5.6.5p4".len()).position(|w| w == b"5.6.5p4") {
                    let end = sec[pos..]
                        .iter()
                        .position(|&b| {
                            !(b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
                        })
                        .unwrap_or(7)
                        .min(32)
                        .min(sec.len() - pos);
                    detected_unity_version =
                        Some(String::from_utf8_lossy(&sec[pos..pos + end]).to_string());
                }
            }
            if !is_unofficial_cuphead_donor
                && sec
                    .windows(b"CupheadLibrary".len())
                    .any(|w| w == b"CupheadLibrary")
            {
                is_unofficial_cuphead_donor = true;
            }
            let sec_start = u64::from(sh_addr);
            let sec_end = sec_start.saturating_add(sec.len() as u64);
            let patch_va = u64::from(AX_DRC_MIX_PATCH_VA);
            if sec_start <= patch_va && patch_va + 4 <= sec_end {
                let off = (patch_va - sec_start) as usize;
                if let Some(cur) = sec.get(off..off + 4) {
                    ax_drc_patch_state = if cur == AX_DRC_MIX_ORIGINAL {
                        "unpatched_stock".to_string()
                    } else if cur == AX_DRC_MIX_PATCHED {
                        "patched_ax_drc_tv_and_gamepad".to_string()
                    } else {
                        format!("unexpected_bytes_{}", hex::encode(cur))
                    };
                }
            }
            let drc_va = u64::from(DRC_BUFFER_DISABLED_VA);
            if sec_start <= drc_va && drc_va < sec_end {
                let off = (drc_va - sec_start) as usize;
                if let Some(&b) = sec.get(off) {
                    drc_buffer_enabled = Some(b == 0);
                }
            }
        }
    }

    Ok(WiiuUnityRpxReport {
        size_bytes: data.len(),
        sha256: hex::encode(Sha256::digest(data)),
        detected_unity_version,
        crcs_valid,
        ax_drc_patch_state,
        drc_buffer_enabled,
        is_unofficial_cuphead_donor,
    })
}

/// Apply the console 4-byte `AX_DRC_MIX_PATCH` (`0x0465D2AC: 41820008 -> 60000000`) to a stock
/// Unity 5.6.5p4 Wii U `Unity-master.rpx`, keeping stock PhysX `SqAABBTree` BVH and
/// `IsDRCBufferDisabled = 0`, and recomputing `SHT_RPL_CRCS`.
pub fn patch_wiiu_unity_rpx_ax_drc(src_data: &[u8]) -> Result<Vec<u8>> {
    let (e_shoff, mut shdrs) = parse_rpx_shdrs(src_data)?;
    let shdr_table_bytes = shdrs
        .len()
        .checked_mul(40)
        .context("RPX section header table size overflow")?;
    let shdr_table_end = e_shoff
        .checked_add(shdr_table_bytes)
        .context("RPX section header table end overflow")?;

    let crc_idx = shdrs
        .iter()
        .position(|sh| sh[1] == SHT_RPL_CRCS)
        .ok_or_else(|| anyhow!("Missing SHT_RPL_CRCS section in RPX"))?;

    let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(shdrs.len());
    for sh in &shdrs {
        if sh[1] != SHT_NOBITS && sh[4] != 0 && sh[5] != 0 {
            payloads.push(rpx_section_slice(src_data, sh)?.to_vec());
        } else {
            payloads.push(Vec::new());
        }
    }

    let crc_flags = shdrs[crc_idx][2];
    let mut crc_bytes = decompress_rpx_section(crc_flags, &payloads[crc_idx])?;
    let mut patched = false;

    for (idx, sh) in shdrs.iter_mut().enumerate() {
        let (sh_type, sh_flags, sh_addr, sh_off, sh_sz) = (sh[1], sh[2], sh[3], sh[4], sh[5]);
        if sh_type != SHT_PROGBITS || sh_off == 0 || sh_sz == 0 || sh_addr > AX_DRC_MIX_PATCH_VA {
            continue;
        }
        let uncomp_len = if (sh_flags & SHF_RPL_ZLIB) != 0 {
            let hdr = payloads[idx]
                .get(0..4)
                .ok_or_else(|| anyhow!("Truncated zlib RPX section {idx}"))?;
            u32::from_be_bytes(hdr.try_into().unwrap())
        } else {
            sh_sz
        };
        let patch_va = u64::from(AX_DRC_MIX_PATCH_VA);
        if patch_va + 4 > u64::from(sh_addr) + u64::from(uncomp_len) {
            continue;
        }

        let mut sec = decompress_rpx_section(sh_flags, &payloads[idx])?;
        let off = (patch_va - u64::from(sh_addr)) as usize;
        let off_end = off.checked_add(4).context("RPX patch offset overflow")?;
        let cur = sec
            .get(off..off_end)
            .ok_or_else(|| anyhow!("RPX patch offset out of section {idx} bounds"))?;
        ensure!(
            cur == AX_DRC_MIX_ORIGINAL,
            "Unexpected instruction at VA {AX_DRC_MIX_PATCH_VA:#010x}: got {}, expected {}",
            hex::encode(cur),
            hex::encode(AX_DRC_MIX_ORIGINAL)
        );
        sec[off..off_end].copy_from_slice(&AX_DRC_MIX_PATCHED);

        let new_crc = crc32fast::hash(&sec);
        let crc_off = idx.checked_mul(4).context("RPX CRC index overflow")?;
        let crc_end = crc_off.checked_add(4).context("RPX CRC end overflow")?;
        let crc_bytes_len = crc_bytes.len();
        let crc_slot = crc_bytes.get_mut(crc_off..crc_end).ok_or_else(|| {
            anyhow!("SHT_RPL_CRCS too small for section {idx} ({crc_bytes_len} bytes)")
        })?;
        crc_slot.copy_from_slice(&new_crc.to_be_bytes());

        let new_payload = compress_rpx_section(sh_flags, &sec)?;
        sh[5] = u32::try_from(new_payload.len())
            .context("Patched RPX section size exceeds u32")?;
        payloads[idx] = new_payload;
        patched = true;
        break;
    }

    ensure!(
        patched,
        "Could not locate PROGBITS section containing VA {AX_DRC_MIX_PATCH_VA:#010x}"
    );
    let encoded_crc = compress_rpx_section(crc_flags, &crc_bytes)?;
    shdrs[crc_idx][5] =
        u32::try_from(encoded_crc.len()).context("Encoded SHT_RPL_CRCS size exceeds u32")?;
    payloads[crc_idx] = encoded_crc;

    let mut data_sections: Vec<(u32, usize)> = shdrs
        .iter()
        .enumerate()
        .filter(|(_, sh)| sh[1] != SHT_NOBITS && sh[4] != 0 && sh[5] != 0)
        .map(|(i, sh)| (sh[4], i))
        .collect();
    ensure!(!data_sections.is_empty(), "RPX contains no data sections");
    data_sections.sort_unstable();
    let first_data_off = data_sections[0].0 as usize;
    ensure!(
        first_data_off >= 52 && first_data_off <= src_data.len(),
        "Invalid RPX first data section offset ({first_data_off:#x})"
    );

    let shdrs_before_data = if shdr_table_end <= first_data_off {
        true
    } else if e_shoff >= first_data_off {
        false
    } else {
        bail!("RPX section header table overlaps section data");
    };

    let mut out = src_data
        .get(..first_data_off)
        .context("RPX prefix out of bounds")?
        .to_vec();
    for (_, idx) in data_sections {
        let align = shdrs[idx][8] as usize;
        ensure!(
            align == 0 || align.is_power_of_two(),
            "Invalid non-power-of-two RPX section alignment ({align}) in section {idx}"
        );
        let a = if align <= 0x10000 { align.max(64) } else { 64 };
        let pos = out
            .len()
            .checked_add(a - 1)
            .map(|v| v & !(a - 1))
            .context("RPX section alignment offset overflow")?;
        if pos > out.len() {
            out.resize(pos, 0);
        }
        shdrs[idx][4] = u32::try_from(pos).context("RPX output section offset exceeds u32")?;
        shdrs[idx][5] =
            u32::try_from(payloads[idx].len()).context("RPX output section size exceeds u32")?;
        out.extend_from_slice(&payloads[idx]);
    }

    if shdrs_before_data {
        for (i, sh) in shdrs.iter().enumerate() {
            let base = e_shoff + i * 40;
            let row = out
                .get_mut(base..base + 40)
                .context("RPX section header write out of bounds")?;
            for (j, &field) in sh.iter().enumerate() {
                row[j * 4..j * 4 + 4].copy_from_slice(&field.to_be_bytes());
            }
        }
    } else {
        let sh_pos = out
            .len()
            .checked_add(3)
            .map(|v| v & !3)
            .context("RPX relocated section header offset overflow")?;
        if sh_pos > out.len() {
            out.resize(sh_pos, 0);
        }
        let sh_pos_u32 =
            u32::try_from(sh_pos).context("RPX relocated section header offset exceeds u32")?;
        out[32..36].copy_from_slice(&sh_pos_u32.to_be_bytes());
        for sh in &shdrs {
            for &field in sh {
                out.extend_from_slice(&field.to_be_bytes());
            }
        }
    }

    Ok(out)
}

// ============================================================================
// 6. SlimeRancherBuilder (`ByoaBuilder` Implementation)
// ============================================================================

pub struct SlimeRancherBuilder;

impl SlimeRancherBuilder {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SlimeRancherBuilder {
    fn default() -> Self {
        Self::new()
    }
}

struct ProbedPcCopy {
    app_info: String,
    unity_header: UnitySerializedHeader,
    assembly_csharp_mvid: Option<String>,
    assembly_csharp_sha256: Option<String>,
    has_unity_player_dll: bool,
    has_mono_bleeding_edge: bool,
    gog_game_id: Option<String>,
    gog_build_id: Option<String>,
    inno_setup_version: Option<String>,
    store_label: Option<&'static str>,
    file_count: usize,
    data_prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AppInfoMatch {
    SlimeRancher1,
    SlimeRancherSequel { product: String },
    OtherGame,
    Invalid,
}

fn classify_app_info(raw: &str) -> AppInfoMatch {
    let cleaned = raw.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = cleaned
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() < 2 {
        return AppInfoMatch::Invalid;
    }
    let company = lines[0];
    let product = lines[1];
    if product.eq_ignore_ascii_case("Slime Rancher") {
        if company.eq_ignore_ascii_case("Monomi Park") {
            return AppInfoMatch::SlimeRancher1;
        }
        return AppInfoMatch::OtherGame;
    }
    let prod_low = product.to_ascii_lowercase();
    if prod_low.starts_with("slime rancher ")
        || prod_low.starts_with("slimerancher2")
        || prod_low == "slime rancher 2"
    {
        return AppInfoMatch::SlimeRancherSequel {
            product: product.to_string(),
        };
    }
    AppInfoMatch::OtherGame
}

fn prefix_ends_with_segment(prefix_no_slash_low: &str, seg_low: &str) -> bool {
    prefix_no_slash_low == seg_low || prefix_no_slash_low.ends_with(&format!("/{seg_low}"))
}

enum DataPrefixMatch {
    SlimeRancher1 { prefix: String, app_info: String },
    Sequel { prefix: String, product: String },
    MissingAppInfo { prefix: String },
    NotFound,
}

fn find_slime_data_prefix(source: &dyn VirtualSource, entries: &[VirtualEntry]) -> DataPrefixMatch {
    let mut sr1_candidates: Vec<(String, String)> = Vec::new();
    let mut sequel_hit: Option<(String, String)> = None;
    let mut rejected_prefixes: HashSet<String> = HashSet::new();

    // Pass 1: inspect ALL candidate `app.info` entries (never stopping at an unrelated first match).
    for e in entries {
        let low = e.path.to_ascii_lowercase();
        let prefix = if low == "app.info" {
            String::new()
        } else if low.ends_with("/app.info") {
            e.path[..e.path.len() - "app.info".len()].to_string()
        } else {
            continue;
        };
        let prefix_low = prefix.to_ascii_lowercase();
        if e.size > 4096 {
            rejected_prefixes.insert(prefix_low);
            continue;
        }
        let Ok(bytes) = source.read_file(&e.path) else {
            rejected_prefixes.insert(prefix_low);
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).trim().to_string();
        match classify_app_info(&text) {
            AppInfoMatch::SlimeRancher1 => {
                sr1_candidates.push((prefix, text));
            }
            AppInfoMatch::SlimeRancherSequel { product } => {
                if sequel_hit.is_none() {
                    sequel_hit = Some((prefix, product));
                }
                rejected_prefixes.insert(prefix_low);
            }
            AppInfoMatch::OtherGame | AppInfoMatch::Invalid => {
                rejected_prefixes.insert(prefix_low);
            }
        }
    }

    if !sr1_candidates.is_empty() {
        // Prefer standard PC layouts (`SlimeRancher_Data/`, `Contents/Resources/Data/`, root) over others.
        sr1_candidates.sort_by_key(|(prefix, _)| {
            let trimmed = prefix.trim_end_matches('/').to_ascii_lowercase();
            let has_ggm = source.find_path_ci(&format!("{prefix}globalgamemanagers")).is_some()
                || source.find_path_ci(&format!("{prefix}mainData")).is_some();
            let layout_rank = if prefix_ends_with_segment(&trimmed, "slimerancher_data") {
                0u8
            } else if prefix_ends_with_segment(&trimmed, "contents/resources/data") {
                1u8
            } else if trimmed.is_empty() {
                2u8
            } else {
                3u8
            };
            (!has_ggm, layout_rank, prefix.len())
        });
        let (prefix, app_info) = sr1_candidates.remove(0);
        return DataPrefixMatch::SlimeRancher1 { prefix, app_info };
    }

    if let Some((prefix, product)) = sequel_hit {
        return DataPrefixMatch::Sequel { prefix, product };
    }

    // Pass 2: fallback for broken/incomplete Slime Rancher copies missing `app.info`.
    // Strictly enforces segment boundaries (`/` or start of path) and NEVER overrides a contradicting `app.info`.
    for e in entries {
        let low = e.path.to_ascii_lowercase();
        let prefix = if low == "managed/assembly-csharp.dll" {
            String::new()
        } else if let Some(pref_low) = low
            .strip_suffix("/managed/assembly-csharp.dll")
            .or_else(|| low.strip_suffix("/globalgamemanagers"))
            .or_else(|| low.strip_suffix("/maindata"))
        {
            if !prefix_ends_with_segment(pref_low, "slimerancher_data") {
                continue;
            }
            format!("{}/", &e.path[..pref_low.len()])
        } else {
            continue;
        };

        let prefix_low = prefix.to_ascii_lowercase();
        if rejected_prefixes.contains(&prefix_low) {
            continue;
        }

        if prefix.is_empty() {
            // Root-level `Managed/Assembly-CSharp.dll` without `app.info`: only claim as incomplete
            // Slime Rancher if enclosing dir is literally `SlimeRancher_Data` or `globalgamemanagers`
            // explicitly identifies Slime Rancher 1.
            let dir_is_slime = source
                .root_path()
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("SlimeRancher_Data"));
            let ggm_is_slime = read_source_ci(source, "", "globalgamemanagers")
                .or_else(|| read_source_ci(source, "", "mainData"))
                .is_some_and(|b| {
                    b.windows(b"Slime Rancher".len()).any(|w| w == b"Slime Rancher")
                        && !b
                            .windows(b"Slime Rancher 2".len())
                            .any(|w| w == b"Slime Rancher 2")
                });
            if !dir_is_slime && !ggm_is_slime {
                continue;
            }
        }

        return DataPrefixMatch::MissingAppInfo { prefix };
    }

    DataPrefixMatch::NotFound
}

fn read_source_ci(source: &dyn VirtualSource, prefix: &str, rel: &str) -> Option<Vec<u8>> {
    let target = format!("{prefix}{rel}");
    let found = source.find_path_ci(&target)?;
    source.read_file(&found).ok()
}

fn source_has_nonempty_ci(source: &dyn VirtualSource, prefix: &str, rel: &str) -> bool {
    let target = format!("{prefix}{rel}");
    let Some(found) = source.find_path_ci(&target) else {
        return false;
    };
    source.file_size(&found).is_ok_and(|sz| sz > 0)
}

fn is_wiiu_unity_header(hdr: &UnitySerializedHeader) -> bool {
    hdr.big_endian || hdr.target_platform == 26 || hdr.target_platform == 36
}

enum FailedInnoHint {
    SlimeRancher1,
    SlimeRancher2,
    Other,
}

fn classify_failed_inno_installer(path: &Path) -> FailedInnoHint {
    let fname_low = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if fname_low.contains("slime_rancher_2")
        || fname_low.contains("slime rancher 2")
        || fname_low.contains("slimerancher2")
    {
        return FailedInnoHint::SlimeRancher2;
    }
    if fname_low.contains("slime_rancher")
        || fname_low.contains("slime rancher")
        || fname_low.contains("slimerancher")
    {
        return FailedInnoHint::SlimeRancher1;
    }

    // Scan PE resources / Inno Setup header (< 2 MiB) in ASCII and UTF-16LE for renamed installers
    let Ok(mut f) = open_file_long(path, None) else {
        return FailedInnoHint::Other;
    };
    let scan_len = f
        .metadata()
        .map(|m| m.len().min(2 * 1024 * 1024))
        .unwrap_or(0) as usize;
    if scan_len == 0 {
        return FailedInnoHint::Other;
    }
    let mut buf = vec![0u8; scan_len];
    if f.read_exact(&mut buf).is_err() {
        return FailedInnoHint::Other;
    }

    let sr2_utf16 = encode_utf16le_ascii("Slime Rancher 2");
    if buf.windows(b"Slime Rancher 2".len()).any(|w| w == b"Slime Rancher 2")
        || buf.windows(sr2_utf16.len()).any(|w| w == sr2_utf16.as_slice())
    {
        return FailedInnoHint::SlimeRancher2;
    }

    let sr1_utf16 = encode_utf16le_ascii("Slime Rancher");
    let mp_utf16 = encode_utf16le_ascii("Monomi Park");
    let gid_utf16 = encode_utf16le_ascii(V143_GOG_GAME_ID);
    let has_sr1 = buf.windows(b"Slime Rancher".len()).any(|w| w == b"Slime Rancher")
        || buf.windows(sr1_utf16.len()).any(|w| w == sr1_utf16.as_slice())
        || buf.windows(b"Monomi Park".len()).any(|w| w == b"Monomi Park")
        || buf.windows(mp_utf16.len()).any(|w| w == mp_utf16.as_slice())
        || buf
            .windows(V143_GOG_GAME_ID.len())
            .any(|w| w == V143_GOG_GAME_ID.as_bytes())
        || buf.windows(gid_utf16.len()).any(|w| w == gid_utf16.as_slice());
    if has_sr1 {
        FailedInnoHint::SlimeRancher1
    } else {
        FailedInnoHint::Other
    }
}

enum ProbeOutcome {
    Ready(ProbedPcCopy),
    Incomplete {
        message: String,
        fix_hint: String,
        data_prefix: Option<String>,
        app_info: Option<String>,
        file_count: usize,
    },
    Rejected {
        status: InspectionStatus,
        detected_version: Option<String>,
        message: String,
        fix_hint: String,
        extra_details: serde_json::Value,
    },
    NotSlimeRancher,
}

fn wiiu_already_rejected(extra: serde_json::Value) -> ProbeOutcome {
    ProbeOutcome::Rejected {
        status: InspectionStatus::Unsupported,
        detected_version: Some("Wii U".to_string()),
        message: "This is already a Wii U copy; please select a PC copy of Slime Rancher."
            .to_string(),
        fix_hint: "Select your PC copy of Slime Rancher (Steam, GOG, or Epic — folder, .zip, .7z, macOS .app, or GOG .exe)."
            .to_string(),
        extra_details: extra,
    }
}

fn sequel_rejected(product: String, extra: serde_json::Value) -> ProbeOutcome {
    ProbeOutcome::Rejected {
        status: InspectionStatus::Unsupported,
        detected_version: Some(product.clone()),
        message: format!(
            "{product} is not supported; please select a PC copy of the original Slime Rancher."
        ),
        fix_hint: "Select a PC copy of Slime Rancher (1) from Steam, GOG, or Epic.".to_string(),
        extra_details: extra,
    }
}

fn probe_pc_copy(source: &dyn VirtualSource) -> Result<ProbeOutcome> {
    // Path 0: Already-encrypted Wii U WUP copy of Slime Rancher -> clear rejection
    if source.kind() == InputKind::EncryptedWup {
        if let Some(app_info_bytes) = read_source_ci(source, "content/Data/", "app.info") {
            let text = String::from_utf8_lossy(&app_info_bytes).trim().to_string();
            if classify_app_info(&text) == AppInfoMatch::SlimeRancher1 {
                return Ok(wiiu_already_rejected(serde_json::json!({
                    "appInfo": text,
                    "detectedFormat": "encrypted_wup",
                })));
            }
        }
        return Ok(ProbeOutcome::NotSlimeRancher);
    }

    // Path 1: GOG Inno Setup `.exe` installer
    if source.kind() == InputKind::InnoSetupExe {
        let inno = match GogInnoArchive::open(source.root_path()) {
            Ok(inno) => inno,
            Err(err) => {
                return Ok(match classify_failed_inno_installer(source.root_path()) {
                    FailedInnoHint::SlimeRancher2 => sequel_rejected(
                        "Slime Rancher 2".to_string(),
                        serde_json::json!({ "innoOpenError": format!("{err:#}") }),
                    ),
                    FailedInnoHint::SlimeRancher1 => ProbeOutcome::Rejected {
                        status: InspectionStatus::Unsupported,
                        detected_version: None,
                        message: format!(
                            "Could not read this Slime Rancher installer directly ({err})."
                        ),
                        fix_hint: "Run the GOG installer first and select the installed Slime Rancher folder."
                            .to_string(),
                        extra_details: serde_json::json!({
                            "innoOpenError": format!("{err:#}"),
                        }),
                    },
                    FailedInnoHint::Other => ProbeOutcome::NotSlimeRancher,
                });
            }
        };

        let app_info_opt = inno
            .read_file_ci("SlimeRancher_Data/app.info")
            .ok()
            .map(|b| String::from_utf8_lossy(&b).trim().to_string());

        let app_info = if let Some(text) = app_info_opt {
            match classify_app_info(&text) {
                AppInfoMatch::SlimeRancher1 => text,
                AppInfoMatch::SlimeRancherSequel { product } => {
                    return Ok(sequel_rejected(
                        product,
                        serde_json::json!({
                            "appInfo": text,
                            "innoSetupVersion": inno.setup_version,
                        }),
                    ));
                }
                AppInfoMatch::OtherGame => return Ok(ProbeOutcome::NotSlimeRancher),
                AppInfoMatch::Invalid => {
                    return Ok(ProbeOutcome::Incomplete {
                        message: "Slime Rancher GOG installer has an invalid or empty app.info."
                            .to_string(),
                        fix_hint: "Run the GOG installer first and select the installed Slime Rancher folder."
                            .to_string(),
                        data_prefix: Some("SlimeRancher_Data/".to_string()),
                        app_info: Some(text),
                        file_count: inno.file_count(),
                    });
                }
            }
        } else {
            if let Some(ref name) = inno.app_name {
                let low = name.to_ascii_lowercase();
                if low.starts_with("slime rancher 2") || low == "slimerancher2" {
                    return Ok(sequel_rejected(
                        name.clone(),
                        serde_json::json!({ "innoSetupVersion": inno.setup_version }),
                    ));
                }
            }
            let looks_slime = inno
                .app_name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case("Slime Rancher"))
                || inno.gog_game_id.as_deref() == Some(V143_GOG_GAME_ID)
                || inno.contains_ci("SlimeRancher_Data/globalgamemanagers")
                || inno.contains_ci("SlimeRancher_Data/mainData");
            if !looks_slime {
                return Ok(ProbeOutcome::NotSlimeRancher);
            }
            return Ok(ProbeOutcome::Incomplete {
                message: "Slime Rancher GOG installer is missing SlimeRancher_Data/app.info."
                    .to_string(),
                fix_hint:
                    "Run the GOG installer first and select the installed Slime Rancher folder."
                        .to_string(),
                data_prefix: Some("SlimeRancher_Data/".to_string()),
                app_info: None,
                file_count: inno.file_count(),
            });
        };

        let ggm = match inno
            .read_file_ci("SlimeRancher_Data/globalgamemanagers")
            .or_else(|_| inno.read_file_ci("SlimeRancher_Data/mainData"))
        {
            Ok(bytes) => bytes,
            Err(_) => {
                return Ok(ProbeOutcome::Incomplete {
                    message:
                        "Slime Rancher GOG installer is missing globalgamemanagers / mainData."
                            .to_string(),
                    fix_hint:
                        "Run the GOG installer first and select the installed Slime Rancher folder."
                            .to_string(),
                    data_prefix: Some("SlimeRancher_Data/".to_string()),
                    app_info: Some(app_info),
                    file_count: inno.file_count(),
                });
            }
        };
        let unity_header = match parse_unity_serialized_header(&ggm) {
            Ok(hdr) => hdr,
            Err(err) => {
                return Ok(ProbeOutcome::Incomplete {
                    message: format!(
                        "Slime Rancher GOG installer has unreadable Unity metadata ({err})."
                    ),
                    fix_hint:
                        "Run the GOG installer first and select the installed Slime Rancher folder."
                            .to_string(),
                    data_prefix: Some("SlimeRancher_Data/".to_string()),
                    app_info: Some(app_info),
                    file_count: inno.file_count(),
                });
            }
        };
        if is_wiiu_unity_header(&unity_header) {
            return Ok(wiiu_already_rejected(serde_json::json!({
                "appInfo": app_info,
                "unityHeader": unity_header,
            })));
        }

        let (mvid, asm_sha) = if inno.contains_ci("SlimeRancher_Data/Managed/Assembly-CSharp.dll")
        {
            match inno.read_file_ci("SlimeRancher_Data/Managed/Assembly-CSharp.dll") {
                Ok(dll) if !dll.is_empty() => match extract_pe_cli_mvid(&dll) {
                    Ok(m) => (Some(m), Some(hex::encode(Sha256::digest(&dll)))),
                    Err(err) => {
                        return Ok(ProbeOutcome::Incomplete {
                            message: format!(
                                "Slime Rancher Managed/Assembly-CSharp.dll is corrupt or truncated ({err})."
                            ),
                            fix_hint: "Re-download or verify your Slime Rancher PC copy."
                                .to_string(),
                            data_prefix: Some("SlimeRancher_Data/".to_string()),
                            app_info: Some(app_info),
                            file_count: inno.file_count(),
                        });
                    }
                },
                _ => {
                    return Ok(ProbeOutcome::Incomplete {
                        message: "Slime Rancher Managed/Assembly-CSharp.dll could not be read."
                            .to_string(),
                        fix_hint: "Run the GOG installer first and select the installed Slime Rancher folder."
                            .to_string(),
                        data_prefix: Some("SlimeRancher_Data/".to_string()),
                        app_info: Some(app_info),
                        file_count: inno.file_count(),
                    });
                }
            }
        } else {
            (None, None)
        };

        let has_core_assets = inno.contains_ci("SlimeRancher_Data/resources.assets")
            || inno.contains_ci("SlimeRancher_Data/sharedassets0.assets")
            || inno.contains_ci("SlimeRancher_Data/level0");
        if mvid.is_none() && !has_core_assets {
            return Ok(ProbeOutcome::Incomplete {
                message: "Slime Rancher GOG installer is missing core game data (Managed/Assembly-CSharp.dll or Unity asset files)."
                    .to_string(),
                fix_hint: "Run the GOG installer first and select the full installed Slime Rancher folder."
                    .to_string(),
                data_prefix: Some("SlimeRancher_Data/".to_string()),
                app_info: Some(app_info),
                file_count: inno.file_count(),
            });
        }

        let mut gog_build_id = None;
        if let Some(ref gid) = inno.gog_game_id {
            if let Ok(info_bytes) = inno.read_file_ci(&format!("goggame-{gid}.info")) {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&info_bytes) {
                    gog_build_id = val
                        .get("buildId")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                }
            }
        }

        return Ok(ProbeOutcome::Ready(ProbedPcCopy {
            app_info,
            unity_header,
            assembly_csharp_mvid: mvid,
            assembly_csharp_sha256: asm_sha,
            has_unity_player_dll: inno.contains_ci("UnityPlayer.dll"),
            has_mono_bleeding_edge: inno
                .list_paths()
                .iter()
                .any(|p| p.to_ascii_lowercase().starts_with("monobleedingedge/")),
            gog_game_id: inno.gog_game_id.clone(),
            gog_build_id,
            inno_setup_version: Some(inno.setup_version.clone()),
            store_label: Some("GOG"),
            file_count: inno.file_count(),
            data_prefix: "SlimeRancher_Data/".to_string(),
        }));
    }

    // Path 1b: Installed PC executable (`SlimeRancher.exe` / `SlimeRancher.x86_64` / macOS `Contents/MacOS/SlimeRancher`)
    // or `app.info` / `globalgamemanagers` / `mainData` selected directly via file picker — inspect enclosing directory.
    if matches!(source.kind(), InputKind::WindowsExe | InputKind::SingleFile) {
        if let Some(parent) = source.root_path().parent().filter(|p| !p.as_os_str().is_empty()) {
            // macOS `.app/Contents/MacOS/<binary>` -> sibling `../Resources/Data`
            if parent
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("MacOS"))
            {
                if let Some(contents_dir) = parent.parent() {
                    if let Some(resources_dir) =
                        find_child_ci(contents_dir, "Resources").filter(|p| is_dir_long(p))
                    {
                        if let Some(data_dir) =
                            find_child_ci(&resources_dir, "Data").filter(|p| is_dir_long(p))
                        {
                            let open_target = contents_dir
                                .parent()
                                .filter(|p| {
                                    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
                                        && is_dir_long(p)
                                })
                                .unwrap_or(&data_dir);
                            if let Ok(dir_src) = crate::byoa::inputs::open_virtual_source(
                                open_target,
                                &crate::byoa::inputs::OpenOptions::default(),
                            ) {
                                if matches!(
                                    dir_src.kind(),
                                    InputKind::Directory | InputKind::MacAppBundle
                                ) {
                                    return probe_pc_copy(dir_src.as_ref());
                                }
                            }
                        }
                    }
                }
            }

            // Windows/Linux game dir or direct data file (case-insensitive on Linux)
            let has_sibling_data = find_child_ci(parent, "SlimeRancher_Data")
                .is_some_and(|p| is_dir_long(&p))
                || find_child_ci(parent, "SlimeRancher2_Data").is_some_and(|p| is_dir_long(&p))
                || find_child_ci(parent, "app.info").is_some_and(|p| is_file_long(&p))
                || find_child_ci(parent, "globalgamemanagers").is_some_and(|p| is_file_long(&p))
                || find_child_ci(parent, "mainData").is_some_and(|p| is_file_long(&p));
            if has_sibling_data {
                if let Ok(dir_src) = crate::byoa::inputs::open_virtual_source(
                    parent,
                    &crate::byoa::inputs::OpenOptions::default(),
                ) {
                    if matches!(
                        dir_src.kind(),
                        InputKind::Directory | InputKind::MacAppBundle
                    ) {
                        return probe_pc_copy(dir_src.as_ref());
                    }
                }
            }
        }
        return Ok(ProbeOutcome::NotSlimeRancher);
    }

    // Path 2: Directory, `.zip`, `.7z`, or macOS `.app` bundle
    if !matches!(
        source.kind(),
        InputKind::Directory | InputKind::Zip | InputKind::SevenZip | InputKind::MacAppBundle
    ) {
        return Ok(ProbeOutcome::NotSlimeRancher);
    }

    let entries = source.list_entries()?;
    let (prefix, app_info) = match find_slime_data_prefix(source, &entries) {
        DataPrefixMatch::SlimeRancher1 { prefix, app_info } => (prefix, app_info),
        DataPrefixMatch::Sequel { prefix, product } => {
            return Ok(sequel_rejected(
                product,
                serde_json::json!({ "dataPrefix": prefix }),
            ));
        }
        DataPrefixMatch::MissingAppInfo { prefix } => {
            return Ok(ProbeOutcome::Incomplete {
                message: "Slime Rancher data folder is missing app.info.".to_string(),
                fix_hint: "Select a complete installed PC copy of Slime Rancher (including SlimeRancher_Data/app.info)."
                    .to_string(),
                data_prefix: Some(prefix),
                app_info: None,
                file_count: entries.len(),
            });
        }
        DataPrefixMatch::NotFound => return Ok(ProbeOutcome::NotSlimeRancher),
    };

    let Some(ggm_bytes) = read_source_ci(source, &prefix, "globalgamemanagers")
        .or_else(|| read_source_ci(source, &prefix, "mainData"))
    else {
        return Ok(ProbeOutcome::Incomplete {
            message: "Slime Rancher data folder is missing globalgamemanagers / mainData."
                .to_string(),
            fix_hint: "Select the complete PC Slime Rancher folder (verify game files in Steam, GOG, or Epic)."
                .to_string(),
            data_prefix: Some(prefix),
            app_info: Some(app_info),
            file_count: entries.len(),
        });
    };

    let unity_header = match parse_unity_serialized_header(&ggm_bytes) {
        Ok(hdr) => hdr,
        Err(err) => {
            return Ok(ProbeOutcome::Incomplete {
                message: format!(
                    "Slime Rancher globalgamemanagers / mainData is corrupt or unreadable ({err})."
                ),
                fix_hint: "Verify or re-download your PC copy of Slime Rancher.".to_string(),
                data_prefix: Some(prefix),
                app_info: Some(app_info),
                file_count: entries.len(),
            });
        }
    };

    if is_wiiu_unity_header(&unity_header) {
        return Ok(wiiu_already_rejected(serde_json::json!({
            "appInfo": app_info,
            "dataPrefix": prefix,
            "unityHeader": unity_header,
        })));
    }

    let (mvid, asm_sha) = if let Some(asm_path) =
        source.find_path_ci(&format!("{prefix}Managed/Assembly-CSharp.dll"))
    {
        match source.read_file(&asm_path) {
            Ok(dll) if !dll.is_empty() => match extract_pe_cli_mvid(&dll) {
                Ok(m) => (Some(m), Some(hex::encode(Sha256::digest(&dll)))),
                Err(err) => {
                    return Ok(ProbeOutcome::Incomplete {
                        message: format!(
                            "Slime Rancher Managed/Assembly-CSharp.dll is corrupt or unreadable ({err})."
                        ),
                        fix_hint: "Verify or re-download your PC copy of Slime Rancher."
                            .to_string(),
                        data_prefix: Some(prefix),
                        app_info: Some(app_info),
                        file_count: entries.len(),
                    });
                }
            },
            _ => {
                return Ok(ProbeOutcome::Incomplete {
                    message: "Slime Rancher Managed/Assembly-CSharp.dll is empty or unreadable."
                        .to_string(),
                    fix_hint: "Verify or re-download your PC copy of Slime Rancher.".to_string(),
                    data_prefix: Some(prefix),
                    app_info: Some(app_info),
                    file_count: entries.len(),
                });
            }
        }
    } else {
        (None, None)
    };

    let has_core_assets = source_has_nonempty_ci(source, &prefix, "resources.assets")
        || source_has_nonempty_ci(source, &prefix, "sharedassets0.assets")
        || source_has_nonempty_ci(source, &prefix, "level0");

    if mvid.is_none() && !has_core_assets {
        return Ok(ProbeOutcome::Incomplete {
            message: "Slime Rancher copy is incomplete: missing Managed/Assembly-CSharp.dll and core Unity game data (resources.assets / sharedassets0.assets / level0)."
                .to_string(),
            fix_hint: "Select the full PC Slime Rancher installation folder or archive.".to_string(),
            data_prefix: Some(prefix),
            app_info: Some(app_info),
            file_count: entries.len(),
        });
    }

    let has_unity_player_dll = entries.iter().any(|e| {
        e.path
            .rsplit('/')
            .next()
            .is_some_and(|n| n.eq_ignore_ascii_case("UnityPlayer.dll"))
    });
    let has_mono_bleeding_edge = entries
        .iter()
        .any(|e| e.path.to_ascii_lowercase().contains("monobleedingedge/"));
    let has_steam_marker = entries.iter().any(|e| {
        let fname = e.path.rsplit('/').next().unwrap_or(&e.path);
        fname.eq_ignore_ascii_case("steam_api.dll")
            || fname.eq_ignore_ascii_case("steam_api64.dll")
            || fname.eq_ignore_ascii_case("libsteam_api.so")
            || fname.eq_ignore_ascii_case("libsteam_api.dylib")
            || fname.eq_ignore_ascii_case("steam_appid.txt")
    });
    let has_epic_marker = entries.iter().any(|e| {
        let low = e.path.to_ascii_lowercase();
        low.contains(".egstore/") || low.contains("eossdk")
    });

    let mut gog_game_id = None;
    let mut gog_build_id = None;
    for e in &entries {
        if let Some(fname) = e.path.rsplit('/').next() {
            let fname_low = fname.to_ascii_lowercase();
            if fname_low.starts_with("goggame-") && fname_low.ends_with(".info") {
                if let Ok(raw) = source.read_file(&e.path) {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&raw) {
                        gog_game_id = val
                            .get("gameId")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        gog_build_id = val
                            .get("buildId")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                }
            }
        }
    }

    let store_label = if gog_game_id.is_some() {
        Some("GOG")
    } else if has_steam_marker {
        Some("Steam")
    } else if has_epic_marker {
        Some("Epic")
    } else {
        None
    };

    Ok(ProbeOutcome::Ready(ProbedPcCopy {
        app_info,
        unity_header,
        assembly_csharp_mvid: mvid,
        assembly_csharp_sha256: asm_sha,
        has_unity_player_dll,
        has_mono_bleeding_edge,
        gog_game_id,
        gog_build_id,
        inno_setup_version: None,
        store_label,
        file_count: entries.len(),
        data_prefix: prefix,
    }))
}

fn short_unity_version(uver: &str) -> String {
    let mut parts = uver.split('.');
    match (parts.next(), parts.next()) {
        (Some(maj), Some(min)) if !maj.is_empty() && !min.is_empty() => format!("{maj}.{min}"),
        _ => uver.to_string(),
    }
}

fn resolve_game_version_label(probed: &ProbedPcCopy) -> Option<String> {
    let uver = &probed.unity_header.unity_version;
    let sfmt = probed.unity_header.format_version;
    let mvid_ref = probed.assembly_csharp_mvid.as_deref();
    let is_v122 = uver == REQUIRED_UNITY_VERSION
        && sfmt == REQUIRED_SERIALIZED_FORMAT
        && !probed.has_mono_bleeding_edge
        && mvid_ref.is_none_or(|m| m.eq_ignore_ascii_case(V122_ASSEMBLY_CSHARP_MVID));

    probed
        .unity_header
        .detected_bundle_version
        .clone()
        .or_else(|| {
            if is_v122 {
                Some(REQUIRED_GAME_VERSION.to_string())
            } else if uver == V143_UNITY_VERSION
                || mvid_ref.is_some_and(|m| m.eq_ignore_ascii_case(V143_ASSEMBLY_CSHARP_MVID))
            {
                Some("1.4.3".to_string())
            } else if uver == V022_UNITY_VERSION
                || mvid_ref.is_some_and(|m| m.eq_ignore_ascii_case(V022_ASSEMBLY_CSHARP_MVID))
            {
                Some("0.2.2".to_string())
            } else {
                None
            }
        })
}

fn format_concise_version(probed: &ProbedPcCopy) -> String {
    let game_ver = resolve_game_version_label(probed);
    match (game_ver.as_deref(), probed.store_label) {
        (Some(gv), Some(store)) => format!("v{gv} ({store})"),
        (Some(gv), None) => format!("v{gv}"),
        (None, Some(store)) => format!("{store} (Unity {})", short_unity_version(&probed.unity_header.unity_version)),
        (None, None) => {
            let short = short_unity_version(&probed.unity_header.unity_version);
            if short.is_empty() {
                "PC".to_string()
            } else {
                format!("PC (Unity {short})")
            }
        }
    }
}

fn inspect_optional_wiiu_donor(ctx: &InspectContext<'_>) -> Option<WiiuUnityRpxReport> {
    for src in ctx.extra_sources {
        if let Some(rpx_path) = src.find_path_ci("code/Unity-master.rpx") {
            if let Ok(raw) = src.read_file(&rpx_path) {
                if let Ok(rep) = inspect_wiiu_unity_rpx(&raw) {
                    return Some(rep);
                }
            }
        } else if src.kind() == InputKind::Rpx {
            let lp = long_path(src.root_path());
            if let Ok(raw) = retry_io_slime(None, || fs::read(&lp)) {
                if let Ok(rep) = inspect_wiiu_unity_rpx(&raw) {
                    return Some(rep);
                }
            }
        }
    }
    None
}

/// Lock-free monotonic progress emitter that clamps to `[0.0, 99.0]` (letting `byoa/mod.rs` emit
/// the single terminal `"done"` at 100%) and guarantees percentage never moves backward on retries.
struct MonotonicProgress<'a> {
    ctx: &'a BuildContext<'a>,
    high_water_bits: AtomicU64,
}

impl<'a> MonotonicProgress<'a> {
    fn new(ctx: &'a BuildContext<'a>) -> Self {
        Self {
            ctx,
            high_water_bits: AtomicU64::new(0.0f64.to_bits()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(
        &self,
        phase: &str,
        percent: f64,
        current_step: usize,
        total_steps: usize,
        bytes_done: u64,
        bytes_total: u64,
        current_file: impl Into<String>,
        message: impl Into<String>,
    ) {
        let clamped = if percent.is_finite() {
            percent.clamp(0.0, 99.0)
        } else {
            0.0
        };
        let monotonic = loop {
            let cur_bits = self.high_water_bits.load(Ordering::Relaxed);
            let cur = f64::from_bits(cur_bits);
            let next = clamped.max(cur);
            if next.to_bits() == cur_bits {
                break cur;
            }
            if self
                .high_water_bits
                .compare_exchange_weak(
                    cur_bits,
                    next.to_bits(),
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
            {
                break next;
            }
        };
        self.ctx.emit(
            "slime-rancher",
            phase,
            monotonic,
            current_step,
            total_steps,
            bytes_done,
            bytes_total,
            current_file,
            message,
        );
    }
}

impl ByoaBuilder for SlimeRancherBuilder {
    fn info(&self) -> ByoaGameInfo {
        ByoaGameInfo {
            id: "slime-rancher".to_string(),
            slug: "slime".to_string(),
            title: "Slime Rancher".to_string(),
            subtitle: "v45".to_string(),
            port_version: "v45".to_string(),
            title_id: TITLE_ID.to_string(),
            accent_hex: "#FB7185".to_string(),
            supported_outputs: vec![OutputFormat::Wup, OutputFormat::Decrypted],
            build_available: true,
            legal_source_hint: "PC copy of Slime Rancher (any version, Steam / GOG / Epic)"
                .to_string(),
            accepted_formats_hint: "Folder, .zip, .7z, macOS .app, or GOG/PC .exe".to_string(),
            needs_secondary_input: false,
            secondary_input_hint: None,
            default_wuhb_filename: None,
            default_wup_folder_name: Some("SlimeRancher_WiiU".to_string()),
            default_decrypted_folder_name: Some("SlimeRancher_WiiU".to_string()),
            legal_blockers: vec![],
        }
    }

    fn inspect(
        &self,
        source: Arc<dyn VirtualSource>,
        ctx: &InspectContext<'_>,
    ) -> Result<Option<InputInspection>> {
        let probed = match probe_pc_copy(source.as_ref())? {
            ProbeOutcome::Ready(probed) => probed,
            ProbeOutcome::NotSlimeRancher => return Ok(None),
            ProbeOutcome::Incomplete {
                message,
                fix_hint,
                data_prefix,
                app_info,
                file_count,
            } => {
                return Ok(Some(InputInspection {
                    input_path: source.root_path().to_string_lossy().to_string(),
                    input_kind: source.kind(),
                    matched_game_id: Some("slime-rancher".to_string()),
                    matched_game_title: Some("Slime Rancher".to_string()),
                    detected_version: None,
                    detected_region: None,
                    status: InspectionStatus::Incomplete,
                    compatible: false,
                    build_available: false,
                    verified_sha256: None,
                    message,
                    fix_hint: Some(fix_hint),
                    warnings: vec![],
                    legal_blockers: vec![],
                    supported_outputs: vec![OutputFormat::Wup, OutputFormat::Decrypted],
                    estimated_output_bytes: None,
                    needs_patch_pack: false,
                    patch_pack_name: None,
                    patch_pack_size_bytes: None,
                    extra_details: serde_json::json!({
                        "dataPrefix": data_prefix,
                        "appInfo": app_info,
                        "fileCount": file_count,
                    }),
                }));
            }
            ProbeOutcome::Rejected {
                status,
                detected_version,
                message,
                fix_hint,
                extra_details,
            } => {
                return Ok(Some(InputInspection {
                    input_path: source.root_path().to_string_lossy().to_string(),
                    input_kind: source.kind(),
                    matched_game_id: Some("slime-rancher".to_string()),
                    matched_game_title: Some("Slime Rancher".to_string()),
                    detected_version,
                    detected_region: None,
                    status,
                    compatible: false,
                    build_available: false,
                    verified_sha256: None,
                    message,
                    fix_hint: Some(fix_hint),
                    warnings: vec![],
                    legal_blockers: vec![],
                    supported_outputs: vec![OutputFormat::Wup, OutputFormat::Decrypted],
                    estimated_output_bytes: None,
                    needs_patch_pack: false,
                    patch_pack_name: None,
                    patch_pack_size_bytes: None,
                    extra_details,
                }));
            }
        };

        let donor_report = inspect_optional_wiiu_donor(ctx);
        let uver = &probed.unity_header.unity_version;
        let game_ver_label = resolve_game_version_label(&probed);
        let detected_version = Some(format_concise_version(&probed));

        let message = match &game_ver_label {
            Some(gv) => format!("Slime Rancher v{gv} verified. Ready to build Wii U package."),
            None => format!("Slime Rancher (Unity {uver}) verified. Ready to build Wii U package."),
        };

        let extra_details = serde_json::json!({
            "appInfo": probed.app_info,
            "dataPrefix": probed.data_prefix,
            "fileCount": probed.file_count,
            "unityHeader": probed.unity_header,
            "assemblyCSharpMvid": probed.assembly_csharp_mvid,
            "assemblyCSharpSha256": probed.assembly_csharp_sha256,
            "expectedV122Mvid": V122_ASSEMBLY_CSHARP_MVID,
            "hasUnityPlayerDll": probed.has_unity_player_dll,
            "hasMonoBleedingEdge": probed.has_mono_bleeding_edge,
            "gogGameId": probed.gog_game_id,
            "gogBuildId": probed.gog_build_id,
            "innoSetupVersion": probed.inno_setup_version,
            "store": probed.store_label,
            "wiiuDonor": donor_report,
        });

        Ok(Some(InputInspection {
            input_path: source.root_path().to_string_lossy().to_string(),
            input_kind: source.kind(),
            matched_game_id: Some("slime-rancher".to_string()),
            matched_game_title: Some("Slime Rancher".to_string()),
            detected_version,
            detected_region: None,
            status: InspectionStatus::Ready,
            compatible: true,
            build_available: true,
            verified_sha256: probed.assembly_csharp_sha256,
            message,
            fix_hint: None,
            warnings: vec![],
            legal_blockers: vec![],
            supported_outputs: vec![OutputFormat::Wup, OutputFormat::Decrypted],
            estimated_output_bytes: Some(SLIME_WUP_ARCHIVE_SIZE),
            needs_patch_pack: true,
            patch_pack_name: Some(SLIME_WUP_ARCHIVE_NAME.to_string()),
            patch_pack_size_bytes: Some(SLIME_WUP_ARCHIVE_SIZE),
            extra_details,
        }))
    }

    fn build(
        &self,
        source: Arc<dyn VirtualSource>,
        format: OutputFormat,
        ctx: &BuildContext<'_>,
    ) -> Result<BuiltArtifact> {
        ctx.check_cancelled()?;
        if format == OutputFormat::Wuhb {
            bail!(
                "Slime Rancher Wii U supports WUP Installer and unpacked Folder formats (not .wuhb)."
            );
        }

        let probed = match probe_pc_copy(source.as_ref())? {
            ProbeOutcome::Ready(probed) => probed,
            ProbeOutcome::Incomplete {
                message, fix_hint, ..
            } => bail!("{message} {fix_hint}"),
            ProbeOutcome::Rejected {
                message, fix_hint, ..
            } => bail!("{message} {fix_hint}"),
            ProbeOutcome::NotSlimeRancher => {
                bail!("Selected input is not a recognized Slime Rancher PC copy.")
            }
        };
        let detected_version = format_concise_version(&probed);
        let progress = MonotonicProgress::new(ctx);

        progress.emit(
            "downloading_patch",
            5.0,
            2,
            4,
            0,
            SLIME_WUP_ARCHIVE_SIZE,
            SLIME_WUP_ARCHIVE_NAME,
            "Fetching verified Slime Rancher Wii U package…",
        );

        let pack_spec = crate::byoa::patch::PatchPackRef {
            file_name: SLIME_WUP_ARCHIVE_NAME.to_string(),
            expected_sha256: Some(SLIME_WUP_ARCHIVE_SHA256.to_string()),
            expected_size: Some(SLIME_WUP_ARCHIVE_SIZE),
        };
        let archive_path = crate::byoa::patch::resolve_or_fetch_patch_pack(
            &pack_spec,
            ctx.patch_pack_override,
            &ctx.cancel,
            &|done, total, file| {
                let frac = if total > 0 {
                    (done as f64 / total as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                progress.emit(
                    "downloading_patch",
                    5.0 + frac * 55.0,
                    2,
                    4,
                    done,
                    total,
                    file,
                    "Downloading Slime Rancher Wii U data…",
                );
            },
        )?;

        ctx.check_cancelled()?;
        match format {
            OutputFormat::Wup => extract_wup_from_archive(
                &archive_path,
                ctx.destination_path,
                &detected_version,
                ctx,
                &progress,
            ),
            OutputFormat::Decrypted => decrypt_from_archive(
                &archive_path,
                ctx.destination_path,
                &detected_version,
                ctx,
                &progress,
            ),
            OutputFormat::Wuhb => unreachable!(),
        }
    }

    fn estimated_output_bytes_for_format(&self, format: OutputFormat) -> Option<u64> {
        match format {
            OutputFormat::Wup | OutputFormat::Decrypted => Some(SLIME_WUP_ARCHIVE_SIZE),
            OutputFormat::Wuhb => None,
        }
    }

    fn patch_pack_for_format(
        &self,
        format: OutputFormat,
    ) -> Option<crate::byoa::patch::PatchPackRef> {
        match format {
            OutputFormat::Wup | OutputFormat::Decrypted => Some(crate::byoa::patch::PatchPackRef {
                file_name: SLIME_WUP_ARCHIVE_NAME.to_string(),
                expected_sha256: Some(SLIME_WUP_ARCHIVE_SHA256.to_string()),
                expected_size: Some(SLIME_WUP_ARCHIVE_SIZE),
            }),
            OutputFormat::Wuhb => None,
        }
    }
}

fn extract_wup_from_archive(
    archive_path: &Path,
    dest: &Path,
    detected_version: &str,
    ctx: &BuildContext<'_>,
    progress: &MonotonicProgress<'_>,
) -> Result<BuiltArtifact> {
    ctx.check_cancelled()?;
    let parent = effective_parent_dir(dest)?;
    create_dir_all_long(parent, Some(&ctx.cancel))?;

    let stage = ResilientStageDir::new_in(parent, ".parhelio-slime-wup-", &ctx.cancel)
        .context("Failed to create staging directory for Slime Rancher WUP")?;

    let archive_file = open_file_long(archive_path, Some(&ctx.cancel))
        .with_context(|| format!("Failed to open {}", archive_path.display()))?;
    let mut zip = zip::ZipArchive::new(archive_file).context("Invalid Slime Rancher WUP archive")?;

    // Pass 1a: reject symlinks, sanitize paths, and dynamically derive unique WUP root from `title.tmd`.
    let mut cleaned_files: Vec<(usize, String, u64)> = Vec::with_capacity(zip.len());
    let mut tmd_prefixes: Vec<String> = Vec::new();
    for idx in 0..zip.len() {
        ctx.check_cancelled()?;
        let entry = zip.by_index(idx)?;
        let is_unix_symlink = entry
            .unix_mode()
            .is_some_and(|mode| (mode & 0o170000) == 0o120000);
        ensure!(
            !entry.is_symlink() && !is_unix_symlink,
            "Slime Rancher WUP archive contains disallowed symlink entry: {}",
            entry.name()
        );
        if entry.is_dir() {
            continue;
        }
        let Some(clean) = crate::byoa::inputs::sanitize_zip_rel_path(entry.name())? else {
            continue;
        };
        let clean_low = clean.to_ascii_lowercase();
        let (pref_low, fname_low) = match clean_low.rfind('/') {
            Some(pos) => (&clean_low[..=pos], &clean_low[pos + 1..]),
            None => ("", clean_low.as_str()),
        };
        if fname_low == "title.tmd" {
            tmd_prefixes.push(pref_low.to_string());
        }
        cleaned_files.push((idx, clean, entry.size()));
    }

    ensure!(
        !tmd_prefixes.is_empty(),
        "Slime Rancher WUP archive missing required file title.tmd"
    );
    ensure!(
        tmd_prefixes.len() == 1,
        "Slime Rancher WUP archive contains multiple title.tmd entries ({})",
        tmd_prefixes.len()
    );
    let wup_prefix_low = &tmd_prefixes[0];

    // Pass 1b: build extraction plan with case-insensitive duplicate collision guard & required files check.
    let mut entries_plan: Vec<(usize, String, u64)> = Vec::with_capacity(cleaned_files.len());
    let mut seen_ci: HashSet<String> = HashSet::with_capacity(cleaned_files.len());
    let mut total_bytes: u64 = 0;

    for (idx, clean, sz) in cleaned_files {
        let clean_low = clean.to_ascii_lowercase();
        if !clean_low.starts_with(wup_prefix_low.as_str()) {
            continue;
        }
        let rel = &clean[wup_prefix_low.len()..];
        if rel.is_empty() {
            continue;
        }
        let rel_low = rel.to_ascii_lowercase();
        ensure!(
            seen_ci.insert(rel_low),
            "Slime Rancher WUP archive contains duplicate/case-colliding entry: {rel}"
        );
        total_bytes = total_bytes
            .checked_add(sz)
            .context("Slime Rancher WUP total uncompressed size overflow")?;
        ensure!(
            total_bytes <= MAX_WUP_TOTAL_BYTES,
            "Slime Rancher WUP total uncompressed size ({total_bytes} B) exceeds safety cap"
        );
        entries_plan.push((idx, rel.to_string(), sz));
    }

    for required in ["title.tmd", "title.tik", "title.cert", "00000000.app"] {
        ensure!(
            seen_ci.contains(required),
            "Slime Rancher WUP archive missing required file {required}"
        );
    }

    const LARGE_SYNC_NOTIFY_BYTES: u64 = 16 * 1024 * 1024;
    const FINAL_METADATA_TAIL_BYTES: u64 = 1024 * 1024;
    let dest_folder_name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("SlimeRancher_WiiU");

    // Pass 2: bounded stream-copy into staging directory with SHA-256 capture, cancellation checks & sync_all()
    let mut written_bytes: u64 = 0;
    let mut files_written: usize = 0;
    let mut written_digests: Vec<WrittenFileDigest> = Vec::with_capacity(entries_plan.len());
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut last_emit: Option<std::time::Instant> = None;

    let first_entry_name = entries_plan
        .first()
        .map(|(_, rel, _)| rel.as_str())
        .unwrap_or("title.tmd");
    progress.emit(
        "packing_wup",
        60.0,
        3,
        4,
        0,
        total_bytes,
        first_entry_name,
        "Writing WUP Installer package…",
    );

    let total_entries = entries_plan.len();
    let mut verifying_emitted = false;
    for (entry_idx, (idx, rel, declared_sz)) in entries_plan.iter().enumerate() {
        ctx.check_cancelled()?;
        let entry = zip.by_index(*idx)?;
        let out_path = join_rel_segments(stage.path(), rel);
        if let Some(p) = out_path.parent() {
            create_dir_all_long(p, Some(&ctx.cancel))?;
        }
        let mut out_file = create_file_long(&out_path, Some(&ctx.cancel))
            .with_context(|| format!("Failed to create WUP file {}", out_path.display()))?;

        let mut entry_hasher = Sha256::new();
        let mut bounded = entry.take(declared_sz.saturating_add(1));
        let mut entry_written: u64 = 0;
        loop {
            ctx.check_cancelled()?;
            let n = bounded.read(&mut buf)?;
            if n == 0 {
                break;
            }
            entry_written = entry_written.saturating_add(n as u64);
            ensure!(
                entry_written <= *declared_sz,
                "WUP archive entry '{rel}' exceeded declared uncompressed size ({declared_sz} bytes)"
            );
            out_file.write_all(&buf[..n])?;
            entry_hasher.update(&buf[..n]);
            written_bytes = written_bytes.saturating_add(n as u64);
            if last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(120)) {
                last_emit = Some(std::time::Instant::now());
                if verifying_emitted {
                    progress.emit(
                        "verifying",
                        97.5,
                        4,
                        4,
                        written_bytes,
                        total_bytes,
                        rel,
                        "Finalizing and syncing files to storage…",
                    );
                } else {
                    let frac = if total_bytes > 0 {
                        (written_bytes as f64 / total_bytes as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    progress.emit(
                        "packing_wup",
                        60.0 + frac * 37.0,
                        3,
                        4,
                        written_bytes,
                        total_bytes,
                        rel,
                        "Writing WUP Installer package…",
                    );
                }
            }
        }
        ensure!(
            entry_written == *declared_sz,
            "WUP archive entry '{rel}' truncated ({entry_written} != {declared_sz} bytes)"
        );

        ctx.check_cancelled()?;
        let remaining_bytes = total_bytes.saturating_sub(written_bytes);
        let is_final_large_sync = entry_written > LARGE_SYNC_NOTIFY_BYTES
            && (entry_idx + 1 == total_entries || remaining_bytes <= FINAL_METADATA_TAIL_BYTES);
        if is_final_large_sync || verifying_emitted {
            verifying_emitted = true;
            progress.emit(
                "verifying",
                97.5,
                4,
                4,
                written_bytes,
                total_bytes,
                rel,
                "Finalizing and syncing files to storage…",
            );
            last_emit = Some(std::time::Instant::now());
        } else {
            let frac = if total_bytes > 0 {
                (written_bytes as f64 / total_bytes as f64).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let flush_msg = if entry_written > LARGE_SYNC_NOTIFY_BYTES {
                "Syncing file to storage…"
            } else {
                "Flushing WUP Installer package…"
            };
            progress.emit(
                "packing_wup",
                60.0 + frac * 37.0,
                3,
                4,
                written_bytes,
                total_bytes,
                rel,
                flush_msg,
            );
            last_emit = Some(std::time::Instant::now());
        }
        out_file.sync_all()?;
        drop(out_file);
        crate::drives::sync_parent_dir(&out_path);
        written_digests.push(WrittenFileDigest {
            path: out_path,
            rel_label: rel.clone(),
            expected_len: entry_written,
            expected_sha256: entry_hasher.finalize().into(),
        });
        ctx.check_cancelled()?;
        files_written += 1;
    }

    ctx.check_cancelled()?;
    crate::drives::scrub_macos_junk_on_path(stage.path());
    crate::drives::sync_parent_dir(stage.path());

    // Pass 3: Uncached SD read-back SHA-256 verification (fail-closed before atomic swap)
    let first_verify_rel = written_digests
        .first()
        .map(|w| w.rel_label.as_str())
        .unwrap_or(dest_folder_name);
    progress.emit(
        "verifying",
        97.5,
        4,
        4,
        0,
        total_bytes,
        first_verify_rel,
        "Verifying written files on storage…",
    );
    verify_written_files_uncached(
        &written_digests,
        total_bytes,
        &ctx.cancel,
        |done, total, rel| {
            let frac = if total > 0 {
                (done as f64 / total as f64).clamp(0.0, 1.0)
            } else {
                1.0
            };
            progress.emit(
                "verifying",
                97.5 + frac * 1.2,
                4,
                4,
                done,
                total,
                rel,
                "Verifying written files on storage…",
            );
        },
    )?;

    ctx.check_cancelled()?;
    progress.emit(
        "verifying",
        98.8,
        4,
        4,
        written_bytes,
        total_bytes,
        dest_folder_name,
        "Finalizing and syncing files to storage…",
    );
    swap_staged_dir_atomically(stage, dest, Some(&ctx.cancel))?;
    crate::drives::scrub_macos_junk_on_path(dest);
    crate::drives::sync_parent_dir(dest);

    progress.emit(
        "verifying",
        99.0,
        4,
        4,
        written_bytes,
        total_bytes,
        dest_folder_name,
        "Finalizing files on storage…",
    );

    Ok(BuiltArtifact {
        path: dest.to_path_buf(),
        bytes_written: written_bytes,
        files_written,
        verified_sha256: Some(SLIME_WUP_ARCHIVE_SHA256.to_string()),
        warnings: vec![],
        summary: format!(
            "Built Slime Rancher Wii U WUP Installer ({files_written} files, {:.1} MiB; verified PC copy: {detected_version}).",
            written_bytes as f64 / (1024.0 * 1024.0),
        ),
    })
}

fn decrypt_from_archive(
    archive_path: &Path,
    dest: &Path,
    detected_version: &str,
    ctx: &BuildContext<'_>,
    progress: &MonotonicProgress<'_>,
) -> Result<BuiltArtifact> {
    ctx.check_cancelled()?;
    let parent = effective_parent_dir(dest)?;
    create_dir_all_long(parent, Some(&ctx.cancel))?;

    let stage_parent = ResilientStageDir::new_in(parent, ".parhelio-slime-dec-wrap-", &ctx.cancel)
        .context("Failed to create staging workspace for unpacked Slime Rancher")?;
    let stage_dest = stage_parent.path().join("SlimeRancher_WiiU");

    let dest_folder_name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("SlimeRancher_WiiU");

    progress.emit(
        "copying",
        60.0,
        3,
        4,
        0,
        0,
        dest_folder_name,
        "Unpacking & writing Slime Rancher files…",
    );

    let mut last_emit: Option<std::time::Instant> = None;
    let (prepared_dir, mut written_bytes, file_count) = crate::decrypt::prepare(
        archive_path,
        &stage_dest,
        TITLE_ID,
        &ctx.cancel,
        |done, total, file| {
            if last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(120)) || done >= total
            {
                last_emit = Some(std::time::Instant::now());
                let clamped_done = done.min(total);
                let frac = if total > 0 {
                    (clamped_done as f64 / total as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                progress.emit(
                    "copying",
                    60.0 + frac * 37.0,
                    3,
                    4,
                    clamped_done,
                    total,
                    file,
                    "Unpacking & writing Slime Rancher files…",
                );
            }
        },
    )?;

    ctx.check_cancelled()?;
    progress.emit(
        "verifying",
        97.5,
        4,
        4,
        written_bytes,
        written_bytes,
        "meta/meta.xml",
        "Writing clean Wii U manifests & syncing…",
    );

    // Overlay verified clean-room XML manifests + exact canonical 25-byte `content/Data/app.info`
    let app_xml = generate_app_xml();
    let cos_xml = generate_cos_xml();
    let meta_xml = generate_meta_xml();
    let mut overlaid_digests: Vec<WrittenFileDigest> = Vec::with_capacity(4);
    let mut overlay_total_bytes: u64 = 0;
    for (rel, bytes) in [
        ("code/app.xml", app_xml.as_bytes()),
        ("code/cos.xml", cos_xml.as_bytes()),
        ("meta/meta.xml", meta_xml.as_bytes()),
    ] {
        ctx.check_cancelled()?;
        let target = join_rel_segments(&prepared_dir, rel);
        let old_len = metadata_long(&target).map(|m| m.len()).unwrap_or(0);
        write_file_synced(&target, bytes, Some(&ctx.cancel))?;
        let len = bytes.len() as u64;
        overlay_total_bytes = overlay_total_bytes.saturating_add(len);
        overlaid_digests.push(WrittenFileDigest {
            path: target,
            rel_label: rel.to_string(),
            expected_len: len,
            expected_sha256: Sha256::digest(bytes).into(),
        });
        written_bytes = written_bytes
            .saturating_sub(old_len)
            .saturating_add(len);
    }

    // Write exact canonical 25-byte `b"Monomi Park\nSlime Rancher"` (no trailing `\n`, no `\r\n`)
    let target_app_info = find_child_ci(&prepared_dir, "content")
        .and_then(|c| find_child_ci(&c, "Data"))
        .and_then(|d| find_child_ci(&d, "app.info"))
        .unwrap_or_else(|| join_rel_segments(&prepared_dir, "content/Data/app.info"));
    if is_file_long(&target_app_info) {
        ctx.check_cancelled()?;
        let old_len = metadata_long(&target_app_info).map(|m| m.len()).unwrap_or(0);
        write_file_synced(&target_app_info, CANONICAL_SLIME_APP_INFO, Some(&ctx.cancel))?;
        let len = CANONICAL_SLIME_APP_INFO.len() as u64;
        overlay_total_bytes = overlay_total_bytes.saturating_add(len);
        overlaid_digests.push(WrittenFileDigest {
            path: target_app_info,
            rel_label: "content/Data/app.info".to_string(),
            expected_len: len,
            expected_sha256: Sha256::digest(CANONICAL_SLIME_APP_INFO).into(),
        });
        written_bytes = written_bytes
            .saturating_sub(old_len)
            .saturating_add(len);
    }

    ctx.check_cancelled()?;
    crate::drives::scrub_macos_junk_on_path(&prepared_dir);
    crate::drives::sync_parent_dir(&prepared_dir);
    verify_written_files_uncached(
        &overlaid_digests,
        overlay_total_bytes,
        &ctx.cancel,
        |_, _, _| {},
    )?;

    ctx.check_cancelled()?;
    progress.emit(
        "verifying",
        98.5,
        4,
        4,
        written_bytes,
        written_bytes,
        dest_folder_name,
        "Finalizing and syncing files to storage…",
    );
    swap_path_atomically(&prepared_dir, dest, Some(&ctx.cancel))?;
    crate::drives::scrub_macos_junk_on_path(dest);
    crate::drives::sync_parent_dir(dest);

    progress.emit(
        "verifying",
        99.0,
        4,
        4,
        written_bytes,
        written_bytes,
        dest_folder_name,
        "Finalizing files on storage…",
    );

    Ok(BuiltArtifact {
        path: dest.to_path_buf(),
        bytes_written: written_bytes,
        files_written: file_count,
        verified_sha256: Some(SLIME_WUP_ARCHIVE_SHA256.to_string()),
        warnings: vec![],
        summary: format!(
            "Built Slime Rancher Wii U unpacked folder ({file_count} files, {:.1} MiB; verified PC copy: {detected_version}).",
            written_bytes as f64 / (1024.0 * 1024.0),
        ),
    })
}

fn write_file_synced(path: &Path, data: &[u8], cancel: Option<&AtomicBool>) -> Result<()> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("Build cancelled by user (cancelled)");
    }
    if let Some(p) = path.parent() {
        create_dir_all_long(p, cancel)?;
    }
    let mut f = create_file_long(path, cancel)
        .with_context(|| format!("Failed to create {}", path.display()))?;
    f.write_all(data)?;
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("Build cancelled by user (cancelled)");
    }
    f.sync_all()?;
    drop(f);
    crate::drives::sync_parent_dir(path);
    Ok(())
}

fn swap_staged_dir_atomically(
    mut stage: ResilientStageDir,
    dest: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    swap_path_atomically(stage.path(), dest, cancel)?;
    stage.disarm();
    Ok(())
}

fn swap_path_atomically(src: &Path, dest: &Path, cancel: Option<&AtomicBool>) -> Result<()> {
    let src_lp = long_path(src);
    let dest_lp = long_path(dest);

    let backup = match retry_io_slime(cancel, || fs::symlink_metadata(&dest_lp)) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                bail!(
                    "Destination path '{}' is a symbolic link and cannot be overwritten safely",
                    dest.display()
                );
            }
            if !meta.file_type().is_dir() {
                bail!(
                    "Destination path '{}' is an existing file and cannot be overwritten with a folder",
                    dest.display()
                );
            }
            let bak = unique_backup_path(dest);
            let bak_lp = long_path(&bak);
            clear_readonly_tree(&dest_lp);
            retry_io_slime(cancel, || fs::rename(&dest_lp, &bak_lp)).with_context(|| {
                format!("Failed to move existing target {} aside", dest.display())
            })?;
            Some(bak)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            return Err(anyhow!(
                "Failed inspecting destination {}: {e}",
                dest.display()
            ));
        }
    };

    if let Err(err) = retry_io_slime(cancel, || fs::rename(&src_lp, &dest_lp)) {
        if let Some(ref bak) = backup {
            let bak_lp = long_path(bak);
            let _ = retry_io_slime(None, || fs::rename(&bak_lp, &dest_lp));
        }
        return Err(err).with_context(|| {
            format!(
                "Failed to move built Slime Rancher folder into {}",
                dest.display()
            )
        });
    }

    if let Some(ref bak) = backup {
        let _ = remove_entry_resilient(bak, None);
    }
    crate::drives::sync_parent_dir(dest);
    Ok(())
}

struct WrittenFileDigest {
    path: PathBuf,
    rel_label: String,
    expected_len: u64,
    expected_sha256: [u8; 32],
}

/// Pass-2 uncached SD read-back verifier: re-opens every written file via
/// `crate::drives::open_file_uncached_readonly`, streams its bytes directly from storage,
/// and fails closed if any file's length or SHA-256 differs from what was written.
fn verify_written_files_uncached(
    files: &[WrittenFileDigest],
    total_bytes: u64,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64, &str),
) -> Result<()> {
    let mut verified_bytes: u64 = 0;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut last_emit: Option<std::time::Instant> = None;

    for item in files {
        if cancel.load(Ordering::Relaxed) {
            bail!("Build cancelled by user (cancelled)");
        }
        let lp = long_path(&item.path);
        let mut f = retry_io_slime(Some(cancel), || {
            crate::drives::open_file_uncached_readonly(&lp)
        })
        .with_context(|| {
            format!(
                "SD read-back verification failed: could not re-open '{}' ({})",
                item.rel_label,
                item.path.display()
            )
        })?;

        let mut hasher = Sha256::new();
        let mut actual_len: u64 = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("Build cancelled by user (cancelled)");
            }
            let n = match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => {
                    return Err(e).with_context(|| {
                        format!(
                            "SD read-back verification I/O error reading '{}' ({})",
                            item.rel_label,
                            item.path.display()
                        )
                    });
                }
            };
            hasher.update(&buf[..n]);
            actual_len = actual_len.saturating_add(n as u64);
            verified_bytes = verified_bytes.saturating_add(n as u64);
            if last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(120)) {
                last_emit = Some(std::time::Instant::now());
                on_progress(verified_bytes.min(total_bytes), total_bytes, &item.rel_label);
            }
        }

        ensure!(
            actual_len == item.expected_len,
            "SD read-back verification failed for '{}': size mismatch on storage (expected {} bytes, read {} bytes). Your SD card or drive may be failing or disconnected.",
            item.rel_label,
            item.expected_len,
            actual_len
        );
        let actual_sha: [u8; 32] = hasher.finalize().into();
        ensure!(
            actual_sha == item.expected_sha256,
            "SD read-back verification failed for '{}': SHA-256 mismatch on storage (expected {}, read {}). Your SD card or drive corrupted the written data.",
            item.rel_label,
            hex::encode(item.expected_sha256),
            hex::encode(actual_sha)
        );
    }

    Ok(())
}

// ============================================================================
// 7. Comprehensive Pure-Rust Unit & Bit-Exact Parity Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byoa::inputs::{open_virtual_source, OpenOptions, UserKeys};
    use crate::byoa::wuhb::EntryPayload;
    use crate::byoa::wup_pack::{pack_wup_dir, WupEntry, WupPackOptions, WupTitleMetadata};
    use std::sync::Mutex;

    fn sha256_hex(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    fn write_7z_num(out: &mut Vec<u8>, val: u64) {
        if val < 0x80 {
            out.push(val as u8);
        } else if val < (1 << 14) {
            out.push(0x80 | ((val >> 8) as u8));
            out.push((val & 0xFF) as u8);
        } else {
            out.push(0xFF);
            out.extend_from_slice(&val.to_le_bytes());
        }
    }

    /// Build a minimal valid raw `.7z` archive with Copy codec for CI tests.
    fn build_minimal_7z(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut pack_data = Vec::new();
        for (_, data) in files {
            pack_data.extend_from_slice(data);
        }
        let total_unpacked = pack_data.len() as u64;

        let mut header = Vec::new();
        header.push(0x01); // kHeader
        header.push(0x04); // kMainStreamsInfo
        header.push(0x06); // kPackInfo
        write_7z_num(&mut header, 0);
        write_7z_num(&mut header, 1);
        header.push(0x09); // kSize
        write_7z_num(&mut header, total_unpacked);
        header.push(0x00); // kEnd PackInfo

        header.push(0x07); // kUnpackInfo
        header.push(0x0B); // kFolder
        write_7z_num(&mut header, 1);
        header.push(0x00); // External = 0
        write_7z_num(&mut header, 1); // NumCoders
        header.push(0x01); // id_size=1
        header.push(0x00); // Copy
        header.push(0x0C); // kCodersUnpackSize
        write_7z_num(&mut header, total_unpacked);
        header.push(0x00); // kEnd UnpackInfo

        header.push(0x08); // kSubStreamsInfo
        header.push(0x0D); // kNumUnpackStream
        write_7z_num(&mut header, files.len() as u64);
        if files.len() > 1 {
            header.push(0x09); // kSize
            for (_, data) in &files[..files.len() - 1] {
                write_7z_num(&mut header, data.len() as u64);
            }
        }
        header.push(0x00); // kEnd SubStreamsInfo
        header.push(0x00); // kEnd MainStreamsInfo

        header.push(0x05); // kFilesInfo
        write_7z_num(&mut header, files.len() as u64);
        header.push(0x11); // kName
        let mut names_payload = vec![0x00u8];
        for (name, _) in files {
            for u in name.encode_utf16() {
                names_payload.extend_from_slice(&u.to_le_bytes());
            }
            names_payload.extend_from_slice(&0u16.to_le_bytes());
        }
        write_7z_num(&mut header, names_payload.len() as u64);
        header.extend_from_slice(&names_payload);
        header.push(0x00); // kEnd FilesInfo
        header.push(0x00); // kEnd Header

        let next_hdr_off = pack_data.len() as u64;
        let next_hdr_sz = header.len() as u64;
        let next_hdr_crc = crc32fast::hash(&header);
        let mut start_hdr = Vec::with_capacity(20);
        start_hdr.extend_from_slice(&next_hdr_off.to_le_bytes());
        start_hdr.extend_from_slice(&next_hdr_sz.to_le_bytes());
        start_hdr.extend_from_slice(&next_hdr_crc.to_le_bytes());
        let start_hdr_crc = crc32fast::hash(&start_hdr);

        let mut out = Vec::with_capacity(32 + pack_data.len() + header.len());
        out.extend_from_slice(b"7z\xBC\xAF\x27\x1C");
        out.extend_from_slice(&[0x00, 0x04]);
        out.extend_from_slice(&start_hdr_crc.to_le_bytes());
        out.extend_from_slice(&start_hdr);
        out.extend_from_slice(&pack_data);
        out.extend_from_slice(&header);
        out
    }

    fn build_synthetic_ggm(unity_ver: &str, format_ver: u32, bundle_ver: &str) -> Vec<u8> {
        build_synthetic_ggm_ex(unity_ver, format_ver, bundle_ver, false, 19)
    }

    fn build_synthetic_ggm_ex(
        unity_ver: &str,
        format_ver: u32,
        bundle_ver: &str,
        big_endian: bool,
        target_platform: i32,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&128u32.to_be_bytes()); // metadataSize
        out.extend_from_slice(&256u32.to_be_bytes()); // fileSize
        out.extend_from_slice(&format_ver.to_be_bytes());
        out.extend_from_slice(&128u32.to_be_bytes()); // dataOffset
        out.extend_from_slice(&[u8::from(big_endian), 0, 0, 0]);
        out.extend_from_slice(unity_ver.as_bytes());
        out.push(0);
        if big_endian {
            out.extend_from_slice(&target_platform.to_be_bytes());
        } else {
            out.extend_from_slice(&target_platform.to_le_bytes());
        }
        out.resize(128, 0);
        let write_str = |buf: &mut Vec<u8>, s: &str| {
            let len_bytes = if big_endian {
                (s.len() as u32).to_be_bytes()
            } else {
                (s.len() as u32).to_le_bytes()
            };
            buf.extend_from_slice(&len_bytes);
            buf.extend_from_slice(s.as_bytes());
            while !buf.len().is_multiple_of(4) {
                buf.push(0);
            }
        };
        write_str(&mut out, "Monomi Park");
        write_str(&mut out, "Slime Rancher");
        write_str(&mut out, bundle_ver);
        out
    }

    fn build_synthetic_cli_dll(mvid_bytes: [u8; 16]) -> Vec<u8> {
        build_synthetic_cli_dll_at(mvid_bytes, 0x250, false)
    }

    fn build_synthetic_cli_dll_at(
        mvid_bytes: [u8; 16],
        meta_file_off: usize,
        with_preceding_tilde_stream: bool,
    ) -> Vec<u8> {
        let mut dll = vec![0u8; 0x500];
        dll[0..2].copy_from_slice(b"MZ");
        dll[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        let pe = 0x80usize;
        dll[pe..pe + 4].copy_from_slice(b"PE\0\0");
        dll[pe + 6..pe + 8].copy_from_slice(&1u16.to_le_bytes()); // 1 section
        dll[pe + 20..pe + 22].copy_from_slice(&224u16.to_le_bytes()); // opt hdr size
        let opt = pe + 24;
        dll[opt..opt + 2].copy_from_slice(&0x010Bu16.to_le_bytes()); // PE32
        dll[opt + 208..opt + 212].copy_from_slice(&0x2000u32.to_le_bytes()); // CLR RVA
        let sec = opt + 224;
        dll[sec..sec + 5].copy_from_slice(b".text");
        dll[sec + 8..sec + 12].copy_from_slice(&0x300u32.to_le_bytes()); // vsize
        dll[sec + 12..sec + 16].copy_from_slice(&0x2000u32.to_le_bytes()); // vaddr
        dll[sec + 16..sec + 20].copy_from_slice(&0x300u32.to_le_bytes()); // rsize
        dll[sec + 20..sec + 24].copy_from_slice(&0x200u32.to_le_bytes()); // roff

        let meta_rva = (0x2000usize + (meta_file_off - 0x200)) as u32;
        dll[0x208..0x20C].copy_from_slice(&meta_rva.to_le_bytes());
        let meta = meta_file_off;
        dll[meta..meta + 4].copy_from_slice(b"BSJB");
        dll[meta + 12..meta + 16].copy_from_slice(&8u32.to_le_bytes()); // version len
        dll[meta + 16..meta + 24].copy_from_slice(b"v2.0.507");
        if with_preceding_tilde_stream {
            dll[meta + 26..meta + 28].copy_from_slice(&2u16.to_le_bytes());
            // Stream 0: "#~\0\0" (4 bytes padded relative to meta_off)
            dll[meta + 28..meta + 32].copy_from_slice(&0x60u32.to_le_bytes());
            dll[meta + 32..meta + 36].copy_from_slice(&4u32.to_le_bytes());
            dll[meta + 36..meta + 40].copy_from_slice(b"#~\0\0");
            // Stream 1: "#GUID\0\0\0" starting at meta + 40
            dll[meta + 40..meta + 44].copy_from_slice(&0x70u32.to_le_bytes());
            dll[meta + 44..meta + 48].copy_from_slice(&16u32.to_le_bytes());
            dll[meta + 48..meta + 56].copy_from_slice(b"#GUID\0\0\0");
            dll[meta + 0x70..meta + 0x80].copy_from_slice(&mvid_bytes);
        } else {
            dll[meta + 26..meta + 28].copy_from_slice(&1u16.to_le_bytes());
            dll[meta + 28..meta + 32].copy_from_slice(&0x40u32.to_le_bytes());
            dll[meta + 32..meta + 36].copy_from_slice(&16u32.to_le_bytes());
            dll[meta + 36..meta + 44].copy_from_slice(b"#GUID\0\0\0");
            dll[meta + 0x40..meta + 0x50].copy_from_slice(&mvid_bytes);
        }
        dll
    }

    fn build_synthetic_rpx(compress_crcs: bool, shdrs_at_eof: bool, text_align: u32) -> Vec<u8> {
        let mut text_plain = vec![0u8; 0x100];
        let text_va = AX_DRC_MIX_PATCH_VA - 0x40;
        text_plain[0x10..0x17].copy_from_slice(b"5.6.5p4");
        text_plain[0x40..0x44].copy_from_slice(&AX_DRC_MIX_ORIGINAL);

        let mut data_plain = vec![0u8; 0x80];
        let data_va = DRC_BUFFER_DISABLED_VA - 0x10;
        data_plain[0x10] = 0x00; // IsDRCBufferDisabled = 0 (enabled)

        let text_payload = compress_rpx_section(SHF_RPL_ZLIB, &text_plain).unwrap();
        let data_payload = data_plain.clone();

        // 4 sections: [0]=NULL, [1]=text (zlib), [2]=data (plain), [3]=SHT_RPL_CRCS
        let mut crc_plain = Vec::with_capacity(16);
        crc_plain.extend_from_slice(&0u32.to_be_bytes());
        crc_plain.extend_from_slice(&crc32fast::hash(&text_plain).to_be_bytes());
        crc_plain.extend_from_slice(&crc32fast::hash(&data_plain).to_be_bytes());
        crc_plain.extend_from_slice(&0u32.to_be_bytes());
        let crc_flags = if compress_crcs { SHF_RPL_ZLIB } else { 0 };
        let crc_payload = compress_rpx_section(crc_flags, &crc_plain).unwrap();

        let mut out = vec![0u8; 52];
        out[0..4].copy_from_slice(b"\x7fELF");
        out[46..48].copy_from_slice(&40u16.to_be_bytes()); // e_shentsize
        out[48..50].copy_from_slice(&4u16.to_be_bytes()); // e_shnum

        let shdr_off_before = 64usize;
        if !shdrs_at_eof {
            out[32..36].copy_from_slice(&(shdr_off_before as u32).to_be_bytes());
            out.resize(shdr_off_before + 4 * 40, 0);
        }

        let align_up = |buf: &mut Vec<u8>, a: usize| -> u32 {
            let p = (buf.len() + a - 1) & !(a - 1);
            buf.resize(p, 0);
            p as u32
        };

        let text_off = align_up(&mut out, 64);
        out.extend_from_slice(&text_payload);
        let data_off = align_up(&mut out, 64);
        out.extend_from_slice(&data_payload);
        let crc_off = align_up(&mut out, 64);
        out.extend_from_slice(&crc_payload);

        let shdrs: [[u32; 10]; 4] = [
            [0; 10],
            [
                0,
                SHT_PROGBITS,
                SHF_RPL_ZLIB,
                text_va,
                text_off,
                text_payload.len() as u32,
                0,
                0,
                text_align,
                0,
            ],
            [
                0,
                SHT_PROGBITS,
                0,
                data_va,
                data_off,
                data_payload.len() as u32,
                0,
                0,
                64,
                0,
            ],
            [
                0,
                SHT_RPL_CRCS,
                crc_flags,
                0,
                crc_off,
                crc_payload.len() as u32,
                0,
                0,
                4,
                0,
            ],
        ];

        if shdrs_at_eof {
            let eof_shoff = align_up(&mut out, 4);
            out[32..36].copy_from_slice(&eof_shoff.to_be_bytes());
            for sh in &shdrs {
                for &f in sh {
                    out.extend_from_slice(&f.to_be_bytes());
                }
            }
        } else {
            for (i, sh) in shdrs.iter().enumerate() {
                let base = shdr_off_before + i * 40;
                for (j, &f) in sh.iter().enumerate() {
                    out[base + j * 4..base + j * 4 + 4].copy_from_slice(&f.to_be_bytes());
                }
            }
        }
        out
    }

    fn build_synthetic_slime_wup_zip(zip_path: &Path, zip_prefix: &str) {
        let tmp = tempfile::tempdir().unwrap();
        let wup_dir = tmp.path().join("packed_wup");
        let app_xml = generate_app_xml().into_bytes();
        let cos_xml = generate_cos_xml().into_bytes();
        let meta_xml = generate_meta_xml().into_bytes();
        let wup_meta = WupTitleMetadata::from_app_xml(&app_xml).unwrap();
        let opts = WupPackOptions::new(wup_meta);
        let cancel = AtomicBool::new(false);
        let entries = vec![
            WupEntry {
                path: "code/app.xml".to_string(),
                payload: EntryPayload::Bytes(app_xml),
            },
            WupEntry {
                path: "code/cos.xml".to_string(),
                payload: EntryPayload::Bytes(cos_xml),
            },
            WupEntry {
                path: "code/Unity-master.rpx".to_string(),
                payload: EntryPayload::Bytes(b"\x7fELFsynthetic-rpx-payload".to_vec()),
            },
            WupEntry {
                path: "meta/meta.xml".to_string(),
                payload: EntryPayload::Bytes(meta_xml),
            },
            // Deliberately CRLF + trailing newline so decrypt_from_archive must normalize to exact 25 bytes!
            WupEntry {
                path: "content/Data/app.info".to_string(),
                payload: EntryPayload::Bytes(b"Monomi Park\r\nSlime Rancher\r\n".to_vec()),
            },
            WupEntry {
                path: "content/Data/level0".to_string(),
                payload: EntryPayload::Bytes(vec![0x5Au8; 1024]),
            },
        ];
        pack_wup_dir(entries, &opts, &wup_dir, &cancel, &|_, _, _| {}).unwrap();

        let mut zw = zip::ZipWriter::new(File::create(zip_path).unwrap());
        let zopts = zip::write::SimpleFileOptions::default();
        for entry in fs::read_dir(&wup_dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().to_string();
            let data = fs::read(entry.path()).unwrap();
            zw.start_file(format!("{zip_prefix}{name}"), zopts).unwrap();
            zw.write_all(&data).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn xml_generators_match_live_wup_bit_for_bit() {
        let app = generate_app_xml();
        let cos = generate_cos_xml();
        let meta = generate_meta_xml();

        assert_eq!(app.len(), 710, "app.xml byte length mismatch");
        assert_eq!(sha256_hex(app.as_bytes()), LIVE_APP_XML_SHA256);

        assert_eq!(cos.len(), 4_169, "cos.xml byte length mismatch");
        assert_eq!(sha256_hex(cos.as_bytes()), LIVE_COS_XML_SHA256);

        assert_eq!(meta.len(), 9_781, "meta.xml byte length mismatch");
        assert_eq!(sha256_hex(meta.as_bytes()), LIVE_META_XML_SHA256);

        if let Ok(stage_env) = std::env::var("PARHELIO_SLIME_STAGE_DIR") {
            let stage = Path::new(&stage_env);
            if stage.is_dir() {
                assert_eq!(app.as_bytes(), fs::read(stage.join("code/app.xml")).unwrap());
                assert_eq!(cos.as_bytes(), fs::read(stage.join("code/cos.xml")).unwrap());
                assert_eq!(meta.as_bytes(), fs::read(stage.join("meta/meta.xml")).unwrap());
            }
        }
    }

    #[test]
    fn clean_slime_wiiu_rpl_matches_live_sha256() {
        let repo_rpl = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../byoa-packs/slime/slime_wiiu.rpl");
        if repo_rpl.is_file() {
            let bytes = fs::read(&repo_rpl).unwrap();
            assert_eq!(bytes.len(), SLIME_WIIU_RPL_BYTES);
            assert_eq!(sha256_hex(&bytes), SLIME_WIIU_RPL_SHA256);
        }
    }

    #[test]
    fn wiiu_tga2_and_btsnd_generators_match_cafe_os_spec() {
        let icon_rgba = vec![0xAAu8; 128 * 128 * 4];
        let icon_tga = encode_wiiu_tga2(&icon_rgba, 128, 128, true).unwrap();
        assert_eq!(icon_tga.len(), 65_580);
        assert_eq!(&icon_tga[0..3], &[0, 0, 2]);
        assert_eq!(icon_tga[16], 32);
        assert_eq!(icon_tga[17], 0x08);
        assert_eq!(&icon_tga[icon_tga.len() - 18..], b"TRUEVISION-XFILE.\0");

        let tv_rgba = vec![0x55u8; 1280 * 720 * 4];
        let tv_tga = encode_wiiu_tga2(&tv_rgba, 1280, 720, false).unwrap();
        assert_eq!(tv_tga.len(), 2_764_844);
        assert_eq!(tv_tga[16], 24);
        assert_eq!(tv_tga[17], 0x00);

        let drc_rgba = vec![0x33u8; 854 * 480 * 4];
        let drc_tga = encode_wiiu_tga2(&drc_rgba, 854, 480, false).unwrap();
        assert_eq!(drc_tga.len(), 1_229_804);

        let logo_rgba = vec![0xFFu8; 170 * 42 * 4];
        let logo_tga = encode_wiiu_tga2(&logo_rgba, 170, 42, true).unwrap();
        assert_eq!(logo_tga.len(), 28_604);

        let pcm: Vec<i16> = (0..480)
            .flat_map(|i| [(i * 40) as i16, -(i * 40) as i16])
            .collect();
        let btsnd = encode_wiiu_btsnd(&pcm, 0).unwrap();
        assert_eq!(btsnd.len(), 8 + 480 * 4);
        assert_eq!(u32::from_be_bytes(btsnd[0..4].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(btsnd[4..8].try_into().unwrap()), 0);
    }

    #[test]
    fn gcadpcm_roundtrip_snr_and_fsb5_container_integrity() {
        let n = 4800usize;
        let mut stereo = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f64 / 48_000.0;
            let l = (18_000.0 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()).round() as i16;
            let r = (15_000.0 * (2.0 * std::f64::consts::PI * 880.0 * t).sin()).round() as i16;
            stereo.push(l);
            stereo.push(r);
        }

        let enc = encode_gcadpcm(&stereo, 2).unwrap();
        assert_eq!(enc.dspcoeff.len(), 92);
        assert_eq!(enc.payload.len() % 32, 0);

        let ch_bytes = n.div_ceil(14) * 8;
        let words = ch_bytes / 2;
        for c in 0..2usize {
            let mut deint = vec![0u8; ch_bytes];
            for w in 0..words {
                deint[w * 2] = enc.payload[w * 4 + c * 2];
                deint[w * 2 + 1] = enc.payload[w * 4 + c * 2 + 1];
            }
            let dec = decode_gcadpcm_channel(&deint, n as u32, &enc.dspcoeff[c * 46..c * 46 + 46])
                .unwrap();
            assert_eq!(dec.len(), n);
            let (mut sig_p, mut err_p) = (0.0f64, 0.0f64);
            for i in 0..n {
                let s = f64::from(stereo[i * 2 + c]);
                let e = s - f64::from(dec[i]);
                sig_p += s * s;
                err_p += e * e;
            }
            let snr_db = 10.0 * (sig_p / err_p.max(1e-9)).log10();
            assert!(snr_db > 28.0, "GCADPCM channel {c} SNR too low: {snr_db:.2} dB");
        }

        let fsb = build_fsb5_gcadpcm(&enc, 48_000, "sharedassets2.assets:12345").unwrap();
        let info = inspect_fsb5(&fsb).unwrap();
        assert_eq!(
            info,
            Fsb5Info {
                mode: FSB5_MODE_GCADPCM,
                sample_rate: 48_000,
                channels: 2,
                num_samples: n as u32,
                dspcoeff_len: 92,
                data_size: enc.payload.len() as u32,
            }
        );

        if let Ok(ref_bin_env) = std::env::var("PARHELIO_SLIME_GCADPCM_BIN") {
            let ref_bin = Path::new(&ref_bin_env);
            if ref_bin.is_file() {
                let tmp = tempfile::tempdir().unwrap();
                let wav_p = tmp.path().join("test.wav");
                let coeff_p = tmp.path().join("coeff.bin");
                let data_p = tmp.path().join("data.bin");
                let pcm_bytes_len = (stereo.len() * 2) as u32;
                let mut wav = Vec::with_capacity(44 + pcm_bytes_len as usize);
                wav.extend_from_slice(b"RIFF");
                wav.extend_from_slice(&(36 + pcm_bytes_len).to_le_bytes());
                wav.extend_from_slice(b"WAVEfmt ");
                wav.extend_from_slice(&16u32.to_le_bytes());
                wav.extend_from_slice(&1u16.to_le_bytes());
                wav.extend_from_slice(&2u16.to_le_bytes());
                wav.extend_from_slice(&48_000u32.to_le_bytes());
                wav.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
                wav.extend_from_slice(&4u16.to_le_bytes());
                wav.extend_from_slice(&16u16.to_le_bytes());
                wav.extend_from_slice(b"data");
                wav.extend_from_slice(&pcm_bytes_len.to_le_bytes());
                for &s in &stereo {
                    wav.extend_from_slice(&s.to_le_bytes());
                }
                fs::write(&wav_p, &wav).unwrap();
                let status = std::process::Command::new(ref_bin)
                    .args([wav_p.as_os_str(), coeff_p.as_os_str(), data_p.as_os_str()])
                    .status()
                    .unwrap();
                assert!(status.success());
                assert_eq!(enc.dspcoeff, fs::read(&coeff_p).unwrap());
                assert_eq!(enc.payload, fs::read(&data_p).unwrap());
            }
        }
    }

    #[test]
    fn builder_info_has_clean_metadata_without_nolog() {
        let info = SlimeRancherBuilder::new().info();
        assert_eq!(info.id, "slime-rancher");
        assert_eq!(info.subtitle, "v45");
        assert_eq!(info.port_version, "v45");
        assert_eq!(info.default_wup_folder_name.as_deref(), Some("SlimeRancher_WiiU"));
        assert_eq!(
            info.default_decrypted_folder_name.as_deref(),
            Some("SlimeRancher_WiiU")
        );
        assert!(info.accepted_formats_hint.contains(".7z"));
        assert!(!info.subtitle.contains("NoLog"));
        assert!(!info.port_version.contains("NoLog"));
        assert!(!info.default_wup_folder_name.as_deref().unwrap().contains("NoLog"));
        assert!(!info.default_decrypted_folder_name.as_deref().unwrap().contains("NoLog"));
    }

    #[test]
    fn synthetic_v122_folder_and_zip_inspect_correctly_and_reject_unrelated() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("SlimeRancher_Data");
        let mgd_dir = data_dir.join("Managed");
        fs::create_dir_all(&mgd_dir).unwrap();
        fs::write(data_dir.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(
            data_dir.join("globalgamemanagers"),
            build_synthetic_ggm("2017.1.3f1", 17, "1.2.2"),
        )
        .unwrap();
        fs::write(tmp.path().join("steam_api64.dll"), b"stub").unwrap();
        let v122_mvid_raw: [u8; 16] = [
            0x05, 0xA1, 0xAF, 0x90, 0x11, 0x75, 0x87, 0x4B, 0xAB, 0x5F, 0xCA, 0xED, 0x38, 0xCC,
            0x34, 0x35,
        ];
        fs::write(
            mgd_dir.join("Assembly-CSharp.dll"),
            build_synthetic_cli_dll(v122_mvid_raw),
        )
        .unwrap();

        let builder = SlimeRancherBuilder::new();
        let keys = UserKeys::default();
        let ctx = InspectContext {
            extra_sources: &[],
            extra_paths: &[],
            user_keys: &keys,
            output_format: None,
        };

        // 1. Directory inspection (v1.2.2 Steam)
        let src = open_virtual_source(tmp.path(), &OpenOptions::default()).unwrap();
        let insp = builder.inspect(src, &ctx).unwrap().expect("should match v1.2.2 folder");
        assert_eq!(insp.matched_game_id.as_deref(), Some("slime-rancher"));
        assert!(insp.compatible);
        assert!(insp.build_available);
        assert_eq!(insp.status, InspectionStatus::Ready);
        assert_eq!(insp.detected_version.as_deref(), Some("v1.2.2 (Steam)"));
        assert_eq!(insp.detected_region, None);
        assert_eq!(
            insp.extra_details["assemblyCSharpMvid"].as_str(),
            Some(V122_ASSEMBLY_CSHARP_MVID)
        );
        assert!(insp.legal_blockers.is_empty());

        // 2. ZIP inspection (v1.4.4 synthetic copy -> also accepted!)
        let zip_path = tmp.path().join("slime_v144.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("SlimeRancher/SlimeRancher_Data/app.info", opts).unwrap();
            zw.write_all(b"Monomi Park\nSlime Rancher").unwrap();
            zw.start_file("SlimeRancher/SlimeRancher_Data/globalgamemanagers", opts).unwrap();
            zw.write_all(&build_synthetic_ggm("2019.4.29f1", 21, "1.4.4")).unwrap();
            zw.start_file("SlimeRancher/SlimeRancher_Data/Managed/Assembly-CSharp.dll", opts)
                .unwrap();
            zw.write_all(&build_synthetic_cli_dll(v122_mvid_raw)).unwrap();
            zw.finish().unwrap();
        }
        let zsrc = open_virtual_source(&zip_path, &OpenOptions::default()).unwrap();
        let zinsp = builder.inspect(zsrc, &ctx).unwrap().expect("should match v1.4.4 zip");
        assert!(zinsp.compatible);
        assert!(zinsp.build_available);
        assert_eq!(zinsp.status, InspectionStatus::Ready);
        assert_eq!(zinsp.detected_version.as_deref(), Some("v1.4.4"));

        // 3. Unrelated directory returns Ok(None)
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("hello.txt"), b"not slime rancher").unwrap();
        let osrc = open_virtual_source(other.path(), &OpenOptions::default()).unwrap();
        assert!(builder.inspect(osrc, &ctx).unwrap().is_none());
    }

    #[test]
    fn rejects_slime_rancher_2_wiiu_dump_contradictions_and_2file_stubs() {
        let builder = SlimeRancherBuilder::new();
        let keys = UserKeys::default();
        let ctx = InspectContext {
            extra_sources: &[],
            extra_paths: &[],
            user_keys: &keys,
            output_format: None,
        };
        let dummy_mvid = [0x11u8; 16];

        // 1. Slime Rancher 2 -> Rejected (Unsupported, compatible=false)
        let sr2_dir = tempfile::tempdir().unwrap();
        let sr2_data = sr2_dir.path().join("SlimeRancher2_Data");
        fs::create_dir_all(sr2_data.join("Managed")).unwrap();
        fs::write(sr2_data.join("app.info"), b"Monomi Park\nSlime Rancher 2").unwrap();
        fs::write(
            sr2_data.join("globalgamemanagers"),
            build_synthetic_ggm("2021.3.1f1", 22, "0.5.0"),
        )
        .unwrap();
        fs::write(
            sr2_data.join("Managed/Assembly-CSharp.dll"),
            build_synthetic_cli_dll(dummy_mvid),
        )
        .unwrap();
        let sr2_src = open_virtual_source(sr2_dir.path(), &OpenOptions::default()).unwrap();
        let sr2_insp = builder.inspect(sr2_src, &ctx).unwrap().expect("SR2 should return diagnostic");
        assert_eq!(sr2_insp.status, InspectionStatus::Unsupported);
        assert!(!sr2_insp.compatible);
        assert!(!sr2_insp.build_available);
        assert!(sr2_insp.message.contains("Slime Rancher 2"));

        // 2. Already a Wii U dump (big_endian=true, target_platform=26) -> Rejected with clear message
        let wiiu_dir = tempfile::tempdir().unwrap();
        let wiiu_data = wiiu_dir.path().join("content/Data");
        fs::create_dir_all(&wiiu_data).unwrap();
        fs::write(wiiu_data.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(
            wiiu_data.join("globalgamemanagers"),
            build_synthetic_ggm_ex("5.6.5p4", 17, "1.2.2", true, 26),
        )
        .unwrap();
        fs::write(wiiu_data.join("level0"), b"wiiu-level0").unwrap();
        let wiiu_src = open_virtual_source(wiiu_dir.path(), &OpenOptions::default()).unwrap();
        let wiiu_insp = builder
            .inspect(wiiu_src, &ctx)
            .unwrap()
            .expect("Wii U dump should return clear rejection");
        assert_eq!(wiiu_insp.status, InspectionStatus::Unsupported);
        assert!(!wiiu_insp.compatible);
        assert!(wiiu_insp.message.to_ascii_lowercase().contains("already a wii u copy"));

        // 3. Contradicting app.info inside a folder named SlimeRancher_Data -> Ok(None)
        let fake_dir = tempfile::tempdir().unwrap();
        let fake_data = fake_dir.path().join("SlimeRancher_Data");
        fs::create_dir_all(fake_data.join("Managed")).unwrap();
        fs::write(fake_data.join("app.info"), b"Team Cherry\nHollow Knight").unwrap();
        fs::write(
            fake_data.join("globalgamemanagers"),
            build_synthetic_ggm("2017.1.3f1", 17, "1.2.2"),
        )
        .unwrap();
        fs::write(
            fake_data.join("Managed/Assembly-CSharp.dll"),
            build_synthetic_cli_dll(dummy_mvid),
        )
        .unwrap();
        let fake_src = open_virtual_source(fake_dir.path(), &OpenOptions::default()).unwrap();
        assert!(builder.inspect(fake_src, &ctx).unwrap().is_none());

        // 4. Non-segment boundary folder `NotSlimeRancher_Data` without app.info -> Ok(None)
        let nonseg_dir = tempfile::tempdir().unwrap();
        let nonseg_data = nonseg_dir.path().join("NotSlimeRancher_Data/Managed");
        fs::create_dir_all(&nonseg_data).unwrap();
        fs::write(
            nonseg_data.join("Assembly-CSharp.dll"),
            build_synthetic_cli_dll(dummy_mvid),
        )
        .unwrap();
        let nonseg_src = open_virtual_source(nonseg_dir.path(), &OpenOptions::default()).unwrap();
        assert!(builder.inspect(nonseg_src, &ctx).unwrap().is_none());

        // 5. 2-file stub (`app.info` + `globalgamemanagers` ONLY) -> Incomplete (NOT Ready, NOT Err!)
        let stub_dir = tempfile::tempdir().unwrap();
        let stub_data = stub_dir.path().join("SlimeRancher_Data");
        fs::create_dir_all(&stub_data).unwrap();
        fs::write(stub_data.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(
            stub_data.join("globalgamemanagers"),
            build_synthetic_ggm("2019.4.29f1", 21, "1.4.4"),
        )
        .unwrap();
        let stub_src = open_virtual_source(stub_dir.path(), &OpenOptions::default()).unwrap();
        let stub_insp = builder
            .inspect(stub_src, &ctx)
            .unwrap()
            .expect("2-file stub must return Incomplete");
        assert_eq!(stub_insp.status, InspectionStatus::Incomplete);
        assert!(!stub_insp.compatible);
        assert!(!stub_insp.build_available);

        // 6. Corrupt `globalgamemanagers` with valid SR1 `app.info` -> Incomplete (NOT Err!)
        let corrupt_dir = tempfile::tempdir().unwrap();
        let corrupt_data = corrupt_dir.path().join("SlimeRancher_Data");
        fs::create_dir_all(&corrupt_data).unwrap();
        fs::write(corrupt_data.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(corrupt_data.join("globalgamemanagers"), b"broken").unwrap();
        let corrupt_src = open_virtual_source(corrupt_dir.path(), &OpenOptions::default()).unwrap();
        let corrupt_insp = builder
            .inspect(corrupt_src, &ctx)
            .unwrap()
            .expect("corrupt ggm must return Incomplete");
        assert_eq!(corrupt_insp.status, InspectionStatus::Incomplete);

        // 7. Folder containing BOTH an unrelated first `app.info` AND valid `SlimeRancher_Data` -> Ready!
        let multi_dir = tempfile::tempdir().unwrap();
        let other_app = multi_dir.path().join("AAA_OtherGame_Data");
        fs::create_dir_all(&other_app).unwrap();
        fs::write(other_app.join("app.info"), b"Other Studio\nOther Game").unwrap();
        let sr_app = multi_dir.path().join("SlimeRancher_Data");
        fs::create_dir_all(&sr_app).unwrap();
        fs::write(sr_app.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(
            sr_app.join("globalgamemanagers"),
            build_synthetic_ggm("2019.4.29f1", 21, "1.4.4"),
        )
        .unwrap();
        fs::write(sr_app.join("resources.assets"), b"synthetic-resources").unwrap();
        let multi_src = open_virtual_source(multi_dir.path(), &OpenOptions::default()).unwrap();
        let multi_insp = builder
            .inspect(multi_src, &ctx)
            .unwrap()
            .expect("must skip unrelated app.info and find SlimeRancher_Data");
        assert_eq!(multi_insp.status, InspectionStatus::Ready);

        // 8. Root-level `Managed/Assembly-CSharp.dll` inside `SlimeRancher_Data` missing `app.info` -> Incomplete
        let missing_info_root = tempfile::tempdir().unwrap();
        let sr_direct = missing_info_root.path().join("SlimeRancher_Data");
        fs::create_dir_all(sr_direct.join("Managed")).unwrap();
        fs::write(
            sr_direct.join("Managed/Assembly-CSharp.dll"),
            build_synthetic_cli_dll(dummy_mvid),
        )
        .unwrap();
        let direct_src = open_virtual_source(&sr_direct, &OpenOptions::default()).unwrap();
        let direct_insp = builder
            .inspect(direct_src, &ctx)
            .unwrap()
            .expect("missing app.info inside SlimeRancher_Data must return Incomplete");
        assert_eq!(direct_insp.status, InspectionStatus::Incomplete);
    }

    #[test]
    fn inspects_seven_zip_macos_app_executable_siblings_and_inno6_hint() {
        let builder = SlimeRancherBuilder::new();
        let keys = UserKeys::default();
        let ctx = InspectContext {
            extra_sources: &[],
            extra_paths: &[],
            user_keys: &keys,
            output_format: None,
        };
        let dummy_mvid = [0x22u8; 16];
        let ggm = build_synthetic_ggm("2019.4.29f1", 21, "1.4.4");
        let dll = build_synthetic_cli_dll(dummy_mvid);

        // 1. `.7z` archive inspection
        let tmp = tempfile::tempdir().unwrap();
        let sz_path = tmp.path().join("slime_rancher_pc.7z");
        let sz_bytes = build_minimal_7z(&[
            ("SlimeRancher/SlimeRancher_Data/app.info", b"Monomi Park\nSlime Rancher"),
            ("SlimeRancher/SlimeRancher_Data/globalgamemanagers", &ggm),
            ("SlimeRancher/SlimeRancher_Data/Managed/Assembly-CSharp.dll", &dll),
        ]);
        fs::write(&sz_path, sz_bytes).unwrap();
        let sz_src = open_virtual_source(&sz_path, &OpenOptions::default()).unwrap();
        assert_eq!(sz_src.kind(), InputKind::SevenZip);
        let sz_insp = builder
            .inspect(sz_src, &ctx)
            .unwrap()
            .expect(".7z Slime Rancher copy must match");
        assert_eq!(sz_insp.status, InspectionStatus::Ready);
        assert_eq!(sz_insp.detected_version.as_deref(), Some("v1.4.4"));

        // 2. macOS `.app` bundle + selecting inner `Contents/MacOS/SlimeRancher` binary directly
        let app_root = tmp.path().join("SlimeRancher.app");
        let app_data = app_root.join("Contents/Resources/Data");
        let app_macos = app_root.join("Contents/MacOS");
        fs::create_dir_all(app_data.join("Managed")).unwrap();
        fs::create_dir_all(&app_macos).unwrap();
        fs::write(app_data.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(app_data.join("globalgamemanagers"), &ggm).unwrap();
        fs::write(app_data.join("Managed/Assembly-CSharp.dll"), &dll).unwrap();
        let mac_bin = app_macos.join("SlimeRancher");
        fs::write(&mac_bin, b"\xCF\xFA\xED\xFEbinary").unwrap();

        let app_src = open_virtual_source(&app_root, &OpenOptions::default()).unwrap();
        assert_eq!(app_src.kind(), InputKind::MacAppBundle);
        assert_eq!(
            builder.inspect(app_src, &ctx).unwrap().unwrap().status,
            InspectionStatus::Ready
        );

        let bin_src = open_virtual_source(&mac_bin, &OpenOptions::default()).unwrap();
        assert_eq!(
            builder.inspect(bin_src, &ctx).unwrap().unwrap().status,
            InspectionStatus::Ready
        );

        // 3. Direct PC `.exe` / Linux binary with lowercase `slimerancher_data` + `mainData` + `level0` (v0.2.2)
        let linux_dir = tmp.path().join("linux_copy");
        let lower_data = linux_dir.join("slimerancher_data");
        fs::create_dir_all(&lower_data).unwrap();
        fs::write(lower_data.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(
            lower_data.join("mainData"),
            build_synthetic_ggm("5.2.2f1", 15, "0.2.2"),
        )
        .unwrap();
        fs::write(lower_data.join("level0"), b"early-access-level0").unwrap();
        let exe_path = linux_dir.join("SlimeRancher.x86_64");
        fs::write(&exe_path, b"\x7fELFdummy").unwrap();
        let exe_src = open_virtual_source(&exe_path, &OpenOptions::default()).unwrap();
        let exe_insp = builder
            .inspect(exe_src, &ctx)
            .unwrap()
            .expect("Linux executable sibling lookup must succeed");
        assert_eq!(exe_insp.status, InspectionStatus::Ready);
        assert_eq!(exe_insp.detected_version.as_deref(), Some("v0.2.2"));

        // 4. Inno Setup 6.x Slime Rancher installer -> actionable Unsupported hint (NOT swallowed!)
        let inno6_path = tmp.path().join("setup_slime_rancher_1.4.4.exe");
        let mut inno6 = vec![0u8; 256];
        inno6[0..2].copy_from_slice(b"MZ");
        inno6[64..92].copy_from_slice(b"Inno Setup Setup Data (6.2.)");
        fs::write(&inno6_path, &inno6).unwrap();
        let inno6_src = open_virtual_source(&inno6_path, &OpenOptions::default()).unwrap();
        assert_eq!(inno6_src.kind(), InputKind::InnoSetupExe);
        let inno6_insp = builder
            .inspect(inno6_src, &ctx)
            .unwrap()
            .expect("Inno 6.x Slime installer must produce actionable Unsupported inspection");
        assert_eq!(inno6_insp.status, InspectionStatus::Unsupported);
        assert!(!inno6_insp.compatible);
        assert!(inno6_insp
            .fix_hint
            .as_deref()
            .is_some_and(|h| h.contains("Run the GOG installer first")));

        // 5. Unrelated Inno Setup 6.x installer -> Ok(None)
        let other_inno = tmp.path().join("setup_other_game.exe");
        fs::write(&other_inno, &inno6).unwrap();
        let other_src = open_virtual_source(&other_inno, &OpenOptions::default()).unwrap();
        assert!(builder.inspect(other_src, &ctx).unwrap().is_none());
    }

    #[test]
    fn rpx_synthetic_patch_and_malformed_bounds_safety() {
        // 1. Standard layout (shdrs before data, uncompressed CRCs)
        let rpx_std = build_synthetic_rpx(false, false, 64);
        let rep = inspect_wiiu_unity_rpx(&rpx_std).unwrap();
        assert_eq!(rep.detected_unity_version.as_deref(), Some("5.6.5p4"));
        assert_eq!(rep.ax_drc_patch_state, "unpatched_stock");
        assert_eq!(rep.drc_buffer_enabled, Some(true));
        assert!(rep.crcs_valid);

        let patched_std = patch_wiiu_unity_rpx_ax_drc(&rpx_std).unwrap();
        let rep_after = inspect_wiiu_unity_rpx(&patched_std).unwrap();
        assert_eq!(rep_after.ax_drc_patch_state, "patched_ax_drc_tv_and_gamepad");
        assert_eq!(rep_after.drc_buffer_enabled, Some(true));
        assert!(rep_after.crcs_valid);

        // 2. Compressed SHT_RPL_CRCS + shdrs located at EOF (`e_shoff >= first_data_off`)
        let rpx_eof = build_synthetic_rpx(true, true, 128);
        let rep_eof = inspect_wiiu_unity_rpx(&rpx_eof).unwrap();
        assert!(rep_eof.crcs_valid);
        assert_eq!(rep_eof.ax_drc_patch_state, "unpatched_stock");
        let patched_eof = patch_wiiu_unity_rpx_ax_drc(&rpx_eof).unwrap();
        let rep_eof_after = inspect_wiiu_unity_rpx(&patched_eof).unwrap();
        assert!(rep_eof_after.crcs_valid);
        assert_eq!(rep_eof_after.ax_drc_patch_state, "patched_ax_drc_tv_and_gamepad");

        // 3. Malformed RPX cases — zero panics, zero OOM, all return Err
        assert!(inspect_wiiu_unity_rpx(b"").is_err());
        assert!(inspect_wiiu_unity_rpx(b"\x7fELFshort").is_err());

        // Non-power-of-two section alignment (100) rejected cleanly
        let bad_align = build_synthetic_rpx(false, false, 100);
        assert!(patch_wiiu_unity_rpx_ax_drc(&bad_align).is_err());

        // Zlib header claiming 4 GiB uncompressed length -> rejected by 256 MiB cap without OOM!
        let mut bomb = vec![0xFF, 0xFF, 0xFF, 0xFF];
        bomb.extend_from_slice(&[0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]);
        assert!(decompress_rpx_section(SHF_RPL_ZLIB, &bomb).is_err());

        // Truncated zlib section (< 4 bytes)
        assert!(decompress_rpx_section(SHF_RPL_ZLIB, &[0x00, 0x01]).is_err());

        // Out-of-bounds section slice in shdr table
        let mut oob = build_synthetic_rpx(false, false, 64);
        let sh1_off_pos = 64 + 40 + 4 * 4;
        oob[sh1_off_pos..sh1_off_pos + 4].copy_from_slice(&0xFFFF_FF00u32.to_be_bytes());
        assert!(inspect_wiiu_unity_rpx(&oob).is_err());
        assert!(patch_wiiu_unity_rpx_ax_drc(&oob).is_err());
    }

    #[test]
    fn synthetic_wup_and_decrypted_end_to_end_overwrite_cancel_and_progress() {
        let tmp = tempfile::tempdir().unwrap();
        let synth_zip = tmp.path().join("synthetic_slime_wup.zip");
        // Non-hardcoded nested prefix proves dynamic prefix derivation from `title.tmd`
        build_synthetic_slime_wup_zip(&synth_zip, "CustomWrapper/TitleDir/");

        let work = tempfile::tempdir().unwrap();
        let keys = UserKeys::default();

        // 1. WUP extraction over an existing directory containing read-only old files
        let wup_dest = work.path().join("SlimeRancher_WiiU");
        fs::create_dir_all(&wup_dest).unwrap();
        let old_file = wup_dest.join("stale.bin");
        fs::write(&old_file, b"stale").unwrap();
        let mut perms = fs::metadata(&old_file).unwrap().permissions();
        perms.set_readonly(true);
        let _ = fs::set_permissions(&old_file, perms);

        let wup_events = Arc::new(Mutex::new(Vec::<crate::byoa::BuildProgress>::new()));
        let wup_events_cb = Arc::clone(&wup_events);
        let cancel = Arc::new(AtomicBool::new(false));
        let on_prog = move |p: crate::byoa::BuildProgress| {
            wup_events_cb.lock().unwrap().push(p);
        };
        let wup_ctx = BuildContext {
            work_dir: work.path(),
            destination_path: &wup_dest,
            extra_sources: &[],
            extra_paths: &[],
            patch_pack_override: None,
            user_keys: &keys,
            allow_zero_common_key: false,
            cancel: Arc::clone(&cancel),
            progress: &on_prog,
        };
        let wup_prog = MonotonicProgress::new(&wup_ctx);
        // Simulate mirror retry attempting to regress progress from 40% -> 10%
        wup_prog.emit("downloading_patch", 40.0, 2, 4, 40, 100, "pack", "mirror 1");
        wup_prog.emit("downloading_patch", 10.0, 2, 4, 10, 100, "pack", "mirror 2 retry");

        let wup_art =
            extract_wup_from_archive(&synth_zip, &wup_dest, "v1.4.4", &wup_ctx, &wup_prog)
                .expect("synthetic WUP extraction must succeed");
        assert!(wup_dest.join("title.tmd").is_file());
        assert!(wup_dest.join("title.tik").is_file());
        assert!(wup_dest.join("title.cert").is_file());
        assert!(wup_dest.join("00000000.app").is_file());
        assert!(!wup_dest.join("stale.bin").exists());
        assert!(wup_art.files_written >= 4);

        // Verify monotonic progress, initial total_bytes on packing_wup, verifying finalization,
        // and NO duplicate "done" event inside builder
        let recorded = wup_events.lock().unwrap().clone();
        assert!(!recorded.is_empty());
        assert!(recorded.iter().all(|p| p.phase != "done" && p.percent <= 99.0));
        for pair in recorded.windows(2) {
            assert!(
                pair[1].percent >= pair[0].percent,
                "progress went backward: {} -> {}",
                pair[0].percent,
                pair[1].percent
            );
        }
        let first_pack = recorded
            .iter()
            .find(|p| p.phase == "packing_wup")
            .expect("must emit initial packing_wup event");
        assert!((first_pack.percent - 60.0).abs() < 0.01);
        assert_eq!(first_pack.bytes_done, 0);
        assert!(first_pack.bytes_total > 0);
        assert!(
            recorded
                .iter()
                .any(|p| p.phase == "verifying" && (p.percent - 97.5).abs() < 0.01),
            "must emit verifying event at 97.5%"
        );
        let last_wup = recorded.last().unwrap();
        assert_eq!(last_wup.phase, "verifying");
        assert!((last_wup.percent - 99.0).abs() < 0.01);
        assert_eq!(last_wup.bytes_done, last_wup.bytes_total);
        // Verify phase never regresses from verifying back to packing_wup
        let first_verify_idx = recorded.iter().position(|p| p.phase == "verifying").unwrap();
        assert!(
            recorded[first_verify_idx..]
                .iter()
                .all(|p| p.phase == "verifying"),
            "phase regressed after entering verifying"
        );
        // Verify no stranded staging or backup directories
        for entry in fs::read_dir(work.path()).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            assert!(!name.starts_with(".old-") && !name.starts_with(".parhelio-"));
        }

        // 2. Decrypted extraction -> exact 25-byte `content/Data/app.info` & live-parity XMLs
        let dec_dest = work.path().join("SlimeRancher_WiiU_Dec");
        let dec_events = Arc::new(Mutex::new(Vec::<crate::byoa::BuildProgress>::new()));
        let dec_events_cb = Arc::clone(&dec_events);
        let on_dec_prog = move |p: crate::byoa::BuildProgress| {
            dec_events_cb.lock().unwrap().push(p);
        };
        let dec_ctx = BuildContext {
            work_dir: work.path(),
            destination_path: &dec_dest,
            extra_sources: &[],
            extra_paths: &[],
            patch_pack_override: None,
            user_keys: &keys,
            allow_zero_common_key: false,
            cancel: Arc::clone(&cancel),
            progress: &on_dec_prog,
        };
        let dec_prog = MonotonicProgress::new(&dec_ctx);
        let dec_art =
            decrypt_from_archive(&synth_zip, &dec_dest, "v1.4.4", &dec_ctx, &dec_prog)
                .expect("synthetic Decrypted extraction must succeed");
        assert!(dec_art.files_written >= 6);
        assert_eq!(
            fs::read(dec_dest.join("content/Data/app.info")).unwrap(),
            b"Monomi Park\nSlime Rancher"
        );
        assert_eq!(
            fs::read(dec_dest.join("content/Data/app.info")).unwrap().len(),
            25
        );
        assert_eq!(
            sha256_hex(&fs::read(dec_dest.join("code/app.xml")).unwrap()),
            LIVE_APP_XML_SHA256
        );
        assert_eq!(
            sha256_hex(&fs::read(dec_dest.join("code/cos.xml")).unwrap()),
            LIVE_COS_XML_SHA256
        );
        assert_eq!(
            sha256_hex(&fs::read(dec_dest.join("meta/meta.xml")).unwrap()),
            LIVE_META_XML_SHA256
        );
        let dec_rec = dec_events.lock().unwrap().clone();
        assert!(dec_rec.iter().all(|p| p.phase != "done" && p.percent <= 99.0));
        for pair in dec_rec.windows(2) {
            assert!(pair[1].percent >= pair[0].percent);
        }
        assert!(
            dec_rec.iter().any(|p| p.phase == "copying"
                && p.percent >= 60.0
                && p.percent <= 97.0
                && p.bytes_total > 0),
            "decrypt_from_archive must emit copying byte progress in 60.0..=97.0"
        );
        assert!(
            dec_rec
                .iter()
                .any(|p| p.phase == "verifying" && (p.percent - 97.5).abs() < 0.01),
            "decrypt_from_archive must transition to verifying at 97.5%"
        );
        let last_dec = dec_rec.last().unwrap();
        assert_eq!(last_dec.phase, "verifying");
        assert!((last_dec.percent - 99.0).abs() < 0.01);
        let first_dec_verify_idx = dec_rec.iter().position(|p| p.phase == "verifying").unwrap();
        assert!(
            dec_rec[first_dec_verify_idx..]
                .iter()
                .all(|p| p.phase == "verifying"),
            "decrypt phase regressed after entering verifying"
        );

        // 3. Cancellation leaves existing dest untouched and cleans staging
        let cancelled = Arc::new(AtomicBool::new(true));
        let noop = |_: crate::byoa::BuildProgress| {};
        let cancel_ctx = BuildContext {
            work_dir: work.path(),
            destination_path: &wup_dest,
            extra_sources: &[],
            extra_paths: &[],
            patch_pack_override: None,
            user_keys: &keys,
            allow_zero_common_key: false,
            cancel: Arc::clone(&cancelled),
            progress: &noop,
        };
        let cancel_prog = MonotonicProgress::new(&cancel_ctx);
        assert!(extract_wup_from_archive(&synth_zip, &wup_dest, "v1.4.4", &cancel_ctx, &cancel_prog).is_err());
        assert!(wup_dest.join("title.tmd").is_file());

        // 4. Rollback test: swap_path_atomically restores existing dest if src rename fails
        let missing_src = work.path().join("nonexistent_stage");
        assert!(swap_path_atomically(&missing_src, &wup_dest, None).is_err());
        assert!(wup_dest.join("title.tmd").is_file());

        // 5. Security rejections in WUP ZIP: symlink, case-insensitive duplicate, missing required files
        let bad_symlink_zip = tmp.path().join("bad_symlink.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&bad_symlink_zip).unwrap());
            let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o120777);
            zw.start_file("WUP/title.tmd", opts).unwrap();
            zw.write_all(b"/etc/passwd").unwrap();
            zw.finish().unwrap();
        }
        let ok_ctx = BuildContext {
            work_dir: work.path(),
            destination_path: &work.path().join("bad_out"),
            extra_sources: &[],
            extra_paths: &[],
            patch_pack_override: None,
            user_keys: &keys,
            allow_zero_common_key: false,
            cancel: Arc::new(AtomicBool::new(false)),
            progress: &noop,
        };
        let ok_prog = MonotonicProgress::new(&ok_ctx);
        assert!(extract_wup_from_archive(&bad_symlink_zip, ok_ctx.destination_path, "v1.4.4", &ok_ctx, &ok_prog).is_err());

        let bad_dup_zip = tmp.path().join("bad_dup.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&bad_dup_zip).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for name in [
                "WUP/title.tmd",
                "WUP/title.tik",
                "WUP/title.cert",
                "WUP/00000000.app",
                "WUP/00000001.app",
                "WUP/00000001.APP",
            ] {
                zw.start_file(name, opts).unwrap();
                zw.write_all(b"x").unwrap();
            }
            zw.finish().unwrap();
        }
        assert!(extract_wup_from_archive(&bad_dup_zip, ok_ctx.destination_path, "v1.4.4", &ok_ctx, &ok_prog).is_err());

        let bad_missing_zip = tmp.path().join("bad_missing.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&bad_missing_zip).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for name in ["WUP/title.tmd", "WUP/title.tik"] {
                zw.start_file(name, opts).unwrap();
                zw.write_all(b"x").unwrap();
            }
            zw.finish().unwrap();
        }
        assert!(extract_wup_from_archive(&bad_missing_zip, ok_ctx.destination_path, "v1.4.4", &ok_ctx, &ok_prog).is_err());
    }

    #[test]
    fn pe_mvid_bundle_version_and_inno_hardening_edge_cases() {
        // 1. PE MVID with non-4-byte-aligned `meta_off` (0x252) + preceding `#~` stream
        let mvid_raw: [u8; 16] = [
            0x05, 0xA1, 0xAF, 0x90, 0x11, 0x75, 0x87, 0x4B, 0xAB, 0x5F, 0xCA, 0xED, 0x38, 0xCC,
            0x34, 0x35,
        ];
        let unaligned_dll = build_synthetic_cli_dll_at(mvid_raw, 0x252, true);
        assert_eq!(
            extract_pe_cli_mvid(&unaligned_dll).unwrap(),
            V122_ASSEMBLY_CSHARP_MVID
        );

        // 2. PE MVID rejects RVA falling into vsize tail beyond rsize
        let mut rsize_dll = build_synthetic_cli_dll(mvid_raw);
        let sec = 0x80 + 24 + 224;
        // vsize = 0x300, rsize = 0x20 (so meta_rva 0x2050 is past rsize!)
        rsize_dll[sec + 8..sec + 12].copy_from_slice(&0x300u32.to_le_bytes());
        rsize_dll[sec + 16..sec + 20].copy_from_slice(&0x20u32.to_le_bytes());
        assert!(extract_pe_cli_mvid(&rsize_dll).is_err());

        // 3. PE MVID rejects huge num_sections without OOM/panic
        let mut huge_sec = build_synthetic_cli_dll(mvid_raw);
        huge_sec[0x80 + 6..0x80 + 8].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(extract_pe_cli_mvid(&huge_sec).is_err());

        // 4. `extract_slime_bundle_version` respects big_endian, requires 3-part X.Y.Z, and has no off-by-one at EOF
        let be_ggm = build_synthetic_ggm_ex("5.6.5p4", 17, "1.2.2", true, 26);
        let be_hdr = parse_unity_serialized_header(&be_ggm).unwrap();
        assert!(be_hdr.big_endian);
        assert_eq!(be_hdr.detected_bundle_version.as_deref(), Some("1.2.2"));

        assert!(!looks_like_game_semver("1.0"));
        assert!(looks_like_game_semver("1.4.4"));
        let mut exact_eof = Vec::new();
        exact_eof.extend_from_slice(&5u32.to_le_bytes());
        exact_eof.extend_from_slice(b"1.2.2");
        assert_eq!(
            extract_slime_bundle_version(&exact_eof, "2017.1.3f1", false).as_deref(),
            Some("1.2.2")
        );

        // 5. `read_inno_compressed_block` rejects > 64 MiB declared block size cleanly without OOM
        let tmp = tempfile::tempdir().unwrap();
        let bad_inno_blk = tmp.path().join("bad_block.bin");
        let mut hdr = [0u8; 9];
        let huge_sz: u32 = 100 * 1024 * 1024;
        hdr[4..8].copy_from_slice(&huge_sz.to_le_bytes());
        hdr[8] = 1;
        let crc = crc32fast::hash(&hdr[4..9]);
        hdr[0..4].copy_from_slice(&crc.to_le_bytes());
        fs::write(&bad_inno_blk, hdr).unwrap();
        let mut f = File::open(&bad_inno_blk).unwrap();
        let err = read_inno_compressed_block(&mut f).unwrap_err().to_string();
        assert!(err.contains("64 MiB"));

        // 6. `parse_gog_before_install_index` sorts out-of-order multi-chunk parts by part index
        let mut block0 = Vec::new();
        let append_entry = |buf: &mut Vec<u8>, s: &str, loc_idx: i32| {
            let u16_bytes = encode_utf16le_ascii(s);
            buf.extend_from_slice(&(u16_bytes.len() as u32).to_le_bytes());
            buf.extend_from_slice(&u16_bytes);
            buf.extend_from_slice(&[0u8; 20]); // MinVersion + OnlyBelowVersion
            buf.extend_from_slice(&loc_idx.to_le_bytes());
        };
        append_entry(&mut block0, "before_install('aaa', 'SlimeRancher_Data\\big.assets', 2)", 20);
        append_entry(&mut block0, "before_install('bbb', 'SlimeRancher_Data\\big.assets', 0)", 10);
        append_entry(&mut block0, "before_install('ccc', 'SlimeRancher_Data\\big.assets', 1)", 15);
        let idx_map = parse_gog_before_install_index(&block0, 30);
        let (_, locs) = idx_map.get("slimerancher_data/big.assets").unwrap();
        assert_eq!(locs, &vec![10, 15, 20]);
    }

    #[test]
    fn real_local_gog_exe_inspection_and_mvid_verification() {
        let Ok(gog_env) = std::env::var("PARHELIO_SLIME_GOG_EXE") else {
            return;
        };
        let gog_exe = Path::new(&gog_env);
        if !gog_exe.is_file() {
            return;
        }
        let src = open_virtual_source(gog_exe, &OpenOptions::default()).unwrap();
        assert_eq!(src.kind(), InputKind::InnoSetupExe);

        let builder = SlimeRancherBuilder::new();
        let keys = UserKeys::default();
        let ctx = InspectContext {
            extra_sources: &[],
            extra_paths: &[],
            user_keys: &keys,
            output_format: None,
        };
        let insp = builder
            .inspect(src, &ctx)
            .unwrap()
            .expect("GOG installer must be recognized");
        assert_eq!(insp.matched_game_id.as_deref(), Some("slime-rancher"));
        assert_eq!(insp.status, InspectionStatus::Ready);
        assert!(insp.compatible);
        assert!(insp.build_available);
        assert_eq!(insp.detected_version.as_deref(), Some("v1.4.3 (GOG)"));
        assert_eq!(insp.extra_details["gogGameId"].as_str(), Some(V143_GOG_GAME_ID));
        assert_eq!(
            insp.extra_details["unityHeader"]["unityVersion"].as_str(),
            Some(V143_UNITY_VERSION)
        );
        assert_eq!(
            insp.extra_details["unityHeader"]["formatVersion"].as_u64(),
            Some(21)
        );
        assert_eq!(
            insp.extra_details["unityHeader"]["detectedBundleVersion"].as_str(),
            Some("1.4.3")
        );
        assert_eq!(
            insp.extra_details["assemblyCSharpMvid"].as_str(),
            Some(V143_ASSEMBLY_CSHARP_MVID)
        );
        assert_eq!(
            insp.verified_sha256.as_deref(),
            Some("89da29f875f17291cba47c90dbeaad52f1d7521a562e29cef0f063419f1006d4")
        );
    }

    #[test]
    fn real_local_rpx_patch_parity_check() {
        let Ok(donor_env) = std::env::var("PARHELIO_SLIME_RPX") else {
            return;
        };
        let donor_rpx = Path::new(&donor_env);
        if !donor_rpx.is_file() {
            return;
        }
        let donor_bytes = fs::read(donor_rpx).unwrap();
        let donor_rep = inspect_wiiu_unity_rpx(&donor_bytes).unwrap();
        assert!(
            donor_rep
                .detected_unity_version
                .as_deref()
                .is_some_and(|v| v.starts_with("5.6.5p4")),
            "unexpected unity version: {:?}",
            donor_rep.detected_unity_version
        );
        assert_eq!(donor_rep.ax_drc_patch_state, "unpatched_stock");
        assert_eq!(donor_rep.drc_buffer_enabled, Some(true));
        assert!(donor_rep.crcs_valid);

        let patched_bytes = patch_wiiu_unity_rpx_ax_drc(&donor_bytes).unwrap();
        let patched_rep = inspect_wiiu_unity_rpx(&patched_bytes).unwrap();
        assert_eq!(patched_rep.ax_drc_patch_state, "patched_ax_drc_tv_and_gamepad");
        assert_eq!(patched_rep.drc_buffer_enabled, Some(true));
        assert!(patched_rep.crcs_valid);

        if let Ok(staged_env) = std::env::var("PARHELIO_SLIME_STAGED_RPX") {
            let staged_rpx = Path::new(&staged_env);
            if staged_rpx.is_file() {
                let staged_bytes = fs::read(staged_rpx).unwrap();
                let (_, p_shdrs) = parse_rpx_shdrs(&patched_bytes).unwrap();
                let (_, s_shdrs) = parse_rpx_shdrs(&staged_bytes).unwrap();
                assert_eq!(p_shdrs.len(), s_shdrs.len());
                for i in 0..p_shdrs.len() {
                    let (psh, ssh) = (p_shdrs[i], s_shdrs[i]);
                    assert_eq!(psh[1], ssh[1], "section {i} type mismatch");
                    assert_eq!(psh[3], ssh[3], "section {i} addr mismatch");
                    if psh[1] != SHT_NOBITS && psh[4] != 0 && psh[5] != 0 {
                        let p_sec = decompress_rpx_section(
                            psh[2],
                            rpx_section_slice(&patched_bytes, &psh).unwrap(),
                        )
                        .unwrap();
                        let s_sec = decompress_rpx_section(
                            ssh[2],
                            rpx_section_slice(&staged_bytes, &ssh).unwrap(),
                        )
                        .unwrap();
                        assert_eq!(p_sec, s_sec, "Decompressed section {i} bytes differ!");
                    }
                }
            }
        }
    }

    #[test]
    fn build_rejects_wuhb_and_accepts_any_version_for_wup_and_decrypted() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("SlimeRancher_Data");
        let mgd_dir = data_dir.join("Managed");
        fs::create_dir_all(&mgd_dir).unwrap();
        fs::write(data_dir.join("app.info"), b"Monomi Park\nSlime Rancher").unwrap();
        fs::write(
            data_dir.join("globalgamemanagers"),
            build_synthetic_ggm("2019.4.29f1", 21, "1.4.4"),
        )
        .unwrap();
        fs::write(
            mgd_dir.join("Assembly-CSharp.dll"),
            build_synthetic_cli_dll([0x33u8; 16]),
        )
        .unwrap();

        let builder = SlimeRancherBuilder::new();
        let src = open_virtual_source(tmp.path(), &OpenOptions::default()).unwrap();
        let work = tempfile::tempdir().unwrap();
        let dest = work.path().join("SlimeRancher_WiiU");
        let keys = UserKeys::default();
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_p: crate::byoa::BuildProgress| {};
        let ctx = BuildContext {
            work_dir: work.path(),
            destination_path: &dest,
            extra_sources: &[],
            extra_paths: &[],
            patch_pack_override: None,
            user_keys: &keys,
            allow_zero_common_key: false,
            cancel: Arc::clone(&cancel),
            progress: &noop,
        };

        let wuhb_err = builder
            .build(Arc::clone(&src), OutputFormat::Wuhb, &ctx)
            .unwrap_err()
            .to_string();
        assert!(wuhb_err.contains(".wuhb"));

        // If local reference WUP zip is present, run full end-to-end WUP + Decrypted build verification!
        let local_wup_zip = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../downloads/staged-zips/SlimeRancher_WiiU_NoLog-WUP.zip");
        if local_wup_zip.is_file() {
            let wup_ctx = BuildContext {
                work_dir: work.path(),
                destination_path: &dest,
                extra_sources: &[],
                extra_paths: &[],
                patch_pack_override: Some(&local_wup_zip),
                user_keys: &keys,
                allow_zero_common_key: false,
                cancel: Arc::clone(&cancel),
                progress: &noop,
            };
            let wup_art = builder
                .build(Arc::clone(&src), OutputFormat::Wup, &wup_ctx)
                .expect("WUP build from v1.4.4 copy must succeed");
            assert_eq!(wup_art.files_written, 30);
            assert!(dest.join("title.tmd").is_file());
            assert!(dest.join("title.tik").is_file());
            assert!(dest.join("title.cert").is_file());

            let dec_dest = work.path().join("SlimeRancher_WiiU_Dec");
            let dec_ctx = BuildContext {
                work_dir: work.path(),
                destination_path: &dec_dest,
                extra_sources: &[],
                extra_paths: &[],
                patch_pack_override: Some(&local_wup_zip),
                user_keys: &keys,
                allow_zero_common_key: false,
                cancel,
                progress: &noop,
            };
            let dec_art = builder
                .build(src, OutputFormat::Decrypted, &dec_ctx)
                .expect("Decrypted build from v1.4.4 copy must succeed");
            assert_eq!(dec_art.files_written, 57);
            assert!(dec_dest.join("code/Unity-master.rpx").is_file());
            assert!(dec_dest.join("code/slime_wiiu.rpl").is_file());
            assert!(dec_dest.join("content/Data/level3").is_file());
            assert!(dec_dest.join("meta/meta.xml").is_file());
            assert_eq!(
                fs::read(dec_dest.join("content/Data/app.info")).unwrap(),
                CANONICAL_SLIME_APP_INFO
            );
        }
    }

    #[test]
    fn sd_readback_verifier_catches_flipped_byte_and_size_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        let file_path = tmp.path().join("00000001.app");
        let mut payload: Vec<u8> = (0..131_072usize)
            .map(|i| ((i.wrapping_mul(37) ^ (i >> 4)) & 0xFF) as u8)
            .collect();
        fs::write(&file_path, &payload).unwrap();

        let digest = WrittenFileDigest {
            path: file_path.clone(),
            rel_label: "00000001.app".to_string(),
            expected_len: payload.len() as u64,
            expected_sha256: Sha256::digest(&payload).into(),
        };
        let cancel = AtomicBool::new(false);

        // 1. Clean read-back passes
        verify_written_files_uncached(
            std::slice::from_ref(&digest),
            payload.len() as u64,
            &cancel,
            |_, _, _| {},
        )
        .expect("Clean SD read-back must succeed");

        // 2. Flip a single bit on disk -> must fail closed with SHA-256 mismatch
        payload[65_537] ^= 0x01;
        fs::write(&file_path, &payload).unwrap();
        let sha_err = verify_written_files_uncached(
            std::slice::from_ref(&digest),
            payload.len() as u64,
            &cancel,
            |_, _, _| {},
        )
        .expect_err("Flipped byte must fail SD read-back verification");
        assert!(
            format!("{sha_err:#}").contains("SHA-256 mismatch"),
            "expected SHA-256 mismatch error, got: {sha_err:#}"
        );

        // 3. Truncate by 1 byte -> must fail closed with size mismatch
        payload.pop();
        fs::write(&file_path, &payload).unwrap();
        let len_err = verify_written_files_uncached(
            std::slice::from_ref(&digest),
            digest.expected_len,
            &cancel,
            |_, _, _| {},
        )
        .expect_err("Truncated file must fail SD read-back verification");
        assert!(
            format!("{len_err:#}").contains("size mismatch"),
            "expected size mismatch error, got: {len_err:#}"
        );

        // 4. Pre-cancelled flag aborts cleanly
        let cancelled = AtomicBool::new(true);
        let cancel_err = verify_written_files_uncached(
            std::slice::from_ref(&digest),
            digest.expected_len,
            &cancelled,
            |_, _, _| {},
        )
        .expect_err("Cancelled read-back must return Err");
        assert!(format!("{cancel_err:#}").contains("cancelled"));
    }
}
