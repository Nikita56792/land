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

export interface MirrorLinks {
  serverPath: string;
  serverFileName: string;
  cloudFileName?: string;
  sizeLabel: string;
  packages?: ReleasePackage[];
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
  accentHex: string;
  summary: string;
  highlights: string[];
  techSolutions: TechSolution[];
  telemetry: { label: string; value: string }[];
  notice?: string;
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
    badge: 'Релиз v688 · .wuhb + WUP',
    statusTone: 'ready',
    engineStack: 'C++ Decomp (RedHills Clang 19) · WUT · GX2 + AMD CAS',
    dualScreenMode: 'Игрок 1 (TV 1080p CAS) + Игрок 2 (GamePad DRC 854×480)',
    tvRole: 'Полноэкранный вид Игрока 1 (720p→1080p AMD FidelityFX CAS)',
    gamepadRole: 'Независимый вид Игрока 2 + масштабированный тач-UI + отдельный звук AX',
    fpsTarget: '60 FPS (vsync) · 20 TPS · .wuhb + WUP',
    installPath: 'sd:/wiiu/apps/Minecraft.WiiU.wuhb',
    secondaryInstallPath: 'sd:/install/Minecraft_WiiU/',
    secondaryInstallLabel: 'Путь для WUP Installer GX2',
    videoUrl: './media/games/minecraft-dualscreen.mp4',
    accentHex: '#34D399',
    summary:
      'Полная C++-реконструкция Minecraft: Wii U Edition (Update v688, 3 753 .cpp без исходного бинарника) с настоящим двухэкранным кооперативом без split-screen, апскейлом 720p→1080p AMD FidelityFX CAS, сенсорным DualScreenUI и аппаратно разделённым звуком.',
    highlights: [
      'Два независимых полных экрана (SeparateGamePad включён по умолчанию): TV 16:9 для P1 и GamePad 854×480 для P2 с собственными камерами и HUD',
      'Кастомный fused-шейдер AMD FidelityFX CAS (sharpness 0.38) + Gamma для вывода 1080p на TV и прямой сэмплинг 720p на DRC',
      'Аппаратно разделённый звук Miles/BinkA на Core 2 (AXInit, 128 голосов): два 3D-слушателя и два музыкальных потока (HDMI vs GamePad 3.5 мм)',
      'Два готовых формата на зеркалах Parhelio: автономный .wuhb для Aroma и полный WUP Installer (Title ID 00050000101D7500 v688)',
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
      { label: 'Форматы', value: 'Aroma .wuhb (1.41 ГБ) · WUP .zip (1.44 ГБ)' },
      { label: 'Режим 2P', value: 'TV 1080p CAS + GamePad 480p' },
      { label: 'Сохранения', value: 'nn::save · квота 512 МБ (лимит 480 МБ) · до 99 миров' },
    ],
    mirrors: {
      serverPath: './downloads/Minecraft.WiiU.wuhb',
      serverFileName: 'Minecraft.WiiU.wuhb',
      cloudFileName: 'Minecraft.WiiU.wuhb',
      sizeLabel: '1.41 ГБ',
      releaseTag: 'v688',
      packages: [
        {
          id: 'mc-wuhb',
          formatLabel: 'Скачать .wuhb (Aroma)',
          shortTag: 'Aroma .wuhb',
          fileName: 'Minecraft.WiiU.wuhb',
          sizeLabel: '1.41 ГБ',
          installPath: 'sd:/wiiu/apps/Minecraft.WiiU.wuhb',
          primary: true,
        },
        {
          id: 'mc-wup',
          formatLabel: 'Скачать WUP Installer (.zip)',
          shortTag: 'WUP GX2',
          fileName: 'Minecraft_WiiU-WUP.zip',
          sizeLabel: '1.44 ГБ',
          installPath: 'sd:/install/Minecraft_WiiU/',
        },
      ],
      githubRepoUrl: 'https://github.com/Nikita56792/minecraft-wiiu-dualscreen',
    },
  },
  {
    id: 'buckshot-roulette',
    slug: 'buckshot',
    title: 'Buckshot Roulette',
    subtitle: 'Build 127 (v55) · Нативный C++20/GX2 + локальный 1v1',
    badge: 'Релиз Build 127 · .wuhb + WUP',
    statusTone: 'ready',
    engineStack: 'GDScript → C++20 Coroutines · WUT GX2 · AX DSP',
    dualScreenMode: 'Локальный 1v1: Игрок 1 (TV 1080p CAS) ↔ Игрок 2 (GamePad DRC)',
    tvRole: 'Камера Игрока 1 (720p→1080p AMD CAS) + отдельный звук TVOnly',
    gamepadRole: 'Свой ракурс Игрока 2 (854×480) + тачскрин + личный звук DRCOnly',
    fpsTarget: '30 FPS lock · 28 нативных GX2-шейдеров',
    installPath: 'sd:/wiiu/apps/BuckshotRoulette.wuhb',
    secondaryInstallPath: 'sd:/install/BuckshotRoulette_WiiU/',
    secondaryInstallLabel: 'Путь для WUP Installer GX2',
    videoUrl: './media/games/buckshot-roulette.mp4',
    accentHex: '#F87171',
    summary:
      'Собственный нативный C++20 / PowerPC / WUT рантайм (без движка Godot на консоли): трансляция GDScript в C++20-корутины, 28 нативных GX2-шейдеров с AMD CAS 720p→1080p, аппаратный звук AX DSP с IMA-ADPCM, вибрация VPAD/WPAD, динамик Wii Remote и локальный 1v1 на двух экранах.',
    highlights: [
      'Собственный транслятор GDScript → C++20 с корутинами (co_task.h) и бинарными сценами .blayout / OBPK (game.rpx 4.16 МБ)',
      'Асимметричная дуэль 1v1 на одной консоли: раздельные камеры, приватный просмотр патрона Лупой (Magnifying Glass), адресная вибрация VPAD/WPAD и разведённый звук TVOnly/DRCOnly',
      'Нативное аудио AX DSP + 4-bit IMA-ADPCM сжало сборку с ~1.28 ГБ до 303–313 МБ со стримингом длинных треков на Core 2',
      'GamePad (антидребезг тачскрина 2.5 px), Pro Controller, Classic Controller, Wii Remote + IR-указатель (1.2 px), динамик Wii Remote (3 кГц ADPCM), вибрация VPAD/WPAD, nn::swkbd и все 17 языков',
    ],
    techSolutions: [
      {
        tag: 'GD → C++20 RUNTIME',
        title: 'Без Godot на консоли: корутины и OBPK-пакеты',
        detail:
          'Скрипты SP и MP транслированы в C++20 (co_task.h для await, timer_queue, сигналы). Сцены, анимации и скелеты собраны в .blayout и пакеты OBPK; единый game.rpx весит 4.16 МБ.',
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
    telemetry: [
      { label: 'Сборка / Title ID', value: 'Build 127 v55 · 000500001337B001' },
      { label: 'Форматы', value: 'Aroma .wuhb (303 МБ) · WUP .zip (313 МБ)' },
      { label: 'Графика', value: '720p→1080p AMD CAS · 30 FPS · 28 .gsh' },
      { label: 'Языки / Режим', value: '17 языков · SP + локальный 2P (без онлайна)' },
    ],
    notice:
      'Сетевой мультиплеер (Join Game) отключён — доступны полная одиночная кампания против Дилера и локальный 1v1 (TV + GamePad). Сохранения .wuhb пишутся в SD:/save/openbr/.',
    mirrors: {
      serverPath: './downloads/BuckshotRoulette.wuhb',
      serverFileName: 'BuckshotRoulette.wuhb',
      cloudFileName: 'BuckshotRoulette.wuhb',
      sizeLabel: '303 МБ',
      releaseTag: 'Build 127',
      packages: [
        {
          id: 'br-wuhb',
          formatLabel: 'Скачать .wuhb (Aroma)',
          shortTag: 'Aroma .wuhb',
          fileName: 'BuckshotRoulette.wuhb',
          sizeLabel: '303 МБ',
          installPath: 'sd:/wiiu/apps/BuckshotRoulette.wuhb',
          primary: true,
        },
        {
          id: 'br-wup',
          formatLabel: 'Скачать WUP Installer (.zip)',
          shortTag: 'WUP GX2',
          fileName: 'BuckshotRoulette_WiiU-WUP.zip',
          sizeLabel: '313 МБ',
          installPath: 'sd:/install/BuckshotRoulette_WiiU/',
        },
      ],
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
    subtitle: 'v45 NoLog · Full-AOT Unity 5.6.5p4 · WUP Installer',
    badge: 'Релиз v45 · WUP (918 МБ)',
    statusTone: 'playable',
    engineStack: 'Unity 5.6.5p4 RPX · 100% Full-AOT · Core 2 SIMD RPL',
    dualScreenMode: 'TV Далёкое Запределье (DRS + OnscreenTV-CAS) + GamePad живая карта 854×480',
    tvRole: 'Мир ранчо 720p→576p DRS + OnscreenTV-CAS @ 30 FPS',
    gamepadRole: 'Независимая интерактивная карта MapUI 854×480 (7.5–30 Гц, тач 1:1 без паузы)',
    fpsTarget: '30 FPS lock · ~28–30 FPS на ранчо · только WUP',
    installPath: 'sd:/install/SlimeRancher_WiiU_NoLog/',
    videoUrl: './media/games/slime-rancher.mp4',
    accentHex: '#FB7185',
    summary:
      'Порт PC Slime Rancher v1.2.2 на консольный Unity 5.6.5p4 (Unity-master.rpx) со 100% Full-AOT компиляцией (50 736 методов), собственным SIMD-плагином slime_wiiu.rpl на Core 2, 4 184 нативными GX2-шейдерами, WPVS-окклюзией, OnscreenTV-CAS и живой сенсорной картой 854×480 на GamePad.',
    highlights: [
      '100% Full-AOT компиляция (50 736 / 50 736 методов) в 12 .rpl + нативный C/PPC плагин slime_wiiu.rpl с Paired Singles SIMD куллингом на Core 2',
      'Офлайн-батчинг мира (26 280 → 2 988 батчей, -23 292 draw calls, -106 570 мёртвых объектов), Float16 VBO + Tom Forsyth и Dual-Volume WPVS (отсечение 31.5% батчей)',
      '4 184 шейдера GX2 (3 169 PS + 1 015 VS), вырезаны GrabPass-сливы MEM1, восстановлен Early-Z/Hi-Z + OnscreenTV-CAS (720p→648p→576p) и 4-этапная загрузка FastAnimAsyncLoad v45',
      '100% аудио (583/583) в аппаратном GCADPCM (AX DSP 120 МГц, ~0% CPU), Safe2ndSaveRAM и живая карта 854×480 на GamePad (7.5–30 Гц)',
    ],
    techSolutions: [
      {
        tag: 'FULL-AOT + SIMD RPL',
        title: '50 736 методов AOT + Core 2 Paired Singles',
        detail:
          'IL-перезапись API Unity 2017.1→5.6.5p4 и компиляция всех 50 736 методов в .rpl. Плагин slime_wiiu_nolog.rpl (-DWIIU_NO_LOG) выполняет пространственный куллинг 512 акторов инструкциями psq_l/ps_madd/frsqrte.',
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
        title: 'Нативная карта 854×480 + FastAnimAsyncLoad v45',
        detail:
          'Нативная карта 854×480 на GamePad (7.5–30 Гц по требованию, тач изолирован от вакпака). Zero-GC, 4-этапная загрузка FastAnimAsyncLoad v45, Safe2ndSaveRAM, Proxy-Vista farClip и безопасные сохранения /$SAVE.',
      },
    ],
    telemetry: [
      { label: 'Версия / Title ID', value: 'v45 NoLog · 0005000021000002' },
      { label: 'Формат', value: 'Только WUP Installer .zip (918 МБ)' },
      { label: 'Графика', value: 'DRS 720p→576p + OnscreenTV-CAS · 30 FPS' },
      { label: 'Верификация', value: '22 .app · AES/TMD/H0–H3/FST PASS' },
    ],
    notice:
      'Доступно только в формате WUP Installer (без .wuhb — Unity RPX + 13 .rpl устанавливаются как полноценный тайтл). Распакуйте в sd:/install/SlimeRancher_WiiU_NoLog/ и установите через WUP Installer GX2 или NUSspli (нужен CFW с sigpatches). Тени, SSAO, Bloom и MSAA отключены ради 30 FPS.',
    mirrors: {
      serverPath: './downloads/SlimeRancher_WiiU_NoLog-WUP.zip',
      serverFileName: 'SlimeRancher_WiiU_NoLog-WUP.zip',
      cloudFileName: 'SlimeRancher_WiiU_NoLog-WUP.zip',
      sizeLabel: '918 МБ',
      releaseTag: 'v45-nolog',
      packages: [
        {
          id: 'sr-wup',
          formatLabel: 'Скачать WUP Installer (.zip)',
          shortTag: 'WUP GX2 (NoLog)',
          fileName: 'SlimeRancher_WiiU_NoLog-WUP.zip',
          sizeLabel: '918 МБ',
          installPath: 'sd:/install/SlimeRancher_WiiU_NoLog/',
          primary: true,
        },
      ],
      githubRepoUrl: 'https://github.com/Nikita56792/slime-rancher-wiiu-port',
    },
  },
  {
    id: 'animal-crossing-nh',
    slug: 'acnh',
    title: 'Animal Crossing: New Horizons',
    subtitle: 'Static Recomp (Switch AArch64 → Wii U PPC32) · Wave 9',
    badge: 'Активная разработка · Wave 9',
    statusTone: 'wip',
    engineStack: 'AArch64 → C → PowerPC32 Recomp · WUT · NVN → GX2',
    dualScreenMode: 'TV 720p (DRS + Luma CAS) + GamePad Off-TV Play & Touch',
    tvRole: '3D-остров v1.0.0: 5-ступенчатый DRS 75–100% + AMD CAS + 720p UI',
    gamepadRole: 'Аппаратное зеркало Off-TV (854×480) + тачскрин 1280×720 + гироскоп',
    fpsTarget: 'Загрузка 57–60 · Аэропорт 15–21 · Остров 10–14 FPS (Cemu)',
    installPath: 'sd:/install/ACNH_WiiU_WUP/ (тестирование)',
    videoUrl: '',
    accentHex: '#1BB59B',
    summary:
      'Нативная статическая рекомпиляция оригинального кода Animal Crossing: New Horizons v1.0.0 с Nintendo Switch (AArch64 / NVN) в нативный PowerPC32 Big-Endian для Wii U Cafe OS: 149 716 рекомпилированных функций в 13 модулях, 4 299 шейдеров Maxwell→Latte GX2, 62 нативных C HLE и полный звук AX DSP.',
    highlights: [
      'Собственный статический рекомпилятор AArch64 → C → PPC32: 149 716 функций (acnh.rpx + 12 .rpl) и PGO-модуль acnh_hot_0.rpl (1.22 МБ целиком в 2 МБ L2 кэше Core 1)',
      '62 нативных C HLE (Tiers 1–5 с Espresso Paired Singles SIMD) + 20 перехватов fontll и AES-128: 10 378 / 10 378 дифференциальных тестов Unicorn (0 ULP) PASS',
      'Транслятор NVN → Latte GX2 на Core 0: 4 299 шейдеров (0 ошибок), MEM1 теневая карта 768×768 D16+HiZ, 5-ступенчатый 3D-only DRS + Luma AMD CAS и нативный 720p UI',
      'Полный audren:u/audout:u на sndcore2 AX DSP 48 кГц (TV + DRC), 66 793 файла RomFS перепакованы в быстрый WLZ4/BC1–5 (6.3 → 3.4 ГБ) и WUP 3.6 ГБ (AES/TMD PASS)',
    ],
    techSolutions: [
      {
        tag: 'AARCH64 → PPC32 RECOMP',
        title: '149 716 функций в 13 .rpl + 1.22 МБ горячий L2-блок',
        detail:
          'Прямая статическая рекомпиляция Switch v1.0.0 без эмуляции: 10/18 регистров PPC32 (-68.3% spills), 51 357 байпасов и PGO-упорядоченный acnh_hot_0.rpl (1 403 функции), полностью помещающийся в 2 МБ L2 Core 1.',
      },
      {
        tag: '62 NATIVE C HLE · 0 ULP',
        title: 'Tiers 1–5 + Espresso Paired Singles SIMD',
        detail:
          'Критические циклы g3d-скелетов, окклюзии, BCSV, ветра/листвы, LiSPSM и nn::vfx переписаны на нативный C + SIMD PPC750CL. Верифицировано 10 378 / 10 378 тестами Unicorn ARM64 vs C с точностью 0 ULP.',
      },
      {
        tag: 'NVN → LATTE GX2 + CAS',
        title: '4 299 шейдеров Maxwell→R600, MEM1 тени и 3D DRS',
        detail:
          'Асинхронная очередь GX2 на Core 0 (-90% GX2Invalidate), zero-copy UBO, теневая карта 768×768 D16+HiZ в MEM1, 5-ступенчатый DRS (432p–576p) + Luma AMD CAS до 720p и нативный 720p UI.',
      },
      {
        tag: 'ROMFS WLZ4 + AX DSP',
        title: 'Сжатие 6.3 → 3.4 ГБ, BC1–5 без GOB и живой звук',
        detail:
          '61 597 архивов перепакованы из Zstd/Yaz0 в WLZ4 (3–5× быстрее на Espresso), ASTC/BC7 переведены в нативный BC1–5, OpeningMovie — в H.264 720p30. Аудио audren:u работает на AX DSP 48 кГц + Off-TV Play и тачскрин.',
      },
    ],
    telemetry: [
      { label: 'Стадия / Title ID', value: 'Wave 9 · 0005000021AC0001 (WUP-P-ACNH)' },
      { label: 'Загрузка / Аэропорт', value: '57–60 FPS (загрузка) · 14.5–20.7 FPS (аэропорт)' },
      { label: '3D-остров (Cemu)', value: '10–14 FPS (пик 24.3) · MEM1 free · fb=0' },
      { label: 'Пакет WUP / Статус', value: '3.6 ГБ (AES/TMD PASS) · тестирование' },
    ],
    notice:
      'Идёт активная разработка и тестирование (Wave 9): оптимизируется однопоточный бюджет AcnhMain на 3D-острове и готовится калибровочный прогон WUP-пакета (3.6 ГБ) на физической Wii U. GamePad сейчас работает в режиме аппаратного Off-TV Play с тачскрином и гироскопом.',
    mirrors: {
      serverPath: './downloads/ACNH_WiiU_WUP.zip',
      serverFileName: 'ACNH_WiiU_WUP.zip',
      sizeLabel: 'Wave 9 (тестирование)',
      releaseTag: 'wave-9',
      githubRepoUrl: 'https://github.com/Nikita56792/acnh-wiiu-recomp',
    },
  },
  {
    id: 'subnautica',
    slug: 'subnautica',
    title: 'Subnautica',
    subtitle: 'R&D v18 · Full-AOT Unity 5.6 + Single-RT WBOIT + CAS',
    badge: 'В разработке · R&D v18',
    statusTone: 'wip',
    engineStack: 'Unity 5.6.5p4 RPX · Full-AOT (45 582) · WBOIT + CAS',
    dualScreenMode: 'TV Подводный мир (432p→720p CAS) + GamePad Alterra PDA',
    tvRole: 'Океан 4546B с Single-RT WBOIT и нативным 720p HUD',
    gamepadRole: 'Планируемый вынос КПК Alterra (PDA), чертежей и сонара',
    fpsTarget: 'Cemu 24–30 FPS · Wii U консоль ~10 FPS',
    installPath: 'sd:/install/Subnautica_WiiU/ (R&D)',
    videoUrl: './media/games/subnautica.mp4',
    accentHex: '#38BDF8',
    summary:
      'Экспериментальный порт-адаптер Subnautica (сборка v18, Title ID 0005000021000003): 100% Full-AOT (45 582 метода), 5 600 GX2-шейдеров, Single-RT WBOIT и апскейл 432p→720p AMD CAS. В Cemu держит 24–30 FPS; на реальной Wii U работают меню, звук и океан (~10 FPS, идёт оптимизация потоковой подгрузки).',
    highlights: [
      '100% Full-AOT компиляция (45 582 / 45 582 методов Assembly-CSharp) и 5 600 провалидированных GX2-шейдеров',
      'Single-RT WBOIT + 768×432→1280×720 AMD FidelityFX CAS (sharp=0.80) с нативным 720p UI и бюджетом RT 23–29 МБ внутри 32 МБ MEM1',
      'Стабильное потребление памяти 554–563 МБ + нативный fmodstudio.rpl (486 экспортов) на Core 2 и AX DSP',
      'Рассматривается выпуск в формате чистого адаптера поверх легальной ПК-копии (полный образ WUP весит 9.2 ГБ)',
    ],
    techSolutions: [
      {
        tag: 'FULL-AOT · 45 582',
        title: 'Полная AOT-сборка Unity 5.6.2 → 5.6.5p4',
        detail:
          'Все 45 582 метода Assembly-CSharp скомпилированы под PowerPC; стабильный профиль памяти 554–563 МБ в рамках ограничений Wii U MEM2.',
      },
      {
        tag: 'SINGLE-RT WBOIT + CAS',
        title: '5 600 шейдеров GX2 в бюджете 32 МБ MEM1',
        detail:
          'Прозрачность воды и стекла через Single-RT WBOIT, 3D-рендер 768×432 с AMD FidelityFX CAS (0.80) до 1280×720 и нативный чёткий 720p интерфейс (RT ~23–29 МБ).',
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
      'Промежуточная R&D-сборка v18: публичная раздача ещё не открыта — идёт оптимизация стриминга чанков океана под железо Wii U и проработка формата чистого адаптера.',
    mirrors: {
      serverPath: './downloads/Subnautica-WiiU-Adapter.zip',
      serverFileName: 'Subnautica-WiiU-Adapter.zip',
      sizeLabel: 'R&D v18 (в работе)',
      releaseTag: 'v18-rd',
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
      'Статическая рекомпиляция ARM64 в PowerPC32 (149 716 функций), трансляция NVN → Latte GX2 (4 299 шейдеров), 62 нативных C HLE (0 ULP) и WLZ4 RomFS.',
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
      'Медиаядро на Rust поверх FFmpeg 9 с нативным интерфейсом на SwiftUI/AppKit. Спроектирован для тяжёлых 4K/8K-ремуксов без задержек, с аппаратным VideoToolbox, многопоточным Fraunhofer VVdeC (H.266) и точной аудиосинхронизацией по часам вывода.',
    architectureNote:
      'Rust crates (demux · videodec · audiodec · truehd · libtorrent 2.1) → C ABI (ffi/realplayer.h) → AVSampleBufferDisplayLayer + AVAudioEngine',
    specs: [
      { label: 'VVC / H.266 4K10', value: '302 FPS (VVdeC NEON vs 62 FPS FFmpeg)' },
      { label: 'Dolby Atmos TrueHD', value: '16-канал. OAMD объекты → Apple HRTF / 7.1.4' },
      { label: 'AI 3D Upmix', value: 'HTDemucs 6 стемов (~7× RT) + 3D DSP без моделей' },
      { label: 'Торрент-стриминг', value: 'Прямой AVIOContext через libtorrent 2.1.2' },
    ],
    highlights: [
      'Аппаратное декодирование H.264, HEVC 10-bit, AV1, ProRes + ProMotion VRR (23.976 → 119.88 Гц)',
      'Вывод HDR10, HDR10+, HLG и Dolby Vision (профили 8.x/7) с полными метаданными в EDR',
      'Потоковый просмотр magnet-ссылок и .torrent с перемоткой без ожидания полной загрузки',
      'Оптимизированные профили АЧХ (AutoEQ Harman) для Sony WH-1000XM6 (Bluetooth и кабель)',
    ],
    mirrors: {
      serverPath: './downloads/Epidaurus-0.2.0.dmg',
      serverFileName: 'Epidaurus-0.2.0.dmg',
      cloudFileName: 'Epidaurus-0.2.0.dmg',
      sizeLabel: '31.7 МБ (.dmg)',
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
      'Прозрачное сжатие и BLAKE3-дедупликация на Mac (~2.1×–4.0× экономии SSD) на скорости чтения до 14–20 ГБ/с',
    platform: 'macOS · Apple Silicon',
    license: 'Apache-2.0',
    iconUrl: '',
    accentHex: '#34D399',
    description:
      'Виртуальный том «Kraken Disk» в Finder на базе NFSv3-loopback (с теневым кешем Fast Unpack и опциональным boot-daemon до входа в систему, без отключения SIP), мгновенное in-place сжатие APFS (Fast Compress) и опциональный нативный KrakenFS kext (build 12) с побайтовой проверкой BLAKE3.',
    architectureNote:
      'Горячий слой записи → фоновый sealer (CDC + LZ4/Zstd + BLAKE3) → NFSv3 loopback (+ Fast Unpack 2 ГБ LRU) / APFS Fast Compress / KrakenFS kext build 12',
    specs: [
      { label: 'Экономия места', value: '2.1× – 4.09× (Office/IDE/игры)' },
      { label: 'Чтение (Tier 1/2)', value: '14 – 20 ГБ/с (при SSD 5.5 ГБ/с) + Fast Unpack NFS' },
      { label: 'Монтирование', value: 'NFSv3 loopback + boot-daemon (без kext) / kext build 12' },
      { label: 'Инструменты UI', value: 'Sunburst-карта + Free Up Space + Fast Compress (APFS)' },
    ],
    highlights: [
      'Обычный диск в Finder: перетаскивайте программы, ассеты и игры — сжатие в фоне за 0.1–1 с + теневой кеш Fast Unpack ускоряет горячие бинарники в режиме NFS',
      '«Free Up Space…» сканирует весь Mac, оценивает сжатие и предлагает либо перенос с симлинками, либо Fast Compress (APFS) прямо на месте без kext',
      'Опциональный boot-daemon монтирует том ещё до входа в систему; побайтовая целостность BLAKE3, mmap, exec и codesign --deep --strict проходят без ошибок',
      'Нативный KrakenFS kext build 12 (при снятом SIP): attr-reply, complete-dirs, разделяемые блокировки чтения и негативный кеш xattr (71k → 20k запросов на копировании)',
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
      sizeLabel: '11.6 МБ (.pkg)',
      releaseTag: 'v0.4.0',
      githubRepoUrl: 'https://github.com/Nikita56792/kraken',
    },
  },
];
