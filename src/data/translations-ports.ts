export type NonRuLocale = "en" | "de" | "fr" | "es" | "ja";

export interface PortLocaleData {
  note: string;
  players: string;
  genre: string;
  tvRole: string;
  gamepadRole: string;
  notice?: string;
  telemetry: { label: string; value: string }[];
  galleryCaptions: string[];
  faq: { q: string; a: string }[];
  developerCredit: string;
}

export interface AppLocaleData {
  note: string;
  specs: { label: string; value: string }[];
  screenshotCaptions?: string[];
}

export const PORT_TRANSLATIONS: Record<
  NonRuLocale,
  Record<string, PortLocaleData>
> = {
  en: {
    minecraft: {
      note: "Local co-op. One player on the TV, the second on the GamePad.",
      players: "2 players · TV + GamePad",
      genre: "Sandbox · 2P Co-op",
      tvRole: "Full-screen Player 1 view (720p→1080p AMD FidelityFX CAS)",
      gamepadRole:
        "Independent Player 2 view + scaled touch UI + separate AX audio",
      telemetry: [
        { label: "Version / Title ID", value: "Update v688 · 00050000101D7500" },
        { label: "Formats", value: "Aroma .wuhb (1.41 GB) · WUP .zip (1.44 GB)" },
        { label: "2P Mode", value: "TV 1080p CAS + GamePad 480p" },
        { label: "Saves", value: "nn::save · 512 MB quota (480 MB limit) · up to 99 worlds" },
      ],
      galleryCaptions: [
        "Waterfall valley — classic Wii U Edition world",
        "Abandoned mineshaft — Player 2 perspective",
        "Super Mario Mash-Up Pack world on Wii U",
        "Classic Minecraft: Wii U Edition start menu",
        "Update Aquatic underwater biomes and coral reefs",
      ],
      faq: [
        {
          q: "What is the difference between .wuhb (Aroma) and WUP Installer (.zip)?",
          a: "Minecraft.WiiU.wuhb (1.41 GB) goes into sd:/wiiu/apps/ and launches directly from the Wii U Menu under Aroma without installation. Minecraft_WiiU-WUP.zip (1.44 GB, Title ID 00050000101D7500 v688) extracts to sd:/install/Minecraft_WiiU/ and installs to NAND/USB via WUP Installer GX2 for faster loading and native nn::save.",
        },
        {
          q: "How do I enable dual-screen co-op and separate audio?",
          a: "Separate GamePad (SeparateGamePadCheckbox) is enabled by default and can be toggled in the in-game settings. Player 1 plays on the TV (Pro Controller / Classic / Wii Remote), while Player 2 uses the Wii U GamePad. Audio splits automatically in hardware via AX DSP on Core 2 (HDMI vs GamePad 3.5 mm).",
        },
        {
          q: "Is this a mod of the original binary or a source build?",
          a: "It is a full build from C++ decompilation (3,753 .cpp and 4,016 .hpp/.h files, RedHills Clang 19 + WUT): Minecraft.Client.rpx (8.95 MB) contains no original binary code while remaining fully compatible with nn::save (512 MB quota / 480 MB limit, up to 99 worlds).",
        },
      ],
      developerCredit:
        "Original game: Mojang / 4J Studios · C++ DualScreenUI & CAS: Parhelio / Nikita56792",
    },
    buckshot: {
      note: "Local duel on one console. Each player gets a private screen and items.",
      players: "1–2 players · TV ↔ GamePad",
      genre: "Horror · 1v1 Duel",
      tvRole: "Player 1 camera (720p→1080p AMD CAS) + dedicated TVOnly audio",
      gamepadRole:
        "Independent Player 2 camera (854×480) + touchscreen + private DRCOnly audio",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formats", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Graphics", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Languages / Mode", value: "17 languages · SP + local 2P (no online)" },
      ],
      notice:
        "Online multiplayer (Join Game) is disabled — full single-player campaign against the Dealer and local 1v1 (TV + GamePad) are available. .wuhb saves are stored in SD:/save/openbr/.",
      galleryCaptions: [
        "At the table facing the Dealer",
        "12-gauge shells, shotgun, and table items",
        "Underground club multiplayer table",
        "Restroom mirror before starting a match",
        "Liability waiver before entering the room",
      ],
      faq: [
        {
          q: "Should I download .wuhb or WUP Installer (.zip)?",
          a: "For instant launch under Aroma, download BuckshotRoulette.wuhb (303 MB) and place it in sd:/wiiu/apps/ (saves go to SD:/save/openbr/). To install a Wii U Menu channel icon, download BuckshotRoulette_WiiU-WUP.zip (313 MB, Title ID 000500001337B001, Region Free), extract to sd:/install/BuckshotRoulette_WiiU/, and install via WUP Installer GX2 or NUSspli.",
        },
        {
          q: "How does Build 127 differ from the PC release?",
          a: "Alongside the full single-player campaign and all 17 languages, it adds an exclusive local 1v1 mode on a single console (TV = P1, GamePad = P2 with separate cameras, private Magnifying Glass shell inspection, targeted VPAD/WPAD rumble, and split audio). Online multiplayer (Join Game) is disabled; SD:/openbr_render.cfg lets you switch between 720p+CAS, 1080p, and auto.",
        },
        {
          q: "Which controllers are supported?",
          a: "Wii U GamePad (sticks, buttons, VPAD rumble, and touchscreen with 2.5 px debounce), Wii U Pro Controller, Classic Controller, and Wii Remote (+ Nunchuk, IR pointer with 1.2 px filtering, Wii Remote speaker 3 kHz ADPCM, and WPAD rumble).",
        },
      ],
      developerCredit:
        "Original game: Mike Klubnika / CRITICAL REFLEX · Native C++20 Wii U port: Parhelio / Nikita56792",
    },
    slime: {
      note: "The ranch on the TV, live interactive world map on the GamePad.",
      players: "1 player · TV + GamePad map",
      genre: "Adventure · Ranch",
      tvRole: "Ranch world 720p→576p DRS + OnscreenTV-CAS @ 30 FPS",
      gamepadRole:
        "Independent native 854×480 MapUI (7.5–30 Hz, 1:1 touch without pausing)",
      telemetry: [
        { label: "Version / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Format", value: "WUP Installer .zip only (918 MB)" },
        { label: "Graphics", value: "DRS 720p→576p + OnscreenTV-CAS · 30 FPS" },
        { label: "Verification", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Available as WUP Installer only (no .wuhb — Unity RPX + 13 .rpl modules install as a full title). Extract to sd:/install/SlimeRancher_WiiU_NoLog/ and install via WUP Installer GX2 or NUSspli (CFW with sigpatches required). Shadows, SSAO, Bloom, and MSAA are disabled to hold 30 FPS.",
      galleryCaptions: [
        "Pink slimes in a corral and vacpack gameplay",
        "Helper drones and honey slimes on the ranch",
        "Rare gold slime in the Ancient Ruins",
        "Crystal and pink largos inside a cavern",
        "High-speed slime gathering across the valley",
      ],
      faq: [
        {
          q: "Why is it WUP Installer only with no .wuhb build?",
          a: "The port runs on the console Unity-master.rpx engine with 13 dynamic .rpl modules and system /$SAVE storage, so it packages exclusively as a full WUP title (Title ID 0005000021000002, Region Free). Extract to sd:/install/SlimeRancher_WiiU_NoLog/ and install with WUP Installer GX2 or NUSspli (requires CFW with sigpatches).",
        },
        {
          q: "How do I enable the map on the Wii U GamePad?",
          a: "Open the in-game Options menu and toggle GamePad map output. The native 854×480 map renders on demand (7.5–30 Hz), does not pause TV gameplay, and isolates touch input from the vacpack and camera.",
        },
        {
          q: "What visual trade-offs were made to target 30 FPS?",
          a: "Shadows, SSAO, Bloom, MSAA, and HDR are disabled; water uses LOW mode, and dynamic resolution scales down to 576p under load with OnscreenTV-CAS sharpening (menus remain native 720p). Safe2ndSaveRAM and 4-stage FastAnimAsyncLoad v45 keep late saves within the ~849 MB RAM limit (100% of ranch plots, corrals, and gordos are preserved).",
        },
      ],
      developerCredit:
        "Original game: Monomi Park · Full-AOT Unity → Wii U GX2 port: Parhelio / Nikita56792",
    },
    acnh: {
      note: "Static recompilation from Switch. Wave 9 boots the 3D island.",
      players: "1 player · TV + Off-TV GamePad",
      genre: "Life simulation · Island",
      tvRole: "3D island v1.0.0: 5-step DRS 75–100% + AMD CAS + 720p UI",
      gamepadRole:
        "Hardware Off-TV mirror (854×480) + 1280×720 touchscreen + gyroscope",
      telemetry: [
        { label: "Stage / Title ID", value: "Wave 9 · 0005000021AC0001 (WUP-P-ACNH)" },
        { label: "Loading / Airport", value: "57–60 FPS (loading) · 14.5–20.7 FPS (airport)" },
        { label: "3D Island (Cemu)", value: "10–14 FPS (peak 24.3) · MEM1 free · fb=0" },
        { label: "WUP Package / Status", value: "3.6 GB (AES/TMD PASS) · in testing" },
      ],
      notice:
        "In active development and testing (Wave 9): single-threaded AcnhMain budget on the 3D island is being optimized alongside a calibration run of the 3.6 GB WUP package on retail Wii U hardware. The GamePad currently runs in hardware Off-TV Play mode with touchscreen and gyroscope.",
      galleryCaptions: [
        "Actual acnh-wiiu port running in Cemu 2.6 — 3D title Ver. 1.0.0 (TitleId 0005000021AC0001)",
        "Actual Wave 9d frame — evening plaza with Tom Nook, campfire, shadows, and dialogue",
        "Island plaza and villagers (official ACNH screenshot)",
        "NookPhone interface and touch controls",
        "Island coastline and fishing",
        "DIY workbench and item crafting",
        "Player house and exterior layout",
      ],
      faq: [
        {
          q: "Is this a Switch emulator on Wii U or a native port?",
          a: "It is a native static recompilation (AArch64 → C → PowerPC32 Big-Endian): all 149,716 functions of ACNH v1.0.0 are compiled into native Cafe OS binaries (acnh.rpx + 12 .rpl), 4,299 shaders are translated from Maxwell to Latte R600 GX2, and the 62 heaviest functions are rewritten in native C + Espresso Paired Singles SIMD.",
        },
        {
          q: "What works today and why is there no public build yet?",
          a: "The 3D island, airport (14.5–20.7 FPS), evening plaza with Tom Nook, saves, and live 48 kHz AX DSP audio all run, and the 3.6 GB WUP package passes crypto verification. Wave 9 is currently focused on speeding up single-threaded AcnhMain on the dense island (currently 10–14 FPS in Cemu) and calibrating on real Wii U hardware.",
        },
        {
          q: "Is there a separate NookPhone screen on the Wii U GamePad?",
          a: "At this stage the GamePad operates in hardware-downscaled Off-TV Play mode (854×480 via Latte) with calibrated touchscreen input, 6-axis gyroscope, and rumble. A dedicated second-screen NookPhone view is not implemented yet.",
        },
      ],
      developerCredit:
        "Original game: Nintendo EPD · Switch → Wii U static recompilation: Parhelio / Nikita56792",
    },
    subnautica: {
      note: "Experimental port. Ocean rendering and GamePad PDA UI in progress.",
      players: "1 player · TV + GamePad PDA",
      genre: "Survival · Ocean 4546B",
      tvRole: "Planet 4546B ocean with Single-RT WBOIT and native 720p HUD",
      gamepadRole: "Planned Alterra PDA, blueprints, and sonar on GamePad",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shaders / Memory", value: "5,600 GX2 · Alloc 554–563 MB" },
        { label: "Size / Status", value: "9.2 GB WUP · active optimization" },
      ],
      notice:
        "Internal R&D build v18: public downloads are not open yet — ocean chunk streaming is being optimized for Wii U hardware alongside a clean adapter format.",
      galleryCaptions: [
        "Seamoth submersible scanning reef fauna",
        "Seamoth cockpit near the Aurora wreckage",
        "Underwater modular habitat and Cyclops submarine",
        "Reaper Leviathan encounter in the mushroom forest",
        "Bioluminescent depths and Crabsquid",
      ],
      faq: [
        {
          q: "Is the game playable to completion on retail Wii U hardware yet?",
          a: "Not yet — this is R&D build v18 (Title ID 0005000021000003). It holds 24–30 FPS in Cemu, while on real hardware with stable 554–563 MB memory usage the open ocean sits around 10 FPS; chunk streaming optimization is underway.",
        },
        {
          q: "Why consider an adapter release format?",
          a: "A full WUP package weighs 9.2 GB, so releasing a clean adapter tool that patches a user-supplied PC copy of Subnautica is being evaluated.",
        },
      ],
      developerCredit:
        "Original game: Unknown Worlds Entertainment · R&D v18 port: Parhelio / Nikita56792",
    },
  },

  de: {
    minecraft: {
      note: "Lokaler Koop. Ein Spieler am Fernseher, der zweite auf dem GamePad.",
      players: "2 Spieler · TV + GamePad",
      genre: "Sandbox · 2P-Koop",
      tvRole: "Vollbild-Ansicht für Spieler 1 (720p→1080p AMD FidelityFX CAS)",
      gamepadRole:
        "Eigene Ansicht für Spieler 2 + skaliertes Touch-UI + getrenntes AX-Audio",
      telemetry: [
        { label: "Version / Title ID", value: "Update v688 · 00050000101D7500" },
        { label: "Formate", value: "Aroma .wuhb (1.41 GB) · WUP .zip (1.44 GB)" },
        { label: "2P-Modus", value: "TV 1080p CAS + GamePad 480p" },
        { label: "Spielstände", value: "nn::save · 512 MB Kontingent (480 MB Limit) · bis zu 99 Welten" },
      ],
      galleryCaptions: [
        "Tal mit Wasserfall — klassische Welt der Wii U Edition",
        "Verlassene Mine — Perspektive von Spieler 2",
        "Super Mario Mash-Up Pack auf der Wii U",
        "Klassisches Startmenü von Minecraft: Wii U Edition",
        "Unterwasserbiome und Korallenriffe aus Update Aquatic",
      ],
      faq: [
        {
          q: "Worin unterscheiden sich .wuhb (Aroma) und WUP Installer (.zip)?",
          a: "Minecraft.WiiU.wuhb (1.41 GB) wird nach sd:/wiiu/apps/ kopiert und startet unter Aroma direkt aus dem Wii U-Menü ohne Installation. Minecraft_WiiU-WUP.zip (1.44 GB, Title ID 00050000101D7500 v688) wird nach sd:/install/Minecraft_WiiU/ entpackt und per WUP Installer GX2 auf NAND/USB installiert — mit schnelleren Ladezeiten und nativem nn::save.",
        },
        {
          q: "Wie aktiviere ich den Zweibildschirm-Modus und getrenntes Audio?",
          a: "„Separate GamePad“ (SeparateGamePadCheckbox) ist standardmäßig aktiviert und lässt sich in den Spieleinstellungen umschalten. Spieler 1 spielt am TV (Pro Controller / Classic / Wii Remote), Spieler 2 am Wii U GamePad. Der Ton wird per AX DSP auf Core 2 automatisch getrennt (HDMI vs. GamePad 3,5 mm).",
        },
        {
          q: "Ist das ein Mod des Originals oder ein eigener Quellcode-Build?",
          a: "Es handelt sich um einen vollständigen Build aus einer C++-Dekompilation (3.753 .cpp- und 4.016 .hpp/.h-Dateien, RedHills Clang 19 + WUT): Minecraft.Client.rpx (8,95 MB) enthält keinen Original-Binärcode, bleibt aber voll kompatibel zu nn::save (512 MB Kontingent / 480 MB Limit, bis zu 99 Welten).",
        },
      ],
      developerCredit:
        "Originalspiel: Mojang / 4J Studios · C++ DualScreenUI & CAS: Parhelio / Nikita56792",
    },
    buckshot: {
      note: "Lokales Duell auf einer Konsole. Jeder Spieler hat eigenen Bildschirm und Items.",
      players: "1–2 Spieler · TV ↔ GamePad",
      genre: "Horror · 1v1-Duell",
      tvRole: "Kamera für Spieler 1 (720p→1080p AMD CAS) + eigenes TVOnly-Audio",
      gamepadRole:
        "Eigene Perspektive für Spieler 2 (854×480) + Touchscreen + DRCOnly-Audio",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formate", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Grafik", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Sprachen / Modus", value: "17 Sprachen · SP + lokales 2P (kein Online)" },
      ],
      notice:
        "Online-Mehrspieler (Join Game) ist deaktiviert — verfügbar sind die komplette Einzelspieler-Kampagne gegen den Dealer und lokales 1v1 (TV + GamePad). .wuhb-Spielstände liegen in SD:/save/openbr/.",
      galleryCaptions: [
        "Am Spieltisch gegenüber dem Dealer",
        "Schrotpatronen Kaliber 12, Flinte und Gegenstände auf dem Tisch",
        "Mehrspieler-Tisch im Untergrundclub",
        "Waschraum mit Spiegel vor Spielbeginn",
        "Haftungsausschluss vor dem Betreten des Raums",
      ],
      faq: [
        {
          q: "Welches Format sollte ich laden — .wuhb oder WUP Installer (.zip)?",
          a: "Für den Direktstart unter Aroma lade BuckshotRoulette.wuhb (303 MB) nach sd:/wiiu/apps/ (Spielstände in SD:/save/openbr/). Für ein Icon im Wii U-Menü lade BuckshotRoulette_WiiU-WUP.zip (313 MB, Title ID 000500001337B001, Region Free), entpacke nach sd:/install/BuckshotRoulette_WiiU/ und installiere per WUP Installer GX2 oder NUSspli.",
        },
        {
          q: "Wie unterscheidet sich Build 127 von der PC-Version?",
          a: "Zusätzlich zur vollständigen Einzelspieler-Kampagne und allen 17 Sprachen gibt es einen lokalen 1v1-Modus auf einer Konsole (TV = P1, GamePad = P2 mit getrennten Kameras, privater Patronenprüfung per Lupe, gezielter VPAD/WPAD-Vibration und getrenntem Audio). Online-Multiplayer ist deaktiviert; über SD:/openbr_render.cfg lässt sich 720p+CAS / 1080p / auto wählen.",
        },
        {
          q: "Welche Controller werden unterstützt?",
          a: "Wii U GamePad (Sticks, Tasten, VPAD-Vibration und Touchscreen mit 2,5-px-Entprellung), Wii U Pro Controller, Classic Controller sowie Wii Remote (+ Nunchuk, IR-Zeiger mit 1,2-px-Filterung, Wii-Remote-Lautsprecher 3 kHz ADPCM und WPAD-Vibration).",
        },
      ],
      developerCredit:
        "Originalspiel: Mike Klubnika / CRITICAL REFLEX · Nativer C++20-Wii-U-Port: Parhelio / Nikita56792",
    },
    slime: {
      note: "Die Ranch auf dem Fernseher, interaktive Weltkarte auf dem GamePad.",
      players: "1 Spieler · TV + GamePad-Karte",
      genre: "Abenteuer · Ranch",
      tvRole: "Ranch-Welt 720p→576p DRS + OnscreenTV-CAS @ 30 FPS",
      gamepadRole:
        "Unabhängige native 854×480 MapUI (7,5–30 Hz, 1:1-Touch ohne Spielpause)",
      telemetry: [
        { label: "Version / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Format", value: "Nur WUP Installer .zip (918 MB)" },
        { label: "Grafik", value: "DRS 720p→576p + OnscreenTV-CAS · 30 FPS" },
        { label: "Prüfung", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Nur als WUP Installer verfügbar (kein .wuhb — Unity RPX + 13 .rpl werden als regulärer Titel installiert). Nach sd:/install/SlimeRancher_WiiU_NoLog/ entpacken und mit WUP Installer GX2 oder NUSspli installieren (CFW mit Sigpatches erforderlich). Schatten, SSAO, Bloom und MSAA sind für stabile 30 FPS deaktiviert.",
      galleryCaptions: [
        "Pink-Slimes im Gehege und Vacpack im Einsatz",
        "Helferdrohnen und Honig-Slimes auf der Ranch",
        "Seltener Gold-Slime in den Antiken Ruinen",
        "Kristall- und Pink-Largos in einer Höhle",
        "Schnelles Einsammeln von Slimes im Tal",
      ],
      faq: [
        {
          q: "Warum gibt es nur den WUP Installer und keine .wuhb-Datei?",
          a: "Der Port nutzt die Konsolen-Engine Unity-master.rpx mit 13 dynamischen .rpl-Modulen und Systemspeicher /$SAVE und wird daher ausschließlich als WUP-Titel gebaut (Title ID 0005000021000002, Region Free). Nach sd:/install/SlimeRancher_WiiU_NoLog/ entpacken und über WUP Installer GX2 oder NUSspli installieren (CFW mit Sigpatches nötig).",
        },
        {
          q: "Wie aktiviere ich die Karte auf dem Wii U GamePad?",
          a: "Öffne im Spiel die Optionen und schalte die Kartenausgabe für das GamePad ein. Die native 854×480-Karte rendert bei Bedarf (7,5–30 Hz), pausiert das TV-Bild nicht und trennt Touch-Eingaben vom Vacpack und der Kamera.",
        },
        {
          q: "Welche grafischen Kompromisse wurden für 30 FPS gemacht?",
          a: "Schatten, SSAO, Bloom, MSAA und HDR sind deaktiviert; Wasser läuft im LOW-Modus und DRS skaliert unter Last bis 576p mit OnscreenTV-CAS (Menüs bleiben nativ in 720p). Safe2ndSaveRAM und 4-stufiges FastAnimAsyncLoad v45 halten große Spielstände im ~849-MB-RAM-Limit (Ranch, Gehege und Gordos bleiben zu 100 % erhalten).",
        },
      ],
      developerCredit:
        "Originalspiel: Monomi Park · Full-AOT Unity → Wii U GX2 Port: Parhelio / Nikita56792",
    },
    acnh: {
      note: "Statische Rekompilierung von Switch. Wave 9 startet die 3D-Insel.",
      players: "1 Spieler · TV + Off-TV GamePad",
      genre: "Lebenssimulation · Insel",
      tvRole: "3D-Insel v1.0.0: 5-stufiges DRS 75–100 % + AMD CAS + 720p-UI",
      gamepadRole:
        "Hardware-Off-TV-Spiegel (854×480) + 1280×720-Touchscreen + Gyroskop",
      telemetry: [
        { label: "Stand / Title ID", value: "Wave 9 · 0005000021AC0001 (WUP-P-ACNH)" },
        { label: "Laden / Flughafen", value: "57–60 FPS (Laden) · 14.5–20.7 FPS (Flughafen)" },
        { label: "3D-Insel (Cemu)", value: "10–14 FPS (Peak 24.3) · MEM1 free · fb=0" },
        { label: "WUP-Paket / Status", value: "3.6 GB (AES/TMD PASS) · im Test" },
      ],
      notice:
        "In aktiver Entwicklung und Erprobung (Wave 9): Das Single-Thread-Budget von AcnhMain auf der 3D-Insel wird optimiert, parallel wird der Kalibrierungslauf des 3,6-GB-WUP-Pakets auf echter Wii U-Hardware vorbereitet. Das GamePad arbeitet aktuell im Hardware-Off-TV-Modus mit Touchscreen und Gyroskop.",
      galleryCaptions: [
        "Realer Start von acnh-wiiu in Cemu 2.6 — 3D-Titel Ver. 1.0.0 (TitleId 0005000021AC0001)",
        "Reales Frame aus Wave 9d — Abendplatz mit Tom Nook, Lagerfeuer, Schatten und Dialog",
        "Inselplatz und Bewohner (offizieller ACNH-Screenshot)",
        "NookPhone-Oberfläche und Touch-Steuerung",
        "Inselküste beim Angeln",
        "Basteltisch und Gegenstands-Crafting",
        "Spielerhaus und Grundstücksgestaltung",
      ],
      faq: [
        {
          q: "Ist das ein Switch-Emulator auf der Wii U oder ein nativer Port?",
          a: "Es ist eine native statische Rekompilierung (AArch64 → C → PowerPC32 Big-Endian): Alle 149.716 Funktionen von ACNH v1.0.0 werden in native Cafe-OS-Binärdateien (acnh.rpx + 12 .rpl) kompiliert, 4.299 Shader von Maxwell nach Latte R600 GX2 übersetzt und die 62 rechenintensivsten Funktionen in nativem C + Espresso Paired Singles SIMD neu umgesetzt.",
        },
        {
          q: "Was funktioniert bereits und warum gibt es noch keinen öffentlichen Download?",
          a: "3D-Insel, Flughafen (14,5–20,7 FPS), Abendplatz mit Tom Nook, Spielstände und 48-kHz-AX-DSP-Audio laufen bereits; das 3,6-GB-WUP-Paket ist kryptografisch verifiziert. In Wave 9 stehen die Beschleunigung des Single-Thread-AcnhMain auf der dichten Insel (derzeit 10–14 FPS in Cemu) und Hardware-Tests an.",
        },
        {
          q: "Gibt es einen eigenen NookPhone-Bildschirm auf dem GamePad?",
          a: "Derzeit arbeitet das GamePad im hardwareseitig herunterskalierten Off-TV-Modus (854×480 über Latte) mit kalibriertem Touchscreen, 6-Achsen-Gyroskop und Vibration. Ein separater zweiter NookPhone-Screen ist noch nicht umgesetzt.",
        },
      ],
      developerCredit:
        "Originalspiel: Nintendo EPD · Statische Rekompilierung Switch → Wii U: Parhelio / Nikita56792",
    },
    subnautica: {
      note: "Experimenteller Port. Ozeangrafik und GamePad-PDA-UI in Arbeit.",
      players: "1 Spieler · TV + GamePad-PDA",
      genre: "Survival · Ozean 4546B",
      tvRole: "Ozean 4546B mit Single-RT WBOIT und nativem 720p-HUD",
      gamepadRole: "Geplante Auslagerung von Alterra-PDA, Bauplänen und Sonar",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shader / Speicher", value: "5.600 GX2 · Alloc 554–563 MB" },
        { label: "Größe / Status", value: "9.2 GB WUP · aktive Optimierung" },
      ],
      notice:
        "Interner R&D-Build v18: Noch kein öffentlicher Download — das Chunk-Streaming des Ozeans wird für Wii U-Hardware optimiert, parallel wird ein reines Adapter-Format geprüft.",
      galleryCaptions: [
        "Seemotte beim Scannen der Rifffauna",
        "Cockpit der Seemotte am Wrack der Aurora",
        "Modulare Unterwasserbasis und Zyklop-U-Boot",
        "Begegnung mit dem Reaper-Leviathan im Pilzwald",
        "Biolumineszente Tiefsee und Krabbenkalmar",
      ],
      faq: [
        {
          q: "Lässt sich das Spiel auf einer echten Wii U schon durchspielen?",
          a: "Noch nicht — dies ist R&D-Build v18 (Title ID 0005000021000003). In Cemu laufen 24–30 FPS, auf echter Konsole liegt der offene Ozean bei stabilem Speicher (554–563 MB) derzeit bei ~10 FPS; das Chunk-Streaming wird optimiert.",
        },
        {
          q: "Warum wird ein Adapter-Format erwogen?",
          a: "Ein komplettes WUP-Paket belegt 9,2 GB; daher wird ein reines Adapter-Werkzeug auf Basis einer legalen PC-Kopie von Subnautica geprüft.",
        },
      ],
      developerCredit:
        "Originalspiel: Unknown Worlds Entertainment · R&D-v18-Port: Parhelio / Nikita56792",
    },
  },

  fr: {
    minecraft: {
      note: "Coop locale. Un joueur sur la TV, le second sur le GamePad.",
      players: "2 joueurs · TV + GamePad",
      genre: "Bac à sable · Coop 2P",
      tvRole: "Vue plein écran Joueur 1 (720p→1080p AMD FidelityFX CAS)",
      gamepadRole:
        "Vue indépendante Joueur 2 + interface tactile agrandie + audio AX séparé",
      telemetry: [
        { label: "Version / Title ID", value: "Update v688 · 00050000101D7500" },
        { label: "Formats", value: "Aroma .wuhb (1.41 GB) · WUP .zip (1.44 GB)" },
        { label: "Mode 2P", value: "TV 1080p CAS + GamePad 480p" },
        { label: "Sauvegardes", value: "nn::save · quota 512 MB (limite 480 MB) · jusqu'à 99 mondes" },
      ],
      galleryCaptions: [
        "Vallée avec cascade — monde classique de la Wii U Edition",
        "Mine abandonnée — vue du second joueur",
        "Monde Super Mario Mash-Up Pack sur Wii U",
        "Menu principal classique de Minecraft: Wii U Edition",
        "Biomes marins et récifs coralliens d'Update Aquatic",
      ],
      faq: [
        {
          q: "Quelle est la différence entre .wuhb (Aroma) et WUP Installer (.zip) ?",
          a: "Minecraft.WiiU.wuhb (1,41 Go) se copie dans sd:/wiiu/apps/ et se lance directement depuis le menu Wii U sous Aroma sans installation. Minecraft_WiiU-WUP.zip (1,44 Go, Title ID 00050000101D7500 v688) s'extrait dans sd:/install/Minecraft_WiiU/ et s'installe sur NAND/USB via WUP Installer GX2 pour des chargements rapides et nn::save natif.",
        },
        {
          q: "Comment activer le double écran et l'audio séparé ?",
          a: "« Separate GamePad » (SeparateGamePadCheckbox) est activé par défaut et peut être basculé dans les paramètres du jeu. Le joueur 1 joue sur la TV (Pro Controller / Classic / Wii Remote) et le joueur 2 sur le Wii U GamePad. L'audio est séparé matériellement par l'AX DSP sur Core 2 (HDMI vs prise 3,5 mm du GamePad).",
        },
        {
          q: "S'agit-il d'un mod du binaire d'origine ou d'une compilation depuis les sources ?",
          a: "C'est une compilation complète issue d'une décompilation C++ (3 753 .cpp et 4 016 .hpp/.h, RedHills Clang 19 + WUT) : Minecraft.Client.rpx (8,95 Mo) ne contient aucun code binaire d'origine tout en restant 100 % compatible avec nn::save (quota 512 Mo / limite 480 Mo, jusqu'à 99 mondes).",
        },
      ],
      developerCredit:
        "Jeu original : Mojang / 4J Studios · C++ DualScreenUI & CAS : Parhelio / Nikita56792",
    },
    buckshot: {
      note: "Duel local sur une console. Chaque joueur a son écran et ses objets.",
      players: "1–2 joueurs · TV ↔ GamePad",
      genre: "Horreur · Duel 1v1",
      tvRole: "Caméra Joueur 1 (720p→1080p AMD CAS) + audio dédié TVOnly",
      gamepadRole:
        "Angle indépendant Joueur 2 (854×480) + tactile + audio privé DRCOnly",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formats", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Graphismes", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Langues / Mode", value: "17 langues · Solo + 2P local (hors ligne)" },
      ],
      notice:
        "Le multijoueur en ligne (Join Game) est désactivé — la campagne solo complète contre le Dealer et le 1v1 local (TV + GamePad) sont disponibles. Les sauvegardes .wuhb sont écrites dans SD:/save/openbr/.",
      galleryCaptions: [
        "À la table de jeu face au Dealer",
        "Cartouches calibre 12, fusil et objets sur la table",
        "Table multijoueur du club souterrain",
        "Salle d'eau avec miroir avant la partie",
        "Décharge de responsabilité avant d'entrer",
      ],
      faq: [
        {
          q: "Quel format télécharger — .wuhb ou WUP Installer (.zip) ?",
          a: "Pour un lancement direct sous Aroma, placez BuckshotRoulette.wuhb (303 Mo) dans sd:/wiiu/apps/ (sauvegardes dans SD:/save/openbr/). Pour une icône dans le menu Wii U, extrayez BuckshotRoulette_WiiU-WUP.zip (313 Mo, Title ID 000500001337B001, Region Free) dans sd:/install/BuckshotRoulette_WiiU/ et installez via WUP Installer GX2 ou NUSspli.",
        },
        {
          q: "En quoi Build 127 diffère-t-il de la version PC ?",
          a: "En plus de la campagne solo complète et des 17 langues, il ajoute un mode PvP local 1v1 exclusif sur une seule console (TV = P1, GamePad = P2 avec caméras séparées, inspection privée de la cartouche à la Loupe, vibrations ciblées VPAD/WPAD et audio séparé). Le mode en ligne est désactivé ; SD:/openbr_render.cfg permet de basculer entre 720p+CAS, 1080p et auto.",
        },
        {
          q: "Quelles manettes sont prises en charge ?",
          a: "Wii U GamePad (sticks, boutons, vibration VPAD et écran tactile avec filtrage 2,5 px), Wii U Pro Controller, Classic Controller et Wii Remote (+ Nunchuk, pointeur IR filtré à 1,2 px, haut-parleur Wii Remote 3 kHz ADPCM et vibration WPAD).",
        },
      ],
      developerCredit:
        "Jeu original : Mike Klubnika / CRITICAL REFLEX · Portage natif C++20 Wii U : Parhelio / Nikita56792",
    },
    slime: {
      note: "Le ranch sur la TV, la carte tactile interactive sur le GamePad.",
      players: "1 joueur · TV + carte GamePad",
      genre: "Aventure · Ranch",
      tvRole: "Monde du ranch 720p→576p DRS + OnscreenTV-CAS @ 30 FPS",
      gamepadRole:
        "Carte interactive MapUI native 854×480 (7,5–30 Hz, tactile 1:1 sans pause)",
      telemetry: [
        { label: "Version / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Format", value: "WUP Installer .zip uniquement (918 MB)" },
        { label: "Graphismes", value: "DRS 720p→576p + OnscreenTV-CAS · 30 FPS" },
        { label: "Vérification", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Disponible uniquement au format WUP Installer (pas de .wuhb — Unity RPX + 13 modules .rpl s'installent comme un titre complet). Extrayez dans sd:/install/SlimeRancher_WiiU_NoLog/ et installez via WUP Installer GX2 ou NUSspli (CFW avec sigpatches requis). Ombres, SSAO, Bloom et MSAA sont désactivés pour maintenir 30 FPS.",
      galleryCaptions: [
        "Slimes roses dans un enclos et utilisation du Vacpack",
        "Drones assistants et slimes miel au ranch",
        "Rare slime doré dans les Ruines Anciennes",
        "Largos cristal et roses dans une grotte",
        "Collecte rapide de slimes dans la vallée",
      ],
      faq: [
        {
          q: "Pourquoi uniquement WUP Installer sans fichier .wuhb ?",
          a: "Le portage repose sur le moteur console Unity-master.rpx avec 13 modules dynamiques .rpl et le stockage système /$SAVE ; il est donc distribué uniquement en titre WUP complet (Title ID 0005000021000002, Region Free). Extrayez dans sd:/install/SlimeRancher_WiiU_NoLog/ et installez avec WUP Installer GX2 ou NUSspli (CFW avec sigpatches requis).",
        },
        {
          q: "Comment activer la carte sur le Wii U GamePad ?",
          a: "Ouvrez le menu Options en jeu et activez l'affichage de la carte sur le GamePad. La carte native 854×480 se rafraîchit à la demande (7,5–30 Hz), ne met pas le jeu en pause et isole le tactile du Vacpack et de la caméra.",
        },
        {
          q: "Quels compromis graphiques permettent de viser 30 FPS ?",
          a: "Ombres, SSAO, Bloom, MSAA et HDR sont désactivés ; l'eau est en mode LOW et la résolution dynamique descend jusqu'à 576p avec netteté OnscreenTV-CAS (les menus restent en 720p natif). Safe2ndSaveRAM et le chargement en 4 étapes FastAnimAsyncLoad v45 maintiennent les sauvegardes avancées sous la limite de ~849 Mo de RAM (100 % du ranch, enclos et gordos sont conservés).",
        },
      ],
      developerCredit:
        "Jeu original : Monomi Park · Portage Full-AOT Unity → Wii U GX2 : Parhelio / Nikita56792",
    },
    acnh: {
      note: "Recompilation statique depuis Switch. Wave 9 lance l'île 3D.",
      players: "1 joueur · TV + GamePad Off-TV",
      genre: "Simulation de vie · Île",
      tvRole: "Île 3D v1.0.0 : DRS 5 paliers 75–100 % + AMD CAS + UI 720p",
      gamepadRole:
        "Miroir matériel Off-TV (854×480) + tactile 1280×720 + gyroscope",
      telemetry: [
        { label: "Étape / Title ID", value: "Wave 9 · 0005000021AC0001 (WUP-P-ACNH)" },
        { label: "Chargement / Aéroport", value: "57–60 FPS (chargement) · 14.5–20.7 FPS (aéroport)" },
        { label: "Île 3D (Cemu)", value: "10–14 FPS (pic 24.3) · MEM1 free · fb=0" },
        { label: "Paquet WUP / Statut", value: "3.6 GB (AES/TMD PASS) · en test" },
      ],
      notice:
        "En développement et tests actifs (Wave 9) : optimisation du budget mono-thread AcnhMain sur l'île 3D et préparation de l'essai de calibration du paquet WUP (3,6 Go) sur Wii U réelle. Le GamePad fonctionne actuellement en mode Off-TV matériel avec tactile et gyroscope.",
      galleryCaptions: [
        "Lancement réel d'acnh-wiiu dans Cemu 2.6 — écran-titre 3D Ver. 1.0.0 (TitleId 0005000021AC0001)",
        "Image réelle Wave 9d — place en soirée avec Tom Nook, feu de camp, ombres et dialogue",
        "Place de l'île et habitants (capture officielle ACNH)",
        "Interface NookPhone et commandes tactiles",
        "Rivage de l'île et pêche",
        "Établi de bricolage et fabrication d'objets",
        "Maison du joueur et aménagement extérieur",
      ],
      faq: [
        {
          q: "Est-ce un émulateur Switch sur Wii U ou un portage natif ?",
          a: "C'est une recompilation statique native (AArch64 → C → PowerPC32 Big-Endian) : les 149 716 fonctions d'ACNH v1.0.0 sont compilées en binaires Cafe OS natifs (acnh.rpx + 12 .rpl), 4 299 shaders sont traduits de Maxwell vers Latte R600 GX2 et les 62 fonctions les plus lourdes sont réécrites en C natif + SIMD Espresso Paired Singles.",
        },
        {
          q: "Qu'est-ce qui fonctionne déjà et pourquoi le build n'est-il pas encore public ?",
          a: "L'île 3D, l'aéroport (14,5–20,7 FPS), la place du soir avec Tom Nook, les sauvegardes et l'audio AX DSP 48 kHz fonctionnent déjà, et le WUP de 3,6 Go passe la vérification cryptographique. Wave 9 vise à accélérer AcnhMain sur l'île dense (10–14 FPS actuels sous Cemu) et à calibrer sur console réelle.",
        },
        {
          q: "Y a-t-il un écran NookPhone dédié sur le Wii U GamePad ?",
          a: "À ce stade, le GamePad utilise le miroir matériel Off-TV Play (854×480 via Latte) avec tactile calibré, gyroscope 6 axes et vibrations. Un second écran NookPhone indépendant n'est pas encore implémenté.",
        },
      ],
      developerCredit:
        "Jeu original : Nintendo EPD · Recompilation statique Switch → Wii U : Parhelio / Nikita56792",
    },
    subnautica: {
      note: "Portage expérimental. Rendu océanique et PDA sur GamePad en cours.",
      players: "1 joueur · TV + PDA GamePad",
      genre: "Survie · Océan 4546B",
      tvRole: "Océan 4546B avec Single-RT WBOIT et HUD natif 720p",
      gamepadRole: "Déport prévu du PDA Alterra, des plans et du sonar",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shaders / Mémoire", value: "5 600 GX2 · Alloc 554–563 MB" },
        { label: "Taille / Statut", value: "9.2 GB WUP · optimisation active" },
      ],
      notice:
        "Build R&D interne v18 : pas encore de distribution publique — le streaming des chunks océaniques est en cours d'optimisation pour la Wii U, en parallèle de l'étude d'un format adaptateur.",
      galleryCaptions: [
        "Submersible Seamoth scannant la faune du récif",
        "Cockpit du Seamoth près de l'épave de l'Aurora",
        "Base sous-marine modulaire et sous-marin Cyclops",
        "Rencontre avec le Léviathan Faucheur dans la forêt de champignons",
        "Profondeurs bioluminescentes et Crabe-calmar",
      ],
      faq: [
        {
          q: "Peut-on déjà terminer le jeu sur une vraie Wii U ?",
          a: "Pas encore — il s'agit du build R&D v18 (Title ID 0005000021000003). Sous Cemu le jeu tourne à 24–30 FPS ; sur console réelle, malgré une mémoire stable (554–563 Mo), l'océan ouvert plafonne autour de 10 FPS et le streaming de chunks est en cours d'optimisation.",
        },
        {
          q: "Pourquoi envisager un format adaptateur ?",
          a: "Un paquet WUP complet pèse 9,2 Go ; un outil adaptateur appliqué sur une copie PC légale de Subnautica est donc à l'étude.",
        },
      ],
      developerCredit:
        "Jeu original : Unknown Worlds Entertainment · Portage R&D v18 : Parhelio / Nikita56792",
    },
  },

  es: {
    minecraft: {
      note: "Cooperativo local. Un jugador en la TV y el segundo en el GamePad.",
      players: "2 jugadores · TV + GamePad",
      genre: "Sandbox · Cooperativo 2P",
      tvRole: "Vista a pantalla completa del Jugador 1 (720p→1080p AMD FidelityFX CAS)",
      gamepadRole:
        "Vista independiente del Jugador 2 + UI táctil escalada + audio AX separado",
      telemetry: [
        { label: "Versión / Title ID", value: "Update v688 · 00050000101D7500" },
        { label: "Formatos", value: "Aroma .wuhb (1.41 GB) · WUP .zip (1.44 GB)" },
        { label: "Modo 2P", value: "TV 1080p CAS + GamePad 480p" },
        { label: "Guardado", value: "nn::save · cuota 512 MB (límite 480 MB) · hasta 99 mundos" },
      ],
      galleryCaptions: [
        "Valle con cascada — mundo clásico de Wii U Edition",
        "Mina abandonada — perspectiva del segundo jugador",
        "Mundo del Super Mario Mash-Up Pack en Wii U",
        "Menú inicial clásico de Minecraft: Wii U Edition",
        "Biomas marinos y arrecifes de coral de Update Aquatic",
      ],
      faq: [
        {
          q: "¿En qué se diferencian .wuhb (Aroma) y WUP Installer (.zip)?",
          a: "Minecraft.WiiU.wuhb (1.41 GB) se copia en sd:/wiiu/apps/ y se ejecuta directamente desde el menú de Wii U bajo Aroma sin instalación. Minecraft_WiiU-WUP.zip (1.44 GB, Title ID 00050000101D7500 v688) se extrae en sd:/install/Minecraft_WiiU/ y se instala en NAND/USB mediante WUP Installer GX2 para cargas más rápidas y nn::save nativo.",
        },
        {
          q: "¿Cómo activar el modo de doble pantalla y audio separado?",
          a: "«Separate GamePad» (SeparateGamePadCheckbox) está activado por defecto y se puede cambiar en los ajustes del juego. El jugador 1 juega en la TV (Pro Controller / Classic / Wii Remote) y el jugador 2 en el Wii U GamePad. El sonido se separa por hardware mediante AX DSP en Core 2 (HDMI frente a 3,5 mm del GamePad).",
        },
        {
          q: "¿Es una modificación del original o una compilación desde código fuente?",
          a: "Es una compilación completa desde decompilación en C++ (3 753 .cpp y 4 016 .hpp/.h, RedHills Clang 19 + WUT): Minecraft.Client.rpx (8.95 MB) no contiene código del binario original y mantiene compatibilidad total con nn::save (cuota 512 MB / límite 480 MB, hasta 99 mundos).",
        },
      ],
      developerCredit:
        "Juego original: Mojang / 4J Studios · C++ DualScreenUI & CAS: Parhelio / Nikita56792",
    },
    buckshot: {
      note: "Duelo local en una sola consola. Cada jugador tiene su pantalla y objetos.",
      players: "1–2 jugadores · TV ↔ GamePad",
      genre: "Terror · Duelo 1v1",
      tvRole: "Cámara del Jugador 1 (720p→1080p AMD CAS) + audio exclusivo TVOnly",
      gamepadRole:
        "Ángulo propio del Jugador 2 (854×480) + pantalla táctil + audio privado DRCOnly",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formatos", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Gráficos", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Idiomas / Modo", value: "17 idiomas · 1P + 2P local (sin online)" },
      ],
      notice:
        "El multijugador en línea (Join Game) está desactivado — están disponibles la campaña completa contra el Crupier y el 1v1 local (TV + GamePad). Las partidas de .wuhb se guardan en SD:/save/openbr/.",
      galleryCaptions: [
        "En la mesa frente al Crupier",
        "Cartuchos calibre 12, escopeta y objetos sobre la mesa",
        "Mesa multijugador del club clandestino",
        "Baño con espejo antes de comenzar la partida",
        "Exención de responsabilidad antes de salir a la mesa",
      ],
      faq: [
        {
          q: "¿Qué formato descargar — .wuhb o WUP Installer (.zip)?",
          a: "Para iniciar rápido bajo Aroma, descarga BuckshotRoulette.wuhb (303 MB) y colócalo en sd:/wiiu/apps/ (guardado en SD:/save/openbr/). Para instalar icono en el menú de Wii U, descarga BuckshotRoulette_WiiU-WUP.zip (313 MB, Title ID 000500001337B001, Region Free), extráelo en sd:/install/BuckshotRoulette_WiiU/ e instálalo con WUP Installer GX2 o NUSspli.",
        },
        {
          q: "¿En qué se diferencia Build 127 de la versión de PC?",
          a: "Además de la campaña individual completa y los 17 idiomas, añade un modo local 1v1 exclusivo en una sola consola (TV = P1, GamePad = P2 con cámaras separadas, inspección privada del cartucho con la Lupa, vibración dirigida VPAD/WPAD y audio separado). El online está desactivado; SD:/openbr_render.cfg permite elegir 720p+CAS, 1080p o auto.",
        },
        {
          q: "¿Qué mandos son compatibles?",
          a: "Wii U GamePad (sticks, botones, vibración VPAD y pantalla táctil con filtro de 2,5 px), Wii U Pro Controller, Classic Controller y Wii Remote (+ Nunchuk, puntero IR con filtro de 1,2 px, altavoz Wii Remote 3 kHz ADPCM y vibración WPAD).",
        },
      ],
      developerCredit:
        "Juego original: Mike Klubnika / CRITICAL REFLEX · Port nativo C++20 Wii U: Parhelio / Nikita56792",
    },
    slime: {
      note: "El rancho en la TV y un mapa táctil interactivo en el GamePad.",
      players: "1 jugador · TV + mapa en GamePad",
      genre: "Aventura · Rancho",
      tvRole: "Mundo del rancho 720p→576p DRS + OnscreenTV-CAS @ 30 FPS",
      gamepadRole:
        "Mapa interactivo MapUI nativo 854×480 (7,5–30 Hz, táctil 1:1 sin pausa)",
      telemetry: [
        { label: "Versión / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Formato", value: "Solo WUP Installer .zip (918 MB)" },
        { label: "Gráficos", value: "DRS 720p→576p + OnscreenTV-CAS · 30 FPS" },
        { label: "Verificación", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Disponible solo en formato WUP Installer (sin .wuhb — Unity RPX + 13 módulos .rpl se instalan como título completo). Extrae en sd:/install/SlimeRancher_WiiU_NoLog/ e instala mediante WUP Installer GX2 o NUSspli (requiere CFW con sigpatches). Sombras, SSAO, Bloom y MSAA están desactivados para sostener 30 FPS.",
      galleryCaptions: [
        "Slimes rosas en el corral y uso del vacpack",
        "Drones ayudantes y slimes miel en el rancho",
        "Raro slime dorado en las Ruinas Antiguas",
        "Largos cristal y rosas en una cueva",
        "Recolección rápida de slimes por el valle",
      ],
      faq: [
        {
          q: "¿Por qué solo WUP Installer y no hay archivo .wuhb?",
          a: "El port usa el motor de consola Unity-master.rpx con 13 módulos dinámicos .rpl y almacenamiento del sistema /$SAVE, por lo que solo se empaqueta como título WUP completo (Title ID 0005000021000002, Region Free). Extrae el archivo en sd:/install/SlimeRancher_WiiU_NoLog/ e instálalo con WUP Installer GX2 o NUSspli (requiere CFW con sigpatches).",
        },
        {
          q: "¿Cómo activo el mapa en el Wii U GamePad?",
          a: "Abre el menú de Opciones en el juego y activa la salida del mapa en el GamePad. El mapa nativo 854×480 se renderiza bajo demanda (7,5–30 Hz), no pausa el juego en la TV y aísla los toques del vacpack y la cámara.",
        },
        {
          q: "¿Qué compromisos gráficos se hicieron para mantener 30 FPS?",
          a: "Se desactivan sombras, SSAO, Bloom, MSAA y HDR; el agua corre en modo LOW y la resolución dinámica baja hasta 576p con nitidez OnscreenTV-CAS (los menús se mantienen en 720p nativo). Safe2ndSaveRAM y la carga en 4 fases FastAnimAsyncLoad v45 mantienen las partidas avanzadas dentro del límite de ~849 MB de RAM (se conserva el 100 % del rancho, corrales y gordos).",
        },
      ],
      developerCredit:
        "Juego original: Monomi Park · Port Full-AOT Unity → Wii U GX2: Parhelio / Nikita56792",
    },
    acnh: {
      note: "Recompilación estática desde Switch. Wave 9 arranca la isla 3D.",
      players: "1 jugador · TV + GamePad Off-TV",
      genre: "Simulación de vida · Isla",
      tvRole: "Isla 3D v1.0.0: DRS de 5 niveles 75–100 % + AMD CAS + UI 720p",
      gamepadRole:
        "Espejo por hardware Off-TV (854×480) + táctil 1280×720 + giroscopio",
      telemetry: [
        { label: "Fase / Title ID", value: "Wave 9 · 0005000021AC0001 (WUP-P-ACNH)" },
        { label: "Carga / Aeropuerto", value: "57–60 FPS (carga) · 14.5–20.7 FPS (aeropuerto)" },
        { label: "Isla 3D (Cemu)", value: "10–14 FPS (pico 24.3) · MEM1 free · fb=0" },
        { label: "Paquete WUP / Estado", value: "3.6 GB (AES/TMD PASS) · en pruebas" },
      ],
      notice:
        "En desarrollo y pruebas activas (Wave 9): se optimiza el presupuesto monohilo de AcnhMain en la isla 3D y se prepara la prueba de calibración del paquete WUP (3.6 GB) en una Wii U física. El GamePad funciona actualmente en modo Off-TV por hardware con pantalla táctil y giroscopio.",
      galleryCaptions: [
        "Ejecución real de acnh-wiiu en Cemu 2.6 — pantalla de título 3D Ver. 1.0.0 (TitleId 0005000021AC0001)",
        "Fotograma real de Wave 9d — plaza nocturna con Tom Nook, hoguera, sombras y diálogo",
        "Plaza de la isla y vecinos (captura oficial de ACNH)",
        "Interfaz de NookPhone y control táctil",
        "Costa de la isla y pesca",
        "Banco de bricolaje y fabricación de objetos",
        "Casa del jugador y diseño exterior",
      ],
      faq: [
        {
          q: "¿Es un emulador de Switch en Wii U o un port nativo?",
          a: "Es una recompilación estática nativa (AArch64 → C → PowerPC32 Big-Endian): las 149 716 funciones de ACNH v1.0.0 se compilan a binarios nativos de Cafe OS (acnh.rpx + 12 .rpl), 4 299 shaders se traducen de Maxwell a Latte R600 GX2 y las 62 funciones más pesadas se reescriben en C nativo + SIMD Espresso Paired Singles.",
        },
        {
          q: "¿Qué funciona ya y por qué aún no hay descarga pública?",
          a: "Ya funcionan la isla 3D, el aeropuerto (14.5–20.7 FPS), la plaza nocturna con Tom Nook, el guardado y el audio AX DSP de 48 kHz; el paquete WUP de 3.6 GB pasa la verificación criptográfica. Wave 9 se centra en acelerar AcnhMain en la isla densa (10–14 FPS en Cemu) y calibrar en consola real.",
        },
        {
          q: "¿Hay una pantalla separada de NookPhone en el Wii U GamePad?",
          a: "En esta etapa el GamePad trabaja en espejo Off-TV por hardware (854×480 mediante Latte) con pantalla táctil calibrada, giroscopio de 6 ejes y vibración. Todavía no existe una segunda pantalla independiente para NookPhone.",
        },
      ],
      developerCredit:
        "Juego original: Nintendo EPD · Recompilación estática Switch → Wii U: Parhelio / Nikita56792",
    },
    subnautica: {
      note: "Port experimental. Gráficos oceánicos e interfaz PDA en GamePad en desarrollo.",
      players: "1 jugador · TV + PDA en GamePad",
      genre: "Supervivencia · Océano 4546B",
      tvRole: "Océano 4546B con Single-RT WBOIT y HUD nativo 720p",
      gamepadRole: "Traslado previsto del PDA Alterra, planos y sonar al GamePad",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shaders / Memoria", value: "5 600 GX2 · Alloc 554–563 MB" },
        { label: "Tamaño / Estado", value: "9.2 GB WUP · optimización activa" },
      ],
      notice:
        "Compilación interna R&D v18: la descarga pública aún no está abierta — se optimiza el streaming de chunks oceánicos para el hardware de Wii U y se evalúa un formato de adaptador limpio.",
      galleryCaptions: [
        "Sumergible Seamoth escaneando fauna sobre el arrecife",
        "Cabina del Seamoth junto a los restos de la Aurora",
        "Base submarina modular y submarino Cyclops",
        "Encuentro con el Leviatán Segador en el bosque de hongos",
        "Profundidades bioluminiscentes y Cangrejo-calamar",
      ],
      faq: [
        {
          q: "¿Ya se puede completar el juego en una Wii U real?",
          a: "Todavía no — es una compilación R&D v18 (Title ID 0005000021000003). En Cemu mantiene 24–30 FPS, mientras que en consola real, con memoria estable de 554–563 MB, el océano abierto ronda los 10 FPS y se está optimizando el streaming de chunks.",
        },
        {
          q: "¿Por qué se plantea un formato de adaptador?",
          a: "El paquete WUP completo ocupa 9.2 GB, por lo que se estudia distribuirlo como herramienta adaptadora limpia sobre una copia legal de Subnautica para PC.",
        },
      ],
      developerCredit:
        "Juego original: Unknown Worlds Entertainment · Port R&D v18: Parhelio / Nikita56792",
    },
  },

  ja: {
    minecraft: {
      note: "ローカル協力プレイ。1人はテレビ、もう1人はGamePadでプレイ。",
      players: "2人プレイ · TV + GamePad",
      genre: "サンドボックス · 2P協力",
      tvRole: "プレイヤー1の全画面表示（720p→1080p AMD FidelityFX CAS）",
      gamepadRole:
        "プレイヤー2の独立画面 + 拡大タッチUI + 分離AXオーディオ",
      telemetry: [
        { label: "バージョン / Title ID", value: "Update v688 · 00050000101D7500" },
        { label: "配布形式", value: "Aroma .wuhb (1.41 GB) · WUP .zip (1.44 GB)" },
        { label: "2Pモード", value: "TV 1080p CAS + GamePad 480p" },
        { label: "セーブデータ", value: "nn::save · 512 MB枠（上限480 MB） · 最大99ワールド" },
      ],
      galleryCaptions: [
        "滝のある渓谷 — Wii U Editionの定番ワールド",
        "廃坑 — プレイヤー2側の視点",
        "Wii U版 Super Mario Mash-Up Pack のワールド",
        "Minecraft: Wii U Edition のスタートメニュー",
        "Update Aquatic の水中バイオームとサンゴ礁",
      ],
      faq: [
        {
          q: ".wuhb（Aroma）と WUP Installer（.zip）の違いは何ですか？",
          a: "Minecraft.WiiU.wuhb（1.41 GB）は sd:/wiiu/apps/ に配置するだけで Aroma 環境の Wii U メニューからインストール不要で起動できます。Minecraft_WiiU-WUP.zip（1.44 GB、Title ID 00050000101D7500 v688）は sd:/install/Minecraft_WiiU/ に展開して WUP Installer GX2 で NAND/USB へインストールでき、読み込み速度とネイティブ nn::save に優れます。",
        },
        {
          q: "2画面プレイと音声分離の有効化方法は？",
          a: "「Separate GamePad」（SeparateGamePadCheckbox）はデフォルトで有効になっており、ゲーム内設定から切り替え可能です。プレイヤー1はテレビ（Proコントローラー / クラシック / Wiiリモコン）、プレイヤー2は Wii U GamePad で操作します。音声は Core 2 の AX DSP により自動で分離されます（HDMI と GamePad 3.5 mm）。",
        },
        {
          q: "オリジナルバイナリの改造ですか、ソースからのビルドですか？",
          a: "C++ 逆コンパイル（3,753 個の .cpp と 4,016 個の .hpp/.h、RedHills Clang 19 + WUT）からの完全ビルドです。Minecraft.Client.rpx（8.95 MB）に元のバイナリコードは含まれませんが、nn::save 形式（512 MB枠 / 上限480 MB、最大99ワールド）と完全互換です。",
        },
      ],
      developerCredit:
        "原作：Mojang / 4J Studios · C++ DualScreenUI & CAS：Parhelio / Nikita56792",
    },
    buckshot: {
      note: "1台で遊べるローカル対戦。各プレイヤー専用の画面とアイテム。",
      players: "1〜2人 · TV ↔ GamePad",
      genre: "ホラー · 1v1対戦",
      tvRole: "プレイヤー1カメラ（720p→1080p AMD CAS）+ 専用 TVOnly 音声",
      gamepadRole:
        "プレイヤー2専用視点（854×480）+ タッチ操作 + 個別 DRCOnly 音声",
      telemetry: [
        { label: "ビルド / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "配布形式", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "グラフィックス", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "言語 / モード", value: "17言語 · 1P + ローカル2P（オンライン非対応）" },
      ],
      notice:
        "オンラインマルチプレイ（Join Game）は無効です。ディーラーとのシングルプレイ全編とローカル1v1（TV + GamePad）に対応しています。.wuhb のセーブは SD:/save/openbr/ に保存されます。",
      galleryCaptions: [
        "ディーラーと向かい合うゲームテーブル",
        "12ゲージ弾、ショットガン、テーブル上のアイテム",
        "地下クラブのマルチプレイテーブル",
        "試合開始前の鏡のある洗面室",
        "テーブルに出る前の免責同意書",
      ],
      faq: [
        {
          q: ".wuhb と WUP Installer（.zip）のどちらを選ぶべきですか？",
          a: "Aroma で手軽に起動するなら BuckshotRoulette.wuhb（303 MB）を sd:/wiiu/apps/ に入れてください（セーブ先：SD:/save/openbr/）。Wii U メニューにアイコンを追加する場合は BuckshotRoulette_WiiU-WUP.zip（313 MB、Title ID 000500001337B001、Region Free）を sd:/install/BuckshotRoulette_WiiU/ に展開し、WUP Installer GX2 または NUSspli でインストールします。",
        },
        {
          q: "Build 127 は PC 版とどう違いますか？",
          a: "シングルプレイ全編と全17言語に加え、1台の Wii U で遊ぶローカル 1v1 対戦（TV = P1、GamePad = P2、カメラ分離・虫眼鏡の非公開確認・VPAD/WPAD 個別振動・音声分離）を追加しています。オンライン対戦は無効で、SD:/openbr_render.cfg から 720p+CAS / 1080p / auto を切り替え可能です。",
        },
        {
          q: "どのコントローラーに対応していますか？",
          a: "Wii U GamePad（スティック・ボタン・VPAD 振動・2.5 px デバウンス付きタッチ操作）、Wii U Proコントローラー、クラシックコントローラー、Wiiリモコン（ヌンチャク・1.2 px フィルタ付き IR ポインター・Wiiリモコンスピーカー 3 kHz ADPCM・WPAD 振動）に対応します。",
        },
      ],
      developerCredit:
        "原作：Mike Klubnika / CRITICAL REFLEX · ネイティブ C++20 Wii U 移植：Parhelio / Nikita56792",
    },
    slime: {
      note: "テレビに牧場、GamePadにタッチ対応ワールドマップを表示。",
      players: "1人 · TV + GamePadマップ",
      genre: "アドベンチャー · 牧場",
      tvRole: "牧場ワールド 720p→576p DRS + OnscreenTV-CAS @ 30 FPS",
      gamepadRole:
        "独立ネイティブ 854×480 MapUI（7.5〜30 Hz・ポーズ不要の1:1タッチ操作）",
      telemetry: [
        { label: "バージョン / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "配布形式", value: "WUP Installer .zip 専用 (918 MB)" },
        { label: "グラフィックス", value: "DRS 720p→576p + OnscreenTV-CAS · 30 FPS" },
        { label: "検証", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "WUP Installer 形式のみ対応（.wuhb なし — Unity RPX と 13 個の .rpl を通常タイトルとしてインストールします）。sd:/install/SlimeRancher_WiiU_NoLog/ に展開し、WUP Installer GX2 または NUSspli で導入してください（sigpatches 対応 CFW が必要）。30 FPS 維持のため影・SSAO・Bloom・MSAA は無効です。",
      galleryCaptions: [
        "囲いの中のピンクスライムとバキュームパック",
        "牧場のヘルパードローンとハニースライム",
        "古代遺跡に現れる希少なゴールドスライム",
        "洞窟内のクリスタル＆ピンクラルゴ",
        "渓谷での高速スライム回収",
      ],
      faq: [
        {
          q: "なぜ WUP Installer 専用で .wuhb 版がないのですか？",
          a: "コンソール版 Unity-master.rpx エンジンと 13 個の動的 .rpl モジュール、システム保存領域 /$SAVE を使用するため、正規 WUP タイトルとしてのみ構築しています（Title ID 0005000021000002、Region Free）。sd:/install/SlimeRancher_WiiU_NoLog/ に展開して WUP Installer GX2 または NUSspli でインストールしてください（sigpatches 対応 CFW が必要）。",
        },
        {
          q: "Wii U GamePad にマップを表示するには？",
          a: "ゲーム内のオプションメニューから GamePad マップ出力を有効にしてください。ネイティブ 854×480 マップは必要時のみ描画され（7.5〜30 Hz）、テレビ側のゲームを止めず、タッチ操作もバキュームパックやカメラと干渉しません。",
        },
        {
          q: "30 FPS を維持するためにどの描画要素を省いていますか？",
          a: "影・SSAO・Bloom・MSAA・HDR を無効化し、水は LOW モード、高負荷時は動的解像度で 576p まで下げて OnscreenTV-CAS を適用しています（メニューはネイティブ 720p）。Safe2ndSaveRAM と4段階の FastAnimAsyncLoad v45 により、進行したセーブでも約 849 MB の RAM 制約内に収まります（牧場・囲い・ゴルドは 100% 保持）。",
        },
      ],
      developerCredit:
        "原作：Monomi Park · Full-AOT Unity → Wii U GX2 移植：Parhelio / Nikita56792",
    },
    acnh: {
      note: "Switch版からの静的リコンパイル。Wave 9で3D島が起動。",
      players: "1人 · TV + Off-TV GamePad",
      genre: "ライフシミュレーション · 島",
      tvRole: "3D島 v1.0.0：5段階 DRS 75–100% + AMD CAS + 720p UI",
      gamepadRole:
        "ハードウェア Off-TV ミラー（854×480）+ 1280×720 タッチ + ジャイロ",
      telemetry: [
        { label: "段階 / Title ID", value: "Wave 9 · 0005000021AC0001 (WUP-P-ACNH)" },
        { label: "ロード / 飛行場", value: "57–60 FPS (ロード) · 14.5–20.7 FPS (飛行場)" },
        { label: "3D島 (Cemu)", value: "10–14 FPS (最大 24.3) · MEM1 free · fb=0" },
        { label: "WUP / ステータス", value: "3.6 GB (AES/TMD PASS) · テスト中" },
      ],
      notice:
        "現在 Wave 9 を開発・検証中：3D 島における単一スレッド AcnhMain の処理負荷を最適化しつつ、実機 Wii U での 3.6 GB WUP パッケージ検証を準備しています。GamePad は現在ハードウェア Off-TV Play（タッチ・ジャイロ対応）で動作します。",
      galleryCaptions: [
        "Cemu 2.6 での acnh-wiiu 実動作 — 3D タイトル画面 Ver. 1.0.0 (TitleId 0005000021AC0001)",
        "Wave 9d 実フレーム — たぬきち・焚き火・影・会話が表示される夕方の広場",
        "島の広場と住民たち（ACNH 公式スクリーンショット）",
        "スマホ（NookPhone）画面とタッチ操作",
        "島の海岸と釣り",
        "DIY 作業台とクラフト",
        "プレイヤーの家と周囲のレイアウト",
      ],
      faq: [
        {
          q: "Wii U 上の Switch エミュレーターですか、ネイティブ移植ですか？",
          a: "ネイティブ静的リコンパイル（AArch64 → C → PowerPC32 Big-Endian）です。ACNH v1.0.0 の全 149,716 関数を Cafe OS ネイティブバイナリ（acnh.rpx + 12 .rpl）へ変換し、4,299 本のシェーダーを Maxwell から Latte R600 GX2 へ変換、負荷の高い 62 関数をネイティブ C + Espresso Paired Singles SIMD で実装しています。",
        },
        {
          q: "現在どこまで動作していて、なぜ未公開なのですか？",
          a: "3D の島、飛行場（14.5–20.7 FPS）、たぬきちのいる夕方の広場、セーブ、48 kHz AX DSP 音声まで動作し、3.6 GB の WUP も暗号検証を通過しています。Wave 9 では負荷の高い島での AcnhMain 高速化（現在 Cemu で 10–14 FPS）と実機キャリブレーションを進めています。",
        },
        {
          q: "GamePad に独立したスマホ（NookPhone）画面はありますか？",
          a: "現段階では Latte によるハードウェア縮小ミラーの Off-TV Play（854×480、校正済みタッチ・6軸ジャイロ・振動対応）として動作します。独立した第2画面 UI は未実装です。",
        },
      ],
      developerCredit:
        "原作：Nintendo EPD · Switch → Wii U 静的リコンパイル：Parhelio / Nikita56792",
    },
    subnautica: {
      note: "実験的ポート。海洋描画とGamePad向けPDA UIを開発中。",
      players: "1人 · TV + GamePad PDA",
      genre: "サバイバル · 惑星4546B",
      tvRole: "Single-RT WBOIT 採用の 4546B 海洋描画 + ネイティブ 720p HUD",
      gamepadRole: "Alterra PDA・設計図・ソナーの GamePad 出力を計画中",
      telemetry: [
        { label: "ビルド / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "シェーダー / メモリ", value: "5,600 GX2 · Alloc 554–563 MB" },
        { label: "容量 / ステータス", value: "9.2 GB WUP · 最適化中" },
      ],
      notice:
        "内部 R&D ビルド v18：公開配布はまだ行っていません。Wii U 実機向けの海洋チャンクストリーミング最適化とクリーンなアダプター形式を検討中です。",
      galleryCaptions: [
        "サンゴ礁の上で生物をスキャンするシーモス",
        "オーロラ号残骸付近のシーモス操縦席",
        "海底モジュール基地とサイクロプス潜水艦",
        "キノコの森でのリーパーリヴァイアサン遭遇",
        "生物発光する深海とクラブスクイッド",
      ],
      faq: [
        {
          q: "実機 Wii U でクリアまでプレイできますか？",
          a: "まだできません。現在は R&D ビルド v18（Title ID 0005000021000003）です。Cemu では 24–30 FPS を維持していますが、実機ではメモリ 554–563 MB で安定しつつも外洋が約 10 FPS にとどまるため、チャンクのストリーミングを最適化中です。",
        },
        {
          q: "なぜアダプター形式を検討しているのですか？",
          a: "完全な WUP パッケージは 9.2 GB になるため、正規の PC 版 Subnautica に適用するクリーンなアダプターツール形式での提供を検討しています。",
        },
      ],
      developerCredit:
        "原作：Unknown Worlds Entertainment · R&D v18 移植：Parhelio / Nikita56792",
    },
  },
};

export const APP_TRANSLATIONS: Record<
  NonRuLocale,
  Record<string, AppLocaleData>
> = {
  en: {
    epidaurus: {
      note: "Media player supporting H.266, HDR, and multichannel audio.",
      specs: [
        { label: "VVC / H.266 4K10", value: "302 FPS (VVdeC NEON vs 62 FPS FFmpeg)" },
        { label: "Dolby Atmos TrueHD", value: "16-ch OAMD objects → Apple HRTF / 7.1.4" },
        { label: "AI 3D Upmix", value: "HTDemucs 6 stems (~7× RT) + model-free 3D DSP" },
        { label: "Torrent streaming", value: "Direct AVIOContext over libtorrent 2.1.2" },
      ],
    },
    kraken: {
      note: "Transparent file compression and a visual disk-usage map.",
      specs: [
        { label: "Space savings", value: "2.1× – 4.09× (Office/IDEs/games)" },
        { label: "Read speed (Tier 1/2)", value: "14 – 20 GB/s (on a 5.5 GB/s SSD) + NFS Fast Unpack" },
        { label: "Mounting", value: "NFSv3 loopback + boot-daemon (no kext) / kext build 12" },
        { label: "UI tools", value: "Sunburst disk map + Free Up Space + Fast Compress (APFS)" },
      ],
      screenshotCaptions: [
        "Sunburst volume map and space savings breakdown",
        "Free Up Space — scanning compression candidates across Mac",
        "Compression, deduplication, and BLAKE3 verification stats",
        "macOS menu bar widget",
      ],
    },
  },
  de: {
    epidaurus: {
      note: "Mediaplayer mit Unterstützung für H.266, HDR und Mehrkanalton.",
      specs: [
        { label: "VVC / H.266 4K10", value: "302 FPS (VVdeC NEON vs. 62 FPS FFmpeg)" },
        { label: "Dolby Atmos TrueHD", value: "16-Kanal OAMD-Objekte → Apple HRTF / 7.1.4" },
        { label: "AI 3D Upmix", value: "HTDemucs 6 Stems (~7× RT) + modellfreies 3D-DSP" },
        { label: "Torrent-Streaming", value: "Direkter AVIOContext über libtorrent 2.1.2" },
      ],
    },
    kraken: {
      note: "Transparente Dateikompression und interaktive Speicherplatzkarte.",
      specs: [
        { label: "Platzersparnis", value: "2.1× – 4.09× (Office/IDEs/Spiele)" },
        { label: "Leserate (Tier 1/2)", value: "14 – 20 GB/s (bei 5.5 GB/s SSD) + NFS Fast Unpack" },
        { label: "Einbindung", value: "NFSv3-Loopback + boot-daemon (ohne kext) / kext build 12" },
        { label: "UI-Werkzeuge", value: "Sunburst-Karte + Free Up Space + Fast Compress (APFS)" },
      ],
      screenshotCaptions: [
        "Sunburst-Volumenkarte und Übersicht der Platzersparnis",
        "Free Up Space — Suche nach geeigneten Ordnern auf dem Mac",
        "Statistiken zu Kompression, Deduplizierung und BLAKE3-Prüfung",
        "Widget in der macOS-Menüleiste",
      ],
    },
  },
  fr: {
    epidaurus: {
      note: "Lecteur multimédia prenant en charge H.266, HDR et audio multicanal.",
      specs: [
        { label: "VVC / H.266 4K10", value: "302 FPS (VVdeC NEON vs 62 FPS FFmpeg)" },
        { label: "Dolby Atmos TrueHD", value: "Objets OAMD 16 canaux → Apple HRTF / 7.1.4" },
        { label: "Upmix 3D IA", value: "HTDemucs 6 pistes (~7× RT) + DSP 3D sans modèle" },
        { label: "Streaming torrent", value: "AVIOContext direct via libtorrent 2.1.2" },
      ],
    },
    kraken: {
      note: "Compression transparente des fichiers et carte d'occupation du disque.",
      specs: [
        { label: "Gain d'espace", value: "2.1× – 4.09× (bureautique/IDE/jeux)" },
        { label: "Lecture (Tier 1/2)", value: "14 – 20 GB/s (sur SSD 5.5 GB/s) + NFS Fast Unpack" },
        { label: "Montage", value: "Loopback NFSv3 + boot-daemon (sans kext) / kext build 12" },
        { label: "Outils UI", value: "Carte Sunburst + Free Up Space + Fast Compress (APFS)" },
      ],
      screenshotCaptions: [
        "Carte Sunburst du volume et économies d'espace",
        "Free Up Space — recherche de dossiers candidats sur tout le Mac",
        "Statistiques de compression, déduplication et vérification BLAKE3",
        "Widget dans la barre des menus macOS",
      ],
    },
  },
  es: {
    epidaurus: {
      note: "Reproductor multimedia con soporte para H.266, HDR y audio multicanal.",
      specs: [
        { label: "VVC / H.266 4K10", value: "302 FPS (VVdeC NEON frente a 62 FPS FFmpeg)" },
        { label: "Dolby Atmos TrueHD", value: "Objetos OAMD de 16 canales → Apple HRTF / 7.1.4" },
        { label: "Upmix 3D IA", value: "HTDemucs 6 pistas (~7× RT) + DSP 3D sin modelos" },
        { label: "Streaming torrent", value: "AVIOContext directo mediante libtorrent 2.1.2" },
      ],
    },
    kraken: {
      note: "Compresión transparente de archivos y mapa de espacio ocupado en disco.",
      specs: [
        { label: "Ahorro de espacio", value: "2.1× – 4.09× (Office/IDEs/juegos)" },
        { label: "Lectura (Tier 1/2)", value: "14 – 20 GB/s (en SSD de 5.5 GB/s) + NFS Fast Unpack" },
        { label: "Montaje", value: "NFSv3 loopback + boot-daemon (sin kext) / kext build 12" },
        { label: "Herramientas UI", value: "Mapa Sunburst + Free Up Space + Fast Compress (APFS)" },
      ],
      screenshotCaptions: [
        "Mapa Sunburst del volumen y ahorro de espacio",
        "Free Up Space — búsqueda de candidatos en todo el Mac",
        "Estadísticas de compresión, deduplicación y verificación BLAKE3",
        "Widget en la barra de menús de macOS",
      ],
    },
  },
  ja: {
    epidaurus: {
      note: "H.266・HDR・マルチチャンネル音声対応のメディアプレーヤー。",
      specs: [
        { label: "VVC / H.266 4K10", value: "302 FPS（VVdeC NEON / FFmpeg は 62 FPS）" },
        { label: "Dolby Atmos TrueHD", value: "16ch OAMD オブジェクト → Apple HRTF / 7.1.4" },
        { label: "AI 3D アップミックス", value: "HTDemucs 6 ステム（~7× RT）+ モデルレス 3D DSP" },
        { label: "トレントストリーミング", value: "libtorrent 2.1.2 経由の直接 AVIOContext" },
      ],
    },
    kraken: {
      note: "透過的なファイル圧縮とディスク使用量の可視化マップ。",
      specs: [
        { label: "容量削減", value: "2.1× – 4.09×（Office / IDE / ゲーム）" },
        { label: "読み込み (Tier 1/2)", value: "14 – 20 GB/s（5.5 GB/s SSD）+ NFS Fast Unpack" },
        { label: "マウント方式", value: "NFSv3 + boot-daemon（kext 不要）/ kext build 12" },
        { label: "UI ツール", value: "Sunburst マップ + Free Up Space + Fast Compress (APFS)" },
      ],
      screenshotCaptions: [
        "ボリュームの Sunburst マップと容量削減の内訳",
        "Free Up Space — Mac 全体から圧縮候補をスキャン",
        "圧縮率・重複排除・BLAKE3 検証の統計",
        "macOS メニューバーウィジェット",
      ],
    },
  },
};
