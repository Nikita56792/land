---
id: parhelio-launcher
title: "Parhelio Launcher: Native Rust + Tauri v2 Core, HTTP Range, and SD Writing"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Architecture of the cross-platform Parhelio Launcher v1.2.5: 8-stream downloader with bidirectional failover, SD/USB auto-detection, streaming WUP extraction and decryption, macOS signing, and CI matrix."
---

# Parhelio Launcher: Native Rust + Tauri v2 Core, HTTP Range, and SD Writing

**Parhelio Launcher** (`v1.2.5`, bundle identifier `ru.parhelio.launcher`) is a native cross-platform desktop application for downloading Nintendo Wii U ports from Parhelio mirrors, laying them out cleanly onto an SD card, or optionally decrypting WUP packages into a local directory.

The launcher eliminates common manual installation mistakes (picking the wrong directory `wiiu/apps` vs. `install`, nested `install/install/` paths, unflushed SD write caches, macOS junk metadata files) and replaces single-stream browser downloads with an 8-stream HTTP Range client featuring automatic mirror failover.

**Source code:** [github.com/Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher) (MIT License).

---

## 1. Rust + Tauri v2 Architecture

The application is split between a thin user interface rendered in the OS WebView and an asynchronous native Rust core (`edition = "2021"`).

| Layer | Directory | Dependencies and Parameters |
| :--- | :--- | :--- |
| **UI (WebView)** | `launcher/src/` | React `19.1`, TypeScript `5.8`, Vite `6.3`, `lucide-react`, `@tauri-apps/api` `2.5`, `@tauri-apps/plugin-dialog` `2.2`, `@tauri-apps/plugin-opener` `2.2` |
| **Core (Native)** | `launcher/src-tauri/` | Tauri `v2`, `tokio` (`full`), `reqwest` `0.12` (`rustls-tls`, `stream`, `gzip`, `json`), `zip` `2` (`deflate`), `sysinfo` `0.33`, `sha2` `0.10`, `serde` / `serde_json` |
| **Window & Bundle** | `launcher/src-tauri/tauri.conf.json` | `productName: "Parhelio Launcher"`, `identifier: "ru.parhelio.launcher"`, `1180×760` (`minWidth: 940`, `minHeight: 620`) |
| **Build Profile** | `launcher/src-tauri/Cargo.toml` | `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` |

### Release Artifact Sizes (`v1.2.5`)

Using the system WebView (WKWebView on macOS, WebView2 on Windows) instead of bundling Chromium keeps native installers in the single-digit megabyte range:

| Platform | Architecture & Format | Filename in `/releases/` | Exact Size | SHA-256 | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **macOS** | `aarch64` `.dmg` (UDZO) | `Parhelio-Launcher-1.2.5-macos-arm64.dmg` | `4.65 MB` (`4,876,958 B`) | `f08759e2ef7c208384aaad70e674675c6300bf5e8be83ab7521d8e3735fd545d` | System WKWebView, ad-hoc `codesign --deep` |
| **Windows** | `x86_64` NSIS `.exe` | `Parhelio-Launcher-1.2.5-windows-x64.exe` | `3.72 MB` (`3,902,105 B`) | `9d6ed355e6fb37003442d1036bf77b90dc691f018bd2a777ed22a8389b97362b` | System WebView2 |
| **Linux** | `x86_64` `.AppImage` | `Parhelio-Launcher-1.2.5-linux-x64.AppImage` | `79.8 MB` (`83,716,600 B`) | `3476a028f31fc63083ab8a24d52c4577018e369764c5726e83cf473e112493ff` | Self-contained bundle with embedded WebKitGTK / GTK libraries |

### Module Layout and IPC Interface

Backend state (`AppState` in `launcher/src-tauri/src/lib.rs`) holds an atomic cancellation flag `cancel_flag: Arc<AtomicBool>` and a mutex `install_lock: Arc<Mutex<()>>` that prevents concurrent installations (`try_lock` returns an error immediately if a lock is already held).

| Module (`launcher/src-tauri/src/`) | Responsibility |
| :--- | :--- |
| `lib.rs` | Plugin setup (`dialog`, `opener`), registration of 8 IPC commands, `AppState` |
| `catalog.rs` | Concurrent fetching of `launcher-catalog.json` from both domains |
| `mirrors.rs` | Parallel `/ping.txt` probe, 512 KiB speed test, and mirror ranking |
| `drives.rs` | Cross-platform drive enumeration (`sysinfo`), Wii U SD heuristic, free-space calculation, and `eject` |
| `downloader.rs` | 8-stream HTTP Range downloader, `PositionedFile`, failover, and progress telemetry |
| `installer.rs` | Pre-flight checks, `.wuhb` copy, streaming WUP extraction with Zip-Slip protection, and decryption dispatch |
| `decrypt.rs` | Built-in decryption of Parhelio WUP packages into `<Title>-Decrypted/{code,content,meta}` with Title ID and hash verification (no `otp.bin`/`seeprom.bin` needed) |

Registered Tauri IPC commands (`invoke`):

| Command | Signature & Purpose |
| :--- | :--- |
| `fetch_catalog` | Returns an array of fetched JSON payloads for client-side validation |
| `probe_mirrors` | Runs parallel reachability, RTT, and throughput probes on both mirrors (`Vec<MirrorStatus>`) |
| `list_drives` | Scans mounted volumes inside `tokio::task::spawn_blocking` (`Vec<DriveInfo>`) |
| `eject_drive(mount_path)` | Safely unmounts and ejects removable media using OS utilities |
| `install_package(request)` | Acquires `install_lock`, downloads the package to a temp file, and installs it to the target drive |
| `cancel_install()` | Sets `cancel_flag` (`Ordering::SeqCst`) to abort workers immediately and clean up temp files |
| `check_installed(target_path, target_mode)` | Scans the selected destination for already-installed catalog packages |
| `open_folder(path)` | Opens the target directory in the OS file manager (`open`, `explorer`, `xdg-open`) |

Progress updates are pushed to the frontend via the `install-progress` (`InstallProgress`) event every `120 ms` across phases `connecting`, `downloading`, `copying`, `extracting`, `verifying`, `done`, `cancelled`, and `error`.

---

## 2. Installation Architecture and Data Flow

```mermaid
flowchart TD
    UI["React 19 UI (launcher/src/App.tsx)"] -->|"invoke('fetch_catalog')"| Cat["catalog.rs: parhelio.ru and global.parhelio.ru in parallel"]
    Cat --> Verify["catalog.ts: validation, selection by updatedAt, local cache"]
    Verify --> UI
    DL -->|"Auto mirror selection"| Mir["mirrors.rs: /ping.txt + Range 512 KiB speed probe"]
    UI -->|"invoke('list_drives')"| Drv["drives.rs: sysinfo + OS rules + Wii U SD heuristic"]
    UI -->|"invoke('install_package')"| Inst["installer.rs: install_lock + free space check (+32 MiB)"]
    Inst -->|"Step 1"| DL["downloader.rs: 8 workers x 8 MiB HTTP Range + failover"]
    DL -->|"Cloud.ru / Cloudflare R2"| Tmp["Local temp file ($TMPDIR/parhelio-launcher/*.part)"]
    Tmp -->|"Format == wuhb"| Copy["4 MiB sequential copy -> .tmp -> sync_all() -> rename"]
    Tmp -->|"Format == wup"| Unzip["2-pass ZipArchive -> Zip-Slip & junk filter -> 4 MiB extract -> sync_all()"]
    Copy -->|"emit('install-progress', 120ms)"| UI
    Unzip -->|"emit('install-progress', 120ms)"| UI
    Copy --> SD["Target SD / Folder (wiiu/apps/ or install/)"]
    Unzip --> SD
```

---

## 3. 8-Stream HTTP Range Downloader, Live Benchmark, and Failover

The launcher downloads binaries exclusively from two Parhelio cloud mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<fileName>` and `https://dl.parhelio.ru/releases/<fileName>`).

### Live Mirror Benchmark (`mirrors.rs`)

`probe_all_mirrors()` tests both mirrors concurrently (`join_all`) in two stages:

1. **Reachability and RTT check:** issues `GET /ping.txt` (`PING_TIMEOUT = 2500 ms`, `connect_timeout = 2000 ms`). A mirror is considered reachable only on HTTP 2xx with a response body starting with `ok`.
2. **Throughput probe:** if the ping succeeds, a request with `Range: bytes=0-524287` (`512 KiB`, `SPEED_PROBE_TIMEOUT = 3500 ms`) is sent against a reference object (`/releases/Kraken-0.4.0.pkg` or `/releases/BuckshotRoulette.wuhb`). Once at least `16,384 B` are received, `speed_mbps` is computed and rounded to `0.1 Mbps`.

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

### Free Space Checks and Three Target Modes (`installer.rs`)

Before downloading, `install_package()` verifies free space via `available_space_for_path()` on both the **target drive** and the **system drive** (for the temporary `$TMPDIR/parhelio-launcher/*.part` file), requiring `size_bytes + 32 MiB` (`SAFETY_SPACE_MARGIN_BYTES`). When updating an existing `.wuhb`, its current size is deducted from the required free space. The temporary file is wrapped in an RAII `TempFileGuard` that guarantees cleanup on cancellation or error.

Destination modes (`resolve_destination`):

| UI Mode (`TargetMode`) | `.wuhb` Format | `WUP (.zip)` Format |
| :--- | :--- | :--- |
| `sd_auto` ("Auto SD") | `<root>/wiiu/apps/<fileName>` | Extracted into `<root>/install/` |
| `custom_apps` (`wiiu/apps`) | `<folder>/<fileName>` | Extracted into `<folder>` (override) |
| `custom_install` (`install`) | `<folder>/<fileName>` (override) | Extracted into `<folder>` |

The Rust layer also supports strict `custom_wuhb_dir` and `custom_wup_dir` modes that return an error on format mismatch, while `validate_file_name` rejects path separators, `..`, and null bytes.

### Sequential `.wuhb` Writes and Safe WUP Extraction

Because SD cards (especially under FAT32) suffer severe throughput degradation under concurrent random writes, downloads run 8-way into local temporary storage, while writes to the SD card are always **sequential single-stream** using a `4 MiB` buffer (`IO_BUFFER_SIZE`):

- **`.wuhb` (`copy_wuhb_to_destination`):** any previous copy is removed upfront (preventing out-of-space errors on nearly full SD cards), the new file is written to `*.wuhb.parhelio.tmp`, `writer.sync_all()` flushes OS buffers to flash, and an atomic `fs::rename` commits the file.
- **WUP `.zip` (`extract_wup_zip_to_destination`):** runs in two passes. On pass 1, every `ZipArchive` entry is validated by `sanitize_zip_entry_path`:
  - **Zip-Slip defense:** rejects absolute paths (leading `/`), Windows drive prefixes (`C:`), parent traversals `..`, null bytes `\0`, and any path component other than `Component::Normal`.
  - **Junk filtering:** ignores entries under `__MACOSX/`, as well as `.DS_Store`, `Thumbs.db`, and AppleDouble `._*` files.
  - **Double `install/install/` guard:** if the destination directory ends with `install` and archive entries start with `install/<Title>/...`, the leading `install` segment is stripped automatically.
  - **Bare-file wrapping:** if an archive places WUP files directly at the root without a title folder, they are automatically wrapped in the catalog's `wup_folder_name` subdirectory.
  - On pass 2, files are extracted using a `4 MiB` buffer, calling `out_file.sync_all()` after each file.

### Built-In WUP Decryption and `v1.2.2–1.2.5` Updates

- **Bidirectional failover & large-download resilience (`v1.2.5`, `downloader.rs`):** fixes `Stream interrupted: error decoding response body` near the end of multi-gigabyte archives (such as the 3.54 GB Animal Crossing WUP). Adds per-mirror consecutive failure reset on every completed chunk, bidirectional `(idx + 1) % len` mirror rotation, `.no_gzip()` + `Accept-Encoding: identity`, `12 s` read timeout, `Content-Range` offset validation, and `<= 99%` progress clamping until all chunks complete.
- **WUP decryption (`v1.2.4`, `decrypt.rs`):** under **Choose path**, users can enable **Decrypt contents** — the launcher downloads the standard WUP archive from the catalog, verifies Title ID and checksums, and outputs `<Name>-Decrypted/{code,content,meta}` (ready for Cemu). Console `otp.bin` and `seeprom.bin` dumps are not needed; existing output folders are protected against overwrite, and temporary folders are cleaned up on cancellation or error.
- **Updated brand mark (`v1.2.3`):** the header adopts the 03 Fold brand mark (`mark.svg`), theme-adaptive `favicon.svg`, and updated desktop icons (`app-icon.svg` → `icon.icns` / `icon.ico`).
- **Queue UX and SD detection (`v1.2.2`):** on macOS, physical SD cards (including built-in card readers) are detected via `diskutil list -plist physical`; completed items include a direct open-folder action, and active downloads collapse settings and auto-scroll to the active item across all 6 UI languages.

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
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.2.5-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.2.5-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`) | `Parhelio-Launcher-1.2.5-linux-x64.AppImage` + `.sha256` |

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
