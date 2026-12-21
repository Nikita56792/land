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

- единое настольное приложение **[Parhelio Launcher `1.5.3`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- четыре специализированных **автономных сборщика `1.5.3`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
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

Все перечисленные установщики приложений и сборщиков реплицируются с идентичными именами на обоих зеркалах (`https://parhelio-dl.s3.cloud.ru/releases/<file>` и `https://dl.parhelio.ru/releases/<file>`). Ниже указаны точные верифицированные размеры и контрольные суммы `SHA-256` для релизов `v1.5.3` (дублируются в `SHA256SUMS.txt` на страницах релизов GitHub).

### Приложения для macOS (Apple Silicon)

| Приложение | Версия | Файл в `/releases/` | Размер | Формат |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 МБ` (`28 236 673 Б`) | Образ `.dmg` (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 МБ` (`10 743 471 Б`) | Установщик `.pkg` (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.3` — все порты Wii U в одном приложении)

Исходный код и релиз: [Nikita56792/parhelio-launcher `v1.5.3`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.3) (MIT).

| Платформа | Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.3-macos-arm64.dmg` | `6.22 МиБ` (`6 517 118 Б`) | `f46898be9d61652df0aed1b04149ce491ce031e5dd3ed93c2b9c4fba645c581c` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.3-windows-x64.exe` | `5.04 МиБ` (`5 287 099 Б`) | `3d54d2986fbb375f672575df61e50ac1196d97ccc48413d30dbd1b1b003ca7dc` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.3-linux-x64.AppImage` | `81.46 МиБ` (`85 416 440 Б`) | `5eaad5791c236d10e1a45a82d46b6b15b3c4f187b6b1c35bd26e475eea06c370` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.3-linux-x64.deb` | `6.99 МиБ` (`7 331 324 Б`) | `4bc36d89a49e9bc07ddebbdf9313c544fe1912fd448d9ed80d161d606a862026` |

### Автономные сборщики Wii U (`v1.5.3` — по одному приложению на игру)

Исходный код и релиз: [Nikita56792/parhelio-builders `v1.5.3`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.3). Каждый сборщик доступен в 4 форматах (`-1.5.3-macos-arm64.dmg`, `-1.5.3-windows-x64.exe`, `-1.5.3-linux-x64.AppImage`, `-1.5.3-linux-x64.deb`) и локально собирает порт из пользовательской копии игры:

| Игра / Версия порта | Префикс артефактов в `/releases/` | Поддерживаемые выходные форматы |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.5-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.3-*` | WUP Installer / расшифрованная папка (из копии Switch `v1.0.0`, ACNH Kit `1.5.2` / `W.10.5-safe-nolog` со встроенным `ffmpeg`, исправлением `bootMovie.h264` для ошибки `157-9999` и поддержкой SD на 8 ГБ) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.3-*` | Aroma `.wuhb` / WUP Installer / расшифрованная папка (из копии `v688`; порядок FST + некешируемая крипто-проверка чтения) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-*` | Aroma `.wuhb` / WUP Installer / расшифрованная папка (из ПК-копии; некешируемая проверка чтения и очистка macOS `._*`) |
| **Slime Rancher** (`v46 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.3-*` | WUP Installer / расшифрованная папка (из ПК-копии `v1.2.2`; фикс `0/0 = NaN` зависания на старте и логотипа загрузки, некешируемая проверка чтения и очистка macOS `._*`) |

#### Верифицированные размеры и SHA-256 автономных сборщиков (`v1.5.3`)

| Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 506 645 Б`) | `ecfca0c0e872bc4734d36a0ed70dcd6ecd2d5a9354ee9628aee35cb1c68dda1d` |
| `ACNH-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 276 320 Б`) | `40383493adfc65fe942fadcccc68d7135fc0cf88027ac1c890312838048953f7` |
| `ACNH-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 395 960 Б`) | `87304501856cd4bb83555228c3ec64466b69fa912ab3d8f507b1e135c4dfb84e` |
| `ACNH-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 319 456 Б`) | `7ebe6f18c671a86c705169e5a6526efd25aac7b666fdbf0ec131aac1970577d5` |
| `Minecraft-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 509 016 Б`) | `4b401224bd73a8ba3e0d547fd7d0ab4033cc94444a63f23e9dc3624d8392a138` |
| `Minecraft-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 277 552 Б`) | `588c2a6ea6352d8cbcd776b409c61271aaf178f5ed57a7fb587be171cf457871` |
| `Minecraft-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 400 056 Б`) | `98efbc25273189f5a08803ab0c7622e772abf49c2f42fe79ce68260e6542931b` |
| `Minecraft-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 322 170 Б`) | `9b2ec8bd4c8554f7c95c4a353fa2e021eaa8c056199daa1cc5067639d6e62082` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 508 869 Б`) | `13fad2d7dfece31d15ce33d072d560b53c3ebeff42e5be2972b0c28e34e6aa7d` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 276 932 Б`) | `e675882fd1938a6fdb56be7ad6e80ad0142bab0f9f46684006109c7664b17c3b` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 400 056 Б`) | `105bc280b5683219beb33c45181454143e5e5064a40ea225032e0a24b15bc85f` |
| `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 322 000 Б`) | `311a5860bfe86c815b08ff5e3b377d257dd705bb80ad56a4695b5b12e02107e2` |
| `Slime-Rancher-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 509 026 Б`) | `d12f170dffffda28890c2e210d36deec8ff861f1f3b48bd7195df97b02ad6714` |
| `Slime-Rancher-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 276 466 Б`) | `d81f61b54444b75fc0dec8b69caea199b732b3f79f0cf74c357d1cfcc531ad2c` |
| `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 400 056 Б`) | `67c5a3b744429ffb0338fc8c1469c4af491efc629c123a77f9499337e3ef0bab` |
| `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 322 204 Б`) | `47a49da26366a8c679099c9f4d6bc6bb686538d651bae6d2fe29b6ef459e20d1` |

#### ACNH Clean-Room Kit (`v1.5.2` / `W.10.5-safe-nolog`)

Чистые пакеты рантайма и сборочного окружения ACNH (без игровых ресурсов Nintendo), загружаемые автоматически лаунчером и `ACNH Wii U Builder 1.5.3`:

| Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- |
| `ACNH_WiiU_Runtime_W.10.5-safe-nolog.zip` | `4.11 МиБ` (`4 311 461 Б`) | `84b947640f41a5aaebaa67234f5dff4bb45d7aa84c2daba7730d2d023462218a` |
| `acnh-builder-kit-macos-arm64.tar.gz` | `68.91 МиБ` (`72 258 082 Б`) | `2bb7f9875d58d693ff66493f69f66990384c6bbfa1d97286c131f29fe9381460` |
| `acnh-builder-kit-windows-x64.zip` | `90.31 МиБ` (`94 698 265 Б`) | `8dad21f184e6aae5223e9e2310d6defde534f5963cf8dd60f1bc9b1d14bcdbeb` |
| `acnh-builder-kit-linux-x64.tar.gz` | `98.54 МиБ` (`103 325 603 Б`) | `59172e155de657b41862e4b650907c2ed7d42997f9cfdbb8a422729abac22fa5` |
