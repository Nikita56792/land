---
id: architecture
title: "MacWin (AsiWin): нативный запуск Windows 11 ARM64 на Apple Silicon"
sidebar_label: "MacWin / AsiWin (Apple Silicon)"
sidebar_position: 1
description: "Техническая архитектура проекта AsiWin (MacWin) для нативного bare-metal запуска и dual-boot Windows 11 ARM64 на Apple Silicon: цепочка загрузки, гипервизор EL2, динамический ACPI, драйверы ядра ARM64, SwiftUI-установщик и текущая стадия верификации."
---

# MacWin (AsiWin): нативный запуск Windows 11 ARM64 на Apple Silicon

**AsiWin** (в базе знаний Parhelio — **MacWin / AsiWin**) — активный научно-исследовательский и инженерный проект (R&D), решающий задачу нативного bare-metal запуска и dual-boot **немодифицированной операционной системы Windows 11 ARM64** рядом с macOS на компьютерах Apple Silicon (`M1`, `M2`, `M4`, `M4 Max`) без эмуляции CPU, GPU, NVMe или USB и без патчей системных файлов ядра (`ntoskrnl.exe` / `hal.dll`).

:::info Уведомление о товарных знаках и статусе проекта
Упоминания **Windows 11 ARM64** носят исключительно описательный технический характер (nominative fair use). **Windows** является зарегистрированным товарным знаком Microsoft Corporation; **Apple Silicon** и **macOS** являются товарными знаками Apple Inc. AsiWin — независимый исследовательский проект, не связанный с Apple Inc. и Microsoft Corporation.

Проект находится в стадии **активной разработки и аппаратного bring-up (фаза L4 / Wave 3 Hardening)**: базовый bare-metal стек (EL2-гипервизор, EDK2, 8 ядер, 30-битный дисплей, внутренний NVMe, встроенные клавиатура и трекпад, USB-C Port 1, PCIe Root Complex) прошёл живую верификацию на физическом **MacBook Air M2 (`Mac14,2` / `T8112`)** в режиме загрузки из RAM (WinPE / Windows Setup), тогда как постоянная автономная установка на раздел `WIN11`, живой запуск на **M4 Max (`T6041`)**, полноценный аппаратный 3D-рендер и WHQL/Secure Boot остаются предстоящими инженерными вехами.
:::

---

## 1. Архитектурная мотивация: почему необходим тонкий EL2-гипервизор

Ядра Apple Silicon аппаратно поддерживают страницы памяти размером **4 KiB** на уровнях `EL1`/`EL0` (`ID_AA64MMFR0_EL1.TGran4`), что позволяет немодифицированному ядру Windows 11 ARM64 исполняться нативно. Однако между платформой Apple Silicon и архитектурным контрактом `ntoskrnl.exe` + `hal.dll` существуют четыре фундаментальных несовпадения:

1. **Контроллер прерываний ARM GICv3 против Apple AIC.** Модуль `hal.dll` требует стандартный контроллер **GICv3** (`GICD`/`GICR` в таблице `MADT`) с аппаратным маскированием по приоритету (`ICC_PMR_EL1`) и моделью `lazy-IRQL`. Контроллеры Apple **AICv1 / AICv2 / AICv3** не поддерживают приоритетное маскирование и несовместимы с GICv3, а интерфейс расширений HAL (`halext`) закрыт под NDA Microsoft.
2. **Доставка таймеров через EL2 FIQ.** На Apple Silicon прерывания ARM Generic Timer доставляются в `EL2 FIQ` (через `VM_TMR_FIQ_ENA_EL2`), а не как стандартные GIC PPI `27` и `30`.
3. **Разделение гранулярности страниц 4 KiB (CPU) и 16 KiB (GPU UAT / DART).** Графический транслятор адресов Apple AGX **UAT** и IOMMU **DART** работают на 16 KiB страницах. При совмещении `VMID = 0` между CPU и GPU каждая инвалидация TLB со стороны Windows сбрасывает трансляции GPU, вызывая многократную деградацию 3D-производительности (порядка `9x`).
4. **Платформенная специфика WFI, PMU и 30-битного дисплея DCP.** На M2 глубокий `WFI` при `CYC_OVRD_WFI_MODE = 0` обнуляет регистры `x0..x18`; нестандартный Apple PMU вызывает исключение `EC = 0x3F` при старте Windows; встроенный дисплей DCP сканирует 30-битный формат `x2r10g10b10`, тогда как загрузчики `bootmgfw.efi`, `winload.efi` и `BasicDisplay.sys` пишут в буфер 8-битный `BGRX8`.

Чтобы не модифицировать бинарники Windows, в AsiWin применён **тонкий гипервизор уровня EL2 (`unified-m1n1-win`)** поверх кодовой базы `AsahiLinux/m1n1`: процессорные инструкции, DMA NVMe, трафик USB/PCIe и данные MTP не эмулируются — EL2 перехватывает только системные регистры (`GICv3`, `PSCI`, `PMU`, `UAT TLBI`) и безопасно пробрасывает реальные MMIO-апертуры через таблицы трансляции Stage-2.

---

## 2. Цепочка загрузки и архитектура EL2-гипервизора

Запуск поддерживается в двух режимах: **отладочный USB-C tether** (загрузка `m1n1.macho` и образов в RAM без записи на SSD через `bringup/m2_live_l2.py` по Порту 0) и **автономный контейнер `ASIBOOT0`** (`hypervisor/pack_boot_bin.py`), объединяющий `m1n1.bin`, 160-байтовый манифест с `CRC-32`/`SHA-256` и XZ-сжатый образ UEFI `.fd` с 16 KiB выравниванием для установки в отдельный APFS stub-том рядом с macOS.

```mermaid
flowchart TB
    subgraph BOOT["1. Ранняя загрузка Apple Silicon"]
        IBOOT["Apple iBoot (APFS stub-том, macOS в Full Security)"]
        LOADER["m1n1 chainload по USB-C Port 0 ИЛИ автономный образ ASIBOOT0"]
    end

    subgraph EL2["2. Тонкий гипервизор EL2: unified-m1n1-win (ветка win11-multi-soc)"]
        VGIC["hv_win_vgic и hv_win_msi: lock-free FIQ, GICD/GICR, SPI 512..703 MSI, 704..715 fixed"]
        PSCI["hv_win_psci: SMP 8/16 ядер, CYC_OVRD / TWI-WFE, PSCI_CPU_SUSPEND и SYSTEM_SUSPEND"]
        VMID["hv_win_vmid: изоляция Stage-2 VMID=1 от GPU UAT VMID=0 через HVC TLBI брокер"]
        BLIT["hv_win_fb_shadow (0xc15): BGRX8 → x2r10g10b10 на 60 Гц с dirty-хешированием строк"]
        HANDOFF["Bare-Metal Handoff (0xc14 / 0xc16): PCIe (f1), xHCI Port 1 (f2), ANS2 (f4), MTP/SMC (f8), AGX (f16), CRB fTPM (f32), TSO (f64)"]
    end

    subgraph UEFI["3. Прошивка EL1 UEFI: EDK2 AsiWinPkg и динамический ACPI"]
        ACPI["AsiWinAcpiDxe + asi-acpigen (7 профилей SoC): MADT, PPTT, GTDT, FADT, TPM2, MCFG, DBG2, DSDT"]
        DXE["AppleVgicSelfTestDxe (53/53) | AsiWinSmbiosDxe (UUIDv5) | AsiWinSimpleFbDxe | AsiWinRamDiskDxe | AppleAnsDxe"]
    end

    subgraph OS["4. Немодифицированная ОС EL1/EL0: Windows 11 ARM64"]
        WINBOOT["bootmgfw.efi → winload.efi → ntoskrnl.exe и hal.dll (нативные 4 KiB страницы)"]
        DRVS["7 WDK-драйверов ARM64 + AppleAgxVkIcd.dll + inbox USBXHCI.SYS, pci.sys, tpm.sys"]
    end

    IBOOT --> LOADER
    LOADER --> VGIC
    LOADER --> PSCI
    LOADER --> VMID
    LOADER --> BLIT
    LOADER --> HANDOFF
    EL2 --> ACPI
    EL2 --> DXE
    ACPI --> WINBOOT
    DXE --> WINBOOT
    WINBOOT --> DRVS
```

### 2.1 Ключевые подсистемы `unified-m1n1-win` (EL2)

- **`hv_win_vgic` и `hv_win_msi`:**
  - Используется схема `VENG1 = 0` с программной эмуляцией `ICC_*_EL1` и прямым управлением `HCR_EL2.VI` (`hw_set_vi()` + `isb`), байтовым доступом к `IPRIORITYR` и полной моделью `running_priority` / `ICC_PMR_EL1`.
  - В `hv_exc_fiq()` реализован lock-free fast path для Windows: очистка `SYS_IMP_APL_IPI_SR_EL1` (`IPI_SR_PENDING`) + `dsb ish` + `isb` выполняется строго **до** вычитывания очередей SGI/SPI, без глобального спинлока `bhl`; на каждом вторичном ядре активируется `VM_TMR_FIQ_ENA_EL2` (`ENA_P | ENA_V`) и сбрасывается `CNTHCTL_EL1PTEN`.
  - Состояние дистрибьютора и редистрибьюторов обновляется атомарными операциями (`__atomic_or_fetch` / `__atomic_and_fetch`), маршрутизация SPI выполняется по `GICD_IROUTER` через IPI.
- **`hv_win_psci` и CPU-инварианты:**
  - Многокластерный SMP (`4E+4P` на M2, `4E+6P+6P` на M4 Max).
  - Удержание контекста при `WFI`: `CYC_OVRD_WFI_MODE(2)` на M2; на M4 Max (где `apple_sysregs_unlocked == false`) выполняется `exc_guard`-зонд с откатом на перехват `HCR_EL2.TWI` и безопасным `WFE` в EL2.
  - Синхронизация времени (`hv_set_time_stealing(false, true)`, `CNTVOFF_EL2 = 0` на всех ядрах) устраняет дрейф `KeQueryPerformanceCounter`.
  - Маскируются несовместимые расширения (`ID_AA64DFR0_EL1.PMUVer = 0`, `HACR_EL2[56]`, `SME`/`MTE` в `ID_AA64PFR1_EL1`), тогда как расширения ускорения x64-трансляции (`FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2`, `FEAT_LSE`) пробрасываются в Windows 1:1.
  - В Wave 3 добавлены обработчики `PSCI_CPU_SUSPEND` и `PSCI_SYSTEM_SUSPEND` (проверены на хосте; полный цикл сна/пробуждения всех RTKit-сопроцессоров ждёт живой проверки на M2).
- **Изоляция `VMID = 1` против GPU UAT `VMID = 0` (`hv_win_vmid.c`):**
  - Stage-2 таблицы Windows (`VTTBR_EL2`) используют `VMID = 1`, а аппаратный GPU UAT — `VMID = 0`. Сброс записей UAT по запросу `AppleAgx.sys` проходит через EL2 HVC-брокер (`uat_tlbi_enter_vmid0`), который выполняет барьер `dsb oshst`, кратковременно переключается в `VMID = 0`, исполняет `TLBI ASIDE1OS / VAE1OS / VMALLE1OS` и возвращается в `VMID = 1`.
- **30-битный shadow-блиттер дисплея (`P_HV_WIN_FB_SHADOW = 0xc15`):**
  - При `depth & 0xFF == 30` гостю через FDT `simple-framebuffer` отдаётся 16 MiB shadow-буфер в DRAM (`0xBD0000000`, `Normal-NC / WC`), а аппаратный буфер DCP (`0xBE18B0000`) остаётся за EL2.
  - На каждом тике EL2 проверяет строки через 64-битный хеш `row_hash[y]` и конвертирует только изменившиеся пиксели `bgrx8_to_x2r10g10b10()` (`(c << 2) | (c >> 6)`), обеспечивая 60 Гц full-frame вывод с накладными расходами менее `0.1 мс`.
- **Битовая маска bare-metal handoff (`P_HV_WIN_INIT = 0xc14`):**
  - Базовый проверенный на M2 набор (`--flags 0xF`): `bit 0` (`0x1`) PCIe + DART/MSI; `bit 1` (`0x2`) USB-C Port 1 xHCI (`skip_mask` жёстко защищает отладочный Port 0); `bit 2` (`0x4`) ANS2 NVMe (SARTv3 + RTKit v12, `BOOT_STATUS = 0xDE71CE55`, SART allow-region на всю гостевую RAM); `bit 3` (`0x8`) DockChannel MTP + SMC + `tpmtfw` (предзагружается через `P_HV_WIN_MTP_FW = 0xc16`).
  - Дополнительные opt-in флаги Wave 2/3: `0x10` (`AGX0` MMIO), `0x20` (`--enable-tpm` CRB fTPM 2.0 `hv_win_tpm.c`), `0x40` (`--tso` глобальный аппаратный `ACTLR_EL1.TSO_EN` на M1–M3, автопропуск на M4), `0x80` (`PEP0`/`SMC0`/`UCM0`), `0x100` (`AUD0`), `0x200` (`CAM0`), `0x400` (внешний DP 1.4 исключительно на Port 1 `ATC1`).
- **Детерминированная схема SPI без коллизий (`hv_win_msi.h` ↔ `asi-acpigen`):**

| Гостевой SPI (GSIV) | Назначение | M2 (`T8112` AIC2) | M4 Max (`T6041` AIC3) |
| :--- | :--- | :--- | :--- |
| `512 .. 703` (`192`) | PCIe GICv2m MSI Frame (`MADT`) | `apcie` `793..824` (`32`) | `apcie0` `2071..2102` (`32`) |
| `704 .. 707` (`4`) | `XHC1` (`usb-drd1`, Порт 1) | `1112 .. 1115` | `1651 .. 1654` |
| `708 .. 711` (`4`) | `XHC2` (`usb-drd2`, Порт 2) | — | `1683 .. 1686` |
| `712` (`1`) | `ANS0` (ANS2 NVMe при IRQ выше `1019`) | 1:1 `724` | `2583` → `712` |
| `713` (`1`) | `COM0` (`uart0` при IRQ выше `1019`) | 1:1 `739` | `1559` → `713` |
| `714` / `715` | `AGX0` / `CAM0` (паритет EL2 ↔ ACPI) | `697` / `269` (или ремап) | `714` / `715` |

---

## 3. Прошивка EDK2 (`AsiWinPkg`), динамический ACPI и 7 профилей SoC

Прошивка UEFI `firmware/AsiWinPkg/` собирается нативно на macOS с тулчейном `CLANGDWARF` (Homebrew LLVM 22) примерно за `4.5 с` без Docker/Linux-виртуализаторов, формируя `3.00 MiB` ARM64 Image-совместимый `.fd`.

### Ключевые DXE-модули `AsiWinPkg`

- **`AsiWinAcpiDxe` + `asi-acpigen` (`acpi/src/`):** freestanding C11 библиотека, генерирующая `MADT` rev 6, `PPTT` rev 3 (с иерархией кэшей L1I/L1D/L2 и гетерогенными кластерами для планировщика Windows), `GTDT`, `FADT` (включая `LOW_POWER_S0_IDLE_CAPABLE`), `TPM2`, `MCFG`, `DBG2` и компилируемый `DSDT` (`_LPI`, `ATC0`/`ATC1`, `CAM0`, `AGX0`). Верификация охватывает `7/7` профилей SoC с побайтовым roundtrip через `iasl -d` и `0` ошибок/предупреждений.
- **`AppleVgicSelfTestDxe`:** встроенный набор из **53 проверок** соответствия vGICv3 до передачи управления `bootmgfw.efi` (`53/53 PASS` на живом M2 Air и в QEMU TCG-EL2).
- **`AsiWinSmbiosDxe`:** читает реальный серийный номер Mac из Apple Device Tree (`serial-number`) и формирует **детерминированный UUIDv5** (SMBIOS Type 0/1/2/3), предотвращая сброс активации Windows 11 и лицензий между перезагрузками.
- **`AsiWinSimpleFbDxe`, `AsiWinRamDiskDxe`, `AppleAnsDxe`:** регистрируют GOP поверх `simple-framebuffer` (`0xBD0000000`), проверяют 4 KiB трейлер `WRAMDSK1` по `CRC-32` для загрузки RAM-образа `winram-l4-signed.img` и предоставляют UEFI `BlockIo` для хранилища.

### Поддерживаемые профили SoC (`acpi/src/profiles.c`)

| Профиль `asi-acpigen` | Платформа / SoC | Конфигурация CPU | Разрядность PA / База DRAM | Окно vGIC (`GICD` / `GICR`) | Статус верификации |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `t8112-8c` | M2 Air (`Mac14,2` / `T8112`) | `8` (`4E + 4P`) | 36-bit / `0x800000000` | `0xF0000000` / `0xF1000000` | **Живой bare-metal L1–L4 PASS** |
| `t6041-16c` | M4 Max (`Mac16,5` / `T6041`) | `16` (`4E + 6P + 6P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | QEMU + EL2 Host + `ASIBOOT0` + IODT (`830/830`) PASS |
| `t6041-14c` | M4 Max binned (`T6041`) | `14` (`4E + 5P + 5P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | ACPI + `iasl -d` PASS |
| `t8132-10c` | M4 (`Mac16,3` / `T8132`) | `10` (`6E + 4P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | ACPI + `iasl -d` PASS |
| `t6021-12c` | M2 Max (`T6021`) | `12` (`4E + 4P + 4P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | ACPI + `iasl -d` PASS |
| `t8103-8c` | M1 (`J313` / `T8103`) | `8` (`4E + 4P`) | 36-bit / `0x800000000` | `0xF00000000` / `0xF10000000` | ACPI + `qemu-watari` PASS |
| `qemu-m4max` | Эмулятор M4 Max (`AICv3`, 1 TB) | `16` (`4E + 6P + 6P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | `qemu-watari` + `tcg-el2` PASS |

### Архитектурные отличия M2 (`T8112`) и M4 Max (`T6041`)

| Параметр | Apple M2 Air (`Mac14,2` / `T8112`) | Apple M4 Max (`Mac16,5` / `T6041`) |
| :--- | :--- | :--- |
| **Физическая адресация Stage-2** | 36-bit (`PARange = 1`), DRAM с `0x800000000` | 42-bit (`PARange = 3`, `SL0 = 2`, `T0SZ = 22`), DRAM с `0x10000000000` (`1 TB` база) |
| **Контроллер прерываний** | `AICv2` (порядка `1200` линий) | `AICv3` (`0x502400000`, `max_irq = 4096`, `stride = 0x4A00`) |
| **Частота `CNTFRQ_EL0`** | `24 МГц` (`PMCCNTR = CNTPCT * 100`) | `1 ГГц` (`PMCCNTR = CNTPCT * 4`) |
| **Apple `IMP_DEF` sysregs / WFI** | Разблокированы; `CYC_OVRD_WFI_MODE(2)` | Заблокированы SPTM; `exc_guard` + `HCR_EL2.TWI` → `WFE`; `--tso` пропускается |
| **ANS2 NVMe BAR и SART** | Unified BAR (`0x27BCC0000`), `SARTv3`, IRQ `724` | Split BAR (`NVMe 0x44DCC0000`, `NVMMU 0x40DCC0000`), `SARTv3/v4`, IRQ `2583` → SPI `712` |
| **GPU AGX / Аудио / Wi-Fi** | `G14G`; 4× `SN012776` + `CS42L84` (`i2c3`); `BCM4387 C2` | `G16X`; 6× `SN012776` + `CS42L84` (`i2c2`); `BCM4387/4388 C2` (`hostomel.trx`) |

---

## 4. Стек драйверов ядра ARM64 и пользовательский Vulkan ICD

Все **7 kernel-драйверов** разделены на два уровня: переносимое freestanding C11 ядро протокола (`core/`, собираемое на macOS под ASan/UBSan и кросс-компилируемое в `0xAA64` PE32+ для проверки) и тонкую WDK-обёртку (`win/`), собираемую нативным **MSVC `14.44` ARM64 + WDK `10.0.28000.1`** с флагами `/W4 /WX`, `PnpLockdown = 1`, `DIRID 13`, декорацией `NTarm64.10.0...22000` и SHA-256 тестовой подписью `CN=AsiWin Test Signing CA`. Все 7 пакетов проходят аудит `prepare_whql_submission.py --audit --require-all` (`7/7 PASS, 0 errors, 0 advisories`), но на текущем этапе подписаны тестовым сертификатом (`testsigning = on`).

```mermaid
flowchart LR
    subgraph USER["Пользовательский режим (EL0)"]
        APPS["Приложения ARM64 и Prism x64 (DXVK / vkd3d-proton)"]
        VKICD["AppleAgxVkIcd.dll (Vulkan 1.3.295 ICD + winsys-мост)"]
        HIDUSR["Windows Input / Audio WASAPI / Camera Media Foundation"]
    end

    subgraph KERNEL["Режим ядра Windows 11 ARM64 (EL1)"]
        ANS["AppleAns.sys 1.0.0.5 (StorPort, StartType=0)"]
        INP["AppleInput.sys 1.0.0.5 (KMDF 1.33 + VHF)"]
        AGX["AppleAgx.sys 1.0.0.3 (WDDM KMDOD + Ext Target #1 + DxgkDdiEscape)"]
        AUD["AppleAudio.sys 1.0.0.1 (ACX + Q31 Speaker Protection DSP)"]
        PWR["ApplePower.sys 1.0.0.3 (PEP0 DVFS + SMC0 + UCM0 + ATC-PHY)"]
        WBT["AppleWlanBt.sys 1.0.0.1 (WiFiCx + PCIe BT HCI)"]
        CAM["AppleCamera.sys 1.0.0.1 (KMDF ISP + 4-slot queue)"]
        INBOX["Inbox Windows: USBXHCI.SYS, pci.sys, tpm.sys"]
    end

    subgraph SILICON["Аппаратные блоки Apple Silicon (через EL2 Stage-2)"]
        HW_ANS["ANS2 NVMe + NVMMU + SART + RTKit"]
        HW_MTP["DockChannel MTP + SMC + tpmtfw"]
        HW_GPU["AGX G14G / G16X (UAT VMID=0) + DCP"]
        HW_AUD["ADMAC + MCA + SN012776 + CS42L84"]
        HW_PWR["DVFS Clusters + SMC + CD3217/ACE + ATC-PHY"]
        HW_NET["APCIE0 + Broadcom BCM4387 / BCM4388"]
        HW_CAM["Apple ISP + DART-ISP + RTKit"]
        HW_BUS["DWC3 USB-C Port 1 + PCI0 + EL2 CRB fTPM"]
    end

    APPS --> VKICD
    VKICD -->|"DxgkDdiEscape ASI_AGX_OP_*"| AGX
    HIDUSR --> INP
    HIDUSR --> AUD
    HIDUSR --> CAM

    ANS --> HW_ANS
    INP --> HW_MTP
    AGX --> HW_GPU
    AUD --> HW_AUD
    PWR --> HW_PWR
    WBT --> HW_NET
    CAM --> HW_CAM
    INBOX --> HW_BUS
```

### Честная матрица статуса всех подсистем

Ключевой инженерный принцип проекта — **жёсткое разделение уровней готовности**: прохождение unit-тестов, сборки WDK и эмуляции QEMU не приравнивается к подтверждённой работе на реальном кремнии.

| Подсистема / Компонент | Версия / Интерфейс | M2 Air (`Mac14,2` / `T8112`) | M4 Max (`Mac16,5` / `T6041`) | Технические детали и оставшиеся шаги |
| :--- | :--- | :--- | :--- | :--- |
| **EL2 Гипервизор + `vGICv3` + `PSCI`** | `unified-m1n1-win` (`20/20` host suites, `16 714` assertions) | **Live M2 PASS** (база `53/53`, 8 ядер, `32.7 мин` soak) / **Host-tested** (S0ix PSCI) | **Built / QEMU PASS** (`16` ядер, 42-bit PA, `ASIBOOT0` `5.83 MiB`) | Живой запуск L1–L2 на M4 Max и live sleep/wake S0ix на M2 впереди. |
| **EDK2 `AsiWinPkg` + `asi-acpigen`** | `3.00 MiB` `.fd`, 7 профилей SoC, `AsiWinSmbiosDxe` UUIDv5 | **Live M2 PASS** (база) / **Built & Packed** (Wave 3 `TPM2`/`ATC0-1`/`_LPI`) | **Built & Packed** (`ASI_WIN_EFI-t6041-hvc.fd`, `tcg-el2` PASS) | Полная согласованность ACPI ↔ INF ↔ EL2 (`18/18` проверок SSOT). |
| **Внутренний NVMe (`ANS0`)** | `AppleAns.sys 1.0.0.5` (StorPort, `StartType=0`, `11` suites / `23 713` assertions) | **Live M2 PASS** (SARTv3 + RTKit v12, 16 KiB PA-align, WinPE) | **WDK Signed** (4-range split-BAR + M4 IOQ workaround) | Предстоит постоянная установка на раздел `WIN11` и замеры `DiskSpd` (цель `3.0–3.4 ГБ/с`). |
| **Клавиатура и трекпад (`AINP`)** | `AppleInput.sys 1.0.0.5` (KMDF + VHF, `18/18` host suites) | **Live M2 PASS** (`MTP_REPORT_ID=0x75`, сканкоды в `kbdclass`, WinPE) | **WDK Signed** (`0x514B14000`, IRQ `776`) | В установленной ОС предстоит переход на 5-контактный Windows Precision Touchpad (PTP). |
| **USB-C Port 1 (`XHC1`) и PCIe (`PCI0`)** | `hv_win_xhci.c` / `hv_win_pcie.c` + inbox `USBXHCI.SYS`, `pci.sys` | **Live M2 PASS** (`USBCMD=0x2005`, `MaxSlotsEn=127`, `00:00.0 106B:100C`) | **Built / Host-tested** (`ECAM 0x1CB0000000`, `usb-drd1 0x38A280000`) | Порт 0 защищён `skip_mask` для tether; требуется live-проверка MSI к BCM4387. |
| **2D Дисплей (30-bit EL2 Blitter)** | `hv_win_fb_shadow` (`0xc15`, `BGRX8` → `x2r10g10b10`) | **Live M2 PASS** (базовый `hw30`) / **Built & Packed** (60 Гц full-frame) | **Built & Packed** (`3456x2234` XDR) | Работает до активации `AGX0._STA = 0x0F` в установленной ОС. |
| **GPU WDDM KMDOD + Vulkan ICD** | `AppleAgx.sys 1.0.0.3` + `AppleAgxVkIcd.dll` (Vulkan `1.3.295`, `17` + `10` host suites) | **WDK Signed & Host-tested** (вшито в L4-образы, ждёт live M2) | **WDK Signed & Host-tested** (`G16X`, 120 Гц, External Target #1) | Для реального 3D требуются полная Meson-сборка Mesa `vulkan_asahi.dll` под ARM64 (SPIR-V → NIR → AGX2) и live GPU ASC bring-up. |
| **Аудио и защита динамиков (`AUD0`)** | `AppleAudio.sys 1.0.0.1` (ACX + Q31 DSP, `12/12` host suites) | **WDK Signed & Host-tested** (4× `SN012776` + `CS42L84` `i2c3`) | **WDK Signed & Host-tested** (6× `SN012776` + `CS42L84` `i2c2`) | Обязательная живая проверка Q31 brickwall-лимитера и 120 Гц кроссовера до снятия HW-mute на динамиках. |
| **Питание, DVFS, SMC, PD, DP Alt-Mode** | `ApplePower.sys 1.0.0.3` (`PEP0`/`SMC0`/`UCM0`/`ATC-PHY`, `10` host suites) | **WDK Signed & Host-tested** (вкл. `LKSB`/ALS и `ATC1` DP 1.4) | **WDK Signed & Host-tested** (3 кластера DVFS + 2-fan PID) | Живая проверка DVFS, батареи `BattC`, `LKSB` и внешнего DP 1.4 монитора на M2 впереди. |
| **Wi-Fi 6E и Bluetooth PCIe** | `AppleWlanBt.sys 1.0.0.1` (WiFiCx + BT HCI, `7/7` host suites) + `firmware-pack` | **WDK Signed & Host-tested** (`bcm4387-c2` извлечён) | **WDK Signed & Host-tested** (`bcm4388c2-hostomel`, 113 файлов) | Требуется live-загрузка `.trx`/NVRAM/CLM на M2 и выделение отдельного `Class=Bluetooth` INF для `5F69`/`5F71`/`5F72`. |
| **Камера FaceTime HD (`CAM0`)** | `AppleCamera.sys 1.0.0.1` (KMDF ISP + 4-slot queue, `9/9` host suites) | **WDK Signed & Host-tested** (вшито в L4-образы) | **WDK Signed & Host-tested** (`dart-isp0`, IRQ `646`) | Требуются live bring-up RTKit/DART-ISP на M2, пользовательский DMFT и доступ к калибровочным setfiles (SIP/Preboot sealing). |
| **CRB fTPM 2.0 и `--tso`** | `hv_win_tpm.c` (`flags & 32`) + `TPM2`/`MSFT0101`; `flags & 64` TSO | **Built & Packed** (ждёт live `tpm.msc` / Hello PIN) | **Built & Packed** (fTPM); `--tso` **N/A** (заблокировано SPTM) | Программный EL2 fTPM покрывает `tpm.msc`, BitLocker и Windows Hello PIN, но не имеет OEM EK CA. |
| **macOS Установщик (SwiftUI)** | `AsiWin Installer (Dev)` (`.app` / `AsiWin-Installer-Dev-arm64.dmg`, `4.14 МБ`, `9` Swift Testing тестов) | **Built & Unit-tested** (macOS 14+ arm64, Dry-Run по умолчанию, Dev Trace `Cmd+Opt+D`) | **Built & Unit-tested** (ad-hoc подпись, не нотаризован) | Содержит встроенный read-only хелпер `m2_extract_and_stage.py`, жёсткий резерв `25 GiB` для macOS и блокировку инъекций/системных путей. |
| **Touch ID / Secure Enclave (SEP)** | Проприетарный Apple SEP | **Постоянно не поддерживается** | **Постоянно не поддерживается** | Криптографическая привязка SEP к цепочке iBoot/macOS; штатная замена — Windows Hello PIN через fTPM и USB FIDO2 ключи. |

### Особенности графического стека (бесплатный путь Vulkan ICD против D3D12 UMD)

Вместо многолетнего написания закрытого DXIL-компилятора с нуля архитектура Wave 3 связывает пользовательский **Vulkan 1.3.295 ICD (`AppleAgxVkIcd.dll`)** и winsys-мост для **Mesa Honeykrisp** (`drivers/apple-agx-vk/`) с драйвером ядра `AppleAgx.sys 1.0.0.3` через канал `DxgkDdiEscape` (опкоды `ASI_AGX_OP_*` с единым заголовком `agx_drm_uapi.h` без сырых user-mode указателей `userptr`). Поверх Vulkan ICD работают стандартные слои **DXVK** (D3D9/10/11) и **vkd3d-proton** (D3D12). Сквозная связка `AppleAgxVkIcd` ↔ `agx_drm_bridge.c` проверена в хост-тестах (`10/10` сьютов, включая многопоточный стресс-тест на 160 сабмитов и graceful degradation при `AGX0._STA = 0`), однако финальная Meson-сборка полного компилятора шейдеров `vulkan_asahi.dll` под Windows ARM64 и живой 3D bring-up на железе M2 ещё не завершены.

---

## 5. Ключевые инженерные проблемы и их решения (Post-Mortem M2 Air)

В ходе живого bring-up на физическом MacBook Air M2 (`Mac14,2`) был выявлен и устранён ряд нетривиальных дефектов на стыке железа Apple Silicon, EL2 и ядра Windows:

1. **Пять последовательных причин `AppleAns` `Code 10 / 0xC00000C2` (`STATUS_ADAPTER_HARDWARE_ERROR`).**
   - *4 KiB VA против 16 KiB PA выравнивания (падение в 75% загрузок):* очереди ANS2 и таблицы NVMMU TCB требуют 16 KiB (14-битного) **физического** выравнивания, тогда как Windows ARM64 оперирует 4 KiB (12-битными) страницами — выравнивание по виртуальному адресу давало корректный PA лишь с вероятностью 25%. Исправлено явным расчётом сдвига по `StorPortGetPhysicalAddress()`.
   - *Лимит ниже 4 GiB у `StorPortGetUncachedExtension`:* на Apple Silicon 100% DRAM расположено выше `32 GiB` (`0x880000000+` на M2, `0x10000000000+` на M4 Max). Заменено на 64-битный `StorPortAllocateContiguousMemorySpecifyCacheNode(..., MmCached)`.
   - *Требование `PNPBus (15)` в `storport.sys`:* дизассемблирование `storport.sys` прямо из RAM M2 показало, что `StorPortGetDeviceBase()` возвращает `NULL` при `InterfaceTypeUndefined`. В `AppleAns.inf` добавлены `PnpInterface` (`0`, `5`, `15`, `17`) и `BusType = 0x11`, в коде выставлен `PNPBus` с каскадным fallback.
   - *Ложный low-IPA алиас M1:* заменён на 1:1 identity DMA (`DmaIdentityOnly = 1`).
2. **Инверсия цветов 30-битного DCP (`x2r10g10b10`).** Решена выделением 16 MiB shadow-буфера `BGRX8` (`0xBD0000000`) и EL2-блиттером `P_HV_WIN_FB_SHADOW (0xc15)` с 64-битным хешированием строк.
3. **Встроенная клавиатура и трекпад (MTP + RTKit + VHF).**
   - Выравнивание аллокатора `iovad_init()` для `dart-mtp` должно быть кратно `SZ_32M` (`0x2000000ULL`), иначе инициализация падает.
   - Прошивка MTP RTKit зависала на запросе `RTKIT_EP_OSLOG GetBuf` — в `src/rtkit.c` добавлен ответ с 16 KiB-выровненным DVA-буфером.
   - `AppleInput.sys` падал с `Code 31 / 0xC00000BB` из-за недопустимой в KMDF комбинации периодического таймера с `WdfExecutionLevelPassive` — заменён на самоперезапускаемый one-shot passive-таймер и единый 3-TLC `VHFHANDLE`.
   - В WinPE (`boot.wim`) отсутствовала связка `MsHidKmdf.inf` / `mshidkmdf.sys` для дочернего PDO `VHF\HID_DEVICE_SYSTEM_VHF` (`0xC0000494`), а после загрузки `tpmtfw-j413.bin` трекпад переходил с boot mouse (`0x02`) на нативный мультитач-формат `MTP_REPORT_ID = 0x75` (38-байтовый заголовок + 30-байтовые структуры контактов с инвертированной осью Y).
4. **Откат M2 в macOS на `P_REBOOT` и зависание при тёплом рестарте.**
   - Неостановленные контроллеры DMA/IOP при перезагрузке провоцировали watchdog и fallback iBoot в macOS. В `case P_REBOOT` добавлена строгая последовательность `hv_win_xhci_quiesce()` → `hv_win_mtp_shutdown()` → `hv_win_ans_quiesce()` (с `NVME_CC_SHN_NORMAL` и `rtkit_sleep`).
   - Для быстрого цикла `exit-guest` → `boot-uefi` отделён мягкий `hv_win_mtp_quiesce()`, оставляющий SMC+MTP RTKit активными (`g_mtp.booted = true`) с мгновенным warm re-attach.
5. **Стабильность SMP и EL2 (`BugCheck 0xA` и `0x101`).** Исправлены обнуление `x0..x18` при глубоком `WFI` (`CYC_OVRD_WFI_MODE(2)` / `TWI` → `WFE`), исключения Apple PMU (`PMUVer = 0`), потерянные SGI (очистка `IPI_SR_PENDING` до чтения очередей) и порча стека вторичных ядер на warm reboot (`if (read_sctlr() & SCTLR_M) return;`).

---

## 6. Верификация, методология HASE + SDD и живая диагностика

Поскольку хост-тесты в пользовательском пространстве macOS не видят уровней IRQL, разницы между 4 KiB VA и 16 KiB PA, аппаратных `SError` и физического перегрева катушек динамиков, в проекте внедрена пятиуровневая пирамида верификации (**Tier 0 – Tier 4**) и система контрактов SSOT (`specs/hardware_contracts.json` + `tools/verify_specs.py`):

- **Tier 0 (`tools/verify_specs.py` — `18/18 PASS` за `~77 мс`):** машинная проверка единого источника правды: политика DCH INF (`PnpLockdown=1`, 54 HW ID), нулевой дрейф ABI `agx_drm_uapi.h` (`0` сырых указателей, 15 `_Static_assert`), статический запрет `float`/`double` во всех `41` kernel `.c` файлах (`0` FPU-токенов), наличие PA-выравнивания в `AppleAns`, защита Q31 DSP в `AppleAudio`, обход `0x440F8` на T604x в `ApplePower`, защита USB-C Port 0 (`skip_mask = 1u`), AST-проверка 5 live-скриптов `bringup/` на запрет импорта `m1n1.setup` / `m1n1.hw.pmu` (который пишет в PMU по SPMI), отсутствие MMIO/IRQ-коллизий по 7 профилям SoC и синхронизация SHA-256 с `wdk_build_manifest.json`.
- **Tier 1 и Tier 2 (`tools/check_stack.py` — `31/31 PASS` в прогоне `stack-check-20261203-161109`):**
  - Хост-тесты EL2 (`20/20` сьютов, `16 714` assertions), драйверов (`AppleAns` `23 713` assertions, `AppleInput` `18/18`, `AppleAgx` `7+10`, `AppleAgxVkIcd` `10/10`, `AppleAudio` `12/12`, `ApplePower` `10/10`, `AppleCamera` `9/9`, `AppleWlanBt` `7/7`), `asi-acpigen` (`7/7` SoC), `asiwin_tether.py` (`22` pytest-теста), `AsiWinInstallerCoreTests` (`9` Swift Testing тестов).
  - Эмуляторы: Stock QEMU `11.0.3` (GICv3 oracle `26/26`), `qemu-watari 11.1.2` (`AICv1/v2/v3` + `1 TB` RAM + `16/32` CPU), `qemu-sptm` (`15/15` qtest для AICv1/v2), 16-ядерный прогон `tcg-el2` от `AsiWinPkg` (`[VGIC-SELFTEST] PASS`) до `bootmgfw.efi`.
- **Tier 3–4 (живой M2 Air и неразрушающая диагностика):**
  - `32.7`-минутный soak-тест (`1960.65 с`, `125 481` тиков при `64.0 Гц`) без BugCheck.
  - **12-инструкционный ARM64 read-only сканер RAM** в EL2 просматривает `4 GiB` гостевой памяти за `~0.05 с` (`~80 ГБ/с`), извлекая без WinDbg диагностический массив `g_ans_diag[16]` (`"ANSD"`), контекст `ASI_DEVICE_CONTEXT` (`'pIsA'`), узлы PnP `_DEVICE_NODE` (`'Dnod'`) и кольцевой буфер `kbdclass` (`KEYBOARD_INPUT_DATA`).
  - Скрипт `bringup/m2_win_inspect.py --hw30` читает регистры EL2/EL1, проверяет стек на 19 кодов BugCheck и декодирует реальный 30-битный аппаратный буфер DCP `0xBE18B0000` в PNG.

---

## 7. Совместимость ПО, безопасность обновлений и открытые ограничения

### Совместимость приложений и Prism x64

Нативный ARM64-софт работает на 95–100% IPC Apple Silicon. Пользовательские x86/x64-приложения исполняются через транслятор **Windows 11 24H2/25H2 Prism**, который использует проброшенные 1:1 аппаратные расширения `FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2` и `FEAT_LSE` (поддерживаются AVX/AVX2/FMA поверх 128-bit NEON с накладными расходами ~15–35%; AVX-512 не поддерживается). Опциональный флаг EL2 `--tso` (`flags & 64`) включает глобальный `ACTLR_EL1.TSO_EN` на M1–M3, но выключен по умолчанию, так как снижает нативный ARM64 IPC на 5–10%, и аппаратно недоступен на M4.

### Защита Windows Update и сохранность macOS

Немодифицированное ядро Windows обновляется штатно, но несёт три системных риска: авто-включение **VBS/HVCI** (несовместимо с тонким EL2 без вложенной виртуализации и блокирует test-signed `AppleAns.sys` с `BSOD 0x7B`), сброс флагов `BCD` при Servicing Stack Update и гейт TPM/CPU на крупных Feature Updates. Для нейтрализации реализованы скрипт `harden_windows_update.ps1` (реестр `VBS = 0`, `HVCI = 0`, `AllowUpgradesWithUnsupportedTPMOrCPU = 1`, `hypervisorlaunchtype = off`) и задача планировщика **`AsiWinBootGuard`**, проверяющая и восстанавливающая `BCD` при старте, завершении работы и событиях `WindowsUpdateClient` (`Event ID 19/20`). Контейнер macOS APFS, NVRAM и iBoot полностью изолированы от Windows; в крайнем случае восстановление stub-слоя выполняется через DFU **Revive** без потери данных.

### Открытые архитектурные и аппаратные ограничения

:::warning Честный перечень открытых ограничений
1. **Нет вложенной виртуализации (Nested EL2):** **WSL2**, **Docker Desktop (Hyper-V)**, **VBS / HVCI** и **Android Emulator (WHPX)** не поддерживаются (работают WSL1 и удалённые Docker-хосты).
2. **Несовместимость x86/x64 kernel-драйверов (`.sys`):** фундаментальное ограничение Windows on ARM — Prism транслирует только пользовательский режим (EL0).
3. **Игры с kernel-level Anti-Cheat:** при активном `testsigning = on` и отсутствии WHQL/Secure Boot античиты уровня ядра (**Easy Anti-Cheat**, **BattlEye**, **Ricochet**, **Vanguard**) закономерно блокируют запуск. Проект принципиально не реализует обходы DSE/античитов: легальный путь для **Epic EOS ARM64 (Fortnite)** и совместимых тайтлов BattlEye требует получения **EV-сертификата**, прохождения **Microsoft Partner Center Attestation/WHQL** (`testsigning = off`), включения **`SecureBootDxe`** в EDK2, завершения 3D-драйвера GPU и наличия ARM64-сборки античита у издателя. **Ricochet** и **Vanguard** на текущем этапе невозможны (только x64 `.sys`, плюс требования HVCI). Для одиночных игр и user-mode античитов (например, **VAC / CS2**) разрабатывается бесплатный путь через `AppleAgxVkIcd` + Mesa Honeykrisp + DXVK/vkd3d-proton.
4. **Незавершённые bare-metal этапы:** постоянная установка и автономный dual-boot `ASIBOOT0` на M2 Air, живой bring-up L1–L5 на M4 Max (`T6041`), живой 3D GPU-рендер (`vulkan_asahi.dll`), live-валидация Wi-Fi/BT, аудио Q31, внешнего DP 1.4, камеры ISP (`DMFT`) и ночного сна S0ix.
5. **Постоянное аппаратное ограничение — Touch ID / SEP:** не будет работать на Windows; штатная замена — Windows Hello PIN поверх CRB fTPM 2.0 и внешние USB FIDO2 ключи.
:::
