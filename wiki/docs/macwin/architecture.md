---
id: architecture
title: "AsiWin (MacWin): нативный запуск Windows 11 ARM64 на Apple Silicon"
sidebar_label: "AsiWin (Windows 11 ARM64)"
sidebar_position: 1
description: "Техническая архитектура открытого проекта AsiWin (HEAD f107c09, 2026-12-16) для нативного bare-metal запуска Windows 11 ARM64 на Apple Silicon M4 (T8132) и M2 (T8112): EL2-гипервизор, Quiet RELEASE UEFI, 10 in-repo и 3 Borealis/Glass драйвера, 8 Mesa UMD, Wave 11–13 (безопасность EL2, Vault, BitLocker, FEAT_NV2)."
---

# AsiWin (MacWin): нативный запуск Windows 11 ARM64 на Apple Silicon

**AsiWin** (в базе знаний Parhelio также **MacWin / AsiWin**) — открытый научно-исследовательский и инженерный проект для нативного bare-metal запуска и dual-boot **немодифицированной операционной системы Windows 11 Pro ARM64** рядом с macOS на компьютерах Apple Silicon без эмуляции CPU, GPU, NVMe или USB и без патчей системных файлов ядра (`ntoskrnl.exe` / `hal.dll`).

- **Исходный код (GitHub):** [github.com/Nikita56792/asiwin](https://github.com/Nikita56792/asiwin) (актуальный срез: `HEAD f107c09`, 16 декабря 2026).
- **Лицензирование:** основной код распространяется под **MIT**; модули EDK2 (`firmware/AsiWinPkg/`) — под **BSD-2-Clause-Patent**; модули безопасности EL2 и вложенной виртуализации `FEAT_NV2` (`hypervisor/el2_security/`) — под двойной лицензией **GPL-2.0-or-later OR MIT**.
- **Clean-room и политика дистрибуции:** репозиторий содержит исключительно исходный код (**zero** проприетарных прошивок Apple и **zero** бинарников или образов Microsoft Windows). Готовый бинарный установщик на данном этапе **не опубликован** — проект доступен только в виде исходного кода (source-only) для разработчиков и самостоятельной сборки.

:::info Уведомление о товарных знаках и статусе верификации (`HEAD f107c09`)
Упоминания **Windows 11 ARM64** носят исключительно описательный технический характер (nominative fair use). **Windows** является зарегистрированным товарным знаком Microsoft Corporation; **Apple Silicon** и **macOS** являются товарными знаками Apple Inc. AsiWin — независимый открытый проект, не связанный с Apple Inc. и Microsoft Corporation.

**Текущий живой статус:** основной live-verified платформой стал **MacBook Air 15" M4 (`Mac16,13` / `T8132`)** — холодная загрузка Quiet RELEASE UEFI до рабочего стола Windows 11 Pro ARM64 (`26300`) за **`14.5 с`** при **`0` ошибок PnP**, с аппаратным 3D-рендером AGX3 `G16G` (DirectScanout/MPO3, 8 Mesa/Aurora ARM64X UMD), 16-ядерным NPU (`AppleAne 2.0.7.2` MCDM), цветной камерой (`AppleIsp 1.0.0.22` AVStream), Wi-Fi 6E, Bluetooth 5.3, 6-динамиковым аудио Q31 DSP и внутренним ANS2 NVMe. Вторая live-verified платформа — **MacBook Air 13" M2 (`Mac14,2` / `T8112`)** (Wave 32). Защитные контуры **Wave 12** (ANS2 LBA-firewall, 64 MiB Vault, DART lockdown, `W^X`, BitLocker/Secure Boot, RAMOOPS, Ed25519 A/B) и вложенная виртуализация **Wave 13 (`FEAT_NV2`)** реализованы в `hypervisor/el2_security/`, верифицированы `23/23` контрактами SSOT и проходят поэтапный multi-reboot soak на живом M4.
:::

---

## 1. Архитектурная мотивация: почему необходим тонкий EL2-гипервизор

Ядра Apple Silicon аппаратно поддерживают страницы памяти размером **4 KiB** на уровнях `EL1`/`EL0` (`ID_AA64MMFR0_EL1.TGran4`), поэтому немодифицированное ядро Windows 11 ARM64 исполняется нативно на полной частоте CPU. Однако между платформой Apple Silicon и контрактом `ntoskrnl.exe` + `hal.dll` существуют четыре фундаментальных несовпадения:

1. **Контроллер прерываний ARM GICv3 против Apple AICv2/v3.** Модуль `hal.dll` требует стандартный **GICv3** (`GICD`/`GICR` в `MADT`) с приоритетным маскированием (`ICC_PMR_EL1`) и моделью `lazy-IRQL`. Контроллеры Apple **AICv1 / AICv2 / AICv3** не поддерживают приоритетное маскирование, а интерфейс расширений HAL (`halext`) закрыт под NDA Microsoft. При этом на **Apple M4** подтверждено наличие CPU-регистров GICv3 `ICH_LR0..7_EL2`, что позволило в Wave 11 внедрить zero-trap режим **Direct ICC vGIC**, а в Wave 13 — аппаратное мультиплексирование для вложенного Hyper-V.
2. **Доставка таймеров через EL2 FIQ.** На Apple Silicon прерывания ARM Generic Timer доставляются в `EL2 FIQ` (`VM_TMR_FIQ_ENA_EL2`), а не как стандартные GIC PPI `27` и `30`.
3. **Разделение гранулярности 4 KiB (CPU) и 16 KiB (GPU UAT / DART / Stage-2).** Транслятор адресов GPU **AGX UAT**, IOMMU **DART** и аппаратные таблицы Stage-2 работают на **16 KiB** страницах. При совмещении `VMID = 0` между CPU и GPU каждая инвалидация TLB со стороны Windows сбрасывает трансляции GPU. Поэтому `VMID = 0` жёстко закреплён за AGX UAT, а гостевая ОС работает с `VMID = 1` (и `VMID = 2..63` для теневых корней L2 в Wave 13).
4. **Платформенная специфика WFI, PMU, 42-битной адресации и 30-битного дисплея DCP.** На M2 глубокий `WFI` при `CYC_OVRD_WFI_MODE = 0` обнуляет регистры `x0..x18`; на M4 системные регистры Apple заблокированы SPTM (требуется перехват `HCR_EL2.TWI` → `WFE`), физическая память стартует с `0x10000000000` (42-bit PA), а встроенный дисплей DCP работает в 30-битном `x2r10g10b10` (Display P3), тогда как ранние загрузчики (`bootmgfw.efi` / `winload.efi`) выводят 8-битный `BGRX8`.

Тонкий гипервизор уровня EL2 (`m1n1` Windows mode) не эмулирует инструкции CPU, трафик NVMe, USB или PCIe: он перехватывает системные регистры (`GICv3`, `PSCI`, `PMU`, `UAT TLBI`, `FEAT_NV2`), пробрасывает MMIO через Stage-2 и обеспечивает криптографическую и DMA/LBA-изоляцию раздела macOS.

---

## 2. Цепочка загрузки, EL2-гипервизор и Quiet RELEASE UEFI

Запуск поддерживается в отладочном режиме **USB-C tether** (по Порту 0, защищённому `skip_mask`) и в автономном контейнере **`ASIBOOT0`** (`hypervisor/pack_boot_bin.py`, 160-байтовый заголовок, 16 KiB выравнивание, XZ-сжатый `.fd`, расширения `MTPFW000`, `BGRTBMP0` и подпись `ASISIG00` Ed25519 + A/B метаданные).

```mermaid
flowchart TB
    subgraph BOOT["1. Ранняя загрузка Apple Silicon"]
        IBOOT["Apple iBoot (APFS stub-том, macOS в Full Security)"]
        LOADER["Автономный контейнер ASIBOOT0 (Ed25519 ASISIG00 + A/B) или USB-C tether"]
    end

    subgraph EL2["2. Тонкий гипервизор EL2 (m1n1 Windows Mode + hypervisor/el2_security/)"]
        VGIC["vGICv3 + Direct ICC (ICH_LR0..7_EL2) + PSCI SMP (10c M4 / 8c M2)"]
        VMID["Stage-2 VMID=1 vs AGX UAT VMID=0 + 42-bit PA + 30-bit DCP / Shadow FB"]
        W12["Wave 12: ANS2 LBA-Firewall + 64 MiB AEAD Vault + DART Lockdown + 16K W^X + fTPM 2.0 + RAMOOPS"]
        W13["Wave 13: FEAT_NV2 (VNCR_EL2 + 4K→16K Shadow Stage-2 + ICH_LR Mux + HVC 0xC6000043)"]
    end

    subgraph UEFI["3. Прошивка EL1 UEFI: EDK2 AsiWinPkg (Quiet RELEASE) + asi-acpigen"]
        QBOOT["PcdAsiWinQuietBoot + stateless AsiWinHvcSerialPortLib (14.5 с cold boot на M4)"]
        SECUEFI["AsiWinTpm2ConfigDxe (APRIORI DXE) + Tcg2Dxe + Secure Boot + Auth NVRAM (0xC6000040)"]
        ACPI["AsiWinAcpiDxe + asi-acpigen (7 профилей SoC) + AsiWinSmbiosDxe (UUIDv5) + vGIC Self-Test (53/53)"]
    end

    subgraph OS["4. Немодифицированная ОС EL1/EL0: Windows 11 Pro ARM64 (26300)"]
        WINBOOT["bootmgfw.efi → winload.efi → ntoskrnl.exe + hal.dll (нативные 4 KiB страницы)"]
        DRVS["10 in-repo WDK-драйверов + 3 Borealis/Glass (M4) + 8 Mesa/Aurora ARM64X UMD + службы"]
    end

    IBOOT --> LOADER
    LOADER --> VGIC
    LOADER --> VMID
    LOADER --> W12
    LOADER --> W13
    EL2 --> QBOOT
    EL2 --> SECUEFI
    EL2 --> ACPI
    QBOOT --> WINBOOT
    SECUEFI --> WINBOOT
    ACPI --> WINBOOT
    WINBOOT --> DRVS
```

### 2.1 Ключевые подсистемы EL2-гипервизора

- **vGICv3, MSI и Direct ICC (`HV_WIN_FLAG_VGIC_DIRECT_ICC`, bit 25):**
  - Базовый lock-free fast path в `hv_exc_fiq()` очищает `SYS_IMP_APL_IPI_SR_EL1` до вычитывания очередей SGI/SPI без глобальной блокировки `bhl`, на каждом вторичном ядре активируется `VM_TMR_FIQ_ENA_EL2`.
  - В Wave 11 на Apple M4 включён опциональный zero-trap режим **Direct ICC**, доставляющий прерывания напрямую через аппаратные регистры списка `ICH_LR0..7_EL2` без лишних ловушек на каждое `ICC_*_EL1` обращение.
- **SMP и инварианты CPU (`hv_win_psci`):**
  - Многокластерный SMP (`6E + 4P` на M4 `T8132`, `4E + 4P` на M2 `T8112`, `4E + 6P + 6P` на M4 Max `T6041`) с `CNTVOFF_EL2 = 0` (нулевой дрейф QPC), `PMUVer = 0`, маскированием `SME`/`MTE` и пробросом 1:1 расширений `FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2`, `FEAT_LSE` для ускорения x64-транслятора Prism.
  - На M2 используется `CYC_OVRD_WFI_MODE(2)`; на M4 (где Apple sysregs закрыты SPTM) — безопасный перехват `HCR_EL2.TWI` → `WFE`.
- **Изоляция GPU UAT (`VMID = 0`) и единый реестр HVC (`0xC6000000..0xC6000043`):**
  - HVC-брокер (`0xC6000010..0xC6000013`) выполняет `dsb oshst`, кратковременный вход в зарезервированный `VMID = 0` и `TLBI ASIDE1OS / VAE1OS / VMALLE1OS`, возвращая точный активный `VTTBR_EL2` (в том числе при работе Wave 13 L2-корней).
  - Выделенные каналы EL2 охватывают консоль (`0xC6000004`), сброс ANS2 (`0xC6000008`), яркость панели (`0xC6000009`), подсветку клавиатуры FPWM1 (`0xC600000A`), AOP-микрофон (`0xC600000B`), USB-C VLink (`0xC600000C..0xC600000E`), PCIe DART (`0xC6000020..0xC6000022`), USB hot-plug recycle (`0xC6000030..0xC6000031`), AGX/Camera/ANE/S0ix/PMC-floor (`0xC6000034..0xC600003C`), а также защищённые сервисы Wave 12/13 (`0xC6000040..0xC6000043`).
- **Детерминированные окна MMIO и схема SPI (`specs/platform_abi.json`):**
  - Фиксированные окна EL2: `TPM0` (`0x0F4000000`, `0x5000`, 5 localities, Control Area `+0x40`, Data Buffer `+0x80`), `SENR` (`0x0F4008000`, `0x1000`, разделяет 16 KiB Stage-2 страницу с `CPPC`), `CPPC` (`0x0F4009000`, `0x1000`, шаг `0x40`/CPU), `VUART0` (`0x0F400C000`).
  - Схема SPI без коллизий: `512..703` PCIe GICv2m MSI; `704..707` `XHC1`; `708..711` `XHC2`; `712` `ANS0` (при аппаратном IRQ выше `1019`); `713` `COM0`; `714` `AGX0`; `715` `CAM0`; `716` `GED0`; `717` `VUART0`; `719..721` `MED0`; `722` `ANE0`.

### 2.2 Quiet RELEASE UEFI Boot (`14.5 с` cold boot на M4)

Прошивка UEFI `firmware/AsiWinPkg/` собирается нативно на macOS тулчейном `CLANGDWARF` (LLVM) и в `HEAD f107c09` доведена до штатного режима **Quiet RELEASE**:

- **`PcdAsiWinQuietBoot` (`AsiWinPkg.dec` / `.dsc`):** при активации подавляет многословный отладочный вывод в `AsiWinAcpiDxe`, `AsiWinSmbiosDxe` и `AsiWinBootManagerLib`, сокращая задержки на ранней фазе DXE/BDS.
- **Полностью stateless `AsiWinHvcSerialPortLib`:** критическое исправление, сделавшее возможной `-b RELEASE` сборку EDK2 на Apple Silicon. Модуль `ArmVirtPrePiUniCoreRelocatable` исполняется XIP из read-only FV после включения EL1 MMU (`AP[2] = 1`). В RELEASE-сборке (`BaseDebugLibNull`) первый вызов `SerialPortWrite()` происходит уже после `ArmEnableMmu()`, поэтому любая запись в статическую/глобальную `.data`/`.bss` переменную кэша зонда вызывала фатальный Data Abort при `VBAR_EL1 == 0`. Перевод `AsiWinHvcSerialPortLib` в строго stateless-режим (нулевые записи в глобальную память) полностью устранил падение.
- **Ключевые модули прошивки:**
  - `AsiWinAcpiDxe` + freestanding C11 генератор `asi-acpigen` (`MADT`, `PPTT`, `GTDT`, `FADT` S0ix, `TPM2`, `MCFG`, `DBG2`, `SPCR`, `DSDT`, `_CPC` Rev 3, `BGRT` — `7/7` профилей SoC с roundtrip `iasl -d`).
  - `AsiWinTpm2ConfigDxe` в `APRIORI DXE` строго до `SecurityPkg/Tcg/Tcg2Dxe`, выставляющий `PcdTpmBaseAddress = 0x0F4000000` и `PcdTpmInstanceGuid`, плюс `EnrollFromDefaultKeysApp` и `PcdMaxAuthVariableSize >= 0x10000` (для Microsoft UEFI `dbx`).
  - `AsiWinNvVarsDxe` (переведён на аутентифицированный `HVC 0xC6000040`, без коллизии с `0xC6000039`), `AsiWinSmbiosDxe` (детерминированный UUIDv5 из Apple Device Tree `serial-number`), `AppleVgicSelfTestDxe` (`53/53 PASS`), `AsiWinSimpleFbDxe`, `AppleAnsDxe`.
- **Измеренный результат на живом M4 (`Mac16,13`):** холодная загрузка Quiet RELEASE UEFI до рабочего стола Windows 11 ARM64 занимает **`14.5 с`** при **`0` ошибок PnP**.

---

## 3. Матрица совместимости SoC Apple Silicon

В проекте действует строгое разграничение между живой верификацией на реальном железе и подготовленными (staged) профилями ACPI/UEFI/драйверов.

| Семейство / SoC | Целевая модель / профиль | Конфигурация CPU / PA / DRAM | Статус (`HEAD f107c09`, 2026-12-16) | Подтверждённые характеристики и примечания |
| :--- | :--- | :--- | :--- | :--- |
| **Apple M4 (`T8132`)** | **MacBook Air 15" M4 (`Mac16,13` / `J715`)**, `t8132-10c` | `10` ядер (`6E + 4P`), 42-bit PA / `0x10000000000` | **Основная live-verified платформа** | **`14.5 с` cold boot** (Quiet RELEASE UEFI), **`0` ошибок PnP**; 3D AGX3 `G16G` (DirectScanout/MPO3, 8 Mesa UMD), H16 ANE `2.0.7.2` (MCDM NPU 0), IMX958 `AppleIsp 1.0.0.22`, `BCM4388c2` Wi-Fi 6E + BT 5.3, 6× `SN012776` + `CS42L84`, 2880×1864 P3, ANS2 NVMe, Wave 11–13. |
| **Apple M2 (`T8112`)** | **MacBook Air 13" M2 (`Mac14,2` / `J413`)**, `t8112-8c` | `8` ядер (`4E + 4P`), 36-bit PA / `0x800000000` | **Live-verified (Wave 32)** | Нативная Windows 11 Pro ARM64 (`26300`) с внутреннего ANS2 NVMe (`15.2 GiB` RAM, `vGICv3` `53/53`), `BCM4387` Wi-Fi 6 + BT 5.3, 4× `SN012776` + `CS42L84` + AOP DMIC, SPI KB + MTP PTP, CPPC/S0ix, `AppleMedia` + `AppleAne`, 2560×1664 Retina (`AppleAgx` / `AppleAgxWddm`). |
| **Apple M4 Max (`T6041`)** | MacBook Pro 16" (`Mac16,5` / `J616`), `t6041-16c` / `t6041-14c` | `16` (`4E+6P+6P`) или `14` ядер, 42-bit PA / `AICv3` | **Staged (на живом железе не загружался)** | Полный IODT (`830/830`), профили DSDT/ACPI (`iasl -d` 0 ошибок), UEFI `ASI_WIN_EFI-t6041-hvc.fd`, прогоны `qemu-watari` / `tcg-el2`, HW ID в драйверах и обход `0x440F8` в `ApplePower`. |
| **Apple M4 Pro (`T6040`)** | MacBook Pro / Mac mini (`Mac16,7`/`8`/`11`) | 42-bit PA / `AICv3` | **Staged / экспериментальный** | Борд-профили (`specs/hardware_contracts.json`) и HW ID (`APPL6040` / `APG26040` и др.) в INF и драйверах; живой bring-up не проводился. |
| **Apple M1 (`T8103`)** | MacBook Air M1 (`J313`), `t8103-8c` | `8` ядер (`4E + 4P`), 36-bit PA / `0x800000000` | **Staged / экспериментальный** | Профиль `asi-acpigen` (`t8103-8c`), `qemu-watari`, HW ID (`APPL8103`) во всех 10 in-repo INF; живой bring-up не проводился. |
| **Apple M2 Pro / M2 Max (`T6020` / `T6021`)** | `t6021-12c` | `12` ядер (`4E + 4P + 4P`), 42-bit PA | **Staged / экспериментальный** | Профиль ACPI `t6021-12c` (`iasl -d` PASS) и HW ID (`APPL6020`/`APPL6021`) в драйверах; живой bring-up не проводился. |
| **Apple M1 Pro / Max / Ultra и семейство M3** | — | — | **Пока не реализованы** | Не имеют завершённых профилей ACPI/EL2 и не тестировались. |

*(Дополнительно в `asi-acpigen` поддерживается 7-й стендовый профиль `qemu-m4max` для непрерывной эмуляции `AICv3` + 1 TB PA в `qemu-watari` / `tcg-el2`.)*

### Ключевые аппаратные различия M2 (`T8112`) и M4 (`T8132` / `T6041`)

| Параметр | Apple M2 (`T8112`, `Mac14,2`) | Apple M4 (`T8132`, `Mac16,13`) | Apple M4 Max (`T6041`, `Mac16,5`) |
| :--- | :--- | :--- | :--- |
| **Адресация Stage-2 / DRAM** | 36-bit PA, база `0x800000000` | 42-bit PA, база `0x10000000000` | 42-bit PA, база `0x10000000000` |
| **Контроллер прерываний** | `AICv2` | `AICv2`/`v3` (`0x381000000`) + CPU `ICH_LR0..7_EL2` | `AICv3` (`0x502400000`, `4096` IRQ) |
| **Частота `CNTFRQ_EL0`** | `24 МГц` | `24 МГц` / платформенный таймер | `1 ГГц` |
| **WFI и аппаратный TSO** | `CYC_OVRD_WFI_MODE(2)`; `--tso` доступен | SPTM-блок; `HCR_EL2.TWI` → `WFE`; HW TSO недоступен | SPTM-блок; `TWI` → `WFE`; HW TSO недоступен |
| **GPU / NPU / Камера** | `G14G` / H14 ANE (15.8 TOPS) / ISP | 10-ядерный `G16G` / H16 ANE / 12 МП `IMX958 ISP17` | `G16X` / H16 ANE / ISP |
| **Аудио и Wi-Fi/BT** | 4× `SN012776` + `CS42L84`; `BCM4387 C2` | 6× `SN012776` + `CS42L84`; `BCM4388 C2` (`DEV_4434`/`5F72`) | 6× `SN012776` + `CS42L84`; `BCM4388 C2` (`hostomel`) |

---

## 4. Полный стек драйверов ядра ARM64, Borealis/Glass, 8 Mesa UMD и служб

Все in-repo драйверы разделены на freestanding C11 ядро протокола (`core/`, собирается на macOS с `ASan`/`UBSan` и кросс-проверяется в `aarch64-pc-windows-msvc -ffreestanding -mgeneral-regs-only`) и тонкую WDK-обёртку (`win/`), собираемую MSVC ARM64 + WDK `10.0.28000+` (`PnpLockdown = 1`, `DIRID 13`, декорация `NTarm64.10.0...22000`, `0` FPU-токенов и `0` небезопасных C-вызовов).

```mermaid
flowchart LR
    subgraph USER["Пользовательский режим Windows 11 ARM64 (EL0)"]
        APPS["Приложения ARM64 и Prism x64 (D3D11 / D3D12 / Vulkan / Media)"]
        MESA["8 Mesa / Aurora UMD (ARM64X): vulkan_asahi, AuroraD3D11, AuroraD3D12"]
        SVCS["AsiWinAgent 1.1.1 · AsiKbdBacklight · AsiWinHealthSvc · AppleMediaMft"]
    end

    subgraph K_INREPO["10 in-repo драйверов ядра (w11/drivers/)"]
        ANS["AppleAns 1.0.0.13 (StorPort)"]
        PWR["ApplePower 1.0.0.27 (PEP/SMC/UCM)"]
        WBT["AppleWlanBt 1.0.0.36 + AppleBt 1.0.0.25"]
        AUD["AppleAudio 1.0.0.33 (ACX + Q31 DSP)"]
        INP["AppleInput 1.0.0.19 (KMDF + VHF)"]
        AGX_FB["AppleAgx 1.0.0.14 (KMDOD) · AppleMedia 1.0.0.8"]
        CAM_ANE["AppleCamera 1.0.0.18 · AppleAne 1.0.0.9"]
    end

    subgraph K_GLASS["3 патченных драйвера Borealis/Glass (live M4)"]
        WDDM["AppleAgxWddm 0.1.895.14 (3D G16G + MPO3)"]
        ANE2["AppleAne 2.0.7.2 (MCDM NPU 0)"]
        ISP2["AppleIsp 1.0.0.22 (AVStream ISP17)"]
    end

    subgraph HW["Кремний Apple Silicon через EL2 Stage-2 / DART / Firewall"]
        SIL["ANS2 NVMe · AGX3 G16G + DCP · H16 ANE · IMX958 ISP · BCM4388 · SN012776 · MTP · SMC · CRB fTPM"]
    end

    APPS --> MESA
    MESA --> WDDM
    APPS --> SVCS
    K_INREPO --> SIL
    K_GLASS --> SIL
```

### 4.1 10 in-repo WDK-драйверов ядра ARM64 (`HEAD f107c09`)

| Драйвер | Версия (`DriverVer`) | Класс / модель WDK | Назначение и ключевые механизмы |
| :--- | :--- | :--- | :--- |
| **`AppleAns.sys`** | **`1.0.0.13`** | `SCSIAdapter` (StorPort, `StartType = 0`) | Внутренний Apple ANS2 NVMe + NVMMU + SARTv3 + RTKit v12; 16 KiB физическое выравнивание очередей/TCB, 64-bit contiguous DMA (`DmaIdentityOnly = 1`), `PNPBus`, EL2-сброс `0xC6000008`. |
| **`ApplePower.sys`** | **`1.0.0.27`** | `System` (KMDF 1.33, `PEP0`/`SMC0`/`UCM0`) | Динамический DVFS PEP + совместная работа с EL2 CPPC v3, телеметрия SMC (батарея, AC/DC, термалы, MagSafe LED), USB-C PD (`CD3217`/ACE), Modern Standby S0ix, защита регистра `0x440F8` на T604x. |
| **`AppleWlanBt.sys`** | **`1.0.0.36`** | `Net` (WiFiCx, KMDF 1.33, MSI) | Broadcom `BCM4387` / `BCM4388` PCIe MsgBuf (Wi-Fi 6/6E, до `1.2 Гбит/с`, 802.11↔802.3, автоматическое восстановление после firmware trap и quirk-патчи). |
| **`AppleBt.sys`** | **`1.0.0.25`** | `Bluetooth` (BTHX/HCI, KMDF 1.33, MSI) | Выделенный PCIe Bluetooth 5.3 драйвер для `BCM4378` / `BCM4387` / `BCM4388` (`DEV_5F69`/`5F71`/`5F72`) с мгновенным авто-переподключением A2DP. |
| **`AppleAudio.sys`** | **`1.0.0.33`** | `MEDIA` (ACX, KMDF 1.33) | 4× (`Mac14,2`) и 6× (`Mac16,13` / MBP) усилители `SN012776` с целочисленным **Q31 DSP** защиты динамиков (лимитер пиков, термо- и excursion-защита, emergency mute), 3.5 мм `CS42L84` и AOP DMIC. |
| **`AppleInput.sys`** | **`1.0.0.19`** | `HIDClass` (KMDF 1.33 + `Vhf`) | Встроенная SPI-клавиатура (`--fn-mode`), DockChannel MTP мультитач-трекпад (Windows Precision Touchpad), датчик освещённости ALS (`0x41`) и датчик крышки/угла (`0xE4`). |
| **`AppleAgx.sys`** | **`1.0.0.14`** | `Display` (WDDM KMDOD) | 2D fallback дисплей (`APG0*`), UAT `VMID = 0` HVC-брокер, TDR-самовосстановление и wire-ABI `agx_drm_uapi.h` для in-repo `AppleAgxVkIcd.dll` (Vulkan 1.3.295). |
| **`AppleMedia.sys`** | **`1.0.0.8`** | `MEDIA` (KMDF 1.33 + `AppleMediaMft.dll`) | Аппаратные медиадвижки Apple (`MED0`: AVD/AVE — H.264, HEVC, VP9, ProRes) и COM-компонент Media Foundation Transform (`AppleMediaMft.dll`). |
| **`AppleCamera.sys`** | **`1.0.0.18`** | `Camera` (KMDF 1.33, `FrameServerMode`) | In-repo KMDF-драйвер Apple ISP (`CAM0`, 4-слотовая очередь, RTKit/DART-ISP, `PMGR1` контроль питания и `HVC 0xC6000036`/`0xC6000039`). |
| **`AppleAne.sys`** | **`1.0.0.9`** | `ComputeAccelerator` (KMDF 1.33, `ComputeOnly=1`) | In-repo драйвер Apple Neural Engine (`ANE0`, `dart-ane`, H14/H16 SRAM, `HVC 0xC600003B`/`0xC600003C`). |

### 4.2 3 патченных драйвера Borealis / Glass на живом M4 и 8 Mesa / Aurora UMD

Для полноскоростного 3D-рендера, MCDM-инференса на NPU и живого видеопотока с камеры на **MacBook Air M4 (`Mac16,13`)** развёрнуты 3 патченных драйвера из ветки `Glass-m4` (патчи экспортированы в `patches/glass/asiwin-m4-g16.patch`) и комплект из **8 пользовательских Mesa / Aurora UMD** (сборка `mesa-m4-latest` под ARM64 / ARM64EC / ARM64X):

1. **`AppleAgxWddm.sys` `0.1.895.14`** *(в репозиторном патче `patches/glass/asiwin-m4-g16.patch`: **`0.1.895.13`**)* — полнофункциональный WDDM 3D-драйвер для Apple AGX3 `G16G` (M4) и `G14G` (M2) в связке с `AppleDisplay` DirectScanout/MPO3, `/RELEASE` PE checksum и Pure-UMA бюджетом VRAM.
2. **`AppleAne.sys` `2.0.7.2`** — **MCDM-драйвер (`NPU 0`)** для 16-ядерного H16 Apple Neural Engine, выполняющий реальные вычисления под Windows (`linked-kernel-stack = 0x1350 < 0x2000`, безопасный `DxgkCbQueueDpc` вне DIRQL).
3. **`AppleIsp.sys` `1.0.0.22`** — **AVStream-драйвер камеры** (`ACPI\APC08132`) для 12 МП сенсора `IMX958 ISP17`, обеспечивающий живой цветной поток в системных приложениях Windows Camera / FrameServer.
4. **8 пользовательских Mesa / Aurora UMD (ARM64 / ARM64EC / ARM64X):**
   - Vulkan ICD (Mesa Honeykrisp 1.4 поверх D3DKMT): `vulkan_asahi.dll`, `vulkan_asahi_ec.dll` (+ `asahi_d3dkmt_icd.json`, `asahi_d3dkmt_icd_ec.json`);
   - Direct3D 11 (ARM64X): `AuroraD3D11.dll`, `AuroraD3D11_arm64.dll`, `AuroraD3D11_ec.dll`;
   - Direct3D 12 (ARM64X): `AuroraD3D12.dll`, `AuroraD3D12_arm64.dll`, `AuroraD3D12_ec.dll`.

*(Помимо внешнего комплекта, встроенные в Windows inbox-драйверы `USBXHCI.SYS`, `pci.sys` и `tpm.sys` работают напрямую поверх проброшенных контроллеров USB-C Port 1, PCIe Root Complex и EL2 CRB fTPM 2.0.)*

### 4.3 Пользовательские службы и утилиты

- **`AsiWinAgent` (`1.1.1`):** системный агент Windows ARM64, обеспечивающий высокоскоростной канал VLink (`4.88–5.5 MiB/s`), управление режимом клавиш `Fn` (`--fn-mode`), лимитом заряда батареи (`--charge-limit-status`), индикатором MagSafe (`--magsafe-led`) и горячим переподключением `XHC1` через EL2 HVC.
- **`AsiKbdBacklight` (`AsiKbdBacklight.exe`):** нативная утилита Windows 11 ARM64 в системном трее (single-instance guard, flyout-ползунок и экранный OSD) для плавного управления подсветкой клавиатуры FPWM1 через `HVC 0xC600000A`.
- **`AsiWinHealthSvc`:** служба контроля здоровья загрузки в контуре Wave 12 — подтверждает успешный старт активного слота A/B (`HVC 0xC6000042` `BOOT_HEALTHY`, снимая 120-секундный watchdog) и выполняет выгрузку и очистку аварийных дампов 4 MiB RAMOOPS (`HVC 0xC6000041`) в диагностический архив.
- **Установщик macOS (`installer/`):** исходный код нативного SwiftUI/SwiftPM установщика (`AsiWinInstaller` с выбором профиля A/B, Dry-Run движком и модульными тестами `AsiWinInstallerCoreTests`) присутствует в репозитории, однако готовый бинарный `.dmg` **ещё не публикуется** до завершения живого soak-цикла Wave 12/13.

---

## 5. Инженерные волны Wave 11, Wave 12 и Wave 13

### 5.1 Wave 11 — Production M4 Baseline (`0x01cf13bf` / Direct ICC `0x03cf13bf`)

Wave 11 зафиксировала стабильную производительную базу на физическом MacBook Air 15" M4 (`Mac16,13`):

- **42-битный 3D-стек AGX3 `G16G`:** полная поддержка 42-битных физических адресов DRAM (`0x10000000000+`), аппаратного 3D-рендера Direct3D 11/12 и Vulkan (через 8 Mesa/Aurora ARM64X UMD), 10-битного Display P3 (`2880×1864@60Hz`) и аппаратной композиции DWM/WinUI (Dota 2, Hello Neighbor, VK Video, `80/80` совпадений WinUI hover-тестов).
- **DirectScanout / MPO3 (`AppleDisplay`):** прямой вывод swapchain-буферов без лишнего копирования, корректное завершение `PresentId` на всех ветках окклюзии/отмены и полное устранение 40-миллисекундных таймаутов `ActiveScanout` (`215/215` в Wave 10B) на нагрузках `B0 → B0` (`MpoSameAlloc`).
- **66× ускорение GPU submit:** радикальная оптимизация конвейера отправки командных буферов в AGX firmware, снявшая CPU/KMD-узкое горлышко в 3D-нагрузках.
- **Pure-UMA VRAM Budget (`0.1.895.13` / `0.1.895.14`):** устранено двойное суммирование локального VRAM-бюджета (`Segment 1 + Segment 2` в одном `LocalBudgetGroup`, ранее раздувавшее бюджет до `~14.5 GiB` на 16 GiB M4). `Segment 1` переведён в `NonLocalBudgetGroup = 1`, размер апертуры масштабируется как `clamp(3/8 * RAM, 2 GiB, 16 GiB)` (`~6 GiB` на 16 GiB M4), reporting-only `UmaDedicatedVramSize` ограничен `clamp(RAM/4, 1 GiB, 4 GiB)` (`~4 GiB`), а пул `G17PrimaryPool` сокращён с `384 MiB` до `128 MiB` (`+256 MiB` возвращённого NonPaged RAM при старте).
- **Direct ICC vGIC (`HV_WIN_FLAG_VGIC_DIRECT_ICC`, bit 25):** zero-trap быстрый путь прерываний поверх аппаратных `ICH_LR0..7_EL2` Apple M4.

### 5.2 Wave 12 — Безопасность EL2, изоляция macOS, Vault, BitLocker и A/B Rollback

Вся логика Wave 12 реализована в виде freestanding C11 модулей в `hypervisor/el2_security/` (нулевые зависимости от libc, `0` heap-аллокаций, `0` FPU-операций) и активируется в **Профиле A (`wave12_gaming_wx`, `0x0000000793cf13bf`)**:

- **ANS2 LBA-Firewall + Compacted Virtual GPT (`ans_firewall`):** TOCTOU-защищённый фаервол NVMe на уровне EL2 (shadow-очереди SQ/DSM, ограничение SART строго пределами гостевой RAM и 3-страничная MMIO-ловушка). Любые попытки чтения/записи разделов macOS APFS, Recovery, Preboot и `ASIWIN_EL2_VAULT` блокируются с синтетическим NVMe CQE об ошибке, а при чтении GPT гость получает **компактную виртуализированную таблицу GPT**, в которой только разрешённые разделы Windows (`WINESP`, `WIN11`, `WIN_GAMES`) упакованы в смежные слоты `0..N-1` с пересчитанными CRC Primary/Backup заголовков.
- **64 MiB ChaCha20-Poly1305 AEAD Vault (`ASIWIN_EL2_VAULT`, `vault`):** EL2-приватный шифрованный раздел (GPT Type GUID `A51E1200-BA07-4F7D-8C2A-E127A0170001`, заголовок `ASIVAULT`, блок `4096 B`) с автономной криптографией (SHA-256, HMAC-SHA256, HKDF-SHA256, RFC 8439 ChaCha20-Poly1305 AEAD), привязкой мастер-ключа к железу (`ECID` + `die-id` + `board-id` + `serial-number`), разделением доменов (`FTPM_NV`, `UEFI_NVRAM`, `AB_BOOT_META`) и двухбуферным A/B ping-pong коммитом с монотонными эпохами (защита от обрыва питания).
- **DART DMA Lockdown (`dma_wx`, bit 33):** жёсткое ограничение трансляции `DART-T8020` / `DART-T8110` (USB и PCIe) исключительно диапазонами гостевой RAM вместо `BYPASS_DART`.
- **Thin-EL2 Stage-2 `W^X` (`dma_wx`, bit 28):** контроль прав страниц ядра гостя на аппаратной 16 KiB гранулярности Stage-2 с инвариантом `!(W && X)`.
- **fTPM 2.0 CRB (`0x0F4000000`) + Secure Boot + Authenticated NVRAM (`HVC 0xC6000040`):**
  - В `ftpm_bitlocker`: NIST SP 800-90A HMAC-SHA256-DRBG, NIST P-256 ECC/ECDSA/ECDH, раздельные иерархии `EPS`/`SPS`/`PPS` (формат ATPM v2 в Vault), блокировка экспорта/импорта `0xC6000038` в сборках `BETA`/`PROD`.
  - В `nvram_auth`: 512 KiB EL2-приватное хранилище аутентифицированных переменных UEFI 2.10 (поддержка переменных до `64 KiB`, включая Microsoft `dbx`), односторонняя блокировка неаутентифицированной записи в `PK`/`KEK`/`db`/`dbx` на `EndOfDxe` и запечатывание в `ASIWIN_EL2_VAULT`.
- **4 MiB RAMOOPS Blackbox (`HVC 0xC6000041`, `blackbox_ab`, bit 34):** crash-only outbound-регистратор (`ASIBB01\0`, IEEE CRC-32, регистры сбоя EL2, PC всех ядер, 256 трасс-событий, 64 KiB буфер логов с очисткой секретов); разрешены только `OP_QUERY` и `OP_READ_AND_WIPE`, входящего канала управления нет.
- **Ed25519 A/B Rollback (`HVC 0xC6000042`, `blackbox_ab`, расширение `ASISIG00` 160 байт):** автономный верификатор RFC 8032 Ed25519 с защитой от отката версий и 3-strike 120-секундным сторожевым таймером — если новый слот 3 раза не получил подтверждение `BOOT_HEALTHY` от `AsiWinHealthSvc`, EL2 автоматически откатывается на предыдущий рабочий слот без входа в macOS или 1TR.

### 5.3 Wave 13 — Вложенная виртуализация `FEAT_NV2` (`hypervisor/el2_security/nv2_nested/`)

Wave 13 добавляет **Профиль B (`wave13_security_nv2`, `0x00000007f3cf13bf`)**, использующий аппаратное расширение ARMv8.4-A **`FEAT_NV2`** на Apple Silicon для запуска гипервизора Microsoft `hvax64.exe` (Hyper-V / VBS / HVCI / WSL2) как гостевого L1 vEL2 под L0-гипервизором AsiWin:

- **Машина состояний `VNCR_EL2` (`hv_win_nv2_state`):** точная разметка `nvMem`, вычисление эффективного `HCR_EL2` (`HCR_NV | HCR_NV2` + `HCR_NV1` при `vHCR_EL2.E2H == 0`), синтез `ID_AA64MMFR2_EL1.NV = 0b0010`, обработка `ERET` (L1 ↔ L2) и инжекция виртуальных исключений в L1 с сохранением M4 `WFI → WFE`.
- **Теневой Stage-2 MMU `4K → 16K` (`hv_win_nv2_s2`):** композиция 4 KiB таблиц `hvax64.exe` (`L2-IPA → L1-IPA`) с 16 KiB аппаратными таблицами Apple Silicon (`L1-IPA → Host-PA`). Конфликт W^X между 4 KiB субстраницами внутри одной 16 KiB страницы разрешается детерминированным fault-and-flip трекингом с гарантией `!(hw_W && hw_X)`, при этом исключения L0 (EL2 RAM, `ASIWIN_EL2_VAULT`, SART/ASC, PMGR, USB Port 0) жёстко недоступны даже скомпрометированному L1.
- **Строгий резерв `VMID 0` за AGX UAT:** `VMID 0` навсегда закреплён за GPU UAT TLBI (`0xC6000011..13`), `VMID 1` — за L1 `hvax64.exe`, а `VMID 2..63` распределяются по LRU между теневыми корнями L2 (VTL0 / VTL1 / WSL2) с корректным сохранением/восстановлением активного `VTTBR_EL2` вокруг GPU TLBI.
- **Мультиплексор `ICH_LR0..7_EL2` и вложенные таймеры (`hv_win_nv2_gic_timer`):** L0 перехватывает обращения L1 к до 16 виртуальным List Registers и аппаратно мультиплексирует наиболее приоритетные активные/ожидающие прерывания на реальные 8 регистров `ICH_LR0..7_EL2` процессора M4 (с доставкой Maintenance IRQ PPI 25 в L1), виртуализирует `CNTHP_*` (PPI 26) и `CNTHV_*` (PPI 28) и вычисляет `hw_CNTVOFF_EL2 = l0_cntvoff + l1_vcntvoff` без дрейфа QPC.
- **Read-only телеметрия `HVC 0xC6000043` (`HV_WIN_HVC_NV2_CTRL`):** позволяет гостю и диагностике проверить профиль (`gaming_wx` против `security_nv2`) и статус вложенного режима.

### Сводная таблица новых HVC и профилей Wave 12–13 (`specs/platform_abi.json`)

| Идентификатор / Профиль | Значение | Подсистема и роль |
| :--- | :--- | :--- |
| `HV_WIN_HVC_NVRAM` | `0xC6000040` | EL2-приватный аутентифицированный UEFI NVRAM (в `ASIWIN_EL2_VAULT`, без коллизии с `0xC6000039` `CAM_CTRL`) |
| `HV_WIN_HVC_BLACKBOX` | `0xC6000041` | 4 MiB RAMOOPS crash-only flight recorder (outbound `QUERY` / `READ_AND_WIPE`) |
| `HV_WIN_HVC_BOOT_HEALTH` | `0xC6000042` | Подтверждение `BOOT_HEALTHY` от `AsiWinHealthSvc` и телеметрия A/B отката |
| `HV_WIN_HVC_NV2_CTRL` | `0xC6000043` | Read-only возможности и статус вложенной виртуализации Wave 13 `FEAT_NV2` |
| **Profile A (`wave12_gaming_wx`)** | `0x0000000793cf13bf` | Wave 11 Direct ICC + Thin-EL2 `W^X` (bit 28) + Auth NVRAM (31) + ANS LBA-firewall (32) + DART lockdown (33) + RAMOOPS (34); `hypervisorlaunchtype off`, 100% нативный игровой FPS |
| **Profile B (`wave13_security_nv2`)** | `0x00000007f3cf13bf` | Profile A + `NV2_NESTED` (bit 29) + `NV2_VBS` (bit 30); нативный Hyper-V / VBS / WSL2 + аварийный BCD-пункт `{asiwin-thin-el2}` |

---

## 6. Верификация SSOT (`23` контракта) и ключевые Post-Mortem

### 6.1 Единый источник правды (`specs/hardware_contracts.json` + `specs/platform_abi.json`)

Скрипт `tools/verify_specs.py` (чистый Python 3 stdlib, без внешних зависимостей) принудительно проверяет **`23` кросс-слойных контракта** между INF, kernel C, ABI видеодрайвера, ACPI, EDK2, EL2-гипервизором и live-скриптами:

- **Проверки 01–18 (базовый стек и безопасность железа):** схема SSOT; DCH-контракты всех `10` канонических INF (+ внешний `AppleAgxWddm`), `PnpLockdown = 1`, `DIRID 13`, `NTarm64` и `StartType`; нулевой дрейф wire-ABI `agx_drm_uapi.h` (`0` сырых указателей, 15 `_Static_assert`); манифесты Vulkan ICD / COM MFT / Borealis UMD; статический скан kernel C (`0` `float`/`double`, `0` запрещённых небезопасных C-вызовов); PA-выравнивание в `AppleAns`; защита динамиков Q31 DSP в `AppleAudio`; защита регистра `0x440F8` в `ApplePower`; TDR-самовосстановление в `AppleAgx`; защита BCD в `harden_windows_update.ps1`; жёсткая защита USB-C Port 0 (`skip_mask = 1u`) в `m1n1`; AST-запрет импорта `m1n1.setup` / `m1n1.hw.pmu` в 7 live-скриптах `bringup/`; отсутствие MMIO/IRQ-коллизий по 7 профилям SoC; синхронизация `.sln`/`.vcxproj` и WDK-манифеста; паритет SPI/MSI EL2 ↔ ACPI; инварианты S0ix, SMBIOS UUIDv5 и fTPM Hello.
- **Проверки 19–23 (Wave 12 и Wave 13):**
  - **Check 19:** отсутствие коллизий в реестре HVC (`0xC6000039` строго за `CAM_CTRL`, запрет возврата `ASI_NVVARS_RUNTIME_HVC_ID` на `0xC6000039`);
  - **Check 20:** синхронизация кодогенерации `tools/gen_platform_abi.py --check` (`specs/platform_abi.json` → C/Python/EDK2 заголовки);
  - **Check 21:** паритет `AsiWinPkg.dsc` ↔ `.fdf` (включая `EnrollFromDefaultKeysApp`), присутствие `AsiWinTpm2ConfigDxe` в `APRIORI DXE` строго до `Tcg2Dxe`, `PcdMaxAuthVariableSize >= 0x10000` и `ASI_NVVARS_RUNTIME_HVC_ID == 0xC6000040`;
  - **Check 22:** наличие всех 6 модулей безопасности Wave 12 (`ans_firewall`, `vault`, `dma_wx`, `ftpm_bitlocker`, `nvram_auth`, `blackbox_ab`) с `0` FPU/heap/banned-calls, целостность `pack_boot_bin.py` (`ASISIG00` low-16 биты, сохранение замороженных флагов Wave 11 `0x01cf13bf`/`0x03cf13bf`, непересекаемость битов `28..34`);
  - **Check 23:** сосуществование Wave 13 `FEAT_NV2` (`nv2_nested` `0` FPU/heap, жёсткий резерв `VMID 0` за AGX UAT, обработка `16K`/`4K` субстраничного `W^X` и безопасный дефолт `-BootProfile` в `harden_windows_update.ps1`).

Помимо Tier 0 (`verify_specs.py`), в контуре работают freestanding C11 тесты драйверов и модулей `hypervisor/el2_security/` под `ASan`/`UBSan` (включая симуляцию враждебного гостя `evil_guest_test`), `pytest`-сьюты (`>200` тестов), Swift Testing (`AsiWinInstallerCoreTests`), `iasl -d` для 7 SoC и эмуляция `qemu-watari` / `tcg-el2`.

### 6.2 Ключевые аппаратные Post-Mortem (M2 и M4)

1. **ANS2 NVMe (`AppleAns`): 4 KiB VA против 16 KiB PA и DRAM выше 32 GiB.** Очереди ANS2 и NVMMU TCB требуют 16 KiB физического выравнивания (виртуальное 4 KiB давало отказ в 75% запусков), а `StorPortGetUncachedExtension` ограничен 4 GiB. Решено расчётом сдвига по `StorPortGetPhysicalAddress()`, переходом на `StorPortAllocateContiguousMemorySpecifyCacheNode(..., MmCached)` и объявлением `PNPBus (15)` в `AppleAns.inf`.
2. **M4 Pure-UMA VRAM double-counting и таймауты MPO3 `B0 → B0` (`0.1.895.11`–`0.1.895.14`).** Публикация `Segment 1` и reporting-only `Segment 2` в одном `LocalBudgetGroup` заставляла `dxgmms2` суммировать оба сегмента, раздувая локальный бюджет VRAM; разделение групп (`NonLocalBudgetGroup = 1`) и сжатие `G17PrimaryPool` вернули `+256 MiB` NonPaged RAM. Параллельно в `AppleDisplay` устранены 100% 40-миллисекундных таймаутов `ActiveScanout` на `MpoSameAlloc` за счёт точной проверки активных записей (`PrimaryWriteReferenceCount > 0`).
3. **Фатальный Data Abort в `-b RELEASE` UEFI (`VBAR_EL1 == 0`).** После `ArmEnableMmu()` XIP-модуль `ArmVirtPrePiUniCoreRelocatable` отображается как read-only; запись кэшируемого флага HVC-зонда в `AsiWinHvcSerialPortLib` ломала RELEASE-сборку. Перевод библиотеки в полностью stateless-режим открыл путь к `14.5 с` Quiet RELEASE загрузке на M4.
4. **MTP RTKit, `GFX-ASC` UAT write fault и `dwmcore.dll`.** Решены выравниванием `dart-mtp` на `SZ_32M`, ответом на `RTKIT_EP_OSLOG GetBuf`, исправлением прав записи в `kT8112Table[18]` (`0x23b3d0000`) и корректным гейтом `OpenAdapter10_2` для `dwm.exe`.

---

## 7. Совместимость ПО, лицензии и честные ограничения

### Совместимость приложений, Prism x64 и Windows Update

Нативный ARM64-софт исполняется на полной скорости кремния Apple Silicon. Пользовательские x86/x64-приложения запускаются через **Windows 11 24H2/25H2 Prism** с аппаратной поддержкой проброшенных 1:1 инструкций `FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2` и `FEAT_LSE` (AVX/AVX2/FMA поверх 128-bit NEON; AVX-512 не поддерживается).

Для защиты от неконтролируемого сброса `BCD` и авто-включения HVCI на тестово-подписанных сборках при обновлениях Windows применяются `tools/wdk_build/harden_windows_update.ps1 -BootProfile` (безопасный дефолт — Profile A `Gaming/Thin-EL2`, opt-in ветка для Profile B `SecurityDevNV2`) и задача `AsiWinBootGuard`. Контейнер macOS APFS и цепочка iBoot изолированы от Windows (в Wave 12 — аппаратно и на уровне EL2 ANS2 LBA-firewall + DART lockdown).

### Лицензирование и открытый репозиторий

- **Репозиторий:** [https://github.com/Nikita56792/asiwin](https://github.com/Nikita56792/asiwin)
- **Лицензии:** **MIT** (основная кодовая база AsiWin), **BSD-2-Clause-Patent** (модули `firmware/AsiWinPkg/` и файлы с соответствующим `SPDX-License-Identifier`), **GPL-2.0-or-later OR MIT** (модули безопасности EL2 и `FEAT_NV2` в `hypervisor/el2_security/`).
- **Отсутствие сторонних бинарников и инсталлятора:** репозиторий строго clean-room — **нет** прошивок Apple, **нет** бинарников/образов Microsoft Windows и **нет** опубликованного готового `.dmg`-установщика (исходный код `installer/` собирается локально из репозитория). Пользователь использует собственный лицензионный дистрибутив Windows 11 ARM64 и извлекает вендорные прошивки строго read-only со своего Mac (`tools/wdk_build/extract_macos_firmware.py`).

### Честный перечень открытых ограничений

:::warning Ограничения текущего этапа (`HEAD f107c09`)
1. **Тестовая подпись драйверов (`testsigning = on`) → нет kernel-level античитов и production HVCI:** до получения EV-сертификата и прохождения Microsoft Partner Center Attestation / WHQL (`testsigning = off`) драйверы ядра подписаны тестовым сертификатом. Античиты уровня ядра (**Easy Anti-Cheat**, **BattlEye**, **Vanguard**, **Ricochet**, **FACEIT AC**) закономерно блокируют запуск, а включение HVCI на test-signed `AppleAns.sys` приводит к `BSOD 0x7B`. Проект принципиально не реализует обходы DSE/античитов.
2. **Внешний DisplayPort (Ext DP) и USB4 / Thunderbolt пока не работают на живом железе:** инфраструктура `ATC1` / `DCPext0` и opt-in флаг `HV_WIN_FLAG_EXT_DP` подготовлены, но живой bring-up внешнего вывода видео и USB4/TB ещё впереди.
3. **Постоянные аппаратные ограничения — Touch ID (SEP) и аппаратный TSO на M4:**
   - **Touch ID / Apple SEP** аппаратно и криптографически привязан к iBoot/macOS (под bare-metal `kmutil --raw` у AP нет доступа к SEP RNG/ключам); штатная замена — Windows Hello PIN поверх EL2 fTPM 2.0 и внешние USB FIDO2 ключи.
   - **Аппаратный TSO (`ACTLR_EL1.TSO_EN`) на Apple M4** заблокирован SPTM и недоступен (флаг `--tso` работает только на M1–M3).
4. **Живой multi-reboot soak Wave 12 и Wave 13 в процессе:** модули Wave 12 (ANS2 LBA-firewall, 64 MiB Vault, DART lockdown, многократная холодная перезагрузка с авторазблокировкой BitLocker, 3-strike A/B откат, RAMOOPS) и Wave 13 (`FEAT_NV2` Hyper-V / VBS / WSL2) реализованы в `hypervisor/el2_security/` и проходят поэтапную живую валидацию (Stages 1–5) на физическом MacBook Air M4; публикация готового бинарного установщика запланирована после завершения этого цикла.
5. **x86/x64 драйверы ядра (`.sys`) не поддерживаются:** фундаментальное ограничение Windows on ARM (Prism транслирует только пользовательский режим EL0).
:::
