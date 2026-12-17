import type { Locale } from "../i18n";

export const ASIWIN_REPO_URL = "https://github.com/Nikita56792/asiwin";

export type AsiWinPresentation = {
  title: string;
  lead: string;
  homeLead: string;
  project: string;
  repository: string;
  documentation: string;
  compatibility: string;
  compatibilityNote: string;
  works: string;
  worksList: string[];
  limitations: string;
  limitationsList: string[];
  sourceTitle: string;
  sourceIntro: string;
  sourceFacts: { label: string; value: string }[];
  detailsTitle: string;
  detailsLead: string;
  photoCredit: string;
};

export const ASIWIN_PRESENTATION: Record<Locale, AsiWinPresentation> = {
  ru: {
    title: "Windows 11 на Apple Silicon",
    lead: "Нативная загрузка немодифицированной Windows 11 ARM64 на Mac с Apple Silicon рядом с macOS — проверено на реальных MacBook Air M4 и M2.",
    homeLead: "Нативная Windows 11 ARM64 на Apple Silicon рядом с macOS",
    project: "О проекте",
    repository: "Репозиторий на GitHub",
    documentation: "Документация",
    compatibility: "Совместимость и статус",
    compatibilityNote:
      "Основная проверенная платформа — MacBook Air 15\" M4 (T8132 / Mac16,13): стек Wave 11–13 и тихий RELEASE UEFI, холодная загрузка 14,5 с, 0 ошибок в Диспетчере устройств. Также на железе проверен MacBook Air 13\" M2 (T8112 / Mac14,2). M4 Pro/Max (T6040/T6041), M1 (T8103) и M2 Pro/Max (T6020/T6021) подготовлены, но ещё не загружались на железе; M1 Pro/Max/Ultra (T600x) и семейство M3 (T8122/T603x) пока не поддерживаются.",
    works: "Что уже работает",
    worksList: [
      "3D-графика и дисплей на M4 (AppleAgxWddm 0.1.895.14, G16G): Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11), Direct3D 12 (AuroraD3D12 ARM64X), DirectScanout/MPO3, аппаратный DWM, 10-битная подсветка P3 DCP и Pure-UMA. На M2 работает 2D Retina KMDOD (AppleAgx 1.0.0.14), 3D AppleAgxWddm 0.1.877.0 в активной доводке.",
      "NPU и камера на M4: 16-ядерный Apple Neural Engine (AppleAne 2.0.7.2, MCDM NPU 0, 38 TOPS) и HD/12 Мп камера (AppleIsp 1.0.0.22, AVStream + Mesa NV12).",
      "Накопитель, связь и звук (M4 и M2): загрузка с внутреннего ANS2 NVMe (AppleAns 1.0.0.13), Wi-Fi 6/6E (AppleWlanBt 1.0.0.36, BCM4388/4387), Bluetooth 5.3 (AppleBt 1.0.0.25), 6/4-динамиковый звук ACX, разъём 3,5 мм и 3-микрофонный массив AOP DMIC (AppleAudio 1.0.0.33).",
      "Ввод и питание (M4 и M2): клавиатура MTP, трекпад Force Touch, датчики освещённости и крышки, подсветка клавиатуры FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), масштабирование частот CPPC v3 (0,90–4,10 ГГц), батарея/термоконтроль и чистое выключение PMU (ApplePower 1.0.0.27).",
      "Защита EL2 Wave 12: TOCTOU-безопасный LBA-файрвол ANS2 с физической изоляцией macOS APFS/Recovery/GPT, 64 МиБ ChaCha20-Poly1305 AEAD Vault, блокировка DART DMA, 16 КиБ Stage-2 W^X, fTPM 2.0 CRB, Secure Boot, аутентифицируемый NVRAM, 4 МиБ RAMOOPS и откат Ed25519 A/B.",
      "Вложенная виртуализация Wave 13 (FEAT_NV2): движок запущен на живом M4 с тихим RELEASE UEFI; развёртывание Hyper-V, VBS и WSL2 в процессе (HVCI требует WHQL).",
    ],
    limitations: "Текущие ограничения",
    limitationsList: [
      "Драйверы используют тестовую подпись (testsigning=on, сертификации WHQL пока нет): ядерные античиты (Vanguard, EAC, BattlEye) и HVCI (vsmlaunchtype auto) не запускаются.",
      "Внешний DisplayPort 1.4 (DCPext) и туннелирование PCIe по USB4 / Thunderbolt 4/5 пока не работают (обычные устройства USB 2 и USB 3 работают).",
      "Touch ID (Apple SEP) и аппаратный TSO на M4 недоступны постоянно из-за аппаратных границ; функции Copilot+ и Recall не поддерживаются (38 TOPS < 40 TOPS).",
      "Полные многоперезагрузочные проверки BitLocker, отката Ed25519 A/B и длительных тестов WSL2 ещё продолжаются; M4 Pro/Max, M1, M2 Pro/Max и M3 пока не запускались на реальном железе.",
    ],
    sourceTitle: "Исходный код и репозиторий",
    sourceIntro:
      "Отдельный готовый установщик на сайте сейчас не публикуется. Весь исходный код, архитектурные спецификации, прошивка EDK2, модули EL2 и драйверы WDK находятся в открытом репозитории GitHub.",
    sourceFacts: [
      { label: "Репозиторий", value: "github.com/Nikita56792/asiwin" },
      {
        label: "Лицензия",
        value:
          "MIT (модули EDK2: BSD-2-Clause-Patent; EL2 security/NV2: GPL-2.0-or-later OR MIT)",
      },
      {
        label: "Состав",
        value:
          "Чистая разработка без проприетарных бинарных файлов Apple и Microsoft",
      },
      {
        label: "Публикация",
        value: "Только исходный код; автономный установщик пока не опубликован",
      },
    ],
    detailsTitle: "Технические подробности",
    detailsLead:
      "Слои стека, таблица готовности подсистем, профили SoC и архитектурные ограничения.",
    photoCredit: "Иллюстрация: Microsoft Design",
  },
  en: {
    title: "Windows 11 on Apple Silicon",
    lead: "Native bare-metal boot of unmodified Windows 11 ARM64 on Apple Silicon Macs alongside macOS, verified on MacBook Air M4 and M2.",
    homeLead: "Native Windows 11 ARM64 on Apple Silicon alongside macOS",
    project: "Project overview",
    repository: "GitHub repository",
    documentation: "Documentation",
    compatibility: "Compatibility and status",
    compatibilityNote:
      "Primary live-verified target is MacBook Air 15\" M4 (T8132 / Mac16,13): Wave 11–13 stack with quiet RELEASE UEFI, 14.5 s cold boot, and 0 Device Manager errors. MacBook Air 13\" M2 (T8112 / Mac14,2) is also live-verified. M4 Pro/Max (T6040/T6041), M1 (T8103), and M2 Pro/Max (T6020/T6021) are staged but not yet live-booted; M1 Pro/Max/Ultra (T600x) and the M3 family (T8122/T603x) are not yet supported.",
    works: "What works today",
    worksList: [
      "3D GPU & display on M4 (AppleAgxWddm 0.1.895.14, G16G): Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11), Direct3D 12 (AuroraD3D12 ARM64X), DirectScanout/MPO3, HW DWM, 10-bit P3 DCP backlight, and Pure-UMA VRAM tuning. On M2: 2D Retina KMDOD (AppleAgx 1.0.0.14), with 3D AppleAgxWddm 0.1.877.0 in active bring-up.",
      "NPU & camera on M4: 16-core Apple Neural Engine (AppleAne 2.0.7.2 MCDM NPU 0, 38 TOPS) and HD/12MP camera (AppleIsp 1.0.0.22 AVStream + Mesa NV12).",
      "Storage, wireless & audio (M4 & M2): internal ANS2 NVMe boot (AppleAns 1.0.0.13), Wi-Fi 6/6E (AppleWlanBt 1.0.0.36, BCM4388/4387), Bluetooth 5.3 (AppleBt 1.0.0.25), 6/4-speaker ACX audio, 3.5 mm jack, and 3-mic AOP DMIC (AppleAudio 1.0.0.33).",
      "Input & power (M4 & M2): MTP keyboard, Force Touch touchpad, ambient light & lid sensors, FPWM1 keyboard backlight (AppleInput 1.0.0.19 + AsiKbdBacklight), CPPC v3 scaling (0.90–4.10 GHz), battery/thermals, and clean PMU power-off (ApplePower 1.0.0.27).",
      "Wave 12 EL2 security: TOCTOU-safe ANS2 LBA-firewall physically isolating macOS APFS/Recovery/GPT, 64 MiB ChaCha20-Poly1305 AEAD Vault, DART DMA lockdown, 16 KiB Stage-2 W^X, fTPM 2.0 CRB, Secure Boot, Auth NVRAM, 4 MiB RAMOOPS blackbox, and Ed25519 A/B rollback.",
      "Wave 13 nested virtualization (FEAT_NV2): booted live on M4 with quiet RELEASE UEFI; Hyper-V, VBS, and WSL2 rollout is underway (HVCI requires WHQL).",
    ],
    limitations: "Current limitations",
    limitationsList: [
      "Drivers are test-signed (testsigning=on, no WHQL signing yet), so kernel-mode anti-cheats (Vanguard, EAC, BattlEye) and HVCI (vsmlaunchtype auto) do not run yet.",
      "External DisplayPort 1.4 (DCPext) and USB4 / Thunderbolt 4/5 PCIe tunneling do not work yet (standard USB 2/3 devices work).",
      "Touch ID (Apple SEP) and M4 hardware TSO are permanently unavailable due to hardware boundaries; Copilot+/Recall is unsupported (38 TOPS < 40 TOPS).",
      "Full multi-reboot BitLocker, Ed25519 A/B rollback, and WSL2 soak gates are still in rollout; M4 Pro/Max, M1, M2 Pro/Max, and M3 have not been live-booted yet.",
    ],
    sourceTitle: "Source code and repository",
    sourceIntro:
      "Standalone installer packaging is not published on this site yet. All source code, architecture specifications, EDK2 firmware, EL2 modules, and WDK drivers are hosted in the GitHub repository.",
    sourceFacts: [
      { label: "Repository", value: "github.com/Nikita56792/asiwin" },
      {
        label: "License",
        value:
          "MIT (EDK2 modules: BSD-2-Clause-Patent; EL2 security/NV2: GPL-2.0-or-later OR MIT)",
      },
      {
        label: "Codebase",
        value: "Clean-room source with zero proprietary Apple or Microsoft binaries",
      },
      {
        label: "Distribution",
        value: "Source repository only; standalone installer is not published yet",
      },
    ],
    detailsTitle: "Technical details",
    detailsLead:
      "Stack architecture, subsystem status matrix, SoC profiles, and platform constraints.",
    photoCredit: "Artwork: Microsoft Design",
  },
  de: {
    title: "Windows 11 auf Apple Silicon",
    lead: "Nativer Bare-Metal-Start von unmodifiziertem Windows 11 ARM64 auf Apple-Silicon-Macs neben macOS — verifiziert auf MacBook Air M4 und M2.",
    homeLead: "Natives Windows 11 ARM64 auf Apple Silicon neben macOS",
    project: "Zum Projekt",
    repository: "GitHub-Repository",
    documentation: "Dokumentation",
    compatibility: "Kompatibilität und Status",
    compatibilityNote:
      "Primäre auf Hardware verifizierte Zielplattform ist das MacBook Air 15\" M4 (T8132 / Mac16,13): Wave 11–13 mit leisem RELEASE-UEFI, 14,5 s Kaltstart und 0 Fehlern im Geräte-Manager. Das MacBook Air 13\" M2 (T8112 / Mac14,2) ist ebenfalls live verifiziert. M4 Pro/Max (T6040/T6041), M1 (T8103) und M2 Pro/Max (T6020/T6021) sind vorbereitet, aber noch nicht gebootet; M1 Pro/Max/Ultra (T600x) und die M3-Familie (T8122/T603x) werden noch nicht unterstützt.",
    works: "Was bereits funktioniert",
    worksList: [
      "3D-GPU & Display auf M4 (AppleAgxWddm 0.1.895.14, G16G): Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11), Direct3D 12 (AuroraD3D12 ARM64X), DirectScanout/MPO3, HW-DWM, 10-Bit-P3-DCP-Backlight und Pure-UMA. Auf M2 läuft 2D-Retina-KMDOD (AppleAgx 1.0.0.14), 3D AppleAgxWddm 0.1.877.0 ist im Bring-up.",
      "NPU & Kamera auf M4: 16-Kern Apple Neural Engine (AppleAne 2.0.7.2 MCDM NPU 0, 38 TOPS) sowie HD-/12-MP-Kamera (AppleIsp 1.0.0.22 AVStream + Mesa NV12).",
      "Speicher, Funk & Audio (M4 & M2): interner ANS2-NVMe-Boot (AppleAns 1.0.0.13), WLAN 6/6E (AppleWlanBt 1.0.0.36, BCM4388/4387), Bluetooth 5.3 (AppleBt 1.0.0.25), 6/4-Lautsprecher-ACX-Audio, 3,5-mm-Klinke und 3-Mikrofon-AOP-DMIC (AppleAudio 1.0.0.33).",
      "Eingabe & Energie (M4 & M2): MTP-Tastatur, Force-Touch-Trackpad, Helligkeits- und Deckelsensoren, FPWM1-Tastaturbeleuchtung (AppleInput 1.0.0.19 + AsiKbdBacklight), CPPC-v3-Taktsteuerung (0,90–4,10 GHz), Akku/Thermik und sauberes PMU-Abschalten (ApplePower 1.0.0.27).",
      "Wave-12-EL2-Sicherheit: TOCTOU-sichere ANS2-LBA-Firewall zur physischen Trennung von macOS APFS/Recovery/GPT, 64 MiB ChaCha20-Poly1305 AEAD Vault, DART-DMA-Lockdown, 16-KiB-Stage-2-W^X, fTPM 2.0 CRB, Secure Boot, Auth-NVRAM, 4 MiB RAMOOPS-Blackbox und Ed25519-A/B-Rollback.",
      "Wave-13-Nested-Virtualisierung (FEAT_NV2): live auf M4 mit leisem RELEASE-UEFI gebootet; Rollout von Hyper-V, VBS und WSL2 läuft (HVCI erfordert WHQL).",
    ],
    limitations: "Aktuelle Einschränkungen",
    limitationsList: [
      "Die Treiber sind testsigniert (testsigning=on, noch keine WHQL-Signierung); Kernel-Anti-Cheats (Vanguard, EAC, BattlEye) und HVCI (vsmlaunchtype auto) laufen daher noch nicht.",
      "Externes DisplayPort 1.4 (DCPext) sowie USB4- / Thunderbolt-4/5-PCIe-Tunneling funktionieren noch nicht (reguläre USB-2/3-Geräte funktionieren).",
      "Touch ID (Apple SEP) und M4-Hardware-TSO sind hardwarebedingt dauerhaft nicht verfügbar; Copilot+/Recall wird nicht unterstützt (38 TOPS < 40 TOPS).",
      "Vollständige Multi-Reboot-Tests für BitLocker, Ed25519-A/B-Rollback und WSL2-Dauertests befinden sich noch im Rollout; M4 Pro/Max, M1, M2 Pro/Max und M3 wurden noch nicht live gebootet.",
    ],
    sourceTitle: "Quellcode und Repository",
    sourceIntro:
      "Ein eigenständiges Installationspaket wird auf dieser Seite noch nicht veröffentlicht. Quellcode, Architekturspezifikationen, EDK2-Firmware, EL2-Module und WDK-Treiber liegen im GitHub-Repository.",
    sourceFacts: [
      { label: "Repository", value: "github.com/Nikita56792/asiwin" },
      {
        label: "Lizenz",
        value:
          "MIT (EDK2-Module: BSD-2-Clause-Patent; EL2-Security/NV2: GPL-2.0-or-later OR MIT)",
      },
      {
        label: "Codebasis",
        value: "Clean-Room-Quellcode ohne proprietäre Apple- oder Microsoft-Binärdateien",
      },
      {
        label: "Bereitstellung",
        value: "Nur Quellcode-Repository; eigenständiger Installer noch nicht veröffentlicht",
      },
    ],
    detailsTitle: "Technische Details",
    detailsLead:
      "Stack-Schichten, Subsystem-Matrix, SoC-Profile und Plattformgrenzen.",
    photoCredit: "Grafik: Microsoft Design",
  },
  fr: {
    title: "Windows 11 sur Apple Silicon",
    lead: "Démarrage natif bare-metal de Windows 11 ARM64 non modifié sur Mac Apple Silicon aux côtés de macOS — vérifié sur MacBook Air M4 et M2.",
    homeLead: "Windows 11 ARM64 natif sur Apple Silicon aux côtés de macOS",
    project: "Découvrir le projet",
    repository: "Dépôt GitHub",
    documentation: "Documentation",
    compatibility: "Compatibilité et état",
    compatibilityNote:
      "Cible principale vérifiée sur matériel réel : MacBook Air 15\" M4 (T8132 / Mac16,13) avec pile Wave 11–13 et UEFI RELEASE silencieux, démarrage à froid en 14,5 s et 0 erreur dans le Gestionnaire de périphériques. Le MacBook Air 13\" M2 (T8112 / Mac14,2) est également vérifié sur matériel. M4 Pro/Max (T6040/T6041), M1 (T8103) et M2 Pro/Max (T6020/T6021) sont préparés mais non encore démarrés ; M1 Pro/Max/Ultra (T600x) et la famille M3 (T8122/T603x) ne sont pas encore pris en charge.",
    works: "Ce qui fonctionne aujourd’hui",
    worksList: [
      "GPU 3D et affichage sur M4 (AppleAgxWddm 0.1.895.14, G16G) : Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11), Direct3D 12 (AuroraD3D12 ARM64X), DirectScanout/MPO3, DWM matériel, rétroéclairage DCP P3 10 bits et réglage VRAM Pure-UMA. Sur M2 : 2D Retina KMDOD (AppleAgx 1.0.0.14), 3D AppleAgxWddm 0.1.877.0 en cours de mise au point.",
      "NPU et caméra sur M4 : Apple Neural Engine 16 cœurs (AppleAne 2.0.7.2 MCDM NPU 0, 38 TOPS) et caméra HD/12 Mpx (AppleIsp 1.0.0.22 AVStream + Mesa NV12).",
      "Stockage, sans-fil et audio (M4 et M2) : démarrage NVMe interne ANS2 (AppleAns 1.0.0.13), Wi-Fi 6/6E (AppleWlanBt 1.0.0.36, BCM4388/4387), Bluetooth 5.3 (AppleBt 1.0.0.25), audio ACX 6/4 haut-parleurs, prise jack 3,5 mm et 3 microphones AOP DMIC (AppleAudio 1.0.0.33).",
      "Entrées et énergie (M4 et M2) : clavier MTP, pavé tactile Force Touch, capteurs de luminosité et de capot, rétroéclairage clavier FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), fréquences CPPC v3 (0,90–4,10 GHz), batterie/thermique et extinction PMU propre (ApplePower 1.0.0.27).",
      "Sécurité EL2 Wave 12 : pare-feu LBA ANS2 sûr contre TOCTOU isolant physiquement macOS APFS/Recovery/GPT, coffre AEAD ChaCha20-Poly1305 de 64 Mio, verrouillage DMA DART, Stage-2 W^X 16 Kio, fTPM 2.0 CRB, Secure Boot, NVRAM authentifiée, boîte noire RAMOOPS 4 Mio et retour A/B Ed25519.",
      "Virtualisation imbriquée Wave 13 (FEAT_NV2) : démarrée sur M4 réel avec UEFI RELEASE silencieux ; déploiement Hyper-V, VBS et WSL2 en cours (HVCI exige WHQL).",
    ],
    limitations: "Limites actuelles",
    limitationsList: [
      "Les pilotes portent une signature de test (testsigning=on, pas encore de signature WHQL) : les anti-triches noyau (Vanguard, EAC, BattlEye) et HVCI (vsmlaunchtype auto) ne fonctionnent pas encore.",
      "DisplayPort 1.4 externe (DCPext) et le tunnel PCIe USB4 / Thunderbolt 4/5 ne fonctionnent pas encore (les périphériques USB 2/3 standard fonctionnent).",
      "Touch ID (Apple SEP) et le TSO matériel du M4 sont définitivement inaccessibles pour des raisons matérielles ; Copilot+/Recall n’est pas pris en charge (38 TOPS < 40 TOPS).",
      "Les validations complètes multi-redémarrages pour BitLocker, le retour A/B Ed25519 et la stabilité WSL2 restent en cours ; M4 Pro/Max, M1, M2 Pro/Max et M3 n’ont pas encore démarré sur matériel réel.",
    ],
    sourceTitle: "Code source et dépôt",
    sourceIntro:
      "Aucun installeur autonome n’est encore publié sur ce site. Le code source, les spécifications d’architecture, le firmware EDK2, les modules EL2 et les pilotes WDK sont hébergés dans le dépôt GitHub.",
    sourceFacts: [
      { label: "Dépôt", value: "github.com/Nikita56792/asiwin" },
      {
        label: "Licence",
        value:
          "MIT (modules EDK2 : BSD-2-Clause-Patent ; sécurité EL2/NV2 : GPL-2.0-or-later OR MIT)",
      },
      {
        label: "Base de code",
        value:
          "Développement clean-room sans aucun binaire propriétaire Apple ni Microsoft",
      },
      {
        label: "Distribution",
        value: "Code source uniquement ; aucun installeur autonome publié pour l’instant",
      },
    ],
    detailsTitle: "Détails techniques",
    detailsLead:
      "Couches de la pile, matrice d’avancement des sous-systèmes, profils SoC et contraintes matérielles.",
    photoCredit: "Visuel : Microsoft Design",
  },
  es: {
    title: "Windows 11 en Apple Silicon",
    lead: "Arranque nativo bare-metal de Windows 11 ARM64 sin modificar en Mac con Apple Silicon junto a macOS, verificado en MacBook Air M4 y M2.",
    homeLead: "Windows 11 ARM64 nativo en Apple Silicon junto a macOS",
    project: "Ver proyecto",
    repository: "Repositorio en GitHub",
    documentation: "Documentación",
    compatibility: "Compatibilidad y estado",
    compatibilityNote:
      "El objetivo principal verificado en hardware real es el MacBook Air 15\" M4 (T8132 / Mac16,13): pila Wave 11–13 con UEFI RELEASE silencioso, arranque en frío de 14,5 s y 0 errores en el Administrador de dispositivos. El MacBook Air 13\" M2 (T8112 / Mac14,2) también está verificado en hardware. M4 Pro/Max (T6040/T6041), M1 (T8103) y M2 Pro/Max (T6020/T6021) están preparados pero aún sin arranque real; M1 Pro/Max/Ultra (T600x) y la familia M3 (T8122/T603x) todavía no son compatibles.",
    works: "Qué funciona hoy",
    worksList: [
      "GPU 3D y pantalla en M4 (AppleAgxWddm 0.1.895.14, G16G): Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11), Direct3D 12 (AuroraD3D12 ARM64X), DirectScanout/MPO3, DWM por hardware, retroiluminación DCP P3 de 10 bits y ajuste Pure-UMA. En M2: KMDOD Retina 2D (AppleAgx 1.0.0.14), con 3D AppleAgxWddm 0.1.877.0 en puesta en marcha.",
      "NPU y cámara en M4: Apple Neural Engine de 16 núcleos (AppleAne 2.0.7.2 MCDM NPU 0, 38 TOPS) y cámara HD/12 MP (AppleIsp 1.0.0.22 AVStream + Mesa NV12).",
      "Almacenamiento, red y audio (M4 y M2): arranque NVMe interno ANS2 (AppleAns 1.0.0.13), Wi-Fi 6/6E (AppleWlanBt 1.0.0.36, BCM4388/4387), Bluetooth 5.3 (AppleBt 1.0.0.25), audio ACX de 6/4 altavoces, conector de 3,5 mm y 3 micrófonos AOP DMIC (AppleAudio 1.0.0.33).",
      "Entrada y energía (M4 y M2): teclado MTP, trackpad Force Touch, sensores de luz ambiental y tapa, retroiluminación de teclado FPWM1 (AppleInput 1.0.0.19 + AsiKbdBacklight), escalado CPPC v3 (0,90–4,10 GHz), batería/térmica y apagado limpio PMU (ApplePower 1.0.0.27).",
      "Seguridad EL2 Wave 12: cortafuegos LBA ANS2 seguro frente a TOCTOU que aísla físicamente macOS APFS/Recovery/GPT, bóveda AEAD ChaCha20-Poly1305 de 64 MiB, bloqueo DMA DART, Stage-2 W^X de 16 KiB, fTPM 2.0 CRB, Secure Boot, NVRAM autenticada, caja negra RAMOOPS de 4 MiB y reversión A/B Ed25519.",
      "Virtualización anidada Wave 13 (FEAT_NV2): arrancada en M4 real con UEFI RELEASE silencioso; despliegue de Hyper-V, VBS y WSL2 en curso (HVCI requiere WHQL).",
    ],
    limitations: "Limitaciones actuales",
    limitationsList: [
      "Los controladores usan firma de prueba (testsigning=on, aún sin firma WHQL), por lo que los antitrampas en modo núcleo (Vanguard, EAC, BattlEye) y HVCI (vsmlaunchtype auto) todavía no funcionan.",
      "DisplayPort 1.4 externo (DCPext) y el túnel PCIe por USB4 / Thunderbolt 4/5 aún no funcionan (los dispositivos USB 2 y USB 3 sí funcionan).",
      "Touch ID (Apple SEP) y el TSO por hardware del M4 no están disponibles de forma permanente por límites de hardware; Copilot+/Recall no es compatible (38 TOPS < 40 TOPS).",
      "Las pruebas completas multirreinicio de BitLocker, reversión A/B Ed25519 y resistencia de WSL2 siguen en despliegue; M4 Pro/Max, M1, M2 Pro/Max y M3 aún no se han arrancado en hardware real.",
    ],
    sourceTitle: "Código fuente y repositorio",
    sourceIntro:
      "Por ahora no se publica ningún paquete instalador independiente en este sitio. El código fuente, las especificaciones de arquitectura, el firmware EDK2, los módulos EL2 y los controladores WDK están alojados en el repositorio de GitHub.",
    sourceFacts: [
      { label: "Repositorio", value: "github.com/Nikita56792/asiwin" },
      {
        label: "Licencia",
        value:
          "MIT (módulos EDK2: BSD-2-Clause-Patent; seguridad EL2/NV2: GPL-2.0-or-later OR MIT)",
      },
      {
        label: "Código",
        value:
          "Implementación clean-room sin binarios propietarios de Apple ni Microsoft",
      },
      {
        label: "Distribución",
        value: "Solo código fuente; todavía no hay instalador independiente publicado",
      },
    ],
    detailsTitle: "Detalles técnicos",
    detailsLead:
      "Capas de la pila, matriz de subsistemas, perfiles SoC y límites de arquitectura.",
    photoCredit: "Ilustración: Microsoft Design",
  },
  ja: {
    title: "Apple Silicon で Windows 11",
    lead: "無改変の Windows 11 ARM64 を Apple Silicon Mac 上で macOS と共存させてネイティブ起動します。MacBook Air M4・M2 実機で検証済みです。",
    homeLead: "Apple Silicon Mac で macOS と共存するネイティブ Windows 11 ARM64",
    project: "プロジェクト概要",
    repository: "GitHub リポジトリ",
    documentation: "ドキュメント",
    compatibility: "対応状況と互換性",
    compatibilityNote:
      "主要な実機検証ターゲットは MacBook Air 15\" M4（T8132 / Mac16,13）で、Wave 11–13 と静音 RELEASE UEFI によりコールドブート 14.5 秒・デバイスマネージャーエラー 0 件を確認済みです。MacBook Air 13\" M2（T8112 / Mac14,2）も実機検証済みです。M4 Pro/Max（T6040/T6041）、M1（T8103）、M2 Pro/Max（T6020/T6021）は構成準備済みで実機未起動、M1 Pro/Max/Ultra（T600x）と M3 ファミリ（T8122/T603x）は未対応です。",
    works: "現在動作する機能",
    worksList: [
      "M4 での 3D GPU と表示（AppleAgxWddm 0.1.895.14 / G16G）: Vulkan 1.4（Honeykrisp）、Direct3D 11（AuroraD3D11）、Direct3D 12（AuroraD3D12 ARM64X）、DirectScanout/MPO3、HW DWM、10-bit P3 DCP バックライト、Pure-UMA VRAM 調整。M2 は 2D Retina KMDOD（AppleAgx 1.0.0.14）が動作し、3D AppleAgxWddm 0.1.877.0 を立ち上げ中。",
      "M4 での NPU とカメラ: 16 コア Apple Neural Engine（AppleAne 2.0.7.2 MCDM NPU 0、38 TOPS）および HD/12MP カメラ（AppleIsp 1.0.0.22 AVStream + Mesa NV12）。",
      "ストレージ・無線・オーディオ（M4・M2）: 内蔵 ANS2 NVMe 起動（AppleAns 1.0.0.13）、Wi-Fi 6/6E（AppleWlanBt 1.0.0.36、BCM4388/4387）、Bluetooth 5.3（AppleBt 1.0.0.25）、6/4 スピーカー ACX オーディオ、3.5 mm ジャック、3 マイク AOP DMIC（AppleAudio 1.0.0.33）。",
      "入力・電源管理（M4・M2）: MTP キーボード、感圧タッチトラックパッド、環境光・開閉センサー、FPWM1 キーボードバックライト（AppleInput 1.0.0.19 + AsiKbdBacklight）、CPPC v3 周波数制御（0.90–4.10 GHz）、バッテリー・温度管理、安全な PMU 電源断（ApplePower 1.0.0.27）。",
      "Wave 12 EL2 セキュリティ: macOS の APFS・Recovery・GPT を物理分離する TOCTOU 耐性 ANS2 LBA ファイアウォール、64 MiB ChaCha20-Poly1305 AEAD Vault、DART DMA ロックダウン、16 KiB Stage-2 W^X、fTPM 2.0 CRB、Secure Boot、認証付き NVRAM、4 MiB RAMOOPS ブラックボックス、Ed25519 A/B ロールバック。",
      "Wave 13 ネスト仮想化（FEAT_NV2）: M4 実機で静音 RELEASE UEFI とともに起動済み。Hyper-V・VBS・WSL2 の段階検証を実施中（HVCI には WHQL 署名が必要）。",
    ],
    limitations: "現在の制限事項",
    limitationsList: [
      "ドライバはテスト署名（testsigning=on、WHQL 未取得）のため、カーネルモードのアンチチート（Vanguard・EAC・BattlEye）および HVCI（vsmlaunchtype auto）は動作しません。",
      "外部 DisplayPort 1.4（DCPext）および USB4 / Thunderbolt 4/5 の PCIe トンネリングは未動作です（通常の USB 2/3 機器は動作します）。",
      "Touch ID（Apple SEP）と M4 ハードウェア TSO はハードウェア境界により恒久的に利用できません。Copilot+/Recall は非対応です（38 TOPS < 40 TOPS 要件）。",
      "BitLocker の複数回再起動検証、Ed25519 A/B ロールバック、WSL2 連続負荷ゲートは段階導入中です。M4 Pro/Max・M1・M2 Pro/Max・M3 は実機未起動です。",
    ],
    sourceTitle: "ソースコードとリポジトリ",
    sourceIntro:
      "現在、このサイトでは単体インストーラパッケージを公開していません。ソースコード、アーキテクチャ仕様、EDK2 ファームウェア、EL2 モジュール、WDK ドライバはすべて GitHub リポジトリで公開しています。",
    sourceFacts: [
      { label: "リポジトリ", value: "github.com/Nikita56792/asiwin" },
      {
        label: "ライセンス",
        value:
          "MIT（EDK2 モジュール: BSD-2-Clause-Patent / EL2 security・NV2: GPL-2.0-or-later OR MIT）",
      },
      {
        label: "コードベース",
        value: "Apple・Microsoft のプロプライエタリバイナリを含まないクリーンルーム実装",
      },
      {
        label: "公開形態",
        value: "ソースリポジトリのみ（単体インストーラは未公開）",
      },
    ],
    detailsTitle: "技術詳細",
    detailsLead:
      "スタック構成、サブシステム対応表、SoC プロファイル、およびアーキテクチャ上の制約です。",
    photoCredit: "アートワーク: Microsoft Design",
  },
};
