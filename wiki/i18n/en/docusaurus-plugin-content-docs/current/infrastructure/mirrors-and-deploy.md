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

- the all-in-one **[Parhelio Launcher `1.5.2`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- four per-game **Standalone Builders `1.5.2`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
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

All desktop application and builder installers below are replicated with identical filenames across both mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<file>` and `https://dl.parhelio.ru/releases/<file>`). Exact verified sizes and `SHA-256` checksums for all `v1.5.2` installers are listed below (also published in `SHA256SUMS.txt` alongside each GitHub Release).

### macOS Applications (Apple Silicon)

| Application | Version | File in `/releases/` | Size | Format |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 MB` (`28,236,673 B`) | `.dmg` disk image (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 MB` (`10,743,471 B`) | `.pkg` installer (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.2` — All Wii U Ports in One App)

Source code & release: [Nikita56792/parhelio-launcher `v1.5.2`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.2) (MIT).

| Platform | File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.2-macos-arm64.dmg` | `6.21 MiB` (`6,516,630 B`) | `797176bd22f156f626c97e2059adaded758c624ab6fd847a91b20032dda651d5` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.2-windows-x64.exe` | `5.04 MiB` (`5,287,319 B`) | `f59a58ee4a6d920033347ff107ad9644674e664fb59aa18c1a3d8f4ab381ae76` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.2-linux-x64.AppImage` | `81.46 MiB` (`85,416,440 B`) | `a8036f952d1f1e8ffd68c298c2434eae6e7193daaad906e249fd8b3bc450e42e` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.2-linux-x64.deb` | `6.99 MiB` (`7,329,588 B`) | `efd0b34b69772b18b77b1f774c78739a2aedca8538299c54bf91da5aeabdab29` |

### Standalone Wii U Builders (`v1.5.2` — One App per Game)

Source code & release: [Nikita56792/parhelio-builders `v1.5.2`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.2). Each builder ships in all 4 formats (`-1.5.2-macos-arm64.dmg`, `-1.5.2-windows-x64.exe`, `-1.5.2-linux-x64.AppImage`, `-1.5.2-linux-x64.deb`) and builds the port locally from your own legally owned game copy:

| Game / Port Release | Filename Prefix in `/releases/` | Local Output Formats |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.5-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.2-*` | WUP Installer / decrypted folder (from Switch `v1.0.0` copy; ACNH Kit `1.5.2` / `W.10.5-safe-nolog` with bundled `ffmpeg`, Error `157-9999` `bootMovie.h264` fix & 8 GB SD card support) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.2-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from `v688` copy; deterministic FST ordering + uncached crypto readback) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.2-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from PC copy; uncached readback & macOS `._*` cleanup) |
| **Slime Rancher** (`v45 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.2-*` | WUP Installer / decrypted folder (from PC `v1.2.2` copy; uncached readback & macOS `._*` cleanup) |

#### Verified Standalone Builder Sizes & SHA-256 (`v1.5.2`)

| File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.2-macos-arm64.dmg` | `6.21 MiB` (`6,506,773 B`) | `1702bc9e1a91a7d7df3b620d911a3e8554ed07ffec1d0f6ad3ce38b89d048e00` |
| `ACNH-WiiU-Builder-1.5.2-windows-x64.exe` | `5.03 MiB` (`5,277,357 B`) | `9d9d68f678570ff49cdc612357e74e2b12f091300359b2b9b5279ec2dbb6078c` |
| `ACNH-WiiU-Builder-1.5.2-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `8fa08c444ab910ad3f1ed5e4883ab516a97fd1bbb5285a2b7bfb864904d636b5` |
| `ACNH-WiiU-Builder-1.5.2-linux-x64.deb` | `6.98 MiB` (`7,317,138 B`) | `f226071a756691ea4c0cc84d24fcd8b79ee9fb1d3d253c1301541a70a466e259` |
| `Minecraft-WiiU-Builder-1.5.2-macos-arm64.dmg` | `6.24 MiB` (`6,540,592 B`) | `71cb4896aa745aa4d597ff12441fd4a6bf3b2886f1b1f60a6ef8ffe085394757` |
| `Minecraft-WiiU-Builder-1.5.2-windows-x64.exe` | `5.03 MiB` (`5,279,303 B`) | `fd87dfb55ede8e6c0af758fa2d58b5c9af5261d232bbe027085d2d29d5f44bd8` |
| `Minecraft-WiiU-Builder-1.5.2-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `19042204cf60cdf7a87e7f155dc1f16931f6e73cd7fd29a38136737c65fb8f0e` |
| `Minecraft-WiiU-Builder-1.5.2-linux-x64.deb` | `6.98 MiB` (`7,319,764 B`) | `506fb8da9df9d069d007a898339f90fc4de624c71a938831bbdfd5761efc3f3b` |
| `Buckshot-Roulette-WiiU-Builder-1.5.2-macos-arm64.dmg` | `6.24 MiB` (`6,540,625 B`) | `9f29a6e840e843fa4e054483b7f0aa938679833e53a157fc7e8a3ea712131b01` |
| `Buckshot-Roulette-WiiU-Builder-1.5.2-windows-x64.exe` | `5.04 MiB` (`5,280,984 B`) | `4a84898407c4cbb94fa4ae9db830c053228ee3496a3d2d156849498fcc195b72` |
| `Buckshot-Roulette-WiiU-Builder-1.5.2-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `a1c69a9341749ebd92a3c7f2c5e732cad326fdb593a4dd139c31b4555052644b` |
| `Buckshot-Roulette-WiiU-Builder-1.5.2-linux-x64.deb` | `6.98 MiB` (`7,319,734 B`) | `a9ea11ef98fab7c588c5049e566e38adb3fe0f8e3e563f77cbd47f0970453e07` |
| `Slime-Rancher-WiiU-Builder-1.5.2-macos-arm64.dmg` | `6.24 MiB` (`6,540,708 B`) | `b8ab2e57f6d6997542b5254c4f6b54221bd9aea1f97e79659feecb4c3af1a666` |
| `Slime-Rancher-WiiU-Builder-1.5.2-windows-x64.exe` | `5.03 MiB` (`5,278,937 B`) | `b5c49cd5f073bc922cbffdb5762284c69598e776c503b68033b652ae4fd9d98c` |
| `Slime-Rancher-WiiU-Builder-1.5.2-linux-x64.AppImage` | `81.44 MiB` (`85,400,056 B`) | `f6b70a2c9f274a63514afa10e151eadce44fe8e8372df41431cd876ae10dd1d0` |
| `Slime-Rancher-WiiU-Builder-1.5.2-linux-x64.deb` | `6.98 MiB` (`7,319,786 B`) | `a356266725896fe04d4f838b4472a150fedd0a6a2de327d756be69ce715d7a5b` |

#### ACNH Clean-Room Kit (`v1.5.2` / `W.10.5-safe-nolog`)

Clean ACNH runtime and toolchain kits (zero Nintendo game assets), downloaded automatically by Parhelio Launcher and `ACNH Wii U Builder 1.5.2`:

| File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- |
| `ACNH_WiiU_Runtime_W.10.5-safe-nolog.zip` | `4.11 MiB` (`4,311,461 B`) | `84b947640f41a5aaebaa67234f5dff4bb45d7aa84c2daba7730d2d023462218a` |
| `acnh-builder-kit-macos-arm64.tar.gz` | `68.91 MiB` (`72,258,082 B`) | `2bb7f9875d58d693ff66493f69f66990384c6bbfa1d97286c131f29fe9381460` |
| `acnh-builder-kit-windows-x64.zip` | `90.31 MiB` (`94,698,265 B`) | `8dad21f184e6aae5223e9e2310d6defde534f5963cf8dd60f1bc9b1d14bcdbeb` |
| `acnh-builder-kit-linux-x64.tar.gz` | `98.54 MiB` (`103,325,603 B`) | `59172e155de657b41862e4b650907c2ed7d42997f9cfdbb8a422729abac22fa5` |
