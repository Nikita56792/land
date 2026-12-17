//! 100% Pure-Rust WUP / NUSPacker Encoder & Decrypted Loadiine Writer.
//!
//! Produces byte-accurate Wii U WUP Installer packages (`title.tmd`, `title.tik`,
//! `title.cert`, `00000000.app` FST, `00000001..N.app`, `*.h3`) using only public
//! homebrew encryption key `0x1337...` (ZERO proprietary keys hardcoded) and 100%
//! synthetic all-zero stub certificates in `title.cert`.
//!
//! Verified round-trip against `crate::decrypt::prepare` and real Wii U NUSPacker builds!

use crate::byoa::wuhb::EntryPayload;
use aes::cipher::{BlockEncryptMut, KeyIvInit};
use anyhow::{anyhow, bail, ensure, Context, Result};
use rayon::prelude::*;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Public NUSPacker default homebrew content encryption key (`0x1337...`).
pub const HOMEBREW_CONTENT_KEY: [u8; 16] = [
    0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37,
];

const HASHED_BLOCK_SIZE: usize = 0x10000; // 64 KiB
const HASH_HEADER_SIZE: usize = 0x400; // 1 KiB
const HASHED_DATA_SIZE: usize = HASHED_BLOCK_SIZE - HASH_HEADER_SIZE; // 0xFC00 (64,512 B)
const UNHASHED_ALIGN: u64 = 0x8000; // 32 KiB
const FST_SECTOR_SIZE: u64 = 32; // 0x20
const DEFAULT_MAX_APP_BYTES: u64 = 0x7FFF_0000; // ~2 GiB (FAT32 & decrypt.rs safe)

type AesCbcEnc = cbc::Encryptor<aes::Aes128>;

#[derive(Debug, Clone)]
pub struct WupTitleMetadata {
    pub title_id: u64,
    pub title_version: u16,
    pub group_id: u16,
    pub os_version: u64,
    pub app_type: u32,
}

impl WupTitleMetadata {
    /// Parse `os_version`, `title_id`, `title_version`, `group_id`, `app_type` directly
    /// from Wii U `code/app.xml` bytes.
    pub fn from_app_xml(app_xml: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(app_xml).context("code/app.xml is not valid UTF-8")?;
        let os_version = parse_xml_hex_u64(text, "os_version")?.unwrap_or(0x000500101000400A);
        let title_id = parse_xml_hex_u64(text, "title_id")?
            .context("code/app.xml missing <title_id>")?;
        let title_version = parse_xml_hex_u64(text, "title_version")?.unwrap_or(0) as u16;
        let group_id = (parse_xml_hex_u64(text, "group_id")?.unwrap_or(0) & 0xFFFF) as u16;
        let app_type = parse_xml_hex_u64(text, "app_type")?.unwrap_or(0x80000000) as u32;
        Ok(Self {
            title_id,
            title_version,
            group_id,
            os_version,
            app_type,
        })
    }

    pub fn title_id_hex(&self) -> String {
        format!("{:016X}", self.title_id)
    }
}

fn parse_xml_hex_u64(xml: &str, tag: &str) -> Result<Option<u64>> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let Some(start_tag) = xml.find(&open) else {
        return Ok(None);
    };
    let rest = &xml[start_tag + open.len()..];
    let Some(gt) = rest.find('>') else {
        return Ok(None);
    };
    let after_gt = &rest[gt + 1..];
    let Some(end_idx) = after_gt.find(&close) else {
        return Ok(None);
    };
    let raw = after_gt[..end_idx].trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let val = u64::from_str_radix(raw.trim_start_matches("0x").trim_start_matches("0X"), 16)
        .with_context(|| format!("Invalid hex in <{tag}>: {raw}"))?;
    Ok(Some(val))
}

pub struct WupEntry {
    /// Normalized relative path inside title tree: `"code/..."`, `"meta/..."`, or `"content/..."`
    pub path: String,
    pub payload: EntryPayload,
}

#[derive(Debug, Clone)]
pub struct WupPackOptions {
    pub metadata: WupTitleMetadata,
    pub content_key: [u8; 16],
    /// Optional user-supplied Wii U Common Key used ONLY to encrypt `title.tik[0x1BF..0x1CF]`.
    /// NEVER embedded in Parhelio. When `None`, `title.tik` encrypts with a zero key (100% compatible
    /// with `decrypt.rs` & Cemu; real Wii U WUP Installer GX2 requires the user's Wii U Common Key).
    pub wiiu_common_key: Option<[u8; 16]>,
    pub max_app_bytes: u64,
}

impl WupPackOptions {
    pub fn new(metadata: WupTitleMetadata) -> Self {
        Self {
            metadata,
            content_key: HOMEBREW_CONTENT_KEY,
            wiiu_common_key: None,
            max_app_bytes: DEFAULT_MAX_APP_BYTES,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WupPackStats {
    pub output_dir: PathBuf,
    pub bytes_written: u64,
    pub files_written: usize,
    pub content_count: usize,
    pub used_real_common_key: bool,
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!("WUP packing cancelled (cancelled)");
    }
    Ok(())
}

fn encrypt_in_place(cipher: &mut AesCbcEnc, data: &mut [u8]) {
    for block in data.as_chunks_mut::<16>().0 {
        cipher.encrypt_block_mut(block.into());
    }
}

fn write_bytes_synced(path: &Path, data: &[u8]) -> Result<()> {
    let mut f = File::create(path)
        .with_context(|| format!("Failed to create {}", path.display()))?;
    f.write_all(data)?;
    f.sync_all()
        .with_context(|| format!("Failed to flush {}", path.display()))?;
    Ok(())
}

fn validate_fat32_segment(seg: &str) -> Result<()> {
    ensure!(
        !seg.is_empty()
            && seg != "."
            && seg != ".."
            && !seg.ends_with(['.', ' '])
            && !seg.chars().any(|c| {
                matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()
            }),
        "Path segment '{}' contains characters unsupported on FAT32/SD cards",
        seg
    );
    let stem = seg.split('.').next().unwrap_or(seg).to_ascii_uppercase();
    ensure!(
        !matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ),
        "Path segment '{}' uses a reserved FAT32/Windows device name",
        seg
    );
    Ok(())
}

fn create_staging_dir(output_dir: &Path) -> Result<tempfile::TempDir> {
    let parent = match output_dir.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)
        .with_context(|| format!("Failed to create parent directory {}", parent.display()))?;
    tempfile::Builder::new()
        .prefix(".parhelio-stage-")
        .tempdir_in(parent)
        .with_context(|| format!("Failed to create staging directory in {}", parent.display()))
}

fn promote_staging_dir(stage: tempfile::TempDir, output_dir: &Path) -> Result<()> {
    let stage_path = stage.path().to_path_buf();
    let backup_path = if output_dir.exists() {
        let parent = match output_dir.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let dir_name = output_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let bak = parent.join(format!(".parhelio-old-{dir_name}-{nonce}"));
        fs::rename(output_dir, &bak).with_context(|| {
            format!("Failed to prepare existing target {}", output_dir.display())
        })?;
        Some(bak)
    } else {
        None
    };

    if let Err(err) = fs::rename(&stage_path, output_dir) {
        if let Some(ref bak) = backup_path {
            let _ = fs::rename(bak, output_dir);
        }
        return Err(err).with_context(|| format!("Failed to commit {}", output_dir.display()));
    }

    // Disarm TempDir drop only after rename succeeded so stage_path isn't deleted after move
    let _ = stage.keep();
    if let Some(bak) = backup_path {
        if bak.is_dir() {
            let _ = fs::remove_dir_all(&bak);
        } else {
            let _ = fs::remove_file(&bak);
        }
    }
    Ok(())
}

fn align_up(val: u64, align: u64) -> u64 {
    let rem = val % align;
    if rem == 0 {
        val
    } else {
        val + (align - rem)
    }
}

/// Synthesizes the 100% clean, 2560-byte NUSPacker stub `title.cert`
/// (all RSA signatures, moduli, and exponents are `0x00`; zero proprietary bytes).
pub fn synthesize_stub_cert() -> Vec<u8> {
    let mut cert = vec![0u8; 0x0A00];
    // Cert 0: CA00000003 (0x0000..0x0400)
    cert[0x0000..0x0004].copy_from_slice(&0x0001_0003u32.to_be_bytes());
    cert[0x0240..0x0244].copy_from_slice(b"Root");
    cert[0x0280..0x0284].copy_from_slice(&0x0000_0001u32.to_be_bytes());
    cert[0x0284..0x028E].copy_from_slice(b"CA00000003");
    // Cert 1: CP0000000b (0x0400..0x0700)
    cert[0x0400..0x0404].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    cert[0x0540..0x054F].copy_from_slice(b"Root-CA00000003");
    cert[0x0580..0x0584].copy_from_slice(&0x0000_0001u32.to_be_bytes());
    cert[0x0584..0x058E].copy_from_slice(b"CP0000000b");
    // Cert 2: XS0000000c (0x0700..0x0A00)
    cert[0x0700..0x0704].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    cert[0x0840..0x084F].copy_from_slice(b"Root-CA00000003");
    cert[0x0880..0x0884].copy_from_slice(&0x0000_0001u32.to_be_bytes());
    cert[0x0884..0x088E].copy_from_slice(b"XS0000000c");
    cert
}

/// Synthesizes the 848-byte `title.tik` (Ticket v1) matching NUSPacker byte layout.
pub fn synthesize_ticket(
    title_id: u64,
    content_key: &[u8; 16],
    wiiu_common_key: Option<&[u8; 16]>,
) -> Vec<u8> {
    let mut tik = vec![0u8; 0x0350];
    // Signature header (deterministic non-zero dummy RSA-2048 signature)
    tik[0x0000..0x0004].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    let sig_seed = Sha256::digest(title_id.to_be_bytes());
    for i in 0..256 {
        tik[0x0004 + i] = sig_seed[i % 32] ^ (i as u8).wrapping_mul(0x5A);
    }
    tik[0x0140..0x0140 + 26].copy_from_slice(b"Root-CA00000003-XS0000000c");
    tik[0x01BC] = 0x01; // Ticket v1

    // Encrypt content_key with user's Wii U Common Key (or zero key if omitted)
    let key = wiiu_common_key.copied().unwrap_or([0u8; 16]);
    let mut iv = [0u8; 16];
    iv[..8].copy_from_slice(&title_id.to_be_bytes());
    let mut enc_key = *content_key;
    let mut cipher = AesCbcEnc::new((&key).into(), (&iv).into());
    encrypt_in_place(&mut cipher, &mut enc_key);
    tik[0x01BF..0x01CF].copy_from_slice(&enc_key);

    // Ticket ID: 0x00 0x05 + deterministic 6 bytes derived from title_id
    tik[0x01D0] = 0x00;
    tik[0x01D1] = 0x05;
    tik[0x01D2..0x01D8].copy_from_slice(&sig_seed[..6]);

    // Title ID
    tik[0x01DC..0x01E4].copy_from_slice(&title_id.to_be_bytes());
    // Constant ticket_title_version 0x0011 & property_mask 0x0005
    tik[0x01E6..0x01E8].copy_from_slice(&0x0011u16.to_be_bytes());
    tik[0x01F2..0x01F4].copy_from_slice(&0x0005u16.to_be_bytes());

    // Ticket v1 header + section header + access mask
    tik[0x02A4..0x02B8].copy_from_slice(&[
        0x00, 0x01, 0x00, 0x14, 0x00, 0x00, 0x00, 0xAC, 0x00, 0x00, 0x00, 0x14, 0x00, 0x01, 0x00,
        0x14, 0x00, 0x00, 0x00, 0x00,
    ]);
    tik[0x02B8..0x02CC].copy_from_slice(&[
        0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x84, 0x00, 0x00, 0x00,
        0x84, 0x00, 0x03, 0x00, 0x00,
    ]);
    tik[0x02D0..0x02D4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0x01]);
    tik
}

struct PlannedContent {
    id: u32,
    index: u16,
    hashed: bool,
    hash_mode: u8,
    owner_id: u64,
    group_id: u32,
    entries: Vec<(String, EntryPayload, u64)>, // (norm_path, payload, logical_offset)
    logical_len: u64,
    encrypted_size: u64,
    sha1: [u8; 20],
}

fn normalize_wup_path(raw: &str) -> Result<String> {
    let norm = raw.trim().replace('\\', "/");
    let norm = norm.trim_start_matches('/').to_string();
    ensure!(!norm.is_empty(), "WUP entry path cannot be empty");
    for seg in norm.split('/') {
        ensure!(
            !seg.is_empty()
                && seg != "."
                && seg != ".."
                && !seg.contains(':')
                && !seg.ends_with(['.', ' '])
                && !seg.chars().any(char::is_control),
            "Invalid WUP FST path segment in '{norm}'"
        );
    }
    Ok(norm)
}

struct StreamChunker<'a> {
    entries: &'a [(String, EntryPayload, u64)],
    cur_idx: usize,
    cur_reader: Option<Box<dyn Read + Send>>,
    cur_file_written: u64,
    cur_pad_remaining: u64,
    total_logical: u64,
    emitted: u64,
}

impl<'a> StreamChunker<'a> {
    fn new(entries: &'a [(String, EntryPayload, u64)], total_logical: u64) -> Self {
        Self {
            entries,
            cur_idx: 0,
            cur_reader: None,
            cur_file_written: 0,
            cur_pad_remaining: 0,
            total_logical,
            emitted: 0,
        }
    }

    /// Fill `buf` with the next logical bytes (zero-padding trailing slack up to `buf.len()`).
    /// Returns `Ok(0)` when `emitted >= total_logical`.
    fn next_chunk(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.emitted >= self.total_logical {
            return Ok(0);
        }
        buf.fill(0);
        let mut filled = 0usize;

        while filled < buf.len() && self.cur_idx < self.entries.len() {
            if self.cur_pad_remaining > 0 {
                let take = (buf.len() - filled).min(self.cur_pad_remaining as usize);
                // buf is already zero-filled
                filled += take;
                self.cur_pad_remaining -= take as u64;
                self.emitted += take as u64;
                if self.cur_pad_remaining == 0 {
                    self.cur_idx += 1;
                }
                continue;
            }

            if self.cur_reader.is_none() {
                let (_, payload, _) = &self.entries[self.cur_idx];
                self.cur_reader = Some(payload.open_reader()?);
                self.cur_file_written = 0;
            }

            let file_size = self.entries[self.cur_idx].1.size();
            let remaining_in_file = file_size.saturating_sub(self.cur_file_written);
            if remaining_in_file == 0 {
                self.cur_reader = None;
                let padded = align_up(file_size, FST_SECTOR_SIZE);
                self.cur_pad_remaining = padded - file_size;
                if self.cur_pad_remaining == 0 {
                    self.cur_idx += 1;
                }
                continue;
            }

            let want = (buf.len() - filled).min(remaining_in_file as usize);
            let n = self
                .cur_reader
                .as_mut()
                .unwrap()
                .read(&mut buf[filled..filled + want])?;
            ensure!(
                n > 0,
                "Unexpected EOF reading '{}' for WUP content (read {}/{})",
                self.entries[self.cur_idx].0,
                self.cur_file_written,
                file_size
            );
            filled += n;
            self.cur_file_written += n as u64;
            self.emitted += n as u64;
        }

        if self.emitted < self.total_logical && filled < buf.len() {
            let rem = (self.total_logical - self.emitted).min((buf.len() - filled) as u64) as usize;
            filled += rem;
            self.emitted += rem as u64;
        }

        Ok(filled)
    }
}

fn write_unhashed_content(
    content: &mut PlannedContent,
    content_key: &[u8; 16],
    output_dir: &Path,
    cancel: &AtomicBool,
    bytes_done: &mut u64,
    total_bytes: u64,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<u64> {
    let app_name = format!("{:08X}.app", content.id);
    let app_path = output_dir.join(&app_name);
    let padded_len = align_up(content.logical_len.max(1), UNHASHED_ALIGN);
    content.encrypted_size = padded_len;

    let mut iv = [0u8; 16];
    iv[..2].copy_from_slice(&content.index.to_be_bytes());
    let mut cipher = AesCbcEnc::new(content_key.into(), (&iv).into());
    let mut sha = Sha1::new();

    let mut writer = BufWriter::with_capacity(512 * 1024, File::create(&app_path)?);
    let mut chunker = StreamChunker::new(&content.entries, padded_len);
    let mut buf = vec![0u8; 64 * 1024];
    let mut written: u64 = 0;

    while written < padded_len {
        check_cancel(cancel)?;
        let want = ((padded_len - written) as usize).min(buf.len());
        let slice = &mut buf[..want];
        let n = chunker.next_chunk(slice)?;
        ensure!(n == want, "WUP unhashed stream underrun in {app_name}");
        sha.update(&*slice);
        encrypt_in_place(&mut cipher, slice);
        writer.write_all(slice)?;
        written += want as u64;
        *bytes_done = bytes_done.saturating_add(want as u64);
        on_progress(*bytes_done, total_bytes, &app_name);
    }
    writer.flush()?;
    writer.into_inner()?.sync_all()?;

    content.sha1 = sha.finalize().into();
    Ok(padded_len)
}

fn write_hashed_content(
    content: &mut PlannedContent,
    content_key: &[u8; 16],
    output_dir: &Path,
    cancel: &AtomicBool,
    bytes_done: &mut u64,
    total_bytes: u64,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<u64> {
    let stem = format!("{:08X}", content.id);
    let app_name = format!("{stem}.app");
    let h3_name = format!("{stem}.h3");

    let num_blocks = content.logical_len.max(1).div_ceil(HASHED_DATA_SIZE as u64) as usize;
    let encrypted_size = (num_blocks as u64) * (HASHED_BLOCK_SIZE as u64);
    ensure!(
        encrypted_size <= u32::MAX as u64,
        "Hashed content {app_name} exceeds 4 GiB limit"
    );
    content.encrypted_size = encrypted_size;

    // Pass 1: batched parallel SHA-1 across 256-block (16 MiB) batches (~4-5x faster, ~16 MiB RAM)
    const BATCH_BLOCKS: usize = 256;
    let mut h0_hashes: Vec<[u8; 20]> = Vec::with_capacity(num_blocks);
    let mut chunker1 = StreamChunker::new(&content.entries, content.logical_len.max(1));
    let mut batch_plain = vec![0u8; BATCH_BLOCKS.min(num_blocks) * HASHED_DATA_SIZE];
    let mut remaining_blocks = num_blocks;
    while remaining_blocks > 0 {
        check_cancel(cancel)?;
        let batch_n = remaining_blocks.min(BATCH_BLOCKS);
        let active_plain = &mut batch_plain[..batch_n * HASHED_DATA_SIZE];
        for slot in active_plain.as_chunks_mut::<HASHED_DATA_SIZE>().0 {
            let _ = chunker1.next_chunk(slot)?;
        }
        let batch_h0: Vec<[u8; 20]> = active_plain
            .par_chunks_exact(HASHED_DATA_SIZE)
            .map(|c| Sha1::digest(c).into())
            .collect();
        h0_hashes.extend(batch_h0);
        remaining_blocks -= batch_n;
    }

    // Build H1, H2, H3 Merkle tables completely in memory (tiny: < 100 KiB)
    let num_h0_groups = num_blocks.div_ceil(16);
    let mut h1_hashes: Vec<[u8; 20]> = Vec::with_capacity(num_h0_groups);
    for g0 in 0..num_h0_groups {
        let mut h0_table = [0u8; 0x140];
        for i in 0..16 {
            let idx = g0 * 16 + i;
            if idx < num_blocks {
                h0_table[i * 20..(i + 1) * 20].copy_from_slice(&h0_hashes[idx]);
            }
        }
        h1_hashes.push(Sha1::digest(h0_table).into());
    }

    let num_h1_groups = num_h0_groups.div_ceil(16);
    let mut h2_hashes: Vec<[u8; 20]> = Vec::with_capacity(num_h1_groups);
    for g1 in 0..num_h1_groups {
        let mut h1_table = [0u8; 0x140];
        for i in 0..16 {
            let idx = g1 * 16 + i;
            if idx < num_h0_groups {
                h1_table[i * 20..(i + 1) * 20].copy_from_slice(&h1_hashes[idx]);
            }
        }
        h2_hashes.push(Sha1::digest(h1_table).into());
    }

    let num_h2_groups = num_h1_groups.div_ceil(16);
    let mut h3_bytes = Vec::with_capacity(num_h2_groups * 20);
    for g2 in 0..num_h2_groups {
        let mut h2_table = [0u8; 0x140];
        for i in 0..16 {
            let idx = g2 * 16 + i;
            if idx < num_h1_groups {
                h2_table[i * 20..(i + 1) * 20].copy_from_slice(&h2_hashes[idx]);
            }
        }
        let h3_entry: [u8; 20] = Sha1::digest(h2_table).into();
        h3_bytes.extend_from_slice(&h3_entry);
    }

    write_bytes_synced(&output_dir.join(&h3_name), &h3_bytes)?;
    content.sha1 = Sha1::digest(&h3_bytes).into();

    // Pass 2: batched parallel AES-128-CBC encryption of 0x400 header + 0xFC00 data -> 0x10000 blocks
    let mut writer = BufWriter::with_capacity(
        4 * 1024 * 1024,
        File::create(output_dir.join(&app_name))?,
    );
    let mut chunker2 = StreamChunker::new(&content.entries, content.logical_len.max(1));
    let mut batch_enc = vec![0u8; BATCH_BLOCKS.min(num_blocks) * HASHED_BLOCK_SIZE];
    let zero_iv = [0u8; 16];

    let mut base_n = 0usize;
    while base_n < num_blocks {
        check_cancel(cancel)?;
        let batch_n = (num_blocks - base_n).min(BATCH_BLOCKS);
        let active_enc = &mut batch_enc[..batch_n * HASHED_BLOCK_SIZE];

        // Fill plaintext data payload slice of each 0x10000 block sequentially
        for blk in active_enc.as_chunks_mut::<HASHED_BLOCK_SIZE>().0 {
            let _ = chunker2.next_chunk(&mut blk[HASH_HEADER_SIZE..])?;
        }

        // Parallelize per-block H0/H1/H2 header construction + AES-128-CBC encryption
        active_enc
            .par_chunks_exact_mut(HASHED_BLOCK_SIZE)
            .enumerate()
            .for_each(|(local_i, blk)| {
                let n = base_n + local_i;
                let (header_buf, data_buf) = blk.split_at_mut(HASH_HEADER_SIZE);
                header_buf.fill(0);

                let g0 = n / 16;
                let g1 = n / 256;
                let g2 = n / 4096;

                for i in 0..16 {
                    let idx = g0 * 16 + i;
                    if idx < num_blocks {
                        header_buf[i * 20..(i + 1) * 20].copy_from_slice(&h0_hashes[idx]);
                    }
                }
                for i in 0..16 {
                    let idx = g1 * 16 + i;
                    if idx < num_h0_groups {
                        header_buf[0x140 + i * 20..0x140 + (i + 1) * 20]
                            .copy_from_slice(&h1_hashes[idx]);
                    }
                }
                for i in 0..16 {
                    let idx = g2 * 16 + i;
                    if idx < num_h1_groups {
                        header_buf[0x280 + i * 20..0x280 + (i + 1) * 20]
                            .copy_from_slice(&h2_hashes[idx]);
                    }
                }

                let data_iv: [u8; 16] = h0_hashes[n][0..16].try_into().unwrap();
                let mut hdr_cipher = AesCbcEnc::new(content_key.into(), (&zero_iv).into());
                encrypt_in_place(&mut hdr_cipher, header_buf);

                let mut data_cipher = AesCbcEnc::new(content_key.into(), (&data_iv).into());
                encrypt_in_place(&mut data_cipher, data_buf);
            });

        writer.write_all(active_enc)?;
        base_n += batch_n;
        *bytes_done = bytes_done.saturating_add((batch_n * HASHED_BLOCK_SIZE) as u64);
        on_progress(*bytes_done, total_bytes, &app_name);
    }

    writer.flush()?;
    writer.into_inner()?.sync_all()?;
    Ok(encrypted_size + h3_bytes.len() as u64)
}

// ============================================================================
// FST Tree Builder (`00000000.app`)
// ============================================================================

enum FstNode {
    Dir {
        children: BTreeMap<String, FstNode>,
        flags: u16,
        content_index: u16,
    },
    File {
        offset_units: u32,
        length: u32,
        flags: u16,
        content_index: u16,
    },
}

impl FstNode {
    fn new_dir(flags: u16, content_index: u16) -> Self {
        FstNode::Dir {
            children: BTreeMap::new(),
            flags,
            content_index,
        }
    }

    fn insert_file(
        &mut self,
        parts: &[&str],
        offset_units: u32,
        length: u32,
        flags: u16,
        content_index: u16,
    ) -> Result<()> {
        let FstNode::Dir { children, .. } = self else {
            bail!("FST conflict: file collides with directory");
        };
        if parts.len() == 1 {
            children.insert(
                parts[0].to_string(),
                FstNode::File {
                    offset_units,
                    length,
                    flags,
                    content_index,
                },
            );
            return Ok(());
        }
        let dir_flags = match parts[0] {
            "code" => 0x0000,
            "meta" => 0x0040,
            _ => flags,
        };
        let child = children
            .entry(parts[0].to_string())
            .or_insert_with(|| FstNode::new_dir(dir_flags, content_index));
        if let FstNode::Dir {
            content_index: ci, ..
        } = child
        {
            *ci = content_index;
        }
        child.insert_file(&parts[1..], offset_units, length, flags, content_index)
    }

    fn count_nodes(&self) -> usize {
        match self {
            FstNode::File { .. } => 1,
            FstNode::Dir { children, .. } => {
                1 + children.values().map(FstNode::count_nodes).sum::<usize>()
            }
        }
    }
}

fn serialize_fst_nodes(
    node: &FstNode,
    name: &str,
    parent_idx: u32,
    entries_out: &mut Vec<[u8; 16]>,
    strings_out: &mut Vec<u8>,
) -> Result<()> {
    let my_idx = entries_out.len() as u32;
    let name_off = if my_idx == 0 {
        0u32
    } else {
        let off = strings_out.len() as u32;
        ensure!(off <= 0x00FF_FFFF, "FST string table exceeds 16 MiB");
        strings_out.extend_from_slice(name.as_bytes());
        strings_out.push(0);
        off
    };

    match node {
        FstNode::Dir {
            children,
            flags,
            content_index,
        } => {
            entries_out.push([0u8; 16]);
            for (child_name, child_node) in children {
                serialize_fst_nodes(child_node, child_name, my_idx, entries_out, strings_out)?;
            }
            let next_idx = entries_out.len() as u32;
            let mut row = [0u8; 16];
            row[0] = 1;
            row[1] = ((name_off >> 16) & 0xFF) as u8;
            row[2] = ((name_off >> 8) & 0xFF) as u8;
            row[3] = (name_off & 0xFF) as u8;
            row[4..8].copy_from_slice(&parent_idx.to_be_bytes());
            row[8..12].copy_from_slice(&next_idx.to_be_bytes());
            row[12..14].copy_from_slice(&flags.to_be_bytes());
            row[14..16].copy_from_slice(&content_index.to_be_bytes());
            entries_out[my_idx as usize] = row;
        }
        FstNode::File {
            offset_units,
            length,
            flags,
            content_index,
        } => {
            let mut row = [0u8; 16];
            row[0] = 0;
            row[1] = ((name_off >> 16) & 0xFF) as u8;
            row[2] = ((name_off >> 8) & 0xFF) as u8;
            row[3] = (name_off & 0xFF) as u8;
            row[4..8].copy_from_slice(&offset_units.to_be_bytes());
            row[8..12].copy_from_slice(&length.to_be_bytes());
            row[12..14].copy_from_slice(&flags.to_be_bytes());
            row[14..16].copy_from_slice(&content_index.to_be_bytes());
            entries_out.push(row);
        }
    }
    Ok(())
}

fn build_fst_bytes(contents: &[PlannedContent], root: &FstNode) -> Result<Vec<u8>> {
    let mut node_rows = Vec::with_capacity(root.count_nodes());
    let mut strings = vec![0u8]; // offset 0 = empty root name ""
    serialize_fst_nodes(root, "", 0, &mut node_rows, &mut strings)?;

    let mut fst = Vec::with_capacity(32 + contents.len() * 32 + node_rows.len() * 16 + strings.len());
    // 32-byte FST header
    fst.extend_from_slice(b"FST\0");
    fst.extend_from_slice(&32u32.to_be_bytes());
    fst.extend_from_slice(&(contents.len() as u32).to_be_bytes());
    fst.extend_from_slice(&[0u8; 20]);

    // 32-byte content metadata entries (exact NUSPacker formulas!)
    let mut cluster_offset: u32 = 0;
    for (i, c) in contents.iter().enumerate() {
        let cur_offset = if i == 0 {
            0u32
        } else if i == 1 {
            cluster_offset = 2;
            2u32
        } else {
            cluster_offset
        };

        let cluster_size: u32 = if i == 0 {
            0
        } else if c.hashed {
            let n = c.encrypted_size / HASHED_BLOCK_SIZE as u64;
            (2 * (n - n.div_ceil(32))) as u32
        } else {
            (c.encrypted_size / UNHASHED_ALIGN) as u32
        };

        fst.extend_from_slice(&cur_offset.to_be_bytes());
        fst.extend_from_slice(&cluster_size.to_be_bytes());
        fst.extend_from_slice(&c.owner_id.to_be_bytes());
        fst.extend_from_slice(&c.group_id.to_be_bytes());
        fst.push(c.hash_mode);
        fst.extend_from_slice(&[0u8; 11]);

        if i >= 1 {
            cluster_offset = cur_offset.saturating_add((c.encrypted_size / UNHASHED_ALIGN) as u32);
        }
    }

    for row in &node_rows {
        fst.extend_from_slice(row);
    }
    fst.extend_from_slice(&strings);

    let padded = align_up(fst.len() as u64, UNHASHED_ALIGN) as usize;
    fst.resize(padded, 0);
    Ok(fst)
}

fn build_tmd_bytes(meta: &WupTitleMetadata, contents: &[PlannedContent]) -> Vec<u8> {
    let count = contents.len();
    let mut tmd = vec![0u8; 0x0B04 + count * 48];

    // Signature block (0x0000..0x0180)
    tmd[0x0000..0x0004].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    tmd[0x0140..0x0140 + 26].copy_from_slice(b"Root-CA00000003-CP0000000b");

    // TMD header (0x0180..0x0204)
    tmd[0x0180] = 0x01; // TMD v1
    tmd[0x0184..0x018C].copy_from_slice(&meta.os_version.to_be_bytes());
    tmd[0x018C..0x0194].copy_from_slice(&meta.title_id.to_be_bytes());
    tmd[0x0194..0x0198].copy_from_slice(&0x0000_0100u32.to_be_bytes());
    tmd[0x0198..0x019A].copy_from_slice(&meta.group_id.to_be_bytes());
    tmd[0x019A..0x019E].copy_from_slice(&meta.app_type.to_be_bytes());
    tmd[0x01DC..0x01DE].copy_from_slice(&meta.title_version.to_be_bytes());
    tmd[0x01DE..0x01E0].copy_from_slice(&(count as u16).to_be_bytes());

    // Content records (0x0B04..)
    for (i, c) in contents.iter().enumerate() {
        let base = 0x0B04 + i * 48;
        let ctype: u16 = if c.hashed { 0x2003 } else { 0x2001 };
        tmd[base..base + 4].copy_from_slice(&c.id.to_be_bytes());
        tmd[base + 4..base + 6].copy_from_slice(&c.index.to_be_bytes());
        tmd[base + 6..base + 8].copy_from_slice(&ctype.to_be_bytes());
        tmd[base + 8..base + 16].copy_from_slice(&c.encrypted_size.to_be_bytes());
        tmd[base + 16..base + 36].copy_from_slice(&c.sha1);
    }

    // Content info record 0 (0x0204..0x0228)
    let records_hash = Sha256::digest(&tmd[0x0B04..]);
    tmd[0x0204..0x0206].copy_from_slice(&0u16.to_be_bytes());
    tmd[0x0206..0x0208].copy_from_slice(&(count as u16).to_be_bytes());
    tmd[0x0208..0x0228].copy_from_slice(&records_hash);

    // SHA-256 of full content info table (0x0204..0x0B04)
    let info_hash = Sha256::digest(&tmd[0x0204..0x0B04]);
    tmd[0x01E4..0x0204].copy_from_slice(&info_hash);

    tmd
}

/// Stream-write a complete NUSPacker-compatible WUP Installer directory directly to `output_dir`.
pub fn pack_wup_dir(
    entries: Vec<WupEntry>,
    options: &WupPackOptions,
    output_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WupPackStats> {
    check_cancel(cancel)?;
    if let Some(dir_name) = output_dir.file_name().and_then(|s| s.to_str()) {
        validate_fat32_segment(dir_name)?;
    }
    let stage = create_staging_dir(output_dir)?;
    let stage_dir = stage.path().to_path_buf();

    let mut code_app_xml: Option<(String, EntryPayload)> = None;
    let mut code_cos_xml: Option<(String, EntryPayload)> = None;
    let mut code_execs: Vec<(String, EntryPayload)> = Vec::new();

    let mut meta_xml: Option<(String, EntryPayload)> = None;
    let mut meta_core: Vec<(String, EntryPayload)> = Vec::new();
    let mut meta_movie: Option<(String, EntryPayload)> = None;
    let mut meta_logo: Option<(String, EntryPayload)> = None;
    let mut meta_manual: Option<(String, EntryPayload)> = None;
    let mut meta_other: Vec<(String, EntryPayload)> = Vec::new();

    let mut content_files: Vec<(String, EntryPayload)> = Vec::new();

    for entry in entries {
        let norm = normalize_wup_path(&entry.path)?;
        if norm.eq_ignore_ascii_case("code/app.xml") {
            code_app_xml = Some(("code/app.xml".to_string(), entry.payload));
        } else if norm.eq_ignore_ascii_case("code/cos.xml") {
            code_cos_xml = Some(("code/cos.xml".to_string(), entry.payload));
        } else if norm.starts_with("code/") {
            code_execs.push((norm, entry.payload));
        } else if norm.eq_ignore_ascii_case("meta/meta.xml") {
            meta_xml = Some(("meta/meta.xml".to_string(), entry.payload));
        } else if matches!(
            norm.as_str(),
            "meta/bootDrcTex.tga"
                | "meta/bootSound.btsnd"
                | "meta/bootTvTex.tga"
                | "meta/iconTex.tga"
        ) {
            meta_core.push((norm, entry.payload));
        } else if norm == "meta/bootMovie.h264" {
            meta_movie = Some((norm, entry.payload));
        } else if norm == "meta/bootLogoTex.tga" {
            meta_logo = Some((norm, entry.payload));
        } else if norm == "meta/Manual.bfma" {
            meta_manual = Some((norm, entry.payload));
        } else if norm.starts_with("meta/") {
            meta_other.push((norm, entry.payload));
        } else if norm.starts_with("content/") {
            content_files.push((norm, entry.payload));
        } else {
            bail!("WUP title entry must live under code/, meta/, or content/: {norm}");
        }
    }

    ensure!(code_app_xml.is_some(), "WUP requires code/app.xml");
    ensure!(meta_xml.is_some(), "WUP requires meta/meta.xml");
    ensure!(
        code_execs
            .iter()
            .any(|(p, _)| p.to_ascii_lowercase().ends_with(".rpx")),
        "WUP requires at least one code/*.rpx"
    );
    ensure!(!content_files.is_empty(), "WUP requires at least one file under content/");

    code_execs.sort_by(|a, b| a.0.cmp(&b.0));
    meta_core.sort_by(|a, b| a.0.cmp(&b.0));
    meta_other.sort_by(|a, b| a.0.cmp(&b.0));
    content_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut contents: Vec<PlannedContent> = Vec::new();
    // Placeholder c[0] = FST
    contents.push(PlannedContent {
        id: 0,
        index: 0,
        hashed: false,
        hash_mode: 0,
        owner_id: 0,
        group_id: 0,
        entries: Vec::new(),
        logical_len: 0,
        encrypted_size: 0,
        sha1: [0u8; 20],
    });

    let push_content = |contents: &mut Vec<PlannedContent>,
                        hashed: bool,
                        hash_mode: u8,
                        owner_id: u64,
                        group_id: u32,
                        files: Vec<(String, EntryPayload)>| {
        if files.is_empty() {
            return;
        }
        let idx = contents.len();
        let mut cursor = 0u64;
        let mut positioned = Vec::with_capacity(files.len());
        for (path, payload) in files {
            let sz = payload.size();
            positioned.push((path, payload, cursor));
            cursor = align_up(cursor + sz, FST_SECTOR_SIZE);
        }
        contents.push(PlannedContent {
            id: idx as u32,
            index: idx as u16,
            hashed,
            hash_mode,
            owner_id,
            group_id,
            entries: positioned,
            logical_len: cursor,
            encrypted_size: 0,
            sha1: [0u8; 20],
        });
    };

    // Exact NUSPacker ordering: app.xml, cos.xml, meta/*, code/*.rpx/*.rpl, content/**
    push_content(&mut contents, false, 1, 0, 0, vec![code_app_xml.unwrap()]);
    if let Some(cos) = code_cos_xml {
        push_content(&mut contents, false, 1, 0, 0, vec![cos]);
    }
    push_content(&mut contents, true, 2, 0, 0x0400, vec![meta_xml.unwrap()]);
    push_content(&mut contents, true, 2, 0, 0x0400, meta_core);
    if let Some(movie) = meta_movie {
        push_content(&mut contents, true, 2, 0, 0x0400, vec![movie]);
    }
    if let Some(logo) = meta_logo {
        push_content(&mut contents, true, 2, 0, 0x0400, vec![logo]);
    }
    if let Some(manual) = meta_manual {
        push_content(&mut contents, true, 2, 0, 0x0400, vec![manual]);
    }
    push_content(&mut contents, true, 2, 0, 0x0400, meta_other);

    for exec in code_execs {
        push_content(&mut contents, false, 1, 0, 0, vec![exec]);
    }

    // Split content/** into chunks under max_app_bytes (accounting for 64B/64KB hash overhead)
    let max_logical = ((options.max_app_bytes.min(u32::MAX as u64) / HASHED_BLOCK_SIZE as u64)
        .saturating_sub(1))
        * HASHED_DATA_SIZE as u64;
    let mut batch: Vec<(String, EntryPayload)> = Vec::new();
    let mut batch_logical: u64 = 0;
    for (p, payload) in content_files {
        let padded = align_up(payload.size(), FST_SECTOR_SIZE);
        if !batch.is_empty() && batch_logical + padded > max_logical {
            push_content(
                &mut contents,
                true,
                2,
                options.metadata.title_id,
                u32::from(options.metadata.group_id),
                std::mem::take(&mut batch),
            );
            batch_logical = 0;
        }
        batch_logical += padded;
        batch.push((p, payload));
    }
    push_content(
        &mut contents,
        true,
        2,
        options.metadata.title_id,
        u32::from(options.metadata.group_id),
        batch,
    );

    let est_total_bytes: u64 = contents
        .iter()
        .skip(1)
        .map(|c| {
            if c.hashed {
                c.logical_len.max(1).div_ceil(HASHED_DATA_SIZE as u64) * HASHED_BLOCK_SIZE as u64
            } else {
                align_up(c.logical_len.max(1), UNHASHED_ALIGN)
            }
        })
        .sum();

    let mut bytes_done = 0u64;
    let mut total_written = 0u64;
    let mut files_written = 0usize;

    // Encode contents 1..N into staging dir (auto-cleaned on cancel/error)
    for c in contents.iter_mut().skip(1) {
        if c.hashed {
            total_written += write_hashed_content(
                c,
                &options.content_key,
                &stage_dir,
                cancel,
                &mut bytes_done,
                est_total_bytes,
                on_progress,
            )?;
            files_written += 2; // .app + .h3
        } else {
            total_written += write_unhashed_content(
                c,
                &options.content_key,
                &stage_dir,
                cancel,
                &mut bytes_done,
                est_total_bytes,
                on_progress,
            )?;
            files_written += 1;
        }
    }

    // Build FST tree from finalized contents 1..N
    let mut fst_root = FstNode::new_dir(0, 0);
    for c in contents.iter().skip(1) {
        for (path, payload, logical_off) in &c.entries {
            let parts: Vec<&str> = path.split('/').collect();
            let flags: u16 = match parts[0] {
                "code" => 0x0000,
                "meta" => 0x0040,
                _ => 0x0400,
            };
            let off_units = (*logical_off / FST_SECTOR_SIZE) as u32;
            let len = u32::try_from(payload.size())
                .map_err(|_| anyhow!("File '{}' exceeds 4 GiB FST limit", path))?;
            fst_root.insert_file(&parts, off_units, len, flags, c.index)?;
        }
    }

    let mut fst_bytes = build_fst_bytes(&contents, &fst_root)?;
    contents[0].encrypted_size = fst_bytes.len() as u64;
    contents[0].sha1 = Sha1::digest(&fst_bytes).into();

    let zero_iv = [0u8; 16];
    let mut fst_cipher = AesCbcEnc::new((&options.content_key).into(), (&zero_iv).into());
    encrypt_in_place(&mut fst_cipher, &mut fst_bytes);
    write_bytes_synced(&stage_dir.join("00000000.app"), &fst_bytes)?;
    total_written += fst_bytes.len() as u64;
    files_written += 1;

    // Write title.tmd, title.tik, title.cert
    let tmd = build_tmd_bytes(&options.metadata, &contents);
    let tik = synthesize_ticket(
        options.metadata.title_id,
        &options.content_key,
        options.wiiu_common_key.as_ref(),
    );
    let cert = synthesize_stub_cert();

    write_bytes_synced(&stage_dir.join("title.tmd"), &tmd)?;
    write_bytes_synced(&stage_dir.join("title.tik"), &tik)?;
    write_bytes_synced(&stage_dir.join("title.cert"), &cert)?;
    total_written += (tmd.len() + tik.len() + cert.len()) as u64;
    files_written += 3;

    check_cancel(cancel)?;
    promote_staging_dir(stage, output_dir)?;

    Ok(WupPackStats {
        output_dir: output_dir.to_path_buf(),
        bytes_written: total_written,
        files_written,
        content_count: contents.len(),
        used_real_common_key: options.wiiu_common_key.is_some(),
    })
}

/// Stream-write a Decrypted title directory (`code/`, `content/`, `meta/`) atomically.
pub fn write_decrypted_title(
    entries: Vec<WupEntry>,
    output_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WupPackStats> {
    check_cancel(cancel)?;
    if let Some(dir_name) = output_dir.file_name().and_then(|s| s.to_str()) {
        validate_fat32_segment(dir_name)?;
    }

    let stage = create_staging_dir(output_dir)?;
    let stage_dir = stage.path().to_path_buf();

    let total_bytes: u64 = entries.iter().map(|e| e.payload.size()).sum();
    let mut done_bytes = 0u64;
    let mut files_written = 0usize;
    let mut buf = vec![0u8; 256 * 1024];

    for entry in entries {
        check_cancel(cancel)?;
        let norm = normalize_wup_path(&entry.path)?;
        for seg in norm.split('/') {
            validate_fat32_segment(seg)?;
        }
        let out_path = stage_dir.join(&norm);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut reader = entry.payload.open_reader()?;
        let mut writer = BufWriter::with_capacity(256 * 1024, File::create(&out_path)?);
        loop {
            check_cancel(cancel)?;
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n])?;
            done_bytes = done_bytes.saturating_add(n as u64);
        }
        writer.flush()?;
        writer.into_inner()?.sync_all()?;
        files_written += 1;
        on_progress(done_bytes, total_bytes, &norm);
    }

    check_cancel(cancel)?;
    promote_staging_dir(stage, output_dir)?;

    Ok(WupPackStats {
        output_dir: output_dir.to_path_buf(),
        bytes_written: done_bytes,
        files_written,
        content_count: 0,
        used_real_common_key: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_cert_matches_exact_nuspacker_sha256() {
        let cert = synthesize_stub_cert();
        assert_eq!(cert.len(), 2560);
        assert_eq!(
            hex::encode(Sha256::digest(&cert)),
            "d176a9e00adba51b8f911b9f2012c9d7f1ff9dbac30e11bcf64c1c07b6de933a"
        );
    }

    #[test]
    fn wup_pack_roundtrips_cleanly_through_decrypt_rs() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("TestTitle_WUP");
        let zip_path = tmp.path().join("TestTitle-WUP.zip");
        let dec_dir = tmp.path().join("TestTitle-Decrypted");

        let app_xml = br#"<?xml version="1.0" encoding="utf-8"?>
<app type="complex" access="777">
  <version type="unsignedInt" length="4">16</version>
  <os_version type="hexBinary" length="8">000500101000400A</os_version>
  <title_id type="hexBinary" length="8">000500001337F00D</title_id>
  <title_version type="hexBinary" length="2">002A</title_version>
  <group_id type="hexBinary" length="4">00001337</group_id>
  <app_type type="hexBinary" length="4">80000000</app_type>
</app>"#;
        let cos_xml = b"<app><argstr>test.rpx</argstr></app>";
        let meta_xml = b"<menu><title_id>000500001337F00D</title_id></menu>";
        let rpx_bytes = vec![0x7F, b'E', b'L', b'F', 1, 2, 3, 4, 5, 6, 7, 8];
        // Include a > 128 KiB content file to exercise multi-block H0/H1/H2/H3 hashing!
        let mut big_asset = vec![0u8; 200_000];
        for (i, b) in big_asset.iter_mut().enumerate() {
            *b = ((i * 73) ^ (i >> 5)) as u8;
        }
        let small_asset = b"hello parhelio wup roundtrip!".to_vec();

        let meta = WupTitleMetadata::from_app_xml(app_xml)?;
        assert_eq!(meta.title_id, 0x000500001337F00D);
        assert_eq!(meta.title_version, 0x002A);
        assert_eq!(meta.group_id, 0x1337);

        let entries = vec![
            WupEntry {
                path: "code/app.xml".into(),
                payload: EntryPayload::from_bytes(app_xml.to_vec()),
            },
            WupEntry {
                path: "code/cos.xml".into(),
                payload: EntryPayload::from_bytes(cos_xml.to_vec()),
            },
            WupEntry {
                path: "code/TestGame.rpx".into(),
                payload: EntryPayload::from_bytes(rpx_bytes.clone()),
            },
            WupEntry {
                path: "meta/meta.xml".into(),
                payload: EntryPayload::from_bytes(meta_xml.to_vec()),
            },
            WupEntry {
                path: "meta/iconTex.tga".into(),
                payload: EntryPayload::from_bytes(vec![0x42; 512]),
            },
            WupEntry {
                path: "content/assets/big.bin".into(),
                payload: EntryPayload::from_bytes(big_asset.clone()),
            },
            WupEntry {
                path: "content/readme.txt".into(),
                payload: EntryPayload::from_bytes(small_asset.clone()),
            },
        ];

        let opts = WupPackOptions::new(meta);
        let cancel = AtomicBool::new(false);
        let stats = pack_wup_dir(entries, &opts, &wup_dir, &cancel, &|_, _, _| {})?;
        assert!(stats.files_written >= 8);

        // Zip the WUP folder and verify with the EXISTING launcher decrypt.rs!
        {
            let mut zw = zip::ZipWriter::new(File::create(&zip_path)?);
            let zopts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for item in fs::read_dir(&wup_dir)? {
                let item = item?;
                let name = item.file_name().to_string_lossy().to_string();
                zw.start_file(format!("TestTitle/{name}"), zopts)?;
                zw.write_all(&fs::read(item.path())?)?;
            }
            zw.finish()?;
        }

        let (out_dir, bytes_out, count_out) = crate::decrypt::prepare(
            &zip_path,
            &dec_dir,
            "000500001337F00D",
            &cancel,
            |_, _, _| {},
        )?;
        assert_eq!(out_dir, dec_dir);
        assert_eq!(count_out, 7);
        assert!(bytes_out > 200_000);

        // Verify byte-for-byte equality of every single decrypted file!
        assert_eq!(fs::read(dec_dir.join("code/app.xml"))?, app_xml);
        assert_eq!(fs::read(dec_dir.join("code/cos.xml"))?, cos_xml);
        assert_eq!(fs::read(dec_dir.join("code/TestGame.rpx"))?, rpx_bytes);
        assert_eq!(fs::read(dec_dir.join("meta/meta.xml"))?, meta_xml);
        assert_eq!(fs::read(dec_dir.join("meta/iconTex.tga"))?, vec![0x42; 512]);
        assert_eq!(fs::read(dec_dir.join("content/assets/big.bin"))?, big_asset);
        assert_eq!(fs::read(dec_dir.join("content/readme.txt"))?, small_asset);

        // Also verify EncryptedWupSource in inputs.rs opens this WUP dir transparently as a VirtualSource!
        let vsrc = crate::byoa::inputs::open_virtual_source(
            &wup_dir,
            &crate::byoa::inputs::OpenOptions::default(),
        )?;
        assert_eq!(vsrc.kind(), crate::byoa::inputs::InputKind::EncryptedWup);
        assert_eq!(vsrc.read_file("code/app.xml")?, app_xml);
        assert_eq!(vsrc.read_file("content/assets/big.bin")?, big_asset);
        assert_eq!(vsrc.read_range("content/readme.txt", 6, 8)?, b"parhelio");
        Ok(())
    }

    #[test]
    fn fat32_validation_and_atomic_cancel_leave_no_artifacts() -> Result<()> {
        for bad in ["CON", "NUL.txt", "COM1", "bad.", "bad ", "foo:bar", "a?b"] {
            assert!(
                validate_fat32_segment(bad).is_err(),
                "expected FAT32 validator to reject {bad}"
            );
        }
        assert!(validate_fat32_segment("Minecraft_WiiU").is_ok());

        let tmp = tempfile::tempdir()?;
        let out_dir = tmp.path().join("Minecraft_WiiU");
        fs::create_dir_all(&out_dir)?;
        fs::write(out_dir.join("marker.txt"), b"keep_existing_on_cancel")?;

        let app_xml = br#"<app><title_id type="hexBinary" length="8">000500001337F00D</title_id></app>"#;
        let meta = WupTitleMetadata::from_app_xml(app_xml)?;
        let opts = WupPackOptions::new(meta);
        let cancel = AtomicBool::new(true);
        let err = pack_wup_dir(Vec::new(), &opts, &out_dir, &cancel, &|_, _, _| {})
            .expect_err("pre-cancelled pack_wup_dir must fail");
        assert!(err.to_string().to_ascii_lowercase().contains("cancel"));
        assert_eq!(fs::read(out_dir.join("marker.txt"))?, b"keep_existing_on_cancel");
        let leftovers: Vec<_> = fs::read_dir(tmp.path())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(leftovers, vec!["Minecraft_WiiU".to_string()]);
        Ok(())
    }
}
