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

- the all-in-one **[Parhelio Launcher `1.5.1`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- four per-game **Standalone Builders `1.5.1`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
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

All desktop application and builder installers below are replicated with identical filenames across both mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<file>` and `https://dl.parhelio.ru/releases/<file>`). Exact verified sizes and `SHA-256` checksums for all `v1.5.1` installers are listed below (also published in `SHA256SUMS.txt` alongside each GitHub Release).

### macOS Applications (Apple Silicon)

| Application | Version | File in `/releases/` | Size | Format |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 MB` (`28,236,673 B`) | `.dmg` disk image (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 MB` (`10,743,471 B`) | `.pkg` installer (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.1` — All Wii U Ports in One App)

Source code & release: [Nikita56792/parhelio-launcher `v1.5.1`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.1) (MIT).

| Platform | File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.1-macos-arm64.dmg` | `6.16 MiB` (`6,459,947 B`) | `1d5dd96960e0be5259f04a1e96e44dcd4a03bf2c9aeebeaf9e3bbffc5dcde583` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.1-windows-x64.exe` | `5.00 MiB` (`5,242,245 B`) | `0a84ec856a8bf0b8f5fba70aee4c5e38e5f5e29fe47bba5175b67628a7c8c429` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.1-linux-x64.AppImage` | `81.40 MiB` (`85,359,096 B`) | `6dd32f155ff2f3e09e5f7015fa268438d62edec64f95e97b2550af3e9b21650f` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.1-linux-x64.deb` | `6.94 MiB` (`7,275,320 B`) | `94008d3988ac04c3fee53d036b08275c46da84e928162eb246d02c977d4f8f54` |

### Standalone Wii U Builders (`v1.5.1` — One App per Game)

Source code & release: [Nikita56792/parhelio-builders `v1.5.1`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.1). Each builder ships in all 4 formats (`-1.5.1-macos-arm64.dmg`, `-1.5.1-windows-x64.exe`, `-1.5.1-linux-x64.AppImage`, `-1.5.1-linux-x64.deb`) and builds the port locally from your own legally owned game copy:

| Game / Port Release | Filename Prefix in `/releases/` | Local Output Formats |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.5-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.1-*` | WUP Installer / decrypted folder (from Switch `v1.0.0` copy; ACNH Kit `1.5.1` with bundled static `ffmpeg` + `256×128` Wii U `bootMovie`) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.1-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from `v688` copy) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.1-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from PC copy) |
| **Slime Rancher** (`v45 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.1-*` | WUP Installer / decrypted folder (from PC `v1.2.2` copy) |

#### Verified Standalone Builder Sizes & SHA-256 (`v1.5.1`)

| File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.15 MiB` (`6,449,055 B`) | `26ff2388645299f4ede7e50ea7baa0f2ffe4e46a79dacbfd830b4c85bcaa3ce3` |
| `ACNH-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,230,325 B`) | `579a113fff57d3bc0f3a648864dcce1da019c93180c4de6acf81745d862a47ae` |
| `ACNH-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `f75f9c00d30093a24928965b232c307112d441dbe9d11066c4c5deb1f8949a51` |
| `ACNH-WiiU-Builder-1.5.1-linux-x64.deb` | `6.92 MiB` (`7,260,990 B`) | `982ffea7e2c74726cd2af4425aae70d788d4e02d3671e962a41635a2cb5fe2ae` |
| `Minecraft-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,907 B`) | `e65285272b34a2b90971a657cdb44d44292eb0a81d3b00771defe3e5fab1f1e3` |
| `Minecraft-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,227,223 B`) | `9263f72b1e529bfd18b43d57d4a2e7d1b03afc3b810e42450019f3e8611ec47b` |
| `Minecraft-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `a89eec875ae7672cba823698c20bac9116e0e52399f74b2e6a777e018981d65d` |
| `Minecraft-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 MiB` (`7,261,806 B`) | `23793a657a0f1953544d2b5a024cf48a6de3794388f2f203c47b4eeb579a28d0` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,871 B`) | `f1232082bba392ea0ce5da95eb030183b86439392819c124b6e154a1a1470839` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,229,940 B`) | `37c4ce51b9a43f604f10e469f04da91721046f9d78f28fe07eddbd519b24677d` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `f17790efdde2d10ce81ad43adf6fa9d5bad9b3d8701396b95f3939f44a7eb6fa` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 MiB` (`7,261,696 B`) | `b10ebb4d8eda78d6e0f4598f5bf5f06c67d601aa772cd37738f420b6629472ae` |
| `Slime-Rancher-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 MiB` (`6,478,922 B`) | `d23cfefccb83491ac6216da2d255dfa031afa7b90a6ed7a25ea08d53cf4dc24d` |
| `Slime-Rancher-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 MiB` (`5,230,711 B`) | `1de3e6fede900ca76af3c18fdded81e436469e686aa8ae0bf3e466d715b2d122` |
| `Slime-Rancher-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 MiB` (`85,338,616 B`) | `659734c08981920340c879b3fa7cbfd58466ffaf09f7b251525281383e862cdf` |
| `Slime-Rancher-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 MiB` (`7,261,700 B`) | `0b59c3cf300b60fa46cdf44836dd13d8529389b3a49a9d3b850947ad6feef5fd` |
