---
id: mirrors-and-deploy
title: "Dual-Circuit Infrastructure, SmartMirror, and Independent Deployment"
sidebar_label: "Mirrors & Infrastructure"
sidebar_position: 2
description: "Topology of parhelio.ru (Yandex + Cloud.ru) and global.parhelio.ru (Cloudflare Workers + R2), SmartMirror selection, caching headers, CORS, and GitHub-independent deployment."
---

# Dual-Circuit Infrastructure, SmartMirror, and Independent Deployment

Parhelio's infrastructure is engineered around three core requirements:

1. **Direct access in RU and CIS without a VPN** — static assets and multi-gigabyte release packages must not depend on Cloudflare proxying, which is subject to TSPU deep-packet filtering.
2. **Low latency for global users** — static assets and binaries served from worldwide edge nodes with zero egress fees.
3. **Zero critical dependency on GitHub** — repository takedowns, API rate limits, or GitHub account suspension must not interrupt the website, wiki, release mirrors, or update deployments.

---

## 1. Dual-Circuit Cloud Topology

The web application (including the built Docusaurus documentation under `/docs/`) and all binary releases are replicated across two completely independent cloud circuits:

| Circuit | Web Static & Wiki | File Mirror (`/releases/`) | Budget / Free Tier | Current Usage |
| :--- | :--- | :--- | :--- | :--- |
| **RU / CIS** | `https://parhelio.ru` — Yandex Object Storage (bucket `parhelio.ru`, `213.180.193.247`) | `https://parhelio-dl.s3.cloud.ru` — Cloud.ru Evolution (bucket `parhelio-ru-storage`, domain `parhelio-dl`) | Yandex: ~2–5 RUB/month; Cloud.ru: `15 GB` storage, `10 TB/month` traffic | Static `~15 MB`, desktop installers & clean BYOA packs |
| **Global** | `https://global.parhelio.ru` — Cloudflare Workers Static Assets (`parhelio`, `wrangler.jsonc`) | `https://dl.parhelio.ru` — Cloudflare R2 (bucket `parhelio-wstorage`, region EEUR) | Workers: Free Plan (`100k` requests/day); R2: `10 GB` storage, unlimited egress (`0` egress fees) | Static `~15 MB`, desktop installers & clean BYOA packs |

### DNS and TLS Map for `parhelio.ru`

The `parhelio.ru` zone is delegated at registrar Timeweb to Cloudflare nameservers (`keenan.ns.cloudflare.com`, `robin.ns.cloudflare.com`):

| DNS Record | Type | Target Value | Cloudflare Mode | Purpose |
| :--- | :--- | :--- | :--- | :--- |
| `parhelio.ru` | `CNAME` (auto-flatten) | `parhelio.ru.website.yandexcloud.net` | **DNS-only** | Direct access to Yandex Object Storage bypassing Cloudflare proxy |
| `_acme-challenge.parhelio.ru` | `CNAME` | `fpq2i73ia5gugfcfijo3.cm.yandexcloud.net` | **DNS-only** | Automated DNS-01 validation and Let's Encrypt auto-renewal in Yandex Certificate Manager |
| `global.parhelio.ru` | `AAAA` (Worker) | `100::` (Worker `parhelio`) | **Proxied** | Global CDN mirror for static assets and documentation |
| `*.global.parhelio.ru` | `AAAA` (Worker) | `100::` (Worker `parhelio`) | **Proxied** | Cloudflare Workers preview deployments |
| `www.parhelio.ru` | `AAAA` (Worker) | `100::` (Worker `parhelio`) | **Proxied** | Fallback entrypoint via Cloudflare |
| `dl.parhelio.ru` | `CNAME` (R2) | `public.r2.dev` (`parhelio-wstorage`) | **Proxied** | Global release file mirror |

Cloudflare TLS/HTTP parameters for `parhelio.ru`:
- `SSL/TLS`: `Full`, `Always Use HTTPS`: `on`, `Minimum TLS Version`: `1.2`, `TLS 1.3`: `on`, `HTTP/3`: `on`, `Brotli`: `on`.
- **`ECH (Encrypted Client Hello)`: `off`** — intentionally disabled because Russian ISP TSPU middleboxes frequently reset Cloudflare TLS sessions carrying the ECH extension.

### Topology and Routing Diagram

```mermaid
flowchart TD
    UserRU["RU / CIS Client"] -->|"Direct HTTPS (DNS-only)"| YC["parhelio.ru (Yandex Object Storage)"]
    UserGL["Global Client (outside RU / CIS)"] -->|"Opens parhelio.ru or global.parhelio.ru"| CFW["global.parhelio.ru (Cloudflare Workers Static Assets)"]

    YC --> SM["Download Page"]
    CFW --> SM
    SM -->|"File HEAD"| CloudRU["Cloud.ru"]
    SM -->|"File HEAD"| R2["Cloudflare R2"]

    Dev["Developer Workstation"] -->|"deploy-site.sh (rclone sync)"| YC
    Dev -->|"deploy-site.sh (wrangler deploy)"| CFW
    Dev -->|"sync-mirrors.sh --files (rclone copyto)"| CloudRU
    Dev -->|"sync-mirrors.sh --files (rclone copyto)"| R2
```

---

## 2. How the Site Selects a Mirror

When a user opens the download page, the browser sends parallel `HEAD` requests to both mirrors for each file. The download link resolves to whichever mirror first confirms that the requested package is available. The probe fetches response headers only, without downloading the file body.

A successful selection is cached for five minutes for that file. If the user clicks a link while the check is still in flight, the download waits for the probe result. The overall timeout is 2.8 seconds. If both mirrors return errors, the page reports the file as unavailable. When the browser cannot read responses, a direct link to one of the unchecked mirrors is retained as fallback.

On public domains, probes go directly from the browser to the storage buckets. During local development via Vite, header checks are proxied through the local preview server.

---

## 3. Caching, CORS, and BYOA Distribution Policy

### `Cache-Control` Headers

| Object Category | `Cache-Control` Header | Notes |
| :--- | :--- | :--- |
| Hashed site bundles (`dist/`, excluding `index.html`) | `public, max-age=31536000, immutable` | Synced with `--exclude "index.html"` |
| Release artifacts (`/releases/*`) | `public, max-age=31536000, immutable` | Filenames versioned by tag / build |
| Entry page `index.html` | `public, max-age=0, must-revalidate` | `Content-Type: text/html; charset=utf-8` |
| Availability marker `ping.txt` | `no-store` | `Content-Type: text/plain; charset=utf-8` |

### File Bucket CORS Policy

Both buckets (`parhelio-ru-storage` on Cloud.ru and `parhelio-wstorage` on Cloudflare R2) share an identical CORS configuration:

```text
AllowedOrigins: https://parhelio.ru, https://www.parhelio.ru, https://global.parhelio.ru,
                https://parhelio.silent-echoes16.workers.dev, http://localhost:5173, http://127.0.0.1:5173
AllowedMethods: GET, HEAD
AllowedHeaders: *
ExposeHeaders:  Content-Length, Content-Range, ETag, Accept-Ranges
MaxAgeSeconds:  86400
```

Exposing `Content-Length`, `Content-Range`, and `Accept-Ranges` is essential for client-side probes and multi-threaded HTTP Range downloads.

### BYOA Policy and Local Wii U Package Assembly

Parhelio **does not host or link prebuilt `.wuhb` or WUP game archives** on its website, wiki, or GitHub repositories. For all ready Wii U ports, Parhelio distributes strictly:

- the all-in-one **[Parhelio Launcher `1.5.3`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- four per-game **Standalone Builders `1.5.3`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
- clean patch packs and runtime kits containing zero original game assets.

Final Wii U outputs (Aroma `.wuhb`, encrypted WUP Installer directories, or decrypted Cemu folders) are assembled locally on the user's machine from their own legally owned copy of the game.

---

## 4. Independent Direct Deployment (Without GitHub)

All S3 credentials and the optional `CLOUDFLARE_API_TOKEN` live strictly locally outside Git in `~/.parhelio-keys.env` (`chmod 600`).

### Configuring `rclone` (`scripts/setup-rclone.sh`)

The script reads variables from `~/.parhelio-keys.env` and generates three S3 remotes in `~/.config/rclone/rclone.conf` (`chmod 600`):
- `cloudru` — endpoint `https://s3.cloud.ru`, region `ru-central-1`, `force_path_style = true`, `no_check_bucket = true`; when `CLOUDRU_TENANT_ID` is set, the access key is automatically concatenated into the Cloud.ru Evolution format `<tenant_id>:<key_id>`.
- `yandex` — endpoint `https://storage.yandexcloud.net`, region `ru-central1`, `no_check_bucket = true`.
- `r2` — endpoint `https://<account_id>.r2.cloudflarestorage.com`, provider `Cloudflare`, region `auto`, `no_check_bucket = true`.

### Deploying the Site and Documentation (`scripts/deploy-site.sh`)

`npm run build` sequentially builds the main site and the Docusaurus wiki (`tsc -b && vite build && npm --prefix wiki run build`) into `dist/`. `wrangler.jsonc` configures `dist/` to be served via Cloudflare Workers Static Assets with `not_found_handling: "single-page-application"` and `observability` enabled.

```bash
# Full direct deploy to both circuits (Yandex + Cloudflare Workers)
./scripts/deploy-site.sh

# Targeted update of a single circuit
./scripts/deploy-site.sh --yandex
./scripts/deploy-site.sh --cf
```

Script stages:
1. Build `dist/` via `npm run build`.
2. `rclone sync dist yandex:parhelio.ru` (`--transfers 8 --fast-list`, excluding `index.html`, with `immutable`), followed by `rclone copyto dist/index.html` with `max-age=0, must-revalidate`.
3. `npx --yes wrangler deploy` (using `CLOUDFLARE_API_TOKEN` or an existing `npx wrangler login` session).

### Syncing Releases (`scripts/sync-mirrors.sh`)

```bash
# Upload ping.txt and Parhelio desktop app installers to both mirrors
./scripts/sync-mirrors.sh --files

# Sync a single mirror selectively
./scripts/sync-mirrors.sh --files --r2
./scripts/sync-mirrors.sh --files --cloudru
```

Binaries are uploaded via `rclone copyto` with `--s3-no-check-bucket --s3-chunk-size 16M --s3-upload-concurrency 4` and the `Cache-Control: public, max-age=31536000, immutable` header.

:::note GitHub Actions Status
The `.github/workflows/deploy-pages.yml` workflow is kept only as a secondary mirror pipeline. Even if GitHub is completely unavailable, all live infrastructure (`parhelio.ru`, `global.parhelio.ru`, `parhelio-dl.s3.cloud.ru`, `dl.parhelio.ru`) and direct deployment via `deploy-site.sh` and `sync-mirrors.sh` remain 100% operational.
:::

---

## 5. Published Desktop Release Registry (`/releases/`)

All desktop application and builder installers below are replicated with identical filenames across both mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<file>` and `https://dl.parhelio.ru/releases/<file>`). Exact verified sizes and `SHA-256` checksums for all `v1.5.3` installers are listed below (also published in `SHA256SUMS.txt` alongside each GitHub Release).

### macOS Applications (Apple Silicon)

| Application | Version | File in `/releases/` | Size | Format |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 MB` (`28,236,673 B`) | `.dmg` disk image (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 MB` (`10,743,471 B`) | `.pkg` installer (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.3` — All Wii U Ports in One App)

Source code & release: [Nikita56792/parhelio-launcher `v1.5.3`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.3) (MIT).

| Platform | File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.3-macos-arm64.dmg` | `6.22 MiB` (`6,517,118 B`) | `f46898be9d61652df0aed1b04149ce491ce031e5dd3ed93c2b9c4fba645c581c` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.3-windows-x64.exe` | `5.04 MiB` (`5,287,099 B`) | `3d54d2986fbb375f672575df61e50ac1196d97ccc48413d30dbd1b1b003ca7dc` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.3-linux-x64.AppImage` | `81.46 MiB` (`85,416,440 B`) | `5eaad5791c236d10e1a45a82d46b6b15b3c4f187b6b1c35bd26e475eea06c370` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.3-linux-x64.deb` | `6.99 MiB` (`7,331,324 B`) | `4bc36d89a49e9bc07ddebbdf9313c544fe1912fd448d9ed80d161d606a862026` |

### Standalone Wii U Builders (`v1.5.3` — One App per Game)

Source code & release: [Nikita56792/parhelio-builders `v1.5.3`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.3). Each builder ships in all 4 formats (`-1.5.3-macos-arm64.dmg`, `-1.5.3-windows-x64.exe`, `-1.5.3-linux-x64.AppImage`, `-1.5.3-linux-x64.deb`) and builds the port locally from your own legally owned game copy:

| Game / Port Release | Filename Prefix in `/releases/` | Local Output Formats |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.5-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.3-*` | WUP Installer / decrypted folder (from Switch `v1.0.0` copy; ACNH Kit `1.5.2` / `W.10.5-safe-nolog` with bundled `ffmpeg`, Error `157-9999` `bootMovie.h264` fix & 8 GB SD card support) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.3-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from `v688` copy; deterministic FST ordering + uncached crypto readback) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from PC copy; uncached readback & macOS `._*` cleanup) |
| **Slime Rancher** (`v46 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.3-*` | WUP Installer / decrypted folder (from PC `v1.2.2` copy; boot `0/0 = NaN` hang & loading-screen logo fixes, uncached readback & macOS `._*` cleanup) |

#### Verified Standalone Builder Sizes & SHA-256 (`v1.5.3`)

| File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,506,645 B`) | `ecfca0c0e872bc4734d36a0ed70dcd6ecd2d5a9354ee9628aee35cb1c68dda1d` |
| `ACNH-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,276,320 B`) | `40383493adfc65fe942fadcccc68d7135fc0cf88027ac1c890312838048953f7` |
| `ACNH-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,395,960 B`) | `87304501856cd4bb83555228c3ec64466b69fa912ab3d8f507b1e135c4dfb84e` |
| `ACNH-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,319,456 B`) | `7ebe6f18c671a86c705169e5a6526efd25aac7b666fdbf0ec131aac1970577d5` |
| `Minecraft-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,509,016 B`) | `4b401224bd73a8ba3e0d547fd7d0ab4033cc94444a63f23e9dc3624d8392a138` |
| `Minecraft-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,277,552 B`) | `588c2a6ea6352d8cbcd776b409c61271aaf178f5ed57a7fb587be171cf457871` |
| `Minecraft-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `98efbc25273189f5a08803ab0c7622e772abf49c2f42fe79ce68260e6542931b` |
| `Minecraft-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,322,170 B`) | `9b2ec8bd4c8554f7c95c4a353fa2e021eaa8c056199daa1cc5067639d6e62082` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,508,869 B`) | `13fad2d7dfece31d15ce33d072d560b53c3ebeff42e5be2972b0c28e34e6aa7d` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,276,932 B`) | `e675882fd1938a6fdb56be7ad6e80ad0142bab0f9f46684006109c7664b17c3b` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `105bc280b5683219beb33c45181454143e5e5064a40ea225032e0a24b15bc85f` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,322,000 B`) | `311a5860bfe86c815b08ff5e3b377d257dd705bb80ad56a4695b5b12e02107e2` |
| `Slime-Rancher-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 MiB` (`6,509,026 B`) | `d12f170dffffda28890c2e210d36deec8ff861f1f3b48bd7195df97b02ad6714` |
| `Slime-Rancher-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 MiB` (`5,276,466 B`) | `d81f61b54444b75fc0dec8b69caea199b732b3f79f0cf74c357d1cfcc531ad2c` |
| `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `67c5a3b744429ffb0338fc8c1469c4af491efc629c123a77f9499337e3ef0bab` |
| `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 MiB` (`7,322,204 B`) | `47a49da26366a8c679099c9f4d6bc6bb686538d651bae6d2fe29b6ef459e20d1` |

#### ACNH Clean-Room Kit (`v1.5.2` / `W.10.5-safe-nolog`)

Clean ACNH runtime and toolchain kits (zero Nintendo game assets), downloaded automatically by Parhelio Launcher and `ACNH Wii U Builder 1.5.3`:

| File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- |
| `ACNH_WiiU_Runtime_W.10.5-safe-nolog.zip` | `4.11 MiB` (`4,311,461 B`) | `84b947640f41a5aaebaa67234f5dff4bb45d7aa84c2daba7730d2d023462218a` |
| `acnh-builder-kit-macos-arm64.tar.gz` | `68.91 MiB` (`72,258,082 B`) | `2bb7f9875d58d693ff66493f69f66990384c6bbfa1d97286c131f29fe9381460` |
| `acnh-builder-kit-windows-x64.zip` | `90.31 MiB` (`94,698,265 B`) | `8dad21f184e6aae5223e9e2310d6defde534f5963cf8dd60f1bc9b1d14bcdbeb` |
| `acnh-builder-kit-linux-x64.tar.gz` | `98.54 MiB` (`103,325,603 B`) | `59172e155de657b41862e4b650907c2ed7d42997f9cfdbb8a422729abac22fa5` |
