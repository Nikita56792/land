---
id: mirrors-and-deploy
title: "Двухконтурная инфраструктура, SmartMirror и независимый деплой"
sidebar_label: "Зеркала и инфраструктура"
sidebar_position: 2
description: "Топология parhelio.ru (Yandex + Cloud.ru) и global.parhelio.ru (Cloudflare Workers + R2), алгоритм SmartMirror, заголовки кеширования, CORS и деплой без зависимости от GitHub."
---

# Двухконтурная инфраструктура, SmartMirror и независимый деплой

Инфраструктура Parhelio спроектирована под три инженерных требования:

1. **Прямая доступность в РФ и СНГ без VPN** — статика и многогигабайтные релизы не должны зависеть от проксирования через Cloudflare, подверженного фильтрации ТСПУ.
2. **Минимальная задержка для глобальной аудитории** — раздача статики и бинарников с мировых Edge-узлов с нулевой тарификацией исходящего трафика (zero egress).
3. **Нулевая критическая зависимость от GitHub** — удаление репозитория, ограничения API или блокировка аккаунта на GitHub не должны прерывать работу сайта, вики, зеркал и процесса выкладки обновлений.

---

## 1. Топология двух независимых контуров

Веб-приложение (включая собранную документацию Docusaurus в `/docs/`) и все бинарные релизы реплицируются в два полностью независимых облачных контура:

| Контур | Веб-статика и вики | Файловое зеркало (`/releases/`) | Бюджет / Free Tier | Текущее занятие |
| :--- | :--- | :--- | :--- | :--- |
| **РФ / СНГ** | `https://parhelio.ru` — Yandex Object Storage (бакет `parhelio.ru`, `213.180.193.247`) | `https://parhelio-dl.s3.cloud.ru` — Cloud.ru Evolution (бакет `parhelio-ru-storage`, домен `parhelio-dl`) | Yandex: ~2–5 ₽/мес; Cloud.ru: `15 ГБ` хранения, `10 ТБ/мес` трафика | Статика `~15 МБ`, 13 файлов (`11` в корне + `2` `.ppack` в `/releases/byoa/`): `8.05 GiB` (`8.64 ГБ` / `8 641 798 752 Б`, `~58%`, свободно `~6.36 ГБ`) |
| **Мир (Global)** | `https://global.parhelio.ru` — Cloudflare Workers Static Assets (`parhelio`, `wrangler.jsonc`) | `https://dl.parhelio.ru` — Cloudflare R2 (бакет `parhelio-wstorage`, регион EEUR) | Workers: Free Plan (`100k` запросов/сутки); R2: `10 ГБ` хранения, безлимитный трафик (`0` за egress) | Статика `~15 МБ`, 13 файлов (`11` в корне + `2` `.ppack` в `/releases/byoa/`): `8.05 GiB` (`8.64 ГБ` / `8 641 798 752 Б`, `~86%`, свободно `~1.36 ГБ`) |

### Карта DNS и TLS зоны `parhelio.ru`

Зона `parhelio.ru` делегирована у регистратора Timeweb на NS-серверы Cloudflare (`keenan.ns.cloudflare.com`, `robin.ns.cloudflare.com`):

| DNS-запись | Тип | Целевое значение | Режим Cloudflare | Назначение |
| :--- | :--- | :--- | :--- | :--- |
| `parhelio.ru` | `CNAME` (auto-flatten) | `parhelio.ru.website.yandexcloud.net` | **DNS-only** | Прямой доступ к Yandex Object Storage в обход прокси Cloudflare |
| `_acme-challenge.parhelio.ru` | `CNAME` | `fpq2i73ia5gugfcfijo3.cm.yandexcloud.net` | **DNS-only** | Автоматическая DNS-01 валидация и автопродление Let's Encrypt в Yandex Certificate Manager |
| `global.parhelio.ru` | `AAAA` (Worker) | `100::` (Worker `parhelio`) | **Proxied** | Глобальное CDN-зеркало статики и документации |
| `*.global.parhelio.ru` | `AAAA` (Worker) | `100::` (Worker `parhelio`) | **Proxied** | Превью-версии Cloudflare Workers |
| `www.parhelio.ru` | `AAAA` (Worker) | `100::` (Worker `parhelio`) | **Proxied** | Запасная точка входа через Cloudflare |
| `dl.parhelio.ru` | `CNAME` (R2) | `public.r2.dev` (`parhelio-wstorage`) | **Proxied** | Глобальное файловое зеркало релизов |

Сетевые параметры TLS/HTTP зоны `parhelio.ru` в Cloudflare:
- `SSL/TLS`: `Full`, `Always Use HTTPS`: `on`, `Minimum TLS Version`: `1.2`, `TLS 1.3`: `on`, `HTTP/3`: `on`, `Brotli`: `on`.
- **`ECH (Encrypted Client Hello)`: `off`** — отключено намеренно, поскольку ТСПУ российских операторов часто сбрасывают TLS-сессии Cloudflare с активным расширением ECH.

### Диаграмма топологии и маршрутизации

```mermaid
flowchart TD
    UserRU["Клиент РФ / СНГ"] -->|"HTTPS напрямую (DNS-only)"| YC["parhelio.ru (Yandex Object Storage)"]
    UserGL["Клиент вне РФ / СНГ"] -->|"Открывает parhelio.ru или global.parhelio.ru"| CFW["global.parhelio.ru (Cloudflare Workers Static Assets)"]

    YC --> SM["Страница загрузки"]
    CFW --> SM
    SM -->|"HEAD файла"| CloudRU["Cloud.ru"]
    SM -->|"HEAD файла"| R2["Cloudflare R2"]

    Dev["Рабочая станция разработчика"] -->|"deploy-site.sh (rclone sync)"| YC
    Dev -->|"deploy-site.sh (wrangler deploy)"| CFW
    Dev -->|"sync-mirrors.sh --files (rclone copyto)"| CloudRU
    Dev -->|"sync-mirrors.sh --files (rclone copyto)"| R2
```

---

## 2. Как сайт выбирает зеркало

При открытии страницы загрузки браузер параллельно отправляет на оба зеркала запросы `HEAD` для каждого файла. Ссылка ведёт на зеркало, которое первым подтвердило наличие нужного пакета. Проверка получает заголовки ответа без загрузки самого файла.

Успешный выбор действует пять минут для этого файла. Если нажать ссылку во время проверки, загрузка дождётся результата. Общий таймаут составляет 2,8 секунды. Если оба зеркала ответили ошибкой, страница сообщает о недоступности файла. Когда браузер не может прочитать ответы, сохраняется прямая ссылка на одно из непроверенных зеркал.

На публичном домене запросы идут из браузера к хранилищам. При локальном запуске через Vite запросы заголовков проходят через сервер предпросмотра на том же компьютере.

---

## 3. Кеширование, CORS и упаковка WUP-архивов

### Заголовки `Cache-Control`

| Категория объектов | Заголовок `Cache-Control` | Дополнительно |
| :--- | :--- | :--- |
| Хешированные бандлы сайта (`dist/`, кроме `index.html`) | `public, max-age=31536000, immutable` | Синхронизация с `--exclude "index.html"` |
| Релизные файлы (`/releases/*`) | `public, max-age=31536000, immutable` | Имена версионированы по тегу / сборке |
| Входная страница `index.html` | `public, max-age=0, must-revalidate` | `Content-Type: text/html; charset=utf-8` |
| Маркер доступности `ping.txt` | `no-store` | `Content-Type: text/plain; charset=utf-8` |

### Политика CORS файловых бакетов

Оба бакета (`parhelio-ru-storage` в Cloud.ru и `parhelio-wstorage` в Cloudflare R2) имеют идентичную конфигурацию CORS:

```text
AllowedOrigins: https://parhelio.ru, https://www.parhelio.ru, https://global.parhelio.ru,
                https://parhelio.silent-echoes16.workers.dev, http://localhost:5173, http://127.0.0.1:5173
AllowedMethods: GET, HEAD
AllowedHeaders: *
ExposeHeaders:  Content-Length, Content-Range, ETag, Accept-Ranges
MaxAgeSeconds:  86400
```

Открытие заголовков `Content-Length`, `Content-Range` и `Accept-Ranges` критично для корректной работы клиентских проб и многопоточных Range-запросов.

### Правило упаковки WUP Installer (`zip -0 -r`)

Содержимое пакетов WUP Installer (`.app`, `.h3`, `title.cert`, `title.tik`, `title.tmd`) зашифровано Nintendo NUS с использованием AES-CBC. Зашифрованные данные обладают высокой энтропией и практически не сжимаются алгоритмом Deflate, при этом сжатие тратит процессорное время на сборке и замедляет последующую распаковку на SD-карту.

Скрипт `scripts/sync-mirrors.sh` упаковывает каталоги WUP строго в режиме **Store (без сжатия)** с сохранением корневой директории тайтла и исключением метафайлов macOS:

```bash
(cd "$parent_dir" && zip -0 -r -q "$out_zip" "$base_name" -x "*.DS_Store")
```

---

## 4. Независимый прямой деплой (без GitHub)

Все учётные данные S3 и опциональный `CLOUDFLARE_API_TOKEN` хранятся исключительно локально вне Git в файле `~/.parhelio-keys.env` (`chmod 600`).

### Настройка `rclone` (`scripts/setup-rclone.sh`)

Скрипт читает переменные из `~/.parhelio-keys.env` и генерирует три S3-профиля в `~/.config/rclone/rclone.conf` (`chmod 600`):
- `cloudru` — endpoint `https://s3.cloud.ru`, регион `ru-central-1`, `force_path_style = true`, `no_check_bucket = true`; при наличии `CLOUDRU_TENANT_ID` идентификатор ключа автоматически склеивается в требуемый Cloud.ru Evolution формат `<tenant_id>:<key_id>`.
- `yandex` — endpoint `https://storage.yandexcloud.net`, регион `ru-central1`, `no_check_bucket = true`.
- `r2` — endpoint `https://<account_id>.r2.cloudflarestorage.com`, провайдер `Cloudflare`, регион `auto`, `no_check_bucket = true`.

### Выкладка сайта и документации (`scripts/deploy-site.sh`)

Команда `npm run build` последовательно собирает основное приложение и вики Docusaurus (`tsc -b && vite build && npm --prefix wiki run build`) в каталог `dist/`. Конфигурация `wrangler.jsonc` задаёт отдачу `dist/` через Cloudflare Workers Static Assets с режимом `not_found_handling: "single-page-application"` и включённой `observability`.

```bash
# Полный прямой деплой на оба контура (Yandex + Cloudflare Workers)
./scripts/deploy-site.sh

# Точечное обновление одного контура
./scripts/deploy-site.sh --yandex
./scripts/deploy-site.sh --cf
```

Этапы скрипта:
1. Сборка `dist/` через `npm run build`.
2. `rclone sync dist yandex:parhelio.ru` (`--transfers 8 --fast-list`, исключая `index.html`, с `immutable`), затем `rclone copyto dist/index.html` с `max-age=0, must-revalidate`.
3. `npx --yes wrangler deploy` (использует `CLOUDFLARE_API_TOKEN` или сессию `npx wrangler login`).

### Синхронизация релизов (`scripts/sync-mirrors.sh`)

```bash
# Упаковать WUP-каталоги (store mode) и залить ping.txt + релизы на оба зеркала
./scripts/sync-mirrors.sh --files

# Выборочная синхронизация одного зеркала
./scripts/sync-mirrors.sh --files --r2
./scripts/sync-mirrors.sh --files --cloudru
```

Загрузка бинарников выполняется командой `rclone copyto` с параметрами `--s3-no-check-bucket --s3-chunk-size 16M --s3-upload-concurrency 4` и заголовком `Cache-Control: public, max-age=31536000, immutable`.

:::note Статус GitHub Actions
Workflow `.github/workflows/deploy-pages.yml` оставлен как вспомогательный зеркальный конвейер. При недоступности GitHub вся живая инфраструктура (`parhelio.ru`, `global.parhelio.ru`, `parhelio-dl.s3.cloud.ru`, `dl.parhelio.ru`) и прямой деплой через `deploy-site.sh` и `sync-mirrors.sh` сохраняют полную работоспособность.
:::

---

## 5. Реестр опубликованных релизов (`/releases/`)

Все перечисленные 13 файлов — 11 корневых релизов и 2 чистых патч-пака в `/releases/byoa/` (итого `8.05 GiB` / `8.64 ГБ` / `8 641 798 752 Б`) — реплицированы с идентичными именами на обоих зеркалах (`https://parhelio-dl.s3.cloud.ru/releases/<path>` и `https://dl.parhelio.ru/releases/<path>`).

### Порты для Nintendo Wii U

| Проект | Версия / Title ID | Файл в `/releases/` | Размер | Формат и назначение |
| :--- | :--- | :--- | :--- | :--- |
| **Minecraft: Wii U Edition** | `Update v688` · `00050000101D7500` | `Minecraft.WiiU.wuhb` | `1.41 ГБ` (`1 510 064 148 Б`) | Aroma `.wuhb` → `sd:/wiiu/apps/` |
| **Minecraft: Wii U Edition** | `Update v688` · `00050000101D7500` | `Minecraft_WiiU-WUP.zip` | `1.44 ГБ` (`1 541 515 992 Б`) | WUP Store `.zip` → `sd:/install/Minecraft_WiiU/` |
| **Buckshot Roulette** | `Build 127 / v55` · `000500001337B001` | `BuckshotRoulette.wuhb` | `303 МБ` (`318 170 452 Б`) | Aroma `.wuhb` → `sd:/wiiu/apps/` |
| **Buckshot Roulette** | `Build 127 / v55` · `000500001337B001` | `BuckshotRoulette_WiiU-WUP.zip` | `313 МБ` (`328 673 320 Б`) | WUP Store `.zip` → `sd:/install/BuckshotRoulette_WiiU/` |
| **Slime Rancher** | `v45 NoLog` · `0005000021000002` | `SlimeRancher_WiiU_NoLog-WUP.zip` | `918 МБ` (`962 475 312 Б`) | WUP `.zip` → `sd:/install/SlimeRancher_WiiU_NoLog/` |
| **Animal Crossing: NH** | `Wave W.10.3-safe` · `0005000021AC0001` | `ACNH_WiiU_NoLog-WUP.zip` | `3.54 ГБ` (`3 802 936 766 Б`) | WUP Store `.zip` → `sd:/install/ACNH_WiiU_WUP_NoLog/` |
| **Subnautica** | `R&D v18` · `0005000021000003` | *(не опубликован)* | `9.2 ГБ` (внутр. WUP) | R&D, прорабатывается формат адаптера |

### Приложения для macOS (Apple Silicon)

| Приложение | Версия | Файл в `/releases/` | Размер | Формат |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 МБ` (`28 236 673 Б`) | Образ `.dmg` (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 МБ` (`10 743 471 Б`) | Установщик `.pkg` (SHA-256 `d2982975...`) |

### Parhelio Launcher и ACNH Wii U Builder (`v1.4.1`)

| Приложение и платформа | Файл в `/releases/` | Размер | SHA-256 | Формат и архитектура |
| :--- | :--- | :--- | :--- | :--- |
| **Parhelio Launcher · macOS** | `Parhelio-Launcher-1.4.1-macos-arm64.dmg` | `7.4 МБ` (`7 752 855 Б`) | `08d6ffc5f8429438d11159c9f206cd340b1172a92cf362fad164c55788b80028` | `arm64` `.dmg` (UDZO, ad-hoc `codesign --deep`) |
| **Parhelio Launcher · Windows** | `Parhelio-Launcher-1.4.1-windows-x64.exe` | `5.9 МБ` (`6 234 602 Б`) | `19b56f5fe2550d8e08652386e1c3fae10e013dd71ecce44d3ba0d6f38e5759c6` | `x86_64` MSVC NSIS `.exe` |
| **Parhelio Launcher · Linux** | `Parhelio-Launcher-1.4.1-linux-x64.AppImage` | `82.6 МБ` (`86 637 048 Б`) | `091fc6ea634bab52dfc0e21ed86c47a33c51f0f75d88062cc18b2cc2911d0fb9` | `x86_64` `.AppImage` (`ubuntu-22.04`, `glibc 2.35`) |
| **ACNH Wii U Builder · macOS** | `ACNH-WiiU-Builder-1.4.1-macos-arm64.dmg` | `7.4 МБ` (`7 774 938 Б`) | `3732614dbe9a0b7d69102180728ab897b9f08e0216c0e0a79c291c68f0ff8ec6` | `arm64` `.dmg` (UDZO, ad-hoc `codesign --deep`) |
| **ACNH Wii U Builder · Windows** | `ACNH-WiiU-Builder-1.4.1-windows-x64.exe` | `5.9 МБ` (`6 221 712 Б`) | `e98c1957537c7382fea68ba9862e3607b757dbf592235ab5702c533251ab2a8f` | `x86_64` MSVC NSIS `.exe` |
| **ACNH Wii U Builder · Linux** | `ACNH-WiiU-Builder-1.4.1-linux-x64.AppImage` | `82.6 МБ` (`86 624 760 Б`) | `2fb93ba922336fe7b51f66e6694d4a5dae2a5fc6a0d74522dc2c2dd7797fed17` | `x86_64` `.AppImage` (`ubuntu-22.04`, `glibc 2.35`) |

### Чистые патч-паки и clean-room комплект ACNH (`/releases/`)

Патч-паки и clean-room комплекты содержат только собственные компоненты сборки Parhelio без оригинальных игровых ресурсов; загружаются в Parhelio Launcher `v1.4.1` с обязательной проверкой SHA-256 (итого на обоих зеркалах синхронизировано `21` объект / `8.36 GiB` / `8 971 644 237 Б`).

| Проект / сборщик | Файл в `/releases/` | Размер | SHA-256 | Назначение |
| :--- | :--- | :--- | :--- | :--- |
| **Minecraft: Wii U Edition** (`minecraft-wiiu`) | `byoa/minecraft-dualscreen-v688.ppack` | `8.95 МБ` (`9 387 174 Б`) | `aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6` | Патч-пак DualScreen `v688` для побитово точной сборки из розничной копии (EUR/USA/JPN) |
| **Buckshot Roulette** (`buckshot-roulette`) | `byoa/buckshot-wiiu-clean-v55.ppack` | `55.6 КБ` (`56 958 Б`) | `a904c8ebbb2945c41211341f27045b168b2cb8881301b91a0224cba883c21583` | Чистый патч-пак `v55` (включая все 28 шейдеров GX2) для ПК-копии Godot 4 (Steam / itch.io) |
| **Animal Crossing: New Horizons** (`acnh_builder`) | `ACNH_WiiU_Runtime_W.10.3-safe-nolog.zip` | `4.13 МиБ` (`4 332 824 Б`) | `b73687f98582882a2c14b4a8d584a1805bc8eeb6cde3188bab0352210f1cfaa4` | Clean-room рантайм Wii U для локальной сборки и ~10-секундных обновлений |
| **ACNH Builder Kit (macOS arm64)** | `acnh-builder-kit-macos-arm64.tar.gz` | `64.34 МиБ` (`67 466 035 Б`) | `a4fda3025a3ec28c40d311fec3ef2b823d9ea98fb8973abd1b3b6764a20b6429` | Автономный кит macOS (`devkitpro` + Python 3.12 + CafeGLSL `minos 11.0`) + манифест `acnh-builder-kit-manifest.json` (`1 909 Б`) |
| **ACNH Builder Kit (Windows x64)** | `acnh-builder-kit-windows-x64.zip` | `84.69 МиБ` (`88 802 959 Б`) | `fd19bcbd668e50445144472aec717a1bf2b59654d8a9dbc47e3aaa7461e725c3` | Автономный кит Windows (`devkitpro` + Python 3.12 + MinGW static CLIs, PE DLL-аудит) |
| **ACNH Builder Kit (Linux x64)** | `acnh-builder-kit-linux-x64.tar.gz` | `93.02 МиБ` (`97 534 329 Б`) | `f2b4b0e6d58d2a73816b3da4d14f398410b53be2ab90eeb18a7bd110128aab25` | Автономный кит Linux (`devkitpro` + Python 3.12 + `musl` static CLIs, `debian:12-slim`) |
