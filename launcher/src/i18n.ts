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

const ruFilePlural = new Intl.PluralRules("ru");

function formatRuFiles(count: number): string {
  const rule = ruFilePlural.select(count);
  if (rule === "one") return `${count} файл`;
  if (rule === "few") return `${count} файла`;
  return `${count} файлов`;
}

export interface LauncherStrings {
  // Topbar
  browserPreview: string;
  switchToDark: string;
  switchToLight: string;
  toggleThemeAria: string;
  languageAria: string;

  // Catalog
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

  // Target panel
  targetPanelTitle: string;
  refreshDrives: string;
  refreshDrivesHint: string;
  tabSdAuto: string;
  tabFolder: string;
  folderTitle: string;
  emptyDrivesSubTauri: string;
  emptyDrivesTitleTauri: string;
  emptyDrivesTitleBrowser: string;
  emptyDrivesSubBrowser: string;
  wiiuSdBadge: string;
  freeLabel: (free: string) => string;
  ofTotalLabel: (total: string) => string;
  openSd: string;
  ejectSd: string;
  ejectSdHint: string;
  ejectNotRemovableHint: string;
  changeFolder: string;
  chooseFolder: string;
  openInFileManager: string;
  folderNotSelected: string;

  // Status & actions
  phaseDone: string;
  phaseCancelled: string;
  phaseError: string;
  phaseProcessing: string;
  openFolder: string;
  safeEjectSd: string;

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
  toastFinishBeforeClose: string;
  toastEjected: (name: string) => string;
  toastEjectFailed: (err: string) => string;
  toastSelectTargetFirst: string;
  toastInsufficientSpace: string;
  toastExternalLinkFailed: string;
  closeNotificationAria: string;

  // Completion modal
  modalSupportText: string;
  modalClose: string;

  // Units
  byteUnits: [string, string, string, string, string];
  speedMbUnit: string;
  speedKbUnit: string;
  hourShort: string;
  minShort: string;

  // Local copy builder
  byoaDropTitle: string;
  byoaMinecraftDropTitle: string;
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
  byoaCommonKeyShort: string;
  byoaCommonKeyPlaceholder: string;
  byoaPickKeysFile: string;
  byoaChangeKey: string;
  gameSummaries: Record<string, string>;
  byoaReinspect: string;
  byoaBuildToSd: string;
  byoaBuildToFolder: string;
  byoaCancelBuild: string;
  byoaDesktopOnly: string;
  byoaBlockersHeading: string;
  byoaPhaseInspecting: string;
  byoaPhaseDownloadingPatch: string;
  byoaPhaseExtracting: string;
  byoaPhaseConverting: string;
  byoaPhasePatching: string;
  byoaPhasePackingWuhb: string;
  byoaPhasePackingWuhbSd: string;
  byoaPhasePackingWup: string;
  byoaPhasePackingWupSd: string;
  byoaPhaseCopying: string;
  byoaPhaseCopyingSd: string;
  byoaPhaseVerifying: string;
  byoaPhaseVerifyingSd: string;
  byoaPhaseDescInspecting: string;
  byoaPhaseDescDownloadingPatch: string;
  byoaPhaseDescExtracting: string;
  byoaPhaseDescConverting: string;
  byoaPhaseDescPatching: string;
  byoaPhaseDescPackingWuhb: string;
  byoaPhaseDescPackingWuhbSd: string;
  byoaPhaseDescPackingWup: string;
  byoaPhaseDescPackingWupSd: string;
  byoaPhaseDescCopying: string;
  byoaPhaseDescCopyingSd: string;
  byoaPhaseDescVerifying: string;
  byoaPhaseDescVerifyingSd: string;
  byoaBuildSuccessToast: string;
  byoaBuildCancelledToast: string;
  byoaBuildErrorToast: string;
  byoaEstimatedSize: string;
  byoaStandaloneIntros: Record<string, string>;
  byoaAcceptedFormatsShort: Record<string, string>;
  byoaTargetSdWuhbHint: (filename: string) => string;
  byoaTargetFolderFileHint: (filename: string) => string;
  byoaUnpackedFolderHint: string;
  byoaWiiuKeyHint: string;
  byoaWiiuKeyModeFile: string;
  byoaWrongGameMismatch: (expectedTitle: string, detectedTitle: string) => string;
  byoaMinecraftNeedsUpdateHint: string;
  byoaMinecraftNeedsBaseHint: string;
  byoaNeedsExtraHint: string;
  byoaNeedsCommonKeyHint: string;
  byoaMinecraftVersionHint: string;
  byoaVersionMismatchHint: string;
  byoaIncompleteHint: string;
  byoaBlockedHint: string;
  byoaUnsupportedMinecraft: string;
  byoaUnsupportedBuckshot: string;
  byoaUnsupportedSlime: string;
  byoaUnsupportedGeneric: string;
  byoaBuildRunningNote: string;
  byoaErrorExplainDiskSpace: string;
  byoaErrorExplainWiiuKey: string;
  byoaErrorExplainWiiuKeyNoWuhb: string;
  byoaErrorExplainWrongCopy: string;
  byoaErrorExplainNetwork: string;
  byoaErrorExplainGeneric: string;
  byoaExtraAttachedLabel: (count: number) => string;

  // Per-Game Modal, Card & Background Activity
  cardBuildFromCopy: string;
  cardInspectCopy: string;
  cardComingSoon: string;
  cardBuildingBtn: (pct: number) => string;
  activityPanelTitle: string;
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

  // ACNH Builder
  acnhBuilderPill: string;
  acnhAcceptedFormatsHint: string;
  acnhOpenBuilderBtn: string;
  acnhStandaloneTitle: string;
  acnhStandaloneSub: string;
  acnhStandaloneIntro: string;
  acnhModalTitle: string;
  acnhModalSubtitle: string;
  acnhCloseBuilderAria: string;
  acnhCloseWarningActive: string;

  // Fast Update & Cache
  acnhFastCardTitle: string;
  acnhFastCardSub: string;
  acnhFastUseCacheBtn: string;
  acnhFastUsingCacheBadge: string;
  acnhFastSwitchToCopyBtn: string;
  acnhFastUpdateBtn: string;
  acnhCacheStatusMeta: (size: string) => string;
  acnhClearCacheBtn: string;
  acnhClearCacheDone: string;
  acnhClearCacheFailed: (err: string) => string;

  // Step 1: Game Copy
  acnhStep1Title: string;
  acnhDropTitle: string;
  acnhDropTitleActive: string;
  acnhDropFormats: string;
  acnhPickFileBtn: string;
  acnhPickFolderBtn: string;
  acnhPickFileDialogTitle: string;
  acnhPickFolderDialogTitle: string;
  acnhChangeSourceBtn: string;
  acnhInspectingSource: string;
  acnhSourceValidBadge: string;
  acnhSourceInvalidBadge: string;
  acnhSourceNeedsKeysBadge: string;
  acnhEstimatedSizeLabel: (size: string) => string;
  acnhFormatLabel: (fmt: string) => string;
  acnhInspectError: (err: string) => string;
  acnhDesktopOnlyNotice: string;

  // Switch prod.keys
  acnhProdKeysTitle: string;
  acnhProdKeysAutoDetected: string;
  acnhProdKeysMissingHint: string;
  acnhProdKeysBrowseBtn: string;
  acnhProdKeysDialogTitle: string;
  acnhProdKeysPlaceholder: string;

  // Step 2: Target & Wii U Key
  acnhStep2Title: string;
  acnhStep2LockedBtn: string;
  acnhStep2LockedHint: string;
  acnhTargetTabSd: string;
  acnhTargetTabFolder: string;
  acnhUnpackedOption: string;
  acnhTargetSdHint: (folderName: string) => string;
  acnhTargetFolderHint: (folderName: string) => string;
  acnhTargetUnpackedHint: string;
  acnhPackageWupLabel: string;
  acnhPackageUnpackedLabel: string;
  acnhOtpTitle: string;
  acnhOtpHint: string;
  acnhOtpAutoFound: string;
  acnhOtpBrowseBtn: string;
  acnhOtpDialogTitle: string;
  acnhOtpModeFile: string;
  acnhOtpModeHex: string;
  acnhOtpFilePlaceholder: string;
  acnhOtpHexPlaceholder: string;
  acnhOtpShowKeyAria: string;
  acnhOtpHideKeyAria: string;
  acnhOtpInvalidHex: string;
  acnhOtpReady: string;
  acnhOtpEditBtn: string;
  acnhInsufficientSdSpace: (need: string, free: string) => string;

  // Step 3: Build Action & Progress Stages
  acnhStep3Title: string;
  acnhStep3LockedHint: string;
  acnhStartBuildBtn: string;
  acnhStartBuildUnpackedBtn: string;
  acnhCancelBuildBtn: string;
  acnhCancellingBtn: string;
  acnhBuildRunningNote: string;
  acnhFastRunningNote: string;
  acnhElapsedLabel: string;
  acnhStageCounter: (current: number, total: number) => string;
  acnhStageInspecting: string;
  acnhStageDownloadingKit: string;
  acnhStageExtractingSwitch: string;
  acnhStageLiftingCode: string;
  acnhStageCompilingRpls: string;
  acnhStageCompilingShaders: string;
  acnhStageConvertingRomfs: string;
  acnhStageStagingTitle: string;
  acnhStagePackingWup: string;
  acnhStageVerifyingWup: string;
  acnhStageCopyingSd: string;
  acnhStageCopyingFiles: string;
  acnhCopyPassWritingSd: string;
  acnhCopyPassWritingFiles: string;
  acnhCopyPassVerifyingSd: string;
  acnhCopyPassVerifyingFiles: string;
  acnhStageDescPackingWup: string;
  acnhStageDescVerifyingWup: string;
  acnhStageDescCopyingSd: string;
  acnhStageDescCopyingFiles: string;
  acnhStageDone: string;
  acnhStageCancelled: string;
  acnhStageError: string;
  acnhStageUnknown: string;

  // Build Result & Toasts
  acnhBuildDoneTitle: string;
  acnhBuildDoneRuntimeUpdate: string;
  acnhBuildDoneMeta: (files: number, size: string, elapsed: string) => string;
  acnhBuildErrorTitle: string;
  acnhErrorStageLabel: (stage: string) => string;
  acnhErrorExplainPythonKit: string;
  acnhErrorExplainDiskSpace: string;
  acnhErrorExplainNetwork: string;
  acnhErrorExplainOtpKey: string;
  acnhErrorExplainProdKeys: string;
  acnhErrorExplainVersion: string;
  acnhErrorExplainPermission: string;
  acnhErrorExplainGeneric: string;
  acnhErrorTechnicalDetails: string;
  acnhErrorCopyLogBtn: string;
  acnhErrorLogCopied: string;
  acnhErrorOpenLogsBtn: string;
  acnhErrorRetryBtn: string;
  acnhErrorClearAndRetryBtn: string;
  acnhBuildCancelledTitle: string;
  acnhBuildAgainBtn: string;
  acnhToastBuildCancelled: string;
  acnhToastBuildDone: string;
  acnhToastBuildFailed: string;
  acnhToastKeysLoaded: (files: string) => string;
  acnhToastPickFailed: (err: string) => string;
}

export const TRANSLATIONS: Record<Locale, LauncherStrings> = {
  ru: {
    browserPreview: "В браузере",
    switchToDark: "Переключить на тёмную тему",
    switchToLight: "Переключить на светлую тему",
    toggleThemeAria: "Переключить тему",
    languageAria: "Язык интерфейса",

    libraryHeading: "Библиотека портов",
    filterAria: "Фильтр каталога",
    filterAll: "Все",
    filterReady: "Готовые",
    filterWip: "В разработке",
    searchPlaceholder: "Поиск…",
    searchAria: "Поиск",
    clearSearchAria: "Очистить поиск",
    refreshCatalog: "Обновить каталог",
    catalogRefreshFailed: "Не удалось получить свежий каталог. Показана сохранённая версия.",
    noSearchResults: (q) => `Ничего не найдено по запросу «${q}»`,

    targetPanelTitle: "Куда сохранить",
    refreshDrives: "Обновить",
    refreshDrivesHint: "Обновить список подключённых SD-карт",
    tabSdAuto: "SD-карта",
    tabFolder: "Выбрать путь",
    folderTitle: "Выберите папку назначения",
    emptyDrivesSubTauri: "Вставьте SD-карту Wii U (FAT32) или выберите путь вручную.",
    emptyDrivesTitleTauri: "SD-карта не обнаружена",
    emptyDrivesTitleBrowser: "Запись на SD доступна в приложении",
    emptyDrivesSubBrowser:
      "В браузере можно выбрать формат пакета и проверить локальную сборку.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `Свободно ${free}`,
    ofTotalLabel: (total) => `из ${total}`,
    openSd: "Открыть SD",
    ejectSd: "Извлечь SD",
    ejectSdHint: "Безопасно размонтировать и извлечь SD-карту",
    ejectNotRemovableHint: "Этот том не является съёмным накопителем",
    changeFolder: "Изменить папку…",
    chooseFolder: "Выбрать папку…",
    openInFileManager: "Открыть в проводнике / Finder",
    folderNotSelected: "Папка пока не выбрана",

    phaseDone: "Готово",
    phaseCancelled: "Отменено",
    phaseError: "Ошибка сборки",
    phaseProcessing: "Обработка…",
    openFolder: "Открыть папку",
    safeEjectSd: "Безопасно извлечь SD",

    backToLauncherPage: "К странице лаунчера",
    supportLabel: "Поддержать проект",

    toastDrivesFailed: "Не удалось получить список дисков",
    toastOpenFolderDesktopOnly: (path) =>
      `Открытие папки «${path}» доступно в десктоп-версии`,
    toastOpenFolderFailed: (err) => `Не удалось открыть папку: ${err}`,
    toastFolderPickerDesktopOnly:
      "Системный выбор папки доступен в десктоп-приложении",
    toastFolderPickerFailed: (err) => `Ошибка выбора папки: ${err}`,
    toastEjectDesktopOnly:
      "Безопасное извлечение SD доступно в десктоп-приложении",
    toastFinishBeforeEject: "Сначала завершите или отмените сборку",
    toastFinishBeforeClose: "Сначала завершите или отмените сборку",
    toastEjected: (name) => `Накопитель «${name}» безопасно извлечён`,
    toastEjectFailed: (err) => `Не удалось извлечь SD: ${err}`,
    toastSelectTargetFirst: "Сначала выберите SD-карту или папку назначения",
    toastInsufficientSpace:
      "Недостаточно свободного места на выбранной SD-карте",
    toastExternalLinkFailed: "Не удалось открыть ссылку в браузере",
    closeNotificationAria: "Закрыть уведомление",

    modalSupportText:
      "Проект развивается независимо. Поддержать на кофе и серверы:",
    modalClose: "Закрыть",

    byteUnits: ["Б", "КБ", "МБ", "ГБ", "ТБ"],
    speedMbUnit: "МБ/с",
    speedKbUnit: "КБ/с",
    hourShort: "ч",
    minShort: "м",

    byoaDropTitle: "Перетащите файл или папку с игрой сюда",
    byoaMinecraftDropTitle: "Выберите папку с Game + Update или архив .wua",
    byoaDropSub: "Папки, .zip, .7z, .wua, WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Выбрать файл…",
    byoaPickFolder: "Выбрать папку…",
    byoaClearInput: "Очистить",
    byoaInspecting: "Проверка файлов…",
    byoaStatusReady: "Готово к сборке",
    byoaStatusNeedsExtra: "Нужен дополнительный файл",
    byoaStatusNeedsKey: "Требуется Wii U Common Key",
    byoaStatusVersionMismatch: "Неподходящая версия игры",
    byoaStatusIncomplete: "Неполный набор файлов",
    byoaStatusBlocked: "Ограничение SDK",
    byoaStatusUnsupported: "Формат не распознан",
    byoaOutputFormat: "Формат",
    byoaFormatWuhb: ".wuhb (Aroma)",
    byoaFormatWup: "Установочный пакет (WUP)",
    byoaFormatDecrypted: "Распакованный пакет",
    byoaAdvancedToggle: "Дополнительные файлы",
    byoaSecondaryLabel: "Дополнительный источник (Game или Update v688)",
    byoaAddSecondaryFile: "Добавить файл…",
    byoaAddSecondaryFolder: "Добавить папку…",
    byoaPatchPackLabel: "Свой патч-пак (.ppack, необязательно)",
    byoaPickPatchPack: "Выбрать .ppack…",
    byoaCommonKeyLabel: "Ключ Wii U (otp.bin / keys.txt или 32 hex)",
    byoaCommonKeyShort: "Ключ Wii U",
    byoaCommonKeyPlaceholder: "32 hex-символа",
    byoaPickKeysFile: "Выбрать keys.txt / otp.bin",
    byoaChangeKey: "Изменить",
    gameSummaries: {
      "minecraft-wiiu":
        "Два независимых экрана (TV 1080p + GamePad 480p), обновлённое сенсорное управление и раздельный звук для локального кооператива.",
      "buckshot-roulette":
        "Полный порт для Wii U в 1080p с локальным режимом 1 на 1, вибрацией контроллеров и звуком через динамик Wii Remote.",
      "slime-rancher":
        "Порт Slime Rancher для Wii U в высоком разрешении с живой интерактивной картой на экране GamePad.",
      "animal-crossing-nh":
        "Сборка на вашем ПК из вашей копии Nintendo Switch v1.0.0 в установочный или распакованный пакет для Wii U.",
    },
    byoaReinspect: "Проверить снова",
    byoaBuildToSd: "Записать на SD",
    byoaBuildToFolder: "Сохранить в папку",
    byoaCancelBuild: "Отменить",
    byoaDesktopOnly: "Доступно в десктоп-приложении.",
    byoaBlockersHeading: "Причины ограничения:",
    byoaPhaseInspecting: "Проверка файлов…",
    byoaPhaseDownloadingPatch: "Загрузка патча…",
    byoaPhaseExtracting: "Чтение файлов игры…",
    byoaPhaseConverting: "Конвертация ресурсов…",
    byoaPhasePatching: "Применение патчей…",
    byoaPhasePackingWuhb: "Упаковка .wuhb…",
    byoaPhasePackingWuhbSd: "Упаковка и запись .wuhb на SD-карту…",
    byoaPhasePackingWup: "Упаковка WUP…",
    byoaPhasePackingWupSd: "Упаковка и запись WUP на SD-карту…",
    byoaPhaseCopying: "Запись на накопитель…",
    byoaPhaseCopyingSd: "Копирование на SD-карту…",
    byoaPhaseVerifying: "Проверка файлов…",
    byoaPhaseVerifyingSd: "Проверка и завершение записи на SD-карту…",
    byoaPhaseDescInspecting:
      "Проверяем структуру, версию и контрольные суммы вашей копии игры.",
    byoaPhaseDescDownloadingPatch:
      "Загружаем данные порта и проверяем их целостность.",
    byoaPhaseDescExtracting:
      "Читаем и распаковываем исходные файлы вашей копии игры.",
    byoaPhaseDescConverting:
      "Конвертируем текстуры, звук и ресурсы в формат Wii U.",
    byoaPhaseDescPatching:
      "Применяем патчи совместимости и оптимизации для Wii U.",
    byoaPhaseDescPackingWuhb:
      "Упаковываем файлы игры в единый файл .wuhb для Aroma.",
    byoaPhaseDescPackingWuhbSd:
      "Потоково упаковываем игру и записываем файл .wuhb на SD-карту. Не извлекайте SD-карту.",
    byoaPhaseDescPackingWup:
      "Шифруем и упаковываем файлы игры в установочный пакет WUP.",
    byoaPhaseDescPackingWupSd:
      "Создаём и записываем установочные файлы WUP на SD-карту. Не извлекайте SD-карту.",
    byoaPhaseDescCopying:
      "Копируем готовые файлы игры в выбранную папку.",
    byoaPhaseDescCopyingSd:
      "Копируем файлы игры на SD-карту. Не извлекайте её до завершения.",
    byoaPhaseDescVerifying:
      "Проверяем целостность и контрольные суммы записанных файлов.",
    byoaPhaseDescVerifyingSd:
      "Сбрасываем кэш записи и проверяем целостность данных на SD-карте. Не извлекайте её.",
    byoaBuildSuccessToast: "Готово!",
    byoaBuildCancelledToast: "Отменено",
    byoaBuildErrorToast: "Ошибка сборки",
    byoaEstimatedSize: "Размер",
    byoaStandaloneIntros: {
      "minecraft-wiiu":
        "Сборка из вашей копии Minecraft: Wii U Edition (Game + Update) в пакет для Wii U.",
      "buckshot-roulette":
        "Сборка из любой лицензионной ПК-копии Buckshot Roulette (Steam / itch.io, SP или MP) в WUP, .wuhb или распакованный пакет для Wii U — ключ Wii U не требуется.",
      "slime-rancher":
        "Сборка из вашей ПК-копии Slime Rancher в пакет для Wii U.",
    },
    byoaAcceptedFormatsShort: {
      "minecraft-wiiu": "Game + Update · Папка · .wua · .zip · WUP",
      "buckshot-roulette": "Папка · .pck · .exe · .app · .zip · .7z",
      "slime-rancher": "Папка · .zip · .7z · .app · .exe",
    },
    byoaTargetSdWuhbHint: (filename) => `Сохранит в sd:/wiiu/apps/${filename}`,
    byoaTargetFolderFileHint: (filename) => `Сохранит файл ${filename} в папку`,
    byoaUnpackedFolderHint:
      "Сохранит распакованные папки code/, content/, meta/ в выбранную папку.",
    byoaWiiuKeyHint:
      "Выберите otp.bin / keys.txt или введите 32-символьный ключ Wii U (используется только локально).",
    byoaWiiuKeyModeFile: "otp.bin / keys.txt",
    byoaWrongGameMismatch: (expected, detected) =>
      `Выбраны файлы от другой игры («${detected}»). Для этого сборщика нужна копия «${expected}».`,
    byoaMinecraftNeedsUpdateHint:
      "Обнаружена базовая игра (Game). Добавьте обновление (Update v688) для завершения проверки.",
    byoaMinecraftNeedsBaseHint:
      "Обнаружено обновление (Update v688). Добавьте базовую игру (Game) для завершения проверки.",
    byoaNeedsExtraHint:
      "Добавьте недостающие файлы обновления, чтобы продолжить сборку.",
    byoaNeedsCommonKeyHint:
      "Эта копия зашифрована. Укажите otp.bin / keys.txt или 32-символьный ключ Wii U для локального чтения.",
    byoaMinecraftVersionHint:
      "Требуется обновление Minecraft: Wii U Edition Update v688 (EUR, USA или JPN).",
    byoaVersionMismatchHint:
      "Обнаруженная версия игры не подходит для этого сборщика.",
    byoaIncompleteHint:
      "Не хватает части обязательных файлов игры. Проверьте целостность копии.",
    byoaBlockedHint:
      "Автоматическая сборка недоступна для этой конфигурации файлов.",
    byoaUnsupportedMinecraft:
      "Не удалось распознать копию Minecraft: Wii U Edition. Выберите папку с Game + Update, .wua, .zip или WUP.",
    byoaUnsupportedBuckshot:
      "Не удалось распознать ПК-копию Buckshot Roulette. Выберите папку игры, .pck, .exe, .app, .zip или .7z.",
    byoaUnsupportedSlime:
      "Не удалось распознать ПК-копию Slime Rancher 1 (Slime Rancher 2 не поддерживается). Выберите папку игры, .zip, .7z, .app или .exe.",
    byoaUnsupportedGeneric:
      "Формат файла или папки не распознан. Выберите копию нужной игры.",
    byoaBuildRunningNote: "Сборка выполняется локально на вашем компьютере.",
    byoaErrorExplainDiskSpace:
      "Недостаточно свободного места на диске или SD-карте. Освободите место и повторите сборку.",
    byoaErrorExplainWiiuKey:
      "Ключ Wii U (otp.bin / keys.txt или 32 hex) отсутствует или недействителен. Проверьте ключ или выберите формат .wuhb / «Распакованный пакет».",
    byoaErrorExplainWiiuKeyNoWuhb:
      "Ключ Wii U (otp.bin / keys.txt или 32 hex) отсутствует или недействителен. Проверьте ключ или выберите формат «Распакованный пакет».",
    byoaErrorExplainWrongCopy:
      "Выбранная копия игры не подходит, повреждена или не содержит нужного обновления. Проверьте исходные файлы и повторите.",
    byoaErrorExplainNetwork:
      "Не удалось загрузить необходимые данные с сервера. Проверьте подключение к интернету, VPN или брандмауэр и нажмите «Повторить».",
    byoaErrorExplainGeneric:
      "Во время сборки произошла ошибка. Попробуйте повторить сборку — подробности доступны в техническом логе ниже.",
    byoaExtraAttachedLabel: (count) => `+${count} доп.`,

    cardBuildFromCopy: "Собрать",
    cardInspectCopy: "Подробнее",
    cardComingSoon: "Скоро",
    cardBuildingBtn: () => "Открыть",
    activityPanelTitle: "Активность",
    activityOpenProgress: "Открыть",
    activityCancel: "Отменить",
    activityClearHistory: "Очистить",
    activityOtherBuildBusy:
      "Сейчас уже выполняется обработка другой игры. Дождитесь завершения или отмените её.",
    modalMinimizeToBg: "Свернуть",
    modalCloseKeepRunningHint: "Закрыть окно — процесс продолжится в фоне",
    modalDestinationLabel: "Куда сохранить",
    modalTargetQuickPick: "Выбрать папку…",
    modalLegalRequirementLabel: "Требуемая копия",
    modalVersionsLabel: "Версии",
    modalFormatsLabel: "Форматы",
    modalComingSoonTitle: "Скоро",
    modalBuildAgain: "Повторить",
    modalElapsedSec: (sec) => `Готово за ${sec} с`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Лицензионная копия Minecraft: Wii U Edition (Game + Update v688)",
        versions: "Game + Update (v688) · EUR, USA, JPN",
        formats: "Папка с Game + Update, .wua, .zip или WUP",
        notes:
          "Ресурсы берутся из вашей копии; патч DualScreen подгружается автоматически.",
      },
      "buckshot-roulette": {
        requiredCopy:
          "Любая лицензионная ПК-копия Buckshot Roulette (Steam или itch.io, SP или MP)",
        versions:
          "Любая ПК-версия (Steam / itch.io, SP или MP · Windows, macOS, Linux)",
        formats: "Папка игры, .pck, .exe, .app, .zip или .7z",
        notes:
          "Подходит любая подлинная ПК-копия (SP или MP); ключ Wii U (Common Key / otp.bin) не требуется для WUP, .wuhb и распакованного пакета.",
      },
      "slime-rancher": {
        requiredCopy: "ПК-копия Slime Rancher (Steam, GOG или Epic)",
        versions: "Любая ПК-версия",
        formats: "Папка игры, .zip, .7z, .app или .exe",
        notes:
          "Подходит любая ПК-копия; установочный или распакованный пакет собирается автоматически.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Копия Animal Crossing: New Horizons для Nintendo Switch",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z или папка",
        notes:
          "Сборка из вашей копии Nintendo Switch v1.0.0 в установочный или распакованный пакет для Wii U.",
      },
    },

    acnhBuilderPill: "Сборка из копии v1.0.0",
    acnhAcceptedFormatsHint: "XCI · NSP · NSZ · XCZ · NCA · ZIP · 7Z · Папка",
    acnhOpenBuilderBtn: "Собрать",
    acnhStandaloneTitle: "ACNH Wii U Builder",
    acnhStandaloneSub: "Сборка для Wii U",
    acnhStandaloneIntro:
      "Сборка из вашей копии Nintendo Switch v1.0.0 в пакет для Wii U.",
    acnhModalTitle: "Animal Crossing: New Horizons",
    acnhModalSubtitle: "Сборка из вашей копии Nintendo Switch v1.0.0",
    acnhCloseBuilderAria: "Закрыть окно сборки",
    acnhCloseWarningActive:
      "Идёт сборка. Сначала отмените её или дождитесь завершения.",

    acnhFastCardTitle: "Быстрое обновление (~10 сек)",
    acnhFastCardSub:
      "Файлы игры уже сохранены в кэше — можно обновить сборку без повторного выбора копии.",
    acnhFastUseCacheBtn: "Использовать кэш",
    acnhFastUsingCacheBadge: "Из кэша",
    acnhFastSwitchToCopyBtn: "Выбрать копию",
    acnhFastUpdateBtn: "Быстро обновить",
    acnhCacheStatusMeta: (size) => `Кэш сборки: ${size}`,
    acnhClearCacheBtn: "Очистить кэш",
    acnhClearCacheDone: "Кэш сборки очищен",
    acnhClearCacheFailed: (err) => `Не удалось очистить кэш: ${err}`,

    acnhStep1Title: "Копия игры",
    acnhDropTitle: "Перетащите файл или папку сюда",
    acnhDropTitleActive: "Отпустите для проверки",
    acnhDropFormats: ".xci · .nsp · .nsz · .xcz · .nca · .zip · .7z",
    acnhPickFileBtn: "Выбрать файл",
    acnhPickFolderBtn: "Выбрать папку",
    acnhPickFileDialogTitle: "Выберите файл копии Switch v1.0.0",
    acnhPickFolderDialogTitle: "Выберите папку с копией Switch v1.0.0",
    acnhChangeSourceBtn: "Изменить",
    acnhInspectingSource: "Проверка файлов…",
    acnhSourceValidBadge: "v1.0.0 подтверждена",
    acnhSourceInvalidBadge: "Неподходящая версия",
    acnhSourceNeedsKeysBadge: "Нужен prod.keys",
    acnhEstimatedSizeLabel: (size) => `~${size}`,
    acnhFormatLabel: (fmt) => fmt,
    acnhInspectError: (err) => `Ошибка проверки: ${err}`,
    acnhDesktopOnlyNotice:
      "Сборка и выбор файлов доступны в десктоп-приложении.",

    acnhProdKeysTitle: "Ключи Switch (prod.keys)",
    acnhProdKeysAutoDetected: "Найден автоматически",
    acnhProdKeysMissingHint:
      "Выберите файл prod.keys для чтения копии Switch. Используется только локально.",
    acnhProdKeysBrowseBtn: "Выбрать prod.keys…",
    acnhProdKeysDialogTitle: "Выберите файл prod.keys",
    acnhProdKeysPlaceholder: "Файл prod.keys не выбран",

    acnhStep2Title: "Куда сохранить",
    acnhStep2LockedBtn: "Выбрать место",
    acnhStep2LockedHint: "Сначала выберите копию игры",
    acnhTargetTabSd: "SD-карта",
    acnhTargetTabFolder: "Папка",
    acnhUnpackedOption: "Распакованный пакет",
    acnhTargetSdHint: (folder) => `Сохранит в sd:/install/${folder}/`,
    acnhTargetFolderHint: (folder) => `Сохранит установочный пакет в ${folder}/`,
    acnhTargetUnpackedHint:
      "Сохранит папки code/, content/, meta/ — ключ Wii U не требуется.",
    acnhPackageWupLabel: "Установочный пакет",
    acnhPackageUnpackedLabel: "Распакованный пакет",
    acnhOtpTitle: "Ключ Wii U",
    acnhOtpHint:
      "Выберите otp.bin или введите 32-символьный ключ (только локально).",
    acnhOtpAutoFound: "Найденные otp.bin:",
    acnhOtpBrowseBtn: "Выбрать otp.bin…",
    acnhOtpDialogTitle: "Выберите файл otp.bin",
    acnhOtpModeFile: "Файл otp.bin",
    acnhOtpModeHex: "Ключ (32 hex)",
    acnhOtpFilePlaceholder: "Файл otp.bin не выбран",
    acnhOtpHexPlaceholder: "32 hex-символа",
    acnhOtpShowKeyAria: "Показать ключ",
    acnhOtpHideKeyAria: "Скрыть ключ",
    acnhOtpInvalidHex: "Введите ровно 32 hex-символа (0–9, A–F)",
    acnhOtpReady: "Ключ задан",
    acnhOtpEditBtn: "Изменить",
    acnhInsufficientSdSpace: (need, free) =>
      `Недостаточно места на SD: нужно ~${need}, свободно ${free}.`,

    acnhStep3Title: "Сборка",
    acnhStep3LockedHint: "Выберите копию и место сохранения",
    acnhStartBuildBtn: "Собрать",
    acnhStartBuildUnpackedBtn: "Собрать распакованный пакет",
    acnhCancelBuildBtn: "Отменить",
    acnhCancellingBtn: "Отмена…",
    acnhBuildRunningNote: "Первая сборка занимает ~10–20 мин.",
    acnhFastRunningNote: "Обновление из кэша займёт ~10 сек.",
    acnhElapsedLabel: "Прошло",
    acnhStageCounter: (cur, total) => `Этап ${cur} из ${total}`,
    acnhStageInspecting: "Проверка файлов",
    acnhStageDownloadingKit: "Загрузка компонентов сборки",
    acnhStageExtractingSwitch: "Распаковка копии игры",
    acnhStageLiftingCode: "Подготовка кода",
    acnhStageCompilingRpls: "Компиляция кода",
    acnhStageCompilingShaders: "Компиляция шейдеров",
    acnhStageConvertingRomfs: "Конвертация ресурсов",
    acnhStageStagingTitle: "Сборка файлов игры",
    acnhStagePackingWup: "Упаковка пакета",
    acnhStageVerifyingWup: "Проверка целостности",
    acnhStageCopyingSd: "Копирование на SD-карту",
    acnhStageCopyingFiles: "Копирование файлов",
    acnhCopyPassWritingSd: "Запись на SD",
    acnhCopyPassWritingFiles: "Запись файлов",
    acnhCopyPassVerifyingSd: "Проверка на SD",
    acnhCopyPassVerifyingFiles: "Проверка файлов",
    acnhStageDescPackingWup:
      "Шифруем и упаковываем файлы игры в установочный пакет WUP.",
    acnhStageDescVerifyingWup:
      "Проверяем целостность и контрольные суммы всех файлов WUP.",
    acnhStageDescCopyingSd:
      "Копируем готовый пакет на SD-карту и проверяем целостность каждого файла — не извлекайте SD-карту.",
    acnhStageDescCopyingFiles:
      "Копируем готовые файлы игры в выбранную папку и проверяем их целостность.",
    acnhStageDone: "Сборка завершена",
    acnhStageCancelled: "Сборка отменена",
    acnhStageError: "Ошибка сборки",
    acnhStageUnknown: "Обработка…",

    acnhBuildDoneTitle: "Сборка завершена",
    acnhBuildDoneRuntimeUpdate: "Сборка обновлена",
    acnhBuildDoneMeta: (files, size, elapsed) =>
      `${formatRuFiles(files)} · ${size} · ${elapsed}`,
    acnhBuildErrorTitle: "Не удалось завершить сборку",
    acnhErrorStageLabel: (stage) => `Этап: ${stage}`,
    acnhErrorExplainPythonKit:
      "Компоненты сборки повреждены или устарели (отсутствует модуль Python). Нажмите «Очистить кэш и повторить», чтобы загрузить свежий комплект.",
    acnhErrorExplainDiskSpace:
      "Недостаточно свободного места на диске или SD-карте. Освободите не менее 16 ГБ на системном диске (и место на цели) и повторите сборку.",
    acnhErrorExplainNetwork:
      "Не удалось загрузить манифест или компоненты сборки из сети. Проверьте подключение к интернету, VPN или брандмауэр и нажмите «Повторить».",
    acnhErrorExplainOtpKey:
      "Файл otp.bin или 32-символьный ключ Wii U отсутствует либо повреждён. Проверьте ключ в шаге 2 или выберите режим «Распакованный пакет».",
    acnhErrorExplainProdKeys:
      "Не удалось расшифровать копию Switch: файл prod.keys отсутствует, устарел или не подходит. Выберите актуальный prod.keys со своей консоли и повторите.",
    acnhErrorExplainVersion:
      "Выбранная копия игры не соответствует базовой версии Nintendo Switch v1.0.0. Убедитесь, что используется оригинальный образ v1.0.0 без встроенных обновлений.",
    acnhErrorExplainPermission:
      "Нет прав доступа к файлу или папка заблокирована антивирусом либо защитой от записи. Проверьте переключатель Lock на SD-карте, права доступа или исключения антивируса.",
    acnhErrorExplainGeneric:
      "Во время сборки произошла ошибка. Попробуйте повторить сборку или очистить кэш — полные сведения доступны в технических подробностях ниже.",
    acnhErrorTechnicalDetails: "Технические подробности",
    acnhErrorCopyLogBtn: "Скопировать лог",
    acnhErrorLogCopied: "Лог скопирован",
    acnhErrorOpenLogsBtn: "Открыть папку логов",
    acnhErrorRetryBtn: "Повторить",
    acnhErrorClearAndRetryBtn: "Очистить кэш и повторить",
    acnhBuildCancelledTitle: "Сборка отменена",
    acnhBuildAgainBtn: "Собрать ещё раз",
    acnhToastBuildCancelled: "Сборка отменена",
    acnhToastBuildDone: "Сборка успешно завершена",
    acnhToastBuildFailed: "Ошибка сборки",
    acnhToastKeysLoaded: (files) => `Ключи выбраны: ${files}`,
    acnhToastPickFailed: (err) => `Не удалось открыть выбор файла: ${err}`,
  },

  en: {
    browserPreview: "Web Preview",
    switchToDark: "Switch to dark theme",
    switchToLight: "Switch to light theme",
    toggleThemeAria: "Toggle theme",
    languageAria: "Interface language",

    libraryHeading: "Port Library",
    filterAria: "Catalog filter",
    filterAll: "All",
    filterReady: "Ready",
    filterWip: "In Progress",
    searchPlaceholder: "Search…",
    searchAria: "Search",
    clearSearchAria: "Clear search",
    refreshCatalog: "Refresh catalog",
    catalogRefreshFailed: "Could not update the catalog. Showing the saved version.",
    noSearchResults: (q) => `No results for “${q}”`,

    targetPanelTitle: "Save to",
    refreshDrives: "Refresh",
    refreshDrivesHint: "Refresh connected SD cards",
    tabSdAuto: "SD Card",
    tabFolder: "Custom path",
    folderTitle: "Choose a destination folder",
    emptyDrivesSubTauri: "Insert a Wii U SD card (FAT32) or choose a custom path.",
    emptyDrivesTitleTauri: "No SD card detected",
    emptyDrivesTitleBrowser: "SD card writing requires desktop app",
    emptyDrivesSubBrowser:
      "In browser preview you can browse ports and inspect local setup.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} free`,
    ofTotalLabel: (total) => `of ${total}`,
    openSd: "Open SD",
    ejectSd: "Eject SD",
    ejectSdHint: "Safely unmount and eject SD card",
    ejectNotRemovableHint: "This volume is not a removable drive",
    changeFolder: "Change folder…",
    chooseFolder: "Choose folder…",
    openInFileManager: "Open in File Manager",
    folderNotSelected: "No folder selected yet",

    phaseDone: "Done",
    phaseCancelled: "Cancelled",
    phaseError: "Build failed",
    phaseProcessing: "Processing…",
    openFolder: "Open Folder",
    safeEjectSd: "Safely Eject SD",

    backToLauncherPage: "Back to Launcher Page",
    supportLabel: "Support the project",

    toastDrivesFailed: "Failed to list connected drives",
    toastOpenFolderDesktopOnly: (path) =>
      `Opening “${path}” is available in the desktop app`,
    toastOpenFolderFailed: (err) => `Failed to open folder: ${err}`,
    toastFolderPickerDesktopOnly:
      "Native folder picker is available in the desktop app",
    toastFolderPickerFailed: (err) => `Failed to select folder: ${err}`,
    toastEjectDesktopOnly: "Safe SD eject is available in the desktop app",
    toastFinishBeforeEject: "Finish or cancel the build first",
    toastFinishBeforeClose: "Finish or cancel the active build first",
    toastEjected: (name) => `Drive “${name}” safely ejected`,
    toastEjectFailed: (err) => `Failed to eject SD: ${err}`,
    toastSelectTargetFirst: "Select an SD card or destination folder first",
    toastInsufficientSpace: "Not enough free space on the selected SD card",
    toastExternalLinkFailed: "Failed to open link in browser",
    closeNotificationAria: "Close notification",

    modalSupportText:
      "This project is developed independently. Support coffee and servers:",
    modalClose: "Close",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "h",
    minShort: "m",

    byoaDropTitle: "Drop your game file or folder here",
    byoaMinecraftDropTitle: "Select a folder with Game + Update or a .wua archive",
    byoaDropSub: "Folders, .zip, .7z, .wua, WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Pick File…",
    byoaPickFolder: "Pick Folder…",
    byoaClearInput: "Clear",
    byoaInspecting: "Checking files…",
    byoaStatusReady: "Ready",
    byoaStatusNeedsExtra: "Additional file needed",
    byoaStatusNeedsKey: "Wii U Common Key required",
    byoaStatusVersionMismatch: "Version mismatch",
    byoaStatusIncomplete: "Incomplete files",
    byoaStatusBlocked: "SDK restriction",
    byoaStatusUnsupported: "Unrecognized format",
    byoaOutputFormat: "Format",
    byoaFormatWuhb: ".wuhb (Aroma)",
    byoaFormatWup: "Installable package (WUP)",
    byoaFormatDecrypted: "Unpacked package",
    byoaAdvancedToggle: "Additional files",
    byoaSecondaryLabel: "Additional source (Game or Update v688)",
    byoaAddSecondaryFile: "Add File…",
    byoaAddSecondaryFolder: "Add Folder…",
    byoaPatchPackLabel: "Custom patch pack (.ppack, optional)",
    byoaPickPatchPack: "Choose .ppack…",
    byoaCommonKeyLabel: "Wii U Key (otp.bin / keys.txt or 32 hex)",
    byoaCommonKeyShort: "Wii U Key",
    byoaCommonKeyPlaceholder: "32 hex characters",
    byoaPickKeysFile: "Pick keys.txt / otp.bin",
    byoaChangeKey: "Change",
    gameSummaries: {
      "minecraft-wiiu":
        "Two independent screens (TV 1080p + GamePad 480p), scaled touch controls, and split audio for local co-op.",
      "buckshot-roulette":
        "Full Wii U port in 1080p with local 1v1 multiplayer, controller rumble, and Wii Remote speaker audio.",
      "slime-rancher":
        "Wii U port of Slime Rancher in crisp HD with a live interactive map on the GamePad screen.",
      "animal-crossing-nh":
        "Builds locally on your PC from your Nintendo Switch v1.0.0 copy into an installable or unpacked Wii U package.",
    },
    byoaReinspect: "Re-verify",
    byoaBuildToSd: "Install to SD",
    byoaBuildToFolder: "Save to Folder",
    byoaCancelBuild: "Cancel",
    byoaDesktopOnly: "Requires the desktop app.",
    byoaBlockersHeading: "Restrictions:",
    byoaPhaseInspecting: "Checking files…",
    byoaPhaseDownloadingPatch: "Downloading patch…",
    byoaPhaseExtracting: "Reading source files…",
    byoaPhaseConverting: "Converting assets…",
    byoaPhasePatching: "Applying patches…",
    byoaPhasePackingWuhb: "Packing .wuhb…",
    byoaPhasePackingWuhbSd: "Packing & writing .wuhb to SD card…",
    byoaPhasePackingWup: "Packing WUP…",
    byoaPhasePackingWupSd: "Packing & writing WUP to SD card…",
    byoaPhaseCopying: "Writing output…",
    byoaPhaseCopyingSd: "Copying to SD card…",
    byoaPhaseVerifying: "Verifying files…",
    byoaPhaseVerifyingSd: "Verifying & finalizing SD card write…",
    byoaPhaseDescInspecting:
      "Checking structure, version, and checksums of your game copy.",
    byoaPhaseDescDownloadingPatch:
      "Downloading port patch data and verifying integrity.",
    byoaPhaseDescExtracting:
      "Reading and extracting source files from your game copy.",
    byoaPhaseDescConverting:
      "Converting textures, audio, and assets for Wii U.",
    byoaPhaseDescPatching:
      "Applying Wii U compatibility and performance patches.",
    byoaPhaseDescPackingWuhb:
      "Packing game files into a single .wuhb bundle for Aroma.",
    byoaPhaseDescPackingWuhbSd:
      "Streaming game files into .wuhb directly onto your SD card. Do not remove the SD card.",
    byoaPhaseDescPackingWup:
      "Encrypting and packing game files into an installable WUP package.",
    byoaPhaseDescPackingWupSd:
      "Creating and writing installable WUP files to your SD card. Do not remove the SD card.",
    byoaPhaseDescCopying:
      "Copying built game files to the selected destination folder.",
    byoaPhaseDescCopyingSd:
      "Copying game files to your SD card. Do not remove it until finished.",
    byoaPhaseDescVerifying:
      "Verifying integrity and checksums of the written files.",
    byoaPhaseDescVerifyingSd:
      "Flushing write cache and verifying data integrity on your SD card. Do not remove it.",
    byoaBuildSuccessToast: "Done!",
    byoaBuildCancelledToast: "Cancelled",
    byoaBuildErrorToast: "Build failed",
    byoaEstimatedSize: "Size",
    byoaStandaloneIntros: {
      "minecraft-wiiu":
        "Builds your copy of Minecraft: Wii U Edition (Game + Update) locally into a Wii U package.",
      "buckshot-roulette":
        "Builds any genuine PC copy of Buckshot Roulette (Steam / itch.io, SP or MP) locally into WUP, .wuhb, or unpacked format — no Wii U Common Key required.",
      "slime-rancher":
        "Builds your PC copy of Slime Rancher locally into a Wii U package.",
    },
    byoaAcceptedFormatsShort: {
      "minecraft-wiiu": "Game + Update · Folder · .wua · .zip · WUP",
      "buckshot-roulette": "Folder · .pck · .exe · .app · .zip · .7z",
      "slime-rancher": "Folder · .zip · .7z · .app · .exe",
    },
    byoaTargetSdWuhbHint: (filename) => `Saves to sd:/wiiu/apps/${filename}`,
    byoaTargetFolderFileHint: (filename) => `Saves ${filename} to the folder`,
    byoaUnpackedFolderHint:
      "Saves unpacked code/, content/, meta/ folders to the selected folder.",
    byoaWiiuKeyHint:
      "Choose otp.bin / keys.txt or enter your 32-char Wii U hex key (used locally only).",
    byoaWiiuKeyModeFile: "otp.bin / keys.txt",
    byoaWrongGameMismatch: (expected, detected) =>
      `These files belong to a different game (“${detected}”). This builder requires a copy of “${expected}”.`,
    byoaMinecraftNeedsUpdateHint:
      "Detected base game (Game). Add the update (Update v688) to complete verification.",
    byoaMinecraftNeedsBaseHint:
      "Detected Update v688. Add the base game (Game) to complete verification.",
    byoaNeedsExtraHint:
      "Add the required update files to continue building.",
    byoaNeedsCommonKeyHint:
      "This copy is encrypted. Provide your otp.bin / keys.txt or 32-char Wii U key to read it locally.",
    byoaMinecraftVersionHint:
      "Minecraft: Wii U Edition Update v688 (EUR, USA, or JPN) is required.",
    byoaVersionMismatchHint:
      "The detected game version does not match what this builder requires.",
    byoaIncompleteHint:
      "Some required game files are missing. Verify that your copy is complete.",
    byoaBlockedHint:
      "Automated building is unavailable for this input configuration.",
    byoaUnsupportedMinecraft:
      "Could not recognize a Minecraft: Wii U Edition copy. Select a folder with Game + Update, .wua, .zip, or WUP.",
    byoaUnsupportedBuckshot:
      "Could not recognize a PC copy of Buckshot Roulette. Select a game folder, .pck, .exe, .app, .zip, or .7z.",
    byoaUnsupportedSlime:
      "Could not recognize a PC copy of Slime Rancher 1 (Slime Rancher 2 is not supported). Select a game folder, .zip, .7z, .app, or .exe.",
    byoaUnsupportedGeneric:
      "Unrecognized file or folder format. Select a copy of the target game.",
    byoaBuildRunningNote: "Building locally on your computer.",
    byoaErrorExplainDiskSpace:
      "Not enough free space on your drive or SD card. Free up space and try building again.",
    byoaErrorExplainWiiuKey:
      "The Wii U key (otp.bin / keys.txt or 32 hex chars) is missing or invalid. Check your key or switch to .wuhb / “Unpacked package”.",
    byoaErrorExplainWiiuKeyNoWuhb:
      "The Wii U key (otp.bin / keys.txt or 32 hex chars) is missing or invalid. Check your key or switch to “Unpacked package”.",
    byoaErrorExplainWrongCopy:
      "The selected game copy is incompatible, incomplete, or missing the required update. Verify your files and try again.",
    byoaErrorExplainNetwork:
      "Failed to download required build data over the network. Check your internet connection, VPN, or firewall and click Retry.",
    byoaErrorExplainGeneric:
      "An unexpected error occurred during the build. Try retrying — full details are available in the technical log below.",
    byoaExtraAttachedLabel: (count) => `+${count} extra`,

    cardBuildFromCopy: "Build",
    cardInspectCopy: "Details",
    cardComingSoon: "Coming soon",
    cardBuildingBtn: () => "Open",
    activityPanelTitle: "Activity",
    activityOpenProgress: "Open",
    activityCancel: "Cancel",
    activityClearHistory: "Clear",
    activityOtherBuildBusy:
      "Another game is currently being processed. Wait for it to finish or cancel it first.",
    modalMinimizeToBg: "Minimize",
    modalCloseKeepRunningHint: "Close window (continues in the background)",
    modalDestinationLabel: "Destination",
    modalTargetQuickPick: "Choose Folder…",
    modalLegalRequirementLabel: "Required copy",
    modalVersionsLabel: "Versions",
    modalFormatsLabel: "Formats",
    modalComingSoonTitle: "Coming soon",
    modalBuildAgain: "Run again",
    modalElapsedSec: (sec) => `Finished in ${sec}s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Retail Wii U copy of Minecraft: Wii U Edition (Game + Update v688)",
        versions: "Game + Update (v688) · EUR, USA, JPN",
        formats: "Folder with Game + Update, .wua, .zip, or WUP",
        notes:
          "Game assets are read from your copy; the DualScreen patch downloads automatically.",
      },
      "buckshot-roulette": {
        requiredCopy:
          "Any genuine PC copy of Buckshot Roulette (Steam or itch.io, SP or MP)",
        versions:
          "Any PC release (Steam / itch.io, SP or MP · Windows, macOS, or Linux)",
        formats: "Game folder, .pck, .exe, .app, .zip, or .7z",
        notes:
          "Any genuine PC copy (SP or MP) is supported; no Wii U Common Key is required for WUP, .wuhb, or unpacked output.",
      },
      "slime-rancher": {
        requiredCopy: "PC copy of Slime Rancher (Steam, GOG, or Epic)",
        versions: "Any PC release",
        formats: "Game folder, .zip, .7z, .app, or .exe",
        notes:
          "Any genuine PC copy is accepted; installable or unpacked packaging runs automatically.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Nintendo Switch copy of Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z, or folder",
        notes:
          "Builds from your Nintendo Switch v1.0.0 copy into an installable or unpacked package for Wii U.",
      },
    },

    acnhBuilderPill: "Build from v1.0.0 copy",
    acnhAcceptedFormatsHint: "XCI · NSP · NSZ · XCZ · NCA · ZIP · 7Z · Folder",
    acnhOpenBuilderBtn: "Build",
    acnhStandaloneTitle: "ACNH Wii U Builder",
    acnhStandaloneSub: "Wii U Builder",
    acnhStandaloneIntro:
      "Builds your Nintendo Switch v1.0.0 copy locally into a Wii U package.",
    acnhModalTitle: "Animal Crossing: New Horizons",
    acnhModalSubtitle: "Local build from your Nintendo Switch v1.0.0 copy",
    acnhCloseBuilderAria: "Close builder",
    acnhCloseWarningActive:
      "A build is currently running. Cancel it or wait for it to finish first.",

    acnhFastCardTitle: "Fast update (~10 sec)",
    acnhFastCardSub:
      "Game files are already cached — update the build without selecting your copy again.",
    acnhFastUseCacheBtn: "Use cache",
    acnhFastUsingCacheBadge: "From cache",
    acnhFastSwitchToCopyBtn: "Choose copy",
    acnhFastUpdateBtn: "Fast update",
    acnhCacheStatusMeta: (size) => `Build cache: ${size}`,
    acnhClearCacheBtn: "Clear cache",
    acnhClearCacheDone: "Build cache cleared",
    acnhClearCacheFailed: (err) => `Failed to clear cache: ${err}`,

    acnhStep1Title: "Game copy",
    acnhDropTitle: "Drop your file or folder here",
    acnhDropTitleActive: "Release to verify",
    acnhDropFormats: ".xci · .nsp · .nsz · .xcz · .nca · .zip · .7z",
    acnhPickFileBtn: "Select file",
    acnhPickFolderBtn: "Select folder",
    acnhPickFileDialogTitle: "Select Switch v1.0.0 file",
    acnhPickFolderDialogTitle: "Select Switch v1.0.0 folder",
    acnhChangeSourceBtn: "Change",
    acnhInspectingSource: "Checking files…",
    acnhSourceValidBadge: "v1.0.0 verified",
    acnhSourceInvalidBadge: "Incompatible version",
    acnhSourceNeedsKeysBadge: "prod.keys required",
    acnhEstimatedSizeLabel: (size) => `~${size}`,
    acnhFormatLabel: (fmt) => fmt,
    acnhInspectError: (err) => `Verification failed: ${err}`,
    acnhDesktopOnlyNotice:
      "Local building and file access require the desktop app.",

    acnhProdKeysTitle: "Switch keys (prod.keys)",
    acnhProdKeysAutoDetected: "Auto-detected",
    acnhProdKeysMissingHint:
      "Select your prod.keys file to read this Switch copy. Used locally only.",
    acnhProdKeysBrowseBtn: "Choose prod.keys…",
    acnhProdKeysDialogTitle: "Select prod.keys",
    acnhProdKeysPlaceholder: "No prod.keys selected",

    acnhStep2Title: "Target",
    acnhStep2LockedBtn: "Select target",
    acnhStep2LockedHint: "Select a game copy first",
    acnhTargetTabSd: "SD Card",
    acnhTargetTabFolder: "Folder",
    acnhUnpackedOption: "Unpacked package",
    acnhTargetSdHint: (folder) => `Saves to sd:/install/${folder}/`,
    acnhTargetFolderHint: (folder) => `Saves installable package to ${folder}/`,
    acnhTargetUnpackedHint:
      "Saves code/, content/, meta/ folders — no Wii U key required.",
    acnhPackageWupLabel: "Installable package",
    acnhPackageUnpackedLabel: "Unpacked package",
    acnhOtpTitle: "Wii U Key",
    acnhOtpHint:
      "Choose otp.bin or enter the 32-char hex key (used locally only).",
    acnhOtpAutoFound: "Detected otp.bin:",
    acnhOtpBrowseBtn: "Choose otp.bin…",
    acnhOtpDialogTitle: "Select otp.bin",
    acnhOtpModeFile: "otp.bin file",
    acnhOtpModeHex: "Key (32 hex)",
    acnhOtpFilePlaceholder: "No otp.bin selected",
    acnhOtpHexPlaceholder: "32 hex characters",
    acnhOtpShowKeyAria: "Show key",
    acnhOtpHideKeyAria: "Hide key",
    acnhOtpInvalidHex: "Enter exactly 32 hex characters (0–9, A–F)",
    acnhOtpReady: "Key set",
    acnhOtpEditBtn: "Change",
    acnhInsufficientSdSpace: (need, free) =>
      `Not enough SD free space: needs ~${need}, only ${free} available.`,

    acnhStep3Title: "Build",
    acnhStep3LockedHint: "Select copy and destination first",
    acnhStartBuildBtn: "Build",
    acnhStartBuildUnpackedBtn: "Build unpacked package",
    acnhCancelBuildBtn: "Cancel",
    acnhCancellingBtn: "Cancelling…",
    acnhBuildRunningNote: "First build takes ~10–20 min.",
    acnhFastRunningNote: "Cached update takes ~10 sec.",
    acnhElapsedLabel: "Elapsed",
    acnhStageCounter: (cur, total) => `Step ${cur} of ${total}`,
    acnhStageInspecting: "Checking files",
    acnhStageDownloadingKit: "Downloading build tools",
    acnhStageExtractingSwitch: "Extracting game copy",
    acnhStageLiftingCode: "Preparing code",
    acnhStageCompilingRpls: "Compiling code",
    acnhStageCompilingShaders: "Compiling shaders",
    acnhStageConvertingRomfs: "Converting assets",
    acnhStageStagingTitle: "Assembling game files",
    acnhStagePackingWup: "Packing package",
    acnhStageVerifyingWup: "Verifying integrity",
    acnhStageCopyingSd: "Copying to SD card",
    acnhStageCopyingFiles: "Copying files",
    acnhCopyPassWritingSd: "Writing to SD",
    acnhCopyPassWritingFiles: "Writing files",
    acnhCopyPassVerifyingSd: "Verifying on SD",
    acnhCopyPassVerifyingFiles: "Verifying files",
    acnhStageDescPackingWup:
      "Encrypting and packing game files into an installable WUP package.",
    acnhStageDescVerifyingWup:
      "Verifying integrity and checksums of all WUP package files.",
    acnhStageDescCopyingSd:
      "Copying the built package to your SD card and verifying every file — do not remove the SD card.",
    acnhStageDescCopyingFiles:
      "Copying the built game files to the selected folder and verifying integrity.",
    acnhStageDone: "Build complete",
    acnhStageCancelled: "Build cancelled",
    acnhStageError: "Build failed",
    acnhStageUnknown: "Building…",

    acnhBuildDoneTitle: "Build complete",
    acnhBuildDoneRuntimeUpdate: "Build updated",
    acnhBuildDoneMeta: (files, size, elapsed) =>
      `${files} ${files === 1 ? "file" : "files"} · ${size} · ${elapsed}`,
    acnhBuildErrorTitle: "Build failed",
    acnhErrorStageLabel: (stage) => `Stage: ${stage}`,
    acnhErrorExplainPythonKit:
      "The build components are outdated or incomplete (missing Python module). Click “Clear cache & retry” to fetch a fresh toolkit.",
    acnhErrorExplainDiskSpace:
      "Not enough free space on your drive or SD card. Free up at least 16 GB on your system drive (and destination) and try again.",
    acnhErrorExplainNetwork:
      "Failed to download build components or manifest over the network. Check your internet connection, VPN, or firewall and click Retry.",
    acnhErrorExplainOtpKey:
      "The Wii U otp.bin file or 32-character key is missing or invalid. Check your key in Step 2 or switch to “Unpacked package”.",
    acnhErrorExplainProdKeys:
      "Could not decrypt the Switch copy: prod.keys is missing, outdated, or invalid. Select a valid prod.keys dumped from your console and try again.",
    acnhErrorExplainVersion:
      "The selected game copy does not match base Nintendo Switch v1.0.0. Make sure you are using an unmodified v1.0.0 copy without merged updates.",
    acnhErrorExplainPermission:
      "Access to a file or folder was denied, or it is locked by antivirus or write protection. Check the SD card lock switch, permissions, or antivirus exclusions.",
    acnhErrorExplainGeneric:
      "An unexpected error occurred during the build. Try retrying or clearing the cache — full details are available in the technical log below.",
    acnhErrorTechnicalDetails: "Technical details",
    acnhErrorCopyLogBtn: "Copy log",
    acnhErrorLogCopied: "Log copied",
    acnhErrorOpenLogsBtn: "Open logs folder",
    acnhErrorRetryBtn: "Retry",
    acnhErrorClearAndRetryBtn: "Clear cache & retry",
    acnhBuildCancelledTitle: "Build cancelled",
    acnhBuildAgainBtn: "Build again",
    acnhToastBuildCancelled: "Build cancelled",
    acnhToastBuildDone: "Build completed",
    acnhToastBuildFailed: "Build failed",
    acnhToastKeysLoaded: (files) => `Key file loaded: ${files}`,
    acnhToastPickFailed: (err) => `Failed to open picker: ${err}`,
  },

  de: {
    browserPreview: "Web-Vorschau",
    switchToDark: "Zum dunklen Design wechseln",
    switchToLight: "Zum hellen Design wechseln",
    toggleThemeAria: "Design wechseln",
    languageAria: "Oberflächensprache",

    libraryHeading: "Port-Bibliothek",
    filterAria: "Katalogfilter",
    filterAll: "Alle",
    filterReady: "Fertig",
    filterWip: "In Arbeit",
    searchPlaceholder: "Suchen…",
    searchAria: "Suchen",
    clearSearchAria: "Suche leeren",
    refreshCatalog: "Katalog aktualisieren",
    catalogRefreshFailed: "Der Katalog konnte nicht aktualisiert werden. Die gespeicherte Version wird angezeigt.",
    noSearchResults: (q) => `Keine Treffer für „${q}“`,

    targetPanelTitle: "Speicherort",
    refreshDrives: "Aktualisieren",
    refreshDrivesHint: "Verbundene SD-Karten aktualisieren",
    tabSdAuto: "SD-Karte",
    tabFolder: "Pfad wählen",
    folderTitle: "Zielordner auswählen",
    emptyDrivesSubTauri: "Lege eine Wii U-SD-Karte (FAT32) ein oder wähle einen Pfad.",
    emptyDrivesTitleTauri: "Keine SD-Karte erkannt",
    emptyDrivesTitleBrowser: "SD-Schreibzugriff nur in der Desktop-App",
    emptyDrivesSubBrowser:
      "In der Browser-Vorschau kannst du Ports ansehen und Eingaben prüfen.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} frei`,
    ofTotalLabel: (total) => `von ${total}`,
    openSd: "SD öffnen",
    ejectSd: "SD auswerfen",
    ejectSdHint: "SD-Karte sicher aushängen und auswerfen",
    ejectNotRemovableHint: "Dieses Laufwerk ist kein Wechseldatenträger",
    changeFolder: "Ordner ändern…",
    chooseFolder: "Ordner wählen…",
    openInFileManager: "Im Dateimanager öffnen",
    folderNotSelected: "Noch kein Ordner gewählt",

    phaseDone: "Fertig",
    phaseCancelled: "Abgebrochen",
    phaseError: "Build fehlgeschlagen",
    phaseProcessing: "Verarbeitung…",
    openFolder: "Ordner öffnen",
    safeEjectSd: "SD sicher auswerfen",

    backToLauncherPage: "Zur Launcher-Seite",
    supportLabel: "Projekt unterstützen",

    toastDrivesFailed: "Laufwerksliste konnte nicht geladen werden",
    toastOpenFolderDesktopOnly: (path) =>
      `Ordner „${path}“ kann nur in der Desktop-App geöffnet werden`,
    toastOpenFolderFailed: (err) => `Ordner konnte nicht geöffnet werden: ${err}`,
    toastFolderPickerDesktopOnly:
      "Die Ordnerauswahl ist in der Desktop-App verfügbar",
    toastFolderPickerFailed: (err) => `Fehler bei der Ordnerauswahl: ${err}`,
    toastEjectDesktopOnly:
      "Sicheres Auswerfen ist in der Desktop-App verfügbar",
    toastFinishBeforeEject: "Build zuerst abschließen oder abbrechen",
    toastFinishBeforeClose: "Beende oder brich den laufenden Build zuerst ab",
    toastEjected: (name) => `Laufwerk „${name}“ sicher ausgeworfen`,
    toastEjectFailed: (err) => `Auswerfen fehlgeschlagen: ${err}`,
    toastSelectTargetFirst:
      "Bitte zuerst eine SD-Karte oder einen Zielordner wählen",
    toastInsufficientSpace: "Nicht genug freier Speicher auf der SD-Karte",
    toastExternalLinkFailed: "Link konnte nicht im Browser geöffnet werden",
    closeNotificationAria: "Benachrichtigung schließen",

    modalSupportText:
      "Dieses Projekt entsteht unabhängig. Kaffee und Server unterstützen:",
    modalClose: "Schließen",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "Std",
    minShort: "Min",

    byoaDropTitle: "Spieldatei oder -ordner hier ablegen",
    byoaMinecraftDropTitle: "Wähle einen Ordner mit Game + Update oder ein .wua-Archiv",
    byoaDropSub: "Ordner, .zip, .7z, .wua, WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Datei wählen…",
    byoaPickFolder: "Ordner wählen…",
    byoaClearInput: "Leeren",
    byoaInspecting: "Dateien werden geprüft…",
    byoaStatusReady: "Bereit",
    byoaStatusNeedsExtra: "Weitere Datei erforderlich",
    byoaStatusNeedsKey: "Wii U Common Key erforderlich",
    byoaStatusVersionMismatch: "Falsche Spielversion",
    byoaStatusIncomplete: "Unvollständige Dateien",
    byoaStatusBlocked: "SDK-Beschränkung",
    byoaStatusUnsupported: "Unbekanntes Format",
    byoaOutputFormat: "Format",
    byoaFormatWuhb: ".wuhb (Aroma)",
    byoaFormatWup: "Installationspaket (WUP)",
    byoaFormatDecrypted: "Entpacktes Paket",
    byoaAdvancedToggle: "Zusätzliche Dateien",
    byoaSecondaryLabel: "Weitere Quelle (Game oder Update v688)",
    byoaAddSecondaryFile: "Datei hinzufügen…",
    byoaAddSecondaryFolder: "Ordner hinzufügen…",
    byoaPatchPackLabel: "Eigenes Patch-Paket (.ppack, optional)",
    byoaPickPatchPack: ".ppack wählen…",
    byoaCommonKeyLabel: "Wii U-Schlüssel (otp.bin / keys.txt oder 32 Hex)",
    byoaCommonKeyShort: "Wii U-Schlüssel",
    byoaCommonKeyPlaceholder: "32 Hex-Zeichen",
    byoaPickKeysFile: "keys.txt / otp.bin wählen",
    byoaChangeKey: "Ändern",
    gameSummaries: {
      "minecraft-wiiu":
        "Zwei unabhängige Bildschirme (TV 1080p + GamePad 480p), skalierte Touch-Steuerung und getrenntes Audio für lokalen Koop.",
      "buckshot-roulette":
        "Vollständiger Wii U-Port in 1080p mit lokalem 1v1-Modus, Controller-Vibration und Wii-Remote-Lautsprecher.",
      "slime-rancher":
        "Wii U-Port von Slime Rancher in scharfem HD mit interaktiver Live-Karte auf dem GamePad.",
      "animal-crossing-nh":
        "Erstellt lokal aus deiner Nintendo-Switch-v1.0.0-Kopie ein installierbares oder entpacktes Wii-U-Paket.",
    },
    byoaReinspect: "Erneut prüfen",
    byoaBuildToSd: "Auf SD speichern",
    byoaBuildToFolder: "In Ordner speichern",
    byoaCancelBuild: "Abbrechen",
    byoaDesktopOnly: "Nur in der Desktop-App verfügbar.",
    byoaBlockersHeading: "Gründe für die Beschränkung:",
    byoaPhaseInspecting: "Dateien werden geprüft…",
    byoaPhaseDownloadingPatch: "Patch wird geladen…",
    byoaPhaseExtracting: "Quelldateien werden gelesen…",
    byoaPhaseConverting: "Assets werden konvertiert…",
    byoaPhasePatching: "Patches werden angewendet…",
    byoaPhasePackingWuhb: ".wuhb wird gepackt…",
    byoaPhasePackingWuhbSd: ".wuhb wird gepackt und auf SD-Karte geschrieben…",
    byoaPhasePackingWup: "WUP wird gepackt…",
    byoaPhasePackingWupSd: "WUP wird gepackt und auf SD-Karte geschrieben…",
    byoaPhaseCopying: "Ausgabe wird geschrieben…",
    byoaPhaseCopyingSd: "Wird auf SD-Karte kopiert…",
    byoaPhaseVerifying: "Dateien werden geprüft…",
    byoaPhaseVerifyingSd: "SD-Karte wird geprüft und abgeschlossen…",
    byoaPhaseDescInspecting:
      "Struktur, Version und Prüfsummen deiner Spielkopie werden überprüft.",
    byoaPhaseDescDownloadingPatch:
      "Patch-Daten des Ports werden geladen und auf Integrität geprüft.",
    byoaPhaseDescExtracting:
      "Quelldateien deiner Spielkopie werden gelesen und entpackt.",
    byoaPhaseDescConverting:
      "Texturen, Audio und Ressourcen werden für Wii U konvertiert.",
    byoaPhaseDescPatching:
      "Kompatibilitäts- und Leistungs-Patches für Wii U werden angewendet.",
    byoaPhaseDescPackingWuhb:
      "Spieldateien werden in eine einzelne .wuhb-Datei für Aroma gepackt.",
    byoaPhaseDescPackingWuhbSd:
      "Spieldateien werden direkt als .wuhb auf deine SD-Karte gestreamt. SD-Karte nicht entfernen.",
    byoaPhaseDescPackingWup:
      "Spieldateien werden verschlüsselt und als installierbares WUP-Paket gepackt.",
    byoaPhaseDescPackingWupSd:
      "Installierbare WUP-Dateien werden erstellt und auf deine SD-Karte geschrieben. SD-Karte nicht entfernen.",
    byoaPhaseDescCopying:
      "Fertige Spieldateien werden in den ausgewählten Zielordner kopiert.",
    byoaPhaseDescCopyingSd:
      "Spieldateien werden auf deine SD-Karte kopiert. Entferne sie nicht vor Abschluss.",
    byoaPhaseDescVerifying:
      "Integrität und Prüfsummen der geschriebenen Dateien werden überprüft.",
    byoaPhaseDescVerifyingSd:
      "Schreibcache wird geleert und Datenintegrität auf der SD-Karte geprüft. SD-Karte nicht entfernen.",
    byoaBuildSuccessToast: "Fertig!",
    byoaBuildCancelledToast: "Abgebrochen",
    byoaBuildErrorToast: "Fehler beim Erstellen",
    byoaEstimatedSize: "Größe",
    byoaStandaloneIntros: {
      "minecraft-wiiu":
        "Erstellt lokal aus deiner Kopie von Minecraft: Wii U Edition (Game + Update) ein Wii U-Paket.",
      "buckshot-roulette":
        "Erstellt lokal aus jeder originalen PC-Kopie von Buckshot Roulette (Steam / itch.io, SP oder MP) ein WUP-, .wuhb- oder entpacktes Paket — kein Wii U Common Key erforderlich.",
      "slime-rancher":
        "Erstellt lokal aus deiner PC-Kopie von Slime Rancher ein Wii U-Paket.",
    },
    byoaAcceptedFormatsShort: {
      "minecraft-wiiu": "Game + Update · Ordner · .wua · .zip · WUP",
      "buckshot-roulette": "Ordner · .pck · .exe · .app · .zip · .7z",
      "slime-rancher": "Ordner · .zip · .7z · .app · .exe",
    },
    byoaTargetSdWuhbHint: (filename) => `Speichert unter sd:/wiiu/apps/${filename}`,
    byoaTargetFolderFileHint: (filename) => `Speichert ${filename} im Ordner`,
    byoaUnpackedFolderHint:
      "Speichert die entpackten Ordner code/, content/, meta/ im gewählten Ordner.",
    byoaWiiuKeyHint:
      "Wähle otp.bin / keys.txt oder gib den 32-stelligen Wii U-Hex-Schlüssel ein (nur lokal).",
    byoaWiiuKeyModeFile: "otp.bin / keys.txt",
    byoaWrongGameMismatch: (expected, detected) =>
      `Diese Dateien gehören zu einem anderen Spiel („${detected}“). Dieser Builder benötigt eine Kopie von „${expected}“.`,
    byoaMinecraftNeedsUpdateHint:
      "Basisspiel (Game) erkannt. Füge das Update (Update v688) hinzu, um die Prüfung abzuschließen.",
    byoaMinecraftNeedsBaseHint:
      "Update v688 erkannt. Füge das Basisspiel (Game) hinzu, um die Prüfung abzuschließen.",
    byoaNeedsExtraHint:
      "Füge die erforderlichen Update-Dateien hinzu, um fortzufahren.",
    byoaNeedsCommonKeyHint:
      "Diese Kopie ist verschlüsselt. Gib otp.bin / keys.txt oder den 32-stelligen Wii U-Schlüssel zum lokalen Lesen an.",
    byoaMinecraftVersionHint:
      "Es wird Minecraft: Wii U Edition Update v688 (EUR, USA oder JPN) benötigt.",
    byoaVersionMismatchHint:
      "Die erkannte Spielversion ist nicht mit diesem Builder kompatibel.",
    byoaIncompleteHint:
      "Einige erforderliche Spieldateien fehlen. Prüfe die Vollständigkeit deiner Kopie.",
    byoaBlockedHint:
      "Der automatische Build ist für diese Dateikonfiguration nicht verfügbar.",
    byoaUnsupportedMinecraft:
      "Keine gültige Kopie von Minecraft: Wii U Edition erkannt. Wähle einen Ordner mit Game + Update, .wua, .zip oder WUP.",
    byoaUnsupportedBuckshot:
      "Keine gültige PC-Kopie von Buckshot Roulette erkannt. Wähle einen Spielordner, .pck, .exe, .app, .zip oder .7z.",
    byoaUnsupportedSlime:
      "Keine gültige PC-Kopie von Slime Rancher 1 erkannt (Slime Rancher 2 wird nicht unterstützt). Wähle einen Spielordner, .zip, .7z, .app oder .exe.",
    byoaUnsupportedGeneric:
      "Unbekanntes Datei- oder Ordnerformat. Wähle eine Kopie des passenden Spiels.",
    byoaBuildRunningNote: "Der Build wird lokal auf deinem Computer erstellt.",
    byoaErrorExplainDiskSpace:
      "Nicht genug freier Speicherplatz auf dem Laufwerk oder der SD-Karte. Gib Speicher frei und versuche es erneut.",
    byoaErrorExplainWiiuKey:
      "Der Wii U-Schlüssel (otp.bin / keys.txt oder 32 Hex-Zeichen) fehlt oder ist ungültig. Prüfe den Schlüssel oder wechsle zu .wuhb / „Entpacktes Paket“.",
    byoaErrorExplainWiiuKeyNoWuhb:
      "Der Wii U-Schlüssel (otp.bin / keys.txt oder 32 Hex-Zeichen) fehlt oder ist ungültig. Prüfe den Schlüssel oder wechsle zu „Entpacktes Paket“.",
    byoaErrorExplainWrongCopy:
      "Die gewählte Spielkopie ist nicht kompatibel, unvollständig oder ohne das benötigte Update. Prüfe deine Dateien und wiederhole den Vorgang.",
    byoaErrorExplainNetwork:
      "Benötigte Build-Daten konnten nicht geladen werden. Prüfe Internetverbindung, VPN oder Firewall und klicke auf Wiederholen.",
    byoaErrorExplainGeneric:
      "Während des Builds ist ein Fehler aufgetreten. Versuche es erneut — vollständige Details findest du unten im Protokoll.",
    byoaExtraAttachedLabel: (count) => `+${count} extra`,

    cardBuildFromCopy: "Erstellen",
    cardInspectCopy: "Details",
    cardComingSoon: "Bald",
    cardBuildingBtn: () => "Öffnen",
    activityPanelTitle: "Aktivität",
    activityOpenProgress: "Öffnen",
    activityCancel: "Abbrechen",
    activityClearHistory: "Leeren",
    activityOtherBuildBusy:
      "Ein anderer Vorgang läuft bereits. Bitte warte bis zum Abschluss oder brich ihn ab.",
    modalMinimizeToBg: "Minimieren",
    modalCloseKeepRunningHint: "Fenster schließen (läuft im Hintergrund weiter)",
    modalDestinationLabel: "Zielort",
    modalTargetQuickPick: "Ordner wählen…",
    modalLegalRequirementLabel: "Erforderliche Kopie",
    modalVersionsLabel: "Versionen",
    modalFormatsLabel: "Formate",
    modalComingSoonTitle: "Demnächst",
    modalBuildAgain: "Wiederholen",
    modalElapsedSec: (sec) => `Fertig in ${sec} s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Wii U-Kopie von Minecraft: Wii U Edition (Game + Update v688)",
        versions: "Game + Update (v688) · EUR, USA, JPN",
        formats: "Ordner mit Game + Update, .wua, .zip oder WUP",
        notes:
          "Ressourcen stammen aus deiner Kopie; der DualScreen-Patch wird automatisch geladen.",
      },
      "buckshot-roulette": {
        requiredCopy:
          "Jede originale PC-Kopie von Buckshot Roulette (Steam oder itch.io, SP oder MP)",
        versions:
          "Jede PC-Version (Steam / itch.io, SP oder MP · Windows, macOS oder Linux)",
        formats: "Spielordner, .pck, .exe, .app, .zip oder .7z",
        notes:
          "Jede echte PC-Kopie (SP oder MP) wird unterstützt; für WUP, .wuhb und entpackte Pakete ist kein Wii U Common Key erforderlich.",
      },
      "slime-rancher": {
        requiredCopy: "PC-Kopie von Slime Rancher (Steam, GOG oder Epic)",
        versions: "Jede PC-Version",
        formats: "Spielordner, .zip, .7z, .app oder .exe",
        notes:
          "Jede gültige PC-Kopie wird akzeptiert; die Paketerstellung erfolgt automatisch.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Nintendo Switch-Kopie von Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z oder Ordner",
        notes:
          "Erstellt aus deiner Nintendo Switch v1.0.0-Kopie ein Installationspaket oder entpacktes Paket für Wii U.",
      },
    },

    acnhBuilderPill: "Build aus v1.0.0-Kopie",
    acnhAcceptedFormatsHint: "XCI · NSP · NSZ · XCZ · NCA · ZIP · 7Z · Ordner",
    acnhOpenBuilderBtn: "Bauen",
    acnhStandaloneTitle: "ACNH Wii U Builder",
    acnhStandaloneSub: "Wii U Builder",
    acnhStandaloneIntro:
      "Erstellt lokal aus deiner Switch v1.0.0-Kopie ein Wii U-Paket.",
    acnhModalTitle: "Animal Crossing: New Horizons",
    acnhModalSubtitle: "Lokaler Build aus deiner Switch v1.0.0-Kopie",
    acnhCloseBuilderAria: "Builder schließen",
    acnhCloseWarningActive:
      "Der Build läuft gerade. Bitte zuerst abbrechen oder abwarten.",

    acnhFastCardTitle: "Schnelles Update (~10 Sek.)",
    acnhFastCardSub:
      "Spieldateien sind bereits im Cache — aktualisiere ohne erneute Dateiauswahl.",
    acnhFastUseCacheBtn: "Cache nutzen",
    acnhFastUsingCacheBadge: "Aus Cache",
    acnhFastSwitchToCopyBtn: "Kopie wählen",
    acnhFastUpdateBtn: "Schnell aktualisieren",
    acnhCacheStatusMeta: (size) => `Build-Cache: ${size}`,
    acnhClearCacheBtn: "Cache leeren",
    acnhClearCacheDone: "Build-Cache geleert",
    acnhClearCacheFailed: (err) => `Cache konnte nicht geleert werden: ${err}`,

    acnhStep1Title: "Spielkopie",
    acnhDropTitle: "Datei oder Ordner hier ablegen",
    acnhDropTitleActive: "Loslassen zum Prüfen",
    acnhDropFormats: ".xci · .nsp · .nsz · .xcz · .nca · .zip · .7z",
    acnhPickFileBtn: "Datei wählen",
    acnhPickFolderBtn: "Ordner wählen",
    acnhPickFileDialogTitle: "Switch v1.0.0-Datei wählen",
    acnhPickFolderDialogTitle: "Switch v1.0.0-Ordner wählen",
    acnhChangeSourceBtn: "Ändern",
    acnhInspectingSource: "Dateien werden geprüft…",
    acnhSourceValidBadge: "v1.0.0 verifiziert",
    acnhSourceInvalidBadge: "Nicht kompatibel",
    acnhSourceNeedsKeysBadge: "prod.keys erforderlich",
    acnhEstimatedSizeLabel: (size) => `~${size}`,
    acnhFormatLabel: (fmt) => fmt,
    acnhInspectError: (err) => `Prüfung fehlgeschlagen: ${err}`,
    acnhDesktopOnlyNotice:
      "Lokaler Build und Dateizugriff sind nur in der Desktop-App verfügbar.",

    acnhProdKeysTitle: "Switch-Schlüssel (prod.keys)",
    acnhProdKeysAutoDetected: "Automatisch erkannt",
    acnhProdKeysMissingHint:
      "Wähle deine prod.keys-Datei zum lokalen Lesen der Kopie.",
    acnhProdKeysBrowseBtn: "prod.keys wählen…",
    acnhProdKeysDialogTitle: "prod.keys auswählen",
    acnhProdKeysPlaceholder: "Keine prod.keys gewählt",

    acnhStep2Title: "Zielort",
    acnhStep2LockedBtn: "Ziel wählen",
    acnhStep2LockedHint: "Zuerst Spielkopie auswählen",
    acnhTargetTabSd: "SD-Karte",
    acnhTargetTabFolder: "Ordner",
    acnhUnpackedOption: "Entpacktes Paket",
    acnhTargetSdHint: (folder) => `Speichert unter sd:/install/${folder}/`,
    acnhTargetFolderHint: (folder) =>
      `Speichert das Installationspaket unter ${folder}/`,
    acnhTargetUnpackedHint:
      "Speichert code/, content/, meta/ — kein Wii U-Schlüssel nötig.",
    acnhPackageWupLabel: "Installationspaket",
    acnhPackageUnpackedLabel: "Entpacktes Paket",
    acnhOtpTitle: "Wii U-Schlüssel",
    acnhOtpHint:
      "Wähle otp.bin oder gib den 32-stelligen Hex-Schlüssel ein (nur lokal).",
    acnhOtpAutoFound: "Gefundene otp.bin:",
    acnhOtpBrowseBtn: "otp.bin wählen…",
    acnhOtpDialogTitle: "otp.bin auswählen",
    acnhOtpModeFile: "otp.bin-Datei",
    acnhOtpModeHex: "Schlüssel (32 Hex)",
    acnhOtpFilePlaceholder: "Keine otp.bin gewählt",
    acnhOtpHexPlaceholder: "32 Hex-Zeichen",
    acnhOtpShowKeyAria: "Schlüssel anzeigen",
    acnhOtpHideKeyAria: "Schlüssel verbergen",
    acnhOtpInvalidHex: "Genau 32 Hex-Zeichen eingeben (0–9, A–F)",
    acnhOtpReady: "Schlüssel gesetzt",
    acnhOtpEditBtn: "Ändern",
    acnhInsufficientSdSpace: (need, free) =>
      `Zu wenig Speicher auf der SD: benötigt ~${need}, frei ${free}.`,

    acnhStep3Title: "Erstellen",
    acnhStep3LockedHint: "Zuerst Kopie und Zielort wählen",
    acnhStartBuildBtn: "Erstellen",
    acnhStartBuildUnpackedBtn: "Entpacktes Paket erstellen",
    acnhCancelBuildBtn: "Abbrechen",
    acnhCancellingBtn: "Wird abgebrochen…",
    acnhBuildRunningNote: "Erster Build dauert ca. 10–20 Min.",
    acnhFastRunningNote: "Update aus Cache dauert ca. 10 Sek.",
    acnhElapsedLabel: "Dauer",
    acnhStageCounter: (cur, total) => `Schritt ${cur} von ${total}`,
    acnhStageInspecting: "Dateien werden geprüft",
    acnhStageDownloadingKit: "Build-Komponenten werden geladen",
    acnhStageExtractingSwitch: "Spielkopie wird entpackt",
    acnhStageLiftingCode: "Code wird vorbereitet",
    acnhStageCompilingRpls: "Code wird kompiliert",
    acnhStageCompilingShaders: "Shader werden kompiliert",
    acnhStageConvertingRomfs: "Ressourcen werden konvertiert",
    acnhStageStagingTitle: "Spieldateien werden erstellt",
    acnhStagePackingWup: "Paket wird gepackt",
    acnhStageVerifyingWup: "Integrität wird geprüft",
    acnhStageCopyingSd: "Kopiere auf SD-Karte",
    acnhStageCopyingFiles: "Dateien werden kopiert",
    acnhCopyPassWritingSd: "Schreiben auf SD",
    acnhCopyPassWritingFiles: "Dateien schreiben",
    acnhCopyPassVerifyingSd: "Prüfung auf SD",
    acnhCopyPassVerifyingFiles: "Dateien prüfen",
    acnhStageDescPackingWup:
      "Spieldateien werden verschlüsselt und in ein installierbares WUP-Paket gepackt.",
    acnhStageDescVerifyingWup:
      "Integrität und Prüfsummen aller WUP-Paketdateien werden überprüft.",
    acnhStageDescCopyingSd:
      "Das fertige Paket wird auf deine SD-Karte kopiert und jede Datei geprüft — SD-Karte nicht entfernen.",
    acnhStageDescCopyingFiles:
      "Die fertigen Spieldateien werden in den Zielordner kopiert und auf Integrität geprüft.",
    acnhStageDone: "Build abgeschlossen",
    acnhStageCancelled: "Build abgebrochen",
    acnhStageError: "Build fehlgeschlagen",
    acnhStageUnknown: "Wird erstellt…",

    acnhBuildDoneTitle: "Build abgeschlossen",
    acnhBuildDoneRuntimeUpdate: "Build aktualisiert",
    acnhBuildDoneMeta: (files, size, elapsed) =>
      `${files} ${files === 1 ? "Datei" : "Dateien"} · ${size} · ${elapsed}`,
    acnhBuildErrorTitle: "Build fehlgeschlagen",
    acnhErrorStageLabel: (stage) => `Schritt: ${stage}`,
    acnhErrorExplainPythonKit:
      "Die Build-Komponenten sind veraltet oder unvollständig (fehlendes Python-Modul). Klicke auf „Cache leeren & wiederholen“, um ein frisches Paket zu laden.",
    acnhErrorExplainDiskSpace:
      "Nicht genug freier Speicherplatz auf dem Laufwerk oder der SD-Karte. Gib mindestens 16 GB auf dem Systemlaufwerk (und Ziel) frei und versuche es erneut.",
    acnhErrorExplainNetwork:
      "Build-Komponenten oder Manifest konnten nicht über das Netzwerk geladen werden. Prüfe Internetverbindung, VPN oder Firewall und klicke auf Wiederholen.",
    acnhErrorExplainOtpKey:
      "Die Datei otp.bin oder der 32-stellige Wii U-Schlüssel fehlt oder ist ungültig. Prüfe den Schlüssel in Schritt 2 oder wähle „Entpacktes Paket“.",
    acnhErrorExplainProdKeys:
      "Die Switch-Kopie konnte nicht entschlüsselt werden: prod.keys fehlt, ist veraltet oder ungültig. Wähle eine gültige prod.keys deiner Konsole und wiederhole den Vorgang.",
    acnhErrorExplainVersion:
      "Die gewählte Spielkopie entspricht nicht der Basisversion Nintendo Switch v1.0.0. Verwende eine unveränderte v1.0.0-Kopie ohne integrierte Updates.",
    acnhErrorExplainPermission:
      "Zugriff auf eine Datei oder einen Ordner wurde verweigert oder durch Antivirus bzw. Schreibschutz blockiert. Prüfe SD-Schreibschutz, Berechtigungen oder Antivirus-Ausnahmen.",
    acnhErrorExplainGeneric:
      "Während des Builds ist ein unerwarteter Fehler aufgetreten. Versuche es erneut oder leere den Cache — vollständige Details findest du unten.",
    acnhErrorTechnicalDetails: "Technische Details",
    acnhErrorCopyLogBtn: "Protokoll kopieren",
    acnhErrorLogCopied: "Protokoll kopiert",
    acnhErrorOpenLogsBtn: "Protokollordner öffnen",
    acnhErrorRetryBtn: "Wiederholen",
    acnhErrorClearAndRetryBtn: "Cache leeren & wiederholen",
    acnhBuildCancelledTitle: "Build abgebrochen",
    acnhBuildAgainBtn: "Erneut erstellen",
    acnhToastBuildCancelled: "Build abgebrochen",
    acnhToastBuildDone: "Build abgeschlossen",
    acnhToastBuildFailed: "Build fehlgeschlagen",
    acnhToastKeysLoaded: (files) => `Schlüsseldatei geladen: ${files}`,
    acnhToastPickFailed: (err) => `Dateiauswahl fehlgeschlagen: ${err}`,
  },

  fr: {
    browserPreview: "Aperçu web",
    switchToDark: "Passer au thème sombre",
    switchToLight: "Passer au thème clair",
    toggleThemeAria: "Changer de thème",
    languageAria: "Langue de l’interface",

    libraryHeading: "Bibliothèque de ports",
    filterAria: "Filtre du catalogue",
    filterAll: "Tous",
    filterReady: "Prêts",
    filterWip: "En cours",
    searchPlaceholder: "Rechercher…",
    searchAria: "Rechercher",
    clearSearchAria: "Effacer la recherche",
    refreshCatalog: "Actualiser le catalogue",
    catalogRefreshFailed: "Impossible d’actualiser le catalogue. La version enregistrée reste affichée.",
    noSearchResults: (q) => `Aucun résultat pour « ${q} »`,

    targetPanelTitle: "Enregistrer dans",
    refreshDrives: "Actualiser",
    refreshDrivesHint: "Actualiser les cartes SD connectées",
    tabSdAuto: "Carte SD",
    tabFolder: "Choisir un dossier",
    folderTitle: "Choisir le dossier de destination",
    emptyDrivesSubTauri: "Insérez une carte SD Wii U (FAT32) ou choisissez un dossier.",
    emptyDrivesTitleTauri: "Aucune carte SD détectée",
    emptyDrivesTitleBrowser: "L’écriture SD nécessite l’application bureau",
    emptyDrivesSubBrowser:
      "Dans l’aperçu web, vous pouvez parcourir les ports et l’interface.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} libres`,
    ofTotalLabel: (total) => `sur ${total}`,
    openSd: "Ouvrir SD",
    ejectSd: "Éjecter SD",
    ejectSdHint: "Démonter et éjecter la carte SD en toute sécurité",
    ejectNotRemovableHint: "Ce volume n’est pas un support amovible",
    changeFolder: "Changer de dossier…",
    chooseFolder: "Choisir un dossier…",
    openInFileManager: "Ouvrir dans le gestionnaire de fichiers",
    folderNotSelected: "Aucun dossier sélectionné",

    phaseDone: "Terminé",
    phaseCancelled: "Annulé",
    phaseError: "Échec de la compilation",
    phaseProcessing: "Traitement…",
    openFolder: "Ouvrir le dossier",
    safeEjectSd: "Éjecter la SD",

    backToLauncherPage: "Retour à la page du launcher",
    supportLabel: "Soutenir le projet",

    toastDrivesFailed: "Impossible de lister les disques connectés",
    toastOpenFolderDesktopOnly: (path) =>
      `L’ouverture de « ${path} » est disponible dans l’application bureau`,
    toastOpenFolderFailed: (err) => `Impossible d’ouvrir le dossier : ${err}`,
    toastFolderPickerDesktopOnly:
      "Le sélecteur de dossier natif est disponible dans l’application de bureau",
    toastFolderPickerFailed: (err) => `Erreur de sélection du dossier : ${err}`,
    toastEjectDesktopOnly:
      "L’éjection sécurisée est disponible dans l’application bureau",
    toastFinishBeforeEject: "Terminez ou annulez d’abord la compilation",
    toastFinishBeforeClose:
      "Terminez ou annulez d’abord la compilation en cours",
    toastEjected: (name) => `Volume « ${name} » éjecté en toute sécurité`,
    toastEjectFailed: (err) => `Échec de l’éjection : ${err}`,
    toastSelectTargetFirst:
      "Sélectionnez d’abord une carte SD ou un dossier de destination",
    toastInsufficientSpace: "Espace libre insuffisant sur la carte SD",
    toastExternalLinkFailed: "Impossible d’ouvrir le lien dans le navigateur",
    closeNotificationAria: "Fermer la notification",

    modalSupportText:
      "Projet développé indépendamment. Soutenir le café et les serveurs :",
    modalClose: "Fermer",

    byteUnits: ["o", "Ko", "Mo", "Go", "To"],
    speedMbUnit: "Mo/s",
    speedKbUnit: "Ko/s",
    hourShort: "h",
    minShort: "min",

    byoaDropTitle: "Déposez le fichier ou dossier du jeu ici",
    byoaMinecraftDropTitle: "Sélectionnez un dossier avec Game + Update ou une archive .wua",
    byoaDropSub: "Dossiers, .zip, .7z, .wua, WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Choisir un fichier…",
    byoaPickFolder: "Choisir un dossier…",
    byoaClearInput: "Effacer",
    byoaInspecting: "Vérification des fichiers…",
    byoaStatusReady: "Prêt",
    byoaStatusNeedsExtra: "Fichier supplémentaire requis",
    byoaStatusNeedsKey: "Wii U Common Key requise",
    byoaStatusVersionMismatch: "Version incompatible",
    byoaStatusIncomplete: "Fichiers incomplets",
    byoaStatusBlocked: "Restriction SDK",
    byoaStatusUnsupported: "Format non reconnu",
    byoaOutputFormat: "Format",
    byoaFormatWuhb: ".wuhb (Aroma)",
    byoaFormatWup: "Paquet d’installation (WUP)",
    byoaFormatDecrypted: "Paquet décompressé",
    byoaAdvancedToggle: "Fichiers supplémentaires",
    byoaSecondaryLabel: "Source secondaire (Game ou Update v688)",
    byoaAddSecondaryFile: "Ajouter un fichier…",
    byoaAddSecondaryFolder: "Ajouter un dossier…",
    byoaPatchPackLabel: "Patch pack personnalisé (.ppack, facultatif)",
    byoaPickPatchPack: "Choisir .ppack…",
    byoaCommonKeyLabel: "Clé Wii U (otp.bin / keys.txt ou 32 hex)",
    byoaCommonKeyShort: "Clé Wii U",
    byoaCommonKeyPlaceholder: "32 caractères hex",
    byoaPickKeysFile: "Choisir keys.txt / otp.bin",
    byoaChangeKey: "Modifier",
    gameSummaries: {
      "minecraft-wiiu":
        "Deux écrans indépendants (TV 1080p + GamePad 480p), interface tactile adaptée et audio séparé en coopération locale.",
      "buckshot-roulette":
        "Portage complet pour Wii U en 1080p avec mode 1v1 local, vibrations et son sur le haut-parleur de la Wii Remote.",
      "slime-rancher":
        "Portage Wii U de Slime Rancher en HD avec carte interactive en direct sur l’écran du GamePad.",
      "animal-crossing-nh":
        "Assemble localement sur votre PC un paquet Wii U installable ou décompressé à partir de votre copie Nintendo Switch v1.0.0.",
    },
    byoaReinspect: "Revérifier",
    byoaBuildToSd: "Enregistrer sur la SD",
    byoaBuildToFolder: "Enregistrer dans le dossier",
    byoaCancelBuild: "Annuler",
    byoaDesktopOnly: "Disponible dans l’application de bureau.",
    byoaBlockersHeading: "Raisons de la restriction :",
    byoaPhaseInspecting: "Vérification des fichiers…",
    byoaPhaseDownloadingPatch: "Téléchargement du patch…",
    byoaPhaseExtracting: "Lecture des fichiers source…",
    byoaPhaseConverting: "Conversion des ressources…",
    byoaPhasePatching: "Application des patchs…",
    byoaPhasePackingWuhb: "Empaquetage .wuhb…",
    byoaPhasePackingWuhbSd: "Empaquetage et écriture .wuhb sur la carte SD…",
    byoaPhasePackingWup: "Empaquetage WUP…",
    byoaPhasePackingWupSd: "Empaquetage et écriture WUP sur la carte SD…",
    byoaPhaseCopying: "Écriture du résultat…",
    byoaPhaseCopyingSd: "Copie sur la carte SD…",
    byoaPhaseVerifying: "Vérification des fichiers…",
    byoaPhaseVerifyingSd: "Vérification et finalisation sur la carte SD…",
    byoaPhaseDescInspecting:
      "Vérification de la structure, de la version et des sommes de contrôle de votre copie.",
    byoaPhaseDescDownloadingPatch:
      "Téléchargement des données du patch et vérification de leur intégrité.",
    byoaPhaseDescExtracting:
      "Lecture et extraction des fichiers source de votre copie du jeu.",
    byoaPhaseDescConverting:
      "Conversion des textures, de l’audio et des ressources pour Wii U.",
    byoaPhaseDescPatching:
      "Application des patchs de compatibilité et d’optimisation pour Wii U.",
    byoaPhaseDescPackingWuhb:
      "Empaquetage des fichiers du jeu dans un seul fichier .wuhb pour Aroma.",
    byoaPhaseDescPackingWuhbSd:
      "Empaquetage en flux continu du jeu en .wuhb directement sur votre carte SD. Ne retirez pas la carte SD.",
    byoaPhaseDescPackingWup:
      "Chiffrement et empaquetage des fichiers du jeu en paquet WUP installable.",
    byoaPhaseDescPackingWupSd:
      "Création et écriture des fichiers WUP installables sur votre carte SD. Ne retirez pas la carte SD.",
    byoaPhaseDescCopying:
      "Copie des fichiers du jeu assemblés dans le dossier sélectionné.",
    byoaPhaseDescCopyingSd:
      "Copie des fichiers du jeu sur votre carte SD. Ne la retirez pas avant la fin.",
    byoaPhaseDescVerifying:
      "Vérification de l’intégrité et des sommes de contrôle des fichiers écrits.",
    byoaPhaseDescVerifyingSd:
      "Vidage du cache d’écriture et vérification de l’intégrité des données sur votre carte SD. Ne la retirez pas.",
    byoaBuildSuccessToast: "Terminé !",
    byoaBuildCancelledToast: "Annulé",
    byoaBuildErrorToast: "Échec de la compilation",
    byoaEstimatedSize: "Taille",
    byoaStandaloneIntros: {
      "minecraft-wiiu":
        "Compile localement votre copie de Minecraft: Wii U Edition (Game + Update) en paquet pour Wii U.",
      "buckshot-roulette":
        "Compile localement toute copie PC authentique de Buckshot Roulette (Steam / itch.io, SP ou MP) en WUP, .wuhb ou paquet décompressé — aucune Wii U Common Key requise.",
      "slime-rancher":
        "Compile localement votre copie PC de Slime Rancher en paquet pour Wii U.",
    },
    byoaAcceptedFormatsShort: {
      "minecraft-wiiu": "Game + Update · Dossier · .wua · .zip · WUP",
      "buckshot-roulette": "Dossier · .pck · .exe · .app · .zip · .7z",
      "slime-rancher": "Dossier · .zip · .7z · .app · .exe",
    },
    byoaTargetSdWuhbHint: (filename) => `Enregistre dans sd:/wiiu/apps/${filename}`,
    byoaTargetFolderFileHint: (filename) => `Enregistre ${filename} dans le dossier`,
    byoaUnpackedFolderHint:
      "Enregistre les dossiers décompressés code/, content/, meta/ dans le dossier sélectionné.",
    byoaWiiuKeyHint:
      "Choisissez otp.bin / keys.txt ou saisissez votre clé Wii U de 32 caractères hex (local uniquement).",
    byoaWiiuKeyModeFile: "otp.bin / keys.txt",
    byoaWrongGameMismatch: (expected, detected) =>
      `Ces fichiers appartiennent à un autre jeu (« ${detected} »). Cet outil nécessite une copie de « ${expected} ».`,
    byoaMinecraftNeedsUpdateHint:
      "Jeu de base (Game) détecté. Ajoutez la mise à jour (Update v688) pour terminer la vérification.",
    byoaMinecraftNeedsBaseHint:
      "Mise à jour v688 détectée. Ajoutez le jeu de base (Game) pour terminer la vérification.",
    byoaNeedsExtraHint:
      "Ajoutez les fichiers de mise à jour requis pour continuer.",
    byoaNeedsCommonKeyHint:
      "Cette copie est chiffrée. Fournissez otp.bin / keys.txt ou votre clé Wii U (32 hex) pour la lire localement.",
    byoaMinecraftVersionHint:
      "La mise à jour Minecraft: Wii U Edition Update v688 (EUR, USA ou JPN) est requise.",
    byoaVersionMismatchHint:
      "La version détectée ne correspond pas à celle attendue.",
    byoaIncompleteHint:
      "Certains fichiers obligatoires du jeu manquent. Vérifiez l’intégrité de votre copie.",
    byoaBlockedHint:
      "La compilation automatique n’est pas disponible pour cette configuration.",
    byoaUnsupportedMinecraft:
      "Copie Minecraft: Wii U Edition non reconnue. Sélectionnez un dossier avec Game + Update, .wua, .zip ou WUP.",
    byoaUnsupportedBuckshot:
      "Copie PC de Buckshot Roulette non reconnue. Sélectionnez un dossier du jeu, .pck, .exe, .app, .zip ou .7z.",
    byoaUnsupportedSlime:
      "Copie PC de Slime Rancher 1 non reconnue (Slime Rancher 2 n’est pas pris en charge). Sélectionnez un dossier du jeu, .zip, .7z, .app ou .exe.",
    byoaUnsupportedGeneric:
      "Format de fichier ou dossier non reconnu. Sélectionnez une copie du jeu attendu.",
    byoaBuildRunningNote: "La compilation s’effectue localement sur votre ordinateur.",
    byoaErrorExplainDiskSpace:
      "Espace libre insuffisant sur votre disque ou carte SD. Libérez de l’espace puis réessayez.",
    byoaErrorExplainWiiuKey:
      "La clé Wii U (otp.bin / keys.txt ou 32 hex) est manquante ou invalide. Vérifiez la clé ou passez en .wuhb / « Paquet décompressé ».",
    byoaErrorExplainWiiuKeyNoWuhb:
      "La clé Wii U (otp.bin / keys.txt ou 32 hex) est manquante ou invalide. Vérifiez la clé ou passez en « Paquet décompressé ».",
    byoaErrorExplainWrongCopy:
      "La copie sélectionnée est incompatible, incomplète ou sans la mise à jour requise. Vérifiez vos fichiers et réessayez.",
    byoaErrorExplainNetwork:
      "Impossible de télécharger les données requises. Vérifiez votre connexion Internet, VPN ou pare-feu puis cliquez sur Réessayer.",
    byoaErrorExplainGeneric:
      "Une erreur inattendue est survenue pendant la compilation. Réessayez — les détails techniques figurent ci-dessous.",
    byoaExtraAttachedLabel: (count) => `+${count} suppl.`,

    cardBuildFromCopy: "Compiler",
    cardInspectCopy: "Détails",
    cardComingSoon: "Bientôt",
    cardBuildingBtn: () => "Ouvrir",
    activityPanelTitle: "Activité",
    activityOpenProgress: "Ouvrir",
    activityCancel: "Annuler",
    activityClearHistory: "Effacer",
    activityOtherBuildBusy:
      "Un autre traitement est déjà en cours. Attendez la fin ou annulez-le d’abord.",
    modalMinimizeToBg: "Réduire",
    modalCloseKeepRunningHint: "Fermer la fenêtre (continue en arrière-plan)",
    modalDestinationLabel: "Destination",
    modalTargetQuickPick: "Choisir un dossier…",
    modalLegalRequirementLabel: "Copie requise",
    modalVersionsLabel: "Versions",
    modalFormatsLabel: "Formats",
    modalComingSoonTitle: "Bientôt",
    modalBuildAgain: "Recommencer",
    modalElapsedSec: (sec) => `Terminé en ${sec} s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Copie Wii U de Minecraft: Wii U Edition (Game + Update v688)",
        versions: "Game + Update (v688) · EUR, USA, JPN",
        formats: "Dossier avec Game + Update, .wua, .zip ou WUP",
        notes:
          "Les ressources proviennent de votre copie ; le patch DualScreen se télécharge automatiquement.",
      },
      "buckshot-roulette": {
        requiredCopy:
          "Toute copie PC authentique de Buckshot Roulette (Steam ou itch.io, SP ou MP)",
        versions:
          "Toute version PC (Steam / itch.io, SP ou MP · Windows, macOS ou Linux)",
        formats: "Dossier du jeu, .pck, .exe, .app, .zip ou .7z",
        notes:
          "Toute copie PC authentique (SP ou MP) est prise en charge ; aucune Wii U Common Key n’est requise pour WUP, .wuhb ou le paquet décompressé.",
      },
      "slime-rancher": {
        requiredCopy: "Copie PC de Slime Rancher (Steam, GOG ou Epic)",
        versions: "Toute version PC",
        formats: "Dossier du jeu, .zip, .7z, .app ou .exe",
        notes:
          "Toute copie PC authentique est acceptée ; la création du paquet se fait automatiquement.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Copie Nintendo Switch d’Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z ou dossier",
        notes:
          "Compile depuis votre copie Nintendo Switch v1.0.0 en paquet d’installation ou décompressé pour Wii U.",
      },
    },

    acnhBuilderPill: "Compiler depuis v1.0.0",
    acnhAcceptedFormatsHint: "XCI · NSP · NSZ · XCZ · NCA · ZIP · 7Z · Dossier",
    acnhOpenBuilderBtn: "Compiler",
    acnhStandaloneTitle: "ACNH Wii U Builder",
    acnhStandaloneSub: "Wii U Builder",
    acnhStandaloneIntro:
      "Compile localement votre copie Switch v1.0.0 en paquet pour Wii U.",
    acnhModalTitle: "Animal Crossing: New Horizons",
    acnhModalSubtitle: "Compilation locale depuis votre copie Switch v1.0.0",
    acnhCloseBuilderAria: "Fermer",
    acnhCloseWarningActive:
      "Une compilation est en cours. Annulez-la ou attendez la fin.",

    acnhFastCardTitle: "Mise à jour rapide (~10 s)",
    acnhFastCardSub:
      "Les fichiers du jeu sont déjà en cache — mettez à jour sans re-sélectionner votre copie.",
    acnhFastUseCacheBtn: "Utiliser le cache",
    acnhFastUsingCacheBadge: "Depuis le cache",
    acnhFastSwitchToCopyBtn: "Choisir une copie",
    acnhFastUpdateBtn: "Mise à jour rapide",
    acnhCacheStatusMeta: (size) => `Cache : ${size}`,
    acnhClearCacheBtn: "Vider le cache",
    acnhClearCacheDone: "Cache vidé",
    acnhClearCacheFailed: (err) => `Échec du nettoyage du cache : ${err}`,

    acnhStep1Title: "Copie du jeu",
    acnhDropTitle: "Déposez votre fichier ou dossier ici",
    acnhDropTitleActive: "Relâchez pour vérifier",
    acnhDropFormats: ".xci · .nsp · .nsz · .xcz · .nca · .zip · .7z",
    acnhPickFileBtn: "Choisir un fichier",
    acnhPickFolderBtn: "Choisir un dossier",
    acnhPickFileDialogTitle: "Sélectionner un fichier Switch v1.0.0",
    acnhPickFolderDialogTitle: "Sélectionner un dossier Switch v1.0.0",
    acnhChangeSourceBtn: "Changer",
    acnhInspectingSource: "Vérification des fichiers…",
    acnhSourceValidBadge: "v1.0.0 vérifiée",
    acnhSourceInvalidBadge: "Version incompatible",
    acnhSourceNeedsKeysBadge: "prod.keys requis",
    acnhEstimatedSizeLabel: (size) => `~${size}`,
    acnhFormatLabel: (fmt) => fmt,
    acnhInspectError: (err) => `Erreur de vérification : ${err}`,
    acnhDesktopOnlyNotice:
      "La compilation locale nécessite l’application de bureau.",

    acnhProdKeysTitle: "Clés Switch (prod.keys)",
    acnhProdKeysAutoDetected: "Détecté automatiquement",
    acnhProdKeysMissingHint:
      "Sélectionnez votre fichier prod.keys pour lire cette copie localement.",
    acnhProdKeysBrowseBtn: "Choisir prod.keys…",
    acnhProdKeysDialogTitle: "Sélectionner prod.keys",
    acnhProdKeysPlaceholder: "Aucun prod.keys sélectionné",

    acnhStep2Title: "Destination",
    acnhStep2LockedBtn: "Choisir la destination",
    acnhStep2LockedHint: "Sélectionnez d’abord la copie du jeu",
    acnhTargetTabSd: "Carte SD",
    acnhTargetTabFolder: "Dossier",
    acnhUnpackedOption: "Paquet décompressé",
    acnhTargetSdHint: (folder) => `Enregistre dans sd:/install/${folder}/`,
    acnhTargetFolderHint: (folder) =>
      `Enregistre le paquet d’installation dans ${folder}/`,
    acnhTargetUnpackedHint:
      "Enregistre code/, content/, meta/ — aucune clé Wii U requise.",
    acnhPackageWupLabel: "Paquet d’installation",
    acnhPackageUnpackedLabel: "Paquet décompressé",
    acnhOtpTitle: "Clé Wii U",
    acnhOtpHint:
      "Choisissez otp.bin ou saisissez la clé de 32 caractères hex (local uniquement).",
    acnhOtpAutoFound: "otp.bin détectés :",
    acnhOtpBrowseBtn: "Choisir otp.bin…",
    acnhOtpDialogTitle: "Sélectionner otp.bin",
    acnhOtpModeFile: "Fichier otp.bin",
    acnhOtpModeHex: "Clé (32 hex)",
    acnhOtpFilePlaceholder: "Aucun otp.bin sélectionné",
    acnhOtpHexPlaceholder: "32 caractères hex",
    acnhOtpShowKeyAria: "Afficher la clé",
    acnhOtpHideKeyAria: "Masquer la clé",
    acnhOtpInvalidHex: "Saisissez exactement 32 caractères hex (0–9, A–F)",
    acnhOtpReady: "Clé définie",
    acnhOtpEditBtn: "Changer",
    acnhInsufficientSdSpace: (need, free) =>
      `Espace insuffisant sur la SD : ~${need} requis, ${free} libres.`,

    acnhStep3Title: "Compilation",
    acnhStep3LockedHint: "Choisissez la copie et la destination",
    acnhStartBuildBtn: "Compiler",
    acnhStartBuildUnpackedBtn: "Compiler le paquet décompressé",
    acnhCancelBuildBtn: "Annuler",
    acnhCancellingBtn: "Annulation…",
    acnhBuildRunningNote: "La première compilation prend ~10–20 min.",
    acnhFastRunningNote: "La mise à jour depuis le cache prend ~10 s.",
    acnhElapsedLabel: "Écoulé",
    acnhStageCounter: (cur, total) => `Étape ${cur} sur ${total}`,
    acnhStageInspecting: "Vérification des fichiers",
    acnhStageDownloadingKit: "Téléchargement des outils",
    acnhStageExtractingSwitch: "Extraction de la copie",
    acnhStageLiftingCode: "Préparation du code",
    acnhStageCompilingRpls: "Compilation du code",
    acnhStageCompilingShaders: "Compilation des shaders",
    acnhStageConvertingRomfs: "Conversion des ressources",
    acnhStageStagingTitle: "Assemblage des fichiers",
    acnhStagePackingWup: "Empaquetage",
    acnhStageVerifyingWup: "Vérification de l’intégrité",
    acnhStageCopyingSd: "Copie sur la carte SD",
    acnhStageCopyingFiles: "Copie des fichiers",
    acnhCopyPassWritingSd: "Écriture sur SD",
    acnhCopyPassWritingFiles: "Écriture des fichiers",
    acnhCopyPassVerifyingSd: "Vérification sur SD",
    acnhCopyPassVerifyingFiles: "Vérification des fichiers",
    acnhStageDescPackingWup:
      "Chiffrement et empaquetage des fichiers du jeu dans un paquet WUP installable.",
    acnhStageDescVerifyingWup:
      "Vérification de l’intégrité et des sommes de contrôle de tous les fichiers WUP.",
    acnhStageDescCopyingSd:
      "Copie du paquet assemblé sur votre carte SD et vérification de chaque fichier — ne retirez pas la carte SD.",
    acnhStageDescCopyingFiles:
      "Copie des fichiers du jeu assemblés dans le dossier choisi et vérification de leur intégrité.",
    acnhStageDone: "Compilation terminée",
    acnhStageCancelled: "Compilation annulée",
    acnhStageError: "Échec de la compilation",
    acnhStageUnknown: "Compilation…",

    acnhBuildDoneTitle: "Compilation terminée",
    acnhBuildDoneRuntimeUpdate: "Compilation mise à jour",
    acnhBuildDoneMeta: (files, size, elapsed) =>
      `${files} ${files === 1 ? "fichier" : "fichiers"} · ${size} · ${elapsed}`,
    acnhBuildErrorTitle: "Échec de la compilation",
    acnhErrorStageLabel: (stage) => `Étape : ${stage}`,
    acnhErrorExplainPythonKit:
      "Les composants de compilation sont obsolètes ou incomplets (module Python manquant). Cliquez sur « Vider le cache et réessayer » pour re-télécharger le kit.",
    acnhErrorExplainDiskSpace:
      "Espace disque insuffisant sur votre disque ou carte SD. Libérez au moins 16 Go sur le disque système (et la destination) puis réessayez.",
    acnhErrorExplainNetwork:
      "Impossible de télécharger le manifeste ou les outils de compilation. Vérifiez votre connexion Internet, VPN ou pare-feu puis cliquez sur Réessayer.",
    acnhErrorExplainOtpKey:
      "Le fichier otp.bin ou la clé Wii U de 32 caractères est manquant ou invalide. Vérifiez la clé à l’étape 2 ou choisissez « Paquet décompressé ».",
    acnhErrorExplainProdKeys:
      "Impossible de déchiffrer la copie Switch : prod.keys est manquant, obsolète ou invalide. Sélectionnez un fichier prod.keys valide de votre console et réessayez.",
    acnhErrorExplainVersion:
      "La copie sélectionnée ne correspond pas à la version de base Nintendo Switch v1.0.0. Utilisez un dump v1.0.0 d’origine sans mises à jour intégrées.",
    acnhErrorExplainPermission:
      "L’accès à un fichier ou dossier a été refusé ou bloqué par l’antivirus ou la protection en écriture. Vérifiez le verrou de la carte SD, les droits ou votre antivirus.",
    acnhErrorExplainGeneric:
      "Une erreur inattendue est survenue pendant la compilation. Essayez de réessayer ou de vider le cache — les détails complets figurent ci-dessous.",
    acnhErrorTechnicalDetails: "Détails techniques",
    acnhErrorCopyLogBtn: "Copier le journal",
    acnhErrorLogCopied: "Journal copié",
    acnhErrorOpenLogsBtn: "Ouvrir le dossier des journaux",
    acnhErrorRetryBtn: "Réessayer",
    acnhErrorClearAndRetryBtn: "Vider le cache et réessayer",
    acnhBuildCancelledTitle: "Compilation annulée",
    acnhBuildAgainBtn: "Recompiler",
    acnhToastBuildCancelled: "Compilation annulée",
    acnhToastBuildDone: "Compilation terminée",
    acnhToastBuildFailed: "Échec de la compilation",
    acnhToastKeysLoaded: (files) => `Fichier de clés chargé : ${files}`,
    acnhToastPickFailed: (err) => `Erreur de sélection : ${err}`,
  },

  es: {
    browserPreview: "Vista web",
    switchToDark: "Cambiar a tema oscuro",
    switchToLight: "Cambiar a tema claro",
    toggleThemeAria: "Cambiar tema",
    languageAria: "Idioma de la interfaz",

    libraryHeading: "Biblioteca de ports",
    filterAria: "Filtro del catálogo",
    filterAll: "Todos",
    filterReady: "Listos",
    filterWip: "En desarrollo",
    searchPlaceholder: "Buscar…",
    searchAria: "Buscar",
    clearSearchAria: "Limpiar búsqueda",
    refreshCatalog: "Actualizar catálogo",
    catalogRefreshFailed: "No se pudo actualizar el catálogo. Se muestra la versión guardada.",
    noSearchResults: (q) => `Sin resultados para «${q}»`,

    targetPanelTitle: "Guardar en",
    refreshDrives: "Actualizar",
    refreshDrivesHint: "Actualizar tarjetas SD conectadas",
    tabSdAuto: "Tarjeta SD",
    tabFolder: "Elegir ruta",
    folderTitle: "Elige la carpeta de destino",
    emptyDrivesSubTauri: "Inserta una tarjeta SD de Wii U (FAT32) o elige una ruta.",
    emptyDrivesTitleTauri: "No se detectó ninguna tarjeta SD",
    emptyDrivesTitleBrowser: "Escribir en SD requiere la app de escritorio",
    emptyDrivesSubBrowser:
      "En la vista web puedes explorar los ports e inspeccionar opciones.",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `${free} libres`,
    ofTotalLabel: (total) => `de ${total}`,
    openSd: "Abrir SD",
    ejectSd: "Expulsar SD",
    ejectSdHint: "Desmontar y expulsar la tarjeta SD con seguridad",
    ejectNotRemovableHint: "Este volumen no es una unidad extraíble",
    changeFolder: "Cambiar carpeta…",
    chooseFolder: "Elegir carpeta…",
    openInFileManager: "Abrir en el gestor de archivos",
    folderNotSelected: "Aún no se eligió carpeta",

    phaseDone: "Listo",
    phaseCancelled: "Cancelado",
    phaseError: "Error de compilación",
    phaseProcessing: "Procesando…",
    openFolder: "Abrir carpeta",
    safeEjectSd: "Expulsar SD con seguridad",

    backToLauncherPage: "Volver a la página del launcher",
    supportLabel: "Apoyar el proyecto",

    toastDrivesFailed: "No se pudo obtener la lista de unidades",
    toastOpenFolderDesktopOnly: (path) =>
      `Abrir «${path}» está disponible en la aplicación de escritorio`,
    toastOpenFolderFailed: (err) => `No se pudo abrir la carpeta: ${err}`,
    toastFolderPickerDesktopOnly:
      "El selector de carpetas está disponible en la aplicación de escritorio",
    toastFolderPickerFailed: (err) => `Error al elegir carpeta: ${err}`,
    toastEjectDesktopOnly:
      "La expulsión segura está disponible en la app de escritorio",
    toastFinishBeforeEject: "Termina o cancela primero la compilación",
    toastFinishBeforeClose:
      "Termina o cancela primero la compilación en curso",
    toastEjected: (name) => `Unidad «${name}» expulsada con seguridad`,
    toastEjectFailed: (err) => `No se pudo expulsar la SD: ${err}`,
    toastSelectTargetFirst:
      "Selecciona primero una tarjeta SD o carpeta de destino",
    toastInsufficientSpace: "No hay suficiente espacio libre en la tarjeta SD",
    toastExternalLinkFailed: "No se pudo abrir el enlace en el navegador",
    closeNotificationAria: "Cerrar notificación",

    modalSupportText:
      "Proyecto desarrollado de forma independiente. Apoyar café y servidores:",
    modalClose: "Cerrar",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "h",
    minShort: "m",

    byoaDropTitle: "Arrastra aquí el archivo o carpeta del juego",
    byoaMinecraftDropTitle: "Selecciona una carpeta con Game + Update o un archivo .wua",
    byoaDropSub: "Carpetas, .zip, .7z, .wua, WUP, .pck, .exe, .app, .wuhb",
    byoaPickFile: "Elegir archivo…",
    byoaPickFolder: "Elegir carpeta…",
    byoaClearInput: "Limpiar",
    byoaInspecting: "Verificando archivos…",
    byoaStatusReady: "Listo",
    byoaStatusNeedsExtra: "Falta archivo adicional",
    byoaStatusNeedsKey: "Se requiere Wii U Common Key",
    byoaStatusVersionMismatch: "Versión incompatible",
    byoaStatusIncomplete: "Archivos incompletos",
    byoaStatusBlocked: "Restricción de SDK",
    byoaStatusUnsupported: "Formato no reconocido",
    byoaOutputFormat: "Formato",
    byoaFormatWuhb: ".wuhb (Aroma)",
    byoaFormatWup: "Paquete de instalación (WUP)",
    byoaFormatDecrypted: "Paquete descomprimido",
    byoaAdvancedToggle: "Archivos adicionales",
    byoaSecondaryLabel: "Fuente adicional (Game o Update v688)",
    byoaAddSecondaryFile: "Añadir archivo…",
    byoaAddSecondaryFolder: "Añadir carpeta…",
    byoaPatchPackLabel: "Archivo .ppack personalizado (opcional)",
    byoaPickPatchPack: "Elegir .ppack…",
    byoaCommonKeyLabel: "Clave de Wii U (otp.bin / keys.txt o 32 hex)",
    byoaCommonKeyShort: "Clave Wii U",
    byoaCommonKeyPlaceholder: "32 caracteres hex",
    byoaPickKeysFile: "Elegir keys.txt / otp.bin",
    byoaChangeKey: "Cambiar",
    gameSummaries: {
      "minecraft-wiiu":
        "Dos pantallas independientes (TV 1080p + GamePad 480p), controles táctiles escalados y audio separado para cooperativo local.",
      "buckshot-roulette":
        "Port completo para Wii U en 1080p con modo 1v1 local, vibración en mandos y sonido por el altavoz del Wii Remote.",
      "slime-rancher":
        "Port de Slime Rancher para Wii U en HD con mapa interactivo en vivo en la pantalla del GamePad.",
      "animal-crossing-nh":
        "Compila localmente en tu PC un paquete Wii U instalable o descomprimido a partir de tu copia de Nintendo Switch v1.0.0.",
    },
    byoaReinspect: "Volver a verificar",
    byoaBuildToSd: "Guardar en SD",
    byoaBuildToFolder: "Guardar en carpeta",
    byoaCancelBuild: "Cancelar",
    byoaDesktopOnly: "Requiere la aplicación de escritorio.",
    byoaBlockersHeading: "Motivos de la restricción:",
    byoaPhaseInspecting: "Verificando archivos…",
    byoaPhaseDownloadingPatch: "Descargando parche…",
    byoaPhaseExtracting: "Leyendo archivos fuente…",
    byoaPhaseConverting: "Convirtiendo recursos…",
    byoaPhasePatching: "Aplicando parches…",
    byoaPhasePackingWuhb: "Empaquetando .wuhb…",
    byoaPhasePackingWuhbSd: "Empaquetando y escribiendo .wuhb en la tarjeta SD…",
    byoaPhasePackingWup: "Empaquetando WUP…",
    byoaPhasePackingWupSd: "Empaquetando y escribiendo WUP en la tarjeta SD…",
    byoaPhaseCopying: "Escribiendo salida…",
    byoaPhaseCopyingSd: "Copiando a la tarjeta SD…",
    byoaPhaseVerifying: "Verificando archivos…",
    byoaPhaseVerifyingSd: "Verificando y finalizando escritura en la tarjeta SD…",
    byoaPhaseDescInspecting:
      "Comprobando la estructura, versión y sumas de verificación de tu copia del juego.",
    byoaPhaseDescDownloadingPatch:
      "Descargando los datos del parche y comprobando su integridad.",
    byoaPhaseDescExtracting:
      "Leyendo y extrayendo los archivos fuente de tu copia del juego.",
    byoaPhaseDescConverting:
      "Convirtiendo texturas, audio y recursos al formato de Wii U.",
    byoaPhaseDescPatching:
      "Aplicando parches de compatibilidad y rendimiento para Wii U.",
    byoaPhaseDescPackingWuhb:
      "Empaquetando los archivos del juego en un único archivo .wuhb para Aroma.",
    byoaPhaseDescPackingWuhbSd:
      "Empaquetando y escribiendo el archivo .wuhb directamente en tu tarjeta SD. No extraigas la tarjeta SD.",
    byoaPhaseDescPackingWup:
      "Cifrando y empaquetando los archivos del juego en un paquete instalable WUP.",
    byoaPhaseDescPackingWupSd:
      "Creando y escribiendo los archivos instalables WUP en tu tarjeta SD. No extraigas la tarjeta SD.",
    byoaPhaseDescCopying:
      "Copiando los archivos del juego compilados en la carpeta seleccionada.",
    byoaPhaseDescCopyingSd:
      "Copiando los archivos del juego a tu tarjeta SD. No la extraigas hasta que termine.",
    byoaPhaseDescVerifying:
      "Verificando la integridad y las sumas de verificación de los archivos escritos.",
    byoaPhaseDescVerifyingSd:
      "Vaciando la caché de escritura y verificando la integridad de los datos en tu tarjeta SD. No la extraigas.",
    byoaBuildSuccessToast: "¡Listo!",
    byoaBuildCancelledToast: "Cancelado",
    byoaBuildErrorToast: "Error de compilación",
    byoaEstimatedSize: "Tamaño",
    byoaStandaloneIntros: {
      "minecraft-wiiu":
        "Compila localmente tu copia de Minecraft: Wii U Edition (Game + Update) en un paquete para Wii U.",
      "buckshot-roulette":
        "Compila localmente cualquier copia original de PC de Buckshot Roulette (Steam / itch.io, SP o MP) en WUP, .wuhb o paquete descomprimido — sin necesidad de Wii U Common Key.",
      "slime-rancher":
        "Compila localmente tu copia de PC de Slime Rancher en un paquete para Wii U.",
    },
    byoaAcceptedFormatsShort: {
      "minecraft-wiiu": "Game + Update · Carpeta · .wua · .zip · WUP",
      "buckshot-roulette": "Carpeta · .pck · .exe · .app · .zip · .7z",
      "slime-rancher": "Carpeta · .zip · .7z · .app · .exe",
    },
    byoaTargetSdWuhbHint: (filename) => `Guarda en sd:/wiiu/apps/${filename}`,
    byoaTargetFolderFileHint: (filename) => `Guarda ${filename} en la carpeta`,
    byoaUnpackedFolderHint:
      "Guarda las carpetas descomprimidas code/, content/, meta/ en la carpeta elegida.",
    byoaWiiuKeyHint:
      "Elige otp.bin / keys.txt o introduce tu clave Wii U de 32 caracteres hex (solo local).",
    byoaWiiuKeyModeFile: "otp.bin / keys.txt",
    byoaWrongGameMismatch: (expected, detected) =>
      `Estos archivos pertenecen a otro juego («${detected}»). Este compilador requiere una copia de «${expected}».`,
    byoaMinecraftNeedsUpdateHint:
      "Juego base (Game) detectado. Añade la actualización (Update v688) para completar la verificación.",
    byoaMinecraftNeedsBaseHint:
      "Actualización v688 detectada. Añade el juego base (Game) para completar la verificación.",
    byoaNeedsExtraHint:
      "Añade los archivos de actualización necesarios para continuar.",
    byoaNeedsCommonKeyHint:
      "Esta copia está cifrada. Proporciona otp.bin / keys.txt o tu clave Wii U (32 hex) para leerla localmente.",
    byoaMinecraftVersionHint:
      "Se requiere Minecraft: Wii U Edition Update v688 (EUR, USA o JPN).",
    byoaVersionMismatchHint:
      "La versión detectada no es compatible con este compilador.",
    byoaIncompleteHint:
      "Faltan algunos archivos obligatorios del juego. Comprueba que tu copia esté completa.",
    byoaBlockedHint:
      "La compilación automática no está disponible para esta configuración.",
    byoaUnsupportedMinecraft:
      "No se reconoció una copia de Minecraft: Wii U Edition. Selecciona una carpeta con Game + Update, .wua, .zip o WUP.",
    byoaUnsupportedBuckshot:
      "No se reconoció una copia de PC de Buckshot Roulette. Selecciona una carpeta del juego, .pck, .exe, .app, .zip o .7z.",
    byoaUnsupportedSlime:
      "No se reconoció una copia de PC de Slime Rancher 1 (Slime Rancher 2 no es compatible). Selecciona una carpeta del juego, .zip, .7z, .app o .exe.",
    byoaUnsupportedGeneric:
      "Formato de archivo o carpeta no reconocido. Selecciona una copia del juego correspondiente.",
    byoaBuildRunningNote: "La compilación se ejecuta localmente en tu ordenador.",
    byoaErrorExplainDiskSpace:
      "No hay suficiente espacio libre en el disco o la tarjeta SD. Libera espacio y vuelve a intentarlo.",
    byoaErrorExplainWiiuKey:
      "La clave de Wii U (otp.bin / keys.txt o 32 hex) falta o no es válida. Comprueba tu clave o elige .wuhb / «Paquete descomprimido».",
    byoaErrorExplainWiiuKeyNoWuhb:
      "La clave de Wii U (otp.bin / keys.txt o 32 hex) falta o no es válida. Comprueba tu clave o elige «Paquete descomprimido».",
    byoaErrorExplainWrongCopy:
      "La copia seleccionada no es compatible, está incompleta o falta la actualización requerida. Comprueba tus archivos y reintenta.",
    byoaErrorExplainNetwork:
      "No se pudieron descargar los datos necesarios. Comprueba tu conexión a Internet, VPN o cortafuegos y pulsa Reintentar.",
    byoaErrorExplainGeneric:
      "Ocurrió un error inesperado durante la compilación. Vuelve a intentarlo — los detalles técnicos están abajo.",
    byoaExtraAttachedLabel: (count) => `+${count} extra`,

    cardBuildFromCopy: "Compilar",
    cardInspectCopy: "Detalles",
    cardComingSoon: "Pronto",
    cardBuildingBtn: () => "Abrir",
    activityPanelTitle: "Actividad",
    activityOpenProgress: "Abrir",
    activityCancel: "Cancelar",
    activityClearHistory: "Vaciar",
    activityOtherBuildBusy:
      "Ya hay otro proceso en curso. Espera a que termine o cancélalo primero.",
    modalMinimizeToBg: "Minimizar",
    modalCloseKeepRunningHint: "Cerrar ventana (continúa en segundo plano)",
    modalDestinationLabel: "Destino",
    modalTargetQuickPick: "Elegir carpeta…",
    modalLegalRequirementLabel: "Copia requerida",
    modalVersionsLabel: "Versiones",
    modalFormatsLabel: "Formatos",
    modalComingSoonTitle: "Próximamente",
    modalBuildAgain: "Repetir",
    modalElapsedSec: (sec) => `Listo en ${sec} s`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Copia original de Wii U de Minecraft: Wii U Edition (Game + Update v688)",
        versions: "Game + Update (v688) · EUR, USA, JPN",
        formats: "Carpeta con Game + Update, .wua, .zip o WUP",
        notes:
          "Los recursos se toman de tu copia; el parche DualScreen se descarga automáticamente.",
      },
      "buckshot-roulette": {
        requiredCopy:
          "Cualquier copia original de PC de Buckshot Roulette (Steam o itch.io, SP o MP)",
        versions:
          "Cualquier versión de PC (Steam / itch.io, SP o MP · Windows, macOS o Linux)",
        formats: "Carpeta del juego, .pck, .exe, .app, .zip o .7z",
        notes:
          "Se admite cualquier copia original de PC (SP o MP); no se requiere Wii U Common Key para WUP, .wuhb ni paquete descomprimido.",
      },
      "slime-rancher": {
        requiredCopy: "Copia de PC de Slime Rancher (Steam, GOG o Epic)",
        versions: "Cualquier versión de PC",
        formats: "Carpeta del juego, .zip, .7z, .app o .exe",
        notes:
          "Se acepta cualquier copia de PC auténtica; el paquete se genera automáticamente.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Copia de Nintendo Switch de Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z o carpeta",
        notes:
          "Compila desde tu copia de Nintendo Switch v1.0.0 en un paquete instalable o descomprimido para Wii U.",
      },
    },

    acnhBuilderPill: "Compilar desde v1.0.0",
    acnhAcceptedFormatsHint: "XCI · NSP · NSZ · XCZ · NCA · ZIP · 7Z · Carpeta",
    acnhOpenBuilderBtn: "Compilar",
    acnhStandaloneTitle: "ACNH Wii U Builder",
    acnhStandaloneSub: "Wii U Builder",
    acnhStandaloneIntro:
      "Compila localmente tu copia de Switch v1.0.0 en un paquete para Wii U.",
    acnhModalTitle: "Animal Crossing: New Horizons",
    acnhModalSubtitle: "Compilación local desde tu copia de Switch v1.0.0",
    acnhCloseBuilderAria: "Cerrar",
    acnhCloseWarningActive:
      "Hay una compilación en curso. Cancélala o espera a que termine.",

    acnhFastCardTitle: "Actualización rápida (~10 s)",
    acnhFastCardSub:
      "Los archivos del juego ya están en caché — actualiza sin volver a elegir tu copia.",
    acnhFastUseCacheBtn: "Usar caché",
    acnhFastUsingCacheBadge: "Desde caché",
    acnhFastSwitchToCopyBtn: "Elegir copia",
    acnhFastUpdateBtn: "Actualización rápida",
    acnhCacheStatusMeta: (size) => `Caché: ${size}`,
    acnhClearCacheBtn: "Limpiar caché",
    acnhClearCacheDone: "Caché limpiada",
    acnhClearCacheFailed: (err) => `No se pudo limpiar la caché: ${err}`,

    acnhStep1Title: "Copia del juego",
    acnhDropTitle: "Arrastra tu archivo o carpeta aquí",
    acnhDropTitleActive: "Suelta para verificar",
    acnhDropFormats: ".xci · .nsp · .nsz · .xcz · .nca · .zip · .7z",
    acnhPickFileBtn: "Elegir archivo",
    acnhPickFolderBtn: "Elegir carpeta",
    acnhPickFileDialogTitle: "Elige el archivo Switch v1.0.0",
    acnhPickFolderDialogTitle: "Elige la carpeta Switch v1.0.0",
    acnhChangeSourceBtn: "Cambiar",
    acnhInspectingSource: "Comprobando archivos…",
    acnhSourceValidBadge: "v1.0.0 verificada",
    acnhSourceInvalidBadge: "Versión no compatible",
    acnhSourceNeedsKeysBadge: "Requiere prod.keys",
    acnhEstimatedSizeLabel: (size) => `~${size}`,
    acnhFormatLabel: (fmt) => fmt,
    acnhInspectError: (err) => `Error al verificar: ${err}`,
    acnhDesktopOnlyNotice:
      "La compilación local y lectura de archivos requieren la app de escritorio.",

    acnhProdKeysTitle: "Claves Switch (prod.keys)",
    acnhProdKeysAutoDetected: "Detectado automáticamente",
    acnhProdKeysMissingHint:
      "Selecciona tu archivo prod.keys para leer esta copia localmente.",
    acnhProdKeysBrowseBtn: "Elegir prod.keys…",
    acnhProdKeysDialogTitle: "Seleccionar prod.keys",
    acnhProdKeysPlaceholder: "Ningún prod.keys seleccionado",

    acnhStep2Title: "Destino",
    acnhStep2LockedBtn: "Elegir destino",
    acnhStep2LockedHint: "Elige primero la copia del juego",
    acnhTargetTabSd: "Tarjeta SD",
    acnhTargetTabFolder: "Carpeta",
    acnhUnpackedOption: "Paquete descomprimido",
    acnhTargetSdHint: (folder) => `Guarda en sd:/install/${folder}/`,
    acnhTargetFolderHint: (folder) =>
      `Guarda el paquete de instalación en ${folder}/`,
    acnhTargetUnpackedHint:
      "Guarda code/, content/, meta/ — no necesita clave de Wii U.",
    acnhPackageWupLabel: "Paquete de instalación",
    acnhPackageUnpackedLabel: "Paquete descomprimido",
    acnhOtpTitle: "Clave de Wii U",
    acnhOtpHint:
      "Elige otp.bin o introduce la clave de 32 hex (solo local).",
    acnhOtpAutoFound: "otp.bin detectados:",
    acnhOtpBrowseBtn: "Elegir otp.bin…",
    acnhOtpDialogTitle: "Seleccionar otp.bin",
    acnhOtpModeFile: "Archivo otp.bin",
    acnhOtpModeHex: "Clave (32 hex)",
    acnhOtpFilePlaceholder: "Ningún otp.bin seleccionado",
    acnhOtpHexPlaceholder: "32 caracteres hex",
    acnhOtpShowKeyAria: "Mostrar clave",
    acnhOtpHideKeyAria: "Ocultar clave",
    acnhOtpInvalidHex: "Introduce exactamente 32 caracteres hex (0–9, A–F)",
    acnhOtpReady: "Clave configurada",
    acnhOtpEditBtn: "Cambiar",
    acnhInsufficientSdSpace: (need, free) =>
      `Espacio insuficiente en la SD: requiere ~${need}, libres ${free}.`,

    acnhStep3Title: "Compilar",
    acnhStep3LockedHint: "Elige copia y destino primero",
    acnhStartBuildBtn: "Compilar",
    acnhStartBuildUnpackedBtn: "Compilar paquete descomprimido",
    acnhCancelBuildBtn: "Cancelar",
    acnhCancellingBtn: "Cancelando…",
    acnhBuildRunningNote: "La primera compilación tarda ~10–20 min.",
    acnhFastRunningNote: "La actualización desde caché tarda ~10 s.",
    acnhElapsedLabel: "Tiempo",
    acnhStageCounter: (cur, total) => `Paso ${cur} de ${total}`,
    acnhStageInspecting: "Comprobando archivos",
    acnhStageDownloadingKit: "Descargando herramientas",
    acnhStageExtractingSwitch: "Extrayendo copia del juego",
    acnhStageLiftingCode: "Preparando código",
    acnhStageCompilingRpls: "Compilando código",
    acnhStageCompilingShaders: "Compilando shaders",
    acnhStageConvertingRomfs: "Convirtiendo recursos",
    acnhStageStagingTitle: "Ensamblando archivos",
    acnhStagePackingWup: "Empaquetando",
    acnhStageVerifyingWup: "Verificando integridad",
    acnhStageCopyingSd: "Copiando a la tarjeta SD",
    acnhStageCopyingFiles: "Copiando archivos",
    acnhCopyPassWritingSd: "Escribiendo en SD",
    acnhCopyPassWritingFiles: "Escribiendo archivos",
    acnhCopyPassVerifyingSd: "Verificando en SD",
    acnhCopyPassVerifyingFiles: "Verificando archivos",
    acnhStageDescPackingWup:
      "Cifrando y empaquetando los archivos del juego en un paquete instalable WUP.",
    acnhStageDescVerifyingWup:
      "Verificando la integridad y sumas de verificación de todos los archivos del paquete WUP.",
    acnhStageDescCopyingSd:
      "Copiando el paquete compilado a tu tarjeta SD y verificando cada archivo — no extraigas la tarjeta SD.",
    acnhStageDescCopyingFiles:
      "Copiando los archivos del juego compilados a la carpeta seleccionada y verificando su integridad.",
    acnhStageDone: "Compilación completada",
    acnhStageCancelled: "Compilación cancelada",
    acnhStageError: "Error de compilación",
    acnhStageUnknown: "Compilando…",

    acnhBuildDoneTitle: "Compilación completada",
    acnhBuildDoneRuntimeUpdate: "Compilación actualizada",
    acnhBuildDoneMeta: (files, size, elapsed) =>
      `${files} ${files === 1 ? "archivo" : "archivos"} · ${size} · ${elapsed}`,
    acnhBuildErrorTitle: "Error de compilación",
    acnhErrorStageLabel: (stage) => `Paso: ${stage}`,
    acnhErrorExplainPythonKit:
      "Los componentes de compilación están desactualizados o incompletos (falta un módulo de Python). Haz clic en «Limpiar caché y reintentar» para descargar el kit de nuevo.",
    acnhErrorExplainDiskSpace:
      "No hay suficiente espacio libre en el disco o la tarjeta SD. Libera al menos 16 GB en el disco del sistema (y el destino) y vuelve a intentarlo.",
    acnhErrorExplainNetwork:
      "No se pudieron descargar los componentes o el manifiesto desde la red. Comprueba tu conexión a Internet, VPN o cortafuegos y pulsa Reintentar.",
    acnhErrorExplainOtpKey:
      "El archivo otp.bin o la clave Wii U de 32 caracteres falta o no es válida. Comprueba la clave en el paso 2 o elige «Paquete descomprimido».",
    acnhErrorExplainProdKeys:
      "No se pudo descifrar la copia de Switch: falta prod.keys o no es válido. Selecciona un archivo prod.keys válido de tu consola y vuelve a intentarlo.",
    acnhErrorExplainVersion:
      "La copia seleccionada no corresponde a la versión base Nintendo Switch v1.0.0. Usa una copia original v1.0.0 sin actualizaciones integradas.",
    acnhErrorExplainPermission:
      "Se denegó el acceso a un archivo o carpeta, o está bloqueado por el antivirus o la protección contra escritura. Comprueba el seguro de la SD, los permisos o el antivirus.",
    acnhErrorExplainGeneric:
      "Ocurrió un error inesperado durante la compilación. Intenta reintentar o limpiar la caché — los detalles completos están en la sección técnica de abajo.",
    acnhErrorTechnicalDetails: "Detalles técnicos",
    acnhErrorCopyLogBtn: "Copiar registro",
    acnhErrorLogCopied: "Registro copiado",
    acnhErrorOpenLogsBtn: "Abrir carpeta de registros",
    acnhErrorRetryBtn: "Reintentar",
    acnhErrorClearAndRetryBtn: "Limpiar caché y reintentar",
    acnhBuildCancelledTitle: "Compilación cancelada",
    acnhBuildAgainBtn: "Compilar de nuevo",
    acnhToastBuildCancelled: "Compilación cancelada",
    acnhToastBuildDone: "Compilación completada",
    acnhToastBuildFailed: "Error al compilar",
    acnhToastKeysLoaded: (files) => `Archivo de claves cargado: ${files}`,
    acnhToastPickFailed: (err) => `Error al abrir selector: ${err}`,
  },

  ja: {
    browserPreview: "Webプレビュー",
    switchToDark: "ダークテーマに切替",
    switchToLight: "ライトテーマに切替",
    toggleThemeAria: "テーマ切替",
    languageAria: "表示言語",

    libraryHeading: "ポートライブラリ",
    filterAria: "カタログフィルター",
    filterAll: "すべて",
    filterReady: "利用可能",
    filterWip: "開発中",
    searchPlaceholder: "検索…",
    searchAria: "検索",
    clearSearchAria: "検索をクリア",
    refreshCatalog: "カタログを更新",
    catalogRefreshFailed: "カタログを更新できませんでした。保存済みのバージョンを表示しています。",
    noSearchResults: (q) => `「${q}」に一致する項目はありません`,

    targetPanelTitle: "保存先",
    refreshDrives: "更新",
    refreshDrivesHint: "接続中のSDカード一覧を更新",
    tabSdAuto: "SDカード",
    tabFolder: "保存先を指定",
    folderTitle: "保存先フォルダーを選択",
    emptyDrivesSubTauri: "Wii U の SD カード（FAT32）を挿入するか、保存先を指定してください。",
    emptyDrivesTitleTauri: "SDカードが見つかりません",
    emptyDrivesTitleBrowser: "SD書き込みはデスクトップ版で利用可能",
    emptyDrivesSubBrowser:
      "ブラウザ版ではポート一覧と対応状況を確認できます。",
    wiiuSdBadge: "Wii U SD",
    freeLabel: (free) => `空き ${free}`,
    ofTotalLabel: (total) => `/ ${total}`,
    openSd: "SDを開く",
    ejectSd: "SDを取り出す",
    ejectSdHint: "SDカードを安全に取り外す",
    ejectNotRemovableHint: "このボリュームはリムーバブルメディアではありません",
    changeFolder: "フォルダを変更…",
    chooseFolder: "フォルダを選択…",
    openInFileManager: "ファイルマネージャーで開く",
    folderNotSelected: "フォルダが未選択です",

    phaseDone: "完了",
    phaseCancelled: "キャンセル",
    phaseError: "ビルド失敗",
    phaseProcessing: "処理中…",
    openFolder: "フォルダを開く",
    safeEjectSd: "SDを安全に取り出す",

    backToLauncherPage: "ランチャーページへ戻る",
    supportLabel: "プロジェクトを支援",

    toastDrivesFailed: "ドライブ一覧の取得に失敗しました",
    toastOpenFolderDesktopOnly: (path) =>
      `「${path}」を開く機能はデスクトップ版で利用できます`,
    toastOpenFolderFailed: (err) => `フォルダを開けませんでした: ${err}`,
    toastFolderPickerDesktopOnly:
      "フォルダ選択はデスクトップ版で利用できます",
    toastFolderPickerFailed: (err) => `フォルダ選択エラー: ${err}`,
    toastEjectDesktopOnly: "安全な取り外しはデスクトップ版で利用できます",
    toastFinishBeforeEject: "先にビルドを完了または中止してください",
    toastFinishBeforeClose: "先に実行中のビルドを完了または中止してください",
    toastEjected: (name) => `「${name}」を安全に取り外しました`,
    toastEjectFailed: (err) => `SDの取り外しに失敗しました: ${err}`,
    toastSelectTargetFirst: "先にSDカードまたは保存先フォルダを選択してください",
    toastInsufficientSpace: "選択したSDカードの空き容量が不足しています",
    toastExternalLinkFailed: "ブラウザでリンクを開けませんでした",
    closeNotificationAria: "通知を閉じる",

    modalSupportText:
      "本プロジェクトは個人で開発・運営しています。コーヒー代・サーバー代の支援:",
    modalClose: "閉じる",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "時間",
    minShort: "分",

    byoaDropTitle: "ゲームのファイルまたはフォルダをここにドロップ",
    byoaMinecraftDropTitle: "Game + Update のフォルダまたは .wua アーカイブを選択",
    byoaDropSub: "フォルダ、.zip、.7z、.wua、WUP、.pck、.exe、.app、.wuhb",
    byoaPickFile: "ファイルを選択…",
    byoaPickFolder: "フォルダを選択…",
    byoaClearInput: "クリア",
    byoaInspecting: "ファイルを確認中…",
    byoaStatusReady: "準備完了",
    byoaStatusNeedsExtra: "追加ファイルが必要",
    byoaStatusNeedsKey: "Wii U Common Key が必要",
    byoaStatusVersionMismatch: "バージョン不一致",
    byoaStatusIncomplete: "ファイルが不足しています",
    byoaStatusBlocked: "SDK の制限",
    byoaStatusUnsupported: "未対応の形式",
    byoaOutputFormat: "形式",
    byoaFormatWuhb: ".wuhb (Aroma)",
    byoaFormatWup: "インストール用パッケージ (WUP)",
    byoaFormatDecrypted: "展開済みパッケージ",
    byoaAdvancedToggle: "追加ファイル",
    byoaSecondaryLabel: "追加ソース（Game または Update v688）",
    byoaAddSecondaryFile: "ファイルを追加…",
    byoaAddSecondaryFolder: "フォルダを追加…",
    byoaPatchPackLabel: "カスタムパッチパック (.ppack・任意)",
    byoaPickPatchPack: ".ppack を選択…",
    byoaCommonKeyLabel: "Wii U キー（otp.bin / keys.txt または 32桁HEX）",
    byoaCommonKeyShort: "Wii U キー",
    byoaCommonKeyPlaceholder: "32文字の hex",
    byoaPickKeysFile: "keys.txt / otp.bin を選択",
    byoaChangeKey: "変更",
    gameSummaries: {
      "minecraft-wiiu":
        "2画面独立表示（TV 1080p + GamePad 480p）、見やすいタッチ操作、ローカル協力プレイ向けの分離オーディオに対応。",
      "buckshot-roulette":
        "1080p 対応の Wii U フル移植。ローカル 1v1 対戦、コントローラー振動、Wii リモコンスピーカーに対応。",
      "slime-rancher":
        "高解像度対応の Wii U 版 Slime Rancher。GamePad 画面のライブマップに対応。",
      "animal-crossing-nh":
        "お持ちの Nintendo Switch v1.0.0 コピーから、Wii U 用のインストール形式または展開済みパッケージを PC 上でローカル生成します。",
    },
    byoaReinspect: "再確認",
    byoaBuildToSd: "SD に保存",
    byoaBuildToFolder: "フォルダに保存",
    byoaCancelBuild: "中止",
    byoaDesktopOnly: "デスクトップ版で利用できます。",
    byoaBlockersHeading: "制限の理由:",
    byoaPhaseInspecting: "ファイルを確認中…",
    byoaPhaseDownloadingPatch: "パッチを取得中…",
    byoaPhaseExtracting: "ソースを読み込み中…",
    byoaPhaseConverting: "アセットを変換中…",
    byoaPhasePatching: "パッチを適用中…",
    byoaPhasePackingWuhb: ".wuhb を作成中…",
    byoaPhasePackingWuhbSd: ".wuhb を作成して SD カードへ書き込み中…",
    byoaPhasePackingWup: "WUP を作成中…",
    byoaPhasePackingWupSd: "WUP を作成して SD カードへ書き込み中…",
    byoaPhaseCopying: "出力先へ書き込み中…",
    byoaPhaseCopyingSd: "SD カードへコピー中…",
    byoaPhaseVerifying: "ファイルを確認中…",
    byoaPhaseVerifyingSd: "SD カードの書き込みを検証・完了中…",
    byoaPhaseDescInspecting:
      "ゲームコピーの構成・バージョン・チェックサムを確認しています。",
    byoaPhaseDescDownloadingPatch:
      "ポート用パッチデータを取得し、整合性を確認しています。",
    byoaPhaseDescExtracting:
      "ゲームコピーからソースファイルを読み込み・展開しています。",
    byoaPhaseDescConverting:
      "テクスチャ・音声・アセットを Wii U 向けに変換しています。",
    byoaPhaseDescPatching:
      "Wii U 向けの互換性・最適化パッチを適用しています。",
    byoaPhaseDescPackingWuhb:
      "ゲームファイルを Aroma 用の単一 .wuhb パッケージにまとめています。",
    byoaPhaseDescPackingWuhbSd:
      "ゲームファイルを .wuhb として SD カードへ直接書き込んでいます。SD カードを抜かないでください。",
    byoaPhaseDescPackingWup:
      "ゲームファイルを暗号化し、インストール用 WUP パッケージにまとめています。",
    byoaPhaseDescPackingWupSd:
      "インストール用 WUP ファイルを作成して SD カードへ書き込んでいます。SD カードを抜かないでください。",
    byoaPhaseDescCopying:
      "ビルド済みのゲームファイルを指定フォルダへコピーしています。",
    byoaPhaseDescCopyingSd:
      "ゲームファイルを SD カードへコピーしています。完了まで SD カードを抜かないでください。",
    byoaPhaseDescVerifying:
      "書き込んだファイルの整合性とチェックサムを確認しています。",
    byoaPhaseDescVerifyingSd:
      "書き込みキャッシュをフラッシュし、SD カード上のデータ整合性を検証しています。SD カードを抜かないでください。",
    byoaBuildSuccessToast: "完了しました！",
    byoaBuildCancelledToast: "中止しました",
    byoaBuildErrorToast: "ビルドに失敗しました",
    byoaEstimatedSize: "サイズ",
    byoaStandaloneIntros: {
      "minecraft-wiiu":
        "お手持ちの Minecraft: Wii U Edition（Game + Update）コピーから Wii U パッケージをローカルでビルドします。",
      "buckshot-roulette":
        "お手持ちの正規 PC 版 Buckshot Roulette（Steam / itch.io・SP / MP）から WUP・.wuhb・展開済みパッケージをローカルでビルドします（Wii U Common Key 不要）。",
      "slime-rancher":
        "お手持ちの PC 版 Slime Rancher コピーから Wii U パッケージをローカルでビルドします。",
    },
    byoaAcceptedFormatsShort: {
      "minecraft-wiiu": "Game + Update · フォルダ · .wua · .zip · WUP",
      "buckshot-roulette": "フォルダ · .pck · .exe · .app · .zip · .7z",
      "slime-rancher": "フォルダ · .zip · .7z · .app · .exe",
    },
    byoaTargetSdWuhbHint: (filename) => `sd:/wiiu/apps/${filename} に保存します`,
    byoaTargetFolderFileHint: (filename) => `${filename} をフォルダに保存します`,
    byoaUnpackedFolderHint:
      "展開済みの code/・content/・meta/ フォルダを指定したフォルダに保存します。",
    byoaWiiuKeyHint:
      "otp.bin / keys.txt を選ぶか 32桁の Wii U キーを入力（ローカルのみ使用）。",
    byoaWiiuKeyModeFile: "otp.bin / keys.txt",
    byoaWrongGameMismatch: (expected, detected) =>
      `別のゲーム（「${detected}」）のファイルが選択されました。このビルダーには「${expected}」のコピーが必要です。`,
    byoaMinecraftNeedsUpdateHint:
      "ベースゲーム（Game）を検出しました。検証を完了するにはアップデート（Update v688）を追加してください。",
    byoaMinecraftNeedsBaseHint:
      "Update v688 を検出しました。検証を完了するにはベースゲーム（Game）を追加してください。",
    byoaNeedsExtraHint:
      "ビルドを続けるには必要なアップデートファイルを追加してください。",
    byoaNeedsCommonKeyHint:
      "このコピーは暗号化されています。ローカルで読み込むため otp.bin / keys.txt または 32桁の Wii U キーを指定してください。",
    byoaMinecraftVersionHint:
      "Minecraft: Wii U Edition の Update v688（EUR / USA / JPN）が必要です。",
    byoaVersionMismatchHint:
      "検出されたバージョンはこのビルダーに対応していません。",
    byoaIncompleteHint:
      "必要なゲームファイルの一部が見つかりません。コピーが完全か確認してください。",
    byoaBlockedHint:
      "このファイル構成では自動ビルドを利用できません。",
    byoaUnsupportedMinecraft:
      "Minecraft: Wii U Edition のコピーを認識できませんでした。Game + Update のフォルダ、.wua、.zip、または WUP を選択してください。",
    byoaUnsupportedBuckshot:
      "PC 版 Buckshot Roulette のコピーを認識できませんでした。ゲームフォルダ・.pck・.exe・.app・.zip・.7z を選択してください。",
    byoaUnsupportedSlime:
      "PC 版 Slime Rancher 1 のコピーを認識できませんでした（Slime Rancher 2 は非対応です）。ゲームフォルダ・.zip・.7z・.app・.exe を選択してください。",
    byoaUnsupportedGeneric:
      "対応していないファイルまたはフォルダ形式です。対象ゲームのコピーを選択してください。",
    byoaBuildRunningNote: "お使いのパソコン上でローカルにビルドしています。",
    byoaErrorExplainDiskSpace:
      "ディスクまたは SD カードの空き容量が不足しています。空き容量を確保してから再試行してください。",
    byoaErrorExplainWiiuKey:
      "Wii U キー（otp.bin / keys.txt または 32桁 hex）が見つからないか無効です。キーを確認するか .wuhb /「展開済みパッケージ」に切り替えてください。",
    byoaErrorExplainWiiuKeyNoWuhb:
      "Wii U キー（otp.bin / keys.txt または 32桁 hex）が見つからないか無効です。キーを確認するか「展開済みパッケージ」に切り替えてください。",
    byoaErrorExplainWrongCopy:
      "選択されたゲームコピーが非対応・不完全、または必要なアップデートが不足しています。ファイルを確認して再試行してください。",
    byoaErrorExplainNetwork:
      "必要なデータの取得に失敗しました。インターネット接続・VPN・ファイアウォールを確認して再試行してください。",
    byoaErrorExplainGeneric:
      "ビルド中に予期しないエラーが発生しました。再試行してください。詳細は下の技術情報で確認できます。",
    byoaExtraAttachedLabel: (count) => `+${count} 追加`,

    cardBuildFromCopy: "ビルド",
    cardInspectCopy: "詳細",
    cardComingSoon: "近日公開",
    cardBuildingBtn: () => "開く",
    activityPanelTitle: "進行状況",
    activityOpenProgress: "開く",
    activityCancel: "中止",
    activityClearHistory: "履歴を消去",
    activityOtherBuildBusy:
      "別の処理が実行中です。完了を待つか中止してから実行してください。",
    modalMinimizeToBg: "バックグラウンドへ",
    modalCloseKeepRunningHint: "ウィンドウを閉じる（バックグラウンドで継続）",
    modalDestinationLabel: "保存先",
    modalTargetQuickPick: "フォルダを選択…",
    modalLegalRequirementLabel: "必要なソフト",
    modalVersionsLabel: "対応バージョン",
    modalFormatsLabel: "対応形式",
    modalComingSoonTitle: "近日公開",
    modalBuildAgain: "もう一度実行",
    modalElapsedSec: (sec) => `${sec} 秒で完了`,
    byoaGameGuides: {
      "minecraft-wiiu": {
        requiredCopy: "Wii U 版 Minecraft: Wii U Edition（Game + Update v688）",
        versions: "Game + Update (v688) · EUR / USA / JPN",
        formats: "Game + Update のフォルダ、.wua、.zip、WUP",
        notes:
          "アセットはお手元のソフトから読み込まれます。DualScreen パッチは自動で取得されます。",
      },
      "buckshot-roulette": {
        requiredCopy:
          "正規の PC 版 Buckshot Roulette（Steam または itch.io、SP / MP 対応）",
        versions:
          "すべての PC 版（Steam / itch.io・SP / MP · Windows / macOS / Linux）",
        formats: "ゲームフォルダ、.pck、.exe、.app、.zip、.7z",
        notes:
          "正規の PC 版コピー（SP / MP 問わず）に対応しています。WUP・.wuhb・展開済みパッケージの作成に Wii U Common Key は不要です。",
      },
      "slime-rancher": {
        requiredCopy: "PC 版 Slime Rancher（Steam / GOG / Epic）",
        versions: "すべての PC 版",
        formats: "ゲームフォルダ、.zip、.7z、.app、.exe",
        notes:
          "どの PC 版コピーでも利用できます。パッケージ作成は自動で行われます。",
      },
      "animal-crossing-nh": {
        requiredCopy: "Nintendo Switch 版 あつまれ どうぶつの森",
        versions: "Switch v1.0.0",
        formats: ".xci、.nsp、.nsz、.xcz、.nca、.zip、.7z、フォルダ",
        notes:
          "Switch v1.0.0 のコピーから Wii U 用のインストール用または展開済みパッケージを作成します。",
      },
    },

    acnhBuilderPill: "v1.0.0 からビルド",
    acnhAcceptedFormatsHint: "XCI · NSP · NSZ · XCZ · NCA · ZIP · 7Z · フォルダ",
    acnhOpenBuilderBtn: "ビルド",
    acnhStandaloneTitle: "ACNH Wii U Builder",
    acnhStandaloneSub: "Wii U ビルダー",
    acnhStandaloneIntro:
      "お手持ちの Switch v1.0.0 コピーから Wii U パッケージをローカルでビルドします。",
    acnhModalTitle: "Animal Crossing: New Horizons",
    acnhModalSubtitle: "Switch v1.0.0 コピーからのローカルビルド",
    acnhCloseBuilderAria: "閉じる",
    acnhCloseWarningActive:
      "ビルドを実行中です。先にキャンセルするか完了をお待ちください。",

    acnhFastCardTitle: "高速アップデート（約10秒）",
    acnhFastCardSub:
      "ゲームファイルはキャッシュ済みです — コピーを再選択せずに更新できます。",
    acnhFastUseCacheBtn: "キャッシュを使う",
    acnhFastUsingCacheBadge: "キャッシュ使用",
    acnhFastSwitchToCopyBtn: "コピーを選ぶ",
    acnhFastUpdateBtn: "高速更新",
    acnhCacheStatusMeta: (size) => `キャッシュ: ${size}`,
    acnhClearCacheBtn: "キャッシュ削除",
    acnhClearCacheDone: "キャッシュを削除しました",
    acnhClearCacheFailed: (err) => `キャッシュ削除に失敗しました: ${err}`,

    acnhStep1Title: "ゲームコピー",
    acnhDropTitle: "ファイルまたはフォルダをここにドロップ",
    acnhDropTitleActive: "ドロップして確認",
    acnhDropFormats: ".xci · .nsp · .nsz · .xcz · .nca · .zip · .7z",
    acnhPickFileBtn: "ファイルを選択",
    acnhPickFolderBtn: "フォルダを選択",
    acnhPickFileDialogTitle: "Switch v1.0.0 ファイルを選択",
    acnhPickFolderDialogTitle: "Switch v1.0.0 フォルダを選択",
    acnhChangeSourceBtn: "変更",
    acnhInspectingSource: "ファイルを確認中…",
    acnhSourceValidBadge: "v1.0.0 確認済み",
    acnhSourceInvalidBadge: "非対応バージョン",
    acnhSourceNeedsKeysBadge: "prod.keys が必要",
    acnhEstimatedSizeLabel: (size) => `約${size}`,
    acnhFormatLabel: (fmt) => fmt,
    acnhInspectError: (err) => `検証エラー: ${err}`,
    acnhDesktopOnlyNotice:
      "ローカルビルドとファイル選択はデスクトップ版で利用できます。",

    acnhProdKeysTitle: "Switch キー (prod.keys)",
    acnhProdKeysAutoDetected: "自動検出",
    acnhProdKeysMissingHint:
      "ローカルでコピーを読み込むため prod.keys を選択してください。",
    acnhProdKeysBrowseBtn: "prod.keys を選択…",
    acnhProdKeysDialogTitle: "prod.keys を選択",
    acnhProdKeysPlaceholder: "prod.keys 未選択",

    acnhStep2Title: "保存先",
    acnhStep2LockedBtn: "保存先を選択",
    acnhStep2LockedHint: "先にゲームコピーを選択してください",
    acnhTargetTabSd: "SDカード",
    acnhTargetTabFolder: "フォルダ",
    acnhUnpackedOption: "展開済みパッケージ",
    acnhTargetSdHint: (folder) => `sd:/install/${folder}/ に保存します`,
    acnhTargetFolderHint: (folder) =>
      `インストール用パッケージを ${folder}/ に保存します`,
    acnhTargetUnpackedHint:
      "code/・content/・meta/ を直接保存 — Wii U キーは不要です。",
    acnhPackageWupLabel: "インストール用パッケージ",
    acnhPackageUnpackedLabel: "展開済みパッケージ",
    acnhOtpTitle: "Wii U キー",
    acnhOtpHint:
      "otp.bin を選ぶか 32桁の hex キーを入力（ローカルのみ使用）。",
    acnhOtpAutoFound: "検出された otp.bin:",
    acnhOtpBrowseBtn: "otp.bin を選択…",
    acnhOtpDialogTitle: "otp.bin を選択",
    acnhOtpModeFile: "otp.bin ファイル",
    acnhOtpModeHex: "キー (32 hex)",
    acnhOtpFilePlaceholder: "otp.bin 未選択",
    acnhOtpHexPlaceholder: "32文字の hex",
    acnhOtpShowKeyAria: "キーを表示",
    acnhOtpHideKeyAria: "キーを隠す",
    acnhOtpInvalidHex: "ちょうど32文字の hex（0–9, A–F）を入力してください",
    acnhOtpReady: "キー設定済み",
    acnhOtpEditBtn: "変更",
    acnhInsufficientSdSpace: (need, free) =>
      `SDの空き容量不足（必要: 約${need} / 空き: ${free}）。`,

    acnhStep3Title: "ビルド",
    acnhStep3LockedHint: "先にコピーと保存先を選択",
    acnhStartBuildBtn: "ビルド",
    acnhStartBuildUnpackedBtn: "展開済みパッケージをビルド",
    acnhCancelBuildBtn: "中止",
    acnhCancellingBtn: "中止中…",
    acnhBuildRunningNote: "初回ビルドは約10〜20分かかります。",
    acnhFastRunningNote: "キャッシュ更新は約10秒です。",
    acnhElapsedLabel: "経過",
    acnhStageCounter: (cur, total) => `ステップ ${cur} / ${total}`,
    acnhStageInspecting: "ファイルを確認中",
    acnhStageDownloadingKit: "ツールを取得中",
    acnhStageExtractingSwitch: "ゲームを展開中",
    acnhStageLiftingCode: "コードを準備中",
    acnhStageCompilingRpls: "コードをコンパイル中",
    acnhStageCompilingShaders: "シェーダーをコンパイル中",
    acnhStageConvertingRomfs: "リソースを変換中",
    acnhStageStagingTitle: "ファイル構成を作成中",
    acnhStagePackingWup: "パッケージを作成中",
    acnhStageVerifyingWup: "整合性を検証中",
    acnhStageCopyingSd: "SDカードへコピー中",
    acnhStageCopyingFiles: "ファイルをコピー中",
    acnhCopyPassWritingSd: "SD へ書き込み",
    acnhCopyPassWritingFiles: "ファイル書き込み",
    acnhCopyPassVerifyingSd: "SD を検証",
    acnhCopyPassVerifyingFiles: "ファイル検証",
    acnhStageDescPackingWup:
      "ゲームファイルを暗号化し、インストール用 WUP パッケージにまとめています。",
    acnhStageDescVerifyingWup:
      "すべての WUP パッケージファイルの整合性とチェックサムを検証しています。",
    acnhStageDescCopyingSd:
      "ビルド済みパッケージを SD カードへコピーし、すべてのファイルの整合性を検証しています — SD カードを抜かないでください。",
    acnhStageDescCopyingFiles:
      "ビルド済みのゲームファイルを指定フォルダへコピーし、整合性を検証しています。",
    acnhStageDone: "ビルド完了",
    acnhStageCancelled: "ビルド中止",
    acnhStageError: "ビルド失敗",
    acnhStageUnknown: "ビルド中…",

    acnhBuildDoneTitle: "ビルド完了",
    acnhBuildDoneRuntimeUpdate: "ビルドを更新しました",
    acnhBuildDoneMeta: (files, size, elapsed) =>
      `${files} ファイル · ${size} · ${elapsed}`,
    acnhBuildErrorTitle: "ビルドに失敗しました",
    acnhErrorStageLabel: (stage) => `工程: ${stage}`,
    acnhErrorExplainPythonKit:
      "ビルド用コンポーネントが古いか不足しています（Python モジュール不足）。「キャッシュ削除して再試行」をクリックして再取得してください。",
    acnhErrorExplainDiskSpace:
      "ディスクまたは SD カードの空き容量が不足しています。システムドライブ（および保存先）に 16 GB 以上の空き容量を確保して再試行してください。",
    acnhErrorExplainNetwork:
      "ネットワーク経由でマニフェストまたはビルド用コンポーネントを取得できませんでした。インターネット接続・VPN・ファイアウォールを確認して再試行してください。",
    acnhErrorExplainOtpKey:
      "Wii U の otp.bin または 32 桁のキーが見つからないか無効です。ステップ 2 でキーを確認するか「展開済みパッケージ」を選択してください。",
    acnhErrorExplainProdKeys:
      "Switch コピーを復号できませんでした。prod.keys が不足しているか無効です。本体からダンプした有効な prod.keys を選択して再試行してください。",
    acnhErrorExplainVersion:
      "選択されたゲームコピーが Nintendo Switch ベース版 v1.0.0 と一致しません。アップデート未統合の v1.0.0 コピーを使用してください。",
    acnhErrorExplainPermission:
      "ファイルまたはフォルダへのアクセスが拒否されたか、ウイルス対策ソフトや書き込み保護でロックされています。SD カードのロックや権限、セキュリティ設定を確認してください。",
    acnhErrorExplainGeneric:
      "ビルド中に予期しないエラーが発生しました。再試行またはキャッシュ削除をお試しください。詳細は下の技術情報で確認できます。",
    acnhErrorTechnicalDetails: "技術的な詳細",
    acnhErrorCopyLogBtn: "ログをコピー",
    acnhErrorLogCopied: "ログをコピーしました",
    acnhErrorOpenLogsBtn: "ログフォルダを開く",
    acnhErrorRetryBtn: "再試行",
    acnhErrorClearAndRetryBtn: "キャッシュ削除して再試行",
    acnhBuildCancelledTitle: "ビルドを中止しました",
    acnhBuildAgainBtn: "もう一度ビルド",
    acnhToastBuildCancelled: "ビルドを中止しました",
    acnhToastBuildDone: "ビルドが完了しました",
    acnhToastBuildFailed: "ビルドに失敗しました",
    acnhToastKeysLoaded: (files) => `キーファイルを読み込みました: ${files}`,
    acnhToastPickFailed: (err) => `選択に失敗しました: ${err}`,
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
