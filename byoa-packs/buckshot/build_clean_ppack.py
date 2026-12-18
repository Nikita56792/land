#!/usr/bin/env python3
"""Build the Buckshot Roulette Wii U BYOA `.ppack` archive (Build 127 v55).

Bundles:
- manifest.json (Parhelio PatchPackManifest v1)
- wiiu_overrides.json (declarative Wii U scene/localization/mesh/audio/texture rules)
- clean/code/app.xml, clean/code/cos.xml, clean/meta/meta.xml (clean-room XMLs)
- clean/code/game.rpx (compiled Build 127 v55 Wii U runtime executable)
- clean/content/assets/licenses/FidelityFX-CAS.txt (MIT license notice)
- clean/content/shaders/<all 28 clean-room GX2 .gsh shaders> + clean/native-shaders.json
- Version-gap fallback assets used ONLY when missing/incomplete in older or SP-only PC copies:
  - clean/content/assets/avatars/mp_avatar_head_{2,3,4}.tga
  - clean/content/localization/*.loc (17 BRLOC1 tables for missing keys/locales)
  - clean/content/resources/default_gambling.json
  - clean/content/ui/font.bmp
  - clean/content/scenes/*.blayout, *.bautoplay, prefabs.json
  - clean/meta/{iconTex,bootTvTex,bootDrcTex}.tga & bootSound.btsnd

Zero personal filesystem paths are ever written into `manifest.json` or `.ppack` entries.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
import zipfile
from pathlib import Path

PACK_DIR = Path(__file__).resolve().parent
LOCAL_SHADER_DIR = PACK_DIR / "shaders"
FALLBACK_TITLE_DIR = Path(
    "/Users/nikitasyzdykov/Kraken Disk/Downloads/openbr-wiiu-work/build/title/OpenBuckshotRoulette_WiiU"
)

TITLE_ID = "000500001337B001"
TITLE_VERSION = 55
PRODUCT_CODE = "WUP-P-OBR0"
PUBLISHER = "Parhelio Homebrew"
LONG_NAME = "Buckshot Roulette"
SHORT_NAME = "Buckshot Roulette"


def clean_app_xml() -> bytes:
    xml = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<app type="complex" access="777">\n'
        '  <version type="unsignedInt" length="4">16</version>\n'
        '  <os_version type="hexBinary" length="8">000500101000400A</os_version>\n'
        f'  <title_id type="hexBinary" length="8">{TITLE_ID}</title_id>\n'
        f'  <title_version type="hexBinary" length="2">{TITLE_VERSION:04X}</title_version>\n'
        '  <sdk_version type="unsignedInt" length="4">21301</sdk_version>\n'
        '  <app_type type="hexBinary" length="4">80000000</app_type>\n'
        '  <group_id type="hexBinary" length="4">00010000</group_id>\n'
        f'  <os_mask type="hexBinary" length="32">{"0" * 64}</os_mask>\n'
        '  <common_id type="hexBinary" length="8">0000000000000000</common_id>\n'
        '</app>\n'
    )
    return xml.encode("utf-8")


def clean_cos_xml() -> bytes:
    perms = [
        (1, "000000000000FF00"),
        (3, "0000000000000007"),
        (9, "FFFFFFFFFFFFFFFF"),
        (12, "0000000000000001"),
        (11, "0000000030BB3001"),
        (13, "0000000000000011"),
        (14, "0000000000004000"),
        (15, "0000000000000003"),
        (16, "0000000000000003"),
        (17, "0000000000000001"),
        (18, "0000000000000001"),
        (19, "0000000000000001"),
        (20, "0000000000000003"),
        (21, "0000000000000001"),
        (22, "0000000000000001"),
    ]
    perm_lines = "\n".join(
        f'    <p{idx} type="complex"><group type="unsignedInt" length="4">{grp}</group><mask type="hexBinary" length="8">{mask}</mask></p{idx}>'
        for idx, (grp, mask) in enumerate(perms)
    )
    xml = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<app type="complex" access="777">\n'
        '  <version type="unsignedInt" length="4">20</version>\n'
        '  <cmdFlags type="unsignedInt" length="4">0</cmdFlags>\n'
        '  <argstr type="string" length="4096">game.rpx</argstr>\n'
        '  <avail_size type="hexBinary" length="4">00000000</avail_size>\n'
        '  <codegen_size type="hexBinary" length="4">00000000</codegen_size>\n'
        '  <codegen_core type="hexBinary" length="4">00000001</codegen_core>\n'
        '  <max_size type="hexBinary" length="4">80000000</max_size>\n'
        '  <max_codesize type="hexBinary" length="4">0e000000</max_codesize>\n'
        '  <overlay_arena type="hexBinary" length="4">00000000</overlay_arena>\n'
        '  <permissions type="complex">\n'
        f'{perm_lines}\n'
        '  </permissions>\n'
        '  <default_stack0_size type="hexBinary" length="4">00000000</default_stack0_size>\n'
        '  <default_stack1_size type="hexBinary" length="4">00000000</default_stack1_size>\n'
        '  <default_stack2_size type="hexBinary" length="4">00000000</default_stack2_size>\n'
        '  <default_redzone0_size type="hexBinary" length="4">00000000</default_redzone0_size>\n'
        '  <default_redzone1_size type="hexBinary" length="4">00000000</default_redzone1_size>\n'
        '  <default_redzone2_size type="hexBinary" length="4">00000000</default_redzone2_size>\n'
        '  <exception_stack0_size type="hexBinary" length="4">00001000</exception_stack0_size>\n'
        '  <exception_stack1_size type="hexBinary" length="4">00001000</exception_stack1_size>\n'
        '  <exception_stack2_size type="hexBinary" length="4">00001000</exception_stack2_size>\n'
        '  <num_codearea_heap_blocks type="unsignedInt" length="4">0</num_codearea_heap_blocks>\n'
        '  <num_workarea_heap_blocks type="unsignedInt" length="4">0</num_workarea_heap_blocks>\n'
        '</app>\n'
    )
    return xml.encode("utf-8")


def clean_meta_xml() -> bytes:
    langs = ("ja", "en", "fr", "de", "it", "es", "zhs", "ko", "nl", "pt", "ru", "zht")
    lines = [
        '<?xml version="1.0" encoding="utf-8"?>',
        '<menu type="complex" access="777">',
        '  <version type="unsignedInt" length="4">33</version>',
        f'  <product_code type="string" length="32">{PRODUCT_CODE}</product_code>',
        '  <content_platform type="string" length="32">WUP</content_platform>',
        '  <company_code type="string" length="8">0001</company_code>',
        '  <mastering_date type="string" length="32"/>',
        '  <logo_type type="unsignedInt" length="4">0</logo_type>',
        '  <app_launch_type type="hexBinary" length="4">00000000</app_launch_type>',
        '  <invisible_flag type="hexBinary" length="4">00000000</invisible_flag>',
        '  <no_managed_flag type="hexBinary" length="4">00000000</no_managed_flag>',
        '  <no_event_log type="hexBinary" length="4">00000002</no_event_log>',
        '  <no_icon_database type="hexBinary" length="4">00000000</no_icon_database>',
        '  <launching_flag type="hexBinary" length="4">00000004</launching_flag>',
        '  <install_flag type="hexBinary" length="4">00000000</install_flag>',
        '  <closing_msg type="unsignedInt" length="4">0</closing_msg>',
        f'  <title_version type="unsignedInt" length="4">{TITLE_VERSION}</title_version>',
        f'  <title_id type="hexBinary" length="8">{TITLE_ID}</title_id>',
        '  <group_id type="hexBinary" length="4">00010000</group_id>',
        '  <boss_id type="hexBinary" length="8">0000000000000000</boss_id>',
        '  <os_version type="hexBinary" length="8">000500101000400A</os_version>',
        '  <app_size type="hexBinary" length="8">0000000000000000</app_size>',
        '  <common_save_size type="hexBinary" length="8">0000000000800000</common_save_size>',
        '  <account_save_size type="hexBinary" length="8">0000000000800000</account_save_size>',
        '  <common_boss_size type="hexBinary" length="8">0000000000000000</common_boss_size>',
        '  <account_boss_size type="hexBinary" length="8">0000000000000000</account_boss_size>',
        '  <save_no_rollback type="unsignedInt" length="4">0</save_no_rollback>',
        '  <join_game_id type="hexBinary" length="4">00000000</join_game_id>',
        '  <join_game_mode_mask type="hexBinary" length="8">0000000000000000</join_game_mode_mask>',
        '  <bg_daemon_enable type="unsignedInt" length="4">1</bg_daemon_enable>',
        '  <olv_accesskey type="unsignedInt" length="4">0</olv_accesskey>',
        '  <wood_tin type="unsignedInt" length="4">0</wood_tin>',
        '  <e_manual type="unsignedInt" length="4">0</e_manual>',
        '  <e_manual_version type="unsignedInt" length="4">0</e_manual_version>',
        '  <region type="hexBinary" length="4">FFFFFFFF</region>',
        '  <drc_use type="unsignedInt" length="4">1</drc_use>',
        '  <network_use type="unsignedInt" length="4">0</network_use>',
        '  <online_account_use type="unsignedInt" length="4">0</online_account_use>',
        '  <direct_boot type="unsignedInt" length="4">0</direct_boot>',
        '  <reserved_flag0 type="hexBinary" length="4">00000000</reserved_flag0>',
        '  <reserved_flag6 type="hexBinary" length="4">00000003</reserved_flag6>',
        '  <ext_dev_nunchaku type="unsignedInt" length="4">0</ext_dev_nunchaku>',
        '  <ext_dev_classic type="unsignedInt" length="4">0</ext_dev_classic>',
        '  <ext_dev_urcc type="unsignedInt" length="4">1</ext_dev_urcc>',
        '  <ext_dev_board type="unsignedInt" length="4">0</ext_dev_board>',
        '  <ext_dev_usb_keyboard type="unsignedInt" length="4">0</ext_dev_usb_keyboard>',
        '  <ext_dev_etc type="unsignedInt" length="4">0</ext_dev_etc>',
        '  <ext_dev_etc_name type="string" length="512"/>',
        '  <add_on_unique_id0 type="hexBinary" length="4">00000000</add_on_unique_id0>',
    ]
    for lang in langs:
        lines.append(f'  <longname_{lang} type="string" length="512">{LONG_NAME}</longname_{lang}>')
        lines.append(f'  <shortname_{lang} type="string" length="256">{SHORT_NAME}</shortname_{lang}>')
        lines.append(f'  <publisher_{lang} type="string" length="256">{PUBLISHER}</publisher_{lang}>')
    lines.append("</menu>")
    return ("\n".join(lines) + "\n").encode("utf-8")


def write_deterministic_zip_entry(zf: zipfile.ZipFile, name: str, data: bytes) -> None:
    zi = zipfile.ZipInfo(filename=name, date_time=(2026, 12, 7, 0, 0, 0))
    zi.compress_type = zipfile.ZIP_DEFLATED
    zi.external_attr = 0o644 << 16
    zf.writestr(zi, data, compresslevel=9)


def resolve_title_dir(cli_arg: str | None) -> Path:
    if cli_arg:
        p = Path(cli_arg).expanduser().resolve()
        if not p.is_dir():
            raise SystemExit(f"Error: --title-dir does not exist: {p}")
        return p
    env_val = os.environ.get("BUCKSHOT_TITLE_DIR", "").strip()
    if env_val:
        p = Path(env_val).expanduser().resolve()
        if not p.is_dir():
            raise SystemExit(f"Error: BUCKSHOT_TITLE_DIR does not exist: {p}")
        return p
    if FALLBACK_TITLE_DIR.is_dir():
        return FALLBACK_TITLE_DIR
    raise SystemExit(
        "Error: Could not locate OpenBuckshotRoulette_WiiU build title directory. "
        "Pass --title-dir <path> or set BUCKSHOT_TITLE_DIR."
    )


def validate_wiiu_rpx(data: bytes, label: str) -> None:
    if len(data) < 52 or data[:4] != b"\x7fELF":
        raise ValueError(f"{label}: missing ELF magic")
    if data[5] != 2:
        raise ValueError(f"{label}: expected big-endian ELF (e_ident[5]==2), got {data[5]}")
    e_type, e_machine = struct.unpack(">HH", data[16:20])
    if e_machine != 0x0014 and e_type != 0xFE01:
        raise ValueError(
            f"{label}: not a Wii U PowerPC RPX (e_type=0x{e_type:04X}, e_machine=0x{e_machine:04X})"
        )


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Build buckshot-wiiu-clean-v55.ppack for Parhelio BYOA."
    )
    parser.add_argument(
        "--title-dir",
        default=None,
        help="Path to Build 127 v55 OpenBuckshotRoulette_WiiU title directory (or set BUCKSHOT_TITLE_DIR).",
    )
    args = parser.parse_args()
    title_dir = resolve_title_dir(args.title_dir)

    overrides_path = PACK_DIR / "wiiu_overrides.json"
    overrides_bytes = overrides_path.read_bytes()
    overrides = json.loads(overrides_bytes.decode("utf-8"))

    shader_dir = title_dir / "content/shaders"
    native_manifest_raw = json.loads((shader_dir / "native-shaders.json").read_text("utf-8"))

    rpx_path = title_dir / "code/game.rpx"
    assert rpx_path.is_file(), f"Missing Wii U runtime binary: {rpx_path}"
    rpx_bytes = rpx_path.read_bytes()
    validate_wiiu_rpx(rpx_bytes, "code/game.rpx")
    rpx_sha256 = hashlib.sha256(rpx_bytes).hexdigest()

    clean_files: dict[str, bytes] = {
        "wiiu_overrides.json": overrides_bytes,
        "clean/code/app.xml": clean_app_xml(),
        "clean/code/cos.xml": clean_cos_xml(),
        "clean/code/game.rpx": rpx_bytes,
        "clean/meta/meta.xml": clean_meta_xml(),
    }

    cas_license = title_dir / "content/assets/licenses/FidelityFX-CAS.txt"
    clean_files["clean/content/assets/licenses/FidelityFX-CAS.txt"] = cas_license.read_bytes()

    clean_shader_manifest = {"format": 1, "uniform_mode": "block", "shaders": {}}
    operations = [
        {"op": "overlay_clean", "pack_entry": "clean/code/app.xml", "output_path": "code/app.xml"},
        {"op": "overlay_clean", "pack_entry": "clean/code/cos.xml", "output_path": "code/cos.xml"},
        {"op": "overlay_clean", "pack_entry": "clean/code/game.rpx", "output_path": "code/game.rpx"},
        {"op": "overlay_clean", "pack_entry": "clean/meta/meta.xml", "output_path": "meta/meta.xml"},
        {
            "op": "overlay_clean",
            "pack_entry": "clean/content/assets/licenses/FidelityFX-CAS.txt",
            "output_path": "content/assets/licenses/FidelityFX-CAS.txt",
        },
    ]

    replaced = set(overrides.get("cleanRoomReplacedShaders", []))
    for gsh_name in overrides["cleanShaders"]:
        if gsh_name in replaced:
            src = LOCAL_SHADER_DIR / gsh_name
            assert src.is_file(), f"Missing clean-room compiled shader {src}"
        else:
            src = shader_dir / gsh_name
        payload = src.read_bytes()
        assert payload[:4] == b"Gfx2", f"Invalid GFD header in {gsh_name}"
        pack_entry = f"clean/content/shaders/{gsh_name}"
        clean_files[pack_entry] = payload
        operations.append(
            {
                "op": "overlay_clean",
                "pack_entry": pack_entry,
                "output_path": f"content/shaders/{gsh_name}",
            }
        )
        if gsh_name.startswith("native-") and gsh_name.endswith(".gsh"):
            short_key = gsh_name[len("native-") : -len(".gsh")]
            if gsh_name in replaced:
                vs_name = "sky.vert" if short_key == "procedural-sky" else "post.vert"
                src_text = (LOCAL_SHADER_DIR / vs_name).read_text("utf-8") + "\0" + (LOCAL_SHADER_DIR / f"{short_key}.frag").read_text("utf-8")
                clean_shader_manifest["shaders"][short_key] = {
                    "source_sha256": hashlib.sha256(src_text.encode("utf-8")).hexdigest(),
                    "sha256": hashlib.sha256(payload).hexdigest(),
                    "bytes": len(payload),
                    "clean_room_rewrite": True,
                }
            elif short_key in native_manifest_raw["shaders"]:
                clean_shader_manifest["shaders"][short_key] = native_manifest_raw["shaders"][short_key]

    clean_shader_manifest_bytes = (json.dumps(clean_shader_manifest, indent=2) + "\n").encode("utf-8")
    clean_files["clean/content/shaders/clean-shaders.json"] = clean_shader_manifest_bytes
    clean_files["clean/content/shaders/native-shaders.json"] = clean_shader_manifest_bytes
    operations.append(
        {
            "op": "overlay_clean",
            "pack_entry": "clean/content/shaders/clean-shaders.json",
            "output_path": "content/shaders/clean-shaders.json",
        }
    )
    operations.append(
        {
            "op": "overlay_clean",
            "pack_entry": "clean/content/shaders/native-shaders.json",
            "output_path": "content/shaders/native-shaders.json",
        }
    )

    # Version-gap fallback assets (kept out of `operations` so user PC assets always win first,
    # and BuckshotBuilder selectively falls back / merges anything missing in older or SP-only copies).
    avatar_count = 0
    for idx in (2, 3, 4):
        av_src = title_dir / f"content/assets/avatars/mp_avatar_head_{idx}.tga"
        if av_src.is_file():
            clean_files[f"clean/content/assets/avatars/mp_avatar_head_{idx}.tga"] = av_src.read_bytes()
            avatar_count += 1

    loc_count = 0
    loc_dir = title_dir / "content/localization"
    if loc_dir.is_dir():
        for loc_src in sorted(loc_dir.glob("*.loc"), key=lambda p: p.name):
            loc_bytes = loc_src.read_bytes()
            assert loc_bytes[:6] == b"BRLOC1", f"Invalid BRLOC1 magic in {loc_src.name}"
            clean_files[f"clean/content/localization/{loc_src.name}"] = loc_bytes
            loc_count += 1

    resources_count = 0
    gambling_src = title_dir / "content/resources/default_gambling.json"
    if gambling_src.is_file():
        gambling_bytes = gambling_src.read_bytes()
        json.loads(gambling_bytes.decode("utf-8"))
        clean_files["clean/content/resources/default_gambling.json"] = gambling_bytes
        resources_count += 1

    ui_count = 0
    font_bmp_src = title_dir / "content/ui/font.bmp"
    if font_bmp_src.is_file():
        font_bmp_bytes = font_bmp_src.read_bytes()
        assert font_bmp_bytes[:2] == b"BM", "Invalid BMP header in content/ui/font.bmp"
        clean_files["clean/content/ui/font.bmp"] = font_bmp_bytes
        ui_count += 1

    scene_count = 0
    scenes_dir = title_dir / "content/scenes"
    if scenes_dir.is_dir():
        for sc_src in sorted(scenes_dir.iterdir(), key=lambda p: p.name):
            if not sc_src.is_file():
                continue
            if sc_src.suffix == ".blayout":
                sc_bytes = sc_src.read_bytes()
                assert sc_bytes[:4] == b"OBL1", f"Invalid OBL1 magic in {sc_src.name}"
                clean_files[f"clean/content/scenes/{sc_src.name}"] = sc_bytes
                scene_count += 1
            elif sc_src.suffix == ".bautoplay":
                sc_bytes = sc_src.read_bytes()
                assert sc_bytes[:4] == b"OBA1", f"Invalid OBA1 magic in {sc_src.name}"
                clean_files[f"clean/content/scenes/{sc_src.name}"] = sc_bytes
                scene_count += 1
            elif sc_src.name == "prefabs.json":
                sc_bytes = sc_src.read_bytes()
                json.loads(sc_bytes.decode("utf-8"))
                clean_files["clean/content/scenes/prefabs.json"] = sc_bytes
                scene_count += 1

    meta_fallback_count = 0
    for meta_name in ("iconTex.tga", "bootTvTex.tga", "bootDrcTex.tga", "bootSound.btsnd"):
        m_src = title_dir / "meta" / meta_name
        if m_src.is_file():
            clean_files[f"clean/meta/{meta_name}"] = m_src.read_bytes()
            meta_fallback_count += 1

    manifest = {
        "schemaVersion": 1,
        "gameId": "buckshot-roulette",
        "portVersion": "Build 127 v55",
        "description": (
            "Buckshot Roulette Wii U BYOA runtime & overlay pack: compiled Wii U game.rpx, "
            "all 28 clean-room GX2 shaders, clean XML templates, declarative override rules, "
            "and version-gap fallback assets for SP-only / older PC copies."
        ),
        "requiredSources": [],
        "operations": operations,
        "expectedOutputs": [],
        "extra": {
            "cleanRoomOnly": False,
            "cleanShaderCount": len(overrides["cleanShaders"]),
            "cleanRoomReplacedShaderCount": len(replaced),
            "excludedDerivedShaderCount": len(overrides["excludedDerivedShaders"]),
            "rpxStatus": "bundled_runtime",
            "rpxEntry": "clean/code/game.rpx",
            "rpxBytes": len(rpx_bytes),
            "rpxSha256": rpx_sha256,
            "fallbackCounts": {
                "avatars": avatar_count,
                "localization": loc_count,
                "resources": resources_count,
                "ui": ui_count,
                "scenes": scene_count,
                "meta": meta_fallback_count,
            },
            "titleId": TITLE_ID,
            "titleVersion": TITLE_VERSION,
            "productCode": PRODUCT_CODE,
        },
    }
    manifest_bytes = (json.dumps(manifest, indent=2) + "\n").encode("utf-8")

    out_path = PACK_DIR / "buckshot-wiiu-clean-v55.ppack"
    with zipfile.ZipFile(out_path, "w") as zf:
        write_deterministic_zip_entry(zf, "manifest.json", manifest_bytes)
        for name in sorted(clean_files.keys()):
            write_deterministic_zip_entry(zf, name, clean_files[name])

    digest = hashlib.sha256(out_path.read_bytes()).hexdigest()
    (PACK_DIR / "buckshot-wiiu-clean-v55.ppack.sha256").write_text(
        f"{digest}  buckshot-wiiu-clean-v55.ppack\n", encoding="utf-8"
    )
    print(f"Built {out_path.name}: {out_path.stat().st_size:,} bytes, {len(clean_files) + 1} entries")
    print(f"RPX: {len(rpx_bytes):,} bytes, SHA-256: {rpx_sha256}")
    print(
        f"Fallbacks: avatars={avatar_count}, loc={loc_count}, resources={resources_count}, "
        f"ui={ui_count}, scenes={scene_count}, meta={meta_fallback_count}"
    )
    print(f"SHA-256: {digest}")


if __name__ == "__main__":
    main()
