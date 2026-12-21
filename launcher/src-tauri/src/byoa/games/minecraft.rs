//! Minecraft: Wii U Edition — DualScreen Co-op (Update v688) BYOA Builder.
//!
//! Strictly Tauri-independent: compiles cleanly into BOTH Parhelio Launcher GUI
//! and standalone headless `parhelio-minecraft-builder` CLI binary.
//!
//! Legal & Technical Pipeline (Zero Mojang/4J/Nintendo Assets Shipped):
//! 1. Accepts user's own legitimate copy in ANY format via `VirtualSource`:
//!    - Single `.wua` (Cemu ZArchive containing Base + Update v688)
//!    - Decrypted Loadiine / Cemu folder(s) (merged OR Base + Update v688)
//!    - `.zip` archive(s) (merged OR Base + Update v688)
//!    - Encrypted WUP folder(s) (with user-supplied Wii U Common Key / `keys.txt` / `otp.bin`)
//!    - Supports ALL 3 retail regions: EUR (`AUMP`), USA (`AUME`), JPN (`AUMJ`)!
//! 2. Fetches/verifies the clean `minecraft-dualscreen-v688.ppack` (8.95 MiB) containing
//!    our sanitized RedHills C++ DualScreen + 1080p AMD CAS + GamePad Touch UI + Core 2 AX
//!    Audio `template.rpx` (with all 42,632 bytes of 35 retail/Nintendo GX2/Gfx2 shaders and
//!    3 keys/tables strictly zeroed to `0x00`) + `splice-recipe.json`.
//! 3. Splices all 35 shaders and 3 keys/tables directly from the user's retail v688
//!    `Minecraft.Client.rpx` (O(1) fast path for EUR/USA v688 + automatic region-agnostic
//!    structural SHA-256 scanner for JPN/shifted builds), verifying every uncompressed ELF
//!    section SHA-256 and repacking with stock madler zlib 1.3.1 level 6 for bit-exact parity.
//! 4. Streams all 1,112 merged retail `content/*` files (1.40 GiB) + retail `meta/*` & `code/*.xml`
//!    directly into `.wuhb` (Aroma), WUP Installer folder, or Decrypted Cemu folder with
//!    constant RAM and zero external tools.

use crate::byoa::inputs::{InputKind, VirtualSource};
#[cfg(test)]
use crate::byoa::patch::sha256_file;
use crate::byoa::patch::{resolve_or_fetch_patch_pack, sha256_hex, PatchPack, PatchPackRef};
use crate::byoa::wuhb::{
    pack_wuhb_with_verify_progress, EntryPayload, WuhbBundleSpec, WuhbEntry, WuhbMeta,
};
use crate::byoa::wup_pack::{
    pack_wup_dir_with_progress, validate_wiiu_common_key_sha256, write_decrypted_title, WupEntry,
    WupPackOptions, WupPackPhase, WupTitleMetadata, HOMEBREW_CONTENT_KEY,
};
#[cfg(test)]
use crate::byoa::wup_pack::WIIU_COMMON_KEY_SHA256;
use crate::byoa::{
    BuildContext, BuiltArtifact, ByoaBuilder, ByoaGameInfo, InputInspection, InspectContext,
    InspectionStatus, OutputFormat,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::Deserialize;
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};
#[cfg(test)]
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
#[cfg(test)]
use std::time::{Duration, Instant};

// ============================================================================
// Constants & Regional Title Metadata
// ============================================================================

const GAME_ID: &str = "minecraft-wiiu";
const REQUIRED_UPDATE_VERSION: u32 = 688;
const PPACK_REMOTE_NAME: &str = "byoa/minecraft-dualscreen-v688.ppack";
const PPACK_DISPLAY_NAME: &str = "minecraft-dualscreen-v688.ppack";
const PPACK_EXPECTED_SIZE: u64 = 9_387_174;
const PPACK_EXPECTED_SHA256: &str =
    "aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6";

const RETAIL_V688_RPX_SIZE: u64 = 15_629_504;
const RETAIL_V688_RPX_SHA256: &str =
    "1469512f0fd7d03eaf73fef34d953d532b22ac2a186ea3ebef190b0e920156ba";
#[cfg(test)]
const EXPECTED_DUALSCREEN_RPX_SHA256: &str =
    "1866a29c7b534c390347e557e1237a8c6548b86ffd8dc7eba55ad96d2a6a228f";

const ESTIMATED_WUP_BYTES: u64 = 1_541_516_000;
#[cfg(test)]
const VERIFY_PROGRESS_THROTTLE: Duration = Duration::from_millis(120);

/// Mandatory Cafe OS `meta/` files required for a valid Wii U Menu / WUP / WUHB build.
const MANDATORY_META_FILES: [&str; 7] = [
    "meta/meta.xml",
    "meta/iconTex.tga",
    "meta/bootTvTex.tga",
    "meta/bootDrcTex.tga",
    "meta/bootLogoTex.tga",
    "meta/bootSound.btsnd",
    "meta/bootMovie.h264",
];

const SHF_RPL_ZLIB: u32 = 0x0800_0000;
const SHT_NULL: u32 = 0;
const SHT_NOBITS: u32 = 8;
const SHT_RPL_CRCS: u32 = 0x8000_0003;

const CONTENT_TOP_DIRS: [&str; 3] = ["Common", "music", "WiiU"];
const EXPECTED_MERGED_CONTENT_FILES: usize = 1112;
const MAX_RPX_INFLATE_PREALLOC: usize = 64 * 1024 * 1024;
const MAX_RPX_SECTION_INFLATED_BYTES: usize = 256 * 1024 * 1024;

/// All 27 canonical retail `meta/*` paths for Minecraft: Wii U Edition (EUR / USA / JPN).
const CANONICAL_META_FILES: [&str; 27] = [
    "meta/CERO_ja.jpg",
    "meta/CGSRR_zh.jpg",
    "meta/COB_en.jpg",
    "meta/ESRB_en.jpg",
    "meta/ESRB_fr.jpg",
    "meta/GRB_ko.jpg",
    "meta/Manual.bfma",
    "meta/OFLC_en.jpg",
    "meta/PEGI_BBFC_en.jpg",
    "meta/PEGI_Portugal_pt.jpg",
    "meta/PEGI_de.jpg",
    "meta/PEGI_en.jpg",
    "meta/PEGI_es.jpg",
    "meta/PEGI_fr.jpg",
    "meta/PEGI_it.jpg",
    "meta/PEGI_nl.jpg",
    "meta/PEGI_pt.jpg",
    "meta/PEGI_ru.jpg",
    "meta/RAR_ru.jpg",
    "meta/USK_de.jpg",
    "meta/bootDrcTex.tga",
    "meta/bootLogoTex.tga",
    "meta/bootMovie.h264",
    "meta/bootSound.btsnd",
    "meta/bootTvTex.tga",
    "meta/iconTex.tga",
    "meta/meta.xml",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RegionSpec {
    code: &'static str,
    product_code: &'static str,
    dlc_product_code: &'static str,
    base_title_id: &'static str,
    update_title_id: &'static str,
    dlc_title_id: &'static str,
    group_id: &'static str,
}

const REGIONS: [RegionSpec; 3] = [
    RegionSpec {
        code: "EUR",
        product_code: "WUP-P-AUMP",
        dlc_product_code: "WUP-M-AUMP",
        base_title_id: "00050000101D7500",
        update_title_id: "0005000E101D7500",
        dlc_title_id: "0005000C101D7500",
        group_id: "00001D75",
    },
    RegionSpec {
        code: "USA",
        product_code: "WUP-P-AUME",
        dlc_product_code: "WUP-M-AUME",
        base_title_id: "00050000101D9D00",
        update_title_id: "0005000E101D9D00",
        dlc_title_id: "0005000C101D9D00",
        group_id: "00001D9D",
    },
    RegionSpec {
        code: "JPN",
        product_code: "WUP-P-AUMJ",
        dlc_product_code: "WUP-M-AUMJ",
        base_title_id: "00050000101DBE00",
        update_title_id: "0005000E101DBE00",
        dlc_title_id: "0005000C101DBE00",
        group_id: "00001DBE",
    },
];

fn region_for_title_id(title_id: &str) -> Option<RegionSpec> {
    let up = title_id.trim().to_ascii_uppercase();
    REGIONS
        .into_iter()
        .find(|r| r.base_title_id == up || r.update_title_id == up || r.dlc_title_id == up)
}

fn region_for_product_code(product_code: &str) -> Option<RegionSpec> {
    let up = product_code.trim().to_ascii_uppercase();
    REGIONS
        .into_iter()
        .find(|r| r.product_code == up || r.dlc_product_code == up)
}

fn is_ignored_junk_file(rel: &str) -> bool {
    if rel
        .split('/')
        .any(|seg| seg.eq_ignore_ascii_case("__MACOSX"))
    {
        return true;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.eq_ignore_ascii_case(".DS_Store")
        || name.eq_ignore_ascii_case("Thumbs.db")
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.eq_ignore_ascii_case(".prepared.json")
        || name.starts_with("._")
}

fn canonicalize_meta_path(rel: &str) -> Option<&'static str> {
    CANONICAL_META_FILES
        .iter()
        .copied()
        .find(|c| c.eq_ignore_ascii_case(rel))
}

fn is_known_meta_asset_extension(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    lower.ends_with(".jpg")
        || lower.ends_with(".tga")
        || lower.ends_with(".h264")
        || lower.ends_with(".btsnd")
        || lower.ends_with(".bfma")
}

#[cfg(test)]
fn sha256_file_cancellable_with_progress(
    path: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<String> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Build cancelled by user (cancelled)");
    }
    let mut f = crate::drives::open_file_uncached_readonly(path)
        .with_context(|| format!("Failed to open {}", path.display()))?;
    let total_bytes = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut bytes_read: u64 = 0;

    on_progress(0, total_bytes);
    let mut last_emit = Instant::now();
    let mut last_reported: u64 = 0;

    loop {
        if cancel.load(Ordering::Relaxed) {
            bail!("Build cancelled by user (cancelled)");
        }
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e).with_context(|| format!("Failed reading {}", path.display())),
        };
        hasher.update(&buf[..n]);
        bytes_read = bytes_read.saturating_add(n as u64);
        if last_emit.elapsed() >= VERIFY_PROGRESS_THROTTLE {
            last_emit = Instant::now();
            last_reported = bytes_read;
            on_progress(bytes_read, total_bytes.max(bytes_read));
        }
    }

    if cancel.load(Ordering::Relaxed) {
        bail!("Build cancelled by user (cancelled)");
    }
    if bytes_read != last_reported {
        on_progress(bytes_read, total_bytes.max(bytes_read));
    }
    Ok(hex::encode(hasher.finalize()))
}

// ============================================================================
// Splice Recipe Schema (`splice-recipe.json` inside `.ppack`)
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
struct SpliceRecipe {
    schema_version: u32,
    known_retail_v688: KnownRetailV688,
    total_spliced_bytes: usize,
    shaders: Vec<ShaderSplice>,
    raw_blobs: Vec<RawBlobSplice>,
    #[serde(default)]
    wuhb_content_order: Vec<String>,
    expected_output: ExpectedOutputSpec,
}

#[derive(Debug, Clone, Deserialize)]
struct KnownRetailV688 {
    size: usize,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ShaderSplice {
    name: String,
    kind: String, // "vertex" | "pixel"
    retail_v688_obj_va: String,
    our_obj_va: String,
    our_prog_va: String,
    our_uniforms_va: Option<String>,
    our_samplers_va: Option<String>,
    our_attribs_va: Option<String>,
    prog_size: usize,
    mode: u32,
    uniform_count: usize,
    sampler_count: usize,
    attrib_count: usize,
    prog_sha256: String,
    regs_sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawBlobSplice {
    name: String,
    retail_v688_va: String,
    our_va: String,
    size: usize,
    sha256: String,
    locator: String,
    #[serde(default = "default_align_hint")]
    align_hint: usize,
}

fn default_align_hint() -> usize {
    32
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedOutputSpec {
    reference_zlib6_rpx_sha256: String,
    reference_zlib6_rpx_size: usize,
    sections: BTreeMap<String, ExpectedSectionSpec>,
}

#[derive(Debug, Clone, Deserialize)]
struct ExpectedSectionSpec {
    name: String,
    inflated_size: usize,
    inflated_sha256: String,
}

fn parse_hex_u32(s: &str) -> Result<u32> {
    let trimmed = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u32::from_str_radix(trimmed, 16).with_context(|| format!("Invalid hex address '{s}'"))
}

// ============================================================================
// Pure-Rust Wii U RPX (Big-Endian ELF32 + SHF_RPL_ZLIB) Parser & Repacker
// ============================================================================

#[derive(Clone)]
struct RpxSectionHeader {
    name_off: u32,
    kind: u32,
    flags: u32,
    addr: u32,
    offset: u32,
    size: u32,
    link: u32,
    info: u32,
    addralign: u32,
    entsize: u32,
}

struct RpxImage {
    elf_header: [u8; 52],
    shdrs: Vec<RpxSectionHeader>,
    raw_sections: Vec<Vec<u8>>,
    inflated: Vec<Vec<u8>>,
    names: Vec<String>,
}

fn read_be_u16(buf: &[u8], off: usize) -> Result<u16> {
    let slice = buf
        .get(off..off + 2)
        .context("RPX: unexpected EOF reading u16")?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_u32(buf: &[u8], off: usize) -> Result<u32> {
    let slice = buf
        .get(off..off + 4)
        .context("RPX: unexpected EOF reading u32")?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn align_up_usize(val: usize, to: usize) -> usize {
    if to <= 1 {
        val
    } else {
        (val + to - 1) & !(to - 1)
    }
}

impl RpxImage {
    fn parse(raw: &[u8]) -> Result<Self> {
        ensure!(
            raw.len() >= 52 && &raw[0..4] == b"\x7fELF",
            "Not a valid ELF/RPX executable (missing ELF magic)"
        );
        ensure!(
            raw[4] == 1 && raw[5] == 2,
            "Expected 32-bit big-endian Wii U RPX (ELFCLASS32 / ELFDATA2MSB)"
        );

        let mut elf_header = [0u8; 52];
        elf_header.copy_from_slice(&raw[..52]);

        let shoff = read_be_u32(raw, 0x20)? as usize;
        let shentsize = read_be_u16(raw, 0x2E)? as usize;
        let shnum = read_be_u16(raw, 0x30)? as usize;
        let shstrndx = read_be_u16(raw, 0x32)? as usize;
        ensure!(shentsize == 40, "Unexpected RPX section header size {shentsize}");
        ensure!(
            shoff
                .checked_add(shnum.checked_mul(40).context("RPX shdr overflow")?)
                .is_some_and(|e| e <= raw.len()),
            "RPX section header table exceeds file bounds"
        );

        let mut shdrs = Vec::with_capacity(shnum);
        let mut raw_sections = Vec::with_capacity(shnum);
        let mut inflated = Vec::with_capacity(shnum);

        for i in 0..shnum {
            let base = shoff + i * 40;
            let hdr = RpxSectionHeader {
                name_off: read_be_u32(raw, base)?,
                kind: read_be_u32(raw, base + 4)?,
                flags: read_be_u32(raw, base + 8)?,
                addr: read_be_u32(raw, base + 12)?,
                offset: read_be_u32(raw, base + 16)?,
                size: read_be_u32(raw, base + 20)?,
                link: read_be_u32(raw, base + 24)?,
                info: read_be_u32(raw, base + 28)?,
                addralign: read_be_u32(raw, base + 32)?,
                entsize: read_be_u32(raw, base + 36)?,
            };

            let (raw_sec, inf_sec) = if hdr.kind == SHT_NULL
                || hdr.kind == SHT_NOBITS
                || hdr.size == 0
                || hdr.offset == 0
            {
                (Vec::new(), Vec::new())
            } else {
                let off = hdr.offset as usize;
                let sz = hdr.size as usize;
                let slice = raw
                    .get(off..off + sz)
                    .with_context(|| format!("RPX section {i} data out of bounds"))?;
                if (hdr.flags & SHF_RPL_ZLIB) != 0 {
                    ensure!(sz >= 4, "RPX zlib section {i} truncated");
                    let expected_len = read_be_u32(slice, 0)? as usize;
                    ensure!(
                        expected_len <= MAX_RPX_SECTION_INFLATED_BYTES,
                        "RPX section {i} declared inflated size {expected_len} exceeds {} MiB safety limit",
                        MAX_RPX_SECTION_INFLATED_BYTES / (1024 * 1024)
                    );
                    let mut dec = ZlibDecoder::new(&slice[4..])
                        .take((expected_len as u64).saturating_add(1));
                    let mut out = Vec::with_capacity(expected_len.min(MAX_RPX_INFLATE_PREALLOC));
                    dec.read_to_end(&mut out)
                        .with_context(|| format!("Failed to inflate RPX section {i}"))?;
                    ensure!(
                        out.len() == expected_len,
                        "RPX section {i} inflated to {} bytes, expected {expected_len}",
                        out.len()
                    );
                    (slice.to_vec(), out)
                } else {
                    (slice.to_vec(), slice.to_vec())
                }
            };

            shdrs.push(hdr);
            raw_sections.push(raw_sec);
            inflated.push(inf_sec);
        }

        let shstr = inflated.get(shstrndx).map(Vec::as_slice).unwrap_or(&[]);
        let mut names = Vec::with_capacity(shnum);
        for hdr in &shdrs {
            let start = hdr.name_off as usize;
            let name = if start < shstr.len() {
                let end = shstr[start..]
                    .iter()
                    .position(|&b| b == 0)
                    .map(|p| start + p)
                    .unwrap_or(shstr.len());
                String::from_utf8_lossy(&shstr[start..end]).to_string()
            } else {
                String::new()
            };
            names.push(name);
        }

        Ok(Self {
            elf_header,
            shdrs,
            raw_sections,
            inflated,
            names,
        })
    }

    fn section_index(&self, name: &str) -> Result<usize> {
        self.names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| anyhow!("RPX missing section '{name}'"))
    }

    fn section_at(&self, va: u32) -> Result<(usize, usize)> {
        for (idx, hdr) in self.shdrs.iter().enumerate() {
            let data = &self.inflated[idx];
            if hdr.addr != 0 && !data.is_empty() {
                let start = hdr.addr as u64;
                let end = start + data.len() as u64;
                let target = va as u64;
                if target >= start && target < end {
                    return Ok((idx, (target - start) as usize));
                }
            }
        }
        bail!("RPX virtual address 0x{va:08X} is not mapped")
    }

    fn read_va(&self, va: u32, size: usize) -> Result<&[u8]> {
        let (idx, off) = self.section_at(va)?;
        let data = &self.inflated[idx];
        data.get(off..off + size).ok_or_else(|| {
            anyhow!(
                "RPX read of {size}B at 0x{va:08X} crosses end of section '{}'",
                self.names[idx]
            )
        })
    }

    fn read_words_va(&self, va: u32, count: usize) -> Result<Vec<u32>> {
        let slice = self.read_va(va, count * 4)?;
        let mut out = Vec::with_capacity(count);
        for chunk in slice.as_chunks::<4>().0 {
            out.push(u32::from_be_bytes(*chunk));
        }
        Ok(out)
    }

    fn write_va(&mut self, va: u32, payload: &[u8]) -> Result<usize> {
        let (idx, off) = self.section_at(va)?;
        let data = &mut self.inflated[idx];
        let dest = data.get_mut(off..off + payload.len()).ok_or_else(|| {
            anyhow!(
                "RPX write of {}B at 0x{va:08X} crosses end of section '{}'",
                payload.len(),
                self.names[idx]
            )
        })?;
        dest.copy_from_slice(payload);
        Ok(idx)
    }

    /// Repack RPX preserving exact raw compressed bytes of untouched sections,
    /// recompressing modified `SHF_RPL_ZLIB` sections using stock zlib level 6,
    /// and recalculating `SHT_RPL_CRCS` against uncompressed section bytes.
    fn repack(&mut self, modified_sections: &BTreeSet<usize>) -> Result<Vec<u8>> {
        let mut shdrs = self.shdrs.clone();
        let mut blobs = self.raw_sections.clone();

        // 1. Recalculate SHT_RPL_CRCS against inflated section contents
        let crc_idx = shdrs
            .iter()
            .position(|h| h.kind == SHT_RPL_CRCS)
            .context("RPX missing SHT_RPL_CRCS section")?;

        let mut crc_blob = Vec::with_capacity(shdrs.len() * 4);
        for i in 0..shdrs.len() {
            let crc = if i == crc_idx || self.inflated[i].is_empty() {
                0u32
            } else {
                crc32fast::hash(&self.inflated[i])
            };
            crc_blob.extend_from_slice(&crc.to_be_bytes());
        }
        self.inflated[crc_idx] = crc_blob.clone();
        blobs[crc_idx] = crc_blob;
        shdrs[crc_idx].size = blobs[crc_idx].len() as u32;

        // 2. Recompress only modified sections with zlib level 6 (matching elf2rpx.py)
        for &idx in modified_sections {
            let inf = &self.inflated[idx];
            if (shdrs[idx].flags & SHF_RPL_ZLIB) != 0 {
                let mut enc = ZlibEncoder::new(Vec::new(), Compression::new(6));
                enc.write_all(inf)?;
                let compressed = enc.finish()?;
                let mut wrapped = Vec::with_capacity(4 + compressed.len());
                wrapped.extend_from_slice(&(inf.len() as u32).to_be_bytes());
                wrapped.extend_from_slice(&compressed);
                shdrs[idx].size = wrapped.len() as u32;
                blobs[idx] = wrapped;
            } else {
                shdrs[idx].size = inf.len() as u32;
                blobs[idx] = inf.clone();
            }
        }

        // 3. Preserve exact Cafe OS loader section file order from original RPX!
        let mut placed: Vec<(u32, usize)> = (0..shdrs.len())
            .filter(|&i| {
                !blobs[i].is_empty() && shdrs[i].kind != SHT_NULL && shdrs[i].kind != SHT_NOBITS
            })
            .map(|i| (shdrs[i].offset, i))
            .collect();
        placed.sort_by_key(|&(orig_off, idx)| (orig_off, idx));

        let shoff: usize = 64;
        let mut offset = align_up_usize(shoff + shdrs.len() * 40, 64);
        for &(_, idx) in &placed {
            shdrs[idx].offset = offset as u32;
            offset += blobs[idx].len();
        }

        let mut out = vec![0u8; offset];
        out[..52].copy_from_slice(&self.elf_header);
        out[0x20..0x24].copy_from_slice(&(shoff as u32).to_be_bytes());

        for (i, hdr) in shdrs.iter().enumerate() {
            let base = shoff + i * 40;
            let fields = [
                hdr.name_off,
                hdr.kind,
                hdr.flags,
                hdr.addr,
                hdr.offset,
                hdr.size,
                hdr.link,
                hdr.info,
                hdr.addralign,
                hdr.entsize,
            ];
            for (k, &w) in fields.iter().enumerate() {
                out[base + k * 4..base + (k + 1) * 4].copy_from_slice(&w.to_be_bytes());
            }
            if !blobs[i].is_empty() && hdr.kind != SHT_NULL && hdr.kind != SHT_NOBITS {
                let start = hdr.offset as usize;
                out[start..start + blobs[i].len()].copy_from_slice(&blobs[i]);
            }
        }

        Ok(out)
    }
}

// ============================================================================
// Region-Agnostic Retail RPX Shader / Blob Locator & Splicer
// ============================================================================

fn is_ptr_word(kind: &str, rel_word: usize) -> bool {
    if kind == "vertex" {
        matches!(rel_word, 1 | 4 | 6 | 8 | 10 | 12 | 14 | 24)
    } else {
        matches!(rel_word, 1 | 4 | 6 | 8 | 10 | 12 | 16)
    }
}

fn scan_shader_in_retail(ret: &RpxImage, sh: &ShaderSplice, cancel: &AtomicBool) -> Result<u32> {
    let nreg: usize = if sh.kind == "vertex" { 52 } else { 41 };
    let obj_words = nreg + if sh.kind == "vertex" { 25 } else { 17 };
    let obj_bytes = obj_words * 4;
    let data_idx = ret.section_index(".data")?;
    let data = &ret.inflated[data_idx];
    let base_va = ret.shdrs[data_idx].addr;
    let prog_size_u32 = sh.prog_size as u32;
    let size_bytes = prog_size_u32.to_be_bytes();

    let mut pos = nreg * 4;
    let mut iters = 0usize;
    while pos + 4 <= data.len() {
        if (iters & 0xFFFF) == 0 && cancel.load(Ordering::Relaxed) {
            bail!("Build cancelled by user (cancelled)");
        }
        iters += 1;
        if data[pos..pos + 4] == size_bytes {
            let obj_off = pos - nreg * 4;
            if obj_off + obj_bytes <= data.len() {
                let w_mode = u32::from_be_bytes(data[pos + 8..pos + 12].try_into().unwrap());
                let w_uc = u32::from_be_bytes(data[pos + 20..pos + 24].try_into().unwrap()) as usize;
                let w_sc = u32::from_be_bytes(data[pos + 44..pos + 48].try_into().unwrap()) as usize;
                let w_ac = if sh.kind == "vertex" {
                    u32::from_be_bytes(data[pos + 52..pos + 56].try_into().unwrap()) as usize
                } else {
                    0
                };
                if w_mode == sh.mode
                    && w_uc == sh.uniform_count
                    && w_sc == sh.sampler_count
                    && w_ac == sh.attrib_count
                {
                    let prog_va = u32::from_be_bytes(data[pos + 4..pos + 8].try_into().unwrap());
                    if let Ok(prog_blob) = ret.read_va(prog_va, sh.prog_size) {
                        if sha256_hex(prog_blob).eq_ignore_ascii_case(&sh.prog_sha256) {
                            let regs_blob = &data[obj_off..obj_off + nreg * 4];
                            if sha256_hex(regs_blob).eq_ignore_ascii_case(&sh.regs_sha256) {
                                return Ok(base_va + obj_off as u32);
                            }
                        }
                    }
                }
            }
        }
        pos += 4;
    }

    bail!(
        "Could not locate retail GX2 shader '{}' in supplied Minecraft.Client.rpx (ensure Update v688)",
        sh.name
    )
}

fn scan_raw_blob_in_retail(
    ret: &RpxImage,
    blob: &RawBlobSplice,
    cancel: &AtomicBool,
) -> Result<u32> {
    let ro_idx = ret.section_index(".rodata")?;
    let ro = &ret.inflated[ro_idx];
    let base_va = ret.shdrs[ro_idx].addr;
    let size = blob.size;
    ensure!(ro.len() >= size, "Retail .rodata too small for {}", blob.name);

    match blob.locator.as_str() {
        "gfx2_magic" => {
            let mut pos = 0usize;
            let mut iters = 0usize;
            while pos + size <= ro.len() {
                if (iters & 0xFFFF) == 0 && cancel.load(Ordering::Relaxed) {
                    bail!("Build cancelled by user (cancelled)");
                }
                iters += 1;
                if &ro[pos..pos + 4] == b"Gfx2"
                    && sha256_hex(&ro[pos..pos + size]).eq_ignore_ascii_case(&blob.sha256)
                {
                    return Ok(base_va + pos as u32);
                }
                pos += 4;
            }
        }
        "utf16be_ascii_nul" => {
            let nchars = (size / 2).saturating_sub(1);
            let mut off = 0usize;
            let mut iters = 0usize;
            while off + size <= ro.len() {
                if (iters & 0xFFFF) == 0 && cancel.load(Ordering::Relaxed) {
                    bail!("Build cancelled by user (cancelled)");
                }
                iters += 1;
                if ro[off + size - 2] == 0 && ro[off + size - 1] == 0 {
                    let mut printable = true;
                    for k in 0..nchars {
                        let hi = ro[off + 2 * k];
                        let lo = ro[off + 2 * k + 1];
                        if hi != 0 || !(0x20..=0x7E).contains(&lo) {
                            printable = false;
                            break;
                        }
                    }
                    if printable
                        && sha256_hex(&ro[off..off + size]).eq_ignore_ascii_case(&blob.sha256)
                    {
                        return Ok(base_va + off as u32);
                    }
                }
                off += 2;
            }
        }
        _ => {
            // Try align_hint (32), then 4, then 1
            for step in [blob.align_hint.max(1), 4, 1] {
                let mut off = 0usize;
                let mut iters = 0usize;
                while off + size <= ro.len() {
                    if (iters & 0xFFFF) == 0 && cancel.load(Ordering::Relaxed) {
                        bail!("Build cancelled by user (cancelled)");
                    }
                    iters += 1;
                    if sha256_hex(&ro[off..off + size]).eq_ignore_ascii_case(&blob.sha256) {
                        return Ok(base_va + off as u32);
                    }
                    off += step;
                }
            }
        }
    }

    bail!(
        "Could not locate retail data blob '{}' in supplied Minecraft.Client.rpx (ensure Update v688)",
        blob.name
    )
}

fn splice_dualscreen_rpx(
    pack: &PatchPack,
    retail_rpx_bytes: &[u8],
    force_scan: bool,
    cancel: &AtomicBool,
) -> Result<(Vec<u8>, SpliceRecipe, Vec<String>)> {
    let manifest = pack.manifest();
    ensure!(
        manifest.game_id == GAME_ID,
        "Patch pack gameId mismatch: expected '{GAME_ID}', got '{}'",
        manifest.game_id
    );

    let recipe_bytes = pack.read_entry("splice-recipe.json")?;
    let template_bytes = pack.read_entry("template.rpx")?;

    // Strict manifest integrity checks for both embedded files
    if let Some(files) = manifest.extra.get("files") {
        if let Some(exp_tpl) = files
            .get("template_rpx")
            .and_then(|v| v.get("sha256"))
            .and_then(|v| v.as_str())
        {
            ensure!(
                sha256_hex(&template_bytes).eq_ignore_ascii_case(exp_tpl),
                "Patch pack template.rpx SHA-256 verification failed"
            );
        }
        if let Some(exp_rec) = files
            .get("splice_recipe")
            .and_then(|v| v.get("sha256"))
            .and_then(|v| v.as_str())
        {
            ensure!(
                sha256_hex(&recipe_bytes).eq_ignore_ascii_case(exp_rec),
                "Patch pack splice-recipe.json SHA-256 verification failed"
            );
        }
    }

    let recipe: SpliceRecipe =
        serde_json::from_slice(&recipe_bytes).context("Invalid splice-recipe.json in .ppack")?;
    ensure!(
        recipe.schema_version == 1,
        "Unsupported splice-recipe schema_version {}",
        recipe.schema_version
    );

    let mut tpl = RpxImage::parse(&template_bytes).context("Failed to parse template.rpx")?;
    let ret = RpxImage::parse(retail_rpx_bytes)
        .context("Failed to parse user's retail Minecraft.Client.rpx")?;

    let retail_sha = sha256_hex(retail_rpx_bytes);
    let use_fast_path = !force_scan
        && retail_rpx_bytes.len() == recipe.known_retail_v688.size
        && retail_sha.eq_ignore_ascii_case(&recipe.known_retail_v688.sha256);

    let mut modified_sections: BTreeSet<usize> = BTreeSet::new();
    let mut spliced_bytes_total: usize = 0;

    // 1. Splice all 33 GX2 shaders (31 Renderer + 2 FFLiCopySurface)
    for sh in &recipe.shaders {
        if cancel.load(Ordering::Relaxed) {
            bail!("Build cancelled by user (cancelled)");
        }
        let nreg: usize = if sh.kind == "vertex" { 52 } else { 41 };
        let nwords = nreg + if sh.kind == "vertex" { 25 } else { 17 };

        let ret_obj_va = if use_fast_path {
            parse_hex_u32(&sh.retail_v688_obj_va)?
        } else {
            scan_shader_in_retail(&ret, sh, cancel)?
        };
        let our_obj_va = parse_hex_u32(&sh.our_obj_va)?;
        let our_prog_va = parse_hex_u32(&sh.our_prog_va)?;

        let rw = ret.read_words_va(ret_obj_va, nwords)?;
        let prog_size = rw[nreg] as usize;
        let ret_prog_va = rw[nreg + 1];
        ensure!(
            prog_size == sh.prog_size,
            "Retail shader '{}' program size mismatch ({prog_size} != {})",
            sh.name,
            sh.prog_size
        );

        let prog_bytes = ret.read_va(ret_prog_va, prog_size)?;
        ensure!(
            sha256_hex(prog_bytes).eq_ignore_ascii_case(&sh.prog_sha256),
            "Retail shader '{}' microcode SHA-256 mismatch (not Update v688?)",
            sh.name
        );
        let regs_bytes = ret.read_va(ret_obj_va, nreg * 4)?;
        ensure!(
            sha256_hex(regs_bytes).eq_ignore_ascii_case(&sh.regs_sha256),
            "Retail shader '{}' registers SHA-256 mismatch",
            sh.name
        );

        // Write GPU microcode program
        modified_sections.insert(tpl.write_va(our_prog_va, prog_bytes)?);
        spliced_bytes_total += prog_bytes.len();

        // Write registers + all non-pointer scalar fields
        for (i, &word) in rw.iter().enumerate() {
            if i >= nreg && is_ptr_word(&sh.kind, i - nreg) {
                continue;
            }
            let wbytes = word.to_be_bytes();
            modified_sections.insert(tpl.write_va(our_obj_va + (i as u32) * 4, &wbytes)?);
            spliced_bytes_total += 4;
        }

        // Write uniform / sampler / attrib scalar metadata (skipping word 0 name pointer)
        if sh.uniform_count > 0 {
            let ret_u_va = rw[nreg + 6];
            let our_u_va = parse_hex_u32(
                sh.our_uniforms_va
                    .as_deref()
                    .context("Missing our_uniforms_va")?,
            )?;
            for k in 0..sh.uniform_count {
                let off = (k as u32) * 20 + 4;
                let data = ret.read_va(ret_u_va + off, 16)?;
                modified_sections.insert(tpl.write_va(our_u_va + off, data)?);
                spliced_bytes_total += 16;
            }
        }
        if sh.sampler_count > 0 {
            let ret_s_va = rw[nreg + 12];
            let our_s_va = parse_hex_u32(
                sh.our_samplers_va
                    .as_deref()
                    .context("Missing our_samplers_va")?,
            )?;
            for k in 0..sh.sampler_count {
                let off = (k as u32) * 12 + 4;
                let data = ret.read_va(ret_s_va + off, 8)?;
                modified_sections.insert(tpl.write_va(our_s_va + off, data)?);
                spliced_bytes_total += 8;
            }
        }
        if sh.attrib_count > 0 {
            let ret_a_va = rw[nreg + 14];
            let our_a_va = parse_hex_u32(
                sh.our_attribs_va
                    .as_deref()
                    .context("Missing our_attribs_va")?,
            )?;
            for k in 0..sh.attrib_count {
                let off = (k as u32) * 16 + 4;
                let data = ret.read_va(ret_a_va + off, 12)?;
                modified_sections.insert(tpl.write_va(our_a_va + off, data)?);
                spliced_bytes_total += 12;
            }
        }
    }

    // 2. Splice all 5 raw .rodata blobs (2 MiiIcon Gfx2 shaders + 3 keys/tables)
    for blob in &recipe.raw_blobs {
        if cancel.load(Ordering::Relaxed) {
            bail!("Build cancelled by user (cancelled)");
        }
        let ret_va = if use_fast_path {
            parse_hex_u32(&blob.retail_v688_va)?
        } else {
            scan_raw_blob_in_retail(&ret, blob, cancel)?
        };
        let our_va = parse_hex_u32(&blob.our_va)?;
        let data = ret.read_va(ret_va, blob.size)?;
        ensure!(
            sha256_hex(data).eq_ignore_ascii_case(&blob.sha256),
            "Retail blob '{}' SHA-256 mismatch (not Update v688?)",
            blob.name
        );
        modified_sections.insert(tpl.write_va(our_va, data)?);
        spliced_bytes_total += data.len();
    }

    ensure!(
        spliced_bytes_total == recipe.total_spliced_bytes,
        "Spliced byte count mismatch: got {spliced_bytes_total}, expected {}",
        recipe.total_spliced_bytes
    );

    // 3. Cryptographically verify EVERY uncompressed ELF section before repacking!
    for (idx_str, exp) in &recipe.expected_output.sections {
        let idx: usize = idx_str.parse().context("Invalid section index in recipe")?;
        if tpl.shdrs[idx].kind == SHT_RPL_CRCS {
            continue;
        }
        let sec = &tpl.inflated[idx];
        ensure!(
            sec.len() == exp.inflated_size,
            "Reconstructed RPX section {} ({}) size mismatch ({} != {})",
            idx,
            exp.name,
            sec.len(),
            exp.inflated_size
        );
        let got_sha = sha256_hex(sec);
        ensure!(
            got_sha.eq_ignore_ascii_case(&exp.inflated_sha256),
            "Reconstructed RPX section {} ({}) SHA-256 mismatch (got {got_sha}, expected {})",
            idx,
            exp.name,
            exp.inflated_sha256
        );
    }

    let rebuilt = tpl.repack(&modified_sections)?;

    // 4. Re-parse & re-inflate the repacked RPX and cryptographically verify ALL expected
    //    ELF sections (all 37 non-empty sections) + SHT_RPL_CRCS as hard requirements!
    let verified = RpxImage::parse(&rebuilt)
        .context("Failed to re-parse repacked DualScreen RPX for section verification")?;
    ensure!(
        !recipe.expected_output.sections.is_empty(),
        "Patch pack splice-recipe.json has no expected output sections"
    );
    let mut crc_verified = false;
    for (idx_str, exp) in &recipe.expected_output.sections {
        let idx: usize = idx_str.parse().context("Invalid section index in recipe")?;
        let hdr = verified
            .shdrs
            .get(idx)
            .with_context(|| format!("Repacked RPX missing section {idx} ({})", exp.name))?;
        let sec = &verified.inflated[idx];
        ensure!(
            sec.len() == exp.inflated_size,
            "Re-inflated RPX section {} ({}) size mismatch ({} != {})",
            idx,
            exp.name,
            sec.len(),
            exp.inflated_size
        );
        let got_sha = sha256_hex(sec);
        ensure!(
            got_sha.eq_ignore_ascii_case(&exp.inflated_sha256),
            "Re-inflated RPX section {} ({}) SHA-256 mismatch (got {got_sha}, expected {})",
            idx,
            exp.name,
            exp.inflated_sha256
        );
        if hdr.kind == SHT_RPL_CRCS {
            crc_verified = true;
        }
    }
    ensure!(
        crc_verified,
        "Reconstructed RPX SHT_RPL_CRCS section was not verified against recipe"
    );

    // 5. Check full compressed RPX byte-for-byte SHA-256 parity with stock zlib 1.3.1:
    //    strict assertion in tests, non-fatal warning at runtime if zlib version differs slightly.
    #[allow(unused_mut)]
    let mut splice_warnings = Vec::new();
    let final_sha = sha256_hex(&rebuilt);
    let compressed_parity = rebuilt.len() == recipe.expected_output.reference_zlib6_rpx_size
        && final_sha.eq_ignore_ascii_case(&recipe.expected_output.reference_zlib6_rpx_sha256);

    #[cfg(test)]
    ensure!(
        compressed_parity,
        "Rebuilt Minecraft.Client.rpx SHA-256 parity check failed (size={} expected={}, sha={final_sha} expected={})",
        rebuilt.len(),
        recipe.expected_output.reference_zlib6_rpx_size,
        recipe.expected_output.reference_zlib6_rpx_sha256
    );

    #[cfg(not(test))]
    if !compressed_parity {
        let exp_prefix = &recipe.expected_output.reference_zlib6_rpx_sha256
            [..12.min(recipe.expected_output.reference_zlib6_rpx_sha256.len())];
        splice_warnings.push(format!(
            "Rebuilt RPX verified 100% identical across all {} re-inflated ELF sections + SHT_RPL_CRCS, but the final zlib-compressed stream differed slightly (size={} vs {}, sha={}… vs {}…) — likely due to zlib version differences.",
            recipe.expected_output.sections.len(),
            rebuilt.len(),
            recipe.expected_output.reference_zlib6_rpx_size,
            &final_sha[..12],
            exp_prefix
        ));
    }

    Ok((rebuilt, recipe, splice_warnings))
}

// ============================================================================
// XML Inspection & Exact Standalone WUP Patching
// ============================================================================

fn extract_xml_tag_value(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut search_from = 0usize;
    while let Some(rel) = xml[search_from..].find(&open) {
        let candidate = search_from + rel;
        let after_name = candidate + open.len();
        let next = xml.as_bytes().get(after_name).copied()?;
        // Ensure we matched `<tag>`, `<tag ...>`, or `<tag/>`, not `<tag_other>`
        if next != b'>' && !next.is_ascii_whitespace() && next != b'/' {
            search_from = after_name;
            continue;
        }
        let rest = &xml[after_name..];
        let gt = rest.find('>')?;
        // Self-closing `<tag ... />` has empty text content
        if rest[..gt].trim_end().ends_with('/') {
            search_from = after_name + gt + 1;
            continue;
        }
        let after_gt = &rest[gt + 1..];
        let end = after_gt.find(&close)?;
        let val = after_gt[..end].trim();
        if !val.is_empty() {
            return Some(val.to_string());
        }
        search_from = after_name + gt + 1 + end + close.len();
    }
    None
}

fn extract_wuhb_meta_strings(meta_xml_str: &str) -> (String, String, String) {
    let long_name = extract_xml_tag_value(meta_xml_str, "longname_en")
        .or_else(|| extract_xml_tag_value(meta_xml_str, "longname_ja"))
        .unwrap_or_else(|| "Minecraft: Wii U Edition".to_string());
    let short_name = extract_xml_tag_value(meta_xml_str, "shortname_en")
        .or_else(|| extract_xml_tag_value(meta_xml_str, "shortname_ja"))
        .unwrap_or_else(|| "Minecraft: Wii U Edition".to_string());
    let author = extract_xml_tag_value(meta_xml_str, "publisher_en")
        .or_else(|| extract_xml_tag_value(meta_xml_str, "publisher_ja"))
        .unwrap_or_else(|| "Mojang / 4J Studios".to_string());
    (long_name, short_name, author)
}

fn replace_xml_tag_value(xml: &str, tag: &str, new_val: &str) -> Result<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut search_from = 0usize;
    let start = loop {
        let rel = xml[search_from..]
            .find(&open)
            .with_context(|| format!("XML missing <{tag}> element"))?;
        let candidate = search_from + rel;
        let next = xml.as_bytes().get(candidate + open.len()).copied();
        if next.is_some_and(|b| b == b'>' || b.is_ascii_whitespace()) {
            break candidate;
        }
        search_from = candidate + open.len();
    };
    let rest = &xml[start + open.len()..];
    let gt_rel = rest
        .find('>')
        .with_context(|| format!("Malformed <{tag}> opening tag"))?;
    let val_start = start + open.len() + gt_rel + 1;
    let end_rel = xml[val_start..]
        .find(&close)
        .with_context(|| format!("XML missing </{tag}> closing tag"))?;
    let val_end = val_start + end_rel;

    let mut out = String::with_capacity(xml.len() + new_val.len());
    out.push_str(&xml[..val_start]);
    out.push_str(new_val);
    out.push_str(&xml[val_end..]);
    Ok(out)
}

/// Patch retail Update v688 `code/app.xml` for standalone DualScreen WUP install.
/// Produces 100% byte-for-byte parity with the proven live `Minecraft_WiiU-WUP.zip::00000001.app`!
fn patch_app_xml_for_wup(raw: &[u8], region: RegionSpec) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(raw).context("code/app.xml is not valid UTF-8")?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut s = text.replace("\r\n", "\n");
    s = s.replacen(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<?xml version='1.0' encoding='utf-8'?>",
        1,
    );
    s = replace_xml_tag_value(&s, "title_id", region.base_title_id)?;
    s = replace_xml_tag_value(&s, "title_version", "000002B0")?;
    s = replace_xml_tag_value(&s, "app_type", "80000000")?;
    s = replace_xml_tag_value(&s, "group_id", region.group_id)?;
    while s.ends_with('\n') {
        s.pop();
    }
    Ok(s.into_bytes())
}

/// Patch retail Update v688 `meta/meta.xml` to Region-Free (`FFFFFFFF`) for standalone WUP install.
/// Produces 100% byte-for-byte parity with the proven live `Minecraft_WiiU-WUP.zip::00000003.app`!
fn patch_meta_xml_for_wup(raw: &[u8], region: RegionSpec) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(raw).context("meta/meta.xml is not valid UTF-8")?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut s = text.replace("\r\n", "\n");
    s = s.replacen(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<?xml version='1.0' encoding='utf-8'?>",
        1,
    );
    s = replace_xml_tag_value(&s, "title_id", region.base_title_id)?;
    s = replace_xml_tag_value(&s, "title_version", "688")?;
    s = replace_xml_tag_value(&s, "group_id", region.group_id)?;
    s = replace_xml_tag_value(&s, "region", "FFFFFFFF")?;
    s = s.replace(
        "<mastering_date type=\"string\" length=\"32\"></mastering_date>",
        "<mastering_date type=\"string\" length=\"32\" />",
    );
    s = s.replace(
        "<ext_dev_etc_name type=\"string\" length=\"512\"></ext_dev_etc_name>",
        "<ext_dev_etc_name type=\"string\" length=\"512\" />",
    );
    while s.ends_with('\n') {
        s.pop();
    }
    Ok(s.into_bytes())
}

// ============================================================================
// Multi-Source, Multi-Format Title Root Discovery (.wua / Loadiine / ZIP / WUP)
// ============================================================================

#[derive(Clone)]
struct TitleRoot {
    source: Arc<dyn VirtualSource>,
    region: Option<RegionSpec>,
    app_title_id: Option<String>,
    meta_title_id: Option<String>,
    app_type: Option<String>,
    product_code: Option<String>,
    version: Option<u32>,
    rpx_path: Option<String>,
    app_xml_path: Option<String>,
    cos_xml_path: Option<String>,
    meta_xml_path: Option<String>,
    meta_files: BTreeMap<String, String>,    // "meta/..." -> full source path
    content_files: BTreeMap<String, String>, // "content/..." -> full source path
    has_base_music: bool,
}

impl TitleRoot {
    fn is_dlc(&self) -> bool {
        let tid_is_dlc = self
            .app_title_id
            .as_deref()
            .is_some_and(|t| t.starts_with("0005000C"))
            || self
                .meta_title_id
                .as_deref()
                .is_some_and(|t| t.starts_with("0005000C"));
        let prod_is_dlc = self
            .product_code
            .as_deref()
            .is_some_and(|p| p.trim().to_ascii_uppercase().starts_with("WUP-M-AUM"));
        let app_type_is_dlc = self
            .app_type
            .as_deref()
            .is_some_and(|at| at.trim().eq_ignore_ascii_case("0800000E"));
        tid_is_dlc || prod_is_dlc || app_type_is_dlc
    }

    fn is_base_title_id(&self) -> bool {
        self.app_title_id
            .as_deref()
            .is_some_and(|t| t.starts_with("00050000"))
    }

    fn is_update_title_id(&self) -> bool {
        self.app_title_id
            .as_deref()
            .is_some_and(|t| t.starts_with("0005000E"))
            || self
                .app_type
                .as_deref()
                .is_some_and(|at| at.trim().eq_ignore_ascii_case("0800001B"))
    }

    fn has_required_code_meta(&self) -> bool {
        self.rpx_path.is_some()
            && self.app_xml_path.is_some()
            && self.cos_xml_path.is_some()
            && self.meta_xml_path.is_some()
    }

    fn is_update_v688(&self) -> bool {
        if self.is_dlc() {
            return false;
        }
        if self.version == Some(REQUIRED_UPDATE_VERSION) {
            return true;
        }
        if let Some(ref rpx) = self.rpx_path {
            if self.source.file_size(rpx).ok() == Some(RETAIL_V688_RPX_SIZE) {
                return true;
            }
        }
        false
    }

    fn is_base_like(&self) -> bool {
        if self.is_dlc() {
            return false;
        }
        if self.is_update_title_id() {
            // Reject 0005000E updates unless pre-merged with base-exclusive music AND >= 300 files
            // (keeps pre-merged AUMEDU Base v48 working while rejecting old Update-only dumps).
            return self.has_base_music && self.content_files.len() >= 300;
        }
        if self.has_base_music {
            return true;
        }
        if self.is_base_title_id() && self.content_files.len() >= 300 {
            return true;
        }
        false
    }

    fn is_merged_complete(&self) -> bool {
        !self.is_dlc()
            && self.is_update_v688()
            && self.has_base_music
            && self.content_files.len() >= 1000
    }
}

fn discover_title_roots(sources: &[Arc<dyn VirtualSource>]) -> Result<Vec<TitleRoot>> {
    let mut roots: Vec<TitleRoot> = Vec::new();

    for src in sources {
        let entries = src.list_entries()?;

        // Find every candidate title root prefix containing exact `meta/meta.xml`,
        // `code/Minecraft.Client.rpx`, or `code/app.xml` (using `strip_suffix`, never `rfind`,
        // so backup files like `meta/meta.xml.bak` never match).
        let mut prefixes: BTreeSet<String> = BTreeSet::new();
        for e in &entries {
            let lower = e.path.to_ascii_lowercase();
            if lower == "meta/meta.xml"
                || lower == "code/minecraft.client.rpx"
                || lower == "code/app.xml"
            {
                prefixes.insert(String::new());
            } else if let Some(prefix_lower) = lower
                .strip_suffix("/meta/meta.xml")
                .or_else(|| lower.strip_suffix("/code/minecraft.client.rpx"))
                .or_else(|| lower.strip_suffix("/code/app.xml"))
            {
                prefixes.insert(format!("{}/", &e.path[..prefix_lower.len()]));
            }
        }

        for prefix in prefixes {
            let mut rpx_path = None;
            let mut app_xml_path = None;
            let mut cos_xml_path = None;
            let mut meta_xml_path = None;
            let mut meta_files = BTreeMap::new();
            let mut content_files = BTreeMap::new();
            let mut has_base_music = false;

            for e in &entries {
                let Some(rel) = e.path.strip_prefix(&prefix) else {
                    continue;
                };
                if rel.is_empty() || is_ignored_junk_file(rel) {
                    continue;
                }
                let lower = rel.to_ascii_lowercase();
                if lower == "code/minecraft.client.rpx" {
                    rpx_path = Some(e.path.clone());
                } else if lower == "code/app.xml" {
                    app_xml_path = Some(e.path.clone());
                } else if lower == "code/cos.xml" {
                    cos_xml_path = Some(e.path.clone());
                } else if lower.starts_with("meta/") && !rel[5..].contains('/') {
                    let raw_meta = format!("meta/{}", &rel[5..]);
                    let norm_meta = canonicalize_meta_path(&raw_meta)
                        .map(str::to_string)
                        .unwrap_or(raw_meta);
                    if lower == "meta/meta.xml" {
                        meta_xml_path = Some(e.path.clone());
                    }
                    meta_files.insert(norm_meta, e.path.clone());
                } else if lower.starts_with("content/") {
                    let after_content = &rel[8..];
                    if let Some(top) = after_content.split('/').next() {
                        if CONTENT_TOP_DIRS.iter().any(|d| d.eq_ignore_ascii_case(top)) {
                            // Base-exclusive music tracks (0 overlap with Update v688's 52 minigame tracks)
                            if lower == "content/music/music/hal1.binka"
                                || lower == "content/music/cds/13.binka"
                            {
                                has_base_music = true;
                            }
                            content_files
                                .insert(format!("content/{after_content}"), e.path.clone());
                        }
                    }
                }
            }

            // Parse XML metadata to determine if this title root is Minecraft: Wii U Edition!
            let mut meta_title_id = None;
            let mut app_title_id = None;
            let mut app_type = None;
            let mut version = None;
            let mut product_code = None;
            let mut longname = None;

            if let Some(ref mp) = meta_xml_path {
                if let Ok(bytes) = src.read_file(mp) {
                    let text = String::from_utf8_lossy(&bytes);
                    meta_title_id =
                        extract_xml_tag_value(&text, "title_id").map(|s| s.to_ascii_uppercase());
                    version = extract_xml_tag_value(&text, "title_version")
                        .and_then(|s| s.parse::<u32>().ok());
                    product_code = extract_xml_tag_value(&text, "product_code");
                    longname = extract_xml_tag_value(&text, "longname_en")
                        .or_else(|| extract_xml_tag_value(&text, "longname_ja"));
                }
            }
            if let Some(ref ap) = app_xml_path {
                if let Ok(bytes) = src.read_file(ap) {
                    let text = String::from_utf8_lossy(&bytes);
                    app_title_id =
                        extract_xml_tag_value(&text, "title_id").map(|s| s.to_ascii_uppercase());
                    app_type =
                        extract_xml_tag_value(&text, "app_type").map(|s| s.to_ascii_uppercase());
                    if version.is_none() || version == Some(0) {
                        if let Some(app_ver) = extract_xml_tag_value(&text, "title_version")
                            .and_then(|s| {
                                let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
                                u32::from_str_radix(clean, 16).ok()
                            })
                        {
                            if app_ver > 0 || version.is_none() {
                                version = Some(app_ver);
                            }
                        }
                    }
                }
            }

            let region = app_title_id
                .as_deref()
                .and_then(region_for_title_id)
                .or_else(|| meta_title_id.as_deref().and_then(region_for_title_id))
                .or_else(|| product_code.as_deref().and_then(region_for_product_code));

            let looks_like_mc = region.is_some()
                || rpx_path.is_some()
                || product_code.as_deref().is_some_and(|p| {
                    let up = p.trim().to_ascii_uppercase();
                    up.starts_with("WUP-M-AUM") || up.starts_with("WUP-P-AUM")
                })
                || longname.as_deref().is_some_and(|n| {
                    n.to_ascii_lowercase().contains("minecraft") || n.contains("マインクラフト")
                });

            if !looks_like_mc {
                continue;
            }

            roots.push(TitleRoot {
                source: Arc::clone(src),
                region,
                app_title_id,
                meta_title_id,
                app_type,
                product_code,
                version,
                rpx_path,
                app_xml_path,
                cos_xml_path,
                meta_xml_path,
                meta_files,
                content_files,
                has_base_music,
            });
        }
    }

    Ok(roots)
}

struct ResolvedMinecraftPair {
    base: Option<TitleRoot>,
    update: Option<TitleRoot>,
    merged_single: Option<TitleRoot>,
    dlc_roots: Vec<TitleRoot>,
    other_update_versions: Vec<u32>,
    incomplete_root_count: usize,
    standalone_rpx: Option<(Arc<dyn VirtualSource>, String)>,
}

fn resolve_inputs(sources: &[Arc<dyn VirtualSource>]) -> Result<ResolvedMinecraftPair> {
    let roots = discover_title_roots(sources)?;

    let mut merged_single: Option<TitleRoot> = None;
    let mut update: Option<TitleRoot> = None;
    let mut base: Option<TitleRoot> = None;
    let mut dlc_roots: Vec<TitleRoot> = Vec::new();
    let mut other_update_versions = Vec::new();
    let mut incomplete_root_count = 0usize;

    for root in roots {
        if root.is_dlc() {
            dlc_roots.push(root);
            continue;
        }
        incomplete_root_count += 1;
        if root.is_merged_complete() {
            let should_replace = match &merged_single {
                None => true,
                Some(existing) => {
                    (!existing.has_required_code_meta() && root.has_required_code_meta())
                        || (existing.has_required_code_meta() == root.has_required_code_meta()
                            && root.content_files.len() > existing.content_files.len())
                }
            };
            if should_replace {
                merged_single = Some(root);
            }
            continue;
        }
        if root.is_update_v688() {
            let should_replace = match &update {
                None => true,
                Some(existing) => {
                    (!existing.has_required_code_meta() && root.has_required_code_meta())
                        || (existing.has_required_code_meta() == root.has_required_code_meta()
                            && root.content_files.len() > existing.content_files.len())
                }
            };
            if should_replace {
                update = Some(root);
            }
            continue;
        }
        if root.is_base_like() {
            let should_replace = match &base {
                None => true,
                Some(existing) => {
                    // Strictly prefer real 00050000 Base over non-00050000 roots (e.g. pre-merged 0005000E)
                    let new_is_00050000 = root.is_base_title_id();
                    let old_is_00050000 = existing.is_base_title_id();
                    if new_is_00050000 != old_is_00050000 {
                        new_is_00050000
                    } else {
                        root.content_files.len() > existing.content_files.len()
                    }
                }
            };
            if should_replace {
                base = Some(root);
            }
            continue;
        }
        if let Some(v) = root.version {
            other_update_versions.push(v);
        }
    }

    let mut standalone_rpx = None;
    if merged_single.is_none()
        && update.is_none()
        && base.is_none()
        && dlc_roots.is_empty()
    {
        for src in sources {
            if matches!(src.kind(), InputKind::Rpx | InputKind::SingleFile) {
                if let Ok(files) = src.list_files() {
                    if let Some(f) = files
                        .into_iter()
                        .find(|p| p.to_ascii_lowercase().ends_with(".rpx"))
                    {
                        if f.to_ascii_lowercase().contains("minecraft")
                            || src.file_size(&f).ok() == Some(RETAIL_V688_RPX_SIZE)
                        {
                            standalone_rpx = Some((Arc::clone(src), f));
                            break;
                        }
                    }
                }
            }
        }
    }

    Ok(ResolvedMinecraftPair {
        base,
        update,
        merged_single,
        dlc_roots,
        other_update_versions,
        incomplete_root_count,
        standalone_rpx,
    })
}

fn format_dlc_note(dlc_roots: &[TitleRoot]) -> Option<String> {
    if dlc_roots.is_empty() {
        return None;
    }
    let labels: Vec<String> = dlc_roots
        .iter()
        .map(|r| {
            let tid = r
                .app_title_id
                .as_deref()
                .or(r.meta_title_id.as_deref())
                .or_else(|| r.region.map(|reg| reg.dlc_title_id))
                .unwrap_or("0005000C");
            match (r.region, r.version) {
                (Some(reg), Some(v)) if v > 0 => format!("{} {} v{}", reg.code, tid, v),
                (Some(reg), _) => format!("{} {}", reg.code, tid),
                (None, Some(v)) if v > 0 => format!("{} v{}", tid, v),
                (None, _) => tid.to_string(),
            }
        })
        .collect();
    Some(format!(
        "Detected retail DLC package{} ({}) — DLC add-ons are separate from Base + Update v688 and are skipped during DualScreen builds.",
        if dlc_roots.len() == 1 { "" } else { "s" },
        labels.join(", ")
    ))
}

fn missing_mandatory_meta_files(
    merged_meta: &BTreeMap<String, (Arc<dyn VirtualSource>, String)>,
) -> Vec<&'static str> {
    let mut missing = Vec::new();
    for &req in &MANDATORY_META_FILES {
        let present_non_empty = merged_meta
            .get(req)
            .is_some_and(|(src, fp)| src.file_size(fp).ok().is_some_and(|sz| sz > 0));
        if !present_non_empty {
            missing.push(req);
        }
    }
    missing
}

fn missing_ready_requirements(
    base_opt: Option<&TitleRoot>,
    upd: &TitleRoot,
    merged_content_count: usize,
) -> Vec<String> {
    let mut missing = Vec::new();
    if upd.rpx_path.is_none() {
        missing.push("code/Minecraft.Client.rpx".to_string());
    }
    if upd.app_xml_path.is_none() {
        missing.push("code/app.xml".to_string());
    }
    if upd.cos_xml_path.is_none() {
        missing.push("code/cos.xml".to_string());
    }
    let upd_has_meta_xml = upd
        .meta_xml_path
        .as_deref()
        .is_some_and(|p| upd.source.file_size(p).ok().is_some_and(|sz| sz > 0));
    if !upd_has_meta_xml {
        missing.push("meta/meta.xml".to_string());
    }
    let meta_merge = merge_and_canonicalize_meta(base_opt, upd);
    for req in missing_mandatory_meta_files(&meta_merge.merged) {
        if req == "meta/meta.xml" && !upd_has_meta_xml {
            continue;
        }
        missing.push(req.to_string());
    }
    if merged_content_count < EXPECTED_MERGED_CONTENT_FILES {
        missing.push(format!(
            "complete content/ ({merged_content_count}/{EXPECTED_MERGED_CONTENT_FILES} retail files)"
        ));
    }
    missing
}

struct CanonicalContentMerge {
    merged: HashMap<String, (Arc<dyn VirtualSource>, String)>,
    unknown_files: Vec<String>,
}

/// Merge Base + Update `content/*` entries case-insensitively against the canonical 1,112 retail paths
/// in `canonical_order` (`recipe.wuhb_content_order`), skipping non-retail junk and failing cleanly
/// with the first missing paths if any canonical retail file is absent.
fn merge_and_canonicalize_content(
    base_opt: Option<&TitleRoot>,
    upd_root: &TitleRoot,
    canonical_order: &[String],
) -> Result<CanonicalContentMerge> {
    ensure!(
        !canonical_order.is_empty(),
        "Patch pack splice-recipe.json is missing canonical content manifest (wuhb_content_order)"
    );
    let mut lower_to_canonical: HashMap<String, &str> =
        HashMap::with_capacity(canonical_order.len());
    for path in canonical_order {
        lower_to_canonical.insert(path.to_ascii_lowercase(), path.as_str());
    }

    let mut merged: HashMap<String, (Arc<dyn VirtualSource>, String)> =
        HashMap::with_capacity(canonical_order.len());
    let mut unknown_set: BTreeSet<String> = BTreeSet::new();

    let mut ingest = |root: &TitleRoot| {
        for (rel, full_path) in &root.content_files {
            if is_ignored_junk_file(rel) {
                continue;
            }
            let lower = rel.to_ascii_lowercase();
            if let Some(&canonical) = lower_to_canonical.get(&lower) {
                merged.insert(
                    canonical.to_string(),
                    (Arc::clone(&root.source), full_path.clone()),
                );
            } else {
                unknown_set.insert(rel.clone());
            }
        }
    };

    if let Some(base) = base_opt {
        ingest(base);
    }
    ingest(upd_root);

    let missing: Vec<&str> = canonical_order
        .iter()
        .map(String::as_str)
        .filter(|p| !merged.contains_key(*p))
        .collect();
    if !missing.is_empty() {
        let preview: Vec<&str> = missing.iter().copied().take(8).collect();
        let extra = missing.len().saturating_sub(preview.len());
        let suffix = if extra > 0 {
            format!(" (+{extra} more)")
        } else {
            String::new()
        };
        bail!(
            "Merged content/ is incomplete: missing {} of {} required retail files (first missing: {}{}). Ensure both Base and Update v688 dumps are complete.",
            missing.len(),
            canonical_order.len(),
            preview.join(", "),
            suffix
        );
    }

    Ok(CanonicalContentMerge {
        merged,
        unknown_files: unknown_set.into_iter().collect(),
    })
}

struct CanonicalMetaMerge {
    merged: BTreeMap<String, (Arc<dyn VirtualSource>, String)>,
    unknown_files: Vec<String>,
}

/// Merge Base + Update `meta/*` entries case-insensitively against the 27 canonical retail meta filenames,
/// guaranteeing Update overrides Base regardless of casing and skipping non-retail junk files.
fn merge_and_canonicalize_meta(
    base_opt: Option<&TitleRoot>,
    upd_root: &TitleRoot,
) -> CanonicalMetaMerge {
    let mut by_lower: BTreeMap<String, (String, Arc<dyn VirtualSource>, String)> = BTreeMap::new();
    let mut unknown_set: BTreeSet<String> = BTreeSet::new();

    let mut ingest = |root: &TitleRoot| {
        for (rel, full_path) in &root.meta_files {
            if is_ignored_junk_file(rel) {
                continue;
            }
            if let Some(canonical) = canonicalize_meta_path(rel) {
                by_lower.insert(
                    canonical.to_ascii_lowercase(),
                    (
                        canonical.to_string(),
                        Arc::clone(&root.source),
                        full_path.clone(),
                    ),
                );
            } else if is_known_meta_asset_extension(rel) {
                by_lower.insert(
                    rel.to_ascii_lowercase(),
                    (rel.clone(), Arc::clone(&root.source), full_path.clone()),
                );
            } else {
                unknown_set.insert(rel.clone());
            }
        }
    };

    if let Some(base) = base_opt {
        ingest(base);
    }
    ingest(upd_root);

    let mut merged: BTreeMap<String, (Arc<dyn VirtualSource>, String)> = BTreeMap::new();
    for (_lower, (canonical, src, full_path)) in by_lower {
        merged.insert(canonical, (src, full_path));
    }

    CanonicalMetaMerge {
        merged,
        unknown_files: unknown_set.into_iter().collect(),
    }
}

// ============================================================================
// MinecraftBuilder (`ByoaBuilder` Implementation)
// ============================================================================

pub struct MinecraftBuilder;

impl MinecraftBuilder {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MinecraftBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ByoaBuilder for MinecraftBuilder {
    fn info(&self) -> ByoaGameInfo {
        ByoaGameInfo {
            id: GAME_ID.to_string(),
            slug: "minecraft".to_string(),
            title: "Minecraft: Wii U Edition".to_string(),
            subtitle: "DualScreen Co-op · RedHills C++ · 1080p AMD CAS".to_string(),
            port_version: "Update v688".to_string(),
            title_id: "00050000101D7500".to_string(),
            accent_hex: "#34D399".to_string(),
            supported_outputs: vec![OutputFormat::Wuhb, OutputFormat::Wup, OutputFormat::Decrypted],
            build_available: true,
            legal_source_hint:
                "Your own retail Wii U copy of Minecraft: Wii U Edition (Base + Update v688 — EUR/USA/JPN)"
                    .to_string(),
            accepted_formats_hint:
                ".wua, game folder, .zip, or WUP (with keys.txt / otp.bin)"
                    .to_string(),
            needs_secondary_input: true,
            secondary_input_hint: Some(
                "Update v688 dump (folder / .zip / WUP) — not needed if using a merged .wua or pre-merged folder"
                    .to_string(),
            ),
            default_wuhb_filename: Some("Minecraft.WiiU.wuhb".to_string()),
            default_wup_folder_name: Some("Minecraft_WiiU".to_string()),
            default_decrypted_folder_name: Some("Minecraft_WiiU".to_string()),
            legal_blockers: vec![],
        }
    }

    fn inspect(
        &self,
        source: Arc<dyn VirtualSource>,
        ctx: &InspectContext<'_>,
    ) -> Result<Option<InputInspection>> {
        let mut all_sources = Vec::with_capacity(1 + ctx.extra_sources.len());
        all_sources.push(Arc::clone(&source));
        all_sources.extend(ctx.extra_sources.iter().cloned());

        let resolved = resolve_inputs(&all_sources)?;
        let info = self.info();
        let input_path = source.root_path().to_string_lossy().to_string();
        let input_kind = source.kind();
        let dlc_note = format_dlc_note(&resolved.dlc_roots);

        // Case 1a: Merged single input (.wua / merged folder)
        if let Some(ref merged) = resolved.merged_single {
            let region = merged.region.unwrap_or(REGIONS[0]);
            let rpx_sha = merged
                .rpx_path
                .as_deref()
                .and_then(|p| merged.source.sha256_file(p).ok())
                .map(hex::encode);
            let merged_count = merged
                .content_files
                .keys()
                .map(|k| k.to_ascii_lowercase())
                .collect::<HashSet<_>>()
                .len();
            let missing = missing_ready_requirements(None, merged, merged_count);
            let mut warnings = Vec::new();
            if let Some(ref note) = dlc_note {
                warnings.push(note.clone());
            }
            if !missing.is_empty() {
                return Ok(Some(InputInspection {
                    input_path,
                    input_kind,
                    matched_game_id: Some(info.id),
                    matched_game_title: Some(info.title),
                    detected_version: Some("Base + Update v688 (Merged — Incomplete)".to_string()),
                    detected_region: Some(format!("{} ({})", region.code, region.product_code)),
                    status: InspectionStatus::Incomplete,
                    compatible: false,
                    build_available: true,
                    verified_sha256: rpx_sha,
                    message: format!(
                        "Detected Minecraft: Wii U Edition {} merged copy, but required files are missing: {}.",
                        region.code,
                        missing.join(", ")
                    ),
                    fix_hint: Some(
                        "Re-dump your complete Base + Update v688 title folders (code, content, meta) or provide a complete merged .wua archive."
                            .to_string(),
                    ),
                    warnings,
                    legal_blockers: vec![],
                    supported_outputs: info.supported_outputs,
                    estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                    needs_patch_pack: true,
                    patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                    patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                    extra_details: serde_json::json!({
                        "mode": "merged",
                        "region": region.code,
                        "titleId": region.base_title_id,
                        "contentFiles": merged_count,
                        "missing": missing,
                        "dlcDetected": resolved.dlc_roots.len(),
                    }),
                }));
            }
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some("Base + Update v688 (Merged)".to_string()),
                detected_region: Some(format!("{} ({})", region.code, region.product_code)),
                status: InspectionStatus::Ready,
                compatible: true,
                build_available: true,
                verified_sha256: rpx_sha,
                message: format!(
                    "Verified Minecraft: Wii U Edition {} (merged Base + Update v688, {} content files). Ready for 1-click DualScreen build!",
                    region.code,
                    merged_count
                ),
                fix_hint: None,
                warnings,
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "mode": "merged",
                    "region": region.code,
                    "titleId": region.base_title_id,
                    "contentFiles": merged_count,
                    "dlcDetected": resolved.dlc_roots.len(),
                }),
            }));
        }

        // Case 1b: Base + Update v688 pair
        if let (Some(ref base), Some(ref upd)) = (&resolved.base, &resolved.update) {
            let upd_region = upd.region.or(base.region).unwrap_or(REGIONS[0]);
            let mut warnings = Vec::new();
            if let (Some(br), Some(ur)) = (base.region, upd.region) {
                if br.code != ur.code {
                    warnings.push(format!(
                        "Cross-region pairing detected ({} base + {} Update v688) — all base content files are identical across regions; output metadata will use {} ({}).",
                        br.code, ur.code, ur.code, ur.base_title_id
                    ));
                }
            }
            if let Some(ref note) = dlc_note {
                warnings.push(note.clone());
            }
            let rpx_sha = upd
                .rpx_path
                .as_deref()
                .and_then(|p| upd.source.sha256_file(p).ok())
                .map(hex::encode);
            let mut merged_keys: HashSet<String> = base
                .content_files
                .keys()
                .map(|k| k.to_ascii_lowercase())
                .collect();
            merged_keys.extend(upd.content_files.keys().map(|k| k.to_ascii_lowercase()));

            let missing = missing_ready_requirements(Some(base), upd, merged_keys.len());
            if !missing.is_empty() {
                return Ok(Some(InputInspection {
                    input_path,
                    input_kind,
                    matched_game_id: Some(info.id),
                    matched_game_title: Some(info.title),
                    detected_version: Some(format!(
                        "Base v{} + Update v{} (Incomplete)",
                        base.version.unwrap_or(0),
                        upd.version.unwrap_or(REQUIRED_UPDATE_VERSION)
                    )),
                    detected_region: Some(format!(
                        "{} ({})",
                        upd_region.code, upd_region.product_code
                    )),
                    status: InspectionStatus::Incomplete,
                    compatible: false,
                    build_available: true,
                    verified_sha256: rpx_sha,
                    message: format!(
                        "Detected Minecraft: Wii U Edition {} Base + Update v688, but required files are missing: {}.",
                        upd_region.code,
                        missing.join(", ")
                    ),
                    fix_hint: Some(
                        "Ensure both Base and Update v688 dumps include complete code/ (app.xml, cos.xml, Minecraft.Client.rpx), meta/meta.xml, and all 1,112 content/ files."
                            .to_string(),
                    ),
                    warnings,
                    legal_blockers: vec![],
                    supported_outputs: info.supported_outputs,
                    estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                    needs_patch_pack: true,
                    patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                    patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                    extra_details: serde_json::json!({
                        "mode": "base_plus_update",
                        "region": upd_region.code,
                        "titleId": upd_region.base_title_id,
                        "baseFiles": base.content_files.len(),
                        "updateFiles": upd.content_files.len(),
                        "mergedContentFiles": merged_keys.len(),
                        "missing": missing,
                        "dlcDetected": resolved.dlc_roots.len(),
                    }),
                }));
            }

            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some(format!(
                    "Base v{} + Update v{}",
                    base.version.unwrap_or(0),
                    upd.version.unwrap_or(REQUIRED_UPDATE_VERSION)
                )),
                detected_region: Some(format!("{} ({})", upd_region.code, upd_region.product_code)),
                status: InspectionStatus::Ready,
                compatible: true,
                build_available: true,
                verified_sha256: rpx_sha,
                message: format!(
                    "Verified Minecraft: Wii U Edition {} Base + Update v688 ({} merged content files). Ready for 1-click DualScreen build!",
                    upd_region.code,
                    merged_keys.len()
                ),
                fix_hint: None,
                warnings,
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "mode": "base_plus_update",
                    "region": upd_region.code,
                    "titleId": upd_region.base_title_id,
                    "baseFiles": base.content_files.len(),
                    "updateFiles": upd.content_files.len(),
                    "mergedContentFiles": merged_keys.len(),
                    "dlcDetected": resolved.dlc_roots.len(),
                }),
            }));
        }

        // Case 2: Base game detected, missing Update v688
        if let Some(ref base) = resolved.base {
            let region = base.region.unwrap_or(REGIONS[0]);
            let ver_str = format!("Base v{}", base.version.unwrap_or(0));
            let wrong_upd_note = if !resolved.other_update_versions.is_empty() {
                let vers = resolved
                    .other_update_versions
                    .iter()
                    .map(|v| format!("v{v}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(" (detected incompatible update {vers}; Update v688 is required)")
            } else {
                String::new()
            };
            let mut warnings = Vec::new();
            if let Some(ref note) = dlc_note {
                warnings.push(note.clone());
            }
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some(ver_str.clone()),
                detected_region: Some(format!("{} ({})", region.code, region.product_code)),
                status: InspectionStatus::NeedsExtraInput,
                compatible: false,
                build_available: true,
                verified_sha256: None,
                message: format!(
                    "Detected Minecraft: Wii U Edition {} ({ver_str}, {} base files), but Update v688 is required{wrong_upd_note}.",
                    region.code,
                    base.content_files.len()
                ),
                fix_hint: Some(format!(
                    "Add your Update v688 dump ({}) as the secondary input, or provide a merged .wua archive containing both Base + Update v688.",
                    region.update_title_id
                )),
                warnings,
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "missing": "update_v688",
                    "region": region.code,
                    "expectedUpdateTitleId": region.update_title_id,
                    "dlcDetected": resolved.dlc_roots.len(),
                }),
            }));
        }

        // Case 3: Update v688 detected, missing Base game
        if let Some(ref upd) = resolved.update {
            let region = upd.region.unwrap_or(REGIONS[0]);
            let rpx_sha = upd
                .rpx_path
                .as_deref()
                .and_then(|p| upd.source.sha256_file(p).ok())
                .map(hex::encode);
            let mut warnings = Vec::new();
            if let Some(ref note) = dlc_note {
                warnings.push(note.clone());
            }
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some("Update v688 (Update only)".to_string()),
                detected_region: Some(format!("{} ({})", region.code, region.product_code)),
                status: InspectionStatus::NeedsExtraInput,
                compatible: false,
                build_available: true,
                verified_sha256: rpx_sha,
                message: format!(
                    "Detected Minecraft: Wii U Edition {} Update v688 ({} files), but the Base game dump is also needed for music/base content.",
                    region.code,
                    upd.content_files.len()
                ),
                fix_hint: Some(format!(
                    "Add your Base game dump ({}) alongside Update v688, or provide a merged .wua archive.",
                    region.base_title_id
                )),
                warnings,
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "missing": "base_game",
                    "region": region.code,
                    "expectedBaseTitleId": region.base_title_id,
                    "dlcDetected": resolved.dlc_roots.len(),
                }),
            }));
        }

        // Case 4: Standalone Minecraft.Client.rpx dropped directly
        if let Some((ref rpx_src, ref rpx_file)) = resolved.standalone_rpx {
            let sha = rpx_src.sha256_file(rpx_file).ok().map(hex::encode);
            let is_eur_usa_v688 = sha
                .as_deref()
                .is_some_and(|h| h.eq_ignore_ascii_case(RETAIL_V688_RPX_SHA256));
            let is_valid_wiiu_rpx = rpx_src
                .open_reader(rpx_file)
                .ok()
                .and_then(|mut r| {
                    let mut hdr = [0u8; 6];
                    r.read_exact(&mut hdr).ok()?;
                    Some(&hdr[0..4] == b"\x7fELF" && hdr[4] == 1 && hdr[5] == 2)
                })
                .unwrap_or(false);
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some(if is_eur_usa_v688 {
                    "Standalone Update v688 RPX (EUR/USA)".to_string()
                } else if is_valid_wiiu_rpx {
                    "Standalone Minecraft.Client.rpx (JPN v688 / regional build)".to_string()
                } else {
                    "Standalone Minecraft.Client.rpx (invalid/unrecognized)".to_string()
                }),
                detected_region: None,
                status: InspectionStatus::Incomplete,
                compatible: false,
                build_available: true,
                verified_sha256: sha,
                message: if is_eur_usa_v688 {
                    "Verified retail Update v688 Minecraft.Client.rpx (EUR/USA), but content/ and meta/ folders are required to build a playable .wuhb or WUP.".to_string()
                } else if is_valid_wiiu_rpx {
                    "Detected standalone Wii U Minecraft.Client.rpx (may be JPN Update v688 or another regional build). Full Base + Update v688 code/, content/, and meta/ folders are required to verify and build.".to_string()
                } else {
                    "Detected Minecraft.Client.rpx, but it is not a valid Wii U RPX and lacks content/ and meta/ folders.".to_string()
                },
                fix_hint: Some(
                    "Select your full Base + Update v688 title folders (code/content/meta) or a merged .wua archive."
                        .to_string(),
                ),
                warnings: vec![],
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "standaloneRpx": rpx_file,
                    "eurUsaV688HashMatch": is_eur_usa_v688,
                    "validWiiuRpxHeader": is_valid_wiiu_rpx,
                }),
            }));
        }

        // Case 5: Recognized Minecraft Update with wrong version
        if !resolved.other_update_versions.is_empty() {
            let mut warnings = Vec::new();
            if let Some(ref note) = dlc_note {
                warnings.push(note.clone());
            }
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some(format!("Update v{}", resolved.other_update_versions[0])),
                detected_region: None,
                status: InspectionStatus::VersionMismatch,
                compatible: false,
                build_available: true,
                verified_sha256: None,
                message: format!(
                    "Detected Minecraft: Wii U Edition update v{}, but DualScreen requires Update v688.",
                    resolved.other_update_versions[0]
                ),
                fix_hint: Some("Dump Update v688 from your Wii U console and try again.".to_string()),
                warnings,
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "versions": resolved.other_update_versions,
                    "dlcDetected": resolved.dlc_roots.len(),
                }),
            }));
        }

        // Case 6: Retail DLC package(s) only (never mislabeled as incompatible update!)
        if !resolved.dlc_roots.is_empty() {
            let first = &resolved.dlc_roots[0];
            let region = first.region.unwrap_or(REGIONS[0]);
            let dlc_tid = first
                .app_title_id
                .as_deref()
                .or(first.meta_title_id.as_deref())
                .unwrap_or(region.dlc_title_id);
            let ver_label = match first.version {
                Some(v) if v > 0 => format!("Retail DLC (v{v})"),
                _ => "Retail DLC (AOC)".to_string(),
            };
            let dlc_ids: Vec<String> = resolved
                .dlc_roots
                .iter()
                .map(|r| {
                    r.app_title_id
                        .clone()
                        .or_else(|| r.meta_title_id.clone())
                        .or_else(|| r.region.map(|reg| reg.dlc_title_id.to_string()))
                        .unwrap_or_else(|| "0005000C".to_string())
                })
                .collect();
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some(ver_label),
                detected_region: first
                    .region
                    .map(|r| format!("{} ({})", r.code, r.dlc_product_code)),
                status: InspectionStatus::Incomplete,
                compatible: false,
                build_available: true,
                verified_sha256: None,
                message: format!(
                    "Detected Minecraft: Wii U Edition {} retail DLC package ({dlc_tid}), not a Base game or Update v688. Both Base and Update v688 are required for DualScreen.",
                    region.code
                ),
                fix_hint: Some(format!(
                    "Select your Base game ({}) and Update v688 ({}) dumps, or a merged .wua archive containing Base + Update v688.",
                    region.base_title_id, region.update_title_id
                )),
                warnings: dlc_note.into_iter().collect(),
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({
                    "dlcOnly": true,
                    "dlcDetected": resolved.dlc_roots.len(),
                    "dlcTitleIds": dlc_ids,
                }),
            }));
        }

        // Case 7: Recognized Minecraft folder/archive that is incomplete
        if resolved.incomplete_root_count > 0 {
            return Ok(Some(InputInspection {
                input_path,
                input_kind,
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: None,
                detected_region: None,
                status: InspectionStatus::Incomplete,
                compatible: false,
                build_available: true,
                verified_sha256: None,
                message: "Detected partial Minecraft: Wii U Edition files, but required base content or Update v688 files are missing.".to_string(),
                fix_hint: Some("Select your full Base + Update v688 folders/archives (code, content, meta) or a merged .wua file.".to_string()),
                warnings: vec![],
                legal_blockers: vec![],
                supported_outputs: info.supported_outputs,
                estimated_output_bytes: Some(ESTIMATED_WUP_BYTES),
                needs_patch_pack: true,
                patch_pack_name: Some(PPACK_DISPLAY_NAME.to_string()),
                patch_pack_size_bytes: Some(PPACK_EXPECTED_SIZE),
                extra_details: serde_json::json!({ "incompleteRoots": resolved.incomplete_root_count }),
            }));
        }

        Ok(None)
    }

    fn build(
        &self,
        source: Arc<dyn VirtualSource>,
        format: OutputFormat,
        ctx: &BuildContext<'_>,
    ) -> Result<BuiltArtifact> {
        ctx.check_cancelled()?;

        if format == OutputFormat::Wup {
            if let Some(ref common_key) = ctx.user_keys.wiiu_common_key {
                validate_wiiu_common_key_sha256(common_key)?;
            } else if !ctx.allow_zero_common_key {
                bail!(
                    "NeedsCommonKey: Building Minecraft: Wii U Edition as a WUP Installer package requires your Wii U Common Key (console otp.bin, keys.txt, or 32-character hex key). Provide your key, use Aroma .wuhb (no key required), or pass --allow-zero-key for test output."
                );
            }
        }

        // Step 1: Resolve Base + Update v688 inputs
        ctx.emit(
            GAME_ID,
            "inspecting",
            5.0,
            1,
            4,
            0,
            0,
            "Minecraft.Client.rpx",
            "Resolving retail Base + Update v688 sources…",
        );

        let mut all_sources = Vec::with_capacity(1 + ctx.extra_sources.len());
        all_sources.push(Arc::clone(&source));
        all_sources.extend(ctx.extra_sources.iter().cloned());

        let resolved = resolve_inputs(&all_sources)?;
        let mut warnings = Vec::new();
        if let Some(note) = format_dlc_note(&resolved.dlc_roots) {
            warnings.push(note);
        }

        let (base_opt, upd_root): (Option<TitleRoot>, TitleRoot) =
            match (resolved.merged_single, resolved.base, resolved.update) {
                (Some(merged), _, _) => (None, merged),
                (None, Some(base), Some(upd)) => {
                    if let (Some(br), Some(ur)) = (base.region, upd.region) {
                        if br.code != ur.code {
                            warnings.push(format!(
                                "Merged {} Base content with {} Update v688 (all non-overridden base content files are region-identical).",
                                br.code, ur.code
                            ));
                        }
                    }
                    (Some(base), upd)
                }
                (None, Some(_), None) => {
                    bail!(
                        "Minecraft: Wii U Edition Base game found, but Update v688 is missing. Provide Update v688 as the secondary input or use a merged .wua archive."
                    );
                }
                (None, None, Some(_)) => {
                    bail!(
                        "Minecraft: Wii U Edition Update v688 found, but the Base game dump is missing. Provide your Base game alongside Update v688 or use a merged .wua archive."
                    );
                }
                (None, None, None) => {
                    if !resolved.other_update_versions.is_empty() {
                        bail!(
                            "Detected Minecraft: Wii U Edition update v{}, but DualScreen requires Base + Update v688.",
                            resolved.other_update_versions[0]
                        );
                    }
                    if !resolved.dlc_roots.is_empty() {
                        bail!(
                            "Only Minecraft: Wii U Edition retail DLC (0005000C) was found. Provide both Base game and Update v688 (or a merged .wua archive)."
                        );
                    }
                    bail!(
                        "Could not find a valid Minecraft: Wii U Edition Base + Update v688 copy in the supplied input(s)."
                    );
                }
            };

        let region = upd_root
            .region
            .or_else(|| base_opt.as_ref().and_then(|b| b.region))
            .unwrap_or(REGIONS[0]);

        let retail_rpx_path = upd_root
            .rpx_path
            .as_deref()
            .context("Update v688 dump is missing code/Minecraft.Client.rpx")?;
        let app_xml_path = upd_root
            .app_xml_path
            .as_deref()
            .context("Update v688 dump is missing code/app.xml")?;
        let cos_xml_path = upd_root
            .cos_xml_path
            .as_deref()
            .context("Update v688 dump is missing code/cos.xml")?;
        let meta_xml_path = upd_root
            .meta_xml_path
            .as_deref()
            .context("Update v688 dump is missing meta/meta.xml")?;
        ensure!(
            upd_root.source.file_size(meta_xml_path).unwrap_or(0) > 0,
            "Update v688 meta/meta.xml is empty"
        );

        // Merge & case-insensitively canonicalize meta/* upfront and enforce all 7 mandatory Cafe OS
        // meta/ files BEFORE downloading `.ppack` or splicing RPX.
        let meta_merge = merge_and_canonicalize_meta(base_opt.as_ref(), &upd_root);
        let missing_meta = missing_mandatory_meta_files(&meta_merge.merged);
        ensure!(
            missing_meta.is_empty(),
            "Incomplete meta/ folder: missing required Wii U metadata file(s): {}. Re-dump your complete Base + Update v688 title folders.",
            missing_meta.join(", ")
        );
        if !meta_merge.unknown_files.is_empty() {
            let preview: Vec<&str> = meta_merge
                .unknown_files
                .iter()
                .take(5)
                .map(String::as_str)
                .collect();
            let extra = meta_merge.unknown_files.len().saturating_sub(preview.len());
            let suffix = if extra > 0 {
                format!(" (+{extra} more)")
            } else {
                String::new()
            };
            warnings.push(format!(
                "Skipped {} unknown non-retail file(s) under meta/: {}{}.",
                meta_merge.unknown_files.len(),
                preview.join(", "),
                suffix
            ));
        }
        let merged_meta = meta_merge.merged;

        // Step 2: Fetch or verify clean BYOA `.ppack`
        ctx.check_cancelled()?;
        ctx.emit(
            GAME_ID,
            "downloading_patch",
            10.0,
            2,
            4,
            0,
            PPACK_EXPECTED_SIZE,
            PPACK_DISPLAY_NAME,
            "Loading & verifying clean DualScreen patch pack…",
        );

        let pack_ref = PatchPackRef {
            file_name: PPACK_REMOTE_NAME.to_string(),
            expected_sha256: Some(PPACK_EXPECTED_SHA256.to_string()),
            expected_size: Some(PPACK_EXPECTED_SIZE),
        };
        let pack_path = resolve_or_fetch_patch_pack(
            &pack_ref,
            ctx.patch_pack_override,
            &ctx.cancel,
            &|done, total, name| {
                let pct = if total > 0 {
                    10.0 + (done as f64 / total as f64) * 15.0
                } else {
                    15.0
                };
                ctx.emit(
                    GAME_ID,
                    "downloading_patch",
                    pct,
                    2,
                    4,
                    done,
                    total,
                    name,
                    "Downloading clean Minecraft DualScreen patch pack…",
                );
            },
        )?;
        let pack = PatchPack::open(&pack_path)?;

        // Step 3: Splice all 35 retail/Nintendo shaders + 3 keys/tables into sanitized template.rpx
        ctx.check_cancelled()?;
        ctx.emit(
            GAME_ID,
            "patching",
            28.0,
            3,
            4,
            0,
            RETAIL_V688_RPX_SIZE,
            "code/Minecraft.Client.rpx",
            "Splicing 35 retail GX2/FFL shaders & keys into DualScreen RPX…",
        );

        let retail_rpx_bytes = upd_root.source.read_file(retail_rpx_path)?;
        let (dualscreen_rpx, recipe, splice_warnings) =
            splice_dualscreen_rpx(&pack, &retail_rpx_bytes, false, &ctx.cancel)?;
        warnings.extend(splice_warnings);
        let rpx_sha256 = sha256_hex(&dualscreen_rpx);

        // Merge & case-insensitively canonicalize all 1,112 retail content/* entries against recipe.wuhb_content_order
        let content_merge =
            merge_and_canonicalize_content(base_opt.as_ref(), &upd_root, &recipe.wuhb_content_order)?;
        if !content_merge.unknown_files.is_empty() {
            let preview: Vec<&str> = content_merge
                .unknown_files
                .iter()
                .take(5)
                .map(String::as_str)
                .collect();
            let extra = content_merge.unknown_files.len().saturating_sub(preview.len());
            let suffix = if extra > 0 {
                format!(" (+{extra} more)")
            } else {
                String::new()
            };
            warnings.push(format!(
                "Skipped {} unknown non-retail file(s) under content/: {}{}.",
                content_merge.unknown_files.len(),
                preview.join(", "),
                suffix
            ));
        }
        let merged_content = content_merge.merged;

        // Read small XML files from Update v688
        let raw_app_xml = upd_root.source.read_file(app_xml_path)?;
        let raw_cos_xml = upd_root.source.read_file(cos_xml_path)?;
        let raw_meta_xml = upd_root.source.read_file(meta_xml_path)?;

        // Step 4: Stream-pack requested OutputFormat!
        ctx.check_cancelled()?;
        match format {
            OutputFormat::Wuhb => {
                ctx.emit(
                    GAME_ID,
                    "packing_wuhb",
                    35.0,
                    4,
                    4,
                    0,
                    0,
                    "Minecraft.WiiU.wuhb",
                    "Packing Aroma .wuhb bundle (zero-copy streaming)…",
                );

                let meta_xml_str = String::from_utf8_lossy(&raw_meta_xml);
                let (long_name, short_name, author) = extract_wuhb_meta_strings(&meta_xml_str);

                let read_meta_opt = |rel: &str| -> Result<Option<Vec<u8>>> {
                    if let Some((s, fp)) = merged_meta.get(rel) {
                        Ok(Some(s.read_file(fp)?))
                    } else {
                        Ok(None)
                    }
                };

                let wuhb_meta = WuhbMeta {
                    long_name,
                    short_name,
                    author,
                    icon_tga: read_meta_opt("meta/iconTex.tga")?,
                    boot_tv_tga: read_meta_opt("meta/bootTvTex.tga")?,
                    boot_drc_tga: read_meta_opt("meta/bootDrcTex.tga")?,
                };

                // Order all 1,112 canonical content/* entries according to `wuhb_content_order` for 100% bit-exact parity!
                let mut entries: Vec<WuhbEntry> = Vec::with_capacity(merged_content.len());
                let mut remaining = merged_content;
                for rel in &recipe.wuhb_content_order {
                    if let Some((src_arc, full_path)) = remaining.remove(rel) {
                        entries.push(WuhbEntry {
                            romfs_path: rel.clone(),
                            payload: EntryPayload::from_virtual_source(src_arc, full_path)?,
                        });
                    }
                }

                let spec = WuhbBundleSpec {
                    rpx: EntryPayload::from_bytes(dualscreen_rpx),
                    meta: wuhb_meta,
                    entries,
                };

                let stats = pack_wuhb_with_verify_progress(
                    spec,
                    ctx.destination_path,
                    &ctx.cancel,
                    &|done, total, f| {
                        let pct = if total > 0 {
                            35.0 + (done as f64 / total as f64).clamp(0.0, 1.0) * 59.0
                        } else {
                            35.0
                        };
                        ctx.emit(
                            GAME_ID,
                            "packing_wuhb",
                            pct,
                            4,
                            4,
                            done,
                            total,
                            f,
                            "Streaming content into Minecraft.WiiU.wuhb…",
                        );
                    },
                    &|done, total| {
                        let pct = if total > 0 {
                            94.0 + (done as f64 / total as f64).clamp(0.0, 1.0) * 5.0
                        } else {
                            99.0
                        };
                        ctx.emit(
                            GAME_ID,
                            "verifying",
                            pct,
                            4,
                            4,
                            done,
                            total,
                            "Minecraft.WiiU.wuhb",
                            "Verifying written file checksum…",
                        );
                    },
                )?;

                ctx.check_cancelled()?;
                crate::drives::scrub_macos_junk_on_path(&stats.output_path);
                let wuhb_sha = stats.verified_sha256;

                Ok(BuiltArtifact {
                    path: stats.output_path,
                    bytes_written: stats.total_bytes,
                    files_written: stats.file_count,
                    verified_sha256: Some(wuhb_sha),
                    warnings,
                    summary: format!(
                        "Built Minecraft: Wii U Edition DualScreen .wuhb ({} files, {:.2} GiB, RPX SHA-256 {}…)",
                        stats.file_count,
                        stats.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                        &rpx_sha256[..12]
                    ),
                })
            }

            OutputFormat::Wup | OutputFormat::Decrypted => {
                let patched_app_xml = patch_app_xml_for_wup(&raw_app_xml, region)?;
                let patched_meta_xml = patch_meta_xml_for_wup(&raw_meta_xml, region)?;

                let mut wup_entries: Vec<WupEntry> =
                    Vec::with_capacity(3 + merged_meta.len() + merged_content.len());
                wup_entries.push(WupEntry {
                    path: "code/app.xml".to_string(),
                    payload: EntryPayload::from_bytes(patched_app_xml.clone()),
                });
                wup_entries.push(WupEntry {
                    path: "code/cos.xml".to_string(),
                    payload: EntryPayload::from_bytes(raw_cos_xml),
                });
                wup_entries.push(WupEntry {
                    path: "code/Minecraft.Client.rpx".to_string(),
                    payload: EntryPayload::from_bytes(dualscreen_rpx),
                });
                wup_entries.push(WupEntry {
                    path: "meta/meta.xml".to_string(),
                    payload: EntryPayload::from_bytes(patched_meta_xml),
                });

                for (rel, (src_arc, full_path)) in merged_meta {
                    if rel.eq_ignore_ascii_case("meta/meta.xml") {
                        continue;
                    }
                    wup_entries.push(WupEntry {
                        path: rel,
                        payload: EntryPayload::from_virtual_source(src_arc, full_path)?,
                    });
                }

                let mut sorted_content: Vec<_> = merged_content.into_iter().collect();
                sorted_content.sort_by(|a, b| a.0.cmp(&b.0));
                for (rel, (src_arc, full_path)) in sorted_content {
                    wup_entries.push(WupEntry {
                        path: rel,
                        payload: EntryPayload::from_virtual_source(src_arc, full_path)?,
                    });
                }

                if format == OutputFormat::Wup {
                    let meta = WupTitleMetadata::from_app_xml(&patched_app_xml)?;
                    let mut opts = WupPackOptions::new(meta);
                    opts.content_key = HOMEBREW_CONTENT_KEY;
                    opts.wiiu_common_key = ctx.user_keys.wiiu_common_key;

                    if opts.wiiu_common_key.is_none() {
                        warnings.push(
                            "Built with --allow-zero-key (zero Wii U Common Key): for WUP Installer installation on a real console, supply your own keys.txt / otp.bin."
                                .to_string(),
                        );
                    }

                    let is_sd_install = ctx
                        .destination_path
                        .parent()
                        .and_then(|p| p.file_name())
                        .is_some_and(|n| n.eq_ignore_ascii_case("install"));

                    ctx.emit(
                        GAME_ID,
                        "packing_wup",
                        35.0,
                        4,
                        4,
                        0,
                        0,
                        "Подготовка WUP — Minecraft_WiiU",
                        "Подготовка WUP...",
                    );

                    let max_pct_bits = AtomicU64::new(35.0_f64.to_bits());
                    let stats = pack_wup_dir_with_progress(
                        wup_entries,
                        &opts,
                        ctx.destination_path,
                        &ctx.cancel,
                        &|p| {
                            let raw_pct = (35.0 + p.overall_fraction.clamp(0.0, 1.0) * 64.0)
                                .clamp(35.0, 99.0);
                            let pct = loop {
                                let prev_bits = max_pct_bits.load(Ordering::Relaxed);
                                let prev = f64::from_bits(prev_bits);
                                let next = raw_pct.max(prev);
                                if next.to_bits() == prev_bits
                                    || max_pct_bits
                                        .compare_exchange_weak(
                                            prev_bits,
                                            next.to_bits(),
                                            Ordering::Relaxed,
                                            Ordering::Relaxed,
                                        )
                                        .is_ok()
                                {
                                    break next;
                                }
                            };
                            let (label_prefix, message) = match p.phase {
                                WupPackPhase::Hashing => ("Подготовка WUP", "Подготовка WUP..."),
                                WupPackPhase::Writing if is_sd_install => {
                                    ("Запись WUP на SD", "Запись WUP на SD...")
                                }
                                WupPackPhase::Writing => ("Запись WUP", "Запись WUP..."),
                            };
                            ctx.emit(
                                GAME_ID,
                                "packing_wup",
                                pct,
                                4,
                                4,
                                p.pass_bytes_done,
                                p.pass_bytes_total,
                                format!("{label_prefix} — {}", p.current_file),
                                message,
                            );
                        },
                    )?;

                    crate::drives::scrub_macos_junk_on_path(&stats.output_dir);

                    Ok(BuiltArtifact {
                        path: stats.output_dir,
                        bytes_written: stats.bytes_written,
                        files_written: stats.files_written,
                        verified_sha256: Some(rpx_sha256.clone()),
                        warnings,
                        summary: format!(
                            "Built Minecraft: Wii U Edition DualScreen WUP ({} files, {:.2} GiB, Title ID {}, RPX SHA-256 {}…)",
                            stats.files_written,
                            stats.bytes_written as f64 / (1024.0 * 1024.0 * 1024.0),
                            region.base_title_id,
                            &rpx_sha256[..12]
                        ),
                    })
                } else {
                    ctx.emit(
                        GAME_ID,
                        "copying",
                        35.0,
                        4,
                        4,
                        0,
                        0,
                        "content/",
                        "Writing decrypted game folder…",
                    );

                    let stats = write_decrypted_title(
                        wup_entries,
                        ctx.destination_path,
                        &ctx.cancel,
                        &|done, total, f| {
                            let pct = if total > 0 {
                                35.0 + (done as f64 / total as f64).clamp(0.0, 1.0) * 64.0
                            } else {
                                35.0
                            };
                            ctx.emit(
                                GAME_ID,
                                "copying",
                                pct,
                                4,
                                4,
                                done,
                                total,
                                f,
                                "Writing decrypted game files…",
                            );
                        },
                    )?;

                    crate::drives::scrub_macos_junk_on_path(&stats.output_dir);

                    Ok(BuiltArtifact {
                        path: stats.output_dir,
                        bytes_written: stats.bytes_written,
                        files_written: stats.files_written,
                        verified_sha256: Some(rpx_sha256.clone()),
                        warnings,
                        summary: format!(
                            "Built decrypted Minecraft: Wii U Edition DualScreen folder ({} files, {:.2} GiB, RPX SHA-256 {}…)",
                            stats.files_written,
                            stats.bytes_written as f64 / (1024.0 * 1024.0 * 1024.0),
                            &rpx_sha256[..12]
                        ),
                    })
                }
            }
        }
    }

    fn estimated_output_bytes_for_format(&self, _format: OutputFormat) -> Option<u64> {
        Some(ESTIMATED_WUP_BYTES)
    }

    fn patch_pack_for_format(&self, _format: OutputFormat) -> Option<PatchPackRef> {
        Some(PatchPackRef {
            file_name: PPACK_REMOTE_NAME.to_string(),
            expected_sha256: Some(PPACK_EXPECTED_SHA256.to_string()),
            expected_size: Some(PPACK_EXPECTED_SIZE),
        })
    }

    fn requires_wiiu_common_key(&self, format: OutputFormat) -> bool {
        format == OutputFormat::Wup
    }
}

// ============================================================================
// Unit & End-to-End Bit-Exact Parity Verification Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byoa::inputs::{open_virtual_source, OpenOptions, UserKeys};

    #[test]
    fn region_detection_covers_eur_usa_jpn() {
        assert_eq!(region_for_title_id("00050000101D7500").unwrap().code, "EUR");
        assert_eq!(region_for_title_id("0005000E101D7500").unwrap().code, "EUR");
        assert_eq!(region_for_title_id("0005000C101D7500").unwrap().code, "EUR");
        assert_eq!(region_for_title_id("00050000101D9D00").unwrap().code, "USA");
        assert_eq!(region_for_title_id("0005000E101D9D00").unwrap().code, "USA");
        assert_eq!(region_for_title_id("0005000C101D9D00").unwrap().code, "USA");
        assert_eq!(region_for_title_id("00050000101DBE00").unwrap().code, "JPN");
        assert_eq!(region_for_title_id("0005000E101DBE00").unwrap().code, "JPN");
        assert_eq!(region_for_title_id("0005000C101DBE00").unwrap().code, "JPN");
        assert_eq!(region_for_product_code("WUP-M-AUMP").unwrap().code, "EUR");
        assert_eq!(region_for_product_code("WUP-M-AUME").unwrap().code, "USA");
        assert_eq!(region_for_product_code("WUP-M-AUMJ").unwrap().code, "JPN");
        assert!(region_for_title_id("00050000101E0100").is_none());
    }

    #[test]
    fn xml_patchers_match_exact_live_wup_format() -> Result<()> {
        let retail_app = concat!(
            "\u{FEFF}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
            "<app type=\"complex\" access=\"777\">\n",
            "  <version type=\"unsignedInt\" length=\"4\">16</version>\n",
            "  <os_version type=\"hexBinary\" length=\"8\">000500101000400A</os_version>\n",
            "  <title_id type=\"hexBinary\" length=\"8\">0005000E101D7500</title_id>\n",
            "  <title_version type=\"hexBinary\" length=\"2\">02B0</title_version>\n",
            "  <sdk_version type=\"unsignedInt\" length=\"4\">21301</sdk_version>\n",
            "  <app_type type=\"hexBinary\" length=\"4\">0800001B</app_type>\n",
            "  <group_id type=\"hexBinary\" length=\"4\">00001D75</group_id>\n",
            "  <os_mask type=\"hexBinary\" length=\"32\">0000000000000000000000000000000000000000000000000000000000000000</os_mask>\n",
            "  <common_id type=\"hexBinary\" length=\"8\">0000000000000000</common_id>\n",
            "</app>\n"
        );

        let patched = patch_app_xml_for_wup(retail_app.as_bytes(), REGIONS[0])?;
        assert_eq!(patched.len(), 713);
        let parsed = WupTitleMetadata::from_app_xml(&patched)?;
        assert_eq!(parsed.title_id, 0x00050000101D7500);
        assert_eq!(parsed.title_version, 0x02B0);
        assert_eq!(parsed.app_type, 0x80000000);
        assert_eq!(parsed.group_id, 0x1D75);
        Ok(())
    }

    #[test]
    fn e2e_bit_exact_rpx_fast_and_region_agnostic_scanner() -> Result<()> {
        let ppack_path =
            Path::new("/Users/nikitasyzdykov/Desktop/reallanding/byoa-packs/minecraft/minecraft-dualscreen-v688.ppack");
        let retail_rpx = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/inputs/update-v688-aump/code/Minecraft.Client.rpx",
        );
        let live_rpx =
            Path::new("/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/Minecraft.Client.rpx");

        if !ppack_path.is_file() || !retail_rpx.is_file() || !live_rpx.is_file() {
            return Ok(());
        }

        assert_eq!(sha256_file(ppack_path)?, PPACK_EXPECTED_SHA256);
        let pack = PatchPack::open(ppack_path)?;
        let retail_bytes = std::fs::read(retail_rpx)?;
        let live_bytes = std::fs::read(live_rpx)?;

        let cancel = AtomicBool::new(false);

        // 1. Fast path (EUR + USA v688)
        let t0 = Instant::now();
        let (rebuilt_fast, _, _) = splice_dualscreen_rpx(&pack, &retail_bytes, false, &cancel)?;
        let fast_ms = t0.elapsed().as_millis();
        assert_eq!(rebuilt_fast.len(), live_bytes.len());
        assert_eq!(sha256_hex(&rebuilt_fast), EXPECTED_DUALSCREEN_RPX_SHA256);
        assert_eq!(rebuilt_fast, live_bytes);

        // 2. Forced region-agnostic structural + SHA-256 scanner (simulating JPN / shifted v688!)
        let t1 = Instant::now();
        let (rebuilt_scan, _, _) = splice_dualscreen_rpx(&pack, &retail_bytes, true, &cancel)?;
        let scan_ms = t1.elapsed().as_millis();
        assert_eq!(rebuilt_scan, live_bytes);
        assert_eq!(sha256_hex(&rebuilt_scan), EXPECTED_DUALSCREEN_RPX_SHA256);

        eprintln!(
            "[PASS] Bit-exact DualScreen RPX ({} B, SHA-256={}): fast={}ms, region-agnostic-scan={}ms",
            rebuilt_fast.len(),
            EXPECTED_DUALSCREEN_RPX_SHA256,
            fast_ms,
            scan_ms
        );
        Ok(())
    }

    #[test]
    fn e2e_inspect_local_aumedu_and_aump_copies() -> Result<()> {
        let base_aume = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/Minecraft Wii U Edition [AUMEDU]",
        );
        let base_aump = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/inputs/game-aump",
        );
        let upd_aump = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/inputs/update-v688-aump",
        );

        if !base_aume.is_dir() || !base_aump.is_dir() || !upd_aump.is_dir() {
            return Ok(());
        }

        let builder = MinecraftBuilder::new();
        let keys = UserKeys::default();
        let opts = OpenOptions::default();

        // 1. Base-only USA AUMEDU -> NeedsExtraInput (detected USA v48)
        let src_aume = open_virtual_source(base_aume, &opts)?;
        let insp_aume = builder
            .inspect(
                Arc::clone(&src_aume),
                &InspectContext {
                    extra_sources: &[],
                    extra_paths: &[],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("AUMEDU should be recognized as Minecraft");
        assert_eq!(insp_aume.status, InspectionStatus::NeedsExtraInput);
        assert_eq!(insp_aume.detected_region.as_deref(), Some("USA (WUP-P-AUME)"));
        assert_eq!(insp_aume.detected_version.as_deref(), Some("Base v48"));

        // 2. Update-only EUR v688 -> NeedsExtraInput
        let src_upd = open_virtual_source(upd_aump, &opts)?;
        let insp_upd = builder
            .inspect(
                Arc::clone(&src_upd),
                &InspectContext {
                    extra_sources: &[],
                    extra_paths: &[],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("Update v688 should be recognized");
        assert_eq!(insp_upd.status, InspectionStatus::NeedsExtraInput);

        // 3. Paired USA AUMEDU Base + EUR Update v688 -> Ready (with helpful cross-region note)
        let insp_cross = builder
            .inspect(
                Arc::clone(&src_aume),
                &InspectContext {
                    extra_sources: &[Arc::clone(&src_upd)],
                    extra_paths: &[upd_aump.to_path_buf()],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("Cross-region pair should be ready");
        assert_eq!(insp_cross.status, InspectionStatus::Ready);
        assert!(!insp_cross.warnings.is_empty());

        // 4. Paired EUR Base + EUR Update v688 -> Ready (0 warnings)
        let src_aump = open_virtual_source(base_aump, &opts)?;
        let insp_eur = builder
            .inspect(
                Arc::clone(&src_aump),
                &InspectContext {
                    extra_sources: &[Arc::clone(&src_upd)],
                    extra_paths: &[upd_aump.to_path_buf()],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("EUR pair should be ready");
        assert_eq!(insp_eur.status, InspectionStatus::Ready);
        assert!(insp_eur.warnings.is_empty());
        assert_eq!(
            insp_eur.verified_sha256.as_deref(),
            Some(RETAIL_V688_RPX_SHA256)
        );
        Ok(())
    }

    #[test]
    #[ignore = "Heavy 1.5 GB full .wuhb + WUP bit-exact parity test — run with --ignored --nocapture"]
    fn e2e_bit_exact_wuhb_and_wup_parity_against_live_releases() -> Result<()> {
        let ppack_path =
            Path::new("/Users/nikitasyzdykov/Desktop/reallanding/byoa-packs/minecraft/minecraft-dualscreen-v688.ppack");
        let base_aume = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/Minecraft Wii U Edition [AUMEDU]",
        );
        let base_aump = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/inputs/game-aump",
        );
        let upd_aump = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/inputs/update-v688-aump",
        );
        let live_wuhb = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/wiiu/Minecraft.WiiU.wuhb",
        );
        let live_wup_dir = Path::new(
            "/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main/build/wiiu/Minecraft_WiiU",
        );

        ensure!(ppack_path.is_file() && base_aump.is_dir() && upd_aump.is_dir());

        let builder = MinecraftBuilder::new();
        let opts = OpenOptions::default();
        let src_aump = open_virtual_source(base_aump, &opts)?;
        let src_aume = open_virtual_source(base_aume, &opts)?;
        let src_upd = open_virtual_source(upd_aump, &opts)?;
        let keys = UserKeys::default();
        let tmp = tempfile::tempdir()?;

        // --- A. Build .wuhb from EUR Base + Update v688 and assert 100% BIT-EXACT SHA-256! ---
        let out_wuhb = tmp.path().join("Minecraft.WiiU.wuhb");
        let t_wuhb = Instant::now();
        let wuhb_art = builder.build(
            Arc::clone(&src_aump),
            OutputFormat::Wuhb,
            &BuildContext {
                work_dir: tmp.path(),
                destination_path: &out_wuhb,
                extra_sources: &[Arc::clone(&src_upd)],
                extra_paths: &[upd_aump.to_path_buf()],
                patch_pack_override: Some(ppack_path),
                user_keys: &keys,
                allow_zero_common_key: true,
                cancel: Arc::new(AtomicBool::new(false)),
                progress: &|_| {},
            },
        )?;
        let wuhb_secs = t_wuhb.elapsed().as_secs_f64();
        let live_wuhb_sha = sha256_file(live_wuhb)?;
        let built_wuhb_sha = wuhb_art.verified_sha256.as_deref().unwrap_or("");
        eprintln!(
            "[WUHB EUR] elapsed={:.2}s size={} built_sha={} live_sha={}",
            wuhb_secs, wuhb_art.bytes_written, built_wuhb_sha, live_wuhb_sha
        );
        assert_eq!(wuhb_art.bytes_written, std::fs::metadata(live_wuhb)?.len());
        assert_eq!(
            built_wuhb_sha, live_wuhb_sha,
            "Generated Minecraft.WiiU.wuhb MUST be 100% byte-for-byte SHA-256 identical to live release!"
        );

        // --- B. Also build .wuhb from USA AUMEDU Base + Update v688 and assert IDENTICAL SHA-256! ---
        let out_wuhb_usa = tmp.path().join("Minecraft.WiiU.from-AUMEDU.wuhb");
        let t_wuhb_usa = Instant::now();
        let wuhb_usa = builder.build(
            Arc::clone(&src_aume),
            OutputFormat::Wuhb,
            &BuildContext {
                work_dir: tmp.path(),
                destination_path: &out_wuhb_usa,
                extra_sources: &[Arc::clone(&src_upd)],
                extra_paths: &[upd_aump.to_path_buf()],
                patch_pack_override: Some(ppack_path),
                user_keys: &keys,
                allow_zero_common_key: true,
                cancel: Arc::new(AtomicBool::new(false)),
                progress: &|_| {},
            },
        )?;
        eprintln!(
            "[WUHB AUMEDU+v688] elapsed={:.2}s sha={}",
            t_wuhb_usa.elapsed().as_secs_f64(),
            wuhb_usa.verified_sha256.as_deref().unwrap_or("")
        );
        assert_eq!(wuhb_usa.verified_sha256.as_deref(), Some(live_wuhb_sha.as_str()));
        let _ = std::fs::remove_file(&out_wuhb);
        let _ = std::fs::remove_file(&out_wuhb_usa);

        // --- C. Build WUP from EUR Base + Update v688 and verify against live Minecraft_WiiU! ---
        let out_wup = tmp.path().join("Minecraft_WiiU");
        let t_wup = Instant::now();
        let wup_art = builder.build(
            Arc::clone(&src_aump),
            OutputFormat::Wup,
            &BuildContext {
                work_dir: tmp.path(),
                destination_path: &out_wup,
                extra_sources: &[Arc::clone(&src_upd)],
                extra_paths: &[upd_aump.to_path_buf()],
                patch_pack_override: Some(ppack_path),
                user_keys: &keys,
                allow_zero_common_key: true,
                cancel: Arc::new(AtomicBool::new(false)),
                progress: &|_| {},
            },
        )?;
        let wup_secs = t_wup.elapsed().as_secs_f64();
        eprintln!(
            "[WUP EUR] elapsed={:.2}s files={} bytes={}",
            wup_secs, wup_art.files_written, wup_art.bytes_written
        );

        // Compare EVERY single-block & unhashed encrypted .app / .h3 + title.cert SHA-256 directly
        // against live Minecraft_WiiU! (Multi-block hashed .apps from legacy Java NUSPacker leave
        // unzeroed Block N-1 buffer slack past EOF, whereas wup_pack.rs cleanly zero-pads slack;
        // every single decrypted payload file across all 1,142 entries is verified byte-exact below!)
        for exact_file in [
            "00000001.app", // code/app.xml (unhashed)
            "00000002.app", // code/cos.xml (unhashed)
            "00000003.app", // meta/meta.xml (1-block hashed)
            "00000003.h3",
            "00000006.app", // meta/bootLogoTex.tga (1-block hashed)
            "00000006.h3",
            "00000009.app", // code/Minecraft.Client.rpx (unhashed 9.38 MB!)
            "title.cert",
        ] {
            let built_h = sha256_file(&out_wup.join(exact_file))?;
            let live_h = sha256_file(&live_wup_dir.join(exact_file))?;
            assert_eq!(
                built_h, live_h,
                "WUP file {exact_file} SHA-256 mismatch vs live Minecraft_WiiU!"
            );
        }

        // Open BOTH generated WUP AND live WUP via VirtualSource (decrypting every hashed block + SHA-1 Merkle check!)
        // and verify ALL 1,142 / 1,142 files inside are 100% byte-for-byte SHA-256 identical!
        let built_wup_src = open_virtual_source(&out_wup, &opts)?;
        let live_wup_src = open_virtual_source(live_wup_dir, &opts)?;
        let mut built_files = built_wup_src.list_files()?;
        let mut live_files = live_wup_src.list_files()?;
        built_files.sort();
        live_files.sort();
        assert_eq!(built_files.len(), 1142);
        assert_eq!(built_files, live_files);

        for rel in &built_files {
            assert_eq!(
                built_wup_src.file_size(rel)?,
                live_wup_src.file_size(rel)?,
                "WUP decrypted size mismatch on {rel}"
            );
            assert_eq!(
                built_wup_src.sha256_file(rel)?,
                live_wup_src.sha256_file(rel)?,
                "WUP decrypted SHA-256 mismatch on {rel}"
            );
        }

        eprintln!(
            "[PASS] ALL 1,142/1,142 WUP files (100% SHA-256 verified) + 8 exact encrypted WUP artifacts + 100% BIT-EXACT 1.51 GB WUHB (EUR & USA AUMEDU) verified!"
        );
        Ok(())
    }

    #[test]
    fn case_insensitive_roots_and_safe_xml_tag_boundary() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root_dir = tmp.path().join("MC_MixedCase");
        std::fs::create_dir_all(root_dir.join("code"))?;
        std::fs::create_dir_all(root_dir.join("Meta"))?;
        std::fs::create_dir_all(root_dir.join("Content/music/music"))?;

        let app_xml = br#"<app>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
  <title_version type="hexBinary" length="2">02B0</title_version>
</app>"#;
        let meta_xml = br#"<menu>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
</menu>"#;
        std::fs::write(root_dir.join("code/app.xml"), app_xml)?;
        std::fs::write(root_dir.join("code/Minecraft.Client.rpx"), vec![0u8; 64])?;
        std::fs::write(root_dir.join("Meta/meta.xml"), meta_xml)?;
        std::fs::write(root_dir.join("Content/music/music/HAL1.BINKA"), b"BINKA")?;

        let src = open_virtual_source(&root_dir, &OpenOptions::default())?;
        let roots = discover_title_roots(&[src])?;
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].version, Some(0x02B0)); // 688 from app.xml fallback
        assert!(roots[0].has_base_music);
        assert!(roots[0]
            .content_files
            .contains_key("content/music/music/HAL1.BINKA"));
        assert!(roots[0].meta_files.contains_key("meta/meta.xml"));

        // Both extract_xml_tag_value and replace_xml_tag_value must skip `<title_id_extra>` when targeting `<title_id>`
        let xml = "<menu><title_id_extra>KEEP</title_id_extra><title_id>OLD</title_id></menu>";
        assert_eq!(extract_xml_tag_value(xml, "title_id").as_deref(), Some("OLD"));
        let updated = replace_xml_tag_value(xml, "title_id", "NEW").unwrap();
        assert_eq!(
            updated,
            "<menu><title_id_extra>KEEP</title_id_extra><title_id>NEW</title_id></menu>"
        );
        Ok(())
    }

    #[test]
    fn dlc_detection_and_never_mislabeled_as_incompatible_update() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // 1. Standalone EUR DLC (0005000C101D7500, WUP-M-AUMP, app_type=0800000E, v496)
        let dlc_dir = tmp.path().join("0005000C101D7500");
        std::fs::create_dir_all(dlc_dir.join("code"))?;
        std::fs::create_dir_all(dlc_dir.join("meta"))?;
        std::fs::write(
            dlc_dir.join("code/app.xml"),
            br#"<app>
  <title_id type="hexBinary" length="8">0005000C101D7500</title_id>
  <title_version type="hexBinary" length="2">01F0</title_version>
  <app_type type="hexBinary" length="4">0800000E</app_type>
  <group_id type="hexBinary" length="4">00001D75</group_id>
</app>"#,
        )?;
        std::fs::write(
            dlc_dir.join("meta/meta.xml"),
            br#"<menu>
  <product_code type="string" length="32">WUP-M-AUMP</product_code>
  <title_version type="unsignedInt" length="4">496</title_version>
  <title_id type="hexBinary" length="8">0005000C101D7500</title_id>
  <longname_en type="string" length="512">Minecraft: Wii U Edition</longname_en>
</menu>"#,
        )?;

        let builder = MinecraftBuilder::new();
        let keys = UserKeys::default();
        let opts = OpenOptions::default();

        let src_dlc = open_virtual_source(&dlc_dir, &opts)?;
        let resolved_dlc = resolve_inputs(&[Arc::clone(&src_dlc)])?;
        assert_eq!(resolved_dlc.dlc_roots.len(), 1);
        assert!(resolved_dlc.base.is_none());
        assert!(resolved_dlc.update.is_none());
        assert!(resolved_dlc.other_update_versions.is_empty());

        let insp_dlc = builder
            .inspect(
                Arc::clone(&src_dlc),
                &InspectContext {
                    extra_sources: &[],
                    extra_paths: &[],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("DLC should be recognized as Minecraft");
        assert_eq!(insp_dlc.status, InspectionStatus::Incomplete);
        assert!(
            insp_dlc.message.contains("DLC"),
            "DLC message should explain it is DLC: {}",
            insp_dlc.message
        );
        assert!(
            !insp_dlc.message.to_ascii_lowercase().contains("incompatible update"),
            "DLC must never be mislabeled as incompatible update: {}",
            insp_dlc.message
        );
        assert_eq!(insp_dlc.detected_region.as_deref(), Some("EUR (WUP-M-AUMP)"));

        // 2. Base + DLC (no Update v688) -> NeedsExtraInput with DLC informational note, NOT "incompatible update v496"
        let base_dir = tmp.path().join("00050000101D7500");
        std::fs::create_dir_all(base_dir.join("code"))?;
        std::fs::create_dir_all(base_dir.join("meta"))?;
        std::fs::create_dir_all(base_dir.join("content/music/cds"))?;
        std::fs::write(
            base_dir.join("code/app.xml"),
            br#"<app>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
  <title_version type="hexBinary" length="2">0001</title_version>
  <app_type type="hexBinary" length="4">80000000</app_type>
</app>"#,
        )?;
        std::fs::write(
            base_dir.join("meta/meta.xml"),
            br#"<menu>
  <product_code type="string" length="32">WUP-P-AUMP</product_code>
  <title_version type="unsignedInt" length="4">1</title_version>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
</menu>"#,
        )?;
        std::fs::write(base_dir.join("content/music/cds/13.binka"), b"BINKA")?;

        let src_base = open_virtual_source(&base_dir, &opts)?;
        let insp_pair = builder
            .inspect(
                Arc::clone(&src_base),
                &InspectContext {
                    extra_sources: &[Arc::clone(&src_dlc)],
                    extra_paths: &[dlc_dir.clone()],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("Base + DLC should be recognized");
        assert_eq!(insp_pair.status, InspectionStatus::NeedsExtraInput);
        assert!(
            !insp_pair.message.contains("v496"),
            "DLC v496 must not appear as incompatible update in message: {}",
            insp_pair.message
        );
        assert!(
            insp_pair.warnings.iter().any(|w| w.contains("DLC") && w.contains("0005000C101D7500")),
            "Expected informational DLC note in warnings: {:?}",
            insp_pair.warnings
        );
        Ok(())
    }

    #[test]
    fn old_update_is_rejected_as_base_and_cannot_overwrite_real_base() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let combined = tmp.path().join("CombinedDump");

        // Subfolder 1: Real Base (00050000101D7500) — sorted BEFORE 0005000E in BTreeSet!
        let real_base = combined.join("00050000101D7500");
        std::fs::create_dir_all(real_base.join("code"))?;
        std::fs::create_dir_all(real_base.join("meta"))?;
        std::fs::create_dir_all(real_base.join("content/music/music"))?;
        std::fs::write(
            real_base.join("code/app.xml"),
            br#"<app>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
  <title_version type="hexBinary" length="2">0001</title_version>
  <app_type type="hexBinary" length="4">80000000</app_type>
</app>"#,
        )?;
        std::fs::write(
            real_base.join("meta/meta.xml"),
            br#"<menu>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
  <title_version type="unsignedInt" length="4">1</title_version>
</menu>"#,
        )?;
        std::fs::write(real_base.join("content/music/music/hal1.binka"), b"BASE_HAL1")?;

        // Subfolder 2: Old Update v496 (0005000E101D7500) with 52 update-only music tracks & 320 files, NO hal1/13!
        let old_upd = combined.join("0005000E101D7500");
        std::fs::create_dir_all(old_upd.join("code"))?;
        std::fs::create_dir_all(old_upd.join("meta"))?;
        std::fs::create_dir_all(old_upd.join("content/music/music"))?;
        std::fs::create_dir_all(old_upd.join("content/WiiU"))?;
        std::fs::write(
            old_upd.join("code/app.xml"),
            br#"<app>
  <title_id type="hexBinary" length="8">0005000E101D7500</title_id>
  <title_version type="hexBinary" length="2">01F0</title_version>
  <app_type type="hexBinary" length="4">0800001B</app_type>
</app>"#,
        )?;
        std::fs::write(
            old_upd.join("meta/meta.xml"),
            br#"<menu>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
  <title_version type="unsignedInt" length="4">496</title_version>
</menu>"#,
        )?;
        for i in 0..52 {
            std::fs::write(
                old_upd.join(format!("content/music/music/MG01_{i:02}.binka")),
                b"UPD_MUSIC",
            )?;
        }
        for i in 0..270 {
            std::fs::write(old_upd.join(format!("content/WiiU/file_{i}.dat")), b"DAT")?;
        }

        let opts = OpenOptions::default();
        let builder = MinecraftBuilder::new();
        let keys = UserKeys::default();

        // 1. Old Update v496 alone must NOT be classified as base-like -> VersionMismatch
        let src_old_upd = open_virtual_source(&old_upd, &opts)?;
        let old_roots = discover_title_roots(&[Arc::clone(&src_old_upd)])?;
        assert_eq!(old_roots.len(), 1);
        assert!(!old_roots[0].has_base_music);
        assert!(!old_roots[0].is_base_like());
        let insp_old = builder
            .inspect(
                Arc::clone(&src_old_upd),
                &InspectContext {
                    extra_sources: &[],
                    extra_paths: &[],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("Old update should be recognized");
        assert_eq!(insp_old.status, InspectionStatus::VersionMismatch);
        assert_eq!(insp_old.detected_version.as_deref(), Some("Update v496"));

        // 2. Combined folder (00050000 + 0005000E v496): real Base MUST win and NOT be overwritten!
        let src_combined = open_virtual_source(&combined, &opts)?;
        let resolved = resolve_inputs(&[Arc::clone(&src_combined)])?;
        assert_eq!(
            resolved.base.as_ref().and_then(|b| b.app_title_id.as_deref()),
            Some("00050000101D7500")
        );
        assert_eq!(resolved.other_update_versions, vec![496]);

        // 3. Even if a pre-merged 0005000E (like AUMEDU v48: has hal1.binka + >=300 files) is ALSO present
        //    alongside a real 00050000 Base, real 00050000 Base MUST still be preferred!
        let premerged_0e = tmp.path().join("AUMEDU_PreMerged");
        std::fs::create_dir_all(premerged_0e.join("code"))?;
        std::fs::create_dir_all(premerged_0e.join("meta"))?;
        std::fs::create_dir_all(premerged_0e.join("content/music/music"))?;
        std::fs::create_dir_all(premerged_0e.join("content/Common"))?;
        std::fs::write(
            premerged_0e.join("code/app.xml"),
            br#"<app>
  <title_id type="hexBinary" length="8">0005000E101D9D00</title_id>
  <title_version type="hexBinary" length="2">0030</title_version>
  <app_type type="hexBinary" length="4">0800001B</app_type>
</app>"#,
        )?;
        std::fs::write(premerged_0e.join("content/music/music/hal1.binka"), b"HAL1")?;
        for i in 0..305 {
            std::fs::write(premerged_0e.join(format!("content/Common/f_{i}.dat")), b"X")?;
        }

        let src_premerged = open_virtual_source(&premerged_0e, &opts)?;
        // Alone: pre-merged 0005000E with hal1.binka & >= 300 files works as Base (AUMEDU compat)
        let res_aumedu = resolve_inputs(&[Arc::clone(&src_premerged)])?;
        assert_eq!(
            res_aumedu.base.as_ref().and_then(|b| b.app_title_id.as_deref()),
            Some("0005000E101D9D00")
        );
        // Paired with real 00050000 Base (regardless of order): 00050000 MUST win!
        let src_real_base = open_virtual_source(&real_base, &opts)?;
        let res_pref_a = resolve_inputs(&[Arc::clone(&src_real_base), Arc::clone(&src_premerged)])?;
        assert_eq!(
            res_pref_a.base.as_ref().and_then(|b| b.app_title_id.as_deref()),
            Some("00050000101D7500")
        );
        let res_pref_b = resolve_inputs(&[Arc::clone(&src_premerged), Arc::clone(&src_real_base)])?;
        assert_eq!(
            res_pref_b.base.as_ref().and_then(|b| b.app_title_id.as_deref()),
            Some("00050000101D7500")
        );
        Ok(())
    }

    #[test]
    fn jpn_empty_longname_en_fallback_and_meta_xml_group_id_patching() -> Result<()> {
        // 1. JPN meta.xml with empty *_en tags and populated *_ja tags
        let jpn_meta_ja = concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
            "<menu type=\"complex\" access=\"777\">\n",
            "  <title_version type=\"unsignedInt\" length=\"4\">688</title_version>\n",
            "  <title_id type=\"hexBinary\" length=\"8\">00050000101D7500</title_id>\n",
            "  <group_id type=\"hexBinary\" length=\"4\">00001D75</group_id>\n",
            "  <region type=\"hexBinary\" length=\"4\">00000001</region>\n",
            "  <longname_ja type=\"string\" length=\"512\">Minecraft: Wii U Edition (JP)</longname_ja>\n",
            "  <longname_en type=\"string\" length=\"512\"></longname_en>\n",
            "  <shortname_ja type=\"string\" length=\"256\">Minecraft JP</shortname_ja>\n",
            "  <shortname_en type=\"string\" length=\"256\" />\n",
            "  <publisher_ja type=\"string\" length=\"256\">Mojang AB (JP)</publisher_ja>\n",
            "  <publisher_en type=\"string\" length=\"256\">   </publisher_en>\n",
            "</menu>\n",
        );

        assert_eq!(extract_xml_tag_value(jpn_meta_ja, "longname_en"), None);
        assert_eq!(extract_xml_tag_value(jpn_meta_ja, "shortname_en"), None);
        assert_eq!(extract_xml_tag_value(jpn_meta_ja, "publisher_en"), None);

        let (long_n, short_n, author) = extract_wuhb_meta_strings(jpn_meta_ja);
        assert_eq!(long_n, "Minecraft: Wii U Edition (JP)");
        assert_eq!(short_n, "Minecraft JP");
        assert_eq!(author, "Mojang AB (JP)");

        // 2. When BOTH *_en and *_ja are empty -> fall back to clean non-empty defaults
        let empty_meta = "<menu><longname_en></longname_en><longname_ja></longname_ja><shortname_en /><publisher_en></publisher_en></menu>";
        let (d_long, d_short, d_author) = extract_wuhb_meta_strings(empty_meta);
        assert_eq!(d_long, "Minecraft: Wii U Edition");
        assert_eq!(d_short, "Minecraft: Wii U Edition");
        assert_eq!(d_author, "Mojang / 4J Studios");

        // 3. patch_meta_xml_for_wup patches <group_id> to region.group_id!
        let patched_jpn_meta = patch_meta_xml_for_wup(jpn_meta_ja.as_bytes(), REGIONS[2])?;
        let patched_str = std::str::from_utf8(&patched_jpn_meta)?;
        assert_eq!(
            extract_xml_tag_value(patched_str, "title_id").as_deref(),
            Some("00050000101DBE00")
        );
        assert_eq!(
            extract_xml_tag_value(patched_str, "group_id").as_deref(),
            Some("00001DBE")
        );
        assert_eq!(
            extract_xml_tag_value(patched_str, "region").as_deref(),
            Some("FFFFFFFF")
        );

        // 4. Clean default_decrypted_folder_name == "Minecraft_WiiU"
        let builder = MinecraftBuilder::new();
        assert_eq!(
            builder.info().default_decrypted_folder_name.as_deref(),
            Some("Minecraft_WiiU")
        );

        // 5. Standalone JPN v688-like Wii U RPX (valid ELF32 MSB, SHA-256 != EUR/USA) must NOT be mislabeled "non-v688"
        let tmp = tempfile::tempdir()?;
        let jpn_rpx_path = tmp.path().join("Minecraft.Client.rpx");
        let mut fake_jpn_rpx = vec![0u8; 128];
        fake_jpn_rpx[0..6].copy_from_slice(&[0x7F, b'E', b'L', b'F', 1, 2]);
        std::fs::write(&jpn_rpx_path, &fake_jpn_rpx)?;
        let src_rpx = open_virtual_source(&jpn_rpx_path, &OpenOptions::default())?;
        let insp_rpx = builder
            .inspect(
                src_rpx,
                &InspectContext {
                    extra_sources: &[],
                    extra_paths: &[],
                    user_keys: &UserKeys::default(),
                    output_format: None,
                },
            )?
            .expect("Standalone JPN RPX should be recognized");
        assert_eq!(insp_rpx.status, InspectionStatus::Incomplete);
        assert!(
            !insp_rpx
                .detected_version
                .as_deref()
                .unwrap_or("")
                .contains("non-v688"),
            "JPN RPX should not be mislabeled as non-v688: {:?}",
            insp_rpx.detected_version
        );
        Ok(())
    }

    #[test]
    fn mixed_case_content_and_meta_canonicalization_and_completeness() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // Verify `meta/meta.xml.bak` alone does NOT register as a title root prefix
        let bak_only = tmp.path().join("BakOnly");
        std::fs::create_dir_all(bak_only.join("sub/meta"))?;
        std::fs::write(
            bak_only.join("sub/meta/meta.xml.bak"),
            br#"<menu><title_id>00050000101D7500</title_id></menu>"#,
        )?;
        let src_bak = open_virtual_source(&bak_only, &OpenOptions::default())?;
        assert!(discover_title_roots(&[src_bak])?.is_empty());

        // Mixed-case Base dump + OS junk
        let base_dir = tmp.path().join("BaseMixed");
        std::fs::create_dir_all(base_dir.join("code"))?;
        std::fs::create_dir_all(base_dir.join("Meta"))?;
        std::fs::create_dir_all(base_dir.join("Content/COMMON/Media"))?;
        std::fs::create_dir_all(base_dir.join("Content/MUSIC/Music"))?;
        std::fs::write(
            base_dir.join("code/app.xml"),
            br#"<app><title_id>00050000101D7500</title_id><title_version>0001</title_version></app>"#,
        )?;
        std::fs::write(
            base_dir.join("Meta/meta.xml"),
            br#"<menu><title_id>00050000101D7500</title_id><title_version>1</title_version></menu>"#,
        )?;
        std::fs::write(base_dir.join("Meta/ICONTEX.TGA"), b"STALE_BASE_ICON")?;
        std::fs::write(base_dir.join("Meta/BootTvTex.TGA"), b"BASE_TV")?;
        std::fs::write(base_dir.join("Meta/meta.xml.bak"), b"JUNK_BAK")?;
        std::fs::write(base_dir.join("Meta/Desktop.INI"), b"WIN_JUNK")?;
        std::fs::write(base_dir.join("Meta/.DS_Store"), b"MAC_JUNK")?;
        std::fs::write(
            base_dir.join("Content/COMMON/Media/MediaWiiU.ARC"),
            b"STALE_BASE_MEDIA",
        )?;
        std::fs::write(base_dir.join("Content/MUSIC/Music/HAL1.BINKA"), b"BASE_HAL1")?;
        std::fs::write(base_dir.join("Content/COMMON/desktop.ini"), b"WIN_JUNK")?;
        std::fs::write(base_dir.join("Content/COMMON/Thumbs.db"), b"THUMB_JUNK")?;
        std::fs::write(base_dir.join("Content/COMMON/._ghost"), b"MAC_FORK")?;

        // Mixed-case Update v688 dump + unknown non-retail file
        let upd_dir = tmp.path().join("UpdMixed");
        std::fs::create_dir_all(upd_dir.join("code"))?;
        std::fs::create_dir_all(upd_dir.join("meta"))?;
        std::fs::create_dir_all(upd_dir.join("content/common/media"))?;
        std::fs::write(
            upd_dir.join("code/app.xml"),
            br#"<app><title_id>0005000E101D7500</title_id><title_version>02B0</title_version></app>"#,
        )?;
        std::fs::write(
            upd_dir.join("meta/meta.xml"),
            br#"<menu><title_id>00050000101D7500</title_id><title_version>688</title_version></menu>"#,
        )?;
        std::fs::write(upd_dir.join("meta/icontex.tga"), b"FRESH_UPD_ICON")?;
        std::fs::write(upd_dir.join("meta/BOOTDRCTEX.TGA"), b"FRESH_UPD_DRC")?;
        std::fs::write(
            upd_dir.join("content/common/media/mediawiiu.arc"),
            b"FRESH_UPD_MEDIA",
        )?;
        std::fs::write(
            upd_dir.join("content/common/media/non_retail_mod.txt"),
            b"MOD_JUNK",
        )?;

        let opts = OpenOptions::default();
        let base_root = discover_title_roots(&[open_virtual_source(&base_dir, &opts)?])?
            .pop()
            .unwrap();
        let upd_root = discover_title_roots(&[open_virtual_source(&upd_dir, &opts)?])?
            .pop()
            .unwrap();

        // OS junk must already be excluded from discovered roots
        assert!(!base_root.content_files.keys().any(|k| {
            let l = k.to_ascii_lowercase();
            l.ends_with("desktop.ini") || l.ends_with("thumbs.db") || l.contains("._ghost")
        }));
        assert!(!base_root.meta_files.keys().any(|k| {
            let l = k.to_ascii_lowercase();
            l.ends_with("desktop.ini") || l.ends_with(".ds_store")
        }));

        // 1. Canonical content merge: exact canonical paths, Update overrides Base, unknown file skipped
        let canonical_order = vec![
            "content/Common/Media/MediaWiiU.arc".to_string(),
            "content/music/music/hal1.binka".to_string(),
        ];
        let cm = merge_and_canonicalize_content(Some(&base_root), &upd_root, &canonical_order)?;
        assert_eq!(cm.merged.len(), 2);
        let (media_src, media_fp) = cm.merged.get("content/Common/Media/MediaWiiU.arc").unwrap();
        assert_eq!(media_src.read_file(media_fp)?, b"FRESH_UPD_MEDIA");
        let (hal_src, hal_fp) = cm.merged.get("content/music/music/hal1.binka").unwrap();
        assert_eq!(hal_src.read_file(hal_fp)?, b"BASE_HAL1");
        assert_eq!(
            cm.unknown_files,
            vec!["content/common/media/non_retail_mod.txt".to_string()]
        );

        // 2. Completeness check: missing required canonical path fails cleanly listing the missing path
        let incomplete_order = vec![
            "content/Common/Media/MediaWiiU.arc".to_string(),
            "content/music/music/hal1.binka".to_string(),
            "content/WiiU/MissingRequired.bin".to_string(),
        ];
        let err = merge_and_canonicalize_content(Some(&base_root), &upd_root, &incomplete_order)
            .err()
            .expect("Missing canonical file must error");
        assert!(
            format!("{err:#}").contains("content/WiiU/MissingRequired.bin"),
            "Error should list first missing path: {err:#}"
        );

        // 3. Canonical meta merge: Update iconTex.tga overrides Base ICONTEX.TGA without duplication,
        //    and non-retail meta.xml.bak is skipped
        let mm = merge_and_canonicalize_meta(Some(&base_root), &upd_root);
        let (icon_src, icon_fp) = mm.merged.get("meta/iconTex.tga").unwrap();
        assert_eq!(icon_src.read_file(icon_fp)?, b"FRESH_UPD_ICON");
        assert!(mm.merged.contains_key("meta/bootTvTex.tga"));
        assert!(mm.merged.contains_key("meta/bootDrcTex.tga"));
        assert!(!mm.merged.contains_key("meta/meta.xml.bak"));
        assert_eq!(mm.unknown_files, vec!["meta/meta.xml.bak".to_string()]);

        // 4. inspect() must NOT return Ready when cos.xml / rpx / full content are missing
        let builder = MinecraftBuilder::new();
        let keys = UserKeys::default();
        let insp = builder
            .inspect(
                open_virtual_source(&base_dir, &opts)?,
                &InspectContext {
                    extra_sources: &[open_virtual_source(&upd_dir, &opts)?],
                    extra_paths: &[upd_dir.clone()],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("Incomplete pair should be recognized");
        assert_eq!(insp.status, InspectionStatus::Incomplete);
        assert!(insp.message.contains("code/cos.xml"));
        assert!(insp.message.contains("code/Minecraft.Client.rpx"));
        Ok(())
    }

    #[test]
    fn rpx_corrupt_inflated_size_cap_and_scan_cancellation() -> Result<()> {
        // 1. Corrupt RPX declaring 4 GiB inflated zlib section must fail cleanly (no OOM panic)
        let mut fake_rpx = vec![0u8; 64 + 80 + 16];
        fake_rpx[0..4].copy_from_slice(b"\x7fELF");
        fake_rpx[4] = 1; // ELFCLASS32
        fake_rpx[5] = 2; // ELFDATA2MSB
        fake_rpx[0x20..0x24].copy_from_slice(&64u32.to_be_bytes()); // shoff
        fake_rpx[0x2E..0x30].copy_from_slice(&40u16.to_be_bytes()); // shentsize
        fake_rpx[0x30..0x32].copy_from_slice(&2u16.to_be_bytes()); // shnum = 2
        fake_rpx[0x32..0x34].copy_from_slice(&0u16.to_be_bytes()); // shstrndx
        // Section 1 header at offset 64 + 40 = 104
        let sec_off = 64 + 80;
        let s1 = 104;
        fake_rpx[s1 + 4..s1 + 8].copy_from_slice(&1u32.to_be_bytes()); // SHT_PROGBITS
        fake_rpx[s1 + 8..s1 + 12].copy_from_slice(&SHF_RPL_ZLIB.to_be_bytes());
        fake_rpx[s1 + 16..s1 + 20].copy_from_slice(&(sec_off as u32).to_be_bytes());
        fake_rpx[s1 + 20..s1 + 24].copy_from_slice(&16u32.to_be_bytes());
        // Inflated length = 0xFFFF_FFFF (4 GiB!)
        fake_rpx[sec_off..sec_off + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        let err = RpxImage::parse(&fake_rpx)
            .err()
            .expect("Corrupt 4 GiB inflated length must fail cleanly");
        assert!(format!("{err:#}").contains("safety limit"));

        // 2. scan_raw_blob_in_retail honors cancel flag immediately
        let minimal_img = RpxImage {
            elf_header: [0u8; 52],
            shdrs: vec![RpxSectionHeader {
                name_off: 0,
                kind: 1,
                flags: 0,
                addr: 0x1000_0000,
                offset: 0,
                size: 128,
                link: 0,
                info: 0,
                addralign: 4,
                entsize: 0,
            }],
            raw_sections: vec![vec![0u8; 128]],
            inflated: vec![vec![0u8; 128]],
            names: vec![".rodata".to_string()],
        };
        let blob = RawBlobSplice {
            name: "test_blob".to_string(),
            retail_v688_va: "0x10000000".to_string(),
            our_va: "0x10000000".to_string(),
            size: 16,
            sha256: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            locator: "raw".to_string(),
            align_hint: 32,
        };
        let cancelled = AtomicBool::new(true);
        let cancel_err = scan_raw_blob_in_retail(&minimal_img, &blob, &cancelled)
            .err()
            .expect("Cancelled scan must abort");
        assert!(format!("{cancel_err:#}").contains("cancelled"));
        Ok(())
    }

    #[test]
    fn sha256_cancellable_with_progress_reports_and_honors_cancel() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let payload: Vec<u8> = (0..(1024 * 1024 + 137))
            .map(|i| ((i * 31 + 7) & 0xFF) as u8)
            .collect();
        let file_path = tmp.path().join("sample.wuhb");
        std::fs::write(&file_path, &payload)?;

        let cancel = AtomicBool::new(false);
        let mut events: Vec<(u64, u64)> = Vec::new();
        let got = sha256_file_cancellable_with_progress(&file_path, &cancel, |done, total| {
            events.push((done, total));
        })?;
        assert_eq!(got, sha256_hex(&payload));
        assert!(events.len() >= 2);
        assert_eq!(events.first().copied(), Some((0, payload.len() as u64)));
        assert_eq!(
            events.last().copied(),
            Some((payload.len() as u64, payload.len() as u64))
        );
        for w in events.windows(2) {
            assert!(w[0].0 <= w[1].0 && w[1].0 <= w[1].1);
        }

        // Empty file edge case
        let empty_path = tmp.path().join("empty.wuhb");
        std::fs::write(&empty_path, b"")?;
        let mut empty_events: Vec<(u64, u64)> = Vec::new();
        let empty_sha =
            sha256_file_cancellable_with_progress(&empty_path, &cancel, |done, total| {
                empty_events.push((done, total));
            })?;
        assert_eq!(empty_sha, sha256_hex(b""));
        assert_eq!(empty_events, vec![(0, 0)]);

        // Pre-cancelled abort
        let pre_cancel = AtomicBool::new(true);
        let err = sha256_file_cancellable_with_progress(&file_path, &pre_cancel, |_, _| {})
            .err()
            .expect("Pre-cancelled hash must fail");
        assert!(format!("{err:#}").contains("cancelled"));

        // Mid-stream cancel triggered on initial callback
        let mid_cancel = AtomicBool::new(false);
        let mid_err =
            sha256_file_cancellable_with_progress(&file_path, &mid_cancel, |_, _| {
                mid_cancel.store(true, Ordering::Relaxed);
            })
            .err()
            .expect("Mid-stream cancelled hash must fail");
        assert!(format!("{mid_err:#}").contains("cancelled"));
        Ok(())
    }

    #[test]
    fn wup_build_fails_fast_without_common_key_unless_allow_zero_key() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dummy_src = tmp.path().join("dummy");
        std::fs::create_dir_all(&dummy_src)?;
        let src = open_virtual_source(&dummy_src, &OpenOptions::default())?;
        let out_wup = tmp.path().join("Minecraft_WiiU");
        let builder = MinecraftBuilder::new();
        let keys = UserKeys::default();

        assert!(builder.requires_wiiu_common_key(OutputFormat::Wup));
        assert!(!builder.requires_wiiu_common_key(OutputFormat::Wuhb));
        assert!(!builder.requires_wiiu_common_key(OutputFormat::Decrypted));

        let err = builder
            .build(
                src,
                OutputFormat::Wup,
                &BuildContext {
                    work_dir: tmp.path(),
                    destination_path: &out_wup,
                    extra_sources: &[],
                    extra_paths: &[],
                    patch_pack_override: None,
                    user_keys: &keys,
                    allow_zero_common_key: false,
                    cancel: Arc::new(AtomicBool::new(false)),
                    progress: &|_| {},
                },
            )
            .expect_err("WUP build without Wii U Common Key must fail fast");
        let msg = format!("{err:#}");
        assert!(msg.contains("NeedsCommonKey"), "unexpected error: {msg}");
        assert!(msg.contains("--allow-zero-key"), "unexpected error: {msg}");
        assert!(!out_wup.exists(), "must not create output dir when failing fast");
        Ok(())
    }

    #[test]
    fn wup_build_rejects_wrong_wiiu_common_key_sha256_without_leaking_key() -> Result<()> {
        assert_eq!(WIIU_COMMON_KEY_SHA256.len(), 64);
        assert!(WIIU_COMMON_KEY_SHA256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));

        let tmp = tempfile::tempdir()?;
        let dummy_src = tmp.path().join("dummy");
        std::fs::create_dir_all(&dummy_src)?;
        let src = open_virtual_source(&dummy_src, &OpenOptions::default())?;
        let out_wup = tmp.path().join("Minecraft_WiiU");
        let builder = MinecraftBuilder::new();

        let wrong_key: [u8; 16] = [
            0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE,
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF,
        ];
        let mut keys = UserKeys::default();
        keys.wiiu_common_key = Some(wrong_key);

        for allow_zero in [false, true] {
            let err = builder
                .build(
                    Arc::clone(&src),
                    OutputFormat::Wup,
                    &BuildContext {
                        work_dir: tmp.path(),
                        destination_path: &out_wup,
                        extra_sources: &[],
                        extra_paths: &[],
                        patch_pack_override: None,
                        user_keys: &keys,
                        allow_zero_common_key: allow_zero,
                        cancel: Arc::new(AtomicBool::new(false)),
                        progress: &|_| {},
                    },
                )
                .expect_err("Wrong Wii U Common Key must fail SHA-256 verification");
            let msg = format!("{err:#}");
            assert!(
                msg.contains("SHA-256") && msg.contains("Wii U Common Key"),
                "unexpected error: {msg}"
            );
            assert!(
                !msg.to_ascii_uppercase().contains("DEADBEEF"),
                "error must never echo raw key bytes: {msg}"
            );
            assert!(!out_wup.exists());
        }

        assert!(validate_wiiu_common_key_sha256(&[0u8; 16]).is_err());
        assert!(validate_wiiu_common_key_sha256(&[0xFFu8; 16]).is_err());
        assert!(validate_wiiu_common_key_sha256(&wrong_key).is_err());
        Ok(())
    }

    #[test]
    fn mandatory_meta_files_enforced_in_inspect_and_build() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let base_dir = tmp.path().join("Base");
        let upd_dir = tmp.path().join("Upd688");
        std::fs::create_dir_all(base_dir.join("code"))?;
        std::fs::create_dir_all(base_dir.join("meta"))?;
        std::fs::create_dir_all(base_dir.join("content/music/music"))?;
        std::fs::create_dir_all(base_dir.join("content/Common"))?;
        std::fs::create_dir_all(upd_dir.join("code"))?;
        std::fs::create_dir_all(upd_dir.join("meta"))?;

        std::fs::write(
            base_dir.join("code/app.xml"),
            br#"<app><title_id>00050000101D7500</title_id><title_version>0001</title_version></app>"#,
        )?;
        std::fs::write(
            base_dir.join("meta/meta.xml"),
            br#"<menu><title_id>00050000101D7500</title_id><title_version>1</title_version></menu>"#,
        )?;
        std::fs::write(base_dir.join("content/music/music/hal1.binka"), b"HAL1")?;
        for i in 0..(EXPECTED_MERGED_CONTENT_FILES - 1) {
            std::fs::write(base_dir.join(format!("content/Common/f_{i:04}.dat")), b"X")?;
        }

        std::fs::write(
            upd_dir.join("code/app.xml"),
            br#"<app><title_id>0005000E101D7500</title_id><title_version>02B0</title_version></app>"#,
        )?;
        std::fs::write(upd_dir.join("code/cos.xml"), b"<app/>")?;
        std::fs::write(upd_dir.join("code/Minecraft.Client.rpx"), b"\x7fELF1234")?;
        std::fs::write(
            upd_dir.join("meta/meta.xml"),
            br#"<menu><title_id>00050000101D7500</title_id><title_version>688</title_version></menu>"#,
        )?;
        // Provide 5 of the 6 non-XML mandatory meta files, omitting bootMovie.h264 and leaving bootSound.btsnd empty
        std::fs::write(upd_dir.join("meta/iconTex.tga"), b"ICON")?;
        std::fs::write(upd_dir.join("meta/bootTvTex.tga"), b"TV")?;
        std::fs::write(upd_dir.join("meta/bootDrcTex.tga"), b"DRC")?;
        std::fs::write(upd_dir.join("meta/bootLogoTex.tga"), b"LOGO")?;
        std::fs::write(upd_dir.join("meta/bootSound.btsnd"), b"")?; // 0-byte empty must be rejected!

        let opts = OpenOptions::default();
        let builder = MinecraftBuilder::new();
        let keys = UserKeys::default();

        // 1. inspect() must return Incomplete listing both bootSound.btsnd and bootMovie.h264
        let src_base = open_virtual_source(&base_dir, &opts)?;
        let src_upd = open_virtual_source(&upd_dir, &opts)?;
        let insp = builder
            .inspect(
                Arc::clone(&src_base),
                &InspectContext {
                    extra_sources: &[Arc::clone(&src_upd)],
                    extra_paths: &[upd_dir.clone()],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("pair must be recognized");
        assert_eq!(insp.status, InspectionStatus::Incomplete);
        assert!(
            insp.message.contains("meta/bootSound.btsnd"),
            "missing empty bootSound.btsnd: {}",
            insp.message
        );
        assert!(
            insp.message.contains("meta/bootMovie.h264"),
            "missing bootMovie.h264: {}",
            insp.message
        );

        // 2. build() must fail fast BEFORE fetching .ppack for Wup, Wuhb, and Decrypted
        for fmt in [OutputFormat::Wup, OutputFormat::Wuhb, OutputFormat::Decrypted] {
            let out_dest = tmp.path().join(format!("Out_{fmt:?}"));
            let err = builder
                .build(
                    Arc::clone(&src_base),
                    fmt,
                    &BuildContext {
                        work_dir: tmp.path(),
                        destination_path: &out_dest,
                        extra_sources: &[Arc::clone(&src_upd)],
                        extra_paths: &[upd_dir.clone()],
                        patch_pack_override: None,
                        user_keys: &keys,
                        allow_zero_common_key: true,
                        cancel: Arc::new(AtomicBool::new(false)),
                        progress: &|_| {},
                    },
                )
                .expect_err("missing mandatory meta/ files must fail build");
            let msg = format!("{err:#}");
            assert!(
                msg.contains("meta/bootSound.btsnd") && msg.contains("meta/bootMovie.h264"),
                "build error for {fmt:?} must name missing mandatory meta files: {msg}"
            );
        }

        // 3. Populate non-empty bootSound.btsnd + mixed-case BOOTMOVIE.H264 in Base -> Ready!
        std::fs::write(upd_dir.join("meta/bootSound.btsnd"), b"BTSND")?;
        std::fs::write(base_dir.join("meta/BOOTMOVIE.H264"), b"H264")?;
        let src_base2 = open_virtual_source(&base_dir, &opts)?;
        let src_upd2 = open_virtual_source(&upd_dir, &opts)?;
        let insp_ready = builder
            .inspect(
                src_base2,
                &InspectContext {
                    extra_sources: &[src_upd2],
                    extra_paths: &[upd_dir.clone()],
                    user_keys: &keys,
                    output_format: None,
                },
            )?
            .expect("complete pair must be recognized");
        assert_eq!(insp_ready.status, InspectionStatus::Ready);
        Ok(())
    }
}
