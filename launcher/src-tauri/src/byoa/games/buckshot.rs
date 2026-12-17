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
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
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
    "a904c8ebbb2945c41211341f27045b168b2cb8881301b91a0224cba883c21583";
pub const BUCKSHOT_CLEAN_PPACK_SIZE: u64 = 56_958;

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
/// replaces the transpiled upstream Build 127 executable. (All 28 GX2 .gsh shaders
/// are now 100% clean-room!)
pub fn buckshot_legal_blockers() -> Vec<String> {
    vec![
        "RPX Legal Wall: Build 127 openbr_wiiu.rpx compiles 196 auto-transpiled C++ files mechanically generated from Mike Klubnika's .gd scripts, plus an embedded DOTMATRI.TTF bitmap font. Parhelio does NOT host tainted RPX binaries; provide a locally compiled .rpx via extra inputs, or wait for the clean-room GDScript-VM runtime RPX.".to_string(),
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
            "  <sdk_version type=\"unsignedInt\" length=\"4\">21301</sdk_version>\n",
            "  <app_type type=\"hexBinary\" length=\"4\">80000000</app_type>\n",
            "  <group_id type=\"hexBinary\" length=\"4\">00010000</group_id>\n",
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
    let perms = [
        (1u32, "000000000000FF00"),
        (3, "0000000000000007"),
        (9, "FFFFFFFFFFFFFFFF"),
        (12, "0000000000000001"),
        (11, "0000000030BB3001"),
        (13, "0000000000000011"),
        (14, "0000000000004000"),
        (15, "0000000000000003"),
        (16, "0000000000000003"),
        (17, "0000000000000001"),
        (18, "0000000000000001"),
        (19, "0000000000000001"),
        (20, "0000000000000003"),
        (21, "0000000000000001"),
        (22, "0000000000000001"),
    ];
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<app type=\"complex\" access=\"777\">\n",
        "  <version type=\"unsignedInt\" length=\"4\">20</version>\n",
        "  <cmdFlags type=\"unsignedInt\" length=\"4\">0</cmdFlags>\n",
        "  <argstr type=\"string\" length=\"4096\">game.rpx</argstr>\n",
        "  <avail_size type=\"hexBinary\" length=\"4\">00000000</avail_size>\n",
        "  <codegen_size type=\"hexBinary\" length=\"4\">00000000</codegen_size>\n",
        "  <codegen_core type=\"hexBinary\" length=\"4\">00000001</codegen_core>\n",
        "  <max_size type=\"hexBinary\" length=\"4\">80000000</max_size>\n",
        "  <max_codesize type=\"hexBinary\" length=\"4\">0e000000</max_codesize>\n",
        "  <overlay_arena type=\"hexBinary\" length=\"4\">00000000</overlay_arena>\n",
        "  <permissions type=\"complex\">\n",
    ));
    for (idx, (grp, mask)) in perms.iter().enumerate() {
        xml.push_str(&format!(
            "    <p{idx} type=\"complex\"><group type=\"unsignedInt\" length=\"4\">{grp}</group><mask type=\"hexBinary\" length=\"8\">{mask}</mask></p{idx}>\n"
        ));
    }
    xml.push_str(concat!(
        "  </permissions>\n",
        "  <default_stack0_size type=\"hexBinary\" length=\"4\">00000000</default_stack0_size>\n",
        "  <default_stack1_size type=\"hexBinary\" length=\"4\">00000000</default_stack1_size>\n",
        "  <default_stack2_size type=\"hexBinary\" length=\"4\">00000000</default_stack2_size>\n",
        "  <default_redzone0_size type=\"hexBinary\" length=\"4\">00000000</default_redzone0_size>\n",
        "  <default_redzone1_size type=\"hexBinary\" length=\"4\">00000000</default_redzone1_size>\n",
        "  <default_redzone2_size type=\"hexBinary\" length=\"4\">00000000</default_redzone2_size>\n",
        "  <exception_stack0_size type=\"hexBinary\" length=\"4\">00001000</exception_stack0_size>\n",
        "  <exception_stack1_size type=\"hexBinary\" length=\"4\">00001000</exception_stack1_size>\n",
        "  <exception_stack2_size type=\"hexBinary\" length=\"4\">00001000</exception_stack2_size>\n",
        "  <num_codearea_heap_blocks type=\"unsignedInt\" length=\"4\">0</num_codearea_heap_blocks>\n",
        "  <num_workarea_heap_blocks type=\"unsignedInt\" length=\"4\">0</num_workarea_heap_blocks>\n",
        "</app>\n"
    ));
    xml.into_bytes()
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
            "  <group_id type=\"hexBinary\" length=\"4\">00010000</group_id>\n",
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
            "  <bg_daemon_enable type=\"unsignedInt\" length=\"4\">1</bg_daemon_enable>\n",
            "  <olv_accesskey type=\"unsignedInt\" length=\"4\">0</olv_accesskey>\n",
            "  <wood_tin type=\"unsignedInt\" length=\"4\">0</wood_tin>\n",
            "  <e_manual type=\"unsignedInt\" length=\"4\">0</e_manual>\n",
            "  <e_manual_version type=\"unsignedInt\" length=\"4\">0</e_manual_version>\n",
            "  <region type=\"hexBinary\" length=\"4\">FFFFFFFF</region>\n",
            "  <drc_use type=\"unsignedInt\" length=\"4\">1</drc_use>\n",
            "  <network_use type=\"unsignedInt\" length=\"4\">0</network_use>\n",
            "  <online_account_use type=\"unsignedInt\" length=\"4\">0</online_account_use>\n",
            "  <direct_boot type=\"unsignedInt\" length=\"4\">0</direct_boot>\n",
            "  <reserved_flag0 type=\"hexBinary\" length=\"4\">00000000</reserved_flag0>\n",
            "  <reserved_flag6 type=\"hexBinary\" length=\"4\">00000003</reserved_flag6>\n",
            "  <ext_dev_nunchaku type=\"unsignedInt\" length=\"4\">0</ext_dev_nunchaku>\n",
            "  <ext_dev_classic type=\"unsignedInt\" length=\"4\">0</ext_dev_classic>\n",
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
            "  <shortname_{lang} type=\"string\" length=\"256\">Buckshot Roulette</shortname_{lang}>\n"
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

/// Returns `true` for repository/build/tool paths (e.g. `.git/hooks/*.sample`,
/// `ports/`, `tools/`, `backups/`) that must NEVER be scanned as Godot assets.
/// Note `.godot/` and `.assets/` are deliberately preserved.
pub fn is_excluded_buckshot_rel_path(rel: &str) -> bool {
    let norm = rel.replace('\\', "/");
    let low = norm.trim_start_matches("./").to_ascii_lowercase();
    let top_excluded = [
        "ports/",
        "tools/",
        "backups/",
        "builds/",
        "releases/",
        "output/",
        "tmp/",
        "nuspacker-master/",
        "wiiu-api_examples/",
        "docs/",
        "godotretro/",
        "content/",
    ];
    if top_excluded.iter().any(|p| low.starts_with(p)) {
        return true;
    }
    low.split('/').any(|seg| {
        matches!(
            seg,
            ".git" | ".venv" | "__pycache__" | ".vs" | ".vscode" | ".idea" | "node_modules"
        )
    })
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
        if is_excluded_buckshot_rel_path(&e.path) {
            continue;
        }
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

/// Godot 4 Binary Resource (`RSRC`) Variant representation capturing all geometry,
/// scene, animation, material, and resource property types needed for Buckshot BYOA.
#[derive(Debug, Clone)]
pub enum RsrcVariant {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Vec2([f32; 2]),
    Rect2([f32; 4]),
    Vec3([f32; 3]),
    Quat([f32; 4]),
    Color([f32; 4]),
    Vec4([f32; 4]),
    Aabb([f32; 6]),
    Basis([f32; 9]),
    Transform2D([f32; 6]),
    Transform3D([f32; 12]),
    NodePath {
        absolute: bool,
        names: Vec<String>,
        subnames: Vec<String>,
    },
    ObjEmpty,
    ObjExternal {
        rtype: String,
        path: String,
    },
    ObjInternal(usize),
    ObjExternalIdx(usize),
    Dict(Vec<(RsrcVariant, RsrcVariant)>),
    RawArray(Vec<u8>),
    Int32Array(Vec<i32>),
    Float32Array(Vec<f32>),
    Vec2Array(Vec<[f32; 2]>),
    Vec3Array(Vec<[f32; 3]>),
    ColorArray(Vec<[f32; 4]>),
    Int64Array(Vec<i64>),
    Float64Array(Vec<f64>),
    Array(Vec<RsrcVariant>),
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
    pub strings: Vec<String>,
    pub ext_resources: Vec<(String, String)>,
    pub int_paths: Vec<String>,
    pub objects: Vec<RsrcInternalObject>,
}

fn read_u16_le(data: &[u8], pos: &mut usize) -> Result<u16> {
    ensure!(*pos + 2 <= data.len(), "RSRC unexpected EOF reading u16");
    let v = u16::from_le_bytes(data[*pos..*pos + 2].try_into()?);
    *pos += 2;
    Ok(v)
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

fn read_rsrc_f32_tuple<const N: usize>(data: &[u8], pos: &mut usize) -> Result<[f32; N]> {
    let mut arr = [0.0f32; N];
    for v in &mut arr {
        *v = read_f32_le(data, pos)?;
    }
    Ok(arr)
}

fn read_rsrc_variant(data: &[u8], pos: &mut usize, strings: &[String]) -> Result<RsrcVariant> {
    let vtype = read_u32_le(data, pos)?;
    match vtype {
        1 => Ok(RsrcVariant::Nil),
        2 => Ok(RsrcVariant::Bool(read_u32_le(data, pos)? != 0)),
        3 => Ok(RsrcVariant::Int(read_i32_le(data, pos)? as i64)),
        4 => Ok(RsrcVariant::Float(read_f32_le(data, pos)? as f64)),
        5 | 25 | 44 => Ok(RsrcVariant::String(read_rsrc_string(data, pos)?)),
        40 => Ok(RsrcVariant::Int(read_u64_le(data, pos)? as i64)),
        41 => Ok(RsrcVariant::Float(read_f64_le(data, pos)?)),
        6 | 10 => Ok(RsrcVariant::Vec2(read_rsrc_f32_tuple(data, pos)?)),
        7 => Ok(RsrcVariant::Rect2(read_rsrc_f32_tuple(data, pos)?)),
        8 | 12 => Ok(RsrcVariant::Vec3(read_rsrc_f32_tuple(data, pos)?)),
        11 | 13 | 50 => Ok(RsrcVariant::Vec4(read_rsrc_f32_tuple(data, pos)?)),
        14 => Ok(RsrcVariant::Quat(read_rsrc_f32_tuple(data, pos)?)),
        20 => Ok(RsrcVariant::Color(read_rsrc_f32_tuple(data, pos)?)),
        15 => Ok(RsrcVariant::Aabb(read_rsrc_f32_tuple(data, pos)?)),
        16 => Ok(RsrcVariant::Basis(read_rsrc_f32_tuple(data, pos)?)),
        17 => Ok(RsrcVariant::Transform3D(read_rsrc_f32_tuple(data, pos)?)),
        18 => Ok(RsrcVariant::Transform2D(read_rsrc_f32_tuple(data, pos)?)),
        22 => {
            let nc = read_u16_le(data, pos)? as usize;
            let snc_raw = read_u16_le(data, pos)?;
            let absolute = (snc_raw & 0x8000) != 0;
            let snc = (snc_raw & 0x7FFF) as usize;
            let mut names = Vec::with_capacity(nc);
            for _ in 0..nc {
                let idx = read_u32_le(data, pos)? as usize;
                names.push(strings.get(idx).cloned().unwrap_or_default());
            }
            let mut subnames = Vec::with_capacity(snc);
            for _ in 0..snc {
                let idx = read_u32_le(data, pos)? as usize;
                subnames.push(strings.get(idx).cloned().unwrap_or_default());
            }
            Ok(RsrcVariant::NodePath {
                absolute,
                names,
                subnames,
            })
        }
        23 => {
            *pos += 4;
            Ok(RsrcVariant::Unsupported(23))
        }
        24 => {
            let obj_type = read_u32_le(data, pos)?;
            match obj_type {
                0 => Ok(RsrcVariant::ObjEmpty),
                1 => {
                    let rtype = read_rsrc_string(data, pos)?;
                    let path = read_rsrc_string(data, pos)?;
                    Ok(RsrcVariant::ObjExternal { rtype, path })
                }
                2 => {
                    let idx = read_u32_le(data, pos)? as usize;
                    Ok(RsrcVariant::ObjInternal(idx))
                }
                3 => {
                    let idx = read_u32_le(data, pos)? as usize;
                    Ok(RsrcVariant::ObjExternalIdx(idx))
                }
                _ => bail!("Unsupported RSRC object ref type {obj_type}"),
            }
        }
        26 | 28 => {
            let count = (read_u32_le(data, pos)? & 0x7FFF_FFFF) as usize;
            let mut pairs = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                let k = read_rsrc_variant(data, pos, strings)?;
                let v = read_rsrc_variant(data, pos, strings)?;
                pairs.push((k, v));
            }
            Ok(RsrcVariant::Dict(pairs))
        }
        30 => {
            let count = (read_u32_le(data, pos)? & 0x7FFF_FFFF) as usize;
            let mut items = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                items.push(read_rsrc_variant(data, pos, strings)?);
            }
            Ok(RsrcVariant::Array(items))
        }
        31 => {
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
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 4 <= data.len(), "RSRC INT32_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_i32_le(data, pos)?);
            }
            Ok(RsrcVariant::Int32Array(vals))
        }
        33 => {
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 4 <= data.len(), "RSRC FLOAT32_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_f32_le(data, pos)?);
            }
            Ok(RsrcVariant::Float32Array(vals))
        }
        34 => {
            let count = read_u32_le(data, pos)? as usize;
            let mut out = Vec::with_capacity(count);
            for _ in 0..count {
                out.push(RsrcVariant::String(read_rsrc_string(data, pos)?));
            }
            Ok(RsrcVariant::Array(out))
        }
        35 => {
            // Godot 4 VARIANT_PACKED_VECTOR3_ARRAY = 35
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 12 <= data.len(), "RSRC VECTOR3_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_rsrc_f32_tuple(data, pos)?);
            }
            Ok(RsrcVariant::Vec3Array(vals))
        }
        36 => {
            // Godot 4 VARIANT_PACKED_COLOR_ARRAY = 36
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 16 <= data.len(), "RSRC COLOR_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_rsrc_f32_tuple(data, pos)?);
            }
            Ok(RsrcVariant::ColorArray(vals))
        }
        37 => {
            // Godot 4 VARIANT_PACKED_VECTOR2_ARRAY = 37
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 8 <= data.len(), "RSRC VECTOR2_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_rsrc_f32_tuple(data, pos)?);
            }
            Ok(RsrcVariant::Vec2Array(vals))
        }
        42 | 43 => Ok(RsrcVariant::Nil), // Callable / Signal (zero payload in RSRC)
        45 => {
            *pos += 8;
            Ok(RsrcVariant::Unsupported(45))
        }
        46 | 51 => {
            *pos += 16;
            Ok(RsrcVariant::Unsupported(vtype))
        }
        47 => {
            *pos += 12;
            Ok(RsrcVariant::Unsupported(47))
        }
        48 => {
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 8 <= data.len(), "RSRC PACKED_INT64_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_u64_le(data, pos)? as i64);
            }
            Ok(RsrcVariant::Int64Array(vals))
        }
        49 => {
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 8 <= data.len(), "RSRC PACKED_FLOAT64_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_f64_le(data, pos)?);
            }
            Ok(RsrcVariant::Float64Array(vals))
        }
        52 => {
            // VARIANT_PROJECTION (16 x f32)
            ensure!(*pos + 64 <= data.len(), "RSRC PROJECTION out of bounds");
            *pos += 64;
            Ok(RsrcVariant::Unsupported(52))
        }
        53 => {
            // VARIANT_PACKED_VECTOR4_ARRAY (Godot 4.3+)
            let count = read_u32_le(data, pos)? as usize;
            ensure!(*pos + count * 16 <= data.len(), "RSRC VECTOR4_ARRAY out of bounds");
            let mut vals = Vec::with_capacity(count);
            for _ in 0..count {
                vals.push(read_rsrc_f32_tuple(data, pos)?);
            }
            Ok(RsrcVariant::ColorArray(vals))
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
    let mut ext_resources = Vec::with_capacity(ext_count);
    for _ in 0..ext_count {
        let et = read_rsrc_string(&data, &mut pos)?;
        let ep = read_rsrc_string(&data, &mut pos)?;
        if (flags & 2) != 0 {
            // FORMAT_FLAG_UIDS = 2
            let _euid = read_u64_le(&data, &mut pos)?;
        }
        ext_resources.push((et, ep));
    }

    let int_count = read_u32_le(&data, &mut pos)? as usize;
    let mut int_paths = Vec::with_capacity(int_count);
    let mut int_offsets = Vec::with_capacity(int_count);
    for _ in 0..int_count {
        let ipath = read_rsrc_string(&data, &mut pos)?;
        let ioff = read_u64_le(&data, &mut pos)? as usize;
        int_paths.push(ipath);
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

    Ok(RsrcFile {
        rtype,
        strings,
        ext_resources,
        int_paths,
        objects,
    })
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
        3 => {
            // Godot 4.3+ AudioStreamWAV QOA (Quite OK Audio)
            decode_godot_qoa(bytes)?
        }
        other => bail!("Unsupported AudioStreamWAV format {other}"),
    };
    Ok((pcm, mix_rate, channels))
}

/// Pure-Rust decoder for QOA (`qoaf` container, Godot 4.3+ `AudioStreamWAV::FORMAT_QOA`).
fn decode_godot_qoa(data: &[u8]) -> Result<Vec<i16>> {
    ensure!(data.len() >= 16 && &data[0..4] == b"qoaf", "Invalid QOA magic");
    let total_samples = u32::from_be_bytes(data[4..8].try_into()?) as usize;
    const SCALEFACTOR_TAB: [i32; 16] = [
        1, 7, 21, 45, 84, 138, 211, 304, 421, 562, 731, 928, 1157, 1419, 1715, 2048,
    ];
    const RECIP_TAB: [f64; 8] = [0.75, -0.75, 2.5, -2.5, 4.5, -4.5, 7.0, -7.0];

    let mut pos = 8usize;
    let mut out = Vec::with_capacity(total_samples * 2);
    while pos + 8 <= data.len() {
        let ch = data[pos] as usize;
        let _sr = u32::from_be_bytes([0, data[pos + 1], data[pos + 2], data[pos + 3]]);
        let fsamples = u16::from_be_bytes([data[pos + 4], data[pos + 5]]) as usize;
        let fsize = u16::from_be_bytes([data[pos + 6], data[pos + 7]]) as usize;
        pos += 8;
        if ch == 0 || fsamples == 0 || fsize == 0 {
            break;
        }
        ensure!(pos + ch * 16 <= data.len(), "Truncated QOA LMS state");
        let mut history = vec![[0i32; 4]; ch];
        let mut weights = vec![[0i32; 4]; ch];
        for c in 0..ch {
            for k in 0..4 {
                history[c][k] = i16::from_be_bytes([data[pos], data[pos + 1]]) as i32;
                pos += 2;
            }
            for k in 0..4 {
                weights[c][k] = i16::from_be_bytes([data[pos], data[pos + 1]]) as i32;
                pos += 2;
            }
        }
        let base_idx = out.len();
        out.resize(base_idx + fsamples * ch, 0);
        let slices = (fsamples + 19) / 20;
        for si in 0..slices {
            let s_start = si * 20;
            let s_len = (fsamples - s_start).min(20);
            for c in 0..ch {
                ensure!(pos + 8 <= data.len(), "Truncated QOA slice");
                let mut slice = u64::from_be_bytes(data[pos..pos + 8].try_into()?);
                pos += 8;
                let sf = SCALEFACTOR_TAB[((slice >> 60) & 0xF) as usize] as f64;
                for i in 0..s_len {
                    let q = ((slice >> 57) & 0x7) as usize;
                    slice <<= 3;
                    let mut p = 0i32;
                    for k in 0..4 {
                        p += history[c][k] * weights[c][k];
                    }
                    p >>= 13;
                    let r = (sf * RECIP_TAB[q]).round() as i32;
                    let s = (p + r).clamp(i16::MIN as i32, i16::MAX as i32);
                    let delta = r >> 4;
                    for k in 0..4 {
                        weights[c][k] += if history[c][k] < 0 { -delta } else { delta };
                    }
                    history[c][0] = history[c][1];
                    history[c][1] = history[c][2];
                    history[c][2] = history[c][3];
                    history[c][3] = s;
                    out[base_idx + (s_start + i) * ch + c] = s as i16;
                }
            }
        }
    }
    Ok(out)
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
        // `ui_renderer.h` computes `dy = baseline + bearingY` in Y-down screen space,
        // matching PIL `getbbox(ch, anchor="ls").y0` where pixels above baseline are negative.
        let bearing_y = if h > 0 { -(metrics.ymin + h as i32) } else { 0 };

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
// Section 8B.1: Unified Godot VFS, Resource/Scene AST (`GodotDoc`), ECFG & AudioBus
// ============================================================================

#[allow(dead_code)]
#[derive(Debug, Clone)]
enum GodotVal {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Quat([f32; 4]),
    Color([f32; 4]),
    Rect2([f32; 4]),
    Aabb([f32; 6]),
    Basis([f32; 9]),
    Transform3D([f32; 12]),
    NodePath { path: String, subnames: String },
    ExtId(String),
    SubId(String),
    Array { elem_type: Option<String>, items: Vec<GodotVal> },
    Dict(Vec<(String, GodotVal)>),
    Bytes(Vec<u8>),
    I32Array(Vec<i32>),
    F32Array(Vec<f32>),
    Vec2Array(Vec<[f32; 2]>),
    Vec3Array(Vec<[f32; 3]>),
}

impl GodotVal {
    fn as_f32(&self) -> Option<f32> {
        match self {
            GodotVal::Float(v) => Some(*v as f32),
            GodotVal::Int(v) => Some(*v as f32),
            _ => None,
        }
    }
    fn as_i64(&self) -> Option<i64> {
        match self {
            GodotVal::Int(v) => Some(*v),
            GodotVal::Float(v) => Some(*v as i64),
            GodotVal::Bool(b) => Some(if *b { 1 } else { 0 }),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            GodotVal::Bool(b) => Some(*b),
            GodotVal::Int(v) => Some(*v != 0),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            GodotVal::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_vec2(&self) -> Option<[f32; 2]> {
        match self {
            GodotVal::Vec2(v) => Some(*v),
            _ => None,
        }
    }
    fn as_vec3(&self) -> Option<[f32; 3]> {
        match self {
            GodotVal::Vec3(v) => Some(*v),
            _ => None,
        }
    }
    fn as_color(&self) -> Option<[f32; 4]> {
        match self {
            GodotVal::Color(v) | GodotVal::Vec4(v) => Some(*v),
            _ => None,
        }
    }
    fn as_transform3d(&self) -> Option<[f32; 12]> {
        match self {
            GodotVal::Transform3D(t) => Some(*t),
            _ => None,
        }
    }
    fn as_node_path_full(&self) -> Option<String> {
        match self {
            GodotVal::NodePath { path, subnames } => {
                if subnames.is_empty() {
                    Some(path.clone())
                } else if path == "." || path.is_empty() {
                    Some(format!(":{subnames}"))
                } else {
                    Some(format!("{path}:{subnames}"))
                }
            }
            GodotVal::Str(s) => Some(s.clone()),
            _ => None,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
struct GodotSubResource {
    id: String,
    rtype: String,
    props: BTreeMap<String, GodotVal>,
}

#[derive(Debug, Clone)]
struct GodotNodeSection {
    name: String,
    rtype: String,
    parent: String,
    instance_id: String,
    props: Vec<(String, GodotVal)>,
    #[allow(dead_code)]
    groups: Vec<String>,
}

#[derive(Debug, Clone)]
struct GodotConnSection {
    signal: String,
    from: String,
    to: String,
    method: String,
    flags: u32,
    unbinds: u32,
    binds: Vec<GodotVal>,
}

#[derive(Debug, Clone)]
struct GodotDoc {
    #[allow(dead_code)]
    rtype: String,
    /// ext_id -> (type, normalized res path)
    ext_resources: HashMap<String, (String, String)>,
    /// sub_id -> GodotSubResource
    sub_resources: HashMap<String, GodotSubResource>,
    nodes: Vec<GodotNodeSection>,
    connections: Vec<GodotConnSection>,
    /// Root resource props (for .tres/.res files like Theme, Material, BusLayout)
    root_props: BTreeMap<String, GodotVal>,
}

fn normalize_res_rel(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    if let Some(rest) = s.strip_prefix("res://") {
        s = rest.to_string();
    }
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s.trim_start_matches('/').to_string()
}

struct BuckshotVfs {
    source: Arc<dyn VirtualSource>,
    layout: BuckshotSourceLayout,
    entries: Vec<VirtualEntry>,
    ci_map: HashMap<String, String>,
    remap_map: HashMap<String, String>,
    import_map: HashMap<String, String>,
    reverse_import: HashMap<String, Vec<String>>,
    glb_by_name: HashMap<String, String>,
}

impl BuckshotVfs {
    fn open(resolved: &ResolvedBuckshotSource) -> Result<Self> {
        let all = resolved.source.list_entries()?;
        let entries: Vec<VirtualEntry> = all
            .into_iter()
            .filter(|e| !is_excluded_buckshot_rel_path(&e.path))
            .collect();
        let mut ci_map = HashMap::with_capacity(entries.len());
        let mut remap_map = HashMap::new();
        let mut glb_by_name = HashMap::new();

        for e in &entries {
            let norm = normalize_res_rel(&e.path);
            let low = norm.to_ascii_lowercase();
            ci_map.entry(low.clone()).or_insert_with(|| e.path.clone());
            if low.ends_with(".glb") || low.ends_with(".gltf") {
                if let Some(fname) = Path::new(&low).file_name().and_then(|s| s.to_str()) {
                    glb_by_name.entry(fname.to_string()).or_insert_with(|| e.path.clone());
                }
            }
            if low.ends_with(".remap") && e.size <= 32 * 1024 {
                if let Ok(raw) = resolved.source.read_file(&e.path) {
                    if let Ok(txt) = std::str::from_utf8(&raw) {
                        let orig = low.trim_end_matches(".remap").to_string();
                        for line in txt.lines() {
                            if let Some(rest) = line.trim().strip_prefix("path=\"res://") {
                                if let Some(target) = rest.strip_suffix('"') {
                                    remap_map.insert(orig.clone(), normalize_res_rel(target));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        let import_map = build_godot_import_map(resolved.source.as_ref(), &entries);
        let mut reverse_import: HashMap<String, Vec<String>> = HashMap::new();
        for (imp, orig) in &import_map {
            reverse_import
                .entry(normalize_res_rel(orig).to_ascii_lowercase())
                .or_default()
                .push(imp.clone());
        }
        for v in reverse_import.values_mut() {
            v.sort();
        }

        Ok(Self {
            source: resolved.source.clone(),
            layout: resolved.layout,
            entries,
            ci_map,
            remap_map,
            import_map,
            reverse_import,
            glb_by_name,
        })
    }

    fn resolve_file(&self, res_path: &str) -> Option<String> {
        let low = normalize_res_rel(res_path).to_ascii_lowercase();
        if self.layout == BuckshotSourceLayout::ExtractedProject {
            if let Some(p) = self.ci_map.get(&low) {
                return Some(p.clone());
            }
            let assets_pref = format!(".assets/{low}");
            if let Some(p) = self.ci_map.get(&assets_pref) {
                return Some(p.clone());
            }
            if let Some(remapped) = self.remap_map.get(&low) {
                if let Some(p) = self.ci_map.get(&remapped.to_ascii_lowercase()) {
                    return Some(p.clone());
                }
            }
        } else {
            if let Some(remapped) = self.remap_map.get(&low) {
                if let Some(p) = self.ci_map.get(&remapped.to_ascii_lowercase()) {
                    return Some(p.clone());
                }
            }
            if let Some(p) = self.ci_map.get(&low) {
                return Some(p.clone());
            }
            let assets_pref = format!(".assets/{low}");
            if let Some(p) = self.ci_map.get(&assets_pref) {
                return Some(p.clone());
            }
        }
        if let Some(imps) = self.reverse_import.get(&low) {
            for imp in imps {
                if let Some(p) = self.ci_map.get(&imp.to_ascii_lowercase()) {
                    return Some(p.clone());
                }
            }
        }
        if low.ends_with(".glb") || low.ends_with(".gltf") {
            if let Some(fname) = Path::new(&low).file_name().and_then(|s| s.to_str()) {
                if let Some(p) = self.glb_by_name.get(fname) {
                    return Some(p.clone());
                }
            }
        }
        if low.ends_with(".tscn") {
            let alt = format!("{}.scn", low.trim_end_matches(".tscn"));
            if let Some(p) = self.ci_map.get(&alt) {
                return Some(p.clone());
            }
        } else if low.ends_with(".tres") {
            let alt = format!("{}.res", low.trim_end_matches(".tres"));
            if let Some(p) = self.ci_map.get(&alt) {
                return Some(p.clone());
            }
        }
        None
    }

    fn exists_logical(&self, res_path: &str) -> bool {
        self.resolve_file(res_path).is_some()
    }

    fn read_logical(&self, res_path: &str) -> Result<(String, Vec<u8>)> {
        let actual = self
            .resolve_file(res_path)
            .ok_or_else(|| anyhow!("Missing Godot resource: {res_path}"))?;
        let data = self.source.read_file(&actual)?;
        Ok((actual, data))
    }

    fn load_doc(&self, res_path: &str) -> Result<(String, GodotDoc)> {
        let (actual, raw) = self.read_logical(res_path)?;
        if has_rsrc_or_rscc_magic(&raw) {
            let rsrc = parse_godot_rsrc(&raw)
                .with_context(|| format!("in RSRC {res_path} ({actual})"))?;
            let doc = rsrc_to_godot_doc(rsrc)?;
            Ok((actual, doc))
        } else {
            let text = std::str::from_utf8(&raw)
                .with_context(|| format!("Non-UTF8 Godot text resource: {actual}"))?;
            Ok((actual, parse_tscn_or_tres(text)?))
        }
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    ensure!(clean.len() % 4 == 0, "Invalid base64 length");
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0]).context("Invalid base64 char")? as u32;
        let b = val(chunk[1]).context("Invalid base64 char")? as u32;
        let c = if chunk[2] == b'=' { 0 } else { val(chunk[2]).context("Invalid base64 char")? as u32 };
        let d = if chunk[3] == b'=' { 0 } else { val(chunk[3]).context("Invalid base64 char")? as u32 };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn unescape_godot_quoted(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn split_top_level_delim(text: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth_p = 0i32;
    let mut depth_b = 0i32;
    let mut depth_c = 0i32;
    let mut in_str = false;
    let mut escape = false;
    for ch in text.chars() {
        if in_str {
            cur.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                cur.push(ch);
            }
            '(' => {
                depth_p += 1;
                cur.push(ch);
            }
            ')' => {
                depth_p = (depth_p - 1).max(0);
                cur.push(ch);
            }
            '[' => {
                depth_b += 1;
                cur.push(ch);
            }
            ']' => {
                depth_b = (depth_b - 1).max(0);
                cur.push(ch);
            }
            '{' => {
                depth_c += 1;
                cur.push(ch);
            }
            '}' => {
                depth_c = (depth_c - 1).max(0);
                cur.push(ch);
            }
            c if c == sep && depth_p == 0 && depth_b == 0 && depth_c == 0 => {
                let t = cur.trim();
                if !t.is_empty() {
                    out.push(t.to_string());
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        out.push(t.to_string());
    }
    out
}

fn parse_f32_csv(inner: &str) -> Vec<f32> {
    inner
        .split(',')
        .filter_map(|p| {
            let t = p.trim();
            if t.is_empty() {
                return None;
            }
            t.parse::<f32>().ok().filter(|v| v.is_finite())
        })
        .collect()
}

fn parse_header_attrs(body: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let kstart = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = &body[kstart..i];
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'=') {
            i += 1;
        }
        if key.is_empty() || i >= bytes.len() {
            break;
        }
        if bytes[i] == b'"' {
            i += 1;
            let mut val = String::new();
            let rest = &body[i..];
            let mut consumed = 0usize;
            let mut esc = false;
            for (off, ch) in rest.char_indices() {
                if esc {
                    val.push(ch);
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    consumed = off + 1;
                    break;
                } else {
                    val.push(ch);
                }
            }
            if consumed == 0 {
                break;
            }
            i += consumed;
            map.insert(key.to_string(), val);
        } else {
            // Handle ExtResource("1"), PackedStringArray(...), [...] etc.
            let vstart = i;
            let mut depth = 0i32;
            let mut in_s = false;
            let mut esc = false;
            for (off, ch) in body[i..].char_indices() {
                if in_s {
                    if esc {
                        esc = false;
                    } else if ch == '\\' {
                        esc = true;
                    } else if ch == '"' {
                        in_s = false;
                    }
                    continue;
                }
                match ch {
                    '"' => in_s = true,
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth = (depth - 1).max(0),
                    c if c.is_ascii_whitespace() && depth == 0 => {
                        i = vstart + off;
                        map.insert(key.to_string(), body[vstart..i].to_string());
                        break;
                    }
                    _ => {}
                }
                if i + off + ch.len_utf8() == body.len() {
                    i = body.len();
                    map.insert(key.to_string(), body[vstart..i].to_string());
                    break;
                }
            }
        }
    }
    map
}

fn parse_tscn_val(raw: &str) -> GodotVal {
    let s = raw.trim();
    if s.is_empty() || s == "null" {
        return GodotVal::Nil;
    }
    if s == "true" {
        return GodotVal::Bool(true);
    }
    if s == "false" {
        return GodotVal::Bool(false);
    }
    if let Some(rest) = s.strip_prefix("&\"") {
        if let Some(inner) = rest.strip_suffix('"') {
            return GodotVal::Str(unescape_godot_quoted(inner));
        }
    }
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        return GodotVal::Str(unescape_godot_quoted(&s[1..s.len() - 1]));
    }
    if let Some(inner) = s.strip_prefix("ExtResource(\"").and_then(|x| x.strip_suffix("\")")) {
        return GodotVal::ExtId(inner.to_string());
    }
    if let Some(inner) = s.strip_prefix("SubResource(\"").and_then(|x| x.strip_suffix("\")")) {
        return GodotVal::SubId(inner.to_string());
    }
    if let Some(inner) = s.strip_prefix("NodePath(\"").and_then(|x| x.strip_suffix("\")")) {
        return GodotVal::NodePath {
            path: unescape_godot_quoted(inner),
            subnames: String::new(),
        };
    }
    if let Some(inner) = s.strip_prefix("Vector2(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 2 {
            return GodotVal::Vec2([v[0], v[1]]);
        }
    }
    if let Some(inner) = s.strip_prefix("Vector3(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 3 {
            return GodotVal::Vec3([v[0], v[1], v[2]]);
        }
    }
    if let Some(inner) = s.strip_prefix("Vector4(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 4 {
            return GodotVal::Vec4([v[0], v[1], v[2], v[3]]);
        }
    }
    if let Some(inner) = s.strip_prefix("Quaternion(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 4 {
            return GodotVal::Quat([v[0], v[1], v[2], v[3]]);
        }
    }
    if let Some(inner) = s.strip_prefix("Color(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 4 {
            return GodotVal::Color([v[0], v[1], v[2], v[3]]);
        }
    }
    if let Some(inner) = s.strip_prefix("Rect2(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 4 {
            return GodotVal::Rect2([v[0], v[1], v[2], v[3]]);
        }
    }
    if let Some(inner) = s.strip_prefix("AABB(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 6 {
            return GodotVal::Aabb([v[0], v[1], v[2], v[3], v[4], v[5]]);
        }
    }
    if let Some(inner) = s.strip_prefix("Basis(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 9 {
            return GodotVal::Basis(v.try_into().unwrap());
        }
    }
    if let Some(inner) = s.strip_prefix("Transform3D(").and_then(|x| x.strip_suffix(')')) {
        let v = parse_f32_csv(inner);
        if v.len() == 12 {
            return GodotVal::Transform3D(v.try_into().unwrap());
        }
    }
    if let Some(inner) = s.strip_prefix("PackedByteArray(").and_then(|x| x.strip_suffix(')')) {
        let t = inner.trim();
        if t.starts_with('"') && t.ends_with('"') && t.len() >= 2 {
            if let Ok(b) = decode_base64(&t[1..t.len() - 1]) {
                return GodotVal::Bytes(b);
            }
        }
        let bytes: Vec<u8> = t
            .split(',')
            .filter_map(|x| x.trim().parse::<i32>().ok().map(|v| (v & 0xFF) as u8))
            .collect();
        return GodotVal::Bytes(bytes);
    }
    if let Some(inner) = s.strip_prefix("PackedInt32Array(").and_then(|x| x.strip_suffix(')')) {
        let vals = inner
            .split(',')
            .filter_map(|x| x.trim().parse::<i32>().ok())
            .collect();
        return GodotVal::I32Array(vals);
    }
    if let Some(inner) = s.strip_prefix("PackedFloat32Array(").and_then(|x| x.strip_suffix(')')) {
        return GodotVal::F32Array(parse_f32_csv(inner));
    }
    if let Some(inner) = s.strip_prefix("PackedVector2Array(").and_then(|x| x.strip_suffix(')')) {
        let vals = parse_f32_csv(inner);
        let pts = vals.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
        return GodotVal::Vec2Array(pts);
    }
    if let Some(inner) = s.strip_prefix("PackedVector3Array(").and_then(|x| x.strip_suffix(')')) {
        let vals = parse_f32_csv(inner);
        let pts = vals.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        return GodotVal::Vec3Array(pts);
    }
    if let Some(inner) = s.strip_prefix("PackedStringArray(").and_then(|x| x.strip_suffix(')')) {
        let items = split_top_level_delim(inner, ',')
            .into_iter()
            .map(|it| parse_tscn_val(&it))
            .collect();
        return GodotVal::Array {
            elem_type: Some("String".to_string()),
            items,
        };
    }
    if let Some(inner) = s.strip_prefix("PackedColorArray(").and_then(|x| x.strip_suffix(')')) {
        let vals = parse_f32_csv(inner);
        let items = vals
            .chunks_exact(4)
            .map(|c| GodotVal::Color([c[0], c[1], c[2], c[3]]))
            .collect();
        return GodotVal::Array {
            elem_type: Some("Color".to_string()),
            items,
        };
    }
    if let Some(rest) = s.strip_prefix("Array[") {
        if let Some(split_at) = rest.find("]([") {
            let elem_type = rest[..split_at].trim().to_string();
            let body = rest[split_at + 3..].strip_suffix("])").unwrap_or("");
            let items = split_top_level_delim(body, ',')
                .into_iter()
                .map(|it| parse_tscn_val(&it))
                .collect();
            return GodotVal::Array {
                elem_type: Some(elem_type),
                items,
            };
        }
    }
    if s.starts_with('[') && s.ends_with(']') {
        let items = split_top_level_delim(&s[1..s.len() - 1], ',')
            .into_iter()
            .map(|it| parse_tscn_val(&it))
            .collect();
        return GodotVal::Array {
            elem_type: None,
            items,
        };
    }
    if s.starts_with('{') && s.ends_with('}') {
        let entries = split_top_level_delim(&s[1..s.len() - 1], ',');
        let mut pairs = Vec::with_capacity(entries.len());
        for ent in entries {
            let kv = split_top_level_delim(&ent, ':');
            if kv.len() >= 2 {
                let raw_k = kv[0].trim();
                let k = match parse_tscn_val(raw_k) {
                    GodotVal::Str(ks) => ks,
                    _ => raw_k.trim_matches('"').to_string(),
                };
                let rhs = kv[1..].join(":");
                pairs.push((k, parse_tscn_val(&rhs)));
            }
        }
        return GodotVal::Dict(pairs);
    }
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        if let Ok(iv) = s.parse::<i64>() {
            return GodotVal::Int(iv);
        }
    }
    if let Ok(fv) = s.parse::<f64>() {
        return GodotVal::Float(fv);
    }
    GodotVal::Str(s.to_string())
}

fn parse_tscn_or_tres(text: &str) -> Result<GodotDoc> {
    enum SecKind {
        Resource,
        SubResource { id: String, rtype: String },
        Node {
            name: String,
            rtype: String,
            parent: String,
            instance_id: String,
            groups: Vec<String>,
        },
    }

    let mut rtype = String::new();
    let mut ext_resources = HashMap::new();
    let mut sub_resources = HashMap::new();
    let mut nodes = Vec::new();
    let mut connections = Vec::new();
    let mut root_props = BTreeMap::new();

    let mut cur_sec: Option<(SecKind, Vec<(String, String)>)> = None;
    let mut pending_key: Option<String> = None;
    let mut pending_val = String::new();
    let mut depth_p = 0i32;
    let mut depth_b = 0i32;
    let mut depth_c = 0i32;
    let mut in_str = false;
    let mut escape = false;

    let flush_pending = |cur: &mut Option<(SecKind, Vec<(String, String)>)>,
                         pk: &mut Option<String>,
                         pv: &mut String| {
        if let Some(key) = pk.take() {
            if let Some((_, ref mut list)) = cur {
                list.push((key, std::mem::take(pv)));
            }
        }
    };

    let finish_sec = |sec: (SecKind, Vec<(String, String)>),
                      sub_map: &mut HashMap<String, GodotSubResource>,
                      node_vec: &mut Vec<GodotNodeSection>,
                      root_map: &mut BTreeMap<String, GodotVal>| {
        match sec.0 {
            SecKind::Resource => {
                for (k, v) in sec.1 {
                    root_map.insert(k, parse_tscn_val(&v));
                }
            }
            SecKind::SubResource { id, rtype } => {
                let mut props = BTreeMap::new();
                for (k, v) in sec.1 {
                    props.insert(k, parse_tscn_val(&v));
                }
                sub_map.insert(id.clone(), GodotSubResource { id, rtype, props });
            }
            SecKind::Node {
                name,
                rtype,
                parent,
                instance_id,
                groups,
            } => {
                let props = sec.1.into_iter().map(|(k, v)| (k, parse_tscn_val(&v))).collect();
                node_vec.push(GodotNodeSection {
                    name,
                    rtype,
                    parent,
                    instance_id,
                    props,
                    groups,
                });
            }
        }
    };

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if let Some(_) = pending_key {
            if !trimmed.is_empty() {
                pending_val.push('\n');
                pending_val.push_str(raw_line);
                for ch in raw_line.chars() {
                    if in_str {
                        if escape {
                            escape = false;
                        } else if ch == '\\' {
                            escape = true;
                        } else if ch == '"' {
                            in_str = false;
                        }
                        continue;
                    }
                    match ch {
                        '"' => in_str = true,
                        '(' => depth_p += 1,
                        ')' => depth_p = (depth_p - 1).max(0),
                        '[' => depth_b += 1,
                        ']' => depth_b = (depth_b - 1).max(0),
                        '{' => depth_c += 1,
                        '}' => depth_c = (depth_c - 1).max(0),
                        _ => {}
                    }
                }
                if !in_str && depth_p <= 0 && depth_b <= 0 && depth_c <= 0 {
                    flush_pending(&mut cur_sec, &mut pending_key, &mut pending_val);
                }
            }
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            flush_pending(&mut cur_sec, &mut pending_key, &mut pending_val);
            if let Some(sec) = cur_sec.take() {
                finish_sec(sec, &mut sub_resources, &mut nodes, &mut root_props);
            }
            let inner = trimmed[1..trimmed.len() - 1].trim();
            if let Some(rest) = inner.strip_prefix("gd_scene") {
                let _ = rest;
                rtype = "PackedScene".to_string();
            } else if let Some(rest) = inner.strip_prefix("gd_resource") {
                let attrs = parse_header_attrs(rest);
                rtype = attrs.get("type").cloned().unwrap_or_default();
            } else if let Some(rest) = inner.strip_prefix("ext_resource") {
                let attrs = parse_header_attrs(rest);
                if let (Some(id), Some(path)) = (attrs.get("id"), attrs.get("path")) {
                    let et = attrs.get("type").cloned().unwrap_or_default();
                    ext_resources.insert(id.clone(), (et, normalize_res_rel(path)));
                }
            } else if let Some(rest) = inner.strip_prefix("sub_resource") {
                let attrs = parse_header_attrs(rest);
                if let (Some(id), Some(st)) = (attrs.get("id"), attrs.get("type")) {
                    cur_sec = Some((
                        SecKind::SubResource {
                            id: id.clone(),
                            rtype: st.clone(),
                        },
                        Vec::new(),
                    ));
                }
            } else if inner == "resource" {
                cur_sec = Some((SecKind::Resource, Vec::new()));
            } else if let Some(rest) = inner.strip_prefix("node") {
                let attrs = parse_header_attrs(rest);
                let name = attrs.get("name").cloned().unwrap_or_default();
                let nt = attrs.get("type").cloned().unwrap_or_default();
                let parent = attrs.get("parent").cloned().unwrap_or_default();
                let inst_raw = attrs.get("instance").cloned().unwrap_or_default();
                let instance_id = match parse_tscn_val(&inst_raw) {
                    GodotVal::ExtId(id) => id,
                    _ => String::new(),
                };
                let groups = attrs
                    .get("groups")
                    .map(|g| match parse_tscn_val(g) {
                        GodotVal::Array { items, .. } => items
                            .into_iter()
                            .filter_map(|v| v.as_str().map(ToString::to_string))
                            .collect(),
                        _ => Vec::new(),
                    })
                    .unwrap_or_default();
                cur_sec = Some((
                    SecKind::Node {
                        name,
                        rtype: nt,
                        parent,
                        instance_id,
                        groups,
                    },
                    Vec::new(),
                ));
            } else if let Some(rest) = inner.strip_prefix("connection") {
                let attrs = parse_header_attrs(rest);
                let binds = attrs
                    .get("binds")
                    .map(|b| match parse_tscn_val(b) {
                        GodotVal::Array { items, .. } => items,
                        _ => Vec::new(),
                    })
                    .unwrap_or_default();
                connections.push(GodotConnSection {
                    signal: attrs.get("signal").cloned().unwrap_or_default(),
                    from: attrs.get("from").cloned().unwrap_or_default(),
                    to: attrs.get("to").cloned().unwrap_or_default(),
                    method: attrs.get("method").cloned().unwrap_or_default(),
                    flags: attrs.get("flags").and_then(|s| s.parse().ok()).unwrap_or(2),
                    unbinds: attrs.get("unbinds").and_then(|s| s.parse().ok()).unwrap_or(0),
                    binds,
                });
            }
            continue;
        }

        if let Some((_, ref mut props)) = cur_sec {
            if let Some((k, v)) = trimmed.split_once(" = ") {
                depth_p = 0;
                depth_b = 0;
                depth_c = 0;
                in_str = false;
                escape = false;
                for ch in v.chars() {
                    if in_str {
                        if escape {
                            escape = false;
                        } else if ch == '\\' {
                            escape = true;
                        } else if ch == '"' {
                            in_str = false;
                        }
                        continue;
                    }
                    match ch {
                        '"' => in_str = true,
                        '(' => depth_p += 1,
                        ')' => depth_p = (depth_p - 1).max(0),
                        '[' => depth_b += 1,
                        ']' => depth_b = (depth_b - 1).max(0),
                        '{' => depth_c += 1,
                        '}' => depth_c = (depth_c - 1).max(0),
                        _ => {}
                    }
                }
                if !in_str && depth_p <= 0 && depth_b <= 0 && depth_c <= 0 {
                    props.push((k.trim().to_string(), v.trim().to_string()));
                } else {
                    pending_key = Some(k.trim().to_string());
                    pending_val = v.to_string();
                }
            }
        }
    }
    flush_pending(&mut cur_sec, &mut pending_key, &mut pending_val);
    if let Some(sec) = cur_sec.take() {
        finish_sec(sec, &mut sub_resources, &mut nodes, &mut root_props);
    }

    Ok(GodotDoc {
        rtype,
        ext_resources,
        sub_resources,
        nodes,
        connections,
        root_props,
    })
}

fn rsrc_variant_to_godot_val(
    var: &RsrcVariant,
    ext_resources: &mut HashMap<String, (String, String)>,
    ext_len: usize,
) -> GodotVal {
    match var {
        RsrcVariant::Nil | RsrcVariant::ObjEmpty => GodotVal::Nil,
        RsrcVariant::Bool(b) => GodotVal::Bool(*b),
        RsrcVariant::Int(v) => GodotVal::Int(*v),
        RsrcVariant::Float(v) => GodotVal::Float(*v),
        RsrcVariant::String(s) => GodotVal::Str(s.clone()),
        RsrcVariant::Vec2(v) => GodotVal::Vec2(*v),
        RsrcVariant::Vec3(v) => GodotVal::Vec3(*v),
        RsrcVariant::Vec4(v) => GodotVal::Vec4(*v),
        RsrcVariant::Quat(v) => GodotVal::Quat(*v),
        RsrcVariant::Color(v) => GodotVal::Color(*v),
        RsrcVariant::Rect2(v) => GodotVal::Rect2(*v),
        RsrcVariant::Aabb(v) => GodotVal::Aabb(*v),
        RsrcVariant::Basis(v) => GodotVal::Basis(*v),
        RsrcVariant::Transform3D(v) => GodotVal::Transform3D(*v),
        RsrcVariant::NodePath {
            names, subnames, ..
        } => {
            let p = if names.is_empty() {
                ".".to_string()
            } else {
                names.join("/")
            };
            GodotVal::NodePath {
                path: p,
                subnames: subnames.join(":"),
            }
        }
        RsrcVariant::ObjInternal(idx) => GodotVal::SubId(format!("sub_{idx}")),
        RsrcVariant::ObjExternalIdx(idx) => {
            if *idx < ext_len {
                GodotVal::ExtId(format!("ext_{idx}"))
            } else {
                GodotVal::Nil
            }
        }
        RsrcVariant::ObjExternal { rtype, path } => {
            let key = format!("inline_{}", ext_resources.len());
            ext_resources.insert(key.clone(), (rtype.clone(), normalize_res_rel(path)));
            GodotVal::ExtId(key)
        }
        RsrcVariant::Array(items) => GodotVal::Array {
            elem_type: None,
            items: items
                .iter()
                .map(|x| rsrc_variant_to_godot_val(x, ext_resources, ext_len))
                .collect(),
        },
        RsrcVariant::Dict(pairs) => {
            let out = pairs
                .iter()
                .map(|(k, v)| {
                    let ks = match k {
                        RsrcVariant::String(s) => s.clone(),
                        _ => format!("{k:?}"),
                    };
                    (ks, rsrc_variant_to_godot_val(v, ext_resources, ext_len))
                })
                .collect();
            GodotVal::Dict(out)
        }
        RsrcVariant::RawArray(b) => GodotVal::Bytes(b.clone()),
        RsrcVariant::Int32Array(v) => GodotVal::I32Array(v.clone()),
        RsrcVariant::Float32Array(v) => GodotVal::F32Array(v.clone()),
        RsrcVariant::Vec2Array(v) => GodotVal::Vec2Array(v.clone()),
        RsrcVariant::Vec3Array(v) => GodotVal::Vec3Array(v.clone()),
        RsrcVariant::Int64Array(v) => GodotVal::Array {
            elem_type: None,
            items: v.iter().map(|&x| GodotVal::Int(x)).collect(),
        },
        RsrcVariant::Float64Array(v) => GodotVal::Array {
            elem_type: None,
            items: v.iter().map(|&x| GodotVal::Float(x)).collect(),
        },
        RsrcVariant::ColorArray(v) => GodotVal::Array {
            elem_type: None,
            items: v.iter().map(|&c| GodotVal::Color(c)).collect(),
        },
        RsrcVariant::Transform2D(_) | RsrcVariant::Unsupported(_) => GodotVal::Nil,
    }
}

fn rsrc_to_godot_doc(rsrc: RsrcFile) -> Result<GodotDoc> {
    let mut ext_resources = HashMap::with_capacity(rsrc.ext_resources.len());
    let ext_len = rsrc.ext_resources.len();
    for (idx, (et, ep)) in rsrc.ext_resources.iter().enumerate() {
        ext_resources.insert(format!("ext_{idx}"), (et.clone(), normalize_res_rel(ep)));
    }

    let is_scene = rsrc.rtype == "PackedScene"
        && rsrc
            .objects
            .last()
            .is_some_and(|o| o.rtype == "PackedScene" && o.props.contains_key("_bundled"));

    let mut sub_resources = HashMap::new();
    let sub_end = if is_scene {
        rsrc.objects.len() - 1
    } else {
        rsrc.objects.len().saturating_sub(1)
    };
    for idx in 0..sub_end {
        let obj = &rsrc.objects[idx];
        let id = format!("sub_{idx}");
        let mut props = BTreeMap::new();
        for (k, v) in &obj.props {
            props.insert(k.clone(), rsrc_variant_to_godot_val(v, &mut ext_resources, ext_len));
        }
        sub_resources.insert(
            id.clone(),
            GodotSubResource {
                id,
                rtype: obj.rtype.clone(),
                props,
            },
        );
    }

    let mut root_props = BTreeMap::new();
    if !is_scene {
        if let Some(last) = rsrc.objects.last() {
            for (k, v) in &last.props {
                root_props.insert(k.clone(), rsrc_variant_to_godot_val(v, &mut ext_resources, ext_len));
            }
        }
        return Ok(GodotDoc {
            rtype: rsrc.rtype,
            ext_resources,
            sub_resources,
            nodes: Vec::new(),
            connections: Vec::new(),
            root_props,
        });
    }

    let bundled = match rsrc.objects.last().unwrap().props.get("_bundled") {
        Some(RsrcVariant::Dict(d)) => d,
        _ => bail!("PackedScene missing _bundled dictionary"),
    };
    let get_field = |k: &str| -> Option<&RsrcVariant> {
        bundled
            .iter()
            .find(|(dk, _)| matches!(dk, RsrcVariant::String(s) if s == k))
            .map(|(_, dv)| dv)
    };
    let names: Vec<String> = match get_field("names") {
        Some(RsrcVariant::Array(arr)) => arr
            .iter()
            .map(|v| match v {
                RsrcVariant::String(s) => s.clone(),
                _ => String::new(),
            })
            .collect(),
        _ => Vec::new(),
    };
    let node_paths: Vec<String> = match get_field("node_paths") {
        Some(RsrcVariant::Array(arr)) => arr
            .iter()
            .map(|v| match v {
                RsrcVariant::NodePath { names, .. } => {
                    if names.is_empty() { ".".to_string() } else { names.join("/") }
                }
                RsrcVariant::String(s) => s.clone(),
                _ => ".".to_string(),
            })
            .collect(),
        _ => Vec::new(),
    };
    let variants_raw = match get_field("variants") {
        Some(RsrcVariant::Array(arr)) => arr.as_slice(),
        _ => &[],
    };
    let variants: Vec<GodotVal> = variants_raw
        .iter()
        .map(|v| rsrc_variant_to_godot_val(v, &mut ext_resources, ext_len))
        .collect();
    let nodes_i32 = match get_field("nodes") {
        Some(RsrcVariant::Int32Array(v)) => v.as_slice(),
        _ => &[],
    };
    let node_count = match get_field("node_count") {
        Some(RsrcVariant::Int(n)) => *n as usize,
        _ => 0,
    };

    let mut nodes = Vec::with_capacity(node_count);
    let mut node_full_paths: Vec<String> = Vec::with_capacity(node_count);
    let mut cursor = 0usize;
    for ni in 0..node_count {
        if cursor + 6 > nodes_i32.len() {
            break;
        }
        let par_raw = nodes_i32[cursor];
        let _own = nodes_i32[cursor + 1];
        let typ_raw = nodes_i32[cursor + 2];
        let nam_raw = nodes_i32[cursor + 3];
        let inst_raw = nodes_i32[cursor + 4];
        let prop_count = nodes_i32[cursor + 5] as usize;
        cursor += 6;

        let name = names
            .get((nam_raw as usize) & 0x3FFF_FFFF)
            .cloned()
            .unwrap_or_default();
        let parent = if par_raw < 0 {
            String::new()
        } else if ((par_raw as u32) & 0x4000_0000) != 0 {
            node_paths
                .get(((par_raw as u32) & 0x3FFF_FFFF) as usize)
                .cloned()
                .unwrap_or_else(|| ".".to_string())
        } else {
            let pidx = par_raw as usize;
            if pidx == 0 {
                ".".to_string()
            } else {
                node_full_paths
                    .get(pidx)
                    .cloned()
                    .unwrap_or_else(|| ".".to_string())
            }
        };
        let full_path = if ni == 0 {
            String::new()
        } else if parent == "." || parent.is_empty() {
            name.clone()
        } else {
            format!("{parent}/{name}")
        };
        node_full_paths.push(full_path);

        let rtype = if typ_raw == -1 || typ_raw == 0x7FFF_FFFF {
            String::new()
        } else {
            names
                .get((typ_raw as usize) & 0x3FFF_FFFF)
                .cloned()
                .unwrap_or_default()
        };
        let instance_id = if inst_raw >= 0 {
            match variants.get(inst_raw as usize) {
                Some(GodotVal::ExtId(id)) => id.clone(),
                _ => String::new(),
            }
        } else {
            String::new()
        };

        let mut props = Vec::with_capacity(prop_count);
        for _ in 0..prop_count {
            if cursor + 2 > nodes_i32.len() {
                break;
            }
            let pni = nodes_i32[cursor] as u32;
            let pvi = nodes_i32[cursor + 1] as usize;
            cursor += 2;
            let pname = names
                .get((pni & 0x3FFF_FFFF) as usize)
                .cloned()
                .unwrap_or_default();
            let val = variants.get(pvi).cloned().unwrap_or(GodotVal::Nil);
            props.push((pname, val));
        }

        let mut groups = Vec::new();
        if cursor < nodes_i32.len() {
            let gc = nodes_i32[cursor] as usize;
            cursor += 1;
            for _ in 0..gc {
                if cursor < nodes_i32.len() {
                    let gi = (nodes_i32[cursor] as usize) & 0x3FFF_FFFF;
                    if let Some(gs) = names.get(gi) {
                        groups.push(gs.clone());
                    }
                    cursor += 1;
                }
            }
        }

        nodes.push(GodotNodeSection {
            name,
            rtype,
            parent,
            instance_id,
            props,
            groups,
        });
    }

    let conns_i32 = match get_field("conns") {
        Some(RsrcVariant::Int32Array(v)) => v.as_slice(),
        _ => &[],
    };
    let conn_count = match get_field("conn_count") {
        Some(RsrcVariant::Int(n)) => *n as usize,
        _ => 0,
    };
    let bundled_ver = match get_field("version") {
        Some(RsrcVariant::Int(v)) => *v,
        _ => 2,
    };
    let mut connections = Vec::new();
    let mut cc = 0usize;
    let resolve_conn_node = |raw_id: i32| -> String {
        if raw_id < 0 {
            ".".to_string()
        } else if ((raw_id as u32) & 0x4000_0000) != 0 {
            node_paths
                .get(((raw_id as u32) & 0x3FFF_FFFF) as usize)
                .cloned()
                .unwrap_or_else(|| ".".to_string())
        } else if raw_id == 0 {
            ".".to_string()
        } else {
            node_full_paths
                .get(raw_id as usize)
                .cloned()
                .unwrap_or_else(|| ".".to_string())
        }
    };
    for _ in 0..conn_count {
        if cc + 6 > conns_i32.len() {
            break;
        }
        let from = resolve_conn_node(conns_i32[cc]);
        let to = resolve_conn_node(conns_i32[cc + 1]);
        let signal = names.get(conns_i32[cc + 2] as usize).cloned().unwrap_or_default();
        let method = names.get(conns_i32[cc + 3] as usize).cloned().unwrap_or_default();
        let flags = conns_i32[cc + 4] as u32;
        let bcnt = conns_i32[cc + 5] as usize;
        cc += 6;
        let mut binds = Vec::with_capacity(bcnt.min(64));
        for _ in 0..bcnt {
            if cc < conns_i32.len() {
                let vi = conns_i32[cc] as usize;
                binds.push(variants.get(vi).cloned().unwrap_or(GodotVal::Nil));
                cc += 1;
            }
        }
        let unbinds = if bundled_ver >= 3 && cc < conns_i32.len() {
            let u = conns_i32[cc] as u32;
            cc += 1;
            u
        } else {
            0
        };
        connections.push(GodotConnSection {
            signal,
            from,
            to,
            method,
            flags,
            unbinds,
            binds,
        });
    }

    Ok(GodotDoc {
        rtype: "PackedScene".to_string(),
        ext_resources,
        sub_resources,
        nodes,
        connections,
        root_props,
    })
}

#[derive(Debug, Clone)]
enum SceneVal {
    Bool(bool),
    I32(i32),
    F32(f32),
    Str(String),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    I64(i64),
    F64(f64),
}

fn godot_val_to_scene_val(v: &GodotVal) -> Option<SceneVal> {
    match v {
        GodotVal::Bool(b) => Some(SceneVal::Bool(*b)),
        GodotVal::Int(i) => {
            if *i >= i32::MIN as i64 && *i <= i32::MAX as i64 {
                Some(SceneVal::I32(*i as i32))
            } else {
                Some(SceneVal::I64(*i))
            }
        }
        GodotVal::Float(f) if f.is_finite() => Some(SceneVal::F64(*f)),
        GodotVal::Str(s) => Some(SceneVal::Str(s.clone())),
        GodotVal::Vec2(v) => Some(SceneVal::Vec2(*v)),
        GodotVal::Vec3(v) => Some(SceneVal::Vec3(*v)),
        _ => None,
    }
}

fn parse_project_settings(vfs: &BuckshotVfs) -> Vec<(String, SceneVal)> {
    let mut out = BTreeMap::<String, SceneVal>::new();
    if let Ok((_, raw)) = vfs.read_logical("project.binary") {
        if raw.len() >= 8 && &raw[..4] == b"ECFG" {
            let count = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
            let mut pos = 8usize;
            for _ in 0..count {
                if pos + 4 > raw.len() {
                    break;
                }
                let klen = u32::from_le_bytes(raw[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                if pos + klen + 4 > raw.len() {
                    break;
                }
                let mut kb = &raw[pos..pos + klen];
                while kb.last() == Some(&0) {
                    kb = &kb[..kb.len() - 1];
                }
                let key = String::from_utf8_lossy(kb).into_owned();
                pos += klen;
                let vlen = u32::from_le_bytes(raw[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                if pos + vlen > raw.len() {
                    break;
                }
                let vbuf = &raw[pos..pos + vlen];
                pos += vlen;
                if vlen >= 8 {
                    let vt = u32::from_le_bytes(vbuf[0..4].try_into().unwrap()) & 0xFFFF;
                    let is64 = (u32::from_le_bytes(vbuf[0..4].try_into().unwrap()) & 0x1_0000) != 0;
                    let sv = match vt {
                        1 => Some(SceneVal::Bool(u32::from_le_bytes(vbuf[4..8].try_into().unwrap()) != 0)),
                        2 => {
                            if is64 && vlen >= 12 {
                                Some(SceneVal::I64(i64::from_le_bytes(vbuf[4..12].try_into().unwrap())))
                            } else {
                                Some(SceneVal::I32(i32::from_le_bytes(vbuf[4..8].try_into().unwrap())))
                            }
                        }
                        3 => {
                            if is64 && vlen >= 12 {
                                Some(SceneVal::F64(f64::from_le_bytes(vbuf[4..12].try_into().unwrap())))
                            } else {
                                Some(SceneVal::F32(f32::from_le_bytes(vbuf[4..8].try_into().unwrap())))
                            }
                        }
                        4 if vlen >= 8 => {
                            let sl = u32::from_le_bytes(vbuf[4..8].try_into().unwrap()) as usize;
                            if 8 + sl <= vlen {
                                let mut sb = &vbuf[8..8 + sl];
                                while sb.last() == Some(&0) {
                                    sb = &sb[..sb.len() - 1];
                                }
                                Some(SceneVal::Str(String::from_utf8_lossy(sb).into_owned()))
                            } else {
                                None
                            }
                        }
                        5 if vlen >= 12 => Some(SceneVal::Vec2([
                            f32::from_le_bytes(vbuf[4..8].try_into().unwrap()),
                            f32::from_le_bytes(vbuf[8..12].try_into().unwrap()),
                        ])),
                        9 if vlen >= 16 => Some(SceneVal::Vec3([
                            f32::from_le_bytes(vbuf[4..8].try_into().unwrap()),
                            f32::from_le_bytes(vbuf[8..12].try_into().unwrap()),
                            f32::from_le_bytes(vbuf[12..16].try_into().unwrap()),
                        ])),
                        _ => None,
                    };
                    if let Some(val) = sv {
                        if !matches!(&val, SceneVal::Str(s) if s.contains('\n') || s.contains('\r')) {
                            out.insert(key, val);
                        }
                    }
                }
            }
        }
    } else if let Ok((_, raw)) = vfs.read_logical("project.godot") {
        let text = String::from_utf8_lossy(&raw);
        let mut section = String::new();
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with(';') {
                continue;
            }
            if t.starts_with('[') && t.ends_with(']') {
                section = t[1..t.len() - 1].trim().to_string();
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                let key = if section.is_empty() {
                    k.trim().to_string()
                } else {
                    format!("{section}/{}", k.trim())
                };
                if let Some(sv) = godot_val_to_scene_val(&parse_tscn_val(v)) {
                    if !matches!(&sv, SceneVal::Str(s) if s.contains('\n') || s.contains('\r')) {
                        out.insert(key, sv);
                    }
                }
            }
        }
    }
    out.into_iter().collect()
}

#[derive(Debug, Clone)]
struct LayoutAudioBus {
    name: String,
    send: String,
    volume_db: f32,
    mute: bool,
}

#[derive(Debug, Clone)]
struct LayoutAudioLowPass {
    bus: i32,
    slot: i32,
    cutoff_hz: f32,
    resonance: f32,
    enabled: bool,
}

fn parse_audio_bus_layout(vfs: &BuckshotVfs) -> (Vec<LayoutAudioBus>, Vec<LayoutAudioLowPass>) {
    let mut buses = vec![LayoutAudioBus {
        name: "Master".to_string(),
        send: String::new(),
        volume_db: 0.0,
        mute: false,
    }];
    let mut low_passes = Vec::new();
    let Ok((_, doc)) = vfs.load_doc("default_bus_layout.tres") else {
        return (buses, low_passes);
    };

    let mut bus_indices: Vec<usize> = doc
        .root_props
        .keys()
        .filter_map(|k| {
            k.strip_prefix("bus/")
                .and_then(|r| r.split('/').next())
                .and_then(|n| n.parse::<usize>().ok())
        })
        .collect();
    bus_indices.sort();
    bus_indices.dedup();
    if let Some(&max_idx) = bus_indices.last() {
        while buses.len() <= max_idx {
            buses.push(LayoutAudioBus {
                name: format!("Bus{}", buses.len()),
                send: "Master".to_string(),
                volume_db: 0.0,
                mute: false,
            });
        }
    }
    for &bi in &bus_indices {
        if let Some(name) = doc.root_props.get(&format!("bus/{bi}/name")).and_then(|v| v.as_str()) {
            buses[bi].name = name.to_string();
        }
        if let Some(send) = doc.root_props.get(&format!("bus/{bi}/send")).and_then(|v| v.as_str()) {
            buses[bi].send = if bi == 0 { String::new() } else { send.to_string() };
        }
        if let Some(vol) = doc.root_props.get(&format!("bus/{bi}/volume_db")).and_then(|v| v.as_f32()) {
            buses[bi].volume_db = vol;
        }
        if let Some(mute) = doc.root_props.get(&format!("bus/{bi}/mute")).and_then(|v| v.as_bool()) {
            buses[bi].mute = mute;
        }
        let bypass = doc
            .root_props
            .get(&format!("bus/{bi}/bypass_fx"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        for slot in 0..8 {
            let eff_key = format!("bus/{bi}/effect/{slot}/effect");
            let Some(GodotVal::SubId(sid)) = doc.root_props.get(&eff_key) else {
                continue;
            };
            let Some(sub) = doc.sub_resources.get(sid) else {
                continue;
            };
            if sub.rtype == "AudioEffectLowPassFilter" {
                let db_mode = sub.props.get("db").and_then(|v| v.as_i64()).unwrap_or(0);
                if db_mode == 0 {
                    let cutoff_hz = sub.props.get("cutoff_hz").and_then(|v| v.as_f32()).unwrap_or(2000.0);
                    let resonance = sub.props.get("resonance").and_then(|v| v.as_f32()).unwrap_or(0.5);
                    let enabled = doc
                        .root_props
                        .get(&format!("bus/{bi}/effect/{slot}/enabled"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true)
                        && !bypass;
                    low_passes.push(LayoutAudioLowPass {
                        bus: bi as i32,
                        slot: slot as i32,
                        cutoff_hz,
                        resonance,
                        enabled,
                    });
                }
            }
        }
    }
    (buses, low_passes)
}

fn resolve_font_variation_to_ttf(
    vfs: &BuckshotVfs,
    res_rel: &str,
    cache: &mut HashMap<String, String>,
) -> String {
    if res_rel.is_empty() {
        return String::new();
    }
    let norm = normalize_res_rel(res_rel);
    if let Some(hit) = cache.get(&norm) {
        return hit.clone();
    }
    let low = norm.to_ascii_lowercase();
    if low.ends_with(".ttf") || low.ends_with(".otf") {
        cache.insert(norm.clone(), norm.clone());
        return norm;
    }
    let mut resolved = String::new();
    if let Ok((_, doc)) = vfs.load_doc(&norm) {
        let search_ext = |v: Option<&GodotVal>| -> Option<String> {
            if let Some(GodotVal::ExtId(eid)) = v {
                return doc.ext_resources.get(eid).map(|(_, p)| p.clone());
            }
            None
        };
        if let Some(next_p) = search_ext(doc.root_props.get("base_font")).or_else(|| {
            doc.sub_resources.values().find_map(|s| {
                if s.rtype == "FontVariation" {
                    search_ext(s.props.get("base_font"))
                } else {
                    None
                }
            })
        }) {
            resolved = resolve_font_variation_to_ttf(vfs, &next_p, cache);
        }
    }
    cache.insert(norm, resolved.clone());
    resolved
}

fn resolve_theme_font_defaults(
    vfs: &BuckshotVfs,
    theme_rel: &str,
    node_type: &str,
    font_cache: &mut HashMap<String, String>,
    theme_cache: &mut HashMap<(String, String), (Option<String>, Option<i32>)>,
) -> (Option<String>, Option<i32>) {
    let norm = normalize_res_rel(theme_rel);
    let key = (norm.clone(), node_type.to_string());
    if let Some(hit) = theme_cache.get(&key) {
        return hit.clone();
    }
    let mut font_out = None;
    let mut size_out = None;
    if let Ok((_, doc)) = vfs.load_doc(&norm) {
        let fp_key = format!("{node_type}/fonts/font");
        if let Some(GodotVal::ExtId(eid)) = doc.root_props.get(&fp_key) {
            if let Some((_, fp)) = doc.ext_resources.get(eid) {
                let r = resolve_font_variation_to_ttf(vfs, fp, font_cache);
                if !r.is_empty() {
                    font_out = Some(r);
                }
            }
        }
        let sz_key = format!("{node_type}/font_sizes/font_size");
        if let Some(sz) = doc.root_props.get(&sz_key).and_then(|v| v.as_i64()) {
            size_out = Some(sz as i32);
        }
    }
    let res = (font_out, size_out);
    theme_cache.insert(key, res.clone());
    res
}

// ============================================================================
// Section 8B.2: TexturePlanner, Pure-Rust Mesh / GLB / Skin Converters & Cup Bake
// ============================================================================

/// Minimal pure-Rust FIPS 180-4 SHA-1 returning the 8-char lowercase hex token used
/// for OpenBR scene mesh filenames (`embedded__<alias>__<sha1_8>__...`).
fn sha1_hex8(input: &str) -> String {
    let mut msg = input.as_bytes().to_vec();
    let bit_len = (msg.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    format!("{:08x}", h[0])
}

fn sanitize_ascii_stem(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_us = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if ch == '_' || ch == '-' || ch == '.' {
            out.push(ch);
            prev_us = false;
        } else if !prev_us {
            out.push('_');
            prev_us = true;
        }
    }
    out.trim_matches('_').to_string()
}

/// Computes OpenBR `convert_textures.py` max edge clamp from image filename.
fn buckshot_texture_max_dim(filename_lower: &str) -> u32 {
    const FULLSCREEN_HINTS: &[&str] = &["splash", "ratchet 1080", "stars"];
    const HIGH_RES_HINTS: &[&str] = &[
        "logo",
        "title_buckshot",
        "klubnika",
        "gear",
        "cr white",
        "critical",
        "reflex",
    ];
    if FULLSCREEN_HINTS.iter().any(|h| filename_lower.contains(h)) {
        1920
    } else if HIGH_RES_HINTS.iter().any(|h| filename_lower.contains(h)) {
        1024
    } else {
        256
    }
}

fn resize_rgba_max_edge(img: RgbaImage, max_edge: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= max_edge || max_edge == 0 {
        return img;
    }
    let scale = max_edge as f64 / (w.max(h) as f64);
    let nw = ((w as f64 * scale).round() as u32).max(1);
    let nh = ((h as f64 * scale).round() as u32).max(1);
    DynamicImage::ImageRgba8(img)
        .resize_exact(nw, nh, FilterType::Lanczos3)
        .to_rgba8()
}

/// Generates a deterministic, seamless tileable 256x256 procedural value-noise RGBA
/// texture for `mp_lobby.layout`'s VHS grain (`lobby-noise.gxt`), derived cleanly
/// from the PC scene's `FastNoiseLite` shader requirement without external assets.
fn generate_tileable_lobby_noise_rgba(size: u32, seed: u32) -> RgbaImage {
    let grid = 32u32;
    let hash2 = |ix: u32, iy: u32| -> f32 {
        let mut x = ix
            .wrapping_mul(374_761_393)
            .wrapping_add(iy.wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(1_442_695_041));
        x = (x ^ (x >> 13)).wrapping_mul(1_274_126_177);
        ((x ^ (x >> 16)) as f32) * (1.0 / u32::MAX as f32)
    };
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);

    let mut img = RgbaImage::new(size, size);
    for y in 0..size {
        let fy = (y as f32 / size as f32) * grid as f32;
        let iy0 = (fy.floor() as u32) % grid;
        let iy1 = (iy0 + 1) % grid;
        let ty = smooth(fy - fy.floor());
        for x in 0..size {
            let fx = (x as f32 / size as f32) * grid as f32;
            let ix0 = (fx.floor() as u32) % grid;
            let ix1 = (ix0 + 1) % grid;
            let tx = smooth(fx - fx.floor());

            let c00 = hash2(ix0, iy0);
            let c10 = hash2(ix1, iy0);
            let c01 = hash2(ix0, iy1);
            let c11 = hash2(ix1, iy1);
            let low_freq = (c00 + (c10 - c00) * tx)
                + ((c01 + (c11 - c01) * tx) - (c00 + (c10 - c00) * tx)) * ty;
            let fine = hash2(x, y);
            let val = ((low_freq * 0.6 + fine * 0.4).clamp(0.0, 1.0) * 255.0).round() as u8;
            img.put_pixel(x, y, Rgba([val, val, val, 255]));
        }
    }
    img
}

/// Generates a crisp 24x24 clean-room geometric checkbox icon (`checked = true` adds a check
/// mark inside the square frame; `checked = false` draws only the hollow white outline) so
/// Single-Player PC copies lacking MP `misc/checkmark_*.png` assets render option toggles cleanly.
fn generate_clean_checkbox_rgba(size: u32, checked: bool) -> RgbaImage {
    let mut img = RgbaImage::new(size, size);
    let pad = 2i32;
    let max_coord = (size as i32) - 1 - pad;
    let stroke = 2i32;
    let dist_seg = |px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32| -> f32 {
        let vx = x1 - x0;
        let vy = y1 - y0;
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 0.0 {
            (((px - x0) * vx + (py - y0) * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = px - (x0 + t * vx);
        let dy = py - (y0 + t * vy);
        (dx * dx + dy * dy).sqrt()
    };
    let s = size as f32;
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let on_box = x >= pad
                && x <= max_coord
                && y >= pad
                && y <= max_coord
                && (x < pad + stroke
                    || x > max_coord - stroke
                    || y < pad + stroke
                    || y > max_coord - stroke);
            let mut alpha = if on_box { 255u8 } else { 0u8 };
            if checked {
                let d1 = dist_seg(x as f32, y as f32, s * 0.24, s * 0.52, s * 0.43, s * 0.72);
                let d2 = dist_seg(x as f32, y as f32, s * 0.43, s * 0.72, s * 0.77, s * 0.30);
                let d = d1.min(d2);
                if d <= 1.25 {
                    let a = ((1.25 - (d - 0.55).max(0.0)) / 0.70).clamp(0.0, 1.0);
                    alpha = alpha.max((a * 255.0).round() as u8);
                }
            }
            if alpha > 0 {
                img.put_pixel(x as u32, y as u32, Rgba([255, 255, 255, alpha]));
            }
        }
    }
    img
}

/// Coordinates texture resizing, content-hash naming (`<hash16>.bmp`), `GXT1` encoding,
/// named alias keys (`<stem>.gxt` + hardcoded Wii U keys), avatars, and boot art.
struct TexturePlanner {
    /// normalized lowercase `res://` path (and optional `.assets/...` alias) -> `"<hash16>.bmp"`
    res_to_bmp: HashMap<String, String>,
    /// `textures.pack` entry key -> encoded GXT1 bytes
    gxt_by_key: HashMap<String, Vec<u8>>,
    /// `"<hash16>"` -> `<stem_lower>` (first registered original stem for that hash)
    hash_to_stem: HashMap<String, String>,
    /// Avatar TGAs written to `content/assets/avatars/mp_avatar_head_{2,3,4}.tga`
    avatars_tga: Vec<(String, Vec<u8>)>,
    icon_img: Option<RgbaImage>,
    boot_img: Option<RgbaImage>,
}

impl TexturePlanner {
    fn build(
        resolved: &ResolvedBuckshotSource,
        vfs: &BuckshotVfs,
        ctx: &BuildContext<'_>,
    ) -> Result<Self> {
        // Gather (src_entry_path, logical_res_path, is_ctex).
        let mut raw_jobs: Vec<(String, String, bool)> = Vec::new();
        let mut ctex_jobs: Vec<(String, String, bool)> = Vec::new();
        for e in &vfs.entries {
            let norm = normalize_res_rel(&e.path);
            let low = norm.to_ascii_lowercase();
            if low.ends_with(".ctex") && !low.contains(".godot/editor/") {
                if resolved.layout == BuckshotSourceLayout::ExtractedProject
                    && !vfs.import_map.contains_key(&e.path)
                {
                    continue;
                }
                let orig = vfs
                    .import_map
                    .get(&e.path)
                    .map(|p| normalize_res_rel(p))
                    .unwrap_or_else(|| strip_godot_imported_name(&e.path));
                ctex_jobs.push((e.path.clone(), orig, true));
            } else if !is_excluded_buckshot_rel_path(&norm)
                && !low.starts_with("localization/")
                && !low.starts_with(".godot/")
                && !low.starts_with("addons/")
                && !low.starts_with("fonts/")
                && (low.ends_with(".png")
                    || low.ends_with(".jpg")
                    || low.ends_with(".jpeg")
                    || low.ends_with(".webp")
                    || low.ends_with(".bmp")
                    || low.ends_with(".tga"))
            {
                raw_jobs.push((e.path.clone(), norm, false));
            }
        }

        let ordered = if resolved.layout == BuckshotSourceLayout::ExtractedProject {
            raw_jobs.into_iter().chain(ctex_jobs).collect::<Vec<_>>()
        } else {
            ctex_jobs.into_iter().chain(raw_jobs).collect::<Vec<_>>()
        };

        let mut dedup_logical = HashSet::new();
        let mut jobs = Vec::new();
        for (src, logical, is_ctex) in ordered {
            let key = logical.strip_prefix(".assets/").unwrap_or(&logical).to_ascii_lowercase();
            if dedup_logical.insert(key) {
                jobs.push((src, logical, is_ctex));
            }
        }

        let total = jobs.len().max(1);
        let done = AtomicUsize::new(0);
        let src_arc = resolved.source.clone();

        struct DecodedTexJob {
            logical: String,
            hash16: String,
            gxt_bytes: Vec<u8>,
            is_icon: bool,
            is_boot: bool,
            avatar_tga_name: Option<(String, Vec<u8>)>,
            preview_img: Option<RgbaImage>,
        }

        let converted: Vec<Option<DecodedTexJob>> = jobs
            .into_par_iter()
            .map(|(src_path, logical, is_ctex)| -> Result<Option<DecodedTexJob>> {
                if ctx.is_cancelled() {
                    bail!("Build cancelled (cancelled)");
                }
                let raw = src_arc.read_file(&src_path)?;
                let low_log = logical.to_ascii_lowercase();
                let fname_low = Path::new(&low_log)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&low_log);
                let max_edge = buckshot_texture_max_dim(fname_low);

                let is_icon = low_log.ends_with("title-logo.jpg") || low_log.ends_with("icon1.png");
                let is_boot = low_log.ends_with("wall.png") || low_log.contains("cr white splash");

                let avatar_name = match fname_low {
                    "mp_avatar_head_2.png" => Some("mp_avatar_head_2.tga".to_string()),
                    "mp_avatar_head_3.png" => Some("mp_avatar_head_3.tga".to_string()),
                    "mp_avatar_head_4.png" => Some("mp_avatar_head_4.tga".to_string()),
                    _ => None,
                };

                let decode_to_rgba_and_gxt = |img_in: RgbaImage| -> Result<(String, Vec<u8>, RgbaImage)> {
                    let img = resize_rgba_max_edge(img_in, max_edge);
                    let hash16 = compute_openbr_tex_hash16(&img, &logical);
                    let gxt = encode_rgba_to_gxt1(&img, true)?;
                    Ok((hash16, gxt, img))
                };

                let (hash16, gxt_bytes, preview_opt, avatar_tga) = if is_ctex {
                    match decode_godot_ctex(&raw) {
                        Ok(DecodedCtex::NativeGxt {
                            gxt_format,
                            width,
                            height,
                            mipmaps,
                            has_alpha,
                            payload,
                        }) => {
                            if gxt_format == 0 && width.max(height) > max_edge {
                                if let Some(img_raw) = RgbaImage::from_raw(
                                    width,
                                    height,
                                    payload[..(width as usize * height as usize * 4)].to_vec(),
                                ) {
                                    let (h16, gxt, img) = decode_to_rgba_and_gxt(img_raw)?;
                                    let av = avatar_name
                                        .as_ref()
                                        .map(|n| (n.clone(), encode_tga2(&img, 256, 256, true, false)));
                                    let keep = if is_icon || is_boot { Some(img) } else { None };
                                    (h16, gxt, keep, av)
                                } else {
                                    return Ok(None);
                                }
                            } else {
                                let h16 = sha256_hex(logical.as_bytes())[..16].to_string();
                                let gxt = encode_gxt1(gxt_format, width, height, mipmaps, has_alpha, &payload)?;
                                let preview = if (is_icon || is_boot || avatar_name.is_some()) && gxt_format == 0 {
                                    RgbaImage::from_raw(
                                        width,
                                        height,
                                        payload[..(width as usize * height as usize * 4)].to_vec(),
                                    )
                                } else {
                                    None
                                };
                                let av = avatar_name.as_ref().and_then(|n| {
                                    preview.as_ref().map(|img| {
                                        (n.clone(), encode_tga2(img, 256, 256, true, false))
                                    })
                                });
                                (h16, gxt, preview, av)
                            }
                        }
                        Ok(DecodedCtex::Rgba(img_raw)) => {
                            let (h16, gxt, img) = decode_to_rgba_and_gxt(img_raw)?;
                            let av = avatar_name
                                .as_ref()
                                .map(|n| (n.clone(), encode_tga2(&img, 256, 256, true, false)));
                            let keep = if is_icon || is_boot { Some(img) } else { None };
                            (h16, gxt, keep, av)
                        }
                        Err(_) => return Ok(None),
                    }
                } else {
                    let Ok(dyn_img) = image::load_from_memory(&raw) else {
                        return Ok(None);
                    };
                    let (h16, gxt, img) = decode_to_rgba_and_gxt(dyn_img.to_rgba8())?;
                    let av = avatar_name
                        .as_ref()
                        .map(|n| (n.clone(), encode_tga2(&img, 256, 256, true, false)));
                    let keep = if is_icon || is_boot { Some(img) } else { None };
                    (h16, gxt, keep, av)
                };

                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                if n % 24 == 0 || n == total {
                    let pct = 38.0 + (n as f64 / total as f64) * 14.0;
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

                Ok(Some(DecodedTexJob {
                    logical,
                    hash16,
                    gxt_bytes,
                    is_icon,
                    is_boot,
                    avatar_tga_name: avatar_tga,
                    preview_img: preview_opt,
                }))
            })
            .collect::<Result<Vec<_>>>()?;

        let mut res_to_bmp = HashMap::new();
        let mut gxt_by_key = HashMap::new();
        let mut hash_to_stem = HashMap::new();
        let mut avatars_tga = Vec::new();
        let mut icon_img = None;
        let mut boot_img = None;

        for tc in converted.into_iter().flatten() {
            if tc.is_icon && icon_img.is_none() {
                icon_img = tc.preview_img.clone();
            }
            if tc.is_boot && boot_img.is_none() {
                boot_img = tc.preview_img.clone();
            }
            if let Some(av) = tc.avatar_tga_name {
                avatars_tga.push(av);
            }

            let bmp_name = format!("{}.bmp", tc.hash16);
            let hash_gxt = format!("{}.gxt", tc.hash16);
            let log_low = tc.logical.to_ascii_lowercase();
            let stripped = log_low.strip_prefix(".assets/").unwrap_or(&log_low).to_string();

            res_to_bmp.insert(log_low.clone(), bmp_name.clone());
            res_to_bmp.insert(stripped.clone(), bmp_name);

            let orig_stem = Path::new(&tc.logical)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&tc.hash16)
                .to_ascii_lowercase();
            hash_to_stem.entry(tc.hash16.clone()).or_insert_with(|| orig_stem.clone());

            gxt_by_key.entry(hash_gxt).or_insert_with(|| tc.gxt_bytes.clone());
            // Keep named `<stem>.gxt` alongside `<hash16>.gxt` for UI nodes, cursors, avatars, and C++ lookups.
            if !orig_stem.is_empty() {
                let stem_gxt = format!("{orig_stem}.gxt");
                gxt_by_key.entry(stem_gxt).or_insert_with(|| tc.gxt_bytes.clone());
            }

            // Ensure hardcoded C++ runtime hash keys always exist even when source `.ctex`
            // used lossy WebP/S3TC in compressed `.pck` distributions.
            let alias = match stripped.as_str() {
                "textures/smoke.png" => Some("364f98b678c386f0.gxt"),
                "misc/cursor xp_point.png" => Some("d0ec31301517502e.gxt"),
                "misc/cursor xp_hover.png" => Some("fbce695c6d225f67.gxt"),
                _ => None,
            };
            if let Some(akey) = alias {
                gxt_by_key.entry(akey.to_string()).or_insert(tc.gxt_bytes);
            }
        }

        if resolved.has_multiplayer && !gxt_by_key.contains_key("lobby-noise.gxt") {
            let noise_img = generate_tileable_lobby_noise_rgba(256, 1337);
            if let Ok(noise_gxt) = encode_rgba_to_gxt1(&noise_img, false) {
                gxt_by_key.insert("lobby-noise.gxt".to_string(), noise_gxt);
            }
        }

        // Single-Player PC copies do not include MP checkbox PNGs referenced by `wiiu_overrides.json`.
        // Synthesize geometric 24x24 white checkbox icons only when missing.
        for (key, checked) in [
            ("checkmark_active2.gxt", true),
            ("checkmark_active.gxt", true),
            ("checkmark_inactive.gxt", false),
        ] {
            if !gxt_by_key.contains_key(key) {
                let cb_img = generate_clean_checkbox_rgba(24, checked);
                if let Ok(cb_gxt) = encode_rgba_to_gxt1(&cb_img, true) {
                    gxt_by_key.insert(key.to_string(), cb_gxt);
                }
            }
        }

        Ok(Self {
            res_to_bmp,
            gxt_by_key,
            hash_to_stem,
            avatars_tga,
            icon_img,
            boot_img,
        })
    }

    fn runtime_texture_name(&self, res_rel: &str) -> String {
        if res_rel.is_empty() || res_rel == "@source_mp_sky" {
            return res_rel.to_string();
        }
        let norm = normalize_res_rel(res_rel).to_ascii_lowercase();
        if let Some(bmp) = self.res_to_bmp.get(&norm) {
            return bmp.clone();
        }
        let stripped = norm.strip_prefix(".assets/").unwrap_or(&norm);
        if let Some(bmp) = self.res_to_bmp.get(stripped) {
            return bmp.clone();
        }
        Path::new(stripped)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(|stem| format!("{stem}.bmp"))
            .unwrap_or_default()
    }

    fn register_embedded_blob(&mut self, blob: &[u8], hint: &str) -> Option<String> {
        let dyn_img = image::load_from_memory(blob).ok()?;
        let img = resize_rgba_max_edge(dyn_img.to_rgba8(), 256);
        let hash16 = compute_openbr_tex_hash16(&img, hint);
        let gxt_key = format!("{hash16}.gxt");
        if !self.gxt_by_key.contains_key(&gxt_key) {
            if let Ok(gxt) = encode_rgba_to_gxt1(&img, true) {
                self.gxt_by_key.insert(gxt_key, gxt);
            }
        }
        Some(format!("{hash16}.bmp"))
    }
}

fn mat4_identity() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, //
    ]
}

fn mat4_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for r in 0..4 {
        for c in 0..4 {
            out[r * 4 + c] = a[r * 4] * b[c]
                + a[r * 4 + 1] * b[4 + c]
                + a[r * 4 + 2] * b[8 + c]
                + a[r * 4 + 3] * b[12 + c];
        }
    }
    out
}

fn mat4_inverse_3x3(m: &[f32; 16]) -> [f32; 9] {
    let a = m[0];
    let b = m[1];
    let c = m[2];
    let d = m[4];
    let e = m[5];
    let f = m[6];
    let g = m[8];
    let h = m[9];
    let i = m[10];
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-12 {
        return [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    }
    let inv = 1.0 / det;
    [
        (e * i - f * h) * inv,
        (c * h - b * i) * inv,
        (b * f - c * e) * inv,
        (f * g - d * i) * inv,
        (a * i - c * g) * inv,
        (c * d - a * f) * inv,
        (d * h - e * g) * inv,
        (b * g - a * h) * inv,
        (a * e - b * d) * inv,
    ]
}

fn quat_to_mat3(q: [f32; 4]) -> [f32; 9] {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;
    [
        1.0 - 2.0 * (yy + zz),
        2.0 * (xy - wz),
        2.0 * (xz + wy),
        2.0 * (xy + wz),
        1.0 - 2.0 * (xx + zz),
        2.0 * (yz - wx),
        2.0 * (xz - wy),
        2.0 * (yz + wx),
        1.0 - 2.0 * (xx + yy),
    ]
}

fn godot_trs_to_transform3d(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> [f32; 12] {
    let r = quat_to_mat3(q);
    [
        r[0] * s[0],
        r[1] * s[1],
        r[2] * s[2],
        r[3] * s[0],
        r[4] * s[1],
        r[5] * s[2],
        r[6] * s[0],
        r[7] * s[1],
        r[8] * s[2],
        t[0],
        t[1],
        t[2],
    ]
}

fn compose_transform3d(parent: &[f32; 12], local: &[f32; 12]) -> [f32; 12] {
    let mut out = [0.0f32; 12];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = parent[r * 3] * local[c]
                + parent[r * 3 + 1] * local[3 + c]
                + parent[r * 3 + 2] * local[6 + c];
        }
        out[9 + r] = parent[r * 3] * local[9]
            + parent[r * 3 + 1] * local[10]
            + parent[r * 3 + 2] * local[11]
            + parent[9 + r];
    }
    out
}

fn invert_affine_transform3d(tr: &[f32; 12]) -> [f32; 12] {
    let m16 = [
        tr[0], tr[1], tr[2], tr[9], //
        tr[3], tr[4], tr[5], tr[10], //
        tr[6], tr[7], tr[8], tr[11], //
        0.0, 0.0, 0.0, 1.0,
    ];
    let inv = mat4_inverse_3x3(&m16);
    let ox = -(inv[0] * tr[9] + inv[1] * tr[10] + inv[2] * tr[11]);
    let oy = -(inv[3] * tr[9] + inv[4] * tr[10] + inv[5] * tr[11]);
    let oz = -(inv[6] * tr[9] + inv[7] * tr[10] + inv[8] * tr[11]);
    [
        inv[0], inv[1], inv[2], inv[3], inv[4], inv[5], inv[6], inv[7], inv[8], ox, oy, oz,
    ]
}

fn identity_transform3d() -> [f32; 12] {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]
}

fn normalize_vec3(v: [f32; 3]) -> [f32; 3] {
    let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if l2 > 1e-12 {
        let inv = 1.0 / l2.sqrt();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Decodes a Godot 4 octahedral uint32 normal `(ux_u16, uy_u16)` into a unit Vec3.
fn decode_godot_oct32(bytes: &[u8]) -> [f32; 3] {
    let ux = u16::from_le_bytes([bytes[0], bytes[1]]) as f32;
    let uy = u16::from_le_bytes([bytes[2], bytes[3]]) as f32;
    let mut x = (ux / 65535.0) * 2.0 - 1.0;
    let mut y = (uy / 65535.0) * 2.0 - 1.0;
    let z = 1.0 - x.abs() - y.abs();
    if z < 0.0 {
        let ox = (1.0 - y.abs()) * if x >= 0.0 { 1.0 } else { -1.0 };
        let oy = (1.0 - x.abs()) * if y >= 0.0 { 1.0 } else { -1.0 };
        x = ox;
        y = oy;
    }
    normalize_vec3([x, y, z])
}

/// Computes smooth vertex normals matching Godot CW triangle orientation fallback.
fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut accum = vec![[0.0f32; 3]; positions.len()];
    if indices.len() < 3 {
        return vec![[0.0, 0.0, 1.0]; positions.len()];
    }
    for tri in indices.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        if i0 >= positions.len() || i1 >= positions.len() || i2 >= positions.len() {
            continue;
        }
        let p0 = positions[i0];
        let p1 = positions[i1];
        let p2 = positions[i2];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        // Reverse winding match for Godot clockwise surfaces when authored normals are absent.
        let fnrm = [
            e2[1] * e1[2] - e2[2] * e1[1],
            e2[2] * e1[0] - e2[0] * e1[2],
            e2[0] * e1[1] - e2[1] * e1[0],
        ];
        for &idx in &[i0, i1, i2] {
            accum[idx][0] += fnrm[0];
            accum[idx][1] += fnrm[1];
            accum[idx][2] += fnrm[2];
        }
    }
    accum.into_iter().map(normalize_vec3).collect()
}

struct DecodedSurfaceData {
    vertices: Vec<WiiuMeshVertex>,
    indices: Vec<u32>,
    bones: Option<Vec<u16>>,
    weights: Option<Vec<f32>>,
    influences: u32,
}

fn decode_godot_array_surface(
    dict: &[(String, GodotVal)],
    albedo_rgba: [u8; 4],
) -> Result<DecodedSurfaceData> {
    let get = |k: &str| dict.iter().find(|(dk, _)| dk == k).map(|(_, v)| v);
    let vc = get("vertex_count").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
    let ic = get("index_count").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
    let format = get("format").and_then(|v| v.as_i64()).unwrap_or(0) as u64;
    let aabb = match get("aabb") {
        Some(GodotVal::Aabb(a)) => *a,
        _ => [0.0; 6],
    };
    let uv_scale = match get("uv_scale") {
        Some(GodotVal::Vec4(u)) => *u,
        _ => [0.0; 4],
    };
    let vd = match get("vertex_data") {
        Some(GodotVal::Bytes(b)) => b.as_slice(),
        _ => &[],
    };
    let ad = match get("attribute_data") {
        Some(GodotVal::Bytes(b)) => b.as_slice(),
        _ => &[],
    };
    let id = match get("index_data") {
        Some(GodotVal::Bytes(b)) => b.as_slice(),
        _ => &[],
    };
    let sd = match get("skin_data") {
        Some(GodotVal::Bytes(b)) => b.as_slice(),
        _ => &[],
    };

    ensure!(vc > 0, "Empty ArrayMesh surface");
    let compressed = (format & 0x200_0000) != 0;
    let pos_stride = if compressed { 8usize } else { 12usize };
    ensure!(vd.len() >= vc * pos_stride, "Truncated ArrayMesh vertex_data");

    let mut positions = Vec::with_capacity(vc);
    if compressed {
        for i in 0..vc {
            let b = &vd[i * 8..i * 8 + 8];
            let qx = u16::from_le_bytes([b[0], b[1]]) as f32 / 65535.0;
            let qy = u16::from_le_bytes([b[2], b[3]]) as f32 / 65535.0;
            let qz = u16::from_le_bytes([b[4], b[5]]) as f32 / 65535.0;
            positions.push([
                aabb[0] + qx * aabb[3],
                aabb[1] + qy * aabb[4],
                aabb[2] + qz * aabb[5],
            ]);
        }
    } else {
        for i in 0..vc {
            let b = &vd[i * 12..i * 12 + 12];
            positions.push([
                f32::from_le_bytes(b[0..4].try_into().unwrap()),
                f32::from_le_bytes(b[4..8].try_into().unwrap()),
                f32::from_le_bytes(b[8..12].try_into().unwrap()),
            ]);
        }
    }

    let indices: Vec<u32> = if vc >= 65536 && id.len() >= ic * 4 {
        (0..ic)
            .map(|i| u32::from_le_bytes(id[i * 4..i * 4 + 4].try_into().unwrap()))
            .collect()
    } else if !id.is_empty() && ic > 0 {
        let count = ic.min(id.len() / 2);
        (0..count)
            .map(|i| u16::from_le_bytes([id[i * 2], id[i * 2 + 1]]) as u32)
            .collect()
    } else {
        (0..vc as u32).collect()
    };

    // Authored normals live in vertex_data right after positions when ARRAY_FORMAT_NORMAL (2) is set.
    let nt_stride = (if (format & 0x2) != 0 { 4 } else { 0 }) + (if (format & 0x4) != 0 { 4 } else { 0 });
    let nt_base = vc * pos_stride;
    let normals: Vec<[f32; 3]> = if (format & 0x2) != 0 && vd.len() >= nt_base + vc * nt_stride {
        (0..vc)
            .map(|i| {
                let off = nt_base + i * nt_stride;
                decode_godot_oct32(&vd[off..off + 4])
            })
            .collect()
    } else {
        compute_smooth_normals(&positions, &indices)
    };

    // Decode attribute_data (`COLOR` = 4B RGBA8 if 0x8, `TEX_UV` = 4B u16x2 if compressed else 8B f32x2).
    let has_color = (format & 0x8) != 0;
    let has_uv = (format & 0x10) != 0;
    let color_bytes = if has_color { 4 } else { 0 };
    let uv_bytes = if has_uv { if compressed { 4 } else { 8 } } else { 0 };
    let uv2_bytes = if (format & 0x20) != 0 { if compressed { 4 } else { 8 } } else { 0 };
    let attr_stride = color_bytes + uv_bytes + uv2_bytes;

    let mut uvs = vec![[0.0f32; 2]; vc];
    let mut vcolors = vec![albedo_rgba; vc];
    if attr_stride > 0 && ad.len() >= vc * attr_stride {
        for i in 0..vc {
            let mut off = i * attr_stride;
            if has_color {
                for c in 0..4 {
                    let vc_byte = ad[off + c] as u16;
                    vcolors[i][c] = ((vc_byte * albedo_rgba[c] as u16 + 127) / 255) as u8;
                }
                off += 4;
            }
            if has_uv {
                if compressed {
                    let uq = u16::from_le_bytes([ad[off], ad[off + 1]]) as f32 / 65535.0;
                    let vq = u16::from_le_bytes([ad[off + 2], ad[off + 3]]) as f32 / 65535.0;
                    let (su, sv, ou, ov) = if uv_scale[0].abs() > 1e-6 || uv_scale[1].abs() > 1e-6 {
                        (uv_scale[0], uv_scale[1], uv_scale[2], uv_scale[3])
                    } else {
                        (1.0, 1.0, 0.0, 0.0)
                    };
                    uvs[i] = [uq * su + ou, vq * sv + ov];
                } else {
                    uvs[i] = [
                        f32::from_le_bytes(ad[off..off + 4].try_into().unwrap()),
                        f32::from_le_bytes(ad[off + 4..off + 8].try_into().unwrap()),
                    ];
                }
            }
        }
    } else if has_uv && !compressed && ad.len() >= vc * 8 {
        for i in 0..vc {
            let off = i * 8;
            uvs[i] = [
                f32::from_le_bytes(ad[off..off + 4].try_into().unwrap()),
                f32::from_le_bytes(ad[off + 4..off + 8].try_into().unwrap()),
            ];
        }
    }

    // Extract skin weights if present in surface `skin_data`.
    let (bones, weights, influences) = if !sd.is_empty() && ((format & 0xC00) != 0) {
        let inf = if (format & 0x100_0000) != 0 { 8u32 } else { 4u32 };
        let stride = (inf as usize) * 4; // u16 bone + u16 weight per influence
        if sd.len() >= vc * stride {
            let mut b_vec = Vec::with_capacity(vc * inf as usize);
            let mut w_vec = Vec::with_capacity(vc * inf as usize);
            for i in 0..vc {
                let row = &sd[i * stride..(i + 1) * stride];
                let mut sum = 0.0f32;
                let mut row_b = Vec::with_capacity(inf as usize);
                let mut row_w = Vec::with_capacity(inf as usize);
                for k in 0..inf as usize {
                    let b = u16::from_le_bytes([row[k * 2], row[k * 2 + 1]]);
                    let w = u16::from_le_bytes([row[inf as usize * 2 + k * 2], row[inf as usize * 2 + k * 2 + 1]]) as f32
                        / 65535.0;
                    row_b.push(b);
                    row_w.push(w);
                    sum += w;
                }
                if sum > 1e-6 {
                    for w in &mut row_w {
                        *w /= sum;
                    }
                } else if !row_w.is_empty() {
                    row_w[0] = 1.0;
                }
                b_vec.extend_from_slice(&row_b);
                w_vec.extend_from_slice(&row_w);
            }
            (Some(b_vec), Some(w_vec), inf)
        } else {
            (None, None, 4)
        }
    } else {
        (None, None, 4)
    };

    let vertices = (0..vc)
        .map(|i| WiiuMeshVertex {
            pos: positions[i],
            uv: uvs[i],
            normal: normals[i],
            color: vcolors[i],
        })
        .collect();

    Ok(DecodedSurfaceData {
        vertices,
        indices,
        bones,
        weights,
        influences,
    })
}

fn build_primitive_mesh(
    rtype: &str,
    props: &BTreeMap<String, GodotVal>,
) -> Option<(Vec<WiiuMeshVertex>, Vec<u16>)> {
    let rgba = [255u8; 4];
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    match rtype {
        "PlaneMesh" => {
            let sz = props.get("size").and_then(|v| v.as_vec2()).unwrap_or([2.0, 2.0]);
            let hw = sz[0] * 0.5;
            let hd = sz[1] * 0.5;
            let n = [0.0, 1.0, 0.0];
            verts = vec![
                WiiuMeshVertex { pos: [-hw, 0.0, -hd], uv: [0.0, 0.0], normal: n, color: rgba },
                WiiuMeshVertex { pos: [hw, 0.0, -hd], uv: [1.0, 0.0], normal: n, color: rgba },
                WiiuMeshVertex { pos: [hw, 0.0, hd], uv: [1.0, 1.0], normal: n, color: rgba },
                WiiuMeshVertex { pos: [-hw, 0.0, hd], uv: [0.0, 1.0], normal: n, color: rgba },
            ];
            indices = vec![0, 1, 2, 0, 2, 3];
        }
        "QuadMesh" => {
            let sz = props.get("size").and_then(|v| v.as_vec2()).unwrap_or([1.0, 1.0]);
            let hw = sz[0] * 0.5;
            let hh = sz[1] * 0.5;
            let n = [0.0, 0.0, 1.0];
            verts = vec![
                WiiuMeshVertex { pos: [-hw, -hh, 0.0], uv: [0.0, 1.0], normal: n, color: rgba },
                WiiuMeshVertex { pos: [hw, -hh, 0.0], uv: [1.0, 1.0], normal: n, color: rgba },
                WiiuMeshVertex { pos: [hw, hh, 0.0], uv: [1.0, 0.0], normal: n, color: rgba },
                WiiuMeshVertex { pos: [-hw, hh, 0.0], uv: [0.0, 0.0], normal: n, color: rgba },
            ];
            indices = vec![0, 1, 2, 0, 2, 3];
        }
        "BoxMesh" => {
            let sz = props.get("size").and_then(|v| v.as_vec3()).unwrap_or([1.0, 1.0, 1.0]);
            let (hx, hy, hz) = (sz[0] * 0.5, sz[1] * 0.5, sz[2] * 0.5);
            let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
                ([0.0, 0.0, 1.0], [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]]),
                ([0.0, 0.0, -1.0], [[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]]),
                ([-1.0, 0.0, 0.0], [[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]]),
                ([1.0, 0.0, 0.0], [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]]),
                ([0.0, 1.0, 0.0], [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]]),
                ([0.0, -1.0, 0.0], [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]]),
            ];
            let uv4 = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            for (n, corners) in faces {
                let base = verts.len() as u16;
                for (i, pos) in corners.iter().enumerate() {
                    verts.push(WiiuMeshVertex { pos: *pos, uv: uv4[i], normal: n, color: rgba });
                }
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
        "CylinderMesh" => {
            let tr = props.get("top_radius").and_then(|v| v.as_f32()).unwrap_or(0.5);
            let br = props.get("bottom_radius").and_then(|v| v.as_f32()).unwrap_or(0.5);
            let h = props.get("height").and_then(|v| v.as_f32()).unwrap_or(2.0);
            let segs = props
                .get("radial_segments")
                .and_then(|v| v.as_i64())
                .unwrap_or(16)
                .clamp(3, 128) as usize;
            let hh = h * 0.5;
            for i in 0..=segs {
                let t = i as f32 / segs as f32;
                let ang = t * std::f32::consts::TAU;
                let (ca, sa) = (ang.cos(), ang.sin());
                let n = [ca, 0.0, sa];
                verts.push(WiiuMeshVertex { pos: [ca * tr, hh, sa * tr], uv: [t, 0.0], normal: n, color: rgba });
                verts.push(WiiuMeshVertex { pos: [ca * br, -hh, sa * br], uv: [t, 1.0], normal: n, color: rgba });
            }
            for i in 0..segs {
                let a = (i * 2) as u16;
                indices.extend_from_slice(&[a, a + 1, a + 2, a + 2, a + 1, a + 3]);
            }
            let top_c = verts.len() as u16;
            verts.push(WiiuMeshVertex { pos: [0.0, hh, 0.0], uv: [0.5, 0.5], normal: [0.0, 1.0, 0.0], color: rgba });
            let tr_safe = (2.0 * tr).max(1e-8);
            for i in 0..segs {
                let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                let v0 = [a0.cos() * tr, hh, a0.sin() * tr];
                let v1 = [a1.cos() * tr, hh, a1.sin() * tr];
                let i0 = verts.len() as u16;
                verts.push(WiiuMeshVertex { pos: v0, uv: [0.5 + v0[0] / tr_safe, 0.5 + v0[2] / tr_safe], normal: [0.0, 1.0, 0.0], color: rgba });
                verts.push(WiiuMeshVertex { pos: v1, uv: [0.5 + v1[0] / tr_safe, 0.5 + v1[2] / tr_safe], normal: [0.0, 1.0, 0.0], color: rgba });
                indices.extend_from_slice(&[top_c, i0, i0 + 1]);
            }
            let bot_c = verts.len() as u16;
            verts.push(WiiuMeshVertex { pos: [0.0, -hh, 0.0], uv: [0.5, 0.5], normal: [0.0, -1.0, 0.0], color: rgba });
            let br_safe = (2.0 * br).max(1e-8);
            for i in 0..segs {
                let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                let v0 = [a0.cos() * br, -hh, a0.sin() * br];
                let v1 = [a1.cos() * br, -hh, a1.sin() * br];
                let i0 = verts.len() as u16;
                verts.push(WiiuMeshVertex { pos: v0, uv: [0.5 + v0[0] / br_safe, 0.5 + v0[2] / br_safe], normal: [0.0, -1.0, 0.0], color: rgba });
                verts.push(WiiuMeshVertex { pos: v1, uv: [0.5 + v1[0] / br_safe, 0.5 + v1[2] / br_safe], normal: [0.0, -1.0, 0.0], color: rgba });
                indices.extend_from_slice(&[bot_c, i0 + 1, i0]);
            }
        }
        "SphereMesh" => {
            let r = props.get("radius").and_then(|v| v.as_f32()).unwrap_or(0.5);
            let h = props.get("height").and_then(|v| v.as_f32()).unwrap_or(1.0) * 0.5;
            let segs = 16usize;
            let rings = 8usize;
            for iy in 0..=rings {
                let v = iy as f32 / rings as f32;
                let phi = v * std::f32::consts::PI;
                for ix in 0..=segs {
                    let u = ix as f32 / segs as f32;
                    let theta = u * std::f32::consts::TAU;
                    let n = normalize_vec3([phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()]);
                    verts.push(WiiuMeshVertex {
                        pos: [n[0] * r, n[1] * h, n[2] * r],
                        uv: [u, v],
                        normal: n,
                        color: rgba,
                    });
                }
            }
            for iy in 0..rings {
                for ix in 0..segs {
                    let a = (iy * (segs + 1) + ix) as u16;
                    let b = a + 1;
                    let c = ((iy + 1) * (segs + 1) + ix) as u16;
                    let d = c + 1;
                    indices.extend_from_slice(&[a, c, b, b, c, d]);
                }
            }
        }
        _ => return None,
    }
    Some((verts, indices))
}

fn rgba_to_bytes(c: [f32; 4]) -> [u8; 4] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn resolve_material_albedo_and_tint(
    doc: &GodotDoc,
    vfs: &BuckshotVfs,
    tex_planner: &TexturePlanner,
    mat_val: &GodotVal,
) -> (String, [u8; 4]) {
    let mut albedo_tex = String::new();
    let mut rgba = [255u8; 4];

    let extract_props = |d: &GodotDoc, props: &BTreeMap<String, GodotVal>| -> (String, [u8; 4]) {
        let mut tex = String::new();
        if let Some(GodotVal::ExtId(eid)) = props.get("albedo_texture") {
            if let Some((_, p)) = d.ext_resources.get(eid) {
                tex = tex_planner.runtime_texture_name(p);
            }
        }
        let col = props
            .get("albedo_color")
            .and_then(|v| v.as_color())
            .map(rgba_to_bytes)
            .unwrap_or([255u8; 4]);
        (tex, col)
    };

    match mat_val {
        GodotVal::SubId(sid) => {
            if let Some(sub) = doc.sub_resources.get(sid) {
                (albedo_tex, rgba) = extract_props(doc, &sub.props);
            }
        }
        GodotVal::ExtId(eid) => {
            if let Some((_, mat_path)) = doc.ext_resources.get(eid) {
                if let Ok((_, mat_doc)) = vfs.load_doc(mat_path) {
                    (albedo_tex, rgba) = extract_props(&mat_doc, &mat_doc.root_props);
                }
            }
        }
        _ => {}
    }
    (albedo_tex, rgba)
}

/// Converts a GLB (glTF 2.0 binary) into a combined/split `.mesh` matching `convert_meshes.py`,
/// applying full scene node world transforms, extracting embedded textures via `TexturePlanner`,
/// and returning `(split_mesh_binaries, primary_tex_bmp, first_mesh_node_name, first_node_local_tr)`.
fn convert_glb_for_scene(
    glb: &[u8],
    rel_src: &str,
    tex_planner: &mut TexturePlanner,
) -> Result<(Vec<(String, Vec<u8>)>, String, String, [f32; 12])> {
    ensure!(glb.len() >= 20 && &glb[0..4] == b"glTF", "Invalid GLB magic");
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
    let root: serde_json::Value =
        serde_json::from_slice(json_chunk.context("GLB missing JSON chunk")?)?;
    let bin = bin_chunk.unwrap_or(&[]);

    let accessors = root.get("accessors").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let views = root.get("bufferViews").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let meshes = root.get("meshes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let nodes = root.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let scenes = root.get("scenes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let materials = root.get("materials").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let textures = root.get("textures").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let images = root.get("images").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let node_local_mat = |node: &serde_json::Value| -> [f32; 16] {
        if let Some(m) = node.get("matrix").and_then(|v| v.as_array()) {
            if m.len() == 16 {
                let mut f = [0.0f32; 16];
                for (i, v) in m.iter().enumerate() {
                    f[i] = v.as_f64().unwrap_or(0.0) as f32;
                }
                // glTF matrix is column-major; convert to row-major 4x4.
                return [
                    f[0], f[4], f[8], f[12], //
                    f[1], f[5], f[9], f[13], //
                    f[2], f[6], f[10], f[14], //
                    f[3], f[7], f[11], f[15], //
                ];
            }
        }
        let get3 = |k: &str, def: [f32; 3]| -> [f32; 3] {
            node.get(k)
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 3)
                .map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32])
                .unwrap_or(def)
        };
        let get4 = |k: &str, def: [f32; 4]| -> [f32; 4] {
            node.get(k)
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 4)
                .map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32, a[3].as_f64().unwrap_or(1.0) as f32])
                .unwrap_or(def)
        };
        let tr = godot_trs_to_transform3d(
            get3("translation", [0.0, 0.0, 0.0]),
            get4("rotation", [0.0, 0.0, 0.0, 1.0]),
            get3("scale", [1.0, 1.0, 1.0]),
        );
        [
            tr[0], tr[1], tr[2], tr[9], //
            tr[3], tr[4], tr[5], tr[10], //
            tr[6], tr[7], tr[8], tr[11], //
            0.0, 0.0, 0.0, 1.0,
        ]
    };

    let read_accessor_f32_norm = |acc_idx: usize, comps: usize| -> Result<Vec<f32>> {
        let acc = accessors.get(acc_idx).context("Invalid GLB accessor")?;
        let bv_idx = acc.get("bufferView").and_then(|v| v.as_u64()).context("Missing bufferView")? as usize;
        let count = acc.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let ct = acc.get("componentType").and_then(|v| v.as_u64()).unwrap_or(5126);
        let norm = acc.get("normalized").and_then(|v| v.as_bool()).unwrap_or(false);
        let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let bv = views.get(bv_idx).context("Invalid GLB bufferView")?;
        let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let csz = match ct {
            5120 | 5121 => 1usize,
            5122 | 5123 => 2usize,
            _ => 4usize,
        };
        let stride = bv
            .get("byteStride")
            .and_then(|v| v.as_u64())
            .map(|s| s as usize)
            .unwrap_or(comps * csz);
        let mut out = Vec::with_capacity(count * comps);
        for i in 0..count {
            let base = bv_off + acc_off + i * stride;
            ensure!(base + comps * csz <= bin.len(), "GLB accessor OOB");
            for c in 0..comps {
                let off = base + c * csz;
                let v = match ct {
                    5120 => {
                        let x = (bin[off] as i8) as f32;
                        if norm { (x / 127.0).max(-1.0) } else { x }
                    }
                    5121 => {
                        let x = bin[off] as f32;
                        if norm { x / 255.0 } else { x }
                    }
                    5122 => {
                        let x = i16::from_le_bytes([bin[off], bin[off + 1]]) as f32;
                        if norm { (x / 32767.0).max(-1.0) } else { x }
                    }
                    5123 => {
                        let x = u16::from_le_bytes([bin[off], bin[off + 1]]) as f32;
                        if norm { x / 65535.0 } else { x }
                    }
                    _ => f32::from_le_bytes(bin[off..off + 4].try_into().unwrap()),
                };
                out.push(v);
            }
        }
        Ok(out)
    };

    let read_indices = |acc_idx: usize| -> Result<Vec<u32>> {
        let acc = accessors.get(acc_idx).context("Invalid GLB index accessor")?;
        let bv_idx = acc.get("bufferView").and_then(|v| v.as_u64()).context("Missing index BV")? as usize;
        let count = acc.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let ct = acc.get("componentType").and_then(|v| v.as_u64()).unwrap_or(5123);
        let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let bv = views.get(bv_idx).context("Invalid index BV")?;
        let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let base = bv_off + acc_off;
        Ok(match ct {
            5121 => bin[base..base + count].iter().map(|&b| b as u32).collect(),
            5123 => bin[base..base + count * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]) as u32)
                .collect(),
            5125 => bin[base..base + count * 4]
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect(),
            _ => Vec::new(),
        })
    };

    let mut source_tex_cache: HashMap<usize, String> = HashMap::new();
    let mut first_mesh_name = "Mesh".to_string();
    let mut first_local_tr = identity_transform3d();
    let mut found_first = false;

    for gn in &nodes {
        if gn.get("mesh").is_some() {
            if let Some(nm) = gn.get("name").and_then(|v| v.as_str()) {
                if !nm.is_empty() {
                    first_mesh_name = nm.to_string();
                }
            }
            let m = node_local_mat(gn);
            first_local_tr = [m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10], m[3], m[7], m[11]];
            found_first = true;
            break;
        }
    }
    let _ = found_first;

    // Collect flattened triangle primitives matching `convert_meshes.py`.
    let mut all_verts: Vec<WiiuMeshVertex> = Vec::new();
    let mut all_indices: Vec<u32> = Vec::new();
    let mut tex_candidates: Vec<String> = Vec::new();

    let scene_idx = root.get("scene").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let root_nodes: Vec<usize> = if let Some(sc) = scenes.get(scene_idx) {
        sc.get("nodes")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_u64().map(|u| u as usize)).collect())
            .unwrap_or_default()
    } else {
        (0..nodes.len()).filter(|&i| nodes[i].get("mesh").is_some()).collect()
    };

    let mut stack: Vec<(usize, [f32; 16])> =
        root_nodes.into_iter().rev().map(|i| (i, mat4_identity())).collect();

    while let Some((ni, parent_world)) = stack.pop() {
        let Some(node) = nodes.get(ni) else { continue };
        let world = mat4_mul(&parent_world, &node_local_mat(node));
        if let Some(mi) = node.get("mesh").and_then(|v| v.as_u64()).map(|u| u as usize) {
            if let Some(mesh) = meshes.get(mi) {
                let norm_mat = mat4_inverse_3x3(&world);
                let prims = mesh.get("primitives").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                for prim in prims {
                    if prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4) != 4 {
                        continue;
                    }
                    let Some(attrs) = prim.get("attributes").and_then(|v| v.as_object()) else {
                        continue;
                    };
                    let Some(pos_idx) = attrs.get("POSITION").and_then(|v| v.as_u64()) else {
                        continue;
                    };
                    let pos_raw = read_accessor_f32_norm(pos_idx as usize, 3)?;
                    let vc = pos_raw.len() / 3;
                    if vc == 0 {
                        continue;
                    }
                    let nrm_raw = attrs
                        .get("NORMAL")
                        .and_then(|v| v.as_u64())
                        .and_then(|i| read_accessor_f32_norm(i as usize, 3).ok());
                    let uv_raw = attrs
                        .get("TEXCOORD_0")
                        .and_then(|v| v.as_u64())
                        .and_then(|i| read_accessor_f32_norm(i as usize, 2).ok());
                    let col_raw = attrs.get("COLOR_0").and_then(|v| v.as_u64()).and_then(|idx| {
                        let acc = accessors.get(idx as usize)?;
                        let comps = match acc.get("type").and_then(|t| t.as_str()) {
                            Some("VEC3") => 3usize,
                            _ => 4usize,
                        };
                        read_accessor_f32_norm(idx as usize, comps)
                            .ok()
                            .map(|d| (comps, d))
                    });
                    let idx_u32 = prim
                        .get("indices")
                        .and_then(|v| v.as_u64())
                        .and_then(|i| read_indices(i as usize).ok())
                        .unwrap_or_else(|| (0..vc as u32).collect());

                    let base = all_verts.len() as u32;
                    for v in 0..vc {
                        let px = pos_raw[v * 3];
                        let py = pos_raw[v * 3 + 1];
                        let pz = pos_raw[v * 3 + 2];
                        let wp = [
                            world[0] * px + world[1] * py + world[2] * pz + world[3],
                            world[4] * px + world[5] * py + world[6] * pz + world[7],
                            world[8] * px + world[9] * py + world[10] * pz + world[11],
                        ];
                        let (nx, ny, nz) = nrm_raw
                            .as_ref()
                            .map(|n| (n[v * 3], n[v * 3 + 1], n[v * 3 + 2]))
                            .unwrap_or((0.0, 0.0, 1.0));
                        // Normal matrix = transpose(inverse(upper 3x3)) -> row_major[c*3+r].
                        let wn = normalize_vec3([
                            norm_mat[0] * nx + norm_mat[3] * ny + norm_mat[6] * nz,
                            norm_mat[1] * nx + norm_mat[4] * ny + norm_mat[7] * nz,
                            norm_mat[2] * nx + norm_mat[5] * ny + norm_mat[8] * nz,
                        ]);
                        let uv = uv_raw
                            .as_ref()
                            .map(|u| [u[v * 2], u[v * 2 + 1]])
                            .unwrap_or([0.0, 0.0]);
                        let color = if let Some((comps, ref cd)) = col_raw {
                            let scale = |val: f32| -> u8 {
                                let v_norm = if val > 1.0 { val / 255.0 } else { val };
                                (v_norm.clamp(0.0, 1.0) * 255.0).round() as u8
                            };
                            if comps == 4 {
                                [scale(cd[v * 4]), scale(cd[v * 4 + 1]), scale(cd[v * 4 + 2]), scale(cd[v * 4 + 3])]
                            } else {
                                [scale(cd[v * 3]), scale(cd[v * 3 + 1]), scale(cd[v * 3 + 2]), 255]
                            }
                        } else {
                            [255, 255, 255, 255]
                        };
                        all_verts.push(WiiuMeshVertex {
                            pos: wp,
                            uv,
                            normal: wn,
                            color,
                        });
                    }
                    all_indices.extend(idx_u32.into_iter().map(|i| i + base));

                    if let Some(mat_idx) = prim.get("material").and_then(|v| v.as_u64()).map(|u| u as usize) {
                        if let Some(tex_idx) = materials
                            .get(mat_idx)
                            .and_then(|m| m.get("pbrMetallicRoughness"))
                            .and_then(|p| p.get("baseColorTexture"))
                            .and_then(|b| b.get("index"))
                            .and_then(|v| v.as_u64())
                            .map(|u| u as usize)
                        {
                            if let Some(src_idx) = textures
                                .get(tex_idx)
                                .and_then(|t| t.get("source"))
                                .and_then(|v| v.as_u64())
                                .map(|u| u as usize)
                            {
                                if let Some(cached) = source_tex_cache.get(&src_idx) {
                                    if !cached.is_empty() {
                                        tex_candidates.push(cached.clone());
                                    }
                                } else {
                                    let mut found_name = String::new();
                                    if let Some(img_obj) = images.get(src_idx) {
                                        if let Some(bv_idx) = img_obj.get("bufferView").and_then(|v| v.as_u64()).map(|u| u as usize) {
                                            if let Some(bv) = views.get(bv_idx) {
                                                let off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                                                let len = bv.get("byteLength").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                                                if off + len <= bin.len() && len > 0 {
                                                    if let Some(bmp) = tex_planner.register_embedded_blob(
                                                        &bin[off..off + len],
                                                        &format!("{rel_src}#{src_idx}"),
                                                    ) {
                                                        found_name = bmp;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    source_tex_cache.insert(src_idx, found_name.clone());
                                    if !found_name.is_empty() {
                                        tex_candidates.push(found_name);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(ch) = node.get("children").and_then(|v| v.as_array()) {
            for c in ch.iter().rev() {
                if let Some(ci) = c.as_u64() {
                    stack.push((ci as usize, world));
                }
            }
        }
    }

    tex_candidates.sort();
    let tex_name = tex_candidates.first().cloned().unwrap_or_default();
    if all_verts.is_empty() {
        return Ok((Vec::new(), tex_name, first_mesh_name, first_local_tr));
    }

    let safe_stem = {
        let base = rel_src.replace('/', "__").replace(' ', "_");
        let s = base.rsplit_once('.').map(|(a, _)| a).unwrap_or(&base);
        if s.len() > 160 {
            format!("{}__{}", &s[..120], &sha256_hex(rel_src.as_bytes())[..10])
        } else {
            s.to_string()
        }
    };

    let mut out_meshes = Vec::new();
    if all_verts.len() <= 65535 && all_indices.iter().all(|&x| x <= 65535) {
        let idx16: Vec<u16> = all_indices.iter().map(|&x| x as u16).collect();
        let bytes = encode_wiiu_mesh(&all_verts, &idx16, &tex_name)?;
        out_meshes.push((format!("glb_local__{safe_stem}.mesh"), bytes));
    } else {
        let mut part = 0usize;
        let mut cur_verts = Vec::new();
        let mut cur_idx = Vec::new();
        let mut remap = HashMap::<u32, u16>::new();
        for tri in all_indices.chunks_exact(3) {
            if cur_verts.len() + 3 > 65535 {
                let bytes = encode_wiiu_mesh(&cur_verts, &cur_idx, &tex_name)?;
                out_meshes.push((format!("glb_local__{safe_stem}_p{part:02}.mesh"), bytes));
                part += 1;
                cur_verts.clear();
                cur_idx.clear();
                remap.clear();
            }
            for &ov in tri {
                let ni = *remap.entry(ov).or_insert_with(|| {
                    let ni = cur_verts.len() as u16;
                    cur_verts.push(all_verts[ov as usize]);
                    ni
                });
                cur_idx.push(ni);
            }
        }
        if !cur_verts.is_empty() {
            let bytes = encode_wiiu_mesh(&cur_verts, &cur_idx, &tex_name)?;
            out_meshes.push((format!("glb_local__{safe_stem}_p{part:02}.mesh"), bytes));
        }
    }

    Ok((out_meshes, tex_name, first_mesh_name, first_local_tr))
}

#[derive(Default)]
struct MeshAndSkinRegistry {
    meshes: HashMap<String, Vec<u8>>,
    skins: HashMap<String, Vec<u8>>,
    /// `(scene_rel, mesh_sub_id)` -> Vec<(mesh_filename, surface_skin_opt)>
    embedded_surfaces: HashMap<(String, String), Vec<(String, Option<DecodedSurfaceSkin>)>>,
    /// `ext_mesh_res_rel` -> Vec<(mesh_filename, surface_skin_opt)>
    external_mesh_res: HashMap<String, Vec<(String, Option<DecodedSurfaceSkin>)>>,
    /// `glb_rel` -> (mesh_files, first_tex, first_mesh_name, first_local_tr)
    glb_cache: HashMap<String, (Vec<String>, String, String, [f32; 12])>,
}

#[derive(Clone)]
struct DecodedSurfaceSkin {
    skin_bin_vertices: Vec<[f32; 3]>,
    skin_bin_normals: Vec<[f32; 3]>,
    skin_bin_uvs: Vec<[f32; 2]>,
    bones: Vec<u16>,
    weights: Vec<f32>,
    influences: u32,
}

impl MeshAndSkinRegistry {
    fn encode_surface_and_register(
        &mut self,
        file_stem: &str,
        surf_idx: usize,
        surface: &DecodedSurfaceData,
        tex_name: &str,
    ) -> Result<(Vec<String>, Option<DecodedSurfaceSkin>)> {
        let mut names = Vec::new();
        let skin_opt = match (&surface.bones, &surface.weights) {
            (Some(b), Some(w)) if surface.vertices.len() <= 65535 => Some(DecodedSurfaceSkin {
                skin_bin_vertices: surface.vertices.iter().map(|v| v.pos).collect(),
                skin_bin_normals: surface.vertices.iter().map(|v| v.normal).collect(),
                skin_bin_uvs: surface.vertices.iter().map(|v| v.uv).collect(),
                bones: b.clone(),
                weights: w.clone(),
                influences: surface.influences,
            }),
            _ => None,
        };

        if surface.vertices.len() <= 65535 && surface.indices.iter().all(|&x| x <= 65535) {
            let idx16: Vec<u16> = surface.indices.iter().map(|&x| x as u16).collect();
            let mesh_name = format!("{file_stem}_s{surf_idx:02}.mesh");
            if !self.meshes.contains_key(&mesh_name) {
                let bytes = encode_wiiu_mesh(&surface.vertices, &idx16, tex_name)?;
                self.meshes.insert(mesh_name.clone(), bytes);
            }
            names.push(mesh_name);
        } else {
            let mut part = 0usize;
            let mut cur_verts = Vec::new();
            let mut cur_idx = Vec::new();
            let mut remap = HashMap::<u32, u16>::new();
            for tri in surface.indices.chunks_exact(3) {
                if cur_verts.len() + 3 > 65535 {
                    let mesh_name = format!("{file_stem}_s{surf_idx:02}_p{part:02}.mesh");
                    if !self.meshes.contains_key(&mesh_name) {
                        let bytes = encode_wiiu_mesh(&cur_verts, &cur_idx, tex_name)?;
                        self.meshes.insert(mesh_name.clone(), bytes);
                    }
                    names.push(mesh_name);
                    part += 1;
                    cur_verts.clear();
                    cur_idx.clear();
                    remap.clear();
                }
                for &ov in tri {
                    let ni = *remap.entry(ov).or_insert_with(|| {
                        let ni = cur_verts.len() as u16;
                        cur_verts.push(surface.vertices[ov as usize]);
                        ni
                    });
                    cur_idx.push(ni);
                }
            }
            if !cur_verts.is_empty() {
                let mesh_name = format!("{file_stem}_s{surf_idx:02}_p{part:02}.mesh");
                if !self.meshes.contains_key(&mesh_name) {
                    let bytes = encode_wiiu_mesh(&cur_verts, &cur_idx, tex_name)?;
                    self.meshes.insert(mesh_name.clone(), bytes);
                }
                names.push(mesh_name);
            }
        }
        Ok((names, skin_opt))
    }

    fn ensure_scene_meshes(
        &mut self,
        scene_rel: &str,
        doc: &GodotDoc,
        prefix: &str,
        vfs: &BuckshotVfs,
        tex_planner: &mut TexturePlanner,
    ) -> Result<()> {
        let token = sha1_hex8(scene_rel);
        for (sub_id, sub) in &doc.sub_resources {
            let key = (scene_rel.to_string(), sub_id.clone());
            if self.embedded_surfaces.contains_key(&key) {
                continue;
            }
            let file_stem = format!("{prefix}__{token}__{}", sub_id.to_ascii_lowercase());
            let mut list = Vec::new();
            match sub.rtype.as_str() {
                "ArrayMesh" => {
                    if let Some(GodotVal::Array { items, .. }) = sub.props.get("_surfaces") {
                        for (si, item) in items.iter().enumerate() {
                            if let GodotVal::Dict(dict) = item {
                                let name_is_shadow = dict.iter().any(|(k, v)| {
                                    k == "name" && v.as_str().is_some_and(|s| s == "shadow_mesh")
                                });
                                if name_is_shadow {
                                    continue;
                                }
                                let (tex_name, albedo_rgba) = dict
                                    .iter()
                                    .find(|(k, _)| k == "material")
                                    .map(|(_, mv)| {
                                        resolve_material_albedo_and_tint(doc, vfs, tex_planner, mv)
                                    })
                                    .unwrap_or_else(|| (String::new(), [255u8; 4]));
                                if let Ok(surf) = decode_godot_array_surface(dict, albedo_rgba) {
                                    let (mnames, skin_opt) =
                                        self.encode_surface_and_register(&file_stem, si, &surf, &tex_name)?;
                                    for mname in mnames {
                                        list.push((mname, skin_opt.clone()));
                                    }
                                }
                            }
                        }
                    }
                }
                "PlaneMesh" | "BoxMesh" | "CylinderMesh" | "QuadMesh" | "SphereMesh" => {
                    if let Some((verts, idx16)) = build_primitive_mesh(&sub.rtype, &sub.props) {
                        let (tex_name, albedo_rgba) = sub
                            .props
                            .get("material")
                            .map(|mv| resolve_material_albedo_and_tint(doc, vfs, tex_planner, mv))
                            .unwrap_or_else(|| (String::new(), [255u8; 4]));
                        let tinted: Vec<WiiuMeshVertex> = verts
                            .into_iter()
                            .map(|mut v| {
                                v.color = albedo_rgba;
                                v
                            })
                            .collect();
                        let mesh_name = format!("{file_stem}_s00.mesh");
                        if !self.meshes.contains_key(&mesh_name) {
                            let bytes = encode_wiiu_mesh(&tinted, &idx16, &tex_name)?;
                            self.meshes.insert(mesh_name.clone(), bytes);
                        }
                        list.push((mesh_name, None));
                    }
                }
                _ => continue,
            }
            if !list.is_empty() {
                self.embedded_surfaces.insert(key, list);
            }
        }
        Ok(())
    }

    fn ensure_external_mesh_res(
        &mut self,
        res_rel: &str,
        vfs: &BuckshotVfs,
        tex_planner: &mut TexturePlanner,
    ) -> Result<Vec<(String, Option<DecodedSurfaceSkin>)>> {
        let norm = normalize_res_rel(res_rel).to_ascii_lowercase();
        if let Some(hit) = self.external_mesh_res.get(&norm) {
            return Ok(hit.clone());
        }
        let Ok((_, doc)) = vfs.load_doc(res_rel) else {
            return Ok(Vec::new());
        };
        let mut list = Vec::new();
        let file_stem = format!("ext__{}", sanitize_ascii_stem(&norm));
        if doc.rtype == "ArrayMesh" {
            if let Some(GodotVal::Array { items, .. }) = doc.root_props.get("_surfaces") {
                for (si, item) in items.iter().enumerate() {
                    if let GodotVal::Dict(dict) = item {
                        let (tex_name, albedo_rgba) = dict
                            .iter()
                            .find(|(k, _)| k == "material")
                            .map(|(_, mv)| resolve_material_albedo_and_tint(&doc, vfs, tex_planner, mv))
                            .unwrap_or_else(|| (String::new(), [255u8; 4]));
                        if let Ok(surf) = decode_godot_array_surface(dict, albedo_rgba) {
                            let (mnames, skin_opt) =
                                self.encode_surface_and_register(&file_stem, si, &surf, &tex_name)?;
                            for mname in mnames {
                                list.push((mname, skin_opt.clone()));
                            }
                        }
                    }
                }
            }
        } else if let Some((verts, idx16)) = build_primitive_mesh(&doc.rtype, &doc.root_props) {
            let (tex_name, albedo_rgba) = doc
                .root_props
                .get("material")
                .map(|mv| resolve_material_albedo_and_tint(&doc, vfs, tex_planner, mv))
                .unwrap_or_else(|| (String::new(), [255u8; 4]));
            let tinted: Vec<WiiuMeshVertex> = verts
                .into_iter()
                .map(|mut v| {
                    v.color = albedo_rgba;
                    v
                })
                .collect();
            let mesh_name = format!("{file_stem}_s00.mesh");
            if !self.meshes.contains_key(&mesh_name) {
                let bytes = encode_wiiu_mesh(&tinted, &idx16, &tex_name)?;
                self.meshes.insert(mesh_name.clone(), bytes);
            }
            list.push((mesh_name, None));
        }
        self.external_mesh_res.insert(norm, list.clone());
        Ok(list)
    }

    fn ensure_glb(
        &mut self,
        glb_rel: &str,
        vfs: &BuckshotVfs,
        tex_planner: &mut TexturePlanner,
    ) -> Option<(Vec<String>, String, String, [f32; 12])> {
        let norm = normalize_res_rel(glb_rel);
        let key = norm.to_ascii_lowercase();
        if let Some(hit) = self.glb_cache.get(&key) {
            return Some(hit.clone());
        }
        // Only try raw `.glb` bytes if actual resolved file ends with `.glb` (not `.scn`).
        if let Some(actual) = vfs.resolve_file(&norm) {
            if actual.to_ascii_lowercase().ends_with(".glb") {
                if let Ok(raw) = vfs.source.read_file(&actual) {
                    if let Ok((pairs, tex, fname, tr)) =
                        convert_glb_for_scene(&raw, &norm, tex_planner)
                    {
                        let mut mnames = Vec::with_capacity(pairs.len());
                        for (mn, bytes) in pairs {
                            self.meshes.entry(mn.clone()).or_insert(bytes);
                            mnames.push(mn);
                        }
                        let res = (mnames, tex, fname, tr);
                        self.glb_cache.insert(key, res.clone());
                        return Some(res);
                    }
                }
            }
        }
        None
    }
}

/// Parses a binary `.mesh` buffer's vertex count, positions, normals, and triangle indices.
fn parse_wiiu_mesh_geom(mesh_bytes: &[u8]) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u16>)> {
    if mesh_bytes.len() < 32 {
        return None;
    }
    let vc = u32::from_be_bytes(mesh_bytes[0..4].try_into().ok()?) as usize;
    let ic = u32::from_be_bytes(mesh_bytes[4..8].try_into().ok()?) as usize;
    let end = 32 + vc * 36 + ic * 2;
    if vc == 0 || end > mesh_bytes.len() {
        return None;
    }
    let mut pos = Vec::with_capacity(vc);
    let mut nrm = Vec::with_capacity(vc);
    let mut idx = Vec::with_capacity(ic);
    for i in 0..vc {
        let off = 32 + i * 36;
        pos.push([
            f32::from_be_bytes(mesh_bytes[off..off + 4].try_into().unwrap()),
            f32::from_be_bytes(mesh_bytes[off + 4..off + 8].try_into().unwrap()),
            f32::from_be_bytes(mesh_bytes[off + 8..off + 12].try_into().unwrap()),
        ]);
        nrm.push([
            f32::from_be_bytes(mesh_bytes[off + 20..off + 24].try_into().unwrap()),
            f32::from_be_bytes(mesh_bytes[off + 24..off + 28].try_into().unwrap()),
            f32::from_be_bytes(mesh_bytes[off + 28..off + 32].try_into().unwrap()),
        ]);
    }
    let ioff = 32 + vc * 36;
    for i in 0..ic {
        idx.push(u16::from_be_bytes([mesh_bytes[ioff + i * 2], mesh_bytes[ioff + i * 2 + 1]]));
    }
    Some((pos, nrm, idx))
}

fn transform_point(m: &[f32; 12], p: [f32; 3]) -> [f32; 3] {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[9],
        m[3] * p[0] + m[4] * p[1] + m[5] * p[2] + m[10],
        m[6] * p[0] + m[7] * p[1] + m[8] * p[2] + m[11],
    ]
}

fn transform_normal_tr(m: &[f32; 12], n: [f32; 3]) -> [f32; 3] {
    let m16 = [
        m[0], m[1], m[2], m[9], //
        m[3], m[4], m[5], m[10], //
        m[6], m[7], m[8], m[11], //
        0.0, 0.0, 0.0, 1.0,
    ];
    let inv_t = mat4_inverse_3x3(&m16);
    normalize_vec3([
        inv_t[0] * n[0] + inv_t[3] * n[1] + inv_t[6] * n[2],
        inv_t[1] * n[0] + inv_t[4] * n[1] + inv_t[7] * n[2],
        inv_t[2] * n[0] + inv_t[5] * n[1] + inv_t[8] * n[2],
    ])
}

/// Deterministic points inside unit sphere using concentric Fibonacci spiral (parity with `bake_cup_self_shadow.py`).
fn fibonacci_sphere_points(n: usize) -> Vec<[f32; 3]> {
    let mut pts = Vec::with_capacity(n);
    pts.push([0.0, 0.0, 0.0]);
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
    let denom = (n.saturating_sub(1)).max(1) as f64;
    for i in 1..n {
        let r = ((i as f64 - 0.5) / denom).powf(1.0 / 3.0);
        let y = 1.0 - (2.0 * (i as f64 - 0.5)) / denom;
        let rad = (1.0 - y * y).max(0.0).sqrt();
        let theta = golden * i as f64;
        pts.push([
            (theta.cos() * rad * r) as f32,
            (y * r) as f32,
            (theta.sin() * rad * r) as f32,
        ]);
    }
    pts
}

/// Inverse of the shader's sRGB->linear cubic polynomial (`bake_cup_self_shadow.py:190-201`).
fn linear_to_shader_srgb_byte(vis: f64) -> u8 {
    let y = vis.clamp(0.0, 1.0);
    let mut c = if y > 0.0 { y.max(1e-12).powf(1.0 / 2.2) } else { 0.0 };
    for _ in 0..5 {
        let f = c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878) - y;
        let df = (c * (c * 0.915918033 + 1.364342222) + 0.012522878).max(1e-8);
        c = (c - f / df).clamp(0.0, 1.0);
    }
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Pure-Rust port of `tools/wiiu_port/bake_cup_self_shadow.py`: bakes soft ray-traced
/// interior self-shadow and contact AO into `backroom visual parent/cup`'s `Vertex::color`.
fn bake_cup_self_shadow(
    layout: &SceneLayout,
    meshes: &mut HashMap<String, Vec<u8>>,
    target_node: &str,
    light_node: &str,
    occluder_prefix: &str,
    exclude_substr: &str,
) {
    let Some(cup_inst) = layout.instances.iter().find(|i| i.path == target_node) else {
        return;
    };
    let Some(light) = layout.lights.iter().find(|l| l.path == light_node) else {
        return;
    };
    let Some(cup_bytes) = meshes.get(&cup_inst.mesh_file).cloned() else {
        return;
    };
    let Some((cup_pos_l, cup_nrm_l, _cup_idx)) = parse_wiiu_mesh_geom(&cup_bytes) else {
        return;
    };

    let mut local_xform = HashMap::<String, [f32; 12]>::with_capacity(layout.nodes.len() + layout.instances.len());
    for nd in &layout.nodes {
        local_xform.insert(nd.path.clone(), nd.transform);
    }
    for inst in &layout.instances {
        local_xform.insert(inst.path.clone(), inst.transform);
    }
    let mut world_cache = HashMap::<String, [f32; 12]>::new();
    fn resolve_world(
        path: &str,
        local_xform: &HashMap<String, [f32; 12]>,
        cache: &mut HashMap<String, [f32; 12]>,
    ) -> [f32; 12] {
        if let Some(w) = cache.get(path) {
            return *w;
        }
        let loc = local_xform.get(path).copied().unwrap_or_else(identity_transform3d);
        let w = if let Some((parent, _)) = path.rsplit_once('/') {
            let pw = resolve_world(parent, local_xform, cache);
            compose_transform3d(&pw, &loc)
        } else {
            loc
        };
        cache.insert(path.to_string(), w);
        w
    }

    let cup_mat = resolve_world(target_node, &local_xform, &mut world_cache);
    let cup_pos_w: Vec<[f32; 3]> = cup_pos_l.iter().map(|&p| transform_point(&cup_mat, p)).collect();
    let cup_nrm_w: Vec<[f32; 3]> = cup_nrm_l.iter().map(|&n| transform_normal_tr(&cup_mat, n)).collect();
    let light_pos = light.position;

    let mut cup_min = [f32::INFINITY; 3];
    let mut cup_max = [f32::NEG_INFINITY; 3];
    for p in &cup_pos_w {
        for c in 0..3 {
            cup_min[c] = cup_min[c].min(p[c]);
            cup_max[c] = cup_max[c].max(p[c]);
        }
    }
    let light_radius = 0.65f32;
    let ao_radius = 1.6f32;
    let seg_min = [
        cup_min[0].min(light_pos[0]) - light_radius - 0.5,
        cup_min[1].min(light_pos[1]) - light_radius - 0.5,
        cup_min[2].min(light_pos[2]) - light_radius - 0.5,
    ];
    let seg_max = [
        cup_max[0].max(light_pos[0]) + light_radius + 0.5,
        cup_max[1].max(light_pos[1]) + light_radius + 0.5,
        cup_max[2].max(light_pos[2]) + light_radius + 0.5,
    ];
    let ao_min = [cup_min[0] - ao_radius, cup_min[1] - ao_radius, cup_min[2] - ao_radius];
    let ao_max = [cup_max[0] + ao_radius, cup_max[1] + ao_radius, cup_max[2] + ao_radius];

    struct OccTri {
        v0: [f32; 3],
        e1: [f32; 3],
        e2: [f32; 3],
        bmin: [f32; 3],
        bmax: [f32; 3],
    }
    let mut tris = Vec::<OccTri>::new();
    for inst in &layout.instances {
        if !inst.visible {
            continue;
        }
        if inst.path != target_node && !inst.path.starts_with(occluder_prefix) {
            continue;
        }
        if !exclude_substr.is_empty() && inst.path.contains(exclude_substr) {
            continue;
        }
        let Some(mb) = meshes.get(&inst.mesh_file) else {
            continue;
        };
        let Some((pl, _, idx)) = parse_wiiu_mesh_geom(mb) else {
            continue;
        };
        if idx.len() < 3 {
            continue;
        }
        let wm = resolve_world(&inst.path, &local_xform, &mut world_cache);
        let pw: Vec<[f32; 3]> = pl.iter().map(|&p| transform_point(&wm, p)).collect();
        let mut pmin = [f32::INFINITY; 3];
        let mut pmax = [f32::NEG_INFINITY; 3];
        for p in &pw {
            for c in 0..3 {
                pmin[c] = pmin[c].min(p[c]);
                pmax[c] = pmax[c].max(p[c]);
            }
        }
        let in_l = (0..3).all(|c| pmax[c] >= seg_min[c] && pmin[c] <= seg_max[c]);
        let in_ao = (0..3).all(|c| pmax[c] >= ao_min[c] && pmin[c] <= ao_max[c]);
        if !(in_l || in_ao) {
            continue;
        }
        for tri in idx.chunks_exact(3) {
            let p0 = pw[tri[0] as usize];
            let p1 = pw[tri[1] as usize];
            let p2 = pw[tri[2] as usize];
            tris.push(OccTri {
                v0: p0,
                e1: [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
                e2: [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
                bmin: [p0[0].min(p1[0]).min(p2[0]), p0[1].min(p1[1]).min(p2[1]), p0[2].min(p1[2]).min(p2[2])],
                bmax: [p0[0].max(p1[0]).max(p2[0]), p0[1].max(p1[1]).max(p2[1]), p0[2].max(p1[2]).max(p2[2])],
            });
        }
    }
    if tris.is_empty() {
        return;
    }

    let any_hit = |ro: [f32; 3], rd: [f32; 3], t_max: f32| -> bool {
        let seg_e = [ro[0] + rd[0] * t_max, ro[1] + rd[1] * t_max, ro[2] + rd[2] * t_max];
        let rmin = [ro[0].min(seg_e[0]) - 1e-3, ro[1].min(seg_e[1]) - 1e-3, ro[2].min(seg_e[2]) - 1e-3];
        let rmax = [ro[0].max(seg_e[0]) + 1e-3, ro[1].max(seg_e[1]) + 1e-3, ro[2].max(seg_e[2]) + 1e-3];
        for tr in &tris {
            if tr.bmax[0] < rmin[0]
                || tr.bmin[0] > rmax[0]
                || tr.bmax[1] < rmin[1]
                || tr.bmin[1] > rmax[1]
                || tr.bmax[2] < rmin[2]
                || tr.bmin[2] > rmax[2]
            {
                continue;
            }
            let h = [
                rd[1] * tr.e2[2] - rd[2] * tr.e2[1],
                rd[2] * tr.e2[0] - rd[0] * tr.e2[2],
                rd[0] * tr.e2[1] - rd[1] * tr.e2[0],
            ];
            let a = h[0] * tr.e1[0] + h[1] * tr.e1[1] + h[2] * tr.e1[2];
            if a.abs() <= 1e-7 {
                continue;
            }
            let inv_a = 1.0 / a;
            let s = [ro[0] - tr.v0[0], ro[1] - tr.v0[1], ro[2] - tr.v0[2]];
            let u = inv_a * (s[0] * h[0] + s[1] * h[1] + s[2] * h[2]);
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = [
                s[1] * tr.e1[2] - s[2] * tr.e1[1],
                s[2] * tr.e1[0] - s[0] * tr.e1[2],
                s[0] * tr.e1[1] - s[1] * tr.e1[0],
            ];
            let v = inv_a * (rd[0] * q[0] + rd[1] * q[1] + rd[2] * q[2]);
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = inv_a * (tr.e2[0] * q[0] + tr.e2[1] * q[1] + tr.e2[2] * q[2]);
            if t > 0.006 && t < t_max {
                return true;
            }
        }
        false
    };

    let light_samples = 25usize;
    let light_offsets = fibonacci_sphere_points(light_samples);
    let ao_samples = 24usize;
    let hemi_pos: Vec<[f32; 3]> = fibonacci_sphere_points(ao_samples * 2)
        .into_iter()
        .filter(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) > 0.01)
        .map(normalize_vec3)
        .filter(|d| d[2] > 0.12)
        .take(ao_samples)
        .collect();

    let vcount = cup_pos_w.len();
    let baked_bytes: Vec<u8> = (0..vcount)
        .into_par_iter()
        .map(|i| {
            let n = cup_nrm_w[i];
            let origin = [
                cup_pos_w[i][0] + n[0] * 0.008,
                cup_pos_w[i][1] + n[1] * 0.008,
                cup_pos_w[i][2] + n[2] * 0.008,
            ];
            let mut sh_hits = 0usize;
            for off in &light_offsets {
                let target = [
                    light_pos[0] + off[0] * light_radius,
                    light_pos[1] + off[1] * light_radius,
                    light_pos[2] + off[2] * light_radius,
                ];
                let d = [target[0] - origin[0], target[1] - origin[1], target[2] - origin[2]];
                let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-12);
                let rd = [d[0] / dist, d[1] / dist, d[2] / dist];
                if !any_hit(origin, rd, (dist - 0.01).max(0.01)) {
                    sh_hits += 1;
                }
            }
            let shadow_vis = sh_hits as f64 / light_samples as f64;

            let up = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            let t_vec = normalize_vec3([
                up[1] * n[2] - up[2] * n[1],
                up[2] * n[0] - up[0] * n[2],
                up[0] * n[1] - up[1] * n[0],
            ]);
            let b_vec = [
                n[1] * t_vec[2] - n[2] * t_vec[1],
                n[2] * t_vec[0] - n[0] * t_vec[2],
                n[0] * t_vec[1] - n[1] * t_vec[0],
            ];
            let mut ao_open = 0usize;
            for hd in &hemi_pos {
                let rd = normalize_vec3([
                    t_vec[0] * hd[0] + b_vec[0] * hd[1] + n[0] * hd[2],
                    t_vec[1] * hd[0] + b_vec[1] * hd[1] + n[1] * hd[2],
                    t_vec[2] * hd[0] + b_vec[2] * hd[1] + n[2] * hd[2],
                ]);
                if !any_hit(origin, rd, ao_radius) {
                    ao_open += 1;
                }
            }
            let ao_vis = if hemi_pos.is_empty() {
                1.0
            } else {
                ao_open as f64 / hemi_pos.len() as f64
            };
            let ao_factor = (0.35 + 0.65 * (ao_vis / 0.85).clamp(0.0, 1.0)).clamp(0.15, 1.0);
            linear_to_shader_srgb_byte(shadow_vis * ao_factor)
        })
        .collect();

    let mut out_bytes = cup_bytes;
    for (i, &c) in baked_bytes.iter().enumerate() {
        let off = 32 + i * 36 + 32;
        out_bytes[off] = c;
        out_bytes[off + 1] = c;
        out_bytes[off + 2] = c;
        out_bytes[off + 3] = 255;
    }
    meshes.insert(cup_inst.mesh_file.clone(), out_bytes);
}

// ============================================================================
// Section 8B.3: Scene Expansion, `SceneLayout` & `AutoplaySet` Extractors,
//               Wii U Scene Overrides, `OBL1` & `OBA1` Binary Serializers
// ============================================================================

#[derive(Debug, Clone)]
struct LayoutCamera {
    has_transform: bool,
    transform: [f32; 12],
    fov_degrees: f32,
    near_clip: f32,
    far_clip: f32,
    cull_mask: u32,
    lerp_duration: f32,
    pan_sound_enabled: bool,
}

impl Default for LayoutCamera {
    fn default() -> Self {
        Self {
            has_transform: true,
            transform: identity_transform3d(),
            fov_degrees: 65.5,
            near_clip: 0.1,
            far_clip: 256.0,
            cull_mask: u32::MAX,
            lerp_duration: 0.7,
            pan_sound_enabled: false,
        }
    }
}

#[derive(Debug, Clone)]
struct LayoutShakerSettings {
    camera_intensity: f32,
    camera_duration: f32,
    text_delay: f32,
    text_offset1: f32,
    text_offset2: f32,
    shotgun_delay: f32,
    shotgun_offset1: f32,
    shotgun_offset2: f32,
}

impl Default for LayoutShakerSettings {
    fn default() -> Self {
        Self {
            camera_intensity: 1.0,
            camera_duration: 0.3,
            text_delay: 0.03,
            text_offset1: 0.0,
            text_offset2: 1.0,
            shotgun_delay: 0.05,
            shotgun_offset1: 0.015,
            shotgun_offset2: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
struct LayoutCameraSocket {
    socket_name: String,
    pos: [f32; 3],
    rot_degrees: [f32; 3],
    fov_degrees: f32,
}

#[derive(Debug, Clone)]
struct LayoutParticles {
    path: String,
    data: String,
}

#[derive(Debug, Clone)]
struct LayoutMeshRender {
    path: String,
    cull_mode: i32,
    shading_mode: i32,
    texture_filter: i32,
    material_transparency: i32,
    transparency: f32,
}

#[derive(Debug, Clone)]
struct LayoutEnvironment {
    path: String,
    enabled: bool,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    background_mode: i32,
    sky_texture: String,
    sky_energy: f32,
    sky_rotation: [f32; 3],
    background: [f32; 4],
    ambient_color: [f32; 3],
    ambient_energy: f32,
    exposure: f32,
    tonemap_mode: i32,
    fog_enabled: bool,
    fog_density: f32,
    fog_energy: f32,
    fog_height: f32,
    fog_height_density: f32,
    fog_color: [f32; 3],
}

#[derive(Debug, Clone)]
struct LayoutSignalConnection {
    source_path: String,
    target_path: String,
    signal: String,
    method: String,
    emitted_arguments: u32,
    unbind_arguments: u32,
    once: bool,
    deferred: bool,
    bound_arguments: Vec<SceneVal>,
}

#[derive(Debug, Clone)]
struct LayoutChildOrder {
    parent: String,
    names: Vec<String>,
}

#[derive(Debug, Clone)]
struct LayoutSurface {
    path: String,
    owner: String,
    index: i32,
}

#[derive(Debug, Clone)]
struct LayoutMaterial {
    id: String,
    texture: String,
    albedo: [f32; 4],
    emission: [f32; 4],
    emission_enabled: bool,
    energy: f32,
    metallic: f32,
    roughness: f32,
    transparency: i32,
    depth_draw_mode: i32,
}

#[derive(Debug, Clone)]
struct LayoutMaterialLink {
    path: String,
    material: String,
    override_all: bool,
}

#[derive(Debug, Clone)]
struct LayoutNode {
    path: String,
    ntype: String,
    visible: bool,
}

#[derive(Debug, Clone)]
struct LayoutUiNode {
    authored_layout: bool,
    anchors: [f32; 4],
    offsets: [f32; 4],
    grow_h: i32,
    grow_v: i32,
    minimum_by_locale: BTreeMap<String, [f32; 2]>,
    path: String,
    ntype: String,
    visible: bool,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    scale: [f32; 2],
    pivot: [f32; 2],
    rotation: f32,
    modulate: [f32; 4],
    self_modulate: [f32; 4],
    color: [f32; 4],
    font_color: [f32; 4],
    font_size: i32,
    horizontal_alignment: i32,
    vertical_alignment: i32,
    z_index: i32,
    mouse_filter: i32,
    focus_mode: i32,
    disabled: bool,
    max_lines_visible: i32,
    visible_characters: i32,
    visible_ratio: f32,
    patch_margins: [f32; 4],
    patch_scale: f32,
    patch_draw_center: bool,
    font_resource_path: String,
    texture_path: String,
    text: String,
    // Helper fields (not serialized into OBL1, used for minimumByLocale + shaping)
    autowrap_mode: i32,
    clip_text: bool,
    custom_minimum_size: [f32; 2],
}

#[derive(Debug, Clone)]
struct LayoutBinding {
    field: String,
    kind: String,
    string_values: Vec<String>,
    float_values: Vec<f32>,
    int_values: Vec<i32>,
    vec3_value: [f32; 3],
    float_value: f32,
    int_value: i32,
    bool_value: bool,
}

impl LayoutBinding {
    fn new(field: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            kind: kind.into(),
            string_values: Vec::new(),
            float_values: Vec::new(),
            int_values: Vec::new(),
            vec3_value: [0.0; 3],
            float_value: 0.0,
            int_value: 0,
            bool_value: false,
        }
    }
}

#[derive(Debug, Clone)]
struct LayoutManager {
    path: String,
    ntype: String,
    script_path: String,
    bindings: Vec<LayoutBinding>,
}

#[derive(Debug, Clone)]
struct LayoutResource {
    id: String,
    script_path: String,
    props: Vec<LayoutBinding>,
}

#[derive(Debug, Clone)]
struct LayoutSpeaker {
    path: String,
    stream_path: String,
    volume_db: f32,
    pitch_scale: f32,
    bus: String,
    autoplay: bool,
    looping: bool,
    max_polyphony: i32,
}

#[derive(Debug, Clone)]
struct LayoutAudioServerProperty {
    name: String,
    class_name: String,
    hint_string: String,
    vtype: i32,
    hint: i32,
    usage: i32,
}

#[derive(Debug, Clone)]
struct LayoutCollider {
    body_path: String,
    shape_path: String,
    kind: i32,
    transform: [f32; 12],
    size: [f32; 3],
    radius: f32,
    height: f32,
    triangles: Vec<f32>,
}

#[derive(Debug, Clone)]
struct LayoutPhysicsState {
    path: String,
    layer: u32,
    mask: u32,
    disabled: bool,
}

#[derive(Debug, Clone)]
struct LayoutMusicTrack {
    track_name: String,
    audio_path: String,
    audio_second_loop_path: String,
    batch_index: i32,
    default_low_pass_hz: f32,
    bpm_increment: f32,
}

#[derive(Debug, Clone)]
struct LayoutNode3D {
    path: String,
    ntype: String,
    text: String,
    font_resource_path: String,
    modulate: [f32; 4],
    font_color: [f32; 4],
    font_size: i32,
    pixel_size: f32,
    horizontal_alignment: i32,
    vertical_alignment: i32,
    line_spacing: f32,
    shaded: bool,
    no_depth_test: bool,
    transparency: f32,
    visible: bool,
    transform: [f32; 12],
}

#[derive(Debug, Clone)]
struct LayoutInstance {
    path: String,
    mesh_file: String,
    override_texture: String,
    blend_mode: i32,
    layers: u32,
    visible: bool,
    visibility_range_end: f32,
    transform: [f32; 12],
}

#[derive(Debug, Clone)]
struct LayoutLight {
    path: String,
    position: [f32; 3],
    color: [f32; 3],
    energy: f32,
    range: f32,
    attenuation: f32,
    visible: bool,
    cull_mask: u32,
    negative: bool,
    shadow: bool,
    directional: bool,
    direction: [f32; 3],
}

#[derive(Debug, Clone)]
struct LayoutSkinBind {
    bone: String,
    transform: [f32; 12],
}

#[derive(Debug, Clone)]
struct LayoutSkin {
    path: String,
    file: String,
    skeleton: String,
    binds: Vec<LayoutSkinBind>,
}

#[derive(Debug, Clone)]
struct LayoutBoneAttachment {
    path: String,
    skeleton: String,
    bone: String,
}

#[derive(Debug, Clone)]
struct LayoutBonePose {
    skeleton: String,
    bone: String,
    transform: [f32; 12],
}

#[derive(Debug, Clone)]
struct SceneLayout {
    prefab_name: String,
    camera: LayoutCamera,
    shakers: LayoutShakerSettings,
    camera_sockets: Vec<LayoutCameraSocket>,
    particles: Vec<LayoutParticles>,
    mesh_render: Vec<LayoutMeshRender>,
    environments: Vec<LayoutEnvironment>,
    signal_connections: Vec<LayoutSignalConnection>,
    child_orders: Vec<LayoutChildOrder>,
    surfaces: Vec<LayoutSurface>,
    materials: Vec<LayoutMaterial>,
    material_links: Vec<LayoutMaterialLink>,
    generic_nodes: Vec<LayoutNode>,
    ui_nodes: Vec<LayoutUiNode>,
    managers: Vec<LayoutManager>,
    resources: Vec<LayoutResource>,
    speakers: Vec<LayoutSpeaker>,
    audio_buses: Vec<LayoutAudioBus>,
    audio_low_pass: Vec<LayoutAudioLowPass>,
    audio_server_properties: Vec<LayoutAudioServerProperty>,
    project_settings: Vec<(String, SceneVal)>,
    colliders: Vec<LayoutCollider>,
    physics_states: Vec<LayoutPhysicsState>,
    music_tracks: Vec<LayoutMusicTrack>,
    nodes: Vec<LayoutNode3D>,
    instances: Vec<LayoutInstance>,
    lights: Vec<LayoutLight>,
    skins: Vec<LayoutSkin>,
    bone_attachments: Vec<LayoutBoneAttachment>,
    bone_poses: Vec<LayoutBonePose>,
}

#[derive(Debug, Clone)]
struct AutoplayTrack {
    ttype: String,
    target_path: String,
    property: String,
    value_width: i32,
    interp_mode: i32,
    times: Vec<f32>,
    values: Vec<f32>,
    update_mode: i32,
    transitions: Vec<f32>,
    loop_wrap: bool,
    clip_length: f32,
}

#[derive(Debug, Clone)]
struct AutoplayMethodCall {
    target_path: String,
    time: f32,
    method: String,
    args_raw: String,
    deferred: bool,
    arguments: Option<Vec<SceneVal>>,
}

#[derive(Debug, Clone)]
struct AutoplayAudioCall {
    target_path: String,
    time: f32,
    stream_path: String,
    start_offset: f32,
    end_offset: f32,
}

#[derive(Debug, Clone)]
struct AutoplayAnimation {
    player_path: String,
    animation_name: String,
    speed_scale: f32,
    loop_anim: bool,
    length: f32,
    autoplay: bool,
    tracks: Vec<AutoplayTrack>,
    method_calls: Vec<AutoplayMethodCall>,
    audio_calls: Vec<AutoplayAudioCall>,
}

#[derive(Debug, Clone)]
struct AutoplaySet {
    animations: Vec<AutoplayAnimation>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuckshotOverrides {
    scenes: BuckshotOverridesScenes,
    #[serde(default)]
    scene_patches: HashMap<String, BuckshotScenePatch>,
    #[serde(default)]
    skin_export_excludes: Vec<BuckshotSkinExclude>,
    #[serde(default)]
    material_override_rules: BuckshotMaterialRules,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuckshotOverridesScenes {
    single_player: Vec<String>,
    multiplayer: Vec<String>,
    prefabs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct BuckshotScenePatch {
    #[serde(default)]
    insert_nodes: Vec<BuckshotInsertNode>,
    #[serde(default)]
    set_properties: Vec<BuckshotSetProp>,
    #[serde(default)]
    delete_nodes_if_exists: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuckshotInsertNode {
    parent: String,
    name: String,
    node_type: String,
    #[serde(default)]
    if_missing: bool,
    #[serde(default)]
    overwrite_if_exists: bool,
    #[serde(default)]
    text: String,
    #[serde(default)]
    rect: [f32; 4],
    #[serde(default)]
    scale: Option<[f32; 2]>,
    #[serde(default)]
    pivot_offset: Option<[f32; 2]>,
    #[serde(default)]
    horizontal_alignment: Option<i32>,
    #[serde(default)]
    font_ref: Option<String>,
    #[serde(default)]
    font_size: Option<i32>,
    #[serde(default)]
    children: Vec<BuckshotInsertChild>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuckshotInsertChild {
    name: String,
    node_type: String,
    #[serde(default)]
    texture_ref: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuckshotSetProp {
    path: String,
    #[serde(default)]
    offset_top: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuckshotSkinExclude {
    scene: String,
    path_prefix: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct BuckshotMaterialRules {
    #[serde(default)]
    preserve_on_unmaterialed_primitives: bool,
    #[serde(default)]
    force_override_scenes: Vec<String>,
    #[serde(default)]
    force_override_path_suffixes: Vec<String>,
}

fn default_buckshot_overrides() -> BuckshotOverrides {
    BuckshotOverrides {
        scenes: BuckshotOverridesScenes {
            single_player: vec![
                "scenes/menu.tscn".into(),
                "scenes/main.tscn".into(),
                "scenes/death.tscn".into(),
                "scenes/win.tscn".into(),
                "scenes/heaven.tscn".into(),
            ],
            multiplayer: vec![
                "multiplayer/scenes/mp_lobby.tscn".into(),
                "multiplayer/scenes/mp_main.tscn".into(),
            ],
            prefabs: vec![
                "instances/item_adrenaline.tscn".into(),
                "instances/item_beer can.tscn".into(),
                "instances/item_burner phone.tscn".into(),
                "instances/item_cigarettes.tscn".into(),
                "instances/item_expired medicine.tscn".into(),
                "instances/item_handcuffs.tscn".into(),
                "instances/item_handsaw.tscn".into(),
                "instances/item_inverter.tscn".into(),
                "instances/item_magnifying glass.tscn".into(),
                "instances/shell.tscn".into(),
                "multiplayer/instances/user_instance_main_1.tscn".into(),
                "multiplayer/instances/single_shell_instance.tscn".into(),
                "multiplayer/instances/blood_instance.tscn".into(),
                "multiplayer/instances/smoke_instance.tscn".into(),
                "multiplayer/instances/lobby_result.tscn".into(),
                "multiplayer/instances/custom_item_variable_properties.tscn".into(),
                "multiplayer/instances/custom_sequence_properties.tscn".into(),
                "multiplayer/instances/machine_item remover.tscn".into(),
                "multiplayer/instances/main hand instances/main_hand_instance_scene.tscn".into(),
                "multiplayer/instances/item instances/mp_item_adrenaline.tscn".into(),
                "multiplayer/instances/item instances/mp_item_beer.tscn".into(),
                "multiplayer/instances/item instances/mp_item_burner phone.tscn".into(),
                "multiplayer/instances/item instances/mp_item_cigarettes.tscn".into(),
                "multiplayer/instances/item instances/mp_item_expired medicine.tscn".into(),
                "multiplayer/instances/item instances/mp_item_handcuffs.tscn".into(),
                "multiplayer/instances/item instances/mp_item_handsaw.tscn".into(),
                "multiplayer/instances/item instances/mp_item_indicator remote.tscn".into(),
                "multiplayer/instances/item instances/mp_item_inverter.tscn".into(),
                "multiplayer/instances/item instances/mp_item_jammer.tscn".into(),
                "multiplayer/instances/item instances/mp_item_magnifying glass.tscn".into(),
            ],
        },
        scene_patches: HashMap::new(),
        skin_export_excludes: vec![BuckshotSkinExclude {
            scene: "scenes/main.tscn".into(),
            path_prefix: "dealer model parent/dealer head rigged1/".into(),
        }],
        material_override_rules: BuckshotMaterialRules {
            preserve_on_unmaterialed_primitives: true,
            force_override_scenes: vec!["scenes/menu.tscn".into()],
            force_override_path_suffixes: vec!["/shotgun cut segment".into()],
        },
    }
}

fn load_buckshot_overrides(ppack_opt: Option<&PatchPack>) -> BuckshotOverrides {
    if let Some(pack) = ppack_opt {
        if let Ok(raw) = pack.read_entry("wiiu_overrides.json") {
            if let Ok(parsed) = serde_json::from_slice::<BuckshotOverrides>(&raw) {
                return parsed;
            }
        }
    }
    default_buckshot_overrides()
}

fn prefab_alias_for_rel(scene_rel: &str) -> String {
    let stem = Path::new(scene_rel)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("prefab")
        .to_ascii_lowercase();
    let san: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    format!("prefab_{san}")
}

fn layout_stem_for_scene_rel(scene_rel: &str, is_prefab: bool) -> String {
    if is_prefab {
        prefab_alias_for_rel(scene_rel)
    } else {
        Path::new(scene_rel)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("scene")
            .to_string()
    }
}

fn default_audio_server_properties() -> Vec<LayoutAudioServerProperty> {
    vec![
        LayoutAudioServerProperty {
            name: "AudioServer".into(),
            class_name: String::new(),
            hint_string: "AudioServer".into(),
            vtype: 0,
            hint: 0,
            usage: 128,
        },
        LayoutAudioServerProperty {
            name: "bus_count".into(),
            class_name: String::new(),
            hint_string: String::new(),
            vtype: 2,
            hint: 0,
            usage: 6,
        },
        LayoutAudioServerProperty {
            name: "output_device".into(),
            class_name: String::new(),
            hint_string: String::new(),
            vtype: 4,
            hint: 0,
            usage: 6,
        },
        LayoutAudioServerProperty {
            name: "input_device".into(),
            class_name: String::new(),
            hint_string: String::new(),
            vtype: 4,
            hint: 0,
            usage: 6,
        },
        LayoutAudioServerProperty {
            name: "playback_speed_scale".into(),
            class_name: String::new(),
            hint_string: String::new(),
            vtype: 3,
            hint: 0,
            usage: 6,
        },
        LayoutAudioServerProperty {
            name: "script".into(),
            class_name: "Script".into(),
            hint_string: "Script".into(),
            vtype: 24,
            hint: 17,
            usage: 1048590,
        },
    ]
}

const BUCKSHOT_LOCALES_17: [&str; 17] = [
    "BR", "DE", "EE", "EN", "ES", "ES LATAM", "FR", "IT", "JA", "KO", "PL", "PT", "RU", "TR",
    "UA", "ZHS", "ZHT",
];

struct PropLayer {
    doc: Arc<GodotDoc>,
    scene_rel: String,
    props: Vec<(String, GodotVal)>,
}

struct ExpandedNode {
    name: String,
    rtype: String,
    parent: String,
    layers: Vec<PropLayer>,
    direct_mesh_files: Vec<String>,
    direct_texture: String,
}

impl ExpandedNode {
    fn full_path(&self) -> String {
        if self.parent.is_empty() {
            String::new()
        } else if self.parent == "." {
            self.name.clone()
        } else {
            format!("{}/{}", self.parent, self.name)
        }
    }
}

struct InheritedConn {
    base_prefix: String,
    conn: GodotConnSection,
}

struct ExpandedScene {
    root_name: String,
    root_doc: Arc<GodotDoc>,
    nodes: Vec<ExpandedNode>,
    connections: Vec<InheritedConn>,
}

fn prefix_scene_node_path(prefix: &str, raw: &str) -> String {
    let r = raw.trim();
    if prefix.is_empty() || prefix == "." {
        if r.is_empty() { ".".to_string() } else { r.to_string() }
    } else if r.is_empty() || r == "." {
        prefix.to_string()
    } else {
        format!("{prefix}/{r}")
    }
}

fn resolve_rel_node_path(base_path: &str, raw_rel: &str) -> String {
    let rel = raw_rel.trim();
    if rel.is_empty() {
        return String::new();
    }
    if let Some(rest) = rel.strip_prefix('/') {
        let trimmed = rest.strip_prefix("root/").unwrap_or(rest);
        let after_scene = trimmed.split_once('/').map(|x| x.1).unwrap_or("");
        return if after_scene.is_empty() {
            ".".to_string()
        } else {
            after_scene.to_string()
        };
    }
    let mut parts: Vec<String> = if base_path.is_empty() || base_path == "." {
        Vec::new()
    } else {
        base_path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect()
    };
    for seg in rel.split('/') {
        let s = seg.trim();
        if s.is_empty() || s == "." {
            continue;
        }
        if s == ".." {
            parts.pop();
        } else {
            parts.push(s.to_string());
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn format_binding_node_path(manager_path: &str, owner_path: &str, raw_np: &str) -> String {
    let trimmed = raw_np.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let abs = resolve_rel_node_path(owner_path, trimmed);
    if abs.is_empty() {
        return String::new();
    }
    if abs == "." {
        if manager_path.is_empty() || manager_path == "." {
            return ".".to_string();
        }
        let depth = manager_path.split('/').filter(|s| !s.is_empty()).count();
        return vec![".."; depth].join("/");
    }
    abs
}

fn split_node_and_subprop(expr: &str) -> (&str, &str) {
    match expr.split_once(':') {
        Some((n, p)) => (n, p),
        None => (expr, ""),
    }
}

struct SceneExpander<'a> {
    vfs: &'a BuckshotVfs,
    mesh_reg: &'a mut MeshAndSkinRegistry,
    tex_planner: &'a mut TexturePlanner,
    doc_cache: HashMap<String, Arc<GodotDoc>>,
}

impl<'a> SceneExpander<'a> {
    fn get_doc(&mut self, res_rel: &str) -> Result<Arc<GodotDoc>> {
        let key = normalize_res_rel(res_rel).to_ascii_lowercase();
        if let Some(d) = self.doc_cache.get(&key) {
            return Ok(d.clone());
        }
        let (_, doc) = self.vfs.load_doc(res_rel)?;
        let arc = Arc::new(doc);
        self.doc_cache.insert(key, arc.clone());
        Ok(arc)
    }

    fn expand_recursive(
        &mut self,
        scene_rel: &str,
        mesh_prefix: &str,
        wrap_as_prefab: bool,
        stack: &mut HashSet<String>,
    ) -> Result<ExpandedScene> {
        let norm_rel = normalize_res_rel(scene_rel);
        let low_key = norm_rel.to_ascii_lowercase();
        let doc = self.get_doc(&norm_rel)?;
        self.mesh_reg
            .ensure_scene_meshes(&norm_rel, &doc, mesh_prefix, self.vfs, self.tex_planner)?;

        let root_name = doc
            .nodes
            .first()
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "Root".to_string());

        if stack.contains(&low_key) {
            return Ok(ExpandedScene {
                root_name,
                root_doc: doc,
                nodes: Vec::new(),
                connections: Vec::new(),
            });
        }
        stack.insert(low_key.clone());

        let mut source_nodes: Vec<GodotNodeSection> = doc.nodes.clone();
        let mut source_conns: Vec<GodotConnSection> = doc.connections.clone();
        if wrap_as_prefab && !source_nodes.is_empty() {
            source_nodes[0].name = "__prefab".to_string();
            source_nodes[0].parent = ".".to_string();
            for n in source_nodes.iter_mut().skip(1) {
                if n.parent.is_empty() || n.parent == "." {
                    n.parent = "__prefab".to_string();
                } else {
                    n.parent = format!("__prefab/{}", n.parent);
                }
            }
            source_nodes.insert(
                0,
                GodotNodeSection {
                    name: "PrefabContainer".to_string(),
                    rtype: "Node3D".to_string(),
                    parent: String::new(),
                    instance_id: String::new(),
                    props: Vec::new(),
                    groups: Vec::new(),
                },
            );
            for c in &mut source_conns {
                c.from = prefix_scene_node_path("__prefab", &c.from);
                c.to = prefix_scene_node_path("__prefab", &c.to);
            }
        }

        let mut out_nodes: Vec<ExpandedNode> = Vec::new();
        let mut out_conns: Vec<InheritedConn> = source_conns
            .into_iter()
            .map(|c| InheritedConn {
                base_prefix: String::new(),
                conn: c,
            })
            .collect();

        for node in source_nodes {
            if node.instance_id.is_empty() {
                if !node.rtype.is_empty() {
                    out_nodes.push(ExpandedNode {
                        name: node.name,
                        rtype: node.rtype,
                        parent: node.parent,
                        layers: vec![PropLayer {
                            doc: doc.clone(),
                            scene_rel: norm_rel.clone(),
                            props: node.props,
                        }],
                        direct_mesh_files: Vec::new(),
                        direct_texture: String::new(),
                    });
                } else {
                    // Inherited node override within same scene
                    for existing in &mut out_nodes {
                        if existing.name == node.name && existing.parent == node.parent {
                            existing.layers.push(PropLayer {
                                doc: doc.clone(),
                                scene_rel: norm_rel.clone(),
                                props: node.props,
                            });
                            break;
                        }
                    }
                }
                continue;
            }

            let Some((ext_type, ext_path)) = doc.ext_resources.get(&node.instance_id) else {
                continue;
            };
            if ext_type != "PackedScene" {
                continue;
            }
            let child_rel = normalize_res_rel(ext_path);
            let host_parent = node.parent.clone();
            let host_name = node.name.clone();
            let host_root_path = if host_parent.is_empty() || host_parent == "." {
                host_name.clone()
            } else {
                format!("{host_parent}/{host_name}")
            };

            // Check if GLB raw asset vs Godot-imported .scn
            let is_raw_glb = child_rel.to_ascii_lowercase().ends_with(".glb")
                && self
                    .vfs
                    .resolve_file(&child_rel)
                    .is_some_and(|p| p.to_ascii_lowercase().ends_with(".glb"));
            if is_raw_glb {
                let host = ExpandedNode {
                    name: host_name.clone(),
                    rtype: "Node3D".to_string(),
                    parent: host_parent.clone(),
                    layers: vec![PropLayer {
                        doc: doc.clone(),
                        scene_rel: norm_rel.clone(),
                        props: node.props,
                    }],
                    direct_mesh_files: Vec::new(),
                    direct_texture: String::new(),
                };
                out_nodes.push(host);
                if let Some((mnames, first_tex, mesh_child_name, tr)) =
                    self.mesh_reg.ensure_glb(&child_rel, self.vfs, self.tex_planner)
                {
                    let mut child_props = Vec::new();
                    if tr != identity_transform3d() {
                        child_props.push(("transform".to_string(), GodotVal::Transform3D(tr)));
                    }
                    out_nodes.push(ExpandedNode {
                        name: mesh_child_name,
                        rtype: "MeshInstance3D".to_string(),
                        parent: host_root_path,
                        layers: vec![PropLayer {
                            doc: doc.clone(),
                            scene_rel: child_rel,
                            props: child_props,
                        }],
                        direct_mesh_files: mnames,
                        direct_texture: first_tex,
                    });
                }
                continue;
            }

            let Ok(child_exp) = self.expand_recursive(&child_rel, mesh_prefix, false, stack) else {
                continue;
            };
            if child_exp.nodes.is_empty() {
                continue;
            }
            let Some(root_idx) = child_exp.nodes.iter().position(|n| n.parent.is_empty()) else {
                continue;
            };

            for (i, mut cnode) in child_exp.nodes.into_iter().enumerate() {
                if i == root_idx {
                    cnode.parent = host_parent.clone();
                    cnode.name = host_name.clone();
                    cnode.layers.push(PropLayer {
                        doc: doc.clone(),
                        scene_rel: norm_rel.clone(),
                        props: node.props.clone(),
                    });
                } else if host_parent.is_empty() {
                    if cnode.parent.is_empty() {
                        cnode.parent = ".".to_string();
                    }
                } else if cnode.parent.is_empty() || cnode.parent == "." {
                    cnode.parent = host_root_path.clone();
                } else {
                    cnode.parent = format!("{host_root_path}/{}", cnode.parent);
                }
                out_nodes.push(cnode);
            }
            for iconn in child_exp.connections {
                let prefixed = prefix_scene_node_path(&host_root_path, &iconn.base_prefix);
                out_conns.push(InheritedConn {
                    base_prefix: prefixed,
                    conn: iconn.conn,
                });
            }
        }

        stack.remove(&low_key);
        Ok(ExpandedScene {
            root_name,
            root_doc: doc,
            nodes: out_nodes,
            connections: out_conns,
        })
    }
}

fn evaluate_godot_curve(sub: &GodotSubResource) -> Vec<f32> {
    let mut pts: Vec<([f32; 2], f32, f32, i64, i64)> = Vec::new();
    if let Some(GodotVal::Array { items, .. }) = sub.props.get("_data") {
        for chunk in items.chunks_exact(5) {
            let p = chunk[0].as_vec2().unwrap_or([0.0, 0.0]);
            let lt = chunk[1].as_f32().unwrap_or(0.0);
            let rt = chunk[2].as_f32().unwrap_or(0.0);
            let lm = chunk[3].as_i64().unwrap_or(0);
            let rm = chunk[4].as_i64().unwrap_or(0);
            pts.push((p, lt, rt, lm, rm));
        }
    }
    if pts.is_empty() {
        return Vec::new();
    }
    pts.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let mut out = Vec::with_capacity(257);
    for step in 0..=256 {
        let x = step as f32 / 256.0;
        let val = if x <= pts[0].0[0] {
            pts[0].0[1]
        } else if x >= pts[pts.len() - 1].0[0] {
            pts[pts.len() - 1].0[1]
        } else {
            let mut seg = 0usize;
            for j in 0..pts.len() - 1 {
                if x <= pts[j + 1].0[0] {
                    seg = j;
                    break;
                }
            }
            let (p0, _, rt0, _, rm0) = pts[seg];
            let (p1, lt1, _, lm1, _) = pts[seg + 1];
            let dx = (p1[0] - p0[0]).max(1e-6);
            let t = ((x - p0[0]) / dx).clamp(0.0, 1.0);
            if rm0 == 1 || lm1 == 1 {
                p0[1] + (p1[1] - p0[1]) * t
            } else {
                let t2 = t * t;
                let t3 = t2 * t;
                let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                let h10 = t3 - 2.0 * t2 + t;
                let h01 = -2.0 * t3 + 3.0 * t2;
                let h11 = t3 - t2;
                h00 * p0[1] + h10 * (rt0 * dx) + h01 * p1[1] + h11 * (lt1 * dx)
            }
        };
        out.push(val);
    }
    out
}

fn extract_environment_record(
    doc: &GodotDoc,
    vfs: &BuckshotVfs,
    tex_planner: &TexturePlanner,
    env_val: &GodotVal,
    path: String,
) -> Option<LayoutEnvironment> {
    let ext_doc;
    let (env_doc, props) = match env_val {
        GodotVal::SubId(sid) => {
            let s = doc.sub_resources.get(sid)?;
            if s.rtype != "Environment" {
                return None;
            }
            (doc, &s.props)
        }
        GodotVal::ExtId(eid) => {
            let (_, rpath) = doc.ext_resources.get(eid)?;
            let (_, d) = vfs.load_doc(rpath).ok()?;
            ext_doc = d;
            if ext_doc.rtype != "Environment" {
                return None;
            }
            (&ext_doc, &ext_doc.root_props)
        }
        _ => return None,
    };

    let fprop = |k: &str, def: f32| props.get(k).and_then(GodotVal::as_f32).unwrap_or(def);
    let iprop = |k: &str, def: i32| {
        props
            .get(k)
            .and_then(GodotVal::as_i64)
            .map(|v| v as i32)
            .unwrap_or(def)
    };
    let bprop = |k: &str, def: bool| props.get(k).and_then(GodotVal::as_bool).unwrap_or(def);
    let bg = props
        .get("background_color")
        .and_then(GodotVal::as_color)
        .unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let amb = props
        .get("ambient_light_color")
        .and_then(GodotVal::as_color)
        .map(|c| [c[0], c[1], c[2]])
        .unwrap_or([0.0, 0.0, 0.0]);
    let fog_c = props
        .get("fog_light_color")
        .and_then(GodotVal::as_color)
        .map(|c| [c[0], c[1], c[2]])
        .unwrap_or([0.5, 0.6, 0.7]);
    let sky_rot = props
        .get("sky_rotation")
        .and_then(GodotVal::as_vec3)
        .unwrap_or([0.0, 0.0, 0.0]);

    let mut sky_tex = String::new();
    if let Some(sky_ref) = props.get("sky") {
        let sky_doc_opt;
        let (sdoc, sprops) = match sky_ref {
            GodotVal::SubId(sid) => {
                if let Some(sr) = env_doc.sub_resources.get(sid) {
                    (Some(env_doc), Some(&sr.props))
                } else {
                    (None, None)
                }
            }
            GodotVal::ExtId(eid) => {
                if let Some((_, p)) = env_doc.ext_resources.get(eid) {
                    if let Ok((_, d)) = vfs.load_doc(p) {
                        sky_doc_opt = d;
                        (Some(&sky_doc_opt), Some(&sky_doc_opt.root_props))
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                }
            }
            _ => (None, None),
        };
        if let (Some(sd), Some(sp)) = (sdoc, sprops) {
            if let Some(mat_val) = sp.get("sky_material") {
                let mat_doc_opt;
                let (md, mrtype, mp) = match mat_val {
                    GodotVal::SubId(mid) => match sd.sub_resources.get(mid) {
                        Some(m) => (sd, m.rtype.as_str(), &m.props),
                        None => (sd, "", &sd.root_props),
                    },
                    GodotVal::ExtId(eid) => {
                        if let Some((_, p)) = sd.ext_resources.get(eid) {
                            if let Ok((_, d)) = vfs.load_doc(p) {
                                mat_doc_opt = d;
                                (&mat_doc_opt, mat_doc_opt.rtype.as_str(), &mat_doc_opt.root_props)
                            } else {
                                (sd, "", &sd.root_props)
                            }
                        } else {
                            (sd, "", &sd.root_props)
                        }
                    }
                    _ => (sd, "", &sd.root_props),
                };
                if mrtype == "ShaderMaterial" {
                    if let Some(GodotVal::ExtId(sh_id)) = mp.get("shader") {
                        if let Some((_, sh_path)) = md.ext_resources.get(sh_id) {
                            if sh_path.to_ascii_lowercase().ends_with("mp_shader_sky.gdshader") {
                                sky_tex = "@source_mp_sky".to_string();
                            }
                        }
                    }
                } else if mrtype == "PanoramaSkyMaterial" {
                    if let Some(GodotVal::ExtId(tid)) = mp.get("panorama") {
                        if let Some((_, tpath)) = md.ext_resources.get(tid) {
                            sky_tex = tex_planner.runtime_texture_name(tpath);
                        }
                    }
                }
            }
        }
    }

    Some(LayoutEnvironment {
        path,
        enabled: bprop("adjustment_enabled", false),
        brightness: fprop("adjustment_brightness", 1.0),
        contrast: fprop("adjustment_contrast", 1.0),
        saturation: fprop("adjustment_saturation", 1.0),
        background_mode: iprop("background_mode", 0),
        sky_texture: sky_tex,
        sky_energy: fprop("background_energy_multiplier", 1.0),
        sky_rotation: sky_rot,
        background: bg,
        ambient_color: amb,
        ambient_energy: fprop("ambient_light_energy", 0.0),
        exposure: fprop("tonemap_exposure", 1.0),
        tonemap_mode: iprop("tonemap_mode", 3),
        fog_enabled: bprop("fog_enabled", false),
        fog_density: fprop("fog_density", 0.01),
        fog_energy: fprop("fog_light_energy", 1.0),
        fog_height: fprop("fog_height", 0.0),
        fog_height_density: fprop("fog_height_density", 0.0),
        fog_color: fog_c,
    })
}

fn extract_particles_json(
    node: &ExpandedNode,
    vfs: &BuckshotVfs,
    tex_planner: &TexturePlanner,
) -> Option<String> {
    if node.rtype != "GPUParticles3D" {
        return None;
    }
    let mut amount = 8i64;
    let mut lifetime = 1.0f32;
    let mut one_shot = false;
    let mut local_coords = false;
    let mut emitting = true;
    let mut explosiveness = 0.0f32;
    let mut randomness = 0.0f32;
    let mut proc_mat_ref: Option<(&GodotDoc, GodotVal)> = None;
    let mut draw_pass_ref: Option<(&GodotDoc, GodotVal)> = None;

    for layer in &node.layers {
        for (k, v) in &layer.props {
            match k.as_str() {
                "amount" => amount = v.as_i64().unwrap_or(amount),
                "lifetime" => lifetime = v.as_f32().unwrap_or(lifetime),
                "one_shot" => one_shot = v.as_bool().unwrap_or(one_shot),
                "local_coords" => local_coords = v.as_bool().unwrap_or(local_coords),
                "emitting" => emitting = v.as_bool().unwrap_or(emitting),
                "explosiveness" => explosiveness = v.as_f32().unwrap_or(explosiveness),
                "randomness" => randomness = v.as_f32().unwrap_or(randomness),
                "process_material" => proc_mat_ref = Some((&layer.doc, v.clone())),
                "draw_pass_1" => draw_pass_ref = Some((&layer.doc, v.clone())),
                _ => {}
            }
        }
    }

    let (pdoc, pval) = proc_mat_ref?;
    let p_ext_doc;
    let (p_owner_doc, p_props, p_rtype) = match &pval {
        GodotVal::SubId(sid) => {
            let s = pdoc.sub_resources.get(sid)?;
            (pdoc, &s.props, s.rtype.as_str())
        }
        GodotVal::ExtId(eid) => {
            let (_, rp) = pdoc.ext_resources.get(eid)?;
            let (_, d) = vfs.load_doc(rp).ok()?;
            p_ext_doc = d;
            (&p_ext_doc, &p_ext_doc.root_props, p_ext_doc.rtype.as_str())
        }
        _ => return None,
    };
    if p_rtype != "ParticleProcessMaterial" {
        return None;
    }

    let pf = |k: &str, d: f32| p_props.get(k).and_then(GodotVal::as_f32).unwrap_or(d);
    let pi = |k: &str, d: i64| p_props.get(k).and_then(GodotVal::as_i64).unwrap_or(d);
    let pb = |k: &str, d: bool| p_props.get(k).and_then(GodotVal::as_bool).unwrap_or(d);

    let mut scale_curve_vec = Vec::new();
    if let Some(GodotVal::SubId(ct_id)) = p_props.get("scale_curve") {
        if let Some(ct_sub) = p_owner_doc.sub_resources.get(ct_id) {
            if let Some(GodotVal::SubId(cid)) = ct_sub.props.get("curve") {
                if let Some(c_sub) = p_owner_doc.sub_resources.get(cid) {
                    scale_curve_vec = evaluate_godot_curve(c_sub);
                }
            }
        }
    }

    let mut texture = String::new();
    let mut albedo = [1.0f32, 1.0, 1.0, 1.0];
    let mut shading_mode = 1i64;
    let mut quad_size = [1.0f32, 1.0];
    if let Some((ddoc, dval)) = draw_pass_ref {
        if let GodotVal::SubId(msid) = dval {
            if let Some(mesh_sub) = ddoc.sub_resources.get(&msid) {
                if mesh_sub.rtype == "QuadMesh" {
                    quad_size = mesh_sub
                        .props
                        .get("size")
                        .and_then(GodotVal::as_vec2)
                        .unwrap_or([1.0, 1.0]);
                } else if mesh_sub.rtype == "SphereMesh" {
                    let r = mesh_sub
                        .props
                        .get("radius")
                        .and_then(GodotVal::as_f32)
                        .unwrap_or(0.5);
                    let h = mesh_sub
                        .props
                        .get("height")
                        .and_then(GodotVal::as_f32)
                        .unwrap_or(1.0);
                    quad_size = [r * 2.0, h];
                }
                if let Some(mval) = mesh_sub.props.get("material") {
                    let m_ext_doc;
                    let (mdoc, mprops) = match mval {
                        GodotVal::SubId(mid) => (
                            ddoc,
                            ddoc.sub_resources.get(mid).map(|m| &m.props),
                        ),
                        GodotVal::ExtId(eid) => {
                            if let Some((_, p)) = ddoc.ext_resources.get(eid) {
                                if let Ok((_, d)) = vfs.load_doc(p) {
                                    m_ext_doc = d;
                                    (&m_ext_doc, Some(&m_ext_doc.root_props))
                                } else {
                                    (ddoc, None)
                                }
                            } else {
                                (ddoc, None)
                            }
                        }
                        _ => (ddoc, None),
                    };
                    if let Some(mp) = mprops {
                        albedo = mp.get("albedo_color").and_then(GodotVal::as_color).unwrap_or(albedo);
                        shading_mode = mp.get("shading_mode").and_then(GodotVal::as_i64).unwrap_or(1);
                        if let Some(GodotVal::ExtId(tid)) = mp.get("albedo_texture") {
                            if let Some((_, tp)) = mdoc.ext_resources.get(tid) {
                                texture = tex_planner.runtime_texture_name(tp);
                            }
                        }
                    }
                }
            }
        }
    }

    let payload = serde_json::json!({
        "albedo": albedo,
        "amount": amount,
        "color": p_props.get("color").and_then(GodotVal::as_color).unwrap_or([1.0, 1.0, 1.0, 1.0]),
        "direction": p_props.get("direction").and_then(GodotVal::as_vec3).unwrap_or([1.0, 0.0, 0.0]),
        "emission_box_extents": p_props.get("emission_box_extents").and_then(GodotVal::as_vec3).unwrap_or([1.0, 1.0, 1.0]),
        "emission_shape": pi("emission_shape", 0),
        "emission_sphere_radius": pf("emission_sphere_radius", 1.0),
        "emitting": emitting,
        "explosiveness": explosiveness,
        "flatness": pf("flatness", 0.0),
        "gravity": p_props.get("gravity").and_then(GodotVal::as_vec3).unwrap_or([0.0, -9.8, 0.0]),
        "initial_velocity_max": pf("initial_velocity_max", 0.0),
        "initial_velocity_min": pf("initial_velocity_min", 0.0),
        "lifetime": lifetime,
        "local_coords": local_coords,
        "one_shot": one_shot,
        "quad_size": quad_size,
        "randomness": randomness,
        "scale_curve": scale_curve_vec,
        "scale_max": pf("scale_max", 1.0),
        "scale_min": pf("scale_min", 1.0),
        "shading_mode": shading_mode,
        "spread": pf("spread", 45.0),
        "texture": texture,
        "turbulence_enabled": pb("turbulence_enabled", false),
        "turbulence_noise_strength": pf("turbulence_noise_strength", 1.0),
    });
    Some(serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string()))
}

struct MaterialRegistry {
    by_id: BTreeMap<String, LayoutMaterial>,
    resources: Vec<LayoutResource>,
    seen_res: HashSet<String>,
    extra_envs: Vec<LayoutEnvironment>,
    extra_env_nodes: Vec<LayoutNode>,
    seen_env_keys: HashMap<String, String>,
}

impl MaterialRegistry {
    fn new() -> Self {
        Self {
            by_id: BTreeMap::new(),
            resources: Vec::new(),
            seen_res: HashSet::new(),
            extra_envs: Vec::new(),
            extra_env_nodes: Vec::new(),
            seen_env_keys: HashMap::new(),
        }
    }

    fn register_material_props(
        &mut self,
        key: &str,
        doc: &GodotDoc,
        props: &BTreeMap<String, GodotVal>,
        tex_planner: &TexturePlanner,
    ) -> String {
        if !self.by_id.contains_key(key) {
            let color_of = |name: &str, def: [f32; 4]| {
                props.get(name).and_then(GodotVal::as_color).unwrap_or(def)
            };
            let f_of = |name: &str, def: f32| {
                props.get(name).and_then(GodotVal::as_f32).unwrap_or(def)
            };
            let i_of = |name: &str, def: i32| {
                props
                    .get(name)
                    .and_then(GodotVal::as_i64)
                    .map(|v| v as i32)
                    .unwrap_or(def)
            };
            let b_of = |name: &str, def: bool| {
                props.get(name).and_then(GodotVal::as_bool).unwrap_or(def)
            };
            let mut texture = String::new();
            if let Some(GodotVal::ExtId(tid)) = props.get("albedo_texture") {
                if let Some((_, tp)) = doc.ext_resources.get(tid) {
                    texture = tex_planner.runtime_texture_name(tp);
                }
            }
            self.by_id.insert(
                key.to_string(),
                LayoutMaterial {
                    id: key.to_string(),
                    texture,
                    albedo: color_of("albedo_color", [1.0, 1.0, 1.0, 1.0]),
                    emission: color_of("emission", [0.0, 0.0, 0.0, 1.0]),
                    emission_enabled: b_of("emission_enabled", false),
                    energy: f_of("emission_energy_multiplier", 1.0),
                    metallic: f_of("metallic", 0.0),
                    roughness: f_of("roughness", 1.0),
                    transparency: i_of("transparency", 0),
                    depth_draw_mode: i_of("depth_draw_mode", 0),
                },
            );
        }
        key.to_string()
    }

    fn resolve_material_key(
        &mut self,
        doc: &GodotDoc,
        vfs: &BuckshotVfs,
        tex_planner: &TexturePlanner,
        val: &GodotVal,
    ) -> Option<String> {
        match val {
            GodotVal::SubId(sid) => {
                let sub = doc.sub_resources.get(sid)?;
                if sub.rtype == "StandardMaterial3D" || sub.rtype == "ShaderMaterial" {
                    Some(self.register_material_props(sid, doc, &sub.props, tex_planner))
                } else {
                    None
                }
            }
            GodotVal::ExtId(eid) => {
                let (et, ep) = doc.ext_resources.get(eid)?;
                if !et.contains("Material") && !ep.ends_with(".tres") && !ep.ends_with(".res") {
                    return None;
                }
                let norm = normalize_res_rel(ep);
                let (_, mdoc) = vfs.load_doc(&norm).ok()?;
                if mdoc.rtype == "StandardMaterial3D" || mdoc.rtype == "ShaderMaterial" {
                    Some(self.register_material_props(&norm, &mdoc, &mdoc.root_props, tex_planner))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn register_custom_resource(
        &mut self,
        doc: &GodotDoc,
        sub_id: &str,
        script_path: &str,
        owner_path: &str,
        manager_path: &str,
        vfs: &BuckshotVfs,
        tex_planner: &TexturePlanner,
    ) -> String {
        let uid = format!("{manager_path}::{sub_id}");
        if !self.seen_res.insert(uid.clone()) {
            return uid;
        }
        let mut props_out = Vec::new();
        if let Some(sub) = doc.sub_resources.get(sub_id) {
            for (k, v) in &sub.props {
                if k == "script" {
                    continue;
                }
                if let Some(b) = self.convert_binding_val(
                    k,
                    v,
                    doc,
                    owner_path,
                    manager_path,
                    vfs,
                    tex_planner,
                ) {
                    props_out.push(b);
                }
            }
        }
        self.resources.push(LayoutResource {
            id: uid.clone(),
            script_path: script_path.to_string(),
            props: props_out,
        });
        uid
    }

    fn convert_binding_val(
        &mut self,
        field: &str,
        val: &GodotVal,
        doc: &GodotDoc,
        owner_path: &str,
        manager_path: &str,
        vfs: &BuckshotVfs,
        tex_planner: &TexturePlanner,
    ) -> Option<LayoutBinding> {
        let mut b = LayoutBinding::new(field, "");
        match val {
            GodotVal::Nil => return None,
            GodotVal::Bool(v) => {
                b.kind = "bool".into();
                b.bool_value = *v;
                Some(b)
            }
            GodotVal::Int(v) => {
                b.kind = "int".into();
                b.int_value = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                Some(b)
            }
            GodotVal::Float(v) => {
                b.kind = "float".into();
                b.float_value = *v as f32;
                Some(b)
            }
            GodotVal::Str(s) => {
                b.kind = "string".into();
                b.string_values.push(s.clone());
                Some(b)
            }
            GodotVal::Vec2(v) => {
                b.kind = "vec2".into();
                b.vec3_value = [v[0], v[1], 0.0];
                Some(b)
            }
            GodotVal::Vec3(v) => {
                b.kind = "vec3".into();
                b.vec3_value = *v;
                Some(b)
            }
            GodotVal::Color(c) => {
                b.kind = "raw".into();
                b.string_values
                    .push(format!("Color({},{},{},{})", c[0], c[1], c[2], c[3]));
                Some(b)
            }
            GodotVal::NodePath { .. } => {
                let np = val.as_node_path_full().unwrap_or_default();
                b.kind = "node".into();
                b.string_values
                    .push(format_binding_node_path(manager_path, owner_path, &np));
                Some(b)
            }
            GodotVal::ExtId(eid) => {
                let (et, ep) = doc.ext_resources.get(eid)?;
                let norm = normalize_res_rel(ep);
                if et.starts_with("AudioStream") {
                    b.kind = "audio".into();
                    b.string_values.push(norm);
                    Some(b)
                } else if et.contains("Texture") {
                    b.kind = "texture".into();
                    b.string_values.push(tex_planner.runtime_texture_name(&norm));
                    Some(b)
                } else if et == "PackedScene" {
                    b.kind = "packed_scene".into();
                    b.string_values.push(norm);
                    Some(b)
                } else if et.contains("Environment") {
                    if let Some(env) = extract_environment_record(doc, vfs, tex_planner, val, String::new()) {
                        let key = format!("ext:{norm}");
                        let env_path = if let Some(existing) = self.seen_env_keys.get(&key) {
                            existing.clone()
                        } else {
                            let ep_node = format!("__environment_resources/{}", self.extra_envs.len());
                            self.seen_env_keys.insert(key, ep_node.clone());
                            let mut er = env;
                            er.path = ep_node.clone();
                            self.extra_env_nodes.push(LayoutNode {
                                path: ep_node.clone(),
                                ntype: "Resource".into(),
                                visible: true,
                            });
                            self.extra_envs.push(er);
                            ep_node
                        };
                        b.kind = "node".into();
                        b.string_values.push(env_path);
                        return Some(b);
                    }
                    b.kind = "raw".into();
                    b.string_values.push(norm);
                    Some(b)
                } else if let Some(mk) = self.resolve_material_key(doc, vfs, tex_planner, val) {
                    b.kind = "material".into();
                    b.string_values.push(mk);
                    Some(b)
                } else {
                    b.kind = "raw".into();
                    b.string_values.push(norm);
                    Some(b)
                }
            }
            GodotVal::SubId(sid) => {
                if let Some(sub) = doc.sub_resources.get(sid) {
                    if sub.rtype == "StandardMaterial3D" || sub.rtype == "ShaderMaterial" {
                        let mk = self.register_material_props(sid, doc, &sub.props, tex_planner);
                        b.kind = "material".into();
                        b.string_values.push(mk);
                        return Some(b);
                    }
                    if sub.rtype == "Environment" {
                        let key = format!("sub:{manager_path}::{sid}");
                        let env_path = if let Some(existing) = self.seen_env_keys.get(&key) {
                            existing.clone()
                        } else if let Some(mut env) =
                            extract_environment_record(doc, vfs, tex_planner, val, String::new())
                        {
                            let ep_node = format!("__environment_resources/{}", self.extra_envs.len());
                            self.seen_env_keys.insert(key, ep_node.clone());
                            env.path = ep_node.clone();
                            self.extra_env_nodes.push(LayoutNode {
                                path: ep_node.clone(),
                                ntype: "Resource".into(),
                                visible: true,
                            });
                            self.extra_envs.push(env);
                            ep_node
                        } else {
                            return None;
                        };
                        b.kind = "node".into();
                        b.string_values.push(env_path);
                        return Some(b);
                    }
                    if let Some(GodotVal::ExtId(sc_id)) = sub.props.get("script") {
                        if let Some((_, sc_path)) = doc.ext_resources.get(sc_id) {
                            let srel = normalize_res_rel(sc_path);
                            if srel.starts_with("scripts/") || srel.starts_with("multiplayer/scripts/") {
                                let rid = self.register_custom_resource(
                                    doc,
                                    sid,
                                    &srel,
                                    owner_path,
                                    manager_path,
                                    vfs,
                                    tex_planner,
                                );
                                b.kind = "res".into();
                                b.string_values.push(rid);
                                return Some(b);
                            }
                        }
                    }
                }
                b.kind = "raw".into();
                b.string_values.push(sid.clone());
                Some(b)
            }
            GodotVal::Array { elem_type, items } => {
                if items.is_empty() {
                    return None;
                }
                // Detect element category
                let is_node_arr = items
                    .iter()
                    .all(|it| matches!(it, GodotVal::Nil | GodotVal::NodePath { .. }));
                if is_node_arr
                    && items
                        .iter()
                        .any(|it| matches!(it, GodotVal::NodePath { .. }))
                {
                    b.kind = "node_array".into();
                    for it in items {
                        if let Some(np) = it.as_node_path_full() {
                            b.string_values
                                .push(format_binding_node_path(manager_path, owner_path, &np));
                        } else {
                            b.string_values.push(String::new());
                        }
                    }
                    return Some(b);
                }
                if items.iter().all(|it| matches!(it, GodotVal::Bool(_))) {
                    b.kind = "bool_array".into();
                    b.int_values = items
                        .iter()
                        .map(|it| if it.as_bool().unwrap_or(false) { 1 } else { 0 })
                        .collect();
                    return Some(b);
                }
                if items
                    .iter()
                    .all(|it| matches!(it, GodotVal::Int(_) | GodotVal::Float(_)))
                {
                    b.kind = "float_array".into();
                    b.float_values = items.iter().filter_map(GodotVal::as_f32).collect();
                    return Some(b);
                }
                if items.iter().all(|it| matches!(it, GodotVal::Str(_))) {
                    b.kind = "str_array".into();
                    b.string_values = items
                        .iter()
                        .filter_map(|it| it.as_str().map(ToString::to_string))
                        .collect();
                    return Some(b);
                }
                if items.iter().all(|it| matches!(it, GodotVal::Vec3(_))) {
                    b.kind = "vec3_array".into();
                    for it in items {
                        if let Some(v) = it.as_vec3() {
                            b.float_values.extend_from_slice(&v);
                        }
                    }
                    return Some(b);
                }
                // Resource/ExtId arrays (AudioStream / Texture2D / custom Resource)
                let all_ext_or_nil = items
                    .iter()
                    .all(|it| matches!(it, GodotVal::Nil | GodotVal::ExtId(_)));
                if all_ext_or_nil && items.iter().any(|it| matches!(it, GodotVal::ExtId(_))) {
                    let mut is_audio = elem_type.as_deref() == Some("AudioStream");
                    let mut is_tex = elem_type
                        .as_deref()
                        .is_some_and(|t| t.contains("Texture2D"));
                    if !is_audio && !is_tex {
                        for it in items {
                            if let GodotVal::ExtId(eid) = it {
                                if let Some((et, _)) = doc.ext_resources.get(eid) {
                                    if et.starts_with("AudioStream") {
                                        is_audio = true;
                                        break;
                                    } else if et.contains("Texture") {
                                        is_tex = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if is_audio {
                        b.kind = "audio_array".into();
                        for it in items {
                            match it {
                                GodotVal::ExtId(eid) => {
                                    let p = doc
                                        .ext_resources
                                        .get(eid)
                                        .map(|(_, ep)| normalize_res_rel(ep))
                                        .unwrap_or_default();
                                    b.string_values.push(p);
                                }
                                _ => b.string_values.push(String::new()),
                            }
                        }
                        return Some(b);
                    }
                    if is_tex {
                        b.kind = "texture_array".into();
                        for it in items {
                            match it {
                                GodotVal::ExtId(eid) => {
                                    let p = doc
                                        .ext_resources
                                        .get(eid)
                                        .map(|(_, ep)| tex_planner.runtime_texture_name(ep))
                                        .unwrap_or_default();
                                    b.string_values.push(p);
                                }
                                _ => b.string_values.push(String::new()),
                            }
                        }
                        return Some(b);
                    }
                }
                // Check SubId script resource array
                let mut res_ids = Vec::new();
                for it in items {
                    if let GodotVal::SubId(sid) = it {
                        if let Some(sub) = doc.sub_resources.get(sid) {
                            if let Some(GodotVal::ExtId(sc_id)) = sub.props.get("script") {
                                if let Some((_, sp)) = doc.ext_resources.get(sc_id) {
                                    let srel = normalize_res_rel(sp);
                                    if srel.starts_with("scripts/")
                                        || srel.starts_with("multiplayer/scripts/")
                                    {
                                        let rid = self.register_custom_resource(
                                            doc,
                                            sid,
                                            &srel,
                                            owner_path,
                                            manager_path,
                                            vfs,
                                            tex_planner,
                                        );
                                        res_ids.push(rid);
                                    }
                                }
                            }
                        }
                    }
                }
                if !res_ids.is_empty() {
                    b.kind = "res_array".into();
                    b.string_values = res_ids;
                    return Some(b);
                }
                None
            }
            GodotVal::Vec3Array(vs) => {
                b.kind = "vec3_array".into();
                for v in vs {
                    b.float_values.extend_from_slice(v);
                }
                Some(b)
            }
            GodotVal::F32Array(fs) => {
                b.kind = "float_array".into();
                b.float_values = fs.clone();
                Some(b)
            }
            GodotVal::I32Array(is) => {
                b.kind = "float_array".into();
                b.float_values = is.iter().map(|&x| x as f32).collect();
                Some(b)
            }
            _ => None,
        }
    }
}

struct FontShaperCache {
    fonts_by_path: BTreeMap<String, Font>,
    variation_cache: HashMap<String, String>,
    theme_cache: HashMap<(String, String), (String, Option<i32>)>,
    fallback_order: Vec<String>,
    /// Keyed by `(font_path_lower, font_size_px, text)` -> `(w, h)`
    measure_cache: HashMap<(String, i32, String), [f32; 2]>,
}

impl FontShaperCache {
    fn open(vfs: &BuckshotVfs) -> Self {
        let mut fonts_by_path = BTreeMap::new();
        for e in &vfs.entries {
            let low = e.path.to_ascii_lowercase();
            if low.ends_with(".fontdata") && !low.contains(".godot/editor/") {
                if vfs.layout == BuckshotSourceLayout::ExtractedProject
                    && !vfs.import_map.contains_key(&e.path)
                {
                    continue;
                }
                let orig = vfs
                    .import_map
                    .get(&e.path)
                    .map(|p| normalize_res_rel(p))
                    .unwrap_or_else(|| strip_godot_imported_name(&e.path));
                if let Ok(raw) = vfs.source.read_file(&e.path) {
                    if let Ok(ttf) = extract_ttf_from_godot_fontdata(&raw) {
                        if let Ok(font) = Font::from_bytes(ttf.as_slice(), FontSettings::default()) {
                            fonts_by_path.entry(orig).or_insert(font);
                        }
                    }
                }
            } else if low.starts_with("fonts/") && (low.ends_with(".ttf") || low.ends_with(".otf")) {
                if let Ok(raw) = vfs.source.read_file(&e.path) {
                    if let Ok(font) = Font::from_bytes(raw.as_slice(), FontSettings::default()) {
                        fonts_by_path.entry(normalize_res_rel(&e.path)).or_insert(font);
                    }
                }
            }
        }
        let fallback_order = vec![
            "fonts/Fake Receipt Cyr Ver2_2.ttf".into(),
            "fonts/DOTMATRI Ver2_2.ttf".into(),
            "fonts/unifont.otf".into(),
            "fonts/fonts language/RobotoSlab-Medium_cyrillic.ttf".into(),
            "fonts/fonts language/NanumGothic-Regular.ttf".into(),
            "fonts/fonts language/NotoSansKR-Regular.ttf".into(),
            "fonts/fonts language/GothicA1-Medium.ttf".into(),
        ];
        Self {
            fonts_by_path,
            variation_cache: HashMap::new(),
            theme_cache: HashMap::new(),
            fallback_order,
            measure_cache: HashMap::new(),
        }
    }

    fn resolve_font_path(&mut self, vfs: &BuckshotVfs, rel: &str) -> String {
        let norm = normalize_res_rel(rel);
        if norm.is_empty() {
            return String::new();
        }
        let low = norm.to_ascii_lowercase();
        if low.ends_with(".ttf") || low.ends_with(".otf") {
            return norm;
        }
        resolve_font_variation_to_ttf(vfs, &norm, &mut self.variation_cache)
    }

    fn resolve_theme(&mut self, vfs: &BuckshotVfs, theme_rel: &str, ntype: &str) -> (String, Option<i32>) {
        let norm = normalize_res_rel(theme_rel);
        let key = (norm.to_ascii_lowercase(), ntype.to_string());
        if let Some(hit) = self.theme_cache.get(&key) {
            return hit.clone();
        }
        let mut tmp_theme = HashMap::new();
        let (frel, fsz) =
            resolve_theme_font_defaults(vfs, &norm, ntype, &mut self.variation_cache, &mut tmp_theme);
        let resolved_font = match frel {
            Some(ref r) if !r.is_empty() => self.resolve_font_path(vfs, r),
            _ => String::new(),
        };
        let out = (resolved_font, fsz);
        self.theme_cache.insert(key, out.clone());
        out
    }

    fn find_font(&self, font_path: &str) -> Option<&Font> {
        if !font_path.is_empty() {
            if let Some((_, f)) = self
                .fonts_by_path
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(font_path))
            {
                return Some(f);
            }
        }
        for fb in &self.fallback_order {
            if let Some((_, f)) = self
                .fonts_by_path
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(fb))
            {
                return Some(f);
            }
        }
        self.fonts_by_path.values().next()
    }

    fn font_chain_for<'a>(&'a self, primary_path: &str) -> Vec<(&'a str, &'a Font)> {
        let mut chain: Vec<(&str, &Font)> = Vec::new();
        if let Some((pk, pf)) = self
            .fonts_by_path
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(primary_path))
        {
            chain.push((pk.as_str(), pf));
        }
        let low = primary_path.to_ascii_lowercase();
        let mut cand_names: Vec<&str> = Vec::new();
        if low.ends_with("fake receipt.otf") {
            cand_names.push("fonts/Fake Receipt Cyr Ver2_2.ttf");
        } else if low.ends_with("dotmatri.ttf") {
            cand_names.push("fonts/DOTMATRI Ver2_2.ttf");
        }
        cand_names.push("fonts/unifont.otf");
        cand_names.push("fonts/fonts language/RobotoSlab-Medium_cyrillic.ttf");
        cand_names.push("fonts/fonts language/NanumGothic-Regular.ttf");
        cand_names.push("fonts/fonts language/NotoSansKR-Regular.ttf");
        cand_names.push("fonts/fonts language/GothicA1-Medium.ttf");
        for cname in cand_names {
            if let Some((ck, cf)) = self
                .fonts_by_path
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(cname))
            {
                if !chain.iter().any(|(ek, _)| ek.eq_ignore_ascii_case(ck)) {
                    chain.push((ck.as_str(), cf));
                }
            }
        }
        chain
    }

    fn measure_text(&mut self, font_path: &str, font_size: i32, text: &str) -> [f32; 2] {
        if text.is_empty() || font_size <= 0 {
            return [0.0, 0.0];
        }
        let key = (
            font_path.to_ascii_lowercase(),
            font_size,
            text.to_string(),
        );
        if let Some(&cached) = self.measure_cache.get(&key) {
            return cached;
        }
        let size_px = font_size as f32;
        let line_h = {
            if let Some(f) = self.find_font(font_path) {
                if let Some(lm) = f.horizontal_line_metrics(size_px) {
                    (lm.ascent - lm.descent + lm.line_gap).max(size_px)
                } else {
                    size_px * 1.2
                }
            } else {
                size_px * 1.2
            }
        };
        let mut max_w = 0.0f32;
        let lines: Vec<&str> = text.split('\n').collect();
        let line_cnt = lines.len().max(1) as f32;
        for line in lines {
            let mut w = 0.0f32;
            for ch in line.chars() {
                let mut adv = size_px * 0.5;
                if let Some(pf) = self.find_font(font_path) {
                    if pf.lookup_glyph_index(ch) != 0 || ch == ' ' {
                        let (m, _) = pf.rasterize(ch, size_px);
                        adv = m.advance_width;
                    } else {
                        let chain = self.font_chain_for(font_path);
                        for (_, cf) in chain {
                            if cf.lookup_glyph_index(ch) != 0 {
                                let (m, _) = cf.rasterize(ch, size_px);
                                adv = m.advance_width;
                                break;
                            }
                        }
                    }
                }
                w += adv;
            }
            if w > max_w {
                max_w = w;
            }
        }
        let res = [max_w, line_cnt * line_h];
        self.measure_cache.insert(key, res);
        res
    }
}

fn is_ui_node_type(rtype: &str) -> bool {
    matches!(
        rtype,
        "Control"
            | "Label"
            | "TextureRect"
            | "ColorRect"
            | "Button"
            | "NinePatchRect"
            | "ScrollContainer"
            | "MarginContainer"
            | "HBoxContainer"
            | "VBoxContainer"
            | "Panel"
            | "ItemList"
            | "TabContainer"
            | "TextEdit"
    )
}

fn is_helper3d_type(rtype: &str) -> bool {
    matches!(
        rtype,
        "Node3D"
            | "Camera3D"
            | "Label3D"
            | "Skeleton3D"
            | "BoneAttachment3D"
            | "BoneProxy3D"
            | "OmniLight3D"
            | "SpotLight3D"
            | "DirectionalLight3D"
            | "GPUParticles3D"
            | "CPUParticles3D"
    )
}

fn decompose_bone_trs_to_transform3d(
    rest: [f32; 12],
    pos_opt: Option<[f32; 3]>,
    rot_opt: Option<[f32; 4]>,
    scale_opt: Option<[f32; 3]>,
) -> [f32; 12] {
    if pos_opt.is_none() && rot_opt.is_none() && scale_opt.is_none() {
        return rest;
    }
    let sx = (rest[0] * rest[0] + rest[3] * rest[3] + rest[6] * rest[6]).sqrt().max(1e-6);
    let sy = (rest[1] * rest[1] + rest[4] * rest[4] + rest[7] * rest[7]).sqrt().max(1e-6);
    let sz = (rest[2] * rest[2] + rest[5] * rest[5] + rest[8] * rest[8]).sqrt().max(1e-6);
    let scale = scale_opt.unwrap_or([sx, sy, sz]);
    let pos = pos_opt.unwrap_or([rest[9], rest[10], rest[11]]);
    let basis = if let Some(q) = rot_opt {
        quat_to_mat3(q)
    } else {
        [
            rest[0] / sx,
            rest[1] / sy,
            rest[2] / sz,
            rest[3] / sx,
            rest[4] / sy,
            rest[5] / sz,
            rest[6] / sx,
            rest[7] / sy,
            rest[8] / sz,
        ]
    };
    [
        basis[0] * scale[0],
        basis[1] * scale[1],
        basis[2] * scale[2],
        basis[3] * scale[0],
        basis[4] * scale[1],
        basis[5] * scale[2],
        basis[6] * scale[0],
        basis[7] * scale[1],
        basis[8] * scale[2],
        pos[0],
        pos[1],
        pos[2],
    ]
}

fn emitted_args_for_signal(sig: &str) -> u32 {
    match sig {
        "gui_input"
        | "item_selected"
        | "tab_selected"
        | "animation_finished"
        | "toggled"
        | "text_changed"
        | "text_submitted"
        | "value_changed" => 1,
        "request_completed" => 4,
        _ => 0,
    }
}

fn unique_instance_leaf(base: &str, used: &mut HashMap<String, usize>) -> String {
    let n = used.entry(base.to_string()).or_insert(0);
    let res = if *n == 0 {
        base.to_string()
    } else {
        format!("{base}_{}", *n + 1)
    };
    *n += 1;
    res
}

fn extract_scene_layout_and_skins(
    scene_rel: &str,
    expanded: &ExpandedScene,
    is_prefab: bool,
    vfs: &BuckshotVfs,
    tex_planner: &mut TexturePlanner,
    mesh_reg: &mut MeshAndSkinRegistry,
    shaper: &mut FontShaperCache,
    overrides: &BuckshotOverrides,
    audio_buses: &[LayoutAudioBus],
    audio_low_pass: &[LayoutAudioLowPass],
    project_settings: &[(String, SceneVal)],
    anim_mat_override_targets: &HashSet<String>,
) -> Result<(SceneLayout, Vec<String>)> {
    let viewport_is_960 = project_settings.iter().any(|(k, v)| {
        k == "display/window/size/viewport_width"
            && matches!(v, SceneVal::I32(960) | SceneVal::I64(960))
    });
    let scale_from_960 = normalize_res_rel(scene_rel).starts_with("multiplayer/")
        || (!vfs.exists_logical("multiplayer/scenes/mp_lobby.tscn") && viewport_is_960);
    let ui_factor = if scale_from_960 { 1280.0 / 960.0 } else { 1.0 };
    let root_as_self = !scene_rel.eq_ignore_ascii_case("scenes/menu.tscn");
    let res_scene_uri = format!("res://{}", normalize_res_rel(scene_rel));

    #[allow(dead_code)]
    struct ParsedNodeInfo {
        name: String,
        rtype: String,
        parent: String,
        path: String,
        local_transform: [f32; 12],
        world_transform: [f32; 12],
        visible: bool,
        layers: u32,
        visibility_range_end: f32,
        fov: Option<f32>,
        near: Option<f32>,
        far: Option<f32>,
        cull_mask: Option<u32>,
        mesh_ref: Option<(Arc<GodotDoc>, String, GodotVal)>, // (doc, scene_rel, mesh_val)
        direct_mesh_files: Vec<String>,
        direct_texture: String,
        mat_override_ref: Option<(Arc<GodotDoc>, GodotVal)>,
        override_texture: String,
        override_blend_mode: i32,
        skeleton_np: Option<String>,
        skin_ref: Option<(Arc<GodotDoc>, GodotVal)>,
        bone_name: String,
        bones: Vec<(usize, String, i32, [f32; 12], [f32; 12])>, // (idx, name, parent, rest, pose)
        // Lighting
        light_color: [f32; 3],
        light_energy: f32,
        omni_range: f32,
        omni_attenuation: f32,
        light_cull_mask: u32,
        light_negative: bool,
        light_shadow: bool,
        // Speaker
        is_speaker: bool,
        stream_path: String,
        volume_db: f32,
        pitch_scale: f32,
        bus: String,
        autoplay: bool,
        looping: bool,
        max_polyphony: i32,
        // Collision / physics
        collision_layer: u32,
        collision_mask: u32,
        collision_disabled: bool,
        collision_shape: Option<(Arc<GodotDoc>, GodotVal)>,
        // Environment
        env_ref: Option<(Arc<GodotDoc>, GodotVal)>,
        // Particles
        particles_json: Option<String>,
        // UI & Label3D
        anchors: [f32; 4],
        offsets: [f32; 4],
        grow_h: i32,
        grow_v: i32,
        scale_2d: [f32; 2],
        pivot_2d: [f32; 2],
        rotation_2d: f32,
        modulate: [f32; 4],
        self_modulate: [f32; 4],
        color: [f32; 4],
        font_color: [f32; 4],
        font_size: i32,
        horizontal_alignment: i32,
        vertical_alignment: i32,
        z_index: i32,
        mouse_filter: i32,
        focus_mode: i32,
        disabled: bool,
        max_lines_visible: i32,
        visible_characters: i32,
        visible_ratio: f32,
        patch_margins: [f32; 4],
        patch_draw_center: bool,
        font_path: String,
        texture_path: String,
        text: String,
        pixel_size: f32,
        line_spacing: f32,
        shaded: bool,
        no_depth_test: bool,
        transparency: f32,
        autowrap_mode: i32,
        clip_text: bool,
        custom_min_size: [f32; 2],
    }

    let mut parsed_nodes: Vec<ParsedNodeInfo> = Vec::with_capacity(expanded.nodes.len());
    let mut node_idx_by_path: HashMap<String, usize> = HashMap::new();
    let mut child_orders_map: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for exp in &expanded.nodes {
        let mut pinfo = ParsedNodeInfo {
            name: exp.name.clone(),
            rtype: exp.rtype.clone(),
            parent: exp.parent.clone(),
            path: exp.full_path(),
            local_transform: identity_transform3d(),
            world_transform: identity_transform3d(),
            visible: true,
            layers: 1,
            visibility_range_end: 0.0,
            fov: None,
            near: None,
            far: None,
            cull_mask: None,
            mesh_ref: None,
            direct_mesh_files: exp.direct_mesh_files.clone(),
            direct_texture: exp.direct_texture.clone(),
            mat_override_ref: None,
            override_texture: exp.direct_texture.clone(),
            override_blend_mode: 0,
            skeleton_np: None,
            skin_ref: None,
            bone_name: String::new(),
            bones: Vec::new(),
            light_color: [1.0, 1.0, 1.0],
            light_energy: 1.0,
            omni_range: 5.0,
            omni_attenuation: 1.0,
            light_cull_mask: u32::MAX,
            light_negative: false,
            light_shadow: false,
            is_speaker: exp.rtype.starts_with("AudioStreamPlayer"),
            stream_path: String::new(),
            volume_db: 0.0,
            pitch_scale: 1.0,
            bus: String::new(),
            autoplay: false,
            looping: false,
            max_polyphony: 1,
            collision_layer: 1,
            collision_mask: 1,
            collision_disabled: false,
            collision_shape: None,
            env_ref: None,
            particles_json: extract_particles_json(exp, vfs, tex_planner),
            anchors: [0.0; 4],
            offsets: [0.0; 4],
            grow_h: 1,
            grow_v: 1,
            scale_2d: [1.0, 1.0],
            pivot_2d: [0.0, 0.0],
            rotation_2d: 0.0,
            modulate: [1.0; 4],
            self_modulate: [1.0; 4],
            color: [1.0; 4],
            font_color: [1.0; 4],
            font_size: if exp.rtype == "Label3D" { 32 } else { 16 },
            horizontal_alignment: if exp.rtype == "Label3D" { 1 } else { 0 },
            vertical_alignment: if exp.rtype == "Label3D" { 1 } else { 0 },
            z_index: 0,
            mouse_filter: 0,
            focus_mode: 2,
            disabled: false,
            max_lines_visible: -1,
            visible_characters: -1,
            visible_ratio: 1.0,
            patch_margins: [0.0; 4],
            patch_draw_center: true,
            font_path: String::new(),
            texture_path: String::new(),
            text: String::new(),
            pixel_size: 0.005,
            line_spacing: 0.0,
            shaded: false,
            no_depth_test: false,
            transparency: 0.0,
            autowrap_mode: 0,
            clip_text: false,
            custom_min_size: [0.0, 0.0],
        };

        let mut bone_parts: BTreeMap<
            usize,
            (String, i32, [f32; 12], Option<[f32; 3]>, Option<[f32; 4]>, Option<[f32; 3]>),
        > = BTreeMap::new();
        let mut theme_res_path = String::new();
        let mut explicit_font_size = false;

        for layer in &exp.layers {
            for (k, v) in &layer.props {
                match k.as_str() {
                    "transform" => {
                        if let Some(tr) = v.as_transform3d() {
                            pinfo.local_transform = tr;
                        }
                    }
                    "visible" => pinfo.visible = v.as_bool().unwrap_or(true),
                    "layers" => pinfo.layers = v.as_i64().unwrap_or(1) as u32,
                    "visibility_range_end" => {
                        pinfo.visibility_range_end = v.as_f32().unwrap_or(0.0);
                    }
                    "fov" => pinfo.fov = v.as_f32(),
                    "near" => pinfo.near = v.as_f32(),
                    "far" => pinfo.far = v.as_f32(),
                    "cull_mask" => pinfo.cull_mask = v.as_i64().map(|x| x as u32),
                    "mesh" => {
                        pinfo.mesh_ref = Some((layer.doc.clone(), layer.scene_rel.clone(), v.clone()));
                    }
                    "material_override" => {
                        pinfo.mat_override_ref = Some((layer.doc.clone(), v.clone()));
                        let (tex, bm) = resolve_material_override_info(&layer.doc, vfs, tex_planner, v);
                        if !tex.is_empty() {
                            pinfo.override_texture = tex;
                        }
                        pinfo.override_blend_mode = bm;
                    }
                    "skeleton" => {
                        pinfo.skeleton_np = v.as_node_path_full();
                    }
                    "skin" => {
                        pinfo.skin_ref = Some((layer.doc.clone(), v.clone()));
                    }
                    "bone_name" => {
                        pinfo.bone_name = v.as_str().unwrap_or("").to_string();
                    }
                    "light_color" => {
                        if let Some(c) = v.as_color() {
                            pinfo.light_color = [c[0], c[1], c[2]];
                        }
                    }
                    "light_energy" => pinfo.light_energy = v.as_f32().unwrap_or(1.0),
                    "omni_range" => pinfo.omni_range = v.as_f32().unwrap_or(5.0),
                    "omni_attenuation" => pinfo.omni_attenuation = v.as_f32().unwrap_or(1.0),
                    "light_cull_mask" => {
                        pinfo.light_cull_mask = v.as_i64().map(|x| x as u32).unwrap_or(u32::MAX);
                    }
                    "light_negative" => pinfo.light_negative = v.as_bool().unwrap_or(false),
                    "shadow_enabled" => pinfo.light_shadow = v.as_bool().unwrap_or(false),
                    "stream" => {
                        if let GodotVal::ExtId(eid) = v {
                            if let Some((_, sp)) = layer.doc.ext_resources.get(eid) {
                                pinfo.stream_path = normalize_res_rel(sp);
                            }
                        }
                    }
                    "volume_db" => pinfo.volume_db = v.as_f32().unwrap_or(0.0),
                    "pitch_scale" => pinfo.pitch_scale = v.as_f32().unwrap_or(1.0),
                    "bus" => pinfo.bus = v.as_str().unwrap_or("").to_string(),
                    "autoplay" => pinfo.autoplay = v.as_bool().unwrap_or(false),
                    "parameters/looping" => pinfo.looping = v.as_bool().unwrap_or(false),
                    "max_polyphony" => pinfo.max_polyphony = v.as_i64().unwrap_or(1) as i32,
                    "collision_layer" => {
                        pinfo.collision_layer = v.as_i64().unwrap_or(1) as u32;
                    }
                    "collision_mask" => {
                        pinfo.collision_mask = v.as_i64().unwrap_or(1) as u32;
                    }
                    "disabled" => {
                        pinfo.disabled = v.as_bool().unwrap_or(false);
                        pinfo.collision_disabled = pinfo.disabled;
                    }
                    "shape" => {
                        pinfo.collision_shape = Some((layer.doc.clone(), v.clone()));
                    }
                    "environment" => {
                        pinfo.env_ref = Some((layer.doc.clone(), v.clone()));
                    }
                    "anchor_left" => pinfo.anchors[0] = v.as_f32().unwrap_or(0.0),
                    "anchor_top" => pinfo.anchors[1] = v.as_f32().unwrap_or(0.0),
                    "anchor_right" => pinfo.anchors[2] = v.as_f32().unwrap_or(0.0),
                    "anchor_bottom" => pinfo.anchors[3] = v.as_f32().unwrap_or(0.0),
                    "offset_left" => pinfo.offsets[0] = v.as_f32().unwrap_or(0.0),
                    "offset_top" => pinfo.offsets[1] = v.as_f32().unwrap_or(0.0),
                    "offset_right" => pinfo.offsets[2] = v.as_f32().unwrap_or(0.0),
                    "offset_bottom" => pinfo.offsets[3] = v.as_f32().unwrap_or(0.0),
                    "grow_horizontal" => pinfo.grow_h = v.as_i64().unwrap_or(1) as i32,
                    "grow_vertical" => pinfo.grow_v = v.as_i64().unwrap_or(1) as i32,
                    "custom_minimum_size" => {
                        pinfo.custom_min_size = v.as_vec2().unwrap_or([0.0, 0.0]);
                    }
                    "scale" => {
                        if let Some(s) = v.as_vec2() {
                            pinfo.scale_2d = s;
                        }
                    }
                    "pivot_offset" => {
                        if let Some(pv) = v.as_vec2() {
                            pinfo.pivot_2d = pv;
                        }
                    }
                    "rotation" => pinfo.rotation_2d = v.as_f32().unwrap_or(0.0),
                    "modulate" => {
                        if let Some(c) = v.as_color() {
                            pinfo.modulate = c;
                        }
                    }
                    "self_modulate" => {
                        if let Some(c) = v.as_color() {
                            pinfo.self_modulate = c;
                        }
                    }
                    "color" => {
                        if let Some(c) = v.as_color() {
                            pinfo.color = c;
                        }
                    }
                    "theme_override_colors/font_color" => {
                        if let Some(c) = v.as_color() {
                            pinfo.font_color = c;
                        }
                    }
                    "theme_override_font_sizes/font_size" | "font_size" => {
                        pinfo.font_size = v.as_i64().unwrap_or(16) as i32;
                        explicit_font_size = true;
                    }
                    "theme_override_fonts/font" | "font" => {
                        if let GodotVal::ExtId(eid) = v {
                            if let Some((_, fp)) = layer.doc.ext_resources.get(eid) {
                                pinfo.font_path = shaper.resolve_font_path(vfs, fp);
                            }
                        } else if let GodotVal::SubId(sid) = v {
                            if let Some(sub) = layer.doc.sub_resources.get(sid) {
                                if let Some(GodotVal::ExtId(beid)) = sub.props.get("base_font") {
                                    if let Some((_, fp)) = layer.doc.ext_resources.get(beid) {
                                        pinfo.font_path = shaper.resolve_font_path(vfs, fp);
                                    }
                                }
                            }
                        }
                    }
                    "theme" => {
                        if let GodotVal::ExtId(eid) = v {
                            if let Some((_, tp)) = layer.doc.ext_resources.get(eid) {
                                theme_res_path = normalize_res_rel(tp);
                            }
                        }
                    }
                    "horizontal_alignment" => {
                        pinfo.horizontal_alignment = v.as_i64().unwrap_or(0) as i32;
                    }
                    "vertical_alignment" => {
                        pinfo.vertical_alignment = v.as_i64().unwrap_or(0) as i32;
                    }
                    "z_index" => pinfo.z_index = v.as_i64().unwrap_or(0) as i32,
                    "mouse_filter" => pinfo.mouse_filter = v.as_i64().unwrap_or(0) as i32,
                    "focus_mode" => pinfo.focus_mode = v.as_i64().unwrap_or(2) as i32,
                    "max_lines_visible" => {
                        pinfo.max_lines_visible = v.as_i64().unwrap_or(-1) as i32;
                    }
                    "visible_characters" => {
                        pinfo.visible_characters = v.as_i64().unwrap_or(-1) as i32;
                    }
                    "visible_ratio" => pinfo.visible_ratio = v.as_f32().unwrap_or(1.0),
                    "patch_margin_left" => {
                        pinfo.patch_margins[0] = v.as_f32().unwrap_or(0.0);
                    }
                    "patch_margin_top" => {
                        pinfo.patch_margins[1] = v.as_f32().unwrap_or(0.0);
                    }
                    "patch_margin_right" => {
                        pinfo.patch_margins[2] = v.as_f32().unwrap_or(0.0);
                    }
                    "patch_margin_bottom" => {
                        pinfo.patch_margins[3] = v.as_f32().unwrap_or(0.0);
                    }
                    "draw_center" => pinfo.patch_draw_center = v.as_bool().unwrap_or(true),
                    "text" => pinfo.text = v.as_str().unwrap_or("").to_string(),
                    "texture" => {
                        if let GodotVal::ExtId(eid) = v {
                            if let Some((_, tp)) = layer.doc.ext_resources.get(eid) {
                                pinfo.texture_path = normalize_res_rel(tp);
                            }
                        }
                    }
                    "pixel_size" => pinfo.pixel_size = v.as_f32().unwrap_or(0.005),
                    "line_spacing" => pinfo.line_spacing = v.as_f32().unwrap_or(0.0),
                    "shaded" => pinfo.shaded = v.as_bool().unwrap_or(false),
                    "no_depth_test" => pinfo.no_depth_test = v.as_bool().unwrap_or(false),
                    "transparency" => pinfo.transparency = v.as_f32().unwrap_or(0.0),
                    "autowrap_mode" => pinfo.autowrap_mode = v.as_i64().unwrap_or(0) as i32,
                    "clip_text" => pinfo.clip_text = v.as_bool().unwrap_or(false),
                    other => {
                        if let Some(rest) = other.strip_prefix("bones/") {
                            if let Some((idx_s, prop_s)) = rest.split_once('/') {
                                if let Ok(bi) = idx_s.parse::<usize>() {
                                    let entry = bone_parts.entry(bi).or_insert_with(|| {
                                        (
                                            String::new(),
                                            -1,
                                            identity_transform3d(),
                                            None,
                                            None,
                                            None,
                                        )
                                    });
                                    match prop_s {
                                        "name" => entry.0 = v.as_str().unwrap_or("").to_string(),
                                        "parent" => entry.1 = v.as_i64().unwrap_or(-1) as i32,
                                        "rest" => {
                                            if let Some(tr) = v.as_transform3d() {
                                                entry.2 = tr;
                                            }
                                        }
                                        "position" => entry.3 = v.as_vec3(),
                                        "rotation" => {
                                            if let GodotVal::Quat(q) = v {
                                                entry.4 = Some(*q);
                                            }
                                        }
                                        "scale" => entry.5 = v.as_vec3(),
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if !theme_res_path.is_empty() {
            let (tf, tfs) = shaper.resolve_theme(vfs, &theme_res_path, &pinfo.rtype);
            if pinfo.font_path.is_empty() && !tf.is_empty() {
                pinfo.font_path = tf;
            }
            if !explicit_font_size {
                if let Some(fsz) = tfs {
                    pinfo.font_size = fsz;
                }
            }
        }

        for (bi, (bname, bpar, rest, pos_o, rot_o, scl_o)) in bone_parts {
            if !bname.is_empty() {
                let pose = decompose_bone_trs_to_transform3d(rest, pos_o, rot_o, scl_o);
                pinfo.bones.push((bi, bname, bpar, rest, pose));
            }
        }

        // Track root-scene node child orders (`parent` non-empty)
        if !pinfo.parent.is_empty() {
            let norm_p = if pinfo.parent == "." {
                String::new()
            } else {
                pinfo.parent.clone()
            };
            child_orders_map
                .entry(norm_p)
                .or_default()
                .push(pinfo.name.clone());
        }

        let idx = parsed_nodes.len();
        if !pinfo.path.is_empty() {
            node_idx_by_path.insert(pinfo.path.clone(), idx);
        }
        parsed_nodes.push(pinfo);
    }

    // Add Skeleton3D `__bones` proxy nodes & populate world transforms
    let mut bone_proxy_nodes: Vec<ParsedNodeInfo> = Vec::new();
    for pn in &parsed_nodes {
        if pn.bones.is_empty() || pn.path.is_empty() {
            continue;
        }
        let bones_root = format!("{}/__bones", pn.path);
        bone_proxy_nodes.push(ParsedNodeInfo {
            name: "__bones".into(),
            rtype: "Node3D".into(),
            parent: pn.path.clone(),
            path: bones_root.clone(),
            local_transform: identity_transform3d(),
            world_transform: identity_transform3d(),
            visible: true,
            layers: 1,
            visibility_range_end: 0.0,
            fov: None,
            near: None,
            far: None,
            cull_mask: None,
            mesh_ref: None,
            direct_mesh_files: Vec::new(),
            direct_texture: String::new(),
            mat_override_ref: None,
            override_texture: String::new(),
            override_blend_mode: 0,
            skeleton_np: None,
            skin_ref: None,
            bone_name: String::new(),
            bones: Vec::new(),
            light_color: [1.0; 3],
            light_energy: 1.0,
            omni_range: 5.0,
            omni_attenuation: 1.0,
            light_cull_mask: u32::MAX,
            light_negative: false,
            light_shadow: false,
            is_speaker: false,
            stream_path: String::new(),
            volume_db: 0.0,
            pitch_scale: 1.0,
            bus: String::new(),
            autoplay: false,
            looping: false,
            max_polyphony: 1,
            collision_layer: 1,
            collision_mask: 1,
            collision_disabled: false,
            collision_shape: None,
            env_ref: None,
            particles_json: None,
            anchors: [0.0; 4],
            offsets: [0.0; 4],
            grow_h: 1,
            grow_v: 1,
            scale_2d: [1.0, 1.0],
            pivot_2d: [0.0, 0.0],
            rotation_2d: 0.0,
            modulate: [1.0; 4],
            self_modulate: [1.0; 4],
            color: [1.0; 4],
            font_color: [1.0; 4],
            font_size: 16,
            horizontal_alignment: 0,
            vertical_alignment: 0,
            z_index: 0,
            mouse_filter: 0,
            focus_mode: 2,
            disabled: false,
            max_lines_visible: -1,
            visible_characters: -1,
            visible_ratio: 1.0,
            patch_margins: [0.0; 4],
            patch_draw_center: true,
            font_path: String::new(),
            texture_path: String::new(),
            text: String::new(),
            pixel_size: 0.005,
            line_spacing: 0.0,
            shaded: false,
            no_depth_test: false,
            transparency: 0.0,
            autowrap_mode: 0,
            clip_text: false,
            custom_min_size: [0.0, 0.0],
        });
        let by_bi: HashMap<usize, &(usize, String, i32, [f32; 12], [f32; 12])> =
            pn.bones.iter().map(|b| (b.0, b)).collect();
        let mut bone_paths: HashMap<usize, String> = HashMap::new();
        fn compute_bone_path(
            bi: usize,
            bones_root: &str,
            by_bi: &HashMap<usize, &(usize, String, i32, [f32; 12], [f32; 12])>,
            cache: &mut HashMap<usize, String>,
            depth: usize,
        ) -> String {
            if let Some(p) = cache.get(&bi) {
                return p.clone();
            }
            if depth > 64 {
                return bones_root.to_string();
            }
            let Some(b) = by_bi.get(&bi) else {
                return bones_root.to_string();
            };
            let par = if b.2 >= 0 {
                compute_bone_path(b.2 as usize, bones_root, by_bi, cache, depth + 1)
            } else {
                bones_root.to_string()
            };
            let full = format!("{par}/{}", b.1);
            cache.insert(bi, full.clone());
            full
        }
        for &(bi, ref bname, bpar, rest, _) in &pn.bones {
            let bp = compute_bone_path(bi, &bones_root, &by_bi, &mut bone_paths, 0);
            let par = if bpar >= 0 {
                compute_bone_path(bpar as usize, &bones_root, &by_bi, &mut bone_paths, 0)
            } else {
                bones_root.clone()
            };
            bone_proxy_nodes.push(ParsedNodeInfo {
                name: bname.clone(),
                rtype: "BoneProxy3D".into(),
                parent: par,
                path: bp,
                local_transform: rest,
                world_transform: identity_transform3d(),
                visible: true,
                layers: 1,
                visibility_range_end: 0.0,
                fov: None,
                near: None,
                far: None,
                cull_mask: None,
                mesh_ref: None,
                direct_mesh_files: Vec::new(),
                direct_texture: String::new(),
                mat_override_ref: None,
                override_texture: String::new(),
                override_blend_mode: 0,
                skeleton_np: None,
                skin_ref: None,
                bone_name: String::new(),
                bones: Vec::new(),
                light_color: [1.0; 3],
                light_energy: 1.0,
                omni_range: 5.0,
                omni_attenuation: 1.0,
                light_cull_mask: u32::MAX,
                light_negative: false,
                light_shadow: false,
                is_speaker: false,
                stream_path: String::new(),
                volume_db: 0.0,
                pitch_scale: 1.0,
                bus: String::new(),
                autoplay: false,
                looping: false,
                max_polyphony: 1,
                collision_layer: 1,
                collision_mask: 1,
                collision_disabled: false,
                collision_shape: None,
                env_ref: None,
                particles_json: None,
                anchors: [0.0; 4],
                offsets: [0.0; 4],
                grow_h: 1,
                grow_v: 1,
                scale_2d: [1.0, 1.0],
                pivot_2d: [0.0, 0.0],
                rotation_2d: 0.0,
                modulate: [1.0; 4],
                self_modulate: [1.0; 4],
                color: [1.0; 4],
                font_color: [1.0; 4],
                font_size: 16,
                horizontal_alignment: 0,
                vertical_alignment: 0,
                z_index: 0,
                mouse_filter: 0,
                focus_mode: 2,
                disabled: false,
                max_lines_visible: -1,
                visible_characters: -1,
                visible_ratio: 1.0,
                patch_margins: [0.0; 4],
                patch_draw_center: true,
                font_path: String::new(),
                texture_path: String::new(),
                text: String::new(),
                pixel_size: 0.005,
                line_spacing: 0.0,
                shaded: false,
                no_depth_test: false,
                transparency: 0.0,
                autowrap_mode: 0,
                clip_text: false,
                custom_min_size: [0.0, 0.0],
            });
        }
    }
    for bpn in bone_proxy_nodes {
        let idx = parsed_nodes.len();
        node_idx_by_path.insert(bpn.path.clone(), idx);
        parsed_nodes.push(bpn);
    }

    // Compute world_transforms recursively
    let mut world_cache: Vec<Option<[f32; 12]>> = vec![None; parsed_nodes.len()];
    fn resolve_world(
        idx: usize,
        nodes: &[ParsedNodeInfo],
        by_path: &HashMap<String, usize>,
        cache: &mut [Option<[f32; 12]>],
        depth: usize,
    ) -> [f32; 12] {
        if let Some(w) = cache[idx] {
            return w;
        }
        if depth > 64 {
            return nodes[idx].local_transform;
        }
        let n = &nodes[idx];
        let w = if n.parent.is_empty() || n.parent == "." {
            n.local_transform
        } else if let Some(&pi) = by_path.get(&n.parent) {
            let pw = resolve_world(pi, nodes, by_path, cache, depth + 1);
            compose_transform3d(&pw, &n.local_transform)
        } else {
            n.local_transform
        };
        cache[idx] = Some(w);
        w
    }
    for i in 0..parsed_nodes.len() {
        let wt = resolve_world(i, &parsed_nodes, &node_idx_by_path, &mut world_cache, 0);
        parsed_nodes[i].world_transform = wt;
    }

    // Camera
    let mut camera = LayoutCamera::default();
    let cam_root = parsed_nodes
        .iter()
        .find(|n| n.parent == "." && n.rtype == "Camera3D" && n.name == "Camera");
    let home_node = parsed_nodes
        .iter()
        .find(|n| n.parent == "." && n.rtype == "Node3D" && n.name == "Node3D");
    if let Some(c) = cam_root {
        camera.fov_degrees = c.fov.unwrap_or(65.5);
        camera.near_clip = c.near.unwrap_or(0.1);
        camera.far_clip = c.far.unwrap_or(256.0);
        camera.cull_mask = c.cull_mask.unwrap_or(u32::MAX);
    }
    if let Some(h) = home_node {
        camera.transform = h.world_transform;
    } else if let Some(c) = cam_root {
        camera.transform = c.world_transform;
    }

    // Camera sockets & manager config + Shakers + MusicTrack
    let mut shakers = LayoutShakerSettings::default();
    let mut socket_res: HashMap<String, LayoutCameraSocket> = HashMap::new();
    for (sid, sub) in &expanded.root_doc.sub_resources {
        if let Some(GodotVal::ExtId(scid)) = sub.props.get("script") {
            if let Some((_, sp)) = expanded.root_doc.ext_resources.get(scid) {
                let srel = normalize_res_rel(sp);
                if srel.eq_ignore_ascii_case("scripts/CameraSocket.gd") {
                    if let (Some(name), Some(pos), Some(rot), Some(fov)) = (
                        sub.props.get("socketName").and_then(GodotVal::as_str),
                        sub.props.get("pos").and_then(GodotVal::as_vec3),
                        sub.props.get("rot").and_then(GodotVal::as_vec3),
                        sub.props.get("fov").and_then(GodotVal::as_f32),
                    ) {
                        socket_res.insert(
                            sid.clone(),
                            LayoutCameraSocket {
                                socket_name: name.to_string(),
                                pos,
                                rot_degrees: rot,
                                fov_degrees: fov,
                            },
                        );
                    }
                }
            }
        }
    }

    let mut cam_mgr_node: Option<&GodotNodeSection> = None;
    for sec in &expanded.root_doc.nodes {
        let mut is_cam_mgr = false;
        for (k, v) in &sec.props {
            if k == "script" {
                if let GodotVal::ExtId(eid) = v {
                    if let Some((_, sp)) = expanded.root_doc.ext_resources.get(eid) {
                        if normalize_res_rel(sp).eq_ignore_ascii_case("scripts/CameraManager.gd") {
                            is_cam_mgr = true;
                        }
                    }
                }
            }
        }
        if is_cam_mgr {
            if sec.name == "camera manager" {
                cam_mgr_node = Some(sec);
                break;
            }
            if cam_mgr_node.is_none() {
                cam_mgr_node = Some(sec);
            }
        }
        if sec.name == "camera shaker" {
            for (k, v) in &sec.props {
                if k == "intensity" {
                    shakers.camera_intensity = v.as_f32().unwrap_or(shakers.camera_intensity);
                } else if k == "duration" {
                    shakers.camera_duration = v.as_f32().unwrap_or(shakers.camera_duration);
                }
            }
        } else if sec.name == "text shaker" {
            for (k, v) in &sec.props {
                if k == "delay" {
                    shakers.text_delay = v.as_f32().unwrap_or(shakers.text_delay);
                } else if k == "offset1" {
                    shakers.text_offset1 = v.as_f32().unwrap_or(shakers.text_offset1);
                } else if k == "offset2" {
                    shakers.text_offset2 = v.as_f32().unwrap_or(shakers.text_offset2);
                }
            }
        } else if sec.name == "obj shaker branch" {
            for (k, v) in &sec.props {
                if k == "delay" {
                    shakers.shotgun_delay = v.as_f32().unwrap_or(shakers.shotgun_delay);
                } else if k == "offset_1" {
                    shakers.shotgun_offset1 = v.as_f32().unwrap_or(shakers.shotgun_offset1);
                } else if k == "offset_2" {
                    shakers.shotgun_offset2 = v.as_f32().unwrap_or(shakers.shotgun_offset2);
                }
            }
        }
    }

    let mut camera_sockets = Vec::new();
    let mut seen_sock = HashSet::new();
    if let Some(cm) = cam_mgr_node {
        for (k, v) in &cm.props {
            if k == "dur" {
                camera.lerp_duration = v.as_f32().unwrap_or(0.7);
            } else if k == "isPlayingSound" {
                camera.pan_sound_enabled = v.as_bool().unwrap_or(false);
            } else if k == "socketArray" {
                if let GodotVal::Array { items, .. } = v {
                    for it in items {
                        if let GodotVal::SubId(sid) = it {
                            if let Some(sock) = socket_res.get(sid) {
                                camera_sockets.push(sock.clone());
                                seen_sock.insert(sid.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    let mut rem_socks: Vec<_> = socket_res
        .into_iter()
        .filter(|(k, _)| !seen_sock.contains(k))
        .collect();
    rem_socks.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, sock) in rem_socks {
        camera_sockets.push(sock);
    }

    // Music tracks
    let mut music_tracks = Vec::new();
    for sub in expanded.root_doc.sub_resources.values() {
        let is_track = matches!(sub.props.get("script"), Some(GodotVal::ExtId(eid)) if expanded.root_doc.ext_resources.get(eid).is_some_and(|(_, p)| normalize_res_rel(p).eq_ignore_ascii_case("scripts/TrackInstance.gd")));
        if !is_track {
            continue;
        }
        let get_audio = |k: &str| -> String {
            if let Some(GodotVal::ExtId(eid)) = sub.props.get(k) {
                expanded
                    .root_doc
                    .ext_resources
                    .get(eid)
                    .map(|(_, p)| normalize_res_rel(p))
                    .unwrap_or_default()
            } else {
                String::new()
            }
        };
        music_tracks.push(LayoutMusicTrack {
            track_name: sub
                .props
                .get("trackName")
                .and_then(GodotVal::as_str)
                .unwrap_or("")
                .to_string(),
            audio_path: get_audio("audiofile"),
            audio_second_loop_path: get_audio("audiofile_secondloop"),
            batch_index: sub
                .props
                .get("correspondingBatchIndex")
                .and_then(GodotVal::as_i64)
                .unwrap_or(0) as i32,
            default_low_pass_hz: sub
                .props
                .get("defaultLowPassHz")
                .and_then(GodotVal::as_f32)
                .unwrap_or(0.0),
            bpm_increment: sub
                .props
                .get("bpmIncrement")
                .and_then(GodotVal::as_f32)
                .unwrap_or(0.0),
        });
    }
    music_tracks.sort_by(|a, b| (a.batch_index, &a.track_name).cmp(&(b.batch_index, &b.track_name)));

    // MeshInstances + Surfaces + MeshRender + Skins + Materials
    let mut instances = Vec::new();
    let mut surfaces = Vec::new();
    let mut mesh_render = Vec::new();
    let mut material_links = Vec::new();
    let mut skins = Vec::new();
    let mut mat_reg = MaterialRegistry::new();

    let mut used_names_by_parent: HashMap<String, HashMap<String, usize>> = HashMap::new();
    let mut mesh_inst_meta: Vec<(usize, String, usize, String, String)> = Vec::new(); // (node_idx, inst_path, surf_idx, mesh_file, source_scene)

    let mut ordered_mesh_idxs: Vec<usize> = parsed_nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.rtype == "MeshInstance3D")
        .map(|(i, _)| i)
        .collect();
    ordered_mesh_idxs.sort_by(|&a, &b| parsed_nodes[a].path.cmp(&parsed_nodes[b].path));

    let norm_scene_rel = normalize_res_rel(scene_rel);
    let skin_excludes: Vec<&str> = overrides
        .skin_export_excludes
        .iter()
        .filter(|ex| ex.scene.eq_ignore_ascii_case(&norm_scene_rel))
        .map(|ex| ex.path_prefix.as_str())
        .collect();

    for ni in ordered_mesh_idxs {
        let pn = &parsed_nodes[ni];
        let surf_entries: Vec<(String, Option<DecodedSurfaceSkin>)> = if !pn.direct_mesh_files.is_empty() {
            pn.direct_mesh_files.iter().map(|m| (m.clone(), None)).collect()
        } else if let Some((ref mdoc, ref mscene, ref mval)) = pn.mesh_ref {
            match mval {
                GodotVal::SubId(sid) => {
                    let key = (mscene.clone(), sid.clone());
                    mesh_reg.embedded_surfaces.get(&key).cloned().unwrap_or_default()
                }
                GodotVal::ExtId(eid) => {
                    if let Some((_, mpath)) = mdoc.ext_resources.get(eid) {
                        mesh_reg
                            .ensure_external_mesh_res(mpath, vfs, tex_planner)
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    }
                }
                _ => Vec::new(),
            }
        } else {
            Vec::new()
        };
        if surf_entries.is_empty() {
            continue;
        }
        let parent_path = if pn.parent == "." {
            String::new()
        } else {
            pn.parent.clone()
        };
        let per_parent = used_names_by_parent.entry(parent_path.clone()).or_default();
        let mut owner_path = String::new();

        for (si, (mesh_file, skin_opt)) in surf_entries.into_iter().enumerate() {
            let leaf = if si == 0 {
                let l = unique_instance_leaf(&pn.name, per_parent);
                owner_path = if parent_path.is_empty() {
                    l.clone()
                } else {
                    format!("{parent_path}/{l}")
                };
                l
            } else {
                format!("__surface_{si}")
            };
            let inst_path = if si == 0 {
                owner_path.clone()
            } else {
                format!("{owner_path}/{leaf}")
            };

            instances.push(LayoutInstance {
                path: inst_path.clone(),
                mesh_file: mesh_file.clone(),
                override_texture: pn.override_texture.clone(),
                blend_mode: pn.override_blend_mode,
                layers: pn.layers,
                visible: if si == 0 { pn.visible } else { true },
                visibility_range_end: pn.visibility_range_end,
                transform: if si == 0 {
                    pn.local_transform
                } else {
                    identity_transform3d()
                },
            });
            surfaces.push(LayoutSurface {
                path: inst_path.clone(),
                owner: owner_path.clone(),
                index: si as i32,
            });
            mesh_inst_meta.push((
                ni,
                inst_path.clone(),
                si,
                mesh_file,
                pn.mesh_ref
                    .as_ref()
                    .map(|x| x.1.clone())
                    .unwrap_or_default(),
            ));

            // Determine render properties (`cull_mode`, `shading_mode`, `texture_filter`, `material_transparency`)
            let (cull, shade, tf, mtrans) = resolve_surface_render_props(
                pn.mat_override_ref.as_ref(),
                pn.mesh_ref.as_ref(),
                si,
                vfs,
            );
            mesh_render.push(LayoutMeshRender {
                path: inst_path.clone(),
                cull_mode: cull,
                shading_mode: shade,
                texture_filter: tf,
                material_transparency: mtrans,
                transparency: pn.transparency,
            });

            // Skinned mesh extraction
            let skip_skin = skin_excludes.iter().any(|p| pn.path.starts_with(p));
            if !skip_skin {
                if let Some(sk_data) = skin_opt {
                    let skel_np = pn.skeleton_np.as_deref().unwrap_or("..");
                    let skel_abs = resolve_rel_node_path(&pn.path, skel_np);
                    if let Some(&skel_idx) = node_idx_by_path.get(&skel_abs) {
                        let skel_node = &parsed_nodes[skel_idx];
                        if skel_node.rtype == "Skeleton3D" && !skel_node.bones.is_empty() {
                            let skin_key_str = format!("{res_scene_uri}:{}:{si}", pn.path);
                            let skin_file = format!("{}.skin", &sha256_hex(skin_key_str.as_bytes())[..24]);
                            if !mesh_reg.skins.contains_key(&skin_file) {
                                if let Ok(sk_bytes) = encode_wiiu_skin_skn1(
                                    &sk_data.skin_bin_vertices,
                                    &sk_data.skin_bin_normals,
                                    &sk_data.skin_bin_uvs,
                                    &sk_data.bones,
                                    &sk_data.weights,
                                    sk_data.influences,
                                ) {
                                    mesh_reg.skins.insert(skin_file.clone(), sk_bytes);
                                }
                            }
                            let binds = build_layout_skin_binds(pn.skin_ref.as_ref(), &skel_node.bones);
                            skins.push(LayoutSkin {
                                path: inst_path,
                                file: skin_file,
                                skeleton: skel_abs,
                                binds,
                            });
                        }
                    }
                }
            }
        }
    }

    // Helper nodes (`Node3D`, `Label3D`, `Skeleton3D`, `BoneProxy3D`, etc.)
    let mut helper_paths: HashSet<String> = HashSet::new();
    for inst in &instances {
        let mut cur = match inst.path.rsplit_once('/') {
            Some((p, _)) => p.to_string(),
            None => String::new(),
        };
        while !cur.is_empty() {
            helper_paths.insert(cur.clone());
            cur = match cur.rsplit_once('/') {
                Some((p, _)) => p.to_string(),
                None => String::new(),
            };
        }
    }
    for pn in &parsed_nodes {
        if !pn.path.is_empty() && is_helper3d_type(&pn.rtype) {
            helper_paths.insert(pn.path.clone());
        }
    }
    let instance_path_set: HashSet<String> = instances.iter().map(|i| i.path.clone()).collect();

    let mut sorted_helper_paths: Vec<String> = helper_paths.iter().cloned().collect();
    sorted_helper_paths.sort_by(|a, b| {
        (a.matches('/').count(), a.as_str()).cmp(&(b.matches('/').count(), b.as_str()))
    });
    let mut helper_nodes = Vec::new();
    for hp in &sorted_helper_paths {
        if let Some(&ni) = node_idx_by_path.get(hp) {
            let pn = &parsed_nodes[ni];
            helper_nodes.push(LayoutNode3D {
                path: hp.clone(),
                ntype: pn.rtype.clone(),
                text: pn.text.clone(),
                font_resource_path: pn.font_path.clone(),
                modulate: pn.modulate,
                font_color: pn.font_color,
                font_size: pn.font_size,
                pixel_size: pn.pixel_size,
                horizontal_alignment: pn.horizontal_alignment,
                vertical_alignment: pn.vertical_alignment,
                line_spacing: pn.line_spacing,
                shaded: pn.shaded,
                no_depth_test: pn.no_depth_test,
                transparency: pn.transparency,
                visible: pn.visible,
                transform: pn.local_transform,
            });
        } else {
            helper_nodes.push(LayoutNode3D {
                path: hp.clone(),
                ntype: "Node3D".into(),
                text: String::new(),
                font_resource_path: String::new(),
                modulate: [1.0; 4],
                font_color: [1.0; 4],
                font_size: 16,
                pixel_size: 0.005,
                horizontal_alignment: 1,
                vertical_alignment: 1,
                line_spacing: 0.0,
                shaded: false,
                no_depth_test: false,
                transparency: 0.0,
                visible: true,
                transform: identity_transform3d(),
            });
        }
    }

    // Generic nodes
    let mut generic_nodes = Vec::new();
    let mut generic_paths: Vec<usize> = parsed_nodes
        .iter()
        .enumerate()
        .filter(|(_, pn)| {
            !pn.path.is_empty()
                && !helper_paths.contains(&pn.path)
                && !instance_path_set.contains(&pn.path)
        })
        .map(|(i, _)| i)
        .collect();
    generic_paths.sort_by(|&a, &b| {
        let pa = &parsed_nodes[a].path;
        let pb = &parsed_nodes[b].path;
        (pa.matches('/').count(), pa.as_str()).cmp(&(pb.matches('/').count(), pb.as_str()))
    });
    for ni in generic_paths {
        let pn = &parsed_nodes[ni];
        generic_nodes.push(LayoutNode {
            path: pn.path.clone(),
            ntype: pn.rtype.clone(),
            visible: pn.visible,
        });
    }

    // Managers (every node in expanded tree carrying any `.gd` script!)
    let mut managers = Vec::new();
    let mut all_strings_for_loc: Vec<String> = Vec::new();
    for (ni, exp) in expanded.nodes.iter().enumerate() {
        let pn = &parsed_nodes[ni];
        let mut script_path = String::new();
        for layer in &exp.layers {
            for (k, v) in &layer.props {
                if k == "script" {
                    if let GodotVal::ExtId(eid) = v {
                        if let Some((_, sp)) = layer.doc.ext_resources.get(eid) {
                            let norm_sp = normalize_res_rel(sp);
                            if norm_sp.ends_with(".gd") || norm_sp.ends_with(".gdc") {
                                script_path = if norm_sp.ends_with(".gdc") {
                                    format!("{}.gd", norm_sp.trim_end_matches(".gdc"))
                                } else {
                                    norm_sp
                                };
                            }
                        }
                    }
                }
            }
        }
        if script_path.is_empty() {
            continue;
        }
        let mpath = if root_as_self && pn.parent.is_empty() {
            ".".to_string()
        } else if pn.parent.is_empty() || pn.parent == "." {
            pn.name.clone()
        } else {
            pn.path.clone()
        };
        let owner_path = if pn.path.is_empty() {
            ".".to_string()
        } else {
            pn.path.clone()
        };
        let mut bindings_map: BTreeMap<String, LayoutBinding> = BTreeMap::new();
        for layer in &exp.layers {
            for (k, v) in &layer.props {
                if k == "script" {
                    continue;
                }
                if matches!(v, GodotVal::Nil) {
                    bindings_map.remove(k);
                    continue;
                }
                if let Some(b) = mat_reg.convert_binding_val(
                    k,
                    v,
                    &layer.doc,
                    &owner_path,
                    &mpath,
                    vfs,
                    tex_planner,
                ) {
                    if b.kind == "string" || b.kind == "str_array" {
                        all_strings_for_loc.extend(b.string_values.iter().cloned());
                    }
                    bindings_map.insert(k.clone(), b);
                }
            }
        }
        managers.push(LayoutManager {
            path: mpath,
            ntype: pn.rtype.clone(),
            script_path,
            bindings: bindings_map.into_values().collect(),
        });
    }
    for res in &mat_reg.resources {
        for p in &res.props {
            if p.kind == "string" || p.kind == "str_array" {
                all_strings_for_loc.extend(p.string_values.iter().cloned());
            }
        }
    }

    // Material links (unmaterialed primitives + force override scenes + root array meshes registered in materials)
    for (ni, inst_path, si, _, _) in &mesh_inst_meta {
        let pn = &parsed_nodes[*ni];
        if let Some((ref mdoc, ref mval)) = pn.mat_override_ref {
            let is_unmat_prim = overrides.material_override_rules.preserve_on_unmaterialed_primitives
                && pn
                    .mesh_ref
                    .as_ref()
                    .and_then(|(d, _, mv)| match mv {
                        GodotVal::SubId(sid) => d.sub_resources.get(sid),
                        _ => None,
                    })
                    .is_some_and(|s| {
                        matches!(
                            s.rtype.as_str(),
                            "PlaneMesh" | "QuadMesh" | "CylinderMesh" | "BoxMesh"
                        ) && !s.props.contains_key("material")
                    });
            let force_scene = overrides
                .material_override_rules
                .force_override_scenes
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&norm_scene_rel));
            let force_suffix = overrides
                .material_override_rules
                .force_override_path_suffixes
                .iter()
                .any(|suf| pn.path.ends_with(suf));
            let anim_mat_target = anim_mat_override_targets.contains(&pn.path);
            if is_unmat_prim || force_scene || force_suffix || anim_mat_target {
                if let Some(mkey) = mat_reg.resolve_material_key(mdoc, vfs, tex_planner, mval) {
                    material_links.push(LayoutMaterialLink {
                        path: inst_path.clone(),
                        material: mkey,
                        override_all: true,
                    });
                    continue;
                }
            }
        }
        // Check if intrinsic mesh material was registered by a script
        if let Some((ref mdoc, _, ref mv)) = pn.mesh_ref {
            if let GodotVal::SubId(sid) = mv {
                if let Some(sub) = mdoc.sub_resources.get(sid) {
                    let intrinsic_mat_val = if sub.rtype == "ArrayMesh" {
                        if let Some(GodotVal::Array { items, .. }) = sub.props.get("_surfaces") {
                            items.get(*si).and_then(|d| match d {
                                GodotVal::Dict(pairs) => pairs
                                    .iter()
                                    .find(|(k, _)| k == "material")
                                    .map(|(_, v)| v),
                                _ => None,
                            })
                        } else {
                            None
                        }
                    } else {
                        sub.props.get("material")
                    };
                    if let Some(imv) = intrinsic_mat_val {
                        let candidate_key = match imv {
                            GodotVal::SubId(msid) => Some(msid.clone()),
                            GodotVal::ExtId(meid) => mdoc
                                .ext_resources
                                .get(meid)
                                .map(|(_, p)| normalize_res_rel(p)),
                            _ => None,
                        };
                        if let Some(ck) = candidate_key {
                            if mat_reg.by_id.contains_key(&ck) {
                                material_links.push(LayoutMaterialLink {
                                    path: inst_path.clone(),
                                    material: ck,
                                    override_all: false,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // UI nodes
    let mut ui_idxs: Vec<usize> = parsed_nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.path.is_empty() && is_ui_node_type(&n.rtype))
        .map(|(i, _)| i)
        .collect();
    ui_idxs.sort_by(|&a, &b| {
        let pa = &parsed_nodes[a].path;
        let pb = &parsed_nodes[b].path;
        (pa.matches('/').count(), pa.as_str()).cmp(&(pb.matches('/').count(), pb.as_str()))
    });
    let ui_index_map: HashMap<String, usize> = ui_idxs
        .iter()
        .enumerate()
        .map(|(u_i, &n_i)| (parsed_nodes[n_i].path.clone(), u_i))
        .collect();
    let base_w = if scale_from_960 { 960.0 } else { 1280.0 };
    let base_h = if scale_from_960 { 540.0 } else { 720.0 };
    let mut ui_rects: Vec<Option<[f32; 4]>> = vec![None; ui_idxs.len()];
    fn compute_ui_rect(
        ui_i: usize,
        ui_idxs: &[usize],
        parsed_nodes: &[ParsedNodeInfo],
        ui_map: &HashMap<String, usize>,
        cache: &mut [Option<[f32; 4]>],
        base_w: f32,
        base_h: f32,
    ) -> [f32; 4] {
        if let Some(r) = cache[ui_i] {
            return r;
        }
        let pn = &parsed_nodes[ui_idxs[ui_i]];
        let pr = if !pn.parent.is_empty() && pn.parent != "." {
            if let Some(&pi) = ui_map.get(&pn.parent) {
                compute_ui_rect(pi, ui_idxs, parsed_nodes, ui_map, cache, base_w, base_h)
            } else {
                [0.0, 0.0, base_w, base_h]
            }
        } else {
            [0.0, 0.0, base_w, base_h]
        };
        let pw = pr[2] - pr[0];
        let ph = pr[3] - pr[1];
        let out = [
            pr[0] + pw * pn.anchors[0] + pn.offsets[0],
            pr[1] + ph * pn.anchors[1] + pn.offsets[1],
            pr[0] + pw * pn.anchors[2] + pn.offsets[2],
            pr[1] + ph * pn.anchors[3] + pn.offsets[3],
        ];
        cache[ui_i] = Some(out);
        out
    }

    let authored_ui = !scene_rel.eq_ignore_ascii_case("scenes/menu.tscn");
    let mut ui_nodes = Vec::with_capacity(ui_idxs.len());
    for (u_i, &n_i) in ui_idxs.iter().enumerate() {
        let r_base = compute_ui_rect(
            u_i,
            &ui_idxs,
            &parsed_nodes,
            &ui_index_map,
            &mut ui_rects,
            base_w,
            base_h,
        );
        let pn = &parsed_nodes[n_i];
        let font_sz = if scale_from_960 {
            ((pn.font_size as f32) * ui_factor).round() as i32
        } else {
            pn.font_size
        };
        if !pn.text.is_empty() {
            all_strings_for_loc.push(pn.text.clone());
        }
        ui_nodes.push(LayoutUiNode {
            authored_layout: authored_ui,
            anchors: pn.anchors,
            offsets: [
                pn.offsets[0] * ui_factor,
                pn.offsets[1] * ui_factor,
                pn.offsets[2] * ui_factor,
                pn.offsets[3] * ui_factor,
            ],
            grow_h: pn.grow_h,
            grow_v: pn.grow_v,
            minimum_by_locale: BTreeMap::new(),
            path: pn.path.clone(),
            ntype: pn.rtype.clone(),
            visible: pn.visible,
            left: r_base[0] * ui_factor,
            top: r_base[1] * ui_factor,
            right: r_base[2] * ui_factor,
            bottom: r_base[3] * ui_factor,
            scale: pn.scale_2d,
            pivot: [pn.pivot_2d[0] * ui_factor, pn.pivot_2d[1] * ui_factor],
            rotation: pn.rotation_2d,
            modulate: pn.modulate,
            self_modulate: pn.self_modulate,
            color: pn.color,
            font_color: pn.font_color,
            font_size: font_sz,
            horizontal_alignment: pn.horizontal_alignment,
            vertical_alignment: pn.vertical_alignment,
            z_index: pn.z_index,
            mouse_filter: pn.mouse_filter,
            focus_mode: pn.focus_mode,
            disabled: pn.disabled,
            max_lines_visible: pn.max_lines_visible,
            visible_characters: pn.visible_characters,
            visible_ratio: pn.visible_ratio,
            patch_margins: pn.patch_margins,
            patch_scale: ui_factor,
            patch_draw_center: pn.patch_draw_center,
            font_resource_path: pn.font_path.clone(),
            texture_path: pn.texture_path.clone(),
            text: pn.text.clone(),
            autowrap_mode: pn.autowrap_mode,
            clip_text: pn.clip_text,
            custom_minimum_size: pn.custom_min_size,
        });
    }
    for n3 in &helper_nodes {
        if n3.ntype == "Label3D" && !n3.text.is_empty() {
            all_strings_for_loc.push(n3.text.clone());
        }
    }

    // Environments, Particles, Speakers, Colliders, PhysicsStates, Lights, BoneAttachments, BonePoses
    let mut environments = Vec::new();
    let mut particles = Vec::new();
    let mut speakers = Vec::new();
    let mut colliders = Vec::new();
    let mut physics_states = Vec::new();
    let mut lights = Vec::new();
    let mut bone_attachments = Vec::new();
    let mut bone_poses = Vec::new();

    for pn in &parsed_nodes {
        if pn.path.is_empty() {
            continue;
        }
        if let Some((ref edoc, ref eval)) = pn.env_ref {
            if let Some(env) = extract_environment_record(edoc, vfs, tex_planner, eval, pn.path.clone()) {
                environments.push(env);
            }
        }
        if let Some(ref pj) = pn.particles_json {
            particles.push(LayoutParticles {
                path: pn.path.clone(),
                data: pj.clone(),
            });
        }
        if pn.is_speaker {
            speakers.push(LayoutSpeaker {
                path: pn.path.clone(),
                stream_path: pn.stream_path.clone(),
                volume_db: pn.volume_db,
                pitch_scale: pn.pitch_scale,
                bus: pn.bus.clone(),
                autoplay: pn.autoplay,
                looping: pn.looping,
                max_polyphony: pn.max_polyphony,
            });
        }
        if pn.rtype == "StaticBody3D" || pn.rtype == "RigidBody3D" || pn.rtype == "Area3D" {
            physics_states.push(LayoutPhysicsState {
                path: pn.path.clone(),
                layer: pn.collision_layer,
                mask: pn.collision_mask,
                disabled: false,
            });
        } else if pn.rtype == "CollisionShape3D" {
            physics_states.push(LayoutPhysicsState {
                path: pn.path.clone(),
                layer: 1,
                mask: 1,
                disabled: pn.collision_disabled,
            });
            if let Some((ref sdoc, GodotVal::SubId(ref sid))) = pn.collision_shape {
                if let Some(sub) = sdoc.sub_resources.get(sid) {
                    let kind = match sub.rtype.as_str() {
                        "BoxShape3D" => Some(0),
                        "SphereShape3D" => Some(1),
                        "CapsuleShape3D" => Some(2),
                        "ConcavePolygonShape3D" => Some(3),
                        "CylinderShape3D" => Some(4),
                        _ => None,
                    };
                    if let Some(k) = kind {
                        let body_path = pn
                            .path
                            .rsplit_once('/')
                            .map(|(b, _)| b.to_string())
                            .unwrap_or_else(|| pn.path.clone());
                        let size = sub
                            .props
                            .get("size")
                            .and_then(GodotVal::as_vec3)
                            .unwrap_or([1.0, 1.0, 1.0]);
                        let radius = sub.props.get("radius").and_then(GodotVal::as_f32).unwrap_or(0.5);
                        let default_h = if k == 2 || k == 4 { 2.0 } else { 1.0 };
                        let height = sub
                            .props
                            .get("height")
                            .and_then(GodotVal::as_f32)
                            .unwrap_or(default_h);
                        let triangles = match sub.props.get("data") {
                            Some(GodotVal::Vec3Array(vs)) => {
                                vs.iter().flat_map(|v| v.iter().copied()).collect()
                            }
                            _ => Vec::new(),
                        };
                        if k != 3 || !triangles.is_empty() {
                            colliders.push(LayoutCollider {
                                body_path,
                                shape_path: pn.path.clone(),
                                kind: k,
                                transform: pn.world_transform,
                                size,
                                radius,
                                height,
                                triangles,
                            });
                        }
                    }
                }
            }
        }
        if pn.rtype == "OmniLight3D" || pn.rtype == "DirectionalLight3D" {
            let dir = [pn.world_transform[6], pn.world_transform[7], pn.world_transform[8]];
            let pos = [pn.world_transform[9], pn.world_transform[10], pn.world_transform[11]];
            lights.push(LayoutLight {
                path: pn.path.clone(),
                position: pos,
                color: pn.light_color,
                energy: pn.light_energy,
                range: if pn.rtype == "DirectionalLight3D" { 0.0 } else { pn.omni_range },
                attenuation: if pn.rtype == "DirectionalLight3D" { 1.0 } else { pn.omni_attenuation },
                visible: pn.visible,
                cull_mask: pn.light_cull_mask,
                negative: pn.light_negative,
                shadow: pn.light_shadow,
                directional: pn.rtype == "DirectionalLight3D",
                direction: dir,
            });
        }
        if pn.rtype == "BoneAttachment3D" && !pn.bone_name.is_empty() {
            if let Some(par_idx) = node_idx_by_path.get(&pn.parent) {
                if parsed_nodes[*par_idx].rtype == "Skeleton3D" {
                    bone_attachments.push(LayoutBoneAttachment {
                        path: pn.path.clone(),
                        skeleton: pn.parent.clone(),
                        bone: pn.bone_name.clone(),
                    });
                }
            }
        }
        if pn.rtype == "Skeleton3D" && !pn.bones.is_empty() {
            for (_, bname, _, _, pose) in &pn.bones {
                bone_poses.push(LayoutBonePose {
                    skeleton: pn.path.clone(),
                    bone: bname.clone(),
                    transform: *pose,
                });
            }
        }
    }

    // Merge extra Environment resources referenced by script exports
    environments.extend(mat_reg.extra_envs);
    generic_nodes.extend(mat_reg.extra_env_nodes);

    // Signal connections (filter CONNECT_PERSIST = 2 and verify valid endpoints)
    let mut signal_connections = Vec::new();
    let valid_endpoint = |p: &str| -> bool {
        p == "." || node_idx_by_path.contains_key(p)
    };
    for ic in &expanded.connections {
        if (ic.conn.flags & 2) == 0 {
            continue;
        }
        let src = prefix_scene_node_path(&ic.base_prefix, &ic.conn.from);
        let dst = prefix_scene_node_path(&ic.base_prefix, &ic.conn.to);
        if !valid_endpoint(&src) || !valid_endpoint(&dst) || ic.conn.signal.is_empty() || ic.conn.method.is_empty() {
            continue;
        }
        let emitted = emitted_args_for_signal(&ic.conn.signal);
        let unbind = ic.conn.unbinds.min(emitted);
        let bound_arguments: Vec<SceneVal> = ic
            .conn
            .binds
            .iter()
            .filter_map(godot_val_to_scene_val)
            .collect();
        signal_connections.push(LayoutSignalConnection {
            source_path: src,
            target_path: dst,
            signal: ic.conn.signal.clone(),
            method: ic.conn.method.clone(),
            emitted_arguments: emitted,
            unbind_arguments: unbind,
            once: (ic.conn.flags & 4) != 0,
            deferred: (ic.conn.flags & 1) != 0,
            bound_arguments,
        });
    }

    let child_orders: Vec<LayoutChildOrder> = child_orders_map
        .into_iter()
        .map(|(parent, names)| LayoutChildOrder { parent, names })
        .collect();

    let materials: Vec<LayoutMaterial> = mat_reg.by_id.into_values().collect();
    let prefab_name = if is_prefab {
        expanded.root_name.clone()
    } else {
        String::new()
    };

    let layout = SceneLayout {
        prefab_name,
        camera,
        shakers,
        camera_sockets,
        particles,
        mesh_render,
        environments,
        signal_connections,
        child_orders,
        surfaces,
        materials,
        material_links,
        generic_nodes,
        ui_nodes,
        managers,
        resources: mat_reg.resources,
        speakers,
        audio_buses: audio_buses.to_vec(),
        audio_low_pass: audio_low_pass.to_vec(),
        audio_server_properties: default_audio_server_properties(),
        project_settings: project_settings.to_vec(),
        colliders,
        physics_states,
        music_tracks,
        nodes: helper_nodes,
        instances,
        lights,
        skins,
        bone_attachments,
        bone_poses,
    };

    Ok((layout, all_strings_for_loc))
}

fn resolve_material_override_info(
    doc: &GodotDoc,
    vfs: &BuckshotVfs,
    tex_planner: &TexturePlanner,
    val: &GodotVal,
) -> (String, i32) {
    let mut tex = String::new();
    let mut bm = 0i32;
    let ext_doc;
    let (mdoc, mprops) = match val {
        GodotVal::SubId(sid) => match doc.sub_resources.get(sid) {
            Some(s) => (doc, &s.props),
            None => return (tex, bm),
        },
        GodotVal::ExtId(eid) => {
            if let Some((_, rp)) = doc.ext_resources.get(eid) {
                if let Ok((_, d)) = vfs.load_doc(rp) {
                    ext_doc = d;
                    (&ext_doc, &ext_doc.root_props)
                } else {
                    return (tex, bm);
                }
            } else {
                return (tex, bm);
            }
        }
        _ => return (tex, bm),
    };
    if let Some(v) = mprops.get("blend_mode").and_then(GodotVal::as_i64) {
        bm = v as i32;
    }
    if let Some(GodotVal::ExtId(tid)) = mprops.get("albedo_texture") {
        if let Some((_, tp)) = mdoc.ext_resources.get(tid) {
            tex = tex_planner.runtime_texture_name(tp);
        }
    }
    (tex, bm)
}

fn resolve_surface_render_props(
    mat_override_ref: Option<&(Arc<GodotDoc>, GodotVal)>,
    mesh_ref: Option<&(Arc<GodotDoc>, String, GodotVal)>,
    surf_idx: usize,
    vfs: &BuckshotVfs,
) -> (i32, i32, i32, i32) {
    if let Some((mdoc, mval)) = mat_override_ref {
        return resolve_material_render_props_for_val(mdoc, vfs, mval).unwrap_or((0, 1, 3, -1));
    }
    if let Some((doc, _, mval)) = mesh_ref {
        let ext_doc;
        let (mesh_doc, mesh_rtype, mesh_props) = match mval {
            GodotVal::SubId(sid) => match doc.sub_resources.get(sid) {
                Some(s) => (doc.as_ref(), s.rtype.as_str(), &s.props),
                None => return (0, 1, 3, -1),
            },
            GodotVal::ExtId(eid) => {
                if let Some((_, rp)) = doc.ext_resources.get(eid) {
                    if let Ok((_, d)) = vfs.load_doc(rp) {
                        ext_doc = d;
                        (&ext_doc, ext_doc.rtype.as_str(), &ext_doc.root_props)
                    } else {
                        return (0, 1, 3, -1);
                    }
                } else {
                    return (0, 1, 3, -1);
                }
            }
            _ => return (0, 1, 3, -1),
        };
        let surf_mat = if mesh_rtype == "ArrayMesh" {
            if let Some(GodotVal::Array { items, .. }) = mesh_props.get("_surfaces") {
                items
                    .iter()
                    .filter_map(|it| match it {
                        GodotVal::Dict(pairs) => {
                            let is_shadow = pairs.iter().any(|(k, v)| {
                                k == "name" && v.as_str().is_some_and(|s| s == "shadow_mesh")
                            });
                            if is_shadow {
                                None
                            } else {
                                Some(
                                    pairs
                                        .iter()
                                        .find(|(k, _)| k == "material")
                                        .map(|(_, v)| v),
                                )
                            }
                        }
                        _ => None,
                    })
                    .nth(surf_idx)
                    .flatten()
            } else {
                None
            }
        } else if surf_idx == 0 {
            mesh_props.get("material")
        } else {
            None
        };
        if let Some(mv) = surf_mat {
            if let Some(props) = resolve_material_render_props_for_val(mesh_doc, vfs, mv) {
                return props;
            }
        }
    }
    (0, 1, 3, -1)
}

fn resolve_material_render_props_for_val(
    doc: &GodotDoc,
    vfs: &BuckshotVfs,
    val: &GodotVal,
) -> Option<(i32, i32, i32, i32)> {
    let ext_doc;
    let (rtype, props) = match val {
        GodotVal::SubId(sid) => {
            let s = doc.sub_resources.get(sid)?;
            (s.rtype.as_str(), &s.props)
        }
        GodotVal::ExtId(eid) => {
            let (_, rp) = doc.ext_resources.get(eid)?;
            let (_, d) = vfs.load_doc(rp).ok()?;
            ext_doc = d;
            (ext_doc.rtype.as_str(), &ext_doc.root_props)
        }
        _ => return None,
    };
    if !matches!(rtype, "StandardMaterial3D" | "ORMMaterial3D" | "BaseMaterial3D") {
        return None;
    }
    let cull = props.get("cull_mode").and_then(GodotVal::as_i64).unwrap_or(0) as i32;
    let shade = props.get("shading_mode").and_then(GodotVal::as_i64).unwrap_or(1) as i32;
    let tf = props.get("texture_filter").and_then(GodotVal::as_i64).unwrap_or(3) as i32;
    let mtrans = props
        .get("transparency")
        .and_then(GodotVal::as_i64)
        .map(|v| v as i32)
        .unwrap_or(0);
    Some((cull, shade, tf, mtrans))
}

fn build_layout_skin_binds(
    skin_ref: Option<&(Arc<GodotDoc>, GodotVal)>,
    skel_bones: &[(usize, String, i32, [f32; 12], [f32; 12])],
) -> Vec<LayoutSkinBind> {
    if let Some((doc, GodotVal::SubId(sid))) = skin_ref {
        if let Some(sub) = doc.sub_resources.get(sid) {
            let bcnt = sub
                .props
                .get("bind_count")
                .and_then(GodotVal::as_i64)
                .unwrap_or(0) as usize;
            if bcnt > 0 {
                let mut binds = Vec::with_capacity(bcnt);
                for bi in 0..bcnt {
                    let mut bname = sub
                        .props
                        .get(&format!("bind/{bi}/name"))
                        .and_then(GodotVal::as_str)
                        .unwrap_or("")
                        .to_string();
                    if bname.is_empty() {
                        if let Some(bone_idx) = sub
                            .props
                            .get(&format!("bind/{bi}/bone"))
                            .and_then(GodotVal::as_i64)
                        {
                            if let Some(found) = skel_bones.iter().find(|b| b.0 as i64 == bone_idx) {
                                bname = found.1.clone();
                            }
                        }
                    }
                    let pose = sub
                        .props
                        .get(&format!("bind/{bi}/pose"))
                        .and_then(GodotVal::as_transform3d)
                        .unwrap_or_else(identity_transform3d);
                    binds.push(LayoutSkinBind {
                        bone: bname,
                        transform: pose,
                    });
                }
                return binds;
            }
        }
    }
    // Fallback: compute inverse global rest from Skeleton3D bones
    let by_idx: HashMap<usize, &(usize, String, i32, [f32; 12], [f32; 12])> =
        skel_bones.iter().map(|b| (b.0, b)).collect();
    let mut global_cache: HashMap<usize, [f32; 12]> = HashMap::new();
    fn global_rest(
        bi: usize,
        by_idx: &HashMap<usize, &(usize, String, i32, [f32; 12], [f32; 12])>,
        cache: &mut HashMap<usize, [f32; 12]>,
        depth: usize,
    ) -> [f32; 12] {
        if let Some(&g) = cache.get(&bi) {
            return g;
        }
        if depth > 64 {
            return identity_transform3d();
        }
        let Some(b) = by_idx.get(&bi) else {
            return identity_transform3d();
        };
        let g = if b.2 >= 0 {
            let pg = global_rest(b.2 as usize, by_idx, cache, depth + 1);
            compose_transform3d(&pg, &b.3)
        } else {
            b.3
        };
        cache.insert(bi, g);
        g
    }
    skel_bones
        .iter()
        .map(|b| {
            let gr = global_rest(b.0, &by_idx, &mut global_cache, 0);
            LayoutSkinBind {
                bone: b.1.clone(),
                transform: invert_affine_transform3d(&gr),
            }
        })
        .collect()
}

fn populate_authored_ui_minimums(
    layout: &mut SceneLayout,
    scene_rel: &str,
    loc_tables: &BTreeMap<String, HashMap<String, String>>,
    shaper: &mut FontShaperCache,
) {
    if scene_rel.eq_ignore_ascii_case("scenes/menu.tscn") {
        return;
    }
    for u in &mut layout.ui_nodes {
        let ui_factor = u.patch_scale;
        if !u.authored_layout {
            continue;
        }
        let base_min = [
            u.custom_minimum_size[0] * ui_factor,
            u.custom_minimum_size[1] * ui_factor,
        ];
        let shapes_text = (u.ntype == "Label" && u.autowrap_mode == 0 && !u.clip_text)
            || u.ntype == "Button";
        for loc in BUCKSHOT_LOCALES_17 {
            let mut m = base_min;
            if shapes_text && !u.text.is_empty() {
                let translated = loc_tables
                    .get(loc)
                    .and_then(|t| t.get(&u.text))
                    .or_else(|| loc_tables.get("EN").and_then(|t| t.get(&u.text)))
                    .map(String::as_str)
                    .unwrap_or(u.text.as_str());
                let shaped = shaper.measure_text(&u.font_resource_path, u.font_size.max(1), translated);
                m[0] = m[0].max(shaped[0]);
                m[1] = m[1].max(shaped[1]);
            }
            u.minimum_by_locale.insert(loc.to_string(), m);
        }
    }
}

fn apply_wiiu_scene_overrides(
    layout: &mut SceneLayout,
    overrides: &BuckshotOverrides,
    scene_rel: &str,
) {
    let norm = normalize_res_rel(scene_rel);
    let Some(patch) = overrides
        .scene_patches
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(&norm))
        .map(|(_, v)| v)
    else {
        return;
    };

    // 1. deleteNodesIfExists
    if !patch.delete_nodes_if_exists.is_empty() {
        let dels: HashSet<&str> = patch
            .delete_nodes_if_exists
            .iter()
            .map(String::as_str)
            .collect();
        let is_deleted = |p: &str| {
            dels.iter()
                .any(|d| p == *d || p.starts_with(&format!("{d}/")))
        };
        layout.ui_nodes.retain(|u| !is_deleted(&u.path));
        layout.generic_nodes.retain(|g| !is_deleted(&g.path));
        layout
            .signal_connections
            .retain(|c| !is_deleted(&c.source_path) && !is_deleted(&c.target_path));
        for co in &mut layout.child_orders {
            let par = co.parent.as_str();
            co.names.retain(|nm| {
                let child_p = if par.is_empty() {
                    nm.clone()
                } else {
                    format!("{par}/{nm}")
                };
                !is_deleted(&child_p)
            });
        }
    }

    // 2. setProperties (e.g. credits_main credits top shift)
    for sp in &patch.set_properties {
        if let Some(off_top) = sp.offset_top {
            let par_path = sp.path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
            let par_cy = layout
                .ui_nodes
                .iter()
                .find(|p| p.path == par_path)
                .map(|p| 0.5 * (p.top + p.bottom))
                .unwrap_or(360.0);
            if let Some(u) = layout.ui_nodes.iter_mut().find(|u| u.path == sp.path) {
                let new_top = par_cy + off_top;
                if (u.top - new_top).abs() > 1.0 && !u.authored_layout {
                    let h = u.bottom - u.top;
                    u.top = new_top;
                    u.bottom = new_top + h;
                }
            }
        }
    }

    // 3. insertNodes (VIBRATION / Checkbox_EnvFilter / credits_main OpenBR)
    for ins in &patch.insert_nodes {
        let full_path = if ins.parent.is_empty() || ins.parent == "." {
            ins.name.clone()
        } else {
            format!("{}/{}", ins.parent, ins.name)
        };
        let exists = layout.ui_nodes.iter().any(|u| u.path == full_path)
            || layout.generic_nodes.iter().any(|g| g.path == full_path);
        if exists && ins.if_missing && !ins.overwrite_if_exists {
            continue;
        }
        let (pcx, pcy) = layout
            .ui_nodes
            .iter()
            .find(|p| p.path == ins.parent)
            .map(|p| (0.5 * (p.left + p.right), 0.5 * (p.top + p.bottom)))
            .unwrap_or((640.0, 360.0));
        let left = pcx + ins.rect[0];
        let top = pcy + ins.rect[1];
        let right = left + ins.rect[2];
        let bottom = top + ins.rect[3];
        let scale = ins.scale.unwrap_or([1.0, 1.0]);
        let pivot = ins.pivot_offset.unwrap_or([0.0, 0.0]);
        let halign = ins.horizontal_alignment.unwrap_or(0);
        let fpath = ins
            .font_ref
            .as_deref()
            .map(normalize_res_rel)
            .unwrap_or_default();
        let fsize = ins.font_size.unwrap_or(16);

        let make_ui = |p: String, t: String, text: String, tex: String| LayoutUiNode {
            authored_layout: false,
            anchors: [0.5, 0.5, 0.5, 0.5],
            offsets: [ins.rect[0], ins.rect[1], ins.rect[0] + ins.rect[2], ins.rect[1] + ins.rect[3]],
            grow_h: 1,
            grow_v: 1,
            minimum_by_locale: BTreeMap::new(),
            path: p,
            ntype: t,
            visible: true,
            left,
            top,
            right,
            bottom,
            scale,
            pivot,
            rotation: 0.0,
            modulate: [1.0; 4],
            self_modulate: [1.0; 4],
            color: [1.0; 4],
            font_color: [1.0; 4],
            font_size: fsize,
            horizontal_alignment: halign,
            vertical_alignment: 0,
            z_index: 0,
            mouse_filter: 0,
            focus_mode: 2,
            disabled: false,
            max_lines_visible: -1,
            visible_characters: -1,
            visible_ratio: 1.0,
            patch_margins: [0.0; 4],
            patch_scale: 1.0,
            patch_draw_center: true,
            font_resource_path: fpath.clone(),
            texture_path: tex,
            text,
            autowrap_mode: 0,
            clip_text: false,
            custom_minimum_size: [0.0, 0.0],
        };

        if let Some(pos) = layout.ui_nodes.iter().position(|u| u.path == full_path) {
            if ins.overwrite_if_exists {
                layout.ui_nodes[pos] =
                    make_ui(full_path.clone(), ins.node_type.clone(), ins.text.clone(), String::new());
            }
        } else {
            layout.generic_nodes.push(LayoutNode {
                path: full_path.clone(),
                ntype: ins.node_type.clone(),
                visible: true,
            });
            layout.ui_nodes.push(make_ui(
                full_path.clone(),
                ins.node_type.clone(),
                ins.text.clone(),
                String::new(),
            ));
            if let Some(co) = layout.child_orders.iter_mut().find(|c| c.parent == ins.parent) {
                if !co.names.contains(&ins.name) {
                    co.names.push(ins.name.clone());
                }
            }
        }

        for child in &ins.children {
            let cpath = format!("{full_path}/{}", child.name);
            let ctex = child
                .texture_ref
                .as_deref()
                .map(normalize_res_rel)
                .unwrap_or_default();
            if !layout.ui_nodes.iter().any(|u| u.path == cpath) {
                layout.generic_nodes.push(LayoutNode {
                    path: cpath.clone(),
                    ntype: child.node_type.clone(),
                    visible: true,
                });
                layout.ui_nodes.push(make_ui(
                    cpath,
                    child.node_type.clone(),
                    String::new(),
                    ctex,
                ));
            }
        }
    }
}

fn supported_anim_value_prop(prop: &str) -> Option<(&'static str, i32)> {
    Some(match prop {
        "visible_characters" => ("visible_characters", 1),
        "visible_ratio" => ("visible_ratio", 1),
        "max_lines_visible" => ("max_lines_visible", 1),
        "material:shader_parameter/vhs_resolution" => ("vhs_resolution", 2),
        "material:shader_parameter/intensity" => ("vhs_intensity", 1),
        "material:shader_parameter/transparency" => ("vhs_transparency", 1),
        "cast_shadow" => ("cast_shadow", 1),
        "focused" => ("focused", 1),
        "position" => ("position", 3),
        "scale" => ("scale", 3),
        "visible" => ("visible", 1),
        "rotation" => ("rotation_euler", 3),
        "color" => ("ui_color", 4),
        "theme_override_colors/font_color" => ("ui_font_color", 4),
        "modulate" => ("modulate_color", 4),
        "self_modulate" => ("self_modulate", 4),
        "fov" => ("fov", 1),
        "light_energy" => ("light_energy", 1),
        "omni_range" => ("omni_range", 1),
        "transparency" => ("transparency", 1),
        "layers" => ("layers", 1),
        "emitting" => ("emitting", 1),
        "material_override:albedo_color" => ("material_albedo", 4),
        "mesh:surface_0/material:albedo_color" => ("surface_0_albedo", 4),
        "material_override:emission_energy_multiplier" => ("material_emission_energy", 1),
        "material_override:uv1_offset" => ("material_uv_offset", 3),
        "material_override:uv1_scale" => ("material_uv_scale", 3),
        "environment:adjustment_brightness" => ("env_brightness", 1),
        "environment:adjustment_contrast" => ("env_contrast", 1),
        "material:shader_parameter/brightness" => ("vignette_brightness", 1),
        _ => return None,
    })
}

fn godot_val_to_anim_components(v: &GodotVal) -> Option<Vec<f32>> {
    match v {
        GodotVal::Bool(b) => Some(vec![if *b { 1.0 } else { 0.0 }]),
        GodotVal::Int(i) => Some(vec![*i as f32]),
        GodotVal::Float(f) if f.is_finite() => Some(vec![*f as f32]),
        GodotVal::Vec2(x) => Some(x.to_vec()),
        GodotVal::Vec3(x) => Some(x.to_vec()),
        GodotVal::Vec4(x) | GodotVal::Quat(x) | GodotVal::Color(x) => Some(x.to_vec()),
        _ => None,
    }
}

fn extract_autoplay_set(expanded: &ExpandedScene, vfs: &BuckshotVfs) -> AutoplaySet {
    let mut animations = Vec::new();
    let mut seen_player_anim: HashSet<(String, String)> = HashSet::new();

    for exp in &expanded.nodes {
        if exp.rtype != "AnimationPlayer" {
            continue;
        }
        let player_path = exp.full_path();
        if player_path.is_empty() {
            continue;
        }
        let mut parent_path = if exp.parent == "." {
            String::new()
        } else {
            exp.parent.clone()
        };
        let mut autoplay_name = String::new();
        let mut speed_scale = 1.0f32;
        let mut callback_mode_method = 0i64;
        let mut lib_entries: Vec<(String, Arc<GodotDoc>, GodotVal)> = Vec::new();

        for layer in &exp.layers {
            for (k, v) in &layer.props {
                match k.as_str() {
                    "autoplay" => autoplay_name = v.as_str().unwrap_or("").to_string(),
                    "speed_scale" => speed_scale = v.as_f32().unwrap_or(1.0),
                    "callback_mode_method" => {
                        callback_mode_method = v.as_i64().unwrap_or(0);
                    }
                    "root_node" => {
                        if let Some(rn) = v.as_node_path_full() {
                            let resolved_root = resolve_rel_node_path(&player_path, &rn);
                            parent_path = if resolved_root == "." {
                                String::new()
                            } else {
                                resolved_root
                            };
                        }
                    }
                    "libraries" => {
                        if let GodotVal::Dict(pairs) = v {
                            lib_entries.clear();
                            for (lk, lv) in pairs {
                                lib_entries.push((lk.clone(), layer.doc.clone(), lv.clone()));
                            }
                        }
                    }
                    _ if k.starts_with("libraries/") => {
                        let lib_name = k.trim_start_matches("libraries/");
                        lib_entries.push((lib_name.to_string(), layer.doc.clone(), v.clone()));
                    }
                    _ => {}
                }
            }
        }

        let deferred_method = callback_mode_method == 0;
        enum ClipSource {
            Sub(Arc<GodotDoc>, String),
            Root(Arc<GodotDoc>),
        }
        let push_lib_data = |lib_name: &str,
                             ldoc: &Arc<GodotDoc>,
                             apairs: &[(String, GodotVal)],
                             out: &mut Vec<(String, ClipSource)>| {
            for (aname, aval) in apairs {
                let full_name = if lib_name.is_empty() {
                    aname.clone()
                } else {
                    format!("{lib_name}/{aname}")
                };
                match aval {
                    GodotVal::SubId(aid) => {
                        out.push((full_name, ClipSource::Sub(ldoc.clone(), aid.clone())));
                    }
                    GodotVal::ExtId(eid) => {
                        if let Some((_, rp)) = ldoc.ext_resources.get(eid) {
                            if let Ok((_, ext_d)) = vfs.load_doc(rp) {
                                out.push((full_name, ClipSource::Root(Arc::new(ext_d))));
                            }
                        }
                    }
                    _ => {}
                }
            }
        };
        let mut collected_clips: Vec<(String, ClipSource)> = Vec::new();
        for (lib_name, ldoc, lval) in &lib_entries {
            match lval {
                GodotVal::SubId(sid) => {
                    if let Some(lsub) = ldoc.sub_resources.get(sid) {
                        if let Some(GodotVal::Dict(apairs)) = lsub.props.get("_data") {
                            push_lib_data(lib_name, ldoc, apairs, &mut collected_clips);
                        }
                    }
                }
                GodotVal::ExtId(eid) => {
                    if let Some((_, rp)) = ldoc.ext_resources.get(eid) {
                        if let Ok((_, ext_d)) = vfs.load_doc(rp) {
                            let arc_ed = Arc::new(ext_d);
                            if let Some(GodotVal::Dict(apairs)) = arc_ed.root_props.get("_data") {
                                push_lib_data(lib_name, &arc_ed, apairs, &mut collected_clips);
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        collected_clips.sort_by(|a, b| a.0.cmp(&b.0));

        for (anim_name, clip_src) in collected_clips {
            if !seen_player_anim.insert((player_path.clone(), anim_name.clone())) {
                continue;
            }
            let (adoc, anim_props) = match &clip_src {
                ClipSource::Sub(doc_ref, aid) => {
                    let Some(anim_sub) = doc_ref.sub_resources.get(aid) else {
                        continue;
                    };
                    (doc_ref, &anim_sub.props)
                }
                ClipSource::Root(doc_ref) => (doc_ref, &doc_ref.root_props),
            };
            let length = anim_props
                .get("length")
                .and_then(GodotVal::as_f32)
                .unwrap_or(0.0);
            let loop_mode = anim_props
                .get("loop_mode")
                .and_then(GodotVal::as_i64)
                .unwrap_or(0);
            let is_autoplay = !autoplay_name.is_empty() && anim_name == autoplay_name;

            // Gather track indices from `tracks/<idx>/...`
            let mut max_ti = None::<usize>;
            let mut track_props: BTreeMap<usize, BTreeMap<&str, &GodotVal>> = BTreeMap::new();
            for (k, v) in anim_props {
                if let Some(rest) = k.strip_prefix("tracks/") {
                    if let Some((is, subk)) = rest.split_once('/') {
                        if let Ok(ti) = is.parse::<usize>() {
                            max_ti = Some(max_ti.map_or(ti, |m| m.max(ti)));
                            track_props.entry(ti).or_default().insert(subk, v);
                        }
                    }
                }
            }
            let _ = max_ti;

            let mut tracks_out = Vec::new();
            let mut method_calls_out = Vec::new();
            let mut audio_calls_out = Vec::new();

            for (_, tmap) in track_props {
                let enabled = tmap
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                if !enabled {
                    continue;
                }
                let ttype = tmap.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let raw_path = tmap
                    .get("path")
                    .and_then(|v| v.as_node_path_full())
                    .unwrap_or_default();
                if ttype.is_empty() || raw_path.is_empty() {
                    continue;
                }
                let interp = tmap
                    .get("interp")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1) as i32;
                let loop_wrap = tmap
                    .get("loop_wrap")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);

                match ttype {
                    "position_3d" | "scale_3d" | "rotation_3d" => {
                        let Some(GodotVal::F32Array(packed)) = tmap.get("keys") else {
                            continue;
                        };
                        let (stride, width, prop_name) = match ttype {
                            "position_3d" => (5usize, 3i32, "position"),
                            "scale_3d" => (5usize, 3i32, "scale"),
                            _ => (6usize, 4i32, "rotation_quat"),
                        };
                        if packed.is_empty() || packed.len() % stride != 0 {
                            continue;
                        }
                        let kcnt = packed.len() / stride;
                        let mut times = Vec::with_capacity(kcnt);
                        let mut transitions = Vec::with_capacity(kcnt);
                        let mut values = Vec::with_capacity(kcnt * width as usize);
                        for ki in 0..kcnt {
                            let b = ki * stride;
                            times.push(packed[b]);
                            transitions.push(packed[b + 1]);
                            values.extend_from_slice(&packed[b + 2..b + 2 + width as usize]);
                        }
                        let target_path = resolve_rel_node_path(&parent_path, &raw_path);
                        if !target_path.is_empty() {
                            tracks_out.push(AutoplayTrack {
                                ttype: ttype.to_string(),
                                target_path,
                                property: prop_name.to_string(),
                                value_width: width,
                                interp_mode: interp,
                                times,
                                values,
                                update_mode: 0,
                                transitions,
                                loop_wrap,
                                clip_length: length,
                            });
                        }
                    }
                    "bezier" => {
                        let (node_part, prop) = split_node_and_subprop(&raw_path);
                        let prop_name = match prop {
                            "rotation:x" => "rotation_x",
                            "rotation:y" => "rotation_y",
                            "rotation:z" => "rotation_z",
                            _ => continue,
                        };
                        let Some(GodotVal::Dict(kdict)) = tmap.get("keys") else {
                            continue;
                        };
                        let Some(pts) = kdict
                            .iter()
                            .find(|(k, _)| k == "points")
                            .and_then(|(_, v)| match v {
                                GodotVal::F32Array(fs) => Some(fs.as_slice()),
                                _ => None,
                            })
                        else {
                            continue;
                        };
                        let btimes = kdict
                            .iter()
                            .find(|(k, _)| k == "times")
                            .and_then(|(_, v)| match v {
                                GodotVal::F32Array(fs) => Some(fs.as_slice()),
                                _ => None,
                            });
                        let (times, values) = if let Some(bt) = btimes.filter(|bt| !bt.is_empty() && pts.len() == bt.len() * 5) {
                            let mut vals = Vec::with_capacity(pts.len());
                            vals.extend_from_slice(pts);
                            (bt.to_vec(), vals)
                        } else if !pts.is_empty() && pts.len() % 6 == 0 {
                            let kcnt = pts.len() / 6;
                            let mut tvec = Vec::with_capacity(kcnt);
                            let mut vals = Vec::with_capacity(kcnt * 5);
                            for ki in 0..kcnt {
                                let b = ki * 6;
                                tvec.push(pts[b]);
                                vals.extend_from_slice(&pts[b + 1..b + 6]);
                            }
                            (tvec, vals)
                        } else {
                            continue;
                        };
                        let target_path = resolve_rel_node_path(&parent_path, node_part);
                        if !target_path.is_empty() {
                            tracks_out.push(AutoplayTrack {
                                ttype: "bezier".into(),
                                target_path,
                                property: prop_name.into(),
                                value_width: 5,
                                interp_mode: 1,
                                times,
                                values,
                                update_mode: 0,
                                transitions: Vec::new(),
                                loop_wrap,
                                clip_length: length,
                            });
                        }
                    }
                    "value" => {
                        let (node_part, prop) = split_node_and_subprop(&raw_path);
                        let Some((mut prop_name, mut width)) = supported_anim_value_prop(prop) else {
                            continue;
                        };
                        let Some(GodotVal::Dict(kdict)) = tmap.get("keys") else {
                            continue;
                        };
                        let times: Vec<f32> = kdict
                            .iter()
                            .find(|(k, _)| k == "times")
                            .and_then(|(_, v)| match v {
                                GodotVal::F32Array(fs) => Some(fs.clone()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let transitions: Vec<f32> = kdict
                            .iter()
                            .find(|(k, _)| k == "transitions")
                            .and_then(|(_, v)| match v {
                                GodotVal::F32Array(fs) => Some(fs.clone()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let update = kdict
                            .iter()
                            .find(|(k, _)| k == "update")
                            .and_then(|(_, v)| v.as_i64())
                            .unwrap_or(0) as i32;
                        let val_items: Vec<Vec<f32>> = kdict
                            .iter()
                            .find(|(k, _)| k == "values")
                            .and_then(|(_, v)| match v {
                                GodotVal::Array { items, .. } => items
                                    .iter()
                                    .map(godot_val_to_anim_components)
                                    .collect::<Option<Vec<_>>>(),
                                _ => None,
                            })
                            .unwrap_or_default();
                        if times.is_empty() || val_items.len() != times.len() {
                            continue;
                        }
                        if prop_name == "position" && val_items.iter().all(|v| v.len() == 2) {
                            prop_name = "ui_position";
                            width = 2;
                        }
                        let mut adapted_items = val_items;
                        if prop_name == "scale" && adapted_items.iter().all(|v| v.len() == 2) {
                            for v in &mut adapted_items {
                                v.push(1.0);
                            }
                        }
                        if prop_name == "rotation_euler"
                            && adapted_items.iter().all(|v| !v.is_empty() && v.len() < 3)
                        {
                            prop_name = "rotation_z";
                            width = 1;
                        }
                        let mut flat = Vec::with_capacity(times.len() * width as usize);
                        let mut ok = true;
                        for v in &adapted_items {
                            if v.len() < width as usize {
                                ok = false;
                                break;
                            }
                            flat.extend_from_slice(&v[..width as usize]);
                        }
                        if !ok || (!transitions.is_empty() && transitions.len() != times.len()) {
                            continue;
                        }
                        let target_path = resolve_rel_node_path(&parent_path, node_part);
                        if !target_path.is_empty() {
                            tracks_out.push(AutoplayTrack {
                                ttype: "value".into(),
                                target_path,
                                property: prop_name.into(),
                                value_width: width,
                                interp_mode: interp,
                                times,
                                values: flat,
                                update_mode: update,
                                transitions,
                                loop_wrap,
                                clip_length: length,
                            });
                        }
                    }
                    "method" => {
                        let Some(GodotVal::Dict(kdict)) = tmap.get("keys") else {
                            continue;
                        };
                        let times: Vec<f32> = kdict
                            .iter()
                            .find(|(k, _)| k == "times")
                            .and_then(|(_, v)| match v {
                                GodotVal::F32Array(fs) => Some(fs.clone()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let val_items = kdict
                            .iter()
                            .find(|(k, _)| k == "values")
                            .and_then(|(_, v)| match v {
                                GodotVal::Array { items, .. } => Some(items.as_slice()),
                                _ => None,
                            })
                            .unwrap_or(&[]);
                        if times.is_empty() || val_items.len() != times.len() {
                            continue;
                        }
                        let target_path = resolve_rel_node_path(&parent_path, &raw_path);
                        if target_path.is_empty() {
                            continue;
                        }
                        for (ki, tm) in times.iter().enumerate() {
                            if let GodotVal::Dict(mpairs) = &val_items[ki] {
                                let mname = mpairs
                                    .iter()
                                    .find(|(k, _)| k == "method")
                                    .and_then(|(_, v)| v.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();
                                if mname.is_empty() {
                                    continue;
                                }
                                let args_val = mpairs
                                    .iter()
                                    .find(|(k, _)| k == "args")
                                    .and_then(|(_, v)| match v {
                                        GodotVal::Array { items, .. } => items
                                            .iter()
                                            .map(godot_val_to_scene_val)
                                            .collect::<Option<Vec<_>>>(),
                                        _ => None,
                                    });
                                method_calls_out.push(AutoplayMethodCall {
                                    target_path: target_path.clone(),
                                    time: *tm,
                                    method: mname,
                                    args_raw: "[]".into(),
                                    deferred: deferred_method,
                                    arguments: args_val.or_else(|| Some(Vec::new())),
                                });
                            }
                        }
                    }
                    "audio" => {
                        let Some(GodotVal::Dict(kdict)) = tmap.get("keys") else {
                            continue;
                        };
                        let times: Vec<f32> = kdict
                            .iter()
                            .find(|(k, _)| k == "times")
                            .and_then(|(_, v)| match v {
                                GodotVal::F32Array(fs) => Some(fs.clone()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let clips = kdict
                            .iter()
                            .find(|(k, _)| k == "clips")
                            .and_then(|(_, v)| match v {
                                GodotVal::Array { items, .. } => Some(items.as_slice()),
                                _ => None,
                            })
                            .unwrap_or(&[]);
                        if times.is_empty() || clips.is_empty() {
                            continue;
                        }
                        let target_path = resolve_rel_node_path(&parent_path, &raw_path);
                        if target_path.is_empty() {
                            continue;
                        }
                        for (ki, tm) in times.iter().enumerate() {
                            let clip_val = if clips.len() == 1 { &clips[0] } else if ki < clips.len() { &clips[ki] } else { continue };
                            if let GodotVal::Dict(cpairs) = clip_val {
                                let stream_id = cpairs
                                    .iter()
                                    .find(|(k, _)| k == "stream")
                                    .map(|(_, v)| v);
                                let stream_path = match stream_id {
                                    Some(GodotVal::ExtId(eid)) => adoc
                                        .ext_resources
                                        .get(eid)
                                        .map(|(_, p)| normalize_res_rel(p))
                                        .unwrap_or_default(),
                                    Some(GodotVal::Str(s)) => normalize_res_rel(s),
                                    _ => String::new(),
                                };
                                if stream_path.is_empty() {
                                    continue;
                                }
                                let start_off = cpairs
                                    .iter()
                                    .find(|(k, _)| k == "start_offset")
                                    .and_then(|(_, v)| v.as_f32())
                                    .unwrap_or(0.0);
                                let end_off = cpairs
                                    .iter()
                                    .find(|(k, _)| k == "end_offset")
                                    .and_then(|(_, v)| v.as_f32())
                                    .unwrap_or(0.0);
                                audio_calls_out.push(AutoplayAudioCall {
                                    target_path: target_path.clone(),
                                    time: *tm,
                                    stream_path,
                                    start_offset: start_off,
                                    end_offset: end_off,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }

            tracks_out.sort_by(|a, b| (&a.target_path, &a.property).cmp(&(&b.target_path, &b.property)));
            method_calls_out.sort_by(|a, b| a.time.total_cmp(&b.time));
            audio_calls_out.sort_by(|a, b| a.time.total_cmp(&b.time));

            animations.push(AutoplayAnimation {
                player_path: player_path.clone(),
                animation_name: anim_name,
                speed_scale,
                loop_anim: loop_mode != 0,
                length,
                autoplay: is_autoplay,
                tracks: tracks_out,
                method_calls: method_calls_out,
                audio_calls: audio_calls_out,
            });
        }
    }

    AutoplaySet { animations }
}

struct BinW(Vec<u8>);

impl BinW {
    fn new() -> Self {
        Self(Vec::with_capacity(4096))
    }
    fn write_u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn write_bool(&mut self, v: bool) {
        self.write_u8(if v { 1 } else { 0 });
    }
    fn write_u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn write_i32(&mut self, v: i32) {
        self.write_u32(v as u32);
    }
    fn write_i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn write_f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_bits().to_be_bytes());
    }
    fn write_f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_bits().to_be_bytes());
    }
    fn write_vec2(&mut self, v: &[f32; 2]) {
        self.write_f32(v[0]);
        self.write_f32(v[1]);
    }
    fn write_vec3(&mut self, v: &[f32; 3]) {
        self.write_f32(v[0]);
        self.write_f32(v[1]);
        self.write_f32(v[2]);
    }
    fn write_vec4(&mut self, v: &[f32; 4]) {
        self.write_f32(v[0]);
        self.write_f32(v[1]);
        self.write_f32(v[2]);
        self.write_f32(v[3]);
    }
    fn write_f32_slice(&mut self, s: &[f32]) {
        for &v in s {
            self.write_f32(v);
        }
    }
    fn write_f32_vec(&mut self, s: &[f32]) {
        self.write_u32(s.len() as u32);
        self.write_f32_slice(s);
    }
    fn write_i32_vec(&mut self, s: &[i32]) {
        self.write_u32(s.len() as u32);
        for &v in s {
            self.write_i32(v);
        }
    }
    fn write_str(&mut self, s: &str) {
        self.write_u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn write_str_vec(&mut self, v: &[String]) {
        self.write_u32(v.len() as u32);
        for s in v {
            self.write_str(s);
        }
    }
    fn write_scene_val(&mut self, sv: &SceneVal) {
        match sv {
            SceneVal::Bool(b) => {
                self.write_u8(0);
                self.write_bool(*b);
            }
            SceneVal::I32(i) => {
                self.write_u8(1);
                self.write_i32(*i);
            }
            SceneVal::F32(f) => {
                self.write_u8(2);
                self.write_f32(*f);
            }
            SceneVal::Str(s) => {
                self.write_u8(3);
                self.write_str(s);
            }
            SceneVal::Vec2(v) => {
                self.write_u8(4);
                self.write_vec2(v);
            }
            SceneVal::Vec3(v) => {
                self.write_u8(5);
                self.write_vec3(v);
            }
            SceneVal::I64(i) => {
                self.write_u8(6);
                self.write_i64(*i);
            }
            SceneVal::F64(f) => {
                self.write_u8(7);
                self.write_f64(*f);
            }
        }
    }
    fn write_binding(&mut self, b: &LayoutBinding) {
        self.write_str(&b.field);
        self.write_str(&b.kind);
        self.write_str_vec(&b.string_values);
        self.write_f32_vec(&b.float_values);
        self.write_i32_vec(&b.int_values);
        self.write_vec3(&b.vec3_value);
        self.write_f32(b.float_value);
        self.write_i32(b.int_value);
        self.write_bool(b.bool_value);
    }
}

/// Serializes a `SceneLayout` to the exact big-endian `OBL1` binary format parsed by `layout_loader.cpp`.
fn serialize_obl1(layout: &SceneLayout) -> Vec<u8> {
    let mut w = BinW::new();
    w.0.extend_from_slice(b"OBL1");
    w.write_u32(1);
    w.write_str(&layout.prefab_name);

    // Camera
    w.write_bool(layout.camera.has_transform);
    w.write_f32_slice(&layout.camera.transform);
    w.write_f32(layout.camera.fov_degrees);
    w.write_f32(layout.camera.near_clip);
    w.write_f32(layout.camera.far_clip);
    w.write_u32(layout.camera.cull_mask);
    w.write_f32(layout.camera.lerp_duration);
    w.write_bool(layout.camera.pan_sound_enabled);

    // Shakers
    w.write_f32(layout.shakers.camera_intensity);
    w.write_f32(layout.shakers.camera_duration);
    w.write_f32(layout.shakers.text_delay);
    w.write_f32(layout.shakers.text_offset1);
    w.write_f32(layout.shakers.text_offset2);
    w.write_f32(layout.shakers.shotgun_delay);
    w.write_f32(layout.shakers.shotgun_offset1);
    w.write_f32(layout.shakers.shotgun_offset2);

    // Camera sockets
    w.write_u32(layout.camera_sockets.len() as u32);
    for s in &layout.camera_sockets {
        w.write_str(&s.socket_name);
        w.write_vec3(&s.pos);
        w.write_vec3(&s.rot_degrees);
        w.write_f32(s.fov_degrees);
    }

    // Particles
    w.write_u32(layout.particles.len() as u32);
    for p in &layout.particles {
        w.write_str(&p.path);
        w.write_str(&p.data);
    }

    // MeshRender
    w.write_u32(layout.mesh_render.len() as u32);
    for m in &layout.mesh_render {
        w.write_str(&m.path);
        w.write_i32(m.cull_mode);
        w.write_i32(m.shading_mode);
        w.write_i32(m.texture_filter);
        w.write_i32(m.material_transparency);
        w.write_f32(m.transparency);
    }

    // Environments
    w.write_u32(layout.environments.len() as u32);
    for e in &layout.environments {
        w.write_str(&e.path);
        w.write_bool(e.enabled);
        w.write_f32(e.brightness);
        w.write_f32(e.contrast);
        w.write_f32(e.saturation);
        w.write_i32(e.background_mode);
        w.write_str(&e.sky_texture);
        w.write_f32(e.sky_energy);
        w.write_vec3(&e.sky_rotation);
        w.write_f32_slice(&e.background);
        w.write_f32_slice(&e.ambient_color);
        w.write_f32(e.ambient_energy);
        w.write_f32(e.exposure);
        w.write_i32(e.tonemap_mode);
        w.write_bool(e.fog_enabled);
        w.write_f32(e.fog_density);
        w.write_f32(e.fog_energy);
        w.write_f32(e.fog_height);
        w.write_f32(e.fog_height_density);
        w.write_f32_slice(&e.fog_color);
    }

    // Signal connections
    w.write_u32(layout.signal_connections.len() as u32);
    for c in &layout.signal_connections {
        w.write_str(&c.source_path);
        w.write_str(&c.target_path);
        w.write_str(&c.signal);
        w.write_str(&c.method);
        w.write_u32(c.emitted_arguments);
        w.write_u32(c.unbind_arguments);
        w.write_bool(c.once);
        w.write_bool(c.deferred);
        w.write_u32(c.bound_arguments.len() as u32);
        for ba in &c.bound_arguments {
            w.write_scene_val(ba);
        }
    }

    // Child orders
    w.write_u32(layout.child_orders.len() as u32);
    for o in &layout.child_orders {
        w.write_str(&o.parent);
        w.write_str_vec(&o.names);
    }

    // Surfaces
    w.write_u32(layout.surfaces.len() as u32);
    for s in &layout.surfaces {
        w.write_str(&s.path);
        w.write_str(&s.owner);
        w.write_i32(s.index);
    }

    // Materials
    w.write_u32(layout.materials.len() as u32);
    for m in &layout.materials {
        w.write_str(&m.id);
        w.write_str(&m.texture);
        w.write_vec4(&m.albedo);
        w.write_vec4(&m.emission);
        w.write_bool(m.emission_enabled);
        w.write_f32(m.energy);
        w.write_f32(m.metallic);
        w.write_f32(m.roughness);
        w.write_i32(m.transparency);
        w.write_i32(m.depth_draw_mode);
    }

    // Material links
    w.write_u32(layout.material_links.len() as u32);
    for l in &layout.material_links {
        w.write_str(&l.path);
        w.write_str(&l.material);
        w.write_bool(l.override_all);
    }

    // Generic nodes
    w.write_u32(layout.generic_nodes.len() as u32);
    for g in &layout.generic_nodes {
        w.write_str(&g.path);
        w.write_str(&g.ntype);
        w.write_bool(g.visible);
    }

    // UI nodes
    w.write_u32(layout.ui_nodes.len() as u32);
    for u in &layout.ui_nodes {
        w.write_bool(u.authored_layout);
        w.write_vec4(&u.anchors);
        w.write_vec4(&u.offsets);
        w.write_i32(u.grow_h);
        w.write_i32(u.grow_v);
        w.write_u32(u.minimum_by_locale.len() as u32);
        for (lk, lv) in &u.minimum_by_locale {
            w.write_str(lk);
            w.write_vec2(lv);
        }
        w.write_str(&u.path);
        w.write_str(&u.ntype);
        w.write_bool(u.visible);
        w.write_f32(u.left);
        w.write_f32(u.top);
        w.write_f32(u.right);
        w.write_f32(u.bottom);
        w.write_vec2(&u.scale);
        w.write_vec2(&u.pivot);
        w.write_f32(u.rotation);
        w.write_vec4(&u.modulate);
        w.write_vec4(&u.self_modulate);
        w.write_vec4(&u.color);
        w.write_vec4(&u.font_color);
        w.write_i32(u.font_size);
        w.write_i32(u.horizontal_alignment);
        w.write_i32(u.vertical_alignment);
        w.write_i32(u.z_index);
        w.write_i32(u.mouse_filter);
        w.write_i32(u.focus_mode);
        w.write_bool(u.disabled);
        w.write_i32(u.max_lines_visible);
        w.write_i32(u.visible_characters);
        w.write_f32(u.visible_ratio);
        w.write_vec4(&u.patch_margins);
        w.write_f32(u.patch_scale);
        w.write_bool(u.patch_draw_center);
        w.write_str(&u.font_resource_path);
        w.write_str(&u.texture_path);
        w.write_str(&u.text);
    }

    // Managers
    w.write_u32(layout.managers.len() as u32);
    for m in &layout.managers {
        w.write_str(&m.path);
        w.write_str(&m.ntype);
        w.write_str(&m.script_path);
        w.write_u32(m.bindings.len() as u32);
        for b in &m.bindings {
            w.write_binding(b);
        }
    }

    // Resources
    w.write_u32(layout.resources.len() as u32);
    for r in &layout.resources {
        w.write_str(&r.id);
        w.write_str(&r.script_path);
        w.write_u32(r.props.len() as u32);
        for p in &r.props {
            w.write_binding(p);
        }
    }

    // Speakers
    w.write_u32(layout.speakers.len() as u32);
    for s in &layout.speakers {
        w.write_str(&s.path);
        w.write_str(&s.stream_path);
        w.write_f32(s.volume_db);
        w.write_f32(s.pitch_scale);
        w.write_str(&s.bus);
        w.write_bool(s.autoplay);
        w.write_bool(s.looping);
        w.write_i32(s.max_polyphony);
    }

    // Audio buses
    w.write_u32(layout.audio_buses.len() as u32);
    for b in &layout.audio_buses {
        w.write_str(&b.name);
        w.write_str(&b.send);
        w.write_f32(b.volume_db);
        w.write_bool(b.mute);
    }

    // Audio low pass
    w.write_u32(layout.audio_low_pass.len() as u32);
    for lp in &layout.audio_low_pass {
        w.write_i32(lp.bus);
        w.write_i32(lp.slot);
        w.write_f32(lp.cutoff_hz);
        w.write_f32(lp.resonance);
        w.write_bool(lp.enabled);
    }

    // Audio server properties
    w.write_u32(layout.audio_server_properties.len() as u32);
    for p in &layout.audio_server_properties {
        w.write_str(&p.name);
        w.write_str(&p.class_name);
        w.write_str(&p.hint_string);
        w.write_i32(p.vtype);
        w.write_i32(p.hint);
        w.write_i32(p.usage);
    }

    // Project settings
    w.write_u32(layout.project_settings.len() as u32);
    for (k, v) in &layout.project_settings {
        w.write_str(k);
        w.write_scene_val(v);
    }

    // Colliders
    w.write_u32(layout.colliders.len() as u32);
    for c in &layout.colliders {
        w.write_str(&c.body_path);
        w.write_str(&c.shape_path);
        w.write_i32(c.kind);
        w.write_f32_slice(&c.transform);
        w.write_vec3(&c.size);
        w.write_f32(c.radius);
        w.write_f32(c.height);
        w.write_f32_vec(&c.triangles);
    }

    // Physics states
    w.write_u32(layout.physics_states.len() as u32);
    for ps in &layout.physics_states {
        w.write_str(&ps.path);
        w.write_u32(ps.layer);
        w.write_u32(ps.mask);
        w.write_bool(ps.disabled);
    }

    // Music tracks
    w.write_u32(layout.music_tracks.len() as u32);
    for t in &layout.music_tracks {
        w.write_str(&t.track_name);
        w.write_str(&t.audio_path);
        w.write_str(&t.audio_second_loop_path);
        w.write_i32(t.batch_index);
        w.write_f32(t.default_low_pass_hz);
        w.write_f32(t.bpm_increment);
    }

    // Node3Ds
    w.write_u32(layout.nodes.len() as u32);
    for n in &layout.nodes {
        w.write_str(&n.path);
        w.write_str(&n.ntype);
        w.write_str(&n.text);
        w.write_str(&n.font_resource_path);
        w.write_vec4(&n.modulate);
        w.write_vec4(&n.font_color);
        w.write_i32(n.font_size);
        w.write_f32(n.pixel_size);
        w.write_i32(n.horizontal_alignment);
        w.write_i32(n.vertical_alignment);
        w.write_f32(n.line_spacing);
        w.write_bool(n.shaded);
        w.write_bool(n.no_depth_test);
        w.write_f32(n.transparency);
        w.write_bool(n.visible);
        w.write_f32_slice(&n.transform);
    }

    // Instances
    w.write_u32(layout.instances.len() as u32);
    for inst in &layout.instances {
        w.write_str(&inst.path);
        w.write_str(&inst.mesh_file);
        w.write_str(&inst.override_texture);
        w.write_i32(inst.blend_mode);
        w.write_u32(inst.layers);
        w.write_bool(inst.visible);
        w.write_f32(inst.visibility_range_end);
        w.write_f32_slice(&inst.transform);
    }

    // Lights
    w.write_u32(layout.lights.len() as u32);
    for l in &layout.lights {
        w.write_str(&l.path);
        w.write_vec3(&l.position);
        w.write_vec3(&l.color);
        w.write_f32(l.energy);
        w.write_f32(l.range);
        w.write_f32(l.attenuation);
        w.write_bool(l.visible);
        w.write_u32(l.cull_mask);
        w.write_bool(l.negative);
        w.write_bool(l.shadow);
        w.write_bool(l.directional);
        w.write_vec3(&l.direction);
    }

    // Skins
    w.write_u32(layout.skins.len() as u32);
    for s in &layout.skins {
        w.write_str(&s.path);
        w.write_str(&s.file);
        w.write_str(&s.skeleton);
        w.write_u32(s.binds.len() as u32);
        for b in &s.binds {
            w.write_str(&b.bone);
            w.write_f32_slice(&b.transform);
        }
    }

    // Bone attachments
    w.write_u32(layout.bone_attachments.len() as u32);
    for a in &layout.bone_attachments {
        w.write_str(&a.path);
        w.write_str(&a.skeleton);
        w.write_str(&a.bone);
    }

    // Bone poses
    w.write_u32(layout.bone_poses.len() as u32);
    for p in &layout.bone_poses {
        w.write_str(&p.skeleton);
        w.write_str(&p.bone);
        w.write_f32_slice(&p.transform);
    }

    w.0
}

/// Serializes an `AutoplaySet` to the exact big-endian `OBA1` binary format parsed by `autoplay_loader.cpp`.
fn serialize_oba1(set: &AutoplaySet) -> Vec<u8> {
    let mut w = BinW::new();
    w.0.extend_from_slice(b"OBA1");
    w.write_u32(1);
    w.write_u32(set.animations.len() as u32);
    for a in &set.animations {
        w.write_str(&a.player_path);
        w.write_str(&a.animation_name);
        w.write_f32(a.speed_scale);
        w.write_bool(a.loop_anim);
        w.write_f32(a.length);
        w.write_bool(a.autoplay);
        w.write_u32(a.tracks.len() as u32);
        for t in &a.tracks {
            w.write_str(&t.ttype);
            w.write_str(&t.target_path);
            w.write_str(&t.property);
            w.write_i32(t.value_width);
            w.write_i32(t.interp_mode);
            w.write_f32_vec(&t.times);
            w.write_f32_vec(&t.values);
            w.write_i32(t.update_mode);
            w.write_f32_vec(&t.transitions);
            w.write_bool(t.loop_wrap);
            w.write_f32(t.clip_length);
        }
        w.write_u32(a.method_calls.len() as u32);
        for c in &a.method_calls {
            w.write_str(&c.target_path);
            w.write_f32(c.time);
            w.write_str(&c.method);
            w.write_str(&c.args_raw);
            w.write_bool(c.deferred);
            w.write_bool(c.arguments.is_some());
            if let Some(ref args) = c.arguments {
                w.write_u32(args.len() as u32);
                for arg in args {
                    w.write_scene_val(arg);
                }
            }
        }
        w.write_u32(a.audio_calls.len() as u32);
        for c in &a.audio_calls {
            w.write_str(&c.target_path);
            w.write_f32(c.time);
            w.write_str(&c.stream_path);
            w.write_f32(c.start_offset);
            w.write_f32(c.end_offset);
        }
    }
    w.0
}

// ============================================================================
// Section 8B.4: Dynamic `fonts.pack`, 8-Bucket Sorter & Full Asset Orchestration
// ============================================================================

fn parse_brloc1_entries(raw: &[u8]) -> Option<HashMap<String, String>> {
    if raw.len() < 10 || &raw[0..6] != b"BRLOC1" {
        return None;
    }
    let count = u32::from_le_bytes(raw[6..10].try_into().ok()?) as usize;
    let mut pos = 10usize;
    let mut out = HashMap::with_capacity(count);
    for _ in 0..count {
        if pos + 4 > raw.len() {
            break;
        }
        let kl = u32::from_le_bytes(raw[pos..pos + 4].try_into().ok()?) as usize;
        pos += 4;
        if pos + kl + 4 > raw.len() {
            break;
        }
        let key = String::from_utf8_lossy(&raw[pos..pos + kl]).into_owned();
        pos += kl;
        let vl = u32::from_le_bytes(raw[pos..pos + 4].try_into().ok()?) as usize;
        pos += 4;
        if pos + vl > raw.len() {
            break;
        }
        let val = String::from_utf8_lossy(&raw[pos..pos + vl]).into_owned();
        pos += vl;
        out.insert(key, val);
    }
    Some(out)
}

fn scene_bucket_for_layout_name(layout_name: &str) -> u8 {
    if layout_name == "menu.layout" {
        0
    } else if layout_name == "main.layout" {
        1
    } else if layout_name == "prefab_shell.layout" || layout_name.starts_with("prefab_item_") {
        2
    } else if layout_name == "mp_lobby.layout" {
        3
    } else if layout_name == "mp_main.layout" {
        4
    } else if layout_name == "prefab_user_instance_main_1.layout"
        || layout_name == "prefab_main_hand_instance_scene.layout"
        || layout_name.starts_with("prefab_mp_")
        || layout_name == "prefab_single_shell_instance.layout"
        || layout_name == "prefab_blood_instance.layout"
        || layout_name == "prefab_smoke_instance.layout"
        || layout_name == "prefab_machine_item_remover.layout"
        || layout_name == "prefab_lobby_result.layout"
        || layout_name.starts_with("prefab_custom_")
    {
        5
    } else if matches!(layout_name, "heaven.layout" | "death.layout" | "win.layout") {
        6
    } else {
        7
    }
}

fn main_layout_phase_for_path(node_path: &str) -> u8 {
    let top = node_path.split('/').next().unwrap_or("");
    if matches!(
        top,
        "restroom_CLUB"
            | "intro parent"
            | "Camera"
            | "WorldEnvironment"
            | "main"
            | "standalone managers"
            | "light parent"
            | "bracket selection 3d_waiver"
    ) {
        0
    } else if matches!(
        top,
        "backroom main parent"
            | "backroom visual parent"
            | "backroom blockout6"
            | "backroom upper cables1"
            | "smoking dude"
    ) {
        1
    } else if matches!(
        top,
        "player vehicle parent" | "player vehicle backdrop parent"
    ) {
        3
    } else {
        2
    }
}

fn extract_mesh_texture_stem(mesh_bytes: &[u8]) -> Option<String> {
    if mesh_bytes.len() < 32 {
        return None;
    }
    let vc = u32::from_be_bytes(mesh_bytes[0..4].try_into().ok()?) as usize;
    let ic = u32::from_be_bytes(mesh_bytes[4..8].try_into().ok()?) as usize;
    let end = 32 + vc * 36 + ic * 2;
    if end >= mesh_bytes.len() {
        return None;
    }
    let tail = &mesh_bytes[end..];
    let nul = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
    let s = std::str::from_utf8(&tail[..nul]).ok()?.trim();
    if s.is_empty() {
        return None;
    }
    Path::new(&s.replace('\\', "/"))
        .file_stem()
        .and_then(|x| x.to_str())
        .map(|x| x.to_ascii_lowercase())
}

struct BucketRanks {
    meshes: HashMap<String, (u8, u8)>,
    skins: HashMap<String, (u8, u8)>,
    textures: HashMap<String, (u8, u8)>,
    fonts: HashMap<String, (u8, u8)>,
}

fn classify_buckshot_buckets(
    layouts: &[(String, &SceneLayout)],
    meshes: &HashMap<String, Vec<u8>>,
    tex_planner: &TexturePlanner,
) -> BucketRanks {
    let mut mesh_b: HashMap<String, (u8, u8)> = HashMap::new();
    let mut skin_b: HashMap<String, (u8, u8)> = HashMap::new();
    let mut tex_b: HashMap<String, (u8, u8)> = HashMap::new();
    let mut font_b: HashMap<String, (u8, u8)> = HashMap::new();

    fn record(tbl: &mut HashMap<String, (u8, u8)>, key: String, rank: (u8, u8)) {
        tbl.entry(key)
            .and_modify(|e| {
                if rank < *e {
                    *e = rank;
                }
            })
            .or_insert(rank);
    }

    fn tex_stem(s: &str) -> Option<String> {
        let norm = s.replace('\\', "/");
        Path::new(&norm)
            .file_stem()
            .and_then(|x| x.to_str())
            .filter(|x| !x.is_empty())
            .map(|x| x.to_ascii_lowercase())
    }

    // Seed hardcoded C++ engine texture stems so runtime UI/VFX lookups never fail
    for (stem, rank) in [
        ("364f98b678c386f0", (1u8, 0u8)),
        ("d0ec31301517502e", (0, 0)),
        ("fbce695c6d225f67", (0, 0)),
        ("lobby-noise", (3, 0)),
        ("checkmark_active", (0, 0)),
        ("checkmark_active2", (0, 0)),
        ("checkmark_inactive", (0, 0)),
        ("ratchet 1080 posterized", (0, 0)),
        ("stars", (6, 0)),
        ("active device_controller", (0, 0)),
        ("active device_mouse", (0, 0)),
        ("crt icon_friends", (3, 0)),
        ("crt icon_global overview", (3, 0)),
        ("crt icon_line", (3, 0)),
        ("crt icon_player stats", (3, 0)),
        ("bracket selection menu_volume5", (0, 0)),
        ("bracket selection menu_windowed mode2", (0, 0)),
        ("bracket selection_square2", (1, 0)),
        ("bracket selection_square3", (1, 0)),
        ("bracket selection_wide1", (1, 0)),
        ("cr white 1024", (0, 0)),
        ("white", (0, 0)),
        ("black", (0, 0)),
        ("icon1", (0, 0)),
        ("wall", (0, 0)),
        ("title-logo", (0, 0)),
        ("mp_avatar_head_2", (3, 0)),
        ("mp_avatar_head_3", (3, 0)),
        ("mp_avatar_head_4", (3, 0)),
    ] {
        record(&mut tex_b, stem.into(), rank);
    }
    let _ = &tex_planner.hash_to_stem;

    for (layout_name, layout) in layouts {
        let bucket = scene_bucket_for_layout_name(layout_name);
        let is_main = layout_name == "main.layout";
        let rank_for = |node_path: &str| -> (u8, u8) {
            if is_main {
                (bucket, main_layout_phase_for_path(node_path))
            } else {
                (bucket, 0)
            }
        };

        for inst in &layout.instances {
            let r = rank_for(&inst.path);
            let mlow = inst.mesh_file.to_ascii_lowercase();
            record(&mut mesh_b, mlow.clone(), r);
            if let Some(mbytes) = meshes.get(&inst.mesh_file) {
                if let Some(ts) = extract_mesh_texture_stem(mbytes) {
                    record(&mut tex_b, ts, r);
                }
            }
            if !inst.override_texture.is_empty() {
                if let Some(ts) = tex_stem(&inst.override_texture) {
                    record(&mut tex_b, ts, r);
                }
            }
        }
        for sk in &layout.skins {
            let r = if is_main { (bucket, 2) } else { (bucket, 0) };
            record(&mut skin_b, sk.file.to_ascii_lowercase(), r);
        }
        for mat in &layout.materials {
            if !mat.texture.is_empty() {
                let r = if is_main { (bucket, 2) } else { (bucket, 0) };
                if let Some(ts) = tex_stem(&mat.texture) {
                    record(&mut tex_b, ts, r);
                }
            }
        }
        for p in &layout.particles {
            let r = rank_for(&p.path);
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&p.data) {
                if let Some(t) = val.get("texture").and_then(|v| v.as_str()) {
                    if let Some(ts) = tex_stem(t) {
                        record(&mut tex_b, ts, r);
                    }
                }
            }
        }
        for env in &layout.environments {
            if !env.sky_texture.is_empty() && env.sky_texture != "@source_mp_sky" {
                if let Some(ts) = tex_stem(&env.sky_texture) {
                    record(&mut tex_b, ts, (bucket, 0));
                }
            }
        }
        for u in &layout.ui_nodes {
            let r = rank_for(&u.path);
            if !u.texture_path.is_empty() {
                if let Some(ts) = tex_stem(&u.texture_path) {
                    record(&mut tex_b, ts, r);
                }
                if let Some(bmp) = tex_planner.res_to_bmp.get(&u.texture_path.to_ascii_lowercase()) {
                    if let Some(hs) = tex_stem(bmp) {
                        record(&mut tex_b, hs, r);
                    }
                }
            }
            if !u.font_resource_path.is_empty() && u.font_size > 0 {
                let fk = sanitize_font_key(&u.font_resource_path, u.font_size as u32).to_ascii_lowercase();
                record(&mut font_b, fk, r);
            }
        }
        for n3 in &layout.nodes {
            let r = rank_for(&n3.path);
            if n3.ntype == "Label3D" && !n3.font_resource_path.is_empty() && n3.font_size > 0 {
                let fk = sanitize_font_key(&n3.font_resource_path, n3.font_size as u32).to_ascii_lowercase();
                record(&mut font_b, fk, r);
            }
        }
        let scan_binding = |b: &LayoutBinding, r: (u8, u8), tex_b: &mut HashMap<String, (u8, u8)>| {
            let is_tex = b.kind == "texture" || b.kind == "texture_array";
            let is_str = b.kind == "string" || b.kind == "str_array";
            if !is_tex && !is_str {
                return;
            }
            for s in &b.string_values {
                let low = s.to_ascii_lowercase();
                if is_str
                    && !(low.ends_with(".png")
                        || low.ends_with(".bmp")
                        || low.ends_with(".tga")
                        || low.ends_with(".jpg")
                        || low.ends_with(".jpeg")
                        || low.ends_with(".gxt")
                        || low.ends_with(".ctex"))
                {
                    continue;
                }
                if let Some(ts) = tex_stem(s) {
                    record(tex_b, ts, r);
                }
                if let Some(bmp) = tex_planner.res_to_bmp.get(&normalize_res_rel(s).to_ascii_lowercase()) {
                    if let Some(hs) = tex_stem(bmp) {
                        record(tex_b, hs, r);
                    }
                }
            }
        };
        for mgr in &layout.managers {
            let r = if is_main { (bucket, 2) } else { (bucket, 0) };
            for b in &mgr.bindings {
                scan_binding(b, r, &mut tex_b);
            }
        }
        for res in &layout.resources {
            let r = if is_main { (bucket, 2) } else { (bucket, 0) };
            for b in &res.props {
                scan_binding(b, r, &mut tex_b);
            }
        }
    }

    BucketRanks {
        meshes: mesh_b,
        skins: skin_b,
        textures: tex_b,
        fonts: font_b,
    }
}

fn build_fonts_pack_from_layouts(
    vfs: &BuckshotVfs,
    shaper: &FontShaperCache,
    layouts: &[&SceneLayout],
    loc_tables: &BTreeMap<String, HashMap<String, String>>,
    font_ranks: &HashMap<String, (u8, u8)>,
    ctx: &BuildContext<'_>,
) -> Result<(Vec<u8>, Option<Vec<u8>>, usize)> {
    let mut base_chars: BTreeSet<char> = (32u32..=126u32)
        .chain(160u32..=255u32)
        .chain(0x0400u32..=0x04FFu32)
        .filter_map(char::from_u32)
        .collect();
    for ch in ['…', '•', '‘', '’', '“', '”', '–', '—', '№'] {
        base_chars.insert(ch);
    }

    let mut all_translated_chars: BTreeSet<char> = BTreeSet::new();
    for table in loc_tables.values() {
        for val in table.values() {
            for ch in val.chars() {
                if !matches!(ch, '\r' | '\n' | '\t') {
                    all_translated_chars.insert(ch);
                }
            }
        }
    }

    let mut usage: BTreeMap<(String, u32), BTreeSet<char>> = BTreeMap::new();
    let mut record_font = |font_path: &str, font_size: i32, text: &str| {
        if font_path.is_empty() || font_size <= 0 {
            return;
        }
        let sz = font_size as u32;
        let entry = usage
            .entry((font_path.to_string(), sz))
            .or_insert_with(|| base_chars.clone());
        for ch in text.chars() {
            if !matches!(ch, '\r' | '\n' | '\t') {
                entry.insert(ch);
            }
        }
        for table in loc_tables.values() {
            if let Some(tr) = table.get(text) {
                for ch in tr.chars() {
                    if !matches!(ch, '\r' | '\n' | '\t') {
                        entry.insert(ch);
                    }
                }
            }
        }
        if sz <= 77 {
            entry.extend(all_translated_chars.iter().copied());
        } else if font_path.contains("DOTMATRI") {
            for table in loc_tables.values() {
                if let Some(tr) = table.get("PLAYERWIN") {
                    for ch in tr.chars() {
                        if !matches!(ch, '\r' | '\n' | '\t') {
                            entry.insert(ch);
                        }
                    }
                }
            }
        }
    };

    for layout in layouts {
        for u in &layout.ui_nodes {
            record_font(&u.font_resource_path, u.font_size, &u.text);
        }
        for n3 in &layout.nodes {
            if n3.ntype == "Label3D" {
                record_font(&n3.font_resource_path, n3.font_size, &n3.text);
            }
        }
    }

    // Generate bitmap UI font `content/ui/font.bmp` from DOTMATRI.TTF (supports both extracted & .pck `.fontdata`)
    let mut font_bmp = None;
    for e in &vfs.entries {
        let low = e.path.to_ascii_lowercase();
        let mapped_dotmatri = vfs
            .import_map
            .get(&e.path)
            .is_some_and(|p| p.to_ascii_lowercase().ends_with("dotmatri.ttf"));
        if mapped_dotmatri
            || (low.ends_with(".fontdata") && low.contains("dotmatri.ttf") && !low.contains(".godot/editor/"))
            || low == "fonts/dotmatri.ttf"
        {
            if let Ok(raw) = vfs.source.read_file(&e.path) {
                let ttf = if low.ends_with(".fontdata") {
                    extract_ttf_from_godot_fontdata(&raw).ok()
                } else {
                    Some(raw)
                };
                if let Some(bytes) = ttf {
                    if let Ok(bmp) = generate_bitmap_font_bmp(&bytes) {
                        font_bmp = Some(bmp);
                        break;
                    }
                }
            }
        }
    }

    if usage.is_empty() {
        return Ok((Vec::new(), font_bmp, 0));
    }

    let pairs: Vec<(String, u32, Vec<char>)> = usage
        .into_iter()
        .map(|((fp, sz), set)| (fp, sz, set.into_iter().collect()))
        .collect();

    let built: Vec<(String, (u8, u8), Vec<u8>, Vec<u8>)> = pairs
        .into_par_iter()
        .filter_map(|(font_path, font_size, chars)| -> Option<Result<(String, (u8, u8), Vec<u8>, Vec<u8>)>> {
            if ctx.is_cancelled() {
                return Some(Err(anyhow!("Build cancelled (cancelled)")));
            }
            let chain = shaper.font_chain_for(&font_path);
            if chain.is_empty() {
                return None;
            }
            let key = sanitize_font_key(&font_path, font_size);
            let rank = font_ranks
                .get(&key.to_ascii_lowercase())
                .copied()
                .unwrap_or((7, 0));
            match build_font_atlas_obr8(&chain, font_size, &chars) {
                Ok((atlas_txt, obr8)) => Some(Ok((key, rank, atlas_txt, obr8))),
                Err(e) => Some(Err(e)),
            }
        })
        .collect::<Result<Vec<_>>>()?;

    let atlas_count = built.len();
    let mut items = Vec::with_capacity(atlas_count * 2);
    for (key, (bucket, phase), atlas_txt, obr8) in built {
        items.push(ObpkBuildItem {
            key: format!("{key}.fontatlas"),
            bucket,
            phase,
            data: atlas_txt,
            try_lz4: true,
        });
        items.push(ObpkBuildItem {
            key: format!("{key}.r8"),
            bucket,
            phase,
            data: obr8,
            try_lz4: true,
        });
    }

    let pack = write_obpk_v2(items)?;
    Ok((pack, font_bmp, atlas_count))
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
            Vec::new()
        } else {
            buckshot_legal_blockers()
        };

        let (status, build_available, message, fix_hint) = if has_rpx {
            (
                InspectionStatus::Ready,
                true,
                format!(
                    "Verified legal Buckshot Roulette PC copy ({edition}): {} audio, {} textures, {} fonts, {} localization files, all 28 clean-room GX2 shaders + local RPX ready.",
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

        // Step 3: Open Godot VFS, Textures (`GXT1` + avatars + boot art), Fonts, Audio Buses & Project Settings
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            12.0,
            3,
            total_steps,
            0,
            0,
            "textures.pack",
            "Decoding textures to GXT1 & indexing Godot scene/mesh assets...",
        );

        // Extract `resources/default_gambling.json` if present
        if let Some(p) = resolved.source.find_path_ci("resources/default_gambling.json") {
            let bytes = resolved.source.read_file(&p)?;
            content_files.push((
                "content/resources/default_gambling.json".to_string(),
                EntryPayload::from_bytes(bytes),
            ));
        }

        let overrides = load_buckshot_overrides(ppack_opt.as_ref());
        let vfs = BuckshotVfs::open(&resolved)?;
        let mut tex_planner = TexturePlanner::build(&resolved, &vfs, ctx)?;
        let mut shaper = FontShaperCache::open(&vfs);
        let mut mesh_reg = MeshAndSkinRegistry::default();
        let (audio_buses, audio_low_pass) = parse_audio_bus_layout(&vfs);
        let project_settings = parse_project_settings(&vfs);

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

        // Step 5: Expand scenes & prefabs -> `.mesh` / `SKN1` + `SceneLayout` / `AutoplaySet`
        ctx.check_cancelled()?;
        let mut scene_targets: Vec<(String, bool)> = Vec::new();
        for s in &overrides.scenes.single_player {
            let norm = normalize_res_rel(s);
            if vfs.exists_logical(&norm) {
                scene_targets.push((norm, false));
            }
        }
        if resolved.has_multiplayer {
            for s in &overrides.scenes.multiplayer {
                let norm = normalize_res_rel(s);
                if vfs.exists_logical(&norm) {
                    scene_targets.push((norm, false));
                }
            }
        }
        for p in &overrides.scenes.prefabs {
            let norm = normalize_res_rel(p);
            if !resolved.has_multiplayer && norm.to_ascii_lowercase().starts_with("multiplayer/") {
                continue;
            }
            if vfs.exists_logical(&norm) {
                scene_targets.push((norm, true));
            }
        }

        struct BuiltSceneItem {
            stem: String,
            rel: String,
            is_prefab: bool,
            root_name: String,
            layout: SceneLayout,
            autoplay: AutoplaySet,
        }

        let mut built_scenes: Vec<BuiltSceneItem> = Vec::with_capacity(scene_targets.len());
        let mut all_loc_keys: Vec<String> = vec!["VIBRATION".to_string()];
        {
            let mut expander = SceneExpander {
                vfs: &vfs,
                mesh_reg: &mut mesh_reg,
                tex_planner: &mut tex_planner,
                doc_cache: HashMap::new(),
            };
            let sc_total = scene_targets.len().max(1);
            for (idx, (rel, is_prefab)) in scene_targets.iter().enumerate() {
                ctx.check_cancelled()?;
                let stem = layout_stem_for_scene_rel(rel, *is_prefab);
                let pct = 52.0 + ((idx + 1) as f64 / sc_total as f64) * 18.0;
                ctx.emit(
                    BUCKSHOT_GAME_ID,
                    "converting",
                    pct,
                    5,
                    total_steps,
                    (idx + 1) as u64,
                    sc_total as u64,
                    &stem,
                    format!("Converting scene & meshes ({}/{}: {stem})...", idx + 1, sc_total),
                );
                let mut stack = HashSet::new();
                let mesh_prefix = if *is_prefab { stem.as_str() } else { "embedded" };
                let expanded = expander.expand_recursive(rel, mesh_prefix, *is_prefab, &mut stack)?;
                let root_name = expanded.root_name.clone();
                let autoplay = extract_autoplay_set(&expanded, expander.vfs);
                let anim_mat_targets: HashSet<String> = autoplay
                    .animations
                    .iter()
                    .flat_map(|a| a.tracks.iter())
                    .filter(|t| t.property.starts_with("material_"))
                    .map(|t| t.target_path.clone())
                    .collect();
                let (layout, scene_strings) = extract_scene_layout_and_skins(
                    rel,
                    &expanded,
                    *is_prefab,
                    expander.vfs,
                    expander.tex_planner,
                    expander.mesh_reg,
                    &mut shaper,
                    &overrides,
                    &audio_buses,
                    &audio_low_pass,
                    &project_settings,
                    &anim_mat_targets,
                )?;
                all_loc_keys.extend(scene_strings);
                built_scenes.push(BuiltSceneItem {
                    stem,
                    rel: rel.clone(),
                    is_prefab: *is_prefab,
                    root_name,
                    layout,
                    autoplay,
                });
            }
        }

        // Step 6: Localization (`BRLOC1` LE) + UI locale minimums + Wii U overrides + Cup AO bake + Fonts
        ctx.check_cancelled()?;
        ctx.emit(
            BUCKSHOT_GAME_ID,
            "converting",
            72.0,
            6,
            total_steps,
            0,
            0,
            "fonts.pack",
            "Exporting BRLOC1 localization, UI layouts & OBR8 font atlases...",
        );
        let loc_map = convert_all_localization_with_keys(&resolved, &all_loc_keys)?;
        let loc_count = loc_map.len();
        let mut loc_tables: BTreeMap<String, HashMap<String, String>> = BTreeMap::new();
        for (fname, bytes) in loc_map {
            if let Some(locale_key) = fname.strip_suffix(".loc") {
                if let Some(tbl) = parse_brloc1_entries(&bytes) {
                    loc_tables.insert(locale_key.to_string(), tbl);
                }
            }
            content_files.push((
                format!("content/localization/{fname}"),
                EntryPayload::from_bytes(bytes),
            ));
        }

        for item in &mut built_scenes {
            populate_authored_ui_minimums(&mut item.layout, &item.rel, &loc_tables, &mut shaper);
            apply_wiiu_scene_overrides(&mut item.layout, &overrides, &item.rel);
            if item.rel.eq_ignore_ascii_case("scenes/main.tscn") {
                bake_cup_self_shadow(
                    &item.layout,
                    &mut mesh_reg.meshes,
                    "backroom visual parent/cup",
                    "light parent/lght_backroom main LS",
                    "backroom visual parent/",
                    "/blinker parent_device left/",
                );
            }
        }

        let layout_pairs: Vec<(String, &SceneLayout)> = built_scenes
            .iter()
            .map(|s| (format!("{}.layout", s.stem), &s.layout))
            .collect();
        let layout_only: Vec<&SceneLayout> = built_scenes.iter().map(|s| &s.layout).collect();
        let ranks = classify_buckshot_buckets(&layout_pairs, &mesh_reg.meshes, &tex_planner);

        let (fonts_pack_bytes, font_bmp_opt, font_atlas_count) =
            build_fonts_pack_from_layouts(&vfs, &shaper, &layout_only, &loc_tables, &ranks.fonts, ctx)?;
        let fonts_entry_count = font_atlas_count * 2;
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

        // Step 7: Pack 8-bucket OBPK v2 archives (`meshes.pack`, `skins.pack`, `textures.pack`) & serialize scenes (`OBL1`/`OBA1`)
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
            "Packing OBPK v2 meshes, skins, textures & binary scenes...",
        );

        let icon_src_img = tex_planner.icon_img.take();
        let boot_src_img = tex_planner.boot_img.take();
        let avatars_tga = std::mem::take(&mut tex_planner.avatars_tga);

        let mesh_items: Vec<ObpkBuildItem> = mesh_reg
            .meshes
            .into_iter()
            .filter_map(|(k, data)| {
                let (bucket, phase) = ranks.meshes.get(&k.to_ascii_lowercase()).copied()?;
                Some(ObpkBuildItem {
                    key: k,
                    bucket,
                    phase,
                    data,
                    try_lz4: true,
                })
            })
            .collect();
        let mesh_count = mesh_items.len();
        let meshes_pack_bytes = write_obpk_v2(mesh_items)?;
        let mp = stage_dir.join("meshes.pack");
        fs::write(&mp, &meshes_pack_bytes)?;
        content_files.push((
            "content/assets/meshes.pack".to_string(),
            EntryPayload::from_file(mp)?,
        ));

        let skin_items: Vec<ObpkBuildItem> = mesh_reg
            .skins
            .into_iter()
            .map(|(k, data)| {
                let (bucket, phase) = ranks
                    .skins
                    .get(&k.to_ascii_lowercase())
                    .copied()
                    .unwrap_or((7, 0));
                ObpkBuildItem {
                    key: k,
                    bucket,
                    phase,
                    data,
                    try_lz4: true,
                }
            })
            .collect();
        let skin_count = skin_items.len();
        let skins_pack_bytes = write_obpk_v2(skin_items)?;
        let sp = stage_dir.join("skins.pack");
        fs::write(&sp, &skins_pack_bytes)?;
        content_files.push((
            "content/assets/skins.pack".to_string(),
            EntryPayload::from_file(sp)?,
        ));

        let tex_items: Vec<ObpkBuildItem> = tex_planner
            .gxt_by_key
            .into_iter()
            .filter_map(|(k, data)| {
                let stem_low = Path::new(&k)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let (bucket, phase) = ranks.textures.get(&stem_low).copied()?;
                Some(ObpkBuildItem {
                    key: k,
                    bucket,
                    phase,
                    data,
                    try_lz4: true,
                })
            })
            .collect();
        let tex_count = tex_items.len();
        let textures_pack_bytes = write_obpk_v2(tex_items)?;
        let tex_pack_path = stage_dir.join("textures.pack");
        fs::write(&tex_pack_path, &textures_pack_bytes)?;
        content_files.push((
            "content/assets/textures.pack".to_string(),
            EntryPayload::from_file(tex_pack_path)?,
        ));

        if resolved.has_multiplayer {
            for (av_name, av_bytes) in avatars_tga {
                content_files.push((
                    format!("content/assets/avatars/{av_name}"),
                    EntryPayload::from_bytes(av_bytes),
                ));
            }
        }

        let scenes_dir = stage_dir.join("scenes");
        fs::create_dir_all(&scenes_dir)?;
        let mut prefabs_manifest: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        for item in &built_scenes {
            let blayout_bytes = serialize_obl1(&item.layout);
            let bautoplay_bytes = serialize_oba1(&item.autoplay);
            let lp = scenes_dir.join(format!("{}.blayout", item.stem));
            let ap = scenes_dir.join(format!("{}.bautoplay", item.stem));
            fs::write(&lp, &blayout_bytes)?;
            fs::write(&ap, &bautoplay_bytes)?;
            content_files.push((
                format!("content/scenes/{}.blayout", item.stem),
                EntryPayload::from_file(lp)?,
            ));
            content_files.push((
                format!("content/scenes/{}.bautoplay", item.stem),
                EntryPayload::from_file(ap)?,
            ));
            if item.is_prefab {
                prefabs_manifest.insert(
                    item.rel.clone(),
                    serde_json::json!({
                        "layout": format!("{}.layout", item.stem),
                        "autoplay": format!("{}.autoplay", item.stem),
                        "name": item.root_name,
                    }),
                );
            }
        }
        let scene_count = built_scenes.len();
        content_files.push((
            "content/scenes/prefabs.json".to_string(),
            EntryPayload::from_bytes(serde_json::to_vec_pretty(&prefabs_manifest)?),
        ));

        // Generate clean content bundle metadata
        let bundle_txt = serde_json::to_vec_pretty(&serde_json::json!({
            "version": 2,
            "builder": "parhelio-byoa-pure-rust",
            "stats": {
                "meshes": mesh_count,
                "skins": skin_count,
                "textures": tex_count,
                "audio": audio_written,
                "fonts": fonts_entry_count,
                "fontAtlases": font_atlas_count,
                "localizations": loc_count,
                "scenes": scene_count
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
            OutputFormat::Decrypted => ("copying", "Writing game folder..."),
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
                        "Built Buckshot Roulette Aroma .wuhb ({} audio, {} textures, {} fonts, {} meshes, {} skins, {} scenes, {} locales; local RPX: {}).",
                        audio_written, tex_count, fonts_entry_count, mesh_count, skin_count, scene_count, loc_count, rpx_label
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
                            "No Wii U Common Key supplied: for WUP Installer installation on a real console, supply your otp.bin / keys.txt."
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
                        "Built Buckshot Roulette {} ({} audio, {} textures, {} fonts, {} meshes, {} skins, {} scenes, {} locales; local RPX: {}).",
                        format.as_str(),
                        audio_written,
                        tex_count,
                        fonts_entry_count,
                        mesh_count,
                        skin_count,
                        scene_count,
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

fn convert_all_localization_with_keys(
    resolved: &ResolvedBuckshotSource,
    extra_keys: &[String],
) -> Result<BTreeMap<String, Vec<u8>>> {
    let entries = resolved.source.list_entries()?;
    // 1. Prefer raw CSVs when present (extracted Godot project — 100% bit-exact parity!)
    let mut csv_paths: Vec<String> = entries
        .iter()
        .filter(|e| {
            !is_excluded_buckshot_rel_path(&e.path) && {
                let low = e.path.to_ascii_lowercase();
                low.ends_with(".csv") && low.contains("localization sheet")
            }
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
    let mut keys = harvest_candidate_loc_keys(resolved.source.as_ref(), &entries, extra_keys);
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

fn extract_gdc_strings(raw: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let payload = if raw.len() >= 12 && &raw[..4] == b"GDSC" {
        let mut dec = Vec::new();
        if let Ok(mut z) = StreamingDecoder::new(Cursor::new(&raw[12..])) {
            let _ = z.read_to_end(&mut dec);
        }
        dec
    } else {
        raw.to_vec()
    };
    if payload.is_empty() {
        return out;
    }

    // 1. Parse Godot 4 GDScriptTokenizerBuffer identifiers (UTF-32-LE XOR 0xB6) if valid
    if payload.len() >= 16 {
        let ident_count = u32::from_le_bytes(payload[0..4].try_into().unwrap_or([0; 4])) as usize;
        let mut p = 16usize;
        if ident_count <= 8192 {
            let mut ok = true;
            let mut idents = Vec::with_capacity(ident_count.min(256));
            for _ in 0..ident_count {
                if p + 4 > payload.len() {
                    ok = false;
                    break;
                }
                let ch_len = u32::from_le_bytes(payload[p..p + 4].try_into().unwrap()) as usize;
                p += 4;
                if ch_len > 256 || p + ch_len * 4 > payload.len() {
                    ok = false;
                    break;
                }
                let mut u32s = Vec::with_capacity(ch_len);
                for k in 0..ch_len {
                    let b = [
                        payload[p + k * 4] ^ 0xB6,
                        payload[p + k * 4 + 1] ^ 0xB6,
                        payload[p + k * 4 + 2] ^ 0xB6,
                        payload[p + k * 4 + 3] ^ 0xB6,
                    ];
                    if let Some(c) = char::from_u32(u32::from_le_bytes(b)) {
                        if c != '\0' {
                            u32s.push(c);
                        }
                    }
                }
                p += ch_len * 4;
                let s: String = u32s.into_iter().collect();
                if !s.is_empty() {
                    idents.push(s);
                }
            }
            if ok {
                out.extend(idents);
            }
        }
    }

    // 2. Scan printable UTF-8 / ASCII runs from decompressed bytecode (captures string constants)
    let mut cur = Vec::<u8>::new();
    for &b in &payload {
        if (0x20..=0x7E).contains(&b) || b == b'\n' {
            cur.push(b);
        } else {
            if cur.len() >= 2 && cur.len() <= 96 {
                if let Ok(s) = std::str::from_utf8(&cur) {
                    let t = s.trim();
                    if t.len() >= 2 {
                        out.push(t.to_string());
                    }
                }
            }
            cur.clear();
        }
    }
    out
}

fn push_ascii_loc_runs(bytes: &[u8], out: &mut Vec<String>) {
    let mut cur = Vec::<u8>::new();
    for &b in bytes {
        if b.is_ascii_uppercase()
            || b.is_ascii_digit()
            || matches!(b, b'_' | b' ' | b'-' | b'\'' | b'?' | b'!' | b'.' | b',' | b':')
        {
            cur.push(b);
        } else {
            if cur.len() >= 2 && cur.len() <= 96 {
                if let Ok(s) = std::str::from_utf8(&cur) {
                    let trimmed = s.trim();
                    if trimmed.len() >= 2 && trimmed.chars().any(|c| c.is_ascii_uppercase()) {
                        out.push(trimmed.to_string());
                    }
                }
            }
            cur.clear();
        }
    }
}

fn harvest_candidate_loc_keys(
    src: &dyn VirtualSource,
    entries: &[VirtualEntry],
    extra_keys: &[String],
) -> Vec<String> {
    let mut keys: Vec<String> = extra_keys.to_vec();
    // Scan decompressed .gdc / .gd / .scn / .tscn / .res for uppercase & string translation keys
    for e in entries {
        if is_excluded_buckshot_rel_path(&e.path) {
            continue;
        }
        let low = e.path.to_ascii_lowercase();
        if !(low.ends_with(".gdc")
            || low.ends_with(".gd")
            || low.ends_with(".scn")
            || low.ends_with(".tscn")
            || low.ends_with(".res"))
            || e.size > 32 * 1024 * 1024
        {
            continue;
        }
        let Ok(bytes) = src.read_file(&e.path) else {
            continue;
        };
        if low.ends_with(".gdc") {
            let gdc_strs = extract_gdc_strings(&bytes);
            for s in gdc_strs {
                push_ascii_loc_runs(s.as_bytes(), &mut keys);
                keys.push(s);
            }
            continue;
        }
        let scan_buf = if bytes.len() >= 4 && &bytes[0..4] == b"RSCC" {
            decompress_godot_rscc(&bytes).unwrap_or(bytes)
        } else {
            bytes
        };
        push_ascii_loc_runs(&scan_buf, &mut keys);
    }
    keys
}

/// Parses `.import` text files to map `.godot/imported/...` -> original `res://` source path.
fn build_godot_import_map(src: &dyn VirtualSource, entries: &[VirtualEntry]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for e in entries {
        if is_excluded_buckshot_rel_path(&e.path) || !e.path.ends_with(".import") || e.size > 32 * 1024 {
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

fn has_rsrc_or_rscc_magic(raw: &[u8]) -> bool {
    raw.len() >= 4 && (&raw[0..4] == b"RSRC" || &raw[0..4] == b"RSCC")
}

fn convert_all_audio(
    resolved: &ResolvedBuckshotSource,
    audio_stage: &Path,
    ctx: &BuildContext<'_>,
) -> Result<(Vec<(String, EntryPayload)>, Option<Vec<u8>>)> {
    let entries = resolved.source.list_entries()?;
    let import_map = build_godot_import_map(resolved.source.as_ref(), &entries);

    // Collect (source_entry_path, logical_res_path, kind: 0=raw, 1=oggvorbisstr, 2=sample)
    // In ExtractedProject mode, prefer raw audio files over `.godot/imported/*`.
    let mut raw_jobs: Vec<(String, String, u8)> = Vec::new();
    let mut imported_jobs: Vec<(String, String, u8)> = Vec::new();
    let mut seen_out = HashSet::new();

    for e in &entries {
        if is_excluded_buckshot_rel_path(&e.path) {
            continue;
        }
        let low = e.path.to_ascii_lowercase();
        if (low.starts_with("audio/")
            || low.starts_with("multiplayer/audio/")
            || low == "logo-music.wav")
            && (low.ends_with(".ogg") || low.ends_with(".wav") || low.ends_with(".mp3"))
        {
            raw_jobs.push((e.path.clone(), e.path.clone(), 0u8));
        } else if low.ends_with(".oggvorbisstr") && !low.contains(".godot/editor/") {
            if resolved.layout == BuckshotSourceLayout::ExtractedProject
                && !import_map.contains_key(&e.path)
            {
                continue;
            }
            let orig = import_map
                .get(&e.path)
                .cloned()
                .unwrap_or_else(|| strip_godot_imported_name(&e.path));
            imported_jobs.push((e.path.clone(), orig, 1u8));
        } else if low.ends_with(".sample") && !low.contains(".godot/editor/") {
            if resolved.layout == BuckshotSourceLayout::ExtractedProject
                && !import_map.contains_key(&e.path)
            {
                continue;
            }
            let orig = import_map
                .get(&e.path)
                .cloned()
                .unwrap_or_else(|| strip_godot_imported_name(&e.path));
            imported_jobs.push((e.path.clone(), orig, 2u8));
        }
    }

    let ordered_candidates = if resolved.layout == BuckshotSourceLayout::ExtractedProject {
        raw_jobs.into_iter().chain(imported_jobs).collect::<Vec<_>>()
    } else {
        imported_jobs.into_iter().chain(raw_jobs).collect::<Vec<_>>()
    };

    let mut jobs: Vec<(String, String, u8)> = Vec::new();
    for (src_path, logical, kind) in ordered_candidates {
        let out_rel = map_audio_output_rel(&logical);
        if seen_out.insert(out_rel.to_ascii_lowercase()) {
            jobs.push((src_path, out_rel, kind));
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
                    if !has_rsrc_or_rscc_magic(&raw) {
                        return Ok(None);
                    }
                    let ogg = extract_ogg_from_godot_oggvorbisstr(&raw)?;
                    decode_audio_bytes(ogg, Some("ogg"))?
                }
                2 => {
                    if !has_rsrc_or_rscc_magic(&raw) {
                        return Ok(None);
                    }
                    extract_pcm_from_godot_sample(&raw)?
                }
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
        let parsed = parse_brloc1_entries(&loc).expect("parse_brloc1_entries");
        assert_eq!(parsed.get("PLAY").map(String::as_str), Some("PLAY"));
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
        assert!(pack.exists("clean/content/shaders/native-post-cas.gsh"));
        assert!(pack.exists("clean/content/shaders/native-post-native.gsh"));
        assert!(pack.exists("clean/content/shaders/native-post-cas-light.gsh"));
        assert!(pack.exists("clean/content/shaders/native-procedural-sky.gsh"));
        assert!(pack.exists("clean/content/shaders/native-lobby-bleed.gsh"));
        assert!(pack.exists("clean/content/shaders/native-lobby-grain.gsh"));
        let gsh_ops = pack
            .manifest()
            .operations
            .iter()
            .filter(|op| matches!(op, crate::byoa::patch::PatchOperation::OverlayClean { output_path, .. } if output_path.starts_with("content/shaders/") && output_path.ends_with(".gsh")))
            .count();
        assert_eq!(gsh_ops, 28, "expected all 28 clean-room GX2 shaders");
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
        assert_eq!(shader_n, 28, "expected all 28 clean-room GX2 shaders");
        assert_eq!(loc_n, 17, "expected all 17 BRLOC1 locales");
        assert!(files.iter().any(|f| f.path == "content/assets/textures.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/meshes.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/skins.pack"));
        assert!(files.iter().any(|f| f.path == "content/assets/fonts.pack"));
        assert!(files.iter().any(|f| f.path == "content/scenes/menu.blayout"));
        assert!(files.iter().any(|f| f.path == "content/scenes/main.blayout"));
        assert!(files.iter().any(|f| f.path == "content/scenes/menu.bautoplay"));
        assert!(files.iter().any(|f| f.path == "content/scenes/prefabs.json"));
        assert!(files.iter().any(|f| f.path == "content/ui/font.bmp"));
        assert!(files.iter().any(|f| f.path == "meta/iconTex.tga.gz"));
        assert!(files.iter().any(|f| f.path == "meta/bootTvTex.tga.gz"));
        assert!(files.iter().any(|f| f.path == "meta/bootDrcTex.tga.gz"));

        let menu_blayout = reader.read_file("content/scenes/menu.blayout").unwrap();
        assert_eq!(&menu_blayout[0..4], b"OBL1");
        let menu_bautoplay = reader.read_file("content/scenes/menu.bautoplay").unwrap();
        assert_eq!(&menu_bautoplay[0..4], b"OBA1");

        // Extract meshes.pack & verify non-zero entries on real single-player .app
        let mp_bytes = reader.read_file("content/assets/meshes.pack").unwrap();
        let mp_tmp = tmp.path().join("sp_meshes.pack");
        fs::write(&mp_tmp, &mp_bytes).unwrap();
        let mp_reader = ObpkReader::open(&mp_tmp).unwrap();
        assert!(
            !mp_reader.entries.is_empty(),
            "expected > 0 meshes in single-player .app build"
        );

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

    #[test]
    fn obl1_and_oba1_binary_format_roundtrip() {
        let mut layout = SceneLayout {
            prefab_name: "test prefab".into(),
            camera: LayoutCamera::default(),
            shakers: LayoutShakerSettings::default(),
            camera_sockets: vec![LayoutCameraSocket {
                socket_name: "home".into(),
                pos: [1.0, 2.0, 3.0],
                rot_degrees: [0.0, 45.0, 0.0],
                fov_degrees: 65.5,
            }],
            particles: Vec::new(),
            mesh_render: Vec::new(),
            environments: Vec::new(),
            signal_connections: vec![LayoutSignalConnection {
                source_path: "A/Button".into(),
                target_path: ".".into(),
                signal: "pressed".into(),
                method: "OnPressed".into(),
                emitted_arguments: 0,
                unbind_arguments: 0,
                once: false,
                deferred: false,
                bound_arguments: vec![SceneVal::Str("hello".into()), SceneVal::I32(42)],
            }],
            child_orders: vec![LayoutChildOrder {
                parent: String::new(),
                names: vec!["Camera".into(), "Mesh".into()],
            }],
            surfaces: Vec::new(),
            materials: Vec::new(),
            material_links: Vec::new(),
            generic_nodes: Vec::new(),
            ui_nodes: Vec::new(),
            managers: Vec::new(),
            resources: Vec::new(),
            speakers: Vec::new(),
            audio_buses: Vec::new(),
            audio_low_pass: Vec::new(),
            audio_server_properties: default_audio_server_properties(),
            project_settings: vec![("display/window/size/viewport_width".into(), SceneVal::I32(1280))],
            colliders: Vec::new(),
            physics_states: Vec::new(),
            music_tracks: Vec::new(),
            nodes: Vec::new(),
            instances: vec![LayoutInstance {
                path: "Mesh".into(),
                mesh_file: "test_s00.mesh".into(),
                override_texture: String::new(),
                blend_mode: 0,
                layers: 1,
                visible: true,
                visibility_range_end: 0.0,
                transform: identity_transform3d(),
            }],
            lights: Vec::new(),
            skins: Vec::new(),
            bone_attachments: Vec::new(),
            bone_poses: Vec::new(),
        };
        let overrides = default_buckshot_overrides();
        apply_wiiu_scene_overrides(&mut layout, &overrides, "scenes/menu.tscn");
        let bin = serialize_obl1(&layout);
        assert_eq!(&bin[0..4], b"OBL1");
        assert_eq!(u32::from_be_bytes(bin[4..8].try_into().unwrap()), 1);

        let set = AutoplaySet {
            animations: vec![AutoplayAnimation {
                player_path: "Anim".into(),
                animation_name: "intro".into(),
                speed_scale: 1.0,
                loop_anim: false,
                length: 1.5,
                autoplay: true,
                tracks: vec![AutoplayTrack {
                    ttype: "value".into(),
                    target_path: "Mesh".into(),
                    property: "visible".into(),
                    value_width: 1,
                    interp_mode: 0,
                    times: vec![0.0, 1.0],
                    values: vec![1.0, 0.0],
                    update_mode: 1,
                    transitions: vec![1.0, 1.0],
                    loop_wrap: true,
                    clip_length: 1.0,
                }],
                method_calls: Vec::new(),
                audio_calls: Vec::new(),
            }],
        };
        let abin = serialize_oba1(&set);
        assert_eq!(&abin[0..4], b"OBA1");
        assert_eq!(u32::from_be_bytes(abin[4..8].try_into().unwrap()), 1);
    }

    #[test]
    fn mp_extracted_project_full_parity_counts() {
        let src_dir = Path::new(
            "/Users/nikitasyzdykov/Kraken Disk/Desktop/what-to-do/OpenBuckshotRoulette-main",
        );
        let ppack_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../byoa-packs/buckshot/buckshot-wiiu-clean-v55.ppack");
        if !src_dir.is_dir() || !ppack_path.is_file() {
            return;
        }
        let src = open_virtual_source(src_dir, &OpenOptions::default()).expect("open extracted MP dir");
        let tmp = tempfile::tempdir().unwrap();
        let work_dir = tmp.path().join("work");
        let out_dec = tmp.path().join("mp_dec");
        fs::create_dir_all(&work_dir).unwrap();
        let fake_rpx = tmp.path().join("local_openbr_wiiu.rpx");
        fs::write(&fake_rpx, b"\x7fELF\x01\x02\x01\xcaLOCAL_TEST_RPX").unwrap();

        let builder = BuckshotBuilder::new();
        let extra_paths = vec![fake_rpx];
        let cancel = Arc::new(AtomicBool::new(false));
        let progress_fn = |_: crate::byoa::BuildProgress| {};
        let bctx = BuildContext {
            work_dir: &work_dir,
            destination_path: &out_dec,
            extra_sources: &[],
            extra_paths: &extra_paths,
            patch_pack_override: Some(&ppack_path),
            user_keys: &Default::default(),
            cancel,
            progress: &progress_fn,
        };
        let artifact = builder
            .build(src, OutputFormat::Decrypted, &bctx)
            .expect("extracted MP decrypted build");
        eprintln!("[Buckshot E2E Extracted MP->Decrypted] {}", artifact.summary);

        let content_dir = out_dec.join("content");
        let meshes = ObpkReader::open(&content_dir.join("assets/meshes.pack")).unwrap();
        let skins = ObpkReader::open(&content_dir.join("assets/skins.pack")).unwrap();
        let textures = ObpkReader::open(&content_dir.join("assets/textures.pack")).unwrap();
        let fonts = ObpkReader::open(&content_dir.join("assets/fonts.pack")).unwrap();
        assert!(meshes.entries.len() >= 1700 && meshes.entries.len() <= 2200, "meshes={}", meshes.entries.len());
        assert!(skins.entries.len() >= 145, "skins={}", skins.entries.len());
        assert!(textures.entries.len() >= 300 && textures.entries.len() <= 550, "textures={}", textures.entries.len());
        assert!(fonts.entries.len() >= 84, "fonts={}", fonts.entries.len());

        let blayout_n = fs::read_dir(content_dir.join("scenes"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "blayout"))
            .count();
        let bauto_n = fs::read_dir(content_dir.join("scenes"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "bautoplay"))
            .count();
        assert_eq!(blayout_n, 37, "expected all 37 .blayout files");
        assert_eq!(bauto_n, 37, "expected all 37 .bautoplay files");
        assert!(content_dir.join("scenes/prefabs.json").is_file());
        assert!(content_dir.join("assets/avatars/mp_avatar_head_2.tga").is_file());
        assert!(content_dir.join("assets/avatars/mp_avatar_head_3.tga").is_file());
        assert!(content_dir.join("assets/avatars/mp_avatar_head_4.tga").is_file());
        assert!(content_dir.join("resources/default_gambling.json").is_file());

        let ru_loc = parse_brloc1_entries(&fs::read(content_dir.join("localization/RU.loc")).unwrap()).unwrap();
        assert_eq!(ru_loc.len(), 247, "expected all 247 RU localization entries");
    }
}
