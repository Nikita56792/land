//! Buckshot Roulette Wii U BYOA Builder (Flagship #3).
//!
//! 100% Pure-Rust, 100% Tauri-independent, cross-compilable across macOS arm64,
//! Windows x64 GNU, and Linux x64 — ZERO external Python / Godot / ffmpeg / devkitPro
//! binaries required on the user's PC!
//!
//! Supported user inputs (auto-detected via `VirtualSource`):
//! - Standalone Godot 4 `.pck` (`GDPC` format v1, v2, v3, v4)
//! - Windows `.exe` or Linux ELF with appended embedded Godot 4 PCK
//! - macOS `.app` bundle (`Contents/Resources/*.pck`)
//! - Steam / itch.io install folder (containing `.pck`, `.exe`, or `.app`)
//! - `.zip` archive containing any of the above
//! - Extracted Godot 4 project directory (`project.godot` + `audio/`, `textures/`, `fonts/`, `localization/`, `models/`, `scenes/`, `multiplayer/`)
//!
//! Pure-Rust Asset Converters (exact Wii U `cafe-gd-runtime` binary formats):
//! - Godot 4 `RSRC` / `RSCC` (Zstd / Zlib / FastLZ) binary resource decoder
//! - Godot 4 `GST2` (`.ctex`) texture extractor (zero-loss DXT1/DXT5 passthrough + WebP/PNG decode)
//! - Godot 4 `OggPacketSequence` (`.oggvorbisstr`) -> Ogg Vorbis stream reconstructor
//! - Godot 4 `AudioStreamWAV` (`.sample`) & `FontFile` (`.fontdata`) & `OptimizedTranslation` (+ SMAZ)
//! - `GXT1` v1 linear BC1 / BC3 / RGBA8 texture encoder + box-filter mipmap generator
//! - Microsoft 4-bit IMA-ADPCM WAV (`0x0011`, `blockAlign=1024`, `fact` chunk) encoder + `bootSound.btsnd`
//! - `OBR8` + `.fontatlas` v1 font atlas rasterizer (`fontdue`, SHA-256 glyph dedup, POT shelf packing) + `ui/font.bmp`
//! - `BRLOC1` little-endian localization exporter (CSV & `OptimizedTranslation`) + clean Wii U `VIBRATION` overlay
//! - `.mesh` (BE 36B vertex), `SKN1` (`.skin` BE), `OBL1` (`.blayout` BE), `OBA1` (`.bautoplay` BE) encoders
//! - `OBPK v2` BE asset pack writer & reader with raw LZ4 blocks + mandatory round-trip verification + 8-bucket locality sorting
//! - Uncompressed TGA 2.0 (`TRUEVISION-XFILE.\0`) + clean-room `app.xml` / `cos.xml` / `meta.xml`

use crate::byoa::inputs::{
    normalize_rel_path, open_virtual_source, InputKind, OpenOptions, VirtualEntry, VirtualSource,
};
use crate::byoa::patch::{
    resolve_or_fetch_patch_pack, sha256_hex, PatchPack, PatchPackRef,
};
use crate::byoa::wuhb::{pack_wuhb, EntryPayload, WuhbBundleSpec, WuhbEntry, WuhbMeta};
use crate::byoa::wup_pack::{
    pack_wup_dir, write_decrypted_title, WupEntry, WupPackOptions, WupTitleMetadata,
};
use crate::byoa::{
    BuildContext, BuiltArtifact, ByoaBuilder, ByoaGameInfo, InputInspection, InspectContext,
    InspectionStatus, OutputFormat,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use flate2::read::ZlibDecoder;
use fontdue::{Font, FontSettings};
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};
use rayon::prelude::*;
use ruzstd::StreamingDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

// ============================================================================
// Constants & Clean-Room Metadata
// ============================================================================

pub const BUCKSHOT_GAME_ID: &str = "buckshot-roulette";
pub const BUCKSHOT_TITLE_ID_HEX: &str = "000500001337B001";
pub const BUCKSHOT_TITLE_ID: u64 = 0x0005_0000_1337_B001;
pub const BUCKSHOT_TITLE_VERSION: u16 = 55;
pub const BUCKSHOT_PRODUCT_CODE: &str = "WUP-P-OBR0";
pub const BUCKSHOT_CLEAN_PPACK_NAME: &str = "byoa/buckshot-wiiu-clean-v55.ppack";
pub const BUCKSHOT_CLEAN_PPACK_SHA256: &str =
    "74b610a9b574dd05778d804f7d55a03294cdacb7d845ded12728bbc72838552c";
pub const BUCKSHOT_CLEAN_PPACK_SIZE: u64 = 43_752;

const OBPK_MAGIC: &[u8; 4] = b"OBPK";
const OBPK_VERSION: u32 = 2;
const OBPK_ALIGN: usize = 4;
const OBPK_FLAG_LZ4: u32 = 1;
const OBPK_MAX_PACK_BYTES: usize = 0x7FFF_0000;
const OBPK_MAX_LZ4_RAW: usize = 128 * 1024 * 1024;

const GXT1_MAGIC: &[u8; 4] = b"GXT1";
const OBR8_MAGIC: &[u8; 4] = b"OBR8";
const SKN1_MAGIC: &[u8; 4] = b"SKN1";
const BRLOC1_MAGIC: &[u8; 6] = b"BRLOC1";

const IMA_BLOCK_ALIGN: u16 = 1024;
const WAV_FMT_PCM: u16 = 0x0001;
const WAV_FMT_IMA_ADPCM: u16 = 0x0011;

/// Exact legal blockers transparently surfaced until a clean-room GDScript-VM RPX
/// and clean-room post/sky/VHS shaders replace the transpiled upstream Build 127 files.
pub fn buckshot_legal_blockers() -> Vec<String> {
    vec![
        "RPX Legal Wall: Build 127 openbr_wiiu.rpx (4.15 MB) compiles 196 auto-transpiled C++ files (70.6% of .text+.rodata) mechanically generated from Mike Klubnika's .gd scripts, plus an embedded DOTMATRI.TTF bitmap font. Parhelio does NOT host tainted RPX binaries; provide a locally compiled .rpx via extra inputs, or wait for the clean-room GDScript-VM runtime RPX.".to_string(),
        "Derived Shaders: 22 of 28 GX2 .gsh shaders are 100% clean-room and bundled in buckshot-wiiu-clean-v55.ppack; 6 post/sky/VHS shaders derived from PC .gdshader files are excluded pending clean-room GLSL rewrites.".to_string(),
    ]
}

/// Clean-room Wii U `code/app.xml` (zero third-party donor strings).
pub fn synthesize_clean_app_xml() -> Vec<u8> {
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
            "<app type=\"complex\" access=\"777\">\n",
            "  <version type=\"unsignedInt\" length=\"4\">16</version>\n",
            "  <os_version type=\"hexBinary\" length=\"8\">000500101000400A</os_version>\n",
            "  <title_id type=\"hexBinary\" length=\"8\">{tid}</title_id>\n",
            "  <title_version type=\"hexBinary\" length=\"2\">{ver:04X}</title_version>\n",
            "  <sdk_version type=\"unsignedInt\" length=\"4\">21213</sdk_version>\n",
            "  <app_type type=\"hexBinary\" length=\"4\">80000000</app_type>\n",
            "  <group_id type=\"hexBinary\" length=\"4\">00001337</group_id>\n",
            "  <os_mask type=\"hexBinary\" length=\"32\">{zeros}</os_mask>\n",
            "  <common_id type=\"hexBinary\" length=\"8\">0000000000000000</common_id>\n",
            "</app>\n"
        ),
        tid = BUCKSHOT_TITLE_ID_HEX,
        ver = BUCKSHOT_TITLE_VERSION,
        zeros = "0".repeat(64)
    )
    .into_bytes()
}

/// Clean-room Wii U `code/cos.xml`.
pub fn synthesize_clean_cos_xml() -> Vec<u8> {
    concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<app type=\"complex\" access=\"777\">\n",
        "  <version type=\"unsignedInt\" length=\"4\">19</version>\n",
        "  <cmdFlags type=\"unsignedInt\" length=\"4\">0</cmdFlags>\n",
        "  <argstr type=\"string\" length=\"4096\">game.rpx</argstr>\n",
        "  <avail_size type=\"hexBinary\" length=\"4\">00000000</avail_size>\n",
        "  <codegen_size type=\"hexBinary\" length=\"4\">00000000</codegen_size>\n",
        "  <codegen_core type=\"hexBinary\" length=\"4\">00000001</codegen_core>\n",
        "  <max_size type=\"hexBinary\" length=\"4\">40000000</max_size>\n",
        "  <max_codesize type=\"hexBinary\" length=\"4\">0E000000</max_codesize>\n",
        "  <default_stack0_size type=\"hexBinary\" length=\"4\">00000000</default_stack0_size>\n",
        "  <default_stack1_size type=\"hexBinary\" length=\"4\">00000000</default_stack1_size>\n",
        "  <default_stack2_size type=\"hexBinary\" length=\"4\">00000000</default_stack2_size>\n",
        "  <default_redzone0_size type=\"hexBinary\" length=\"4\">00000000</default_redzone0_size>\n",
        "  <default_redzone1_size type=\"hexBinary\" length=\"4\">00000000</default_redzone1_size>\n",
        "  <default_redzone2_size type=\"hexBinary\" length=\"4\">00000000</default_redzone2_size>\n",
        "  <exception_stack0_size type=\"hexBinary\" length=\"4\">00001000</exception_stack0_size>\n",
        "  <exception_stack1_size type=\"hexBinary\" length=\"4\">00001000</exception_stack1_size>\n",
        "  <exception_stack2_size type=\"hexBinary\" length=\"4\">00001000</exception_stack2_size>\n",
        "  <permissions type=\"complex\" length=\"19\">\n",
        "    <p0 type=\"complex\"><group type=\"hexBinary\" length=\"4\">00000400</group><mask type=\"hexBinary\" length=\"8\">FFFFFFFFFFFFFFFF</mask></p0>\n",
        "    <p1 type=\"complex\"><group type=\"hexBinary\" length=\"4\">00001000</group><mask type=\"hexBinary\" length=\"8\">0000000000000001</mask></p1>\n",
        "  </permissions>\n",
        "</app>\n"
    )
    .as_bytes()
    .to_vec()
}

/// Clean-room Wii U `meta/meta.xml`.
pub fn synthesize_clean_meta_xml() -> Vec<u8> {
    let langs = [
        "ja", "en", "fr", "de", "it", "es", "zhs", "ko", "nl", "pt", "ru", "zht",
    ];
    let mut xml = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
            "<menu type=\"complex\" access=\"777\">\n",
            "  <version type=\"unsignedInt\" length=\"4\">33</version>\n",
            "  <product_code type=\"string\" length=\"32\">{prod}</product_code>\n",
            "  <content_platform type=\"string\" length=\"32\">WUP</content_platform>\n",
            "  <company_code type=\"string\" length=\"8\">0001</company_code>\n",
            "  <mastering_date type=\"string\" length=\"32\"/>\n",
            "  <logo_type type=\"unsignedInt\" length=\"4\">0</logo_type>\n",
            "  <app_launch_type type=\"hexBinary\" length=\"4\">00000000</app_launch_type>\n",
            "  <invisible_flag type=\"hexBinary\" length=\"4\">00000000</invisible_flag>\n",
            "  <no_managed_flag type=\"hexBinary\" length=\"4\">00000000</no_managed_flag>\n",
            "  <no_event_log type=\"hexBinary\" length=\"4\">00000002</no_event_log>\n",
            "  <no_icon_database type=\"hexBinary\" length=\"4\">00000000</no_icon_database>\n",
            "  <launching_flag type=\"hexBinary\" length=\"4\">00000004</launching_flag>\n",
            "  <install_flag type=\"hexBinary\" length=\"4\">00000000</install_flag>\n",
            "  <closing_msg type=\"unsignedInt\" length=\"4\">0</closing_msg>\n",
            "  <title_version type=\"unsignedInt\" length=\"4\">{ver}</title_version>\n",
            "  <title_id type=\"hexBinary\" length=\"8\">{tid}</title_id>\n",
            "  <group_id type=\"hexBinary\" length=\"4\">00001337</group_id>\n",
            "  <boss_id type=\"hexBinary\" length=\"8\">0000000000000000</boss_id>\n",
            "  <os_version type=\"hexBinary\" length=\"8\">000500101000400A</os_version>\n",
            "  <app_size type=\"hexBinary\" length=\"8\">0000000000000000</app_size>\n",
            "  <common_save_size type=\"hexBinary\" length=\"8\">0000000000800000</common_save_size>\n",
            "  <account_save_size type=\"hexBinary\" length=\"8\">0000000000800000</account_save_size>\n",
            "  <common_boss_size type=\"hexBinary\" length=\"8\">0000000000000000</common_boss_size>\n",
            "  <account_boss_size type=\"hexBinary\" length=\"8\">0000000000000000</account_boss_size>\n",
            "  <save_no_rollback type=\"unsignedInt\" length=\"4\">0</save_no_rollback>\n",
            "  <join_game_id type=\"hexBinary\" length=\"4\">00000000</join_game_id>\n",
            "  <join_game_mode_mask type=\"hexBinary\" length=\"8\">0000000000000000</join_game_mode_mask>\n",
            "  <bg_daemon_enable type=\"unsignedInt\" length=\"4\">0</bg_daemon_enable>\n",
            "  <olv_accesskey type=\"unsignedInt\" length=\"4\">0</olv_accesskey>\n",
            "  <wood_tin type=\"unsignedInt\" length=\"4\">0</wood_tin>\n",
            "  <e_manual type=\"unsignedInt\" length=\"4\">0</e_manual>\n",
            "  <e_manual_version type=\"unsignedInt\" length=\"4\">0</e_manual_version>\n",
            "  <region type=\"hexBinary\" length=\"4\">000000FF</region>\n",
            "  <drc_use type=\"unsignedInt\" length=\"4\">1</drc_use>\n",
            "  <network_use type=\"unsignedInt\" length=\"4\">0</network_use>\n",
            "  <online_account_use type=\"unsignedInt\" length=\"4\">0</online_account_use>\n",
            "  <direct_boot type=\"unsignedInt\" length=\"4\">0</direct_boot>\n",
            "  <reserved_flag0 type=\"hexBinary\" length=\"4\">00010001</reserved_flag0>\n",
            "  <ext_dev_nunchaku type=\"unsignedInt\" length=\"4\">1</ext_dev_nunchaku>\n",
            "  <ext_dev_classic type=\"unsignedInt\" length=\"4\">1</ext_dev_classic>\n",
            "  <ext_dev_urcc type=\"unsignedInt\" length=\"4\">1</ext_dev_urcc>\n",
            "  <ext_dev_board type=\"unsignedInt\" length=\"4\">0</ext_dev_board>\n",
            "  <ext_dev_usb_keyboard type=\"unsignedInt\" length=\"4\">0</ext_dev_usb_keyboard>\n",
            "  <ext_dev_etc type=\"unsignedInt\" length=\"4\">0</ext_dev_etc>\n",
            "  <ext_dev_etc_name type=\"string\" length=\"512\"/>\n",
            "  <add_on_unique_id0 type=\"hexBinary\" length=\"4\">00000000</add_on_unique_id0>\n"
        ),
        prod = BUCKSHOT_PRODUCT_CODE,
        ver = BUCKSHOT_TITLE_VERSION,
        tid = BUCKSHOT_TITLE_ID_HEX
    );
    for lang in langs {
        xml.push_str(&format!(
            "  <longname_{lang} type=\"string\" length=\"512\">Buckshot Roulette</longname_{lang}>\n"
        ));
        xml.push_str(&format!(
            "  <shortname_{lang} type=\"string\" length=\"512\">Buckshot Roulette</shortname_{lang}>\n"
        ));
        xml.push_str(&format!(
            "  <publisher_{lang} type=\"string\" length=\"256\">Parhelio Homebrew</publisher_{lang}>\n"
        ));
    }
    xml.push_str("</menu>\n");
    xml.into_bytes()
}

/// Declarative Wii U override row appended to all 17 locales if missing.
pub fn wiiu_vibration_translations() -> BTreeMap<&'static str, &'static str> {
    BTreeMap::from([
        ("BR", "VIBRAÇÃO"),
        ("DE", "VIBRATION"),
        ("EE", "VIBRATSIOON"),
        ("EN", "VIBRATION"),
        ("ES LATAM", "VIBRACIÓN"),
        ("ES", "VIBRACIÓN"),
        ("FR", "VIBRATION"),
        ("IT", "VIBRAZIONE"),
        ("JA", "バイブレーション"),
        ("KO", "진동"),
        ("PL", "WIBRACJE"),
        ("PT", "VIBRAÇÃO"),
        ("RU", "ВИБРАЦИЯ"),
        ("TR", "TİTREŞİM"),
        ("UA", "ВІБРАЦІЯ"),
        ("ZHS", "VIBRATION"),
        ("ZHT", "VIBRATION"),
    ])
}

// ============================================================================
// Section 1: Universal Buckshot Source Resolver (PCK / EXE / APP / ZIP / Dir)
// ============================================================================

/// Supports reading a Godot 4 PCK directly from raw bytes (e.g. a `.pck` or `.exe`
/// located inside a `.zip` archive) with full support for format v1, v2, v3, and v4.
pub struct MemoryGodotPckSource {
    root: PathBuf,
    raw: Arc<Vec<u8>>,
    entries: Vec<(String, u64, u64)>,
    index: HashMap<String, usize>,
}

impl MemoryGodotPckSource {
    pub fn from_bytes(root: PathBuf, raw: Vec<u8>) -> Result<Self> {
        ensure!(raw.len() >= 12, "Godot PCK buffer too small");
        let pck_start: u64 = if &raw[0..4] == b"GDPC" {
            0
        } else {
            let tail_off = raw.len() - 12;
            ensure!(
                &raw[tail_off + 8..tail_off + 12] == b"GDPC",
                "Not a Godot PCK or embedded-PCK executable"
            );
            let pck_size = u64::from_le_bytes(raw[tail_off..tail_off + 8].try_into()?);
            (raw.len() as u64)
                .checked_sub(pck_size + 12)
                .context("Invalid embedded PCK footer size")?
        };

        let mut pos = pck_start as usize;
        ensure!(pos + 20 <= raw.len(), "Truncated GDPC header");
        ensure!(&raw[pos..pos + 4] == b"GDPC", "Invalid GDPC magic");
        let format_ver = u32::from_le_bytes(raw[pos + 4..pos + 8].try_into()?);
        pos += 20; // magic + ver + maj + min + patch

        let (flags, file_base, dir_offset) = if format_ver >= 3 {
            ensure!(pos + 20 <= raw.len(), "Truncated GDPC v3/v4 header");
            let flags = u32::from_le_bytes(raw[pos..pos + 4].try_into()?);
            let file_base = u64::from_le_bytes(raw[pos + 4..pos + 12].try_into()?);
            let dir_off = u64::from_le_bytes(raw[pos + 12..pos + 20].try_into()?);
            pos += 20;
            (flags, file_base, Some(dir_off))
        } else if format_ver == 2 {
            ensure!(pos + 12 <= raw.len(), "Truncated GDPC v2 header");
            let flags = u32::from_le_bytes(raw[pos..pos + 4].try_into()?);
            let file_base = u64::from_le_bytes(raw[pos + 4..pos + 12].try_into()?);
            pos += 12;
            (flags, file_base, None)
        } else {
            (0u32, 0u64, None)
        };

        ensure!((flags & 1) == 0, "Encrypted Godot PCK directories are unsupported");
        if let Some(dir_off) = dir_offset {
            pos = (pck_start + dir_off) as usize;
        } else {
            pos += 64; // 16 reserved u32
        }

        ensure!(pos + 4 <= raw.len(), "Truncated GDPC file count");
        let count = u32::from_le_bytes(raw[pos..pos + 4].try_into()?) as usize;
        pos += 4;
        ensure!(count <= 500_000, "Suspicious Godot PCK entry count: {count}");

        let base_add = if format_ver >= 3 || (format_ver >= 2 && (flags & 2) != 0) {
            pck_start + file_base
        } else if format_ver >= 2 {
            file_base
        } else {
            pck_start
        };

        let mut entries = Vec::with_capacity(count);
        let mut index = HashMap::with_capacity(count);
        for _ in 0..count {
            ensure!(pos + 4 <= raw.len(), "Truncated GDPC entry path len");
            let plen = u32::from_le_bytes(raw[pos..pos + 4].try_into()?) as usize;
            pos += 4;
            ensure!(pos + plen + 32 <= raw.len(), "Truncated GDPC entry");
            let mut pbytes = &raw[pos..pos + plen];
            while pbytes.last() == Some(&0) {
                pbytes = &pbytes[..pbytes.len() - 1];
            }
            let s = String::from_utf8_lossy(pbytes);
            let stripped = s.strip_prefix("res://").unwrap_or(&s);
            let norm = normalize_rel_path(stripped)?;
            pos += plen;

            let off = u64::from_le_bytes(raw[pos..pos + 8].try_into()?);
            let sz = u64::from_le_bytes(raw[pos + 8..pos + 16].try_into()?);
            pos += 32; // off + sz + md5
            if format_ver >= 2 {
                pos += 4; // file flags
            }
            let abs = base_add.saturating_add(off);
            let idx = entries.len();
            entries.push((norm.clone(), abs, sz));
            index.insert(norm, idx);
        }

        Ok(Self {
            root,
            raw: Arc::new(raw),
            entries,
            index,
        })
    }
}

impl VirtualSource for MemoryGodotPckSource {
    fn root_path(&self) -> &Path {
        &self.root
    }
    fn kind(&self) -> InputKind {
        InputKind::GodotPck
    }
    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self
            .entries
            .iter()
            .map(|(p, _, s)| VirtualEntry {
                path: p.clone(),
                size: *s,
            })
            .collect())
    }
    fn exists(&self, rel_path: &str) -> bool {
        normalize_rel_path(rel_path)
            .map(|n| self.index.contains_key(&n))
            .unwrap_or(false)
    }
    fn file_size(&self, rel_path: &str) -> Result<u64> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("PCK entry not found: {norm}"))?;
        Ok(self.entries[idx].2)
    }
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("PCK entry not found: {norm}"))?;
        let (_, abs, sz) = &self.entries[idx];
        let start = *abs as usize;
        let end = start + *sz as usize;
        ensure!(end <= self.raw.len(), "PCK entry out of bounds: {norm}");
        Ok(self.raw[start..end].to_vec())
    }
    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        Ok(Box::new(Cursor::new(self.read_file(rel_path)?)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuckshotSourceLayout {
    GodotPck,
    ExtractedProject,
}

pub struct ResolvedBuckshotSource {
    pub source: Arc<dyn VirtualSource>,
    pub layout: BuckshotSourceLayout,
    pub has_multiplayer: bool,
    pub is_openbr_fork: bool,
    pub pck_container_note: Option<String>,
    pub audio_count: usize,
    pub texture_count: usize,
    pub font_count: usize,
    pub translation_count: usize,
    pub scene_count: usize,
}

fn has_godot_pck_magic(src: &dyn VirtualSource, rel: &str) -> bool {
    if let Ok(head) = src.read_range(rel, 0, 4) {
        if head.as_slice() == b"GDPC" {
            return true;
        }
    }
    if let Ok(sz) = src.file_size(rel) {
        if sz >= 12 {
            if let Ok(tail) = src.read_range(rel, sz - 4, 4) {
                if tail.as_slice() == b"GDPC" {
                    return true;
                }
            }
        }
    }
    false
}

/// Resolves ANY user-supplied Buckshot Roulette PC copy (`.pck`, `.exe`, `.app`, Steam/itch dir,
/// `.zip`, or extracted Godot 4 project folder) into a unified Godot virtual filesystem.
pub fn resolve_buckshot_source(
    input: Arc<dyn VirtualSource>,
) -> Result<Option<ResolvedBuckshotSource>> {
    // 1. If input is a directory / .app / .zip wrapping a .pck or embedded-.exe, unwrap it!
    let (active, pck_note) = if input.kind() == InputKind::GodotPck {
        (input, Some("Direct Godot 4 PCK".to_string()))
    } else {
        let entries = input.list_entries()?;
        let pck_candidate = entries.iter().find(|e| {
            let low = e.path.to_ascii_lowercase();
            (low.ends_with(".pck") && e.size > 1_000_000)
                || ((low.ends_with(".exe") || low.contains("buckshot"))
                    && e.size > 20_000_000
                    && !low.ends_with(".wuhb")
                    && !low.ends_with(".zip")
                    && has_godot_pck_magic(input.as_ref(), &e.path))
        });

        if let Some(cand) = pck_candidate {
            if let Some(host) = input.host_path(&cand.path) {
                let opened = open_virtual_source(&host, &OpenOptions::default())?;
                if opened.kind() == InputKind::GodotPck {
                    (
                        opened,
                        Some(format!("Unwrapped Godot 4 PCK from '{}'", cand.path)),
                    )
                } else {
                    (input, None)
                }
            } else {
                // Inside a .zip archive: load candidate into MemoryGodotPckSource
                let bytes = input.read_file(&cand.path)?;
                let mem = MemoryGodotPckSource::from_bytes(
                    input.root_path().join(&cand.path),
                    bytes,
                )?;
                (
                    Arc::new(mem) as Arc<dyn VirtualSource>,
                    Some(format!("Unwrapped Godot 4 PCK from archive '{}'", cand.path)),
                )
            }
        } else {
            (input, None)
        }
    };

    let entries = active.list_entries()?;
    let mut has_project_godot = false;
    let mut has_project_binary = false;
    let mut buckshot_markers = 0usize;
    let mut has_multiplayer = false;
    let mut is_openbr_fork = false;

    let mut audio_count = 0usize;
    let mut texture_count = 0usize;
    let mut font_count = 0usize;
    let mut translation_count = 0usize;
    let mut scene_count = 0usize;

    for e in &entries {
        let low = e.path.to_ascii_lowercase();
        if low == "project.godot" {
            has_project_godot = true;
        } else if low == "project.binary" {
            has_project_binary = true;
        }

        if low.contains("buckshot roulette - localization sheet")
            || low.contains("dealerintelligence")
            || low.contains("shotgunshooting")
            || low.contains("item_handcuffs")
            || low.contains("item_magnifying glass")
            || low.contains("ambience_fluorescent light")
            || low.contains("default_gambling.json")
        {
            buckshot_markers += 1;
        }

        if low.starts_with("multiplayer/") || low.contains("mp_lobby") || low.contains("mp_main") {
            has_multiplayer = true;
        }
        if low.contains("openbr") || low.contains("1503dev") || low.contains("ports/wiiu/") {
            is_openbr_fork = true;
        }

        if low.ends_with(".oggvorbisstr")
            || low.ends_with(".sample")
            || ((low.starts_with("audio/") || low.starts_with("multiplayer/audio/"))
                && (low.ends_with(".ogg") || low.ends_with(".wav") || low.ends_with(".mp3")))
        {
            audio_count += 1;
        } else if low.ends_with(".ctex")
            || ((low.starts_with("textures/")
                || low.starts_with("misc/")
                || low.starts_with("materials/")
                || low.starts_with("models/")
                || low.starts_with("multiplayer/"))
                && (low.ends_with(".png")
                    || low.ends_with(".jpg")
                    || low.ends_with(".jpeg")
                    || low.ends_with(".webp")))
        {
            texture_count += 1;
        } else if low.ends_with(".fontdata")
            || (low.starts_with("fonts/") && (low.ends_with(".ttf") || low.ends_with(".otf")))
        {
            font_count += 1;
        } else if low.ends_with(".translation")
            || (low.contains("localization sheet") && low.ends_with(".csv"))
        {
            translation_count += 1;
        } else if low.ends_with(".scn") || low.ends_with(".tscn") {
            scene_count += 1;
        }
    }

    if !(has_project_godot || has_project_binary) || buckshot_markers < 2 {
        return Ok(None);
    }

    let layout = if active.kind() == InputKind::GodotPck || (has_project_binary && !has_project_godot)
    {
        BuckshotSourceLayout::GodotPck
    } else {
        BuckshotSourceLayout::ExtractedProject
    };

    Ok(Some(ResolvedBuckshotSource {
        source: active,
        layout,
        has_multiplayer,
        is_openbr_fork,
        pck_container_note: pck_note,
        audio_count,
        texture_count,
        font_count,
        translation_count,
        scene_count,
    }))
}

/// Checks if the user supplied a compiled `.rpx` via `extra_paths` or `extra_sources`.
fn find_user_supplied_rpx(
    extra_sources: &[Arc<dyn VirtualSource>],
    extra_paths: &[PathBuf],
) -> Option<(String, EntryPayload)> {
    for path in extra_paths {
        if path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("rpx"))
        {
            if let Ok(payload) = EntryPayload::from_file(path.clone()) {
                return Some((path.display().to_string(), payload));
            }
        }
    }
    for src in extra_sources {
        if let Ok(entries) = src.list_entries() {
            if let Some(e) = entries
                .into_iter()
                .find(|e| e.path.to_ascii_lowercase().ends_with(".rpx"))
            {
                if let Ok(payload) = EntryPayload::from_virtual_source(src.clone(), e.path.clone())
                {
                    return Some((e.path, payload));
                }
            }
        }
    }
    None
}

// ============================================================================
// Section 2: Godot 4 RSCC / RSRC / GST2 / OggPacketSequence / OptimizedTranslation
// ============================================================================

/// Decompresses a Godot 4 `RSCC` block-compressed binary resource into an `RSRC` buffer.
/// Supports compression mode 0 (FastLZ), 1 (Zlib), and 2 (Zstd).
pub fn decompress_godot_rscc(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() >= 4 && &data[0..4] == b"RSRC" {
        return Ok(data.to_vec());
    }
    ensure!(data.len() >= 16 && &data[0..4] == b"RSCC", "Expected RSRC or RSCC magic");
    let comp_mode = u32::from_le_bytes(data[4..8].try_into()?);
    let block_size = u32::from_le_bytes(data[8..12].try_into()?) as usize;
    let total_size = u32::from_le_bytes(data[12..16].try_into()?) as usize;
    ensure!(
        block_size > 0 && block_size <= 16 * 1024 * 1024,
        "Invalid RSCC block_size {block_size}"
    );
    ensure!(
        total_size <= 256 * 1024 * 1024,
        "RSCC uncompressed size too large: {total_size}"
    );

    let block_count = total_size.div_ceil(block_size);
    let table_end = 16 + block_count * 4;
    ensure!(table_end <= data.len(), "Truncated RSCC block table");

    let mut comp_sizes = Vec::with_capacity(block_count);
    for i in 0..block_count {
        let sz = u32::from_le_bytes(data[16 + i * 4..20 + i * 4].try_into()?) as usize;
        comp_sizes.push(sz);
    }

    let mut out = Vec::with_capacity(total_size);
    let mut pos = table_end;
    for (idx, csz) in comp_sizes.into_iter().enumerate() {
        ensure!(pos + csz <= data.len(), "Truncated RSCC block {idx}");
        let block = &data[pos..pos + csz];
        pos += csz;
        let expected = (total_size - out.len()).min(block_size);
        match comp_mode {
            0 => {
                // FastLZ level 1
                let dec = decompress_fastlz(block, expected)?;
                out.extend_from_slice(&dec);
            }
            1 => {
                // Zlib / deflate
                let mut z = ZlibDecoder::new(block);
                let mut buf = Vec::with_capacity(expected);
                z.read_to_end(&mut buf)?;
                out.extend_from_slice(&buf);
            }
            2 => {
                // Zstd (pure-Rust ruzstd)
                let mut dec = StreamingDecoder::new(Cursor::new(block))
                    .map_err(|e| anyhow!("RSCC Zstd init failed: {e}"))?;
                let mut buf = Vec::with_capacity(expected);
                dec.read_to_end(&mut buf)?;
                out.extend_from_slice(&buf);
            }
            other => bail!("Unsupported Godot RSCC compression mode: {other}"),
        }
    }
    ensure!(
        out.len() == total_size,
        "RSCC decompressed size mismatch: expected {total_size}, got {}",
        out.len()
    );
    Ok(out)
}

fn decompress_fastlz(src: &[u8], expected: usize) -> Result<Vec<u8>> {
    if src.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::with_capacity(expected);
    let mut ip = 0usize;
    let level = (src[0] >> 5) + 1;
    let mut ctrl = (src[ip] & 31) as usize;
    ip += 1;

    loop {
        if ctrl >= 32 {
            let mut len = (ctrl >> 5) - 1;
            let mut ofs = (ctrl & 31) << 8;
            if len == 6 {
                if level == 1 {
                    ensure!(ip < src.len(), "FastLZ1 EOF");
                    len += src[ip] as usize;
                    ip += 1;
                } else {
                    loop {
                        ensure!(ip < src.len(), "FastLZ2 EOF");
                        let code = src[ip] as usize;
                        ip += 1;
                        len += code;
                        if code != 255 {
                            break;
                        }
                    }
                }
            }
            ensure!(ip < src.len(), "FastLZ offset EOF");
            ofs += src[ip] as usize;
            ip += 1;
            if level == 2 && ofs == 8191 {
                ensure!(ip + 1 < src.len(), "FastLZ2 far offset EOF");
                ofs += ((src[ip] as usize) << 8) + (src[ip + 1] as usize);
                ip += 2;
            }
            let dist = ofs + 1;
            ensure!(dist <= out.len(), "FastLZ back-reference out of bounds");
            let match_len = len + 3;
            for _ in 0..match_len {
                let b = out[out.len() - dist];
                out.push(b);
            }
        } else {
            let lit = ctrl + 1;
            ensure!(ip + lit <= src.len(), "FastLZ literal EOF");
            out.extend_from_slice(&src[ip..ip + lit]);
            ip += lit;
        }
        if ip >= src.len() {
            break;
        }
        ctrl = src[ip] as usize;
        ip += 1;
    }
    Ok(out)
}

/// Minimal Godot 4 Binary Resource (`RSRC`) Variant subset needed for
/// `.oggvorbisstr`, `.sample`, `.fontdata`, and `.translation`.
#[derive(Debug, Clone)]
pub enum RsrcVariant {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    RawArray(Vec<u8>),
    Int32Array(Vec<i32>),
    Int64Array(Vec<i64>),
    Array(Vec<RsrcVariant>),
    ObjectRef(i32),
    Unsupported(u32),
}

#[derive(Debug, Clone)]
pub struct RsrcInternalObject {
    pub rtype: String,
    pub props: HashMap<String, RsrcVariant>,
}

#[derive(Debug, Clone)]
pub struct RsrcFile {
    pub rtype: String,
    pub objects: Vec<RsrcInternalObject>,
}

fn read_u32_le(data: &[u8], pos: &mut usize) -> Result<u32> {
    ensure!(*pos + 4 <= data.len(), "RSRC unexpected EOF reading u32");
    let v = u32::from_le_bytes(data[*pos..*pos + 4].try_into()?);
    *pos += 4;
    Ok(v)
}

fn read_i32_le(data: &[u8], pos: &mut usize) -> Result<i32> {
    Ok(read_u32_le(data, pos)? as i32)
}

fn read_u64_le(data: &[u8], pos: &mut usize) -> Result<u64> {
    ensure!(*pos + 8 <= data.len(), "RSRC unexpected EOF reading u64");
    let v = u64::from_le_bytes(data[*pos..*pos + 8].try_into()?);
    *pos += 8;
    Ok(v)
}

fn read_f32_le(data: &[u8], pos: &mut usize) -> Result<f32> {
    Ok(f32::from_bits(read_u32_le(data, pos)?))
}

fn read_f64_le(data: &[u8], pos: &mut usize) -> Result<f64> {
    Ok(f64::from_bits(read_u64_le(data, pos)?))
}

fn read_rsrc_string(data: &[u8], pos: &mut usize) -> Result<String> {
    let len = read_u32_le(data, pos)? as usize;
    ensure!(*pos + len <= data.len(), "RSRC unexpected EOF reading string");
    let mut slice = &data[*pos..*pos + len];
    *pos += len;
    while slice.last() == Some(&0) {
        slice = &slice[..slice.len() - 1];
    }
    Ok(String::from_utf8_lossy(slice).into_owned())
}

fn read_rsrc_variant(data: &[u8], pos: &mut usize, strings: &[String]) -> Result<RsrcVariant> {
    let vtype = read_u32_le(data, pos)?;
    match vtype {
        1 => Ok(RsrcVariant::Nil),
        2 => Ok(RsrcVariant::Bool(read_u32_le(data, pos)? != 0)),
        3 => Ok(RsrcVariant::Int(read_i32_le(data, pos)? as i64)),
        4 => Ok(RsrcVariant::Float(read_f32_le(data, pos)? as f64)),
        5 => Ok(RsrcVariant::String(read_rsrc_string(data, pos)?)),
        40 => Ok(RsrcVariant::Int(read_u64_le(data, pos)? as i64)),
        41 => Ok(RsrcVariant::Float(read_f64_le(data, pos)?)),
        6 | 10 => {
            // VECTOR2 (2 x f32)
            *pos += 8;
            Ok(RsrcVariant::Unsupported(vtype))
        }
        7 | 11 | 13 | 14 | 20 => {
            // RECT2 / PLANE / QUAT / COLOR (4 x f32)
            *pos += 16;
            Ok(RsrcVariant::Unsupported(vtype))
        }
        8 | 12 => {
            // VECTOR3 (3 x f32)
            *pos += 12;
            Ok(RsrcVariant::Unsupported(vtype))
        }
        15 | 18 => {
            // AABB / TRANSFORM2D (6 x f32)
            *pos += 24;
            Ok(RsrcVariant::Unsupported(vtype))
        }
        16 => {
            // BASIS (9 x f32)
            *pos += 36;
            Ok(RsrcVariant::Unsupported(16))
        }
        17 => {
            // TRANSFORM3D (12 x f32)
            *pos += 48;
            Ok(RsrcVariant::Unsupported(17))
        }
        23 => {
            // RID (u32)
            *pos += 4;
            Ok(RsrcVariant::Unsupported(23))
        }
        24 => {
            // OBJECT (internal/external/empty)
            let obj_type = read_u32_le(data, pos)?;
            match obj_type {
                0 => Ok(RsrcVariant::ObjectRef(0)), // EMPTY
                1 => {
                    // EXTERNAL_RESOURCE
                    let _etype = read_rsrc_string(data, pos)?;
                    let _epath = read_rsrc_string(data, pos)?;
                    Ok(RsrcVariant::ObjectRef(-1))
                }
                2 => {
                    // INTERNAL_RESOURCE
                    let idx = read_i32_le(data, pos)?;
                    Ok(RsrcVariant::ObjectRef(idx))
                }
                3 => {
                    // EXTERNAL_RESOURCE_INDEX
                    let idx = read_i32_le(data, pos)?;
                    Ok(RsrcVariant::ObjectRef(-1 - idx))
                }
                _ => bail!("Unsupported RSRC object ref type {obj_type}"),
            }
        }
        25 => {
            // NODE_PATH (legacy/inline string)
            let s = read_rsrc_string(data, pos)?;
            Ok(RsrcVariant::String(s))
        }
        28 => {
            // DICTIONARY
            let count = (read_u32_le(data, pos)? & 0x7FFF_FFFF) as usize;
            for _ in 0..count {
                let _k = read_rsrc_variant(data, pos, strings)?;
                let _v = read_rsrc_variant(data, pos, strings)?;
            }
            Ok(RsrcVariant::Unsupported(28))
        }
        30 => {
            // ARRAY
            let count = (read_u32_le(data, pos)? & 0x7FFF_FFFF) as usize;
            let mut items = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                items.push(read_rsrc_variant(data, pos, strings)?);
            }
            Ok(RsrcVariant::Array(items))
        }
        31 => {
            // RAW_ARRAY (PackedByteArray) — 4-byte padded!
            let len = read_u32_le(data, pos)? as usize;
            ensure!(*pos + len <= data.len(), "RSRC RAW_ARRAY out of bounds");
            let bytes = data[*pos..*pos + len].to_vec();
            *pos += len;
            let rem = len % 4;
            if rem != 0 {
                *pos += 4 - rem;
            }
            Ok(RsrcVariant::RawArray(bytes))
        }
        32 => {
            // INT32_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 4 <= data.len(), "RSRC INT32_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_i32_le(data, pos)?);
            }
            Ok(RsrcVariant::Int32Array(vals))
        }
        33 => {
            // FLOAT32_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 4 <= data.len(), "RSRC FLOAT32_ARRAY out of bounds");
            *pos += count * 4;
            Ok(RsrcVariant::Unsupported(33))
        }
        34 => {
            // STRING_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            let mut out = Vec::with_capacity(count);
            for _ in 0..count {
                out.push(RsrcVariant::String(read_rsrc_string(data, pos)?));
            }
            Ok(RsrcVariant::Array(out))
        }
        35 => {
            // VECTOR2_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 8 <= data.len());
            *pos += count * 8;
            Ok(RsrcVariant::Unsupported(35))
        }
        36 => {
            // VECTOR3_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 12 <= data.len());
            *pos += count * 12;
            Ok(RsrcVariant::Unsupported(36))
        }
        37 => {
            // COLOR_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 16 <= data.len());
            *pos += count * 16;
            Ok(RsrcVariant::Unsupported(37))
        }
        44 => {
            // STRING_NAME
            let s = read_rsrc_string(data, pos)?;
            Ok(RsrcVariant::String(s))
        }
        45 => {
            // VECTOR2I (2 x i32)
            *pos += 8;
            Ok(RsrcVariant::Unsupported(45))
        }
        46 => {
            // RECT2I (4 x i32)
            *pos += 16;
            Ok(RsrcVariant::Unsupported(46))
        }
        47 => {
            // VECTOR3I (3 x i32)
            *pos += 12;
            Ok(RsrcVariant::Unsupported(47))
        }
        48 => {
            // PACKED_INT64_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 8 <= data.len(), "RSRC PACKED_INT64_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_u64_le(data, pos)? as i64);
            }
            Ok(RsrcVariant::Int64Array(vals))
        }
        49 => {
            // PACKED_FLOAT64_ARRAY
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 8 <= data.len(), "RSRC PACKED_FLOAT64_ARRAY out of bounds");
            *pos += count * 8;
            Ok(RsrcVariant::Unsupported(49))
        }
        50 | 51 => {
            // VECTOR4 / VECTOR4I (4 x 4B)
            *pos += 16;
            Ok(RsrcVariant::Unsupported(vtype))
        }
        other => bail!("Unsupported RSRC Variant type {other} at offset {}", *pos),
    }
}

/// Parses a Godot 4 `RSRC` or `RSCC` binary resource.
pub fn parse_godot_rsrc(raw_input: &[u8]) -> Result<RsrcFile> {
    let is_rscc = raw_input.len() >= 4 && &raw_input[0..4] == b"RSCC";
    let data = decompress_godot_rscc(raw_input)?;
    let mut pos = if is_rscc {
        ensure!(data.len() >= 80, "Decompressed RSCC resource too small");
        0usize
    } else {
        ensure!(data.len() >= 84 && &data[0..4] == b"RSRC", "Not a Godot RSRC resource");
        4usize
    };
    let be = read_u32_le(&data, &mut pos)?;
    ensure!(be == 0, "Big-endian Godot RSRC not supported");
    let _use_real64 = read_u32_le(&data, &mut pos)?;
    let _ver_maj = read_u32_le(&data, &mut pos)?;
    let _ver_min = read_u32_le(&data, &mut pos)?;
    let fmt_ver = read_u32_le(&data, &mut pos)?;
    let rtype = read_rsrc_string(&data, &mut pos)?;
    let _importmd_ofs = read_u64_le(&data, &mut pos)?;
    let flags = read_u32_le(&data, &mut pos)?;
    if fmt_ver >= 4 {
        let _uid = read_u64_le(&data, &mut pos)?;
    }
    // Format version >= 5 has 11 reserved u32s (44 bytes); v3/v4 has 14 reserved u32s
    let reserved = if fmt_ver >= 5 { 11 } else { 14 };
    pos += reserved * 4;

    let str_count = read_u32_le(&data, &mut pos)? as usize;
    let mut strings = Vec::with_capacity(str_count);
    for _ in 0..str_count {
        strings.push(read_rsrc_string(&data, &mut pos)?);
    }

    let ext_count = read_u32_le(&data, &mut pos)? as usize;
    for _ in 0..ext_count {
        let _et = read_rsrc_string(&data, &mut pos)?;
        let _ep = read_rsrc_string(&data, &mut pos)?;
        if (flags & 2) != 0 {
            // FORMAT_FLAG_UIDS = 2
            let _euid = read_u64_le(&data, &mut pos)?;
        }
    }

    let int_count = read_u32_le(&data, &mut pos)? as usize;
    let mut int_offsets = Vec::with_capacity(int_count);
    for _ in 0..int_count {
        let _ipath = read_rsrc_string(&data, &mut pos)?;
        let ioff = read_u64_le(&data, &mut pos)? as usize;
        int_offsets.push(ioff);
    }

    let mut objects = Vec::with_capacity(int_count);
    for ioff in int_offsets {
        let mut p = ioff;
        let otype = read_rsrc_string(&data, &mut p)?;
        let pcount = read_u32_le(&data, &mut p)? as usize;
        let mut props = HashMap::with_capacity(pcount);
        for _ in 0..pcount {
            let nidx = read_u32_le(&data, &mut p)? as usize;
            let pname = strings
                .get(nidx)
                .cloned()
                .unwrap_or_else(|| format!("#{nidx}"));
            let val = read_rsrc_variant(&data, &mut p, &strings)?;
            props.insert(pname, val);
        }
        objects.push(RsrcInternalObject {
            rtype: otype,
            props,
        });
    }

    Ok(RsrcFile { rtype, objects })
}

/// Reconstructs a standard Ogg container stream (`OggS` pages with CRC32) from a
/// Godot 4 `.oggvorbisstr` (`AudioStreamOggVorbis` / `OggPacketSequence`) resource!
pub fn extract_ogg_from_godot_oggvorbisstr(raw: &[u8]) -> Result<Vec<u8>> {
    let rsrc = parse_godot_rsrc(raw)?;
    let seq = rsrc
        .objects
        .iter()
        .find(|o| o.rtype == "OggPacketSequence")
        .context("Missing OggPacketSequence inside .oggvorbisstr")?;

    let pages = match seq.props.get("packet_data") {
        Some(RsrcVariant::Array(arr)) => arr,
        _ => bail!("OggPacketSequence missing packet_data Array"),
    };
    let granules: Vec<i64> = match seq.props.get("granule_positions") {
        Some(RsrcVariant::Int64Array(v)) => v.clone(),
        Some(RsrcVariant::Int32Array(v)) => v.iter().map(|&x| x as i64).collect(),
        _ => vec![0; pages.len()],
    };

    let serial: u32 = 0x4F42_5231; // "OBR1"
    let mut ogg = Vec::with_capacity(raw.len());
    for (page_idx, page_var) in pages.iter().enumerate() {
        let packets: Vec<&[u8]> = match page_var {
            RsrcVariant::Array(pkts) => pkts
                .iter()
                .filter_map(|p| match p {
                    RsrcVariant::RawArray(b) => Some(b.as_slice()),
                    _ => None,
                })
                .collect(),
            RsrcVariant::RawArray(b) => vec![b.as_slice()],
            _ => continue,
        };
        if packets.is_empty() {
            continue;
        }

        let mut header_type: u8 = 0;
        if page_idx == 0 {
            header_type |= 0x02; // BOS
        }
        if page_idx + 1 == pages.len() {
            header_type |= 0x04; // EOS
        }
        let granule = granules.get(page_idx).copied().unwrap_or(0) as u64;

        // Build lacing table for all packets in this page (split into subpages if > 255 segments)
        let mut segments: Vec<u8> = Vec::new();
        let mut body: Vec<u8> = Vec::new();
        let mut sub_seq = page_idx as u32;
        for (pkt_i, pkt) in packets.iter().enumerate() {
            let mut rem = *pkt;
            while rem.len() >= 255 {
                if segments.len() == 255 {
                    emit_ogg_page(
                        &mut ogg,
                        if page_idx == 0 && sub_seq == 0 { 0x02 } else { 0x00 },
                        u64::MAX,
                        serial,
                        sub_seq,
                        &segments,
                        &body,
                    );
                    segments.clear();
                    body.clear();
                    sub_seq += 1;
                }
                segments.push(255);
                body.extend_from_slice(&rem[..255]);
                rem = &rem[255..];
            }
            if segments.len() == 255 {
                emit_ogg_page(
                    &mut ogg,
                    if page_idx == 0 && sub_seq == 0 { 0x02 } else { 0x00 },
                    u64::MAX,
                    serial,
                    sub_seq,
                    &segments,
                    &body,
                );
                segments.clear();
                body.clear();
                sub_seq += 1;
            }
            segments.push(rem.len() as u8);
            body.extend_from_slice(rem);
            let _ = pkt_i;
        }
        emit_ogg_page(&mut ogg, header_type, granule, serial, sub_seq, &segments, &body);
    }

    ensure!(ogg.len() >= 27, "Reconstructed Ogg stream is empty");
    Ok(ogg)
}

fn ogg_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &b in data {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04C1_1DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn emit_ogg_page(
    out: &mut Vec<u8>,
    header_type: u8,
    granule_pos: u64,
    serial: u32,
    page_seq: u32,
    segments: &[u8],
    body: &[u8],
) {
    let start = out.len();
    out.extend_from_slice(b"OggS");
    out.push(0); // stream_structure_version
    out.push(header_type);
    out.extend_from_slice(&granule_pos.to_le_bytes());
    out.extend_from_slice(&serial.to_le_bytes());
    out.extend_from_slice(&page_seq.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // CRC placeholder
    out.push(segments.len() as u8);
    out.extend_from_slice(segments);
    out.extend_from_slice(body);
    let crc = ogg_crc32(&out[start..]);
    out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
}

/// Extracts raw PCM16 stereo/mono samples from a Godot 4 `.sample` (`AudioStreamWAV`).
pub fn extract_pcm_from_godot_sample(raw: &[u8]) -> Result<(Vec<i16>, u32, u16)> {
    let rsrc = parse_godot_rsrc(raw)?;
    let obj = rsrc
        .objects
        .iter()
        .find(|o| o.rtype == "AudioStreamWAV")
        .context("Missing AudioStreamWAV inside .sample")?;
    let bytes = match obj.props.get("data") {
        Some(RsrcVariant::RawArray(b)) => b,
        _ => bail!("AudioStreamWAV missing data"),
    };
    let format = match obj.props.get("format") {
        Some(RsrcVariant::Int(v)) => *v,
        _ => 1, // default 16-bit PCM
    };
    let mix_rate = match obj.props.get("mix_rate") {
        Some(RsrcVariant::Int(v)) if *v > 0 => *v as u32,
        _ => 44100,
    };
    let channels: u16 = match obj.props.get("stereo") {
        Some(RsrcVariant::Bool(true)) => 2,
        _ => 1,
    };
    let pcm = match format {
        0 => bytes.iter().map(|&b| ((b as i8) as i16) << 8).collect(),
        1 => bytes
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect(),
        2 => {
            // Godot AudioStreamWAV IMA-ADPCM (non-blocked stream)
            decode_godot_raw_ima_adpcm(bytes, channels)
        }
        other => bail!("Unsupported AudioStreamWAV format {other}"),
    };
    Ok((pcm, mix_rate, channels))
}

fn decode_godot_raw_ima_adpcm(data: &[u8], channels: u16) -> Vec<i16> {
    if channels == 1 {
        let mut pred = 0i32;
        let mut idx = 0usize;
        let mut out = Vec::with_capacity(data.len() * 2);
        for &b in data {
            out.push(decode_ima_nibble(b & 0x0F, &mut pred, &mut idx));
            out.push(decode_ima_nibble((b >> 4) & 0x0F, &mut pred, &mut idx));
        }
        out
    } else {
        let mut pred_l = 0i32;
        let mut idx_l = 0usize;
        let mut pred_r = 0i32;
        let mut idx_r = 0usize;
        let mut out = Vec::with_capacity(data.len() * 2);
        for &b in data {
            out.push(decode_ima_nibble(b & 0x0F, &mut pred_l, &mut idx_l));
            out.push(decode_ima_nibble((b >> 4) & 0x0F, &mut pred_r, &mut idx_r));
        }
        out
    }
}

/// Extracts raw `.ttf`/`.otf` bytes from a Godot 4 `.fontdata` (`RSCC`/`RSRC` `FontFile`).
pub fn extract_ttf_from_godot_fontdata(raw: &[u8]) -> Result<Vec<u8>> {
    let rsrc = parse_godot_rsrc(raw)?;
    let obj = rsrc
        .objects
        .iter()
        .find(|o| o.rtype == "FontFile")
        .context("Missing FontFile inside .fontdata")?;
    match obj.props.get("data") {
        Some(RsrcVariant::RawArray(b)) if !b.is_empty() => Ok(b.clone()),
        _ => bail!("FontFile missing data PackedByteArray"),
    }
}

/// Godot 4 `OptimizedTranslation` SMAZ codebook (verbatim standard Antirez SMAZ 254 table).
const SMAZ_RCB: [&str; 254] = [
    " ", "the", "e", "t", "a", "of", "o", "and", "i", "n", "s", "e ", "r", " th", " t", "in", "he",
    "th", "h", "he ", "to", "\r\n", "l", "s ", "d", " a", "an", "er", "c", " o", "d ", "on", " of",
    "re", "of ", "t ", ", ", "is", "u", "at", "   ", "n ", "or", "which", "f", "m", "as", "it",
    "that", "\n", "was", "en", "  ", " w", "es", " an", " i", "\r", "f ", "g", "p", "nd", " s",
    "nd ", "ed ", "w", "ed", "http://", "for", "te", "ing", "y ", "The", " c", "ti", "r ", "his",
    "st", " in", "ar", "nt", ",", " to", "y", "ng", " h", "with", "le", "al", "to ", "b", "ou",
    "be", "were", " b", "se", "o ", "ent", "ha", "ng ", "their", "\"", "hi", "from", " f", "in ",
    "de", "ion", "me", "v", ".", "ve", "all", "re ", "ri", "ro", "is ", "co", "f t", "are", "ea",
    ". ", "her", " m", "er ", " p", "es ", "by", "they", "di", "ra", "ic", "not", "s, ", "d t",
    "at ", "ce", "la", "h ", "ne", "as ", "tio", "on ", "n t", "io", "we", " a ", "om", ", a",
    "s o", "ur", "li", "ll", "ch", "had", "this", "e t", "g ", "e\r\n", " wh", "ere", " co", "e o",
    "a ", "us", " d", "ss", "\n\r\n", "\r\n\r", "=\"", " be", " e", "s a", "ma", "one", "t t",
    "or ", "but", "el", "so", "l ", "e s", "s,", "no", "ter", " wa", "iv", "ho", "e a", " r",
    "hat", "s t", "ns", "ch ", "wh", "tr", "ut", "/", "have", "ly ", "ta", " ha", " on", "tha",
    "-", " l", "ati", "en ", "pe", " re", "there", "ass", "si", " fo", "wa", "ec", "our", "who",
    "its", "z", "fo", "rs", ">", "ot", "un", "<", "im", "th ", "nc", "ate", "><", "ver", "ad",
    " we", "ly", "ee", " n", "id", " cl", "ac", "il", "</", "rt", " wi", "div", "e, ", " it",
    "whi", " ma", "ge", "x", "e c", "men", ".com",
];

pub fn smaz_decompress(src: &[u8]) -> Result<String> {
    let mut out = Vec::with_capacity(src.len() * 2);
    let mut i = 0usize;
    while i < src.len() {
        let c = src[i];
        i += 1;
        if c == 254 {
            ensure!(i < src.len(), "SMAZ truncated verbatim byte");
            out.push(src[i]);
            i += 1;
        } else if c == 255 {
            ensure!(i < src.len(), "SMAZ truncated verbatim run len");
            let len = (src[i] as usize) + 1;
            i += 1;
            ensure!(i + len <= src.len(), "SMAZ truncated verbatim run");
            out.extend_from_slice(&src[i..i + len]);
            i += len;
        } else {
            out.extend_from_slice(SMAZ_RCB[c as usize].as_bytes());
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Godot 4 `OptimizedTranslation` lookup table parsed from `.translation` (`RSRC`).
pub struct GodotOptimizedTranslation {
    pub locale: String,
    hash_table: Vec<i32>,
    bucket_table: Vec<i32>,
    strings: Vec<u8>,
}

impl GodotOptimizedTranslation {
    pub fn parse(raw: &[u8]) -> Result<Self> {
        let rsrc = parse_godot_rsrc(raw)?;
        let obj = rsrc
            .objects
            .iter()
            .find(|o| o.rtype == "OptimizedTranslation")
            .context("Missing OptimizedTranslation inside .translation")?;
        let locale = match obj.props.get("locale") {
            Some(RsrcVariant::String(s)) => s.clone(),
            _ => "EN".to_string(),
        };
        let hash_table = match obj.props.get("hash_table") {
            Some(RsrcVariant::Int32Array(v)) => v.clone(),
            _ => bail!("OptimizedTranslation missing hash_table"),
        };
        let bucket_table = match obj.props.get("bucket_table") {
            Some(RsrcVariant::Int32Array(v)) => v.clone(),
            _ => bail!("OptimizedTranslation missing bucket_table"),
        };
        let strings = match obj.props.get("strings") {
            Some(RsrcVariant::RawArray(v)) => v.clone(),
            _ => bail!("OptimizedTranslation missing strings"),
        };
        Ok(Self {
            locale,
            hash_table,
            bucket_table,
            strings,
        })
    }

    fn godot_hash(mut d: u32, key: &str) -> u32 {
        if d == 0 {
            d = 0x0100_0193;
        }
        for b in key.as_bytes() {
            d = d.wrapping_mul(0x0100_0193) ^ (*b as u32);
        }
        d
    }

    pub fn lookup(&self, key: &str) -> Option<String> {
        if self.hash_table.is_empty() {
            return None;
        }
        let h = Self::godot_hash(0, key);
        let idx = self.hash_table[(h as usize) % self.hash_table.len()];
        if idx < 0 {
            return None;
        }
        let b = idx as usize;
        if b + 2 > self.bucket_table.len() {
            return None;
        }
        let bsize = self.bucket_table[b] as usize;
        let bfunc = self.bucket_table[b + 1] as u32;
        let h2 = Self::godot_hash(bfunc, key);
        for i in 0..bsize {
            let e = b + 2 + i * 4;
            if e + 4 > self.bucket_table.len() {
                break;
            }
            if (self.bucket_table[e] as u32) == h2 {
                let soff = self.bucket_table[e + 1] as usize;
                let csz = self.bucket_table[e + 2] as usize;
                let usz = self.bucket_table[e + 3] as usize;
                if soff + csz > self.strings.len() {
                    return None;
                }
                let slice = &self.strings[soff..soff + csz];
                if usz > 0 && csz < usz {
                    return smaz_decompress(slice).ok();
                }
                let mut s = slice;
                while s.last() == Some(&0) {
                    s = &s[..s.len() - 1];
                }
                return Some(String::from_utf8_lossy(s).into_owned());
            }
        }
        None
    }
}

/// Decoded Godot 4 `.ctex` (`GST2` StreamTexture2D).
pub enum DecodedCtex {
    /// Already BC1/BC2/BC3 or RGBA8 mipmap chain ready for zero-loss `GXT1` emission!
    NativeGxt {
        gxt_format: u32,
        width: u32,
        height: u32,
        mipmaps: u32,
        has_alpha: bool,
        payload: Vec<u8>,
    },
    /// Decoded RGBA8 image (e.g. from embedded WebP / PNG / RGB8 / L8 inside `.ctex`).
    Rgba(RgbaImage),
}

/// Decodes a Godot 4 `.ctex` (`GST2`) file in pure Rust!
/// Preserves DXT1 (BC1) & DXT5 (BC3) & DXT3 (BC2) & RGBA8 mipmaps with ZERO re-encoding.
pub fn decode_godot_ctex(data: &[u8]) -> Result<DecodedCtex> {
    ensure!(data.len() >= 56 && &data[0..4] == b"GST2", "Invalid Godot GST2 .ctex header");
    let _ver = u32::from_le_bytes(data[4..8].try_into()?);
    let hdr_w = u32::from_le_bytes(data[8..12].try_into()?);
    let hdr_h = u32::from_le_bytes(data[12..16].try_into()?);
    // 16..20 flags, 20..24 limit_mipmap, 24..36 reserved (3x u32)
    let data_format = u32::from_le_bytes(data[36..40].try_into()?);
    let w = u16::from_le_bytes(data[40..42].try_into()?) as u32;
    let h = u16::from_le_bytes(data[42..44].try_into()?) as u32;
    let mipmap_count_minus1 = u32::from_le_bytes(data[44..48].try_into()?);
    let img_format = u32::from_le_bytes(data[48..52].try_into()?);
    let width = if w > 0 { w } else { hdr_w };
    let height = if h > 0 { h } else { hdr_h };

    match data_format {
        0 => {
            // DATA_FORMAT_IMAGE (raw uncompressed or VRAM compressed blocks)
            let raw_payload = &data[52..];
            let mips = mipmap_count_minus1.saturating_add(1).clamp(1, 14);
            match img_format {
                17 | 18 | 19 => {
                    // FORMAT_DXT1 (17) -> GXT1 1, FORMAT_DXT3 (18) -> GXT1 2, FORMAT_DXT5 (19) -> GXT1 3
                    let gxt_fmt = img_format - 16;
                    let expected = gxt1_expected_bytes(gxt_fmt, width, height, mips);
                    ensure!(
                        raw_payload.len() >= expected,
                        "GST2 DXT payload truncated: have {}, need {expected}",
                        raw_payload.len()
                    );
                    Ok(DecodedCtex::NativeGxt {
                        gxt_format: gxt_fmt,
                        width,
                        height,
                        mipmaps: mips,
                        has_alpha: gxt_fmt != 1,
                        payload: raw_payload[..expected].to_vec(),
                    })
                }
                5 => {
                    // FORMAT_RGBA8
                    let expected = gxt1_expected_bytes(0, width, height, mips);
                    ensure!(
                        raw_payload.len() >= expected,
                        "GST2 RGBA8 payload truncated: have {}, need {expected}",
                        raw_payload.len()
                    );
                    let has_alpha = raw_payload[..expected].chunks_exact(4).any(|p| p[3] < 255);
                    Ok(DecodedCtex::NativeGxt {
                        gxt_format: 0,
                        width,
                        height,
                        mipmaps: mips,
                        has_alpha,
                        payload: raw_payload[..expected].to_vec(),
                    })
                }
                4 => {
                    // FORMAT_RGB8 -> expand mip 0 to RGBA8
                    let need = (width as usize) * (height as usize) * 3;
                    ensure!(raw_payload.len() >= need, "GST2 RGB8 truncated");
                    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
                    for px in raw_payload[..need].chunks_exact(3) {
                        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                    let img = RgbaImage::from_raw(width, height, rgba)
                        .context("Failed to construct RGBA8 from RGB8")?;
                    Ok(DecodedCtex::Rgba(img))
                }
                0 => {
                    // FORMAT_L8
                    let need = (width as usize) * (height as usize);
                    ensure!(raw_payload.len() >= need, "GST2 L8 truncated");
                    let mut rgba = Vec::with_capacity(need * 4);
                    for &l in &raw_payload[..need] {
                        rgba.extend_from_slice(&[l, l, l, 255]);
                    }
                    let img = RgbaImage::from_raw(width, height, rgba)
                        .context("Failed to construct RGBA8 from L8")?;
                    Ok(DecodedCtex::Rgba(img))
                }
                1 => {
                    // FORMAT_LA8
                    let need = (width as usize) * (height as usize) * 2;
                    ensure!(raw_payload.len() >= need, "GST2 LA8 truncated");
                    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
                    for px in raw_payload[..need].chunks_exact(2) {
                        rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                    }
                    let img = RgbaImage::from_raw(width, height, rgba)
                        .context("Failed to construct RGBA8 from LA8")?;
                    Ok(DecodedCtex::Rgba(img))
                }
                other => bail!("Unsupported GST2 raw Image::Format {other}"),
            }
        }
        1 | 2 => {
            // DATA_FORMAT_PNG (1) or DATA_FORMAT_WEBP (2):
            // At offset 52: first mip's u32 LE byte length, followed by PNG/WebP payload!
            ensure!(data.len() >= 56, "Truncated GST2 PNG/WebP size");
            let img_len = u32::from_le_bytes(data[52..56].try_into()?) as usize;
            ensure!(
                56 + img_len <= data.len(),
                "Truncated GST2 PNG/WebP payload: need {img_len}"
            );
            let slice = &data[56..56 + img_len];
            let fmt = if data_format == 1 {
                ImageFormat::Png
            } else {
                ImageFormat::WebP
            };
            let decoded = image::load_from_memory_with_format(slice, fmt)
                .or_else(|_| image::load_from_memory(slice))
                .with_context(|| format!("Failed to decode GST2 image (data_format={data_format})"))?;
            Ok(DecodedCtex::Rgba(decoded.to_rgba8()))
        }
        other => bail!("Unsupported GST2 data_format {other}"),
    }
}

// ============================================================================
// Section 3: Pure-Rust Audio Pipeline (Symphonia -> Resample -> IMA-ADPCM WAV & BTSND)
// ============================================================================

const IMA_INDEX_TABLE: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];
const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

#[inline]
fn decode_ima_nibble(nibble: u8, predictor: &mut i32, step_index: &mut usize) -> i16 {
    let step = IMA_STEP_TABLE[*step_index];
    let mut diff = step >> 3;
    if (nibble & 1) != 0 {
        diff += step >> 2;
    }
    if (nibble & 2) != 0 {
        diff += step >> 1;
    }
    if (nibble & 4) != 0 {
        diff += step;
    }
    if (nibble & 8) != 0 {
        *predictor -= diff;
    } else {
        *predictor += diff;
    }
    *predictor = (*predictor).clamp(-32768, 32767);
    let next_idx = (*step_index as i32 + IMA_INDEX_TABLE[(nibble & 0x0F) as usize]).clamp(0, 88);
    *step_index = next_idx as usize;
    *predictor as i16
}

#[inline]
fn encode_ima_nibble(sample: i16, predictor: &mut i32, step_index: &mut usize) -> u8 {
    let step = IMA_STEP_TABLE[*step_index];
    let mut diff = sample as i32 - *predictor;
    let mut nibble: u8 = 0;
    if diff < 0 {
        nibble = 8;
        diff = -diff;
    }
    let mut vpdiff = step >> 3;
    if diff >= step {
        nibble |= 4;
        diff -= step;
        vpdiff += step;
    }
    if diff >= (step >> 1) {
        nibble |= 2;
        diff -= step >> 1;
        vpdiff += step >> 1;
    }
    if diff >= (step >> 2) {
        nibble |= 1;
        vpdiff += step >> 2;
    }
    if (nibble & 8) != 0 {
        *predictor -= vpdiff;
    } else {
        *predictor += vpdiff;
    }
    *predictor = (*predictor).clamp(-32768, 32767);
    let next_idx = (*step_index as i32 + IMA_INDEX_TABLE[nibble as usize]).clamp(0, 88);
    *step_index = next_idx as usize;
    nibble
}

/// Decodes arbitrary audio bytes (`.ogg`, `.wav`, `.mp3`, or reconstructed Ogg) via pure-Rust `symphonia`.
pub fn decode_audio_bytes(data: Vec<u8>, ext_hint: Option<&str>) -> Result<(Vec<i16>, u32, u16)> {
    let mss = MediaSourceStream::new(Box::new(Cursor::new(data)), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = ext_hint {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("Failed to probe audio container")?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .context("No decodable audio track found")?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(2);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("Failed to initialize audio decoder")?;

    let mut pcm = Vec::<i16>::new();
    let mut sample_buf: Option<SampleBuffer<i16>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(audio_buf) => {
                let spec = *audio_buf.spec();
                channels = spec.channels.count() as u16;
                let sbuf = sample_buf.get_or_insert_with(|| {
                    SampleBuffer::<i16>::new(audio_buf.capacity() as u64, spec)
                });
                sbuf.copy_interleaved_ref(audio_buf);
                pcm.extend_from_slice(sbuf.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    ensure!(!pcm.is_empty(), "Decoded audio stream produced 0 samples");
    Ok((pcm, sample_rate, channels.max(1)))
}

/// Converts interleaved PCM16 to target channels (1 or 2) and target sample rate.
pub fn resample_and_remix_pcm(
    pcm: &[i16],
    src_rate: u32,
    src_channels: u16,
    dst_rate: u32,
    dst_channels: u16,
) -> Vec<i16> {
    let sc = src_channels.max(1) as usize;
    let dc = dst_channels.clamp(1, 2) as usize;
    let src_frames = pcm.len() / sc;
    if src_frames == 0 {
        return Vec::new();
    }

    // Channel remix first
    let mut remixed = Vec::with_capacity(src_frames * dc);
    for f in 0..src_frames {
        let base = f * sc;
        match (sc, dc) {
            (1, 1) => remixed.push(pcm[base]),
            (1, 2) => {
                let s = pcm[base];
                remixed.push(s);
                remixed.push(s);
            }
            (2, 1) => {
                let m = ((pcm[base] as i32 + pcm[base + 1] as i32) / 2) as i16;
                remixed.push(m);
            }
            (2, 2) => {
                remixed.push(pcm[base]);
                remixed.push(pcm[base + 1]);
            }
            (_, 1) => {
                let sum: i32 = pcm[base..base + sc].iter().map(|&v| v as i32).sum();
                remixed.push((sum / sc as i32) as i16);
            }
            (_, 2) => {
                remixed.push(pcm[base]);
                remixed.push(pcm[base + 1]);
            }
            _ => unreachable!(),
        }
    }

    if src_rate == dst_rate || src_rate == 0 {
        return remixed;
    }

    let dst_frames = (((src_frames as u64) * (dst_rate as u64) + (src_rate as u64 / 2))
        / (src_rate as u64))
        .max(1) as usize;
    let ratio = src_rate as f64 / dst_rate as f64;
    let mut out = Vec::with_capacity(dst_frames * dc);
    for i in 0..dst_frames {
        let src_pos = i as f64 * ratio;
        let idx0 = (src_pos.floor() as usize).min(src_frames - 1);
        let idx1 = (idx0 + 1).min(src_frames - 1);
        let frac = src_pos - idx0 as f64;
        for ch in 0..dc {
            let s0 = remixed[idx0 * dc + ch] as f64;
            let s1 = remixed[idx1 * dc + ch] as f64;
            let v = (s0 + (s1 - s0) * frac).round().clamp(-32768.0, 32767.0) as i16;
            out.push(v);
        }
    }
    out
}

/// Encodes interleaved PCM16 into a Microsoft 4-bit IMA-ADPCM RIFF WAV (`wFormatTag = 0x0011`,
/// `blockAlign = 1024`, exact `fact` chunk, exact 4-byte L/R interleave matching `wav_decoder.h`),
/// falling back to PCM16 WAV when smaller (matching `package_title.py:328-333`).
pub fn encode_wiiu_ima_adpcm_wav(pcm: &[i16], sample_rate: u32, channels: u16) -> Result<Vec<u8>> {
    ensure!(channels == 1 || channels == 2, "WAV channels must be 1 or 2");
    let ch = channels as usize;
    let total_frames = pcm.len() / ch;
    ensure!(total_frames > 0, "Cannot encode empty PCM stream");

    let pcm_wav_size = 44 + total_frames * ch * 2;
    let block_align = IMA_BLOCK_ALIGN as usize;
    let hdr_bytes = 4 * ch;
    let payload_bytes = block_align - hdr_bytes;
    let samples_per_block = 1 + (payload_bytes * 2) / ch;
    let num_blocks = total_frames.div_ceil(samples_per_block);

    let mut data_chunk = Vec::with_capacity(num_blocks * block_align);
    let mut step_idx_l: usize = 0;
    let mut step_idx_r: usize = 0;

    for blk in 0..num_blocks {
        let frame_start = blk * samples_per_block;
        let frame_end = (frame_start + samples_per_block).min(total_frames);
        let block_frames = frame_end - frame_start;

        if ch == 1 {
            let first = pcm[frame_start];
            let mut pred = first as i32;
            data_chunk.extend_from_slice(&first.to_le_bytes());
            data_chunk.push(step_idx_l as u8);
            data_chunk.push(0);

            let mut f = 1usize;
            while f < samples_per_block {
                let s0 = if f < block_frames {
                    pcm[frame_start + f]
                } else {
                    0
                };
                let n0 = encode_ima_nibble(s0, &mut pred, &mut step_idx_l);
                let s1 = if f + 1 < block_frames {
                    pcm[frame_start + f + 1]
                } else {
                    0
                };
                let n1 = encode_ima_nibble(s1, &mut pred, &mut step_idx_l);
                data_chunk.push((n0 & 0x0F) | ((n1 & 0x0F) << 4));
                f += 2;
            }
        } else {
            let first_l = pcm[frame_start * 2];
            let first_r = pcm[frame_start * 2 + 1];
            let mut pred_l = first_l as i32;
            let mut pred_r = first_r as i32;

            data_chunk.extend_from_slice(&first_l.to_le_bytes());
            data_chunk.push(step_idx_l as u8);
            data_chunk.push(0);
            data_chunk.extend_from_slice(&first_r.to_le_bytes());
            data_chunk.push(step_idx_r as u8);
            data_chunk.push(0);

            let mut f = 1usize;
            while f < samples_per_block {
                // 4 bytes (8 nibbles) Left, then 4 bytes (8 nibbles) Right
                for k in 0..4usize {
                    let f0 = f + k * 2;
                    let f1 = f0 + 1;
                    let s0 = if f0 < block_frames {
                        pcm[(frame_start + f0) * 2]
                    } else {
                        0
                    };
                    let s1 = if f1 < block_frames {
                        pcm[(frame_start + f1) * 2]
                    } else {
                        0
                    };
                    let n0 = encode_ima_nibble(s0, &mut pred_l, &mut step_idx_l);
                    let n1 = encode_ima_nibble(s1, &mut pred_l, &mut step_idx_l);
                    data_chunk.push((n0 & 0x0F) | ((n1 & 0x0F) << 4));
                }
                for k in 0..4usize {
                    let f0 = f + k * 2;
                    let f1 = f0 + 1;
                    let s0 = if f0 < block_frames {
                        pcm[(frame_start + f0) * 2 + 1]
                    } else {
                        0
                    };
                    let s1 = if f1 < block_frames {
                        pcm[(frame_start + f1) * 2 + 1]
                    } else {
                        0
                    };
                    let n0 = encode_ima_nibble(s0, &mut pred_r, &mut step_idx_r);
                    let n1 = encode_ima_nibble(s1, &mut pred_r, &mut step_idx_r);
                    data_chunk.push((n0 & 0x0F) | ((n1 & 0x0F) << 4));
                }
                f += 8;
            }
        }
    }

    let ima_wav_size = 12 + 28 + 12 + 8 + data_chunk.len();
    if ima_wav_size >= pcm_wav_size {
        // Size guard: keep PCM16 WAV for tiny SFX (< ~2 KB)
        return Ok(encode_pcm16_wav(pcm, sample_rate, channels));
    }

    let avg_bytes_per_sec = ((sample_rate as u64 * block_align as u64)
        / samples_per_block as u64) as u32;
    let mut out = Vec::with_capacity(ima_wav_size);
    let riff_size = (ima_wav_size - 8) as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    // fmt chunk (20 bytes)
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&20u32.to_le_bytes());
    out.extend_from_slice(&WAV_FMT_IMA_ADPCM.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&avg_bytes_per_sec.to_le_bytes());
    out.extend_from_slice(&IMA_BLOCK_ALIGN.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes()); // bitsPerSample = 4
    out.extend_from_slice(&2u16.to_le_bytes()); // cbSize = 2
    out.extend_from_slice(&(samples_per_block as u16).to_le_bytes());

    // fact chunk (4 bytes)
    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&(total_frames as u32).to_le_bytes());

    // data chunk
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_chunk.len() as u32).to_le_bytes());
    out.extend_from_slice(&data_chunk);
    Ok(out)
}

fn encode_pcm16_wav(pcm: &[i16], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let block_align = channels * 2;
    let byte_rate = sample_rate * block_align as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&WAV_FMT_PCM.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Validates and decodes an encoded WAV using the EXACT `ports/wiiu/src/audio/wav_decoder.h` rules!
pub fn verify_wiiu_wav(wav: &[u8]) -> Result<(u16, u16, u32, u32)> {
    ensure!(wav.len() >= 44 && &wav[0..4] == b"RIFF" && &wav[8..12] == b"WAVE", "Invalid RIFF/WAVE");
    let mut pos = 12usize;
    let mut fmt_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut block_align = 0u16;
    let mut bps = 0u16;
    let mut spb = 0u16;
    let mut fact_samples = 0u32;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= wav.len() {
        let cid = &wav[pos..pos + 4];
        let csz = u32::from_le_bytes(wav[pos + 4..pos + 8].try_into()?) as usize;
        pos += 8;
        ensure!(pos + csz <= wav.len(), "Truncated WAV chunk");
        let chunk = &wav[pos..pos + csz];
        if cid == b"fmt " {
            ensure!(csz >= 16, "fmt chunk too small");
            fmt_tag = u16::from_le_bytes(chunk[0..2].try_into()?);
            channels = u16::from_le_bytes(chunk[2..4].try_into()?);
            sample_rate = u32::from_le_bytes(chunk[4..8].try_into()?);
            block_align = u16::from_le_bytes(chunk[12..14].try_into()?);
            bps = u16::from_le_bytes(chunk[14..16].try_into()?);
            if csz >= 20 && u16::from_le_bytes(chunk[16..18].try_into()?) >= 2 {
                spb = u16::from_le_bytes(chunk[18..20].try_into()?);
            }
        } else if cid == b"fact" && csz >= 4 {
            fact_samples = u32::from_le_bytes(chunk[0..4].try_into()?);
        } else if cid == b"data" {
            data_slice = Some(chunk);
        }
        pos += csz + (csz & 1);
    }

    let data = data_slice.context("WAV missing data chunk")?;
    ensure!(channels == 1 || channels == 2, "Invalid WAV channels");
    if fmt_tag == WAV_FMT_PCM {
        ensure!(bps == 16 && block_align == channels * 2);
        return Ok((fmt_tag, channels, sample_rate, (data.len() / block_align as usize) as u32));
    }
    ensure!(fmt_tag == WAV_FMT_IMA_ADPCM && bps == 4, "Unsupported WAV format {fmt_tag}");
    let hdr = 4 * channels as usize;
    ensure!(block_align as usize >= hdr && (block_align as usize - hdr) % hdr == 0);
    let derived = (1 + ((block_align as usize - hdr) * 2) / channels as usize) as u16;
    ensure!(spb == 0 || spb <= derived);
    let total = if fact_samples > 0 {
        fact_samples
    } else {
        ((data.len() / block_align as usize) * derived as usize) as u32
    };
    Ok((fmt_tag, channels, sample_rate, total))
}

/// Encodes stereo PCM16 @ 48 kHz into Wii U `meta/bootSound.btsnd`
/// (8-byte BE header: `version=2, loop_start=0` + interleaved PCM16BE, <= 20s, 0.25s fades).
pub fn encode_boot_sound_btsnd(pcm: &[i16], src_rate: u32, src_channels: u16, max_seconds: f64) -> Vec<u8> {
    let target_rate = 48_000u32;
    let clamped_sec = max_seconds.clamp(0.1, 20.0);
    let mut stereo = resample_and_remix_pcm(pcm, src_rate, src_channels, target_rate, 2);
    let max_frames = (clamped_sec * target_rate as f64).round() as usize;
    if stereo.len() > max_frames * 2 {
        stereo.truncate(max_frames * 2);
    }
    let frames = stereo.len() / 2;
    let fade = ((0.25 * target_rate as f64).round() as usize).min(frames / 2);
    if fade > 0 {
        for i in 0..fade {
            let g_in = i as f64 / fade as f64;
            stereo[i * 2] = (stereo[i * 2] as f64 * g_in).round() as i16;
            stereo[i * 2 + 1] = (stereo[i * 2 + 1] as f64 * g_in).round() as i16;
            let tail = frames - fade + i;
            let g_out = (fade - i) as f64 / fade as f64;
            stereo[tail * 2] = (stereo[tail * 2] as f64 * g_out).round() as i16;
            stereo[tail * 2 + 1] = (stereo[tail * 2 + 1] as f64 * g_out).round() as i16;
        }
    }

    let mut out = Vec::with_capacity(8 + stereo.len() * 2);
    out.extend_from_slice(&2u32.to_be_bytes()); // version = 2
    out.extend_from_slice(&0u32.to_be_bytes()); // loop_start = 0
    for s in stereo {
        out.extend_from_slice(&s.to_be_bytes());
    }
    out
}

// ============================================================================
// Section 4: Pure-Rust Texture Pipeline (GXT1, BC1/BC3, TGA 2.0, BMP, Hash16)
// ============================================================================

pub fn gxt1_expected_bytes(format: u32, width: u32, height: u32, mipmaps: u32) -> usize {
    let mut total = 0usize;
    let mut mw = width.max(1);
    let mut mh = height.max(1);
    for _ in 0..mipmaps.max(1) {
        total += match format {
            0 => (mw as usize) * (mh as usize) * 4,
            1 => (mw.div_ceil(4) as usize) * (mh.div_ceil(4) as usize) * 8,
            2 | 3 => (mw.div_ceil(4) as usize) * (mh.div_ceil(4) as usize) * 16,
            _ => 0,
        };
        mw = (mw / 2).max(1);
        mh = (mh / 2).max(1);
    }
    total
}

/// Encodes a `GXT1` v1 linear texture container (32-byte BE header + tightly packed mipmap chain).
pub fn encode_gxt1(
    format: u32,
    width: u32,
    height: u32,
    mipmaps: u32,
    has_alpha: bool,
    payload: &[u8],
) -> Result<Vec<u8>> {
    ensure!(format <= 3, "Unsupported GXT1 format {format}");
    ensure!(width >= 1 && width <= 8192 && height >= 1 && height <= 8192);
    ensure!(mipmaps >= 1 && mipmaps <= 14);
    let expected = gxt1_expected_bytes(format, width, height, mipmaps);
    ensure!(
        payload.len() == expected,
        "GXT1 payload length mismatch: got {}, expected {expected}",
        payload.len()
    );
    let mut out = Vec::with_capacity(32 + payload.len());
    out.extend_from_slice(GXT1_MAGIC);
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&format.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&mipmaps.to_be_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&(u32::from(has_alpha)).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

#[inline]
fn rgb888_to_rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) >> 3) << 11) | (((g as u16) >> 2) << 5) | ((b as u16) >> 3)
}

#[inline]
fn rgb565_to_rgb888(c: u16) -> [u8; 3] {
    let r5 = ((c >> 11) & 31) as u8;
    let g6 = ((c >> 5) & 63) as u8;
    let b5 = (c & 31) as u8;
    [(r5 << 3) | (r5 >> 2), (g6 << 2) | (g6 >> 4), (b5 << 3) | (b5 >> 2)]
}

fn compress_bc1_block(pixels: &[[u8; 4]; 16]) -> [u8; 8] {
    let mut min_rgb = [255u8; 3];
    let mut max_rgb = [0u8; 3];
    for p in pixels {
        for c in 0..3 {
            if p[c] < min_rgb[c] {
                min_rgb[c] = p[c];
            }
            if p[c] > max_rgb[c] {
                max_rgb[c] = p[c];
            }
        }
    }
    // Slight bounding-box inset improves endpoint PSNR significantly
    let inset = [
        (max_rgb[0] - min_rgb[0]) >> 4,
        (max_rgb[1] - min_rgb[1]) >> 4,
        (max_rgb[2] - min_rgb[2]) >> 4,
    ];
    for c in 0..3 {
        min_rgb[c] = min_rgb[c].saturating_add(inset[c]);
        max_rgb[c] = max_rgb[c].saturating_sub(inset[c]);
    }
    let mut c0 = rgb888_to_rgb565(max_rgb[0], max_rgb[1], max_rgb[2]);
    let mut c1 = rgb888_to_rgb565(min_rgb[0], min_rgb[1], min_rgb[2]);
    if c0 < c1 {
        std::mem::swap(&mut c0, &mut c1);
    }

    let e0 = rgb565_to_rgb888(c0);
    let e1 = rgb565_to_rgb888(c1);
    let palette: [[u8; 3]; 4] = if c0 > c1 {
        [
            e0,
            e1,
            [
                ((2 * e0[0] as u16 + e1[0] as u16 + 1) / 3) as u8,
                ((2 * e0[1] as u16 + e1[1] as u16 + 1) / 3) as u8,
                ((2 * e0[2] as u16 + e1[2] as u16 + 1) / 3) as u8,
            ],
            [
                ((e0[0] as u16 + 2 * e1[0] as u16 + 1) / 3) as u8,
                ((e0[1] as u16 + 2 * e1[1] as u16 + 1) / 3) as u8,
                ((e0[2] as u16 + 2 * e1[2] as u16 + 1) / 3) as u8,
            ],
        ]
    } else {
        [e0, e1, e0, e1]
    };

    let mut indices: u32 = 0;
    for (i, p) in pixels.iter().enumerate() {
        let mut best_idx = 0u32;
        let mut best_dist = u32::MAX;
        for (pi, pal) in palette.iter().enumerate() {
            let dr = p[0] as i32 - pal[0] as i32;
            let dg = p[1] as i32 - pal[1] as i32;
            let db = p[2] as i32 - pal[2] as i32;
            let dist = (dr * dr + dg * dg + db * db) as u32;
            if dist < best_dist {
                best_dist = dist;
                best_idx = pi as u32;
            }
        }
        indices |= best_idx << (i * 2);
    }

    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..8].copy_from_slice(&indices.to_le_bytes());
    out
}

fn compress_bc3_alpha_block(pixels: &[[u8; 4]; 16]) -> [u8; 8] {
    let mut min_a = 255u8;
    let mut max_a = 0u8;
    for p in pixels {
        min_a = min_a.min(p[3]);
        max_a = max_a.max(p[3]);
    }
    let a0 = max_a;
    let a1 = min_a;
    let mut pal = [0u8; 8];
    pal[0] = a0;
    pal[1] = a1;
    if a0 > a1 {
        for i in 1..7u16 {
            pal[(i + 1) as usize] = (((7 - i) * a0 as u16 + i * a1 as u16 + 3) / 7) as u8;
        }
    } else {
        for i in 1..5u16 {
            pal[(i + 1) as usize] = (((5 - i) * a0 as u16 + i * a1 as u16 + 2) / 5) as u8;
        }
        pal[6] = 0;
        pal[7] = 255;
    }

    let mut bits: u64 = 0;
    for (i, p) in pixels.iter().enumerate() {
        let mut best_idx = 0u64;
        let mut best_err = i32::MAX;
        for (pi, &cand) in pal.iter().enumerate() {
            let err = (p[3] as i32 - cand as i32).abs();
            if err < best_err {
                best_err = err;
                best_idx = pi as u64;
            }
        }
        bits |= best_idx << (i * 3);
    }

    let mut out = [0u8; 8];
    out[0] = a0;
    out[1] = a1;
    let b = bits.to_le_bytes();
    out[2..8].copy_from_slice(&b[0..6]);
    out
}

fn extract_block4x4(img: &RgbaImage, bx: u32, by: u32) -> [[u8; 4]; 16] {
    let w = img.width();
    let h = img.height();
    let raw = img.as_raw();
    let mut block = [[0u8; 4]; 16];
    for py in 0..4u32 {
        let y = (by * 4 + py).min(h - 1);
        for px in 0..4u32 {
            let x = (bx * 4 + px).min(w - 1);
            let off = ((y * w + x) * 4) as usize;
            block[(py * 4 + px) as usize] = [raw[off], raw[off + 1], raw[off + 2], raw[off + 3]];
        }
    }
    block
}

fn downsample_box2x2(src: &RgbaImage) -> RgbaImage {
    let sw = src.width();
    let sh = src.height();
    let dw = (sw / 2).max(1);
    let dh = (sh / 2).max(1);
    let sraw = src.as_raw();
    let mut draw = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let y0 = (y * 2).min(sh - 1);
        let y1 = (y * 2 + 1).min(sh - 1);
        for x in 0..dw {
            let x0 = (x * 2).min(sw - 1);
            let x1 = (x * 2 + 1).min(sw - 1);
            let p00 = ((y0 * sw + x0) * 4) as usize;
            let p10 = ((y0 * sw + x1) * 4) as usize;
            let p01 = ((y1 * sw + x0) * 4) as usize;
            let p11 = ((y1 * sw + x1) * 4) as usize;
            let dst = ((y * dw + x) * 4) as usize;
            for c in 0..4 {
                let sum = sraw[p00 + c] as u32
                    + sraw[p10 + c] as u32
                    + sraw[p01 + c] as u32
                    + sraw[p11 + c] as u32;
                draw[dst + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    RgbaImage::from_raw(dw, dh, draw).expect("valid downsample buffer")
}

/// Encodes an `RgbaImage` to `GXT1` (choosing BC1 for opaque, BC3 for translucent when >= 16x16,
/// or RGBA8 for tiny UI sprites) with full mipmap chain.
pub fn encode_rgba_to_gxt1(img: &RgbaImage, prefer_bc: bool) -> Result<Vec<u8>> {
    let w = img.width();
    let h = img.height();
    let has_alpha = img.as_raw().chunks_exact(4).any(|p| p[3] < 255);
    let use_bc = prefer_bc && w >= 16 && h >= 16;
    let format = if !use_bc {
        0u32
    } else if has_alpha {
        3u32 // BC3
    } else {
        1u32 // BC1
    };

    let mut mips = 1u32;
    if use_bc {
        let mut mw = w;
        let mut mh = h;
        while (mw > 1 || mh > 1) && mips < 14 {
            mw = (mw / 2).max(1);
            mh = (mh / 2).max(1);
            mips += 1;
        }
    }

    let mut payload = Vec::with_capacity(gxt1_expected_bytes(format, w, h, mips));
    let mut cur = img.clone();
    for level in 0..mips {
        if format == 0 {
            payload.extend_from_slice(cur.as_raw());
        } else {
            let bw = cur.width().div_ceil(4);
            let bh = cur.height().div_ceil(4);
            for by in 0..bh {
                for bx in 0..bw {
                    let block = extract_block4x4(&cur, bx, by);
                    if format == 3 {
                        payload.extend_from_slice(&compress_bc3_alpha_block(&block));
                    }
                    payload.extend_from_slice(&compress_bc1_block(&block));
                }
            }
        }
        if level + 1 < mips {
            cur = downsample_box2x2(&cur);
        }
    }
    encode_gxt1(format, w, h, mips, has_alpha, &payload)
}

/// Computes the exact 16-hex-char content hash used by `tools/wiiu_port/convert_textures.py`.
pub fn compute_openbr_tex_hash16(img: &RgbaImage, filename_hint: &str) -> String {
    let low = filename_hint.to_ascii_lowercase();
    let fullscreen_hints = ["splash", "ratchet 1080", "stars"];
    let high_res_hints = [
        "logo",
        "title_buckshot",
        "klubnika",
        "gear",
        "cr white",
        "critical",
        "reflex",
    ];
    let max_dim: u32 = if fullscreen_hints.iter().any(|h| low.contains(h)) {
        1920
    } else if high_res_hints.iter().any(|h| low.contains(h)) {
        1024
    } else {
        256
    };

    let resized = if img.width().max(img.height()) > max_dim {
        DynamicImage::ImageRgba8(img.clone())
            .resize(max_dim, max_dim, FilterType::Lanczos3)
            .to_rgba8()
    } else {
        img.clone()
    };

    let mut hasher = Sha256::new();
    hasher.update(format!("{}x{}", resized.width(), resized.height()).as_bytes());
    hasher.update(resized.as_raw());
    let digest = hex::encode(hasher.finalize());
    digest[..16].to_string()
}

/// Encodes an uncompressed bottom-left TGA 2.0 image with `TRUEVISION-XFILE.\0` footer
/// (exact match for Wii U `meta/{iconTex,bootTvTex,bootDrcTex}.tga` and `avatars/*.tga`).
pub fn encode_tga2(img: &RgbaImage, width: u32, height: u32, alpha: bool, cover: bool) -> Vec<u8> {
    let resized = if img.width() == width && img.height() == height {
        img.clone()
    } else if cover {
        resize_cover(img, width, height)
    } else {
        DynamicImage::ImageRgba8(img.clone())
            .resize_exact(width, height, FilterType::Lanczos3)
            .to_rgba8()
    };

    let bpp: u8 = if alpha { 32 } else { 24 };
    let desc: u8 = if alpha { 8 } else { 0 };
    let mut out = Vec::with_capacity(
        18 + (width as usize) * (height as usize) * (bpp as usize / 8) + 26,
    );
    out.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&(width as u16).to_le_bytes());
    out.extend_from_slice(&(height as u16).to_le_bytes());
    out.push(bpp);
    out.push(desc);

    let raw = resized.as_raw();
    // Bottom-left origin (write rows bottom to top)
    for y in (0..height).rev() {
        for x in 0..width {
            let off = ((y * width + x) * 4) as usize;
            out.push(raw[off + 2]); // B
            out.push(raw[off + 1]); // G
            out.push(raw[off]); // R
            if alpha {
                out.push(raw[off + 3]); // A
            }
        }
    }
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(b"TRUEVISION-XFILE.\0");
    out
}

fn resize_cover(img: &RgbaImage, dst_w: u32, dst_h: u32) -> RgbaImage {
    let sw = img.width() as f64;
    let sh = img.height() as f64;
    let src_aspect = sw / sh;
    let dst_aspect = dst_w as f64 / dst_h as f64;
    let (crop_w, crop_h, left, top) = if src_aspect > dst_aspect {
        let cw = (sh * dst_aspect).round().clamp(1.0, sw) as u32;
        (cw, img.height(), (img.width() - cw) / 2, 0)
    } else {
        let ch = (sw / dst_aspect).round().clamp(1.0, sh) as u32;
        (img.width(), ch, 0, (img.height() - ch) / 2)
    };
    let sub = img.view(left, top, crop_w, crop_h).to_image();
    DynamicImage::ImageRgba8(sub)
        .resize_exact(dst_w, dst_h, FilterType::Lanczos3)
        .to_rgba8()
}

/// Encodes a 24-bit uncompressed Windows BMP (used for `content/ui/font.bmp` & fallback sprites).
pub fn encode_bmp24(img: &RgbaImage) -> Vec<u8> {
    let w = img.width() as usize;
    let h = img.height() as usize;
    let row_bytes = w * 3;
    let pad = (4 - (row_bytes % 4)) % 4;
    let pixel_size = (row_bytes + pad) * h;
    let file_size = 54 + pixel_size;

    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_size as u32).to_le_bytes());
    out.extend_from_slice(&3780u32.to_le_bytes());
    out.extend_from_slice(&3780u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let raw = img.as_raw();
    for y in (0..h).rev() {
        for x in 0..w {
            let off = (y * w + x) * 4;
            out.push(raw[off + 2]); // B
            out.push(raw[off + 1]); // G
            out.push(raw[off]); // R
        }
        out.resize(out.len() + pad, 0);
    }
    out
}

// ============================================================================
// Section 5: Pure-Rust Font Atlas Pipeline (`OBR8` + `.fontatlas` + `font.bmp`)
// ============================================================================

/// Exact match for `UIRenderer::sanitizeFontKey` (`ports/wiiu/src/ui/ui_renderer.h:552-572`).
pub fn sanitize_font_key(font_path: &str, font_size: u32) -> String {
    let mut stem = font_path.replace('\\', "/");
    if let Some(s) = stem.strip_prefix("res://") {
        stem = s.to_string();
    }
    if let Some(dot) = stem.rfind('.') {
        stem.truncate(dot);
    }
    let mut clean = String::with_capacity(stem.len());
    let mut prev_us = false;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            clean.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !prev_us {
            clean.push('_');
            prev_us = true;
        }
    }
    let trimmed = clean.trim_matches('_');
    format!("{trimmed}__{font_size}")
}

/// Rasterizes a font + fallback chain into exact `OBR8` big-endian alpha atlas + `.fontatlas` v1.
pub fn build_font_atlas_obr8(
    fonts: &[(&str, &Font)],
    font_size: u32,
    chars: &[char],
) -> Result<(Vec<u8>, Vec<u8>)> {
    ensure!(!fonts.is_empty(), "At least one font required");
    let px = font_size as f32;
    let primary = fonts[0].1;
    let line_metrics = primary.horizontal_line_metrics(px);
    let ascent = line_metrics
        .map(|m| m.ascent.ceil() as i32)
        .unwrap_or(font_size as i32);
    let descent = line_metrics
        .map(|m| (-m.descent).ceil().max(0.0) as i32)
        .unwrap_or((font_size / 4) as i32);
    let line_height = (ascent + descent + 4).max(1);
    let baseline = 2 + ascent;

    struct GlyphEntry {
        cp: u32,
        w: u32,
        h: u32,
        advance: f32,
        bearing_x: i32,
        bearing_y: i32,
        bitmap_idx: Option<usize>,
        source_name: String,
    }

    let mut unique_bitmaps: Vec<(u32, u32, Vec<u8>)> = Vec::new();
    let mut dedup: HashMap<[u8; 32], usize> = HashMap::new();
    let mut glyphs: Vec<GlyphEntry> = Vec::with_capacity(chars.len());

    let mut seen_cp = HashSet::new();
    for &ch in chars {
        let cp = ch as u32;
        if !seen_cp.insert(cp) {
            continue;
        }
        // Pick first font in fallback chain that has a glyph for `ch`
        let (src_name, chosen) = fonts
            .iter()
            .find(|(_, f)| f.lookup_glyph_index(ch) != 0)
            .copied()
            .unwrap_or(fonts[0]);

        let (metrics, bitmap) = chosen.rasterize(ch, px);
        let w = metrics.width as u32;
        let h = metrics.height as u32;
        let bearing_x = metrics.xmin;
        let bearing_y = metrics.ymin + metrics.height as i32;

        let bitmap_idx = if w > 0 && h > 0 {
            let mut hasher = Sha256::new();
            hasher.update(w.to_be_bytes());
            hasher.update(h.to_be_bytes());
            hasher.update(&bitmap);
            let key: [u8; 32] = hasher.finalize().into();
            let idx = *dedup.entry(key).or_insert_with(|| {
                let idx = unique_bitmaps.len();
                unique_bitmaps.push((w, h, bitmap));
                idx
            });
            Some(idx)
        } else {
            None
        };

        glyphs.push(GlyphEntry {
            cp,
            w,
            h,
            advance: metrics.advance_width,
            bearing_x,
            bearing_y,
            bitmap_idx,
            source_name: src_name.to_string(),
        });
    }

    // Shelf-pack unique bitmaps into POT width in 256..=2048 with 2px padding
    let pad = 2u32;
    let total_area: u64 = unique_bitmaps
        .iter()
        .map(|(w, h, _)| (*w as u64 + pad as u64) * (*h as u64 + pad as u64))
        .sum();
    let mut atlas_w = 256u32;
    while atlas_w < 2048 && (atlas_w as u64) * (atlas_w as u64) < total_area * 5 / 4 {
        atlas_w *= 2;
    }

    let mut placements = vec![(0u32, 0u32); unique_bitmaps.len()];
    let mut order: Vec<usize> = (0..unique_bitmaps.len()).collect();
    order.sort_by(|&a, &b| unique_bitmaps[b].1.cmp(&unique_bitmaps[a].1));

    let mut cx = pad;
    let mut cy = pad;
    let mut row_h = 0u32;
    for idx in order {
        let (gw, gh, _) = &unique_bitmaps[idx];
        if cx + *gw + pad > atlas_w {
            cx = pad;
            cy += row_h + pad;
            row_h = 0;
        }
        placements[idx] = (cx, cy);
        cx += *gw + pad;
        row_h = row_h.max(*gh);
    }
    let atlas_h = (cy + row_h + pad).next_power_of_two().clamp(16, 8192);

    let mut pixels = vec![0u8; (atlas_w as usize) * (atlas_h as usize)];
    for (idx, (gw, gh, bmp)) in unique_bitmaps.iter().enumerate() {
        let (px0, py0) = placements[idx];
        for y in 0..*gh {
            let dst_off = ((py0 + y) * atlas_w + px0) as usize;
            let src_off = (y * *gw) as usize;
            pixels[dst_off..dst_off + *gw as usize]
                .copy_from_slice(&bmp[src_off..src_off + *gw as usize]);
        }
    }

    // OBR8 binary header + pixels
    let mut obr8 = Vec::with_capacity(12 + pixels.len());
    obr8.extend_from_slice(OBR8_MAGIC);
    obr8.extend_from_slice(&atlas_w.to_be_bytes());
    obr8.extend_from_slice(&atlas_h.to_be_bytes());
    obr8.extend_from_slice(&pixels);

    // .fontatlas v1 text
    let mut txt = String::with_capacity(glyphs.len() * 48);
    txt.push_str("font_atlas 1\n");
    txt.push_str(&format!("line_height {line_height}\n"));
    txt.push_str(&format!("baseline {baseline}\n"));
    for g in &glyphs {
        let (x, y) = g.bitmap_idx.map(|i| placements[i]).unwrap_or((0, 0));
        txt.push_str(&format!(
            "glyph {} {} {} {} {} {:.6} {} {}\n",
            g.cp, x, y, g.w, g.h, g.advance, g.bearing_x, g.bearing_y
        ));
        txt.push_str(&format!("glyph_source {} {}\n", g.cp, g.source_name));
    }

    Ok((txt.into_bytes(), obr8))
}

/// Generates the 128x128 24-bit RGB fallback bitmap font (`content/ui/font.bmp`)
/// from the user's `DOTMATRI.TTF` (16x16 grid of 8x8 CP1252 cells on magenta `#FF00FF`).
pub fn generate_bitmap_font_bmp(ttf_bytes: &[u8]) -> Result<Vec<u8>> {
    let font = Font::from_bytes(ttf_bytes, FontSettings::default())
        .map_err(|e| anyhow!("Invalid TTF for font.bmp: {e}"))?;
    let mut img = RgbaImage::from_pixel(128, 128, Rgba([255, 0, 255, 255]));
    for code in 32u8..=126u8 {
        let ch = code as char;
        if ch.is_whitespace() {
            continue;
        }
        let col = (code as u32) % 16;
        let row = (code as u32) / 16;
        let x0 = col * 8;
        let y0 = row * 8;
        let (metrics, bitmap) = font.rasterize(ch, 8.0);
        let ox = ((8i32 - metrics.width as i32) / 2).max(0) as u32;
        let oy = ((8i32 - metrics.height as i32) / 2).max(0) as u32;
        for gy in 0..metrics.height {
            for gx in 0..metrics.width {
                let a = bitmap[gy * metrics.width + gx];
                if a >= 64 {
                    let px = x0 + ox + gx as u32;
                    let py = y0 + oy + gy as u32;
                    if px < x0 + 8 && py < y0 + 8 && px < 128 && py < 128 {
                        img.put_pixel(px, py, Rgba([255, 255, 255, 255]));
                    }
                }
            }
        }
    }
    Ok(encode_bmp24(&img))
}

// ============================================================================
// Section 6: Pure-Rust Localization Pipeline (`BRLOC1` Little-Endian)
// ============================================================================

/// RFC-4180 multi-line CSV parser (exact match for Python `csv.DictReader` + `utf-8-sig`,
/// preserving embedded `\n` line breaks inside quoted dialogue cells!).
pub fn parse_localization_csv(raw: &[u8]) -> Result<(Vec<String>, Vec<BTreeMap<String, String>>)> {
    let text = std::str::from_utf8(raw).context("Localization CSV is not valid UTF-8")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bytes = text.as_bytes();

    let mut records: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if in_quotes {
            if b == b'"' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                    field.push('"');
                    i += 2;
                } else {
                    in_quotes = false;
                    i += 1;
                }
            } else if b == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                // Python newline="" + open() translates CRLF to LF inside quoted strings when text-mode reads
                field.push('\n');
                i += 2;
            } else {
                let ch = text[i..].chars().next().unwrap();
                field.push(ch);
                i += ch.len_utf8();
            }
        } else {
            match b {
                b'"' if field.is_empty() => {
                    in_quotes = true;
                    i += 1;
                }
                b',' => {
                    row.push(std::mem::take(&mut field));
                    i += 1;
                }
                b'\r' => {
                    row.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut row));
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'\n' {
                        i += 1;
                    }
                }
                b'\n' => {
                    row.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut row));
                    i += 1;
                }
                _ => {
                    let ch = text[i..].chars().next().unwrap();
                    field.push(ch);
                    i += ch.len_utf8();
                }
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        records.push(row);
    }

    ensure!(!records.is_empty(), "Empty localization CSV");
    let headers = records.remove(0);
    let mut rows = Vec::with_capacity(records.len());
    for rec in records {
        if rec.is_empty() || (rec.len() == 1 && rec[0].is_empty()) {
            continue;
        }
        let mut map = BTreeMap::new();
        for (idx, h) in headers.iter().enumerate() {
            let val = rec.get(idx).cloned().unwrap_or_default();
            map.insert(h.clone(), val);
        }
        rows.push(map);
    }
    Ok((headers, rows))
}

/// Encodes `(key, value)` pairs into exact `BRLOC1` little-endian `.loc` bytes!
pub fn encode_brloc1(entries: &[(String, String)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(10 + entries.len() * 48);
    out.extend_from_slice(BRLOC1_MAGIC);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (k, v) in entries {
        let kb = k.as_bytes();
        let vb = v.as_bytes();
        out.extend_from_slice(&(kb.len() as u32).to_le_bytes());
        out.extend_from_slice(kb);
        out.extend_from_slice(&(vb.len() as u32).to_le_bytes());
        out.extend_from_slice(vb);
    }
    out
}

/// Exports merged 17-locale `BRLOC1` `.loc` files from CSVs (exact insertion order +
/// clean Wii U `VIBRATION` override if absent — 100% BIT-EXACT SHA-256 match with Build 127 v55!).
pub fn export_localization_from_csvs(
    csv_files: &[&[u8]],
    inject_vibration_override: bool,
) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut locales: Vec<String> = Vec::new();
    let mut row_order: Vec<String> = Vec::new();
    let mut merged: HashMap<String, HashMap<String, String>> = HashMap::new();

    for raw in csv_files {
        let (headers, rows) = parse_localization_csv(raw)?;
        for h in &headers {
            if h != "key" && !locales.contains(h) {
                locales.push(h.clone());
            }
        }
        for row in rows {
            let key = row.get("key").cloned().unwrap_or_default();
            if key.is_empty() {
                continue;
            }
            if !merged.contains_key(&key) {
                row_order.push(key.clone());
            }
            let entry = merged.entry(key).or_default();
            for (k, v) in row {
                entry.insert(k, v);
            }
        }
    }

    if inject_vibration_override && !merged.contains_key("VIBRATION") {
        let vib = wiiu_vibration_translations();
        row_order.push("VIBRATION".to_string());
        let mut map = HashMap::new();
        map.insert("key".to_string(), "VIBRATION".to_string());
        for (loc, val) in vib {
            map.insert(loc.to_string(), val.to_string());
        }
        merged.insert("VIBRATION".to_string(), map);
    }

    let mut out = BTreeMap::new();
    for locale in &locales {
        let mut pairs = Vec::with_capacity(row_order.len());
        for key in &row_order {
            let row = &merged[key];
            let val = row
                .get(locale)
                .filter(|s| !s.is_empty())
                .or_else(|| row.get("EN").filter(|s| !s.is_empty()))
                .unwrap_or(key);
            pairs.push((key.clone(), val.clone()));
        }
        out.insert(format!("{locale}.loc"), encode_brloc1(&pairs));
    }
    Ok(out)
}

// ============================================================================
// Section 7: Pure-Rust `.mesh`, `SKN1`, and `OBPK v2` (LZ4) Pack Writer & Reader
// ============================================================================

/// 36-byte big-endian vertex matching `ports/wiiu/src/content/mesh_loader.cpp` (`sizeof(Vertex) == 36`).
#[derive(Debug, Clone, Copy)]
pub struct WiiuMeshVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    pub color: [u8; 4],
}

/// Encodes a Wii U `.mesh` binary (Big-Endian, 32-byte header + 36B vertices + u16 indices + NUL texture).
pub fn encode_wiiu_mesh(
    vertices: &[WiiuMeshVertex],
    indices: &[u16],
    texture_name: &str,
) -> Result<Vec<u8>> {
    ensure!(
        !vertices.is_empty() && vertices.len() <= 65535,
        "Mesh vertex count {} out of range 1..=65535",
        vertices.len()
    );
    let mut aabb_min = [f32::INFINITY; 3];
    let mut aabb_max = [f32::NEG_INFINITY; 3];
    for v in vertices {
        for c in 0..3 {
            aabb_min[c] = aabb_min[c].min(v.pos[c]);
            aabb_max[c] = aabb_max[c].max(v.pos[c]);
        }
    }
    let tex_bytes = texture_name.as_bytes();
    let mut out = Vec::with_capacity(32 + vertices.len() * 36 + indices.len() * 2 + tex_bytes.len() + 1);
    out.extend_from_slice(&(vertices.len() as u32).to_be_bytes());
    out.extend_from_slice(&(indices.len() as u32).to_be_bytes());
    for c in aabb_min {
        out.extend_from_slice(&c.to_be_bytes());
    }
    for c in aabb_max {
        out.extend_from_slice(&c.to_be_bytes());
    }
    for v in vertices {
        for p in v.pos {
            out.extend_from_slice(&p.to_be_bytes());
        }
        for u in v.uv {
            out.extend_from_slice(&u.to_be_bytes());
        }
        for n in v.normal {
            out.extend_from_slice(&n.to_be_bytes());
        }
        out.extend_from_slice(&v.color);
    }
    for &idx in indices {
        out.extend_from_slice(&idx.to_be_bytes());
    }
    out.extend_from_slice(tex_bytes);
    out.push(0);
    Ok(out)
}

/// Encodes a Wii U `SKN1` skinned mesh binary (Big-Endian, 4 or 8 bone influences per vertex).
pub fn encode_wiiu_skin_skn1(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    bones: &[u16],
    weights: &[f32],
    influences: u32,
) -> Result<Vec<u8>> {
    ensure!(influences == 4 || influences == 8, "SKN1 influences must be 4 or 8");
    let vcount = positions.len();
    ensure!(vcount >= 1 && vcount <= 65535, "SKN1 vertex count out of range");
    let inf = influences as usize;
    ensure!(bones.len() == vcount * inf && weights.len() == vcount * inf);

    let mut out = Vec::with_capacity(12 + vcount * (32 + 6 * inf));
    out.extend_from_slice(SKN1_MAGIC);
    out.extend_from_slice(&(vcount as u32).to_be_bytes());
    out.extend_from_slice(&influences.to_be_bytes());
    for i in 0..vcount {
        let p = positions[i];
        let n = normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
        let uv = uvs.get(i).copied().unwrap_or([0.0, 0.0]);
        for c in p {
            out.extend_from_slice(&c.to_be_bytes());
        }
        for c in n {
            out.extend_from_slice(&c.to_be_bytes());
        }
        for c in uv {
            out.extend_from_slice(&c.to_be_bytes());
        }
        for k in 0..inf {
            out.extend_from_slice(&bones[i * inf + k].to_be_bytes());
            out.extend_from_slice(&weights[i * inf + k].to_be_bytes());
        }
    }
    Ok(out)
}

/// Pure-Rust GLB (glTF 2.0 Binary) mesh extractor -> Wii U `.mesh` binaries!
pub fn convert_glb_to_wiiu_meshes(glb: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    ensure!(glb.len() >= 20 && &glb[0..4] == b"glTF", "Invalid GLB magic");
    let version = u32::from_le_bytes(glb[4..8].try_into()?);
    ensure!(version == 2, "Expected glTF 2.0 binary");

    let mut pos = 12usize;
    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk: Option<&[u8]> = None;
    while pos + 8 <= glb.len() {
        let clen = u32::from_le_bytes(glb[pos..pos + 4].try_into()?) as usize;
        let ctype = &glb[pos + 4..pos + 8];
        pos += 8;
        ensure!(pos + clen <= glb.len(), "Truncated GLB chunk");
        if ctype == b"JSON" {
            json_chunk = Some(&glb[pos..pos + clen]);
        } else if ctype == b"BIN\0" {
            bin_chunk = Some(&glb[pos..pos + clen]);
        }
        pos += clen;
    }

    let jbytes = json_chunk.context("GLB missing JSON chunk")?;
    let bin = bin_chunk.unwrap_or(&[]);
    let root: serde_json::Value = serde_json::from_slice(jbytes)?;
    let accessors = root.get("accessors").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let views = root.get("bufferViews").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let meshes = root.get("meshes").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let read_accessor_f32 = |acc_idx: usize, comps: usize| -> Result<Vec<f32>> {
        let acc = accessors.get(acc_idx).context("Invalid accessor index")?;
        let bv_idx = acc.get("bufferView").and_then(|v| v.as_u64()).context("Missing bufferView")? as usize;
        let count = acc.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let bv = views.get(bv_idx).context("Invalid bufferView index")?;
        let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let stride = bv.get("byteStride").and_then(|v| v.as_u64()).map(|s| s as usize).unwrap_or(comps * 4);
        let mut out = Vec::with_capacity(count * comps);
        for i in 0..count {
            let base = bv_off + acc_off + i * stride;
            ensure!(base + comps * 4 <= bin.len(), "GLB accessor out of bounds");
            for c in 0..comps {
                let off = base + c * 4;
                out.push(f32::from_le_bytes(bin[off..off + 4].try_into()?));
            }
        }
        Ok(out)
    };

    let read_indices = |acc_idx: usize| -> Result<Vec<u32>> {
        let acc = accessors.get(acc_idx).context("Invalid index accessor")?;
        let bv_idx = acc.get("bufferView").and_then(|v| v.as_u64()).context("Missing index bufferView")? as usize;
        let count = acc.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let comp_type = acc.get("componentType").and_then(|v| v.as_u64()).unwrap_or(5123);
        let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let bv = views.get(bv_idx).context("Invalid index bufferView")?;
        let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let base = bv_off + acc_off;
        let mut out = Vec::with_capacity(count);
        match comp_type {
            5121 => {
                ensure!(base + count <= bin.len());
                for &b in &bin[base..base + count] {
                    out.push(b as u32);
                }
            }
            5123 => {
                ensure!(base + count * 2 <= bin.len());
                for c in bin[base..base + count * 2].chunks_exact(2) {
                    out.push(u16::from_le_bytes([c[0], c[1]]) as u32);
                }
            }
            5125 => {
                ensure!(base + count * 4 <= bin.len());
                for c in bin[base..base + count * 4].chunks_exact(4) {
                    out.push(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                }
            }
            other => bail!("Unsupported GLB index componentType {other}"),
        }
        Ok(out)
    };

    let mut outputs = Vec::new();
    for (mi, mesh) in meshes.iter().enumerate() {
        let mname = mesh
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("mesh");
        let prims = mesh.get("primitives").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for (pi, prim) in prims.iter().enumerate() {
            let attrs = match prim.get("attributes").and_then(|v| v.as_object()) {
                Some(a) => a,
                None => continue,
            };
            let Some(pos_idx) = attrs.get("POSITION").and_then(|v| v.as_u64()) else {
                continue;
            };
            let pos_raw = read_accessor_f32(pos_idx as usize, 3)?;
            let vcount = pos_raw.len() / 3;
            if vcount == 0 {
                continue;
            }
            let norm_raw = attrs
                .get("NORMAL")
                .and_then(|v| v.as_u64())
                .and_then(|i| read_accessor_f32(i as usize, 3).ok());
            let uv_raw = attrs
                .get("TEXCOORD_0")
                .and_then(|v| v.as_u64())
                .and_then(|i| read_accessor_f32(i as usize, 2).ok());
            let indices_u32 = prim
                .get("indices")
                .and_then(|v| v.as_u64())
                .and_then(|i| read_indices(i as usize).ok())
                .unwrap_or_else(|| (0..vcount as u32).collect());

            let all_verts: Vec<WiiuMeshVertex> = (0..vcount)
                .map(|i| WiiuMeshVertex {
                    pos: [pos_raw[i * 3], pos_raw[i * 3 + 1], pos_raw[i * 3 + 2]],
                    uv: uv_raw
                        .as_ref()
                        .and_then(|u| Some([*u.get(i * 2)?, *u.get(i * 2 + 1)?]))
                        .unwrap_or([0.0, 0.0]),
                    normal: norm_raw
                        .as_ref()
                        .and_then(|n| Some([*n.get(i * 3)?, *n.get(i * 3 + 1)?, *n.get(i * 3 + 2)?]))
                        .unwrap_or([0.0, 1.0, 0.0]),
                    color: [255, 255, 255, 255],
                })
                .collect();

            if all_verts.len() <= 65535 && indices_u32.iter().all(|&x| x <= 65535) {
                let idx16: Vec<u16> = indices_u32.iter().map(|&x| x as u16).collect();
                let encoded = encode_wiiu_mesh(&all_verts, &idx16, "")?;
                outputs.push((format!("{mname}_m{mi:02}_s{pi:02}.mesh"), encoded));
            } else {
                // Split >65535 vertices into chunks of <= 65532 vertices (triangle-aligned)
                let mut part = 0usize;
                let mut cur_verts: Vec<WiiuMeshVertex> = Vec::new();
                let mut cur_idx: Vec<u16> = Vec::new();
                let mut remap: HashMap<u32, u16> = HashMap::new();
                for tri in indices_u32.chunks_exact(3) {
                    if cur_verts.len() + 3 > 65535 {
                        let encoded = encode_wiiu_mesh(&cur_verts, &cur_idx, "")?;
                        outputs.push((
                            format!("{mname}_m{mi:02}_s{pi:02}_p{part:02}.mesh"),
                            encoded,
                        ));
                        part += 1;
                        cur_verts.clear();
                        cur_idx.clear();
                        remap.clear();
                    }
                    for &old_v in tri {
                        let new_i = *remap.entry(old_v).or_insert_with(|| {
                            let ni = cur_verts.len() as u16;
                            cur_verts.push(all_verts[old_v as usize]);
                            ni
                        });
                        cur_idx.push(new_i);
                    }
                }
                if !cur_verts.is_empty() {
                    let encoded = encode_wiiu_mesh(&cur_verts, &cur_idx, "")?;
                    outputs.push((
                        format!("{mname}_m{mi:02}_s{pi:02}_p{part:02}.mesh"),
                        encoded,
                    ));
                }
            }
        }
    }
    Ok(outputs)
}

/// Entry descriptor for building an `OBPK v2` asset pack with Wii U FSA locality ordering.
pub struct ObpkBuildItem {
    pub key: String,
    pub bucket: u8,
    pub phase: u8,
    pub data: Vec<u8>,
    pub try_lz4: bool,
}

/// Writes an exact `OBPK v2` big-endian asset pack (`textures.pack`, `meshes.pack`,
/// `skins.pack`, `fonts.pack`) with raw LZ4 blocks, 4-byte alignment, 96% size threshold,
/// and mandatory round-trip `decompress` + byte-equality verification matching `asset_pack.h`!
pub fn write_obpk_v2(mut items: Vec<ObpkBuildItem>) -> Result<Vec<u8>> {
    // Sort by (bucket, phase, key) for sequential 512 KiB FSA read-ahead on Wii U
    items.sort_by(|a, b| {
        (a.bucket, a.phase, a.key.as_str()).cmp(&(b.bucket, b.phase, b.key.as_str()))
    });

    // Compress payloads in parallel with mandatory round-trip check
    let prepared: Vec<(String, Vec<u8>, u32)> = items
        .into_par_iter()
        .map(|item| -> Result<(String, Vec<u8>, u32)> {
            let raw = item.data;
            if item.try_lz4 && raw.len() >= 32 && raw.len() <= OBPK_MAX_LZ4_RAW {
                let comp = lz4_flex::block::compress(&raw);
                if 4 + comp.len() <= (raw.len() * 96) / 100 {
                    // Mandatory round-trip verification (exact parity with lz4_pack_helper.cpp)
                    let rt = lz4_flex::block::decompress(&comp, raw.len())
                        .with_context(|| format!("LZ4 round-trip failed for '{}'", item.key))?;
                    ensure!(rt == raw, "LZ4 round-trip mismatch for '{}'", item.key);
                    let mut payload = Vec::with_capacity(4 + comp.len());
                    payload.extend_from_slice(&(raw.len() as u32).to_be_bytes());
                    payload.extend_from_slice(&comp);
                    return Ok((item.key, payload, OBPK_FLAG_LZ4));
                }
            }
            Ok((item.key, raw, 0u32))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut name_table = Vec::<u8>::new();
    let mut name_spans = Vec::with_capacity(prepared.len());
    for (key, _, _) in &prepared {
        let off = name_table.len() as u32;
        let len = key.len() as u32;
        name_table.extend_from_slice(key.as_bytes());
        name_table.push(0);
        name_spans.push((off, len));
    }

    let header_and_toc = 16 + prepared.len() * 24 + name_table.len();
    let mut data_cursor = (header_and_toc + (OBPK_ALIGN - 1)) & !(OBPK_ALIGN - 1);
    let mut data_offsets = Vec::with_capacity(prepared.len());
    for (_, payload, _) in &prepared {
        data_offsets.push(data_cursor as u64);
        data_cursor = (data_cursor + payload.len() + (OBPK_ALIGN - 1)) & !(OBPK_ALIGN - 1);
    }
    ensure!(
        data_cursor <= OBPK_MAX_PACK_BYTES,
        "OBPK pack exceeds 2 GiB Wii U fseek limit ({data_cursor} bytes)"
    );

    let mut out = Vec::with_capacity(data_cursor);
    out.extend_from_slice(OBPK_MAGIC);
    out.extend_from_slice(&OBPK_VERSION.to_be_bytes());
    out.extend_from_slice(&(prepared.len() as u32).to_be_bytes());
    out.extend_from_slice(&(name_table.len() as u32).to_be_bytes());

    for (i, (_, payload, flags)) in prepared.iter().enumerate() {
        let (noff, nlen) = name_spans[i];
        out.extend_from_slice(&noff.to_be_bytes());
        out.extend_from_slice(&nlen.to_be_bytes());
        out.extend_from_slice(&data_offsets[i].to_be_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&flags.to_be_bytes());
    }
    out.extend_from_slice(&name_table);

    for (i, (_, payload, _)) in prepared.iter().enumerate() {
        let target_off = data_offsets[i] as usize;
        if out.len() < target_off {
            out.resize(target_off, 0);
        }
        out.extend_from_slice(payload);
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct ObpkEntryInfo {
    pub key: String,
    pub data_offset: u64,
    pub data_size: u32,
    pub flags: u32,
}

/// Pure-Rust `OBPK v1/v2` reader & LZ4 verifier (verified against live Build 127 `.pack` files!).
pub struct ObpkReader {
    path: PathBuf,
    pub version: u32,
    pub entries: Vec<ObpkEntryInfo>,
    index: HashMap<String, usize>,
}

impl ObpkReader {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path).with_context(|| format!("Failed to open {}", path.display()))?;
        let mut hdr = [0u8; 16];
        f.read_exact(&mut hdr)?;
        ensure!(&hdr[0..4] == OBPK_MAGIC, "Invalid OBPK magic");
        let version = u32::from_be_bytes(hdr[4..8].try_into()?);
        ensure!(version == 1 || version == 2, "Unsupported OBPK version {version}");
        let count = u32::from_be_bytes(hdr[8..12].try_into()?) as usize;
        let names_len = u32::from_be_bytes(hdr[12..16].try_into()?) as usize;
        ensure!(count <= 200_000 && names_len <= 64 * 1024 * 1024);

        let mut toc = vec![0u8; count * 24];
        f.read_exact(&mut toc)?;
        let mut names = vec![0u8; names_len];
        f.read_exact(&mut names)?;

        let mut entries = Vec::with_capacity(count);
        let mut index = HashMap::with_capacity(count);
        for i in 0..count {
            let b = &toc[i * 24..(i + 1) * 24];
            let noff = u32::from_be_bytes(b[0..4].try_into()?) as usize;
            let nlen = u32::from_be_bytes(b[4..8].try_into()?) as usize;
            let doff = u64::from_be_bytes(b[8..16].try_into()?);
            let dsz = u32::from_be_bytes(b[16..20].try_into()?);
            let flags = u32::from_be_bytes(b[20..24].try_into()?);
            ensure!(noff + nlen <= names.len(), "OBPK name span out of bounds");
            let key = String::from_utf8_lossy(&names[noff..noff + nlen]).into_owned();
            index.insert(key.to_ascii_lowercase(), entries.len());
            entries.push(ObpkEntryInfo {
                key,
                data_offset: doff,
                data_size: dsz,
                flags,
            });
        }
        Ok(Self {
            path: path.to_path_buf(),
            version,
            entries,
            index,
        })
    }

    pub fn read_entry(&self, key: &str) -> Result<Vec<u8>> {
        let &idx = self
            .index
            .get(&key.to_ascii_lowercase())
            .ok_or_else(|| anyhow!("OBPK entry not found: {key}"))?;
        let e = &self.entries[idx];
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(e.data_offset))?;
        let mut raw = vec![0u8; e.data_size as usize];
        f.read_exact(&mut raw)?;
        if (e.flags & OBPK_FLAG_LZ4) != 0 {
            ensure!(raw.len() >= 4, "OBPK LZ4 payload missing rawSize header");
            let raw_size = u32::from_be_bytes(raw[0..4].try_into()?) as usize;
            ensure!(raw_size <= OBPK_MAX_LZ4_RAW, "OBPK LZ4 rawSize exceeds limit");
            let dec = lz4_flex::block::decompress(&raw[4..], raw_size)
                .with_context(|| format!("OBPK LZ4 decompress failed for '{}'", e.key))?;
            ensure!(dec.len() == raw_size);
            Ok(dec)
        } else {
            Ok(raw)
        }
    }
}

// ============================================================================
// Section 8: Declarative Wii U Scene Override Engine (`menu.layout` / `mp_lobby`)
// ============================================================================

/// Applies clean declarative Wii U overrides onto an extracted text `.layout` buffer:
/// - Synthesizes Wii U `VIBRATION` controls (`text_env_filter` + `Checkbox_EnvFilter`) and
///   Wii U Port credits (`credits_main OpenBR`) in `scenes/menu.tscn` if building from vanilla PC `.pck`
/// - Removes 1503Dev OpenBR `Label_JoinGame` / `Label_Test` in `mp_lobby` if present
pub fn apply_wiiu_layout_text_overrides(scene_name: &str, layout_text: &str) -> String {
    let mut out = layout_text.to_string();
    if scene_name == "menu" {
        if !out.contains("Camera/dialogue UI/menu ui/options_audio video/text_env_filter") {
            out.push_str(
                "\n# Wii U BYOA declarative override: synthesize VIBRATION row (repurposed from OpenBR slot)\n\
                 ui_node \"Camera/dialogue UI/menu ui/options_audio video/text_env_filter\" Label \"VIBRATION\" -527.292 -156 650 39 0.574333 0.755696 650 0 2 26 \"fonts/fake receipt.otf\"\n\
                 ui_node \"Camera/dialogue UI/menu ui/options_audio video/Checkbox_EnvFilter\" Control \"\" 131 -155 24 24 1 1 0 0 0 0 \"\"\n\
                 ui_node \"Camera/dialogue UI/menu ui/options_audio video/Checkbox_EnvFilter/Button\" Button \"\" 0 0 24 24 1 1 0 0 0 0 \"\"\n\
                 ui_node \"Camera/dialogue UI/menu ui/options_audio video/Checkbox_EnvFilter/TextureRect_Icon\" TextureRect \"\" 0 0 24 24 1 1 0 0 0 0 \"misc/checkmark_active2.png\"\n",
            );
        }
        if !out.contains("credits_main OpenBR") {
            out.push_str(
                "ui_node \"Camera/dialogue UI/menu ui/credits/credits move parent/credits_main OpenBR\" Label \"Buckshot Roulette - Wii U Port\\nParhelio BYOA Build\\nUnofficial port.\" -294 -474 588 775 1 1 0 0 1 26 \"fonts/fake receipt.otf\"\n",
            );
        }
    } else if scene_name == "mp_lobby" {
        out = out
            .lines()
            .filter(|line| {
                !line.contains("ui parent_lobby home/Label_JoinGame")
                    && !line.contains("ui parent_lobby home/Label_Test")
            })
            .collect::<Vec<_>>()
            .join("\n");
        out.push('\n');
    }
    out
}

// ============================================================================
// Section 9: `BuckshotBuilder` (`ByoaBuilder` Implementation)
// ============================================================================

pub struct BuckshotBuilder;

impl BuckshotBuilder {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BuckshotBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ByoaBuilder for BuckshotBuilder {
    fn info(&self) -> ByoaGameInfo {
        ByoaGameInfo {
            id: BUCKSHOT_GAME_ID.to_string(),
            slug: "buckshot".to_string(),
            title: "Buckshot Roulette".to_string(),
            subtitle: "Build 127 v55 · Pure-Rust Asset Pipeline · Local 1v1 · 1080p CAS".to_string(),
            port_version: "Build 127 v55".to_string(),
            title_id: BUCKSHOT_TITLE_ID_HEX.to_string(),
            accent_hex: "#F87171".to_string(),
            supported_outputs: vec![OutputFormat::Wuhb, OutputFormat::Wup, OutputFormat::Decrypted],
            build_available: true,
            legal_source_hint:
                "Your legal PC copy of Buckshot Roulette (Steam / itch.io .pck, .exe, .app, folder, or .zip)"
                    .to_string(),
            accepted_formats_hint: "Steam/itch.io folder, .pck, .exe, .app, .zip, or Godot project"
                .to_string(),
            needs_secondary_input: true,
            secondary_input_hint: Some(
                "Optional locally compiled clean-room openbr_wiiu.rpx (Parhelio does not host transpiled RPX binaries)"
                    .to_string(),
            ),
            default_wuhb_filename: Some("BuckshotRoulette.wuhb".to_string()),
            default_wup_folder_name: Some("BuckshotRoulette_WiiU".to_string()),
            default_decrypted_folder_name: Some("BuckshotRoulette_WiiU-Decrypted".to_string()),
            legal_blockers: buckshot_legal_blockers(),
        }
    }

    fn inspect(
        &self,
        source: Arc<dyn VirtualSource>,
        ctx: &InspectContext<'_>,
    ) -> Result<Option<InputInspection>> {
        let Some(resolved) = resolve_buckshot_source(source.clone())? else {
            return Ok(None);
        };

        let user_rpx = find_user_supplied_rpx(ctx.extra_sources, ctx.extra_paths);
        let has_rpx = user_rpx.is_some();

        let edition = if resolved.has_multiplayer {
            if resolved.is_openbr_fork {
                "PC Multiplayer (OpenBR extracted project)"
            } else {
                "PC Multiplayer Update (Steam / itch.io)"
            }
        } else {
            "PC Single-Player (pre-Multiplayer)"
        };

        let mut warnings = Vec::new();
        if !resolved.has_multiplayer {
            warnings.push(
                "Detected Single-Player-only PC copy (no multiplayer/ folder). Local 1v1 Multiplayer scenes require the Steam Multiplayer update.".to_string(),
            );
        }
        if let Some(note) = &resolved.pck_container_note {
            warnings.push(note.clone());
        }

        let blockers = if has_rpx {
            vec![
                "6 PC-derived GX2 shaders (post/sky/VHS) are excluded from the hosted clean-room .ppack; clean-room GX2 shaders (22 pairs) will be applied.".to_string(),
            ]
        } else {
            buckshot_legal_blockers()
        };

        let (status, build_available, message, fix_hint) = if has_rpx {
            (
                InspectionStatus::Ready,
                true,
                format!(
                    "Verified legal Buckshot Roulette PC copy ({edition}): {} audio, {} textures, {} fonts, {} localization files + local RPX ready.",
                    resolved.audio_count,
                    resolved.texture_count,
                    resolved.font_count,
                    resolved.translation_count
                ),
                None,
            )
        } else {
            (
                InspectionStatus::NeedsExtraInput,
                false,
                format!(
                    "Verified legal Buckshot Roulette PC copy ({edition}): {} audio, {} textures, {} fonts, {} localization files. Asset conversion is 100% ready in pure Rust, but a locally compiled .rpx is required until the clean-room GDScript-VM RPX ships.",
                    resolved.audio_count,
                    resolved.texture_count,
                    resolved.font_count,
                    resolved.translation_count
                ),
                Some(
                    "Supply your locally compiled openbr_wiiu.rpx via Extra Input (Parhelio legally cannot host Build 127's transpiled RPX because 70.6% derives from copyrighted .gd scripts)."
                        .to_string(),
                ),
            )
        };

        Ok(Some(InputInspection {
            input_path: source.root_path().display().to_string(),
            input_kind: source.kind(),
            matched_game_id: Some(BUCKSHOT_GAME_ID.to_string()),
            matched_game_title: Some("Buckshot Roulette".to_string()),
            detected_version: Some(edition.to_string()),
            detected_region: Some("Region Free (PC)".to_string()),
            status,
            compatible: true,
            build_available,
            verified_sha256: None,
            message,
            fix_hint,
            warnings,
            legal_blockers: blockers,
            supported_outputs: vec![OutputFormat::Wuhb, OutputFormat::Wup, OutputFormat::Decrypted],
            estimated_output_bytes: Some(320 * 1024 * 1024),
            needs_patch_pack: true,
            patch_pack_name: Some(BUCKSHOT_CLEAN_PPACK_NAME.to_string()),
            patch_pack_size_bytes: Some(BUCKSHOT_CLEAN_PPACK_SIZE),
            extra_details: serde_json::json!({
                "layout": resolved.layout,
                "hasMultiplayer": resolved.has_multiplayer,
                "isOpenbrFork": resolved.is_openbr_fork,
                "audioCount": resolved.audio_count,
                "textureCount": resolved.texture_count,
                "fontCount": resolved.font_count,
                "translationCount": resolved.translation_count,
                "sceneCount": resolved.scene_count,
                "hasLocalRpx": has_rpx,
            }),
        }))
    }

    fn build(
        &self,
        source: Arc<dyn VirtualSource>,
        format: OutputFormat,
        ctx: &BuildContext<'_>,
    ) -> Result<BuiltArtifact> {
        ctx.check_cancelled()?;
        let total_steps = 8usize;

        ctx.emit(
            BUCKSHOT_GAME_ID,
            "inspecting",
            2.0,
            1,
            total_steps,
            0,
            0,
            "",
            "Verifying Buckshot Roulette PC copy...",
        );

        let resolved = resolve_buckshot_source(source)?
            .context("Selected input is not a valid Buckshot Roulette PC copy")?;

        let (rpx_label, rpx_payload) =
            find_user_supplied_rpx(ctx.extra_sources, ctx.extra_paths).ok_or_else(|| {
                anyhow!(
                    "Cannot complete Wii U packaging without a runtime .rpx. \
                     Build 127's openbr_wiiu.rpx contains 70.6% mechanically transpiled code from \
                     copyrighted .gd scripts and is legally excluded from Parhelio servers. \
                     Provide a locally built openbr_wiiu.rpx via Extra Input."
                )
            })?;

        // Step 2: Load clean-room `.ppack` (local override, verified cache, or R2/Cloud.ru mirrors)
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "downloading_patch",
            6.0,
            2,
            total_steps,
            0,
            BUCKSHOT_CLEAN_PPACK_SIZE,
            BUCKSHOT_CLEAN_PPACK_NAME,
            "Resolving clean-room Wii U shader & override pack...",
        );

        let ppack_opt = resolve_clean_buckshot_ppack(ctx)?;
        let stage_dir = ctx.work_dir.join("buckshot_stage");
        fs::create_dir_all(&stage_dir)?;

        let mut content_files: Vec<(String, EntryPayload)> = Vec::new();
        let mut warnings = Vec::new();

        // Overlay clean-room shaders & licenses from `.ppack` (if available)
        if let Some(ref pack) = ppack_opt {
            for op in &pack.manifest().operations {
                if let crate::byoa::patch::PatchOperation::OverlayClean {
                    pack_entry,
                    output_path,
                } = op
                {
                    if output_path.starts_with("content/") {
                        let bytes = pack.read_entry(pack_entry)?;
                        content_files.push((output_path.clone(), EntryPayload::from_bytes(bytes)));
                    }
                }
            }
        } else {
            warnings.push(
                "Clean-room .ppack not fetched offline; continuing with built-in clean XML metadata."
                    .to_string(),
            );
        }

        // Step 3: Localization -> `content/localization/*.loc` (BRLOC1 LE)
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            12.0,
            3,
            total_steps,
            0,
            0,
            "localization/*.loc",
            "Converting localization catalogs to BRLOC1...",
        );
        let loc_map = convert_all_localization(&resolved)?;
        let loc_count = loc_map.len();
        for (fname, bytes) in loc_map {
            content_files.push((
                format!("content/localization/{fname}"),
                EntryPayload::from_bytes(bytes),
            ));
        }

        // Extract `resources/default_gambling.json` if present
        if let Some(p) = resolved.source.find_path_ci("resources/default_gambling.json") {
            let bytes = resolved.source.read_file(&p)?;
            content_files.push((
                "content/resources/default_gambling.json".to_string(),
                EntryPayload::from_bytes(bytes),
            ));
        }

        // Step 4: Audio -> `content/assets/audio/**/*.wav` (Microsoft 4-bit IMA-ADPCM)
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            22.0,
            4,
            total_steps,
            0,
            0,
            "assets/audio/*.wav",
            "Transcoding audio to Wii U 4-bit IMA-ADPCM WAV (parallel)...",
        );
        let audio_dir = stage_dir.join("audio");
        fs::create_dir_all(&audio_dir)?;
        let (audio_entries, boot_sound_btsnd) =
            convert_all_audio(&resolved, &audio_dir, ctx)?;
        let audio_written = audio_entries.len();
        content_files.extend(audio_entries);

        // Step 5: Textures -> `content/assets/textures.pack` (`OBPK v2` LZ4 + `GXT1` BC1/BC3/RGBA8)
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            52.0,
            5,
            total_steps,
            0,
            0,
            "assets/textures.pack",
            "Converting textures to GXT1 (BC1/BC3/RGBA8) & packing OBPK v2...",
        );
        let (textures_pack_bytes, tex_count, icon_src_img, boot_src_img) =
            convert_all_textures_to_pack(&resolved, ctx)?;
        let tex_pack_path = stage_dir.join("textures.pack");
        fs::write(&tex_pack_path, &textures_pack_bytes)?;
        content_files.push((
            "content/assets/textures.pack".to_string(),
            EntryPayload::from_file(tex_pack_path)?,
        ));

        // Step 6: Fonts -> `content/assets/fonts.pack` (`OBPK v2` + `OBR8` + `.fontatlas`) & `content/ui/font.bmp`
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            72.0,
            6,
            total_steps,
            0,
            0,
            "assets/fonts.pack",
            "Rasterizing font atlases (OBR8 + .fontatlas)...",
        );
        let (fonts_pack_bytes, font_bmp_opt, font_atlas_count) =
            convert_fonts_to_pack(&resolved, ctx)?;
        if !fonts_pack_bytes.is_empty() {
            let fp = stage_dir.join("fonts.pack");
            fs::write(&fp, &fonts_pack_bytes)?;
            content_files.push((
                "content/assets/fonts.pack".to_string(),
                EntryPayload::from_file(fp)?,
            ));
        }
        if let Some(bmp) = font_bmp_opt {
            content_files.push((
                "content/ui/font.bmp".to_string(),
                EntryPayload::from_bytes(bmp),
            ));
        }

        // Step 7: Meshes -> `content/assets/meshes.pack` (`.glb` -> `.mesh` -> `OBPK v2`)
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            82.0,
            7,
            total_steps,
            0,
            0,
            "assets/meshes.pack",
            "Converting 3D meshes to Wii U big-endian .mesh & packing OBPK v2...",
        );
        let (meshes_pack_bytes, mesh_count) = convert_glb_meshes_to_pack(&resolved, ctx)?;
        if !meshes_pack_bytes.is_empty() {
            let mp = stage_dir.join("meshes.pack");
            fs::write(&mp, &meshes_pack_bytes)?;
            content_files.push((
                "content/assets/meshes.pack".to_string(),
                EntryPayload::from_file(mp)?,
            ));
        }

        // Generate clean content bundle metadata
        let bundle_txt = serde_json::to_vec_pretty(&serde_json::json!({
            "version": 2,
            "builder": "parhelio-byoa-pure-rust",
            "stats": {
                "meshes": mesh_count,
                "textures": tex_count,
                "audio": audio_written,
                "fontAtlases": font_atlas_count,
                "localizations": loc_count
            }
        }))?;
        content_files.push((
            "content/wiiu_content_bundle.txt".to_string(),
            EntryPayload::from_bytes(bundle_txt),
        ));

        // Synthesize console boot art locally from user's PC copy (ZERO copyrighted bytes on server!)
        let fallback_dark = RgbaImage::from_pixel(128, 128, Rgba([18, 18, 22, 255]));
        let icon_tga = encode_tga2(
            icon_src_img.as_ref().unwrap_or(&fallback_dark),
            128,
            128,
            true,
            true,
        );
        let boot_base = boot_src_img
            .as_ref()
            .or(icon_src_img.as_ref())
            .unwrap_or(&fallback_dark);
        let boot_tv_tga = encode_tga2(boot_base, 1280, 720, false, true);
        let boot_drc_tga = encode_tga2(boot_base, 854, 480, false, true);

        // Step 8: Final Packaging (WUHB / WUP / Decrypted)
        ctx.check_cancelled()?;
        let (phase_name, msg) = match format {
            OutputFormat::Wuhb => ("packing_wuhb", "Packing Aroma BuckshotRoulette.wuhb..."),
            OutputFormat::Wup => ("packing_wup", "Encrypting WUP Installer package..."),
            OutputFormat::Decrypted => ("copying", "Writing Decrypted / Cemu title folder..."),
        };
        ctx.emit(
            BUCKSHOT_GAME_ID,
            phase_name,
            90.0,
            8,
            total_steps,
            0,
            0,
            ctx.destination_path.display().to_string(),
            msg,
        );

        let app_xml = synthesize_clean_app_xml();
        let cos_xml = synthesize_clean_cos_xml();
        let meta_xml = synthesize_clean_meta_xml();

        match format {
            OutputFormat::Wuhb => {
                let wuhb_entries: Vec<WuhbEntry> = content_files
                    .into_iter()
                    .map(|(romfs_path, payload)| WuhbEntry {
                        romfs_path,
                        payload,
                    })
                    .collect();
                let spec = WuhbBundleSpec {
                    rpx: rpx_payload,
                    meta: WuhbMeta {
                        long_name: "Buckshot Roulette".to_string(),
                        short_name: "Buckshot Roulette".to_string(),
                        author: "Parhelio BYOA".to_string(),
                        icon_tga: Some(icon_tga),
                        boot_tv_tga: Some(boot_tv_tga),
                        boot_drc_tga: Some(boot_drc_tga),
                    },
                    entries: wuhb_entries,
                };
                let stats = pack_wuhb(spec, ctx.destination_path, &ctx.cancel, &|done, total, f| {
                    let pct = 90.0 + if total > 0 { (done as f64 / total as f64) * 9.0 } else { 0.0 };
                    ctx.emit(
                        BUCKSHOT_GAME_ID,
                        "packing_wuhb",
                        pct,
                        8,
                        total_steps,
                        done,
                        total,
                        f,
                        "Writing Aroma .wuhb...",
                    );
                })?;
                let sha = crate::byoa::patch::sha256_file(&stats.output_path)?;
                Ok(BuiltArtifact {
                    path: stats.output_path,
                    bytes_written: stats.total_bytes,
                    files_written: stats.file_count,
                    verified_sha256: Some(sha),
                    warnings,
                    summary: format!(
                        "Built Buckshot Roulette Aroma .wuhb ({} audio, {} textures, {} font atlases, {} meshes, {} locales; local RPX: {}).",
                        audio_written, tex_count, font_atlas_count, mesh_count, loc_count, rpx_label
                    ),
                })
            }
            OutputFormat::Wup | OutputFormat::Decrypted => {
                let mut wup_entries = Vec::with_capacity(content_files.len() + 8);
                wup_entries.push(WupEntry {
                    path: "code/app.xml".to_string(),
                    payload: EntryPayload::from_bytes(app_xml.clone()),
                });
                wup_entries.push(WupEntry {
                    path: "code/cos.xml".to_string(),
                    payload: EntryPayload::from_bytes(cos_xml),
                });
                wup_entries.push(WupEntry {
                    path: "code/game.rpx".to_string(),
                    payload: rpx_payload,
                });
                wup_entries.push(WupEntry {
                    path: "meta/meta.xml".to_string(),
                    payload: EntryPayload::from_bytes(meta_xml),
                });
                wup_entries.push(WupEntry {
                    path: "meta/iconTex.tga".to_string(),
                    payload: EntryPayload::from_bytes(icon_tga),
                });
                wup_entries.push(WupEntry {
                    path: "meta/bootTvTex.tga".to_string(),
                    payload: EntryPayload::from_bytes(boot_tv_tga),
                });
                wup_entries.push(WupEntry {
                    path: "meta/bootDrcTex.tga".to_string(),
                    payload: EntryPayload::from_bytes(boot_drc_tga),
                });
                if let Some(btsnd) = boot_sound_btsnd {
                    wup_entries.push(WupEntry {
                        path: "meta/bootSound.btsnd".to_string(),
                        payload: EntryPayload::from_bytes(btsnd),
                    });
                }
                for (path, payload) in content_files {
                    wup_entries.push(WupEntry { path, payload });
                }

                let stats = if format == OutputFormat::Wup {
                    let meta = WupTitleMetadata::from_app_xml(&app_xml)?;
                    let mut opts = WupPackOptions::new(meta);
                    opts.wiiu_common_key = ctx.user_keys.wiiu_common_key;
                    if opts.wiiu_common_key.is_none() {
                        warnings.push(
                            "No user Wii U Common Key supplied: title.tik encrypted with stub zero key (works in Cemu/decrypt.rs; real Wii U WUP Installer GX2 requires your otp.bin / keys.txt)."
                                .to_string(),
                        );
                    }
                    pack_wup_dir(
                        wup_entries,
                        &opts,
                        ctx.destination_path,
                        &ctx.cancel,
                        &|done, total, f| {
                            let pct = 90.0
                                + if total > 0 {
                                    (done as f64 / total as f64) * 9.0
                                } else {
                                    0.0
                                };
                            ctx.emit(
                                BUCKSHOT_GAME_ID,
                                "packing_wup",
                                pct,
                                8,
                                total_steps,
                                done,
                                total,
                                f,
                                "Encrypting WUP contents...",
                            );
                        },
                    )?
                } else {
                    write_decrypted_title(
                        wup_entries,
                        ctx.destination_path,
                        &ctx.cancel,
                        &|done, total, f| {
                            let pct = 90.0
                                + if total > 0 {
                                    (done as f64 / total as f64) * 9.0
                                } else {
                                    0.0
                                };
                            ctx.emit(
                                BUCKSHOT_GAME_ID,
                                "copying",
                                pct,
                                8,
                                total_steps,
                                done,
                                total,
                                f,
                                "Writing decrypted title files...",
                            );
                        },
                    )?
                };

                Ok(BuiltArtifact {
                    path: stats.output_dir,
                    bytes_written: stats.bytes_written,
                    files_written: stats.files_written,
                    verified_sha256: None,
                    warnings,
                    summary: format!(
                        "Built Buckshot Roulette {} ({} audio, {} textures, {} font atlases, {} meshes, {} locales; local RPX: {}).",
                        format.as_str(),
                        audio_written,
                        tex_count,
                        font_atlas_count,
                        mesh_count,
                        loc_count,
                        rpx_label
                    ),
                })
            }
        }
    }
}

// ============================================================================
// Pipeline Helpers (Called by `BuckshotBuilder::build`)
// ============================================================================

fn resolve_clean_buckshot_ppack(ctx: &BuildContext<'_>) -> Result<Option<PatchPack>> {
    if let Some(local) = ctx.patch_pack_override {
        return Ok(Some(PatchPack::open(local)?));
    }
    let spec = PatchPackRef {
        file_name: BUCKSHOT_CLEAN_PPACK_NAME.to_string(),
        expected_sha256: Some(BUCKSHOT_CLEAN_PPACK_SHA256.to_string()),
        expected_size: Some(BUCKSHOT_CLEAN_PPACK_SIZE),
    };
    match resolve_or_fetch_patch_pack(&spec, None, &ctx.cancel, &|done, total, f| {
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "downloading_patch",
            8.0,
            2,
            8,
            done,
            total,
            f,
            "Downloading clean-room Wii U shader & override pack...",
        );
    }) {
        Ok(path) => Ok(Some(PatchPack::open(&path)?)),
        Err(_) => Ok(None),
    }
}

fn convert_all_localization(resolved: &ResolvedBuckshotSource) -> Result<BTreeMap<String, Vec<u8>>> {
    let entries = resolved.source.list_entries()?;
    // 1. Prefer raw CSVs when present (extracted Godot project — 100% bit-exact parity!)
    let mut csv_paths: Vec<String> = entries
        .iter()
        .filter(|e| {
            let low = e.path.to_ascii_lowercase();
            low.ends_with(".csv") && low.contains("localization sheet")
        })
        .map(|e| e.path.clone())
        .collect();
    // Exact Godot order from project.godot: multiplayer24 first, then Sheet47 (later overrides earlier)
    csv_paths.sort_by_key(|p| {
        let low = p.to_ascii_lowercase();
        if low.contains("multiplayer") {
            (0u8, low)
        } else {
            (1u8, low)
        }
    });

    if !csv_paths.is_empty() {
        let mut buffers = Vec::with_capacity(csv_paths.len());
        for p in &csv_paths {
            buffers.push(resolved.source.read_file(p)?);
        }
        let refs: Vec<&[u8]> = buffers.iter().map(|v| v.as_slice()).collect();
        return export_localization_from_csvs(&refs, true);
    }

    // 2. Otherwise decode Godot 4 `.translation` (`OptimizedTranslation`) from `.pck`
    let mut trans_by_locale: BTreeMap<String, Vec<GodotOptimizedTranslation>> = BTreeMap::new();
    let mut trans_paths: Vec<String> = entries
        .iter()
        .filter(|e| e.path.to_ascii_lowercase().ends_with(".translation"))
        .map(|e| e.path.clone())
        .collect();
    trans_paths.sort_by_key(|p| {
        let low = p.to_ascii_lowercase();
        if low.contains("multiplayer") {
            (0u8, low)
        } else {
            (1u8, low)
        }
    });
    for p in trans_paths {
        if let Ok(raw) = resolved.source.read_file(&p) {
            if let Ok(t) = GodotOptimizedTranslation::parse(&raw) {
                trans_by_locale.entry(t.locale.clone()).or_default().push(t);
            }
        }
    }
    if trans_by_locale.is_empty() {
        return Ok(BTreeMap::new());
    }

    // Harvest candidate localization keys directly from the user's own PCK scenes/scripts
    let mut keys = harvest_candidate_loc_keys(resolved.source.as_ref(), &entries);
    keys.sort();
    keys.dedup();

    let vib = wiiu_vibration_translations();
    let mut out = BTreeMap::new();
    for (locale, tables) in &trans_by_locale {
        let mut pairs = Vec::new();
        for key in &keys {
            let mut found = None;
            for t in tables.iter().rev() {
                if let Some(v) = t.lookup(key) {
                    found = Some(v);
                    break;
                }
            }
            if let Some(val) = found {
                pairs.push((key.clone(), val));
            }
        }
        let vib_val = vib
            .get(locale.as_str())
            .copied()
            .unwrap_or("VIBRATION")
            .to_string();
        pairs.push(("VIBRATION".to_string(), vib_val));
        out.insert(format!("{locale}.loc"), encode_brloc1(&pairs));
    }
    Ok(out)
}

fn harvest_candidate_loc_keys(src: &dyn VirtualSource, entries: &[VirtualEntry]) -> Vec<String> {
    let mut keys = Vec::new();
    // Scan .scn / .tscn / .gd / .gdc inside user's PCK for uppercase snake/space identifiers (e.g. MAGNIFIER, INTRO_RULES_0)
    for e in entries {
        let low = e.path.to_ascii_lowercase();
        if !(low.ends_with(".gdc")
            || low.ends_with(".gd")
            || low.ends_with(".scn")
            || low.ends_with(".tscn"))
            || e.size > 4 * 1024 * 1024
        {
            continue;
        }
        let Ok(bytes) = src.read_file(&e.path) else {
            continue;
        };
        let mut cur = Vec::<u8>::new();
        for &b in &bytes {
            if b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b' ' {
                cur.push(b);
            } else {
                if cur.len() >= 2 && cur.len() <= 64 {
                    if let Ok(s) = std::str::from_utf8(&cur) {
                        let trimmed = s.trim();
                        if trimmed.len() >= 2 && trimmed.chars().any(|c| c.is_ascii_uppercase()) {
                            keys.push(trimmed.to_string());
                        }
                    }
                }
                cur.clear();
            }
        }
    }
    keys
}

/// Parses `.import` text files to map `.godot/imported/...` -> original `res://` source path.
fn build_godot_import_map(src: &dyn VirtualSource, entries: &[VirtualEntry]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for e in entries {
        if !e.path.ends_with(".import") || e.size > 32 * 1024 {
            continue;
        }
        let Ok(raw) = src.read_file(&e.path) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&raw) else {
            continue;
        };
        let orig = e.path.trim_end_matches(".import").to_string();
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("path=\"res://") {
                if let Some(imp) = rest.strip_suffix('"') {
                    map.insert(imp.to_string(), orig.clone());
                }
            }
        }
    }
    map
}

fn convert_all_audio(
    resolved: &ResolvedBuckshotSource,
    audio_stage: &Path,
    ctx: &BuildContext<'_>,
) -> Result<(Vec<(String, EntryPayload)>, Option<Vec<u8>>)> {
    let entries = resolved.source.list_entries()?;
    let import_map = build_godot_import_map(resolved.source.as_ref(), &entries);

    // Collect (source_entry_path, logical_res_path, is_godot_res)
    let mut jobs: Vec<(String, String, u8)> = Vec::new();
    let mut seen_out = HashSet::new();

    for e in &entries {
        let low = e.path.to_ascii_lowercase();
        let (logical, kind) = if low.ends_with(".oggvorbisstr") {
            let orig = import_map
                .get(&e.path)
                .cloned()
                .unwrap_or_else(|| strip_godot_imported_name(&e.path));
            (orig, 1u8)
        } else if low.ends_with(".sample") {
            let orig = import_map
                .get(&e.path)
                .cloned()
                .unwrap_or_else(|| strip_godot_imported_name(&e.path));
            (orig, 2u8)
        } else if (low.starts_with("audio/")
            || low.starts_with("multiplayer/audio/")
            || low == "logo-music.wav")
            && (low.ends_with(".ogg") || low.ends_with(".wav") || low.ends_with(".mp3"))
        {
            (e.path.clone(), 0u8)
        } else {
            continue;
        };

        let out_rel = map_audio_output_rel(&logical);
        if seen_out.insert(out_rel.to_ascii_lowercase()) {
            jobs.push((e.path.clone(), out_rel, kind));
        }
    }

    let total = jobs.len().max(1);
    let done_cnt = AtomicUsize::new(0);
    let src_arc = resolved.source.clone();

    let results: Vec<Option<(String, PathBuf, Option<Vec<u8>>)>> = jobs
        .into_par_iter()
        .map(|(src_path, out_rel, kind)| -> Result<Option<(String, PathBuf, Option<Vec<u8>>)>> {
            if ctx.is_cancelled() {
                bail!("Build cancelled (cancelled)");
            }
            let raw = src_arc.read_file(&src_path)?;
            let (pcm, sr, ch) = match kind {
                1 => {
                    let ogg = extract_ogg_from_godot_oggvorbisstr(&raw)?;
                    decode_audio_bytes(ogg, Some("ogg"))?
                }
                2 => extract_pcm_from_godot_sample(&raw)?,
                _ => {
                    let ext = Path::new(&src_path).extension().and_then(|s| s.to_str());
                    decode_audio_bytes(raw, ext)?
                }
            };

            let is_music = out_rel
                .split('/')
                .any(|seg| seg.eq_ignore_ascii_case("music"));
            let (dst_rate, dst_ch) = if is_music { (22050, 1) } else { (44100, 2) };
            let resampled = resample_and_remix_pcm(&pcm, sr, ch, dst_rate, dst_ch);
            if resampled.is_empty() {
                return Ok(None);
            }
            let wav = encode_wiiu_ima_adpcm_wav(&resampled, dst_rate, dst_ch)?;

            let mut btsnd = None;
            let low_out = out_rel.to_ascii_lowercase();
            if low_out == "logo-music.wav" || low_out.ends_with("music_room vol2.wav") {
                btsnd = Some(encode_boot_sound_btsnd(&pcm, sr, ch, 20.0));
            }

            let disk_path = audio_stage.join(&out_rel);
            if let Some(parent) = disk_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&disk_path, &wav)?;

            let n = done_cnt.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 16 == 0 || n == total {
                let pct = 22.0 + (n as f64 / total as f64) * 28.0;
                ctx.emit(
                    BUCKSHOT_GAME_ID,
                    "converting",
                    pct,
                    4,
                    8,
                    n as u64,
                    total as u64,
                    &out_rel,
                    format!("Transcoded {n}/{total} IMA-ADPCM audio files..."),
                );
            }
            Ok(Some((format!("content/assets/audio/{out_rel}"), disk_path, btsnd)))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut out_entries = Vec::new();
    let mut boot_sound = None;
    for item in results.into_iter().flatten() {
        out_entries.push((item.0, EntryPayload::from_file(item.1)?));
        if boot_sound.is_none() && item.2.is_some() {
            boot_sound = item.2;
        }
    }
    Ok((out_entries, boot_sound))
}

fn map_audio_output_rel(logical_res: &str) -> String {
    let stripped = logical_res
        .strip_prefix("audio/")
        .unwrap_or(logical_res);
    let p = Path::new(stripped);
    let stem = p.with_extension("wav");
    stem.to_string_lossy().replace('\\', "/")
}

fn strip_godot_imported_name(imp_path: &str) -> String {
    let base = Path::new(imp_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(imp_path);
    if let Some((head, _)) = base.rsplit_once('-') {
        head.to_string()
    } else {
        base.to_string()
    }
}

fn convert_all_textures_to_pack(
    resolved: &ResolvedBuckshotSource,
    ctx: &BuildContext<'_>,
) -> Result<(Vec<u8>, usize, Option<RgbaImage>, Option<RgbaImage>)> {
    let entries = resolved.source.list_entries()?;
    let import_map = build_godot_import_map(resolved.source.as_ref(), &entries);

    let mut jobs: Vec<(String, String, bool)> = Vec::new();
    let mut seen_logical = HashSet::new();
    for e in &entries {
        let low = e.path.to_ascii_lowercase();
        if low.ends_with(".ctex") {
            let orig = import_map
                .get(&e.path)
                .cloned()
                .unwrap_or_else(|| strip_godot_imported_name(&e.path));
            if seen_logical.insert(orig.to_ascii_lowercase()) {
                jobs.push((e.path.clone(), orig, true));
            }
        } else if (low.starts_with("textures/")
            || low.starts_with("misc/")
            || low.starts_with("materials/")
            || low.starts_with("models/")
            || low.starts_with(".assets/models/")
            || low.starts_with("multiplayer/")
            || low == "title-logo.jpg"
            || low == "wall.png")
            && (low.ends_with(".png")
                || low.ends_with(".jpg")
                || low.ends_with(".jpeg")
                || low.ends_with(".webp")
                || low.ends_with(".bmp")
                || low.ends_with(".tga"))
        {
            if seen_logical.insert(low) {
                jobs.push((e.path.clone(), e.path.clone(), false));
            }
        }
    }

    let total = jobs.len().max(1);
    let done_cnt = AtomicUsize::new(0);
    let src_arc = resolved.source.clone();

    struct TexConverted {
        key: String,
        gxt_bytes: Vec<u8>,
        is_icon: bool,
        is_boot: bool,
        preview_img: Option<RgbaImage>,
    }

    let converted: Vec<Option<TexConverted>> = jobs
        .into_par_iter()
        .map(|(src_path, logical, is_ctex)| -> Result<Option<TexConverted>> {
            if ctx.is_cancelled() {
                bail!("Build cancelled (cancelled)");
            }
            let raw = src_arc.read_file(&src_path)?;
            let low_log = logical.to_ascii_lowercase();
            let is_icon = low_log.ends_with("title-logo.jpg") || low_log.ends_with("icon1.png");
            let is_boot = low_log.ends_with("wall.png") || low_log.contains("cr white splash");

            let (key, gxt_bytes, preview_img) = if is_ctex {
                match decode_godot_ctex(&raw) {
                    Ok(DecodedCtex::NativeGxt {
                        gxt_format,
                        width,
                        height,
                        mipmaps,
                        has_alpha,
                        payload,
                    }) => {
                        let key_hash = &sha256_hex(logical.as_bytes())[..16];
                        let gxt = encode_gxt1(gxt_format, width, height, mipmaps, has_alpha, &payload)?;
                        (format!("{key_hash}.gxt"), gxt, None)
                    }
                    Ok(DecodedCtex::Rgba(img)) => {
                        let key_hash = compute_openbr_tex_hash16(&img, &logical);
                        let gxt = encode_rgba_to_gxt1(&img, true)?;
                        let keep = if is_icon || is_boot { Some(img) } else { None };
                        (format!("{key_hash}.gxt"), gxt, keep)
                    }
                    Err(_) => return Ok(None),
                }
            } else {
                let Ok(dyn_img) = image::load_from_memory(&raw) else {
                    return Ok(None);
                };
                let rgba = dyn_img.to_rgba8();
                let key_hash = compute_openbr_tex_hash16(&rgba, &logical);
                let gxt = encode_rgba_to_gxt1(&rgba, true)?;
                let keep = if is_icon || is_boot { Some(rgba) } else { None };
                (format!("{key_hash}.gxt"), gxt, keep)
            };

            let n = done_cnt.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 24 == 0 || n == total {
                let pct = 52.0 + (n as f64 / total as f64) * 18.0;
                ctx.emit(
                    BUCKSHOT_GAME_ID,
                    "converting",
                    pct,
                    5,
                    8,
                    n as u64,
                    total as u64,
                    &logical,
                    format!("Converted {n}/{total} textures to GXT1..."),
                );
            }
            Ok(Some(TexConverted {
                key,
                gxt_bytes,
                is_icon,
                is_boot,
                preview_img,
            }))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut dedup = HashSet::new();
    let mut items = Vec::new();
    let mut icon_img = None;
    let mut boot_img = None;

    for tc in converted.into_iter().flatten() {
        if tc.is_icon && icon_img.is_none() {
            icon_img = tc.preview_img.clone();
        }
        if tc.is_boot && boot_img.is_none() {
            boot_img = tc.preview_img;
        }
        if dedup.insert(tc.key.to_ascii_lowercase()) {
            let phase = if tc.key.starts_with("364f98b678c386f0") {
                0
            } else {
                2
            };
            items.push(ObpkBuildItem {
                key: tc.key,
                bucket: 1,
                phase,
                data: tc.gxt_bytes,
                try_lz4: true,
            });
        }
    }

    let count = items.len();
    let pack = write_obpk_v2(items)?;
    Ok((pack, count, icon_img, boot_img))
}

fn convert_fonts_to_pack(
    resolved: &ResolvedBuckshotSource,
    ctx: &BuildContext<'_>,
) -> Result<(Vec<u8>, Option<Vec<u8>>, usize)> {
    let entries = resolved.source.list_entries()?;
    let import_map = build_godot_import_map(resolved.source.as_ref(), &entries);

    let mut font_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for e in &entries {
        let low = e.path.to_ascii_lowercase();
        if low.ends_with(".fontdata") {
            let orig = import_map
                .get(&e.path)
                .cloned()
                .unwrap_or_else(|| strip_godot_imported_name(&e.path));
            if let Ok(raw) = resolved.source.read_file(&e.path) {
                if let Ok(ttf) = extract_ttf_from_godot_fontdata(&raw) {
                    font_files.entry(orig).or_insert(ttf);
                }
            }
        } else if low.starts_with("fonts/") && (low.ends_with(".ttf") || low.ends_with(".otf")) {
            if let Ok(raw) = resolved.source.read_file(&e.path) {
                font_files.entry(e.path.clone()).or_insert(raw);
            }
        }
    }

    if font_files.is_empty() {
        return Ok((Vec::new(), None, 0));
    }

    let mut parsed_fonts: BTreeMap<String, Font> = BTreeMap::new();
    let mut dotmatri_raw: Option<Vec<u8>> = None;
    for (name, bytes) in &font_files {
        if name.to_ascii_lowercase().ends_with("dotmatri.ttf") && dotmatri_raw.is_none() {
            dotmatri_raw = Some(bytes.clone());
        }
        if let Ok(f) = Font::from_bytes(bytes.as_slice(), FontSettings::default()) {
            parsed_fonts.insert(name.clone(), f);
        }
    }

    let font_bmp = dotmatri_raw
        .as_deref()
        .and_then(|b| generate_bitmap_font_bmp(b).ok());

    // Build core ASCII + Latin-1 + Cyrillic charset for primary Buckshot UI fonts
    let mut chars: Vec<char> = (32u32..=126u32)
        .chain(160u32..=255u32)
        .chain(0x0400u32..=0x045Fu32)
        .filter_map(char::from_u32)
        .collect();
    chars.extend(['…', '•', '‘', '’', '“', '”', '–', '—', '№']);

    let targets: &[(&str, &[u32])] = &[
        ("fonts/fake receipt.otf", &[16, 18, 20, 24, 26, 32]),
        ("fonts/DOTMATRI.TTF", &[26, 48]),
    ];

    let mut items = Vec::new();
    let mut atlas_count = 0usize;
    for (primary_name, sizes) in targets {
        ctx.check_cancelled()?;
        let Some((p_key, p_font)) = parsed_fonts
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(primary_name))
        else {
            continue;
        };
        let mut chain: Vec<(&str, &Font)> = vec![(p_key.as_str(), p_font)];
        if let Some((uk, uf)) = parsed_fonts
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase().contains("unifont"))
        {
            chain.push((uk.as_str(), uf));
        }

        for &sz in *sizes {
            let key = sanitize_font_key(primary_name, sz);
            let (atlas_txt, obr8) = build_font_atlas_obr8(&chain, sz, &chars)?;
            // Place .fontatlas immediately before .r8 (exact build_asset_packs.py layout!)
            items.push(ObpkBuildItem {
                key: format!("{key}.fontatlas"),
                bucket: 0,
                phase: 0,
                data: atlas_txt,
                try_lz4: true,
            });
            items.push(ObpkBuildItem {
                key: format!("{key}.r8"),
                bucket: 0,
                phase: 1,
                data: obr8,
                try_lz4: true,
            });
            atlas_count += 1;
        }
    }

    if items.is_empty() {
        return Ok((Vec::new(), font_bmp, 0));
    }
    let pack = write_obpk_v2(items)?;
    Ok((pack, font_bmp, atlas_count))
}

fn convert_glb_meshes_to_pack(
    resolved: &ResolvedBuckshotSource,
    ctx: &BuildContext<'_>,
) -> Result<(Vec<u8>, usize)> {
    let entries = resolved.source.list_entries()?;
    let glbs: Vec<String> = entries
        .iter()
        .filter(|e| e.path.to_ascii_lowercase().ends_with(".glb"))
        .map(|e| e.path.clone())
        .collect();
    if glbs.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let src_arc = resolved.source.clone();
    let all: Vec<Vec<(String, Vec<u8>)>> = glbs
        .into_par_iter()
        .map(|p| -> Result<Vec<(String, Vec<u8>)>> {
            if ctx.is_cancelled() {
                bail!("Build cancelled (cancelled)");
            }
            let raw = src_arc.read_file(&p)?;
            let stem = Path::new(&p)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("model");
            match convert_glb_to_wiiu_meshes(&raw) {
                Ok(ms) => Ok(ms
                    .into_iter()
                    .map(|(n, b)| (format!("{stem}__{n}"), b))
                    .collect()),
                Err(_) => Ok(Vec::new()),
            }
        })
        .collect::<Result<Vec<_>>>()?;

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for group in all {
        for (name, bytes) in group {
            if seen.insert(name.to_ascii_lowercase()) {
                items.push(ObpkBuildItem {
                    key: name,
                    bucket: 1,
                    phase: 0,
                    data: bytes,
                    try_lz4: true,
                });
            }
        }
    }
    if items.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let count = items.len();
    let pack = write_obpk_v2(items)?;
    Ok((pack, count))
}

// ============================================================================
// Unit & Real-Artifact Verification Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byoa::inputs::{open_virtual_source, OpenOptions};
    use crate::byoa::wuhb::WuhbReader;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn obpk_v2_lz4_roundtrip_and_sorting() {
        let big_payload: Vec<u8> = (0..16384u32).map(|i| ((i / 17) & 0xFF) as u8).collect();
        let tiny_payload = b"hi".to_vec();
        let pack_bytes = write_obpk_v2(vec![
            ObpkBuildItem {
                key: "zeta.mesh".to_string(),
                bucket: 2,
                phase: 0,
                data: big_payload.clone(),
                try_lz4: true,
            },
            ObpkBuildItem {
                key: "alpha.gxt".to_string(),
                bucket: 0,
                phase: 0,
                data: tiny_payload.clone(),
                try_lz4: true,
            },
        ])
        .expect("write_obpk_v2");

        let tmp = tempfile::NamedTempFile::new().unwrap();
        fs::write(tmp.path(), &pack_bytes).unwrap();
        let reader = ObpkReader::open(tmp.path()).expect("ObpkReader::open");
        assert_eq!(reader.version, 2);
        assert_eq!(reader.entries.len(), 2);
        assert_eq!(reader.entries[0].key, "alpha.gxt");
        assert_eq!(reader.entries[0].flags, 0);
        assert_eq!(reader.entries[1].key, "zeta.mesh");
        assert_eq!(reader.entries[1].flags, OBPK_FLAG_LZ4);
        assert_eq!(reader.read_entry("alpha.gxt").unwrap(), tiny_payload);
        assert_eq!(reader.read_entry("ZETA.MESH").unwrap(), big_payload);
    }

    #[test]
    fn ima_adpcm_wav_and_btsnd_encode_verify() {
        // 1 second of 440 Hz stereo sine @ 44100 Hz
        let mut pcm = Vec::with_capacity(44100 * 2);
        for i in 0..44100usize {
            let t = i as f64 / 44100.0;
            let l = ((t * 440.0 * std::f64::consts::TAU).sin() * 20000.0) as i16;
            let r = ((t * 660.0 * std::f64::consts::TAU).sin() * 15000.0) as i16;
            pcm.push(l);
            pcm.push(r);
        }
        let wav = encode_wiiu_ima_adpcm_wav(&pcm, 44100, 2).expect("encode IMA-ADPCM");
        let (fmt, ch, sr, frames) = verify_wiiu_wav(&wav).expect("verify IMA-ADPCM");
        assert_eq!(fmt, WAV_FMT_IMA_ADPCM);
        assert_eq!(ch, 2);
        assert_eq!(sr, 44100);
        assert_eq!(frames, 44100);
        assert!(wav.len() < pcm.len() * 2 / 3);

        let btsnd = encode_boot_sound_btsnd(&pcm, 44100, 2, 2.0);
        assert_eq!(&btsnd[0..4], &2u32.to_be_bytes());
        assert_eq!(&btsnd[4..8], &0u32.to_be_bytes());
        assert_eq!(btsnd.len(), 8 + 48000 * 4);
    }

    #[test]
    fn gxt1_bc1_bc3_and_tga2_encode() {
        let mut opaque = RgbaImage::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                opaque.put_pixel(x, y, Rgba([(x * 8) as u8, (y * 8) as u8, 128, 255]));
            }
        }
        let gxt_bc1 = encode_rgba_to_gxt1(&opaque, true).unwrap();
        assert_eq!(&gxt_bc1[0..4], b"GXT1");
        assert_eq!(u32::from_be_bytes(gxt_bc1[8..12].try_into().unwrap()), 1); // BC1
        assert_eq!(u32::from_be_bytes(gxt_bc1[20..24].try_into().unwrap()), 6); // 32->16->8->4->2->1

        let mut alpha_img = opaque.clone();
        alpha_img.put_pixel(3, 3, Rgba([255, 0, 0, 100]));
        let gxt_bc3 = encode_rgba_to_gxt1(&alpha_img, true).unwrap();
        assert_eq!(u32::from_be_bytes(gxt_bc3[8..12].try_into().unwrap()), 3); // BC3

        let tga = encode_tga2(&alpha_img, 128, 128, true, true);
        assert_eq!(tga.len(), 18 + 128 * 128 * 4 + 26);
        assert_eq!(&tga[tga.len() - 18..], b"TRUEVISION-XFILE.\0");
    }

    #[test]
    fn mesh_and_skn1_and_brloc1_formats() {
        let verts = vec![
            WiiuMeshVertex {
                pos: [0.0, 0.0, 0.0],
                uv: [0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                color: [255, 255, 255, 255],
            },
            WiiuMeshVertex {
                pos: [1.0, 0.0, 0.0],
                uv: [1.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                color: [255, 255, 255, 255],
            },
            WiiuMeshVertex {
                pos: [0.0, 1.0, 0.0],
                uv: [0.0, 1.0],
                normal: [0.0, 1.0, 0.0],
                color: [255, 255, 255, 255],
            },
        ];
        let mesh = encode_wiiu_mesh(&verts, &[0, 1, 2], "abc123.bmp").unwrap();
        assert_eq!(u32::from_be_bytes(mesh[0..4].try_into().unwrap()), 3);
        assert_eq!(mesh.len(), 32 + 3 * 36 + 3 * 2 + 11);

        let skin = encode_wiiu_skin_skn1(
            &[[0.0, 0.0, 0.0]],
            &[[0.0, 0.0, 1.0]],
            &[[0.5, 0.5]],
            &[0, 1, 0, 0],
            &[0.75, 0.25, 0.0, 0.0],
            4,
        )
        .unwrap();
        assert_eq!(&skin[0..4], b"SKN1");
        assert_eq!(skin.len(), 12 + 56);

        let loc = encode_brloc1(&[("PLAY".to_string(), "PLAY".to_string())]);
        assert_eq!(&loc[0..6], b"BRLOC1");
        assert_eq!(u32::from_le_bytes(loc[6..10].try_into().unwrap()), 1);
    }

    #[test]
    fn clean_ppack_loads_and_matches_sha256() {
        let ppack_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../byoa-packs/buckshot/buckshot-wiiu-clean-v55.ppack");
        if !ppack_path.is_file() {
            return;
        }
        let actual_sha = crate::byoa::patch::sha256_file(&ppack_path).unwrap();
        assert_eq!(actual_sha, BUCKSHOT_CLEAN_PPACK_SHA256);
        let pack = PatchPack::open(&ppack_path).expect("clean .ppack should parse");
        assert_eq!(pack.manifest().game_id, BUCKSHOT_GAME_ID);
        assert!(pack.exists("wiiu_overrides.json"));
        assert!(pack.exists("clean/content/shaders/native-mesh.gsh"));
        assert!(!pack.exists("clean/code/game.rpx"));
        assert!(!pack.exists("clean/content/shaders/native-post-cas.gsh"));
        let app_xml = pack.read_entry("clean/code/app.xml").unwrap();
        let meta = WupTitleMetadata::from_app_xml(&app_xml).unwrap();
        assert_eq!(meta.title_id, BUCKSHOT_TITLE_ID);
        assert_eq!(meta.title_version, BUCKSHOT_TITLE_VERSION);
    }

    #[test]
    fn bit_exact_localization_against_live_build127() {
        let src_root =
            Path::new("/Users/nikitasyzdykov/Kraken Disk/Desktop/what-to-do/OpenBuckshotRoulette-main");
        let live_loc_dir = Path::new(
            "/Users/nikitasyzdykov/Kraken Disk/Downloads/openbr-wiiu-work/build/title/OpenBuckshotRoulette_WiiU/content/localization",
        );
        if !src_root.is_dir() || !live_loc_dir.is_dir() {
            return;
        }

        let mp_csv = fs::read(
            src_root.join("multiplayer/mp_localization/Buckshot Roulette - Localization Sheet - multiplayer24.csv"),
        )
        .unwrap();
        let sp_csv = fs::read(
            src_root.join("localization/Buckshot Roulette - Localization Sheet - Sheet47.csv"),
        )
        .unwrap();
        let generated = export_localization_from_csvs(&[&mp_csv, &sp_csv], true).unwrap();
        assert_eq!(generated.len(), 17, "Expected all 17 Buckshot locales");

        for (fname, bytes) in &generated {
            let live = fs::read(live_loc_dir.join(fname))
                .unwrap_or_else(|_| panic!("Missing live {fname}"));
            assert_eq!(
                sha256_hex(bytes),
                sha256_hex(&live),
                "BIT-EXACT SHA-256 mismatch for {fname}!"
            );
        }
    }

    #[test]
    fn live_build127_obpk_packs_readable_and_valid() {
        let assets_dir = Path::new(
            "/Users/nikitasyzdykov/Kraken Disk/Downloads/openbr-wiiu-work/build/title/OpenBuckshotRoulette_WiiU/content/assets",
        );
        if !assets_dir.is_dir() {
            return;
        }
        for (name, expected_count) in [
            ("textures.pack", 422usize),
            ("meshes.pack", 1944usize),
            ("skins.pack", 153usize),
            ("fonts.pack", 108usize),
        ] {
            let reader = ObpkReader::open(&assets_dir.join(name)).expect("open live OBPK");
            assert_eq!(reader.version, 2);
            assert_eq!(reader.entries.len(), expected_count, "count mismatch in {name}");
            // Verify first & last entries decompress cleanly
            let first = reader.read_entry(&reader.entries[0].key).unwrap();
            assert!(!first.is_empty());
            let last = reader.read_entry(&reader.entries.last().unwrap().key).unwrap();
            assert!(!last.is_empty());
        }
    }

    #[test]
    fn real_godot4_pck_end_to_end_extraction_and_conversion() {
        let pck_path = Path::new(
            "/Users/nikitasyzdykov/Downloads/br/builds/Buckshot Roulette Dealer Mod.app/Contents/Resources/Buckshot Roulette.pck",
        );
        if !pck_path.is_file() {
            return;
        }
        let src = open_virtual_source(pck_path, &OpenOptions::default()).expect("open real .pck");
        assert_eq!(src.kind(), InputKind::GodotPck);

        let builder = BuckshotBuilder::new();
        let ctx = InspectContext {
            extra_sources: &[],
            extra_paths: &[],
            user_keys: &Default::default(),
        };
        let insp = builder
            .inspect(src.clone(), &ctx)
            .expect("inspect")
            .expect("should recognize Buckshot Roulette.pck");
        assert_eq!(insp.matched_game_id.as_deref(), Some(BUCKSHOT_GAME_ID));
        assert_eq!(insp.status, InspectionStatus::NeedsExtraInput);
        assert!(!insp.legal_blockers.is_empty());

        let entries = src.list_entries().unwrap();
        // 1. Verify .ctex (both raw DXT1/DXT5 and WebP) -> GXT1!
        let mut dxt_ok = 0usize;
        let mut webp_ok = 0usize;
        for e in &entries {
            if e.path.ends_with(".ctex") && (dxt_ok < 3 || webp_ok < 3) {
                let raw = src.read_file(&e.path).unwrap();
                match decode_godot_ctex(&raw) {
                    Ok(DecodedCtex::NativeGxt {
                        gxt_format,
                        width,
                        height,
                        mipmaps,
                        has_alpha,
                        payload,
                    }) if dxt_ok < 3 => {
                        let gxt = encode_gxt1(gxt_format, width, height, mipmaps, has_alpha, &payload).unwrap();
                        assert_eq!(&gxt[0..4], b"GXT1");
                        dxt_ok += 1;
                    }
                    Ok(DecodedCtex::Rgba(img)) if webp_ok < 3 => {
                        let gxt = encode_rgba_to_gxt1(&img, true).unwrap();
                        assert_eq!(&gxt[0..4], b"GXT1");
                        webp_ok += 1;
                    }
                    _ => {}
                }
            }
        }
        assert!(dxt_ok >= 3 && webp_ok >= 3, "dxt_ok={dxt_ok} webp_ok={webp_ok}");

        // 2. Verify .oggvorbisstr -> Ogg -> Symphonia -> IMA-ADPCM WAV!
        let ogg_entry = entries
            .iter()
            .find(|e| e.path.ends_with(".oggvorbisstr") && e.size < 100_000)
            .expect("small .oggvorbisstr");
        let ogg_raw = src.read_file(&ogg_entry.path).unwrap();
        let ogg_stream = extract_ogg_from_godot_oggvorbisstr(&ogg_raw).unwrap();
        let (pcm, sr, ch) = decode_audio_bytes(ogg_stream, Some("ogg")).unwrap();
        let res = resample_and_remix_pcm(&pcm, sr, ch, 44100, 2);
        let wav = encode_wiiu_ima_adpcm_wav(&res, 44100, 2).unwrap();
        let (_, wch, wsr, wframes) = verify_wiiu_wav(&wav).unwrap();
        assert_eq!((wch, wsr), (2, 44100));
        assert!(wframes > 100);

        // 3. Verify .sample -> PCM -> IMA-ADPCM WAV!
        let sample_entry = entries.iter().find(|e| e.path.ends_with(".sample")).unwrap();
        let (spcm, ssr, sch) =
            extract_pcm_from_godot_sample(&src.read_file(&sample_entry.path).unwrap()).unwrap();
        assert!(!spcm.is_empty() && ssr > 0 && sch >= 1);

        // 4. Verify .fontdata (RSCC Zstd) -> TTF -> OBR8 + .fontatlas!
        let font_entry = entries
            .iter()
            .find(|e| e.path.contains("DOTMATRI.TTF") && e.path.ends_with(".fontdata"))
            .unwrap();
        let ttf = extract_ttf_from_godot_fontdata(&src.read_file(&font_entry.path).unwrap()).unwrap();
        let font = Font::from_bytes(ttf.as_slice(), FontSettings::default()).unwrap();
        let (atlas_txt, obr8) =
            build_font_atlas_obr8(&[("fonts/DOTMATRI.TTF", &font)], 26, &['A', 'B', '0', '9']).unwrap();
        assert!(String::from_utf8_lossy(&atlas_txt).starts_with("font_atlas 1\n"));
        assert_eq!(&obr8[0..4], b"OBR8");

        // 5. Verify .translation (OptimizedTranslation + SMAZ)!
        let trans_entry = entries
            .iter()
            .find(|e| e.path.ends_with(".EN.translation"))
            .unwrap();
        let ot =
            GodotOptimizedTranslation::parse(&src.read_file(&trans_entry.path).unwrap()).unwrap();
        assert_eq!(ot.locale, "EN");
        assert!(ot.lookup("MAGNIFIER").is_some(), "Expected MAGNIFIER in EN.translation");
    }

    #[test]
    fn live_build127_wuhb_structural_and_repack_parity() {
        let live_wuhb = Path::new(
            "/Users/nikitasyzdykov/Kraken Disk/Desktop/what-to-do/OpenBuckshotRoulette-main/releases/WiiU/2026-12-07_Build127_v55/WUHB/BuckshotRoulette.wuhb",
        );
        if !live_wuhb.is_file() {
            return;
        }
        let reader = WuhbReader::open(live_wuhb).expect("open live BuckshotRoulette.wuhb");
        let files = reader.files();
        assert!(files.iter().any(|f| f.path == "code/root.rpx"));
        assert!(files.iter().any(|f| f.path == "meta/meta.ini"));
        assert!(files.iter().any(|f| f.path == "content/assets/textures.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/meshes.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/skins.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/fonts.pack"));
        assert!(files.iter().any(|f| f.path == "content/localization/EN.loc"));
        assert!(files.len() >= 450, "Expected >= 450 RomFS entries, got {}", files.len());

        // Verify pure-Rust pack_wuhb roundtrip on clean metadata + representative content
        let tmp = tempfile::tempdir().unwrap();
        let out_wuhb = tmp.path().join("test_buckshot.wuhb");
        let cancel = AtomicBool::new(false);
        let rpx_stub = vec![0x7F, b'E', b'L', b'F', 0, 0, 0, 0];
        let spec = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(rpx_stub),
            meta: WuhbMeta {
                long_name: "Buckshot Roulette".to_string(),
                short_name: "Buckshot Roulette".to_string(),
                author: "Parhelio BYOA".to_string(),
                icon_tga: Some(encode_tga2(
                    &RgbaImage::from_pixel(16, 16, Rgba([200, 40, 40, 255])),
                    128,
                    128,
                    true,
                    true,
                )),
                boot_tv_tga: None,
                boot_drc_tga: None,
            },
            entries: vec![WuhbEntry {
                romfs_path: "content/localization/EN.loc".to_string(),
                payload: EntryPayload::from_bytes(encode_brloc1(&[(
                    "VIBRATION".to_string(),
                    "VIBRATION".to_string(),
                )])),
            }],
        };
        let stats = pack_wuhb(spec, &out_wuhb, &cancel, &|_, _, _| {}).unwrap();
        assert!(stats.total_bytes > 512);
        let check = WuhbReader::open(&out_wuhb).unwrap();
        assert!(check.files().iter().any(|f| f.path == "content/localization/EN.loc"));
    }

    #[test]
    fn wiiu_declarative_layout_overrides_preserve_vibration_and_credits() {
        let vanilla_menu = "camera 0 0 0\nui_node \"Camera/dialogue UI/menu ui/version\" Label \"v1.0\"\n";
        let patched_menu = apply_wiiu_layout_text_overrides("menu", vanilla_menu);
        assert!(patched_menu.contains("options_audio video/text_env_filter"));
        assert!(patched_menu.contains("options_audio video/Checkbox_EnvFilter/Button"));
        assert!(patched_menu.contains("options_audio video/Checkbox_EnvFilter/TextureRect_Icon"));
        assert!(patched_menu.contains("credits_main OpenBR"));

        let openbr_lobby = "ui_node \"ui/ui parent main/ui parent_lobby home/Label_JoinGame\" Label \"JOIN\"\n\
                            ui_node \"ui/ui parent main/ui parent_lobby home/Label_Test\" Label \"TEST\"\n\
                            ui_node \"ui/ui parent main/ui parent_lobby home/Start\" Button \"START\"\n";
        let patched_lobby = apply_wiiu_layout_text_overrides("mp_lobby", openbr_lobby);
        assert!(!patched_lobby.contains("Label_JoinGame"));
        assert!(!patched_lobby.contains("Label_Test"));
        assert!(patched_lobby.contains("home/Start"));
    }

    #[test]
    fn full_end_to_end_wuhb_build_from_real_macos_app_bundle() {
        let app_path = Path::new(
            "/Users/nikitasyzdykov/Downloads/br/builds/Buckshot Roulette Dealer Mod.app",
        );
        let ppack_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../byoa-packs/buckshot/buckshot-wiiu-clean-v55.ppack");
        if !app_path.is_dir() || !ppack_path.is_file() {
            return;
        }

        let t0 = std::time::Instant::now();
        let src = open_virtual_source(app_path, &OpenOptions::default()).expect("open .app bundle");
        assert_eq!(src.kind(), InputKind::MacAppBundle);

        let tmp = tempfile::tempdir().unwrap();
        let work_dir = tmp.path().join("work");
        fs::create_dir_all(&work_dir).unwrap();
        let fake_rpx = tmp.path().join("local_openbr_wiiu.rpx");
        fs::write(&fake_rpx, b"\x7fELF\x01\x02\x01\xcaLOCAL_TEST_RPX").unwrap();

        let builder = BuckshotBuilder::new();
        let extra_paths = vec![fake_rpx.clone()];
        let ictx = InspectContext {
            extra_sources: &[],
            extra_paths: &extra_paths,
            user_keys: &Default::default(),
        };
        let insp = builder
            .inspect(src.clone(), &ictx)
            .unwrap()
            .expect("inspect .app bundle");
        assert_eq!(insp.status, InspectionStatus::Ready);
        assert!(insp.build_available);

        let out_wuhb = tmp.path().join("BuckshotRoulette.wuhb");
        let cancel = Arc::new(AtomicBool::new(false));
        let progress_fn = |_: crate::byoa::BuildProgress| {};
        let bctx = BuildContext {
            work_dir: &work_dir,
            destination_path: &out_wuhb,
            extra_sources: &[],
            extra_paths: &extra_paths,
            patch_pack_override: Some(&ppack_path),
            user_keys: &Default::default(),
            cancel,
            progress: &progress_fn,
        };

        let artifact = builder
            .build(src, OutputFormat::Wuhb, &bctx)
            .expect("end-to-end WUHB build from real .app/.pck");
        let elapsed = t0.elapsed();
        eprintln!(
            "[Buckshot E2E .app->.wuhb] {} bytes, {} files in {:.2}s | {}",
            artifact.bytes_written,
            artifact.files_written,
            elapsed.as_secs_f64(),
            artifact.summary
        );

        let reader = WuhbReader::open(&out_wuhb).expect("open built .wuhb");
        let files = reader.files();
        let audio_n = files
            .iter()
            .filter(|f| f.path.starts_with("content/assets/audio/") && f.path.ends_with(".wav"))
            .count();
        let shader_n = files
            .iter()
            .filter(|f| f.path.starts_with("content/shaders/") && f.path.ends_with(".gsh"))
            .count();
        let loc_n = files
            .iter()
            .filter(|f| f.path.starts_with("content/localization/") && f.path.ends_with(".loc"))
            .count();

        assert!(audio_n >= 190, "expected >=190 IMA-ADPCM wavs, got {audio_n}");
        assert_eq!(shader_n, 22, "expected exact 22 clean-room GX2 shaders");
        assert_eq!(loc_n, 17, "expected all 17 BRLOC1 locales");
        assert!(files.iter().any(|f| f.path == "content/assets/textures.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/fonts.pack"));
        assert!(files.iter().any(|f| f.path == "content/ui/font.bmp"));
        assert!(files.iter().any(|f| f.path == "meta/iconTex.tga.gz"));
        assert!(files.iter().any(|f| f.path == "meta/bootTvTex.tga.gz"));
        assert!(files.iter().any(|f| f.path == "meta/bootDrcTex.tga.gz"));

        // Verify a built WAV entry inside the WUHB passes exact wav_decoder.h validation!
        let sample_wav_path = files
            .iter()
            .find(|f| f.path.starts_with("content/assets/audio/") && f.size > 4096)
            .unwrap()
            .path
            .clone();
        let wav_bytes = reader.read_file(&sample_wav_path).unwrap();
        let (fmt, ch, sr, frames) = verify_wiiu_wav(&wav_bytes).unwrap();
        assert_eq!(fmt, WAV_FMT_IMA_ADPCM);
        assert!(ch == 1 || ch == 2);
        assert!(sr == 44100 || sr == 22050);
        assert!(frames > 100);
    }
}
