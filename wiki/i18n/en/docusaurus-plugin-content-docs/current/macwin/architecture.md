---
id: architecture
title: "MacWin (AsiWin): Native Windows 11 ARM64 on Apple Silicon"
sidebar_label: "MacWin / AsiWin (Apple Silicon)"
sidebar_position: 1
description: "Technical architecture of AsiWin (MacWin) for native bare-metal boot and dual-boot of Windows 11 ARM64 on Apple Silicon: boot chain, EL2 hypervisor, dynamic ACPI, ARM64 kernel drivers, SwiftUI installer, and verification status."
---

# MacWin (AsiWin): Native Windows 11 ARM64 on Apple Silicon

**AsiWin** (tracked in the Parhelio knowledge base as **MacWin / AsiWin**) is an active research and engineering (R&D) project targeting native bare-metal boot and dual-boot of **unmodified Windows 11 ARM64** alongside macOS on Apple Silicon Macs (`M1`, `M2`, `M4`, `M4 Max`) without emulating the CPU, GPU, NVMe, or USB, and without patching Windows kernel binaries (`ntoskrnl.exe` / `hal.dll`).

:::info Trademark Notice and Project Status
References to **Windows 11 ARM64** are strictly descriptive technical usage (nominative fair use). **Windows** is a registered trademark of Microsoft Corporation; **Apple Silicon** and **macOS** are trademarks of Apple Inc. AsiWin is an independent research project unaffiliated with Apple Inc. or Microsoft Corporation.

The project is currently in **active development and hardware bring-up (Phase L4 / Wave 3 Hardening)**: the core bare-metal stack (EL2 hypervisor, EDK2, 8 cores, 30-bit display, internal NVMe, built-in keyboard and trackpad, USB-C Port 1, PCIe Root Complex) has passed live verification on physical **MacBook Air M2 (`Mac14,2` / `T8112`)** hardware booting from RAM (WinPE / Windows Setup), while permanent standalone installation to a `WIN11` partition, live bring-up on **M4 Max (`T6041`)**, full hardware 3D rendering, and WHQL/Secure Boot remain upcoming milestones.
:::

---

## 1. Architectural Motivation: Why a Thin EL2 Hypervisor Is Required

Apple Silicon cores natively support **4 KiB** memory pages at `EL1`/`EL0` (`ID_AA64MMFR0_EL1.TGran4`), allowing an unmodified Windows 11 ARM64 kernel to execute natively. However, four fundamental mismatches exist between Apple Silicon hardware and the `ntoskrnl.exe` + `hal.dll` architectural contract:

1. **ARM GICv3 interrupt controller vs. Apple AIC.** `hal.dll` requires a standard **GICv3** controller (`GICD`/`GICR` in `MADT`) with hardware priority masking (`ICC_PMR_EL1`) and a `lazy-IRQL` model. Apple's **AICv1 / AICv2 / AICv3** controllers lack priority masking and are incompatible with GICv3, while Microsoft's HAL extension interface (`halext`) is NDA-restricted.
2. **Timer delivery via EL2 FIQ.** On Apple Silicon, ARM Generic Timer interrupts are delivered as `EL2 FIQ` (via `VM_TMR_FIQ_ENA_EL2`) rather than standard GIC PPIs `27` and `30`.
3. **4 KiB (CPU) vs. 16 KiB (GPU UAT / DART) page granularity.** Apple AGX's graphics address translator **UAT** and the **DART** IOMMU operate on 16 KiB pages. If CPU and GPU share `VMID = 0`, every Windows CPU TLB invalidation flushes GPU translations, causing severe 3D performance degradation (roughly `9x`).
4. **Platform-specific WFI, PMU, and 30-bit DCP display.** On M2, deep `WFI` with `CYC_OVRD_WFI_MODE = 0` zeroes registers `x0..x18`; the non-standard Apple PMU raises `EC = 0x3F` during Windows boot; and the built-in DCP display scans out 30-bit `x2r10g10b10` while `bootmgfw.efi`, `winload.efi`, and `BasicDisplay.sys` render 8-bit `BGRX8`.

To keep Windows binaries completely unmodified, AsiWin introduces a **thin EL2 hypervisor (`unified-m1n1-win`)** built on `AsahiLinux/m1n1`: CPU instructions, NVMe DMA, USB/PCIe traffic, and MTP packets are not emulated — EL2 traps only system registers (`GICv3`, `PSCI`, `PMU`, `UAT TLBI`) and passes real MMIO apertures through Stage-2 translation tables.

---

## 2. Boot Chain and EL2 Hypervisor Architecture

Two boot modes are supported: **USB-C debug tether** (loading `m1n1.macho` and images into RAM over Port 0 via `bringup/m2_live_l2.py` without touching the SSD) and the **standalone `ASIBOOT0` container** (`hypervisor/pack_boot_bin.py`), which bundles `m1n1.bin`, a 160-byte manifest with `CRC-32`/`SHA-256`, and a 16 KiB-aligned XZ-compressed UEFI `.fd` image for installation into a dedicated APFS stub volume alongside macOS.

```mermaid
flowchart TB
    subgraph BOOT["1. Apple Silicon Early Boot"]
        IBOOT["Apple iBoot (APFS stub volume, macOS in Full Security)"]
        LOADER["m1n1 chainload over USB-C Port 0 OR standalone ASIBOOT0 image"]
    end

    subgraph EL2["2. Thin EL2 Hypervisor: unified-m1n1-win (branch win11-multi-soc)"]
        VGIC["hv_win_vgic & hv_win_msi: lock-free FIQ, GICD/GICR, SPI 512..703 MSI, 704..715 fixed"]
        PSCI["hv_win_psci: SMP 8/16 cores, CYC_OVRD / TWI-WFE, PSCI_CPU_SUSPEND & SYSTEM_SUSPEND"]
        VMID["hv_win_vmid: Stage-2 VMID=1 isolation from GPU UAT VMID=0 via HVC TLBI broker"]
        BLIT["hv_win_fb_shadow (0xc15): BGRX8 → x2r10g10b10 at 60 Hz with row dirty-hashing"]
        HANDOFF["Bare-Metal Handoff (0xc14 / 0xc16): PCIe (f1), xHCI Port 1 (f2), ANS2 (f4), MTP/SMC (f8), AGX (f16), CRB fTPM (f32), TSO (f64)"]
    end

    subgraph UEFI["3. EL1 UEFI Firmware: EDK2 AsiWinPkg & Dynamic ACPI"]
        ACPI["AsiWinAcpiDxe + asi-acpigen (7 SoC profiles): MADT, PPTT, GTDT, FADT, TPM2, MCFG, DBG2, DSDT"]
        DXE["AppleVgicSelfTestDxe (53/53) | AsiWinSmbiosDxe (UUIDv5) | AsiWinSimpleFbDxe | AsiWinRamDiskDxe | AppleAnsDxe"]
    end

    subgraph OS["4. Unmodified EL1/EL0 OS: Windows 11 ARM64"]
        WINBOOT["bootmgfw.efi → winload.efi → ntoskrnl.exe & hal.dll (native 4 KiB pages)"]
        DRVS["7 ARM64 WDK Drivers + AppleAgxVkIcd.dll + inbox USBXHCI.SYS, pci.sys, tpm.sys"]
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

### 2.1 Core Subsystems of `unified-m1n1-win` (EL2)

- **`hv_win_vgic` and `hv_win_msi`:**
  - Uses `VENG1 = 0` with software emulation of `ICC_*_EL1` and direct `HCR_EL2.VI` assertion (`hw_set_vi()` + `isb`), byte-granular `IPRIORITYR` access, and a complete `running_priority` / `ICC_PMR_EL1` model.
  - `hv_exc_fiq()` implements a lock-free fast path for Windows: clearing `SYS_IMP_APL_IPI_SR_EL1` (`IPI_SR_PENDING`) + `dsb ish` + `isb` executes strictly **before** draining SGI/SPI queues, without acquiring the global `bhl` spinlock; each secondary core enables `VM_TMR_FIQ_ENA_EL2` (`ENA_P | ENA_V`) and clears `CNTHCTL_EL1PTEN`.
  - Distributor and redistributor state uses atomic operations (`__atomic_or_fetch` / `__atomic_and_fetch`), with SPI routing via `GICD_IROUTER` over IPIs.
- **`hv_win_psci` and CPU invariants:**
  - Multi-cluster SMP (`4E+4P` on M2, `4E+6P+6P` on M4 Max).
  - Register retention across `WFI`: `CYC_OVRD_WFI_MODE(2)` on M2; on M4 Max (where `apple_sysregs_unlocked == false`), an `exc_guard` probe falls back to trapping `HCR_EL2.TWI` and executing a safe `WFE` in EL2.
  - Time synchronization (`hv_set_time_stealing(false, true)`, `CNTVOFF_EL2 = 0` across all cores) prevents `KeQueryPerformanceCounter` drift.
  - Incompatible extensions are masked (`ID_AA64DFR0_EL1.PMUVer = 0`, `HACR_EL2[56]`, `SME`/`MTE` in `ID_AA64PFR1_EL1`), while x64 translation accelerators (`FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2`, `FEAT_LSE`) pass through to Windows 1:1.
  - Wave 3 adds `PSCI_CPU_SUSPEND` and `PSCI_SYSTEM_SUSPEND` handlers (host-verified; full sleep/wake across all RTKit coprocessors awaits live M2 validation).
- **`VMID = 1` vs. GPU UAT `VMID = 0` isolation (`hv_win_vmid.c`):**
  - Windows Stage-2 tables (`VTTBR_EL2`) run under `VMID = 1`, while hardware GPU UAT uses `VMID = 0`. UAT invalidations requested by `AppleAgx.sys` pass through an EL2 HVC broker (`uat_tlbi_enter_vmid0`), which executes `dsb oshst`, temporarily switches to `VMID = 0`, issues `TLBI ASIDE1OS / VAE1OS / VMALLE1OS`, and restores `VMID = 1`.
- **30-bit shadow display blitter (`P_HV_WIN_FB_SHADOW = 0xc15`):**
  - When `depth & 0xFF == 30`, the guest receives a 16 MiB `Normal-NC / WC` shadow buffer in DRAM (`0xBD0000000`) via FDT `simple-framebuffer`, while EL2 retains exclusive access to the hardware DCP buffer (`0xBE18B0000`).
  - On each tick, EL2 hashes scanlines with a 64-bit `row_hash[y]` and converts only dirty pixels via `bgrx8_to_x2r10g10b10()` (`(c << 2) | (c >> 6)`), delivering 60 Hz full-frame output at under `0.1 ms` overhead.
- **Bare-metal handoff bitmask (`P_HV_WIN_INIT = 0xc14`):**
  - M2-verified baseline (`--flags 0xF`): `bit 0` (`0x1`) PCIe + DART/MSI; `bit 1` (`0x2`) USB-C Port 1 xHCI (`skip_mask` hard-protects debug Port 0); `bit 2` (`0x4`) ANS2 NVMe (SARTv3 + RTKit v12, `BOOT_STATUS = 0xDE71CE55`, SART allow-region covering all guest RAM); `bit 3` (`0x8`) DockChannel MTP + SMC + `tpmtfw` (preloaded via `P_HV_WIN_MTP_FW = 0xc16`).
  - Opt-in Wave 2/3 flags: `0x10` (`AGX0` MMIO), `0x20` (`--enable-tpm` CRB fTPM 2.0 `hv_win_tpm.c`), `0x40` (`--tso` global hardware `ACTLR_EL1.TSO_EN` on M1–M3, auto-skipped on M4), `0x80` (`PEP0`/`SMC0`/`UCM0`), `0x100` (`AUD0`), `0x200` (`CAM0`), `0x400` (external DP 1.4 strictly on Port 1 `ATC1`).
- **Deterministic collision-free SPI map (`hv_win_msi.h` ↔ `asi-acpigen`):**

| Guest SPI (GSIV) | Assignment | M2 (`T8112` AIC2) | M4 Max (`T6041` AIC3) |
| :--- | :--- | :--- | :--- |
| `512 .. 703` (`192`) | PCIe GICv2m MSI Frame (`MADT`) | `apcie` `793..824` (`32`) | `apcie0` `2071..2102` (`32`) |
| `704 .. 707` (`4`) | `XHC1` (`usb-drd1`, Port 1) | `1112 .. 1115` | `1651 .. 1654` |
| `708 .. 711` (`4`) | `XHC2` (`usb-drd2`, Port 2) | — | `1683 .. 1686` |
| `712` (`1`) | `ANS0` (ANS2 NVMe when IRQ exceeds `1019`) | 1:1 `724` | `2583` → `712` |
| `713` (`1`) | `COM0` (`uart0` when IRQ exceeds `1019`) | 1:1 `739` | `1559` → `713` |
| `714` / `715` | `AGX0` / `CAM0` (EL2 ↔ ACPI parity) | `697` / `269` (or remapped) | `714` / `715` |

---

## 3. EDK2 Firmware (`AsiWinPkg`), Dynamic ACPI, and 7 SoC Profiles

The `firmware/AsiWinPkg/` UEFI firmware builds natively on macOS with the `CLANGDWARF` toolchain (Homebrew LLVM 22) in roughly `4.5 s` without Docker or Linux VMs, producing a `3.00 MiB` ARM64 Image-compatible `.fd`.

### Key `AsiWinPkg` DXE Drivers

- **`AsiWinAcpiDxe` + `asi-acpigen` (`acpi/src/`):** Freestanding C11 library generating `MADT` rev 6, `PPTT` rev 3 (with L1I/L1D/L2 cache hierarchy and heterogeneous clusters for the Windows scheduler), `GTDT`, `FADT` (including `LOW_POWER_S0_IDLE_CAPABLE`), `TPM2`, `MCFG`, `DBG2`, and a compiled `DSDT` (`_LPI`, `ATC0`/`ATC1`, `CAM0`, `AGX0`). Verification covers `7/7` SoC profiles with byte-exact `iasl -d` roundtrips and `0` errors/warnings.
- **`AppleVgicSelfTestDxe`:** Built-in suite of **53 vGICv3 conformance checks** executed prior to handing off to `bootmgfw.efi` (`53/53 PASS` on live M2 Air and QEMU TCG-EL2).
- **`AsiWinSmbiosDxe`:** Reads the real Mac serial number from the Apple Device Tree (`serial-number`) and derives a **deterministic UUIDv5** (SMBIOS Types 0/1/2/3), keeping Windows 11 activation and licenses stable across reboots.
- **`AsiWinSimpleFbDxe`, `AsiWinRamDiskDxe`, `AppleAnsDxe`:** Register GOP over `simple-framebuffer` (`0xBD0000000`), verify the 4 KiB `WRAMDSK1` trailer via `CRC-32` for loading `winram-l4-signed.img`, and expose UEFI `BlockIo` for storage.

### Supported SoC Profiles (`acpi/src/profiles.c`)

| `asi-acpigen` Profile | Platform / SoC | CPU Topology | PA Width / DRAM Base | vGIC Window (`GICD` / `GICR`) | Verification Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `t8112-8c` | M2 Air (`Mac14,2` / `T8112`) | `8` (`4E + 4P`) | 36-bit / `0x800000000` | `0xF0000000` / `0xF1000000` | **Live bare-metal L1–L4 PASS** |
| `t6041-16c` | M4 Max (`Mac16,5` / `T6041`) | `16` (`4E + 6P + 6P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | QEMU + EL2 Host + `ASIBOOT0` + IODT (`830/830`) PASS |
| `t6041-14c` | M4 Max binned (`T6041`) | `14` (`4E + 5P + 5P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | ACPI + `iasl -d` PASS |
| `t8132-10c` | M4 (`Mac16,3` / `T8132`) | `10` (`6E + 4P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | ACPI + `iasl -d` PASS |
| `t6021-12c` | M2 Max (`T6021`) | `12` (`4E + 4P + 4P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | ACPI + `iasl -d` PASS |
| `t8103-8c` | M1 (`J313` / `T8103`) | `8` (`4E + 4P`) | 36-bit / `0x800000000` | `0xF0000000` / `0xF1000000` | ACPI + `qemu-watari` PASS |
| `qemu-m4max` | Emulated M4 Max (`AICv3`, 1 TB) | `16` (`4E + 6P + 6P`) | 42-bit / `0x10000000000` | `0x5000000000` / `0x5100000000` | `qemu-watari` + `tcg-el2` PASS |

### Architectural Differences: M2 (`T8112`) vs. M4 Max (`T6041`)

| Parameter | Apple M2 Air (`Mac14,2` / `T8112`) | Apple M4 Max (`Mac16,5` / `T6041`) |
| :--- | :--- | :--- |
| **Stage-2 Physical Addressing** | 36-bit (`PARange = 1`), DRAM at `0x800000000` | 42-bit (`PARange = 3`, `SL0 = 2`, `T0SZ = 22`), DRAM at `0x10000000000` (`1 TB` base) |
| **Interrupt Controller** | `AICv2` (~`1,200` lines) | `AICv3` (`0x502400000`, `max_irq = 4096`, `stride = 0x4A00`) |
| **`CNTFRQ_EL0` Frequency** | `24 MHz` (`PMCCNTR = CNTPCT * 100`) | `1 GHz` (`PMCCNTR = CNTPCT * 4`) |
| **Apple `IMP_DEF` sysregs / WFI** | Unlocked; `CYC_OVRD_WFI_MODE(2)` | Locked by SPTM; `exc_guard` + `HCR_EL2.TWI` → `WFE`; `--tso` skipped |
| **ANS2 NVMe BAR & SART** | Unified BAR (`0x27BCC0000`), `SARTv3`, IRQ `724` | Split BAR (`NVMe 0x44DCC0000`, `NVMMU 0x40DCC0000`), `SARTv3/v4`, IRQ `2583` → SPI `712` |
| **GPU AGX / Audio / Wi-Fi** | `G14G`; 4× `SN012776` + `CS42L84` (`i2c3`); `BCM4387 C2` | `G16X`; 6× `SN012776` + `CS42L84` (`i2c2`); `BCM4387/4388 C2` (`hostomel.trx`) |

---

## 4. ARM64 Kernel Driver Stack and User-Mode Vulkan ICD

All **7 kernel drivers** are split into two layers: a portable freestanding C11 protocol core (`core/`, built on macOS with ASan/UBSan and cross-compiled to `0xAA64` PE32+ for verification) and a thin WDK wrapper (`win/`), built with native **MSVC `14.44` ARM64 + WDK `10.0.28000.1`** under `/W4 /WX`, `PnpLockdown = 1`, `DIRID 13`, `NTarm64.10.0...22000` decoration, and SHA-256 test signing (`CN=AsiWin Test Signing CA`). All 7 packages pass `prepare_whql_submission.py --audit --require-all` (`7/7 PASS, 0 errors, 0 advisories`), though they remain test-signed (`testsigning = on`) at this stage.

```mermaid
flowchart LR
    subgraph USER["User Mode (EL0)"]
        APPS["ARM64 & Prism x64 Apps (DXVK / vkd3d-proton)"]
        VKICD["AppleAgxVkIcd.dll (Vulkan 1.3.295 ICD + winsys bridge)"]
        HIDUSR["Windows Input / Audio WASAPI / Camera Media Foundation"]
    end

    subgraph KERNEL["Windows 11 ARM64 Kernel Mode (EL1)"]
        ANS["AppleAns.sys 1.0.0.5 (StorPort, StartType=0)"]
        INP["AppleInput.sys 1.0.0.5 (KMDF 1.33 + VHF)"]
        AGX["AppleAgx.sys 1.0.0.3 (WDDM KMDOD + Ext Target #1 + DxgkDdiEscape)"]
        AUD["AppleAudio.sys 1.0.0.1 (ACX + Q31 Speaker Protection DSP)"]
        PWR["ApplePower.sys 1.0.0.3 (PEP0 DVFS + SMC0 + UCM0 + ATC-PHY)"]
        WBT["AppleWlanBt.sys 1.0.0.1 (WiFiCx + PCIe BT HCI)"]
        CAM["AppleCamera.sys 1.0.0.1 (KMDF ISP + 4-slot queue)"]
        INBOX["Windows Inbox: USBXHCI.SYS, pci.sys, tpm.sys"]
    end

    subgraph SILICON["Apple Silicon Hardware Blocks (via EL2 Stage-2)"]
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

### Candid Subsystem Status Matrix

A core engineering discipline of the project is **strict separation of readiness tiers**: passing unit tests, WDK builds, and QEMU runs is never equated with live verification on physical silicon.

| Subsystem / Component | Version / Interface | M2 Air (`Mac14,2` / `T8112`) | M4 Max (`Mac16,5` / `T6041`) | Technical Details & Remaining Work |
| :--- | :--- | :--- | :--- | :--- |
| **EL2 Hypervisor + `vGICv3` + `PSCI`** | `unified-m1n1-win` (`20/20` host suites, `16,714` assertions) | **Live M2 PASS** (base `53/53`, 8 cores, `32.7 min` soak) / **Host-tested** (S0ix PSCI) | **Built / QEMU PASS** (`16` cores, 42-bit PA, `ASIBOOT0` `5.83 MiB`) | Live L1–L2 bring-up on M4 Max and live S0ix sleep/wake on M2 remain ahead. |
| **EDK2 `AsiWinPkg` + `asi-acpigen`** | `3.00 MiB` `.fd`, 7 SoC profiles, `AsiWinSmbiosDxe` UUIDv5 | **Live M2 PASS** (base) / **Built & Packed** (Wave 3 `TPM2`/`ATC0-1`/`_LPI`) | **Built & Packed** (`ASI_WIN_EFI-t6041-hvc.fd`, `tcg-el2` PASS) | Full ACPI ↔ INF ↔ EL2 alignment (`18/18` SSOT checks). |
| **Internal NVMe (`ANS0`)** | `AppleAns.sys 1.0.0.5` (StorPort, `StartType=0`, `11` suites / `23,713` assertions) | **Live M2 PASS** (SARTv3 + RTKit v12, 16 KiB PA-align, WinPE) | **WDK Signed** (4-range split-BAR + M4 IOQ workaround) | Permanent install to `WIN11` partition and `DiskSpd` benchmarks (`3.0–3.4 GB/s` target) pending. |
| **Keyboard & Trackpad (`AINP`)** | `AppleInput.sys 1.0.0.5` (KMDF + VHF, `18/18` host suites) | **Live M2 PASS** (`MTP_REPORT_ID=0x75`, scancodes to `kbdclass`, WinPE) | **WDK Signed** (`0x514B14000`, IRQ `776`) | Transition to 5-contact Windows Precision Touchpad (PTP) pending in installed OS. |
| **USB-C Port 1 (`XHC1`) & PCIe (`PCI0`)** | `hv_win_xhci.c` / `hv_win_pcie.c` + inbox `USBXHCI.SYS`, `pci.sys` | **Live M2 PASS** (`USBCMD=0x2005`, `MaxSlotsEn=127`, `00:00.0 106B:100C`) | **Built / Host-tested** (`ECAM 0x1CB0000000`, `usb-drd1 0x38A280000`) | Port 0 protected by `skip_mask` for tether; live MSI delivery to BCM4387 pending. |
| **2D Display (30-bit EL2 Blitter)** | `hv_win_fb_shadow` (`0xc15`, `BGRX8` → `x2r10g10b10`) | **Live M2 PASS** (base `hw30`) / **Built & Packed** (60 Hz full-frame) | **Built & Packed** (`3456x2234` XDR) | Active until `AGX0._STA = 0x0F` is enabled in the installed OS. |
| **GPU WDDM KMDOD + Vulkan ICD** | `AppleAgx.sys 1.0.0.3` + `AppleAgxVkIcd.dll` (Vulkan `1.3.295`, `17` + `10` host suites) | **WDK Signed & Host-tested** (baked into L4 images, awaiting live M2) | **WDK Signed & Host-tested** (`G16X`, 120 Hz, External Target #1) | Real 3D requires a full ARM64 Meson build of Mesa `vulkan_asahi.dll` (SPIR-V → NIR → AGX2) and live GPU ASC bring-up. |
| **Audio & Speaker Protection (`AUD0`)** | `AppleAudio.sys 1.0.0.1` (ACX + Q31 DSP, `12/12` host suites) | **WDK Signed & Host-tested** (4× `SN012776` + `CS42L84` `i2c3`) | **WDK Signed & Host-tested** (6× `SN012776` + `CS42L84` `i2c2`) | Mandatory live verification of the Q31 brickwall limiter and 120 Hz crossover before clearing speaker HW-mute. |
| **Power, DVFS, SMC, PD, DP Alt-Mode** | `ApplePower.sys 1.0.0.3` (`PEP0`/`SMC0`/`UCM0`/`ATC-PHY`, `10` host suites) | **WDK Signed & Host-tested** (incl. `LKSB`/ALS and `ATC1` DP 1.4) | **WDK Signed & Host-tested** (3 DVFS clusters + 2-fan PID) | Live M2 verification of DVFS, `BattC` battery, `LKSB`, and external DP 1.4 monitor ahead. |
| **Wi-Fi 6E & PCIe Bluetooth** | `AppleWlanBt.sys 1.0.0.1` (WiFiCx + BT HCI, `7/7` host suites) + `firmware-pack` | **WDK Signed & Host-tested** (`bcm4387-c2` extracted) | **WDK Signed & Host-tested** (`bcm4388c2-hostomel`, 113 files) | Needs live `.trx`/NVRAM/CLM firmware upload on M2 and a separate `Class=Bluetooth` INF for `5F69`/`5F71`/`5F72`. |
| **FaceTime HD Camera (`CAM0`)** | `AppleCamera.sys 1.0.0.1` (KMDF ISP + 4-slot queue, `9/9` host suites) | **WDK Signed & Host-tested** (baked into L4 images) | **WDK Signed & Host-tested** (`dart-isp0`, IRQ `646`) | Needs live RTKit/DART-ISP bring-up on M2, user-mode DMFT, and calibration setfile access (SIP/Preboot sealing). |
| **CRB fTPM 2.0 & `--tso`** | `hv_win_tpm.c` (`flags & 32`) + `TPM2`/`MSFT0101`; `flags & 64` TSO | **Built & Packed** (awaiting live `tpm.msc` / Hello PIN) | **Built & Packed** (fTPM); `--tso` **N/A** (locked by SPTM) | Software EL2 fTPM covers `tpm.msc`, BitLocker, and Windows Hello PIN, without an OEM EK CA. |
| **macOS Installer (SwiftUI)** | `AsiWin Installer (Dev)` (`.app` / `AsiWin-Installer-Dev-arm64.dmg`, `4.14 MB`, `9` Swift Testing tests) | **Built & Unit-tested** (macOS 14+ arm64, Dry-Run default, Dev Trace `Cmd+Opt+D`) | **Built & Unit-tested** (ad-hoc signed, not notarized) | Embeds read-only helper `m2_extract_and_stage.py`, enforces a `25 GiB` macOS reserve, and blocks injection/system paths. |
| **Touch ID / Secure Enclave (SEP)** | Proprietary Apple SEP | **Permanently unsupported** | **Permanently unsupported** | SEP is cryptographically bound to the iBoot/macOS chain; standard replacement is Windows Hello PIN via fTPM and USB FIDO2 keys. |

### Graphics Stack Design (Open Vulkan ICD Path vs. D3D12 UMD)

Rather than spending years writing a proprietary DXIL compiler from scratch, the Wave 3 architecture connects a user-mode **Vulkan 1.3.295 ICD (`AppleAgxVkIcd.dll`)** and a **Mesa Honeykrisp** winsys bridge (`drivers/apple-agx-vk/`) to the `AppleAgx.sys 1.0.0.3` kernel driver via `DxgkDdiEscape` (`ASI_AGX_OP_*` opcodes sharing `agx_drm_uapi.h` with zero raw user-mode `userptr` pointers). Standard **DXVK** (D3D9/10/11) and **vkd3d-proton** (D3D12) layers sit on top of the Vulkan ICD. The end-to-end `AppleAgxVkIcd` ↔ `agx_drm_bridge.c` path passes host tests (`10/10` suites, including a 160-submission multithreaded stress test and graceful degradation when `AGX0._STA = 0`), while the final Windows ARM64 Meson build of the full `vulkan_asahi.dll` shader compiler and live 3D bring-up on M2 hardware remain in progress.

---

## 5. Key Engineering Issues Resolved (M2 Air Post-Mortem)

Live bring-up on physical MacBook Air M2 (`Mac14,2`) surfaced and resolved several subtle bugs across the Apple Silicon / EL2 / Windows kernel boundary:

1. **Five sequential causes of `AppleAns` `Code 10 / 0xC00000C2` (`STATUS_ADAPTER_HARDWARE_ERROR`).**
   - *4 KiB VA vs. 16 KiB PA alignment (failing on 75% of boots):* ANS2 queues and NVMMU TCB tables require 16 KiB (14-bit) **physical** alignment, whereas Windows ARM64 allocates 4 KiB (12-bit) pages — aligning only the virtual address produced a valid PA just 25% of the time. Fixed by computing the offset explicitly from `StorPortGetPhysicalAddress()`.
   - *Sub-4 GiB limit in `StorPortGetUncachedExtension`:* On Apple Silicon, 100% of DRAM resides above `32 GiB` (`0x880000000+` on M2, `0x10000000000+` on M4 Max). Replaced with 64-bit `StorPortAllocateContiguousMemorySpecifyCacheNode(..., MmCached)`.
   - *`PNPBus (15)` requirement in `storport.sys`:* Disassembling `storport.sys` directly from M2 RAM revealed that `StorPortGetDeviceBase()` returns `NULL` for `InterfaceTypeUndefined`. Added `PnpInterface` (`0`, `5`, `15`, `17`) and `BusType = 0x11` in `AppleAns.inf`, and configured `PNPBus` with cascading fallback in code.
   - *Spurious M1 low-IPA alias:* Replaced with 1:1 identity DMA (`DmaIdentityOnly = 1`).
2. **30-bit DCP color inversion (`x2r10g10b10`).** Solved by allocating a 16 MiB `BGRX8` shadow framebuffer (`0xBD0000000`) and the EL2 blitter `P_HV_WIN_FB_SHADOW (0xc15)` with 64-bit row hashing.
3. **Built-in keyboard and trackpad (MTP + RTKit + VHF).**
   - `iovad_init()` alignment for `dart-mtp` must be a multiple of `SZ_32M` (`0x2000000ULL`), or initialization fails.
   - MTP RTKit firmware stalled waiting for `RTKIT_EP_OSLOG GetBuf` — fixed in `src/rtkit.c` by replying with a 16 KiB-aligned DVA buffer.
   - `AppleInput.sys` failed with `Code 31 / 0xC00000BB` due to KMDF disallowing a periodic timer combined with `WdfExecutionLevelPassive` — replaced with a self-rearming one-shot passive timer and a unified 3-TLC `VHFHANDLE`.
   - WinPE (`boot.wim`) lacked the `MsHidKmdf.inf` / `mshidkmdf.sys` binding for the child PDO `VHF\HID_DEVICE_SYSTEM_VHF` (`0xC0000494`), and after loading `tpmtfw-j413.bin` the trackpad switched from boot mouse (`0x02`) to native multitouch `MTP_REPORT_ID = 0x75` (38-byte header + 30-byte contact structs with an inverted Y axis).
4. **M2 fallback to macOS on `P_REBOOT` and warm-restart hangs.**
   - Unquiesced DMA/IOP controllers during reboot tripped the watchdog and forced iBoot back into macOS. `case P_REBOOT` now executes a strict shutdown order: `hv_win_xhci_quiesce()` → `hv_win_mtp_shutdown()` → `hv_win_ans_quiesce()` (including `NVME_CC_SHN_NORMAL` and `rtkit_sleep`).
   - For fast `exit-guest` → `boot-uefi` iteration, a lighter `hv_win_mtp_quiesce()` keeps SMC+MTP RTKit live (`g_mtp.booted = true`) for instant warm re-attach.
5. **SMP and EL2 stability (`BugCheck 0xA` and `0x101`).** Fixed `x0..x18` zeroing on deep `WFI` (`CYC_OVRD_WFI_MODE(2)` / `TWI` → `WFE`), Apple PMU traps (`PMUVer = 0`), lost SGIs (clearing `IPI_SR_PENDING` before reading queues), and secondary-core stack corruption on warm reboot (`if (read_sctlr() & SCTLR_M) return;`).

---

## 6. Verification, HASE + SDD Methodology, and Live Diagnostics

Because macOS user-space host tests cannot observe IRQL levels, 4 KiB VA vs. 16 KiB PA mismatches, hardware `SError`s, or physical speaker-coil overheating, the project enforces a five-tier verification pyramid (**Tier 0 – Tier 4**) backed by a machine-checked SSOT contract (`specs/hardware_contracts.json` + `tools/verify_specs.py`):

- **Tier 0 (`tools/verify_specs.py` — `18/18 PASS` in `~77 ms`):** Automated SSOT verification covering DCH INF policy (`PnpLockdown=1`, 54 HW IDs), zero ABI drift in `agx_drm_uapi.h` (`0` raw pointers, 15 `_Static_assert`s), static prohibition of `float`/`double` across all `41` kernel `.c` files (`0` FPU tokens), PA-alignment enforcement in `AppleAns`, Q31 DSP protection in `AppleAudio`, the `0x440F8` T604x workaround in `ApplePower`, USB-C Port 0 protection (`skip_mask = 1u`), AST checks across 5 live `bringup/` scripts prohibiting `m1n1.setup` / `m1n1.hw.pmu` imports (which write the PMU over SPMI), zero MMIO/IRQ collisions across 7 SoC profiles, and SHA-256 sync with `wdk_build_manifest.json`.
- **Tier 1 & Tier 2 (`tools/check_stack.py` — `31/31 PASS` in run `stack-check-20261203-161109`):**
  - Host test suites: EL2 (`20/20` suites, `16,714` assertions), kernel/user drivers (`AppleAns` `23,713` assertions, `AppleInput` `18/18`, `AppleAgx` `7+10`, `AppleAgxVkIcd` `10/10`, `AppleAudio` `12/12`, `ApplePower` `10/10`, `AppleCamera` `9/9`, `AppleWlanBt` `7/7`), `asi-acpigen` (`7/7` SoCs), `asiwin_tether.py` (`22` pytest tests), `AsiWinInstallerCoreTests` (`9` Swift Testing tests).
  - Emulators: Stock QEMU `11.0.3` (GICv3 oracle `26/26`), `qemu-watari 11.1.2` (`AICv1/v2/v3` + `1 TB` RAM + `16/32` CPUs), `qemu-sptm` (`15/15` qtest for AICv1/v2), and a 16-core `tcg-el2` boot from `AsiWinPkg` (`[VGIC-SELFTEST] PASS`) through `bootmgfw.efi`.
- **Tier 3–4 (Live M2 Air and non-destructive diagnostics):**
  - `32.7`-minute soak test (`1,960.65 s`, `125,481` ticks at `64.0 Hz`) with zero BugChecks.
  - A **12-instruction ARM64 read-only RAM scanner** in EL2 sweeps `4 GiB` of guest memory in `~0.05 s` (`~80 GB/s`), extracting `g_ans_diag[16]` (`"ANSD"`), `ASI_DEVICE_CONTEXT` (`'pIsA'`), PnP `_DEVICE_NODE` structures (`'Dnod'`), and the `kbdclass` ring buffer (`KEYBOARD_INPUT_DATA`) without WinDbg.
  - `bringup/m2_win_inspect.py --hw30` dumps EL2/EL1 registers, scans the stack for 19 BugCheck codes, and decodes the live 30-bit hardware DCP framebuffer at `0xBE18B0000` into a PNG.

---

## 7. Software Compatibility, Update Safety, and Open Limitations

### Application Compatibility and Prism x64

Native ARM64 software runs at 95–100% of Apple Silicon IPC. User-mode x86/x64 apps run through the **Windows 11 24H2/25H2 Prism** translator using the 1:1 exposed hardware extensions `FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2`, and `FEAT_LSE` (AVX/AVX2/FMA are supported over 128-bit NEON with ~15–35% overhead; AVX-512 is not supported). The optional EL2 `--tso` flag (`flags & 64`) enables global `ACTLR_EL1.TSO_EN` on M1–M3, but defaults to off because it reduces native ARM64 IPC by 5–10%, and is unavailable in hardware on M4.

### Windows Update Hardening and macOS Isolation

An unmodified Windows kernel updates normally, but carries three platform risks: automatic enablement of **VBS/HVCI** (incompatible with a thin EL2 hypervisor without nested virtualization, and blocks test-signed `AppleAns.sys` with `BSOD 0x7B`), `BCD` flag resets during Servicing Stack Updates, and TPM/CPU checks on major Feature Updates. To mitigate these, `harden_windows_update.ps1` sets `VBS = 0`, `HVCI = 0`, `AllowUpgradesWithUnsupportedTPMOrCPU = 1`, and `hypervisorlaunchtype = off`, while the **`AsiWinBootGuard`** scheduled task verifies and restores `BCD` at startup, shutdown, and on `WindowsUpdateClient` events (`Event ID 19/20`). The macOS APFS container, NVRAM, and iBoot remain completely isolated from Windows; in a worst-case stub failure, DFU **Revive** restores the boot chain without data loss.

### Open Architectural and Hardware Limitations

:::warning Candid List of Open Limitations
1. **No nested virtualization (Nested EL2):** **WSL2**, **Docker Desktop (Hyper-V)**, **VBS / HVCI**, and **Android Emulator (WHPX)** are unsupported (WSL1 and remote Docker hosts work).
2. **Incompatibility with x86/x64 kernel drivers (`.sys`):** A fundamental Windows on ARM constraint — Prism translates user mode (EL0) only.
3. **Games with kernel-level anti-cheat:** With `testsigning = on` and without WHQL/Secure Boot, kernel-mode anti-cheat (**Easy Anti-Cheat**, **BattlEye**, **Ricochet**, **Vanguard**) blocks launch by design. The project strictly does not implement DSE or anti-cheat bypasses: the legitimate path for **Epic EOS ARM64 (Fortnite)** and compatible BattlEye titles requires an **EV certificate**, **Microsoft Partner Center Attestation/WHQL** signing (`testsigning = off`), enabling **`SecureBootDxe`** in EDK2, completing the 3D GPU driver, and publisher-supplied ARM64 anti-cheat builds. **Ricochet** and **Vanguard** are not feasible at this stage (x64-only `.sys` drivers plus HVCI requirements). For single-player titles and user-mode anti-cheat (e.g., **VAC / CS2**), the open path runs via `AppleAgxVkIcd` + Mesa Honeykrisp + DXVK/vkd3d-proton.
4. **Incomplete bare-metal milestones:** Permanent installation and standalone `ASIBOOT0` dual-boot on M2 Air, live L1–L5 bring-up on M4 Max (`T6041`), live 3D GPU rendering (`vulkan_asahi.dll`), and live validation of Wi-Fi/BT, Q31 audio, external DP 1.4, ISP camera (`DMFT`), and overnight S0ix sleep.
5. **Permanent hardware limitation — Touch ID / SEP:** Will not work under Windows; standard replacements are Windows Hello PIN over CRB fTPM 2.0 and external USB FIDO2 security keys.
:::
