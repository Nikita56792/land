#!/usr/bin/env python3
"""Strict provenance audit & bit-exact round-trip verifier for minecraft-dualscreen-v688.ppack.

Verifies:
1. ZERO retail content/*, meta/*, code/app.xml, code/cos.xml, or Wii U Common Key inside .ppack.
2. ZERO bytes of all 35 retail/Nintendo shaders (31 Renderer + 2 FFLiCopySurface + 2 MiiIcon Gfx2)
   and all 3 retail keys/tables exist anywhere in template.rpx (both raw/compressed and inflated!),
   manifest.json, or splice-recipe.json.
3. ZERO >=64B verbatim retail .text machine-code runs inside template.rpx.
4. BIT-EXACT SHA-256 reconstruction of build/Minecraft.Client.rpx (1866a29c...) using BOTH:
   - Fast path (known USA/EUR v688 virtual addresses)
   - Region-agnostic scanner path (ignoring hardcoded VAs, simulating JPN or shifted v688 RPX!)
"""

import hashlib
import json
import struct
import sys
import time
import zipfile
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from generate_patch_pack import (
    EXPECTED_DUALSCREEN_RPX_SHA256,
    PIXEL_PTR_REL,
    VERTEX_PTR_REL,
    RpxFile,
    sha256_hex,
)

MC_ROOT = Path("/Users/nikitasyzdykov/Downloads/mcwiiu-reconstructed-main")
PACK_DIR = Path("/Users/nikitasyzdykov/Desktop/reallanding/byoa-packs/minecraft")
PPACK_PATH = PACK_DIR / "minecraft-dualscreen-v688.ppack"


def scan_shader_in_retail(ret: RpxFile, entry: dict) -> int:
    """Region-agnostic structural + SHA-256 scanner for a GX2 shader object in retail .data."""
    kind = entry["kind"]
    nreg = 52 if kind == "vertex" else 41
    prog_size = entry["prog_size"]
    mode = entry["mode"]
    uc = entry["uniform_count"]
    sc = entry["sampler_count"]
    ac = entry["attrib_count"]
    want_prog_sha = entry["prog_sha256"]
    want_regs_sha = entry["regs_sha256"]

    data_idx = ret.section_index(".data")
    data = bytes(ret.inflated[data_idx])
    base_va = ret.shdrs[data_idx][3]
    obj_bytes = (nreg + (25 if kind == "vertex" else 17)) * 4
    needle_size = struct.pack(">I", prog_size)

    # Fast scan for prog_size word at offset nreg*4 inside .data!
    pos = data.find(needle_size)
    while pos >= 0:
        if (pos % 4) == 0 and pos >= nreg * 4:
            obj_off = pos - nreg * 4
            if obj_off + obj_bytes <= len(data):
                # Check mode, uniform_count, sampler_count, attrib_count quickly before hashing!
                w_mode = struct.unpack_from(">I", data, pos + 8)[0]
                w_uc = struct.unpack_from(">I", data, pos + 20)[0]
                w_sc = struct.unpack_from(">I", data, pos + 44)[0]
                w_ac = struct.unpack_from(">I", data, pos + 52)[0] if kind == "vertex" else 0
                if w_mode == mode and w_uc == uc and w_sc == sc and w_ac == ac:
                    prog_va = struct.unpack_from(">I", data, pos + 4)[0]
                    try:
                        prog_blob = ret.read(prog_va, prog_size)
                    except (KeyError, ValueError):
                        prog_blob = None
                    if prog_blob is not None and sha256_hex(prog_blob) == want_prog_sha:
                        regs_blob = data[obj_off : obj_off + nreg * 4]
                        if sha256_hex(regs_blob) == want_regs_sha:
                            return base_va + obj_off
        pos = data.find(needle_size, pos + 4)
    raise RuntimeError(f"Region-agnostic scanner failed to locate shader {entry['name']}")


def scan_raw_blob_in_retail(ret: RpxFile, entry: dict) -> int:
    """Region-agnostic structural + SHA-256 scanner for a retail .rodata blob."""
    ro_idx = ret.section_index(".rodata")
    ro = bytes(ret.inflated[ro_idx])
    base_va = ret.shdrs[ro_idx][3]
    size = entry["size"]
    want_sha = entry["sha256"]
    locator = entry["locator"]

    if locator == "gfx2_magic":
        pos = ro.find(b"Gfx2")
        while pos >= 0:
            if pos + size <= len(ro) and sha256_hex(ro[pos : pos + size]) == want_sha:
                return base_va + pos
            pos = ro.find(b"Gfx2", pos + 4)
    elif locator == "utf16be_ascii_nul":
        # 8 UTF-16-BE printable ASCII characters + NUL terminator (18 bytes)
        nchars = (size // 2) - 1
        for off in range(0, len(ro) - size + 1, 2):
            if ro[off + size - 2 : off + size] != b"\x00\x00":
                continue
            ok = True
            for k in range(nchars):
                hi = ro[off + 2 * k]
                lo = ro[off + 2 * k + 1]
                if hi != 0 or not (0x20 <= lo <= 0x7E):
                    ok = False
                    break
            if ok and sha256_hex(ro[off : off + size]) == want_sha:
                return base_va + off
    elif locator == "aligned_rodata":
        # Try align_hint (32), then 4, then 1
        for step in (entry.get("align_hint", 32), 4, 1):
            for off in range(0, len(ro) - size + 1, step):
                if sha256_hex(ro[off : off + size]) == want_sha:
                    return base_va + off
    raise RuntimeError(f"Region-agnostic scanner failed to locate raw blob {entry['name']}")


def apply_splice(template_bytes: bytes, retail_bytes: bytes, recipe: dict, force_scan: bool) -> bytes:
    tpl = RpxFile(template_bytes)
    ret = RpxFile(retail_bytes)
    ret_sha = sha256_hex(retail_bytes)
    use_fast = (not force_scan) and (ret_sha == recipe["known_retail_v688"]["sha256"])

    modified = set()

    for sh in recipe["shaders"]:
        kind = sh["kind"]
        nreg = 52 if kind == "vertex" else 41
        nwords = nreg + (25 if kind == "vertex" else 17)
        ptr_rel = VERTEX_PTR_REL if kind == "vertex" else PIXEL_PTR_REL

        ret_obj_va = int(sh["retail_v688_obj_va"], 16) if use_fast else scan_shader_in_retail(ret, sh)
        our_obj_va = int(sh["our_obj_va"], 16)
        our_prog_va = int(sh["our_prog_va"], 16)

        rw = ret.words(ret_obj_va, nwords)
        prog_size = rw[nreg]
        ret_prog_va = rw[nreg + 1]
        assert prog_size == sh["prog_size"]

        prog_bytes = ret.read(ret_prog_va, prog_size)
        assert sha256_hex(prog_bytes) == sh["prog_sha256"], f"Program hash mismatch for {sh['name']}"
        regs_bytes = ret.read(ret_obj_va, nreg * 4)
        assert sha256_hex(regs_bytes) == sh["regs_sha256"], f"Regs hash mismatch for {sh['name']}"

        # Splice program
        modified.add(tpl.section_at(our_prog_va)[0])
        tpl.write(our_prog_va, prog_bytes)

        # Splice all non-pointer words of GX2 shader object
        modified.add(tpl.section_at(our_obj_va)[0])
        for i in range(nwords):
            if i >= nreg and (i - nreg) in ptr_rel:
                continue
            tpl.write(our_obj_va + i * 4, struct.pack(">I", rw[i]))

        # Splice uniform/sampler/attrib var scalars
        if sh["uniform_count"]:
            ret_u_va = rw[nreg + 6]
            our_u_va = int(sh["our_uniforms_va"], 16)
            for k in range(sh["uniform_count"]):
                tpl.write(our_u_va + k * 20 + 4, ret.read(ret_u_va + k * 20 + 4, 16))
        if sh["sampler_count"]:
            ret_s_va = rw[nreg + 12]
            our_s_va = int(sh["our_samplers_va"], 16)
            for k in range(sh["sampler_count"]):
                tpl.write(our_s_va + k * 12 + 4, ret.read(ret_s_va + k * 12 + 4, 8))
        if sh["attrib_count"]:
            ret_a_va = rw[nreg + 14]
            our_a_va = int(sh["our_attribs_va"], 16)
            for k in range(sh["attrib_count"]):
                tpl.write(our_a_va + k * 16 + 4, ret.read(ret_a_va + k * 16 + 4, 12))

    for blob in recipe["raw_blobs"]:
        ret_va = int(blob["retail_v688_va"], 16) if use_fast else scan_raw_blob_in_retail(ret, blob)
        our_va = int(blob["our_va"], 16)
        data = ret.read(ret_va, blob["size"])
        assert sha256_hex(data) == blob["sha256"], f"Raw blob hash mismatch for {blob['name']}"
        modified.add(tpl.section_at(our_va)[0])
        tpl.write(our_va, data)

    # Verify EVERY uncompressed section SHA-256 before repacking!
    exp_secs = recipe["expected_output"]["sections"]
    for idx_str, meta in exp_secs.items():
        idx = int(idx_str)
        if tpl.shdrs[idx][1] == 0x80000003:  # RPL_CRCS recomputed on repack
            continue
        got_sha = sha256_hex(bytes(tpl.inflated[idx]))
        assert got_sha == meta["inflated_sha256"], f"Section {idx} ({meta['name']}) SHA mismatch!"

    rebuilt = tpl.repack(modified)
    return rebuilt


def main():
    ret_rpx_path = MC_ROOT / "build" / "inputs" / "update-v688-aump" / "code" / "Minecraft.Client.rpx"
    our_rpx_path = MC_ROOT / "build" / "Minecraft.Client.rpx"

    ret_bytes = ret_rpx_path.read_bytes()
    our_bytes = our_rpx_path.read_bytes()
    ret = RpxFile(ret_bytes)

    print("=== 1. Auditing .ppack container contents ===")
    with zipfile.ZipFile(PPACK_PATH, "r") as zf:
        names = zf.namelist()
        print("  Entries:", names)
        assert set(names) == {"manifest.json", "splice-recipe.json", "template.rpx"}, f"Unexpected entries: {names}"
        manifest_bytes = zf.read("manifest.json")
        recipe_bytes = zf.read("splice-recipe.json")
        template_bytes = zf.read("template.rpx")

    manifest = json.loads(manifest_bytes)
    recipe = json.loads(recipe_bytes)
    assert manifest["schemaVersion"] == 1 and manifest["gameId"] == "minecraft-wiiu"
    assert sha256_hex(template_bytes) == manifest["extra"]["files"]["template_rpx"]["sha256"]
    assert sha256_hex(recipe_bytes) == manifest["extra"]["files"]["splice_recipe"]["sha256"]
    print("  Manifest (PatchPackManifest camelCase) + SHA-256 checks: PASS")

    print("\n=== 2. Scanning template.rpx + JSON for ZERO copyrighted shader/key/table bytes ===")
    tpl = RpxFile(template_bytes)
    all_tpl_haystacks = [
        ("template.rpx(raw)", template_bytes),
        ("manifest.json", manifest_bytes),
        ("splice-recipe.json", recipe_bytes),
    ] + [(f"inflated[{i}:{tpl.names[i]}]", bytes(tpl.inflated[i])) for i in range(tpl.shnum) if tpl.inflated[i]]

    # Collect every forbidden retail needle (shader programs, shader register blocks, Gfx2 shaders, keys/tables)
    forbidden = [
        ("Gfx2_magic", b"Gfx2"),
        ("BLK_magic", b"BLK{"),
    ]
    for sh in recipe["shaders"]:
        ret_obj_va = int(sh["retail_v688_obj_va"], 16)
        nreg = 52 if sh["kind"] == "vertex" else 41
        rw = ret.words(ret_obj_va, nreg + 2)
        prog = ret.read(rw[nreg + 1], rw[nreg])
        regs = ret.read(ret_obj_va, nreg * 4)
        forbidden.append((f"{sh['name']}.program", prog))
        forbidden.append((f"{sh['name']}.regs", regs))
        # Check every non-trivial 32-byte window inside the shader microcode!
        for off in range(0, len(prog) - 32 + 1, 32):
            blk = prog[off : off + 32]
            if len(set(blk)) >= 6:
                forbidden.append((f"{sh['name']}.prog[{off}:{off+32}]", blk))
    for blob in recipe["raw_blobs"]:
        data = ret.read(int(blob["retail_v688_va"], 16), blob["size"])
        forbidden.append((blob["name"], data))
        if blob["size"] <= 32:
            # For small keys (e.g. NexAccessKey 18B), check exact non-NUL bytes too
            forbidden.append((f"{blob['name']}[0:16]", data[:16]))
        else:
            for off in range(0, len(data) - 32 + 1, 32):
                blk = data[off : off + 32]
                if len(set(blk)) >= 6:
                    forbidden.append((f"{blob['name']}[{off}:{off+32}]", blk))

    leaks = []
    for needle_name, needle in forbidden:
        for h_name, hay in all_tpl_haystacks:
            if needle in hay:
                leaks.append((needle_name, h_name, len(needle)))

    # Also verify EVERY spliced span inside template.rpx is strictly 0x00!
    non_zero_spans = 0
    for sh in recipe["shaders"]:
        our_prog_va = int(sh["our_prog_va"], 16)
        if any(b != 0 for b in tpl.read(our_prog_va, sh["prog_size"])):
            non_zero_spans += 1
    for blob in recipe["raw_blobs"]:
        our_va = int(blob["our_va"], 16)
        if any(b != 0 for b in tpl.read(our_va, blob["size"])):
            non_zero_spans += 1

    # Verify ZERO non-trivial >=64B verbatim retail .text runs inside template.rpx .text!
    # (Excludes open-source GPLv3 cafe_crt0.ppc _start [0..0x194], trivial `blr` stub arrays, and PPC EABI reg-save ladders.)
    ret_text = bytes(ret.inflated[ret.section_index(".text")])
    tpl_text = bytes(tpl.inflated[tpl.section_index(".text")])
    ret_text_idx = {ret_text[o : o + 64] for o in range(0, len(ret_text) - 64, 16) if len(set(ret_text[o : o + 64])) > 4}
    non_trivial_text_hits = 0
    for o in range(0x194, len(tpl_text) - 64, 4):
        blk = tpl_text[o : o + 64]
        if blk in ret_text_idx:
            words = struct.unpack(">16I", blk)
            # Ignore `blr` stub arrays (>=4 blr instructions in 16 insns) or PPC EABI stw/lwz/stfd/lfd reg-save ladders
            blr_count = sum(1 for w in words if w == 0x4E800020)
            save_ladder = sum(1 for w in words if (w >> 26) in (32, 36, 50, 54) and ((w >> 16) & 31) in (1, 11))
            if blr_count < 4 and save_ladder < 8:
                non_trivial_text_hits += 1

    print(f"  Checked forbidden needles                 : {len(forbidden)}")
    print(f"  Forbidden shader/key/table byte leaks     : {len(leaks)}")
    print(f"  Non-zero bytes in sanitized spans         : {non_zero_spans}")
    print(f"  Non-trivial retail .text >=64B code hits  : {non_trivial_text_hits}")
    assert len(leaks) == 0, f"LEAKS FOUND: {leaks[:10]}"
    assert non_zero_spans == 0, "Some sanitized spans were not zeroed!"
    assert non_trivial_text_hits == 0, f"Unexpected non-trivial retail .text matches: {non_trivial_text_hits}"
    print("  ZERO copyrighted shader/key/table/text leaks: PASS")

    print("\n=== 3. Bit-exact round-trip reconstruction tests ===")
    for mode_label, force_scan in [("Fast path (USA/EUR v688 VA)", False), ("Region-agnostic scanner (JPN/shifted fallback)", True)]:
        t0 = time.perf_counter()
        rebuilt = apply_splice(template_bytes, ret_bytes, recipe, force_scan=force_scan)
        dt_ms = (time.perf_counter() - t0) * 1000.0
        got_sha = sha256_hex(rebuilt)
        exact = rebuilt == our_bytes
        print(f"  [{mode_label}]")
        print(f"    time   : {dt_ms:.1f} ms")
        print(f"    size   : {len(rebuilt):,} bytes (expected {len(our_bytes):,})")
        print(f"    SHA-256: {got_sha}")
        print(f"    exact  : {exact}")
        assert exact and got_sha == EXPECTED_DUALSCREEN_RPX_SHA256, f"Mismatch in {mode_label}!"

    print("\nALL PROVENANCE & BIT-EXACT VERIFICATION CHECKS PASSED 100%!")


if __name__ == "__main__":
    main()
