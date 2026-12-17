---
id: parhelio-launcher
title: "Parhelio Launcher: Native Rust + Tauri v2 Core, Local Copy Build Engine, and SD Writing"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Architecture of the cross-platform Parhelio Launcher v1.4.1: pure-Rust local copy build engine, clean-room ACNH builder and standalone ACNH Wii U Builder app, self-contained 3-OS kits (macOS/Windows/Linux) with portable Python 3.12, clean .ppack mirrors, 8-stream HTTP Range downloader with failover, SD/USB auto-detection, macOS signing, and ubuntu-22.04 CI matrix."
---

# Parhelio Launcher: Native Rust + Tauri v2 Core, Local Copy Build Engine, and SD Writing

**Parhelio Launcher** (`v1.4.1`, bundle identifier `ru.parhelio.launcher`) is a native cross-platform desktop application for building Nintendo Wii U ports locally from a user's own legal game copy and writing them cleanly onto an SD card or output folder.

In `v1.4.1`, the clean-room *Animal Crossing: New Horizons* builder (`acnh_builder/` + standalone `ACNH Wii U Builder 1.4.1`) ships fully self-contained across all three operating systems (**macOS arm64**, **Windows x64**, **Linux x64**): bundled portable Python 3.12.10 with 6 pinned wheels (`unicorn`, `etcpak`, `lz4`, `numpy`, `Pillow`, `zstandard`), automatic kit preflight/self-repair, scrubbed `PYTHONNOUSERSITE=1` execution, `sevenz-rust2` (`bzip2`/`zstd`) and `deflate64`/`zstd` ZIP support, `titlekek`-decrypted `title.keys`, Windows `\\?\` long paths, active-build close guard, and background ACNH builds inside the main launcher — alongside full *Buckshot Roulette* parity, `otp.bin` auto-discovery, 6-language localization, Cargo `cli-bins` separation, and `ubuntu-22.04` (`glibc 2.35`) Linux AppImages.

---

## 1. Rust + Tauri v2 Architecture

The application is split between a thin user interface rendered in the OS WebView and an asynchronous native Rust core (`edition = "2021"`).

| Layer | Directory | Dependencies and Parameters |
| :--- | :--- | :--- |
| **UI (WebView)** | `launcher/src/` | React `19.1`, TypeScript `5.8`, Vite `6.3`, `lucide-react`, `@tauri-apps/api` `2.5`, `@tauri-apps/plugin-dialog` `2.2`, `@tauri-apps/plugin-opener` `2.2` |
| **Core (Native)** | `launcher/src-tauri/` | Tauri `v2`, `tokio` (`full`), `reqwest` `0.12` (`rustls-tls`, `stream`, `gzip`, `json`), `zip` `2` (`deflate`), `sysinfo` `0.33`, `sha2` `0.10`, `serde` / `serde_json` |
| **Window & Bundle** | `launcher/src-tauri/tauri.conf.json` | `productName: "Parhelio Launcher"`, `identifier: "ru.parhelio.launcher"`, `1180×760` (`minWidth: 940`, `minHeight: 620`) |
| **Build Profile** | `launcher/src-tauri/Cargo.toml` | `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` |

### Release Artifact Sizes (`v1.4.1`)

Published on **December 17, 2026**. Using the system WebView (WKWebView on macOS, WebView2 on Windows) and gating standalone CLI targets behind the `cli-bins` Cargo feature keeps macOS and Windows installers within `5.9–7.4 MB`:

| Application & Platform | Architecture & Format | Filename in `/releases/` | Exact Size | SHA-256 | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Parhelio Launcher · macOS** | `arm64` `.dmg` (UDZO) | `Parhelio-Launcher-1.4.1-macos-arm64.dmg` | `7.4 MB` (`7,752,855 B`) | `08d6ffc5f8429438d11159c9f206cd340b1172a92cf362fad164c55788b80028` | System WKWebView, ad-hoc `codesign --deep` |
| **Parhelio Launcher · Windows** | `x86_64` MSVC NSIS `.exe` | `Parhelio-Launcher-1.4.1-windows-x64.exe` | `5.9 MB` (`6,234,602 B`) | `19b56f5fe2550d8e08652386e1c3fae10e013dd71ecce44d3ba0d6f38e5759c6` | System WebView2 |
| **Parhelio Launcher · Linux** | `x86_64` `.AppImage` (`ubuntu-22.04`) | `Parhelio-Launcher-1.4.1-linux-x64.AppImage` | `82.6 MB` (`86,637,048 B`) | `091fc6ea634bab52dfc0e21ed86c47a33c51f0f75d88062cc18b2cc2911d0fb9` | `glibc 2.35`, verified on Ubuntu 24.04 LTS |
| **ACNH Wii U Builder · macOS** | `arm64` `.dmg` (UDZO) | `ACNH-WiiU-Builder-1.4.1-macos-arm64.dmg` | `7.4 MB` (`7,774,938 B`) | `3732614dbe9a0b7d69102180728ab897b9f08e0216c0e0a79c291c68f0ff8ec6` | Standalone app (`ru.parhelio.acnh-builder`) |
| **ACNH Wii U Builder · Windows** | `x86_64` MSVC NSIS `.exe` | `ACNH-WiiU-Builder-1.4.1-windows-x64.exe` | `5.9 MB` (`6,221,712 B`) | `e98c1957537c7382fea68ba9862e3607b757dbf592235ab5702c533251ab2a8f` | Standalone NSIS installer |
| **ACNH Wii U Builder · Linux** | `x86_64` `.AppImage` (`ubuntu-22.04`) | `ACNH-WiiU-Builder-1.4.1-linux-x64.AppImage` | `82.6 MB` (`86,624,760 B`) | `2fb93ba922336fe7b51f66e6694d4a5dae2a5fc6a0d74522dc2c2dd7797fed17` | `glibc 2.35`, verified on Ubuntu 24.04 LTS |

### Module Layout and IPC Interface

Backend state (`AppState` in `launcher/src-tauri/src/lib.rs`) holds an atomic cancellation flag `cancel_flag: Arc<AtomicBool>` and a mutex `install_lock: Arc<Mutex<()>>` that prevents concurrent installations (`try_lock` returns an error immediately if a lock is already held).

| Module (`launcher/src-tauri/src/`) | Responsibility |
| :--- | :--- |
| `lib.rs` | Plugin setup (`dialog`, `opener`), registration of 19 IPC commands (12 core + 7 `acnh_*`), `AppState` (mutual `install_lock` + `byoa_lock` guards) |
| `acnh_builder/` | Clean-room *Animal Crossing: New Horizons* Switch `v1.0.0` → Wii U builder (`switch_ingest.rs`, `wup_pack.rs`, `kit.rs`, `runner.rs`, `otp.bin` auto-discovery, and ~10s runtime updates) |
| `byoa/` | Pure-Rust local copy build engine: `VirtualSource` archive/format reader, BPS1/VCDIFF patcher, dual-mirror SHA-256 `.ppack` downloader, pure-Rust `wuhb.rs` & rayon-parallel `wup_pack.rs`, built-in game builders, and `byoa::register_external_builder` extension hook |
| `catalog.rs` | Concurrent fetching of `launcher-catalog.json` from both domains |
| `mirrors.rs` | Parallel `/ping.txt` probe, 512 KiB speed test, and mirror ranking |
| `drives.rs` | Cross-platform drive enumeration (`sysinfo`), Wii U SD heuristic, free-space calculation, and `eject` |
| `downloader.rs` | 8-stream HTTP Range downloader, `PositionedFile`, failover, and progress telemetry |
| `installer.rs` | Pre-flight checks, `.wuhb` copy, streaming WUP extraction with Zip-Slip protection, and decryption dispatch |
| `decrypt.rs` | Built-in decryption of Parhelio WUP packages into `<Title>-Decrypted/{code,content,meta}` with Title ID and hash verification (no `otp.bin`/`seeprom.bin` needed) |

Registered Tauri IPC commands (`invoke`):

| Command | Signature & Purpose |
| :--- | :--- |
| `byoa_list_games` | Lists registered local-copy game builders and their current build/inspection capabilities |
| `byoa_inspect_input` | Inspects a user-selected file or folder via `VirtualSource` and validates region, version, and copy layout |
| `byoa_build_and_install` | Downloads and verifies the clean `.ppack` mirror file, builds the requested output (`.wuhb`, WUP, or unpacked folder) locally, and writes it to the selected target |
| `byoa_cancel` | Aborts an in-flight local copy build and cleans up temporary working files |
| `fetch_catalog` | Returns an array of fetched JSON payloads for client-side validation |
| `probe_mirrors` | Runs parallel reachability, RTT, and throughput probes on both mirrors (`Vec<MirrorStatus>`) |
| `list_drives` | Scans mounted volumes inside `tokio::task::spawn_blocking` (`Vec<DriveInfo>`) |
| `eject_drive(mount_path)` | Safely unmounts and ejects removable media using OS utilities |
| `install_package(request)` | Acquires `install_lock`, downloads a package to a temp file, and installs it to the target drive |
| `cancel_install()` | Sets `cancel_flag` (`Ordering::SeqCst`) to abort workers immediately and clean up temp files |
| `check_installed(target_path, target_mode)` | Scans the selected destination for already-installed catalog packages |
| `open_folder(path)` | Opens the target directory in the OS file manager (`open`, `explorer`, `xdg-open`) |

Progress updates are pushed to the frontend via `byoa-progress` (local copy build pipeline, persisting in the background even when `ByoaModal.tsx` is closed) and `install-progress` (`InstallProgress`, every `120 ms` across phases `connecting`, `downloading`, `copying`, `extracting`, `verifying`, `done`, `cancelled`, and `error`).

---

## 2. Local Copy Build Workflow (`v1.4.1`, `byoa/` and `acnh_builder/`)

In `v1.3.0`, the frontend presents a unified **Library** backed by a per-game **`ByoaModal.tsx`** instead of direct WUP/WUHB download buttons. Users point the modal at their own legal copy of a game, choose the output target (`.wuhb` for Aroma, WUP Installer package, or unpacked folder) and destination drive/directory, and launch a local build whose progress continues in the background even if the modal is closed.

### Pure-Rust `byoa/` Engine Components

- **`VirtualSource` input layer:** reads user copies in place without external CLI dependencies across folders, `.app`, `.zip`, `.wua` (ZArchive/zstd), `.wuhb`, encrypted WUP (using user-provided `keys.txt` / `otp.bin`), Godot PCK v1–v4 (including PCKs embedded inside Windows `.exe` binaries), GOG Inno Setup `.exe` installers, and `.wud` / `.wux` disc images.
- **Patch & mirror subsystem:** downloads clean `.ppack` patch files from both Parhelio mirrors (Cloud.ru and Cloudflare R2) with SHA-256 verification and applies binary diffs via built-in **BPS1** and **VCDIFF** patchers.
- **Native packagers:** builds Aroma `.wuhb` bundles in pure Rust (`wuhb.rs`) and encrypts WUP Installer packages in parallel using rayon (`wup_pack.rs`).

### Built-In Game Builders & Extension Hook

| Builder ID | Source Copy & Pipeline | Clean `.ppack` Mirror Artifact | Status / Notes |
| :--- | :--- | :--- | :--- |
| `minecraft-wiiu` | Retail Minecraft: Wii U Edition (Base + Update v688, EUR/USA/JPN) → bit-exact DualScreen v688 build | `byoa/minecraft-dualscreen-v688.ppack` (`8.95 MB` / `9,387,174 B`, SHA-256 `aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6`) | Outputs `.wuhb`, WUP, or unpacked folder. Standalone CLI published at [v688-byoa-1.0.0](https://github.com/Nikita56792/minecraft-wiiu-dualscreen/releases/tag/v688-byoa-1.0.0) |
| `buckshot-roulette` | PC copy (Steam / itch.io, Godot 4 — MP & SP, `.pck`/`.exe`/`.app`/folder) → full pure-Rust converter (`meshes.pack`, `skins.pack`, `scenes/*.blayout`/`.bautoplay`, `GXT1`, `IMA-ADPCM`, `OBR8`, `BRLOC1`, `OBPK v2`, all 28 GX2 shaders) | `byoa/buckshot-wiiu-clean-v55.ppack` (`55.6 KB` / `56,958 B`, SHA-256 `a904c8ebbb2945c41211341f27045b168b2cb8881301b91a0224cba883c21583`) | Outputs `.wuhb`, WUP, or unpacked folder |
| `slime-rancher` | PC copy (Steam v1.2.2 / GOG `.exe`) | *(inspector only)* | Local copy inspection (`byoa_inspect_input`); launcher packaging is in development |
| `animal-crossing-nh` | Nintendo Switch `v1.0.0` copy (`.nsp`/`.xci`/`.nsz`/`.xcz`/`.zip`/`.7z`/folder) | `acnh-builder-kit-manifest.json` + `ACNH_WiiU_Runtime_*.zip` (`4.11 MiB`) + OS kit | Built-in `acnh_builder/` module (WUP or unpacked folder) + standalone `ACNH Wii U Builder` app and headless `acnh-wiiu-builder` CLI |

---

## 3. Build, Mirror, and Installation Data Flow

```mermaid
flowchart TD
    UI["React 19 UI (App.tsx + ByoaModal.tsx)"] -->|"invoke('byoa_inspect_input')"| VSrc["byoa/ VirtualSource (folder, .wua, WUP, PCK, Inno, .wud/.wux)"]
    UI -->|"invoke('byoa_build_and_install')"| Byoa["byoa/ Engine: BPS1/VCDIFF + Godot 4 converter"]
    Byoa -->|"SHA-256 dual-mirror fetch"| PPack["Clean .ppack (Cloud.ru / Cloudflare R2)"]
    Byoa -->|"wuhb.rs / rayon wup_pack.rs"| PkgOut["Local Output (.wuhb, WUP, or unpacked folder)"]
    Byoa -->|"emit('byoa-progress')"| UI
    UI -->|"invoke('list_drives')"| Drv["drives.rs: sysinfo + OS rules + Wii U SD heuristic"]
    PkgOut --> SD["Target SD / Folder (wiiu/apps/ or install/)"]
    UI -->|"invoke('fetch_catalog')"| Cat["catalog.rs: parhelio.ru and global.parhelio.ru in parallel"]
    Cat --> UI
    PPack -->|"Mirror ranking"| Mir["mirrors.rs: /ping.txt + Range 512 KiB speed probe"]
```

---

## 4. 8-Stream HTTP Range Downloader, Live Benchmark, and Failover

The launcher downloads clean `.ppack` patch packs and release payloads exclusively from two Parhelio cloud mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<fileName>` and `https://dl.parhelio.ru/releases/<fileName>`).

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
| `MAX_RETRIES_PER_CHUNK` | `6` | Retry budget per 8 MiB segment with linear backoff (`250 ms × attempt`) |
| `FAILOVER_AFTER_FAILURES` | `2` | Failure threshold that switches all workers to the backup mirror |
| `PROGRESS_INTERVAL` / `SPEED_WINDOW` | `120 ms` / `2500 ms` | Progress event interval and sliding window for speed and ETA calculation |

In multi-stream mode, the temporary file is pre-allocated with `file.set_len(total_bytes)`. Writes go through the `PositionedFile` wrapper:

- On **Unix (macOS / Linux)**, `std::os::unix::fs::FileExt::write_all_at` (`pwrite` syscall) lets all 8 workers write non-overlapping byte ranges without a user-space mutex.
- On **Windows**, an `Arc<std::sync::Mutex<File>>` serializes `seek` + `write_all`.

### Live Failover Without Progress Loss

If a segment on the primary mirror (`mirror_idx == 0`) hits a stream drop, read timeout (`20 s`), or HTTP error, any bytes already buffered in `write_buf` are flushed to disk and `written_in_chunk` is preserved. Once failures reach `FAILOVER_AFTER_FAILURES = 2` (either locally or across workers via `primary_failures`), the downloader atomically switches mirrors:

```rust
let _ = active_mirror_idx.compare_exchange(
    0,
    1,
    Ordering::SeqCst,
    Ordering::Relaxed,
);
```

The retry for that segment — and every subsequent segment across all 8 workers — targets the backup mirror, resuming at exact offset `chunk.start + written_in_chunk`. If the server does not advertise `Accept-Ranges`, the downloader transparently falls back to `download_single_stream`, cycling through mirrors in order.

---

## 5. SD/USB Detection, Target Modes, and Streaming Extraction

### Cross-Platform Drive Detection (`drives.rs`)

`list_drives()` enumerates volumes via `sysinfo::Disks` and filters out system mounts according to OS rules:

| OS | Included Volumes | Excluded Volumes | Safe Eject (`eject_drive`) |
| :--- | :--- | :--- | :--- |
| **macOS** | `/Volumes/*` and `sys_removable` | `/`, `/System/`, `/private/`, `/dev`, `TimeMachine`, `devfs`, `autofs` | `diskutil eject <mount_path>` |
| **Linux** | `/run/media/*`, `/media/*`, `/mnt/*`, and `sys_removable` | `tmpfs`, `squashfs`, `overlay`, `proc`, `sysfs`, `devtmpfs`, `fuse.portal` | `findmnt -n -o SOURCE` → `udisksctl unmount -b` + `udisksctl power-off -b` (fallback `umount`) |
| **Windows** | Removable and non-system drive letters | Fixed system volume `C:\` | PowerShell COM `Shell.Application`: `Namespace(17).ParseName('<X>:').InvokeVerb('Eject')` |

For each discovered volume, `is_likely_wiiu_sd` evaluates true when `wiiu/apps` (or `wiiu/`), `install/`, or a FAT-family filesystem (`fat`, `msdos`) is detected. Drives are sorted so probable Wii U SD cards with existing markers always appear first.

### Free Space Checks and Target Modes (`installer.rs`, `byoa/mod.rs`)

Before downloading or building locally, free space is checked via `available_space_for_path()` on both the **target drive** and the **system drive** (for temporary files in `$TMPDIR/parhelio-launcher/`), requiring `size_bytes + 32 MiB` (`SAFETY_SPACE_MARGIN_BYTES`). When updating an existing `.wuhb`, its current size is deducted from the required free space. Temporary paths are wrapped in RAII guards (`TempFileGuard` / `TempDir`) that guarantee cleanup on cancellation or error.

Destination modes (`resolve_byoa_destination` and `resolve_destination`):

| UI Mode (`TargetMode`) | `.wuhb` Format | `WUP Installer` Format | Unpacked Folder (`decrypted`) |
| :--- | :--- | :--- | :--- |
| `sd_auto` ("SD Card") | `<root>/wiiu/apps/<fileName>` | `<root>/install/<Title>/` | `<root>/<Title>-Decrypted/` |
| `folder` ("Custom path") | `<folder>/<fileName>` | `<folder>/<Title>/` (or WUP extracted under `<folder>`) | `<folder>/<Title>-Decrypted/` |

On the Rust layer, `decrypt` remains supported for backward compatibility (WUP / decrypted output to `<folder>/<Title>-Decrypted/`, rejecting `.wuhb`), while `validate_file_name` rejects path separators, `..`, `:`, and null bytes.

### Sequential `.wuhb` Writes and Safe WUP Extraction

Because SD cards (especially under FAT32) suffer severe throughput degradation under concurrent random writes, downloads run 8-way into local temporary storage, while writes to the SD card are always **sequential single-stream** using a `4 MiB` buffer (`IO_BUFFER_SIZE`):

- **`.wuhb` (`copy_wuhb_to_destination`):** any previous copy is removed upfront (preventing out-of-space errors on nearly full SD cards), the new file is written to `*.wuhb.parhelio.tmp`, `writer.sync_all()` flushes OS buffers to flash, and an atomic `fs::rename` commits the file.
- **WUP `.zip` (`extract_wup_zip_to_destination`):** runs in two passes. On pass 1, every `ZipArchive` entry is validated by `sanitize_zip_entry_path`:
  - **Zip-Slip defense:** rejects absolute paths (leading `/`), Windows drive prefixes (`C:`), parent traversals `..`, null bytes `\0`, and any path component other than `Component::Normal`.
  - **Junk filtering:** ignores entries under `__MACOSX/`, as well as `.DS_Store`, `Thumbs.db`, and AppleDouble `._*` files.
  - **Double `install/install/` guard:** if the destination directory ends with `install` and archive entries start with `install/<Title>/...`, the leading `install` segment is stripped automatically.
  - **Bare-file wrapping:** if an archive places WUP files directly at the root without a title folder, they are automatically wrapped in the catalog's `wup_folder_name` subdirectory.
  - On pass 2, files are extracted using a `4 MiB` buffer, calling `out_file.sync_all()` after each file.

### Built-In WUP Decryption and `v1.2.2–1.2.4` Updates

- **WUP decryption (`v1.2.4` → `v1.3.0`, `decrypt.rs`):** `v1.2.4` introduced built-in decryption into `<Name>-Decrypted/{code,content,meta}` with Title ID and checksum verification requiring no console `otp.bin` or `seeprom.bin`; in `v1.3.0`, output format selection (`.wuhb`, `WUP Installer`, or unpacked **Folder**) moved into `ByoaModal.tsx`, preserving overwrite protection and temporary directory cleanup on cancellation or error.
- **Updated brand mark (`v1.2.3`):** the header adopts the 03 Fold brand mark (`mark.svg`), theme-adaptive `favicon.svg`, and updated desktop icons (`app-icon.svg` → `icon.icns` / `icon.ico`).
- **Queue UX and SD detection (`v1.2.2`):** on macOS, physical SD cards (including built-in card readers) are detected via `diskutil list -plist physical`; completed items include a direct open-folder action, and active downloads collapse settings and auto-scroll to the active item across all 6 UI languages.

---

## 6. Dynamic Catalog and Fallback Chain

`public/launcher-catalog.json` is published alongside the website. It lists available games, installation packages, and support links, with each deployment stamping a new UTC `updatedAt` timestamp.

1. The native launcher queries both Parhelio domains concurrently (`2 s` connect timeout, `5 s` total timeout per request, `512 KiB` response size cap).
2. The client validates the schema and URL format, selects the valid response with the newest `updatedAt`, and persists it to local storage.
3. When launched offline, the launcher uses the last cached copy; if the cache is empty, it falls back to the JSON bundled at build time. The current catalog remains interactive while background refreshes run.
4. Refreshes trigger automatically on startup, every five minutes while the window is open, and when network connectivity returns. A manual refresh button is also available in the header.

---

## 7. CI Matrix and macOS Code Signing

The build pipeline is defined in `.github/workflows/build-launcher.yml` (triggered on `push` to `main` matching `launcher/**` and manual `workflow_dispatch`).

| GitHub Actions Runner | Rust Target | Tauri Bundle | Normalized Artifacts (`v1.4.1`) |
| :--- | :--- | :--- | :--- |
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.4.1-macos-arm64.dmg`, `ACNH-WiiU-Builder-1.4.1-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.4.1-windows-x64.exe`, `ACNH-WiiU-Builder-1.4.1-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`, `glibc 2.35`) | `Parhelio-Launcher-1.4.1-linux-x64.AppImage`, `ACNH-WiiU-Builder-1.4.1-linux-x64.AppImage` + `.sha256` |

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
