export type NonRuLocale = "en" | "de" | "fr" | "es" | "ja";

export interface PortLocaleData {
  note: string;
  players: string;
  genre: string;
  tvRole: string;
  gamepadRole: string;
  notice?: string;
  issues?: string[];
  plan?: string;
  telemetry: { label: string; value: string }[];
  galleryCaptions: string[];
  faq: { q: string; a: string }[];
  developerCredit: string;
}

export interface AppLocaleData {
  measurementNote?: string;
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
      developerCredit: "Original game: Mojang / 4J Studios",
    },
    buckshot: {
      note: "Local duel on one console. Each player gets a private screen and items.",
      players: "1–2 players · TV ↔ GamePad",
      genre: "Horror · 1v1 Duel",
      tvRole: "Player 1 camera (720p→1080p AMD CAS)",
      gamepadRole:
        "Independent Player 2 camera (854×480) + touchscreen + private DRCOnly audio",
      issues: [
        "In solo play, the Dealer sometimes pauses briefly before picking up certain items at the start of a round.",
        "In a local duel, two items appear together at the start of the item animation.",
      ],
      plan: "Add four-player local play. Two players will take turns on the TV and two will share the GamePad in turn.",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formats", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Graphics", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Languages / Mode", value: "17 languages · SP + local multiplayer (TV + GamePad)" },
      ],
      notice: "Multiplayer runs locally on one Wii U. In a duel, one player uses the TV and the other uses the GamePad. WUHB saves — SD:/save/openbr/.",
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
          a: "Alongside the full single-player campaign and all 17 languages, it adds an exclusive local 1v1 mode on a single console (TV = P1, GamePad = P2 with separate cameras, private Magnifying Glass shell inspection, targeted VPAD/WPAD rumble, and split audio). SD:/openbr_render.cfg lets you switch between 720p+CAS, 1080p, and auto.",
        },
        {
          q: "Which controllers are supported?",
          a: "Wii U GamePad (sticks, buttons, VPAD rumble, and touchscreen with 2.5 px debounce), Wii U Pro Controller, Classic Controller, and Wii Remote (+ Nunchuk, IR pointer with 1.2 px filtering, Wii Remote speaker 3 kHz ADPCM, and WPAD rumble).",
        },
      ],
      developerCredit: "Original game: Mike Klubnika / CRITICAL REFLEX",
    },
    slime: {
      note: "The ranch on the TV, live interactive world map on the GamePad.",
      players: "1 player · TV + GamePad map",
      genre: "Adventure · Ranch",
      tvRole: "Ranch world 720p→576p DRS + OnscreenTV-CAS",
      gamepadRole:
        "Independent native 854×480 MapUI (7.5–30 Hz, 1:1 touch without pausing)",
      issues: [
        "In some areas the frame rate drops to 20–26 FPS.",
        "In a few isolated spots an object’s texture can disappear while its collision remains active.",
      ],
      plan: "Update the port from game version 1.2.2 to 1.3.0.",
      telemetry: [
        { label: "Version / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Format", value: "WUP Installer .zip (918 MB)" },
        { label: "Graphics", value: "DRS 720p→576p + OnscreenTV-CAS" },
        { label: "Verification", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Extract to sd:/install/SlimeRancher_WiiU_NoLog/ and install via WUP Installer GX2 or NUSspli (CFW with sigpatches required).",
      galleryCaptions: [
        "Pink slimes in a corral and vacpack gameplay",
        "Helper drones and honey slimes on the ranch",
        "Rare gold slime in the Ancient Ruins",
        "Crystal and pink largos inside a cavern",
        "High-speed slime gathering across the valley",
      ],
      faq: [
        {
          q: "How do I enable the map on the Wii U GamePad?",
          a: "Open the in-game Options menu and toggle GamePad map output. The native 854×480 map renders on demand (7.5–30 Hz), does not pause TV gameplay, and isolates touch input from the vacpack and camera.",
        },
        {
          q: "What visual trade-offs were made to target 30 FPS?",
          a: "Shadows, SSAO, Bloom, MSAA, and HDR are disabled; water uses LOW mode, and dynamic resolution scales down to 576p under load with OnscreenTV-CAS sharpening (menus remain native 720p). Safe2ndSaveRAM and 4-stage FastAnimAsyncLoad v45 keep late saves within the ~849 MB RAM limit (100% of ranch plots, corrals, and gordos are preserved).",
        },
      ],
      developerCredit: "Original game: Monomi Park",
    },
    acnh: {
      note: "Wave W.10.3-safe WUP release. Runs at 18.7–21.8 FPS on retail Wii U (37 min, 0 crashes).",
      players: "1 player · TV + Off-TV GamePad",
      genre: "Life simulation · Island",
      tvRole: "3D DRS 324–576p · FXAA 3.11 · HUD 720p",
      gamepadRole: "Hardware Off-TV mirror (854×480) + 1280×720 touchscreen",
      plan: "Reach a stable 24–30 FPS on Wii U and bring the latest New Horizons update to the port. The current base is version 1.0.0.",
      telemetry: [
        { label: "Version / Title ID", value: "Wave W.10.3-safe NoLog · 0005000021AC0001" },
        { label: "Format / build", value: "WUP .zip (3.54 GB) · or local build (Launcher 1.4.0 / ACNH Wii U Builder)" },
        { label: "On console", value: "18.7–21.8 FPS (37 min, 0 crashes)" },
        { label: "Cafe OS / GX2", value: "13 modules · 2,278 HLEs · 7,459 shaders" },
      ],
      notice:
        "Extract to sd:/install/ACNH_WiiU_WUP_NoLog/ and install via WUP Installer GX2 or NUSspli (CFW with sigpatches required). You can also build the port locally from your Nintendo Switch v1.0.0 copy (.nsp/.xci/.nsz/.xcz/.nca/.zip/.7z or folder) using Parhelio Launcher 1.4.0 or standalone ACNH Wii U Builder.",
      galleryCaptions: [
        "Celebration outside Resident Services · Official Nintendo screenshot",
        "Checking in at the Nook Inc. counter",
        "Meeting Tom Nook in the plaza",
        "Fishing by the river · Official Nintendo screenshot",
        "Arrival at the airport pier",
        "Talking to an island resident",
      ],
      faq: [
        { q: "How does the port work?", a: "Switch 1.0.0 code is statically recompiled to PowerPC across 13 Cafe OS modules with 3-core Espresso SMP, 2,278 native C HLEs (0-ULP Unicorn-verified), and 7,459 GX2 shaders with 1-pass Luma-FXAA 3.11. Wave W.10.3-safe ran for 37 min with 0 crashes on retail Wii U. The static recompilation toolkit lives in switch-wiiu-recomp." },
        { q: "How can I build it locally from my Switch v1.0.0 copy?", a: "Use Parhelio Launcher 1.4.0 or the standalone ACNH Wii U Builder (or the headless acnh-wiiu-builder CLI). Both inspect Switch v1.0.0 dumps (.nsp, .xci, .nsz, .xcz, .nca, .zip, .7z, or folder) in pure Rust, fetch clean-room builder tools and the ~4.1 MB runtime pack (supporting ~10 s runtime-only updates), and output an encrypted WUP folder via pure-Rust packing (no Java) or an unpacked code/content/meta folder." },
      ],
      developerCredit: "Original game: Nintendo EPD",
    },
    subnautica: {
      note: "Experimental port. Ocean rendering and GamePad PDA UI in progress.",
      players: "1 player · TV + GamePad PDA",
      genre: "Survival · Ocean 4546B",
      tvRole: "Planet 4546B ocean",
      gamepadRole: "Planned Alterra PDA, blueprints, and sonar on GamePad",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shaders / Memory", value: "5,600 GX2 · Alloc 554–563 MB" },
        { label: "Size / Status", value: "9.2 GB WUP · active optimization" },
      ],
      notice:
        "Internal R&D build v18: public downloads are not open yet — ocean chunk streaming is being optimized for Wii U hardware.",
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
      ],
      developerCredit: "Original game: Unknown Worlds Entertainment",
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
      developerCredit: "Originalspiel: Mojang / 4J Studios",
    },
    buckshot: {
      note: "Lokales Duell auf einer Konsole. Jeder Spieler hat eigenen Bildschirm und Items.",
      players: "1–2 Spieler · TV ↔ GamePad",
      genre: "Horror · 1v1-Duell",
      tvRole: "Kamera für Spieler 1 (720p→1080p AMD CAS)",
      gamepadRole:
        "Eigene Perspektive für Spieler 2 (854×480) + Touchscreen + DRCOnly-Audio",
      issues: [
        "Im Einzelspiel zögert der Dealer zu Rundenbeginn manchmal kurz, bevor er bestimmte Gegenstände nimmt.",
        "Im lokalen Duell erscheinen zu Beginn der Gegenstandsanimation zwei Gegenstände gleichzeitig.",
      ],
      plan: "Lokales Spiel zu viert ergänzen. Je zwei Personen sollen sich am Fernseher und am GamePad abwechseln.",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formate", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Grafik", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Sprachen / Modus", value: "17 Sprachen · SP + lokaler Mehrspieler (TV + GamePad)" },
      ],
      notice: "Der Mehrspielermodus läuft lokal auf einer Wii U. Beim Duell spielt eine Person am Fernseher und die andere am GamePad. WUHB-Spielstände — SD:/save/openbr/.",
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
          a: "Zusätzlich zur vollständigen Einzelspieler-Kampagne und allen 17 Sprachen gibt es einen lokalen 1v1-Modus auf einer Konsole (TV = P1, GamePad = P2 mit getrennten Kameras, privater Patronenprüfung per Lupe, gezielter VPAD/WPAD-Vibration und getrenntem Audio). Über SD:/openbr_render.cfg lässt sich 720p+CAS / 1080p / auto wählen.",
        },
        {
          q: "Welche Controller werden unterstützt?",
          a: "Wii U GamePad (Sticks, Tasten, VPAD-Vibration und Touchscreen mit 2,5-px-Entprellung), Wii U Pro Controller, Classic Controller sowie Wii Remote (+ Nunchuk, IR-Zeiger mit 1,2-px-Filterung, Wii-Remote-Lautsprecher 3 kHz ADPCM und WPAD-Vibration).",
        },
      ],
      developerCredit: "Originalspiel: Mike Klubnika / CRITICAL REFLEX",
    },
    slime: {
      note: "Die Ranch auf dem Fernseher, interaktive Weltkarte auf dem GamePad.",
      players: "1 Spieler · TV + GamePad-Karte",
      genre: "Abenteuer · Ranch",
      tvRole: "Ranch-Welt 720p→576p DRS + OnscreenTV-CAS",
      gamepadRole:
        "Unabhängige native 854×480 MapUI (7,5–30 Hz, 1:1-Touch ohne Spielpause)",
      issues: [
        "In einzelnen Bereichen sinkt die Bildrate auf 20–26 FPS.",
        "An vereinzelten Stellen kann die Textur eines Objekts fehlen, während die Kollision weiter funktioniert.",
      ],
      plan: "Den Port von Spielversion 1.2.2 auf 1.3.0 aktualisieren.",
      telemetry: [
        { label: "Version / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Format", value: "WUP Installer .zip (918 MB)" },
        { label: "Grafik", value: "DRS 720p→576p + OnscreenTV-CAS" },
        { label: "Prüfung", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Nach sd:/install/SlimeRancher_WiiU_NoLog/ entpacken und mit WUP Installer GX2 oder NUSspli installieren (CFW mit Sigpatches erforderlich).",
      galleryCaptions: [
        "Pink-Slimes im Gehege und Vacpack im Einsatz",
        "Helferdrohnen und Honig-Slimes auf der Ranch",
        "Seltener Gold-Slime in den Antiken Ruinen",
        "Kristall- und Pink-Largos in einer Höhle",
        "Schnelles Einsammeln von Slimes im Tal",
      ],
      faq: [
        {
          q: "Wie aktiviere ich die Karte auf dem Wii U GamePad?",
          a: "Öffne im Spiel die Optionen und schalte die Kartenausgabe für das GamePad ein. Die native 854×480-Karte rendert bei Bedarf (7,5–30 Hz), pausiert das TV-Bild nicht und trennt Touch-Eingaben vom Vacpack und der Kamera.",
        },
        {
          q: "Welche grafischen Kompromisse wurden für 30 FPS gemacht?",
          a: "Schatten, SSAO, Bloom, MSAA und HDR sind deaktiviert; Wasser läuft im LOW-Modus und DRS skaliert unter Last bis 576p mit OnscreenTV-CAS (Menüs bleiben nativ in 720p). Safe2ndSaveRAM und 4-stufiges FastAnimAsyncLoad v45 halten große Spielstände im ~849-MB-RAM-Limit (Ranch, Gehege und Gordos bleiben zu 100 % erhalten).",
        },
      ],
      developerCredit: "Originalspiel: Monomi Park",
    },
    acnh: {
      note: "WUP-Release Wave W.10.3-safe. Läuft auf echter Wii U mit 18,7–21,8 FPS (37 Min., 0 Abstürze).",
      players: "1 Spieler · TV + Off-TV GamePad",
      genre: "Lebenssimulation · Insel",
      tvRole: "3D DRS 324–576p · FXAA 3.11 · HUD 720p",
      gamepadRole: "Hardware-Off-TV-Spiegel (854×480) + 1280×720-Touchscreen",
      plan: "Stabile 24–30 FPS auf der Wii U erreichen und das neueste New-Horizons-Update übernehmen. Der Port basiert derzeit auf Version 1.0.0.",
      telemetry: [
        { label: "Version / Title ID", value: "Wave W.10.3-safe NoLog · 0005000021AC0001" },
        { label: "Format / Build", value: "WUP .zip (3.54 GB) · oder lokaler Build (Launcher 1.4.0 / ACNH Wii U Builder)" },
        { label: "Auf der Konsole", value: "18,7–21,8 FPS (37 Min., 0 Abstürze)" },
        { label: "Cafe OS / GX2", value: "13 Module · 2.278 HLEs · 7.459 Shader" },
      ],
      notice:
        "Nach sd:/install/ACNH_WiiU_WUP_NoLog/ entpacken und mit WUP Installer GX2 oder NUSspli installieren (CFW mit Sigpatches erforderlich). Der Port lässt sich auch lokal aus deiner Nintendo-Switch-v1.0.0-Kopie (.nsp/.xci/.nsz/.xcz/.nca/.zip/.7z oder Ordner) mit Parhelio Launcher 1.4.0 oder dem eigenständigen ACNH Wii U Builder erstellen.",
      galleryCaptions: [
        "Feier vor dem Servicecenter · Offizieller Nintendo-Screenshot",
        "Anmeldung am Schalter von Nook Inc.",
        "Treffen mit Tom Nook auf dem Festplatz",
        "Angeln am Fluss · Offizieller Nintendo-Screenshot",
        "Ankunft am Flughafensteg",
        "Gespräch mit einer Inselbewohnerin",
      ],
      faq: [
        { q: "Wie ist der Port aufgebaut?", a: "Der Switch-1.0.0-Code wurde statisch für PowerPC in 13 Cafe-OS-Module mit 3-Kern-Espresso-SMP, 2.278 nativen C-HLEs (0-ULP per Unicorn verifiziert) und 7.459 GX2-Shadern mit Luma-FXAA 3.11 rekompiliert. Wave W.10.3-safe lief 37 Min. ohne Absturz auf echter Wii U; das Toolkit liegt im Repository switch-wiiu-recomp." },
        { q: "Wie erstelle ich den Port lokal aus meiner Switch-v1.0.0-Kopie?", a: "Nutze Parhelio Launcher 1.4.0, den eigenständigen ACNH Wii U Builder oder die CLI acnh-wiiu-builder. Switch-v1.0.0-Dumps (.nsp, .xci, .nsz, .xcz, .nca, .zip, .7z oder Ordner) werden direkt in reinem Rust geprüft, das Clean-Room-Kit samt ~4,1-MB-Runtime-Paket (~10-Sekunden-Runtime-Updates) geladen und ein WUP-Ordner ohne Java oder ein entpacktes code/content/meta-Verzeichnis erstellt." },
      ],
      developerCredit: "Originalspiel: Nintendo EPD",
    },
    subnautica: {
      note: "Experimenteller Port. Ozeangrafik und GamePad-PDA-UI in Arbeit.",
      players: "1 Spieler · TV + GamePad-PDA",
      genre: "Survival · Ozean 4546B",
      tvRole: "Ozean 4546B",
      gamepadRole: "Geplante Auslagerung von Alterra-PDA, Bauplänen und Sonar",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shader / Speicher", value: "5.600 GX2 · Alloc 554–563 MB" },
        { label: "Größe / Status", value: "9.2 GB WUP · aktive Optimierung" },
      ],
      notice:
        "Interner R&D-Build v18: Noch kein öffentlicher Download — das Chunk-Streaming des Ozeans wird für Wii U-Hardware optimiert.",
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
      ],
      developerCredit: "Originalspiel: Unknown Worlds Entertainment",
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
      developerCredit: "Jeu original : Mojang / 4J Studios",
    },
    buckshot: {
      note: "Duel local sur une console. Chaque joueur a son écran et ses objets.",
      players: "1–2 joueurs · TV ↔ GamePad",
      genre: "Horreur · Duel 1v1",
      tvRole: "Caméra Joueur 1 (720p→1080p AMD CAS)",
      gamepadRole:
        "Angle indépendant Joueur 2 (854×480) + tactile + audio privé DRCOnly",
      issues: [
        "En solo, le Dealer marque parfois une courte pause avant de prendre certains objets en début de manche.",
        "En duel local, deux objets apparaissent ensemble au début de l’animation de distribution.",
      ],
      plan: "Ajouter le jeu local à quatre. Deux personnes joueront à tour de rôle sur le téléviseur et deux autres sur le GamePad.",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formats", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Graphismes", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Langues / Mode", value: "17 langues · Solo + multijoueur local (TV + GamePad)" },
      ],
      notice: "Le multijoueur se joue sur une seule Wii U. En duel, une personne utilise le téléviseur et l’autre le GamePad. Sauvegardes WUHB — SD:/save/openbr/.",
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
          a: "En plus de la campagne solo complète et des 17 langues, il ajoute un mode PvP local 1v1 exclusif sur une seule console (TV = P1, GamePad = P2 avec caméras séparées, inspection privée de la cartouche à la Loupe, vibrations ciblées VPAD/WPAD et audio séparé). SD:/openbr_render.cfg permet de basculer entre 720p+CAS, 1080p et auto.",
        },
        {
          q: "Quelles manettes sont prises en charge ?",
          a: "Wii U GamePad (sticks, boutons, vibration VPAD et écran tactile avec filtrage 2,5 px), Wii U Pro Controller, Classic Controller et Wii Remote (+ Nunchuk, pointeur IR filtré à 1,2 px, haut-parleur Wii Remote 3 kHz ADPCM et vibration WPAD).",
        },
      ],
      developerCredit: "Jeu original : Mike Klubnika / CRITICAL REFLEX",
    },
    slime: {
      note: "Le ranch sur la TV, la carte tactile interactive sur le GamePad.",
      players: "1 joueur · TV + carte GamePad",
      genre: "Aventure · Ranch",
      tvRole: "Monde du ranch 720p→576p DRS + OnscreenTV-CAS",
      gamepadRole:
        "Carte interactive MapUI native 854×480 (7,5–30 Hz, tactile 1:1 sans pause)",
      issues: [
        "Dans certaines zones, la fréquence descend à 20–26 images/s.",
        "À de rares endroits, la texture d’un objet peut disparaître alors que sa collision reste active.",
      ],
      plan: "Faire passer le port de la version 1.2.2 du jeu à la version 1.3.0.",
      telemetry: [
        { label: "Version / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Format", value: "WUP Installer .zip (918 MB)" },
        { label: "Graphismes", value: "DRS 720p→576p + OnscreenTV-CAS" },
        { label: "Vérification", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Extrayez dans sd:/install/SlimeRancher_WiiU_NoLog/ et installez via WUP Installer GX2 ou NUSspli (CFW avec sigpatches requis).",
      galleryCaptions: [
        "Slimes roses dans un enclos et utilisation du Vacpack",
        "Drones assistants et slimes miel au ranch",
        "Rare slime doré dans les Ruines Anciennes",
        "Largos cristal et roses dans une grotte",
        "Collecte rapide de slimes dans la vallée",
      ],
      faq: [
        {
          q: "Comment activer la carte sur le Wii U GamePad ?",
          a: "Ouvrez le menu Options en jeu et activez l'affichage de la carte sur le GamePad. La carte native 854×480 se rafraîchit à la demande (7,5–30 Hz), ne met pas le jeu en pause et isole le tactile du Vacpack et de la caméra.",
        },
        {
          q: "Quels compromis graphiques permettent de viser 30 FPS ?",
          a: "Ombres, SSAO, Bloom, MSAA et HDR sont désactivés ; l'eau est en mode LOW et la résolution dynamique descend jusqu'à 576p avec netteté OnscreenTV-CAS (les menus restent en 720p natif). Safe2ndSaveRAM et le chargement en 4 étapes FastAnimAsyncLoad v45 maintiennent les sauvegardes avancées sous la limite de ~849 Mo de RAM (100 % du ranch, enclos et gordos sont conservés).",
        },
      ],
      developerCredit: "Jeu original : Monomi Park",
    },
    acnh: {
      note: "Version WUP Wave W.10.3-safe. Tourne à 18,7–21,8 FPS sur Wii U réelle (37 min, 0 crash).",
      players: "1 joueur · TV + GamePad Off-TV",
      genre: "Simulation de vie · Île",
      tvRole: "3D DRS 324–576p · FXAA 3.11 · HUD 720p",
      gamepadRole: "Miroir matériel Off-TV (854×480) + tactile 1280×720",
      plan: "Stabiliser le jeu entre 24 et 30 images/s sur Wii U et intégrer la dernière mise à jour de New Horizons. Le port repose actuellement sur la version 1.0.0.",
      telemetry: [
        { label: "Version / Title ID", value: "Wave W.10.3-safe NoLog · 0005000021AC0001" },
        { label: "Format / compilation", value: "WUP .zip (3.54 GB) · ou compilation locale (Launcher 1.4.0 / ACNH Wii U Builder)" },
        { label: "Sur console", value: "18,7–21,8 FPS (37 min, 0 crash)" },
        { label: "Cafe OS / GX2", value: "13 modules · 2 278 HLE · 7 459 shaders" },
      ],
      notice:
        "Extrayez dans sd:/install/ACNH_WiiU_WUP_NoLog/ et installez via WUP Installer GX2 ou NUSspli (CFW avec sigpatches requis). Le port peut aussi être compilé localement depuis votre copie Nintendo Switch v1.0.0 (.nsp/.xci/.nsz/.xcz/.nca/.zip/.7z ou dossier) via Parhelio Launcher 1.4.0 ou l’outil autonome ACNH Wii U Builder.",
      galleryCaptions: [
        "Fête devant le bureau des résidents · Capture officielle Nintendo",
        "Enregistrement au comptoir de Nook Inc.",
        "Rencontre avec Tom Nook sur la place",
        "Pêche au bord de la rivière · Capture officielle Nintendo",
        "Arrivée au ponton de l’aéroport",
        "Conversation avec une habitante de l’île",
      ],
      faq: [
        { q: "Comment le port est-il conçu ?", a: "Le code Switch 1.0.0 est recompilé statiquement pour PowerPC en 13 modules Cafe OS avec SMP Espresso 3 cœurs, 2 278 HLE C natifs (vérifiés 0-ULP sous Unicorn) et 7 459 shaders GX2 avec Luma-FXAA 3.11. Wave W.10.3-safe a tenu 37 min sans crash sur Wii U réelle ; la boîte à outils est publiée dans switch-wiiu-recomp." },
        { q: "Comment compiler localement depuis ma copie Switch v1.0.0 ?", a: "Utilisez Parhelio Launcher 1.4.0, l’application autonome ACNH Wii U Builder ou la CLI acnh-wiiu-builder. Les dumps Switch v1.0.0 (.nsp, .xci, .nsz, .xcz, .nca, .zip, .7z ou dossier) sont vérifiés en pur Rust, le kit clean-room et le pack runtime (~4,1 Mo, mises à jour en ~10 s) sont téléchargés, puis un paquet WUP chiffré (sans Java) ou un dossier décompressé code/content/meta est généré." },
      ],
      developerCredit: "Jeu original : Nintendo EPD",
    },
    subnautica: {
      note: "Portage expérimental. Rendu océanique et PDA sur GamePad en cours.",
      players: "1 joueur · TV + PDA GamePad",
      genre: "Survie · Océan 4546B",
      tvRole: "Océan 4546B",
      gamepadRole: "Déport prévu du PDA Alterra, des plans et du sonar",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shaders / Mémoire", value: "5 600 GX2 · Alloc 554–563 MB" },
        { label: "Taille / Statut", value: "9.2 GB WUP · optimisation active" },
      ],
      notice:
        "Build R&D interne v18 : pas encore de distribution publique — le streaming des chunks océaniques est en cours d'optimisation pour la Wii U.",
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
      ],
      developerCredit: "Jeu original : Unknown Worlds Entertainment",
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
      developerCredit: "Juego original: Mojang / 4J Studios",
    },
    buckshot: {
      note: "Duelo local en una sola consola. Cada jugador tiene su pantalla y objetos.",
      players: "1–2 jugadores · TV ↔ GamePad",
      genre: "Terror · Duelo 1v1",
      tvRole: "Cámara del Jugador 1 (720p→1080p AMD CAS)",
      gamepadRole:
        "Ángulo propio del Jugador 2 (854×480) + pantalla táctil + audio privado DRCOnly",
      issues: [
        "En solitario, el Crupier a veces tarda un instante en recoger ciertos objetos al principio de la ronda.",
        "En el duelo local aparecen dos objetos a la vez al inicio de la animación de reparto.",
      ],
      plan: "Añadir juego local para cuatro. Dos personas se turnarán en el televisor y otras dos en el GamePad.",
      telemetry: [
        { label: "Build / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "Formatos", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "Gráficos", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "Idiomas / Modo", value: "17 idiomas · 1P + multijugador local (TV + GamePad)" },
      ],
      notice: "El multijugador es local en una sola Wii U. En un duelo, una persona usa el televisor y la otra el GamePad. Partidas WUHB — SD:/save/openbr/.",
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
          a: "Además de la campaña individual completa y los 17 idiomas, añade un modo local 1v1 exclusivo en una sola consola (TV = P1, GamePad = P2 con cámaras separadas, inspección privada del cartucho con la Lupa, vibración dirigida VPAD/WPAD y audio separado). SD:/openbr_render.cfg permite elegir 720p+CAS, 1080p o auto.",
        },
        {
          q: "¿Qué mandos son compatibles?",
          a: "Wii U GamePad (sticks, botones, vibración VPAD y pantalla táctil con filtro de 2,5 px), Wii U Pro Controller, Classic Controller y Wii Remote (+ Nunchuk, puntero IR con filtro de 1,2 px, altavoz Wii Remote 3 kHz ADPCM y vibración WPAD).",
        },
      ],
      developerCredit: "Juego original: Mike Klubnika / CRITICAL REFLEX",
    },
    slime: {
      note: "El rancho en la TV y un mapa táctil interactivo en el GamePad.",
      players: "1 jugador · TV + mapa en GamePad",
      genre: "Aventura · Rancho",
      tvRole: "Mundo del rancho 720p→576p DRS + OnscreenTV-CAS",
      gamepadRole:
        "Mapa interactivo MapUI nativo 854×480 (7,5–30 Hz, táctil 1:1 sin pausa)",
      issues: [
        "En algunas zonas la frecuencia baja a 20–26 FPS.",
        "En puntos aislados puede desaparecer la textura de un objeto aunque se conserve su colisión.",
      ],
      plan: "Actualizar el port de la versión 1.2.2 del juego a la 1.3.0.",
      telemetry: [
        { label: "Versión / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "Formato", value: "WUP Installer .zip (918 MB)" },
        { label: "Gráficos", value: "DRS 720p→576p + OnscreenTV-CAS" },
        { label: "Verificación", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "Extrae en sd:/install/SlimeRancher_WiiU_NoLog/ e instala mediante WUP Installer GX2 o NUSspli (requiere CFW con sigpatches).",
      galleryCaptions: [
        "Slimes rosas en el corral y uso del vacpack",
        "Drones ayudantes y slimes miel en el rancho",
        "Raro slime dorado en las Ruinas Antiguas",
        "Largos cristal y rosas en una cueva",
        "Recolección rápida de slimes por el valle",
      ],
      faq: [
        {
          q: "¿Cómo activo el mapa en el Wii U GamePad?",
          a: "Abre el menú de Opciones en el juego y activa la salida del mapa en el GamePad. El mapa nativo 854×480 se renderiza bajo demanda (7,5–30 Hz), no pausa el juego en la TV y aísla los toques del vacpack y la cámara.",
        },
        {
          q: "¿Qué compromisos gráficos se hicieron para mantener 30 FPS?",
          a: "Se desactivan sombras, SSAO, Bloom, MSAA y HDR; el agua corre en modo LOW y la resolución dinámica baja hasta 576p con nitidez OnscreenTV-CAS (los menús se mantienen en 720p nativo). Safe2ndSaveRAM y la carga en 4 fases FastAnimAsyncLoad v45 mantienen las partidas avanzadas dentro del límite de ~849 MB de RAM (se conserva el 100 % del rancho, corrales y gordos).",
        },
      ],
      developerCredit: "Juego original: Monomi Park",
    },
    acnh: {
      note: "Lanzamiento WUP Wave W.10.3-safe. Funciona a 18,7–21,8 FPS en Wii U real (37 min, 0 cierres).",
      players: "1 jugador · TV + GamePad Off-TV",
      genre: "Simulación de vida · Isla",
      tvRole: "3D DRS 324–576p · FXAA 3.11 · HUD 720p",
      gamepadRole: "Espejo por hardware Off-TV (854×480) + táctil 1280×720",
      plan: "Estabilizar el juego en 24–30 FPS en Wii U e incorporar la última actualización de New Horizons. La base actual es la versión 1.0.0.",
      telemetry: [
        { label: "Versión / Title ID", value: "Wave W.10.3-safe NoLog · 0005000021AC0001" },
        { label: "Formato / compilación", value: "WUP .zip (3.54 GB) · o compilación local (Launcher 1.4.0 / ACNH Wii U Builder)" },
        { label: "En consola", value: "18,7–21,8 FPS (37 min, 0 cierres)" },
        { label: "Cafe OS / GX2", value: "13 módulos · 2 278 HLE · 7 459 shaders" },
      ],
      notice:
        "Extrae en sd:/install/ACNH_WiiU_WUP_NoLog/ e instala mediante WUP Installer GX2 o NUSspli (requiere CFW con sigpatches). También puedes compilar el port localmente desde tu copia de Nintendo Switch v1.0.0 (.nsp/.xci/.nsz/.xcz/.nca/.zip/.7z o carpeta) con Parhelio Launcher 1.4.0 o la app independiente ACNH Wii U Builder.",
      galleryCaptions: [
        "Celebración frente a la oficina de gestión vecinal · Captura oficial de Nintendo",
        "Registro en el mostrador de Nook Inc.",
        "Encuentro con Tom Nook en la plaza",
        "Pesca en el río · Captura oficial de Nintendo",
        "Llegada al muelle del aeródromo",
        "Conversación con una vecina de la isla",
      ],
      faq: [
        { q: "¿Cómo está construido el port?", a: "El código de Switch 1.0.0 se recompiló estáticamente para PowerPC en 13 módulos de Cafe OS con SMP Espresso de 3 núcleos, 2 278 HLE nativos en C (verificados a 0-ULP con Unicorn) y 7 459 shaders GX2 con Luma-FXAA 3.11. Wave W.10.3-safe superó 37 min sin cierres en Wii U real; las herramientas están en switch-wiiu-recomp." },
        { q: "¿Cómo compilarlo localmente desde mi copia de Switch v1.0.0?", a: "Usa Parhelio Launcher 1.4.0, la app independiente ACNH Wii U Builder o la CLI acnh-wiiu-builder. Verifica copias Switch v1.0.0 (.nsp, .xci, .nsz, .xcz, .nca, .zip, .7z o carpeta) en Rust puro, descarga el kit clean-room y el runtime de ~4,1 MB (actualizaciones de runtime en ~10 s) y genera un paquete WUP cifrado (sin Java) o una carpeta descomprimida code/content/meta." },
      ],
      developerCredit: "Juego original: Nintendo EPD",
    },
    subnautica: {
      note: "Port experimental. Gráficos oceánicos e interfaz PDA en GamePad en desarrollo.",
      players: "1 jugador · TV + PDA en GamePad",
      genre: "Supervivencia · Océano 4546B",
      tvRole: "Océano 4546B",
      gamepadRole: "Traslado previsto del PDA Alterra, planos y sonar al GamePad",
      telemetry: [
        { label: "Build / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "Shaders / Memoria", value: "5 600 GX2 · Alloc 554–563 MB" },
        { label: "Tamaño / Estado", value: "9.2 GB WUP · optimización activa" },
      ],
      notice:
        "Compilación interna R&D v18: la descarga pública aún no está abierta — se optimiza el streaming de chunks oceánicos para el hardware de Wii U.",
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
      ],
      developerCredit: "Juego original: Unknown Worlds Entertainment",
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
      developerCredit: "原作：Mojang / 4J Studios",
    },
    buckshot: {
      note: "1台で遊べるローカル対戦。各プレイヤー専用の画面とアイテム。",
      players: "1〜2人 · TV ↔ GamePad",
      genre: "ホラー · 1v1対戦",
      tvRole: "プレイヤー1カメラ（720p→1080p AMD CAS）",
      gamepadRole:
        "プレイヤー2専用視点（854×480）+ タッチ操作 + 個別 DRCOnly 音声",
      issues: [
        "一人プレイでは、ラウンド開始時にディーラーが一部のアイテムを取る前に少し間が空くことがあります。",
        "ローカル対戦では、配布アニメーションの冒頭にアイテムが2個同時に表示されます。",
      ],
      plan: "4人ローカル対戦に対応する予定です。テレビとGamePadをそれぞれ2人が交代で使います。",
      telemetry: [
        { label: "ビルド / Title ID", value: "Build 127 v55 · 000500001337B001" },
        { label: "配布形式", value: "Aroma .wuhb (303 MB) · WUP .zip (313 MB)" },
        { label: "グラフィックス", value: "720p→1080p AMD CAS · 30 FPS · 28 .gsh" },
        { label: "言語 / モード", value: "17言語 · 1P + ローカル対戦（TV + GamePad）" },
      ],
      notice: "対戦はWii U 1台で遊べます。一人はテレビ、もう一人はGamePadを使います。WUHBセーブ先 — SD:/save/openbr/",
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
          a: "シングルプレイ全編と全17言語に加え、1台の Wii U で遊ぶローカル 1v1 対戦（TV = P1、GamePad = P2、カメラ分離・虫眼鏡の非公開確認・VPAD/WPAD 個別振動・音声分離）を追加しています。SD:/openbr_render.cfg から 720p+CAS / 1080p / auto を切り替え可能です。",
        },
        {
          q: "どのコントローラーに対応していますか？",
          a: "Wii U GamePad（スティック・ボタン・VPAD 振動・2.5 px デバウンス付きタッチ操作）、Wii U Proコントローラー、クラシックコントローラー、Wiiリモコン（ヌンチャク・1.2 px フィルタ付き IR ポインター・Wiiリモコンスピーカー 3 kHz ADPCM・WPAD 振動）に対応します。",
        },
      ],
      developerCredit: "原作：Mike Klubnika / CRITICAL REFLEX",
    },
    slime: {
      note: "テレビに牧場、GamePadにタッチ対応ワールドマップを表示。",
      players: "1人 · TV + GamePadマップ",
      genre: "アドベンチャー · 牧場",
      tvRole: "牧場ワールド 720p→576p DRS + OnscreenTV-CAS",
      gamepadRole:
        "独立ネイティブ 854×480 MapUI（7.5〜30 Hz・ポーズ不要の1:1タッチ操作）",
      issues: [
        "一部のエリアでは20～26 FPSに低下します。",
        "ごく一部の場所で、オブジェクトの当たり判定が残ったままテクスチャが消えることがあります。",
      ],
      plan: "ゲームのベースを1.2.2から1.3.0に更新する予定です。",
      telemetry: [
        { label: "バージョン / Title ID", value: "v45 NoLog · 0005000021000002" },
        { label: "配布形式", value: "WUP Installer .zip (918 MB)" },
        { label: "グラフィックス", value: "DRS 720p→576p + OnscreenTV-CAS" },
        { label: "検証", value: "22 .app · AES/TMD/H0–H3/FST PASS" },
      ],
      notice:
        "sd:/install/SlimeRancher_WiiU_NoLog/ に展開し、WUP Installer GX2 または NUSspli で導入してください（sigpatches 対応 CFW が必要）。",
      galleryCaptions: [
        "囲いの中のピンクスライムとバキュームパック",
        "牧場のヘルパードローンとハニースライム",
        "古代遺跡に現れる希少なゴールドスライム",
        "洞窟内のクリスタル＆ピンクラルゴ",
        "渓谷での高速スライム回収",
      ],
      faq: [
        {
          q: "Wii U GamePad にマップを表示するには？",
          a: "ゲーム内のオプションメニューから GamePad マップ出力を有効にしてください。ネイティブ 854×480 マップは必要時のみ描画され（7.5〜30 Hz）、テレビ側のゲームを止めず、タッチ操作もバキュームパックやカメラと干渉しません。",
        },
        {
          q: "30 FPS を維持するためにどの描画要素を省いていますか？",
          a: "影・SSAO・Bloom・MSAA・HDR を無効化し、水は LOW モード、高負荷時は動的解像度で 576p まで下げて OnscreenTV-CAS を適用しています（メニューはネイティブ 720p）。Safe2ndSaveRAM と4段階の FastAnimAsyncLoad v45 により、進行したセーブでも約 849 MB の RAM 制約内に収まります（牧場・囲い・ゴルドは 100% 保持）。",
        },
      ],
      developerCredit: "原作：Monomi Park",
    },
    acnh: {
      note: "Wave W.10.3-safe WUPリリース。Wii U 実機で18.7–21.8 FPS（37分連続・クラッシュ0）。",
      players: "1人 · TV + Off-TV GamePad",
      genre: "ライフシミュレーション · 島",
      tvRole: "3D DRS 324–576p · FXAA 3.11 · HUD 720p",
      gamepadRole: "ハードウェア Off-TV ミラー（854×480）+ 1280×720 タッチ",
      plan: "Wii U 実機で24～30 FPSを安定させ、原作の最新アップデートに対応する予定です。現在のベースはバージョン1.0.0です。",
      telemetry: [
        { label: "バージョン / Title ID", value: "Wave W.10.3-safe NoLog · 0005000021AC0001" },
        { label: "配布形式 / ビルド", value: "WUP .zip (3.54 GB) · またはローカルビルド（Launcher 1.4.0 / ACNH Wii U Builder）" },
        { label: "実機での動作", value: "18.7–21.8 FPS（37分連続・クラッシュ0）" },
        { label: "Cafe OS / GX2", value: "13モジュール · 2,278 HLE · 7,459シェーダー" },
      ],
      notice:
        "sd:/install/ACNH_WiiU_WUP_NoLog/ に展開し、WUP Installer GX2 または NUSspli で導入してください（sigpatches 対応 CFW が必要）。また、Parhelio Launcher 1.4.0 または単体版 ACNH Wii U Builder を使って、お手元の Nintendo Switch v1.0.0 コピー（.nsp/.xci/.nsz/.xcz/.nca/.zip/.7z・フォルダ）からローカルビルドすることもできます。",
      galleryCaptions: [
        "案内所前のお祝い · 任天堂公式スクリーンショット",
        "たぬき開発のカウンターで受付",
        "広場でたぬきちと合流",
        "川辺で魚釣り · 任天堂公式スクリーンショット",
        "飛行場の桟橋に到着",
        "島の住民と会話",
      ],
      faq: [
        { q: "移植の仕組みは？", a: "Switch版1.0.0のコードをPowerPC向けに静的リコンパイルし、13個のCafe OSモジュール、3コアEspresso SMP、2,278個のネイティブC HLE（Unicornで0-ULP検証済み）、Luma-FXAA 3.11付き7,459本のGX2シェーダーで構成しています。Wave W.10.3-safeはWii U実機で37分連続クラッシュ0を確認済みで、リコンパイルツール群は switch-wiiu-recomp に分離公開しています。" },
        { q: "手元の Switch v1.0.0 コピーからローカルビルドするには？", a: "Parhelio Launcher 1.4.0、単体アプリ ACNH Wii U Builder、または CLI の acnh-wiiu-builder を使用します。純粋 Rust 実装で Switch v1.0.0 ダンプ（.nsp / .xci / .nsz / .xcz / .nca / .zip / .7z / フォルダ）を検証し、クリーンルームキットと約 4.1 MB のランタイムパック（約 10 秒のランタイム単体更新に対応）を取得して、Java 不要の純粋 Rust WUP パッカーまたは展開済み code/content/meta フォルダを出力します。" },
      ],
      developerCredit: "原作：Nintendo EPD",
    },
    subnautica: {
      note: "実験的ポート。海洋描画とGamePad向けPDA UIを開発中。",
      players: "1人 · TV + GamePad PDA",
      genre: "サバイバル · 惑星4546B",
      tvRole: "惑星 4546B の海",
      gamepadRole: "Alterra PDA・設計図・ソナーの GamePad 出力を計画中",
      telemetry: [
        { label: "ビルド / Title ID", value: "v18 R&D · 0005000021000003" },
        { label: "Cemu / Wii U", value: "Cemu 24–30 FPS · Wii U ~10 FPS" },
        { label: "シェーダー / メモリ", value: "5,600 GX2 · Alloc 554–563 MB" },
        { label: "容量 / ステータス", value: "9.2 GB WUP · 最適化中" },
      ],
      notice:
        "内部 R&D ビルド v18：公開配布はまだ行っていません。Wii U 実機向けの海洋チャンクストリーミングを最適化中です。",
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
      ],
      developerCredit: "原作：Unknown Worlds Entertainment",
    },
  },
};

export const APP_TRANSLATIONS: Record<
  NonRuLocale,
  Record<string, AppLocaleData>
> = {
  en: {
    epidaurus: {
      note: "Media player supporting H.266, HDR/Dolby Vision (including Profile 5 via Metal), and multichannel audio.",
      measurementNote: "Epidaurus 0.2.0 (26.9 MB portable DMG, 103/103 tests PASS) on a MacBook Pro with M4 Max and 48 GB of memory. vbench measures demuxing through decoded frames; core seek is 1–4 ms.",
      screenshotCaptions: [
        "Playback controls",
        "Playlist and chapters",
        "Audio track selection and sound settings",
      ],
      specs: [
        { label: "4K HEVC Main 10 · HDR10", value: "473.8 FPS · VideoToolbox" },
        { label: "4K AV1 · 10-bit", value: "418.1 FPS · VideoToolbox (dav1d 216.7)" },
        { label: "4K60 VVC · 104 Mbit/s", value: "167 FPS · VVdeC" },
        { label: "HDR / Dolby Vision", value: "Profile 5 (Metal IPTPQc2), 8.x/7 · HDR10/HDR10+/HLG" },
        { label: "Audio & Sync", value: "TrueHD Atmos 16 obj · 0.0 ms drift · 4 ms CoreAudio" },
        { label: "Seek / FFmpeg", value: "1–4 ms core · FFmpeg 9.0.2 LGPL (0 GPL) · 103/103" },
      ],
    },
    kraken: {
      note: "Transparent file compression and disk-usage map for Mac: Open Core (Apache-2.0 / BSD kext 13) and Kraken.app.",
      measurementNote: "Kraken 0.4.0 Open Core (macOS 14+; 303 tests, 79/79 crash/full-disk scenarios, 246/246 KPI checks) on a MacBook Pro with M4 Max, 48 GB of memory, and a 1 TB SSD. Cold reads used one thread and data compressible by about 2.2×; plain APFS reached 5.0–5.75 GB/s.",
      specs: [
        { label: "KrakenFS · kext 13", value: "6.4–6.7 GB/s · 100% BSD (0 APSL / libfuse)" },
        { label: "Kraken Disk · NFS", value: "3.7–4.7 GB/s · SIP stays enabled" },
        { label: "Office / HEVC, ZIP", value: "4.41× (7.09 GB) · HEVC / ZIP 1.00–1.05×" },
        { label: "85-day run · 2.21M files", value: "469.17 → 180.73 GB (2.60×) · 0 lost" },
        { label: "Open Core / stack", value: "Apache-2.0 · BSD kext · proprietary Kraken.app · 0 GPL/LGPL" },
        { label: "Verification / JXL", value: "303 tests · 79/79 crash · 246/246 KPI · libjxl 0.13.0" },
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
      note: "Mediaplayer mit H.266, HDR/Dolby Vision (inkl. Profile 5 per Metal) und Mehrkanalton.",
      measurementNote: "Epidaurus 0.2.0 (26,9 MB portables DMG, 103/103 Tests PASS) auf einem MacBook Pro mit M4 Max und 48 GB RAM. vbench misst vom Demuxing bis zum fertigen Bild; Core-Seek liegt bei 1–4 ms.",
      screenshotCaptions: [
        "Wiedergabesteuerung",
        "Wiedergabeliste und Kapitel",
        "Audiospur und Klangeinstellungen",
      ],
      specs: [
        { label: "4K HEVC Main 10 · HDR10", value: "473,8 FPS · VideoToolbox" },
        { label: "4K AV1 · 10-bit", value: "418,1 FPS · VideoToolbox (dav1d 216,7)" },
        { label: "4K60 VVC · 104 Mbit/s", value: "167 FPS · VVdeC" },
        { label: "HDR / Dolby Vision", value: "Profile 5 (Metal IPTPQc2), 8.x/7 · HDR10/HDR10+/HLG" },
        { label: "Audio & Sync", value: "TrueHD Atmos 16 Obj. · 0,0 ms Drift · 4 ms CoreAudio" },
        { label: "Seek / FFmpeg", value: "1–4 ms Core · FFmpeg 9.0.2 LGPL (0 GPL) · 103/103" },
      ],
    },
    kraken: {
      note: "Transparente Dateikompression und Speicherplatzkarte für Mac: Open Core (Apache-2.0 / BSD kext 13) und Kraken.app.",
      measurementNote: "Kraken 0.4.0 Open Core (macOS 14+; 303 Tests, 79/79 Absturz-/Volllauf-Szenarien, 246/246 KPI-Prüfungen) auf einem MacBook Pro mit M4 Max, 48 GB RAM und 1-TB-SSD. Kaltes Lesen mit einem Thread bei etwa 2,2× komprimierbaren Daten; normales APFS erreichte 5,0–5,75 GB/s.",
      specs: [
        { label: "KrakenFS · kext 13", value: "6,4–6,7 GB/s · 100 % BSD (0 APSL / libfuse)" },
        { label: "Kraken Disk · NFS", value: "3,7–4,7 GB/s · ohne SIP-Deaktivierung" },
        { label: "Office / HEVC, ZIP", value: "4,41× (7,09 GB) · HEVC / ZIP 1,00–1,05×" },
        { label: "85 Tage · 2,21M Dateien", value: "469,17 → 180,73 GB (2,60×) · 0 Verluste" },
        { label: "Open Core / Stack", value: "Apache-2.0 · BSD-kext · proprietäre Kraken.app · 0 GPL/LGPL" },
        { label: "Tests / JXL", value: "303 Tests · 79/79 Crash · 246/246 KPI · libjxl 0.13.0" },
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
      note: "Lecteur multimédia prenant en charge H.266, HDR/Dolby Vision (dont Profile 5 via Metal) et audio multicanal.",
      measurementNote: "Epidaurus 0.2.0 (DMG portable 26,9 Mo, 103/103 tests PASS) sur MacBook Pro M4 Max avec 48 Go de mémoire. vbench mesure du démultiplexage à l’image prête ; le seek moteur prend 1–4 ms.",
      screenshotCaptions: [
        "Commandes de lecture",
        "Liste de lecture et chapitres",
        "Piste audio et réglages du son",
      ],
      specs: [
        { label: "4K HEVC Main 10 · HDR10", value: "473,8 FPS · VideoToolbox" },
        { label: "4K AV1 · 10-bit", value: "418,1 FPS · VideoToolbox (dav1d 216,7)" },
        { label: "4K60 VVC · 104 Mbit/s", value: "167 FPS · VVdeC" },
        { label: "HDR / Dolby Vision", value: "Profile 5 (Metal IPTPQc2), 8.x/7 · HDR10/HDR10+/HLG" },
        { label: "Audio & Synchro", value: "TrueHD Atmos 16 obj. · dérive 0,0 ms · CoreAudio 4 ms" },
        { label: "Seek / FFmpeg", value: "1–4 ms moteur · FFmpeg 9.0.2 LGPL (0 GPL) · 103/103" },
      ],
    },
    kraken: {
      note: "Compression transparente des fichiers et carte de disque sur Mac : Open Core (Apache-2.0 / kext BSD 13) et Kraken.app.",
      measurementNote: "Kraken 0.4.0 Open Core (macOS 14+ ; 303 tests, 79/79 scénarios crash/disque plein, 246/246 vérifications KPI) sur MacBook Pro M4 Max, 48 Go de mémoire et SSD de 1 To. Lecture à froid sur un fil avec des données compressibles à ~2,2× ; APFS seul atteint 5,0–5,75 Go/s.",
      specs: [
        { label: "KrakenFS · kext 13", value: "6,4–6,7 Go/s · 100 % BSD (0 APSL / libfuse)" },
        { label: "Kraken Disk · NFS", value: "3,7–4,7 Go/s · SIP conservé actif" },
        { label: "Office / HEVC, ZIP", value: "4,41× (7,09 Go) · HEVC / ZIP 1,00–1,05×" },
        { label: "85 jours · 2,21M fichiers", value: "469,17 → 180,73 Go (2,60×) · 0 perte" },
        { label: "Open Core / pile", value: "Apache-2.0 · kext BSD · Kraken.app propriétaire · 0 GPL/LGPL" },
        { label: "Tests / JXL", value: "303 tests · 79/79 crash · 246/246 KPI · libjxl 0.13.0" },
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
      note: "Reproductor multimedia con H.266, HDR/Dolby Vision (incluido Profile 5 por Metal) y audio multicanal.",
      measurementNote: "Epidaurus 0.2.0 (DMG portable 26.9 MB, 103/103 pruebas PASS) en un MacBook Pro con M4 Max y 48 GB. vbench mide desde la demultiplexación hasta el fotograma listo; el salto de núcleo es de 1–4 ms.",
      screenshotCaptions: [
        "Controles de reproducción",
        "Lista de reproducción y capítulos",
        "Pista de audio y ajustes de sonido",
      ],
      specs: [
        { label: "4K HEVC Main 10 · HDR10", value: "473.8 FPS · VideoToolbox" },
        { label: "4K AV1 · 10-bit", value: "418.1 FPS · VideoToolbox (dav1d 216.7)" },
        { label: "4K60 VVC · 104 Mbit/s", value: "167 FPS · VVdeC" },
        { label: "HDR / Dolby Vision", value: "Profile 5 (Metal IPTPQc2), 8.x/7 · HDR10/HDR10+/HLG" },
        { label: "Audio y sincronización", value: "TrueHD Atmos 16 obj · deriva 0.0 ms · CoreAudio 4 ms" },
        { label: "Salto / FFmpeg", value: "1–4 ms núcleo · FFmpeg 9.0.2 LGPL (0 GPL) · 103/103" },
      ],
    },
    kraken: {
      note: "Compresión transparente de archivos y mapa de disco en Mac: Open Core (Apache-2.0 / kext BSD 13) y Kraken.app.",
      measurementNote: "Kraken 0.4.0 Open Core (macOS 14+; 303 pruebas, 79/79 escenarios de fallo/disco lleno, 246/246 comprobaciones KPI) en un MacBook Pro con M4 Max, 48 GB y SSD de 1 TB. Lectura en frío con un hilo y datos compresibles ~2.2×; APFS sin compresión alcanzó 5.0–5.75 GB/s.",
      specs: [
        { label: "KrakenFS · kext 13", value: "6.4–6.7 GB/s · 100 % BSD (0 APSL / libfuse)" },
        { label: "Kraken Disk · NFS", value: "3.7–4.7 GB/s · sin desactivar SIP" },
        { label: "Office / HEVC, ZIP", value: "4.41× (7.09 GB) · HEVC / ZIP 1.00–1.05×" },
        { label: "85 días · 2.21M archivos", value: "469.17 → 180.73 GB (2.60×) · 0 pérdidas" },
        { label: "Open Core / pila", value: "Apache-2.0 · kext BSD · Kraken.app propietario · 0 GPL/LGPL" },
        { label: "Pruebas / JXL", value: "303 pruebas · 79/79 crash · 246/246 KPI · libjxl 0.13.0" },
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
      note: "H.266・HDR/Dolby Vision（Metal による Profile 5 対応）・マルチチャンネル音声対応のメディアプレーヤー。",
      measurementNote: "M4 Max・48 GBのMacBook ProでEpidaurus 0.2.0（26.9 MB ポータブルDMG、103/103 テスト PASS）を測定。vbenchはコンテナ分離からフレーム出力までを計測し、コアシークは1–4 msです。",
      screenshotCaptions: [
        "再生コントロール",
        "プレイリストとチャプター",
        "音声トラックとサウンド設定",
      ],
      specs: [
        { label: "4K HEVC Main 10 · HDR10", value: "473.8 FPS · VideoToolbox" },
        { label: "4K AV1 · 10-bit", value: "418.1 FPS · VideoToolbox (dav1d 216.7)" },
        { label: "4K60 VVC · 104 Mbit/s", value: "167 FPS · VVdeC" },
        { label: "HDR / Dolby Vision", value: "Profile 5 (Metal IPTPQc2), 8.x/7 · HDR10/HDR10+/HLG" },
        { label: "音声・同期", value: "TrueHD Atmos 16 obj · ドリフト 0.0 ms · CoreAudio 4 ms" },
        { label: "シーク / FFmpeg", value: "コア 1–4 ms · FFmpeg 9.0.2 LGPL (0 GPL) · 103/103" },
      ],
    },
    kraken: {
      note: "Mac 向け透過ファイル圧縮・ディスク可視化マップ：Open Core（Apache-2.0 / BSD kext 13）と Kraken.app。",
      measurementNote: "M4 Max・48 GB・1 TB SSD の MacBook Pro で Kraken 0.4.0 Open Core（macOS 14+、303 テスト、79/79 障害・満杯シナリオ、246/246 KPI 検証）を測定。約 2.2 倍に圧縮可能なデータをコールドキャッシュ・1 スレッドで読み込み、同条件の通常 APFS は 5.0–5.75 GB/s でした。",
      specs: [
        { label: "KrakenFS · kext 13", value: "6.4–6.7 GB/s · 100% BSD（APSL / libfuse 0）" },
        { label: "Kraken Disk · NFS", value: "3.7–4.7 GB/s · SIP 無効化不要" },
        { label: "Office / HEVC, ZIP", value: "4.41×（7.09 GB）· HEVC / ZIP 1.00–1.05×" },
        { label: "85 日間 · 221 万ファイル", value: "469.17 → 180.73 GB（2.60×）· 損失 0" },
        { label: "Open Core / スタック", value: "Apache-2.0 · BSD kext · 商用 GUI Kraken.app · GPL/LGPL 0" },
        { label: "検証 / JPEG XL", value: "303 テスト · 79/79 crash · 246/246 KPI · libjxl 0.13.0" },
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
