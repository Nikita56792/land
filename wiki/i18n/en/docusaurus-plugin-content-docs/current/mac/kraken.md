---
id: kraken
title: "Kraken (KrakenFS): Transparent Compression, BLAKE3 Deduplication, and Tier 1–3 Storage"
sidebar_label: "Kraken (FS & Compression)"
sidebar_position: 2
description: "Architectural overview of Kraken v0.4.0 (Open Core) for Apple Silicon macOS: three-tier model (APFS / NFSv3 loopback / BSD KrakenFS.kext build 13), CDC + LZ4/Zstd + BLAKE3, 14–20 GB/s throughput, and integrity guarantees."
---

# Kraken (KrakenFS): Compressed and Deduplicated Storage Architecture

## Project Profile and Problem Statement

| Parameter | Value |
|---|---|
| Version | `0.4.0` (Open Core, Dec 17, 2026 build) |
| Target Platform | macOS 14.0+ (`minos 14.0` across all binaries, Apple Silicon; benchmark host: M4 Max 12P+4E, 48 GB RAM, 1 TB AP1024Z SSD, macOS 26.6.2 / 27.0) |
| Licensing Model | **Open Core**: open-source core and NFS (`Apache-2.0`), kernel module `KrakenFS.kext` build 13 (`BSD-3-Clause` / `BSD-2-Clause`), desktop layer `Kraken.app` + `.pkg` (proprietary `LICENSE-COMMERCIAL.txt`); `0` GPL / LGPL / AGPL / APSL dependencies |
| Source Code (Core) | [`github.com/Nikita56792/kraken`](https://github.com/Nikita56792/kraken) (`LICENSE`, `NOTICE`, `CONTRIBUTING.md`) |
| Storage Core | `kraken-core` (Rust, edition 2024: `redb 4.2`, `blake3 1.8`, `fastcdc 5.0`, `zstd 0.14`, `lz4_flex 0.14`, `reed-solomon-simd 3.1`, `quick_cache 0.7`, `jxl-codec-sys 0.2.1` + `libjxl 0.13.0`) |
| Virtual Volume Frontends | `nfs/kraken-nfs` (NFSv3 loopback and KrakenFS protocol), `kext/` (`com.kraken.filesystems.krakenfs`, `KrakenFS.kext` **build 13** + `mount_krakenfs`, `arm64e`, 100% BSD over public macOS KPIs) |
| User Interface | Proprietary `Kraken.app` (menu bar, Statistics, Disk Map, Free Up Space with **Fast Compress (APFS)**, Finder Service, Preferences with **Fast unpack (NFS)** and **Mount at Mac startup (before login)**, Setup Wizard) and open-source `kraken` CLI |
| Installer Package | `Kraken-0.4.0.pkg` — **`10.2 MB`** (`10,743,471 B`, `minos 14.0`, `codesign --verify --deep --strict`, SHA-256 `d2982975...`) |

Kraken's engineering goal is to substantially reduce the footprint of applications, assets, datasets, and source trees on a Mac's internal SSD without requiring users to disable System Integrity Protection (SIP), while remaining fully transparent to macOS and applications: native Finder support, memory-mapped I/O (`mmap`), binary execution (`exec`, `dlopen`), code-signature verification (`codesign --verify --deep --strict`), and APFS naming semantics (case-insensitive, case-preserving lookup with Unicode normalization via the `FOLDED` table).

The choice of filesystem transport layer on macOS is tightly constrained by platform realities verified through direct testing:

- **FSKit (macOS 26/27):** Requires the paid `com.apple.developer.fskit.fsmodule` entitlement; every read and metadata request traverses XPC (~100 µs per metadata op); kernel-offloaded I/O is incompatible with compressed backing storage; the macFUSE 5.3.3/5.4.0 FSKit backend returns `EIO` on reads larger than 64 KiB and hangs in-kernel if the daemon crashes.
- **macFUSE kext (5.0.5–5.4.0):** Capped at 64 KiB requests (~2.5 GB/s per thread); enabling `blocksize=1M` lifts `read(2)` throughput to 4.8 GB/s, but the macFUSE kext itself contains a `pagein` bug where every mmap page fault is issued at `offset=0`, corrupting memory and causing code-signing checks to kill executables immediately.
- **Custom codec inside APFS `decmpfs`:** `register_decmpfs_decompressor` is exported only in the private KPI `com.apple.kpi.private`, which is inaccessible to third-party kexts.

These constraints motivate a three-tier architecture where each workload and user security posture maps to the optimal mechanism.

---

## Open Core and License Cleanliness

Starting with the **December 17, 2026** `0.4.0` Open Core release, Kraken enforces a strict licensing boundary between its open-source storage/filesystem stack and the proprietary desktop application, built over a **100% permissive third-party dependency tree** (zero GPL, LGPL, AGPL, or APSL code anywhere in the repository or installer package):

| Layer & Components | License | Scope & Legal Boundary |
|---|---|---|
| **Open-Source Core & Transport** (`core/` `kraken-core` + `kraken` CLI, `nfs/` `kraken-nfs`, `bench/`, `docs/`) | **`Apache-2.0`** | Public repository [`Nikita56792/kraken`](https://github.com/Nikita56792/kraken); ships with `LICENSE`, `NOTICE`, and `CONTRIBUTING.md`. |
| **Kernel Extension** (`kext/` — `KrakenFS.kext` **build 13** + `mount_krakenfs`) | **`BSD-3-Clause` / `BSD-2-Clause`** (100% BSD) | Clean-room reimplementation of `fuse_locking.c` and `fuse_nodehash.{h,c}` strictly over public macOS KPIs (`246/246` KPI checks); zero `APSL-2.0`, zero Apple DTS, zero `libfuse`. |
| **Desktop Layer & Installer** (`Kraken.app`: menu bar, Disk Map, Free Up Space, Finder Service, Preferences, Setup Wizard + `Kraken-0.4.0.pkg`) | **Proprietary / Commercial** (`All Rights Reserved`) | `LICENSE-COMMERCIAL.txt` bundled in `Kraken.app/Contents/Resources/` alongside `LICENSE`, `NOTICE`, and `THIRD_PARTY_NOTICES.txt`. Official binary builds on Parhelio are free for personal use; commercial and App Store rights are reserved by the author. |

Key third-party and packaging cleanups completed in this release:

- **Zero-GPL JPEG XL stack:** Replaced the GPL `jpegxl-sys` binding with **`jxl-codec-sys 0.2.1`** + **`libjxl 0.13.0`** (`(MIT OR Apache-2.0) AND BSD-3-Clause AND MIT` + Google Patents Grant).
- **Removal of legacy LGPL macFUSE code:** Removed the legacy LGPL `fuse/` (`kraken_fuse` / `kraken_ll`) macFUSE prototype from the repository and build pipeline.
- **Verified `.pkg` artifact and notices:** Rebuilt `Kraken-0.4.0.pkg` (`10.2 MB`, exact size `10,743,471 B`, SHA-256 `d2982975e9ae428b0b2bfce64d21ec7cad8deeaf1903fbaf677b51ef092562e4`) with `minos 14.0` across all binaries, verified via `codesign --verify --deep --strict`, bundling the 60 KB `THIRD_PARTY_NOTICES.txt` alongside `LICENSE`, `NOTICE`, and `LICENSE-COMMERCIAL.txt` in `Kraken.app/Contents/Resources/`.

---

## Three-Tier Storage Architecture (Tier 1–3)

| Parameter | Tier 1 (`kraken fast` / `apfs-optimize` / `service`) | Tier 2 / 3 Compatibility (NFSv3 loopback) | Tier 3 Kernel (`KrakenFS` kext build 13) |
|---|---|---|---|
| Operating Environment | Standard APFS volume (`decmpfs` + `clonefile`, GUI **Fast Compress (APFS)**) | Virtual volume `~/Kraken Disk` (`127.0.0.1` NFSv3) | Local `krakenfs` volume (`/dev/krakenfs0…63`) |
| SIP Requirement | Full SIP enabled | Full SIP enabled | Partially reduced (`csrutil enable --without kext`) |
| Decompression Site | macOS kernel (LZFSE / LZBITMAP) | `kraken-nfs` daemon over `kraken-core` | `kraken-nfs --frontend kfs` daemon |
| Local Shadow Cache | Not needed (native APFS) | `fast-unpack` (`<store>/fast-cache/`, default `on` in NFS, up to 2 GiB, `pread(2)` for hot binaries and assets) | Not needed (native page cache + kext) |
| Deduplication | Whole-file (`clonefile`) | FastCDC 64 KiB chunks + BLAKE3 | FastCDC 64 KiB chunks + BLAKE3 |
| Extended Attributes | Native APFS | AppleDouble sidecar files (`._*`) | Native (`native_xattr`, resource fork) |
| `clonefile` / `renamex_np` | Native APFS | No | Yes (kext build 13) |
| Cold Read (large compressible) | 4.4 GB/s (1 thread), **14.0 GB/s** (4 threads) | 3.7–6.5 GB/s (readahead 32–128) | **6.4–6.7 GB/s** (1 thread), **9.7 GB/s** (3 threads) |
| Write (large compressible) | Kernel decompresses file on write | 1.0–1.3 GB/s (with live compression) | Up to **8.9 GB/s** async; **2.35 GB/s** sustained with `fsync` |
| Small Files (write / copy) | Native APFS | 8.5–21× slower than APFS (20–37 RPCs/file) | ~2–3× slower than APFS (`ditto /Applications/Utilities`, 3,026 items: `~1.36 s` vs `0.45 s` APFS; kernel→daemon requests dropped from `70,881` [build 7] / `44,624` [build 10] to `~19,800–20,000` [builds 11–13]) |

### Tier 1: Native APFS Optimizer (`decmpfs` + `clonefile`)

Uses macOS's built-in in-kernel `decmpfs` compression and whole-file `clonefile` deduplication. The default `--dc-codec auto` policy selects **LZBITMAP** (types 13/14) for files 1 MiB and larger, and **LZFSE** (types 11/12) for smaller files; tiny files live inline inside the inode record (0 disk data blocks). Because decompression runs in the macOS kernel, `exec`, `mmap`, and `codesign` incur zero user-space bridge overhead.

For quick in-place compression of applications and folders without a kext, virtual volume, or symlinks, Kraken provides `kraken fast compress|status|decompress` (in-place APFS `decmpfs`, defaulting to `lzfse`). In the GUI app, this workflow is exposed directly under **Free Up Space… ▸ Fast Compress (APFS) / Decompress**.

Tier 1's limitation is inherent to APFS: any write to a `decmpfs`-compressed file decompresses it completely, and deduplication only applies to identical whole files. Tier 1 therefore targets applications (`/Applications`), SDKs, and mostly static trees; the background `kraken service` (a LaunchAgent at `background` QoS with an incremental `(dev, ino, size, mtime, ctime)` cache) processes them while idle and on AC power only.

### Tier 2: `kraken-core` Engine and NFSv3 Loopback Virtual Volume

The backing store resides in a regular APFS directory (default `~/Library/Kraken/Disk`) and requires no disk repartitioning:

```text
~/Library/Kraken/Disk/
├── kraken.redb              # CoW B-tree metadata (redb 4.2, F_FULLFSYNC)
├── segments/NNNNNNNN.krs    # append-only ~256 MiB segments (KRK1 records + payload)
├── parity/NNNNNNNN.par      # Reed-Solomon parity sidecars (K=256, P=1..4)
├── hot/                     # hot layer (unaligned writes and CoW tails)
├── fast-cache/              # FastUnpack shadow cache for NFS mode (up to 2 GiB LRU)
└── space-reserve            # 256 MiB reserved file ensuring unlink/compact always succeed
```

`kraken.redb` maintains tables for `chunks` (BLAKE3-id → segment offset and `refcount`), `inodes`, `dirents` (`(parent, name) → inode`), `FOLDED` (case-insensitive normalized name index — format 4/6 for O(1) lookup and rename), `extents` (`(inode, offset) → chunk_id`), `inline` (files up to 4 KiB and symlink targets), `xattrs`, and `super`.

With full SIP enabled, "Kraken Disk" mounts locally via the built-in `nfs/kraken-nfs` NFSv3 server on `127.0.0.1` using `mount_nfs` with `vers=3,tcp,nolocks,soft,rsize=1048576,readahead=32,rdirplus,noatime`. Page caching, `mmap`, and `exec` are handled by macOS's stock in-kernel NFS client. Two critical bugs were fixed in the vendored `nfsserve` library: preserving the `ACCESS3_EXECUTE` bit (without which the kernel denies `exec`) and eliminating O(n²) degradation when pruning the retransmission cache on every RPC. `noatime` prevents a storm of `SETATTR(atime)` calls on application launch.

To accelerate hot reads in NFS mode, Kraken runs an automatic background shadow cache called **`FastUnpack`** (`nfs/src/fast.rs`, `<store>/fast-cache/`): 3 background workers unpack hot files (executables, `.dylib`, `.so`, `.pak`, `.bundle`, `.unity3d`, `.assets`, `.bin`, `.gguf`, `.safetensors`, `.wasm`, `.dat`, plus any file read repeatedly within 30 s) and serve reads via direct `pread(2)`. The cache enforces a `2 GiB` LRU budget, a `4 GiB` minimum free SSD space guard, and a `10 min` idle TTL, with immediate invalidation on any `write`, `truncate`, `setattr`, `rename`, or `unlink`. It defaults to `on` in NFS mode and can be controlled via `kraken disk set-option fast-unpack on|off|auto` or the **Fast unpack (NFS)** toggle in Preferences.

To mount Kraken Disk before login so Free Up Space symlinks work immediately on Mac boot, Kraken provides **`boot-daemon`** (`/Library/LaunchDaemons/com.kraken.disk.<user>.plist`), managed via `sudo kraken disk boot-daemon install|uninstall|status` or the **Mount at Mac startup (before login)** toggle in Preferences.

### Tier 3: Optional `KrakenFS` kext

With partially reduced SIP (`csrutil enable --without kext`), the installer loads the custom `com.kraken.filesystems.krakenfs` kext (**build 13**, 100% `BSD-3-Clause` / `BSD-2-Clause`) — an `arm64e` kernel transport built strictly over public macOS KPIs (`246/246` KPI checks), with all private kernel struct accesses eliminated, the sub-block `pagein` bug fixed, maximum request sizes raised up to 16 MiB (default 8 MiB), and zero APSL-2.0, Apple DTS, or `libfuse` code.

All compression, deduplication, and metadata logic intentionally stays in the user-space daemon `kraken-nfs --frontend kfs`: the kernel module acts purely as a stable page-cached transport, enabling storage engine updates without reboots and minimizing kernel-panic surface. **Kext builds 11–13** (current release ships **build 13**; the 85-day production run through Dec 10 ran on **build 12** on macOS 27 / `arm64e`) build on build 10's asynchronous writes (`kfs_async_writes`, up to 8 in-flight writes with deferred error reporting on `fsync`/`close`), native xattrs (947,263 `._*` sidecar files migrated on a production disk with zero errors), instant `clonefile`, and atomic `renamex_np` (`RENAME_SWAP`/`RENAME_EXCL`):

- **Build 11:** Adds `attr-reply` (`counters.attr_replies`) and `complete-dirs` (`counters.dir_absent_hits`, up to 32 MiB/mount and 2,048 keys/dir), cutting kernel→daemon requests on `ditto /Applications/Utilities` (3,026 items) from `70,881` (build 7) and `44,624` (build 10) down to `~19,800–20,000` (`~1.36 s` vs `0.45 s` on APFS).
- **Build 12:** Adds shared per-node read locks (`FUSEFS_SHARED_LOCK`), a per-vnode negative cache for 5 hot macOS xattrs (`com.apple.macl`, `FinderInfo`, `quarantine`, `ResourceFork`, `decmpfs`; `counters.xattr_neg_hits`), drops the biglock across `uiomove()`, pins handles across `readdir`, fixes `VFS_RENAME_SWAP` in `complete-dirs`, and adds `off_t` overflow guards (used throughout the 85-day live production run through Dec 10).
- **Build 13 (current release):** Clean-room reimplementation of `fuse_locking.c` and `fuse_nodehash.{h,c}` strictly over public macOS KPIs (`246/246` KPI checks passed), delivering a 100% BSD (`BSD-3-Clause` / `BSD-2-Clause`) kernel extension (`KrakenFS.kext` + `mount_krakenfs`) with zero APSL-2.0, zero Apple DTS, and zero `libfuse` code.

For safe live upgrades, installer `postinstall` automatically stages `KrakenFS.kext` and `com.kraken.krakenfs.load.plist`, and stages updated `kraken` / `kraken-nfs` binaries into `~/Library/Application Support/Kraken/bin/<label>/` whenever an active kext volume is busy. The on-disk store format is identical to NFS mode: if the kext fails to load (for instance after a macOS update), the `kraken disk` supervisor automatically mounts the same store over NFS.

---

## Data Pipeline: Staging Ring, CDC, BLAKE3, and Codecs

```mermaid
flowchart LR
    APP["Read / Write\nFinder, POSIX, mmap"] --> FE["Volume Frontend\nKrakenFS kext or NFSv3"]

    subgraph WritePath["Write Path & Background Sealing"]
        FE -->|"sequential >= 1 MiB / small"| RING["Staging Ring\nPOSIX shm ~1 GiB, 1 MiB slots + xxh3"]
        FE -->|"random / CoW tails"| HOT["Hot Layer hot/\nRange CoW + F_PUNCHHOLE"]
        RING --> SEAL["Sealer / WriteStream\nFastCDC 64 KiB"]
        HOT -->|"commit_grace 100 ms / 1 s"| SEAL
        SEAL --> HASH["BLAKE3-256\nglobal dedup"]
        HASH -->|"new chunk"| COMP["Entropy Filter >= 7.8 bits/B\n+ smart transforms + zstd/LZ4/Raw"]
        COMP --> SEG["256 MiB Segments (.krs)\nKRK1 header (64 B) + xxh3"]
        SEG -->|"F_BARRIERFSYNC / F_FULLFSYNC"| REDB["WAL + redb\nCoW B-tree metadata"]
        SEG -.->|"background on close"| PAR["Reed-Solomon Parity\nparity/*.par (+0.42%)"]
    end

    subgraph ReadPath["Read Path"]
        SEG -->|"batched I/O up to 8 MiB\n16K aligned + F_NOCACHE"| DECOMP["xxh3 verify + parallel\ndecompression (P-cores + readahead)"]
        DECOMP --> CACHE["quick_cache\n512 / 256 / 128 MiB"]
        CACHE --> FE
    end
```

### Pre-SSD Compression and Hot Layer

In v0.4.0 (`core/src/store/ring.rs`), sequential writes and small files avoid hitting the SSD uncompressed: they land in a POSIX shared-memory ring buffer (`shm_open`, `/krk-<hash>`, 1 GiB, 1 MiB slots with header `{ino, off, len, seq, xxh3}` and state transitions `FREE → FILLING → VALID`). Because the `shm` segment survives a daemon crash (`kill -9`) without being flushed to disk by the kernel, physical SSD writes when copying 10 × 1 GiB of unique data drop from 15.4 GB to 4.7 GB (a 3.3× reduction).

Random writes, mmap writebacks, and partial tails (shorter than a FastCDC boundary) route to the `hot/` layer with range copy-on-write (Range CoW + `F_PUNCHHOLE`): 10 random 4 KiB writes into a sealed 2 GiB file complete in 0.012 s and allocate only 0.8 MiB of overlay instead of rewriting the whole file.

### Chunking, Deduplication, Codecs, and Resource Profiles

- **FastCDC 64 KiB** (16–256 KiB chunk range): keeps deduplication resilient to byte shifts (on a shifted tar archive, fixed blocks achieve 1.01× while CDC achieves 2.04×; on the Office suite, CDC-64K + zstd-3 achieves 4.41× versus 4.21× for fixed blocks with one-fourth the metadata overhead of CDC-16K).
- **BLAKE3-256 and `xxh3`:** Cryptographic BLAKE3 (2.3–2.5 GB/s per core, ~28 GB/s across the CPU) serves as the chunk identifier for deduplication, eliminating collision risk. Every segment record carries a 64-byte `KRK1` header holding codec, lengths, full BLAKE3-id, and two `xxh3` checksums (~45 GB/s) covering the header and payload. Segments are fully self-describing: if the database is damaged, `kraken rebuild-index` reconstructs the index from segment data.
- **Entropy filter and codecs:** Blocks with entropy at or above 7.8 bits/byte or compression savings under 3% (under 1% for media) are stored Raw to avoid read overhead. Small files (up to 4 KiB) are stored inline in `redb` with zstd dictionaries (auto-trained once 2,000+ small files accumulate, saving up to 28% space).
- **Content-aware bit-exact transforms:** ARM64 BCJ filter for Mach-O `__TEXT` sections (+13–17% on code), FP16/BF16 byte-plane splitting for model weights, 2-bit nucleotide codec `Codec::Nuc` for FASTA (the T2T-CHM13 genome compresses **7.47×** with zstd-3 vs. 3.6× with `zip`), FLAC-class audio codec for WAV/AIFF (55% savings, ~0.5 GB/s per core decode), and optional lossless JPEG → JPEG XL transcoding (`jxl-codec-sys 0.2.1` + `libjxl 0.13.0`, `--lossless_jpeg=1`, −20.4% with byte-exact reconstruction).

Resource profiles control only thread count, QoS, and `quick_cache` capacity — never the on-disk format (each chunk is self-tagged with its codec):

| Profile | Threads | QoS | Chunk Cache (`quick_cache`) | Write Codec |
|---|---|---|---|---|
| `max` | All 16 cores | `user-initiated` | up to 512 MiB | `zstd-3` |
| `balanced` | Half of P-cores | `user-initiated` | up to 256 MiB | `zstd-1` |
| `eco` | 4 E-cores | `utility` | up to 128 MiB | `zstd-1` |
| `auto` | On demand: `max` while active; after 30 s idle drops to `balanced` (AC) or `eco` (battery/thermal) | Adaptive | Follows active profile; flushes all caches and ring slots after 90 s idle | Follows active profile |

---

## Performance Physics: Why Reads Outpace the Raw SSD

Effective compressed read throughput follows:

```text
T = min(S × R, D × N, C)
```

where `S` is physical SSD bandwidth (on the M4 Max testbench: 5.5 GB/s sequential at 8 MiB blocks, 6.3 GB/s parallel, 3.5 GB/s random at 64 KiB blocks), `R` is the compression ratio (2.1×–5.6×), `D × N` is aggregate decompression bandwidth across `N` performance cores (LZ4 / LZBITMAP: 40–84 GB/s on 12 P-cores; zstd: 11–28 GB/s), and `C` is the FS/VFS and `memcpy` ceiling (~74 GB/s).

Because `D × N` exceeds `S × R` by an order of magnitude, the bottleneck is not CPU compute, but I/O request sizing and VFS transition cost. The engine addresses both: chunks belonging to a file are laid out contiguously within segments and read in batches up to 8 MiB with 16K alignment and `F_NOCACHE` (preventing compressed pages from polluting the kernel page cache), while a parallel pool decompresses with adaptive readahead. On a 1.78 GB ONI asset, moving from per-chunk reads to 8 MiB batched I/O plus parallel readahead raised `read_at` from 1.18 GB/s to 9.94 GB/s.

:::info Why GPU and Neural Engine Are Not Used
In the `bench/gpu_lz4.m` experiment, a Metal LZ4 decoder was built using cooperative SIMD groups (32 lanes per block, similar to nvCOMP) with byte-exact verification. On 1 GB of game assets (64 KiB blocks), the GPU reached **61.3 GB/s** (70 GB/s on 16 KiB) versus **84.0 GB/s on 12 CPU P-cores**, while GPU command-buffer dispatch latency was **0.3–1.9 ms** compared to **~12 µs** on CPU. The Neural Engine runs CoreML graphs only and lacks a bit-exact integer contract. Avoiding the GPU altogether prevents resource contention with games and ML workloads.
:::

### Codec Throughput on Apple M4 Max (`bench/codecs.c`)

Measured on independent 64 KiB blocks (1 GB sample of real data from `/Applications`; blocks with under 3% savings are stored Raw). `C` is single-core compression (MB/s); `D1` and `D12` are 1-thread and 12-thread decompression (MB/s):

| Codec | Office: Ratio | Office: `C` | Office: `D1` | Office: `D12` | ONI: Ratio | ONI: `D1` | VS Code: Ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| `lz4` | 1.63× | 796 | 5,099 | 41,001 | 2.13× | 9,474 | 1.99× |
| `zstd-1` | 1.97× | 609 | 1,467 | 15,528 | 2.35× | 2,874 | 2.49× |
| `zstd-3` | 2.05× | 410 | 1,426 | 14,589 | 2.37× | 2,763 | 2.61× |
| `zstd-19` | 2.26× | 6 | 1,104 | 10,650 | 2.48× | 2,394 | 2.97× |
| Apple `LZBITMAP` | 1.91× | 319 | 5,153 | 50,117 | 2.30× | 7,548 | 2.39× |
| Apple `LZFSE` | 2.08× | 128 | 1,568 | 14,685 | 2.37× | 3,146 | 2.66× |

This yields Kraken's practical codec rule: `zstd` decompression speed is largely independent of compression level (level 19 decompresses only ~20% slower than level 3), so foreground writes use `zstd-1`/`zstd-3` while background recompression of cold segments can step up to higher levels cheaply.

### Verified Cold-Data Benchmark Summary (M4 Max)

All cold runs evict pages via `msync(MS_INVALIDATE)` (verified at 0.0% resident via `mincore`) or read from a fresh APFS clone. KrakenFS kext benchmarks and the 85-day production run through Dec 10 were recorded on `build 12`; the current Dec 17 release ships `build 13`:

| Scenario & Tier | APFS (uncompressed) | Kraken | Compression Ratio |
|---|---:|---:|---:|
| **Tier 1 `apfs-optimize`:** Office + VS Code (115,833 files, 8.96 GB) | 8.96 GB | 2.29 GB (statfs +6.28 GB) | **3.92×** |
| **Tier 1 `auto` (LZBITMAP):** 4 ONI assets in parallel (cold) | 6.33 GB/s | **14.04 GB/s** | 5.40× |
| **Tier 1 `auto` (LZBITMAP):** `mmap` 16 KiB page stride | 0.95 GB/s | **3.16 GB/s** | 5.40× |
| **Tier 2 engine:** Office (Word + Excel + PowerPoint, 7.09 GB) | 7.09 GB | 1.73 GB | **4.09×** |
| **Tier 2 engine:** 1.78 GB ONI asset (`R = 5.64`), `read_at` / batched | 5.48 GB/s | **9.94 / 20.43 GB/s** (LZ4: 23.1) | 5.64× |
| **Tier 2 engine:** Office + ONI (114k files, 10.6 GB) | 2.08 GB/s | **5.6–7.4 GB/s** | 3.31× |
| **Tier 2 engine:** T2T-CHM13 genome (17.98 GB, `Codec::Nuc` + zstd-3) | 4.72 GB (`zip`) | 2.41 GB | **7.47×** |
| **Tier 3 KrakenFS kext:** 1 GB unique (`R = 2.2×`), 1 / 3 threads | 5.0–5.75 / 6.6 GB/s | **6.4–6.7 / 9.7 GB/s** | 2.20× |
| **Tier 3 KrakenFS kext:** 1 GiB async write / 10 GiB with `fsync` | 6–8 / 1.52 GB/s | **8.9 / 2.35 GB/s** | 2.2–2.8× |
| **Tier 3 NFS loopback:** VS Code (1.54 GB, 2,784 files) / cold read | 1.54 GB / 6.3 GB/s | 529 MB / 3.7–6.5 GB/s | **2.91×** |
| **User production volume (KrakenFS):** mixed projects and apps | 204 GB | 87 GB | **2.38×** |

Everyday application workload comparison using **VS Code 1.137** (1.52 GB, 2,784 files, 2.89× compression) in NFSv3 compatibility mode (`noatime`, `max` profile) versus native APFS:

| Operation | APFS | Kraken Disk (NFSv3) | Root Cause of Difference |
|---|---|---|---|
| `ditto` from volume to APFS (cold / warm) | 2.2–2.5 s / 1.1–1.2 s | 3.7–4.5 s (AC) / 1.8–2.1 s | NFS metadata ops and `._*` sidecar files |
| VS Code window appearance (cold / warm) | 0.67–0.75 s / 0.37–0.44 s | 3.3–3.6 s / **0.38 s** | First launch on a fresh mount triggers Gatekeeper (+2.5–3 s) |
| `Code cli.js --version` (cold / warm) | 0.30 s / 0.07 s | 2.9–3.0 s / **0.06 s** | Restarting the daemon without remounting drops this to 0.40 s |
| `codesign --verify --deep --strict` (cold / warm) | 1.33 s / 1.17 s | 2.8 s / 1.4 s | Hundreds of thousands of metadata and signature checks |

---

## Integrity Guarantees, "Free Up Space", and Rollback

### Durability Invariants and Reed–Solomon Self-Healing

1. **Write ordering (I1–I8, W1–W5):** `redb` metadata and `Op::Append` intent-log entries never reference data not yet persisted in a segment; `F_BARRIERFSYNC` / `F_FULLFSYNC` precedes commit. `F_PUNCHHOLE` on hot files executes strictly after checkpoint sync.
2. **End-to-end read verification:** Every read verifies the header `xxh3`, payload `xxh3`, and matching `BLAKE3-id`. Corrupted blocks cannot be returned to applications.
3. **Reed–Solomon parity (`parity/*.par`):** Powered by `reed-solomon-simd 3.1.0` (GF(2¹⁶), ARM64 NEON, **23.2 GB/s** encoding). By default, `P = 1` parity stripe is generated per stripe group of `K = 256` 64 KiB stripes (+0.42% overhead), recovering any single corrupted 64 KiB stripe within a 16 MiB group. Reads hitting a corrupt block repair in memory on the fly; `kraken scrub --repair` validates reconstructed stripes against `xxh3` and every affected record against `BLAKE3` before writing repairs back to disk.
4. **SSD exhaustion and `kill -9` protection:** Below ~1.75 GB free space, volume writes return `ENOSPC`; the store retains a 256 MiB `space-reserve` file that is released if an external process fills the SSD, ensuring deletes and segment compaction (`kraken compact`) always succeed. On `kill -9`, the supervisor restarts the server (~0.28 s for NFS without unmounting, ~0.5–1 s for KrakenFS) and replays the WAL with zero loss of `fsync`-acknowledged data (verified by **`303`** automated tests with `0` failures, **`79/79`** crash/full-disk scenarios — `bench/kfs_kill9.sh`, `bench/kfs_async.sh`, `bench/kfs_full.sh`, `bench/kfs_caches.sh` — and **`246/246`** KPI checks; the 85-day continuous production run through Dec 10, 2026 ran on `build 12`, while the current release ships `build 13`).

### "Free Up Space" and Safe Symlink Relocation

`Free Up Space` (`kraken scan` and `kraken move`, tested in `core/tests/relocate.rs`) scans local and external directories (items 300 MB and larger by actually allocated blocks, handling sparse files like `Docker.raw` accurately), estimates compressibility by sampling 96–320 MiB through the same FastCDC + `compress_smart` pipeline (calibrated on VS Code: 2.66× predicted vs. 2.89× actual), and classifies items as safe, caution (App Store apps, VMs, active app data), or blocked (caches, Photos/Music libraries, already compressed archives).

The relocation protocol is safe to interrupt at any point:

1. Free-space guard: at least 5 GB must remain free on the SSD at all times; large folders are split into subdirectories. Items held open by running file descriptors are rejected with the offending process name reported.
2. Each batch is copied via `ditto` (preserving permissions, ACLs, xattrs, and symlinks) → verified byte-for-byte → original removed → absolute symlink placed at the original path.
3. Interrupting (`Stop` / `SIGINT`) deletes the partial copy without touching the original; rerunning resumes from the remaining subdirectories.

### Safe Rollback Mechanisms

- **Tier 1 (`kraken fast` / `apfs-optimize`):** Each file is written to a temporary file, read back through the kernel with BLAKE3 verification, and swapped over the original via atomic `rename(2)` only after re-checking `(ino, size, mtime, ctime)`. `--dry-run` is the default for `apfs-optimize`. Full rollback is `kraken fast decompress DIR` or `kraken apfs-decompress DIR --apply`.
- **Kraken Disk and Free Up Space symlinks:** To restore an item, remove the symlink (in Finder or `rm NAME` without a trailing `/`) and copy the directory back to APFS. `/Applications/Kraken.app/Contents/Resources/uninstall.sh` removes the app, LaunchAgent, and `boot-daemon` (`/Library/LaunchDaemons/com.kraken.disk.<user>.plist`) while preserving the backing store (`--delete-data` is required explicitly, and `--delete-data` is refused while the volume or daemon is active).
- **Returning from Tier 3 to full SIP:** Removing `/Library/Filesystems/krakenfs.fs` (`Contents/Extensions/KrakenFS.kext` and `Contents/Resources/mount_krakenfs`) and `/Library/LaunchDaemons/com.kraken.krakenfs.load.plist` (handled by `uninstall.sh` or `sudo /Applications/Kraken.app/Contents/Resources/krakenfs/uninstall.sh`), running `kmutil rebuild`, and executing `csrutil enable` in Recovery restores full SIP; Kraken Disk continues mounting automatically in NFSv3 mode over the exact same store.

Primary CLI commands for diagnostics, maintenance, and manual rollback:

```bash
# Tier 1: in-place APFS fast compression (lzfse) and full optimizer (dry-run by default)
kraken fast compress ~/Games/SomeGame.app
kraken fast status ~/Games/SomeGame.app
kraken fast decompress ~/Games/SomeGame.app
kraken apfs-optimize ~/Games/SomeGame.app
kraken apfs-optimize ~/Games/SomeGame.app --apply
kraken apfs-decompress ~/Games/SomeGame.app --apply

# Virtual volume controls: FastUnpack, boot-daemon, and DB maintenance
kraken disk set-option fast-unpack on|off|auto
sudo kraken disk boot-daemon install|status|uninstall
kraken disk compact-db
kraken disk clean-backups [--apply]

# Tier 2: initialize, import, byte-for-byte verify, parity repair, and compact
kraken init ~/KrakenStore
kraken --profile max import ~/KrakenStore ~/Datasets/sample --name sample
kraken check ~/KrakenStore ~/Datasets/sample --name sample
kraken fsck ~/KrakenStore && kraken scrub --repair ~/KrakenStore
kraken compact ~/KrakenStore && kraken rebuild-index ~/KrakenStore
```

---

## Known Limitations and Risks

:::warning Cost of Kernel Mode (Tier 3) on Apple Silicon
Partially reducing SIP (`csrutil enable --without kext`) switches the Mac to **Permissive Security**, which disables Apple Pay and prevents running iOS/iPadOS apps from the App Store. Every kext update or major macOS update requires re-approval in Security settings and a reboot; furthermore, Apple has formally deprecated third-party kexts. For users who require full SIP, NFSv3 loopback remains the standard mode.
:::

- **Incompressible formats:** H.264/HEVC/AV1 video, AAC/Opus audio, HEIC photos, and entropy-compressed game archives (for example, Oodle archives in Cyberpunk 2077: 1.00–1.08×) cannot be reduced by any lossless method. Storing them on the virtual volume yields no space savings (beyond exact-duplicate dedup) and caps read throughput at the bridge ceiling (3–4.7 GB/s vs. 6.3 GB/s on APFS).
- **Small-file and metadata overhead:** In NFSv3 mode, macOS issues 20–37 RPCs per newly written file and creates `._*` sidecars for extended attributes, making bulk copies of trees like `VS Code` or `Excel.app` 8.5–21× slower than APFS (use `tar xf` or direct `kraken import` for bulk ingestion). Additionally, each fresh NFS mount triggers Gatekeeper re-verification of binaries (+2.5–3 s on first launch), and new apps prompt for the "Network Volumes" TCC permission. KrakenFS eliminates these effects, though kernel ↔ daemon round trips still leave small-file writes roughly 2–3× slower than native APFS.
- **System integrations and symlink semantics:** The volume mounts with `nosuid` and is not indexed by Spotlight; Time Machine skips the mounted volume itself, though it does back up the backing directory `~/Library/Kraken/Disk`. When handling Free Up Space symlinks, running `rm -rf NAME/` with a trailing slash deletes the target's contents on the volume, and atomically replacing a single-file symlink via `rename` creates a local copy rather than updating the file on Kraken Disk.
