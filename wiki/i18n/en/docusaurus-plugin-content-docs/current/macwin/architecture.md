---
id: architecture
title: "AsiWin (MacWin): Native Windows 11 ARM64 on Apple Silicon"
sidebar_label: "AsiWin (Apple Silicon)"
sidebar_position: 1
description: "Technical architecture of AsiWin for native bare-metal boot and dual-boot of unmodified Windows 11 ARM64 on Apple Silicon (M4 T8132 primary, M2 T8112): thin EL2 hypervisor, Quiet RELEASE EDK2 UEFI, Waves 11–13 (AGX3 3D, DirectScanout MPO3, Thin-EL2 Security, FEAT_NV2), and full driver inventory."
---

# AsiWin (MacWin): Native Windows 11 ARM64 on Apple Silicon

**AsiWin** (tracked in the Parhelio knowledge base as **AsiWin / MacWin**) is an open-source bare-metal systems project enabling native boot and dual-boot of **unmodified Windows 11 ARM64** alongside macOS on Apple Silicon Macs without CPU, GPU, NVMe, or USB emulation and without patching Windows kernel binaries (`ntoskrnl.exe` / `hal.dll`).

- **Source repository:** [github.com/Nikita56792/asiwin](https://github.com/Nikita56792/asiwin) (baseline documented here: `HEAD f107c09`, December 16, 2026)
- **Distribution status:** **Source-only repository — no prebuilt installer is published yet.** Building kernel drivers requires an ARM64 WDK environment, a licensed Microsoft Windows 11 ARM64 image supplied by the user, and read-only local extraction of vendor peripheral firmware from the user's own macOS installation (`tools/wdk_build/extract_macos_firmware.py`).
- **Clean-room licensing:** Original AsiWin source code is licensed under **MIT**; EDK2-facing firmware and select utility modules (`firmware/AsiWinPkg/`, `AsiWinAgent`, `AsiKbdBacklight`) are licensed under **`BSD-2-Clause-Patent`**; Wave 12–13 EL2 security and nested-virtualization modules (`hypervisor/el2_security/`) are dual-licensed under **`GPL-2.0-or-later OR MIT`**. The repository contains **zero Apple firmware blobs and zero Microsoft Windows binaries**.

:::info Trademark Notice and Live Verification Status (`HEAD f107c09`)
References to **Windows 11 ARM64** are strictly descriptive technical usage (nominative fair use). **Windows** is a registered trademark of Microsoft Corporation; **Apple Silicon** and **macOS** are trademarks of Apple Inc. AsiWin is an independent open-source project unaffiliated with Apple Inc. or Microsoft Corporation.

- **Primary live-verified target:** **MacBook Air 15" M4 (`Mac16,13` / `T8132` / `J715`, 10 cores `6E+4P`, 10-core `G16G` GPU, 16 GiB RAM)** — standalone bare-metal boot of Windows 11 Pro ARM64 (`26300`) in **`14.5 s`** cold boot (Quiet `RELEASE` UEFI) with **`0` PnP errors**, 42-bit AGX3 3D acceleration (`AppleAgxWddm` + 8 Mesa UMDs), MCDM NPU 0 (`AppleAne 2.0.7.2`), AVStream ISP camera (`AppleIsp 1.0.0.22`), Wi-Fi 6E / BT 5.3, 6-speaker Q31 audio, keyboard/trackpad/backlight, and power/thermal management.
- **Secondary live-verified target:** **MacBook Air 13" M2 (`Mac14,2` / `T8112` / `J413`, 8 cores `4E+4P`, `G14G` GPU)** — live-verified on physical silicon through **Wave 32** (booting installed Windows 11 from internal 4Kn ANS2 NVMe, SMP, Wi-Fi 6 / BT 5.3, 4-speaker Q31 audio, input, power/CPPC/S0ix, media/ANE).
:::

---

## 1. Architectural Motivation: Why a Thin EL2 Hypervisor Is Required

Apple Silicon CPU cores natively support **4 KiB** translation granules at `EL1`/`EL0` (`ID_AA64MMFR0_EL1.TGran4`), allowing an unmodified Windows 11 ARM64 kernel to execute natively. Four hardware/contract mismatches sit between Apple Silicon and `ntoskrnl.exe` + `hal.dll`:

1. **ARM GICv3 vs. Apple AIC.** `hal.dll` requires a GICv3 interrupt controller (`GICD`/`GICR` in `MADT`) with priority masking (`ICC_PMR_EL1`) and `lazy-IRQL`. Apple **AICv1 / AICv2 / AICv3** controllers lack priority masking, and Microsoft's HAL extension (`halext`) interface is NDA-restricted.
2. **EL2 FIQ timer delivery.** On Apple Silicon, ARM Generic Timer interrupts arrive as `EL2 FIQ` (`VM_TMR_FIQ_ENA_EL2`) instead of standard GIC PPIs `27` and `30`.
3. **4 KiB (CPU) vs. 16 KiB (GPU UAT / DART / Stage-2) page granularity.** Apple AGX's **UAT** translator, **DART** IOMMUs, and M4 hardware Stage-2 tables use 16 KiB pages. Sharing `VMID = 0` between Windows CPU TLB invalidations and GPU UAT flushes GPU mappings continuously, causing severe 3D stalls (~`9×` degradation).
4. **Platform WFI, PMU, and 30-bit DCP scanout.** Deep `WFI` without `CYC_OVRD_WFI_MODE` or `HCR_EL2.TWI` handling loses register state; Apple's non-standard PMU traps on `EC = 0x3F`; and early UEFI/GOP output renders 8-bit `BGRX8` while the built-in DCP hardware scans out 30-bit `x2r10g10b10` until the display driver takes over.

AsiWin resolves these gaps with a **thin EL2 hypervisor** built on `AsahiLinux/m1n1` (`patches/m1n1/asiwin-el2-hypervisor.patch` + `hypervisor/el2_security/`): CPU instructions and high-throughput device data paths run natively while EL2 mediates interrupt virtualization, `PSCI`, `VMID = 0` GPU UAT TLBI isolation, Stage-2 security enforcement, and vendor SMCCC64 hypercalls (`0xC6000000..0xC6000043`).

---

## 2. Boot Chain, Quiet RELEASE UEFI, and EL2 Architecture

AsiWin supports both **USB-C Port 0 debug tether** (`m1n1.macho` chainload without touching the internal SSD, hard-protected by `skip_mask`) and **standalone cable-free `ASIBOOT0` boot** (`hypervisor/pack_boot_bin.py`), packing `m1n1.bin`, a 160-byte `CRC-32`/`SHA-256` manifest, optional `MTPFW000`/`BGRTBMP0` extensions, Wave 12 `ASISIG00` Ed25519 + A/B slot metadata, and a 16 KiB-aligned XZ-compressed EDK2 `.fd` payload into a dedicated APFS stub volume alongside macOS.

```mermaid
flowchart TB
    subgraph BOOT["1. Apple Silicon Startup & ASIBOOT0"]
        IBOOT["Apple iBoot / Startup Options (macOS untouched, Full Security)"]
        LOADER["Standalone ASIBOOT0 (+ ASISIG00 Ed25519 A/B) OR USB-C Port 0 tether"]
    end

    subgraph EL2["2. Thin EL2 Hypervisor (m1n1 Windows Mode + hypervisor/el2_security)"]
        VGIC["vGICv3 & MSI: Direct ICC ICH_LR0..7_EL2 (Wave 11) + lock-free FIQ"]
        PSCI["PSCI SMP (8/10/16 cores), CPPC v3 (0xF4009000), SENR (0xF4008000), S0ix"]
        VMID["VMID Isolation: VMID=0 reserved for AGX UAT | VMID=1 L1 | VMID=2..63 L2 (Wave 13)"]
        SEC["Wave 12 Security: ANS2 LBA-Firewall + Virtual GPT, 64 MiB AEAD Vault, DART Lockdown, 16 KiB W^X"]
        CRYPTO["fTPM 2.0 CRB (0x0F4000000), Auth NVRAM (0xC6000040), 4 MiB RAMOOPS (0xC6000041), A/B Health (0xC6000042)"]
        NV2["Wave 13 FEAT_NV2 (0xC6000043): 4K->16K Shadow S2 + ICH_LR0..7_EL2 Mux"]
    end

    subgraph UEFI["3. Quiet RELEASE EDK2 UEFI (AsiWinPkg) & Dynamic ACPI"]
        ACPI["AsiWinAcpiDxe + asi-acpigen (7 SoC profiles): MADT, PPTT, GTDT, FADT, TPM2, MCFG, BGRT, DSDT"]
        DXE["PcdAsiWinQuietBoot | Stateless AsiWinHvcSerialPortLib | AppleVgicSelfTestDxe (53/53) | AsiWinTpm2ConfigDxe | AsiWinBlackboxDxe | AsiWinSmbiosDxe (UUIDv5)"]
    end

    subgraph OS["4. Unmodified Windows 11 Pro ARM64 (14.5 s cold boot, 0 PnP errors on M4)"]
        WINBOOT["bootmgfw.efi -> winload.efi -> ntoskrnl.exe & hal.dll (4 KiB native EL1/EL0)"]
        DRVS["10 In-Repo WDK Drivers + 3 Borealis/Glass Drivers + 8 Mesa UMDs + AsiWinAgent / AsiKbdBacklight / AsiWinHealthSvc"]
    end

    IBOOT --> LOADER
    LOADER --> VGIC
    LOADER --> PSCI
    LOADER --> VMID
    LOADER --> SEC
    LOADER --> CRYPTO
    LOADER --> NV2
    EL2 --> ACPI
    EL2 --> DXE
    ACPI --> WINBOOT
    DXE --> WINBOOT
    WINBOOT --> DRVS
```

### 2.1 Quiet `RELEASE` UEFI Boot (`14.5 s` Cold Boot on M4)

EDK2 `firmware/AsiWinPkg/` builds natively on macOS with `CLANGDWARF` (Homebrew LLVM) into a `3.00 MiB` ARM64 Image-compatible `.fd` and supports **Quiet `RELEASE` boot** for standalone M4 bring-up:

- **`PcdAsiWinQuietBoot`:** Enabled automatically (`TRUE`) when `TARGET == RELEASE` in `AsiWinPkg.dsc` (and `FALSE` in `DEBUG` builds), suppressing verbose console/SMBIOS/ACPI/BootManager diagnostic banners during normal boot while keeping full verbose logs in tethered debug runs.
- **Stateless `AsiWinHvcSerialPortLib`:** `ArmVirtPrePiUniCoreRelocatable` executes XIP from the read-only firmware volume once `ArmConfigureMmu()` enables the EL1 MMU (`AP[2] = 1`). In `RELEASE` builds (where `DebugLib` maps to `BaseDebugLibNull` and `SerialPortWrite()` is first invoked post-MMU), writing a cached global probe flag triggered a fatal Data Abort with `VBAR_EL1 == 0`. Refactoring `AsiWinHvcSerialPortLib` to remain **strictly stateless** (zero writes to `.data`/`.bss`, probing `CurrentEL`, `ID_AA64PFR0_EL1`, `PSCI_VERSION`, and `WEL2_VERSION` cleanly in registers) fixed `RELEASE` boot cleanly.
- Combined with `ASIBOOT0` XZ-compressed firmware handoff and the live M4 driver stack, cold boot from Apple Startup Options to the Windows 11 desktop measures **`14.5 s`** with **`0` PnP errors**.

### 2.2 Fixed EL2 MMIO & Deterministic SPI Allocations (`specs/platform_abi.json`)

Cross-layer MMIO and interrupt allocations are generated from a single source of truth (`specs/platform_abi.json` via `tools/gen_platform_abi.py --check`):

| Resource | Address / GSIV | Role |
| :--- | :--- | :--- |
| **`TPM0` (CRB fTPM 2.0)** | `0x0F4000000` (`0x5000`, 5 localities) | Canonical CRB interface (`Control Area` `+0x40`, `Data Buffer` `+0x80` size `0xF80`) |
| **`SENR` (Unified Sensor/Control)** | `0x0F4008000` (`0x1000`, shares 16 KiB S2 page with `CPPC`) | Brightness/backlight, thermal cap (`+0x68`), standby floor (`+0x6C`), `SENR_CAPS` (`+0x70`) |
| **`CPPC` (ACPI 6.5 CPPC v3)** | `0x0F4009000` (`0x1000`, stride `0x40`/CPU) | Per-CPU hardware frequency feedback for Windows PoFx / PEP |
| **`VUART0` (Virtual PL011)** | `0x0F400C000` (`0x1000`) / SPI `717` | Virtual ARM PL011 console (`ARMH0011`) |
| **PCIe MSI Frame (`MADT`)** | SPI `512 .. 703` (`192` vectors) | GICv2m MSI vectors for `apcie` / Broadcom Wi-Fi & Bluetooth |
| **USB-C xHCI (`XHC1` / `XHC2`)** | SPI `704 .. 707` / `708 .. 711` | `usb-drd1` (Port 1) and `usb-drd2` (Port 2); Port 0 hard-protected in tether mode |
| **Platform Fixed SPIs** | `712` (`ANS0`), `713` (`COM0`), `714` (`AGX0`), `715` (`CAM0`), `716` (`GED0`), `719..721` (`MED0`), `722` (`ANE0`) | Collision-free remapping for AIC3 IRQs above `1019` with strict EL2 ↔ ACPI parity |

---

## 3. SoC Support Matrix & Hardware Differences

AsiWin separates **live bare-metal verification on physical Apple Silicon** from **staged ACPI/UEFI/QEMU profiles** and **unimplemented SoC families**:

| Apple Silicon SoC | Reference Hardware / Profile | CPU / GPU Topology | PA Width / DRAM Base / AIC | Status (`HEAD f107c09`) |
| :--- | :--- | :--- | :--- | :--- |
| **M4 (`T8132`)** | **MacBook Air 15" M4 (`Mac16,13` / `J715`)** (`t8132-10c`; board profiles also for `Mac16,1/2/3/10/12`) | `10` cores (`6E + 4P`), 10-core `G16G` AGX3 GPU, H16 16-core ANE, IMX958 ISP17 | 42-bit / `0x10000000000` / `AICv3` (`1 GHz` `CNTFRQ_EL0`) | **Live-verified primary** (`14.5 s` Quiet `RELEASE` cold boot, `0` PnP errors, 3D GPU + MCDM NPU + ISP Camera + Wi-Fi 6E/BT + Audio) |
| **M2 (`T8112`)** | **MacBook Air 13" M2 (`Mac14,2` / `J413`)** (`t8112-8c`; board profile also for `Mac14,15`) | `8` cores (`4E + 4P`), `G14G` GPU, H14 16-core ANE | 36-bit / `0x800000000` / `AICv2` (`24 MHz` `CNTFRQ_EL0`) | **Live-verified (Wave 32)** (internal 4Kn NVMe dual-boot, 8-core SMP, Wi-Fi 6 / BT 5.3, Q31 audio, input, power/CPPC/S0ix, media/ANE) |
| **M4 Max (`T6041`)** | **MacBook Pro 16" M4 Max (`Mac16,5` / `J616`)** (`t6041-16c`, `t6041-14c`; also `Mac16,6`, `Mac16,9`) | `16` (`4E + 6P + 6P`) or `14` (`4E + 5P + 5P`), `G16X` GPU | 42-bit / `0x10000000000` / `AICv3` (`1 GHz`) | **Staged, unbooted** (`Mac16,5` IODT `830/830` parsed, DSDT/ACPI `iasl -d` + UEFI `.fd` + `qemu-watari`/`tcg-el2` verified; awaiting physical boot) |
| **M4 Pro (`T6040`)** | MacBook Pro 14"/16" & Mac mini (`Mac16,7/8/11`) | `12`/`14` cores, `G16S` | 42-bit / `0x10000000000` / `AICv3` | **Staged / experimental** (board profiles, INF HW IDs, `AppleAgxWddm` `APG26040` staged; unbooted) |
| **M1 (`T8103`)** | MacBook Air M1 (`J313`, `t8103-8c`) | `8` cores (`4E + 4P`), `G13G` | 36-bit / `0x800000000` / `AICv1` (`24 MHz`) | **Staged / experimental** (ACPI profile + INF HW IDs + `qemu-watari` PASS; unbooted) |
| **M2 Pro / M2 Max (`T6020` / `T6021`)** | MacBook Pro M2 Pro/Max (`t6021-12c`) | `10`–`12` cores (`4E + 4P + 4P`), `G14S`/`G14C` | 42-bit / `0x10000000000` / `AICv2` (`24 MHz`) | **Staged / experimental** (ACPI profile + INF HW IDs verified with `iasl -d`; unbooted) |
| **M1 Pro / Max / Ultra & M3 Family** | `T6000`/`T6001`/`T6002`, `T8122`/`T6030`/`T6031`/`T6034` | — | — | **Not yet implemented** |

Key architectural deltas between **M2 (`T8112`)** and **M4 (`T8132` / `T6041`)**:
- **Physical addressing:** 36-bit (`0x800000000` DRAM base) on M2 vs. **42-bit** (`PARange = 3`, `0x10000000000` 1 TB DRAM base) on M4.
- **Timer & interrupt controller:** `AICv2` + `24 MHz` `CNTFRQ_EL0` on M2 vs. `AICv3` (`max_irq = 4096`) + `1 GHz` `CNTFRQ_EL0` + CPU-side `ICH_LR0..7_EL2` hardware list registers (used by Wave 11 Direct ICC and Wave 13 `FEAT_NV2`) on M4.
- **SPTM / `IMP_DEF` sysregs:** M2 exposes unlocked `CYC_OVRD_WFI_MODE(2)` and optional hardware TSO (`ACTLR_EL1.TSO_EN`); on M4, SPTM locks Apple `IMP_DEF` registers (`exc_guard` falls back to `HCR_EL2.TWI` → `WFE` and hardware `--tso` is permanently unavailable).

---

## 4. Wave 11–13 Architectural Milestones

### 4.1 Wave 11 — M4 42-bit AGX3 (`G16G`) 3D, DirectScanout/MPO3, 66× Submit, Pure-UMA & Direct ICC vGIC

Wave 11 froze the core M4 production runtime (`HV_WIN_BOOT_PROFILE_WAVE11 = 0x01cf13bf`, bits `0..27`) and added opt-in hardware vGIC acceleration (`HV_WIN_BOOT_PROFILE_WAVE11_DIRECT_ICC = 0x03cf13bf`):

- **42-bit AGX3 (`G16G`) 3D graphics:** Full M4 10-core `G16G` firmware (`25G83`) bring-up in `AppleAgxWddm` (`0.1.895.14` live / `0.1.895.13` in-repo patch) paired with 8 Mesa UMDs (`vulkan_asahi`, `AuroraD3D11`, `AuroraD3D12` ARM64X). Cross-process GPU UAT invalidations route through the lock-free EL2 `VMID = 1 → VMID = 0` TLBI broker (`HVC 0xC6000010..0xC6000013`), cross-VM passes enforce `BarrierType::Hold` on `user_stamp`, and VM-affinity render-unit reservation keeps 2 warm HW render units for `dwm.exe` / `explorer.exe` to eliminate Game ↔ DWM 24–28 MiB render-pass scrub storms.
- **DirectScanout / MPO3 display pipeline:** Enforces upfront MPO3 format/stride/DirectScanout parity, gates MPO3 `PresentId` retirement on `DisplayVsyncEnabled` (eliminating `DXGK_TDR_TYPE_VSYNC_TIMEOUT 0x116`), implements phase-locked `AgxwGetScanLine`, and narrows Check 3B flip-off detection strictly to same-swapchain siblings with active `PrimaryWriteReferenceCount > 0` — eliminating `215/215` (100%) 40 ms `B0 → B0` scanout stalls on `2880×1864` workloads.
- **66× GPU submit optimization:** Eliminating `DeviceLock` spin in `DrawSettle`, introducing a chunked 1 MiB contiguous UMA slab pool allocated/freed strictly outside `DeviceLock`, batching leaf-transaction gathers, and porting same-VM `scrub_clean()` render-unit reuse cut GPU submission overhead by **~66×**.
- **Pure-UMA VRAM budget hygiene (`0.1.895.13+`):** Trims `G17PrimaryPool` on `G16G` from 384 MiB to 128 MiB (+256 MiB contiguous NonPaged RAM reclaimed at boot), scales `ApertureSegmentSize` to `clamp((3/8)*RAM, 2 GiB, 16 GiB)` (~6 GiB on 16 GiB M4), caps reporting-only `UmaDedicatedVramSize` to `clamp(RAM/4, 1 GiB, 4 GiB)` (~4 GiB), and moves Segment 1 to `NonLocalBudgetGroup = 1` when Segment 2 is published so `dxgmms2` never double-counts Local VRAM budget.
- **Direct ICC vGIC (`HV_WIN_FLAG_VGIC_DIRECT_ICC`, bit 25):** Replaces trapped software `ICC_*_EL1` emulation with zero-trap hardware **`ICH_LR0..7_EL2`** interrupt delivery on Apple M4.

### 4.2 Wave 12 — Thin-EL2 Security, DMA/ANS2 Isolation, Vault, BitLocker/Secure Boot, Blackbox & A/B Rollback

Wave 12 introduces a freestanding C11 security layer (`hypervisor/el2_security/`, zero heap/FPU/libc) governed by `specs/platform_abi.json` and `23` automated checks in `tools/verify_specs.py`:

- **ANS2 LBA-firewall + compacted virtual GPT (`HV_WIN_FLAG_ANS_LBA_FIREWALL`, bit 32):** TOCTOU-safe EL2 shadow SQ / shadow DSM engine + 3-page 16 KiB MMIO trap (`CTRL 0x00000`, `DOORBELL 0x24000`, `NVMMU 0x28000`) + SART guest-RAM clamp. Blocks guest access to macOS APFS (`Macintosh HD`, Preboot, ISC, Recovery), `ASIWIN_EL2_VAULT`, raw GPT headers, and destructive/vendor NVMe Admin opcodes (`Format`, `Sanitize`, `FW Download/Commit`, `Security Send/Recv`, `>= 0xC0`). Presents a **compacted virtual GPT** placing only allowed Windows partitions contiguously in slots `0..N-1` (zero interior gaps) so EDK2 `PartitionDxe` and Windows `partmgr.sys` compute identical partition numbers.
- **64 MiB ChaCha20-Poly1305 AEAD Vault (`ASIWIN_EL2_VAULT`):** EL2-private raw partition (`GPT Type GUID A51E1200-BA07-4F7D-8C2A-E127A0170001`, magic `"ASIVAULT"`) hidden from Windows by the ANS2 firewall. Uses self-contained `HKDF-SHA256` (machine-bound via `ECID` + `die-id` + `board-id` + `/serial-number`) + `RFC 8439 ChaCha20-Poly1305` AEAD with double-buffered A/B ping-pong monotonic epochs and power-cut recovery across 3 isolated domains (`FTPM_NV`, `UEFI_NVRAM`, `AB_BOOT_META`).
- **DART DMA lockdown (`HV_WIN_FLAG_DMA_DART_LOCKDOWN`, bit 33):** Replaces `BYPASS_DART` on USB and PCIe DARTs (`DART-T8020` / `DART-T8110`) with strict 16 KiB guest-RAM-only translation tables, unmapping DART MMIO from guest Stage-2 and blocking DMA into EL2 RAM, MMIO, or Vault memory.
- **16 KiB Stage-2 `W^X` (`HV_WIN_FLAG_THIN_EL2_WX`, bit 28):** Enforces Write-XOR-Execute on guest kernel code at the Apple Silicon 16 KiB Stage-2 granule, paired with `SENR` (`0xF4008000`) sanitization.
- **fTPM 2.0 CRB + Secure Boot + Authenticated NVRAM (`HVC 0xC6000040`, bit 31):** Persistent Vault-sealed CRB fTPM 2.0 at `0x0F4000000` (NIST SP 800-90A `HMAC-SHA256-DRBG` seeded from ARMv8.5 `RNDR`/`RNDRRS` + `CNTPCT_EL0`/PMU jitter + machine seed, TCG2 PCR `0/2/4/7` Measured Boot for BitLocker), UEFI Secure Boot (`AsiWinTpm2ConfigDxe` + `SECURE_BOOT_ENABLE`), and EL2-private Authenticated UEFI NVRAM moved to **`HVC 0xC6000040`** (permanently eliminating the legacy `0xC6000039` collision with `HV_WIN_HVC_CAM_CTRL`, locked at `EndOfDxe`).
- **4 MiB RAMOOPS Crash-Only Blackbox (`HVC 0xC6000041`, bit 34):** Reserved 4 MiB DRAM flight recorder (`ASIBB01\0` + IEEE CRC-32, EL2 fault registers, per-CPU PCs, last 256 trace events, last 64 KiB secret-redacted log ring) surviving warm reboots; strictly **outbound-only** (`OP_QUERY`, `OP_READ_AND_WIPE`) with zero inbound control surface.
- **Ed25519 A/B Slot Rollback (`HVC 0xC6000042` + `ASISIG00`):** Self-contained RFC 8032 Ed25519 verifier and anti-rollback counter in the 160-byte `ASISIG00` manifest extension (`"ASIBOOT0-SIG-V1"`). A 3-strike / 120 s watchdog automatically rolls back a broken `Slot B` update to `Slot A` unless `AsiWinHealthSvc` confirms `BOOT_HEALTHY` via `HVC 0xC6000042`.

### 4.3 Wave 13 — Apple M4 `FEAT_NV2` Nested Virtualization (`HVC 0xC6000043`)

Wave 13 (`HV_WIN_FLAG_NV2_NESTED` bit 29, `HV_WIN_FLAG_NV2_VBS` bit 30, `HVC 0xC6000043`) brings native ARMv8.4 `FEAT_NV2` nested EL2 support for Apple M4 so Windows `hvax64.exe` (Hyper-V, VBS/HVCI, WSL2) can execute inside L1 without compromising GPU UAT or EL2 isolation:

- **4 KiB → 16 KiB Shadow Stage-2 MMU (`hv_win_nv2_s2`):** Composes L1 `hvax64.exe` 4 KiB Stage-2 tables (`L2-IPA → L1-IPA`) onto M4's hardware 16 KiB Stage-2 granule (`L1-IPA → Host-PA`) using per-4 KiB sub-page permission tracking and deterministic fault-and-flip demotion (`!(hw_W && hw_X)`), while enforcing L0 hard security exclusions (EL2 RAM, Vault, SART/ASC, PMGR, USB Port 0).
- **Strict VMID partitioning (`VMID 0` forever reserved for AGX UAT):** **`VMID 0`** is permanently reserved exclusively for Apple AGX GPU UAT TLBI (`HVC 0xC6000011..13` with exact L1/L2 `VTTBR_EL2` save/restore bracketing); **`VMID 1`** runs L1 vEL2 (`hvax64.exe`); **`VMID 2..63`** (62 LRU slots) host L2 shadow Stage-2 roots (`VTL0` / `VTL1` / WSL2).
- **`ICH_LR0..7_EL2` hardware multiplexer & nested timers (`hv_win_nv2_gic_timer`):** Traps L1 `ICH_*_EL2` accesses (up to 16 virtual List Registers) and multiplexes the highest-priority entries directly onto Apple M4's physical `ICH_LR0..7_EL2`, raising virtual Maintenance IRQ (PPI 25) on L2 exit, while virtualizing `CNTHP_EL2` (PPI 26) / `CNTHV_EL2` (PPI 28) and composing `hw_CNTVOFF_EL2 = l0_cntvoff + l1_vcntvoff` with zero QPC drift.
- **Two selectable boot profiles (`specs/platform_abi.json`):**
  - **Profile A — Gaming / Performance (`gaming_wx`, `0x0000000793cf13bf`):** Wave 11 Direct ICC + Wave 12 (`W^X`, Auth NVRAM, ANS2 LBA-firewall, DART lockdown, RAMOOPS) with `hypervisorlaunchtype off` for 100% native gaming FPS.
  - **Profile B — Security + Dev (`security_nv2`, `0x00000007f3cf13bf`):** Profile A + `FEAT_NV2` nested Hyper-V / VBS / WSL2 (`HVC 0xC6000043`) plus an automatic `{asiwin-thin-el2}` rescue BCD entry.

---

## 5. Complete Driver & User-Mode Inventory (`HEAD f107c09`)

All **10 in-repo ARM64 WDK kernel drivers** split a freestanding C11 protocol core (`core/`, host-tested under ASan/UBSan and cross-checked with `--target=aarch64-pc-windows-msvc -ffreestanding -mgeneral-regs-only`, zero FPU tokens) from a thin WDK wrapper (`win/`), built under MSVC ARM64 + WDK `10.0.28000+` (`/W4 /WX`, `PnpLockdown = 1`, `DIRID 13`, `NTarm64.10.0...22000`). On live M4 (`Mac16,13`), these run alongside **3 Borealis / Glass patched kernel drivers**, **8 Mesa user-mode drivers (UMDs)**, and **3 AsiWin user-mode services/utilities**.

```mermaid
flowchart LR
    subgraph USER["User Mode (EL0)"]
        APPS["Native ARM64 & Prism x64 Apps / Games"]
        UMDS["8 Mesa UMDs: vulkan_asahi (+_ec), AuroraD3D11 (ARM64X + _arm64/_ec), AuroraD3D12 (ARM64X + _arm64/_ec)"]
        SVCS["AsiWinAgent 1.1.1 | AsiKbdBacklight | AsiWinHealthSvc"]
        MFT["AppleMediaMft.dll | AppleAgxVkIcd.dll"]
    end

    subgraph KERNEL["Windows 11 ARM64 Kernel Mode (EL1)"]
        REPO["10 In-Repo WDK Drivers: AppleAns 1.0.0.13, ApplePower 1.0.0.27, AppleWlanBt 1.0.0.36, AppleBt 1.0.0.25, AppleAudio 1.0.0.33, AppleInput 1.0.0.19, AppleAgx 1.0.0.14, AppleMedia 1.0.0.8, AppleCamera 1.0.0.18, AppleAne 1.0.0.9"]
        GLASS["3 Live M4 Borealis/Glass Patched Drivers: AppleAgxWddm 0.1.895.14 (patch 0.1.895.13), AppleAne 2.0.7.2 (MCDM NPU 0), AppleIsp 1.0.0.22 (AVStream)"]
        INBOX["Windows Inbox: USBXHCI.SYS, pci.sys, tpm.sys"]
    end

    subgraph SILICON["Apple Silicon Hardware (via EL2 Stage-2 / DART / SART)"]
        HW1["ANS2 NVMe + NVMMU + SART | DockChannel MTP + SMC + FPWM1"]
        HW2["AGX3 G16G / G14G (UAT VMID=0) + DCP | H16/H14 ANE | ISP17 Camera"]
        HW3["ADMAC + MCA + SN012776 + CS42L84 + AOP | Broadcom BCM4388/4387 | DWC3 xHCI + EL2 CRB fTPM"]
    end

    APPS --> UMDS
    UMDS --> GLASS
    SVCS --> REPO
    MFT --> REPO
    REPO --> HW1
    REPO --> HW3
    GLASS --> HW2
    INBOX --> HW3
```

### 5.1 Ten In-Repo ARM64 WDK Kernel Drivers (`drivers/`)

| Driver | Version (`HEAD f107c09`) | Framework / Class | Hardware & Key Capabilities |
| :--- | :--- | :--- | :--- |
| **`AppleAns.sys`** | **`1.0.0.13`** | StorPort (`SCSIAdapter`, `StartType = 0`) | Internal Apple ANS2 NVMe + NVMMU + SARTv3/v4 + RTKit v12; 16 KiB PA alignment, 64-bit identity DMA, `PNPBus`, EL2 `WEL2_ANS_RESET_ID` |
| **`ApplePower.sys`** | **`1.0.0.27`** | KMDF 1.33 / PEP (`System`) | `PEP0` DVFS clusters, `SMC0` battery/thermal/MagSafe LED (`ACLC`)/keyboard backlight (`\\.\ApplePowerSMC`), `UCM0` CD3217/ACE USB-C PD, `0x440F8` T604x guard, EL2 CPPC v3 coexistence |
| **`AppleWlanBt.sys`** | **`1.0.0.36`** | WiFiCx (`Net`, MSI) | Broadcom `BCM4387` / `BCM4388` PCIe MsgBuf Wi-Fi 6 / 6E (`PCI\VEN_14E4&DEV_4425/4433/4434`), in-TCM quirk patches & trap self-recovery |
| **`AppleBt.sys`** | **`1.0.0.25`** | Standalone BTHX (`Bluetooth`, MSI) | Broadcom `BCM4378`/`BCM4387`/`BCM4388` PCIe Bluetooth 5.3 (`5F69`/`5F71`/`5F72`), instant A2DP audio auto-reconnect |
| **`AppleAudio.sys`** | **`1.0.0.33`** | ACX + KMDF 1.33 (`MEDIA`) | 4/6-speaker `SN012776` array with integer Q31 DSP brickwall/excursion/thermal speaker protection, `CS42L84` 3.5 mm AUX, AOP DMIC |
| **`AppleInput.sys`** | **`1.0.0.19`** | KMDF 1.33 + VHF (`HIDClass`) | Built-in SPI keyboard + DockChannel MTP Force Touch Precision Touchpad, Fn mode toggle, Caps Lock LED, ALS/lid HID sensors |
| **`AppleAgx.sys`** | **`1.0.0.14`** | WDDM KMDOD (`Display`) | 2D GOP fallback (`ACPI\APG0*`) + `DxgkDdiEscape` (`ASI_AGX_OP_*`) bridge for in-repo Vulkan ICD foundation `AppleAgxVkIcd.dll` |
| **`AppleMedia.sys`** | **`1.0.0.8`** | KMDF 1.33 (`MEDIA`) + `AppleMediaMft.dll` | Hardware media engines (`MED0`, SPI `719..721`) + registered COM MFT for AVD/AVE decode/encode scaffolding |
| **`AppleCamera.sys`** | **`1.0.0.18`** | KMDF 1.33 (`Camera`) | In-repo Apple ISP driver (`CAM0`, FrameServer mode, SPI `715`, EL2 `HVC 0xC6000036` / `0xC6000039`) |
| **`AppleAne.sys`** | **`1.0.0.9`** | KMDF 1.33 (`ComputeAccelerator`) | In-repo Apple Neural Engine compute driver (`ANE0`, SPI `722`, EL2 `HVC 0xC600003B` / `0xC600003C`) |

### 5.2 Borealis / Glass Patched Drivers Deployed on Live M4 & 8 Mesa UMDs (`patches/`)

| Component | Version | Role on Live M4 (`Mac16,13` / `T8132`) |
| :--- | :--- | :--- |
| **`AppleAgxWddm.sys`** | **`0.1.895.14`** (live M4) / **`0.1.895.13`** (`patches/glass/asiwin-m4-g16.patch`) | Full WDDM 3D GPU + `AppleDisplay` internal DCP/MPO3 driver for 10-core `G16G` (and M2 `G14G`), Pure-UMA VRAM budget, DirectScanout MPO3, 66× submit, `/RELEASE` PE checksum |
| **`AppleAne.sys` (Glass MCDM)** | **`2.0.7.2`** | Microsoft Compute Driver Model (**MCDM NPU 0**) driver exposing Apple H16 ANE to Windows Task Manager / DirectML (`linked-kernel-stack = 0x1350 < 0x2000`, `DxgkCbQueueDpc` outside DIRQL) |
| **`AppleIsp.sys`** | **`1.0.0.22`** | AVStream kernel camera driver for M4 12 MP IMX958 ISP17 (`FrameServer` live color video streaming) |
| **8 Mesa User-Mode Drivers (UMDs)** | `patches/mesa/` (Honeykrisp + Aurora) | `vulkan_asahi.dll`, `vulkan_asahi_ec.dll` (+ `asahi_d3dkmt_icd*.json`); `AuroraD3D11.dll` (ARM64X) + `AuroraD3D11_arm64.dll` + `AuroraD3D11_ec.dll`; `AuroraD3D12.dll` (ARM64X) + `AuroraD3D12_arm64.dll` + `AuroraD3D12_ec.dll` |
| **`AsiWinAgent.exe`** | **`1.1.1`** (`tools/win_agent/`) | LocalSystem service & CLI over `\\.\AsiWinLink`: framed `"VLNK"` EL2 USB-C VLink (`4.88–5.5 MiB/s`), autonomous `XHC1` hot-plug recycle (`HVC 0xC6000030`), MagSafe LED, charge limit, Fn-mode |
| **`AsiKbdBacklight.exe`** | `tools/kbd_backlight/` | Native Win32 system tray slider, dark-mode flyout, Auto (ALS) toggle, and OSD overlay over `\\.\ApplePowerSMC` (`F5`/`F6` + `Fn+Esc`) |
| **`AsiWinHealthSvc`** | Wave 12 | Confirms healthy OS boot (`HVC 0xC6000042`, disarming 120 s A/B rollback WDT) and collects outbound read-and-wipe 4 MiB RAMOOPS crash dumps (`HVC 0xC6000041`) |

---

## 6. Verification Pyramid (`specs/platform_abi.json` & `23` Automated Checks)

Because host user-space tests on macOS cannot observe IRQL levels, 4 KiB VA vs. 16 KiB PA alignment, hardware `SError`s, or physical speaker-coil thermals, AsiWin enforces a tiered High-Assurance SDD pipeline anchored to `specs/hardware_contracts.json` and `specs/platform_abi.json`:

- **Tier 0 — `tools/verify_specs.py` (`23` automated checks):**
  - *Checks `01–18` (Base Hardware & Driver Contracts):* Schema integrity, DCH INF policy (`PnpLockdown = 1`, `DIRID 13`, ARM64 decoration), `agx_drm_uapi.h` ABI parity (`0` raw pointers), Vulkan ICD exports, zero `float`/`double` and zero banned C string calls across all kernel `.c` files, `AppleAns` 16 KiB PA alignment, `AppleAudio` Q31 speaker protection symbols, `ApplePower` `0x440F8` guard, `AppleAgx` TDR self-healing, `AsiWinBootGuard` Windows Update hardening, `m1n1` USB-C Port 0 `skip_mask` protection, AST checks across live `bringup/` scripts prohibiting `m1n1.setup` / `m1n1.hw.pmu` imports, 7-SoC ACPI/INF matching, `.sln`/`.vcxproj` sync, WDK manifest sync, ACPI↔EL2 SPI/MSI parity, S0ix/tether invariants, and SMBIOS/SPB/fTPM contracts.
  - *Checks `19–23` (Wave 12–13 Platform ABI & Security Contracts):* HVC registry collision & parity (`0xC6000039` Camera vs. `0xC6000040` NVRAM), `specs/platform_abi.json` ↔ generated header sync (`tools/gen_platform_abi.py --check`), UEFI TPM2 & Secure Boot wiring, Wave 12 security & A/B rollback contracts, and Wave 13 `FEAT_NV2` coexistence invariants (`VMID 0` forever reserved for AGX UAT).
- **Tier 1–2 (Host C11 ASan/UBSan, `evil_guest_test`, ACPI & QEMU):**
  - Freestanding C11 ASan/UBSan test suites for all 10 driver cores, EL2 hypervisor, and all Wave 12–13 `hypervisor/el2_security/` modules (including adversarial `evil_guest_test` targeting ANS2 firewall bypass, Vault tampering, DART DMA escape, and `W^X` violations), `asi-acpigen` `7/7` `iasl -d` roundtrips, `pytest` tooling/bring-up suites, `AsiWinInstallerCoreTests` (Swift Testing), and `qemu-watari` / `tcg-el2` boot tests.
- **Tier 3–4 (Physical M4 `Mac16,13` & M2 `Mac14,2` Validation):**
  - Live M4 `14.5 s` cold boot with `0` PnP errors, 3D DirectX 11 / 12 & Vulkan workloads, MCDM NPU 0 & AVStream ISP camera verification, live M2 Wave 32 bare-metal bring-up, and non-destructive EL2 RAM/register diagnostics.

---

## 7. Software Compatibility and Honest Limitations

Native ARM64 software runs at 95–100% of Apple Silicon IPC. User-mode x86/x64 apps and games run through **Windows 11 Prism** with hardware acceleration extensions (`FEAT_FlagM2`, `FEAT_FRINTTS`, `FEAT_JSCVT`, `FEAT_LRCPC2`, `FEAT_LSE`) passed through 1:1 to Windows.

:::warning Honest List of Open Limitations (`HEAD f107c09`)
1. **Test-signing (`testsigning = on`) — no kernel-mode anti-cheats or HVCI enforcement yet:** Kernel-mode anti-cheats (**Easy Anti-Cheat**, **BattlEye**, **Ricochet**, **Vanguard**) and HVCI enforcement over test-signed boot drivers (`AppleAns.sys`) require **EV / Microsoft Partner Center Attestation (WHQL)** signing with `testsigning = off` and UEFI Secure Boot. AsiWin strictly does not implement DSE or anti-cheat bypasses; WHQL-ready DCH packaging and custom Secure Boot PKI come first, with Microsoft Attestation planned once the open-source stack stabilizes.
2. **No External DisplayPort or USB4 / Thunderbolt yet:** External DP Alt-Mode (`ATC1` + `DCPext0`) and full USB4/Thunderbolt tunneling are not yet live-verified on physical silicon.
3. **Permanent hardware limitations — Touch ID (SEP) and M4 hardware TSO:** Touch ID / Secure Enclave (SEP) is cryptographically bound to the iBoot/macOS chain (no AP access to SEP keys/RNG under bare-metal boot; standard replacements are Windows Hello PIN via Vault-backed CRB fTPM 2.0 and USB FIDO2 keys). Global hardware TSO (`ACTLR_EL1.TSO_EN`) is permanently unavailable on Apple M4 (available only on M1–M3).
4. **Wave 12 / Wave 13 multi-reboot live soak in progress:** All Wave 12 (ANS2 LBA-firewall, 64 MiB Vault, BitLocker multi-reboot auto-unlock, Ed25519 A/B 3-strike rollback, RAMOOPS) and Wave 13 (`FEAT_NV2` nested Hyper-V / VBS / WSL2) modules pass freestanding host/adversarial suites and `23/23` SSOT checks, while full multi-reboot live soak testing on M4 hardware remains in progress.
5. **Source-only repository (no prebuilt installer yet) & x64 `.sys` constraint:** No prebuilt macOS installer package is distributed yet ([github.com/Nikita56792/asiwin](https://github.com/Nikita56792/asiwin) is source-only; the SwiftUI installer source lives in `installer/`). As on all Windows on ARM systems, x86/x64 kernel-mode `.sys` drivers cannot load (Prism translates user mode only).
:::
