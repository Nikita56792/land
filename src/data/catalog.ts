export type SectionTab = 'games' | 'apps';

export interface ReleasePackage {
  id: string;
  formatLabel: string;
  shortTag: string;
  fileName: string;
  sizeLabel: string;
  installPath?: string;
  installLabel?: string;
  primary?: boolean;
}

export interface DesktopArtifact {
  id: 'macos-arm64' | 'windows-x64' | 'linux-x64-appimage' | 'linux-x64-deb';
  label: string;
  meta: string;
  fileName: string;
}

export const LAUNCHER_VERSION = '1.5.3';
export const LAUNCHER_REPO_URL = 'https://github.com/Nikita56792/parhelio-launcher';
export const BUILDERS_REPO_URL = 'https://github.com/Nikita56792/parhelio-builders';

export function makeDesktopArtifacts(
  prefix: string,
  version = LAUNCHER_VERSION,
): DesktopArtifact[] {
  return [
    {
      id: 'macos-arm64',
      label: 'macOS · Apple Silicon',
      meta: '.dmg',
      fileName: `${prefix}-${version}-macos-arm64.dmg`,
    },
    {
      id: 'windows-x64',
      label: 'Windows · x64',
      meta: '.exe',
      fileName: `${prefix}-${version}-windows-x64.exe`,
    },
    {
      id: 'linux-x64-appimage',
      label: 'Linux · x64',
      meta: '.AppImage',
      fileName: `${prefix}-${version}-linux-x64.AppImage`,
    },
    {
      id: 'linux-x64-deb',
      label: 'Linux · x64 (Debian / Ubuntu)',
      meta: '.deb',
      fileName: `${prefix}-${version}-linux-x64.deb`,
    },
  ];
}

export interface MirrorLinks {
  serverPath: string;
  serverFileName: string;
  cloudFileName?: string;
  sizeLabel: string;
  packages?: ReleasePackage[];
  builderPrefix?: string;
  builderPackages?: DesktopArtifact[];
  builderRepoUrl?: string;
  launcherHref?: string;
  releaseTag?: string;
  githubRepoUrl: string | null;
  extraRepos?: { label: string; url: string }[];
}

export interface TechSolution {
  tag: string;
  title: string;
  detail: string;
}

export interface GamePort {
  id: string;
  slug: string;
  title: string;
  subtitle: string;
  badge: string;
  statusTone: 'ready' | 'playable' | 'wip';
  engineStack: string;
  dualScreenMode: string;
  tvRole: string;
  gamepadRole: string;
  fpsTarget: string;
  installPath: string;
  secondaryInstallPath?: string;
  secondaryInstallLabel?: string;
  videoUrl: string;
  youtubeUrl?: string;
  accentHex: string;
  summary: string;
  highlights: string[];
  techSolutions: TechSolution[];
  telemetry: { label: string; value: string }[];
  notice?: string;
  issues?: string[];
  plan?: string;
  mirrors: MirrorLinks;
}

export interface PlatformPackage {
  arch: 'x64' | 'arm';
  label: string;
  sizeLabel: string;
  url: string | null;
  fileName?: string;
}

export interface PlatformDownloads {
  macosArm64?: PlatformPackage;
  macosX64?: PlatformPackage;
  windowsX64?: PlatformPackage;
  windowsArm64?: PlatformPackage;
  linuxX64?: PlatformPackage;
  linuxArm64?: PlatformPackage;
}

export interface MacApp {
  id: string;
  name: string;
  previousName?: string;
  version: string;
  releaseDate?: string;
  tagline: string;
  platform: string;
  license: string;
  iconUrl: string;
  accentHex: string;
  description: string;
  architectureNote: string;
  measurementNote?: string;
  specs: { label: string; value: string }[];
  highlights: string[];
  screenshots?: { src: string; caption: string }[];
  mirrors: MirrorLinks;
  platforms?: PlatformDownloads;
}

export const STUDIO_INFO = {
  brand: 'Parhelio',
  domain: 'parhelio.ru',
  handle: 'Nikita56792',
  githubProfileUrl: 'https://github.com/Nikita56792',
  landingRepoUrl: 'https://github.com/Nikita56792/land',
  contactEmail: 'help@parhelio.ru',
  locationNote: 'Parhelio · Независимые порты для Wii U и софт для Mac',
};

export const WIIU_PORTS: GamePort[] = [
  {
    id: 'minecraft-dualscreen',
    slug: 'minecraft',
    title: 'Minecraft: Wii U Edition',
    subtitle: 'DualScreen Co-op · RedHills C++ · 1080p AMD CAS',
    badge: 'Релиз v688 · Сборщик 1.5.3',
    statusTone: 'ready',
    engineStack: 'C++ Decomp (RedHills Clang 19) · WUT · GX2 + AMD CAS',
    dualScreenMode: 'Игрок 1 (TV 1080p CAS) + Игрок 2 (GamePad DRC 854×480)',
    tvRole: 'Полноэкранный вид Игрока 1 (720p→1080p AMD FidelityFX CAS)',
    gamepadRole: 'Независимый вид Игрока 2 + масштабированный тач-UI + отдельный звук AX',
    fpsTarget: '60 FPS (vsync) · 20 TPS · .wuhb + WUP',
    installPath: '',
    videoUrl: '',
    accentHex: '#34D399',
    summary:
      'Полная C++-реконструкция Minecraft: Wii U Edition (Update v688, 3 753 .cpp без исходного бинарника) с настоящим двухэкранным кооперативом без split-screen, апскейлом 720p→1080p AMD FidelityFX CAS, сенсорным DualScreenUI и аппаратно разделённым звуком.',
    highlights: [
      'Два независимых полных экрана (SeparateGamePad включён по умолчанию): TV 16:9 для P1 и GamePad 854×480 для P2 с собственными камерами и HUD',
      'Кастомный fused-шейдер AMD FidelityFX CAS (sharpness 0.38) + Gamma для вывода 1080p на TV и прямой сэмплинг 720p на DRC',
      'Аппаратно разделённый звук Miles/BinkA на Core 2 (AXInit, 128 голосов): два 3D-слушателя и два музыкальных потока (HDMI vs GamePad 3.5 мм)',
      'Локальная сборка из вашей легальной копии игры (BYOA) через автономный сборщик или Parhelio Launcher 1.5.3 в форматы Aroma .wuhb и WUP Installer (Title ID 00050000101D7500 v688)',
    ],
    techSolutions: [
      {
        tag: 'REDHILLS C++ DECOMP',
        title: '8.95 МБ чистый RPX без оригинального кода',
        detail:
          '3 753 .cpp и 4 016 .hpp/.h скомпилированы RedHills (Clang 19 с Green Hills C++ ABI) + LLVM 22 + WUT. 3-ядерный аффинити Espresso (CPU 0/1/2) и кастомная арена dlmalloc в MEM2.',
      },
      {
        tag: 'GX2 + AMD CAS 1080P',
        title: 'Dual Framebuffer в 22 МБ MEM1 + FidelityFX CAS',
        detail:
          'Алиасинг последовательных рендер-пасов в 22 МБ MEM1 при раздельном DRC-буфере (D24_S8 + HiZ). Fused pixel-шейдер GammaCASShader апскейлит 720p→1080p на TV без лишнего прохода.',
      },
      {
        tag: 'DUALSCREEN UI & TOUCH',
        title: 'Масштабирование меню P2 и тач-ремаппинг',
        detail:
          'GetGamePadSceneTransform увеличивает сундуки/зельеварение в 1.14× и инвентарь/верстак/печь в 1.35× на экране GamePad с точным пересчётом координат касаний VPAD.',
      },
      {
        tag: 'AX DSP · CORE 2',
        title: 'Два 3D-слушателя и раздельный вывод аудио',
        detail:
          'Реконструированный Miles + BinkA прибит к Core 2 (32 кГц, 128 голосов): флаги outputToDRC/separateOutputs и два потока музыки разводят звук P1 на ТВ и P2 в GamePad.',
      },
    ],
    telemetry: [
      { label: 'Версия / Title ID', value: 'Update v688 · 00050000101D7500' },
      { label: 'Выходные форматы', value: 'Aroma .wuhb · WUP Installer (сборка из вашей копии)' },
      { label: 'Режим 2P', value: 'TV 1080p CAS + GamePad 480p' },
      { label: 'Сохранения', value: 'nn::save · квота 512 МБ (лимит 480 МБ) · до 99 миров' },
    ],
    mirrors: {
      serverPath: '',
      serverFileName: '',
      sizeLabel: 'Локальная сборка (BYOA)',
      releaseTag: 'v688',
      packages: [],
      builderPrefix: 'Minecraft-WiiU-Builder',
      builderPackages: makeDesktopArtifacts('Minecraft-WiiU-Builder'),
      builderRepoUrl: BUILDERS_REPO_URL,
      launcherHref: '#launcher',
      githubRepoUrl: 'https://github.com/Nikita56792/minecraft-wiiu-dualscreen',
    },
  },
  {
    id: 'buckshot-roulette',
    slug: 'buckshot',
    title: 'Buckshot Roulette',
    subtitle: 'Build 127 (v55) · Нативный C++20/GX2 + локальный 1v1',
    badge: 'Релиз Build 127 · Сборщик 1.5.3',
    statusTone: 'ready',
    engineStack: 'GDScript → C++20 Coroutines · WUT GX2 · AX DSP',
    dualScreenMode: 'Локальный 1v1: Игрок 1 (TV 1080p CAS) ↔ Игрок 2 (GamePad DRC)',
    tvRole: 'Камера Игрока 1 (720p→1080p AMD CAS)',
    gamepadRole: 'Свой ракурс Игрока 2 (854×480) + тачскрин + личный звук DRCOnly',
    fpsTarget: '30 FPS lock · 28 нативных GX2-шейдеров',
    installPath: '',
    videoUrl: './media/games/buckshot-roulette.mp4',
    youtubeUrl: 'https://www.youtube.com/watch?v=1WbnEluv--U',
    accentHex: '#F87171',
    summary:
      'Собственный нативный C++20 / PowerPC / WUT рантайм (без движка Godot на консоли): трансляция GDScript в C++20-корутины, 28 нативных GX2-шейдеров с AMD CAS 720p→1080p, аппаратный звук AX DSP с IMA-ADPCM, вибрация VPAD/WPAD, динамик Wii Remote и локальный 1v1 на двух экранах.',
    highlights: [
      'Собственный транслятор GDScript → C++20 с корутинами (co_task.h) и бинарными сценами .blayout / OBPK (game.rpx 3.96 MiB)',
      'Асимметричная дуэль 1v1 на одной консоли: раздельные камеры, приватный просмотр патрона Лупой (Magnifying Glass), адресная вибрация VPAD/WPAD и разведённый звук TVOnly/DRCOnly',
      'Нативное аудио AX DSP + 4-bit IMA-ADPCM сжало сборку с ~1.28 ГБ до 303–313 МБ со стримингом длинных треков на Core 2',
      'GamePad (антидребезг тачскрина 2.5 px), Pro Controller, Classic Controller, Wii Remote + IR-указатель (1.2 px), динамик Wii Remote (3 кГц ADPCM), вибрация VPAD/WPAD, nn::swkbd и все 17 языков',
    ],
    techSolutions: [
      {
        tag: 'GD → C++20 RUNTIME',
        title: 'Без Godot на консоли: корутины и OBPK-пакеты',
        detail:
          'Скрипты SP и MP транслированы в C++20 (co_task.h для await, timer_queue, сигналы). Сцены, анимации и скелеты собраны в .blayout и пакеты OBPK; единый game.rpx весит 3.96 MiB.',
      },
      {
        tag: '28 GX2 SHADERS + CAS',
        title: 'CafeGLSL 1.0.0-rc1 · 720p→1080p AMD CAS',
        detail:
          '26 специализированных GFD-шейдеров освещения, постобработки vignette/posterize, процедурного неба финала и VHS-эффектов лобби. Tiled BC-текстуры грузятся строго вне render pass на Core 2.',
      },
      {
        tag: 'AX DSP + IMA-ADPCM',
        title: 'Сжатие аудио в 4× и раздельная маршрутизация',
        detail:
          'Нативный AXAudioEngine без SDL-микшера: 4-bit IMA-ADPCM (O(1) seek) уменьшил образ с 1.28 ГБ до ~303 МБ; маршрутизация TVOnly / DRCOnly / Both и стриминг >512 КБ на Core 2.',
      },
      {
        tag: 'PROCUI & INPUT',
        title: 'Все контроллеры Wii U, динамик Wii Remote, вибрация и nn::swkbd',
        detail:
          'GamePad, Pro Controller, Classic и Wii Remote с IR-указателем (1.2 px), динамиком Wii Remote (3 кГц ADPCM) и адресной вибрацией VPAD/WPAD в 1v1; системная клавиатура nn::swkbd, 17 языков и проверенный выход ProcUI в Wii U Menu.',
      },
    ],
    issues: [
      "В одиночной игре Дилер в начале раунда иногда ненадолго замирает перед тем, как взять предмет.",
      "В локальной дуэли в начале анимации выдачи видны сразу два предмета.",
    ],
    plan: "Добавить локальную игру вчетвером. Два игрока будут по очереди пользоваться телевизором, ещё два — GamePad.",
    telemetry: [
      { label: 'Сборка / Title ID', value: 'Build 127 v55 · 000500001337B001' },
      { label: 'Выходные форматы', value: 'Aroma .wuhb · WUP Installer (сборка из вашей копии)' },
      { label: 'Графика', value: '720p→1080p AMD CAS · 30 FPS · 28 .gsh' },
      { label: 'Языки / Режим', value: '17 языков · SP + локальный мультиплеер (TV + GamePad)' },
    ],
    notice: "Мультиплеер адаптирован для одной Wii U. В дуэли один игрок видит свой стол на телевизоре, второй — на GamePad.",
    mirrors: {
      serverPath: '',
      serverFileName: '',
      sizeLabel: 'Локальная сборка (BYOA)',
      releaseTag: 'Build 127',
      packages: [],
      builderPrefix: 'Buckshot-Roulette-WiiU-Builder',
      builderPackages: makeDesktopArtifacts('Buckshot-Roulette-WiiU-Builder'),
      builderRepoUrl: BUILDERS_REPO_URL,
      launcherHref: '#launcher',
      githubRepoUrl: 'https://github.com/Nikita56792/buckshot-roulette-wiiu',
      extraRepos: [
        {
          label: 'cafe-gd-runtime (C++20/GX2)',
          url: 'https://github.com/Nikita56792/cafe-gd-runtime',
        },
        {
          label: 'gd2cpp-wiiu (GDScript → C++20)',
          url: 'https://github.com/Nikita56792/gd2cpp-wiiu',
        },
      ],
    },
  },
  {
    id: 'slime-rancher',
    slug: 'slime',
    title: 'Slime Rancher',
    subtitle: 'v46 · Full-AOT Unity 5.6.5p4 · WUP Installer',
    badge: 'Релиз v46 · Сборщик 1.5.3',
    statusTone: 'playable',
    engineStack: 'Unity 5.6.5p4 RPX · 100% Full-AOT · Core 2 SIMD RPL',
    dualScreenMode: 'TV Далёкое Запределье (DRS + OnscreenTV-CAS) + GamePad живая карта 854×480',
    tvRole: 'Мир ранчо 720p→576p DRS + OnscreenTV-CAS',
    gamepadRole: 'Независимая интерактивная карта MapUI 854×480 (7.5–30 Гц, тач 1:1 без паузы)',
    fpsTarget: 'Цель 30 FPS, в отдельных местах 20–26 FPS',
    installPath: '',
    videoUrl: './media/games/slime-rancher.mp4',
    youtubeUrl: 'https://www.youtube.com/watch?v=jZNtVjceTlU',
    accentHex: '#FB7185',
    summary:
      'Порт PC Slime Rancher v1.2.2 на консольный Unity 5.6.5p4 (Unity-master.rpx) со 100% Full-AOT компиляцией (50 736 методов), собственным SIMD-плагином slime_wiiu.rpl на Core 2, 4 184 нативными GX2-шейдерами, WPVS-окклюзией, OnscreenTV-CAS и живой сенсорной картой 854×480 на GamePad.',
    highlights: [
      '100% Full-AOT компиляция (50 736 / 50 736 методов) в 12 .rpl + нативный C/PPC плагин slime_wiiu.rpl с Paired Singles SIMD куллингом на Core 2',
      'Офлайн-батчинг мира (26 280 → 2 988 батчей, -23 292 draw calls, -106 570 мёртвых объектов), Float16 VBO + Tom Forsyth и Dual-Volume WPVS (отсечение 31.5% батчей)',
      '4 184 шейдера GX2 (3 169 PS + 1 015 VS), вырезаны GrabPass-сливы MEM1, восстановлен Early-Z/Hi-Z + OnscreenTV-CAS (720p→648p→576p) и 4-этапная загрузка FastAnimAsyncLoad',
      '100% аудио (583/583) в аппаратном GCADPCM (AX DSP 120 МГц, ~0% CPU), Safe2ndSaveRAM и живая карта 854×480 на GamePad (7.5–30 Гц)',
    ],
    techSolutions: [
      {
        tag: 'FULL-AOT + SIMD RPL',
        title: '50 736 методов AOT + Core 2 Paired Singles',
        detail:
          'IL-перезапись API Unity 2017.1→5.6.5p4 и компиляция всех 50 736 методов в .rpl. Плагин slime_wiiu.rpl выполняет пространственный куллинг 512 акторов инструкциями psq_l/ps_madd/frsqrte.',
      },
      {
        tag: 'GX2 + WPVS + CAS',
        title: '4 184 шейдера GX2, -23 292 draw calls и WPVS (31.5%)',
        detail:
          '3 169 PS + 1 015 VS под GX2, убраны GrabPass и while(true) fBM-циклы, восстановлен Early-Z (KILL_ENABLE=0), офлайн-батчинг 26 280 → 2 988 (-106 570 мёртвых объектов), WPVS (31.5%), Float16 VBO и OnscreenTV-CAS (пол 576p; меню в нативных 720p).',
      },
      {
        tag: 'AX DSP GCADPCM',
        title: '583/583 звуков аппаратно + патч на GamePad',
        detail:
          'Все клипы перекодированы в GCADPCM (FMOD_HARDWARE, 0% CPU); патч 1 инструкции в Unity-master.rpx включает одновременный вывод аппаратных голосов на TV и GamePad.',
      },
      {
        tag: 'GAMEPAD MAPUI & RAM',
        title: 'Нативная карта 854×480 + FastAnimAsyncLoad (v46)',
        detail:
          'Нативная карта 854×480 на GamePad (7.5–30 Гц по требованию, тач изолирован от вакпака). Zero-GC, 4-этапная загрузка FastAnimAsyncLoad, Safe2ndSaveRAM, исправление NaN-зависания на старте и логотипа загрузки (v46), Proxy-Vista farClip и безопасные сохранения /$SAVE.',
      },
    ],
    issues: [
      "На отдельных участках частота кадров снижается до 20–26 FPS.",
      "В единичных местах текстура объекта может исчезнуть, хотя столкновения с ним продолжают работать.",
    ],
    plan: "Обновить порт с версии игры 1.2.2 до 1.3.0.",
    telemetry: [
      { label: 'Версия / Title ID', value: 'v46 · 0005000021000002' },
      { label: 'Выходной формат', value: 'WUP Installer (сборка из вашей ПК-копии v1.2.2)' },
      { label: 'Графика', value: 'DRS 720p→576p + OnscreenTV-CAS' },
      { label: 'Верификация', value: '22 .app · AES/TMD/H0–H3/FST PASS' },
    ],
    mirrors: {
      serverPath: '',
      serverFileName: '',
      sizeLabel: 'Локальная сборка (BYOA)',
      releaseTag: 'v46',
      packages: [],
      builderPrefix: 'Slime-Rancher-WiiU-Builder',
      builderPackages: makeDesktopArtifacts('Slime-Rancher-WiiU-Builder'),
      builderRepoUrl: BUILDERS_REPO_URL,
      launcherHref: '#launcher',
      githubRepoUrl: 'https://github.com/Nikita56792/slime-rancher-wiiu-port',
    },
  },
  {
    id: 'animal-crossing-nh',
    slug: 'acnh',
    title: 'Animal Crossing: New Horizons',
    subtitle: 'Static Recomp (Switch AArch64 → Wii U PPC32) · Wave W.10.5-safe',
    badge: 'Релиз Wave W.10.5-safe · Сборщик 1.5.3',
    statusTone: 'ready',
    engineStack: 'AArch64 → C → PowerPC32 Recomp · 3-Core SMP · NVN → GX2',
    dualScreenMode: 'TV 576p · GamePad Off-TV Play',
    tvRole: '576p',
    gamepadRole: 'Аппаратное зеркало Off-TV (854×480) + тачскрин 1280×720',
    fpsTarget: "Около 19–22 FPS на Wii U (до 21.8 FPS в помещениях). Цель — 24–30 FPS.",
    installPath: '',
    videoUrl: '',
    youtubeUrl: 'https://www.youtube.com/watch?v=qVywyFRl4sI',
    accentHex: '#1BB59B',
    summary: "Код версии 1.0.0 для Switch перекомпилирован под PowerPC (13 модулей Cafe OS, 3-ядерный Espresso SMP, 2 278 нативных C HLE с проверкой 0-ULP). GPU Latte использует 7 459 шейдеров GX2 (576p) и 3 пакета WRFX v2.",
    highlights: [
      "13 модулей Cafe OS (149 716 функций), 2 278 нативных C HLE и 7 459 шейдеров GX2 (576p)",
      "66 793 файла RomFS в трёх пакетах WRFX v2 (3.35 ГБ), 14 языков, amiibo/NFC и быстрые асинхронные сохранения (0.33–0.43 с)",
    ],
    techSolutions: [
      { tag: 'GX2', title: '7 459 шейдеров GX2 (576p) и 3-ядерный SMP', detail: 'Direct HW Scanout в 576p, 29.7 МиБ Foreground Bucket и асинхронный рендер/звук на Core 0 и Core 2.' },
    ],
    plan: "Добиться стабильных 24–30 FPS на Wii U и перенести изменения из последнего обновления New Horizons. Сейчас порт основан на версии 1.0.0.",
    telemetry: [
      { label: "Версия / Title ID", value: "Wave W.10.5-safe · 0005000021AC0001" },
      { label: "Выходной формат", value: "WUP Installer (сборка из вашей копии Switch v1.0.0)" },
      { label: "На консоли", value: "18.7–21.8 FPS" },
      { label: "Cafe OS / GX2", value: "13 модулей · 2 278 HLE · 7 459 шейдеров" },
    ],
    mirrors: {
      serverPath: '',
      serverFileName: '',
      sizeLabel: 'Локальная сборка (BYOA)',
      releaseTag: 'W.10.5-safe',
      packages: [],
      builderPrefix: 'ACNH-WiiU-Builder',
      builderPackages: makeDesktopArtifacts('ACNH-WiiU-Builder'),
      builderRepoUrl: BUILDERS_REPO_URL,
      launcherHref: '#launcher',
      githubRepoUrl: 'https://github.com/Nikita56792/acnh-wiiu-recomp',
      extraRepos: [
        {
          label: 'switch-wiiu-recomp (Switch → Wii U Toolkit)',
          url: 'https://github.com/Nikita56792/switch-wiiu-recomp',
        },
      ],
    },
  },
  {
    id: 'subnautica',
    slug: 'subnautica',
    title: 'Subnautica',
    subtitle: 'R&D v18 · Full-AOT Unity 5.6 + AMD CAS',
    badge: 'В разработке · R&D v18',
    statusTone: 'wip',
    engineStack: 'Unity 5.6.5p4 RPX · Full-AOT (45 582) · GX2 + CAS',
    dualScreenMode: 'TV Подводный мир (432p→720p CAS) + GamePad Alterra PDA',
    tvRole: 'Океан 4546B',
    gamepadRole: 'Планируемый вынос КПК Alterra (PDA), чертежей и сонара',
    fpsTarget: 'Cemu 24–30 FPS · Wii U консоль ~10 FPS',
    installPath: '',
    videoUrl: './media/games/subnautica.mp4',
    accentHex: '#38BDF8',
    summary:
      'Экспериментальный порт Subnautica (сборка v18, Title ID 0005000021000003): 100% Full-AOT (45 582 метода), 5 600 GX2-шейдеров и апскейл 432p→720p AMD CAS. В Cemu держит 24–30 FPS; на реальной Wii U работают меню, звук и океан (~10 FPS, идёт оптимизация потоковой подгрузки).',
    highlights: [
      '100% Full-AOT компиляция (45 582 / 45 582 методов Assembly-CSharp) и 5 600 провалидированных GX2-шейдеров',
      '3D-рендер 768×432→1280×720 AMD FidelityFX CAS (sharp=0.80) с нативным 720p UI и бюджетом RT 23–29 МБ внутри 32 МБ MEM1',
      'Стабильное потребление памяти 554–563 МБ + нативный fmodstudio.rpl (486 экспортов) на Core 2 и AX DSP',
      'Внутренний R&D-образ WUP весит 9.2 ГБ; публичный сборщик выйдет после оптимизации стриминга чанков на железе',
    ],
    techSolutions: [
      {
        tag: 'FULL-AOT · 45 582',
        title: 'Полная AOT-сборка Unity 5.6.2 → 5.6.5p4',
        detail:
          'Все 45 582 метода Assembly-CSharp скомпилированы под PowerPC; стабильный профиль памяти 554–563 МБ в рамках ограничений Wii U MEM2.',
      },
      {
        tag: 'GX2 + AMD CAS',
        title: '5 600 шейдеров GX2 в бюджете 32 МБ MEM1',
        detail:
          '5 600 валидированных GX2-шейдеров, 3D-рендер 768×432 с AMD FidelityFX CAS (0.80) до 1280×720 и нативный чёткий 720p интерфейс (RT ~23–29 МБ).',
      },
      {
        tag: 'FMOD STUDIO RPL',
        title: 'Нативный fmodstudio.rpl на Core 2',
        detail:
          '486 экспортов FMOD Studio вынесены на Core 2 + аппаратный AX DSP, управление адаптировано под GamePad и Wii U Pro Controller.',
      },
    ],
    telemetry: [
      { label: 'Сборка / Title ID', value: 'v18 R&D · 0005000021000003' },
      { label: 'Cemu / Wii U', value: 'Cemu 24–30 FPS · Wii U ~10 FPS' },
      { label: 'Шейдеры / Память', value: '5 600 GX2 · Alloc 554–563 МБ' },
      { label: 'Размер / Статус', value: '9.2 ГБ WUP · активная оптимизация' },
    ],
    notice:
      'Промежуточная R&D-сборка v18: публичный сборщик ещё не выпущен — идёт оптимизация стриминга чанков океана под железо Wii U.',
    mirrors: {
      serverPath: '',
      serverFileName: '',
      sizeLabel: 'R&D v18 (в работе)',
      releaseTag: 'v18-rd',
      packages: [],
      githubRepoUrl: null,
    },
  },
];

export const PORTING_PIPELINE = [
  {
    code: 'REDHILLS C++',
    title: 'Реконструкция C++ под Cafe OS (Minecraft)',
    detail:
      'Сборка 3 753 .cpp файлов через RedHills (Clang 19 / Green Hills ABI) + WUT с кастомным GX2 Dual-Screen, AMD CAS 1080p и 2P-звуком Miles/AX.',
  },
  {
    code: 'GD → C++20 / GX2',
    title: 'Транслятор Godot → PowerPC (Buckshot Roulette)',
    detail:
      'Перевод GDScript в нативный C++20 с корутинами, офлайн-шейдерами CafeGLSL, AMD CAS 720p→1080p и аппаратным звуком AX DSP + IMA-ADPCM.',
  },
  {
    code: 'UNITY → FULL-AOT',
    title: 'Пайплайн Unity → RPX + SIMD (Slime / Subnautica)',
    detail:
      '100% Full-AOT компиляция C# под PowerPC, конвертация тысяч DX11-шейдеров в GX2, PVS-окклюзия, Luma AMD CAS и нативные C-плагины Core 2.',
  },
  {
    code: 'AARCH64 → PPC32',
    title: 'Статический рекомпилятор Switch → Wii U (ACNH)',
    detail:
      'Статическая рекомпиляция ARM64 в PowerPC32 (149 716 функций), трансляция NVN → Latte GX2 (7 459 шейдеров GX2), 13 модулей Cafe OS и три пакета WRFX v2.',
  },
];

export const MAC_APPS: MacApp[] = [
  {
    id: 'epidaurus',
    name: 'Epidaurus',
    previousName: 'ex-RealPlayer',
    version: 'v0.2.0',
    tagline:
      'Нативный медиаплеер для Apple Silicon: VVC/H.266, HDR/Dolby Vision, объектный Dolby Atmos и прямой стриминг торрентов',
    platform: 'macOS 15+ · Apple Silicon',
    license: 'GPL-3.0-or-later',
    iconUrl: './media/apps/epidaurus-icon.png',
    accentHex: '#E2A856',
    description:
      'Медиаядро на Rust поверх чистого LGPL-3.0-or-later FFmpeg 9.0.2 (96 dylib, 0 GPL) с нативным интерфейсом на SwiftUI/AppKit. Спроектирован для 4K/8K-ремуксов: аппаратный VideoToolbox, многопоточный Fraunhofer VVdeC (H.266), Dolby Vision Profile 5 (IPTPQc2) через Metal GPU compute shader и точная аудиосинхронизация (0.0 мс дрейф, 4 мс CoreAudio).',
    architectureNote:
      'Rust (~10.5K LOC: demux · videodec · audiodec · truehd · libtorrent 2.1) + FFmpeg 9.0.2 LGPL-3.0 (0 GPL dylib) → C ABI + Metal compute (DV P5 IPTPQc2) → SwiftUI/AppKit (~6.1K LOC)',
    measurementNote: "Epidaurus 0.2.0 на MacBook Pro с M4 Max и 48 ГБ памяти (103/103 тестов PASS). vbench измеряет путь от чтения контейнера до готового кадра; ядро перемотки — 1–4 мс.",
    specs: [
      { label: "4K HEVC Main 10 · HDR10", value: "473,8 кадра/с · VideoToolbox" },
      { label: "4K AV1 · 10-bit", value: "418,1 кадра/с · VideoToolbox (dav1d 216,7)" },
      { label: "4K60 VVC · 104 Мбит/с", value: "167 кадров/с · VVdeC" },
      { label: "HDR / Dolby Vision", value: "Profile 5 (Metal IPTPQc2), 8.x/7 · HDR10/HDR10+/HLG" },
      { label: "Звук и синхронизация", value: "TrueHD Atmos 16 obj · 0,0 мс дрейф · 4 мс CoreAudio" },
      { label: "Перемотка / FFmpeg", value: "1–4 мс ядро · FFmpeg 9.0.2 LGPL (0 GPL) · 103/103" },
    ],
    screenshots: [
      { src: "./media/apps/epidaurus-playback.webp", caption: "Управление воспроизведением" },
      { src: "./media/apps/epidaurus-playlist.webp", caption: "Плейлист и главы фильма" },
      { src: "./media/apps/epidaurus-audio.webp", caption: "Выбор аудиодорожки и настройки звука" },
    ],
    highlights: [
      'Аппаратное декодирование H.264, HEVC 10-bit (473.8 fps), AV1 (418.1 fps HW / 216.7 fps dav1d SW), ProRes + 4K60 VVC (167 fps) и ProMotion VRR',
      'Dolby Vision Profile 5 (IPTPQc2 → LMS → BT.2020 PQ через Metal compute shader с RPU AVDOVIMetadata), профили 8.x/7, HDR10, HDR10+ и HLG',
      '16-объектный TrueHD Atmos → Apple HRTF HQ / 7.1.4 + 3D DSP (12 obj) + HTDemucs 6-stem AI (14 obj, ~7.3× реалтайм), дрейф 0.0 мс, CoreAudio 4 мс',
      'Портативный DMG 26.9 МБ (28 236 673 Б) с чистым LGPL-3.0-or-later FFmpeg 9.0.2 (96 dylib, 0 GPL), стриминг торрентов и 103/103 тестов PASS',
    ],
    mirrors: {
      serverPath: './downloads/Epidaurus-0.2.0.dmg',
      serverFileName: 'Epidaurus-0.2.0.dmg',
      cloudFileName: 'Epidaurus-0.2.0.dmg',
      sizeLabel: '26.9 МБ (.dmg)',
      releaseTag: 'v0.2.0',
      githubRepoUrl: 'https://github.com/Nikita56792/epidaurus',
    },
  },
  {
    id: 'kraken',
    name: 'Kraken',
    previousName: 'KrakenFS / Kraken Disk',
    version: 'v0.4.0',
    tagline:
      'Прозрачное сжатие и дедупликация файлов на Mac',
    platform: 'macOS 14+ · Apple Silicon',
    license: 'Open Core (Apache-2.0 / BSD-3-Clause + проприетарный GUI)',
    iconUrl: './media/apps/kraken-icon.png',
    accentHex: '#34D399',
    description:
      'Виртуальный том «Kraken Disk» в Finder на базе NFSv3-loopback (с теневым кешем Fast Unpack и опциональным boot-daemon до входа в систему, без отключения SIP), in-place сжатие APFS (Fast Compress) и опциональный 100% BSD драйвер KrakenFS.kext (build 13) с побайтовой проверкой BLAKE3. Open Core: ядро и CLI под Apache-2.0, kext под BSD-3-Clause/BSD-2-Clause (0 APSL/libfuse), пермиссивный стек с libjxl 0.13.0 через jxl-codec-sys (0 GPL/LGPL) и проприетарное приложение Kraken.app (бесплатные официальные сборки для личного использования).',
    architectureNote:
      'Горячий слой записи → фоновый sealer (FastCDC + LZ4/Zstd + libjxl 0.13.0 / jxl-codec-sys + BLAKE3; 0 GPL/LGPL/APSL) → NFSv3 loopback (+ Fast Unpack 2 ГБ LRU) / APFS Fast Compress / KrakenFS.kext build 13 (100% BSD) + Kraken.app (GUI)',
    measurementNote: "Kraken 0.4.0 Open Core (macOS 14+; 303 теста, 79/79 сценариев сбоев, 246/246 проверок KPI) на MacBook Pro с M4 Max, 48 ГБ памяти и SSD на 1 ТБ. Чтение измерено без прогрева кэша, в один поток, на данных со сжимаемостью около 2,2×; обычный APFS показал 5,0–5,75 ГБ/с.",
    specs: [
      { label: "KrakenFS · kext 13", value: "6,4–6,7 ГБ/с · 100% BSD (0 APSL / libfuse)" },
      { label: "Kraken Disk · NFS", value: "3,7–4,7 ГБ/с · без снятия SIP" },
      { label: "Office / HEVC, ZIP", value: "4,41× (7,09 ГБ) · HEVC / ZIP 1,00–1,05×" },
      { label: "85 дней · 2,21M файлов", value: "469,17 → 180,73 ГБ (2,60×) · 0 потерь" },
      { label: "Open Core / стек", value: "Apache-2.0 · kext BSD · Kraken.app проприетарный · 0 GPL/LGPL" },
      { label: "Верификация / JXL", value: "303 теста · 79/79 crash · 246/246 KPI · libjxl 0.13.0" },
    ],
    highlights: [
      'Open Core: ядро kraken-core, CLI kraken, kraken-nfs, бенчмарки и документация открыты под Apache-2.0; KrakenFS.kext build 13 + mount_krakenfs — 100% BSD (clean-room fuse_locking.c и fuse_nodehash.{h,c}, 0 APSL-2.0 и 0 libfuse); GUI Kraken.app и .pkg — проприетарные (LICENSE-COMMERCIAL.txt, бесплатные официальные сборки для личного использования)',
      '100% пермиссивный стек без GPL/LGPL/AGPL/APSL: сжатие JPEG → JPEG XL без потерь переведено на libjxl 0.13.0 через jxl-codec-sys (BSD-3-Clause + Google Patents Grant), старый прототип fuse/ (macFUSE/LGPL) удалён',
      'Обычный диск в Finder (NFSv3-loopback + Fast Unpack 2 ГБ LRU + опциональный boot-daemon до входа в систему без снятия SIP) и «Free Up Space…» с Fast Compress поверх APFS прямо на месте',
      'Побайтовая целостность BLAKE3, 303 автоматических теста (0 сбоев), 79/79 сценариев сбоев/переполнения диска, 246/246 проверок KPI и 85 дней боевой эксплуатации (логи до 10 декабря на build 12: 469,17 → 180,73 ГБ, 2,60×, 2,21M файлов, 0 потерь)',
    ],
    screenshots: [
      { src: './media/apps/kraken-disk-map.png', caption: 'Sunburst карта тома и экономии места' },
      { src: './media/apps/kraken-free-up-space.png', caption: 'Free Up Space — поиск кандидатов по всему Mac' },
      { src: './media/apps/kraken-statistics.png', caption: 'Статистика сжатия, дедупликации и проверки BLAKE3' },
      { src: './media/apps/kraken-menu.png', caption: 'Виджет в строке меню macOS' },
    ],
    mirrors: {
      serverPath: './downloads/Kraken-0.4.0.pkg',
      serverFileName: 'Kraken-0.4.0.pkg',
      cloudFileName: 'Kraken-0.4.0.pkg',
      sizeLabel: '10.2 МБ (.pkg)',
      releaseTag: 'v0.4.0',
      githubRepoUrl: 'https://github.com/Nikita56792/kraken',
    },
  },
];
