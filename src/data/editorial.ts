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
    status: 'Релиз .wuhb + WUP',
    players: '2 игрока · TV + GamePad',
    deck: 'C++-реконструкция v688 с двухэкранным кооперативом без split-screen, апскейлом 1080p AMD FidelityFX CAS и раздельным аудио на TV и GamePad.',
    heroTag: 'DualScreen Co-op · 1080p CAS · .wuhb + WUP',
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
        title: 'Два формата: .wuhb и WUP',
        text: 'Запускайте напрямую с SD-карты под Aroma (.wuhb, 1.41 ГБ) или установите в системное меню NAND/USB через WUP Installer GX2 (1.44 ГБ).',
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
        q: 'Чем отличаются версии .wuhb (Aroma) и WUP Installer (.zip)?',
        a: 'Файл Minecraft.WiiU.wuhb (1.41 ГБ) копируется в sd:/wiiu/apps/ и запускается сразу из меню Wii U под средой Aroma без установки. Архив Minecraft_WiiU-WUP.zip (1.44 ГБ, Title ID 00050000101D7500 v688) распаковывается в sd:/install/Minecraft_WiiU/ и устанавливается через WUP Installer GX2 в память NAND/USB для максимальной скорости загрузки и нативного nn::save.',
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
    developerCredit: 'Оригинальная игра: Mojang / 4J Studios · C++ DualScreenUI & CAS: Parhelio / Nikita56792',
  },

  buckshot: {
    name: 'Buckshot Roulette',
    shortTitle: 'Buckshot Roulette',
    genre: 'Хоррор · Дуэль 1v1',
    status: 'Релиз .wuhb + WUP',
    players: '1–2 игрока · TV ↔ GamePad',
    deck: 'Нативный C++20/PowerPC порт Build 127 (v55) с 28 шейдерами GX2, апскейлом 720p→1080p AMD CAS, звуком AX IMA-ADPCM, вибрацией VPAD/WPAD, динамиком Wii Remote и локальной дуэлью 1v1 на двух экранах.',
    heroTag: 'Build 127 v55 · C++20 / GX2 · .wuhb + WUP',
    dualTitle: 'Две стороны стола. Скрытый экран GamePad.',
    dualLead:
      'В локальной дуэли на одной Wii U каждый игрок видит стол со своей стороны: Игрок 1 на 1080p-телевизоре (AMD CAS), Игрок 2 — на экране GamePad (854×480) со скрытым просмотром патрона Лупой, сенсорным выбором, адресной вибрацией VPAD/WPAD и персональным звуком.',
    tvBadge: 'Игрок 1 · TV 720p→1080p CAS + звук TVOnly',
    gamepadBadge: 'Игрок 2 · GamePad 480p + тачскрин + звук DRCOnly',
    pillars: [
      {
        title: 'Собственный C++20 рантайм',
        text: 'Без движка Godot на консоли: GDScript транслирован в C++20-корутины, 28 нативных шейдеров CafeGLSL и бинарные OBPK-пакеты (game.rpx 4.16 МБ).',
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
        q: 'Какой формат скачать — .wuhb или WUP Installer (.zip)?',
        a: 'Для быстрого запуска под Aroma скачайте BuckshotRoulette.wuhb (303 МБ) и положите в sd:/wiiu/apps/ (сохранения в SD:/save/openbr/). Для установки иконкой в Wii U Menu скачайте BuckshotRoulette_WiiU-WUP.zip (313 МБ, Title ID 000500001337B001, Region Free), распакуйте в sd:/install/BuckshotRoulette_WiiU/ и установите через WUP Installer GX2 или NUSspli.',
      },
      {
        q: 'Чем порт Build 127 отличается от ПК-версии?',
        a: 'Помимо полной одиночной кампании против Дилера и всех 17 языков добавлен эксклюзивный локальный PvP 1v1 на одной консоли (TV = P1, GamePad = P2 с раздельными ракурсами, приватным просмотром патрона Лупой, адресной вибрацией VPAD/WPAD и разведённым звуком). Через SD:/openbr_render.cfg можно переключать рендер 720p+CAS / 1080p / auto.',
      },
      {
        q: 'Какие контроллеры поддерживаются?',
        a: 'Wii U GamePad (стики, кнопки, вибрация VPAD и тачскрин с фильтрацией дрожания 2.5 px), Wii U Pro Controller, Classic Controller и Wii Remote (+ Nunchuk, IR-указатель с фильтрацией 1.2 px, динамик Wii Remote 3 кГц ADPCM и вибрация WPAD).',
      },
    ],
    developerCredit: 'Оригинальная игра: Mike Klubnika / CRITICAL REFLEX · Нативный C++20 порт Wii U: Parhelio / Nikita56792',
  },

  slime: {
    name: 'Slime Rancher',
    shortTitle: 'Slime Rancher',
    genre: 'Приключение · Ранчо',
    status: 'Релиз v45 (WUP)',
    players: '1 игрок · TV + карта на GamePad',
    deck: 'Порт PC Slime Rancher v1.2.2 на консольный Unity 5.6.5p4: 100% Full-AOT (50 736 методов), 4 184 GX2-шейдера, Core 2 SIMD, WPVS-окклюзия, OnscreenTV-CAS и живая сенсорная карта 854×480 на GamePad.',
    heroTag: 'Build v45 NoLog · Full-AOT RPX · WUP (918 МБ)',
    dualTitle: 'Ранчо на телевизоре, интерактивная карта на GamePad',
    dualLead:
      'Пока телевизор выводит Далёкое-Далёкое Запределье с динамическим разрешением и OnscreenTV-CAS, на Wii U GamePad работает независимая нативная сенсорная карта MapUI 854×480 без паузы геймплея — касания изолированы от вакпака.',
    tvBadge: 'TV · DRS 720p→576p + OnscreenTV-CAS @ 30 FPS',
    gamepadBadge: 'GamePad · Живая карта MapUI 854×480 (7.5–30 Гц) + звук AX',
    pillars: [
      {
        title: '100% Full-AOT + Core 2 SIMD',
        text: 'Скомпилировано 50 736 / 50 736 методов C# в .rpl; нативный плагин slime_wiiu_nolog.rpl считает куллинг 512 акторов SIMD-инструкциями PowerPC на Core 2.',
        image: './media/art/cutouts/slime-pink.webp',
      },
      {
        title: 'Глубокая оптимизация GPU Latte',
        text: 'Мир сжат с 26 280 до 2 988 батчей (-23 292 draw calls, -106 570 мёртвых объектов), 4 184 шейдера GX2 (3 169 PS + 1 015 VS), Dual-Volume WPVS (31.5%), Float16 VBO и восстановлен Early-Z.',
        image: './media/art/cutouts/slime-tabby.webp',
      },
      {
        title: 'Аппаратный звук + живая карта',
        text: 'Все 583 аудиоклипа перекодированы в GCADPCM (120 МГц AX DSP, ~0% CPU) с выводом на TV и GamePad. Релиз v45 NoLog с 4-этапной загрузкой FastAnimAsyncLoad v45 и Safe2ndSaveRAM.',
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
        q: 'Почему только WUP Installer и нет файла .wuhb?',
        a: 'Порт использует консольный движок Unity-master.rpx с 13 динамическими модулями .rpl и системным хранилищем сохранений /$SAVE, поэтому собирается только как полноценный WUP-тайтл (Title ID 0005000021000002, Region Free). Распакуйте архив в sd:/install/SlimeRancher_WiiU_NoLog/ и установите через WUP Installer GX2 или NUSspli (требуется CFW с sigpatches).',
      },
      {
        q: 'Как включить карту на втором экране Wii U GamePad?',
        a: 'Откройте меню настроек (Options) в игре и активируйте вывод карты на GamePad. Нативная карта 854×480 рендерится по требованию (7.5–30 Гц), не ставит игру на телевизоре на паузу, а касания по экрану изолированы от вакпака и камеры.',
      },
      {
        q: 'Какие графические компромиссы сделаны ради стабильных 30 FPS?',
        a: 'Отключены тени, SSAO, Bloom, MSAA и HDR; вода работает в режиме LOW, а динамическое разрешение при нагрузке снижается до 576p с резкостью OnscreenTV-CAS (меню всегда в нативных 720p). Safe2ndSaveRAM и 4-этапная загрузка FastAnimAsyncLoad v45 удерживают память в лимите ~849 МБ RAM на поздних сохранениях (100% ранчо, загонов и гордо сохраняется).',
      },
    ],
    developerCredit: 'Оригинальная игра: Monomi Park · Full-AOT Unity → Wii U GX2 порт: Parhelio / Nikita56792',
  },

  subnautica: {
    name: 'Subnautica',
    shortTitle: 'Subnautica',
    genre: 'Выживание · Океан 4546B',
    status: 'В разработке · R&D v18',
    players: '1 игрок · TV + КПК (PDA) на GamePad',
    deck: 'Экспериментальный Full-AOT порт-адаптер (v18): 45 582 метода, 5 600 GX2-шейдеров, Single-RT WBOIT и 432p→720p AMD CAS на архитектуре Wii U.',
    heroTag: 'R&D v18 · 5 600 GX2 Shaders · WBOIT + CAS',
    dualTitle: 'Океан на ТВ. Живой терминал Alterra PDA на GamePad.',
    dualLead:
      'Wii U GamePad идеально подходит на роль наручного КПК Alterra: чертежи, инвентарь, сканер и сонар проектируются для сенсорного экрана, не перекрывая обзор глубин планеты 4546B на телевизоре.',
    tvBadge: 'TV · 432p→720p AMD CAS + Single-RT WBOIT + 720p HUD',
    gamepadBadge: 'GamePad · Сенсорный Alterra PDA (в разработке)',
    pillars: [
      {
        title: '100% Full-AOT + 5 600 шейдеров',
        text: 'Скомпилированы все 45 582 метода Assembly-CSharp, стабильный профиль памяти 554–563 МБ и нативный fmodstudio.rpl (486 экспортов) на Core 2.',
        image: './media/art/cutouts/sub-peeper.webp',
      },
      {
        title: 'Single-RT WBOIT в 32 МБ MEM1',
        text: 'RenderTexture уложен в ~23–29 МБ MEM1; 768×432 апскейлится до 720p через AMD CAS (sharp=0.80) поверх чёткого нативного 720p интерфейса.',
        image: './media/art/cutouts/sub-seamoth.webp',
      },
      {
        title: 'Cemu 24–30 FPS · Wii U ~10 FPS',
        text: 'В Cemu подводный мир уже играбелен; на реальной консоли оптимизируется потоковая подгрузка чанков и прорабатывается формат чистого адаптера.',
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
      {
        q: 'Почему рассматривается формат адаптера?',
        a: 'Полный WUP-пакет занимает 9.2 ГБ, поэтому рассматривается выпуск в виде чистого инструмента-адаптера поверх легальной ПК-копии Subnautica.',
      },
    ],
    developerCredit: 'Оригинальная игра: Unknown Worlds Entertainment · R&D v18 порт: Parhelio / Nikita56792',
  },

  acnh: {
    name: 'Animal Crossing: New Horizons',
    shortTitle: 'Animal Crossing',
    genre: 'Симулятор жизни · Остров',
    status: 'Разработка · Wave Q10.5',
    players: '1 игрок · TV + Off-TV GamePad',
    deck: "Код версии 1.0.0 для Switch перекомпилирован под PowerPC и собран в 13 модулей Cafe OS. Графический процессор Wii U использует 4 299 пар шейдеров GX2. На открытом острове дальние жители обрабатываются упрощённо, а вода сохраняет отражения неба и скал.",
    heroTag: 'Static Recomp · Wave Q10.5 · Активное тестирование',
    dualTitle: 'Остров на телевизоре и Off-TV Play с тачскрином на GamePad',
    dualLead:
      'В текущей сборке Wave Q10.5 экран Wii U GamePad работает через аппаратный даунскейлер Latte (854×480 Off-TV Play) с калиброванной проекцией тачскрина в 1280×720 Switch, 6-осевым гироскопом, вибрацией и поддержкой Pro Controller.',
    tvBadge: 'TV · 8 ступеней DRS 324–576p · Luma CAS · HUD 720p',
    gamepadBadge: 'GamePad · Аппаратный Off-TV Play + тачскрин + 6-осевой гироскоп',
    pillars: [
      {
        title: 'Статическая рекомпиляция ARM64 → PPC32',
        text: 'Оригинальный код Switch v1.0.0 переведён в 13 нативных модулей .rpx/.rpl (149 716 функций) без эмуляции — горячий модуль 1.22 МБ целиком живёт в L2 Core 1.',
        image: './media/art/cutouts/acnh-tomnook.webp',
      },
      {
        title: 'NVN → Latte GX2 и 4 299 шейдеров',
        text: 'Офлайн-конвертация Maxwell → R600 (0 ошибок), MEM1 теневая карта 768×768 D16+HiZ, 8 ступеней DRS с Luma AMD CAS и интерфейс 720p.',
        image: './media/art/cutouts/acnh-nookphone.webp',
      },
      {
        title: 'Живой остров, звук и WUP 3.6 ГБ',
        text: 'Работают загрузка сохранений, 3D-титул, площадь с Томом Нуком, аэропорт и звук AX DSP 48 кГц. Идёт активная оптимизация CPU под 24–30 FPS и тест на железе.',
      },
    ],
    gallery: [
      { src: "./media/art/acnh-scene.webp", caption: "Праздник у здания ратуши · Официальный кадр Nintendo" },
      { src: "./media/art/gallery/acnh-q10-counter.webp", caption: "Регистрация на стойке Nook Inc. · Wave Q10.5 · Cemu" },
      { src: "./media/art/gallery/acnh-q10-camp.webp", caption: "Встреча с Томом Нуком на площади · Wave Q10.5 · Cemu" },
      { src: "./media/art/gallery/acnh-02.webp", caption: "Рыбалка на берегу реки · Официальный кадр Nintendo" },
      { src: "./media/art/gallery/acnh-q10-dock.webp", caption: "Прибытие на причал у аэропорта · Wave Q10.5 · Cemu" },
      { src: "./media/art/gallery/acnh-q10-villager.webp", caption: "Разговор с жительницей острова · Wave Q10.5 · Cemu" },
    ],
    faq: [
      { q: "Как устроен порт?", a: "Код версии 1.0.0 для Switch перекомпилирован под PowerPC и собран в 13 модулей Cafe OS. Графический процессор Wii U использует 4 299 пар шейдеров GX2. На открытом острове дальние жители обрабатываются упрощённо, а вода сохраняет отражения неба и скал." },
      {
        q: 'Есть ли отдельный экран NookPhone на Wii U GamePad?',
        a: 'На текущем этапе GamePad работает в режиме аппаратного зеркалирования Off-TV Play (854×480 через даунскейлер Latte) с калиброванным тачскрином, 6-осевым гироскопом и вибрацией. Отдельный второй экран NookPhone пока не реализован.',
      },
    ],
    developerCredit: 'Оригинальная игра: Nintendo EPD · Статическая рекомпиляция Switch → Wii U: Parhelio / Nikita56792',
  },
};

export const appNotes: Record<string, string> = {
  epidaurus: 'Нативный медиаплеер для Apple Silicon: VVC/H.266, HDR/Dolby Vision, объектный Dolby Atmos и торрент-стриминг.',
  kraken: 'Прозрачное сжатие файлов в фоне и наглядная Sunburst-карта диска на Mac.',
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
    slug: 'acnh-wave-q10-5',
    game: 'acnh',
    kind: 'Разработка Wave Q10.5',
    tag: 'R&D',
    date: '2026-12-10',
    title: 'Animal Crossing — Wave Q10.5 и первый прогон на реальной Wii U (21–24 FPS)',
    summary: 'Статическая рекомпиляция v1.0.0 (acnh.rpx + 12 .rpl, 162.18 MiB, 78 C HLE, 10/10 бинарных контрактов PASS) прошла первый прогон на физической Wii U со стабильными ~21–24 FPS во всех сценах.',
    intro:
      'Сборка Wave Q10.5 для Animal Crossing: New Horizons прошла первый прогон на реальной консоли Wii U: все игровые сцены запускаются и держат около 21–24 FPS на железе при строгом соблюдении лимитов Cafe OS и всех бинарных контрактов.',
    heroImage: './media/art/gallery/acnh-q10-camp.webp',
    sections: [
      {
        heading: '13 модулей Cafe OS, 78 HLE и 10/10 бинарных контрактов',
        body: 'Рекомпилированный исполняемый образ уложен в acnh.rpx и 12 модулей .rpl общим размером 162.18 MiB — ниже потолка 164 MiB в cos.xml. Слой нативных замен вырос до 78 файлов HLE и 2 131 уникального адреса переопределения (2 074 в main + 57 в sdk). Автоматическая проверка бинарных контрактов завершилась 10/10 PASS: 0 ошибок BAD_LWARX, максимальный кадр стека — 12 784 Б.',
      },
      {
        heading: 'Графика GX2, RomFS v2 и планы после 21–24 FPS',
        body: 'Для GPU Latte подготовлены 4 299 пар шейдеров GX2 (wiiu_shaders.pak, 89 MiB, 0 ошибок компиляции). Рендер использует 8-ступенчатое динамическое разрешение 324p–576p поверх чёткого 720p HUD, упрощённую репроекцию дальних жителей npc_rigid_reproject (>12u) и сохранённые отражения неба и скал в воде (256×144). 66 793 файла RomFS упакованы в 3 архива WRFX v2 (~3.43 GiB). На реальной Wii U сейчас зафиксировано ~21–24 FPS во всех сценах; ближайшие цели — стабильные 24–30 FPS и последующий перенос на последнюю версию игры.',
      },
    ],
    changelog: [
      'acnh.rpx + 12 модулей .rpl: 162.18 MiB при лимите 164 MiB в cos.xml',
      '78 файлов C HLE / 2 131 уникальный override PC (2 074 main + 57 sdk), 10/10 бинарных контрактов PASS (0 BAD_LWARX, макс. стек 12 784 Б)',
      '4 299 пар шейдеров GX2 (wiiu_shaders.pak 89 MiB, 0 ошибок), 8 ступеней DRS (324p–576p) + 720p HUD, npc_rigid_reproject (>12u) и отражения воды 256×144',
      '66 793 файла RomFS в 3 пакетах WRFX v2 (~3.43 GiB); первый прогон на физической Wii U показал ~21–24 FPS (цель — 24–30 FPS и апгрейд до последнего обновления)',
    ],
  },
  {
    slug: 'kraken-epidaurus-m4-benchmarks',
    href: '#apps/kraken',
    subjectLabel: 'Kraken & Epidaurus',
    kind: 'Приложения Mac',
    tag: 'РЕЛИЗ',
    date: '2026-12-10',
    title: 'Kraken 0.4.0 и Epidaurus 0.2.0 — замеры на M4 Max, kext build 12 и новая иконка',
    summary: 'Kraken v0.4.0 получил kext build 12 (6.4–6.7 ГБ/с на M4 Max), новую графитово-серебряную иконку и итоги 85 дней непрерывного dogfooding, а Epidaurus v0.2.0 — 473.8 fps в 4K HEVC, 418.1 fps в 4K AV1 и 167 fps в 4K60 VVC.',
    intro:
      'Оба нативных приложения Parhelio для Apple Silicon получили декабрьские обновления и полный цикл аппаратных замеров на MacBook Pro с M4 Max.',
    heroImage: './media/apps/kraken-disk-map.png',
    sections: [
      {
        heading: 'Kraken 0.4.0: kext build 12, 85 дней dogfooding и 6.7 ГБ/с',
        body: 'Установщик Kraken-0.4.0.pkg (10.2 МБ / 10 698 936 Б) получил новую векторную графитово-серебряную иконку слоёв хранилища, boot-daemon и драйвер KrakenFS.kext build 12 (attr-reply, complete-dirs, разделяемые блокировки чтения, negative cache для xattr; STATFS 0.08–0.17 мс). На M4 Max однопоточное холодное чтение через kext достигает 6.4–6.7 ГБ/с, через NFS с FastUnpack (2 GiB LRU) — 3.7–4.7 ГБ/с, а режим Fast Compress поверх APFS (LZBITMAP) разгоняется до 14.0 ГБ/с в многопотоке. За 85 дней непрерывного dogfooding на рабочем томе объём сжат с 469.17 до 180.73 ГБ (честный коэффициент 2.60× по 2 207 970 файлам: Office 4.41×, HEVC/ZIP 1.00–1.05×) при 0 ошибках на полном scrub всех 3 928 136 чанков.',
      },
      {
        heading: 'Epidaurus 0.2.0: 4K HEVC/AV1/VVC на M4 Max и свежие кадры UI',
        body: 'Медиаплеер Epidaurus v0.2.0 (31.7 МБ, 18 174 строки кода, 103/103 Rust-теста PASS) в замерах на M4 Max декодирует 4K HEVC Main 10 со скоростью 473.8 fps и 4K AV1 10-bit на 418.1 fps через VideoToolbox, а программный VVdeC выдаёт 167 fps в 4K60 VVC при живом поиске (live seek) за 55 мс. На странице приложения также опубликованы три новых кадра интерфейса — воспроизведение, плейлист и панель аудио (epidaurus-playback.webp, epidaurus-playlist.webp, epidaurus-audio.webp).',
      },
    ],
    changelog: [
      'Kraken-0.4.0.pkg (10.2 МБ / 10 698 936 Б): новая графитово-серебряная иконка и boot-daemon',
      'KrakenFS.kext build 12 на M4 Max: 6.4–6.7 ГБ/с cold read (STATFS 0.08–0.17 мс), NFS + FastUnpack 2 GiB LRU 3.7–4.7 ГБ/с, APFS Fast Compress LZBITMAP до 14.0 ГБ/с',
      '85 дней dogfooding Kraken: 469.17 → 180.73 ГБ (2.60×, 2 207 970 файлов, Office 4.41×, HEVC/ZIP 1.00–1.05×), 0 ошибок scrub на 3 928 136 чанках',
      'Epidaurus v0.2.0 (31.7 МБ, 18 174 LOC, 103/103 Rust-тестов): 4K HEVC Main 10 473.8 fps, 4K AV1 10-bit 418.1 fps, 4K60 VVC 167 fps, live seek 55 мс и 3 новых кадра галереи UI',
    ],
  },
  {
    slug: 'asiwin-m2-m4-bringup',
    href: '#asiwin',
    subjectLabel: 'AsiWin',
    kind: 'Релиз 1.0.0-dev.1',
    tag: 'ASIWIN',
    date: '2026-12-09',
    title: 'AsiWin 1.0.0-dev.1 — нативная загрузка Windows 11 ARM64 на M2 и старт M4',
    summary: 'Вышел публичный AsiWin Installer 1.0.0-dev.1 (3.95 MiB) и портал asiwin.parhelio.ru; на физическом MacBook Air M2 подтверждён 8-ядерный SMP и 32.7-минутный стресс-тест без BugCheck, начат bring-up Apple M4.',
    intro:
      'Проект нативной загрузки Windows 11 ARM64 на компьютерах Apple Silicon открыл публичную ветку 1.0.0-dev.1 с графическим установщиком и перешёл к портированию стека на поколение Apple M4.',
    heroImage: './media/apps/asiwin-hero.webp',
    sections: [
      {
        heading: 'Установщик 1.0.0-dev.1, тонкий EL2-гипервизор и EDK2',
        body: 'Опубликован AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4 140 403 Б / 3.95 MiB) — SwiftUI-мастер с безопасным режимом Dry-Run, доступный также на выделенном домене asiwin.parhelio.ru. Под Windows работает тонкий EL2-гипервизор unified-m1n1-win с контроллером прерываний vGICv3 (53/53 тестов PASS), эмуляцией CRB vTPM 2.0 и изоляцией VMID=1. Загрузчик EDK2 AsiWinPkg и генератор asi-acpigen динамически формируют ACPI-таблицы для 7 профилей SoC.',
      },
      {
        heading: 'Живой bare-metal M2 и старт Wave 32 на Apple M4',
        body: 'На физическом Apple M2 (Mac14,2 / T8112) подтверждены 8-ядерный SMP, 32.7-минутный прогон под нагрузкой с 0 BugChecks, внутренний накопитель ANS2 NVMe (AppleAns), экран Retina 2560×1664, встроенные клавиатура и трекпад (AppleInput), а также контроллеры USB-C и PCIe. 8–10 декабря в рамках Wave 32 стартовал живой bring-up драйверов, ACPI и гипервизора на Apple M4 (T8132 / Mac16,13) — спецификационный валидатор verify_specs.py проходит 18/18 PASS.',
      },
    ],
    changelog: [
      'Публичный AsiWin Installer 1.0.0-dev.1 (AsiWin-Installer-Dev-arm64.dmg, 4 140 403 Б / 3.95 MiB, SwiftUI + Dry-Run) и страница asiwin.parhelio.ru',
      'Тонкий EL2-гипервизор unified-m1n1-win: vGICv3 53/53 PASS, CRB vTPM 2.0, изоляция VMID=1; EDK2 AsiWinPkg + asi-acpigen для 7 профилей SoC',
      'Bare-metal Apple M2 (Mac14,2 / T8112): 8-ядерный SMP, 32.7 мин soak-теста (0 BugChecks), ANS2 NVMe (AppleAns), Retina 2560×1664, AppleInput и USB-C/PCIe',
      'Wave 32 (8–10 декабря): старт bring-up драйверов, ACPI и гипервизора на Apple M4 (T8132 / Mac16,13), verify_specs.py 18/18 PASS',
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
      'Опубликован релиз Buckshot Roulette Build 127 / title_version 55: автономный пакет Aroma .wuhb (303 МБ / 318 170 452 Б) и установщик WUP .zip (313 МБ / 328 673 320 Б, 472 верифицированных файла, исполняемый game.rpx — 4 156 605 Б / 3.96 MiB).',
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
      'Build 127 / v55: game.rpx 4 156 605 Б (3.96 MiB), .wuhb 303 МБ (318 170 452 Б), WUP .zip 313 МБ (328 673 320 Б), 472 проверенных файла',
      'Нативный динамик Wii Remote (wii_remote_speaker.h, 3 кГц 4-bit Yamaha ADPCM через WENCGetEncodeData на Core 2) + 327 потоков IMA-ADPCM (128.7 МБ)',
      '3-уровневая вибрация VPAD/WPAD (BlankShot / LiveShot / PlayerHit), опция VIBRATION во всех 17 .loc (247 ключей) и мёртвая зона IR 1.2 px',
      'Node::localTransformVersion_ (0.00 мс на статичных руках), переиспользование VBO TV→DRC, приватность Лупы (inspecting_shell_fp) и план пошагового режима на 4 игроков',
    ],
  },
  {
    slug: 'slime-rancher-v45-nolog',
    game: 'slime',
    kind: 'Релиз v45 NoLog',
    tag: 'РЕЛИЗ',
    date: '2026-12-07',
    title: 'Slime Rancher — WUP-сборка v45 NoLog: Safe2ndSaveRAM, OnscreenTV-CAS и карта 854×480',
    summary: 'WUP-релиз v45 NoLog (918 МБ, 50 736 AOT-методов, 4 184 шейдера GX2) ускорил загрузку, устранил искусственный Boehm-слаб через Safe2ndSaveRAM и перевёл карту GamePad в нативные 854×480.',
    intro:
      'Выложена декабрьская WUP-сборка Slime Rancher v45 NoLog (SlimeRancher_WiiU_NoLog-WUP.zip, 918 МБ / 962 475 312 Б, 22 файла .app, 57 записей FST, полная криптопроверка AES/TMD/H0–H3/FST PASS) со звуковым сопровождением меню meta/bootSound.btsnd (2.91 МБ).',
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
      'SlimeRancher_WiiU_NoLog-WUP.zip (918 МБ / 962 475 312 Б, 22 .app, 57 FST, AES/TMD/H0–H3/FST PASS) + meta/bootSound.btsnd (2.91 МБ)',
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
      'Вышла декабрьская сборка C++-реконструкции Minecraft: Wii U Edition v688 (Minecraft.Client.rpx — 8.95 МБ / 9 380 635 Б, собран из 3 753 .cpp, 3 873 .hpp и 143 .h компилятором RedHills Clang 19 + LLVM 22 + WUT) в форматах Aroma .wuhb (1.41 ГБ / 1 510 064 148 Б) и WUP .zip (1.44 ГБ / 1 541 515 992 Б).',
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
      'Два пакета: .wuhb 1.41 ГБ (1 510 064 148 Б) и WUP .zip 1.44 ГБ (1 541 515 992 Б)',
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
