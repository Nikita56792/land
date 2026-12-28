---
id: parhelio-launcher
title: "Parhelio Launcher 1.5.3 & Standalone Builders: BYOA Rust + Tauri v2 Core and SD Writing"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Architecture of Parhelio Launcher 1.5.3 and the 4 Standalone Wii U Builders: local BYOA builds from your own game copies, clean patch-pack downloads with failover, SD/USB auto-detection, WUP packaging and decryption, macOS signing, and CI matrix."
---

# Parhelio Launcher 1.5.3 & Standalone Builders: BYOA Rust + Tauri v2 Core and SD Writing

**Parhelio Launcher** (`v1.5.3`, bundle identifier `ru.parhelio.launcher`) is a native cross-platform desktop application for **building Nintendo Wii U ports locally from your own legally owned game copies (BYOA)**, writing them cleanly onto a Wii U SD card, or optionally decrypting WUP outputs for Cemu.

If you only need a single port, **4 dedicated Standalone Builders `1.5.3`** (for *Animal Crossing: New Horizons*, *Minecraft: Wii U Edition*, *Buckshot Roulette*, and *Slime Rancher*) are published alongside the launcher on the exact same Rust core. Neither the launcher nor the website **distributes prebuilt WUP/WUHB game archives** — mirrors serve only clean patch packs and runtime kits containing zero copyrighted game assets.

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

### Release Artifacts (`v1.5.3`)

Using the system WebView (WKWebView on macOS, WebView2 on Windows) instead of bundling Chromium keeps native installers lightweight across all 3 desktop OSes. Exact verified sizes and `SHA-256` checksums for all 20 `v1.5.3` GUI installers are listed below (also published in `SHA256SUMS.txt` on GitHub Releases: [parhelio-launcher `v1.5.3`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.3) and [parhelio-builders `v1.5.3`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.3)).

#### Parhelio Launcher (`v1.5.3` — All Ports in One App)

| Platform | Filename in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.3-macos-arm64.dmg` | `6.22 MiB` (`6,517,118 B`) | `f46898be9d61652df0aed1b04149ce491ce031e5dd3ed93c2b9c4fba645c581c` |
| **Windows** (`x64` NSIS `.exe`) | `Parhelio-Launcher-1.5.3-windows-x64.exe` | `5.04 MiB` (`5,287,099 B`) | `3d54d2986fbb375f672575df61e50ac1196d97ccc48413d30dbd1b1b003ca7dc` |
| **Linux (AppImage)** (`x64` `.AppImage`) | `Parhelio-Launcher-1.5.3-linux-x64.AppImage` | `81.46 MiB` (`85,416,440 B`) | `5eaad5791c236d10e1a45a82d46b6b15b3c4f187b6b1c35bd26e475eea06c370` |
| **Linux (Debian/Ubuntu)** (`x64` `.deb`) | `Parhelio-Launcher-1.5.3-linux-x64.deb` | `6.99 MiB` (`7,331,324 B`) | `4bc36d89a49e9bc07ddebbdf9313c544fe1912fd448d9ed80d161d606a862026` |

#### 4 Standalone Builders (`v1.5.3` — [Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.3))

| Game | Platform | Filename in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- | :--- |
| **Animal Crossing: NH** | macOS (`arm64`) | `ACNH-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,506,645 B`) | `ecfca0c0e872bc4734d36a0ed70dcd6ecd2d5a9354ee9628aee35cb1c68dda1d` |
| **Animal Crossing: NH** | Windows (`x64`) | `ACNH-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,276,320 B`) | `40383493adfc65fe942fadcccc68d7135fc0cf88027ac1c890312838048953f7` |
| **Animal Crossing: NH** | Linux (`.AppImage`) | `ACNH-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,395,960 B`) | `87304501856cd4bb83555228c3ec64466b69fa912ab3d8f507b1e135c4dfb84e` |
| **Animal Crossing: NH** | Linux (`.deb`) | `ACNH-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,319,456 B`) | `7ebe6f18c671a86c705169e5a6526efd25aac7b666fdbf0ec131aac1970577d5` |
| **Minecraft: Wii U Edition** | macOS (`arm64`) | `Minecraft-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,509,016 B`) | `4b401224bd73a8ba3e0d547fd7d0ab4033cc94444a63f23e9dc3624d8392a138` |
| **Minecraft: Wii U Edition** | Windows (`x64`) | `Minecraft-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,277,552 B`) | `588c2a6ea6352d8cbcd776b409c61271aaf178f5ed57a7fb587be171cf457871` |
| **Minecraft: Wii U Edition** | Linux (`.AppImage`) | `Minecraft-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `98efbc25273189f5a08803ab0c7622e772abf49c2f42fe79ce68260e6542931b` |
| **Minecraft: Wii U Edition** | Linux (`.deb`) | `Minecraft-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,322,170 B`) | `9b2ec8bd4c8554f7c95c4a353fa2e021eaa8c056199daa1cc5067639d6e62082` |
| **Buckshot Roulette** | macOS (`arm64`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,508,869 B`) | `13fad2d7dfece31d15ce33d072d560b53c3ebeff42e5be2972b0c28e34e6aa7d` |
| **Buckshot Roulette** | Windows (`x64`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,276,932 B`) | `e675882fd1938a6fdb56be7ad6e80ad0142bab0f9f46684006109c7664b17c3b` |
| **Buckshot Roulette** | Linux (`.AppImage`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `105bc280b5683219beb33c45181454143e5e5064a40ea225032e0a24b15bc85f` |
| **Buckshot Roulette** | Linux (`.deb`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,322,000 B`) | `311a5860bfe86c815b08ff5e3b377d257dd705bb80ad56a4695b5b12e02107e2` |
| **Slime Rancher** | macOS (`arm64`) | `Slime-Rancher-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,509,026 B`) | `d12f170dffffda28890c2e210d36deec8ff861f1f3b48bd7195df97b02ad6714` |
| **Slime Rancher** | Windows (`x64`) | `Slime-Rancher-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,276,466 B`) | `d81f61b54444b75fc0dec8b69caea199b732b3f79f0cf74c357d1cfcc531ad2c` |
| **Slime Rancher** | Linux (`.AppImage`) | `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `67c5a3b744429ffb0338fc8c1469c4af491efc629c123a77f9499337e3ef0bab` |
| **Slime Rancher** | Linux (`.deb`) | `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,322,204 B`) | `47a49da26366a8c679099c9f4d6bc6bb686538d651bae6d2fe29b6ef459e20d1` |

### Module Layout and IPC Interface

Backend state (`AppState` in `launcher/src-tauri/src/lib.rs`) holds an atomic cancellation flag `cancel_flag: Arc<AtomicBool>` and a mutex `install_lock: Arc<Mutex<()>>` that prevents concurrent installations (`try_lock` returns an error immediately if a lock is already held).

| Module (`launcher/src-tauri/src/`) | Responsibility |
| :--- | :--- |
| `lib.rs` | Plugin setup (`dialog`, `opener`), IPC command registration, `AppState` |
| `catalog.rs` | Concurrent fetching of `launcher-catalog.json` from both domains |
| `mirrors.rs` | Parallel `/ping.txt` probe, 512 KiB speed test, and mirror ranking |
| `drives.rs` | Cross-platform drive enumeration (`sysinfo`), Wii U SD heuristic, free-space calculation, and `eject` |
| `byoa/` | Pure-Rust local copy build engine (`VirtualSource`, BPS1/VCDIFF patcher, clean `.ppack` downloader, `wuhb.rs` & `wup_pack.rs` packagers, `minecraft`, `buckshot`, and `slime_rancher` builders) |
| `acnh_builder/` | Local *Animal Crossing: New Horizons* builder from a Switch `v1.0.0` copy (`kit.rs`, `runner.rs`; ACNH Kit `1.5.2` / `W.10.5` with bundled static `ffmpeg`/`ffprobe`, fixed `bootMovie.h264` eliminating Wii U Error `157-9999`, and 8 GB SD card support) |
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
2. **Throughput probe:** if the ping succeeds, a request with `Range: bytes=0-524287` (`512 KiB`, `SPEED_PROBE_TIMEOUT = 3500 ms`) is sent against a reference object (`/releases/byoa/buckshot-wiiu-clean-v55.ppack` or `/releases/byoa/minecraft-dualscreen-v688.ppack`). Once at least `16,384 B` are received, `speed_mbps` is computed and rounded to `0.1 Mbps`.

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

### BYOA Local Building (`v1.5.3`), WUP Decryption, and Release History

- **Slime Rancher `v46` & Metadata Update (`v1.5.3`):** *Slime Rancher* `v46` (`962,473,700` B / `917.9 MiB`, SHA-256 `689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94`) fixes the intermittent infinite boot hang after the Monomi Park logo on retail Wii U (`splashFadeInWaitTime = 0.0f` causing `0/0 = NaN` in `CompanyLogoScene::Update()` State 5 when `Time.deltaTime == 0`) and restores the missing "Slime Rancher" logo on the loading screen by waiting 3 VSync-paced frames in `StandaloneStart` before synchronous `MainMenu` load; Parhelio Launcher and all 4 standalone builders are updated to `v1.5.3` while preserving all `v1.5.2` fixes.
- **WUP Reliability Fixes, Uncached Readback & ACNH Kit `1.5.2` (`v1.5.2`):** ACNH Kit `1.5.2` (`W.10.5`) fixes `bootMovie.h264` to eliminate Wii U Error `157-9999` on console and adds 8 GB SD card support; *Minecraft* adds deterministic FST ordering and uncached cryptographic readback verification; *Buckshot Roulette* and *Slime Rancher* add uncached readback verification and automatic cleanup of macOS `._*` metadata files.
- **BYOA Hardening & 4 Standalone Builders (`v1.5.1`):** direct downloads of prebuilt WUP/WUHB game archives were completely removed from the catalog, launcher UI, and website; all 4 ready Wii U ports (*Animal Crossing: NH*, *Minecraft: Wii U Edition*, *Buckshot Roulette*, *Slime Rancher*) build locally via the unified launcher or 4 dedicated standalone builders ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders), including Linux `.deb`), adding bundled static `ffmpeg`, strict Fast Runtime Update & cache validation, WUP key guard, `1×` progress accounting, and modal-local output target selection.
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
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.5.3-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.5.3-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage`, `deb` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`) | `Parhelio-Launcher-1.5.3-linux-x64.AppImage`, `Parhelio-Launcher-1.5.3-linux-x64.deb` + `.sha256` |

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
