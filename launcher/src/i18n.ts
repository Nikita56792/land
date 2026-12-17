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
  byoaPhasePackingWup: string;
  byoaPhaseCopying: string;
  byoaPhaseVerifying: string;
  byoaBuildSuccessToast: string;
  byoaBuildCancelledToast: string;
  byoaBuildErrorToast: string;
  byoaEstimatedSize: string;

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
    phaseError: "Ошибка загрузки",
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
      "Системный выбор папки доступен в приложении Parhelio Launcher",
    toastFolderPickerFailed: (err) => `Ошибка выбора папки: ${err}`,
    toastEjectDesktopOnly:
      "Безопасное извлечение SD доступно в десктоп-приложении",
    toastFinishBeforeEject: "Сначала завершите или отмените загрузку",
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
    byoaDropSub: "Папки, .zip, .wua, WUP, .pck, .exe, .app, .wuhb",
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
    byoaFormatWup: "WUP Installer",
    byoaFormatDecrypted: "Папка",
    byoaAdvancedToggle: "Дополнительные файлы и ключи",
    byoaSecondaryLabel: "Дополнительный источник (например, Update v688)",
    byoaAddSecondaryFile: "Добавить файл…",
    byoaAddSecondaryFolder: "Добавить папку…",
    byoaPatchPackLabel: "Патч-пак (.ppack, необязательно)",
    byoaPickPatchPack: "Выбрать .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) или keys.txt / otp.bin",
    byoaCommonKeyShort: "Ключ Wii U",
    byoaCommonKeyPlaceholder: "32 hex-символа (необязательно)",
    byoaPickKeysFile: "Выбрать keys.txt / otp.bin",
    byoaChangeKey: "Изменить",
    gameSummaries: {
      "minecraft-wiiu":
        "Два независимых экрана (TV 1080p CAS + GamePad 480p), масштабированный тач-UI и раздельный звук AX на Core 2.",
      "buckshot-roulette":
        "Нативный C++20/WUT рантайм, 28 шейдеров GX2, 720p→1080p AMD CAS, звук AX IMA-ADPCM, локальный 1v1, вибрация VPAD/WPAD и динамик Wii Remote.",
      "slime-rancher":
        "100% Full-AOT (50 736 методов), 4 184 шейдера GX2, WPVS-окклюзия, аппаратный GCADPCM, OnscreenTV-CAS и живая карта 854×480 на GamePad.",
      "animal-crossing-nh":
        "Сборка на вашем ПК из вашей копии Nintendo Switch v1.0.0 в установочный или распакованный пакет для Wii U.",
    },
    byoaReinspect: "Проверить снова",
    byoaBuildToSd: "Записать на SD",
    byoaBuildToFolder: "Сохранить в папку",
    byoaCancelBuild: "Отменить",
    byoaDesktopOnly: "Доступно в приложении Parhelio Launcher.",
    byoaBlockersHeading: "Причины ограничения:",
    byoaPhaseInspecting: "Проверка файлов…",
    byoaPhaseDownloadingPatch: "Загрузка патча…",
    byoaPhaseExtracting: "Чтение файлов игры…",
    byoaPhaseConverting: "Конвертация ресурсов…",
    byoaPhasePatching: "Применение патчей…",
    byoaPhasePackingWuhb: "Упаковка .wuhb…",
    byoaPhasePackingWup: "Упаковка WUP…",
    byoaPhaseCopying: "Запись на накопитель…",
    byoaPhaseVerifying: "Проверка файлов…",
    byoaBuildSuccessToast: "Готово!",
    byoaBuildCancelledToast: "Отменено",
    byoaBuildErrorToast: "Ошибка сборки",
    byoaEstimatedSize: "Размер",

    cardBuildFromCopy: "Скачать",
    cardInspectCopy: "Подробнее",
    cardComingSoon: "Скоро",
    cardBuildingBtn: () => "Открыть",
    activityPanelTitle: "Загрузки",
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
        requiredCopy: "Лицензионная копия Minecraft: Wii U Edition (База + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua, папка игры, .zip или WUP (с keys.txt / otp.bin)",
        notes:
          "Ресурсы и шейдеры берутся из вашей копии; патч DualScreen (~8.95 МБ) подгружается автоматически.",
      },
      "buckshot-roulette": {
        requiredCopy: "ПК-копия Buckshot Roulette (Steam или itch.io)",
        versions: "ПК-версия Godot 4 (Windows, macOS или Linux)",
        formats: "Папка игры, .pck, .exe, macOS .app или .zip",
        notes:
          "Текстуры, звук, шрифты и переводы конвертируются из вашей копии автоматически.",
      },
      "slime-rancher": {
        requiredCopy: "ПК-копия Slime Rancher (Steam, GOG или Epic)",
        versions: "Любая ПК-версия (v1.4.4, v1.4.3, v1.2.2 и др.)",
        formats: "Папка игры, SlimeRancher_Data, .zip, macOS .app или .exe",
        notes:
          "Подходит любая ПК-копия; сборка WUP Installer или распакованной папки выполняется автоматически.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Копия Animal Crossing: New Horizons для Nintendo Switch",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z или папка",
        notes:
          "Сборка из вашей копии Nintendo Switch v1.0.0 в установочный пакет WUP или папку для Wii U.",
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
    phaseError: "Download failed",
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
      "Native folder picker is available in the desktop Parhelio Launcher",
    toastFolderPickerFailed: (err) => `Failed to select folder: ${err}`,
    toastEjectDesktopOnly: "Safe SD eject is available in the desktop app",
    toastFinishBeforeEject: "Finish or cancel the download first",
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
    byoaDropSub: "Folders, .zip, .wua, WUP, .pck, .exe, .app, .wuhb",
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
    byoaFormatWup: "WUP Installer",
    byoaFormatDecrypted: "Folder",
    byoaAdvancedToggle: "Additional files & keys",
    byoaSecondaryLabel: "Additional source (e.g. Update v688)",
    byoaAddSecondaryFile: "Add File…",
    byoaAddSecondaryFolder: "Add Folder…",
    byoaPatchPackLabel: "Patch pack (.ppack, optional)",
    byoaPickPatchPack: "Choose .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) or keys.txt / otp.bin",
    byoaCommonKeyShort: "Wii U Key",
    byoaCommonKeyPlaceholder: "32-char hex key (optional)",
    byoaPickKeysFile: "Pick keys.txt / otp.bin",
    byoaChangeKey: "Change",
    gameSummaries: {
      "minecraft-wiiu":
        "Two independent screens (TV 1080p CAS + GamePad 480p), scaled touch UI, and split Core 2 AX audio.",
      "buckshot-roulette":
        "Native C++20/WUT runtime, 28 GX2 shaders, 720p→1080p AMD CAS, AX IMA-ADPCM audio, local 1v1, VPAD/WPAD rumble, and Wii Remote speaker.",
      "slime-rancher":
        "100% Full-AOT (50,736 methods), 4,184 GX2 shaders, WPVS occlusion, hardware GCADPCM audio, OnscreenTV-CAS, and live 854×480 GamePad map.",
      "animal-crossing-nh":
        "Builds locally on your PC from your Nintendo Switch v1.0.0 copy into an installable or unpacked Wii U package.",
    },
    byoaReinspect: "Re-verify",
    byoaBuildToSd: "Install to SD",
    byoaBuildToFolder: "Save to Folder",
    byoaCancelBuild: "Cancel",
    byoaDesktopOnly: "Requires the desktop Parhelio Launcher app.",
    byoaBlockersHeading: "Restrictions:",
    byoaPhaseInspecting: "Checking files…",
    byoaPhaseDownloadingPatch: "Downloading patch…",
    byoaPhaseExtracting: "Reading source files…",
    byoaPhaseConverting: "Converting assets…",
    byoaPhasePatching: "Applying patches…",
    byoaPhasePackingWuhb: "Packing .wuhb…",
    byoaPhasePackingWup: "Packing WUP…",
    byoaPhaseCopying: "Writing output…",
    byoaPhaseVerifying: "Verifying files…",
    byoaBuildSuccessToast: "Done!",
    byoaBuildCancelledToast: "Cancelled",
    byoaBuildErrorToast: "Build failed",
    byoaEstimatedSize: "Size",

    cardBuildFromCopy: "Download",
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
        requiredCopy: "Retail Wii U copy of Minecraft: Wii U Edition (Base + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua, game folder, .zip, or WUP (with keys.txt / otp.bin)",
        notes:
          "Game assets and shaders are taken from your copy; the DualScreen patch (~8.95 MiB) downloads automatically.",
      },
      "buckshot-roulette": {
        requiredCopy: "PC copy of Buckshot Roulette (Steam or itch.io)",
        versions: "Godot 4 PC release (Windows, macOS, or Linux)",
        formats: "Game folder, .pck, .exe, macOS .app, or .zip",
        notes:
          "Textures, audio, fonts, and translations convert automatically from your copy.",
      },
      "slime-rancher": {
        requiredCopy: "PC copy of Slime Rancher (Steam, GOG, or Epic)",
        versions: "Any PC release (v1.4.4, v1.4.3, v1.2.2, etc.)",
        formats: "Game folder, SlimeRancher_Data, .zip, macOS .app, or .exe",
        notes:
          "Any genuine PC copy is accepted; WUP Installer or unpacked folder packaging runs automatically.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Nintendo Switch copy of Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z, or folder",
        notes:
          "Builds from your Nintendo Switch v1.0.0 copy into an installable WUP package or unpacked folder for Wii U.",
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
    phaseError: "Download fehlgeschlagen",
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
      "Die Ordnerauswahl ist in der Desktop-App Parhelio Launcher verfügbar",
    toastFolderPickerFailed: (err) => `Fehler bei der Ordnerauswahl: ${err}`,
    toastEjectDesktopOnly:
      "Sicheres Auswerfen ist in der Desktop-App verfügbar",
    toastFinishBeforeEject: "Download zuerst abschließen oder abbrechen",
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
    byoaDropSub: "Ordner, .zip, .wua, WUP, .pck, .exe, .app, .wuhb",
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
    byoaFormatWup: "WUP Installer",
    byoaFormatDecrypted: "Ordner",
    byoaAdvancedToggle: "Zusätzliche Dateien & Keys",
    byoaSecondaryLabel: "Weitere Quelle (z. B. Update v688)",
    byoaAddSecondaryFile: "Datei hinzufügen…",
    byoaAddSecondaryFolder: "Ordner hinzufügen…",
    byoaPatchPackLabel: "Patch-Paket (.ppack, optional)",
    byoaPickPatchPack: ".ppack wählen…",
    byoaCommonKeyLabel: "Wii U Common Key (32 Hex) oder keys.txt / otp.bin",
    byoaCommonKeyShort: "Wii U-Schlüssel",
    byoaCommonKeyPlaceholder: "32 Hex-Zeichen (optional)",
    byoaPickKeysFile: "keys.txt / otp.bin wählen",
    byoaChangeKey: "Ändern",
    gameSummaries: {
      "minecraft-wiiu":
        "Zwei unabhängige Bildschirme (TV 1080p CAS + GamePad 480p), skaliertes Touch-UI und getrenntes Core-2-AX-Audio.",
      "buckshot-roulette":
        "Nativer C++20/WUT-Runtime, 28 GX2-Shader, 720p→1080p AMD CAS, AX IMA-ADPCM-Audio, lokales 1v1, VPAD/WPAD-Rumble und Wii-Remote-Lautsprecher.",
      "slime-rancher":
        "100 % Full-AOT (50.736 Methoden), 4.184 GX2-Shader, WPVS-Okklusion, Hardware-GCADPCM-Audio, OnscreenTV-CAS und Live-Karte 854×480 auf dem GamePad.",
      "animal-crossing-nh":
        "Erstellt lokal aus Ihrer Nintendo-Switch-v1.0.0-Kopie ein installierbares oder entpacktes Wii-U-Paket.",
    },
    byoaReinspect: "Erneut prüfen",
    byoaBuildToSd: "Auf SD speichern",
    byoaBuildToFolder: "In Ordner speichern",
    byoaCancelBuild: "Abbrechen",
    byoaDesktopOnly: "In der Desktop-App Parhelio Launcher verfügbar.",
    byoaBlockersHeading: "Gründe für die Beschränkung:",
    byoaPhaseInspecting: "Dateien werden geprüft…",
    byoaPhaseDownloadingPatch: "Patch wird geladen…",
    byoaPhaseExtracting: "Quelldateien werden gelesen…",
    byoaPhaseConverting: "Assets werden konvertiert…",
    byoaPhasePatching: "Patches werden angewendet…",
    byoaPhasePackingWuhb: ".wuhb wird gepackt…",
    byoaPhasePackingWup: "WUP wird gepackt…",
    byoaPhaseCopying: "Ausgabe wird geschrieben…",
    byoaPhaseVerifying: "Dateien werden geprüft…",
    byoaBuildSuccessToast: "Fertig!",
    byoaBuildCancelledToast: "Abgebrochen",
    byoaBuildErrorToast: "Fehler beim Erstellen",
    byoaEstimatedSize: "Größe",

    cardBuildFromCopy: "Herunterladen",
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
        requiredCopy: "Wii U-Kopie von Minecraft: Wii U Edition (Basisspiel + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua, Spielordner, .zip oder WUP (mit keys.txt / otp.bin)",
        notes:
          "Ressourcen und Shader stammen aus deiner Kopie; der DualScreen-Patch (~8,95 MiB) wird automatisch geladen.",
      },
      "buckshot-roulette": {
        requiredCopy: "PC-Kopie von Buckshot Roulette (Steam oder itch.io)",
        versions: "Godot 4 PC-Version (Windows, macOS oder Linux)",
        formats: "Spielordner, .pck, .exe, macOS .app oder .zip",
        notes:
          "Texturen, Audio, Schriften und Übersetzungen werden automatisch aus deiner Kopie konvertiert.",
      },
      "slime-rancher": {
        requiredCopy: "PC-Kopie von Slime Rancher (Steam, GOG oder Epic)",
        versions: "Jede PC-Version (v1.4.4, v1.4.3, v1.2.2 usw.)",
        formats: "Spielordner, SlimeRancher_Data, .zip, macOS .app oder .exe",
        notes:
          "Jede gültige PC-Kopie wird akzeptiert; die Erstellung als WUP-Installer oder entpackter Ordner erfolgt automatisch.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Nintendo Switch-Kopie von Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z oder Ordner",
        notes:
          "Erstellt aus deiner Nintendo Switch v1.0.0-Kopie ein WUP-Installationspaket oder einen entpackten Ordner für Wii U.",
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
    phaseError: "Échec du téléchargement",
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
      "Le sélecteur de dossier natif est disponible dans l’application bureau",
    toastFolderPickerFailed: (err) => `Erreur de sélection du dossier : ${err}`,
    toastEjectDesktopOnly:
      "L’éjection sécurisée est disponible dans l’application bureau",
    toastFinishBeforeEject: "Terminez ou annulez d’abord le téléchargement",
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
    byoaDropSub: "Dossiers, .zip, .wua, WUP, .pck, .exe, .app, .wuhb",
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
    byoaFormatWup: "WUP Installer",
    byoaFormatDecrypted: "Dossier",
    byoaAdvancedToggle: "Fichiers supplémentaires et clés",
    byoaSecondaryLabel: "Source secondaire (ex. Update v688)",
    byoaAddSecondaryFile: "Ajouter un fichier…",
    byoaAddSecondaryFolder: "Ajouter un dossier…",
    byoaPatchPackLabel: "Patch pack (.ppack, facultatif)",
    byoaPickPatchPack: "Choisir .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) ou keys.txt / otp.bin",
    byoaCommonKeyShort: "Clé Wii U",
    byoaCommonKeyPlaceholder: "Clé hex 32 caractères (facultatif)",
    byoaPickKeysFile: "Choisir keys.txt / otp.bin",
    byoaChangeKey: "Modifier",
    gameSummaries: {
      "minecraft-wiiu":
        "Deux écrans indépendants (TV 1080p CAS + GamePad 480p), interface tactile mise à l’échelle et audio AX séparé sur Core 2.",
      "buckshot-roulette":
        "Runtime natif C++20/WUT, 28 shaders GX2, AMD CAS 720p→1080p, audio AX IMA-ADPCM, 1v1 local, vibrations VPAD/WPAD et haut-parleur Wii Remote.",
      "slime-rancher":
        "100 % Full-AOT (50 736 méthodes), 4 184 shaders GX2, occlusion WPVS, audio matériel GCADPCM, OnscreenTV-CAS et carte 854×480 en direct sur GamePad.",
      "animal-crossing-nh":
        "Assemble localement sur votre PC un paquet Wii U installable ou décompressé à partir de votre copie Nintendo Switch v1.0.0.",
    },
    byoaReinspect: "Revérifier",
    byoaBuildToSd: "Enregistrer sur la SD",
    byoaBuildToFolder: "Enregistrer dans le dossier",
    byoaCancelBuild: "Annuler",
    byoaDesktopOnly: "Disponible dans l’application bureau Parhelio Launcher.",
    byoaBlockersHeading: "Raisons de la restriction :",
    byoaPhaseInspecting: "Vérification des fichiers…",
    byoaPhaseDownloadingPatch: "Téléchargement du patch…",
    byoaPhaseExtracting: "Lecture des fichiers source…",
    byoaPhaseConverting: "Conversion des ressources…",
    byoaPhasePatching: "Application des patchs…",
    byoaPhasePackingWuhb: "Empaquetage .wuhb…",
    byoaPhasePackingWup: "Empaquetage WUP…",
    byoaPhaseCopying: "Écriture du résultat…",
    byoaPhaseVerifying: "Vérification des fichiers…",
    byoaBuildSuccessToast: "Terminé !",
    byoaBuildCancelledToast: "Annulé",
    byoaBuildErrorToast: "Échec de la création",
    byoaEstimatedSize: "Taille",

    cardBuildFromCopy: "Télécharger",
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
        requiredCopy: "Copie Wii U de Minecraft: Wii U Edition (Jeu de base + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua, dossier du jeu, .zip ou WUP (avec keys.txt / otp.bin)",
        notes:
          "Les ressources et shaders proviennent de votre copie ; le patch DualScreen (~8,95 Mio) se télécharge automatiquement.",
      },
      "buckshot-roulette": {
        requiredCopy: "Copie PC de Buckshot Roulette (Steam ou itch.io)",
        versions: "Édition PC Godot 4 (Windows, macOS ou Linux)",
        formats: "Dossier du jeu, .pck, .exe, macOS .app ou .zip",
        notes:
          "Textures, audio, polices et traductions sont convertis automatiquement depuis votre copie.",
      },
      "slime-rancher": {
        requiredCopy: "Copie PC de Slime Rancher (Steam, GOG ou Epic)",
        versions: "Toute version PC (v1.4.4, v1.4.3, v1.2.2, etc.)",
        formats: "Dossier du jeu, SlimeRancher_Data, .zip, macOS .app ou .exe",
        notes:
          "Toute copie PC authentique est acceptée ; la création du paquet WUP ou du dossier décompressé se fait automatiquement.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Copie Nintendo Switch d’Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z ou dossier",
        notes:
          "Compile depuis votre copie Nintendo Switch v1.0.0 en paquet d’installation WUP ou en dossier pour Wii U.",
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
    phaseError: "Error de descarga",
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
      "El selector de carpetas está disponible en Parhelio Launcher de escritorio",
    toastFolderPickerFailed: (err) => `Error al elegir carpeta: ${err}`,
    toastEjectDesktopOnly:
      "La expulsión segura está disponible en la app de escritorio",
    toastFinishBeforeEject: "Termina o cancela primero la descarga",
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
    byoaDropSub: "Carpetas, .zip, .wua, WUP, .pck, .exe, .app, .wuhb",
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
    byoaFormatWup: "WUP Installer",
    byoaFormatDecrypted: "Carpeta",
    byoaAdvancedToggle: "Archivos adicionales y claves",
    byoaSecondaryLabel: "Fuente adicional (ej. Update v688)",
    byoaAddSecondaryFile: "Añadir archivo…",
    byoaAddSecondaryFolder: "Añadir carpeta…",
    byoaPatchPackLabel: "Archivo .ppack (opcional)",
    byoaPickPatchPack: "Elegir .ppack…",
    byoaCommonKeyLabel: "Wii U Common Key (32 hex) o keys.txt / otp.bin",
    byoaCommonKeyShort: "Clave Wii U",
    byoaCommonKeyPlaceholder: "Clave hex de 32 caracteres (opcional)",
    byoaPickKeysFile: "Elegir keys.txt / otp.bin",
    byoaChangeKey: "Cambiar",
    gameSummaries: {
      "minecraft-wiiu":
        "Dos pantallas independientes (TV 1080p CAS + GamePad 480p), interfaz táctil escalada y audio AX separado en Core 2.",
      "buckshot-roulette":
        "Runtime nativo C++20/WUT, 28 shaders GX2, AMD CAS 720p→1080p, audio AX IMA-ADPCM, 1v1 local, vibración VPAD/WPAD y altavoz de Wii Remote.",
      "slime-rancher":
        "100 % Full-AOT (50 736 métodos), 4 184 shaders GX2, oclusión WPVS, audio por hardware GCADPCM, OnscreenTV-CAS y mapa en vivo 854×480 en GamePad.",
      "animal-crossing-nh":
        "Compila localmente en tu PC un paquete Wii U instalable o descomprimido a partir de tu copia de Nintendo Switch v1.0.0.",
    },
    byoaReinspect: "Volver a verificar",
    byoaBuildToSd: "Guardar en SD",
    byoaBuildToFolder: "Guardar en carpeta",
    byoaCancelBuild: "Cancelar",
    byoaDesktopOnly: "Requiere la app de escritorio Parhelio Launcher.",
    byoaBlockersHeading: "Motivos de la restricción:",
    byoaPhaseInspecting: "Verificando archivos…",
    byoaPhaseDownloadingPatch: "Descargando parche…",
    byoaPhaseExtracting: "Leyendo archivos fuente…",
    byoaPhaseConverting: "Convirtiendo recursos…",
    byoaPhasePatching: "Aplicando parches…",
    byoaPhasePackingWuhb: "Empaquetando .wuhb…",
    byoaPhasePackingWup: "Empaquetando WUP…",
    byoaPhaseCopying: "Escribiendo salida…",
    byoaPhaseVerifying: "Verificando archivos…",
    byoaBuildSuccessToast: "¡Listo!",
    byoaBuildCancelledToast: "Cancelado",
    byoaBuildErrorToast: "Error al crear paquete",
    byoaEstimatedSize: "Tamaño",

    cardBuildFromCopy: "Descargar",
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
        requiredCopy: "Copia original de Wii U de Minecraft: Wii U Edition (Base + Update v688)",
        versions: "Update v688 · EUR (AUMP), USA (AUME), JPN (AUMJ)",
        formats: ".wua, carpeta del juego, .zip o WUP (con keys.txt / otp.bin)",
        notes:
          "Los recursos y shaders se toman de tu copia; el parche DualScreen (~8,95 MiB) se descarga automáticamente.",
      },
      "buckshot-roulette": {
        requiredCopy: "Copia de PC de Buckshot Roulette (Steam o itch.io)",
        versions: "Versión PC Godot 4 (Windows, macOS o Linux)",
        formats: "Carpeta del juego, .pck, .exe, macOS .app o .zip",
        notes:
          "Texturas, audio, fuentes y traducciones se convierten automáticamente desde tu copia.",
      },
      "slime-rancher": {
        requiredCopy: "Copia de PC de Slime Rancher (Steam, GOG o Epic)",
        versions: "Cualquier versión de PC (v1.4.4, v1.4.3, v1.2.2, etc.)",
        formats: "Carpeta del juego, SlimeRancher_Data, .zip, macOS .app o .exe",
        notes:
          "Se acepta cualquier copia de PC auténtica; el paquete WUP o la carpeta descomprimida se generan automáticamente.",
      },
      "animal-crossing-nh": {
        requiredCopy: "Copia de Nintendo Switch de Animal Crossing: New Horizons",
        versions: "Switch v1.0.0",
        formats: ".xci, .nsp, .nsz, .xcz, .nca, .zip, .7z o carpeta",
        notes:
          "Compila desde tu copia de Nintendo Switch v1.0.0 en un paquete WUP o una carpeta para Wii U.",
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
    phaseError: "ダウンロード失敗",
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
      "フォルダ選択はデスクトップ版 Parhelio Launcher で利用できます",
    toastFolderPickerFailed: (err) => `フォルダ選択エラー: ${err}`,
    toastEjectDesktopOnly: "安全な取り外しはデスクトップ版で利用できます",
    toastFinishBeforeEject: "先にダウンロードを完了または中止してください",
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
    byoaDropSub: "フォルダ、.zip、.wua、WUP、.pck、.exe、.app、.wuhb",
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
    byoaFormatWup: "WUP Installer",
    byoaFormatDecrypted: "フォルダ",
    byoaAdvancedToggle: "追加ファイル・キー設定",
    byoaSecondaryLabel: "追加ソース（例: Update v688）",
    byoaAddSecondaryFile: "ファイルを追加…",
    byoaAddSecondaryFolder: "フォルダを追加…",
    byoaPatchPackLabel: "パッチパック (.ppack・任意)",
    byoaPickPatchPack: ".ppack を選択…",
    byoaCommonKeyLabel: "Wii U Common Key（32桁HEX）または keys.txt / otp.bin",
    byoaCommonKeyShort: "Wii U キー",
    byoaCommonKeyPlaceholder: "32桁のHEXキー（任意）",
    byoaPickKeysFile: "keys.txt / otp.bin を選択",
    byoaChangeKey: "変更",
    gameSummaries: {
      "minecraft-wiiu":
        "2画面独立表示（TV 1080p CAS + GamePad 480p）、スケーリング済みタッチUI、Core 2 分離 AX オーディオ。",
      "buckshot-roulette":
        "ネイティブ C++20/WUT ランタイム、GX2 シェーダー 28 本、720p→1080p AMD CAS、AX IMA-ADPCM 音声、ローカル 1v1、VPAD/WPAD 振動、Wii リモコンスピーカー対応。",
      "slime-rancher":
        "100% Full-AOT（50,736 メソッド）、GX2 シェーダー 4,184 本、WPVS オクルージョン、ハードウェア GCADPCM 音声、OnscreenTV-CAS、GamePad 854×480 ライブマップ。",
      "animal-crossing-nh":
        "お持ちの Nintendo Switch v1.0.0 コピーから、Wii U 用のインストール形式または展開済みパッケージを PC 上でローカル生成します。",
    },
    byoaReinspect: "再確認",
    byoaBuildToSd: "SD に保存",
    byoaBuildToFolder: "フォルダに保存",
    byoaCancelBuild: "中止",
    byoaDesktopOnly: "デスクトップ版 Parhelio Launcher で利用できます。",
    byoaBlockersHeading: "制限の理由:",
    byoaPhaseInspecting: "ファイルを確認中…",
    byoaPhaseDownloadingPatch: "パッチを取得中…",
    byoaPhaseExtracting: "ソースを読み込み中…",
    byoaPhaseConverting: "アセットを変換中…",
    byoaPhasePatching: "パッチを適用中…",
    byoaPhasePackingWuhb: ".wuhb を作成中…",
    byoaPhasePackingWup: "WUP を作成中…",
    byoaPhaseCopying: "出力先へ書き込み中…",
    byoaPhaseVerifying: "ファイルを確認中…",
    byoaBuildSuccessToast: "完了しました！",
    byoaBuildCancelledToast: "中止しました",
    byoaBuildErrorToast: "作成に失敗しました",
    byoaEstimatedSize: "サイズ",

    cardBuildFromCopy: "ダウンロード",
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
        requiredCopy: "Wii U 版 Minecraft: Wii U Edition（本体 + Update v688）",
        versions: "Update v688 · EUR (AUMP) / USA (AUME) / JPN (AUMJ)",
        formats: ".wua、ゲームフォルダ、.zip、WUP（keys.txt / otp.bin 使用）",
        notes:
          "アセットとシェーダーはお手元のソフトから抽出されます。DualScreen パッチ（約8.95 MiB）は自動で取得されます。",
      },
      "buckshot-roulette": {
        requiredCopy: "PC 版 Buckshot Roulette（Steam または itch.io）",
        versions: "Godot 4 PC 版（Windows / macOS / Linux）",
        formats: "ゲームフォルダ、.pck、.exe、macOS .app、.zip",
        notes:
          "テクスチャ、音声、フォント、翻訳データはお手元のコピーから自動で変換されます。",
      },
      "slime-rancher": {
        requiredCopy: "PC 版 Slime Rancher（Steam / GOG / Epic）",
        versions: "すべての PC 版（v1.4.4、v1.4.3、v1.2.2 など）",
        formats: "ゲームフォルダ、SlimeRancher_Data、.zip、macOS .app、.exe",
        notes:
          "どの PC 版コピーでも利用できます。WUP インストーラーまたは展開済みフォルダの作成は自動で行われます。",
      },
      "animal-crossing-nh": {
        requiredCopy: "Nintendo Switch 版 あつまれ どうぶつの森",
        versions: "Switch v1.0.0",
        formats: ".xci、.nsp、.nsz、.xcz、.nca、.zip、.7z、フォルダ",
        notes:
          "Switch v1.0.0 のコピーから Wii U 用の WUP パッケージまたはフォルダを作成します。",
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
