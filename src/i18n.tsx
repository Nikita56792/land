import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { GamePort, MacApp } from "./data/catalog";
import { appNotes, noteTitles, portNotes } from "./data/copy";
import {
  formatDate as formatEditorialDate,
  stories,
  type PortUpdate,
} from "./data/editorial";
import {
  APP_TRANSLATIONS,
  PORT_TRANSLATIONS,
  type NonRuLocale,
} from "./data/translations-ports";
import { ARTICLE_TRANSLATIONS } from "./data/translations-articles";

export type Locale = "ru" | NonRuLocale;

export const LOCALE_OPTIONS: {
  code: Locale;
  shortLabel: string;
  nativeName: string;
}[] = [
  { code: "ru", shortLabel: "RU", nativeName: "Русский" },
  { code: "en", shortLabel: "EN", nativeName: "English" },
  { code: "de", shortLabel: "DE", nativeName: "Deutsch" },
  { code: "fr", shortLabel: "FR", nativeName: "Français" },
  { code: "es", shortLabel: "ES", nativeName: "Español" },
  { code: "ja", shortLabel: "JA", nativeName: "日本語" },
];

const STORAGE_KEY = "parhelio-lang";
const VALID_LOCALES = new Set<string>(LOCALE_OPTIONS.map((o) => o.code));

function isLocale(value: string | null): value is Locale {
  return value !== null && VALID_LOCALES.has(value);
}

function detectInitialLocale(): Locale {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isLocale(saved)) return saved;
  } catch {
    // Ignore storage access errors in restricted browsing contexts.
  }

  const langs =
    typeof navigator !== "undefined"
      ? navigator.languages && navigator.languages.length
        ? navigator.languages
        : navigator.language
          ? [navigator.language]
          : []
      : [];

  for (const raw of langs) {
    const base = raw.toLowerCase().split("-")[0];
    if (base === "ru" || base === "be" || base === "kk" || base === "uk") {
      return "ru";
    }
    if (base === "de") return "de";
    if (base === "fr") return "fr";
    if (base === "es") return "es";
    if (base === "ja") return "ja";
    if (base === "en") return "en";
  }
  return "en";
}

export interface UiStrings {
  skipToContent: string;
  navAria: string;
  navGames: string;
  navApps: string;
  navUpdates: string;
  docs: string;
  launcher: string;
  languageLabel: string;
  supportLabel: string;
  emailCopied: string;
  openInMail: string;
  mailAppLabel: string;
  titleHome: string;
  titleGames: string;
  titleApps: string;
  titleUpdates: string;
  titleLauncher: string;
  notFoundTitle: string;
  backHome: string;
  featuredAction: string;
  featuredSceneAlt: string;
  featuredProjects: string;
  featuredAppAction: string;
  portsHeading: string;
  portStatusAria: string;
  filterAll: string;
  filterAvailable: string;
  filterWip: string;
  statusAvailable: string;
  statusWip: string;
  appsHeading: string;
  journalHeading: string;
  allEntries: string;
  filesHeading: string;
  fileUnavailable: string;
  buildLabel: string;
  portStatusHeading: string;
  portWipNotice: string;
  portDocsLink: string;
  dualScreenHeading: string;
  tvHeading: string;
  gamepadHeading: string;
  aboutBuildHeading: string;
  faqHeading: string;
  documentationLink: string;
  sourceCodeLink: string;
  featuresHeading: string;
  measuresHeading: string;
  issuesHeading: string;
  planHeading: string;
  portDisclaimer: string;
  interfaceHeading: string;
  closeLabel: string;
  buildChangesSummary: string;
  portPageLink: string;
  launcherLead: string;
  launcherVersionHeading: string;
  portLauncherLink: string;
  builderHeading: string;
  builderHint: string;
  buildersRepoLink: string;
  launcherRepoLink: string;
  standaloneBuildersHeading: string;
  standaloneBuildersLead: string;
  checksumsPendingNote: string;
  installGuideLink: string;
  mediaSectionAria: string;
  inGameHeading: string;
  gameplayVideoAria: (title: string) => string;
  gameplayVideoCaption: string;
  selectFrameAria: string;
  showVideoAria: string;
  videoLabel: string;
  gameplayYoutubeTitle: string;
  openOnYoutube: string;
  playYoutubeAria: (title: string) => string;
}

const UI_STRINGS: Record<Locale, UiStrings> = {
  ru: {
    skipToContent: "К содержимому",
    navAria: "Разделы",
    navGames: "Порты Wii U",
    navApps: "Приложения Mac",
    navUpdates: "Журнал",
    docs: "Документация",
    launcher: "Лаунчер",
    languageLabel: "Язык",
    supportLabel: "На кофе и нейросети",
    emailCopied: "Скопировано",
    openInMail: "Открыть в почте",
    mailAppLabel: "Почтовое приложение",
    titleHome: "Порты для Wii U и приложения для Mac",
    titleGames: "Каталог портов",
    titleApps: "Приложения для Mac",
    titleUpdates: "Журнал разработки",
    titleLauncher: "Лаунчер",
    notFoundTitle: "Страница не найдена",
    backHome: "На главную",
    featuredAction: "Открыть страницу порта",
    featuredProjects: "Подборка проектов",
    featuredAppAction: "Открыть страницу приложения",
    featuredSceneAlt: "Игроки Minecraft на берегу реки между лесом и горами",
    portsHeading: "Каталог портов",
    portStatusAria: "Статус порта",
    filterAll: "Все",
    filterAvailable: "Доступны",
    filterWip: "В разработке",
    statusAvailable: "Доступен",
    statusWip: "В разработке",
    appsHeading: "Приложения для Mac",
    journalHeading: "Журнал разработки",
    allEntries: "Все записи",
    filesHeading: "Файлы",
    fileUnavailable:
      "Файл временно недоступен. Попробуйте скачать его позже.",
    buildLabel: "Сборка",
    portStatusHeading: "Статус порта",
    portWipNotice: "В разработке. Публичной сборки пока нет.",
    portDocsLink: "Документация порта",
    dualScreenHeading: "Два экрана Wii U",
    tvHeading: "Телевизор",
    gamepadHeading: "GamePad",
    aboutBuildHeading: "О сборке",
    faqHeading: "Вопросы об игре",
    documentationLink: "Документация",
    sourceCodeLink: "Исходный код",
    featuresHeading: "Возможности",
    measuresHeading: "Результаты измерений",
    issuesHeading: "Известные проблемы",
    planHeading: "Планы",
    portDisclaimer:
      "Независимый проект, не связанный с Nintendo и правообладателями оригинальных игр.",
    interfaceHeading: "Интерфейс",
    closeLabel: "Закрыть",
    buildChangesSummary: "Изменения в сборке",
    portPageLink: "Страница порта",
    launcherLead:
      "Собирайте порты Wii U локально из ваших легальных копий игр (BYOA) и записывайте их на SD-карту или в выбранную папку, включая расшифровку WUP для Cemu. Готовые файлы игр не распространяются.",
    launcherVersionHeading: "Parhelio Launcher 1.5.2",
    portLauncherLink: "Parhelio Launcher 1.5.2 (все игры в одном приложении)",
    builderHeading: "Автономный сборщик 1.5.2",
    builderHint:
      "Собирает порт локально из вашей легальной копии игры. Готовые WUP/WUHB-архивы не распространяются.",
    buildersRepoLink: "Репозиторий сборщиков (parhelio-builders)",
    launcherRepoLink: "Исходный код лаунчера (parhelio-launcher)",
    standaloneBuildersHeading: "Автономные сборщики по играм (1.5.2)",
    standaloneBuildersLead:
      "Если нужен только один порт, скачайте отдельный сборщик для конкретной игры. Каждый инструмент работает локально поверх вашей собственной копии игры.",
    checksumsPendingNote:
      "Контрольные суммы SHA-256 публикуются в SHA256SUMS.txt вместе с релизами v1.5.2 на GitHub.",
    installGuideLink: "Инструкция по установке",
    mediaSectionAria: "Снимки и видео",
    inGameHeading: "В игре",
    gameplayVideoAria: (title) => `Игровой процесс ${title}`,
    gameplayVideoCaption: "Видео игрового процесса",
    selectFrameAria: "Выбрать кадр",
    showVideoAria: "Показать видео",
    videoLabel: "Видео",
    gameplayYoutubeTitle: "Геймплей на Wii U",
    openOnYoutube: "Открыть на YouTube",
    playYoutubeAria: (title) => `Воспроизвести геймплей ${title} на YouTube`,
  },
  en: {
    skipToContent: "Skip to content",
    navAria: "Sections",
    navGames: "Wii U Ports",
    navApps: "Mac Apps",
    navUpdates: "Journal",
    docs: "Docs",
    launcher: "Launcher",
    languageLabel: "Language",
    supportLabel: "Support",
    emailCopied: "Copied",
    openInMail: "Open in mail",
    mailAppLabel: "Mail app",
    titleHome: "Wii U ports and Mac apps",
    titleGames: "Port catalog",
    titleApps: "Mac apps",
    titleUpdates: "Development journal",
    titleLauncher: "Launcher",
    notFoundTitle: "Page not found",
    backHome: "Back to home",
    featuredAction: "Open port page",
    featuredProjects: "Featured projects",
    featuredAppAction: "View app",
    featuredSceneAlt: "Minecraft players by a river between forest and mountains",
    portsHeading: "Port catalog",
    portStatusAria: "Port status",
    filterAll: "All",
    filterAvailable: "Available",
    filterWip: "In development",
    statusAvailable: "Available",
    statusWip: "In development",
    appsHeading: "Mac apps",
    journalHeading: "Development journal",
    allEntries: "All entries",
    filesHeading: "Files",
    fileUnavailable:
      "File is temporarily unavailable. Please try downloading later.",
    buildLabel: "Build",
    portStatusHeading: "Port status",
    portWipNotice: "In development. No public build yet.",
    portDocsLink: "Port documentation",
    dualScreenHeading: "Wii U dual screens",
    tvHeading: "TV",
    gamepadHeading: "GamePad",
    aboutBuildHeading: "Build details",
    faqHeading: "Questions",
    documentationLink: "Documentation",
    sourceCodeLink: "Source code",
    featuresHeading: "Specifications",
    measuresHeading: "Benchmark results",
    issuesHeading: "Known issues",
    planHeading: "Planned changes",
    portDisclaimer:
      "Independent project not affiliated with Nintendo or the original game publishers.",
    interfaceHeading: "Interface",
    closeLabel: "Close",
    buildChangesSummary: "Build changelog",
    portPageLink: "Port page",
    launcherLead:
      "Build Wii U ports locally from your own legally owned game copies (BYOA) and write them cleanly to your SD card or a chosen folder (including WUP decryption for Cemu). Prebuilt game archives are not distributed.",
    launcherVersionHeading: "Parhelio Launcher 1.5.2",
    portLauncherLink: "Parhelio Launcher 1.5.2 (all games in one app)",
    builderHeading: "Standalone Builder 1.5.2",
    builderHint:
      "Builds this port locally from your own legally owned copy of the game. No prebuilt WUP/WUHB archives are hosted here.",
    buildersRepoLink: "Standalone builders repo (parhelio-builders)",
    launcherRepoLink: "Launcher source code (parhelio-launcher)",
    standaloneBuildersHeading: "Individual Standalone Builders (1.5.2)",
    standaloneBuildersLead:
      "Only need one port? Download the dedicated builder for that game. Every builder compiles the Wii U package locally from your own legally owned game copy.",
    checksumsPendingNote:
      "SHA-256 checksums are published in SHA256SUMS.txt alongside the v1.5.2 GitHub Releases.",
    installGuideLink: "Installation guide",
    mediaSectionAria: "Screenshots and video",
    inGameHeading: "In-game",
    gameplayVideoAria: (title) => `${title} gameplay video`,
    gameplayVideoCaption: "Gameplay video",
    selectFrameAria: "Select frame",
    showVideoAria: "Show video",
    videoLabel: "Video",
    gameplayYoutubeTitle: "Wii U Gameplay",
    openOnYoutube: "Open on YouTube",
    playYoutubeAria: (title) => `Play ${title} Wii U gameplay on YouTube`,
  },
  de: {
    skipToContent: "Zum Inhalt springen",
    navAria: "Bereiche",
    navGames: "Wii U-Ports",
    navApps: "Mac-Apps",
    navUpdates: "Journal",
    docs: "Doku",
    launcher: "Launcher",
    languageLabel: "Sprache",
    supportLabel: "Unterstützen",
    emailCopied: "Kopiert",
    openInMail: "Im Mailprogramm öffnen",
    mailAppLabel: "Mail-App",
    titleHome: "Wii U-Ports und Mac-Apps",
    titleGames: "Port-Katalog",
    titleApps: "Mac-Apps",
    titleUpdates: "Entwicklungsjournal",
    titleLauncher: "Launcher",
    notFoundTitle: "Seite nicht gefunden",
    backHome: "Zur Startseite",
    featuredAction: "Port-Seite öffnen",
    featuredProjects: "Ausgewählte Projekte",
    featuredAppAction: "Zur App",
    featuredSceneAlt: "Minecraft-Spieler am Fluss zwischen Wald und Bergen",
    portsHeading: "Port-Katalog",
    portStatusAria: "Port-Status",
    filterAll: "Alle",
    filterAvailable: "Verfügbar",
    filterWip: "In Entwicklung",
    statusAvailable: "Verfügbar",
    statusWip: "In Entwicklung",
    appsHeading: "Mac-Apps",
    journalHeading: "Entwicklungsjournal",
    allEntries: "Alle Einträge",
    filesHeading: "Dateien",
    fileUnavailable:
      "Datei vorübergehend nicht verfügbar. Bitte später erneut versuchen.",
    buildLabel: "Build",
    portStatusHeading: "Port-Status",
    portWipNotice: "In Entwicklung. Noch kein öffentlicher Build.",
    portDocsLink: "Port-Dokumentation",
    dualScreenHeading: "Zwei Bildschirme der Wii U",
    tvHeading: "Fernseher",
    gamepadHeading: "GamePad",
    aboutBuildHeading: "Über den Build",
    faqHeading: "Fragen zum Spiel",
    documentationLink: "Dokumentation",
    sourceCodeLink: "Quellcode",
    featuresHeading: "Funktionen",
    measuresHeading: "Messergebnisse",
    issuesHeading: "Bekannte Probleme",
    planHeading: "Geplante Änderungen",
    portDisclaimer:
      "Unabhängiges Projekt ohne Verbindung zu Nintendo oder den ursprünglichen Rechteinhabern.",
    interfaceHeading: "Oberfläche",
    closeLabel: "Schließen",
    buildChangesSummary: "Änderungen im Build",
    portPageLink: "Port-Seite",
    launcherLead:
      "Erstelle Wii-U-Ports lokal aus deinen eigenen legal erworbenen Spielkopien (BYOA) und schreibe sie sauber auf die SD-Karte oder in einen gewählten Ordner (inkl. WUP-Entschlüsselung für Cemu). Vorgefertigte Spielarchive werden nicht bereitgestellt.",
    launcherVersionHeading: "Parhelio Launcher 1.5.2",
    portLauncherLink: "Parhelio Launcher 1.5.2 (alle Spiele in einer App)",
    builderHeading: "Eigenständiger Builder 1.5.2",
    builderHint:
      "Erstellt diesen Port lokal aus deiner eigenen legalen Spielkopie. Vorgefertigte WUP-/WUHB-Archive werden nicht angeboten.",
    buildersRepoLink: "Builder-Repository (parhelio-builders)",
    launcherRepoLink: "Launcher-Quellcode (parhelio-launcher)",
    standaloneBuildersHeading: "Einzelne Standalone-Builder (1.5.2)",
    standaloneBuildersLead:
      "Du brauchst nur einen einzelnen Port? Lade den jeweiligen Standalone-Builder herunter. Jedes Tool erstellt das Wii-U-Paket lokal aus deiner eigenen Spielkopie.",
    checksumsPendingNote:
      "SHA-256-Prüfsummen werden in SHA256SUMS.txt zusammen mit den v1.5.2-Releases auf GitHub veröffentlicht.",
    installGuideLink: "Installationsanleitung",
    mediaSectionAria: "Screenshots und Video",
    inGameHeading: "Im Spiel",
    gameplayVideoAria: (title) => `Gameplay-Video zu ${title}`,
    gameplayVideoCaption: "Gameplay-Video",
    selectFrameAria: "Aufnahme auswählen",
    showVideoAria: "Video anzeigen",
    videoLabel: "Video",
    gameplayYoutubeTitle: "Gameplay auf Wii U",
    openOnYoutube: "Auf YouTube öffnen",
    playYoutubeAria: (title) => `${title}-Gameplay auf YouTube abspielen`,
  },
  fr: {
    skipToContent: "Aller au contenu",
    navAria: "Sections",
    navGames: "Ports Wii U",
    navApps: "Apps Mac",
    navUpdates: "Journal",
    docs: "Docs",
    launcher: "Lanceur",
    languageLabel: "Langue",
    supportLabel: "Soutenir",
    emailCopied: "Copié",
    openInMail: "Ouvrir dans la messagerie",
    mailAppLabel: "Application Mail",
    titleHome: "Portages Wii U et apps Mac",
    titleGames: "Catalogue des ports",
    titleApps: "Apps Mac",
    titleUpdates: "Journal de développement",
    titleLauncher: "Lanceur",
    notFoundTitle: "Page introuvable",
    backHome: "Retour à l'accueil",
    featuredAction: "Ouvrir la page du port",
    featuredProjects: "Projets à découvrir",
    featuredAppAction: "Voir l’application",
    featuredSceneAlt:
      "Joueurs de Minecraft au bord d'une rivière entre forêt et montagnes",
    portsHeading: "Catalogue des ports",
    portStatusAria: "Statut du port",
    filterAll: "Tous",
    filterAvailable: "Disponibles",
    filterWip: "En développement",
    statusAvailable: "Disponible",
    statusWip: "En développement",
    appsHeading: "Apps Mac",
    journalHeading: "Journal de développement",
    allEntries: "Tous les articles",
    filesHeading: "Fichiers",
    fileUnavailable:
      "Fichier temporairement indisponible. Réessayez plus tard.",
    buildLabel: "Build",
    portStatusHeading: "Statut du port",
    portWipNotice: "En développement. Aucune build publique pour le moment.",
    portDocsLink: "Documentation du port",
    dualScreenHeading: "Double écran Wii U",
    tvHeading: "Téléviseur",
    gamepadHeading: "GamePad",
    aboutBuildHeading: "À propos du build",
    faqHeading: "Questions",
    documentationLink: "Documentation",
    sourceCodeLink: "Code source",
    featuresHeading: "Spécifications",
    measuresHeading: "Résultats des mesures",
    issuesHeading: "Problèmes connus",
    planHeading: "Évolutions prévues",
    portDisclaimer:
      "Projet indépendant, non affilié à Nintendo ni aux ayants droit des jeux originaux.",
    interfaceHeading: "Interface",
    closeLabel: "Fermer",
    buildChangesSummary: "Journal des modifications",
    portPageLink: "Page du port",
    launcherLead:
      "Compilez les portages Wii U localement à partir de vos propres copies légales des jeux (BYOA) et installez-les sur la carte SD ou dans un dossier choisi (déchiffrement WUP pour Cemu inclus). Aucune archive de jeu précompilée n'est distribuée.",
    launcherVersionHeading: "Parhelio Launcher 1.5.2",
    portLauncherLink: "Parhelio Launcher 1.5.2 (tous les jeux dans une app)",
    builderHeading: "Compilateur autonome 1.5.2",
    builderHint:
      "Assemble ce portage localement à partir de votre propre copie légale du jeu. Aucune archive WUP/WUHB prête à l'emploi n'est distribuée.",
    buildersRepoLink: "Dépôt des compilateurs (parhelio-builders)",
    launcherRepoLink: "Code source du lanceur (parhelio-launcher)",
    standaloneBuildersHeading: "Compilateurs autonomes par jeu (1.5.2)",
    standaloneBuildersLead:
      "Vous n'avez besoin que d'un seul portage ? Téléchargez le compilateur dédié à ce jeu. Chaque outil génère le paquet Wii U localement depuis votre propre copie du jeu.",
    checksumsPendingNote:
      "Les sommes de contrôle SHA-256 sont publiées dans SHA256SUMS.txt avec les versions v1.5.2 sur GitHub.",
    installGuideLink: "Guide d'installation",
    mediaSectionAria: "Captures et vidéo",
    inGameHeading: "En jeu",
    gameplayVideoAria: (title) => `Vidéo de gameplay ${title}`,
    gameplayVideoCaption: "Vidéo de gameplay",
    selectFrameAria: "Choisir une image",
    showVideoAria: "Afficher la vidéo",
    videoLabel: "Vidéo",
    gameplayYoutubeTitle: "Gameplay sur Wii U",
    openOnYoutube: "Ouvrir sur YouTube",
    playYoutubeAria: (title) => `Lire le gameplay de ${title} sur YouTube`,
  },
  es: {
    skipToContent: "Ir al contenido",
    navAria: "Secciones",
    navGames: "Ports Wii U",
    navApps: "Apps Mac",
    navUpdates: "Diario",
    docs: "Docs",
    launcher: "Launcher",
    languageLabel: "Idioma",
    supportLabel: "Apoyar",
    emailCopied: "Copiado",
    openInMail: "Abrir en el correo",
    mailAppLabel: "App de correo",
    titleHome: "Ports para Wii U y apps para Mac",
    titleGames: "Catálogo de ports",
    titleApps: "Apps para Mac",
    titleUpdates: "Diario de desarrollo",
    titleLauncher: "Launcher",
    notFoundTitle: "Página no encontrada",
    backHome: "Volver al inicio",
    featuredAction: "Abrir página del port",
    featuredProjects: "Proyectos destacados",
    featuredAppAction: "Ver aplicación",
    featuredSceneAlt:
      "Jugadores de Minecraft junto a un río entre bosques y montañas",
    portsHeading: "Catálogo de ports",
    portStatusAria: "Estado del port",
    filterAll: "Todos",
    filterAvailable: "Disponibles",
    filterWip: "En desarrollo",
    statusAvailable: "Disponible",
    statusWip: "En desarrollo",
    appsHeading: "Apps para Mac",
    journalHeading: "Diario de desarrollo",
    allEntries: "Todas las entradas",
    filesHeading: "Archivos",
    fileUnavailable:
      "El archivo no está disponible temporalmente. Inténtalo más tarde.",
    buildLabel: "Compilación",
    portStatusHeading: "Estado del port",
    portWipNotice: "En desarrollo. Aún no hay compilación pública.",
    portDocsLink: "Documentación del port",
    dualScreenHeading: "Doble pantalla de Wii U",
    tvHeading: "Televisor",
    gamepadHeading: "GamePad",
    aboutBuildHeading: "Sobre la compilación",
    faqHeading: "Preguntas",
    documentationLink: "Documentación",
    sourceCodeLink: "Código fuente",
    featuresHeading: "Especificaciones",
    measuresHeading: "Resultados de las pruebas",
    issuesHeading: "Problemas conocidos",
    planHeading: "Próximos cambios",
    portDisclaimer:
      "Proyecto independiente sin relación con Nintendo ni con los titulares de los juegos originales.",
    interfaceHeading: "Interfaz",
    closeLabel: "Cerrar",
    buildChangesSummary: "Cambios en la compilación",
    portPageLink: "Página del port",
    launcherLead:
      "Compila los ports de Wii U localmente a partir de tus propias copias legales de los juegos (BYOA) y colócalos en la tarjeta SD o en la carpeta elegida (incluido descifrado WUP para Cemu). No se distribuyen archivos de juegos ya compilados.",
    launcherVersionHeading: "Parhelio Launcher 1.5.2",
    portLauncherLink: "Parhelio Launcher 1.5.2 (todos los juegos en una app)",
    builderHeading: "Compilador independiente 1.5.2",
    builderHint:
      "Genera este port localmente desde tu propia copia legal del juego. No se distribuyen archivos WUP/WUHB precompilados.",
    buildersRepoLink: "Repositorio de compiladores (parhelio-builders)",
    launcherRepoLink: "Código fuente del launcher (parhelio-launcher)",
    standaloneBuildersHeading: "Compiladores independientes por juego (1.5.2)",
    standaloneBuildersLead:
      "¿Solo necesitas un port? Descarga el compilador independiente de ese juego. Cada herramienta genera el paquete de Wii U localmente a partir de tu propia copia del juego.",
    checksumsPendingNote:
      "Las sumas de verificación SHA-256 se publican en SHA256SUMS.txt junto con las versiones v1.5.2 en GitHub.",
    installGuideLink: "Guía de instalación",
    mediaSectionAria: "Capturas y vídeo",
    inGameHeading: "En juego",
    gameplayVideoAria: (title) => `Vídeo de juego de ${title}`,
    gameplayVideoCaption: "Vídeo de juego",
    selectFrameAria: "Seleccionar captura",
    showVideoAria: "Mostrar vídeo",
    videoLabel: "Vídeo",
    gameplayYoutubeTitle: "Gameplay en Wii U",
    openOnYoutube: "Abrir en YouTube",
    playYoutubeAria: (title) => `Reproducir gameplay de ${title} en YouTube`,
  },
  ja: {
    skipToContent: "本文へスキップ",
    navAria: "セクション",
    navGames: "Wii U ポート",
    navApps: "Mac アプリ",
    navUpdates: "開発日誌",
    docs: "ドキュメント",
    launcher: "ランチャー",
    languageLabel: "言語",
    supportLabel: "支援する",
    emailCopied: "コピーしました",
    openInMail: "メールで開く",
    mailAppLabel: "メールアプリ",
    titleHome: "Wii U ポートと Mac アプリ",
    titleGames: "ポート一覧",
    titleApps: "Mac アプリ",
    titleUpdates: "開発日誌",
    titleLauncher: "ランチャー",
    notFoundTitle: "ページが見つかりません",
    backHome: "ホームへ戻る",
    featuredAction: "ポートページを開く",
    featuredProjects: "注目のプロジェクト",
    featuredAppAction: "アプリの詳細を見る",
    featuredSceneAlt: "森と山に囲まれた川辺の Minecraft プレイヤー",
    portsHeading: "ポート一覧",
    portStatusAria: "ポートの状態",
    filterAll: "すべて",
    filterAvailable: "公開中",
    filterWip: "開発中",
    statusAvailable: "公開中",
    statusWip: "開発中",
    appsHeading: "Mac アプリ",
    journalHeading: "開発日誌",
    allEntries: "すべての記事",
    filesHeading: "ファイル",
    fileUnavailable:
      "ファイルは一時的に利用できません。しばらくしてから再度お試しください。",
    buildLabel: "ビルド",
    portStatusHeading: "開発状況",
    portWipNotice: "開発中です。公開ビルドはまだありません。",
    portDocsLink: "ポートのドキュメント",
    dualScreenHeading: "Wii U の2画面構成",
    tvHeading: "テレビ",
    gamepadHeading: "GamePad",
    aboutBuildHeading: "ビルド情報",
    faqHeading: "よくある質問",
    documentationLink: "ドキュメント",
    sourceCodeLink: "ソースコード",
    featuresHeading: "主な仕様",
    measuresHeading: "測定結果",
    issuesHeading: "既知の問題",
    planHeading: "今後の予定",
    portDisclaimer:
      "本プロジェクトは任天堂および原作権利者とは無関係の独立したプロジェクトです。",
    interfaceHeading: "インターフェース",
    closeLabel: "閉じる",
    buildChangesSummary: "ビルドの変更点",
    portPageLink: "ポートページ",
    launcherLead:
      "ご自身で所有する正規のゲームデータ（BYOA）から Wii U ポートをローカルでビルドし、SD カードや指定フォルダへ配置します（Cemu 向け WUP 復号にも対応）。ビルド済みゲームファイルは配布していません。",
    launcherVersionHeading: "Parhelio Launcher 1.5.2",
    portLauncherLink: "Parhelio Launcher 1.5.2（全タイトル対応の統合アプリ）",
    builderHeading: "スタンドアロンビルダー 1.5.2",
    builderHint:
      "お持ちの正規ゲームデータからこのポートをローカルで構築します。ビルド済み WUP / WUHB ファイルの直接配布は行っていません。",
    buildersRepoLink: "ビルダーリポジトリ（parhelio-builders）",
    launcherRepoLink: "ランチャーのソースコード（parhelio-launcher）",
    standaloneBuildersHeading: "タイトル別スタンドアロンビルダー（1.5.2）",
    standaloneBuildersLead:
      "特定の 1 タイトルだけが必要な場合は、対応する個別ビルダーをご利用ください。いずれも所有する正規コピーから Wii U パッケージをローカル生成します。",
    checksumsPendingNote:
      "SHA-256 チェックサムは GitHub Releases の v1.5.2 に同梱される SHA256SUMS.txt で公開されます。",
    installGuideLink: "インストール手順",
    mediaSectionAria: "スクリーンショットと動画",
    inGameHeading: "ゲーム画面",
    gameplayVideoAria: (title) => `${title} のゲームプレイ動画`,
    gameplayVideoCaption: "ゲームプレイ動画",
    selectFrameAria: "フレームを選択",
    showVideoAria: "動画を表示",
    videoLabel: "動画",
    gameplayYoutubeTitle: "Wii U ゲームプレイ",
    openOnYoutube: "YouTube で開く",
    playYoutubeAria: (title) => `${title} のゲームプレイを YouTube で再生`,
  },
};

export interface I18nContextValue {
  locale: Locale;
  setLocale: (next: Locale) => void;
  t: UiStrings;
  formatDate: (date: string) => string;
  formatSize: (sizeLabel: string) => string;
  docsUrl: (path?: string) => string;
  portNote: (slug: string) => string;
  portDetail: (game: GamePort) => {
    note: string;
    players: string;
    genre: string;
    tvRole: string;
    gamepadRole: string;
    notice?: string;
    issues?: string[];
    plan?: string;
    telemetry: { label: string; value: string }[];
    gallery: { src: string; caption: string }[];
    faq: { q: string; a: string }[];
    developerCredit: string;
  };
  appNote: (id: string) => string;
  appDetail: (app: MacApp) => {
    note: string;
    measurementNote?: string;
    specs: { label: string; value: string }[];
    screenshots: { src: string; caption: string }[];
  };
  articleTitle: (slug: string) => string;
  articleContent: (note: PortUpdate) => {
    title: string;
    intro: string;
    sections: { heading: string; body: string }[];
    changelog?: string[];
  };
}

const I18nContext = createContext<I18nContextValue | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(detectInitialLocale);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const setLocale = (next: Locale) => {
    setLocaleState(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Ignore storage write failures.
    }
  };

  const value = useMemo<I18nContextValue>(() => {
    const t = UI_STRINGS[locale];
    const formatSize = (sizeLabel: string) =>
      locale === "ru"
        ? sizeLabel
        : sizeLabel
            .replace(/ГБ/g, "GB")
            .replace(/МБ/g, "MB")
            .replace(/КБ/g, "KB");
    const docsUrl = (path = "") =>
      (locale === "ru" ? "./docs/" : "./docs/en/") + path.replace(/^\/+/, "");

    const portNote = (slug: string) => {
      if (locale === "ru") return portNotes[slug] ?? "";
      return PORT_TRANSLATIONS[locale][slug]?.note ?? portNotes[slug] ?? "";
    };

    const portDetail = (game: GamePort) => {
      const story = stories[game.slug];
      if (locale === "ru") {
        return {
          note: portNotes[game.slug] ?? "",
          players: story.players,
          genre: story.genre,
          tvRole: game.tvRole,
          gamepadRole: game.gamepadRole,
          notice: game.notice,
          issues: game.issues,
          plan: game.plan,
          telemetry: game.telemetry,
          gallery: story.gallery,
          faq: story.faq,
          developerCredit: story.developerCredit,
        };
      }
      const tr = PORT_TRANSLATIONS[locale][game.slug];
      return {
        note: tr?.note ?? portNotes[game.slug] ?? "",
        players: tr?.players ?? story.players,
        genre: tr?.genre ?? story.genre,
        tvRole: tr?.tvRole ?? game.tvRole,
        gamepadRole: tr?.gamepadRole ?? game.gamepadRole,
        notice: tr?.notice ?? game.notice,
        issues: tr?.issues,
        plan: tr?.plan,
        telemetry: tr?.telemetry ?? game.telemetry,
        gallery: story.gallery.map((shot, idx) => ({
          src: shot.src,
          caption: tr?.galleryCaptions[idx] ?? shot.caption,
        })),
        faq: tr?.faq ?? story.faq,
        developerCredit: tr?.developerCredit ?? story.developerCredit,
      };
    };

    const appNote = (id: string) => {
      if (locale === "ru") return appNotes[id] ?? "";
      return APP_TRANSLATIONS[locale][id]?.note ?? appNotes[id] ?? "";
    };

    const appDetail = (app: MacApp) => {
      const baseShots = app.screenshots ?? [];
      if (locale === "ru") {
        return {
          note: appNotes[app.id] ?? "",
          measurementNote: app.measurementNote,
          specs: app.specs,
          screenshots: baseShots,
        };
      }
      const tr = APP_TRANSLATIONS[locale][app.id];
      return {
        note: tr?.note ?? appNotes[app.id] ?? "",
        measurementNote: tr?.measurementNote,
        specs: tr?.specs ?? app.specs,
        screenshots: baseShots.map((shot, idx) => ({
          src: shot.src,
          caption: tr?.screenshotCaptions?.[idx] ?? shot.caption,
        })),
      };
    };

    const articleTitle = (slug: string) => {
      if (locale === "ru") return noteTitles[slug] ?? "";
      return (
        ARTICLE_TRANSLATIONS[locale][slug]?.title ?? noteTitles[slug] ?? ""
      );
    };

    const articleContent = (note: PortUpdate) => {
      if (locale === "ru") {
        return {
          title: noteTitles[note.slug] ?? note.title,
          intro: note.intro,
          sections: note.sections,
          changelog: note.changelog,
        };
      }
      const tr = ARTICLE_TRANSLATIONS[locale][note.slug];
      return {
        title: tr?.title ?? noteTitles[note.slug] ?? note.title,
        intro: tr?.intro ?? note.intro,
        sections: tr?.sections ?? note.sections,
        changelog: tr?.changelog ?? note.changelog,
      };
    };

    return {
      locale,
      setLocale,
      t,
      formatDate: (date: string) => formatEditorialDate(date, locale),
      formatSize,
      docsUrl,
      portNote,
      portDetail,
      appNote,
      appDetail,
      articleTitle,
      articleContent,
    };
  }, [locale]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n() {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    throw new Error("useI18n must be used within I18nProvider");
  }
  return ctx;
}
