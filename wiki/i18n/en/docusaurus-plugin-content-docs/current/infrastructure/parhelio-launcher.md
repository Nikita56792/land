---
id: parhelio-launcher
title: "Parhelio Launcher 1.5.1 & Standalone Builders: BYOA Rust + Tauri v2 Core and SD Writing"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Architecture of Parhelio Launcher 1.5.1 and the 4 Standalone Wii U Builders: local BYOA builds from your own game copies, clean patch-pack downloads with failover, SD/USB auto-detection, WUP packaging and decryption, macOS signing, and CI matrix."
---

# Parhelio Launcher 1.5.1 & Standalone Builders: BYOA Rust + Tauri v2 Core and SD Writing

**Parhelio Launcher** (`v1.5.1`, bundle identifier `ru.parhelio.launcher`) is a native cross-platform desktop application for **building Nintendo Wii U ports locally from your own legally owned game copies (BYOA)**, writing them cleanly onto a Wii U SD card, or optionally decrypting WUP outputs for Cemu.

If you only need a single port, **4 dedicated Standalone Builders `1.5.1`** (for *Animal Crossing: New Horizons*, *Minecraft: Wii U Edition*, *Buckshot Roulette*, and *Slime Rancher*) are published alongside the launcher on the exact same Rust core. Neither the launcher nor the website **distributes prebuilt WUP/WUHB game archives** — mirrors serve only clean patch packs and runtime kits containing zero copyrighted game assets.

- **Launcher source code:** [github.com/Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher) (MIT License).
- **Standalone builders source code:** [github.com/Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders).

---

## 1. Rust + Tauri v2 Architecture

The application is split between a thin user interface rendered in the OS WebView and an asynchronous native Rust core (`edition = "2021"`).

| Layer | Directory | Dependencies and Parameters |
| :--- | :--- | :--- |
| **UI (WebView)** | `launcher/src/` | React `19.1`, TypeScript `5.8`, Vite `6.3`, `lucide-react`, `@tauri-apps/api` `2.5`, `@tauri-apps/plugin-dialog` `2.2`, `@tauri-apps/plugin-opener` `2.2` |
| **Core (Native)** | `launcher/src-tauri/` | Tauri `v2`, `tokio` (`full`), `reqwest` `0.12` (`rustls-tls`, `stream`, `gzip`, `json`), `zip` `2` (`deflate`), `sysinfo` `0.33`, `sha2` `0.10`, `serde` / `serde_json` |
| **Window & Bundle** | `launcher/src-tauri/tauri.conf.json` | `productName: "Parhelio Launcher"`, `identifier: "ru.parhelio.launcher"`, `1180×760` (`minWidth: 940`, `minHeight: 620`) |
| **Build Profile** | `launcher/src-tauri/Cargo.toml` | `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` |

### Release Artifacts (`v1.5.1`)

Using the system WebView (WKWebView on macOS, WebView2 on Windows) instead of bundling Chromium keeps native installers lightweight across all 3 desktop OSes. Exact verified sizes and `SHA-256` checksums for all 20 `v1.5.1` GUI installers are listed below (also published in `SHA256SUMS.txt` on GitHub Releases: [parhelio-launcher `v1.5.1`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.1) and [parhelio-builders `v1.5.1`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.1)).

#### Parhelio Launcher (`v1.5.1` — All Ports in One App)

| Platform | Filename in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.1-macos-arm64.dmg` | `6.19 MiB` (`6,490,939 B`) | `5f36cf36451f3c3db49e8a5093edda82ec21a7b4c185bd7d564351d8832a355b` |
| **Windows** (`x64` NSIS `.exe`) | `Parhelio-Launcher-1.5.1-windows-x64.exe` | `5.00 MiB` (`5,242,245 B`) | `0a84ec856a8bf0b8f5fba70aee4c5e38e5f5e29fe47bba5175b67628a7c8c429` |
| **Linux (AppImage)** (`x64` `.AppImage`) | `Parhelio-Launcher-1.5.1-linux-x64.AppImage` | `81.40 MiB` (`85,359,096 B`) | `6dd32f155ff2f3e09e5f7015fa268438d62edec64f95e97b2550af3e9b21650f` |
| **Linux (Debian/Ubuntu)** (`x64` `.deb`) | `Parhelio-Launcher-1.5.1-linux-x64.deb` | `6.94 MiB` (`7,275,320 B`) | `94008d3988ac04c3fee53d036b08275c46da84e928162eb246d02c977d4f8f54` |

#### 4 Standalone Builders (`v1.5.1` — [Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.1))

| Game | Platform | Filename in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- | :--- |
| **Animal Crossing: NH** | macOS (`arm64`) | `ACNH-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,324 B`) | `9292a8469fc57a5bfdd0e9912b6969ce8b556d50a9c7ed25bb5271d03d4174e2` |
| **Animal Crossing: NH** | Windows (`x64`) | `ACNH-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,230,325 B`) | `579a113fff57d3bc0f3a648864dcce1da019c93180c4de6acf81745d862a47ae` |
| **Animal Crossing: NH** | Linux (`.AppImage`) | `ACNH-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `f75f9c00d30093a24928965b232c307112d441dbe9d11066c4c5deb1f8949a51` |
| **Animal Crossing: NH** | Linux (`.deb`) | `ACNH-WiiU-Builder-1.5.1-linux-x64.deb` | `6.92 MiB` (`7,260,990 B`) | `982ffea7e2c74726cd2af4425aae70d788d4e02d3671e962a41635a2cb5fe2ae` |
| **Minecraft: Wii U Edition** | macOS (`arm64`) | `Minecraft-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,907 B`) | `e65285272b34a2b90971a657cdb44d44292eb0a81d3b00771defe3e5fab1f1e3` |
| **Minecraft: Wii U Edition** | Windows (`x64`) | `Minecraft-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,227,223 B`) | `9263f72b1e529bfd18b43d57d4a2e7d1b03afc3b810e42450019f3e8611ec47b` |
| **Minecraft: Wii U Edition** | Linux (`.AppImage`) | `Minecraft-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `a89eec875ae7672cba823698c20bac9116e0e52399f74b2e6a777e018981d65d` |
| **Minecraft: Wii U Edition** | Linux (`.deb`) | `Minecraft-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 MiB` (`7,261,806 B`) | `23793a657a0f1953544d2b5a024cf48a6de3794388f2f203c47b4eeb579a28d0` |
| **Buckshot Roulette** | macOS (`arm64`) | `Buckshot-Roulette-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,871 B`) | `f1232082bba392ea0ce5da95eb030183b86439392819c124b6e154a1a1470839` |
| **Buckshot Roulette** | Windows (`x64`) | `Buckshot-Roulette-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,229,940 B`) | `37c4ce51b9a43f604f10e469f04da91721046f9d78f28fe07eddbd519b24677d` |
| **Buckshot Roulette** | Linux (`.AppImage`) | `Buckshot-Roulette-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `f17790efdde2d10ce81ad43adf6fa9d5bad9b3d8701396b95f3939f44a7eb6fa` |
| **Buckshot Roulette** | Linux (`.deb`) | `Buckshot-Roulette-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 MiB` (`7,261,696 B`) | `b10ebb4d8eda78d6e0f4598f5bf5f06c67d601aa772cd37738f420b6629472ae` |
| **Slime Rancher** | macOS (`arm64`) | `Slime-Rancher-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,922 B`) | `d23cfefccb83491ac6216da2d255dfa031afa7b90a6ed7a25ea08d53cf4dc24d` |
| **Slime Rancher** | Windows (`x64`) | `Slime-Rancher-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,230,711 B`) | `1de3e6fede900ca76af3c18fdded81e436469e686aa8ae0bf3e466d715b2d122` |
| **Slime Rancher** | Linux (`.AppImage`) | `Slime-Rancher-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `659734c08981920340c879b3fa7cbfd58466ffaf09f7b251525281383e862cdf` |
| **Slime Rancher** | Linux (`.deb`) | `Slime-Rancher-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 MiB` (`7,261,700 B`) | `0b59c3cf300b60fa46cdf44836dd13d8529389b3a49a9d3b850947ad6feef5fd` |

### Module Layout and IPC Interface

Backend state (`AppState` in `launcher/src-tauri/src/lib.rs`) holds an atomic cancellation flag `cancel_flag: Arc<AtomicBool>` and a mutex `install_lock: Arc<Mutex<()>>` that prevents concurrent installations (`try_lock` returns an error immediately if a lock is already held).

| Module (`launcher/src-tauri/src/`) | Responsibility |
| :--- | :--- |
| `lib.rs` | Plugin setup (`dialog`, `opener`), IPC command registration, `AppState` |
| `catalog.rs` | Concurrent fetching of `launcher-catalog.json` from both domains |
| `mirrors.rs` | Parallel `/ping.txt` probe, 512 KiB speed test, and mirror ranking |
| `drives.rs` | Cross-platform drive enumeration (`sysinfo`), Wii U SD heuristic, free-space calculation, and `eject` |
| `byoa/` | Pure-Rust local copy build engine (`VirtualSource`, BPS1/VCDIFF patcher, clean `.ppack` downloader, `wuhb.rs` & `wup_pack.rs` packagers, `minecraft`, `buckshot`, and `slime_rancher` builders) |
| `acnh_builder/` | Local *Animal Crossing: New Horizons* builder from a Switch `v1.0.0` copy (`kit.rs`, `runner.rs`; ACNH Kit `1.5.1` with bundled static `ffmpeg`/`ffprobe` and console-safe `256×128` Wii U `bootMovie.h264`) |
| `decrypt.rs` | Built-in decryption of locally assembled WUP packages into `<Title>-Decrypted/{code,content,meta}` with Title ID and hash verification (no `otp.bin`/`seeprom.bin` needed) |

Core Tauri IPC commands (`invoke`):

| Command | Purpose |
| :--- | :--- |
| `fetch_catalog` | Returns an array of fetched JSON catalogs for client-side validation |
| `probe_mirrors` | Runs parallel reachability, RTT, and throughput probes on both mirrors (`Vec<MirrorStatus>`) |
| `list_drives` | Scans mounted volumes inside `tokio::task::spawn_blocking` (`Vec<DriveInfo>`) |
| `eject_drive(mount_path)` | Safely unmounts and ejects removable media using OS utilities |
| `byoa_*` / `acnh_build_*` | Inspects the user's game copy, downloads clean patch packs / builder kits with failover, builds `.wuhb` / WUP / decrypted folders locally, and writes them to SD or a chosen folder |
| `open_folder(path)` | Opens the target directory in the OS file manager (`open`, `explorer`, `xdg-open`) |

---

## 2. Local Build Architecture and Data Flow (BYOA)

```mermaid
flowchart TD
    UI["React 19 UI (App / ByoaModal / AcnhBuilderPanel)"] -->|"invoke('fetch_catalog')"| Cat["catalog.rs: parhelio.ru and global.parhelio.ru in parallel"]
    Cat --> Verify["catalog.ts: validation, selection by updatedAt, local cache"]
    Verify --> UI
    UI -->|"invoke('list_drives')"| Drv["drives.rs: sysinfo + OS rules + Wii U SD heuristic"]
    UI -->|"User game copy"| Src["VirtualSource: folder / .wua / .wuhb / .wud / NSP / XCI / PC"]
    Mir["mirrors.rs: /ping.txt + Range 512 KiB speed probe"] -->|"Auto mirror selection"| Pack["Clean .ppack / builder kit (Cloud.ru / R2, SHA-256)"]
    Src --> Engine["byoa/ & acnh_builder/: BPS1/VCDIFF patching + asset assembly"]
    Pack --> Engine
    Engine -->|"Format == wuhb"| Wuhb["wuhb.rs -> sd:/wiiu/apps/ (sync_all)"]
    Engine -->|"Format == wup"| Wup["wup_pack.rs (rayon) -> sd:/install/<Title>/ (sync_all)"]
    Engine -->|"Cemu / Decrypted"| Dec["decrypt.rs -> <Title>-Decrypted/{code,content,meta}"]
```

---

## 3. 8-Stream HTTP Range Downloader, Live Benchmark, and Failover

To fetch clean BYOA patch packs and runtime kits (containing zero original game files), the launcher and standalone builders use two Parhelio cloud mirrors (`https://parhelio-dl.s3.cloud.ru` and `https://dl.parhelio.ru`).

### Live Mirror Benchmark (`mirrors.rs`)

`probe_all_mirrors()` tests both mirrors concurrently (`join_all`) in two stages:

1. **Reachability and RTT check:** issues `GET /ping.txt` (`PING_TIMEOUT = 2500 ms`, `connect_timeout = 2000 ms`). A mirror is considered reachable only on HTTP 2xx with a response body starting with `ok`.
2. **Throughput probe:** if the ping succeeds, a request with `Range: bytes=0-524287` (`512 KiB`, `SPEED_PROBE_TIMEOUT = 3500 ms`) is sent against a reference object (`/releases/Kraken-0.4.0.pkg`). Once at least `16,384 B` are received, `speed_mbps` is computed and rounded to `0.1 Mbps`.

The recommended mirror (`mark_recommended`) is selected by `compare_mirror_quality`: higher `speed_mbps` wins, with lower `latency_ms` breaking ties or applying when throughput measurement is unavailable. The launcher caches the mirror ordering for five minutes. If the primary source is unavailable, the downloader falls back to the secondary mirror.

### Multi-Stream Downloads and Positioned Writes (`downloader.rs`)

Before transfer starts, `probe_remote_file` determines file size and byte-range support: it first sends a `HEAD` request (`8 s` timeout) checking `Accept-Ranges: bytes` and `Content-Length`; if headers are missing or `HEAD` is blocked, it performs a 1-byte `GET` with `Range: bytes=0-0` and parses `Content-Range` (`bytes 0-0/<total>`).

| `downloader.rs` Parameter | Value | Engineering Purpose |
| :--- | :--- | :--- |
| `NUM_STREAMS` | `8` | Number of concurrent async workers (`tokio::spawn`) |
| `CHUNK_SIZE` | `8 MiB` | Segment size in the shared `VecDeque<ChunkTask>` queue |
| `MIN_MULTISTREAM_SIZE` | `16 MiB` | Threshold for enabling 8-stream mode (smaller files use 1 stream) |
| `WRITE_BUFFER_THRESHOLD` | `512 KiB` | Batch buffer size flushed via `spawn_blocking` to reduce context switches |
| `MAX_RETRIES_PER_CHUNK` | `8` | Retry budget per 8 MiB segment with linear backoff (`250 ms × attempt`) |
| `FAILOVER_AFTER_CONSECUTIVE_FAILURES` / `LOCAL_FAILURES_BEFORE_SWITCH` | `3` / `2` | Consecutive failure thresholds for bidirectional mirror rotation (reset on every completed chunk) |
| `PROGRESS_INTERVAL` / `SPEED_WINDOW` | `120 ms` / `2500 ms` | Progress event interval (clamped `<= 99%` until all chunks finish) and sliding window for speed and ETA |

In multi-stream mode, the temporary file is pre-allocated with `file.set_len(total_bytes)`. Writes go through the `PositionedFile` wrapper:

- On **Unix (macOS / Linux)**, `std::os::unix::fs::FileExt::write_all_at` (`pwrite` syscall) lets all 8 workers write non-overlapping byte ranges without a user-space mutex.
- On **Windows**, an `Arc<std::sync::Mutex<File>>` serializes `seek` + `write_all`.

### Bidirectional Failover Without Progress Loss

If a segment on the active mirror hits a stream drop, read timeout (`12 s`), or HTTP error, any bytes already buffered in `write_buf` are flushed to disk with `Content-Range` validation and `written_in_chunk` is preserved. All requests explicitly send `Accept-Encoding: identity` with `.no_gzip()` disabled so truncated streams never fail in a gzip decoder.

Consecutive failure counts are tracked per mirror and **reset to `0` after every completed 8 MiB chunk**. Once a mirror hits `LOCAL_FAILURES_BEFORE_SWITCH = 2` consecutive errors on a segment (or `FAILOVER_AFTER_CONSECUTIVE_FAILURES = 3` consecutively across workers), the downloader **bidirectionally** rotates `active_mirror_idx` via `(mirror_idx + 1) % mirrors.len()` — allowing workers to recover back to the healthier mirror if the secondary mirror stalls:

```rust
let next_idx = (mirror_idx + 1) % mirrors.len();
let _ = active_mirror_idx.compare_exchange(
    mirror_idx,
    next_idx,
    Ordering::SeqCst,
    Ordering::Relaxed,
);
```

The retry for that segment — and every subsequent segment across all 8 workers — targets the next mirror, resuming at exact offset `chunk.start + written_in_chunk`, while active download progress stays clamped at `<= 99%` until every chunk is flushed to disk. If the server does not advertise `Accept-Ranges`, the downloader transparently falls back to `download_single_stream`, cycling through mirrors in order.

---

## 4. SD/USB Detection, Target Modes, and Streaming Extraction

### Cross-Platform Drive Detection (`drives.rs`)

`list_drives()` enumerates volumes via `sysinfo::Disks` and filters out system mounts according to OS rules:

| OS | Included Volumes | Excluded Volumes | Safe Eject (`eject_drive`) |
| :--- | :--- | :--- | :--- |
| **macOS** | `/Volumes/*` and `sys_removable` | `/`, `/System/`, `/private/`, `/dev`, `TimeMachine`, `devfs`, `autofs` | `diskutil eject <mount_path>` |
| **Linux** | `/run/media/*`, `/media/*`, `/mnt/*`, and `sys_removable` | `tmpfs`, `squashfs`, `overlay`, `proc`, `sysfs`, `devtmpfs`, `fuse.portal` | `findmnt -n -o SOURCE` → `udisksctl unmount -b` + `udisksctl power-off -b` (fallback `umount`) |
| **Windows** | Removable and non-system drive letters | Fixed system volume `C:\` | PowerShell COM `Shell.Application`: `Namespace(17).ParseName('<X>:').InvokeVerb('Eject')` |

For each discovered volume, `is_likely_wiiu_sd` evaluates true when `wiiu/apps` (or `wiiu/`), `install/`, or a FAT-family filesystem (`fat`, `msdos`) is detected. Drives are sorted so probable Wii U SD cards with existing markers always appear first.

### Free Space Checks, Output Modes, and Sequential SD Writes

Before starting a local build, the `byoa/` engine verifies free space on both the destination volume and the temporary working directory, and automatically cleans up temporary files on cancellation or error.

| Output Format | On Wii U SD Card | In Custom Folder |
| :--- | :--- | :--- |
| **Aroma (`.wuhb`)** | `<root>/wiiu/apps/<Title>.wuhb` | `<folder>/<Title>.wuhb` |
| **WUP Installer** | `<root>/install/<wupFolderName>/` | `<folder>/<wupFolderName>/` |
| **Decrypted folder (Cemu)** | — | `<folder>/<Title>-Decrypted/{code,content,meta}` |

Because SD cards (especially under FAT32) degrade sharply under random concurrent writes, packaging happens on local storage (including `rayon`-parallel WUP encryption), while writing final outputs to SD cards runs sequentially with explicit `sync_all()` flushes and without macOS metadata junk (`._*`, `.DS_Store`).

### BYOA Local Building (`v1.5.1`), WUP Decryption, and Release History

- **BYOA Hardening, 4 Standalone Builders & ACNH Kit `1.5.1` (`v1.5.1`):** direct downloads of prebuilt WUP/WUHB game archives are completely removed from the catalog, launcher UI, and website; all 4 ready Wii U ports (*Animal Crossing: NH*, *Minecraft: Wii U Edition*, *Buckshot Roulette*, *Slime Rancher*) build locally via the unified launcher or 4 dedicated standalone builders ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders), including Linux `.deb`). `v1.5.1` ships ACNH Kit `1.5.1` with bundled static `ffmpeg` + `256×128` Wii U `bootMovie.h264`, strict Fast Runtime Update & `ffmpeg` cache validation, WUP key guard, `1×` progress accounting, and modal-local output target selection.
- **Bidirectional failover & large-download resilience (`v1.2.5`, `downloader.rs`):** fixes `Stream interrupted: error decoding response body` on interrupted large downloads. Adds per-mirror consecutive failure reset on every completed chunk, bidirectional `(idx + 1) % len` mirror rotation, `.no_gzip()` + `Accept-Encoding: identity`, `12 s` read timeout, `Content-Range` offset validation, and `<= 99%` progress clamping until all chunks complete.
- **WUP decryption (`v1.2.4`, `decrypt.rs`):** under **Choose path**, users can enable **Decrypt contents** — after building the WUP package locally, the launcher verifies Title ID and checksums and outputs `<Name>-Decrypted/{code,content,meta}` (ready for Cemu). Console `otp.bin` and `seeprom.bin` dumps are not needed; existing output folders are protected against overwrite, and temporary folders are cleaned up on cancellation or error.
- **Updated brand mark (`v1.2.3`):** the header adopts the 03 Fold brand mark (`mark.svg`), theme-adaptive `favicon.svg`, and updated desktop icons (`app-icon.svg` → `icon.icns` / `icon.ico`).
- **Queue UX and SD detection (`v1.2.2`):** on macOS, physical SD cards (including built-in card readers) are detected via `diskutil list -plist physical`; completed items include a direct open-folder action across all 6 UI languages.

---

## 5. Dynamic Catalog and Fallback Chain

`public/launcher-catalog.json` is published alongside the website. It lists available games, installation packages, and support links, with each deployment stamping a new UTC `updatedAt` timestamp.

1. The native launcher queries both Parhelio domains concurrently (`2 s` connect timeout, `5 s` total timeout per request, `512 KiB` response size cap).
2. The client validates the schema and URL format, selects the valid response with the newest `updatedAt`, and persists it to local storage.
3. When launched offline, the launcher uses the last cached copy; if the cache is empty, it falls back to the JSON bundled at build time. The current catalog remains interactive while background refreshes run.
4. Refreshes trigger automatically on startup, every five minutes while the window is open, and when network connectivity returns. A manual refresh button is also available in the header.

---

## 6. CI Matrix and macOS Code Signing

The build pipeline is defined in `.github/workflows/build-launcher.yml` (triggered on `push` to `main` matching `launcher/**` and manual `workflow_dispatch`).

| GitHub Actions Runner | Rust Target | Tauri Bundle | Normalized Artifact |
| :--- | :--- | :--- | :--- |
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.5.1-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.5.1-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage`, `deb` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`) | `Parhelio-Launcher-1.5.1-linux-x64.AppImage`, `Parhelio-Launcher-1.5.1-linux-x64.deb` + `.sha256` |

:::info Role of GitHub Actions
GitHub Actions is used **solely as a build farm** (artifacts are retained for 30 days for maintainer retrieval). After compilation, installers are uploaded to Cloud.ru and Cloudflare R2 mirrors via `rclone`; all download links on the website point exclusively to Parhelio mirrors.
:::

### macOS Signing and Gatekeeper Quarantine Removal

The project does not hold a paid Apple Developer ID certificate or Notarization. On Apple Silicon, a linker-generated signature on the bare binary is insufficient for `.app` bundle integrity, so the CI normalization step re-signs the entire bundle with a deep ad-hoc signature binding `Info.plist` and `CodeResources`:

```bash
xattr -cr "$APP_BUNDLE"
codesign --force --deep --sign - --identifier "ru.parhelio.launcher" "$APP_BUNDLE"
codesign --verify --deep --strict --verbose=2 "$APP_BUNDLE"
```

When a `.dmg` is downloaded through a browser, macOS attaches the `com.apple.quarantine` extended attribute, causing Gatekeeper to block an unnotarized ad-hoc bundle. After dragging the app into `/Applications`, quarantine can be cleared with a single command:

```bash
xattr -cr "/Applications/Parhelio Launcher.app"
```
