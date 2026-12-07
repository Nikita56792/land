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
  installed: string;
  addToQueue: string;
  installNow: string;
  installNowHint: string;

  // Target panel
  targetPanelTitle: string;
  refreshDrives: string;
  refreshDrivesHint: string;
  tabSdAuto: string;
  emptyDrivesTitleTauri: string;
  emptyDrivesTitleBrowser: string;
  emptyDrivesSubTauri: string;
  emptyDrivesSubBrowser: string;
  wiiuSdBadge: string;
  freeLabel: (free: string) => string;
  ofTotalLabel: (total: string) => string;
  installGamePlaceholder: string;
  openSd: string;
  ejectSd: string;
  ejectSdHint: string;
  ejectNotRemovableHint: string;
  customAppsExplain: string;
  customInstallExplain: string;
  changeFolder: string;
  chooseFolder: string;
  pickAppsDialogTitle: string;
  pickInstallDialogTitle: string;
  openInFileManager: string;
  folderNotSelected: string;

  // Queue & transfer
  queuePanelTitle: string;
  clearQueue: string;
  emptyQueuePrefix: string;
  emptyQueueAction: string;
  removeFromQueueAria: (title: string) => string;
  totalSize: string;
  freeOnSd: string;
  insufficientSpaceAlert: string;
  tightSpaceAlert: string;
  warnWupInApps: string;
  warnWuhbInInstall: string;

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
  toastFolderSelected: string;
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
  summaryCancelled: string;
  summaryDoneSingle: string;
  summaryDoneMulti: (count: number) => string;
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
}

export const TRANSLATIONS: Record<Locale, LauncherStrings> = {
  ru: {
    brandSub: "Установка портов Wii U",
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
    installed: "Установлено",
    addToQueue: "В очередь",
    installNow: "Установить",
    installNowHint: "Скачать и установить этот пакет сразу",

    targetPanelTitle: "Куда установить",
    refreshDrives: "Обновить",
    refreshDrivesHint: "Обновить список подключённых SD-карт",
    tabSdAuto: "SD-карта (Авто)",
    emptyDrivesTitleTauri: "SD-карта не обнаружена",
    emptyDrivesTitleBrowser: "Запись на SD доступна в приложении",
    emptyDrivesSubTauri:
      "Вставьте SD-карту Wii U (FAT32) и нажмите «Обновить», или выберите папку вручную.",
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
    customAppsExplain:
      "Файлы Aroma (.wuhb) будут скопированы напрямую в выбранную папку (обычно sd:/wiiu/apps/).",
    customInstallExplain:
      "Архивы WUP Installer (.zip) будут распакованы в подпапку игры внутри выбранной папки (обычно sd:/install/).",
    changeFolder: "Изменить папку…",
    chooseFolder: "Выбрать папку…",
    pickAppsDialogTitle: "Выберите папку wiiu/apps для .wuhb (Aroma)",
    pickInstallDialogTitle: "Выберите папку install для WUP Installer GX2",
    openInFileManager: "Открыть в проводнике / Finder",
    folderNotSelected: "Папка пока не выбрана",

    queuePanelTitle: "Очередь установки",
    clearQueue: "Очистить",
    emptyQueuePrefix: "Выберите пакет в библиотеке и нажмите ",
    emptyQueueAction: "«В очередь»",
    removeFromQueueAria: (title) => `Удалить ${title} из очереди`,
    totalSize: "Общий размер",
    freeOnSd: "Свободно на SD",
    insufficientSpaceAlert:
      "На SD-карте недостаточно места для выбранных игр.",
    tightSpaceAlert:
      "Места впритык: распаковка WUP требует небольшой запас на SD.",
    warnWupInApps:
      "В очереди есть WUP-пакет: для него обычно нужна папка install/",
    warnWuhbInInstall:
      "В очереди есть .wuhb: для Aroma он обычно кладётся в wiiu/apps/",

    phaseConnecting: "Подготовка загрузки…",
    phaseDownloadingStreams: (n) => `Загрузка · ${n} потоков`,
    phaseDownloadingSingle: "Загрузка файла",
    phaseExtracting: "Распаковка WUP на SD",
    phaseCopying: "Копирование .wuhb на SD",
    phaseVerifying: "Проверка целостности",
    phaseDone: "Готово",
    phaseCancelled: "Отменено",
    phaseError: "Ошибка установки",
    phaseProcessing: "Обработка…",
    filesProgress: (cur, tot) => `${cur}/${tot} ф.`,
    statusDone: "Готово",
    openFolder: "Открыть папку",
    safeEjectSd: "Безопасно извлечь SD",
    cancelInstall: "Отменить установку",
    installToSd: "Скачать и установить на SD",
    installToFolder: "Скачать в выбранную папку",

    backToLauncherPage: "К странице лаунчера",
    supportLabel: "Поддержать проект",

    toastDrivesFailed: "Не удалось получить список дисков",
    toastOpenFolderDesktopOnly: (path) =>
      `Открытие папки «${path}» доступно в десктоп-версии`,
    toastOpenFolderFailed: (err) => `Не удалось открыть папку: ${err}`,
    toastFolderPickerDesktopOnly:
      "Системный выбор папки доступен в приложении Parhelio Launcher",
    toastFolderSelected: "Папка назначения выбрана",
    toastFolderPickerFailed: (err) => `Ошибка выбора папки: ${err}`,
    toastEjectDesktopOnly:
      "Безопасное извлечение SD доступно в десктоп-приложении",
    toastFinishBeforeEject: "Сначала завершите или отмените установку",
    toastEjected: (name) => `Накопитель «${name}» безопасно извлечён`,
    toastEjectFailed: (err) => `Не удалось извлечь SD: ${err}`,
    toastInstallDesktopOnly:
      "Многопоточная загрузка и запись на SD выполняются в десктоп-версии Parhelio Launcher",
    toastSelectTargetFirst: "Сначала выберите SD-карту или папку назначения",
    toastInsufficientSpace:
      "Недостаточно свободного места на выбранной SD-карте",
    toastAddedBrowserOnly:
      "Пакет добавлен в очередь. Реальная загрузка и запись на SD работают в десктоп-приложении.",
    toastAddedSelectTarget:
      "Пакет добавлен в очередь — выберите SD-карту или папку",
    toastExternalLinkFailed: "Не удалось открыть ссылку в браузере",
    toastInstallCancelled: "Установка отменена",
    toastInstallError: "Ошибка при установке пакета",
    summaryCancelled: "Загрузка отменена",
    summaryDoneSingle: "Игра установлена и готова к запуску на Wii U",
    summaryDoneMulti: (count) =>
      `Установлено пакетов: ${count} — готово к запуску на Wii U`,
    closeNotificationAria: "Закрыть уведомление",

    modalTitle: "Загрузка завершена",
    modalSummary: (count) =>
      count === 1
        ? "Установлен 1 пакет. Файлы записаны в папку назначения:"
        : `Установлено пакетов: ${count}. Файлы записаны в папку назначения:`,
    modalSupportText:
      "Проект развивается независимо. Поддержать на кофе и серверы:",
    modalClose: "Закрыть",

    byteUnits: ["Б", "КБ", "МБ", "ГБ", "ТБ"],
    speedMbUnit: "МБ/с",
    speedKbUnit: "КБ/с",
    hourShort: "ч",
    minShort: "м",
  },

  en: {
    brandSub: "Wii U Port Installer",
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
    installed: "Installed",
    addToQueue: "Add to Queue",
    installNow: "Install",
    installNowHint: "Download and install this package immediately",

    targetPanelTitle: "Install Destination",
    refreshDrives: "Refresh",
    refreshDrivesHint: "Refresh connected SD cards",
    tabSdAuto: "SD Card (Auto)",
    emptyDrivesTitleTauri: "No SD card detected",
    emptyDrivesTitleBrowser: "SD card writing requires desktop app",
    emptyDrivesSubTauri:
      "Insert a Wii U SD card (FAT32) and click Refresh, or choose a folder manually.",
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
    customAppsExplain:
      "Aroma (.wuhb) files will be copied directly into the selected folder (usually sd:/wiiu/apps/).",
    customInstallExplain:
      "WUP Installer (.zip) archives will be extracted into a game subfolder inside the selected folder (usually sd:/install/).",
    changeFolder: "Change folder…",
    chooseFolder: "Choose folder…",
    pickAppsDialogTitle: "Select wiiu/apps folder for .wuhb (Aroma)",
    pickInstallDialogTitle: "Select install folder for WUP Installer GX2",
    openInFileManager: "Open in File Manager",
    folderNotSelected: "No folder selected yet",

    queuePanelTitle: "Install Queue",
    clearQueue: "Clear",
    emptyQueuePrefix: "Choose a package in the library and click ",
    emptyQueueAction: "“Add to Queue”",
    removeFromQueueAria: (title) => `Remove ${title} from queue`,
    totalSize: "Total size",
    freeOnSd: "Free on SD",
    insufficientSpaceAlert:
      "Not enough free space on the selected SD card for these games.",
    tightSpaceAlert:
      "Space is tight: WUP extraction requires a small free margin on the SD card.",
    warnWupInApps:
      "Queue contains a WUP package: it usually belongs in the install/ folder",
    warnWuhbInInstall:
      "Queue contains a .wuhb file: for Aroma it usually belongs in wiiu/apps/",

    phaseConnecting: "Preparing download…",
    phaseDownloadingStreams: (n) => `Downloading · ${n} streams`,
    phaseDownloadingSingle: "Downloading file",
    phaseExtracting: "Extracting WUP to SD",
    phaseCopying: "Copying .wuhb to SD",
    phaseVerifying: "Verifying files",
    phaseDone: "Done",
    phaseCancelled: "Cancelled",
    phaseError: "Install failed",
    phaseProcessing: "Processing…",
    filesProgress: (cur, tot) => `${cur}/${tot} files`,
    statusDone: "Done",
    openFolder: "Open Folder",
    safeEjectSd: "Safely Eject SD",
    cancelInstall: "Cancel Installation",
    installToSd: "Download & Install to SD",
    installToFolder: "Download to Selected Folder",

    backToLauncherPage: "Back to Launcher Page",
    supportLabel: "Support the project",

    toastDrivesFailed: "Failed to list connected drives",
    toastOpenFolderDesktopOnly: (path) =>
      `Opening “${path}” is available in the desktop app`,
    toastOpenFolderFailed: (err) => `Failed to open folder: ${err}`,
    toastFolderPickerDesktopOnly:
      "Native folder picker is available in the desktop Parhelio Launcher",
    toastFolderSelected: "Destination folder selected",
    toastFolderPickerFailed: (err) => `Failed to select folder: ${err}`,
    toastEjectDesktopOnly: "Safe SD eject is available in the desktop app",
    toastFinishBeforeEject: "Finish or cancel the active installation first",
    toastEjected: (name) => `Drive “${name}” safely ejected`,
    toastEjectFailed: (err) => `Failed to eject SD: ${err}`,
    toastInstallDesktopOnly:
      "Multi-stream download and SD writing run in the desktop Parhelio Launcher",
    toastSelectTargetFirst: "Select an SD card or destination folder first",
    toastInsufficientSpace: "Not enough free space on the selected SD card",
    toastAddedBrowserOnly:
      "Added to queue. Real downloads and SD writing require the desktop app.",
    toastAddedSelectTarget: "Added to queue — select an SD card or folder",
    toastExternalLinkFailed: "Failed to open link in browser",
    toastInstallCancelled: "Installation cancelled",
    toastInstallError: "Package installation failed",
    summaryCancelled: "Download cancelled",
    summaryDoneSingle: "Game installed and ready to play on Wii U",
    summaryDoneMulti: (count) =>
      `${count} packages installed — ready to play on Wii U`,
    closeNotificationAria: "Close notification",

    modalTitle: "Downloads finished",
    modalSummary: (count) =>
      count === 1
        ? "1 package installed. Files were written to:"
        : `${count} packages installed. Files were written to:`,
    modalSupportText:
      "This project is developed independently. Support coffee and servers:",
    modalClose: "Close",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "h",
    minShort: "m",
  },

  de: {
    brandSub: "Wii U Port-Installer",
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
    installed: "Installiert",
    addToQueue: "In Warteschlange",
    installNow: "Installieren",
    installNowHint: "Dieses Paket sofort herunterladen und installieren",

    targetPanelTitle: "Installationsziel",
    refreshDrives: "Aktualisieren",
    refreshDrivesHint: "Verbundene SD-Karten aktualisieren",
    tabSdAuto: "SD-Karte (Auto)",
    emptyDrivesTitleTauri: "Keine SD-Karte erkannt",
    emptyDrivesTitleBrowser: "SD-Schreibzugriff nur in der Desktop-App",
    emptyDrivesSubTauri:
      "Stecke eine Wii U SD-Karte (FAT32) ein und klicke auf Aktualisieren oder wähle manuell einen Ordner.",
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
    customAppsExplain:
      "Aroma-Dateien (.wuhb) werden direkt in den gewählten Ordner kopiert (üblicherweise sd:/wiiu/apps/).",
    customInstallExplain:
      "WUP-Installer-Archive (.zip) werden in einen Spiel-Unterordner im gewählten Ordner entpackt (üblicherweise sd:/install/).",
    changeFolder: "Ordner ändern…",
    chooseFolder: "Ordner wählen…",
    pickAppsDialogTitle: "Ordner wiiu/apps für .wuhb (Aroma) wählen",
    pickInstallDialogTitle: "Ordner install für WUP Installer GX2 wählen",
    openInFileManager: "Im Dateimanager öffnen",
    folderNotSelected: "Noch kein Ordner gewählt",

    queuePanelTitle: "Installationswarteschlange",
    clearQueue: "Leeren",
    emptyQueuePrefix: "Wähle ein Paket in der Bibliothek und klicke auf ",
    emptyQueueAction: "„In Warteschlange“",
    removeFromQueueAria: (title) => `${title} aus der Warteschlange entfernen`,
    totalSize: "Gesamtgröße",
    freeOnSd: "Frei auf SD",
    insufficientSpaceAlert:
      "Auf der gewählten SD-Karte ist nicht genug Speicherplatz frei.",
    tightSpaceAlert:
      "Wenig Speicherplatz: Das Entpacken von WUP benötigt etwas freien Puffer.",
    warnWupInApps:
      "Warteschlange enthält ein WUP-Paket: dafür wird meist der Ordner install/ benötigt",
    warnWuhbInInstall:
      "Warteschlange enthält eine .wuhb-Datei: für Aroma gehört sie meist in wiiu/apps/",

    phaseConnecting: "Download wird vorbereitet…",
    phaseDownloadingStreams: (n) => `Download · ${n} Streams`,
    phaseDownloadingSingle: "Datei wird geladen",
    phaseExtracting: "WUP wird auf SD entpackt",
    phaseCopying: ".wuhb wird auf SD kopiert",
    phaseVerifying: "Dateien werden geprüft",
    phaseDone: "Fertig",
    phaseCancelled: "Abgebrochen",
    phaseError: "Installationsfehler",
    phaseProcessing: "Verarbeitung…",
    filesProgress: (cur, tot) => `${cur}/${tot} Dat.`,
    statusDone: "Fertig",
    openFolder: "Ordner öffnen",
    safeEjectSd: "SD sicher auswerfen",
    cancelInstall: "Installation abbrechen",
    installToSd: "Herunterladen & auf SD installieren",
    installToFolder: "In gewählten Ordner laden",

    backToLauncherPage: "Zur Launcher-Seite",
    supportLabel: "Projekt unterstützen",

    toastDrivesFailed: "Laufwerksliste konnte nicht geladen werden",
    toastOpenFolderDesktopOnly: (path) =>
      `Ordner „${path}“ kann nur in der Desktop-App geöffnet werden`,
    toastOpenFolderFailed: (err) => `Ordner konnte nicht geöffnet werden: ${err}`,
    toastFolderPickerDesktopOnly:
      "Die Ordnerauswahl ist in der Desktop-App Parhelio Launcher verfügbar",
    toastFolderSelected: "Zielordner ausgewählt",
    toastFolderPickerFailed: (err) => `Fehler bei der Ordnerauswahl: ${err}`,
    toastEjectDesktopOnly:
      "Sicheres Auswerfen ist in der Desktop-App verfügbar",
    toastFinishBeforeEject:
      "Bitte erst die laufende Installation beenden oder abbrechen",
    toastEjected: (name) => `Laufwerk „${name}“ sicher ausgeworfen`,
    toastEjectFailed: (err) => `Auswerfen fehlgeschlagen: ${err}`,
    toastInstallDesktopOnly:
      "Multi-Stream-Downloads und SD-Installation laufen in der Desktop-App",
    toastSelectTargetFirst:
      "Bitte zuerst eine SD-Karte oder einen Zielordner wählen",
    toastInsufficientSpace: "Nicht genug freier Speicher auf der SD-Karte",
    toastAddedBrowserOnly:
      "Zur Warteschlange hinzugefügt. Echte Downloads laufen in der Desktop-App.",
    toastAddedSelectTarget:
      "Zur Warteschlange hinzugefügt — wähle eine SD-Karte oder einen Ordner",
    toastExternalLinkFailed: "Link konnte nicht im Browser geöffnet werden",
    toastInstallCancelled: "Installation abgebrochen",
    toastInstallError: "Fehler bei der Paketinstallation",
    summaryCancelled: "Download abgebrochen",
    summaryDoneSingle: "Spiel installiert und bereit für die Wii U",
    summaryDoneMulti: (count) =>
      `${count} Pakete installiert — bereit für die Wii U`,
    closeNotificationAria: "Benachrichtigung schließen",

    modalTitle: "Download abgeschlossen",
    modalSummary: (count) =>
      count === 1
        ? "1 Paket installiert. Dateien wurden gespeichert unter:"
        : `${count} Pakete installiert. Dateien wurden gespeichert unter:`,
    modalSupportText:
      "Dieses Projekt entsteht unabhängig. Kaffee und Server unterstützen:",
    modalClose: "Schließen",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "Std",
    minShort: "Min",
  },

  fr: {
    brandSub: "Installateur de ports Wii U",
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
    installed: "Installé",
    addToQueue: "Ajouter à la file",
    installNow: "Installer",
    installNowHint: "Télécharger et installer ce paquet immédiatement",

    targetPanelTitle: "Destination d’installation",
    refreshDrives: "Actualiser",
    refreshDrivesHint: "Actualiser les cartes SD connectées",
    tabSdAuto: "Carte SD (Auto)",
    emptyDrivesTitleTauri: "Aucune carte SD détectée",
    emptyDrivesTitleBrowser: "L’écriture SD nécessite l’application bureau",
    emptyDrivesSubTauri:
      "Insérez une carte SD Wii U (FAT32) puis cliquez sur Actualiser, ou choisissez un dossier manuellement.",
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
    customAppsExplain:
      "Les fichiers Aroma (.wuhb) seront copiés directement dans le dossier choisi (en général sd:/wiiu/apps/).",
    customInstallExplain:
      "Les archives WUP Installer (.zip) seront extraites dans un sous-dossier du jeu dans le dossier choisi (en général sd:/install/).",
    changeFolder: "Changer de dossier…",
    chooseFolder: "Choisir un dossier…",
    pickAppsDialogTitle: "Choisir le dossier wiiu/apps pour .wuhb (Aroma)",
    pickInstallDialogTitle: "Choisir le dossier install pour WUP Installer GX2",
    openInFileManager: "Ouvrir dans le gestionnaire de fichiers",
    folderNotSelected: "Aucun dossier sélectionné",

    queuePanelTitle: "File d’installation",
    clearQueue: "Vider",
    emptyQueuePrefix: "Choisissez un paquet dans la bibliothèque et cliquez sur ",
    emptyQueueAction: "« Ajouter à la file »",
    removeFromQueueAria: (title) => `Retirer ${title} de la file`,
    totalSize: "Taille totale",
    freeOnSd: "Libre sur SD",
    insufficientSpaceAlert:
      "Espace libre insuffisant sur la carte SD sélectionnée.",
    tightSpaceAlert:
      "Espace juste : l’extraction WUP demande une petite marge libre sur la SD.",
    warnWupInApps:
      "La file contient un paquet WUP : il va généralement dans le dossier install/",
    warnWuhbInInstall:
      "La file contient un fichier .wuhb : pour Aroma il va généralement dans wiiu/apps/",

    phaseConnecting: "Préparation du téléchargement…",
    phaseDownloadingStreams: (n) => `Téléchargement · ${n} flux`,
    phaseDownloadingSingle: "Téléchargement du fichier",
    phaseExtracting: "Extraction WUP sur SD",
    phaseCopying: "Copie .wuhb sur SD",
    phaseVerifying: "Vérification des fichiers",
    phaseDone: "Terminé",
    phaseCancelled: "Annulé",
    phaseError: "Échec de l’installation",
    phaseProcessing: "Traitement…",
    filesProgress: (cur, tot) => `${cur}/${tot} fich.`,
    statusDone: "Terminé",
    openFolder: "Ouvrir le dossier",
    safeEjectSd: "Éjecter la SD",
    cancelInstall: "Annuler l’installation",
    installToSd: "Télécharger et installer sur SD",
    installToFolder: "Télécharger dans le dossier choisi",

    backToLauncherPage: "Retour à la page du launcher",
    supportLabel: "Soutenir le projet",

    toastDrivesFailed: "Impossible de lister les disques connectés",
    toastOpenFolderDesktopOnly: (path) =>
      `L’ouverture de « ${path} » est disponible dans l’application bureau`,
    toastOpenFolderFailed: (err) => `Impossible d’ouvrir le dossier : ${err}`,
    toastFolderPickerDesktopOnly:
      "Le sélecteur de dossier natif est disponible dans l’application bureau",
    toastFolderSelected: "Dossier de destination sélectionné",
    toastFolderPickerFailed: (err) => `Erreur de sélection du dossier : ${err}`,
    toastEjectDesktopOnly:
      "L’éjection sécurisée est disponible dans l’application bureau",
    toastFinishBeforeEject: "Terminez ou annulez d’abord l’installation en cours",
    toastEjected: (name) => `Volume « ${name} » éjecté en toute sécurité`,
    toastEjectFailed: (err) => `Échec de l’éjection : ${err}`,
    toastInstallDesktopOnly:
      "Le téléchargement multi-flux et l’écriture SD fonctionnent dans l’application bureau",
    toastSelectTargetFirst:
      "Sélectionnez d’abord une carte SD ou un dossier de destination",
    toastInsufficientSpace: "Espace libre insuffisant sur la carte SD",
    toastAddedBrowserOnly:
      "Ajouté à la file. Le téléchargement réel fonctionne dans l’application bureau.",
    toastAddedSelectTarget:
      "Ajouté à la file — sélectionnez une carte SD ou un dossier",
    toastExternalLinkFailed: "Impossible d’ouvrir le lien dans le navigateur",
    toastInstallCancelled: "Installation annulée",
    toastInstallError: "Erreur lors de l’installation du paquet",
    summaryCancelled: "Téléchargement annulé",
    summaryDoneSingle: "Jeu installé et prêt sur Wii U",
    summaryDoneMulti: (count) =>
      `${count} paquets installés — prêts sur Wii U`,
    closeNotificationAria: "Fermer la notification",

    modalTitle: "Téléchargements terminés",
    modalSummary: (count) =>
      count === 1
        ? "1 paquet installé. Fichiers enregistrés dans :"
        : `${count} paquets installés. Fichiers enregistrés dans :`,
    modalSupportText:
      "Projet développé indépendamment. Soutenir le café et les serveurs :",
    modalClose: "Fermer",

    byteUnits: ["o", "Ko", "Mo", "Go", "To"],
    speedMbUnit: "Mo/s",
    speedKbUnit: "Ko/s",
    hourShort: "h",
    minShort: "min",
  },

  es: {
    brandSub: "Instalador de ports para Wii U",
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
    installed: "Instalado",
    addToQueue: "Añadir a la cola",
    installNow: "Instalar",
    installNowHint: "Descargar e instalar este paquete ahora",

    targetPanelTitle: "Destino de instalación",
    refreshDrives: "Actualizar",
    refreshDrivesHint: "Actualizar tarjetas SD conectadas",
    tabSdAuto: "Tarjeta SD (Auto)",
    emptyDrivesTitleTauri: "No se detectó ninguna tarjeta SD",
    emptyDrivesTitleBrowser: "Escribir en SD requiere la app de escritorio",
    emptyDrivesSubTauri:
      "Inserta una tarjeta SD de Wii U (FAT32) y pulsa Actualizar, o elige una carpeta manualmente.",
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
    customAppsExplain:
      "Los archivos Aroma (.wuhb) se copiarán directamente a la carpeta elegida (normalmente sd:/wiiu/apps/).",
    customInstallExplain:
      "Los archivos WUP Installer (.zip) se extraerán en una subcarpeta del juego dentro de la carpeta elegida (normalmente sd:/install/).",
    changeFolder: "Cambiar carpeta…",
    chooseFolder: "Elegir carpeta…",
    pickAppsDialogTitle: "Elige la carpeta wiiu/apps para .wuhb (Aroma)",
    pickInstallDialogTitle: "Elige la carpeta install para WUP Installer GX2",
    openInFileManager: "Abrir en el gestor de archivos",
    folderNotSelected: "Aún no se eligió carpeta",

    queuePanelTitle: "Cola de instalación",
    clearQueue: "Vaciar",
    emptyQueuePrefix: "Elige un paquete en la biblioteca y pulsa ",
    emptyQueueAction: "«Añadir a la cola»",
    removeFromQueueAria: (title) => `Quitar ${title} de la cola`,
    totalSize: "Tamaño total",
    freeOnSd: "Libre en SD",
    insufficientSpaceAlert:
      "No hay suficiente espacio libre en la tarjeta SD seleccionada.",
    tightSpaceAlert:
      "Espacio justo: extraer WUP requiere un pequeño margen libre en la SD.",
    warnWupInApps:
      "La cola incluye un paquete WUP: normalmente va en la carpeta install/",
    warnWuhbInInstall:
      "La cola incluye un .wuhb: para Aroma normalmente va en wiiu/apps/",

    phaseConnecting: "Preparando descarga…",
    phaseDownloadingStreams: (n) => `Descargando · ${n} flujos`,
    phaseDownloadingSingle: "Descargando archivo",
    phaseExtracting: "Extrayendo WUP en SD",
    phaseCopying: "Copiando .wuhb a SD",
    phaseVerifying: "Verificando archivos",
    phaseDone: "Listo",
    phaseCancelled: "Cancelado",
    phaseError: "Error de instalación",
    phaseProcessing: "Procesando…",
    filesProgress: (cur, tot) => `${cur}/${tot} arch.`,
    statusDone: "Listo",
    openFolder: "Abrir carpeta",
    safeEjectSd: "Expulsar SD con seguridad",
    cancelInstall: "Cancelar instalación",
    installToSd: "Descargar e instalar en SD",
    installToFolder: "Descargar en la carpeta elegida",

    backToLauncherPage: "Volver a la página del launcher",
    supportLabel: "Apoyar el proyecto",

    toastDrivesFailed: "No se pudo obtener la lista de unidades",
    toastOpenFolderDesktopOnly: (path) =>
      `Abrir «${path}» está disponible en la aplicación de escritorio`,
    toastOpenFolderFailed: (err) => `No se pudo abrir la carpeta: ${err}`,
    toastFolderPickerDesktopOnly:
      "El selector de carpetas está disponible en Parhelio Launcher de escritorio",
    toastFolderSelected: "Carpeta de destino seleccionada",
    toastFolderPickerFailed: (err) => `Error al elegir carpeta: ${err}`,
    toastEjectDesktopOnly:
      "La expulsión segura está disponible en la app de escritorio",
    toastFinishBeforeEject: "Termina o cancela primero la instalación activa",
    toastEjected: (name) => `Unidad «${name}» expulsada con seguridad`,
    toastEjectFailed: (err) => `No se pudo expulsar la SD: ${err}`,
    toastInstallDesktopOnly:
      "La descarga multiflujo y escritura en SD funcionan en la app de escritorio",
    toastSelectTargetFirst:
      "Selecciona primero una tarjeta SD o carpeta de destino",
    toastInsufficientSpace: "No hay suficiente espacio libre en la tarjeta SD",
    toastAddedBrowserOnly:
      "Añadido a la cola. Las descargas reales funcionan en la app de escritorio.",
    toastAddedSelectTarget:
      "Añadido a la cola — elige una tarjeta SD o carpeta",
    toastExternalLinkFailed: "No se pudo abrir el enlace en el navegador",
    toastInstallCancelled: "Instalación cancelada",
    toastInstallError: "Error al instalar el paquete",
    summaryCancelled: "Descarga cancelada",
    summaryDoneSingle: "Juego instalado y listo para Wii U",
    summaryDoneMulti: (count) =>
      `${count} paquetes instalados — listos para Wii U`,
    closeNotificationAria: "Cerrar notificación",

    modalTitle: "Descargas finalizadas",
    modalSummary: (count) =>
      count === 1
        ? "1 paquete instalado. Archivos guardados en:"
        : `${count} paquetes instalados. Archivos guardados en:`,
    modalSupportText:
      "Proyecto desarrollado de forma independiente. Apoyar café y servidores:",
    modalClose: "Cerrar",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "h",
    minShort: "m",
  },

  ja: {
    brandSub: "Wii U ポートインストーラー",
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
    installed: "インストール済み",
    addToQueue: "キューに追加",
    installNow: "インストール",
    installNowHint: "このパッケージを今すぐダウンロードしてインストール",

    targetPanelTitle: "インストール先",
    refreshDrives: "更新",
    refreshDrivesHint: "接続中のSDカード一覧を更新",
    tabSdAuto: "SDカード (自動)",
    emptyDrivesTitleTauri: "SDカードが見つかりません",
    emptyDrivesTitleBrowser: "SD書き込みはデスクトップ版で利用可能",
    emptyDrivesSubTauri:
      "Wii U用SDカード (FAT32) を挿入して「更新」を押すか、フォルダを手動で選択してください。",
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
    customAppsExplain:
      "Aroma (.wuhb) ファイルは選択したフォルダへ直接コピーされます（通常は sd:/wiiu/apps/）。",
    customInstallExplain:
      "WUP Installer (.zip) は選択したフォルダ内のゲーム別サブフォルダへ展開されます（通常は sd:/install/）。",
    changeFolder: "フォルダを変更…",
    chooseFolder: "フォルダを選択…",
    pickAppsDialogTitle: ".wuhb (Aroma) 用の wiiu/apps フォルダを選択",
    pickInstallDialogTitle: "WUP Installer GX2 用の install フォルダを選択",
    openInFileManager: "ファイルマネージャーで開く",
    folderNotSelected: "フォルダが未選択です",

    queuePanelTitle: "インストールキュー",
    clearQueue: "クリア",
    emptyQueuePrefix: "ライブラリからパッケージを選び、",
    emptyQueueAction: "「キューに追加」を押してください",
    removeFromQueueAria: (title) => `${title} をキューから削除`,
    totalSize: "合計サイズ",
    freeOnSd: "SD空き容量",
    insufficientSpaceAlert:
      "選択したSDカードの空き容量が不足しています。",
    tightSpaceAlert:
      "空き容量がわずかです：WUPの展開には少し余裕が必要です。",
    warnWupInApps:
      "キューにWUPパッケージがあります：通常は install/ フォルダが必要です",
    warnWuhbInInstall:
      "キューに .wuhb があります：Aromaでは通常 wiiu/apps/ に配置します",

    phaseConnecting: "ダウンロード準備中…",
    phaseDownloadingStreams: (n) => `ダウンロード中 · ${n}並列`,
    phaseDownloadingSingle: "ダウンロード中",
    phaseExtracting: "WUPをSDへ展開中",
    phaseCopying: ".wuhbをSDへコピー中",
    phaseVerifying: "整合性を確認中",
    phaseDone: "完了",
    phaseCancelled: "キャンセル",
    phaseError: "インストールエラー",
    phaseProcessing: "処理中…",
    filesProgress: (cur, tot) => `${cur}/${tot} 件`,
    statusDone: "完了",
    openFolder: "フォルダを開く",
    safeEjectSd: "SDを安全に取り出す",
    cancelInstall: "インストールを中止",
    installToSd: "ダウンロードしてSDへインストール",
    installToFolder: "選択したフォルダへダウンロード",

    backToLauncherPage: "ランチャーページへ戻る",
    supportLabel: "プロジェクトを支援",

    toastDrivesFailed: "ドライブ一覧の取得に失敗しました",
    toastOpenFolderDesktopOnly: (path) =>
      `「${path}」を開く機能はデスクトップ版で利用できます`,
    toastOpenFolderFailed: (err) => `フォルダを開けませんでした: ${err}`,
    toastFolderPickerDesktopOnly:
      "フォルダ選択はデスクトップ版 Parhelio Launcher で利用できます",
    toastFolderSelected: "保存先フォルダを選択しました",
    toastFolderPickerFailed: (err) => `フォルダ選択エラー: ${err}`,
    toastEjectDesktopOnly: "安全な取り外しはデスクトップ版で利用できます",
    toastFinishBeforeEject: "進行中のインストールを完了または中止してください",
    toastEjected: (name) => `「${name}」を安全に取り外しました`,
    toastEjectFailed: (err) => `SDの取り外しに失敗しました: ${err}`,
    toastInstallDesktopOnly:
      "並列ダウンロードとSD書き込みはデスクトップ版で動作します",
    toastSelectTargetFirst: "先にSDカードまたは保存先フォルダを選択してください",
    toastInsufficientSpace: "選択したSDカードの空き容量が不足しています",
    toastAddedBrowserOnly:
      "キューに追加しました。実際のダウンロードとSD書き込みはデスクトップ版で行えます。",
    toastAddedSelectTarget:
      "キューに追加しました — SDカードまたはフォルダを選択してください",
    toastExternalLinkFailed: "ブラウザでリンクを開けませんでした",
    toastInstallCancelled: "インストールを中止しました",
    toastInstallError: "パッケージのインストールに失敗しました",
    summaryCancelled: "ダウンロードを中止しました",
    summaryDoneSingle: "インストール完了 — Wii Uで起動できます",
    summaryDoneMulti: (count) =>
      `${count}件のパッケージをインストールしました — Wii Uで起動できます`,
    closeNotificationAria: "通知を閉じる",

    modalTitle: "ダウンロード完了",
    modalSummary: (count) =>
      count === 1
        ? "1件のパッケージをインストールしました。保存先:"
        : `${count}件のパッケージをインストールしました。保存先:`,
    modalSupportText:
      "本プロジェクトは個人で開発・運営しています。コーヒー代・サーバー代の支援:",
    modalClose: "閉じる",

    byteUnits: ["B", "KB", "MB", "GB", "TB"],
    speedMbUnit: "MB/s",
    speedKbUnit: "KB/s",
    hourShort: "時間",
    minShort: "分",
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
