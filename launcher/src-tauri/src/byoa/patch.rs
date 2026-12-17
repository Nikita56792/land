//! 100% Pure-Rust Binary Patch Engine (BPS1 + RFC 3284 VCDIFF) + `.ppack` Manifest Loader
//! + Dual-Mirror Patch Pack Fetcher (Cloud.ru + Cloudflare R2, zero Tauri dependency).

use crate::byoa::inputs::sanitize_zip_rel_path;
use crate::mirrors::{build_release_url, resolve_mirror_order};
use anyhow::{anyhow, bail, ensure, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use zip::ZipArchive;

/// Compute lowercase hex SHA-256 of an in-memory slice.
pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Compute lowercase hex SHA-256 from any streaming `Read`er.
pub fn sha256_reader(reader: &mut dyn Read) -> Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Compute lowercase hex SHA-256 of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).with_context(|| format!("Failed to open {}", path.display()))?;
    sha256_reader(&mut f)
}

// ============================================================================
// Beat Patch System (BPS1) — Encoder & Decoder with Triple CRC32 Verification
// ============================================================================

fn read_bps_varint(data: &[u8], pos: &mut usize) -> Result<u64> {
    let mut out: u64 = 0;
    let mut shift: u32 = 0;
    loop {
        ensure!(*pos < data.len(), "BPS: unexpected EOF in varint");
        let x = data[*pos];
        *pos += 1;
        let term = ((x & 0x7f) as u64)
            .checked_shl(shift)
            .context("BPS: varint shift overflow")?;
        out = out.checked_add(term).context("BPS: varint overflow")?;
        if (x & 0x80) != 0 {
            return Ok(out);
        }
        shift += 7;
        ensure!(shift < 64, "BPS: varint exceeds 64 bits");
        out = out
            .checked_add(1u64 << shift)
            .context("BPS: varint bias overflow")?;
    }
}

fn write_bps_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let x = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(0x80 | x);
            break;
        }
        out.push(x);
        value -= 1;
    }
}

fn decode_bps_signed(raw: u64) -> Result<i64> {
    let mag = (raw >> 1) as i64;
    if (raw & 1) != 0 {
        Ok(-mag)
    } else {
        Ok(mag)
    }
}

fn encode_bps_signed(delta: i64) -> u64 {
    if delta < 0 {
        ((delta.unsigned_abs()) << 1) | 1
    } else {
        (delta as u64) << 1
    }
}

/// Apply a Beat Patch System (`BPS1`) patch to `source`, verifying patch CRC32,
/// source CRC32, and target CRC32 strictly.
pub fn apply_bps(source: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
    ensure!(patch.len() >= 19, "BPS: patch is too small");
    ensure!(&patch[..4] == b"BPS1", "BPS: invalid magic (expected BPS1)");

    let body_end = patch.len() - 12;
    let expected_src_crc = u32::from_le_bytes(patch[body_end..body_end + 4].try_into()?);
    let expected_dst_crc = u32::from_le_bytes(patch[body_end + 4..body_end + 8].try_into()?);
    let expected_patch_crc = u32::from_le_bytes(patch[body_end + 8..body_end + 12].try_into()?);

    let actual_patch_crc = crc32fast::hash(&patch[..patch.len() - 4]);
    ensure!(
        actual_patch_crc == expected_patch_crc,
        "BPS: patch CRC32 mismatch (expected {:08x}, got {:08x})",
        expected_patch_crc,
        actual_patch_crc
    );

    let actual_src_crc = crc32fast::hash(source);
    ensure!(
        actual_src_crc == expected_src_crc,
        "BPS: source file CRC32 mismatch (expected {:08x}, got {:08x})",
        expected_src_crc,
        actual_src_crc
    );

    let mut pos = 4usize;
    let src_size = read_bps_varint(patch, &mut pos)? as usize;
    ensure!(
        source.len() == src_size,
        "BPS: source size mismatch (expected {}, got {})",
        src_size,
        source.len()
    );
    let dst_size = read_bps_varint(patch, &mut pos)? as usize;
    let meta_size = read_bps_varint(patch, &mut pos)? as usize;
    ensure!(
        pos.checked_add(meta_size).is_some_and(|e| e <= body_end),
        "BPS: metadata exceeds patch bounds"
    );
    pos += meta_size;

    let mut target = Vec::with_capacity(dst_size);
    let mut src_rel_off: i64 = 0;
    let mut dst_rel_off: i64 = 0;

    while pos < body_end {
        let cmd = read_bps_varint(patch, &mut pos)?;
        let action = cmd & 3;
        let len = ((cmd >> 2) + 1) as usize;
        ensure!(
            target.len().checked_add(len).is_some_and(|e| e <= dst_size),
            "BPS: target write exceeds declared target size"
        );

        match action {
            0 => {
                // SourceRead
                let start = target.len();
                let end = start
                    .checked_add(len)
                    .context("BPS: SourceRead overflow")?;
                ensure!(end <= source.len(), "BPS: SourceRead out of bounds");
                target.extend_from_slice(&source[start..end]);
            }
            1 => {
                // TargetRead
                let end = pos
                    .checked_add(len)
                    .context("BPS: TargetRead overflow")?;
                ensure!(end <= body_end, "BPS: TargetRead out of bounds");
                target.extend_from_slice(&patch[pos..end]);
                pos = end;
            }
            2 => {
                // SourceCopy
                let delta = decode_bps_signed(read_bps_varint(patch, &mut pos)?)?;
                src_rel_off = src_rel_off
                    .checked_add(delta)
                    .context("BPS: SourceCopy offset overflow")?;
                ensure!(src_rel_off >= 0, "BPS: negative SourceCopy offset");
                let start = src_rel_off as usize;
                let end = start
                    .checked_add(len)
                    .context("BPS: SourceCopy end overflow")?;
                ensure!(end <= source.len(), "BPS: SourceCopy out of bounds");
                target.extend_from_slice(&source[start..end]);
                src_rel_off = end as i64;
            }
            3 => {
                // TargetCopy (byte-by-byte so overlapping RLE repeats work!)
                let delta = decode_bps_signed(read_bps_varint(patch, &mut pos)?)?;
                dst_rel_off = dst_rel_off
                    .checked_add(delta)
                    .context("BPS: TargetCopy offset overflow")?;
                ensure!(dst_rel_off >= 0, "BPS: negative TargetCopy offset");
                for _ in 0..len {
                    let idx = dst_rel_off as usize;
                    ensure!(idx < target.len(), "BPS: TargetCopy out of bounds");
                    let b = target[idx];
                    target.push(b);
                    dst_rel_off += 1;
                }
            }
            _ => unreachable!(),
        }
    }

    ensure!(
        target.len() == dst_size,
        "BPS: decoded size mismatch (expected {}, got {})",
        dst_size,
        target.len()
    );

    let actual_dst_crc = crc32fast::hash(&target);
    ensure!(
        actual_dst_crc == expected_dst_crc,
        "BPS: target CRC32 mismatch (expected {:08x}, got {:08x})",
        expected_dst_crc,
        actual_dst_crc
    );

    Ok(target)
}

/// Encode a compact, spec-compliant `BPS1` patch from `source` to `target`.
/// Uses SourceRead for matching in-place spans, a fast 8-byte hash index for SourceCopy
/// matches, and TargetRead for literal differences.
pub fn encode_bps(source: &[u8], target: &[u8], metadata: &[u8]) -> Vec<u8> {
    let mut patch = Vec::with_capacity(64 + metadata.len());
    patch.extend_from_slice(b"BPS1");
    write_bps_varint(&mut patch, source.len() as u64);
    write_bps_varint(&mut patch, target.len() as u64);
    write_bps_varint(&mut patch, metadata.len() as u64);
    patch.extend_from_slice(metadata);

    // Index 8-byte blocks in source for fast shifted SourceCopy matching
    let mut src_index: HashMap<[u8; 8], usize> = HashMap::new();
    if source.len() >= 8 {
        let step = if source.len() > 4 * 1024 * 1024 { 8 } else { 4 };
        let mut i = 0usize;
        while i + 8 <= source.len() {
            let key: [u8; 8] = source[i..i + 8].try_into().unwrap();
            src_index.entry(key).or_insert(i);
            i += step;
        }
    }

    let mut pos = 0usize;
    let mut src_rel_off: i64 = 0;
    let mut pending_literals: Vec<u8> = Vec::new();

    let flush_literals = |patch: &mut Vec<u8>, lits: &mut Vec<u8>| {
        if !lits.is_empty() {
            write_bps_varint(patch, (((lits.len() - 1) as u64) << 2) | 1);
            patch.extend_from_slice(lits);
            lits.clear();
        }
    };

    while pos < target.len() {
        // 1. Check in-place SourceRead match
        let mut same_len = 0usize;
        while pos + same_len < target.len()
            && pos + same_len < source.len()
            && target[pos + same_len] == source[pos + same_len]
        {
            same_len += 1;
        }
        if same_len >= 4 {
            flush_literals(&mut patch, &mut pending_literals);
            write_bps_varint(&mut patch, ((same_len - 1) as u64) << 2);
            pos += same_len;
            continue;
        }

        // 2. Check shifted SourceCopy match (>= 8 bytes)
        if pos + 8 <= target.len() {
            let key: [u8; 8] = target[pos..pos + 8].try_into().unwrap();
            if let Some(&src_pos) = src_index.get(&key) {
                let mut copy_len = 8usize;
                while pos + copy_len < target.len()
                    && src_pos + copy_len < source.len()
                    && target[pos + copy_len] == source[src_pos + copy_len]
                {
                    copy_len += 1;
                }
                flush_literals(&mut patch, &mut pending_literals);
                write_bps_varint(&mut patch, (((copy_len - 1) as u64) << 2) | 2);
                let delta = (src_pos as i64) - src_rel_off;
                write_bps_varint(&mut patch, encode_bps_signed(delta));
                src_rel_off = (src_pos + copy_len) as i64;
                pos += copy_len;
                continue;
            }
        }

        pending_literals.push(target[pos]);
        pos += 1;
    }

    flush_literals(&mut patch, &mut pending_literals);

    let src_crc = crc32fast::hash(source);
    let dst_crc = crc32fast::hash(target);
    patch.extend_from_slice(&src_crc.to_le_bytes());
    patch.extend_from_slice(&dst_crc.to_le_bytes());
    let patch_crc = crc32fast::hash(&patch);
    patch.extend_from_slice(&patch_crc.to_le_bytes());
    patch
}

// ============================================================================
// RFC 3284 VCDIFF (xdelta3) Pure-Rust Decoder
// ============================================================================

#[derive(Debug, Clone, Copy)]
enum VcdInstKind {
    Noop,
    Add,
    Run,
    Copy(u8), // mode 0..=8
}

#[derive(Debug, Clone, Copy)]
struct VcdCodeEntry {
    first: (VcdInstKind, u8),
    second: (VcdInstKind, u8),
}

fn build_default_vcdiff_code_table() -> [VcdCodeEntry; 256] {
    let noop = (VcdInstKind::Noop, 0);
    let mut table = [VcdCodeEntry {
        first: noop,
        second: noop,
    }; 256];

    // Index 0: RUN size 0
    table[0].first = (VcdInstKind::Run, 0);
    // Indices 1..=18: ADD size 0..=17
    for sz in 0u8..=17 {
        table[(1 + sz) as usize].first = (VcdInstKind::Add, sz);
    }
    // Indices 19..=162: COPY mode 0..=8, size 0, 4..=18
    let mut idx = 19usize;
    for mode in 0u8..=8 {
        table[idx].first = (VcdInstKind::Copy(mode), 0);
        idx += 1;
        for sz in 4u8..=18 {
            table[idx].first = (VcdInstKind::Copy(mode), sz);
            idx += 1;
        }
    }
    // Indices 163..=234: ADD (1..=4) + COPY (mode 0..=5, size 4..=6)
    for mode in 0u8..=5 {
        for add_sz in 1u8..=4 {
            for copy_sz in 4u8..=6 {
                table[idx] = VcdCodeEntry {
                    first: (VcdInstKind::Add, add_sz),
                    second: (VcdInstKind::Copy(mode), copy_sz),
                };
                idx += 1;
            }
        }
    }
    // Indices 235..=246: ADD (1..=4) + COPY (mode 6..=8, size 4)
    for mode in 6u8..=8 {
        for add_sz in 1u8..=4 {
            table[idx] = VcdCodeEntry {
                first: (VcdInstKind::Add, add_sz),
                second: (VcdInstKind::Copy(mode), 4),
            };
            idx += 1;
        }
    }
    // Indices 247..=255: COPY (mode 0..=8, size 4) + ADD (1)
    for mode in 0u8..=8 {
        table[idx] = VcdCodeEntry {
            first: (VcdInstKind::Copy(mode), 4),
            second: (VcdInstKind::Add, 1),
        };
        idx += 1;
    }
    debug_assert_eq!(idx, 256);
    table
}

fn read_vcd_u64(buf: &[u8], pos: &mut usize) -> Result<u64> {
    let mut val: u64 = 0;
    for _ in 0..10 {
        ensure!(*pos < buf.len(), "VCDIFF: unexpected EOF in integer");
        let b = buf[*pos];
        *pos += 1;
        val = (val << 7) | u64::from(b & 0x7f);
        if (b & 0x80) == 0 {
            return Ok(val);
        }
    }
    bail!("VCDIFF: integer overflow (>10 bytes)")
}

struct VcdAddressCache {
    near: [u64; 4],
    next_slot: usize,
    same: [u64; 3 * 256],
}

impl VcdAddressCache {
    fn new() -> Self {
        Self {
            near: [0; 4],
            next_slot: 0,
            same: [0; 3 * 256],
        }
    }

    fn update(&mut self, addr: u64) {
        self.near[self.next_slot] = addr;
        self.next_slot = (self.next_slot + 1) % 4;
        self.same[(addr % (3 * 256)) as usize] = addr;
    }

    fn decode(&mut self, mode: u8, here: u64, addr_stream: &[u8], addr_pos: &mut usize) -> Result<u64> {
        let addr = match mode {
            0 => read_vcd_u64(addr_stream, addr_pos)?, // VCD_SELF
            1 => {
                // VCD_HERE
                let off = read_vcd_u64(addr_stream, addr_pos)?;
                here.checked_sub(off)
                    .context("VCDIFF: VCD_HERE underflow")?
            }
            2..=5 => {
                // NEAR cache
                let m = (mode - 2) as usize;
                let off = read_vcd_u64(addr_stream, addr_pos)?;
                self.near[m]
                    .checked_add(off)
                    .context("VCDIFF: NEAR overflow")?
            }
            6..=8 => {
                // SAME cache
                let m = (mode - 6) as usize;
                ensure!(*addr_pos < addr_stream.len(), "VCDIFF: EOF in SAME addr");
                let b = addr_stream[*addr_pos] as usize;
                *addr_pos += 1;
                self.same[m * 256 + b]
            }
            _ => bail!("VCDIFF: invalid address mode {mode}"),
        };
        self.update(addr);
        Ok(addr)
    }
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

/// Apply an RFC 3284 VCDIFF (`xdelta3`) patch to `source`.
/// Supports standard RFC 3284 (`VCD_SOURCE`, `VCD_TARGET`, xdelta3 `VCD_ADLER32`,
/// xdelta3 `VCD_APPHEADER`, full default 256-entry code table).
/// Note: create xdelta3 patches with `-S none` (no secondary DJW/LZMA compressor) so
/// every window decodes cleanly in pure Rust.
pub fn apply_vcdiff(source: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
    ensure!(patch.len() >= 5, "VCDIFF: patch too short");
    ensure!(
        patch[0] == 0xD6 && patch[1] == 0xC3 && patch[2] == 0xC4,
        "VCDIFF: invalid magic bytes"
    );
    ensure!(
        patch[3] == 0x00,
        "VCDIFF: unsupported version byte 0x{:02x}",
        patch[3]
    );

    let mut pos = 5usize;
    let hdr_ind = patch[4];
    if (hdr_ind & 0x01) != 0 {
        ensure!(pos < patch.len(), "VCDIFF: truncated secondary compressor ID");
        let comp_id = patch[pos];
        bail!(
            "VCDIFF: secondary compressor (id={comp_id}) is not enabled; generate patches with `xdelta3 -S none` or BPS"
        );
    }
    if (hdr_ind & 0x02) != 0 {
        bail!("VCDIFF: custom application code tables are not supported");
    }
    if (hdr_ind & 0x04) != 0 {
        // xdelta3 VCD_APPHEADER extension
        let app_len = read_vcd_u64(patch, &mut pos)? as usize;
        ensure!(
            pos.checked_add(app_len).is_some_and(|e| e <= patch.len()),
            "VCDIFF: truncated app header"
        );
        pos += app_len;
    }

    let code_table = build_default_vcdiff_code_table();
    let mut output: Vec<u8> = Vec::new();

    while pos < patch.len() {
        let win_ind = patch[pos];
        pos += 1;

        let has_source = (win_ind & 0x01) != 0;
        let has_target = (win_ind & 0x02) != 0;
        let has_adler = (win_ind & 0x04) != 0;
        ensure!(
            !(has_source && has_target),
            "VCDIFF: window cannot set both VCD_SOURCE and VCD_TARGET"
        );

        let (seg_len, seg_pos) = if has_source || has_target {
            let len = read_vcd_u64(patch, &mut pos)? as usize;
            let off = read_vcd_u64(patch, &mut pos)? as usize;
            (len, off)
        } else {
            (0, 0)
        };

        let delta_len = read_vcd_u64(patch, &mut pos)? as usize;
        let delta_start = pos;
        let delta_end = delta_start
            .checked_add(delta_len)
            .context("VCDIFF: delta window overflow")?;
        ensure!(delta_end <= patch.len(), "VCDIFF: truncated delta window");

        let target_win_len = read_vcd_u64(patch, &mut pos)? as usize;
        ensure!(pos < delta_end, "VCDIFF: missing delta indicator");
        let delta_ind = patch[pos];
        pos += 1;
        ensure!(
            delta_ind == 0,
            "VCDIFF: compressed delta sections (indicator=0x{:02x}) require `-S none`",
            delta_ind
        );

        let data_len = read_vcd_u64(patch, &mut pos)? as usize;
        let inst_len = read_vcd_u64(patch, &mut pos)? as usize;
        let addr_len = read_vcd_u64(patch, &mut pos)? as usize;

        let expected_adler = if has_adler {
            ensure!(pos + 4 <= delta_end, "VCDIFF: truncated Adler-32");
            let v = u32::from_be_bytes(patch[pos..pos + 4].try_into()?);
            pos += 4;
            Some(v)
        } else {
            None
        };

        let data_end = pos.checked_add(data_len).context("VCDIFF: data overflow")?;
        let inst_end = data_end.checked_add(inst_len).context("VCDIFF: inst overflow")?;
        let addr_end = inst_end.checked_add(addr_len).context("VCDIFF: addr overflow")?;
        ensure!(addr_end <= delta_end, "VCDIFF: section lengths exceed delta window");

        let data_sec = &patch[pos..data_end];
        let inst_sec = &patch[data_end..inst_end];
        let addr_sec = &patch[inst_end..addr_end];
        pos = delta_end;

        let seg_slice: &[u8] = if has_source {
            let end = seg_pos.checked_add(seg_len).context("VCDIFF: source slice overflow")?;
            ensure!(end <= source.len(), "VCDIFF: source segment out of bounds");
            &source[seg_pos..end]
        } else if has_target {
            let end = seg_pos.checked_add(seg_len).context("VCDIFF: target slice overflow")?;
            ensure!(end <= output.len(), "VCDIFF: target segment out of bounds");
            &output[seg_pos..end]
        } else {
            &[]
        };

        let mut win_out = Vec::with_capacity(target_win_len);
        let mut data_pos = 0usize;
        let mut inst_pos = 0usize;
        let mut addr_pos = 0usize;
        let mut cache = VcdAddressCache::new();

        while inst_pos < inst_sec.len() {
            let opcode = inst_sec[inst_pos];
            inst_pos += 1;
            let entry = code_table[opcode as usize];

            for (kind, coded_sz) in [entry.first, entry.second] {
                if matches!(kind, VcdInstKind::Noop) {
                    continue;
                }
                let size = if coded_sz == 0 {
                    read_vcd_u64(inst_sec, &mut inst_pos)? as usize
                } else {
                    coded_sz as usize
                };

                match kind {
                    VcdInstKind::Noop => {}
                    VcdInstKind::Add => {
                        let end = data_pos
                            .checked_add(size)
                            .context("VCDIFF: ADD overflow")?;
                        ensure!(end <= data_sec.len(), "VCDIFF: ADD out of bounds");
                        win_out.extend_from_slice(&data_sec[data_pos..end]);
                        data_pos = end;
                    }
                    VcdInstKind::Run => {
                        ensure!(data_pos < data_sec.len(), "VCDIFF: RUN missing byte");
                        let b = data_sec[data_pos];
                        data_pos += 1;
                        win_out.resize(win_out.len() + size, b);
                    }
                    VcdInstKind::Copy(mode) => {
                        let here = (seg_len + win_out.len()) as u64;
                        let addr = cache.decode(mode, here, addr_sec, &mut addr_pos)? as usize;
                        for step in 0..size {
                            let idx = addr + step;
                            let byte = if idx < seg_len {
                                seg_slice[idx]
                            } else {
                                let t_idx = idx - seg_len;
                                ensure!(t_idx < win_out.len(), "VCDIFF: COPY out of bounds");
                                win_out[t_idx]
                            };
                            win_out.push(byte);
                        }
                    }
                }
            }
        }

        ensure!(
            win_out.len() == target_win_len,
            "VCDIFF: window output length mismatch (expected {}, got {})",
            target_win_len,
            win_out.len()
        );
        if let Some(exp) = expected_adler {
            let act = adler32(&win_out);
            ensure!(
                act == exp,
                "VCDIFF: window Adler-32 mismatch (expected {:08x}, got {:08x})",
                exp,
                act
            );
        }
        output.extend_from_slice(&win_out);
    }

    Ok(output)
}

// ============================================================================
// Parhelio Patch Pack (`.ppack` ZIP container + `manifest.json`)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchPackManifest {
    pub schema_version: u32,
    pub game_id: String,
    pub port_version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub required_sources: Vec<RequiredSourceRule>,
    #[serde(default)]
    pub operations: Vec<PatchOperation>,
    #[serde(default)]
    pub expected_outputs: Vec<ExpectedOutput>,
    #[serde(default)]
    pub extra: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequiredSourceRule {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub allowed_sha256: Vec<String>,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOperation {
    Copy {
        source_path: String,
        output_path: String,
    },
    BpsPatch {
        source_path: String,
        patch_entry: String,
        output_path: String,
    },
    VcdiffPatch {
        source_path: String,
        patch_entry: String,
        output_path: String,
    },
    OverlayClean {
        pack_entry: String,
        output_path: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedOutput {
    pub output_path: String,
    pub sha256: String,
    #[serde(default)]
    pub size: Option<u64>,
}

/// Verified in-memory or file-backed `.ppack` clean-room patch pack.
pub struct PatchPack {
    manifest: PatchPackManifest,
    entries: HashMap<String, Vec<u8>>,
}

impl PatchPack {
    pub fn open(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)
            .with_context(|| format!("Failed to read patch pack {}", path.display()))?;
        Self::from_bytes(bytes)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .context("Patch pack is not a valid .ppack ZIP archive")?;
        let mut entries = HashMap::new();
        for idx in 0..archive.len() {
            let mut entry = archive.by_index(idx)?;
            if entry.is_dir() {
                continue;
            }
            let Some(key) = sanitize_zip_rel_path(entry.name())? else {
                continue;
            };
            let mut data = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut data)?;
            entries.insert(key, data);
        }

        let manifest_bytes = entries
            .get("manifest.json")
            .context("Patch pack missing required manifest.json")?;
        let manifest: PatchPackManifest = serde_json::from_slice(manifest_bytes)
            .context("Invalid manifest.json in patch pack")?;
        Ok(Self { manifest, entries })
    }

    pub fn manifest(&self) -> &PatchPackManifest {
        &self.manifest
    }

    pub fn list_entries(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.entries.keys().cloned().collect();
        keys.sort();
        keys
    }

    pub fn exists(&self, name: &str) -> bool {
        let norm = name.trim_start_matches('/').replace('\\', "/");
        self.entries.contains_key(&norm)
    }

    pub fn read_entry(&self, name: &str) -> Result<Vec<u8>> {
        let norm = name.trim_start_matches('/').replace('\\', "/");
        self.entries
            .get(&norm)
            .cloned()
            .ok_or_else(|| anyhow!("Entry '{}' not found in .ppack", norm))
    }
}

// ============================================================================
// Pure-Rust Dual-Mirror `.ppack` Fetcher (Cloud.ru + Cloudflare R2 + Cache)
// ============================================================================

#[derive(Debug, Clone)]
pub struct PatchPackRef {
    /// Relative path under Parhelio release mirrors, e.g. `"byoa/minecraft-dualscreen-v688.ppack"`
    pub file_name: String,
    /// Strict lowercase hex SHA-256 verification digest (recommended for every shipped pack!)
    pub expected_sha256: Option<String>,
    pub expected_size: Option<u64>,
}

fn byoa_pack_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("parhelio-byoa")
        .join("packs")
}

fn safe_cache_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

struct TempFileGuard(PathBuf);

impl TempFileGuard {
    fn disarm(&mut self) {
        self.0.clear();
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

fn verify_pack_integrity(
    path: &Path,
    expected_sha256: Option<&str>,
    expected_size: Option<u64>,
) -> Result<bool> {
    if let Some(exp_sz) = expected_size {
        let actual_sz = fs::metadata(path)
            .with_context(|| format!("Failed to stat {}", path.display()))?
            .len();
        if actual_sz != exp_sz {
            return Ok(false);
        }
    }
    let Some(exp) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(true);
    };
    let actual = sha256_file(path)?;
    Ok(actual.eq_ignore_ascii_case(exp))
}

/// Resolves a `.ppack` from:
/// 1. `local_override` (if provided — verifies SHA-256 & size if specified),
/// 2. Local verified cache (`<cache_dir>/parhelio-byoa/packs/...`),
/// 3. Parhelio dual mirrors (Cloud.ru + Cloudflare R2) with automatic fastest-mirror ordering & strict SHA-256 verification.
pub fn resolve_or_fetch_patch_pack(
    spec: &PatchPackRef,
    local_override: Option<&Path>,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<PathBuf> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Patch pack download cancelled (cancelled)");
    }
    if let Some(local) = local_override {
        ensure!(
            local.is_file(),
            "Local patch pack not found: {}",
            local.display()
        );
        ensure!(
            verify_pack_integrity(local, spec.expected_sha256.as_deref(), spec.expected_size)?,
            "Local patch pack SHA-256/size verification failed for {}",
            local.display()
        );
        return Ok(local.to_path_buf());
    }

    let cache_dir = byoa_pack_cache_dir();
    fs::create_dir_all(&cache_dir)?;
    let cached_path = cache_dir.join(safe_cache_filename(&spec.file_name));

    if cached_path.is_file() {
        if verify_pack_integrity(
            &cached_path,
            spec.expected_sha256.as_deref(),
            spec.expected_size,
        )? {
            if let Ok(meta) = fs::metadata(&cached_path) {
                on_progress(meta.len(), meta.len(), &spec.file_name);
            }
            return Ok(cached_path);
        }
        let _ = fs::remove_file(&cached_path);
    }

    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            let fut = fetch_patch_pack_async(spec, &cached_path, cancel, on_progress);
            tokio::task::block_in_place(|| handle.block_on(fut))
        }
        Ok(_) => std::thread::scope(|scope| {
            scope
                .spawn(|| -> Result<PathBuf> {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .context("Failed to initialize tokio runtime for .ppack download")?;
                    rt.block_on(fetch_patch_pack_async(
                        spec,
                        &cached_path,
                        cancel,
                        on_progress,
                    ))
                })
                .join()
                .map_err(|_| anyhow!("Patch pack download thread panicked"))?
        }),
        Err(_) => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("Failed to initialize tokio runtime for .ppack download")?;
            rt.block_on(fetch_patch_pack_async(
                spec,
                &cached_path,
                cancel,
                on_progress,
            ))
        }
    }
}

async fn fetch_patch_pack_async(
    spec: &PatchPackRef,
    dest_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<PathBuf> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .user_agent("ParhelioBYOA/1.0")
        .build()?;

    let mirrors = resolve_mirror_order().await;
    let mut last_err: Option<anyhow::Error> = None;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    for mirror in mirrors {
        let url = build_release_url(&mirror.base_url, &spec.file_name);

        for attempt in 0..2usize {
            if cancel.load(Ordering::Relaxed) {
                bail!("Patch pack download cancelled (cancelled)");
            }

            let resp = match client.get(&url).send().await {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    last_err = Some(anyhow!("Mirror {} returned HTTP {}", mirror.id, r.status()));
                    if attempt == 0 {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                    }
                    continue;
                }
                Err(e) => {
                    last_err = Some(anyhow!("Mirror {} failed: {e}", mirror.id));
                    if attempt == 0 {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                    }
                    continue;
                }
            };

            let resp_content_len = resp.content_length();
            let total = resp_content_len.or(spec.expected_size).unwrap_or(0);
            let tmp_path = PathBuf::from(format!(
                "{}.{}-{attempt}.ppack.tmp",
                dest_path.display(),
                nonce
            ));
            let mut tmp_guard = TempFileGuard(tmp_path.clone());
            let mut out_file = File::create(&tmp_path)?;
            let mut hasher = Sha256::new();
            let mut downloaded: u64 = 0;

            let mut stream = resp.bytes_stream();
            let mut stream_err: Option<anyhow::Error> = None;
            let mut last_emit = std::time::Instant::now() - Duration::from_millis(200);
            while let Some(chunk_res) = stream.next().await {
                if cancel.load(Ordering::Relaxed) {
                    drop(out_file);
                    bail!("Patch pack download cancelled (cancelled)");
                }
                match chunk_res {
                    Ok(chunk) => {
                        out_file.write_all(&chunk)?;
                        hasher.update(&chunk);
                        downloaded = downloaded.saturating_add(chunk.len() as u64);
                        if last_emit.elapsed() >= Duration::from_millis(100)
                            || (total > 0 && downloaded >= total)
                        {
                            last_emit = std::time::Instant::now();
                            on_progress(downloaded, total, &spec.file_name);
                        }
                    }
                    Err(e) => {
                        stream_err = Some(anyhow!("Stream error from {}: {e}", mirror.id));
                        break;
                    }
                }
            }
            if stream_err.is_none() {
                on_progress(downloaded, total.max(downloaded), &spec.file_name);
            }

            if let Some(err) = stream_err {
                drop(out_file);
                last_err = Some(err);
                if attempt == 0 {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
                continue;
            }

            out_file.sync_all()?;
            drop(out_file);

            if let Some(cl) = resp_content_len {
                if downloaded != cl {
                    last_err = Some(anyhow!(
                        "Truncated patch pack from mirror {} ({downloaded}/{cl} B)",
                        mirror.id
                    ));
                    continue;
                }
            }

            if let Some(exp_sz) = spec.expected_size {
                if downloaded != exp_sz {
                    last_err = Some(anyhow!(
                        "Size mismatch from mirror {} (expected {exp_sz} B, got {downloaded} B)",
                        mirror.id
                    ));
                    continue;
                }
            }

            let actual_sha = hex::encode(hasher.finalize());
            if let Some(expected) = spec.expected_sha256.as_deref() {
                if !actual_sha.eq_ignore_ascii_case(expected.trim()) {
                    last_err = Some(anyhow!(
                        "SHA-256 mismatch from mirror {} (expected {}, got {})",
                        mirror.id,
                        expected,
                        actual_sha
                    ));
                    continue;
                }
            }

            if dest_path.exists() {
                let _ = fs::remove_file(dest_path);
            }
            fs::rename(&tmp_path, dest_path)?;
            tmp_guard.disarm();
            return Ok(dest_path.to_path_buf());
        }
    }

    Err(last_err.unwrap_or_else(|| {
        anyhow!(
            "Failed to download patch pack '{}' from all Parhelio mirrors",
            spec.file_name
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bps_roundtrip_and_crc_checks() -> Result<()> {
        let mut source = vec![0u8; 4096];
        for (i, b) in source.iter_mut().enumerate() {
            *b = (i.wrapping_mul(37) ^ (i >> 3)) as u8;
        }
        let mut target = source.clone();
        target[100..140].fill(0xAA);
        target.splice(500..520, b"PARHELIO_BYOA_TEST_PATCH_PAYLOAD".iter().copied());
        target.extend_from_slice(&source[2000..2600]);

        let patch = encode_bps(&source, &target, b"parhelio-test");
        let restored = apply_bps(&source, &patch)?;
        assert_eq!(restored, target);

        // Corrupt source -> rejected
        let mut bad_src = source.clone();
        bad_src[0] ^= 1;
        assert!(apply_bps(&bad_src, &patch).is_err());

        // Corrupt patch -> rejected
        let mut bad_patch = patch.clone();
        bad_patch[10] ^= 0xff;
        assert!(apply_bps(&source, &bad_patch).is_err());
        Ok(())
    }

    #[test]
    fn vcdiff_decodes_add_copy_run_and_adler32() -> Result<()> {
        let source = b"Hello Wii U World! Parhelio BYOA engine.";
        // Hand-crafted RFC 3284 VCDIFF window:
        // Copy 6 bytes from source[0..6] ("Hello ")
        // Add 6 bytes ("Aroma ")
        // Copy 12 bytes from source[6..18] ("Wii U World!")
        // Run 3 bytes of '!'
        let expected = b"Hello Aroma Wii U World!!!!";

        let data_sec: &[u8] = b"Aroma !"; // 6 bytes ADD + 1 byte RUN
        let inst_sec: Vec<u8> = vec![
            // Opcode 22 = COPY(mode 0, size 6) -> 19 + 1 + (6 - 4) = 22
            22,
            // Opcode 7 = ADD(size 6) -> 1 + 6 = 7
            7,
            // Opcode 28 = COPY(mode 0, size 12) -> 19 + 1 + (12 - 4) = 28
            28,
            // Opcode 0 = RUN(size 0) followed by varint 3
            0,
            3,
        ];

        let addr_sec: &[u8] = &[0, 6]; // VCD_SELF 0, VCD_SELF 6
        let adler = adler32(expected);

        let mut delta = vec![
            expected.len() as u8, // target window len
            0,                    // delta_indicator
            data_sec.len() as u8,
            inst_sec.len() as u8,
            addr_sec.len() as u8,
        ];
        delta.extend_from_slice(&adler.to_be_bytes());
        delta.extend_from_slice(data_sec);
        delta.extend_from_slice(&inst_sec);
        delta.extend_from_slice(addr_sec);

        let mut patch = vec![0xD6, 0xC3, 0xC4, 0x00, 0x00];
        patch.push(0x01 | 0x04); // VCD_SOURCE | VCD_ADLER32
        patch.push(source.len() as u8);
        patch.push(0); // source pos 0
        patch.push(delta.len() as u8);
        patch.extend_from_slice(&delta);

        let out = apply_vcdiff(source, &patch)?;
        assert_eq!(out.as_slice(), expected);
        Ok(())
    }
}
