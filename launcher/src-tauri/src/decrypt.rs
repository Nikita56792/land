//! Extract Parhelio's NUSPacker WUP releases directly from the downloaded ZIP.
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use anyhow::{anyhow, bail, ensure, Context, Result};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use zip::ZipArchive;

// Public NUSPacker Settings.defaultEncryptionKey for homebrew content.
// No ticket decryption, Wii U common key or console-specific data is needed.
const CONTENT_KEY: &[u8; 16] = b"\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37";
const BLOCK: usize = 0x10000;
const HASH_HEADER: usize = 0x400;
const HASHED_BLOCK_PAYLOAD: usize = BLOCK - HASH_HEADER; // 0xFC00

// Explicit sane ceilings for WUP decompression (replaces fragile archive_len * 4 ratio check
// so well-compressed zero-padded hashed WUP ZIPs are never falsely rejected).
const MAX_TMD_BYTES: usize = 4 * 1024 * 1024;
const MAX_WUP_FST_BYTES: u64 = 32 * 1024 * 1024;
const MAX_WUP_ENTRY_BYTES: u64 = u32::MAX as u64;
const MAX_WUP_TOTAL_BYTES: u64 = 32 * 1024 * 1024 * 1024; // 32 GiB

#[cfg(any(windows, test))]
const WINDOWS_LONG_PATH_THRESHOLD: usize = 240;

const TRANSIENT_IO_DELAYS_MS: [u64; 6] = [25, 50, 100, 200, 400, 500];

type AesCbc = cbc::Decryptor<aes::Aes128>;

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Установка отменена (cancelled)");
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn is_windows_extended_or_device_prefix(wide: &[u16]) -> bool {
    wide.len() >= 4
        && wide[0] == b'\\' as u16
        && wide[1] == b'\\' as u16
        && (wide[2] == b'?' as u16 || wide[2] == b'.' as u16)
        && wide[3] == b'\\' as u16
}

/// Converts a normalized Windows UTF-16 path into an extended-length (`\\?\` or `\\?\UNC\`)
/// path when its length (plus `margin`) reaches or exceeds `WINDOWS_LONG_PATH_THRESHOLD` (240),
/// and ensures `/` never appears inside an extended-length path.
#[cfg(any(windows, test))]
fn windows_long_path_wide(wide: &[u16], margin: usize) -> Option<Vec<u16>> {
    let has_slash = wide.contains(&(b'/' as u16));
    let norm: Vec<u16> = wide
        .iter()
        .map(|&u| if u == b'/' as u16 { b'\\' as u16 } else { u })
        .collect();

    if is_windows_extended_or_device_prefix(&norm) {
        return has_slash.then_some(norm);
    }

    if norm.len().saturating_add(margin) < WINDOWS_LONG_PATH_THRESHOLD {
        return None;
    }

    if norm.len() >= 2 && norm[0] == b'\\' as u16 && norm[1] == b'\\' as u16 {
        let mut prefixed: Vec<u16> = "\\\\?\\UNC\\".encode_utf16().collect();
        prefixed.extend_from_slice(&norm[2..]);
        Some(prefixed)
    } else if norm.len() >= 3
        && u8::try_from(norm[0]).is_ok_and(|b| b.is_ascii_alphabetic())
        && norm[1] == b':' as u16
        && norm[2] == b'\\' as u16
    {
        let mut prefixed: Vec<u16> = "\\\\?\\".encode_utf16().collect();
        prefixed.extend_from_slice(&norm);
        Some(prefixed)
    } else {
        None
    }
}

#[cfg(windows)]
fn long_path_with_margin(path: &Path, margin: usize) -> Cow<'_, Path> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::Component;

    let raw_wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if is_windows_extended_or_device_prefix(&raw_wide) {
        if raw_wide.contains(&(b'/' as u16)) {
            let fixed: Vec<u16> = raw_wide
                .into_iter()
                .map(|u| if u == b'/' as u16 { b'\\' as u16 } else { u })
                .collect();
            return Cow::Owned(PathBuf::from(OsString::from_wide(&fixed)));
        }
        return Cow::Borrowed(path);
    }

    let abs = if path.is_absolute() {
        Cow::Borrowed(path)
    } else if let Ok(cwd) = std::env::current_dir() {
        Cow::Owned(cwd.join(path))
    } else {
        return Cow::Borrowed(path);
    };

    // Resolve `.` and `..` lexically without requiring the target to exist yet.
    let mut normalized = PathBuf::new();
    let mut normal_depth: usize = 0;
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

    let norm_wide: Vec<u16> = normalized.as_os_str().encode_wide().collect();
    match windows_long_path_wide(&norm_wide, margin) {
        Some(prefixed) => Cow::Owned(PathBuf::from(OsString::from_wide(&prefixed))),
        None if raw_wide.len().saturating_add(margin) >= WINDOWS_LONG_PATH_THRESHOLD => {
            Cow::Owned(normalized)
        }
        None => Cow::Borrowed(path),
    }
}

#[cfg(not(windows))]
#[inline]
fn long_path_with_margin(path: &Path, _margin: usize) -> Cow<'_, Path> {
    Cow::Borrowed(path)
}

#[inline]
fn long_path(path: &Path) -> Cow<'_, Path> {
    long_path_with_margin(path, 0)
}

/// Joins a `/`-separated relative path onto `root` segment-by-segment so `/` is
/// never embedded inside a Windows `\\?\` path.
fn join_rel_segments(root: &Path, rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    for seg in rel.split('/') {
        if !seg.is_empty() {
            p.push(seg);
        }
    }
    p
}

#[cfg(any(windows, test))]
fn is_transient_io_code(raw_os_error: Option<i32>) -> bool {
    // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32),
    // ERROR_LOCK_VIOLATION (33), ERROR_USER_MAPPED_FILE (1224)
    matches!(raw_os_error, Some(5 | 32 | 33 | 1224))
}

fn is_transient_io_error(err: &io::Error) -> bool {
    #[cfg(windows)]
    {
        is_transient_io_code(err.raw_os_error())
            || err.kind() == io::ErrorKind::PermissionDenied
    }
    #[cfg(not(windows))]
    {
        let _ = err;
        false
    }
}

fn retry_transient_io_with<T, F, P>(
    cancel: Option<&AtomicBool>,
    mut is_retryable: P,
    mut op: F,
) -> io::Result<T>
where
    F: FnMut() -> io::Result<T>,
    P: FnMut(&io::Error) -> bool,
{
    for attempt in 0..=TRANSIENT_IO_DELAYS_MS.len() {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Установка отменена (cancelled)",
            ));
        }
        match op() {
            Ok(val) => return Ok(val),
            Err(err) => {
                if attempt < TRANSIENT_IO_DELAYS_MS.len() && is_retryable(&err) {
                    let delay_ms = TRANSIENT_IO_DELAYS_MS[attempt];
                    let mut slept = 0u64;
                    while slept < delay_ms {
                        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                            return Err(io::Error::new(
                                io::ErrorKind::Interrupted,
                                "Установка отменена (cancelled)",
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
    unreachable!()
}

fn retry_transient_io<T, F>(cancel: Option<&AtomicBool>, op: F) -> io::Result<T>
where
    F: FnMut() -> io::Result<T>,
{
    retry_transient_io_with(cancel, is_transient_io_error, op)
}

fn remove_dir_all_resilient(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    let target = long_path_with_margin(path, WINDOWS_LONG_PATH_THRESHOLD);
    #[cfg(not(windows))]
    let target = long_path(path);

    retry_transient_io(None, || match fs::remove_dir_all(&target) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    })
}

/// Staging directory RAII guard that cleans up with `long_path` + `retry_transient_io`
/// on error/cancellation, and disarms cleanly after `rename` succeeds so `TempDir::drop`
/// can never race with the moved directory.
struct StageDir {
    path: Option<PathBuf>,
}

impl StageDir {
    fn new_in(parent: &Path, cancel: &AtomicBool) -> Result<Self> {
        let effective_parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        let parent_lp = long_path_with_margin(effective_parent, 40);
        let stage = retry_transient_io(Some(cancel), || {
            tempfile::Builder::new()
                .prefix(".parhelio-decrypt-")
                .tempdir_in(&parent_lp)
        })
        .with_context(|| {
            format!(
                "Не удалось создать временную папку расшифровки в '{}'",
                effective_parent.display()
            )
        })?;
        // Disarm tempfile::TempDir immediately and manage cleanup ourselves with
        // Windows long_path + transient AV lock retry semantics.
        let path = stage.keep();
        Ok(Self { path: Some(path) })
    }

    fn path(&self) -> &Path {
        self.path.as_deref().expect("StageDir already disarmed")
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for StageDir {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = remove_dir_all_resilient(&path);
        }
    }
}

/// Normalizes ZIP entry paths from Windows (`\`), redundant slashes, and leading `./` or `/`.
fn normalize_zip_entry(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut collapsed = String::with_capacity(replaced.len());
    let mut prev_slash = false;
    for ch in replaced.chars() {
        if ch == '/' {
            if !prev_slash {
                collapsed.push('/');
                prev_slash = true;
            }
        } else {
            collapsed.push(ch);
            prev_slash = false;
        }
    }
    let mut s = collapsed.as_str();
    loop {
        if let Some(rest) = s.strip_prefix("./") {
            s = rest;
        } else if let Some(rest) = s.strip_prefix('/') {
            s = rest;
        } else {
            break;
        }
    }
    s.to_owned()
}

struct ZipEntryRef {
    index: usize,
    normalized: String,
}

/// Case-insensitive, separator-normalized index of WUP ZIP entries (`title.tmd`,
/// `title.tik`, `*.app`, `*.h3`, etc.).
struct ZipIndex {
    by_lower: HashMap<String, ZipEntryRef>,
    tmd_prefixes: Vec<String>,
}

impl ZipIndex {
    fn from_archive(zip: &ZipArchive<File>) -> Self {
        let mut by_lower = HashMap::with_capacity(zip.len());
        let mut tmd_prefixes = Vec::new();
        for index in 0..zip.len() {
            let Some(raw) = zip.name_for_index(index) else {
                continue;
            };
            let normalized = normalize_zip_entry(raw);
            if normalized.is_empty() || normalized.ends_with('/') {
                continue;
            }
            if normalized
                .split('/')
                .next()
                .is_some_and(|seg| seg.eq_ignore_ascii_case("__MACOSX"))
            {
                continue;
            }
            let lower = normalized.to_ascii_lowercase();
            let (prefix_lower, file_lower) = match lower.rfind('/') {
                Some(pos) => (&lower[..=pos], &lower[pos + 1..]),
                None => ("", lower.as_str()),
            };
            if file_lower == "title.tmd" {
                tmd_prefixes.push(prefix_lower.to_owned());
            }
            by_lower.entry(lower).or_insert(ZipEntryRef { index, normalized });
        }
        Self {
            by_lower,
            tmd_prefixes,
        }
    }

    fn unique_tmd_prefix(&self) -> Result<String> {
        match self.tmd_prefixes.as_slice() {
            [] => bail!("WUP: в архиве отсутствует обязательный файл title.tmd"),
            [prefix] => Ok(prefix.clone()),
            many => bail!(
                "WUP: найдено несколько файлов title.tmd ({} шт. — несколько игр в архиве)",
                many.len()
            ),
        }
    }

    fn find(&self, prefix: &str, file_name: &str) -> Option<&ZipEntryRef> {
        let norm_prefix = normalize_zip_entry(prefix).to_ascii_lowercase();
        let key = format!("{norm_prefix}{}", file_name.to_ascii_lowercase());
        self.by_lower.get(&key)
    }
}

fn read_small(
    zip: &mut ZipArchive<File>,
    index: &ZipIndex,
    prefix: &str,
    file_name: &str,
    max: usize,
) -> Result<(Vec<u8>, String)> {
    let entry_ref = index.find(prefix, file_name).ok_or_else(|| {
        anyhow!("WUP: в архиве отсутствует обязательный файл '{prefix}{file_name}'")
    })?;
    let entry_idx = entry_ref.index;
    let display_name = entry_ref.normalized.clone();
    let entry = zip.by_index(entry_idx).with_context(|| {
        format!("WUP: не удалось открыть файл '{display_name}' в ZIP-архиве (архив повреждён)")
    })?;
    let mut bytes = vec![];
    entry
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .with_context(|| {
            format!("WUP: не удалось прочитать '{display_name}' из ZIP-архива (файл повреждён)")
        })?;
    ensure!(
        !bytes.is_empty(),
        "WUP: файл '{display_name}' пуст (0 байт)"
    );
    ensure!(
        bytes.len() <= max,
        "WUP: файл '{display_name}' превышает допустимый размер ({} байт > лимита {max} байт)",
        bytes.len()
    );
    Ok((bytes, display_name))
}

#[derive(Debug)]
struct Content {
    id: u32,
    index: u16,
    hashed: bool,
    size: u64,
    digest: [u8; 20],
}

impl Content {
    fn logical_size(&self) -> u64 {
        if self.hashed {
            (self.size / BLOCK as u64) * HASHED_BLOCK_PAYLOAD as u64
        } else {
            self.size
        }
    }
}

fn contents(tmd: &[u8], title_id: &str) -> Result<Vec<Content>> {
    ensure!(tmd.len() >= 0xb04, "WUP: отсутствует таблица TMD");
    let actual_title_id = hex::encode(&tmd[0x18c..0x194]).to_ascii_uppercase();
    ensure!(
        actual_title_id.eq_ignore_ascii_case(title_id),
        "WUP: Title ID в title.tmd ({actual_title_id}) отличается от ожидаемого ({})",
        title_id.to_ascii_uppercase()
    );
    let count = u16::from_be_bytes([tmd[0x1de], tmd[0x1df]]) as usize;
    let records = tmd
        .get(0xb04..0xb04 + count * 48)
        .context("WUP: неполная TMD")?;
    let info = &tmd[0x204..0xb04];
    ensure!(
        count > 0 && Sha256::digest(info)[..] == tmd[0x1e4..0x204],
        "WUP: повреждена TMD"
    );
    let mut verified = 0;
    for group in info.as_chunks::<36>().0 {
        let start = u16::from_be_bytes([group[0], group[1]]) as usize;
        let len = u16::from_be_bytes([group[2], group[3]]) as usize;
        if len == 0 {
            continue;
        }
        ensure!(
            start == verified && start + len <= count,
            "WUP: диапазон TMD"
        );
        let digest = Sha256::digest(&records[start * 48..(start + len) * 48]);
        ensure!(digest[..] == group[4..], "WUP: контрольная сумма TMD");
        verified += len;
    }
    ensure!(verified == count, "WUP: пропущены записи TMD");
    let mut entries = Vec::with_capacity(count);
    for row in records.as_chunks::<48>().0 {
        let index = u16::from_be_bytes([row[4], row[5]]);
        let size = u64::from_be_bytes(row[8..16].try_into()?);
        let hashed = row[7] & 2 != 0;
        ensure!(
            index as usize == entries.len()
                && size > 0
                && size <= MAX_WUP_ENTRY_BYTES
                && size % (if hashed { BLOCK as u64 } else { 16 }) == 0,
            "WUP: неподдерживаемая таблица данных"
        );
        entries.push(Content {
            id: u32_at(row, 0),
            index,
            hashed,
            size,
            digest: row[16..36].try_into()?,
        });
    }
    Ok(entries)
}

fn decrypt(cipher: &mut AesCbc, bytes: &mut [u8]) {
    for chunk in bytes.as_chunks_mut::<16>().0 {
        cipher.decrypt_block_mut(chunk.into());
    }
}

fn hashed_block<'a>(block: &'a mut [u8], n: usize, h3: &[u8]) -> Result<&'a [u8]> {
    ensure!(
        block.len() == BLOCK,
        "WUP: некорректный размер хешированного блока {n} ({} байт)",
        block.len()
    );
    let (hashes, data) = block.split_at_mut(HASH_HEADER);
    decrypt(
        &mut AesCbc::new(CONTENT_KEY.into(), &Default::default()),
        hashes,
    );
    let h0 = n % 16 * 20;
    let h1 = 0x140 + n / 16 % 16 * 20;
    let h2 = 0x280 + n / 256 % 16 * 20;
    let root = n / 4096 * 20;
    let data_iv = (&hashes[h0..h0 + 16]).into();
    decrypt(&mut AesCbc::new(CONTENT_KEY.into(), data_iv), data);
    ensure!(
        Sha1::digest(&*data)[..] == hashes[h0..h0 + 20]
            && Sha1::digest(&hashes[..0x140])[..] == hashes[h1..h1 + 20]
            && Sha1::digest(&hashes[0x140..0x280])[..] == hashes[h2..h2 + 20]
            && h3
                .get(root..root + 20)
                .is_some_and(|expected| Sha1::digest(&hashes[0x280..0x3c0])[..] == *expected),
        "WUP: не совпали хеши блока {n}"
    );
    Ok(data)
}

fn decode(
    zip: &mut ZipArchive<File>,
    index: &ZipIndex,
    prefix: &str,
    part: &Content,
    cancel: &AtomicBool,
    mut output: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let mut iv = [0; 16];
    iv[..2].copy_from_slice(&part.index.to_be_bytes());
    let mut cipher = AesCbc::new(CONTENT_KEY.into(), (&iv).into());
    let mut sha = Sha1::new();
    let mut h3 = vec![];
    if part.hashed {
        let expected_h3 = format!("{:08x}.h3", part.id);
        let size = (part.size / BLOCK as u64).div_ceil(4096) as usize * 20;
        let (h3_bytes, h3_display) = read_small(zip, index, prefix, &expected_h3, size)?;
        ensure!(
            h3_bytes.len() == size,
            "WUP: повреждён '{h3_display}' (размер {} байт, ожидалось {size} байт)",
            h3_bytes.len()
        );
        ensure!(
            Sha1::digest(&h3_bytes)[..] == part.digest,
            "WUP: повреждён '{h3_display}' (не совпала контрольная сумма SHA-1)"
        );
        h3 = h3_bytes;
    }
    let expected_app = format!("{:08x}.app", part.id);
    let app_ref = index.find(prefix, &expected_app).ok_or_else(|| {
        anyhow!("WUP: в архиве отсутствует файл контента '{prefix}{expected_app}'")
    })?;
    let app_idx = app_ref.index;
    let app_display = app_ref.normalized.clone();
    let mut entry = zip.by_index(app_idx).with_context(|| {
        format!("WUP: не удалось открыть файл контента '{app_display}' в ZIP-архиве")
    })?;
    ensure!(
        entry.size() == part.size,
        "WUP: размер '{app_display}' ({} байт) отличается от TMD ({} байт)",
        entry.size(),
        part.size
    );
    let mut buf = vec![0; BLOCK];
    let mut remaining = part.size;
    let mut n = 0;
    while remaining > 0 {
        check_cancel(cancel)?;
        let len = remaining.min(BLOCK as u64) as usize;
        let block = &mut buf[..len];
        entry.read_exact(block).with_context(|| {
            format!(
                "WUP: ошибка чтения блока {n} из '{app_display}' (архив повреждён или усечён)"
            )
        })?;
        if part.hashed {
            output(hashed_block(block, n, &h3)?)?;
        } else {
            decrypt(&mut cipher, block);
            sha.update(&*block);
            output(block)?;
        }
        remaining -= len as u64;
        n += 1;
    }
    ensure!(
        entry
            .read(&mut buf)
            .with_context(|| format!("WUP: ошибка завершения чтения '{app_display}'"))?
            == 0,
        "WUP: лишние данные в '{app_display}'"
    );
    ensure!(
        part.hashed || sha.finalize()[..] == part.digest,
        "WUP: повреждён {app_display} или сборка использует другой ключ NUSPacker"
    );
    Ok(())
}

fn is_windows_reserved_device_name(stem: &str) -> bool {
    let bytes = stem.as_bytes();
    match bytes.len() {
        3 => {
            bytes.eq_ignore_ascii_case(b"CON")
                || bytes.eq_ignore_ascii_case(b"PRN")
                || bytes.eq_ignore_ascii_case(b"AUX")
                || bytes.eq_ignore_ascii_case(b"NUL")
        }
        4 => {
            matches!(bytes[3], b'1'..=b'9')
                && (bytes[..3].eq_ignore_ascii_case(b"COM")
                    || bytes[..3].eq_ignore_ascii_case(b"LPT"))
        }
        _ => false,
    }
}

fn is_valid_fst_segment(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    if name.ends_with(['.', ' ']) {
        return false;
    }
    if name.chars().any(|c| {
        matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*') || c.is_control()
    }) {
        return false;
    }
    // Windows strips trailing spaces before the first dot when matching reserved device names
    // (e.g. `CON .txt` -> `CON`).
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    !is_windows_reserved_device_name(stem)
}

#[derive(Debug)]
struct GameFile {
    /// Forward-slash-delimited relative path built from validated single FST segments.
    rel: String,
    offset: u64,
    len: u64,
}

fn parse_fst(fst: &[u8], parts: &[Content]) -> Result<Vec<Vec<GameFile>>> {
    ensure!(
        fst.len() >= 32
            && &fst[..4] == b"FST\0"
            && u32_at(fst, 4) == 32
            && u32_at(fst, 8) as usize == parts.len(),
        "WUP: неверный заголовок FST"
    );
    let base = 32 + parts.len() * 32;
    ensure!(
        base + 16 <= fst.len(),
        "WUP: отсутствует корневая папка FST"
    );
    let count = u32_at(fst, base + 8) as usize;
    ensure!(
        (1..=200_000).contains(&count) && base + count * 16 <= fst.len(),
        "WUP: размер FST"
    );
    let strings = &fst[base + count * 16..];
    let mut stack: Vec<(usize, String)> = vec![(count, String::new())];
    let mut files: Vec<Vec<GameFile>> = (0..parts.len()).map(|_| vec![]).collect();
    for i in 1..count {
        while i >= stack.last().unwrap().0 {
            stack.pop();
        }
        let row = &fst[base + i * 16..][..16];
        let tail = strings
            .get((u32_at(row, 0) & 0xffffff) as usize..)
            .context("FST: имя")?;
        let end = tail
            .iter()
            .take(256)
            .position(|b| *b == 0)
            .context("FST: длина имени")?;
        let name = std::str::from_utf8(&tail[..end])?;
        ensure!(
            is_valid_fst_segment(name),
            "FST: недопустимое имя файла '{name}'"
        );
        let (limit, dir) = stack.last().unwrap();
        let rel = if dir.is_empty() {
            name.to_owned()
        } else {
            format!("{dir}/{name}")
        };
        let length = u32_at(row, 8);
        if row[0] == 1 {
            ensure!(
                length as usize > i && length as usize <= *limit && stack.len() < 64,
                "FST: границы папки"
            );
            stack.push((length as usize, rel));
        } else {
            let idx = u16::from_be_bytes([row[14], row[15]]) as usize;
            ensure!(
                row[0] == 0 && idx > 0 && idx < parts.len(),
                "FST: неверный индекс файла"
            );
            let offset = u32_at(row, 4) as u64 * 32;
            let len = length as u64;
            let logical_size = parts[idx].logical_size();
            ensure!(
                offset
                    .checked_add(len)
                    .is_some_and(|end| end <= logical_size),
                "FST: файл '{rel}' (offset={offset}, len={len}) выходит за границы блока {:08x}.app ({logical_size} байт)",
                parts[idx].id
            );
            files[idx].push(GameFile { rel, offset, len });
        }
    }
    for list in &mut files {
        list.sort_by_key(|file| (file.offset, file.len));
    }
    Ok(files)
}

// Write sorted FST ranges in one pass so even the largest .app only needs
// one 64 KiB buffer and no intermediate decrypted copy on disk.
struct Output<'a> {
    root: &'a Path,
    files: &'a [GameFile],
    current: Option<File>,
    pos: u64,
    cancel: &'a AtomicBool,
}

impl Output<'_> {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        let end = self.pos + data.len() as u64;
        while let Some(file) = self.files.first() {
            if file.offset > end {
                break;
            }
            if self.current.is_none() {
                ensure!(file.offset >= self.pos, "FST: перекрывающиеся файлы");
                let path = join_rel_segments(self.root, &file.rel);
                if let Some(parent_dir) = path.parent() {
                    retry_transient_io(Some(self.cancel), || {
                        fs::create_dir_all(long_path(parent_dir))
                    })
                    .with_context(|| format!("Не удалось создать папку для {}", file.rel))?;
                }
                let created =
                    retry_transient_io(Some(self.cancel), || File::create_new(long_path(&path)))
                        .with_context(|| format!("Не удалось создать файл {}", file.rel))?;
                self.current = Some(created);
            }
            let start = file.offset.saturating_sub(self.pos) as usize;
            let stop = (file.offset + file.len).min(end);
            self.current
                .as_mut()
                .unwrap()
                .write_all(&data[start..(stop - self.pos) as usize])
                .with_context(|| format!("Не удалось записать файл {}", file.rel))?;
            if stop < file.offset + file.len {
                break;
            }
            if let Some(done_file) = self.current.take() {
                done_file
                    .sync_all()
                    .with_context(|| format!("Не удалось завершить запись файла {}", file.rel))?;
            }
            self.files = &self.files[1..];
        }
        self.pos = end;
        Ok(())
    }
}

/// Finds a direct child in `dir` matching `expected` ASCII case-insensitively (preferring
/// an exact match) so post-extraction validation works identically on case-sensitive Linux.
fn find_child_ci(dir: &Path, expected: &str, cancel: &AtomicBool) -> Result<Option<PathBuf>> {
    let rd = match retry_transient_io(Some(cancel), || fs::read_dir(long_path(dir))) {
        Ok(rd) => rd,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    let mut fallback: Option<PathBuf> = None;
    for entry in rd.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str == expected {
            return Ok(Some(dir.join(&name)));
        }
        if fallback.is_none() && name_str.eq_ignore_ascii_case(expected) {
            fallback = Some(dir.join(&name));
        }
    }
    Ok(fallback)
}

fn is_file_long(path: &Path, cancel: &AtomicBool) -> bool {
    retry_transient_io(Some(cancel), || fs::metadata(long_path(path)))
        .is_ok_and(|m| m.is_file())
}

fn is_dir_long(path: &Path, cancel: &AtomicBool) -> bool {
    retry_transient_io(Some(cancel), || fs::metadata(long_path(path)))
        .is_ok_and(|m| m.is_dir())
}

fn verify_extracted_title(root: &Path, cancel: &AtomicBool) -> Result<()> {
    let meta_dir = find_child_ci(root, "meta", cancel)?
        .filter(|p| is_dir_long(p, cancel))
        .context("В пакете WUP отсутствуют файлы игры (нет папки meta)")?;
    let has_meta_xml = find_child_ci(&meta_dir, "meta.xml", cancel)?
        .is_some_and(|p| is_file_long(&p, cancel));
    ensure!(
        has_meta_xml,
        "В пакете WUP отсутствуют файлы игры (нет meta/meta.xml)"
    );

    let code_dir = find_child_ci(root, "code", cancel)?
        .filter(|p| is_dir_long(p, cancel))
        .context("В пакете WUP отсутствуют файлы игры (нет папки code)")?;
    let has_app_xml = find_child_ci(&code_dir, "app.xml", cancel)?
        .is_some_and(|p| is_file_long(&p, cancel));
    ensure!(
        has_app_xml,
        "В пакете WUP отсутствуют файлы игры (нет code/app.xml)"
    );

    let has_content_dir = find_child_ci(root, "content", cancel)?
        .is_some_and(|p| is_dir_long(&p, cancel));
    ensure!(
        has_content_dir,
        "В пакете WUP отсутствуют файлы игры (нет папки content)"
    );

    let has_rpx = retry_transient_io(Some(cancel), || fs::read_dir(long_path(&code_dir)))
        .with_context(|| format!("Не удалось прочитать папку '{}'", code_dir.display()))?
        .flatten()
        .any(|entry| {
            let p = code_dir.join(entry.file_name());
            p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rpx"))
                && retry_transient_io(Some(cancel), || fs::metadata(long_path(&p)))
                    .is_ok_and(|m| m.is_file() && m.len() > 0)
        });
    ensure!(
        has_rpx,
        "В пакете WUP отсутствуют файлы игры (нет исполняемого файла code/*.rpx)"
    );

    Ok(())
}

pub fn prepare(
    archive: &Path,
    destination: &Path,
    title_id: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64, &str),
) -> Result<(PathBuf, u64, usize)> {
    check_cancel(cancel)?;
    ensure!(
        !retry_transient_io(Some(cancel), || long_path(destination).try_exists()).with_context(
            || format!(
                "Не удалось проверить папку назначения '{}'",
                destination.display()
            )
        )?,
        "Папка игры уже существует. Выберите другую папку или переместите прежнюю копию."
    );
    let parent = destination.parent().context("Не указана папка назначения")?;
    let effective_parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };

    let archive_file = retry_transient_io(Some(cancel), || File::open(long_path(archive)))
        .with_context(|| format!("WUP: не удалось открыть файл архива '{}'", archive.display()))?;
    let mut zip = ZipArchive::new(archive_file).with_context(|| {
        format!(
            "WUP: файл '{}' не является корректным ZIP-архивом или повреждён при загрузке",
            archive.display()
        )
    })?;

    let zip_index = ZipIndex::from_archive(&zip);
    let prefix = zip_index.unique_tmd_prefix()?;
    let (tmd, _) = read_small(&mut zip, &zip_index, &prefix, "title.tmd", MAX_TMD_BYTES)?;
    let parts = contents(&tmd, title_id)?;
    let total: u64 = parts
        .iter()
        .try_fold(0u64, |acc, p| acc.checked_add(p.size))
        .context("WUP: переполнение общего размера содержимого в TMD")?;
    ensure!(
        total <= MAX_WUP_TOTAL_BYTES,
        "WUP: общий размер содержимого ({total} байт) превышает лимит {MAX_WUP_TOTAL_BYTES} байт"
    );
    ensure!(
        parts[0].size <= MAX_WUP_FST_BYTES,
        "WUP: размер таблицы FST ({} байт) превышает лимит {MAX_WUP_FST_BYTES} байт",
        parts[0].size
    );
    for part in &parts {
        ensure!(
            part.size <= MAX_WUP_ENTRY_BYTES,
            "WUP: размер контента {:08x}.app ({} байт) превышает лимит {MAX_WUP_ENTRY_BYTES} байт",
            part.id,
            part.size
        );
    }

    if let Some(free) = crate::drives::available_space_for_path(effective_parent) {
        ensure!(
            free >= total.saturating_add(32 * 1024 * 1024),
            "Недостаточно места для расшифровки содержимого"
        );
    }
    let mut fst = Vec::new();
    decode(&mut zip, &zip_index, &prefix, &parts[0], cancel, |bytes| {
        fst.extend_from_slice(bytes);
        Ok(())
    })?;
    let files = parse_fst(&fst, &parts)?;

    let mut stage = StageDir::new_in(effective_parent, cancel)?;
    let mut written = 0;
    let mut file_count = 0;
    let mut done = parts[0].size;
    for (part, list) in parts.iter().zip(&files).skip(1) {
        let mut output = Output {
            root: stage.path(),
            files: list,
            current: None,
            pos: 0,
            cancel,
        };
        let name = format!("{:08x}.app", part.id);
        decode(&mut zip, &zip_index, &prefix, part, cancel, |bytes| {
            output.write(bytes)?;
            done += if part.hashed {
                BLOCK as u64
            } else {
                bytes.len() as u64
            };
            progress(done, total, &name);
            Ok(())
        })?;
        ensure!(output.files.is_empty(), "FST: неполный файл в {name}");
        written += list.iter().map(|f| f.len).sum::<u64>();
        file_count += list.len();
    }

    let root = stage.path().to_path_buf();
    verify_extracted_title(&root, cancel)?;
    check_cancel(cancel)?;
    ensure!(
        !retry_transient_io(Some(cancel), || long_path(destination).try_exists()).with_context(
            || format!(
                "Не удалось проверить папку назначения '{}'",
                destination.display()
            )
        )?,
        "Папка назначения уже занята"
    );
    retry_transient_io(Some(cancel), || {
        fs::rename(
            long_path_with_margin(&root, 16),
            long_path_with_margin(destination, 16),
        )
    })
    .with_context(|| {
        format!(
            "Не удалось сохранить папку игры в '{}'",
            destination.display()
        )
    })?;
    stage.disarm();
    crate::drives::scrub_macos_junk_on_path(destination);
    crate::drives::sync_parent_dir(destination);
    Ok((destination.to_owned(), written, file_count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;
    use cbc::Encryptor;

    type AesCbcEnc = Encryptor<aes::Aes128>;

    fn encrypt_cbc(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) {
        let mut cipher = AesCbcEnc::new(key.into(), iv.into());
        for chunk in data.as_chunks_mut::<16>().0 {
            cipher.encrypt_block_mut(chunk.into());
        }
    }

    fn build_minimal_fst(parts_count: u32, entries: &[(&str, bool, u32, u32, u16)]) -> Vec<u8> {
        let header_len = 32 + (parts_count as usize) * 32;
        let entry_count = 1 + entries.len();
        let mut strings = vec![0u8];
        let mut rows = Vec::with_capacity(entry_count * 16);

        // Root directory entry
        let mut root_row = [0u8; 16];
        root_row[0] = 1;
        root_row[8..12].copy_from_slice(&(entry_count as u32).to_be_bytes());
        rows.extend_from_slice(&root_row);

        for &(name, is_dir, offset_div32, len_or_end, content_idx) in entries {
            let name_off = strings.len() as u32;
            strings.extend_from_slice(name.as_bytes());
            strings.push(0);
            let mut row = [0u8; 16];
            let first = ((if is_dir { 1u32 } else { 0u32 }) << 24) | (name_off & 0x00ff_ffff);
            row[0..4].copy_from_slice(&first.to_be_bytes());
            row[4..8].copy_from_slice(&offset_div32.to_be_bytes());
            row[8..12].copy_from_slice(&len_or_end.to_be_bytes());
            row[14..16].copy_from_slice(&content_idx.to_be_bytes());
            rows.extend_from_slice(&row);
        }

        let mut fst = vec![0u8; header_len];
        fst[..4].copy_from_slice(b"FST\0");
        fst[4..8].copy_from_slice(&32u32.to_be_bytes());
        fst[8..12].copy_from_slice(&parts_count.to_be_bytes());
        fst.extend_from_slice(&rows);
        fst.extend_from_slice(&strings);
        while fst.len() % 16 != 0 {
            fst.push(0);
        }
        fst
    }

    fn build_hashed_content(payload: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let block_count = payload.len().div_ceil(HASHED_BLOCK_PAYLOAD).max(1);
        let mut padded_blocks: Vec<[u8; HASHED_BLOCK_PAYLOAD]> =
            vec![[0u8; HASHED_BLOCK_PAYLOAD]; block_count];
        for (i, chunk) in payload.chunks(HASHED_BLOCK_PAYLOAD).enumerate() {
            padded_blocks[i][..chunk.len()].copy_from_slice(chunk);
        }

        let mut h0 = vec![[0u8; 20]; block_count];
        for (i, blk) in padded_blocks.iter().enumerate() {
            h0[i].copy_from_slice(&Sha1::digest(blk));
        }

        let h1_count = block_count.div_ceil(16);
        let mut h1 = vec![[0u8; 20]; h1_count];
        for g in 0..h1_count {
            let mut buf = [0u8; 0x140];
            for k in 0..16 {
                let idx = g * 16 + k;
                if idx < block_count {
                    buf[k * 20..(k + 1) * 20].copy_from_slice(&h0[idx]);
                }
            }
            h1[g].copy_from_slice(&Sha1::digest(&buf));
        }

        let h2_count = h1_count.div_ceil(16);
        let mut h2 = vec![[0u8; 20]; h2_count];
        for g in 0..h2_count {
            let mut buf = [0u8; 0x140];
            for k in 0..16 {
                let idx = g * 16 + k;
                if idx < h1_count {
                    buf[k * 20..(k + 1) * 20].copy_from_slice(&h1[idx]);
                }
            }
            h2[g].copy_from_slice(&Sha1::digest(&buf));
        }

        let h3_count = h2_count.div_ceil(16);
        let mut h3 = Vec::with_capacity(h3_count * 20);
        for g in 0..h3_count {
            let mut buf = [0u8; 0x140];
            for k in 0..16 {
                let idx = g * 16 + k;
                if idx < h2_count {
                    buf[k * 20..(k + 1) * 20].copy_from_slice(&h2[idx]);
                }
            }
            h3.extend_from_slice(&Sha1::digest(&buf));
        }

        let mut app = Vec::with_capacity(block_count * BLOCK);
        for n in 0..block_count {
            let mut header = [0u8; HASH_HEADER];
            let h0_base = (n / 16) * 16;
            for k in 0..16 {
                let idx = h0_base + k;
                if idx < block_count {
                    header[k * 20..(k + 1) * 20].copy_from_slice(&h0[idx]);
                }
            }
            let h1_base = (n / 256) * 16;
            for k in 0..16 {
                let idx = h1_base + k;
                if idx < h1_count {
                    header[0x140 + k * 20..0x140 + (k + 1) * 20].copy_from_slice(&h1[idx]);
                }
            }
            let h2_base = (n / 4096) * 16;
            for k in 0..16 {
                let idx = h2_base + k;
                if idx < h2_count {
                    header[0x280 + k * 20..0x280 + (k + 1) * 20].copy_from_slice(&h2[idx]);
                }
            }
            let mut data_iv = [0u8; 16];
            let h0_off = (n % 16) * 20;
            data_iv.copy_from_slice(&header[h0_off..h0_off + 16]);

            encrypt_cbc(CONTENT_KEY, &[0u8; 16], &mut header);
            let mut data = padded_blocks[n];
            encrypt_cbc(CONTENT_KEY, &data_iv, &mut data);

            app.extend_from_slice(&header);
            app.extend_from_slice(&data);
        }

        (app, h3)
    }

    fn build_tmd(title_id_hex: &str, parts: &[(u32, u16, bool, u64, [u8; 20])]) -> Vec<u8> {
        let mut tmd = vec![0u8; 0xb04 + parts.len() * 48];
        let tid_bytes = hex::decode(title_id_hex).unwrap();
        tmd[0x18c..0x194].copy_from_slice(&tid_bytes);
        tmd[0x1de..0x1e0].copy_from_slice(&(parts.len() as u16).to_be_bytes());

        for (i, &(id, index, hashed, size, digest)) in parts.iter().enumerate() {
            let row = &mut tmd[0xb04 + i * 48..0xb04 + (i + 1) * 48];
            row[0..4].copy_from_slice(&id.to_be_bytes());
            row[4..6].copy_from_slice(&index.to_be_bytes());
            row[7] = if hashed { 3 } else { 1 };
            row[8..16].copy_from_slice(&size.to_be_bytes());
            row[16..36].copy_from_slice(&digest);
        }

        let records_digest = Sha256::digest(&tmd[0xb04..]);
        let group0 = &mut tmd[0x204..0x204 + 36];
        group0[0..2].copy_from_slice(&0u16.to_be_bytes());
        group0[2..4].copy_from_slice(&(parts.len() as u16).to_be_bytes());
        group0[4..36].copy_from_slice(&records_digest);

        let info_digest = Sha256::digest(&tmd[0x204..0xb04]);
        tmd[0x1e4..0x204].copy_from_slice(&info_digest);
        tmd
    }

    #[test]
    fn rejects_corrupt_content_even_with_valid_zip_crc() -> Result<()> {
        let file = tempfile::NamedTempFile::new()?;
        let mut zip = zip::ZipWriter::new(file.reopen()?);
        zip.start_file("00000001.app", zip::write::SimpleFileOptions::default())?;
        zip.write_all(&[0; 16])?;
        zip.finish()?;
        let mut archive = ZipArchive::new(file.reopen()?)?;
        let index = ZipIndex::from_archive(&archive);
        let part = Content {
            id: 1,
            index: 1,
            hashed: false,
            size: 16,
            digest: [0; 20],
        };
        let err = decode(
            &mut archive,
            &index,
            "",
            &part,
            &AtomicBool::new(false),
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(err.to_string().contains("00000001.app"));
        assert!(hashed_block(&mut vec![0; BLOCK], 0, &[0; 20]).is_err());
        Ok(())
    }

    #[test]
    fn rejects_escape_and_truncated_fst() {
        let mut fst = vec![0u8; 128];
        fst[..4].copy_from_slice(b"FST\0");
        fst[7] = 32;
        fst[11] = 1;
        fst[75] = 2;
        fst[80] = 1;
        fst[91] = 2;
        fst[96..98].copy_from_slice(b"..");
        let parts = [Content {
            id: 0,
            index: 0,
            hashed: false,
            size: 128,
            digest: [0; 20],
        }];
        assert!(parse_fst(&fst, &parts).is_err());
        assert!(parse_fst(&fst[..90], &parts).is_err());
        fst[96..98].copy_from_slice(b"ok");
        assert!(parse_fst(&fst, &parts).is_ok());
    }

    #[test]
    fn parse_fst_rejects_windows_illegal_and_reserved_names() {
        let parts = [
            Content {
                id: 0,
                index: 0,
                hashed: false,
                size: 256,
                digest: [0; 20],
            },
            Content {
                id: 1,
                index: 1,
                hashed: false,
                size: 1024,
                digest: [0; 20],
            },
        ];

        let bad_names = [
            "a<b",
            "a>b",
            "a\"b",
            "a|b",
            "a?b",
            "a*b",
            "a:b",
            "a/b",
            "a\\b",
            "bad.",
            "bad ",
            "CON",
            "con",
            "PRN",
            "AUX",
            "NUL",
            "COM1",
            "com9",
            "LPT1",
            "lpt9",
            "CON.txt",
            "nul.bin",
            "COM3.tar.gz",
            "CON .txt",
            "NUL   .xml",
            "LPT4 .dat",
            "bad\x01name",
            ".",
            "..",
        ];
        for bad in bad_names {
            let fst = build_minimal_fst(2, &[(bad, false, 0, 16, 1)]);
            assert!(
                parse_fst(&fst, &parts).is_err(),
                "expected parse_fst to reject invalid name '{bad}'"
            );
        }

        let ok_names = [
            "normal.txt",
            "COM0",
            "LPT0",
            "COM10",
            "CONSOLE",
            "content",
            "null.bin",
            "my file.xml",
            "аб", // 4-byte UTF-8 stem: must not panic on char boundary
            "тест.bin",
        ];
        for ok in ok_names {
            let fst = build_minimal_fst(2, &[(ok, false, 0, 16, 1)]);
            assert!(
                parse_fst(&fst, &parts).is_ok(),
                "expected parse_fst to accept valid name '{ok}'"
            );
        }
    }

    #[test]
    fn parse_fst_validates_hashed_logical_size() {
        let parts = [
            Content {
                id: 0,
                index: 0,
                hashed: false,
                size: 256,
                digest: [0; 20],
            },
            Content {
                id: 1,
                index: 1,
                hashed: true,
                size: BLOCK as u64, // 1 raw block = 0x10000 -> logical size = 0xFC00
                digest: [0; 20],
            },
            Content {
                id: 2,
                index: 2,
                hashed: false,
                size: BLOCK as u64, // unhashed logical size = 0x10000
                digest: [0; 20],
            },
        ];

        // Exact hashed logical size fits
        let fst_exact = build_minimal_fst(3, &[("exact.bin", false, 0, HASHED_BLOCK_PAYLOAD as u32, 1)]);
        assert!(parse_fst(&fst_exact, &parts).is_ok());

        // Exceeds logical size 0xFC00 even though <= raw size 0x10000 -> must fail!
        let fst_over_logical =
            build_minimal_fst(3, &[("over.bin", false, 0, HASHED_BLOCK_PAYLOAD as u32 + 1, 1)]);
        assert!(parse_fst(&fst_over_logical, &parts).is_err());

        // Non-zero offset pushing past 0xFC00 -> must fail!
        let fst_off_over = build_minimal_fst(
            3,
            &[("off.bin", false, (HASHED_BLOCK_PAYLOAD / 32) as u32, 1, 1)],
        );
        assert!(parse_fst(&fst_off_over, &parts).is_err());

        // Unhashed content allows full 0x10000
        let fst_unhashed = build_minimal_fst(3, &[("raw.bin", false, 0, BLOCK as u32, 2)]);
        assert!(parse_fst(&fst_unhashed, &parts).is_ok());
    }

    #[test]
    fn windows_zip_backslashes_uppercase_names_mixed_case_fst_and_high_compression_ratio()
    -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let zip_path = tmp.path().join("WindowsGame-WUP.zip");
        let dest_dir = tmp.path().join("ExtractedGame");
        let title_id = "000500001337BEEF";

        let meta_xml = b"<menu><title_id>000500001337BEEF</title_id></menu>";
        let app_xml = b"<app><title_id>000500001337BEEF</title_id></app>";
        let rpx = b"\x7fELF\x01\x02\x03\x04test-rpx-binary";
        // Large zero-heavy payload in hashed content so Deflate compresses > 20x
        // (would have failed the old fragile archive_len * 4 check!).
        let mut big_content = vec![0u8; 512 * 1024];
        big_content[0..12].copy_from_slice(b"PARHELIO-HDR");
        let tail_start = big_content.len() - 12;
        big_content[tail_start..].copy_from_slice(b"PARHELIO-END");

        // Part 1 (unhashed): meta/meta.xml + code/app.xml + code/Game.RPX
        let mut part1_plain = Vec::new();
        let meta_off = 0u32;
        part1_plain.extend_from_slice(meta_xml);
        while part1_plain.len() % 32 != 0 {
            part1_plain.push(0);
        }
        let app_off = (part1_plain.len() / 32) as u32;
        part1_plain.extend_from_slice(app_xml);
        while part1_plain.len() % 32 != 0 {
            part1_plain.push(0);
        }
        let rpx_off = (part1_plain.len() / 32) as u32;
        part1_plain.extend_from_slice(rpx);
        while part1_plain.len() % 16 != 0 {
            part1_plain.push(0);
        }

        // Part 2 (hashed, id 0x0000000A): content/Sub/Payload.BIN
        // Use mixed/uppercase FST names to verify Linux case-insensitive post-extraction check!
        let fst_plain = build_minimal_fst(
            3,
            &[
                ("META", true, 0, 3, 0),
                ("Meta.XML", false, meta_off, meta_xml.len() as u32, 1),
                ("CODE", true, 0, 6, 0),
                ("App.XML", false, app_off, app_xml.len() as u32, 1),
                ("Game.RPX", false, rpx_off, rpx.len() as u32, 1),
                ("CONTENT", true, 0, 9, 0),
                ("Sub", true, 0, 9, 0),
                ("Payload.BIN", false, 0, big_content.len() as u32, 2),
            ],
        );

        let fst_digest: [u8; 20] = Sha1::digest(&fst_plain).into();
        let mut fst_enc = fst_plain.clone();
        encrypt_cbc(CONTENT_KEY, &[0u8; 16], &mut fst_enc);

        let part1_digest: [u8; 20] = Sha1::digest(&part1_plain).into();
        let mut part1_iv = [0u8; 16];
        part1_iv[..2].copy_from_slice(&1u16.to_be_bytes());
        let mut part1_enc = part1_plain.clone();
        encrypt_cbc(CONTENT_KEY, &part1_iv, &mut part1_enc);

        let (part2_enc, part2_h3) = build_hashed_content(&big_content);
        let part2_digest: [u8; 20] = Sha1::digest(&part2_h3).into();

        let tmd = build_tmd(
            title_id,
            &[
                (0x0000_0000, 0, false, fst_enc.len() as u64, fst_digest),
                (0x0000_0001, 1, false, part1_enc.len() as u64, part1_digest),
                (0x0000_000A, 2, true, part2_enc.len() as u64, part2_digest),
            ],
        );

        // Write a Windows-style ZIP using `\` separators, mixed/uppercase names, and Deflate!
        {
            let mut zw = zip::ZipWriter::new(File::create(&zip_path)?);
            let deflated = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file(r"MyGame\TITLE.TMD", deflated)?;
            zw.write_all(&tmd)?;
            zw.start_file(r"MyGame\TITLE.TIK", deflated)?;
            zw.write_all(&[0u8; 848])?;
            zw.start_file(r"MyGame\00000000.APP", deflated)?;
            zw.write_all(&fst_enc)?;
            zw.start_file(r"MyGame\00000001.App", deflated)?;
            zw.write_all(&part1_enc)?;
            // Intentionally mix hex & extension casing between .APP and .H3!
            zw.start_file(r"MYGAME\0000000a.APP", deflated)?;
            zw.write_all(&part2_enc)?;
            zw.start_file(r"mygame\0000000A.H3", deflated)?;
            zw.write_all(&part2_h3)?;
            zw.finish()?;
        }

        // Verify ZipIndex matches title.tmd, title.tik, *.app, *.h3 case-insensitively!
        {
            let archive = ZipArchive::new(File::open(&zip_path)?)?;
            let idx = ZipIndex::from_archive(&archive);
            let pfx = idx.unique_tmd_prefix()?;
            assert_eq!(pfx, "mygame/");
            assert!(idx.find(&pfx, "title.tmd").is_some());
            assert!(idx.find(&pfx, "title.tik").is_some());
            assert!(idx.find(&pfx, "0000000a.app").is_some());
            assert!(idx.find(&pfx, "0000000a.h3").is_some());
        }

        let cancel = AtomicBool::new(false);
        let mut saw_done = false;
        let (out_dir, written, count) = prepare(&zip_path, &dest_dir, title_id, &cancel, |d, t, _| {
            if d == t {
                saw_done = true;
            }
        })?;
        assert_eq!(out_dir, dest_dir);
        assert!(saw_done);
        assert_eq!(count, 4);
        assert_eq!(
            written,
            (meta_xml.len() + app_xml.len() + rpx.len() + big_content.len()) as u64
        );

        assert_eq!(fs::read(dest_dir.join("META").join("Meta.XML"))?, meta_xml);
        assert_eq!(fs::read(dest_dir.join("CODE").join("App.XML"))?, app_xml);
        assert_eq!(fs::read(dest_dir.join("CODE").join("Game.RPX"))?, rpx);
        assert_eq!(
            fs::read(dest_dir.join("CONTENT").join("Sub").join("Payload.BIN"))?,
            big_content
        );

        // Ensure no leftover `.parhelio-decrypt-*` temp dirs remain in parent
        let leftovers: Vec<_> = fs::read_dir(tmp.path())?
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(".parhelio-decrypt-")
            })
            .collect();
        assert!(leftovers.is_empty(), "leftover temp dirs: {leftovers:?}");
        Ok(())
    }

    #[test]
    fn error_messages_include_reason_title_id_and_zip_context() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let cancel = AtomicBool::new(false);

        // 1. Corrupt/non-ZIP archive gets friendly context
        let bad_zip = tmp.path().join("broken.zip");
        fs::write(&bad_zip, b"not a zip file")?;
        let err = prepare(&bad_zip, &tmp.path().join("out1"), "0005000011112222", &cancel, |_, _, _| {})
            .unwrap_err()
            .to_string();
        assert!(err.contains("ZIP") && err.contains("broken.zip"), "err={err}");

        // 2. Empty title.tmd gets explicit 0-byte reason
        let empty_tmd_zip = tmp.path().join("empty_tmd.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&empty_tmd_zip)?);
            zw.start_file("TITLE.TMD", zip::write::SimpleFileOptions::default())?;
            zw.finish()?;
        }
        let err = prepare(
            &empty_tmd_zip,
            &tmp.path().join("out2"),
            "0005000011112222",
            &cancel,
            |_, _, _| {},
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("TITLE.TMD") && err.contains("0 байт"), "err={err}");

        // 3. Title ID mismatch includes actual vs expected Title ID
        let tmd = build_tmd(
            "00050000AABBCCDD",
            &[(0, 0, false, 16, [0u8; 20])],
        );
        let err = contents(&tmd, "0005000011223344").unwrap_err().to_string();
        assert!(
            err.contains("00050000AABBCCDD") && err.contains("0005000011223344"),
            "err={err}"
        );

        // 4. Duplicate title.tmd (case-insensitive) is rejected
        let dup_zip = tmp.path().join("dup.zip");
        {
            let mut zw = zip::ZipWriter::new(File::create(&dup_zip)?);
            zw.start_file("a\\title.tmd", zip::write::SimpleFileOptions::default())?;
            zw.write_all(&tmd)?;
            zw.start_file("b/TITLE.TMD", zip::write::SimpleFileOptions::default())?;
            zw.write_all(&tmd)?;
            zw.finish()?;
        }
        let archive = ZipArchive::new(File::open(&dup_zip)?)?;
        let idx = ZipIndex::from_archive(&archive);
        assert!(idx.unique_tmd_prefix().is_err());

        Ok(())
    }

    #[test]
    fn windows_long_path_segment_join_and_transient_retry() -> Result<()> {
        // Short drive path stays unprefixed
        let short: Vec<u16> = r"C:\Users\demo\game.bin".encode_utf16().collect();
        assert!(windows_long_path_wide(&short, 0).is_none());

        // Long drive path (>= 240 chars) with `/` gets normalized to `\\?\C:\...` with no `/`
        let long_str = format!("C:/Users/demo/{}/file.bin", "segment_".repeat(32));
        assert!(long_str.len() >= WINDOWS_LONG_PATH_THRESHOLD);
        let long_wide: Vec<u16> = long_str.encode_utf16().collect();
        let prefixed = String::from_utf16(&windows_long_path_wide(&long_wide, 0).unwrap())?;
        assert!(prefixed.starts_with(r"\\?\C:\Users\demo\"));
        assert!(!prefixed.contains('/'));

        // Long UNC path gets `\\?\UNC\...`
        let unc_str = format!(r"\\server\share\{}\file.bin", "deep_".repeat(48));
        let unc_wide: Vec<u16> = unc_str.encode_utf16().collect();
        let unc_prefixed = String::from_utf16(&windows_long_path_wide(&unc_wide, 0).unwrap())?;
        assert!(unc_prefixed.starts_with(r"\\?\UNC\server\share\"));

        // Margin pushes a 210-char directory path over 240
        let near_str = format!(r"C:\{}", "a".repeat(210));
        let near_wide: Vec<u16> = near_str.encode_utf16().collect();
        assert!(windows_long_path_wide(&near_wide, 0).is_none());
        assert!(windows_long_path_wide(&near_wide, 40).is_some());

        // Already `\\?\` with `/` gets sanitized
        let dirty_ext: Vec<u16> = r"\\?\C:\foo/bar\baz".encode_utf16().collect();
        let clean_ext = String::from_utf16(&windows_long_path_wide(&dirty_ext, 0).unwrap())?;
        assert_eq!(clean_ext, r"\\?\C:\foo\bar\baz");

        // Segment-by-segment joining
        let joined = join_rel_segments(Path::new("root"), "content/assets/sub/file.bin");
        assert_eq!(
            joined,
            Path::new("root")
                .join("content")
                .join("assets")
                .join("sub")
                .join("file.bin")
        );

        // Windows transient OS error codes
        for code in [5, 32, 33, 1224] {
            assert!(is_transient_io_code(Some(code)));
        }
        for code in [2, 3, 183] {
            assert!(!is_transient_io_code(Some(code)));
        }
        assert!(!is_transient_io_code(None));

        // retry_transient_io_with retries transient errors and honors cancel
        let mut attempts = 0usize;
        let val = retry_transient_io_with(
            None,
            |e| e.kind() == io::ErrorKind::PermissionDenied,
            || {
                attempts += 1;
                if attempts < 3 {
                    Err(io::Error::new(io::ErrorKind::PermissionDenied, "av lock"))
                } else {
                    Ok(42usize)
                }
            },
        )?;
        assert_eq!(val, 42);
        assert_eq!(attempts, 3);

        let cancel = AtomicBool::new(true);
        let err = retry_transient_io_with(Some(&cancel), |_| true, || -> io::Result<()> { Ok(()) })
            .unwrap_err();
        assert!(err.to_string().contains("cancelled"));

        // StageDir cleans up on drop when armed, and keeps path when disarmed
        let tmp = tempfile::tempdir()?;
        let dropped_path = {
            let s = StageDir::new_in(tmp.path(), &AtomicBool::new(false))?;
            let p = s.path().to_path_buf();
            assert!(p.is_dir());
            p
        };
        assert!(!dropped_path.exists());

        let kept_path = {
            let mut s = StageDir::new_in(tmp.path(), &AtomicBool::new(false))?;
            let p = s.path().to_path_buf();
            s.disarm();
            p
        };
        assert!(kept_path.is_dir());
        remove_dir_all_resilient(&kept_path)?;
        assert!(!kept_path.exists());

        Ok(())
    }

    #[test]
    #[ignore = "requires staged WUP releases and an empty WUP_TEST_DIR"]
    fn staged_releases() -> Result<()> {
        const STAGED_WUP_RELEASES: &[(&str, &str, &str)] = &[
            ("minecraft", "00050000101D7500", "Minecraft_WiiU-WUP.zip"),
            ("buckshot", "000500001337B001", "BuckshotRoulette_WiiU-WUP.zip"),
            ("slime", "0005000021000002", "SlimeRancher_WiiU_NoLog-WUP.zip"),
            ("acnh", "0005000021AC0001", "ACNH_WiiU_NoLog-WUP.zip"),
        ];
        let root = PathBuf::from(std::env::var("WUP_TEST_DIR")?);
        let archives = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../downloads/staged-zips");
        for &(slug, title_id, file_name) in STAGED_WUP_RELEASES {
            let archive = archives.join(file_name);
            if !archive.is_file() {
                continue;
            }
            let destination = root.join(slug);
            let cancel = AtomicBool::new(false);
            assert!(prepare(
                &archive,
                &destination,
                "0000000000000000",
                &cancel,
                |_, _, _| {}
            )
            .is_err());
            let interrupted = prepare(
                &archive,
                &destination,
                title_id,
                &cancel,
                |_, _, _| cancel.store(true, Ordering::Relaxed),
            );
            assert!(interrupted.unwrap_err().to_string().contains("cancelled"));
            assert!(!destination.exists());
            cancel.store(false, Ordering::Relaxed);
            let mut finished = false;
            let result = prepare(
                &archive,
                &destination,
                title_id,
                &cancel,
                |done, total, _| finished = done == total,
            )?;
            assert!(finished && result.1 > 0 && result.2 > 0);
            assert!(prepare(
                &archive,
                &destination,
                title_id,
                &cancel,
                |_, _, _| {}
            )
            .is_err());
            println!("{result:?}");
        }
        Ok(())
    }
}
