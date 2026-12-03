import type { Locale } from "../i18n";

interface AsiWinPresentation {
  title: string;
  lead: string;
  preview: string;
  download: string;
  documentation: string;
  project: string;
  compatibility: string;
  tested: string;
  emulated: string;
  development: string;
  pendingTitle: string;
  testedBody: string;
  emulatedBody: string;
  developmentBody: string;
  installer: string;
  setupTitle: string;
  installIntro: string;
  installSteps: [string, string, string];
  signing: string;
  windowsImage: string;
  technical: string;
}

export const ASIWIN_PRESENTATION: Record<Locale, AsiWinPresentation> = {
  ru: {
    title: "Windows 11 на Apple Silicon",
    lead: "AsiWin загружает Windows 11 ARM64 на Mac с Apple Silicon рядом с macOS.",
    preview: "Версия для разработчиков",
    download: "Скачать установщик",
    documentation: "Документация",
    project: "О проекте",
    compatibility: "Что уже работает",
    tested: "Проверено на компьютере",
    emulated: "Проверено в эмуляторе",
    development: "В работе",
    pendingTitle: "Драйверы и графика",
    testedBody:
      "На MacBook Air M2 подтверждена загрузка из памяти. Проверены встроенный экран, клавиатура и трекпад, внутренний SSD в WinPE и USB-C (порт 1).",
    emulatedBody:
      "В QEMU подтверждён запуск ядра Windows. Проверка загрузки этой конфигурации на физическом Mac впереди.",
    developmentBody:
      "Аппаратное 3D-ускорение, звук, Wi-Fi, Bluetooth, питание и камера ещё требуют проверки на физическом Mac.",
    installer: "AsiWin Installer",
    setupTitle: "Перед запуском",
    installIntro:
      "Dev-сборка для Mac с Apple Silicon и macOS 14 или новее. Тестовый сценарий рассчитан на MacBook Air M2 (Mac14,2).",
    installSteps: [
      "Откройте DMG и перенесите AsiWin Installer в «Программы».",
      "В мастере выберите подготовленный образ Windows 11 ARM64. Образ Windows скачивается отдельно.",
      "Начните с Dry-Run. В этом режиме мастер проверяет конфигурацию без изменения разметки диска.",
    ],
    signing: "Локальная подпись ad hoc. Сборка без нотарификации Apple.",
    windowsImage: "Образ Windows 11 ARM64 на сайте Microsoft",
    technical: "Загрузка и драйверы",
  },
  en: {
    title: "Windows 11 on Apple Silicon",
    lead: "AsiWin brings native Windows 11 ARM64 boot to Apple Silicon Macs alongside macOS.",
    preview: "Developer preview",
    download: "Download installer",
    documentation: "Documentation",
    project: "Project overview",
    compatibility: "What works today",
    tested: "Tested on hardware",
    emulated: "Tested in emulation",
    development: "In development",
    pendingTitle: "Drivers and graphics",
    testedBody:
      "RAM boot has been verified on MacBook Air M2, along with the built-in display, keyboard, trackpad, internal SSD in WinPE and USB-C port 1.",
    emulatedBody:
      "The Windows kernel has booted in QEMU. Booting this configuration on a physical Mac is still under test.",
    developmentBody:
      "Hardware 3D acceleration, audio, Wi-Fi, Bluetooth, power management and the camera still need verification on a physical Mac.",
    installer: "AsiWin Installer",
    setupTitle: "Before you start",
    installIntro:
      "Developer build for Apple Silicon Macs running macOS 14 or later. The test workflow targets MacBook Air M2 (Mac14,2).",
    installSteps: [
      "Open the DMG and move AsiWin Installer to Applications.",
      "Select a prepared Windows 11 ARM64 image in the installer. Download the Windows image separately.",
      "Start with Dry-Run to check the configuration without changing the disk layout.",
    ],
    signing: "Ad hoc signed. This build has no Apple notarization.",
    windowsImage: "Windows 11 ARM64 image from Microsoft",
    technical: "Boot and drivers",
  },
  de: {
    title: "Windows 11 auf Apple Silicon",
    lead: "Mit AsiWin startet Windows 11 ARM64 nativ auf Apple-Silicon-Macs neben macOS.",
    preview: "Entwicklervorschau",
    download: "Installer herunterladen",
    documentation: "Dokumentation",
    project: "Zum Projekt",
    compatibility: "Was bereits funktioniert",
    tested: "Auf Hardware getestet",
    emulated: "Im Emulator getestet",
    development: "In Entwicklung",
    pendingTitle: "Treiber und Grafik",
    testedBody:
      "Auf dem MacBook Air M2 wurden der Start aus dem RAM, das Display, die Tastatur, das Trackpad, die interne SSD unter WinPE und USB-C-Port 1 geprüft.",
    emulatedBody:
      "Der Windows-Kernel startet in QEMU. Der Start dieser Konfiguration auf einem physischen Mac wird noch geprüft.",
    developmentBody:
      "3D-Beschleunigung, Audio, WLAN, Bluetooth, Energieverwaltung und Kamera müssen noch auf einem physischen Mac geprüft werden.",
    installer: "AsiWin Installer",
    setupTitle: "Vor dem Start",
    installIntro:
      "Entwicklerversion für Apple-Silicon-Macs mit macOS 14 oder neuer. Der Testablauf ist für das MacBook Air M2 (Mac14,2) ausgelegt.",
    installSteps: [
      "DMG öffnen und AsiWin Installer in den Ordner „Programme“ verschieben.",
      "Ein vorbereitetes Windows-11-ARM64-Abbild im Installer auswählen. Das Abbild separat herunterladen.",
      "Mit Dry-Run beginnen, um die Konfiguration ohne Änderung der Partitionierung zu prüfen.",
    ],
    signing: "Ad-hoc-Signatur. Diese Version hat keine Apple-Notarisierung.",
    windowsImage: "Windows-11-ARM64-Abbild bei Microsoft",
    technical: "Start und Treiber",
  },
  fr: {
    title: "Windows 11 sur Apple Silicon",
    lead: "AsiWin permet de démarrer Windows 11 ARM64 en mode natif sur Mac Apple Silicon, aux côtés de macOS.",
    preview: "Version développeur",
    download: "Télécharger l’installeur",
    documentation: "Documentation",
    project: "Découvrir le projet",
    compatibility: "Ce qui fonctionne déjà",
    tested: "Testé sur le matériel",
    emulated: "Testé en émulation",
    development: "En développement",
    pendingTitle: "Pilotes et graphismes",
    testedBody:
      "Sur MacBook Air M2, le démarrage en RAM, l’écran intégré, le clavier, le pavé tactile, le SSD interne sous WinPE et le port USB-C 1 ont été testés.",
    emulatedBody:
      "Le noyau Windows a démarré dans QEMU. Le démarrage de cette configuration sur un Mac physique reste à valider.",
    developmentBody:
      "L’accélération 3D, l’audio, le Wi-Fi, le Bluetooth, la gestion de l’énergie et la caméra restent à tester sur un Mac physique.",
    installer: "AsiWin Installer",
    setupTitle: "Avant de commencer",
    installIntro:
      "Version développeur pour Mac Apple Silicon sous macOS 14 ou ultérieur. Les essais ciblent le MacBook Air M2 (Mac14,2).",
    installSteps: [
      "Ouvrez le DMG et déplacez AsiWin Installer dans Applications.",
      "Choisissez une image Windows 11 ARM64 préparée dans l’installeur. Téléchargez l’image séparément.",
      "Commencez par un Dry-Run pour vérifier la configuration sans modifier les partitions.",
    ],
    signing:
      "Signature ad hoc. Cette version ne dispose pas de la notarisation Apple.",
    windowsImage: "Image Windows 11 ARM64 chez Microsoft",
    technical: "Démarrage et pilotes",
  },
  es: {
    title: "Windows 11 en Apple Silicon",
    lead: "AsiWin permite arrancar Windows 11 ARM64 de forma nativa en un Mac con Apple Silicon junto a macOS.",
    preview: "Versión para desarrolladores",
    download: "Descargar instalador",
    documentation: "Documentación",
    project: "Ver proyecto",
    compatibility: "Qué funciona hoy",
    tested: "Probado en hardware",
    emulated: "Probado en emulación",
    development: "En desarrollo",
    pendingTitle: "Controladores y gráficos",
    testedBody:
      "En el MacBook Air M2 se han comprobado el arranque en RAM, la pantalla, el teclado, el trackpad, el SSD interno en WinPE y el puerto USB-C 1.",
    emulatedBody:
      "El núcleo de Windows arrancó en QEMU. El arranque de esta configuración en un Mac físico queda por validar.",
    developmentBody:
      "La aceleración 3D, el audio, el Wi-Fi, el Bluetooth, la gestión de energía y la cámara aún deben probarse en un Mac físico.",
    installer: "AsiWin Installer",
    setupTitle: "Antes de empezar",
    installIntro:
      "Versión de desarrollo para Mac con Apple Silicon y macOS 14 o posterior. El entorno de prueba es el MacBook Air M2 (Mac14,2).",
    installSteps: [
      "Abre el DMG y mueve AsiWin Installer a Aplicaciones.",
      "Selecciona en el instalador una imagen preparada de Windows 11 ARM64. Descarga la imagen por separado.",
      "Empieza con Dry-Run para comprobar la configuración sin cambiar las particiones del disco.",
    ],
    signing: "Firma ad hoc. Esta versión no cuenta con notarización de Apple.",
    windowsImage: "Imagen de Windows 11 ARM64 en Microsoft",
    technical: "Arranque y controladores",
  },
  ja: {
    title: "Apple Silicon で Windows 11",
    lead: "AsiWin で Apple Silicon Mac に Windows 11 ARM64 のネイティブ起動環境を用意できます。macOS も引き続き使えます。",
    preview: "開発者向けプレビュー",
    download: "インストーラーをダウンロード",
    documentation: "ドキュメント",
    project: "プロジェクト概要",
    compatibility: "現在利用できる機能",
    tested: "実機で確認済み",
    emulated: "エミュレーターで確認済み",
    development: "開発中",
    pendingTitle: "ドライバーとグラフィックス",
    testedBody:
      "MacBook Air M2 で RAM 起動、内蔵ディスプレイ、キーボード、トラックパッド、WinPE での内蔵 SSD、USB-C ポート 1 を確認済みです。",
    emulatedBody:
      "QEMU で Windows カーネルの起動を確認しました。この構成の Mac 実機での起動は今後検証します。",
    developmentBody:
      "3D アクセラレーション、オーディオ、Wi-Fi、Bluetooth、電源管理、カメラは実機での検証が必要です。",
    installer: "AsiWin Installer",
    setupTitle: "はじめる前に",
    installIntro:
      "macOS 14 以降を搭載した Apple Silicon Mac 向け開発版です。テスト対象は MacBook Air M2（Mac14,2）です。",
    installSteps: [
      "DMG を開き、AsiWin Installer を「アプリケーション」に移動します。",
      "インストーラーで準備した Windows 11 ARM64 イメージを選びます。イメージは別途入手してください。",
      "最初は Dry-Run で、ディスクのパーティションを変更せずに構成を確認します。",
    ],
    signing:
      "アドホック署名を使用しています。Apple による公証は受けていません。",
    windowsImage: "Microsoft の Windows 11 ARM64 イメージ",
    technical: "起動とドライバー",
  },
};
