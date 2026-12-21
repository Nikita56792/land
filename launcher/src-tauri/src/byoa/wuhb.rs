//! 100% Pure-Rust Aroma `.wuhb` Packer & Reader (Bit-Exact `wuhbtool` Compatibility).
//!
//! Container layout (Big-Endian RomFS v1 with `wuhbtool` extensions):
//! - `0x0000..0x0050`: 80-byte WUHB header (`"WUHB"`, `0x50`, table offsets/sizes, `data_offset=0x200`)
//! - `0x0050..0x0200`: zero padding
//! - `0x0200..`: sequential file data, each file aligned to 16 bytes (zero-padded gaps)
//! - 4-byte aligned end-of-data -> `dir_hash_table`, `dir_meta_table`, `file_hash_table`, `file_meta_table`
//! - Hash function uppercases ASCII `'a'..'z'` -> `'A'..'Z'` before `ROR32(h, 5) ^ b` (Aroma case-insensitive lookup).

use crate::byoa::inputs::VirtualSource;
use anyhow::{anyhow, bail, ensure, Context, Result};
use flate2::{Compression, GzBuilder};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufWriter, Cursor, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const WUHB_MAGIC: &[u8; 4] = b"WUHB";
const WUHB_HEADER_SIZE: u32 = 0x50;
const WUHB_DATA_OFFSET: u64 = 0x200;
const SENTINEL: u32 = 0xFFFF_FFFF;
const MAX_WUHB_DIR_DEPTH: usize = 64;
const MAX_WUHB_META_TABLE_BYTES: u64 = 64 * 1024 * 1024;
const TRANSIENT_IO_MAX_ATTEMPTS: usize = 10;

static WUHB_BACKUP_SEQ: AtomicU64 = AtomicU64::new(0);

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
                "WUHB operation cancelled (cancelled)",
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
                                "WUHB operation cancelled (cancelled)",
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

fn clear_readonly_file(path: &Path) {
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
        if (mode & 0o200) != 0o200 {
            perms.set_mode(mode | 0o200);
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
}

fn remove_file_or_symlink_with_retries(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_symlink() {
        if retry_transient_io(None, || fs::remove_file(path)).is_err() {
            let _ = retry_transient_io(None, || fs::remove_dir(path));
        }
    } else {
        clear_readonly_file(path);
        let _ = retry_transient_io(None, || {
            clear_readonly_file(path);
            fs::remove_file(path)
        });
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

/// Streaming or in-memory data source for a single packed entry.
/// Enables packing 1.5+ GB titles (e.g. Minecraft Wii U) with constant RAM and zero temp copies.
pub enum EntryPayload {
    Bytes(Vec<u8>),
    File {
        path: PathBuf,
        size: u64,
    },
    Stream {
        size: u64,
        opener: Box<dyn Fn() -> Result<Box<dyn Read + Send>> + Send + Sync>,
    },
}

impl EntryPayload {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        EntryPayload::Bytes(bytes)
    }

    pub fn from_file(path: PathBuf) -> Result<Self> {
        let size = fs::metadata(&path)
            .with_context(|| format!("Failed to stat {}", path.display()))?
            .len();
        Ok(EntryPayload::File { path, size })
    }

    pub fn from_virtual_source(source: Arc<dyn VirtualSource>, rel_path: String) -> Result<Self> {
        let size = source.file_size(&rel_path)?;
        Ok(EntryPayload::Stream {
            size,
            opener: Box::new(move || source.open_reader(&rel_path)),
        })
    }

    pub fn size(&self) -> u64 {
        match self {
            EntryPayload::Bytes(v) => v.len() as u64,
            EntryPayload::File { size, .. } => *size,
            EntryPayload::Stream { size, .. } => *size,
        }
    }

    pub fn open_reader(&self) -> Result<Box<dyn Read + Send>> {
        match self {
            EntryPayload::Bytes(v) => Ok(Box::new(Cursor::new(v.clone()))),
            EntryPayload::File { path, .. } => {
                let f = File::open(path)
                    .with_context(|| format!("Failed to open {}", path.display()))?;
                Ok(Box::new(f))
            }
            EntryPayload::Stream { opener, .. } => opener(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WuhbMeta {
    pub long_name: String,
    pub short_name: String,
    pub author: String,
    /// Uncompressed 128x128 BGRA32 TGA (auto-gzipped to `meta/iconTex.tga.gz`) OR already-gzipped `.tga.gz` bytes.
    pub icon_tga: Option<Vec<u8>>,
    /// Uncompressed 1280x720 BGR24 TGA (auto-gzipped to `meta/bootTvTex.tga.gz`) OR already-gzipped `.tga.gz` bytes.
    pub boot_tv_tga: Option<Vec<u8>>,
    /// Uncompressed 854x480 BGR24 TGA (auto-gzipped to `meta/bootDrcTex.tga.gz`) OR already-gzipped `.tga.gz` bytes.
    pub boot_drc_tga: Option<Vec<u8>>,
}

fn sanitize_ini_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\0' => {}
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

impl WuhbMeta {
    pub fn format_meta_ini(&self) -> Vec<u8> {
        let long_name = sanitize_ini_value(&self.long_name);
        let short_name = sanitize_ini_value(&self.short_name);
        let author = sanitize_ini_value(&self.author);
        format!(
            "[menu]\nlongname={}\nshortname={}\nauthor={}\n",
            long_name, short_name, author
        )
        .into_bytes()
    }
}

pub struct WuhbEntry {
    /// Path inside the `.wuhb` RomFS, e.g. `"content/Common/Media/MediaWiiU.arc"`.
    /// Caller insertion order is preserved for bit-exact `wuhbtool` parity!
    pub romfs_path: String,
    pub payload: EntryPayload,
}

pub struct WuhbBundleSpec {
    /// Compiled Wii U RPX placed at `code/root.rpx`
    pub rpx: EntryPayload,
    /// Metadata (`meta/meta.ini` + optional gzipped TGA textures)
    pub meta: WuhbMeta,
    /// Additional RomFS entries (typically under `content/...`), in exact insertion order.
    pub entries: Vec<WuhbEntry>,
}

#[derive(Debug, Clone)]
pub struct WuhbPackStats {
    pub output_path: PathBuf,
    pub total_bytes: u64,
    pub file_count: usize,
    pub dir_count: usize,
    /// Lowercase hex SHA-256 verified via uncached read-back (`open_file_uncached_readonly`).
    pub verified_sha256: String,
}

/// Gzip-compress raw TGA bytes with `wuhbtool`-exact parameters (`level=9`, `mtime=0`, `os=0x13` macOS/Unix).
/// If `data` already starts with the gzip magic `1F 8B`, returns it verbatim!
pub fn gzip_wuhb_tga(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() >= 2 && data[0] == 0x1F && data[1] == 0x8B {
        return Ok(data.to_vec());
    }
    let mut enc = GzBuilder::new()
        .mtime(0)
        .operating_system(0x13)
        .write(Vec::new(), Compression::best());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

/// Exact `wuhbtool` RomFS path hash (ASCII `'a'..'z'` uppercased before `ROR32(h, 5) ^ b`).
pub fn wuhb_calc_path_hash(parent_meta_offset: u32, name: &[u8]) -> u32 {
    let mut h = parent_meta_offset ^ 123_456_789u32;
    for &raw_b in name {
        let b = if (0x61..=0x7A).contains(&raw_b) {
            raw_b - 0x20
        } else {
            raw_b
        };
        h = h.rotate_right(5) ^ u32::from(b);
    }
    h
}

/// Exact `wuhbtool` hash bucket count formula.
pub fn romfs_get_hash_table_count(num_entries: u32) -> u32 {
    if num_entries < 3 {
        return 3;
    }
    if num_entries < 19 {
        return num_entries | 1;
    }
    let mut count = num_entries;
    while count.is_multiple_of(2)
        || count.is_multiple_of(3)
        || count.is_multiple_of(5)
        || count.is_multiple_of(7)
        || count.is_multiple_of(11)
        || count.is_multiple_of(13)
        || count.is_multiple_of(17)
    {
        count += 1;
    }
    count
}

fn checked_align4_u32(v: u32) -> Result<u32> {
    v.checked_add(3)
        .map(|x| x & !3)
        .context("WUHB u32 metadata alignment overflow")
}

fn checked_align4_u64(v: u64) -> Result<u64> {
    v.checked_add(3)
        .map(|x| x & !3)
        .context("WUHB u64 4-byte alignment overflow")
}

fn checked_align16_u64(v: u64) -> Result<u64> {
    v.checked_add(15)
        .map(|x| x & !15)
        .context("WUHB u64 16-byte alignment overflow")
}

enum TreeChild {
    Dir(usize),
    File(usize),
}

struct DirRec {
    name: String,
    parent_idx: usize,
    children: Vec<TreeChild>,
    /// Keyed by ASCII-lowercased child directory name (Aroma RomFS lookup is ASCII case-insensitive).
    child_dir_map: HashMap<String, usize>,
    /// Keyed by ASCII-lowercased child file name -> original name for diagnostics.
    child_file_map: HashMap<String, String>,
    meta_offset: u32,
    sibling_offset: u32,
    child_dir_offset: u32,
    child_file_offset: u32,
    hash_next_offset: u32,
}

struct FileRec {
    name: String,
    parent_idx: usize,
    payload: EntryPayload,
    data_offset: u64,
    data_size: u64,
    meta_offset: u32,
    sibling_offset: u32,
    hash_next_offset: u32,
}

struct RomfsTree {
    dirs: Vec<DirRec>,
    files: Vec<FileRec>,
}

impl RomfsTree {
    fn new() -> Self {
        let root = DirRec {
            name: String::new(),
            parent_idx: 0,
            children: Vec::new(),
            child_dir_map: HashMap::new(),
            child_file_map: HashMap::new(),
            meta_offset: 0,
            sibling_offset: SENTINEL,
            child_dir_offset: SENTINEL,
            child_file_offset: SENTINEL,
            hash_next_offset: SENTINEL,
        };
        Self {
            dirs: vec![root],
            files: Vec::new(),
        }
    }

    fn ensure_dir(&mut self, parent_idx: usize, name: &str, rel_path: &str) -> Result<usize> {
        let key = name.to_ascii_lowercase();
        if let Some(existing_file) = self.dirs[parent_idx].child_file_map.get(&key) {
            bail!(
                "WUHB path collision: directory '{}' in '{}' collides with existing file '{}'",
                name,
                rel_path,
                existing_file
            );
        }
        if let Some(&existing) = self.dirs[parent_idx].child_dir_map.get(&key) {
            return Ok(existing);
        }
        let idx = self.dirs.len();
        self.dirs.push(DirRec {
            name: name.to_string(),
            parent_idx,
            children: Vec::new(),
            child_dir_map: HashMap::new(),
            child_file_map: HashMap::new(),
            meta_offset: 0,
            sibling_offset: SENTINEL,
            child_dir_offset: SENTINEL,
            child_file_offset: SENTINEL,
            hash_next_offset: SENTINEL,
        });
        self.dirs[parent_idx].child_dir_map.insert(key, idx);
        self.dirs[parent_idx].children.push(TreeChild::Dir(idx));
        Ok(idx)
    }

    fn insert_file(&mut self, rel_path: &str, payload: EntryPayload) -> Result<()> {
        let norm = rel_path.trim().replace('\\', "/");
        let norm = norm.trim_start_matches('/');
        let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
        ensure!(!parts.is_empty(), "WUHB entry path cannot be empty");
        let dir_depth = parts.len() - 1;
        ensure!(
            dir_depth < MAX_WUHB_DIR_DEPTH,
            "WUHB directory nesting depth {dir_depth} exceeds limit ({MAX_WUHB_DIR_DEPTH}): {rel_path}"
        );
        for seg in &parts {
            ensure!(
                *seg != "." && *seg != ".." && !seg.contains(['\0', ':']),
                "Unsafe WUHB path segment: {rel_path}"
            );
        }

        let mut dir_idx = 0usize;
        for &dir_name in &parts[..parts.len() - 1] {
            dir_idx = self.ensure_dir(dir_idx, dir_name, rel_path)?;
        }
        let file_name = parts[parts.len() - 1].to_string();
        let file_key = file_name.to_ascii_lowercase();
        if let Some(&existing_dir_idx) = self.dirs[dir_idx].child_dir_map.get(&file_key) {
            bail!(
                "WUHB path collision: file '{}' collides with existing directory '{}'",
                rel_path,
                self.dirs[existing_dir_idx].name
            );
        }
        if let Some(existing_file) = self.dirs[dir_idx].child_file_map.get(&file_key) {
            bail!(
                "WUHB path collision: duplicate/case-colliding file '{}' collides with '{}'",
                rel_path,
                existing_file
            );
        }

        let data_size = payload.size();
        let file_idx = self.files.len();
        self.dirs[dir_idx]
            .child_file_map
            .insert(file_key, file_name.clone());
        self.files.push(FileRec {
            name: file_name,
            parent_idx: dir_idx,
            payload,
            data_offset: 0,
            data_size,
            meta_offset: 0,
            sibling_offset: SENTINEL,
            hash_next_offset: SENTINEL,
        });
        self.dirs[dir_idx].children.push(TreeChild::File(file_idx));
        Ok(())
    }

    /// Pass 2: Pre-order DFS over subdirectories only -> assigns sequential `dir.meta_offset`.
    fn calc_dir_offsets(&mut self, dir_idx: usize, cursor: &mut u32) -> Result<()> {
        self.dirs[dir_idx].meta_offset = *cursor;
        let name_len = u32::try_from(self.dirs[dir_idx].name.len())
            .context("WUHB directory name length overflow")?;
        let entry_size = 0x18u32
            .checked_add(checked_align4_u32(name_len)?)
            .context("WUHB directory entry size overflow")?;
        *cursor = cursor
            .checked_add(entry_size)
            .context("WUHB directory metadata table exceeds u32 offset limit")?;

        let subdirs: Vec<usize> = self.dirs[dir_idx]
            .children
            .iter()
            .filter_map(|c| match *c {
                TreeChild::Dir(d) => Some(d),
                TreeChild::File(_) => None,
            })
            .collect();
        for sub in subdirs {
            self.calc_dir_offsets(sub, cursor)?;
        }
        Ok(())
    }

    /// Pass 3: Post-order DFS (child directories FIRST, then direct files of current dir)
    /// -> assigns `file.data_offset` (16-byte aligned) and `file.meta_offset`.
    fn calc_file_offsets(
        &mut self,
        dir_idx: usize,
        data_cursor: &mut u64,
        meta_cursor: &mut u32,
        file_write_order: &mut Vec<usize>,
    ) -> Result<()> {
        let subdirs: Vec<usize> = self.dirs[dir_idx]
            .children
            .iter()
            .filter_map(|c| match *c {
                TreeChild::Dir(d) => Some(d),
                TreeChild::File(_) => None,
            })
            .collect();
        for sub in subdirs {
            self.calc_file_offsets(sub, data_cursor, meta_cursor, file_write_order)?;
        }

        let direct_files: Vec<usize> = self.dirs[dir_idx]
            .children
            .iter()
            .filter_map(|c| match *c {
                TreeChild::File(f) => Some(f),
                TreeChild::Dir(_) => None,
            })
            .collect();
        for fidx in direct_files {
            let aligned_off = checked_align16_u64(*data_cursor)?;
            let fsize = self.files[fidx].data_size;
            self.files[fidx].data_offset = aligned_off;
            *data_cursor = aligned_off
                .checked_add(fsize)
                .context("WUHB file data section size overflow")?;

            self.files[fidx].meta_offset = *meta_cursor;
            let name_len = u32::try_from(self.files[fidx].name.len())
                .context("WUHB file name length overflow")?;
            let entry_size = 0x20u32
                .checked_add(checked_align4_u32(name_len)?)
                .context("WUHB file entry size overflow")?;
            *meta_cursor = meta_cursor
                .checked_add(entry_size)
                .context("WUHB file metadata table exceeds u32 offset limit")?;

            file_write_order.push(fidx);
        }
        Ok(())
    }

    /// Pass 4: Chain each directory's subdirectories (`child_dir` -> `sibling`) and direct files (`child_file` -> `sibling`).
    fn update_siblings_and_children(&mut self) {
        for dir_idx in 0..self.dirs.len() {
            let mut prev_dir: Option<usize> = None;
            let mut prev_file: Option<usize> = None;
            let children: Vec<(bool, usize)> = self.dirs[dir_idx]
                .children
                .iter()
                .map(|c| match *c {
                    TreeChild::Dir(d) => (true, d),
                    TreeChild::File(f) => (false, f),
                })
                .collect();

            for (is_dir, idx) in children {
                if is_dir {
                    let meta_off = self.dirs[idx].meta_offset;
                    if let Some(p) = prev_dir {
                        self.dirs[p].sibling_offset = meta_off;
                    } else {
                        self.dirs[dir_idx].child_dir_offset = meta_off;
                    }
                    prev_dir = Some(idx);
                } else {
                    let meta_off = self.files[idx].meta_offset;
                    if let Some(p) = prev_file {
                        self.files[p].sibling_offset = meta_off;
                    } else {
                        self.dirs[dir_idx].child_file_offset = meta_off;
                    }
                    prev_file = Some(idx);
                }
            }
        }
    }

    /// Pass 5: Pre-order DFS over `children` in exact insertion order, populating hash tables & metadata buffers.
    fn populate_tables(
        &mut self,
        dir_idx: usize,
        dir_hash: &mut [u32],
        file_hash: &mut [u32],
        dir_meta: &mut [u8],
        file_meta: &mut [u8],
    ) {
        // Insert this dir into dir_hash & serialize into dir_meta
        let parent_meta_off = self.dirs[self.dirs[dir_idx].parent_idx].meta_offset;
        let d_off = self.dirs[dir_idx].meta_offset;
        let bucket =
            (wuhb_calc_path_hash(parent_meta_off, self.dirs[dir_idx].name.as_bytes()) as usize)
                % dir_hash.len();
        self.dirs[dir_idx].hash_next_offset = dir_hash[bucket];
        dir_hash[bucket] = d_off;

        let d = &self.dirs[dir_idx];
        let base = d.meta_offset as usize;
        dir_meta[base..base + 4].copy_from_slice(&parent_meta_off.to_be_bytes());
        dir_meta[base + 4..base + 8].copy_from_slice(&d.sibling_offset.to_be_bytes());
        dir_meta[base + 8..base + 12].copy_from_slice(&d.child_dir_offset.to_be_bytes());
        dir_meta[base + 12..base + 16].copy_from_slice(&d.child_file_offset.to_be_bytes());
        dir_meta[base + 16..base + 20].copy_from_slice(&d.hash_next_offset.to_be_bytes());
        let name_bytes = d.name.as_bytes();
        dir_meta[base + 20..base + 24].copy_from_slice(&(name_bytes.len() as u32).to_be_bytes());
        dir_meta[base + 24..base + 24 + name_bytes.len()].copy_from_slice(name_bytes);

        let children: Vec<(bool, usize)> = self.dirs[dir_idx]
            .children
            .iter()
            .map(|c| match *c {
                TreeChild::Dir(d) => (true, d),
                TreeChild::File(f) => (false, f),
            })
            .collect();

        for (is_dir, idx) in children {
            if is_dir {
                self.populate_tables(idx, dir_hash, file_hash, dir_meta, file_meta);
            } else {
                let f_parent_off = self.dirs[self.files[idx].parent_idx].meta_offset;
                let f_off = self.files[idx].meta_offset;
                let f_bucket = (wuhb_calc_path_hash(
                    f_parent_off,
                    self.files[idx].name.as_bytes(),
                ) as usize)
                    % file_hash.len();
                self.files[idx].hash_next_offset = file_hash[f_bucket];
                file_hash[f_bucket] = f_off;

                let f = &self.files[idx];
                let fb = f.meta_offset as usize;
                file_meta[fb..fb + 4].copy_from_slice(&f_parent_off.to_be_bytes());
                file_meta[fb + 4..fb + 8].copy_from_slice(&f.sibling_offset.to_be_bytes());
                file_meta[fb + 8..fb + 16].copy_from_slice(&f.data_offset.to_be_bytes());
                file_meta[fb + 16..fb + 24].copy_from_slice(&f.data_size.to_be_bytes());
                file_meta[fb + 24..fb + 28].copy_from_slice(&f.hash_next_offset.to_be_bytes());
                let fname = f.name.as_bytes();
                file_meta[fb + 28..fb + 32].copy_from_slice(&(fname.len() as u32).to_be_bytes());
                file_meta[fb + 32..fb + 32 + fname.len()].copy_from_slice(fname);
            }
        }
    }
}

struct WuhbTempGuard(Option<PathBuf>);

impl WuhbTempGuard {
    fn new(path: PathBuf) -> Self {
        Self(Some(path))
    }

    fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for WuhbTempGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            remove_file_or_symlink_with_retries(&path);
        }
    }
}

fn validate_fat32_filename(path: &Path) -> Result<()> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| anyhow!("Invalid WUHB output filename: {}", path.display()))?;
    ensure!(
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.ends_with(['.', ' '])
            && !name
                .chars()
                .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()),
        "Filename '{}' contains characters unsupported by FAT32/SD cards",
        name
    );
    ensure!(
        name.encode_utf16().count() <= 255,
        "Filename '{}' exceeds FAT32/Windows 255 UTF-16 code unit limit",
        name
    );
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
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
        "Filename '{}' uses a reserved FAT32/Windows device name",
        name
    );
    Ok(())
}

struct HashingWriter<W: Write> {
    inner: W,
    hasher: Sha256,
}

impl<W: Write> HashingWriter<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
        }
    }

    fn into_inner_and_sha256(self) -> (W, String) {
        (self.inner, hex::encode(self.hasher.finalize()))
    }
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Re-open a written `.wuhb` file bypassing the OS page cache
/// (`crate::drives::open_file_uncached_readonly`) and verify exact byte length + SHA-256.
pub fn verify_wuhb_file_uncached(
    path: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<String> {
    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB verification cancelled (cancelled)");
    }
    let mut file = retry_transient_io(Some(cancel), || {
        crate::drives::open_file_uncached_readonly(path)
    })
    .with_context(|| format!("Failed to open {} uncached for WUHB verification", path.display()))?;
    let stat_len = file
        .metadata()
        .with_context(|| format!("Failed to stat {}", path.display()))?
        .len();
    ensure!(
        stat_len == expected_bytes,
        "WUHB read-back size mismatch for {} (disk has {stat_len} bytes, expected {expected_bytes})",
        path.display()
    );

    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 512 * 1024];
    let mut bytes_read: u64 = 0;
    let mut last_emit = Instant::now();
    let mut last_reported: u64 = 0;
    on_progress(0, expected_bytes);

    loop {
        if cancel.load(Ordering::Relaxed) {
            bail!("WUHB verification cancelled (cancelled)");
        }
        let n = read_retry_interrupted(&mut file, &mut buf)
            .with_context(|| format!("Failed reading {} uncached", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        bytes_read = bytes_read.saturating_add(n as u64);
        if last_emit.elapsed() >= Duration::from_millis(120) {
            last_emit = Instant::now();
            last_reported = bytes_read;
            on_progress(bytes_read.min(expected_bytes), expected_bytes);
        }
    }

    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB verification cancelled (cancelled)");
    }
    if bytes_read != last_reported {
        on_progress(bytes_read.min(expected_bytes), expected_bytes);
    }
    ensure!(
        bytes_read == expected_bytes,
        "WUHB read-back byte count mismatch for {} (read {bytes_read}, expected {expected_bytes})",
        path.display()
    );
    let actual_sha256 = hex::encode(hasher.finalize());
    ensure!(
        actual_sha256.eq_ignore_ascii_case(expected_sha256),
        "WUHB uncached read-back SHA-256 mismatch for {} (got {actual_sha256}, expected {expected_sha256}; possible SD/USB write error)",
        path.display()
    );
    Ok(actual_sha256)
}

/// Low-level WUHB RomFS packer preserving exact entry insertion order.
/// Used by `pack_wuhb` and by bit-exact parity tests.
pub fn pack_wuhb_raw_entries(
    entries: Vec<WuhbEntry>,
    output_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WuhbPackStats> {
    pack_wuhb_raw_entries_with_verify_progress(entries, output_path, cancel, on_progress, &|_, _| {})
}

/// Low-level WUHB RomFS packer with separate progress callback for the post-write
/// uncached read-back SHA-256 verification pass.
pub fn pack_wuhb_raw_entries_with_verify_progress(
    entries: Vec<WuhbEntry>,
    output_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
    on_verify_progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<WuhbPackStats> {
    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB packing cancelled (cancelled)");
    }
    validate_fat32_filename(output_path)?;
    let stage_parent = match output_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            retry_transient_io(Some(cancel), || fs::create_dir_all(parent))
                .with_context(|| format!("Failed to create parent directory {}", parent.display()))?;
            parent
        }
        _ => Path::new("."),
    };

    let mut tree = RomfsTree::new();
    for entry in entries {
        tree.insert_file(&entry.romfs_path, entry.payload)?;
    }

    // Pass 2: directory metadata offsets
    let mut dir_meta_actual = 0u32;
    tree.calc_dir_offsets(0, &mut dir_meta_actual)?;

    // Pass 3: file data offsets & file metadata offsets (post-order DFS matching wuhbtool)
    let mut data_cursor = 0u64;
    let mut file_meta_size = 0u32;
    let mut file_write_order = Vec::with_capacity(tree.files.len());
    tree.calc_file_offsets(
        0,
        &mut data_cursor,
        &mut file_meta_size,
        &mut file_write_order,
    )?;

    // Pass 4: sibling/child offset chains
    tree.update_siblings_and_children();

    // Exact wuhbtool quirk (+1 dir in bucket count, +0x18 trailing zero bytes in dir_meta)
    let dir_count_u32 =
        u32::try_from(tree.dirs.len()).context("WUHB directory count exceeds u32")?;
    let dir_hash_arg = dir_count_u32
        .checked_add(1)
        .context("WUHB directory hash bucket count overflow")?;
    let dir_hash_buckets = romfs_get_hash_table_count(dir_hash_arg);
    let dir_meta_size = dir_meta_actual
        .checked_add(0x18)
        .context("WUHB directory metadata size overflow")?;
    let file_count_u32 =
        u32::try_from(tree.files.len()).context("WUHB file count exceeds u32")?;
    let file_hash_buckets = romfs_get_hash_table_count(file_count_u32);

    let data_end = WUHB_DATA_OFFSET
        .checked_add(data_cursor)
        .context("WUHB data section offset overflow")?;
    let dir_hash_off = checked_align4_u64(data_end)?;
    let dir_hash_size = u64::from(dir_hash_buckets) * 4;
    let dir_meta_off = dir_hash_off
        .checked_add(dir_hash_size)
        .context("WUHB dir_meta offset overflow")?;
    let dir_meta_size_u64 = u64::from(dir_meta_size);
    let file_hash_off = dir_meta_off
        .checked_add(dir_meta_size_u64)
        .context("WUHB file_hash offset overflow")?;
    let file_hash_size = u64::from(file_hash_buckets) * 4;
    let file_meta_off = file_hash_off
        .checked_add(file_hash_size)
        .context("WUHB file_meta offset overflow")?;
    let file_meta_size_u64 = u64::from(file_meta_size);
    let total_file_size = file_meta_off
        .checked_add(file_meta_size_u64)
        .context("WUHB total file size overflow")?;
    ensure!(
        total_file_size <= u32::MAX as u64,
        "WUHB bundle size ({total_file_size} bytes) exceeds FAT32 4 GiB limit"
    );

    let mut dir_hash = vec![SENTINEL; dir_hash_buckets as usize];
    let mut file_hash = vec![SENTINEL; file_hash_buckets as usize];
    let mut dir_meta = vec![0u8; dir_meta_size as usize];
    let mut file_meta = vec![0u8; file_meta_size as usize];

    // Pass 5: populate hash tables & metadata buffers
    tree.populate_tables(0, &mut dir_hash, &mut file_hash, &mut dir_meta, &mut file_meta);

    // Build 0x200-byte header + zero padding
    let mut header = vec![0u8; WUHB_DATA_OFFSET as usize];
    header[0x00..0x04].copy_from_slice(WUHB_MAGIC);
    header[0x04..0x08].copy_from_slice(&WUHB_HEADER_SIZE.to_be_bytes());
    header[0x08..0x10].copy_from_slice(&dir_hash_off.to_be_bytes());
    header[0x10..0x18].copy_from_slice(&dir_hash_size.to_be_bytes());
    header[0x18..0x20].copy_from_slice(&dir_meta_off.to_be_bytes());
    header[0x20..0x28].copy_from_slice(&dir_meta_size_u64.to_be_bytes());
    header[0x28..0x30].copy_from_slice(&file_hash_off.to_be_bytes());
    header[0x30..0x38].copy_from_slice(&file_hash_size.to_be_bytes());
    header[0x38..0x40].copy_from_slice(&file_meta_off.to_be_bytes());
    header[0x40..0x48].copy_from_slice(&file_meta_size_u64.to_be_bytes());
    header[0x48..0x50].copy_from_slice(&WUHB_DATA_OFFSET.to_be_bytes());

    let named_tmp = retry_transient_io(Some(cancel), || {
        tempfile::Builder::new()
            .prefix(".parhelio-wuhb-")
            .tempfile_in(stage_parent)
    })
    .with_context(|| {
        format!(
            "Failed to create staging WUHB file in {}",
            stage_parent.display()
        )
    })?;
    let (file, temp_path) = named_tmp.into_parts();
    let staging = temp_path
        .keep()
        .context("Failed to retain staging WUHB path")?;
    // Declare guard BEFORE writer so writer (and its File handle) always drops before cleanup.
    let mut staging_guard = WuhbTempGuard::new(staging.clone());
    let mut writer = HashingWriter::new(BufWriter::with_capacity(2 * 1024 * 1024, file));

    let write_result: Result<()> = (|| {
        writer.write_all(&header)?;

        let mut cur_data_pos = 0u64;
        let mut copy_buf = vec![0u8; 512 * 1024];
        let mut last_report_bytes = 0u64;
        let zero16 = [0u8; 16];

        for &fidx in &file_write_order {
            if cancel.load(Ordering::Relaxed) {
                bail!("WUHB packing cancelled (cancelled)");
            }
            let f = &tree.files[fidx];
            if f.data_offset > cur_data_pos {
                let pad = (f.data_offset - cur_data_pos) as usize;
                writer.write_all(&zero16[..pad])?;
                cur_data_pos = f.data_offset;
            }

            let mut reader = f.payload.open_reader()?;
            let mut remaining = f.data_size;
            while remaining > 0 {
                if cancel.load(Ordering::Relaxed) {
                    bail!("WUHB packing cancelled (cancelled)");
                }
                let want = (remaining as usize).min(copy_buf.len());
                let n = read_retry_interrupted(&mut *reader, &mut copy_buf[..want])?;
                ensure!(
                    n > 0,
                    "Unexpected EOF streaming '{}' into WUHB ({} bytes left)",
                    f.name,
                    remaining
                );
                writer.write_all(&copy_buf[..n])?;
                remaining -= n as u64;
                cur_data_pos += n as u64;
                if cur_data_pos.saturating_sub(last_report_bytes) >= 1024 * 1024 {
                    last_report_bytes = cur_data_pos;
                    on_progress(WUHB_DATA_OFFSET + cur_data_pos, total_file_size, &f.name);
                }
            }
        }

        // Pad to 4-byte alignment before dir_hash_table
        let abs_pos = WUHB_DATA_OFFSET + cur_data_pos;
        if dir_hash_off > abs_pos {
            let pad = (dir_hash_off - abs_pos) as usize;
            writer.write_all(&zero16[..pad])?;
        }

        for &v in &dir_hash {
            writer.write_all(&v.to_be_bytes())?;
        }
        writer.write_all(&dir_meta)?;
        for &v in &file_hash {
            writer.write_all(&v.to_be_bytes())?;
        }
        writer.write_all(&file_meta)?;

        writer.flush()?;
        Ok(())
    })();

    if let Err(err) = write_result {
        drop(writer);
        return Err(err);
    }

    // Explicitly map IntoInnerError so the File handle is closed immediately on error
    // instead of leaking inside anyhow::Error while staging_guard attempts cleanup on Windows.
    let (buf_writer, expected_sha256) = writer.into_inner_and_sha256();
    let file = buf_writer
        .into_inner()
        .map_err(|e| anyhow!("Failed to flush WUHB staging file: {}", e.error()))?;
    let sync_res = file.sync_all();
    drop(file);
    sync_res.with_context(|| format!("Failed to sync WUHB staging file {}", staging.display()))?;
    crate::drives::sync_parent_dir(&staging);

    on_progress(
        total_file_size,
        total_file_size,
        output_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("bundle.wuhb"),
    );

    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB packing cancelled (cancelled)");
    }

    // Post-write uncached read-back SHA-256 verification BEFORE atomic rename so any
    // hardware write error fails cleanly without overwriting an existing valid `.wuhb`.
    let verified_sha256 = verify_wuhb_file_uncached(
        &staging,
        total_file_size,
        &expected_sha256,
        cancel,
        on_verify_progress,
    )?;

    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB packing cancelled (cancelled)");
    }

    // Atomic replacement: move any existing target to a unique backup before renaming staging,
    // roll back on rename failure, and only remove the backup after commit succeeds.
    let backup_path = match fs::symlink_metadata(output_path) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_dir(),
                "WUHB output path '{}' is an existing directory",
                output_path.display()
            );
            let pid = std::process::id();
            let mut bak;
            loop {
                let seq = WUHB_BACKUP_SEQ.fetch_add(1, Ordering::Relaxed);
                bak = stage_parent.join(format!(".parhelio-wuhb.old-{pid}-{seq}"));
                if fs::symlink_metadata(&bak).is_err() {
                    break;
                }
            }
            match retry_transient_io(Some(cancel), || fs::rename(output_path, &bak)) {
                Ok(()) => Some(bak),
                Err(e) if e.kind() == ErrorKind::NotFound => None,
                Err(e) => {
                    return Err(e).with_context(|| {
                        format!(
                            "Failed to prepare existing WUHB target {}",
                            output_path.display()
                        )
                    });
                }
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            return Err(e).with_context(|| {
                format!(
                    "Failed to inspect existing WUHB target {}",
                    output_path.display()
                )
            });
        }
    };

    if let Err(err) = retry_transient_io(Some(cancel), || fs::rename(&staging, output_path)) {
        if let Some(ref bak) = backup_path {
            let _ = retry_transient_io(None, || fs::rename(bak, output_path));
        }
        return Err(err).with_context(|| {
            format!("Failed to commit WUHB bundle to {}", output_path.display())
        });
    }

    staging_guard.disarm();
    if let Some(ref bak) = backup_path {
        remove_file_or_symlink_with_retries(bak);
    }

    crate::drives::sync_parent_dir(output_path);
    crate::drives::scrub_macos_junk_on_path(output_path);

    Ok(WuhbPackStats {
        output_path: output_path.to_path_buf(),
        total_bytes: total_file_size,
        file_count: tree.files.len(),
        dir_count: tree.dirs.len(),
        verified_sha256,
    })
}

fn validate_rpx_payload(rpx: &EntryPayload) -> Result<()> {
    let size = rpx.size();
    ensure!(
        size >= 4,
        "WUHB RPX payload is empty or too small ({size} bytes; must start with ELF magic)"
    );
    let mut magic = [0u8; 4];
    match rpx {
        EntryPayload::Bytes(v) => magic.copy_from_slice(&v[..4]),
        _ => {
            let mut reader = rpx
                .open_reader()
                .context("Failed to open WUHB RPX payload for ELF validation")?;
            read_exact_retry(&mut *reader, &mut magic)
                .context("Failed to read WUHB RPX ELF header")?;
        }
    }
    ensure!(
        &magic == b"\x7fELF",
        "WUHB RPX payload does not start with valid ELF magic (\\x7fELF)"
    );
    Ok(())
}

/// Pack a high-level `WuhbBundleSpec` (`code/root.rpx`, `meta/meta.ini`, optional gzipped TGAs,
/// and `content/**`) into a 100% Aroma-compatible `.wuhb` file, with uncached read-back SHA-256 verification.
pub fn pack_wuhb(
    spec: WuhbBundleSpec,
    output_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WuhbPackStats> {
    pack_wuhb_with_verify_progress(spec, output_path, cancel, on_progress, &|_, _| {})
}

/// Pack a high-level `WuhbBundleSpec` with a separate progress callback for the post-write
/// uncached read-back SHA-256 verification pass.
pub fn pack_wuhb_with_verify_progress(
    spec: WuhbBundleSpec,
    output_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
    on_verify_progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<WuhbPackStats> {
    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB packing cancelled (cancelled)");
    }
    validate_fat32_filename(output_path)?;
    validate_rpx_payload(&spec.rpx)?;

    for entry in &spec.entries {
        let norm = entry.romfs_path.trim().replace('\\', "/");
        let parts: Vec<&str> = norm
            .trim_start_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(&first) = parts.first() {
            if first.eq_ignore_ascii_case("meta") {
                bail!(
                    "Reserved WUHB path '{}' under meta/ cannot be provided in spec.entries",
                    entry.romfs_path
                );
            }
            if parts.len() == 2
                && first.eq_ignore_ascii_case("code")
                && parts[1].eq_ignore_ascii_case("root.rpx")
            {
                bail!(
                    "Reserved WUHB path '{}' cannot override code/root.rpx in spec.entries",
                    entry.romfs_path
                );
            }
        }
    }

    let mut all_entries = Vec::with_capacity(spec.entries.len() + 5);

    // Exact wuhbtool top-level order: /code/root.rpx, /meta/meta.ini, iconTex, bootTvTex, bootDrcTex, /content/**
    all_entries.push(WuhbEntry {
        romfs_path: "code/root.rpx".to_string(),
        payload: spec.rpx,
    });
    all_entries.push(WuhbEntry {
        romfs_path: "meta/meta.ini".to_string(),
        payload: EntryPayload::from_bytes(spec.meta.format_meta_ini()),
    });
    if let Some(icon) = spec.meta.icon_tga {
        all_entries.push(WuhbEntry {
            romfs_path: "meta/iconTex.tga.gz".to_string(),
            payload: EntryPayload::from_bytes(gzip_wuhb_tga(&icon)?),
        });
    }
    if let Some(tv) = spec.meta.boot_tv_tga {
        all_entries.push(WuhbEntry {
            romfs_path: "meta/bootTvTex.tga.gz".to_string(),
            payload: EntryPayload::from_bytes(gzip_wuhb_tga(&tv)?),
        });
    }
    if let Some(drc) = spec.meta.boot_drc_tga {
        all_entries.push(WuhbEntry {
            romfs_path: "meta/bootDrcTex.tga.gz".to_string(),
            payload: EntryPayload::from_bytes(gzip_wuhb_tga(&drc)?),
        });
    }
    all_entries.extend(spec.entries);

    pack_wuhb_raw_entries_with_verify_progress(
        all_entries,
        output_path,
        cancel,
        on_progress,
        on_verify_progress,
    )
}

// ============================================================================
// Pure-Rust `.wuhb` RomFS Reader (used by `inputs.rs` and bit-exact tests!)
// ============================================================================

#[derive(Debug, Clone)]
pub struct WuhbFileInfo {
    pub path: String,
    pub abs_offset: u64,
    pub size: u64,
}

pub struct WuhbReader {
    path: PathBuf,
    files: Vec<WuhbFileInfo>,
    index: HashMap<String, usize>,
}

fn validate_wuhb_extracted_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.contains(['/', '\\', '\0', ':']),
        "WUHB contains unsafe entry name '{name}'"
    );
    Ok(())
}

impl WuhbReader {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)
            .with_context(|| format!("Failed to open WUHB {}", path.display()))?;
        let file_len = f.metadata()?.len();
        ensure!(file_len >= 0x50, "File is too small to be a .wuhb");

        let mut hdr = [0u8; 0x50];
        read_exact_retry(&mut f, &mut hdr)?;
        ensure!(&hdr[0..4] == WUHB_MAGIC, "Not a valid WUHB file (bad magic)");
        let hdr_size = u32::from_be_bytes(hdr[4..8].try_into()?);
        ensure!(hdr_size == WUHB_HEADER_SIZE, "Unsupported WUHB header size {hdr_size}");

        let dir_hash_off = u64::from_be_bytes(hdr[0x08..0x10].try_into()?);
        let dir_hash_sz = u64::from_be_bytes(hdr[0x10..0x18].try_into()?);
        let dir_meta_off = u64::from_be_bytes(hdr[0x18..0x20].try_into()?);
        let dir_meta_sz = u64::from_be_bytes(hdr[0x20..0x28].try_into()?);
        let file_hash_off = u64::from_be_bytes(hdr[0x28..0x30].try_into()?);
        let file_hash_sz = u64::from_be_bytes(hdr[0x30..0x38].try_into()?);
        let file_meta_off = u64::from_be_bytes(hdr[0x38..0x40].try_into()?);
        let file_meta_sz = u64::from_be_bytes(hdr[0x40..0x48].try_into()?);
        let data_off = u64::from_be_bytes(hdr[0x48..0x50].try_into()?);

        let dir_hash_end = dir_hash_off
            .checked_add(dir_hash_sz)
            .context("WUHB dir_hash offset overflow")?;
        let dir_meta_end = dir_meta_off
            .checked_add(dir_meta_sz)
            .context("WUHB dir_meta offset overflow")?;
        let file_hash_end = file_hash_off
            .checked_add(file_hash_sz)
            .context("WUHB file_hash offset overflow")?;
        let file_meta_end = file_meta_off
            .checked_add(file_meta_sz)
            .context("WUHB file_meta offset overflow")?;

        ensure!(
            dir_meta_sz >= 0x18,
            "WUHB dir_meta table too small for root entry ({dir_meta_sz} bytes)"
        );
        ensure!(
            dir_meta_sz <= MAX_WUHB_META_TABLE_BYTES,
            "WUHB dir_meta table exceeds 64 MiB cap ({dir_meta_sz} bytes)"
        );
        ensure!(
            file_meta_sz <= MAX_WUHB_META_TABLE_BYTES,
            "WUHB file_meta table exceeds 64 MiB cap ({file_meta_sz} bytes)"
        );
        ensure!(
            dir_hash_end <= file_len
                && dir_meta_end <= file_len
                && file_hash_end <= file_len
                && file_meta_end <= file_len
                && data_off <= file_len,
            "WUHB header tables or data offset extend beyond EOF"
        );

        let mut dir_meta = vec![0u8; dir_meta_sz as usize];
        f.seek(SeekFrom::Start(dir_meta_off))?;
        read_exact_retry(&mut f, &mut dir_meta)?;

        let mut file_meta = vec![0u8; file_meta_sz as usize];
        f.seek(SeekFrom::Start(file_meta_off))?;
        read_exact_retry(&mut f, &mut file_meta)?;

        let mut files = Vec::new();
        let mut index = HashMap::new();
        let mut visited_dirs = HashSet::new();
        let mut visited_files = HashSet::new();
        Self::walk_dir(
            0,
            "",
            data_off,
            file_len,
            &dir_meta,
            &file_meta,
            &mut files,
            &mut index,
            &mut visited_dirs,
            &mut visited_files,
            0,
        )?;

        Ok(Self {
            path: path.to_path_buf(),
            files,
            index,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_dir(
        dir_off: u32,
        prefix: &str,
        data_off: u64,
        file_len: u64,
        dir_meta: &[u8],
        file_meta: &[u8],
        out: &mut Vec<WuhbFileInfo>,
        index: &mut HashMap<String, usize>,
        visited_dirs: &mut HashSet<u32>,
        visited_files: &mut HashSet<u32>,
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < MAX_WUHB_DIR_DEPTH, "WUHB directory nesting exceeds limit");
        ensure!(
            visited_dirs.insert(dir_off),
            "WUHB directory table contains a cycle at offset 0x{dir_off:x}"
        );
        let off = dir_off as usize;
        let off_end = off
            .checked_add(0x18)
            .context("WUHB dir entry offset overflow")?;
        ensure!(off_end <= dir_meta.len(), "WUHB dir entry out of bounds");

        let mut child_dir = u32::from_be_bytes(dir_meta[off + 8..off + 12].try_into()?);
        let mut child_file = u32::from_be_bytes(dir_meta[off + 12..off + 16].try_into()?);

        // Walk child dirs first (matches wuhbtool order)
        while child_dir != SENTINEL {
            let co = child_dir as usize;
            let co_hdr_end = co
                .checked_add(0x18)
                .context("WUHB child dir header offset overflow")?;
            ensure!(co_hdr_end <= dir_meta.len(), "WUHB child dir out of bounds");
            let sibling = u32::from_be_bytes(dir_meta[co + 4..co + 8].try_into()?);
            let name_len = u32::from_be_bytes(dir_meta[co + 20..co + 24].try_into()?) as usize;
            let co_name_end = co_hdr_end
                .checked_add(name_len)
                .context("WUHB dir name offset overflow")?;
            ensure!(co_name_end <= dir_meta.len(), "WUHB dir name OOB");
            let name = std::str::from_utf8(&dir_meta[co_hdr_end..co_name_end])?;
            validate_wuhb_extracted_name(name)?;
            let sub_prefix = if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{prefix}/{name}")
            };
            Self::walk_dir(
                child_dir,
                &sub_prefix,
                data_off,
                file_len,
                dir_meta,
                file_meta,
                out,
                index,
                visited_dirs,
                visited_files,
                depth + 1,
            )?;
            child_dir = sibling;
        }

        // Walk direct files
        while child_file != SENTINEL {
            ensure!(
                visited_files.insert(child_file),
                "WUHB file table contains a cycle or duplicate offset at 0x{child_file:x}"
            );
            let fo = child_file as usize;
            let fo_hdr_end = fo
                .checked_add(0x20)
                .context("WUHB file entry header offset overflow")?;
            ensure!(fo_hdr_end <= file_meta.len(), "WUHB file entry out of bounds");
            let sibling = u32::from_be_bytes(file_meta[fo + 4..fo + 8].try_into()?);
            let rel_data_off = u64::from_be_bytes(file_meta[fo + 8..fo + 16].try_into()?);
            let fsize = u64::from_be_bytes(file_meta[fo + 16..fo + 24].try_into()?);
            let name_len = u32::from_be_bytes(file_meta[fo + 28..fo + 32].try_into()?) as usize;
            let fo_name_end = fo_hdr_end
                .checked_add(name_len)
                .context("WUHB file name offset overflow")?;
            ensure!(fo_name_end <= file_meta.len(), "WUHB file name OOB");
            let name = std::str::from_utf8(&file_meta[fo_hdr_end..fo_name_end])?;
            validate_wuhb_extracted_name(name)?;
            let abs_off = data_off
                .checked_add(rel_data_off)
                .context("WUHB file data offset overflow")?;
            let abs_end = abs_off
                .checked_add(fsize)
                .context("WUHB file data end offset overflow")?;
            ensure!(abs_end <= file_len, "WUHB file data exceeds EOF");

            let full = if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{prefix}/{name}")
            };
            let idx = out.len();
            out.push(WuhbFileInfo {
                path: full.clone(),
                abs_offset: abs_off,
                size: fsize,
            });
            index.insert(full, idx);
            child_file = sibling;
        }
        Ok(())
    }

    pub fn files(&self) -> &[WuhbFileInfo] {
        &self.files
    }

    pub fn get(&self, rel_path: &str) -> Option<&WuhbFileInfo> {
        let norm = rel_path.trim_start_matches('/').replace('\\', "/");
        self.index.get(&norm).map(|&i| &self.files[i])
    }

    pub fn read_file(&self, rel_path: &str) -> Result<Vec<u8>> {
        let info = self
            .get(rel_path)
            .ok_or_else(|| anyhow!("File '{rel_path}' not found in WUHB"))?;
        let alloc_len =
            usize::try_from(info.size).context("WUHB file size exceeds platform usize")?;
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(info.abs_offset))?;
        let mut buf = vec![0u8; alloc_len];
        read_exact_retry(&mut f, &mut buf)?;
        Ok(buf)
    }

    pub fn read_range(&self, rel_path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let info = self
            .get(rel_path)
            .ok_or_else(|| anyhow!("File '{rel_path}' not found in WUHB"))?;
        if offset >= info.size {
            return Ok(Vec::new());
        }
        let avail = (info.size - offset).min(len as u64) as usize;
        let seek_pos = info
            .abs_offset
            .checked_add(offset)
            .context("WUHB read_range offset overflow")?;
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(seek_pos))?;
        let mut buf = vec![0u8; avail];
        read_exact_retry(&mut f, &mut buf)?;
        Ok(buf)
    }

    pub fn open_reader(&self, rel_path: &str) -> Result<Box<dyn Read + Send>> {
        let info = self
            .get(rel_path)
            .ok_or_else(|| anyhow!("File '{rel_path}' not found in WUHB"))?;
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(info.abs_offset))?;
        Ok(Box::new(f.take(info.size)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wuhb_pack_and_read_roundtrip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let out_path = tmp.path().join("Sample.wuhb");
        let rpx = b"\x7fELF\x01\x02\x01\xca\xfeSAMPLE_RPX_DATA".to_vec();
        let asset_a = b"Hello Aroma RomFS!".to_vec();
        let asset_b = vec![0xAB; 5000];

        let spec = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(rpx.clone()),
            meta: WuhbMeta {
                long_name: "Sample Homebrew".into(),
                short_name: "Sample".into(),
                author: "Parhelio".into(),
                icon_tga: Some(vec![0x11; 256]),
                boot_tv_tga: None,
                boot_drc_tga: None,
            },
            entries: vec![
                WuhbEntry {
                    romfs_path: "content/hello.txt".into(),
                    payload: EntryPayload::from_bytes(asset_a.clone()),
                },
                WuhbEntry {
                    romfs_path: "content/sub/dir/data.bin".into(),
                    payload: EntryPayload::from_bytes(asset_b.clone()),
                },
            ],
        };

        let cancel = AtomicBool::new(false);
        let stats = pack_wuhb(spec, &out_path, &cancel, &|_, _, _| {})?;
        assert_eq!(stats.file_count, 5);

        let reader = WuhbReader::open(&out_path)?;
        assert_eq!(reader.read_file("code/root.rpx")?, rpx);
        assert_eq!(
            reader.read_file("meta/meta.ini")?,
            b"[menu]\nlongname=Sample Homebrew\nshortname=Sample\nauthor=Parhelio\n"
        );
        assert!(reader.get("meta/iconTex.tga.gz").is_some());
        assert_eq!(reader.read_file("content/hello.txt")?, asset_a);
        assert_eq!(reader.read_file("content/sub/dir/data.bin")?, asset_b);
        Ok(())
    }

    #[test]
    fn bit_exact_roundtrip_real_wuhbtool_file_if_present() -> Result<()> {
        let real = Path::new(
            "/Users/nikitasyzdykov/Kraken Disk/Downloads/openbr-wiiu-work/build/openbr_gx2_hello.wuhb",
        );
        if !real.is_file() {
            return Ok(());
        }
        let reader = WuhbReader::open(real)?;
        let mut entries = Vec::new();
        for f in reader.files() {
            entries.push(WuhbEntry {
                romfs_path: f.path.clone(),
                payload: EntryPayload::from_bytes(reader.read_file(&f.path)?),
            });
        }
        let tmp = tempfile::tempdir()?;
        let rebuilt = tmp.path().join("rebuilt.wuhb");
        let cancel = AtomicBool::new(false);
        pack_wuhb_raw_entries(entries, &rebuilt, &cancel, &|_, _, _| {})?;

        let orig_bytes = fs::read(real)?;
        let rebuilt_bytes = fs::read(&rebuilt)?;
        assert_eq!(rebuilt_bytes.len(), orig_bytes.len());
        assert_eq!(
            crate::byoa::patch::sha256_hex(&rebuilt_bytes),
            crate::byoa::patch::sha256_hex(&orig_bytes)
        );
        Ok(())
    }

    fn sample_meta() -> WuhbMeta {
        WuhbMeta {
            long_name: "Sample".into(),
            short_name: "Sample".into(),
            author: "Parhelio".into(),
            icon_tga: None,
            boot_tv_tga: None,
            boot_drc_tga: None,
        }
    }

    fn valid_rpx() -> Vec<u8> {
        b"\x7fELF\x01\x02\x01\xca\xfeTEST_RPX".to_vec()
    }

    #[test]
    fn wuhb_fat32_validation_and_cancel_cleanup() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let cancel_false = AtomicBool::new(false);
        for bad in [
            "bad?.wuhb",
            "CON",
            "CON.wuhb",
            "CON .wuhb",
            "NUL   .wuhb",
            "prn.wuhb",
            "AUX.wuhb",
            "COM1.wuhb",
            "LPT9.wuhb",
            "trailing.",
            "trailing ",
        ] {
            let bad_path = tmp.path().join(bad);
            let spec_bad = WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: Vec::new(),
            };
            assert!(
                pack_wuhb(spec_bad, &bad_path, &cancel_false, &|_, _, _| {}).is_err(),
                "expected FAT32 validator to reject '{bad}'"
            );
        }

        // UTF-16 length > 255 rejected (256 ASCII chars and 128 4-byte emoji = 256 UTF-16 code units)
        let long_ascii = format!("{}.wuhb", "a".repeat(251));
        assert!(validate_fat32_filename(&tmp.path().join(&long_ascii)).is_err());
        let long_utf16 = format!("{}.wuhb", "😀".repeat(126)); // 252 + 5 = 257 UTF-16 code units
        assert!(validate_fat32_filename(&tmp.path().join(&long_utf16)).is_err());
        let ok_name = format!("{}.wuhb", "a".repeat(250)); // 255 UTF-16 code units
        assert!(validate_fat32_filename(&tmp.path().join(&ok_name)).is_ok());

        let out_path = tmp.path().join("Cancelled.wuhb");
        let spec = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(valid_rpx()),
            meta: sample_meta(),
            entries: Vec::new(),
        };
        let cancel_true = AtomicBool::new(true);
        let err = pack_wuhb(spec, &out_path, &cancel_true, &|_, _, _| {})
            .expect_err("cancelled pack_wuhb must fail");
        assert!(err.to_string().to_ascii_lowercase().contains("cancel"));
        assert!(!out_path.exists());
        let entries: Vec<_> = fs::read_dir(tmp.path())?.collect();
        assert!(entries.is_empty());
        Ok(())
    }

    #[test]
    fn wuhb_atomic_replace_and_failure_preserves_existing() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let out_path = tmp.path().join("Game.wuhb");
        let cancel = AtomicBool::new(false);

        // Initial build
        let spec1 = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(valid_rpx()),
            meta: sample_meta(),
            entries: vec![WuhbEntry {
                romfs_path: "content/v.txt".into(),
                payload: EntryPayload::from_bytes(b"v1".to_vec()),
            }],
        };
        pack_wuhb(spec1, &out_path, &cancel, &|_, _, _| {})?;
        assert_eq!(WuhbReader::open(&out_path)?.read_file("content/v.txt")?, b"v1");

        // Failing rebuild (truncated stream) must leave existing Game.wuhb intact and zero leftovers
        let spec_fail = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(valid_rpx()),
            meta: sample_meta(),
            entries: vec![WuhbEntry {
                romfs_path: "content/v.txt".into(),
                payload: EntryPayload::Stream {
                    size: 100,
                    opener: Box::new(|| Ok(Box::new(Cursor::new(b"short".to_vec())))),
                },
            }],
        };
        assert!(pack_wuhb(spec_fail, &out_path, &cancel, &|_, _, _| {}).is_err());
        assert_eq!(WuhbReader::open(&out_path)?.read_file("content/v.txt")?, b"v1");

        // Successful replacement overwrites atomically with no leftover temp/backup files
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&out_path, fs::Permissions::from_mode(0o444))?;
        }
        let spec2 = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(valid_rpx()),
            meta: sample_meta(),
            entries: vec![WuhbEntry {
                romfs_path: "content/v.txt".into(),
                payload: EntryPayload::from_bytes(b"v2-updated".to_vec()),
            }],
        };
        pack_wuhb(spec2, &out_path, &cancel, &|_, _, _| {})?;
        assert_eq!(
            WuhbReader::open(&out_path)?.read_file("content/v.txt")?,
            b"v2-updated"
        );

        // Replacing a dangling symlink works cleanly without leaving backup/temp files
        #[cfg(unix)]
        {
            let dangling = tmp.path().join("Dangling.wuhb");
            std::os::unix::fs::symlink(tmp.path().join("missing-target.wuhb"), &dangling)?;
            let spec3 = WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: "content/v.txt".into(),
                    payload: EntryPayload::from_bytes(b"v3-from-dangling".to_vec()),
                }],
            };
            pack_wuhb(spec3, &dangling, &cancel, &|_, _, _| {})?;
            assert!(!fs::symlink_metadata(&dangling)?.file_type().is_symlink());
            assert_eq!(
                WuhbReader::open(&dangling)?.read_file("content/v.txt")?,
                b"v3-from-dangling"
            );
            fs::remove_file(&dangling)?;
        }

        let names: Vec<_> = fs::read_dir(tmp.path())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["Game.wuhb".to_string()]);
        Ok(())
    }

    #[test]
    fn wuhb_case_collisions_dir_merge_reserved_and_depth_guard() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let cancel = AtomicBool::new(false);

        // Case-colliding parent dirs merge cleanly
        let merged_path = tmp.path().join("Merged.wuhb");
        let stats = pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![
                    WuhbEntry {
                        romfs_path: "content/Assets/a.txt".into(),
                        payload: EntryPayload::from_bytes(b"aaa".to_vec()),
                    },
                    WuhbEntry {
                        romfs_path: "content/assets/b.txt".into(),
                        payload: EntryPayload::from_bytes(b"bbb".to_vec()),
                    },
                ],
            },
            &merged_path,
            &cancel,
            &|_, _, _| {},
        )?;
        // dirs: root, code, meta, content, Assets (5 total, NOT 6)
        assert_eq!(stats.dir_count, 5);
        let reader = WuhbReader::open(&merged_path)?;
        assert_eq!(reader.read_file("content/Assets/a.txt")?, b"aaa");
        assert_eq!(reader.read_file("content/Assets/b.txt")?, b"bbb");

        // Case-colliding files rejected
        let dup_file = pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![
                    WuhbEntry {
                        romfs_path: "content/Readme.txt".into(),
                        payload: EntryPayload::from_bytes(b"1".to_vec()),
                    },
                    WuhbEntry {
                        romfs_path: "content/readme.txt".into(),
                        payload: EntryPayload::from_bytes(b"2".to_vec()),
                    },
                ],
            },
            &tmp.path().join("DupFile.wuhb"),
            &cancel,
            &|_, _, _| {},
        );
        assert!(dup_file.is_err());

        // File-vs-dir collision rejected (both directions)
        let file_then_dir = pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![
                    WuhbEntry {
                        romfs_path: "content/node".into(),
                        payload: EntryPayload::from_bytes(b"1".to_vec()),
                    },
                    WuhbEntry {
                        romfs_path: "content/NODE/child.txt".into(),
                        payload: EntryPayload::from_bytes(b"2".to_vec()),
                    },
                ],
            },
            &tmp.path().join("FileDir.wuhb"),
            &cancel,
            &|_, _, _| {},
        );
        assert!(file_then_dir.is_err());

        let dir_then_file = pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![
                    WuhbEntry {
                        romfs_path: "content/NODE/child.txt".into(),
                        payload: EntryPayload::from_bytes(b"1".to_vec()),
                    },
                    WuhbEntry {
                        romfs_path: "content/node".into(),
                        payload: EntryPayload::from_bytes(b"2".to_vec()),
                    },
                ],
            },
            &tmp.path().join("DirFile.wuhb"),
            &cancel,
            &|_, _, _| {},
        );
        assert!(dir_then_file.is_err());

        // Reserved paths rejected in pack_wuhb
        for reserved in [
            "code/root.rpx",
            "CODE/ROOT.RPX",
            "meta/meta.ini",
            "META/iconTex.tga.gz",
            "meta/extra.bin",
        ] {
            let res = pack_wuhb(
                WuhbBundleSpec {
                    rpx: EntryPayload::from_bytes(valid_rpx()),
                    meta: sample_meta(),
                    entries: vec![WuhbEntry {
                        romfs_path: reserved.into(),
                        payload: EntryPayload::from_bytes(b"x".to_vec()),
                    }],
                },
                &tmp.path().join("Reserved.wuhb"),
                &cancel,
                &|_, _, _| {},
            );
            assert!(res.is_err(), "expected reserved path '{reserved}' to fail");
        }

        // Depth 63 succeeds, depth 64 rejected
        let ok_deep = format!("{}/leaf.txt", (0..63).map(|i| format!("d{i}")).collect::<Vec<_>>().join("/"));
        pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: ok_deep,
                    payload: EntryPayload::from_bytes(b"ok".to_vec()),
                }],
            },
            &tmp.path().join("Depth63.wuhb"),
            &cancel,
            &|_, _, _| {},
        )?;

        let too_deep = format!("{}/leaf.txt", (0..64).map(|i| format!("d{i}")).collect::<Vec<_>>().join("/"));
        assert!(pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: too_deep,
                    payload: EntryPayload::from_bytes(b"nope".to_vec()),
                }],
            },
            &tmp.path().join("Depth64.wuhb"),
            &cancel,
            &|_, _, _| {},
        )
        .is_err());
        Ok(())
    }

    #[test]
    fn wuhb_4gib_limit_meta_ini_sanitization_rpx_elf_and_eintr() -> Result<()> {
        // Multi-line + NUL sanitization in format_meta_ini
        let meta = WuhbMeta {
            long_name: "Minecraft:\r\nWii U\0 Edition".into(),
            short_name: "MC\nWiiU".into(),
            author: "Mojang\rStudios\0".into(),
            icon_tga: None,
            boot_tv_tga: None,
            boot_drc_tga: None,
        };
        assert_eq!(
            String::from_utf8(meta.format_meta_ini())?,
            "[menu]\nlongname=Minecraft: Wii U Edition\nshortname=MC WiiU\nauthor=Mojang Studios\n"
        );

        let tmp = tempfile::tempdir()?;
        let cancel = AtomicBool::new(false);

        // Non-ELF / empty RPX rejected
        for bad_rpx in [vec![], vec![0x7F, b'E', b'L'], b"NOPE1234".to_vec()] {
            assert!(pack_wuhb(
                WuhbBundleSpec {
                    rpx: EntryPayload::from_bytes(bad_rpx),
                    meta: sample_meta(),
                    entries: Vec::new(),
                },
                &tmp.path().join("BadRpx.wuhb"),
                &cancel,
                &|_, _, _| {},
            )
            .is_err());
        }

        // FAT32 4 GiB total file size limit rejected before streaming
        let too_big = pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: "content/huge.bin".into(),
                    payload: EntryPayload::Stream {
                        size: u32::MAX as u64,
                        opener: Box::new(|| bail!("should not open oversized payload")),
                    },
                }],
            },
            &tmp.path().join("Huge.wuhb"),
            &cancel,
            &|_, _, _| {},
        );
        assert!(too_big.is_err());

        // EINTR retry in read loop
        struct EintrReader {
            data: Vec<u8>,
            pos: usize,
            interrupt_next: bool,
        }
        impl Read for EintrReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.pos >= self.data.len() {
                    return Ok(0);
                }
                if self.interrupt_next {
                    self.interrupt_next = false;
                    return Err(std::io::Error::new(ErrorKind::Interrupted, "simulated EINTR"));
                }
                self.interrupt_next = true;
                let n = buf.len().min(self.data.len() - self.pos).min(3);
                buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
                self.pos += n;
                Ok(n)
            }
        }

        let payload_bytes = b"Hello EINTR-resilient WUHB stream!".to_vec();
        let payload_clone = payload_bytes.clone();
        let eintr_path = tmp.path().join("Eintr.wuhb");
        pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: "content/eintr.txt".into(),
                    payload: EntryPayload::Stream {
                        size: payload_bytes.len() as u64,
                        opener: Box::new(move || {
                            Ok(Box::new(EintrReader {
                                data: payload_clone.clone(),
                                pos: 0,
                                interrupt_next: true,
                            }))
                        }),
                    },
                }],
            },
            &eintr_path,
            &cancel,
            &|_, _, _| {},
        )?;
        assert_eq!(
            WuhbReader::open(&eintr_path)?.read_file("content/eintr.txt")?,
            payload_bytes
        );
        Ok(())
    }

    #[test]
    fn wuhb_reader_hardening_rejects_overflow_cap_cycles_and_traversal() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let base_path = tmp.path().join("Base.wuhb");
        let cancel = AtomicBool::new(false);
        pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: "content/abcd.txt".into(),
                    payload: EntryPayload::from_bytes(b"payload".to_vec()),
                }],
            },
            &base_path,
            &cancel,
            &|_, _, _| {},
        )?;
        let valid_bytes = fs::read(&base_path)?;

        // 1. Header u64 overflow in dir_meta_off + dir_meta_sz
        let mut overflow = valid_bytes.clone();
        overflow[0x18..0x20].copy_from_slice(&u64::MAX.to_be_bytes());
        overflow[0x20..0x28].copy_from_slice(&16u64.to_be_bytes());
        let p_overflow = tmp.path().join("overflow.wuhb");
        fs::write(&p_overflow, &overflow)?;
        assert!(WuhbReader::open(&p_overflow).is_err());

        // 2. Metadata table > 64 MiB cap (even if file were large enough, checked before OOM)
        let mut cap = valid_bytes.clone();
        cap[0x20..0x28].copy_from_slice(&(MAX_WUHB_META_TABLE_BYTES + 1).to_be_bytes());
        let p_cap = tmp.path().join("cap.wuhb");
        fs::write(&p_cap, &cap)?;
        assert!(WuhbReader::open(&p_cap).is_err());

        // 3. Directory cycle: root dir's child_dir points back to offset 0
        let dir_meta_off = u64::from_be_bytes(valid_bytes[0x18..0x20].try_into()?) as usize;
        let mut dir_cycle = valid_bytes.clone();
        dir_cycle[dir_meta_off + 8..dir_meta_off + 12].copy_from_slice(&0u32.to_be_bytes());
        let p_dcycle = tmp.path().join("dcycle.wuhb");
        fs::write(&p_dcycle, &dir_cycle)?;
        assert!(WuhbReader::open(&p_dcycle).is_err());

        // 4. File sibling cycle: first file's sibling points back to itself (offset 0)
        let file_meta_off = u64::from_be_bytes(valid_bytes[0x38..0x40].try_into()?) as usize;
        let mut file_cycle = valid_bytes.clone();
        file_cycle[file_meta_off + 4..file_meta_off + 8].copy_from_slice(&0u32.to_be_bytes());
        let p_fcycle = tmp.path().join("fcycle.wuhb");
        fs::write(&p_fcycle, &file_cycle)?;
        assert!(WuhbReader::open(&p_fcycle).is_err());

        // 5. Path traversal / unsafe names injected into file_meta ("abcd.txt" -> 8 bytes)
        let needle = b"abcd.txt";
        let pos = valid_bytes
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("needle in valid wuhb");
        for evil in [b"../x.txt", b"a/bc.txt", b"a\\bc.txt", b"a\0bc.txt", b"a:bc.txt"] {
            let mut mutated = valid_bytes.clone();
            mutated[pos..pos + 8].copy_from_slice(evil);
            let p_evil = tmp.path().join("evil.wuhb");
            fs::write(&p_evil, &mutated)?;
            assert!(
                WuhbReader::open(&p_evil).is_err(),
                "expected WuhbReader to reject evil name {:?}",
                evil
            );
        }
        // Also exact ".." directory/file name
        let mut dotdot = valid_bytes.clone();
        // Patch name_len (4 bytes right before name) to 2 and write ".."
        dotdot[pos - 4..pos].copy_from_slice(&2u32.to_be_bytes());
        dotdot[pos..pos + 2].copy_from_slice(b"..");
        let p_dotdot = tmp.path().join("dotdot.wuhb");
        fs::write(&p_dotdot, &dotdot)?;
        assert!(WuhbReader::open(&p_dotdot).is_err());
        Ok(())
    }

    #[test]
    fn wuhb_uncached_readback_verification_matches_and_catches_bitflip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let out_path = tmp.path().join("Verified.wuhb");
        let cancel = AtomicBool::new(false);

        let stats = pack_wuhb(
            WuhbBundleSpec {
                rpx: EntryPayload::from_bytes(valid_rpx()),
                meta: sample_meta(),
                entries: vec![WuhbEntry {
                    romfs_path: "content/data.bin".into(),
                    payload: EntryPayload::from_bytes(vec![0x5Au8; 64 * 1024]),
                }],
            },
            &out_path,
            &cancel,
            &|_, _, _| {},
        )?;

        let disk_bytes = fs::read(&out_path)?;
        let expected_sha = hex::encode(Sha256::digest(&disk_bytes));
        assert_eq!(stats.verified_sha256, expected_sha);

        // Uncached read-back succeeds on valid file
        let checked = verify_wuhb_file_uncached(
            &out_path,
            stats.total_bytes,
            &stats.verified_sha256,
            &cancel,
            &|_, _| {},
        )?;
        assert_eq!(checked, expected_sha);

        // Single-byte flip MUST fail uncached read-back verification
        let mut corrupted = disk_bytes.clone();
        corrupted[0x210] ^= 0x01;
        fs::write(&out_path, &corrupted)?;
        assert!(verify_wuhb_file_uncached(
            &out_path,
            stats.total_bytes,
            &stats.verified_sha256,
            &cancel,
            &|_, _| {},
        )
        .is_err());
        Ok(())
    }
}
