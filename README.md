# Parhelio (`parhelio.ru`) — Порты игр на Wii U и нативные приложения для macOS

Официальный сайт: **[parhelio.ru](https://parhelio.ru)** (РФ/СНГ) · **[global.parhelio.ru](https://global.parhelio.ru)** (Мир)  
Репозиторий: [Nikita56792/land](https://github.com/Nikita56792/land).

## Разделы сайта

- **Wii U Ports (`#games`)** — двухэкранные порты для Nintendo Wii U (TV + GamePad), собираемые локально из вашей легальной копии игры (**BYOA**) через **Parhelio Launcher 1.5.0** ([parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher)) или отдельные **автономные сборщики 1.5.0** ([parhelio-builders](https://github.com/Nikita56792/parhelio-builders)):
  - **Animal Crossing: New Horizons (`Wave W.10.4-safe`)** — статическая рекомпиляция Switch `v1.0.0` `AArch64 → PPC32` (`13` модулей Cafe OS, `2 278` C HLE, `7 459` шейдеров GX2, `18.7–21.8 FPS` на реальной Wii U; локальная сборка WUP).
  - **Minecraft: Wii U Edition (`v688`)** — C++-реконструкция RedHills с кооперативом на двух независимых экранах (`SeparateGamePad`), апскейлом `720p→1080p AMD FidelityFX CAS` и раздельным звуком AX DSP на Core 2 (локальная сборка `.wuhb` / WUP).
  - **Buckshot Roulette (`Build 127 / v55`)** — нативный C++20/PowerPC/WUT рантайм (`28` шейдеров GX2, AMD CAS, AX IMA-ADPCM, динамик Wii Remote, вибрация VPAD/WPAD) + локальный PvP 1v1 (TV ↔ GamePad; локальная сборка `.wuhb` / WUP).
  - **Slime Rancher (`v45 NoLog`)** — 100% Full-AOT Unity 5.6.5p4 (`50 736` методов), Core 2 Paired Singles SIMD (`slime_wiiu.rpl`), Dual-Volume WPVS, OnscreenTV-CAS, аппаратный GCADPCM и живая карта MapUI `854×480` на GamePad (локальная сборка WUP).
  - **Subnautica (`R&D v18`)** — экспериментальный Full-AOT порт (`45 582` метода, `5 600` GX2-шейдеров, Single-RT WBOIT, `432p→720p CAS`).
- **Mac Apps (`#apps`)** — нативные приложения под Apple Silicon:
  - **Epidaurus** (`v0.2.0`), **Kraken** (`v0.4.0`).
- **Parhelio Launcher & Standalone Builders (`#launcher`)** — нативные настольные инструменты `v1.5.0` (macOS `arm64.dmg`, Windows `x64.exe`, Linux `x64.AppImage` и `x64.deb`). Готовые игровые архивы WUP/WUHB не распространяются.

## Инфраструктура и зеркала

- **Сайт:** `parhelio.ru` (Yandex Object Storage, DNS-only) + `global.parhelio.ru` (Cloudflare Workers Static Assets) + GitHub Pages.
- **Файлы (`/releases/`):** автовыбор зеркала (`SmartMirror`) между **Cloud.ru Evolution S3** (`parhelio-ru-storage`, РФ/СНГ) и **Cloudflare R2** (`dl.parhelio.ru`, мир).
- **Синхронизация с Mac:**
  ```bash
  ./scripts/setup-rclone.sh --gh-secrets
  ./scripts/sync-mirrors.sh --all
  ```

## Лицензия

Исходный код сайта, документации и Parhelio Launcher распространяется под лицензией **MIT** (см. [LICENSE](LICENSE)).

Программное обеспечение предоставляется **«КАК ЕСТЬ» (`AS IS`)**, без каких-либо явных или подразумеваемых гарантий; авторы не несут ответственности за любой возможный ущерб (подробнее — [LICENSE](LICENSE)).
