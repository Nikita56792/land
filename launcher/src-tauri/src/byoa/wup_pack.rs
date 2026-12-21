//! 100% Pure-Rust WUP / NUSPacker Encoder & Decrypted Loadiine Writer.
//!
//! Produces byte-accurate Wii U WUP Installer packages (`title.tmd`, `title.tik`,
//! `title.cert`, `00000000.app` FST, `00000001..N.app`, `*.h3`) using only public
//! homebrew encryption key `0x1337...` (ZERO proprietary keys hardcoded) and 100%
//! synthetic all-zero stub certificates in `title.cert`.
//!
//! Verified round-trip against `crate::decrypt::prepare` and real Wii U NUSPacker builds!

use crate::byoa::wuhb::EntryPayload;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use anyhow::{anyhow, bail, ensure, Context, Result};
use rayon::prelude::*;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// Public NUSPacker default homebrew content encryption key (`0x1337...`).
pub const HOMEBREW_CONTENT_KEY: [u8; 16] = [
    0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37,
];

/// Public SHA-256 digest of the retail 16-byte Wii U Common Key.
/// NEVER embed raw Nintendo key bytes; validate user-supplied keys solely via this hash.
pub const WIIU_COMMON_KEY_SHA256: &str =
    "3b4011e584ae694f59f49df13aa5f471a4230ff7c2c7078361b7d624b8eeaa9b";

const EXPECTED_STUB_CERT_SHA256: &str =
    "d176a9e00adba51b8f911b9f2012c9d7f1ff9dbac30e11bcf64c1c07b6de933a";
const TICKET_SIZE: usize = 0x0350;
const CERT_SIZE: usize = 0x0A00;
const TMD_HEADER_AND_INFO_SIZE: usize = 0x0B04;
const TMD_RECORD_SIZE: usize = 0x30;

const HASHED_BLOCK_SIZE: usize = 0x10000; // 64 KiB
const HASH_HEADER_SIZE: usize = 0x400; // 1 KiB
const HASHED_DATA_SIZE: usize = HASHED_BLOCK_SIZE - HASH_HEADER_SIZE; // 0xFC00 (64,512 B)
const UNHASHED_ALIGN: u64 = 0x8000; // 32 KiB
const FST_SECTOR_SIZE: u64 = 32; // 0x20
const DEFAULT_MAX_APP_BYTES: u64 = 0x7FFF_0000; // ~2 GiB (FAT32 & decrypt.rs safe)
const MAX_CONTENT_COUNT: usize = 256;
const MAX_FST_DEPTH: usize = 64;
const PROGRESS_STEP_BYTES: u64 = 1024 * 1024; // 1 MiB smooth throttled progress
const TRANSIENT_IO_MAX_ATTEMPTS: usize = 10;

static BACKUP_SEQ: AtomicU64 = AtomicU64::new(0);

type AesCbcEnc = cbc::Encryptor<aes::Aes128>;
type AesCbcDec = cbc::Decryptor<aes::Aes128>;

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

fn strip_xml_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 4..];
        if let Some(end) = after_open.find("-->") {
            rest = &after_open[end + 3..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn parse_xml_hex_u64(xml: &str, tag: &str) -> Result<Option<u64>> {
    let cleaned = strip_xml_comments(xml);
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut search_from = 0usize;
    while let Some(rel_pos) = cleaned[search_from..].find(&open) {
        let tag_start = search_from + rel_pos;
        let after_name = &cleaned[tag_start + open.len()..];
        // Enforce XML tag name boundary so `<title_id_extra>` never matches `<title_id>`
        let boundary_ok = after_name
            .as_bytes()
            .first()
            .is_some_and(|b| matches!(b, b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n'));
        if !boundary_ok {
            search_from = tag_start + open.len();
            continue;
        }
        let Some(gt) = after_name.find('>') else {
            return Ok(None);
        };
        if after_name[..gt].trim_end().ends_with('/') {
            return Ok(None);
        }
        let after_gt = &after_name[gt + 1..];
        let Some(end_idx) = after_gt.find(&close) else {
            return Ok(None);
        };
        let raw = after_gt[..end_idx].trim();
        if raw.is_empty() {
            return Ok(None);
        }
        let val = u64::from_str_radix(
            raw.trim_start_matches("0x").trim_start_matches("0X"),
            16,
        )
        .with_context(|| format!("Invalid hex in <{tag}>: {raw}"))?;
        return Ok(Some(val));
    }
    Ok(None)
}

pub struct WupEntry {
    /// Normalized relative path inside title tree: `"code/..."`, `"meta/..."`, or `"content/..."`
    pub path: String,
    pub payload: EntryPayload,
}

#[derive(Clone)]
pub struct WupPackOptions {
    pub metadata: WupTitleMetadata,
    pub content_key: [u8; 16],
    /// Optional user-supplied Wii U Common Key used ONLY to encrypt `title.tik[0x1BF..0x1CF]`.
    /// NEVER embedded in Parhelio. When `None`, `title.tik` encrypts with a zero key (100% compatible
    /// with `decrypt.rs` & Cemu; real Wii U WUP Installer GX2 requires the user's Wii U Common Key).
    pub wiiu_common_key: Option<[u8; 16]>,
    pub max_app_bytes: u64,
}

impl std::fmt::Debug for WupPackOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WupPackOptions")
            .field("metadata", &self.metadata)
            .field("content_key", &"[REDACTED]")
            .field(
                "wiiu_common_key",
                &self.wiiu_common_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("max_app_bytes", &self.max_app_bytes)
            .finish()
    }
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

fn validate_common_key(common_key: Option<&[u8; 16]>) -> Result<()> {
    if let Some(ck) = common_key {
        ensure!(
            *ck != [0u8; 16] && *ck != [0xFFu8; 16],
            "Invalid Wii U Common Key: all-zero or all-0xFF sentinel key is not allowed"
        );
    }
    Ok(())
}

/// Validate a user-supplied 16-byte Wii U Common Key against its public SHA-256 digest.
/// Raw key bytes are NEVER echoed in error messages.
pub fn validate_wiiu_common_key_sha256(key: &[u8; 16]) -> Result<()> {
    validate_common_key(Some(key))?;
    let actual_sha256 = hex::encode(Sha256::digest(key));
    ensure!(
        actual_sha256.eq_ignore_ascii_case(WIIU_COMMON_KEY_SHA256),
        "Invalid Wii U Common Key: supplied 16-byte key failed SHA-256 verification. Check your console otp.bin, keys.txt, or 32-character hex key."
    );
    Ok(())
}

#[derive(Debug, Clone)]
pub struct WupPackStats {
    pub output_dir: PathBuf,
    pub bytes_written: u64,
    pub files_written: usize,
    pub content_count: usize,
    pub used_real_common_key: bool,
}

/// Distinct passes during WUP directory packing so callers can report true 1× byte totals
/// per pass while keeping overall progress strictly monotonic (`Hashing`: `0.0..=0.5`,
/// `Writing`: `0.5..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WupPackPhase {
    /// Pass 1: computing SHA-1 Merkle hash trees (H0/H1/H2/H3) for hashed `.app` contents.
    Hashing,
    /// Pass 2: AES-128-CBC encrypting and streaming `.app` / `.h3` / FST / metadata files to disk.
    Writing,
}

/// Structured per-pass WUP packing progress update with true 1× byte totals.
#[derive(Debug, Clone, Copy)]
pub struct WupPackProgress<'a> {
    pub phase: WupPackPhase,
    /// Bytes processed within the current pass (1×, never `2×`).
    pub pass_bytes_done: u64,
    /// Total 1× bytes for the current pass (never `2×`).
    pub pass_bytes_total: u64,
    /// Strictly monotonic overall fraction across both passes (`0.0..=1.0`).
    pub overall_fraction: f64,
    pub current_file: &'a str,
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!("WUP packing cancelled (cancelled)");
    }
    Ok(())
}

fn is_transient_io_error(err: &std::io::Error) -> bool {
    if err.kind() == ErrorKind::PermissionDenied {
        return true;
    }
    #[cfg(target_os = "windows")]
    if let Some(code) = err.raw_os_error() {
        // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32),
        // ERROR_LOCK_VIOLATION (33), ERROR_USER_MAPPED_FILE (1224)
        if matches!(code, 5 | 32 | 33 | 1224) {
            return true;
        }
    }
    false
}

fn retry_transient_io<T, F>(cancel: Option<&AtomicBool>, mut op: F) -> std::io::Result<T>
where
    F: FnMut() -> std::io::Result<T>,
{
    for attempt in 0..TRANSIENT_IO_MAX_ATTEMPTS {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(std::io::Error::new(
                ErrorKind::Interrupted,
                "WUP operation cancelled (cancelled)",
            ));
        }
        match op() {
            Ok(val) => return Ok(val),
            Err(err) => {
                if attempt + 1 < TRANSIENT_IO_MAX_ATTEMPTS && is_transient_io_error(&err) {
                    let delay_ms = (25u64 << attempt.min(5)).min(500);
                    let mut slept = 0u64;
                    while slept < delay_ms {
                        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                            return Err(std::io::Error::new(
                                ErrorKind::Interrupted,
                                "WUP operation cancelled (cancelled)",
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

fn clear_readonly_tree(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_symlink() {
        return;
    }
    let mut perms = meta.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = perms.mode();
        let need = if meta.file_type().is_dir() { 0o700 } else { 0o200 };
        if (mode & need) != need {
            perms.set_mode(mode | need);
            let _ = fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    {
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
    if meta.file_type().is_dir() {
        if let Ok(rd) = fs::read_dir(path) {
            for entry in rd.flatten() {
                clear_readonly_tree(&entry.path());
            }
        }
    }
}

fn remove_existing_entry(
    path: &Path,
    meta: &fs::Metadata,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    if meta.file_type().is_symlink() {
        match retry_transient_io(cancel, || fs::remove_file(path)) {
            Ok(()) => Ok(()),
            Err(file_err) => retry_transient_io(cancel, || fs::remove_dir(path))
                .map_err(|_| anyhow!("Failed removing symlink {}: {file_err}", path.display())),
        }
    } else if meta.file_type().is_dir() {
        clear_readonly_tree(path);
        retry_transient_io(cancel, || {
            clear_readonly_tree(path);
            fs::remove_dir_all(path)
        })
        .with_context(|| format!("Failed cleaning stale dir {}", path.display()))
    } else {
        clear_readonly_tree(path);
        retry_transient_io(cancel, || {
            clear_readonly_tree(path);
            fs::remove_file(path)
        })
        .with_context(|| format!("Failed cleaning stale file {}", path.display()))
    }
}

fn read_retry_interrupted<R: Read + ?Sized>(
    reader: &mut R,
    buf: &mut [u8],
) -> std::io::Result<usize> {
    loop {
        match reader.read(buf) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}

fn read_exact_retry<R: Read + ?Sized>(reader: &mut R, mut buf: &mut [u8]) -> std::io::Result<()> {
    while !buf.is_empty() {
        match read_retry_interrupted(reader, buf)? {
            0 => {
                return Err(std::io::Error::new(
                    ErrorKind::UnexpectedEof,
                    "failed to fill whole buffer",
                ));
            }
            n => {
                buf = &mut buf[n..];
            }
        }
    }
    Ok(())
}

fn encrypt_in_place(cipher: &mut AesCbcEnc, data: &mut [u8]) {
    for block in data.as_chunks_mut::<16>().0 {
        cipher.encrypt_block_mut(block.into());
    }
}

fn decrypt_in_place(cipher: &mut AesCbcDec, data: &mut [u8]) {
    for block in data.as_chunks_mut::<16>().0 {
        cipher.decrypt_block_mut(block.into());
    }
}

fn write_bytes_synced(path: &Path, data: &[u8], cancel: &AtomicBool) -> Result<()> {
    let mut f = retry_transient_io(Some(cancel), || File::create(path))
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
    ensure!(
        seg.encode_utf16().count() <= 255,
        "Path segment '{}' exceeds FAT32/Windows 255 UTF-16 code unit limit",
        seg
    );
    let stem = seg
        .split('.')
        .next()
        .unwrap_or(seg)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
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

struct StagingDirGuard {
    path: Option<PathBuf>,
}

impl StagingDirGuard {
    fn create_for(output_dir: &Path, cancel: &AtomicBool) -> Result<Self> {
        let parent = match output_dir.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        retry_transient_io(Some(cancel), || fs::create_dir_all(parent))
            .with_context(|| format!("Failed to create parent directory {}", parent.display()))?;
        let td = retry_transient_io(Some(cancel), || {
            tempfile::Builder::new()
                .prefix(".parhelio-stage-")
                .tempdir_in(parent)
        })
        .with_context(|| format!("Failed to create staging directory in {}", parent.display()))?;
        Ok(Self {
            path: Some(td.keep()),
        })
    }

    fn path(&self) -> &Path {
        self.path.as_deref().expect("StagingDirGuard already consumed")
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for StagingDirGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            if let Ok(meta) = fs::symlink_metadata(&path) {
                let _ = remove_existing_entry(&path, &meta, None);
            }
        }
    }
}

fn promote_staging_dir(
    mut stage: StagingDirGuard,
    output_dir: &Path,
    cancel: &AtomicBool,
) -> Result<()> {
    let stage_path = stage.path().to_path_buf();
    let parent = match output_dir.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };

    let backup_path = match fs::symlink_metadata(output_dir) {
        Ok(_) => {
            let pid = std::process::id();
            let mut bak;
            loop {
                let seq = BACKUP_SEQ.fetch_add(1, Ordering::Relaxed);
                bak = parent.join(format!(".parhelio-old-{pid}-{seq}"));
                if fs::symlink_metadata(&bak).is_err() {
                    break;
                }
            }
            match retry_transient_io(Some(cancel), || fs::rename(output_dir, &bak)) {
                Ok(()) => Some(bak),
                Err(e) if e.kind() == ErrorKind::NotFound => None,
                Err(e) => {
                    return Err(e).with_context(|| {
                        format!("Failed to prepare existing target {}", output_dir.display())
                    });
                }
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            return Err(e)
                .with_context(|| format!("Failed to inspect target {}", output_dir.display()));
        }
    };

    if let Err(err) = retry_transient_io(Some(cancel), || fs::rename(&stage_path, output_dir)) {
        if let Some(ref bak) = backup_path {
            let _ = retry_transient_io(None, || fs::rename(bak, output_dir));
        }
        return Err(err).with_context(|| format!("Failed to commit {}", output_dir.display()));
    }

    // Disarm staging guard only after rename succeeded so stage_path isn't deleted after move
    stage.disarm();
    if let Some(bak) = backup_path {
        if let Ok(meta) = fs::symlink_metadata(&bak) {
            let _ = remove_existing_entry(&bak, &meta, None);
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

fn checked_align_up(val: u64, align: u64) -> Result<u64> {
    let rem = val % align;
    if rem == 0 {
        Ok(val)
    } else {
        val.checked_add(align - rem)
            .context("WUP alignment arithmetic overflow")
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

    // Encrypt content_key with user's Wii U Common Key (or zero key if omitted).
    // Reject sentinel all-zero / all-0xFF keys when Some(...) is explicitly supplied.
    if let Some(ck) = wiiu_common_key {
        assert!(
            *ck != [0u8; 16] && *ck != [0xFFu8; 16],
            "Invalid Wii U Common Key: all-zero or all-0xFF sentinel key is not allowed"
        );
    }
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
    let parts: Vec<&str> = norm.split('/').collect();
    let dir_depth = parts.len() - 1;
    ensure!(
        dir_depth < MAX_FST_DEPTH,
        "WUP path nesting depth {dir_depth} exceeds maximum ({MAX_FST_DEPTH}): '{norm}'"
    );
    for seg in &parts {
        ensure!(
            !seg.is_empty()
                && *seg != "."
                && *seg != ".."
                && !seg.contains(':')
                && !seg.ends_with(['.', ' '])
                && !seg.chars().any(char::is_control)
                && seg.len() <= 255
                && seg.encode_utf16().count() <= 255,
            "Invalid WUP FST path segment in '{norm}'"
        );
    }
    Ok(norm)
}

enum CaseEntry {
    Dir {
        exact_name: String,
        children: HashMap<String, CaseEntry>,
    },
    File(String),
}

struct CaseCollisionChecker {
    root: HashMap<String, CaseEntry>,
}

impl CaseCollisionChecker {
    fn new() -> Self {
        Self {
            root: HashMap::new(),
        }
    }

    fn insert(&mut self, norm_path: &str) -> Result<()> {
        let parts: Vec<&str> = norm_path.split('/').collect();
        ensure!(!parts.is_empty(), "Path cannot be empty");
        let mut current = &mut self.root;
        for &dir_seg in &parts[..parts.len() - 1] {
            let key = dir_seg.to_ascii_lowercase();
            let entry = current.entry(key).or_insert_with(|| CaseEntry::Dir {
                exact_name: dir_seg.to_string(),
                children: HashMap::new(),
            });
            match entry {
                CaseEntry::File(existing) => {
                    bail!(
                        "Case-insensitive path collision: directory '{}' in '{}' collides with file '{}'",
                        dir_seg,
                        norm_path,
                        existing
                    );
                }
                CaseEntry::Dir {
                    exact_name,
                    children,
                } => {
                    ensure!(
                        exact_name == dir_seg,
                        "Case-insensitive sibling directory collision: '{}' collides with '{}' in '{}'",
                        dir_seg,
                        exact_name,
                        norm_path
                    );
                    current = children;
                }
            }
        }
        let file_seg = parts[parts.len() - 1];
        let file_key = file_seg.to_ascii_lowercase();
        if let Some(existing) = current.get(&file_key) {
            match existing {
                CaseEntry::Dir { exact_name, .. } => {
                    bail!(
                        "Case-insensitive path collision: file '{}' collides with directory '{}'",
                        norm_path,
                        exact_name
                    );
                }
                CaseEntry::File(existing_name) => {
                    bail!(
                        "Case-insensitive sibling file collision: '{}' collides with '{}'",
                        norm_path,
                        existing_name
                    );
                }
            }
        }
        current.insert(file_key, CaseEntry::File(file_seg.to_string()));
        Ok(())
    }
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
            let n = read_retry_interrupted(
                self.cur_reader.as_mut().unwrap().as_mut(),
                &mut buf[filled..filled + want],
            )?;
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

struct HashedMerkleTables {
    num_blocks: usize,
    h0_hashes: Vec<[u8; 20]>,
    h1_hashes: Vec<[u8; 20]>,
    h2_hashes: Vec<[u8; 20]>,
    h3_bytes: Vec<u8>,
    encrypted_size: u64,
}

#[allow(clippy::too_many_arguments)]
fn write_unhashed_content(
    content: &mut PlannedContent,
    content_key: &[u8; 16],
    output_dir: &Path,
    cancel: &AtomicBool,
    pass_bytes_done: &mut u64,
    last_reported: &mut u64,
    total_output_bytes: u64,
    pass2_start_fraction: f64,
    on_progress: &(dyn Fn(WupPackProgress<'_>) + Send + Sync),
) -> Result<u64> {
    let app_name = format!("{:08x}.app", content.id);
    let app_path = output_dir.join(&app_name);
    let padded_len = checked_align_up(content.logical_len.max(1), UNHASHED_ALIGN)?;
    ensure!(
        padded_len <= u32::MAX as u64,
        "Unhashed content {app_name} ({padded_len} bytes) exceeds FAT32 4 GiB limit"
    );
    content.encrypted_size = padded_len;

    let mut iv = [0u8; 16];
    iv[..2].copy_from_slice(&content.index.to_be_bytes());
    let mut cipher = AesCbcEnc::new(content_key.into(), (&iv).into());
    let mut sha = Sha1::new();

    let file = retry_transient_io(Some(cancel), || File::create(&app_path))
        .with_context(|| format!("Failed to create {}", app_path.display()))?;
    let mut writer = BufWriter::with_capacity(512 * 1024, file);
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
        *pass_bytes_done = pass_bytes_done.saturating_add(want as u64);
        if pass_bytes_done.saturating_sub(*last_reported) >= PROGRESS_STEP_BYTES {
            *last_reported = *pass_bytes_done;
            let clamped = (*pass_bytes_done).min(total_output_bytes);
            let frac = if total_output_bytes > 0 {
                pass2_start_fraction
                    + (1.0 - pass2_start_fraction)
                        * (clamped as f64 / total_output_bytes as f64).clamp(0.0, 1.0)
            } else {
                1.0
            };
            on_progress(WupPackProgress {
                phase: WupPackPhase::Writing,
                pass_bytes_done: clamped,
                pass_bytes_total: total_output_bytes,
                overall_fraction: frac,
                current_file: &app_name,
            });
        }
    }
    writer.flush()?;
    let inner = writer
        .into_inner()
        .map_err(|e| anyhow!("Failed to flush {app_name}: {}", e.error()))?;
    inner
        .sync_all()
        .with_context(|| format!("Failed to sync {app_name}"))?;
    drop(inner);

    content.sha1 = sha.finalize().into();
    Ok(padded_len)
}

#[allow(clippy::too_many_arguments)]
fn hash_hashed_content_pass1(
    content: &mut PlannedContent,
    cancel: &AtomicBool,
    pass_bytes_done: &mut u64,
    last_reported: &mut u64,
    total_hashed_bytes: u64,
    on_progress: &(dyn Fn(WupPackProgress<'_>) + Send + Sync),
) -> Result<HashedMerkleTables> {
    let app_name = format!("{:08x}.app", content.id);

    let num_blocks_u64 = content.logical_len.max(1).div_ceil(HASHED_DATA_SIZE as u64);
    let encrypted_size = num_blocks_u64
        .checked_mul(HASHED_BLOCK_SIZE as u64)
        .context("Hashed content size overflow")?;
    ensure!(
        encrypted_size <= u32::MAX as u64,
        "Hashed content {app_name} exceeds 4 GiB limit"
    );
    let num_blocks = usize::try_from(num_blocks_u64).context("Hashed block count overflow")?;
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
            check_cancel(cancel)?;
            let _ = chunker1.next_chunk(slot)?;
            *pass_bytes_done = pass_bytes_done.saturating_add(HASHED_BLOCK_SIZE as u64);
            if pass_bytes_done.saturating_sub(*last_reported) >= PROGRESS_STEP_BYTES {
                *last_reported = *pass_bytes_done;
                let clamped = (*pass_bytes_done).min(total_hashed_bytes);
                let frac = if total_hashed_bytes > 0 {
                    0.5 * (clamped as f64 / total_hashed_bytes as f64).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                on_progress(WupPackProgress {
                    phase: WupPackPhase::Hashing,
                    pass_bytes_done: clamped,
                    pass_bytes_total: total_hashed_bytes,
                    overall_fraction: frac,
                    current_file: &app_name,
                });
            }
        }
        let batch_h0: Vec<[u8; 20]> = active_plain
            .par_chunks_exact(HASHED_DATA_SIZE)
            .map(|c| Sha1::digest(c).into())
            .collect();
        h0_hashes.extend(batch_h0);
        remaining_blocks -= batch_n;
    }
    // Release the 16 MiB Pass 1 buffer BEFORE allocating Pass 2's 16 MiB buffer (halves peak RAM)
    drop(chunker1);
    drop(batch_plain);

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

    content.sha1 = Sha1::digest(&h3_bytes).into();

    Ok(HashedMerkleTables {
        num_blocks,
        h0_hashes,
        h1_hashes,
        h2_hashes,
        h3_bytes,
        encrypted_size,
    })
}

#[allow(clippy::too_many_arguments)]
fn write_hashed_content_pass2(
    content: &PlannedContent,
    tables: HashedMerkleTables,
    content_key: &[u8; 16],
    output_dir: &Path,
    cancel: &AtomicBool,
    pass_bytes_done: &mut u64,
    last_reported: &mut u64,
    total_output_bytes: u64,
    pass2_start_fraction: f64,
    on_progress: &(dyn Fn(WupPackProgress<'_>) + Send + Sync),
) -> Result<u64> {
    const BATCH_BLOCKS: usize = 256;
    let stem = format!("{:08x}", content.id);
    let app_name = format!("{stem}.app");
    let h3_name = format!("{stem}.h3");

    let HashedMerkleTables {
        num_blocks,
        h0_hashes,
        h1_hashes,
        h2_hashes,
        h3_bytes,
        encrypted_size,
    } = tables;
    let num_h0_groups = h1_hashes.len();
    let num_h1_groups = h2_hashes.len();

    write_bytes_synced(&output_dir.join(&h3_name), &h3_bytes, cancel)?;

    // Pass 2: batched parallel AES-128-CBC encryption of 0x400 header + 0xFC00 data -> 0x10000 blocks
    let app_path = output_dir.join(&app_name);
    let app_file = retry_transient_io(Some(cancel), || File::create(&app_path))
        .with_context(|| format!("Failed to create {}", app_path.display()))?;
    let mut writer = BufWriter::with_capacity(4 * 1024 * 1024, app_file);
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
            check_cancel(cancel)?;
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
        *pass_bytes_done = pass_bytes_done.saturating_add((batch_n * HASHED_BLOCK_SIZE) as u64);
        if pass_bytes_done.saturating_sub(*last_reported) >= PROGRESS_STEP_BYTES {
            *last_reported = *pass_bytes_done;
            let clamped = (*pass_bytes_done).min(total_output_bytes);
            let frac = if total_output_bytes > 0 {
                pass2_start_fraction
                    + (1.0 - pass2_start_fraction)
                        * (clamped as f64 / total_output_bytes as f64).clamp(0.0, 1.0)
            } else {
                1.0
            };
            on_progress(WupPackProgress {
                phase: WupPackPhase::Writing,
                pass_bytes_done: clamped,
                pass_bytes_total: total_output_bytes,
                overall_fraction: frac,
                current_file: &app_name,
            });
        }
    }

    writer.flush()?;
    let inner = writer
        .into_inner()
        .map_err(|e| anyhow!("Failed to flush {app_name}: {}", e.error()))?;
    inner
        .sync_all()
        .with_context(|| format!("Failed to sync {app_name}"))?;
    drop(inner);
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
        ensure!(!parts.is_empty(), "FST path cannot be empty");
        ensure!(
            parts.len() - 1 < MAX_FST_DEPTH,
            "FST directory depth exceeds maximum ({MAX_FST_DEPTH})"
        );
        self.insert_file_inner(parts, offset_units, length, flags, content_index)
    }

    fn insert_file_inner(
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
            ensure!(
                !children.contains_key(parts[0]),
                "FST conflict: duplicate or colliding entry '{}'",
                parts[0]
            );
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
        // `flags` is already computed from the top-level section (`code`=0x0000, `meta`=0x0040, `content`=0x0400)
        // so nested dirs like `content/**/code` or `content/**/meta` properly inherit `0x0400`.
        // Preserve the FIRST child's `content_index` on multi-chunk directories (never overwrite with later chunks).
        let child = children
            .entry(parts[0].to_string())
            .or_insert_with(|| FstNode::new_dir(flags, content_index));
        child.insert_file_inner(&parts[1..], offset_units, length, flags, content_index)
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
    let my_idx = u32::try_from(entries_out.len()).context("FST node count exceeds u32")?;
    let name_off = if my_idx == 0 {
        0u32
    } else {
        let off = u32::try_from(strings_out.len()).context("FST string table exceeds u32")?;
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
            // Emit ALL direct files strictly BEFORE ALL subdirectories inside every directory
            // (matching retail WUPs, NUSPacker, and acnh_builder/wup_pack.rs), preserving
            // deterministic alphabetical order within files and within subdirectories.
            for (child_name, child_node) in children {
                if matches!(child_node, FstNode::File { .. }) {
                    serialize_fst_nodes(child_node, child_name, my_idx, entries_out, strings_out)?;
                }
            }
            if my_idx == 0 {
                // Canonical root directory order matching retail WUPs / NUSPacker: code, meta, content.
                const CANONICAL_ROOT_DIRS: [&str; 3] = ["code", "meta", "content"];
                for &canon_dir in &CANONICAL_ROOT_DIRS {
                    if let Some(child_node @ FstNode::Dir { .. }) = children.get(canon_dir) {
                        serialize_fst_nodes(
                            child_node,
                            canon_dir,
                            my_idx,
                            entries_out,
                            strings_out,
                        )?;
                    }
                }
                for (child_name, child_node) in children {
                    if matches!(child_node, FstNode::Dir { .. })
                        && !CANONICAL_ROOT_DIRS.contains(&child_name.as_str())
                    {
                        serialize_fst_nodes(
                            child_node,
                            child_name,
                            my_idx,
                            entries_out,
                            strings_out,
                        )?;
                    }
                }
            } else {
                for (child_name, child_node) in children {
                    if matches!(child_node, FstNode::Dir { .. }) {
                        serialize_fst_nodes(
                            child_node,
                            child_name,
                            my_idx,
                            entries_out,
                            strings_out,
                        )?;
                    }
                }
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
    ensure!(
        contents.len() <= MAX_CONTENT_COUNT,
        "WUP content count {} exceeds Cafe OS maximum {} (index < 256 invariant)",
        contents.len(),
        MAX_CONTENT_COUNT
    );

    // Serialize FST node & string tables FIRST so the exact FST cluster span (> 64 KiB safe!)
    // is known before emitting section headers.
    let mut node_rows = Vec::with_capacity(root.count_nodes());
    let mut strings = vec![0u8]; // offset 0 = empty root name ""
    serialize_fst_nodes(root, "", 0, &mut node_rows, &mut strings)?;

    let raw_fst_len = 32usize
        .checked_add(
            contents
                .len()
                .checked_mul(32)
                .context("FST section header size overflow")?,
        )
        .and_then(|v| v.checked_add(node_rows.len().checked_mul(16)?))
        .and_then(|v| v.checked_add(strings.len()))
        .context("FST total size overflow")?;
    let padded_fst_len = checked_align_up(raw_fst_len as u64, UNHASHED_ALIGN)?;
    ensure!(
        padded_fst_len <= u32::MAX as u64,
        "FST size ({padded_fst_len} bytes) exceeds 4 GiB limit"
    );
    // NUSPacker advances content[1]'s cluster_offset by at least 2 (64 KiB) for <= 64 KiB FSTs,
    // and by exact padded sector count for FSTs > 64 KiB so content[1] never overlaps content[0].
    let fst_clusters = ((padded_fst_len / UNHASHED_ALIGN) as u32).max(2);

    let mut fst = Vec::with_capacity(padded_fst_len as usize);
    // 32-byte FST header
    fst.extend_from_slice(b"FST\0");
    fst.extend_from_slice(&32u32.to_be_bytes());
    fst.extend_from_slice(&(contents.len() as u32).to_be_bytes());
    fst.extend_from_slice(&[0u8; 20]);

    // 32-byte content metadata entries (exact NUSPacker / acnh_builder formulas!)
    let mut cluster_offset: u64 = 0;
    for (i, c) in contents.iter().enumerate() {
        let cur_offset = u32::try_from(cluster_offset)
            .map_err(|_| anyhow!("FST section cluster_offset overflow"))?;
        let (cluster_size, next_offset) = if i == 0 {
            (0u32, u64::from(fst_clusters))
        } else {
            let sectors = c.encrypted_size / UNHASHED_ALIGN;
            let sz = if c.hashed {
                sectors.saturating_sub(((sectors / 64) + 1) * 2)
            } else {
                sectors
            };
            let sz_u32 = u32::try_from(sz)
                .map_err(|_| anyhow!("FST section cluster_size overflow"))?;
            let next = cluster_offset
                .checked_add(sectors)
                .context("FST section cluster_offset overflow")?;
            (sz_u32, next)
        };

        fst.extend_from_slice(&cur_offset.to_be_bytes());
        fst.extend_from_slice(&cluster_size.to_be_bytes());
        fst.extend_from_slice(&c.owner_id.to_be_bytes());
        fst.extend_from_slice(&c.group_id.to_be_bytes());
        fst.push(c.hash_mode);
        fst.extend_from_slice(&[0u8; 11]);

        cluster_offset = next_offset;
    }

    for row in &node_rows {
        fst.extend_from_slice(row);
    }
    fst.extend_from_slice(&strings);

    fst.resize(padded_fst_len as usize, 0);
    Ok(fst)
}

fn build_tmd_bytes(meta: &WupTitleMetadata, contents: &[PlannedContent]) -> Vec<u8> {
    let count = contents.len();
    assert!(
        count <= MAX_CONTENT_COUNT,
        "TMD content count {count} exceeds Cafe OS maximum {MAX_CONTENT_COUNT}"
    );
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
/// Reports true 1× byte totals per pass (never `2×`) via `on_progress`.
pub fn pack_wup_dir(
    entries: Vec<WupEntry>,
    options: &WupPackOptions,
    output_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WupPackStats> {
    pack_wup_dir_with_progress(entries, options, output_dir, cancel, &|p| {
        on_progress(p.pass_bytes_done, p.pass_bytes_total, p.current_file);
    })
}

/// Stream-write a complete NUSPacker-compatible WUP Installer directory directly to `output_dir`,
/// emitting structured per-pass `WupPackProgress` updates (Pass 1 SHA-1 hashing -> `0.0..=0.5`,
/// Pass 2 AES-128-CBC writing -> `0.5..=1.0`) with true 1× byte totals per pass.
pub fn pack_wup_dir_with_progress(
    entries: Vec<WupEntry>,
    options: &WupPackOptions,
    output_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(WupPackProgress<'_>) + Send + Sync),
) -> Result<WupPackStats> {
    check_cancel(cancel)?;
    validate_common_key(options.wiiu_common_key.as_ref())?;
    if let Some(dir_name) = output_dir.file_name().and_then(|s| s.to_str()) {
        validate_fat32_segment(dir_name)?;
    }

    let mut code_app_xml: Option<(String, EntryPayload)> = None;
    let mut code_cos_xml: Option<(String, EntryPayload)> = None;
    let mut code_preload: Option<(String, EntryPayload)> = None;
    let mut code_execs: Vec<(String, EntryPayload)> = Vec::new();

    let mut meta_xml: Option<(String, EntryPayload)> = None;
    let mut meta_core: Vec<(String, EntryPayload)> = Vec::new();
    let mut meta_movie: Option<(String, EntryPayload)> = None;
    let mut meta_logo: Option<(String, EntryPayload)> = None;
    let mut meta_manual: Option<(String, EntryPayload)> = None;
    let mut meta_other: Vec<(String, EntryPayload)> = Vec::new();

    let mut content_files: Vec<(String, EntryPayload)> = Vec::new();
    let mut case_checker = CaseCollisionChecker::new();

    for entry in entries {
        let norm = normalize_wup_path(&entry.path)?;
        let file_size = entry.payload.size();
        ensure!(
            file_size <= u32::MAX as u64,
            "File '{}' ({file_size} bytes) exceeds 4 GiB FST/FAT32 limit",
            norm
        );

        let canonical = if norm.eq_ignore_ascii_case("code/app.xml") {
            "code/app.xml".to_string()
        } else if norm.eq_ignore_ascii_case("code/cos.xml") {
            "code/cos.xml".to_string()
        } else if norm.eq_ignore_ascii_case("code/preload.txt") {
            "code/preload.txt".to_string()
        } else if norm.eq_ignore_ascii_case("meta/meta.xml") {
            "meta/meta.xml".to_string()
        } else {
            norm
        };
        case_checker.insert(&canonical)?;

        if canonical == "code/app.xml" {
            code_app_xml = Some((canonical, entry.payload));
        } else if canonical == "code/cos.xml" {
            code_cos_xml = Some((canonical, entry.payload));
        } else if canonical == "code/preload.txt" {
            code_preload = Some((canonical, entry.payload));
        } else if canonical.starts_with("code/") {
            code_execs.push((canonical, entry.payload));
        } else if canonical == "meta/meta.xml" {
            meta_xml = Some((canonical, entry.payload));
        } else if matches!(
            canonical.as_str(),
            "meta/bootDrcTex.tga"
                | "meta/bootSound.btsnd"
                | "meta/bootTvTex.tga"
                | "meta/iconTex.tga"
        ) {
            meta_core.push((canonical, entry.payload));
        } else if canonical == "meta/bootMovie.h264" {
            meta_movie = Some((canonical, entry.payload));
        } else if canonical == "meta/bootLogoTex.tga" {
            meta_logo = Some((canonical, entry.payload));
        } else if canonical == "meta/Manual.bfma" {
            meta_manual = Some((canonical, entry.payload));
        } else if canonical.starts_with("meta/") {
            meta_other.push((canonical, entry.payload));
        } else if canonical.starts_with("content/") {
            content_files.push((canonical, entry.payload));
        } else {
            bail!("WUP title entry must live under code/, meta/, or content/: {canonical}");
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
                        files: Vec<(String, EntryPayload)>|
     -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        let idx = contents.len();
        ensure!(
            idx < MAX_CONTENT_COUNT,
            "WUP content count exceeds Cafe OS maximum {} (index < 256 invariant)",
            MAX_CONTENT_COUNT
        );
        let mut cursor = 0u64;
        let mut positioned = Vec::with_capacity(files.len());
        for (path, payload) in files {
            let sz = payload.size();
            positioned.push((path, payload, cursor));
            let next = cursor
                .checked_add(sz)
                .context("WUP content logical offset overflow")?;
            cursor = checked_align_up(next, FST_SECTOR_SIZE)?;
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
        Ok(())
    };

    // Exact NUSPacker ordering: app.xml, cos.xml, meta/*, code/*.rpx/*.rpl, code/preload.txt (hashed!), content/**
    push_content(&mut contents, false, 1, 0, 0, vec![code_app_xml.unwrap()])?;
    if let Some(cos) = code_cos_xml {
        push_content(&mut contents, false, 1, 0, 0, vec![cos])?;
    }
    push_content(&mut contents, true, 2, 0, 0x0400, vec![meta_xml.unwrap()])?;
    push_content(&mut contents, true, 2, 0, 0x0400, meta_core)?;
    if let Some(movie) = meta_movie {
        push_content(&mut contents, true, 2, 0, 0x0400, vec![movie])?;
    }
    if let Some(logo) = meta_logo {
        push_content(&mut contents, true, 2, 0, 0x0400, vec![logo])?;
    }
    if let Some(manual) = meta_manual {
        push_content(&mut contents, true, 2, 0, 0x0400, vec![manual])?;
    }
    push_content(&mut contents, true, 2, 0, 0x0400, meta_other)?;

    for exec in code_execs {
        push_content(&mut contents, false, 1, 0, 0, vec![exec])?;
    }
    if let Some(preload) = code_preload {
        push_content(&mut contents, true, 2, 0, 0, vec![preload])?;
    }

    // Cafe OS requires content owner_id to mask off the title-type nibble (update/DLC -> base title ID).
    let content_owner_id = options.metadata.title_id & !0x0000_000F_0000_0000u64;

    // Split content/** into chunks under max_app_bytes (accounting for 1 KiB / 64 KiB hash overhead)
    let max_blocks = (options.max_app_bytes.min(u32::MAX as u64) / HASHED_BLOCK_SIZE as u64)
        .saturating_sub(1)
        .max(1);
    let max_logical = max_blocks * HASHED_DATA_SIZE as u64;
    let mut batch: Vec<(String, EntryPayload)> = Vec::new();
    let mut batch_logical: u64 = 0;
    for (p, payload) in content_files {
        let padded = checked_align_up(payload.size(), FST_SECTOR_SIZE)?;
        if !batch.is_empty() && batch_logical.saturating_add(padded) > max_logical {
            push_content(
                &mut contents,
                true,
                2,
                content_owner_id,
                u32::from(options.metadata.group_id),
                std::mem::take(&mut batch),
            )?;
            batch_logical = 0;
        }
        batch_logical = batch_logical
            .checked_add(padded)
            .context("WUP batch logical size overflow")?;
        batch.push((p, payload));
    }
    push_content(
        &mut contents,
        true,
        2,
        content_owner_id,
        u32::from(options.metadata.group_id),
        batch,
    )?;

    ensure!(
        contents.len() <= MAX_CONTENT_COUNT,
        "WUP content count {} exceeds Cafe OS maximum {} (index < 256 invariant)",
        contents.len(),
        MAX_CONTENT_COUNT
    );

    // Upfront FAT32 4 GiB validation & exact 1× per-pass byte totals (NEVER 2×!).
    let mut total_hashed_bytes: u64 = 0;
    let mut total_output_bytes: u64 = 0;
    let mut first_hashed_app: Option<String> = None;
    let mut last_hashed_app: Option<String> = None;
    let mut first_app: Option<String> = None;
    for c in contents.iter().skip(1) {
        let app_name = format!("{:08x}.app", c.id);
        if first_app.is_none() {
            first_app = Some(app_name.clone());
        }
        if c.hashed {
            let blocks = c.logical_len.max(1).div_ceil(HASHED_DATA_SIZE as u64);
            let enc = blocks
                .checked_mul(HASHED_BLOCK_SIZE as u64)
                .context("Hashed content size overflow")?;
            ensure!(
                enc <= u32::MAX as u64,
                "Hashed content {:08x}.app ({enc} bytes) exceeds FAT32 4 GiB limit",
                c.id
            );
            total_hashed_bytes = total_hashed_bytes.saturating_add(enc);
            total_output_bytes = total_output_bytes.saturating_add(enc);
            if first_hashed_app.is_none() {
                first_hashed_app = Some(app_name.clone());
            }
            last_hashed_app = Some(app_name);
        } else {
            let padded = checked_align_up(c.logical_len.max(1), UNHASHED_ALIGN)?;
            ensure!(
                padded <= u32::MAX as u64,
                "Unhashed content {:08x}.app ({padded} bytes) exceeds FAT32 4 GiB limit",
                c.id
            );
            total_output_bytes = total_output_bytes.saturating_add(padded);
        }
    }

    let stage = StagingDirGuard::create_for(output_dir, cancel)?;
    let stage_dir = stage.path().to_path_buf();

    // Pass 1: SHA-1 Merkle hashing across all hashed contents (0.0..=0.5, 1× bytes)
    let mut merkle_tables: Vec<Option<HashedMerkleTables>> = Vec::with_capacity(contents.len());
    merkle_tables.push(None); // c[0] = FST
    if total_hashed_bytes > 0 {
        let mut pass1_done = 0u64;
        let mut pass1_last_reported = 0u64;
        on_progress(WupPackProgress {
            phase: WupPackPhase::Hashing,
            pass_bytes_done: 0,
            pass_bytes_total: total_hashed_bytes,
            overall_fraction: 0.0,
            current_file: first_hashed_app.as_deref().unwrap_or("00000001.app"),
        });
        for c in contents.iter_mut().skip(1) {
            if c.hashed {
                let tables = hash_hashed_content_pass1(
                    c,
                    cancel,
                    &mut pass1_done,
                    &mut pass1_last_reported,
                    total_hashed_bytes,
                    on_progress,
                )?;
                merkle_tables.push(Some(tables));
            } else {
                merkle_tables.push(None);
            }
        }
        on_progress(WupPackProgress {
            phase: WupPackPhase::Hashing,
            pass_bytes_done: total_hashed_bytes,
            pass_bytes_total: total_hashed_bytes,
            overall_fraction: 0.5,
            current_file: last_hashed_app.as_deref().unwrap_or("00000001.app"),
        });
    } else {
        for _ in contents.iter().skip(1) {
            merkle_tables.push(None);
        }
    }

    // Pass 2: AES-128-CBC encryption & writing all contents 1..N into staging dir (0.5..=1.0, 1× bytes)
    let pass2_start_fraction = if total_hashed_bytes > 0 { 0.5 } else { 0.0 };
    let mut pass2_done = 0u64;
    let mut pass2_last_reported = 0u64;
    let mut total_written = 0u64;
    let mut files_written = 0usize;

    on_progress(WupPackProgress {
        phase: WupPackPhase::Writing,
        pass_bytes_done: 0,
        pass_bytes_total: total_output_bytes,
        overall_fraction: pass2_start_fraction,
        current_file: first_app.as_deref().unwrap_or("00000001.app"),
    });

    for (idx, c) in contents.iter_mut().enumerate().skip(1) {
        if c.hashed {
            let tables = merkle_tables[idx]
                .take()
                .context("Internal error: missing Pass 1 Merkle tables for hashed content")?;
            total_written += write_hashed_content_pass2(
                c,
                tables,
                &options.content_key,
                &stage_dir,
                cancel,
                &mut pass2_done,
                &mut pass2_last_reported,
                total_output_bytes,
                pass2_start_fraction,
                on_progress,
            )?;
            files_written += 2; // .app + .h3
        } else {
            total_written += write_unhashed_content(
                c,
                &options.content_key,
                &stage_dir,
                cancel,
                &mut pass2_done,
                &mut pass2_last_reported,
                total_output_bytes,
                pass2_start_fraction,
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
            let off_units = u32::try_from(*logical_off / FST_SECTOR_SIZE)
                .map_err(|_| anyhow!("File '{}' FST sector offset exceeds u32 limit", path))?;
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
    write_bytes_synced(&stage_dir.join("00000000.app"), &fst_bytes, cancel)?;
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

    write_bytes_synced(&stage_dir.join("title.tmd"), &tmd, cancel)?;
    write_bytes_synced(&stage_dir.join("title.tik"), &tik, cancel)?;
    write_bytes_synced(&stage_dir.join("title.cert"), &cert, cancel)?;
    total_written += (tmd.len() + tik.len() + cert.len()) as u64;
    files_written += 3;

    check_cancel(cancel)?;
    crate::drives::sync_parent_dir(&stage_dir);
    crate::drives::scrub_macos_junk_on_path(&stage_dir);

    // Independent post-pack cryptographic verification + uncached read-back from disk/SD
    // BEFORE committing staging -> output_dir so any write error fails fast without clobbering output_dir.
    let verified_files =
        verify_packed_wup_on_disk(&stage_dir, options.wiiu_common_key.as_ref(), cancel)
            .context("Post-pack uncached WUP read-back verification failed")?;
    let expected_fst_files: usize = contents.iter().skip(1).map(|c| c.entries.len()).sum();
    ensure!(
        verified_files == expected_fst_files,
        "Post-pack FST file count mismatch on read-back (verified {verified_files}, expected {expected_fst_files})"
    );

    check_cancel(cancel)?;
    promote_staging_dir(stage, output_dir, cancel)?;
    crate::drives::sync_parent_dir(output_dir);
    crate::drives::scrub_macos_junk_on_path(output_dir);
    on_progress(WupPackProgress {
        phase: WupPackPhase::Writing,
        pass_bytes_done: total_output_bytes,
        pass_bytes_total: total_output_bytes,
        overall_fraction: 1.0,
        current_file: "title.tmd",
    });

    Ok(WupPackStats {
        output_dir: output_dir.to_path_buf(),
        bytes_written: total_written,
        files_written,
        content_count: contents.len(),
        used_real_common_key: options.wiiu_common_key.is_some(),
    })
}

// ============================================================================
// Independent Post-Pack Uncached Cryptographic Verifier
// ============================================================================

struct VerifiedTmdRecord {
    cid: u32,
    index: u16,
    hashed: bool,
    size: u64,
    sha1: [u8; 20],
}

#[inline]
fn u32_be(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn resolve_wup_content_path(wup_dir: &Path, cid: u32, ext: &str) -> Result<PathBuf> {
    let lower = wup_dir.join(format!("{cid:08x}.{ext}"));
    if lower.is_file() {
        return Ok(lower);
    }
    let upper = wup_dir.join(format!("{cid:08X}.{ext}"));
    if upper.is_file() {
        return Ok(upper);
    }
    bail!("Missing packed WUP content file {cid:08x}.{ext}")
}

fn read_uncached_bounded(path: &Path, max_bytes: u64, cancel: &AtomicBool) -> Result<Vec<u8>> {
    check_cancel(cancel)?;
    let mut file = retry_transient_io(Some(cancel), || {
        crate::drives::open_file_uncached_readonly(path)
    })
    .with_context(|| format!("Failed to open {} uncached for verification", path.display()))?;
    let meta = file
        .metadata()
        .with_context(|| format!("Failed to stat {}", path.display()))?;
    ensure!(
        meta.is_file(),
        "Expected regular file on read-back: {}",
        path.display()
    );
    let expected_len = meta.len();
    ensure!(
        expected_len > 0 && expected_len <= max_bytes,
        "Invalid file size for {} ({expected_len} bytes, allowed 1..={max_bytes})",
        path.display()
    );

    let mut out = Vec::with_capacity(expected_len as usize);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        check_cancel(cancel)?;
        let n = read_retry_interrupted(&mut file, &mut chunk)
            .with_context(|| format!("Failed reading {} uncached", path.display()))?;
        if n == 0 {
            break;
        }
        ensure!(
            (out.len() as u64).saturating_add(n as u64) <= max_bytes,
            "File {} grew beyond {max_bytes}-byte limit during uncached read-back",
            path.display()
        );
        out.extend_from_slice(&chunk[..n]);
    }
    ensure!(
        out.len() as u64 == expected_len,
        "Read-back size mismatch for {} (read {} bytes, stat reported {expected_len})",
        path.display(),
        out.len()
    );
    Ok(out)
}

fn validate_decrypted_fst(fst: &[u8], records: &[VerifiedTmdRecord]) -> Result<usize> {
    ensure!(
        fst.len() >= 32
            && &fst[..4] == b"FST\0"
            && u32_be(fst, 4) == 0x20
            && u32_be(fst, 8) as usize == records.len(),
        "Invalid decrypted FST header (wrong Wii U Common Key or corrupted 00000000.app)"
    );
    let base = 0x20 + records.len() * 0x20;
    ensure!(base + 16 <= fst.len(), "Truncated FST root entry");
    ensure!(
        fst[base] == 0x01,
        "Invalid FST root entry type 0x{:02x} (expected 0x01 directory)",
        fst[base]
    );
    let count = u32_be(fst, base + 8) as usize;
    ensure!(
        count >= 1 && count <= 200_000 && base + count * 16 <= fst.len(),
        "Invalid FST entry count {count}"
    );

    let strings = &fst[base + count * 16..];
    let mut stack: Vec<usize> = vec![count];
    let mut file_count = 0usize;

    for i in 1..count {
        while i >= *stack.last().unwrap() {
            stack.pop();
        }
        let row = &fst[base + i * 16..base + (i + 1) * 16];
        let name_off = (u32_be(row, 0) & 0x00FF_FFFF) as usize;
        let tail = strings
            .get(name_off..)
            .with_context(|| format!("FST string offset out of bounds at entry {i}"))?;
        let end = tail
            .iter()
            .take(256)
            .position(|&b| b == 0)
            .with_context(|| format!("Unterminated or oversized FST filename at entry {i}"))?;
        let name = std::str::from_utf8(&tail[..end])
            .with_context(|| format!("Non-UTF-8 FST filename at entry {i}"))?;
        ensure!(
            !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0']),
            "Unsafe FST filename '{name}' at entry {i}"
        );

        let limit = *stack.last().unwrap();
        let length = u32_be(row, 8);
        if row[0] == 1 {
            ensure!(
                (length as usize) > i && (length as usize) <= limit && stack.len() < MAX_FST_DEPTH,
                "Invalid FST directory bounds at entry {i} ('{name}')"
            );
            stack.push(length as usize);
        } else {
            let cid = u16::from_be_bytes([row[14], row[15]]) as usize;
            ensure!(
                row[0] == 0 && cid >= 1 && cid < records.len(),
                "Invalid FST file entry {i} ('{name}'): kind=0x{:02x}, cid={cid}",
                row[0]
            );
            let offset = (u32_be(row, 4) as u64) << 5;
            let len = u64::from(length);
            let max_plain = if records[cid].hashed {
                (records[cid].size / HASHED_BLOCK_SIZE as u64) * HASHED_DATA_SIZE as u64
            } else {
                records[cid].size
            };
            ensure!(
                offset.saturating_add(len) <= max_plain,
                "FST file '{name}' range [0x{offset:x}..0x{:x}) exceeds content {:08x}.app",
                offset.saturating_add(len),
                records[cid].cid
            );
            file_count += 1;
        }
    }

    Ok(file_count)
}

/// Independently re-open EVERY file in `wup_dir` via `crate::drives::open_file_uncached_readonly`
/// (bypassing OS page cache), verify exact byte lengths of `title.cert`, `title.tik`, `title.tmd`,
/// and every `*.app` / `*.h3`, validate TMD SHA-256 chains, decrypt `title.tik` and `00000000.app`
/// FST, verify every non-hashed `.app` raw SHA-1 against TMD, and verify every hashed `.app` + `.h3`
/// full H0/H1/H2/H3 Merkle tree + TMD SHA-1.
///
/// Returns the verified FST file count on success; fails immediately on ANY byte mismatch.
pub fn verify_packed_wup_on_disk(
    wup_dir: &Path,
    wiiu_common_key: Option<&[u8; 16]>,
    cancel: &AtomicBool,
) -> Result<usize> {
    check_cancel(cancel)?;
    validate_common_key(wiiu_common_key)?;

    // 1. Verify title.cert (uncached)
    let cert_bytes = read_uncached_bounded(&wup_dir.join("title.cert"), CERT_SIZE as u64, cancel)?;
    ensure!(
        cert_bytes.len() == CERT_SIZE,
        "Invalid title.cert size ({} bytes, expected {CERT_SIZE} bytes)",
        cert_bytes.len()
    );
    let cert_sha = hex::encode(Sha256::digest(&cert_bytes));
    ensure!(
        cert_sha == EXPECTED_STUB_CERT_SHA256,
        "title.cert SHA-256 mismatch on uncached read-back (got {cert_sha}, expected {EXPECTED_STUB_CERT_SHA256})"
    );

    // 2. Verify title.tik (uncached) and independently decrypt title key
    let tik_bytes = read_uncached_bounded(&wup_dir.join("title.tik"), TICKET_SIZE as u64, cancel)?;
    ensure!(
        tik_bytes.len() == TICKET_SIZE,
        "Invalid title.tik size ({} bytes, expected {TICKET_SIZE} bytes)",
        tik_bytes.len()
    );
    ensure!(
        u32_be(&tik_bytes, 0) == 0x0001_0004 && tik_bytes[0x01BC] == 0x01,
        "Invalid title.tik header or version on uncached read-back"
    );
    let common_key = wiiu_common_key.copied().unwrap_or([0u8; 16]);
    let mut tik_iv = [0u8; 16];
    tik_iv[..8].copy_from_slice(&tik_bytes[0x01DC..0x01E4]);
    let mut title_key = [0u8; 16];
    title_key.copy_from_slice(&tik_bytes[0x01BF..0x01CF]);
    let mut tik_dec = AesCbcDec::new((&common_key).into(), (&tik_iv).into());
    tik_dec.decrypt_block_mut((&mut title_key).into());

    // 3. Verify title.tmd (uncached) + SHA-256 ContentInfo & record table chains
    let tmd_bytes = read_uncached_bounded(&wup_dir.join("title.tmd"), 4 * 1024 * 1024, cancel)?;
    ensure!(
        tmd_bytes.len() >= TMD_HEADER_AND_INFO_SIZE,
        "Truncated title.tmd on uncached read-back ({} bytes)",
        tmd_bytes.len()
    );
    ensure!(
        u32_be(&tmd_bytes, 0) == 0x0001_0004 && tmd_bytes[0x0180] == 0x01,
        "Invalid title.tmd signature type or version on uncached read-back"
    );
    ensure!(
        tmd_bytes[0x018C..0x0194] == tik_bytes[0x01DC..0x01E4],
        "Title ID mismatch between title.tmd and title.tik on uncached read-back"
    );

    let content_count = u16::from_be_bytes([tmd_bytes[0x01DE], tmd_bytes[0x01DF]]) as usize;
    ensure!(
        (1..=MAX_CONTENT_COUNT).contains(&content_count),
        "Invalid TMD content_count {content_count} (expected 1..={MAX_CONTENT_COUNT})"
    );
    let expected_tmd_len = TMD_HEADER_AND_INFO_SIZE + content_count * TMD_RECORD_SIZE;
    ensure!(
        tmd_bytes.len() == expected_tmd_len,
        "Invalid title.tmd size ({} bytes, expected {expected_tmd_len} bytes)",
        tmd_bytes.len()
    );

    let content_info_table = &tmd_bytes[0x0204..TMD_HEADER_AND_INFO_SIZE];
    ensure!(
        Sha256::digest(content_info_table)[..] == tmd_bytes[0x01E4..0x0204],
        "title.tmd ContentInfo table SHA-256 mismatch on uncached read-back"
    );

    let records_bytes = &tmd_bytes[TMD_HEADER_AND_INFO_SIZE..];
    let mut covered = 0usize;
    let (groups, groups_rem) = content_info_table.as_chunks::<36>();
    debug_assert!(groups_rem.is_empty());
    for group in groups {
        let start = u16::from_be_bytes([group[0], group[1]]) as usize;
        let len = u16::from_be_bytes([group[2], group[3]]) as usize;
        if len == 0 {
            continue;
        }
        ensure!(
            start == covered && start + len <= content_count,
            "Invalid title.tmd ContentInfo group range"
        );
        let rec_slice = &records_bytes[start * TMD_RECORD_SIZE..(start + len) * TMD_RECORD_SIZE];
        ensure!(
            Sha256::digest(rec_slice)[..] == group[4..36],
            "title.tmd content record group SHA-256 mismatch on uncached read-back"
        );
        covered += len;
    }
    ensure!(
        covered == content_count,
        "title.tmd ContentInfo covers only {covered} of {content_count} records"
    );

    let mut records = Vec::with_capacity(content_count);
    let (record_rows, record_rem) = records_bytes.as_chunks::<TMD_RECORD_SIZE>();
    debug_assert!(record_rem.is_empty());
    for (i, row) in record_rows.iter().enumerate() {
        let cid = u32_be(row, 0);
        let index = u16::from_be_bytes([row[4], row[5]]);
        let flags = u16::from_be_bytes([row[6], row[7]]);
        let size = u64::from_be_bytes(row[8..16].try_into().unwrap());
        ensure!(
            (flags & 0x0001) != 0,
            "TMD record {i} ({cid:08x}.app) missing encrypted flag (0x0001)"
        );
        let hashed = (flags & 0x0002) != 0;
        ensure!(
            index as usize == i && cid == i as u32,
            "Unexpected TMD record {i}: cid=0x{cid:08x}, index={index}"
        );
        ensure!(
            size > 0 && size <= u32::MAX as u64,
            "Invalid TMD content size {size} for {cid:08x}.app"
        );
        let align = if hashed {
            HASHED_BLOCK_SIZE as u64
        } else {
            16
        };
        ensure!(
            size % align == 0,
            "Misaligned TMD content size {size} for {cid:08x}.app (expected multiple of {align})"
        );
        let mut sha1 = [0u8; 20];
        sha1.copy_from_slice(&row[16..36]);
        records.push(VerifiedTmdRecord {
            cid,
            index,
            hashed,
            size,
            sha1,
        });
    }

    // 4. Verify 00000000.app FST (uncached read-back, decrypt, SHA-1, FST structural parse)
    ensure!(
        !records[0].hashed,
        "Invalid FST content 00000000.app: must not be hashed"
    );
    let fst_path = resolve_wup_content_path(wup_dir, records[0].cid, "app")?;
    let mut fst_bytes = read_uncached_bounded(&fst_path, records[0].size, cancel)?;
    ensure!(
        fst_bytes.len() as u64 == records[0].size,
        "00000000.app size mismatch on uncached read-back ({} bytes, TMD says {})",
        fst_bytes.len(),
        records[0].size
    );
    let mut fst_dec = AesCbcDec::new((&title_key).into(), (&[0u8; 16]).into());
    decrypt_in_place(&mut fst_dec, &mut fst_bytes);
    ensure!(
        Sha1::digest(&fst_bytes)[..] == records[0].sha1,
        "00000000.app FST SHA-1 mismatch on uncached read-back (wrong Wii U Common Key or corrupted media)"
    );
    let verified_fst_files = validate_decrypted_fst(&fst_bytes, &records)?;

    // 5. Verify EVERY content 1..content_count via uncached read-back
    const VERIFY_BATCH_BLOCKS: usize = 256; // 16 MiB sequential read batches
    for rec in records.iter().skip(1) {
        check_cancel(cancel)?;
        let app_path = resolve_wup_content_path(wup_dir, rec.cid, "app")?;
        let mut app_file = retry_transient_io(Some(cancel), || {
            crate::drives::open_file_uncached_readonly(&app_path)
        })
        .with_context(|| format!("Failed opening {:08x}.app uncached", rec.cid))?;
        let app_len = app_file
            .metadata()
            .with_context(|| format!("Failed stat on {:08x}.app", rec.cid))?
            .len();
        ensure!(
            app_len == rec.size,
            "{:08x}.app size mismatch on uncached read-back ({app_len} bytes, TMD says {})",
            rec.cid,
            rec.size
        );

        if rec.hashed {
            let block_count = (rec.size / HASHED_BLOCK_SIZE as u64) as usize;
            ensure!(block_count >= 1, "Empty hashed content {:08x}.app", rec.cid);
            let expected_h3_len = block_count.div_ceil(4096) * 20;
            let h3_path = resolve_wup_content_path(wup_dir, rec.cid, "h3")?;
            let h3_bytes = read_uncached_bounded(&h3_path, expected_h3_len as u64, cancel)?;
            ensure!(
                h3_bytes.len() == expected_h3_len,
                "{:08x}.h3 size mismatch on uncached read-back ({} bytes, expected {expected_h3_len})",
                rec.cid,
                h3_bytes.len()
            );
            ensure!(
                Sha1::digest(&h3_bytes)[..] == rec.sha1,
                "{:08x}.h3 SHA-1 mismatch against TMD on uncached read-back (possible SD/USB write corruption)",
                rec.cid
            );

            let mut idx_iv = [0u8; 16];
            idx_iv[..2].copy_from_slice(&rec.index.to_be_bytes());
            let mut batch_buf = vec![0u8; VERIFY_BATCH_BLOCKS.min(block_count) * HASHED_BLOCK_SIZE];
            let mut base_b = 0usize;

            while base_b < block_count {
                check_cancel(cancel)?;
                let batch_n = (block_count - base_b).min(VERIFY_BATCH_BLOCKS);
                let active = &mut batch_buf[..batch_n * HASHED_BLOCK_SIZE];
                read_exact_retry(&mut app_file, active).with_context(|| {
                    format!(
                        "Unexpected EOF reading {:08x}.app at block {base_b} during uncached read-back",
                        rec.cid
                    )
                })?;

                active
                    .par_chunks_exact_mut(HASHED_BLOCK_SIZE)
                    .enumerate()
                    .try_for_each(|(local_i, blk)| -> Result<()> {
                        let b = base_b + local_i;
                        let (hashes, data) = blk.split_at_mut(HASH_HEADER_SIZE);

                        // Decrypt header using Cafe OS / NUSPacker convention (algebraically identical
                        // to zero IV for index < 256, matching acnh_builder/wup_pack.rs).
                        let mut hdr_dec = AesCbcDec::new((&title_key).into(), (&idx_iv).into());
                        decrypt_in_place(&mut hdr_dec, hashes);
                        hashes[1] ^= (rec.index & 0xFF) as u8;

                        let h0_pos = (b % 16) * 20;
                        let h1_pos = 0x140 + ((b / 16) % 16) * 20;
                        let h2_pos = 0x280 + ((b / 256) % 16) * 20;
                        let h3_pos = (b / 4096) * 20;

                        let data_iv: [u8; 16] = hashes[h0_pos..h0_pos + 16].try_into().unwrap();
                        let mut data_dec = AesCbcDec::new((&title_key).into(), (&data_iv).into());
                        decrypt_in_place(&mut data_dec, data);

                        ensure!(
                            Sha1::digest(&*data)[..] == hashes[h0_pos..h0_pos + 20],
                            "H0 hash mismatch in {:08x}.app block {b} on uncached read-back (possible SD/USB write error)",
                            rec.cid
                        );
                        ensure!(
                            Sha1::digest(&hashes[0x000..0x140])[..] == hashes[h1_pos..h1_pos + 20],
                            "H1 hash mismatch in {:08x}.app block {b} on uncached read-back (possible SD/USB write error)",
                            rec.cid
                        );
                        ensure!(
                            Sha1::digest(&hashes[0x140..0x280])[..] == hashes[h2_pos..h2_pos + 20],
                            "H2 hash mismatch in {:08x}.app block {b} on uncached read-back (possible SD/USB write error)",
                            rec.cid
                        );
                        ensure!(
                            Sha1::digest(&hashes[0x280..0x3C0])[..] == h3_bytes[h3_pos..h3_pos + 20],
                            "H3 hash mismatch in {:08x}.app block {b} on uncached read-back (possible SD/USB write error)",
                            rec.cid
                        );
                        Ok(())
                    })?;

                base_b += batch_n;
            }
        } else {
            let mut iv = [0u8; 16];
            iv[..2].copy_from_slice(&rec.index.to_be_bytes());
            let mut dec = AesCbcDec::new((&title_key).into(), (&iv).into());
            let mut sha1 = Sha1::new();
            let mut buf = vec![0u8; 64 * 1024];
            let mut remaining = rec.size;

            while remaining > 0 {
                check_cancel(cancel)?;
                let want = remaining.min(buf.len() as u64) as usize;
                let slice = &mut buf[..want];
                read_exact_retry(&mut app_file, slice).with_context(|| {
                    format!("Unexpected EOF reading {:08x}.app during uncached read-back", rec.cid)
                })?;
                decrypt_in_place(&mut dec, slice);
                sha1.update(&*slice);
                remaining -= want as u64;
            }

            ensure!(
                sha1.finalize()[..] == rec.sha1,
                "Unhashed content {:08x}.app SHA-1 mismatch against TMD on uncached read-back (possible SD/USB write error)",
                rec.cid
            );
        }

        let mut extra = [0u8; 1];
        ensure!(
            read_retry_interrupted(&mut app_file, &mut extra)
                .with_context(|| format!("Failed checking EOF on {:08x}.app", rec.cid))?
                == 0,
            "Unexpected trailing bytes in {:08x}.app on uncached read-back",
            rec.cid
        );
    }

    Ok(verified_fst_files)
}

/// Stream-write a Decrypted title directory (`code/`, `content/`, `meta/`) atomically,
/// syncing every file and performing uncached SHA-256 read-back verification before commit.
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

    // Validate all paths, FAT32 segments, 4 GiB limits, and case-insensitive sibling collisions upfront
    let mut validated: Vec<(String, EntryPayload, u64)> = Vec::with_capacity(entries.len());
    let mut case_checker = CaseCollisionChecker::new();
    let mut total_bytes: u64 = 0;
    for entry in entries {
        let norm = normalize_wup_path(&entry.path)?;
        for seg in norm.split('/') {
            validate_fat32_segment(seg)?;
        }
        let expected_size = entry.payload.size();
        ensure!(
            expected_size <= u32::MAX as u64,
            "File '{}' ({expected_size} bytes) exceeds FAT32 4 GiB file size limit",
            norm
        );
        case_checker.insert(&norm)?;
        total_bytes = total_bytes.saturating_add(expected_size);
        validated.push((norm, entry.payload, expected_size));
    }

    let stage = StagingDirGuard::create_for(output_dir, cancel)?;
    let stage_dir = stage.path().to_path_buf();

    let mut done_bytes = 0u64;
    let mut last_reported = 0u64;
    let mut files_written = 0usize;
    let mut last_label = String::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut written_manifest: Vec<(PathBuf, String, u64, [u8; 32])> =
        Vec::with_capacity(validated.len());

    for (norm, payload, expected_size) in validated {
        check_cancel(cancel)?;
        // Push path segments individually so Windows verbatim `\\?\` paths always get native `\`
        let mut out_path = stage_dir.clone();
        for seg in norm.split('/') {
            out_path.push(seg);
        }
        if let Some(parent) = out_path.parent() {
            retry_transient_io(Some(cancel), || fs::create_dir_all(parent))
                .with_context(|| format!("Failed to create directory {}", parent.display()))?;
        }
        let mut reader = payload.open_reader()?;
        let out_file = retry_transient_io(Some(cancel), || File::create(&out_path))
            .with_context(|| format!("Failed to create {}", out_path.display()))?;
        let mut writer = BufWriter::with_capacity(256 * 1024, out_file);
        let mut hasher = Sha256::new();
        let mut file_written: u64 = 0;
        loop {
            check_cancel(cancel)?;
            let n = read_retry_interrupted(&mut *reader, &mut buf)?;
            if n == 0 {
                break;
            }
            file_written = file_written
                .checked_add(n as u64)
                .context("Decrypted file size overflow")?;
            ensure!(
                file_written <= expected_size,
                "Source stream '{}' yielded more bytes than declared ({} > {})",
                norm,
                file_written,
                expected_size
            );
            hasher.update(&buf[..n]);
            writer.write_all(&buf[..n])?;
            done_bytes = done_bytes.saturating_add(n as u64);
            if done_bytes.saturating_sub(last_reported) >= PROGRESS_STEP_BYTES {
                last_reported = done_bytes;
                on_progress(done_bytes.min(total_bytes), total_bytes, &norm);
            }
        }
        ensure!(
            file_written == expected_size,
            "Unexpected EOF writing '{}' (wrote {file_written}/{expected_size} bytes)",
            norm
        );
        writer.flush()?;
        let inner = writer
            .into_inner()
            .map_err(|e| anyhow!("Failed to flush '{}': {}", norm, e.error()))?;
        inner
            .sync_all()
            .with_context(|| format!("Failed to sync '{}'", norm))?;
        drop(inner);
        let expected_sha: [u8; 32] = hasher.finalize().into();
        written_manifest.push((out_path, norm.clone(), expected_size, expected_sha));
        files_written += 1;
        last_label = norm;
    }

    check_cancel(cancel)?;
    crate::drives::sync_parent_dir(&stage_dir);
    crate::drives::scrub_macos_junk_on_path(&stage_dir);

    // Uncached read-back verification of every written file before atomic commit
    for (out_path, norm, expected_size, expected_sha) in &written_manifest {
        check_cancel(cancel)?;
        let mut verify_file = retry_transient_io(Some(cancel), || {
            crate::drives::open_file_uncached_readonly(out_path)
        })
        .with_context(|| format!("Failed reopening '{norm}' uncached for verification"))?;
        let mut verify_hasher = Sha256::new();
        let mut read_total: u64 = 0;
        loop {
            check_cancel(cancel)?;
            let n = read_retry_interrupted(&mut verify_file, &mut buf)
                .with_context(|| format!("Failed reading back '{norm}' uncached"))?;
            if n == 0 {
                break;
            }
            verify_hasher.update(&buf[..n]);
            read_total = read_total.saturating_add(n as u64);
        }
        let actual_sha: [u8; 32] = verify_hasher.finalize().into();
        ensure!(
            read_total == *expected_size && actual_sha == *expected_sha,
            "Uncached read-back SHA-256 verification failed for '{norm}' (read {read_total}/{expected_size} bytes; possible SD/USB write error)"
        );
    }

    check_cancel(cancel)?;
    promote_staging_dir(stage, output_dir, cancel)?;
    crate::drives::sync_parent_dir(output_dir);
    crate::drives::scrub_macos_junk_on_path(output_dir);
    on_progress(
        done_bytes,
        total_bytes,
        if last_label.is_empty() {
            "complete"
        } else {
            &last_label
        },
    );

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
        for bad in [
            "CON",
            "NUL.txt",
            "CON .txt",
            "LPT9   .app",
            "COM1",
            "bad.",
            "bad ",
            "foo:bar",
            "a?b",
        ] {
            assert!(
                validate_fat32_segment(bad).is_err(),
                "expected FAT32 validator to reject {bad}"
            );
        }
        assert!(validate_fat32_segment(&"a".repeat(256)).is_err());
        assert!(validate_fat32_segment(&"😀".repeat(128)).is_err()); // 256 UTF-16 code units
        assert!(validate_fat32_segment(&"a".repeat(255)).is_ok());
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

    #[test]
    fn key_redaction_sentinel_rejection_and_strict_xml_parsing() -> Result<()> {
        // Strict XML parsing: strips comments & enforces tag boundary
        let tricky_xml = br#"<?xml version="1.0" encoding="utf-8"?>
<app>
  <!-- <title_id type="hexBinary" length="8">DEADBEEFDEADBEEF</title_id> -->
  <title_id_extra type="hexBinary" length="8">0000000000000001</title_id_extra>
  <title_id type="hexBinary" length="8">0005000E1337F00D</title_id>
  <title_version_backup>FFFF</title_version_backup>
  <title_version type="hexBinary" length="2">0010</title_version>
  <group_id type="hexBinary" length="4">00001337</group_id>
  <app_type type="hexBinary" length="4">80000000</app_type>
</app>"#;
        let meta = WupTitleMetadata::from_app_xml(tricky_xml)?;
        assert_eq!(meta.title_id, 0x0005000E1337F00D);
        assert_eq!(meta.title_version, 0x0010);
        assert_eq!(meta.group_id, 0x1337);

        // Manual Debug must redact both content_key and wiiu_common_key
        let mut opts = WupPackOptions::new(meta.clone());
        opts.content_key = [0xAB; 16];
        opts.wiiu_common_key = Some([0xCD; 16]);
        let dbg = format!("{opts:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("171")); // 0xAB
        assert!(!dbg.contains("205")); // 0xCD

        // Sentinel wiiu_common_key (all-zero / all-0xFF) must be rejected by pack_wup_dir
        let tmp = tempfile::tempdir()?;
        let cancel = AtomicBool::new(false);
        for sentinel in [[0u8; 16], [0xFFu8; 16]] {
            let mut bad_opts = WupPackOptions::new(meta.clone());
            bad_opts.wiiu_common_key = Some(sentinel);
            let err = pack_wup_dir(
                Vec::new(),
                &bad_opts,
                &tmp.path().join("SentinelOut"),
                &cancel,
                &|_, _, _| {},
            )
            .expect_err("sentinel common key must be rejected");
            assert!(err.to_string().to_ascii_lowercase().contains("sentinel"));
        }
        Ok(())
    }

    #[test]
    fn wup_cafe_os_invariants_preload_owner_id_lowercase_dir_flags_and_fst_gt_64k() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("CafeInvariants");
        let cancel = AtomicBool::new(false);

        // Update title ID (0005000E...) -> owner_id must mask off 0x0000_000F_0000_0000!
        let app_xml = br#"<app>
  <os_version>000500101000400A</os_version>
  <title_id>0005000E12345678</title_id>
  <title_version>0001</title_version>
  <group_id>00001234</group_id>
  <app_type>80000000</app_type>
</app>"#;
        let meta = WupTitleMetadata::from_app_xml(app_xml)?;
        let opts = WupPackOptions::new(meta);

        // Create >= 11 contents so hex index `0000000a` exercises lowercase hex digits!
        // Include code/preload.txt (must be hashed!) and nested content/sub/code/x.bin + content/sub/meta/y.bin (must get 0x0400 dir flags!).
        let entries = vec![
            WupEntry {
                path: "code/app.xml".into(),
                payload: EntryPayload::from_bytes(app_xml.to_vec()),
            },
            WupEntry {
                path: "code/cos.xml".into(),
                payload: EntryPayload::from_bytes(b"<app/>".to_vec()),
            },
            WupEntry {
                path: "code/a.rpx".into(),
                payload: EntryPayload::from_bytes(b"\x7fELFAAAA".to_vec()),
            },
            WupEntry {
                path: "code/b.rpl".into(),
                payload: EntryPayload::from_bytes(b"\x7fELFBBBB".to_vec()),
            },
            WupEntry {
                path: "code/preload.txt".into(),
                payload: EntryPayload::from_bytes(b"a.rpx\n".to_vec()),
            },
            WupEntry {
                path: "meta/meta.xml".into(),
                payload: EntryPayload::from_bytes(b"<menu/>".to_vec()),
            },
            WupEntry {
                path: "meta/iconTex.tga".into(),
                payload: EntryPayload::from_bytes(vec![1; 64]),
            },
            WupEntry {
                path: "meta/bootMovie.h264".into(),
                payload: EntryPayload::from_bytes(vec![2; 64]),
            },
            WupEntry {
                path: "meta/bootLogoTex.tga".into(),
                payload: EntryPayload::from_bytes(vec![3; 64]),
            },
            WupEntry {
                path: "meta/Manual.bfma".into(),
                payload: EntryPayload::from_bytes(vec![4; 64]),
            },
            WupEntry {
                path: "meta/extra.jpg".into(),
                payload: EntryPayload::from_bytes(vec![5; 64]),
            },
            WupEntry {
                path: "content/sub/code/nested.bin".into(),
                payload: EntryPayload::from_bytes(vec![0x11; 128]),
            },
            WupEntry {
                path: "content/sub/meta/nested.bin".into(),
                payload: EntryPayload::from_bytes(vec![0x22; 128]),
            },
        ];

        // Track progress monotonicity
        let progress_hits = std::sync::Mutex::new(Vec::<(u64, u64)>::new());
        let stats = pack_wup_dir(entries, &opts, &wup_dir, &cancel, &|done, total, _| {
            progress_hits.lock().unwrap().push((done, total));
        })?;
        assert_eq!(stats.content_count, 13); // 0..=12 (00000000..0000000c)

        // Verify canonical lowercase filenames on disk:
        // 0000000a.app = code/b.rpl (unhashed), 0000000b = code/preload.txt (hashed!), 0000000c = content/** (hashed!)
        let dir_names: Vec<String> = fs::read_dir(&wup_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(dir_names.contains(&"0000000a.app".to_string()));
        assert!(!dir_names.contains(&"0000000a.h3".to_string())); // code/b.rpl is unhashed
        assert!(dir_names.contains(&"0000000b.app".to_string()));
        assert!(dir_names.contains(&"0000000b.h3".to_string())); // code/preload.txt IS hashed!
        assert!(dir_names.contains(&"0000000c.app".to_string()));
        assert!(dir_names.contains(&"0000000c.h3".to_string()));
        assert!(!dir_names.iter().any(|n| n.ends_with(".app") && n.chars().any(|c| c.is_ascii_uppercase())));

        // Verify TMD content[11] (code/preload.txt) has type 0x2003 (hashed)
        let tmd = fs::read(wup_dir.join("title.tmd"))?;
        let preload_ctype = u16::from_be_bytes([tmd[0x0B04 + 11 * 48 + 6], tmd[0x0B04 + 11 * 48 + 7]]);
        assert_eq!(preload_ctype, 0x2003, "code/preload.txt must be hashed (0x2003)");

        // Decrypt 00000000.app FST and verify:
        // 1) content[12] owner_id is masked (0x0005000012345678, NOT 0x0005000E12345678)
        // 2) nested dirs content/sub/code and content/sub/meta have flags == 0x0400!
        let mut fst_buf = fs::read(wup_dir.join("00000000.app"))?;
        let mut fst_dec = cbc::Decryptor::<aes::Aes128>::new(
            (&opts.content_key).into(),
            (&[0u8; 16]).into(),
        );
        use aes::cipher::BlockDecryptMut;
        for blk in fst_buf.as_chunks_mut::<16>().0 {
            fst_dec.decrypt_block_mut(blk.into());
        }
        assert_eq!(&fst_buf[..4], b"FST\0");
        let content_sec_12 = &fst_buf[32 + 12 * 32..32 + 13 * 32];
        let owner_id = u64::from_be_bytes(content_sec_12[8..16].try_into()?);
        assert_eq!(owner_id, 0x0005_0000_1234_5678);

        let base = 32 + 13 * 32;
        let node_count = u32::from_be_bytes(fst_buf[base + 8..base + 12].try_into()?) as usize;
        let strings = &fst_buf[base + node_count * 16..];
        let mut stack: Vec<(usize, String)> = vec![(node_count, String::new())];
        let mut seen_nested_code = false;
        let mut seen_nested_meta = false;
        for i in 1..node_count {
            while i >= stack.last().unwrap().0 {
                stack.pop();
            }
            let row = &fst_buf[base + i * 16..base + (i + 1) * 16];
            let name_off = (u32::from_be_bytes(row[0..4].try_into()?) & 0x00FF_FFFF) as usize;
            let end = strings[name_off..].iter().position(|&b| b == 0).unwrap();
            let name = std::str::from_utf8(&strings[name_off..name_off + end])?;
            let flags = u16::from_be_bytes([row[12], row[13]]);
            let full = if stack.last().unwrap().1.is_empty() {
                name.to_string()
            } else {
                format!("{}/{}", stack.last().unwrap().1, name)
            };
            if row[0] == 1 {
                let next_idx = u32::from_be_bytes(row[8..12].try_into()?) as usize;
                if full == "content/sub/code" {
                    assert_eq!(flags, 0x0400, "nested content/sub/code dir must have 0x0400 flags");
                    seen_nested_code = true;
                }
                if full == "content/sub/meta" {
                    assert_eq!(flags, 0x0400, "nested content/sub/meta dir must have 0x0400 flags");
                    seen_nested_meta = true;
                }
                stack.push((next_idx, full));
            }
        }
        assert!(seen_nested_code && seen_nested_meta);

        // Verify FST > 64 KiB sets content[1].cluster_offset == padded_fst_len / 0x8000 (> 2)
        // AND hashed cluster_size matches acnh_builder exact formula at sectors == 64 (32 blocks)!
        let dummy_contents = vec![
            PlannedContent {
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
            },
            PlannedContent {
                id: 1,
                index: 1,
                hashed: true,
                hash_mode: 2,
                owner_id: 0,
                group_id: 0,
                entries: Vec::new(),
                logical_len: 32 * HASHED_DATA_SIZE as u64,
                encrypted_size: 32 * HASHED_BLOCK_SIZE as u64, // 64 sectors!
                sha1: [0u8; 20],
            },
        ];
        let mut big_root = FstNode::new_dir(0, 0);
        // 1,600 files with ~45-byte names -> ~96 KiB raw FST (> 64 KiB!)
        for i in 0..1600usize {
            let fname = format!("long_asset_filename_for_fst_sizing_{i:06}.dat");
            big_root.insert_file(&["content", &fname], 0, 16, 0x0400, 1)?;
        }
        let big_fst = build_fst_bytes(&dummy_contents, &big_root)?;
        assert!(big_fst.len() > 65_536, "expected FST > 64 KiB, got {}", big_fst.len());
        let expected_c1_off = (big_fst.len() as u64 / UNHASHED_ALIGN) as u32;
        assert!(expected_c1_off >= 3);
        let c1_off = u32::from_be_bytes(big_fst[32 + 32..32 + 36].try_into()?);
        let c1_size = u32::from_be_bytes(big_fst[32 + 36..32 + 40].try_into()?);
        assert_eq!(c1_off, expected_c1_off);
        // At 64 sectors (32 hashed blocks): 64 - ((64 / 64) + 1) * 2 = 64 - 4 = 60
        assert_eq!(c1_size, 60);

        // Verify content_count > 256 is rejected
        let too_many_contents: Vec<PlannedContent> = (0..257)
            .map(|i| PlannedContent {
                id: i as u32,
                index: i as u16,
                hashed: false,
                hash_mode: 1,
                owner_id: 0,
                group_id: 0,
                entries: Vec::new(),
                logical_len: 0,
                encrypted_size: UNHASHED_ALIGN,
                sha1: [0u8; 20],
            })
            .collect();
        assert!(build_fst_bytes(&too_many_contents, &FstNode::new_dir(0, 0)).is_err());

        // Verify MAX_FST_DEPTH = 64 rejects 64 nested dirs
        let deep_path = format!(
            "content/{}/leaf.bin",
            (0..63).map(|i| format!("d{i}")).collect::<Vec<_>>().join("/")
        );
        assert!(normalize_wup_path(&deep_path).is_err());
        Ok(())
    }

    #[test]
    fn write_decrypted_title_unpack_collisions_truncated_and_cancel() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let out_dir = tmp.path().join("DecryptedGame");
        let cancel = AtomicBool::new(false);

        // 1. Key-free unpacked output + smooth progress + EINTR retry
        struct EintrRead {
            data: Vec<u8>,
            pos: usize,
            interrupt: bool,
        }
        impl Read for EintrRead {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.pos >= self.data.len() {
                    return Ok(0);
                }
                if self.interrupt {
                    self.interrupt = false;
                    return Err(std::io::Error::new(ErrorKind::Interrupted, "EINTR"));
                }
                self.interrupt = true;
                let n = buf.len().min(self.data.len() - self.pos).min(4);
                buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
                self.pos += n;
                Ok(n)
            }
        }
        let stream_payload = b"streamed-via-eintr-decrypted-title".to_vec();
        let stream_clone = stream_payload.clone();

        let progress_calls = std::sync::atomic::AtomicUsize::new(0);
        let stats = write_decrypted_title(
            vec![
                WupEntry {
                    path: "code/app.xml".into(),
                    payload: EntryPayload::from_bytes(b"<app/>".to_vec()),
                },
                WupEntry {
                    path: "meta/meta.xml".into(),
                    payload: EntryPayload::from_bytes(b"<menu/>".to_vec()),
                },
                WupEntry {
                    path: "content/sub/data.bin".into(),
                    payload: EntryPayload::Stream {
                        size: stream_payload.len() as u64,
                        opener: Box::new(move || {
                            Ok(Box::new(EintrRead {
                                data: stream_clone.clone(),
                                pos: 0,
                                interrupt: true,
                            }))
                        }),
                    },
                },
            ],
            &out_dir,
            &cancel,
            &|_, _, _| {
                progress_calls.fetch_add(1, Ordering::Relaxed);
            },
        )?;
        assert_eq!(stats.files_written, 3);
        assert_eq!(stats.content_count, 0);
        assert!(!stats.used_real_common_key);
        assert!(progress_calls.load(Ordering::Relaxed) >= 1);
        assert_eq!(fs::read(out_dir.join("code").join("app.xml"))?, b"<app/>");
        assert_eq!(
            fs::read(out_dir.join("content").join("sub").join("data.bin"))?,
            stream_payload
        );

        // 2. Case-collision rejection (file vs file, dir vs dir, file vs dir)
        for colliding in [
            vec!["content/Readme.txt", "content/readme.txt"],
            vec!["content/Sub/a.txt", "content/sub/b.txt"],
            vec!["content/foo", "content/FOO/bar.txt"],
        ] {
            let entries: Vec<WupEntry> = colliding
                .iter()
                .map(|p| WupEntry {
                    path: (*p).to_string(),
                    payload: EntryPayload::from_bytes(b"x".to_vec()),
                })
                .collect();
            assert!(
                write_decrypted_title(entries, &tmp.path().join("CollideOut"), &cancel, &|_, _, _| {})
                    .is_err(),
                "expected case-collision rejection for {:?}",
                colliding
            );
        }

        // 3. Truncated reader failure leaves existing out_dir completely untouched & zero leftovers
        let trunc_err = write_decrypted_title(
            vec![WupEntry {
                path: "content/trunc.bin".into(),
                payload: EntryPayload::Stream {
                    size: 100,
                    opener: Box::new(|| Ok(Box::new(std::io::Cursor::new(b"only-10-by".to_vec())))),
                },
            }],
            &out_dir,
            &cancel,
            &|_, _, _| {},
        )
        .expect_err("truncated stream must fail write_decrypted_title");
        assert!(trunc_err.to_string().contains("EOF"));
        // Existing out_dir still has original files!
        assert_eq!(
            fs::read(out_dir.join("content").join("sub").join("data.bin"))?,
            stream_payload
        );

        // 4. Atomic cancel leaves existing out_dir untouched & zero staging leftovers
        let cancel_true = AtomicBool::new(true);
        let cancel_err = write_decrypted_title(
            vec![WupEntry {
                path: "content/new.bin".into(),
                payload: EntryPayload::from_bytes(b"nope".to_vec()),
            }],
            &out_dir,
            &cancel_true,
            &|_, _, _| {},
        )
        .expect_err("cancelled write_decrypted_title must fail");
        assert!(cancel_err.to_string().to_ascii_lowercase().contains("cancel"));
        assert_eq!(
            fs::read(out_dir.join("content").join("sub").join("data.bin"))?,
            stream_payload
        );

        // 5. FAT32 4 GiB limit rejected upfront
        let big_err = write_decrypted_title(
            vec![WupEntry {
                path: "content/huge.bin".into(),
                payload: EntryPayload::Stream {
                    size: (u32::MAX as u64) + 1,
                    opener: Box::new(|| bail!("should not open > 4 GiB stream")),
                },
            }],
            &out_dir,
            &cancel,
            &|_, _, _| {},
        );
        assert!(big_err.is_err());

        // 6. Replacing read-only existing tree & dangling symlink cleanly with zero leftovers
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let ro_file = out_dir.join("code").join("app.xml");
            fs::set_permissions(&ro_file, fs::Permissions::from_mode(0o444))?;
            fs::set_permissions(out_dir.join("code"), fs::Permissions::from_mode(0o555))?;
            write_decrypted_title(
                vec![WupEntry {
                    path: "code/app.xml".into(),
                    payload: EntryPayload::from_bytes(b"<app>replaced</app>".to_vec()),
                }],
                &out_dir,
                &cancel,
                &|_, _, _| {},
            )?;
            assert_eq!(
                fs::read(out_dir.join("code").join("app.xml"))?,
                b"<app>replaced</app>"
            );

            let dangling_dir = tmp.path().join("DanglingDir");
            std::os::unix::fs::symlink(tmp.path().join("nonexistent-dir"), &dangling_dir)?;
            write_decrypted_title(
                vec![WupEntry {
                    path: "content/ok.txt".into(),
                    payload: EntryPayload::from_bytes(b"ok".to_vec()),
                }],
                &dangling_dir,
                &cancel,
                &|_, _, _| {},
            )?;
            assert!(fs::symlink_metadata(&dangling_dir)?.file_type().is_dir());
            assert_eq!(fs::read(dangling_dir.join("content").join("ok.txt"))?, b"ok");
            fs::remove_dir_all(&dangling_dir)?;
        }

        // Zero leftover temp/backup directories in tmp!
        let remaining: Vec<String> = fs::read_dir(tmp.path())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(remaining, vec!["DecryptedGame".to_string()]);
        Ok(())
    }

    #[test]
    fn pack_wup_dir_reports_true_1x_bytes_per_pass_and_monotonic_fraction() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("OneXProgressWUP");
        let cancel = AtomicBool::new(false);

        let app_xml = br#"<app>
  <os_version type="hexBinary" length="8">000500101000400A</os_version>
  <title_id type="hexBinary" length="8">00050000101D7500</title_id>
  <title_version type="hexBinary" length="2">0000</title_version>
  <group_id type="hexBinary" length="4">00001D75</group_id>
  <app_type type="hexBinary" length="4">80000000</app_type>
</app>"#;
        let meta = WupTitleMetadata::from_app_xml(app_xml)?;
        let opts = WupPackOptions::new(meta);

        // ~2.5 MiB hashed content + ~128 KiB unhashed code so multiple 1 MiB ticks fire in BOTH passes
        let content_blob = vec![0x5Au8; 2_600_000];
        let rpx_blob = vec![0xA5u8; 131_072];
        let entries = vec![
            WupEntry {
                path: "code/app.xml".into(),
                payload: EntryPayload::from_bytes(app_xml.to_vec()),
            },
            WupEntry {
                path: "code/game.rpx".into(),
                payload: EntryPayload::from_bytes(rpx_blob),
            },
            WupEntry {
                path: "meta/meta.xml".into(),
                payload: EntryPayload::from_bytes(b"<menu/>".to_vec()),
            },
            WupEntry {
                path: "content/big.bin".into(),
                payload: EntryPayload::from_bytes(content_blob.clone()),
            },
        ];

        let events = std::sync::Mutex::new(Vec::<(WupPackPhase, u64, u64, f64, String)>::new());
        let stats = pack_wup_dir_with_progress(entries, &opts, &wup_dir, &cancel, &|p| {
            events.lock().unwrap().push((
                p.phase,
                p.pass_bytes_done,
                p.pass_bytes_total,
                p.overall_fraction,
                p.current_file.to_string(),
            ));
        })?;

        let log = events.lock().unwrap();
        let hashing: Vec<_> = log
            .iter()
            .filter(|e| e.0 == WupPackPhase::Hashing)
            .collect();
        let writing: Vec<_> = log
            .iter()
            .filter(|e| e.0 == WupPackPhase::Writing)
            .collect();
        assert!(
            hashing.len() >= 3,
            "expected multiple Hashing progress ticks, got {}",
            hashing.len()
        );
        assert!(
            writing.len() >= 3,
            "expected multiple Writing progress ticks, got {}",
            writing.len()
        );

        // Exact 1× encrypted hashed total: meta/meta.xml (1 block = 64 KiB) + content/big.bin
        let big_blocks = (content_blob.len() as u64).div_ceil(HASHED_DATA_SIZE as u64);
        let expected_hashed_1x = (1 + big_blocks) * HASHED_BLOCK_SIZE as u64;
        // Unhashed: code/app.xml (32 KiB) + code/game.rpx (128 KiB)
        let expected_unhashed_1x = UNHASHED_ALIGN + 131_072;
        let expected_output_1x = expected_hashed_1x + expected_unhashed_1x;

        // Pass 1 must NEVER report 2× bytes and must stay within 0.0..=0.5
        for &(_, done, total, frac, _) in hashing.iter().copied() {
            assert_eq!(total, expected_hashed_1x, "Pass 1 total must be exact 1× hashed bytes");
            assert!(done <= total);
            assert!((0.0..=0.5 + 1e-9).contains(&frac), "Pass 1 frac out of range: {frac}");
        }
        assert_eq!(hashing.first().unwrap().1, 0);
        assert_eq!(hashing.last().unwrap().1, expected_hashed_1x);
        assert!((hashing.last().unwrap().3 - 0.5).abs() < 1e-9);

        // Pass 2 must NEVER report 2× bytes and must stay within 0.5..=1.0
        for &(_, done, total, frac, _) in writing.iter().copied() {
            assert_eq!(total, expected_output_1x, "Pass 2 total must be exact 1× output bytes");
            assert!(done <= total);
            assert!((0.5 - 1e-9..=1.0 + 1e-9).contains(&frac), "Pass 2 frac out of range: {frac}");
        }
        assert_eq!(writing.first().unwrap().1, 0);
        assert_eq!(writing.last().unwrap().1, expected_output_1x);
        assert!((writing.last().unwrap().3 - 1.0).abs() < 1e-9);

        // Overall fraction across both passes must be strictly non-decreasing
        for w in log.windows(2) {
            assert!(
                w[1].3 + 1e-12 >= w[0].3,
                "overall_fraction regressed: {:?} -> {:?}",
                w[0],
                w[1]
            );
        }

        // Verify actual packed output decrypts cleanly and matches 1× written size
        assert!(stats.bytes_written >= expected_output_1x);
        assert!(stats.bytes_written < expected_output_1x + 512 * 1024);
        let vsrc = crate::byoa::inputs::open_virtual_source(
            &wup_dir,
            &crate::byoa::inputs::OpenOptions::default(),
        )?;
        assert_eq!(vsrc.read_file("content/big.bin")?, content_blob);
        Ok(())
    }

    #[test]
    fn fst_emits_files_before_subdirs_canonical_root_order_and_preserves_first_content_index() -> Result<()> {
        // 1. Direct FstNode serialization test:
        //    - Interleaved names (a_dir vs b_file.txt vs c_dir vs z_file.txt) inside nested dirs
        //    - Root directory order must be strictly ["code", "meta", "content"]
        //    - Multi-chunk directory content_index must preserve FIRST child's content_index (10, not 12)
        let mut root = FstNode::new_dir(0, 0);
        root.insert_file(&["content", "c_dir", "a_sub", "deep.bin"], 0, 16, 0x0400, 10)?;
        root.insert_file(&["content", "c_dir", "z_leaf.txt"], 1, 16, 0x0400, 11)?;
        root.insert_file(&["content", "a_dir", "x.bin"], 2, 16, 0x0400, 11)?;
        root.insert_file(&["content", "b_file.txt"], 3, 16, 0x0400, 12)?;
        root.insert_file(&["content", "z_file.txt"], 4, 16, 0x0400, 12)?;
        root.insert_file(&["meta", "meta.xml"], 0, 16, 0x0040, 3)?;
        root.insert_file(&["meta", "iconTex.tga"], 0, 16, 0x0040, 4)?;
        root.insert_file(&["code", "app.xml"], 0, 16, 0x0000, 1)?;
        root.insert_file(&["code", "game.rpx"], 0, 16, 0x0000, 5)?;

        let mut rows = Vec::new();
        let mut strings = vec![0u8];
        serialize_fst_nodes(&root, "", 0, &mut rows, &mut strings)?;

        let read_name = |row: &[u8; 16]| -> String {
            let off = (u32::from_be_bytes([0, row[1], row[2], row[3]])) as usize;
            let end = strings[off..].iter().position(|&b| b == 0).unwrap();
            std::str::from_utf8(&strings[off..off + end])
                .unwrap()
                .to_string()
        };

        // Walk serialized FST rows and verify:
        // (a) Top-level root dirs appear in exact canonical order: code, meta, content
        // (b) Inside EVERY directory, ALL files appear strictly before ALL subdirectories,
        //     and files/subdirs are each alphabetically sorted
        // (c) content_index on `code`, `meta`, `content`, and `content/c_dir` equals the FIRST child's index!
        let mut root_dirs: Vec<String> = Vec::new();
        let mut dir_children: HashMap<String, Vec<(bool, String)>> = HashMap::new();
        let mut dir_content_idx: HashMap<String, u16> = HashMap::new();

        let mut stack: Vec<(usize, String)> = vec![(rows.len(), String::new())];
        for (i, row) in rows.iter().enumerate().skip(1) {
            while i >= stack.last().unwrap().0 {
                stack.pop();
            }
            let parent_path = stack.last().unwrap().1.clone();
            let name = read_name(row);
            let is_dir = row[0] == 1;
            let ci = u16::from_be_bytes([row[14], row[15]]);
            dir_children
                .entry(parent_path.clone())
                .or_default()
                .push((is_dir, name.clone()));
            if is_dir {
                let full = if parent_path.is_empty() {
                    root_dirs.push(name.clone());
                    name.clone()
                } else {
                    format!("{parent_path}/{name}")
                };
                dir_content_idx.insert(full.clone(), ci);
                let next_idx = u32::from_be_bytes(row[8..12].try_into().unwrap()) as usize;
                stack.push((next_idx, full));
            }
        }

        assert_eq!(
            root_dirs,
            vec!["code".to_string(), "meta".to_string(), "content".to_string()],
            "Root FST directories must be emitted in canonical order: code, meta, content"
        );
        assert_eq!(dir_content_idx.get("code"), Some(&1));
        assert_eq!(dir_content_idx.get("meta"), Some(&3));
        assert_eq!(dir_content_idx.get("content"), Some(&10));
        assert_eq!(dir_content_idx.get("content/c_dir"), Some(&10));

        // Verify direct children of `content`: files [b_file.txt, z_file.txt] BEFORE dirs [a_dir, c_dir]
        assert_eq!(
            dir_children.get("content").unwrap(),
            &vec![
                (false, "b_file.txt".to_string()),
                (false, "z_file.txt".to_string()),
                (true, "a_dir".to_string()),
                (true, "c_dir".to_string()),
            ]
        );
        // Verify direct children of `content/c_dir`: file [z_leaf.txt] BEFORE dir [a_sub]
        assert_eq!(
            dir_children.get("content/c_dir").unwrap(),
            &vec![
                (false, "z_leaf.txt".to_string()),
                (true, "a_sub".to_string()),
            ]
        );

        // 2. End-to-end multi-chunk pack_wup_dir test with small max_app_bytes forcing 2 content chunks
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("MultiChunkWUP");
        let cancel = AtomicBool::new(false);
        let app_xml = br#"<app>
  <os_version>000500101000400A</os_version>
  <title_id>000500001337F00D</title_id>
  <title_version>0001</title_version>
  <group_id>00001337</group_id>
  <app_type>80000000</app_type>
</app>"#;
        let meta = WupTitleMetadata::from_app_xml(app_xml)?;
        let mut opts = WupPackOptions::new(meta);
        opts.max_app_bytes = 2 * HASHED_BLOCK_SIZE as u64; // Forces split after ~1 block (64.5 KiB)

        let entries = vec![
            WupEntry {
                path: "code/app.xml".into(),
                payload: EntryPayload::from_bytes(app_xml.to_vec()),
            },
            WupEntry {
                path: "code/game.rpx".into(),
                payload: EntryPayload::from_bytes(b"\x7fELF1234".to_vec()),
            },
            WupEntry {
                path: "meta/meta.xml".into(),
                payload: EntryPayload::from_bytes(b"<menu/>".to_vec()),
            },
            WupEntry {
                path: "content/shared/a_chunk1.bin".into(),
                payload: EntryPayload::from_bytes(vec![0x11; 50_000]),
            },
            WupEntry {
                path: "content/shared/z_chunk2.bin".into(),
                payload: EntryPayload::from_bytes(vec![0x22; 50_000]),
            },
            WupEntry {
                path: "content/shared/a_nested/inner.bin".into(),
                payload: EntryPayload::from_bytes(vec![0x33; 1_024]),
            },
        ];

        let stats = pack_wup_dir(entries, &opts, &wup_dir, &cancel, &|_, _, _| {})?;
        // Contents: 0=FST, 1=app.xml, 2=meta.xml, 3=game.rpx, 4=content chunk 1, 5=content chunk 2
        assert_eq!(stats.content_count, 6);

        let mut fst_buf = fs::read(wup_dir.join("00000000.app"))?;
        let mut fst_dec = AesCbcDec::new((&opts.content_key).into(), (&[0u8; 16]).into());
        decrypt_in_place(&mut fst_dec, &mut fst_buf);
        let base = 32 + stats.content_count * 32;
        let node_count = u32::from_be_bytes(fst_buf[base + 8..base + 12].try_into()?) as usize;
        let str_tbl = &fst_buf[base + node_count * 16..];
        let mut pstack: Vec<(usize, String)> = vec![(node_count, String::new())];
        let mut top_dirs = Vec::new();
        let mut seen_dir_ci = HashMap::new();
        let mut shared_entries = Vec::new();
        for i in 1..node_count {
            while i >= pstack.last().unwrap().0 {
                pstack.pop();
            }
            let row = &fst_buf[base + i * 16..base + (i + 1) * 16];
            let name_off = (u32::from_be_bytes(row[0..4].try_into()?) & 0x00FF_FFFF) as usize;
            let end = str_tbl[name_off..].iter().position(|&b| b == 0).unwrap();
            let name = std::str::from_utf8(&str_tbl[name_off..name_off + end])?;
            let is_dir = row[0] == 1;
            let parent = pstack.last().unwrap().1.clone();
            if parent == "content/shared" {
                shared_entries.push((is_dir, name.to_string()));
            }
            if is_dir {
                let ci = u16::from_be_bytes([row[14], row[15]]);
                let full = if parent.is_empty() {
                    top_dirs.push(name.to_string());
                    name.to_string()
                } else {
                    format!("{parent}/{name}")
                };
                seen_dir_ci.insert(full.clone(), ci);
                let next_idx = u32::from_be_bytes(row[8..12].try_into()?) as usize;
                pstack.push((next_idx, full));
            }
        }
        assert_eq!(top_dirs, vec!["code", "meta", "content"]);
        // Both `content` and `content/shared` must preserve chunk 1's content_index (4), NOT chunk 2 (5)!
        assert_eq!(seen_dir_ci.get("content"), Some(&4));
        assert_eq!(seen_dir_ci.get("content/shared"), Some(&4));
        // Inside `content/shared`, files MUST appear strictly before `a_nested` dir!
        assert_eq!(
            shared_entries,
            vec![
                (false, "a_chunk1.bin".to_string()),
                (false, "z_chunk2.bin".to_string()),
                (true, "a_nested".to_string()),
            ]
        );
        Ok(())
    }

    #[test]
    fn verify_packed_wup_on_disk_passes_valid_and_catches_single_byte_flips() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("VerifyWUP");
        let cancel = AtomicBool::new(false);

        let app_xml = br#"<app>
  <os_version>000500101000400A</os_version>
  <title_id>000500001337C0DE</title_id>
  <title_version>0010</title_version>
  <group_id>00001337</group_id>
  <app_type>80000000</app_type>
</app>"#;
        let meta = WupTitleMetadata::from_app_xml(app_xml)?;
        let synthetic_common_key: [u8; 16] = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF,
            0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        ];
        let mut opts = WupPackOptions::new(meta);
        opts.wiiu_common_key = Some(synthetic_common_key);

        let entries = vec![
            WupEntry {
                path: "code/app.xml".into(),
                payload: EntryPayload::from_bytes(app_xml.to_vec()),
            },
            WupEntry {
                path: "code/cos.xml".into(),
                payload: EntryPayload::from_bytes(b"<app/>".to_vec()),
            },
            WupEntry {
                path: "code/game.rpx".into(),
                payload: EntryPayload::from_bytes(vec![0x7F, b'E', b'L', b'F', 1, 2, 3, 4]),
            },
            WupEntry {
                path: "meta/meta.xml".into(),
                payload: EntryPayload::from_bytes(b"<menu/>".to_vec()),
            },
            WupEntry {
                path: "content/big.bin".into(),
                payload: EntryPayload::from_bytes((0..200_000usize).map(|i| (i * 37) as u8).collect()),
            },
        ];

        let stats = pack_wup_dir(entries, &opts, &wup_dir, &cancel, &|_, _, _| {})?;
        assert!(stats.used_real_common_key);

        // 1. Valid WUP passes uncached cryptographic read-back verification
        let verified = verify_packed_wup_on_disk(&wup_dir, Some(&synthetic_common_key), &cancel)?;
        assert_eq!(verified, 5);

        // 2. Wrong Common Key fails verification
        let mut wrong_key = synthetic_common_key;
        wrong_key[0] ^= 0x01;
        assert!(verify_packed_wup_on_disk(&wup_dir, Some(&wrong_key), &cancel).is_err());

        // Find hashed content .app and .h3 (the last content holds content/big.bin)
        let hashed_cid = (stats.content_count - 1) as u32;
        let hashed_app = wup_dir.join(format!("{hashed_cid:08x}.app"));
        let hashed_h3 = wup_dir.join(format!("{hashed_cid:08x}.h3"));
        let unhashed_app = wup_dir.join("00000001.app"); // code/app.xml
        let fst_app = wup_dir.join("00000000.app");

        // 3. Flipping a single byte in hashed `.app` MUST fail verification
        let orig_hashed_app = fs::read(&hashed_app)?;
        let mut bad_hashed_app = orig_hashed_app.clone();
        bad_hashed_app[0x1234] ^= 0x01;
        fs::write(&hashed_app, &bad_hashed_app)?;
        assert!(
            verify_packed_wup_on_disk(&wup_dir, Some(&synthetic_common_key), &cancel).is_err(),
            "single-byte flip in hashed .app must fail verify_packed_wup_on_disk"
        );
        fs::write(&hashed_app, &orig_hashed_app)?;

        // 4. Flipping a single byte in `.h3` MUST fail verification
        let orig_h3 = fs::read(&hashed_h3)?;
        let mut bad_h3 = orig_h3.clone();
        bad_h3[0] ^= 0x80;
        fs::write(&hashed_h3, &bad_h3)?;
        assert!(
            verify_packed_wup_on_disk(&wup_dir, Some(&synthetic_common_key), &cancel).is_err(),
            "single-byte flip in .h3 must fail verify_packed_wup_on_disk"
        );
        fs::write(&hashed_h3, &orig_h3)?;

        // 5. Flipping a single byte in unhashed `.app` MUST fail verification
        let orig_unhashed = fs::read(&unhashed_app)?;
        let mut bad_unhashed = orig_unhashed.clone();
        bad_unhashed[17] ^= 0x01;
        fs::write(&unhashed_app, &bad_unhashed)?;
        assert!(
            verify_packed_wup_on_disk(&wup_dir, Some(&synthetic_common_key), &cancel).is_err(),
            "single-byte flip in unhashed .app must fail verify_packed_wup_on_disk"
        );
        fs::write(&unhashed_app, &orig_unhashed)?;

        // 6. Flipping a single byte in FST `00000000.app` MUST fail verification
        let orig_fst = fs::read(&fst_app)?;
        let mut bad_fst = orig_fst.clone();
        bad_fst[32] ^= 0x01;
        fs::write(&fst_app, &bad_fst)?;
        assert!(
            verify_packed_wup_on_disk(&wup_dir, Some(&synthetic_common_key), &cancel).is_err(),
            "single-byte flip in 00000000.app must fail verify_packed_wup_on_disk"
        );
        fs::write(&fst_app, &orig_fst)?;

        // Restored WUP passes again
        assert_eq!(
            verify_packed_wup_on_disk(&wup_dir, Some(&synthetic_common_key), &cancel)?,
            5
        );
        Ok(())
    }
}
