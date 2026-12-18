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

- единое настольное приложение **[Parhelio Launcher `1.5.0`](/infrastructure/parhelio-launcher/)** ([Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher));
- четыре специализированных **автономных сборщика `1.5.0`** ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders));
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

Все перечисленные установщики приложений и сборщиков реплицируются с идентичными именами на обоих зеркалах (`https://parhelio-dl.s3.cloud.ru/releases/<file>` и `https://dl.parhelio.ru/releases/<file>`). Ниже указаны точные верифицированные размеры и контрольные суммы `SHA-256` для релизов `v1.5.0` (дублируются в `SHA256SUMS.txt` на страницах релизов GitHub).

### Приложения для macOS (Apple Silicon)

| Приложение | Версия | Файл в `/releases/` | Размер | Формат |
| :--- | :--- | :--- | :--- | :--- |
| **Epidaurus** | `v0.2.0` | `Epidaurus-0.2.0.dmg` | `26.9 МБ` (`28 236 673 Б`) | Образ `.dmg` (SHA-256 `1056c304...`) |
| **Kraken** | `v0.4.0` | `Kraken-0.4.0.pkg` | `10.2 МБ` (`10 743 471 Б`) | Установщик `.pkg` (SHA-256 `d2982975...`) |

### Parhelio Launcher (`v1.5.0` — все порты Wii U в одном приложении)

Исходный код и релиз: [Nikita56792/parhelio-launcher `v1.5.0`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.0) (MIT).

| Платформа | Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.0-macos-arm64.dmg` | `6.13 МиБ` (`6 426 234 Б`) | `f65de364c35cadc4cbdcedff62158efbd5ff2c1a4a370f49abd6d5eac76e73fe` |
| **Windows** (`x86_64` NSIS `.exe`) | `Parhelio-Launcher-1.5.0-windows-x64.exe` | `4.97 МиБ` (`5 210 278 Б`) | `d60d19db47a7a65112cd6adc99a32fbbb7434c667b53c16a19ee749e19072393` |
| **Linux (AppImage)** (`x86_64` `.AppImage`) | `Parhelio-Launcher-1.5.0-linux-x64.AppImage` | `81.39 МиБ` (`85 342 712 Б`) | `f4eb82f21e8ab7406433a49176d2b6cfa612abe44c8b3741cfc00f6b93aaec81` |
| **Linux (Debian/Ubuntu)** (`x86_64` `.deb`) | `Parhelio-Launcher-1.5.0-linux-x64.deb` | `6.90 МиБ` (`7 237 818 Б`) | `f83d6278939acb92bcea2829a90b3e8cc09b6043d8d3d04f04da0b880e83db9d` |

### Автономные сборщики Wii U (`v1.5.0` — по одному приложению на игру)

Исходный код и релиз: [Nikita56792/parhelio-builders `v1.5.0`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.0). Каждый сборщик доступен в 4 форматах (`-1.5.0-macos-arm64.dmg`, `-1.5.0-windows-x64.exe`, `-1.5.0-linux-x64.AppImage`, `-1.5.0-linux-x64.deb`) и локально собирает порт из пользовательской копии игры:

| Игра / Версия порта | Префикс артефактов в `/releases/` | Поддерживаемые выходные форматы |
| :--- | :--- | :--- |
| **Animal Crossing: New Horizons** (`Wave W.10.4-safe` · `0005000021AC0001`) | `ACNH-WiiU-Builder-1.5.0-*` | WUP Installer / расшифрованная папка (из копии Switch `v1.0.0`) |
| **Minecraft: Wii U Edition** (`Update v688` · `00050000101D7500`) | `Minecraft-WiiU-Builder-1.5.0-*` | Aroma `.wuhb` / WUP Installer / расшифрованная папка (из копии `v688`) |
| **Buckshot Roulette** (`Build 127 / v55` · `000500001337B001`) | `Buckshot-Roulette-WiiU-Builder-1.5.0-*` | Aroma `.wuhb` / WUP Installer / расшифрованная папка (из ПК-копии) |
| **Slime Rancher** (`v45 NoLog` · `0005000021000002`) | `Slime-Rancher-WiiU-Builder-1.5.0-*` | WUP Installer / расшифрованная папка (из ПК-копии `v1.2.2`) |

#### Верифицированные размеры и SHA-256 автономных сборщиков (`v1.5.0`)

| Файл в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- |
| `ACNH-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 МиБ` (`6 414 807 Б`) | `406789cf69e5025e6e0c717e7ba657416ef37c14e7603caf9dc8a77242bdbe5a` |
| `ACNH-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 МиБ` (`5 196 117 Б`) | `3f76038a54c4e280d710d9624f0a293385c3b7f81e6772c8d9203e7328ff8986` |
| `ACNH-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.37 МиБ` (`85 326 328 Б`) | `7a73e6c0b12418c5d1fa999fe32186719a575db282a8bf906ff49367fa22a6b4` |
| `ACNH-WiiU-Builder-1.5.0-linux-x64.deb` | `6.89 МиБ` (`7 227 354 Б`) | `5e50eb64738822b4dc2b6593d0424d0e7cd07ae34e43e91e347e042c760d73ec` |
| `Minecraft-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 МиБ` (`6 417 101 Б`) | `af94b41a59c19927141ae7ce9125296fa6b10ccfc4b35c0f7169ae44604c05d9` |
| `Minecraft-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 МиБ` (`5 201 008 Б`) | `13642dc2d550cdf4b8c6d642954b478c50510f0fb8d36dd0e9e2968266850697` |
| `Minecraft-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.38 МиБ` (`85 330 424 Б`) | `3e1e15d1941d7c4ab59bed16f8d407037ae1c9a255f2fe6d2e3eac08aff856bc` |
| `Minecraft-WiiU-Builder-1.5.0-linux-x64.deb` | `6.90 МиБ` (`7 230 686 Б`) | `47eae5a5b12fad9b39f689ca8feba5bbf23ceccbc8e4366a9ec38e19bf53af9c` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 МиБ` (`6 417 159 Б`) | `7e361e24d0178e74d94e28fc99e846814373579d85cc3fc85fc9a79485be8723` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 МиБ` (`5 196 479 Б`) | `90d819ed3bc551adc3b69fb051986c47cf53f0bb41db4c0258e29ac47945abb5` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.38 МиБ` (`85 330 424 Б`) | `d440eff0c4f0fc296e6aa039d329a90ec9c344e9e15636ea4386a5eea976a2ac` |
| `Buckshot-Roulette-WiiU-Builder-1.5.0-linux-x64.deb` | `6.89 МиБ` (`7 230 112 Б`) | `ec4748e5d991ccb8e9227cc1de678b62b9822b27ac2246d6e8f1a81ee254e781` |
| `Slime-Rancher-WiiU-Builder-1.5.0-macos-arm64.dmg` | `6.12 МиБ` (`6 417 292 Б`) | `45b973f950c2d6c858a976ea07c4c6bee4bf6e9ac185354567980e3d67f524a8` |
| `Slime-Rancher-WiiU-Builder-1.5.0-windows-x64.exe` | `4.96 МиБ` (`5 202 306 Б`) | `6b1ac9de79ca3644e6b1438c9e01b2108f538ed32fc1a1da3f7c91e1e8e36344` |
| `Slime-Rancher-WiiU-Builder-1.5.0-linux-x64.AppImage` | `81.38 МиБ` (`85 330 424 Б`) | `9a965c67e0719cc157058d2cf9fcde0f3ac771b989f72f44846c45d92a947d32` |
| `Slime-Rancher-WiiU-Builder-1.5.0-linux-x64.deb` | `6.90 МиБ` (`7 230 754 Б`) | `d7b92df4f98e7664865365efc359bd9ff9ac9b9bc91f06ec76778e263442c49b` |
