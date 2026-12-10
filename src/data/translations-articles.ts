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
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave Q10.5 and first run on retail Wii U (21–24 FPS)",
      intro:
        "The Wave Q10.5 build of Animal Crossing: New Horizons completed its first run on physical Wii U hardware: all scenes boot and hold roughly 21–24 FPS while staying within Cafe OS limits and passing every binary contract.",
      sections: [
        {
          heading: "13 Cafe OS modules, 78 HLEs, and 10/10 binary contracts",
          body: "The statically recompiled executable fits into acnh.rpx plus 12 .rpl modules totaling 162.18 MiB — under the 164 MiB ceiling in cos.xml. Native overrides now span 78 HLE files and 2,131 unique override PCs (2,074 main + 57 sdk). Automated binary contract checks pass 10/10 with 0 BAD_LWARX violations and a maximum stack frame of 12,784 B.",
        },
        {
          heading: "GX2 graphics, RomFS v2, and the road past 21–24 FPS",
          body: "Latte runs 4,299 GX2 shader pairs (wiiu_shaders.pak, 89 MiB, 0 compile errors) with 8-step dynamic resolution scaling (324p–576p) beneath a native 720p HUD, npc_rigid_reproject (>12u) for distant villagers, and preserved sky/cliff water reflections (256×144). All 66,793 RomFS files are packed into 3 WRFX v2 archives (~3.43 GiB). Physical Wii U testing shows ~21–24 FPS across scenes; next targets are steady 24–30 FPS and a future port of the latest update.",
        },
      ],
      changelog: [
        "acnh.rpx + 12 .rpl modules: 162.18 MiB within the 164 MiB cos.xml cap",
        "78 C HLE files / 2,131 unique override PCs (2,074 main + 57 sdk), 10/10 binary contracts PASS (0 BAD_LWARX, max stack 12,784 B)",
        "4,299 GX2 shader pairs (wiiu_shaders.pak 89 MiB, 0 errors), 8-step DRS (324p–576p) + 720p HUD, npc_rigid_reproject (>12u), and 256×144 water reflections",
        "66,793 RomFS files in 3 WRFX v2 paks (~3.43 GiB); ~21–24 FPS observed on physical Wii U, targeting stable 24–30 FPS and a future latest-update port",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 & Epidaurus 0.2.0 — M4 Max benchmarks, kext build 12, and new icon",
      intro:
        "Both native Apple Silicon Mac apps from Parhelio received December updates alongside a full hardware benchmark pass on a MacBook Pro with M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0: kext build 12, 85-day dogfooding, and 6.7 GB/s",
          body: "Kraken-0.4.0.pkg (10.2 MB / 10,698,936 B) introduces a new graphite-and-silver layered storage vector icon, boot-daemon, and KrakenFS.kext build 12 (attr-reply, complete-dirs, shared read locks, xattr negative cache; STATFS 0.08–0.17 ms). On M4 Max, single-thread cold reads hit 6.4–6.7 GB/s over the kext and 3.7–4.7 GB/s over NFS with FastUnpack (2 GiB LRU), while APFS Fast Compress (LZBITMAP) reaches up to 14.0 GB/s multi-threaded. Across 85 days of continuous dogfooding, 469.17 GB compacted to 180.73 GB (2.60× honest total across 2,207,970 files: Office 4.41×, HEVC/ZIP 1.00–1.05×) with 0 errors on a full scrub of 3,928,136 chunks.",
        },
        {
          heading: "Epidaurus 0.2.0: 4K HEVC/AV1/VVC on M4 Max and fresh UI frames",
          body: "Epidaurus v0.2.0 (31.7 MB, 18,174 LOC, 103/103 Rust tests PASS) decodes 4K HEVC Main 10 at 473.8 fps and 4K AV1 10-bit at 418.1 fps via VideoToolbox on M4 Max, while software VVdeC achieves 167 fps on 4K60 VVC with 55 ms live seek. The app page also adds three updated UI gallery captures (epidaurus-playback.webp, epidaurus-playlist.webp, epidaurus-audio.webp).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (10.2 MB / 10,698,936 B): new graphite/silver layered storage vector icon and boot-daemon",
        "KrakenFS.kext build 12 on M4 Max: 6.4–6.7 GB/s cold read (STATFS 0.08–0.17 ms), NFS + FastUnpack 2 GiB LRU 3.7–4.7 GB/s, APFS Fast Compress LZBITMAP up to 14.0 GB/s",
        "85 days Kraken dogfooding: 469.17 → 180.73 GB (2.60×, 2,207,970 files, Office 4.41×, HEVC/ZIP 1.00–1.05×), 0 scrub errors across 3,928,136 chunks",
        "Epidaurus v0.2.0 (31.7 MB, 18,174 LOC, 103/103 Rust tests): 4K HEVC Main 10 473.8 fps, 4K AV1 10-bit 418.1 fps, 4K60 VVC 167 fps, 55 ms live seek, and 3 new UI frames",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin 1.0.0-dev.1 — native Windows 11 ARM64 boot on M2 and M4 bring-up",
      intro:
        "The native Windows 11 ARM64 stack for Apple Silicon opened its public 1.0.0-dev.1 branch with a graphical installer and kicked off live bring-up on Apple M4.",
      sections: [
        {
          heading: "Installer 1.0.0-dev.1, thin EL2 hypervisor, and EDK2",
          body: "AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4,140,403 B / 3.95 MiB) ships as a SwiftUI wizard with Dry-Run safety mode alongside the dedicated asiwin.parhelio.ru portal. Underneath Windows runs the thin EL2 hypervisor unified-m1n1-win featuring vGICv3 (53/53 tests PASS), CRB vTPM 2.0, and VMID=1 isolation, paired with EDK2 AsiWinPkg and dynamic asi-acpigen across 7 SoC profiles.",
        },
        {
          heading: "Bare-metal M2 soak verification and Wave 32 on Apple M4",
          body: "On physical Apple M2 (Mac14,2 / T8112), live verification confirms 8-core SMP, a 32.7-minute soak test with 0 BugChecks, internal ANS2 NVMe (AppleAns), 2560×1664 Retina display, built-in keyboard/trackpad (AppleInput), and USB-C/PCIe. Between December 8 and 10, Wave 32 began live driver, ACPI, and hypervisor bring-up on Apple M4 (T8132 / Mac16,13), with verify_specs.py passing 18/18.",
        },
      ],
      changelog: [
        "Public AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4,140,403 B / 3.95 MiB, SwiftUI + Dry-Run) and asiwin.parhelio.ru",
        "Thin EL2 hypervisor unified-m1n1-win: vGICv3 53/53 PASS, CRB vTPM 2.0, VMID=1 isolation; EDK2 AsiWinPkg + asi-acpigen for 7 SoC profiles",
        "Bare-metal Apple M2 (Mac14,2 / T8112): 8-core SMP, 32.7 min soak (0 BugChecks), ANS2 NVMe (AppleAns), Retina 2560×1664, AppleInput, USB-C/PCIe",
        "Wave 32 (Dec 8–10): live Apple M4 (T8132 / Mac16,13) driver, ACPI, and hypervisor bring-up, verify_specs.py 18/18 PASS",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55): Wii Remote speaker, rumble, and skinning optimization",
      intro:
        "Build 127 / title_version 55 is out in both Aroma .wuhb (303 MB / 318,170,452 B) and WUP .zip (313 MB / 328,673,320 B) packages with 472 verified files and a 3.96 MiB (4,156,605 B) game.rpx executable.",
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
        "Build 127 / v55: game.rpx 4,156,605 B (3.96 MiB), .wuhb 303 MB (318,170,452 B), WUP .zip 313 MB (328,673,320 B), 472 verified files",
        "Native Wii Remote speaker (wii_remote_speaker.h, 3 kHz 4-bit Yamaha ADPCM via WENCGetEncodeData on Core 2) + 327 IMA-ADPCM streams (128.7 MB)",
        "3-tier VPAD/WPAD rumble (BlankShot / LiveShot / PlayerHit), VIBRATION toggle across all 17 .loc files (247 keys), and 1.2 px IR deadzone",
        "Node::localTransformVersion_ (0.00 ms static hands), TV→DRC VBO reuse, Magnifying Glass 1v1 privacy (inspecting_shell_fp), and planned 4-player turn-based mode",
      ],
    },
    "slime-rancher-v45-nolog": {
      title:
        "Slime Rancher — WUP build v45 NoLog: Safe2ndSaveRAM, OnscreenTV-CAS, and 854×480 map",
      intro:
        "December WUP release v45 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip, 918 MB / 962,475,312 B, 22 .app files, 57 FST entries, AES/TMD/H0–H3/FST PASS) ships with meta/bootSound.btsnd (2.91 MB) and major memory and rendering upgrades.",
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
        "SlimeRancher_WiiU_NoLog-WUP.zip (918 MB / 962,475,312 B, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2.91 MB)",
        "50,736 / 50,736 Full-AOT Assembly-CSharp (54,343 across 4 DLLs), 4,184 GX2 shaders (3,169 PS + 1,015 VS, 704 B Luma CAS)",
        "level3 batching 26,280 → 2,988 (-23,292 draw calls, -106,570 dead objects), Ruins/Vaults LOD0 fix, 31.5% WPVS, 3-tier deferred audio (97 + 439 + 47)",
        "4-stage FastAnimAsyncLoad v45, Safe2ndSaveRAM (no artificial Boehm slab), OnscreenTV-CAS (WiiUCasPresentBlit), native 854×480 DRC MapUI (7.5–30 Hz); PC 1.2.2 → 1.3.0 upgrade planned",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — December v688 build: default SeparateGamePad and background DLC",
      intro:
        "The December C++ reconstruction build v688 (Minecraft.Client.rpx: 8.95 MB / 9,380,635 B from 3,753 .cpp, 3,873 .hpp, and 143 .h via RedHills Clang 19 + LLVM 22 + WUT) is live in Aroma .wuhb (1.41 GB / 1,510,064,148 B) and WUP .zip (1.44 GB / 1,541,515,992 B).",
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
        "Two packages: .wuhb 1.41 GB (1,510,064,148 B) and WUP .zip 1.44 GB (1,541,515,992 B)",
        "SeparateGamePad enabled by default for new profiles (GameSettings.cpp bit 17/6) and seamless P2 join from Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Async background DLC preloading in CStorage::MountInstalledDLC_thread() (64 KB chunks up to 16 MiB), 1080p AMD CAS (0.38), and 512 MB nn::save quota (480 MB limit, up to 99 worlds)",
      ],
    },
  },

  de: {
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave Q10.5 und erster Lauf auf echter Wii U (21–24 FPS)",
      intro:
        "Build Wave Q10.5 von Animal Crossing: New Horizons absolvierte den ersten Lauf auf realer Wii-U-Hardware: Alle Szenen starten und halten rund 21–24 FPS innerhalb aller Cafe-OS-Limits und Binärverträge.",
      sections: [
        {
          heading: "13 Cafe-OS-Module, 78 HLEs und 10/10 Binärverträge",
          body: "Das statisch rekompilierte Programm umfasst acnh.rpx plus 12 .rpl-Module mit zusammen 162,18 MiB — unterhalb der 164-MiB-Grenze in cos.xml. Die nativen Überschreibungen umfassen 78 HLE-Dateien und 2.131 eindeutige Override-PCs (2.074 main + 57 sdk). Alle 10/10 Binärverträge bestehen mit 0 BAD_LWARX und maximal 12.784 B Stack-Frame.",
        },
        {
          heading: "GX2-Grafik, RomFS v2 und der Weg über 21–24 FPS hinaus",
          body: "Für Latte stehen 4.299 GX2-Shaderpaare (wiiu_shaders.pak, 89 MiB, 0 Fehler) bereit, kombiniert mit 8-stufigem DRS (324p–576p) unter einem nativen 720p-HUD, npc_rigid_reproject (>12u) für entfernte Bewohner und erhaltenen Himmel-/Klippen-Wasserreflexionen (256×144). 66.793 RomFS-Dateien liegen in 3 WRFX-v2-Paketen (~3,43 GiB). Auf echter Wii U laufen alle Szenen bei ~21–24 FPS; Ziel sind stabile 24–30 FPS sowie später das aktuelle Spiel-Update.",
        },
      ],
      changelog: [
        "acnh.rpx + 12 .rpl-Module: 162,18 MiB im 164-MiB-Limit von cos.xml",
        "78 C-HLE-Dateien / 2.131 eindeutige Override-PCs (2.074 main + 57 sdk), 10/10 Binärverträge PASS (0 BAD_LWARX, max. Stack 12.784 B)",
        "4.299 GX2-Shaderpaare (wiiu_shaders.pak 89 MiB, 0 Fehler), 8-Stufen-DRS (324p–576p) + 720p-HUD, npc_rigid_reproject (>12u) und Wasserreflexionen 256×144",
        "66.793 RomFS-Dateien in 3 WRFX-v2-Paketen (~3,43 GiB); ~21–24 FPS auf echter Wii U, Ziel 24–30 FPS und späteres Latest-Update-Porting",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 & Epidaurus 0.2.0 — M4-Max-Benchmarks, kext Build 12 und neues Icon",
      intro:
        "Beide nativen Apple-Silicon-Mac-Apps von Parhelio erhielten Dezember-Updates samt vollständigen Hardware-Messungen auf einem MacBook Pro mit M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0: kext Build 12, 85 Tage Dogfooding und 6,7 GB/s",
          body: "Kraken-0.4.0.pkg (10,2 MB / 10.698.936 B) bringt ein neues graphit-silbernes Vektor-Icon für Speicherebenen, boot-daemon und KrakenFS.kext Build 12 (attr-reply, complete-dirs, geteilte Lese-Locks, xattr-Negative-Cache; STATFS 0,08–0,17 ms). Auf dem M4 Max erreicht der Single-Thread-Cold-Read 6,4–6,7 GB/s über den kext und 3,7–4,7 GB/s per NFS mit FastUnpack (2 GiB LRU), während APFS Fast Compress (LZBITMAP) bis zu 14,0 GB/s im Multithreading liefert. Über 85 Tage Dauereinsatz schrumpften 469,17 GB auf 180,73 GB (ehrliche 2,60× bei 2.207.970 Dateien: Office 4,41×, HEVC/ZIP 1,00–1,05×) mit 0 Fehlern beim vollen Scrub über 3.928.136 Chunks.",
        },
        {
          heading: "Epidaurus 0.2.0: 4K HEVC/AV1/VVC auf M4 Max und neue UI-Ansichten",
          body: "Epidaurus v0.2.0 (31,7 MB, 18.174 LOC, 103/103 Rust-Tests PASS) dekodiert auf dem M4 Max 4K HEVC Main 10 mit 473,8 fps und 4K AV1 10-bit mit 418,1 fps über VideoToolbox sowie 4K60 VVC mit 167 fps über VVdeC bei 55 ms Live-Seek. Außerdem zeigt die App-Seite drei neue UI-Galeriebilder (epidaurus-playback.webp, epidaurus-playlist.webp, epidaurus-audio.webp).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (10,2 MB / 10.698.936 B): neues graphit-silbernes Vektor-Icon und boot-daemon",
        "KrakenFS.kext Build 12 auf M4 Max: 6,4–6,7 GB/s Cold Read (STATFS 0,08–0,17 ms), NFS + FastUnpack 2 GiB LRU 3,7–4,7 GB/s, APFS Fast Compress LZBITMAP bis 14,0 GB/s",
        "85 Tage Kraken-Dogfooding: 469,17 → 180,73 GB (2,60×, 2.207.970 Dateien, Office 4,41×, HEVC/ZIP 1,00–1,05×), 0 Scrub-Fehler bei 3.928.136 Chunks",
        "Epidaurus v0.2.0 (31,7 MB, 18.174 LOC, 103/103 Rust-Tests): 4K HEVC Main 10 473,8 fps, 4K AV1 10-bit 418,1 fps, 4K60 VVC 167 fps, 55 ms Live-Seek und 3 neue UI-Frames",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin 1.0.0-dev.1 — nativer Start von Windows 11 ARM64 auf M2 und M4-Start",
      intro:
        "Der native Windows-11-ARM64-Stack für Apple Silicon eröffnet den öffentlichen Zweig 1.0.0-dev.1 mit grafischem Installer und startet das Live-Bring-up auf Apple M4.",
      sections: [
        {
          heading: "Installer 1.0.0-dev.1, schlanker EL2-Hypervisor und EDK2",
          body: "AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4.140.403 B / 3,95 MiB) erscheint als SwiftUI-Assistent mit Dry-Run-Sicherheitsmodus samt eigenem Portal asiwin.parhelio.ru. Darunter läuft der schlanke EL2-Hypervisor unified-m1n1-win mit vGICv3 (53/53 PASS), CRB vTPM 2.0 und VMID=1-Isolation, kombiniert mit EDK2 AsiWinPkg und dynamischem asi-acpigen für 7 SoC-Profile.",
        },
        {
          heading: "Bare-Metal-M2-Dauertest und Wave 32 auf Apple M4",
          body: "Auf physischem Apple M2 (Mac14,2 / T8112) sind 8-Kern-SMP, 32,7 Minuten Soak-Test mit 0 BugChecks, internes ANS2-NVMe (AppleAns), Retina 2560×1664, Tastatur/Trackpad (AppleInput) sowie USB-C/PCIe live verifiziert. Vom 8. bis 10. Dezember startete Wave 32 das Treiber-, ACPI- und Hypervisor-Bring-up auf Apple M4 (T8132 / Mac16,13) bei 18/18 PASS in verify_specs.py.",
        },
      ],
      changelog: [
        "Öffentlicher AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4.140.403 B / 3,95 MiB, SwiftUI + Dry-Run) und asiwin.parhelio.ru",
        "Schlanker EL2-Hypervisor unified-m1n1-win: vGICv3 53/53 PASS, CRB vTPM 2.0, VMID=1-Isolation; EDK2 AsiWinPkg + asi-acpigen für 7 SoC-Profile",
        "Bare-Metal Apple M2 (Mac14,2 / T8112): 8-Kern-SMP, 32,7 Min. Soak (0 BugChecks), ANS2 NVMe (AppleAns), Retina 2560×1664, AppleInput, USB-C/PCIe",
        "Wave 32 (8.–10. Dez.): Live-Bring-up von Treibern, ACPI und Hypervisor auf Apple M4 (T8132 / Mac16,13), verify_specs.py 18/18 PASS",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55): Wii-Remote-Lautsprecher, Rumble und Skinning-Optimierung",
      intro:
        "Build 127 / title_version 55 ist als Aroma .wuhb (303 MB / 318.170.452 B) und WUP .zip (313 MB / 328.673.320 B) mit 472 geprüften Dateien und game.rpx (4.156.605 B / 3,96 MiB) veröffentlicht.",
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
        "Build 127 / v55: game.rpx 4.156.605 B (3,96 MiB), .wuhb 303 MB (318.170.452 B), WUP .zip 313 MB (328.673.320 B), 472 geprüfte Dateien",
        "Nativer Wii-Remote-Lautsprecher (wii_remote_speaker.h, 3 kHz 4-Bit Yamaha ADPCM per WENCGetEncodeData auf Core 2) + 327 IMA-ADPCM-Streams (128,7 MB)",
        "3-Stufen-VPAD/WPAD-Rumble (BlankShot / LiveShot / PlayerHit), VIBRATION in allen 17 .loc (247 Schlüssel) und 1,2-px-IR-Totzone",
        "Node::localTransformVersion_ (0,00 ms statische Hände), TV→DRC-VBO-Wiederverwendung, Lupen-Privatsphäre (inspecting_shell_fp) und geplanter 4-Spieler-Rundenmodus",
      ],
    },
    "slime-rancher-v45-nolog": {
      title:
        "Slime Rancher — WUP-Build v45 NoLog: Safe2ndSaveRAM, OnscreenTV-CAS und 854×480-Karte",
      intro:
        "Das Dezember-WUP v45 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip, 918 MB / 962.475.312 B, 22 .app-Dateien, 57 FST-Einträge, AES/TMD/H0–H3/FST PASS) erscheint inklusive meta/bootSound.btsnd (2,91 MB) und tiefgreifenden Speicher- und Render-Verbesserungen.",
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
        "SlimeRancher_WiiU_NoLog-WUP.zip (918 MB / 962.475.312 B, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2,91 MB)",
        "50.736 / 50.736 Full-AOT Assembly-CSharp (54.343 in 4 DLLs), 4.184 GX2-Shader (3.169 PS + 1.015 VS, 704 B Luma CAS)",
        "level3-Batching 26.280 → 2.988 (-23.292 Draw-Calls, -106.570 tote Objekte), Ruins/Vaults-LOD0-Fix, 31,5 % WPVS, 3-Tier-Deferred-Audio (97 + 439 + 47)",
        "4-stufiges FastAnimAsyncLoad v45, Safe2ndSaveRAM (ohne künstliches Boehm-Slab), OnscreenTV-CAS (WiiUCasPresentBlit), native 854×480 DRC-MapUI (7,5–30 Hz); PC 1.2.2 → 1.3.0 geplant",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — Dezember-Build v688: SeparateGamePad als Standard und Hintergrund-DLC",
      intro:
        "Der Dezember-Build v688 der C++-Rekonstruktion (Minecraft.Client.rpx: 8,95 MB / 9.380.635 B aus 3.753 .cpp, 3.873 .hpp und 143 .h via RedHills Clang 19 + LLVM 22 + WUT) steht als Aroma .wuhb (1,41 GB / 1.510.064.148 B) und WUP .zip (1,44 GB / 1.541.515.992 B) bereit.",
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
        "Zwei Pakete: .wuhb 1,41 GB (1.510.064.148 B) und WUP .zip 1,44 GB (1.541.515.992 B)",
        "SeparateGamePad für neue Profile standardmäßig aktiv (GameSettings.cpp Bit 17/6) und nahtloser P2-Beitritt aus Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Asynchrones DLC-Vorladen in CStorage::MountInstalledDLC_thread() (64-KB-Chunks bis 16 MiB), 1080p AMD CAS (0,38) und 512 MB nn::save (480 MB Limit, bis zu 99 Welten)",
      ],
    },
  },

  fr: {
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave Q10.5 et premier essai sur Wii U réelle (21–24 FPS)",
      intro:
        "La build Wave Q10.5 d'Animal Crossing: New Horizons a effectué son premier passage sur Wii U physique : toutes les scènes se lancent autour de 21–24 FPS tout en respectant les limites Cafe OS et l'ensemble des contrats binaires.",
      sections: [
        {
          heading: "13 modules Cafe OS, 78 HLE et 10/10 contrats binaires",
          body: "L'exécutable recompilé tient dans acnh.rpx et 12 modules .rpl pour 162,18 Mio au total — sous le plafond de 164 Mio de cos.xml. La couche native regroupe 78 fichiers HLE et 2 131 PC de substitution uniques (2 074 main + 57 sdk). La vérification des contrats binaires passe à 10/10 avec 0 erreur BAD_LWARX et une pile maximale de 12 784 o.",
        },
        {
          heading: "Graphismes GX2, RomFS v2 et objectif après 21–24 FPS",
          body: "Le GPU Latte exécute 4 299 paires de shaders GX2 (wiiu_shaders.pak, 89 Mio, 0 erreur) avec DRS sur 8 paliers (324p–576p) sous un HUD 720p natif, npc_rigid_reproject (>12u) pour les villageois lointains et des reflets ciel/falaises préservés sur l'eau (256×144). Les 66 793 fichiers RomFS sont regroupés en 3 archives WRFX v2 (~3,43 Gio). Sur Wii U réelle, le jeu tourne à ~21–24 FPS sur l'ensemble des scènes ; les prochaines étapes visent 24–30 FPS stables puis le portage de la dernière mise à jour.",
        },
      ],
      changelog: [
        "acnh.rpx + 12 modules .rpl : 162,18 Mio sous la limite de 164 Mio dans cos.xml",
        "78 fichiers C HLE / 2 131 PC de substitution uniques (2 074 main + 57 sdk), 10/10 contrats binaires PASS (0 BAD_LWARX, pile max 12 784 o)",
        "4 299 paires de shaders GX2 (wiiu_shaders.pak 89 Mio, 0 erreur), DRS 8 paliers (324p–576p) + HUD 720p, npc_rigid_reproject (>12u) et reflets d'eau 256×144",
        "66 793 fichiers RomFS dans 3 paks WRFX v2 (~3,43 Gio) ; ~21–24 FPS observés sur Wii U réelle, cap sur 24–30 FPS et portage ultérieur de la dernière version",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 & Epidaurus 0.2.0 — mesures M4 Max, kext build 12 et nouvelle icône",
      intro:
        "Les deux applications Mac natives Apple Silicon de Parhelio reçoivent leurs mises à jour de décembre accompagnées d'une campagne complète de mesures sur MacBook Pro M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0 : kext build 12, 85 jours de dogfooding et 6,7 Go/s",
          body: "Kraken-0.4.0.pkg (10,2 Mo / 10 698 936 o) apporte une nouvelle icône vectorielle graphite/argent à couches de stockage, boot-daemon et KrakenFS.kext build 12 (attr-reply, complete-dirs, verrous de lecture partagés, cache négatif xattr ; STATFS 0,08–0,17 ms). Sur M4 Max, la lecture froide monothread atteint 6,4–6,7 Go/s via le kext et 3,7–4,7 Go/s via NFS avec FastUnpack (LRU 2 Gio), tandis que Fast Compress APFS (LZBITMAP) grimpe jusqu'à 14,0 Go/s en multithread. Sur 85 jours de dogfooding continu, 469,17 Go ont été réduits à 180,73 Go (ratio réel 2,60× sur 2 207 970 fichiers : Office 4,41×, HEVC/ZIP 1,00–1,05×) avec 0 erreur lors d'un scrub complet de 3 928 136 blocs.",
        },
        {
          heading: "Epidaurus 0.2.0 : 4K HEVC/AV1/VVC sur M4 Max et nouvelles captures UI",
          body: "Epidaurus v0.2.0 (31,7 Mo, 18 174 lignes de code, 103/103 tests Rust PASS) décode sur M4 Max le 4K HEVC Main 10 à 473,8 fps et le 4K AV1 10-bit à 418,1 fps via VideoToolbox, ainsi que le 4K60 VVC à 167 fps via VVdeC avec un live seek de 55 ms. Trois nouvelles captures d'interface enrichissent la galerie (epidaurus-playback.webp, epidaurus-playlist.webp, epidaurus-audio.webp).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (10,2 Mo / 10 698 936 o) : nouvelle icône vectorielle graphite/argent et boot-daemon",
        "KrakenFS.kext build 12 sur M4 Max : 6,4–6,7 Go/s en lecture froide (STATFS 0,08–0,17 ms), NFS + FastUnpack LRU 2 Gio 3,7–4,7 Go/s, APFS Fast Compress LZBITMAP jusqu'à 14,0 Go/s",
        "85 jours de dogfooding Kraken : 469,17 → 180,73 Go (2,60×, 2 207 970 fichiers, Office 4,41×, HEVC/ZIP 1,00–1,05×), 0 erreur de scrub sur 3 928 136 chunks",
        "Epidaurus v0.2.0 (31,7 Mo, 18 174 LOC, 103/103 tests Rust) : 4K HEVC Main 10 473,8 fps, 4K AV1 10-bit 418,1 fps, 4K60 VVC 167 fps, live seek 55 ms et 3 nouvelles captures UI",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin 1.0.0-dev.1 — démarrage natif de Windows 11 ARM64 sur M2 et amorce M4",
      intro:
        "La pile native Windows 11 ARM64 pour Apple Silicon ouvre sa branche publique 1.0.0-dev.1 avec un installateur graphique et lance le bring-up en direct sur Apple M4.",
      sections: [
        {
          heading: "Installateur 1.0.0-dev.1, hyperviseur léger EL2 et EDK2",
          body: "AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4 140 403 o / 3,95 Mio) propose un assistant SwiftUI avec mode sécurisé Dry-Run et un portail dédié asiwin.parhelio.ru. Sous Windows tourne l'hyperviseur léger EL2 unified-m1n1-win avec vGICv3 (53/53 PASS), CRB vTPM 2.0 et isolation VMID=1, associé à EDK2 AsiWinPkg et au générateur dynamique asi-acpigen couvrant 7 profils SoC.",
        },
        {
          heading: "M2 bare-metal validé et démarrage de Wave 32 sur Apple M4",
          body: "Sur Apple M2 physique (Mac14,2 / T8112), le SMP 8 cœurs, un soak test de 32,7 min (0 BugCheck), le NVMe interne ANS2 (AppleAns), l'écran Retina 2560×1664, le clavier/trackpad (AppleInput) et l'USB-C/PCIe sont validés en direct. Du 8 au 10 décembre, Wave 32 a lancé le bring-up pilotes, ACPI et hyperviseur sur Apple M4 (T8132 / Mac16,13) avec verify_specs.py à 18/18 PASS.",
        },
      ],
      changelog: [
        "AsiWin Installer 1.0.0-dev.1 public (AsiWin-Installer-Dev-arm64.dmg, 4 140 403 o / 3,95 Mio, SwiftUI + Dry-Run) et portail asiwin.parhelio.ru",
        "Hyperviseur EL2 unified-m1n1-win : vGICv3 53/53 PASS, CRB vTPM 2.0, isolation VMID=1 ; EDK2 AsiWinPkg + asi-acpigen sur 7 profils SoC",
        "Apple M2 bare-metal (Mac14,2 / T8112) : SMP 8 cœurs, soak 32,7 min (0 BugCheck), ANS2 NVMe (AppleAns), Retina 2560×1664, AppleInput et USB-C/PCIe",
        "Wave 32 (8–10 déc.) : bring-up pilotes, ACPI et hyperviseur sur Apple M4 (T8132 / Mac16,13), verify_specs.py 18/18 PASS",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55) : haut-parleur Wii Remote, vibrations et skinning optimisé",
      intro:
        "La version Build 127 / title_version 55 est disponible en Aroma .wuhb (303 Mo / 318 170 452 o) et WUP .zip (313 Mo / 328 673 320 o) avec 472 fichiers vérifiés et un binaire game.rpx de 3,96 Mio (4 156 605 o).",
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
        "Build 127 / v55 : game.rpx 4 156 605 o (3,96 Mio), .wuhb 303 Mo (318 170 452 o), WUP .zip 313 Mo (328 673 320 o), 472 fichiers vérifiés",
        "Haut-parleur natif Wii Remote (wii_remote_speaker.h, ADPCM Yamaha 4 bits 3 kHz via WENCGetEncodeData sur Core 2) + 327 flux IMA-ADPCM (128,7 Mo)",
        "Vibrations VPAD/WPAD à 3 niveaux (BlankShot / LiveShot / PlayerHit), option VIBRATION dans les 17 .loc (247 clés) et zone morte IR 1,2 px",
        "Node::localTransformVersion_ (0,00 ms sur mains statiques), réutilisation VBO TV→DRC, confidentialité Loupe (inspecting_shell_fp) et mode 4 joueurs au tour par tour prévu",
      ],
    },
    "slime-rancher-v45-nolog": {
      title:
        "Slime Rancher — build WUP v45 NoLog : Safe2ndSaveRAM, OnscreenTV-CAS et carte 854×480",
      intro:
        "La version WUP de décembre v45 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip, 918 Mo / 962 475 312 o, 22 fichiers .app, 57 entrées FST, AES/TMD/H0–H3/FST PASS) inclut meta/bootSound.btsnd (2,91 Mo) et de nettes avancées mémoire et rendu.",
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
        "SlimeRancher_WiiU_NoLog-WUP.zip (918 Mo / 962 475 312 o, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2,91 Mo)",
        "50 736 / 50 736 Full-AOT Assembly-CSharp (54 343 sur 4 DLL), 4 184 shaders GX2 (3 169 PS + 1 015 VS, Luma CAS 704 o)",
        "Batching level3 26 280 → 2 988 (-23 292 draw calls, -106 570 objets morts), correctif LOD0 Ruins/Vaults, WPVS 31,5 %, audio différé 3 niveaux (97 + 439 + 47)",
        "FastAnimAsyncLoad v45 en 4 étapes, Safe2ndSaveRAM (sans slab Boehm artificiel), OnscreenTV-CAS (WiiUCasPresentBlit), DRC MapUI 854×480 (7,5–30 Hz) ; passage PC 1.2.2 → 1.3.0 prévu",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — build de décembre v688 : SeparateGamePad par défaut et DLC en arrière-plan",
      intro:
        "La build de décembre v688 issue de la reconstruction C++ (Minecraft.Client.rpx : 8,95 Mo / 9 380 635 o compilé depuis 3 753 .cpp, 3 873 .hpp et 143 .h avec RedHills Clang 19 + LLVM 22 + WUT) est disponible en Aroma .wuhb (1,41 Go / 1 510 064 148 o) et WUP .zip (1,44 Go / 1 541 515 992 o).",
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
        "Deux paquets : .wuhb 1,41 Go (1 510 064 148 o) et WUP .zip 1,44 Go (1 541 515 992 o)",
        "SeparateGamePad par défaut pour les nouveaux profils (GameSettings.cpp bit 17/6) et arrivée fluide du J2 depuis Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Préchargement DLC asynchrone dans CStorage::MountInstalledDLC_thread() (blocs 64 Ko jusqu'à 16 Mio), AMD CAS 1080p (0,38) et quota nn::save 512 Mo (limite 480 Mo, 99 mondes)",
      ],
    },
  },

  es: {
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave Q10.5 y primera prueba en Wii U real (21–24 FPS)",
      intro:
        "La compilación Wave Q10.5 de Animal Crossing: New Horizons completó su primera ejecución en consola Wii U física: todas las escenas arrancan y mantienen unos 21–24 FPS cumpliendo todos los límites de Cafe OS y los contratos binarios.",
      sections: [
        {
          heading: "13 módulos Cafe OS, 78 HLE y 10/10 contratos binarios",
          body: "El ejecutable recompilado cabe en acnh.rpx más 12 módulos .rpl con 162.18 MiB totales, por debajo del techo de 164 MiB en cos.xml. La capa nativa alcanza 78 archivos HLE y 2 131 PC de sustitución únicos (2 074 main + 57 sdk). La validación automática supera 10/10 contratos binarios con 0 errores BAD_LWARX y pila máxima de 12 784 B.",
        },
        {
          heading: "Gráficos GX2, RomFS v2 y objetivos tras los 21–24 FPS",
          body: "Latte utiliza 4 299 pares de shaders GX2 (wiiu_shaders.pak, 89 MiB, 0 errores) con DRS de 8 pasos (324p–576p) bajo un HUD nativo a 720p, npc_rigid_reproject (>12u) para vecinos lejanos y reflejos de cielo y acantilados en el agua (256×144). Los 66 793 archivos RomFS están en 3 paquetes WRFX v2 (~3.43 GiB). En Wii U física se miden ~21–24 FPS en todas las escenas; el objetivo son 24–30 FPS estables y portar más adelante la última actualización.",
        },
      ],
      changelog: [
        "acnh.rpx + 12 módulos .rpl: 162.18 MiB dentro del límite de 164 MiB en cos.xml",
        "78 archivos C HLE / 2 131 override PC únicos (2 074 main + 57 sdk), 10/10 contratos binarios PASS (0 BAD_LWARX, pila máx. 12 784 B)",
        "4 299 pares de shaders GX2 (wiiu_shaders.pak 89 MiB, 0 errores), DRS de 8 pasos (324p–576p) + HUD 720p, npc_rigid_reproject (>12u) y reflejos de agua 256×144",
        "66 793 archivos RomFS en 3 paks WRFX v2 (~3.43 GiB); ~21–24 FPS en Wii U física, objetivo 24–30 FPS y futura migración a la última actualización",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 y Epidaurus 0.2.0 — pruebas en M4 Max, kext build 12 y nuevo icono",
      intro:
        "Ambas aplicaciones nativas de Parhelio para Apple Silicon reciben actualizaciones de diciembre junto con una batería completa de mediciones en un MacBook Pro con M4 Max.",
      sections: [
        {
          heading: "Kraken 0.4.0: kext build 12, 85 días de dogfooding y 6.7 GB/s",
          body: "Kraken-0.4.0.pkg (10.2 MB / 10 698 936 B) estrena icono vectorial grafito/plata de capas de almacenamiento, boot-daemon y KrakenFS.kext build 12 (attr-reply, complete-dirs, bloqueos compartidos de lectura, caché negativa de xattr; STATFS 0.08–0.17 ms). En M4 Max la lectura en frío monohilo logra 6.4–6.7 GB/s vía kext y 3.7–4.7 GB/s por NFS con FastUnpack (LRU 2 GiB), mientras APFS Fast Compress (LZBITMAP) alcanza hasta 14.0 GB/s multihilo. En 85 días de dogfooding continuo, 469.17 GB bajaron a 180.73 GB (2.60× real en 2 207 970 archivos: Office 4.41×, HEVC/ZIP 1.00–1.05×) con 0 errores tras un scrub completo de 3 928 136 chunks.",
        },
        {
          heading: "Epidaurus 0.2.0: 4K HEVC/AV1/VVC en M4 Max y nuevas capturas de interfaz",
          body: "Epidaurus v0.2.0 (31.7 MB, 18 174 LOC, 103/103 tests Rust PASS) decodifica en M4 Max 4K HEVC Main 10 a 473.8 fps y 4K AV1 10-bit a 418.1 fps mediante VideoToolbox, más 4K60 VVC a 167 fps con VVdeC y live seek en 55 ms. La página de la app añade tres capturas nuevas de interfaz (epidaurus-playback.webp, epidaurus-playlist.webp, epidaurus-audio.webp).",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg (10.2 MB / 10 698 936 B): nuevo icono vectorial grafito/plata y boot-daemon",
        "KrakenFS.kext build 12 en M4 Max: 6.4–6.7 GB/s cold read (STATFS 0.08–0.17 ms), NFS + FastUnpack 2 GiB LRU 3.7–4.7 GB/s, APFS Fast Compress LZBITMAP hasta 14.0 GB/s",
        "85 días de dogfooding de Kraken: 469.17 → 180.73 GB (2.60×, 2 207 970 archivos, Office 4.41×, HEVC/ZIP 1.00–1.05×), 0 errores de scrub en 3 928 136 chunks",
        "Epidaurus v0.2.0 (31.7 MB, 18 174 LOC, 103/103 tests Rust): 4K HEVC Main 10 473.8 fps, 4K AV1 10-bit 418.1 fps, 4K60 VVC 167 fps, live seek 55 ms y 3 nuevas capturas UI",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin 1.0.0-dev.1 — arranque nativo de Windows 11 ARM64 en M2 e inicio en M4",
      intro:
        "La pila nativa de Windows 11 ARM64 para Apple Silicon abre su rama pública 1.0.0-dev.1 con instalador gráfico y arranca el bring-up real en Apple M4.",
      sections: [
        {
          heading: "Instalador 1.0.0-dev.1, hipervisor ligero EL2 y EDK2",
          body: "AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4 140 403 B / 3.95 MiB) llega como asistente SwiftUI con modo seguro Dry-Run junto al portal asiwin.parhelio.ru. Bajo Windows opera el hipervisor ligero EL2 unified-m1n1-win con vGICv3 (53/53 PASS), CRB vTPM 2.0 y aislamiento VMID=1, acompañado de EDK2 AsiWinPkg y asi-acpigen dinámico para 7 perfiles SoC.",
        },
        {
          heading: "Verificación bare-metal en M2 y Wave 32 en Apple M4",
          body: "En un Apple M2 físico (Mac14,2 / T8112) se verificaron SMP de 8 núcleos, 32.7 minutos de soak con 0 BugChecks, NVMe interno ANS2 (AppleAns), pantalla Retina 2560×1664, teclado y trackpad (AppleInput) y USB-C/PCIe. Del 8 al 10 de diciembre, Wave 32 inició el bring-up de controladores, ACPI e hipervisor en Apple M4 (T8132 / Mac16,13) con verify_specs.py en 18/18 PASS.",
        },
      ],
      changelog: [
        "AsiWin Installer 1.0.0-dev.1 público (AsiWin-Installer-Dev-arm64.dmg, 4 140 403 B / 3.95 MiB, SwiftUI + Dry-Run) y asiwin.parhelio.ru",
        "Hipervisor ligero EL2 unified-m1n1-win: vGICv3 53/53 PASS, CRB vTPM 2.0, aislamiento VMID=1; EDK2 AsiWinPkg + asi-acpigen en 7 perfiles SoC",
        "Bare-metal Apple M2 (Mac14,2 / T8112): SMP 8 núcleos, soak 32.7 min (0 BugChecks), ANS2 NVMe (AppleAns), Retina 2560×1664, AppleInput y USB-C/PCIe",
        "Wave 32 (8–10 dic.): inicio de bring-up de drivers, ACPI e hipervisor en Apple M4 (T8132 / Mac16,13), verify_specs.py 18/18 PASS",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55): altavoz de Wii Remote, vibración y skinning optimizado",
      intro:
        "Build 127 / title_version 55 se publica en formatos Aroma .wuhb (303 MB / 318 170 452 B) y WUP .zip (313 MB / 328 673 320 B) con 472 archivos verificados y ejecutable game.rpx de 3.96 MiB (4 156 605 B).",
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
        "Build 127 / v55: game.rpx 4 156 605 B (3.96 MiB), .wuhb 303 MB (318 170 452 B), WUP .zip 313 MB (328 673 320 B), 472 archivos verificados",
        "Altavoz nativo Wii Remote (wii_remote_speaker.h, Yamaha ADPCM 4-bit 3 kHz vía WENCGetEncodeData en Core 2) + 327 flujos IMA-ADPCM (128.7 MB)",
        "Vibración VPAD/WPAD de 3 niveles (BlankShot / LiveShot / PlayerHit), ajuste VIBRATION en los 17 .loc (247 claves) y zona muerta IR 1.2 px",
        "Node::localTransformVersion_ (0.00 ms manos estáticas), reutilización VBO TV→DRC, privacidad de Lupa (inspecting_shell_fp) y modo por turnos de 4 jugadores previsto",
      ],
    },
    "slime-rancher-v45-nolog": {
      title:
        "Slime Rancher — compilación WUP v45 NoLog: Safe2ndSaveRAM, OnscreenTV-CAS y mapa 854×480",
      intro:
        "Ya está disponible la compilación WUP v45 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip, 918 MB / 962 475 312 B, 22 archivos .app, 57 FST, AES/TMD/H0–H3/FST PASS) con meta/bootSound.btsnd (2.91 MB) y mejoras clave de memoria y render.",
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
        "SlimeRancher_WiiU_NoLog-WUP.zip (918 MB / 962 475 312 B, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2.91 MB)",
        "50 736 / 50 736 Full-AOT Assembly-CSharp (54 343 en 4 DLL), 4 184 shaders GX2 (3 169 PS + 1 015 VS, 704 B Luma CAS)",
        "Batching level3 26 280 → 2 988 (-23 292 draw calls, -106 570 objetos muertos), fix LOD0 Ruins/Vaults, WPVS 31.5 %, audio diferido en 3 niveles (97 + 439 + 47)",
        "FastAnimAsyncLoad v45 en 4 etapas, Safe2ndSaveRAM (sin slab Boehm artificial), OnscreenTV-CAS (WiiUCasPresentBlit), DRC MapUI 854×480 (7.5–30 Hz); prevista actualización PC 1.2.2 → 1.3.0",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — compilación de diciembre v688: SeparateGamePad por defecto y DLC en segundo plano",
      intro:
        "La compilación de diciembre v688 de la reconstrucción en C++ (Minecraft.Client.rpx: 8.95 MB / 9 380 635 B desde 3 753 .cpp, 3 873 .hpp y 143 .h con RedHills Clang 19 + LLVM 22 + WUT) se publica en Aroma .wuhb (1.41 GB / 1 510 064 148 B) y WUP .zip (1.44 GB / 1 541 515 992 B).",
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
        "Dos paquetes: .wuhb 1.41 GB (1 510 064 148 B) y WUP .zip 1.44 GB (1 541 515 992 B)",
        "SeparateGamePad activado por defecto en perfiles nuevos (GameSettings.cpp bit 17/6) y unión fluida del J2 desde Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)",
        "Precarga asíncrona de DLC en CStorage::MountInstalledDLC_thread() (bloques de 64 KB hasta 16 MiB), 1080p AMD CAS (0.38) y cuota nn::save de 512 MB (límite 480 MB, hasta 99 mundos)",
      ],
    },
  },

  ja: {
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave Q10.5 と Wii U 実機での初回テスト（21–24 FPS）",
      intro:
        "Animal Crossing: New Horizons の Wave Q10.5 ビルドが Wii U 実機での初回実行を通過しました。Cafe OS の制約と全バイナリ契約を満たしつつ、全シーンで約 21–24 FPS で動作しています。",
      sections: [
        {
          heading: "13 個の Cafe OS モジュール、78 個の HLE、バイナリ契約 10/10 PASS",
          body: "静的リコンパイル済みコードは acnh.rpx と 12 個の .rpl に収まり、合計 162.18 MiB と cos.xml の上限 164 MiB 未満を維持しています。ネイティブ置換は 78 個の HLE ファイル・2,131 個の固有オーバーライド PC（main 2,074 + sdk 57）へ拡大し、自動バイナリ契約検査は 10/10 PASS（BAD_LWARX 0 件、最大スタック 12,784 B）を達成しました。",
        },
        {
          heading: "GX2 描画、RomFS v2、21–24 FPS からの次目標",
          body: "Latte GPU 向けに 4,299 組の GX2 シェーダー（wiiu_shaders.pak 89 MiB、エラー 0）を用意し、8 段階 DRS（324p–576p）+ 720p HUD、遠距離住民向けの npc_rigid_reproject（>12u）、空と崖の水面反射（256×144）を維持しています。66,793 個の RomFS ファイルは 3 個の WRFX v2 パック（約 3.43 GiB）に格納済みです。実機 Wii U で全シーン約 21–24 FPS を確認しており、次は安定した 24–30 FPS と将来の最新アップデート版移植を目指します。",
        },
      ],
      changelog: [
        "acnh.rpx + 12 個の .rpl：cos.xml 上限 164 MiB に対し 162.18 MiB",
        "78 個の C HLE ファイル / 固有オーバーライド PC 2,131 件（main 2,074 + sdk 57）、バイナリ契約 10/10 PASS（BAD_LWARX 0、最大スタック 12,784 B）",
        "GX2 シェーダーペア 4,299 組（wiiu_shaders.pak 89 MiB、エラー 0）、8 段階 DRS（324p–576p）+ 720p HUD、npc_rigid_reproject（>12u）、水面反射 256×144",
        "RomFS 66,793 ファイルを 3 個の WRFX v2 パック（約 3.43 GiB）に収納；Wii U 実機で約 21–24 FPS を確認（目標 24–30 FPS と将来的な最新版対応）",
      ],
    },
    "kraken-epidaurus-m4-benchmarks": {
      title:
        "Kraken 0.4.0 & Epidaurus 0.2.0 — M4 Max 実測、kext build 12、新アイコン",
      intro:
        "Parhelio の Apple Silicon 向けネイティブ Mac アプリ 2 本に 12 月アップデートを公開し、M4 Max 搭載 MacBook Pro での実機ベンチマークを完了しました。",
      sections: [
        {
          heading: "Kraken 0.4.0：kext build 12、85 日間の連続運用、6.7 GB/s",
          body: "Kraken-0.4.0.pkg（10.2 MB / 10,698,936 B）ではグラファイト＆シルバーの積層ストレージ新ベクターアイコン、boot-daemon、KrakenFS.kext build 12（attr-reply、complete-dirs、共有リードロック、xattr ネガティブキャッシュ、STATFS 0.08–0.17 ms）を導入しました。M4 Max のシングルスレッド・コールドリードは kext で 6.4–6.7 GB/s、NFS + FastUnpack（2 GiB LRU）で 3.7–4.7 GB/s、APFS Fast Compress（LZBITMAP）はマルチスレッドで最大 14.0 GB/s に到達。85 日間の連続ドッグフーディングでは 469.17 GB を 180.73 GB（実効 2.60×、2,207,970 ファイル、Office 4.41×、HEVC/ZIP 1.00–1.05×）へ圧縮し、3,928,136 チャンクの全量 scrub でエラー 0 件でした。",
        },
        {
          heading: "Epidaurus 0.2.0：M4 Max での 4K HEVC/AV1/VVC と新 UI スクリーンショット",
          body: "Epidaurus v0.2.0（31.7 MB、18,174 LOC、Rust テスト 103/103 PASS）は M4 Max 上の VideoToolbox で 4K HEVC Main 10 を 473.8 fps、4K AV1 10-bit を 418.1 fps、VVdeC で 4K60 VVC を 167 fps でデコードし、ライブシークは 55 ms を記録。アプリページに 3 枚の最新 UI ギャラリー画像（epidaurus-playback.webp、epidaurus-playlist.webp、epidaurus-audio.webp）も追加しました。",
        },
      ],
      changelog: [
        "Kraken-0.4.0.pkg（10.2 MB / 10,698,936 B）：グラファイト＆シルバーの積層ベクターアイコンと boot-daemon",
        "M4 Max 上の KrakenFS.kext build 12：コールドリード 6.4–6.7 GB/s（STATFS 0.08–0.17 ms）、NFS + FastUnpack 2 GiB LRU 3.7–4.7 GB/s、APFS Fast Compress LZBITMAP 最大 14.0 GB/s",
        "Kraken 85 日連続運用：469.17 → 180.73 GB（2.60×、2,207,970 ファイル、Office 4.41×、HEVC/ZIP 1.00–1.05×）、3,928,136 チャンク scrub エラー 0",
        "Epidaurus v0.2.0（31.7 MB、18,174 LOC、Rust テスト 103/103）：4K HEVC Main 10 473.8 fps、4K AV1 10-bit 418.1 fps、4K60 VVC 167 fps、ライブシーク 55 ms、新 UI 画像 3 枚",
      ],
    },
    "asiwin-m2-m4-bringup": {
      title:
        "AsiWin 1.0.0-dev.1 — M2 での Windows 11 ARM64 ネイティブ起動と M4 着手",
      intro:
        "Apple Silicon 向けネイティブ Windows 11 ARM64 スタックの公開ブランチ 1.0.0-dev.1 をグラフィカルインストーラー付きで公開し、Apple M4 実機ブリングアップを開始しました。",
      sections: [
        {
          heading: "Installer 1.0.0-dev.1、軽量 EL2 ハイパーバイザー、EDK2",
          body: "AsiWin Installer 1.0.0-dev.1（AsiWin-Installer-Dev-arm64.dmg、4,140,403 B / 3.95 MiB）は安全な Dry-Run モード付き SwiftUI ウィザードとして提供され、専用サイト asiwin.parhelio.ru も公開しました。基盤には vGICv3（53/53 PASS）、CRB vTPM 2.0、VMID=1 分離を備えた軽量 EL2 ハイパーバイザー unified-m1n1-win と、7 種の SoC プロファイルに対応する EDK2 AsiWinPkg + 動的 asi-acpigen を採用しています。",
        },
        {
          heading: "M2 実機検証と Apple M4 向け Wave 32 ブリングアップ",
          body: "Apple M2 実機（Mac14,2 / T8112）で 8 コア SMP、32.7 分の負荷テスト（BugCheck 0 件）、内蔵 ANS2 NVMe（AppleAns）、Retina 2560×1664、キーボード／トラックパッド（AppleInput）、USB-C/PCIe の動作を検証済みです。12 月 8〜10 日の Wave 32 では Apple M4（T8132 / Mac16,13）向けのドライバ・ACPI・ハイパーバイザー実機ブリングアップに着手し、verify_specs.py は 18/18 PASS です。",
        },
      ],
      changelog: [
        "公開 AsiWin Installer 1.0.0-dev.1（AsiWin-Installer-Dev-arm64.dmg、4,140,403 B / 3.95 MiB、SwiftUI + Dry-Run）と asiwin.parhelio.ru",
        "軽量 EL2 ハイパーバイザー unified-m1n1-win：vGICv3 53/53 PASS、CRB vTPM 2.0、VMID=1 分離；7 SoC プロファイル対応 EDK2 AsiWinPkg + asi-acpigen",
        "Apple M2 実機（Mac14,2 / T8112）：8 コア SMP、32.7 分ソークテスト（BugCheck 0）、ANS2 NVMe（AppleAns）、Retina 2560×1664、AppleInput、USB-C/PCIe",
        "Wave 32（12 月 8〜10 日）：Apple M4（T8132 / Mac16,13）でのドライバ・ACPI・ハイパーバイザー実機ブリングアップ開始、verify_specs.py 18/18 PASS",
      ],
    },
    "buckshot-build127-release": {
      title:
        "Buckshot Roulette — Build 127 (v55)：Wii リモコンスピーカー、振動、スキニング最適化",
      intro:
        "Build 127 / title_version 55 を Aroma .wuhb（303 MB / 318,170,452 B）と WUP .zip（313 MB / 328,673,320 B）で公開しました（検証済み 472 ファイル、game.rpx 4,156,605 B / 3.96 MiB）。",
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
        "Build 127 / v55：game.rpx 4,156,605 B（3.96 MiB）、.wuhb 303 MB（318,170,452 B）、WUP .zip 313 MB（328,673,320 B）、検証済み 472 ファイル",
        "ネイティブ Wii リモコンスピーカー（wii_remote_speaker.h、Core 2 の WENCGetEncodeData による 3 kHz 4-bit Yamaha ADPCM）+ IMA-ADPCM 327 ストリーム（128.7 MB）",
        "3 段階 VPAD/WPAD 振動（BlankShot / LiveShot / PlayerHit）、全 17 .loc（247 キー）の VIBRATION 設定、IR デッドゾーン 1.2 px",
        "Node::localTransformVersion_（静止時の手 0.00 ms）、TV→DRC VBO 再利用、1v1 虫眼鏡秘匿（inspecting_shell_fp）、4 人ターン制モード計画",
      ],
    },
    "slime-rancher-v45-nolog": {
      title:
        "Slime Rancher — WUP ビルド v45 NoLog：Safe2ndSaveRAM、OnscreenTV-CAS、854×480 マップ",
      intro:
        "12 月の WUP ビルド v45 NoLog（SlimeRancher_WiiU_NoLog-WUP.zip、918 MB / 962,475,312 B、.app 22 件、FST 57 件、AES/TMD/H0–H3/FST PASS）を meta/bootSound.btsnd（2.91 MB）付きで公開しました。",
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
        "SlimeRancher_WiiU_NoLog-WUP.zip（918 MB / 962,475,312 B、22 .app、57 FST、AES/TMD/H0–H3/FST PASS）+ meta/bootSound.btsnd（2.91 MB）",
        "50,736 / 50,736 Full-AOT Assembly-CSharp（4 DLL 合計 54,343）、GX2 シェーダー 4,184 本（3,169 PS + 1,015 VS、704 B Luma CAS）",
        "level3 バッチ 26,280 → 2,988（-23,292 ドローコール、-106,570 不要オブジェクト）、Ruins/Vaults LOD0 修正、WPVS 31.5%、3 段階遅延オーディオ（97 + 439 + 47）",
        "4 段階 FastAnimAsyncLoad v45、Safe2ndSaveRAM（人工 Boehm スラブ廃止）、OnscreenTV-CAS（WiiUCasPresentBlit）、854×480 DRC MapUI（7.5–30 Hz）；PC 1.2.2 → 1.3.0 移行予定",
      ],
    },
    "minecraft-dec7-dualscreen": {
      title:
        "Minecraft: Wii U Edition — 12 月ビルド v688：SeparateGamePad 既定化とバックグラウンド DLC",
      intro:
        "C++ 再構築版 Minecraft: Wii U Edition の 12 月ビルド v688（Minecraft.Client.rpx：8.95 MB / 9,380,635 B、3,753 .cpp・3,873 .hpp・143 .h を RedHills Clang 19 + LLVM 22 + WUT でビルド）を Aroma .wuhb（1.41 GB / 1,510,064,148 B）と WUP .zip（1.44 GB / 1,541,515,992 B）で公開しました。",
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
        "2 形式で公開：.wuhb 1.41 GB（1,510,064,148 B）と WUP .zip 1.44 GB（1,541,515,992 B）",
        "新規プロフィールで SeparateGamePad 既定有効（GameSettings.cpp bit 17/6）と Off-TV からの P2 シームレス参加（IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining）",
        "CStorage::MountInstalledDLC_thread() による非同期 DLC 先読み（64 KB チャンク最大 16 MiB）、1080p AMD CAS（0.38）、nn::save 512 MB クォータ（480 MB 上限、最大 99 ワールド）",
      ],
    },
  },
};
