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
| **РФ / СНГ** | `https://parhelio.ru` — Yandex Object Storage (бакет `parhelio.ru`, `213.180.193.247`) | `https://parhelio-dl.s3.cloud.ru` — Cloud.ru Evolution (бакет `parhelio-ru-storage`, домен `parhelio-dl`) | Yandex: ~2–5 ₽/мес; Cloud.ru: `15 ГБ` хранения, `10 ТБ/мес` трафика | Статика `~15 МБ`, настольные установщики и чистые BYOA-паки |
| **Мир (Global)** | `https://global.parhelio.ru` — Cloudflare Workers Static Assets (`parhelio`, `wrangler.jsonc`) | `https://dl.parhelio.ru` — Cloudflare R2 (бакет `parhelio-wstorage`, регион EEUR) | Workers: Free Plan (`100k` запросов/сутки); R2: `10 ГБ` хранения, безлимитный трафик (`0` за egress) | Статика `~15 МБ`, настольные установщики и чистые BYOA-паки |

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

## 3. Кеширование, CORS и политика BYOA-дистрибуции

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

### Политика BYOA и локальная сборка пакетов Wii U

Parhelio **не публикует и не раздаёт готовые игровые архивы `.wuhb` и WUP** на сайте, в документации и на GitHub. Для всех готовых портов Wii U распространяются исключительно:

- единое настольное приложение **[Parhelio Launcher `1.5.1`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- четыре специализированных **автономных сборщика `1.5.1`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
- чистые патч-паки и наборы рантайма без оригинальных игровых ресурсов.

Итоговые пакеты для Wii U (`.wuhb` для Aroma, шифрованный каталог WUP Installer или расшифрованная папка для Cemu) формируются локально на компьютере пользователя из его собственной легально приобретённой копии игры.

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
# Залить ping.txt и установщики приложений Parhelio на оба зеркала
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

## 5. Реестр опубликованных настольных релизов (`/releases/`)

Все перечисленные установщики приложений и сборщиков реплицируются с идентичными именами на обоих зеркалах (`https://parhelio-dl.s3.cloud.ru/releases/<file>` и `https://dl.parhelio.ru/releases/<file>`). Ниже указаны точные верифицированные размеры и контрольные суммы `SHA-256` для релизов `v1.5.1` (дублируются в `SHA256SUMS.txt` на страницах релизов GitHub).

### Приложения для macOS (Apple Silicon)

| Приложение | Версия | Файл в `/releases/` | Размер | Формат |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 МБ` (`28 236 673 Б`) | Образ `.dmg` (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 МБ` (`10 743 471 Б`) | Установщик `.pkg` (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.1` — все порты Wii U в одном приложении)

Исходный код и релиз: [Nikita56792/parhelio-launcher `v1.5.1`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.1) (MIT).

| Платформа | Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.1-macos-arm64.dmg` | `6.19 МиБ` (`6 490 939 Б`) | `5f36cf36451f3c3db49e8a5093edda82ec21a7b4c185bd7d564351d8832a355b` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.1-windows-x64.exe` | `5.00 МиБ` (`5 242 245 Б`) | `0a84ec856a8bf0b8f5fba70aee4c5e38e5f5e29fe47bba5175b67628a7c8c429` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.1-linux-x64.AppImage` | `81.40 МиБ` (`85 359 096 Б`) | `6dd32f155ff2f3e09e5f7015fa268438d62edec64f95e97b2550af3e9b21650f` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.1-linux-x64.deb` | `6.94 МиБ` (`7 275 320 Б`) | `94008d3988ac04c3fee53d036b08275c46da84e928162eb246d02c977d4f8f54` |

### Автономные сборщики Wii U (`v1.5.1` — по одному приложению на игру)

Исходный код и релиз: [Nikita56792/parhelio-builders `v1.5.1`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.1). Каждый сборщик доступен в 4 форматах (`-1.5.1-macos-arm64.dmg`, `-1.5.1-windows-x64.exe`, `-1.5.1-linux-x64.AppImage`, `-1.5.1-linux-x64.deb`) и локально собирает порт из пользовательской копии игры:

| Игра / Версия порта | Префикс артефактов в `/releases/` | Поддерживаемые выходные форматы |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.4-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.1-*` | WUP Installer / расшифрованная папка (из копии Switch `v1.0.0`, ACNH Kit `1.5.1` со встроенным статическим `ffmpeg` и `256×128` Wii U `bootMovie`) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.1-*` | Aroma `.wuhb` / WUP Installer / расшифрованная папка (из копии `v688`) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.1-*` | Aroma `.wuhb` / WUP Installer / расшифрованная папка (из ПК-копии) |
| **Slime Rancher** (`v45 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.1-*` | WUP Installer / расшифрованная папка (из ПК-копии `v1.2.2`) |

#### Верифицированные размеры и SHA-256 автономных сборщиков (`v1.5.1`)

| Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 МиБ` (`6 478 324 Б`) | `9292a8469fc57a5bfdd0e9912b6969ce8b556d50a9c7ed25bb5271d03d4174e2` |
| `ACNH-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 МиБ` (`5 230 325 Б`) | `579a113fff57d3bc0f3a648864dcce1da019c93180c4de6acf81745d862a47ae` |
| `ACNH-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 МиБ` (`85 338 616 Б`) | `f75f9c00d30093a24928965b232c307112d441dbe9d11066c4c5deb1f8949a51` |
| `ACNH-WiiU-Builder-1.5.1-linux-x64.deb` | `6.92 МиБ` (`7 260 990 Б`) | `982ffea7e2c74726cd2af4425aae70d788d4e02d3671e962a41635a2cb5fe2ae` |
| `Minecraft-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 МиБ` (`6 478 907 Б`) | `e65285272b34a2b90971a657cdb44d44292eb0a81d3b00771defe3e5fab1f1e3` |
| `Minecraft-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 МиБ` (`5 227 223 Б`) | `9263f72b1e529bfd18b43d57d4a2e7d1b03afc3b810e42450019f3e8611ec47b` |
| `Minecraft-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 МиБ` (`85 338 616 Б`) | `a89eec875ae7672cba823698c20bac9116e0e52399f74b2e6a777e018981d65d` |
| `Minecraft-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 МиБ` (`7 261 806 Б`) | `23793a657a0f1953544d2b5a024cf48a6de3794388f2f203c47b4eeb579a28d0` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 МиБ` (`6 478 871 Б`) | `f1232082bba392ea0ce5da95eb030183b86439392819c124b6e154a1a1470839` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 МиБ` (`5 229 940 Б`) | `37c4ce51b9a43f604f10e469f04da91721046f9d78f28fe07eddbd519b24677d` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 МиБ` (`85 338 616 Б`) | `f17790efdde2d10ce81ad43adf6fa9d5bad9b3d8701396b95f3939f44a7eb6fa` |
| `Buckshot-Roulette-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 МиБ` (`7 261 696 Б`) | `b10ebb4d8eda78d6e0f4598f5bf5f06c67d601aa772cd37738f420b6629472ae` |
| `Slime-Rancher-WiiU-Builder-1.5.1-macos-arm64.dmg` | `6.18 МиБ` (`6 478 922 Б`) | `d23cfefccb83491ac6216da2d255dfa031afa7b90a6ed7a25ea08d53cf4dc24d` |
| `Slime-Rancher-WiiU-Builder-1.5.1-windows-x64.exe` | `4.99 МиБ` (`5 230 711 Б`) | `1de3e6fede900ca76af3c18fdded81e436469e686aa8ae0bf3e466d715b2d122` |
| `Slime-Rancher-WiiU-Builder-1.5.1-linux-x64.AppImage` | `81.39 МиБ` (`85 338 616 Б`) | `659734c08981920340c879b3fa7cbfd58466ffaf09f7b251525281383e862cdf` |
| `Slime-Rancher-WiiU-Builder-1.5.1-linux-x64.deb` | `6.93 МиБ` (`7 261 700 Б`) | `0b59c3cf300b60fa46cdf44836dd13d8529389b3a49a9d3b850947ad6feef5fd` |
