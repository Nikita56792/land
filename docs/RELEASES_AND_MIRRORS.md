# Релизы и зеркала Parhelio (`dl.parhelio.ru` ↔ `parhelio-dl.s3.cloud.ru`)

Все установочные образы настольных приложений, **Parhelio Launcher `1.5.0`** и **4 автономных сборщиков Wii U `1.5.0`** раздаются с облачных зеркал Parhelio (и дублируются в GitHub Releases с `SHA256SUMS.txt`). Готовые игровые архивы WUP/WUHB на сайте, в документации и на GitHub **не распространяются** — порты собираются локально на компьютере пользователя из его собственной легальной копии игры (**BYOA**).

---

## 1. Облачные хранилища и бюджет Free Tier

| Зеркало | Провайдер / Бакет | Публичный URL | Free Tier | Назначение |
| :--- | :--- | :--- | :--- | :--- |
| **РФ / СНГ** | Cloud.ru Evolution (`parhelio-ru-storage`, домен `parhelio-dl`) | `https://parhelio-dl.s3.cloud.ru` | **15 ГБ** хранения · **10 ТБ/мес** трафика | Настольные установщики и чистые BYOA-паки |
| **Мир** | Cloudflare R2 (`parhelio-wstorage`, EEUR) | `https://dl.parhelio.ru` | **10 ГБ** хранения · **безлимит** трафика ($0 egress) | Настольные установщики и чистые BYOA-паки |
| **Сайт РФ** | Yandex Object Storage (`parhelio.ru`) | `https://parhelio.ru` | ~2–5 ₽/мес (~15 МБ статики) | Сайт и документация |
| **Сайт Мир** | Cloudflare Workers Static Assets (`parhelio`) | `https://global.parhelio.ru` | Free Plan (100k req/day) | Глобальный CDN сайта |

---

## 2. Реестр опубликованных настольных релизов (`/releases/`)

Каждый файл хранится с одинаковым именем в `releases/` на обоих зеркалах (`https://parhelio-dl.s3.cloud.ru/releases/<file>` и `https://dl.parhelio.ru/releases/<file>`):

### Приложения для macOS (Apple Silicon)

| Приложение | Версия | Файл в `/releases/` | Размер | Репозиторий исходного кода | Локальный источник на Mac |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 МБ` (`28,236,673 B`) | `https://github.com/Nikita56792/epidaurus` | `/Users/nikitasyzdykov/Kraken Disk/Desktop/what-to-do/realgame/app/build/Epidaurus-0.2.0.dmg` |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 МБ` (`10,743,471 B`) | `https://github.com/Nikita56792/kraken` | `/Users/nikitasyzdykov/Kraken Disk/Desktop/kraken/dist/Kraken-0.4.0.pkg` |

### Parhelio Launcher (`v1.5.0`, Rust + Tauri v2 — BYOA)

Исходный код: `https://github.com/Nikita56792/parhelio-launcher`

| Платформа | Версия | Файл в `/releases/` | Формат / Архитектура | Сборка |
| :--- | :--- | :--- | :--- | :--- |
| **macOS** | `v1.5.0` | `Parhelio-Launcher-1.5.0-macos-arm64.dmg` | Apple Silicon (`arm64`) `.dmg` (ad-hoc `codesign --deep`) | Локально + GitHub Actions |
| **Windows** | `v1.5.0` | `Parhelio-Launcher-1.5.0-windows-x64.exe` | `x86_64` NSIS Installer `.exe` | GitHub Actions (`windows-latest`) |
| **Linux (AppImage)** | `v1.5.0` | `Parhelio-Launcher-1.5.0-linux-x64.AppImage` | `x86_64` portable `.AppImage` | GitHub Actions (`ubuntu-latest`) |
| **Linux (Debian/Ubuntu)** | `v1.5.0` | `Parhelio-Launcher-1.5.0-linux-x64.deb` | `x86_64` `.deb` пакет | GitHub Actions (`ubuntu-latest`) |

### Автономные сборщики Wii U (`v1.5.0` — BYOA)

Исходный код: `https://github.com/Nikita56792/parhelio-builders`. Каждый сборщик публикуется в 4 форматах (`-1.5.0-macos-arm64.dmg`, `-1.5.0-windows-x64.exe`, `-1.5.0-linux-x64.AppImage`, `-1.5.0-linux-x64.deb`) и локально собирает порт из легальной копии игры пользователя:

| Проект | Версия / Title ID | Префикс артефактов в `/releases/` | Выходной формат на стороне пользователя |
| :--- | :--- | :--- | :--- |
| **Animal Crossing: New Horizons** | `Wave W.10.4-safe` · `0005000021AC0001` | `ACNH-WiiU-Builder-1.5.0-*` | WUP Installer → `sd:/install/ACNH_WiiU_WUP_NoLog/` (или папка Cemu) |
| **Minecraft: Wii U Edition** | `v688` · `00050000101D7500` | `Minecraft-WiiU-Builder-1.5.0-*` | Aroma `.wuhb` → `sd:/wiiu/apps/` или WUP Installer → `sd:/install/Minecraft_WiiU/` |
| **Buckshot Roulette** | `Build 127 / v55` · `000500001337B001` | `Buckshot-Roulette-WiiU-Builder-1.5.0-*` | Aroma `.wuhb` → `sd:/wiiu/apps/` или WUP Installer → `sd:/install/BuckshotRoulette_WiiU/` |
| **Slime Rancher** | `v45 NoLog` · `0005000021000002` | `Slime-Rancher-WiiU-Builder-1.5.0-*` | WUP Installer → `sd:/install/SlimeRancher_WiiU_NoLog/` (или папка Cemu) |
| **Subnautica** | `R&D v18` · `0005000021000003` | *(в разработке)* | Планируется адаптер BYOA |

---

## 3. Политика BYOA

Готовые WUP/WUHB-архивы игр не публикуются в открытых списках загрузок и не синхронизируются скриптом `scripts/sync-mirrors.sh`. Локальная сборка выполняется непосредственно в `Parhelio Launcher 1.5.0` или в соответствующем автономном сборщике поверх пользовательского дампа игры.
