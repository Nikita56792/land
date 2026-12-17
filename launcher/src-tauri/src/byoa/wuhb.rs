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
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const WUHB_MAGIC: &[u8; 4] = b"WUHB";
const WUHB_HEADER_SIZE: u32 = 0x50;
const WUHB_DATA_OFFSET: u64 = 0x200;
const SENTINEL: u32 = 0xFFFF_FFFF;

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

impl WuhbMeta {
    pub fn format_meta_ini(&self) -> Vec<u8> {
        format!(
            "[menu]\nlongname={}\nshortname={}\nauthor={}\n",
            self.long_name, self.short_name, self.author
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

fn align4_u32(v: u32) -> u32 {
    (v + 3) & !3
}

fn align4_u64(v: u64) -> u64 {
    (v + 3) & !3
}

fn align16_u64(v: u64) -> u64 {
    (v + 15) & !15
}

enum TreeChild {
    Dir(usize),
    File(usize),
}

struct DirRec {
    name: String,
    parent_idx: usize,
    children: Vec<TreeChild>,
    child_dir_map: HashMap<String, usize>,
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

    fn ensure_dir(&mut self, parent_idx: usize, name: &str) -> usize {
        if let Some(&existing) = self.dirs[parent_idx].child_dir_map.get(name) {
            return existing;
        }
        let idx = self.dirs.len();
        self.dirs.push(DirRec {
            name: name.to_string(),
            parent_idx,
            children: Vec::new(),
            child_dir_map: HashMap::new(),
            meta_offset: 0,
            sibling_offset: SENTINEL,
            child_dir_offset: SENTINEL,
            child_file_offset: SENTINEL,
            hash_next_offset: SENTINEL,
        });
        self.dirs[parent_idx]
            .child_dir_map
            .insert(name.to_string(), idx);
        self.dirs[parent_idx].children.push(TreeChild::Dir(idx));
        idx
    }

    fn insert_file(&mut self, rel_path: &str, payload: EntryPayload) -> Result<()> {
        let norm = rel_path.trim().replace('\\', "/");
        let norm = norm.trim_start_matches('/');
        let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
        ensure!(!parts.is_empty(), "WUHB entry path cannot be empty");
        for seg in &parts {
            ensure!(
                *seg != "." && *seg != ".." && !seg.contains('\0'),
                "Unsafe WUHB path segment: {rel_path}"
            );
        }

        let mut dir_idx = 0usize;
        for &dir_name in &parts[..parts.len() - 1] {
            dir_idx = self.ensure_dir(dir_idx, dir_name);
        }
        let file_name = parts[parts.len() - 1].to_string();
        let data_size = payload.size();
        let file_idx = self.files.len();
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
    fn calc_dir_offsets(&mut self, dir_idx: usize, cursor: &mut u32) {
        self.dirs[dir_idx].meta_offset = *cursor;
        let name_len = self.dirs[dir_idx].name.len() as u32;
        *cursor += 0x18 + align4_u32(name_len);

        let subdirs: Vec<usize> = self.dirs[dir_idx]
            .children
            .iter()
            .filter_map(|c| match *c {
                TreeChild::Dir(d) => Some(d),
                TreeChild::File(_) => None,
            })
            .collect();
        for sub in subdirs {
            self.calc_dir_offsets(sub, cursor);
        }
    }

    /// Pass 3: Post-order DFS (child directories FIRST, then direct files of current dir)
    /// -> assigns `file.data_offset` (16-byte aligned) and `file.meta_offset`.
    fn calc_file_offsets(
        &mut self,
        dir_idx: usize,
        data_cursor: &mut u64,
        meta_cursor: &mut u32,
        file_write_order: &mut Vec<usize>,
    ) {
        let subdirs: Vec<usize> = self.dirs[dir_idx]
            .children
            .iter()
            .filter_map(|c| match *c {
                TreeChild::Dir(d) => Some(d),
                TreeChild::File(_) => None,
            })
            .collect();
        for sub in subdirs {
            self.calc_file_offsets(sub, data_cursor, meta_cursor, file_write_order);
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
            let aligned_off = align16_u64(*data_cursor);
            let fsize = self.files[fidx].data_size;
            self.files[fidx].data_offset = aligned_off;
            *data_cursor = aligned_off + fsize;

            self.files[fidx].meta_offset = *meta_cursor;
            let name_len = self.files[fidx].name.len() as u32;
            *meta_cursor += 0x20 + align4_u32(name_len);

            file_write_order.push(fidx);
        }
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

struct WuhbTempGuard(PathBuf);

impl WuhbTempGuard {
    fn disarm(&mut self) {
        self.0.clear();
    }
}

impl Drop for WuhbTempGuard {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.0);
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
    Ok(())
}

/// Low-level WUHB RomFS packer preserving exact entry insertion order.
/// Used by `pack_wuhb` and by bit-exact parity tests.
pub fn pack_wuhb_raw_entries(
    entries: Vec<WuhbEntry>,
    output_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WuhbPackStats> {
    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB packing cancelled (cancelled)");
    }
    validate_fat32_filename(output_path)?;
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut tree = RomfsTree::new();
    for entry in entries {
        tree.insert_file(&entry.romfs_path, entry.payload)?;
    }

    // Pass 2: directory metadata offsets
    let mut dir_meta_actual = 0u32;
    tree.calc_dir_offsets(0, &mut dir_meta_actual);

    // Pass 3: file data offsets & file metadata offsets (post-order DFS matching wuhbtool)
    let mut data_cursor = 0u64;
    let mut file_meta_size = 0u32;
    let mut file_write_order = Vec::with_capacity(tree.files.len());
    tree.calc_file_offsets(0, &mut data_cursor, &mut file_meta_size, &mut file_write_order);

    // Pass 4: sibling/child offset chains
    tree.update_siblings_and_children();

    // Exact wuhbtool quirk (+1 dir in bucket count, +0x18 trailing zero bytes in dir_meta)
    let dir_hash_buckets = romfs_get_hash_table_count((tree.dirs.len() as u32) + 1);
    let dir_meta_size = dir_meta_actual + 0x18;
    let file_hash_buckets = romfs_get_hash_table_count(tree.files.len() as u32);

    let mut dir_hash = vec![SENTINEL; dir_hash_buckets as usize];
    let mut file_hash = vec![SENTINEL; file_hash_buckets as usize];
    let mut dir_meta = vec![0u8; dir_meta_size as usize];
    let mut file_meta = vec![0u8; file_meta_size as usize];

    // Pass 5: populate hash tables & metadata buffers
    tree.populate_tables(0, &mut dir_hash, &mut file_hash, &mut dir_meta, &mut file_meta);

    let dir_hash_off = align4_u64(WUHB_DATA_OFFSET + data_cursor);
    let dir_hash_size = u64::from(dir_hash_buckets) * 4;
    let dir_meta_off = dir_hash_off + dir_hash_size;
    let dir_meta_size_u64 = u64::from(dir_meta_size);
    let file_hash_off = dir_meta_off + dir_meta_size_u64;
    let file_hash_size = u64::from(file_hash_buckets) * 4;
    let file_meta_off = file_hash_off + file_hash_size;
    let file_meta_size_u64 = u64::from(file_meta_size);
    let total_file_size = file_meta_off + file_meta_size_u64;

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

    let staging = PathBuf::from(format!("{}.parhelio.tmp", output_path.display()));
    let mut staging_guard = WuhbTempGuard(staging.clone());
    let mut writer = BufWriter::with_capacity(
        2 * 1024 * 1024,
        File::create(&staging)
            .with_context(|| format!("Failed to create {}", staging.display()))?,
    );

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
                let n = reader.read(&mut copy_buf[..want])?;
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

    writer.into_inner()?.sync_all()?;
    if cancel.load(Ordering::Relaxed) {
        bail!("WUHB packing cancelled (cancelled)");
    }
    if output_path.exists() {
        let _ = fs::remove_file(output_path);
    }
    fs::rename(&staging, output_path)?;
    staging_guard.disarm();
    on_progress(
        total_file_size,
        total_file_size,
        output_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("bundle.wuhb"),
    );

    Ok(WuhbPackStats {
        output_path: output_path.to_path_buf(),
        total_bytes: total_file_size,
        file_count: tree.files.len(),
        dir_count: tree.dirs.len(),
    })
}

/// Pack a high-level `WuhbBundleSpec` (`code/root.rpx`, `meta/meta.ini`, optional gzipped TGAs,
/// and `content/**`) into a 100% Aroma-compatible `.wuhb` file.
pub fn pack_wuhb(
    spec: WuhbBundleSpec,
    output_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<WuhbPackStats> {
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

    pack_wuhb_raw_entries(all_entries, output_path, cancel, on_progress)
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

impl WuhbReader {
    pub fn open(path: &Path) -> Result<Self> {
        let mut f = File::open(path)
            .with_context(|| format!("Failed to open WUHB {}", path.display()))?;
        let file_len = f.metadata()?.len();
        ensure!(file_len >= 0x50, "File is too small to be a .wuhb");

        let mut hdr = [0u8; 0x50];
        f.read_exact(&mut hdr)?;
        ensure!(&hdr[0..4] == WUHB_MAGIC, "Not a valid WUHB file (bad magic)");
        let hdr_size = u32::from_be_bytes(hdr[4..8].try_into()?);
        ensure!(hdr_size == WUHB_HEADER_SIZE, "Unsupported WUHB header size {hdr_size}");

        let dir_meta_off = u64::from_be_bytes(hdr[0x18..0x20].try_into()?);
        let dir_meta_sz = u64::from_be_bytes(hdr[0x20..0x28].try_into()?);
        let file_meta_off = u64::from_be_bytes(hdr[0x38..0x40].try_into()?);
        let file_meta_sz = u64::from_be_bytes(hdr[0x40..0x48].try_into()?);
        let data_off = u64::from_be_bytes(hdr[0x48..0x50].try_into()?);

        ensure!(
            dir_meta_off + dir_meta_sz <= file_len && file_meta_off + file_meta_sz <= file_len,
            "WUHB metadata tables extend beyond EOF"
        );

        let mut dir_meta = vec![0u8; dir_meta_sz as usize];
        f.seek(SeekFrom::Start(dir_meta_off))?;
        f.read_exact(&mut dir_meta)?;

        let mut file_meta = vec![0u8; file_meta_sz as usize];
        f.seek(SeekFrom::Start(file_meta_off))?;
        f.read_exact(&mut file_meta)?;

        let mut files = Vec::new();
        let mut index = HashMap::new();
        Self::walk_dir(
            0,
            "",
            data_off,
            file_len,
            &dir_meta,
            &file_meta,
            &mut files,
            &mut index,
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
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < 64, "WUHB directory nesting exceeds limit");
        let off = dir_off as usize;
        ensure!(off + 0x18 <= dir_meta.len(), "WUHB dir entry out of bounds");

        let mut child_dir = u32::from_be_bytes(dir_meta[off + 8..off + 12].try_into()?);
        let mut child_file = u32::from_be_bytes(dir_meta[off + 12..off + 16].try_into()?);

        // Walk child dirs first (matches wuhbtool order)
        while child_dir != SENTINEL {
            let co = child_dir as usize;
            ensure!(co + 0x18 <= dir_meta.len(), "WUHB child dir out of bounds");
            let sibling = u32::from_be_bytes(dir_meta[co + 4..co + 8].try_into()?);
            let name_len = u32::from_be_bytes(dir_meta[co + 20..co + 24].try_into()?) as usize;
            ensure!(co + 24 + name_len <= dir_meta.len(), "WUHB dir name OOB");
            let name = std::str::from_utf8(&dir_meta[co + 24..co + 24 + name_len])?;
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
                depth + 1,
            )?;
            child_dir = sibling;
        }

        // Walk direct files
        while child_file != SENTINEL {
            let fo = child_file as usize;
            ensure!(fo + 0x20 <= file_meta.len(), "WUHB file entry out of bounds");
            let sibling = u32::from_be_bytes(file_meta[fo + 4..fo + 8].try_into()?);
            let rel_data_off = u64::from_be_bytes(file_meta[fo + 8..fo + 16].try_into()?);
            let fsize = u64::from_be_bytes(file_meta[fo + 16..fo + 24].try_into()?);
            let name_len = u32::from_be_bytes(file_meta[fo + 28..fo + 32].try_into()?) as usize;
            ensure!(fo + 32 + name_len <= file_meta.len(), "WUHB file name OOB");
            let name = std::str::from_utf8(&file_meta[fo + 32..fo + 32 + name_len])?;
            let abs_off = data_off
                .checked_add(rel_data_off)
                .context("WUHB file data offset overflow")?;
            ensure!(abs_off + fsize <= file_len, "WUHB file data exceeds EOF");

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
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(info.abs_offset))?;
        let mut buf = vec![0u8; info.size as usize];
        f.read_exact(&mut buf)?;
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
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(info.abs_offset + offset))?;
        let mut buf = vec![0u8; avail];
        f.read_exact(&mut buf)?;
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

    #[test]
    fn wuhb_fat32_validation_and_cancel_cleanup() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let bad_path = tmp.path().join("bad?.wuhb");
        let spec_bad = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(vec![1, 2, 3, 4]),
            meta: WuhbMeta {
                long_name: "Bad".into(),
                short_name: "Bad".into(),
                author: "Parhelio".into(),
                icon_tga: None,
                boot_tv_tga: None,
                boot_drc_tga: None,
            },
            entries: Vec::new(),
        };
        let cancel_false = AtomicBool::new(false);
        assert!(pack_wuhb(spec_bad, &bad_path, &cancel_false, &|_, _, _| {}).is_err());

        let out_path = tmp.path().join("Cancelled.wuhb");
        let spec = WuhbBundleSpec {
            rpx: EntryPayload::from_bytes(vec![1, 2, 3, 4]),
            meta: WuhbMeta {
                long_name: "Cancel".into(),
                short_name: "Cancel".into(),
                author: "Parhelio".into(),
                icon_tga: None,
                boot_tv_tga: None,
                boot_drc_tga: None,
            },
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
}
