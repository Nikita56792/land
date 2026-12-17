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
| **RU / CIS** | `https://parhelio.ru` — Yandex Object Storage (bucket `parhelio.ru`, `213.180.193.247`) | `https://parhelio-dl.s3.cloud.ru` — Cloud.ru Evolution (bucket `parhelio-ru-storage`, domain `parhelio-dl`) | Yandex: ~2–5 RUB/month; Cloud.ru: `15 GB` storage, `10 TB/month` traffic | Static `~15 MB`, 13 files `8.05 GiB` (`8.64 GB` / `8,641,798,752 B`, `~58%`, `~6.36 GB` free) |
| **Global** | `https://global.parhelio.ru` — Cloudflare Workers Static Assets (`parhelio`, `wrangler.jsonc`) | `https://dl.parhelio.ru` — Cloudflare R2 (bucket `parhelio-wstorage`, region EEUR) | Workers: Free Plan (`100k` requests/day); R2: `10 GB` storage, unlimited egress (`0` egress fees) | Static `~15 MB`, 13 files `8.05 GiB` (`8.64 GB` / `8,641,798,752 B`, `~86%`, `~1.36 GB` free) |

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

## 3. Caching, CORS, and WUP Archive Packaging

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

### WUP Installer Packaging Rule (`zip -0 -r`)

WUP Installer package contents (`.app`, `.h3`, `title.cert`, `title.tik`, `title.tmd`) are encrypted by Nintendo NUS with AES-CBC. Encrypted payloads have high entropy and barely compress under Deflate, while compression wastes build CPU cycles and slows down extraction onto SD cards.

`scripts/sync-mirrors.sh` packs WUP directories strictly in **Store mode (no compression)**, preserving the root title directory and excluding macOS metadata files:

```bash
(cd "$parent_dir" && zip -0 -r -q "$out_zip" "$base_name" -x "*.DS_Store")
```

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
# Pack WUP directories (store mode) and upload ping.txt + releases to both mirrors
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

## 5. Published Release Registry (`/releases/`)

All 13 published objects below (11 root release files + 2 clean `.ppack` patch packs under `/releases/byoa/`) are replicated identically across both mirrors (`https://parhelio-dl.s3.cloud.ru/releases/<file>` and `https://dl.parhelio.ru/releases/<file>`), totaling **`8.05 GiB`** (`8.64 GB` / `8,641,798,752 B`).

### Nintendo Wii U Ports

| Project | Version / Title ID | File in `/releases/` | Size | Format & Target |
| :--- | :--- | :--- | :--- | :--- |
| **Minecraft: Wii U Edition** | `Update v688` · `00050000101D7500` | `Minecraft.WiiU.wuhb` | `1.41 GB` (`1,510,064,148 B`) | Aroma `.wuhb` → `sd:/wiiu/apps/` |
| **Minecraft: Wii U Edition** | `Update v688` · `00050000101D7500` | `Minecraft_WiiU-WUP.zip` | `1.44 GB` (`1,541,515,992 B`) | WUP Store `.zip` → `sd:/install/Minecraft_WiiU/` |
| **Buckshot Roulette** | `Build 127 / v55` · `000500001337B001` | `BuckshotRoulette.wuhb` | `303 MB` (`318,170,452 B`) | Aroma `.wuhb` → `sd:/wiiu/apps/` |
| **Buckshot Roulette** | `Build 127 / v55` · `000500001337B001` | `BuckshotRoulette_WiiU-WUP.zip` | `313 MB` (`328,673,320 B`) | WUP Store `.zip` → `sd:/install/BuckshotRoulette_WiiU/` |
| **Slime Rancher** | `v45 NoLog` · `0005000021000002` | `SlimeRancher_WiiU_NoLog-WUP.zip` | `918 MB` (`962,475,312 B`) | WUP Store `.zip` → `sd:/install/SlimeRancher_WiiU_NoLog/` |
| **Animal Crossing: NH** | `Wave W.10.3-safe` · `0005000021AC0001` | `ACNH_WiiU_NoLog-WUP.zip` | `3.54 GB` (`3,802,936,766 B`) | WUP Store `.zip` → `sd:/install/ACNH_WiiU_WUP_NoLog/` |
| **Subnautica** | `R&D v18` · `0005000021000003` | *(unpublished)* | `9.2 GB` (internal WUP) | R&D, adapter format in development |

### macOS Applications (Apple Silicon)

| Application | Version | File in `/releases/` | Size | Format |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 MB` (`28,236,673 B`) | `.dmg` disk image (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 MB` (`10,743,471 B`) | `.pkg` installer (SHA-256 `d2982975...`) |

### Parhelio Launcher & ACNH Wii U Builder (`v1.4.1`)

| Application & Platform | File in `/releases/` | Size | Format & Architecture | SHA-256 |
| :--- | :--- | :--- | :--- | :--- |
| **Parhelio Launcher · macOS** | `Parhelio-Launcher-1.4.1-macos-arm64.dmg` | `7.4 MB` (`7,752,855 B`) | `arm64` `.dmg` (UDZO, ad-hoc `codesign --deep`) | `08d6ffc5f8429438d11159c9f206cd340b1172a92cf362fad164c55788b80028` |
| **Parhelio Launcher · Windows** | `Parhelio-Launcher-1.4.1-windows-x64.exe` | `5.9 MB` (`6,234,602 B`) | `x86_64` MSVC NSIS Installer `.exe` | `19b56f5fe2550d8e08652386e1c3fae10e013dd71ecce44d3ba0d6f38e5759c6` |
| **Parhelio Launcher · Linux** | `Parhelio-Launcher-1.4.1-linux-x64.AppImage` | `82.6 MB` (`86,637,048 B`) | `x86_64` `.AppImage` (`ubuntu-22.04`, `glibc 2.35`) | `091fc6ea634bab52dfc0e21ed86c47a33c51f0f75d88062cc18b2cc2911d0fb9` |
| **ACNH Wii U Builder · macOS** | `ACNH-WiiU-Builder-1.4.1-macos-arm64.dmg` | `7.4 MB` (`7,774,938 B`) | `arm64` `.dmg` (UDZO, ad-hoc `codesign --deep`) | `3732614dbe9a0b7d69102180728ab897b9f08e0216c0e0a79c291c68f0ff8ec6` |
| **ACNH Wii U Builder · Windows** | `ACNH-WiiU-Builder-1.4.1-windows-x64.exe` | `5.9 MB` (`6,221,712 B`) | `x86_64` MSVC NSIS Installer `.exe` | `e98c1957537c7382fea68ba9862e3607b757dbf592235ab5702c533251ab2a8f` |
| **ACNH Wii U Builder · Linux** | `ACNH-WiiU-Builder-1.4.1-linux-x64.AppImage` | `82.6 MB` (`86,624,760 B`) | `x86_64` `.AppImage` (`ubuntu-22.04`, `glibc 2.35`) | `2fb93ba922336fe7b51f66e6694d4a5dae2a5fc6a0d74522dc2c2dd7797fed17` |

### Clean Patch Packs & ACNH Clean-Room Kit (`/releases/`)

Clean `.ppack` patch packs and clean-room ACNH runtime kits fetched and SHA-256-verified by Parhelio Launcher `v1.4.1` when building Wii U packages locally from user-owned copies (total synced across both mirrors: `21` objects / `8.36 GiB` / `8,971,644,237 B`):

| Game / Target | File in `/releases/` | Size | SHA-256 |
| :--- | :--- | :--- | :--- |
| **Minecraft: Wii U Edition** (`DualScreen v688`) | `byoa/minecraft-dualscreen-v688.ppack` | `8.95 MB` (`9,387,174 B`) | `aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6` |
| **Buckshot Roulette** (`v55`, all 28 GX2 shaders) | `byoa/buckshot-wiiu-clean-v55.ppack` | `55.6 KB` (`56,958 B`) | `a904c8ebbb2945c41211341f27045b168b2cb8881301b91a0224cba883c21583` |
| **Animal Crossing: New Horizons** (runtime pack) | `ACNH_WiiU_Runtime_W.10.3-safe-nolog.zip` | `4.13 MiB` (`4,332,824 B`) | `b73687f98582882a2c14b4a8d584a1805bc8eeb6cde3188bab0352210f1cfaa4` |
| **ACNH Builder Kit (macOS arm64)** | `acnh-builder-kit-macos-arm64.tar.gz` | `64.34 MiB` (`67,466,035 B`) | `a4fda3025a3ec28c40d311fec3ef2b823d9ea98fb8973abd1b3b6764a20b6429` |
| **ACNH Builder Kit (Windows x64)** | `acnh-builder-kit-windows-x64.zip` | `84.69 MiB` (`88,802,959 B`) | `fd19bcbd668e50445144472aec717a1bf2b59654d8a9dbc47e3aaa7461e725c3` |
| **ACNH Builder Kit (Linux x64)** | `acnh-builder-kit-linux-x64.tar.gz` | `93.02 MiB` (`97,534,329 B`) | `f2b4b0e6d58d2a73816b3da4d14f398410b53be2ab90eeb18a7bd110128aab25` |
