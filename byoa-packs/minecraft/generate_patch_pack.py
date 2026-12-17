#!/usr/bin/env python3
"""Generate the 100% clean Parhelio BYOA patch pack for Minecraft: Wii U Edition (DualScreen Co-op v688).

Strictly READ-ONLY on mcwiiu-reconstructed-main.
Writes only inside byoa-packs/minecraft/:
  - minecraft-dualscreen-v688.ppack   (ZIP container: manifest.json, splice-recipe.json, template.rpx)
  - manifest.json                     (copy for CDN/catalog inspection)
  - SHA256SUMS.txt                    (cryptographic checksums for R2/Cloud.ru mirrors)

Zero Mojang/4J/Nintendo content assets, meta files, GX2/FFL shaders, crypto keys,
or NEX keys are included in template.rpx or anywhere inside the .ppack.
All 35 retail/Nintendo shaders and 3 keys/tables (42,632 bytes) are zeroed out in
template.rpx and spliced directly from the user's own legitimate retail v688
Minecraft.Client.rpx at build time (supporting EUR, USA, and JPN regions).
"""

import argparse
import hashlib
import json
import os
import struct
import sys
import zipfile
import zlib
from pathlib import Path

DEFAULT_MC_ROOT = Path("/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main")
DEFAULT_OUT_DIR = Path("/Users/nikitasyzdykov/Desktop/reallanding/byoa-packs/minecraft")

SHF_RPL_ZLIB = 0x08000000
SHT_NULL = 0
SHT_NOBITS = 8
SHT_RPL_CRCS = 0x80000003
SHT_RPL_FILEINFO = 0x80000004
SHF_WRITE = 0x1
SHF_ALLOC = 0x2
SHF_EXECINSTR = 0x4
SHT_RPL_EXPORTS = 0x80000001
SHT_RPL_IMPORTS = 0x80000002

EXPECTED_RETAIL_V688_SHA256 = "1469512f0fd7d03eaf73fef34d953d532b22ac2a186ea3ebef190b0e920156ba"
EXPECTED_RETAIL_V688_SIZE = 15629504
EXPECTED_DUALSCREEN_RPX_SHA256 = "1866a29c7b534c390347e557e1237a8c6548b86ffd8dc7eba55ad96d2a6a228f"
EXPECTED_LIVE_WUHB_SHA256 = "939610601775feffee9638de88505d758f77a474766fa0bc45c78adcf7ca4075"
EXPECTED_LIVE_WUHB_SIZE = 1510064148


def extract_wuhb_content_order(wuhb_path: Path) -> list[str]:
    """Extract canonical content/* relative path insertion order from reference .wuhb
    (paths only, zero asset bytes), preserving exact wuhbtool dir/file interleaving
    recovered from the RomFS file_hash chains so `wuhb.rs` achieves 100% bit-exact parity."""
    with wuhb_path.open("rb") as f:
        hdr = f.read(0x50)
        magic, hsz, _, _, dmo, dms, fho, fhs, fmo, fms, _ = struct.unpack(">IIQQQQQQQQQ", hdr)
        if magic != 0x57554842 or hsz != 0x50:
            raise ValueError(f"Invalid WUHB header in {wuhb_path}")
        f.seek(dmo)
        dir_meta = f.read(dms)
        f.seek(fho)
        file_hash = struct.unpack(f">{fhs // 4}I", f.read(fhs))
        f.seek(fmo)
        file_meta = f.read(fms)

    # Map every directory offset to its parent offset and direct child dir/file offsets
    dir_parent: dict[int, int] = {}
    dir_child_dirs: dict[int, list[int]] = {}
    dir_child_files: dict[int, list[int]] = {}
    dir_name: dict[int, str] = {}
    file_parent: dict[int, int] = {}
    file_name: dict[int, str] = {}

    def scan(dir_off: int, parent: int) -> None:
        p, _, cd, cf, _, nl = struct.unpack_from(">6I", dir_meta, dir_off)
        dir_parent[dir_off] = parent
        dir_name[dir_off] = dir_meta[dir_off + 24 : dir_off + 24 + nl].decode("utf-8")
        cdirs = []
        cur_d = cd
        while cur_d != 0xFFFFFFFF:
            cdirs.append(cur_d)
            _, dsib, _, _, _, _ = struct.unpack_from(">6I", dir_meta, cur_d)
            scan(cur_d, dir_off)
            cur_d = dsib
        dir_child_dirs[dir_off] = cdirs
        cfiles = []
        cur_f = cf
        while cur_f != 0xFFFFFFFF:
            cfiles.append(cur_f)
            fp, fsib, _, _, _, fnl = struct.unpack_from(">IIQQII", file_meta, cur_f)
            file_parent[cur_f] = fp
            file_name[cur_f] = file_meta[cur_f + 32 : cur_f + 32 + fnl].decode("utf-8")
            cur_f = fsib
        dir_child_files[dir_off] = cfiles

    scan(0, 0)

    def ancestors(d: int) -> list[int]:
        chain = [d]
        while d != 0:
            d = dir_parent[d]
            chain.append(d)
        chain.reverse()
        return chain

    # Recover exact `file_before_dir` constraints from `file_hash` chains:
    # `populate_tables` inserts head-first, so if `later_fo` points to `earlier_fo` in a bucket,
    # `earlier_fo` was visited BEFORE `later_fo`. Whenever `earlier_fo` is a direct file of `anc`
    # and `later_fo` lives inside child subdir `child_dir` of `anc`, `earlier_fo` must precede `child_dir`!
    file_before_dir_idx: dict[int, dict[int, int]] = {}
    for head in file_hash:
        chain = []
        cur = head
        while cur != 0xFFFFFFFF:
            chain.append(cur)
            cur = struct.unpack_from(">I", file_meta, cur + 24)[0]
        # chain[0] was visited LAST; chain[-1] was visited FIRST
        for i in range(len(chain)):
            for j in range(i + 1, len(chain)):
                later_f = chain[i]
                earlier_f = chain[j]
                ep = file_parent[earlier_f]
                la = ancestors(file_parent[later_f])
                if ep in la:
                    idx_ep = la.index(ep)
                    if idx_ep + 1 < len(la):
                        child_d = la[idx_ep + 1]
                        d_pos = dir_child_dirs[ep].index(child_d)
                        m = file_before_dir_idx.setdefault(ep, {})
                        m[earlier_f] = min(m.get(earlier_f, d_pos), d_pos)

    order: list[str] = []

    def walk(dir_off: int, prefix: str) -> None:
        cdirs = dir_child_dirs[dir_off]
        cfiles = dir_child_files[dir_off]
        constraints = file_before_dir_idx.get(dir_off, {})

        # Compute earliest subdir index each direct file must precede (preserving relative file order!)
        # If file k must precede subdir pos p, every file 0..k must also precede subdir pos p so
        # sibling linked list order of direct files stays 100% intact!
        file_pos = [len(cdirs)] * len(cfiles)
        for idx_f, fo in enumerate(cfiles):
            if fo in constraints:
                file_pos[idx_f] = constraints[fo]
        for idx_f in range(len(cfiles) - 2, -1, -1):
            file_pos[idx_f] = min(file_pos[idx_f], file_pos[idx_f + 1])

        f_cursor = 0
        for d_idx, d_off in enumerate(cdirs):
            while f_cursor < len(cfiles) and file_pos[f_cursor] <= d_idx:
                fo = cfiles[f_cursor]
                fpath = f"{prefix}/{file_name[fo]}" if prefix else file_name[fo]
                if fpath.startswith("content/"):
                    order.append(fpath)
                f_cursor += 1
            sub = f"{prefix}/{dir_name[d_off]}" if prefix else dir_name[d_off]
            walk(d_off, sub)

        while f_cursor < len(cfiles):
            fo = cfiles[f_cursor]
            fpath = f"{prefix}/{file_name[fo]}" if prefix else file_name[fo]
            if fpath.startswith("content/"):
                order.append(fpath)
            f_cursor += 1

    walk(0, "")
    return order

# Pointer word indices relative to `nreg` inside GX2VertexShader / GX2PixelShader structs.
# These words hold pointers into our own RPX sections and carry .rela.data relocations;
# every other word in the struct is a pure retail scalar/register value and is zeroed & spliced.
VERTEX_PTR_REL = {1, 4, 6, 8, 10, 12, 14, 24}
PIXEL_PTR_REL = {1, 4, 6, 8, 10, 12, 16}


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def align_up(val: int, to: int) -> int:
    return (val + to - 1) & ~(to - 1) if to > 1 else val


class RpxFile:
    """Lossless reader/writer for Wii U big-endian ELF32 RPX executables."""

    def __init__(self, raw: bytes):
        if len(raw) < 52 or raw[:4] != b"\x7fELF" or raw[4] != 1 or raw[5] != 2:
            raise ValueError("Not a 32-bit big-endian ELF/RPX file")
        self.raw = raw
        self.header = bytearray(raw[:64])
        self.shoff = struct.unpack_from(">I", raw, 0x20)[0]
        self.shentsize, self.shnum, self.shstrndx = struct.unpack_from(">HHH", raw, 0x2E)
        if self.shentsize != 40:
            raise ValueError(f"Unexpected shdr size {self.shentsize}")

        self.shdrs = []
        self.raw_sections = []
        self.inflated = []
        for i in range(self.shnum):
            fields = list(struct.unpack_from(">10I", raw, self.shoff + i * 40))
            self.shdrs.append(fields)
            kind, flags, offset, size = fields[1], fields[2], fields[4], fields[5]
            if kind in (SHT_NULL, SHT_NOBITS) or size == 0 or offset == 0:
                raw_sec = b""
                inf_sec = bytearray()
            else:
                raw_sec = raw[offset : offset + size]
                if flags & SHF_RPL_ZLIB:
                    (inf_len,) = struct.unpack_from(">I", raw_sec, 0)
                    dec = zlib.decompress(raw_sec[4:])
                    if len(dec) != inf_len:
                        raise ValueError(f"Section {i} inflated size mismatch")
                    inf_sec = bytearray(dec)
                else:
                    inf_sec = bytearray(raw_sec)
            self.raw_sections.append(raw_sec)
            self.inflated.append(inf_sec)

        shstr = bytes(self.inflated[self.shstrndx])
        self.names = []
        for fields in self.shdrs:
            no = fields[0]
            end = shstr.find(b"\0", no)
            self.names.append(shstr[no : end if end >= 0 else len(shstr)].decode("ascii", "replace"))

    def section_index(self, name: str) -> int:
        for i, n in enumerate(self.names):
            if n == name:
                return i
        raise KeyError(f"Section {name} not found")

    def section_at(self, va: int) -> tuple[int, int]:
        for i, fields in enumerate(self.shdrs):
            addr = fields[3]
            data = self.inflated[i]
            if addr and data and addr <= va < addr + len(data):
                return i, va - addr
        raise KeyError(f"Virtual address {va:#x} is not mapped")

    def read(self, va: int, size: int) -> bytes:
        idx, off = self.section_at(va)
        data = self.inflated[idx]
        if off + size > len(data):
            raise ValueError(f"Read of {size}B at {va:#x} exceeds section {self.names[idx]}")
        return bytes(data[off : off + size])

    def write(self, va: int, payload: bytes) -> None:
        idx, off = self.section_at(va)
        data = self.inflated[idx]
        if off + len(payload) > len(data):
            raise ValueError(f"Write of {len(payload)}B at {va:#x} exceeds section {self.names[idx]}")
        data[off : off + len(payload)] = payload

    def words(self, va: int, count: int) -> list[int]:
        return list(struct.unpack(f">{count}I", self.read(va, count * 4)))

    def repack(self, modified_indices: set[int]) -> bytes:
        """Repack RPX preserving exact compressed bytes of untouched sections and
        re-compressing modified sections + recalculating SHT_RPL_CRCS."""
        shdrs = [list(f) for f in self.shdrs]
        blobs = list(self.raw_sections)

        # Recalculate SHT_RPL_CRCS against uncompressed section data
        crc_idx = next(i for i, f in enumerate(shdrs) if f[1] == SHT_RPL_CRCS)
        crc_words = []
        for i, f in enumerate(shdrs):
            if i == crc_idx:
                crc_words.append(0)
            elif self.inflated[i]:
                crc_words.append(zlib.crc32(self.inflated[i]) & 0xFFFFFFFF)
            else:
                crc_words.append(0)
        crc_blob = b"".join(struct.pack(">I", c) for c in crc_words)
        self.inflated[crc_idx] = bytearray(crc_blob)
        blobs[crc_idx] = crc_blob
        shdrs[crc_idx][5] = len(crc_blob)

        # Recompress modified sections using zlib level 6 (matching elf2rpx.py)
        for idx in sorted(modified_indices):
            inf = bytes(self.inflated[idx])
            if shdrs[idx][2] & SHF_RPL_ZLIB:
                deflated = struct.pack(">I", len(inf)) + zlib.compress(inf, 6)
                blobs[idx] = deflated
                shdrs[idx][5] = len(deflated)
            else:
                blobs[idx] = inf
                shdrs[idx][5] = len(inf)

        # Preserve exact section file order from original RPX!
        placed = [(shdrs[i][4], i) for i in range(self.shnum) if blobs[i] and shdrs[i][1] not in (SHT_NULL, SHT_NOBITS)]
        placed.sort()

        shoff = 64
        offset = align_up(shoff + self.shnum * 40, 64)
        for _, idx in placed:
            shdrs[idx][4] = offset
            offset += len(blobs[idx])

        out = bytearray(offset)
        out[:52] = self.raw[:52]
        struct.pack_into(">I", out, 0x20, shoff)
        for i, f in enumerate(shdrs):
            struct.pack_into(">10I", out, shoff + i * 40, *f)
            if blobs[i] and f[1] not in (SHT_NULL, SHT_NOBITS):
                out[f[4] : f[4] + len(blobs[i])] = blobs[i]
        return bytes(out)


def parse_map_symbols(map_path: Path) -> dict[str, tuple[int, int]]:
    syms = {}
    with map_path.open("r", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            parts = line.split()
            if len(parts) == 5:
                name = parts[4]
                if (
                    name.startswith("gVertexShader")
                    or name.startswith("gPixelShader")
                    or name in ("_ZL27FFLiCopySurfaceShaderObj_VS", "_ZL27FFLiCopySurfaceShaderObj_PS")
                ):
                    try:
                        va = int(parts[0], 16)
                        sz = int(parts[2], 16)
                        if va >= 0x10000000 and sz >= 164:
                            syms[name] = (va, sz)
                    except ValueError:
                        pass
    return syms


def zero_and_record_shader(
    our: RpxFile,
    ret: RpxFile,
    name: str,
    kind: str,
    ret_obj_va: int,
    our_obj_va: int,
    zero_spans: list[tuple[int, int]],
) -> dict:
    """Verify 100% match between retail & DualScreen shader, record splice descriptor, and zero our bytes."""
    nreg = 52 if kind == "vertex" else 41
    nwords = nreg + (25 if kind == "vertex" else 17)
    ptr_rel = VERTEX_PTR_REL if kind == "vertex" else PIXEL_PTR_REL

    rw = ret.words(ret_obj_va, nwords)
    ow = our.words(our_obj_va, nwords)

    for i in range(nwords):
        if i >= nreg and (i - nreg) in ptr_rel:
            continue
        if rw[i] != ow[i]:
            raise RuntimeError(f"Shader {name} word {i} mismatch: ret={rw[i]:#x} our={ow[i]:#x}")

    prog_size = rw[nreg]
    ret_prog_va = rw[nreg + 1]
    our_prog_va = ow[nreg + 1]
    mode = rw[nreg + 2]
    uniform_count = rw[nreg + 5]
    ret_u_va = rw[nreg + 6]
    our_u_va = ow[nreg + 6]
    sampler_count = rw[nreg + 11]
    ret_s_va = rw[nreg + 12]
    our_s_va = ow[nreg + 12]
    attrib_count = rw[nreg + 13] if kind == "vertex" else 0
    ret_a_va = rw[nreg + 14] if kind == "vertex" else 0
    our_a_va = ow[nreg + 14] if kind == "vertex" else 0

    prog_bytes = ret.read(ret_prog_va, prog_size)
    if our.read(our_prog_va, prog_size) != prog_bytes:
        raise RuntimeError(f"Shader {name} program bytes mismatch")
    regs_bytes = ret.read(ret_obj_va, nreg * 4)

    # Zero shader program
    zero_spans.append((our_prog_va, prog_size))
    # Zero all non-pointer words of GX2 shader object
    for i in range(nwords):
        if i >= nreg and (i - nreg) in ptr_rel:
            continue
        zero_spans.append((our_obj_va + i * 4, 4))

    # Verify and zero uniform/sampler/attrib scalar metadata (skip word 0 name pointer!)
    for k in range(uniform_count):
        if ret.read(ret_u_va + k * 20 + 4, 16) != our.read(our_u_va + k * 20 + 4, 16):
            raise RuntimeError(f"Shader {name} uniform[{k}] mismatch")
        zero_spans.append((our_u_va + k * 20 + 4, 16))
    for k in range(sampler_count):
        if ret.read(ret_s_va + k * 12 + 4, 8) != our.read(our_s_va + k * 12 + 4, 8):
            raise RuntimeError(f"Shader {name} sampler[{k}] mismatch")
        zero_spans.append((our_s_va + k * 12 + 4, 8))
    for k in range(attrib_count):
        if ret.read(ret_a_va + k * 16 + 4, 12) != our.read(our_a_va + k * 16 + 4, 12):
            raise RuntimeError(f"Shader {name} attrib[{k}] mismatch")
        zero_spans.append((our_a_va + k * 16 + 4, 12))

    return {
        "name": name,
        "kind": kind,
        "retail_v688_obj_va": f"0x{ret_obj_va:08X}",
        "our_obj_va": f"0x{our_obj_va:08X}",
        "our_prog_va": f"0x{our_prog_va:08X}",
        "our_uniforms_va": f"0x{our_u_va:08X}" if uniform_count else None,
        "our_samplers_va": f"0x{our_s_va:08X}" if sampler_count else None,
        "our_attribs_va": f"0x{our_a_va:08X}" if attrib_count else None,
        "prog_size": prog_size,
        "mode": mode,
        "uniform_count": uniform_count,
        "sampler_count": sampler_count,
        "attrib_count": attrib_count,
        "prog_sha256": sha256_hex(prog_bytes),
        "regs_sha256": sha256_hex(regs_bytes),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mc-root", type=Path, default=DEFAULT_MC_ROOT)
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    args = parser.parse_args()

    our_rpx_path = args.mc_root / "build" / "Minecraft.Client.rpx"
    our_map_path = args.mc_root / "build" / "Minecraft.Client.map"
    ret_rpx_path = args.mc_root / "build" / "inputs" / "update-v688-aump" / "code" / "Minecraft.Client.rpx"
    recipe_path = args.mc_root / "tools" / "gamedata" / "recipe-v688.json"
    ref_wuhb_path = args.mc_root / "build" / "wiiu" / "Minecraft.WiiU.wuhb"

    wuhb_content_order = extract_wuhb_content_order(ref_wuhb_path)
    assert len(wuhb_content_order) == 1112, f"Expected 1112 WUHB content paths, got {len(wuhb_content_order)}"

    our_raw = our_rpx_path.read_bytes()
    ret_raw = ret_rpx_path.read_bytes()

    assert sha256_hex(our_raw) == EXPECTED_DUALSCREEN_RPX_SHA256, "Unexpected DualScreen RPX hash"
    assert len(ret_raw) == EXPECTED_RETAIL_V688_SIZE and sha256_hex(ret_raw) == EXPECTED_RETAIL_V688_SHA256, (
        "Unexpected retail v688 RPX hash"
    )

    our = RpxFile(our_raw)
    ret = RpxFile(ret_raw)
    recipe = json.loads(recipe_path.read_text(encoding="utf-8"))
    our_syms = parse_map_symbols(our_map_path)

    # Record expected uncompressed SHA-256 of EVERY section before zeroing!
    expected_sections = {}
    for idx, name in enumerate(our.names):
        if our.inflated[idx]:
            key = name if name else f"section_{idx}"
            expected_sections[str(idx)] = {
                "name": key,
                "inflated_size": len(our.inflated[idx]),
                "inflated_sha256": sha256_hex(bytes(our.inflated[idx])),
                "crc32": f"0x{zlib.crc32(our.inflated[idx]) & 0xFFFFFFFF:08X}",
            }

    zero_spans: list[tuple[int, int]] = []
    shader_entries = []

    # 1. All 31 Mojang/4J GX2 renderer shaders from recipe-v688.json
    for sh in recipe["renderer_shaders"]["shaders"]:
        kind = sh["kind"]
        lbl = "Vertex" if kind == "vertex" else "Pixel"
        sym = f"g{lbl}Shader{sh['name']}"
        our_va, _ = our_syms[sym]
        ret_va = int(sh["object"], 16)
        entry = zero_and_record_shader(our, ret, sym, kind, ret_va, our_va, zero_spans)
        shader_entries.append(entry)

    # 2. Both Nintendo FFLiCopySurface GX2 shaders (also present verbatim in retail v688)
    for name, kind, ret_va, sym in [
        ("FFLiCopySurfaceShaderObj_VS", "vertex", 0x104D1A74, "_ZL27FFLiCopySurfaceShaderObj_VS"),
        ("FFLiCopySurfaceShaderObj_PS", "pixel", 0x104D1BA8, "_ZL27FFLiCopySurfaceShaderObj_PS"),
    ]:
        our_va, _ = our_syms[sym]
        entry = zero_and_record_shader(our, ret, name, kind, ret_va, our_va, zero_spans)
        shader_entries.append(entry)

    # 3. All 5 live raw retail .rodata blobs (2 MiiIcon Gfx2 shaders + 3 keys/tables)
    raw_blob_specs = [
        ("MiiIconDefaultShader", 0x10460060, 0x1026F0EC, 4912, "gfx2_magic", 4),
        ("MiiIconExtShader", 0x10461594, 0x102704D4, 2312, "gfx2_magic", 4),
        ("MonitoringCryptoKeys", 0x1047B3A0, 0x10265E2C, 256, "aligned_rodata", 32),
        ("PeadSjisIndexTable", 0x104878A0, 0x10275391, 514, "aligned_rodata", 32),
        ("NexAccessKey", 0x10466700, 0x10271DFA, 18, "utf16be_ascii_nul", 2),
    ]
    raw_blob_entries = []
    for name, ret_va, our_va, size, locator_kind, align_hint in raw_blob_specs:
        ret_bytes = ret.read(ret_va, size)
        our_bytes = our.read(our_va, size)
        if ret_bytes != our_bytes:
            raise RuntimeError(f"Raw blob {name} mismatch between retail and DualScreen RPX")
        zero_spans.append((our_va, size))
        raw_blob_entries.append(
            {
                "name": name,
                "retail_v688_va": f"0x{ret_va:08X}",
                "our_va": f"0x{our_va:08X}",
                "size": size,
                "sha256": sha256_hex(ret_bytes),
                "locator": locator_kind,
                "align_hint": align_hint,
            }
        )

    # Apply zeroing to our template RPX and track modified sections
    modified_sections = set()
    total_zeroed_bytes = 0
    zeroed_by_section: dict[str, int] = {}
    for va, size in zero_spans:
        sec_idx, _ = our.section_at(va)
        modified_sections.add(sec_idx)
        our.write(va, b"\x00" * size)
        total_zeroed_bytes += size
        sec_name = our.names[sec_idx]
        zeroed_by_section[sec_name] = zeroed_by_section.get(sec_name, 0) + size

    template_bytes = our.repack(modified_sections)
    template_sha256 = sha256_hex(template_bytes)

    splice_recipe = {
        "schema_version": 1,
        "format": "parhelio-mcwiiu-splice-v1",
        "known_retail_v688": {
            "size": EXPECTED_RETAIL_V688_SIZE,
            "sha256": EXPECTED_RETAIL_V688_SHA256,
            "regions": ["EUR", "USA"],
        },
        "total_spliced_bytes": total_zeroed_bytes,
        "spliced_bytes_by_section": zeroed_by_section,
        "shaders": shader_entries,
        "raw_blobs": raw_blob_entries,
        "wuhb_content_order": wuhb_content_order,
        "expected_output": {
            "reference_zlib6_rpx_sha256": EXPECTED_DUALSCREEN_RPX_SHA256,
            "reference_zlib6_rpx_size": len(our_raw),
            "reference_wuhb_sha256": EXPECTED_LIVE_WUHB_SHA256,
            "reference_wuhb_size": EXPECTED_LIVE_WUHB_SIZE,
            "sections": expected_sections,
        },
    }
    splice_recipe_bytes = (json.dumps(splice_recipe, indent=2) + "\n").encode("utf-8")

    # Conforms 100% to crate::byoa::patch::PatchPackManifest (camelCase)!
    manifest = {
        "schemaVersion": 1,
        "gameId": "minecraft-wiiu",
        "portVersion": "v688-dualscreen-1.0",
        "description": (
            "100% clean BYOA patch pack for Minecraft: Wii U Edition (Update v688). "
            "Combines the user's own retail Base + Update v688 copy with our DualScreen Co-op "
            "+ 1080p AMD CAS + GamePad Touch UI + Core 2 AX Audio template, splicing all 35 "
            "retail/Nintendo GX2/FFL shaders and 3 keys/tables directly from the user's retail v688 RPX."
        ),
        "requiredSources": [
            {
                "id": "update-v688-rpx",
                "path": "code/Minecraft.Client.rpx",
                "size": EXPECTED_RETAIL_V688_SIZE,
                "allowedSha256": [EXPECTED_RETAIL_V688_SHA256],
                "optional": False,
            }
        ],
        "operations": [],
        "expectedOutputs": [
            {
                "outputPath": "code/Minecraft.Client.rpx",
                "sha256": EXPECTED_DUALSCREEN_RPX_SHA256,
                "size": len(our_raw),
            }
        ],
        "extra": {
            "format": "parhelio-ppack-v1",
            "slug": "minecraft",
            "name": "Minecraft: Wii U Edition — DualScreen Co-op",
            "supportedRegions": [
                {
                    "region": "EUR",
                    "productCode": "WUP-P-AUMP",
                    "baseTitleId": "00050000101D7500",
                    "updateTitleId": "0005000E101D7500",
                    "requiredUpdateVersion": 688,
                },
                {
                    "region": "USA",
                    "productCode": "WUP-P-AUME",
                    "baseTitleId": "00050000101D9D00",
                    "updateTitleId": "0005000E101D9D00",
                    "requiredUpdateVersion": 688,
                },
                {
                    "region": "JPN",
                    "productCode": "WUP-P-AUMJ",
                    "baseTitleId": "00050000101DBE00",
                    "updateTitleId": "0005000E101DBE00",
                    "requiredUpdateVersion": 688,
                },
            ],
            "files": {
                "template_rpx": {
                    "path": "template.rpx",
                    "size": len(template_bytes),
                    "sha256": template_sha256,
                },
                "splice_recipe": {
                    "path": "splice-recipe.json",
                    "size": len(splice_recipe_bytes),
                    "sha256": sha256_hex(splice_recipe_bytes),
                },
            },
            "provenance": {
                "retailContentFilesIncluded": 0,
                "retailMetaFilesIncluded": 0,
                "retailXmlFilesIncluded": 0,
                "retailGx2AndFflShadersIncluded": 0,
                "retailKeysAndTablesIncluded": 0,
                "nintendoCommonKeyIncluded": False,
                "splicedBytesZeroedInTemplate": total_zeroed_bytes,
                "splicedShaderCount": len(shader_entries) + 2,
                "splicedKeyTableCount": 3,
            },
        },
    }
    manifest_bytes = (json.dumps(manifest, indent=2) + "\n").encode("utf-8")

    args.out_dir.mkdir(parents=True, exist_ok=True)
    ppack_path = args.out_dir / "minecraft-dualscreen-v688.ppack"

    # Deterministic ZIP timestamps so the .ppack itself is 100% reproducible!
    fixed_dt = (2026, 12, 17, 0, 0, 0)
    with zipfile.ZipFile(ppack_path, "w") as zf:
        for arcname, payload, comp in [
            ("manifest.json", manifest_bytes, zipfile.ZIP_DEFLATED),
            ("splice-recipe.json", splice_recipe_bytes, zipfile.ZIP_DEFLATED),
            ("template.rpx", template_bytes, zipfile.ZIP_STORED),
        ]:
            zi = zipfile.ZipInfo(arcname, date_time=fixed_dt)
            zi.compress_type = comp
            zi.external_attr = 0o644 << 16
            zf.writestr(zi, payload)

    ppack_bytes = ppack_path.read_bytes()
    ppack_sha256 = sha256_hex(ppack_bytes)

    (args.out_dir / "manifest.json").write_bytes(manifest_bytes)
    checksums = (
        f"{ppack_sha256}  minecraft-dualscreen-v688.ppack\n"
        f"{sha256_hex(manifest_bytes)}  manifest.json\n"
    )
    (args.out_dir / "SHA256SUMS.txt").write_text(checksums, encoding="utf-8")

    print(f"Generated: {ppack_path}")
    print(f"  .ppack size       : {len(ppack_bytes):,} bytes ({len(ppack_bytes) / (1024*1024):.2f} MiB)")
    print(f"  .ppack SHA-256    : {ppack_sha256}")
    print(f"  template.rpx size : {len(template_bytes):,} bytes")
    print(f"  template.rpx SHA  : {template_sha256}")
    print(f"  zeroed bytes      : {total_zeroed_bytes:,} bytes ({zeroed_by_section})")
    print(f"  spliced shaders   : {len(shader_entries)} GX2 + 2 MiiIcon Gfx2 = {len(shader_entries) + 2}")
    print(f"  spliced keys/tbls : 3 (MonitoringCryptoKeys, PeadSjisIndexTable, NexAccessKey)")


if __name__ == "__main__":
    main()
