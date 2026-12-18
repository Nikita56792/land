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

- the all-in-one **[Parhelio Launcher `1.5.0`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- four per-game **Standalone Builders `1.5.0`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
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

All desktop application and builder installers below are replicated with identical filenames across both mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<file>` and `https://dl.parhelio.ru/releases/<file>`). Exact verified sizes and `SHA-256` checksums for all `v1.5.0` installers are listed below (also published in `SHA256SUMS.txt` alongside each GitHub Release).

### macOS Applications (Apple Silicon)

| Application | Version | File in `/releases/` | Size | Format |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 MB` (`28,236,673 B`) | `.dmg` disk image (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 MB` (`10,743,471 B`) | `.pkg` installer (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.0` — All Wii U Ports in One App)

Source code & release: [Nikita56792/parhelio-launcher `v1.5.0`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.0) (MIT).

| Platform | File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.0-macos-arm64.dmg` | `6.13 MiB` (`6,426,234 B`) | `f65de364c35cadc4cbdcedff62158efbd5ff2c1a4a370f49abd6d5eac76e73fe` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.0-windows-x64.exe` | `4.97 MiB` (`5,210,278 B`) | `d60d19db47a7a65112cd6adc99a32fbbb7434c667b53c16a19ee749e19072393` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.0-linux-x64.AppImage` | `81.39 MiB` (`85,342,712 B`) | `f4eb82f21e8ab7406433a49176d2b6cfa612abe44c8b3741cfc00f6b93aaec81` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.0-linux-x64.deb` | `6.90 MiB` (`7,237,818 B`) | `f83d6278939acb92bcea2829a90b3e8cc09b6043d8d3d04f04da0b880e83db9d` |

### Standalone Wii U Builders (`v1.5.0` — One App per Game)

Source code & release: [Nikita56792/parhelio-builders `v1.5.0`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.0). Each builder ships in all 4 formats (`-1.5.0-macos-arm64.dmg`, `-1.5.0-windows-x64.exe`, `-1.5.0-linux-x64.AppImage`, `-1.5.0-linux-x64.deb`) and builds the port locally from your own legally owned game copy:

| Game / Port Release | Filename Prefix in `/releases/` | Local Output Formats |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.4-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.0-*` | WUP Installer / decrypted folder (from Switch `v1.0.0` copy) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.0-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from `v688` copy) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.0-*` | Aroma `.wuhb` / WUP Installer / decrypted folder (from PC copy) |
| **Slime Rancher** (`v45 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.0-*` | WUP Installer / decrypted folder (from PC `v1.2.2` copy) |

#### Verified Standalone Builder Sizes & SHA-256 (`v1.5.0`)

| File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 MiB` (`6,414,807 B`) | `406789cf69e5025e6e0c717e7ba657416ef37c14e7603caf9dc8a77242bdbe5a` |
| `ACNH-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 MiB` (`5,196,117 B`) | `3f76038a54c4e280d710d9624f0a293385c3b7f81e6772c8d9203e7328ff8986` |
| `ACNH-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.37 MiB` (`85,326,328 B`) | `7a73e6c0b12418c5d1fa999fe32186719a575db282a8bf906ff49367fa22a6b4` |
| `ACNH-WiiU-Builder-1.5.0-linux-x64.deb` | `6.89 MiB` (`7,227,354 B`) | `5e50eb64738822b4dc2b6593d0424d0e7cd07ae34e43e91e347e042c760d73ec` |
| `Minecraft-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 MiB` (`6,417,101 B`) | `af94b41a59c19927141ae7ce9125296fa6b10ccfc4b35c0f7169ae44604c05d9` |
| `Minecraft-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 MiB` (`5,201,008 B`) | `13642dc2d550cdf4b8c6d642954b478c50510f0fb8d36dd0e9e2968266850697` |
| `Minecraft-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.38 MiB` (`85,330,424 B`) | `3e1e15d1941d7c4ab59bed16f8d407037ae1c9a255f2fe6d2e3eac08aff856bc` |
| `Minecraft-WiiU-Builder-1.5.0-linux-x64.deb` | `6.90 MiB` (`7,230,686 B`) | `47eae5a5b12fad9b39f689ca8feba5bbf23ceccbc8e4366a9ec38e19bf53af9c` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 MiB` (`6,417,159 B`) | `7e361e24d0178e74d94e28fc99e846814373579d85cc3fc85fc9a79485be8723` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 MiB` (`5,196,479 B`) | `90d819ed3bc551adc3b69fb051986c47cf53f0bb41db4c0258e29ac47945abb5` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.38 MiB` (`85,330,424 B`) | `d440eff0c4f0fc296e6aa039d329a90ec9c344e9e15636ea4386a5eea976a2ac` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-linux-x64.deb` | `6.89 MiB` (`7,230,112 B`) | `ec4748e5d991ccb8e9227cc1de678b62b9822b27ac2246d6e8f1a81ee254e781` |
| `Slime-Rancher-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 MiB` (`6,417,292 B`) | `45b973f950c2d6c858a976ea07c4c6bee4bf6e9ac185354567980e3d67f524a8` |
| `Slime-Rancher-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 MiB` (`5,202,306 B`) | `6b1ac9de79ca3644e6b1438c9e01b2108f538ed32fc1a1da3f7c91e1e8e36344` |
| `Slime-Rancher-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.38 MiB` (`85,330,424 B`) | `9a965c67e0719cc157058d2cf9fcde0f3ac771b989f72f44846c45d92a947d32` |
| `Slime-Rancher-WiiU-Builder-1.5.0-linux-x64.deb` | `6.90 MiB` (`7,230,754 B`) | `d7b92df4f98e7664865365efc359bd9ff9ac9b9bc91f06ec76778e263442c49b` |
