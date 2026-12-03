import type { Locale } from "../i18n";

export interface AsiWinCopy {
  overline: string;
  title: string;
  lead: string;
  homeCardTag: string;
  homeCardLead: string;
  homeCardAction: string;
  statusTitle: string;
  statusBody: string;
  docsLink: string;
  layersHeading: string;
  layers: { tag: string; title: string; body: string }[];
  matrixHeading: string;
  matrixCols: [string, string, string];
  matrixRows: [string, string, string][];
  socHeading: string;
  socRows: { label: string; value: string }[];
  limitsHeading: string;
  limits: { q: string; a: string }[];
  trademark: string;
}

export const ASIWIN_COPY: Record<Locale, AsiWinCopy> = {
  ru: {
    overline: "Apple Silicon · M1–M4 Max · Активная разработка (L4 / Wave 3)",
    title: "AsiWin",
    lead: "Нативный bare-metal запуск немодифицированной Windows 11 ARM64 рядом с macOS на компьютерах Apple Silicon через тонкий EL2-гипервизор (unified-m1n1-win), прошивку EDK2 (AsiWinPkg), динамический ACPI на 7 SoC и комплект из 7 WDK-драйверов ARM64.",
    homeCardTag: "Bare-metal R&D · Apple Silicon",
    homeCardLead:
      "Нативный запуск немодифицированной Windows 11 ARM64 на M1–M4 Max: тонкий EL2-гипервизор, UEFI EDK2, динамический ACPI и 7 WDK-драйверов без эмуляции CPU/NVMe/USB.",
    homeCardAction: "Открыть страницу AsiWin",
    statusTitle: "Статус: активная разработка и hardware bring-up (L4 / Wave 3)",
    statusBody:
      "Публичного установщика для конечных пользователей пока нет. На физическом Apple M2 Air (Mac14,2) подтверждена живая RAM-загрузка Windows 11 ARM64: все 8 ядер, 32,7 мин стабильного прогона без BugCheck, 30-битный экран 2560×1664, внутренний NVMe (AppleAns), клавиатура/трекпад (AppleInput), USB-C Порт 1 и PCIe. 31/31 регрессионных гейтов, 18/18 SSOT-контрактов и 7/7 аудит WHQL DCH пройдены.",
    docsLink: "Техническая архитектура в вики",
    layersHeading: "Четыре уровня стека",
    layers: [
      {
        tag: "EL2 HYPERVISOR",
        title: "unified-m1n1-win (без эмуляции CPU/I/O)",
        body: "Реализует vGICv3 (53/53 PASS) с lock-free FIQ поверх AICv2/v3, многокластерный PSCI, изоляцию Stage-2 VMID=1 от GPU UAT VMID=0, 30-битный shadow-блиттер BGRX8 → x2r10g10b10 @ 60 Гц (0xc15), CRB fTPM 2.0 и bare-metal handoff ANS2/MTP/xHCI/PCIe.",
      },
      {
        tag: "UEFI & ACPI",
        title: "EDK2 AsiWinPkg + динамический asi-acpigen",
        body: "Нативная сборка под LLVM 22 на macOS (~4,5 с), генерация MADT v6, PPTT v3, GTDT, FADT (S0ix), TPM2, MCFG, DBG2 и DSDT для 7 профилей SoC (M1, M2 Air, M2 Max, M4, M4 Max 14c/16c, QEMU M4 Max) с roundtrip iasl -d без ошибок.",
      },
      {
        tag: "7 WDK DRIVERS + VULKAN",
        title: "AppleAns, AppleInput, AppleAgx + Mesa Honeykrisp",
        body: "Двухслойная архитектура core/ (C11, тестируется на macOS с ASan/UBSan) + win/ (WDK 10.0.28000.1 /W4 /WX): NVMe, клавиатура/трекпад VHF, WDDM KMDOD + Vulkan 1.3 ICD мост (DxgkDdiEscape -> DXVK/vkd3d-proton), ACX Audio с Q31 DSP, PEP/SMC/DP 1.4, WiFiCx/BT и ISP-камера.",
      },
      {
        tag: "SAFETY & INSTALLER",
        title: "AsiWin Installer (SwiftUI) и протокол Zero-Data-Loss",
        body: "Нативный установщик macOS 14+ (Dry-Run по умолчанию, 6-шаговый мастер, Dev Trace), жёсткий AST-запрет записи в PMU, защита отладочного USB-C Порта 0 и чистое гашение DMA контроллеров перед перезагрузкой.",
      },
    ],
    matrixHeading: "Честная матрица готовности подсистем",
    matrixCols: ["Подсистема", "Компоненты", "Текущий статус"],
    matrixRows: [
      ["EL2 + vGICv3 + SMP", "unified-m1n1-win, PSCI, 8 ядер M2 (4E+4P)", "Live M2 Air PASS (32,7 мин soak, 53/53 vGICv3)"],
      ["30-битный дисплей", "Shadow-блиттер 0xc15 (2560×1664 BGRX8 → x2r10g10b10)", "Live M2 Air PASS (60–77 FPS, < 0,1 мс)"],
      ["Внутренний NVMe", "hv_win_ans (SARTv3 + RTKit v12) + AppleAns.sys", "Live M2 Air PASS (WinPE, 16 KiB PA-выравнивание)"],
      ["Клавиатура и трекпад", "hv_win_mtp (SMC + tpmtfw) + AppleInput.sys (VHF)", "Live M2 Air PASS (сканкоды в kbdclass)"],
      ["USB-C и PCIe", "XHC1 (USBXHCI.SYS, Порт 1) + PCI0 (pci.sys)", "Live M2 Air PASS (Порт 0 tether защищён)"],
      ["GPU 3D и Vulkan", "AppleAgx.sys 1.0.0.3 + AppleAgxVkIcd (Honeykrisp)", "Подписано WDK / тесты хоста; живой 3D M2 и Meson DLL впереди"],
      ["Звук, Wi-Fi/BT, Питание, Камера", "AppleAudio, AppleWlanBt, ApplePower, AppleCamera", "Подписано WDK / 7/7 аудит WHQL; живой тест на M2 впереди"],
      ["Apple M4 Max (T6041)", "42-bit PA (1 ТБ), 16 ядер, 830/830 IODeviceTree", "QEMU tcg-el2 → ntoskrnl.exe PASS; живой bring-up впереди"],
    ],
    socHeading: "Поддерживаемые профили SoC и верификация",
    socRows: [
      { label: "Apple M2 Air (T8112 / Mac14,2)", value: "8 ядер (4E+4P) · 36-bit PA · Live Bare-Metal L1–L4 PASS" },
      { label: "Apple M4 Max (T6041 / Mac16,5)", value: "16 ядер (4E+6P+6P) · 42-bit 1 ТБ PA · QEMU + ASIBOOT0 PASS" },
      { label: "Остальные 5 профилей ACPI", value: "M1 (T8103), M2 Max (T6021), M4 (T8132), M4 Max 14c, QEMU M4 Max" },
      { label: "Автотесты и гейты", value: "check_stack.py 31/31 · verify_specs.py 18/18 · EL2 16 714 ассертов" },
    ],
    limitsHeading: "Ограничения и совместимость",
    limits: [
      {
        q: "Почему используется тонкий EL2-гипервизор, а не правка ядра Windows?",
        a: "Немодифицированная Windows 11 ARM64 требует контроллер ARM GICv3 и закрытый HAL, которых нет в Apple AICv2/v3, а также 30-битный конвертер дисплея и разделение 4 KiB CPU-страниц от 16 KiB GPU UAT (VMID=1 vs VMID=0). При этом CPU, NVMe, USB и MTP работают напрямую на железе без эмуляции.",
      },
      {
        q: "Будут ли работать WSL2, Hyper-V и Touch ID?",
        a: "Вложенная EL2-виртуализация (WSL2, Docker Desktop на Hyper-V, VBS/HVCI) невозможна, пока EL2 занят гипервизором. Touch ID / Apple SEP аппаратно закрыты для Windows — вместо них предусмотрен Windows Hello PIN поверх CRB fTPM 2.0 и USB-ключи FIDO2.",
      },
      {
        q: "Что с x86-программами, играми и античитами?",
        a: "Пользовательские x86/x64-приложения запускаются через штатный эмулятор Prism в Windows 11 ARM64 (x86 kernel-драйверы .sys не поддерживаются). Для user-mode игр и CS2/Steam готовится открытый путь через Mesa Honeykrisp Vulkan ICD + DXVK/vkd3d-proton; ядерные античиты потребуют официальной WHQL-подписи и Secure Boot без каких-либо обходов DSE.",
      },
    ],
    trademark:
      "Windows является товарным знаком Microsoft Corporation. Apple Silicon и macOS являются товарными знаками Apple Inc. AsiWin — независимый исследовательский проект, не аффилированный с Microsoft или Apple.",
  },
  en: {
    overline: "Apple Silicon · M1–M4 Max · Active R&D (L4 / Wave 3)",
    title: "AsiWin",
    lead: "Native bare-metal boot of unmodified Windows 11 ARM64 alongside macOS on Apple Silicon via a thin EL2 hypervisor (unified-m1n1-win), native EDK2 UEFI (AsiWinPkg), dynamic ACPI for 7 SoCs, and 7 WDK-signed ARM64 drivers.",
    homeCardTag: "Bare-metal R&D · Apple Silicon",
    homeCardLead:
      "Native boot of unmodified Windows 11 ARM64 on M1–M4 Max: thin EL2 hypervisor, EDK2 UEFI, dynamic ACPI, and 7 WDK drivers with zero CPU/NVMe/USB emulation.",
    homeCardAction: "Open AsiWin page",
    statusTitle: "Status: active development & hardware bring-up (L4 / Wave 3)",
    statusBody:
      "No public end-user installer yet. On physical Apple M2 Air (Mac14,2), live RAM boot of Windows 11 ARM64 is verified: all 8 cores online, 32.7 min soak with zero BugChecks, 30-bit 2560×1664 display, internal NVMe (AppleAns), built-in keyboard/trackpad (AppleInput), USB-C Port 1, and PCIe. 31/31 regression gates, 18/18 SSOT contracts, and 7/7 WHQL DCH audit pass.",
    docsLink: "Technical architecture in wiki",
    layersHeading: "Four-layer stack",
    layers: [
      {
        tag: "EL2 HYPERVISOR",
        title: "unified-m1n1-win (zero CPU/I/O emulation)",
        body: "Implements vGICv3 (53/53 PASS) with lock-free FIQ over AICv2/v3, multi-cluster PSCI, Stage-2 VMID=1 isolation from GPU UAT VMID=0, 30-bit BGRX8 → x2r10g10b10 @ 60 Hz shadow blitter (0xc15), CRB fTPM 2.0, and bare-metal handoff for ANS2/MTP/xHCI/PCIe.",
      },
      {
        tag: "UEFI & ACPI",
        title: "EDK2 AsiWinPkg + dynamic asi-acpigen",
        body: "Native LLVM 22 macOS build (~4.5 s), runtime generation of MADT v6, PPTT v3, GTDT, FADT (S0ix), TPM2, MCFG, DBG2, and DSDT across 7 SoC profiles (M1, M2 Air, M2 Max, M4, M4 Max 14c/16c, QEMU M4 Max) with clean iasl -d roundtrip.",
      },
      {
        tag: "7 WDK DRIVERS + VULKAN",
        title: "AppleAns, AppleInput, AppleAgx + Mesa Honeykrisp",
        body: "Two-layer core/ (freestanding C11 tested on macOS with ASan/UBSan) + win/ (WDK 10.0.28000.1 /W4 /WX): NVMe, VHF keyboard/trackpad, WDDM KMDOD + Vulkan 1.3 ICD bridge (DxgkDdiEscape -> DXVK/vkd3d-proton), ACX Audio with Q31 DSP, PEP/SMC/DP 1.4, WiFiCx/BT, and ISP camera.",
      },
      {
        tag: "SAFETY & INSTALLER",
        title: "AsiWin Installer (SwiftUI) & Zero-Data-Loss protocol",
        body: "Native macOS 14+ installer (Dry-Run default, 6-step wizard, Dev Trace), strict AST guard forbidding PMU writes, protected USB-C Port 0 debug tether, and clean DMA quiesce before reboot.",
      },
    ],
    matrixHeading: "Subsystem readiness matrix",
    matrixCols: ["Subsystem", "Components", "Current status"],
    matrixRows: [
      ["EL2 + vGICv3 + SMP", "unified-m1n1-win, PSCI, 8 M2 cores (4E+4P)", "Live M2 Air PASS (32.7 min soak, 53/53 vGICv3)"],
      ["30-bit Display", "Shadow blitter 0xc15 (2560×1664 BGRX8 → x2r10g10b10)", "Live M2 Air PASS (60–77 FPS, < 0.1 ms)"],
      ["Internal NVMe", "hv_win_ans (SARTv3 + RTKit v12) + AppleAns.sys", "Live M2 Air PASS (WinPE, 16 KiB PA alignment)"],
      ["Keyboard & Trackpad", "hv_win_mtp (SMC + tpmtfw) + AppleInput.sys (VHF)", "Live M2 Air PASS (scancodes in kbdclass)"],
      ["USB-C & PCIe", "XHC1 (USBXHCI.SYS, Port 1) + PCI0 (pci.sys)", "Live M2 Air PASS (Port 0 tether protected)"],
      ["GPU 3D & Vulkan", "AppleAgx.sys 1.0.0.3 + AppleAgxVkIcd (Honeykrisp)", "WDK signed / host-tested; live M2 3D & Meson DLL pending"],
      ["Audio, Wi-Fi/BT, Power, Camera", "AppleAudio, AppleWlanBt, ApplePower, AppleCamera", "WDK signed / 7/7 WHQL audit; live M2 verification pending"],
      ["Apple M4 Max (T6041)", "42-bit PA (1 TB), 16 cores, 830/830 IODeviceTree", "QEMU tcg-el2 → ntoskrnl.exe PASS; live bring-up pending"],
    ],
    socHeading: "Supported SoC profiles & verification",
    socRows: [
      { label: "Apple M2 Air (T8112 / Mac14,2)", value: "8 cores (4E+4P) · 36-bit PA · Live Bare-Metal L1–L4 PASS" },
      { label: "Apple M4 Max (T6041 / Mac16,5)", value: "16 cores (4E+6P+6P) · 42-bit 1 TB PA · QEMU + ASIBOOT0 PASS" },
      { label: "5 additional ACPI profiles", value: "M1 (T8103), M2 Max (T6021), M4 (T8132), M4 Max 14c, QEMU M4 Max" },
      { label: "Automated gates", value: "check_stack.py 31/31 · verify_specs.py 18/18 · EL2 16,714 assertions" },
    ],
    limitsHeading: "Constraints & compatibility",
    limits: [
      {
        q: "Why a thin EL2 hypervisor instead of patching the Windows kernel?",
        a: "Unmodified Windows 11 ARM64 requires ARM GICv3 and an NDA-restricted HAL extension absent on Apple AICv2/v3, plus 30-bit display conversion and isolation between 4 KiB CPU pages and 16 KiB GPU UAT (VMID=1 vs VMID=0). CPU, NVMe, USB, and MTP run directly on bare metal with zero emulation.",
      },
      {
        q: "Will WSL2, Hyper-V, or Touch ID work?",
        a: "Nested EL2 virtualization (WSL2, Hyper-V Docker Desktop, VBS/HVCI) is unsupported while EL2 hosts the thin hypervisor. Touch ID / Apple SEP are hardware-bound to Apple OSes and replaced by Windows Hello PIN over CRB fTPM 2.0 and USB FIDO2 keys.",
      },
      {
        q: "What about x86 apps, games, and anti-cheat?",
        a: "User-mode x86/x64 apps run through Windows 11 ARM64's built-in Prism translator (x86 kernel .sys drivers are unsupported). User-mode games and CS2/Steam target Mesa Honeykrisp Vulkan ICD + DXVK/vkd3d-proton; kernel anti-cheats require official WHQL signing and Secure Boot with zero DSE bypasses.",
      },
    ],
    trademark:
      "Windows is a trademark of Microsoft Corporation. Apple Silicon and macOS are trademarks of Apple Inc. AsiWin is an independent open-source R&D project, not affiliated with Microsoft or Apple.",
  },
  de: {
    overline: "Apple Silicon · M1–M4 Max · Aktive Entwicklung (L4 / Wave 3)",
    title: "AsiWin",
    lead: "Nativer Bare-Metal-Start eines unmodifizierten Windows 11 ARM64 neben macOS auf Apple Silicon über einen schlanken EL2-Hypervisor (unified-m1n1-win), EDK2 UEFI (AsiWinPkg), dynamisches ACPI für 7 SoCs und 7 WDK-signierte ARM64-Treiber.",
    homeCardTag: "Bare-Metal R&D · Apple Silicon",
    homeCardLead:
      "Nativer Start von unmodifiziertem Windows 11 ARM64 auf M1–M4 Max: EL2-Hypervisor, EDK2 UEFI, dynamisches ACPI und 7 WDK-Treiber ohne CPU/NVMe/USB-Emulation.",
    homeCardAction: "AsiWin-Seite öffnen",
    statusTitle: "Status: aktive Entwicklung und Hardware-Bring-up (L4 / Wave 3)",
    statusBody:
      "Noch kein öffentlicher Installer. Auf einem echten Apple M2 Air (Mac14,2) verifiziert: alle 8 Kerne online, 32,7 Min. Dauertest ohne BugCheck, 30-Bit-Display 2560×1664, interne NVMe (AppleAns), Tastatur/Trackpad (AppleInput), USB-C Port 1 und PCIe. 31/31 Regression-Gates und 7/7 WHQL-Audit bestanden.",
    docsLink: "Technische Architektur im Wiki",
    layersHeading: "Vier-Schichten-Stack",
    layers: [
      {
        tag: "EL2 HYPERVISOR",
        title: "unified-m1n1-win (ohne CPU/I/O-Emulation)",
        body: "vGICv3 (53/53 PASS) mit lock-free FIQ über AICv2/v3, Multi-Cluster PSCI, Stage-2 VMID=1-Isolation zu GPU UAT VMID=0, 30-Bit Shadow-Blitter BGRX8 → x2r10g10b10 @ 60 Hz (0xc15), CRB fTPM 2.0 und Bare-Metal-Handoff für ANS2/MTP/xHCI/PCIe.",
      },
      {
        tag: "UEFI & ACPI",
        title: "EDK2 AsiWinPkg + dynamisches asi-acpigen",
        body: "Nativer LLVM-22-Build auf macOS (~4,5 s), Laufzeit-ACPI (MADT v6, PPTT v3, GTDT, FADT S0ix, TPM2, MCFG, DSDT) für 7 SoC-Profile (M1 bis M4 Max) mit sauberem iasl -d Roundtrip.",
      },
      {
        tag: "7 WDK-TREIBER + VULKAN",
        title: "AppleAns, AppleInput, AppleAgx + Mesa Honeykrisp",
        body: "Zweischichtiges Design core/ (C11 mit ASan/UBSan) + win/ (WDK 10.0.28000.1 /W4 /WX): NVMe, VHF-Eingabe, WDDM KMDOD + Vulkan 1.3 ICD-Brücke (DxgkDdiEscape -> DXVK/vkd3d-proton), ACX Audio mit Q31 DSP, PEP/SMC/DP 1.4, WiFiCx/BT und ISP-Kamera.",
      },
      {
        tag: "SICHERHEIT & INSTALLER",
        title: "AsiWin Installer (SwiftUI) & Zero-Data-Loss-Protokoll",
        body: "Nativer macOS 14+ Installer (Dry-Run standardmäßig), strikte AST-Sperre gegen PMU-Schreibzugriffe, geschützter USB-C Debug-Port 0 und sauberes Controller-Quiesce vor Neustarts.",
      },
    ],
    matrixHeading: "Statusmatrix der Subsysteme",
    matrixCols: ["Subsystem", "Komponenten", "Aktueller Status"],
    matrixRows: [
      ["EL2 + vGICv3 + SMP", "unified-m1n1-win, PSCI, 8 M2-Kerne (4E+4P)", "Live M2 Air PASS (32,7 Min. Soak, 53/53 vGICv3)"],
      ["30-Bit-Display", "Shadow-Blitter 0xc15 (2560×1664)", "Live M2 Air PASS (60–77 FPS, < 0,1 ms)"],
      ["Interne NVMe", "hv_win_ans (SARTv3 + RTKit v12) + AppleAns.sys", "Live M2 Air PASS (WinPE)"],
      ["Tastatur & Trackpad", "hv_win_mtp + AppleInput.sys (VHF)", "Live M2 Air PASS (Scancodes in kbdclass)"],
      ["USB-C & PCIe", "XHC1 (Port 1) + PCI0 (pci.sys)", "Live M2 Air PASS (Port 0 geschützt)"],
      ["GPU 3D & Vulkan", "AppleAgx.sys 1.0.0.3 + AppleAgxVkIcd", "WDK-signiert / Host-getestet; Live 3D M2 ausstehend"],
      ["Audio, WLAN/BT, Power, Kamera", "AppleAudio, AppleWlanBt, ApplePower, AppleCamera", "WDK-signiert / 7/7 WHQL-Audit; Live-M2-Test ausstehend"],
      ["Apple M4 Max (T6041)", "42-Bit PA (1 TB), 16 Kerne, 830/830 IODeviceTree", "QEMU tcg-el2 → ntoskrnl.exe PASS; Live-Bring-up offen"],
    ],
    socHeading: "Unterstützte SoC-Profile & Tests",
    socRows: [
      { label: "Apple M2 Air (T8112 / Mac14,2)", value: "8 Kerne (4E+4P) · 36-Bit PA · Live Bare-Metal L1–L4 PASS" },
      { label: "Apple M4 Max (T6041 / Mac16,5)", value: "16 Kerne · 42-Bit 1 TB PA · QEMU + ASIBOOT0 PASS" },
      { label: "5 weitere ACPI-Profile", value: "M1, M2 Max, M4, M4 Max 14c, QEMU M4 Max" },
      { label: "Automatisierte Gates", value: "check_stack.py 31/31 · verify_specs.py 18/18 · 16.714 EL2-Assertions" },
    ],
    limitsHeading: "Grenzen & Kompatibilität",
    limits: [
      {
        q: "Warum ein dünner EL2-Hypervisor statt Kernel-Patches?",
        a: "Unmodifiziertes Windows 11 ARM64 setzt ARM GICv3 voraus (fehlt in Apple AICv2/v3) sowie 30-Bit-Displaykonvertierung und VMID-Isolation zwischen 4-KiB-CPU und 16-KiB-GPU-UAT. CPU, NVMe, USB und MTP laufen ohne Emulation.",
      },
      {
        q: "Funktionieren WSL2, Hyper-V oder Touch ID?",
        a: "Verschachtelte EL2-Virtualisierung (WSL2, Hyper-V, VBS/HVCI) wird nicht unterstützt. Touch ID / Apple SEP sind an Apple OS gebunden; stattdessen dienen Windows Hello PIN über CRB fTPM 2.0 und USB-FIDO2-Keys.",
      },
      {
        q: "Wie sieht es mit x86-Apps, Spielen und Anti-Cheat aus?",
        a: "x86/x64-User-Mode-Apps laufen über Windows Prism (keine x86-Kernel-.sys-Treiber). Spiele nutzen Mesa Honeykrisp Vulkan ICD + DXVK/vkd3d-proton; Kernel-Anti-Cheats erfordern offizielle WHQL-Signierung und Secure Boot.",
      },
    ],
    trademark:
      "Windows ist eine Marke der Microsoft Corporation. Apple Silicon und macOS sind Marken der Apple Inc. AsiWin ist ein unabhängiges Forschungsprojekt ohne Verbindung zu Microsoft oder Apple.",
  },
  fr: {
    overline: "Apple Silicon · M1–M4 Max · R&D active (L4 / Wave 3)",
    title: "AsiWin",
    lead: "Démarrage bare-metal natif de Windows 11 ARM64 non modifié aux côtés de macOS sur Apple Silicon via un hyperviseur EL2 léger (unified-m1n1-win), EDK2 UEFI (AsiWinPkg), ACPI dynamique pour 7 SoC et 7 pilotes ARM64 signés WDK.",
    homeCardTag: "R&D bare-metal · Apple Silicon",
    homeCardLead:
      "Démarrage natif de Windows 11 ARM64 non modifié sur M1–M4 Max : hyperviseur EL2, EDK2 UEFI, ACPI dynamique et 7 pilotes WDK sans émulation CPU/NVMe/USB.",
    homeCardAction: "Ouvrir la page AsiWin",
    statusTitle: "Statut : développement actif et bring-up matériel (L4 / Wave 3)",
    statusBody:
      "Pas encore d'installeur grand public. Vérifié sur matériel réel Apple M2 Air (Mac14,2) : 8 cœurs actifs, test de stabilité 32,7 min sans BugCheck, écran 30 bits 2560×1664, NVMe interne (AppleAns), clavier/trackpad (AppleInput), USB-C Port 1 et PCIe. 31/31 portes de régression et audit WHQL 7/7 validés.",
    docsLink: "Architecture technique dans le wiki",
    layersHeading: "Pile en quatre couches",
    layers: [
      {
        tag: "HYPERVISEUR EL2",
        title: "unified-m1n1-win (zéro émulation CPU/I/O)",
        body: "vGICv3 (53/53 PASS) avec FIQ lock-free sur AICv2/v3, PSCI multi-cluster, isolation Stage-2 VMID=1 vs GPU UAT VMID=0, blitter 30 bits BGRX8 → x2r10g10b10 @ 60 Hz (0xc15), CRB fTPM 2.0 et handoff bare-metal ANS2/MTP/xHCI/PCIe.",
      },
      {
        tag: "UEFI & ACPI",
        title: "EDK2 AsiWinPkg + asi-acpigen dynamique",
        body: "Compilation LLVM 22 native sur macOS (~4,5 s), génération ACPI (MADT v6, PPTT v3, GTDT, FADT S0ix, TPM2, MCFG, DSDT) pour 7 profils SoC (M1 à M4 Max) avec roundtrip iasl -d propre.",
      },
      {
        tag: "7 PILOTES WDK + VULKAN",
        title: "AppleAns, AppleInput, AppleAgx + Mesa Honeykrisp",
        body: "Architecture core/ (C11 testé ASan/UBSan) + win/ (WDK 10.0.28000.1 /W4 /WX) : NVMe, clavier/trackpad VHF, WDDM KMDOD + pont Vulkan 1.3 ICD (DxgkDdiEscape -> DXVK/vkd3d-proton), ACX Audio Q31 DSP, PEP/SMC/DP 1.4, WiFiCx/BT et caméra ISP.",
      },
      {
        tag: "SÉCURITÉ & INSTALLEUR",
        title: "AsiWin Installer (SwiftUI) et protocole Zero-Data-Loss",
        body: "Installeur natif macOS 14+ (Dry-Run par défaut), garde AST interdisant toute écriture PMU, protection du port USB-C 0 de débogage et arrêt propre DMA avant redémarrage.",
      },
    ],
    matrixHeading: "Matrice d'avancement des sous-systèmes",
    matrixCols: ["Sous-système", "Composants", "Statut actuel"],
    matrixRows: [
      ["EL2 + vGICv3 + SMP", "unified-m1n1-win, PSCI, 8 cœurs M2 (4E+4P)", "Live M2 Air PASS (32,7 min, 53/53 vGICv3)"],
      ["Écran 30 bits", "Blitter 0xc15 (2560×1664 BGRX8 → x2r10g10b10)", "Live M2 Air PASS (60–77 FPS, < 0,1 ms)"],
      ["NVMe interne", "hv_win_ans (SARTv3 + RTKit v12) + AppleAns.sys", "Live M2 Air PASS (WinPE)"],
      ["Clavier et trackpad", "hv_win_mtp + AppleInput.sys (VHF)", "Live M2 Air PASS (kbdclass vérifié)"],
      ["USB-C et PCIe", "XHC1 (Port 1) + PCI0 (pci.sys)", "Live M2 Air PASS (Port 0 protégé)"],
      ["GPU 3D & Vulkan", "AppleAgx.sys 1.0.0.3 + AppleAgxVkIcd", "Signé WDK / testé hôte ; 3D M2 réelle à venir"],
      ["Audio, Wi-Fi/BT, Énergie, Caméra", "AppleAudio, AppleWlanBt, ApplePower, AppleCamera", "Signé WDK / audit WHQL 7/7 ; test M2 à venir"],
      ["Apple M4 Max (T6041)", "PA 42 bits (1 To), 16 cœurs, 830/830 IODeviceTree", "QEMU tcg-el2 → ntoskrnl.exe PASS ; matériel à venir"],
    ],
    socHeading: "Profils SoC pris en charge",
    socRows: [
      { label: "Apple M2 Air (T8112 / Mac14,2)", value: "8 cœurs (4E+4P) · PA 36 bits · Live Bare-Metal L1–L4 PASS" },
      { label: "Apple M4 Max (T6041 / Mac16,5)", value: "16 cœurs · PA 42 bits (1 To) · QEMU + ASIBOOT0 PASS" },
      { label: "5 autres profils ACPI", value: "M1, M2 Max, M4, M4 Max 14c, QEMU M4 Max" },
      { label: "Tests automatisés", value: "check_stack.py 31/31 · verify_specs.py 18/18 · 16 714 assertions EL2" },
    ],
    limitsHeading: "Limites et compatibilité",
    limits: [
      {
        q: "Pourquoi un hyperviseur EL2 plutôt qu'un noyau Windows modifié ?",
        a: "Windows 11 ARM64 non modifié exige ARM GICv3 (absent d'Apple AICv2/v3), la conversion d'écran 30 bits et l'isolation VMID entre pages CPU 4 Kio et GPU UAT 16 Kio. CPU, NVMe, USB et MTP tournent en bare-metal sans émulation.",
      },
      {
        q: "WSL2, Hyper-V ou Touch ID fonctionnent-ils ?",
        a: "La virtualisation EL2 imbriquée (WSL2, Hyper-V, VBS/HVCI) n'est pas prise en charge. Touch ID / Apple SEP restent réservés à Apple OS ; Windows Hello PIN via CRB fTPM 2.0 et clés FIDO2 USB prennent le relais.",
      },
      {
        q: "Qu'en est-il des apps x86, jeux et anti-triche ?",
        a: "Les apps x86/x64 espace utilisateur passent par Prism (pas de pilotes noyau .sys x86). Les jeux ciblent Mesa Honeykrisp Vulkan ICD + DXVK/vkd3d-proton ; les anti-triches noyau exigent une signature WHQL officielle et Secure Boot.",
      },
    ],
    trademark:
      "Windows est une marque de Microsoft Corporation. Apple Silicon et macOS sont des marques d'Apple Inc. AsiWin est un projet de R&D indépendant, non affilié à Microsoft ni à Apple.",
  },
  es: {
    overline: "Apple Silicon · M1–M4 Max · I+D activa (L4 / Wave 3)",
    title: "AsiWin",
    lead: "Arranque bare-metal nativo de Windows 11 ARM64 sin modificar junto a macOS en Apple Silicon mediante un hipervisor EL2 ligero (unified-m1n1-win), EDK2 UEFI (AsiWinPkg), ACPI dinámico para 7 SoC y 7 controladores ARM64 firmados con WDK.",
    homeCardTag: "I+D bare-metal · Apple Silicon",
    homeCardLead:
      "Arranque nativo de Windows 11 ARM64 sin modificar en M1–M4 Max: hipervisor EL2, EDK2 UEFI, ACPI dinámico y 7 controladores WDK sin emulación de CPU/NVMe/USB.",
    homeCardAction: "Abrir página de AsiWin",
    statusTitle: "Estado: desarrollo activo y bring-up en hardware (L4 / Wave 3)",
    statusBody:
      "Aún sin instalador público. Verificado en hardware real Apple M2 Air (Mac14,2): 8 núcleos en línea, prueba continua de 32,7 min sin BugCheck, pantalla de 30 bits 2560×1664, NVMe interno (AppleAns), teclado/trackpad (AppleInput), USB-C Puerto 1 y PCIe. 31/31 puertas de regresión y auditoría WHQL 7/7 superadas.",
    docsLink: "Arquitectura técnica en la wiki",
    layersHeading: "Pila de cuatro capas",
    layers: [
      {
        tag: "HIPERVISOR EL2",
        title: "unified-m1n1-win (sin emulación CPU/E/S)",
        body: "vGICv3 (53/53 PASS) con FIQ sin bloqueos sobre AICv2/v3, PSCI multiclúster, aislamiento Stage-2 VMID=1 frente a GPU UAT VMID=0, blitter 30 bits BGRX8 → x2r10g10b10 @ 60 Hz (0xc15), CRB fTPM 2.0 y handoff bare-metal para ANS2/MTP/xHCI/PCIe.",
      },
      {
        tag: "UEFI Y ACPI",
        title: "EDK2 AsiWinPkg + asi-acpigen dinámico",
        body: "Compilación nativa LLVM 22 en macOS (~4,5 s), generación ACPI en tiempo de arranque (MADT v6, PPTT v3, GTDT, FADT S0ix, TPM2, MCFG, DSDT) para 7 perfiles SoC (M1 a M4 Max) con roundtrip iasl -d limpio.",
      },
      {
        tag: "7 DRIVERS WDK + VULKAN",
        title: "AppleAns, AppleInput, AppleAgx + Mesa Honeykrisp",
        body: "Capas core/ (C11 probado con ASan/UBSan) + win/ (WDK 10.0.28000.1 /W4 /WX): NVMe, teclado/trackpad VHF, WDDM KMDOD + puente Vulkan 1.3 ICD (DxgkDdiEscape -> DXVK/vkd3d-proton), ACX Audio Q31 DSP, PEP/SMC/DP 1.4, WiFiCx/BT y cámara ISP.",
      },
      {
        tag: "SEGURIDAD E INSTALADOR",
        title: "AsiWin Installer (SwiftUI) y protocolo Zero-Data-Loss",
        body: "Instalador nativo macOS 14+ (Dry-Run por defecto), protección AST contra escrituras PMU, puerto USB-C 0 de depuración protegido y parada limpia de DMA antes de reiniciar.",
      },
    ],
    matrixHeading: "Matriz de estado de subsistemas",
    matrixCols: ["Subsistema", "Componentes", "Estado actual"],
    matrixRows: [
      ["EL2 + vGICv3 + SMP", "unified-m1n1-win, PSCI, 8 núcleos M2 (4E+4P)", "Live M2 Air PASS (32,7 min soak, 53/53 vGICv3)"],
      ["Pantalla 30 bits", "Blitter 0xc15 (2560×1664)", "Live M2 Air PASS (60–77 FPS, < 0,1 ms)"],
      ["NVMe interno", "hv_win_ans (SARTv3 + RTKit v12) + AppleAns.sys", "Live M2 Air PASS (WinPE)"],
      ["Teclado y trackpad", "hv_win_mtp + AppleInput.sys (VHF)", "Live M2 Air PASS (scancodes en kbdclass)"],
      ["USB-C y PCIe", "XHC1 (Puerto 1) + PCI0 (pci.sys)", "Live M2 Air PASS (Puerto 0 protegido)"],
      ["GPU 3D y Vulkan", "AppleAgx.sys 1.0.0.3 + AppleAgxVkIcd", "Firmado WDK / pruebas host; 3D en M2 pendiente"],
      ["Audio, Wi-Fi/BT, Energía, Cámara", "AppleAudio, AppleWlanBt, ApplePower, AppleCamera", "Firmado WDK / auditoría WHQL 7/7; prueba M2 pendiente"],
      ["Apple M4 Max (T6041)", "PA 42 bits (1 TB), 16 núcleos, 830/830 IODeviceTree", "QEMU tcg-el2 → ntoskrnl.exe PASS; hardware pendiente"],
    ],
    socHeading: "Perfiles SoC compatibles",
    socRows: [
      { label: "Apple M2 Air (T8112 / Mac14,2)", value: "8 núcleos (4E+4P) · PA 36 bits · Live Bare-Metal L1–L4 PASS" },
      { label: "Apple M4 Max (T6041 / Mac16,5)", value: "16 núcleos · PA 42 bits (1 TB) · QEMU + ASIBOOT0 PASS" },
      { label: "5 perfiles ACPI adicionales", value: "M1, M2 Max, M4, M4 Max 14c, QEMU M4 Max" },
      { label: "Pruebas automáticas", value: "check_stack.py 31/31 · verify_specs.py 18/18 · 16.714 aserciones EL2" },
    ],
    limitsHeading: "Limitaciones y compatibilidad",
    limits: [
      {
        q: "¿Por qué un hipervisor EL2 ligero en lugar de parchear Windows?",
        a: "Windows 11 ARM64 sin modificar exige ARM GICv3 (ausente en Apple AICv2/v3), conversión de pantalla de 30 bits y aislamiento VMID entre CPU de 4 KiB y GPU UAT de 16 KiB. CPU, NVMe, USB y MTP corren directamente en hardware.",
      },
      {
        q: "¿Funcionan WSL2, Hyper-V o Touch ID?",
        a: "La virtualización EL2 anidada (WSL2, Hyper-V, VBS/HVCI) no está soportada. Touch ID / Apple SEP son exclusivos de Apple OS; se sustituyen por Windows Hello PIN sobre CRB fTPM 2.0 y llaves FIDO2 USB.",
      },
      {
        q: "¿Qué ocurre con apps x86, juegos y antitrampas?",
        a: "Las apps x86/x64 de usuario usan Prism (sin controladores de núcleo .sys x86). Los juegos apuntan a Mesa Honeykrisp Vulkan ICD + DXVK/vkd3d-proton; los antitrampas de núcleo requieren firma WHQL oficial y Secure Boot.",
      },
    ],
    trademark:
      "Windows es una marca registrada de Microsoft Corporation. Apple Silicon y macOS son marcas de Apple Inc. AsiWin es un proyecto independiente de I+D, no afiliado a Microsoft ni a Apple.",
  },
  ja: {
    overline: "Apple Silicon · M1–M4 Max · アクティブ開発 (L4 / Wave 3)",
    title: "AsiWin",
    lead: "軽量 EL2 ハイパーバイザ（unified-m1n1-win）、ネイティブ EDK2 UEFI（AsiWinPkg）、7 SoC 対応の動的 ACPI、WDK 署名済み ARM64 ドライバ 7 本により、Apple Silicon 上で無改変の Windows 11 ARM64 を macOS とデュアルブートするネイティブ実験プロジェクト。",
    homeCardTag: "ベアメタル R&D · Apple Silicon",
    homeCardLead:
      "M1–M4 Max 上での無改変 Windows 11 ARM64 ネイティブ起動：軽量 EL2 ハイパーバイザ、EDK2 UEFI、動的 ACPI、WDK ドライバ 7 本（CPU/NVMe/USB エミュレーションなし）。",
    homeCardAction: "AsiWin ページを開く",
    statusTitle: "ステータス：アクティブ開発・実機 bring-up（L4 / Wave 3）",
    statusBody:
      "一般向けインストーラはまだ未公開です。実機 Apple M2 Air (Mac14,2) にて RAM 起動を確認済み：8 コア全稼働、32.7 分の連続稼働（BugCheck 0）、30-bit 2560×1664 表示、内蔵 NVMe (AppleAns)、キーボード/トラックパッド (AppleInput)、USB-C Port 1、PCIe が動作。31/31 回帰テスト・18/18 SSOT・7/7 WHQL 監査に合格。",
    docsLink: "Wiki の技術アーキテクチャ解説",
    layersHeading: "4 層アーキテクチャ",
    layers: [
      {
        tag: "EL2 ハイパーバイザ",
        title: "unified-m1n1-win（CPU/I/O エミュレーションなし）",
        body: "AICv2/v3 上のロックフリー FIQ による vGICv3（53/53 PASS）、マルチクラスタ PSCI、Stage-2 VMID=1 と GPU UAT VMID=0 の分離、30-bit BGRX8 → x2r10g10b10 @ 60 Hz シャドウブリッタ (0xc15)、CRB fTPM 2.0、ANS2/MTP/xHCI/PCIe のベアメタル引き渡しを実装。",
      },
      {
        tag: "UEFI & ACPI",
        title: "EDK2 AsiWinPkg + 動的 asi-acpigen",
        body: "macOS 上の LLVM 22 ネイティブビルド（約 4.5 秒）、7 つの SoC プロファイル（M1〜M4 Max）向けに MADT v6・PPTT v3・GTDT・FADT (S0ix)・TPM2・MCFG・DSDT を動的生成。",
      },
      {
        tag: "7 本の WDK ドライバ + Vulkan",
        title: "AppleAns / AppleInput / AppleAgx + Mesa Honeykrisp",
        body: "core/（ASan/UBSan 検証済み C11）と win/（WDK 10.0.28000.1 /W4 /WX）の 2 層構成：NVMe、VHF 入力、WDDM KMDOD + Vulkan 1.3 ICD ブリッジ（DxgkDdiEscape -> DXVK/vkd3d-proton）、Q31 DSP 付き ACX Audio、PEP/SMC/DP 1.4、WiFiCx/BT、ISP カメラ。",
      },
      {
        tag: "安全性とインストーラ",
        title: "AsiWin Installer (SwiftUI) と Zero-Data-Loss 規約",
        body: "macOS 14+ ネイティブインストーラ（既定 Dry-Run）、PMU 書き込みを禁止する AST ガード、デバッグ用 USB-C Port 0 保護、再起動前の確実な DMA 停止を徹底。",
      },
    ],
    matrixHeading: "サブシステム対応状況",
    matrixCols: ["サブシステム", "構成要素", "現在の状況"],
    matrixRows: [
      ["EL2 + vGICv3 + SMP", "unified-m1n1-win, PSCI, M2 8 コア (4E+4P)", "M2 Air 実機 PASS（32.7 分連続稼働・53/53 vGICv3）"],
      ["30-bit ディスプレイ", "シャドウブリッタ 0xc15 (2560×1664)", "M2 Air 実機 PASS（60–77 FPS・< 0.1 ms）"],
      ["内蔵 NVMe", "hv_win_ans (SARTv3 + RTKit v12) + AppleAns.sys", "M2 Air 実機 PASS（WinPE・16 KiB PA 整合）"],
      ["キーボード/トラックパッド", "hv_win_mtp + AppleInput.sys (VHF)", "M2 Air 実機 PASS（kbdclass でスキャンコード確認）"],
      ["USB-C & PCIe", "XHC1 (Port 1) + PCI0 (pci.sys)", "M2 Air 実機 PASS（Port 0 保護済み）"],
      ["GPU 3D & Vulkan", "AppleAgx.sys 1.0.0.3 + AppleAgxVkIcd", "WDK 署名・ホスト検証済み／実機 3D は次段階"],
      ["音声・Wi-Fi/BT・電源・カメラ", "AppleAudio, AppleWlanBt, ApplePower, AppleCamera", "WDK 署名・WHQL 7/7 監査済み／実機検証待ち"],
      ["Apple M4 Max (T6041)", "42-bit PA (1 TB), 16 コア, 830/830 IODeviceTree", "QEMU tcg-el2 → ntoskrnl.exe PASS／実機 bring-up 待ち"],
    ],
    socHeading: "対応 SoC プロファイルと検証指標",
    socRows: [
      { label: "Apple M2 Air (T8112 / Mac14,2)", value: "8 コア (4E+4P) · 36-bit PA · 実機 L1–L4 PASS" },
      { label: "Apple M4 Max (T6041 / Mac16,5)", value: "16 コア · 42-bit 1 TB PA · QEMU + ASIBOOT0 PASS" },
      { label: "その他 5 つの ACPI プロファイル", value: "M1, M2 Max, M4, M4 Max 14c, QEMU M4 Max" },
      { label: "自動回帰ゲート", value: "check_stack.py 31/31 · verify_specs.py 18/18 · EL2 16,714 検証" },
    ],
    limitsHeading: "制約事項と互換性",
    limits: [
      {
        q: "なぜ Windows カーネルを改造せず軽量 EL2 ハイパーバイザを使うのか？",
        a: "無改変 Windows 11 ARM64 は Apple AICv2/v3 にない ARM GICv3 を必須とし、30-bit 画面変換や 4 KiB CPU ページと 16 KiB GPU UAT の VMID 分離も必要だからです。CPU・NVMe・USB・MTP 自体はエミュレーションなしで実機動作します。",
      },
      {
        q: "WSL2・Hyper-V・Touch ID は使えますか？",
        a: "EL2 がハイパーバイザに占有されるためネスト仮想化（WSL2 / Hyper-V / VBS / HVCI）は非対応です。Touch ID / Apple SEP は Apple OS 専用のため、CRB fTPM 2.0 による Windows Hello PIN や USB FIDO2 キーを使用します。",
      },
      {
        q: "x86 アプリ・ゲーム・アンチチートは？",
        a: "ユーザーモードの x86/x64 アプリは Windows 標準の Prism で動作します（x86 カーネル .sys ドライバは非対応）。ゲームは Mesa Honeykrisp Vulkan ICD + DXVK/vkd3d-proton を目指し、カーネルアンチチートには正規 WHQL 署名と Secure Boot が必要です。",
      },
    ],
    trademark:
      "Windows は Microsoft Corporation の商標です。Apple Silicon および macOS は Apple Inc. の商標です。AsiWin は独立した研究開発プロジェクトであり、Microsoft や Apple とは無関係です。",
  },
};
