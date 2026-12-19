//! Universal Input Abstraction (`VirtualSource`) — supports ANY legal copy format users drag/select:
//! - Directory (Loadiine `code/content/meta`, Steam/GOG/itch.io folder, macOS `.app` bundle)
//! - Encrypted WUP directory, nested single-root WUP folder, or Zipped WUP (`title.tmd` + `*.app`/NUS,
//!   homebrew `0x1337...` OR retail with user `keys.txt`/`otp.bin`)
//! - `.zip` archive (Zip-Slip sanitized, streaming, CRC-32 verified)
//! - `.7z` archive (pure-Rust via `sevenz_rust2`, Zip-Slip sanitized, lazy extraction for solid archives)
//! - `.wua` (Cemu ZArchive — pure-Rust reader with `ruzstd` and full 48-bit file offsets/sizes)
//! - `.wuhb` (Aroma RomFS v1 reader)
//! - `.pck` / `.exe` / ELF with embedded Godot PCK v1-v4 (`GDPC`, including Authenticode-signed PE)
//! - GOG Inno Setup 5.x `.exe` (detected as `InputKind::InnoSetupExe` with O(1) `read_range` + `host_path`)
//! - `.wud` / `.wux` Wii U disc image detection (clear unsupported guidance to convert to `.wua` or unpack)
//! - Standalone `.rpx` or arbitrary single file

use crate::byoa::wuhb::WuhbReader;
use crate::byoa::wup_pack::HOMEBREW_CONTENT_KEY;
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use anyhow::{anyhow, bail, ensure, Context, Result};
use ruzstd::StreamingDecoder;
use serde::{Deserialize, Serialize};
use sevenz_rust2::{ArchiveReader, EntryDecision, Password};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use zip::ZipArchive;

type AesCbcDec = cbc::Decryptor<aes::Aes128>;

const MAX_KEYS_FILE_BYTES: u64 = 1024 * 1024; // 1 MiB
const MAX_WUP_TMD_BYTES: u64 = 4 * 1024 * 1024; // 4 MiB
const MAX_WUP_TIK_BYTES: u64 = 1024 * 1024; // 1 MiB
const MAX_WUP_FST_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB
const MAX_ZARCHIVE_META_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB
const MAX_ZARCHIVE_NODES: usize = 500_000;
const MAX_DIR_ENTRIES: usize = 500_000;
const MAX_PREALLOC_BYTES: usize = 16 * 1024 * 1024; // 16 MiB
const SEVENZ_MAX_MEM_LIMIT_KB: usize = 512 * 1024; // 512 MiB

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Directory,
    Zip,
    SevenZip,
    Wua,
    Wud,
    Wux,
    Wuhb,
    EncryptedWup,
    GodotPck,
    InnoSetupExe,
    WindowsExe,
    MacAppBundle,
    Rpx,
    SingleFile,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VirtualEntry {
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Default)]
pub struct OpenOptions {
    pub wiiu_common_key: Option<[u8; 16]>,
    pub disc_key: Option<[u8; 16]>,
    pub keys_path: Option<PathBuf>,
}

impl fmt::Debug for OpenOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenOptions")
            .field(
                "wiiu_common_key",
                &self.wiiu_common_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("disc_key", &self.disc_key.as_ref().map(|_| "[REDACTED]"))
            .field("keys_path", &self.keys_path)
            .finish()
    }
}

/// Parsed user-supplied keys (NEVER hardcoded in Parhelio!).
#[derive(Clone, Default)]
pub struct UserKeys {
    pub wiiu_common_key: Option<[u8; 16]>,
    pub disc_keys: Vec<[u8; 16]>,
}

impl fmt::Debug for UserKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserKeys")
            .field(
                "wiiu_common_key",
                &self.wiiu_common_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("disc_keys_count", &self.disc_keys.len())
            .finish()
    }
}

// ============================================================================
// Cross-Platform Long-Path, Segment-Safe Join & Transient AV-Lock I/O Helpers
// ============================================================================

#[cfg(windows)]
fn long_path(path: &Path) -> Cow<'_, Path> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    // Already extended-length or device namespace (`\\?\` or `\\.\`)
    if wide.len() >= 4
        && wide[0] == b'\\' as u16
        && wide[1] == b'\\' as u16
        && (wide[2] == b'?' as u16 || wide[2] == b'.' as u16)
        && wide[3] == b'\\' as u16
    {
        return Cow::Borrowed(path);
    }

    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        return Cow::Borrowed(path);
    };

    // Lexically normalize `.` and `..` without requiring the target to exist yet.
    let mut normalized = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::Prefix(p) => normalized.push(p.as_os_str()),
            Component::RootDir => normalized.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Normal(c) => normalized.push(c),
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

/// Join a normalized `/`-delimited relative path onto `root` segment-by-segment.
/// Never passes `/` directly inside a Windows `\\?\` extended-length path.
fn join_rel_segments(root: &Path, norm_rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    for seg in norm_rel.split('/') {
        if !seg.is_empty() {
            p.push(seg);
        }
    }
    p
}

fn is_retryable_io_error(err: &io::Error) -> bool {
    if err.kind() == io::ErrorKind::Interrupted {
        return true;
    }
    #[cfg(windows)]
    {
        // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32),
        // ERROR_LOCK_VIOLATION (33), ERROR_USER_MAPPED_FILE (1224)
        matches!(err.raw_os_error(), Some(5 | 32 | 33 | 1224))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn retry_io<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    const DELAYS_MS: [u64; 4] = [25, 75, 150, 300];
    let mut last_err = None;
    for delay in std::iter::once(0u64).chain(DELAYS_MS) {
        if delay > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay));
        }
        match op() {
            Ok(v) => return Ok(v),
            Err(e) if is_retryable_io_error(&e) => {
                last_err = Some(e);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::other("I/O retry exhausted")))
}

fn open_file_long(path: &Path) -> io::Result<File> {
    let lp = long_path(path);
    retry_io(|| File::open(&lp))
}

fn create_file_long(path: &Path) -> io::Result<File> {
    let lp = long_path(path);
    retry_io(|| File::create(&lp))
}

fn read_long(path: &Path) -> io::Result<Vec<u8>> {
    let lp = long_path(path);
    retry_io(|| fs::read(&lp))
}

fn metadata_long(path: &Path) -> io::Result<fs::Metadata> {
    let lp = long_path(path);
    retry_io(|| fs::metadata(&lp))
}

fn read_dir_long(path: &Path) -> io::Result<fs::ReadDir> {
    let lp = long_path(path);
    retry_io(|| fs::read_dir(&lp))
}

fn create_dir_all_long(path: &Path) -> io::Result<()> {
    let lp = long_path(path);
    retry_io(|| fs::create_dir_all(&lp))
}

fn exists_long(path: &Path) -> bool {
    metadata_long(path).is_ok()
}

fn is_file_long(path: &Path) -> bool {
    metadata_long(path).is_ok_and(|m| m.is_file())
}

fn is_dir_long(path: &Path) -> bool {
    metadata_long(path).is_ok_and(|m| m.is_dir())
}

fn is_os_junk_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("__MACOSX")
        || name.eq_ignore_ascii_case(".DS_Store")
        || name.eq_ignore_ascii_case("Thumbs.db")
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.starts_with("._")
}

// ============================================================================
// User Keys Parser (`keys.txt` / 1024-byte `otp.bin`)
// ============================================================================

fn is_sentinel_key(key: &[u8; 16]) -> bool {
    *key == [0x00u8; 16] || *key == [0xFFu8; 16]
}

fn strip_outer_quotes(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].trim()
    } else {
        t
    }
}

fn decode_keys_text(bytes: &[u8]) -> Result<String> {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        ensure!(bytes.len().is_multiple_of(2), "Invalid UTF-16LE keys file");
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        let s = String::from_utf16(&u16s).context("Invalid UTF-16LE text")?;
        ensure!(!s.contains('\0'), "Keys file contains binary null bytes");
        return Ok(s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        ensure!(bytes.len().is_multiple_of(2), "Invalid UTF-16BE keys file");
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        let s = String::from_utf16(&u16s).context("Invalid UTF-16BE text")?;
        ensure!(!s.contains('\0'), "Keys file contains binary null bytes");
        return Ok(s);
    }
    ensure!(
        !bytes.contains(&0),
        "Keys file contains binary null bytes"
    );
    let s = std::str::from_utf8(bytes).context("Keys file is not valid UTF-8")?;
    Ok(s.to_owned())
}

fn parse_hex_16_flexible(raw: &str) -> Option<[u8; 16]> {
    let unquoted = strip_outer_quotes(raw);
    let without_prefix = unquoted
        .strip_prefix("0x")
        .or_else(|| unquoted.strip_prefix("0X"))
        .unwrap_or(unquoted);
    let mut cleaned = String::with_capacity(32);
    for ch in without_prefix.chars() {
        if ch == ' ' || ch == '\t' || ch == '-' {
            continue;
        }
        if !ch.is_ascii_hexdigit() {
            return None;
        }
        cleaned.push(ch);
        if cleaned.len() > 32 {
            return None;
        }
    }
    if cleaned.len() != 32 {
        return None;
    }
    let decoded = hex::decode(&cleaned).ok()?;
    let mut key = [0u8; 16];
    key.copy_from_slice(&decoded);
    Some(key)
}

/// Parse user-supplied keys from `OpenOptions` (hex key, `keys.txt`, or 1024-byte `otp.bin`).
pub fn parse_user_keys(opts: &OpenOptions) -> Result<UserKeys> {
    let mut out = UserKeys {
        wiiu_common_key: opts.wiiu_common_key.filter(|k| !is_sentinel_key(k)),
        disc_keys: opts
            .disc_key
            .into_iter()
            .filter(|k| !is_sentinel_key(k))
            .collect(),
    };

    if let Some(ref kp_raw) = opts.keys_path {
        let cleaned_str = strip_outer_quotes(&kp_raw.to_string_lossy()).to_string();
        if cleaned_str.is_empty() {
            return Ok(out);
        }
        let kp = PathBuf::from(cleaned_str);
        let meta = metadata_long(&kp)
            .with_context(|| format!("Keys file not found: {}", kp.display()))?;
        ensure!(meta.is_file(), "Keys file not found: {}", kp.display());
        ensure!(
            meta.len() <= MAX_KEYS_FILE_BYTES,
            "Keys file {} is too large ({} bytes; max 1 MiB) — select keys.txt or 1024-byte otp.bin",
            kp.display(),
            meta.len()
        );

        let bytes = read_long(&kp)
            .with_context(|| format!("Failed to read keys file {}", kp.display()))?;
        let looks_binary_otp = bytes.len() == 1024
            && (kp
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
                || decode_keys_text(&bytes).is_err());

        if looks_binary_otp {
            // Wii U console otp.bin: Wii U Common Key resides at offset 0xE0..0xF0
            let mut key = [0u8; 16];
            key.copy_from_slice(&bytes[0xE0..0xF0]);
            ensure!(
                !is_sentinel_key(&key),
                "otp.bin at {} contains an all-0x00 or all-0xFF placeholder key at offset 0xE0",
                kp.display()
            );
            if out.wiiu_common_key.is_none() {
                out.wiiu_common_key = Some(key);
            }
        } else if let Ok(text) = decode_keys_text(&bytes) {
            let mut other_keys: Vec<[u8; 16]> = Vec::new();
            for raw_line in text.lines() {
                let trimmed = raw_line.trim_start_matches('\u{FEFF}').trim();
                if trimmed.is_empty()
                    || trimmed.starts_with('#')
                    || trimmed.starts_with("//")
                    || trimmed.starts_with(';')
                {
                    continue;
                }
                let (body, comment_part) = if let Some((l, r)) = trimmed.split_once('#') {
                    (l, r)
                } else if let Some((l, r)) = trimmed.split_once("//") {
                    (l, r)
                } else if let Some((l, r)) = trimmed.split_once(';') {
                    (l, r)
                } else {
                    (trimmed, "")
                };
                let (lhs_low, value_part) = if let Some((l, r)) = body.split_once('=') {
                    (l.trim().to_ascii_lowercase(), r.trim())
                } else if let Some((l, r)) = body.split_once(':') {
                    (l.trim().to_ascii_lowercase(), r.trim())
                } else {
                    (String::new(), body.trim())
                };

                if let Some(key) = parse_hex_16_flexible(value_part) {
                    if is_sentinel_key(&key) {
                        continue;
                    }
                    let c_low = comment_part.to_ascii_lowercase();
                    let is_common_hint = c_low.contains("common") || lhs_low.contains("common");
                    if is_common_hint && out.wiiu_common_key.is_none() {
                        out.wiiu_common_key = Some(key);
                    } else if !other_keys.contains(&key) {
                        other_keys.push(key);
                    }
                }
            }

            // Support bare single-line keys.txt (just 32 hex chars or `key = <32 hex>` with no comment)
            if out.wiiu_common_key.is_none() && other_keys.len() == 1 {
                out.wiiu_common_key = Some(other_keys.remove(0));
            }
            for k in other_keys {
                if !out.disc_keys.contains(&k) {
                    out.disc_keys.push(k);
                }
            }
        } else {
            bail!(
                "Unsupported binary keys file '{}' ({} bytes). Expected a 1024-byte console otp.bin or UTF-8 keys.txt.",
                kp.display(),
                bytes.len()
            );
        }
    }

    Ok(out)
}

const OTP_FILE_SIZE: u64 = 1024;

/// Probe `otp_dirs` for valid non-sentinel 1024-byte `otp.bin`/`OTP.BIN` files and
/// `keytxt_dirs` for valid `keys.txt`/`KEYS.TXT` files containing a Wii U Common Key.
/// Preserves search priority order (`otp.bin` candidates first, then `keys.txt`) and deduplicates.
pub fn discover_wiiu_key_candidates_in_dirs(
    otp_dirs: &[PathBuf],
    keytxt_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut found: Vec<PathBuf> = Vec::new();

    for dir in otp_dirs {
        for name in ["otp.bin", "OTP.BIN"] {
            let cand = dir.join(name);
            let Ok(meta) = metadata_long(&cand) else {
                continue;
            };
            if !meta.is_file() || meta.len() != OTP_FILE_SIZE {
                continue;
            }
            let opts = OpenOptions {
                keys_path: Some(cand.clone()),
                ..Default::default()
            };
            if !parse_user_keys(&opts).is_ok_and(|k| k.wiiu_common_key.is_some()) {
                continue;
            }
            let dedup_key = fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone());
            if seen.insert(dedup_key) {
                found.push(cand);
            }
        }
    }

    for dir in keytxt_dirs {
        for name in ["keys.txt", "KEYS.TXT"] {
            let cand = dir.join(name);
            let Ok(meta) = metadata_long(&cand) else {
                continue;
            };
            if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_KEYS_FILE_BYTES {
                continue;
            }
            let opts = OpenOptions {
                keys_path: Some(cand.clone()),
                ..Default::default()
            };
            if !parse_user_keys(&opts).is_ok_and(|k| k.wiiu_common_key.is_some()) {
                continue;
            }
            let dedup_key = fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone());
            if seen.insert(dedup_key) {
                found.push(cand);
            }
        }
    }

    found
}

/// Auto-discover valid Wii U Common Key files (`otp.bin` / `keys.txt`) across priority target
/// directories, mounted removable drives, and standard user / Parhelio / Cemu directories
/// (matching `acnh-wiiu-builder` discovery order). Never errors if none exist.
pub fn discover_wiiu_key_candidates(priority_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut otp_dirs: Vec<PathBuf> = Vec::new();
    let mut keytxt_dirs: Vec<PathBuf> = Vec::new();

    for dir in priority_dirs {
        if dir.as_os_str().is_empty() {
            continue;
        }
        otp_dirs.push(dir.clone());
        otp_dirs.push(dir.join("wiiu"));
        keytxt_dirs.push(dir.clone());
        keytxt_dirs.push(dir.join("wiiu"));
    }

    for drive in crate::drives::list_drives() {
        let mount = PathBuf::from(&drive.mount_path);
        otp_dirs.push(mount.clone());
        otp_dirs.push(mount.join("wiiu"));
        keytxt_dirs.push(mount.join("wiiu"));
        keytxt_dirs.push(mount);
    }

    if let Some(dl) = dirs::download_dir() {
        otp_dirs.push(dl);
    }
    if let Some(home) = dirs::home_dir() {
        otp_dirs.push(home.join("Downloads"));
        otp_dirs.push(home.join(".parhelio"));
        otp_dirs.push(home.join("Desktop"));
        keytxt_dirs.push(home.join(".parhelio"));
        let cemu_local = home.join(".local").join("share").join("Cemu");
        let cemu_mac = home.join("Library").join("Application Support").join("Cemu");
        otp_dirs.push(cemu_local.clone());
        otp_dirs.push(cemu_mac.clone());
        keytxt_dirs.push(cemu_local);
        keytxt_dirs.push(cemu_mac);
    }
    if let Some(desktop) = dirs::desktop_dir() {
        otp_dirs.push(desktop);
    }
    if let Some(data_dir) = dirs::data_dir() {
        let cemu_data = data_dir.join("Cemu");
        otp_dirs.push(cemu_data.clone());
        keytxt_dirs.push(cemu_data);
    }
    if let Some(config_dir) = dirs::config_dir() {
        let cemu_cfg = config_dir.join("Cemu");
        otp_dirs.push(cemu_cfg.clone());
        keytxt_dirs.push(cemu_cfg);
    }

    discover_wiiu_key_candidates_in_dirs(&otp_dirs, &keytxt_dirs)
}

// ============================================================================
// Path Normalization & Zip-Slip Protection
// ============================================================================

fn validate_path_segment(seg: &str, raw_context: &str) -> Result<()> {
    if seg.is_empty() || seg == "." || seg == ".." {
        bail!("Unsafe path traversal segment '{seg}' in '{raw_context}'");
    }
    if seg.contains(['/', '\\', ':', '\0']) || seg.chars().any(char::is_control) {
        bail!("Unsafe character in path segment '{seg}' of '{raw_context}'");
    }
    let mut comps = Path::new(seg).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => bail!("Non-normal path component '{seg}' in '{raw_context}'"),
    }
}

/// Normalize a virtual relative path (`/` separators, no leading `/`, no `..`, no drive letters, no control chars).
pub fn normalize_rel_path(raw: &str) -> Result<String> {
    if raw.contains('\0') {
        bail!("Path contains null byte");
    }
    let normalized = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        validate_path_segment(seg, raw)?;
        parts.push(seg);
    }
    Ok(parts.join("/"))
}

/// Zip-Slip sanitizer + macOS/Windows junk filter (pure Rust, zero Tauri dependency).
pub fn sanitize_zip_rel_path(raw_name: &str) -> Result<Option<String>> {
    if raw_name.contains('\0') {
        bail!("Archive entry contains null byte");
    }
    let normalized = raw_name.replace('\\', "/");
    if normalized.starts_with('/') {
        bail!("Zip-Slip absolute path rejected: {raw_name}");
    }
    let mut segments: Vec<&str> = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        validate_path_segment(seg, raw_name)?;
        segments.push(seg);
    }
    if segments.is_empty() {
        return Ok(None);
    }
    if segments.iter().any(|s| s.eq_ignore_ascii_case("__MACOSX")) {
        return Ok(None);
    }
    if let Some(&last) = segments.last() {
        if is_os_junk_name(last) {
            return Ok(None);
        }
    }
    Ok(Some(segments.join("/")))
}

// ============================================================================
// VirtualSource Trait
// ============================================================================

/// Unified read-only virtual filesystem trait implemented across every supported input format.
pub trait VirtualSource: Send + Sync {
    fn root_path(&self) -> &Path;
    fn kind(&self) -> InputKind;
    fn list_entries(&self) -> Result<Vec<VirtualEntry>>;

    fn list_files(&self) -> Result<Vec<String>> {
        Ok(self.list_entries()?.into_iter().map(|e| e.path).collect())
    }

    fn exists(&self, rel_path: &str) -> bool;
    fn file_size(&self, rel_path: &str) -> Result<u64>;
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>>;
    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>>;

    /// Random-access byte slice read (O(1) seek on local files, `.wua`, `.wuhb`, Godot PCK;
    /// streaming skip fallback for compressed ZIP entries).
    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let mut reader = self.open_reader(rel_path)?;
        let mut discard = offset;
        let mut skip_buf = [0u8; 16 * 1024];
        while discard > 0 {
            let step = (discard as usize).min(skip_buf.len());
            let n = reader.read(&mut skip_buf[..step])?;
            if n == 0 {
                return Ok(Vec::new());
            }
            discard -= n as u64;
        }
        let mut out = Vec::with_capacity(len.min(1024 * 1024));
        reader.take(len as u64).read_to_end(&mut out)?;
        Ok(out)
    }

    fn sha256_file(&self, rel_path: &str) -> Result<[u8; 32]> {
        let mut reader = self.open_reader(rel_path)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher.finalize().into())
    }

    /// Direct OS path when backed by a real host filesystem entry.
    fn host_path(&self, _rel_path: &str) -> Option<PathBuf> {
        None
    }

    /// Case-insensitive path lookup returning the canonical path inside this source.
    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let Ok(norm) = normalize_rel_path(rel_path) else {
            return None;
        };
        if self.exists(&norm) {
            return Some(norm);
        }
        let target = norm.to_ascii_lowercase();
        self.list_entries()
            .ok()?
            .into_iter()
            .find(|e| e.path.to_ascii_lowercase() == target)
            .map(|e| e.path)
    }
}

// ============================================================================
// Input Kind Detection & Single-Root WUP Unwrapping
// ============================================================================

/// Find an encrypted WUP directory at `dir` or inside up to 6 levels of single-child wrapper folders
/// (case-insensitive `title.tmd` / `TITLE.TMD`, skipping macOS/Windows junk files).
fn find_wup_root_dir(dir: &Path) -> Option<PathBuf> {
    let mut cur = dir.to_path_buf();
    let mut seen_canon = HashSet::new();
    if let Ok(c) = fs::canonicalize(long_path(&cur)) {
        seen_canon.insert(c);
    }

    for _depth in 0..=6 {
        let rd = read_dir_long(&cur).ok()?;
        let mut single_subdir: Option<PathBuf> = None;
        let mut non_junk_count = 0usize;

        for item in rd.flatten() {
            let os_name = item.file_name();
            let name = os_name.to_string_lossy();
            if is_os_junk_name(&name) {
                continue;
            }
            let child_path = cur.join(&os_name);
            if name.eq_ignore_ascii_case("title.tmd") && is_file_long(&child_path) {
                return Some(cur);
            }
            non_junk_count += 1;
            if non_junk_count == 1 && is_dir_long(&child_path) {
                single_subdir = Some(child_path);
            } else {
                single_subdir = None;
            }
        }

        let Some(next_dir) = single_subdir.filter(|_| non_junk_count == 1) else {
            return None;
        };
        if let Ok(c) = fs::canonicalize(long_path(&next_dir)) {
            if !seen_canon.insert(c) {
                return None; // Symlink cycle guard
            }
        }
        cur = next_dir;
    }

    None
}

/// Quickly classify an input path by extension / magic bytes without full indexing.
pub fn detect_input_kind(path: &Path) -> InputKind {
    if is_dir_long(path) {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            return InputKind::MacAppBundle;
        }
        if find_wup_root_dir(path).is_some() {
            return InputKind::EncryptedWup;
        }
        return InputKind::Directory;
    }

    if !is_file_long(path) {
        return InputKind::Unknown;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut head = [0u8; 16];
    let head_len = open_file_long(path)
        .and_then(|mut f| f.read(&mut head))
        .unwrap_or(0);

    if head_len >= 6 && &head[..6] == b"7z\xBC\xAF\x27\x1C" {
        return InputKind::SevenZip;
    }
    if head_len >= 4 {
        if &head[..4] == b"WUHB" {
            return InputKind::Wuhb;
        }
        if &head[..4] == b"WUX0" {
            return InputKind::Wux;
        }
        if &head[..4] == b"GDPC" {
            return InputKind::GodotPck;
        }
        if &head[..4] == b"PK\x03\x04" || &head[..4] == b"PK\x05\x06" {
            return InputKind::Zip;
        }
    }

    // Check trailing magic for ZArchive (.wua) or embedded Godot PCK (.exe / ELF)
    if let Ok(mut f) = open_file_long(path) {
        if let Ok(len) = f.metadata().map(|m| m.len()) {
            if len >= 144 && f.seek(SeekFrom::End(-8)).is_ok() {
                let mut tail8 = [0u8; 8];
                if f.read_exact(&mut tail8).is_ok() {
                    let ver = u32::from_be_bytes(tail8[0..4].try_into().unwrap());
                    let magic = u32::from_be_bytes(tail8[4..8].try_into().unwrap());
                    if ver == ZARCHIVE_VERSION1 && magic == ZARCHIVE_MAGIC {
                        return InputKind::Wua;
                    }
                }
            }
            if find_embedded_godot_pck_offset(&mut f, len).is_some() {
                return InputKind::GodotPck;
            }
            if len == 25_025_314_816 || ext == "wud" {
                return InputKind::Wud;
            }
        }
    }

    if head_len >= 2 && &head[..2] == b"MZ" {
        if looks_like_inno_setup(path) {
            return InputKind::InnoSetupExe;
        }
        return InputKind::WindowsExe;
    }

    match ext.as_str() {
        "zip" => InputKind::Zip,
        "7z" => InputKind::SevenZip,
        "wua" => InputKind::Wua,
        "wuhb" => InputKind::Wuhb,
        "wud" => InputKind::Wud,
        "wux" => InputKind::Wux,
        "pck" => InputKind::GodotPck,
        "rpx" => InputKind::Rpx,
        "exe" => InputKind::WindowsExe,
        _ => InputKind::SingleFile,
    }
}

fn probe_godot_trailer_at(f: &mut File, end_pos: u64) -> Option<u64> {
    if end_pos < 44 {
        return None;
    }
    let mut trailer = [0u8; 12];
    if f.seek(SeekFrom::Start(end_pos - 12)).is_err() || f.read_exact(&mut trailer).is_err() {
        return None;
    }
    if &trailer[8..12] != b"GDPC" {
        return None;
    }
    let pck_size = u64::from_le_bytes(trailer[0..8].try_into().ok()?);
    let pck_start = pck_size.checked_add(12).and_then(|t| end_pos.checked_sub(t))?;
    let mut probe = [0u8; 4];
    if f.seek(SeekFrom::Start(pck_start)).is_ok()
        && f.read_exact(&mut probe).is_ok()
        && &probe == b"GDPC"
    {
        return Some(pck_start);
    }
    None
}

fn find_embedded_godot_pck_offset(f: &mut File, file_len: u64) -> Option<u64> {
    if file_len < 32 {
        return None;
    }
    let mut orig_head4 = [0u8; 4];
    if f.seek(SeekFrom::Start(0)).is_err() || f.read_exact(&mut orig_head4).is_err() {
        return None;
    }
    if &orig_head4 == b"GDPC" {
        return Some(0);
    }

    // 1. Standard Godot appended trailer: [PCK][u64 LE pck_size]["GDPC"] at EOF
    if let Some(off) = probe_godot_trailer_at(f, file_len) {
        return Some(off);
    }

    let mut probe = [0u8; 4];

    // 2. Windows PE: Authenticode-signed trailer (before IMAGE_DIRECTORY_ENTRY_SECURITY) + PE section named "pck"/".pck"
    if &orig_head4[..2] == b"MZ" && file_len >= 0x40 && f.seek(SeekFrom::Start(0x3C)).is_ok() {
        let mut pe_off_b = [0u8; 4];
        if f.read_exact(&mut pe_off_b).is_ok() {
            let pe_off = u32::from_le_bytes(pe_off_b) as u64;
            if pe_off.checked_add(24).is_some_and(|e| e <= file_len)
                && f.seek(SeekFrom::Start(pe_off)).is_ok()
            {
                let mut coff = [0u8; 24];
                if f.read_exact(&mut coff).is_ok() && &coff[0..4] == b"PE\0\0" {
                    let num_sections = u16::from_le_bytes([coff[6], coff[7]]) as usize;
                    let opt_sz = u16::from_le_bytes([coff[20], coff[21]]) as u64;
                    let opt_off = pe_off + 24;

                    // 2a. Probe right before Authenticode certificate table (IMAGE_DIRECTORY_ENTRY_SECURITY = index 4)
                    if opt_sz >= 136
                        && opt_off.checked_add(opt_sz).is_some_and(|e| e <= file_len)
                        && f.seek(SeekFrom::Start(opt_off)).is_ok()
                    {
                        let read_len = opt_sz.min(256) as usize;
                        let mut opt = vec![0u8; read_len];
                        if f.read_exact(&mut opt).is_ok() {
                            let magic = u16::from_le_bytes([opt[0], opt[1]]);
                            let (rva_cnt_off, sec_dir_off) = match magic {
                                0x010B => (92usize, 96usize + 4 * 8),   // PE32
                                0x020B => (108usize, 112usize + 4 * 8), // PE32+
                                _ => (0, 0),
                            };
                            if sec_dir_off > 0 && sec_dir_off + 8 <= opt.len() {
                                let num_rvas = u32::from_le_bytes(
                                    opt[rva_cnt_off..rva_cnt_off + 4].try_into().unwrap(),
                                );
                                if num_rvas > 4 {
                                    // Security directory entry uses a raw FILE OFFSET (not RVA)
                                    let cert_off = u32::from_le_bytes(
                                        opt[sec_dir_off..sec_dir_off + 4].try_into().unwrap(),
                                    ) as u64;
                                    let cert_sz = u32::from_le_bytes(
                                        opt[sec_dir_off + 4..sec_dir_off + 8].try_into().unwrap(),
                                    ) as u64;
                                    if cert_off >= 44
                                        && cert_sz > 0
                                        && cert_off
                                            .checked_add(cert_sz)
                                            .is_some_and(|e| e <= file_len)
                                    {
                                        // Authenticode pads the binary to an 8-byte boundary before the cert table
                                        for pad in 0u64..=7 {
                                            let candidate_end = cert_off.saturating_sub(pad);
                                            if pad > 0 {
                                                let mut pad_bytes = [0u8; 7];
                                                if f.seek(SeekFrom::Start(candidate_end)).is_err()
                                                    || f.read_exact(&mut pad_bytes[..pad as usize])
                                                        .is_err()
                                                    || pad_bytes[..pad as usize]
                                                        .iter()
                                                        .any(|&b| b != 0)
                                                {
                                                    break;
                                                }
                                            }
                                            if let Some(pck_start) =
                                                probe_godot_trailer_at(f, candidate_end)
                                            {
                                                return Some(pck_start);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // 2b. PE section named "pck" or ".pck"
                    let Some(sec_table) = opt_off.checked_add(opt_sz) else {
                        return None;
                    };
                    for i in 0..num_sections.min(96) {
                        let Some(s_off) = sec_table.checked_add((i as u64) * 40) else {
                            break;
                        };
                        if s_off.checked_add(40).is_none_or(|e| e > file_len)
                            || f.seek(SeekFrom::Start(s_off)).is_err()
                        {
                            break;
                        }
                        let mut sh = [0u8; 40];
                        if f.read_exact(&mut sh).is_err() {
                            break;
                        }
                        let name = &sh[0..8];
                        let trimmed = name.split(|&b| b == 0).next().unwrap_or(&[]);
                        if trimmed == b"pck" || trimmed == b".pck" {
                            let raw_sz = u32::from_le_bytes(sh[16..20].try_into().ok()?) as u64;
                            let raw_ptr = u32::from_le_bytes(sh[20..24].try_into().ok()?) as u64;
                            if raw_ptr > 0
                                && raw_sz >= 32
                                && raw_ptr.checked_add(raw_sz).is_some_and(|e| e <= file_len)
                                && f.seek(SeekFrom::Start(raw_ptr)).is_ok()
                                && f.read_exact(&mut probe).is_ok()
                                && &probe == b"GDPC"
                            {
                                return Some(raw_ptr);
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Linux ELF section named "pck" or ".pck" (ELF32 / ELF64 little-endian)
    if &orig_head4 == b"\x7fELF" && file_len >= 64 && f.seek(SeekFrom::Start(0)).is_ok() {
        let mut eh = [0u8; 64];
        if f.read_exact(&mut eh).is_ok() && eh[5] == 1 {
            let is_64 = eh[4] == 2;
            let (shoff, shentsize, shnum, shstrndx) = if is_64 {
                (
                    u64::from_le_bytes(eh[40..48].try_into().ok()?),
                    u16::from_le_bytes([eh[58], eh[59]]) as u64,
                    u16::from_le_bytes([eh[60], eh[61]]) as usize,
                    u16::from_le_bytes([eh[62], eh[63]]) as usize,
                )
            } else if eh[4] == 1 {
                (
                    u32::from_le_bytes(eh[32..36].try_into().ok()?) as u64,
                    u16::from_le_bytes([eh[46], eh[47]]) as u64,
                    u16::from_le_bytes([eh[48], eh[49]]) as usize,
                    u16::from_le_bytes([eh[50], eh[51]]) as usize,
                )
            } else {
                return None;
            };
            let expected_shent = if is_64 { 64 } else { 40 };
            if shentsize == expected_shent
                && shoff > 0
                && shnum > 0
                && shnum <= 512
                && shstrndx < shnum
                && shoff
                    .checked_add((shnum as u64) * shentsize)
                    .is_some_and(|e| e <= file_len)
            {
                let mut table = vec![0u8; shnum * (shentsize as usize)];
                if f.seek(SeekFrom::Start(shoff)).is_ok() && f.read_exact(&mut table).is_ok() {
                    let read_sh_pair = |idx: usize| -> (u64, u64) {
                        let b = &table[idx * (shentsize as usize)..(idx + 1) * (shentsize as usize)];
                        if is_64 {
                            (
                                u64::from_le_bytes(b[24..32].try_into().unwrap()),
                                u64::from_le_bytes(b[32..40].try_into().unwrap()),
                            )
                        } else {
                            (
                                u32::from_le_bytes(b[16..20].try_into().unwrap()) as u64,
                                u32::from_le_bytes(b[20..24].try_into().unwrap()) as u64,
                            )
                        }
                    };
                    let (str_off, str_sz) = read_sh_pair(shstrndx);
                    if str_sz > 0
                        && str_sz <= 1024 * 1024
                        && str_off.checked_add(str_sz).is_some_and(|e| e <= file_len)
                        && f.seek(SeekFrom::Start(str_off)).is_ok()
                    {
                        let mut shstr = vec![0u8; str_sz as usize];
                        if f.read_exact(&mut shstr).is_ok() {
                            for i in 0..shnum {
                                let b = &table
                                    [i * (shentsize as usize)..(i + 1) * (shentsize as usize)];
                                let name_off =
                                    u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize;
                                if let Some(tail) = shstr.get(name_off..) {
                                    let end =
                                        tail.iter().position(|&c| c == 0).unwrap_or(tail.len());
                                    let sname = &tail[..end];
                                    if sname == b"pck" || sname == b".pck" {
                                        let (sec_off, sec_sz) = read_sh_pair(i);
                                        if sec_off > 0
                                            && sec_sz >= 32
                                            && sec_off
                                                .checked_add(sec_sz)
                                                .is_some_and(|e| e <= file_len)
                                            && f.seek(SeekFrom::Start(sec_off)).is_ok()
                                            && f.read_exact(&mut probe).is_ok()
                                            && &probe == b"GDPC"
                                        {
                                            return Some(sec_off);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

fn looks_like_inno_setup(path: &Path) -> bool {
    let Ok(mut f) = open_file_long(path) else {
        return false;
    };
    let scan_len = f
        .metadata()
        .map(|m| m.len().min(2 * 1024 * 1024))
        .unwrap_or(0) as usize;
    let mut buf = vec![0u8; scan_len];
    if f.read_exact(&mut buf).is_err() {
        return false;
    }
    buf.windows(6).any(|w| w == b"rDlPtS") || buf.windows(10).any(|w| w == b"Inno Setup")
}

/// Auto-detect and open ANY supported user input as a unified `VirtualSource`.
pub fn open_virtual_source(path: &Path, opts: &OpenOptions) -> Result<Arc<dyn VirtualSource>> {
    ensure!(
        exists_long(path),
        "Input path does not exist: {}",
        path.display()
    );
    let kind = detect_input_kind(path);
    let user_keys = parse_user_keys(opts)?;

    match kind {
        InputKind::Directory | InputKind::MacAppBundle => {
            Ok(Arc::new(DirectorySource::open(path, kind)?))
        }
        InputKind::EncryptedWup => {
            let wup_dir = find_wup_root_dir(path)
                .ok_or_else(|| anyhow!("WUP title.tmd not found in {}", path.display()))?;
            Ok(Arc::new(EncryptedWupSource::open_dir(
                path, &wup_dir, &user_keys,
            )?))
        }
        InputKind::Zip => {
            let zip_src = Arc::new(ZipSource::open(path)?);
            if let Some(wup_src) = EncryptedWupSource::try_open_from_zip(&zip_src, &user_keys)? {
                return Ok(Arc::new(wup_src));
            }
            Ok(zip_src)
        }
        InputKind::SevenZip => Ok(Arc::new(SevenZipSource::open(path)?)),
        InputKind::Wua => Ok(Arc::new(ZArchiveSource::open(path)?)),
        InputKind::Wuhb => Ok(Arc::new(WuhbSource::open(path)?)),
        InputKind::GodotPck => Ok(Arc::new(GodotPckSource::open(path)?)),
        InputKind::Wud | InputKind::Wux => {
            bail!(
                "Unsupported format ({:?}): Direct Wii U disc image (.wud/.wux) reading is not supported. Convert the disc image to a .wua archive in Cemu or unpack it to a decrypted game folder (code/content/meta), then select that instead.",
                kind
            );
        }
        InputKind::InnoSetupExe | InputKind::WindowsExe | InputKind::Rpx | InputKind::SingleFile => {
            Ok(Arc::new(SingleFileSource::open(path, kind)?))
        }
        InputKind::Unknown => bail!("Unsupported input path: {}", path.display()),
    }
}

// ============================================================================
// 1. DirectorySource (regular folder + macOS `.app` bundle)
// ============================================================================

struct DirectorySource {
    root: PathBuf,
    kind: InputKind,
    entries: Vec<VirtualEntry>,
    index: HashMap<String, usize>,
    ci_index: HashMap<String, usize>,
}

impl DirectorySource {
    fn open(root: &Path, kind: InputKind) -> Result<Self> {
        let mut entries = Vec::new();
        let mut ancestors = HashSet::new();
        if let Ok(canon) = fs::canonicalize(long_path(root)) {
            ancestors.insert(canon);
        }
        Self::walk(root, "", &mut entries, &mut ancestors, true, 0)?;
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        let mut index = HashMap::with_capacity(entries.len());
        let mut ci_index = HashMap::with_capacity(entries.len());
        for (i, e) in entries.iter().enumerate() {
            index.insert(e.path.clone(), i);
            ci_index.insert(e.path.to_ascii_lowercase(), i);
        }
        Ok(Self {
            root: root.to_path_buf(),
            kind,
            entries,
            index,
            ci_index,
        })
    }

    fn walk(
        dir: &Path,
        rel_prefix: &str,
        entries: &mut Vec<VirtualEntry>,
        ancestors: &mut HashSet<PathBuf>,
        is_root: bool,
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < 64, "Directory nesting too deep (> 64 levels)");
        let rd = match read_dir_long(dir) {
            Ok(rd) => rd,
            Err(e) if is_root => {
                return Err(e).with_context(|| format!("Failed to read directory {}", dir.display()));
            }
            Err(_) => return Ok(()),
        };

        for item in rd.flatten() {
            ensure!(
                entries.len() < MAX_DIR_ENTRIES,
                "Directory exceeds maximum supported entry count ({MAX_DIR_ENTRIES})"
            );
            let os_name = item.file_name();
            let name = os_name.to_string_lossy().to_string();
            if is_os_junk_name(&name) {
                continue;
            }
            // Join onto `dir` (not `item.path()`) so Windows `\\?\` never leaks into relative paths
            let child_path = dir.join(&os_name);
            let child_rel = if rel_prefix.is_empty() {
                name
            } else {
                format!("{rel_prefix}/{name}")
            };

            let Ok(ft) = item.file_type() else { continue };
            if ft.is_dir() {
                let canon_opt = fs::canonicalize(long_path(&child_path)).ok();
                if let Some(ref canon) = canon_opt {
                    if !ancestors.insert(canon.clone()) {
                        continue;
                    }
                }
                let res = Self::walk(&child_path, &child_rel, entries, ancestors, false, depth + 1);
                if let Some(canon) = canon_opt {
                    ancestors.remove(&canon);
                }
                res?;
            } else if ft.is_file() {
                let size = metadata_long(&child_path).map(|m| m.len()).unwrap_or(0);
                entries.push(VirtualEntry {
                    path: child_rel,
                    size,
                });
            } else if ft.is_symlink() {
                // Follow symlinks safely with a canonical-dir cycle guard
                let Ok(meta) = metadata_long(&child_path) else {
                    continue; // Broken symlink
                };
                if meta.is_dir() {
                    let Ok(canon) = fs::canonicalize(long_path(&child_path)) else {
                        continue;
                    };
                    if !ancestors.insert(canon.clone()) {
                        continue; // Cycle detected
                    }
                    let res =
                        Self::walk(&child_path, &child_rel, entries, ancestors, false, depth + 1);
                    ancestors.remove(&canon);
                    res?;
                } else if meta.is_file() {
                    entries.push(VirtualEntry {
                        path: child_rel,
                        size: meta.len(),
                    });
                }
            }
        }
        Ok(())
    }

    fn resolve(&self, rel_path: &str) -> Result<PathBuf> {
        let norm = normalize_rel_path(rel_path)?;
        ensure!(self.index.contains_key(&norm), "File not found: {norm}");
        Ok(join_rel_segments(&self.root, &norm))
    }
}

impl VirtualSource for DirectorySource {
    fn root_path(&self) -> &Path {
        &self.root
    }

    fn kind(&self) -> InputKind {
        self.kind
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self.entries.clone())
    }

    fn exists(&self, rel_path: &str) -> bool {
        normalize_rel_path(rel_path)
            .map(|n| self.index.contains_key(&n))
            .unwrap_or(false)
    }

    fn file_size(&self, rel_path: &str) -> Result<u64> {
        let norm = normalize_rel_path(rel_path)?;
        let idx = *self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("File not found: {norm}"))?;
        Ok(self.entries[idx].size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let full = self.resolve(rel_path)?;
        Ok(read_long(&full)?)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let full = self.resolve(rel_path)?;
        Ok(Box::new(open_file_long(&full)?))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let full = self.resolve(rel_path)?;
        let mut f = open_file_long(&full)?;
        let file_len = f.metadata()?.len();
        if offset >= file_len || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (file_len - offset).min(len as u64) as usize;
        f.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0u8; avail];
        f.read_exact(&mut buf)?;
        Ok(buf)
    }

    fn host_path(&self, rel_path: &str) -> Option<PathBuf> {
        self.resolve(rel_path).ok()
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.index.contains_key(&norm) {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        Some(self.entries[idx].path.clone())
    }
}

// ============================================================================
// 2. ZipSource (Zip-Slip sanitized, O(1) indexed, streaming, CRC-32 verified)
// ============================================================================

#[derive(Clone)]
struct ZipEntryMeta {
    zip_idx: usize,
    data_start: u64,
    compressed_size: u64,
    uncompressed_size: u64,
    compression: zip::CompressionMethod,
    crc32: u32,
    encrypted: bool,
}

struct ZipSource {
    root: PathBuf,
    entries: Vec<VirtualEntry>,
    metas: Vec<ZipEntryMeta>,
    index: HashMap<String, usize>,
    ci_index: HashMap<String, usize>,
}

impl ZipSource {
    fn open(path: &Path) -> Result<Self> {
        let f = open_file_long(path)
            .with_context(|| format!("Failed to open ZIP archive {}", path.display()))?;
        let file_len = f.metadata()?.len();
        let mut archive = ZipArchive::new(f)?;
        let cap = archive.len().min(4096);
        let mut entries: Vec<VirtualEntry> = Vec::with_capacity(cap);
        let mut metas: Vec<ZipEntryMeta> = Vec::with_capacity(cap);
        let mut index: HashMap<String, usize> = HashMap::with_capacity(cap);
        let mut ci_index: HashMap<String, usize> = HashMap::with_capacity(cap);

        for zidx in 0..archive.len() {
            let entry = archive.by_index_raw(zidx)?;
            let is_dir = entry.is_dir();
            let raw_name = entry.name().to_string();
            let Some(norm) = sanitize_zip_rel_path(&raw_name)? else {
                continue;
            };
            if is_dir {
                continue;
            }
            let data_start = entry.data_start();
            let compressed_size = entry.compressed_size();
            let uncompressed_size = entry.size();
            let compression = entry.compression();
            let crc32 = entry.crc32();
            let encrypted = entry.encrypted();

            ensure!(
                data_start
                    .checked_add(compressed_size)
                    .is_some_and(|e| e <= file_len),
                "ZIP entry '{norm}' compressed data extends past EOF"
            );
            if compression == zip::CompressionMethod::Stored && !encrypted {
                ensure!(
                    compressed_size == uncompressed_size,
                    "ZIP Stored entry '{norm}' size mismatch (compressed={compressed_size} != uncompressed={uncompressed_size})"
                );
            }

            let meta = ZipEntryMeta {
                zip_idx: zidx,
                data_start,
                compressed_size,
                uncompressed_size,
                compression,
                crc32,
                encrypted,
            };

            if let Some(&old_eidx) = index.get(&norm) {
                entries[old_eidx].size = uncompressed_size;
                metas[old_eidx] = meta;
            } else {
                let eidx = entries.len();
                let ci_key = norm.to_ascii_lowercase();
                entries.push(VirtualEntry {
                    path: norm.clone(),
                    size: uncompressed_size,
                });
                metas.push(meta);
                index.insert(norm, eidx);
                ci_index.insert(ci_key, eidx);
            }
        }

        Ok(Self {
            root: path.to_path_buf(),
            entries,
            metas,
            index,
            ci_index,
        })
    }

    fn meta_for(&self, rel_path: &str) -> Result<(String, &ZipEntryMeta)> {
        let norm = normalize_rel_path(rel_path)?;
        let &eidx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZIP entry not found: {norm}"))?;
        Ok((norm, &self.metas[eidx]))
    }

    fn open_entry_reader(&self, norm: &str, meta: &ZipEntryMeta) -> Result<Box<dyn Read + Send>> {
        ensure!(
            !meta.encrypted,
            "Encrypted/password-protected ZIP entries are not supported: {norm}"
        );
        match meta.compression {
            zip::CompressionMethod::Stored => {
                let mut f = open_file_long(&self.root)?;
                f.seek(SeekFrom::Start(meta.data_start))?;
                let slice = StoredSliceReader {
                    file: f,
                    remaining: meta.compressed_size,
                };
                Ok(Box::new(ZipVerifiedReader::new(
                    slice,
                    meta.crc32,
                    meta.uncompressed_size,
                    norm.to_string(),
                )))
            }
            zip::CompressionMethod::Deflated => {
                let mut f = open_file_long(&self.root)?;
                f.seek(SeekFrom::Start(meta.data_start))?;
                let slice = StoredSliceReader {
                    file: f,
                    remaining: meta.compressed_size,
                };
                let dec = flate2::read::DeflateDecoder::new(BufReader::with_capacity(
                    64 * 1024,
                    slice,
                ));
                Ok(Box::new(ZipVerifiedReader::new(
                    dec,
                    meta.crc32,
                    meta.uncompressed_size,
                    norm.to_string(),
                )))
            }
            zip::CompressionMethod::Zstd => {
                let mut f = open_file_long(&self.root)?;
                f.seek(SeekFrom::Start(meta.data_start))?;
                let slice = StoredSliceReader {
                    file: f,
                    remaining: meta.compressed_size,
                };
                let dec = zstd::stream::read::Decoder::new(BufReader::with_capacity(
                    64 * 1024,
                    slice,
                ))
                .with_context(|| format!("Failed to initialize Zstd decoder for ZIP entry '{norm}'"))?;
                Ok(Box::new(ZipVerifiedReader::new(
                    dec,
                    meta.crc32,
                    meta.uncompressed_size,
                    norm.to_string(),
                )))
            }
            _ => {
                // Rare ZIP codecs (Deflate64, Bzip2, etc.): bounded fallback via ZipArchive
                let mut archive = ZipArchive::new(open_file_long(&self.root)?)?;
                let entry = archive.by_index(meta.zip_idx)?;
                let mut buf =
                    Vec::with_capacity(meta.uncompressed_size.min(MAX_PREALLOC_BYTES as u64) as usize);
                entry
                    .take(meta.uncompressed_size.saturating_add(1))
                    .read_to_end(&mut buf)?;
                ensure!(
                    buf.len() as u64 == meta.uncompressed_size,
                    "ZIP entry '{norm}' decompressed size mismatch (got {}, expected {})",
                    buf.len(),
                    meta.uncompressed_size
                );
                Ok(Box::new(Cursor::new(buf)))
            }
        }
    }
}

struct StoredSliceReader {
    file: File,
    remaining: u64,
}

impl Read for StoredSliceReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Ok(0);
        }
        let want = (buf.len() as u64).min(self.remaining) as usize;
        let n = self.file.read(&mut buf[..want])?;
        if n == 0 && self.remaining > 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Unexpected EOF reading stored slice",
            ));
        }
        self.remaining -= n as u64;
        Ok(n)
    }
}

/// Streaming ZIP entry reader that enforces exact uncompressed size (blocking decompression bombs)
/// and verifies CRC-32 on EOF for Stored, Deflated, and Zstd entries.
struct ZipVerifiedReader<R: Read> {
    inner: R,
    hasher: crc32fast::Hasher,
    expected_crc32: u32,
    expected_size: u64,
    bytes_read: u64,
    verified: bool,
    path_label: String,
}

impl<R: Read> ZipVerifiedReader<R> {
    fn new(inner: R, expected_crc32: u32, expected_size: u64, path_label: String) -> Self {
        Self {
            inner,
            hasher: crc32fast::Hasher::new(),
            expected_crc32,
            expected_size,
            bytes_read: 0,
            verified: false,
            path_label,
        }
    }
}

impl<R: Read> Read for ZipVerifiedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.verified || buf.is_empty() {
            return Ok(0);
        }
        let rem_plus_one = (self.expected_size - self.bytes_read).saturating_add(1);
        let want = (buf.len() as u64).min(rem_plus_one) as usize;
        let n = self.inner.read(&mut buf[..want])?;
        if n == 0 {
            if self.bytes_read != self.expected_size {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    format!(
                        "ZIP entry '{}' truncated (got {} bytes, expected {})",
                        self.path_label, self.bytes_read, self.expected_size
                    ),
                ));
            }
            let actual_crc = self.hasher.clone().finalize();
            if actual_crc != self.expected_crc32 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "ZIP entry '{}' CRC-32 mismatch (got {:08x}, expected {:08x})",
                        self.path_label, actual_crc, self.expected_crc32
                    ),
                ));
            }
            self.verified = true;
            return Ok(0);
        }
        let new_total = self.bytes_read.saturating_add(n as u64);
        if new_total > self.expected_size {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "ZIP entry '{}' exceeded declared uncompressed size {} (possible decompression bomb)",
                    self.path_label, self.expected_size
                ),
            ));
        }
        self.hasher.update(&buf[..n]);
        self.bytes_read = new_total;
        Ok(n)
    }
}

impl VirtualSource for ZipSource {
    fn root_path(&self) -> &Path {
        &self.root
    }

    fn kind(&self) -> InputKind {
        InputKind::Zip
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self.entries.clone())
    }

    fn exists(&self, rel_path: &str) -> bool {
        normalize_rel_path(rel_path)
            .map(|n| self.index.contains_key(&n))
            .unwrap_or(false)
    }

    fn file_size(&self, rel_path: &str) -> Result<u64> {
        let (_, meta) = self.meta_for(rel_path)?;
        Ok(meta.uncompressed_size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let (norm, meta) = self.meta_for(rel_path)?;
        let reader = self.open_entry_reader(&norm, meta)?;
        let mut out =
            Vec::with_capacity(meta.uncompressed_size.min(MAX_PREALLOC_BYTES as u64) as usize);
        reader
            .take(meta.uncompressed_size.saturating_add(1))
            .read_to_end(&mut out)?;
        ensure!(
            out.len() as u64 == meta.uncompressed_size,
            "ZIP entry '{norm}' size mismatch (got {}, expected {})",
            out.len(),
            meta.uncompressed_size
        );
        Ok(out)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let (norm, meta) = self.meta_for(rel_path)?;
        self.open_entry_reader(&norm, meta)
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let (norm, meta) = self.meta_for(rel_path)?;
        ensure!(
            !meta.encrypted,
            "Encrypted/password-protected ZIP entries are not supported: {norm}"
        );
        if offset >= meta.uncompressed_size || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (meta.uncompressed_size - offset).min(len as u64) as usize;
        if meta.compression == zip::CompressionMethod::Stored {
            let mut f = open_file_long(&self.root)?;
            let seek_pos = meta
                .data_start
                .checked_add(offset)
                .context("ZIP stored entry offset overflow")?;
            f.seek(SeekFrom::Start(seek_pos))?;
            let mut out = vec![0u8; avail];
            f.read_exact(&mut out)?;
            if offset == 0 && avail as u64 == meta.uncompressed_size {
                let actual_crc = crc32fast::hash(&out);
                ensure!(
                    actual_crc == meta.crc32,
                    "ZIP Stored entry '{norm}' CRC-32 mismatch (got {:08x}, expected {:08x})",
                    actual_crc,
                    meta.crc32
                );
            }
            return Ok(out);
        }
        let mut reader = self.open_entry_reader(&norm, meta)?;
        io::copy(&mut (&mut reader).take(offset), &mut io::sink())?;
        let mut out = vec![0u8; avail];
        reader.read_exact(&mut out)?;
        Ok(out)
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.index.contains_key(&norm) {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        Some(self.entries[idx].path.clone())
    }
}

// ============================================================================
// 2b. SevenZipSource (`.7z` via `sevenz_rust2`, Zip-Slip safe, lazy extraction)
// ============================================================================

struct SevenZipSource {
    root: PathBuf,
    entries: Vec<VirtualEntry>,
    index: HashMap<String, usize>,
    ci_index: HashMap<String, usize>,
    /// Lazily populated temp directory holding extracted files so solid `.7z` archives
    /// are decoded in a single O(N) pass instead of O(N²) per-file re-decoding.
    extracted: Mutex<Option<Arc<tempfile::TempDir>>>,
}

fn map_sevenz_error(err: sevenz_rust2::Error, path: &Path) -> anyhow::Error {
    match err {
        sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_) => {
            anyhow!(
                "Encrypted/password-protected .7z archive is not supported: {}. Extract the archive first and select the unpacked folder.",
                path.display()
            )
        }
        sevenz_rust2::Error::UnsupportedCompressionMethod(ref m)
            if m.to_ascii_uppercase().contains("AES") =>
        {
            anyhow!(
                "Encrypted/password-protected .7z archive is not supported: {}. Extract the archive first and select the unpacked folder.",
                path.display()
            )
        }
        other => anyhow!("Failed to read .7z archive {}: {other}", path.display()),
    }
}

impl SevenZipSource {
    fn open(path: &Path) -> Result<Self> {
        let file = open_file_long(path)
            .with_context(|| format!("Failed to open .7z archive {}", path.display()))?;
        let reader = ArchiveReader::new_with_memory_limit(
            file,
            Password::empty(),
            SEVENZ_MAX_MEM_LIMIT_KB,
        )
        .map_err(|e| map_sevenz_error(e, path))?;

        let archive = reader.archive();
        let cap = archive.files.len().min(4096);
        let mut entries: Vec<VirtualEntry> = Vec::with_capacity(cap);
        let mut index: HashMap<String, usize> = HashMap::with_capacity(cap);
        let mut ci_index: HashMap<String, usize> = HashMap::with_capacity(cap);

        for (file_idx, entry) in archive.files.iter().enumerate() {
            if archive.is_file_encrypted(file_idx) {
                bail!(
                    "Encrypted/password-protected .7z archive is not supported: {}. Extract the archive first and select the unpacked folder.",
                    path.display()
                );
            }
            let Some(norm) = sanitize_zip_rel_path(entry.name())? else {
                continue;
            };
            if entry.is_directory() {
                continue;
            }
            let sz = entry.size();
            if let Some(&old_eidx) = index.get(&norm) {
                entries[old_eidx].size = sz;
            } else {
                let eidx = entries.len();
                let ci_key = norm.to_ascii_lowercase();
                entries.push(VirtualEntry {
                    path: norm.clone(),
                    size: sz,
                });
                index.insert(norm, eidx);
                ci_index.insert(ci_key, eidx);
            }
        }

        Ok(Self {
            root: path.to_path_buf(),
            entries,
            index,
            ci_index,
            extracted: Mutex::new(None),
        })
    }

    fn ensure_extracted(&self) -> Result<Arc<tempfile::TempDir>> {
        let mut guard = self
            .extracted
            .lock()
            .map_err(|_| anyhow!("SevenZip extraction mutex poisoned"))?;
        if let Some(ref td) = *guard {
            return Ok(Arc::clone(td));
        }

        let td = tempfile::Builder::new()
            .prefix(".parhelio-7z-")
            .tempdir()
            .context("Failed to create temp directory for .7z extraction")?;

        let file = open_file_long(&self.root)?;
        let mut reader = ArchiveReader::new_with_memory_limit(
            file,
            Password::empty(),
            SEVENZ_MAX_MEM_LIMIT_KB,
        )
        .map_err(|e| map_sevenz_error(e, &self.root))?;

        let mut buf = vec![0u8; 64 * 1024];
        let mut callback_err: Option<anyhow::Error> = None;

        let res = reader.for_each_entries_with_decision(|entry, data_reader| {
            let norm = match sanitize_zip_rel_path(entry.name()) {
                Ok(Some(n)) => n,
                Ok(None) => return Ok(EntryDecision::Continue),
                Err(e) => {
                    callback_err = Some(e);
                    return Ok(EntryDecision::Stop);
                }
            };
            if entry.is_directory() {
                return Ok(EntryDecision::Continue);
            }
            let out_path = join_rel_segments(td.path(), &norm);
            if let Some(parent) = out_path.parent() {
                if let Err(e) = create_dir_all_long(parent) {
                    callback_err = Some(
                        anyhow::Error::from(e)
                            .context(format!("Failed to create dir {}", parent.display())),
                    );
                    return Ok(EntryDecision::Stop);
                }
            }
            let out_file = match create_file_long(&out_path) {
                Ok(f) => f,
                Err(e) => {
                    callback_err = Some(
                        anyhow::Error::from(e)
                            .context(format!("Failed to create {}", out_path.display())),
                    );
                    return Ok(EntryDecision::Stop);
                }
            };
            let mut writer = BufWriter::with_capacity(64 * 1024, out_file);
            let declared = entry.size();
            let mut written = 0u64;
            let mut limited = data_reader.take(declared.saturating_add(1));
            loop {
                let n = match limited.read(&mut buf) {
                    Ok(n) => n,
                    Err(e) => {
                        callback_err = Some(
                            anyhow::Error::from(e)
                                .context(format!("Failed reading .7z entry '{norm}'")),
                        );
                        return Ok(EntryDecision::Stop);
                    }
                };
                if n == 0 {
                    break;
                }
                written = written.saturating_add(n as u64);
                if written > declared {
                    callback_err = Some(anyhow!(
                        ".7z entry '{norm}' exceeded declared size {declared} (possible decompression bomb)"
                    ));
                    return Ok(EntryDecision::Stop);
                }
                if let Err(e) = writer.write_all(&buf[..n]) {
                    callback_err = Some(
                        anyhow::Error::from(e)
                            .context(format!("Failed writing {}", out_path.display())),
                    );
                    return Ok(EntryDecision::Stop);
                }
            }
            if let Err(e) = writer.flush() {
                callback_err = Some(anyhow::Error::from(e));
                return Ok(EntryDecision::Stop);
            }
            if written != declared {
                callback_err = Some(anyhow!(
                    ".7z entry '{norm}' size mismatch (extracted {written}, expected {declared})"
                ));
                return Ok(EntryDecision::Stop);
            }
            Ok(EntryDecision::Continue)
        });

        if let Some(err) = callback_err {
            return Err(err);
        }
        res.map_err(|e| map_sevenz_error(e, &self.root))?;

        let arc = Arc::new(td);
        *guard = Some(Arc::clone(&arc));
        Ok(arc)
    }

    fn resolve_extracted(&self, rel_path: &str) -> Result<(PathBuf, Arc<tempfile::TempDir>)> {
        let norm = normalize_rel_path(rel_path)?;
        ensure!(self.index.contains_key(&norm), ".7z entry not found: {norm}");
        let td = self.ensure_extracted()?;
        let p = join_rel_segments(td.path(), &norm);
        Ok((p, td))
    }
}

struct GuardedFileReader {
    file: File,
    _guard: Arc<tempfile::TempDir>,
}

impl Read for GuardedFileReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }
}

impl VirtualSource for SevenZipSource {
    fn root_path(&self) -> &Path {
        &self.root
    }

    fn kind(&self) -> InputKind {
        InputKind::SevenZip
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self.entries.clone())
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
            .ok_or_else(|| anyhow!(".7z entry not found: {norm}"))?;
        Ok(self.entries[idx].size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let (path, _td) = self.resolve_extracted(rel_path)?;
        Ok(read_long(&path)?)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let (path, td) = self.resolve_extracted(rel_path)?;
        let file = open_file_long(&path)?;
        Ok(Box::new(GuardedFileReader { file, _guard: td }))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let (path, _td) = self.resolve_extracted(rel_path)?;
        let mut f = open_file_long(&path)?;
        let file_len = f.metadata()?.len();
        if offset >= file_len || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (file_len - offset).min(len as u64) as usize;
        f.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0u8; avail];
        f.read_exact(&mut buf)?;
        Ok(buf)
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.index.contains_key(&norm) {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        Some(self.entries[idx].path.clone())
    }
}

// ============================================================================
// 3. ZArchiveSource (`.wua` Cemu ZArchive — 100% Pure Rust + `ruzstd`)
// ============================================================================

const ZARCHIVE_MAGIC: u32 = 0x169f_52d6;
const ZARCHIVE_VERSION1: u32 = 0x61bf_3a01;
const ZARCHIVE_BLOCK_SIZE: usize = 64 * 1024;
const ZARCHIVE_ENTRIES_PER_REC: usize = 16;

#[derive(Clone)]
struct ZOffsetRecord {
    base_offset: u64,
    sizes: [u16; ZARCHIVE_ENTRIES_PER_REC], // stored as compressed_size - 1
}

#[derive(Clone)]
struct ZFileInfo {
    path: String,
    offset: u64,
    size: u64,
}

struct ZArchiveShared {
    path: PathBuf,
    /// Reusable file handle protected by mutex so block misses never reopen the OS file.
    file: Mutex<File>,
    compressed_data_offset: u64,
    compressed_data_size: u64,
    offset_records: Vec<ZOffsetRecord>,
    /// Small block cache (up to 64 blocks = 4 MiB) for fast sequential & random access.
    cache: Mutex<HashMap<u64, Arc<[u8]>>>,
}

impl ZArchiveShared {
    fn load_block(&self, block_idx: u64) -> Result<Arc<[u8]>> {
        {
            let guard = self.cache.lock().unwrap_or_else(|p| {
                let mut g = p.into_inner();
                g.clear();
                g
            });
            if let Some(hit) = guard.get(&block_idx) {
                return Ok(Arc::clone(hit));
            }
        }

        let rec_idx = usize::try_from(block_idx / ZARCHIVE_ENTRIES_PER_REC as u64)
            .context("ZArchive block record index overflow")?;
        let sub_idx = (block_idx % ZARCHIVE_ENTRIES_PER_REC as u64) as usize;
        let rec = self
            .offset_records
            .get(rec_idx)
            .context("ZArchive block index out of range")?;

        let mut rel_off = rec.base_offset;
        for i in 0..sub_idx {
            rel_off = rel_off
                .checked_add(u64::from(rec.sizes[i]) + 1)
                .context("ZArchive block offset overflow")?;
        }
        let comp_size = usize::from(rec.sizes[sub_idx]) + 1;
        ensure!(
            rel_off
                .checked_add(comp_size as u64)
                .is_some_and(|e| e <= self.compressed_data_size),
            "ZArchive compressed block exceeds compressed data section"
        );
        let abs_pos = self
            .compressed_data_offset
            .checked_add(rel_off)
            .context("ZArchive compressed offset overflow")?;

        let mut raw = vec![0u8; comp_size];
        {
            let mut f = self
                .file
                .lock()
                .map_err(|_| anyhow!("ZArchive file handle lock poisoned"))?;
            f.seek(SeekFrom::Start(abs_pos))?;
            f.read_exact(&mut raw)?;
        }

        let decompressed: Vec<u8> = if comp_size == ZARCHIVE_BLOCK_SIZE {
            raw
        } else {
            let dec = StreamingDecoder::new(Cursor::new(&raw))
                .map_err(|e| anyhow!("ZArchive zstd init error: {e:?}"))?;
            let mut out = Vec::with_capacity(ZARCHIVE_BLOCK_SIZE);
            dec.take(ZARCHIVE_BLOCK_SIZE as u64 + 1)
                .read_to_end(&mut out)
                .map_err(|e| anyhow!("ZArchive zstd decode error: {e}"))?;
            ensure!(
                out.len() <= ZARCHIVE_BLOCK_SIZE,
                "ZArchive decompressed block exceeded {} bytes (possible decompression bomb)",
                ZARCHIVE_BLOCK_SIZE
            );
            out
        };

        let arc: Arc<[u8]> = Arc::from(decompressed.into_boxed_slice());
        {
            let mut guard = self.cache.lock().unwrap_or_else(|p| {
                let mut g = p.into_inner();
                g.clear();
                g
            });
            if guard.len() >= 64 {
                guard.clear();
            }
            guard.insert(block_idx, Arc::clone(&arc));
        }
        Ok(arc)
    }

    fn read_at(
        &self,
        file_offset: u64,
        file_size: u64,
        rel_offset: u64,
        out: &mut [u8],
    ) -> Result<usize> {
        if rel_offset >= file_size || out.is_empty() {
            return Ok(0);
        }
        let to_read = (file_size - rel_offset).min(out.len() as u64) as usize;
        let mut raw_pos = file_offset
            .checked_add(rel_offset)
            .context("ZArchive read position overflow")?;
        let mut done = 0usize;
        while done < to_read {
            let blk_idx = raw_pos / ZARCHIVE_BLOCK_SIZE as u64;
            let blk_off = (raw_pos % ZARCHIVE_BLOCK_SIZE as u64) as usize;
            let blk = self.load_block(blk_idx)?;
            let step = (to_read - done).min(blk.len().saturating_sub(blk_off));
            ensure!(step > 0, "ZArchive decompressed block shorter than expected");
            out[done..done + step].copy_from_slice(&blk[blk_off..blk_off + step]);
            raw_pos = raw_pos
                .checked_add(step as u64)
                .context("ZArchive read position overflow")?;
            done += step;
        }
        Ok(done)
    }
}

struct ZArchiveReaderStream {
    shared: Arc<ZArchiveShared>,
    file_offset: u64,
    file_size: u64,
    pos: u64,
}

impl Read for ZArchiveReaderStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self
            .shared
            .read_at(self.file_offset, self.file_size, self.pos, buf)
            .map_err(io::Error::other)?;
        self.pos += n as u64;
        Ok(n)
    }
}

struct ZArchiveSource {
    shared: Arc<ZArchiveShared>,
    files: Vec<ZFileInfo>,
    index: HashMap<String, usize>,
    ci_index: HashMap<String, usize>,
}

impl ZArchiveSource {
    fn read_name(name_table: &[u8], offset: u32) -> Result<String> {
        if offset == 0x7FFF_FFFF {
            return Ok(String::new());
        }
        let off = offset as usize;
        ensure!(off < name_table.len(), "ZArchive name offset out of bounds");
        let b0 = name_table[off];
        let (len, start) = if (b0 & 0x80) != 0 {
            ensure!(off + 1 < name_table.len(), "ZArchive extended name truncated");
            let len = usize::from(b0 & 0x7F) | (usize::from(name_table[off + 1]) << 7);
            (len, off + 2)
        } else {
            (usize::from(b0 & 0x7F), off + 1)
        };
        ensure!(
            start.checked_add(len).is_some_and(|e| e <= name_table.len()),
            "ZArchive name extends past table"
        );
        Ok(String::from_utf8_lossy(&name_table[start..start + len]).into_owned())
    }

    fn open(path: &Path) -> Result<Self> {
        let mut f = open_file_long(path)
            .with_context(|| format!("Failed to open ZArchive {}", path.display()))?;
        let file_size = f.metadata()?.len();
        ensure!(file_size > 144, "ZArchive file is too small");

        let mut footer = [0u8; 144];
        f.seek(SeekFrom::End(-144))?;
        f.read_exact(&mut footer)?;

        let read_pair = |off: usize| -> (u64, u64) {
            let o = u64::from_be_bytes(footer[off..off + 8].try_into().unwrap());
            let s = u64::from_be_bytes(footer[off + 8..off + 16].try_into().unwrap());
            (o, s)
        };
        let (comp_off, comp_sz) = read_pair(0);
        let (rec_off, rec_sz) = read_pair(16);
        let (name_off, name_sz) = read_pair(32);
        let (tree_off, tree_sz) = read_pair(48);
        let total_size = u64::from_be_bytes(footer[128..136].try_into()?);
        let version = u32::from_be_bytes(footer[136..140].try_into()?);
        let magic = u32::from_be_bytes(footer[140..144].try_into()?);

        ensure!(magic == ZARCHIVE_MAGIC, "Invalid ZArchive magic");
        ensure!(version == ZARCHIVE_VERSION1, "Unsupported ZArchive version");
        ensure!(total_size == file_size, "ZArchive totalSize mismatch");
        ensure!(
            rec_sz.is_multiple_of(40) && tree_sz.is_multiple_of(16),
            "Corrupt ZArchive section alignment"
        );
        let data_limit = file_size - 144;
        for (label, off, sz, max_sz) in [
            ("compressed", comp_off, comp_sz, data_limit),
            ("offset_records", rec_off, rec_sz, MAX_ZARCHIVE_META_BYTES),
            ("name_table", name_off, name_sz, MAX_ZARCHIVE_META_BYTES),
            ("file_tree", tree_off, tree_sz, MAX_ZARCHIVE_META_BYTES),
        ] {
            ensure!(
                sz <= max_sz && off.checked_add(sz).is_some_and(|e| e <= data_limit),
                "ZArchive {label} section out of bounds"
            );
        }

        // Read offset records (40 bytes each) and immediately drop raw buffer
        let offset_records = {
            let mut rec_raw = vec![0u8; rec_sz as usize];
            f.seek(SeekFrom::Start(rec_off))?;
            f.read_exact(&mut rec_raw)?;
            let mut recs = Vec::with_capacity(rec_raw.len() / 40);
            for chunk in rec_raw.as_chunks::<40>().0 {
                let base_offset = u64::from_be_bytes(chunk[0..8].try_into()?);
                let mut sizes = [0u16; ZARCHIVE_ENTRIES_PER_REC];
                for (slot, s_bytes) in sizes.iter_mut().zip(chunk[8..40].as_chunks::<2>().0) {
                    *slot = u16::from_be_bytes(*s_bytes);
                }
                recs.push(ZOffsetRecord { base_offset, sizes });
            }
            recs
        };

        let max_logical_size = (offset_records.len() as u64)
            .saturating_mul(ZARCHIVE_ENTRIES_PER_REC as u64)
            .saturating_mul(ZARCHIVE_BLOCK_SIZE as u64);

        // Read name table
        let name_table = {
            let mut nt = vec![0u8; name_sz as usize];
            f.seek(SeekFrom::Start(name_off))?;
            f.read_exact(&mut nt)?;
            nt
        };

        // Read file tree (16 bytes per node) and immediately drop raw buffer
        let node_count = (tree_sz / 16) as usize;
        ensure!(
            node_count >= 1 && node_count <= MAX_ZARCHIVE_NODES,
            "Invalid ZArchive file tree node count ({node_count})"
        );
        let nodes: Vec<[u32; 4]> = {
            let mut tree_raw = vec![0u8; tree_sz as usize];
            f.seek(SeekFrom::Start(tree_off))?;
            f.read_exact(&mut tree_raw)?;
            tree_raw
                .as_chunks::<16>()
                .0
                .iter()
                .map(|c| {
                    [
                        u32::from_be_bytes(c[0..4].try_into().unwrap()),
                        u32::from_be_bytes(c[4..8].try_into().unwrap()),
                        u32::from_be_bytes(c[8..12].try_into().unwrap()),
                        u32::from_be_bytes(c[12..16].try_into().unwrap()),
                    ]
                })
                .collect()
        };
        ensure!(
            (nodes[0][0] & 0x8000_0000) == 0,
            "Invalid ZArchive root node"
        );

        let mut files = Vec::new();
        let mut index = HashMap::new();
        let mut ci_index = HashMap::new();
        let mut visited = vec![false; nodes.len()];
        Self::walk_node(
            0,
            "",
            &nodes,
            &name_table,
            max_logical_size,
            &mut visited,
            &mut files,
            &mut index,
            &mut ci_index,
            0,
        )?;
        drop(visited);
        drop(nodes);
        drop(name_table);

        let shared = Arc::new(ZArchiveShared {
            path: path.to_path_buf(),
            file: Mutex::new(f),
            compressed_data_offset: comp_off,
            compressed_data_size: comp_sz,
            offset_records,
            cache: Mutex::new(HashMap::new()),
        });

        Ok(Self {
            shared,
            files,
            index,
            ci_index,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_node(
        node_idx: usize,
        prefix: &str,
        nodes: &[[u32; 4]],
        name_table: &[u8],
        max_logical_size: u64,
        visited: &mut [bool],
        out: &mut Vec<ZFileInfo>,
        index: &mut HashMap<String, usize>,
        ci_index: &mut HashMap<String, usize>,
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < 64, "ZArchive directory nesting too deep");
        let n = nodes.get(node_idx).context("ZArchive node out of bounds")?;
        ensure!(
            !visited[node_idx],
            "ZArchive contains cyclic or duplicate node reference at index {node_idx}"
        );
        visited[node_idx] = true;

        let is_file = (n[0] & 0x8000_0000) != 0;
        let name = if node_idx == 0 {
            String::new()
        } else {
            let raw_name = Self::read_name(name_table, n[0] & 0x7FFF_FFFF)?;
            validate_path_segment(&raw_name, &raw_name)?;
            raw_name
        };

        let full = if prefix.is_empty() {
            name
        } else if name.is_empty() {
            prefix.to_string()
        } else {
            format!("{prefix}/{name}")
        };

        if is_file {
            // ZArchive FileDirectoryEntry layout (big-endian):
            //   n[1] = fileOffsetLow  (u32)
            //   n[2] = fileSizeLow    (u32)
            //   n[3] >> 16 = fileOffsetHigh (u16)
            //   n[3] & 0xFFFF = fileSizeHigh (u16)
            let file_offset = u64::from(n[1]) | (u64::from(n[3] >> 16) << 32);
            let file_size = u64::from(n[2]) | (u64::from(n[3] & 0xFFFF) << 32);
            let file_end = file_offset
                .checked_add(file_size)
                .context("ZArchive file offset + size overflow")?;
            ensure!(
                file_end <= max_logical_size,
                "ZArchive file '{full}' (offset={file_offset}, size={file_size}) exceeds logical archive capacity ({max_logical_size})"
            );

            let ci_key = full.to_ascii_lowercase();
            if let Some(&old_idx) = index.get(&full) {
                out[old_idx] = ZFileInfo {
                    path: full,
                    offset: file_offset,
                    size: file_size,
                };
            } else {
                let idx = out.len();
                out.push(ZFileInfo {
                    path: full.clone(),
                    offset: file_offset,
                    size: file_size,
                });
                index.insert(full, idx);
                ci_index.insert(ci_key, idx);
            }
        } else {
            let start = n[1] as usize;
            let count = n[2] as usize;
            let end = start
                .checked_add(count)
                .context("ZArchive directory child range overflow")?;
            ensure!(
                end <= nodes.len(),
                "ZArchive directory child range ({start}..{end}) exceeds node table ({})",
                nodes.len()
            );
            for child in start..end {
                Self::walk_node(
                    child,
                    &full,
                    nodes,
                    name_table,
                    max_logical_size,
                    visited,
                    out,
                    index,
                    ci_index,
                    depth + 1,
                )?;
            }
        }
        Ok(())
    }
}

impl VirtualSource for ZArchiveSource {
    fn root_path(&self) -> &Path {
        &self.shared.path
    }

    fn kind(&self) -> InputKind {
        InputKind::Wua
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self
            .files
            .iter()
            .map(|f| VirtualEntry {
                path: f.path.clone(),
                size: f.size,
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
            .ok_or_else(|| anyhow!("ZArchive entry not found: {norm}"))?;
        Ok(self.files[idx].size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZArchive entry not found: {norm}"))?;
        let f = &self.files[idx];
        let mut out = Vec::with_capacity(f.size.min(MAX_PREALLOC_BYTES as u64) as usize);
        let mut stream = ZArchiveReaderStream {
            shared: Arc::clone(&self.shared),
            file_offset: f.offset,
            file_size: f.size,
            pos: 0,
        };
        stream.read_to_end(&mut out)?;
        Ok(out)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZArchive entry not found: {norm}"))?;
        let f = &self.files[idx];
        Ok(Box::new(ZArchiveReaderStream {
            shared: Arc::clone(&self.shared),
            file_offset: f.offset,
            file_size: f.size,
            pos: 0,
        }))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZArchive entry not found: {norm}"))?;
        let f = &self.files[idx];
        if offset >= f.size || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (f.size - offset).min(len as u64) as usize;
        let mut out = vec![0u8; avail];
        let n = self.shared.read_at(f.offset, f.size, offset, &mut out)?;
        out.truncate(n);
        Ok(out)
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.index.contains_key(&norm) {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        Some(self.files[idx].path.clone())
    }
}

// ============================================================================
// 4. WuhbSource (`.wuhb` Aroma RomFS)
// ============================================================================

struct WuhbSource {
    root: PathBuf,
    reader: WuhbReader,
    ci_index: HashMap<String, usize>,
}

impl WuhbSource {
    fn open(path: &Path) -> Result<Self> {
        let reader = WuhbReader::open(path)?;
        let mut ci_index = HashMap::with_capacity(reader.files().len());
        for (i, f) in reader.files().iter().enumerate() {
            ci_index.insert(f.path.to_ascii_lowercase(), i);
        }
        Ok(Self {
            root: path.to_path_buf(),
            reader,
            ci_index,
        })
    }
}

impl VirtualSource for WuhbSource {
    fn root_path(&self) -> &Path {
        &self.root
    }

    fn kind(&self) -> InputKind {
        InputKind::Wuhb
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self
            .reader
            .files()
            .iter()
            .map(|f| VirtualEntry {
                path: f.path.clone(),
                size: f.size,
            })
            .collect())
    }

    fn exists(&self, rel_path: &str) -> bool {
        normalize_rel_path(rel_path)
            .map(|n| self.reader.get(&n).is_some())
            .unwrap_or(false)
    }

    fn file_size(&self, rel_path: &str) -> Result<u64> {
        let norm = normalize_rel_path(rel_path)?;
        self.reader
            .get(&norm)
            .map(|f| f.size)
            .ok_or_else(|| anyhow!("WUHB entry not found: {norm}"))
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        self.reader.read_file(&norm)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        self.reader.open_reader(&norm)
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        self.reader.read_range(&norm, offset, len)
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.reader.get(&norm).is_some() {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        self.reader.files().get(idx).map(|f| f.path.clone())
    }
}

// ============================================================================
// 5. EncryptedWupSource (Homebrew `0x1337...` OR Retail WUP — dir, nested, or .zip)
// ============================================================================

enum WupContentBacking {
    /// Direct host `.app` file (base_offset = 0) OR Stored slice inside a `.zip` (O(1) seek, zero temp files).
    FileSlice {
        path: PathBuf,
        base_offset: u64,
        byte_size: u64,
    },
    /// Compressed entry inside a `.zip`: lazily extracted once to a temp file on first access.
    LazyZipEntry {
        zip: Arc<ZipSource>,
        zip_rel_path: String,
        byte_size: u64,
        temp_slot: Arc<Mutex<Option<Arc<tempfile::TempDir>>>>,
        extracted_path: Mutex<Option<PathBuf>>,
    },
}

struct WupContentInfo {
    index: u16,
    hashed: bool,
    backing: WupContentBacking,
}

impl WupContentInfo {
    fn byte_size(&self) -> u64 {
        match &self.backing {
            WupContentBacking::FileSlice { byte_size, .. } => *byte_size,
            WupContentBacking::LazyZipEntry { byte_size, .. } => *byte_size,
        }
    }

    fn resolve_slice(&self) -> Result<(PathBuf, u64, u64, Option<Arc<tempfile::TempDir>>)> {
        match &self.backing {
            WupContentBacking::FileSlice {
                path,
                base_offset,
                byte_size,
            } => Ok((path.clone(), *base_offset, *byte_size, None)),
            WupContentBacking::LazyZipEntry {
                zip,
                zip_rel_path,
                byte_size,
                temp_slot,
                extracted_path,
            } => {
                let mut ex_guard = extracted_path
                    .lock()
                    .map_err(|_| anyhow!("WUP zip extraction mutex poisoned"))?;
                if let Some(ref p) = *ex_guard {
                    let td = temp_slot
                        .lock()
                        .map_err(|_| anyhow!("WUP temp dir mutex poisoned"))?
                        .clone();
                    return Ok((p.clone(), 0, *byte_size, td));
                }

                let td_arc = {
                    let mut slot = temp_slot
                        .lock()
                        .map_err(|_| anyhow!("WUP temp dir mutex poisoned"))?;
                    if let Some(ref existing) = *slot {
                        Arc::clone(existing)
                    } else {
                        let created = Arc::new(
                            tempfile::Builder::new()
                                .prefix(".parhelio-wupzip-")
                                .tempdir()
                                .context("Failed to create temp directory for zipped WUP content")?,
                        );
                        *slot = Some(Arc::clone(&created));
                        created
                    }
                };

                let out_path = td_arc
                    .path()
                    .join(format!("content_{:04x}.app", self.index));
                let mut reader = zip.open_reader(zip_rel_path)?;
                let mut writer = BufWriter::with_capacity(64 * 1024, create_file_long(&out_path)?);
                let mut buf = vec![0u8; 64 * 1024];
                let mut written = 0u64;
                loop {
                    let n = reader.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    written = written.saturating_add(n as u64);
                    ensure!(
                        written <= *byte_size,
                        "Zipped WUP content '{zip_rel_path}' exceeded declared size {byte_size}"
                    );
                    writer.write_all(&buf[..n])?;
                }
                writer.flush()?;
                ensure!(
                    written == *byte_size,
                    "Zipped WUP content '{zip_rel_path}' truncated ({written} != {byte_size})"
                );
                *ex_guard = Some(out_path.clone());
                Ok((out_path, 0, *byte_size, Some(td_arc)))
            }
        }
    }

    fn read_all_capped(&self, max_bytes: u64) -> Result<Vec<u8>> {
        let sz = self.byte_size();
        ensure!(
            sz <= max_bytes,
            "WUP content {:04x} exceeds size limit ({sz} > {max_bytes})",
            self.index
        );
        match &self.backing {
            WupContentBacking::FileSlice {
                path,
                base_offset,
                byte_size,
            } => {
                let mut f = open_file_long(path)?;
                f.seek(SeekFrom::Start(*base_offset))?;
                let mut out = vec![0u8; *byte_size as usize];
                f.read_exact(&mut out)?;
                Ok(out)
            }
            WupContentBacking::LazyZipEntry {
                zip, zip_rel_path, ..
            } => zip.read_file(zip_rel_path),
        }
    }
}

#[derive(Clone)]
struct WupFstFile {
    path: String,
    content_idx: usize,
    offset: u64,
    size: u64,
}

struct EncryptedWupSource {
    root: PathBuf,
    title_key: [u8; 16],
    contents: Vec<Arc<WupContentInfo>>,
    files: Vec<WupFstFile>,
    index: HashMap<String, usize>,
    ci_index: HashMap<String, usize>,
}

fn aes_decrypt_in_place(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) {
    let mut cipher = AesCbcDec::new(key.into(), iv.into());
    for block in data.as_chunks_mut::<16>().0 {
        cipher.decrypt_block_mut(block.into());
    }
}

fn aes_decrypt_with_cipher(cipher: &mut AesCbcDec, data: &mut [u8]) {
    for block in data.as_chunks_mut::<16>().0 {
        cipher.decrypt_block_mut(block.into());
    }
}

impl EncryptedWupSource {
    fn decrypt_title_key_from_tik(tik: &[u8], common_key: &[u8; 16]) -> Result<[u8; 16]> {
        ensure!(tik.len() >= 0x1E4, "title.tik is truncated");
        let mut key_buf: [u8; 16] = tik[0x1BF..0x1CF].try_into()?;
        let mut iv = [0u8; 16];
        iv[..8].copy_from_slice(&tik[0x1DC..0x1E4]);
        aes_decrypt_in_place(common_key, &iv, &mut key_buf);
        Ok(key_buf)
    }

    fn open_dir(display_root: &Path, wup_dir: &Path, user_keys: &UserKeys) -> Result<Self> {
        // Case-insensitive directory map supporting TITLE.TMD / TITLE.TIK / .APP / extensionless NUS
        let mut files_ci: HashMap<String, PathBuf> = HashMap::new();
        let rd = read_dir_long(wup_dir)
            .with_context(|| format!("Failed to read WUP directory {}", wup_dir.display()))?;
        for item in rd.flatten() {
            let os_name = item.file_name();
            let p = wup_dir.join(&os_name);
            if is_file_long(&p) {
                files_ci.insert(os_name.to_string_lossy().to_ascii_lowercase(), p);
            }
        }

        let tmd_path = files_ci
            .get("title.tmd")
            .ok_or_else(|| anyhow!("WUP missing title.tmd in {}", wup_dir.display()))?;
        let tmd_meta = metadata_long(tmd_path)?;
        ensure!(
            tmd_meta.len() <= MAX_WUP_TMD_BYTES,
            "WUP title.tmd exceeds maximum size ({} bytes)",
            tmd_meta.len()
        );
        let tmd = read_long(tmd_path).context("Failed to read WUP title.tmd")?;

        let tik_bytes = if let Some(tik_path) = files_ci.get("title.tik") {
            let tik_meta = metadata_long(tik_path)?;
            ensure!(
                tik_meta.len() <= MAX_WUP_TIK_BYTES,
                "WUP title.tik exceeds maximum size ({} bytes)",
                tik_meta.len()
            );
            Some(read_long(tik_path).context("Failed to read WUP title.tik")?)
        } else {
            None
        };

        let resolve_content = |id: u32, index: u16, hashed: bool| -> Result<Arc<WupContentInfo>> {
            let app_key = format!("{id:08x}.app");
            let nus_key = format!("{id:08x}");
            let app_path = files_ci
                .get(&app_key)
                .or_else(|| files_ci.get(&nus_key))
                .ok_or_else(|| anyhow!("WUP missing content {:08x}.app (or NUS {:08x})", id, id))?;
            let byte_size = metadata_long(app_path)?.len();
            Ok(Arc::new(WupContentInfo {
                index,
                hashed,
                backing: WupContentBacking::FileSlice {
                    path: app_path.clone(),
                    base_offset: 0,
                    byte_size,
                },
            }))
        };

        Self::open_common(
            display_root,
            &tmd,
            tik_bytes.as_deref(),
            user_keys,
            resolve_content,
        )
    }

    /// Detect if a `.zip` archive contains a single WUP package (at root or inside single-root wrapper
    /// folder(s), case-insensitive `title.tmd` / `.app` / extensionless NUS) and open it transparently.
    fn try_open_from_zip(zip: &Arc<ZipSource>, user_keys: &UserKeys) -> Result<Option<Self>> {
        let mut tmd_candidates: Vec<(String, String)> = Vec::new();
        for e in &zip.entries {
            let (prefix, fname) = match e.path.rfind('/') {
                Some(pos) => (&e.path[..=pos], &e.path[pos + 1..]),
                None => ("", e.path.as_str()),
            };
            if fname.eq_ignore_ascii_case("title.tmd") {
                tmd_candidates.push((prefix.to_string(), e.path.clone()));
            }
        }
        if tmd_candidates.len() != 1 {
            return Ok(None);
        }
        let (prefix, tmd_path) = tmd_candidates.remove(0);

        // If the ZIP also contains decrypted game roots outside/alongside `prefix`, leave it as a plain ZipSource
        for e in &zip.entries {
            let low = e.path.to_ascii_lowercase();
            if low == "meta/meta.xml"
                || low.ends_with("/meta/meta.xml")
                || low == "code/app.xml"
                || low.ends_with("/code/app.xml")
            {
                return Ok(None);
            }
        }

        // Verify TMD looks structurally like a real Wii U TMD and content 0 exists under `prefix`
        let Ok(tmd_sz) = zip.file_size(&tmd_path) else {
            return Ok(None);
        };
        if !(0xB04..=MAX_WUP_TMD_BYTES).contains(&tmd_sz) {
            return Ok(None);
        }
        let tmd = zip.read_file(&tmd_path)?;
        if tmd.len() < 0xB04 {
            return Ok(None);
        }
        let count = u16::from_be_bytes([tmd[0x1DE], tmd[0x1DF]]) as usize;
        if count == 0 || tmd.len() < 0xB04 + count * 48 {
            return Ok(None);
        }
        let c0_id = u32::from_be_bytes(tmd[0xB04..0xB08].try_into()?);

        // Map direct children under `prefix` case-insensitively
        let mut files_ci: HashMap<String, String> = HashMap::new();
        for e in &zip.entries {
            if let Some(rest) = e.path.strip_prefix(&prefix) {
                if !rest.contains('/') {
                    files_ci.insert(rest.to_ascii_lowercase(), e.path.clone());
                }
            }
        }
        let has_c0 = files_ci.contains_key(&format!("{c0_id:08x}.app"))
            || files_ci.contains_key(&format!("{c0_id:08x}"));
        if !has_c0 {
            return Ok(None);
        }

        let tik_bytes = if let Some(tik_path) = files_ci.get("title.tik") {
            let tik_sz = zip.file_size(tik_path)?;
            ensure!(
                tik_sz <= MAX_WUP_TIK_BYTES,
                "Zipped WUP title.tik exceeds maximum size ({tik_sz} bytes)"
            );
            Some(zip.read_file(tik_path)?)
        } else {
            None
        };

        let temp_slot: Arc<Mutex<Option<Arc<tempfile::TempDir>>>> = Arc::new(Mutex::new(None));
        let resolve_content = |id: u32, index: u16, hashed: bool| -> Result<Arc<WupContentInfo>> {
            let app_key = format!("{id:08x}.app");
            let nus_key = format!("{id:08x}");
            let zip_rel = files_ci
                .get(&app_key)
                .or_else(|| files_ci.get(&nus_key))
                .ok_or_else(|| {
                    anyhow!(
                        "Zipped WUP missing content {:08x}.app (or NUS {:08x})",
                        id,
                        id
                    )
                })?;
            let (_, meta) = zip.meta_for(zip_rel)?;
            ensure!(
                !meta.encrypted,
                "Encrypted ZIP entries are not supported for zipped WUP: {zip_rel}"
            );
            let backing = if meta.compression == zip::CompressionMethod::Stored {
                WupContentBacking::FileSlice {
                    path: zip.root.clone(),
                    base_offset: meta.data_start,
                    byte_size: meta.uncompressed_size,
                }
            } else {
                WupContentBacking::LazyZipEntry {
                    zip: Arc::clone(zip),
                    zip_rel_path: zip_rel.clone(),
                    byte_size: meta.uncompressed_size,
                    temp_slot: Arc::clone(&temp_slot),
                    extracted_path: Mutex::new(None),
                }
            };
            Ok(Arc::new(WupContentInfo {
                index,
                hashed,
                backing,
            }))
        };

        let wup = Self::open_common(
            &zip.root,
            &tmd,
            tik_bytes.as_deref(),
            user_keys,
            resolve_content,
        )?;
        Ok(Some(wup))
    }

    fn open_common<F>(
        display_root: &Path,
        tmd: &[u8],
        tik_opt: Option<&[u8]>,
        user_keys: &UserKeys,
        mut resolve_content: F,
    ) -> Result<Self>
    where
        F: FnMut(u32, u16, bool) -> Result<Arc<WupContentInfo>>,
    {
        ensure!(tmd.len() >= 0xB04, "WUP title.tmd is truncated");
        let count = u16::from_be_bytes([tmd[0x1DE], tmd[0x1DF]]) as usize;
        let tmd_end = 0xB04usize
            .checked_add(count.checked_mul(48).context("WUP TMD count overflow")?)
            .context("WUP TMD size overflow")?;
        ensure!(count > 0 && tmd.len() >= tmd_end, "Invalid WUP TMD count");

        let mut contents = Vec::with_capacity(count.min(4096));
        let mut content_by_index: HashMap<u16, usize> = HashMap::with_capacity(count.min(4096));
        for i in 0..count {
            let row = &tmd[0xB04 + i * 48..0xB04 + (i + 1) * 48];
            let id = u32::from_be_bytes(row[0..4].try_into()?);
            let index = u16::from_be_bytes(row[4..6].try_into()?);
            let hashed = (row[7] & 2) != 0;
            let info = resolve_content(id, index, hashed)?;
            content_by_index.insert(index, i);
            contents.push(info);
        }

        // Build candidate title keys: user Common Key / extra keys decrypted via title.tik, plus public homebrew key
        let mut candidates: Vec<[u8; 16]> = Vec::new();
        let mut tik_was_corrupt = false;
        let user_supplied_keys =
            user_keys.wiiu_common_key.is_some() || !user_keys.disc_keys.is_empty();

        if let Some(tik) = tik_opt {
            if tik.len() < 0x1E4 {
                tik_was_corrupt = true;
            } else {
                if let Some(ck) = user_keys.wiiu_common_key {
                    if let Ok(tk) = Self::decrypt_title_key_from_tik(tik, &ck) {
                        candidates.push(tk);
                    }
                }
                for dk in &user_keys.disc_keys {
                    if let Ok(tk) = Self::decrypt_title_key_from_tik(tik, dk) {
                        if !candidates.contains(&tk) {
                            candidates.push(tk);
                        }
                    }
                }
            }
        }
        if !candidates.contains(&HOMEBREW_CONTENT_KEY) {
            candidates.push(HOMEBREW_CONTENT_KEY);
        }

        // Cap FST size (64 MiB), derive AES IV from contents[0].index, and probe first 16 bytes
        // for "FST\0" before decrypting the full FST buffer in-place.
        let mut fst_buf = contents[0].read_all_capped(MAX_WUP_FST_BYTES)?;
        ensure!(
            fst_buf.len() >= 32 && fst_buf.len().is_multiple_of(16),
            "Invalid WUP FST size ({} bytes)",
            fst_buf.len()
        );

        let mut fst_iv = [0u8; 16];
        fst_iv[..2].copy_from_slice(&contents[0].index.to_be_bytes());

        let mut probe_cipher = [0u8; 16];
        probe_cipher.copy_from_slice(&fst_buf[..16]);

        let mut chosen_key = None;
        for cand in candidates {
            let mut probe = probe_cipher;
            aes_decrypt_in_place(&cand, &fst_iv, &mut probe);
            if &probe[..4] == b"FST\0" {
                chosen_key = Some(cand);
                break;
            }
        }

        let Some(title_key) = chosen_key else {
            if tik_opt.is_none() {
                bail!(
                    "Encrypted WUP is missing title.tik (required to decrypt the title key for retail WUP dumps)."
                );
            }
            if tik_was_corrupt {
                bail!("Encrypted WUP has a truncated or corrupt title.tik.");
            }
            if !user_supplied_keys {
                bail!(
                    "NEEDS_WIIU_COMMON_KEY: This encrypted retail WUP requires your Wii U Common Key (or `keys.txt` / console `otp.bin`) to decrypt."
                );
            }
            bail!(
                "Wrong Wii U Common Key: the supplied key(s) failed to decrypt this WUP title's FST. Verify your Wii U Common Key, keys.txt, or otp.bin."
            );
        };

        // Decrypt full FST ONCE in-place!
        aes_decrypt_in_place(&title_key, &fst_iv, &mut fst_buf);
        let fst_plain = fst_buf;

        // Parse FST entries
        let sector_size = u32::from_be_bytes(fst_plain[4..8].try_into()?) as u64;
        ensure!(sector_size > 0, "Invalid WUP FST sector_size 0");
        let fst_contents = u32::from_be_bytes(fst_plain[8..12].try_into()?) as usize;
        let base = 32usize
            .checked_add(
                fst_contents
                    .checked_mul(32)
                    .context("WUP FST content table overflow")?,
            )
            .context("WUP FST base offset overflow")?;
        ensure!(
            base.checked_add(16).is_some_and(|e| e <= fst_plain.len()),
            "Truncated WUP FST root"
        );
        let node_count = u32::from_be_bytes(fst_plain[base + 8..base + 12].try_into()?) as usize;
        ensure!(
            (1..=500_000).contains(&node_count),
            "Invalid WUP FST node_count ({node_count})"
        );
        let nodes_end = base
            .checked_add(
                node_count
                    .checked_mul(16)
                    .context("WUP FST node table overflow")?,
            )
            .context("WUP FST table bounds overflow")?;
        ensure!(nodes_end <= fst_plain.len(), "Truncated WUP FST table");
        let strings = &fst_plain[nodes_end..];

        let mut stack: Vec<(usize, String)> = vec![(node_count, String::new())];
        let mut files = Vec::new();
        let mut index = HashMap::new();
        let mut ci_index = HashMap::new();

        for i in 1..node_count {
            while stack.last().is_some_and(|(limit, _)| i >= *limit) {
                stack.pop();
            }
            let (parent_limit, parent_prefix) = stack
                .last()
                .map(|(l, p)| (*l, p.as_str()))
                .context("Corrupt WUP FST directory stack underflow")?;

            let row_off = base + i * 16;
            let row = &fst_plain[row_off..row_off + 16];
            let entry_type = row[0];
            let is_dir = (entry_type & 1) != 0;
            let not_in_package = (entry_type & 0x80) != 0;

            // Check directory bit FIRST: retail Nintendo Updates (e.g. Minecraft Update v688)
            // mark shared directories as `0x81` (`DIR | NOT_IN_PACKAGE`) while containing updated
            // files beneath them. Only skip `NOT_IN_PACKAGE` (`0x80`) on file entries!
            if !is_dir && not_in_package {
                continue;
            }

            let name_off = (u32::from_be_bytes(row[0..4].try_into()?) & 0x00FF_FFFF) as usize;
            let tail = strings.get(name_off..).context("WUP FST name OOB")?;
            let end = tail
                .iter()
                .take(1024)
                .position(|&b| b == 0)
                .context("WUP FST unterminated or overly long name")?;
            let name = std::str::from_utf8(&tail[..end]).context("WUP FST non-UTF8 name")?;
            validate_path_segment(name, name)?;

            let full = if parent_prefix.is_empty() {
                name.to_string()
            } else {
                format!("{parent_prefix}/{name}")
            };

            if is_dir {
                let next_idx = u32::from_be_bytes(row[8..12].try_into()?) as usize;
                ensure!(
                    next_idx > i && next_idx <= parent_limit && stack.len() < 64,
                    "Invalid WUP FST directory bounds at node {i} (next={next_idx}, parent_limit={parent_limit}, depth={})",
                    stack.len()
                );
                stack.push((next_idx, full));
            } else {
                let entry_flags = u16::from_be_bytes([row[12], row[13]]);
                let tmd_cidx = u16::from_be_bytes([row[14], row[15]]);
                let off_units = u32::from_be_bytes(row[4..8].try_into()?) as u64;
                let len = u32::from_be_bytes(row[8..12].try_into()?) as u64;
                let offset = if (entry_flags & 4) == 0 {
                    off_units
                        .checked_mul(sector_size)
                        .context("WUP FST file offset overflow")?
                } else {
                    off_units
                };

                if let Some(&vec_idx) = content_by_index.get(&tmd_cidx) {
                    if vec_idx > 0 {
                        let ci_key = full.to_ascii_lowercase();
                        if let Some(&old_fidx) = index.get(&full) {
                            files[old_fidx] = WupFstFile {
                                path: full,
                                content_idx: vec_idx,
                                offset,
                                size: len,
                            };
                        } else {
                            let fidx = files.len();
                            files.push(WupFstFile {
                                path: full.clone(),
                                content_idx: vec_idx,
                                offset,
                                size: len,
                            });
                            index.insert(full, fidx);
                            ci_index.insert(ci_key, fidx);
                        }
                    }
                }
            }
        }

        Ok(Self {
            root: display_root.to_path_buf(),
            title_key,
            contents,
            files,
            index,
            ci_index,
        })
    }

    fn read_wup_file_range(&self, f: &WupFstFile, rel_off: u64, len: usize) -> Result<Vec<u8>> {
        if rel_off >= f.size || len == 0 {
            return Ok(Vec::new());
        }
        let want = (f.size - rel_off).min(len as u64) as usize;
        let content = &self.contents[f.content_idx];
        let (path, base_offset, byte_size, _temp_guard) = content.resolve_slice()?;
        let mut app = open_file_long(&path)?;
        let logical_start = f
            .offset
            .checked_add(rel_off)
            .context("WUP logical read offset overflow")?;

        if !content.hashed {
            // AES-128-CBC random access: read 1 preceding 16-byte ciphertext block as IV (or content IV if block 0)
            let aligned_start = (logical_start / 16) * 16;
            let skip = (logical_start - aligned_start) as usize;
            let aligned_len = skip
                .checked_add(want)
                .context("WUP unhashed length overflow")?
                .div_ceil(16)
                .checked_mul(16)
                .context("WUP unhashed aligned length overflow")?;
            ensure!(
                aligned_start
                    .checked_add(aligned_len as u64)
                    .is_some_and(|e| e <= byte_size),
                "WUP unhashed read exceeds content size"
            );

            let mut iv = [0u8; 16];
            if aligned_start == 0 {
                iv[..2].copy_from_slice(&content.index.to_be_bytes());
            } else {
                let iv_pos = base_offset
                    .checked_add(aligned_start - 16)
                    .context("WUP IV seek overflow")?;
                app.seek(SeekFrom::Start(iv_pos))?;
                app.read_exact(&mut iv)?;
            }
            let data_pos = base_offset
                .checked_add(aligned_start)
                .context("WUP data seek overflow")?;
            app.seek(SeekFrom::Start(data_pos))?;
            let mut buf = vec![0u8; aligned_len];
            app.read_exact(&mut buf)?;
            aes_decrypt_in_place(&self.title_key, &iv, &mut buf);
            if skip > 0 {
                buf.copy_within(skip..skip + want, 0);
            }
            buf.truncate(want);
            Ok(buf)
        } else {
            // Hashed content: 0x10000 encrypted block = 0x400 hash header + 0xFC00 logical data
            let mut out = Vec::with_capacity(want.min(MAX_PREALLOC_BYTES));
            let mut cur = logical_start;
            let mut rem = want;
            let mut block = vec![0u8; 0x10000];
            let zero_iv = [0u8; 16];
            while rem > 0 {
                let blk_n = cur / 0xFC00;
                let blk_off = (cur % 0xFC00) as usize;
                let blk_byte_off = blk_n
                    .checked_mul(0x10000)
                    .context("WUP hashed block offset overflow")?;
                ensure!(
                    blk_byte_off
                        .checked_add(0x10000)
                        .is_some_and(|e| e <= byte_size),
                    "WUP hashed block {blk_n} exceeds content size"
                );
                let seek_pos = base_offset
                    .checked_add(blk_byte_off)
                    .context("WUP hashed seek overflow")?;
                app.seek(SeekFrom::Start(seek_pos))?;
                app.read_exact(&mut block)?;
                let (hashes, data) = block.split_at_mut(0x400);
                aes_decrypt_in_place(&self.title_key, &zero_iv, hashes);
                let h0 = ((blk_n % 16) as usize) * 20;
                let data_iv: [u8; 16] = hashes[h0..h0 + 16].try_into()?;
                aes_decrypt_in_place(&self.title_key, &data_iv, data);
                ensure!(
                    Sha1::digest(&*data)[..] == hashes[h0..h0 + 20],
                    "WUP hashed block {blk_n} failed SHA-1 verification"
                );
                let take = rem.min(0xFC00 - blk_off);
                out.extend_from_slice(&data[blk_off..blk_off + take]);
                cur = cur
                    .checked_add(take as u64)
                    .context("WUP hashed cursor overflow")?;
                rem -= take;
            }
            Ok(out)
        }
    }
}

/// Streaming WUP reader keeping a single open `File` handle + cached decrypted `0xFC00` block
/// (or streaming AES-128-CBC cipher for unhashed contents).
struct WupStreamReader {
    file: File,
    base_offset: u64,
    content_byte_size: u64,
    hashed: bool,
    title_key: [u8; 16],
    fst_offset: u64,
    file_size: u64,
    pos: u64,
    // Hashed mode: reusable 64 KiB block buffer + cached block index
    cached_blk_idx: Option<u64>,
    raw_block_buf: Vec<u8>,
    // Unhashed mode: streaming CBC cipher + 64 KiB decrypted buffer
    cbc_cipher: Option<AesCbcDec>,
    unhashed_file_pos: u64,
    unhashed_skip_initial: usize,
    unhashed_buf: Vec<u8>,
    unhashed_buf_pos: usize,
    unhashed_buf_len: usize,
    _temp_guard: Option<Arc<tempfile::TempDir>>,
}

impl WupStreamReader {
    fn open(title_key: [u8; 16], content: &WupContentInfo, file_entry: WupFstFile) -> Result<Self> {
        let (path, base_offset, content_byte_size, temp_guard) = content.resolve_slice()?;
        let mut file = open_file_long(&path)?;

        let mut cbc_cipher = None;
        let mut unhashed_file_pos = 0u64;
        let mut unhashed_skip_initial = 0usize;

        if !content.hashed && file_entry.size > 0 {
            let aligned_start = (file_entry.offset / 16) * 16;
            unhashed_skip_initial = (file_entry.offset - aligned_start) as usize;
            unhashed_file_pos = aligned_start;

            let mut iv = [0u8; 16];
            if aligned_start == 0 {
                iv[..2].copy_from_slice(&content.index.to_be_bytes());
                file.seek(SeekFrom::Start(base_offset))?;
            } else {
                ensure!(
                    aligned_start <= content_byte_size,
                    "WUP unhashed stream start exceeds content size"
                );
                let iv_pos = base_offset
                    .checked_add(aligned_start - 16)
                    .context("WUP stream IV seek overflow")?;
                file.seek(SeekFrom::Start(iv_pos))?;
                file.read_exact(&mut iv)?;
                // File cursor is now positioned right at `base_offset + aligned_start`!
            }
            cbc_cipher = Some(AesCbcDec::new((&title_key).into(), (&iv).into()));
        }

        Ok(Self {
            file,
            base_offset,
            content_byte_size,
            hashed: content.hashed,
            title_key,
            fst_offset: file_entry.offset,
            file_size: file_entry.size,
            pos: 0,
            cached_blk_idx: None,
            raw_block_buf: if content.hashed {
                vec![0u8; 0x10000]
            } else {
                Vec::new()
            },
            cbc_cipher,
            unhashed_file_pos,
            unhashed_skip_initial,
            unhashed_buf: if !content.hashed && file_entry.size > 0 {
                vec![0u8; 64 * 1024]
            } else {
                Vec::new()
            },
            unhashed_buf_pos: 0,
            unhashed_buf_len: 0,
            _temp_guard: temp_guard,
        })
    }
}

impl Read for WupStreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.file_size || out.is_empty() {
            return Ok(0);
        }

        if self.hashed {
            let rem = self.file_size - self.pos;
            let logical_pos = self
                .fst_offset
                .checked_add(self.pos)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "WUP offset overflow"))?;
            let blk_n = logical_pos / 0xFC00;
            let blk_off = (logical_pos % 0xFC00) as usize;

            if self.cached_blk_idx != Some(blk_n) {
                let blk_byte_off = blk_n.checked_mul(0x10000).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "WUP block offset overflow")
                })?;
                if blk_byte_off
                    .checked_add(0x10000)
                    .is_none_or(|e| e > self.content_byte_size)
                {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        format!("WUP hashed block {blk_n} exceeds content size"),
                    ));
                }
                let seek_pos = self.base_offset.checked_add(blk_byte_off).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "WUP seek overflow")
                })?;
                self.file.seek(SeekFrom::Start(seek_pos))?;
                self.file.read_exact(&mut self.raw_block_buf)?;

                let (hashes, data) = self.raw_block_buf.split_at_mut(0x400);
                let zero_iv = [0u8; 16];
                aes_decrypt_in_place(&self.title_key, &zero_iv, hashes);
                let h0 = ((blk_n % 16) as usize) * 20;
                let data_iv: [u8; 16] = hashes[h0..h0 + 16].try_into().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "WUP hash header slice error")
                })?;
                aes_decrypt_in_place(&self.title_key, &data_iv, data);
                if Sha1::digest(&*data)[..] != hashes[h0..h0 + 20] {
                    self.cached_blk_idx = None;
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("WUP hashed block {blk_n} failed SHA-1 verification"),
                    ));
                }
                self.cached_blk_idx = Some(blk_n);
            }

            let data = &self.raw_block_buf[0x400..0x10000];
            let take = (out.len() as u64)
                .min(rem)
                .min((0xFC00 - blk_off) as u64) as usize;
            out[..take].copy_from_slice(&data[blk_off..blk_off + take]);
            self.pos += take as u64;
            Ok(take)
        } else {
            if self.unhashed_buf_pos >= self.unhashed_buf_len {
                let logical_rem = self.file_size - self.pos;
                let need_bytes = logical_rem.saturating_add(self.unhashed_skip_initial as u64);
                let chunk_bytes = need_bytes.min(self.unhashed_buf.len() as u64).div_ceil(16) * 16;
                if self
                    .unhashed_file_pos
                    .checked_add(chunk_bytes)
                    .is_none_or(|e| e > self.content_byte_size)
                {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "WUP unhashed stream exceeds content size",
                    ));
                }
                let chunk_usize = chunk_bytes as usize;
                self.file.read_exact(&mut self.unhashed_buf[..chunk_usize])?;
                let cipher = self.cbc_cipher.as_mut().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "WUP CBC cipher uninitialized")
                })?;
                aes_decrypt_with_cipher(cipher, &mut self.unhashed_buf[..chunk_usize]);
                self.unhashed_buf_pos = self.unhashed_skip_initial;
                self.unhashed_skip_initial = 0;
                self.unhashed_buf_len = chunk_usize;
                self.unhashed_file_pos += chunk_bytes;
            }

            let avail = (self.unhashed_buf_len - self.unhashed_buf_pos)
                .min(out.len())
                .min((self.file_size - self.pos) as usize);
            out[..avail].copy_from_slice(
                &self.unhashed_buf[self.unhashed_buf_pos..self.unhashed_buf_pos + avail],
            );
            self.unhashed_buf_pos += avail;
            self.pos += avail as u64;
            Ok(avail)
        }
    }
}

impl VirtualSource for EncryptedWupSource {
    fn root_path(&self) -> &Path {
        &self.root
    }

    fn kind(&self) -> InputKind {
        InputKind::EncryptedWup
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(self
            .files
            .iter()
            .map(|f| VirtualEntry {
                path: f.path.clone(),
                size: f.size,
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
            .ok_or_else(|| anyhow!("WUP file not found: {norm}"))?;
        Ok(self.files[idx].size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("WUP file not found: {norm}"))?;
        let f = &self.files[idx];
        let want = usize::try_from(f.size).context("WUP file exceeds addressable memory")?;
        self.read_wup_file_range(f, 0, want)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("WUP file not found: {norm}"))?;
        let f = self.files[idx].clone();
        let content = &self.contents[f.content_idx];
        Ok(Box::new(WupStreamReader::open(self.title_key, content, f)?))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("WUP file not found: {norm}"))?;
        self.read_wup_file_range(&self.files[idx], offset, len)
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.index.contains_key(&norm) {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        Some(self.files[idx].path.clone())
    }
}

// ============================================================================
// 6. GodotPckSource (Standalone `.pck` OR embedded `.exe`/ELF PCK v1-v4)
// ============================================================================

const PACK_DIR_ENCRYPTED: u32 = 1 << 0;
const PACK_REL_FILEBASE: u32 = 1 << 1;
const PACK_FILE_ENCRYPTED: u32 = 1 << 0;
const PACK_FILE_REMOVAL: u32 = 1 << 1;

#[derive(Clone)]
struct PckEntry {
    path: String,
    abs_offset: u64,
    size: u64,
}

struct GodotPckSource {
    root: PathBuf,
    entries: Vec<PckEntry>,
    index: HashMap<String, usize>,
    ci_index: HashMap<String, usize>,
}

impl GodotPckSource {
    fn open(path: &Path) -> Result<Self> {
        let mut f = open_file_long(path)
            .with_context(|| format!("Failed to open Godot PCK {}", path.display()))?;
        let file_len = f.metadata()?.len();
        ensure!(file_len >= 32, "Too small for Godot PCK");

        let pck_start = find_embedded_godot_pck_offset(&mut f, file_len)
            .context("No Godot PCK header or embedded PE/ELF PCK section found")?;

        f.seek(SeekFrom::Start(pck_start))?;
        let mut hdr = [0u8; 20];
        f.read_exact(&mut hdr)?;
        ensure!(&hdr[0..4] == b"GDPC", "Invalid GDPC header at pck_start");
        let format_ver = u32::from_le_bytes(hdr[4..8].try_into()?);
        ensure!(
            (1..=4).contains(&format_ver),
            "Unsupported Godot PCK format version {format_ver} (supported: 1..=4)"
        );

        let (flags, file_base, dir_offset) = if format_ver >= 3 {
            let mut ext = [0u8; 20];
            f.read_exact(&mut ext)?;
            (
                u32::from_le_bytes(ext[0..4].try_into()?),
                u64::from_le_bytes(ext[4..12].try_into()?),
                Some(u64::from_le_bytes(ext[12..20].try_into()?)),
            )
        } else if format_ver == 2 {
            let mut ext = [0u8; 12];
            f.read_exact(&mut ext)?;
            (
                u32::from_le_bytes(ext[0..4].try_into()?),
                u64::from_le_bytes(ext[4..12].try_into()?),
                None,
            )
        } else {
            (0u32, 0u64, None)
        };

        ensure!(
            (flags & PACK_DIR_ENCRYPTED) == 0,
            "Encrypted Godot PCK directories are not supported"
        );
        if let Some(dir_off) = dir_offset {
            let dir_abs = pck_start
                .checked_add(dir_off)
                .context("Godot PCK directory offset overflow")?;
            ensure!(dir_abs <= file_len, "Godot PCK directory offset past EOF");
            f.seek(SeekFrom::Start(dir_abs))?;
        } else {
            // Skip 16 reserved u32s (64 bytes)
            f.seek(SeekFrom::Current(64))?;
        }

        let mut cnt_buf = [0u8; 4];
        f.read_exact(&mut cnt_buf)?;
        let count = u32::from_le_bytes(cnt_buf) as usize;
        ensure!(count <= 500_000, "Suspicious Godot PCK entry count {count}");

        let base_add = if format_ver >= 3 || (format_ver == 2 && (flags & PACK_REL_FILEBASE) != 0) {
            pck_start
                .checked_add(file_base)
                .context("Godot PCK file_base overflow")?
        } else if format_ver == 2 {
            file_base
        } else {
            pck_start
        };

        let cap = count.min(4096);
        let mut raw_entries: Vec<Option<PckEntry>> = Vec::with_capacity(cap);
        let mut raw_index: HashMap<String, usize> = HashMap::with_capacity(cap);

        for _ in 0..count {
            let mut plen_b = [0u8; 4];
            f.read_exact(&mut plen_b)?;
            let plen = u32::from_le_bytes(plen_b) as usize;
            ensure!(plen <= 4096, "Godot PCK path too long ({plen} bytes)");
            let mut pbytes = vec![0u8; plen];
            f.read_exact(&mut pbytes)?;
            while pbytes.last() == Some(&0) {
                pbytes.pop();
            }
            let raw_path = String::from_utf8_lossy(&pbytes);
            let stripped = raw_path.strip_prefix("res://").unwrap_or(&raw_path);
            let norm = normalize_rel_path(stripped)?;

            let mut meta = [0u8; 32]; // offset(8) + size(8) + md5(16)
            f.read_exact(&mut meta)?;
            let off = u64::from_le_bytes(meta[0..8].try_into()?);
            let sz = u64::from_le_bytes(meta[8..16].try_into()?);
            let fflags = if format_ver >= 2 {
                let mut fb = [0u8; 4];
                f.read_exact(&mut fb)?;
                u32::from_le_bytes(fb)
            } else {
                0u32
            };

            ensure!(
                (fflags & PACK_FILE_ENCRYPTED) == 0,
                "Encrypted Godot PCK entry '{norm}' is not supported"
            );
            if (fflags & PACK_FILE_REMOVAL) != 0 {
                if let Some(old_idx) = raw_index.remove(&norm) {
                    raw_entries[old_idx] = None;
                }
                continue;
            }

            let abs_offset = base_add
                .checked_add(off)
                .context("Godot PCK entry offset overflow")?;
            ensure!(
                abs_offset
                    .checked_add(sz)
                    .is_some_and(|e| e <= file_len),
                "Godot PCK entry '{norm}' extends past EOF"
            );

            let entry = PckEntry {
                path: norm.clone(),
                abs_offset,
                size: sz,
            };
            if let Some(&old_idx) = raw_index.get(&norm) {
                raw_entries[old_idx] = Some(entry);
            } else {
                let idx = raw_entries.len();
                raw_entries.push(Some(entry));
                raw_index.insert(norm, idx);
            }
        }

        let mut entries = Vec::with_capacity(raw_index.len());
        let mut index = HashMap::with_capacity(raw_index.len());
        let mut ci_index = HashMap::with_capacity(raw_index.len());
        for opt in raw_entries {
            if let Some(e) = opt {
                let idx = entries.len();
                let ci_key = e.path.to_ascii_lowercase();
                index.insert(e.path.clone(), idx);
                ci_index.insert(ci_key, idx);
                entries.push(e);
            }
        }

        Ok(Self {
            root: path.to_path_buf(),
            entries,
            index,
            ci_index,
        })
    }
}

impl VirtualSource for GodotPckSource {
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
            .map(|e| VirtualEntry {
                path: e.path.clone(),
                size: e.size,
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
        Ok(self.entries[idx].size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("PCK entry not found: {norm}"))?;
        let e = &self.entries[idx];
        let mut f = open_file_long(&self.root)?;
        f.seek(SeekFrom::Start(e.abs_offset))?;
        let mut out = Vec::with_capacity(e.size.min(MAX_PREALLOC_BYTES as u64) as usize);
        f.take(e.size).read_to_end(&mut out)?;
        ensure!(
            out.len() as u64 == e.size,
            "PCK entry '{norm}' truncated (got {}, expected {})",
            out.len(),
            e.size
        );
        Ok(out)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("PCK entry not found: {norm}"))?;
        let e = &self.entries[idx];
        let mut f = open_file_long(&self.root)?;
        f.seek(SeekFrom::Start(e.abs_offset))?;
        Ok(Box::new(StoredSliceReader {
            file: f,
            remaining: e.size,
        }))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("PCK entry not found: {norm}"))?;
        let e = &self.entries[idx];
        if offset >= e.size || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (e.size - offset).min(len as u64) as usize;
        let mut f = open_file_long(&self.root)?;
        let seek_pos = e
            .abs_offset
            .checked_add(offset)
            .context("PCK range offset overflow")?;
        f.seek(SeekFrom::Start(seek_pos))?;
        let mut out = vec![0u8; avail];
        f.read_exact(&mut out)?;
        Ok(out)
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path).ok()?;
        if self.index.contains_key(&norm) {
            return Some(norm);
        }
        let idx = *self.ci_index.get(&norm.to_ascii_lowercase())?;
        Some(self.entries[idx].path.clone())
    }
}

// ============================================================================
// 7. SingleFileSource (`.exe`, InnoSetup `.exe`, `.rpx`, standalone files)
// ============================================================================

struct SingleFileSource {
    root: PathBuf,
    kind: InputKind,
    file_name: String,
    size: u64,
}

impl SingleFileSource {
    fn open(path: &Path, kind: InputKind) -> Result<Self> {
        let size = metadata_long(path)?.len();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        Ok(Self {
            root: path.to_path_buf(),
            kind,
            file_name,
            size,
        })
    }

    fn matches(&self, rel_path: &str) -> bool {
        let norm = rel_path.trim().trim_start_matches(['/', '\\']);
        norm.is_empty() || norm.eq_ignore_ascii_case(&self.file_name)
    }
}

impl VirtualSource for SingleFileSource {
    fn root_path(&self) -> &Path {
        &self.root
    }

    fn kind(&self) -> InputKind {
        self.kind
    }

    fn list_entries(&self) -> Result<Vec<VirtualEntry>> {
        Ok(vec![VirtualEntry {
            path: self.file_name.clone(),
            size: self.size,
        }])
    }

    fn exists(&self, rel_path: &str) -> bool {
        self.matches(rel_path)
    }

    fn file_size(&self, rel_path: &str) -> Result<u64> {
        ensure!(
            self.matches(rel_path),
            "SingleFileSource has only '{}'",
            self.file_name
        );
        Ok(self.size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        ensure!(
            self.matches(rel_path),
            "SingleFileSource has only '{}'",
            self.file_name
        );
        Ok(read_long(&self.root)?)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        ensure!(
            self.matches(rel_path),
            "SingleFileSource has only '{}'",
            self.file_name
        );
        Ok(Box::new(open_file_long(&self.root)?))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        ensure!(
            self.matches(rel_path),
            "SingleFileSource has only '{}'",
            self.file_name
        );
        if offset >= self.size || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (self.size - offset).min(len as u64) as usize;
        let mut f = open_file_long(&self.root)?;
        f.seek(SeekFrom::Start(offset))?;
        let mut out = vec![0u8; avail];
        f.read_exact(&mut out)?;
        Ok(out)
    }

    fn host_path(&self, rel_path: &str) -> Option<PathBuf> {
        self.matches(rel_path).then(|| self.root.clone())
    }

    fn find_path_ci(&self, rel_path: &str) -> Option<String> {
        self.matches(rel_path).then(|| self.file_name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;

    type AesCbcEnc = cbc::Encryptor<aes::Aes128>;

    fn aes_encrypt_in_place(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) {
        let mut cipher = AesCbcEnc::new(key.into(), iv.into());
        for block in data.as_chunks_mut::<16>().0 {
            cipher.encrypt_block_mut(block.into());
        }
    }

    /// Encode a 7z variable-length u64 (standard 7z NUMBER encoding).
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

    /// Build a minimal valid raw `.7z` archive with Copy codec (or optional AES256 coder to simulate encrypted 7z).
    fn build_minimal_7z(files: &[(&str, &[u8])], encrypted_coder: bool) -> Vec<u8> {
        let mut pack_data = Vec::new();
        for (_, data) in files {
            pack_data.extend_from_slice(data);
        }
        let total_unpacked = pack_data.len() as u64;

        let mut header = Vec::new();
        header.push(0x01); // kHeader

        // kMainStreamsInfo
        header.push(0x04);
        // kPackInfo
        header.push(0x06);
        write_7z_num(&mut header, 0); // PackPos
        write_7z_num(&mut header, 1); // NumPackStreams
        header.push(0x09); // kSize
        write_7z_num(&mut header, total_unpacked);
        header.push(0x00); // kEnd PackInfo

        // kUnpackInfo
        header.push(0x07);
        header.push(0x0B); // kFolder
        write_7z_num(&mut header, 1); // NumFolders
        header.push(0x00); // External = 0
        if encrypted_coder {
            // 1 coder: AES256-SHA256 method ID = [0x06, 0xF1, 0x07, 0x01] with properties
            write_7z_num(&mut header, 1); // NumCoders
            header.push(0x24); // id_size=4, has_attributes=1
            header.extend_from_slice(&[0x06, 0xF1, 0x07, 0x01]);
            write_7z_num(&mut header, 2); // properties size
            header.extend_from_slice(&[0x00, 0x00]); // minimal AES props
        } else {
            // 1 coder: Copy method ID = [0x00]
            write_7z_num(&mut header, 1); // NumCoders
            header.push(0x01); // id_size=1, simple, no attributes
            header.push(0x00); // Copy
        }
        header.push(0x0C); // kCodersUnpackSize
        write_7z_num(&mut header, total_unpacked);
        header.push(0x00); // kEnd UnpackInfo

        // kSubStreamsInfo
        header.push(0x08);
        header.push(0x0D); // kNumUnpackStream
        write_7z_num(&mut header, files.len() as u64);
        if files.len() > 1 {
            header.push(0x09); // kSize (N-1 entries)
            for (_, data) in &files[..files.len() - 1] {
                write_7z_num(&mut header, data.len() as u64);
            }
        }
        header.push(0x00); // kEnd SubStreamsInfo
        header.push(0x00); // kEnd MainStreamsInfo

        // kFilesInfo
        header.push(0x05);
        write_7z_num(&mut header, files.len() as u64);
        // kName
        header.push(0x11);
        let mut names_payload = vec![0x00u8]; // External = 0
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
        out.extend_from_slice(&[0x00, 0x04]); // version 0.4
        out.extend_from_slice(&start_hdr_crc.to_le_bytes());
        out.extend_from_slice(&start_hdr);
        out.extend_from_slice(&pack_data);
        out.extend_from_slice(&header);
        out
    }

    #[test]
    fn opens_directory_zip_wuhb_and_encrypted_wup_transparently() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("sample_dir");
        fs::create_dir_all(dir.join("sub"))?;
        fs::write(dir.join("hello.txt"), b"Hello VirtualSource!")?;
        fs::write(dir.join("sub/data.bin"), b"0123456789ABCDEF")?;

        // Directory source
        let ds = open_virtual_source(&dir, &OpenOptions::default())?;
        assert_eq!(ds.kind(), InputKind::Directory);
        assert_eq!(ds.read_file("hello.txt")?, b"Hello VirtualSource!");
        assert_eq!(ds.read_range("sub/data.bin", 4, 6)?, b"456789");

        // ZIP source
        let zp = tmp.path().join("sample.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&zp)?);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("hello.txt", opts)?;
            zw.write_all(b"Hello ZIP!")?;
            zw.finish()?;
        }
        let zs = open_virtual_source(&zp, &OpenOptions::default())?;
        assert_eq!(zs.kind(), InputKind::Zip);
        assert_eq!(zs.read_file("hello.txt")?, b"Hello ZIP!");

        // Synthetic minimal ZArchive (.wua) with 1 uncompressed 64 KiB block!
        let wua_path = tmp.path().join("sample.wua");
        {
            let payload = b"Hello Cemu WUA ZArchive!";
            let mut block = vec![0u8; ZARCHIVE_BLOCK_SIZE];
            block[..payload.len()].copy_from_slice(payload);

            let comp_off = 0u64;
            let comp_sz = block.len() as u64;

            // 1 offset record (40 bytes): base_offset=0, size[0] = 65535 (65536 - 1)
            let mut rec = vec![0u8; 40];
            rec[8..10].copy_from_slice(&((ZARCHIVE_BLOCK_SIZE - 1) as u16).to_be_bytes());
            let rec_off = comp_sz;
            let rec_sz = rec.len() as u64;

            // Name table: "\x00" for root + "\x09hello.txt"
            let mut names = vec![0u8]; // off 0: len 0 ("")
            let name_str = b"hello.txt";
            let file_name_off = names.len() as u32;
            names.push(name_str.len() as u8);
            names.extend_from_slice(name_str);
            let name_off = rec_off + rec_sz;
            let name_sz = names.len() as u64;

            // File tree: node 0 = root dir (start=1, count=1), node 1 = file (off=0, sz=payload.len())
            let mut tree = Vec::new();
            tree.extend_from_slice(&0u32.to_be_bytes());
            tree.extend_from_slice(&1u32.to_be_bytes());
            tree.extend_from_slice(&1u32.to_be_bytes());
            tree.extend_from_slice(&0u32.to_be_bytes());
            tree.extend_from_slice(&(0x8000_0000u32 | file_name_off).to_be_bytes());
            tree.extend_from_slice(&0u32.to_be_bytes());
            tree.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            tree.extend_from_slice(&0u32.to_be_bytes());
            let tree_off = name_off + name_sz;
            let tree_sz = tree.len() as u64;

            let total_size = tree_off + tree_sz + 144;
            let mut footer = vec![0u8; 144];
            footer[0..8].copy_from_slice(&comp_off.to_be_bytes());
            footer[8..16].copy_from_slice(&comp_sz.to_be_bytes());
            footer[16..24].copy_from_slice(&rec_off.to_be_bytes());
            footer[24..32].copy_from_slice(&rec_sz.to_be_bytes());
            footer[32..40].copy_from_slice(&name_off.to_be_bytes());
            footer[40..48].copy_from_slice(&name_sz.to_be_bytes());
            footer[48..56].copy_from_slice(&tree_off.to_be_bytes());
            footer[56..64].copy_from_slice(&tree_sz.to_be_bytes());
            footer[128..136].copy_from_slice(&total_size.to_be_bytes());
            footer[136..140].copy_from_slice(&ZARCHIVE_VERSION1.to_be_bytes());
            footer[140..144].copy_from_slice(&ZARCHIVE_MAGIC.to_be_bytes());

            let mut f = File::create(&wua_path)?;
            f.write_all(&block)?;
            f.write_all(&rec)?;
            f.write_all(&names)?;
            f.write_all(&tree)?;
            f.write_all(&footer)?;
        }
        let ws = open_virtual_source(&wua_path, &OpenOptions::default())?;
        assert_eq!(ws.kind(), InputKind::Wua);
        assert_eq!(ws.read_file("hello.txt")?, b"Hello Cemu WUA ZArchive!");
        assert_eq!(ws.read_range("hello.txt", 6, 4)?, b"Cemu");

        // Godot PCK v4 (with dir_offset at end of PCK) embedded inside a dummy .exe
        let pck_exe = tmp.path().join("game_embedded.exe");
        {
            let exe_stub = b"MZ\x90\x00FAKE_WINDOWS_EXE_STUB_PADDING_BYTES";
            let pck_start = exe_stub.len() as u64;
            let file_payload = b"godot_4_5_asset_payload_data";
            let file_base = 128u64;
            let mut pck = Vec::new();
            pck.extend_from_slice(b"GDPC");
            pck.extend_from_slice(&4u32.to_le_bytes());
            pck.extend_from_slice(&4u32.to_le_bytes());
            pck.extend_from_slice(&5u32.to_le_bytes());
            pck.extend_from_slice(&0u32.to_le_bytes());
            pck.extend_from_slice(&2u32.to_le_bytes()); // PACK_REL_FILEBASE
            pck.extend_from_slice(&file_base.to_le_bytes());
            let dir_offset_pos = pck.len();
            pck.extend_from_slice(&0u64.to_le_bytes());
            pck.resize(file_base as usize, 0);
            pck.extend_from_slice(file_payload);
            let dir_offset = pck.len() as u64;
            pck[dir_offset_pos..dir_offset_pos + 8].copy_from_slice(&dir_offset.to_le_bytes());
            pck.extend_from_slice(&1u32.to_le_bytes());
            let path_bytes = b"res://project.godot\0";
            pck.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
            pck.extend_from_slice(path_bytes);
            pck.extend_from_slice(&0u64.to_le_bytes());
            pck.extend_from_slice(&(file_payload.len() as u64).to_le_bytes());
            pck.extend_from_slice(&[0u8; 16]);
            pck.extend_from_slice(&0u32.to_le_bytes());

            let pck_size = pck.len() as u64;
            let mut full = Vec::new();
            full.extend_from_slice(exe_stub);
            full.extend_from_slice(&pck);
            full.extend_from_slice(&pck_size.to_le_bytes());
            full.extend_from_slice(b"GDPC");
            assert_eq!(pck_start, exe_stub.len() as u64);
            fs::write(&pck_exe, &full)?;
        }
        let ps = open_virtual_source(&pck_exe, &OpenOptions::default())?;
        assert_eq!(ps.kind(), InputKind::GodotPck);
        assert_eq!(ps.read_file("project.godot")?, b"godot_4_5_asset_payload_data");
        assert_eq!(ps.read_range("project.godot", 6, 3)?, b"4_5");

        // User keys.txt & otp.bin parser test (zero proprietary keys!)
        let keys_txt = tmp.path().join("keys.txt");
        let fake_common = "0102030405060708090a0b0c0d0e0f10";
        fs::write(&keys_txt, format!("# test\n{fake_common} # Wii U Common Key\n"))?;
        let parsed = parse_user_keys(&OpenOptions {
            keys_path: Some(keys_txt),
            ..Default::default()
        })?;
        assert_eq!(
            parsed.wiiu_common_key,
            Some([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16])
        );

        let otp_bin = tmp.path().join("otp.bin");
        let mut otp = vec![0u8; 1024];
        otp[0xE0..0xF0].copy_from_slice(&[0xAA; 16]);
        fs::write(&otp_bin, &otp)?;
        let parsed_otp = parse_user_keys(&OpenOptions {
            keys_path: Some(otp_bin),
            ..Default::default()
        })?;
        assert_eq!(parsed_otp.wiiu_common_key, Some([0xAA; 16]));

        Ok(())
    }

    #[test]
    fn input_edge_cases_paths_keys_zip_and_pe_elf_pck() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // 1. normalize_rel_path rejects Windows drive-letter paths & normalizes backslashes
        assert!(normalize_rel_path(r"C:\Windows\system32").is_err());
        assert!(normalize_rel_path("c:/foo/bar").is_err());
        assert!(normalize_rel_path("../secret").is_err());
        assert_eq!(
            normalize_rel_path(r"content\Data\level.dat")?,
            "content/Data/level.dat"
        );

        // 2. parse_user_keys: missing path errors, BOM + 0x + // comments work, renamed otp.dat works
        let missing = tmp.path().join("does_not_exist.txt");
        assert!(parse_user_keys(&OpenOptions {
            keys_path: Some(missing),
            ..Default::default()
        })
        .is_err());

        let bom_keys = tmp.path().join("bom_keys.txt");
        fs::write(
            &bom_keys,
            "\u{FEFF}// header comment\n0x112233445566778899aabbccddeeff00 // Common Key\n",
        )?;
        let parsed_bom = parse_user_keys(&OpenOptions {
            keys_path: Some(bom_keys),
            ..Default::default()
        })?;
        assert_eq!(
            parsed_bom.wiiu_common_key,
            Some([
                0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE,
                0xFF, 0x00
            ])
        );

        let renamed_otp = tmp.path().join("otp_backup.dat");
        let mut otp = vec![0xFFu8; 1024];
        otp[0xE0..0xF0].copy_from_slice(&[0x5C; 16]);
        fs::write(&renamed_otp, &otp)?;
        let parsed_renamed_otp = parse_user_keys(&OpenOptions {
            keys_path: Some(renamed_otp),
            ..Default::default()
        })?;
        assert_eq!(parsed_renamed_otp.wiiu_common_key, Some([0x5C; 16]));

        // 3. ZipSource: deduplicates entries and reads Stored ranges cleanly
        let zp = tmp.path().join("dupes_stored.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&zp)?);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zw.start_file("sub\\asset.bin", opts)?;
            zw.write_all(b"OLD_BYTES")?;
            zw.start_file("sub/asset.bin", opts)?;
            zw.write_all(b"0123456789ABCDEF")?;
            zw.finish()?;
        }
        let zs = open_virtual_source(&zp, &OpenOptions::default())?;
        assert_eq!(zs.list_entries()?.len(), 1);
        assert_eq!(zs.read_range("sub/asset.bin", 4, 6)?, b"456789");

        // Helper minimal PCK v2 payload
        let make_pck = |payload: &[u8]| -> Vec<u8> {
            let file_base = 256u64;
            let mut pck = Vec::new();
            pck.extend_from_slice(b"GDPC");
            pck.extend_from_slice(&2u32.to_le_bytes()); // format_ver = 2
            pck.extend_from_slice(&4u32.to_le_bytes());
            pck.extend_from_slice(&2u32.to_le_bytes());
            pck.extend_from_slice(&0u32.to_le_bytes());
            pck.extend_from_slice(&2u32.to_le_bytes()); // PACK_REL_FILEBASE
            pck.extend_from_slice(&file_base.to_le_bytes());
            pck.resize(96, 0); // reserved
            pck.extend_from_slice(&1u32.to_le_bytes()); // file_count
            let path_bytes = b"res://game.cfg\0";
            pck.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
            pck.extend_from_slice(path_bytes);
            pck.extend_from_slice(&0u64.to_le_bytes());
            pck.extend_from_slice(&(payload.len() as u64).to_le_bytes());
            pck.extend_from_slice(&[0u8; 16]);
            pck.extend_from_slice(&0u32.to_le_bytes());
            if pck.len() < file_base as usize {
                pck.resize(file_base as usize, 0);
            }
            pck.extend_from_slice(payload);
            pck
        };

        // 4. Godot PCK inside synthetic Windows PE `.pck` section (without EOF trailer)
        let pe_pck_path = tmp.path().join("pe_section.exe");
        {
            let pck = make_pck(b"PE_PCK_PAYLOAD");
            let mut pe = vec![0u8; 0x200];
            pe[0..2].copy_from_slice(b"MZ");
            pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
            pe[0x80..0x84].copy_from_slice(b"PE\0\0");
            pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
            pe[0x94..0x96].copy_from_slice(&0u16.to_le_bytes());
            pe[0x98..0x9C].copy_from_slice(b".pck");
            pe[0x98 + 16..0x98 + 20].copy_from_slice(&(pck.len() as u32).to_le_bytes());
            pe[0x98 + 20..0x98 + 24].copy_from_slice(&0x200u32.to_le_bytes());
            pe.extend_from_slice(&pck);
            fs::write(&pe_pck_path, &pe)?;
        }
        let pe_src = open_virtual_source(&pe_pck_path, &OpenOptions::default())?;
        assert_eq!(pe_src.kind(), InputKind::GodotPck);
        assert_eq!(pe_src.read_file("game.cfg")?, b"PE_PCK_PAYLOAD");

        // 5. Godot PCK inside synthetic Linux ELF64 `pck` section (without EOF trailer)
        let elf_pck_path = tmp.path().join("elf_section.x86_64");
        {
            let pck = make_pck(b"ELF_PCK_PAYLOAD");
            let shstr = b"\0.shstrtab\0pck\0";
            let pck_off = 64u64;
            let shstr_off = pck_off + pck.len() as u64;
            let shoff = shstr_off + shstr.len() as u64;
            let mut elf = vec![0u8; shoff as usize + 3 * 64];
            elf[0..4].copy_from_slice(b"\x7fELF");
            elf[4] = 2;
            elf[5] = 1;
            elf[40..48].copy_from_slice(&shoff.to_le_bytes());
            elf[58..60].copy_from_slice(&64u16.to_le_bytes());
            elf[60..62].copy_from_slice(&3u16.to_le_bytes());
            elf[62..64].copy_from_slice(&1u16.to_le_bytes());
            elf[pck_off as usize..pck_off as usize + pck.len()].copy_from_slice(&pck);
            elf[shstr_off as usize..shstr_off as usize + shstr.len()].copy_from_slice(shstr);
            let s1 = shoff as usize + 64;
            elf[s1..s1 + 4].copy_from_slice(&1u32.to_le_bytes());
            elf[s1 + 24..s1 + 32].copy_from_slice(&shstr_off.to_le_bytes());
            elf[s1 + 32..s1 + 40].copy_from_slice(&(shstr.len() as u64).to_le_bytes());
            let s2 = shoff as usize + 128;
            elf[s2..s2 + 4].copy_from_slice(&11u32.to_le_bytes());
            elf[s2 + 24..s2 + 32].copy_from_slice(&pck_off.to_le_bytes());
            elf[s2 + 32..s2 + 40].copy_from_slice(&(pck.len() as u64).to_le_bytes());
            fs::write(&elf_pck_path, &elf)?;
        }
        let elf_src = open_virtual_source(&elf_pck_path, &OpenOptions::default())?;
        assert_eq!(elf_src.kind(), InputKind::GodotPck);
        assert_eq!(elf_src.read_file("game.cfg")?, b"ELF_PCK_PAYLOAD");

        Ok(())
    }

    #[test]
    fn zarchive_48bit_high_offset_bounds_and_cycle_guards() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // Helper to assemble a synthetic .wua with arbitrary offset records and node table
        let write_wua = |path: &Path,
                         block: &[u8],
                         offset_records: &[u8],
                         names: &[u8],
                         tree: &[u8]|
         -> Result<()> {
            let comp_off = 0u64;
            let comp_sz = block.len() as u64;
            let rec_off = comp_sz;
            let rec_sz = offset_records.len() as u64;
            let name_off = rec_off + rec_sz;
            let name_sz = names.len() as u64;
            let tree_off = name_off + name_sz;
            let tree_sz = tree.len() as u64;
            let total_size = tree_off + tree_sz + 144;

            let mut footer = vec![0u8; 144];
            footer[0..8].copy_from_slice(&comp_off.to_be_bytes());
            footer[8..16].copy_from_slice(&comp_sz.to_be_bytes());
            footer[16..24].copy_from_slice(&rec_off.to_be_bytes());
            footer[24..32].copy_from_slice(&rec_sz.to_be_bytes());
            footer[32..40].copy_from_slice(&name_off.to_be_bytes());
            footer[40..48].copy_from_slice(&name_sz.to_be_bytes());
            footer[48..56].copy_from_slice(&tree_off.to_be_bytes());
            footer[56..64].copy_from_slice(&tree_sz.to_be_bytes());
            footer[128..136].copy_from_slice(&total_size.to_be_bytes());
            footer[136..140].copy_from_slice(&ZARCHIVE_VERSION1.to_be_bytes());
            footer[140..144].copy_from_slice(&ZARCHIVE_MAGIC.to_be_bytes());

            let mut f = File::create(path)?;
            f.write_all(block)?;
            f.write_all(offset_records)?;
            f.write_all(names)?;
            f.write_all(tree)?;
            f.write_all(&footer)?;
            Ok(())
        };

        // 1. Valid 48-bit high-offset test: file sits at offset 1 << 32 (4 GiB) + 16!
        //    4,096 records cover exactly 4 GiB (65,536 * 64 KiB); record 4,096 covers 4 GiB..4 GiB + 1 MiB.
        let payload = b"48BIT_HIGH_OFFSET_OVER_4GIB_PAYLOAD!";
        let mut block = vec![0u8; ZARCHIVE_BLOCK_SIZE];
        block[16..16 + payload.len()].copy_from_slice(payload);

        let mut recs = vec![0u8; 4097 * 40];
        let last_rec = 4096 * 40;
        // base_offset = 0, sizes[0] = 65535 (uncompressed 64 KiB block at comp_off + 0)
        recs[last_rec + 8..last_rec + 10]
            .copy_from_slice(&((ZARCHIVE_BLOCK_SIZE - 1) as u16).to_be_bytes());

        let mut names = vec![0u8];
        let fname = b"BigTitle.bin";
        let fname_off = names.len() as u32;
        names.push(fname.len() as u8);
        names.extend_from_slice(fname);

        let mut tree = Vec::new();
        // Node 0: root dir (start=1, count=1)
        tree.extend_from_slice(&0u32.to_be_bytes());
        tree.extend_from_slice(&1u32.to_be_bytes());
        tree.extend_from_slice(&1u32.to_be_bytes());
        tree.extend_from_slice(&0u32.to_be_bytes());
        // Node 1: file at offset = (1 << 32) + 16, size = payload.len()
        // n[3] = (fileOffsetHigh << 16) | fileSizeHigh = (1 << 16) | 0
        tree.extend_from_slice(&(0x8000_0000u32 | fname_off).to_be_bytes());
        tree.extend_from_slice(&16u32.to_be_bytes()); // fileOffsetLow
        tree.extend_from_slice(&(payload.len() as u32).to_be_bytes()); // fileSizeLow
        tree.extend_from_slice(&(1u32 << 16).to_be_bytes()); // fileOffsetHigh=1, fileSizeHigh=0

        let high_wua = tmp.path().join("high_offset.wua");
        write_wua(&high_wua, &block, &recs, &names, &tree)?;

        let ws = open_virtual_source(&high_wua, &OpenOptions::default())?;
        assert_eq!(ws.kind(), InputKind::Wua);
        assert_eq!(ws.file_size("BigTitle.bin")?, payload.len() as u64);
        assert_eq!(ws.read_file("BigTitle.bin")?, payload);
        assert_eq!(ws.read_range("BigTitle.bin", 6, 11)?, b"HIGH_OFFSET");
        assert_eq!(
            ws.find_path_ci("bigtitle.bin").as_deref(),
            Some("BigTitle.bin")
        );

        // 2. Out-of-bounds offset/size (fileOffsetHigh=2 exceeds 4097 offset records) must be rejected!
        let mut oob_tree = tree.clone();
        oob_tree[28..32].copy_from_slice(&(2u32 << 16).to_be_bytes());
        let oob_wua = tmp.path().join("oob.wua");
        write_wua(&oob_wua, &block, &recs, &names, &oob_tree)?;
        assert!(open_virtual_source(&oob_wua, &OpenOptions::default()).is_err());

        // 3. Cyclic directory node (node 0 -> child 0) must be rejected cleanly without stack overflow!
        let mut cyclic_tree = Vec::new();
        cyclic_tree.extend_from_slice(&0u32.to_be_bytes());
        cyclic_tree.extend_from_slice(&0u32.to_be_bytes()); // start = 0 (points back to root!)
        cyclic_tree.extend_from_slice(&1u32.to_be_bytes());
        cyclic_tree.extend_from_slice(&0u32.to_be_bytes());
        let cyc_wua = tmp.path().join("cyclic.wua");
        write_wua(&cyc_wua, &block, &recs[..40], &names, &cyclic_tree)?;
        assert!(open_virtual_source(&cyc_wua, &OpenOptions::default()).is_err());

        // 4. Real zstd-compressed block + decompression bomb (> 64 KiB) rejection!
        let mut zstd_plain = vec![0u8; ZARCHIVE_BLOCK_SIZE];
        let zstd_msg = b"ZSTD_COMPRESSED_WUA_BLOCK_DATA";
        zstd_plain[..zstd_msg.len()].copy_from_slice(zstd_msg);
        let zstd_comp = zstd::stream::encode_all(Cursor::new(&zstd_plain), 3)?;
        assert!(zstd_comp.len() < ZARCHIVE_BLOCK_SIZE);

        let mut zrec = vec![0u8; 40];
        zrec[8..10].copy_from_slice(&((zstd_comp.len() - 1) as u16).to_be_bytes());
        let mut ztree = Vec::new();
        ztree.extend_from_slice(&0u32.to_be_bytes());
        ztree.extend_from_slice(&1u32.to_be_bytes());
        ztree.extend_from_slice(&1u32.to_be_bytes());
        ztree.extend_from_slice(&0u32.to_be_bytes());
        ztree.extend_from_slice(&(0x8000_0000u32 | fname_off).to_be_bytes());
        ztree.extend_from_slice(&0u32.to_be_bytes());
        ztree.extend_from_slice(&(zstd_msg.len() as u32).to_be_bytes());
        ztree.extend_from_slice(&0u32.to_be_bytes());

        let zstd_wua = tmp.path().join("zstd_ok.wua");
        write_wua(&zstd_wua, &zstd_comp, &zrec, &names, &ztree)?;
        let zsrc = open_virtual_source(&zstd_wua, &OpenOptions::default())?;
        assert_eq!(zsrc.read_file("BigTitle.bin")?, zstd_msg);

        // Bomb: zstd block decompresses to 65 KiB (> 64 KiB limit)!
        let bomb_comp = zstd::stream::encode_all(Cursor::new(vec![0u8; ZARCHIVE_BLOCK_SIZE + 1024]), 3)?;
        let mut brec = vec![0u8; 40];
        brec[8..10].copy_from_slice(&((bomb_comp.len() - 1) as u16).to_be_bytes());
        let bomb_wua = tmp.path().join("zstd_bomb.wua");
        write_wua(&bomb_wua, &bomb_comp, &brec, &names, &ztree)?;
        let bsrc = open_virtual_source(&bomb_wua, &OpenOptions::default())?;
        let berr = bsrc
            .read_file("BigTitle.bin")
            .expect_err("ZArchive >64 KiB zstd block must fail");
        assert!(berr.to_string().contains("exceeded"));

        Ok(())
    }

    #[test]
    fn zip_slip_and_drive_letter_bypasses_rejected() -> Result<()> {
        for bad in [
            "./C:/Windows/win.ini",
            "foo/C:/bar",
            "///C:/evil.exe",
            "C:\\Windows\\System32",
            "foo/../bar",
            "./../secret",
            "file.txt:ads",
            "bad\x07ctrl/file.txt",
            "bad\0null/file.txt",
        ] {
            assert!(
                normalize_rel_path(bad).is_err(),
                "normalize_rel_path should reject '{bad}'"
            );
            assert!(
                sanitize_zip_rel_path(bad).is_err(),
                "sanitize_zip_rel_path should reject '{bad}'"
            );
        }
        assert!(sanitize_zip_rel_path("/etc/passwd").is_err());
        assert!(sanitize_zip_rel_path("\\Windows\\System32").is_err());

        // Junk filters (case-insensitive)
        assert_eq!(sanitize_zip_rel_path("__macosx/foo/bar")?, None);
        assert_eq!(sanitize_zip_rel_path("sub/.ds_store")?, None);
        assert_eq!(sanitize_zip_rel_path("sub/THUMBS.DB")?, None);
        assert_eq!(sanitize_zip_rel_path("sub/Desktop.INI")?, None);
        assert_eq!(sanitize_zip_rel_path("sub/._resource")?, None);
        assert_eq!(
            sanitize_zip_rel_path("./sub/./good.bin")?,
            Some("sub/good.bin".to_string())
        );
        Ok(())
    }

    #[test]
    fn retail_update_wup_fst_dir_not_in_pkg_sparse_idx_flags4_nested_and_zipped() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let common_key: [u8; 16] = [
            0x42, 0x10, 0x99, 0xAB, 0xCD, 0xEF, 0x01, 0x23, 0x45, 0x67, 0x89, 0xFE, 0xDC, 0xBA,
            0x76, 0x54,
        ];
        let wrong_key: [u8; 16] = [0x99; 16];
        let title_key: [u8; 16] = [
            0xA1, 0xB2, 0xC3, 0xD4, 0xE5, 0xF6, 0x07, 0x18, 0x29, 0x3A, 0x4B, 0x5C, 0x6D, 0x7E,
            0x8F, 0x90,
        ];
        let title_id: u64 = 0x0005_000E_101D_7500;

        // Build title.tik encrypting title_key with common_key and IV = title_id || 0..0
        let mut tik = vec![0u8; 0x350];
        tik[0x1DC..0x1E4].copy_from_slice(&title_id.to_be_bytes());
        let mut enc_tk = title_key;
        let mut tik_iv = [0u8; 16];
        tik_iv[..8].copy_from_slice(&title_id.to_be_bytes());
        aes_encrypt_in_place(&common_key, &tik_iv, &mut enc_tk);
        tik[0x1BF..0x1CF].copy_from_slice(&enc_tk);

        // Content 0 (FST): id=0x00000010, non-zero TMD index = 2, unhashed
        // Content 1 (unhashed, sparse index=5): id=0x00000020 -> holds file at raw byte offset 37 (flags & 4 != 0!)
        // Content 2 (hashed, sparse index=9): id=0x00000030 -> holds multi-block file spanning 2 x 0xFC00 blocks!
        let unhashed_payload = b"RETAIL_UPDATE_FLAGS4_RAW_OFFSET_PAYLOAD";
        let unhashed_raw_off: u32 = 37; // NOT aligned to 16 or 32 — exercises flags & 4 + unaligned CBC skip!
        let mut c1_plain = vec![0xCCu8; 256];
        c1_plain[unhashed_raw_off as usize..unhashed_raw_off as usize + unhashed_payload.len()]
            .copy_from_slice(unhashed_payload);
        let mut c1_enc = c1_plain.clone();
        let mut c1_iv = [0u8; 16];
        c1_iv[..2].copy_from_slice(&5u16.to_be_bytes());
        aes_encrypt_in_place(&title_key, &c1_iv, &mut c1_enc);

        // Hashed content 2 (index=9): 2 logical blocks (0xFC00 * 2 bytes), file starts at offset 32*100 = 3200
        // and spans across block 0 -> block 1 boundary (size = 70_000 bytes)
        let hashed_file_off_units: u32 = 100; // * 32 = 3200
        let hashed_file_off = hashed_file_off_units as usize * 32;
        let hashed_payload: Vec<u8> = (0..70_000u32).map(|i| ((i * 31 + 7) & 0xFF) as u8).collect();
        let mut c2_logical = vec![0u8; 0xFC00 * 2];
        c2_logical[hashed_file_off..hashed_file_off + hashed_payload.len()]
            .copy_from_slice(&hashed_payload);
        let mut c2_enc = Vec::with_capacity(0x10000 * 2);
        let zero_iv = [0u8; 16];
        for blk_n in 0..2usize {
            let mut data = c2_logical[blk_n * 0xFC00..(blk_n + 1) * 0xFC00].to_vec();
            let sha: [u8; 20] = Sha1::digest(&data).into();
            let mut hashes = vec![0u8; 0x400];
            let h0 = (blk_n % 16) * 20;
            hashes[h0..h0 + 20].copy_from_slice(&sha);
            let data_iv: [u8; 16] = sha[..16].try_into().unwrap();
            aes_encrypt_in_place(&title_key, &data_iv, &mut data);
            aes_encrypt_in_place(&title_key, &zero_iv, &mut hashes);
            c2_enc.extend_from_slice(&hashes);
            c2_enc.extend_from_slice(&data);
        }

        // Build retail Update FST:
        // Node 0: root (next=6)
        // Node 1: DIR | NOT_IN_PACKAGE (0x81) "content" (next=6)
        // Node 2: DIR | NOT_IN_PACKAGE (0x81) "Common"  (next=6)
        // Node 3: FILE | NOT_IN_PACKAGE (0x80) "base_only.bin" (must be skipped!)
        // Node 4: FILE (0x00) "raw.bin", flags=0x0004 (byte offset!), tmd_index=5, off=37, size=unhashed_payload.len()
        // Node 5: FILE (0x00) "stream.bin", flags=0x0000 (sector offset!), tmd_index=9, off=100, size=70_000
        let mut strings = vec![0u8];
        let mut add_str = |s: &str| -> u32 {
            let off = strings.len() as u32;
            strings.extend_from_slice(s.as_bytes());
            strings.push(0);
            off
        };
        let s_content = add_str("content");
        let s_common = add_str("Common");
        let s_base_only = add_str("base_only.bin");
        let s_raw = add_str("raw.bin");
        let s_stream = add_str("stream.bin");

        let mut fst = Vec::new();
        fst.extend_from_slice(b"FST\0");
        fst.extend_from_slice(&32u32.to_be_bytes()); // sector_size = 32
        fst.extend_from_slice(&3u32.to_be_bytes()); // 3 contents
        fst.extend_from_slice(&[0u8; 20]);
        fst.extend_from_slice(&[0u8; 3 * 32]); // 3 content entries

        let push_node = |out: &mut Vec<u8>,
                         ty: u8,
                         name_off: u32,
                         a: u32,
                         b: u32,
                         flags: u16,
                         cidx: u16| {
            let mut row = [0u8; 16];
            row[0] = ty;
            row[1] = ((name_off >> 16) & 0xFF) as u8;
            row[2] = ((name_off >> 8) & 0xFF) as u8;
            row[3] = (name_off & 0xFF) as u8;
            row[4..8].copy_from_slice(&a.to_be_bytes());
            row[8..12].copy_from_slice(&b.to_be_bytes());
            row[12..14].copy_from_slice(&flags.to_be_bytes());
            row[14..16].copy_from_slice(&cidx.to_be_bytes());
            out.extend_from_slice(&row);
        };
        push_node(&mut fst, 0x01, 0, 0, 6, 0, 0);
        push_node(&mut fst, 0x81, s_content, 0, 6, 0, 0); // DIR | NOT_IN_PACKAGE!
        push_node(&mut fst, 0x81, s_common, 1, 6, 0, 0); // DIR | NOT_IN_PACKAGE!
        push_node(&mut fst, 0x80, s_base_only, 0, 123, 0, 5); // FILE | NOT_IN_PACKAGE -> skip!
        push_node(
            &mut fst,
            0x00,
            s_raw,
            unhashed_raw_off,
            unhashed_payload.len() as u32,
            0x0004, // raw byte offset flag!
            5,      // sparse TMD index 5!
        );
        push_node(
            &mut fst,
            0x00,
            s_stream,
            hashed_file_off_units,
            hashed_payload.len() as u32,
            0x0000,
            9, // sparse TMD index 9!
        );
        fst.extend_from_slice(&strings);
        while fst.len() % 16 != 0 {
            fst.push(0);
        }
        // Encrypt FST with non-zero IV derived from contents[0].index == 2!
        let mut fst_iv = [0u8; 16];
        fst_iv[..2].copy_from_slice(&2u16.to_be_bytes());
        aes_encrypt_in_place(&title_key, &fst_iv, &mut fst);

        // Build TMD with 3 contents
        let mut tmd = vec![0u8; 0xB04 + 3 * 48];
        tmd[0x1DE..0x1E0].copy_from_slice(&3u16.to_be_bytes());
        let write_tmd_row = |tmd: &mut [u8], slot: usize, id: u32, idx: u16, flags: u16| {
            let off = 0xB04 + slot * 48;
            tmd[off..off + 4].copy_from_slice(&id.to_be_bytes());
            tmd[off + 4..off + 6].copy_from_slice(&idx.to_be_bytes());
            tmd[off + 6..off + 8].copy_from_slice(&flags.to_be_bytes());
        };
        write_tmd_row(&mut tmd, 0, 0x0000_0010, 2, 0x0001);
        write_tmd_row(&mut tmd, 1, 0x0000_0020, 5, 0x0001);
        write_tmd_row(&mut tmd, 2, 0x0000_0030, 9, 0x0003); // hashed!

        // Lay out as nested single-child wrapper dir with Linux uppercase + extensionless NUS names!
        let outer = tmp.path().join("OuterWrapper");
        let inner = outer.join("Minecraft_Update_v688");
        fs::create_dir_all(&inner)?;
        fs::write(outer.join(".DS_Store"), b"junk")?;
        fs::write(inner.join("TITLE.TMD"), &tmd)?;
        fs::write(inner.join("00000010.APP"), &fst)?;
        fs::write(inner.join("00000020.App"), &c1_enc)?;
        fs::write(inner.join("00000030"), &c2_enc)?; // extensionless NUS format!

        assert_eq!(detect_input_kind(&outer), InputKind::EncryptedWup);

        // Case A: Missing title.tik -> clear missing title.tik error (NOT NEEDS_WIIU_COMMON_KEY)
        let err_no_tik = open_virtual_source(&outer, &OpenOptions::default())
            .err()
            .expect("missing tik must fail");
        assert!(err_no_tik.to_string().contains("title.tik"));
        assert!(!err_no_tik.to_string().contains("NEEDS_WIIU_COMMON_KEY"));

        // Write TITLE.TIK (uppercase)
        fs::write(inner.join("TITLE.TIK"), &tik)?;

        // Case B: No key provided -> NEEDS_WIIU_COMMON_KEY
        let err_no_key = open_virtual_source(&outer, &OpenOptions::default())
            .err()
            .expect("no key must prompt NEEDS_WIIU_COMMON_KEY");
        assert!(err_no_key.to_string().contains("NEEDS_WIIU_COMMON_KEY"));

        // Case C: Wrong key provided -> distinct wrong-key error (NOT NEEDS_WIIU_COMMON_KEY)
        let err_wrong = open_virtual_source(
            &outer,
            &OpenOptions {
                wiiu_common_key: Some(wrong_key),
                ..Default::default()
            },
        )
        .err()
        .expect("wrong key must fail");
        assert!(err_wrong.to_string().to_ascii_lowercase().contains("wrong"));
        assert!(!err_wrong.to_string().contains("NEEDS_WIIU_COMMON_KEY"));

        // Case D: Right key -> opens nested WUP cleanly and decrypts both files!
        let right_opts = OpenOptions {
            wiiu_common_key: Some(common_key),
            ..Default::default()
        };
        let wup = open_virtual_source(&outer, &right_opts)?;
        assert_eq!(wup.kind(), InputKind::EncryptedWup);
        assert!(!wup.exists("content/Common/base_only.bin"));
        assert_eq!(wup.read_file("content/Common/raw.bin")?, unhashed_payload);
        assert_eq!(wup.read_range("content/Common/raw.bin", 7, 6)?, b"UPDATE");
        assert_eq!(
            wup.find_path_ci("CONTENT/COMMON/RAW.BIN").as_deref(),
            Some("content/Common/raw.bin")
        );

        // Verify streaming reader on BOTH unhashed and multi-block hashed content with small 4 KiB reads!
        let mut unhashed_stream = Vec::new();
        {
            let mut r = wup.open_reader("content/Common/raw.bin")?;
            let mut small = [0u8; 7];
            loop {
                let n = r.read(&mut small)?;
                if n == 0 {
                    break;
                }
                unhashed_stream.extend_from_slice(&small[..n]);
            }
        }
        assert_eq!(unhashed_stream, unhashed_payload);

        let mut hashed_stream = Vec::new();
        {
            let mut r = wup.open_reader("content/Common/stream.bin")?;
            let mut small = [0u8; 4096];
            loop {
                let n = r.read(&mut small)?;
                if n == 0 {
                    break;
                }
                hashed_stream.extend_from_slice(&small[..n]);
            }
        }
        assert_eq!(hashed_stream, hashed_payload);
        assert_eq!(wup.read_file("content/Common/stream.bin")?, hashed_payload);

        // Case E: Zipped WUP (both Stored AND Deflated inside a single-root wrapper directory!)
        for (fname, method) in [
            ("wup_stored.zip", zip::CompressionMethod::Stored),
            ("wup_deflated.zip", zip::CompressionMethod::Deflated),
        ] {
            let zpath = tmp.path().join(fname);
            {
                let mut zw = zip::ZipWriter::new(File::create(&zpath)?);
                let zopts = zip::write::SimpleFileOptions::default().compression_method(method);
                zw.start_file("WrappedWup/TITLE.TMD", zopts)?;
                zw.write_all(&tmd)?;
                zw.start_file("WrappedWup/TITLE.TIK", zopts)?;
                zw.write_all(&tik)?;
                zw.start_file("WrappedWup/00000010.APP", zopts)?;
                zw.write_all(&fst)?;
                zw.start_file("WrappedWup/00000020.app", zopts)?;
                zw.write_all(&c1_enc)?;
                zw.start_file("WrappedWup/00000030", zopts)?;
                zw.write_all(&c2_enc)?;
                zw.finish()?;
            }
            // Without key -> NEEDS_WIIU_COMMON_KEY
            assert!(open_virtual_source(&zpath, &OpenOptions::default())
                .err()
                .unwrap()
                .to_string()
                .contains("NEEDS_WIIU_COMMON_KEY"));
            // With key -> transparent EncryptedWupSource!
            let zwup = open_virtual_source(&zpath, &right_opts)?;
            assert_eq!(zwup.kind(), InputKind::EncryptedWup);
            assert_eq!(zwup.read_file("content/Common/raw.bin")?, unhashed_payload);
            assert_eq!(zwup.read_file("content/Common/stream.bin")?, hashed_payload);
            let mut sr = Vec::new();
            zwup.open_reader("content/Common/stream.bin")?
                .read_to_end(&mut sr)?;
            assert_eq!(sr, hashed_payload);
        }

        Ok(())
    }

    #[test]
    fn zip_source_crc32_verification_and_streaming_codecs() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let zp = tmp.path().join("codecs.zip");
        let payload = b"Parhelio streaming ZIP verification payload 0123456789!".repeat(200);
        {
            let mut zw = zip::ZipWriter::new(File::create(&zp)?);
            for (name, method) in [
                ("dir/Stored.bin", zip::CompressionMethod::Stored),
                ("dir/Deflated.bin", zip::CompressionMethod::Deflated),
                ("dir/Zstd.bin", zip::CompressionMethod::Zstd),
            ] {
                let opts = zip::write::SimpleFileOptions::default().compression_method(method);
                zw.start_file(name, opts)?;
                zw.write_all(&payload)?;
            }
            zw.finish()?;
        }

        let zs = open_virtual_source(&zp, &OpenOptions::default())?;
        assert_eq!(zs.find_path_ci("DIR/STORED.BIN").as_deref(), Some("dir/Stored.bin"));
        for name in ["dir/Stored.bin", "dir/Deflated.bin", "dir/Zstd.bin"] {
            assert_eq!(zs.read_file(name)?, payload);
            assert_eq!(zs.read_range(name, 9, 9)?, b"streaming");
            let mut streamed = Vec::new();
            zs.open_reader(name)?.read_to_end(&mut streamed)?;
            assert_eq!(streamed, payload);
        }

        // Corrupt 1 byte inside Stored entry payload -> CRC-32 verification MUST catch it!
        let mut raw_zip = fs::read(&zp)?;
        let needle = b"Parhelio streaming ZIP verification";
        let pos = raw_zip
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("stored payload should appear verbatim");
        raw_zip[pos] ^= 0xFF;
        let corrupt_zp = tmp.path().join("corrupt_stored.zip");
        fs::write(&corrupt_zp, &raw_zip)?;

        let czs = open_virtual_source(&corrupt_zp, &OpenOptions::default())?;
        let err = czs
            .read_file("dir/Stored.bin")
            .expect_err("corrupt Stored CRC-32 must fail");
        assert!(err.to_string().contains("CRC-32"));

        let mut sink = Vec::new();
        assert!(czs
            .open_reader("dir/Stored.bin")?
            .read_to_end(&mut sink)
            .is_err());

        // Decompression bomb guard: tamper declared uncompressed_size below actual Deflated output
        let bomb_zp = tmp.path().join("bomb_deflated.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&bomb_zp)?);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("bomb.bin", opts)?;
            zw.write_all(&vec![0u8; 10_000])?;
            zw.finish()?;
        }
        let mut bomb_bytes = fs::read(&bomb_zp)?;
        let orig_sz = 10_000u32.to_le_bytes();
        let fake_sz = 16u32.to_le_bytes();
        // Patch uncompressed_size in Local File Header (offset 22) and Central Directory (PK\x01\x02 + 24)
        assert_eq!(&bomb_bytes[22..26], &orig_sz);
        bomb_bytes[22..26].copy_from_slice(&fake_sz);
        let cd_pos = bomb_bytes
            .windows(4)
            .position(|w| w == b"PK\x01\x02")
            .expect("central directory signature");
        assert_eq!(&bomb_bytes[cd_pos + 24..cd_pos + 28], &orig_sz);
        bomb_bytes[cd_pos + 24..cd_pos + 28].copy_from_slice(&fake_sz);
        fs::write(&bomb_zp, &bomb_bytes)?;

        let bzs = open_virtual_source(&bomb_zp, &OpenOptions::default())?;
        let bomb_err = bzs
            .read_file("bomb.bin")
            .expect_err("ZIP decompression bomb must be rejected");
        assert!(bomb_err.to_string().contains("exceeded declared uncompressed size"));

        Ok(())
    }

    #[test]
    fn seven_zip_source_read_filter_encrypted_and_zip_slip() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // 1. Valid .7z with multiple files + OS junk
        let sz_path = tmp.path().join("sample.7z");
        let raw_7z = build_minimal_7z(
            &[
                ("content/Hello.txt", b"Hello SevenZip!"),
                ("content/Sub/Data.bin", b"0123456789ABCDEF"),
                ("__MACOSX/content/._Hello.txt", b"junk"),
                ("content/.DS_Store", b"junk"),
                ("content/desktop.ini", b"junk"),
            ],
            false,
        );
        fs::write(&sz_path, &raw_7z)?;

        assert_eq!(detect_input_kind(&sz_path), InputKind::SevenZip);
        let src = open_virtual_source(&sz_path, &OpenOptions::default())?;
        assert_eq!(src.kind(), InputKind::SevenZip);
        assert_eq!(src.list_entries()?.len(), 2);
        assert_eq!(
            src.find_path_ci("CONTENT/HELLO.TXT").as_deref(),
            Some("content/Hello.txt")
        );
        assert_eq!(src.read_file("content/Hello.txt")?, b"Hello SevenZip!");
        assert_eq!(src.read_range("content/Sub/Data.bin", 4, 6)?, b"456789");
        let mut streamed = Vec::new();
        src.open_reader("content/Sub/Data.bin")?
            .read_to_end(&mut streamed)?;
        assert_eq!(streamed, b"0123456789ABCDEF");

        // 2. Encrypted .7z -> clear error
        let enc_path = tmp.path().join("encrypted.7z");
        fs::write(&enc_path, build_minimal_7z(&[("secret.txt", b"xxxx")], true))?;
        let enc_err = open_virtual_source(&enc_path, &OpenOptions::default())
            .err()
            .expect("encrypted 7z must fail");
        assert!(enc_err.to_string().to_ascii_lowercase().contains("encrypted"));

        // 3. Zip-Slip in .7z -> rejected
        let slip_path = tmp.path().join("slip.7z");
        fs::write(
            &slip_path,
            build_minimal_7z(&[("./C:/Windows/evil.txt", b"nope")], false),
        )?;
        assert!(open_virtual_source(&slip_path, &OpenOptions::default()).is_err());

        Ok(())
    }

    #[test]
    fn directory_source_junk_filter_symlinks_and_ci_lookup() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("dir_test");
        fs::create_dir_all(root.join("Content"))?;
        fs::create_dir_all(root.join("__MACOSX/Content"))?;
        fs::write(root.join("Content/RealFile.txt"), b"REAL_DATA")?;
        fs::write(root.join("Content/.DS_Store"), b"junk")?;
        fs::write(root.join("Content/Thumbs.db"), b"junk")?;
        fs::write(root.join("Content/Desktop.INI"), b"junk")?;
        fs::write(root.join("Content/._RealFile.txt"), b"junk")?;
        fs::write(root.join("__MACOSX/Content/RealFile.txt"), b"junk")?;

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&root, root.join("loop_to_root"))?;
            std::os::unix::fs::symlink(
                root.join("Content/RealFile.txt"),
                root.join("Content/LinkFile.txt"),
            )?;
        }

        let ds = open_virtual_source(&root, &OpenOptions::default())?;
        assert_eq!(ds.kind(), InputKind::Directory);
        assert_eq!(
            ds.find_path_ci("content/realfile.txt").as_deref(),
            Some("Content/RealFile.txt")
        );
        assert!(!ds.exists("Content/.DS_Store"));
        assert!(!ds.exists("Content/Desktop.INI"));
        assert!(!ds.exists("__MACOSX/Content/RealFile.txt"));
        #[cfg(unix)]
        {
            assert_eq!(ds.list_entries()?.len(), 2);
            assert_eq!(ds.read_file("Content/LinkFile.txt")?, b"REAL_DATA");
        }
        #[cfg(not(unix))]
        {
            assert_eq!(ds.list_entries()?.len(), 1);
        }

        Ok(())
    }

    #[test]
    fn parse_user_keys_edge_cases_and_debug_redaction() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // 1. Empty / whitespace keys_path must NOT fail
        let empty = parse_user_keys(&OpenOptions {
            keys_path: Some(PathBuf::from("   ")),
            ..Default::default()
        })?;
        assert!(empty.wiiu_common_key.is_none());

        // 2. Quoted keys_path + bare 1-line `key = <32 hex with spaces>`
        let spaced = tmp.path().join("spaced_keys.txt");
        fs::write(&spaced, "key = 01020304 05060708 090a0b0c 0d0e0f10\n")?;
        let quoted_path = PathBuf::from(format!("  \"{}\"  ", spaced.display()));
        let parsed = parse_user_keys(&OpenOptions {
            keys_path: Some(quoted_path),
            ..Default::default()
        })?;
        assert_eq!(
            parsed.wiiu_common_key,
            Some([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16])
        );

        // 3. `# common` shorthand comment
        let short_c = tmp.path().join("short_common.txt");
        fs::write(
            &short_c,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa # other\n1234567890abcdef1234567890abcdef # common\n",
        )?;
        let parsed_sc = parse_user_keys(&OpenOptions {
            keys_path: Some(short_c),
            ..Default::default()
        })?;
        assert_eq!(
            parsed_sc.wiiu_common_key,
            Some([
                0x12, 0x34, 0x56, 0x78, 0x90, 0xAB, 0xCD, 0xEF, 0x12, 0x34, 0x56, 0x78, 0x90, 0xAB,
                0xCD, 0xEF
            ])
        );

        // 4. Reject sentinel all-0x00 / all-0xFF otp.bin and wrong-size binary files
        let zero_otp = tmp.path().join("zero_otp.bin");
        fs::write(&zero_otp, vec![0u8; 1024])?;
        assert!(parse_user_keys(&OpenOptions {
            keys_path: Some(zero_otp),
            ..Default::default()
        })
        .is_err());

        let bad_bin = tmp.path().join("bad_size.bin");
        fs::write(&bad_bin, vec![0xFFu8; 512])?;
        assert!(parse_user_keys(&OpenOptions {
            keys_path: Some(bad_bin),
            ..Default::default()
        })
        .is_err());

        // 5. Reject > 1 MiB keys file
        let huge_txt = tmp.path().join("huge.txt");
        fs::write(&huge_txt, vec![b'A'; (MAX_KEYS_FILE_BYTES + 16) as usize])?;
        assert!(parse_user_keys(&OpenOptions {
            keys_path: Some(huge_txt),
            ..Default::default()
        })
        .is_err());

        // 6. Debug formatting must redact raw key bytes
        let opts = OpenOptions {
            wiiu_common_key: Some([0xDE; 16]),
            disc_key: Some([0xAD; 16]),
            keys_path: None,
        };
        let opts_dbg = format!("{opts:?}");
        assert!(opts_dbg.contains("[REDACTED]"));
        assert!(!opts_dbg.contains("222")); // 0xDE
        let keys_dbg = format!("{parsed:?}");
        assert!(keys_dbg.contains("[REDACTED]"));
        assert!(!keys_dbg.contains("16]"));

        Ok(())
    }

    #[test]
    fn godot_pck_authenticode_removal_encrypted_and_wud_wux_unsupported() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // 1. Authenticode-signed PE32+ .exe with appended Godot PCK v4 + 4 zero padding bytes + cert table!
        let signed_exe = tmp.path().join("signed_godot.exe");
        {
            let mut pe = vec![0u8; 0x200];
            pe[0..2].copy_from_slice(b"MZ");
            pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes()); // pe_off = 0x80
            pe[0x80..0x84].copy_from_slice(b"PE\0\0");
            pe[0x86..0x88].copy_from_slice(&0u16.to_le_bytes()); // 0 sections
            pe[0x94..0x96].copy_from_slice(&0xF0u16.to_le_bytes()); // opt_sz = 240 (PE32+)
            let opt = 0x98; // pe_off + 24
            pe[opt..opt + 2].copy_from_slice(&0x020Bu16.to_le_bytes()); // PE32+
            pe[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes()); // NumberOfRvaAndSizes

            // Build PCK v3 with 2 entries: 1 live file + 1 PACK_FILE_REMOVAL entry!
            let payload = b"SIGNED_EXE_GODOT_PAYLOAD";
            let file_base = 128u64;
            let mut pck = Vec::new();
            pck.extend_from_slice(b"GDPC");
            pck.extend_from_slice(&3u32.to_le_bytes()); // format_ver = 3
            pck.extend_from_slice(&4u32.to_le_bytes());
            pck.extend_from_slice(&3u32.to_le_bytes());
            pck.extend_from_slice(&0u32.to_le_bytes());
            pck.extend_from_slice(&PACK_REL_FILEBASE.to_le_bytes());
            pck.extend_from_slice(&file_base.to_le_bytes());
            let dir_off_pos = pck.len();
            pck.extend_from_slice(&0u64.to_le_bytes());
            pck.resize(file_base as usize, 0);
            pck.extend_from_slice(payload);
            let dir_offset = pck.len() as u64;
            pck[dir_off_pos..dir_off_pos + 8].copy_from_slice(&dir_offset.to_le_bytes());

            pck.extend_from_slice(&3u32.to_le_bytes()); // 3 entries: keep.cfg, gone.cfg, gone.cfg (REMOVAL)
            let add_pck_entry = |out: &mut Vec<u8>, path: &[u8], off: u64, sz: u64, flags: u32| {
                out.extend_from_slice(&(path.len() as u32).to_le_bytes());
                out.extend_from_slice(path);
                out.extend_from_slice(&off.to_le_bytes());
                out.extend_from_slice(&sz.to_le_bytes());
                out.extend_from_slice(&[0u8; 16]);
                out.extend_from_slice(&flags.to_le_bytes());
            };
            add_pck_entry(&mut pck, b"res://keep.cfg\0", 0, payload.len() as u64, 0);
            add_pck_entry(&mut pck, b"res://gone.cfg\0", 0, payload.len() as u64, 0);
            add_pck_entry(&mut pck, b"res://gone.cfg\0", 0, 0, PACK_FILE_REMOVAL);

            let pck_size = pck.len() as u64;
            pe.extend_from_slice(&pck);
            pe.extend_from_slice(&pck_size.to_le_bytes());
            pe.extend_from_slice(b"GDPC");
            // Pad 4 zero bytes to 8-byte Authenticode boundary
            pe.extend_from_slice(&[0u8; 4]);
            let cert_off = pe.len() as u32;
            let fake_cert = vec![0x30u8; 128];
            let cert_sz = fake_cert.len() as u32;
            pe.extend_from_slice(&fake_cert);

            // Populate IMAGE_DIRECTORY_ENTRY_SECURITY (index 4 at opt + 112 + 32)
            let sec_dir = opt + 112 + 4 * 8;
            pe[sec_dir..sec_dir + 4].copy_from_slice(&cert_off.to_le_bytes());
            pe[sec_dir + 4..sec_dir + 8].copy_from_slice(&cert_sz.to_le_bytes());
            fs::write(&signed_exe, &pe)?;
        }

        let ps = open_virtual_source(&signed_exe, &OpenOptions::default())?;
        assert_eq!(ps.kind(), InputKind::GodotPck);
        assert_eq!(ps.list_entries()?.len(), 1);
        assert!(ps.exists("keep.cfg"));
        assert!(!ps.exists("gone.cfg"));
        assert_eq!(ps.read_file("keep.cfg")?, b"SIGNED_EXE_GODOT_PAYLOAD");
        assert_eq!(ps.find_path_ci("KEEP.CFG").as_deref(), Some("keep.cfg"));

        // 2. Encrypted PCK entry & unsupported format_ver MUST surface errors (NOT fall back to SingleFileSource!)
        let enc_pck = tmp.path().join("encrypted.pck");
        {
            let mut pck = Vec::new();
            pck.extend_from_slice(b"GDPC");
            pck.extend_from_slice(&2u32.to_le_bytes());
            pck.extend_from_slice(&[0u8; 12]); // godot version
            pck.extend_from_slice(&0u32.to_le_bytes()); // flags
            pck.extend_from_slice(&256u64.to_le_bytes()); // file_base
            pck.resize(96, 0);
            pck.extend_from_slice(&1u32.to_le_bytes());
            let pb = b"res://secret.bin\0";
            pck.extend_from_slice(&(pb.len() as u32).to_le_bytes());
            pck.extend_from_slice(pb);
            pck.extend_from_slice(&0u64.to_le_bytes());
            pck.extend_from_slice(&4u64.to_le_bytes());
            pck.extend_from_slice(&[0u8; 16]);
            pck.extend_from_slice(&PACK_FILE_ENCRYPTED.to_le_bytes());
            pck.resize(300, 0);
            fs::write(&enc_pck, &pck)?;
        }
        let enc_err = open_virtual_source(&enc_pck, &OpenOptions::default())
            .err()
            .expect("encrypted PCK must return error, not fall back");
        assert!(enc_err.to_string().to_ascii_lowercase().contains("encrypted"));

        let bad_ver_pck = tmp.path().join("bad_ver.pck");
        {
            let mut pck = vec![0u8; 64];
            pck[0..4].copy_from_slice(b"GDPC");
            pck[4..8].copy_from_slice(&99u32.to_le_bytes());
            fs::write(&bad_ver_pck, &pck)?;
        }
        assert!(open_virtual_source(&bad_ver_pck, &OpenOptions::default()).is_err());

        // 3. .wud / .wux return clear Unsupported error (NO NEEDS_DISC_KEY loop!)
        let wux_path = tmp.path().join("disc.wux");
        fs::write(&wux_path, b"WUX0\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00")?;
        let wux_err = open_virtual_source(&wux_path, &OpenOptions::default())
            .err()
            .expect("wux should fail with clear unsupported message");
        let wux_msg = wux_err.to_string();
        assert!(!wux_msg.contains("NEEDS_DISC_KEY"));
        assert!(wux_msg.contains("Unsupported"));
        assert!(wux_msg.contains(".wua"));

        Ok(())
    }

    #[test]
    fn discover_wiiu_key_candidates_prioritizes_valid_otp_and_rejects_sentinels() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let target_dir = tmp.path().join("sd");
        let wiiu_dir = target_dir.join("wiiu");
        let cemu_dir = tmp.path().join("cemu");
        fs::create_dir_all(&wiiu_dir)?;
        fs::create_dir_all(&cemu_dir)?;

        // Sentinel all-zero and all-0xFF otp.bin must be ignored
        fs::write(target_dir.join("otp.bin"), vec![0u8; 1024])?;
        fs::write(wiiu_dir.join("otp.bin"), vec![0xFFu8; 1024])?;
        // Non-key keys.txt must be ignored
        fs::write(cemu_dir.join("keys.txt"), "# empty comments only\n")?;
        assert!(discover_wiiu_key_candidates_in_dirs(
            &[target_dir.clone(), wiiu_dir.clone()],
            &[cemu_dir.clone()],
        )
        .is_empty());

        // Valid keys.txt in cemu_dir is discovered
        fs::write(
            cemu_dir.join("keys.txt"),
            "112233445566778899AABBCCDDEEFF00 # Wii U Common Key\n",
        )?;
        let found_txt = discover_wiiu_key_candidates_in_dirs(
            &[target_dir.clone(), wiiu_dir.clone()],
            &[cemu_dir.clone()],
        );
        assert_eq!(found_txt, vec![cemu_dir.join("keys.txt")]);

        // Valid otp.bin in <target>/wiiu/otp.bin takes priority over keys.txt
        let mut valid_otp = vec![0u8; 1024];
        valid_otp[0xE0..0xF0].copy_from_slice(&[0x42u8; 16]);
        fs::write(wiiu_dir.join("otp.bin"), &valid_otp)?;
        let found_wiiu = discover_wiiu_key_candidates_in_dirs(
            &[target_dir.clone(), wiiu_dir.clone()],
            &[cemu_dir.clone()],
        );
        assert_eq!(found_wiiu[0], wiiu_dir.join("otp.bin"));

        // Valid otp.bin in <target>/otp.bin takes priority over <target>/wiiu/otp.bin
        fs::write(target_dir.join("otp.bin"), &valid_otp)?;
        let found_root = discover_wiiu_key_candidates_in_dirs(
            &[target_dir.clone(), wiiu_dir.clone()],
            &[cemu_dir.clone()],
        );
        assert_eq!(found_root[0], target_dir.join("otp.bin"));
        Ok(())
    }
}
