//! 100% Pure-Rust Binary Patch Engine (BPS1 + RFC 3284 VCDIFF) + `.ppack` Manifest Loader
//! + Dual-Mirror Patch Pack Fetcher (Cloud.ru + Cloudflare R2, zero Tauri dependency).

use crate::byoa::inputs::sanitize_zip_rel_path;
use crate::byoa::{
    atomic_replace_file, byoa_state_dir, remove_existing_entry, PidLockGuard, ResilientTempFile,
};
use crate::mirrors::{
    build_release_url, demote_mirror, resolve_mirror_order_cancellable, LAUNCHER_USER_AGENT,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use zip::ZipArchive;

const MAX_PPACK_ENTRY_BYTES: u64 = 128 * 1024 * 1024;
const MAX_PPACK_TOTAL_BYTES: u64 = 128 * 1024 * 1024;
const MAX_PPACK_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PATCH_OUTPUT_BYTES: usize = 128 * 1024 * 1024;
const MAX_PREALLOC_BYTES: usize = 4 * 1024 * 1024;
const PROGRESS_THROTTLE: Duration = Duration::from_millis(120);
const WRITE_BUFFER_THRESHOLD: usize = 512 * 1024;
const PROGRESS_RESET_THRESHOLD: u64 = 512 * 1024;
const MAX_DOWNLOAD_FAILURES: usize = 8;
const MAX_TOTAL_DOWNLOAD_REQUESTS: usize = 64;
const FAILOVER_AFTER_CONSECUTIVE_FAILURES: usize = 3;
const LOCAL_FAILURES_BEFORE_SWITCH: usize = 2;

static PATCH_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Compute lowercase hex SHA-256 of an in-memory slice.
pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Compute lowercase hex SHA-256 from any streaming `Read`er.
pub fn sha256_reader(reader: &mut dyn Read) -> Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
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
    let mag = i64::try_from(raw >> 1).context("BPS: signed offset overflow")?;
    if (raw & 1) != 0 {
        mag.checked_neg().context("BPS: signed offset negation overflow")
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
    let src_size = usize::try_from(read_bps_varint(patch, &mut pos)?)
        .context("BPS: source size exceeds addressable range")?;
    ensure!(
        source.len() == src_size,
        "BPS: source size mismatch (expected {}, got {})",
        src_size,
        source.len()
    );
    let dst_size = usize::try_from(read_bps_varint(patch, &mut pos)?)
        .context("BPS: target size exceeds addressable range")?;
    ensure!(
        dst_size <= MAX_PATCH_OUTPUT_BYTES,
        "BPS: target size ({dst_size} B) exceeds 128 MiB safety cap"
    );
    let meta_size = usize::try_from(read_bps_varint(patch, &mut pos)?)
        .context("BPS: metadata size exceeds addressable range")?;
    ensure!(
        pos.checked_add(meta_size).is_some_and(|e| e <= body_end),
        "BPS: metadata exceeds patch bounds"
    );
    pos += meta_size;

    let mut target = Vec::with_capacity(dst_size.min(MAX_PREALLOC_BYTES));
    let mut src_rel_off: i64 = 0;
    let mut dst_rel_off: i64 = 0;

    while pos < body_end {
        let cmd = read_bps_varint(patch, &mut pos)?;
        let action = cmd & 3;
        let len_u64 = (cmd >> 2)
            .checked_add(1)
            .context("BPS: command length overflow")?;
        let len = usize::try_from(len_u64).context("BPS: command length exceeds usize")?;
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
        ensure!(
            val <= (u64::MAX >> 7),
            "VCDIFF: integer overflow (>64 bits)"
        );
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
        let app_len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
            .context("VCDIFF: app header length overflow")?;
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
            let len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
                .context("VCDIFF: segment length overflow")?;
            let off = usize::try_from(read_vcd_u64(patch, &mut pos)?)
                .context("VCDIFF: segment offset overflow")?;
            (len, off)
        } else {
            (0, 0)
        };

        let delta_len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
            .context("VCDIFF: delta length overflow")?;
        let delta_start = pos;
        let delta_end = delta_start
            .checked_add(delta_len)
            .context("VCDIFF: delta window overflow")?;
        ensure!(delta_end <= patch.len(), "VCDIFF: truncated delta window");

        let target_win_len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
            .context("VCDIFF: target window length overflow")?;
        ensure!(
            output
                .len()
                .checked_add(target_win_len)
                .is_some_and(|total| total <= MAX_PATCH_OUTPUT_BYTES),
            "VCDIFF: cumulative decoded size exceeds 128 MiB safety cap"
        );
        ensure!(pos < delta_end, "VCDIFF: missing delta indicator");
        let delta_ind = patch[pos];
        pos += 1;
        ensure!(
            delta_ind == 0,
            "VCDIFF: compressed delta sections (indicator=0x{:02x}) require `-S none`",
            delta_ind
        );

        let data_len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
            .context("VCDIFF: data section length overflow")?;
        let inst_len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
            .context("VCDIFF: inst section length overflow")?;
        let addr_len = usize::try_from(read_vcd_u64(patch, &mut pos)?)
            .context("VCDIFF: addr section length overflow")?;

        let expected_adler = if has_adler {
            let adler_end = pos
                .checked_add(4)
                .context("VCDIFF: Adler-32 offset overflow")?;
            ensure!(adler_end <= delta_end, "VCDIFF: truncated Adler-32");
            let v = u32::from_be_bytes(patch[pos..adler_end].try_into()?);
            pos = adler_end;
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

        let mut win_out = Vec::with_capacity(target_win_len.min(MAX_PREALLOC_BYTES));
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
                    usize::try_from(read_vcd_u64(inst_sec, &mut inst_pos)?)
                        .context("VCDIFF: instruction size overflow")?
                } else {
                    coded_sz as usize
                };
                ensure!(
                    win_out.len().checked_add(size) <= Some(target_win_len),
                    "VCDIFF: instruction output exceeds declared target window size"
                );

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
                        let new_len = win_out
                            .len()
                            .checked_add(size)
                            .context("VCDIFF: RUN length overflow")?;
                        win_out.resize(new_len, b);
                    }
                    VcdInstKind::Copy(mode) => {
                        let here = u64::try_from(
                            seg_len
                                .checked_add(win_out.len())
                                .context("VCDIFF: COPY here offset overflow")?,
                        )
                        .context("VCDIFF: COPY here u64 overflow")?;
                        let addr = usize::try_from(cache.decode(mode, here, addr_sec, &mut addr_pos)?)
                            .context("VCDIFF: COPY address exceeds usize")?;
                        for step in 0..size {
                            let idx = addr
                                .checked_add(step)
                                .context("VCDIFF: COPY index overflow")?;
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
        let meta = fs::metadata(path)
            .with_context(|| format!("Failed to stat patch pack {}", path.display()))?;
        ensure!(
            meta.len() <= MAX_PPACK_TOTAL_BYTES,
            "Patch pack {} exceeds 128 MiB size limit ({} B)",
            path.display(),
            meta.len()
        );
        let file = File::open(path)
            .with_context(|| format!("Failed to open patch pack {}", path.display()))?;
        let mut bytes = Vec::with_capacity((meta.len() as usize).min(MAX_PREALLOC_BYTES));
        file.take(MAX_PPACK_TOTAL_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)
            .with_context(|| format!("Failed to read patch pack {}", path.display()))?;
        ensure!(
            bytes.len() as u64 <= MAX_PPACK_TOTAL_BYTES,
            "Patch pack {} exceeds 128 MiB size limit",
            path.display()
        );
        Self::from_bytes(bytes)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        ensure!(
            bytes.len() as u64 <= MAX_PPACK_TOTAL_BYTES,
            "Patch pack archive exceeds 128 MiB size limit"
        );
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .context("Patch pack is not a valid .ppack ZIP archive")?;
        let mut entries = HashMap::new();
        let mut total_uncompressed: u64 = 0;

        for idx in 0..archive.len() {
            let mut entry = archive.by_index(idx)?;
            let is_unix_symlink = entry
                .unix_mode()
                .is_some_and(|mode| (mode & 0o170000) == 0o120000);
            ensure!(
                !entry.is_symlink() && !is_unix_symlink,
                "Patch pack contains disallowed symlink entry: {}",
                entry.name()
            );
            if entry.is_dir() {
                continue;
            }
            let Some(key) = sanitize_zip_rel_path(entry.name())? else {
                continue;
            };

            let remaining_budget = MAX_PPACK_TOTAL_BYTES.saturating_sub(total_uncompressed);
            let entry_cap = remaining_budget.min(MAX_PPACK_ENTRY_BYTES);
            let prealloc = usize::try_from(entry.size())
                .unwrap_or(MAX_PREALLOC_BYTES)
                .min(MAX_PREALLOC_BYTES)
                .min(entry_cap as usize);
            let mut data = Vec::with_capacity(prealloc);
            (&mut entry)
                .take(entry_cap.saturating_add(1))
                .read_to_end(&mut data)?;
            ensure!(
                data.len() as u64 <= entry_cap,
                "Patch pack entry '{}' exceeds 128 MiB decompressed size cap",
                key
            );
            total_uncompressed = total_uncompressed.saturating_add(data.len() as u64);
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

fn validate_patch_file_name(raw: &str) -> Result<&str> {
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "Patch pack file_name cannot be empty");
    ensure!(
        !trimmed.starts_with('/')
            && !trimmed.ends_with('/')
            && !trimmed.contains('\\')
            && !trimmed.contains('\0')
            && !trimmed.contains('?')
            && !trimmed.contains('#')
            && !trimmed.contains(':')
            && !trimmed.chars().any(char::is_control),
        "Invalid patch pack file_name: {:?}",
        raw
    );
    for seg in trimmed.split('/') {
        ensure!(
            !seg.is_empty() && seg != "." && seg != "..",
            "Unsafe path segment in patch pack file_name: {:?}",
            raw
        );
    }
    let basename = trimmed.rsplit('/').next().unwrap_or(trimmed);
    let lower = basename.to_ascii_lowercase();
    let ext_len = if lower.ends_with(".ppack") {
        ".ppack".len()
    } else if lower.ends_with(".zip") {
        ".zip".len()
    } else if lower.ends_with(".wuhb") {
        ".wuhb".len()
    } else {
        bail!(
            "Unsupported patch pack extension in {:?} (expected .ppack, .zip, or .wuhb)",
            raw
        );
    };
    ensure!(
        basename.len() > ext_len,
        "Patch pack filename is missing stem before extension: {:?}",
        raw
    );
    Ok(trimmed)
}

fn validate_expected_sha256(expected: Option<&str>) -> Result<Option<&str>> {
    match expected {
        None => Ok(None),
        Some(raw) => {
            let trimmed = raw.trim();
            ensure!(
                trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()),
                "Malformed expected_sha256 (must be 64 hexadecimal characters)"
            );
            Ok(Some(trimmed))
        }
    }
}

fn byoa_pack_cache_dir() -> Result<PathBuf> {
    let dir = byoa_state_dir()?.join("packs");
    fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create patch pack cache dir {}", dir.display()))?;
    Ok(dir)
}

fn safe_cache_filename(name: &str) -> Result<String> {
    let clean_rel = validate_patch_file_name(name)?;
    let hash_hex = sha256_hex(clean_rel.as_bytes());
    let hash_tag = &hash_hex[..12];

    let base = clean_rel.rsplit('/').next().unwrap_or(clean_rel);
    let sanitized: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches(['.', ' ']);
    ensure!(
        !trimmed.is_empty() && trimmed != "." && trimmed != "..",
        "Patch pack filename cannot be normalized safely: {:?}",
        name
    );

    // Prefix with a 12-hex-char hash of the exact relative path so distinct paths
    // (e.g. `byoa/foo.ppack` vs `byoa_foo.ppack`) never collide and Windows device
    // names (`CON`, `NUL`, etc.) can never occur.
    let max_tail = 100usize;
    let tail = if trimmed.len() > max_tail {
        &trimmed[trimmed.len() - max_tail..]
    } else {
        trimmed
    };
    Ok(format!("{hash_tag}-{tail}"))
}

fn unique_ppack_temp_path(dest_path: &Path) -> PathBuf {
    let parent = dest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let pid = std::process::id();
    let seq = PATCH_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut fname = OsString::from(".parhelio-ppack-");
    fname.push(pid.to_string());
    fname.push("-");
    fname.push(seq.to_string());
    fname.push(".tmp");
    parent.join(fname)
}

fn offline_pack_candidates(clean_file_name: &str) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            roots.push(exe_dir.join("byoa-packs"));
            #[cfg(target_os = "macos")]
            if exe_dir
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("MacOS"))
            {
                if let Some(contents_dir) = exe_dir.parent() {
                    roots.push(contents_dir.join("Resources").join("byoa-packs"));
                }
            }
        }
    }

    let basename = clean_file_name.rsplit('/').next().unwrap_or(clean_file_name);
    let mut out = Vec::new();
    for root in roots {
        out.push(root.join(basename));
        if clean_file_name != basename {
            let mut rel_path = root.clone();
            for seg in clean_file_name.split('/') {
                rel_path.push(seg);
            }
            out.push(rel_path);
        }
    }
    out
}

fn verify_pack_integrity(
    path: &Path,
    expected_sha256: Option<&str>,
    expected_size: Option<u64>,
) -> Result<bool> {
    let validated_sha = validate_expected_sha256(expected_sha256)?;
    if let Some(exp_sz) = expected_size {
        let actual_sz = fs::metadata(path)
            .with_context(|| format!("Failed to stat {}", path.display()))?
            .len();
        if actual_sz != exp_sz {
            return Ok(false);
        }
    }
    let Some(exp) = validated_sha else {
        return Ok(true);
    };
    let actual = sha256_file(path)?;
    Ok(actual.eq_ignore_ascii_case(exp))
}

fn verify_pack_archive_structure(path: &Path, clean_file_name: &str) -> Result<()> {
    let lower = clean_file_name.to_ascii_lowercase();
    if lower.ends_with(".ppack") {
        let mut file = File::open(path)
            .with_context(|| format!("Failed to open .ppack {}", path.display()))?;
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)
            .with_context(|| format!("Failed to read .ppack header from {}", path.display()))?;
        ensure!(
            magic == [0x50, 0x4B, 0x03, 0x04],
            "{} does not start with ZIP/.ppack magic (PK\\x03\\x04)",
            path.display()
        );
        file.seek(SeekFrom::Start(0))?;
        let mut archive = ZipArchive::new(file)
            .with_context(|| format!("{} is not a valid ZIP/.ppack archive", path.display()))?;
        let mut manifest_entry = archive
            .by_name("manifest.json")
            .with_context(|| format!("{} is missing manifest.json", path.display()))?;
        let is_unix_symlink = manifest_entry
            .unix_mode()
            .is_some_and(|mode| (mode & 0o170000) == 0o120000);
        ensure!(
            !manifest_entry.is_symlink() && !is_unix_symlink && !manifest_entry.is_dir(),
            "Invalid manifest.json entry in {}",
            path.display()
        );
        let prealloc = usize::try_from(manifest_entry.size())
            .unwrap_or(64 * 1024)
            .min(MAX_PPACK_MANIFEST_BYTES as usize);
        let mut buf = Vec::with_capacity(prealloc);
        (&mut manifest_entry)
            .take(MAX_PPACK_MANIFEST_BYTES.saturating_add(1))
            .read_to_end(&mut buf)?;
        ensure!(
            buf.len() as u64 <= MAX_PPACK_MANIFEST_BYTES,
            "manifest.json in {} exceeds 4 MiB limit",
            path.display()
        );
        let _: PatchPackManifest = serde_json::from_slice(&buf)
            .with_context(|| format!("Invalid manifest.json in {}", path.display()))?;
    } else if lower.ends_with(".zip") {
        let mut file = File::open(path)
            .with_context(|| format!("Failed to open .zip {}", path.display()))?;
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)
            .with_context(|| format!("Failed to read .zip header from {}", path.display()))?;
        ensure!(
            magic == [0x50, 0x4B, 0x03, 0x04],
            "{} does not start with ZIP magic (PK\\x03\\x04)",
            path.display()
        );
        file.seek(SeekFrom::Start(0))?;
        let archive = ZipArchive::new(file)
            .with_context(|| format!("{} is not a valid ZIP archive", path.display()))?;
        ensure!(
            !archive.is_empty(),
            "ZIP archive {} contains no entries",
            path.display()
        );
    } else if lower.ends_with(".wuhb") {
        let mut file = File::open(path)
            .with_context(|| format!("Failed to open .wuhb {}", path.display()))?;
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)
            .with_context(|| format!("Failed to read .wuhb header from {}", path.display()))?;
        ensure!(
            &magic == b"WUHB",
            "{} does not start with WUHB magic",
            path.display()
        );
    } else {
        bail!(
            "Unsupported archive extension for patch pack '{}'",
            clean_file_name
        );
    }
    Ok(())
}

fn verify_pack_usable(
    path: &Path,
    clean_file_name: &str,
    expected_sha256: Option<&str>,
    expected_size: Option<u64>,
) -> Result<bool> {
    if !verify_pack_integrity(path, expected_sha256, expected_size)? {
        return Ok(false);
    }
    verify_pack_archive_structure(path, clean_file_name)?;
    Ok(true)
}

pub(crate) fn pack_cache_volume_root() -> PathBuf {
    byoa_state_dir().unwrap_or_else(|_| {
        dirs::cache_dir().unwrap_or_else(std::env::temp_dir)
    })
}

/// Fast O(1) preflight check: returns `true` when the patch pack will NOT need to be
/// downloaded into `byoa_pack_cache_dir()` (local override, bundled offline pack, or
/// appropriately sized file already present in the local cache).
pub(crate) fn is_patch_pack_already_local(
    spec: &PatchPackRef,
    local_override: Option<&Path>,
) -> bool {
    if let Some(local) = local_override {
        if local.is_file() {
            return true;
        }
    }
    let Ok(clean_file_name) = validate_patch_file_name(&spec.file_name) else {
        return false;
    };
    let size_matches = |path: &Path| -> bool {
        let Ok(meta) = fs::metadata(path) else {
            return false;
        };
        if !meta.is_file() {
            return false;
        }
        match spec.expected_size {
            Some(expected) => meta.len() == expected,
            None => meta.len() > 0,
        }
    };
    for cand in offline_pack_candidates(clean_file_name) {
        if size_matches(&cand) {
            return true;
        }
    }
    let Ok(cache_dir) = byoa_pack_cache_dir() else {
        return false;
    };
    let Ok(cache_name) = safe_cache_filename(clean_file_name) else {
        return false;
    };
    size_matches(&cache_dir.join(cache_name))
}

/// Resolves a `.ppack` from:
/// 1. `local_override` (if provided — verifies SHA-256, size & archive structure),
/// 2. Bundled offline sibling packs (`<exe_dir>/byoa-packs/` & macOS `Contents/Resources/byoa-packs/`),
/// 3. Local verified cache (`<cache_dir>/parhelio-byoa/packs/...`) with automatic corrupt-cache repair & PID lock,
/// 4. Parhelio dual mirrors (Cloud.ru + Cloudflare R2) with fastest-mirror ordering & strict SHA-256 verification.
pub fn resolve_or_fetch_patch_pack(
    spec: &PatchPackRef,
    local_override: Option<&Path>,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<PathBuf> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Patch pack download cancelled (cancelled)");
    }
    let clean_file_name = validate_patch_file_name(&spec.file_name)?;
    let expected_sha = validate_expected_sha256(spec.expected_sha256.as_deref())?
        .ok_or_else(|| {
            anyhow!(
                "Patch pack '{}' must specify a pinned 64-character expected_sha256",
                clean_file_name
            )
        })?;

    if let Some(local) = local_override {
        ensure!(
            local.is_file(),
            "Local patch pack not found: {}",
            local.display()
        );
        ensure!(
            verify_pack_usable(local, clean_file_name, Some(expected_sha), spec.expected_size)?,
            "Local patch pack SHA-256/size verification failed for {}",
            local.display()
        );
        return Ok(local.to_path_buf());
    }

    // Check offline bundled packs alongside the executable / macOS app Resources.
    for cand in offline_pack_candidates(clean_file_name) {
        if cancel.load(Ordering::Relaxed) {
            bail!("Patch pack download cancelled (cancelled)");
        }
        if cand.is_file()
            && verify_pack_usable(
                &cand,
                clean_file_name,
                Some(expected_sha),
                spec.expected_size,
            )
            .unwrap_or(false)
        {
            if let Ok(meta) = fs::metadata(&cand) {
                on_progress(meta.len(), meta.len(), clean_file_name);
            }
            return Ok(cand);
        }
    }

    let cache_dir = byoa_pack_cache_dir()?;
    let cache_name = safe_cache_filename(clean_file_name)?;
    let cached_path = cache_dir.join(&cache_name);
    let lock_path = cache_dir.join(format!(".{cache_name}.lock"));

    let _cache_lock = PidLockGuard::acquire_waiting(&lock_path, cancel, "Patch pack cache")?;

    if cached_path.exists() {
        match verify_pack_usable(
            &cached_path,
            clean_file_name,
            Some(expected_sha),
            spec.expected_size,
        ) {
            Ok(true) => {
                if let Ok(meta) = fs::metadata(&cached_path) {
                    on_progress(meta.len(), meta.len(), clean_file_name);
                }
                return Ok(cached_path);
            }
            Ok(false) | Err(_) => {
                // Corrupt or stale cached pack: auto-repair by deleting with retries and re-downloading.
                let _ = remove_existing_entry(&cached_path, Some(cancel));
            }
        }
    }

    let run_fetch = || -> Result<PathBuf> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("Failed to initialize tokio runtime for .ppack download")?;
        rt.block_on(fetch_patch_pack_async(
            spec,
            clean_file_name,
            expected_sha,
            &cached_path,
            cancel,
            on_progress,
        ))
    };

    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            scope
                .spawn(run_fetch)
                .join()
                .map_err(|_| anyhow!("Patch pack download thread panicked"))?
        })
    } else {
        run_fetch()
    }
}

async fn wait_cancelled(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn sleep_cancellable(duration: Duration, cancel: &AtomicBool) -> Result<()> {
    tokio::select! {
        biased;
        _ = wait_cancelled(cancel) => bail!("Patch pack download cancelled (cancelled)"),
        _ = tokio::time::sleep(duration) => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContentRange {
    start: u64,
    end: u64,
    total: Option<u64>,
}

fn parse_content_range(header_val: &str) -> Option<ContentRange> {
    // Format: "bytes <start>-<end>/<total|*>"
    let trimmed = header_val.trim();
    let (unit, rest) = trimmed.split_once(char::is_whitespace)?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (range_part, total_part) = rest.trim_start().split_once('/')?;
    let (start_str, end_str) = range_part.trim().split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let end = end_str.trim().parse::<u64>().ok()?;
    if end < start {
        return None;
    }
    let total_str = total_part.trim();
    let total = if total_str == "*" {
        None
    } else {
        let t = total_str.parse::<u64>().ok()?;
        if end >= t {
            return None;
        }
        Some(t)
    };
    Some(ContentRange { start, end, total })
}

fn validate_range_response(
    status: reqwest::StatusCode,
    content_range: Option<&str>,
    expected_start: u64,
) -> Result<Option<ContentRange>, String> {
    if status == reqwest::StatusCode::PARTIAL_CONTENT {
        let Some(raw) = content_range else {
            return Err(format!(
                "Missing Content-Range header on HTTP 206 (expected start {expected_start})"
            ));
        };
        let Some(parsed) = parse_content_range(raw) else {
            return Err(format!("Invalid Content-Range header: {raw}"));
        };
        if parsed.start != expected_start {
            return Err(format!(
                "Content-Range start mismatch: got {}, expected {expected_start} ({raw})",
                parsed.start
            ));
        }
        Ok(Some(parsed))
    } else if status == reqwest::StatusCode::OK {
        if expected_start == 0 {
            Ok(None)
        } else {
            Err(format!(
                "Unexpected HTTP 200 OK for Range starting at {expected_start}"
            ))
        }
    } else {
        Err(format!("HTTP {status}"))
    }
}

fn clamp_in_flight_bytes(downloaded: u64, total_bytes: u64) -> u64 {
    if total_bytes == 0 {
        return downloaded;
    }
    let max_in_flight = ((total_bytes as u128 * 99) / 100) as u64;
    downloaded.min(max_in_flight)
}

#[cfg(test)]
fn compute_download_percent(downloaded: u64, total_bytes: u64) -> f64 {
    if total_bytes == 0 {
        return 0.0;
    }
    ((downloaded as f64 / total_bytes as f64) * 100.0).min(99.0)
}

fn record_mirror_success(consecutive_failures: &[AtomicUsize], mirror_idx: usize) {
    if let Some(counter) = consecutive_failures.get(mirror_idx) {
        counter.store(0, Ordering::Relaxed);
    }
}

fn record_mirror_failure(
    active_mirror_idx: &AtomicUsize,
    consecutive_failures: &[AtomicUsize],
    mirror_idx: usize,
    local_failures_on_this_mirror: usize,
    mirror_count: usize,
    force_rotate: bool,
) -> bool {
    if mirror_count <= 1 {
        if let Some(counter) = consecutive_failures.get(mirror_idx) {
            counter.fetch_add(1, Ordering::Relaxed);
        }
        return false;
    }

    let global_consecutive = consecutive_failures
        .get(mirror_idx)
        .map(|counter| counter.fetch_add(1, Ordering::Relaxed) + 1)
        .unwrap_or(0);

    if force_rotate
        || global_consecutive >= FAILOVER_AFTER_CONSECUTIVE_FAILURES
        || local_failures_on_this_mirror >= LOCAL_FAILURES_BEFORE_SWITCH
    {
        let next_idx = (mirror_idx + 1) % mirror_count;
        if active_mirror_idx
            .compare_exchange(mirror_idx, next_idx, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
        {
            for counter in consecutive_failures {
                counter.store(0, Ordering::Relaxed);
            }
            return true;
        }
    }

    false
}

fn select_next_healthy_mirror(
    active_mirror_idx: &AtomicUsize,
    permanently_failed: &[bool],
) -> Option<usize> {
    let count = permanently_failed.len();
    if count == 0 {
        return None;
    }
    let start = active_mirror_idx.load(Ordering::Relaxed) % count;
    for offset in 0..count {
        let idx = (start + offset) % count;
        if !permanently_failed[idx] {
            if offset > 0 {
                active_mirror_idx.store(idx, Ordering::SeqCst);
            }
            return Some(idx);
        }
    }
    None
}

async fn fetch_patch_pack_async(
    spec: &PatchPackRef,
    clean_file_name: &str,
    expected_sha: &str,
    dest_path: &Path,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, u64, &str) + Send + Sync),
) -> Result<PathBuf> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Patch pack download cancelled (cancelled)");
    }

    let client = reqwest::Client::builder()
        .https_only(true)
        .no_gzip()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(12))
        .tcp_keepalive(Duration::from_secs(30))
        .user_agent(LAUNCHER_USER_AGENT)
        .build()?;

    let mirrors = resolve_mirror_order_cancellable(cancel).await;
    if cancel.load(Ordering::Relaxed) {
        bail!("Patch pack download cancelled (cancelled)");
    }
    ensure!(
        !mirrors.is_empty(),
        "No Parhelio mirrors configured for patch pack '{}'",
        clean_file_name
    );

    let mirror_count = mirrors.len();
    let active_mirror_idx = AtomicUsize::new(0);
    let consecutive_failures: Vec<AtomicUsize> =
        (0..mirror_count).map(|_| AtomicUsize::new(0)).collect();
    let mut permanently_failed = vec![false; mirror_count];
    let mut last_mirror_idx: Option<usize> = None;
    let mut local_failures_on_mirror: usize = 0;

    let tmp_path = unique_ppack_temp_path(dest_path);
    let mut tmp_guard = ResilientTempFile::new(tmp_path.clone());
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut known_total: Option<u64> = spec.expected_size;
    let mut mirrors_used_for_file: HashSet<usize> = HashSet::new();
    let mut range_rejected_mirrors: HashSet<usize> = HashSet::new();

    let max_failures = MAX_DOWNLOAD_FAILURES.max(mirror_count.saturating_mul(4));
    let mut failed_attempts: usize = 0;
    let mut total_requests: usize = 0;
    let mut last_err: Option<anyhow::Error> = None;

    while failed_attempts < max_failures && total_requests < MAX_TOTAL_DOWNLOAD_REQUESTS {
        if cancel.load(Ordering::Relaxed) {
            bail!("Patch pack download cancelled (cancelled)");
        }

        let Some(mirror_idx) =
            select_next_healthy_mirror(&active_mirror_idx, &permanently_failed)
        else {
            break;
        };

        if last_mirror_idx != Some(mirror_idx) {
            local_failures_on_mirror = 0;
            last_mirror_idx = Some(mirror_idx);
        }

        total_requests += 1;
        let mirror = &mirrors[mirror_idx];
        let url = build_release_url(&mirror.base_url, clean_file_name);

        let mut req = client
            .get(&url)
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .query(&[("sha", expected_sha)]);
        if downloaded > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={downloaded}-"));
        }

        let send_res = tokio::select! {
            biased;
            _ = wait_cancelled(cancel) => bail!("Patch pack download cancelled (cancelled)"),
            res = req.send() => res,
        };

        let resp = match send_res {
            Ok(r) => r,
            Err(e) => {
                failed_attempts += 1;
                local_failures_on_mirror += 1;
                last_err = Some(anyhow!("Mirror {} failed: {e}", mirror.id));
                let rotated = record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror,
                    mirror_count,
                    false,
                );
                if rotated {
                    local_failures_on_mirror = 0;
                    last_mirror_idx = None;
                }
                if failed_attempts < max_failures {
                    sleep_cancellable(Duration::from_millis(300), cancel).await?;
                }
                continue;
            }
        };

        let status = resp.status();
        let content_range_hdr = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        if matches!(
            status,
            reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::GONE
        ) {
            failed_attempts += 1;
            last_err = Some(anyhow!("Mirror {} returned HTTP {}", mirror.id, status));
            permanently_failed[mirror_idx] = true;
            demote_mirror(&mirror.id).await;
            record_mirror_failure(
                &active_mirror_idx,
                &consecutive_failures,
                mirror_idx,
                local_failures_on_mirror.saturating_add(1),
                mirror_count,
                true,
            );
            local_failures_on_mirror = 0;
            last_mirror_idx = None;
            continue;
        }

        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && downloaded > 0 {
            failed_attempts += 1;
            local_failures_on_mirror += 1;
            last_err = Some(anyhow!(
                "Mirror {} returned HTTP 416 Range Not Satisfiable at offset {downloaded}",
                mirror.id
            ));
            let _ = remove_existing_entry(&tmp_path, Some(cancel));
            downloaded = 0;
            known_total = spec.expected_size;
            hasher = Sha256::new();
            mirrors_used_for_file.clear();
            range_rejected_mirrors.clear();
            let rotated = record_mirror_failure(
                &active_mirror_idx,
                &consecutive_failures,
                mirror_idx,
                local_failures_on_mirror,
                mirror_count,
                false,
            );
            if rotated {
                local_failures_on_mirror = 0;
                last_mirror_idx = None;
            }
            if failed_attempts < max_failures {
                sleep_cancellable(Duration::from_millis(300), cancel).await?;
            }
            continue;
        }

        let parsed_range = match validate_range_response(
            status,
            content_range_hdr.as_deref(),
            downloaded,
        ) {
            Ok(cr) => cr,
            Err(validation_err) => {
                failed_attempts += 1;
                local_failures_on_mirror += 1;
                last_err = Some(anyhow!("Mirror {}: {validation_err}", mirror.id));
                let mut force_rotate = false;
                if status == reqwest::StatusCode::OK && downloaded > 0 {
                    range_rejected_mirrors.insert(mirror_idx);
                    force_rotate = mirror_count > 1;
                    let remaining_range_capable = (0..mirror_count)
                        .any(|i| !permanently_failed[i] && !range_rejected_mirrors.contains(&i));
                    if !remaining_range_capable {
                        let _ = remove_existing_entry(&tmp_path, Some(cancel));
                        downloaded = 0;
                        known_total = spec.expected_size;
                        hasher = Sha256::new();
                        mirrors_used_for_file.clear();
                        range_rejected_mirrors.clear();
                    }
                }
                let rotated = record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror,
                    mirror_count,
                    force_rotate,
                );
                if rotated {
                    local_failures_on_mirror = 0;
                    last_mirror_idx = None;
                }
                if failed_attempts < max_failures {
                    sleep_cancellable(Duration::from_millis(300), cancel).await?;
                }
                continue;
            }
        };

        let resp_content_len = resp.content_length();
        let (resp_total_file_size, expected_resp_end) = match parsed_range {
            Some(cr) => {
                let Some(range_end_excl) = cr.end.checked_add(1) else {
                    failed_attempts += 1;
                    local_failures_on_mirror += 1;
                    last_err = Some(anyhow!(
                        "Mirror {} returned overflowing Content-Range end {}",
                        mirror.id,
                        cr.end
                    ));
                    let rotated = record_mirror_failure(
                        &active_mirror_idx,
                        &consecutive_failures,
                        mirror_idx,
                        local_failures_on_mirror,
                        mirror_count,
                        false,
                    );
                    if rotated {
                        local_failures_on_mirror = 0;
                        last_mirror_idx = None;
                    }
                    continue;
                };
                let range_len = range_end_excl - cr.start;
                if let Some(cl) = resp_content_len {
                    if cl != range_len {
                        failed_attempts += 1;
                        local_failures_on_mirror += 1;
                        last_err = Some(anyhow!(
                            "Mirror {} Content-Length ({cl} B) disagrees with Content-Range ({}-{})",
                            mirror.id,
                            cr.start,
                            cr.end
                        ));
                        let rotated = record_mirror_failure(
                            &active_mirror_idx,
                            &consecutive_failures,
                            mirror_idx,
                            local_failures_on_mirror,
                            mirror_count,
                            false,
                        );
                        if rotated {
                            local_failures_on_mirror = 0;
                            last_mirror_idx = None;
                        }
                        if failed_attempts < max_failures {
                            sleep_cancellable(Duration::from_millis(300), cancel).await?;
                        }
                        continue;
                    }
                }
                (cr.total, Some(range_end_excl))
            }
            None => (resp_content_len, resp_content_len),
        };

        if let (Some(rt), Some(exp_sz)) = (resp_total_file_size, spec.expected_size) {
            if rt != exp_sz {
                failed_attempts += 1;
                last_err = Some(anyhow!(
                    "Size mismatch from mirror {} (reported {rt} B, expected {exp_sz} B)",
                    mirror.id
                ));
                permanently_failed[mirror_idx] = true;
                demote_mirror(&mirror.id).await;
                record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror.saturating_add(1),
                    mirror_count,
                    true,
                );
                local_failures_on_mirror = 0;
                last_mirror_idx = None;
                continue;
            }
        }
        if let (Some(rt), Some(kt)) = (resp_total_file_size, known_total) {
            if rt != kt {
                failed_attempts += 1;
                local_failures_on_mirror += 1;
                last_err = Some(anyhow!(
                    "Mirror {} reported size {rt} B differing from previous mirror {kt} B",
                    mirror.id
                ));
                let rotated = record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror,
                    mirror_count,
                    true,
                );
                if rotated {
                    local_failures_on_mirror = 0;
                    last_mirror_idx = None;
                }
                continue;
            }
        }
        if known_total.is_none() {
            known_total = resp_total_file_size;
        }

        // Open temp file strictly aligned to last durably flushed offset `downloaded`
        let mut out_file = if downloaded == 0 {
            hasher = Sha256::new();
            mirrors_used_for_file.clear();
            File::create(&tmp_path)
                .with_context(|| format!("Failed to create {}", tmp_path.display()))?
        } else {
            let mut f = OpenOptions::new()
                .write(true)
                .open(&tmp_path)
                .with_context(|| format!("Failed to reopen {} for resume", tmp_path.display()))?;
            f.set_len(downloaded).with_context(|| {
                format!(
                    "Failed to align {} to offset {downloaded}",
                    tmp_path.display()
                )
            })?;
            f.seek(SeekFrom::Start(downloaded)).with_context(|| {
                format!(
                    "Failed to seek {} to offset {downloaded}",
                    tmp_path.display()
                )
            })?;
            f
        };

        mirrors_used_for_file.insert(mirror_idx);

        let total_for_progress = known_total.or(expected_resp_end).unwrap_or(0);
        let mut write_buf: Vec<u8> = Vec::with_capacity(WRITE_BUFFER_THRESHOLD + 65_536);
        let mut flushed_this_attempt: u64 = 0;
        let mut stream = resp.bytes_stream();
        let mut stream_err: Option<anyhow::Error> = None;
        let mut size_overflow = false;
        let mut last_emit = Instant::now()
            .checked_sub(PROGRESS_THROTTLE)
            .unwrap_or_else(Instant::now);

        let flush_write_buf = |out_file: &mut File,
                               write_buf: &mut Vec<u8>,
                               hasher: &mut Sha256,
                               downloaded: &mut u64,
                               flushed_this_attempt: &mut u64|
         -> Result<u64> {
            if write_buf.is_empty() {
                return Ok(0);
            }
            out_file.write_all(write_buf)?;
            out_file.flush()?;
            let flush_len = write_buf.len() as u64;
            hasher.update(&*write_buf);
            write_buf.clear();
            *downloaded = downloaded.saturating_add(flush_len);
            *flushed_this_attempt = flushed_this_attempt.saturating_add(flush_len);
            Ok(flush_len)
        };

        loop {
            let next_item = tokio::select! {
                biased;
                _ = wait_cancelled(cancel) => {
                    drop(out_file);
                    bail!("Patch pack download cancelled (cancelled)");
                }
                item = stream.next() => item,
            };
            let Some(chunk_res) = next_item else {
                break;
            };
            match chunk_res {
                Ok(chunk) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    let buffered_total = downloaded
                        .saturating_add(write_buf.len() as u64)
                        .saturating_add(chunk.len() as u64);
                    if let Some(exp_sz) = spec.expected_size {
                        if buffered_total > exp_sz {
                            size_overflow = true;
                            stream_err = Some(anyhow!(
                                "Size mismatch from mirror {} (stream exceeded expected {exp_sz} B)",
                                mirror.id
                            ));
                            break;
                        }
                    }
                    if let Some(exp_end) = expected_resp_end {
                        if buffered_total > exp_end {
                            stream_err = Some(anyhow!(
                                "Mirror {} sent more bytes than declared ({buffered_total} > {exp_end} B)",
                                mirror.id
                            ));
                            break;
                        }
                    }

                    write_buf.extend_from_slice(&chunk);

                    let should_emit = last_emit.elapsed() >= PROGRESS_THROTTLE;
                    if write_buf.len() >= WRITE_BUFFER_THRESHOLD || should_emit {
                        flush_write_buf(
                            &mut out_file,
                            &mut write_buf,
                            &mut hasher,
                            &mut downloaded,
                            &mut flushed_this_attempt,
                        )?;
                        if flushed_this_attempt >= PROGRESS_RESET_THRESHOLD {
                            record_mirror_success(&consecutive_failures, mirror_idx);
                            local_failures_on_mirror = 0;
                        }
                        if should_emit {
                            last_emit = Instant::now();
                            let reported = clamp_in_flight_bytes(downloaded, total_for_progress);
                            on_progress(reported, total_for_progress, clean_file_name);
                        }
                    }
                }
                Err(e) => {
                    // Flush complete received bytes so resume starts strictly after flushed offset.
                    if !write_buf.is_empty() {
                        flush_write_buf(
                            &mut out_file,
                            &mut write_buf,
                            &mut hasher,
                            &mut downloaded,
                            &mut flushed_this_attempt,
                        )?;
                        if flushed_this_attempt >= PROGRESS_RESET_THRESHOLD {
                            record_mirror_success(&consecutive_failures, mirror_idx);
                            local_failures_on_mirror = 0;
                        }
                        let reported = clamp_in_flight_bytes(downloaded, total_for_progress);
                        on_progress(reported, total_for_progress, clean_file_name);
                    }
                    stream_err = Some(anyhow!("Stream error from {}: {e}", mirror.id));
                    break;
                }
            }
        }

        if let Some(err) = stream_err {
            drop(out_file);
            failed_attempts += 1;
            last_err = Some(err);
            if size_overflow {
                if mirrors_used_for_file.len() == 1 {
                    permanently_failed[mirror_idx] = true;
                    demote_mirror(&mirror.id).await;
                }
                let _ = remove_existing_entry(&tmp_path, Some(cancel));
                downloaded = 0;
                known_total = spec.expected_size;
                hasher = Sha256::new();
                mirrors_used_for_file.clear();
                record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror.saturating_add(1),
                    mirror_count,
                    true,
                );
                local_failures_on_mirror = 0;
                last_mirror_idx = None;
                continue;
            }
            local_failures_on_mirror += 1;
            let rotated = record_mirror_failure(
                &active_mirror_idx,
                &consecutive_failures,
                mirror_idx,
                local_failures_on_mirror,
                mirror_count,
                false,
            );
            if rotated {
                local_failures_on_mirror = 0;
                last_mirror_idx = None;
            }
            if failed_attempts < max_failures {
                sleep_cancellable(Duration::from_millis(300), cancel).await?;
            }
            continue;
        }

        // Flush remaining buffered bytes before checking completion
        flush_write_buf(
            &mut out_file,
            &mut write_buf,
            &mut hasher,
            &mut downloaded,
            &mut flushed_this_attempt,
        )?;
        let clamped_total = known_total.unwrap_or(downloaded).max(downloaded);
        on_progress(
            clamp_in_flight_bytes(downloaded, clamped_total),
            clamped_total,
            clean_file_name,
        );

        if let Some(exp_end) = expected_resp_end {
            if downloaded < exp_end {
                drop(out_file);
                if flushed_this_attempt >= PROGRESS_RESET_THRESHOLD {
                    record_mirror_success(&consecutive_failures, mirror_idx);
                    local_failures_on_mirror = 0;
                }
                failed_attempts += 1;
                local_failures_on_mirror += 1;
                last_err = Some(anyhow!(
                    "Truncated patch pack from mirror {} ({downloaded}/{exp_end} B)",
                    mirror.id
                ));
                let rotated = record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror,
                    mirror_count,
                    false,
                );
                if rotated {
                    local_failures_on_mirror = 0;
                    last_mirror_idx = None;
                }
                if failed_attempts < max_failures {
                    sleep_cancellable(Duration::from_millis(300), cancel).await?;
                }
                continue;
            }
        }

        if let Some(kt) = known_total {
            if downloaded < kt {
                drop(out_file);
                record_mirror_success(&consecutive_failures, mirror_idx);
                local_failures_on_mirror = 0;
                continue;
            }
        }

        out_file.sync_all()?;
        drop(out_file);

        if let Some(exp_sz) = spec.expected_size {
            if downloaded != exp_sz {
                failed_attempts += 1;
                last_err = Some(anyhow!(
                    "Size mismatch from mirror {} (expected {exp_sz} B, got {downloaded} B)",
                    mirror.id
                ));
                if mirrors_used_for_file.len() == 1 {
                    permanently_failed[mirror_idx] = true;
                    demote_mirror(&mirror.id).await;
                }
                let _ = remove_existing_entry(&tmp_path, Some(cancel));
                downloaded = 0;
                known_total = spec.expected_size;
                hasher = Sha256::new();
                mirrors_used_for_file.clear();
                record_mirror_failure(
                    &active_mirror_idx,
                    &consecutive_failures,
                    mirror_idx,
                    local_failures_on_mirror.saturating_add(1),
                    mirror_count,
                    true,
                );
                local_failures_on_mirror = 0;
                last_mirror_idx = None;
                continue;
            }
        }

        let actual_sha = hex::encode(std::mem::replace(&mut hasher, Sha256::new()).finalize());
        if !actual_sha.eq_ignore_ascii_case(expected_sha) {
            failed_attempts += 1;
            last_err = Some(anyhow!(
                "SHA-256 mismatch from mirror {} (expected {}, got {})",
                mirror.id,
                expected_sha,
                actual_sha
            ));
            if mirrors_used_for_file.len() == 1 {
                permanently_failed[mirror_idx] = true;
                demote_mirror(&mirror.id).await;
            }
            let _ = remove_existing_entry(&tmp_path, Some(cancel));
            downloaded = 0;
            known_total = spec.expected_size;
            mirrors_used_for_file.clear();
            record_mirror_failure(
                &active_mirror_idx,
                &consecutive_failures,
                mirror_idx,
                local_failures_on_mirror.saturating_add(1),
                mirror_count,
                true,
            );
            local_failures_on_mirror = 0;
            last_mirror_idx = None;
            continue;
        }

        if let Err(err) = verify_pack_archive_structure(&tmp_path, clean_file_name) {
            failed_attempts += 1;
            last_err = Some(anyhow!(
                "Downloaded patch pack from mirror {} failed archive validation: {err:#}",
                mirror.id
            ));
            if mirrors_used_for_file.len() == 1 {
                permanently_failed[mirror_idx] = true;
                demote_mirror(&mirror.id).await;
            }
            let _ = remove_existing_entry(&tmp_path, Some(cancel));
            downloaded = 0;
            known_total = spec.expected_size;
            mirrors_used_for_file.clear();
            record_mirror_failure(
                &active_mirror_idx,
                &consecutive_failures,
                mirror_idx,
                local_failures_on_mirror.saturating_add(1),
                mirror_count,
                true,
            );
            local_failures_on_mirror = 0;
            last_mirror_idx = None;
            continue;
        }

        record_mirror_success(&consecutive_failures, mirror_idx);
        atomic_replace_file(&tmp_path, dest_path, Some(cancel))?;
        tmp_guard.disarm();
        on_progress(downloaded, clamped_total, clean_file_name);
        return Ok(dest_path.to_path_buf());
    }

    Err(last_err.unwrap_or_else(|| {
        anyhow!(
            "Failed to download patch pack '{}' from all Parhelio mirrors",
            clean_file_name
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

    #[test]
    fn vcdiff_rejects_u64_overflow_and_window_overrun() {
        // 10-byte varint with value > u64::MAX (first byte 0x82 -> bit 64 set)
        let overflow_varint = [0x82, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00];
        let mut pos = 0;
        assert!(read_vcd_u64(&overflow_varint, &mut pos).is_err());

        // Maximum valid u64 (0xFFFF_FFFF_FFFF_FFFF) encodes as 0x81 followed by 8*0xFF + 0x7F
        let max_u64 = [0x81, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F];
        let mut pos2 = 0;
        assert_eq!(read_vcd_u64(&max_u64, &mut pos2).unwrap(), u64::MAX);

        // Window declaring target_win_len=2 but emitting RUN of 10 bytes must fail BEFORE resizing
        let data_sec = [b'X'];
        let inst_sec = [0u8, 10u8]; // RUN(0) + varint 10
        let mut delta = vec![2u8, 0u8, data_sec.len() as u8, inst_sec.len() as u8, 0u8];
        delta.extend_from_slice(&data_sec);
        delta.extend_from_slice(&inst_sec);
        let mut patch = vec![0xD6, 0xC3, 0xC4, 0x00, 0x00, 0x00, delta.len() as u8];
        patch.extend_from_slice(&delta);
        assert!(apply_vcdiff(b"", &patch).is_err());
    }

    #[test]
    fn spec_validation_and_collision_free_cache_filenames() -> Result<()> {
        for bad in [
            "",
            "../evil.ppack",
            "byoa/../evil.ppack",
            "byoa\\evil.ppack",
            "byoa/evil\0.ppack",
            "byoa/evil.ppack?x=1",
            "byoa/evil.ppack#frag",
            "/leading.ppack",
            "C:evil.ppack",
            "byoa/evil.exe",
            "byoa/evil.bin",
            ".ppack",
            "byoa/.zip",
            ".wuhb",
        ] {
            assert!(
                validate_patch_file_name(bad).is_err(),
                "should reject invalid file_name {bad:?}"
            );
        }

        for good in [
            "byoa/minecraft-dualscreen-v688.ppack",
            "SlimeRancher_WiiU_NoLog-WUP.zip",
            "BuckshotRoulette.wuhb",
            "byoa/BuckshotRoulette.WUHB",
        ] {
            assert!(
                validate_patch_file_name(good).is_ok(),
                "should accept valid file_name {good:?}"
            );
        }

        assert!(validate_expected_sha256(Some("")).is_err());
        assert!(validate_expected_sha256(Some("   ")).is_err());
        assert!(validate_expected_sha256(Some("deadbeef")).is_err());
        assert!(validate_expected_sha256(Some(&"z".repeat(64))).is_err());
        assert!(validate_expected_sha256(Some(&"a".repeat(64)))?.is_some());
        assert!(validate_expected_sha256(None)?.is_none());

        let c1 = safe_cache_filename("byoa/foo.ppack")?;
        let c2 = safe_cache_filename("byoa_foo.ppack")?;
        assert_ne!(c1, c2);
        assert!(!c1.starts_with('.'));
        Ok(())
    }

    #[test]
    fn ppack_rejects_zip_symlinks() -> Result<()> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let manifest = br#"{"schemaVersion":1,"gameId":"demo","portVersion":"1.0"}"#;
            zw.start_file(
                "manifest.json",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )?;
            zw.write_all(manifest)?;
            zw.add_symlink(
                "evil_link",
                "/etc/passwd",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )?;
            zw.finish()?;
        }
        let err = PatchPack::from_bytes(buf.into_inner())
            .err()
            .expect("symlink entry in .ppack must be rejected");
        assert!(err.to_string().to_ascii_lowercase().contains("symlink"));
        Ok(())
    }

    #[test]
    fn resolve_or_fetch_rejects_malformed_or_missing_sha_and_cancelled() {
        let cancel = AtomicBool::new(false);
        for name in ["byoa/demo.ppack", "demo-WUP.zip", "Demo.wuhb"] {
            let unpinned = PatchPackRef {
                file_name: name.into(),
                expected_sha256: None,
                expected_size: None,
            };
            assert!(
                resolve_or_fetch_patch_pack(&unpinned, None, &cancel, &|_, _, _| {}).is_err(),
                "unpinned {name} must be rejected without 64-hex SHA-256"
            );
        }

        let bad_sha_spec = PatchPackRef {
            file_name: "byoa/demo.ppack".into(),
            expected_sha256: Some(String::new()),
            expected_size: None,
        };
        assert!(resolve_or_fetch_patch_pack(&bad_sha_spec, None, &cancel, &|_, _, _| {}).is_err());

        let ok_spec = PatchPackRef {
            file_name: "byoa/demo.ppack".into(),
            expected_sha256: Some("a".repeat(64)),
            expected_size: None,
        };
        let pre_cancel = AtomicBool::new(true);
        let err = resolve_or_fetch_patch_pack(&ok_spec, None, &pre_cancel, &|_, _, _| {})
            .expect_err("cancelled fetch must fail immediately");
        assert!(err.to_string().to_ascii_lowercase().contains("cancel"));
    }

    #[test]
    fn parses_content_range_and_validates_range_responses() {
        assert_eq!(
            parse_content_range("bytes 0-15/100"),
            Some(ContentRange {
                start: 0,
                end: 15,
                total: Some(100),
            })
        );
        assert_eq!(
            parse_content_range("bytes 0-100/*"),
            Some(ContentRange {
                start: 0,
                end: 100,
                total: None,
            })
        );
        assert_eq!(parse_content_range("bytes 15-10/100"), None);
        assert_eq!(parse_content_range("bytes 0-100/100"), None);
        assert_eq!(parse_content_range("items 0-15/100"), None);
        assert_eq!(parse_content_range("invalid"), None);

        assert!(validate_range_response(
            reqwest::StatusCode::PARTIAL_CONTENT,
            Some("bytes 0-15/100"),
            0
        )
        .is_ok());
        assert!(validate_range_response(
            reqwest::StatusCode::PARTIAL_CONTENT,
            Some("bytes 16-31/100"),
            16
        )
        .is_ok());
        // Wrong Content-Range start must fail
        assert!(validate_range_response(
            reqwest::StatusCode::PARTIAL_CONTENT,
            Some("bytes 0-15/100"),
            16
        )
        .is_err());
        // Missing Content-Range on 206 must fail
        assert!(validate_range_response(reqwest::StatusCode::PARTIAL_CONTENT, None, 0).is_err());
        // HTTP 200 OK allowed only at offset 0, rejected at offset > 0
        assert!(validate_range_response(reqwest::StatusCode::OK, None, 0).is_ok());
        assert!(validate_range_response(reqwest::StatusCode::OK, None, 1024).is_err());
    }

    #[test]
    fn failover_rotates_bidirectionally_and_resets_counters() {
        let active = AtomicUsize::new(0);
        let failures = vec![AtomicUsize::new(0), AtomicUsize::new(0)];

        // Mirror 0 -> 1 after 3 consecutive failures
        assert!(!record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 0);
        assert!(!record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 0);
        assert!(record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 1);
        assert_eq!(failures[0].load(Ordering::Relaxed), 0);
        assert_eq!(failures[1].load(Ordering::Relaxed), 0);

        // Mirror 1 -> 0 after 2 local failures
        assert!(!record_mirror_failure(&active, &failures, 1, 1, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 1);
        assert!(record_mirror_failure(&active, &failures, 1, 2, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 0);
        assert_eq!(failures[0].load(Ordering::Relaxed), 0);
        assert_eq!(failures[1].load(Ordering::Relaxed), 0);

        // Two sporadic failures separated by success must NOT rotate
        assert!(!record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert!(!record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 0);
        record_mirror_success(&failures, 0);
        assert_eq!(failures[0].load(Ordering::Relaxed), 0);
        assert!(!record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert!(!record_mirror_failure(&active, &failures, 0, 1, 2, false));
        assert_eq!(active.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn download_progress_is_clamped_below_100_until_verified() {
        assert_eq!(compute_download_percent(0, 1000), 0.0);
        assert_eq!(compute_download_percent(500, 1000), 50.0);
        assert_eq!(compute_download_percent(990, 1000), 99.0);
        assert_eq!(compute_download_percent(999, 1000), 99.0);
        assert_eq!(compute_download_percent(1000, 1000), 99.0);
        assert_eq!(compute_download_percent(100, 0), 0.0);

        assert_eq!(clamp_in_flight_bytes(0, 1000), 0);
        assert_eq!(clamp_in_flight_bytes(500, 1000), 500);
        assert_eq!(clamp_in_flight_bytes(990, 1000), 990);
        assert_eq!(clamp_in_flight_bytes(999, 1000), 990);
        assert_eq!(clamp_in_flight_bytes(1000, 1000), 990);
        assert_eq!(clamp_in_flight_bytes(1, 1), 0);
        assert_eq!(clamp_in_flight_bytes(42, 0), 42);
    }

    #[test]
    fn verify_pack_archive_structure_supports_ppack_zip_and_wuhb() -> Result<()> {
        let tmp = tempfile::tempdir()?;

        // 1. Valid .ppack (ZIP with manifest.json)
        let ppack_path = tmp.path().join("ok.ppack");
        {
            let f = File::create(&ppack_path)?;
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file(
                "manifest.json",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )?;
            zw.write_all(br#"{"schemaVersion":1,"gameId":"demo","portVersion":"1.0"}"#)?;
            zw.finish()?;
        }
        verify_pack_archive_structure(&ppack_path, "byoa/ok.ppack")?;

        // 2. Valid .zip (PK\x03\x04 + non-empty)
        let zip_path = tmp.path().join("ok.zip");
        {
            let f = File::create(&zip_path)?;
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file(
                "title.tmd",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )?;
            zw.write_all(b"dummy")?;
            zw.finish()?;
        }
        verify_pack_archive_structure(&zip_path, "SlimeRancher_WiiU_NoLog-WUP.zip")?;
        // A plain .zip without manifest.json must be rejected as .ppack
        assert!(verify_pack_archive_structure(&zip_path, "byoa/bad.ppack").is_err());

        // 3. Valid .wuhb (WUHB magic) vs invalid .wuhb
        let wuhb_path = tmp.path().join("ok.wuhb");
        let mut wuhb_bytes = vec![0u8; 0x50];
        wuhb_bytes[..4].copy_from_slice(b"WUHB");
        fs::write(&wuhb_path, &wuhb_bytes)?;
        verify_pack_archive_structure(&wuhb_path, "BuckshotRoulette.wuhb")?;

        let bad_wuhb = tmp.path().join("bad.wuhb");
        fs::write(&bad_wuhb, b"NOT_A_WUHB_FILE")?;
        assert!(verify_pack_archive_structure(&bad_wuhb, "BuckshotRoulette.wuhb").is_err());
        assert!(verify_pack_archive_structure(&bad_wuhb, "bad.zip").is_err());

        Ok(())
    }
}
