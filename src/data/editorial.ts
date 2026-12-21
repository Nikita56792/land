export const art = (game: string, kind: 'cover' | 'scene' | 'detail' | 'logo') =>
  `./media/art/${game}-${kind}.webp`;

export const hardwareImage = (slug: string) =>
  `./media/hardware/${slug}-tv-gamepad.png`;

export interface GalleryShot {
  src: string;
  caption: string;
}

export interface GameFaq {
  q: string;
  a: string;
}

export interface GameFeaturePillar {
  title: string;
  text: string;
  image?: string;
}

export interface GameStory {
  name: string;
  shortTitle: string;
  genre: string;
  status: string;
  players: string;
  deck: string;
  heroTag: string;
  dualTitle: string;
  dualLead: string;
  tvBadge: string;
  gamepadBadge: string;
  pillars: GameFeaturePillar[];
  gallery: GalleryShot[];
  faq: GameFaq[];
  developerCredit: string;
}

export const stories: Record<string, GameStory> = {
  minecraft: {
    name: 'Minecraft: Wii U Edition',
    shortTitle: 'Minecraft',
    genre: 'Песочница · Кооператив 2P',
    status: 'Релиз v688 · BYOA',
    players: '2 игрока · TV + GamePad',
    deck: 'C++-реконструкция v688 с двухэкранным кооперативом без split-screen, апскейлом 1080p AMD FidelityFX CAS и раздельным аудио на TV и GamePad.',
    heroTag: 'DualScreen Co-op · 1080p CAS · BYOA',
    dualTitle: 'Два независимых экрана и два звуковых потока на одной Wii U',
    dualLead:
      'Вместо тесного split-screen каждый игрок получает полноценный рендер: Игрок 1 строит на телевизоре (720p→1080p AMD CAS), а Игрок 2 исследует шахты на GamePad (854×480) с увеличенным сенсорным интерфейсом и отдельным аудиопотоком.',
    tvBadge: 'Игрок 1 · TV 1080p AMD CAS + HDMI звук',
    gamepadBadge: 'Игрок 2 · GamePad DRC + тач-UI 1.35× + 3.5 мм звук',
    pillars: [
      {
        title: 'Чёткий 1080p TV через AMD CAS',
        text: 'Кастомный fused-шейдер GammaCASShader (sharpness 0.38) повышает резкость 720p→1080p без лишнего прохода и без перерасхода 32 МБ MEM1.',
        image: './media/art/cutouts/mc-steve.webp',
      },
      {
        title: 'Собственный экран и звук P2',
        text: 'Отдельная камера 854×480 с HiZ, масштабированные меню 1.14×–1.35× с тач-ремаппингом и второй 3D-слушатель Miles/AX прямо в динамики GamePad.',
        image: './media/art/cutouts/mc-alex.webp',
      },
      {
        title: 'Сборка в .wuhb и WUP из вашей копии',
        text: 'Minecraft Wii U Builder 1.5.3 и Parhelio Launcher 1.5.3 локально собирают из вашей копии игры пакет .wuhb для Aroma или WUP Installer для установки в меню Wii U.',
        image: './media/art/cutouts/mc-creeper.webp',
      },
    ],
    gallery: [
      { src: './media/art/minecraft-scene.webp', caption: 'Долина с водопадом — классический мир Wii U Edition' },
      { src: './media/art/minecraft-detail.webp', caption: 'Подземная заброшенная шахта — вид второго игрока' },
      { src: './media/art/gallery/minecraft-03.webp', caption: 'Фирменный мир Super Mario Mash-Up Pack на Wii U' },
      { src: './media/art/gallery/minecraft-02.webp', caption: 'Классическое стартовое меню Minecraft: Wii U Edition' },
      { src: './media/art/gallery/minecraft-05.webp', caption: 'Подводные биомы и коралловые рифы Update Aquatic' },
    ],
    faq: [
      {
        q: 'В каком формате собрать порт — .wuhb (Aroma) или WUP Installer?',
        a: 'Автономный сборщик Minecraft Wii U Builder 1.5.3 и Parhelio Launcher 1.5.3 локально собирают оба формата из вашей легальной копии игры (v688). Формат .wuhb запускается напрямую под средой Aroma без установки, а пакет WUP Installer (Title ID 00050000101D7500 v688) устанавливается в NAND/USB как полноценный канал в меню Wii U с нативным nn::save.',
      },
      {
        q: 'Как включить режим двух экранов и раздельный звук?',
        a: 'Режим «Separate GamePad» (SeparateGamePadCheckbox) включён по умолчанию — при желании его можно переключить в настройках игры. Игрок 1 играет за телевизором (Pro Controller / Classic / Wii Remote), Игрок 2 — с Wii U GamePad. Звук автоматически разделяется аппаратно через AX DSP на Core 2 (HDMI vs GamePad 3.5 мм).',
      },
      {
        q: 'Это модификация оригинала или сборка из исходников?',
        a: 'Это полноценная сборка из C++-декомпиляции (3 753 .cpp и 4 016 .hpp/.h, RedHills Clang 19 + WUT): исполняемый файл Minecraft.Client.rpx (8.95 МБ) не содержит кода оригинального бинарника, но полностью совместим с форматом сохранений nn::save (квота 512 МБ / лимит 480 МБ, до 99 миров).',
      },
    ],
    developerCredit: 'Оригинальная игра: Mojang / 4J Studios',
  },

  buckshot: {
    name: 'Buckshot Roulette',
    shortTitle: 'Buckshot Roulette',
    genre: 'Хоррор · Дуэль 1v1',
    status: 'Релиз Build 127 · BYOA',
    players: '1–2 игрока · TV ↔ GamePad',
    deck: 'Нативный C++20/PowerPC порт Build 127 (v55) с 28 шейдерами GX2, апскейлом 720p→1080p AMD CAS, звуком AX IMA-ADPCM, вибрацией VPAD/WPAD, динамиком Wii Remote и локальной дуэлью 1v1 на двух экранах.',
    heroTag: 'Build 127 v55 · C++20 / GX2 · BYOA',
    dualTitle: 'Две стороны стола. Скрытый экран GamePad.',
    dualLead:
      'В локальной дуэли на одной Wii U каждый игрок видит стол со своей стороны: Игрок 1 на 1080p-телевизоре (AMD CAS), Игрок 2 — на экране GamePad (854×480) со скрытым просмотром патрона Лупой, сенсорным выбором, адресной вибрацией VPAD/WPAD и персональным звуком.',
    tvBadge: 'Игрок 1 · TV 720p→1080p CAS',
    gamepadBadge: 'Игрок 2 · GamePad 480p + тачскрин + звук DRCOnly',
    pillars: [
      {
        title: 'Собственный C++20 рантайм',
        text: 'Без движка Godot на консоли: GDScript транслирован в C++20-корутины, 28 нативных шейдеров CafeGLSL и бинарные OBPK-пакеты (game.rpx 3.96 MiB).',
      },
      {
        title: 'Честная дуэль 1v1 + 4 типа ввода',
        text: 'Раздельные камеры, приватный просмотр патрона Лупой, адресная вибрация VPAD/WPAD и звук TVOnly/DRCOnly. Поддержка GamePad, Pro Controller, Classic, Wii Remote IR (1.2 px) с динамиком (3 кГц ADPCM) и nn::swkbd.',
      },
      {
        title: 'AX DSP + IMA-ADPCM (303 МБ)',
        text: 'Перевод аудио на нативный AX DSP в 4-bit IMA-ADPCM сжал образ в 4 раза (с 1.28 ГБ до 303 МБ) с фоновым стримингом треков на Core 2 и 17 языками.',
      },
    ],
    gallery: [
      { src: './media/art/buckshot-scene.webp', caption: 'За игровым столом напротив Дилера' },
      { src: './media/art/gallery/buckshot-03.webp', caption: 'Патроны 12-го калибра, дробовик и предметы на столе' },
      { src: './media/art/gallery/buckshot-02.webp', caption: 'Многопользовательский стол подпольного клуба' },
      { src: './media/art/buckshot-detail.webp', caption: 'Уборная с зеркалом перед началом партии' },
      { src: './media/art/gallery/buckshot-05.webp', caption: 'Отказ от ответственности перед выходом к столу' },
    ],
    faq: [
      {
        q: 'Какой формат собрать — .wuhb (Aroma) или WUP Installer?',
        a: 'Buckshot Roulette Wii U Builder 1.5.3 и Parhelio Launcher 1.5.3 собирают оба формата локально из вашей легальной ПК-копии игры. Формат .wuhb подходит для быстрого запуска под средой Aroma без установки, а пакет WUP Installer (Title ID 000500001337B001, Region Free) устанавливается в NAND/USB отдельной иконкой в Wii U Menu.',
      },
      {
        q: 'Чем порт Build 127 отличается от ПК-версии?',
        a: 'Помимо полной одиночной кампании против Дилера и всех 17 языков добавлен эксклюзивный локальный PvP 1v1 на одной консоли (TV = P1, GamePad = P2 с раздельными ракурсами, приватным просмотром патрона Лупой, адресной вибрацией VPAD/WPAD и разведённым звуком). Доступно переключение режимов рендера: 720p+CAS, 1080p или auto.',
      },
      {
        q: 'Какие контроллеры поддерживаются?',
        a: 'Wii U GamePad (стики, кнопки, вибрация VPAD и тачскрин с фильтрацией дрожания 2.5 px), Wii U Pro Controller, Classic Controller и Wii Remote (+ Nunchuk, IR-указатель с фильтрацией 1.2 px, динамик Wii Remote 3 кГц ADPCM и вибрация WPAD).',
      },
    ],
    developerCredit: 'Оригинальная игра: Mike Klubnika / CRITICAL REFLEX',
  },

  slime: {
    name: 'Slime Rancher',
    shortTitle: 'Slime Rancher',
    genre: 'Приключение · Ранчо',
    status: 'Релиз v46 · BYOA',
    players: '1 игрок · TV + карта на GamePad',
    deck: 'Порт PC Slime Rancher v1.2.2 на консольный Unity 5.6.5p4: 100% Full-AOT (50 736 методов), 4 184 GX2-шейдера, Core 2 SIMD, WPVS-окклюзия, OnscreenTV-CAS и живая сенсорная карта 854×480 на GamePad.',
    heroTag: 'Build v46 · Full-AOT RPX · BYOA',
    dualTitle: 'Ранчо на телевизоре, интерактивная карта на GamePad',
    dualLead:
      'Пока телевизор выводит Далёкое-Далёкое Запределье с динамическим разрешением и OnscreenTV-CAS, на Wii U GamePad работает независимая нативная сенсорная карта MapUI 854×480 без паузы геймплея — касания изолированы от вакпака.',
    tvBadge: 'TV · DRS 720p→576p + OnscreenTV-CAS @ 30 FPS',
    gamepadBadge: 'GamePad · Живая карта MapUI 854×480 (7.5–30 Гц) + звук AX',
    pillars: [
      {
        title: '100% Full-AOT + Core 2 SIMD',
        text: 'Скомпилировано 50 736 / 50 736 методов C# в .rpl; нативный плагин slime_wiiu.rpl считает куллинг 512 акторов SIMD-инструкциями PowerPC на Core 2.',
        image: './media/art/cutouts/slime-pink.webp',
      },
      {
        title: 'Глубокая оптимизация GPU Latte',
        text: 'Мир сжат с 26 280 до 2 988 батчей (-23 292 draw calls, -106 570 мёртвых объектов), 4 184 шейдера GX2 (3 169 PS + 1 015 VS), Dual-Volume WPVS (31.5%), Float16 VBO и восстановлен Early-Z.',
        image: './media/art/cutouts/slime-tabby.webp',
      },
      {
        title: 'Аппаратный звук + живая карта',
        text: 'Все 583 аудиоклипа перекодированы в GCADPCM (120 МГц AX DSP, ~0% CPU) с выводом на TV и GamePad. Релиз v46 с 4-этапной загрузкой FastAnimAsyncLoad, Safe2ndSaveRAM и исправлением старта на реальной Wii U.',
        image: './media/art/cutouts/slime-honey.webp',
      },
    ],
    gallery: [
      { src: './media/art/slime-scene.webp', caption: 'Розовые слаймы в загоне и работа вакпака' },
      { src: './media/art/gallery/slime-02.webp', caption: 'Дроны-помощники и медовые слаймы на ранчо' },
      { src: './media/art/slime-detail.webp', caption: 'Редкий золотой слайм в древних руинах' },
      { src: './media/art/gallery/slime-03.webp', caption: 'Кристальные и розовые ларго в пещере' },
      { src: './media/art/gallery/slime-05.webp', caption: 'Скоростной сбор слаймов в долине' },
    ],
    faq: [
      {
        q: 'Как включить карту на втором экране Wii U GamePad?',
        a: 'Откройте меню настроек (Options) в игре и активируйте вывод карты на GamePad. Нативная карта 854×480 рендерится по требованию (7.5–30 Гц), не ставит игру на телевизоре на паузу, а касания по экрану изолированы от вакпака и камеры.',
      },
      {
        q: 'Какие графические компромиссы сделаны ради стабильных 30 FPS?',
        a: 'Отключены тени, SSAO, Bloom, MSAA и HDR; вода работает в режиме LOW, а динамическое разрешение при нагрузке снижается до 576p с резкостью OnscreenTV-CAS (меню всегда в нативных 720p). Safe2ndSaveRAM и 4-этапная загрузка FastAnimAsyncLoad удерживают память в лимите ~849 МБ RAM на поздних сохранениях (100% ранчо, загонов и гордо сохраняется).',
      },
    ],
    developerCredit: 'Оригинальная игра: Monomi Park',
  },

  subnautica: {
    name: 'Subnautica',
    shortTitle: 'Subnautica',
    genre: 'Выживание · Океан 4546B',
    status: 'В разработке · R&D v18',
    players: '1 игрок · TV + КПК (PDA) на GamePad',
    deck: 'Экспериментальный Full-AOT порт (v18): 45 582 метода, 5 600 GX2-шейдеров и 432p→720p AMD CAS на архитектуре Wii U.',
    heroTag: 'R&D v18 · 5 600 GX2 Shaders · AMD CAS',
    dualTitle: 'Океан на ТВ. Живой терминал Alterra PDA на GamePad.',
    dualLead:
      'Wii U GamePad идеально подходит на роль наручного КПК Alterra: чертежи, инвентарь, сканер и сонар проектируются для сенсорного экрана, не перекрывая обзор глубин планеты 4546B на телевизоре.',
    tvBadge: 'TV · 432p→720p AMD CAS + UI 720p',
    gamepadBadge: 'GamePad · Сенсорный Alterra PDA (в разработке)',
    pillars: [
      {
        title: '100% Full-AOT + 5 600 шейдеров',
        text: 'Скомпилированы все 45 582 метода Assembly-CSharp, стабильный профиль памяти 554–563 МБ и нативный fmodstudio.rpl (486 экспортов) на Core 2.',
        image: './media/art/cutouts/sub-peeper.webp',
      },
      {
        title: 'Бюджет рендера в 32 МБ MEM1',
        text: 'RenderTexture уложен в ~23–29 МБ MEM1; 768×432 апскейлится до 720p через AMD CAS (sharp=0.80) поверх чёткого нативного 720p интерфейса.',
        image: './media/art/cutouts/sub-seamoth.webp',
      },
      {
        title: 'Cemu 24–30 FPS · Wii U ~10 FPS',
        text: 'В Cemu подводный мир уже играбелен; на реальной консоли оптимизируется потоковая подгрузка чанков океана.',
      },
    ],
    gallery: [
      { src: './media/art/subnautica-scene.webp', caption: 'Батискаф «Мотылёк» и сканирование фауны над рифом' },
      { src: './media/art/gallery/subnautica-05.webp', caption: 'Кабина «Мотылька» у обломков корабля «Аврора»' },
      { src: './media/art/gallery/subnautica-04.webp', caption: 'Подводная модульная база и подлодка «Циклоп»' },
      { src: './media/art/gallery/subnautica-03.webp', caption: 'Встреча со Жнецом-левиафаном в грибном лесу' },
      { src: './media/art/subnautica-detail.webp', caption: 'Биолюминесцентные глубины и Краб-кальмар' },
    ],
    faq: [
      {
        q: 'Можно ли уже пройти игру на реальной Wii U?',
        a: 'Пока нет — это R&D-сборка v18 (Title ID 0005000021000003). В Cemu игра держит 24–30 FPS, а на реальной консоли при стабильной памяти 554–563 МБ открытый океан упирается примерно в 10 FPS — сейчас оптимизируется стриминг чанков.',
      },
    ],
    developerCredit: 'Оригинальная игра: Unknown Worlds Entertainment',
  },

  acnh: {
    name: 'Animal Crossing: New Horizons',
    shortTitle: 'Animal Crossing',
    genre: 'Симулятор жизни · Остров',
    status: 'Релиз Wave W.10.5-safe · BYOA',
    players: '1 игрок · TV + Off-TV GamePad',
    deck: "Код версии 1.0.0 для Switch перекомпилирован под PowerPC в 13 модулей Cafe OS (3-ядерный Espresso SMP, 2 278 C HLE, 7 459 шейдеров GX2, 576p). Проверено на физической Wii U: 18.7–21.8 FPS.",
    heroTag: 'Static Recomp · Wave W.10.5-safe · BYOA',
    dualTitle: 'Остров на телевизоре и Off-TV Play с тачскрином на GamePad',
    dualLead:
      'В релизе Wave W.10.5-safe экран Wii U GamePad работает через аппаратный даунскейлер Latte (854×480 Off-TV Play) с калиброванной проекцией тачскрина в 1280×720 Switch, вибрацией и поддержкой Pro Controller.',
    tvBadge: 'TV · 576p',
    gamepadBadge: 'GamePad · Аппаратный Off-TV Play + тачскрин',
    pillars: [
      {
        title: 'Статическая рекомпиляция ARM64 → PPC32',
        text: 'Оригинальный код Switch v1.0.0 переведён в 13 нативных модулей .rpx/.rpl (149 716 функций) и 2 278 C HLE (0-ULP Unicorn, 5 655+ Paired-Singles SIMD) с 3-ядерным Espresso SMP. Инструментарий вынесен в switch-wiiu-recomp.',
        image: './media/art/cutouts/acnh-tomnook.webp',
      },
      {
        title: 'NVN → Latte GX2 и 7 459 шейдеров',
        text: 'Офлайн-конвертация Maxwell → R600 и прямой аппаратный вывод Direct 576p HW Scanout на GPU Latte.',
        image: './media/art/cutouts/acnh-nookphone.webp',
      },
      {
        title: 'Локальная сборка WUP и тест на Wii U',
        text: 'Пакет собирается локально из вашей копии Switch v1.0.0 через ACNH Wii U Builder 1.5.3 или Parhelio Launcher 1.5.3. На реальной Wii U: 18.70 FPS в среднем на острове (до 20.55 FPS), 21.75 FPS в палатке, 21.10 FPS на титуле, 23 MiB свободной MEM2, асинхронные сохранения (0.33–0.43 с), 582/582 .bars IMA-ADPCM и 66 793 файла в 3 пакетах WRFX v2.',
      },
    ],
    gallery: [
      { src: "./media/art/acnh-scene.webp", caption: "Праздник у здания ратуши · Официальный кадр Nintendo" },
      { src: "./media/art/gallery/acnh-q10-counter.webp", caption: "Регистрация на стойке Nook Inc." },
      { src: "./media/art/gallery/acnh-q10-camp.webp", caption: "Встреча с Томом Нуком на площади" },
      { src: "./media/art/gallery/acnh-02.webp", caption: "Рыбалка на берегу реки · Официальный кадр Nintendo" },
      { src: "./media/art/gallery/acnh-q10-dock.webp", caption: "Прибытие на причал у аэропорта" },
      { src: "./media/art/gallery/acnh-q10-villager.webp", caption: "Разговор с жительницей острова" },
    ],
    faq: [
      { q: "Как устроен порт и как его собрать?", a: "Код версии 1.0.0 для Switch статически перекомпилирован под PowerPC (13 модулей Cafe OS, 3-ядерный Espresso SMP, 2 278 нативных C HLE и 7 459 шейдеров GX2). Сборка пакета WUP выполняется локально из вашей легальной копии Switch v1.0.0 с помощью ACNH Wii U Builder 1.5.3 или Parhelio Launcher 1.5.3. Инструментарий рекомпиляции вынесен в отдельный репозиторий switch-wiiu-recomp." },
    ],
    developerCredit: 'Оригинальная игра: Nintendo EPD',
  },
};

export const appNotes: Record<string, string> = {
  epidaurus: 'Нативный медиаплеер для Apple Silicon: VVC/H.266, HDR/Dolby Vision (включая Profile 5 через Metal), 16-объектный TrueHD Atmos и торрент-стриминг.',
  kraken: 'Прозрачное сжатие файлов в фоне и Sunburst-карта диска на Mac: Open Core (Apache-2.0 / BSD kext build 13) и проприетарный GUI Kraken.app.',
};

export interface PortUpdate {
  slug: string;
  game?: keyof typeof stories;
  href?: string;
  subjectLabel?: string;
  kind: string;
  tag: string;
  date: string;
  title: string;
  summary: string;
  intro: string;
  heroImage: string;
  sections: { heading: string; body: string }[];
  changelog?: string[];
}

export const updates: PortUpdate[] = [
  {
    slug: 'slime-rancher-v46',
    game: 'slime',
    kind: 'Релиз v46 · v1.5.3',
    tag: 'РЕЛИЗ',
    date: '2026-12-21',
    title: 'Slime Rancher v46 и Parhelio Launcher 1.5.3 — фикс NaN-зависания на старте и логотипа загрузки',
    summary: 'Обновление Slime Rancher v46 устраняет периодическое бесконечное зависание после логотипа Monomi Park на реальной Wii U (0/0 = NaN в CompanyLogoScene) и возвращает логотип Slime Rancher на экран загрузки; Parhelio Launcher и все 4 автономных сборщика обновлены до v1.5.3.',
    intro:
      'Вышло обновление Slime Rancher v46 (выходной WUP-пакет: 962 473 700 Б / 917.9 МиБ, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94) вместе с релизом Parhelio Launcher 1.5.3 и всех четырёх автономных сборщиков Wii U 1.5.3.',
    heroImage: './media/art/slime-scene.webp',
    sections: [
      {
        heading: 'Исправление NaN-зависания после логотипа Monomi Park на реальной Wii U',
        body: 'В сборке v45 на физической консоли Wii U после показа логотипа Monomi Park иногда возникало бесконечное зависание: нулевое время ожидания splashFadeInWaitTime = 0.0f при первом кадре с Time.deltaTime == 0 приводило к делению 0/0 = NaN в состоянии State 5 метода CompanyLogoScene::Update(), из-за чего логика перехода застревала навсегда. В v46 условие перехода защищено от нулевого деления и NaN.',
      },
      {
        heading: 'Возвращение логотипа «Slime Rancher» на экране загрузки и релиз v1.5.3',
        body: 'Ранее синхронная загрузка MainMenu в StandaloneStart начиналась до того, как кадр с логотипом успевал пройти через буфер вывода, из-за чего на экране загрузки пропадал логотип «Slime Rancher». В v46 StandaloneStart выдерживает 3 кадра с VSync-синхронизацией перед запуском синхронной загрузки MainMenu. Parhelio Launcher и все 4 автономных сборщика (ACNH, Minecraft, Buckshot Roulette и Slime Rancher) обновлены до версии 1.5.3 с контрольными суммами и метаданными Slime Rancher v46 при полном сохранении всех исправлений v1.5.2.',
      },
    ],
    changelog: [
      'Slime Rancher v46 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip: 962 473 700 Б / 917.9 МиБ, SHA-256 689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94)',
      'Исправлено периодическое бесконечное зависание после логотипа Monomi Park на реальной Wii U (splashFadeInWaitTime = 0.0f вызывал 0/0 = NaN в CompanyLogoScene::Update() State 5 при Time.deltaTime == 0)',
      'Исправлено исчезновение логотипа «Slime Rancher» на экране загрузки — StandaloneStart теперь ждёт 3 VSync-кадра перед синхронной загрузкой MainMenu',
      'Parhelio Launcher 1.5.3 и все 4 автономных сборщика 1.5.3 (macOS arm64.dmg, Windows x64.exe, Linux x64.AppImage и x64.deb) обновлены под Slime Rancher v46 с сохранением всех исправлений v1.5.2',
    ],
  },
  {
    slug: 'acnh-wave-q10-5',
    game: 'acnh',
    kind: 'Релиз Wave W.10.5-safe',
    tag: 'РЕЛИЗ',
    date: '2026-12-18',
    title: 'Animal Crossing — релиз Wave W.10.5-safe: 18.7–21.8 FPS на реальной Wii U',
    summary: 'Релиз Wave W.10.5-safe для локальной сборки (BYOA): 13 модулей Cafe OS, 2 278 C HLE, 7 459 шейдеров GX2 (576p), фиксы стабильности пролога/аудио и 18.7–21.8 FPS на реальной Wii U.',
    intro:
      'Вышла ревизия Animal Crossing: New Horizons Wave W.10.5-safe для локальной сборки из вашей копии Switch v1.0.0 (через ACNH Wii U Builder 1.5.3 или Parhelio Launcher 1.5.3): ядро W.9 + W.10.2-safe + W.10.3-safe дополнено исправлениями SMP-гонок в прологе, SaveMgr и аудио (W.10.4-safe) и работает на реальной Wii U в 18.7–21.8 FPS.',
    heroImage: './media/art/gallery/acnh-q10-camp.webp',
    sections: [
      {
        heading: 'Производительность на реальной Wii U, 13 модулей Cafe OS и 2 278 C HLE',
        body: 'На физической Wii U зафиксированы средние 18.70 FPS на открытом острове (до 20.55 FPS), 21.75 FPS в палатке и помещениях и 21.10 FPS на титульном экране при 23 MiB свободной MEM2. Код Switch v1.0.0 статически перекомпилирован в 13 модулей Cafe OS (149 716 функций) с 3-ядерным Espresso SMP и 2 278 уникальными нативными C HLE (верификация 0-ULP в Unicorn, 5 655+ инструкций Paired-Singles SIMD). Универсальный инструментарий рекомпиляции вынесен в отдельный репозиторий switch-wiiu-recomp.',
      },
      {
        heading: '7 459 шейдеров GX2, 576p, звук и 3 пакета WRFX v2',
        body: 'Для GPU Latte скомпилированы 7 459 шейдеров GX2 с прямым аппаратным выводом Direct 576p HW Scanout. Асинхронные сохранения занимают 0.33–0.43 с, все 582/582 аудиоархивов .bars переведены на аппаратный IMA-ADPCM (stale=0), а 66 793 файла RomFS упакованы в 3 пакета WRFX v2 (3 352.8 MiB).',
      },
    ],
    changelog: [
      'Релиз Wave W.10.5-safe для локальной сборки WUP (BYOA): ядро W.9 + W.10.2-safe + W.10.3-safe + W.10.4-safe (устранены гонки PostGSys/AcnhAudBgC2 и SaveMgr в прологе, атомарный eui::Calc join, глушение AX и запись crash-лога при сбое)',
      'На реальной Wii U: 18.70 FPS на острове (до 20.55 FPS), 21.75 FPS в палатке, 21.10 FPS на титульном экране, 23 MiB свободной MEM2',
      '13 модулей Cafe OS (149 716 функций), 3-ядерный SMP, 2 278 уникальных C HLE (0-ULP Unicorn, 5 655+ Paired-Singles SIMD); инструментарий вынесен в switch-wiiu-recomp',
      '7 459 шейдеров GX2, Direct 576p HW Scanout; сохранения 0.33–0.43 с, 582/582 .bars IMA-ADPCM (stale=0), 66 793 файла в 3 WRFX v2 (3 352.8 MiB)',
    ],
  },
  {
    slug: 'asiwin-m2-m4-bringup',
    href: '#asiwin',
    subjectLabel: 'AsiWin',
    kind: 'Wave 11–13 · M4 / M2',
    tag: 'ASIWIN',
    date: '2026-12-16',
    title: 'AsiWin (Wave 11–13) — нативная Windows 11 ARM64 на M4 и M2: 3D GPU, NPU, EL2-защита и FEAT_NV2',
    summary: 'Состояние репозитория от 16 декабря (f107c09): нативная Windows 11 ARM64 на Apple M4 (Mac16,13 / T8132) и M2 (Mac14,2 / T8112) с холодным стартом UEFI за 14.5 с и 0 ошибками в Диспетчере устройств, 3D-графика AppleAgxWddm, NPU 38 TOPS, EL2-изоляция и live-загрузка FEAT_NV2. Исходный код под MIT без готового установщика.',
    intro:
      'По состоянию на 16 декабря 2026 года (коммит f107c09) стек AsiWin подтверждён в живой bare-metal загрузке нативной Windows 11 ARM64 на Apple M4 (Mac16,13 / T8132) и Apple M2 (Mac14,2 / T8112): тихая RELEASE-сборка UEFI проходит холодный старт за 14.5 с, а система завершает загрузку с 0 ошибками в Диспетчере устройств. Проект публикуется как открытый исходный код под лицензией MIT без готового установщика для скачивания.',
    heroImage: './media/apps/asiwin-hero.webp',
    sections: [
      {
        heading: 'Wave 11 на M4: 3D-графика AppleAgxWddm, NPU и периферия',
        body: 'В рамках Wave 11 на физическом Apple M4 (Mac16,13 / T8132) доведён графический и периферийный стек. 3D-драйвер AppleAgxWddm 0.1.895.14 работает вместе с Vulkan 1.4 Honeykrisp, нативными слоями AuroraD3D11 и AuroraD3D12 (ARM64X), DirectScanout/MPO3, в 66× более быстрой отправкой команд на GPU и настройкой VRAM под Pure-UMA. Подключены MCDM-драйвер нейропроцессора AppleAne 2.0.7.2 (38 TOPS), живая полноцветная HD/12MP камера (AppleIsp 1.0.0.22), запись с 3-микрофонного массива AOP (AppleAudio 1.0.0.33), подсветка клавиатуры FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), а также управление частотами CPPC v3 и чистое отключение питания через PMU (ApplePower 1.0.0.27).',
      },
      {
        heading: 'Wave 12–13: EL2-безопасность и вложенная виртуализация FEAT_NV2',
        body: 'Wave 12 усиливает изоляцию на уровне гипервизора EL2: LBA-фаервол ANS2 аппаратно отделяет разделы macOS APFS, Recovery и GPT от гостевой Windows, добавлены 64 MiB AEAD Vault, блокировка DART DMA и 16 KiB W^X, программный fTPM 2.0 с Secure Boot и аутентифицированным NVRAM, чёрный ящик RAMOOPS и откат A/B с проверкой подписей Ed25519. В Wave 13 на реальном Apple M4 выполнена живая загрузка движка вложенной виртуализации FEAT_NV2 для работы Hyper-V и WSL2.',
      },
      {
        heading: 'Открытый репозиторий MIT и оставшиеся ограничения',
        body: 'Готового установщика для скачивания пока нет — на текущем этапе доступна только кодовая база с открытым исходным кодом под лицензией MIT в репозитории github.com/Nikita56792/asiwin. Среди открытых задач остаются официальная WHQL-подпись драйверов (необходимая для античитов и HVCI), вывод изображения через внешний DisplayPort / USB4, а также аппаратный bring-up семейств Apple M4 Max/Pro и M3.',
      },
    ],
    changelog: [
      'Ревизия от 16 декабря (f107c09): живая bare-metal Windows 11 ARM64 на Apple M4 (Mac16,13 / T8132) и M2 (Mac14,2 / T8112) — холодный старт тихой RELEASE-сборки UEFI за 14.5 с, 0 ошибок в Диспетчере устройств',
      'Wave 11 (GPU и NPU на M4): 3D AppleAgxWddm 0.1.895.14, Vulkan 1.4 Honeykrisp, нативные AuroraD3D11 и AuroraD3D12 ARM64X, DirectScanout/MPO3, 66× ускорение GPU submit, настройка VRAM Pure-UMA, MCDM NPU AppleAne 2.0.7.2 (38 TOPS)',
      'Wave 11 (периферия и питание): полноцветная HD/12MP камера AppleIsp 1.0.0.22, 3-микрофонный захват AOP AppleAudio 1.0.0.33, подсветка клавиатуры FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), CPPC v3 и чистое выключение PMU (ApplePower 1.0.0.27)',
      'Wave 12 (EL2-защита): ANS2 LBA-фаервол для изоляции macOS APFS/Recovery/GPT, 64 MiB AEAD Vault, DART DMA lockdown и 16 KiB W^X, fTPM 2.0 + Secure Boot + Auth NVRAM, RAMOOPS blackbox и A/B-откат Ed25519',
      'Wave 13 и статус: живая загрузка движка FEAT_NV2 на M4 для Hyper-V/WSL2; готового установщика нет — только открытый MIT-репозиторий github.com/Nikita56792/asiwin; в работе WHQL-подпись (античиты/HVCI), внешний DP/USB4, bring-up M4 Max/Pro и M3',
    ],
  },
  {
    slug: 'kraken-epidaurus-m4-benchmarks',
    href: '#apps/kraken',
    subjectLabel: 'Kraken & Epidaurus',
    kind: 'Приложения Mac',
    tag: 'РЕЛИЗ',
    date: '2026-12-10',
    title: 'Kraken 0.4.0 Open Core и Epidaurus 0.2.0 — kext build 13 (BSD), замеры на M4 Max и 0 GPL',
    summary: 'Обновление Kraken v0.4.0 Open Core (17 декабря): ядро Apache-2.0, 100% BSD драйвер KrakenFS.kext build 13 (0 APSL/libfuse), пермиссивный стек с libjxl 0.13.0 (0 GPL/LGPL), проприетарный Kraken.app и 303 теста; Epidaurus v0.2.0 — 473.8 fps в 4K HEVC, 418.1 fps в 4K AV1 и 167 fps в 4K60 VVC.',
    intro:
      'Оба нативных приложения Parhelio для Apple Silicon получили декабрьские обновления, перевод Kraken 0.4.0 на модель Open Core (17 декабря) и полный цикл аппаратных замеров на MacBook Pro с M4 Max.',
    heroImage: './media/apps/kraken-disk-map.png',
    sections: [
      {
        heading: 'Kraken 0.4.0 Open Core: kext build 13 (100% BSD), 0 GPL и 6.7 ГБ/с',
        body: 'В сборке от 17 декабря установщик Kraken-0.4.0.pkg (10.2 МБ / 10 743 471 Б, minos 14.0 для kraken, kraken-nfs и Kraken.app, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4) переведён на модель Open Core: ядро kraken-core, CLI kraken, kraken-nfs, бенчмарки и документация открыты под Apache-2.0, драйвер KrakenFS.kext build 13 + mount_krakenfs стал на 100% BSD (BSD-3-Clause / BSD-2-Clause с чистой реализацией fuse_locking.c и fuse_nodehash.{h,c} поверх публичных KPI macOS, 0 APSL-2.0 и 0 libfuse), а графическое приложение Kraken.app (строка меню, Disk Map, Free Up Space, Finder Service, Preferences, Setup Wizard) и установщик распространяются под проприетарной лицензией (LICENSE-COMMERCIAL.txt рядом с LICENSE, NOTICE и THIRD_PARTY_NOTICES.txt; официальные сборки бесплатны для личного использования). Сторонний стек очищен от GPL/LGPL/AGPL/APSL: сжатие JPEG → JPEG XL без потерь переведено на libjxl 0.13.0 через jxl-codec-sys (BSD-3-Clause + Google Patents Grant вместо GPL jpegxl-sys), а старый прототип fuse/ (macFUSE/LGPL) удалён. Сборка прошла 303 автоматических теста (0 сбоев), 79/79 сценариев сбоев/переполнения диска и 246/246 проверок KPI. На M4 Max однопоточное холодное чтение через kext достигает 6.4–6.7 ГБ/с (STATFS 0.08–0.17 мс), через NFS с FastUnpack (2 GiB LRU) — 3.7–4.7 ГБ/с, а APFS Fast Compress (LZBITMAP) — до 14.0 ГБ/с в многопотоке. За 85 дней непрерывной эксплуатации на рабочем томе (логи до 10 декабря на build 12) объём сжат с 469.17 до 180.73 ГБ (2.60× по 2 207 970 файлам: Office 4.41×, HEVC/ZIP 1.00–1.05×) при 0 потерянных файлов и 0 ошибках scrub на 3 928 136 чанках.',
      },
      {
        heading: 'Epidaurus 0.2.0: Dolby Vision Profile 5 на Metal, чистый LGPL FFmpeg 9.0.2 и замеры на M4 Max',
        body: 'Портативная сборка Epidaurus-0.2.0.dmg уменьшилась до 26.9 МБ (28 236 673 Б, ~18.2K LOC, 103/103 тестов PASS) за счёт чистого LGPL-3.0-or-later FFmpeg 9.0.2 (96 dylib, 0 GPL dylib). Добавлен Dolby Vision Profile 5 (IPTPQc2 → LMS → BT.2020 PQ через собственный Metal compute shader с покадровым RPU AVDOVIMetadata) наряду с профилями 8.x/7, HDR10, HDR10+ и HLG. На M4 Max плеер декодирует 4K 10-bit HEVC HDR10 на 473.8 fps, 4K 10-bit AV1 на 418.1 fps (dav1d SW 216.7 fps) и 4K60 VVC на 167 fps, держит дрейф A/V 0.0 мс, задержку CoreAudio 4 мс и перемотку ядра 1–4 мс, а 16-объектный TrueHD Atmos выводится в Apple HRTF HQ / 7.1.4 + 3D DSP (12 obj) + HTDemucs 6-stem AI (14 obj, ~7.3× реалтайм).',
      },
    ],
    changelog: [
      'Kraken-0.4.0.pkg (17 декабря, 10.2 МБ / 10 743 471 Б, minos 14.0, SHA-256 d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4): модель Open Core — ядро/CLI/NFS (Apache-2.0), KrakenFS.kext build 13 (100% BSD), проприетарный GUI Kraken.app (LICENSE-COMMERCIAL.txt, бесплатные официальные сборки для личного использования)',
      '100% пермиссивный стек (0 GPL/LGPL/AGPL/APSL): clean-room fuse_locking.c и fuse_nodehash.{h,c} поверх публичных KPI macOS (0 APSL/libfuse), libjxl 0.13.0 через jxl-codec-sys (BSD-3-Clause вместо GPL jpegxl-sys), удалён старый прототип fuse/ (macFUSE/LGPL)',
      'Верификация и M4 Max: 303 теста (0 сбоев), 79/79 сценариев сбоев/переполнения диска, 246/246 проверок KPI; kext cold read 6.4–6.7 ГБ/с (STATFS 0.08–0.17 мс), NFS + FastUnpack 2 GiB LRU 3.7–4.7 ГБ/с, APFS Fast Compress LZBITMAP до 14.0 ГБ/с',
      '85 дней эксплуатации Kraken (логи до 10 декабря на build 12): 469.17 → 180.73 ГБ (2.60×, 2 207 970 файлов, Office 4.41×, HEVC/ZIP 1.00–1.05×), 0 потерянных файлов и 0 ошибок scrub на 3 928 136 чанках',
      'Epidaurus-0.2.0.dmg (26.9 МБ / 28 236 673 Б, ~18.2K LOC, 103/103 тестов, FFmpeg 9.0.2 LGPL с 0 GPL dylib): Dolby Vision Profile 5 (Metal IPTPQc2), 4K HEVC 473.8 fps, 4K AV1 418.1 fps (dav1d 216.7 fps), 4K60 VVC 167 fps, 0.0 мс A/V drift, 4 мс CoreAudio, 1–4 мс core seek, 16-obj Atmos + HTDemucs (~7.3×)',
    ],
  },
  {
    slug: 'buckshot-build127-release',
    game: 'buckshot',
    kind: 'Релиз Build 127',
    tag: 'РЕЛИЗ',
    date: '2026-12-07',
    title: 'Buckshot Roulette — Build 127 (v55): динамик Wii Remote, вибрация и оптимизация скиннинга',
    summary: 'Релиз Build 127 (v55, 472 проверенных файла) добавил нативный динамик Wii Remote (3 кГц ADPCM), 3-уровневую вибрацию VPAD/WPAD, быстрый скиннинг на Espresso и приватность Лупы в локальной дуэли 1v1.',
    intro:
      'Вышел релиз Buckshot Roulette Build 127 / title_version 55 для локальной сборки в форматы Aroma .wuhb и WUP Installer из вашей ПК-копии игры (472 верифицированных файла, исполняемый game.rpx — 4 156 605 Б / 3.96 MiB).',
    heroImage: './media/art/buckshot-scene.webp',
    sections: [
      {
        heading: 'Динамик Wii Remote, 3-уровневая вибрация и точный IR',
        body: 'Реализован нативный вывод звука в динамик Wii Remote (wii_remote_speaker.h): 3 кГц 4-bit Yamaha ADPCM кодируется через WENCGetEncodeData на Core 2 параллельно с 327 потоками IMA-ADPCM (128.7 МБ). Добавлена адресная 3-уровневая вибрация VPAD и WPAD с раздельными профилями BlankShot, LiveShot и PlayerHit; переключатель VIBRATION добавлен во все 17 языковых файлов .loc (247 ключей). Мёртвая зона IR-указателя Wii Remote сужена до 1.2 px для более точного прицеливания по предметам.',
      },
      {
        heading: 'Скиннинг за 0.00 мс, повторное использование VBO и дуэль на двух экранах',
        body: 'CPU-скиннинг на Espresso переведён на версионирование трансформ Node::localTransformVersion_: статичные руки больше не пересчитываются (0.00 мс), а проход DRC переиспользует уже готовый VBO телевизора. В локальном мультиплеере на TV и GamePad исправлена приватность Лупы (inspecting_shell_fp скрывает патрон от соперника); в планах также пошаговый режим на 4 игроков на одной консоли.',
      },
    ],
    changelog: [
      'Build 127 / v55: game.rpx 4 156 605 Б (3.96 MiB), выходные форматы Aroma .wuhb (~303 МБ) и WUP Installer (~313 МБ), 472 проверенных файла',
      'Нативный динамик Wii Remote (wii_remote_speaker.h, 3 кГц 4-bit Yamaha ADPCM через WENCGetEncodeData на Core 2) + 327 потоков IMA-ADPCM (128.7 МБ)',
      '3-уровневая вибрация VPAD/WPAD (BlankShot / LiveShot / PlayerHit), опция VIBRATION во всех 17 .loc (247 ключей) и мёртвая зона IR 1.2 px',
      'Node::localTransformVersion_ (0.00 мс на статичных руках), переиспользование VBO TV→DRC, приватность Лупы (inspecting_shell_fp) и план пошагового режима на 4 игроков',
    ],
  },
  {
    slug: 'slime-rancher-v45',
    game: 'slime',
    kind: 'Релиз v45',
    tag: 'РЕЛИЗ',
    date: '2026-12-07',
    title: 'Slime Rancher — сборка v45: Safe2ndSaveRAM, OnscreenTV-CAS и карта 854×480',
    summary: 'Сборка v45 (50 736 AOT-методов, 4 184 шейдера GX2) ускорила загрузку, устранила искусственный Boehm-слаб через Safe2ndSaveRAM и перевела карту GamePad в нативные 854×480.',
    intro:
      'Вышла декабрьская сборка Slime Rancher v45 для локальной упаковки в формат WUP Installer из вашей ПК-копии v1.2.2 (22 файла .app, 57 записей FST, полная криптопроверка AES/TMD/H0–H3/FST PASS) со звуковым сопровождением меню meta/bootSound.btsnd (2.91 МБ).',
    heroImage: './media/art/slime-scene.webp',
    sections: [
      {
        heading: '50 736 Full-AOT, 4 184 шейдера и ревизия мира level3',
        body: 'Сборка содержит 50 736 / 50 736 Full-AOT методов Assembly-CSharp (всего 54 343 метода в 4 игровых DLL) и 4 184 нативных GX2-шейдера (3 169 PS + 1 015 VS, включая 704-байтный Luma CAS). Пересобранный батчинг сцены level3 сократил число вызовов с 26 280 до 2 988 (-23 292 draw calls и -106 570 мёртвых объектов), исправлен LOD0 для Руин и Хранилищ, а окклюзия WPVS отсекает 31.5% геометрии. Аудио переведено на 3-уровневую отложенную загрузку (97 + 439 + 47 клипов).',
      },
      {
        heading: 'FastAnimAsyncLoad v45, Safe2ndSaveRAM, карта 854×480 и честный статус',
        body: 'Четырёхэтапный загрузчик FastAnimAsyncLoad v45 и режим Safe2ndSaveRAM убирают искусственный резервный слаб Boehm, освобождая память для повторных загрузок сохранений. На телевизоре работает OnscreenTV-CAS (WiiUCasPresentBlit), а на GamePad — нативная сенсорная карта DRC MapUI 854×480 с адаптивной частотой 7.5–30 Гц. В тяжёлых сценах на реальной Wii U всё ещё встречаются просадки до 20–26 FPS и редкие пропуски текстур; в планах — перевод порта с базы ПК v1.2.2 на v1.3.0.',
      },
    ],
    changelog: [
      'Сборка v45 в формате WUP Installer (~918 МБ на выходе, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2.91 МБ)',
      '50 736 / 50 736 Full-AOT Assembly-CSharp (54 343 в 4 DLL), 4 184 GX2-шейдера (3 169 PS + 1 015 VS, 704 B Luma CAS)',
      'level3: 26 280 → 2 988 батчей (-23 292 draw calls, -106 570 мёртвых объектов), фикс LOD0 Ruins/Vaults, WPVS 31.5%, 3-tier deferred audio (97 + 439 + 47)',
      '4-этапный FastAnimAsyncLoad v45, Safe2ndSaveRAM (без искусственного Boehm-слаба), OnscreenTV-CAS (WiiUCasPresentBlit), DRC MapUI 854×480 (7.5–30 Гц); в планах апгрейд PC 1.2.2 → 1.3.0',
    ],
  },
  {
    slug: 'minecraft-dec7-dualscreen',
    game: 'minecraft',
    kind: 'Релиз v688',
    tag: 'РЕЛИЗ',
    date: '2026-12-07',
    title: 'Minecraft: Wii U Edition — декабрьская сборка v688: SeparateGamePad по умолчанию и фоновый DLC',
    summary: 'Обновление v688 включает SeparateGamePad по умолчанию для новых профилей, бесшовный вход P2 даже из Off-TV и асинхронную фоновую предзагрузку DLC.',
    intro:
      'Вышла декабрьская сборка C++-реконструкции Minecraft: Wii U Edition v688 (Minecraft.Client.rpx — 8.95 МБ / 9 380 635 Б, собран из 3 753 .cpp, 3 873 .hpp и 143 .h компилятором RedHills Clang 19 + LLVM 22 + WUT) с локальной упаковкой в форматы Aroma .wuhb и WUP Installer из вашей копии игры.',
    heroImage: './media/art/minecraft-scene.webp',
    sections: [
      {
        heading: 'SeparateGamePad по умолчанию и бесшовный вход P2 из Off-TV',
        body: 'Для всех новых профилей режим двух независимых экранов SeparateGamePad теперь активируется сразу по умолчанию (биты 17/6 в GameSettings.cpp). Второй игрок может подключиться в любой момент без перезапуска мира — даже если сессия начиналась в режиме Off-TV Play: функции IsDrcPreventingSplitscreen() и ShowGamePadMirrorWhileJoining() корректно переводят GamePad в самостоятельный экран.',
      },
      {
        heading: 'Фоновая предзагрузка DLC, 1080p CAS и квота сохранений 512 МБ',
        body: 'Монтирование установленных наборов контента вынесено в фоновый поток CStorage::MountInstalledDLC_thread() с асинхронным чтением блоками по 64 КБ (до 16 MiB), что ускоряет старт и устраняет паузы в меню. На телевизоре сохраняется фирменный апскейл 720p→1080p AMD CAS (sharpness=0.38), а подсистема nn::save использует квоту 512 МБ (рабочий лимит 480 МБ, до 99 миров).',
      },
    ],
    changelog: [
      'Minecraft.Client.rpx (8.95 МБ / 9 380 635 Б, 3 753 .cpp, 3 873 .hpp, 143 .h, RedHills Clang 19 + LLVM 22 + WUT)',
      'Выходные форматы локальной сборки: Aroma .wuhb и WUP Installer (из вашей копии игры v688)',
      'SeparateGamePad по умолчанию для новых профилей (GameSettings.cpp bit 17/6) и бесшовный вход P2 из Off-TV (IsDrcPreventingSplitscreen / ShowGamePadMirrorWhileJoining)',
      'Асинхронная предзагрузка DLC в CStorage::MountInstalledDLC_thread() (чанки 64 КБ до 16 MiB), 1080p AMD CAS (0.38) и nn::save 512 МБ (лимит 480 МБ, до 99 миров)',
    ],
  },
];

export function formatDate(date: string, locale = 'ru') {
  return new Intl.DateTimeFormat(locale, {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(new Date(date));
}
