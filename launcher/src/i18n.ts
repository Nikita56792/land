export type Locale = "ru" | "en" | "de" | "fr" | "es" | "ja";

export const LOCALE_STORAGE_KEY = "parhelio-launcher-lang";

export const LOCALE_OPTIONS: ReadonlyArray<{
  code: Locale;
  short: string;
  label: string;
}> = [
  { code: "ru", short: "RU", label: "Русский" },
  { code: "en", short: "EN", label: "English" },
  { code: "de", short: "DE", label: "Deutsch" },
  { code: "fr", short: "FR", label: "Français" },
  { code: "es", short: "ES", label: "Español" },
  { code: "ja", short: "JA", label: "日本語" },
];

export interface LauncherStrings {
  // Topbar
  brandSub: string;
  browserPreview: string;
  switchToDark: string;
  switchToLight: string;
  toggleThemeAria: string;
  languageAria: string;

  // Catalog
  libraryEyebrow: string;
  libraryHeading: string;
  filterAria: string;
  filterAll: string;
  filterReady: string;
  filterWip: string;
  searchPlaceholder: string;
  searchAria: string;
  clearSearchAria: string;
  refreshCatalog: string;
  catalogRefreshFailed: string;
  noSearchResults: (query: string) => string;

  // Game card
  copyTitleIdHint: string;
  packageFormatAria: string;
  formatWuhb: string;
  formatWup: string;
  wupOnlyCfwNote: string;
  wipNoFiles: string;
  inQueue: string;
  downloaded: string;
  addToQueue: string;
  installNow: string;
  installNowHint: string;

  // Target panel
  targetPanelTitle: string;
  refreshDrives: string;
  refreshDrivesHint: string;
  tabSdAuto: string;
  tabFolder: string;
  folderTitle: string;
  decryptOption: string;
  folderExplain: string;
  decryptExplain: string;
  emptyDrivesSubTauri: string;
  downloadAndDecrypt: string;
  phaseDecrypting: string;
  decryptComplete: string;
  decryptWupOnly: string;
  emptyDrivesTitleTauri: string;
  emptyDrivesTitleBrowser: string;
  emptyDrivesSubBrowser: string;
  wiiuSdBadge: string;
  freeLabel: (free: string) => string;
  ofTotalLabel: (total: string) => string;
  installGamePlaceholder: string;
  openSd: string;
  ejectSd: string;
  ejectSdHint: string;
  ejectNotRemovableHint: string;
  changeFolder: string;
  chooseFolder: string;
  openInFileManager: string;
  folderNotSelected: string;

  // Queue & transfer
  queuePanelTitle: string;
  clearQueue: string;
  emptyQueuePrefix: string;
  emptyQueueAction: string;
  removeFromQueueAria: (title: string) => string;
  totalSize: string;
  insufficientSpaceAlert: string;
  tightSpaceAlert: string;

  // Transfer phases & metrics
  phaseConnecting: string;
  phaseDownloadingStreams: (streams: number) => string;
  phaseDownloadingSingle: string;
  phaseExtracting: string;
  phaseCopying: string;
  phaseVerifying: string;
  phaseDone: string;
  phaseCancelled: string;
  phaseError: string;
  phaseProcessing: string;
  filesProgress: (current: number, total: number) => string;
  statusDone: string;
  openFolder: string;
  safeEjectSd: string;
  cancelInstall: string;
  installToSd: string;
  installToFolder: string;

  // Footer & support
  backToLauncherPage: string;
  supportLabel: string;

  // Toasts & summaries
  toastDrivesFailed: string;
  toastOpenFolderDesktopOnly: (path: string) => string;
  toastOpenFolderFailed: (err: string) => string;
  toastFolderPickerDesktopOnly: string;
  toastFolderPickerFailed: (err: string) => string;
  toastEjectDesktopOnly: string;
  toastFinishBeforeEject: string;
  toastEjected: (name: string) => string;
  toastEjectFailed: (err: string) => string;
  toastInstallDesktopOnly: string;
  toastSelectTargetFirst: string;
  toastInsufficientSpace: string;
  toastAddedBrowserOnly: string;
  toastAddedSelectTarget: string;
  toastExternalLinkFailed: string;
  toastInstallCancelled: string;
  toastInstallError: string;
  closeNotificationAria: string;

  // Completion modal
  modalTitle: string;
  modalSummary: (count: number) => string;
  modalSupportText: string;
  modalClose: string;

  // Units
  byteUnits: [string, string, string, string, string];
  speedMbUnit: string;
  speedKbUnit: string;
  hourShort: string;
  minShort: string;

  // BYOA (Bring Your Own Copy)
  modeCatalog: string;
  modeByoa: string;
  byoaEyebrow: string;
  byoaHeading: string;
  byoaSubtitle: string;
  byoaDropTitle: string;
  byoaDropSub: string;
  byoaPickFile: string;
  byoaPickFolder: string;
  byoaClearInput: string;
  byoaInspecting: string;
  byoaStatusReady: string;
  byoaStatusNeedsExtra: string;
  byoaStatusNeedsKey: string;
  byoaStatusVersionMismatch: string;
  byoaStatusIncomplete: string;
  byoaStatusBlocked: string;
  byoaStatusUnsupported: string;
  byoaOutputFormat: string;
  byoaFormatWuhb: string;
  byoaFormatWup: string;
  byoaFormatDecrypted: string;
  byoaAdvancedToggle: string;
  byoaSecondaryLabel: string;
  byoaAddSecondaryFile: string;
  byoaAddSecondaryFolder: string;
  byoaPatchPackLabel: string;
  byoaPickPatchPack: string;
  byoaCommonKeyLabel: string;
  byoaCommonKeyPlaceholder: string;
  byoaPickKeysFile: string;
  byoaReinspect: string;
  byoaBuildToSd: string;
  byoaBuildToFolder: string;
  byoaCancelBuild: string;
  byoaSelectTargetHint: string;
  byoaDesktopOnly: string;
  byoaSupportedGames: string;
  byoaBadgeReady: string;
  byoaBadgeBlocked: string;
  byoaBlockersHeading: string;
  byoaPhaseInspecting: string;
  byoaPhaseDownloadingPatch: string;
  byoaPhaseExtracting: string;
  byoaPhaseConverting: string;
  byoaPhasePatching: string;
  byoaPhasePackingWuhb: string;
  byoaPhasePackingWup: string;
  byoaPhaseCopying: string;
  byoaPhaseVerifying: string;
  byoaBuildSuccessToast: string;
  byoaBuildCancelledToast: string;
  byoaBuildErrorToast: string;
  byoaEstimatedSize: string;

  // Per-Game BYOA Modal, Card & Background Activity
  cardBuildFromCopy: string;
  cardInspectCopy: string;
  cardComingSoon: string;
  cardBuildingBtn: (pct: number) => string;
  cardBuiltBadge: string;
  cardInstalledBadge: string;
  activityPanelTitle: string;
  activityEmpty: string;
  activityOpenProgress: string;
  activityCancel: string;
  activityClearHistory: string;
  activityOtherBuildBusy: string;
  modalMinimizeToBg: string;
  modalCloseKeepRunningHint: string;
  modalDestinationLabel: string;
  modalTargetQuickPick: string;
  modalLegalRequirementLabel: string;
  modalVersionsLabel: string;
  modalFormatsLabel: string;
  modalComingSoonTitle: string;
  modalBuildAgain: string;
  modalElapsedSec: (sec: string) => string;
  byoaGameGuides: Record<
    string,
    {
      requiredCopy: string;
      versions: string;
      formats: string;
      notes: string;
    }
  >;
}

export const TRANSLATIONS: Record<Locale, LauncherStrings> = {
  ru: {
    brandSub: "Загрузка портов Wii U",
    browserPreview: "В браузере",
    switchToDark: "Переключить на тёмную тему",
    switchToLight: "Переключить на светлую тему",
    toggleThemeAria: "Переключить тему",
    languageAria: "Язык интерфейса",

    libraryEyebrow: "Nintendo Wii U",
    libraryHeading: "Библиотека портов",
    filterAria: "Фильтр каталога",
    filterAll: "Все",
    filterReady: "Готовые",
    filterWip: "В разработке",
    searchPlaceholder: "Поиск по названию или Title ID…",
    searchAria: "Поиск по названию или Title ID",
    clearSearchAria: "Очистить поиск",
    refreshCatalog: "Обновить каталог",
    catalogRefreshFailed: "Не удалось получить свежий каталог. Показана сохранённая версия.",
    noSearchResults: (q) => `Ничего не найдено по запросу «${q}»`,

    copyTitleIdHint: "Нажмите, чтобы скопировать Title ID",
    packageFormatAria: "Формат пакета",
    formatWuhb: ".wuhb (Aroma)",
    formatWup: "WUP GX2 (.zip)",
    wupOnlyCfwNote: "Только WUP · нужен CFW с sigpatches",
    wipNoFiles: "В разработке · файлов пока нет",
    inQueue: "В очереди",
    downloaded: "Загружено",
    addToQueue: "В очередь",
    installNow: "Скачать",
    installNowHint: "Скачать этот пакет сейчас",

    targetPanelTitle: "Куда сохранить",
    refreshDrives: "Обновить",
    refreshDrivesHint: "Обновить список подключённых SD-карт",
    tabSdAuto: "SD-карта",
    tabFolder: "Выбрать путь",
    folderTitle: "Выберите папку назначения",
    decryptOption: "Расшифровать содержимое",
    folderExplain: "Файлы .wuhb сохраняются здесь, WUP распаковываются в папки игр.",
    decryptExplain: "Лаунчер выберет формат WUP и сохранит файлы каждой игры в отдельной папке.",
    emptyDrivesSubTauri: "Вставьте SD-карту Wii U (FAT32) или выберите путь вручную.",
    downloadAndDecrypt: "Скачать и расшифровать",
    phaseDecrypting: "Расшифровка и проверка WUP",
    decryptComplete: "Содержимое расшифровано.",
    decryptWupOnly: "Расшифровка доступна только для пакетов WUP.",
    emptyDrivesTitleTauri: "SD-карта не обнаружена",
    emptyDrivesTitleBrowser: "Запись на SD доступна в приложении",
    emptyDrivesSubBrowser:
      "В браузере можно выбрать формат пакета и собрать очередь.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `Свободно ${free}`,
    ofTotalLabel: (total) => `из ${total}`,
    installGamePlaceholder: "install/<Игра>/",
    openSd: "Открыть SD",
    ejectSd: "Извлечь SD",
    ejectSdHint: "Безопасно размонтировать и извлечь SD-карту",
    ejectNotRemovableHint: "Этот том не является съёмным накопителем",
    changeFolder: "Изменить папку…",
    chooseFolder: "Выбрать папку…",
    openInFileManager: "Открыть в проводнике / Finder",
    folderNotSelected: "Папка пока не выбрана",

    queuePanelTitle: "Очередь",
    clearQueue: "Очистить",
    emptyQueuePrefix: "Выберите пакет в библиотеке и нажмите ",
    emptyQueueAction: "«В очередь»",
    removeFromQueueAria: (title) => `Удалить ${title} из очереди`,
    totalSize: "Общий размер",
    insufficientSpaceAlert:
      "На SD-карте недостаточно места для выбранных игр.",
    tightSpaceAlert:
      "Места впритык: распаковка WUP требует небольшой запас на SD.",

    phaseConnecting: "Подготовка загрузки…",
    phaseDownloadingStreams: (n) => `Загрузка · ${n} потоков`,
    phaseDownloadingSingle: "Загрузка файла",
    phaseExtracting: "Распаковка WUP",
    phaseCopying: "Копирование .wuhb",
    phaseVerifying: "Проверка целостности",
    phaseDone: "Готово",
    phaseCancelled: "Отменено",
    phaseError: "Ошибка загрузки",
    phaseProcessing: "Обработка…",
    filesProgress: (cur, tot) => `${cur}/${tot} ф.`,
    statusDone: "Готово",
    openFolder: "Открыть папку",
    safeEjectSd: "Безопасно извлечь SD",
    cancelInstall: "Отменить загрузку",
    installToSd: "Скачать на SD-карту",
    installToFolder: "Скачать в папку",

    backToLauncherPage: "К странице лаунчера",
    supportLabel: "Поддержать проект",

    toastDrivesFailed: "Не удалось получить список дисков",
    toastOpenFolderDesktopOnly: (path) =>
      `Открытие папки «${path}» доступно в десктоп-версии`,
    toastOpenFolderFailed: (err) => `Не удалось открыть папку: ${err}`,
    toastFolderPickerDesktopOnly:
      "Системный выбор папки доступен в приложении Parhelio Launcher",
    toastFolderPickerFailed: (err) => `Ошибка выбора папки: ${err}`,
    toastEjectDesktopOnly:
      "Безопасное извлечение SD доступно в десктоп-приложении",
    toastFinishBeforeEject: "Сначала завершите или отмените загрузку",
    toastEjected: (name) => `Накопитель «${name}» безопасно извлечён`,
    toastEjectFailed: (err) => `Не удалось извлечь SD: ${err}`,
    toastInstallDesktopOnly: "Скачивание доступно в приложении",
    toastSelectTargetFirst: "Сначала выберите SD-карту или папку назначения",
    toastInsufficientSpace:
      "Недостаточно свободного места на выбранной SD-карте",
    toastAddedBrowserOnly:
      "Пакет добавлен в очередь. Реальная загрузка и запись на SD работают в десктоп-приложении.",
    toastAddedSelectTarget:
      "Пакет добавлен в очередь — выберите SD-карту или папку",
    toastExternalLinkFailed: "Не удалось открыть ссылку в браузере",
    toastInstallCancelled: "Загрузка отменена",
    toastInstallError: "Не удалось загрузить пакет",
    closeNotificationAria: "Закрыть уведомление",

    modalTitle: "Загрузка завершена",
    modalSummary: (count) => {
      const form = new Intl.PluralRules("ru").select(count);
      if (form === "one") return `Загружен ${count} пакет.`;
      return `Загружено ${count} ${form === "few" ? "пакета" : "пакетов"}.`;
    },
    modalSupportText:
      "Проект развивается независимо. Поддержать на кофе и серверы:",
    modalClose: "Закрыть",

    byteUnits: ["Б", "КБ", "МБ", "ГБ", "ТБ"],
    speedMbUnit: "МБ/с",
    speedKbUnit: "КБ/с",
    hourShort: "ч",
    minShort: "м",

    modeCatalog: "Библиотека",
    modeByoa: "Собрать из своей копии",
    byoaEyebrow: "Bring Your Own Copy · Локальная сборка",
    byoaHeading: "Собрать порт из вашей копии",
    byoaSubtitle:
      "Перетащите или выберите легальную копию игры — лаунчер проверит её локально и соберёт готовый пакет для Wii U без отправки файлов в сеть.",
    byoaDropTitle: "Перетащите файл или папку с игрой сюда",
    byoaDropSub: "Поддерживаются папки, .zip, .wua (Cemu), WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Выбрать файл…",
    byoaPickFolder: "Выбрать папку…",
    byoaClearInput: "Очистить",
    byoaInspecting: "Проверка и распознавание файлов…",
    byoaStatusReady: "Проверено · готово к сборке",
    byoaStatusNeedsExtra: "Нужен дополнительный файл",
    byoaStatusNeedsKey: "Требуется Wii U Common Key",
    byoaStatusVersionMismatch: "Неподходящая версия игры",
    byoaStatusIncomplete: "Неполный дамп игры",
    byoaStatusBlocked: "Ограничение SDK / лицензии",
    byoaStatusUnsupported: "Формат не распознан",
    byoaOutputFormat: "Формат результата",
    byoaFormatWuhb: ".wuhb (Aroma · без ключей)",
    byoaFormatWup: "WUP Installer (GX2)",
    byoaFormatDecrypted: "Расшифрованный (Cemu)",
    byoaAdvancedToggle: "Дополнительные файлы и ключи",
    byoaSecondaryLabel: "Дополнительный источник (например, Update v688 / донор)",
    byoaAddSecondaryFile: "Добавить файл…",
    byoaAddSecondaryFolder: "Добавить папку…",
    byoaPatchPackLabel: "Локальный патч-пак (.ppack, необязательно)",
    byoaPickPatchPack: "Выбрать .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) или keys.txt / otp.bin (хранится только локально)",
    byoaCommonKeyPlaceholder: "32 hex-символа (необязательно)",
    byoaPickKeysFile: "Выбрать keys.txt / otp.bin",
    byoaReinspect: "Проверить снова",
    byoaBuildToSd: "Собрать и записать на SD",
    byoaBuildToFolder: "Собрать в папку",
    byoaCancelBuild: "Отменить сборку",
    byoaSelectTargetHint: "Выберите SD-карту или папку назначения справа, чтобы начать сборку.",
    byoaDesktopOnly: "Локальная сборка BYOA доступна в десктоп-приложении Parhelio Launcher.",
    byoaSupportedGames: "Поддерживаемые игры BYOA",
    byoaBadgeReady: "Локальная сборка",
    byoaBadgeBlocked: "Ограничение SDK",
    byoaBlockersHeading: "Причины ограничения автоматической сборки:",
    byoaPhaseInspecting: "Проверка исходников…",
    byoaPhaseDownloadingPatch: "Загрузка патч-пака…",
    byoaPhaseExtracting: "Чтение файлов игры…",
    byoaPhaseConverting: "Конвертация ресурсов…",
    byoaPhasePatching: "Применение патчей…",
    byoaPhasePackingWuhb: "Упаковка .wuhb…",
    byoaPhasePackingWup: "Упаковка WUP…",
    byoaPhaseCopying: "Запись на накопитель…",
    byoaPhaseVerifying: "Проверка SHA-256…",
    byoaBuildSuccessToast: "Сборка успешно завершена!",
    byoaBuildCancelledToast: "Сборка отменена",
    byoaBuildErrorToast: "Ошибка сборки BYOA",
    byoaEstimatedSize: "Итоговый размер",

    cardBuildFromCopy: "Собрать из своей копии",
    cardInspectCopy: "Проверить копию",
    cardComingSoon: "Скоро · Подробнее",
    cardBuildingBtn: (pct) => `Сборка ${pct}% · Открыть`,
    cardBuiltBadge: "Собрано",
    cardInstalledBadge: "На накопителе",
    activityPanelTitle: "Активность сборок",
    activityEmpty:
      "Нажмите на игру в библиотеке, чтобы собрать порт для Wii U из своей легальной копии.",
    activityOpenProgress: "Открыть прогресс",
    activityCancel: "Отменить",
    activityClearHistory: "Очистить",
    activityOtherBuildBusy:
      "Сейчас уже выполняется сборка другой игры. Дождитесь завершения или отмените её.",
    modalMinimizeToBg: "Свернуть",
    modalCloseKeepRunningHint: "Закрыть окно — сборка продолжится в фоне",
    modalDestinationLabel: "Куда сохранить",
    modalTargetQuickPick: "Выбрать папку…",
    modalLegalRequirementLabel: "Требуемая копия",
    modalVersionsLabel: "Версии",
    modalFormatsLabel: "Форматы",
    modalComingSoonTitle: "Локальная сборка скоро появится",
    modalBuildAgain: "Собрать ещё раз",
    modalElapsedSec: (sec) => `Готово за ${sec} с`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Лицензионный дамп Minecraft: Wii U Edition (Базовая игра + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua (Cemu: база + апдейт в одном файле), папка Loadiine, .zip или WUP (с keys.txt / otp.bin)",
        notes:
          "Шейдеры и все 1 112 игровых ресурсов берутся напрямую из вашей копии; наш открытый DualScreen патч-пак (~8.95 МБ) не содержит файлов Mojang/Nintendo.",
      },
      "buckshot-roulette": {
        requiredCopy: "Легальная ПК-копия Buckshot Roulette (Steam или itch.io)",
        versions: "Godot 4 ПК-релиз (Windows, macOS или Linux)",
        formats: "Папка игры, .pck, .exe со встроенным PCK, macOS .app или .zip",
        notes:
          "Конвертация текстур GXT1, звука IMA-ADPCM, шрифтов OBR8 и локализаций BRLOC1 идёт локально. В расширенных настройках можно указать собственный локально собранный .rpx.",
      },
      "slime-rancher": {
        requiredCopy: "Легальная ПК-копия Slime Rancher (Steam или GOG)",
        versions: "Порт Wii U требует v1.2.2 (Steam depot 433342, Unity 2017.1.3f1); проверка также распознаёт GOG .exe (например, v1.4.3)",
        formats: "Папка игры, SlimeRancher_Data, .zip или установщик GOG InnoSetup .exe",
        notes:
          "Сейчас доступен честный локальный валидатор: автоматическая сборка WUP заблокирована проприетарным рантаймом Unity 5.6.5p4 Wii U / Nintendo Cafe SDK и компилятором шейдеров GX2.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Легальный дамп Animal Crossing: New Horizons для Nintendo Switch",
        versions: "Switch v1.0.0 (подготовка локальной сборки через switch-wiiu-recomp)",
        formats: "Локальный BYOA-сборщик в разработке",
        notes:
          "Модуль локальной сборки Animal Crossing: New Horizons готовится отдельно и автоматически активируется в этом окне сразу после подключения.",
      },
    },
  },

  en: {
    brandSub: "Wii U downloads",
    browserPreview: "Web Preview",
    switchToDark: "Switch to dark theme",
    switchToLight: "Switch to light theme",
    toggleThemeAria: "Toggle theme",
    languageAria: "Interface language",

    libraryEyebrow: "Nintendo Wii U",
    libraryHeading: "Port Library",
    filterAria: "Catalog filter",
    filterAll: "All",
    filterReady: "Ready",
    filterWip: "In Progress",
    searchPlaceholder: "Search by title or Title ID…",
    searchAria: "Search by title or Title ID",
    clearSearchAria: "Clear search",
    refreshCatalog: "Refresh catalog",
    catalogRefreshFailed: "Could not update the catalog. Showing the saved version.",
    noSearchResults: (q) => `No results for “${q}”`,

    copyTitleIdHint: "Click to copy Title ID",
    packageFormatAria: "Package format",
    formatWuhb: ".wuhb (Aroma)",
    formatWup: "WUP GX2 (.zip)",
    wupOnlyCfwNote: "WUP only · requires CFW with sigpatches",
    wipNoFiles: "In development · no files yet",
    inQueue: "Queued",
    downloaded: "Downloaded",
    addToQueue: "Add to Queue",
    installNow: "Download",
    installNowHint: "Download this package now",

    targetPanelTitle: "Save to",
    refreshDrives: "Refresh",
    refreshDrivesHint: "Refresh connected SD cards",
    tabSdAuto: "SD Card",
    tabFolder: "Custom path",
    folderTitle: "Choose a destination folder",
    decryptOption: "Decrypt contents",
    folderExplain: "Save .wuhb files here and extract each WUP to its own game folder.",
    decryptExplain: "The launcher selects WUP and saves each game’s files in a separate folder.",
    emptyDrivesSubTauri: "Insert a Wii U SD card (FAT32) or choose a custom path.",
    downloadAndDecrypt: "Download and decrypt",
    phaseDecrypting: "Decrypting and verifying WUP",
    decryptComplete: "Contents decrypted.",
    decryptWupOnly: "Only WUP packages can be decrypted.",
    emptyDrivesTitleTauri: "No SD card detected",
    emptyDrivesTitleBrowser: "SD card writing requires desktop app",
    emptyDrivesSubBrowser:
      "In browser preview you can pick formats and assemble a queue.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} free`,
    ofTotalLabel: (total) => `of ${total}`,
    installGamePlaceholder: "install/<Game>/",
    openSd: "Open SD",
    ejectSd: "Eject SD",
    ejectSdHint: "Safely unmount and eject SD card",
    ejectNotRemovableHint: "This volume is not a removable drive",
    changeFolder: "Change folder…",
    chooseFolder: "Choose folder…",
    openInFileManager: "Open in File Manager",
    folderNotSelected: "No folder selected yet",

    queuePanelTitle: "Queue",
    clearQueue: "Clear",
    emptyQueuePrefix: "Choose a package in the library and click ",
    emptyQueueAction: "“Add to Queue”",
    removeFromQueueAria: (title) => `Remove ${title} from queue`,
    totalSize: "Total size",
    insufficientSpaceAlert:
      "Not enough free space on the selected SD card for these games.",
    tightSpaceAlert:
      "Space is tight: WUP extraction requires a small free margin on the SD card.",

    phaseConnecting: "Preparing download…",
    phaseDownloadingStreams: (n) => `Downloading · ${n} streams`,
    phaseDownloadingSingle: "Downloading file",
    phaseExtracting: "Extracting WUP",
    phaseCopying: "Copying .wuhb",
    phaseVerifying: "Verifying files",
    phaseDone: "Done",
    phaseCancelled: "Cancelled",
    phaseError: "Download failed",
    phaseProcessing: "Processing…",
    filesProgress: (cur, tot) => `${cur}/${tot} files`,
    statusDone: "Done",
    openFolder: "Open Folder",
    safeEjectSd: "Safely Eject SD",
    cancelInstall: "Cancel download",
    installToSd: "Download to SD card",
    installToFolder: "Download to folder",

    backToLauncherPage: "Back to Launcher Page",
    supportLabel: "Support the project",

    toastDrivesFailed: "Failed to list connected drives",
    toastOpenFolderDesktopOnly: (path) =>
      `Opening “${path}” is available in the desktop app`,
    toastOpenFolderFailed: (err) => `Failed to open folder: ${err}`,
    toastFolderPickerDesktopOnly:
      "Native folder picker is available in the desktop Parhelio Launcher",
    toastFolderPickerFailed: (err) => `Failed to select folder: ${err}`,
    toastEjectDesktopOnly: "Safe SD eject is available in the desktop app",
    toastFinishBeforeEject: "Finish or cancel the download first",
    toastEjected: (name) => `Drive “${name}” safely ejected`,
    toastEjectFailed: (err) => `Failed to eject SD: ${err}`,
    toastInstallDesktopOnly: "Downloads are available in the desktop app",
    toastSelectTargetFirst: "Select an SD card or destination folder first",
    toastInsufficientSpace: "Not enough free space on the selected SD card",
    toastAddedBrowserOnly:
      "Added to queue. Real downloads and SD writing require the desktop app.",
    toastAddedSelectTarget: "Added to queue — select an SD card or folder",
    toastExternalLinkFailed: "Failed to open link in browser",
    toastInstallCancelled: "Download cancelled",
    toastInstallError: "Package download failed",
    closeNotificationAria: "Close notification",

    modalTitle: "Downloads finished",
    modalSummary: (count) => count === 1 ? "1 package downloaded." : `${count} packages downloaded.`,
    modalSupportText:
      "This project is developed independently. Support coffee and servers:",
    modalClose: "Close",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "h",
    minShort: "m",

    modeCatalog: "Library",
    modeByoa: "Build from My Copy",
    byoaEyebrow: "Bring Your Own Copy · Local Builder",
    byoaHeading: "Build from Your Legal Copy",
    byoaSubtitle:
      "Drop or pick your legal game copy — Parhelio verifies it locally and builds a ready-to-play Wii U package right on your machine.",
    byoaDropTitle: "Drop your game file or folder here",
    byoaDropSub: "Supports folders, .zip, .wua (Cemu), WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Pick File…",
    byoaPickFolder: "Pick Folder…",
    byoaClearInput: "Clear",
    byoaInspecting: "Inspecting and verifying files…",
    byoaStatusReady: "Verified · Ready to build",
    byoaStatusNeedsExtra: "Additional input needed",
    byoaStatusNeedsKey: "Wii U Common Key required",
    byoaStatusVersionMismatch: "Version mismatch",
    byoaStatusIncomplete: "Incomplete dump",
    byoaStatusBlocked: "SDK / Legal restriction",
    byoaStatusUnsupported: "Unrecognized input",
    byoaOutputFormat: "Output format",
    byoaFormatWuhb: ".wuhb (Aroma · no keys)",
    byoaFormatWup: "WUP Installer (GX2)",
    byoaFormatDecrypted: "Decrypted (Cemu)",
    byoaAdvancedToggle: "Additional inputs & keys",
    byoaSecondaryLabel: "Secondary input (e.g. Update v688 / donor dump)",
    byoaAddSecondaryFile: "Add File…",
    byoaAddSecondaryFolder: "Add Folder…",
    byoaPatchPackLabel: "Local patch pack (.ppack) override (optional)",
    byoaPickPatchPack: "Choose .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) or keys.txt / otp.bin (optional, local only)",
    byoaCommonKeyPlaceholder: "32-char hex key (optional)",
    byoaPickKeysFile: "Pick keys.txt / otp.bin",
    byoaReinspect: "Re-verify",
    byoaBuildToSd: "Build & Install to SD",
    byoaBuildToFolder: "Build to Folder",
    byoaCancelBuild: "Cancel build",
    byoaSelectTargetHint: "Select an SD card or destination folder on the right to start building.",
    byoaDesktopOnly: "Local BYOA building requires the desktop Parhelio Launcher app.",
    byoaSupportedGames: "Supported BYOA Games",
    byoaBadgeReady: "Local BYOA ready",
    byoaBadgeBlocked: "SDK / Legal wall",
    byoaBlockersHeading: "Why automated building is restricted:",
    byoaPhaseInspecting: "Inspecting source…",
    byoaPhaseDownloadingPatch: "Fetching verified patch pack…",
    byoaPhaseExtracting: "Reading source files…",
    byoaPhaseConverting: "Converting assets…",
    byoaPhasePatching: "Applying binary patches…",
    byoaPhasePackingWuhb: "Packing .wuhb bundle…",
    byoaPhasePackingWup: "Packing WUP package…",
    byoaPhaseCopying: "Writing output…",
    byoaPhaseVerifying: "Verifying SHA-256…",
    byoaBuildSuccessToast: "Build complete!",
    byoaBuildCancelledToast: "Build cancelled",
    byoaBuildErrorToast: "BYOA build failed",
    byoaEstimatedSize: "Est. output",

    cardBuildFromCopy: "Build from My Copy",
    cardInspectCopy: "Inspect Copy",
    cardComingSoon: "Coming Soon · Details",
    cardBuildingBtn: (pct) => `Building ${pct}% · Open`,
    cardBuiltBadge: "Built",
    cardInstalledBadge: "Installed",
    activityPanelTitle: "Build Activity",
    activityEmpty:
      "Choose a game in the library to build a Wii U package locally from your legal copy.",
    activityOpenProgress: "Open Progress",
    activityCancel: "Cancel",
    activityClearHistory: "Clear",
    activityOtherBuildBusy:
      "Another build is currently running. Wait for it to finish or cancel it first.",
    modalMinimizeToBg: "Minimize",
    modalCloseKeepRunningHint: "Close window (build continues in the background)",
    modalDestinationLabel: "Destination",
    modalTargetQuickPick: "Choose Folder…",
    modalLegalRequirementLabel: "Required copy",
    modalVersionsLabel: "Versions",
    modalFormatsLabel: "Formats",
    modalComingSoonTitle: "Local BYOA Builder Coming Soon",
    modalBuildAgain: "Build Again",
    modalElapsedSec: (sec) => `Finished in ${sec}s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Retail Wii U dump of Minecraft: Wii U Edition (Base + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua (Cemu Base+Update in 1 file), Loadiine folder, .zip, or encrypted WUP (with keys.txt / otp.bin)",
        notes:
          "All 1,112 retail assets and GX2 shaders are spliced locally from your copy; our clean DualScreen patch pack (~8.95 MiB) contains zero Mojang/Nintendo assets.",
      },
      "buckshot-roulette": {
        requiredCopy: "Legal PC copy of Buckshot Roulette (Steam or itch.io)",
        versions: "Godot 4 PC release (Windows, macOS, or Linux)",
        formats: "Install folder, .pck, .exe with embedded PCK, macOS .app, or .zip",
        notes:
          "GXT1 textures, IMA-ADPCM audio, OBR8 fonts, and BRLOC1 locales convert 100% locally. You can optionally attach a locally compiled clean-room .rpx under Advanced.",
      },
      "slime-rancher": {
        requiredCopy: "Legal PC copy of Slime Rancher (Steam or GOG)",
        versions: "Wii U port requires v1.2.2 (Steam depot 433342, Unity 2017.1.3f1); validator also inspects GOG .exe installers (e.g. v1.4.3)",
        formats: "Game folder, SlimeRancher_Data, .zip, or GOG InnoSetup .exe",
        notes:
          "Honest local copy validator: automated WUP output is currently blocked by the proprietary Unity 5.6.5p4 Wii U / Nintendo Cafe SDK runtime and GX2 shader compiler.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Legal Nintendo Switch dump of Animal Crossing: New Horizons",
        versions: "Switch v1.0.0 (BYOA builder via switch-wiiu-recomp)",
        formats: "Local BYOA builder coming soon",
        notes:
          "The Animal Crossing: New Horizons BYOA builder (`switch-wiiu-recomp`) is being finalized separately and will activate automatically here once registered.",
      },
    },
  },

  de: {
    brandSub: "Wii U-Downloads",
    browserPreview: "Web-Vorschau",
    switchToDark: "Zum dunklen Design wechseln",
    switchToLight: "Zum hellen Design wechseln",
    toggleThemeAria: "Design wechseln",
    languageAria: "Oberflächensprache",

    libraryEyebrow: "Nintendo Wii U",
    libraryHeading: "Port-Bibliothek",
    filterAria: "Katalogfilter",
    filterAll: "Alle",
    filterReady: "Fertig",
    filterWip: "In Arbeit",
    searchPlaceholder: "Nach Titel oder Title ID suchen…",
    searchAria: "Nach Titel oder Title ID suchen",
    clearSearchAria: "Suche leeren",
    refreshCatalog: "Katalog aktualisieren",
    catalogRefreshFailed: "Der Katalog konnte nicht aktualisiert werden. Die gespeicherte Version wird angezeigt.",
    noSearchResults: (q) => `Keine Treffer für „${q}“`,

    copyTitleIdHint: "Klicken, um die Title ID zu kopieren",
    packageFormatAria: "Paketformat",
    formatWuhb: ".wuhb (Aroma)",
    formatWup: "WUP GX2 (.zip)",
    wupOnlyCfwNote: "Nur WUP · erfordert CFW mit Sigpatches",
    wipNoFiles: "In Entwicklung · noch keine Dateien",
    inQueue: "In Warteschlange",
    downloaded: "Heruntergeladen",
    addToQueue: "In Warteschlange",
    installNow: "Herunterladen",
    installNowHint: "Dieses Paket jetzt herunterladen",

    targetPanelTitle: "Speicherort",
    refreshDrives: "Aktualisieren",
    refreshDrivesHint: "Verbundene SD-Karten aktualisieren",
    tabSdAuto: "SD-Karte",
    tabFolder: "Pfad wählen",
    folderTitle: "Zielordner auswählen",
    decryptOption: "Inhalt entschlüsseln",
    folderExplain: ".wuhb-Dateien landen hier, WUPs in eigenen Spielordnern.",
    decryptExplain: "Der Launcher wählt WUP und speichert jedes Spiel in einem eigenen Ordner.",
    emptyDrivesSubTauri: "Lege eine Wii U-SD-Karte (FAT32) ein oder wähle einen Pfad.",
    downloadAndDecrypt: "Herunterladen und entschlüsseln",
    phaseDecrypting: "WUP entschlüsseln und prüfen",
    decryptComplete: "Inhalt entschlüsselt.",
    decryptWupOnly: "Nur WUP-Pakete können entschlüsselt werden.",
    emptyDrivesTitleTauri: "Keine SD-Karte erkannt",
    emptyDrivesTitleBrowser: "SD-Schreibzugriff nur in der Desktop-App",
    emptyDrivesSubBrowser:
      "In der Browser-Vorschau kannst du Formate wählen und eine Warteschlange zusammenstellen.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} frei`,
    ofTotalLabel: (total) => `von ${total}`,
    installGamePlaceholder: "install/<Spiel>/",
    openSd: "SD öffnen",
    ejectSd: "SD auswerfen",
    ejectSdHint: "SD-Karte sicher aushängen und auswerfen",
    ejectNotRemovableHint: "Dieses Laufwerk ist kein Wechseldatenträger",
    changeFolder: "Ordner ändern…",
    chooseFolder: "Ordner wählen…",
    openInFileManager: "Im Dateimanager öffnen",
    folderNotSelected: "Noch kein Ordner gewählt",

    queuePanelTitle: "Warteschlange",
    clearQueue: "Leeren",
    emptyQueuePrefix: "Wähle ein Paket in der Bibliothek und klicke auf ",
    emptyQueueAction: "„In Warteschlange“",
    removeFromQueueAria: (title) => `${title} aus der Warteschlange entfernen`,
    totalSize: "Gesamtgröße",
    insufficientSpaceAlert:
      "Auf der gewählten SD-Karte ist nicht genug Speicherplatz frei.",
    tightSpaceAlert:
      "Wenig Speicherplatz: Das Entpacken von WUP benötigt etwas freien Puffer.",

    phaseConnecting: "Download wird vorbereitet…",
    phaseDownloadingStreams: (n) => `Download · ${n} Streams`,
    phaseDownloadingSingle: "Datei wird geladen",
    phaseExtracting: "WUP entpacken",
    phaseCopying: ".wuhb kopieren",
    phaseVerifying: "Dateien werden geprüft",
    phaseDone: "Fertig",
    phaseCancelled: "Abgebrochen",
    phaseError: "Download fehlgeschlagen",
    phaseProcessing: "Verarbeitung…",
    filesProgress: (cur, tot) => `${cur}/${tot} Dat.`,
    statusDone: "Fertig",
    openFolder: "Ordner öffnen",
    safeEjectSd: "SD sicher auswerfen",
    cancelInstall: "Download abbrechen",
    installToSd: "Auf SD-Karte laden",
    installToFolder: "In Ordner laden",

    backToLauncherPage: "Zur Launcher-Seite",
    supportLabel: "Projekt unterstützen",

    toastDrivesFailed: "Laufwerksliste konnte nicht geladen werden",
    toastOpenFolderDesktopOnly: (path) =>
      `Ordner „${path}“ kann nur in der Desktop-App geöffnet werden`,
    toastOpenFolderFailed: (err) => `Ordner konnte nicht geöffnet werden: ${err}`,
    toastFolderPickerDesktopOnly:
      "Die Ordnerauswahl ist in der Desktop-App Parhelio Launcher verfügbar",
    toastFolderPickerFailed: (err) => `Fehler bei der Ordnerauswahl: ${err}`,
    toastEjectDesktopOnly:
      "Sicheres Auswerfen ist in der Desktop-App verfügbar",
    toastFinishBeforeEject: "Download zuerst abschließen oder abbrechen",
    toastEjected: (name) => `Laufwerk „${name}“ sicher ausgeworfen`,
    toastEjectFailed: (err) => `Auswerfen fehlgeschlagen: ${err}`,
    toastInstallDesktopOnly: "Downloads sind in der Desktop-App verfügbar",
    toastSelectTargetFirst:
      "Bitte zuerst eine SD-Karte oder einen Zielordner wählen",
    toastInsufficientSpace: "Nicht genug freier Speicher auf der SD-Karte",
    toastAddedBrowserOnly:
      "Zur Warteschlange hinzugefügt. Echte Downloads laufen in der Desktop-App.",
    toastAddedSelectTarget:
      "Zur Warteschlange hinzugefügt — wähle eine SD-Karte oder einen Ordner",
    toastExternalLinkFailed: "Link konnte nicht im Browser geöffnet werden",
    toastInstallCancelled: "Download abgebrochen",
    toastInstallError: "Paketdownload fehlgeschlagen",
    closeNotificationAria: "Benachrichtigung schließen",

    modalTitle: "Download abgeschlossen",
    modalSummary: (count) => count === 1 ? "1 Paket heruntergeladen." : `${count} Pakete heruntergeladen.`,
    modalSupportText:
      "Dieses Projekt entsteht unabhängig. Kaffee und Server unterstützen:",
    modalClose: "Schließen",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "Std",
    minShort: "Min",

    modeCatalog: "Bibliothek",
    modeByoa: "Aus eigener Kopie bauen",
    byoaEyebrow: "Bring Your Own Copy · Lokaler Builder",
    byoaHeading: "Port aus eigener Kopie erstellen",
    byoaSubtitle:
      "Ziehe deine legale Spielkopie hierher — Parhelio prüft sie lokal und erstellt direkt ein spielbereites Wii U-Paket.",
    byoaDropTitle: "Spieldatei oder -ordner hier ablegen",
    byoaDropSub: "Unterstützt Ordner, .zip, .wua (Cemu), WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Datei wählen…",
    byoaPickFolder: "Ordner wählen…",
    byoaClearInput: "Leeren",
    byoaInspecting: "Dateien werden geprüft…",
    byoaStatusReady: "Geprüft · Bereit zum Bauen",
    byoaStatusNeedsExtra: "Weitere Datei erforderlich",
    byoaStatusNeedsKey: "Wii U Common Key erforderlich",
    byoaStatusVersionMismatch: "Falsche Spielversion",
    byoaStatusIncomplete: "Unvollständiger Dump",
    byoaStatusBlocked: "SDK- / Lizenzbeschränkung",
    byoaStatusUnsupported: "Unbekanntes Format",
    byoaOutputFormat: "Ausgabeformat",
    byoaFormatWuhb: ".wuhb (Aroma · ohne Keys)",
    byoaFormatWup: "WUP Installer (GX2)",
    byoaFormatDecrypted: "Entschlüsselt (Cemu)",
    byoaAdvancedToggle: "Zusätzliche Eingaben & Keys",
    byoaSecondaryLabel: "Zweite Eingabe (z. B. Update v688 / Donor)",
    byoaAddSecondaryFile: "Datei hinzufügen…",
    byoaAddSecondaryFolder: "Ordner hinzufügen…",
    byoaPatchPackLabel: "Lokales Patch-Paket (.ppack, optional)",
    byoaPickPatchPack: ".ppack wählen…",
    byoaCommonKeyLabel: "Wii U Common Key (32 Hex) oder keys.txt / otp.bin (optional, nur lokal)",
    byoaCommonKeyPlaceholder: "32 Hex-Zeichen (optional)",
    byoaPickKeysFile: "keys.txt / otp.bin wählen",
    byoaReinspect: "Erneut prüfen",
    byoaBuildToSd: "Auf SD-Karte bauen",
    byoaBuildToFolder: "In Ordner bauen",
    byoaCancelBuild: "Build abbrechen",
    byoaSelectTargetHint: "Wähle rechts eine SD-Karte oder einen Zielordner aus.",
    byoaDesktopOnly: "Der lokale BYOA-Builder ist in der Desktop-App verfügbar.",
    byoaSupportedGames: "Unterstützte BYOA-Spiele",
    byoaBadgeReady: "Lokaler BYOA bereit",
    byoaBadgeBlocked: "SDK-Sperre",
    byoaBlockersHeading: "Gründe für die Build-Beschränkung:",
    byoaPhaseInspecting: "Quelle wird geprüft…",
    byoaPhaseDownloadingPatch: "Patch-Paket wird geladen…",
    byoaPhaseExtracting: "Quelldateien werden gelesen…",
    byoaPhaseConverting: "Assets werden konvertiert…",
    byoaPhasePatching: "Patches werden angewendet…",
    byoaPhasePackingWuhb: ".wuhb wird gepackt…",
    byoaPhasePackingWup: "WUP wird gepackt…",
    byoaPhaseCopying: "Ausgabe wird geschrieben…",
    byoaPhaseVerifying: "SHA-256 wird geprüft…",
    byoaBuildSuccessToast: "Build abgeschlossen!",
    byoaBuildCancelledToast: "Build abgebrochen",
    byoaBuildErrorToast: "BYOA-Build fehlgeschlagen",
    byoaEstimatedSize: "Geschätzte Größe",

    cardBuildFromCopy: "Aus Kopie bauen",
    cardInspectCopy: "Kopie prüfen",
    cardComingSoon: "Bald · Details",
    cardBuildingBtn: (pct) => `Build ${pct}% · Öffnen`,
    cardBuiltBadge: "Gebaut",
    cardInstalledBadge: "Installiert",
    activityPanelTitle: "Build-Aktivität",
    activityEmpty:
      "Wähle ein Spiel in der Bibliothek, um ein Wii U-Paket lokal aus deiner legalen Kopie zu erstellen.",
    activityOpenProgress: "Fortschritt öffnen",
    activityCancel: "Abbrechen",
    activityClearHistory: "Leeren",
    activityOtherBuildBusy:
      "Ein anderer Build läuft bereits. Bitte warte bis zum Abschluss oder brich ihn ab.",
    modalMinimizeToBg: "Minimieren",
    modalCloseKeepRunningHint: "Fenster schließen (Build läuft im Hintergrund weiter)",
    modalDestinationLabel: "Zielort",
    modalTargetQuickPick: "Ordner wählen…",
    modalLegalRequirementLabel: "Erforderliche Kopie",
    modalVersionsLabel: "Versionen",
    modalFormatsLabel: "Formate",
    modalComingSoonTitle: "Lokaler BYOA-Builder folgt bald",
    modalBuildAgain: "Erneut bauen",
    modalElapsedSec: (sec) => `Fertig in ${sec} s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Legaler Wii U-Dump von Minecraft: Wii U Edition (Basisspiel + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua (Cemu Basis+Update), Loadiine-Ordner, .zip oder verschlüsseltes WUP (mit keys.txt / otp.bin)",
        notes:
          "Alle 1.112 Spielressourcen und GX2-Shader stammen lokal aus deiner Kopie; unser DualScreen-Patchpaket (~8,95 MiB) enthält keinerlei Mojang-/Nintendo-Daten.",
      },
      "buckshot-roulette": {
        requiredCopy: "Legale PC-Kopie von Buckshot Roulette (Steam oder itch.io)",
        versions: "Godot 4 PC-Version (Windows, macOS oder Linux)",
        formats: "Spielordner, .pck, .exe mit eingebettetem PCK, macOS .app oder .zip",
        notes:
          "GXT1-Texturen, IMA-ADPCM-Audio, OBR8-Schriften und BRLOC1-Texte werden lokal konvertiert. Eine lokal kompilierte .rpx kann unter Erweitert angegeben werden.",
      },
      "slime-rancher": {
        requiredCopy: "Legale PC-Kopie von Slime Rancher (Steam oder GOG)",
        versions: "Wii U-Port benötigt v1.2.2 (Steam Depot 433342, Unity 2017.1.3f1); erkennt auch GOG .exe (z. B. v1.4.3)",
        formats: "Spielordner, SlimeRancher_Data, .zip oder GOG InnoSetup .exe",
        notes:
          "Lokaler Kopie-Validator: Automatischer WUP-Build ist derzeit durch die proprietäre Unity 5.6.5p4 Wii U / Nintendo Cafe SDK Runtime & GX2-Shader-Compiler blockiert.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Legaler Nintendo Switch-Dump von Animal Crossing: New Horizons",
        versions: "Switch v1.0.0 (BYOA-Builder via switch-wiiu-recomp)",
        formats: "Lokaler BYOA-Builder in Vorbereitung",
        notes:
          "Der BYOA-Builder für Animal Crossing: New Horizons (`switch-wiiu-recomp`) erscheint bald und aktiviert sich hier automatisch nach der Registrierung.",
      },
    },
  },

  fr: {
    brandSub: "Téléchargements Wii U",
    browserPreview: "Aperçu web",
    switchToDark: "Passer au thème sombre",
    switchToLight: "Passer au thème clair",
    toggleThemeAria: "Changer de thème",
    languageAria: "Langue de l’interface",

    libraryEyebrow: "Nintendo Wii U",
    libraryHeading: "Bibliothèque de ports",
    filterAria: "Filtre du catalogue",
    filterAll: "Tous",
    filterReady: "Prêts",
    filterWip: "En cours",
    searchPlaceholder: "Rechercher par titre ou Title ID…",
    searchAria: "Rechercher par titre ou Title ID",
    clearSearchAria: "Effacer la recherche",
    refreshCatalog: "Actualiser le catalogue",
    catalogRefreshFailed: "Impossible d’actualiser le catalogue. La version enregistrée reste affichée.",
    noSearchResults: (q) => `Aucun résultat pour « ${q} »`,

    copyTitleIdHint: "Cliquer pour copier le Title ID",
    packageFormatAria: "Format du paquet",
    formatWuhb: ".wuhb (Aroma)",
    formatWup: "WUP GX2 (.zip)",
    wupOnlyCfwNote: "WUP uniquement · nécessite un CFW avec sigpatches",
    wipNoFiles: "En développement · aucun fichier pour l’instant",
    inQueue: "En file",
    downloaded: "Téléchargé",
    addToQueue: "Ajouter à la file",
    installNow: "Télécharger",
    installNowHint: "Télécharger ce paquet maintenant",

    targetPanelTitle: "Enregistrer dans",
    refreshDrives: "Actualiser",
    refreshDrivesHint: "Actualiser les cartes SD connectées",
    tabSdAuto: "Carte SD",
    tabFolder: "Choisir un dossier",
    folderTitle: "Choisir le dossier de destination",
    decryptOption: "Déchiffrer le contenu",
    folderExplain: "Les .wuhb sont enregistrés ici, les WUP dans un dossier par jeu.",
    decryptExplain: "Le lanceur sélectionne le format WUP et crée un dossier par jeu.",
    emptyDrivesSubTauri: "Insérez une carte SD Wii U (FAT32) ou choisissez un dossier.",
    downloadAndDecrypt: "Télécharger et déchiffrer",
    phaseDecrypting: "Déchiffrement et vérification du WUP",
    decryptComplete: "Contenu déchiffré.",
    decryptWupOnly: "Seuls les paquets WUP peuvent être déchiffrés.",
    emptyDrivesTitleTauri: "Aucune carte SD détectée",
    emptyDrivesTitleBrowser: "L’écriture SD nécessite l’application bureau",
    emptyDrivesSubBrowser:
      "Dans l’aperçu web, vous pouvez choisir les formats et préparer une file.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} libres`,
    ofTotalLabel: (total) => `sur ${total}`,
    installGamePlaceholder: "install/<Jeu>/",
    openSd: "Ouvrir SD",
    ejectSd: "Éjecter SD",
    ejectSdHint: "Démonter et éjecter la carte SD en toute sécurité",
    ejectNotRemovableHint: "Ce volume n’est pas un support amovible",
    changeFolder: "Changer de dossier…",
    chooseFolder: "Choisir un dossier…",
    openInFileManager: "Ouvrir dans le gestionnaire de fichiers",
    folderNotSelected: "Aucun dossier sélectionné",

    queuePanelTitle: "File d’attente",
    clearQueue: "Vider",
    emptyQueuePrefix: "Choisissez un paquet dans la bibliothèque et cliquez sur ",
    emptyQueueAction: "« Ajouter à la file »",
    removeFromQueueAria: (title) => `Retirer ${title} de la file`,
    totalSize: "Taille totale",
    insufficientSpaceAlert:
      "Espace libre insuffisant sur la carte SD sélectionnée.",
    tightSpaceAlert:
      "Espace juste : l’extraction WUP demande une petite marge libre sur la SD.",

    phaseConnecting: "Préparation du téléchargement…",
    phaseDownloadingStreams: (n) => `Téléchargement · ${n} flux`,
    phaseDownloadingSingle: "Téléchargement du fichier",
    phaseExtracting: "Extraction du WUP",
    phaseCopying: "Copie du .wuhb",
    phaseVerifying: "Vérification des fichiers",
    phaseDone: "Terminé",
    phaseCancelled: "Annulé",
    phaseError: "Échec du téléchargement",
    phaseProcessing: "Traitement…",
    filesProgress: (cur, tot) => `${cur}/${tot} fich.`,
    statusDone: "Terminé",
    openFolder: "Ouvrir le dossier",
    safeEjectSd: "Éjecter la SD",
    cancelInstall: "Annuler le téléchargement",
    installToSd: "Télécharger sur la carte SD",
    installToFolder: "Télécharger dans le dossier",

    backToLauncherPage: "Retour à la page du launcher",
    supportLabel: "Soutenir le projet",

    toastDrivesFailed: "Impossible de lister les disques connectés",
    toastOpenFolderDesktopOnly: (path) =>
      `L’ouverture de « ${path} » est disponible dans l’application bureau`,
    toastOpenFolderFailed: (err) => `Impossible d’ouvrir le dossier : ${err}`,
    toastFolderPickerDesktopOnly:
      "Le sélecteur de dossier natif est disponible dans l’application bureau",
    toastFolderPickerFailed: (err) => `Erreur de sélection du dossier : ${err}`,
    toastEjectDesktopOnly:
      "L’éjection sécurisée est disponible dans l’application bureau",
    toastFinishBeforeEject: "Terminez ou annulez d’abord le téléchargement",
    toastEjected: (name) => `Volume « ${name} » éjecté en toute sécurité`,
    toastEjectFailed: (err) => `Échec de l’éjection : ${err}`,
    toastInstallDesktopOnly: "Téléchargement disponible dans l’application",
    toastSelectTargetFirst:
      "Sélectionnez d’abord une carte SD ou un dossier de destination",
    toastInsufficientSpace: "Espace libre insuffisant sur la carte SD",
    toastAddedBrowserOnly:
      "Ajouté à la file. Le téléchargement réel fonctionne dans l’application bureau.",
    toastAddedSelectTarget:
      "Ajouté à la file — sélectionnez une carte SD ou un dossier",
    toastExternalLinkFailed: "Impossible d’ouvrir le lien dans le navigateur",
    toastInstallCancelled: "Téléchargement annulé",
    toastInstallError: "Échec du téléchargement du paquet",
    closeNotificationAria: "Fermer la notification",

    modalTitle: "Téléchargements terminés",
    modalSummary: (count) => count === 1 ? "1 paquet téléchargé." : `${count} paquets téléchargés.`,
    modalSupportText:
      "Projet développé indépendamment. Soutenir le café et les serveurs :",
    modalClose: "Fermer",

    byteUnits: ["o", "Ko", "Mo", "Go", "To"],
    speedMbUnit: "Mo/s",
    speedKbUnit: "Ko/s",
    hourShort: "h",
    minShort: "min",

    modeCatalog: "Bibliothèque",
    modeByoa: "Créer depuis ma copie",
    byoaEyebrow: "Bring Your Own Copy · Création locale",
    byoaHeading: "Créer un port depuis votre copie",
    byoaSubtitle:
      "Déposez ou choisissez votre copie légale du jeu — Parhelio la vérifie localement et génère un paquet Wii U prêt à jouer.",
    byoaDropTitle: "Déposez le fichier ou dossier du jeu ici",
    byoaDropSub: "Prend en charge dossiers, .zip, .wua (Cemu), WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Choisir un fichier…",
    byoaPickFolder: "Choisir un dossier…",
    byoaClearInput: "Effacer",
    byoaInspecting: "Analyse et vérification des fichiers…",
    byoaStatusReady: "Vérifié · Prêt à générer",
    byoaStatusNeedsExtra: "Fichier supplémentaire requis",
    byoaStatusNeedsKey: "Wii U Common Key requise",
    byoaStatusVersionMismatch: "Version incompatible",
    byoaStatusIncomplete: "Dump incomplet",
    byoaStatusBlocked: "Restriction SDK / licence",
    byoaStatusUnsupported: "Format non reconnu",
    byoaOutputFormat: "Format de sortie",
    byoaFormatWuhb: ".wuhb (Aroma · sans clé)",
    byoaFormatWup: "WUP Installer (GX2)",
    byoaFormatDecrypted: "Déchiffré (Cemu)",
    byoaAdvancedToggle: "Sources supplémentaires et clés",
    byoaSecondaryLabel: "Source secondaire (ex. Update v688 / donneur)",
    byoaAddSecondaryFile: "Ajouter un fichier…",
    byoaAddSecondaryFolder: "Ajouter un dossier…",
    byoaPatchPackLabel: "Patch pack local (.ppack, facultatif)",
    byoaPickPatchPack: "Choisir .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) ou keys.txt / otp.bin (local uniquement)",
    byoaCommonKeyPlaceholder: "Clé hex 32 caractères (facultatif)",
    byoaPickKeysFile: "Choisir keys.txt / otp.bin",
    byoaReinspect: "Revérifier",
    byoaBuildToSd: "Générer sur la carte SD",
    byoaBuildToFolder: "Générer dans le dossier",
    byoaCancelBuild: "Annuler la génération",
    byoaSelectTargetHint: "Sélectionnez une carte SD ou un dossier cible à droite.",
    byoaDesktopOnly: "La génération locale BYOA nécessite l’application bureau Parhelio Launcher.",
    byoaSupportedGames: "Jeux BYOA pris en charge",
    byoaBadgeReady: "BYOA local prêt",
    byoaBadgeBlocked: "Blocage SDK",
    byoaBlockersHeading: "Raisons de la restriction :",
    byoaPhaseInspecting: "Analyse de la source…",
    byoaPhaseDownloadingPatch: "Téléchargement du patch pack…",
    byoaPhaseExtracting: "Lecture des fichiers source…",
    byoaPhaseConverting: "Conversion des ressources…",
    byoaPhasePatching: "Application des patchs…",
    byoaPhasePackingWuhb: "Empaquetage .wuhb…",
    byoaPhasePackingWup: "Empaquetage WUP…",
    byoaPhaseCopying: "Écriture du résultat…",
    byoaPhaseVerifying: "Vérification SHA-256…",
    byoaBuildSuccessToast: "Génération terminée !",
    byoaBuildCancelledToast: "Génération annulée",
    byoaBuildErrorToast: "Échec de la génération BYOA",
    byoaEstimatedSize: "Taille estimée",

    cardBuildFromCopy: "Créer depuis ma copie",
    cardInspectCopy: "Vérifier ma copie",
    cardComingSoon: "Bientôt · Détails",
    cardBuildingBtn: (pct) => `Création ${pct}% · Ouvrir`,
    cardBuiltBadge: "Créé",
    cardInstalledBadge: "Installé",
    activityPanelTitle: "Activité de création",
    activityEmpty:
      "Sélectionnez un jeu dans la bibliothèque pour créer un paquet Wii U localement depuis votre copie légale.",
    activityOpenProgress: "Ouvrir la progression",
    activityCancel: "Annuler",
    activityClearHistory: "Effacer",
    activityOtherBuildBusy:
      "Une autre création est déjà en cours. Attendez la fin ou annulez-la d’abord.",
    modalMinimizeToBg: "Réduire",
    modalCloseKeepRunningHint: "Fermer la fenêtre (la création continue en arrière-plan)",
    modalDestinationLabel: "Destination",
    modalTargetQuickPick: "Choisir un dossier…",
    modalLegalRequirementLabel: "Copie requise",
    modalVersionsLabel: "Versions",
    modalFormatsLabel: "Formats",
    modalComingSoonTitle: "Création locale BYOA bientôt disponible",
    modalBuildAgain: "Recréer",
    modalElapsedSec: (sec) => `Terminé en ${sec} s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Dump Wii U légal de Minecraft: Wii U Edition (Jeu de base + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua (Cemu Base+Update), dossier Loadiine, .zip ou WUP chiffré (avec keys.txt / otp.bin)",
        notes:
          "Les 1 112 ressources et shaders GX2 proviennent localement de votre copie ; notre patch pack DualScreen (~8,95 Mio) ne contient aucun fichier Mojang/Nintendo.",
      },
      "buckshot-roulette": {
        requiredCopy: "Copie PC légale de Buckshot Roulette (Steam ou itch.io)",
        versions: "Édition PC Godot 4 (Windows, macOS ou Linux)",
        formats: "Dossier du jeu, .pck, .exe avec PCK intégré, macOS .app ou .zip",
        notes:
          "Textures GXT1, audio IMA-ADPCM, polices OBR8 et textes BRLOC1 sont convertis localement. Un fichier .rpx compilé localement peut être fourni dans les options avancées.",
      },
      "slime-rancher": {
        requiredCopy: "Copie PC légale de Slime Rancher (Steam ou GOG)",
        versions: "Le port Wii U requiert v1.2.2 (Steam depot 433342, Unity 2017.1.3f1) ; valide aussi l’installeur GOG .exe (ex. v1.4.3)",
        formats: "Dossier du jeu, SlimeRancher_Data, .zip ou installeur GOG InnoSetup .exe",
        notes:
          "Validateur local honnête : la génération WUP est actuellement bloquée par le runtime propriétaire Unity 5.6.5p4 Wii U / Nintendo Cafe SDK et le compilateur de shaders GX2.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Dump Nintendo Switch légal d’Animal Crossing: New Horizons",
        versions: "Switch v1.0.0 (constructeur BYOA via switch-wiiu-recomp)",
        formats: "Constructeur BYOA local bientôt disponible",
        notes:
          "Le module BYOA d’Animal Crossing: New Horizons (`switch-wiiu-recomp`) est en cours de finalisation et s’activera ici automatiquement dès son enregistrement.",
      },
    },
  },

  es: {
    brandSub: "Descargas de Wii U",
    browserPreview: "Vista web",
    switchToDark: "Cambiar a tema oscuro",
    switchToLight: "Cambiar a tema claro",
    toggleThemeAria: "Cambiar tema",
    languageAria: "Idioma de la interfaz",

    libraryEyebrow: "Nintendo Wii U",
    libraryHeading: "Biblioteca de ports",
    filterAria: "Filtro del catálogo",
    filterAll: "Todos",
    filterReady: "Listos",
    filterWip: "En desarrollo",
    searchPlaceholder: "Buscar por título o Title ID…",
    searchAria: "Buscar por título o Title ID",
    clearSearchAria: "Limpiar búsqueda",
    refreshCatalog: "Actualizar catálogo",
    catalogRefreshFailed: "No se pudo actualizar el catálogo. Se muestra la versión guardada.",
    noSearchResults: (q) => `Sin resultados para «${q}»`,

    copyTitleIdHint: "Haz clic para copiar el Title ID",
    packageFormatAria: "Formato del paquete",
    formatWuhb: ".wuhb (Aroma)",
    formatWup: "WUP GX2 (.zip)",
    wupOnlyCfwNote: "Solo WUP · requiere CFW con sigpatches",
    wipNoFiles: "En desarrollo · aún sin archivos",
    inQueue: "En cola",
    downloaded: "Descargado",
    addToQueue: "Añadir a la cola",
    installNow: "Descargar",
    installNowHint: "Descargar este paquete ahora",

    targetPanelTitle: "Guardar en",
    refreshDrives: "Actualizar",
    refreshDrivesHint: "Actualizar tarjetas SD conectadas",
    tabSdAuto: "Tarjeta SD",
    tabFolder: "Elegir ruta",
    folderTitle: "Elige la carpeta de destino",
    decryptOption: "Descifrar contenido",
    folderExplain: "Los .wuhb se guardan aquí y cada WUP se extrae en su propia carpeta.",
    decryptExplain: "El lanzador selecciona el formato WUP y guarda cada juego en su propia carpeta.",
    emptyDrivesSubTauri: "Inserta una tarjeta SD de Wii U (FAT32) o elige una ruta.",
    downloadAndDecrypt: "Descargar y descifrar",
    phaseDecrypting: "Descifrando y verificando el WUP",
    decryptComplete: "Contenido descifrado.",
    decryptWupOnly: "Solo se pueden descifrar paquetes WUP.",
    emptyDrivesTitleTauri: "No se detectó ninguna tarjeta SD",
    emptyDrivesTitleBrowser: "Escribir en SD requiere la app de escritorio",
    emptyDrivesSubBrowser:
      "En la vista web puedes elegir formatos y preparar la cola.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} libres`,
    ofTotalLabel: (total) => `de ${total}`,
    installGamePlaceholder: "install/<Juego>/",
    openSd: "Abrir SD",
    ejectSd: "Expulsar SD",
    ejectSdHint: "Desmontar y expulsar la tarjeta SD con seguridad",
    ejectNotRemovableHint: "Este volumen no es una unidad extraíble",
    changeFolder: "Cambiar carpeta…",
    chooseFolder: "Elegir carpeta…",
    openInFileManager: "Abrir en el gestor de archivos",
    folderNotSelected: "Aún no se eligió carpeta",

    queuePanelTitle: "Cola",
    clearQueue: "Vaciar",
    emptyQueuePrefix: "Elige un paquete en la biblioteca y pulsa ",
    emptyQueueAction: "«Añadir a la cola»",
    removeFromQueueAria: (title) => `Quitar ${title} de la cola`,
    totalSize: "Tamaño total",
    insufficientSpaceAlert:
      "No hay suficiente espacio libre en la tarjeta SD seleccionada.",
    tightSpaceAlert:
      "Espacio justo: extraer WUP requiere un pequeño margen libre en la SD.",

    phaseConnecting: "Preparando descarga…",
    phaseDownloadingStreams: (n) => `Descargando · ${n} flujos`,
    phaseDownloadingSingle: "Descargando archivo",
    phaseExtracting: "Extrayendo WUP",
    phaseCopying: "Copiando .wuhb",
    phaseVerifying: "Verificando archivos",
    phaseDone: "Listo",
    phaseCancelled: "Cancelado",
    phaseError: "Error de descarga",
    phaseProcessing: "Procesando…",
    filesProgress: (cur, tot) => `${cur}/${tot} arch.`,
    statusDone: "Listo",
    openFolder: "Abrir carpeta",
    safeEjectSd: "Expulsar SD con seguridad",
    cancelInstall: "Cancelar descarga",
    installToSd: "Descargar en la tarjeta SD",
    installToFolder: "Descargar en la carpeta",

    backToLauncherPage: "Volver a la página del launcher",
    supportLabel: "Apoyar el proyecto",

    toastDrivesFailed: "No se pudo obtener la lista de unidades",
    toastOpenFolderDesktopOnly: (path) =>
      `Abrir «${path}» está disponible en la aplicación de escritorio`,
    toastOpenFolderFailed: (err) => `No se pudo abrir la carpeta: ${err}`,
    toastFolderPickerDesktopOnly:
      "El selector de carpetas está disponible en Parhelio Launcher de escritorio",
    toastFolderPickerFailed: (err) => `Error al elegir carpeta: ${err}`,
    toastEjectDesktopOnly:
      "La expulsión segura está disponible en la app de escritorio",
    toastFinishBeforeEject: "Termina o cancela primero la descarga",
    toastEjected: (name) => `Unidad «${name}» expulsada con seguridad`,
    toastEjectFailed: (err) => `No se pudo expulsar la SD: ${err}`,
    toastInstallDesktopOnly: "Las descargas están disponibles en la aplicación",
    toastSelectTargetFirst:
      "Selecciona primero una tarjeta SD o carpeta de destino",
    toastInsufficientSpace: "No hay suficiente espacio libre en la tarjeta SD",
    toastAddedBrowserOnly:
      "Añadido a la cola. Las descargas reales funcionan en la app de escritorio.",
    toastAddedSelectTarget:
      "Añadido a la cola — elige una tarjeta SD o carpeta",
    toastExternalLinkFailed: "No se pudo abrir el enlace en el navegador",
    toastInstallCancelled: "Descarga cancelada",
    toastInstallError: "No se pudo descargar el paquete",
    closeNotificationAria: "Cerrar notificación",

    modalTitle: "Descargas finalizadas",
    modalSummary: (count) => count === 1 ? "1 paquete descargado." : `${count} paquetes descargados.`,
    modalSupportText:
      "Proyecto desarrollado de forma independiente. Apoyar café y servidores:",
    modalClose: "Cerrar",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "h",
    minShort: "m",

    modeCatalog: "Biblioteca",
    modeByoa: "Crear desde mi copia",
    byoaEyebrow: "Bring Your Own Copy · Constructor local",
    byoaHeading: "Crear port desde tu copia legal",
    byoaSubtitle:
      "Arrastra o elige tu copia legal del juego — Parhelio la verifica localmente y genera un paquete de Wii U listo para jugar.",
    byoaDropTitle: "Arrastra aquí el archivo o carpeta del juego",
    byoaDropSub: "Compatible con carpetas, .zip, .wua (Cemu), WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Elegir archivo…",
    byoaPickFolder: "Elegir carpeta…",
    byoaClearInput: "Limpiar",
    byoaInspecting: "Inspeccionando y verificando archivos…",
    byoaStatusReady: "Verificado · Listo para crear",
    byoaStatusNeedsExtra: "Falta archivo adicional",
    byoaStatusNeedsKey: "Se requiere Wii U Common Key",
    byoaStatusVersionMismatch: "Versión incompatible",
    byoaStatusIncomplete: "Volcado incompleto",
    byoaStatusBlocked: "Restricción de SDK / licencia",
    byoaStatusUnsupported: "Formato no reconocido",
    byoaOutputFormat: "Formato de salida",
    byoaFormatWuhb: ".wuhb (Aroma · sin claves)",
    byoaFormatWup: "WUP Installer (GX2)",
    byoaFormatDecrypted: "Descifrado (Cemu)",
    byoaAdvancedToggle: "Entradas adicionales y claves",
    byoaSecondaryLabel: "Entrada secundaria (ej. Update v688 / donante)",
    byoaAddSecondaryFile: "Añadir archivo…",
    byoaAddSecondaryFolder: "Añadir carpeta…",
    byoaPatchPackLabel: "Archivo .ppack local (opcional)",
    byoaPickPatchPack: "Elegir .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) o keys.txt / otp.bin (solo local)",
    byoaCommonKeyPlaceholder: "Clave hex de 32 caracteres (opcional)",
    byoaPickKeysFile: "Elegir keys.txt / otp.bin",
    byoaReinspect: "Volver a verificar",
    byoaBuildToSd: "Crear en tarjeta SD",
    byoaBuildToFolder: "Crear en carpeta",
    byoaCancelBuild: "Cancelar creación",
    byoaSelectTargetHint: "Selecciona una tarjeta SD o carpeta de destino a la derecha.",
    byoaDesktopOnly: "La creación local BYOA requiere la app de escritorio Parhelio Launcher.",
    byoaSupportedGames: "Juegos BYOA compatibles",
    byoaBadgeReady: "BYOA local listo",
    byoaBadgeBlocked: "Bloqueo SDK",
    byoaBlockersHeading: "Motivos de la restricción:",
    byoaPhaseInspecting: "Analizando origen…",
    byoaPhaseDownloadingPatch: "Descargando paquete de parches…",
    byoaPhaseExtracting: "Leyendo archivos fuente…",
    byoaPhaseConverting: "Convirtiendo recursos…",
    byoaPhasePatching: "Aplicando parches…",
    byoaPhasePackingWuhb: "Empaquetando .wuhb…",
    byoaPhasePackingWup: "Empaquetando WUP…",
    byoaPhaseCopying: "Escribiendo salida…",
    byoaPhaseVerifying: "Verificando SHA-256…",
    byoaBuildSuccessToast: "¡Paquete creado con éxito!",
    byoaBuildCancelledToast: "Creación cancelada",
    byoaBuildErrorToast: "Error al crear paquete BYOA",
    byoaEstimatedSize: "Tamaño estimado",

    cardBuildFromCopy: "Crear desde mi copia",
    cardInspectCopy: "Verificar copia",
    cardComingSoon: "Pronto · Detalles",
    cardBuildingBtn: (pct) => `Creando ${pct}% · Abrir`,
    cardBuiltBadge: "Creado",
    cardInstalledBadge: "Instalado",
    activityPanelTitle: "Actividad de creación",
    activityEmpty:
      "Elige un juego en la biblioteca para generar el paquete de Wii U localmente desde tu copia legal.",
    activityOpenProgress: "Ver progreso",
    activityCancel: "Cancelar",
    activityClearHistory: "Vaciar",
    activityOtherBuildBusy:
      "Ya hay otra creación en curso. Espera a que termine o cancélala primero.",
    modalMinimizeToBg: "Minimizar",
    modalCloseKeepRunningHint: "Cerrar ventana (la creación continúa en segundo plano)",
    modalDestinationLabel: "Destino",
    modalTargetQuickPick: "Elegir carpeta…",
    modalLegalRequirementLabel: "Copia requerida",
    modalVersionsLabel: "Versiones",
    modalFormatsLabel: "Formatos",
    modalComingSoonTitle: "Constructor local BYOA próximamente",
    modalBuildAgain: "Crear de nuevo",
    modalElapsedSec: (sec) => `Listo en ${sec} s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Copia original de Wii U de Minecraft: Wii U Edition (Base + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua (Cemu Base+Update), carpeta Loadiine, .zip o WUP cifrado (con keys.txt / otp.bin)",
        notes:
          "Los 1.112 recursos y shaders GX2 se extraen localmente de tu copia; nuestro patch pack DualScreen (~8,95 MiB) no contiene archivos de Mojang ni Nintendo.",
      },
      "buckshot-roulette": {
        requiredCopy: "Copia legal de PC de Buckshot Roulette (Steam o itch.io)",
        versions: "Versión PC Godot 4 (Windows, macOS o Linux)",
        formats: "Carpeta del juego, .pck, .exe con PCK incrustado, macOS .app o .zip",
        notes:
          "Texturas GXT1, audio IMA-ADPCM, fuentes OBR8 y textos BRLOC1 se convierten localmente. Puedes adjuntar un .rpx compilado localmente en opciones avanzadas.",
      },
      "slime-rancher": {
        requiredCopy: "Copia legal de PC de Slime Rancher (Steam o GOG)",
        versions: "El port de Wii U requiere v1.2.2 (Steam depot 433342, Unity 2017.1.3f1); también inspecciona instaladores GOG .exe (ej. v1.4.3)",
        formats: "Carpeta del juego, SlimeRancher_Data, .zip o instalador GOG InnoSetup .exe",
        notes:
          "Validador local transparente: la creación automática de WUP está bloqueada por el runtime propietario Unity 5.6.5p4 Wii U / Nintendo Cafe SDK y el compilador de shaders GX2.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Volcado legal de Nintendo Switch de Animal Crossing: New Horizons",
        versions: "Switch v1.0.0 (constructor BYOA mediante switch-wiiu-recomp)",
        formats: "Constructor local BYOA próximamente",
        notes:
          "El constructor BYOA de Animal Crossing: New Horizons (`switch-wiiu-recomp`) se está finalizando por separado y se activará aquí automáticamente al registrarse.",
      },
    },
  },

  ja: {
    brandSub: "Wii U ダウンロード",
    browserPreview: "Webプレビュー",
    switchToDark: "ダークテーマに切替",
    switchToLight: "ライトテーマに切替",
    toggleThemeAria: "テーマ切替",
    languageAria: "表示言語",

    libraryEyebrow: "Nintendo Wii U",
    libraryHeading: "ポートライブラリ",
    filterAria: "カタログフィルター",
    filterAll: "すべて",
    filterReady: "利用可能",
    filterWip: "開発中",
    searchPlaceholder: "タイトルまたは Title ID で検索…",
    searchAria: "タイトルまたは Title ID で検索",
    clearSearchAria: "検索をクリア",
    refreshCatalog: "カタログを更新",
    catalogRefreshFailed: "カタログを更新できませんでした。保存済みのバージョンを表示しています。",
    noSearchResults: (q) => `「${q}」に一致する項目はありません`,

    copyTitleIdHint: "クリックして Title ID をコピー",
    packageFormatAria: "パッケージ形式",
    formatWuhb: ".wuhb (Aroma)",
    formatWup: "WUP GX2 (.zip)",
    wupOnlyCfwNote: "WUP専用 · sigpatches対応CFWが必要",
    wipNoFiles: "開発中 · 配布ファイル準備中",
    inQueue: "キュー済み",
    downloaded: "ダウンロード済み",
    addToQueue: "キューに追加",
    installNow: "ダウンロード",
    installNowHint: "このパッケージを今すぐダウンロード",

    targetPanelTitle: "保存先",
    refreshDrives: "更新",
    refreshDrivesHint: "接続中のSDカード一覧を更新",
    tabSdAuto: "SDカード",
    tabFolder: "保存先を指定",
    folderTitle: "保存先フォルダーを選択",
    decryptOption: "内容を復号する",
    folderExplain: ".wuhb はここに保存し、WUP はゲーム別に展開します。",
    decryptExplain: "WUP 形式を選択し、ゲームごとに別のフォルダーに保存します。",
    emptyDrivesSubTauri: "Wii U の SD カード（FAT32）を挿入するか、保存先を指定してください。",
    downloadAndDecrypt: "ダウンロードして復号",
    phaseDecrypting: "WUPを復号・検証中",
    decryptComplete: "内容を復号しました。",
    decryptWupOnly: "復号できるのは WUP パッケージのみです。",
    emptyDrivesTitleTauri: "SDカードが見つかりません",
    emptyDrivesTitleBrowser: "SD書き込みはデスクトップ版で利用可能",
    emptyDrivesSubBrowser:
      "ブラウザ版では形式の選択とキューの作成を確認できます。",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `空き ${free}`,
    ofTotalLabel: (total) => `/ ${total}`,
    installGamePlaceholder: "install/<ゲーム>/",
    openSd: "SDを開く",
    ejectSd: "SDを取り出す",
    ejectSdHint: "SDカードを安全に取り外す",
    ejectNotRemovableHint: "このボリュームはリムーバブルメディアではありません",
    changeFolder: "フォルダを変更…",
    chooseFolder: "フォルダを選択…",
    openInFileManager: "ファイルマネージャーで開く",
    folderNotSelected: "フォルダが未選択です",

    queuePanelTitle: "キュー",
    clearQueue: "クリア",
    emptyQueuePrefix: "ライブラリからパッケージを選び、",
    emptyQueueAction: "「キューに追加」を押してください",
    removeFromQueueAria: (title) => `${title} をキューから削除`,
    totalSize: "合計サイズ",
    insufficientSpaceAlert:
      "選択したSDカードの空き容量が不足しています。",
    tightSpaceAlert:
      "空き容量がわずかです：WUPの展開には少し余裕が必要です。",

    phaseConnecting: "ダウンロード準備中…",
    phaseDownloadingStreams: (n) => `ダウンロード中 · ${n}並列`,
    phaseDownloadingSingle: "ダウンロード中",
    phaseExtracting: "WUP を展開中",
    phaseCopying: ".wuhb をコピー中",
    phaseVerifying: "整合性を確認中",
    phaseDone: "完了",
    phaseCancelled: "キャンセル",
    phaseError: "ダウンロード失敗",
    phaseProcessing: "処理中…",
    filesProgress: (cur, tot) => `${cur}/${tot} 件`,
    statusDone: "完了",
    openFolder: "フォルダを開く",
    safeEjectSd: "SDを安全に取り出す",
    cancelInstall: "ダウンロードを中止",
    installToSd: "SD カードにダウンロード",
    installToFolder: "フォルダーにダウンロード",

    backToLauncherPage: "ランチャーページへ戻る",
    supportLabel: "プロジェクトを支援",

    toastDrivesFailed: "ドライブ一覧の取得に失敗しました",
    toastOpenFolderDesktopOnly: (path) =>
      `「${path}」を開く機能はデスクトップ版で利用できます`,
    toastOpenFolderFailed: (err) => `フォルダを開けませんでした: ${err}`,
    toastFolderPickerDesktopOnly:
      "フォルダ選択はデスクトップ版 Parhelio Launcher で利用できます",
    toastFolderPickerFailed: (err) => `フォルダ選択エラー: ${err}`,
    toastEjectDesktopOnly: "安全な取り外しはデスクトップ版で利用できます",
    toastFinishBeforeEject: "先にダウンロードを完了または中止してください",
    toastEjected: (name) => `「${name}」を安全に取り外しました`,
    toastEjectFailed: (err) => `SDの取り外しに失敗しました: ${err}`,
    toastInstallDesktopOnly: "ダウンロードにはデスクトップアプリが必要です",
    toastSelectTargetFirst: "先にSDカードまたは保存先フォルダを選択してください",
    toastInsufficientSpace: "選択したSDカードの空き容量が不足しています",
    toastAddedBrowserOnly:
      "キューに追加しました。実際のダウンロードとSD書き込みはデスクトップ版で行えます。",
    toastAddedSelectTarget:
      "キューに追加しました — SDカードまたはフォルダを選択してください",
    toastExternalLinkFailed: "ブラウザでリンクを開けませんでした",
    toastInstallCancelled: "ダウンロードを中止しました",
    toastInstallError: "パッケージのダウンロードに失敗しました",
    closeNotificationAria: "通知を閉じる",

    modalTitle: "ダウンロード完了",
    modalSummary: (count) => `${count} 件のパッケージをダウンロードしました。`,
    modalSupportText:
      "本プロジェクトは個人で開発・運営しています。コーヒー代・サーバー代の支援:",
    modalClose: "閉じる",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "時間",
    minShort: "分",

    modeCatalog: "ライブラリ",
    modeByoa: "手元のソフトから作成",
    byoaEyebrow: "Bring Your Own Copy · ローカルビルド",
    byoaHeading: "正規コピーから Wii U 版を作成",
    byoaSubtitle:
      "お手持ちの正規ゲームデータをドラッグ＆ドロップまたは選択すると、ローカルで検証して Wii U 用パッケージを作成します。",
    byoaDropTitle: "ゲームのファイルまたはフォルダをここにドロップ",
    byoaDropSub: "フォルダ、.zip、.wua (Cemu)、WUP、.pck、.exe、.app、.wuhb に対応",
    byoaPickFile: "ファイルを選択…",
    byoaPickFolder: "フォルダを選択…",
    byoaClearInput: "クリア",
    byoaInspecting: "ファイルを検証中…",
    byoaStatusReady: "検証済み · ビルド可能",
    byoaStatusNeedsExtra: "追加ファイルが必要",
    byoaStatusNeedsKey: "Wii U Common Key が必要",
    byoaStatusVersionMismatch: "バージョン不一致",
    byoaStatusIncomplete: "ファイルが不足しています",
    byoaStatusBlocked: "SDK / 権利上の制限",
    byoaStatusUnsupported: "未対応の形式",
    byoaOutputFormat: "出力形式",
    byoaFormatWuhb: ".wuhb (Aroma · キー不要)",
    byoaFormatWup: "WUP Installer (GX2)",
    byoaFormatDecrypted: "復号済み (Cemu)",
    byoaAdvancedToggle: "追加ファイル・キー設定",
    byoaSecondaryLabel: "追加ソース（例: Update v688 / ドナー）",
    byoaAddSecondaryFile: "ファイルを追加…",
    byoaAddSecondaryFolder: "フォルダを追加…",
    byoaPatchPackLabel: "ローカル .ppack を指定（任意）",
    byoaPickPatchPack: ".ppack を選択…",
    byoaCommonKeyLabel: "Wii U Common Key（32桁HEX）または keys.txt / otp.bin（ローカル処理のみ）",
    byoaCommonKeyPlaceholder: "32桁のHEXキー（任意）",
    byoaPickKeysFile: "keys.txt / otp.bin を選択",
    byoaReinspect: "再検証",
    byoaBuildToSd: "ビルドしてSDに保存",
    byoaBuildToFolder: "フォルダにビルド",
    byoaCancelBuild: "ビルドを中止",
    byoaSelectTargetHint: "右側で保存先のSDカードまたはフォルダを選択してください。",
    byoaDesktopOnly: "ローカル BYOA ビルドはデスクトップ版 Parhelio Launcher で利用できます。",
    byoaSupportedGames: "対応 BYOA タイトル",
    byoaBadgeReady: "ローカル作成対応",
    byoaBadgeBlocked: "SDK制限あり",
    byoaBlockersHeading: "自動ビルドが制限されている理由:",
    byoaPhaseInspecting: "ソースを確認中…",
    byoaPhaseDownloadingPatch: "パッチパックを取得中…",
    byoaPhaseExtracting: "ソースを読み込み中…",
    byoaPhaseConverting: "アセットを変換中…",
    byoaPhasePatching: "パッチを適用中…",
    byoaPhasePackingWuhb: ".wuhb を作成中…",
    byoaPhasePackingWup: "WUP を作成中…",
    byoaPhaseCopying: "出力先へ書き込み中…",
    byoaPhaseVerifying: "SHA-256 を検証中…",
    byoaBuildSuccessToast: "ビルドが完了しました！",
    byoaBuildCancelledToast: "ビルドを中止しました",
    byoaBuildErrorToast: "BYOA ビルドに失敗しました",
    byoaEstimatedSize: "予想サイズ",

    cardBuildFromCopy: "手元のソフトから作成",
    cardInspectCopy: "コピーを検証",
    cardComingSoon: "準備中 · 詳細",
    cardBuildingBtn: (pct) => `ビルド中 ${pct}% · 開く`,
    cardBuiltBadge: "作成済み",
    cardInstalledBadge: "保存済み",
    activityPanelTitle: "ビルド状況",
    activityEmpty:
      "ライブラリからタイトルを選ぶと、お手元の正規コピーからローカルで Wii U 版を作成できます。",
    activityOpenProgress: "進行状況を開く",
    activityCancel: "中止",
    activityClearHistory: "履歴を消去",
    activityOtherBuildBusy:
      "別のビルドが実行中です。完了を待つか中止してから実行してください。",
    modalMinimizeToBg: "バックグラウンドへ",
    modalCloseKeepRunningHint: "ウィンドウを閉じる（ビルドはバックグラウンドで継続）",
    modalDestinationLabel: "保存先",
    modalTargetQuickPick: "フォルダを選択…",
    modalLegalRequirementLabel: "必要なソフト",
    modalVersionsLabel: "対応バージョン",
    modalFormatsLabel: "対応形式",
    modalComingSoonTitle: "ローカル BYOA ビルダーは近日対応予定",
    modalBuildAgain: "もう一度ビルド",
    modalElapsedSec: (sec) => `${sec} 秒で完了`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "正規 Wii U 版 Minecraft: Wii U Edition のダンプ（本体 + Update v688）",
        versions: "Update v688 · EUR (AUMP) / USA (AUME) / JPN (AUMJ)",
        formats: ".wua（Cemu 本体＋更新統合）、Loadiine フォルダ、.zip、暗号化 WUP（keys.txt / otp.bin 使用）",
        notes:
          "1,112 個のアセットと GX2 シェーダーはお手元のソフトからローカルで抽出されます。DualScreen パッチパック（約8.95 MiB）に Mojang / 任天堂の資産は含まれません。",
      },
      "buckshot-roulette": {
        requiredCopy: "正規 PC 版 Buckshot Roulette（Steam または itch.io）",
        versions: "Godot 4 PC 版（Windows / macOS / Linux）",
        formats: "ゲームフォルダ、.pck、PCK 内蔵 .exe、macOS .app、.zip",
        notes:
          "GXT1 テクスチャ、IMA-ADPCM 音声、OBR8 フォント、BRLOC1 テキストをローカルで変換します。詳細設定からローカルビルドした .rpx も指定可能です。",
      },
      "slime-rancher": {
        requiredCopy: "正規 PC 版 Slime Rancher（Steam または GOG）",
        versions: "Wii U 版には v1.2.2（Steam depot 433342 / Unity 2017.1.3f1）が必要。GOG .exe（例: v1.4.3）の検証にも対応",
        formats: "ゲームフォルダ、SlimeRancher_Data、.zip、GOG InnoSetup .exe",
        notes:
          "ローカル検証ツール：自動 WUP 出力は Unity 5.6.5p4 Wii U / Nintendo Cafe SDK ランタイムおよび GX2 シェーダーコンパイラの権利制約により現在ブロックされています。",
      },
      "animal-crossing-nh": {
        requiredCopy: "正規 Nintendo Switch 版 あつまれ どうぶつの森 のダンプ",
        versions: "Switch v1.0.0（switch-wiiu-recomp によるローカルビルド準備中）",
        formats: "ローカル BYOA ビルダー近日公開予定",
        notes:
          "あつまれ どうぶつの森 の BYOA ビルダー（switch-wiiu-recomp）は別モジュールとして準備中で、登録され次第このモーダルで自動的に利用可能になります。",
      },
    },
  },
};

function isSupportedLocale(value: string | null): value is Locale {
  return (
    value === "ru" ||
    value === "en" ||
    value === "de" ||
    value === "fr" ||
    value === "es" ||
    value === "ja"
  );
}

function mapLanguageTagToLocale(tag: string): Locale | null {
  const base = tag.trim().toLowerCase().split(/[-_]/)[0];
  if (base === "ru" || base === "be" || base === "kk" || base === "uk") {
    return "ru";
  }
  if (base === "de") return "de";
  if (base === "fr") return "fr";
  if (base === "es") return "es";
  if (base === "ja") return "ja";
  if (base === "en") return "en";
  return null;
}

export function detectInitialLocale(): Locale {
  try {
    const saved = window.localStorage.getItem(LOCALE_STORAGE_KEY);
    if (isSupportedLocale(saved)) return saved;
  } catch {
    // ignore storage errors
  }

  if (typeof navigator !== "undefined") {
    const candidates =
      Array.isArray(navigator.languages) && navigator.languages.length > 0
        ? navigator.languages
        : navigator.language
          ? [navigator.language]
          : [];

    for (const tag of candidates) {
      const mapped = mapLanguageTagToLocale(tag);
      if (mapped) return mapped;
    }
  }

  return "en";
}

export function saveLocale(locale: Locale): void {
  try {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    // ignore storage errors
  }
}

export function formatBytes(bytes: number, t: LauncherStrings): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return `0 ${t.byteUnits[0]}`;
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < t.byteUnits.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const digits = value >= 100 || idx === 0 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${t.byteUnits[idx]}`;
}

export function formatSpeed(bytesPerSec: number, t: LauncherStrings): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) {
    return `0.0 ${t.speedMbUnit}`;
  }
  const mbps = bytesPerSec / (1024 * 1024);
  if (mbps >= 100) return `${mbps.toFixed(0)} ${t.speedMbUnit}`;
  if (mbps >= 1) return `${mbps.toFixed(1)} ${t.speedMbUnit}`;
  const kbps = bytesPerSec / 1024;
  return `${kbps.toFixed(0)} ${t.speedKbUnit}`;
}

export function formatEta(
  seconds: number | null,
  t: LauncherStrings,
): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) return "—";
  const total = Math.round(seconds);
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  if (mins >= 60) {
    const hrs = Math.floor(mins / 60);
    const remMins = mins % 60;
    return `${hrs}${t.hourShort} ${String(remMins).padStart(2, "0")}${t.minShort}`;
  }
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}
