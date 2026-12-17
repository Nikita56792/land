#!/usr/bin/env python3
"""Build the 100% clean-room Buckshot Roulette Wii U BYOA .ppack archive.

Includes ONLY verified clean-room Wii U port artifacts:
- manifest.json (Parhelio PatchPackManifest v1)
- wiiu_overrides.json (declarative Wii U scene/localization/mesh/audio/texture rules)
- clean/code/app.xml, clean/code/cos.xml, clean/meta/meta.xml (clean-room XMLs)
- clean/content/assets/licenses/FidelityFX-CAS.txt (MIT license notice)
- clean/content/shaders/<all 28 clean-room GX2 .gsh shaders: 22 original + 6 clean-room GLSL replacements> + clean-shaders.json

Contains ZERO copyrighted Mike Klubnika assets, ZERO transpiled game RPX,
ZERO copyrighted PC .gdshader derivatives, and ZERO third-party donor packaging files.
"""

from __future__ import annotations

import hashlib
import json
import re
import struct
import zipfile
from pathlib import Path

PACK_DIR = Path(__file__).resolve().parent
LOCAL_SHADER_DIR = PACK_DIR / "shaders"
TITLE_DIR = Path(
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


def main() -> None:
    overrides_path = PACK_DIR / "wiiu_overrides.json"
    overrides_bytes = overrides_path.read_bytes()
    overrides = json.loads(overrides_bytes.decode("utf-8"))

    shader_dir = TITLE_DIR / "content/shaders"
    native_manifest_raw = json.loads((shader_dir / "native-shaders.json").read_text("utf-8"))

    clean_files: dict[str, bytes] = {
        "wiiu_overrides.json": overrides_bytes,
        "clean/code/app.xml": clean_app_xml(),
        "clean/code/cos.xml": clean_cos_xml(),
        "clean/meta/meta.xml": clean_meta_xml(),
    }

    cas_license = TITLE_DIR / "content/assets/licenses/FidelityFX-CAS.txt"
    clean_files["clean/content/assets/licenses/FidelityFX-CAS.txt"] = cas_license.read_bytes()

    clean_shader_manifest = {"format": 1, "uniform_mode": "block", "shaders": {}}
    operations = [
        {"op": "overlay_clean", "pack_entry": "clean/code/app.xml", "output_path": "code/app.xml"},
        {"op": "overlay_clean", "pack_entry": "clean/code/cos.xml", "output_path": "code/cos.xml"},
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

    manifest = {
        "schemaVersion": 1,
        "gameId": "buckshot-roulette",
        "portVersion": "Build 127 v55 (clean-room overlay)",
        "description": (
            "100% clean-room Wii U shaders (all 28 GFD pairs: 22 original + 6 clean-room GLSL replacements), "
            "clean XML templates, and declarative Wii U BYOA override rules. Zero Mike Klubnika assets or transpiled RPX."
        ),
        "requiredSources": [],
        "operations": operations,
        "expectedOutputs": [],
        "extra": {
            "cleanRoomOnly": True,
            "cleanShaderCount": len(overrides["cleanShaders"]),
            "cleanRoomReplacedShaderCount": len(replaced),
            "excludedDerivedShaderCount": len(overrides["excludedDerivedShaders"]),
            "rpxStatus": "blocked_pending_clean_room_vm_or_user_local_rpx",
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
    print(f"SHA-256: {digest}")


if __name__ == "__main__":
    main()
