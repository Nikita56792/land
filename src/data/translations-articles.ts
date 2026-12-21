import type { NonRuLocale } from "./translations-ports";

export interface ArticleLocaleData {
  title: string;
  intro: string;
  sections: { heading: string; body: string }[];
  changelog?: string[];
}

export const ARTICLE_TRANSLATIONS: Record<
  NonRuLocale,
  Record<string, ArticleLocaleData>
> = {
  en: {
    "slime-rancher-v46": {
      title:
        "Slime Rancher v46 & Parhelio Launcher 1.5.3 — boot NaN hang & loading logo fix",
      intro:
        "Slime Rancher v46 (output WUP package: 962,473,700 B / 917.9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94) is available alongside Parhelio Launcher 1.5.3 and all four Standalone Wii U Builders 1.5.3.",
      sections: [
        {
          heading: "Fixed intermittent infinite boot hang after Monomi Park logo on retail Wii U",
          body: "In v45, retail Wii U consoles could intermittently hang indefinitely right after the Monomi Park logo: setting splashFadeInWaitTime = 0.0f produced 0/0 = NaN inside CompanyLogoScene::Update() State 5 whenever Time.deltaTime == 0, trapping the transition state machine. Build v46 eliminates the zero-division NaN hazard.",
        },
        {
          heading: "Restored loading-screen Slime Rancher logo and v1.5.3 builders",
          body: "Synchronous MainMenu loading in StandaloneStart previously began before the loading-screen logo frame reached display scanout, leaving the Slime Rancher title logo missing during startup. Build v46 waits 3 VSync-paced frames in StandaloneStart before starting the synchronous MainMenu load. Parhelio Launcher and all 4 standalone builders (ACNH, Minecraft, Buckshot Roulette, and Slime Rancher) are updated to v1.5.3 with Slime Rancher v46 checksums and metadata while preserving every v1.5.2 fix.",
        },
      ],
      changelog: [
        "Slime Rancher v46 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip: 962,473,700 B / 917.9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Fixed intermittent infinite boot hang after Monomi Park logo on real Wii U (splashFadeInWaitTime = 0.0f causing 0/0 = NaN in CompanyLogoScene::Update() State 5 when Time.deltaTime == 0)",
        "Fixed missing 'Slime Rancher' logo on the loading screen by waiting 3 VSync-paced frames in StandaloneStart before synchronous MainMenu load",
        "Updated Parhelio Launcher 1.5.3 and all 4 standalone Wii U builders 1.5.3 (macOS arm64.dmg, Windows x64.exe, Linux x64.AppImage & x64.deb) with Slime Rancher v46 checksums/metadata (preserving all v1.5.2 fixes)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave W.10.5-safe release: 18.7–21.8 FPS on retail Wii U",
      intro:
        "Animal Crossing: New Horizons Wave W.10.5-safe is available for local building from your own Switch v1.0.0 copy (via ACNH Wii U Builder 1.5.3 or Parhelio Launcher 1.5.3). Built on the W.9 core plus W.10.2-safe, W.10.3-safe, and W.10.4-safe opening/SaveMgr/audio stability fixes, it runs at 18.7–21.8 FPS on retail Wii U hardware.",
      sections: [
        {
          heading: "Retail Wii U performance, 13 Cafe OS modules, and 2,278 C HLEs",
          body: "On physical Wii U hardware the build averages 18.70 FPS outdoors (up to 20.55 FPS), 21.75 FPS indoors/tent, and 21.10 FPS on the title screen with 23 MiB free MEM2. Switch v1.0.0 code is statically recompiled into 13 Cafe OS modules (149,716 functions) with 3-core Espresso SMP and 2,278 unique native C HLEs (0-ULP Unicorn-verified, 5,655+ Paired-Singles SIMD instructions). The reusable static recompilation toolkit has been split into the separate switch-wiiu-recomp repository.",
        },
        {
          heading: "7,459 GX2 shaders, 576p output, audio, and 3 WRFX v2 paks",
          body: "The Latte GPU pipeline runs 7,459 compiled GX2 shaders with Direct 576p HW Scanout. Async saves complete in 0.33–0.43 s, all 582/582 .bars audio archives run on hardware IMA-ADPCM (stale=0), and all 66,793 RomFS files are packed into 3 WRFX v2 .pak archives (3,352.8 MiB).",
        },
      ],
      changelog: [
        "Wave W.10.5-safe local WUP build (BYOA): W.9 core + W.10.2-safe + W.10.3-safe tent-exit UI fix + W.10.4-safe opening, SaveMgr, and audio stability fixes",
        "Retail Wii U performance: 18.70 FPS avg outdoors (up to 20.55 FPS), 21.75 FPS indoors/tent, 21.10 FPS title screen, 23 MiB free MEM2",
        "13 Cafe OS modules (149,716 functions), 3-core SMP, 2,278 unique C HLEs (0-ULP Unicorn, 5,655+ Paired-Singles SIMD); toolkit split into switch-wiiu-recomp",
        "7,459 GX2 shaders, Direct 576p HW Scanout; async save 0.33–0.43 s, 582/582 .bars IMA-ADPCM (stale=0), 66,793 files in 3 WRFX v2 paks (3,352.8 MiB)",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin (Wave 11–13) — native Windows 11 ARM64 on M4 & M2: 3D GPU, NPU, EL2 hardening, and FEAT_NV2",
      intro:
        "As of December 16, 2026 (commit f107c09), AsiWin is live-verified booting native Windows 11 ARM64 on Apple M4 (Mac16,13 / T8132) and Apple M2 (Mac14,2 / T8112), reaching a 14.5 s cold boot on a quiet RELEASE UEFI build with 0 Device Manager errors. There is no downloadable installer yet; the stack is published as an open-source MIT repository.",
      sections: [
        {
          heading: "Wave 11 on M4: AppleAgxWddm 3D graphics, NPU, and peripherals",
          body: "Wave 11 completes the core GPU and peripheral stack on physical Apple M4 (Mac16,13 / T8132). 3D graphics run on AppleAgxWddm 0.1.895.14 with Vulkan 1.4 Honeykrisp, native AuroraD3D11 and AuroraD3D12 (ARM64X), DirectScanout/MPO3, 66× faster GPU command submission, and Pure-UMA VRAM tuning. Peripheral bring-up covers the MCDM NPU driver AppleAne 2.0.7.2 (38 TOPS), live full-color HD/12MP camera capture (AppleIsp 1.0.0.22), AOP 3-mic capture (AppleAudio 1.0.0.33), FPWM1 keyboard backlight control (AppleInput 1.0.0.19 + AsiKbdBacklight), and CPPC v3 frequency scaling with clean PMU power-off (ApplePower 1.0.0.27).",
        },
        {
          heading: "Wave 12–13: EL2 security hardening and live FEAT_NV2 nested virtualization",
          body: "Wave 12 hardens the EL2 hypervisor boundary with an ANS2 LBA-firewall isolating macOS APFS, Recovery, and GPT partitions from guest Windows, a 64 MiB AEAD Vault, DART DMA lockdown and 16 KiB W^X enforcement, fTPM 2.0 with Secure Boot and Authenticated NVRAM, a RAMOOPS crash blackbox, and Ed25519-signed A/B rollback. In Wave 13, the Apple M4 FEAT_NV2 nested virtualization engine live-booted on hardware to support Hyper-V and WSL2.",
        },
        {
          heading: "Open-source MIT repository and remaining gaps",
          body: "No public installer download is available yet—development is tracked directly in the open-source MIT repository at github.com/Nikita56792/asiwin. Remaining gaps include official WHQL driver signing required by kernel anti-cheats and HVCI, external DisplayPort/USB4 video output, and hardware bring-up for Apple M4 Max/Pro and M3 systems.",
        },
      ],
      changelog: [
        "Dec 16 snapshot (f107c09): live-verified native Windows 11 ARM64 on Apple M4 (Mac16,13 / T8132) and M2 (Mac14,2 / T8112) — 14.5 s quiet RELEASE UEFI cold boot, 0 Device Manager errors",
        "Wave 11 (M4 GPU & NPU): 3D AppleAgxWddm 0.1.895.14, Vulkan 1.4 Honeykrisp, native AuroraD3D11 & AuroraD3D12 ARM64X, DirectScanout/MPO3, 66× faster GPU submit, Pure-UMA VRAM tuning, MCDM NPU AppleAne 2.0.7.2 (38 TOPS)",
        "Wave 11 (peripherals & power): live full-color HD/12MP camera (AppleIsp 1.0.0.22), AOP 3-mic capture (AppleAudio 1.0.0.33), FPWM1 keyboard backlight (AppleInput 1.0.0.19 + AsiKbdBacklight), CPPC v3 scaling & clean PMU power-off (ApplePower 1.0.0.27)",
        "Wave 12 (EL2 security): ANS2 LBA-firewall isolating macOS APFS/Recovery/GPT, 64 MiB AEAD Vault, DART DMA lockdown & 16 KiB W^X, fTPM 2.0 + Secure Boot + Auth NVRAM, RAMOOPS blackbox, Ed25519 A/B rollback",
        "Wave 13 & current status: live-booted Apple M4 FEAT_NV2 nested virtualization engine for Hyper-V/WSL2; no installer download yet — open-source MIT repo at github.com/Nikita56792/asiwin; remaining gaps: WHQL signing (anti-cheats/HVCI), external DP/USB4, M4 Max/Pro & M3 bring-up",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 Open Core & Epidaurus 0.2.0 — kext build 13 (BSD), M4 Max benchmarks, and zero GPL",
      intro:
        "Both native Apple Silicon Mac apps from Parhelio received December updates, including the December 17 Kraken 0.4.0 Open Core transition and a full hardware benchmark pass on a MacBook Pro with M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0 Open Core: kext build 13 (100% BSD), zero GPL, and 6.7 GB/s",
          body: "The December 17 rebuild of Kraken-0.4.0.pkg (10.2 MB / 10,743,471 B, minos 14.0 across kraken, kraken-nfs, and Kraken.app, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4) transitions the release to an Open Core model: kraken-core, the kraken CLI, kraken-nfs, benchmarks, and docs are Apache-2.0; KrakenFS.kext build 13 + mount_krakenfs is 100% BSD (BSD-3-Clause / BSD-2-Clause, clean-room reimplemented fuse_locking.c and fuse_nodehash.{h,c} over public macOS KPIs, zero APSL-2.0 and zero libfuse); and the Kraken.app desktop GUI (menu-bar app, Disk Map, Free Up Space, Finder Service, Preferences, Setup Wizard) plus installer are proprietary (LICENSE-COMMERCIAL.txt alongside LICENSE, NOTICE, and THIRD_PARTY_NOTICES.txt; free official binary builds for personal use via Parhelio). The third-party stack is 100% permissive (zero GPL/LGPL/AGPL/APSL): lossless JPEG → JPEG XL now uses libjxl 0.13.0 via jxl-codec-sys (BSD-3-Clause + Google Patents Grant, replacing GPL jpegxl-sys), and the legacy fuse/ (macFUSE/LGPL) prototype has been removed. Verification covers 303 automated tests (0 failures), 79/79 crash/full-disk scenarios, and 246/246 KPI checks. On M4 Max, single-thread cold reads hit 6.4–6.7 GB/s over the kext (STATFS 0.08–0.17 ms) and 3.7–4.7 GB/s over NFS with FastUnpack (2 GiB LRU), while APFS Fast Compress (LZBITMAP) reaches up to 14.0 GB/s multi-threaded. Across 85 days of live production dogfooding (logs through Dec 10 on build 12), 469.17 GB compacted to 180.73 GB (2.60× across 2,207,970 files: Office 4.41×, HEVC/ZIP 1.00–1.05×) with 0 lost/corrupted files and 0 errors on a full scrub of 3,928,136 chunks.",
        },
        {
          heading: "Epidaurus 0.2.0: Metal Dolby Vision Profile 5, zero-GPL FFmpeg 9.0.2, and M4 Max benchmarks",
          body: "The portable Epidaurus-0.2.0.dmg shrank to 26.9 MB (28,236,673 B, ~18.2K LOC, 103/103 tests PASS) with a clean LGPL-3.0-or-later FFmpeg 9.0.2 build (96 permissive/LGPL dylibs, 0 GPL dylibs). It adds Dolby Vision Profile 5 (IPTPQc2 → LMS → BT.2020 PQ via a custom Metal GPU compute shader with per-frame AVDOVIMetadata RPU reshaping) alongside Profiles 8.x/7, HDR10, HDR10+, and HLG. On M4 Max it decodes 4K 10-bit HEVC HDR10 at 473.8 fps, 4K 10-bit AV1 at 418.1 fps (dav1d SW 216.7 fps), and 4K60 VVC at 167 fps, with 0.0 ms A/V drift, 4 ms CoreAudio latency, 1–4 ms core seek, and 16-object TrueHD Atmos → Apple HRTF HQ / 7.1.4 + 3D DSP (12 obj) + HTDemucs 6-stem AI (14 obj, ~7.3× real-time).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (Dec 17, 10.2 MB / 10,743,471 B, minos 14.0, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4): Open Core model — core/CLI/NFS (Apache-2.0), KrakenFS.kext build 13 (100% BSD), proprietary Kraken.app GUI (LICENSE-COMMERCIAL.txt; free official builds for personal use)",
        "100% permissive stack (zero GPL/LGPL/AGPL/APSL): clean-room fuse_locking.c and fuse_nodehash.{h,c} over public macOS KPIs (zero APSL/libfuse), libjxl 0.13.0 via jxl-codec-sys (BSD-3-Clause replacing GPL jpegxl-sys), legacy fuse/ (macFUSE/LGPL) prototype removed",
        "Verification & M4 Max: 303 automated tests (0 failures), 79/79 crash/full-disk scenarios, 246/246 KPI checks; kext cold read 6.4–6.7 GB/s (STATFS 0.08–0.17 ms), NFS + FastUnpack 2 GiB LRU 3.7–4.7 GB/s, APFS Fast Compress LZBITMAP up to 14.0 GB/s",
        "85 days Kraken production run (logs through Dec 10 on build 12): 469.17 → 180.73 GB (2.60×, 2,207,970 files, Office 4.41×, HEVC/ZIP 1.00–1.05×), 0 lost/corrupted files and 0 scrub errors across 3,928,136 chunks",
        "Epidaurus-0.2.0.dmg (26.9 MB / 28,236,673 B, ~18.2K LOC, 103/103 tests, LGPL FFmpeg 9.0.2 with 0 GPL dylibs): Dolby Vision Profile 5 (Metal IPTPQc2), 4K HEVC 473.8 fps, 4K AV1 418.1 fps (dav1d 216.7 fps), 4K60 VVC 167 fps, 0.0 ms A/V drift, 4 ms CoreAudio, 1–4 ms core seek, 16-obj Atmos + HTDemucs (~7.3×)",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55): Wii Remote speaker, rumble, and skinning optimization",
      intro:
        "Build 127 / title_version 55 is available for local building from your PC copy into both Aroma .wuhb and WUP Installer formats, with 472 verified files and a 3.96 MiB (4,156,605 B) game.rpx executable.",
      sections: [
        {
          heading: "Wii Remote speaker, 3-tier rumble, and tighter IR tracking",
          body: "Native Wii Remote speaker playback (wii_remote_speaker.h) encodes 3 kHz 4-bit Yamaha ADPCM via WENCGetEncodeData on Core 2 alongside 327 IMA-ADPCM streams (128.7 MB). Three-tier VPAD/WPAD rumble (BlankShot, LiveShot, PlayerHit) is configurable via a new VIBRATION option localized across all 17 .loc files (247 keys). The Wii Remote IR deadzone has been tightened to 1.2 px for crisper pointer control.",
        },
        {
          heading: "0.00 ms static skinning, TV→DRC VBO reuse, and 1v1 privacy",
          body: "Espresso CPU skinning now tracks Node::localTransformVersion_, eliminating redundant work on static hands (0.00 ms) while reusing the TV VBO during the DRC pass. Local multiplayer on TV + GamePad adds Magnifying Glass shell privacy (inspecting_shell_fp), with a 4-player turn-based mode planned next.",
        },
      ],
      changelog: [
        "Build 127 / v55: game.rpx 4,156,605 B (3.96 MiB), Aroma .wuhb (~303 MB) & WUP Installer (~313 MB) output formats, 472 verified files",
        "Native Wii Remote speaker (wii_remote_speaker.h, 3 kHz 4-bit Yamaha ADPCM via WENCGetEncodeData on Core 2) + 327 IMA-ADPCM streams (128.7 MB)",
        "3-tier VPAD/WPAD rumble (BlankShot / LiveShot / PlayerHit), VIBRATION toggle across all 17 .loc files (247 keys), and 1.2 px IR deadzone",
        "Node::localTransformVersion_ (0.00 ms static hands), TV→DRC VBO reuse, Magnifying Glass 1v1 privacy (inspecting_shell_fp), and planned 4-player turn-based mode",
      ],
    },
    "slime-rancher-v45": {
      title:
        "Slime Rancher — build v45: Safe2ndSaveRAM, OnscreenTV-CAS, and 854×480 map",
      intro:
        "December build v45 is available for local WUP packaging from your PC v1.2.2 copy (22 .app files, 57 FST entries, AES/TMD/H0–H3/FST PASS) with meta/bootSound.btsnd (2.91 MB) and major memory and rendering upgrades.",
      sections: [
        {
          heading: "50,736 Full-AOT methods, 4,184 shaders, and level3 overhaul",
          body: "The release compiles 50,736 / 50,736 Full-AOT Assembly-CSharp methods (54,343 across 4 game DLLs) and 4,184 native GX2 shaders (3,169 PS + 1,015 VS, including a 704 B Luma CAS pass). level3 static batching shrinks draw calls from 26,280 down to 2,988 (-23,292 draw calls and -106,570 dead objects), fixes Ruins/Vaults LOD0 geometry, and pairs with 31.5% WPVS occlusion plus 3-tier deferred audio (97 + 439 + 47 clips).",
        },
        {
          heading: "FastAnimAsyncLoad v45, Safe2ndSaveRAM, 854×480 map, and roadmap",
          body: "Four-stage FastAnimAsyncLoad v45 and Safe2ndSaveRAM remove the artificial Boehm reserve slab for cleaner repeat save loads. Output combines OnscreenTV-CAS (WiiUCasPresentBlit) on TV with a native 854×480 DRC MapUI (7.5–30 Hz) on the GamePad. Heavy areas on retail Wii U can still dip to 20–26 FPS with rare missing textures; an upgrade from PC v1.2.2 to v1.3.0 is planned.",
        },
      ],
      changelog: [
        "Build v45 WUP output (~918 MB, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2.91 MB)",
        "50,736 / 50,736 Full-AOT Assembly-CSharp (54,343 across 4 DLLs), 4,184 GX2 shaders (3,169 PS + 1,015 VS, 704 B Luma CAS)",
        "level3 batching 26,280 → 2,988 (-23,292 draw calls, -106,570 dead objects), Ruins/Vaults LOD0 fix, 31.5% WPVS, 3-tier deferred audio (97 + 439 + 47)",
        "4-stage FastAnimAsyncLoad v45, Safe2ndSaveRAM (no artificial Boehm slab), OnscreenTV-CAS (WiiUCasPresentBlit), native 854×480 DRC MapUI (7.5–30 Hz); PC 1.2.2 → 1.3.0 upgrade planned",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — December v688 build: default SeparateGamePad and background DLC",
      intro:
        "The December C++ reconstruction build v688 (Minecraft.Client.rpx: 8.95 MB / 9,380,635 B from 3,753 .cpp, 3,873 .hpp, and 143 .h via RedHills Clang 19 + LLVM 22 + WUT) can be built locally from your game copy into Aroma .wuhb or WUP Installer format.",
      sections: [
        {
          heading: "SeparateGamePad by default and seamless P2 join from Off-TV",
          body: "New profiles now enable SeparateGamePad out of the box (GameSettings.cpp bit 17/6). Player 2 can drop in seamlessly even when a session started in Off-TV mode: IsDrcPreventingSplitscreen() and ShowGamePadMirrorWhileJoining() transition the GamePad cleanly into its own viewport without restarting the world.",
        },
        {
          heading: "Background DLC preloading, 1080p CAS, and 512 MB save quota",
          body: "Installed DLC mounting now runs asynchronously in CStorage::MountInstalledDLC_thread(), reading 64 KB chunks up to 16 MiB to keep menus responsive. TV output preserves the 1080p AMD CAS pass (sharpness=0.38), backed by the 512 MB nn::save quota (480 MB limit, up to 99 worlds).",
        },
      ],
      changelog: [
        "Minecraft.Client.rpx (8.95 MB / 9,380,635 B, 3,753 .cpp, 3,873 .hpp, 143 .h, RedHills Clang 19 + LLVM 22 + WUT)",
        "Local BYOA output formats: Aroma .wuhb and WUP Installer (built from your v688 copy)",
        "SeparateGamePad enabled by default for new profiles (GameSettings.cpp bit 17/6) and seamless P2 join from Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Async background DLC preloading in CStorage::MountInstalledDLC_thread() (64 KB chunks up to 16 MiB), 1080p AMD CAS (0.38), and 512 MB nn::save quota (480 MB limit, up to 99 worlds)",
      ],
    },
  },

  de: {
    "slime-rancher-v46": {
      title:
        "Slime Rancher v46 & Parhelio Launcher 1.5.3 — Fix für Boot-NaN-Hänger und Ladebildschirm-Logo",
      intro:
        "Slime Rancher v46 (WUP-Ausgabepaket: 962.473.700 B / 917,9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94) erscheint zusammen mit Parhelio Launcher 1.5.3 und allen vier eigenständigen Wii-U-Buildern 1.5.3.",
      sections: [
        {
          heading: "Sporadischer Endlos-Hänger nach dem Monomi-Park-Logo auf echter Wii U behoben",
          body: "In v45 konnte eine echte Wii U nach dem Monomi-Park-Logo sporadisch dauerhaft hängen bleiben: splashFadeInWaitTime = 0.0f führte bei Time.deltaTime == 0 zu 0/0 = NaN in CompanyLogoScene::Update() State 5. Build v46 beseitigt diesen NaN-Zustand.",
        },
        {
          heading: "Fehlendes Slime-Rancher-Logo im Ladebildschirm und Builder 1.5.3",
          body: "In StandaloneStart wartet v46 nun 3 VSync-getaktete Frames vor dem synchronen Laden von MainMenu, sodass das Slime-Rancher-Logo auf dem Ladebildschirm zuverlässig angezeigt wird. Parhelio Launcher und alle 4 Standalone-Builder (ACNH, Minecraft, Buckshot Roulette und Slime Rancher) wurden auf v1.5.3 mit den Slime-Rancher-v46-Prüfsummen und -Metadaten aktualisiert (alle v1.5.2-Fixes bleiben erhalten).",
        },
      ],
      changelog: [
        "Slime Rancher v46 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip: 962.473.700 B / 917,9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Sporadischer Endlos-Hänger nach dem Monomi-Park-Logo auf echter Wii U behoben (0/0 = NaN in CompanyLogoScene::Update() State 5 bei splashFadeInWaitTime = 0.0f und Time.deltaTime == 0)",
        "Fehlendes Slime-Rancher-Logo im Ladebildschirm durch Warten auf 3 VSync-Frames in StandaloneStart vor dem synchronen MainMenu-Laden behoben",
        "Parhelio Launcher 1.5.3 und alle 4 eigenständigen Wii-U-Builder 1.5.3 mit Slime-Rancher-v46-Prüfsummen/-Metadaten aktualisiert (inkl. aller v1.5.2-Fixes)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Release Wave W.10.5-safe: 18,7–21,8 FPS auf echter Wii U",
      intro:
        "Animal Crossing: New Horizons Wave W.10.5-safe lässt sich lokal aus deiner eigenen Switch-v1.0.0-Kopie erstellen (mit ACNH Wii U Builder 1.5.3 oder Parhelio Launcher 1.5.3). Der Build auf Basis von W.9 + W.10.2-safe + W.10.3-safe + W.10.4-safe (Prolog-/SaveMgr-/Audio-Stabilitätsfixes) läuft auf echter Wii U mit 18,7–21,8 FPS.",
      sections: [
        {
          heading: "Leistung auf echter Wii U, 13 Cafe-OS-Module und 2.278 C-HLEs",
          body: "Auf physischer Wii-U-Hardware erreicht der Build im Schnitt 18,70 FPS auf der Insel (bis 20,55 FPS), 21,75 FPS im Zelt/Innenraum und 21,10 FPS im Titelbildschirm bei 23 MiB freiem MEM2. Der Switch-v1.0.0-Code wurde statisch in 13 Cafe-OS-Module (149.716 Funktionen) mit 3-Kern-Espresso-SMP und 2.278 eindeutigen C-HLEs (0-ULP per Unicorn verifiziert, 5.655+ Paired-Singles-SIMD) rekompiliert. Das wiederverwendbare Toolkit liegt separat in switch-wiiu-recomp.",
        },
        {
          heading: "7.459 GX2-Shader, 576p-Ausgabe, Audio und 3 WRFX-v2-Pakete",
          body: "Für die Latte-GPU stehen 7.459 kompilierte GX2-Shader mit Direct 576p HW Scanout bereit. Asynchrones Speichern dauert 0,33–0,43 s, alle 582/582 .bars-Archive laufen per Hardware-IMA-ADPCM (stale=0), und 66.793 RomFS-Dateien liegen in 3 WRFX-v2-.pak-Archiven (3.352,8 MiB).",
        },
      ],
      changelog: [
        "Lokaler WUP-Build Wave W.10.5-safe (BYOA): W.9-Kern + W.10.2-safe + W.10.3-safe + W.10.4-safe (Prolog-, SaveMgr- und Audio-Fixes)",
        "Auf echter Wii U: 18,70 FPS Ø draußen (bis 20,55 FPS), 21,75 FPS im Zelt, 21,10 FPS Titelbildschirm, 23 MiB freies MEM2",
        "13 Cafe-OS-Module (149.716 Funktionen), 3-Kern-SMP, 2.278 eindeutige C-HLEs (0-ULP Unicorn, 5.655+ Paired-Singles-SIMD); Toolkit ausgelagert nach switch-wiiu-recomp",
        "7.459 GX2-Shader, Direct 576p HW Scanout; Async-Save 0,33–0,43 s, 582/582 .bars IMA-ADPCM (stale=0), 66.793 Dateien in 3 WRFX-v2-Paketen (3.352,8 MiB)",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin (Wave 11–13) — natives Windows 11 ARM64 auf M4 & M2: 3D-GPU, NPU, EL2-Schutz und FEAT_NV2",
      intro:
        "Zum Stand vom 16. Dezember 2026 (Commit f107c09) bootet AsiWin natives Windows 11 ARM64 live-verifiziert auf Apple M4 (Mac16,13 / T8132) und Apple M2 (Mac14,2 / T8112) mit einem 14,5-s-Kaltstart im stillen RELEASE-UEFI und 0 Fehlern im Geräte-Manager. Ein fertiger Installer zum Download existiert noch nicht; der Code steht als Open-Source-Repository unter MIT bereit.",
      sections: [
        {
          heading: "Wave 11 auf M4: 3D-Grafik AppleAgxWddm, NPU und Peripherie",
          body: "Wave 11 bringt den Grafik- und Peripheriestack auf physischer Apple-M4-Hardware (Mac16,13 / T8132) zusammen: 3D-Treiber AppleAgxWddm 0.1.895.14 mit Vulkan 1.4 Honeykrisp, nativem AuroraD3D11 und AuroraD3D12 (ARM64X), DirectScanout/MPO3, 66× schnellerem GPU-Submit sowie Pure-UMA-VRAM-Abstimmung. Hinzu kommen der MCDM-NPU-Treiber AppleAne 2.0.7.2 (38 TOPS), eine vollfarbige Live-HD/12MP-Kamera (AppleIsp 1.0.0.22), AOP-3-Mikrofon-Aufnahme (AppleAudio 1.0.0.33), FPWM1-Tastaturbeleuchtung (AppleInput 1.0.0.19 + AsiKbdBacklight) sowie CPPC-v3-Taktsteuerung und sauberes PMU-Ausschalten (ApplePower 1.0.0.27).",
        },
        {
          heading: "Wave 12–13: EL2-Sicherheit und verschachtelte Virtualisierung mit FEAT_NV2",
          body: "Wave 12 härtet die EL2-Hypervisor-Grenze mit einer ANS2-LBA-Firewall zur Isolation von macOS-APFS-, Recovery- und GPT-Partitionen, einem 64-MiB-AEAD-Vault, DART-DMA-Lockdown und 16-KiB-W^X, fTPM 2.0 samt Secure Boot und authentifiziertem NVRAM, einer RAMOOPS-Blackbox sowie Ed25519-signiertem A/B-Rollback. In Wave 13 wurde die FEAT_NV2-Engine für verschachtelte Virtualisierung (Hyper-V/WSL2) live auf Apple M4 gebootet.",
        },
        {
          heading: "Offenes MIT-Repository und offene Baustellen",
          body: "Ein herunterladbarer Installer steht derzeit noch nicht bereit — der aktuelle Stand liegt ausschließlich im offenen MIT-Repository unter github.com/Nikita56792/asiwin. Zu den offenen Punkten zählen offizielle WHQL-Treibersignaturen für Kernel-Anti-Cheats und HVCI, externe DisplayPort-/USB4-Ausgabe sowie das Hardware-Bring-up für Apple M4 Max/Pro und M3.",
        },
      ],
      changelog: [
        "Stand 16. Dez. (f107c09): live-verifiziertes natives Windows 11 ARM64 auf Apple M4 (Mac16,13 / T8132) und M2 (Mac14,2 / T8112) — 14,5 s stiller RELEASE-UEFI-Kaltstart, 0 Geräte-Manager-Fehler",
        "Wave 11 (M4 GPU & NPU): 3D AppleAgxWddm 0.1.895.14, Vulkan 1.4 Honeykrisp, natives AuroraD3D11 & AuroraD3D12 ARM64X, DirectScanout/MPO3, 66× schnellerer GPU-Submit, Pure-UMA-VRAM-Tuning, MCDM NPU AppleAne 2.0.7.2 (38 TOPS)",
        "Wave 11 (Peripherie & Strom): Live-Farbkamera HD/12MP (AppleIsp 1.0.0.22), AOP-3-Mikrofon-Aufnahme (AppleAudio 1.0.0.33), FPWM1-Tastaturbeleuchtung (AppleInput 1.0.0.19 + AsiKbdBacklight), CPPC v3 & sauberes PMU-Power-Off (ApplePower 1.0.0.27)",
        "Wave 12 (EL2-Sicherheit): ANS2-LBA-Firewall zur Isolation von macOS APFS/Recovery/GPT, 64 MiB AEAD Vault, DART-DMA-Lockdown & 16 KiB W^X, fTPM 2.0 + Secure Boot + Auth NVRAM, RAMOOPS-Blackbox, Ed25519-A/B-Rollback",
        "Wave 13 & Status: live gebootete Apple-M4-FEAT_NV2-Engine für Hyper-V/WSL2; noch kein Installer-Download — nur Open-Source-MIT-Repo github.com/Nikita56792/asiwin; offen: WHQL-Signierung (Anti-Cheats/HVCI), externes DP/USB4, M4 Max/Pro & M3 Bring-up",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 Open Core & Epidaurus 0.2.0 — kext Build 13 (BSD), M4-Max-Benchmarks und 0 GPL",
      intro:
        "Beide nativen Apple-Silicon-Mac-Apps von Parhelio erhielten Dezember-Updates, darunter die Umstellung von Kraken 0.4.0 auf Open Core am 17. Dezember samt vollständigen Hardware-Messungen auf einem MacBook Pro mit M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0 Open Core: kext Build 13 (100 % BSD), 0 GPL und 6,7 GB/s",
          body: "Der Neubau von Kraken-0.4.0.pkg vom 17. Dezember (10,2 MB / 10.743.471 B, minos 14.0 für kraken, kraken-nfs und Kraken.app, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4) stellt das Release auf Open Core um: kraken-core, CLI kraken, kraken-nfs, Benchmarks und Dokumentation stehen unter Apache-2.0; KrakenFS.kext Build 13 + mount_krakenfs ist zu 100 % BSD (BSD-3-Clause / BSD-2-Clause, Clean-Room-Neuimplementierung von fuse_locking.c und fuse_nodehash.{h,c} über öffentliche macOS-KPIs, 0 APSL-2.0 und 0 libfuse); die Desktop-GUI Kraken.app (Menüleisten-App, Disk Map, Free Up Space, Finder Service, Preferences, Setup Wizard) und der Installer sind proprietär (LICENSE-COMMERCIAL.txt neben LICENSE, NOTICE und THIRD_PARTY_NOTICES.txt; kostenlose offizielle Builds für den persönlichen Gebrauch über Parhelio). Der Drittanbieter-Stack ist zu 100 % permissiv (0 GPL/LGPL/AGPL/APSL): Verlustfreies JPEG → JPEG XL nutzt nun libjxl 0.13.0 über jxl-codec-sys (BSD-3-Clause + Google Patents Grant statt GPL jpegxl-sys), und der alte Prototyp fuse/ (macFUSE/LGPL) wurde entfernt. Die Verifikation umfasst 303 automatisierte Tests (0 Fehler), 79/79 Absturz-/Volllauf-Szenarien und 246/246 KPI-Prüfungen. Auf dem M4 Max erreicht der Single-Thread-Cold-Read 6,4–6,7 GB/s über den kext (STATFS 0,08–0,17 ms) und 3,7–4,7 GB/s per NFS mit FastUnpack (2 GiB LRU), während APFS Fast Compress (LZBITMAP) bis zu 14,0 GB/s im Multithreading liefert. Über 85 Tage produktiven Dauereinsatz (Logs bis 10. Dezember auf Build 12) schrumpften 469,17 GB auf 180,73 GB (2,60× bei 2.207.970 Dateien: Office 4,41×, HEVC/ZIP 1,00–1,05×) mit 0 verlorenen/beschädigten Dateien und 0 Fehlern beim vollen Scrub über 3.928.136 Chunks.",
        },
        {
          heading: "Epidaurus 0.2.0: Metal Dolby Vision Profile 5, sauberes LGPL-FFmpeg 9.0.2 und M4-Max-Werte",
          body: "Das portable Epidaurus-0.2.0.dmg schrumpft auf 26,9 MB (28.236.673 B, ~18,2K LOC, 103/103 Tests PASS) mit sauberem LGPL-3.0-or-later-FFmpeg 9.0.2 (96 permissive/LGPL-dylibs, 0 GPL-dylibs). Neu ist Dolby Vision Profile 5 (IPTPQc2 → LMS → BT.2020 PQ per eigenem Metal-GPU-Compute-Shader samt AVDOVIMetadata-RPU) neben Profilen 8.x/7, HDR10, HDR10+ und HLG. Auf dem M4 Max laufen 4K-10-Bit-HEVC-HDR10 mit 473,8 fps, 4K-10-Bit-AV1 mit 418,1 fps (dav1d SW 216,7 fps) und 4K60 VVC mit 167 fps bei 0,0 ms A/V-Drift, 4 ms CoreAudio-Latenz, 1–4 ms Core-Seek sowie 16-Objekt-TrueHD-Atmos → Apple HRTF HQ / 7.1.4 + 3D DSP (12 Obj.) + HTDemucs 6-Stem-AI (14 Obj., ~7,3× Echtzeit).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (17. Dez., 10,2 MB / 10.743.471 B, minos 14.0, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4): Open-Core-Modell — Kern/CLI/NFS (Apache-2.0), KrakenFS.kext Build 13 (100 % BSD), proprietäre GUI Kraken.app (LICENSE-COMMERCIAL.txt; kostenlose offizielle Builds für den persönlichen Gebrauch)",
        "100 % permissiver Stack (0 GPL/LGPL/AGPL/APSL): Clean-Room fuse_locking.c und fuse_nodehash.{h,c} über öffentliche macOS-KPIs (0 APSL/libfuse), libjxl 0.13.0 über jxl-codec-sys (BSD-3-Clause statt GPL jpegxl-sys), alter Prototyp fuse/ (macFUSE/LGPL) entfernt",
        "Verifikation & M4 Max: 303 automatisierte Tests (0 Fehler), 79/79 Absturz-/Volllauf-Szenarien, 246/246 KPI-Prüfungen; kext Cold Read 6,4–6,7 GB/s (STATFS 0,08–0,17 ms), NFS + FastUnpack 2 GiB LRU 3,7–4,7 GB/s, APFS Fast Compress LZBITMAP bis 14,0 GB/s",
        "85 Tage produktiver Kraken-Einsatz (Logs bis 10. Dez. auf Build 12): 469,17 → 180,73 GB (2,60×, 2.207.970 Dateien, Office 4,41×, HEVC/ZIP 1,00–1,05×), 0 verlorene Dateien und 0 Scrub-Fehler bei 3.928.136 Chunks",
        "Epidaurus-0.2.0.dmg (26,9 MB / 28.236.673 B, ~18,2K LOC, 103/103 Tests, LGPL-FFmpeg 9.0.2 mit 0 GPL-dylibs): Dolby Vision Profile 5 (Metal IPTPQc2), 4K HEVC 473,8 fps, 4K AV1 418,1 fps (dav1d 216,7 fps), 4K60 VVC 167 fps, 0,0 ms A/V-Drift, 4 ms CoreAudio, 1–4 ms Core-Seek, 16-Obj.-Atmos + HTDemucs (~7,3×)",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55): Wii-Remote-Lautsprecher, Rumble und Skinning-Optimierung",
      intro:
        "Build 127 / title_version 55 lässt sich lokal aus deiner PC-Kopie als Aroma .wuhb oder WUP Installer erstellen — mit 472 geprüften Dateien und game.rpx (4.156.605 B / 3,96 MiB).",
      sections: [
        {
          heading: "Wii-Remote-Lautsprecher, 3-Stufen-Rumble und präziseres IR",
          body: "Die native Lautsprecherausgabe der Wii Remote (wii_remote_speaker.h) kodiert 3-kHz-4-Bit-Yamaha-ADPCM über WENCGetEncodeData auf Core 2 parallel zu 327 IMA-ADPCM-Streams (128,7 MB). Dreistufiges VPAD/WPAD-Rumble (BlankShot, LiveShot, PlayerHit) lässt sich über die neue Option VIBRATION in allen 17 .loc-Dateien (247 Schlüssel) schalten; die IR-Totzone wurde auf 1,2 px verengt.",
        },
        {
          heading: "0,00 ms statisches Skinning, TV→DRC-VBO-Wiederverwendung und 1v1-Privatsphäre",
          body: "Das Espresso-CPU-Skinning nutzt Node::localTransformVersion_, sodass statische Hände 0,00 ms kosten, während der DRC-Pass den TV-VBO wiederverwendet. Im lokalen TV+GamePad-Multiplayer schützt inspecting_shell_fp die Lupe im 1v1; ein rundenbasierter 4-Spieler-Modus ist bereits geplant.",
        },
      ],
      changelog: [
        "Build 127 / v55: game.rpx 4.156.605 B (3,96 MiB), Ausgabeformate Aroma .wuhb (~303 MB) und WUP Installer (~313 MB), 472 geprüfte Dateien",
        "Nativer Wii-Remote-Lautsprecher (wii_remote_speaker.h, 3 kHz 4-Bit Yamaha ADPCM per WENCGetEncodeData auf Core 2) + 327 IMA-ADPCM-Streams (128,7 MB)",
        "3-Stufen-VPAD/WPAD-Rumble (BlankShot / LiveShot / PlayerHit), VIBRATION in allen 17 .loc (247 Schlüssel) und 1,2-px-IR-Totzone",
        "Node::localTransformVersion_ (0,00 ms statische Hände), TV→DRC-VBO-Wiederverwendung, Lupen-Privatsphäre (inspecting_shell_fp) und geplanter 4-Spieler-Rundenmodus",
      ],
    },
    "slime-rancher-v45": {
      title:
        "Slime Rancher — Build v45: Safe2ndSaveRAM, OnscreenTV-CAS und 854×480-Karte",
      intro:
        "Der Dezember-Build v45 für die lokale WUP-Erstellung aus deiner PC-Kopie v1.2.2 (22 .app-Dateien, 57 FST-Einträge, AES/TMD/H0–H3/FST PASS) erscheint inklusive meta/bootSound.btsnd (2,91 MB) und tiefgreifenden Speicher- und Render-Verbesserungen.",
      sections: [
        {
          heading: "50.736 Full-AOT-Methoden, 4.184 Shader und level3-Überarbeitung",
          body: "Der Build kompiliert 50.736 / 50.736 Full-AOT-Methoden aus Assembly-CSharp (54.343 über 4 Spiel-DLLs) und 4.184 native GX2-Shader (3.169 PS + 1.015 VS, inkl. 704-B-Luma-CAS). Das neue level3-Batching senkt Draw-Calls von 26.280 auf 2.988 (-23.292 Draw-Calls, -106.570 tote Objekte), behebt LOD0 in Ruinen/Vaults und kombiniert 31,5 % WPVS-Okklusion mit dreistufigem Deferred-Audio (97 + 439 + 47).",
        },
        {
          heading: "FastAnimAsyncLoad v45, Safe2ndSaveRAM, 854×480-Karte und Ausblick",
          body: "Vierstufiges FastAnimAsyncLoad v45 und Safe2ndSaveRAM verzichten auf das künstliche Boehm-Slab für saubereres Nachladen von Spielständen. Auf dem TV läuft OnscreenTV-CAS (WiiUCasPresentBlit), auf dem GamePad die native 854×480-DRC-MapUI (7,5–30 Hz). Auf echter Wii U treten in schweren Szenen noch Einbrüche auf 20–26 FPS sowie seltene fehlende Texturen auf; ein Upgrade von PC 1.2.2 auf 1.3.0 ist geplant.",
        },
      ],
      changelog: [
        "Build v45 im WUP-Format (~918 MB Ausgabe, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2,91 MB)",
        "50.736 / 50.736 Full-AOT Assembly-CSharp (54.343 in 4 DLLs), 4.184 GX2-Shader (3.169 PS + 1.015 VS, 704 B Luma CAS)",
        "level3-Batching 26.280 → 2.988 (-23.292 Draw-Calls, -106.570 tote Objekte), Ruins/Vaults-LOD0-Fix, 31,5 % WPVS, 3-Tier-Deferred-Audio (97 + 439 + 47)",
        "4-stufiges FastAnimAsyncLoad v45, Safe2ndSaveRAM (ohne künstliches Boehm-Slab), OnscreenTV-CAS (WiiUCasPresentBlit), native 854×480 DRC-MapUI (7,5–30 Hz); PC 1.2.2 → 1.3.0 geplant",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — Dezember-Build v688: SeparateGamePad als Standard und Hintergrund-DLC",
      intro:
        "Der Dezember-Build v688 der C++-Rekonstruktion (Minecraft.Client.rpx: 8,95 MB / 9.380.635 B aus 3.753 .cpp, 3.873 .hpp und 143 .h via RedHills Clang 19 + LLVM 22 + WUT) lässt sich lokal aus deiner Spielkopie als Aroma .wuhb oder WUP Installer erstellen.",
      sections: [
        {
          heading: "SeparateGamePad standardmäßig aktiv und nahtloser P2-Beitritt aus Off-TV",
          body: "Neue Profile aktivieren SeparateGamePad nun ab Werk (GameSettings.cpp Bit 17/6). Spieler 2 kann sogar aus einer laufenden Off-TV-Sitzung nahtlos beitreten: IsDrcPreventingSplitscreen() und ShowGamePadMirrorWhileJoining() schalten das GamePad ohne Welt-Neustart auf die eigene Ansicht um.",
        },
        {
          heading: "Asynchrones DLC-Vorladen, 1080p CAS und 512-MB-Speicherquote",
          body: "Das Einbinden installierter DLCs läuft nun asynchron im Hintergrund-Thread CStorage::MountInstalledDLC_thread() in 64-KB-Blöcken bis 16 MiB. Am TV bleibt 1080p AMD CAS (sharpness=0,38) aktiv, gesichert durch die 512-MB-Quote von nn::save (480 MB Limit, bis zu 99 Welten).",
        },
      ],
      changelog: [
        "Minecraft.Client.rpx (8,95 MB / 9.380.635 B, 3.753 .cpp, 3.873 .hpp, 143 .h, RedHills Clang 19 + LLVM 22 + WUT)",
        "Lokale BYOA-Ausgabeformate: Aroma .wuhb und WUP Installer (aus deiner v688-Kopie)",
        "SeparateGamePad für neue Profile standardmäßig aktiv (GameSettings.cpp Bit 17/6) und nahtloser P2-Beitritt aus Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Asynchrones DLC-Vorladen in CStorage::MountInstalledDLC_thread() (64-KB-Chunks bis 16 MiB), 1080p AMD CAS (0,38) und 512 MB nn::save (480 MB Limit, bis zu 99 Welten)",
      ],
    },
  },

  fr: {
    "slime-rancher-v46": {
      title:
        "Slime Rancher v46 & Parhelio Launcher 1.5.3 — correctif du blocage NaN au démarrage et du logo de chargement",
      intro:
        "Slime Rancher v46 (paquet WUP généré : 962 473 700 o / 917,9 Mio, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94) sort avec Parhelio Launcher 1.5.3 et les quatre compilateurs autonomes Wii U 1.5.3.",
      sections: [
        {
          heading: "Correction du blocage infini intermittent après le logo Monomi Park sur Wii U réelle",
          body: "Dans la version v45 sur Wii U réelle, le démarrage pouvait se bloquer indéfiniment juste après le logo Monomi Park : splashFadeInWaitTime = 0.0f provoquait une division 0/0 = NaN dans CompanyLogoScene::Update() State 5 lorsque Time.deltaTime == 0. La version v46 élimine ce blocage NaN.",
        },
        {
          heading: "Restauration du logo « Slime Rancher » sur l'écran de chargement et sortie v1.5.3",
          body: "StandaloneStart attend désormais 3 images synchronisées VSync avant le chargement synchrone de MainMenu afin que le logo « Slime Rancher » s'affiche correctement à l'écran de chargement. Parhelio Launcher et les 4 compilateurs autonomes (ACNH, Minecraft, Buckshot Roulette et Slime Rancher) passent en v1.5.3 avec les sommes de contrôle et métadonnées Slime Rancher v46 tout en conservant tous les correctifs de la v1.5.2.",
        },
      ],
      changelog: [
        "Slime Rancher v46 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip : 962 473 700 o / 917,9 Mio, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Correction du blocage infini intermittent après le logo Monomi Park sur Wii U réelle (splashFadeInWaitTime = 0.0f causant 0/0 = NaN dans CompanyLogoScene::Update() State 5 quand Time.deltaTime == 0)",
        "Correction du logo « Slime Rancher » manquant sur l'écran de chargement via une attente de 3 images VSync dans StandaloneStart avant le chargement synchrone de MainMenu",
        "Mise à jour de Parhelio Launcher 1.5.3 et des 4 compilateurs autonomes Wii U 1.5.3 avec les métadonnées/sommes de contrôle Slime Rancher v46 (tous les correctifs v1.5.2 conservés)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — version Wave W.10.5-safe : 18,7–21,8 FPS sur Wii U réelle",
      intro:
        "La révision Wave W.10.5-safe d'Animal Crossing: New Horizons peut être compilée localement à partir de votre copie Switch v1.0.0 (via ACNH Wii U Builder 1.5.3 ou Parhelio Launcher 1.5.3). Fondée sur W.9 + W.10.2-safe + W.10.3-safe + correctifs de stabilité prologue/SaveMgr/audio W.10.4-safe, elle tourne à 18,7–21,8 FPS sur Wii U réelle.",
      sections: [
        {
          heading: "Performances sur Wii U réelle, 13 modules Cafe OS et 2 278 HLE C",
          body: "Sur Wii U physique, la build atteint en moyenne 18,70 FPS en extérieur (jusqu'à 20,55 FPS), 21,75 FPS sous la tente/en intérieur et 21,10 FPS sur l'écran titre, avec 23 Mio de MEM2 libre. Le code Switch v1.0.0 est recompilé statiquement en 13 modules Cafe OS (149 716 fonctions) avec SMP Espresso 3 cœurs et 2 278 HLE C natifs uniques (vérifiés 0-ULP sous Unicorn, 5 655+ instructions Paired-Singles SIMD). La boîte à outils réutilisable est publiée séparément dans switch-wiiu-recomp.",
        },
        {
          heading: "7 459 shaders GX2, sortie 576p, audio et 3 archives WRFX v2",
          body: "Le GPU Latte exécute 7 459 shaders GX2 compilés avec Direct 576p HW Scanout. Les sauvegardes asynchrones prennent 0,33–0,43 s, les 582/582 archives .bars utilisent l'IMA-ADPCM matériel (stale=0) et les 66 793 fichiers RomFS tiennent dans 3 archives WRFX v2 .pak (3 352,8 Mio).",
        },
      ],
      changelog: [
        "Compilation locale WUP Wave W.10.5-safe (BYOA) : noyau W.9 + W.10.2-safe + W.10.3-safe + correctifs prologue/SaveMgr/audio W.10.4-safe",
        "Sur Wii U réelle : 18,70 FPS moy. en extérieur (max 20,55 FPS), 21,75 FPS en intérieur/tente, 21,10 FPS titre, 23 Mio MEM2 libre",
        "13 modules Cafe OS (149 716 fonctions), SMP 3 cœurs, 2 278 HLE C uniques (0-ULP Unicorn, 5 655+ Paired-Singles SIMD) ; boîte à outils dans switch-wiiu-recomp",
        "7 459 shaders GX2, Direct 576p HW Scanout ; sauvegarde async 0,33–0,43 s, 582/582 .bars IMA-ADPCM (stale=0), 66 793 fichiers dans 3 WRFX v2 (3 352,8 Mio)",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin (Wave 11–13) — Windows 11 ARM64 natif sur M4 et M2 : GPU 3D, NPU, sécurité EL2 et FEAT_NV2",
      intro:
        "Au 16 décembre 2026 (commit f107c09), AsiWin démarre Windows 11 ARM64 natif en conditions réelles sur Apple M4 (Mac16,13 / T8132) et Apple M2 (Mac14,2 / T8112), avec un démarrage à froid UEFI RELEASE silencieux en 14,5 s et 0 erreur dans le Gestionnaire de périphériques. Aucun installeur téléchargeable n'est encore proposé : le projet est publié en open source sous licence MIT.",
      sections: [
        {
          heading: "Wave 11 sur M4 : GPU 3D AppleAgxWddm, NPU et périphériques",
          body: "Wave 11 complète la pile graphique et périphérique sur Apple M4 physique (Mac16,13 / T8132) : pilote 3D AppleAgxWddm 0.1.895.14 avec Vulkan 1.4 Honeykrisp, AuroraD3D11 natif et AuroraD3D12 (ARM64X), DirectScanout/MPO3, soumission GPU 66× plus rapide et réglage VRAM Pure-UMA. La prise en charge matérielle inclut aussi le NPU MCDM AppleAne 2.0.7.2 (38 TOPS), la caméra HD/12MP couleur en direct (AppleIsp 1.0.0.22), la capture 3 microphones AOP (AppleAudio 1.0.0.33), le rétroéclairage clavier FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), ainsi que l'échelonnage CPPC v3 et l'extinction PMU propre (ApplePower 1.0.0.27).",
        },
        {
          heading: "Wave 12–13 : durcissement EL2 et virtualisation imbriquée FEAT_NV2",
          body: "Wave 12 renforce l'isolation de l'hyperviseur EL2 : pare-feu LBA ANS2 isolant les partitions macOS APFS, Recovery et GPT, coffre AEAD Vault de 64 Mio, verrouillage DART DMA et politique W^X sur pages de 16 Kio, fTPM 2.0 avec Secure Boot et NVRAM authentifiée, boîte noire RAMOOPS et retour arrière A/B signé Ed25519. Dans Wave 13, le moteur de virtualisation imbriquée FEAT_NV2 pour Hyper-V et WSL2 a démarré sur matériel Apple M4 réel.",
        },
        {
          heading: "Dépôt open source MIT et limites actuelles",
          body: "Aucun installeur n'est encore disponible au téléchargement ; le code source est publié uniquement dans le dépôt open source MIT github.com/Nikita56792/asiwin. Les points restant à couvrir comprennent la signature WHQL officielle (requise pour les anti-triches noyau et HVCI), la sortie vidéo externe DisplayPort/USB4 et le portage matériel sur Apple M4 Max/Pro et M3.",
        },
      ],
      changelog: [
        "Point du 16 déc. (f107c09) : Windows 11 ARM64 natif vérifié en réel sur Apple M4 (Mac16,13 / T8132) et M2 (Mac14,2 / T8112) — démarrage à froid UEFI RELEASE silencieux en 14,5 s, 0 erreur dans le Gestionnaire de périphériques",
        "Wave 11 (GPU et NPU sur M4) : 3D AppleAgxWddm 0.1.895.14, Vulkan 1.4 Honeykrisp, AuroraD3D11 natif et AuroraD3D12 ARM64X, DirectScanout/MPO3, soumission GPU 66× plus rapide, réglage VRAM Pure-UMA, NPU MCDM AppleAne 2.0.7.2 (38 TOPS)",
        "Wave 11 (périphériques et énergie) : caméra couleur HD/12MP en direct (AppleIsp 1.0.0.22), capture 3 micros AOP (AppleAudio 1.0.0.33), rétroéclairage clavier FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), CPPC v3 et extinction PMU propre (ApplePower 1.0.0.27)",
        "Wave 12 (sécurité EL2) : pare-feu LBA ANS2 isolant macOS APFS/Recovery/GPT, AEAD Vault 64 Mio, verrouillage DART DMA et W^X 16 Kio, fTPM 2.0 + Secure Boot + Auth NVRAM, boîte noire RAMOOPS, rollback A/B Ed25519",
        "Wave 13 et statut : moteur FEAT_NV2 démarré en réel sur Apple M4 pour Hyper-V/WSL2 ; aucun installeur téléchargeable — dépôt open source MIT github.com/Nikita56792/asiwin ; reste à faire : signature WHQL (anti-triches/HVCI), DP/USB4 externe, bring-up M4 Max/Pro et M3",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 Open Core & Epidaurus 0.2.0 — kext build 13 (BSD), mesures M4 Max et 0 GPL",
      intro:
        "Les deux applications Mac natives Apple Silicon de Parhelio reçoivent leurs mises à jour de décembre, dont le passage de Kraken 0.4.0 au modèle Open Core le 17 décembre et une campagne complète de mesures sur MacBook Pro M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0 Open Core : kext build 13 (100 % BSD), 0 GPL et 6,7 Go/s",
          body: "La reconstruction du 17 décembre de Kraken-0.4.0.pkg (10,2 Mo / 10 743 471 o, minos 14.0 pour kraken, kraken-nfs et Kraken.app, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4) fait passer cette version en Open Core : kraken-core, la CLI kraken, kraken-nfs, les benchmarks et la documentation sont sous Apache-2.0 ; KrakenFS.kext build 13 + mount_krakenfs passe à 100 % BSD (BSD-3-Clause / BSD-2-Clause, réimplémentation clean-room de fuse_locking.c et fuse_nodehash.{h,c} sur les KPI publics de macOS, 0 APSL-2.0 et 0 libfuse) ; l'interface Kraken.app (barre des menus, Disk Map, Free Up Space, Finder Service, Preferences, Setup Wizard) et l'installeur relèvent d'une licence propriétaire (LICENSE-COMMERCIAL.txt aux côtés de LICENSE, NOTICE et THIRD_PARTY_NOTICES.txt ; binaires officiels gratuits pour usage personnel via Parhelio). La pile tierce est 100 % permissive (0 GPL/LGPL/AGPL/APSL) : la conversion sans perte JPEG → JPEG XL repose désormais sur libjxl 0.13.0 via jxl-codec-sys (BSD-3-Clause + Google Patents Grant, remplaçant jpegxl-sys GPL) et l'ancien prototype fuse/ (macFUSE/LGPL) est supprimé. La vérification couvre 303 tests automatisés (0 échec), 79/79 scénarios crash/disque plein et 246/246 contrôles KPI. Sur M4 Max, la lecture froide monothread atteint 6,4–6,7 Go/s via le kext (STATFS 0,08–0,17 ms) et 3,7–4,7 Go/s via NFS avec FastUnpack (LRU 2 Gio), tandis que Fast Compress APFS (LZBITMAP) grimpe jusqu'à 14,0 Go/s en multithread. Sur 85 jours d'exploitation continue (journaux jusqu'au 10 décembre sur build 12), 469,17 Go ont été réduits à 180,73 Go (2,60× sur 2 207 970 fichiers : Office 4,41×, HEVC/ZIP 1,00–1,05×) avec 0 fichier perdu ou corrompu et 0 erreur lors d'un scrub complet de 3 928 136 blocs.",
        },
        {
          heading: "Epidaurus 0.2.0 : Dolby Vision Profile 5 sur Metal, FFmpeg 9.0.2 LGPL sans GPL et mesures M4 Max",
          body: "Le DMG portable Epidaurus-0.2.0.dmg descend à 26,9 Mo (28 236 673 o, ~18,2K LOC, 103/103 tests PASS) grâce à un FFmpeg 9.0.2 LGPL-3.0-or-later propre (96 dylib permissives/LGPL, 0 dylib GPL). Il ajoute Dolby Vision Profile 5 (IPTPQc2 → LMS → BT.2020 PQ via compute shader Metal dédié avec RPU AVDOVIMetadata) aux côtés des profils 8.x/7, HDR10, HDR10+ et HLG. Sur M4 Max, il décode le 4K 10-bit HEVC HDR10 à 473,8 fps, le 4K 10-bit AV1 à 418,1 fps (dav1d SW 216,7 fps) et le 4K60 VVC à 167 fps, avec 0,0 ms de dérive A/V, 4 ms de latence CoreAudio, 1–4 ms de seek moteur et TrueHD Atmos 16 objets → Apple HRTF HQ / 7.1.4 + 3D DSP (12 obj.) + HTDemucs 6-stem IA (14 obj., ~7,3× temps réel).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (17 déc., 10,2 Mo / 10 743 471 o, minos 14.0, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4) : modèle Open Core — cœur/CLI/NFS (Apache-2.0), KrakenFS.kext build 13 (100 % BSD), interface propriétaire Kraken.app (LICENSE-COMMERCIAL.txt ; binaires officiels gratuits pour usage personnel)",
        "Pile 100 % permissive (0 GPL/LGPL/AGPL/APSL) : fuse_locking.c et fuse_nodehash.{h,c} clean-room sur KPI publics macOS (0 APSL/libfuse), libjxl 0.13.0 via jxl-codec-sys (BSD-3-Clause remplaçant jpegxl-sys GPL), suppression de l'ancien prototype fuse/ (macFUSE/LGPL)",
        "Vérification & M4 Max : 303 tests automatisés (0 échec), 79/79 scénarios crash/disque plein, 246/246 contrôles KPI ; kext lecture froide 6,4–6,7 Go/s (STATFS 0,08–0,17 ms), NFS + FastUnpack LRU 2 Gio 3,7–4,7 Go/s, APFS Fast Compress LZBITMAP jusqu'à 14,0 Go/s",
        "85 jours d'exploitation Kraken (journaux jusqu'au 10 déc. sur build 12) : 469,17 → 180,73 Go (2,60×, 2 207 970 fichiers, Office 4,41×, HEVC/ZIP 1,00–1,05×), 0 fichier perdu et 0 erreur de scrub sur 3 928 136 chunks",
        "Epidaurus-0.2.0.dmg (26,9 Mo / 28 236 673 o, ~18,2K LOC, 103/103 tests, FFmpeg 9.0.2 LGPL avec 0 dylib GPL) : Dolby Vision Profile 5 (Metal IPTPQc2), 4K HEVC 473,8 fps, 4K AV1 418,1 fps (dav1d 216,7 fps), 4K60 VVC 167 fps, dérive 0,0 ms, CoreAudio 4 ms, seek moteur 1–4 ms, Atmos 16 obj. + HTDemucs (~7,3×)",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55) : haut-parleur Wii Remote, vibrations et skinning optimisé",
      intro:
        "La version Build 127 / title_version 55 se compile localement depuis votre copie PC en Aroma .wuhb ou WUP Installer, avec 472 fichiers vérifiés et un binaire game.rpx de 3,96 Mio (4 156 605 o).",
      sections: [
        {
          heading: "Haut-parleur Wii Remote, vibrations à 3 niveaux et IR affiné",
          body: "Le haut-parleur natif de la Wii Remote (wii_remote_speaker.h) encode de l'ADPCM Yamaha 4 bits à 3 kHz via WENCGetEncodeData sur Core 2, aux côtés de 327 flux IMA-ADPCM (128,7 Mo). Les vibrations VPAD/WPAD à 3 niveaux (BlankShot, LiveShot, PlayerHit) disposent d'une option VIBRATION traduite dans les 17 fichiers .loc (247 clés), et la zone morte IR de la Wii Remote est réduite à 1,2 px.",
        },
        {
          heading: "Skinning statique à 0,00 ms, réutilisation VBO TV→DRC et confidentialité 1v1",
          body: "Le skinning CPU sur Espresso suit désormais Node::localTransformVersion_ (0,00 ms sur les mains immobiles) et le passage DRC réutilise le VBO déjà calculé pour la TV. En multijoueur local TV + GamePad, la Loupe masque la cartouche à l'adversaire (inspecting_shell_fp) ; un mode 4 joueurs au tour par tour est prévu.",
        },
      ],
      changelog: [
        "Build 127 / v55 : game.rpx 4 156 605 o (3,96 Mio), formats de sortie Aroma .wuhb (~303 Mo) et WUP Installer (~313 Mo), 472 fichiers vérifiés",
        "Haut-parleur natif Wii Remote (wii_remote_speaker.h, ADPCM Yamaha 4 bits 3 kHz via WENCGetEncodeData sur Core 2) + 327 flux IMA-ADPCM (128,7 Mo)",
        "Vibrations VPAD/WPAD à 3 niveaux (BlankShot / LiveShot / PlayerHit), option VIBRATION dans les 17 .loc (247 clés) et zone morte IR 1,2 px",
        "Node::localTransformVersion_ (0,00 ms sur mains statiques), réutilisation VBO TV→DRC, confidentialité Loupe (inspecting_shell_fp) et mode 4 joueurs au tour par tour prévu",
      ],
    },
    "slime-rancher-v45": {
      title:
        "Slime Rancher — build v45 : Safe2ndSaveRAM, OnscreenTV-CAS et carte 854×480",
      intro:
        "La build de décembre v45 pour assemblage WUP local depuis votre copie PC v1.2.2 (22 fichiers .app, 57 entrées FST, AES/TMD/H0–H3/FST PASS) inclut meta/bootSound.btsnd (2,91 Mo) et de nettes avancées mémoire et rendu.",
      sections: [
        {
          heading: "50 736 méthodes Full-AOT, 4 184 shaders et refonte de level3",
          body: "La build compile 50 736 / 50 736 méthodes Full-AOT dans Assembly-CSharp (54 343 sur 4 DLL) et 4 184 shaders GX2 natifs (3 169 PS + 1 015 VS, dont un Luma CAS de 704 o). Le batching de level3 descend de 26 280 à 2 988 lots (-23 292 draw calls, -106 570 objets morts), corrige le LOD0 des Ruines/Vaults et combine 31,5 % d'occlusion WPVS avec un audio différé à 3 niveaux (97 + 439 + 47).",
        },
        {
          heading: "FastAnimAsyncLoad v45, Safe2ndSaveRAM, carte 854×480 et perspectives",
          body: "FastAnimAsyncLoad v45 en 4 étapes et Safe2ndSaveRAM suppriment le slab Boehm artificiel pour sécuriser les rechargements de sauvegarde. La TV utilise OnscreenTV-CAS (WiiUCasPresentBlit) et le GamePad affiche une carte tactile native DRC MapUI 854×480 (7,5–30 Hz). Sur Wii U réelle, certaines scènes chargées descendent encore à 20–26 FPS avec de rares textures manquantes ; la mise à niveau PC 1.2.2 → 1.3.0 est prévue.",
        },
      ],
      changelog: [
        "Build v45 au format WUP Installer (~918 Mo en sortie, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2,91 Mo)",
        "50 736 / 50 736 Full-AOT Assembly-CSharp (54 343 sur 4 DLL), 4 184 shaders GX2 (3 169 PS + 1 015 VS, Luma CAS 704 o)",
        "Batching level3 26 280 → 2 988 (-23 292 draw calls, -106 570 objets morts), correctif LOD0 Ruins/Vaults, WPVS 31,5 %, audio différé 3 niveaux (97 + 439 + 47)",
        "FastAnimAsyncLoad v45 en 4 étapes, Safe2ndSaveRAM (sans slab Boehm artificiel), OnscreenTV-CAS (WiiUCasPresentBlit), DRC MapUI 854×480 (7,5–30 Hz) ; passage PC 1.2.2 → 1.3.0 prévu",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — build de décembre v688 : SeparateGamePad par défaut et DLC en arrière-plan",
      intro:
        "La build de décembre v688 issue de la reconstruction C++ (Minecraft.Client.rpx : 8,95 Mo / 9 380 635 o compilé depuis 3 753 .cpp, 3 873 .hpp et 143 .h avec RedHills Clang 19 + LLVM 22 + WUT) s'assemble localement depuis votre copie du jeu en Aroma .wuhb ou WUP Installer.",
      sections: [
        {
          heading: "SeparateGamePad actif par défaut et arrivée fluide du J2 depuis Off-TV",
          body: "Les nouveaux profils activent désormais SeparateGamePad par défaut (GameSettings.cpp bit 17/6). Le joueur 2 peut rejoindre la partie à la volée même depuis une session Off-TV : IsDrcPreventingSplitscreen() et ShowGamePadMirrorWhileJoining() basculent proprement le GamePad sur son écran dédié.",
        },
        {
          heading: "Préchargement DLC asynchrone, CAS 1080p et quota nn::save 512 Mo",
          body: "Le montage des DLC installés s'exécute en tâche de fond dans CStorage::MountInstalledDLC_thread() par blocs de 64 Ko jusqu'à 16 Mio. La sortie TV conserve l'AMD CAS 1080p (sharpness=0,38) et le quota nn::save de 512 Mo (limite 480 Mo, jusqu'à 99 mondes).",
        },
      ],
      changelog: [
        "Minecraft.Client.rpx (8,95 Mo / 9 380 635 o, 3 753 .cpp, 3 873 .hpp, 143 .h, RedHills Clang 19 + LLVM 22 + WUT)",
        "Formats de sortie BYOA locaux : Aroma .wuhb et WUP Installer (depuis votre copie v688)",
        "SeparateGamePad par défaut pour les nouveaux profils (GameSettings.cpp bit 17/6) et arrivée fluide du J2 depuis Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Préchargement DLC asynchrone dans CStorage::MountInstalledDLC_thread() (blocs 64 Ko jusqu'à 16 Mio), AMD CAS 1080p (0,38) et quota nn::save 512 Mo (limite 480 Mo, 99 mondes)",
      ],
    },
  },

  es: {
    "slime-rancher-v46": {
      title:
        "Slime Rancher v46 y Parhelio Launcher 1.5.3 — corrección del bloqueo NaN al iniciar y del logotipo de carga",
      intro:
        "Ya está disponible Slime Rancher v46 (paquete WUP generado: 962 473 700 B / 917.9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94) junto con Parhelio Launcher 1.5.3 y los cuatro compiladores independientes para Wii U 1.5.3.",
      sections: [
        {
          heading: "Corrección del bloqueo infinito intermitente tras el logotipo de Monomi Park en Wii U real",
          body: "En v45, una Wii U real podía quedarse colgada indefinidamente justo tras el logotipo de Monomi Park: splashFadeInWaitTime = 0.0f provocaba 0/0 = NaN en CompanyLogoScene::Update() State 5 cuando Time.deltaTime == 0. La versión v46 corrige esta condición NaN.",
        },
        {
          heading: "Logotipo «Slime Rancher» restaurado en la pantalla de carga y lanzamiento v1.5.3",
          body: "StandaloneStart espera ahora 3 fotogramas sincronizados por VSync antes de iniciar la carga síncrona de MainMenu, devolviendo el logotipo «Slime Rancher» a la pantalla de carga. Parhelio Launcher y los 4 compiladores independientes (ACNH, Minecraft, Buckshot Roulette y Slime Rancher) se actualizan a v1.5.3 con las sumas de verificación y metadatos de Slime Rancher v46 conservando todas las correcciones de v1.5.2.",
        },
      ],
      changelog: [
        "Slime Rancher v46 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip: 962 473 700 B / 917.9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Corregido el bloqueo infinito intermitente tras el logotipo de Monomi Park en Wii U real (splashFadeInWaitTime = 0.0f causando 0/0 = NaN en CompanyLogoScene::Update() State 5 con Time.deltaTime == 0)",
        "Corregida la desaparición del logotipo «Slime Rancher» en la pantalla de carga esperando 3 fotogramas VSync en StandaloneStart antes de cargar MainMenu de forma síncrona",
        "Parhelio Launcher 1.5.3 y los 4 compiladores independientes 1.5.3 actualizados con las sumas y metadatos de Slime Rancher v46 (manteniendo todas las correcciones de v1.5.2)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — lanzamiento Wave W.10.5-safe: 18.7–21.8 FPS en Wii U real",
      intro:
        "La revisión Wave W.10.5-safe de Animal Crossing: New Horizons puede compilarse localmente desde tu propia copia Switch v1.0.0 (con ACNH Wii U Builder 1.5.3 o Parhelio Launcher 1.5.3). Construida sobre W.9 + W.10.2-safe + W.10.3-safe + correcciones de estabilidad en prólogo, SaveMgr y audio W.10.4-safe, funciona a 18.7–21.8 FPS en una Wii U real.",
      sections: [
        {
          heading: "Rendimiento en Wii U real, 13 módulos Cafe OS y 2 278 HLE en C",
          body: "En consola Wii U física promedia 18.70 FPS en exteriores (hasta 20.55 FPS), 21.75 FPS en interiores/tienda y 21.10 FPS en la pantalla de título con 23 MiB libres de MEM2. El código de Switch v1.0.0 está recompilado estáticamente en 13 módulos Cafe OS (149 716 funciones) con SMP Espresso de 3 núcleos y 2 278 HLE nativos únicos en C (verificados a 0-ULP en Unicorn, 5 655+ instrucciones Paired-Singles SIMD). El conjunto de herramientas reutilizable se publicó en el repositorio independiente switch-wiiu-recomp.",
        },
        {
          heading: "7 459 shaders GX2, salida 576p, audio y 3 paquetes WRFX v2",
          body: "La GPU Latte ejecuta 7 459 shaders GX2 compilados con Direct 576p HW Scanout. El guardado asíncrono tarda 0.33–0.43 s, los 582/582 archivos .bars usan IMA-ADPCM por hardware (stale=0) y los 66 793 archivos RomFS están en 3 paquetes WRFX v2 .pak (3 352.8 MiB).",
        },
      ],
      changelog: [
        "Compilación local WUP Wave W.10.5-safe (BYOA): núcleo W.9 + W.10.2-safe + W.10.3-safe + correcciones de prólogo, SaveMgr y audio W.10.4-safe",
        "En Wii U real: 18.70 FPS prom. en exteriores (hasta 20.55 FPS), 21.75 FPS en tienda/interiores, 21.10 FPS título, 23 MiB MEM2 libre",
        "13 módulos Cafe OS (149 716 funciones), SMP 3 núcleos, 2 278 HLE C únicos (0-ULP Unicorn, 5 655+ Paired-Singles SIMD); herramientas en switch-wiiu-recomp",
        "7 459 shaders GX2, Direct 576p HW Scanout; guardado async 0.33–0.43 s, 582/582 .bars IMA-ADPCM (stale=0), 66 793 archivos en 3 WRFX v2 (3 352.8 MiB)",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin (Wave 11–13) — Windows 11 ARM64 nativo en M4 y M2: GPU 3D, NPU, seguridad EL2 y FEAT_NV2",
      intro:
        "Al 16 de diciembre de 2026 (commit f107c09), AsiWin cuenta con arranque nativo verificado en hardware real de Windows 11 ARM64 en Apple M4 (Mac16,13 / T8132) y Apple M2 (Mac14,2 / T8112), logrando un arranque en frío UEFI RELEASE silencioso en 14.5 s y 0 errores en el Administrador de dispositivos. Todavía no existe un instalador descargable; el proyecto se distribuye únicamente como código abierto bajo licencia MIT.",
      sections: [
        {
          heading: "Wave 11 en M4: gráficos 3D AppleAgxWddm, NPU y periféricos",
          body: "Wave 11 integra la pila gráfica y de periféricos en Apple M4 físico (Mac16,13 / T8132): controlador 3D AppleAgxWddm 0.1.895.14 con Vulkan 1.4 Honeykrisp, AuroraD3D11 nativo y AuroraD3D12 (ARM64X), DirectScanout/MPO3, envío de comandos GPU 66× más rápido y ajuste de VRAM Pure-UMA. También funcionan la NPU MCDM AppleAne 2.0.7.2 (38 TOPS), la cámara HD/12MP a todo color en vivo (AppleIsp 1.0.0.22), la captura de 3 micrófonos AOP (AppleAudio 1.0.0.33), la retroiluminación de teclado FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight) y el escalado CPPC v3 con apagado limpio mediante PMU (ApplePower 1.0.0.27).",
        },
        {
          heading: "Wave 12–13: seguridad EL2 y virtualización anidada FEAT_NV2",
          body: "Wave 12 refuerza el aislamiento en EL2 mediante un cortafuegos LBA para ANS2 que separa macOS APFS, Recovery y GPT de Windows, un AEAD Vault de 64 MiB, bloqueo DART DMA y protección W^X de 16 KiB, fTPM 2.0 con Secure Boot y Auth NVRAM, caja negra RAMOOPS y reversión A/B firmada con Ed25519. En Wave 13 arrancó en vivo sobre Apple M4 el motor de virtualización anidada FEAT_NV2 destinado a Hyper-V y WSL2.",
        },
        {
          heading: "Repositorio abierto MIT y brechas pendientes",
          body: "Por ahora no hay instalador descargable: el código fuente está disponible exclusivamente en el repositorio abierto MIT github.com/Nikita56792/asiwin. Entre las tareas pendientes figuran la firma WHQL oficial para sistemas antitrampas y HVCI, la salida de vídeo externa por DisplayPort/USB4 y el bring-up en hardware Apple M4 Max/Pro y M3.",
        },
      ],
      changelog: [
        "Corte del 16 dic. (f107c09): Windows 11 ARM64 nativo verificado en vivo en Apple M4 (Mac16,13 / T8132) y M2 (Mac14,2 / T8112) — arranque en frío UEFI RELEASE silencioso en 14.5 s, 0 errores en Administrador de dispositivos",
        "Wave 11 (GPU y NPU en M4): 3D AppleAgxWddm 0.1.895.14, Vulkan 1.4 Honeykrisp, AuroraD3D11 nativo y AuroraD3D12 ARM64X, DirectScanout/MPO3, envío GPU 66× más rápido, ajuste VRAM Pure-UMA, NPU MCDM AppleAne 2.0.7.2 (38 TOPS)",
        "Wave 11 (periféricos y energía): cámara HD/12MP a todo color en vivo (AppleIsp 1.0.0.22), captura 3-mic AOP (AppleAudio 1.0.0.33), retroiluminación FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), escalado CPPC v3 y apagado PMU limpio (ApplePower 1.0.0.27)",
        "Wave 12 (seguridad EL2): cortafuegos LBA ANS2 aislando macOS APFS/Recovery/GPT, AEAD Vault de 64 MiB, bloqueo DART DMA y W^X de 16 KiB, fTPM 2.0 + Secure Boot + Auth NVRAM, caja negra RAMOOPS y reversión A/B Ed25519",
        "Wave 13 y estado: motor FEAT_NV2 arrancado en vivo en Apple M4 para Hyper-V/WSL2; sin instalador descargable todavía — solo repositorio abierto MIT github.com/Nikita56792/asiwin; pendiente: firma WHQL (antitrampas/HVCI), DP/USB4 externo, bring-up M4 Max/Pro y M3",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 Open Core y Epidaurus 0.2.0 — kext build 13 (BSD), pruebas en M4 Max y 0 GPL",
      intro:
        "Ambas aplicaciones nativas de Parhelio para Apple Silicon reciben actualizaciones de diciembre, incluido el paso de Kraken 0.4.0 al modelo Open Core el 17 de diciembre y una batería completa de mediciones en un MacBook Pro con M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0 Open Core: kext build 13 (100 % BSD), 0 GPL y 6.7 GB/s",
          body: "La compilación del 17 de diciembre de Kraken-0.4.0.pkg (10.2 MB / 10 743 471 B, minos 14.0 en kraken, kraken-nfs y Kraken.app, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4) adopta el modelo Open Core: kraken-core, la CLI kraken, kraken-nfs, benchmarks y documentación están bajo Apache-2.0; KrakenFS.kext build 13 + mount_krakenfs es 100 % BSD (BSD-3-Clause / BSD-2-Clause, reimplementación clean-room de fuse_locking.c y fuse_nodehash.{h,c} sobre KPI públicos de macOS, 0 APSL-2.0 y 0 libfuse); y la GUI Kraken.app (barra de menús, Disk Map, Free Up Space, Finder Service, Preferences, Setup Wizard) junto al instalador son propietarios (LICENSE-COMMERCIAL.txt junto a LICENSE, NOTICE y THIRD_PARTY_NOTICES.txt; binarios oficiales gratuitos para uso personal en Parhelio). La pila de terceros es 100 % permisiva (0 GPL/LGPL/AGPL/APSL): la conversión sin pérdida JPEG → JPEG XL usa libjxl 0.13.0 mediante jxl-codec-sys (BSD-3-Clause + Google Patents Grant en lugar de jpegxl-sys GPL) y se eliminó el antiguo prototipo fuse/ (macFUSE/LGPL). La verificación incluye 303 pruebas automatizadas (0 fallos), 79/79 escenarios de fallo/disco lleno y 246/246 comprobaciones KPI. En M4 Max la lectura en frío monohilo logra 6.4–6.7 GB/s vía kext (STATFS 0.08–0.17 ms) y 3.7–4.7 GB/s por NFS con FastUnpack (LRU 2 GiB), mientras APFS Fast Compress (LZBITMAP) alcanza hasta 14.0 GB/s multihilo. En 85 días de uso continuo en producción (registros hasta el 10 de diciembre en build 12), 469.17 GB bajaron a 180.73 GB (2.60× en 2 207 970 archivos: Office 4.41×, HEVC/ZIP 1.00–1.05×) con 0 archivos perdidos o dañados y 0 errores tras un scrub completo de 3 928 136 chunks.",
        },
        {
          heading: "Epidaurus 0.2.0: Dolby Vision Profile 5 en Metal, FFmpeg 9.0.2 LGPL sin GPL y pruebas en M4 Max",
          body: "El DMG portable Epidaurus-0.2.0.dmg baja a 26.9 MB (28 236 673 B, ~18.2K LOC, 103/103 tests PASS) con una compilación limpia LGPL-3.0-or-later de FFmpeg 9.0.2 (96 dylib permisivas/LGPL, 0 dylib GPL). Incorpora Dolby Vision Profile 5 (IPTPQc2 → LMS → BT.2020 PQ mediante shader de cómputo Metal propio con RPU AVDOVIMetadata) junto a Profiles 8.x/7, HDR10, HDR10+ y HLG. En M4 Max decodifica 4K 10-bit HEVC HDR10 a 473.8 fps, 4K 10-bit AV1 a 418.1 fps (dav1d SW 216.7 fps) y 4K60 VVC a 167 fps, con deriva A/V de 0.0 ms, latencia CoreAudio de 4 ms, salto de núcleo de 1–4 ms y TrueHD Atmos de 16 objetos → Apple HRTF HQ / 7.1.4 + 3D DSP (12 obj) + HTDemucs 6-stem IA (14 obj, ~7.3× tiempo real).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (17 dic., 10.2 MB / 10 743 471 B, minos 14.0, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4): modelo Open Core — núcleo/CLI/NFS (Apache-2.0), KrakenFS.kext build 13 (100 % BSD), GUI propietaria Kraken.app (LICENSE-COMMERCIAL.txt; compilaciones oficiales gratuitas para uso personal)",
        "Pila 100 % permisiva (0 GPL/LGPL/AGPL/APSL): fuse_locking.c y fuse_nodehash.{h,c} clean-room sobre KPI públicos de macOS (0 APSL/libfuse), libjxl 0.13.0 vía jxl-codec-sys (BSD-3-Clause en lugar de jpegxl-sys GPL), eliminado el prototipo fuse/ (macFUSE/LGPL)",
        "Verificación y M4 Max: 303 pruebas automatizadas (0 fallos), 79/79 escenarios de fallo/disco lleno, 246/246 comprobaciones KPI; kext cold read 6.4–6.7 GB/s (STATFS 0.08–0.17 ms), NFS + FastUnpack 2 GiB LRU 3.7–4.7 GB/s, APFS Fast Compress LZBITMAP hasta 14.0 GB/s",
        "85 días de uso de Kraken en producción (registros hasta el 10 dic. en build 12): 469.17 → 180.73 GB (2.60×, 2 207 970 archivos, Office 4.41×, HEVC/ZIP 1.00–1.05×), 0 archivos perdidos y 0 errores de scrub en 3 928 136 chunks",
        "Epidaurus-0.2.0.dmg (26.9 MB / 28 236 673 B, ~18.2K LOC, 103/103 tests, FFmpeg 9.0.2 LGPL con 0 dylib GPL): Dolby Vision Profile 5 (Metal IPTPQc2), 4K HEVC 473.8 fps, 4K AV1 418.1 fps (dav1d 216.7 fps), 4K60 VVC 167 fps, deriva 0.0 ms, CoreAudio 4 ms, core seek 1–4 ms, Atmos 16 obj + HTDemucs (~7.3×)",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55): altavoz de Wii Remote, vibración y skinning optimizado",
      intro:
        "Build 127 / title_version 55 puede compilarse localmente desde tu copia de PC en formatos Aroma .wuhb y WUP Installer, con 472 archivos verificados y ejecutable game.rpx de 3.96 MiB (4 156 605 B).",
      sections: [
        {
          heading: "Altavoz de Wii Remote, vibración de 3 niveles e IR más preciso",
          body: "La salida nativa al altavoz del Wii Remote (wii_remote_speaker.h) codifica Yamaha ADPCM de 4 bits a 3 kHz mediante WENCGetEncodeData en Core 2 junto a 327 flujos IMA-ADPCM (128.7 MB). La vibración VPAD/WPAD de 3 niveles (BlankShot, LiveShot, PlayerHit) incorpora la opción VIBRATION en los 17 archivos .loc (247 claves), y la zona muerta IR se ajustó a 1.2 px.",
        },
        {
          heading: "Skinning estático en 0.00 ms, reutilización VBO TV→DRC y privacidad 1v1",
          body: "El skinning en CPU Espresso incorpora Node::localTransformVersion_, reduciendo a 0.00 ms el coste en manos estáticas mientras el pase DRC reutiliza el VBO del televisor. El multijugador local TV + GamePad protege la Lupa en 1v1 (inspecting_shell_fp) y ya se planifica un modo por turnos para 4 jugadores.",
        },
      ],
      changelog: [
        "Build 127 / v55: game.rpx 4 156 605 B (3.96 MiB), formatos de salida Aroma .wuhb (~303 MB) y WUP Installer (~313 MB), 472 archivos verificados",
        "Altavoz nativo Wii Remote (wii_remote_speaker.h, Yamaha ADPCM 4-bit 3 kHz vía WENCGetEncodeData en Core 2) + 327 flujos IMA-ADPCM (128.7 MB)",
        "Vibración VPAD/WPAD de 3 niveles (BlankShot / LiveShot / PlayerHit), ajuste VIBRATION en los 17 .loc (247 claves) y zona muerta IR 1.2 px",
        "Node::localTransformVersion_ (0.00 ms manos estáticas), reutilización VBO TV→DRC, privacidad de Lupa (inspecting_shell_fp) y modo por turnos de 4 jugadores previsto",
      ],
    },
    "slime-rancher-v45": {
      title:
        "Slime Rancher — compilación v45: Safe2ndSaveRAM, OnscreenTV-CAS y mapa 854×480",
      intro:
        "Está disponible la compilación v45 para empaquetado WUP local desde tu copia PC v1.2.2 (22 archivos .app, 57 FST, AES/TMD/H0–H3/FST PASS) con meta/bootSound.btsnd (2.91 MB) y mejoras clave de memoria y render.",
      sections: [
        {
          heading: "50 736 métodos Full-AOT, 4 184 shaders y revisión de level3",
          body: "Compila 50 736 / 50 736 métodos Full-AOT en Assembly-CSharp (54 343 en 4 DLL) y 4 184 shaders GX2 nativos (3 169 PS + 1 015 VS, con Luma CAS de 704 B). El batching de level3 baja de 26 280 a 2 988 lotes (-23 292 draw calls, -106 570 objetos muertos), corrige LOD0 en Ruinas/Bóvedas y combina 31.5 % de oclusión WPVS con audio diferido de 3 niveles (97 + 439 + 47).",
        },
        {
          heading: "FastAnimAsyncLoad v45, Safe2ndSaveRAM, mapa 854×480 y hoja de ruta",
          body: "FastAnimAsyncLoad v45 en 4 etapas y Safe2ndSaveRAM eliminan el slab artificial de Boehm para recargas de partida más fiables. La TV ejecuta OnscreenTV-CAS (WiiUCasPresentBlit) y el GamePad muestra el mapa táctil nativo DRC MapUI 854×480 (7.5–30 Hz). En Wii U real persisten caídas a 20–26 FPS en escenas densas y texturas ausentes puntuales; está prevista la actualización de base PC 1.2.2 → 1.3.0.",
        },
      ],
      changelog: [
        "Compilación v45 en formato WUP Installer (~918 MB de salida, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2.91 MB)",
        "50 736 / 50 736 Full-AOT Assembly-CSharp (54 343 en 4 DLL), 4 184 shaders GX2 (3 169 PS + 1 015 VS, 704 B Luma CAS)",
        "Batching level3 26 280 → 2 988 (-23 292 draw calls, -106 570 objetos muertos), fix LOD0 Ruins/Vaults, WPVS 31.5 %, audio diferido en 3 niveles (97 + 439 + 47)",
        "FastAnimAsyncLoad v45 en 4 etapas, Safe2ndSaveRAM (sin slab Boehm artificial), OnscreenTV-CAS (WiiUCasPresentBlit), DRC MapUI 854×480 (7.5–30 Hz); prevista actualización PC 1.2.2 → 1.3.0",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — compilación de diciembre v688: SeparateGamePad por defecto y DLC en segundo plano",
      intro:
        "La compilación de diciembre v688 de la reconstrucción en C++ (Minecraft.Client.rpx: 8.95 MB / 9 380 635 B desde 3 753 .cpp, 3 873 .hpp y 143 .h con RedHills Clang 19 + LLVM 22 + WUT) se compila localmente desde tu copia del juego en Aroma .wuhb o WUP Installer.",
      sections: [
        {
          heading: "SeparateGamePad por defecto y entrada fluida del J2 desde Off-TV",
          body: "Los perfiles nuevos activan SeparateGamePad por defecto (GameSettings.cpp bit 17/6). El jugador 2 puede unirse sin cortes incluso si la partida empezó en Off-TV: IsDrcPreventingSplitscreen() y ShowGamePadMirrorWhileJoining() cambian el GamePad a su propia vista sin reiniciar el mundo.",
        },
        {
          heading: "Precarga asíncrona de DLC, CAS 1080p y cuota nn::save de 512 MB",
          body: "El montaje de DLC instalados corre en segundo plano dentro de CStorage::MountInstalledDLC_thread() en bloques de 64 KB hasta 16 MiB. Se mantienen el reescalado 1080p AMD CAS (sharpness=0.38) y la cuota nn::save de 512 MB (límite de 480 MB, hasta 99 mundos).",
        },
      ],
      changelog: [
        "Minecraft.Client.rpx (8.95 MB / 9 380 635 B, 3 753 .cpp, 3 873 .hpp, 143 .h, RedHills Clang 19 + LLVM 22 + WUT)",
        "Formatos locales BYOA: Aroma .wuhb y WUP Installer (desde tu copia v688)",
        "SeparateGamePad activado por defecto en perfiles nuevos (GameSettings.cpp bit 17/6) y unión fluida del J2 desde Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Precarga asíncrona de DLC en CStorage::MountInstalledDLC_thread() (bloques de 64 KB hasta 16 MiB), 1080p AMD CAS (0.38) y cuota nn::save de 512 MB (límite 480 MB, hasta 99 mundos)",
      ],
    },
  },

  ja: {
    "slime-rancher-v46": {
      title:
        "Slime Rancher v46 & Parhelio Launcher 1.5.3 — 起動時 NaN フリーズとロード画面ロゴ修正",
      intro:
        "Slime Rancher v46（生成 WUP パッケージ：962,473,700 B / 917.9 MiB、SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94）と、Parhelio Launcher 1.5.3 および全 4 種のスタンドアロン Wii U ビルダー 1.5.3 を公開しました。",
      sections: [
        {
          heading: "Wii U 実機で Monomi Park ロゴ後に無限停止する NaN バグを修正",
          body: "v45 では Wii U 実機で Monomi Park ロゴ表示後に断続的な無限フリーズが発生することがありました。原因は splashFadeInWaitTime = 0.0f により Time.deltaTime == 0 のフレームで CompanyLogoScene::Update() State 5 が 0/0 = NaN を生成していた点にあり、v46 で完全に解消しています。",
        },
        {
          heading: "ロード画面の「Slime Rancher」ロゴ表示修正と v1.5.3 リリース",
          body: "v46 では StandaloneStart で同期 MainMenu ロードを開始する前に VSync 同期の 3 フレーム待機を行うことで、ロード画面に「Slime Rancher」ロゴが正しく表示されるように修正しました。Parhelio Launcher および全 4 種のスタンドアロンビルダー（ACNH / Minecraft / Buckshot Roulette / Slime Rancher）も、v1.5.2 の全修正を維持したまま Slime Rancher v46 のチェックサム・メタデータに対応した v1.5.3 へ更新しています。",
        },
      ],
      changelog: [
        "Slime Rancher v46 NoLog（SlimeRancher_WiiU_NoLog-WUP.zip：962,473,700 B / 917.9 MiB、SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94）",
        "Wii U 実機で Monomi Park ロゴ直後に断続的に発生する無限停止を修正（Time.deltaTime == 0 かつ splashFadeInWaitTime = 0.0f 時に CompanyLogoScene::Update() State 5 で 0/0 = NaN が発生する問題）",
        "StandaloneStart で同期 MainMenu ロード前に 3 VSync フレーム待機することで、ロード画面の「Slime Rancher」ロゴ欠落を修正",
        "Parhelio Launcher 1.5.3 および全 4 種のスタンドアロンビルダー 1.5.3 を Slime Rancher v46 チェックサム・メタデータへ更新（v1.5.2 の全修正を維持）",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave W.10.5-safe リリース：Wii U 実機で 18.7–21.8 FPS",
      intro:
        "Animal Crossing: New Horizons の Wave W.10.5-safe を、ご自身の正規 Switch v1.0.0 コピーからローカルビルド（ACNH Wii U Builder 1.5.3 または Parhelio Launcher 1.5.3）できるようになりました。W.9 コア + W.10.2-safe + W.10.3-safe に加え、W.10.4-safe のプロローグ・SaveMgr・音声安定化修正を統合し、Wii U 実機で 18.7–21.8 FPS で動作します。",
      sections: [
        {
          heading: "Wii U 実機での動作、13 Cafe OS モジュール、2,278 C HLE",
          body: "Wii U 実機では屋外平均 18.70 FPS（最大 20.55 FPS）、テント・屋内 21.75 FPS、タイトル画面 21.10 FPS を記録し、空き MEM2 は 23 MiB を維持しています。Switch v1.0.0 のコードは 13 個の Cafe OS モジュール（149,716 関数）へ静的リコンパイルされ、3 コア Espresso SMP と 2,278 個の固有 C HLE（Unicorn で 0-ULP 検証済み、Paired-Singles SIMD 5,655+ 命令）を搭載しています。汎用リコンパイルツール群は別リポジトリ switch-wiiu-recomp として公開しています。",
        },
        {
          heading: "7,459 GX2 シェーダー、576p 出力、音声、3 つの WRFX v2 パック",
          body: "Latte GPU 向けに 7,459 本の GX2 シェーダーと Direct 576p HW Scanout を実装しています。非同期セーブは 0.33–0.43 秒、582/582 の .bars 音声アーカイブはハードウェア IMA-ADPCM（stale=0）、66,793 個の RomFS ファイルは 3 つの WRFX v2 .pak（3,352.8 MiB）に格納しています。",
        },
      ],
      changelog: [
        "Wave W.10.5-safe ローカル WUP ビルド（BYOA）：W.9 コア + W.10.2-safe + W.10.3-safe + W.10.4-safe プロローグ・SaveMgr・音声安定化修正",
        "Wii U 実機計測：屋外平均 18.70 FPS（最大 20.55 FPS）、テント・屋内 21.75 FPS、タイトル 21.10 FPS、空き MEM2 23 MiB",
        "13 Cafe OS モジュール（149,716 関数）、3 コア SMP、固有 C HLE 2,278 個（0-ULP Unicorn、Paired-Singles SIMD 5,655+）；ツール群を switch-wiiu-recomp へ分離",
        "GX2 シェーダー 7,459 本、Direct 576p HW Scanout；非同期セーブ 0.33–0.43 秒、582/582 .bars IMA-ADPCM（stale=0）、66,793 ファイルを 3 WRFX v2（3,352.8 MiB）に格納",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin（Wave 11–13）— M4 / M2 ネイティブ Windows 11 ARM64：3D GPU、NPU、EL2 セキュリティ、FEAT_NV2",
      intro:
        "2026 年 12 月 16 日時点（コミット f107c09）で、AsiWin は Apple M4（Mac16,13 / T8132）および Apple M2（Mac14,2 / T8112）実機でのネイティブ Windows 11 ARM64 起動を検証済みです。サイレント構成の RELEASE UEFI でコールドブート 14.5 秒、デバイスマネージャーのエラーは 0 件に達しています。ダウンロード可能なインストーラーはまだ提供しておらず、MIT ライセンスのオープンソースリポジトリとして公開しています。",
      sections: [
        {
          heading: "M4 向け Wave 11：AppleAgxWddm 3D グラフィックス、NPU、周辺機器",
          body: "Wave 11 では Apple M4 実機（Mac16,13 / T8132）上のグラフィックスおよび周辺機器スタックを整備しました。3D ドライバー AppleAgxWddm 0.1.895.14 に加え、Vulkan 1.4 Honeykrisp、ネイティブ AuroraD3D11・AuroraD3D12（ARM64X）、DirectScanout/MPO3、66× 高速化した GPU コマンド投入、Pure-UMA 向け VRAM チューニングが稼働します。さらに MCDM NPU ドライバー AppleAne 2.0.7.2（38 TOPS）、フルカラー HD/12MP ライブカメラ（AppleIsp 1.0.0.22）、AOP 3 マイク録音（AppleAudio 1.0.0.33）、FPWM1 キーボードバックライト（AppleInput 1.0.0.19 + AsiKbdBacklight）、CPPC v3 周波数制御とクリーンな PMU 電源オフ（ApplePower 1.0.0.27）に対応しました。",
        },
        {
          heading: "Wave 12–13：EL2 セキュリティ強化と FEAT_NV2 ネスト仮想化",
          body: "Wave 12 では EL2 ハイパーバイザー層を強化し、macOS の APFS・Recovery・GPT 領域を隔離する ANS2 LBA ファイアウォール、64 MiB AEAD Vault、DART DMA ロックダウンと 16 KiB W^X、fTPM 2.0 + Secure Boot + Auth NVRAM、RAMOOPS ブラックボックス、Ed25519 署名付き A/B ロールバックを実装しました。Wave 13 では Hyper-V / WSL2 向けの Apple M4 FEAT_NV2 ネスト仮想化エンジンが実機でライブ起動しています。",
        },
        {
          heading: "MIT オープンソースリポジトリと残課題",
          body: "現時点で配布用インストーラーのダウンロードは用意しておらず、公開物は MIT ライセンスのオープンソースリポジトリ（github.com/Nikita56792/asiwin）のみです。残る課題として、カーネルアンチチートや HVCI に必要な公式 WHQL ドライバー署名、外部 DisplayPort / USB4 映像出力、Apple M4 Max/Pro および M3 の実機 bring-up が挙げられます。",
        },
      ],
      changelog: [
        "12 月 16 日リビジョン（f107c09）：Apple M4（Mac16,13 / T8132）および M2（Mac14,2 / T8112）でネイティブ Windows 11 ARM64 実機検証 — サイレント RELEASE UEFI コールドブート 14.5 秒、デバイスマネージャーエラー 0 件",
        "Wave 11（M4 GPU・NPU）：3D AppleAgxWddm 0.1.895.14、Vulkan 1.4 Honeykrisp、ネイティブ AuroraD3D11・AuroraD3D12 ARM64X、DirectScanout/MPO3、GPU submit 66× 高速化、Pure-UMA VRAM チューニング、MCDM NPU AppleAne 2.0.7.2（38 TOPS）",
        "Wave 11（周辺機器・電源）：フルカラー HD/12MP ライブカメラ（AppleIsp 1.0.0.22）、AOP 3 マイク録音（AppleAudio 1.0.0.33）、FPWM1 キーボードバックライト（AppleInput 1.0.0.19 + AsiKbdBacklight）、CPPC v3 スケーリング・クリーンな PMU 電源オフ（ApplePower 1.0.0.27）",
        "Wave 12（EL2 セキュリティ）：macOS APFS/Recovery/GPT を隔離する ANS2 LBA ファイアウォール、64 MiB AEAD Vault、DART DMA ロックダウン・16 KiB W^X、fTPM 2.0 + Secure Boot + Auth NVRAM、RAMOOPS ブラックボックス、Ed25519 A/B ロールバック",
        "Wave 13・現状：Apple M4 実機で Hyper-V/WSL2 向け FEAT_NV2 エンジンがライブ起動；インストーラー配布はまだなく MIT リポジトリ（github.com/Nikita56792/asiwin）のみ公開；残課題は WHQL 署名（アンチチート/HVCI）、外部 DP/USB4、M4 Max/Pro・M3 bring-up",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 Open Core & Epidaurus 0.2.0 — kext build 13（BSD）、M4 Max 実測、ゼロ GPL",
      intro:
        "Parhelio の Apple Silicon 向けネイティブ Mac アプリ 2 本に 12 月アップデートを公開し、12 月 17 日の Kraken 0.4.0 Open Core 移行と M4 Max 搭載 MacBook Pro での実機ベンチマークを完了しました。",
      sections: [
        {
          heading: "Kraken 0.4.0 Open Core：kext build 13（100% BSD）、ゼロ GPL、6.7 GB/s",
          body: "12 月 17 日再ビルド版の Kraken-0.4.0.pkg（10.2 MB / 10,743,471 B、kraken・kraken-nfs・Kraken.app すべて minos 14.0、SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4）より Open Core モデルへ移行しました。kraken-core・CLI kraken・kraken-nfs・ベンチマーク・ドキュメントは Apache-2.0、KrakenFS.kext build 13 + mount_krakenfs は公開 macOS KPI 上で fuse_locking.c と fuse_nodehash.{h,c} をクリーンルーム再実装した 100% BSD（BSD-3-Clause / BSD-2-Clause、APSL-2.0 および libfuse ゼロ）、デスクトップ GUI の Kraken.app（メニューバー・Disk Map・Free Up Space・Finder Service・Preferences・Setup Wizard）およびインストーラーはプロプライエタリ（LICENSE-COMMERCIAL.txt を LICENSE・NOTICE・THIRD_PARTY_NOTICES.txt と同梱、Parhelio 配布の公式バイナリは個人利用無料）です。サードパーティ構成は 100% パーミッシブ（GPL/LGPL/AGPL/APSL ゼロ）となり、可逆 JPEG → JPEG XL は jxl-codec-sys 経由の libjxl 0.13.0（BSD-3-Clause + Google Patents Grant、GPL 版 jpegxl-sys を置換）へ移行し、旧 fuse/（macFUSE/LGPL）プロトタイプを削除しました。自動テスト 303 件（失敗 0）、障害・ディスク満杯シナリオ 79/79 件、KPI チェック 246/246 件を通過しています。M4 Max のシングルスレッド・コールドリードは kext で 6.4–6.7 GB/s（STATFS 0.08–0.17 ms）、NFS + FastUnpack（2 GiB LRU）で 3.7–4.7 GB/s、APFS Fast Compress（LZBITMAP）はマルチスレッドで最大 14.0 GB/s に到達。85 日間の実運用ログ（12 月 10 日まで build 12 で計測）では 469.17 GB を 180.73 GB（実効 2.60×、2,207,970 ファイル、Office 4.41×、HEVC/ZIP 1.00–1.05×）へ圧縮し、ファイル損失・破損 0 件、3,928,136 チャンクの全量 scrub でエラー 0 件でした。",
        },
        {
          heading: "Epidaurus 0.2.0：Metal 版 Dolby Vision Profile 5、ゼロ GPL の FFmpeg 9.0.2、M4 Max 実測",
          body: "ポータブル DMG の Epidaurus-0.2.0.dmg はクリーンな LGPL-3.0-or-later FFmpeg 9.0.2（パーミッシブ/LGPL dylib 96 本、GPL dylib 0 本）により 26.9 MB（28,236,673 B、約 18.2K LOC、103/103 テスト PASS）へ軽量化しました。Profile 8.x/7・HDR10・HDR10+・HLG に加え、独自 Metal GPU コンピュートシェーダー（IPTPQc2 → LMS → BT.2020 PQ、AVDOVIMetadata RPU 対応）による Dolby Vision Profile 5 を追加。M4 Max では 4K 10-bit HEVC HDR10 が 473.8 fps、4K 10-bit AV1 が 418.1 fps（dav1d SW 216.7 fps）、4K60 VVC が 167 fps、A/V ドリフト 0.0 ms、CoreAudio 遅延 4 ms、コアシーク 1–4 ms、16 オブジェクト TrueHD Atmos → Apple HRTF HQ / 7.1.4 + 3D DSP（12 obj）+ HTDemucs 6-stem AI（14 obj、約 7.3× 実時間）を達成しています。",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg（12 月 17 日、10.2 MB / 10,743,471 B、minos 14.0、SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4）：Open Core モデル — コア/CLI/NFS（Apache-2.0）、KrakenFS.kext build 13（100% BSD）、プロプライエタリ GUI Kraken.app（LICENSE-COMMERCIAL.txt、個人利用向け公式バイナリ無料）",
        "100% パーミッシブ構成（GPL/LGPL/AGPL/APSL ゼロ）：公開 macOS KPI での fuse_locking.c・fuse_nodehash.{h,c} クリーンルーム実装（APSL/libfuse ゼロ）、jxl-codec-sys 経由の libjxl 0.13.0（BSD-3-Clause、GPL jpegxl-sys を置換）、旧 fuse/（macFUSE/LGPL）プロトタイプ削除",
        "検証・M4 Max 実測：自動テスト 303 件（失敗 0）、障害・満杯シナリオ 79/79、KPI 検証 246/246；kext コールドリード 6.4–6.7 GB/s（STATFS 0.08–0.17 ms）、NFS + FastUnpack 2 GiB LRU 3.7–4.7 GB/s、APFS Fast Compress LZBITMAP 最大 14.0 GB/s",
        "Kraken 85 日間実運用（12 月 10 日まで build 12）：469.17 → 180.73 GB（2.60×、2,207,970 ファイル、Office 4.41×、HEVC/ZIP 1.00–1.05×）、損失・破損 0、3,928,136 チャンク scrub エラー 0",
        "Epidaurus-0.2.0.dmg（26.9 MB / 28,236,673 B、約 18.2K LOC、103/103 テスト、LGPL FFmpeg 9.0.2・GPL dylib 0）：Dolby Vision Profile 5（Metal IPTPQc2）、4K HEVC 473.8 fps、4K AV1 418.1 fps（dav1d 216.7 fps）、4K60 VVC 167 fps、A/V ドリフト 0.0 ms、CoreAudio 4 ms、コアシーク 1–4 ms、16-obj Atmos + HTDemucs（約 7.3×）",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55)：Wii リモコンスピーカー、振動、スキニング最適化",
      intro:
        "Build 127 / title_version 55 を所有 PC コピーからのローカルビルド（Aroma .wuhb / WUP Installer 両対応、検証済み 472 ファイル、game.rpx 4,156,605 B / 3.96 MiB）向けに公開しました。",
      sections: [
        {
          heading: "Wii リモコンスピーカー、3 段階振動、高精度 IR",
          body: "ネイティブの Wii リモコンスピーカー出力（wii_remote_speaker.h）を実装し、327 本の IMA-ADPCM ストリーム（128.7 MB）と並行して Core 2 上の WENCGetEncodeData で 3 kHz 4-bit Yamaha ADPCM をエンコードします。BlankShot / LiveShot / PlayerHit の 3 段階 VPAD/WPAD 振動を追加し、全 17 件の .loc（247 キー）に VIBRATION 設定を反映。Wii リモコン IR のデッドゾーンは 1.2 px まで詰めました。",
        },
        {
          heading: "0.00 ms 静止スキニング、TV→DRC VBO 再利用、1v1 プライバシー",
          body: "Espresso の CPU スキニングに Node::localTransformVersion_ を導入して静止時の手の計算を 0.00 ms に削減し、DRC パスでは TV 側 VBO を再利用します。TV + GamePad のローカル対戦では虫眼鏡使用時の弾薬秘匿（inspecting_shell_fp）に対応し、今後は 4 人ターン制モードも計画しています。",
        },
      ],
      changelog: [
        "Build 127 / v55：game.rpx 4,156,605 B（3.96 MiB）、出力形式 Aroma .wuhb（約 303 MB）・WUP Installer（約 313 MB）、検証済み 472 ファイル",
        "ネイティブ Wii リモコンスピーカー（wii_remote_speaker.h、Core 2 の WENCGetEncodeData による 3 kHz 4-bit Yamaha ADPCM）+ IMA-ADPCM 327 ストリーム（128.7 MB）",
        "3 段階 VPAD/WPAD 振動（BlankShot / LiveShot / PlayerHit）、全 17 .loc（247 キー）の VIBRATION 設定、IR デッドゾーン 1.2 px",
        "Node::localTransformVersion_（静止時の手 0.00 ms）、TV→DRC VBO 再利用、1v1 虫眼鏡秘匿（inspecting_shell_fp）、4 人ターン制モード計画",
      ],
    },
    "slime-rancher-v45": {
      title:
        "Slime Rancher — ビルド v45：Safe2ndSaveRAM、OnscreenTV-CAS、854×480 マップ",
      intro:
        "所有 PC v1.2.2 コピーからローカル WUP パッケージを生成できる 12 月ビルド v45（.app 22 件、FST 57 件、AES/TMD/H0–H3/FST PASS）を meta/bootSound.btsnd（2.91 MB）付きで公開しました。",
      sections: [
        {
          heading: "50,736 個の Full-AOT、4,184 シェーダー、level3 刷新",
          body: "Assembly-CSharp の 50,736 / 50,736 メソッドを完全 Full-AOT 化（4 ゲーム DLL 合計 54,343 メソッド）し、4,184 本のネイティブ GX2 シェーダー（3,169 PS + 1,015 VS、704 B Luma CAS）を搭載。level3 のバッチ処理は 26,280 → 2,988（-23,292 ドローコール、不要オブジェクト -106,570）へ削減し、遺跡・Vaults の LOD0 修正、31.5% の WPVS オクルージョン、3 段階遅延オーディオ（97 + 439 + 47）を統合しました。",
        },
        {
          heading: "FastAnimAsyncLoad v45、Safe2ndSaveRAM、854×480 マップ、今後の計画",
          body: "4 段階の FastAnimAsyncLoad v45 と Safe2ndSaveRAM により人工的な Boehm スラブを廃し、セーブ再読込の安定性を高めました。TV には OnscreenTV-CAS（WiiUCasPresentBlit）、GamePad にはネイティブ 854×480 DRC MapUI（7.5–30 Hz）を出力します。Wii U 実機では高負荷場面での 20–26 FPS 低下や稀なテクスチャ欠落が残っており、今後は PC ベース 1.2.2 → 1.3.0 への更新を予定しています。",
        },
      ],
      changelog: [
        "ビルド v45 WUP 出力（約 918 MB、22 .app、57 FST、AES/TMD/H0–H3/FST PASS）+ meta/bootSound.btsnd（2.91 MB）",
        "50,736 / 50,736 Full-AOT Assembly-CSharp（4 DLL 合計 54,343）、GX2 シェーダー 4,184 本（3,169 PS + 1,015 VS、704 B Luma CAS）",
        "level3 バッチ 26,280 → 2,988（-23,292 ドローコール、-106,570 不要オブジェクト）、Ruins/Vaults LOD0 修正、WPVS 31.5%、3 段階遅延オーディオ（97 + 439 + 47）",
        "4 段階 FastAnimAsyncLoad v45、Safe2ndSaveRAM（人工 Boehm スラブ廃止）、OnscreenTV-CAS（WiiUCasPresentBlit）、854×480 DRC MapUI（7.5–30 Hz）；PC 1.2.2 → 1.3.0 移行予定",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — 12 月ビルド v688：SeparateGamePad 既定化とバックグラウンド DLC",
      intro:
        "C++ 再構築版 Minecraft: Wii U Edition の 12 月ビルド v688（Minecraft.Client.rpx：8.95 MB / 9,380,635 B、3,753 .cpp・3,873 .hpp・143 .h を RedHills Clang 19 + LLVM 22 + WUT でビルド）を、所有コピーからのローカル生成（Aroma .wuhb / WUP Installer）向けに公開しました。",
      sections: [
        {
          heading: "SeparateGamePad の標準有効化と Off-TV からの P2 途中参加",
          body: "新規プロフィールでは SeparateGamePad が既定で有効化されます（GameSettings.cpp bit 17/6）。Off-TV プレイ開始後でも、IsDrcPreventingSplitscreen() と ShowGamePadMirrorWhileJoining() によりワールドを再起動せず P2 がスムーズに参加できます。",
        },
        {
          heading: "バックグラウンド DLC 先読み、1080p CAS、512 MB セーブ上限",
          body: "インストール済み DLC のマウントは CStorage::MountInstalledDLC_thread() による非同期バックグラウンド先読み（64 KB チャンク、最大 16 MiB）へ移行しました。TV 側の 1080p AMD CAS（sharpness=0.38）と nn::save の 512 MB クォータ（実上限 480 MB、最大 99 ワールド）も引き続き搭載しています。",
        },
      ],
      changelog: [
        "Minecraft.Client.rpx（8.95 MB / 9,380,635 B、3,753 .cpp、3,873 .hpp、143 .h、RedHills Clang 19 + LLVM 22 + WUT）",
        "ローカル BYOA 出力形式：Aroma .wuhb および WUP Installer（所有 v688 コピーから生成）",
        "新規プロフィールで SeparateGamePad 既定有効（GameSettings.cpp bit 17/6）と Off-TV からの P2 シームレス参加（IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining）",
        "CStorage::MountInstalledDLC_thread() による非同期 DLC 先読み（64 KB チャンク最大 16 MiB）、1080p AMD CAS（0.38）、nn::save 512 MB クォータ（480 MB 上限、最大 99 ワールド）",
      ],
    },
  },
};
