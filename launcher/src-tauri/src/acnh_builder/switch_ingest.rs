//! Universal pure-Rust Nintendo Switch v1.0.0 source ingest, decryption, and verification.
//!
//! Supports unpacked folders (`exefs/` + `romfs/` or `0/` + `1/`), `.nsp`, `.xci`, `.nsz`,
//! `.xcz`, loose `.nca`/`.ncz` files or folders, and `.zip`/`.7z` archives with zero external
//! binaries and zero logged key material.

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, KeyIvInit, StreamCipher};
use aes::Aes128;
use ctr::Ctr128BE;
use serde::{Deserialize, Serialize};
use sevenz_rust::{Password, SevenZReader};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use zip::CompressionMethod;
use zip::ZipArchive;

pub const EXPECTED_MAIN_SHA256: &str =
    "f8d248109ff72999b4600ae3749f8c7397fb960f7ad3ab8dee3018ae9e14e900";
pub const EXPECTED_SDK_SHA256: &str =
    "31ce67e8701584ba812dceeae9b590d7a6ad642bcb5aa74d2fe3ea5c5474250d";
pub const ACNH_TITLE_ID_SWITCH: u64 = 0x01006F8002326000;

const ACNH_UPDATE_TITLE_ID_SWITCH: u64 = 0x01006F8002326800;
const NCA_HEADER_SIZE: usize = 0xC00;
const NCZ_UNCOMPRESSED_HEADER_SIZE: u64 = 0x4000;
const XTS_SECTOR_SIZE: usize = 0x200;
const IO_CHUNK_SIZE: usize = 256 * 1024;
const MAX_ARCHIVE_INLINE_INSPECT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SOLID_INSPECT_PREFIX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SOLID_MANUAL_NCA_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CONTROL_ICON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ROMFS_META_BYTES: u64 = 128 * 1024 * 1024;
const MAX_CONTAINER_ENTRIES: usize = 65_536;
const MAX_STRING_TABLE_BYTES: usize = 16 * 1024 * 1024;
const MAX_DIR_SEARCH_DEPTH: usize = 6;
const ROMFS_ENTRY_EMPTY: u32 = 0xFFFF_FFFF;

type Aes128Ctr = Ctr128BE<Aes128>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchSourceInspection {
    pub source_path: String,
    pub detected_format: String, // "folder" | "nsp" | "xci" | "nsz" | "xcz" | "nca" | "zip" | "7z" | "unknown"
    pub needs_prod_keys: bool,
    pub detected_prod_keys_path: Option<String>,
    pub is_valid_v100: bool,
    #[serde(default)]
    pub verification_deferred: bool,
    pub has_control_icon: bool,
    pub main_sha256: Option<String>,
    pub sdk_sha256: Option<String>,
    pub estimated_romfs_bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ExtractedSwitchDump {
    pub exefs_dir: PathBuf,
    pub romfs_dir: PathBuf,
    pub control_icon_path: Option<PathBuf>,
    pub main_sha256: String,
    pub sdk_sha256: String,
}

// ---------------------------------------------------------------------------
// Key discovery & KeySet (NEVER logs or formats key bytes)
// ---------------------------------------------------------------------------

struct KeySet {
    keys: HashMap<String, Vec<u8>>,
    title_keys: HashMap<[u8; 16], [u8; 16]>,
}

impl fmt::Debug for KeySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeySet")
            .field("named_keys_count", &self.keys.len())
            .field("title_keys_count", &self.title_keys.len())
            .finish()
    }
}

impl KeySet {
    fn load_from_file(prod_keys_path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(prod_keys_path)
            .map_err(|e| format!("Не удалось прочитать prod.keys: {e}"))?;
        let mut keys = HashMap::new();
        parse_key_value_file(&content, |name, bytes| {
            keys.insert(name, bytes);
        });

        let mut title_keys = HashMap::new();
        let mut title_key_candidates = Vec::new();
        if let Some(parent) = prod_keys_path.parent() {
            title_key_candidates.push(parent.join("title.keys"));
        }
        if let Some(home) = dirs::home_dir() {
            title_key_candidates.push(home.join(".switch").join("title.keys"));
        }
        for tk_path in title_key_candidates {
            if tk_path.is_file() {
                if let Ok(tk_content) = fs::read_to_string(&tk_path) {
                    parse_key_value_file(&tk_content, |name, bytes| {
                        if name.len() == 32 && bytes.len() == 16 {
                            if let Ok(rid_vec) = hex::decode(&name) {
                                if let (Ok(rid), Ok(tk)) = (
                                    <[u8; 16]>::try_from(rid_vec.as_slice()),
                                    <[u8; 16]>::try_from(bytes.as_slice()),
                                ) {
                                    title_keys.entry(rid).or_insert(tk);
                                }
                            }
                        }
                    });
                }
            }
        }

        Ok(Self { keys, title_keys })
    }

    fn get_16(&self, name: &str) -> Option<[u8; 16]> {
        self.keys
            .get(name)
            .and_then(|v| <[u8; 16]>::try_from(v.as_slice()).ok())
    }

    fn get_32(&self, name: &str) -> Option<[u8; 32]> {
        self.keys
            .get(name)
            .and_then(|v| <[u8; 32]>::try_from(v.as_slice()).ok())
    }

    fn header_key(&self) -> Option<[u8; 32]> {
        if let Some(hk) = self.get_32("header_key") {
            return Some(hk);
        }
        // Fallback derivation from master_key_00 + header_kek_source + header_key_source
        let mk0 = self.get_16("master_key_00")?;
        let kek_src = self.get_16("aes_kek_generation_source")?;
        let key_src = self.get_16("aes_key_generation_source")?;
        let hdr_kek_src = self.get_16("header_kek_source")?;
        let hdr_key_src = self.get_32("header_key_source")?;

        let header_kek = generate_aes_kek(&hdr_kek_src, &mk0, &kek_src, Some(&key_src));
        let k0 = aes128_ecb_decrypt(&header_kek, hdr_key_src[0..16].try_into().ok()?);
        let k1 = aes128_ecb_decrypt(&header_kek, hdr_key_src[16..32].try_into().ok()?);
        let mut out = [0u8; 32];
        out[0..16].copy_from_slice(&k0);
        out[16..32].copy_from_slice(&k1);
        Some(out)
    }

    fn key_area_key(&self, key_index: u8, master_rev: u8) -> Option<[u8; 16]> {
        let prefix = match key_index {
            0 => "key_area_key_application",
            1 => "key_area_key_ocean",
            2 => "key_area_key_system",
            _ => return None,
        };
        let direct_name = format!("{prefix}_{master_rev:02x}");
        if let Some(k) = self.get_16(&direct_name) {
            return Some(k);
        }
        let mk = self.get_16(&format!("master_key_{master_rev:02x}"))?;
        let kek_src = self.get_16("aes_kek_generation_source")?;
        let key_src = self.get_16("aes_key_generation_source")?;
        let area_src = self.get_16(&format!("{prefix}_source"))?;
        Some(generate_aes_kek(&area_src, &mk, &kek_src, Some(&key_src)))
    }

    fn titlekek(&self, master_rev: u8) -> Option<[u8; 16]> {
        let direct_name = format!("titlekek_{master_rev:02x}");
        if let Some(k) = self.get_16(&direct_name) {
            return Some(k);
        }
        let mk = self.get_16(&format!("master_key_{master_rev:02x}"))?;
        let tk_src = self.get_16("titlekek_source")?;
        Some(aes128_ecb_decrypt(&mk, &tk_src))
    }

    fn decrypted_title_key(&self, rights_id: &[u8; 16]) -> Option<[u8; 16]> {
        self.title_keys.get(rights_id).copied()
    }
}

fn parse_key_value_file(content: &str, mut on_entry: impl FnMut(String, Vec<u8>)) {
    let trimmed_bom = content.strip_prefix('\u{feff}').unwrap_or(content);
    for raw_line in trimmed_bom.lines() {
        let line = raw_line
            .split('#')
            .next()
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        if line.is_empty() {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else {
            continue;
        };
        let name = lhs.trim().to_ascii_lowercase();
        let hex_val: String = rhs.chars().filter(|c| !c.is_whitespace()).collect();
        if name.is_empty() || hex_val.is_empty() || (hex_val.len() & 1) != 0 {
            continue;
        }
        if let Ok(bytes) = hex::decode(&hex_val) {
            on_entry(name, bytes);
        }
    }
}

pub fn discover_prod_keys(source_path: &Path, explicit: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(exp) = explicit {
        if exp.is_dir() {
            candidates.push(exp.join("prod.keys"));
        } else {
            candidates.push(exp.to_path_buf());
        }
    }

    if source_path.is_dir() {
        candidates.push(source_path.join("prod.keys"));
    }
    if let Some(parent) = source_path.parent() {
        candidates.push(parent.join("prod.keys"));
    }

    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".switch").join("prod.keys"));
        // macOS Ryujinx
        candidates.push(
            home.join("Library")
                .join("Application Support")
                .join("Ryujinx")
                .join("system")
                .join("prod.keys"),
        );
        // Linux XDG Ryujinx
        candidates.push(
            home.join(".config")
                .join("Ryujinx")
                .join("system")
                .join("prod.keys"),
        );
    }

    // Cross-platform config_dir / data_dir (%APPDATA% on Windows, Application Support on macOS, .config/.local/share on Linux)
    if let Some(cfg) = dirs::config_dir() {
        candidates.push(cfg.join("Ryujinx").join("system").join("prod.keys"));
    }
    if let Some(data) = dirs::data_dir() {
        candidates.push(data.join("Ryujinx").join("system").join("prod.keys"));
    }

    let emulators = [
        "eden", "Eden", "citron", "Citron", "sudachi", "Sudachi", "yuzu", "Yuzu", "suyu", "Suyu",
        "torzu", "Torzu",
    ];
    for emu in emulators {
        if let Some(data) = dirs::data_dir() {
            candidates.push(data.join(emu).join("keys").join("prod.keys"));
        }
        if let Some(cfg) = dirs::config_dir() {
            candidates.push(cfg.join(emu).join("keys").join("prod.keys"));
        }
        if let Some(home) = dirs::home_dir() {
            candidates.push(
                home.join("Library")
                    .join("Application Support")
                    .join(emu)
                    .join("keys")
                    .join("prod.keys"),
            );
            candidates.push(
                home.join(".local")
                    .join("share")
                    .join(emu)
                    .join("keys")
                    .join("prod.keys"),
            );
            candidates.push(
                home.join(".config")
                    .join(emu)
                    .join("keys")
                    .join("prod.keys"),
            );
        }
    }

    candidates.into_iter().find(|candidate| candidate.is_file())
}

// ---------------------------------------------------------------------------
// Nintendo Switch Cryptography (AES-128-ECB, Nintendo XTS, AES-128-CTR)
// ---------------------------------------------------------------------------

fn aes128_ecb_decrypt(key: &[u8; 16], data: &[u8; 16]) -> [u8; 16] {
    let cipher = Aes128::new(key.into());
    let mut block = aes::Block::clone_from_slice(data);
    cipher.decrypt_block(&mut block);
    let mut out = [0u8; 16];
    out.copy_from_slice(&block);
    out
}

fn generate_aes_kek(
    gen_source: &[u8; 16],
    master_key: &[u8; 16],
    kek_seed: &[u8; 16],
    key_seed: Option<&[u8; 16]>,
) -> [u8; 16] {
    let kek = aes128_ecb_decrypt(master_key, kek_seed);
    let src_kek = aes128_ecb_decrypt(&kek, gen_source);
    match key_seed {
        Some(seed) => aes128_ecb_decrypt(&src_kek, seed),
        None => src_kek,
    }
}

fn gf128_mul_x(tweak: &mut [u8; 16]) {
    let mut carry = 0u8;
    for byte in tweak.iter_mut() {
        let next_carry = (*byte >> 7) & 1;
        *byte = (*byte << 1) | carry;
        carry = next_carry;
    }
    if carry != 0 {
        tweak[0] ^= 0x87;
    }
}

fn nintendo_xts_decrypt_sector(
    header_key: &[u8; 32],
    sector_index: u64,
    sector: &mut [u8; XTS_SECTOR_SIZE],
) {
    let key1: &[u8; 16] = header_key[0..16].try_into().unwrap();
    let key2: &[u8; 16] = header_key[16..32].try_into().unwrap();
    let cipher1 = Aes128::new(key1.into());
    let cipher2 = Aes128::new(key2.into());

    let mut tweak_in = [0u8; 16];
    tweak_in[8..16].copy_from_slice(&sector_index.to_be_bytes());
    let mut tweak_block = aes::Block::clone_from_slice(&tweak_in);
    cipher2.encrypt_block(&mut tweak_block);
    let mut tweak = [0u8; 16];
    tweak.copy_from_slice(&tweak_block);

    for blk_idx in 0..(XTS_SECTOR_SIZE / 16) {
        let chunk = &mut sector[blk_idx * 16..(blk_idx + 1) * 16];
        let mut block = aes::Block::default();
        for i in 0..16 {
            block[i] = chunk[i] ^ tweak[i];
        }
        cipher1.decrypt_block(&mut block);
        for i in 0..16 {
            chunk[i] = block[i] ^ tweak[i];
        }
        gf128_mul_x(&mut tweak);
    }
}

fn decrypt_nca_header(
    raw: &[u8; NCA_HEADER_SIZE],
    header_key: &[u8; 32],
) -> Result<[u8; NCA_HEADER_SIZE], String> {
    let mut out = *raw;
    for s in 0..2 {
        let sector: &mut [u8; XTS_SECTOR_SIZE] = (&mut out
            [s * XTS_SECTOR_SIZE..(s + 1) * XTS_SECTOR_SIZE])
            .try_into()
            .unwrap();
        nintendo_xts_decrypt_sector(header_key, s as u64, sector);
    }

    let magic = &out[0x200..0x204];
    let is_nca2 = if magic == b"NCA3" {
        false
    } else if magic == b"NCA2" {
        true
    } else {
        return Err(
            "Не удалось расшифровать заголовок NCA (проверьте корректность prod.keys)".to_string(),
        );
    };

    for s in 2..6 {
        let sector_num = if is_nca2 { 0 } else { s as u64 };
        let sector: &mut [u8; XTS_SECTOR_SIZE] = (&mut out
            [s * XTS_SECTOR_SIZE..(s + 1) * XTS_SECTOR_SIZE])
            .try_into()
            .unwrap();
        nintendo_xts_decrypt_sector(header_key, sector_num, sector);
    }

    Ok(out)
}

fn build_nca_ctr_iv(section_ctr_le: &[u8; 8], aligned_offset: u64) -> [u8; 16] {
    let mut iv = [0u8; 16];
    for j in 0..8 {
        iv[j] = section_ctr_le[7 - j];
    }
    iv[8..16].copy_from_slice(&(aligned_offset >> 4).to_be_bytes());
    iv
}

fn apply_nca_aes_ctr(
    key: &[u8; 16],
    section_ctr_le: &[u8; 8],
    nca_offset: u64,
    data: &mut [u8],
) {
    if data.is_empty() {
        return;
    }
    let aligned = nca_offset & !0xFu64;
    let sub = (nca_offset & 0xFu64) as usize;
    let iv = build_nca_ctr_iv(section_ctr_le, aligned);
    let mut cipher = Aes128Ctr::new(key.into(), (&iv).into());
    if sub > 0 {
        let mut discard = [0u8; 16];
        cipher.apply_keystream(&mut discard[..sub]);
    }
    cipher.apply_keystream(data);
}

// ---------------------------------------------------------------------------
// Low-level helpers & safety utilities
// ---------------------------------------------------------------------------

fn u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn u64_le(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Операция отменена пользователем (cancelled)".to_string());
    }
    Ok(())
}

fn read_exact_at(
    file: &mut File,
    base_offset: u64,
    max_len: u64,
    rel_offset: u64,
    buf: &mut [u8],
) -> Result<(), String> {
    let end = rel_offset
        .checked_add(buf.len() as u64)
        .ok_or_else(|| "Переполнение смещения чтения".to_string())?;
    if end > max_len {
        return Err(format!(
            "Выход за границы контейнера при чтении ({end} > {max_len})"
        ));
    }
    let abs = base_offset
        .checked_add(rel_offset)
        .ok_or_else(|| "Переполнение базового смещения".to_string())?;
    file.seek(SeekFrom::Start(abs))
        .map_err(|e| format!("Ошибка seek: {e}"))?;
    file.read_exact(buf)
        .map_err(|e| format!("Ошибка чтения данных: {e}"))
}

fn read_cstr_from_table(table: &[u8], offset: usize) -> Result<String, String> {
    if offset >= table.len() {
        return Err("Некорректное смещение имени в таблице строк".to_string());
    }
    let slice = &table[offset..];
    let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let name = std::str::from_utf8(&slice[..nul])
        .map_err(|_| "Некорректная UTF-8 строка в таблице контейнера".to_string())?;
    Ok(name.to_string())
}

fn validate_single_component(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.bytes().any(|b| {
            b < 0x20
                || matches!(
                    b,
                    b'/' | b'\\' | b':' | b'<' | b'>' | b'"' | b'|' | b'?' | b'*'
                )
        })
    {
        return Err(format!("Небезопасное имя файла в образе: {name:?}"));
    }
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(name),
        _ => Err(format!("Небезопасное имя файла в образе: {name:?}")),
    }
}

fn sanitize_archive_rel_path(raw: &str) -> Result<Option<PathBuf>, String> {
    if raw.contains('\0') {
        return Err("Небезопасный путь в архиве (NUL byte)".to_string());
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(format!("Небезопасный абсолютный путь в архиве: {raw}"));
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return Err(format!(
            "Небезопасный путь с диском Windows в архиве: {raw}"
        ));
    }
    let mut out = PathBuf::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(format!("Обнаружен Zip-Slip (..) в архиве: {raw}"));
        }
        out.push(seg);
    }
    // Double-check via Path components
    for comp in out.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(format!("Небезопасный путь в архиве: {raw}"));
        }
    }
    if out.as_os_str().is_empty() {
        Ok(None)
    } else {
        Ok(Some(out))
    }
}

fn sha256_file(path: &Path, cancel: Option<&AtomicBool>) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|e| format!("Не удалось открыть {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; IO_CHUNK_SIZE];
    loop {
        if let Some(c) = cancel {
            check_cancel(c)?;
        }
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn sha256_reader<R: Read>(mut reader: R, cancel: Option<&AtomicBool>) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; IO_CHUNK_SIZE];
    loop {
        if let Some(c) = cancel {
            check_cancel(c)?;
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения потока при хешировании: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

struct TempDirGuard {
    path: Option<PathBuf>,
}

impl TempDirGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = fs::remove_dir_all(path);
        }
    }
}

struct BoundedFileReader {
    file: File,
    remaining: u64,
}

impl BoundedFileReader {
    fn open(path: &Path, offset: u64, len: u64) -> Result<Self, String> {
        let mut file = File::open(path)
            .map_err(|e| format!("Не удалось открыть {}: {e}", path.display()))?;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("Ошибка seek: {e}"))?;
        Ok(Self {
            file,
            remaining: len,
        })
    }
}

impl Read for BoundedFileReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Ok(0);
        }
        let max_read = (buf.len() as u64).min(self.remaining) as usize;
        let n = self.file.read(&mut buf[..max_read])?;
        self.remaining = self.remaining.saturating_sub(n as u64);
        Ok(n)
    }
}

// ---------------------------------------------------------------------------
// Container Parsers: PFS0, HFS0, XCI, Ticket (.tik), NCZ
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ContainerFileEntry {
    name: String,
    abs_offset: u64,
    size: u64,
}

fn parse_pfs0_at(
    file: &mut File,
    base_offset: u64,
    container_len: u64,
) -> Result<Vec<ContainerFileEntry>, String> {
    let mut hdr = [0u8; 0x10];
    read_exact_at(file, base_offset, container_len, 0, &mut hdr)?;
    if &hdr[0..4] != b"PFS0" {
        return Err("Некорректная сигнатура PFS0".to_string());
    }
    let file_count = u32_le(&hdr, 4) as usize;
    let string_table_size = u32_le(&hdr, 8) as usize;
    if file_count > MAX_CONTAINER_ENTRIES || string_table_size > MAX_STRING_TABLE_BYTES {
        return Err("Повреждённый заголовок PFS0 (слишком много записей)".to_string());
    }

    let entries_size = file_count
        .checked_mul(24)
        .ok_or_else(|| "Переполнение таблицы PFS0".to_string())?;
    let mut table_buf = vec![0u8; entries_size + string_table_size];
    read_exact_at(file, base_offset, container_len, 0x10, &mut table_buf)?;

    let string_table = &table_buf[entries_size..];
    let data_start = 0x10u64 + (entries_size as u64) + (string_table_size as u64);

    let mut entries = Vec::with_capacity(file_count);
    for i in 0..file_count {
        let e = &table_buf[i * 24..(i + 1) * 24];
        let offset = u64_le(e, 0);
        let size = u64_le(e, 8);
        let name_off = u32_le(e, 16) as usize;
        let name = read_cstr_from_table(string_table, name_off)?;
        let rel_end = data_start
            .checked_add(offset)
            .and_then(|v| v.checked_add(size))
            .ok_or_else(|| "Переполнение смещения записи PFS0".to_string())?;
        if rel_end > container_len {
            return Err(format!(
                "Запись PFS0 '{name}' выходит за пределы контейнера"
            ));
        }
        let abs_offset = base_offset
            .checked_add(data_start)
            .and_then(|v| v.checked_add(offset))
            .ok_or_else(|| "Переполнение абсолютного смещения записи PFS0".to_string())?;
        entries.push(ContainerFileEntry {
            name,
            abs_offset,
            size,
        });
    }
    Ok(entries)
}

fn parse_hfs0_at(
    file: &mut File,
    base_offset: u64,
    container_len: u64,
) -> Result<Vec<ContainerFileEntry>, String> {
    let mut hdr = [0u8; 0x10];
    read_exact_at(file, base_offset, container_len, 0, &mut hdr)?;
    if &hdr[0..4] != b"HFS0" {
        return Err("Некорректная сигнатура HFS0".to_string());
    }
    let file_count = u32_le(&hdr, 4) as usize;
    let string_table_size = u32_le(&hdr, 8) as usize;
    if file_count > MAX_CONTAINER_ENTRIES || string_table_size > MAX_STRING_TABLE_BYTES {
        return Err("Повреждённый заголовок HFS0 (слишком много записей)".to_string());
    }

    let entries_size = file_count
        .checked_mul(64)
        .ok_or_else(|| "Переполнение таблицы HFS0".to_string())?;
    let mut table_buf = vec![0u8; entries_size + string_table_size];
    read_exact_at(file, base_offset, container_len, 0x10, &mut table_buf)?;

    let string_table = &table_buf[entries_size..];
    let data_start = 0x10u64 + (entries_size as u64) + (string_table_size as u64);

    let mut entries = Vec::with_capacity(file_count);
    for i in 0..file_count {
        let e = &table_buf[i * 64..(i + 1) * 64];
        let offset = u64_le(e, 0);
        let size = u64_le(e, 8);
        let name_off = u32_le(e, 16) as usize;
        let name = read_cstr_from_table(string_table, name_off)?;
        let rel_end = data_start
            .checked_add(offset)
            .and_then(|v| v.checked_add(size))
            .ok_or_else(|| "Переполнение смещения записи HFS0".to_string())?;
        if rel_end > container_len {
            return Err(format!(
                "Запись HFS0 '{name}' выходит за пределы контейнера"
            ));
        }
        let abs_offset = base_offset
            .checked_add(data_start)
            .and_then(|v| v.checked_add(offset))
            .ok_or_else(|| "Переполнение абсолютного смещения записи HFS0".to_string())?;
        entries.push(ContainerFileEntry {
            name,
            abs_offset,
            size,
        });
    }
    Ok(entries)
}

fn find_xci_head_offset(file: &mut File, base_offset: u64, container_len: u64) -> Option<u64> {
    let mut magic = [0u8; 4];
    if container_len >= 0x200
        && read_exact_at(file, base_offset, container_len, 0x100, &mut magic).is_ok()
        && &magic == b"HEAD"
    {
        return Some(0x100);
    }
    if container_len >= 0x1200
        && read_exact_at(file, base_offset, container_len, 0x1100, &mut magic).is_ok()
        && &magic == b"HEAD"
    {
        return Some(0x1100);
    }
    None
}

fn parse_xci_secure_entries(
    file: &mut File,
    base_offset: u64,
    container_len: u64,
) -> Result<Vec<ContainerFileEntry>, String> {
    let head_offset = find_xci_head_offset(file, base_offset, container_len)
        .ok_or_else(|| "Не найдена сигнатура XCI HEAD (0x100 / 0x1100)".to_string())?;
    let xci_base_rel = head_offset - 0x100;

    let mut head_fields = [0u8; 0x10];
    read_exact_at(
        file,
        base_offset,
        container_len,
        head_offset + 0x30,
        &mut head_fields,
    )?;
    let hfs0_rel_raw = u64_le(&head_fields, 0);
    let _hfs0_hdr_size = u64_le(&head_fields, 8);

    // Usually relative to xci_base_rel (0x0 or 0x1000); fall back to raw offset if needed.
    let mut magic = [0u8; 4];
    let root_hfs0_rel = if xci_base_rel
        .checked_add(hfs0_rel_raw)
        .is_some_and(|off| {
            read_exact_at(file, base_offset, container_len, off, &mut magic).is_ok()
                && &magic == b"HFS0"
        }) {
        xci_base_rel + hfs0_rel_raw
    } else if read_exact_at(file, base_offset, container_len, hfs0_rel_raw, &mut magic).is_ok()
        && &magic == b"HFS0"
    {
        hfs0_rel_raw
    } else {
        return Err("Не найден корневой раздел HFS0 внутри XCI".to_string());
    };

    let root_entries = parse_hfs0_at(
        file,
        base_offset + root_hfs0_rel,
        container_len - root_hfs0_rel,
    )?;
    let secure = root_entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("secure"))
        .ok_or_else(|| "В XCI отсутствует раздел secure".to_string())?;
    parse_hfs0_at(file, secure.abs_offset, secure.size)
}

#[derive(Clone)]
struct TicketInfo {
    rights_id: [u8; 16],
    enc_title_key: [u8; 16],
    title_key_type: u8,
    master_key_rev: u8,
}

impl fmt::Debug for TicketInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TicketInfo")
            .field("title_key_type", &self.title_key_type)
            .field("master_key_rev", &self.master_key_rev)
            .finish()
    }
}

fn parse_ticket(data: &[u8]) -> Option<TicketInfo> {
    if data.len() < 4 {
        return None;
    }
    let sig_le = u32_le(data, 0);
    let sig_be = u32::from_be_bytes(data[0..4].try_into().ok()?);
    let body_off = match (sig_le, sig_be) {
        (0x0001_0003, _) | (_, 0x0001_0003) | (0x0001_0000, _) | (_, 0x0001_0000) => 0x240,
        (0x0001_0004, _) | (_, 0x0001_0004) | (0x0001_0001, _) | (_, 0x0001_0001) => 0x140,
        (0x0001_0005, _) | (_, 0x0001_0005) | (0x0001_0002, _) | (_, 0x0001_0002) => 0x80,
        _ => 0x140,
    };
    if data.len() < body_off + 0x170 {
        return None;
    }
    let mut enc_title_key = [0u8; 16];
    enc_title_key.copy_from_slice(&data[body_off + 0x40..body_off + 0x50]);
    let title_key_type = data[body_off + 0x141];
    let master_key_rev = data[body_off + 0x145];
    let mut rights_id = [0u8; 16];
    rights_id.copy_from_slice(&data[body_off + 0x160..body_off + 0x170]);
    Some(TicketInfo {
        rights_id,
        enc_title_key,
        title_key_type,
        master_key_rev,
    })
}

#[derive(Clone)]
struct NczSection {
    offset: u64,
    size: u64,
    crypto_type: u64,
}

enum NczCompression {
    Block {
        block_size: u64,
        decompressed_size: u64,
        block_offsets: Vec<(u64, u32)>,
    },
    Solid {
        zstd_start_in_entry: u64,
    },
}

struct ParsedNczHeader {
    sections: Vec<NczSection>,
    payload_base: u64,
    compression: NczCompression,
}

fn is_ncz_entry(file: &mut File, entry_base: u64, entry_len: u64, name: &str) -> bool {
    if name.to_ascii_lowercase().ends_with(".ncz") {
        return true;
    }
    if entry_len >= NCZ_UNCOMPRESSED_HEADER_SIZE + 8 {
        let mut magic = [0u8; 8];
        if read_exact_at(
            file,
            entry_base,
            entry_len,
            NCZ_UNCOMPRESSED_HEADER_SIZE,
            &mut magic,
        )
        .is_ok()
            && &magic == b"NCZSECTN"
        {
            return true;
        }
    }
    false
}

fn parse_ncz_header(
    file: &mut File,
    entry_base: u64,
    entry_len: u64,
) -> Result<ParsedNczHeader, String> {
    let mut sect_hdr = [0u8; 16];
    read_exact_at(
        file,
        entry_base,
        entry_len,
        NCZ_UNCOMPRESSED_HEADER_SIZE,
        &mut sect_hdr,
    )?;
    if &sect_hdr[0..8] != b"NCZSECTN" {
        return Err("Отсутствует заголовок NCZSECTN в .ncz".to_string());
    }
    let section_count = u64_le(&sect_hdr, 8);
    if section_count > 1024 {
        return Err("Повреждённый заголовок NCZSECTN (слишком много секций)".to_string());
    }
    let table_len = (section_count as usize) * 64;
    let mut table_buf = vec![0u8; table_len];
    let after_sect_hdr = NCZ_UNCOMPRESSED_HEADER_SIZE + 16;
    read_exact_at(file, entry_base, entry_len, after_sect_hdr, &mut table_buf)?;

    let mut sections = Vec::with_capacity(section_count as usize);
    for i in 0..(section_count as usize) {
        let e = &table_buf[i * 64..(i + 1) * 64];
        sections.push(NczSection {
            offset: u64_le(e, 0),
            size: u64_le(e, 8),
            crypto_type: u64_le(e, 16),
        });
    }
    // In NCZ format, raw uncompressed prefix is ALWAYS 0x0000..0x4000, and the compressed
    // payload ALWAYS begins at NCA byte offset 0x4000 regardless of section offsets.
    let payload_base = NCZ_UNCOMPRESSED_HEADER_SIZE;

    let comp_hdr_off = after_sect_hdr + (table_len as u64);
    let mut peek = [0u8; 8];
    read_exact_at(file, entry_base, entry_len, comp_hdr_off, &mut peek)?;

    if &peek == b"NCZBLOCK" {
        let mut blk_hdr = [0u8; 16];
        read_exact_at(file, entry_base, entry_len, comp_hdr_off + 8, &mut blk_hdr)?;
        let _version = blk_hdr[0];
        let _block_type = blk_hdr[1];
        let block_size_exp = blk_hdr[3];
        if !(14..=30).contains(&block_size_exp) {
            return Err(format!(
                "Некорректный block_size_exp в NCZBLOCK: {block_size_exp}"
            ));
        }
        let block_size = 1u64 << block_size_exp;
        let num_blocks = u32_le(&blk_hdr, 4) as usize;
        let decompressed_size = u64_le(&blk_hdr, 8);
        if num_blocks > 4_000_000 {
            return Err("Повреждённый NCZBLOCK (слишком много блоков)".to_string());
        }

        let sizes_off = comp_hdr_off + 24;
        let mut sizes_buf = vec![0u8; num_blocks * 4];
        read_exact_at(file, entry_base, entry_len, sizes_off, &mut sizes_buf)?;

        let mut cursor = sizes_off + (sizes_buf.len() as u64);
        let mut block_offsets = Vec::with_capacity(num_blocks);
        for i in 0..num_blocks {
            let csize = u32_le(&sizes_buf, i * 4);
            let next = cursor
                .checked_add(csize as u64)
                .ok_or_else(|| "Переполнение смещения NCZBLOCK".to_string())?;
            if next > entry_len {
                return Err("Блок NCZBLOCK выходит за пределы файла".to_string());
            }
            block_offsets.push((cursor, csize));
            cursor = next;
        }

        Ok(ParsedNczHeader {
            sections,
            payload_base,
            compression: NczCompression::Block {
                block_size,
                decompressed_size,
                block_offsets,
            },
        })
    } else if peek[0..4] == [0x28, 0xB5, 0x2F, 0xFD] {
        Ok(ParsedNczHeader {
            sections,
            payload_base,
            compression: NczCompression::Solid {
                zstd_start_in_entry: comp_hdr_off,
            },
        })
    } else {
        Err("Неизвестный формат сжатия NCZ (ожидался NCZBLOCK или Zstd)".to_string())
    }
}

// ---------------------------------------------------------------------------
// NCA Header & Section Parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct NcaSectionInfo {
    media_start_byte: u64,
    media_end_byte: u64,
    fs_type: u8,         // 0 = RomFS, 1 = PFS0
    hash_type: u8,       // 2 = PFS0, 3 = IVFC
    encryption_type: u8, // 1 = None, 3 = AesCtr, 4 = AesCtrEx/BKTR
    ctr_le: [u8; 8],
    pfs0_rel_offset: u64,
    pfs0_size: u64,
    ivfc_data_rel_offset: u64,
    ivfc_data_size: u64,
}

#[derive(Clone)]
struct ParsedNcaHeader {
    content_type: u8, // 0 = Program, 1 = Meta, 2 = Control, 3 = Manual, 4 = Data
    key_area_index: u8,
    master_rev: u8,
    nca_size: u64,
    title_id: u64,
    rights_id: [u8; 16],
    enc_key_area_slot2: [u8; 16],
    sections: Vec<NcaSectionInfo>,
    is_bktr_update: bool,
}

fn parse_nca_header_bytes(hdr: &[u8; NCA_HEADER_SIZE]) -> Result<ParsedNcaHeader, String> {
    let content_type = hdr[0x205];
    let key_gen_old = hdr[0x206];
    let key_area_index = hdr[0x207];
    let nca_size = u64_le(hdr, 0x208);
    let title_id = u64_le(hdr, 0x210);
    let key_gen_new = hdr[0x220];
    let gen = key_gen_old.max(key_gen_new);
    let master_rev = gen.saturating_sub(1);

    let mut rights_id = [0u8; 16];
    rights_id.copy_from_slice(&hdr[0x230..0x240]);

    let mut enc_key_area_slot2 = [0u8; 16];
    enc_key_area_slot2.copy_from_slice(&hdr[0x320..0x330]);

    let mut sections = Vec::new();
    let mut is_bktr_update = false;

    for i in 0..4 {
        let ent_off = 0x240 + i * 16;
        let media_start = u32_le(hdr, ent_off) as u64;
        let media_end = u32_le(hdr, ent_off + 4) as u64;
        if media_start == 0 && media_end == 0 {
            continue;
        }
        if media_end <= media_start {
            continue;
        }
        let media_start_byte = media_start * 0x200;
        let media_end_byte = media_end * 0x200;

        let fs = &hdr[0x400 + i * 0x200..0x600 + i * 0x200];
        let fs_type = fs[0x02];
        let hash_type = fs[0x03];
        let encryption_type = fs[0x04];
        if encryption_type == 4 || encryption_type == 6 {
            is_bktr_update = true;
        }

        let mut ctr_le = [0u8; 8];
        ctr_le.copy_from_slice(&fs[0x140..0x148]);

        let mut pfs0_rel_offset = 0u64;
        let mut pfs0_size = 0u64;
        let mut ivfc_data_rel_offset = 0u64;
        let mut ivfc_data_size = 0u64;

        if fs_type == 1 && hash_type == 2 {
            // HierarchicalSha256 (PFS0 superblock starts at fs[0x08], layer1 offset at +0x38 = fs[0x40])
            pfs0_rel_offset = u64_le(fs, 0x40);
            pfs0_size = u64_le(fs, 0x48);
        } else if fs_type == 0 && hash_type == 3 && &fs[0x08..0x0C] == b"IVFC" {
            // IvfcHeader starts at fs[0x08]; num_levels at fs[0x14]; level_headers[6] at fs[0x18..0xA8]
            let num_levels = u32_le(fs, 0x14);
            let level_idx = if (2..=7).contains(&num_levels) {
                (num_levels - 2) as usize
            } else {
                5
            };
            let lvl_off = 0x18 + level_idx * 24;
            ivfc_data_rel_offset = u64_le(fs, lvl_off);
            ivfc_data_size = u64_le(fs, lvl_off + 8);
        } else if fs_type == 0 && hash_type == 0 {
            ivfc_data_rel_offset = 0;
            ivfc_data_size = media_end_byte - media_start_byte;
        }

        sections.push(NcaSectionInfo {
            media_start_byte,
            media_end_byte,
            fs_type,
            hash_type,
            encryption_type,
            ctr_le,
            pfs0_rel_offset,
            pfs0_size,
            ivfc_data_rel_offset,
            ivfc_data_size,
        });
    }

    Ok(ParsedNcaHeader {
        content_type,
        key_area_index,
        master_rev,
        nca_size,
        title_id,
        rights_id,
        enc_key_area_slot2,
        sections,
        is_bktr_update,
    })
}

fn resolve_nca_body_key(
    nca: &ParsedNcaHeader,
    keys: &KeySet,
    tickets: &HashMap<[u8; 16], TicketInfo>,
) -> Result<[u8; 16], String> {
    let has_rights_id = nca.rights_id.iter().any(|&b| b != 0);
    if !has_rights_id {
        let kak = keys.key_area_key(nca.key_area_index, nca.master_rev).ok_or_else(|| {
            format!(
                "В prod.keys отсутствует ключ key_area_key для ревизии {:02x}",
                nca.master_rev
            )
        })?;
        Ok(aes128_ecb_decrypt(&kak, &nca.enc_key_area_slot2))
    } else if let Some(tik) = tickets.get(&nca.rights_id) {
        if tik.title_key_type == 0 {
            let rev = nca.master_rev;
            if let Some(titlekek) = keys
                .titlekek(rev)
                .or_else(|| keys.titlekek(tik.master_key_rev))
            {
                Ok(aes128_ecb_decrypt(&titlekek, &tik.enc_title_key))
            } else if let Some(dec_tk) = keys.decrypted_title_key(&nca.rights_id) {
                Ok(dec_tk)
            } else {
                Err(format!(
                    "В prod.keys отсутствует ключ titlekek_{rev:02x} для расшифровки тикета"
                ))
            }
        } else if let Some(dec_tk) = keys.decrypted_title_key(&nca.rights_id) {
            Ok(dec_tk)
        } else {
            Err(
                "Обнаружен персонализированный тикет (.tik): для расшифровки требуется title.keys с вашей консоли"
                    .to_string(),
            )
        }
    } else if let Some(dec_tk) = keys.decrypted_title_key(&nca.rights_id) {
        Ok(dec_tk)
    } else {
        Err(
            "Для расшифровки этого NCA требуется тикет (.tik) внутри NSP или запись в title.keys"
                .to_string(),
        )
    }
}

// ---------------------------------------------------------------------------
// Unified NCA Payload Reader (Raw NCA, NCZBLOCK, Solid NCZ)
// ---------------------------------------------------------------------------

struct SolidZstdState {
    decoder: zstd::stream::read::Decoder<'static, BufReader<BoundedFileReader>>,
    current_nca_pos: u64,
}

enum NcaPayloadReader {
    Raw {
        file: File,
        entry_base: u64,
        entry_len: u64,
    },
    NczBlock {
        file: File,
        entry_base: u64,
        entry_len: u64,
        payload_base: u64,
        block_size: u64,
        decompressed_size: u64,
        block_offsets: Vec<(u64, u32)>,
        cached_block_idx: Option<usize>,
        cached_block_data: Vec<u8>,
        ncz_sections: Vec<NczSection>,
    },
    NczSolid {
        file_path: PathBuf,
        entry_base: u64,
        entry_len: u64,
        zstd_start_in_entry: u64,
        payload_base: u64,
        ncz_sections: Vec<NczSection>,
        stream: Option<SolidZstdState>,
    },
}

fn decode_zstd_exact(comp_buf: &[u8], expected_uncomp: usize) -> Result<Vec<u8>, String> {
    if comp_buf.len() < 4 || comp_buf[0..4] != [0x28, 0xB5, 0x2F, 0xFD] {
        return Err("отсутствует сигнатура Zstd".to_string());
    }
    let mut decoder = zstd::stream::read::Decoder::new(comp_buf)
        .map_err(|e| format!("ошибка инициализации Zstd: {e}"))?;
    let mut out = Vec::with_capacity(expected_uncomp.min(4 * 1024 * 1024));
    let limit = (expected_uncomp as u64).saturating_add(1);
    decoder
        .by_ref()
        .take(limit)
        .read_to_end(&mut out)
        .map_err(|e| format!("ошибка декомпрессии Zstd: {e}"))?;
    if out.len() != expected_uncomp {
        return Err(format!(
            "несоответствие размера блока ({} != {expected_uncomp})",
            out.len()
        ));
    }
    Ok(out)
}

impl NcaPayloadReader {
    fn open(file_path: &Path, entry_base: u64, entry_len: u64, name: &str) -> Result<Self, String> {
        let mut file = File::open(file_path)
            .map_err(|e| format!("Не удалось открыть {}: {e}", file_path.display()))?;
        if is_ncz_entry(&mut file, entry_base, entry_len, name) {
            let ncz = parse_ncz_header(&mut file, entry_base, entry_len)?;
            match ncz.compression {
                NczCompression::Block {
                    block_size,
                    decompressed_size,
                    block_offsets,
                } => Ok(Self::NczBlock {
                    file,
                    entry_base,
                    entry_len,
                    payload_base: ncz.payload_base,
                    block_size,
                    decompressed_size,
                    block_offsets,
                    cached_block_idx: None,
                    cached_block_data: Vec::new(),
                    ncz_sections: ncz.sections,
                }),
                NczCompression::Solid {
                    zstd_start_in_entry,
                } => Ok(Self::NczSolid {
                    file_path: file_path.to_path_buf(),
                    entry_base,
                    entry_len,
                    zstd_start_in_entry,
                    payload_base: ncz.payload_base,
                    ncz_sections: ncz.sections,
                    stream: None,
                }),
            }
        } else {
            Ok(Self::Raw {
                file,
                entry_base,
                entry_len,
            })
        }
    }

    fn is_solid_ncz(&self) -> bool {
        matches!(self, Self::NczSolid { .. })
    }

    fn ncz_sections(&self) -> Option<&[NczSection]> {
        match self {
            Self::Raw { .. } => None,
            Self::NczBlock { ncz_sections, .. } | Self::NczSolid { ncz_sections, .. } => {
                Some(ncz_sections.as_slice())
            }
        }
    }

    fn read_raw_nca_at_with_progress(
        &mut self,
        nca_offset: u64,
        buf: &mut [u8],
        cancel: Option<&AtomicBool>,
        mut on_skip_progress: Option<&mut dyn FnMut(u64, u64)>,
    ) -> Result<(), String> {
        if buf.is_empty() {
            return Ok(());
        }
        if let Some(c) = cancel {
            check_cancel(c)?;
        }

        match self {
            Self::Raw {
                file,
                entry_base,
                entry_len,
            } => read_exact_at(file, *entry_base, *entry_len, nca_offset, buf),

            Self::NczBlock {
                file,
                entry_base,
                entry_len,
                payload_base,
                block_size,
                decompressed_size,
                block_offsets,
                cached_block_idx,
                cached_block_data,
                ..
            } => {
                let mut written = 0usize;
                while written < buf.len() {
                    if let Some(c) = cancel {
                        check_cancel(c)?;
                    }
                    let pos = nca_offset
                        .checked_add(written as u64)
                        .ok_or_else(|| "Переполнение смещения чтения NCZBLOCK".to_string())?;
                    if pos < *payload_base {
                        let avail = (*payload_base - pos).min((buf.len() - written) as u64) as usize;
                        read_exact_at(
                            file,
                            *entry_base,
                            *entry_len,
                            pos,
                            &mut buf[written..written + avail],
                        )?;
                        written += avail;
                        continue;
                    }
                    let rel = pos - *payload_base;
                    if rel >= *decompressed_size {
                        return Err("Чтение за пределами декомпрессированных данных NCZBLOCK".to_string());
                    }
                    let blk_idx = (rel / *block_size) as usize;
                    let in_blk = (rel % *block_size) as usize;
                    let blk_start = (blk_idx as u64).saturating_mul(*block_size);
                    let expected_uncomp = (*block_size)
                        .min(decompressed_size.saturating_sub(blk_start))
                        as usize;
                    if *cached_block_idx != Some(blk_idx) {
                        let &(blk_off, comp_size) = block_offsets.get(blk_idx).ok_or_else(|| {
                            "Индекс блока NCZBLOCK выходит за пределы таблицы".to_string()
                        })?;
                        let mut comp_buf = vec![0u8; comp_size as usize];
                        read_exact_at(file, *entry_base, *entry_len, blk_off, &mut comp_buf)?;
                        let decompressed = if (comp_size as usize) == expected_uncomp {
                            if expected_uncomp < (*block_size as usize)
                                && comp_buf.len() >= 4
                                && comp_buf[0..4] == [0x28, 0xB5, 0x2F, 0xFD]
                            {
                                decode_zstd_exact(&comp_buf, expected_uncomp).unwrap_or(comp_buf)
                            } else {
                                comp_buf
                            }
                        } else {
                            decode_zstd_exact(&comp_buf, expected_uncomp).map_err(|e| {
                                format!("Ошибка распаковки Zstd-блока NCZBLOCK #{blk_idx}: {e}")
                            })?
                        };
                        if decompressed.len() != expected_uncomp {
                            return Err(format!(
                                "Некорректный размер блока NCZBLOCK #{blk_idx} ({} != {expected_uncomp})",
                                decompressed.len()
                            ));
                        }
                        *cached_block_data = decompressed;
                        *cached_block_idx = Some(blk_idx);
                    }
                    let block_limit = expected_uncomp.min(cached_block_data.len());
                    let avail = block_limit
                        .saturating_sub(in_blk)
                        .min(buf.len() - written);
                    if avail == 0 {
                        return Err("Пустой срез блока NCZBLOCK".to_string());
                    }
                    buf[written..written + avail]
                        .copy_from_slice(&cached_block_data[in_blk..in_blk + avail]);
                    written += avail;
                }
                Ok(())
            }

            Self::NczSolid {
                file_path,
                entry_base,
                entry_len,
                zstd_start_in_entry,
                payload_base,
                stream,
                ..
            } => {
                let (read_nca_offset, target_buf) = if nca_offset < *payload_base {
                    let mut raw_file = File::open(file_path.as_path())
                        .map_err(|e| format!("Не удалось открыть {}: {e}", file_path.display()))?;
                    let raw_part = (*payload_base - nca_offset).min(buf.len() as u64) as usize;
                    read_exact_at(
                        &mut raw_file,
                        *entry_base,
                        *entry_len,
                        nca_offset,
                        &mut buf[..raw_part],
                    )?;
                    if raw_part == buf.len() {
                        return Ok(());
                    }
                    (*payload_base, &mut buf[raw_part..])
                } else {
                    (nca_offset, buf)
                };

                let need_reset = match stream {
                    None => true,
                    Some(st) => read_nca_offset < st.current_nca_pos,
                };
                if need_reset {
                    let bounded = BoundedFileReader::open(
                        file_path.as_path(),
                        entry_base
                            .checked_add(*zstd_start_in_entry)
                            .ok_or_else(|| "Переполнение смещения Zstd NCZ".to_string())?,
                        entry_len.saturating_sub(*zstd_start_in_entry),
                    )?;
                    let decoder = zstd::stream::read::Decoder::new(bounded)
                        .map_err(|e| format!("Ошибка инициализации Zstd-потока NCZ: {e}"))?;
                    *stream = Some(SolidZstdState {
                        decoder,
                        current_nca_pos: *payload_base,
                    });
                }

                let st = stream.as_mut().unwrap();
                if read_nca_offset > st.current_nca_pos {
                    let total_to_skip = read_nca_offset - st.current_nca_pos;
                    let mut skipped = 0u64;
                    let mut last_reported = 0u64;
                    let mut scratch = vec![0u8; IO_CHUNK_SIZE];
                    while skipped < total_to_skip {
                        if let Some(c) = cancel {
                            check_cancel(c)?;
                        }
                        let chunk = ((total_to_skip - skipped) as usize).min(scratch.len());
                        st.decoder
                            .read_exact(&mut scratch[..chunk])
                            .map_err(|e| format!("Ошибка пропуска данных Zstd NCZ: {e}"))?;
                        st.current_nca_pos = st.current_nca_pos.saturating_add(chunk as u64);
                        skipped = skipped.saturating_add(chunk as u64);
                        if let Some(cb) = on_skip_progress.as_mut() {
                            if skipped.saturating_sub(last_reported) >= 2 * 1024 * 1024
                                || skipped == total_to_skip
                            {
                                last_reported = skipped;
                                cb(skipped, total_to_skip);
                            }
                        }
                    }
                }

                let mut off = 0usize;
                while off < target_buf.len() {
                    if let Some(c) = cancel {
                        check_cancel(c)?;
                    }
                    let chunk = (target_buf.len() - off).min(IO_CHUNK_SIZE);
                    st.decoder
                        .read_exact(&mut target_buf[off..off + chunk])
                        .map_err(|e| format!("Ошибка чтения потока Zstd NCZ: {e}"))?;
                    st.current_nca_pos = st.current_nca_pos.saturating_add(chunk as u64);
                    off += chunk;
                }
                Ok(())
            }
        }
    }

    fn read_section_plaintext(
        &mut self,
        section: &NcaSectionInfo,
        body_key: Result<&[u8; 16], &str>,
        nca_offset: u64,
        buf: &mut [u8],
        cancel: Option<&AtomicBool>,
    ) -> Result<(), String> {
        self.read_section_plaintext_with_progress(section, body_key, nca_offset, buf, cancel, None)
    }

    fn read_section_plaintext_with_progress(
        &mut self,
        section: &NcaSectionInfo,
        body_key: Result<&[u8; 16], &str>,
        nca_offset: u64,
        buf: &mut [u8],
        cancel: Option<&AtomicBool>,
        on_skip_progress: Option<&mut dyn FnMut(u64, u64)>,
    ) -> Result<(), String> {
        self.read_raw_nca_at_with_progress(nca_offset, buf, cancel, on_skip_progress)?;
        decrypt_section_buffer_in_place(section, self.ncz_sections(), body_key, nca_offset, buf)
    }
}

fn decrypt_section_buffer_in_place(
    section: &NcaSectionInfo,
    ncz_sections: Option<&[NczSection]>,
    body_key: Result<&[u8; 16], &str>,
    nca_offset: u64,
    buf: &mut [u8],
) -> Result<(), String> {
    if buf.is_empty() {
        return Ok(());
    }
    match section.encryption_type {
        1 => return Ok(()), // Unencrypted
        4 | 6 => {
            return Err(
                "Обнаружен NCA обновления (BKTR / AesCtrEx) — требуется базовый дамп Animal Crossing: New Horizons v1.0.0"
                    .to_string(),
            );
        }
        3 => {} // AES-128-CTR
        other => {
            return Err(format!(
                "Неподдерживаемый тип шифрования секции NCA: {other}"
            ));
        }
    }

    let Some(secs) = ncz_sections else {
        let key = body_key.map_err(str::to_string)?;
        apply_nca_aes_ctr(key, &section.ctr_le, nca_offset, buf);
        return Ok(());
    };

    // For NCZ:
    // - Bytes < 0x4000 (NCZ_UNCOMPRESSED_HEADER_SIZE) come verbatim from the original encrypted
    //   NCA prefix and MUST ALWAYS be AES-CTR decrypted before consulting `ncz_sections`.
    // - For bytes >= 0x4000, NCZ sections with crypto_type == 3 are ALREADY plaintext in the
    //   decompressed payload and MUST NOT be decrypted again!
    let mut cursor = 0usize;
    while cursor < buf.len() {
        let abs_pos = nca_offset
            .checked_add(cursor as u64)
            .ok_or_else(|| "Переполнение смещения NCA при расшифровке".to_string())?;
        let remaining = (buf.len() - cursor) as u64;
        if abs_pos < NCZ_UNCOMPRESSED_HEADER_SIZE {
            let avail = (NCZ_UNCOMPRESSED_HEADER_SIZE - abs_pos).min(remaining) as usize;
            let key = body_key.map_err(str::to_string)?;
            apply_nca_aes_ctr(
                key,
                &section.ctr_le,
                abs_pos,
                &mut buf[cursor..cursor + avail],
            );
            cursor += avail;
            continue;
        }
        if let Some(sec) = secs
            .iter()
            .find(|s| s.offset <= abs_pos && abs_pos < s.offset.saturating_add(s.size))
        {
            let sec_end = sec.offset.saturating_add(sec.size);
            let avail = sec_end.saturating_sub(abs_pos).min(remaining) as usize;
            match sec.crypto_type {
                3 => {
                    // Already plaintext in NCZ
                }
                4 => {
                    return Err(
                        "Обнаружена BKTR-секция обновления в NCZ — требуется базовый дамп v1.0.0"
                            .to_string(),
                    );
                }
                _ => {
                    let key = body_key.map_err(str::to_string)?;
                    apply_nca_aes_ctr(
                        key,
                        &section.ctr_le,
                        abs_pos,
                        &mut buf[cursor..cursor + avail],
                    );
                }
            }
            cursor += avail;
        } else {
            let next_start = secs
                .iter()
                .filter(|s| s.offset > abs_pos)
                .map(|s| s.offset)
                .min()
                .unwrap_or_else(|| abs_pos.saturating_add(remaining));
            let avail = next_start.saturating_sub(abs_pos).min(remaining) as usize;
            let key = body_key.map_err(str::to_string)?;
            apply_nca_aes_ctr(
                key,
                &section.ctr_le,
                abs_pos,
                &mut buf[cursor..cursor + avail],
            );
            cursor += avail;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// ExeFS (PFS0 inside NCA) & RomFS (IVFC Level 6 inside NCA)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct SectionPfs0Entry {
    name: String,
    nca_offset: u64,
    size: u64,
}

fn parse_section_pfs0(
    reader: &mut NcaPayloadReader,
    section: &NcaSectionInfo,
    body_key: Result<&[u8; 16], &str>,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<SectionPfs0Entry>, String> {
    let pfs0_start = section
        .media_start_byte
        .checked_add(section.pfs0_rel_offset)
        .ok_or_else(|| "Переполнение смещения PFS0".to_string())?;
    let mut hdr = [0u8; 0x10];
    reader.read_section_plaintext(section, body_key, pfs0_start, &mut hdr, cancel)?;
    if &hdr[0..4] != b"PFS0" {
        return Err("Некорректная сигнатура PFS0 в секции ExeFS (проверьте ключи)".to_string());
    }
    let file_count = u32_le(&hdr, 4) as usize;
    let string_table_size = u32_le(&hdr, 8) as usize;
    if file_count > MAX_CONTAINER_ENTRIES || string_table_size > MAX_STRING_TABLE_BYTES {
        return Err("Повреждённый заголовок ExeFS PFS0".to_string());
    }

    let entries_size = file_count
        .checked_mul(24)
        .ok_or_else(|| "Переполнение таблицы ExeFS PFS0".to_string())?;
    let table_len = entries_size
        .checked_add(string_table_size)
        .ok_or_else(|| "Переполнение размера таблицы ExeFS PFS0".to_string())?;
    let table_off = pfs0_start
        .checked_add(0x10)
        .ok_or_else(|| "Переполнение смещения таблицы ExeFS PFS0".to_string())?;
    let mut table_buf = vec![0u8; table_len];
    reader.read_section_plaintext(section, body_key, table_off, &mut table_buf, cancel)?;

    let string_table = &table_buf[entries_size..];
    let data_start = table_off
        .checked_add(table_len as u64)
        .ok_or_else(|| "Переполнение data_start ExeFS PFS0".to_string())?;

    let mut entries = Vec::with_capacity(file_count);
    for i in 0..file_count {
        let e = &table_buf[i * 24..(i + 1) * 24];
        let offset = u64_le(e, 0);
        let size = u64_le(e, 8);
        let name_off = u32_le(e, 16) as usize;
        let name = read_cstr_from_table(string_table, name_off)?;
        validate_single_component(&name)?;
        let nca_offset = data_start
            .checked_add(offset)
            .ok_or_else(|| "Переполнение смещения записи ExeFS PFS0".to_string())?;
        nca_offset
            .checked_add(size)
            .ok_or_else(|| "Переполнение размера записи ExeFS PFS0".to_string())?;
        entries.push(SectionPfs0Entry {
            name,
            nca_offset,
            size,
        });
    }
    Ok(entries)
}

enum FindExeFsError {
    DeferredSolidLimit,
    Message(String),
}

fn find_exefs_section<'a>(
    reader: &mut NcaPayloadReader,
    nca: &'a ParsedNcaHeader,
    body_key: Result<&[u8; 16], &str>,
    cancel: Option<&AtomicBool>,
    max_solid_end: Option<u64>,
) -> Result<(&'a NcaSectionInfo, Vec<SectionPfs0Entry>), FindExeFsError> {
    let mut candidates: Vec<&NcaSectionInfo> = nca
        .sections
        .iter()
        .filter(|s| s.fs_type == 1 && s.hash_type == 2)
        .collect();
    // Sort by NCA byte offset ascending so solid NCZ probes sequentially!
    candidates.sort_by_key(|s| s.media_start_byte.saturating_add(s.pfs0_rel_offset));

    let mut last_err = None;
    let mut deferred_by_limit = false;
    for sec in candidates {
        if let Some(limit) = max_solid_end {
            let pfs0_end = sec
                .media_start_byte
                .saturating_add(sec.pfs0_rel_offset)
                .saturating_add(sec.pfs0_size);
            if pfs0_end > limit {
                deferred_by_limit = true;
                continue;
            }
        }
        match parse_section_pfs0(reader, sec, body_key, cancel) {
            Ok(entries) => {
                let has_main = entries.iter().any(|e| e.name == "main");
                let has_sdk = entries.iter().any(|e| e.name == "sdk");
                if has_main && has_sdk {
                    return Ok((sec, entries));
                }
            }
            Err(e) => last_err = Some(e),
        }
    }
    if deferred_by_limit {
        return Err(FindExeFsError::DeferredSolidLimit);
    }
    Err(FindExeFsError::Message(last_err.unwrap_or_else(|| {
        "В Program NCA не найдена секция ExeFS с файлами main и sdk".to_string()
    })))
}

fn hash_section_range(
    reader: &mut NcaPayloadReader,
    section: &NcaSectionInfo,
    body_key: Result<&[u8; 16], &str>,
    nca_offset: u64,
    size: u64,
    cancel: Option<&AtomicBool>,
) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; IO_CHUNK_SIZE];
    let mut rem = size;
    let mut pos = nca_offset;
    while rem > 0 {
        let chunk = (rem as usize).min(buf.len());
        reader.read_section_plaintext(section, body_key, pos, &mut buf[..chunk], cancel)?;
        hasher.update(&buf[..chunk]);
        pos += chunk as u64;
        rem -= chunk as u64;
    }
    Ok(hex::encode(hasher.finalize()))
}

fn extract_exefs_from_nca(
    reader: &mut NcaPayloadReader,
    section: &NcaSectionInfo,
    mut entries: Vec<SectionPfs0Entry>,
    body_key: Result<&[u8; 16], &str>,
    exefs_out_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(String, String), String> {
    fs::create_dir_all(exefs_out_dir)
        .map_err(|e| format!("Не удалось создать папку ExeFS: {e}"))?;

    // Sort by ascending NCA offset for sequential streaming (crucial for solid NCZ)
    entries.sort_by_key(|e| e.nca_offset);
    let total_exefs: u64 = entries.iter().map(|e| e.size).sum();
    let mut done = 0u64;
    let mut buf = vec![0u8; IO_CHUNK_SIZE];

    let mut main_sha256: Option<String> = None;
    let mut sdk_sha256: Option<String> = None;

    on_progress(0, total_exefs, "Извлечение ExeFS (main, sdk, main.npdm)...");

    for entry in &entries {
        check_cancel(cancel)?;
        let out_path = exefs_out_dir.join(&entry.name);
        let file = File::create(&out_path)
            .map_err(|e| format!("Не удалось создать {}: {e}", out_path.display()))?;
        let mut writer = BufWriter::with_capacity(IO_CHUNK_SIZE, file);

        let track_hash = entry.name == "main" || entry.name == "sdk";
        let mut hasher = track_hash.then(Sha256::new);

        let mut rem = entry.size;
        let mut pos = entry.nca_offset;
        while rem > 0 {
            check_cancel(cancel)?;
            let chunk = (rem as usize).min(buf.len());
            reader.read_section_plaintext(
                section,
                body_key,
                pos,
                &mut buf[..chunk],
                Some(cancel),
            )?;
            writer
                .write_all(&buf[..chunk])
                .map_err(|e| format!("Ошибка записи {}: {e}", out_path.display()))?;
            if let Some(h) = hasher.as_mut() {
                h.update(&buf[..chunk]);
            }
            pos += chunk as u64;
            rem -= chunk as u64;
            done += chunk as u64;
        }
        writer
            .flush()
            .map_err(|e| format!("Ошибка flush {}: {e}", out_path.display()))?;

        if let Some(h) = hasher {
            let digest = hex::encode(h.finalize());
            if entry.name == "main" {
                main_sha256 = Some(digest);
            } else if entry.name == "sdk" {
                sdk_sha256 = Some(digest);
            }
        }
        on_progress(done, total_exefs, "Извлечение ExeFS...");
    }

    let main_hash =
        main_sha256.ok_or_else(|| "В ExeFS отсутствует обязательный файл main".to_string())?;
    let sdk_hash =
        sdk_sha256.ok_or_else(|| "В ExeFS отсутствует обязательный файл sdk".to_string())?;
    Ok((main_hash, sdk_hash))
}

#[derive(Debug, Clone)]
struct RomFsFileEntry {
    rel_path: PathBuf,
    nca_data_offset: u64,
    size: u64,
}

struct RomFsIndex {
    dirs: Vec<PathBuf>,
    files: Vec<RomFsFileEntry>,
    total_file_bytes: u64,
}

type ProgressCallback<'a> = &'a mut dyn FnMut(u64, u64, &str);

fn parse_romfs_index(
    reader: &mut NcaPayloadReader,
    section: &NcaSectionInfo,
    body_key: Result<&[u8; 16], &str>,
    cancel: Option<&AtomicBool>,
    mut on_progress: Option<ProgressCallback<'_>>,
) -> Result<RomFsIndex, String> {
    let romfs_start = section
        .media_start_byte
        .checked_add(section.ivfc_data_rel_offset)
        .ok_or_else(|| "Переполнение смещения RomFS".to_string())?;

    let mut skip_cb = |skipped: u64, total: u64| {
        if let Some(cb) = on_progress.as_mut() {
            cb(skipped, total, "Чтение оглавления RomFS (потоковый NCZ)...");
        }
    };

    let mut hdr = [0u8; 0x50];
    reader.read_section_plaintext_with_progress(
        section,
        body_key,
        romfs_start,
        &mut hdr,
        cancel,
        Some(&mut skip_cb),
    )?;
    let header_size = u64_le(&hdr, 0x00);
    if header_size != 0x50 {
        return Err(format!(
            "Некорректный размер заголовка RomFS: 0x{header_size:X} (ожидалось 0x50; проверьте ключи)"
        ));
    }
    let dir_meta_offset = u64_le(&hdr, 0x18);
    let dir_meta_size = u64_le(&hdr, 0x20);
    let file_meta_offset = u64_le(&hdr, 0x38);
    let file_meta_size = u64_le(&hdr, 0x40);
    let file_data_offset = u64_le(&hdr, 0x48);

    if dir_meta_size > MAX_ROMFS_META_BYTES || file_meta_size > MAX_ROMFS_META_BYTES {
        return Err("Таблицы метаданных RomFS превышают допустимый предел".to_string());
    }

    let dir_meta_abs = romfs_start
        .checked_add(dir_meta_offset)
        .ok_or_else(|| "Переполнение смещения таблицы каталогов RomFS".to_string())?;
    dir_meta_abs
        .checked_add(dir_meta_size)
        .ok_or_else(|| "Переполнение конца таблицы каталогов RomFS".to_string())?;
    let file_meta_abs = romfs_start
        .checked_add(file_meta_offset)
        .ok_or_else(|| "Переполнение смещения таблицы файлов RomFS".to_string())?;
    file_meta_abs
        .checked_add(file_meta_size)
        .ok_or_else(|| "Переполнение конца таблицы файлов RomFS".to_string())?;

    // Read dir & file metadata tables in ascending order (important for solid NCZ)
    let mut dir_table = vec![0u8; dir_meta_size as usize];
    let mut file_table = vec![0u8; file_meta_size as usize];
    if dir_meta_offset <= file_meta_offset {
        reader.read_section_plaintext_with_progress(
            section,
            body_key,
            dir_meta_abs,
            &mut dir_table,
            cancel,
            Some(&mut skip_cb),
        )?;
        reader.read_section_plaintext_with_progress(
            section,
            body_key,
            file_meta_abs,
            &mut file_table,
            cancel,
            Some(&mut skip_cb),
        )?;
    } else {
        reader.read_section_plaintext_with_progress(
            section,
            body_key,
            file_meta_abs,
            &mut file_table,
            cancel,
            Some(&mut skip_cb),
        )?;
        reader.read_section_plaintext_with_progress(
            section,
            body_key,
            dir_meta_abs,
            &mut dir_table,
            cancel,
            Some(&mut skip_cb),
        )?;
    }

    let file_data_base = romfs_start
        .checked_add(file_data_offset)
        .ok_or_else(|| "Переполнение file_data_offset в RomFS".to_string())?;

    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut total_file_bytes = 0u64;

    if dir_table.len() < 0x18 {
        return Ok(RomFsIndex {
            dirs,
            files,
            total_file_bytes,
        });
    }

    let mut visited_dirs: HashSet<u32> = HashSet::new();
    let mut visited_files: HashSet<u32> = HashSet::new();
    let mut stack: Vec<(u32, PathBuf)> = vec![(0u32, PathBuf::new())];

    while let Some((dir_off, parent_path)) = stack.pop() {
        if let Some(c) = cancel {
            check_cancel(c)?;
        }
        if !visited_dirs.insert(dir_off) {
            return Err("Обнаружен цикл в таблице каталогов RomFS".to_string());
        }
        let d = dir_off as usize;
        if d.checked_add(0x18).is_none_or(|end| end > dir_table.len()) {
            return Err("Выход за пределы таблицы каталогов RomFS".to_string());
        }
        let sibling_off = u32_le(&dir_table, d + 0x04);
        let child_dir_off = u32_le(&dir_table, d + 0x08);
        let child_file_off = u32_le(&dir_table, d + 0x0C);
        let name_len = u32_le(&dir_table, d + 0x14) as usize;
        if d.checked_add(0x18)
            .and_then(|v| v.checked_add(name_len))
            .is_none_or(|end| end > dir_table.len())
        {
            return Err("Повреждена длина имени каталога в RomFS".to_string());
        }

        let name_str = std::str::from_utf8(&dir_table[d + 0x18..d + 0x18 + name_len])
            .map_err(|_| "Некорректная UTF-8 строка имени каталога в RomFS".to_string())?;

        let this_path = if dir_off == 0 && name_str.is_empty() {
            PathBuf::new()
        } else {
            validate_single_component(name_str)?;
            let p = parent_path.join(name_str);
            dirs.push(p.clone());
            p
        };

        // Walk sibling directory (non-root only)
        if dir_off != 0 && sibling_off != ROMFS_ENTRY_EMPTY {
            stack.push((sibling_off, parent_path));
        }
        // Walk child directory
        if child_dir_off != ROMFS_ENTRY_EMPTY {
            stack.push((child_dir_off, this_path.clone()));
        }

        // Walk files in this directory
        let mut f_off = child_file_off;
        while f_off != ROMFS_ENTRY_EMPTY {
            if !visited_files.insert(f_off) {
                return Err("Обнаружен цикл в таблице файлов RomFS".to_string());
            }
            let f = f_off as usize;
            if f.checked_add(0x20).is_none_or(|end| end > file_table.len()) {
                return Err("Выход за пределы таблицы файлов RomFS".to_string());
            }
            let f_sibling = u32_le(&file_table, f + 0x04);
            let data_off = u64_le(&file_table, f + 0x08);
            let data_size = u64_le(&file_table, f + 0x10);
            let fname_len = u32_le(&file_table, f + 0x1C) as usize;
            if f.checked_add(0x20)
                .and_then(|v| v.checked_add(fname_len))
                .is_none_or(|end| end > file_table.len())
            {
                return Err("Повреждена длина имени файла в RomFS".to_string());
            }
            let fname = std::str::from_utf8(&file_table[f + 0x20..f + 0x20 + fname_len])
                .map_err(|_| "Некорректная UTF-8 строка имени файла в RomFS".to_string())?;
            validate_single_component(fname)?;

            let abs_data_off = file_data_base
                .checked_add(data_off)
                .ok_or_else(|| "Переполнение смещения файла в RomFS".to_string())?;
            total_file_bytes = total_file_bytes.saturating_add(data_size);
            files.push(RomFsFileEntry {
                rel_path: this_path.join(fname),
                nca_data_offset: abs_data_off,
                size: data_size,
            });
            f_off = f_sibling;
        }
    }

    // Sort files by ascending NCA byte offset: fast sequential I/O AND single-pass solid NCZ!
    files.sort_by_key(|f| f.nca_data_offset);

    Ok(RomFsIndex {
        dirs,
        files,
        total_file_bytes,
    })
}

fn extract_romfs_from_nca(
    reader: &mut NcaPayloadReader,
    section: &NcaSectionInfo,
    body_key: Result<&[u8; 16], &str>,
    romfs_out_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(), String> {
    fs::create_dir_all(romfs_out_dir)
        .map_err(|e| format!("Не удалось создать папку RomFS: {e}"))?;

    on_progress(0, 1, "Чтение оглавления RomFS...");
    let index = parse_romfs_index(reader, section, body_key, Some(cancel), Some(on_progress))?;

    for rel_dir in &index.dirs {
        check_cancel(cancel)?;
        let full = romfs_out_dir.join(rel_dir);
        fs::create_dir_all(&full)
            .map_err(|e| format!("Не удалось создать каталог {}: {e}", full.display()))?;
    }

    let total_bytes = index.total_file_bytes;
    let mut done_bytes = 0u64;
    let mut last_reported = 0u64;
    let mut buf = vec![0u8; IO_CHUNK_SIZE];

    on_progress(0, total_bytes, "Распаковка RomFS...");

    for entry in &index.files {
        check_cancel(cancel)?;
        let out_path = romfs_out_dir.join(&entry.rel_path);
        if let Some(parent) = out_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Не удалось создать каталог {}: {e}", parent.display()))?;
            }
        }
        let file = File::create(&out_path)
            .map_err(|e| format!("Не удалось создать {}: {e}", out_path.display()))?;
        let mut writer = BufWriter::with_capacity(IO_CHUNK_SIZE, file);

        let mut rem = entry.size;
        let mut pos = entry.nca_data_offset;
        while rem > 0 {
            check_cancel(cancel)?;
            let chunk = (rem as usize).min(buf.len());
            reader.read_section_plaintext(
                section,
                body_key,
                pos,
                &mut buf[..chunk],
                Some(cancel),
            )?;
            writer
                .write_all(&buf[..chunk])
                .map_err(|e| format!("Ошибка записи {}: {e}", out_path.display()))?;
            pos += chunk as u64;
            rem -= chunk as u64;
            done_bytes += chunk as u64;

            if done_bytes.saturating_sub(last_reported) >= 2 * 1024 * 1024 {
                last_reported = done_bytes;
                on_progress(done_bytes, total_bytes, "Распаковка RomFS...");
            }
        }
        writer
            .flush()
            .map_err(|e| format!("Ошибка flush {}: {e}", out_path.display()))?;
    }

    on_progress(total_bytes, total_bytes, "RomFS успешно распакован");
    Ok(())
}

fn select_control_icon_entry(files: &[RomFsFileEntry]) -> Option<&RomFsFileEntry> {
    if let Some(us) = files.iter().find(|f| {
        f.rel_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("icon_AmericanEnglish.dat"))
    }) {
        return Some(us);
    }
    let mut matches: Vec<&RomFsFileEntry> = files
        .iter()
        .filter(|f| {
            f.rel_path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| {
                    let low = n.to_ascii_lowercase();
                    low.starts_with("icon_") && low.ends_with(".dat")
                })
        })
        .collect();
    matches.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    matches.into_iter().next()
}

fn inspect_or_extract_control_icon(
    candidate: &NcaCandidate,
    keys: &KeySet,
    tickets: &HashMap<[u8; 16], TicketInfo>,
    extract_dir: Option<&Path>,
    cancel: Option<&AtomicBool>,
) -> Option<PathBuf> {
    let romfs_sec = candidate.header.sections.iter().find(|s| s.fs_type == 0)?;
    let body_key_res = resolve_nca_body_key(&candidate.header, keys, tickets);
    let body_key_ref = body_key_res.as_ref().map_err(|s| s.as_str());
    let mut reader = NcaPayloadReader::open(
        &candidate.file_path,
        candidate.entry_base,
        candidate.entry_len,
        &candidate.name,
    )
    .ok()?;
    // Guard fallback content_type == 3 (Manual) NCAs against streaming huge Solid NCZ payloads
    if candidate.header.content_type == 3 && reader.is_solid_ncz() {
        let romfs_end = romfs_sec
            .media_start_byte
            .saturating_add(romfs_sec.ivfc_data_rel_offset)
            .saturating_add(romfs_sec.ivfc_data_size);
        let max_span = candidate
            .header
            .nca_size
            .max(candidate.entry_len)
            .max(romfs_end);
        if max_span > MAX_SOLID_MANUAL_NCA_BYTES {
            return None;
        }
    }
    let index = parse_romfs_index(&mut reader, romfs_sec, body_key_ref, cancel, None).ok()?;
    let icon_entry = select_control_icon_entry(&index.files)?;
    if icon_entry.size > MAX_CONTROL_ICON_BYTES {
        return None;
    }
    let icon_name = icon_entry
        .rel_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("icon_AmericanEnglish.dat");

    let Some(out_dir) = extract_dir else {
        // Inspection only: return synthetic sentinel PathBuf indicating icon exists
        return Some(PathBuf::from(icon_name));
    };

    if fs::create_dir_all(out_dir).is_err() {
        return None;
    }
    let out_path = out_dir.join(icon_name);
    let mut data = vec![0u8; icon_entry.size as usize];
    reader
        .read_section_plaintext(
            romfs_sec,
            body_key_ref,
            icon_entry.nca_data_offset,
            &mut data,
            cancel,
        )
        .ok()?;
    fs::write(&out_path, &data).ok()?;
    Some(out_path)
}

// ---------------------------------------------------------------------------
// NCA Candidate Scanning & Selection (NSP / NSZ / XCI / XCZ / Loose NCA)
// ---------------------------------------------------------------------------

struct NcaCandidate {
    file_path: PathBuf,
    name: String,
    entry_base: u64,
    entry_len: u64,
    header: ParsedNcaHeader,
}

struct ScannedNcaBundle {
    program: Option<NcaCandidate>,
    controls: Vec<NcaCandidate>,
    tickets: HashMap<[u8; 16], TicketInfo>,
    largest_entry_bytes: u64,
}

fn scan_nca_entries(
    entries: &[(PathBuf, String, u64, u64)],
    header_key: &[u8; 32],
) -> Result<ScannedNcaBundle, String> {
    let mut tickets: HashMap<[u8; 16], TicketInfo> = HashMap::new();
    let mut programs: Vec<NcaCandidate> = Vec::new();
    let mut controls: Vec<NcaCandidate> = Vec::new();
    let mut largest_entry_bytes = 0u64;

    for (file_path, name, abs_offset, size) in entries {
        largest_entry_bytes = largest_entry_bytes.max(*size);
        let low = name.to_ascii_lowercase();

        if low.ends_with(".tik") && *size >= 0x200 && *size <= 64 * 1024 {
            if let Ok(mut f) = File::open(file_path) {
                let mut buf = vec![0u8; *size as usize];
                if read_exact_at(&mut f, *abs_offset, *size, 0, &mut buf).is_ok() {
                    if let Some(tik) = parse_ticket(&buf) {
                        tickets.insert(tik.rights_id, tik);
                    }
                }
            }
            continue;
        }

        if *size < NCA_HEADER_SIZE as u64 {
            continue;
        }
        let has_nca_ext = low.ends_with(".nca") || low.ends_with(".ncz");
        if !has_nca_ext && *size < NCZ_UNCOMPRESSED_HEADER_SIZE + 8 {
            continue;
        }

        let mut f = File::open(file_path)
            .map_err(|e| format!("Не удалось открыть {}: {e}", file_path.display()))?;
        if !has_nca_ext && !is_ncz_entry(&mut f, *abs_offset, *size, name) {
            continue;
        }
        let mut raw_hdr = [0u8; NCA_HEADER_SIZE];
        if read_exact_at(&mut f, *abs_offset, *size, 0, &mut raw_hdr).is_err() {
            continue;
        }
        let dec_hdr = match decrypt_nca_header(&raw_hdr, header_key) {
            Ok(h) => h,
            Err(_) => continue,
        };
        let parsed = match parse_nca_header_bytes(&dec_hdr) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let cand = NcaCandidate {
            file_path: file_path.clone(),
            name: name.clone(),
            entry_base: *abs_offset,
            entry_len: *size,
            header: parsed,
        };
        match cand.header.content_type {
            0 => programs.push(cand),
            2 | 3 => controls.push(cand), // 2 = real NCA Control, 3 = Manual / fallback probe
            _ => {}
        }
    }

    // Prefer: ACNH base (0x01006F8002326000) non-BKTR > any non-BKTR > ACNH BKTR > any Program
    programs.sort_by_key(|c| {
        let is_acnh_base = c.header.title_id == ACNH_TITLE_ID_SWITCH;
        let is_bktr = c.header.is_bktr_update;
        (
            if is_acnh_base && !is_bktr {
                0u8
            } else if !is_bktr {
                1u8
            } else if is_acnh_base {
                2u8
            } else {
                3u8
            },
            std::cmp::Reverse(c.header.nca_size),
        )
    });
    let program = programs.into_iter().next();

    let chosen_tid = program
        .as_ref()
        .map(|p| p.header.title_id)
        .unwrap_or(ACNH_TITLE_ID_SWITCH);
    controls.sort_by_key(|c| {
        let is_real_control = c.header.content_type == 2;
        let matches_tid = c.header.title_id == chosen_tid
            || c.header.title_id == ACNH_TITLE_ID_SWITCH;
        (
            if is_real_control && matches_tid {
                0u8
            } else if is_real_control {
                1u8
            } else if matches_tid {
                2u8
            } else {
                3u8
            },
            c.name.clone(),
        )
    });

    Ok(ScannedNcaBundle {
        program,
        controls,
        tickets,
        largest_entry_bytes,
    })
}

fn find_control_icon_in_bundle(
    bundle: &ScannedNcaBundle,
    keys: &KeySet,
    extract_dir: Option<&Path>,
    cancel: Option<&AtomicBool>,
) -> Option<PathBuf> {
    for ctrl in &bundle.controls {
        if let Some(p) =
            inspect_or_extract_control_icon(ctrl, keys, &bundle.tickets, extract_dir, cancel)
        {
            return Some(p);
        }
    }
    None
}

fn verify_v100_hashes(
    main_sha256: &str,
    sdk_sha256: &str,
    expected: Option<(&str, &str)>,
) -> Result<(), String> {
    let Some((exp_main, exp_sdk)) = expected else {
        return Ok(());
    };
    let main_ok = main_sha256.eq_ignore_ascii_case(exp_main);
    let sdk_ok = sdk_sha256.eq_ignore_ascii_case(exp_sdk);
    if main_ok && sdk_ok {
        return Ok(());
    }
    let mut reasons = Vec::new();
    if !main_ok {
        reasons.push(format!(
            "SHA-256 файла main не совпадает (получено {main_sha256}, ожидалось {exp_main})"
        ));
    }
    if !sdk_ok {
        reasons.push(format!(
            "SHA-256 файла sdk не совпадает (получено {sdk_sha256}, ожидалось {exp_sdk})"
        ));
    }
    Err(format!(
        "Обнаружена неподдерживаемая версия дампа (требуется базовая Animal Crossing: New Horizons v1.0.0 без обновлений): {}",
        reasons.join("; ")
    ))
}

fn format_inspection_message(
    main_sha256: Option<&str>,
    sdk_sha256: Option<&str>,
    title_id: Option<u64>,
) -> (bool, String) {
    match (main_sha256, sdk_sha256) {
        (Some(m), Some(s)) => {
            let main_ok = m.eq_ignore_ascii_case(EXPECTED_MAIN_SHA256);
            let sdk_ok = s.eq_ignore_ascii_case(EXPECTED_SDK_SHA256);
            if main_ok && sdk_ok {
                (
                    true,
                    "Подтверждён подлинный дамп Animal Crossing: New Horizons v1.0.0 (main + sdk SHA-256 совпали)".to_string(),
                )
            } else {
                let mut parts = Vec::new();
                if let Some(tid) = title_id {
                    if tid != ACNH_TITLE_ID_SWITCH {
                        parts.push(format!("Title ID 0x{tid:016X} ≠ 0x{ACNH_TITLE_ID_SWITCH:016X}"));
                    }
                }
                if !main_ok {
                    parts.push(format!("main SHA-256 не совпадает ({m})"));
                }
                if !sdk_ok {
                    parts.push(format!("sdk SHA-256 не совпадает ({s})"));
                }
                (
                    false,
                    format!(
                        "Неверная версия дампа — требуется базовая Animal Crossing: New Horizons v1.0.0: {}",
                        parts.join("; ")
                    ),
                )
            }
        }
        _ => (
            false,
            "Не удалось вычислить контрольные суммы main/sdk".to_string(),
        ),
    }
}

fn inspect_nca_bundle(
    source_path: &Path,
    detected_format: &str,
    entries: &[(PathBuf, String, u64, u64)],
    prod_keys_path: Option<&Path>,
) -> Result<SwitchSourceInspection, String> {
    let found_keys_path = discover_prod_keys(source_path, prod_keys_path);
    let fallback_size = entries.iter().map(|e| e.3).max().unwrap_or(0);

    let Some(keys_path) = found_keys_path else {
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: detected_format.to_string(),
            needs_prod_keys: true,
            detected_prod_keys_path: None,
            is_valid_v100: false,
            verification_deferred: false,
            has_control_icon: false,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: fallback_size,
            message: "Для расшифровки этого файла Switch требуется prod.keys. Укажите путь к prod.keys.".to_string(),
        });
    };

    let keys = match KeySet::load_from_file(&keys_path) {
        Ok(k) => k,
        Err(e) => {
            return Ok(SwitchSourceInspection {
                source_path: source_path.to_string_lossy().to_string(),
                detected_format: detected_format.to_string(),
                needs_prod_keys: true,
                detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
                is_valid_v100: false,
                verification_deferred: false,
                has_control_icon: false,
                main_sha256: None,
                sdk_sha256: None,
                estimated_romfs_bytes: fallback_size,
                message: e,
            });
        }
    };

    let Some(header_key) = keys.header_key() else {
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: detected_format.to_string(),
            needs_prod_keys: true,
            detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
            is_valid_v100: false,
            verification_deferred: false,
            has_control_icon: false,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: fallback_size,
            message: "В файле prod.keys отсутствует header_key".to_string(),
        });
    };

    let bundle = scan_nca_entries(entries, &header_key)?;
    let Some(program) = &bundle.program else {
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: detected_format.to_string(),
            needs_prod_keys: true,
            detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
            is_valid_v100: false,
            verification_deferred: false,
            has_control_icon: false,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: bundle.largest_entry_bytes,
            message: "Не найден Program NCA (возможно, файл является DLC/обновлением или неверные prod.keys)".to_string(),
        });
    };

    if program.header.is_bktr_update || program.header.title_id == ACNH_UPDATE_TITLE_ID_SWITCH {
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: detected_format.to_string(),
            needs_prod_keys: true,
            detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
            is_valid_v100: false,
            verification_deferred: false,
            has_control_icon: false,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: 0,
            message: "Обнаружен NCA обновления (BKTR / AesCtrEx) — требуется базовый дамп Animal Crossing: New Horizons v1.0.0 без обновлений.".to_string(),
        });
    }

    let estimated_romfs_bytes = program
        .header
        .sections
        .iter()
        .find(|s| s.fs_type == 0)
        .map(|s| {
            if s.ivfc_data_size > 0 {
                s.ivfc_data_size
            } else {
                s.media_end_byte.saturating_sub(s.media_start_byte)
            }
        })
        .unwrap_or(0);

    let has_control_icon = find_control_icon_in_bundle(&bundle, &keys, None, None).is_some();

    let body_key_res = resolve_nca_body_key(&program.header, &keys, &bundle.tickets);
    let body_key_ref = body_key_res.as_ref().map_err(|s| s.as_str());
    let mut reader = NcaPayloadReader::open(
        &program.file_path,
        program.entry_base,
        program.entry_len,
        &program.name,
    )?;

    // For solid NCZ, enforce per-candidate prefix limit inside find_exefs_section so a small Logo
    // PFS0 before a 6 GB RomFS cannot bypass the guard and stream gigabytes during quick inspect.
    let max_solid_end = reader.is_solid_ncz().then_some(MAX_SOLID_INSPECT_PREFIX_BYTES);
    let (exefs_sec, mut exefs_entries) =
        match find_exefs_section(&mut reader, &program.header, body_key_ref, None, max_solid_end) {
            Ok(v) => v,
            Err(FindExeFsError::DeferredSolidLimit) => {
                return Ok(SwitchSourceInspection {
                    source_path: source_path.to_string_lossy().to_string(),
                    detected_format: detected_format.to_string(),
                    needs_prod_keys: true,
                    detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
                    is_valid_v100: false,
                    verification_deferred: true,
                    has_control_icon,
                    main_sha256: None,
                    sdk_sha256: None,
                    estimated_romfs_bytes,
                    message: "Обнаружен потоковый NSZ/XCZ; проверка main/sdk будет выполнена при распаковке.".to_string(),
                });
            }
            Err(FindExeFsError::Message(e)) => {
                return Ok(SwitchSourceInspection {
                    source_path: source_path.to_string_lossy().to_string(),
                    detected_format: detected_format.to_string(),
                    needs_prod_keys: true,
                    detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
                    is_valid_v100: false,
                    verification_deferred: false,
                    has_control_icon,
                    main_sha256: None,
                    sdk_sha256: None,
                    estimated_romfs_bytes,
                    message: e,
                });
            }
        };

    // Guard against malformed headers where pfs0_size == 0 masked large solid main/sdk ranges
    if let Some(limit) = max_solid_end {
        let max_entry_end = exefs_entries
            .iter()
            .filter(|e| e.name == "main" || e.name == "sdk")
            .map(|e| e.nca_offset.saturating_add(e.size))
            .max()
            .unwrap_or(0);
        if max_entry_end > limit {
            return Ok(SwitchSourceInspection {
                source_path: source_path.to_string_lossy().to_string(),
                detected_format: detected_format.to_string(),
                needs_prod_keys: true,
                detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
                is_valid_v100: false,
                verification_deferred: true,
                has_control_icon,
                main_sha256: None,
                sdk_sha256: None,
                estimated_romfs_bytes,
                message: "Обнаружен потоковый NSZ/XCZ; проверка main/sdk будет выполнена при распаковке.".to_string(),
            });
        }
    }

    // Sort main and sdk by ascending NCA offset so solid NCZ streams sequentially!
    exefs_entries.sort_by_key(|e| e.nca_offset);
    let mut main_sha256 = None;
    let mut sdk_sha256 = None;
    for entry in &exefs_entries {
        if entry.name == "main" {
            main_sha256 = Some(hash_section_range(
                &mut reader,
                exefs_sec,
                body_key_ref,
                entry.nca_offset,
                entry.size,
                None,
            )?);
        } else if entry.name == "sdk" {
            sdk_sha256 = Some(hash_section_range(
                &mut reader,
                exefs_sec,
                body_key_ref,
                entry.nca_offset,
                entry.size,
                None,
            )?);
        }
    }

    let (is_valid_v100, message) = format_inspection_message(
        main_sha256.as_deref(),
        sdk_sha256.as_deref(),
        Some(program.header.title_id),
    );

    Ok(SwitchSourceInspection {
        source_path: source_path.to_string_lossy().to_string(),
        detected_format: detected_format.to_string(),
        needs_prod_keys: true,
        detected_prod_keys_path: Some(keys_path.to_string_lossy().to_string()),
        is_valid_v100,
        verification_deferred: false,
        has_control_icon,
        main_sha256,
        sdk_sha256,
        estimated_romfs_bytes,
        message,
    })
}

fn extract_nca_bundle(
    source_path: &Path,
    entries: &[(PathBuf, String, u64, u64)],
    prod_keys_path: Option<&Path>,
    out_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
    expected_hashes: Option<(&str, &str)>,
) -> Result<ExtractedSwitchDump, String> {
    check_cancel(cancel)?;
    let keys_path = discover_prod_keys(source_path, prod_keys_path).ok_or_else(|| {
        "Файл prod.keys не найден. Укажите путь к prod.keys для расшифровки дампа Switch."
            .to_string()
    })?;
    let keys = KeySet::load_from_file(&keys_path)?;
    let header_key = keys
        .header_key()
        .ok_or_else(|| "В файле prod.keys отсутствует header_key".to_string())?;

    on_progress(0, 1, "Сканирование NCA-заголовков...");
    let bundle = scan_nca_entries(entries, &header_key)?;
    let program = bundle
        .program
        .as_ref()
        .ok_or_else(|| "В выбранном источнике не найден Program NCA".to_string())?;

    if program.header.is_bktr_update || program.header.title_id == ACNH_UPDATE_TITLE_ID_SWITCH {
        return Err(
            "Обнаружен NCA обновления (BKTR / AesCtrEx) — требуется базовый дамп Animal Crossing: New Horizons v1.0.0 без обновлений."
                .to_string(),
        );
    }

    let romfs_sec = program
        .header
        .sections
        .iter()
        .find(|s| s.fs_type == 0)
        .ok_or_else(|| "В Program NCA отсутствует секция RomFS".to_string())?;

    let body_key_res = resolve_nca_body_key(&program.header, &keys, &bundle.tickets);
    let body_key_ref = body_key_res.as_ref().map_err(|s| s.as_str());
    let mut reader = NcaPayloadReader::open(
        &program.file_path,
        program.entry_base,
        program.entry_len,
        &program.name,
    )?;

    let (exefs_sec, exefs_entries) =
        find_exefs_section(&mut reader, &program.header, body_key_ref, Some(cancel), None)
            .map_err(|e| match e {
                FindExeFsError::Message(msg) => msg,
                FindExeFsError::DeferredSolidLimit => {
                    "В Program NCA не найдена секция ExeFS с файлами main и sdk".to_string()
                }
            })?;

    // Extract into an isolated staging dir inside out_dir guarded by TempDirGuard, then swap
    // atomically into out_dir/{exefs,romfs,control} after hashes & RomFS succeed so cancelled or
    // failed runs never leave stale files behind.
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("Не удалось создать {}: {e}", out_dir.display()))?;
    let stage_dir = out_dir.join("_nca_stage");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Не удалось создать временную папку распаковки: {e}"))?;
    let _stage_guard = TempDirGuard::new(stage_dir.clone());

    let stage_exefs = stage_dir.join("exefs");
    let stage_romfs = stage_dir.join("romfs");
    let stage_control = stage_dir.join("control");

    let (main_sha256, sdk_sha256) = extract_exefs_from_nca(
        &mut reader,
        exefs_sec,
        exefs_entries,
        body_key_ref,
        &stage_exefs,
        cancel,
        on_progress,
    )?;

    // Fail fast BEFORE spending time extracting 6.3 GB RomFS if hashes do not match v1.0.0!
    verify_v100_hashes(&main_sha256, &sdk_sha256, expected_hashes)?;

    extract_romfs_from_nca(
        &mut reader,
        romfs_sec,
        body_key_ref,
        &stage_romfs,
        cancel,
        on_progress,
    )?;

    let staged_icon_path =
        find_control_icon_in_bundle(&bundle, &keys, Some(&stage_control), Some(cancel));

    check_cancel(cancel)?;

    let exefs_dir = out_dir.join("exefs");
    let romfs_dir = out_dir.join("romfs");
    let control_dir = out_dir.join("control");

    if exefs_dir.exists() {
        fs::remove_dir_all(&exefs_dir)
            .map_err(|e| format!("Не удалось очистить старую папку exefs: {e}"))?;
    }
    if romfs_dir.exists() {
        fs::remove_dir_all(&romfs_dir)
            .map_err(|e| format!("Не удалось очистить старую папку romfs: {e}"))?;
    }
    if control_dir.exists() {
        fs::remove_dir_all(&control_dir)
            .map_err(|e| format!("Не удалось очистить старую папку control: {e}"))?;
    }

    fs::rename(&stage_exefs, &exefs_dir)
        .map_err(|e| format!("Не удалось переместить exefs: {e}"))?;
    fs::rename(&stage_romfs, &romfs_dir)
        .map_err(|e| format!("Не удалось переместить romfs: {e}"))?;

    let control_icon_path = if let Some(staged_icon) = staged_icon_path {
        fs::rename(&stage_control, &control_dir)
            .map_err(|e| format!("Не удалось переместить control: {e}"))?;
        staged_icon
            .file_name()
            .map(|fname| control_dir.join(fname))
    } else {
        None
    };

    Ok(ExtractedSwitchDump {
        exefs_dir,
        romfs_dir,
        control_icon_path,
        main_sha256,
        sdk_sha256,
    })
}

// ---------------------------------------------------------------------------
// Unpacked Folder Detection & Inspection
// ---------------------------------------------------------------------------

struct UnpackedFolderLayout {
    exefs_dir: PathBuf,
    romfs_dir: PathBuf,
    main_path: PathBuf,
    sdk_path: PathBuf,
    control_icon_path: Option<PathBuf>,
}

fn find_child_ci(dir: &Path, target_lower: &str, want_dir: bool) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(s) = name.to_str() {
            if s.eq_ignore_ascii_case(target_lower) {
                let p = entry.path();
                if (want_dir && p.is_dir()) || (!want_dir && p.is_file()) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_icon_in_dir(dir: &Path) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let mut fallback: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("icon_AmericanEnglish.dat") {
            return Some(p);
        }
        let low = name.to_ascii_lowercase();
        if low.starts_with("icon_") && low.ends_with(".dat") {
            fallback.push(p);
        }
    }
    fallback.sort();
    fallback.into_iter().next()
}

fn find_control_icon_near_folder(
    dump_dir: &Path,
    root: &Path,
    exefs_dir: &Path,
    search_parent: bool,
) -> Option<PathBuf> {
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    let bases: Vec<&Path> = if dump_dir == root {
        vec![dump_dir]
    } else {
        vec![dump_dir, root]
    };

    for base in &bases {
        if let Some(ctrl) = find_child_ci(base, "control", true) {
            search_dirs.push(ctrl.clone());
            if let Some(r) = find_child_ci(&ctrl, "romfs", true) {
                search_dirs.push(r);
            }
            if let Some(z) = find_child_ci(&ctrl, "0", true) {
                search_dirs.push(z);
            }
            if let Some(o) = find_child_ci(&ctrl, "1", true) {
                search_dirs.push(o);
            }
        }
        if let Some(z) = find_child_ci(base, "0", true) {
            if z != exefs_dir {
                search_dirs.push(z);
            }
        }
        search_dirs.push(base.to_path_buf());
    }
    if search_parent {
        if let Some(parent) = root.parent() {
            if let Some(ctrl) = find_child_ci(parent, "control", true) {
                search_dirs.push(ctrl.clone());
                if let Some(r) = find_child_ci(&ctrl, "romfs", true) {
                    search_dirs.push(r);
                }
            }
        }
    }

    for d in search_dirs {
        if let Some(icon) = find_icon_in_dir(&d) {
            return Some(icon);
        }
    }
    None
}

fn check_unpacked_at_dir(
    dir: &Path,
    root: &Path,
    search_parent: bool,
) -> Option<UnpackedFolderLayout> {
    // Pattern 1: exefs/{main, sdk} + romfs/
    if let (Some(exefs_dir), Some(romfs_dir)) = (
        find_child_ci(dir, "exefs", true),
        find_child_ci(dir, "romfs", true),
    ) {
        if let (Some(main_path), Some(sdk_path)) = (
            find_child_ci(&exefs_dir, "main", false),
            find_child_ci(&exefs_dir, "sdk", false),
        ) {
            let control_icon_path =
                find_control_icon_near_folder(dir, root, &exefs_dir, search_parent);
            return Some(UnpackedFolderLayout {
                exefs_dir,
                romfs_dir,
                main_path,
                sdk_path,
                control_icon_path,
            });
        }
    }

    // Pattern 2: nxdumptool / Atmosphere / hactool `0/` (main+sdk) + `1/` (RomFS)
    if let (Some(dir0), Some(dir1)) = (find_child_ci(dir, "0", true), find_child_ci(dir, "1", true))
    {
        if let (Some(main_path), Some(sdk_path)) = (
            find_child_ci(&dir0, "main", false),
            find_child_ci(&dir0, "sdk", false),
        ) {
            let control_icon_path = find_control_icon_near_folder(dir, root, &dir0, search_parent);
            return Some(UnpackedFolderLayout {
                exefs_dir: dir0,
                romfs_dir: dir1,
                main_path,
                sdk_path,
                control_icon_path,
            });
        }
    }

    None
}

fn find_unpacked_dump_in_dir(root: &Path, search_parent: bool) -> Option<UnpackedFolderLayout> {
    if !root.is_dir() {
        return None;
    }
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((root.to_path_buf(), 0));
    while let Some((dir, depth)) = queue.pop_front() {
        if let Some(layout) = check_unpacked_at_dir(&dir, root, search_parent) {
            return Some(layout);
        }
        if depth >= MAX_DIR_SEARCH_DEPTH {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        let mut subdirs: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|ft| ft.is_dir() && !ft.is_symlink()))
            .map(|e| e.path())
            .collect();
        subdirs.sort();
        for sd in subdirs {
            queue.push_back((sd, depth + 1));
        }
    }
    None
}

fn sum_dir_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((cur, depth)) = stack.pop() {
        if depth > 32 {
            continue;
        }
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push((entry.path(), depth + 1));
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }
    total
}

fn collect_nca_entries_shallow(d: &Path, results: &mut Vec<(PathBuf, String, u64, u64)>) {
    if let Ok(rd) = fs::read_dir(d) {
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let low = name.to_ascii_lowercase();
            if low.ends_with(".nca") || low.ends_with(".ncz") || low.ends_with(".tik") {
                if let Ok(meta) = p.metadata() {
                    results.push((p.clone(), name.to_string(), 0, meta.len()));
                }
            }
        }
    }
}

fn collect_loose_nca_entries_in_dir(dir: &Path) -> Vec<(PathBuf, String, u64, u64)> {
    let mut results = Vec::new();
    if !dir.is_dir() {
        return results;
    }
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((dir.to_path_buf(), 0));
    while let Some((cur, depth)) = queue.pop_front() {
        collect_nca_entries_shallow(&cur, &mut results);
        if depth >= MAX_DIR_SEARCH_DEPTH {
            continue;
        }
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        let mut subdirs: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|ft| ft.is_dir() && !ft.is_symlink()))
            .map(|e| e.path())
            .collect();
        subdirs.sort();
        for sd in subdirs {
            queue.push_back((sd, depth + 1));
        }
    }
    results.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    results
}

fn collect_single_nca_with_sibling_tickets(file_path: &Path) -> Vec<(PathBuf, String, u64, u64)> {
    let mut entries = Vec::new();
    if let Ok(meta) = file_path.metadata() {
        let name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("program.nca")
            .to_string();
        entries.push((file_path.to_path_buf(), name, 0, meta.len()));
    }
    if let Some(parent) = file_path.parent() {
        if let Ok(rd) = fs::read_dir(parent) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if name.to_ascii_lowercase().ends_with(".tik") {
                            if let Ok(meta) = p.metadata() {
                                entries.push((p.clone(), name.to_string(), 0, meta.len()));
                            }
                        }
                    }
                }
            }
        }
    }
    entries
}

// ---------------------------------------------------------------------------
// Format Detection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetectedFormat {
    Folder,
    Nsp,
    Nsz,
    Xci,
    Xcz,
    NcaFile,
    NcaDir,
    Zip,
    SevenZ,
    Unknown,
}

impl DetectedFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Nsp => "nsp",
            Self::Nsz => "nsz",
            Self::Xci => "xci",
            Self::Xcz => "xcz",
            Self::NcaFile | Self::NcaDir => "nca",
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::Unknown => "unknown",
        }
    }
}

fn detect_source_format(source_path: &Path) -> Result<DetectedFormat, String> {
    if !source_path.exists() {
        return Err(format!("Путь не найден: {}", source_path.display()));
    }
    if source_path.is_dir() {
        if find_unpacked_dump_in_dir(source_path, true).is_some() {
            return Ok(DetectedFormat::Folder);
        }
        let nca_entries = collect_loose_nca_entries_in_dir(source_path);
        let has_nca = nca_entries.iter().any(|(_, n, _, _)| {
            let low = n.to_ascii_lowercase();
            low.ends_with(".nca") || low.ends_with(".ncz")
        });
        if has_nca {
            return Ok(DetectedFormat::NcaDir);
        }
        return Ok(DetectedFormat::Unknown);
    }

    let meta = fs::metadata(source_path)
        .map_err(|e| format!("Не удалось получить метаданные {}: {e}", source_path.display()))?;
    let file_len = meta.len();
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut file = File::open(source_path)
        .map_err(|e| format!("Не удалось открыть {}: {e}", source_path.display()))?;
    let mut head = [0u8; 8];
    let head_read = file.read(&mut head).unwrap_or(0);

    // ZIP magic
    if (head_read >= 4 && (&head[0..4] == b"PK\x03\x04" || &head[0..4] == b"PK\x05\x06"))
        || ext == "zip"
    {
        return Ok(DetectedFormat::Zip);
    }
    // 7z magic
    if (head_read >= 6 && head[0..6] == [b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]) || ext == "7z" {
        return Ok(DetectedFormat::SevenZ);
    }
    // PFS0 -> NSP or NSZ
    if head_read >= 4 && &head[0..4] == b"PFS0" {
        let is_nsz = ext == "nsz"
            || parse_pfs0_at(&mut file, 0, file_len)
                .ok()
                .is_some_and(|ents| {
                    ents.iter()
                        .any(|e| e.name.to_ascii_lowercase().ends_with(".ncz"))
                });
        return Ok(if is_nsz {
            DetectedFormat::Nsz
        } else {
            DetectedFormat::Nsp
        });
    }
    // XCI / XCZ
    if find_xci_head_offset(&mut file, 0, file_len).is_some() {
        let is_xcz = ext == "xcz"
            || parse_xci_secure_entries(&mut file, 0, file_len)
                .ok()
                .is_some_and(|ents| {
                    ents.iter()
                        .any(|e| e.name.to_ascii_lowercase().ends_with(".ncz"))
                });
        return Ok(if is_xcz {
            DetectedFormat::Xcz
        } else {
            DetectedFormat::Xci
        });
    }
    // Loose NCA / NCZ
    if ext == "nca"
        || ext == "ncz"
        || is_ncz_entry(&mut file, 0, file_len, "")
    {
        return Ok(DetectedFormat::NcaFile);
    }
    // Extension fallback for truncated/unusual NSP/XCI
    match ext.as_str() {
        "nsp" => Ok(DetectedFormat::Nsp),
        "nsz" => Ok(DetectedFormat::Nsz),
        "xci" => Ok(DetectedFormat::Xci),
        "xcz" => Ok(DetectedFormat::Xcz),
        _ => Ok(DetectedFormat::Unknown),
    }
}

// ---------------------------------------------------------------------------
// Archive Inspection & Extraction (.zip / .7z) with Zip-Slip Protection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ArchiveEntrySummary {
    raw_name: String,
    rel_path: PathBuf,
    size: u64,
    is_dir: bool,
}

struct ArchiveContentHint {
    unpacked_main: Option<String>,
    unpacked_sdk: Option<String>,
    romfs_bytes: u64,
    has_control_icon: bool,
    inner_container_raw_name: Option<String>,
    inner_container_size: u64,
    has_nca: bool,
}

fn analyze_archive_entries(entries: &[ArchiveEntrySummary]) -> ArchiveContentHint {
    let mut exefs_candidates: HashMap<PathBuf, (Option<String>, Option<String>)> = HashMap::new();
    let mut exefs_dir_order: Vec<PathBuf> = Vec::new();
    let mut has_control_icon = false;
    let mut inner_container: Option<(String, u64)> = None;
    let mut has_nca = false;
    let mut nca_total_size = 0u64;

    for e in entries {
        if e.is_dir {
            continue;
        }
        let fname = e
            .rel_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let low = fname.to_ascii_lowercase();
        if low == "icon_americanenglish.dat" || (low.starts_with("icon_") && low.ends_with(".dat"))
        {
            has_control_icon = true;
        }
        if (low.ends_with(".nsp")
            || low.ends_with(".xci")
            || low.ends_with(".nsz")
            || low.ends_with(".xcz"))
            && inner_container
                .as_ref()
                .is_none_or(|(_, prev_sz)| e.size > *prev_sz)
        {
            inner_container = Some((e.raw_name.clone(), e.size));
        }
        if low.ends_with(".nca") || low.ends_with(".ncz") {
            has_nca = true;
            nca_total_size = nca_total_size.saturating_add(e.size);
        }
        if let Some(parent) = e.rel_path.parent() {
            let parent_name = parent
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if (parent_name == "exefs" || parent_name == "0") && (low == "main" || low == "sdk") {
                let dir_buf = parent.to_path_buf();
                let slot = exefs_candidates.entry(dir_buf.clone()).or_insert_with(|| {
                    exefs_dir_order.push(dir_buf);
                    (None, None)
                });
                if low == "main" && slot.0.is_none() {
                    slot.0 = Some(e.raw_name.clone());
                } else if low == "sdk" && slot.1.is_none() {
                    slot.1 = Some(e.raw_name.clone());
                }
            }
        }
    }

    let mut unpacked_main = None;
    let mut unpacked_sdk = None;
    let mut romfs_bytes = 0u64;

    for exefs_dir in exefs_dir_order {
        let Some((Some(m_raw), Some(s_raw))) = exefs_candidates.get(&exefs_dir) else {
            continue;
        };
        let dump_parent = exefs_dir.parent().map(Path::to_path_buf).unwrap_or_default();
        let exefs_is_zero = exefs_dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "0");
        let expected_romfs_dir = if exefs_is_zero { "1" } else { "romfs" };

        let mut found_romfs_dir = false;
        let mut dir_romfs_bytes = 0u64;
        for e in entries {
            if let Ok(rest) = e.rel_path.strip_prefix(&dump_parent) {
                if let Some(first) = rest.components().next() {
                    if first
                        .as_os_str()
                        .to_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(expected_romfs_dir))
                        && (e.is_dir || rest.components().count() >= 2)
                    {
                        found_romfs_dir = true;
                        if !e.is_dir {
                            dir_romfs_bytes = dir_romfs_bytes.saturating_add(e.size);
                        }
                    }
                }
            }
        }
        if found_romfs_dir {
            unpacked_main = Some(m_raw.clone());
            unpacked_sdk = Some(s_raw.clone());
            romfs_bytes = dir_romfs_bytes;
            break;
        }
    }

    let (inner_container_raw_name, inner_container_size) = match inner_container {
        Some((n, sz)) => (Some(n), sz),
        None => (None, if has_nca { nca_total_size } else { 0 }),
    };

    ArchiveContentHint {
        unpacked_main,
        unpacked_sdk,
        romfs_bytes,
        has_control_icon,
        inner_container_raw_name,
        inner_container_size,
        has_nca,
    }
}

fn inspect_zip_source(
    source_path: &Path,
    prod_keys_path: Option<&Path>,
) -> Result<SwitchSourceInspection, String> {
    let archive_file_size = fs::metadata(source_path).map(|m| m.len()).unwrap_or(0);
    let file = File::open(source_path)
        .map_err(|e| format!("Не удалось открыть ZIP {}: {e}", source_path.display()))?;
    let mut zip =
        ZipArchive::new(file).map_err(|e| format!("Повреждённый ZIP-архив: {e}"))?;

    let mut summaries = Vec::with_capacity(zip.len());
    let mut total_uncompressed_bytes = 0u64;
    for i in 0..zip.len() {
        let entry = zip
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения записи ZIP #{i}: {e}"))?;
        let raw_name = entry.name().to_string();
        let is_dir = entry.is_dir();
        let size = entry.size();
        if !is_dir {
            total_uncompressed_bytes = total_uncompressed_bytes.saturating_add(size);
        }
        if let Some(rel_path) = sanitize_archive_rel_path(&raw_name)? {
            summaries.push(ArchiveEntrySummary {
                raw_name,
                rel_path,
                size,
                is_dir,
            });
        }
    }

    let hint = analyze_archive_entries(&summaries);

    // Case 1: ZIP contains unpacked exefs/ + romfs/ -> hash main + sdk directly from ZIP!
    if let (Some(main_raw), Some(sdk_raw)) = (&hint.unpacked_main, &hint.unpacked_sdk) {
        let main_sha = {
            let f = zip
                .by_name(main_raw)
                .map_err(|e| format!("Не удалось открыть {main_raw} в ZIP: {e}"))?;
            sha256_reader(f, None)?
        };
        let sdk_sha = {
            let f = zip
                .by_name(sdk_raw)
                .map_err(|e| format!("Не удалось открыть {sdk_raw} в ZIP: {e}"))?;
            sha256_reader(f, None)?
        };
        let (is_valid_v100, message) =
            format_inspection_message(Some(&main_sha), Some(&sdk_sha), None);
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: "zip".to_string(),
            needs_prod_keys: false,
            detected_prod_keys_path: None,
            is_valid_v100,
            verification_deferred: false,
            has_control_icon: hint.has_control_icon,
            main_sha256: Some(main_sha),
            sdk_sha256: Some(sdk_sha),
            estimated_romfs_bytes: hint.romfs_bytes,
            message,
        });
    }

    // Case 2: ZIP contains NSP/XCI/NSZ/XCZ or NCA
    if hint.inner_container_raw_name.is_some() || hint.has_nca {
        // Fast path A: Stored (uncompressed) inner NSP/XCI/NSZ/XCZ -> inspect directly in-place!
        if let Some(inner_name) = &hint.inner_container_raw_name {
            let stored_slice = {
                let entry = zip
                    .by_name(inner_name)
                    .map_err(|e| format!("Не удалось открыть {inner_name} в ZIP: {e}"))?;
                if entry.compression() == CompressionMethod::Stored {
                    Some((entry.data_start(), entry.size()))
                } else {
                    None
                }
            };
            if let Some((data_start, size)) = stored_slice {
                let mut f = File::open(source_path)
                    .map_err(|e| format!("Не удалось открыть {}: {e}", source_path.display()))?;
                let inner_entries = parse_container_entries_at(
                    source_path,
                    &mut f,
                    data_start,
                    size,
                    inner_name,
                )?;
                let mut insp =
                    inspect_nca_bundle(source_path, "zip", &inner_entries, prod_keys_path)?;
                insp.detected_format = "zip".to_string();
                return Ok(insp);
            }
        }

        // Fast path B: small compressed ZIP (compressed AND uncompressed <= 64 MB) -> unpack to TempDir and inspect accurately
        if archive_file_size <= MAX_ARCHIVE_INLINE_INSPECT_BYTES
            && total_uncompressed_bytes <= MAX_ARCHIVE_INLINE_INSPECT_BYTES
        {
            let tmp = tempfile::tempdir()
                .map_err(|e| format!("Не удалось создать временную папку: {e}"))?;
            let cancel = AtomicBool::new(false);
            extract_zip_safe(source_path, tmp.path(), &cancel, &mut |_, _, _| {})?;
            if let Some(inner_target) = find_extracted_switch_target(tmp.path()) {
                let eff_keys = prod_keys_path
                    .map(Path::to_path_buf)
                    .or_else(|| discover_prod_keys(source_path, None))
                    .or_else(|| discover_prod_keys(&inner_target, None));
                let mut insp = inspect_switch_source(&inner_target, eff_keys.as_deref())?;
                insp.source_path = source_path.to_string_lossy().to_string();
                insp.detected_format = "zip".to_string();
                return Ok(insp);
            }
        }

        let found_keys = discover_prod_keys(source_path, prod_keys_path);
        let found_keys_str = found_keys.as_ref().map(|p| p.to_string_lossy().to_string());
        let msg = if found_keys.is_none() {
            "В ZIP-архиве обнаружен образ Switch; для расшифровки требуется prod.keys.".to_string()
        } else {
            "В ZIP-архиве обнаружен сжатый образ Switch; проверка SHA-256 будет выполнена при распаковке.".to_string()
        };
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: "zip".to_string(),
            needs_prod_keys: true,
            detected_prod_keys_path: found_keys_str,
            is_valid_v100: false,
            verification_deferred: found_keys.is_some(),
            has_control_icon: hint.has_control_icon,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: hint.inner_container_size,
            message: msg,
        });
    }

    Ok(SwitchSourceInspection {
        source_path: source_path.to_string_lossy().to_string(),
        detected_format: "zip".to_string(),
        needs_prod_keys: false,
        detected_prod_keys_path: None,
        is_valid_v100: false,
        verification_deferred: false,
        has_control_icon: false,
        main_sha256: None,
        sdk_sha256: None,
        estimated_romfs_bytes: 0,
        message: "В ZIP-архиве не найден дамп Switch (NSP/XCI/NSZ/XCZ/NCA или exefs+romfs)."
            .to_string(),
    })
}

fn inspect_7z_source(
    source_path: &Path,
    prod_keys_path: Option<&Path>,
) -> Result<SwitchSourceInspection, String> {
    let archive_file_size = fs::metadata(source_path).map(|m| m.len()).unwrap_or(0);
    let reader = SevenZReader::open(source_path, Password::empty())
        .map_err(|e| format!("Не удалось открыть 7z-архив: {e}"))?;

    let mut summaries = Vec::with_capacity(reader.archive().files.len());
    let mut total_uncompressed_bytes = 0u64;
    for entry in &reader.archive().files {
        let raw_name = entry.name().to_string();
        let is_dir = entry.is_directory();
        let size = entry.size();
        if !is_dir {
            total_uncompressed_bytes = total_uncompressed_bytes.saturating_add(size);
        }
        if let Some(rel_path) = sanitize_archive_rel_path(&raw_name)? {
            summaries.push(ArchiveEntrySummary {
                raw_name,
                rel_path,
                size,
                is_dir,
            });
        }
    }
    drop(reader);

    let hint = analyze_archive_entries(&summaries);

    if archive_file_size <= MAX_ARCHIVE_INLINE_INSPECT_BYTES
        && total_uncompressed_bytes <= MAX_ARCHIVE_INLINE_INSPECT_BYTES
        && (hint.unpacked_main.is_some()
            || hint.inner_container_raw_name.is_some()
            || hint.has_nca)
    {
        let tmp = tempfile::tempdir()
            .map_err(|e| format!("Не удалось создать временную папку: {e}"))?;
        let cancel = AtomicBool::new(false);
        extract_7z_safe(source_path, tmp.path(), &cancel, &mut |_, _, _| {})?;
        if let Some(inner_target) = find_extracted_switch_target(tmp.path()) {
            let eff_keys = prod_keys_path
                .map(Path::to_path_buf)
                .or_else(|| discover_prod_keys(source_path, None))
                .or_else(|| discover_prod_keys(&inner_target, None));
            let mut insp = inspect_switch_source(&inner_target, eff_keys.as_deref())?;
            insp.source_path = source_path.to_string_lossy().to_string();
            insp.detected_format = "7z".to_string();
            return Ok(insp);
        }
    }

    if hint.unpacked_main.is_some() && hint.unpacked_sdk.is_some() {
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: "7z".to_string(),
            needs_prod_keys: false,
            detected_prod_keys_path: None,
            is_valid_v100: false,
            verification_deferred: true,
            has_control_icon: hint.has_control_icon,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: hint.romfs_bytes,
            message: "В 7z-архиве найден распакованный дамп exefs+romfs; проверка SHA-256 будет выполнена при распаковке.".to_string(),
        });
    }

    if hint.inner_container_raw_name.is_some() || hint.has_nca {
        let found_keys = discover_prod_keys(source_path, prod_keys_path);
        let found_keys_str = found_keys.as_ref().map(|p| p.to_string_lossy().to_string());
        let msg = if found_keys.is_none() {
            "В 7z-архиве обнаружен образ Switch; для расшифровки требуется prod.keys.".to_string()
        } else {
            "В 7z-архиве обнаружен образ Switch; проверка SHA-256 будет выполнена при распаковке."
                .to_string()
        };
        return Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: "7z".to_string(),
            needs_prod_keys: true,
            detected_prod_keys_path: found_keys_str,
            is_valid_v100: false,
            verification_deferred: found_keys.is_some(),
            has_control_icon: hint.has_control_icon,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: hint.inner_container_size,
            message: msg,
        });
    }

    Ok(SwitchSourceInspection {
        source_path: source_path.to_string_lossy().to_string(),
        detected_format: "7z".to_string(),
        needs_prod_keys: false,
        detected_prod_keys_path: None,
        is_valid_v100: false,
        verification_deferred: false,
        has_control_icon: false,
        main_sha256: None,
        sdk_sha256: None,
        estimated_romfs_bytes: 0,
        message: "В 7z-архиве не найден дамп Switch (NSP/XCI/NSZ/XCZ/NCA или exefs+romfs)."
            .to_string(),
    })
}

fn extract_zip_safe(
    zip_path: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(), String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Не удалось создать папку распаковки: {e}"))?;
    let file = File::open(zip_path)
        .map_err(|e| format!("Не удалось открыть ZIP {}: {e}", zip_path.display()))?;
    let mut zip = ZipArchive::new(file).map_err(|e| format!("Повреждённый ZIP-архив: {e}"))?;

    let mut total_bytes = 0u64;
    for i in 0..zip.len() {
        let entry = zip
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения заголовка ZIP #{i}: {e}"))?;
        let _ = sanitize_archive_rel_path(entry.name())?;
        if !entry.is_dir() {
            total_bytes = total_bytes.saturating_add(entry.size());
        }
    }

    let mut done = 0u64;
    let mut last_reported = 0u64;
    let mut buf = vec![0u8; IO_CHUNK_SIZE];
    on_progress(0, total_bytes, "Распаковка ZIP-архива...");

    for i in 0..zip.len() {
        check_cancel(cancel)?;
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения записи ZIP #{i}: {e}"))?;
        let Some(rel) = sanitize_archive_rel_path(entry.name())? else {
            continue;
        };
        let out_path = dest_dir.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Не удалось создать каталог {}: {e}", out_path.display()))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать каталог {}: {e}", parent.display()))?;
        }
        let out_file = File::create(&out_path)
            .map_err(|e| format!("Не удалось создать {}: {e}", out_path.display()))?;
        let mut writer = BufWriter::with_capacity(IO_CHUNK_SIZE, out_file);
        loop {
            check_cancel(cancel)?;
            let n = entry
                .read(&mut buf)
                .map_err(|e| format!("Ошибка чтения данных из ZIP: {e}"))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| format!("Ошибка записи {}: {e}", out_path.display()))?;
            done = done.saturating_add(n as u64);
            if done.saturating_sub(last_reported) >= 2 * 1024 * 1024 {
                last_reported = done;
                on_progress(done, total_bytes, "Распаковка ZIP-архива...");
            }
        }
        writer
            .flush()
            .map_err(|e| format!("Ошибка flush {}: {e}", out_path.display()))?;
    }
    on_progress(total_bytes, total_bytes, "ZIP-архив распакован");
    Ok(())
}

fn extract_7z_safe(
    sevenz_path: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(), String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Не удалось создать папку распаковки: {e}"))?;
    let mut reader = SevenZReader::open(sevenz_path, Password::empty())
        .map_err(|e| format!("Не удалось открыть 7z-архив: {e}"))?;

    let mut total_bytes = 0u64;
    for entry in &reader.archive().files {
        let _ = sanitize_archive_rel_path(entry.name())?;
        if !entry.is_directory() {
            total_bytes = total_bytes.saturating_add(entry.size());
        }
    }

    let mut done = 0u64;
    let mut last_reported = 0u64;
    let mut buf = vec![0u8; IO_CHUNK_SIZE];
    on_progress(0, total_bytes, "Распаковка 7z-архива...");

    let mut extract_err: Option<String> = None;
    let res = reader.for_each_entries(|entry, data_reader| {
        if let Err(e) = check_cancel(cancel) {
            extract_err = Some(e);
            return Err(sevenz_rust::Error::other("aborted"));
        }
        let rel = match sanitize_archive_rel_path(entry.name()) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(true),
            Err(e) => {
                extract_err = Some(e);
                return Err(sevenz_rust::Error::other("aborted"));
            }
        };
        let out_path = dest_dir.join(&rel);
        if entry.is_directory() {
            if let Err(e) = fs::create_dir_all(&out_path) {
                extract_err = Some(format!(
                    "Не удалось создать каталог {}: {e}",
                    out_path.display()
                ));
                return Err(sevenz_rust::Error::other("aborted"));
            }
            return Ok(true);
        }
        if let Some(parent) = out_path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                extract_err = Some(format!(
                    "Не удалось создать каталог {}: {e}",
                    parent.display()
                ));
                return Err(sevenz_rust::Error::other("aborted"));
            }
        }
        let out_file = match File::create(&out_path) {
            Ok(f) => f,
            Err(e) => {
                extract_err = Some(format!("Не удалось создать {}: {e}", out_path.display()));
                return Err(sevenz_rust::Error::other("aborted"));
            }
        };
        let mut writer = BufWriter::with_capacity(IO_CHUNK_SIZE, out_file);
        loop {
            if let Err(e) = check_cancel(cancel) {
                extract_err = Some(e);
                return Err(sevenz_rust::Error::other("aborted"));
            }
            let n = match data_reader.read(&mut buf) {
                Ok(n) => n,
                Err(e) => {
                    extract_err = Some(format!("Ошибка чтения данных 7z: {e}"));
                    return Err(sevenz_rust::Error::other("aborted"));
                }
            };
            if n == 0 {
                break;
            }
            if let Err(e) = writer.write_all(&buf[..n]) {
                extract_err = Some(format!("Ошибка записи {}: {e}", out_path.display()));
                return Err(sevenz_rust::Error::other("aborted"));
            }
            done = done.saturating_add(n as u64);
            if done.saturating_sub(last_reported) >= 2 * 1024 * 1024 {
                last_reported = done;
                on_progress(done, total_bytes, "Распаковка 7z-архива...");
            }
        }
        if let Err(e) = writer.flush() {
            extract_err = Some(format!("Ошибка flush {}: {e}", out_path.display()));
            return Err(sevenz_rust::Error::other("aborted"));
        }
        Ok(true)
    });

    if let Some(err) = extract_err {
        return Err(err);
    }
    res.map_err(|e| format!("Ошибка распаковки 7z-архива: {e}"))?;
    on_progress(total_bytes, total_bytes, "7z-архив распакован");
    Ok(())
}

fn find_extracted_switch_target(stage_dir: &Path) -> Option<PathBuf> {
    // 1. Unpacked folder directly inside stage_dir (BFS up to MAX_DIR_SEARCH_DEPTH; do NOT search parent!)
    if find_unpacked_dump_in_dir(stage_dir, false).is_some() {
        return Some(stage_dir.to_path_buf());
    }
    // 2. BFS up to MAX_DIR_SEARCH_DEPTH for .nsp/.xci/.nsz/.xcz (largest wins)
    let mut best_container: Option<(PathBuf, u64)> = None;
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((stage_dir.to_path_buf(), 0));
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        let mut subdirs = Vec::new();
        let mut files = Vec::new();
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if depth < MAX_DIR_SEARCH_DEPTH {
                    subdirs.push(p);
                }
            } else if ft.is_file() {
                files.push(p);
            }
        }
        files.sort();
        for p in files {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "nsp" | "xci" | "nsz" | "xcz") {
                let sz = p.metadata().map(|m| m.len()).unwrap_or(0);
                if best_container.as_ref().is_none_or(|(_, b)| sz > *b) {
                    best_container = Some((p, sz));
                }
            }
        }
        subdirs.sort();
        for sd in subdirs {
            queue.push_back((sd, depth + 1));
        }
    }
    if let Some((p, _)) = best_container {
        return Some(p);
    }
    // 3. Loose NCA folder (BFS up to MAX_DIR_SEARCH_DEPTH)
    let ncas = collect_loose_nca_entries_in_dir(stage_dir);
    if ncas.iter().any(|(_, n, _, _)| {
        let low = n.to_ascii_lowercase();
        low.ends_with(".nca") || low.ends_with(".ncz")
    }) {
        return Some(stage_dir.to_path_buf());
    }
    None
}

fn parse_container_entries_at(
    file_path: &Path,
    file: &mut File,
    base_offset: u64,
    container_len: u64,
    hint_name: &str,
) -> Result<Vec<(PathBuf, String, u64, u64)>, String> {
    let mut magic = [0u8; 4];
    read_exact_at(file, base_offset, container_len, 0, &mut magic)?;
    if &magic == b"PFS0" {
        let ents = parse_pfs0_at(file, base_offset, container_len)?;
        return Ok(ents
            .into_iter()
            .map(|e| (file_path.to_path_buf(), e.name, e.abs_offset, e.size))
            .collect());
    }
    if find_xci_head_offset(file, base_offset, container_len).is_some() {
        let ents = parse_xci_secure_entries(file, base_offset, container_len)?;
        return Ok(ents
            .into_iter()
            .map(|e| (file_path.to_path_buf(), e.name, e.abs_offset, e.size))
            .collect());
    }
    let low = hint_name.to_ascii_lowercase();
    if low.ends_with(".nca") || low.ends_with(".ncz") {
        return Ok(vec![(
            file_path.to_path_buf(),
            hint_name.to_string(),
            base_offset,
            container_len,
        )]);
    }
    Err(format!("Нераспознанный контейнер внутри архива: {hint_name}"))
}

// ---------------------------------------------------------------------------
// Public API: inspect_switch_source & extract_switch_source
// ---------------------------------------------------------------------------

pub fn inspect_switch_source(
    source_path: &Path,
    prod_keys_path: Option<&Path>,
) -> Result<SwitchSourceInspection, String> {
    let fmt = detect_source_format(source_path)?;

    match fmt {
        DetectedFormat::Folder => {
            let layout = find_unpacked_dump_in_dir(source_path, true).ok_or_else(|| {
                "Папка не содержит структуру exefs/{main,sdk} + romfs/".to_string()
            })?;
            let main_sha256 = sha256_file(&layout.main_path, None)?;
            let sdk_sha256 = sha256_file(&layout.sdk_path, None)?;
            let estimated_romfs_bytes = sum_dir_bytes(&layout.romfs_dir);
            let (is_valid_v100, message) =
                format_inspection_message(Some(&main_sha256), Some(&sdk_sha256), None);
            Ok(SwitchSourceInspection {
                source_path: source_path.to_string_lossy().to_string(),
                detected_format: "folder".to_string(),
                needs_prod_keys: false,
                detected_prod_keys_path: None,
                is_valid_v100,
                verification_deferred: false,
                has_control_icon: layout.control_icon_path.is_some(),
                main_sha256: Some(main_sha256),
                sdk_sha256: Some(sdk_sha256),
                estimated_romfs_bytes,
                message,
            })
        }

        DetectedFormat::Nsp | DetectedFormat::Nsz => {
            let file_len = fs::metadata(source_path)
                .map_err(|e| format!("Ошибка метаданных: {e}"))?
                .len();
            let mut f = File::open(source_path)
                .map_err(|e| format!("Не удалось открыть {}: {e}", source_path.display()))?;
            let pfs0 = parse_pfs0_at(&mut f, 0, file_len)?;
            let entries: Vec<(PathBuf, String, u64, u64)> = pfs0
                .into_iter()
                .map(|e| (source_path.to_path_buf(), e.name, e.abs_offset, e.size))
                .collect();
            inspect_nca_bundle(source_path, fmt.as_str(), &entries, prod_keys_path)
        }

        DetectedFormat::Xci | DetectedFormat::Xcz => {
            let file_len = fs::metadata(source_path)
                .map_err(|e| format!("Ошибка метаданных: {e}"))?
                .len();
            let mut f = File::open(source_path)
                .map_err(|e| format!("Не удалось открыть {}: {e}", source_path.display()))?;
            let secure = parse_xci_secure_entries(&mut f, 0, file_len)?;
            let entries: Vec<(PathBuf, String, u64, u64)> = secure
                .into_iter()
                .map(|e| (source_path.to_path_buf(), e.name, e.abs_offset, e.size))
                .collect();
            inspect_nca_bundle(source_path, fmt.as_str(), &entries, prod_keys_path)
        }

        DetectedFormat::NcaFile => {
            let entries = collect_single_nca_with_sibling_tickets(source_path);
            inspect_nca_bundle(source_path, "nca", &entries, prod_keys_path)
        }

        DetectedFormat::NcaDir => {
            let entries = collect_loose_nca_entries_in_dir(source_path);
            inspect_nca_bundle(source_path, "nca", &entries, prod_keys_path)
        }

        DetectedFormat::Zip => inspect_zip_source(source_path, prod_keys_path),
        DetectedFormat::SevenZ => inspect_7z_source(source_path, prod_keys_path),

        DetectedFormat::Unknown => Ok(SwitchSourceInspection {
            source_path: source_path.to_string_lossy().to_string(),
            detected_format: "unknown".to_string(),
            needs_prod_keys: false,
            detected_prod_keys_path: discover_prod_keys(source_path, prod_keys_path)
                .map(|p| p.to_string_lossy().to_string()),
            is_valid_v100: false,
            verification_deferred: false,
            has_control_icon: false,
            main_sha256: None,
            sdk_sha256: None,
            estimated_romfs_bytes: 0,
            message: "Нераспознанный формат источника Switch. Поддерживаются: папка (exefs+romfs или 0/+1/), NSP, XCI, NSZ, XCZ, NCA, ZIP, 7z.".to_string(),
        }),
    }
}

pub fn extract_switch_source(
    source_path: &Path,
    prod_keys_path: Option<&Path>,
    out_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<ExtractedSwitchDump, String> {
    extract_switch_source_with_expected(
        source_path,
        prod_keys_path,
        out_dir,
        cancel,
        on_progress,
        Some((EXPECTED_MAIN_SHA256, EXPECTED_SDK_SHA256)),
    )
}

fn extract_switch_source_with_expected(
    source_path: &Path,
    prod_keys_path: Option<&Path>,
    out_dir: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64, &str),
    expected_hashes: Option<(&str, &str)>,
) -> Result<ExtractedSwitchDump, String> {
    check_cancel(cancel)?;
    let fmt = detect_source_format(source_path)?;

    match fmt {
        DetectedFormat::Folder => {
            // Do NOT duplicate 6.3 GB romfs/ when already unpacked on disk!
            let layout = find_unpacked_dump_in_dir(source_path, true).ok_or_else(|| {
                "Папка не содержит структуру exefs/{main,sdk} + romfs/".to_string()
            })?;
            on_progress(0, 2, "Проверка SHA-256 файлов main и sdk...");
            let main_sha256 = sha256_file(&layout.main_path, Some(cancel))?;
            on_progress(1, 2, "Проверка SHA-256 файла sdk...");
            let sdk_sha256 = sha256_file(&layout.sdk_path, Some(cancel))?;
            verify_v100_hashes(&main_sha256, &sdk_sha256, expected_hashes)?;
            on_progress(2, 2, "Распакованный дамп Switch подтверждён");
            Ok(ExtractedSwitchDump {
                exefs_dir: layout.exefs_dir,
                romfs_dir: layout.romfs_dir,
                control_icon_path: layout.control_icon_path,
                main_sha256,
                sdk_sha256,
            })
        }

        DetectedFormat::Nsp | DetectedFormat::Nsz => {
            fs::create_dir_all(out_dir)
                .map_err(|e| format!("Не удалось создать {}: {e}", out_dir.display()))?;
            let file_len = fs::metadata(source_path)
                .map_err(|e| format!("Ошибка метаданных: {e}"))?
                .len();
            let mut f = File::open(source_path)
                .map_err(|e| format!("Не удалось открыть {}: {e}", source_path.display()))?;
            let pfs0 = parse_pfs0_at(&mut f, 0, file_len)?;
            let entries: Vec<(PathBuf, String, u64, u64)> = pfs0
                .into_iter()
                .map(|e| (source_path.to_path_buf(), e.name, e.abs_offset, e.size))
                .collect();
            extract_nca_bundle(
                source_path,
                &entries,
                prod_keys_path,
                out_dir,
                cancel,
                on_progress,
                expected_hashes,
            )
        }

        DetectedFormat::Xci | DetectedFormat::Xcz => {
            fs::create_dir_all(out_dir)
                .map_err(|e| format!("Не удалось создать {}: {e}", out_dir.display()))?;
            let file_len = fs::metadata(source_path)
                .map_err(|e| format!("Ошибка метаданных: {e}"))?
                .len();
            let mut f = File::open(source_path)
                .map_err(|e| format!("Не удалось открыть {}: {e}", source_path.display()))?;
            let secure = parse_xci_secure_entries(&mut f, 0, file_len)?;
            let entries: Vec<(PathBuf, String, u64, u64)> = secure
                .into_iter()
                .map(|e| (source_path.to_path_buf(), e.name, e.abs_offset, e.size))
                .collect();
            extract_nca_bundle(
                source_path,
                &entries,
                prod_keys_path,
                out_dir,
                cancel,
                on_progress,
                expected_hashes,
            )
        }

        DetectedFormat::NcaFile => {
            fs::create_dir_all(out_dir)
                .map_err(|e| format!("Не удалось создать {}: {e}", out_dir.display()))?;
            let entries = collect_single_nca_with_sibling_tickets(source_path);
            extract_nca_bundle(
                source_path,
                &entries,
                prod_keys_path,
                out_dir,
                cancel,
                on_progress,
                expected_hashes,
            )
        }

        DetectedFormat::NcaDir => {
            fs::create_dir_all(out_dir)
                .map_err(|e| format!("Не удалось создать {}: {e}", out_dir.display()))?;
            let entries = collect_loose_nca_entries_in_dir(source_path);
            extract_nca_bundle(
                source_path,
                &entries,
                prod_keys_path,
                out_dir,
                cancel,
                on_progress,
                expected_hashes,
            )
        }

        DetectedFormat::Zip | DetectedFormat::SevenZ => {
            fs::create_dir_all(out_dir)
                .map_err(|e| format!("Не удалось создать {}: {e}", out_dir.display()))?;
            let stage_dir = out_dir.join("_archive_stage");
            if stage_dir.exists() {
                let _ = fs::remove_dir_all(&stage_dir);
            }
            let mut guard = TempDirGuard::new(stage_dir.clone());

            if fmt == DetectedFormat::Zip {
                extract_zip_safe(source_path, &stage_dir, cancel, on_progress)?;
            } else {
                extract_7z_safe(source_path, &stage_dir, cancel, on_progress)?;
            }

            // If archive contained an unpacked folder, move exefs/romfs into out_dir cleanly (O(1) rename!)
            // IMPORTANT: search_parent = false so we NEVER pick up out_dir/control/icon_*.dat!
            if let Some(layout) = find_unpacked_dump_in_dir(&stage_dir, false) {
                let main_sha256 = sha256_file(&layout.main_path, Some(cancel))?;
                let sdk_sha256 = sha256_file(&layout.sdk_path, Some(cancel))?;
                verify_v100_hashes(&main_sha256, &sdk_sha256, expected_hashes)?;

                let final_exefs = out_dir.join("exefs");
                let final_romfs = out_dir.join("romfs");
                if final_exefs.exists() {
                    let _ = fs::remove_dir_all(&final_exefs);
                }
                if final_romfs.exists() {
                    let _ = fs::remove_dir_all(&final_romfs);
                }
                fs::rename(&layout.exefs_dir, &final_exefs)
                    .map_err(|e| format!("Не удалось переместить exefs: {e}"))?;
                fs::rename(&layout.romfs_dir, &final_romfs)
                    .map_err(|e| format!("Не удалось переместить romfs: {e}"))?;

                let final_icon = if let Some(icon_src) = &layout.control_icon_path {
                    let ctrl_dir = out_dir.join("control");
                    let fname = icon_src
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("icon_AmericanEnglish.dat");
                    let dst = ctrl_dir.join(fname);
                    let canon_stage = fs::canonicalize(&stage_dir).ok();
                    let canon_src = fs::canonicalize(icon_src).ok();
                    let canon_dst = fs::canonicalize(&dst).ok();
                    let inside_stage = icon_src.starts_with(&stage_dir)
                        && match (&canon_src, &canon_stage) {
                            (Some(s), Some(st)) => s.starts_with(st),
                            _ => true,
                        };
                    let is_same_file =
                        icon_src == &dst || (canon_src.is_some() && canon_src == canon_dst);
                    if inside_stage && !is_same_file {
                        let _ = fs::create_dir_all(&ctrl_dir);
                        fs::copy(icon_src, &dst).ok().map(|_| dst)
                    } else {
                        None
                    }
                } else {
                    None
                };

                // guard drops and removes leftover _archive_stage
                return Ok(ExtractedSwitchDump {
                    exefs_dir: final_exefs,
                    romfs_dir: final_romfs,
                    control_icon_path: final_icon,
                    main_sha256,
                    sdk_sha256,
                });
            }

            let inner_target = find_extracted_switch_target(&stage_dir).ok_or_else(|| {
                "Архив не содержит дамп Switch (NSP/XCI/NSZ/XCZ/NCA или exefs+romfs)".to_string()
            })?;
            let eff_keys = prod_keys_path
                .map(Path::to_path_buf)
                .or_else(|| discover_prod_keys(source_path, None))
                .or_else(|| discover_prod_keys(&inner_target, None));
            let dump = extract_switch_source_with_expected(
                &inner_target,
                eff_keys.as_deref(),
                out_dir,
                cancel,
                on_progress,
                expected_hashes,
            )?;
            // If inner_target wasn't a folder, stage_dir is cleaned automatically by guard.
            // If dump somehow still references stage_dir, disarm guard so caller paths stay valid.
            if dump.romfs_dir.starts_with(&stage_dir) || dump.exefs_dir.starts_with(&stage_dir) {
                guard.disarm();
            }
            Ok(dump)
        }

        DetectedFormat::Unknown => Err(format!(
            "Неподдерживаемый или повреждённый формат источника Switch: {}",
            source_path.display()
        )),
    }
}

// ---------------------------------------------------------------------------
// Comprehensive Unit & End-to-End Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn aes128_ecb_encrypt_test(key: &[u8; 16], data: &[u8; 16]) -> [u8; 16] {
        let cipher = Aes128::new(key.into());
        let mut block = aes::Block::clone_from_slice(data);
        cipher.encrypt_block(&mut block);
        let mut out = [0u8; 16];
        out.copy_from_slice(&block);
        out
    }

    fn nintendo_xts_encrypt_sector_test(
        header_key: &[u8; 32],
        sector_index: u64,
        sector: &mut [u8; XTS_SECTOR_SIZE],
    ) {
        let key1: &[u8; 16] = header_key[0..16].try_into().unwrap();
        let key2: &[u8; 16] = header_key[16..32].try_into().unwrap();
        let cipher1 = Aes128::new(key1.into());
        let cipher2 = Aes128::new(key2.into());

        let mut tweak_in = [0u8; 16];
        tweak_in[8..16].copy_from_slice(&sector_index.to_be_bytes());
        let mut tweak_block = aes::Block::clone_from_slice(&tweak_in);
        cipher2.encrypt_block(&mut tweak_block);
        let mut tweak = [0u8; 16];
        tweak.copy_from_slice(&tweak_block);

        for blk_idx in 0..(XTS_SECTOR_SIZE / 16) {
            let chunk = &mut sector[blk_idx * 16..(blk_idx + 1) * 16];
            let mut block = aes::Block::default();
            for i in 0..16 {
                block[i] = chunk[i] ^ tweak[i];
            }
            cipher1.encrypt_block(&mut block);
            for i in 0..16 {
                chunk[i] = block[i] ^ tweak[i];
            }
            gf128_mul_x(&mut tweak);
        }
    }

    fn encrypt_nca3_header_test(
        plain: &[u8; NCA_HEADER_SIZE],
        header_key: &[u8; 32],
        nca2: bool,
    ) -> [u8; NCA_HEADER_SIZE] {
        let mut out = *plain;
        for s in 0..6 {
            let sec_idx = if nca2 && s >= 2 { 0 } else { s as u64 };
            let sector: &mut [u8; XTS_SECTOR_SIZE] = (&mut out
                [s * XTS_SECTOR_SIZE..(s + 1) * XTS_SECTOR_SIZE])
                .try_into()
                .unwrap();
            nintendo_xts_encrypt_sector_test(header_key, sec_idx, sector);
        }
        out
    }

    fn sha256_bytes(data: &[u8]) -> String {
        hex::encode(Sha256::digest(data))
    }

    fn align_up(val: usize, align: usize) -> usize {
        (val + align - 1) & !(align - 1)
    }

    fn build_pfs0_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut str_table = Vec::new();
        let mut name_offs = Vec::with_capacity(files.len());
        for (name, _) in files {
            name_offs.push(str_table.len() as u32);
            str_table.extend_from_slice(name.as_bytes());
            str_table.push(0);
        }
        while str_table.len() % 16 != 0 {
            str_table.push(0);
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"PFS0");
        out.extend_from_slice(&(files.len() as u32).to_le_bytes());
        out.extend_from_slice(&(str_table.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());

        let mut cur_off = 0u64;
        for (i, (_, data)) in files.iter().enumerate() {
            out.extend_from_slice(&cur_off.to_le_bytes());
            out.extend_from_slice(&(data.len() as u64).to_le_bytes());
            out.extend_from_slice(&name_offs[i].to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            cur_off += data.len() as u64;
        }
        out.extend_from_slice(&str_table);
        for (_, data) in files {
            out.extend_from_slice(data);
        }
        out
    }

    fn build_hfs0_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut str_table = Vec::new();
        let mut name_offs = Vec::with_capacity(files.len());
        for (name, _) in files {
            name_offs.push(str_table.len() as u32);
            str_table.extend_from_slice(name.as_bytes());
            str_table.push(0);
        }
        while str_table.len() % 16 != 0 {
            str_table.push(0);
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"HFS0");
        out.extend_from_slice(&(files.len() as u32).to_le_bytes());
        out.extend_from_slice(&(str_table.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());

        let mut cur_off = 0u64;
        for (i, (_, data)) in files.iter().enumerate() {
            let hash_sz = data.len().min(0x200) as u32;
            let digest = Sha256::digest(&data[..hash_sz as usize]);
            out.extend_from_slice(&cur_off.to_le_bytes());
            out.extend_from_slice(&(data.len() as u64).to_le_bytes());
            out.extend_from_slice(&name_offs[i].to_le_bytes());
            out.extend_from_slice(&hash_sz.to_le_bytes());
            out.extend_from_slice(&0u64.to_le_bytes());
            out.extend_from_slice(&digest);
            cur_off += data.len() as u64;
        }
        out.extend_from_slice(&str_table);
        for (_, data) in files {
            out.extend_from_slice(data);
        }
        out
    }

    /// Build a real Nintendo Switch RomFS binary tree from `(relative_path, data)` pairs.
    fn build_romfs_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        // Tree node for directory building
        struct DirNode {
            name: String,
            parent_idx: usize,
            children_dirs: Vec<usize>,
            files: Vec<(String, Vec<u8>)>,
            table_offset: u32,
            sibling_off: u32,
            child_dir_off: u32,
            child_file_off: u32,
        }

        let mut dirs: Vec<DirNode> = vec![DirNode {
            name: String::new(),
            parent_idx: 0,
            children_dirs: Vec::new(),
            files: Vec::new(),
            table_offset: 0,
            sibling_off: ROMFS_ENTRY_EMPTY,
            child_dir_off: ROMFS_ENTRY_EMPTY,
            child_file_off: ROMFS_ENTRY_EMPTY,
        }];

        for &(path_str, data) in files {
            let parts: Vec<&str> = path_str.split('/').filter(|s| !s.is_empty()).collect();
            let (dir_parts, file_name) = (&parts[..parts.len() - 1], parts[parts.len() - 1]);
            let mut cur = 0usize;
            for &dp in dir_parts {
                if let Some(&existing) = dirs[cur]
                    .children_dirs
                    .iter()
                    .find(|&&idx| dirs[idx].name == dp)
                {
                    cur = existing;
                } else {
                    let new_idx = dirs.len();
                    dirs.push(DirNode {
                        name: dp.to_string(),
                        parent_idx: cur,
                        children_dirs: Vec::new(),
                        files: Vec::new(),
                        table_offset: 0,
                        sibling_off: ROMFS_ENTRY_EMPTY,
                        child_dir_off: ROMFS_ENTRY_EMPTY,
                        child_file_off: ROMFS_ENTRY_EMPTY,
                    });
                    dirs[cur].children_dirs.push(new_idx);
                    cur = new_idx;
                }
            }
            dirs[cur].files.push((file_name.to_string(), data.to_vec()));
        }

        // Assign dir table offsets
        let mut dir_cursor = 0usize;
        for d in &mut dirs {
            d.table_offset = dir_cursor as u32;
            dir_cursor += align_up(0x18 + d.name.len(), 4);
        }

        // Link child & sibling dirs
        let num_dirs = dirs.len();
        for i in 0..num_dirs {
            let kids = dirs[i].children_dirs.clone();
            if let Some(&first) = kids.first() {
                dirs[i].child_dir_off = dirs[first].table_offset;
            }
            for w in kids.windows(2) {
                let next_off = dirs[w[1]].table_offset;
                dirs[w[0]].sibling_off = next_off;
            }
        }

        // Build file table + file data blob
        let mut file_table = Vec::new();
        let mut file_data = Vec::new();
        for dir in &mut dirs {
            let parent_dir_off = dir.table_offset;
            let num_files = dir.files.len();
            let mut file_offs = Vec::with_capacity(num_files);
            let mut cur_f = file_table.len();
            for (fname, _) in &dir.files {
                file_offs.push(cur_f as u32);
                cur_f += align_up(0x20 + fname.len(), 4);
            }
            if let Some(&first_f) = file_offs.first() {
                dir.child_file_off = first_f;
            }
            for (idx, (fname, data)) in dir.files.iter().enumerate() {
                let sib = file_offs.get(idx + 1).copied().unwrap_or(ROMFS_ENTRY_EMPTY);
                let data_off = file_data.len() as u64;
                file_data.extend_from_slice(data);
                while file_data.len() % 16 != 0 {
                    file_data.push(0);
                }
                file_table.extend_from_slice(&parent_dir_off.to_le_bytes());
                file_table.extend_from_slice(&sib.to_le_bytes());
                file_table.extend_from_slice(&data_off.to_le_bytes());
                file_table.extend_from_slice(&(data.len() as u64).to_le_bytes());
                file_table.extend_from_slice(&ROMFS_ENTRY_EMPTY.to_le_bytes());
                file_table.extend_from_slice(&(fname.len() as u32).to_le_bytes());
                file_table.extend_from_slice(fname.as_bytes());
                while file_table.len() % 4 != 0 {
                    file_table.push(0);
                }
            }
        }

        // Serialize dir table
        let mut dir_table = Vec::with_capacity(dir_cursor);
        for d in &dirs {
            let parent_off = dirs[d.parent_idx].table_offset;
            dir_table.extend_from_slice(&parent_off.to_le_bytes());
            dir_table.extend_from_slice(&d.sibling_off.to_le_bytes());
            dir_table.extend_from_slice(&d.child_dir_off.to_le_bytes());
            dir_table.extend_from_slice(&d.child_file_off.to_le_bytes());
            dir_table.extend_from_slice(&ROMFS_ENTRY_EMPTY.to_le_bytes());
            dir_table.extend_from_slice(&(d.name.len() as u32).to_le_bytes());
            dir_table.extend_from_slice(d.name.as_bytes());
            while dir_table.len() % 4 != 0 {
                dir_table.push(0);
            }
        }

        // Assemble 0x50 RomFS header + tables + file data
        let dir_hash_off = 0x50u64;
        let dir_hash_size = 0x10u64;
        let dir_meta_off = dir_hash_off + dir_hash_size;
        let dir_meta_size = dir_table.len() as u64;
        let file_hash_off = align_up((dir_meta_off + dir_meta_size) as usize, 16) as u64;
        let file_hash_size = 0x10u64;
        let file_meta_off = file_hash_off + file_hash_size;
        let file_meta_size = file_table.len() as u64;
        let file_data_off = align_up((file_meta_off + file_meta_size) as usize, 0x200) as u64;

        let mut out = vec![0u8; file_data_off as usize];
        out[0x00..0x08].copy_from_slice(&0x50u64.to_le_bytes());
        out[0x08..0x10].copy_from_slice(&dir_hash_off.to_le_bytes());
        out[0x10..0x18].copy_from_slice(&dir_hash_size.to_le_bytes());
        out[0x18..0x20].copy_from_slice(&dir_meta_off.to_le_bytes());
        out[0x20..0x28].copy_from_slice(&dir_meta_size.to_le_bytes());
        out[0x28..0x30].copy_from_slice(&file_hash_off.to_le_bytes());
        out[0x30..0x38].copy_from_slice(&file_hash_size.to_le_bytes());
        out[0x38..0x40].copy_from_slice(&file_meta_off.to_le_bytes());
        out[0x40..0x48].copy_from_slice(&file_meta_size.to_le_bytes());
        out[0x48..0x50].copy_from_slice(&file_data_off.to_le_bytes());
        out[dir_meta_off as usize..dir_meta_off as usize + dir_table.len()]
            .copy_from_slice(&dir_table);
        out[file_meta_off as usize..file_meta_off as usize + file_table.len()]
            .copy_from_slice(&file_table);
        out.extend_from_slice(&file_data);
        out
    }

    struct TestKeys {
        header_key: [u8; 32],
        kak_app_09: [u8; 16],
        titlekek_09: [u8; 16],
    }

    impl TestKeys {
        fn sample() -> Self {
            Self {
                header_key: [
                    0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD,
                    0xEE, 0xFF, 0x01, 0xA1, 0xB2, 0xC3, 0xD4, 0xE5, 0xF6, 0x07, 0x18, 0x29, 0x3A,
                    0x4B, 0x5C, 0x6D, 0x7E, 0x8F, 0x90,
                ],
                kak_app_09: [
                    0x42, 0x13, 0x37, 0x99, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
                    0x0A, 0x0B, 0x0C,
                ],
                titlekek_09: [
                    0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x10, 0x20, 0x30, 0x40,
                    0x50, 0x60, 0x70,
                ],
            }
        }

        fn write_prod_keys(&self, path: &Path) {
            let txt = format!(
                "# Synthetic test keys\nheader_key = {}\nkey_area_key_application_09 = {}\ntitlekek_09 = {}\n",
                hex::encode(self.header_key),
                hex::encode(self.kak_app_09),
                hex::encode(self.titlekek_09),
            );
            fs::write(path, txt).unwrap();
        }
    }

    fn build_ticket_bytes(
        rights_id: &[u8; 16],
        plain_title_key: &[u8; 16],
        titlekek: &[u8; 16],
        master_key_rev: u8,
    ) -> Vec<u8> {
        let mut tik = vec![0u8; 0x2C0];
        // RSA-2048 SHA256 signature type -> body at 0x140
        tik[0..4].copy_from_slice(&0x0001_0004u32.to_le_bytes());
        let enc_tk = aes128_ecb_encrypt_test(titlekek, plain_title_key);
        tik[0x180..0x190].copy_from_slice(&enc_tk);
        tik[0x281] = 0; // Common ticket
        tik[0x285] = master_key_rev;
        tik[0x2A0..0x2B0].copy_from_slice(rights_id);
        tik
    }

    type TestNcaSectionMeta = (u64, u64, [u8; 8]);

    #[allow(clippy::too_many_arguments)]
    fn build_program_nca3(
        tk: &TestKeys,
        title_id: u64,
        rights_id: Option<[u8; 16]>,
        body_key: &[u8; 16],
        exefs_files: &[(&str, &[u8])],
        romfs_files: &[(&str, &[u8])],
        add_logo_section_first: bool,
        bktr_update: bool,
    ) -> (Vec<u8>, Vec<TestNcaSectionMeta>) {
        let logo_pfs0 = build_pfs0_bytes(&[("NintendoLogo.png", b"LOGO")]);
        let exefs_pfs0 = build_pfs0_bytes(exefs_files);
        let romfs = build_romfs_bytes(romfs_files);

        // Layout starts at 0x4000 (media block 0x20)
        let mut body = vec![0u8; 0x4000];
        let mut plain_hdr = [0u8; NCA_HEADER_SIZE];
        plain_hdr[0x200..0x204].copy_from_slice(b"NCA3");
        plain_hdr[0x205] = 0; // Program
        plain_hdr[0x206] = 0;
        plain_hdr[0x207] = 0; // Application
        plain_hdr[0x210..0x218].copy_from_slice(&title_id.to_le_bytes());
        plain_hdr[0x220] = 10; // FW 9.1.0 -> master_rev = 9 (ACNH v1.0.0)

        if let Some(rid) = rights_id {
            plain_hdr[0x230..0x240].copy_from_slice(&rid);
        } else {
            let wrapped = aes128_ecb_encrypt_test(&tk.kak_app_09, body_key);
            plain_hdr[0x320..0x330].copy_from_slice(&wrapped);
        }

        let mut sec_meta: Vec<(u64, u64, [u8; 8])> = Vec::new();
        let mut next_sec_idx = 0usize;

        let mut append_pfs0_section = |body: &mut Vec<u8>,
                                       plain_hdr: &mut [u8; NCA_HEADER_SIZE],
                                       sec_idx: usize,
                                       pfs0: &[u8],
                                       ctr_seed: u8| {
            let start = align_up(body.len(), 0x200);
            body.resize(start, 0);
            let pfs0_rel_off = 0x200u64; // Simulate hash table at +0x0..+0x200, PFS0 at +0x200
            let sec_len = align_up(pfs0_rel_off as usize + pfs0.len(), 0x200);
            body.resize(start + sec_len, 0);
            body[start + pfs0_rel_off as usize..start + pfs0_rel_off as usize + pfs0.len()]
                .copy_from_slice(pfs0);

            let ctr_le = [ctr_seed, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07];
            apply_nca_aes_ctr(body_key, &ctr_le, start as u64, &mut body[start..start + sec_len]);

            let ent_off = 0x240 + sec_idx * 16;
            plain_hdr[ent_off..ent_off + 4].copy_from_slice(&((start / 0x200) as u32).to_le_bytes());
            plain_hdr[ent_off + 4..ent_off + 8]
                .copy_from_slice(&(((start + sec_len) / 0x200) as u32).to_le_bytes());

            let fs = &mut plain_hdr[0x400 + sec_idx * 0x200..0x600 + sec_idx * 0x200];
            fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
            fs[0x02] = 1; // PFS0
            fs[0x03] = 2; // HierarchicalSha256
            fs[0x04] = 3; // AesCtr
            fs[0x40..0x48].copy_from_slice(&pfs0_rel_off.to_le_bytes());
            fs[0x48..0x50].copy_from_slice(&(pfs0.len() as u64).to_le_bytes());
            fs[0x140..0x148].copy_from_slice(&ctr_le);
            sec_meta.push((start as u64, sec_len as u64, ctr_le));
        };

        if add_logo_section_first {
            append_pfs0_section(&mut body, &mut plain_hdr, next_sec_idx, &logo_pfs0, 0xA0);
            next_sec_idx += 1;
        }

        // ExeFS section
        append_pfs0_section(&mut body, &mut plain_hdr, next_sec_idx, &exefs_pfs0, 0x10);
        next_sec_idx += 1;

        // RomFS section (IVFC Level 6)
        {
            let start = align_up(body.len(), 0x200);
            body.resize(start, 0);
            let lvl6_rel_off = 0x400u64;
            let sec_len = align_up(lvl6_rel_off as usize + romfs.len(), 0x200);
            body.resize(start + sec_len, 0);
            body[start + lvl6_rel_off as usize..start + lvl6_rel_off as usize + romfs.len()]
                .copy_from_slice(&romfs);

            let ctr_le = [0x20, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77];
            apply_nca_aes_ctr(body_key, &ctr_le, start as u64, &mut body[start..start + sec_len]);

            let ent_off = 0x240 + next_sec_idx * 16;
            plain_hdr[ent_off..ent_off + 4].copy_from_slice(&((start / 0x200) as u32).to_le_bytes());
            plain_hdr[ent_off + 4..ent_off + 8]
                .copy_from_slice(&(((start + sec_len) / 0x200) as u32).to_le_bytes());

            let fs = &mut plain_hdr[0x400 + next_sec_idx * 0x200..0x600 + next_sec_idx * 0x200];
            fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
            fs[0x02] = 0; // RomFS
            fs[0x03] = 3; // IVFC
            fs[0x04] = if bktr_update { 4 } else { 3 }; // AesCtr or BKTR
            fs[0x08..0x0C].copy_from_slice(b"IVFC");
            fs[0x0C..0x10].copy_from_slice(&0x20000u32.to_le_bytes());
            fs[0x10..0x14].copy_from_slice(&0x20u32.to_le_bytes());
            fs[0x14..0x18].copy_from_slice(&7u32.to_le_bytes()); // 6 levels -> level_headers[5] at fs[0x90]
            fs[0x90..0x98].copy_from_slice(&lvl6_rel_off.to_le_bytes());
            fs[0x98..0xA0].copy_from_slice(&(romfs.len() as u64).to_le_bytes());
            fs[0xA0..0xA4].copy_from_slice(&14u32.to_le_bytes());
            fs[0x140..0x148].copy_from_slice(&ctr_le);
            sec_meta.push((start as u64, sec_len as u64, ctr_le));
        }

        let total_len = body.len() as u64;
        plain_hdr[0x208..0x210].copy_from_slice(&total_len.to_le_bytes());
        let enc_hdr = encrypt_nca3_header_test(&plain_hdr, &tk.header_key, false);
        body[0..NCA_HEADER_SIZE].copy_from_slice(&enc_hdr);
        (body, sec_meta)
    }

    fn build_control_nca3(
        tk: &TestKeys,
        title_id: u64,
        body_key: &[u8; 16],
        icon_bytes: &[u8],
    ) -> Vec<u8> {
        let romfs = build_romfs_bytes(&[
            ("control.nacp", b"NACP_DATA"),
            ("icon_AmericanEnglish.dat", icon_bytes),
            ("icon_Japanese.dat", b"JP_ICON"),
        ]);
        let mut body = vec![0u8; 0x4000];
        let mut plain_hdr = [0u8; NCA_HEADER_SIZE];
        plain_hdr[0x200..0x204].copy_from_slice(b"NCA3");
        plain_hdr[0x205] = 2; // Real Switch Control NCA content_type == 2
        plain_hdr[0x210..0x218].copy_from_slice(&title_id.to_le_bytes());
        plain_hdr[0x220] = 10; // master_rev = 9
        let wrapped = aes128_ecb_encrypt_test(&tk.kak_app_09, body_key);
        plain_hdr[0x320..0x330].copy_from_slice(&wrapped);

        let start = 0x4000usize;
        let lvl6_rel_off = 0x200u64;
        let sec_len = align_up(lvl6_rel_off as usize + romfs.len(), 0x200);
        body.resize(start + sec_len, 0);
        body[start + lvl6_rel_off as usize..start + lvl6_rel_off as usize + romfs.len()]
            .copy_from_slice(&romfs);

        let ctr_le = [0x55, 0x44, 0x33, 0x22, 0x11, 0x00, 0xFE, 0xDC];
        apply_nca_aes_ctr(body_key, &ctr_le, start as u64, &mut body[start..start + sec_len]);

        plain_hdr[0x240..0x244].copy_from_slice(&((start / 0x200) as u32).to_le_bytes());
        plain_hdr[0x244..0x248]
            .copy_from_slice(&(((start + sec_len) / 0x200) as u32).to_le_bytes());

        let fs = &mut plain_hdr[0x400..0x600];
        fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
        fs[0x02] = 0; // RomFS
        fs[0x03] = 3; // IVFC
        fs[0x04] = 3; // AesCtr
        fs[0x08..0x0C].copy_from_slice(b"IVFC");
        fs[0x0C..0x10].copy_from_slice(&0x20000u32.to_le_bytes());
        fs[0x10..0x14].copy_from_slice(&0x20u32.to_le_bytes());
        fs[0x14..0x18].copy_from_slice(&7u32.to_le_bytes());
        fs[0x90..0x98].copy_from_slice(&lvl6_rel_off.to_le_bytes());
        fs[0x98..0xA0].copy_from_slice(&(romfs.len() as u64).to_le_bytes());
        fs[0xA0..0xA4].copy_from_slice(&14u32.to_le_bytes());
        fs[0x140..0x148].copy_from_slice(&ctr_le);

        let total_len = body.len() as u64;
        plain_hdr[0x208..0x210].copy_from_slice(&total_len.to_le_bytes());
        let enc_hdr = encrypt_nca3_header_test(&plain_hdr, &tk.header_key, false);
        body[0..NCA_HEADER_SIZE].copy_from_slice(&enc_hdr);
        body
    }

    fn build_ncz_from_nca(
        nca_bytes: &[u8],
        sec_meta: &[(u64, u64, [u8; 8])],
        body_key: &[u8; 16],
        use_block_mode: bool,
    ) -> Vec<u8> {
        // Decrypt AES-CTR sections into plaintext payload starting at 0x4000 (just like nicoboss/nsz!)
        let mut plain_payload = nca_bytes[0x4000..].to_vec();
        let mut ncz_sections = Vec::new();
        for &(sec_off, sec_len, ctr_le) in sec_meta {
            let rel = (sec_off - 0x4000) as usize;
            apply_nca_aes_ctr(
                body_key,
                &ctr_le,
                sec_off,
                &mut plain_payload[rel..rel + sec_len as usize],
            );
            ncz_sections.push((sec_off, sec_len, 3u64, *body_key, ctr_le));
        }

        let mut out = Vec::new();
        out.extend_from_slice(&nca_bytes[0..0x4000]);
        out.extend_from_slice(b"NCZSECTN");
        out.extend_from_slice(&(ncz_sections.len() as u64).to_le_bytes());
        for (off, sz, ctype, key, ctr_le) in ncz_sections {
            out.extend_from_slice(&off.to_le_bytes());
            out.extend_from_slice(&sz.to_le_bytes());
            out.extend_from_slice(&ctype.to_le_bytes());
            out.extend_from_slice(&0u64.to_le_bytes());
            out.extend_from_slice(&key);
            let mut ctr16 = [0u8; 16];
            ctr16[0..8].copy_from_slice(&ctr_le);
            out.extend_from_slice(&ctr16);
        }

        if use_block_mode {
            let block_exp = 14u8; // 16 KiB blocks
            let block_size = 1usize << block_exp;
            let num_blocks = plain_payload.len().div_ceil(block_size);
            let mut compressed_blocks = Vec::with_capacity(num_blocks);
            for chunk in plain_payload.chunks(block_size) {
                let comp = zstd::stream::encode_all(chunk, 3).unwrap();
                if comp.len() < chunk.len() {
                    compressed_blocks.push(comp);
                } else {
                    compressed_blocks.push(chunk.to_vec());
                }
            }
            out.extend_from_slice(b"NCZBLOCK");
            out.push(2); // version
            out.push(1); // type = zstd
            out.push(0); // unused
            out.push(block_exp);
            out.extend_from_slice(&(num_blocks as u32).to_le_bytes());
            out.extend_from_slice(&(plain_payload.len() as u64).to_le_bytes());
            for blk in &compressed_blocks {
                out.extend_from_slice(&(blk.len() as u32).to_le_bytes());
            }
            for blk in &compressed_blocks {
                out.extend_from_slice(blk);
            }
        } else {
            let comp = zstd::stream::encode_all(&plain_payload[..], 3).unwrap();
            out.extend_from_slice(&comp);
        }
        out
    }

    fn build_xci_bytes(secure_files: &[(&str, &[u8])], key_area_prefix: bool) -> Vec<u8> {
        let secure_hfs0 = build_hfs0_bytes(secure_files);
        let root_hfs0 = build_hfs0_bytes(&[("secure", &secure_hfs0)]);
        let prefix = if key_area_prefix { 0x1000usize } else { 0usize };
        let root_hfs0_rel = 0xF000usize;
        let mut xci = vec![0u8; prefix + root_hfs0_rel];
        let head = prefix + 0x100;
        xci[head..head + 4].copy_from_slice(b"HEAD");
        xci[head + 0x30..head + 0x38].copy_from_slice(&(root_hfs0_rel as u64).to_le_bytes());
        xci[head + 0x38..head + 0x40].copy_from_slice(&(0x200u64).to_le_bytes());
        xci.extend_from_slice(&root_hfs0);
        xci
    }

    /// Minimal pure-Rust Copy-codec `.7z` archive builder (CRC32-valid, readable by `sevenz_rust`).
    fn build_minimal_7z_copy(files: &[(&str, &[u8])]) -> Vec<u8> {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xFFFF_FFFFu32;
            for &b in data {
                crc ^= b as u32;
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
            !crc
        }
        fn write_7z_u64(out: &mut Vec<u8>, val: u64) {
            if val < 0x80 {
                out.push(val as u8);
            } else if val < 0x4000 {
                out.push(0x80 | ((val >> 8) as u8));
                out.push((val & 0xFF) as u8);
            } else {
                out.push(0xC0 | ((val >> 16) as u8));
                out.push((val & 0xFF) as u8);
                out.push(((val >> 8) & 0xFF) as u8);
            }
        }

        let mut packed = Vec::new();
        for (_, data) in files {
            packed.extend_from_slice(data);
        }

        // Build Header (unencoded)
        let mut hdr = Vec::new();
        hdr.push(0x01); // kHeader
        // kMainStreamsInfo
        hdr.push(0x04);
        // kPackInfo
        hdr.push(0x06);
        write_7z_u64(&mut hdr, 0); // pack_pos
        write_7z_u64(&mut hdr, 1); // num_pack_streams
        hdr.push(0x09); // kSize
        write_7z_u64(&mut hdr, packed.len() as u64);
        hdr.push(0x00); // kEnd PackInfo

        // kUnPackInfo
        hdr.push(0x07);
        hdr.push(0x0B); // kFolder
        write_7z_u64(&mut hdr, 1); // num_folders
        hdr.push(0x00); // external = 0
        // Folder 0: 1 coder = Copy (id = [0x00])
        write_7z_u64(&mut hdr, 1);
        hdr.push(0x01); // flags: id_size=1, simple, no props
        hdr.push(0x00); // Copy codec ID
        hdr.push(0x0C); // kCodersUnPackSize
        write_7z_u64(&mut hdr, packed.len() as u64);
        hdr.push(0x00); // kEnd UnPackInfo

        // kSubStreamsInfo
        hdr.push(0x08);
        hdr.push(0x0D); // kNumUnPackStream
        write_7z_u64(&mut hdr, files.len() as u64);
        if files.len() > 1 {
            hdr.push(0x09); // kSize (N-1 sizes)
            for (_, data) in &files[..files.len() - 1] {
                write_7z_u64(&mut hdr, data.len() as u64);
            }
        }
        hdr.push(0x0A); // kCRC
        hdr.push(0x01); // all_defined = 1
        for (_, data) in files {
            hdr.extend_from_slice(&crc32(data).to_le_bytes());
        }
        hdr.push(0x00); // kEnd SubStreamsInfo
        hdr.push(0x00); // kEnd MainStreamsInfo

        // kFilesInfo
        hdr.push(0x05);
        write_7z_u64(&mut hdr, files.len() as u64);
        // kName (UTF-16LE NUL-terminated)
        let mut names_bytes = vec![0x00u8]; // external = 0
        for (name, _) in files {
            for u in name.encode_utf16() {
                names_bytes.extend_from_slice(&u.to_le_bytes());
            }
            names_bytes.extend_from_slice(&0u16.to_le_bytes());
        }
        hdr.push(0x11); // kName
        write_7z_u64(&mut hdr, names_bytes.len() as u64);
        hdr.extend_from_slice(&names_bytes);
        hdr.push(0x00); // kEnd FilesInfo
        hdr.push(0x00); // kEnd Header

        // StartHeader (20 bytes)
        let mut start_hdr = Vec::with_capacity(20);
        start_hdr.extend_from_slice(&(packed.len() as u64).to_le_bytes());
        start_hdr.extend_from_slice(&(hdr.len() as u64).to_le_bytes());
        start_hdr.extend_from_slice(&crc32(&hdr).to_le_bytes());

        let mut out = Vec::with_capacity(32 + packed.len() + hdr.len());
        out.extend_from_slice(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]);
        out.extend_from_slice(&[0x00, 0x04]); // version 0.4
        out.extend_from_slice(&crc32(&start_hdr).to_le_bytes());
        out.extend_from_slice(&start_hdr);
        out.extend_from_slice(&packed);
        out.extend_from_slice(&hdr);
        out
    }

    #[test]
    fn test_nintendo_xts_roundtrip_sectors_0_to_5() {
        let tk = TestKeys::sample();
        let mut plain = [0u8; NCA_HEADER_SIZE];
        for (i, b) in plain.iter_mut().enumerate() {
            *b = ((i * 37 + 13) & 0xFF) as u8;
        }
        plain[0x200..0x204].copy_from_slice(b"NCA3");

        // NCA3 round-trip across sectors 0..5
        let encrypted = encrypt_nca3_header_test(&plain, &tk.header_key, false);
        assert_ne!(&encrypted[0x200..0x204], b"NCA3");
        // Verify distinct tweaks produce different ciphertexts for identical plaintext sectors
        let mut same_plain = [0x5Au8; NCA_HEADER_SIZE];
        same_plain[0x200..0x204].copy_from_slice(b"NCA3");
        let same_enc = encrypt_nca3_header_test(&same_plain, &tk.header_key, false);
        assert_ne!(&same_enc[0x400..0x600], &same_enc[0x600..0x800]);
        assert_ne!(&same_enc[0x800..0xA00], &same_enc[0xA00..0xC00]);

        let decrypted = decrypt_nca_header(&encrypted, &tk.header_key).unwrap();
        assert_eq!(decrypted, plain);

        // Wrong header_key must fail cleanly
        let mut bad_key = tk.header_key;
        bad_key[0] ^= 0xFF;
        assert!(decrypt_nca_header(&encrypted, &bad_key).is_err());

        // NCA2 legacy sector 0 numbering for FS headers
        let mut plain_nca2 = plain;
        plain_nca2[0x200..0x204].copy_from_slice(b"NCA2");
        let enc_nca2 = encrypt_nca3_header_test(&plain_nca2, &tk.header_key, true);
        let dec_nca2 = decrypt_nca_header(&enc_nca2, &tk.header_key).unwrap();
        assert_eq!(dec_nca2, plain_nca2);
    }

    #[test]
    fn test_prod_keys_derivation_and_debug_never_leaks_secrets() {
        let tmp = TempDir::new().unwrap();
        let mk0 = [0x10u8; 16];
        let mk9 = [0x99u8; 16];
        let kek_src = [0x21u8; 16];
        let key_src = [0x32u8; 16];
        let app_src = [0x43u8; 16];
        let tk_src = [0x54u8; 16];
        let hdr_kek_src = [0x65u8; 16];
        let hdr_key_src = [0x76u8; 32];

        let pk_path = tmp.path().join("prod.keys");
        fs::write(
            &pk_path,
            format!(
                "master_key_00 = {}\nmaster_key_09 = {}\naes_kek_generation_source = {}\naes_key_generation_source = {}\nkey_area_key_application_source = {}\ntitlekek_source = {}\nheader_kek_source = {}\nheader_key_source = {}\n",
                hex::encode(mk0),
                hex::encode(mk9),
                hex::encode(kek_src),
                hex::encode(key_src),
                hex::encode(app_src),
                hex::encode(tk_src),
                hex::encode(hdr_kek_src),
                hex::encode(hdr_key_src),
            ),
        )
        .unwrap();

        let ks = KeySet::load_from_file(&pk_path).unwrap();
        assert!(ks.header_key().is_some());
        assert!(ks.key_area_key(0, 9).is_some());
        assert!(ks.titlekek(9).is_some());

        // Verify Debug output NEVER contains hex of any key material
        let dbg = format!("{ks:?}");
        assert!(!dbg.contains(&hex::encode(mk0)));
        assert!(!dbg.contains(&hex::encode(mk9)));
        assert!(!dbg.contains(&hex::encode(hdr_key_src)));
    }

    #[test]
    fn test_synthetic_nsp_with_ticket_and_control_icon_end_to_end() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        let main_bytes = b"NSO0_SYNTHETIC_ACNH_MAIN_BINARY_PAYLOAD_1234567890";
        let sdk_bytes = b"NSO0_SYNTHETIC_ACNH_SDK_BINARY_PAYLOAD_ABCDEFGHIJ";
        let npdm_bytes = b"META_SYNTHETIC_NPDM";
        let rom_rstb = b"RSTB_SYNTHETIC_RESOURCE_SIZE_TABLE_DATA";
        let rom_msg = b"MSBT_HELLO_VILLAGER_FROM_ROMFS";
        let icon_bytes = b"\xFF\xD8\xFF\xE0FAKE_JPEG_ICON_AMERICAN_ENGLISH\xFF\xD9";

        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        let rights_id: [u8; 16] = [
            0x01, 0x00, 0x6F, 0x80, 0x02, 0x32, 0x60, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x0A,
        ];
        let title_key = [0xABu8; 16];
        let ctrl_key = [0xCDu8; 16];

        let (prog_nca, _) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            Some(rights_id),
            &title_key,
            &[
                ("main", main_bytes),
                ("sdk", sdk_bytes),
                ("main.npdm", npdm_bytes),
            ],
            &[
                ("System/Resource/ResourceSizeTable.srsizetable", rom_rstb),
                ("Message/String_USen.sarc", rom_msg),
            ],
            true, // Put Logo PFS0 BEFORE ExeFS to ensure we still pick true ExeFS!
            false,
        );
        let ctrl_nca = build_control_nca3(&tk, ACNH_TITLE_ID_SWITCH, &ctrl_key, icon_bytes);
        let tik_bytes = build_ticket_bytes(&rights_id, &title_key, &tk.titlekek_09, 9);

        let nsp_bytes = build_pfs0_bytes(&[
            ("01006f8002326000000000000000000a.tik", &tik_bytes),
            ("program.nca", &prog_nca),
            ("control.nca", &ctrl_nca),
        ]);
        let nsp_path = tmp.path().join("acnh_v100.nsp");
        fs::write(&nsp_path, &nsp_bytes).unwrap();

        // Inspect
        let insp = inspect_switch_source(&nsp_path, Some(&pk_path)).unwrap();
        assert_eq!(insp.detected_format, "nsp");
        assert!(insp.needs_prod_keys);
        assert!(insp.has_control_icon);
        assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));
        assert!(insp.estimated_romfs_bytes > 0);
        // Synthetic hash != real v1.0.0 hash -> clear diagnostic!
        assert!(!insp.is_valid_v100);
        assert!(insp.message.contains("main SHA-256"));

        // Strict public extract_switch_source MUST reject mismatched SHA-256 cleanly
        let cancel = AtomicBool::new(false);
        let strict_out = tmp.path().join("strict_out");
        let strict_err = extract_switch_source(
            &nsp_path,
            Some(&pk_path),
            &strict_out,
            &cancel,
            &mut |_, _, _| {},
        )
        .unwrap_err();
        assert!(strict_err.contains("SHA-256"));

        // End-to-end extraction with matching expected hashes
        let out_dir = tmp.path().join("extracted_nsp");
        let mut progress_ticks = 0usize;
        let dump = extract_switch_source_with_expected(
            &nsp_path,
            Some(&pk_path),
            &out_dir,
            &cancel,
            &mut |_, _, _| progress_ticks += 1,
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();

        assert!(progress_ticks > 0);
        assert_eq!(dump.main_sha256, main_sha);
        assert_eq!(dump.sdk_sha256, sdk_sha);
        assert_eq!(fs::read(dump.exefs_dir.join("main")).unwrap(), main_bytes);
        assert_eq!(fs::read(dump.exefs_dir.join("sdk")).unwrap(), sdk_bytes);
        assert_eq!(
            fs::read(dump.exefs_dir.join("main.npdm")).unwrap(),
            npdm_bytes
        );
        assert_eq!(
            fs::read(
                dump.romfs_dir
                    .join("System/Resource/ResourceSizeTable.srsizetable")
            )
            .unwrap(),
            rom_rstb
        );
        assert_eq!(
            fs::read(dump.romfs_dir.join("Message/String_USen.sarc")).unwrap(),
            rom_msg
        );
        let icon_path = dump.control_icon_path.expect("expected control icon");
        assert_eq!(fs::read(icon_path).unwrap(), icon_bytes);
    }

    #[test]
    fn test_synthetic_xci_standard_and_keyarea_prefixed() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        let main_bytes = b"XCI_MAIN_DATA_001";
        let sdk_bytes = b"XCI_SDK_DATA_002";
        let rom_bytes = b"XCI_ROMFS_LAYOUT_BYTES";
        let icon_bytes = b"XCI_CONTROL_ICON";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        let body_key = [0x33u8; 16];
        let ctrl_key = [0x44u8; 16];
        let (prog_nca, _) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None, // XCI uses key-area slot 2!
            &body_key,
            &[("main", main_bytes), ("sdk", sdk_bytes)],
            &[("Model/Player.bfres", rom_bytes)],
            false,
            false,
        );
        let ctrl_nca = build_control_nca3(&tk, ACNH_TITLE_ID_SWITCH, &ctrl_key, icon_bytes);

        for (label, prefixed) in [("std", false), ("prefixed", true)] {
            let xci_bytes = build_xci_bytes(
                &[("prog.nca", &prog_nca), ("ctrl.nca", &ctrl_nca)],
                prefixed,
            );
            let xci_path = tmp.path().join(format!("acnh_{label}.xci"));
            fs::write(&xci_path, &xci_bytes).unwrap();

            let insp = inspect_switch_source(&xci_path, Some(&pk_path)).unwrap();
            assert_eq!(insp.detected_format, "xci");
            assert!(insp.has_control_icon);
            assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));
            assert_eq!(insp.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

            let cancel = AtomicBool::new(false);
            let out_dir = tmp.path().join(format!("out_{label}"));
            let dump = extract_switch_source_with_expected(
                &xci_path,
                Some(&pk_path),
                &out_dir,
                &cancel,
                &mut |_, _, _| {},
                Some((&main_sha, &sdk_sha)),
            )
            .unwrap();
            assert_eq!(
                fs::read(dump.romfs_dir.join("Model/Player.bfres")).unwrap(),
                rom_bytes
            );
            assert_eq!(
                fs::read(dump.control_icon_path.unwrap()).unwrap(),
                icon_bytes
            );
        }
    }

    #[test]
    fn test_synthetic_nsz_nczblock_and_solid_zstd_and_xcz() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        // Use repeatable data large enough to span multiple 16 KiB NCZBLOCK chunks!
        let main_bytes = b"NSZ_MAIN_PAYLOAD_REPEAT_".repeat(1200);
        let sdk_bytes = b"NSZ_SDK_PAYLOAD_REPEAT_".repeat(800);
        let rom_big = b"ACNH_ROMFS_CHUNK_DATA_0123456789".repeat(2000);
        let icon_bytes = b"NSZ_ICON_BYTES";
        let main_sha = sha256_bytes(&main_bytes);
        let sdk_sha = sha256_bytes(&sdk_bytes);

        let body_key = [0x55u8; 16];
        let ctrl_key = [0x66u8; 16];
        let (prog_nca, sec_meta) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &body_key,
            &[("main", &main_bytes), ("sdk", &sdk_bytes)],
            &[("Sound/Bgm.bfstm", &rom_big)],
            false,
            false,
        );
        let ctrl_nca = build_control_nca3(&tk, ACNH_TITLE_ID_SWITCH, &ctrl_key, icon_bytes);

        // 1. Block-compressed NSZ (NCZBLOCK)
        let ncz_block = build_ncz_from_nca(&prog_nca, &sec_meta, &body_key, true);
        let nsz_block_path = tmp.path().join("acnh_block.nsz");
        fs::write(
            &nsz_block_path,
            build_pfs0_bytes(&[("program.ncz", &ncz_block), ("control.nca", &ctrl_nca)]),
        )
        .unwrap();

        let insp = inspect_switch_source(&nsz_block_path, Some(&pk_path)).unwrap();
        assert_eq!(insp.detected_format, "nsz");
        assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));
        assert!(insp.has_control_icon);

        let cancel = AtomicBool::new(false);
        let dump_block = extract_switch_source_with_expected(
            &nsz_block_path,
            Some(&pk_path),
            &tmp.path().join("out_nsz_block"),
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert_eq!(
            fs::read(dump_block.romfs_dir.join("Sound/Bgm.bfstm")).unwrap(),
            rom_big
        );

        // 2. Solid Zstd NSZ
        let ncz_solid = build_ncz_from_nca(&prog_nca, &sec_meta, &body_key, false);
        let nsz_solid_path = tmp.path().join("acnh_solid.nsz");
        fs::write(
            &nsz_solid_path,
            build_pfs0_bytes(&[("program.ncz", &ncz_solid), ("control.nca", &ctrl_nca)]),
        )
        .unwrap();

        let insp_solid = inspect_switch_source(&nsz_solid_path, Some(&pk_path)).unwrap();
        assert_eq!(insp_solid.detected_format, "nsz");
        assert_eq!(insp_solid.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp_solid.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

        let dump_solid = extract_switch_source_with_expected(
            &nsz_solid_path,
            Some(&pk_path),
            &tmp.path().join("out_nsz_solid"),
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert_eq!(
            fs::read(dump_solid.romfs_dir.join("Sound/Bgm.bfstm")).unwrap(),
            rom_big
        );

        // 3. Block-compressed XCZ
        let xcz_path = tmp.path().join("acnh.xcz");
        fs::write(
            &xcz_path,
            build_xci_bytes(&[("program.ncz", &ncz_block), ("control.nca", &ctrl_nca)], false),
        )
        .unwrap();
        let insp_xcz = inspect_switch_source(&xcz_path, Some(&pk_path)).unwrap();
        assert_eq!(insp_xcz.detected_format, "xcz");
        assert_eq!(insp_xcz.main_sha256.as_deref(), Some(main_sha.as_str()));
    }

    #[test]
    fn test_unpacked_folder_and_01_layout_and_no_redundant_copy() {
        let tmp = TempDir::new().unwrap();
        let main_bytes = b"FOLDER_MAIN";
        let sdk_bytes = b"FOLDER_SDK";
        let rom_bytes = b"FOLDER_ROMFS_RSTB";
        let icon_bytes = b"FOLDER_ICON";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        // Layout A: nested 1 level exefs/ + romfs/ + sibling control/
        let root_a = tmp.path().join("dump_a");
        fs::create_dir_all(root_a.join("ACNH/exefs")).unwrap();
        fs::create_dir_all(root_a.join("ACNH/romfs/System/Resource")).unwrap();
        fs::create_dir_all(root_a.join("ACNH/control")).unwrap();
        fs::write(root_a.join("ACNH/exefs/main"), main_bytes).unwrap();
        fs::write(root_a.join("ACNH/exefs/sdk"), sdk_bytes).unwrap();
        fs::write(
            root_a.join("ACNH/romfs/System/Resource/ResourceSizeTable.srsizetable"),
            rom_bytes,
        )
        .unwrap();
        fs::write(root_a.join("ACNH/control/icon_AmericanEnglish.dat"), icon_bytes).unwrap();

        let insp_a = inspect_switch_source(&root_a, None).unwrap();
        assert_eq!(insp_a.detected_format, "folder");
        assert!(!insp_a.needs_prod_keys);
        assert!(insp_a.has_control_icon);
        assert_eq!(insp_a.estimated_romfs_bytes, rom_bytes.len() as u64);
        assert_eq!(insp_a.main_sha256.as_deref(), Some(main_sha.as_str()));

        // extract_switch_source must return existing paths directly without duplicating romfs!
        let out_dir = tmp.path().join("should_stay_empty");
        let cancel = AtomicBool::new(false);
        let dump_a = extract_switch_source_with_expected(
            &root_a,
            None,
            &out_dir,
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert_eq!(dump_a.exefs_dir, root_a.join("ACNH/exefs"));
        assert_eq!(dump_a.romfs_dir, root_a.join("ACNH/romfs"));
        assert!(!out_dir.join("romfs").exists());

        // Layout B: nxdumptool / hactool `0/` + `1/`
        let root_b = tmp.path().join("dump_b");
        fs::create_dir_all(root_b.join("0")).unwrap();
        fs::create_dir_all(root_b.join("1/System/Resource")).unwrap();
        fs::write(root_b.join("0/main"), main_bytes).unwrap();
        fs::write(root_b.join("0/sdk"), sdk_bytes).unwrap();
        fs::write(
            root_b.join("1/System/Resource/ResourceSizeTable.srsizetable"),
            rom_bytes,
        )
        .unwrap();
        let insp_b = inspect_switch_source(&root_b, None).unwrap();
        assert_eq!(insp_b.detected_format, "folder");
        assert_eq!(insp_b.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp_b.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));
    }

    #[test]
    fn test_zip_unpacked_and_zip_slip_rejected_and_7z() {
        let tmp = TempDir::new().unwrap();
        let main_bytes = b"ZIP_MAIN_DATA";
        let sdk_bytes = b"ZIP_SDK_DATA";
        let rom_bytes = b"ZIP_ROMFS_DATA";
        let icon_bytes = b"ZIP_ICON_DATA";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        // Valid ZIP with unpacked exefs + romfs + control icon
        let zip_path = tmp.path().join("acnh_dump.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("acnh/exefs/main", opts).unwrap();
            zw.write_all(main_bytes).unwrap();
            zw.start_file("acnh/exefs/sdk", opts).unwrap();
            zw.write_all(sdk_bytes).unwrap();
            zw.start_file("acnh/romfs/System/test.bin", opts).unwrap();
            zw.write_all(rom_bytes).unwrap();
            zw.start_file("acnh/control/icon_AmericanEnglish.dat", opts)
                .unwrap();
            zw.write_all(icon_bytes).unwrap();
            zw.finish().unwrap();
        }

        let insp_zip = inspect_switch_source(&zip_path, None).unwrap();
        assert_eq!(insp_zip.detected_format, "zip");
        assert!(!insp_zip.needs_prod_keys);
        assert!(insp_zip.has_control_icon);
        assert_eq!(insp_zip.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp_zip.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

        let cancel = AtomicBool::new(false);
        let out_zip = tmp.path().join("out_zip");
        let dump_zip = extract_switch_source_with_expected(
            &zip_path,
            None,
            &out_zip,
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert_eq!(
            fs::read(dump_zip.romfs_dir.join("System/test.bin")).unwrap(),
            rom_bytes
        );
        assert_eq!(
            fs::read(dump_zip.control_icon_path.unwrap()).unwrap(),
            icon_bytes
        );

        // Malicious Zip-Slip archive MUST be rejected
        let evil_zip = tmp.path().join("evil.zip");
        {
            let f = File::create(&evil_zip).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("../../escape.txt", opts).unwrap();
            zw.write_all(b"evil").unwrap();
            zw.finish().unwrap();
        }
        assert!(inspect_switch_source(&evil_zip, None).is_err());

        // Valid Copy-codec .7z archive with unpacked exefs + romfs
        let sevenz_path = tmp.path().join("acnh_dump.7z");
        let sevenz_bytes = build_minimal_7z_copy(&[
            ("exefs/main", main_bytes),
            ("exefs/sdk", sdk_bytes),
            ("romfs/System/test.bin", rom_bytes),
        ]);
        fs::write(&sevenz_path, sevenz_bytes).unwrap();

        let insp_7z = inspect_switch_source(&sevenz_path, None).unwrap();
        assert_eq!(insp_7z.detected_format, "7z");
        assert!(!insp_7z.needs_prod_keys);
        assert_eq!(insp_7z.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp_7z.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

        let out_7z = tmp.path().join("out_7z");
        let dump_7z = extract_switch_source_with_expected(
            &sevenz_path,
            None,
            &out_7z,
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert_eq!(
            fs::read(dump_7z.romfs_dir.join("System/test.bin")).unwrap(),
            rom_bytes
        );
    }

    #[test]
    fn test_bktr_update_nca_rejected_and_loose_nca_dir_and_cancel() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        // BKTR Update NCA detection
        let (update_nca, _) = build_program_nca3(
            &tk,
            ACNH_UPDATE_TITLE_ID_SWITCH,
            None,
            &[0x11u8; 16],
            &[("main", b"M"), ("sdk", b"S")],
            &[("a.bin", b"A")],
            false,
            true,
        );
        let upd_path = tmp.path().join("update_v206.nca");
        fs::write(&upd_path, &update_nca).unwrap();

        let insp_upd = inspect_switch_source(&upd_path, Some(&pk_path)).unwrap();
        assert_eq!(insp_upd.detected_format, "nca");
        assert!(!insp_upd.is_valid_v100);
        assert!(insp_upd.message.contains("BKTR"));

        // Loose NCA directory + cancellation test
        let nca_dir = tmp.path().join("loose_ncas");
        fs::create_dir_all(&nca_dir).unwrap();
        let main_bytes = b"LOOSE_MAIN";
        let sdk_bytes = b"LOOSE_SDK";
        let (prog_nca, _) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &[0x22u8; 16],
            &[("main", main_bytes), ("sdk", sdk_bytes)],
            &[("test.dat", b"HELLO")],
            false,
            false,
        );
        fs::write(nca_dir.join("0001.nca"), &prog_nca).unwrap();

        let insp_dir = inspect_switch_source(&nca_dir, Some(&pk_path)).unwrap();
        assert_eq!(insp_dir.detected_format, "nca");
        assert_eq!(
            insp_dir.main_sha256.as_deref(),
            Some(sha256_bytes(main_bytes).as_str())
        );

        let cancelled = AtomicBool::new(true);
        let err = extract_switch_source_with_expected(
            &nca_dir,
            Some(&pk_path),
            &tmp.path().join("cancelled_out"),
            &cancelled,
            &mut |_, _, _| {},
            None,
        )
        .unwrap_err();
        assert!(err.contains("cancelled"));
    }

    #[test]
    fn test_zip_wrapping_nsp_and_superxci_prefers_base_v100() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        // Place prod.keys in source parent dir to also test discover_prod_keys auto-discovery!
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        let main_bytes = b"SUPER_BASE_MAIN_V100";
        let sdk_bytes = b"SUPER_BASE_SDK_V100";
        let rom_bytes = b"SUPER_BASE_ROMFS_DATA";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        let (base_nca, _) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &[0x31u8; 16],
            &[("main", main_bytes), ("sdk", sdk_bytes)],
            &[("System/base.dat", rom_bytes)],
            false,
            false,
        );
        let (upd_nca, _) = build_program_nca3(
            &tk,
            ACNH_UPDATE_TITLE_ID_SWITCH,
            None,
            &[0x32u8; 16],
            &[("main", b"UPDATE_MAIN"), ("sdk", b"UPDATE_SDK")],
            &[("System/upd.dat", b"UPD")],
            false,
            true,
        );

        // SuperXCI with both update BKTR NCA and base v1.0.0 NCA -> must choose base v1.0.0!
        let super_xci = build_xci_bytes(
            &[("update.nca", &upd_nca), ("base.nca", &base_nca)],
            false,
        );
        let super_xci_path = tmp.path().join("super.xci");
        fs::write(&super_xci_path, &super_xci).unwrap();

        assert_eq!(discover_prod_keys(&super_xci_path, None), Some(pk_path.clone()));
        let insp_super = inspect_switch_source(&super_xci_path, None).unwrap();
        assert_eq!(insp_super.detected_format, "xci");
        assert_eq!(insp_super.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp_super.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

        // ZIP wrapping NSP (Stored + Deflated)
        let nsp_bytes = build_pfs0_bytes(&[("base.nca", &base_nca)]);
        for (name, method) in [
            ("stored_nsp.zip", CompressionMethod::Stored),
            ("deflated_nsp.zip", CompressionMethod::Deflated),
        ] {
            let zpath = tmp.path().join(name);
            {
                let f = File::create(&zpath).unwrap();
                let mut zw = ZipWriter::new(f);
                let opts = SimpleFileOptions::default().compression_method(method);
                zw.start_file("release/acnh_base.nsp", opts).unwrap();
                zw.write_all(&nsp_bytes).unwrap();
                zw.finish().unwrap();
            }

            let insp = inspect_switch_source(&zpath, Some(&pk_path)).unwrap();
            assert_eq!(insp.detected_format, "zip");
            assert!(insp.needs_prod_keys);
            assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));

            let cancel = AtomicBool::new(false);
            let out = tmp.path().join(format!("out_{name}"));
            let dump = extract_switch_source_with_expected(
                &zpath,
                Some(&pk_path),
                &out,
                &cancel,
                &mut |_, _, _| {},
                Some((&main_sha, &sdk_sha)),
            )
            .unwrap();
            assert_eq!(
                fs::read(dump.romfs_dir.join("System/base.dat")).unwrap(),
                rom_bytes
            );
            // Staging directory must have been cleaned up automatically!
            assert!(!out.join("_archive_stage").exists());
        }
    }

    /// Helper to build a synthetic Program NCA3 with customizable first-section start offset
    /// (allowing testing `sections[0].offset > 0x4000` and `< 0x4000`).
    fn build_program_nca3_at_offset(
        tk: &TestKeys,
        body_key: &[u8; 16],
        first_section_offset: usize,
        exefs_files: &[(&str, &[u8])],
        romfs_files: &[(&str, &[u8])],
    ) -> (Vec<u8>, Vec<TestNcaSectionMeta>) {
        assert!(
            first_section_offset >= NCA_HEADER_SIZE
                && first_section_offset.is_multiple_of(0x200)
        );
        let exefs_pfs0 = build_pfs0_bytes(exefs_files);
        let romfs = build_romfs_bytes(romfs_files);

        let mut body = vec![0u8; first_section_offset];
        let mut plain_hdr = [0u8; NCA_HEADER_SIZE];
        plain_hdr[0x200..0x204].copy_from_slice(b"NCA3");
        plain_hdr[0x205] = 0; // Program
        plain_hdr[0x207] = 0; // Application
        plain_hdr[0x210..0x218].copy_from_slice(&ACNH_TITLE_ID_SWITCH.to_le_bytes());
        plain_hdr[0x220] = 10; // master_rev = 9
        let wrapped = aes128_ecb_encrypt_test(&tk.kak_app_09, body_key);
        plain_hdr[0x320..0x330].copy_from_slice(&wrapped);

        let mut sec_meta = Vec::new();

        // Section 0: ExeFS starting at first_section_offset
        {
            let start = first_section_offset;
            let pfs0_rel_off = 0x200u64;
            let sec_len = align_up(pfs0_rel_off as usize + exefs_pfs0.len(), 0x200);
            body.resize(start + sec_len, 0);
            body[start + pfs0_rel_off as usize..start + pfs0_rel_off as usize + exefs_pfs0.len()]
                .copy_from_slice(&exefs_pfs0);
            let ctr_le = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
            apply_nca_aes_ctr(body_key, &ctr_le, start as u64, &mut body[start..start + sec_len]);

            plain_hdr[0x240..0x244].copy_from_slice(&((start / 0x200) as u32).to_le_bytes());
            plain_hdr[0x244..0x248]
                .copy_from_slice(&(((start + sec_len) / 0x200) as u32).to_le_bytes());
            let fs = &mut plain_hdr[0x400..0x600];
            fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
            fs[0x02] = 1; // PFS0
            fs[0x03] = 2; // HierarchicalSha256
            fs[0x04] = 3; // AesCtr
            fs[0x40..0x48].copy_from_slice(&pfs0_rel_off.to_le_bytes());
            fs[0x48..0x50].copy_from_slice(&(exefs_pfs0.len() as u64).to_le_bytes());
            fs[0x140..0x148].copy_from_slice(&ctr_le);
            sec_meta.push((start as u64, sec_len as u64, ctr_le));
        }

        // Section 1: RomFS
        {
            let start = align_up(body.len().max(0x4000), 0x200);
            body.resize(start, 0);
            let lvl6_rel_off = 0x400u64;
            let sec_len = align_up(lvl6_rel_off as usize + romfs.len(), 0x200);
            body.resize(start + sec_len, 0);
            body[start + lvl6_rel_off as usize..start + lvl6_rel_off as usize + romfs.len()]
                .copy_from_slice(&romfs);
            let ctr_le = [0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87, 0x98];
            apply_nca_aes_ctr(body_key, &ctr_le, start as u64, &mut body[start..start + sec_len]);

            plain_hdr[0x250..0x254].copy_from_slice(&((start / 0x200) as u32).to_le_bytes());
            plain_hdr[0x254..0x258]
                .copy_from_slice(&(((start + sec_len) / 0x200) as u32).to_le_bytes());
            let fs = &mut plain_hdr[0x600..0x800];
            fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
            fs[0x02] = 0; // RomFS
            fs[0x03] = 3; // IVFC
            fs[0x04] = 3; // AesCtr
            fs[0x08..0x0C].copy_from_slice(b"IVFC");
            fs[0x0C..0x10].copy_from_slice(&0x20000u32.to_le_bytes());
            fs[0x10..0x14].copy_from_slice(&0x20u32.to_le_bytes());
            fs[0x14..0x18].copy_from_slice(&7u32.to_le_bytes());
            fs[0x90..0x98].copy_from_slice(&lvl6_rel_off.to_le_bytes());
            fs[0x98..0xA0].copy_from_slice(&(romfs.len() as u64).to_le_bytes());
            fs[0xA0..0xA4].copy_from_slice(&14u32.to_le_bytes());
            fs[0x140..0x148].copy_from_slice(&ctr_le);
            sec_meta.push((start as u64, sec_len as u64, ctr_le));
        }

        let total_len = body.len() as u64;
        plain_hdr[0x208..0x210].copy_from_slice(&total_len.to_le_bytes());
        let enc_hdr = encrypt_nca3_header_test(&plain_hdr, &tk.header_key, false);
        body[0..NCA_HEADER_SIZE].copy_from_slice(&enc_hdr);
        (body, sec_meta)
    }

    /// Build NCZ respecting NCZ spec: bytes 0..0x4000 are ALWAYS raw encrypted NCA prefix;
    /// compressed payload ALWAYS starts at 0x4000 and decrypts only section bytes >= 0x4000.
    fn build_spec_ncz_from_nca(
        nca_bytes: &[u8],
        sec_meta: &[(u64, u64, [u8; 8])],
        body_key: &[u8; 16],
        use_block_mode: bool,
    ) -> Vec<u8> {
        let mut plain_payload = nca_bytes[0x4000..].to_vec();
        let mut ncz_sections = Vec::new();
        for &(sec_off, sec_len, ctr_le) in sec_meta {
            let sec_end = sec_off + sec_len;
            if sec_end > 0x4000 {
                let dec_start = sec_off.max(0x4000);
                let rel_start = (dec_start - 0x4000) as usize;
                let rel_end = (sec_end - 0x4000) as usize;
                apply_nca_aes_ctr(
                    body_key,
                    &ctr_le,
                    dec_start,
                    &mut plain_payload[rel_start..rel_end],
                );
            }
            // Record the real NCA section offset (even when < 0x4000 or > 0x4000)
            ncz_sections.push((sec_off, sec_len, 3u64, *body_key, ctr_le));
        }

        let mut out = Vec::new();
        out.extend_from_slice(&nca_bytes[0..0x4000]);
        out.extend_from_slice(b"NCZSECTN");
        out.extend_from_slice(&(ncz_sections.len() as u64).to_le_bytes());
        for (off, sz, ctype, key, ctr_le) in ncz_sections {
            out.extend_from_slice(&off.to_le_bytes());
            out.extend_from_slice(&sz.to_le_bytes());
            out.extend_from_slice(&ctype.to_le_bytes());
            out.extend_from_slice(&0u64.to_le_bytes());
            out.extend_from_slice(&key);
            let mut ctr16 = [0u8; 16];
            ctr16[0..8].copy_from_slice(&ctr_le);
            out.extend_from_slice(&ctr16);
        }

        if use_block_mode {
            let block_exp = 14u8;
            let block_size = 1usize << block_exp;
            let num_blocks = plain_payload.len().div_ceil(block_size);
            let mut compressed_blocks = Vec::with_capacity(num_blocks);
            for chunk in plain_payload.chunks(block_size) {
                let comp = zstd::stream::encode_all(chunk, 3).unwrap();
                if comp.len() < block_size {
                    compressed_blocks.push(comp);
                } else {
                    compressed_blocks.push(chunk.to_vec());
                }
            }
            out.extend_from_slice(b"NCZBLOCK");
            out.push(2);
            out.push(1);
            out.push(0);
            out.push(block_exp);
            out.extend_from_slice(&(num_blocks as u32).to_le_bytes());
            out.extend_from_slice(&(plain_payload.len() as u64).to_le_bytes());
            for blk in &compressed_blocks {
                out.extend_from_slice(&(blk.len() as u32).to_le_bytes());
            }
            for blk in &compressed_blocks {
                out.extend_from_slice(blk);
            }
        } else {
            let comp = zstd::stream::encode_all(&plain_payload[..], 3).unwrap();
            out.extend_from_slice(&comp);
        }
        out
    }

    #[test]
    fn test_fix1_ncz_payload_base_gt_and_lt_0x4000() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);
        let body_key = [0x7Au8; 16];

        // Make `main` large enough (> 0x4000 bytes) so when ExeFS starts at 0x0C00, `main`
        // actively spans BOTH < 0x4000 (encrypted raw prefix) AND >= 0x4000 (plaintext payload)!
        let main_bytes: Vec<u8> = (0..20_000usize).map(|i| ((i * 73 + 19) & 0xFF) as u8).collect();
        let sdk_bytes = b"SDK_CROSS_BOUNDARY_DATA_1234567890".repeat(200);
        let rom_bytes = b"ROMFS_PAYLOAD_FIX1_VERIFICATION".repeat(100);
        let main_sha = sha256_bytes(&main_bytes);
        let sdk_sha = sha256_bytes(&sdk_bytes);

        for (label, first_off) in [("gt_0x4000", 0x8000usize), ("lt_0x4000", 0x0C00usize)] {
            let (nca_bytes, sec_meta) = build_program_nca3_at_offset(
                &tk,
                &body_key,
                first_off,
                &[("main", &main_bytes), ("sdk", &sdk_bytes)],
                &[("Data/test.bin", &rom_bytes)],
            );

            for (mode_name, block_mode) in [("block", true), ("solid", false)] {
                let ncz = build_spec_ncz_from_nca(&nca_bytes, &sec_meta, &body_key, block_mode);
                let ncz_path = tmp.path().join(format!("prog_{label}_{mode_name}.ncz"));
                fs::write(&ncz_path, &ncz).unwrap();

                // Directly verify payload_base == 0x4000
                let mut f = File::open(&ncz_path).unwrap();
                let parsed = parse_ncz_header(&mut f, 0, ncz.len() as u64).unwrap();
                assert_eq!(parsed.payload_base, NCZ_UNCOMPRESSED_HEADER_SIZE);

                let insp = inspect_switch_source(&ncz_path, Some(&pk_path)).unwrap();
                assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));
                assert_eq!(insp.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));
                assert!(!insp.verification_deferred);

                let cancel = AtomicBool::new(false);
                let out = tmp.path().join(format!("out_{label}_{mode_name}"));
                let dump = extract_switch_source_with_expected(
                    &ncz_path,
                    Some(&pk_path),
                    &out,
                    &cancel,
                    &mut |_, _, _| {},
                    Some((&main_sha, &sdk_sha)),
                )
                .unwrap();
                assert_eq!(fs::read(dump.exefs_dir.join("main")).unwrap(), main_bytes);
                assert_eq!(fs::read(dump.exefs_dir.join("sdk")).unwrap(), sdk_bytes);
                assert_eq!(fs::read(dump.romfs_dir.join("Data/test.bin")).unwrap(), rom_bytes);
            }
        }
    }

    #[test]
    fn test_fix2_nczblock_final_partial_block_comp_size_gt_expected_uncomp() {
        let tmp = TempDir::new().unwrap();
        let block_exp = 14u8;
        let block_size = 1usize << block_exp; // 16 KiB

        // Block 0: full 16 KiB block; Block 1: tiny 16-byte final partial block whose Zstd frame is > 16 bytes!
        let blk0_plain = vec![0x41u8; block_size];
        let blk1_plain: Vec<u8> = (0u8..16).map(|i| i.wrapping_mul(37).wrapping_add(5)).collect();
        let blk0_comp = zstd::stream::encode_all(&blk0_plain[..], 3).unwrap();
        let blk1_comp = zstd::stream::encode_all(&blk1_plain[..], 3).unwrap();
        assert!(
            blk1_comp.len() > blk1_plain.len(),
            "Expected Zstd frame ({}) > expected_uncomp ({})",
            blk1_comp.len(),
            blk1_plain.len()
        );

        let build_raw_nczblock = |blocks: &[Vec<u8>], decomp_size: u64| -> Vec<u8> {
            let mut out = vec![0u8; NCZ_UNCOMPRESSED_HEADER_SIZE as usize];
            out.extend_from_slice(b"NCZSECTN");
            out.extend_from_slice(&0u64.to_le_bytes()); // 0 sections
            out.extend_from_slice(b"NCZBLOCK");
            out.push(2);
            out.push(1);
            out.push(0);
            out.push(block_exp);
            out.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
            out.extend_from_slice(&decomp_size.to_le_bytes());
            for b in blocks {
                out.extend_from_slice(&(b.len() as u32).to_le_bytes());
            }
            for b in blocks {
                out.extend_from_slice(b);
            }
            out
        };

        let decomp_total = (blk0_plain.len() + blk1_plain.len()) as u64;
        let good_bytes = build_raw_nczblock(&[blk0_comp.clone(), blk1_comp], decomp_total);
        let good_path = tmp.path().join("partial_gt.ncz");
        fs::write(&good_path, &good_bytes).unwrap();

        let mut reader = NcaPayloadReader::open(
            &good_path,
            0,
            good_bytes.len() as u64,
            "partial_gt.ncz",
        )
        .unwrap();
        let mut read_back = vec![0u8; blk1_plain.len()];
        reader
            .read_raw_nca_at_with_progress(
                NCZ_UNCOMPRESSED_HEADER_SIZE + block_size as u64,
                &mut read_back,
                None,
                None,
            )
            .unwrap();
        assert_eq!(read_back, blk1_plain);

        // Reading 1 byte past decompressed_size must fail
        let mut oob = vec![0u8; blk1_plain.len() + 1];
        assert!(reader
            .read_raw_nca_at_with_progress(
                NCZ_UNCOMPRESSED_HEADER_SIZE + block_size as u64,
                &mut oob,
                None,
                None,
            )
            .is_err());

        // Mismatched Zstd decompressed length (e.g., Zstd expands to 24 bytes when expected_uncomp == 16) MUST be rejected!
        let bad_len_comp = zstd::stream::encode_all(&vec![0x55u8; 24][..], 3).unwrap();
        let bad_len_bytes = build_raw_nczblock(&[blk0_comp.clone(), bad_len_comp], decomp_total);
        let bad_len_path = tmp.path().join("bad_len.ncz");
        fs::write(&bad_len_path, &bad_len_bytes).unwrap();
        let mut bad_reader = NcaPayloadReader::open(
            &bad_len_path,
            0,
            bad_len_bytes.len() as u64,
            "bad_len.ncz",
        )
        .unwrap();
        let mut out_buf = vec![0u8; blk1_plain.len()];
        assert!(bad_reader
            .read_raw_nca_at_with_progress(
                NCZ_UNCOMPRESSED_HEADER_SIZE + block_size as u64,
                &mut out_buf,
                None,
                None,
            )
            .is_err());

        // Non-Zstd raw bytes with comp_size > expected_uncomp MUST also be rejected!
        let non_zstd_bytes = build_raw_nczblock(&[blk0_comp, vec![0x99u8; 24]], decomp_total);
        let non_zstd_path = tmp.path().join("non_zstd.ncz");
        fs::write(&non_zstd_path, &non_zstd_bytes).unwrap();
        let mut non_zstd_reader = NcaPayloadReader::open(
            &non_zstd_path,
            0,
            non_zstd_bytes.len() as u64,
            "non_zstd.ncz",
        )
        .unwrap();
        assert!(non_zstd_reader
            .read_raw_nca_at_with_progress(
                NCZ_UNCOMPRESSED_HEADER_SIZE + block_size as u64,
                &mut out_buf,
                None,
                None,
            )
            .is_err());
    }

    #[test]
    fn test_fix3_and_fix12_solid_nsz_logo_before_far_exefs_is_deferred() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);
        let body_key = [0x4Cu8; 16];

        // Build a synthetic Program NCA with Logo PFS0 at 0x4000 and ExeFS PFS0 declared at 300 MiB!
        // The Solid Zstd payload ONLY contains the small Logo section (~1 KiB); if inspect tried to
        // read ExeFS past MAX_SOLID_INSPECT_PREFIX_BYTES, it would fail with EOF instead of deferring!
        let logo_pfs0 = build_pfs0_bytes(&[("NintendoLogo.png", b"LOGO")]);
        let logo_start = 0x4000usize;
        let logo_pfs0_rel = 0x200u64;
        let logo_sec_len = align_up(logo_pfs0_rel as usize + logo_pfs0.len(), 0x200);
        let mut plain_payload = vec![0u8; logo_sec_len];
        plain_payload[logo_pfs0_rel as usize..logo_pfs0_rel as usize + logo_pfs0.len()]
            .copy_from_slice(&logo_pfs0);

        let far_exefs_start: u64 = 300 * 1024 * 1024;
        let far_exefs_len: u64 = 0x10000;

        let mut plain_hdr = [0u8; NCA_HEADER_SIZE];
        plain_hdr[0x200..0x204].copy_from_slice(b"NCA3");
        plain_hdr[0x205] = 0; // Program
        plain_hdr[0x210..0x218].copy_from_slice(&ACNH_TITLE_ID_SWITCH.to_le_bytes());
        plain_hdr[0x220] = 10;
        let wrapped = aes128_ecb_encrypt_test(&tk.kak_app_09, &body_key);
        plain_hdr[0x320..0x330].copy_from_slice(&wrapped);
        plain_hdr[0x208..0x210].copy_from_slice(&(far_exefs_start + far_exefs_len).to_le_bytes());

        // Section 0: Logo PFS0 at 0x4000
        plain_hdr[0x240..0x244].copy_from_slice(&((logo_start / 0x200) as u32).to_le_bytes());
        plain_hdr[0x244..0x248]
            .copy_from_slice(&(((logo_start + logo_sec_len) / 0x200) as u32).to_le_bytes());
        {
            let fs = &mut plain_hdr[0x400..0x600];
            fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
            fs[0x02] = 1; // PFS0
            fs[0x03] = 2; // HierarchicalSha256
            fs[0x04] = 3; // AesCtr
            fs[0x40..0x48].copy_from_slice(&logo_pfs0_rel.to_le_bytes());
            fs[0x48..0x50].copy_from_slice(&(logo_pfs0.len() as u64).to_le_bytes());
        }

        // Section 1: Far ExeFS PFS0 at 300 MiB
        plain_hdr[0x250..0x254]
            .copy_from_slice(&((far_exefs_start / 0x200) as u32).to_le_bytes());
        plain_hdr[0x254..0x258]
            .copy_from_slice(&(((far_exefs_start + far_exefs_len) / 0x200) as u32).to_le_bytes());
        {
            let fs = &mut plain_hdr[0x600..0x800];
            fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
            fs[0x02] = 1; // PFS0
            fs[0x03] = 2; // HierarchicalSha256
            fs[0x04] = 3; // AesCtr
            fs[0x40..0x48].copy_from_slice(&0x200u64.to_le_bytes());
            fs[0x48..0x50].copy_from_slice(&0x4000u64.to_le_bytes());
        }

        let enc_hdr = encrypt_nca3_header_test(&plain_hdr, &tk.header_key, false);
        let mut ncz = vec![0u8; NCZ_UNCOMPRESSED_HEADER_SIZE as usize];
        ncz[0..NCA_HEADER_SIZE].copy_from_slice(&enc_hdr);
        ncz.extend_from_slice(b"NCZSECTN");
        ncz.extend_from_slice(&1u64.to_le_bytes());
        ncz.extend_from_slice(&(logo_start as u64).to_le_bytes());
        ncz.extend_from_slice(&(logo_sec_len as u64).to_le_bytes());
        ncz.extend_from_slice(&3u64.to_le_bytes());
        ncz.extend_from_slice(&0u64.to_le_bytes());
        ncz.extend_from_slice(&body_key);
        ncz.extend_from_slice(&[0u8; 16]);
        ncz.extend_from_slice(&zstd::stream::encode_all(&plain_payload[..], 3).unwrap());

        let nsz_path = tmp.path().join("solid_logo_first.nsz");
        fs::write(&nsz_path, build_pfs0_bytes(&[("prog.ncz", &ncz)])).unwrap();

        let insp = inspect_switch_source(&nsz_path, Some(&pk_path)).unwrap();
        assert_eq!(insp.detected_format, "nsz");
        assert!(!insp.is_valid_v100);
        assert!(insp.verification_deferred);
        assert!(insp.main_sha256.is_none());
        assert!(insp.sdk_sha256.is_none());
    }

    #[test]
    fn test_fix4_extract_nca_bundle_cleans_stale_dirs_atomically() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        let main_bytes = b"FRESH_MAIN_V100";
        let sdk_bytes = b"FRESH_SDK_V100";
        let rom_bytes = b"FRESH_ROM_V100";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        let (prog_nca, _) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &[0x91u8; 16],
            &[("main", main_bytes), ("sdk", sdk_bytes)],
            &[("Data/fresh.dat", rom_bytes)],
            false,
            false,
        );
        let nsp_path = tmp.path().join("fresh_no_control.nsp");
        fs::write(&nsp_path, build_pfs0_bytes(&[("prog.nca", &prog_nca)])).unwrap();

        // Pre-populate stale files in exefs, romfs, and control
        let out_dir = tmp.path().join("extract_out");
        fs::create_dir_all(out_dir.join("exefs")).unwrap();
        fs::create_dir_all(out_dir.join("romfs")).unwrap();
        fs::create_dir_all(out_dir.join("control")).unwrap();
        fs::write(out_dir.join("exefs/stale_file"), b"STALE").unwrap();
        fs::write(out_dir.join("romfs/stale.bin"), b"STALE").unwrap();
        fs::write(out_dir.join("control/icon_Stale.dat"), b"STALE_ICON").unwrap();

        // Failed extraction (wrong hash) must clean _nca_stage and not leave half-swapped state
        let cancel = AtomicBool::new(false);
        assert!(extract_switch_source(
            &nsp_path,
            Some(&pk_path),
            &out_dir,
            &cancel,
            &mut |_, _, _| {},
        )
        .is_err());
        assert!(!out_dir.join("_nca_stage").exists());

        // Successful extraction must wipe stale exefs, romfs, AND control!
        let dump = extract_switch_source_with_expected(
            &nsp_path,
            Some(&pk_path),
            &out_dir,
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert!(!out_dir.join("_nca_stage").exists());
        assert!(!out_dir.join("exefs/stale_file").exists());
        assert!(!out_dir.join("romfs/stale.bin").exists());
        assert!(!out_dir.join("control").exists());
        assert!(dump.control_icon_path.is_none());
        assert_eq!(fs::read(dump.romfs_dir.join("Data/fresh.dat")).unwrap(), rom_bytes);
    }

    #[test]
    fn test_fix5_zip_unpacked_never_self_truncates_parent_control_icon() {
        let tmp = TempDir::new().unwrap();
        let main_bytes = b"ZIP_NOICON_MAIN";
        let sdk_bytes = b"ZIP_NOICON_SDK";
        let rom_bytes = b"ZIP_NOICON_ROM";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        let zip_path = tmp.path().join("no_icon.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("acnh/exefs/main", opts).unwrap();
            zw.write_all(main_bytes).unwrap();
            zw.start_file("acnh/exefs/sdk", opts).unwrap();
            zw.write_all(sdk_bytes).unwrap();
            zw.start_file("acnh/romfs/test.bin", opts).unwrap();
            zw.write_all(rom_bytes).unwrap();
            zw.finish().unwrap();
        }

        let out_dir = tmp.path().join("out_zip_noicon");
        let existing_icon = out_dir.join("control/icon_AmericanEnglish.dat");
        fs::create_dir_all(existing_icon.parent().unwrap()).unwrap();
        fs::write(&existing_icon, b"PREEXISTING_VALID_ICON_BYTES").unwrap();

        let cancel = AtomicBool::new(false);
        let dump = extract_switch_source_with_expected(
            &zip_path,
            None,
            &out_dir,
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert!(dump.control_icon_path.is_none());
        // Pre-existing out_dir/control/icon_*.dat MUST NOT be self-truncated to 0 bytes!
        assert_eq!(
            fs::read(&existing_icon).unwrap(),
            b"PREEXISTING_VALID_ICON_BYTES"
        );
    }

    #[test]
    fn test_fix6_extract_7z_safe_aborts_multifolder_on_error_and_cancel() {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xFFFF_FFFFu32;
            for &b in data {
                crc ^= b as u32;
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
            !crc
        }
        fn write_7z_u64(out: &mut Vec<u8>, val: u64) {
            if val < 0x80 {
                out.push(val as u8);
            } else if val < 0x4000 {
                out.push(0x80 | ((val >> 8) as u8));
                out.push((val & 0xFF) as u8);
            } else {
                out.push(0xC0 | ((val >> 16) as u8));
                out.push((val & 0xFF) as u8);
                out.push(((val >> 8) & 0xFF) as u8);
            }
        }
        // Build a 2-folder .7z (one folder per file, Copy codec)
        fn build_multifolder_7z_copy(files: &[(&str, &[u8])]) -> Vec<u8> {
            let mut packed = Vec::new();
            for (_, data) in files {
                packed.extend_from_slice(data);
            }
            let mut hdr = Vec::new();
            hdr.push(0x01); // kHeader
            hdr.push(0x04); // kMainStreamsInfo
            hdr.push(0x06); // kPackInfo
            write_7z_u64(&mut hdr, 0);
            write_7z_u64(&mut hdr, files.len() as u64);
            hdr.push(0x09); // kSize
            for (_, data) in files {
                write_7z_u64(&mut hdr, data.len() as u64);
            }
            hdr.push(0x00); // kEnd PackInfo

            hdr.push(0x07); // kUnPackInfo
            hdr.push(0x0B); // kFolder
            write_7z_u64(&mut hdr, files.len() as u64);
            hdr.push(0x00); // external = 0
            for _ in files {
                write_7z_u64(&mut hdr, 1); // 1 coder
                hdr.push(0x01); // id_size=1
                hdr.push(0x00); // Copy codec
            }
            hdr.push(0x0C); // kCodersUnPackSize
            for (_, data) in files {
                write_7z_u64(&mut hdr, data.len() as u64);
            }
            hdr.push(0x00); // kEnd UnPackInfo

            // kSubStreamsInfo (1 stream per folder)
            hdr.push(0x08);
            hdr.push(0x0D); // kNumUnPackStream
            for _ in files {
                write_7z_u64(&mut hdr, 1);
            }
            hdr.push(0x0A); // kCRC
            hdr.push(0x01); // all_defined = 1
            for (_, data) in files {
                hdr.extend_from_slice(&crc32(data).to_le_bytes());
            }
            hdr.push(0x00); // kEnd SubStreamsInfo
            hdr.push(0x00); // kEnd MainStreamsInfo

            hdr.push(0x05); // kFilesInfo
            write_7z_u64(&mut hdr, files.len() as u64);
            let mut names_bytes = vec![0x00u8];
            for (name, _) in files {
                for u in name.encode_utf16() {
                    names_bytes.extend_from_slice(&u.to_le_bytes());
                }
                names_bytes.extend_from_slice(&0u16.to_le_bytes());
            }
            hdr.push(0x11); // kName
            write_7z_u64(&mut hdr, names_bytes.len() as u64);
            hdr.extend_from_slice(&names_bytes);
            hdr.push(0x00); // kEnd FilesInfo
            hdr.push(0x00); // kEnd Header

            let mut start_hdr = Vec::with_capacity(20);
            start_hdr.extend_from_slice(&(packed.len() as u64).to_le_bytes());
            start_hdr.extend_from_slice(&(hdr.len() as u64).to_le_bytes());
            start_hdr.extend_from_slice(&crc32(&hdr).to_le_bytes());

            let mut out = Vec::with_capacity(32 + packed.len() + hdr.len());
            out.extend_from_slice(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]);
            out.extend_from_slice(&[0x00, 0x04]);
            out.extend_from_slice(&crc32(&start_hdr).to_le_bytes());
            out.extend_from_slice(&start_hdr);
            out.extend_from_slice(&packed);
            out.extend_from_slice(&hdr);
            out
        }

        let tmp = TempDir::new().unwrap();
        let sz_bytes = build_multifolder_7z_copy(&[
            ("first.bin", b"FOLDER_0_DATA"),
            ("second.bin", b"FOLDER_1_DATA"),
        ]);
        let sz_path = tmp.path().join("multi.7z");
        fs::write(&sz_path, &sz_bytes).unwrap();

        // Sanity check: normal extraction extracts both folders
        let ok_out = tmp.path().join("ok_out");
        let cancel_false = AtomicBool::new(false);
        extract_7z_safe(&sz_path, &ok_out, &cancel_false, &mut |_, _, _| {}).unwrap();
        assert_eq!(fs::read(ok_out.join("first.bin")).unwrap(), b"FOLDER_0_DATA");
        assert_eq!(fs::read(ok_out.join("second.bin")).unwrap(), b"FOLDER_1_DATA");

        // Error in folder 0 (pre-create directory at dest/first.bin so File::create fails)
        // MUST immediately abort the folder loop and NEVER extract folder 1 (second.bin),
        // while preserving the original extract_err message!
        let err_out = tmp.path().join("err_out");
        fs::create_dir_all(err_out.join("first.bin")).unwrap();
        let err = extract_7z_safe(&sz_path, &err_out, &cancel_false, &mut |_, _, _| {})
            .unwrap_err();
        assert!(err.contains("Не удалось создать"), "unexpected err: {err}");
        assert!(
            !err_out.join("second.bin").exists(),
            "folder 1 must NOT be extracted after folder 0 error"
        );

        // Cancel must preserve cancelled message and extract nothing
        let cancel_out = tmp.path().join("cancel_out");
        let cancel_true = AtomicBool::new(true);
        let cerr = extract_7z_safe(&sz_path, &cancel_out, &cancel_true, &mut |_, _, _| {})
            .unwrap_err();
        assert!(cerr.contains("cancelled"), "unexpected cancel err: {cerr}");
        assert!(!cancel_out.join("first.bin").exists());
        assert!(!cancel_out.join("second.bin").exists());
    }

    #[test]
    fn test_fix7_resolve_nca_body_key_no_off_by_one_titlekek_fallback() {
        let tmp = TempDir::new().unwrap();
        let pk_path = tmp.path().join("prod.keys");
        let tk8 = [0x88u8; 16];
        fs::write(&pk_path, format!("titlekek_08 = {}\n", hex::encode(tk8))).unwrap();

        let rights_id = [0x5Au8; 16];
        let true_body_key = [0xC3u8; 16];
        let tk9 = [0x99u8; 16];
        let enc_tk = aes128_ecb_encrypt_test(&tk9, &true_body_key);

        let nca = ParsedNcaHeader {
            content_type: 0,
            key_area_index: 0,
            master_rev: 9,
            nca_size: 0x10000,
            title_id: ACNH_TITLE_ID_SWITCH,
            rights_id,
            enc_key_area_slot2: [0u8; 16],
            sections: Vec::new(),
            is_bktr_update: false,
        };
        let mut tickets = HashMap::new();
        tickets.insert(
            rights_id,
            TicketInfo {
                rights_id,
                enc_title_key: enc_tk,
                title_key_type: 0,
                master_key_rev: 9,
            },
        );

        // Missing titlekek_09 MUST fail instead of silently using titlekek_08!
        let keys_no_tk = KeySet::load_from_file(&pk_path).unwrap();
        let err = resolve_nca_body_key(&nca, &keys_no_tk, &tickets).unwrap_err();
        assert!(err.contains("titlekek_09"), "unexpected err: {err}");

        // With title.keys fallback present, resolve_nca_body_key MUST recover the exact title key!
        fs::write(
            tmp.path().join("title.keys"),
            format!("{} = {}\n", hex::encode(rights_id), hex::encode(true_body_key)),
        )
        .unwrap();
        let keys_with_tk = KeySet::load_from_file(&pk_path).unwrap();
        let resolved = resolve_nca_body_key(&nca, &keys_with_tk, &tickets).unwrap();
        assert_eq!(resolved, true_body_key);
    }

    #[test]
    fn test_fix8_archive_first_entry_poisoning_and_depth_6_bfs() {
        let tmp = TempDir::new().unwrap();
        let main_bytes = b"REAL_MAIN_FIX8";
        let sdk_bytes = b"REAL_SDK_FIX8";
        let rom_bytes = b"REAL_ROM_FIX8";
        let main_sha = sha256_bytes(main_bytes);
        let sdk_sha = sha256_bytes(sdk_bytes);

        // Decoy dirs before the real dump must NOT poison archive layout detection
        let zip_path = tmp.path().join("decoy_first.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("aaa/exefs/main", opts).unwrap();
            zw.write_all(b"DECOY_ONLY_MAIN").unwrap();
            zw.start_file("bbb/exefs/main", opts).unwrap();
            zw.write_all(b"DECOY_NO_ROMFS_MAIN").unwrap();
            zw.start_file("bbb/exefs/sdk", opts).unwrap();
            zw.write_all(b"DECOY_NO_ROMFS_SDK").unwrap();
            zw.start_file("ccc/exefs/main", opts).unwrap();
            zw.write_all(main_bytes).unwrap();
            zw.start_file("ccc/exefs/sdk", opts).unwrap();
            zw.write_all(sdk_bytes).unwrap();
            zw.start_file("ccc/romfs/data.bin", opts).unwrap();
            zw.write_all(rom_bytes).unwrap();
            zw.finish().unwrap();
        }
        let insp = inspect_switch_source(&zip_path, None).unwrap();
        assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

        // Depth-6 unpacked folder (BFS up to depth 6)
        let deep_root = tmp.path().join("deep_unpacked");
        let deep_dump = deep_root.join("a/b/c/d/e/f");
        fs::create_dir_all(deep_dump.join("exefs")).unwrap();
        fs::create_dir_all(deep_dump.join("romfs")).unwrap();
        fs::write(deep_dump.join("exefs/main"), main_bytes).unwrap();
        fs::write(deep_dump.join("exefs/sdk"), sdk_bytes).unwrap();
        fs::write(deep_dump.join("romfs/data.bin"), rom_bytes).unwrap();

        let insp_deep = inspect_switch_source(&deep_root, None).unwrap();
        assert_eq!(insp_deep.detected_format, "folder");
        assert_eq!(insp_deep.main_sha256.as_deref(), Some(main_sha.as_str()));

        // Depth-5 nested NSP inside ZIP AND Depth-6 loose NCA folder
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);
        let (prog_nca, _) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &[0x61u8; 16],
            &[("main", main_bytes), ("sdk", sdk_bytes)],
            &[("a.bin", rom_bytes)],
            false,
            false,
        );
        let nsp_bytes = build_pfs0_bytes(&[("prog.nca", &prog_nca)]);
        let deep_zip = tmp.path().join("deep_nsp.zip");
        {
            let f = File::create(&deep_zip).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("l1/l2/l3/l4/l5/acnh.nsp", opts).unwrap();
            zw.write_all(&nsp_bytes).unwrap();
            zw.finish().unwrap();
        }
        let insp_deep_zip = inspect_switch_source(&deep_zip, Some(&pk_path)).unwrap();
        assert_eq!(insp_deep_zip.detected_format, "zip");
        assert_eq!(insp_deep_zip.main_sha256.as_deref(), Some(main_sha.as_str()));

        let deep_nca_root = tmp.path().join("deep_ncas");
        let deep_nca_dir = deep_nca_root.join("d1/d2/d3/d4/d5/d6");
        fs::create_dir_all(&deep_nca_dir).unwrap();
        fs::write(deep_nca_dir.join("prog.nca"), &prog_nca).unwrap();
        let insp_deep_nca = inspect_switch_source(&deep_nca_root, Some(&pk_path)).unwrap();
        assert_eq!(insp_deep_nca.detected_format, "nca");
        assert_eq!(insp_deep_nca.main_sha256.as_deref(), Some(main_sha.as_str()));
    }

    #[test]
    fn test_fix9_inline_archive_inspect_respects_uncompressed_size_cap() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        // Create a tiny Deflated ZIP (< 200 KiB on disk) containing a 65 MiB zero-filled `.nsp`
        let zip_path = tmp.path().join("bomb_small_compressed.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("huge.nsp", opts).unwrap();
            let zero_chunk = vec![0u8; 1024 * 1024];
            for _ in 0..65 {
                zw.write_all(&zero_chunk).unwrap();
            }
            zw.finish().unwrap();
        }
        let disk_len = fs::metadata(&zip_path).unwrap().len();
        assert!(
            disk_len < 1024 * 1024,
            "expected highly compressed ZIP (<1 MiB), got {disk_len}"
        );

        // Must NOT inline-extract (which would unpack 65 MiB & fail parsing invalid zero NSP);
        // instead must defer verification cleanly!
        let insp = inspect_switch_source(&zip_path, Some(&pk_path)).unwrap();
        assert_eq!(insp.detected_format, "zip");
        assert!(insp.needs_prod_keys);
        assert!(!insp.is_valid_v100);
        assert!(insp.verification_deferred);
        assert!(insp.main_sha256.is_none());
    }

    #[test]
    fn test_fix10_extensionless_ncz_accepted() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);

        let main_bytes = b"EXTLESS_NCZ_MAIN_PAYLOAD".repeat(100);
        let sdk_bytes = b"EXTLESS_NCZ_SDK_PAYLOAD".repeat(100);
        let rom_bytes = b"EXTLESS_NCZ_ROM_PAYLOAD";
        let main_sha = sha256_bytes(&main_bytes);
        let sdk_sha = sha256_bytes(&sdk_bytes);
        let body_key = [0x82u8; 16];

        let (prog_nca, sec_meta) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &body_key,
            &[("main", &main_bytes), ("sdk", &sdk_bytes)],
            &[("Data/extless.bin", rom_bytes)],
            false,
            false,
        );
        let ncz = build_ncz_from_nca(&prog_nca, &sec_meta, &body_key, true);
        // No `.ncz` or `.nca` extension at all!
        let blob_path = tmp.path().join("01006f8002326000_program_blob");
        fs::write(&blob_path, &ncz).unwrap();

        let insp = inspect_switch_source(&blob_path, Some(&pk_path)).unwrap();
        assert_eq!(insp.detected_format, "nca");
        assert_eq!(insp.main_sha256.as_deref(), Some(main_sha.as_str()));
        assert_eq!(insp.sdk_sha256.as_deref(), Some(sdk_sha.as_str()));

        let cancel = AtomicBool::new(false);
        let out = tmp.path().join("out_extless");
        let dump = extract_switch_source_with_expected(
            &blob_path,
            Some(&pk_path),
            &out,
            &cancel,
            &mut |_, _, _| {},
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert_eq!(
            fs::read(dump.romfs_dir.join("Data/extless.bin")).unwrap(),
            rom_bytes
        );
    }

    #[test]
    fn test_fix11_validate_single_component_and_icon_size_cap() {
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            "C:evil",
            "a<b",
            "a>b",
            "a\"b",
            "a|b",
            "a?b",
            "a*b",
            "a\0b",
            "a\nb",
            "a\rb",
            "a\x01b",
            "a\x1fb",
        ] {
            assert!(
                validate_single_component(bad).is_err(),
                "expected rejection for {bad:?}"
            );
        }
        for good in ["main", "sdk", "icon_AmericanEnglish.dat", "Файл_01.bin"] {
            assert_eq!(validate_single_component(good).unwrap(), good);
        }

        // Icon size > 16 MiB in Control NCA RomFS metadata MUST be rejected without allocating!
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);
        let ctrl_key = [0xA5u8; 16];

        let mut romfs = build_romfs_bytes(&[("icon_AmericanEnglish.dat", b"TINY")]);
        // Patch the single file entry's data_size field (file_meta_offset + 0x10) to 17 MiB
        let file_meta_off = u64_le(&romfs, 0x38) as usize;
        let oversized: u64 = 17 * 1024 * 1024;
        romfs[file_meta_off + 0x10..file_meta_off + 0x18]
            .copy_from_slice(&oversized.to_le_bytes());

        let mut body = vec![0u8; 0x4000];
        let mut plain_hdr = [0u8; NCA_HEADER_SIZE];
        plain_hdr[0x200..0x204].copy_from_slice(b"NCA3");
        plain_hdr[0x205] = 2; // Control
        plain_hdr[0x210..0x218].copy_from_slice(&ACNH_TITLE_ID_SWITCH.to_le_bytes());
        plain_hdr[0x220] = 10;
        let wrapped = aes128_ecb_encrypt_test(&tk.kak_app_09, &ctrl_key);
        plain_hdr[0x320..0x330].copy_from_slice(&wrapped);

        let start = 0x4000usize;
        let lvl6_rel_off = 0x200u64;
        let sec_len = align_up(lvl6_rel_off as usize + romfs.len(), 0x200);
        body.resize(start + sec_len, 0);
        body[start + lvl6_rel_off as usize..start + lvl6_rel_off as usize + romfs.len()]
            .copy_from_slice(&romfs);
        let ctr_le = [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
        apply_nca_aes_ctr(&ctrl_key, &ctr_le, start as u64, &mut body[start..start + sec_len]);

        plain_hdr[0x240..0x244].copy_from_slice(&((start / 0x200) as u32).to_le_bytes());
        plain_hdr[0x244..0x248]
            .copy_from_slice(&(((start + sec_len) / 0x200) as u32).to_le_bytes());
        let fs = &mut plain_hdr[0x400..0x600];
        fs[0x00..0x02].copy_from_slice(&2u16.to_le_bytes());
        fs[0x02] = 0; // RomFS
        fs[0x03] = 3; // IVFC
        fs[0x04] = 3; // AesCtr
        fs[0x08..0x0C].copy_from_slice(b"IVFC");
        fs[0x14..0x18].copy_from_slice(&7u32.to_le_bytes());
        fs[0x90..0x98].copy_from_slice(&lvl6_rel_off.to_le_bytes());
        fs[0x98..0xA0].copy_from_slice(&(romfs.len() as u64).to_le_bytes());
        fs[0x140..0x148].copy_from_slice(&ctr_le);
        plain_hdr[0x208..0x210].copy_from_slice(&(body.len() as u64).to_le_bytes());
        let enc_hdr = encrypt_nca3_header_test(&plain_hdr, &tk.header_key, false);
        body[0..NCA_HEADER_SIZE].copy_from_slice(&enc_hdr);

        let ctrl_path = tmp.path().join("oversized_ctrl.nca");
        fs::write(&ctrl_path, &body).unwrap();
        let keys = KeySet::load_from_file(&pk_path).unwrap();
        let parsed = parse_nca_header_bytes(&plain_hdr).unwrap();
        let cand = NcaCandidate {
            file_path: ctrl_path,
            name: "oversized_ctrl.nca".to_string(),
            entry_base: 0,
            entry_len: body.len() as u64,
            header: parsed,
        };
        assert!(
            inspect_or_extract_control_icon(&cand, &keys, &HashMap::new(), None, None).is_none()
        );
    }

    #[test]
    fn test_fix12_solid_manual_nca_guard_and_romfs_skip_progress() {
        let tmp = TempDir::new().unwrap();
        let tk = TestKeys::sample();
        let pk_path = tmp.path().join("prod.keys");
        tk.write_prod_keys(&pk_path);
        let keys = KeySet::load_from_file(&pk_path).unwrap();

        // 1. content_type == 3 Manual NCA with Solid NCZ claiming > 64 MiB must be skipped without reading Zstd
        let manual_key = [0xB7u8; 16];
        let mut plain_hdr = [0u8; NCA_HEADER_SIZE];
        plain_hdr[0x200..0x204].copy_from_slice(b"NCA3");
        plain_hdr[0x205] = 3; // Manual NCA
        plain_hdr[0x210..0x218].copy_from_slice(&ACNH_TITLE_ID_SWITCH.to_le_bytes());
        plain_hdr[0x220] = 10;
        let wrapped = aes128_ecb_encrypt_test(&tk.kak_app_09, &manual_key);
        plain_hdr[0x320..0x330].copy_from_slice(&wrapped);
        plain_hdr[0x208..0x210].copy_from_slice(&(100u64 * 1024 * 1024).to_le_bytes());
        plain_hdr[0x240..0x244].copy_from_slice(&(0x4000u32 / 0x200).to_le_bytes());
        plain_hdr[0x244..0x248]
            .copy_from_slice(&((100u32 * 1024 * 1024) / 0x200).to_le_bytes());
        let fs = &mut plain_hdr[0x400..0x600];
        fs[0x02] = 0; // RomFS
        fs[0x03] = 3; // IVFC
        fs[0x04] = 3;
        fs[0x08..0x0C].copy_from_slice(b"IVFC");
        fs[0x14..0x18].copy_from_slice(&7u32.to_le_bytes());
        fs[0x90..0x98].copy_from_slice(&0x200u64.to_le_bytes());
        fs[0x98..0xA0].copy_from_slice(&(96u64 * 1024 * 1024).to_le_bytes());

        let enc_hdr = encrypt_nca3_header_test(&plain_hdr, &tk.header_key, false);
        let mut manual_ncz = vec![0u8; NCZ_UNCOMPRESSED_HEADER_SIZE as usize];
        manual_ncz[0..NCA_HEADER_SIZE].copy_from_slice(&enc_hdr);
        manual_ncz.extend_from_slice(b"NCZSECTN");
        manual_ncz.extend_from_slice(&0u64.to_le_bytes());
        // Valid Zstd header magic followed by empty frame — reading RomFS would fail if not guarded
        manual_ncz.extend_from_slice(&zstd::stream::encode_all(&[][..], 3).unwrap());
        let manual_path = tmp.path().join("manual_big.ncz");
        fs::write(&manual_path, &manual_ncz).unwrap();

        let cand = NcaCandidate {
            file_path: manual_path,
            name: "manual_big.ncz".to_string(),
            entry_base: 0,
            entry_len: manual_ncz.len() as u64,
            header: parse_nca_header_bytes(&plain_hdr).unwrap(),
        };
        assert!(
            inspect_or_extract_control_icon(&cand, &keys, &HashMap::new(), None, None).is_none()
        );

        // 2. Solid NCZ extraction MUST emit progress callbacks during parse_romfs_index skipping!
        let main_bytes = b"SOLID_PROG_MAIN".repeat(100);
        let sdk_bytes = b"SOLID_PROG_SDK".repeat(100);
        let rom_bytes = b"SOLID_PROG_ROMFS".repeat(100);
        let main_sha = sha256_bytes(&main_bytes);
        let sdk_sha = sha256_bytes(&sdk_bytes);
        let body_key = [0xC1u8; 16];
        let (prog_nca, sec_meta) = build_program_nca3(
            &tk,
            ACNH_TITLE_ID_SWITCH,
            None,
            &body_key,
            &[("main", &main_bytes), ("sdk", &sdk_bytes)],
            &[("Data/a.bin", &rom_bytes)],
            false,
            false,
        );
        let solid_ncz = build_ncz_from_nca(&prog_nca, &sec_meta, &body_key, false);
        let solid_nsz = tmp.path().join("progress_solid.nsz");
        fs::write(&solid_nsz, build_pfs0_bytes(&[("prog.ncz", &solid_ncz)])).unwrap();

        let mut saw_solid_romfs_skip_progress = false;
        let cancel = AtomicBool::new(false);
        extract_switch_source_with_expected(
            &solid_nsz,
            Some(&pk_path),
            &tmp.path().join("out_solid_prog"),
            &cancel,
            &mut |done, total, msg| {
                if msg.contains("потоковый NCZ") && total > 0 && done <= total {
                    saw_solid_romfs_skip_progress = true;
                }
            },
            Some((&main_sha, &sdk_sha)),
        )
        .unwrap();
        assert!(
            saw_solid_romfs_skip_progress,
            "Expected Solid NCZ parse_romfs_index skip progress callback"
        );
    }
}
