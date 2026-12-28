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
        "Slime Rancher v46 (962,473,700 B / 917.9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Fixed intermittent infinite boot hang after Monomi Park logo on real Wii U (splashFadeInWaitTime = 0.0f causing 0/0 = NaN in CompanyLogoScene::Update() State 5 when Time.deltaTime == 0)",
        "Fixed missing 'Slime Rancher' logo on the loading screen by waiting 3 VSync-paced frames in StandaloneStart before synchronous MainMenu load",
        "Updated Parhelio Launcher 1.5.3 and all 4 standalone Wii U builders 1.5.3 (macOS arm64.dmg, Windows x64.exe, Linux x64.AppImage & x64.deb) with Slime Rancher v46 checksums/metadata (preserving all v1.5.2 fixes)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave W.10.5 release: 18.7–21.8 FPS on retail Wii U",
      intro:
        "Animal Crossing: New Horizons Wave W.10.5 is available for local building from your own Switch v1.0.0 copy (via ACNH Wii U Builder 1.5.3 or Parhelio Launcher 1.5.3). Built on the W.9 core plus W.10.2, W.10.3, and W.10.4 opening/SaveMgr/audio stability fixes, it runs at 18.7–21.8 FPS on retail Wii U hardware.",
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
        "Wave W.10.5 local WUP build (BYOA): W.9 core + W.10.2 + W.10.3 tent-exit UI fix + W.10.4 opening, SaveMgr, and audio stability fixes",
        "Retail Wii U performance: 18.70 FPS avg outdoors (up to 20.55 FPS), 21.75 FPS indoors/tent, 21.10 FPS title screen, 23 MiB free MEM2",
        "13 Cafe OS modules (149,716 functions), 3-core SMP, 2,278 unique C HLEs (0-ULP Unicorn, 5,655+ Paired-Singles SIMD); toolkit split into switch-wiiu-recomp",
        "7,459 GX2 shaders, Direct 576p HW Scanout; async save 0.33–0.43 s, 582/582 .bars IMA-ADPCM (stale=0), 66,793 files in 3 WRFX v2 paks (3,352.8 MiB)",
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
        "Slime Rancher v46 (962.473.700 B / 917,9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Sporadischer Endlos-Hänger nach dem Monomi-Park-Logo auf echter Wii U behoben (0/0 = NaN in CompanyLogoScene::Update() State 5 bei splashFadeInWaitTime = 0.0f und Time.deltaTime == 0)",
        "Fehlendes Slime-Rancher-Logo im Ladebildschirm durch Warten auf 3 VSync-Frames in StandaloneStart vor dem synchronen MainMenu-Laden behoben",
        "Parhelio Launcher 1.5.3 und alle 4 eigenständigen Wii-U-Builder 1.5.3 mit Slime-Rancher-v46-Prüfsummen/-Metadaten aktualisiert (inkl. aller v1.5.2-Fixes)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Release Wave W.10.5: 18,7–21,8 FPS auf echter Wii U",
      intro:
        "Animal Crossing: New Horizons Wave W.10.5 lässt sich lokal aus deiner eigenen Switch-v1.0.0-Kopie erstellen (mit ACNH Wii U Builder 1.5.3 oder Parhelio Launcher 1.5.3). Der Build auf Basis von W.9 + W.10.2 + W.10.3 + W.10.4 (Prolog-/SaveMgr-/Audio-Stabilitätsfixes) läuft auf echter Wii U mit 18,7–21,8 FPS.",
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
        "Lokaler WUP-Build Wave W.10.5 (BYOA): W.9-Kern + W.10.2 + W.10.3 + W.10.4 (Prolog-, SaveMgr- und Audio-Fixes)",
        "Auf echter Wii U: 18,70 FPS Ø draußen (bis 20,55 FPS), 21,75 FPS im Zelt, 21,10 FPS Titelbildschirm, 23 MiB freies MEM2",
        "13 Cafe-OS-Module (149.716 Funktionen), 3-Kern-SMP, 2.278 eindeutige C-HLEs (0-ULP Unicorn, 5.655+ Paired-Singles-SIMD); Toolkit ausgelagert nach switch-wiiu-recomp",
        "7.459 GX2-Shader, Direct 576p HW Scanout; Async-Save 0,33–0,43 s, 582/582 .bars IMA-ADPCM (stale=0), 66.793 Dateien in 3 WRFX-v2-Paketen (3.352,8 MiB)",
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
        "Slime Rancher v46 (962 473 700 o / 917,9 Mio, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Correction du blocage infini intermittent après le logo Monomi Park sur Wii U réelle (splashFadeInWaitTime = 0.0f causant 0/0 = NaN dans CompanyLogoScene::Update() State 5 quand Time.deltaTime == 0)",
        "Correction du logo « Slime Rancher » manquant sur l'écran de chargement via une attente de 3 images VSync dans StandaloneStart avant le chargement synchrone de MainMenu",
        "Mise à jour de Parhelio Launcher 1.5.3 et des 4 compilateurs autonomes Wii U 1.5.3 avec les métadonnées/sommes de contrôle Slime Rancher v46 (tous les correctifs v1.5.2 conservés)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — version Wave W.10.5 : 18,7–21,8 FPS sur Wii U réelle",
      intro:
        "La révision Wave W.10.5 d'Animal Crossing: New Horizons peut être compilée localement à partir de votre copie Switch v1.0.0 (via ACNH Wii U Builder 1.5.3 ou Parhelio Launcher 1.5.3). Fondée sur W.9 + W.10.2 + W.10.3 + correctifs de stabilité prologue/SaveMgr/audio W.10.4, elle tourne à 18,7–21,8 FPS sur Wii U réelle.",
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
        "Compilation locale WUP Wave W.10.5 (BYOA) : noyau W.9 + W.10.2 + W.10.3 + correctifs prologue/SaveMgr/audio W.10.4",
        "Sur Wii U réelle : 18,70 FPS moy. en extérieur (max 20,55 FPS), 21,75 FPS en intérieur/tente, 21,10 FPS titre, 23 Mio MEM2 libre",
        "13 modules Cafe OS (149 716 fonctions), SMP 3 cœurs, 2 278 HLE C uniques (0-ULP Unicorn, 5 655+ Paired-Singles SIMD) ; boîte à outils dans switch-wiiu-recomp",
        "7 459 shaders GX2, Direct 576p HW Scanout ; sauvegarde async 0,33–0,43 s, 582/582 .bars IMA-ADPCM (stale=0), 66 793 fichiers dans 3 WRFX v2 (3 352,8 Mio)",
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
        "Slime Rancher v46 (962 473 700 B / 917.9 MiB, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)",
        "Corregido el bloqueo infinito intermitente tras el logotipo de Monomi Park en Wii U real (splashFadeInWaitTime = 0.0f causando 0/0 = NaN en CompanyLogoScene::Update() State 5 con Time.deltaTime == 0)",
        "Corregida la desaparición del logotipo «Slime Rancher» en la pantalla de carga esperando 3 fotogramas VSync en StandaloneStart antes de cargar MainMenu de forma síncrona",
        "Parhelio Launcher 1.5.3 y los 4 compiladores independientes 1.5.3 actualizados con las sumas y metadatos de Slime Rancher v46 (manteniendo todas las correcciones de v1.5.2)",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — lanzamiento Wave W.10.5: 18.7–21.8 FPS en Wii U real",
      intro:
        "La revisión Wave W.10.5 de Animal Crossing: New Horizons puede compilarse localmente desde tu propia copia Switch v1.0.0 (con ACNH Wii U Builder 1.5.3 o Parhelio Launcher 1.5.3). Construida sobre W.9 + W.10.2 + W.10.3 + correcciones de estabilidad en prólogo, SaveMgr y audio W.10.4, funciona a 18.7–21.8 FPS en una Wii U real.",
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
        "Compilación local WUP Wave W.10.5 (BYOA): núcleo W.9 + W.10.2 + W.10.3 + correcciones de prólogo, SaveMgr y audio W.10.4",
        "En Wii U real: 18.70 FPS prom. en exteriores (hasta 20.55 FPS), 21.75 FPS en tienda/interiores, 21.10 FPS título, 23 MiB MEM2 libre",
        "13 módulos Cafe OS (149 716 funciones), SMP 3 núcleos, 2 278 HLE C únicos (0-ULP Unicorn, 5 655+ Paired-Singles SIMD); herramientas en switch-wiiu-recomp",
        "7 459 shaders GX2, Direct 576p HW Scanout; guardado async 0.33–0.43 s, 582/582 .bars IMA-ADPCM (stale=0), 66 793 archivos en 3 WRFX v2 (3 352.8 MiB)",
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
        "Slime Rancher v46（962,473,700 B / 917.9 MiB、SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94）",
        "Wii U 実機で Monomi Park ロゴ直後に断続的に発生する無限停止を修正（Time.deltaTime == 0 かつ splashFadeInWaitTime = 0.0f 時に CompanyLogoScene::Update() State 5 で 0/0 = NaN が発生する問題）",
        "StandaloneStart で同期 MainMenu ロード前に 3 VSync フレーム待機することで、ロード画面の「Slime Rancher」ロゴ欠落を修正",
        "Parhelio Launcher 1.5.3 および全 4 種のスタンドアロンビルダー 1.5.3 を Slime Rancher v46 チェックサム・メタデータへ更新（v1.5.2 の全修正を維持）",
      ],
    },
    "acnh-wave-q10-5": {
      title:
        "Animal Crossing — Wave W.10.5 リリース：Wii U 実機で 18.7–21.8 FPS",
      intro:
        "Animal Crossing: New Horizons の Wave W.10.5 を、ご自身の正規 Switch v1.0.0 コピーからローカルビルド（ACNH Wii U Builder 1.5.3 または Parhelio Launcher 1.5.3）できるようになりました。W.9 コア + W.10.2 + W.10.3 に加え、W.10.4 のプロローグ・SaveMgr・音声安定化修正を統合し、Wii U 実機で 18.7–21.8 FPS で動作します。",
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
        "Wave W.10.5 ローカル WUP ビルド（BYOA）：W.9 コア + W.10.2 + W.10.3 + W.10.4 プロローグ・SaveMgr・音声安定化修正",
        "Wii U 実機計測：屋外平均 18.70 FPS（最大 20.55 FPS）、テント・屋内 21.75 FPS、タイトル 21.10 FPS、空き MEM2 23 MiB",
        "13 Cafe OS モジュール（149,716 関数）、3 コア SMP、固有 C HLE 2,278 個（0-ULP Unicorn、Paired-Singles SIMD 5,655+）；ツール群を switch-wiiu-recomp へ分離",
        "GX2 シェーダー 7,459 本、Direct 576p HW Scanout；非同期セーブ 0.33–0.43 秒、582/582 .bars IMA-ADPCM（stale=0）、66,793 ファイルを 3 WRFX v2（3,352.8 MiB）に格納",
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
