//! Pure-Rust console-compliant Nintendo Wii U WUP packer, cryptographic verifier,
//! and verified SD/USB directory copier.
//!
//! Byte-level compatible with real Wii U hardware (Cafe OS / WUP Installer GX2 / NUSspli),
//! `NUSPacker`, `pack_console.py`, and `crate::decrypt::prepare`.
//!
//! Security & console-compliance invariants:
//! - Never logs, formats, or includes Wii U Common Key or decrypted title key bytes in errors.
//! - Zero multi-GB temporary `.dec` files: streams unhashed (`0x2001`) contents in one pass
//!   (32 KiB RAM) and hashed (`0x2003`) contents in two streaming passes (64 KiB + H0-H3 RAM).
//! - Enforces Wii U Error 157-9999 guards (`staged_files <= 256`, `00000000.app <= 32768`,
//!   `content_count <= 256`, every `.app` strictly `< 4 GiB`).

use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Public NUSPacker default homebrew encryption key (`Settings.defaultEncryptionKey`).
pub const CONTENT_KEY: [u8; 16] = [
    0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37,
    0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37,
];

const MAX_STAGED_FILES: usize = 256;
const MAX_FST_APP_BYTES: usize = 32_768;
const MAX_CONTENT_COUNT: usize = 256;
const MAX_FST_DEPTH: usize = 64;
const MAX_CONTENT_LENGTH: u64 = 3_140_694_835;

const FILE_ALIGN: u64 = 0x20;
const CONTENT_SECTOR: u64 = 0x8000;
const HASH_HEADER_SIZE: usize = 0x400;
const HASH_DATA_SIZE: usize = 0xFC00;
const HASH_BLOCK_SIZE: usize = 0x10000;

const TYPE_UNHASHED: u16 = 0x2001;
const TYPE_HASHED: u16 = 0x2003;

const GROUP_ID_CODE: u16 = 0x0000;
const GROUP_ID_META: u16 = 0x0400;

const FST_FLAGS_CODE: u16 = 0x0000;
const FST_FLAGS_META: u16 = 0x0040;
const FST_FLAGS_CONTENT: u16 = 0x0400;

const OTP_FILE_SIZE: u64 = 1024;
const OTP_COMMON_KEY_OFFSET: usize = 0xE0;
const OTP_COMMON_KEY_END: usize = 0xF0;

const TICKET_SIZE: usize = 0x350;
const CERT_SIZE: usize = 0xA00;
const TMD_HEADER_AND_INFO_SIZE: usize = 0xB04;
const TMD_RECORD_SIZE: usize = 0x30;

const EXPECTED_CERT_SHA256: &str =
    "d176a9e00adba51b8f911b9f2012c9d7f1ff9dbac30e11bcf64c1c07b6de933a";

const COPY_BUF_SIZE: usize = 4 * 1024 * 1024;
const PROGRESS_STEP_BYTES: u64 = 2 * 1024 * 1024;
const LIMIT_32BIT_PAK_BYTES: u64 = 2047 * 1024 * 1024;
const TRANSIENT_IO_MAX_ATTEMPTS: usize = 10;

const ACNH_REQUIRED_CODE_BINS: [&str; 13] = [
    "acnh.rpx",
    "acnh_rt.rpl",
    "acnh_hot_0.rpl",
    "acnh_main_0.rpl",
    "acnh_main_1.rpl",
    "acnh_main_2.rpl",
    "acnh_main_3.rpl",
    "acnh_main_4.rpl",
    "acnh_main_5.rpl",
    "acnh_main_6.rpl",
    "acnh_main_7.rpl",
    "acnh_main_8.rpl",
    "acnh_sdk_0.rpl",
];

const ACNH_REQUIRED_META_BINARIES: [&str; 6] = [
    "iconTex.tga",
    "bootTvTex.tga",
    "bootDrcTex.tga",
    "bootLogoTex.tga",
    "bootSound.btsnd",
    "bootMovie.h264",
];

const ACNH_REQUIRED_EXEFS_FILES: [&str; 3] = ["main", "sdk", "main.npdm"];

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

/// Retries transient filesystem errors (e.g. Windows Defender / Search Indexer sharing
/// violations and permission locks) up to 10 attempts with capped exponential backoff
/// (`25ms..=500ms`), respecting cancellation.
pub(crate) fn retry_transient_io<T, F>(
    cancel: Option<&AtomicBool>,
    mut op: F,
) -> std::io::Result<T>
where
    F: FnMut() -> std::io::Result<T>,
{
    for attempt in 0..TRANSIENT_IO_MAX_ATTEMPTS {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(std::io::Error::new(
                ErrorKind::Interrupted,
                "Operation cancelled (cancelled)",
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
                                "Operation cancelled (cancelled)",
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

type AesCbcEnc = cbc::Encryptor<aes::Aes128>;
type AesCbcDec = cbc::Decryptor<aes::Aes128>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WupPackResult {
    pub output_dir: PathBuf,
    pub title_id: String,
    pub content_count: usize,
    pub staged_files: usize,
    pub total_wup_bytes: u64,
    pub tmd_sha256: String,
}

fn reject_sentinel_common_key(key: [u8; 16]) -> Result<[u8; 16], String> {
    if key == [0u8; 16] || key == [0xFFu8; 16] {
        return Err(
            "Invalid Wii U Common Key: all-zero or all-0xFF sentinel key is not allowed"
                .to_string(),
        );
    }
    Ok(key)
}

/// Load the 16-byte Wii U Common Key from EITHER:
/// - a path to a 1024-byte console `otp.bin` file (extracts `bytes[0xE0..0xF0]`), OR
/// - a 32-hex-character key string (optional whitespace stripped).
///
/// Key bytes and raw secret input are NEVER echoed in any error message or log.
pub fn load_common_key(otp_or_hex: &str) -> Result<[u8; 16], String> {
    let mut trimmed = otp_or_hex.trim();
    // Strip a single matching pair of outer `"` or `'` quotes (e.g. Windows "Copy as path").
    if let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })
    {
        trimmed = inner.trim();
    }
    if trimmed.is_empty() {
        return Err("Wii U Common Key or otp.bin path is empty".to_string());
    }

    let path = Path::new(trimmed);
    if let Ok(meta) = fs::metadata(path) {
        if meta.is_file() {
            if meta.len() != OTP_FILE_SIZE {
                return Err(format!(
                    "Invalid otp.bin size ({} bytes, expected {} bytes)",
                    meta.len(),
                    OTP_FILE_SIZE
                ));
            }
            let bytes = retry_transient_io(None, || fs::read(path))
                .map_err(|e| format!("Failed to read otp.bin file: {e}"))?;
            if bytes.len() != OTP_FILE_SIZE as usize {
                return Err(format!(
                    "Invalid otp.bin size ({} bytes, expected {} bytes)",
                    bytes.len(),
                    OTP_FILE_SIZE
                ));
            }
            let mut key = [0u8; 16];
            key.copy_from_slice(&bytes[OTP_COMMON_KEY_OFFSET..OTP_COMMON_KEY_END]);
            return reject_sentinel_common_key(key);
        }
    }

    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() == 32 && compact.bytes().all(|b| b.is_ascii_hexdigit()) {
        let decoded = hex::decode(&compact)
            .map_err(|_| "Invalid hexadecimal Wii U Common Key".to_string())?;
        let mut key = [0u8; 16];
        if decoded.len() != 16 {
            return Err("Invalid hexadecimal Wii U Common Key length".to_string());
        }
        key.copy_from_slice(&decoded);
        return reject_sentinel_common_key(key);
    }

    Err(
        "Invalid Wii U Common Key: provide a path to a 1024-byte otp.bin file or a 32-character hexadecimal key"
            .to_string(),
    )
}

fn collect_otp_candidates_in_dirs(dirs_to_probe: &[PathBuf]) -> Vec<String> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut found: Vec<String> = Vec::new();
    for dir in dirs_to_probe {
        for name in ["otp.bin", "OTP.BIN"] {
            let cand = dir.join(name);
            let Ok(meta) = fs::metadata(&cand) else {
                continue;
            };
            if !meta.is_file() || meta.len() != OTP_FILE_SIZE {
                continue;
            }
            let cand_str = cand.to_string_lossy().into_owned();
            // Reject 1024-byte dummy all-zero or all-0xFF otp.bin sentinel files.
            if load_common_key(&cand_str).is_err() {
                continue;
            }
            let dedup_key = fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone());
            if seen.insert(dedup_key) {
                found.push(cand_str);
            }
        }
    }
    found
}

/// Discover existing 1024-byte `otp.bin` candidate paths across mounted drives and
/// common user directories without erroring if none exist.
pub fn discover_otp_candidates() -> Vec<String> {
    let mut dirs_to_probe: Vec<PathBuf> = Vec::new();

    for drive in crate::drives::list_drives() {
        let mount = PathBuf::from(&drive.mount_path);
        dirs_to_probe.push(mount.clone());
        dirs_to_probe.push(mount.join("wiiu"));
    }

    if let Some(dl) = dirs::download_dir() {
        dirs_to_probe.push(dl);
    }
    if let Some(home) = dirs::home_dir() {
        dirs_to_probe.push(home.join("Downloads"));
        dirs_to_probe.push(home.join(".parhelio"));
        dirs_to_probe.push(home.join("Desktop"));
    }
    if let Some(desktop) = dirs::desktop_dir() {
        dirs_to_probe.push(desktop);
    }

    collect_otp_candidates_in_dirs(&dirs_to_probe)
}

/// Pack a decrypted Wii U title directory (`code/`, `meta/`, `content/`) into a
/// console-compliant WUP install package using streaming encryption (zero multi-GB temp files).
pub fn pack_title_to_wup(
    title_dir: &Path,
    out_wup_dir: &Path,
    common_key: &[u8; 16],
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<WupPackResult, String> {
    check_cancel(cancel)?;

    if !title_dir.is_dir() {
        return Err(format!(
            "Title directory does not exist: {}",
            title_dir.display()
        ));
    }
    ensure_non_overlapping_dirs(title_dir, out_wup_dir, "Title", "WUP output")?;

    let (app_info, mut root, staged_files) = validate_and_collect_title(title_dir)?;
    let mut contents = assign_contents(&mut root, &app_info)?;

    if contents.len() > MAX_CONTENT_COUNT {
        return Err(format!(
            "WUP content count {} exceeds maximum {} (index < 256 invariant)",
            contents.len(),
            MAX_CONTENT_COUNT
        ));
    }

    assign_file_offsets_and_lists(&mut root, &mut contents)?;

    // Compute exact 1x streaming byte total across all contents 1..N-1 (never 2x!).
    let mut total_bytes: u64 = 0;
    for content in contents.iter().skip(1) {
        let raw_len = content.raw_stream_len();
        if content.hashed {
            let blocks = raw_len.div_ceil(HASH_DATA_SIZE as u64).max(1);
            total_bytes = total_bytes.saturating_add(blocks.saturating_mul(HASH_DATA_SIZE as u64));
        } else {
            let padded = align_up_u64(raw_len, CONTENT_SECTOR).max(CONTENT_SECTOR);
            total_bytes = total_bytes.saturating_add(padded);
        }
    }
    let total_bytes = total_bytes.max(1);

    prepare_clean_output_dir(out_wup_dir, Some(cancel))?;

    let mut written_paths: Vec<PathBuf> = Vec::new();
    let pack_res = (|| -> Result<WupPackResult, String> {
        // Pass 1 (0..50%): Compute SHA-1 H0..H3 hash trees and write `.h3` files for all
        // hashed contents so progress reports 1x real bytes (`0..total_bytes`).
        let mut pass1_done: u64 = 0;
        let mut pass1_last_reported: u64 = 0;
        let mut hashed_states: Vec<Option<HashedContentPass1>> =
            (0..contents.len()).map(|_| None).collect();

        for (cid, content) in contents.iter().enumerate().skip(1) {
            check_cancel(cancel)?;
            if content.hashed {
                let h3_name = format!("{cid:08x}.h3");
                let h3_path = out_wup_dir.join(&h3_name);
                written_paths.push(h3_path.clone());
                let state = pack_hashed_content_pass1(
                    content,
                    &h3_path,
                    cancel,
                    &mut pass1_done,
                    &mut pass1_last_reported,
                    total_bytes,
                    on_progress,
                )?;
                hashed_states[cid] = Some(state);
            } else {
                let padded =
                    align_up_u64(content.raw_stream_len(), CONTENT_SECTOR).max(CONTENT_SECTOR);
                pass1_done = pass1_done.saturating_add(padded);
            }
        }
        if pass1_last_reported < total_bytes {
            on_progress(total_bytes, total_bytes, "hash:done");
        }

        // Pass 2 (50..100%): Encrypt and write all `.app` contents 1..N-1 so their exact
        // encrypted sizes are known for FST section headers.
        let mut pass2_done: u64 = 0;
        let mut pass2_last_reported: u64 = 0;
        for (cid, content) in contents.iter_mut().enumerate().skip(1) {
            check_cancel(cancel)?;
            let app_name = format!("{cid:08x}.app");
            let app_path = out_wup_dir.join(&app_name);
            written_paths.push(app_path.clone());

            let (enc_size, tmd_hash) = if content.hashed {
                let state = hashed_states[cid].take().ok_or_else(|| {
                    format!("Internal error: missing Pass 1 hash state for {app_name}")
                })?;
                pack_hashed_content_pass2(
                    content,
                    &app_path,
                    state,
                    cancel,
                    &mut pass2_done,
                    &mut pass2_last_reported,
                    total_bytes,
                    on_progress,
                )?
            } else {
                pack_unhashed_content(
                    content,
                    &app_path,
                    cancel,
                    &mut pass2_done,
                    &mut pass2_last_reported,
                    total_bytes,
                    on_progress,
                )?
            };

            if enc_size == 0 || enc_size > u32::MAX as u64 {
                return Err(format!(
                    "Encrypted content {app_name} size ({enc_size} bytes) violates FAT32 / 32-bit WUP limit (< 4 GiB)"
                ));
            }
            content.enc_size = enc_size;
            content.tmd_hash = tmd_hash;
        }

        check_cancel(cancel)?;

        // Build and pack FST (00000000.app).
        let mut fst_plain = build_fst_bytes(&root, &contents)?;
        if fst_plain.len() > MAX_FST_APP_BYTES {
            return Err(format!(
                "Error 157-9999 guard: 00000000.app FST size {} exceeds {} bytes",
                fst_plain.len(),
                MAX_FST_APP_BYTES
            ));
        }

        let fst_sha1: [u8; 20] = Sha1::digest(&fst_plain).into();
        let fst_size = fst_plain.len() as u64;
        contents[0].enc_size = fst_size;
        contents[0].tmd_hash = fst_sha1;

        let mut fst_cipher = AesCbcEnc::new((&CONTENT_KEY).into(), (&[0u8; 16]).into());
        encrypt_cbc_in_place(&mut fst_cipher, &mut fst_plain);
        let fst_path = out_wup_dir.join("00000000.app");
        written_paths.push(fst_path.clone());
        write_all_synced(&fst_path, &fst_plain, Some(cancel))?;

        check_cancel(cancel)?;

        // Build and write title.tmd, title.tik, title.cert.
        let tmd_bytes = build_tmd_bytes(&app_info, &contents);
        let tmd_sha256 = hex::encode(Sha256::digest(&tmd_bytes));
        let tmd_path = out_wup_dir.join("title.tmd");
        written_paths.push(tmd_path.clone());
        write_all_synced(&tmd_path, &tmd_bytes, Some(cancel))?;

        let tik_bytes = build_ticket_bytes(app_info.title_id, common_key);
        let tik_path = out_wup_dir.join("title.tik");
        written_paths.push(tik_path.clone());
        write_all_synced(&tik_path, &tik_bytes, Some(cancel))?;

        let cert_bytes = build_title_cert();
        let cert_path = out_wup_dir.join("title.cert");
        written_paths.push(cert_path.clone());
        write_all_synced(&cert_path, &cert_bytes, Some(cancel))?;

        let mut total_wup_bytes: u64 = 0;
        for p in &written_paths {
            let meta = fs::metadata(p)
                .map_err(|e| format!("Failed to stat packed WUP output {}: {e}", p.display()))?;
            total_wup_bytes = total_wup_bytes.saturating_add(meta.len());
        }

        on_progress(total_bytes, total_bytes, "pack:title.tmd");

        Ok(WupPackResult {
            output_dir: out_wup_dir.to_path_buf(),
            title_id: format!("{:016X}", app_info.title_id),
            content_count: contents.len(),
            staged_files,
            total_wup_bytes,
            tmd_sha256,
        })
    })();

    if pack_res.is_err() {
        for p in &written_paths {
            clear_readonly_tree(p);
            let _ = retry_transient_io(None, || fs::remove_file(p));
        }
    }

    pack_res
}

/// Independently decrypt `title.tik` with `common_key`, verify `title.cert`, `title.tmd`
/// SHA-256 chains, every `.app`, every `H0-H3` hash block, the decrypted FST, and every
/// single file byte-for-byte against `expected_title_dir` in streaming 64 KiB RAM.
///
/// Returns the exact count of verified files on success.
pub fn verify_wup_dir(
    wup_dir: &Path,
    expected_title_dir: &Path,
    common_key: &[u8; 16],
    cancel: &AtomicBool,
) -> Result<usize, String> {
    check_cancel(cancel)?;

    let cert_bytes = read_bounded_file(&wup_dir.join("title.cert"), CERT_SIZE as u64, Some(cancel))?;
    if cert_bytes.len() != CERT_SIZE {
        return Err(format!(
            "Invalid title.cert size ({} bytes, expected {} bytes)",
            cert_bytes.len(),
            CERT_SIZE
        ));
    }
    let cert_sha = hex::encode(Sha256::digest(&cert_bytes));
    if cert_sha != EXPECTED_CERT_SHA256 {
        return Err(format!(
            "title.cert SHA-256 mismatch (got {cert_sha}, expected {EXPECTED_CERT_SHA256})"
        ));
    }

    let ticket_bytes =
        read_bounded_file(&wup_dir.join("title.tik"), TICKET_SIZE as u64, Some(cancel))?;
    if ticket_bytes.len() != TICKET_SIZE {
        return Err(format!(
            "Invalid title.tik size ({} bytes, expected {} bytes)",
            ticket_bytes.len(),
            TICKET_SIZE
        ));
    }
    if u32_be(&ticket_bytes, 0) != 0x0001_0004 {
        return Err("Invalid title.tik signature type".to_string());
    }

    let tmd_bytes = read_bounded_file(&wup_dir.join("title.tmd"), 4 * 1024 * 1024, Some(cancel))?;
    if tmd_bytes.len() < TMD_HEADER_AND_INFO_SIZE {
        return Err("Truncated title.tmd header".to_string());
    }
    if u32_be(&tmd_bytes, 0) != 0x0001_0004 || tmd_bytes[0x180] != 0x01 {
        return Err("Invalid title.tmd signature type or version".to_string());
    }

    let app_info = parse_app_xml(&expected_title_dir.join("code").join("app.xml"))?;
    let expected_tid_bytes = app_info.title_id.to_be_bytes();

    if ticket_bytes[0x1DC..0x1E4] != expected_tid_bytes
        || tmd_bytes[0x18C..0x194] != expected_tid_bytes
    {
        return Err("Title ID mismatch between title.tik, title.tmd, and code/app.xml".to_string());
    }

    let tmd_title_ver = u16::from_be_bytes([tmd_bytes[0x1DC], tmd_bytes[0x1DD]]);
    if tmd_title_ver != app_info.title_version {
        return Err(format!(
            "TMD title_version (0x{tmd_title_ver:04X}) does not match code/app.xml (0x{:04X})",
            app_info.title_version
        ));
    }

    // Independently decrypt title key from title.tik using caller-supplied common_key.
    let mut tik_iv = [0u8; 16];
    tik_iv[..8].copy_from_slice(&ticket_bytes[0x1DC..0x1E4]);
    let mut title_key = [0u8; 16];
    title_key.copy_from_slice(&ticket_bytes[0x1BF..0x1CF]);
    let mut tik_dec = AesCbcDec::new(common_key.into(), (&tik_iv).into());
    tik_dec.decrypt_block_mut((&mut title_key).into());

    // Validate TMD ContentInfo & content records hashes.
    let content_count = u16::from_be_bytes([tmd_bytes[0x1DE], tmd_bytes[0x1DF]]) as usize;
    if content_count == 0 || content_count > MAX_CONTENT_COUNT {
        return Err(format!(
            "Invalid TMD content_count {content_count} (expected 1..={MAX_CONTENT_COUNT})"
        ));
    }
    let expected_tmd_len = TMD_HEADER_AND_INFO_SIZE + content_count * TMD_RECORD_SIZE;
    if tmd_bytes.len() != expected_tmd_len {
        return Err(format!(
            "Invalid title.tmd size ({} bytes, expected {expected_tmd_len} bytes)",
            tmd_bytes.len()
        ));
    }

    let content_info_table = &tmd_bytes[0x204..TMD_HEADER_AND_INFO_SIZE];
    if Sha256::digest(content_info_table)[..] != tmd_bytes[0x1E4..0x204] {
        return Err("TMD ContentInfo table SHA-256 mismatch".to_string());
    }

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
        if start != covered || start + len > content_count {
            return Err("Invalid TMD ContentInfo record group range".to_string());
        }
        let rec_slice = &records_bytes[start * TMD_RECORD_SIZE..(start + len) * TMD_RECORD_SIZE];
        if Sha256::digest(rec_slice)[..] != group[4..36] {
            return Err("TMD content record group SHA-256 mismatch".to_string());
        }
        covered += len;
    }
    if covered != content_count {
        return Err(format!(
            "TMD ContentInfo covers only {covered} of {content_count} records"
        ));
    }

    let mut records: Vec<TmdRecord> = Vec::with_capacity(content_count);
    let (record_rows, record_rem) = records_bytes.as_chunks::<TMD_RECORD_SIZE>();
    debug_assert!(record_rem.is_empty());
    for (i, row) in record_rows.iter().enumerate() {
        let cid = u32_be(row, 0);
        let index = u16::from_be_bytes([row[4], row[5]]);
        let flags = u16::from_be_bytes([row[6], row[7]]);
        let size = u64::from_be_bytes(row[8..16].try_into().unwrap());
        if (flags & 0x0001) == 0 {
            return Err(format!(
                "TMD content record {i} ({cid:08x}.app) missing required encrypted flag (0x0001): flags=0x{flags:04x}"
            ));
        }
        let hashed = (flags & 0x0002) != 0;
        if index as usize != i || cid != i as u32 {
            return Err(format!(
                "Unexpected TMD content record {i}: cid=0x{cid:08x}, index={index}"
            ));
        }
        if size == 0 || size > u32::MAX as u64 {
            return Err(format!("Invalid TMD content size {size} for {cid:08x}.app"));
        }
        let align = if hashed { HASH_BLOCK_SIZE as u64 } else { 16 };
        if size % align != 0 {
            return Err(format!(
                "Misaligned content size {size} for {cid:08x}.app (expected multiple of {align})"
            ));
        }
        let mut sha1 = [0u8; 20];
        sha1.copy_from_slice(&row[16..36]);
        records.push(TmdRecord {
            cid,
            index,
            hashed,
            size,
            sha1,
        });
    }

    // Hard Error 157-9999 post-pack gate on FST content 0.
    if records[0].hashed || records[0].size as usize > MAX_FST_APP_BYTES {
        return Err(format!(
            "Invalid FST content 00000000.app (hashed={}, size={})",
            records[0].hashed, records[0].size
        ));
    }

    // Decrypt and verify FST (00000000.app).
    let fst_path = resolve_content_path(wup_dir, records[0].cid, "app")?;
    let mut fst_bytes = read_bounded_file(&fst_path, records[0].size, Some(cancel))?;
    if fst_bytes.len() as u64 != records[0].size {
        return Err(format!(
            "00000000.app size mismatch ({} bytes, TMD says {})",
            fst_bytes.len(),
            records[0].size
        ));
    }
    let mut fst_dec = AesCbcDec::new((&title_key).into(), (&[0u8; 16]).into());
    decrypt_cbc_in_place(&mut fst_dec, &mut fst_bytes);
    if Sha1::digest(&fst_bytes)[..] != records[0].sha1 {
        return Err(
            "00000000.app FST SHA-1 mismatch (wrong Wii U Common Key or corrupted package)"
                .to_string(),
        );
    }

    let fst_files = parse_and_validate_fst(&fst_bytes, &records)?;

    // Independently decrypt and verify every content 1..N-1 in streaming 64 KiB RAM.
    let mut seen_rel_paths: HashSet<String> = HashSet::new();
    for (rec, file_list) in records.iter().zip(fst_files.iter()).skip(1) {
        check_cancel(cancel)?;
        verify_content_streaming(wup_dir, expected_title_dir, rec, file_list, &title_key, cancel)?;
        for f in file_list {
            if !seen_rel_paths.insert(f.rel_posix.clone()) {
                return Err(format!("Duplicate FST file entry: {}", f.rel_posix));
            }
        }
    }

    // Confirm exact 1-to-1 file set match against expected_title_dir/{code,meta,content}.
    let expected_files = collect_expected_rel_posix_set(expected_title_dir)?;
    if expected_files.len() > MAX_STAGED_FILES {
        return Err(format!(
            "Error 157-9999 guard: expected title file count {} exceeds {}",
            expected_files.len(),
            MAX_STAGED_FILES
        ));
    }
    if seen_rel_paths != expected_files {
        let missing: Vec<&String> = expected_files.difference(&seen_rel_paths).take(5).collect();
        let extra: Vec<&String> = seen_rel_paths.difference(&expected_files).take(5).collect();
        return Err(format!(
            "FST file set differs from expected title dir (missing={missing:?}, extra={extra:?})"
        ));
    }

    Ok(seen_rel_paths.len())
}

/// Copy `src_dir` to `dst_dir` sequentially with a 4 MiB buffer, `sync_all()`, and
/// full SHA-256 read-back verification (using `F_NOCACHE` on macOS to bypass OS cache).
///
/// Returns `(total_bytes_copied, file_count)` on success.
pub fn copy_dir_verified(
    src_dir: &Path,
    dst_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(u64, usize), String> {
    check_cancel(cancel)?;

    let src_meta = fs::metadata(src_dir)
        .map_err(|e| format!("Source directory not found ({}): {e}", src_dir.display()))?;
    if !src_meta.is_dir() {
        return Err(format!("Source path is not a directory: {}", src_dir.display()));
    }

    ensure_non_overlapping_dirs(src_dir, dst_dir, "Source", "Destination")?;

    let mut files: Vec<(PathBuf, PathBuf, u64)> = Vec::new();
    collect_copy_files(src_dir, Path::new(""), &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    prepare_clean_output_dir(dst_dir, Some(cancel))?;

    // Report exact 1x `total_bytes` in both passes (never `total_bytes * 2`!).
    // Pass 1 writes all files sequentially (`copy:...`, 0..50% overall);
    // Pass 2 reads back all files uncached to verify SHA-256 (`verify:...`, 50..100% overall).
    let total_bytes: u64 = files.iter().map(|f| f.2).sum();
    let mut pass1_done: u64 = 0;
    let mut pass1_last_reported: u64 = 0;
    let mut pass1_digests: Vec<[u8; 32]> = Vec::with_capacity(files.len());
    let mut written_dst_files: Vec<PathBuf> = Vec::with_capacity(files.len());

    let mut buf = vec![0u8; COPY_BUF_SIZE];

    let copy_res: Result<(), String> = (|| {
        // Pass 1: Sequential write + streaming source SHA-256 + sync_all() across all files.
        for (rel_path, abs_src, expected_len) in &files {
            check_cancel(cancel)?;
            let rel_display = rel_path.to_string_lossy().replace('\\', "/");
            let abs_dst = dst_dir.join(rel_path);
            if let Some(parent) = abs_dst.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
            }
            match fs::symlink_metadata(&abs_dst) {
                Ok(meta) => remove_existing_entry(&abs_dst, &meta, Some(cancel))?,
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(format!(
                        "Failed inspecting destination path {}: {e}",
                        abs_dst.display()
                    ));
                }
            }

            written_dst_files.push(abs_dst.clone());

            // Scoped in a closure so `reader` and `writer` are unconditionally dropped
            // BEFORE removing `abs_dst` on error or cancellation (required on Windows).
            let src_digest: [u8; 32] = (|| {
                let mut reader = retry_transient_io(Some(cancel), || File::open(abs_src))
                    .map_err(|e| format!("Failed to open source file {rel_display}: {e}"))?;
                let mut writer = retry_transient_io(Some(cancel), || File::create(&abs_dst))
                    .map_err(|e| format!("Failed to create destination file {rel_display}: {e}"))?;
                let mut hasher = Sha256::new();
                let mut copied: u64 = 0;
                let write_label = format!("copy:{rel_display}");

                loop {
                    check_cancel(cancel)?;
                    let n = read_retry_interrupted(&mut reader, &mut buf)
                        .map_err(|e| format!("Failed reading {rel_display}: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    hasher.update(&buf[..n]);
                    writer
                        .write_all(&buf[..n])
                        .map_err(|e| format!("Failed writing {rel_display} to destination: {e}"))?;
                    copied = copied.saturating_add(n as u64);
                    pass1_done = pass1_done.saturating_add(n as u64);
                    if pass1_done.saturating_sub(pass1_last_reported) >= PROGRESS_STEP_BYTES {
                        pass1_last_reported = pass1_done;
                        on_progress(pass1_done.min(total_bytes), total_bytes, &write_label);
                    }
                }

                if copied != *expected_len {
                    return Err(format!(
                        "Size changed while copying {rel_display} (copied {copied}, expected {expected_len})"
                    ));
                }

                writer
                    .sync_all()
                    .map_err(|e| format!("Failed syncing {rel_display} to drive: {e}"))?;
                Ok(hasher.finalize().into())
            })()?;

            pass1_digests.push(src_digest);
        }

        if total_bytes > 0 && pass1_last_reported < total_bytes {
            on_progress(total_bytes, total_bytes, "copy:done");
        }

        // Pass 2: Uncached read-back SHA-256 verification across all destination files.
        let mut pass2_done: u64 = 0;
        let mut pass2_last_reported: u64 = 0;
        for ((rel_path, _abs_src, expected_len), src_digest) in
            files.iter().zip(pass1_digests.iter())
        {
            check_cancel(cancel)?;
            let rel_display = rel_path.to_string_lossy().replace('\\', "/");
            let abs_dst = dst_dir.join(rel_path);

            // Scoped in a closure so `verify_reader` is unconditionally dropped
            // BEFORE removing `abs_dst` on error or cancellation (required on Windows).
            (|| {
                let mut verify_reader = retry_transient_io(Some(cancel), || File::open(&abs_dst))
                    .map_err(|e| format!("Failed reopening {rel_display} for verification: {e}"))?;
                disable_os_read_cache(&verify_reader);

                let mut hasher = Sha256::new();
                let mut verified_bytes: u64 = 0;
                let verify_label = format!("verify:{rel_display}");

                loop {
                    check_cancel(cancel)?;
                    let n = read_retry_interrupted(&mut verify_reader, &mut buf).map_err(|e| {
                        format!("Failed reading back {rel_display} for verification: {e}")
                    })?;
                    if n == 0 {
                        break;
                    }
                    hasher.update(&buf[..n]);
                    verified_bytes = verified_bytes.saturating_add(n as u64);
                    pass2_done = pass2_done.saturating_add(n as u64);
                    if pass2_done.saturating_sub(pass2_last_reported) >= PROGRESS_STEP_BYTES {
                        pass2_last_reported = pass2_done;
                        on_progress(pass2_done.min(total_bytes), total_bytes, &verify_label);
                    }
                }

                let dst_digest: [u8; 32] = hasher.finalize().into();
                if verified_bytes != *expected_len || dst_digest != *src_digest {
                    return Err(format!(
                        "Destination read-back SHA-256 verification FAILED for {rel_display} (possible SD/USB write error)"
                    ));
                }
                Ok(())
            })()?;
        }

        Ok(())
    })();

    if let Err(err) = copy_res {
        for p in &written_dst_files {
            clear_readonly_tree(p);
            let _ = retry_transient_io(None, || fs::remove_file(p));
        }
        return Err(err);
    }

    on_progress(total_bytes, total_bytes, "verified");
    Ok((total_bytes, files.len()))
}

#[cfg(target_os = "macos")]
fn disable_os_read_cache(file: &File) {
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;

    const F_NOCACHE: c_int = 48;
    extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }
    // Best-effort hint to bypass macOS unified buffer cache on external SD/USB drives.
    // Ignore errors on filesystems that do not support F_NOCACHE.
    unsafe {
        let _ = fcntl(file.as_raw_fd(), F_NOCACHE, 1 as c_int);
    }
}

#[cfg(target_os = "linux")]
fn disable_os_read_cache(file: &File) {
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;

    const POSIX_FADV_DONTNEED: c_int = 4;
    extern "C" {
        fn posix_fadvise(fd: c_int, offset: isize, len: isize, advice: c_int) -> c_int;
    }
    // Best-effort hint on Linux to advise kernel not to retain multi-GB verification reads
    // in the page cache and to read fresh from external SD/USB media.
    unsafe {
        let _ = posix_fadvise(file.as_raw_fd(), 0, 0, POSIX_FADV_DONTNEED);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn disable_os_read_cache(_file: &File) {}

// ---------------------------------------------------------------------------
// Internal Types & Helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct AppXmlInfo {
    title_id: u64,
    title_version: u16,
    os_version: u64,
    app_type: u32,
    group_id: u32,
}

#[derive(Debug, Clone, Copy)]
struct ContentDetails {
    hashed: bool,
    group_id: u16,
    owner_tid: u64,
    entries_flags: u16,
}

#[derive(Debug, Clone)]
struct ContentFileRef {
    abs_path: PathBuf,
    size: u64,
    expected_offset: u64,
}

#[derive(Debug, Clone)]
struct ContentPlan {
    id: u32,
    index: u16,
    hashed: bool,
    is_fst: bool,
    group_id: u16,
    owner_tid: u64,
    files: Vec<ContentFileRef>,
    enc_size: u64,
    tmd_hash: [u8; 20],
}

impl ContentPlan {
    fn raw_stream_len(&self) -> u64 {
        self.files
            .iter()
            .fold(0u64, |acc, f| acc.saturating_add(align_up_u64(f.size, FILE_ALIGN)))
    }
}

#[derive(Debug)]
struct DirNode {
    name: String,
    rel_path: String,
    files: Vec<FileNode>,
    subdirs: Vec<DirNode>,
    content_id: Option<u32>,
    flags: u16,
}

#[derive(Debug)]
struct FileNode {
    name: String,
    rel_path: String,
    abs_path: PathBuf,
    size: u64,
    content_id: Option<u32>,
    flags: u16,
    file_offset: u64,
}

struct TmdRecord {
    cid: u32,
    index: u16,
    hashed: bool,
    size: u64,
    sha1: [u8; 20],
}

struct VerifiedFstFile {
    rel_path: PathBuf,
    rel_posix: String,
    offset: u64,
    len: u64,
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Operation cancelled (cancelled)".to_string());
    }
    Ok(())
}

#[inline]
fn align_up_u64(val: u64, align: u64) -> u64 {
    debug_assert!(align > 0 && align.is_power_of_two());
    let mask = align - 1;
    (val + mask) & !mask
}

#[inline]
fn align_up_usize(val: usize, align: usize) -> usize {
    debug_assert!(align > 0 && align.is_power_of_two());
    let mask = align - 1;
    (val + mask) & !mask
}

#[inline]
fn u32_be(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap())
}

#[inline]
fn encrypt_cbc_in_place(cipher: &mut AesCbcEnc, bytes: &mut [u8]) {
    let (blocks, rem) = bytes.as_chunks_mut::<16>();
    debug_assert!(rem.is_empty());
    for chunk in blocks {
        cipher.encrypt_block_mut(chunk.into());
    }
}

#[inline]
fn decrypt_cbc_in_place(cipher: &mut AesCbcDec, bytes: &mut [u8]) {
    let (blocks, rem) = bytes.as_chunks_mut::<16>();
    debug_assert!(rem.is_empty());
    for chunk in blocks {
        cipher.decrypt_block_mut(chunk.into());
    }
}

fn is_ignored_os_junk(name: &str) -> bool {
    name == ".DS_Store" || name == "Thumbs.db" || name.starts_with("._")
}

/// Validates a single filename or directory segment for FAT32 & Windows compatibility:
/// rejects empty / `.` / `..`, Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`,
/// `COM1..9`, `LPT1..9`), illegal characters (`/ \ : * ? " < > |`), control bytes,
/// trailing `.` or `' '`, and names exceeding 255 UTF-16 code units.
pub(crate) fn validate_fat32_segment(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.encode_utf16().count() > 255
        || name.ends_with(['.', ' '])
        || name.chars().any(|c| {
            c.is_control()
                || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
    {
        return Err(format!("Invalid FAT32/Windows filename: {name:?}"));
    }

    let base = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(
        base.as_str(),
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
    ) {
        return Err(format!(
            "Reserved FAT32/Windows device filename is not allowed: {name:?}"
        ));
    }
    Ok(())
}

fn validate_fst_name(name: &str) -> Result<(), String> {
    if name.len() > 255 {
        return Err(format!("Invalid Wii U FST filename (exceeds 255 bytes): {name:?}"));
    }
    validate_fat32_segment(name)
        .map_err(|e| format!("Invalid Wii U FST filename {name:?}: {e}"))
}

fn has_ext_ci(path: &str, exts: &[&str]) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    exts.iter().any(|e| ext.eq_ignore_ascii_case(e))
}

fn write_all_synced(
    path: &Path,
    data: &[u8],
    cancel: Option<&AtomicBool>,
) -> Result<(), String> {
    let mut f = retry_transient_io(cancel, || File::create(path))
        .map_err(|e| format!("Failed to create {}: {e}", path.display()))?;
    f.write_all(data)
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    f.sync_all()
        .map_err(|e| format!("Failed to sync {}: {e}", path.display()))?;
    Ok(())
}

fn read_retry_interrupted(reader: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    loop {
        match reader.read(buf) {
            Ok(n) => return Ok(n),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

fn resolve_canonical_path(path: &Path) -> Result<PathBuf, String> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| format!("Failed to resolve current directory: {e}"))?
            .join(path)
    };

    if let Ok(canon) = fs::canonicalize(&abs) {
        return Ok(canon);
    }

    if let Ok(meta) = fs::symlink_metadata(&abs) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Destination path is a broken symlink: {}",
                path.display()
            ));
        }
    }

    let mut tail: Vec<Component<'_>> = Vec::new();
    let mut cur: &Path = &abs;
    let canon_ancestor = loop {
        if let Ok(canon) = fs::canonicalize(cur) {
            break canon;
        }
        let Some(parent) = cur.parent() else {
            return Err(format!(
                "Failed to resolve existing ancestor for path {}",
                path.display()
            ));
        };
        if parent == cur {
            return Err(format!(
                "Failed to resolve existing ancestor for path {}",
                path.display()
            ));
        }
        if let Some(comp) = cur.components().next_back() {
            tail.push(comp);
        }
        cur = parent;
    };

    let mut resolved = canon_ancestor;
    for comp in tail.into_iter().rev() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            Component::Normal(seg) => {
                resolved.push(seg);
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            _ => {}
        }
    }

    Ok(resolved)
}

pub(crate) fn ensure_non_overlapping_dirs(
    src_dir: &Path,
    dst_dir: &Path,
    src_label: &str,
    dst_label: &str,
) -> Result<(), String> {
    let c_src = fs::canonicalize(src_dir).map_err(|e| {
        format!(
            "Failed to resolve {src_label} directory ({}): {e}",
            src_dir.display()
        )
    })?;
    let c_dst = resolve_canonical_path(dst_dir)?;

    if c_dst == c_src || c_dst.starts_with(&c_src) || c_src.starts_with(&c_dst) {
        return Err(format!(
            "{src_label} ({}) and {dst_label} ({}) directories must not be identical or nested inside each other",
            src_dir.display(),
            dst_dir.display()
        ));
    }
    Ok(())
}

pub(crate) fn clear_readonly_tree(path: &Path) {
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
) -> Result<(), String> {
    if meta.file_type().is_symlink() {
        match retry_transient_io(cancel, || fs::remove_file(path)) {
            Ok(()) => Ok(()),
            Err(file_err) => retry_transient_io(cancel, || fs::remove_dir(path))
                .map_err(|_| format!("Failed removing symlink {}: {file_err}", path.display())),
        }
    } else if meta.file_type().is_dir() {
        clear_readonly_tree(path);
        retry_transient_io(cancel, || {
            clear_readonly_tree(path);
            fs::remove_dir_all(path)
        })
        .map_err(|e| format!("Failed cleaning stale dir {}: {e}", path.display()))
    } else {
        clear_readonly_tree(path);
        retry_transient_io(cancel, || {
            clear_readonly_tree(path);
            fs::remove_file(path)
        })
        .map_err(|e| format!("Failed cleaning stale file {}: {e}", path.display()))
    }
}

fn read_bounded_file(
    path: &Path,
    max_bytes: u64,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path)
        .map_err(|e| format!("Missing required file {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("Expected regular file: {}", path.display()));
    }
    if meta.len() == 0 || meta.len() > max_bytes {
        return Err(format!(
            "Invalid file size for {} ({} bytes, allowed 1..={max_bytes})",
            path.display(),
            meta.len()
        ));
    }
    let file = retry_transient_io(cancel, || File::open(path))
        .map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    if buf.is_empty() || buf.len() as u64 > max_bytes {
        return Err(format!(
            "Invalid file size for {} ({} bytes, allowed 1..={max_bytes})",
            path.display(),
            buf.len()
        ));
    }
    Ok(buf)
}

fn prepare_clean_output_dir(
    out_dir: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create output dir {}: {e}", out_dir.display()))?;
    let rd = fs::read_dir(out_dir)
        .map_err(|e| format!("Failed to inspect output dir {}: {e}", out_dir.display()))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("Failed reading output dir entry: {e}"))?;
        let p = entry.path();
        let meta = fs::symlink_metadata(&p)
            .map_err(|e| format!("Failed stat on {}: {e}", p.display()))?;
        remove_existing_entry(&p, &meta, cancel)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Strict XML Tag Extraction (`code/app.xml` & `meta/meta.xml`)
// ---------------------------------------------------------------------------

fn strip_xml_comments(xml: &str) -> Result<String, String> {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 4..];
        let Some(end) = after.find("-->") else {
            return Err("Unterminated XML comment".to_string());
        };
        rest = &after[end + 3..];
    }
    out.push_str(rest);
    Ok(out)
}

fn find_opening_tag_end(s: &str, tag: &str) -> Result<usize, String> {
    let mut quote: Option<u8> = None;
    for (idx, b) in s.bytes().enumerate() {
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Ok(idx),
                b'<' => {
                    return Err(format!("Unexpected '<' inside opening XML tag <{tag}>"));
                }
                _ => {}
            },
        }
    }
    if quote.is_some() {
        return Err(format!("Unterminated attribute quote in XML tag <{tag}>"));
    }
    Err(format!("Unterminated opening XML tag <{tag}>"))
}

fn find_closing_tag(s: &str, tag: &str) -> Option<(usize, usize)> {
    let close_prefix = format!("</{tag}");
    let mut offset = 0usize;
    while let Some(rel) = s[offset..].find(&close_prefix) {
        let start = offset + rel;
        let after_name = start + close_prefix.len();
        let rest = &s[after_name..];
        let ws_len = rest
            .bytes()
            .take_while(|b| b.is_ascii_whitespace())
            .count();
        if rest.as_bytes().get(ws_len) == Some(&b'>') {
            return Some((start, after_name + ws_len + 1));
        }
        offset = after_name;
    }
    None
}

fn extract_xml_tag_optional(xml_clean: &str, tag: &str) -> Result<Option<String>, String> {
    let open_prefix = format!("<{tag}");
    let mut search_from = 0usize;
    let mut found: Option<String> = None;

    while let Some(rel_pos) = xml_clean[search_from..].find(&open_prefix) {
        let start = search_from + rel_pos;
        let after_name = start + open_prefix.len();
        let Some(next_ch) = xml_clean[after_name..].chars().next() else {
            return Err(format!("Truncated XML tag <{tag}>"));
        };
        if next_ch == '/' {
            if xml_clean[after_name..].starts_with("/>") {
                return Err(format!("Self-closing XML tag <{tag}/> is not valid here"));
            }
            return Err(format!("Malformed opening XML tag <{tag}>"));
        }
        if next_ch != '>' && !next_ch.is_ascii_whitespace() {
            search_from = after_name;
            continue;
        }
        let gt_rel = find_opening_tag_end(&xml_clean[after_name..], tag)?;
        let open_end = after_name + gt_rel;
        if xml_clean[after_name..open_end].trim_end().ends_with('/') {
            return Err(format!("Self-closing XML tag <{tag}/> is not valid here"));
        }
        let content_start = open_end + 1;
        let Some((close_rel, close_end_rel)) = find_closing_tag(&xml_clean[content_start..], tag)
        else {
            return Err(format!("Missing closing XML tag </{tag}>"));
        };
        let inner = &xml_clean[content_start..content_start + close_rel];
        if inner.contains('<') {
            return Err(format!("Unexpected nested XML inside <{tag}>"));
        }
        if found.is_some() {
            return Err(format!("Duplicate XML tag <{tag}>"));
        }
        found = Some(inner.trim().to_string());
        search_from = content_start + close_end_rel;
    }

    Ok(found)
}

fn extract_xml_tag_required(xml_clean: &str, tag: &str, file_label: &str) -> Result<String, String> {
    extract_xml_tag_optional(xml_clean, tag)?
        .ok_or_else(|| format!("Missing required <{tag}> tag in {file_label}"))
}

fn parse_exact_hex_u64(raw: &str, expected_digits: usize, field: &str) -> Result<u64, String> {
    if raw.len() != expected_digits || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "Invalid {field} hex value {raw:?} (expected exactly {expected_digits} hex characters)"
        ));
    }
    u64::from_str_radix(raw, 16)
        .map_err(|e| format!("Failed to parse {field} hex value {raw:?}: {e}"))
}

fn parse_app_xml(app_xml_path: &Path) -> Result<AppXmlInfo, String> {
    let raw = retry_transient_io(None, || fs::read_to_string(app_xml_path))
        .map_err(|e| format!("Failed to read code/app.xml: {e}"))?;
    let clean = strip_xml_comments(&raw)?;

    let title_id_s = extract_xml_tag_required(&clean, "title_id", "code/app.xml")?;
    let title_ver_s = extract_xml_tag_required(&clean, "title_version", "code/app.xml")?;
    let os_ver_s = extract_xml_tag_required(&clean, "os_version", "code/app.xml")?;
    let app_type_s = extract_xml_tag_required(&clean, "app_type", "code/app.xml")?;
    let group_id_s = extract_xml_tag_required(&clean, "group_id", "code/app.xml")?;

    Ok(AppXmlInfo {
        title_id: parse_exact_hex_u64(&title_id_s, 16, "app.xml:title_id")?,
        title_version: parse_exact_hex_u64(&title_ver_s, 4, "app.xml:title_version")? as u16,
        os_version: parse_exact_hex_u64(&os_ver_s, 16, "app.xml:os_version")?,
        app_type: parse_exact_hex_u64(&app_type_s, 8, "app.xml:app_type")? as u32,
        group_id: parse_exact_hex_u64(&group_id_s, 8, "app.xml:group_id")? as u32,
    })
}

fn validate_meta_xml(meta_xml_path: &Path, app_info: &AppXmlInfo) -> Result<(), String> {
    let raw = retry_transient_io(None, || fs::read_to_string(meta_xml_path))
        .map_err(|e| format!("Failed to read meta/meta.xml: {e}"))?;
    if raw.trim().is_empty() {
        return Err("meta/meta.xml is empty".to_string());
    }
    let clean = strip_xml_comments(&raw)?;

    let meta_tid_s = extract_xml_tag_required(&clean, "title_id", "meta/meta.xml")?;
    let meta_tid = parse_exact_hex_u64(&meta_tid_s, 16, "meta.xml:title_id")?;
    if meta_tid != app_info.title_id {
        return Err(format!(
            "Title ID mismatch: code/app.xml has {:016X}, meta/meta.xml has {:016X}",
            app_info.title_id, meta_tid
        ));
    }

    if let Some(meta_ver_s) = extract_xml_tag_optional(&clean, "title_version")? {
        let meta_ver: u16 = meta_ver_s
            .parse()
            .map_err(|e| format!("Invalid meta/meta.xml title_version {meta_ver_s:?}: {e}"))?;
        if meta_ver != app_info.title_version {
            return Err(format!(
                "Title version mismatch: code/app.xml has {}, meta/meta.xml has {}",
                app_info.title_version, meta_ver
            ));
        }
    }

    if let Some(meta_gid_s) = extract_xml_tag_optional(&clean, "group_id")? {
        let meta_gid = parse_exact_hex_u64(&meta_gid_s, 8, "meta.xml:group_id")? as u32;
        if meta_gid != app_info.group_id {
            return Err(format!(
                "Group ID mismatch: code/app.xml has {:08X}, meta/meta.xml has {:08X}",
                app_info.group_id, meta_gid
            ));
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Title Tree Validation & Collection
// ---------------------------------------------------------------------------

fn require_regular_file_no_symlink(path: &Path, label: &str) -> Result<u64, String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|_| format!("Missing required title file: {label}"))?;
    if meta.file_type().is_symlink() {
        return Err(format!("Symlink is not allowed in Wii U title: {label}"));
    }
    if !meta.file_type().is_file() || meta.len() == 0 {
        return Err(format!("Required title file is missing or empty: {label}"));
    }
    Ok(meta.len())
}

fn require_real_dir_no_symlink(path: &Path, label: &str) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|_| format!("Missing required title directory: {label}"))?;
    if meta.file_type().is_symlink() {
        return Err(format!("Symlink directory is not allowed in Wii U title: {label}"));
    }
    if !meta.file_type().is_dir() {
        return Err(format!("Expected directory in Wii U title: {label}"));
    }
    Ok(())
}

fn read_file_prefix_checked<const N: usize>(
    path: &Path,
    min_len: u64,
    label: &str,
) -> Result<[u8; N], String> {
    let len = require_regular_file_no_symlink(path, label)?;
    if len < min_len || len < N as u64 {
        return Err(format!(
            "Required title file {label} is truncated ({len} bytes, expected >= {})",
            min_len.max(N as u64)
        ));
    }
    let mut f = retry_transient_io(None, || File::open(path))
        .map_err(|e| format!("Failed to open {label}: {e}"))?;
    let mut buf = [0u8; N];
    f.read_exact(&mut buf)
        .map_err(|e| format!("Failed reading header of {label}: {e}"))?;
    Ok(buf)
}

/// Strictly validates a decrypted Wii U ACNH title directory (`code/`, `content/`, `meta/`):
/// verifies `app.xml`, `cos.xml`, `meta.xml`, `acnh.rpx`, `acnh_rt.rpl`, all 11 game RPLs,
/// all 6 meta binaries, `content/exefs/{main,sdk,main.npdm}`, `wiiu_shaders.pak`,
/// `wiiu_shader_cb1.bin`, `romfs_index.bin`, `wiiu_bars_ima.bin`, all `romfs_*.pak`
/// containers, absence of symlinks / case collisions, and absence of unexpected top-level
/// entries. Returns the validated staged file count on success.
pub fn validate_title_dir(title_dir: &Path) -> Result<usize, String> {
    let (_app_info, _root, staged_files) = validate_and_collect_title(title_dir)?;

    // Reject any unexpected top-level entries outside `code/`, `content/`, `meta/`.
    let rd = fs::read_dir(title_dir).map_err(|e| {
        format!(
            "Failed reading title directory {}: {e}",
            title_dir.display()
        )
    })?;
    for entry_res in rd {
        let entry = entry_res.map_err(|e| format!("Failed reading title entry: {e}"))?;
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            return Err("Non-UTF-8 top-level entry in Wii U title directory".to_string());
        };
        if is_ignored_os_junk(name) {
            continue;
        }
        if !matches!(name, "code" | "content" | "meta") {
            return Err(format!(
                "Unexpected top-level entry in Wii U title directory: {name}"
            ));
        }
    }

    let code_dir = title_dir.join("code");
    let content_dir = title_dir.join("content");
    let meta_dir = title_dir.join("meta");

    // Verify `acnh.rpx`, `acnh_rt.rpl`, and all 11 lifted game RPLs have valid ELF magic.
    for bin_name in ACNH_REQUIRED_CODE_BINS {
        let label = format!("code/{bin_name}");
        let magic = read_file_prefix_checked::<4>(&code_dir.join(bin_name), 4, &label)?;
        if &magic != b"\x7fELF" {
            return Err(format!("Invalid Cafe OS ELF/RPL magic in {label}"));
        }
    }

    // Verify all 6 required meta binaries.
    for meta_name in ACNH_REQUIRED_META_BINARIES {
        let label = format!("meta/{meta_name}");
        require_regular_file_no_symlink(&meta_dir.join(meta_name), &label)?;
    }

    // Verify `content/exefs/{main,sdk,main.npdm}`.
    let exefs_dir = content_dir.join("exefs");
    require_real_dir_no_symlink(&exefs_dir, "content/exefs")?;
    for exefs_name in ACNH_REQUIRED_EXEFS_FILES {
        let label = format!("content/exefs/{exefs_name}");
        require_regular_file_no_symlink(&exefs_dir.join(exefs_name), &label)?;
    }

    // Verify compiled GX2 shaders + CB1 table.
    let wspk_hdr =
        read_file_prefix_checked::<4>(&content_dir.join("wiiu_shaders.pak"), 32, "content/wiiu_shaders.pak")?;
    if &wspk_hdr != b"WSPK" {
        return Err("Invalid magic in content/wiiu_shaders.pak (expected WSPK)".to_string());
    }
    let wcb1_hdr = read_file_prefix_checked::<4>(
        &content_dir.join("wiiu_shader_cb1.bin"),
        16,
        "content/wiiu_shader_cb1.bin",
    )?;
    if &wcb1_hdr != b"WCB1" {
        return Err("Invalid magic in content/wiiu_shader_cb1.bin (expected WCB1)".to_string());
    }

    // Verify WRFX v2 RomFS index, BIMA sidecar, and every `romfs_<pid>.pak` container.
    let wrfx_hdr = read_file_prefix_checked::<48>(
        &content_dir.join("romfs_index.bin"),
        48 + 0x200,
        "content/romfs_index.bin",
    )?;
    if &wrfx_hdr[0..4] != b"WRFX" {
        return Err("Invalid magic in content/romfs_index.bin (expected WRFX)".to_string());
    }
    let ver = u32::from_be_bytes([wrfx_hdr[4], wrfx_hdr[5], wrfx_hdr[6], wrfx_hdr[7]]);
    let nfiles = u32::from_be_bytes([wrfx_hdr[8], wrfx_hdr[9], wrfx_hdr[10], wrfx_hdr[11]]);
    let tsz = u64::from_be_bytes([
        wrfx_hdr[20],
        wrfx_hdr[21],
        wrfx_hdr[22],
        wrfx_hdr[23],
        wrfx_hdr[24],
        wrfx_hdr[25],
        wrfx_hdr[26],
        wrfx_hdr[27],
    ]);
    let totsz = u64::from_be_bytes([
        wrfx_hdr[28],
        wrfx_hdr[29],
        wrfx_hdr[30],
        wrfx_hdr[31],
        wrfx_hdr[32],
        wrfx_hdr[33],
        wrfx_hdr[34],
        wrfx_hdr[35],
    ]);
    let npaks = u32::from_be_bytes([wrfx_hdr[36], wrfx_hdr[37], wrfx_hdr[38], wrfx_hdr[39]]);
    if ver != 2 || nfiles == 0 || !(1..16).contains(&npaks) {
        return Err(format!(
            "Invalid WRFX v2 header in content/romfs_index.bin (ver={ver}, nfiles={nfiles}, npaks={npaks})"
        ));
    }

    let bima_hdr = read_file_prefix_checked::<32>(
        &content_dir.join("wiiu_bars_ima.bin"),
        32,
        "content/wiiu_bars_ima.bin",
    )?;
    if &bima_hdr[0..4] != b"BIMA" {
        return Err("Invalid magic in content/wiiu_bars_ima.bin (expected BIMA)".to_string());
    }
    let b_ver = u32::from_be_bytes([bima_hdr[4], bima_hdr[5], bima_hdr[6], bima_hdr[7]]);
    let bn = u32::from_be_bytes([bima_hdr[12], bima_hdr[13], bima_hdr[14], bima_hdr[15]]);
    let btsz = u64::from_be_bytes([
        bima_hdr[16],
        bima_hdr[17],
        bima_hdr[18],
        bima_hdr[19],
        bima_hdr[20],
        bima_hdr[21],
        bima_hdr[22],
        bima_hdr[23],
    ]);
    let btotsz = u64::from_be_bytes([
        bima_hdr[24],
        bima_hdr[25],
        bima_hdr[26],
        bima_hdr[27],
        bima_hdr[28],
        bima_hdr[29],
        bima_hdr[30],
        bima_hdr[31],
    ]);
    if b_ver != 1 || bn != nfiles || btsz != tsz || btotsz != totsz {
        return Err(
            "content/wiiu_bars_ima.bin header does not match content/romfs_index.bin".to_string(),
        );
    }

    for pid in 0..npaks {
        let pak_name = format!("romfs_{pid}.pak");
        let label = format!("content/{pak_name}");
        let pak_len = require_regular_file_no_symlink(&content_dir.join(&pak_name), &label)?;
        if pak_len >= LIMIT_32BIT_PAK_BYTES {
            return Err(format!(
                "{label} size ({pak_len} bytes) exceeds 32-bit Wii U container limit"
            ));
        }
    }

    Ok(staged_files)
}

fn validate_and_collect_title(title_dir: &Path) -> Result<(AppXmlInfo, DirNode, usize), String> {
    if !title_dir.is_dir() {
        return Err(format!(
            "Title directory does not exist: {}",
            title_dir.display()
        ));
    }

    let code_dir = title_dir.join("code");
    let content_dir = title_dir.join("content");
    let meta_dir = title_dir.join("meta");

    require_real_dir_no_symlink(&code_dir, "code")?;
    require_real_dir_no_symlink(&content_dir, "content")?;
    require_real_dir_no_symlink(&meta_dir, "meta")?;

    let app_xml_path = code_dir.join("app.xml");
    let cos_xml_path = code_dir.join("cos.xml");
    let meta_xml_path = meta_dir.join("meta.xml");

    require_regular_file_no_symlink(&app_xml_path, "code/app.xml")?;
    require_regular_file_no_symlink(&cos_xml_path, "code/cos.xml")?;
    require_regular_file_no_symlink(&meta_xml_path, "meta/meta.xml")?;

    // Guard against stale duplicate RPX alongside canonical acnh.rpx.
    if fs::symlink_metadata(code_dir.join("acnh_wiiu.rpx")).is_ok() {
        return Err(
            "Stale duplicate code/acnh_wiiu.rpx present; remove it before packing".to_string(),
        );
    }

    let app_info = parse_app_xml(&app_xml_path)?;
    validate_meta_xml(&meta_xml_path, &app_info)?;

    // Collect `code`, `content`, `meta` in sorted subdirectory order.
    let mut staged_files = 0usize;
    let mut subdirs = Vec::with_capacity(3);
    for top in ["code", "content", "meta"] {
        let dir_node = collect_dir_recursive(
            &title_dir.join(top),
            top,
            &format!("/{top}"),
            1,
            &mut staged_files,
        )?;
        subdirs.push(dir_node);
    }

    // Verify at least one non-empty code/*.rpx exists.
    let code_node = &subdirs[0];
    let has_valid_rpx = code_node
        .files
        .iter()
        .any(|f| has_ext_ci(&f.name, &["rpx"]) && f.size > 0);
    if !has_valid_rpx {
        return Err("Missing non-empty code/*.rpx executable in Wii U title".to_string());
    }

    if staged_files == 0 {
        return Err("Title tree contains no files".to_string());
    }
    if staged_files > MAX_STAGED_FILES {
        return Err(format!(
            "Error 157-9999 guard: staged file count {staged_files} exceeds maximum {MAX_STAGED_FILES}"
        ));
    }

    let root = DirNode {
        name: String::new(),
        rel_path: String::new(),
        files: Vec::new(),
        subdirs,
        content_id: Some(0),
        flags: 0,
    };

    Ok((app_info, root, staged_files))
}

fn collect_dir_recursive(
    abs_dir: &Path,
    name: &str,
    rel_path: &str,
    depth: usize,
    staged_files: &mut usize,
) -> Result<DirNode, String> {
    if depth >= MAX_FST_DEPTH {
        return Err(format!("Directory nesting depth exceeded at {rel_path}"));
    }
    validate_fst_name(name)?;

    let rd = fs::read_dir(abs_dir)
        .map_err(|e| format!("Failed to read directory {rel_path}: {e}"))?;

    let mut files: Vec<FileNode> = Vec::new();
    let mut subdirs: Vec<DirNode> = Vec::new();
    let mut seen_lower: HashSet<String> = HashSet::new();

    for entry_res in rd {
        let entry = entry_res.map_err(|e| format!("Failed reading entry in {rel_path}: {e}"))?;
        let os_name = entry.file_name();
        let Some(entry_name) = os_name.to_str() else {
            return Err(format!("Non-UTF-8 filename inside {rel_path}"));
        };
        if is_ignored_os_junk(entry_name) {
            continue;
        }
        validate_fst_name(entry_name)?;
        if !seen_lower.insert(entry_name.to_ascii_lowercase()) {
            return Err(format!(
                "Case-insensitive filename collision inside {rel_path}: {entry_name:?}"
            ));
        }

        let entry_path = entry.path();
        let entry_rel = format!("{rel_path}/{entry_name}");
        let meta = fs::symlink_metadata(&entry_path)
            .map_err(|e| format!("Failed stat on {entry_rel}: {e}"))?;

        if meta.file_type().is_symlink() {
            return Err(format!("Symlink is not allowed in Wii U title: {entry_rel}"));
        } else if meta.file_type().is_dir() {
            let sub = collect_dir_recursive(
                &entry_path,
                entry_name,
                &entry_rel,
                depth + 1,
                staged_files,
            )?;
            subdirs.push(sub);
        } else if meta.file_type().is_file() {
            let size = meta.len();
            if size > u32::MAX as u64 {
                return Err(format!(
                    "File {entry_rel} ({size} bytes) exceeds 32-bit FST file length limit"
                ));
            }
            *staged_files += 1;
            files.push(FileNode {
                name: entry_name.to_string(),
                rel_path: entry_rel,
                abs_path: entry_path,
                size,
                content_id: None,
                flags: 0,
                file_offset: 0,
            });
        } else {
            return Err(format!(
                "Unsupported special filesystem object in Wii U title: {entry_rel}"
            ));
        }
    }

    if files.is_empty() && subdirs.is_empty() {
        return Err(format!(
            "Empty directory is not allowed in Wii U WUP package: {rel_path}"
        ));
    }

    files.sort_by(|a, b| a.name.cmp(&b.name));
    subdirs.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(DirNode {
        name: name.to_string(),
        rel_path: rel_path.to_string(),
        files,
        subdirs,
        content_id: None,
        flags: 0,
    })
}

// ---------------------------------------------------------------------------
// Exact NUSPacker Content Assignment (Contents 0..N-1)
// ---------------------------------------------------------------------------

fn push_new_content(contents: &mut Vec<ContentPlan>, details: ContentDetails) -> u32 {
    let id = contents.len() as u32;
    contents.push(ContentPlan {
        id,
        index: id as u16,
        hashed: details.hashed,
        is_fst: false,
        group_id: details.group_id,
        owner_tid: details.owner_tid,
        files: Vec::new(),
        enc_size: 0,
        tmd_hash: [0u8; 20],
    });
    id
}

fn assign_contents(root: &mut DirNode, app_info: &AppXmlInfo) -> Result<Vec<ContentPlan>, String> {
    assign_contents_with_limit(root, app_info, MAX_CONTENT_LENGTH)
}

fn assign_contents_with_limit(
    root: &mut DirNode,
    app_info: &AppXmlInfo,
    max_content_length: u64,
) -> Result<Vec<ContentPlan>, String> {
    let mut contents = vec![ContentPlan {
        id: 0,
        index: 0,
        hashed: false,
        is_fst: true,
        group_id: 0,
        owner_tid: 0,
        files: Vec::new(),
        enc_size: 0,
        tmd_hash: [0u8; 20],
    }];

    let code_unhashed = ContentDetails {
        hashed: false,
        group_id: GROUP_ID_CODE,
        owner_tid: 0,
        entries_flags: FST_FLAGS_CODE,
    };
    let code_preload = ContentDetails {
        hashed: true,
        group_id: GROUP_ID_CODE,
        owner_tid: 0,
        entries_flags: FST_FLAGS_CODE,
    };
    let meta_hashed = ContentDetails {
        hashed: true,
        group_id: GROUP_ID_META,
        owner_tid: 0,
        entries_flags: FST_FLAGS_META,
    };
    let content_hashed = ContentDetails {
        hashed: true,
        group_id: (app_info.group_id & 0xFFFF) as u16,
        owner_tid: app_info.title_id & !0x0000_000F_0000_0000u64,
        entries_flags: FST_FLAGS_CONTENT,
    };

    // 1: /code/app.xml
    apply_grouped_rule(root, &mut contents, code_unhashed, max_content_length, |p| {
        p == "/code/app.xml"
    });
    // 2: /code/cos.xml
    apply_grouped_rule(root, &mut contents, code_unhashed, max_content_length, |p| {
        p == "/code/cos.xml"
    });
    // 3: /meta/meta.xml
    apply_grouped_rule(root, &mut contents, meta_hashed, max_content_length, |p| {
        p == "/meta/meta.xml"
    });
    // 4: /meta/* excluding meta.xml, bootMovie.h264, bootLogoTex.tga, Manual.bfma, *.jpg
    apply_grouped_rule(root, &mut contents, meta_hashed, max_content_length, |p| {
        p.starts_with("/meta/")
            && p != "/meta/meta.xml"
            && p != "/meta/bootMovie.h264"
            && p != "/meta/bootLogoTex.tga"
            && p != "/meta/Manual.bfma"
            && !p.ends_with(".jpg")
    });
    // 5: /meta/bootMovie.h264
    apply_grouped_rule(root, &mut contents, meta_hashed, max_content_length, |p| {
        p == "/meta/bootMovie.h264"
    });
    // 6: /meta/bootLogoTex.tga
    apply_grouped_rule(root, &mut contents, meta_hashed, max_content_length, |p| {
        p == "/meta/bootLogoTex.tga"
    });
    // 7: /meta/Manual.bfma
    apply_grouped_rule(root, &mut contents, meta_hashed, max_content_length, |p| {
        p == "/meta/Manual.bfma"
    });
    // 8: /meta/*.jpg
    apply_grouped_rule(root, &mut contents, meta_hashed, max_content_length, |p| {
        p.starts_with("/meta/") && p.ends_with(".jpg")
    });
    // 9: /code/*.rpx, /code/*.rpl — 1 content per RPX/RPL, sorted deterministically
    apply_per_file_rule(root, &mut contents, code_unhashed, |p| {
        p.starts_with("/code/") && has_ext_ci(p, &["rpx", "rpl"])
    });
    // 10: /code/preload.txt
    apply_grouped_rule(root, &mut contents, code_preload, max_content_length, |p| {
        p == "/code/preload.txt"
    });
    // 11: /code/{fw.img,fw.tmd,htk.bin,rvlt.tik,rvlt.tmd} — own content each if present
    for special in [
        "/code/fw.img",
        "/code/fw.tmd",
        "/code/htk.bin",
        "/code/rvlt.tik",
        "/code/rvlt.tmd",
    ] {
        apply_grouped_rule(root, &mut contents, code_unhashed, max_content_length, |p| {
            p == special
        });
    }
    // 12: /content/** — grouped & split before exceeding max_content_length raw bytes
    apply_grouped_rule(root, &mut contents, content_hashed, max_content_length, |p| {
        p.starts_with("/content/")
    });

    verify_all_assigned(root)?;
    Ok(contents)
}

struct GroupedRuleState {
    first_id: Option<u32>,
    cur_id: u32,
    cur_size: u64,
    max_content_length: u64,
}

fn apply_grouped_rule<F>(
    root: &mut DirNode,
    contents: &mut Vec<ContentPlan>,
    details: ContentDetails,
    max_content_length: u64,
    matcher: F,
) where
    F: Fn(&str) -> bool,
{
    let mut state = GroupedRuleState {
        first_id: None,
        cur_id: 0,
        cur_size: 0,
        max_content_length,
    };
    apply_grouped_rule_rec(root, true, contents, details, &matcher, &mut state);
}

fn apply_grouped_rule_rec<F>(
    dir: &mut DirNode,
    is_root: bool,
    contents: &mut Vec<ContentPlan>,
    details: ContentDetails,
    matcher: &F,
    state: &mut GroupedRuleState,
) -> bool
where
    F: Fn(&str) -> bool,
{
    let mut matched_here = false;

    for file in &mut dir.files {
        if matcher(&file.rel_path) {
            let aligned = align_up_u64(file.size, FILE_ALIGN);
            match state.first_id {
                None => {
                    let cid = push_new_content(contents, details);
                    state.first_id = Some(cid);
                    state.cur_id = cid;
                    state.cur_size = aligned;
                }
                Some(_) => {
                    if state.cur_size > 0
                        && state.cur_size.saturating_add(aligned) > state.max_content_length
                    {
                        let cid = push_new_content(contents, details);
                        state.cur_id = cid;
                        state.cur_size = aligned;
                    } else {
                        state.cur_size = state.cur_size.saturating_add(aligned);
                    }
                }
            }
            file.content_id = Some(state.cur_id);
            file.flags = details.entries_flags;
            matched_here = true;
        }
    }

    for sub in &mut dir.subdirs {
        if apply_grouped_rule_rec(sub, false, contents, details, matcher, state) {
            matched_here = true;
        }
    }

    if matched_here && !is_root {
        if let Some(first_id) = state.first_id {
            dir.content_id = Some(first_id);
            dir.flags = details.entries_flags;
        }
    }

    matched_here
}

fn apply_per_file_rule<F>(
    root: &mut DirNode,
    contents: &mut Vec<ContentPlan>,
    details: ContentDetails,
    matcher: F,
) where
    F: Fn(&str) -> bool,
{
    let _ = apply_per_file_rule_rec(root, true, contents, details, &matcher);
}

fn apply_per_file_rule_rec<F>(
    dir: &mut DirNode,
    is_root: bool,
    contents: &mut Vec<ContentPlan>,
    details: ContentDetails,
    matcher: &F,
) -> Option<u32>
where
    F: Fn(&str) -> bool,
{
    let mut last_cid: Option<u32> = None;

    for file in &mut dir.files {
        if matcher(&file.rel_path) {
            let cid = push_new_content(contents, details);
            file.content_id = Some(cid);
            file.flags = details.entries_flags;
            last_cid = Some(cid);
        }
    }

    for sub in &mut dir.subdirs {
        if let Some(sub_cid) = apply_per_file_rule_rec(sub, false, contents, details, matcher) {
            last_cid = Some(sub_cid);
        }
    }

    if !is_root {
        if let Some(cid) = last_cid {
            dir.content_id = Some(cid);
            dir.flags = details.entries_flags;
        }
    }

    last_cid
}

fn verify_all_assigned(dir: &DirNode) -> Result<(), String> {
    if dir.content_id.is_none() {
        return Err(format!(
            "Directory {} was not assigned to any WUP content",
            dir.rel_path
        ));
    }
    for file in &dir.files {
        if file.content_id.is_none() {
            return Err(format!(
                "Unrecognized file {} does not match any Wii U WUP content rule",
                file.rel_path
            ));
        }
    }
    for sub in &dir.subdirs {
        verify_all_assigned(sub)?;
    }
    Ok(())
}

fn assign_file_offsets_and_lists(
    root: &mut DirNode,
    contents: &mut [ContentPlan],
) -> Result<(), String> {
    let mut cur_offsets = vec![0u64; contents.len()];
    assign_offsets_rec(root, contents, &mut cur_offsets)
}

fn assign_offsets_rec(
    dir: &mut DirNode,
    contents: &mut [ContentPlan],
    cur_offsets: &mut [u64],
) -> Result<(), String> {
    for file in &mut dir.files {
        let cid = file.content_id.ok_or_else(|| {
            format!("Internal error: unassigned content for {}", file.rel_path)
        })? as usize;
        let off = cur_offsets[cid];
        if (off >> 5) > u32::MAX as u64 {
            return Err(format!(
                "File offset 0x{off:x} for {} overflows 32-bit FST offset field",
                file.rel_path
            ));
        }
        file.file_offset = off;
        let aligned = align_up_u64(file.size, FILE_ALIGN);
        cur_offsets[cid] = off.checked_add(aligned).ok_or_else(|| {
            format!("Content {cid:08x} offset overflow at {}", file.rel_path)
        })?;
        contents[cid].files.push(ContentFileRef {
            abs_path: file.abs_path.clone(),
            size: file.size,
            expected_offset: off,
        });
    }
    for sub in &mut dir.subdirs {
        assign_offsets_rec(sub, contents, cur_offsets)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Zero-Temp-File Streaming Content Encryption (`0x2001` & `0x2003`)
// ---------------------------------------------------------------------------

struct ConcatFileReader<'a> {
    files: &'a [ContentFileRef],
    cancel: Option<&'a AtomicBool>,
    idx: usize,
    cur_file: Option<File>,
    bytes_left_in_file: u64,
    pad_left: usize,
    stream_pos: u64,
}

impl<'a> ConcatFileReader<'a> {
    fn new(files: &'a [ContentFileRef], cancel: Option<&'a AtomicBool>) -> Self {
        Self {
            files,
            cancel,
            idx: 0,
            cur_file: None,
            bytes_left_in_file: 0,
            pad_left: 0,
            stream_pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.cur_file.is_none() && self.pad_left == 0 && self.idx >= self.files.len()
    }

    /// Fill `buf` from the virtual 32-byte-aligned concatenated stream, zero-padding the tail
    /// once the stream reaches EOF. Returns how many stream bytes were actually read.
    fn read_padded_chunk(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        let mut written = 0usize;

        while written < buf.len() {
            if self.pad_left > 0 {
                let take = self.pad_left.min(buf.len() - written);
                buf[written..written + take].fill(0);
                written += take;
                self.pad_left -= take;
                self.stream_pos += take as u64;
                continue;
            }

            if let Some(ref mut f) = self.cur_file {
                let want = (buf.len() - written).min(self.bytes_left_in_file as usize);
                if want > 0 {
                    let n = read_retry_interrupted(f, &mut buf[written..written + want]).map_err(
                        |e| {
                            format!(
                                "Failed reading source file {}: {e}",
                                self.files[self.idx - 1].abs_path.display()
                            )
                        },
                    )?;
                    if n == 0 {
                        return Err(format!(
                            "Unexpected EOF while reading {}",
                            self.files[self.idx - 1].abs_path.display()
                        ));
                    }
                    written += n;
                    self.bytes_left_in_file -= n as u64;
                    self.stream_pos += n as u64;
                }
                if self.bytes_left_in_file == 0 {
                    self.cur_file = None;
                    let file_size = self.files[self.idx - 1].size;
                    self.pad_left = (align_up_u64(file_size, FILE_ALIGN) - file_size) as usize;
                }
                continue;
            }

            if self.idx >= self.files.len() {
                break;
            }

            let fref = &self.files[self.idx];
            if self.stream_pos != fref.expected_offset {
                return Err(format!(
                    "Internal stream alignment mismatch for {}: stream_pos=0x{:x}, expected=0x{:x}",
                    fref.abs_path.display(),
                    self.stream_pos,
                    fref.expected_offset
                ));
            }
            self.idx += 1;

            if fref.size == 0 {
                continue;
            }

            let file = retry_transient_io(self.cancel, || File::open(&fref.abs_path)).map_err(
                |e| format!("Failed opening source file {}: {e}", fref.abs_path.display()),
            )?;
            self.cur_file = Some(file);
            self.bytes_left_in_file = fref.size;
        }

        // Drain any trailing 0-byte files positioned right at the current block/sector boundary
        // (e.g., when a preceding file ended exactly on a 0xFC00 or 0x8000 boundary).
        while self.cur_file.is_none() && self.pad_left == 0 && self.idx < self.files.len() {
            let fref = &self.files[self.idx];
            if fref.size != 0 {
                break;
            }
            if self.stream_pos != fref.expected_offset {
                return Err(format!(
                    "Internal stream alignment mismatch for {}: stream_pos=0x{:x}, expected=0x{:x}",
                    fref.abs_path.display(),
                    self.stream_pos,
                    fref.expected_offset
                ));
            }
            self.idx += 1;
        }

        if written < buf.len() {
            buf[written..].fill(0);
        }
        Ok(written)
    }
}

#[allow(clippy::too_many_arguments)]
fn pack_unhashed_content(
    content: &ContentPlan,
    app_path: &Path,
    cancel: &AtomicBool,
    done_work: &mut u64,
    last_reported: &mut u64,
    total_work: u64,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(u64, [u8; 20]), String> {
    let raw_len = content.raw_stream_len();
    let padded_len = align_up_u64(raw_len, CONTENT_SECTOR).max(CONTENT_SECTOR);
    if padded_len > u32::MAX as u64 {
        return Err(format!(
            "Unhashed content {:08x}.app padded size ({padded_len} bytes) exceeds 4 GiB",
            content.id
        ));
    }

    let label = format!("{:08x}.app", content.id);
    let progress_label = format!("pack:{label}");
    let mut reader = ConcatFileReader::new(&content.files, Some(cancel));
    let out_file = retry_transient_io(Some(cancel), || File::create(app_path))
        .map_err(|e| format!("Failed creating {}: {e}", app_path.display()))?;
    let mut writer = BufWriter::with_capacity(1024 * 1024, out_file);

    let mut iv = [0u8; 16];
    iv[..2].copy_from_slice(&content.index.to_be_bytes());
    let mut cipher = AesCbcEnc::new((&CONTENT_KEY).into(), (&iv).into());
    let mut sha1 = Sha1::new();

    let mut chunk = vec![0u8; CONTENT_SECTOR as usize];
    let mut remaining = padded_len;
    while remaining > 0 {
        check_cancel(cancel)?;
        let _ = reader.read_padded_chunk(&mut chunk)?;
        sha1.update(&chunk);
        encrypt_cbc_in_place(&mut cipher, &mut chunk);
        writer
            .write_all(&chunk)
            .map_err(|e| format!("Failed writing {label}: {e}"))?;
        remaining -= CONTENT_SECTOR;
        *done_work = done_work.saturating_add(CONTENT_SECTOR);
        if done_work.saturating_sub(*last_reported) >= PROGRESS_STEP_BYTES {
            *last_reported = *done_work;
            on_progress((*done_work).min(total_work), total_work, &progress_label);
        }
    }

    if !reader.is_eof() {
        return Err(format!("Internal error: trailing data left in {label}"));
    }

    writer
        .flush()
        .map_err(|e| format!("Failed flushing {label}: {e}"))?;
    let inner = writer
        .into_inner()
        .map_err(|e| format!("Failed finalizing {label}: {e}"))?;
    inner
        .sync_all()
        .map_err(|e| format!("Failed syncing {label}: {e}"))?;

    let digest: [u8; 20] = sha1.finalize().into();
    Ok((padded_len, digest))
}

fn build_parent_hash_level(children: &[[u8; 20]]) -> Vec<[u8; 20]> {
    let parent_count = children.len().div_ceil(16).max(1);
    let mut parents = Vec::with_capacity(parent_count);
    let mut block_buf = [0u8; 16 * 20];
    for group_idx in 0..parent_count {
        block_buf.fill(0);
        let start = group_idx * 16;
        let end = (start + 16).min(children.len());
        for (slot, hash) in children[start..end].iter().enumerate() {
            block_buf[slot * 20..(slot + 1) * 20].copy_from_slice(hash);
        }
        parents.push(Sha1::digest(block_buf).into());
    }
    parents
}

struct HashedContentPass1 {
    block_count: usize,
    enc_size: u64,
    tmd_hash: [u8; 20],
    h0: Vec<[u8; 20]>,
    h1: Vec<[u8; 20]>,
    h2: Vec<[u8; 20]>,
}

#[allow(clippy::too_many_arguments)]
fn pack_hashed_content_pass1(
    content: &ContentPlan,
    h3_path: &Path,
    cancel: &AtomicBool,
    done_work: &mut u64,
    last_reported: &mut u64,
    total_bytes: u64,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<HashedContentPass1, String> {
    let raw_len = content.raw_stream_len();
    let block_count = raw_len.div_ceil(HASH_DATA_SIZE as u64).max(1);
    let enc_size = block_count
        .checked_mul(HASH_BLOCK_SIZE as u64)
        .ok_or_else(|| format!("Hashed content {:08x}.app size overflow", content.id))?;
    if enc_size > u32::MAX as u64 {
        return Err(format!(
            "Hashed content {:08x}.app encrypted size ({enc_size} bytes) exceeds 4 GiB",
            content.id
        ));
    }
    let block_count_usize = block_count as usize;
    let label_hash = format!("hash:{:08x}.h3", content.id);
    let label_app = format!("{:08x}.app", content.id);

    // Pass 1: Stream source files in 0xFC00 blocks to compute all H0 hashes.
    let mut h0: Vec<[u8; 20]> = Vec::with_capacity(block_count_usize);
    let mut data_buf = vec![0u8; HASH_DATA_SIZE];
    {
        let mut reader = ConcatFileReader::new(&content.files, Some(cancel));
        for _ in 0..block_count_usize {
            check_cancel(cancel)?;
            let _ = reader.read_padded_chunk(&mut data_buf)?;
            h0.push(Sha1::digest(&data_buf).into());
            *done_work = done_work.saturating_add(HASH_DATA_SIZE as u64);
            if done_work.saturating_sub(*last_reported) >= PROGRESS_STEP_BYTES {
                *last_reported = *done_work;
                on_progress((*done_work).min(total_bytes), total_bytes, &label_hash);
            }
        }
        if !reader.is_eof() {
            return Err(format!(
                "Internal error: trailing data left in Pass 1 of {label_app}"
            ));
        }
    }

    // Build H1, H2, H3 with exact div_ceil sizing (h3.len() == block_count.div_ceil(4096)).
    let h1 = build_parent_hash_level(&h0);
    let h2 = build_parent_hash_level(&h1);
    let h3 = build_parent_hash_level(&h2);
    debug_assert_eq!(h3.len(), block_count_usize.div_ceil(4096));

    let mut h3_bytes = Vec::with_capacity(h3.len() * 20);
    for hash in &h3 {
        h3_bytes.extend_from_slice(hash);
    }
    write_all_synced(h3_path, &h3_bytes, Some(cancel))?;
    let tmd_hash: [u8; 20] = Sha1::digest(&h3_bytes).into();

    Ok(HashedContentPass1 {
        block_count: block_count_usize,
        enc_size,
        tmd_hash,
        h0,
        h1,
        h2,
    })
}

#[allow(clippy::too_many_arguments)]
fn pack_hashed_content_pass2(
    content: &ContentPlan,
    app_path: &Path,
    pass1: HashedContentPass1,
    cancel: &AtomicBool,
    done_work: &mut u64,
    last_reported: &mut u64,
    total_bytes: u64,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(u64, [u8; 20]), String> {
    let HashedContentPass1 {
        block_count: block_count_usize,
        enc_size,
        tmd_hash,
        h0,
        h1,
        h2,
    } = pass1;
    let label_app = format!("{:08x}.app", content.id);
    let progress_label = format!("pack:{label_app}");

    // Pass 2: Re-stream source files in 0xFC00 blocks, encrypt 0x400 hash header + 0xFC00 data.
    let out_file = retry_transient_io(Some(cancel), || File::create(app_path))
        .map_err(|e| format!("Failed creating {}: {e}", app_path.display()))?;
    let mut writer = BufWriter::with_capacity(1024 * 1024, out_file);
    let mut block_out = vec![0u8; HASH_BLOCK_SIZE];
    let mut reader = ConcatFileReader::new(&content.files, Some(cancel));

    for b in 0..block_count_usize {
        check_cancel(cancel)?;
        let (header, data) = block_out.split_at_mut(HASH_HEADER_SIZE);
        header.fill(0);

        let h0_start = (b / 16) * 16;
        for (slot, hash) in h0[h0_start..(h0_start + 16).min(h0.len())].iter().enumerate() {
            header[slot * 20..(slot + 1) * 20].copy_from_slice(hash);
        }

        let h1_start = (b / 256) * 16;
        for (slot, hash) in h1[h1_start..(h1_start + 16).min(h1.len())].iter().enumerate() {
            let off = 0x140 + slot * 20;
            header[off..off + 20].copy_from_slice(hash);
        }

        let h2_start = (b / 4096) * 16;
        for (slot, hash) in h2[h2_start..(h2_start + 16).min(h2.len())].iter().enumerate() {
            let off = 0x280 + slot * 20;
            header[off..off + 20].copy_from_slice(hash);
        }

        // For index < 256, encrypting the unmodified hash header with IV = [0; 16] is
        // algebraically byte-identical to NUSPacker's (header[1] ^= index_lo) + IV=[0,index_lo,0..0]
        // and directly matches Cafe OS and crate::decrypt.
        let mut hdr_cipher = AesCbcEnc::new((&CONTENT_KEY).into(), (&[0u8; 16]).into());
        encrypt_cbc_in_place(&mut hdr_cipher, header);

        let _ = reader.read_padded_chunk(data)?;
        let data_iv: [u8; 16] = h0[b][..16].try_into().unwrap();
        let mut data_cipher = AesCbcEnc::new((&CONTENT_KEY).into(), (&data_iv).into());
        encrypt_cbc_in_place(&mut data_cipher, data);

        writer
            .write_all(&block_out)
            .map_err(|e| format!("Failed writing {label_app}: {e}"))?;

        *done_work = done_work.saturating_add(HASH_DATA_SIZE as u64);
        if done_work.saturating_sub(*last_reported) >= PROGRESS_STEP_BYTES {
            *last_reported = *done_work;
            on_progress((*done_work).min(total_bytes), total_bytes, &progress_label);
        }
    }

    if !reader.is_eof() {
        return Err(format!(
            "Internal error: trailing data left in Pass 2 of {label_app}"
        ));
    }

    writer
        .flush()
        .map_err(|e| format!("Failed flushing {label_app}: {e}"))?;
    let inner = writer
        .into_inner()
        .map_err(|e| format!("Failed finalizing {label_app}: {e}"))?;
    inner
        .sync_all()
        .map_err(|e| format!("Failed syncing {label_app}: {e}"))?;

    Ok((enc_size, tmd_hash))
}

// ---------------------------------------------------------------------------
// FST (`00000000.app`), `title.tmd`, `title.tik`, `title.cert` Builders
// ---------------------------------------------------------------------------

fn build_fst_bytes(root: &DirNode, contents: &[ContentPlan]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(MAX_FST_APP_BYTES);

    // 0x00..0x20: FST Header
    out.extend_from_slice(b"FST\0");
    out.extend_from_slice(&0x20u32.to_be_bytes());
    out.extend_from_slice(&(contents.len() as u32).to_be_bytes());
    out.extend_from_slice(&[0u8; 0x14]);

    // 0x20..0x20 + contents.len()*0x20: Section Headers
    let mut content_offset: u64 = 0;
    for content in contents {
        let mut sec = [0u8; 0x20];
        let off_written = u32::try_from(content_offset)
            .map_err(|_| "FST section content_offset overflow".to_string())?;
        let (size_written, unk, next_offset) = if content.is_fst {
            // NUSPacker emits size_written=0, unk=0, and advances running offset by +2 for <= 32 KiB FST.
            (0u32, 0u8, content_offset + 2)
        } else {
            let sectors = content.enc_size / CONTENT_SECTOR;
            let sz_w = if content.hashed {
                sectors.saturating_sub(((sectors / 64) + 1) * 2)
            } else {
                sectors
            };
            let sz_u32 = u32::try_from(sz_w)
                .map_err(|_| "FST section size_written overflow".to_string())?;
            let unk_b = if content.hashed { 2u8 } else { 1u8 };
            (sz_u32, unk_b, content_offset + sectors)
        };

        sec[0x00..0x04].copy_from_slice(&off_written.to_be_bytes());
        sec[0x04..0x08].copy_from_slice(&size_written.to_be_bytes());
        sec[0x08..0x10].copy_from_slice(&content.owner_tid.to_be_bytes());
        sec[0x10..0x14].copy_from_slice(&(content.group_id as u32).to_be_bytes());
        sec[0x14] = unk;
        out.extend_from_slice(&sec);
        content_offset = next_offset;
    }

    // FST Entries + String Table (pre-order DFS: sorted files before sorted subdirs)
    let mut entries: Vec<[u8; 16]> = Vec::new();
    let mut strings: Vec<u8> = vec![0u8]; // Root has empty name at offset 0.

    // Placeholder root entry [0]
    entries.push([0u8; 16]);
    for file in &root.files {
        push_fst_file_entry(file, &mut entries, &mut strings)?;
    }
    for sub in &root.subdirs {
        push_fst_dir_rec(sub, 0, &mut entries, &mut strings)?;
    }

    let total_entries = entries.len() as u32;
    entries[0][0] = 0x01;
    entries[0][8..12].copy_from_slice(&total_entries.to_be_bytes());

    for entry in &entries {
        out.extend_from_slice(entry);
    }
    out.extend_from_slice(&strings);

    let padded = align_up_usize(out.len(), CONTENT_SECTOR as usize).max(CONTENT_SECTOR as usize);
    out.resize(padded, 0);
    Ok(out)
}

fn push_fst_name(name: &str, strings: &mut Vec<u8>) -> Result<u32, String> {
    let off = strings.len();
    if off > 0x00FF_FFFF {
        return Err("FST string table offset exceeds 24-bit limit".to_string());
    }
    strings.extend_from_slice(name.as_bytes());
    strings.push(0);
    Ok(off as u32)
}

fn push_fst_file_entry(
    file: &FileNode,
    entries: &mut Vec<[u8; 16]>,
    strings: &mut Vec<u8>,
) -> Result<(), String> {
    let name_off = push_fst_name(&file.name, strings)?;
    let cid = file.content_id.ok_or_else(|| {
        format!("Missing content ID for FST file {}", file.rel_path)
    })? as u16;

    let mut row = [0u8; 16];
    row[0] = 0x00;
    row[1] = ((name_off >> 16) & 0xFF) as u8;
    row[2] = ((name_off >> 8) & 0xFF) as u8;
    row[3] = (name_off & 0xFF) as u8;
    row[4..8].copy_from_slice(&((file.file_offset >> 5) as u32).to_be_bytes());
    row[8..12].copy_from_slice(&(file.size as u32).to_be_bytes());
    row[12..14].copy_from_slice(&file.flags.to_be_bytes());
    row[14..16].copy_from_slice(&cid.to_be_bytes());
    entries.push(row);
    Ok(())
}

fn push_fst_dir_rec(
    dir: &DirNode,
    parent_idx: u32,
    entries: &mut Vec<[u8; 16]>,
    strings: &mut Vec<u8>,
) -> Result<(), String> {
    let my_idx = entries.len();
    let name_off = push_fst_name(&dir.name, strings)?;
    let cid = dir.content_id.ok_or_else(|| {
        format!("Missing content ID for FST directory {}", dir.rel_path)
    })? as u16;

    let mut row = [0u8; 16];
    row[0] = 0x01;
    row[1] = ((name_off >> 16) & 0xFF) as u8;
    row[2] = ((name_off >> 8) & 0xFF) as u8;
    row[3] = (name_off & 0xFF) as u8;
    row[4..8].copy_from_slice(&parent_idx.to_be_bytes());
    // row[8..12] (next_offset) filled after visiting all children
    row[12..14].copy_from_slice(&dir.flags.to_be_bytes());
    row[14..16].copy_from_slice(&cid.to_be_bytes());
    entries.push(row);

    for file in &dir.files {
        push_fst_file_entry(file, entries, strings)?;
    }
    for sub in &dir.subdirs {
        push_fst_dir_rec(sub, my_idx as u32, entries, strings)?;
    }

    let next_idx = entries.len() as u32;
    entries[my_idx][8..12].copy_from_slice(&next_idx.to_be_bytes());
    Ok(())
}

fn build_tmd_bytes(app_info: &AppXmlInfo, contents: &[ContentPlan]) -> Vec<u8> {
    let total_len = TMD_HEADER_AND_INFO_SIZE + contents.len() * TMD_RECORD_SIZE;
    let mut tmd = vec![0u8; total_len];

    // 0x000: RSA-2048 SHA-256 signature type
    tmd[0x000..0x004].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    // 0x140: Issuer
    let issuer = b"Root-CA00000003-CP0000000b";
    tmd[0x140..0x140 + issuer.len()].copy_from_slice(issuer);
    // 0x180: Version 1
    tmd[0x180] = 0x01;
    // 0x184: OS version
    tmd[0x184..0x18C].copy_from_slice(&app_info.os_version.to_be_bytes());
    // 0x18C: Title ID
    tmd[0x18C..0x194].copy_from_slice(&app_info.title_id.to_be_bytes());
    // 0x194: Title Type (0x00000100)
    tmd[0x194..0x198].copy_from_slice(&0x0000_0100u32.to_be_bytes());
    // 0x198: Group ID (lower 16 bits of app.xml group_id)
    tmd[0x198..0x19A].copy_from_slice(&((app_info.group_id & 0xFFFF) as u16).to_be_bytes());
    // 0x19A: App Type
    tmd[0x19A..0x19E].copy_from_slice(&app_info.app_type.to_be_bytes());
    // 0x1DC: Title Version
    tmd[0x1DC..0x1DE].copy_from_slice(&app_info.title_version.to_be_bytes());
    // 0x1DE: Content Count
    let count_u16 = contents.len() as u16;
    tmd[0x1DE..0x1E0].copy_from_slice(&count_u16.to_be_bytes());

    // 0xB04..: Content Records (48 bytes each)
    for (i, content) in contents.iter().enumerate() {
        let off = TMD_HEADER_AND_INFO_SIZE + i * TMD_RECORD_SIZE;
        let typ = if content.hashed {
            TYPE_HASHED
        } else {
            TYPE_UNHASHED
        };
        tmd[off..off + 4].copy_from_slice(&content.id.to_be_bytes());
        tmd[off + 4..off + 6].copy_from_slice(&content.index.to_be_bytes());
        tmd[off + 6..off + 8].copy_from_slice(&typ.to_be_bytes());
        tmd[off + 8..off + 16].copy_from_slice(&content.enc_size.to_be_bytes());
        tmd[off + 16..off + 36].copy_from_slice(&content.tmd_hash);
    }

    // 0x204..0x228: ContentInfo entry 0 covers all content records
    let records_sha256 = Sha256::digest(&tmd[TMD_HEADER_AND_INFO_SIZE..]);
    tmd[0x204..0x206].copy_from_slice(&0u16.to_be_bytes());
    tmd[0x206..0x208].copy_from_slice(&count_u16.to_be_bytes());
    tmd[0x208..0x228].copy_from_slice(&records_sha256);

    // 0x1E4..0x204: SHA-256 of the entire 64-entry ContentInfo table (0x204..0xB04)
    let info_sha256 = Sha256::digest(&tmd[0x204..TMD_HEADER_AND_INFO_SIZE]);
    tmd[0x1E4..0x204].copy_from_slice(&info_sha256);

    tmd
}

fn build_ticket_bytes(title_id: u64, common_key: &[u8; 16]) -> [u8; TICKET_SIZE] {
    const TICKET_V1_FOOTER: [u8; 48] = [
        0x00, 0x01, 0x00, 0x14, 0x00, 0x00, 0x00, 0xAC,
        0x00, 0x00, 0x00, 0x14, 0x00, 0x01, 0x00, 0x14,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x28,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x84,
        0x00, 0x00, 0x00, 0x84, 0x00, 0x03, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x01,
    ];

    let mut tik = [0u8; TICKET_SIZE];
    let mut rng = rand::thread_rng();

    // 0x000..0x004: Signature type RSA-2048 SHA-256
    tik[0x000..0x004].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    // 0x004..0x104: Random signature
    rng.fill_bytes(&mut tik[0x004..0x104]);
    // 0x140..0x15A: Issuer
    let issuer = b"Root-CA00000003-XS0000000c";
    tik[0x140..0x140 + issuer.len()].copy_from_slice(issuer);
    // 0x1BC..0x1BF: Ticket version 1, CA CRL 0, Signer CRL 0
    tik[0x1BC..0x1BF].copy_from_slice(&[0x01, 0x00, 0x00]);

    // 0x1BF..0x1CF: AES-128-CBC(common_key, title_id_be || [0; 8], CONTENT_KEY)
    let mut iv = [0u8; 16];
    iv[..8].copy_from_slice(&title_id.to_be_bytes());
    let mut enc_key = CONTENT_KEY;
    let mut enc = AesCbcEnc::new(common_key.into(), (&iv).into());
    enc.encrypt_block_mut((&mut enc_key).into());
    tik[0x1BF..0x1CF].copy_from_slice(&enc_key);

    // 0x1CF..0x1D2: Reserved/prefix bytes
    tik[0x1CF..0x1D2].copy_from_slice(&[0x00, 0x00, 0x05]);
    // 0x1D2..0x1D8: Random ticket ID bytes
    rng.fill_bytes(&mut tik[0x1D2..0x1D8]);
    // 0x1DC..0x1E4: Title ID (big-endian)
    tik[0x1DC..0x1E4].copy_from_slice(&title_id.to_be_bytes());
    // 0x1E4..0x1F4: Access/license header bytes
    tik[0x1E4..0x1F4].copy_from_slice(&[
        0x00, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05,
    ]);
    // 0x2A4..0x2D4: Exact v1 section footer
    tik[0x2A4..0x2D4].copy_from_slice(&TICKET_V1_FOOTER);

    tik
}

fn build_title_cert() -> [u8; CERT_SIZE] {
    let mut cert = [0u8; CERT_SIZE];
    cert[0x000..0x004].copy_from_slice(&0x0001_0003u32.to_be_bytes());
    cert[0x400..0x404].copy_from_slice(&0x0001_0004u32.to_be_bytes());
    cert[0x700..0x704].copy_from_slice(&0x0001_0004u32.to_be_bytes());

    cert[0x240..0x244].copy_from_slice(b"Root");
    cert[0x280..0x28E].copy_from_slice(b"\x00\x00\x00\x01CA00000003");

    cert[0x540..0x54F].copy_from_slice(b"Root-CA00000003");
    cert[0x580..0x58E].copy_from_slice(b"\x00\x00\x00\x01CP0000000b");

    cert[0x840..0x84F].copy_from_slice(b"Root-CA00000003");
    cert[0x880..0x88E].copy_from_slice(b"\x00\x00\x00\x01XS0000000c");

    cert
}

// ---------------------------------------------------------------------------
// Independent Streaming Cryptographic Verifier
// ---------------------------------------------------------------------------

fn resolve_content_path(wup_dir: &Path, cid: u32, ext: &str) -> Result<PathBuf, String> {
    let lower = wup_dir.join(format!("{cid:08x}.{ext}"));
    if lower.is_file() {
        return Ok(lower);
    }
    let upper = wup_dir.join(format!("{cid:08X}.{ext}"));
    if upper.is_file() {
        return Ok(upper);
    }
    Err(format!("Missing WUP content file {cid:08x}.{ext}"))
}

fn parse_and_validate_fst(
    fst: &[u8],
    records: &[TmdRecord],
) -> Result<Vec<Vec<VerifiedFstFile>>, String> {
    if fst.len() < 32
        || &fst[..4] != b"FST\0"
        || u32_be(fst, 4) != 0x20
        || u32_be(fst, 8) as usize != records.len()
    {
        return Err("Invalid decrypted FST header (wrong Common Key or corrupt FST)".to_string());
    }

    let base = 0x20 + records.len() * 0x20;
    if base + 16 > fst.len() {
        return Err("Truncated FST root entry".to_string());
    }
    if fst[base] != 0x01 {
        return Err(format!(
            "Invalid FST root entry type 0x{:02x} (expected 0x01 directory)",
            fst[base]
        ));
    }
    let count = u32_be(fst, base + 8) as usize;
    if count == 0 || count > 200_000 || base + count * 16 > fst.len() {
        return Err(format!("Invalid FST entry count {count}"));
    }

    let strings = &fst[base + count * 16..];
    let mut stack: Vec<(usize, PathBuf, String)> = vec![(count, PathBuf::new(), String::new())];
    let mut files: Vec<Vec<VerifiedFstFile>> = (0..records.len()).map(|_| Vec::new()).collect();

    for i in 1..count {
        while i >= stack.last().unwrap().0 {
            stack.pop();
        }
        let row = &fst[base + i * 16..base + (i + 1) * 16];
        let name_off = (u32_be(row, 0) & 0x00FF_FFFF) as usize;
        let tail = strings
            .get(name_off..)
            .ok_or_else(|| format!("FST string offset out of bounds at entry {i}"))?;
        let end = tail
            .iter()
            .take(256)
            .position(|b| *b == 0)
            .ok_or_else(|| format!("Unterminated or oversized FST filename at entry {i}"))?;
        let name = std::str::from_utf8(&tail[..end])
            .map_err(|_| format!("Non-UTF-8 FST filename at entry {i}"))?;
        validate_fst_name(name)?;

        let (limit, ref dir_path, ref dir_posix) = *stack.last().unwrap();
        let entry_path = dir_path.join(name);
        let entry_posix = if dir_posix.is_empty() {
            name.to_string()
        } else {
            format!("{dir_posix}/{name}")
        };
        let length = u32_be(row, 8);

        if row[0] == 1 {
            if (length as usize) <= i || (length as usize) > limit || stack.len() >= MAX_FST_DEPTH {
                return Err(format!("Invalid FST directory bounds at entry {i} ({entry_posix})"));
            }
            stack.push((length as usize, entry_path, entry_posix));
        } else {
            let cid = u16::from_be_bytes([row[14], row[15]]) as usize;
            if row[0] != 0 || cid == 0 || cid >= records.len() {
                return Err(format!(
                    "Invalid FST file entry {i} ({entry_posix}): kind=0x{:02x}, cid={cid}",
                    row[0]
                ));
            }
            let offset = (u32_be(row, 4) as u64) << 5;
            let len = length as u64;
            let max_plain = if records[cid].hashed {
                (records[cid].size / HASH_BLOCK_SIZE as u64) * HASH_DATA_SIZE as u64
            } else {
                records[cid].size
            };
            if offset.saturating_add(len) > max_plain {
                return Err(format!(
                    "FST file {entry_posix} range [0x{offset:x}..0x{:x}) exceeds content {cid:08x}",
                    offset.saturating_add(len)
                ));
            }
            files[cid].push(VerifiedFstFile {
                rel_path: entry_path,
                rel_posix: entry_posix,
                offset,
                len,
            });
        }
    }

    for (cid, list) in files.iter_mut().enumerate() {
        list.sort_by_key(|f| (f.offset, f.len));
        let mut prev_end = 0u64;
        for f in list.iter() {
            if f.offset < prev_end {
                return Err(format!(
                    "Overlapping FST file ranges in content {cid:08x} at {}",
                    f.rel_posix
                ));
            }
            prev_end = f.offset + f.len;
        }
    }

    Ok(files)
}

struct StreamingByteMatcher<'a> {
    expected_root: &'a Path,
    files: &'a [VerifiedFstFile],
    cancel: &'a AtomicBool,
    cur_file: Option<File>,
    cur_buf: Vec<u8>,
    pos: u64,
}

impl<'a> StreamingByteMatcher<'a> {
    fn new(expected_root: &'a Path, files: &'a [VerifiedFstFile], cancel: &'a AtomicBool) -> Self {
        Self {
            expected_root,
            files,
            cancel,
            cur_file: None,
            cur_buf: vec![0u8; HASH_DATA_SIZE],
            pos: 0,
        }
    }

    fn feed(&mut self, data: &[u8]) -> Result<(), String> {
        let end = self.pos + data.len() as u64;
        while let Some(file) = self.files.first() {
            if file.offset > end || (file.offset == end && file.len > 0) {
                break;
            }
            if self.cur_file.is_none() {
                if file.offset < self.pos {
                    return Err(format!(
                        "Overlapping FST offset while verifying {}",
                        file.rel_posix
                    ));
                }
                let expected_path = self.expected_root.join(&file.rel_path);
                let meta = fs::metadata(&expected_path).map_err(|_| {
                    format!("Expected source file missing: {}", file.rel_posix)
                })?;
                if !meta.is_file() || meta.len() != file.len {
                    return Err(format!(
                        "File size mismatch for {} (FST={}, source={})",
                        file.rel_posix,
                        file.len,
                        meta.len()
                    ));
                }
                let opened = retry_transient_io(Some(self.cancel), || File::open(&expected_path))
                    .map_err(|e| {
                        format!("Failed opening expected source file {}: {e}", file.rel_posix)
                    })?;
                self.cur_file = Some(opened);
            }

            let start = file.offset.saturating_sub(self.pos) as usize;
            let stop = (file.offset + file.len).min(end);
            let slice_len = (stop - self.pos) as usize - start;

            if slice_len > 0 {
                if self.cur_buf.len() < slice_len {
                    self.cur_buf.resize(slice_len, 0);
                }
                let f = self.cur_file.as_mut().unwrap();
                f.read_exact(&mut self.cur_buf[..slice_len]).map_err(|e| {
                    format!("Failed reading expected source {}: {e}", file.rel_posix)
                })?;
                if data[start..start + slice_len] != self.cur_buf[..slice_len] {
                    return Err(format!(
                        "Decrypted WUP bytes differ from source file {}",
                        file.rel_posix
                    ));
                }
            }

            if stop < file.offset + file.len {
                break;
            }
            self.cur_file = None;
            self.files = &self.files[1..];
        }
        self.pos = end;
        Ok(())
    }

    fn finish(self, cid: u32) -> Result<(), String> {
        if !self.files.is_empty() {
            return Err(format!(
                "Incomplete FST file verification in {cid:08x}.app (remaining: {})",
                self.files[0].rel_posix
            ));
        }
        Ok(())
    }
}

fn verify_content_streaming(
    wup_dir: &Path,
    expected_title_dir: &Path,
    rec: &TmdRecord,
    file_list: &[VerifiedFstFile],
    title_key: &[u8; 16],
    cancel: &AtomicBool,
) -> Result<(), String> {
    let app_path = resolve_content_path(wup_dir, rec.cid, "app")?;
    let meta = fs::metadata(&app_path)
        .map_err(|e| format!("Failed stat on {}: {e}", app_path.display()))?;
    if meta.len() != rec.size {
        return Err(format!(
            "{:08x}.app size mismatch ({} bytes, TMD says {})",
            rec.cid,
            meta.len(),
            rec.size
        ));
    }

    let mut reader = retry_transient_io(Some(cancel), || File::open(&app_path))
        .map_err(|e| format!("Failed opening {}: {e}", app_path.display()))?;
    disable_os_read_cache(&reader);
    let mut matcher = StreamingByteMatcher::new(expected_title_dir, file_list, cancel);

    if rec.hashed {
        let block_count = (rec.size / HASH_BLOCK_SIZE as u64) as usize;
        let expected_h3_len = block_count.div_ceil(4096) * 20;
        let h3_path = resolve_content_path(wup_dir, rec.cid, "h3")?;
        let h3 = read_bounded_file(&h3_path, expected_h3_len as u64, Some(cancel))?;
        if h3.len() != expected_h3_len {
            return Err(format!(
                "{:08x}.h3 size mismatch ({} bytes, expected {expected_h3_len})",
                rec.cid,
                h3.len()
            ));
        }
        if Sha1::digest(&h3)[..] != rec.sha1 {
            return Err(format!("{:08x}.h3 SHA-1 mismatch against TMD", rec.cid));
        }

        let mut block_buf = vec![0u8; HASH_BLOCK_SIZE];
        let mut idx_iv = [0u8; 16];
        idx_iv[..2].copy_from_slice(&rec.index.to_be_bytes());

        for b in 0..block_count {
            check_cancel(cancel)?;
            reader.read_exact(&mut block_buf).map_err(|e| {
                format!("Failed reading block {b} of {:08x}.app: {e}", rec.cid)
            })?;
            let (hashes, data) = block_buf.split_at_mut(HASH_HEADER_SIZE);

            // Decrypt with pack_console.py / NUSPacker convention (IV=index, XOR byte 1)
            // which is algebraically identical to Cafe OS IV=[0;16] for index < 256.
            let mut hdr_dec = AesCbcDec::new(title_key.into(), (&idx_iv).into());
            decrypt_cbc_in_place(&mut hdr_dec, hashes);
            hashes[1] ^= (rec.index & 0xFF) as u8;

            let h0_pos = (b % 16) * 20;
            let h1_pos = 0x140 + ((b / 16) % 16) * 20;
            let h2_pos = 0x280 + ((b / 256) % 16) * 20;
            let h3_pos = (b / 4096) * 20;

            let data_iv: [u8; 16] = hashes[h0_pos..h0_pos + 16].try_into().unwrap();
            let mut data_dec = AesCbcDec::new(title_key.into(), (&data_iv).into());
            decrypt_cbc_in_place(&mut data_dec, data);

            if Sha1::digest(&*data)[..] != hashes[h0_pos..h0_pos + 20] {
                return Err(format!("H0 hash mismatch in {:08x}.app block {b}", rec.cid));
            }
            if Sha1::digest(&hashes[0x000..0x140])[..] != hashes[h1_pos..h1_pos + 20] {
                return Err(format!("H1 hash mismatch in {:08x}.app block {b}", rec.cid));
            }
            if Sha1::digest(&hashes[0x140..0x280])[..] != hashes[h2_pos..h2_pos + 20] {
                return Err(format!("H2 hash mismatch in {:08x}.app block {b}", rec.cid));
            }
            if Sha1::digest(&hashes[0x280..0x3C0])[..] != h3[h3_pos..h3_pos + 20] {
                return Err(format!("H3 hash mismatch in {:08x}.app block {b}", rec.cid));
            }

            matcher.feed(data)?;
        }
    } else {
        let mut iv = [0u8; 16];
        iv[..2].copy_from_slice(&rec.index.to_be_bytes());
        let mut dec = AesCbcDec::new(title_key.into(), (&iv).into());
        let mut sha1 = Sha1::new();
        let mut buf = vec![0u8; CONTENT_SECTOR as usize];
        let mut remaining = rec.size;

        while remaining > 0 {
            check_cancel(cancel)?;
            let take = remaining.min(CONTENT_SECTOR) as usize;
            let slice = &mut buf[..take];
            reader.read_exact(slice).map_err(|e| {
                format!("Failed reading {:08x}.app: {e}", rec.cid)
            })?;
            decrypt_cbc_in_place(&mut dec, slice);
            sha1.update(&*slice);
            matcher.feed(slice)?;
            remaining -= take as u64;
        }

        if sha1.finalize()[..] != rec.sha1 {
            return Err(format!(
                "Unhashed content {:08x}.app SHA-1 mismatch against TMD",
                rec.cid
            ));
        }
    }

    // Confirm no unexpected trailing bytes.
    let mut extra = [0u8; 1];
    if read_retry_interrupted(&mut reader, &mut extra)
        .map_err(|e| format!("Failed checking EOF on {:08x}.app: {e}", rec.cid))?
        != 0
    {
        return Err(format!("Trailing extra bytes in {:08x}.app", rec.cid));
    }

    matcher.finish(rec.cid)
}

fn collect_expected_rel_posix_set(title_dir: &Path) -> Result<HashSet<String>, String> {
    let mut out = HashSet::new();
    for top in ["code", "content", "meta"] {
        let dir = title_dir.join(top);
        require_real_dir_no_symlink(&dir, top)?;
        collect_rel_posix_rec(&dir, top, &mut out)?;
    }
    Ok(out)
}

fn collect_rel_posix_rec(
    abs_dir: &Path,
    prefix: &str,
    out: &mut HashSet<String>,
) -> Result<(), String> {
    let rd = fs::read_dir(abs_dir)
        .map_err(|e| format!("Failed reading expected dir {prefix}: {e}"))?;
    for entry_res in rd {
        let entry = entry_res.map_err(|e| format!("Failed reading entry in {prefix}: {e}"))?;
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            return Err(format!("Non-UTF-8 entry in expected dir {prefix}"));
        };
        if is_ignored_os_junk(name) {
            continue;
        }
        let path = entry.path();
        let rel = format!("{prefix}/{name}");
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("Failed stat on expected {rel}: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err(format!("Symlink in expected title dir: {rel}"));
        } else if meta.file_type().is_dir() {
            collect_rel_posix_rec(&path, &rel, out)?;
        } else if meta.file_type().is_file() {
            out.insert(rel);
        }
    }
    Ok(())
}

fn check_fat32_file_size(rel_display: &str, len: u64) -> Result<(), String> {
    if len > u32::MAX as u64 {
        return Err(format!(
            "File {rel_display} ({len} bytes) exceeds 4 GiB FAT32 file size limit (max {} bytes)",
            u32::MAX
        ));
    }
    Ok(())
}

fn collect_copy_files(
    root: &Path,
    rel_prefix: &Path,
    out: &mut Vec<(PathBuf, PathBuf, u64)>,
) -> Result<(), String> {
    let cur_dir = if rel_prefix.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel_prefix)
    };

    let rd = fs::read_dir(&cur_dir)
        .map_err(|e| format!("Failed reading source dir {}: {e}", cur_dir.display()))?;
    let mut seen_lower: HashSet<String> = HashSet::new();
    for entry_res in rd {
        let entry = entry_res.map_err(|e| format!("Failed reading source entry: {e}"))?;
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            return Err(format!(
                "Non-UTF-8 filename in source dir {}",
                cur_dir.display()
            ));
        };
        if is_ignored_os_junk(name) {
            continue;
        }
        validate_fat32_segment(name)?;
        if !seen_lower.insert(name.to_ascii_lowercase()) {
            return Err(format!(
                "Case-insensitive filename collision in {}: {name:?}",
                cur_dir.display()
            ));
        }
        let abs_path = entry.path();
        let rel_path = rel_prefix.join(&os_name);
        let meta = fs::symlink_metadata(&abs_path)
            .map_err(|e| format!("Failed stat on {}: {e}", abs_path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Symlink is not allowed during verified copy: {}",
                abs_path.display()
            ));
        } else if meta.file_type().is_dir() {
            collect_copy_files(root, &rel_path, out)?;
        } else if meta.file_type().is_file() {
            let len = meta.len();
            check_fat32_file_size(&rel_path.to_string_lossy().replace('\\', "/"), len)?;
            out.push((rel_path, abs_path, len));
        } else {
            return Err(format!(
                "Unsupported special filesystem object during verified copy: {}",
                abs_path.display()
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_TITLE_ID: &str = "0005000021AC0001";
    const TEST_COMMON_KEY: [u8; 16] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF,
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
    ];

    fn make_pattern_bytes(len: usize, seed: u8) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let mut x: u32 = (seed as u32).wrapping_mul(0x9E37_79B1) ^ 0xA5A5_5A5A;
        for _ in 0..len {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            out.push((x >> 24) as u8);
        }
        out
    }

    fn build_synthetic_title(root: &Path) {
        let code = root.join("code");
        let meta = root.join("meta");
        let content = root.join("content");
        let exefs = content.join("exefs");
        fs::create_dir_all(&code).unwrap();
        fs::create_dir_all(&meta).unwrap();
        fs::create_dir_all(&exefs).unwrap();

        let app_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<app type="complex" access="777">
  <version type="unsignedInt" length="4">16</version>
  <os_version type="hexBinary" length="8">000500101000400A</os_version>
  <title_id type="hexBinary" length="8">0005000021AC0001</title_id>
  <title_version type="hexBinary" length="2">0000</title_version>
  <sdk_version type="unsignedInt" length="4">21301</sdk_version>
  <app_type type="hexBinary" length="4">80000000</app_type>
  <group_id type="hexBinary" length="4">00010000</group_id>
  <os_mask type="hexBinary" length="32">0000000000000000000000000000000000000000000000000000000000000000</os_mask>
  <common_id type="hexBinary" length="8">0000000000000000</common_id>
</app>
"#;
        let cos_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<app type="complex" access="777">
  <version type="unsignedInt" length="4">20</version>
  <argstr type="string" length="4096">acnh.rpx</argstr>
  <max_codesize type="hexBinary" length="4">09400000</max_codesize>
</app>
"#;
        let meta_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<menu type="complex" access="777">
  <version type="unsignedInt" length="4">33</version>
  <product_code type="string" length="32">WUP-P-ACNH</product_code>
  <title_version type="unsignedInt" length="4">0</title_version>
  <title_id type="hexBinary" length="8">0005000021AC0001</title_id>
  <group_id type="hexBinary" length="4">00010000</group_id>
</menu>
"#;

        fs::write(code.join("app.xml"), app_xml).unwrap();
        fs::write(code.join("cos.xml"), cos_xml).unwrap();
        fs::write(code.join("acnh.rpx"), make_pattern_bytes(98_317, 1)).unwrap();
        fs::write(code.join("acnh_rt.rpl"), make_pattern_bytes(41_023, 2)).unwrap();
        fs::write(code.join("acnh_hot_0.rpl"), make_pattern_bytes(70_111, 3)).unwrap();

        fs::write(meta.join("meta.xml"), meta_xml).unwrap();
        fs::write(meta.join("iconTex.tga"), make_pattern_bytes(65_580, 4)).unwrap();
        fs::write(meta.join("bootTvTex.tga"), make_pattern_bytes(230_444, 5)).unwrap();
        fs::write(meta.join("bootLogoTex.tga"), make_pattern_bytes(28_604, 6)).unwrap();
        fs::write(meta.join("bootMovie.h264"), make_pattern_bytes(80_696, 7)).unwrap();
        fs::write(meta.join("bootSound.btsnd"), make_pattern_bytes(131_080, 8)).unwrap();

        // Multi-block (>200 KiB, crossing multiple 0xFC00 blocks and >16 blocks total to exercise H1!)
        fs::write(content.join("romfs_0.pak"), make_pattern_bytes(1_150_003, 9)).unwrap();
        fs::write(exefs.join("main"), make_pattern_bytes(245_777, 10)).unwrap();

        // Also plant macOS junk files that must be silently ignored by both packer and verifier.
        fs::write(meta.join(".DS_Store"), b"junk").unwrap();
        fs::write(content.join("._romfs_0.pak"), b"appledouble").unwrap();
        fs::write(code.join("Thumbs.db"), b"thumbs").unwrap();
    }

    fn zip_directory(src_dir: &Path, zip_path: &Path) {
        let file = File::create(zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let mut entries: Vec<PathBuf> = fs::read_dir(src_dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_file() {
                let name = p.file_name().unwrap().to_str().unwrap();
                zip.start_file(format!("ACNH_WUP/{name}"), opts).unwrap();
                let data = fs::read(&p).unwrap();
                zip.write_all(&data).unwrap();
            }
        }
        zip.finish().unwrap();
    }

    #[test]
    fn title_cert_matches_exact_canonical_sha256() {
        let cert = build_title_cert();
        assert_eq!(cert.len(), 2560);
        let digest = hex::encode(Sha256::digest(cert));
        assert_eq!(digest, EXPECTED_CERT_SHA256);
    }

    #[test]
    fn load_common_key_supports_otp_and_hex_and_never_leaks_key() {
        let tmp = tempfile::tempdir().unwrap();
        let otp_path = tmp.path().join("otp.bin");
        let mut otp = vec![0xAAu8; 1024];
        otp[0xE0..0xF0].copy_from_slice(&TEST_COMMON_KEY);
        fs::write(&otp_path, &otp).unwrap();

        assert_eq!(
            load_common_key(otp_path.to_str().unwrap()).unwrap(),
            TEST_COMMON_KEY
        );

        let spaced_hex = "  0123 4567 89AB CDEF\nFEDC BA98 7654 3210  ";
        assert_eq!(load_common_key(spaced_hex).unwrap(), TEST_COMMON_KEY);

        // Single matching pair of outer quotes (Windows "Copy as path") is stripped.
        let dq_otp = format!("\"{}\"", otp_path.to_str().unwrap());
        let sq_otp = format!("'{}'", otp_path.to_str().unwrap());
        assert_eq!(load_common_key(&dq_otp).unwrap(), TEST_COMMON_KEY);
        assert_eq!(load_common_key(&sq_otp).unwrap(), TEST_COMMON_KEY);
        assert_eq!(
            load_common_key("\"0123456789ABCDEFFEDCBA9876543210\"").unwrap(),
            TEST_COMMON_KEY
        );
        assert_eq!(
            load_common_key("'0123456789ABCDEFFEDCBA9876543210'").unwrap(),
            TEST_COMMON_KEY
        );

        // Nested quotes, mismatched quotes, and empty quotes are rejected.
        let nested_dq = format!("\"\"{}\"\"", otp_path.to_str().unwrap());
        assert!(load_common_key(&nested_dq).is_err());
        let mismatch_q = format!("\"{}'", otp_path.to_str().unwrap());
        assert!(load_common_key(&mismatch_q).is_err());
        assert!(load_common_key("\"\"").is_err());
        assert!(load_common_key("''").is_err());
        assert!(load_common_key("\"").is_err());

        // Sentinel all-zero and all-0xFF keys are rejected for both hex and otp.bin.
        assert!(load_common_key("00000000000000000000000000000000").is_err());
        assert!(load_common_key("FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF").is_err());
        let zero_otp = tmp.path().join("zero_otp.bin");
        fs::write(&zero_otp, vec![0u8; 1024]).unwrap();
        assert!(load_common_key(zero_otp.to_str().unwrap()).is_err());
        let ff_otp = tmp.path().join("ff_otp.bin");
        fs::write(&ff_otp, vec![0xFFu8; 1024]).unwrap();
        assert!(load_common_key(ff_otp.to_str().unwrap()).is_err());

        // Uppercase OTP.BIN is probed alongside lowercase otp.bin.
        let upper_dir = tmp.path().join("upper_sd");
        fs::create_dir_all(&upper_dir).unwrap();
        fs::write(upper_dir.join("OTP.BIN"), &otp).unwrap();
        let found = collect_otp_candidates_in_dirs(&[upper_dir]);
        assert_eq!(found.len(), 1);
        assert!(found[0].to_ascii_lowercase().ends_with("otp.bin"));

        // Mistyped secret key must NEVER appear in the error message.
        let secret_like = "DEADBEEFCAFEBABE0123456789ABCDE";
        let err = load_common_key(secret_like).unwrap_err();
        assert!(!err.contains("DEADBEEF"));
        assert!(!err.contains(secret_like));

        // Wrong OTP file size rejected.
        let bad_otp = tmp.path().join("bad_otp.bin");
        fs::write(&bad_otp, vec![0u8; 512]).unwrap();
        assert!(load_common_key(bad_otp.to_str().unwrap()).is_err());

        // discover_otp_candidates never panics or errors.
        let _ = discover_otp_candidates();
    }

    #[test]
    fn full_pack_verify_copy_and_decrypt_rs_compatibility() {
        let tmp = tempfile::tempdir().unwrap();
        let title_dir = tmp.path().join("title");
        let wup_dir = tmp.path().join("wup_out");
        let copied_dir = tmp.path().join("sd_copy");
        let zip_path = tmp.path().join("acnh_wup.zip");
        let decrypted_dir = tmp.path().join("unpacked_folder");

        build_synthetic_title(&title_dir);

        let cancel = AtomicBool::new(false);
        let mut progress_calls = 0usize;
        let mut last_overall_pct = 0.0f64;
        let mut last_pass = 0u8;
        let mut last_pass_done = 0u64;
        let mut reported_total = 0u64;
        let result = pack_title_to_wup(
            &title_dir,
            &wup_dir,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |done, total, label| {
                assert!(done <= total);
                reported_total = total;
                let (pass, overall_pct) = if label.starts_with("hash:") {
                    (1u8, (done as f64 / total.max(1) as f64) * 50.0)
                } else {
                    (2u8, 50.0 + (done as f64 / total.max(1) as f64) * 50.0)
                };
                assert!(pass >= last_pass, "pass went backwards: {last_pass} -> {pass}");
                if pass == last_pass {
                    assert!(done >= last_pass_done, "done went backwards within pass {pass}");
                }
                assert!(
                    overall_pct + 1e-9 >= last_overall_pct,
                    "overall pct went backwards: {last_overall_pct} -> {overall_pct}"
                );
                last_pass = pass;
                last_pass_done = done;
                last_overall_pct = overall_pct;
                progress_calls += 1;
            },
        )
        .expect("pack_title_to_wup must succeed");

        assert!(progress_calls >= 2);
        // 1x accurate total bytes must never be doubled (~2x total_wup_bytes).
        assert!(
            reported_total <= result.total_wup_bytes,
            "pack_title_to_wup reported_total={reported_total} exceeded total_wup_bytes={}",
            result.total_wup_bytes
        );
        assert_eq!(result.title_id, TEST_TITLE_ID);
        assert_eq!(result.staged_files, 13);
        // Expected contents:
        // 0: FST, 1: app.xml, 2: cos.xml, 3: meta.xml, 4: meta other (iconTex, bootTvTex, bootSound),
        // 5: bootMovie.h264, 6: bootLogoTex.tga,
        // 7: acnh.rpx, 8: acnh_hot_0.rpl, 9: acnh_rt.rpl,
        // 10: content/** (romfs_0.pak + exefs/main)
        assert_eq!(result.content_count, 11);
        assert_eq!(result.tmd_sha256.len(), 64);

        // Verify lowercase filenames & exact sizes on disk.
        assert!(wup_dir.join("00000000.app").is_file());
        assert!(fs::metadata(wup_dir.join("00000000.app")).unwrap().len() <= 32_768);
        assert!(wup_dir.join("0000000a.app").is_file());
        assert!(wup_dir.join("0000000a.h3").is_file());
        assert_eq!(fs::metadata(wup_dir.join("title.tik")).unwrap().len(), 848);
        assert_eq!(fs::metadata(wup_dir.join("title.cert")).unwrap().len(), 2560);

        // 1. Independent cryptographic verification (simulates real Wii U + pack_console.py).
        let verified_count = verify_wup_dir(&wup_dir, &title_dir, &TEST_COMMON_KEY, &cancel)
            .expect("verify_wup_dir must pass with exact Common Key");
        assert_eq!(verified_count, 13);

        // Wrong Common Key must fail verification!
        let mut wrong_key = TEST_COMMON_KEY;
        wrong_key[0] ^= 0xFF;
        assert!(verify_wup_dir(&wup_dir, &title_dir, &wrong_key, &cancel).is_err());

        // 2. Verified SD-card directory copy + re-verify copied WUP directory!
        let (copied_bytes, copied_files) =
            copy_dir_verified(&wup_dir, &copied_dir, &cancel, &mut |_, _, _| {})
                .expect("copy_dir_verified must succeed");
        assert_eq!(copied_bytes, result.total_wup_bytes);
        assert!(copied_files >= 14);
        assert_eq!(
            verify_wup_dir(&copied_dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap(),
            13
        );

        // 3. Zip into a WUP archive and run crate::decrypt::prepare(...) to prove
        //    100% simultaneous compatibility with Parhelio Launcher's unpacked folder decryptor!
        zip_directory(&copied_dir, &zip_path);
        let (out_path, written_bytes, file_count) = crate::decrypt::prepare(
            &zip_path,
            &decrypted_dir,
            TEST_TITLE_ID,
            &cancel,
            |_, _, _| {},
        )
        .expect("crate::decrypt::prepare must cleanly decrypt our packed WUP");

        assert_eq!(out_path, decrypted_dir);
        assert_eq!(file_count, 13);
        assert!(written_bytes > 1_500_000);

        // Byte-for-byte compare every single decrypted file against original title_dir!
        for rel in [
            "code/app.xml",
            "code/cos.xml",
            "code/acnh.rpx",
            "code/acnh_rt.rpl",
            "code/acnh_hot_0.rpl",
            "meta/meta.xml",
            "meta/iconTex.tga",
            "meta/bootTvTex.tga",
            "meta/bootLogoTex.tga",
            "meta/bootMovie.h264",
            "meta/bootSound.btsnd",
            "content/romfs_0.pak",
            "content/exefs/main",
        ] {
            let orig = fs::read(title_dir.join(rel)).unwrap();
            let dec = fs::read(decrypted_dir.join(rel)).unwrap();
            assert_eq!(orig, dec, "Decrypted bytes mismatch for {rel}");
        }

        // 4. Bit-flip tamper detection in hashed .app must be caught by verify_wup_dir!
        let target_app = copied_dir.join("0000000a.app");
        let mut tampered = fs::read(&target_app).unwrap();
        tampered[0x1234] ^= 0x01;
        fs::write(&target_app, &tampered).unwrap();
        assert!(verify_wup_dir(&copied_dir, &title_dir, &TEST_COMMON_KEY, &cancel).is_err());
    }

    #[test]
    fn enforces_error_157_9999_and_hygiene_guards() {
        let cancel = AtomicBool::new(false);

        // Guard 1: Stale code/acnh_wiiu.rpx rejected.
        {
            let tmp = tempfile::tempdir().unwrap();
            let title_dir = tmp.path().join("title");
            build_synthetic_title(&title_dir);
            fs::write(title_dir.join("code/acnh_wiiu.rpx"), b"stale").unwrap();
            let err = pack_title_to_wup(
                &title_dir,
                &tmp.path().join("out"),
                &TEST_COMMON_KEY,
                &cancel,
                &mut |_, _, _| {},
            )
            .unwrap_err();
            assert!(err.contains("acnh_wiiu.rpx"));
        }

        // Guard 2: Empty directory rejected.
        {
            let tmp = tempfile::tempdir().unwrap();
            let title_dir = tmp.path().join("title");
            build_synthetic_title(&title_dir);
            fs::create_dir_all(title_dir.join("content/empty_sub")).unwrap();
            let err = pack_title_to_wup(
                &title_dir,
                &tmp.path().join("out"),
                &TEST_COMMON_KEY,
                &cancel,
                &mut |_, _, _| {},
            )
            .unwrap_err();
            assert!(err.contains("Empty directory"));
        }

        // Guard 3: >256 staged files rejected (Error 157-9999).
        {
            let tmp = tempfile::tempdir().unwrap();
            let title_dir = tmp.path().join("title");
            build_synthetic_title(&title_dir);
            let bulk = title_dir.join("content/bulk");
            fs::create_dir_all(&bulk).unwrap();
            for i in 0..250 {
                fs::write(bulk.join(format!("f_{i:03}.bin")), b"x").unwrap();
            }
            let err = pack_title_to_wup(
                &title_dir,
                &tmp.path().join("out"),
                &TEST_COMMON_KEY,
                &cancel,
                &mut |_, _, _| {},
            )
            .unwrap_err();
            assert!(err.contains("157-9999"));
        }

        // Guard 4: Exact 0xFC00 multiple and 0-byte file in hashed content pack & verify cleanly.
        {
            let tmp = tempfile::tempdir().unwrap();
            let title_dir = tmp.path().join("title");
            let wup_dir = tmp.path().join("out");
            build_synthetic_title(&title_dir);
            // Replace content files with exact 0xFC00 multiple + 0-byte file!
            fs::remove_dir_all(title_dir.join("content")).unwrap();
            fs::create_dir_all(title_dir.join("content")).unwrap();
            fs::write(
                title_dir.join("content/exact_block.bin"),
                make_pattern_bytes(HASH_DATA_SIZE * 2, 77),
            )
            .unwrap();
            fs::write(title_dir.join("content/empty.bin"), b"").unwrap();

            let res = pack_title_to_wup(
                &title_dir,
                &wup_dir,
                &TEST_COMMON_KEY,
                &cancel,
                &mut |_, _, _| {},
            )
            .unwrap();
            assert_eq!(
                verify_wup_dir(&wup_dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap(),
                res.staged_files
            );

            let zip_path = tmp.path().join("boundary.zip");
            let dec_dir = tmp.path().join("boundary_dec");
            zip_directory(&wup_dir, &zip_path);
            let (_, _, count) = crate::decrypt::prepare(
                &zip_path,
                &dec_dir,
                TEST_TITLE_ID,
                &cancel,
                |_, _, _| {},
            )
            .unwrap();
            assert_eq!(count, res.staged_files);
            assert_eq!(fs::read(dec_dir.join("content/empty.bin")).unwrap(), b"");
            assert_eq!(
                fs::read(dec_dir.join("content/exact_block.bin")).unwrap(),
                fs::read(title_dir.join("content/exact_block.bin")).unwrap()
            );
        }

        // Guard 5: Invalid FST names and symlinks rejected.
        assert!(validate_fst_name("").is_err());
        assert!(validate_fst_name("bad/name").is_err());
        assert!(validate_fst_name("bad\\name").is_err());
        assert!(validate_fst_name("bad:name").is_err());
        assert!(validate_fst_name("trailing.").is_err());
        assert!(validate_fst_name("trailing ").is_err());
        assert!(validate_fst_name("ctrl\x07char").is_err());
        assert!(validate_fst_name(&"a".repeat(256)).is_err());
        assert!(validate_fst_name(&"a".repeat(255)).is_ok());

        #[cfg(unix)]
        {
            let tmp = tempfile::tempdir().unwrap();
            let title_dir = tmp.path().join("title");
            build_synthetic_title(&title_dir);
            std::os::unix::fs::symlink(
                title_dir.join("content/romfs_0.pak"),
                title_dir.join("content/link.pak"),
            )
            .unwrap();
            let err = pack_title_to_wup(
                &title_dir,
                &tmp.path().join("out"),
                &TEST_COMMON_KEY,
                &cancel,
                &mut |_, _, _| {},
            )
            .unwrap_err();
            assert!(err.contains("Symlink"));
        }
    }

    #[test]
    fn optional_rules_and_content_splitting_assign_exact_nuspacker_slots() {
        let tmp = tempfile::tempdir().unwrap();
        let title_dir = tmp.path().join("title");
        let wup_dir = tmp.path().join("wup_opt");
        build_synthetic_title(&title_dir);

        // Add optional NUSPacker rule files (Manual.bfma, *.jpg, preload.txt, fw.img).
        fs::write(title_dir.join("meta/Manual.bfma"), b"manual-data").unwrap();
        fs::write(title_dir.join("meta/screen1.jpg"), b"jpg-data-1").unwrap();
        fs::write(title_dir.join("meta/screen2.jpg"), b"jpg-data-2").unwrap();
        fs::write(title_dir.join("code/preload.txt"), b"acnh.rpx\n").unwrap();
        fs::write(title_dir.join("code/fw.img"), b"fw-img-data").unwrap();

        let (app_info, mut root, staged) = validate_and_collect_title(&title_dir).unwrap();
        assert_eq!(staged, 18);

        // Force content/** splitting at 500 KiB to verify split content allocation!
        let contents = assign_contents_with_limit(&mut root, &app_info, 500_000).unwrap();
        // 0:FST, 1:app.xml, 2:cos.xml, 3:meta.xml, 4:meta/*, 5:bootMovie, 6:bootLogo,
        // 7:Manual.bfma, 8:*.jpg, 9:acnh.rpx, 10:acnh_hot_0.rpl, 11:acnh_rt.rpl,
        // 12:preload.txt (hashed!), 13:fw.img (unhashed!),
        // 14:content/romfs_0.pak (1.15MB), 15:content/exefs/main (245KB, split!)
        assert_eq!(contents.len(), 16);
        assert!(!contents[0].hashed);
        assert!(!contents[1].hashed);
        assert!(!contents[2].hashed);
        assert!(contents[3].hashed && contents[3].group_id == 0x0400);
        assert!(contents[4].hashed && contents[4].group_id == 0x0400);
        assert!(contents[5].hashed && contents[5].group_id == 0x0400);
        assert!(contents[6].hashed && contents[6].group_id == 0x0400);
        assert!(contents[7].hashed && contents[7].group_id == 0x0400);
        assert!(contents[8].hashed && contents[8].group_id == 0x0400);
        assert!(!contents[9].hashed);
        assert!(!contents[10].hashed);
        assert!(!contents[11].hashed);
        assert!(contents[12].hashed && contents[12].group_id == 0x0000);
        assert!(!contents[13].hashed && contents[13].group_id == 0x0000);
        assert!(contents[14].hashed && contents[14].owner_tid == 0x0005_0000_21AC_0001);
        assert!(contents[15].hashed && contents[15].owner_tid == 0x0005_0000_21AC_0001);

        // Full pack + verify on the title with all optional rules present.
        let cancel = AtomicBool::new(false);
        let res = pack_title_to_wup(
            &title_dir,
            &wup_dir,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |_, _, _| {},
        )
        .unwrap();
        assert_eq!(res.content_count, 15);
        assert_eq!(
            verify_wup_dir(&wup_dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap(),
            18
        );
    }

    #[test]
    fn concat_reader_handles_trailing_zero_byte_file_after_exact_boundaries() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);

        // Full pack + verify + decrypt::prepare with "z_empty.bin" sorting AFTER an exact 0xFC00 file.
        let title_dir = tmp.path().join("title");
        let wup_dir = tmp.path().join("wup");
        build_synthetic_title(&title_dir);
        fs::remove_dir_all(title_dir.join("content")).unwrap();
        fs::create_dir_all(title_dir.join("content")).unwrap();
        fs::write(
            title_dir.join("content/exact_block.bin"),
            make_pattern_bytes(HASH_DATA_SIZE, 42),
        )
        .unwrap();
        fs::write(title_dir.join("content/z_empty.bin"), b"").unwrap();
        fs::write(title_dir.join("content/zz_empty2.bin"), b"").unwrap();

        let res = pack_title_to_wup(
            &title_dir,
            &wup_dir,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |_, _, _| {},
        )
        .expect("trailing 0-byte files after exact 0xFC00 file must pack cleanly");
        assert_eq!(
            verify_wup_dir(&wup_dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap(),
            res.staged_files
        );

        let zip_path = tmp.path().join("z_empty.zip");
        let dec_dir = tmp.path().join("z_empty_dec");
        zip_directory(&wup_dir, &zip_path);
        let (_, _, count) = crate::decrypt::prepare(
            &zip_path,
            &dec_dir,
            TEST_TITLE_ID,
            &cancel,
            |_, _, _| {},
        )
        .unwrap();
        assert_eq!(count, res.staged_files);
        assert_eq!(fs::read(dec_dir.join("content/z_empty.bin")).unwrap(), b"");
        assert_eq!(fs::read(dec_dir.join("content/zz_empty2.bin")).unwrap(), b"");
        assert_eq!(
            fs::read(dec_dir.join("content/exact_block.bin")).unwrap(),
            fs::read(title_dir.join("content/exact_block.bin")).unwrap()
        );

        // Direct ConcatFileReader unit check for exact 0x8000 sector boundary + trailing 0-byte file,
        // and for padded-to-boundary (0xFC00 - 3 bytes -> 3 bytes padding) + trailing 0-byte file.
        let sector_file = tmp.path().join("a_sector.bin");
        let padded_file = tmp.path().join("a_padded.bin");
        let empty_file = tmp.path().join("z_empty.bin");
        fs::write(&sector_file, vec![0x5Au8; CONTENT_SECTOR as usize]).unwrap();
        fs::write(&padded_file, vec![0xA5u8; HASH_DATA_SIZE - 3]).unwrap();
        fs::write(&empty_file, b"").unwrap();

        let sector_refs = [
            ContentFileRef {
                abs_path: sector_file,
                size: CONTENT_SECTOR,
                expected_offset: 0,
            },
            ContentFileRef {
                abs_path: empty_file.clone(),
                size: 0,
                expected_offset: CONTENT_SECTOR,
            },
        ];
        let mut r1 = ConcatFileReader::new(&sector_refs, None);
        let mut buf1 = vec![0u8; CONTENT_SECTOR as usize];
        assert_eq!(r1.read_padded_chunk(&mut buf1).unwrap(), CONTENT_SECTOR as usize);
        assert!(r1.is_eof());

        let padded_refs = [
            ContentFileRef {
                abs_path: padded_file,
                size: (HASH_DATA_SIZE - 3) as u64,
                expected_offset: 0,
            },
            ContentFileRef {
                abs_path: empty_file,
                size: 0,
                expected_offset: HASH_DATA_SIZE as u64,
            },
        ];
        let mut r2 = ConcatFileReader::new(&padded_refs, None);
        let mut buf2 = vec![0u8; HASH_DATA_SIZE];
        assert_eq!(r2.read_padded_chunk(&mut buf2).unwrap(), HASH_DATA_SIZE);
        assert!(r2.is_eof());
        assert_eq!(&buf2[HASH_DATA_SIZE - 3..], &[0, 0, 0]);
    }

    #[test]
    fn read_retry_interrupted_recovers_from_eintr_and_copy_cleans_on_cancel() {
        struct FlakyReader {
            interrupts_left: usize,
            data: &'static [u8],
            pos: usize,
        }
        impl Read for FlakyReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.interrupts_left > 0 {
                    self.interrupts_left -= 1;
                    return Err(std::io::Error::new(ErrorKind::Interrupted, "EINTR"));
                }
                let rem = &self.data[self.pos..];
                let n = rem.len().min(buf.len());
                buf[..n].copy_from_slice(&rem[..n]);
                self.pos += n;
                Ok(n)
            }
        }

        let mut flaky = FlakyReader {
            interrupts_left: 3,
            data: b"hello-wiiu",
            pos: 0,
        };
        let mut out = [0u8; 16];
        let n = read_retry_interrupted(&mut flaky, &mut out).unwrap();
        assert_eq!(&out[..n], b"hello-wiiu");

        // Cancel mid-copy during Pass 1 and verify partial destination file is removed.
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");
        fs::create_dir_all(&src).unwrap();
        // > COPY_BUF_SIZE so Pass 1 triggers on_progress before completing the file.
        fs::write(src.join("big.bin"), vec![0x33u8; COPY_BUF_SIZE + 65_536]).unwrap();

        let cancel = AtomicBool::new(false);
        let err = copy_dir_verified(&src, &dst, &cancel, &mut |_done, _total, label| {
            if label.starts_with("copy:") {
                cancel.store(true, Ordering::Relaxed);
            }
        })
        .unwrap_err();
        assert!(err.contains("cancelled"));
        assert!(!dst.join("big.bin").exists());

        // Cancel mid-verify during Pass 2 and verify destination file is removed.
        let cancel2 = AtomicBool::new(false);
        let err2 = copy_dir_verified(&src, &dst, &cancel2, &mut |_done, _total, label| {
            if label.starts_with("verify:") {
                cancel2.store(true, Ordering::Relaxed);
            }
        })
        .unwrap_err();
        assert!(err2.contains("cancelled"));
        assert!(!dst.join("big.bin").exists());
    }

    #[test]
    fn path_overlap_guards_reject_identical_and_nested_dirs_in_pack_and_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);

        let title_dir = tmp.path().join("wrap").join("title");
        build_synthetic_title(&title_dir);

        // 1. Identical dir rejected for pack_title_to_wup.
        assert!(pack_title_to_wup(
            &title_dir,
            &title_dir,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |_, _, _| {},
        )
        .is_err());

        // 2. Destination nested inside source (non-existent!) rejected without creating it.
        let nested_out = title_dir.join("new_sub").join("wup_out");
        assert!(pack_title_to_wup(
            &title_dir,
            &nested_out,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |_, _, _| {},
        )
        .is_err());
        assert!(!title_dir.join("new_sub").exists());

        // 3. Source nested inside destination (dst is ancestor of src) rejected WITHOUT wiping src!
        let parent_dir = title_dir.parent().unwrap();
        assert!(pack_title_to_wup(
            &title_dir,
            parent_dir,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |_, _, _| {},
        )
        .is_err());
        assert!(title_dir.join("code/app.xml").is_file());

        // 4. Same overlap checks for copy_dir_verified, including `..` traversal.
        let src_dir = tmp.path().join("copy_wrap").join("src");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("data.bin"), b"payload").unwrap();

        assert!(copy_dir_verified(&src_dir, &src_dir, &cancel, &mut |_, _, _| {}).is_err());
        let nested_copy = src_dir.join("nonexistent_child").join("out");
        assert!(copy_dir_verified(&src_dir, &nested_copy, &cancel, &mut |_, _, _| {}).is_err());
        assert!(!src_dir.join("nonexistent_child").exists());

        let copy_parent = src_dir.parent().unwrap();
        assert!(copy_dir_verified(&src_dir, copy_parent, &cancel, &mut |_, _, _| {}).is_err());
        assert!(src_dir.join("data.bin").is_file());

        let dotdot_into_src = copy_parent.join("ghost").join("..").join("src");
        assert!(copy_dir_verified(&src_dir, &dotdot_into_src, &cancel, &mut |_, _, _| {}).is_err());
        assert!(src_dir.join("data.bin").is_file());
    }

    #[test]
    fn copy_dir_verified_guards_fat32_cleans_stale_readonly_dirs_and_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);

        // Unit check on FAT32 4 GiB limit boundary.
        assert!(check_fat32_file_size("ok.app", u32::MAX as u64).is_ok());
        assert!(check_fat32_file_size("too_big.app", u32::MAX as u64 + 1).is_err());

        // Sparse >4 GiB file test on Unix: rejected upfront BEFORE touching dst_dir.
        #[cfg(unix)]
        {
            let big_src = tmp.path().join("big_src");
            let untouched_dst = tmp.path().join("untouched_dst");
            fs::create_dir_all(&big_src).unwrap();
            fs::create_dir_all(&untouched_dst).unwrap();
            fs::write(untouched_dst.join("keep.txt"), b"keep").unwrap();
            let f = File::create(big_src.join("huge.app")).unwrap();
            f.set_len(u32::MAX as u64 + 1).unwrap();
            drop(f);

            let err = copy_dir_verified(&big_src, &untouched_dst, &cancel, &mut |_, _, _| {})
                .unwrap_err();
            assert!(err.contains("FAT32"));
            assert!(untouched_dst.join("keep.txt").is_file());
        }

        // Stale files, colliding dir at file path, read-only file/dir, and symlinks in dst_dir.
        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");
        let outside_target = tmp.path().join("outside_secret.txt");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        fs::write(&outside_target, b"do-not-touch").unwrap();
        fs::write(src.join("file.bin"), b"fresh-content").unwrap();

        // Populate dst with stale file, colliding directory named "file.bin", and read-only nested tree.
        fs::write(dst.join("stale.old"), b"stale").unwrap();
        let colliding_dir = dst.join("file.bin");
        fs::create_dir_all(&colliding_dir).unwrap();
        let ro_nested = colliding_dir.join("ro_child.txt");
        fs::write(&ro_nested, b"locked").unwrap();
        let mut p1 = fs::metadata(&ro_nested).unwrap().permissions();
        p1.set_readonly(true);
        fs::set_permissions(&ro_nested, p1).unwrap();
        let mut p2 = fs::metadata(&colliding_dir).unwrap().permissions();
        p2.set_readonly(true);
        fs::set_permissions(&colliding_dir, p2).unwrap();

        let ro_file = dst.join("ro_stale.txt");
        fs::write(&ro_file, b"readonly").unwrap();
        let mut p3 = fs::metadata(&ro_file).unwrap().permissions();
        p3.set_readonly(true);
        fs::set_permissions(&ro_file, p3).unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside_target, dst.join("live_link")).unwrap();
            std::os::unix::fs::symlink(tmp.path().join("does_not_exist"), dst.join("dangling_link"))
                .unwrap();
        }

        let (bytes, count) = copy_dir_verified(&src, &dst, &cancel, &mut |_, _, _| {})
            .expect("copy_dir_verified must clean stale dirs, read-only entries, and symlinks");
        assert_eq!(count, 1);
        assert_eq!(bytes, b"fresh-content".len() as u64);
        assert_eq!(fs::read(dst.join("file.bin")).unwrap(), b"fresh-content");
        assert!(!dst.join("stale.old").exists());
        assert!(!dst.join("ro_stale.txt").exists());
        assert!(fs::symlink_metadata(dst.join("live_link")).is_err());
        assert!(fs::symlink_metadata(dst.join("dangling_link")).is_err());
        assert_eq!(fs::read(&outside_target).unwrap(), b"do-not-touch");
    }

    #[test]
    fn xml_tag_parser_handles_self_closing_closing_whitespace_and_quoted_gt() {
        // Compact self-closing `<tag/>` must return self-closing error.
        let err = extract_xml_tag_optional("<app><title_id/></app>", "title_id").unwrap_err();
        assert!(err.contains("Self-closing"));

        // Spaced and attributed self-closing tags must return self-closing error.
        assert!(extract_xml_tag_optional("<app><title_id /></app>", "title_id")
            .unwrap_err()
            .contains("Self-closing"));
        assert!(extract_xml_tag_optional(
            r#"<app><title_id desc="a>b"/></app>"#,
            "title_id"
        )
        .unwrap_err()
        .contains("Self-closing"));

        // Whitespace before `>` in closing tags must be accepted.
        assert_eq!(
            extract_xml_tag_optional(
                "<app><title_id>0005000021AC0001</title_id \t\n></app>",
                "title_id"
            )
            .unwrap()
            .as_deref(),
            Some("0005000021AC0001")
        );

        // `>` inside double-quoted and single-quoted attribute values must be ignored.
        assert_eq!(
            extract_xml_tag_optional(
                r#"<app><title_id desc="a>b" other='c>d'>0005000021AC0001</title_id ></app>"#,
                "title_id"
            )
            .unwrap()
            .as_deref(),
            Some("0005000021AC0001")
        );
        assert_eq!(
            extract_xml_tag_optional(
                r#"<app><title_id desc="a'b>c" note='x"y>z'>0005000021AC0001</title_id></app>"#,
                "title_id"
            )
            .unwrap()
            .as_deref(),
            Some("0005000021AC0001")
        );

        // Unterminated attribute quote rejected; unrelated prefix tag ignored.
        assert!(extract_xml_tag_optional(
            r#"<app><title_id desc="unterminated>0005000021AC0001</title_id></app>"#,
            "title_id"
        )
        .is_err());
        assert_eq!(
            extract_xml_tag_optional("<app><title_id_extra>123</title_id_extra></app>", "title_id")
                .unwrap(),
            None
        );
    }

    #[test]
    fn verify_wup_dir_enforces_bounded_reads_encrypted_flag_and_fst_root_type() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let title_dir = tmp.path().join("title");
        let wup_dir = tmp.path().join("wup");
        build_synthetic_title(&title_dir);

        pack_title_to_wup(
            &title_dir,
            &wup_dir,
            &TEST_COMMON_KEY,
            &cancel,
            &mut |_, _, _| {},
        )
        .unwrap();

        let recompute_tmd_hashes = |tmd: &mut Vec<u8>| {
            let count = u16::from_be_bytes([tmd[0x1DE], tmd[0x1DF]]) as usize;
            let rec_sha = Sha256::digest(&tmd[TMD_HEADER_AND_INFO_SIZE..TMD_HEADER_AND_INFO_SIZE + count * TMD_RECORD_SIZE]);
            tmd[0x208..0x228].copy_from_slice(&rec_sha);
            let info_sha = Sha256::digest(&tmd[0x204..TMD_HEADER_AND_INFO_SIZE]);
            tmd[0x1E4..0x204].copy_from_slice(&info_sha);
        };

        // 1. Oversized 00000000.app rejected via read_bounded_file.
        {
            let dir = tmp.path().join("bad_fst_size");
            copy_dir_verified(&wup_dir, &dir, &cancel, &mut |_, _, _| {}).unwrap();
            fs::write(dir.join("00000000.app"), vec![0u8; MAX_FST_APP_BYTES + 16]).unwrap();
            let err = verify_wup_dir(&dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap_err();
            assert!(err.contains("Invalid file size"));
        }

        // 2. Oversized .h3 rejected via read_bounded_file.
        {
            let dir = tmp.path().join("bad_h3_size");
            copy_dir_verified(&wup_dir, &dir, &cancel, &mut |_, _, _| {}).unwrap();
            fs::write(dir.join("0000000a.h3"), vec![0u8; 4096]).unwrap();
            let err = verify_wup_dir(&dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap_err();
            assert!(err.contains("Invalid file size"));
        }

        // 3. TMD content record missing encrypted flag (bit 0x0001) rejected even with valid TMD hashes.
        {
            let dir = tmp.path().join("bad_tmd_flags");
            copy_dir_verified(&wup_dir, &dir, &cancel, &mut |_, _, _| {}).unwrap();
            let tmd_path = dir.join("title.tmd");
            let mut tmd = fs::read(&tmd_path).unwrap();
            // Clear bit 0x0001 on content record 0 (0x2001 -> 0x2000).
            tmd[TMD_HEADER_AND_INFO_SIZE + 7] &= !0x01;
            recompute_tmd_hashes(&mut tmd);
            fs::write(&tmd_path, &tmd).unwrap();
            let err = verify_wup_dir(&dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap_err();
            assert!(err.contains("0x0001"));
        }

        // 4. FST root entry with type != 0x01 rejected even with valid FST SHA-1 & TMD hashes.
        {
            let dir = tmp.path().join("bad_fst_root");
            copy_dir_verified(&wup_dir, &dir, &cancel, &mut |_, _, _| {}).unwrap();
            let tmd_path = dir.join("title.tmd");
            let fst_path = dir.join("00000000.app");
            let mut tmd = fs::read(&tmd_path).unwrap();
            let content_count = u16::from_be_bytes([tmd[0x1DE], tmd[0x1DF]]) as usize;

            let mut fst = fs::read(&fst_path).unwrap();
            let mut dec = AesCbcDec::new((&CONTENT_KEY).into(), (&[0u8; 16]).into());
            decrypt_cbc_in_place(&mut dec, &mut fst);
            let base = 0x20 + content_count * 0x20;
            assert_eq!(fst[base], 0x01);
            fst[base] = 0x00; // Corrupt root entry type from directory (0x01) to file (0x00).

            let new_fst_sha1: [u8; 20] = Sha1::digest(&fst).into();
            let mut enc = AesCbcEnc::new((&CONTENT_KEY).into(), (&[0u8; 16]).into());
            encrypt_cbc_in_place(&mut enc, &mut fst);
            fs::write(&fst_path, &fst).unwrap();

            tmd[TMD_HEADER_AND_INFO_SIZE + 16..TMD_HEADER_AND_INFO_SIZE + 36]
                .copy_from_slice(&new_fst_sha1);
            recompute_tmd_hashes(&mut tmd);
            fs::write(&tmd_path, &tmd).unwrap();

            let err = verify_wup_dir(&dir, &title_dir, &TEST_COMMON_KEY, &cancel).unwrap_err();
            assert!(err.contains("FST root entry type"));
        }
    }

    #[test]
    fn retry_transient_io_retries_permission_denied_and_honors_cancel() {
        let mut attempts = 0usize;
        let val = retry_transient_io(None, || {
            attempts += 1;
            if attempts < 3 {
                Err(std::io::Error::new(ErrorKind::PermissionDenied, "locked"))
            } else {
                Ok(42usize)
            }
        })
        .expect("should succeed on 3rd attempt");
        assert_eq!(val, 42);
        assert_eq!(attempts, 3);

        let cancel = AtomicBool::new(true);
        let err = retry_transient_io(Some(&cancel), || -> std::io::Result<()> {
            panic!("operation should not execute when already cancelled");
        })
        .unwrap_err();
        assert!(err.to_string().contains("(cancelled)"));

        let cancel_err = check_cancel(&cancel).unwrap_err();
        assert_eq!(cancel_err, "Operation cancelled (cancelled)");
    }

    #[test]
    fn collect_otp_candidates_filters_dummy_zero_and_ff_sentinels() {
        let tmp = tempfile::tempdir().unwrap();
        let d_zero = tmp.path().join("zero_sd");
        let d_ff = tmp.path().join("ff_sd");
        let d_good = tmp.path().join("good_sd");
        fs::create_dir_all(&d_zero).unwrap();
        fs::create_dir_all(&d_ff).unwrap();
        fs::create_dir_all(&d_good).unwrap();

        fs::write(d_zero.join("otp.bin"), vec![0u8; 1024]).unwrap();
        fs::write(d_ff.join("otp.bin"), vec![0xFFu8; 1024]).unwrap();

        let mut good_otp = vec![0xAAu8; 1024];
        good_otp[0xE0..0xF0].copy_from_slice(&TEST_COMMON_KEY);
        fs::write(d_good.join("otp.bin"), &good_otp).unwrap();

        let found = collect_otp_candidates_in_dirs(&[d_zero, d_ff, d_good.clone()]);
        assert_eq!(found.len(), 1);
        assert_eq!(PathBuf::from(&found[0]), d_good.join("otp.bin"));
    }

    #[test]
    fn validate_fat32_segment_rejects_reserved_and_illegal_names() {
        for bad in [
            "",
            ".",
            "..",
            "CON",
            "con.txt",
            "PRN",
            "AUX.bin",
            "NUL",
            "COM1",
            "com9.app",
            "LPT1",
            "lpt9.pak",
            "bad*name",
            "bad?name",
            "bad\"name",
            "bad<name>",
            "bad|name",
            "bad:name",
            "trailing.",
            "trailing ",
            "ctrl\x01x",
        ] {
            assert!(
                validate_fat32_segment(bad).is_err(),
                "expected FAT32 rejection for {bad:?}"
            );
        }
        // > 255 UTF-16 code units (128 emoji = 256 UTF-16 code units)
        let emoji_256: String = "😀".repeat(128);
        assert!(validate_fat32_segment(&emoji_256).is_err());

        for ok in ["ACNH_WiiU", "acnh.rpx", "console.bin", "COM10", "LPT0"] {
            assert!(
                validate_fat32_segment(ok).is_ok(),
                "expected FAT32 acceptance for {ok:?}"
            );
        }
    }

    #[test]
    fn validate_title_dir_enforces_complete_acnh_title_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let title_dir = tmp.path().join("acnh_title");
        build_synthetic_title(&title_dir);

        // Make it a complete ACNH title tree with all 13 ELF code bins, 6 meta bins,
        // exefs/{main,sdk,main.npdm}, shaders, WRFX v2 + BIMA + romfs_0.pak.
        let code = title_dir.join("code");
        for bin in ACNH_REQUIRED_CODE_BINS {
            let mut elf = vec![0x7f, b'E', b'L', b'F'];
            elf.extend_from_slice(&[1u8; 60]);
            fs::write(code.join(bin), &elf).unwrap();
        }
        let meta = title_dir.join("meta");
        for m in ACNH_REQUIRED_META_BINARIES {
            fs::write(meta.join(m), vec![2u8; 64]).unwrap();
        }
        let content = title_dir.join("content");
        let exefs = content.join("exefs");
        fs::create_dir_all(&exefs).unwrap();
        for e in ACNH_REQUIRED_EXEFS_FILES {
            fs::write(exefs.join(e), vec![3u8; 64]).unwrap();
        }
        let mut wspk = vec![0u8; 64];
        wspk[0..4].copy_from_slice(b"WSPK");
        fs::write(content.join("wiiu_shaders.pak"), &wspk).unwrap();
        let mut wcb1 = vec![0u8; 32];
        wcb1[0..4].copy_from_slice(b"WCB1");
        fs::write(content.join("wiiu_shader_cb1.bin"), &wcb1).unwrap();

        let mut idx = vec![0u8; 48 + 0x200];
        idx[0..4].copy_from_slice(b"WRFX");
        idx[4..8].copy_from_slice(&2u32.to_be_bytes());
        idx[8..12].copy_from_slice(&10u32.to_be_bytes());
        idx[20..28].copy_from_slice(&1024u64.to_be_bytes());
        idx[28..36].copy_from_slice(&4096u64.to_be_bytes());
        idx[36..40].copy_from_slice(&1u32.to_be_bytes());
        fs::write(content.join("romfs_index.bin"), &idx).unwrap();

        let mut bima = vec![0u8; 32];
        bima[0..4].copy_from_slice(b"BIMA");
        bima[4..8].copy_from_slice(&1u32.to_be_bytes());
        bima[8..12].copy_from_slice(&1u32.to_be_bytes());
        bima[12..16].copy_from_slice(&10u32.to_be_bytes());
        bima[16..24].copy_from_slice(&1024u64.to_be_bytes());
        bima[24..32].copy_from_slice(&4096u64.to_be_bytes());
        fs::write(content.join("wiiu_bars_ima.bin"), &bima).unwrap();
        fs::write(content.join("romfs_0.pak"), vec![4u8; 256]).unwrap();

        let count = validate_title_dir(&title_dir).expect("complete ACNH title must validate");
        assert!(count >= 28);

        // Unexpected top-level entry is rejected.
        fs::write(title_dir.join("stray.txt"), b"nope").unwrap();
        assert!(validate_title_dir(&title_dir)
            .unwrap_err()
            .contains("Unexpected top-level entry"));
        fs::remove_file(title_dir.join("stray.txt")).unwrap();

        // Missing RPL is rejected.
        fs::remove_file(code.join("acnh_main_8.rpl")).unwrap();
        assert!(validate_title_dir(&title_dir).is_err());
    }

    #[test]
    fn copy_dir_verified_reports_exact_1x_bytes_and_two_monotonic_passes() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");
        fs::create_dir_all(&src).unwrap();

        // Two multi-MiB files (> PROGRESS_STEP_BYTES each) totaling 5 MiB.
        let size_a = 2_500_000usize;
        let size_b = 2_500_000usize;
        let expected_total = (size_a + size_b) as u64;
        fs::write(src.join("a.app"), make_pattern_bytes(size_a, 11)).unwrap();
        fs::write(src.join("b.app"), make_pattern_bytes(size_b, 22)).unwrap();

        let cancel = AtomicBool::new(false);
        let mut saw_pass1 = false;
        let mut saw_pass2 = false;
        let mut saw_verified = false;
        let mut last_pass = 0u8;
        let mut last_pct = 0.0f64;

        let (copied_bytes, copied_files) =
            copy_dir_verified(&src, &dst, &cancel, &mut |cur, total, label| {
                assert_eq!(total, expected_total, "total must be exact 1x bytes, never 2x");
                assert!(cur <= expected_total);
                let (pass, pct) = if label.starts_with("copy:") {
                    saw_pass1 = true;
                    (1u8, (cur as f64 / total as f64) * 50.0)
                } else if label.starts_with("verify:") {
                    saw_pass2 = true;
                    (2u8, 50.0 + (cur as f64 / total as f64) * 50.0)
                } else {
                    assert_eq!(label, "verified");
                    saw_verified = true;
                    (3u8, 100.0)
                };
                assert!(pass >= last_pass, "pass regressed: {last_pass} -> {pass}");
                assert!(
                    pct + 1e-9 >= last_pct,
                    "overall pct regressed: {last_pct} -> {pct}"
                );
                last_pass = pass;
                last_pct = pct;
            })
            .expect("copy_dir_verified must succeed");

        assert_eq!(copied_bytes, expected_total);
        assert_eq!(copied_files, 2);
        assert!(saw_pass1);
        assert!(saw_pass2);
        assert!(saw_verified);
        assert!((last_pct - 100.0).abs() < 1e-6);
    }
}
