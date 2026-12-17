//! Universal Input Abstraction (`VirtualSource`) — supports ANY legal copy format users drag/select:
//! - Directory (Loadiine `code/content/meta`, Steam/GOG/itch.io folder, macOS `.app` bundle)
//! - Encrypted WUP directory (`title.tmd` + `*.app`, homebrew `0x1337...` OR retail with user `keys.txt`/`otp.bin`)
//! - `.zip` archive (Zip-Slip sanitized, streaming)
//! - `.wua` (Cemu ZArchive — pure-Rust reader with `ruzstd`)
//! - `.wuhb` (Aroma RomFS v1 reader)
//! - `.pck` / `.exe` / ELF with embedded Godot PCK v1-v4 (`GDPC`)
//! - GOG Inno Setup 5.x `.exe` (detected as `InputKind::InnoSetupExe` with O(1) `read_range` + `host_path`)
//! - `.wud` / `.wux` Wii U disc image detection (with clear user key prompt — zero proprietary keys embedded)
//! - Standalone `.rpx` or arbitrary single file

use crate::byoa::wuhb::WuhbReader;
use crate::byoa::wup_pack::HOMEBREW_CONTENT_KEY;
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use anyhow::{anyhow, bail, ensure, Context, Result};
use ruzstd::StreamingDecoder;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use zip::ZipArchive;

type AesCbcDec = cbc::Decryptor<aes::Aes128>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Directory,
    Zip,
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

#[derive(Debug, Clone, Default)]
pub struct OpenOptions {
    pub wiiu_common_key: Option<[u8; 16]>,
    pub disc_key: Option<[u8; 16]>,
    pub keys_path: Option<PathBuf>,
}

/// Parsed user-supplied keys (NEVER hardcoded in Parhelio!).
#[derive(Debug, Clone, Default)]
pub struct UserKeys {
    pub wiiu_common_key: Option<[u8; 16]>,
    pub disc_keys: Vec<[u8; 16]>,
}

/// Parse user-supplied keys from `OpenOptions` (hex key, `keys.txt`, or 1024-byte `otp.bin`).
pub fn parse_user_keys(opts: &OpenOptions) -> Result<UserKeys> {
    let mut out = UserKeys {
        wiiu_common_key: opts.wiiu_common_key,
        disc_keys: opts.disc_key.into_iter().collect(),
    };

    if let Some(ref kp) = opts.keys_path {
        ensure!(kp.is_file(), "Keys file not found: {}", kp.display());
        let bytes = fs::read(kp)
            .with_context(|| format!("Failed to read keys file {}", kp.display()))?;
        let looks_binary_otp = bytes.len() == 1024
            && (kp
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
                || std::str::from_utf8(&bytes).is_err());
        if looks_binary_otp {
            // Wii U console otp.bin: Wii U Common Key resides at offset 0xE0..0xF0
            let mut key = [0u8; 16];
            key.copy_from_slice(&bytes[0xE0..0xF0]);
            if key != [0u8; 16] && out.wiiu_common_key.is_none() {
                out.wiiu_common_key = Some(key);
            }
        } else if let Ok(text) = std::str::from_utf8(&bytes) {
            for raw_line in text.lines() {
                let trimmed = raw_line.trim_start_matches('\u{FEFF}').trim();
                if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
                    continue;
                }
                let (hex_part, comment_part) = if let Some((l, r)) = trimmed.split_once('#') {
                    (l, r)
                } else if let Some((l, r)) = trimmed.split_once("//") {
                    (l, r)
                } else {
                    (trimmed, "")
                };
                let candidate = hex_part
                    .trim()
                    .trim_start_matches("0x")
                    .trim_start_matches("0X");
                if candidate.len() == 32 && candidate.bytes().all(|b| b.is_ascii_hexdigit()) {
                    if let Ok(raw) = hex::decode(candidate) {
                        let mut key = [0u8; 16];
                        key.copy_from_slice(&raw);
                        let c_low = comment_part.to_ascii_lowercase();
                        if (c_low.contains("common key")
                            || c_low.contains("common_key")
                            || c_low.contains("commonkey"))
                            && out.wiiu_common_key.is_none()
                        {
                            out.wiiu_common_key = Some(key);
                        } else {
                            out.disc_keys.push(key);
                        }
                    }
                }
            }
        }
    }

    Ok(out)
}

/// Normalize a virtual relative path (`/` separators, no leading `/`, no `..`, no drive letters).
pub fn normalize_rel_path(raw: &str) -> Result<String> {
    if raw.contains('\0') {
        bail!("Path contains null byte");
    }
    let normalized = raw.replace('\\', "/");
    let check_drive = normalized.trim_start_matches('/');
    let bytes = check_drive.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        bail!("Drive letter path rejected: {raw}");
    }
    let mut parts = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            bail!("Unsafe path traversal segment in '{raw}'");
        }
        parts.push(seg);
    }
    Ok(parts.join("/"))
}

/// Zip-Slip sanitizer + macOS/Windows junk filter (pure Rust, zero Tauri dependency).
pub fn sanitize_zip_rel_path(raw_name: &str) -> Result<Option<String>> {
    if raw_name.contains('\0') {
        bail!("ZIP entry contains null byte");
    }
    let normalized = raw_name.replace('\\', "/");
    if normalized.starts_with('/') {
        bail!("Zip-Slip absolute path rejected: {raw_name}");
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        bail!("Zip-Slip drive letter path rejected: {raw_name}");
    }
    let mut segments: Vec<&str> = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            bail!("Zip-Slip directory traversal rejected: {raw_name}");
        }
        segments.push(seg);
    }
    if segments.is_empty() {
        return Ok(None);
    }
    if segments.iter().any(|s| s.eq_ignore_ascii_case("__MACOSX")) {
        return Ok(None);
    }
    if let Some(&last) = segments.last() {
        if last.eq_ignore_ascii_case(".DS_Store")
            || last.eq_ignore_ascii_case("Thumbs.db")
            || last.starts_with("._")
        {
            return Ok(None);
        }
    }
    Ok(Some(segments.join("/")))
}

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

/// Quickly classify an input path by extension / magic bytes without full indexing.
pub fn detect_input_kind(path: &Path) -> InputKind {
    if path.is_dir() {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            return InputKind::MacAppBundle;
        }
        if path.join("title.tmd").is_file() {
            return InputKind::EncryptedWup;
        }
        return InputKind::Directory;
    }

    if !path.is_file() {
        return InputKind::Unknown;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut head = [0u8; 16];
    let head_len = File::open(path)
        .and_then(|mut f| f.read(&mut head))
        .unwrap_or(0);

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
    if let Ok(mut f) = File::open(path) {
        if let Ok(len) = f.metadata().map(|m| m.len()) {
            if len >= 144 && f.seek(SeekFrom::End(-8)).is_ok() {
                let mut tail8 = [0u8; 8];
                if f.read_exact(&mut tail8).is_ok() {
                    let ver = u32::from_be_bytes(tail8[0..4].try_into().unwrap());
                    let magic = u32::from_be_bytes(tail8[4..8].try_into().unwrap());
                    if ver == 0x61bf_3a01 && magic == 0x169f_52d6 {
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

fn looks_like_mz(path: &Path) -> bool {
    let mut head = [0u8; 2];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && &head == b"MZ"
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

    let mut probe = [0u8; 4];

    // 1. Standard Godot appended trailer: [PCK][u64 LE pck_size]["GDPC"]
    if file_len >= 44 && f.seek(SeekFrom::End(-12)).is_ok() {
        let mut trailer = [0u8; 12];
        if f.read_exact(&mut trailer).is_ok() && &trailer[8..12] == b"GDPC" {
            let pck_size = u64::from_le_bytes(trailer[0..8].try_into().ok()?);
            if let Some(pck_start) = pck_size.checked_add(12).and_then(|t| file_len.checked_sub(t)) {
                if f.seek(SeekFrom::Start(pck_start)).is_ok()
                    && f.read_exact(&mut probe).is_ok()
                    && &probe == b"GDPC"
                {
                    return Some(pck_start);
                }
            }
        }
    }

    // 2. Windows PE section named "pck" or ".pck"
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
                    let sec_table = pe_off + 24 + opt_sz;
                    for i in 0..num_sections.min(96) {
                        let s_off = sec_table + (i as u64) * 40;
                        if s_off + 40 > file_len || f.seek(SeekFrom::Start(s_off)).is_err() {
                            break;
                        }
                        let mut sh = [0u8; 40];
                        if f.read_exact(&mut sh).is_err() {
                            break;
                        }
                        let name = &sh[0..8];
                        let trimmed = name
                            .split(|&b| b == 0)
                            .next()
                            .unwrap_or(&[]);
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
                                let name_off = u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize;
                                if let Some(tail) = shstr.get(name_off..) {
                                    let end = tail.iter().position(|&c| c == 0).unwrap_or(tail.len());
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
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let scan_len = f.metadata().map(|m| m.len().min(2 * 1024 * 1024)).unwrap_or(0) as usize;
    let mut buf = vec![0u8; scan_len];
    if f.read_exact(&mut buf).is_err() {
        return false;
    }
    buf.windows(6).any(|w| w == b"rDlPtS") || buf.windows(10).any(|w| w == b"Inno Setup")
}

/// Auto-detect and open ANY supported user input as a unified `VirtualSource`.
pub fn open_virtual_source(path: &Path, opts: &OpenOptions) -> Result<Arc<dyn VirtualSource>> {
    ensure!(path.exists(), "Input path does not exist: {}", path.display());
    let kind = detect_input_kind(path);
    let user_keys = parse_user_keys(opts)?;

    match kind {
        InputKind::Directory | InputKind::MacAppBundle => {
            Ok(Arc::new(DirectorySource::open(path, kind)?))
        }
        InputKind::EncryptedWup => {
            Ok(Arc::new(EncryptedWupSource::open(path, &user_keys)?))
        }
        InputKind::Zip => Ok(Arc::new(ZipSource::open(path)?)),
        InputKind::Wua => Ok(Arc::new(ZArchiveSource::open(path)?)),
        InputKind::Wuhb => Ok(Arc::new(WuhbSource::open(path)?)),
        InputKind::GodotPck => {
            match GodotPckSource::open(path) {
                Ok(pck) => Ok(Arc::new(pck)),
                Err(_) => {
                    let fallback_kind = if looks_like_mz(path) {
                        if looks_like_inno_setup(path) {
                            InputKind::InnoSetupExe
                        } else {
                            InputKind::WindowsExe
                        }
                    } else {
                        InputKind::SingleFile
                    };
                    Ok(Arc::new(SingleFileSource::open(path, fallback_kind)?))
                }
            }
        }
        InputKind::Wud | InputKind::Wux => {
            bail!(
                "NEEDS_DISC_KEY: Detected Wii U disc image ({:?}). Direct WUD/WUX decryption requires your console/disc keys (`keys.txt`), or an unpacked game folder / `.wua` archive.",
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
}

impl DirectorySource {
    fn open(root: &Path, kind: InputKind) -> Result<Self> {
        let mut entries = Vec::new();
        let mut index = HashMap::new();
        Self::walk(root, root, &mut entries, &mut index)?;
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        index.clear();
        for (i, e) in entries.iter().enumerate() {
            index.insert(e.path.clone(), i);
        }
        Ok(Self {
            root: root.to_path_buf(),
            kind,
            entries,
            index,
        })
    }

    fn walk(
        base: &Path,
        dir: &Path,
        entries: &mut Vec<VirtualEntry>,
        index: &mut HashMap<String, usize>,
    ) -> Result<()> {
        let Ok(rd) = fs::read_dir(dir) else {
            return Ok(());
        };
        for item in rd.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if name == ".DS_Store" || name == "Thumbs.db" || name.starts_with("._") {
                continue;
            }
            let Ok(ft) = item.file_type() else { continue };
            if ft.is_dir() {
                Self::walk(base, &path, entries, index)?;
            } else if ft.is_file() {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let size = item.metadata().map(|m| m.len()).unwrap_or(0);
                let idx = entries.len();
                entries.push(VirtualEntry {
                    path: rel.clone(),
                    size,
                });
                index.insert(rel, idx);
            }
        }
        Ok(())
    }

    fn resolve(&self, rel_path: &str) -> Result<PathBuf> {
        let norm = normalize_rel_path(rel_path)?;
        ensure!(self.index.contains_key(&norm), "File not found: {norm}");
        Ok(self.root.join(&norm))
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
        Ok(fs::read(full)?)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let full = self.resolve(rel_path)?;
        Ok(Box::new(File::open(full)?))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let full = self.resolve(rel_path)?;
        let mut f = File::open(full)?;
        let file_len = f.metadata()?.len();
        if offset >= file_len {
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
}

// ============================================================================
// 2. ZipSource (Zip-Slip sanitized, streaming, thread-safe)
// ============================================================================

struct ZipSource {
    root: PathBuf,
    entries: Vec<VirtualEntry>,
    index: HashMap<String, (usize, usize)>, // norm_path -> (zip_entry_idx, entries_idx)
}

impl ZipSource {
    fn open(path: &Path) -> Result<Self> {
        let mut archive = ZipArchive::new(File::open(path)?)?;
        let mut entries: Vec<VirtualEntry> = Vec::new();
        let mut index: HashMap<String, (usize, usize)> = HashMap::new();
        for idx in 0..archive.len() {
            let entry = archive.by_index(idx)?;
            if entry.is_dir() {
                continue;
            }
            let Some(norm) = sanitize_zip_rel_path(entry.name())? else {
                continue;
            };
            if let Some(&(_, old_eidx)) = index.get(&norm) {
                entries[old_eidx].size = entry.size();
                index.insert(norm, (idx, old_eidx));
            } else {
                let eidx = entries.len();
                entries.push(VirtualEntry {
                    path: norm.clone(),
                    size: entry.size(),
                });
                index.insert(norm, (idx, eidx));
            }
        }
        Ok(Self {
            root: path.to_path_buf(),
            entries,
            index,
        })
    }
}

struct ZipEntryReader {
    archive_path: PathBuf,
    offset: u64,
    size: u64,
    inner: Option<Cursor<Vec<u8>>>,
}

impl ZipEntryReader {
    fn open(archive_path: PathBuf, zip_idx: usize, size: u64) -> Result<Self> {
        let f = File::open(&archive_path)?;
        let mut archive = ZipArchive::new(f)?;
        let mut entry = archive.by_index(zip_idx)?;
        if entry.compression() == zip::CompressionMethod::Stored {
            let data_start = entry.data_start();
            drop(entry);
            drop(archive);
            return Ok(Self {
                archive_path,
                offset: data_start,
                size,
                inner: None,
            });
        }
        let mut buf = Vec::with_capacity(size.min(64 * 1024 * 1024) as usize);
        entry.read_to_end(&mut buf)?;
        Ok(Self {
            archive_path,
            offset: 0,
            size: buf.len() as u64,
            inner: Some(Cursor::new(buf)),
        })
    }
}

struct StoredSliceReader {
    file: File,
    remaining: u64,
}

impl Read for StoredSliceReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 {
            return Ok(0);
        }
        let want = (buf.len() as u64).min(self.remaining) as usize;
        let n = self.file.read(&mut buf[..want])?;
        self.remaining -= n as u64;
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
        let norm = normalize_rel_path(rel_path)?;
        let &(_, eidx) = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZIP entry not found: {norm}"))?;
        Ok(self.entries[eidx].size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &(zidx, _) = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZIP entry not found: {norm}"))?;
        let mut archive = ZipArchive::new(File::open(&self.root)?)?;
        let mut entry = archive.by_index(zidx)?;
        let mut out = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut out)?;
        Ok(out)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        let &(zidx, eidx) = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZIP entry not found: {norm}"))?;
        let size = self.entries[eidx].size;
        let z = ZipEntryReader::open(self.root.clone(), zidx, size)?;
        if let Some(cur) = z.inner {
            Ok(Box::new(cur))
        } else {
            let mut f = File::open(&z.archive_path)?;
            f.seek(SeekFrom::Start(z.offset))?;
            Ok(Box::new(StoredSliceReader {
                file: f,
                remaining: z.size,
            }))
        }
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &(zidx, eidx) = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("ZIP entry not found: {norm}"))?;
        let size = self.entries[eidx].size;
        if offset >= size || len == 0 {
            return Ok(Vec::new());
        }
        let avail = (size - offset).min(len as u64) as usize;
        let mut archive = ZipArchive::new(File::open(&self.root)?)?;
        let mut entry = archive.by_index(zidx)?;
        if entry.compression() == zip::CompressionMethod::Stored {
            let data_start = entry.data_start();
            drop(entry);
            drop(archive);
            let mut f = File::open(&self.root)?;
            f.seek(SeekFrom::Start(data_start + offset))?;
            let mut out = vec![0u8; avail];
            f.read_exact(&mut out)?;
            return Ok(out);
        }
        std::io::copy(&mut (&mut entry).take(offset), &mut std::io::sink())?;
        let mut out = vec![0u8; avail];
        entry.read_exact(&mut out)?;
        Ok(out)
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
    compressed_data_offset: u64,
    compressed_data_size: u64,
    offset_records: Vec<ZOffsetRecord>,
    /// Small block cache (up to 64 blocks = 4 MiB) for fast sequential & random access
    cache: Mutex<HashMap<u64, Arc<[u8]>>>,
}

impl ZArchiveShared {
    fn load_block(&self, block_idx: u64) -> Result<Arc<[u8]>> {
        {
            let guard = self.cache.lock().unwrap();
            if let Some(hit) = guard.get(&block_idx) {
                return Ok(Arc::clone(hit));
            }
        }

        let rec_idx = (block_idx / ZARCHIVE_ENTRIES_PER_REC as u64) as usize;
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

        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(self.compressed_data_offset + rel_off))?;
        let mut raw = vec![0u8; comp_size];
        f.read_exact(&mut raw)?;

        let decompressed: Vec<u8> = if comp_size == ZARCHIVE_BLOCK_SIZE {
            raw
        } else {
            let mut dec = StreamingDecoder::new(Cursor::new(&raw))
                .map_err(|e| anyhow!("ZArchive zstd init error: {e:?}"))?;
            let mut out = Vec::with_capacity(ZARCHIVE_BLOCK_SIZE);
            dec.read_to_end(&mut out)
                .map_err(|e| anyhow!("ZArchive zstd decode error: {e}"))?;
            out
        };

        let arc: Arc<[u8]> = Arc::from(decompressed.into_boxed_slice());
        {
            let mut guard = self.cache.lock().unwrap();
            if guard.len() >= 64 {
                guard.clear();
            }
            guard.insert(block_idx, Arc::clone(&arc));
        }
        Ok(arc)
    }

    fn read_at(&self, file_offset: u64, file_size: u64, rel_offset: u64, out: &mut [u8]) -> Result<usize> {
        if rel_offset >= file_size || out.is_empty() {
            return Ok(0);
        }
        let to_read = (file_size - rel_offset).min(out.len() as u64) as usize;
        let mut raw_pos = file_offset + rel_offset;
        let mut done = 0usize;
        while done < to_read {
            let blk_idx = raw_pos / ZARCHIVE_BLOCK_SIZE as u64;
            let blk_off = (raw_pos % ZARCHIVE_BLOCK_SIZE as u64) as usize;
            let blk = self.load_block(blk_idx)?;
            let step = (to_read - done).min(blk.len().saturating_sub(blk_off));
            ensure!(step > 0, "ZArchive decompressed block shorter than expected");
            out[done..done + step].copy_from_slice(&blk[blk_off..blk_off + step]);
            raw_pos += step as u64;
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
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self
            .shared
            .read_at(self.file_offset, self.file_size, self.pos, buf)
            .map_err(std::io::Error::other)?;
        self.pos += n as u64;
        Ok(n)
    }
}

struct ZArchiveSource {
    shared: Arc<ZArchiveShared>,
    files: Vec<ZFileInfo>,
    index: HashMap<String, usize>,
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
        ensure!(start + len <= name_table.len(), "ZArchive name extends past table");
        Ok(String::from_utf8_lossy(&name_table[start..start + len]).into_owned())
    }

    fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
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
            ("offset_records", rec_off, rec_sz, 256 * 1024 * 1024),
            ("name_table", name_off, name_sz, 256 * 1024 * 1024),
            ("file_tree", tree_off, tree_sz, 256 * 1024 * 1024),
        ] {
            ensure!(
                sz <= max_sz && off.checked_add(sz).is_some_and(|e| e <= data_limit),
                "ZArchive {label} section out of bounds"
            );
        }

        // Read offset records (40 bytes each)
        let mut rec_raw = vec![0u8; rec_sz as usize];
        f.seek(SeekFrom::Start(rec_off))?;
        f.read_exact(&mut rec_raw)?;
        let mut offset_records = Vec::with_capacity(rec_raw.len() / 40);
        for chunk in rec_raw.as_chunks::<40>().0 {
            let base_offset = u64::from_be_bytes(chunk[0..8].try_into()?);
            let mut sizes = [0u16; ZARCHIVE_ENTRIES_PER_REC];
            for (slot, s_bytes) in sizes.iter_mut().zip(chunk[8..40].as_chunks::<2>().0) {
                *slot = u16::from_be_bytes(*s_bytes);
            }
            offset_records.push(ZOffsetRecord { base_offset, sizes });
        }

        // Read name table
        let mut name_table = vec![0u8; name_sz as usize];
        f.seek(SeekFrom::Start(name_off))?;
        f.read_exact(&mut name_table)?;

        // Read file tree (16 bytes per node)
        let mut tree_raw = vec![0u8; tree_sz as usize];
        f.seek(SeekFrom::Start(tree_off))?;
        f.read_exact(&mut tree_raw)?;
        let nodes: Vec<[u32; 4]> = tree_raw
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
            .collect();
        ensure!(!nodes.is_empty() && (nodes[0][0] & 0x8000_0000) == 0, "Invalid ZArchive root node");

        let mut files = Vec::new();
        let mut index = HashMap::new();
        Self::walk_node(0, "", &nodes, &name_table, &mut files, &mut index, 0)?;

        let shared = Arc::new(ZArchiveShared {
            path: path.to_path_buf(),
            compressed_data_offset: comp_off,
            compressed_data_size: comp_sz,
            offset_records,
            cache: Mutex::new(HashMap::new()),
        });

        Ok(Self {
            shared,
            files,
            index,
        })
    }

    fn walk_node(
        node_idx: usize,
        prefix: &str,
        nodes: &[[u32; 4]],
        name_table: &[u8],
        out: &mut Vec<ZFileInfo>,
        index: &mut HashMap<String, usize>,
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < 64, "ZArchive directory nesting too deep");
        let n = nodes.get(node_idx).context("ZArchive node out of bounds")?;
        let is_file = (n[0] & 0x8000_0000) != 0;
        let name = if node_idx == 0 {
            String::new()
        } else {
            let raw_name = Self::read_name(name_table, n[0] & 0x7FFF_FFFF)?;
            ensure!(
                !raw_name.is_empty()
                    && raw_name != "."
                    && raw_name != ".."
                    && !raw_name.contains(['/', '\\', '\0']),
                "ZArchive contains unsafe entry name '{raw_name}'"
            );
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
            let file_offset = u64::from(n[1]) | (u64::from(n[3] & 0xFFFF) << 32);
            let file_size = u64::from(n[2]) | (u64::from(n[3] & 0xFFFF_0000) << 16);
            let idx = out.len();
            out.push(ZFileInfo {
                path: full.clone(),
                offset: file_offset,
                size: file_size,
            });
            index.insert(full, idx);
        } else {
            let start = n[1] as usize;
            let count = n[2] as usize;
            for child in start..start.saturating_add(count) {
                Self::walk_node(child, &full, nodes, name_table, out, index, depth + 1)?;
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
        let alloc_sz = usize::try_from(f.size).context("ZArchive file exceeds memory")?;
        let mut out = vec![0u8; alloc_sz];
        let n = self.shared.read_at(f.offset, f.size, 0, &mut out)?;
        out.truncate(n);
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
        if offset >= f.size {
            return Ok(Vec::new());
        }
        let avail = (f.size - offset).min(len as u64) as usize;
        let mut out = vec![0u8; avail];
        let n = self.shared.read_at(f.offset, f.size, offset, &mut out)?;
        out.truncate(n);
        Ok(out)
    }
}

// ============================================================================
// 4. WuhbSource (`.wuhb` Aroma RomFS)
// ============================================================================

struct WuhbSource {
    root: PathBuf,
    reader: WuhbReader,
}

impl WuhbSource {
    fn open(path: &Path) -> Result<Self> {
        Ok(Self {
            root: path.to_path_buf(),
            reader: WuhbReader::open(path)?,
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
}

// ============================================================================
// 5. EncryptedWupSource (Homebrew `0x1337...` OR Retail WUP with user Common Key)
// ============================================================================

#[derive(Clone)]
struct WupContentInfo {
    index: u16,
    hashed: bool,
    app_path: PathBuf,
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
    contents: Vec<WupContentInfo>,
    files: Vec<WupFstFile>,
    index: HashMap<String, usize>,
}

fn aes_decrypt_in_place(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) {
    let mut cipher = AesCbcDec::new(key.into(), iv.into());
    for block in data.as_chunks_mut::<16>().0 {
        cipher.decrypt_block_mut(block.into());
    }
}

impl EncryptedWupSource {
    fn resolve_app_path(dir: &Path, id: u32) -> Result<PathBuf> {
        let upper = dir.join(format!("{id:08X}.app"));
        if upper.is_file() {
            return Ok(upper);
        }
        let lower = dir.join(format!("{id:08x}.app"));
        if lower.is_file() {
            return Ok(lower);
        }
        bail!("WUP missing content {:08x}.app", id)
    }

    fn decrypt_title_key_from_tik(tik: &[u8], common_key: &[u8; 16]) -> Result<[u8; 16]> {
        ensure!(tik.len() >= 0x1E4, "title.tik is truncated");
        let mut key_buf: [u8; 16] = tik[0x1BF..0x1CF].try_into()?;
        let mut iv = [0u8; 16];
        iv[..8].copy_from_slice(&tik[0x1DC..0x1E4]);
        aes_decrypt_in_place(common_key, &iv, &mut key_buf);
        Ok(key_buf)
    }

    fn open(dir: &Path, user_keys: &UserKeys) -> Result<Self> {
        let tmd = fs::read(dir.join("title.tmd")).context("Failed to read WUP title.tmd")?;
        ensure!(tmd.len() >= 0xB04, "WUP title.tmd is truncated");
        let count = u16::from_be_bytes([tmd[0x1DE], tmd[0x1DF]]) as usize;
        ensure!(count > 0 && tmd.len() >= 0xB04 + count * 48, "Invalid WUP TMD count");

        let mut contents = Vec::with_capacity(count);
        for i in 0..count {
            let row = &tmd[0xB04 + i * 48..0xB04 + (i + 1) * 48];
            let id = u32::from_be_bytes(row[0..4].try_into()?);
            let index = u16::from_be_bytes(row[4..6].try_into()?);
            let hashed = (row[7] & 2) != 0;
            let app_path = Self::resolve_app_path(dir, id)?;
            contents.push(WupContentInfo {
                index,
                hashed,
                app_path,
            });
        }

        // Candidate title keys: try user's Wii U Common Key -> title.tik, then any extra keys from keys.txt, then public homebrew 0x1337...
        let mut candidates: Vec<[u8; 16]> = Vec::new();
        if let Ok(tik) = fs::read(dir.join("title.tik")) {
            if let Some(ck) = user_keys.wiiu_common_key {
                if let Ok(tk) = Self::decrypt_title_key_from_tik(&tik, &ck) {
                    candidates.push(tk);
                }
            }
            for dk in &user_keys.disc_keys {
                if let Ok(tk) = Self::decrypt_title_key_from_tik(&tik, dk) {
                    if !candidates.contains(&tk) {
                        candidates.push(tk);
                    }
                }
            }
        }
        candidates.push(HOMEBREW_CONTENT_KEY);

        let fst_raw = fs::read(&contents[0].app_path)?;
        ensure!(fst_raw.len() >= 32 && fst_raw.len().is_multiple_of(16), "Invalid WUP FST size");

        let mut chosen_key = None;
        let mut fst_plain = Vec::new();
        let zero_iv = [0u8; 16];
        for cand in candidates {
            let mut try_buf = fst_raw.clone();
            aes_decrypt_in_place(&cand, &zero_iv, &mut try_buf);
            if &try_buf[..4] == b"FST\0" {
                chosen_key = Some(cand);
                fst_plain = try_buf;
                break;
            }
        }

        let Some(title_key) = chosen_key else {
            bail!(
                "NEEDS_WIIU_COMMON_KEY: This encrypted retail WUP folder requires your Wii U Common Key (or `keys.txt` / console `otp.bin`) to decrypt."
            );
        };

        // Parse FST entries
        let sector_size = u32::from_be_bytes(fst_plain[4..8].try_into()?) as u64;
        let fst_contents = u32::from_be_bytes(fst_plain[8..12].try_into()?) as usize;
        let base = 32 + fst_contents * 32;
        ensure!(base + 16 <= fst_plain.len(), "Truncated WUP FST root");
        let node_count = u32::from_be_bytes(fst_plain[base + 8..base + 12].try_into()?) as usize;
        ensure!(base + node_count * 16 <= fst_plain.len(), "Truncated WUP FST table");
        let strings = &fst_plain[base + node_count * 16..];

        let mut stack: Vec<(usize, String)> = vec![(node_count, String::new())];
        let mut files = Vec::new();
        let mut index = HashMap::new();

        for i in 1..node_count {
            while i >= stack.last().unwrap().0 {
                stack.pop();
            }
            let row = &fst_plain[base + i * 16..base + (i + 1) * 16];
            if (row[0] & 0x80) != 0 {
                continue; // deleted/link entry
            }
            let name_off = (u32::from_be_bytes(row[0..4].try_into()?) & 0x00FF_FFFF) as usize;
            let tail = strings.get(name_off..).context("WUP FST name OOB")?;
            let end = tail.iter().position(|&b| b == 0).context("WUP FST unterminated name")?;
            let name = std::str::from_utf8(&tail[..end])?;
            ensure!(
                !name.is_empty()
                    && name != "."
                    && name != ".."
                    && !name.contains(['/', '\\', '\0']),
                "WUP FST contains unsafe entry name '{name}'"
            );
            let parent_prefix = &stack.last().unwrap().1;
            let full = if parent_prefix.is_empty() {
                name.to_string()
            } else {
                format!("{parent_prefix}/{name}")
            };

            if (row[0] & 1) != 0 {
                let next_idx = u32::from_be_bytes(row[8..12].try_into()?) as usize;
                stack.push((next_idx, full));
            } else {
                let cidx = u16::from_be_bytes([row[14], row[15]]) as usize;
                let off_units = u32::from_be_bytes(row[4..8].try_into()?) as u64;
                let len = u32::from_be_bytes(row[8..12].try_into()?) as u64;
                if cidx > 0 && cidx < contents.len() {
                    let fidx = files.len();
                    files.push(WupFstFile {
                        path: full.clone(),
                        content_idx: cidx,
                        offset: off_units * sector_size,
                        size: len,
                    });
                    index.insert(full, fidx);
                }
            }
        }

        Ok(Self {
            root: dir.to_path_buf(),
            title_key,
            contents,
            files,
            index,
        })
    }

    fn read_wup_file_range(&self, f: &WupFstFile, rel_off: u64, len: usize) -> Result<Vec<u8>> {
        if rel_off >= f.size || len == 0 {
            return Ok(Vec::new());
        }
        let want = (f.size - rel_off).min(len as u64) as usize;
        let content = &self.contents[f.content_idx];
        let mut app = File::open(&content.app_path)?;
        let logical_start = f.offset + rel_off;

        if !content.hashed {
            // AES-128-CBC random access: read 1 preceding 16-byte ciphertext block as IV (or content IV if block 0)
            let aligned_start = (logical_start / 16) * 16;
            let skip = (logical_start - aligned_start) as usize;
            let aligned_len = (skip + want).div_ceil(16) * 16;
            let mut iv = [0u8; 16];
            if aligned_start == 0 {
                iv[..2].copy_from_slice(&content.index.to_be_bytes());
            } else {
                app.seek(SeekFrom::Start(aligned_start - 16))?;
                app.read_exact(&mut iv)?;
            }
            app.seek(SeekFrom::Start(aligned_start))?;
            let mut buf = vec![0u8; aligned_len];
            app.read_exact(&mut buf)?;
            aes_decrypt_in_place(&self.title_key, &iv, &mut buf);
            Ok(buf[skip..skip + want].to_vec())
        } else {
            // Hashed content: 0x10000 encrypted block = 0x400 hash header + 0xFC00 logical data
            let mut out = Vec::with_capacity(want);
            let mut cur = logical_start;
            let mut rem = want;
            let mut block = vec![0u8; 0x10000];
            let zero_iv = [0u8; 16];
            while rem > 0 {
                let blk_n = cur / 0xFC00;
                let blk_off = (cur % 0xFC00) as usize;
                app.seek(SeekFrom::Start(blk_n * 0x10000))?;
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
                cur += take as u64;
                rem -= take;
            }
            Ok(out)
        }
    }
}

struct WupStreamReader {
    title_key: [u8; 16],
    content: WupContentInfo,
    file: WupFstFile,
    pos: u64,
}

impl Read for WupStreamReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.file.size || buf.is_empty() {
            return Ok(0);
        }
        let chunk_len = buf.len().min(256 * 1024);
        let dummy = EncryptedWupSource {
            root: PathBuf::new(),
            title_key: self.title_key,
            contents: vec![self.content.clone()],
            files: Vec::new(),
            index: HashMap::new(),
        };
        let mut f_adj = self.file.clone();
        f_adj.content_idx = 0;
        let data = dummy
            .read_wup_file_range(&f_adj, self.pos, chunk_len)
            .map_err(std::io::Error::other)?;
        let n = data.len();
        buf[..n].copy_from_slice(&data);
        self.pos += n as u64;
        Ok(n)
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
        self.read_wup_file_range(f, 0, f.size as usize)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("WUP file not found: {norm}"))?;
        let f = self.files[idx].clone();
        let content = self.contents[f.content_idx].clone();
        Ok(Box::new(WupStreamReader {
            title_key: self.title_key,
            content,
            file: f,
            pos: 0,
        }))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("WUP file not found: {norm}"))?;
        self.read_wup_file_range(&self.files[idx], offset, len)
    }
}

// ============================================================================
// 6. GodotPckSource (Standalone `.pck` OR embedded `.exe`/ELF PCK v1-v4)
// ============================================================================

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
}

impl GodotPckSource {
    fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)?;
        let file_len = f.metadata()?.len();
        ensure!(file_len >= 32, "Too small for Godot PCK");

        let pck_start = find_embedded_godot_pck_offset(&mut f, file_len)
            .context("No Godot PCK header or embedded PE/ELF PCK section found")?;

        f.seek(SeekFrom::Start(pck_start))?;
        let mut hdr = [0u8; 20];
        f.read_exact(&mut hdr)?;
        ensure!(&hdr[0..4] == b"GDPC", "Invalid GDPC header at pck_start");
        let format_ver = u32::from_le_bytes(hdr[4..8].try_into()?);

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
            (flags & 1) == 0,
            "Encrypted Godot PCK directories are not supported"
        );
        if let Some(dir_off) = dir_offset {
            f.seek(SeekFrom::Start(pck_start + dir_off))?;
        } else {
            // Skip 16 reserved u32s (64 bytes)
            f.seek(SeekFrom::Current(64))?;
        }

        let mut cnt_buf = [0u8; 4];
        f.read_exact(&mut cnt_buf)?;
        let count = u32::from_le_bytes(cnt_buf) as usize;
        ensure!(count <= 500_000, "Suspicious Godot PCK entry count {count}");

        let base_add = if format_ver >= 3 || (format_ver == 2 && (flags & 2) != 0) {
            pck_start + file_base
        } else if format_ver == 2 {
            file_base
        } else {
            pck_start
        };

        let mut entries = Vec::with_capacity(count);
        let mut index = HashMap::with_capacity(count);
        for _ in 0..count {
            let mut plen_b = [0u8; 4];
            f.read_exact(&mut plen_b)?;
            let plen = u32::from_le_bytes(plen_b) as usize;
            ensure!(plen <= 4096, "Godot PCK path too long");
            let mut pbytes = vec![0u8; plen];
            f.read_exact(&mut pbytes)?;
            while pbytes.last() == Some(&0) {
                pbytes.pop();
            }
            let raw_path = String::from_utf8_lossy(&pbytes);
            let stripped = raw_path
                .strip_prefix("res://")
                .unwrap_or(&raw_path);
            let norm = normalize_rel_path(stripped)?;

            let mut meta = [0u8; 32]; // offset(8) + size(8) + md5(16)
            f.read_exact(&mut meta)?;
            let off = u64::from_le_bytes(meta[0..8].try_into()?);
            let sz = u64::from_le_bytes(meta[8..16].try_into()?);
            if format_ver >= 2 {
                let mut fflags = [0u8; 4];
                f.read_exact(&mut fflags)?;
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
            if let Some(&old_idx) = index.get(&norm) {
                entries[old_idx] = PckEntry {
                    path: norm.clone(),
                    abs_offset,
                    size: sz,
                };
            } else {
                let idx = entries.len();
                entries.push(PckEntry {
                    path: norm.clone(),
                    abs_offset,
                    size: sz,
                });
                index.insert(norm, idx);
            }
        }

        Ok(Self {
            root: path.to_path_buf(),
            entries,
            index,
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
        let mut f = File::open(&self.root)?;
        f.seek(SeekFrom::Start(e.abs_offset))?;
        let mut out = vec![0u8; e.size as usize];
        f.read_exact(&mut out)?;
        Ok(out)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let norm = normalize_rel_path(rel_path)?;
        let &idx = self
            .index
            .get(&norm)
            .ok_or_else(|| anyhow!("PCK entry not found: {norm}"))?;
        let e = &self.entries[idx];
        let mut f = File::open(&self.root)?;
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
        if offset >= e.size {
            return Ok(Vec::new());
        }
        let avail = (e.size - offset).min(len as u64) as usize;
        let mut f = File::open(&self.root)?;
        f.seek(SeekFrom::Start(e.abs_offset + offset))?;
        let mut out = vec![0u8; avail];
        f.read_exact(&mut out)?;
        Ok(out)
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
        let size = fs::metadata(path)?.len();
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
        ensure!(self.matches(rel_path), "SingleFileSource has only '{}'", self.file_name);
        Ok(self.size)
    }

    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        ensure!(self.matches(rel_path), "SingleFileSource has only '{}'", self.file_name);
        Ok(fs::read(&self.root)?)
    }

    fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        ensure!(self.matches(rel_path), "SingleFileSource has only '{}'", self.file_name);
        Ok(Box::new(File::open(&self.root)?))
    }

    fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        ensure!(self.matches(rel_path), "SingleFileSource has only '{}'", self.file_name);
        if offset >= self.size {
            return Ok(Vec::new());
        }
        let avail = (self.size - offset).min(len as u64) as usize;
        let mut f = File::open(&self.root)?;
        f.seek(SeekFrom::Start(offset))?;
        let mut out = vec![0u8; avail];
        f.read_exact(&mut out)?;
        Ok(out)
    }

    fn host_path(&self, rel_path: &str) -> Option<PathBuf> {
        self.matches(rel_path).then(|| self.root.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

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
            // node 0
            tree.extend_from_slice(&0u32.to_be_bytes());
            tree.extend_from_slice(&1u32.to_be_bytes());
            tree.extend_from_slice(&1u32.to_be_bytes());
            tree.extend_from_slice(&0u32.to_be_bytes());
            // node 1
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
            let file_base = 128u64; // header + reserved
            let mut pck = Vec::new();
            pck.extend_from_slice(b"GDPC");
            pck.extend_from_slice(&4u32.to_le_bytes()); // format_ver = 4
            pck.extend_from_slice(&4u32.to_le_bytes()); // godot major
            pck.extend_from_slice(&5u32.to_le_bytes()); // godot minor
            pck.extend_from_slice(&0u32.to_le_bytes()); // godot patch
            pck.extend_from_slice(&2u32.to_le_bytes()); // PACK_REL_FILEBASE
            pck.extend_from_slice(&file_base.to_le_bytes());
            let dir_offset_pos = pck.len();
            pck.extend_from_slice(&0u64.to_le_bytes()); // placeholder dir_offset
            pck.resize(file_base as usize, 0);
            pck.extend_from_slice(file_payload);
            let dir_offset = pck.len() as u64;
            pck[dir_offset_pos..dir_offset_pos + 8].copy_from_slice(&dir_offset.to_le_bytes());
            // Directory: 1 file "res://project.godot"
            pck.extend_from_slice(&1u32.to_le_bytes());
            let path_bytes = b"res://project.godot\0";
            pck.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
            pck.extend_from_slice(path_bytes);
            pck.extend_from_slice(&0u64.to_le_bytes()); // offset relative to file_base
            pck.extend_from_slice(&(file_payload.len() as u64).to_le_bytes());
            pck.extend_from_slice(&[0u8; 16]); // md5
            pck.extend_from_slice(&0u32.to_le_bytes()); // flags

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
            pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes()); // pe_off = 0x80
            pe[0x80..0x84].copy_from_slice(b"PE\0\0");
            pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes()); // num_sections = 1
            pe[0x94..0x96].copy_from_slice(&0u16.to_le_bytes()); // opt_sz = 0
            // Section 0 at 0x98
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
            elf[4] = 2; // ELF64
            elf[5] = 1; // little-endian
            elf[40..48].copy_from_slice(&shoff.to_le_bytes());
            elf[58..60].copy_from_slice(&64u16.to_le_bytes()); // shentsize
            elf[60..62].copy_from_slice(&3u16.to_le_bytes()); // shnum
            elf[62..64].copy_from_slice(&1u16.to_le_bytes()); // shstrndx = 1
            elf[pck_off as usize..pck_off as usize + pck.len()].copy_from_slice(&pck);
            elf[shstr_off as usize..shstr_off as usize + shstr.len()].copy_from_slice(shstr);
            // Section 1: .shstrtab
            let s1 = shoff as usize + 64;
            elf[s1..s1 + 4].copy_from_slice(&1u32.to_le_bytes());
            elf[s1 + 24..s1 + 32].copy_from_slice(&shstr_off.to_le_bytes());
            elf[s1 + 32..s1 + 40].copy_from_slice(&(shstr.len() as u64).to_le_bytes());
            // Section 2: pck
            let s2 = shoff as usize + 128;
            elf[s2..s2 + 4].copy_from_slice(&11u32.to_le_bytes()); // offset of "pck\0" in shstr
            elf[s2 + 24..s2 + 32].copy_from_slice(&pck_off.to_le_bytes());
            elf[s2 + 32..s2 + 40].copy_from_slice(&(pck.len() as u64).to_le_bytes());
            fs::write(&elf_pck_path, &elf)?;
        }
        let elf_src = open_virtual_source(&elf_pck_path, &OpenOptions::default())?;
        assert_eq!(elf_src.kind(), InputKind::GodotPck);
        assert_eq!(elf_src.read_file("game.cfg")?, b"ELF_PCK_PAYLOAD");

        Ok(())
    }
}
