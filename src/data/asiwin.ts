import type { Locale } from "../i18n";

export interface AsiWinCopy {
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
    layersHeading: "Четыре уровня стека",
    layers: [
      {
        tag: "EL2 HYPERVISOR",
        title: "m1n1 Windows Mode и движок FEAT_NV2 (Wave 13)",
        body: "Тонкий EL2-гипервизор без эмуляции CPU/I/O: vGICv3 поверх AICv2/v3, многокластерный PSCI, изоляция Stage-2 от GPU UAT (VMID=0), прямой handoff ANS2/MTP/xHCI/PCIe и движок вложенной виртуализации Wave 13 FEAT_NV2, загруженный на реальном M4 с тихим RELEASE UEFI (развёртывание Hyper-V / VBS / WSL2; HVCI требует WHQL).",
      },
      {
        tag: "EL2 SECURITY (WAVE 12)",
        title: "Изоляция macOS, Vault, fTPM 2.0 и RAMOOPS",
        body: "TOCTOU-безопасный LBA-файрвол ANS2 физически изолирует разделы macOS APFS, Recovery и GPT. Включает 64 МиБ ChaCha20-Poly1305 AEAD Vault, блокировку DART DMA, 16 КиБ Stage-2 W^X, fTPM 2.0 CRB, Secure Boot, аутентифицируемый NVRAM, 4 МиБ RAMOOPS-чёрный ящик и откат слотов Ed25519 A/B.",
      },
      {
        tag: "UEFI & ACPI",
        title: "Тихий RELEASE EDK2 AsiWinPkg + динамический asi-acpigen",
        body: "Нативная сборка EDK2 под тихий RELEASE-профиль (холодная загрузка 14,5 с на M4, 0 ошибок в Диспетчере устройств) и генерация таблиц MADT, PPTT, CPPC v3, GTDT, FADT, TPM2, MCFG и DSDT для живых целей M4 (T8132) и M2 (T8112), а также подготовленных профилей M4 Pro/Max, M1 и M2 Pro/Max.",
      },
      {
        tag: "WDK DRIVERS & 3D",
        title: "Драйверы ARM64 WDK, Honeykrisp Vulkan 1.4 и Aurora D3D11/12",
        body: "Нативные драйверы с чистым ядром core/ и ARM64 WDK: AppleAgxWddm 0.1.895.14 (G16G: Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW DWM, 10-бит P3 DCP, Pure-UMA), AppleAne 2.0.7.2 (NPU 0, 38 TOPS), AppleIsp 1.0.0.22, AppleAns 1.0.0.13, AppleWlanBt 1.0.0.36, AppleBt 1.0.0.25, AppleAudio 1.0.0.33, AppleInput 1.0.0.19 + AsiKbdBacklight и ApplePower 1.0.0.27.",
      },
    ],
    matrixHeading: "Честная матрица готовности подсистем",
    matrixCols: ["Подсистема", "Компоненты", "Текущий статус"],
    matrixRows: [
      [
        "Загрузка, EL2 и UEFI",
        "m1n1 EL2 (vGICv3, PSCI), тихий RELEASE EDK2 AsiWinPkg, asi-acpigen",
        "M4 live PASS (14,5 с холодная загрузка, 0 ошибок в Диспетчере устройств); M2 live PASS",
      ],
      [
        "3D GPU и дисплей",
        "M4: AppleAgxWddm 0.1.895.14 (G16G, Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW DWM, 10-бит P3 DCP, Pure-UMA); M2: AppleAgx 1.0.0.14 KMDOD",
        "M4 3D live PASS; M2 2D Retina live PASS (3D AppleAgxWddm 0.1.877.0 в доводке); внешний DP 1.4 (DCPext) пока не работает",
      ],
      [
        "NPU (Neural Engine)",
        "AppleAne 2.0.7.2 (MCDM NPU 0, 16 ядер, 38 TOPS)",
        "M4 live PASS (Copilot+/Recall не поддерживаются: 38 < 40 TOPS)",
      ],
      [
        "Камера (ISP)",
        "AppleIsp 1.0.0.22 (AVStream + Mesa NV12, HD/12 Мп)",
        "M4 live PASS",
      ],
      [
        "Внутренний NVMe",
        "AppleAns 1.0.0.13 (ANS2 NVMe) + Wave 12 TOCTOU-безопасный LBA-файрвол",
        "M4 и M2 live PASS (macOS APFS / Recovery / GPT физически изолированы)",
      ],
      [
        "Wi-Fi и Bluetooth",
        "AppleWlanBt 1.0.0.36 (Wi-Fi 6/6E, BCM4388/4387) + AppleBt 1.0.0.25 (Bluetooth 5.3)",
        "M4 и M2 live PASS",
      ],
      [
        "Звук и микрофоны",
        "AppleAudio 1.0.0.33 (ACX 6/4 динамика, разъём 3,5 мм, 3-микрофонный AOP DMIC)",
        "M4 и M2 live PASS",
      ],
      [
        "Ввод, датчики и подсветка",
        "AppleInput 1.0.0.19 (клавиатура MTP, трекпад Force Touch, ALS и крышка) + AsiKbdBacklight (FPWM1)",
        "M4 и M2 live PASS",
      ],
      [
        "Питание, CPPC и USB",
        "ApplePower 1.0.0.27 (CPPC v3 0,90–4,10 ГГц, батарея/термоконтроль, чистое выключение PMU), USB 2/3",
        "M4 и M2 live PASS; туннелирование PCIe USB4 / Thunderbolt 4/5 пока не работает",
      ],
      [
        "EL2 Security и FEAT_NV2",
        "Wave 12 (64 МиБ ChaCha20-Poly1305 Vault, DART lockdown, 16 КиБ W^X, fTPM 2.0 CRB, Secure Boot, Auth NVRAM, 4 МиБ RAMOOPS, Ed25519 A/B) + Wave 13 FEAT_NV2",
        "M4 загружено на железе; полные гейты BitLocker / отката A-B / WSL2 в развёртывании; HVCI требует WHQL",
      ],
    ],
    socHeading: "Поддерживаемые профили SoC и статус верификации",
    socRows: [
      {
        label: "Apple M4 (T8132 · MacBook Air 15\" Mac16,13)",
        value:
          "Основная живая цель · Wave 11–13 + тихий RELEASE UEFI · 14,5 с холодная загрузка · 0 ошибок в Диспетчере устройств · 3D GPU, NPU, камера, Wi-Fi/BT, звук, ввод, CPPC v3 (0,90–4,10 ГГц), EL2 security и FEAT_NV2",
      },
      {
        label: "Apple M2 (T8112 · MacBook Air 13\" Mac14,2)",
        value:
          "Проверено на железе · Нативная загрузка ANS2 NVMe, SMP/CPPC, Wi-Fi/BT, звук, MTP-ввод, питание/S0ix, 2D Retina KMDOD (AppleAgx 1.0.0.14); 3D AppleAgxWddm 0.1.877.0 в активной доводке",
      },
      {
        label: "Подготовлено (без живого запуска)",
        value:
          "M4 Max (T6041: живой дамп IODT 830/830 регистров + собранные DSDT/UEFI), M4 Pro (T6040), M1 (T8103), M2 Pro/Max (T6020/T6021)",
      },
      {
        label: "Пока не поддерживаются",
        value: "M1 Pro/Max/Ultra (T600x) и семейство M3 (T8122/T603x)",
      },
      {
        label: "Репозиторий и лицензии",
        value:
          "github.com/Nikita56792/asiwin · MIT (EDK2: BSD-2-Clause-Patent; EL2 security/NV2: GPL-2.0-or-later OR MIT) · Clean-room, без проприетарных бинарников Apple/Microsoft",
      },
    ],
    limitsHeading: "Ограничения и совместимость",
    limits: [
      {
        q: "Почему используется тонкий EL2-гипервизор, а не правка ядра Windows?",
        a: "Немодифицированная Windows 11 ARM64 требует контроллер ARM GICv3 (отсутствует в Apple AICv2/v3), строгую изоляцию между CPU Stage-2 и GPU UAT (VMID=0), а также аппаратную границу для защиты macOS. При этом CPU, NVMe, GPU, Wi-Fi/BT, звук и устройства ввода работают напрямую на железе без эмуляции.",
      },
      {
        q: "Как работают Hyper-V, WSL2, VBS/HVCI и BitLocker?",
        a: "На M4 движок вложенной виртуализации Wave 13 FEAT_NV2 уже загружается на реальном железе вместе с тихим RELEASE UEFI и стеком Wave 12 (fTPM 2.0 CRB, Secure Boot, аутентифицируемый NVRAM). Развёртывание Hyper-V, VBS и WSL2, а также полные многоперезагрузочные гейты BitLocker и отката Ed25519 A/B ещё продолжаются; HVCI (vsmlaunchtype auto) невозможен до получения WHQL-подписи драйверов.",
      },
      {
        q: "Что с подписью драйверов, играми и ядерными античитами?",
        a: "Драйверы пока имеют тестовую подпись (testsigning=on, без сертификации WHQL). На M4 пользовательские 3D-приложения и игры работают поверх AppleAgxWddm 0.1.895.14 (Vulkan 1.4 Honeykrisp, Direct3D 11 AuroraD3D11, Direct3D 12 AuroraD3D12 ARM64X), а x86/x64 user-mode программы транслируются через Prism. Ядерные античиты (Vanguard, EAC, BattlEye) без WHQL и testsigning=off не запускаются.",
      },
      {
        q: "Какие функции пока отсутствуют или недоступны принципиально?",
        a: "Внешний DisplayPort 1.4 (DCPext) и туннелирование PCIe по USB4 / Thunderbolt 4/5 пока не работают (обычные устройства USB 2 и USB 3 работают). Touch ID (Apple SEP) и аппаратный TSO на M4 недоступны постоянно из-за аппаратных границ, а Copilot+ и Recall не поддерживаются, поскольку 16-ядерный NPU M4 обеспечивает 38 TOPS при требовании от 40 TOPS.",
      },
    ],
    trademark:
      "Windows является товарным знаком Microsoft Corporation. Apple Silicon и macOS являются товарными знаками Apple Inc. AsiWin — независимый исследовательский проект, не аффилированный с Microsoft или Apple.",
  },
  en: {
    layersHeading: "Four-layer stack",
    layers: [
      {
        tag: "EL2 HYPERVISOR",
        title: "m1n1 Windows Mode & Wave 13 FEAT_NV2 engine",
        body: "Thin EL2 hypervisor with zero CPU/I/O emulation: vGICv3 over AICv2/v3, multi-cluster PSCI, Stage-2 isolation from GPU UAT (VMID=0), bare-metal handoff for ANS2/MTP/xHCI/PCIe, and the Wave 13 FEAT_NV2 nested virtualization engine booted live on M4 with quiet RELEASE UEFI (Hyper-V / VBS / WSL2 rollout; HVCI requires WHQL).",
      },
      {
        tag: "EL2 SECURITY (WAVE 12)",
        title: "macOS isolation, AEAD Vault, fTPM 2.0 & RAMOOPS",
        body: "TOCTOU-safe ANS2 LBA-firewall physically isolates macOS APFS, Recovery, and GPT partitions. Includes a 64 MiB ChaCha20-Poly1305 AEAD Vault, DART DMA lockdown, 16 KiB Stage-2 W^X, fTPM 2.0 CRB, Secure Boot, authenticated NVRAM, a 4 MiB RAMOOPS blackbox, and Ed25519 A/B rollback.",
      },
      {
        tag: "UEFI & ACPI",
        title: "Quiet RELEASE EDK2 AsiWinPkg + dynamic asi-acpigen",
        body: "Quiet RELEASE EDK2 build (14.5 s cold boot on M4, 0 Device Manager errors) paired with runtime MADT, PPTT, CPPC v3, GTDT, FADT, TPM2, MCFG, and DSDT generation for live targets M4 (T8132) and M2 (T8112) as well as staged M4 Pro/Max, M1, and M2 Pro/Max profiles.",
      },
      {
        tag: "WDK DRIVERS & 3D",
        title: "ARM64 WDK drivers, Honeykrisp Vulkan 1.4 & Aurora D3D11/12",
        body: "Freestanding C11 core/ + ARM64 WDK kernel drivers: AppleAgxWddm 0.1.895.14 (G16G: Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW DWM, 10-bit P3 DCP backlight, Pure-UMA), AppleAne 2.0.7.2 (NPU 0, 38 TOPS), AppleIsp 1.0.0.22, AppleAns 1.0.0.13, AppleWlanBt 1.0.0.36, AppleBt 1.0.0.25, AppleAudio 1.0.0.33, AppleInput 1.0.0.19 + AsiKbdBacklight, and ApplePower 1.0.0.27.",
      },
    ],
    matrixHeading: "Subsystem readiness matrix",
    matrixCols: ["Subsystem", "Components", "Current status"],
    matrixRows: [
      [
        "Boot, EL2 & UEFI",
        "m1n1 EL2 (vGICv3, PSCI), quiet RELEASE EDK2 AsiWinPkg, asi-acpigen",
        "M4 live PASS (14.5 s cold boot, 0 Device Manager errors); M2 live PASS",
      ],
      [
        "3D GPU & Display",
        "M4: AppleAgxWddm 0.1.895.14 (G16G, Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW DWM, 10-bit P3 DCP backlight, Pure-UMA); M2: AppleAgx 1.0.0.14 KMDOD",
        "M4 live 3D PASS; M2 live 2D Retina PASS (3D AppleAgxWddm 0.1.877.0 in bring-up); external DP 1.4 (DCPext) not yet working",
      ],
      [
        "NPU (Neural Engine)",
        "AppleAne 2.0.7.2 (MCDM NPU 0, 16-core, 38 TOPS)",
        "M4 live PASS (Copilot+/Recall unsupported: 38 < 40 TOPS)",
      ],
      [
        "Camera (ISP)",
        "AppleIsp 1.0.0.22 (AVStream + Mesa NV12, HD/12MP)",
        "M4 live PASS",
      ],
      [
        "Internal NVMe",
        "AppleAns 1.0.0.13 (ANS2 NVMe) + Wave 12 TOCTOU-safe LBA-firewall",
        "M4 & M2 live PASS (macOS APFS / Recovery / GPT physically isolated)",
      ],
      [
        "Wi-Fi & Bluetooth",
        "AppleWlanBt 1.0.0.36 (Wi-Fi 6/6E, BCM4388/4387) + AppleBt 1.0.0.25 (Bluetooth 5.3)",
        "M4 & M2 live PASS",
      ],
      [
        "Audio & Microphones",
        "AppleAudio 1.0.0.33 (ACX 6/4-speaker array, 3.5 mm jack, 3-mic AOP DMIC)",
        "M4 & M2 live PASS",
      ],
      [
        "Input, Sensors & Backlight",
        "AppleInput 1.0.0.19 (MTP keyboard, Force Touch touchpad, ALS & lid sensors) + AsiKbdBacklight (FPWM1)",
        "M4 & M2 live PASS",
      ],
      [
        "Power, CPPC & USB",
        "ApplePower 1.0.0.27 (CPPC v3 0.90–4.10 GHz, battery/thermals, clean PMU power-off), USB 2/3",
        "M4 & M2 live PASS; USB4 / Thunderbolt 4/5 PCIe tunneling not yet working",
      ],
      [
        "EL2 Security & FEAT_NV2",
        "Wave 12 (64 MiB ChaCha20-Poly1305 Vault, DART lockdown, 16 KiB W^X, fTPM 2.0 CRB, Secure Boot, Auth NVRAM, 4 MiB RAMOOPS, Ed25519 A/B) + Wave 13 FEAT_NV2",
        "M4 live-booted; full multi-reboot BitLocker / A-B rollback / WSL2 soak gates in rollout; HVCI requires WHQL",
      ],
    ],
    socHeading: "Supported SoC profiles & verification",
    socRows: [
      {
        label: "Apple M4 (T8132 · MacBook Air 15\" Mac16,13)",
        value:
          "Primary live-verified target · Wave 11–13 + quiet RELEASE UEFI · 14.5 s cold boot · 0 Device Manager errors · Full 3D GPU, NPU, Camera, Wi-Fi/BT, Audio, Input, CPPC v3 (0.90–4.10 GHz), EL2 security & FEAT_NV2",
      },
      {
        label: "Apple M2 (T8112 · MacBook Air 13\" Mac14,2)",
        value:
          "Live-verified · Native ANS2 NVMe boot, SMP/CPPC, Wi-Fi/BT, Audio, MTP Input, Power/S0ix, 2D Retina KMDOD (AppleAgx 1.0.0.14); 3D AppleAgxWddm 0.1.877.0 in active bring-up",
      },
      {
        label: "Staged (not yet live-booted)",
        value:
          "M4 Max (T6041: live IODT dump 830/830 regs + DSDT/UEFI built), M4 Pro (T6040), M1 (T8103), M2 Pro/Max (T6020/T6021)",
      },
      {
        label: "Not yet supported",
        value: "M1 Pro/Max/Ultra (T600x) and M3 family (T8122/T603x)",
      },
      {
        label: "Repository & licensing",
        value:
          "github.com/Nikita56792/asiwin · MIT (EDK2: BSD-2-Clause-Patent; EL2 security/NV2: GPL-2.0-or-later OR MIT) · Clean-room, zero proprietary Apple/Microsoft binaries",
      },
    ],
    limitsHeading: "Constraints & compatibility",
    limits: [
      {
        q: "Why a thin EL2 hypervisor instead of patching the Windows kernel?",
        a: "Unmodified Windows 11 ARM64 requires ARM GICv3 (absent on Apple AICv2/v3), strict isolation between CPU Stage-2 tables and GPU UAT (VMID=0), and hardware-enforced boundaries protecting macOS storage. CPU, NVMe, GPU, Wi-Fi/BT, audio, and input run natively on bare metal with zero emulation.",
      },
      {
        q: "What is the status of Hyper-V, WSL2, VBS/HVCI, and BitLocker?",
        a: "On M4, the Wave 13 FEAT_NV2 nested virtualization engine boots live with quiet RELEASE UEFI alongside Wave 12 fTPM 2.0 CRB, Secure Boot, and authenticated NVRAM. Hyper-V, VBS, and WSL2 rollout plus full multi-reboot BitLocker and Ed25519 A/B rollback soak gates are still in progress; HVCI (vsmlaunchtype auto) requires WHQL-signed drivers.",
      },
      {
        q: "What about driver signing, games, and kernel anti-cheats?",
        a: "Drivers are currently test-signed (testsigning=on, no WHQL signing yet). On M4, user-mode 3D apps and games run on AppleAgxWddm 0.1.895.14 via Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11), and Direct3D 12 (AuroraD3D12 ARM64X), with x86/x64 user-mode apps translated by Prism. Kernel-mode anti-cheats (Vanguard, EAC, BattlEye) do not run without WHQL signing and testsigning=off.",
      },
      {
        q: "Which features are still missing or permanently unavailable?",
        a: "External DisplayPort 1.4 (DCPext) and USB4 / Thunderbolt 4/5 PCIe tunneling do not work yet (standard USB 2/3 devices work). Touch ID (Apple SEP) and M4 hardware TSO are permanently unavailable due to hardware boundaries, and Copilot+/Recall is unsupported because the 16-core M4 NPU delivers 38 TOPS (< 40 TOPS requirement).",
      },
    ],
    trademark:
      "Windows is a trademark of Microsoft Corporation. Apple Silicon and macOS are trademarks of Apple Inc. AsiWin is an independent open-source R&D project, not affiliated with Microsoft or Apple.",
  },
  de: {
    layersHeading: "Vier-Schichten-Stack",
    layers: [
      {
        tag: "EL2 HYPERVISOR",
        title: "m1n1 Windows Mode & Wave-13-FEAT_NV2-Engine",
        body: "Dünner EL2-Hypervisor ohne CPU-/I/O-Emulation: vGICv3 über AICv2/v3, Multi-Cluster-PSCI, Stage-2-Isolation von GPU UAT (VMID=0), Bare-Metal-Handoff für ANS2/MTP/xHCI/PCIe sowie die Wave-13-FEAT_NV2-Nested-Virtualisierungs-Engine, live auf M4 mit leisem RELEASE-UEFI gebootet (Hyper-V/VBS/WSL2-Rollout; HVCI erfordert WHQL).",
      },
      {
        tag: "EL2-SICHERHEIT (WAVE 12)",
        title: "macOS-Isolation, AEAD Vault, fTPM 2.0 & RAMOOPS",
        body: "TOCTOU-sichere ANS2-LBA-Firewall trennt macOS APFS, Recovery und GPT physisch ab. Enthält 64 MiB ChaCha20-Poly1305 AEAD Vault, DART-DMA-Lockdown, 16-KiB-Stage-2-W^X, fTPM 2.0 CRB, Secure Boot, authentifiziertes NVRAM, 4 MiB RAMOOPS-Blackbox und Ed25519-A/B-Rollback.",
      },
      {
        tag: "UEFI & ACPI",
        title: "Leises RELEASE EDK2 AsiWinPkg + dynamisches asi-acpigen",
        body: "Leiser RELEASE-EDK2-Build (14,5 s Kaltstart auf M4, 0 Fehler im Geräte-Manager) mit Laufzeit-ACPI (MADT, PPTT, CPPC v3, GTDT, FADT, TPM2, MCFG, DSDT) für die Live-Ziele M4 (T8132) und M2 (T8112) sowie vorbereitete Profile für M4 Pro/Max, M1 und M2 Pro/Max.",
      },
      {
        tag: "WDK-TREIBER & 3D",
        title: "ARM64-WDK-Treiber, Honeykrisp Vulkan 1.4 & Aurora D3D11/12",
        body: "Freestanding-C11-core/ + ARM64-WDK-Treiber: AppleAgxWddm 0.1.895.14 (G16G: Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW-DWM, 10-Bit-P3-DCP-Backlight, Pure-UMA), AppleAne 2.0.7.2 (NPU 0, 38 TOPS), AppleIsp 1.0.0.22, AppleAns 1.0.0.13, AppleWlanBt 1.0.0.36, AppleBt 1.0.0.25, AppleAudio 1.0.0.33, AppleInput 1.0.0.19 + AsiKbdBacklight und ApplePower 1.0.0.27.",
      },
    ],
    matrixHeading: "Statusmatrix der Subsysteme",
    matrixCols: ["Subsystem", "Komponenten", "Aktueller Status"],
    matrixRows: [
      [
        "Boot, EL2 & UEFI",
        "m1n1 EL2 (vGICv3, PSCI), leises RELEASE EDK2 AsiWinPkg, asi-acpigen",
        "M4 Live PASS (14,5 s Kaltstart, 0 Fehler im Geräte-Manager); M2 Live PASS",
      ],
      [
        "3D-GPU & Display",
        "M4: AppleAgxWddm 0.1.895.14 (G16G, Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW-DWM, 10-Bit-P3-DCP, Pure-UMA); M2: AppleAgx 1.0.0.14 KMDOD",
        "M4 3D Live PASS; M2 2D Retina Live PASS (3D AppleAgxWddm 0.1.877.0 im Bring-up); externes DP 1.4 (DCPext) noch nicht funktionsfähig",
      ],
      [
        "NPU (Neural Engine)",
        "AppleAne 2.0.7.2 (MCDM NPU 0, 16 Kerne, 38 TOPS)",
        "M4 Live PASS (Copilot+/Recall nicht unterstützt: 38 < 40 TOPS)",
      ],
      [
        "Kamera (ISP)",
        "AppleIsp 1.0.0.22 (AVStream + Mesa NV12, HD/12 MP)",
        "M4 Live PASS",
      ],
      [
        "Interne NVMe",
        "AppleAns 1.0.0.13 (ANS2 NVMe) + Wave-12-TOCTOU-sichere LBA-Firewall",
        "M4 & M2 Live PASS (macOS APFS / Recovery / GPT physisch isoliert)",
      ],
      [
        "WLAN & Bluetooth",
        "AppleWlanBt 1.0.0.36 (WLAN 6/6E, BCM4388/4387) + AppleBt 1.0.0.25 (Bluetooth 5.3)",
        "M4 & M2 Live PASS",
      ],
      [
        "Audio & Mikrofone",
        "AppleAudio 1.0.0.33 (ACX 6/4-Lautsprecher, 3,5-mm-Klinke, 3-Mikrofon-AOP-DMIC)",
        "M4 & M2 Live PASS",
      ],
      [
        "Eingabe, Sensoren & Licht",
        "AppleInput 1.0.0.19 (MTP-Tastatur, Force-Touch-Trackpad, ALS & Deckel) + AsiKbdBacklight (FPWM1)",
        "M4 & M2 Live PASS",
      ],
      [
        "Energie, CPPC & USB",
        "ApplePower 1.0.0.27 (CPPC v3 0,90–4,10 GHz, Akku/Thermik, PMU-Abschaltung), USB 2/3",
        "M4 & M2 Live PASS; USB4- / Thunderbolt-4/5-PCIe-Tunneling noch nicht funktionsfähig",
      ],
      [
        "EL2-Sicherheit & FEAT_NV2",
        "Wave 12 (64 MiB ChaCha20-Poly1305 Vault, DART-Lockdown, 16 KiB W^X, fTPM 2.0 CRB, Secure Boot, Auth-NVRAM, 4 MiB RAMOOPS, Ed25519 A/B) + Wave 13 FEAT_NV2",
        "M4 live gebootet; vollständige Multi-Reboot-Gates für BitLocker / A-B-Rollback / WSL2 im Rollout; HVCI erfordert WHQL",
      ],
    ],
    socHeading: "Unterstützte SoC-Profile & Verifikation",
    socRows: [
      {
        label: "Apple M4 (T8132 · MacBook Air 15\" Mac16,13)",
        value:
          "Primäres Live-Ziel · Wave 11–13 + leises RELEASE-UEFI · 14,5 s Kaltstart · 0 Geräte-Manager-Fehler · 3D-GPU, NPU, Kamera, WLAN/BT, Audio, Eingabe, CPPC v3 (0,90–4,10 GHz), EL2-Sicherheit & FEAT_NV2",
      },
      {
        label: "Apple M2 (T8112 · MacBook Air 13\" Mac14,2)",
        value:
          "Live verifiziert · Nativer ANS2-NVMe-Boot, SMP/CPPC, WLAN/BT, Audio, MTP-Eingabe, Energie/S0ix, 2D-Retina-KMDOD (AppleAgx 1.0.0.14); 3D AppleAgxWddm 0.1.877.0 im aktiven Bring-up",
      },
      {
        label: "Vorbereitet (noch nicht live gebootet)",
        value:
          "M4 Max (T6041: Live-IODT-Dump 830/830 Register + DSDT/UEFI gebaut), M4 Pro (T6040), M1 (T8103), M2 Pro/Max (T6020/T6021)",
      },
      {
        label: "Noch nicht unterstützt",
        value: "M1 Pro/Max/Ultra (T600x) und M3-Familie (T8122/T603x)",
      },
      {
        label: "Repository & Lizenzen",
        value:
          "github.com/Nikita56792/asiwin · MIT (EDK2: BSD-2-Clause-Patent; EL2-Security/NV2: GPL-2.0-or-later OR MIT) · Clean-Room, keine proprietären Apple-/Microsoft-Binärdateien",
      },
    ],
    limitsHeading: "Grenzen & Kompatibilität",
    limits: [
      {
        q: "Warum ein dünner EL2-Hypervisor statt Kernel-Patches?",
        a: "Unmodifiziertes Windows 11 ARM64 setzt ARM GICv3 voraus (fehlt in Apple AICv2/v3), erfordert eine klare Trennung zwischen CPU-Stage-2 und GPU-UAT (VMID=0) sowie hardwareseitigen Schutz für macOS. CPU, NVMe, GPU, WLAN/BT, Audio und Eingabegeräte laufen ohne Emulation nativ auf der Hardware.",
      },
      {
        q: "Wie ist der Stand von Hyper-V, WSL2, VBS/HVCI und BitLocker?",
        a: "Auf M4 startet die Wave-13-FEAT_NV2-Engine bereits live mit leisem RELEASE-UEFI zusammen mit Wave-12-fTPM 2.0 CRB, Secure Boot und authentifiziertem NVRAM. Der Rollout von Hyper-V, VBS und WSL2 sowie vollständige Multi-Reboot-Gates für BitLocker und Ed25519-A/B-Rollback laufen noch; HVCI (vsmlaunchtype auto) setzt WHQL-signierte Treiber voraus.",
      },
      {
        q: "Wie sieht es mit Treibersignierung, Spielen und Anti-Cheat aus?",
        a: "Die Treiber sind aktuell testsigniert (testsigning=on, noch ohne WHQL). Auf M4 laufen 3D-User-Mode-Apps und Spiele über AppleAgxWddm 0.1.895.14 (Vulkan 1.4 Honeykrisp, Direct3D 11 AuroraD3D11, Direct3D 12 AuroraD3D12 ARM64X), x86/x64-User-Mode-Apps über Prism. Kernel-Anti-Cheats (Vanguard, EAC, BattlEye) laufen ohne WHQL und testsigning=off noch nicht.",
      },
      {
        q: "Welche Funktionen fehlen noch oder sind dauerhaft ausgeschlossen?",
        a: "Externes DisplayPort 1.4 (DCPext) und USB4- / Thunderbolt-4/5-PCIe-Tunneling funktionieren noch nicht (reguläre USB-2/3-Geräte funktionieren). Touch ID (Apple SEP) und M4-Hardware-TSO sind hardwarebedingt dauerhaft nicht verfügbar; Copilot+/Recall wird mangels 40 TOPS (M4 ANE: 38 TOPS) nicht unterstützt.",
      },
    ],
    trademark:
      "Windows ist eine Marke der Microsoft Corporation. Apple Silicon und macOS sind Marken der Apple Inc. AsiWin ist ein unabhängiges Forschungsprojekt ohne Verbindung zu Microsoft oder Apple.",
  },
  fr: {
    layersHeading: "Pile en quatre couches",
    layers: [
      {
        tag: "HYPERVISEUR EL2",
        title: "m1n1 mode Windows et moteur FEAT_NV2 (Wave 13)",
        body: "Hyperviseur EL2 léger sans émulation CPU/E/S : vGICv3 sur AICv2/v3, PSCI multi-cluster, isolation Stage-2 par rapport au GPU UAT (VMID=0), handoff bare-metal ANS2/MTP/xHCI/PCIe et moteur de virtualisation imbriquée Wave 13 FEAT_NV2 démarré sur M4 réel avec UEFI RELEASE silencieux (déploiement Hyper-V / VBS / WSL2 ; HVCI exige WHQL).",
      },
      {
        tag: "SÉCURITÉ EL2 (WAVE 12)",
        title: "Isolation macOS, coffre AEAD, fTPM 2.0 et RAMOOPS",
        body: "Pare-feu LBA ANS2 sûr contre TOCTOU isolant physiquement les partitions macOS APFS, Recovery et GPT. Inclut un coffre AEAD ChaCha20-Poly1305 de 64 Mio, le verrouillage DMA DART, Stage-2 W^X 16 Kio, fTPM 2.0 CRB, Secure Boot, NVRAM authentifiée, boîte noire RAMOOPS 4 Mio et retour A/B Ed25519.",
      },
      {
        tag: "UEFI & ACPI",
        title: "EDK2 AsiWinPkg RELEASE silencieux + asi-acpigen dynamique",
        body: "Compilation EDK2 RELEASE silencieuse (démarrage à froid 14,5 s sur M4, 0 erreur dans le Gestionnaire de périphériques) avec génération dynamique MADT, PPTT, CPPC v3, GTDT, FADT, TPM2, MCFG et DSDT pour les cibles réelles M4 (T8132) et M2 (T8112) ainsi que les profils préparés M4 Pro/Max, M1 et M2 Pro/Max.",
      },
      {
        tag: "PILOTES WDK & 3D",
        title: "Pilotes ARM64 WDK, Honeykrisp Vulkan 1.4 et Aurora D3D11/12",
        body: "Cœur C11 freestanding core/ + pilotes ARM64 WDK : AppleAgxWddm 0.1.895.14 (G16G : Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, DWM matériel, DCP P3 10 bits, Pure-UMA), AppleAne 2.0.7.2 (NPU 0, 38 TOPS), AppleIsp 1.0.0.22, AppleAns 1.0.0.13, AppleWlanBt 1.0.0.36, AppleBt 1.0.0.25, AppleAudio 1.0.0.33, AppleInput 1.0.0.19 + AsiKbdBacklight et ApplePower 1.0.0.27.",
      },
    ],
    matrixHeading: "Matrice d’avancement des sous-systèmes",
    matrixCols: ["Sous-système", "Composants", "Statut actuel"],
    matrixRows: [
      [
        "Démarrage, EL2 et UEFI",
        "m1n1 EL2 (vGICv3, PSCI), EDK2 AsiWinPkg RELEASE silencieux, asi-acpigen",
        "M4 réel PASS (14,5 s à froid, 0 erreur Gestionnaire de périphériques) ; M2 réel PASS",
      ],
      [
        "GPU 3D et affichage",
        "M4 : AppleAgxWddm 0.1.895.14 (G16G, Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, DWM matériel, DCP P3 10 bits, Pure-UMA) ; M2 : AppleAgx 1.0.0.14 KMDOD",
        "M4 3D réel PASS ; M2 2D Retina réel PASS (3D AppleAgxWddm 0.1.877.0 en mise au point) ; DP 1.4 externe (DCPext) non fonctionnel",
      ],
      [
        "NPU (Neural Engine)",
        "AppleAne 2.0.7.2 (MCDM NPU 0, 16 cœurs, 38 TOPS)",
        "M4 réel PASS (Copilot+/Recall non pris en charge : 38 < 40 TOPS)",
      ],
      [
        "Caméra (ISP)",
        "AppleIsp 1.0.0.22 (AVStream + Mesa NV12, HD/12 Mpx)",
        "M4 réel PASS",
      ],
      [
        "NVMe interne",
        "AppleAns 1.0.0.13 (ANS2 NVMe) + pare-feu LBA TOCTOU-safe Wave 12",
        "M4 et M2 réels PASS (macOS APFS / Recovery / GPT isolés physiquement)",
      ],
      [
        "Wi-Fi et Bluetooth",
        "AppleWlanBt 1.0.0.36 (Wi-Fi 6/6E, BCM4388/4387) + AppleBt 1.0.0.25 (Bluetooth 5.3)",
        "M4 et M2 réels PASS",
      ],
      [
        "Audio et microphones",
        "AppleAudio 1.0.0.33 (ACX 6/4 haut-parleurs, jack 3,5 mm, 3 micros AOP DMIC)",
        "M4 et M2 réels PASS",
      ],
      [
        "Entrées, capteurs et clavier",
        "AppleInput 1.0.0.19 (clavier MTP, pavé Force Touch, ALS et capot) + AsiKbdBacklight (FPWM1)",
        "M4 et M2 réels PASS",
      ],
      [
        "Énergie, CPPC et USB",
        "ApplePower 1.0.0.27 (CPPC v3 0,90–4,10 GHz, batterie/thermique, extinction PMU propre), USB 2/3",
        "M4 et M2 réels PASS ; tunnel PCIe USB4 / Thunderbolt 4/5 non fonctionnel",
      ],
      [
        "Sécurité EL2 et FEAT_NV2",
        "Wave 12 (coffre ChaCha20-Poly1305 64 Mio, verrouillage DART, W^X 16 Kio, fTPM 2.0 CRB, Secure Boot, NVRAM auth, RAMOOPS 4 Mio, Ed25519 A/B) + Wave 13 FEAT_NV2",
        "Démarré sur M4 réel ; validations complètes BitLocker / retour A-B / WSL2 en cours ; HVCI exige WHQL",
      ],
    ],
    socHeading: "Profils SoC et état de vérification",
    socRows: [
      {
        label: "Apple M4 (T8132 · MacBook Air 15\" Mac16,13)",
        value:
          "Cible principale vérifiée · Wave 11–13 + UEFI RELEASE silencieux · 14,5 s à froid · 0 erreur · GPU 3D, NPU, caméra, Wi-Fi/BT, audio, entrées, CPPC v3 (0,90–4,10 GHz), sécurité EL2 et FEAT_NV2",
      },
      {
        label: "Apple M2 (T8112 · MacBook Air 13\" Mac14,2)",
        value:
          "Vérifié sur matériel · Démarrage NVMe ANS2 natif, SMP/CPPC, Wi-Fi/BT, audio, entrées MTP, énergie/S0ix, 2D Retina KMDOD (AppleAgx 1.0.0.14) ; 3D AppleAgxWddm 0.1.877.0 en cours",
      },
      {
        label: "Préparés (non encore démarrés)",
        value:
          "M4 Max (T6041 : dump IODT réel 830/830 registres + DSDT/UEFI compilés), M4 Pro (T6040), M1 (T8103), M2 Pro/Max (T6020/T6021)",
      },
      {
        label: "Non pris en charge pour l’instant",
        value: "M1 Pro/Max/Ultra (T600x) et famille M3 (T8122/T603x)",
      },
      {
        label: "Dépôt et licences",
        value:
          "github.com/Nikita56792/asiwin · MIT (EDK2 : BSD-2-Clause-Patent ; sécurité EL2/NV2 : GPL-2.0-or-later OR MIT) · Clean-room, aucun binaire Apple/Microsoft",
      },
    ],
    limitsHeading: "Limites et compatibilité",
    limits: [
      {
        q: "Pourquoi un hyperviseur EL2 plutôt qu’un noyau Windows modifié ?",
        a: "Windows 11 ARM64 non modifié exige ARM GICv3 (absent d’Apple AICv2/v3), l’isolation stricte entre Stage-2 CPU et GPU UAT (VMID=0), ainsi qu’une frontière matérielle protégeant macOS. CPU, NVMe, GPU, Wi-Fi/BT, audio et entrées tournent en bare-metal sans émulation.",
      },
      {
        q: "Quel est l’état de Hyper-V, WSL2, VBS/HVCI et BitLocker ?",
        a: "Sur M4, le moteur de virtualisation imbriquée Wave 13 FEAT_NV2 démarre déjà sur matériel réel avec UEFI RELEASE silencieux et la sécurité Wave 12 (fTPM 2.0 CRB, Secure Boot, NVRAM authentifiée). Le déploiement Hyper-V/VBS/WSL2 et les tests complets multi-redémarrages BitLocker et retour A/B Ed25519 se poursuivent ; HVCI (vsmlaunchtype auto) nécessite la signature WHQL.",
      },
      {
        q: "Qu’en est-il de la signature des pilotes, des jeux et des anti-triches ?",
        a: "Les pilotes sont actuellement signés pour test (testsigning=on, sans WHQL). Sur M4, les applications 3D et jeux espace utilisateur tournent sur AppleAgxWddm 0.1.895.14 via Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11) et Direct3D 12 (AuroraD3D12 ARM64X), et les apps x86/x64 via Prism. Les anti-triches noyau (Vanguard, EAC, BattlEye) ne fonctionnent pas sans signature WHQL et testsigning=off.",
      },
      {
        q: "Quelles fonctions manquent encore ou restent définitivement impossibles ?",
        a: "DisplayPort 1.4 externe (DCPext) et le tunnel PCIe USB4 / Thunderbolt 4/5 ne fonctionnent pas encore (les périphériques USB 2/3 standard fonctionnent). Touch ID (Apple SEP) et le TSO matériel du M4 sont définitivement inaccessibles pour des raisons matérielles, et Copilot+/Recall n’est pas pris en charge (38 TOPS < 40 TOPS).",
      },
    ],
    trademark:
      "Windows est une marque de Microsoft Corporation. Apple Silicon et macOS sont des marques d'Apple Inc. AsiWin est un projet de R&D indépendant, non affilié à Microsoft ni à Apple.",
  },
  es: {
    layersHeading: "Pila de cuatro capas",
    layers: [
      {
        tag: "HIPERVISOR EL2",
        title: "m1n1 modo Windows y motor FEAT_NV2 (Wave 13)",
        body: "Hipervisor EL2 ligero sin emulación de CPU/E/S: vGICv3 sobre AICv2/v3, PSCI multiclúster, aislamiento Stage-2 respecto a GPU UAT (VMID=0), handoff bare-metal para ANS2/MTP/xHCI/PCIe y motor de virtualización anidada Wave 13 FEAT_NV2 arrancado en M4 real con UEFI RELEASE silencioso (despliegue Hyper-V / VBS / WSL2; HVCI requiere WHQL).",
      },
      {
        tag: "SEGURIDAD EL2 (WAVE 12)",
        title: "Aislamiento de macOS, bóveda AEAD, fTPM 2.0 y RAMOOPS",
        body: "Cortafuegos LBA ANS2 seguro frente a TOCTOU que aísla físicamente las particiones macOS APFS, Recovery y GPT. Incluye bóveda AEAD ChaCha20-Poly1305 de 64 MiB, bloqueo DMA DART, Stage-2 W^X de 16 KiB, fTPM 2.0 CRB, Secure Boot, NVRAM autenticada, caja negra RAMOOPS de 4 MiB y reversión A/B Ed25519.",
      },
      {
        tag: "UEFI Y ACPI",
        title: "EDK2 AsiWinPkg RELEASE silencioso + asi-acpigen dinámico",
        body: "Compilación EDK2 RELEASE silenciosa (arranque en frío de 14,5 s en M4, 0 errores en el Administrador de dispositivos) y generación dinámica de tablas MADT, PPTT, CPPC v3, GTDT, FADT, TPM2, MCFG y DSDT para los objetivos reales M4 (T8132) y M2 (T8112), además de perfiles preparados para M4 Pro/Max, M1 y M2 Pro/Max.",
      },
      {
        tag: "DRIVERS WDK Y 3D",
        title: "Controladores ARM64 WDK, Honeykrisp Vulkan 1.4 y Aurora D3D11/12",
        body: "Núcleo C11 freestanding core/ + controladores ARM64 WDK: AppleAgxWddm 0.1.895.14 (G16G: Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, DWM por hardware, DCP P3 de 10 bits, Pure-UMA), AppleAne 2.0.7.2 (NPU 0, 38 TOPS), AppleIsp 1.0.0.22, AppleAns 1.0.0.13, AppleWlanBt 1.0.0.36, AppleBt 1.0.0.25, AppleAudio 1.0.0.33, AppleInput 1.0.0.19 + AsiKbdBacklight y ApplePower 1.0.0.27.",
      },
    ],
    matrixHeading: "Matriz de estado de subsistemas",
    matrixCols: ["Subsistema", "Componentes", "Estado actual"],
    matrixRows: [
      [
        "Arranque, EL2 y UEFI",
        "m1n1 EL2 (vGICv3, PSCI), EDK2 AsiWinPkg RELEASE silencioso, asi-acpigen",
        "M4 real PASS (14,5 s arranque en frío, 0 errores en Administrador de dispositivos); M2 real PASS",
      ],
      [
        "GPU 3D y pantalla",
        "M4: AppleAgxWddm 0.1.895.14 (G16G, Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, DWM por hardware, DCP P3 10 bits, Pure-UMA); M2: AppleAgx 1.0.0.14 KMDOD",
        "M4 3D real PASS; M2 2D Retina real PASS (3D AppleAgxWddm 0.1.877.0 en puesta en marcha); DP 1.4 externo (DCPext) aún sin funcionar",
      ],
      [
        "NPU (Neural Engine)",
        "AppleAne 2.0.7.2 (MCDM NPU 0, 16 núcleos, 38 TOPS)",
        "M4 real PASS (Copilot+/Recall no compatibles: 38 < 40 TOPS)",
      ],
      [
        "Cámara (ISP)",
        "AppleIsp 1.0.0.22 (AVStream + Mesa NV12, HD/12 MP)",
        "M4 real PASS",
      ],
      [
        "NVMe interno",
        "AppleAns 1.0.0.13 (ANS2 NVMe) + cortafuegos LBA Wave 12 seguro frente a TOCTOU",
        "M4 y M2 reales PASS (macOS APFS / Recovery / GPT aislados físicamente)",
      ],
      [
        "Wi-Fi y Bluetooth",
        "AppleWlanBt 1.0.0.36 (Wi-Fi 6/6E, BCM4388/4387) + AppleBt 1.0.0.25 (Bluetooth 5.3)",
        "M4 y M2 reales PASS",
      ],
      [
        "Audio y micrófonos",
        "AppleAudio 1.0.0.33 (ACX 6/4 altavoces, conector 3,5 mm, 3 micrófonos AOP DMIC)",
        "M4 y M2 reales PASS",
      ],
      [
        "Entrada, sensores y luz",
        "AppleInput 1.0.0.19 (teclado MTP, trackpad Force Touch, ALS y tapa) + AsiKbdBacklight (FPWM1)",
        "M4 y M2 reales PASS",
      ],
      [
        "Energía, CPPC y USB",
        "ApplePower 1.0.0.27 (CPPC v3 0,90–4,10 GHz, batería/térmica, apagado limpio PMU), USB 2/3",
        "M4 y M2 reales PASS; túnel PCIe USB4 / Thunderbolt 4/5 aún sin funcionar",
      ],
      [
        "Seguridad EL2 y FEAT_NV2",
        "Wave 12 (bóveda ChaCha20-Poly1305 64 MiB, bloqueo DART, W^X 16 KiB, fTPM 2.0 CRB, Secure Boot, NVRAM auth, RAMOOPS 4 MiB, Ed25519 A/B) + Wave 13 FEAT_NV2",
        "Arrancado en M4 real; pruebas completas de BitLocker / reversión A-B / WSL2 en despliegue; HVCI requiere WHQL",
      ],
    ],
    socHeading: "Perfiles SoC y estado de verificación",
    socRows: [
      {
        label: "Apple M4 (T8132 · MacBook Air 15\" Mac16,13)",
        value:
          "Objetivo principal verificado · Wave 11–13 + UEFI RELEASE silencioso · 14,5 s arranque en frío · 0 errores · GPU 3D, NPU, cámara, Wi-Fi/BT, audio, entrada, CPPC v3 (0,90–4,10 GHz), seguridad EL2 y FEAT_NV2",
      },
      {
        label: "Apple M2 (T8112 · MacBook Air 13\" Mac14,2)",
        value:
          "Verificado en hardware · Arranque NVMe ANS2 nativo, SMP/CPPC, Wi-Fi/BT, audio, entrada MTP, energía/S0ix, KMDOD Retina 2D (AppleAgx 1.0.0.14); 3D AppleAgxWddm 0.1.877.0 en puesta en marcha",
      },
      {
        label: "Preparados (sin arranque real)",
        value:
          "M4 Max (T6041: volcado IODT real de 830/830 registros + DSDT/UEFI compilados), M4 Pro (T6040), M1 (T8103), M2 Pro/Max (T6020/T6021)",
      },
      {
        label: "Aún no compatibles",
        value: "M1 Pro/Max/Ultra (T600x) y familia M3 (T8122/T603x)",
      },
      {
        label: "Repositorio y licencias",
        value:
          "github.com/Nikita56792/asiwin · MIT (EDK2: BSD-2-Clause-Patent; seguridad EL2/NV2: GPL-2.0-or-later OR MIT) · Clean-room, cero binarios propietarios de Apple o Microsoft",
      },
    ],
    limitsHeading: "Limitaciones y compatibilidad",
    limits: [
      {
        q: "¿Por qué un hipervisor EL2 ligero en lugar de parchear Windows?",
        a: "Windows 11 ARM64 sin modificar exige ARM GICv3 (ausente en Apple AICv2/v3), aislamiento estricto entre Stage-2 de CPU y GPU UAT (VMID=0), y fronteras por hardware para proteger macOS. CPU, NVMe, GPU, Wi-Fi/BT, audio y entrada se ejecutan directamente en hardware sin emulación.",
      },
      {
        q: "¿Cuál es el estado de Hyper-V, WSL2, VBS/HVCI y BitLocker?",
        a: "En M4, el motor de virtualización anidada Wave 13 FEAT_NV2 ya arranca en hardware real junto con UEFI RELEASE silencioso y la seguridad Wave 12 (fTPM 2.0 CRB, Secure Boot y NVRAM autenticada). El despliegue de Hyper-V, VBS y WSL2, así como las pruebas multirreinicio de BitLocker y reversión A/B Ed25519, siguen en curso; HVCI (vsmlaunchtype auto) exige controladores con firma WHQL.",
      },
      {
        q: "¿Qué ocurre con la firma de controladores, juegos y antitrampas?",
        a: "Los controladores usan firma de prueba (testsigning=on, sin WHQL todavía). En M4, las apps 3D y juegos de usuario corren sobre AppleAgxWddm 0.1.895.14 con Vulkan 1.4 (Honeykrisp), Direct3D 11 (AuroraD3D11) y Direct3D 12 (AuroraD3D12 ARM64X), y las apps x86/x64 de usuario usan Prism. Los antitrampas de núcleo (Vanguard, EAC, BattlEye) no funcionan sin WHQL y testsigning=off.",
      },
      {
        q: "¿Qué funciones faltan todavía o son imposibles por hardware?",
        a: "DisplayPort 1.4 externo (DCPext) y el túnel PCIe por USB4 / Thunderbolt 4/5 aún no funcionan (los dispositivos USB 2/3 sí funcionan). Touch ID (Apple SEP) y el TSO por hardware del M4 no están disponibles de forma permanente por límites físicos; Copilot+/Recall no es compatible porque la NPU M4 de 16 núcleos ofrece 38 TOPS (< 40 TOPS).",
      },
    ],
    trademark:
      "Windows es una marca registrada de Microsoft Corporation. Apple Silicon y macOS son marcas de Apple Inc. AsiWin es un proyecto independiente de I+D, no afiliado a Microsoft ni a Apple.",
  },
  ja: {
    layersHeading: "4 層アーキテクチャ",
    layers: [
      {
        tag: "EL2 ハイパーバイザ",
        title: "m1n1 Windows モードと Wave 13 FEAT_NV2 エンジン",
        body: "CPU/I/O エミュレーションなしの軽量 EL2 ハイパーバイザ。AICv2/v3 上の vGICv3、マルチクラスタ PSCI、GPU UAT（VMID=0）からの Stage-2 分離、ANS2/MTP/xHCI/PCIe のベアメタル引き渡しに加え、静音 RELEASE UEFI とともに M4 実機で起動した Wave 13 FEAT_NV2 ネスト仮想化エンジンを実装（Hyper-V / VBS / WSL2 を段階検証中、HVCI には WHQL が必要）。",
      },
      {
        tag: "EL2 セキュリティ (WAVE 12)",
        title: "macOS 分離・AEAD Vault・fTPM 2.0・RAMOOPS",
        body: "macOS の APFS・Recovery・GPT を物理分離する TOCTOU 耐性 ANS2 LBA ファイアウォールを実装。64 MiB ChaCha20-Poly1305 AEAD Vault、DART DMA ロックダウン、16 KiB Stage-2 W^X、fTPM 2.0 CRB、Secure Boot、認証付き NVRAM、4 MiB RAMOOPS ブラックボックス、Ed25519 A/B ロールバックを備えます。",
      },
      {
        tag: "UEFI & ACPI",
        title: "静音 RELEASE EDK2 AsiWinPkg + 動的 asi-acpigen",
        body: "静音 RELEASE 構成の EDK2 ビルド（M4 コールドブート 14.5 秒、デバイスマネージャーエラー 0 件）と、M4（T8132）・M2（T8112）実機ターゲットおよび準備済みプロファイル（M4 Pro/Max・M1・M2 Pro/Max）向けの MADT・PPTT・CPPC v3・GTDT・FADT・TPM2・MCFG・DSDT 動的生成。",
      },
      {
        tag: "WDK ドライバ & 3D",
        title: "ARM64 WDK ドライバ・Honeykrisp Vulkan 1.4・Aurora D3D11/12",
        body: "独立 C11 core/ + ARM64 WDK ドライバ群：AppleAgxWddm 0.1.895.14（G16G：Vulkan 1.4 Honeykrisp・AuroraD3D11・AuroraD3D12 ARM64X・DirectScanout/MPO3・HW DWM・10-bit P3 DCP バックライト・Pure-UMA）、AppleAne 2.0.7.2（NPU 0・38 TOPS）、AppleIsp 1.0.0.22、AppleAns 1.0.0.13、AppleWlanBt 1.0.0.36、AppleBt 1.0.0.25、AppleAudio 1.0.0.33、AppleInput 1.0.0.19 + AsiKbdBacklight、ApplePower 1.0.0.27。",
      },
    ],
    matrixHeading: "サブシステム対応状況",
    matrixCols: ["サブシステム", "構成要素", "現在の状況"],
    matrixRows: [
      [
        "起動・EL2・UEFI",
        "m1n1 EL2 (vGICv3, PSCI), 静音 RELEASE EDK2 AsiWinPkg, asi-acpigen",
        "M4 実機 PASS（コールドブート 14.5 秒・デバイスマネージャーエラー 0 件）／M2 実機 PASS",
      ],
      [
        "3D GPU・ディスプレイ",
        "M4: AppleAgxWddm 0.1.895.14 (G16G, Vulkan 1.4 Honeykrisp, AuroraD3D11, AuroraD3D12 ARM64X, DirectScanout/MPO3, HW DWM, 10-bit P3 DCP, Pure-UMA) / M2: AppleAgx 1.0.0.14 KMDOD",
        "M4 3D 実機 PASS／M2 2D Retina 実機 PASS（3D AppleAgxWddm 0.1.877.0 立ち上げ中）／外部 DP 1.4 (DCPext) 未動作",
      ],
      [
        "NPU (Neural Engine)",
        "AppleAne 2.0.7.2 (MCDM NPU 0, 16 コア, 38 TOPS)",
        "M4 実機 PASS（Copilot+/Recall は 38 < 40 TOPS のため非対応）",
      ],
      [
        "カメラ (ISP)",
        "AppleIsp 1.0.0.22 (AVStream + Mesa NV12, HD/12MP)",
        "M4 実機 PASS",
      ],
      [
        "内蔵 NVMe",
        "AppleAns 1.0.0.13 (ANS2 NVMe) + Wave 12 TOCTOU 耐性 LBA ファイアウォール",
        "M4・M2 実機 PASS（macOS APFS / Recovery / GPT を物理分離）",
      ],
      [
        "Wi-Fi・Bluetooth",
        "AppleWlanBt 1.0.0.36 (Wi-Fi 6/6E, BCM4388/4387) + AppleBt 1.0.0.25 (Bluetooth 5.3)",
        "M4・M2 実機 PASS",
      ],
      [
        "オーディオ・マイク",
        "AppleAudio 1.0.0.33 (ACX 6/4 スピーカー, 3.5 mm ジャック, 3 マイク AOP DMIC)",
        "M4・M2 実機 PASS",
      ],
      [
        "入力・センサー・バックライト",
        "AppleInput 1.0.0.19 (MTP キーボード, 感圧タッチトラックパッド, ALS・開閉) + AsiKbdBacklight (FPWM1)",
        "M4・M2 実機 PASS",
      ],
      [
        "電源・CPPC・USB",
        "ApplePower 1.0.0.27 (CPPC v3 0.90–4.10 GHz, バッテリー・温度, 安全な PMU 電源断), USB 2/3",
        "M4・M2 実機 PASS／USB4・Thunderbolt 4/5 PCIe トンネリングは未動作",
      ],
      [
        "EL2 セキュリティ・FEAT_NV2",
        "Wave 12 (64 MiB ChaCha20-Poly1305 Vault, DART ロックダウン, 16 KiB W^X, fTPM 2.0 CRB, Secure Boot, 認証付き NVRAM, 4 MiB RAMOOPS, Ed25519 A/B) + Wave 13 FEAT_NV2",
        "M4 実機起動済み／BitLocker・A-B ロールバック・WSL2 の連続再起動検証を段階導入中／HVCI には WHQL が必要",
      ],
    ],
    socHeading: "対応 SoC プロファイルと検証状況",
    socRows: [
      {
        label: "Apple M4 (T8132 · MacBook Air 15\" Mac16,13)",
        value:
          "主要実機ターゲット · Wave 11–13 + 静音 RELEASE UEFI · コールドブート 14.5 秒 · エラー 0 件 · 3D GPU・NPU・カメラ・Wi-Fi/BT・音声・入力・CPPC v3 (0.90–4.10 GHz)・EL2 セキュリティ・FEAT_NV2",
      },
      {
        label: "Apple M2 (T8112 · MacBook Air 13\" Mac14,2)",
        value:
          "実機検証済み · 内蔵 ANS2 NVMe 起動・SMP/CPPC・Wi-Fi/BT・音声・MTP 入力・電源/S0ix・2D Retina KMDOD (AppleAgx 1.0.0.14)／3D AppleAgxWddm 0.1.877.0 を立ち上げ中",
      },
      {
        label: "準備済み（実機未起動）",
        value:
          "M4 Max (T6041: 実機 IODT ダンプ 830/830 レジスタ + DSDT/UEFI ビルド済み), M4 Pro (T6040), M1 (T8103), M2 Pro/Max (T6020/T6021)",
      },
      {
        label: "未対応",
        value: "M1 Pro/Max/Ultra (T600x) および M3 ファミリ (T8122/T603x)",
      },
      {
        label: "リポジトリとライセンス",
        value:
          "github.com/Nikita56792/asiwin · MIT（EDK2: BSD-2-Clause-Patent / EL2 security・NV2: GPL-2.0-or-later OR MIT）· Apple/Microsoft のプロプライエタリバイナリを含まないクリーンルーム実装",
      },
    ],
    limitsHeading: "制約事項と互換性",
    limits: [
      {
        q: "なぜ Windows カーネルを改造せず軽量 EL2 ハイパーバイザを使うのか？",
        a: "無改変の Windows 11 ARM64 は Apple AICv2/v3 にない ARM GICv3 を必須とし、CPU の Stage-2 テーブルと GPU UAT（VMID=0）の分離や macOS 領域を保護するハードウェア境界も必要だからです。CPU・NVMe・GPU・Wi-Fi/BT・音声・入力自体はエミュレーションなしで実機動作します。",
      },
      {
        q: "Hyper-V・WSL2・VBS/HVCI・BitLocker の状況は？",
        a: "M4 では Wave 13 の FEAT_NV2 ネスト仮想化エンジンが静音 RELEASE UEFI および Wave 12（fTPM 2.0 CRB・Secure Boot・認証付き NVRAM）とともに実機起動済みです。Hyper-V・VBS・WSL2 の段階導入や、BitLocker・Ed25519 A/B ロールバックの複数回再起動ゲートは検証中で、HVCI（vsmlaunchtype auto）には WHQL 署名が必要です。",
      },
      {
        q: "ドライバ署名・ゲーム・カーネルアンチチートは？",
        a: "ドライバは現在テスト署名（testsigning=on、WHQL 未取得）です。M4 ではユーザーモードの 3D アプリやゲームが AppleAgxWddm 0.1.895.14 上の Vulkan 1.4（Honeykrisp）・Direct3D 11（AuroraD3D11）・Direct3D 12（AuroraD3D12 ARM64X）で動作し、x86/x64 ユーザーアプリは Prism で変換されます。カーネルモードのアンチチート（Vanguard・EAC・BattlEye）は WHQL 署名と testsigning=off なしでは動作しません。",
      },
      {
        q: "未対応またはハードウェア制約により恒久的に利用できない機能は？",
        a: "外部 DisplayPort 1.4（DCPext）と USB4 / Thunderbolt 4/5 の PCIe トンネリングは未動作です（通常の USB 2/3 機器は動作します）。Touch ID（Apple SEP）と M4 ハードウェア TSO はハードウェア境界のため恒久的に利用できず、Copilot+/Recall は M4 16 コア ANE が 38 TOPS（40 TOPS 要件未満）のため非対応です。",
      },
    ],
    trademark:
      "Windows は Microsoft Corporation の商標です。Apple Silicon および macOS は Apple Inc. の商標です。AsiWin は独立した研究開発プロジェクトであり、Microsoft や Apple とは無関係です。",
  },
};
