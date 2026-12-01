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
    "acnh-static-recomp-wave9": {
      title: "Animal Crossing — booting the island in Wave 9",
      intro:
        "Animal Crossing: New Horizons for Wii U is in active development and testing, built with a custom AArch64 → PowerPC32 static recompiler.",
      sections: [
        {
          heading: "149,716 functions and 62 native C HLEs (0 ULP)",
          body: "The entire ACNH v1.0.0 binary has been rebuilt into 13 Cafe OS modules with a PGO-ordered hot module acnh_hot_0.rpl (1.22 MB fitting inside Core 1's 2 MB L2 cache). 62 hot functions (Tiers 1–5 with Paired Singles SIMD) pass 10,378 / 10,378 Unicorn differential tests (ARM64 vs C, 0 ULP).",
        },
        {
          heading: "Current numbers and next step",
          body: "Island loading holds 57–60 FPS, the airport runs at 14.5–20.7 FPS, and the 3D island with campfire and shadows runs at 10–14 FPS (peak 24.3 FPS) with live 48 kHz AX DSP audio and zero crashes. Work continues on optimizing AcnhMain (Wave 9) and preparing a calibration run of the 3.6 GB WUP on retail Wii U hardware.",
        },
      ],
      changelog: [
        "4,299 Maxwell → Latte GX2 shaders (0 errors), 768×768 D16+HiZ MEM1 shadow map, 5-step DRS + Luma AMD CAS",
        "Wave 9 Tier-5 SIMD HLE (g3d, occlusion, BCSV, wind/foliage, LiSPSM, nn::vfx) + 7 engine perf hooks",
        "RomFS reduced from 6.3 to 3.4 GB (61,597 WLZ4 archives + linear BC1–5) and crypto-verified 3.6 GB WUP",
      ],
    },
    "buckshot-build116-release": {
      title: "Buckshot Roulette — local duel in Build 116",
      intro:
        "Build 116 / title_version 44 is out in two formats: Aroma .wuhb (303 MB) and WUP Installer (313 MB, AES/TMD/H0–H3 verified).",
      sections: [
        {
          heading: "Custom C++20 runtime and 28 native GX2 shaders",
          body: "The port runs without Godot on the console: GDScript is translated into C++20 coroutines (co_task.h), and 28 shaders are compiled offline via CafeGLSL 1.0.0-rc1. By default 3D renders at 720p and upscales to 1080p on TV using AMD CAS.",
        },
        {
          heading: "AX DSP + 4-bit IMA-ADPCM and local 1v1",
          body: "Moving audio to hardware AX DSP with 4-bit IMA-ADPCM cut the package size from 1.28 GB down to 303 MB. Local 1v1 (TV = P1, GamePad = P2) features independent cameras, first/third-person item visibility, separated audio (TVOnly/DRCOnly), nn::swkbd system keyboard, and all 17 languages.",
        },
      ],
      changelog: [
        "Two ready-to-use formats on Parhelio mirrors: BuckshotRoulette.wuhb (303 MB) and WUP Installer (313 MB)",
        "28 native GX2 shaders + 720p→1080p AMD CAS upscale + lobby VHS and procedural finale sky",
        "Native AX DSP + IMA-ADPCM with >512 KB Core 2 streaming and TVOnly/DRCOnly routing",
        "GamePad, Pro Controller, Classic, Wii Remote IR (2.5–3.0 px debounce), and nn::swkbd support",
      ],
    },
    "slime-rancher-v42-wup": {
      title: "Slime Rancher — WUP build v42",
      intro:
        "Release WUP build SlimeRancher_WiiU_NoLog (902 MB, Title ID 0005000021000002) is published with SD logging stripped, fast 3-stage v42 FastSyncLoad, and a fix for the v41 HUD regression.",
      sections: [
        {
          heading: "World, GPU, and Core 2 SIMD optimization",
          body: "Static batching reduced world submeshes from 24,434 to 2,686 (-70,436 redundant objects), 12,742-cell WPVS culls over 32% of batches before the GPU, and native plugin slime_wiiu_nolog.rpl runs spatial culling for 512 actors using PowerPC SIMD instructions on Core 2.",
        },
        {
          heading: "Live GamePad map and hardware GCADPCM audio",
          body: "All 583 audio clips are encoded to GCADPCM for the 120 MHz AX DSP (~0% CPU) with a binary patch for simultaneous TV and GamePad output. The touch MapUI on the GamePad updates on demand (3–15 Hz, ~0.05 ms GPU) without pausing gameplay.",
        },
      ],
      changelog: [
        "Public WUP Installer package SlimeRancher_WiiU_NoLog-WUP.zip (902 MB, AES/TMD/FST PASS)",
        "100% Full-AOT (50,719 methods) + 3,786 native GX2 shaders + Luma-only AMD CAS (720p→576p)",
        "FastSyncLoad v42, Proxy-Vista farClipPlane, and HUD sub-canvas fix after v41",
        "100% hardware GCADPCM audio + independent touch map on the GamePad",
      ],
    },
    "minecraft-dualscreen-1-0": {
      title: "Minecraft — separate screens in v688",
      intro:
        "The updated Minecraft: Wii U Edition build is available on Parhelio mirrors in two formats — standalone Aroma .wuhb (1.41 GB) and full WUP Installer (1.44 GB).",
      sections: [
        {
          heading: "Full 1080p TV + independent 854×480 GamePad",
          body: "SeparateGamePad gives Player 1 the entire TV via a fused AMD FidelityFX CAS (sharpness 0.38) + Gamma shader, while Player 2 gets a dedicated GamePad render with scaled menus (1.14×–1.35×) and accurate touch remapping.",
        },
        {
          heading: "Split audio on Core 2 and two install formats",
          body: "Reconstructed Miles Sound System + BinkA runs on Core 2 (128 AX voices) with two 3D listeners and two music streams. Pick .wuhb to run from SD under Aroma, or WUP Installer to install to NAND/USB.",
        },
      ],
      changelog: [
        "Two formats: Minecraft.WiiU.wuhb (1.41 GB) and Minecraft_WiiU-WUP.zip (1.44 GB, v688)",
        "Fused AMD FidelityFX CAS (0.38) + Gamma shader for 720p→1080p TV within 22 MB MEM1",
        "Scaled DualScreenUI (1.14× / 1.35×) with exact VPAD touch coordinate remapping",
        "Two independent 3D audio listeners and two music streams (HDMI vs GamePad 3.5 mm)",
      ],
    },
    "subnautica-hardware": {
      title: "Subnautica — Wii U graphics tests",
      intro:
        "Experimental build v18 (Title ID 0005000021000003) reached 100% Full-AOT compilation, fit RenderTextures within 23–29 MB of MEM1, and offloaded FMOD Studio to Core 2.",
      sections: [
        {
          heading: "v18 engineering baseline",
          body: "5,600 GX2 shaders validated, Single-RT WBOIT implemented, and 768×432→1280×720 AMD CAS (sharp=0.80) composited beneath a crisp native 720p UI. Memory stays stable at 554–563 MB.",
        },
        {
          heading: "Performance and next step",
          body: "In Cemu the underwater world holds 24–30 FPS; on retail Wii U hardware menus and audio are stable while the open 3D ocean currently sits near ~10 FPS. Chunk streaming optimization and a clean PC-copy adapter format are in progress.",
        },
      ],
      changelog: [
        "100% Full-AOT (45,582 methods), 5,600 GX2 shaders, and Single-RT WBOIT",
        "432p→720p AMD FidelityFX CAS (0.80) + 23–29 MB RT budget inside 32 MB MEM1",
        "Native fmodstudio.rpl (486 exports) on Core 2 + GamePad and Pro Controller support",
      ],
    },
  },

  de: {
    "acnh-static-recomp-wave9": {
      title: "Animal Crossing — Inselstart in Wave 9",
      intro:
        "Der Wii-U-Port von Animal Crossing: New Horizons entsteht mit einem eigenen statischen Rekompiler (AArch64 → PowerPC32) und befindet sich im aktiven Test.",
      sections: [
        {
          heading: "149.716 Funktionen und 62 native C-HLEs (0 ULP)",
          body: "Der gesamte Code von ACNH v1.0.0 wurde in 13 Cafe-OS-Module übersetzt, inklusive PGO-Kern acnh_hot_0.rpl (1,22 MB, passt komplett in den 2-MB-L2-Cache von Core 1). 62 heiße Funktionen (Tiers 1–5 mit Paired Singles SIMD) bestehen 10.378 / 10.378 Unicorn-Differenztests (ARM64 vs. C, 0 ULP).",
        },
        {
          heading: "Aktuelle Messwerte und nächster Schritt",
          body: "Das Laden hält 57–60 FPS, der Flughafen 14,5–20,7 FPS und die 3D-Insel mit Lagerfeuer und Schatten 10–14 FPS (Peak 24,3 FPS) bei 48-kHz-AX-DSP-Audio ohne Abstürze. Aktuell laufen die Optimierung von AcnhMain (Wave 9) und die Vorbereitung des Hardware-Tests (3,6 GB WUP).",
        },
      ],
      changelog: [
        "4.299 Shader Maxwell → Latte GX2 (0 Fehler), MEM1-Schattenkarte 768×768 D16+HiZ, 5-Stufen-DRS + Luma AMD CAS",
        "Wave 9 Tier-5 SIMD HLE (g3d, Okklusion, BCSV, Wind/Laub, LiSPSM, nn::vfx) + 7 Engine-Perf-Hooks",
        "RomFS von 6,3 auf 3,4 GB reduziert (61.597 WLZ4-Archive + lineares BC1–5) und verifiziertes 3,6-GB-WUP",
      ],
    },
    "buckshot-build116-release": {
      title: "Buckshot Roulette — lokales Duell in Build 116",
      intro:
        "Build 116 / title_version 44 ist in zwei Formaten erschienen: Aroma .wuhb (303 MB) und WUP Installer (313 MB, AES/TMD/H0–H3 verifiziert).",
      sections: [
        {
          heading: "Eigene C++20-Laufzeit und 28 native GX2-Shader",
          body: "Der Port läuft ohne Godot-Engine auf der Konsole: GDScript wird in C++20-Koroutinen (co_task.h) übersetzt, 28 Shader sind offline mit CafeGLSL 1.0.0-rc1 kompiliert. Standardmäßig wird 3D in 720p gerendert und per AMD CAS auf 1080p am TV skaliert.",
        },
        {
          heading: "AX DSP + 4-Bit IMA-ADPCM und lokales 1v1",
          body: "Die Umstellung auf Hardware-AX-DSP mit 4-Bit-IMA-ADPCM verkleinerte das Paket von 1,28 GB auf 303 MB. Im lokalen 1v1 (TV = P1, GamePad = P2) sind Kameras, Item-Sichtbarkeit und Audio (TVOnly/DRCOnly) getrennt; nn::swkbd und alle 17 Sprachen sind enthalten.",
        },
      ],
      changelog: [
        "Zwei Formate auf den Parhelio-Spiegeln: BuckshotRoulette.wuhb (303 MB) und WUP Installer (313 MB)",
        "28 native GX2-Shader + 720p→1080p AMD CAS + Lobby-VHS und prozeduraler Final-Himmel",
        "Nativer AX DSP + IMA-ADPCM mit Core-2-Streaming >512 KB und TVOnly/DRCOnly-Routing",
        "Unterstützung für GamePad, Pro Controller, Classic, Wii Remote IR (2,5–3,0 px Entprellung) und nn::swkbd",
      ],
    },
    "slime-rancher-v42-wup": {
      title: "Slime Rancher — WUP-Build v42",
      intro:
        "Das Release-WUP SlimeRancher_WiiU_NoLog (902 MB, Title ID 0005000021000002) ist verfügbar — ohne SD-Logging, mit dreistufigem FastSyncLoad v42 und behobener HUD-Regression aus v41.",
      sections: [
        {
          heading: "Optimierung von Welt, GPU und Core-2-SIMD",
          body: "Statisches Batching senkte die Welt-Submeshes von 24.434 auf 2.686 (-70.436 überflüssige Objekte), WPVS mit 12.742 Zellen verwirft über 32 % der Batches vor der GPU, und das native Plugin slime_wiiu_nolog.rpl erledigt das räumliche Culling von 512 Aktoren per PowerPC-SIMD auf Core 2.",
        },
        {
          heading: "Live-Karte auf dem GamePad und Hardware-GCADPCM",
          body: "Alle 583 Audioclips wurden für den 120-MHz-AX-DSP nach GCADPCM konvertiert (~0 % CPU), mit Patch für gleichzeitige TV- und GamePad-Ausgabe. Die Touch-Karte MapUI aktualisiert bei Bedarf (3–15 Hz, ~0,05 ms GPU), ohne das Spiel zu pausieren.",
        },
      ],
      changelog: [
        "Öffentliches WUP-Paket SlimeRancher_WiiU_NoLog-WUP.zip (902 MB, AES/TMD/FST PASS)",
        "100 % Full-AOT (50.719 Methoden) + 3.786 native GX2-Shader + Luma-only AMD CAS (720p→576p)",
        "FastSyncLoad v42, Proxy-Vista farClipPlane und HUD-Sub-Canvas-Fix nach v41",
        "100 % Hardware-GCADPCM-Audio + unabhängige Touch-Karte auf dem GamePad",
      ],
    },
    "minecraft-dualscreen-1-0": {
      title: "Minecraft — getrennte Bildschirme in v688",
      intro:
        "Der aktualisierte Build von Minecraft: Wii U Edition steht in zwei Formaten bereit — eigenständige Aroma-.wuhb (1,41 GB) und vollständiger WUP Installer (1,44 GB).",
      sections: [
        {
          heading: "Volles 1080p-TV + unabhängiges 854×480-GamePad",
          body: "SeparateGamePad gibt Spieler 1 das gesamte TV-Bild über den kombinierten AMD-FidelityFX-CAS- (0,38) und Gamma-Shader, während Spieler 2 auf dem GamePad ein eigenes Bild mit skalierten Menüs (1,14×–1,35×) und exaktem Touch-Remapping erhält.",
        },
        {
          heading: "Getrenntes Audio auf Core 2 und zwei Installationswege",
          body: "Das rekonstruierte Miles Sound System + BinkA läuft auf Core 2 (128 AX-Stimmen) mit zwei 3D-Hörern und zwei Musik-Streams. Nutze .wuhb für den SD-Start unter Aroma oder WUP Installer für NAND/USB.",
        },
      ],
      changelog: [
        "Zwei Formate: Minecraft.WiiU.wuhb (1,41 GB) und Minecraft_WiiU-WUP.zip (1,44 GB, v688)",
        "Kombinierter Shader AMD FidelityFX CAS (0,38) + Gamma für 720p→1080p auf TV in 22 MB MEM1",
        "Skalierbare DualScreenUI (1,14× / 1,35×) mit präzisem VPAD-Touch-Remapping",
        "Zwei unabhängige 3D-Hörer und zwei Musik-Streams (HDMI vs. GamePad 3,5 mm)",
      ],
    },
    "subnautica-hardware": {
      title: "Subnautica — Grafiktests auf der Wii U",
      intro:
        "Der experimentelle Build v18 (Title ID 0005000021000003) erreicht 100 % Full-AOT, bringt RenderTextures in 23–29 MB MEM1 unter und verlagert FMOD Studio auf Core 2.",
      sections: [
        {
          heading: "Technische Basis von v18",
          body: "5.600 GX2-Shader validiert, Single-RT WBOIT umgesetzt und 768×432→1280×720 AMD CAS (sharp=0,80) unter einem scharfen nativen 720p-UI kombiniert. Der Speicherverbrauch bleibt stabil bei 554–563 MB.",
        },
        {
          heading: "Leistung und nächster Schritt",
          body: "In Cemu hält die Unterwasserwelt 24–30 FPS; auf echter Wii U laufen Menüs und Audio stabil, während der offene 3D-Ozean noch bei ~10 FPS liegt. Chunk-Streaming-Optimierung und ein Adapter-Format für PC-Kopien sind in Arbeit.",
        },
      ],
      changelog: [
        "100 % Full-AOT (45.582 Methoden), 5.600 GX2-Shader und Single-RT WBOIT",
        "432p→720p AMD FidelityFX CAS (0,80) + 23–29 MB RT-Budget innerhalb von 32 MB MEM1",
        "Natives fmodstudio.rpl (486 Exporte) auf Core 2 + GamePad- und Pro-Controller-Unterstützung",
      ],
    },
  },

  fr: {
    "acnh-static-recomp-wave9": {
      title: "Animal Crossing — démarrage de l'île en Wave 9",
      intro:
        "Le portage Wii U d'Animal Crossing: New Horizons est en développement et tests actifs, basé sur un recompilateur statique AArch64 → PowerPC32.",
      sections: [
        {
          heading: "149 716 fonctions et 62 HLE en C natif (0 ULP)",
          body: "L'ensemble du code d'ACNH v1.0.0 a été reconstruit en 13 modules Cafe OS avec un noyau PGO acnh_hot_0.rpl (1,22 Mo logeant dans le cache L2 de 2 Mo du Core 1). 62 fonctions critiques (Tiers 1–5 avec SIMD Paired Singles) passent 10 378 / 10 378 tests différentiels Unicorn (ARM64 vs C, 0 ULP).",
        },
        {
          heading: "Mesures actuelles et étape suivante",
          body: "Le chargement tourne à 57–60 FPS, l'aéroport à 14,5–20,7 FPS et l'île 3D avec feu de camp et ombres à 10–14 FPS (pic 24,3 FPS), avec audio AX DSP 48 kHz et zéro plantage. Les travaux portent sur l'optimisation d'AcnhMain (Wave 9) et l'essai du WUP (3,6 Go) sur console réelle.",
        },
      ],
      changelog: [
        "4 299 shaders Maxwell → Latte GX2 (0 erreur), carte d'ombres MEM1 768×768 D16+HiZ, DRS 5 paliers + Luma AMD CAS",
        "Wave 9 Tier-5 SIMD HLE (g3d, occlusion, BCSV, vent/feuillage, LiSPSM, nn::vfx) + 7 hooks de performance",
        "RomFS réduit de 6,3 à 3,4 Go (61 597 archives WLZ4 + BC1–5 linéaire) et WUP 3,6 Go vérifié",
      ],
    },
    "buckshot-build116-release": {
      title: "Buckshot Roulette — duel local dans Build 116",
      intro:
        "La version Build 116 / title_version 44 est publiée en deux formats : Aroma .wuhb (303 Mo) et WUP Installer (313 Mo, vérifié AES/TMD/H0–H3).",
      sections: [
        {
          heading: "Runtime C++20 dédié et 28 shaders GX2 natifs",
          body: "Le portage tourne sans le moteur Godot sur la console : GDScript est traduit en coroutines C++20 (co_task.h) et 28 shaders sont compilés hors ligne avec CafeGLSL 1.0.0-rc1. Par défaut, la 3D est rendue en 720p puis mise à l'échelle en 1080p sur TV par AMD CAS.",
        },
        {
          heading: "AX DSP + IMA-ADPCM 4 bits et 1v1 local",
          body: "Le passage sur AX DSP matériel en IMA-ADPCM 4 bits a réduit la taille de 1,28 Go à 303 Mo. Le mode 1v1 local (TV = P1, GamePad = P2) sépare caméras, visibilité des objets et audio (TVOnly/DRCOnly), avec clavier système nn::swkbd et les 17 langues.",
        },
      ],
      changelog: [
        "Deux formats prêts sur les miroirs Parhelio : BuckshotRoulette.wuhb (303 Mo) et WUP Installer (313 Mo)",
        "28 shaders GX2 natifs + upscale 720p→1080p AMD CAS + effets VHS du lobby et ciel procédural",
        "AX DSP natif + IMA-ADPCM avec streaming >512 Ko sur Core 2 et routage TVOnly/DRCOnly",
        "Support GamePad, Pro Controller, Classic, Wii Remote IR (filtrage 2,5–3,0 px) et nn::swkbd",
      ],
    },
    "slime-rancher-v42-wup": {
      title: "Slime Rancher — version WUP v42",
      intro:
        "La version WUP SlimeRancher_WiiU_NoLog (902 Mo, Title ID 0005000021000002) est disponible sans écriture de logs sur SD, avec chargement rapide FastSyncLoad v42 et correction de la régression HUD de v41.",
      sections: [
        {
          heading: "Optimisation du monde, du GPU et SIMD sur Core 2",
          body: "Le batching statique a ramené les sous-maillages de 24 434 à 2 686 (-70 436 objets superflus), le WPVS à 12 742 cellules écarte plus de 32 % des lots avant le GPU et le plugin natif slime_wiiu_nolog.rpl effectue le culling de 512 acteurs en SIMD PowerPC sur Core 2.",
        },
        {
          heading: "Carte en direct sur GamePad et audio GCADPCM matériel",
          body: "Les 583 clips audio sont encodés en GCADPCM pour l'AX DSP 120 MHz (~0 % CPU) avec un patch pour sortie simultanée TV et GamePad. La carte tactile MapUI se rafraîchit à la demande (3–15 Hz, ~0,05 ms GPU) sans interrompre la partie.",
        },
      ],
      changelog: [
        "Paquet WUP public SlimeRancher_WiiU_NoLog-WUP.zip (902 Mo, AES/TMD/FST PASS)",
        "100 % Full-AOT (50 719 méthodes) + 3 786 shaders GX2 natifs + Luma-only AMD CAS (720p→576p)",
        "FastSyncLoad v42, Proxy-Vista farClipPlane et correctif HUD sub-canvas après v41",
        "100 % audio GCADPCM matériel + carte tactile indépendante sur le GamePad",
      ],
    },
    "minecraft-dualscreen-1-0": {
      title: "Minecraft — écrans séparés dans v688",
      intro:
        "La build mise à jour de Minecraft: Wii U Edition est disponible sur les miroirs Parhelio en deux formats — .wuhb autonome pour Aroma (1,41 Go) et WUP Installer complet (1,44 Go).",
      sections: [
        {
          heading: "TV 1080p complet + GamePad 854×480 indépendant",
          body: "Le mode SeparateGamePad attribue toute la TV au joueur 1 via le shader fusionné AMD FidelityFX CAS (0,38) + Gamma, et un rendu dédié sur GamePad au joueur 2 avec menus agrandis (1,14×–1,35×) et remappage tactile précis.",
        },
        {
          heading: "Audio séparé sur Core 2 et deux modes d'installation",
          body: "Miles Sound System + BinkA reconstruit fonctionne sur Core 2 (128 voix AX) avec deux auditeurs 3D et deux flux musicaux. Utilisez .wuhb depuis la carte SD sous Aroma ou WUP Installer pour NAND/USB.",
        },
      ],
      changelog: [
        "Deux formats : Minecraft.WiiU.wuhb (1,41 Go) et Minecraft_WiiU-WUP.zip (1,44 Go, v688)",
        "Shader fusionné AMD FidelityFX CAS (0,38) + Gamma pour 720p→1080p sur TV dans 22 Mo MEM1",
        "DualScreenUI redimensionné (1,14× / 1,35×) avec remappage exact des coordonnées tactiles VPAD",
        "Deux auditeurs audio 3D indépendants et deux flux musicaux (HDMI vs GamePad 3,5 mm)",
      ],
    },
    "subnautica-hardware": {
      title: "Subnautica — tests graphiques sur Wii U",
      intro:
        "La build expérimentale v18 (Title ID 0005000021000003) atteint 100 % Full-AOT, fait tenir ses RenderTexture dans 23–29 Mo de MEM1 et déporte FMOD Studio sur Core 2.",
      sections: [
        {
          heading: "Socle technique v18",
          body: "5 600 shaders GX2 validés, Single-RT WBOIT implémenté et mise à l'échelle 768×432→1280×720 AMD CAS (sharp=0,80) sous une interface native 720p nette. La mémoire reste stable à 554–563 Mo.",
        },
        {
          heading: "Performances et prochaine étape",
          body: "Sous Cemu, le monde sous-marin tourne à 24–30 FPS ; sur Wii U réelle, menus et son sont stables mais l'océan 3D reste vers ~10 FPS. L'optimisation du streaming de chunks et un format adaptateur sur copie PC sont en cours.",
        },
      ],
      changelog: [
        "100 % Full-AOT (45 582 méthodes), 5 600 shaders GX2 et Single-RT WBOIT",
        "AMD FidelityFX CAS 432p→720p (0,80) + budget RT 23–29 Mo dans 32 Mo MEM1",
        "fmodstudio.rpl natif (486 exports) sur Core 2 + support GamePad et Pro Controller",
      ],
    },
  },

  es: {
    "acnh-static-recomp-wave9": {
      title: "Animal Crossing — arranque de la isla en Wave 9",
      intro:
        "El port de Animal Crossing: New Horizons para Wii U está en desarrollo y pruebas activas, construido con un recompilador estático propio AArch64 → PowerPC32.",
      sections: [
        {
          heading: "149 716 funciones y 62 HLE en C nativo (0 ULP)",
          body: "Todo el código de ACNH v1.0.0 se recompiló en 13 módulos de Cafe OS con el núcleo PGO acnh_hot_0.rpl (1.22 MB dentro de los 2 MB de caché L2 de Core 1). 62 funciones críticas (Tiers 1–5 con SIMD Paired Singles) superan 10 378 / 10 378 pruebas diferenciales en Unicorn (ARM64 frente a C, 0 ULP).",
        },
        {
          heading: "Mediciones actuales y siguiente paso",
          body: "La carga mantiene 57–60 FPS, el aeropuerto 14.5–20.7 FPS y la isla 3D con hoguera y sombras 10–14 FPS (pico 24.3 FPS) con audio AX DSP de 48 kHz y cero bloqueos. Continúa la optimización de AcnhMain (Wave 9) y la prueba del WUP (3.6 GB) en consola física.",
        },
      ],
      changelog: [
        "4 299 shaders Maxwell → Latte GX2 (0 errores), mapa de sombras MEM1 768×768 D16+HiZ, DRS de 5 pasos + Luma AMD CAS",
        "Wave 9 Tier-5 SIMD HLE (g3d, oclusión, BCSV, viento/follaje, LiSPSM, nn::vfx) + 7 hooks de rendimiento",
        "RomFS reducido de 6.3 a 3.4 GB (61 597 archivos WLZ4 + BC1–5 lineal) y WUP de 3.6 GB verificado",
      ],
    },
    "buckshot-build116-release": {
      title: "Buckshot Roulette — duelo local en Build 116",
      intro:
        "Se publica Build 116 / title_version 44 en dos formatos: Aroma .wuhb (303 MB) y WUP Installer (313 MB, verificación AES/TMD/H0–H3 PASS).",
      sections: [
        {
          heading: "Runtime C++20 propio y 28 shaders GX2 nativos",
          body: "El port prescinde del motor Godot en la consola: GDScript se traduce a corrutinas C++20 (co_task.h) y los 28 shaders se compilan offline con CafeGLSL 1.0.0-rc1. Por defecto el 3D se renderiza en 720p y se escala a 1080p en TV con AMD CAS.",
        },
        {
          heading: "AX DSP + IMA-ADPCM de 4 bits y 1v1 local",
          body: "Migrar el audio a AX DSP por hardware con IMA-ADPCM de 4 bits redujo la compilación de 1.28 GB a 303 MB. El duelo local 1v1 (TV = P1, GamePad = P2) separa cámaras, visibilidad de objetos y sonido (TVOnly/DRCOnly), e incluye teclado del sistema nn::swkbd y los 17 idiomas.",
        },
      ],
      changelog: [
        "Dos formatos listos en los espejos de Parhelio: BuckshotRoulette.wuhb (303 MB) y WUP Installer (313 MB)",
        "28 shaders GX2 nativos + reescalado 720p→1080p AMD CAS + efectos VHS del lobby y cielo procedimental",
        "AX DSP nativo + IMA-ADPCM con streaming >512 KB en Core 2 y enrutamiento TVOnly/DRCOnly",
        "Soporte para GamePad, Pro Controller, Classic, Wii Remote IR (filtro 2.5–3.0 px) y nn::swkbd",
      ],
    },
    "slime-rancher-v42-wup": {
      title: "Slime Rancher — compilación WUP v42",
      intro:
        "Disponible el paquete WUP SlimeRancher_WiiU_NoLog (902 MB, Title ID 0005000021000002) sin registro en SD, con carga rápida FastSyncLoad v42 y corrección de la regresión del HUD de v41.",
      sections: [
        {
          heading: "Optimización del mundo, GPU y SIMD en Core 2",
          body: "El batching estático redujo las submallas del mundo de 24 434 a 2 686 (-70 436 objetos innecesarios), el WPVS de 12 742 celdas descarta más del 32 % de los lotes antes de la GPU y el plugin nativo slime_wiiu_nolog.rpl realiza culling espacial de 512 actores con SIMD PowerPC en Core 2.",
        },
        {
          heading: "Mapa en vivo en GamePad y audio GCADPCM por hardware",
          body: "Los 583 clips de audio se codificaron en GCADPCM para el AX DSP de 120 MHz (~0 % CPU) con parche de salida simultánea en TV y GamePad. El mapa táctil MapUI se actualiza bajo demanda (3–15 Hz, ~0.05 ms GPU) sin pausar la partida.",
        },
      ],
      changelog: [
        "Paquete público WUP Installer SlimeRancher_WiiU_NoLog-WUP.zip (902 MB, AES/TMD/FST PASS)",
        "100 % Full-AOT (50 719 métodos) + 3 786 shaders GX2 nativos + Luma-only AMD CAS (720p→576p)",
        "FastSyncLoad v42, Proxy-Vista farClipPlane y corrección de HUD sub-canvas tras v41",
        "100 % audio GCADPCM por hardware + mapa táctil independiente en GamePad",
      ],
    },
    "minecraft-dualscreen-1-0": {
      title: "Minecraft — pantallas separadas en v688",
      intro:
        "La compilación actualizada de Minecraft: Wii U Edition está disponible en los espejos de Parhelio en dos formatos: .wuhb autónomo para Aroma (1.41 GB) y WUP Installer completo (1.44 GB).",
      sections: [
        {
          heading: "TV 1080p completo + GamePad 854×480 independiente",
          body: "El modo SeparateGamePad asigna toda la TV al jugador 1 con el shader fusionado AMD FidelityFX CAS (0.38) + Gamma, y un renderizado propio en el GamePad al jugador 2 con menús escalados (1.14×–1.35×) y remapeo táctil preciso.",
        },
        {
          heading: "Audio separado en Core 2 y dos formatos de instalación",
          body: "Miles Sound System + BinkA reconstruido corre en Core 2 (128 voces AX) con dos oyentes 3D y dos flujos de música. Elige .wuhb para lanzar desde SD en Aroma o WUP Installer para NAND/USB.",
        },
      ],
      changelog: [
        "Dos formatos: Minecraft.WiiU.wuhb (1.41 GB) y Minecraft_WiiU-WUP.zip (1.44 GB, v688)",
        "Shader fusionado AMD FidelityFX CAS (0.38) + Gamma para 720p→1080p en TV dentro de 22 MB MEM1",
        "DualScreenUI escalado (1.14× / 1.35×) con remapeo exacto de toques VPAD",
        "Dos oyentes de audio 3D independientes y dos flujos musicales (HDMI frente a GamePad 3.5 mm)",
      ],
    },
    "subnautica-hardware": {
      title: "Subnautica — pruebas gráficas en Wii U",
      intro:
        "La compilación experimental v18 (Title ID 0005000021000003) alcanzó el 100 % Full-AOT, ajustó RenderTexture en 23–29 MB de MEM1 y trasladó FMOD Studio a Core 2.",
      sections: [
        {
          heading: "Base técnica de v18",
          body: "Se validaron 5 600 shaders GX2, se implementó Single-RT WBOIT y el reescalado 768×432→1280×720 AMD CAS (sharp=0.80) bajo una interfaz nativa 720p nítida. La memoria se mantiene estable en 554–563 MB.",
        },
        {
          heading: "Rendimiento y siguiente paso",
          body: "En Cemu el entorno submarino sostiene 24–30 FPS; en Wii U real los menús y el sonido son estables mientras el océano 3D ronda los ~10 FPS. Se trabaja en optimizar el streaming de chunks y el formato adaptador sobre copia de PC.",
        },
      ],
      changelog: [
        "100 % Full-AOT (45 582 métodos), 5 600 shaders GX2 y Single-RT WBOIT",
        "AMD FidelityFX CAS 432p→720p (0.80) + presupuesto RT de 23–29 MB dentro de 32 MB MEM1",
        "fmodstudio.rpl nativo (486 exportaciones) en Core 2 + soporte de GamePad y Pro Controller",
      ],
    },
  },

  ja: {
    "acnh-static-recomp-wave9": {
      title: "Animal Crossing — Wave 9 で3D島が起動",
      intro:
        "独自の静的リコンパイラ（AArch64 → PowerPC32）を用いた Wii U 版 Animal Crossing: New Horizons の移植を開発・検証中です。",
      sections: [
        {
          heading: "149,716 関数と 62 個のネイティブ C HLE（0 ULP）",
          body: "ACNH v1.0.0 の全コードを 13 個の Cafe OS モジュールへ再構築し、PGO 最適化コア acnh_hot_0.rpl（1.22 MB）を Core 1 の 2 MB L2 キャッシュ内に収めました。高負荷な 62 関数（Tiers 1–5、Paired Singles SIMD 採用）は Unicorn 差分テスト 10,378 / 10,378 件を 0 ULP で通過しています。",
        },
        {
          heading: "現在の計測値と次のステップ",
          body: "島のロードは 57–60 FPS、飛行場は 14.5–20.7 FPS、焚き火と影を含む 3D の島は 10–14 FPS（最大 24.3 FPS）で、48 kHz AX DSP 音声出力とクラッシュゼロを確認済みです。現在は AcnhMain の高速化（Wave 9）と実機 Wii U での 3.6 GB WUP 検証を準備しています。",
        },
      ],
      changelog: [
        "Maxwell → Latte GX2 シェーダー 4,299 本（エラー 0）、MEM1 シャドウマップ 768×768 D16+HiZ、5 段階 DRS + Luma AMD CAS",
        "Wave 9 Tier-5 SIMD HLE（g3d、オクルージョン、BCSV、風/草木、LiSPSM、nn::vfx）+ 7 個のエンジン性能フック",
        "RomFS を 6.3 GB から 3.4 GB へ圧縮（WLZ4 アーカイブ 61,597 件 + リニア BC1–5）および 3.6 GB WUP の暗号検証完了",
      ],
    },
    "buckshot-build116-release": {
      title: "Buckshot Roulette — Build 116 でローカル対戦に対応",
      intro:
        "Build 116 / title_version 44 を Aroma .wuhb（303 MB）と WUP Installer（313 MB、AES/TMD/H0–H3 検証済み）の 2 形式で公開しました。",
      sections: [
        {
          heading: "独自 C++20 ランタイムと 28 本のネイティブ GX2 シェーダー",
          body: "コンソール上で Godot エンジンを使わず動作します。GDScript を C++20 コルーチン（co_task.h）へ変換し、28 本のシェーダーを CafeGLSL 1.0.0-rc1 で事前コンパイルしました。標準設定では 3D を 720p で描画し、TV 向けに AMD CAS で 1080p へアップスケールします。",
        },
        {
          heading: "AX DSP + 4-bit IMA-ADPCM とローカル 1v1",
          body: "音声をハードウェア AX DSP + 4-bit IMA-ADPCM へ移行したことで、ビルド容量を 1.28 GB から 303 MB へ削減しました。ローカル 1v1（TV = P1、GamePad = P2）ではカメラ、アイテムの一人称/三人称表示、音声（TVOnly/DRCOnly）を完全分離し、nn::swkbd と全 17 言語に対応します。",
        },
      ],
      changelog: [
        "Parhelio ミラーに 2 形式を公開：BuckshotRoulette.wuhb（303 MB）と WUP Installer（313 MB）",
        "ネイティブ GX2 シェーダー 28 本 + 720p→1080p AMD CAS + ロビー VHS・プロシージャル空演出",
        "ネイティブ AX DSP + IMA-ADPCM（512 KB 超の Core 2 ストリーミング、TVOnly/DRCOnly 分離）",
        "GamePad、Proコントローラー、クラシック、Wiiリモコン IR（2.5–3.0 px フィルタ）および nn::swkbd 対応",
      ],
    },
    "slime-rancher-v42-wup": {
      title: "Slime Rancher — WUP ビルド v42",
      intro:
        "SD ログ出力を削除し、3 段階高速ロード FastSyncLoad v42 と v41 の HUD 退行修正を反映した WUP ビルド SlimeRancher_WiiU_NoLog（902 MB、Title ID 0005000021000002）を公開しました。",
      sections: [
        {
          heading: "ワールド・GPU・Core 2 SIMD 最適化",
          body: "静的バッチングでサブメッシュ数を 24,434 から 2,686 へ削減（不要オブジェクト -70,436 件）し、12,742 セルの WPVS が GPU 前に 32% 超のバッチをカリングします。さらにネイティブプラグイン slime_wiiu_nolog.rpl が Core 2 上で 512 アクターの空間カリングを PowerPC SIMD で処理します。",
        },
        {
          heading: "GamePad ライブマップとハードウェア GCADPCM 音声",
          body: "全 583 クリップを 120 MHz AX DSP 用 GCADPCM に変換（CPU 負荷ほぼ 0%）し、TV と GamePad への同時出力パッチを適用しました。GamePad のタッチマップ MapUI は必要時のみ更新され（3–15 Hz、GPU ~0.05 ms）、ゲームを一時停止しません。",
        },
      ],
      changelog: [
        "WUP Installer パッケージ SlimeRancher_WiiU_NoLog-WUP.zip を公開（902 MB、AES/TMD/FST PASS）",
        "100% Full-AOT（50,719 メソッド）+ ネイティブ GX2 シェーダー 3,786 本 + Luma-only AMD CAS（720p→576p）",
        "FastSyncLoad v42、Proxy-Vista farClipPlane、v41 後の HUD sub-canvas 修正",
        "全音声のハードウェア GCADPCM 化 + GamePad 独立タッチマップ",
      ],
    },
    "minecraft-dualscreen-1-0": {
      title: "Minecraft — v688 の独立2画面モード",
      intro:
        "更新版 Minecraft: Wii U Edition を Aroma 用スタンドアロン .wuhb（1.41 GB）とフル WUP Installer（1.44 GB）の 2 形式で Parhelio ミラーに公開しました。",
      sections: [
        {
          heading: "フル 1080p TV + 独立 854×480 GamePad",
          body: "SeparateGamePad モードでは、プレイヤー 1 が融合シェーダー AMD FidelityFX CAS（sharpness 0.38）+ Gamma による TV 全画面を使用し、プレイヤー 2 が拡大メニュー（1.14×–1.35×）と正確なタッチ座標補正を備えた独立 GamePad 画面でプレイできます。",
        },
        {
          heading: "Core 2 音声分離と 2 種類の導入形式",
          body: "再構築した Miles Sound System + BinkA が Core 2（AX 128 ボイス）で動作し、2 つの 3D リスナーと 2 系統の BGM を分離出力します。SD 起動なら Aroma 用 .wuhb、NAND/USB 導入なら WUP Installer を選択できます。",
        },
      ],
      changelog: [
        "2 形式を公開：Minecraft.WiiU.wuhb（1.41 GB）と Minecraft_WiiU-WUP.zip（1.44 GB、v688）",
        "22 MB MEM1 内で動作する 720p→1080p TV 用融合シェーダー AMD FidelityFX CAS（0.38）+ Gamma",
        "正確な VPAD タッチ補正を備えた拡大 DualScreenUI（1.14× / 1.35×）",
        "2 つの独立 3D オーディオリスナーと 2 系統の音楽出力（HDMI と GamePad 3.5 mm）",
      ],
    },
    "subnautica-hardware": {
      title: "Subnautica — Wii U グラフィックス検証",
      intro:
        "実験ビルド v18（Title ID 0005000021000003）で 100% Full-AOT コンパイルを達成し、RenderTexture を MEM1 の 23–29 MB 内に収め、FMOD Studio を Core 2 へ分離しました。",
      sections: [
        {
          heading: "v18 の技術基盤",
          body: "5,600 本の GX2 シェーダーを検証し、Single-RT WBOIT と 768×432→1280×720 AMD CAS（sharp=0.80）を鮮明なネイティブ 720p UI の背面に統合しました。メモリ使用量は 554–563 MB で安定しています。",
        },
        {
          heading: "パフォーマンスと次の課題",
          body: "Cemu では水中ワールドが 24–30 FPS を維持しています。Wii U 実機ではメニューと音声が安定動作する一方、3D 外洋はまだ約 10 FPS のため、チャンクストリーミングの最適化と PC 版向けクリーンアダプター形式の設計を進めています。",
        },
      ],
      changelog: [
        "100% Full-AOT（45,582 メソッド）、5,600 本の GX2 シェーダー、Single-RT WBOIT",
        "432p→720p AMD FidelityFX CAS（0.80）+ 32 MB MEM1 内の RT 23–29 MB 設計",
        "Core 2 上のネイティブ fmodstudio.rpl（486 エクスポート）+ GamePad・Proコントローラー対応",
      ],
    },
  },
};
