---
id: parhelio-launcher
title: "Parhelio Launcher 1.5.0 и автономные сборщики: BYOA-движок Rust + Tauri v2 и запись на SD"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Архитектура Parhelio Launcher 1.5.0 и 4 автономных сборщиков Wii U: локальная сборка из копий пользователя (BYOA), загрузка чистых патч-паков с failover, автодетектор SD/USB, упаковка и расшифровка WUP, подпись macOS и CI-матрица."
---

# Parhelio Launcher 1.5.0 и автономные сборщики: BYOA-движок Rust + Tauri v2 и запись на SD

**Parhelio Launcher** (`v1.5.0`, идентификатор пакета `ru.parhelio.launcher`) — нативное кроссплатформенное настольное приложение для **локальной сборки портов Nintendo Wii U из легальной копии игры пользователя (BYOA)**, их корректной раскладки на SD-карту Wii U и опциональной расшифровки WUP для Cemu.

Для пользователей, которым нужен только один конкретный порт, параллельно выпускаются **4 отдельных автономных сборщика `1.5.0`** (для *Animal Crossing: New Horizons*, *Minecraft: Wii U Edition*, *Buckshot Roulette* и *Slime Rancher*), построенные на том же Rust-ядре. Ни лаунчер, ни сайт **не распространяют готовые игровые архивы WUP/WUHB** — с зеркал загружаются только чистые патч-паки и компоненты рантайма без оригинальных ассетов игр.

- **Исходный код лаунчера:** [github.com/Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher) (лицензия MIT).
- **Исходный код автономных сборщиков:** [github.com/Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders).

---

## 1. Архитектура Rust + Tauri v2

Приложение разделено на тонкий пользовательский интерфейс на системном WebView и асинхронное системное ядро на Rust (`edition = "2021"`).

| Слой | Директория | Зависимости и параметры |
| :--- | :--- | :--- |
| **UI (WebView)** | `launcher/src/` | React `19.1`, TypeScript `5.8`, Vite `6.3`, `lucide-react`, `@tauri-apps/api` `2.5`, `@tauri-apps/plugin-dialog` `2.2`, `@tauri-apps/plugin-opener` `2.2` |
| **Ядро (Native)** | `launcher/src-tauri/` | Tauri `v2`, `tokio` (`full`), `reqwest` `0.12` (`rustls-tls`, `stream`, `gzip`, `json`), `zip` `2` (`deflate`), `sysinfo` `0.33`, `sha2` `0.10`, `serde` / `serde_json` |
| **Окно и бандл** | `launcher/src-tauri/tauri.conf.json` | `productName: "Parhelio Launcher"`, `identifier: "ru.parhelio.launcher"`, `1180×760` (`minWidth: 940`, `minHeight: 620`) |
| **Профиль сборки** | `launcher/src-tauri/Cargo.toml` | `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` |

### Релизные артефакты (`v1.5.0`)

Использование системного WebView (WKWebView на macOS, WebView2 на Windows) вместо встроенного Chromium позволяет выпускать компактные нативные установщики под все 3 настольные ОС. Контрольные суммы публикуются в `SHA256SUMS.txt` на страницах релизов GitHub.

#### Parhelio Launcher (`v1.5.0` — все порты в одном приложении)

| Платформа | Архитектура и формат | Имя файла в `/releases/` | Примечание |
| :--- | :--- | :--- | :--- |
| **macOS** | `aarch64` `.dmg` (UDZO) | `Parhelio-Launcher-1.5.0-macos-arm64.dmg` | Системный WKWebView, ad-hoc `codesign --deep` |
| **Windows** | `x86_64` NSIS `.exe` | `Parhelio-Launcher-1.5.0-windows-x64.exe` | Системный WebView2 |
| **Linux (AppImage)** | `x86_64` `.AppImage` | `Parhelio-Launcher-1.5.0-linux-x64.AppImage` | Автономный контейнер со вложенными библиотеками WebKitGTK / GTK |
| **Linux (Debian/Ubuntu)** | `x86_64` `.deb` | `Parhelio-Launcher-1.5.0-linux-x64.deb` | Системный пакет Debian/Ubuntu (`libwebkit2gtk-4.1`) |

#### 4 автономных сборщика (`v1.5.0` — [Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders))

| Игра | macOS (`arm64`) | Windows (`x64`) | Linux (`x64`) |
| :--- | :--- | :--- | :--- |
| **Animal Crossing: NH** | `ACNH-WiiU-Builder-1.5.0-macos-arm64.dmg` | `ACNH-WiiU-Builder-1.5.0-windows-x64.exe` | `.AppImage` / `.deb` (`ACNH-WiiU-Builder-1.5.0-linux-x64.*`) |
| **Minecraft: Wii U Edition** | `Minecraft-WiiU-Builder-1.5.0-macos-arm64.dmg` | `Minecraft-WiiU-Builder-1.5.0-windows-x64.exe` | `.AppImage` / `.deb` (`Minecraft-WiiU-Builder-1.5.0-linux-x64.*`) |
| **Buckshot Roulette** | `Buckshot-Roulette-WiiU-Builder-1.5.0-macos-arm64.dmg` | `Buckshot-Roulette-WiiU-Builder-1.5.0-windows-x64.exe` | `.AppImage` / `.deb` (`Buckshot-Roulette-WiiU-Builder-1.5.0-linux-x64.*`) |
| **Slime Rancher** | `Slime-Rancher-WiiU-Builder-1.5.0-macos-arm64.dmg` | `Slime-Rancher-WiiU-Builder-1.5.0-windows-x64.exe` | `.AppImage` / `.deb` (`Slime-Rancher-WiiU-Builder-1.5.0-linux-x64.*`) |

### Структура модулей и IPC-интерфейс

Состояние бэкенда (`AppState` в `launcher/src-tauri/src/lib.rs`) содержит атомарный флаг отмены `cancel_flag: Arc<AtomicBool>` и мьютекс `install_lock: Arc<Mutex<()>>`, исключающий параллельный запуск двух установок (`try_lock` немедленно возвращает ошибку при занятой блокировке).

| Модуль (`launcher/src-tauri/src/`) | Ответственность |
| :--- | :--- |
| `lib.rs` | Инициализация плагинов (`dialog`, `opener`), регистрация IPC-команд, `AppState` |
| `catalog.rs` | Параллельная загрузка `launcher-catalog.json` с двух доменов |
| `mirrors.rs` | Параллельный пинг `/ping.txt`, 512 КиБ тест скорости и сортировка зеркал |
| `drives.rs` | Кроссплатформенный скан дисков (`sysinfo`), эвристика Wii U SD, расчёт свободного места и `eject` |
| `byoa/` | Чистый Rust-движок локальной сборки из пользовательских копий игр (`VirtualSource`, BPS1/VCDIFF патчер, загрузка чистых `.ppack`, упаковщики `wuhb.rs` и `wup_pack.rs`, сборщики `minecraft`, `buckshot`, `slime_rancher`) |
| `acnh_builder/` | Локальный сборщик *Animal Crossing: New Horizons* из копии Switch `v1.0.0` (`kit.rs`, `runner.rs`) |
| `decrypt.rs` | Встроенная расшифровка локально собранных WUP-пакетов в `<Title>-Decrypted/{code,content,meta}` с проверкой Title ID и контрольных сумм (без `otp.bin`/`seeprom.bin`) |

Основные IPC-команды Tauri (`invoke`):

| Команда | Назначение |
| :--- | :--- |
| `fetch_catalog` | Возвращает массив полученных JSON-каталогов для проверки на стороне клиента |
| `probe_mirrors` | Запускает параллельный замер доступности, RTT и скорости обоих зеркал (`Vec<MirrorStatus>`) |
| `list_drives` | Выполняет сканирование подключённых накопителей в `tokio::task::spawn_blocking` (`Vec<DriveInfo>`) |
| `eject_drive(mount_path)` | Безопасно размонтирует и извлекает носитель средствами ОС |
| `byoa_*` / `acnh_build_*` | Инспекция пользовательской копии, загрузка чистого патч-пака/билд-кита с failover, локальная сборка `.wuhb` / WUP / расшифрованной папки и запись на SD или в выбранный каталог |
| `open_folder(path)` | Открывает каталог назначения в системном файловом менеджере (`open`, `explorer`, `xdg-open`) |

---

## 2. Архитектура и поток данных локальной сборки (BYOA)

```mermaid
flowchart TD
    UI["React 19 UI (App / ByoaModal / AcnhBuilderPanel)"] -->|"invoke('fetch_catalog')"| Cat["catalog.rs: parhelio.ru и global.parhelio.ru параллельно"]
    Cat --> Verify["catalog.ts: валидация, выбор по updatedAt, локальный кеш"]
    Verify --> UI
    UI -->|"invoke('list_drives')"| Drv["drives.rs: sysinfo + OS rules + Wii U SD heuristic"]
    UI -->|"Локальная копия игры"| Src["VirtualSource: каталог / .wua / .wuhb / .wud / NSP / XCI / PC"]
    Mir["mirrors.rs: /ping.txt + Range 512 KiB speed probe"] -->|"Автовыбор зеркала"| Pack["Чистый патч-пак .ppack / билд-кит (Cloud.ru / R2, SHA-256)"]
    Src --> Engine["byoa/ и acnh_builder/: патчинг BPS1/VCDIFF + сборка ассетов"]
    Pack --> Engine
    Engine -->|"Format == wuhb"| Wuhb["wuhb.rs -> sd:/wiiu/apps/ (sync_all)"]
    Engine -->|"Format == wup"| Wup["wup_pack.rs (rayon) -> sd:/install/<Title>/ (sync_all)"]
    Engine -->|"Cemu / Decrypted"| Dec["decrypt.rs -> <Title>-Decrypted/{code,content,meta}"]
```

---

## 3. 8-поточный HTTP Range загрузчик, live-бенчмарк и failover

Для загрузки чистых BYOA-патч-паков и наборов рантайма (без оригинальных файлов игр) лаунчер и автономные сборщики используют два облачных зеркала Parhelio (`https://parhelio-dl.s3.cloud.ru` и `https://dl.parhelio.ru`).

### Live-бенчмарк зеркал (`mirrors.rs`)

Функция `probe_all_mirrors()` параллельно (`join_all`) тестирует каждое зеркало в два шага:

1. **Проверка доступности и RTT:** запрос `GET /ping.txt` (`PING_TIMEOUT = 2500 мс`, `connect_timeout = 2000 мс`). Зеркало считается доступным только при HTTP 2xx и теле ответа, начинающемся с `ok`.
2. **Замер пропускной способности:** если пинг пройден, выполняется запрос с заголовком `Range: bytes=0-524287` (`512 КиБ`, `SPEED_PROBE_TIMEOUT = 3500 мс`) к эталонному объекту (`/releases/Kraken-0.4.0.pkg`). При получении не менее `16 384 Б` вычисляется `speed_mbps` с округлением до `0.1 Мбит/с`.

Рекомендуемое зеркало (`mark_recommended`) выбирается функцией `compare_mirror_quality`: приоритет имеет более высокая `speed_mbps`, а при равенстве или отсутствии замера скорости — меньшая задержка `latency_ms`. Лаунчер автоматически сохраняет порядок зеркал на пять минут. Если основной источник недоступен, загрузчик использует резервный.

### Многопоточная загрузка и позиционированная запись (`downloader.rs`)

Перед началом передачи `probe_remote_file` определяет размер и поддержку диапазонов байтов: сначала отправляется `HEAD` (таймаут `8 с`) с проверкой `Accept-Ranges: bytes` и `Content-Length`; если заголовок не отдан или `HEAD` заблокирован, выполняется пробный 1-байтовый `GET` с `Range: bytes=0-0` и разбором `Content-Range` (`bytes 0-0/<total>`).

| Параметр `downloader.rs` | Значение | Инженерное назначение |
| :--- | :--- | :--- |
| `NUM_STREAMS` | `8` | Количество параллельных async-воркеров (`tokio::spawn`) |
| `CHUNK_SIZE` | `8 МиБ` | Размер одного сегмента очереди `VecDeque<ChunkTask>` |
| `MIN_MULTISTREAM_SIZE` | `16 МиБ` | Порог включения 8-поточного режима (мелкие файлы качаются в 1 поток) |
| `WRITE_BUFFER_THRESHOLD` | `512 КиБ` | Размер буфера батч-записи в `spawn_blocking` для снижения числа переключений контекста |
| `MAX_RETRIES_PER_CHUNK` | `8` | Число попыток на один 8 МиБ сегмент с линейным backoff (`250 мс × attempt`) |
| `FAILOVER_AFTER_CONSECUTIVE_FAILURES` / `LOCAL_FAILURES_BEFORE_SWITCH` | `3` / `2` | Порог подряд идущих сбоев для двунаправленного переключения зеркал (сбрасывается при каждом успешном чанке) |
| `PROGRESS_INTERVAL` / `SPEED_WINDOW` | `120 мс` / `2500 мс` | Период событий прогресса (ограничен `<= 99%` до завершения всех чанков) и скользящее окно расчёта скорости и ETA |

В многопоточном режиме временный файл предварительно выделяется вызовом `file.set_len(total_bytes)`. Запись выполняется через обёртку `PositionedFile`:

- На **Unix (macOS / Linux)** используется `std::os::unix::fs::FileExt::write_all_at` (системный вызов `pwrite`), что позволяет всем 8 воркерам писать непересекающиеся диапазоны без пользовательского мьютекса.
- На **Windows** используется `Arc<std::sync::Mutex<File>>` с парой `seek` + `write_all`.

### Двунаправленный failover без потери прогресса

Если при скачивании сегмента на активном зеркале происходит обрыв потока, таймаут чтения (`12 с`) или HTTP-ошибка, уже полученные байты в `write_buf` сбрасываются на диск с проверкой `Content-Range`, а счётчик `written_in_chunk` сохраняется. Все запросы отправляются с явным `Accept-Encoding: identity` и отключённой распаковкой `.no_gzip()`, чтобы избежать ошибок декодирования потока при обрыве TCP.

Счётчик подряд идущих сбоев ведётся отдельно по каждому зеркалу и **сбрасывается в `0` после каждого успешно догруженного 8 МиБ чанка**. Если зеркало выдаёт `LOCAL_FAILURES_BEFORE_SWITCH = 2` ошибки подряд на сегменте (или `FAILOVER_AFTER_CONSECUTIVE_FAILURES = 3` подряд суммарно по воркерам), загрузчик **двунаправленно** переключает `active_mirror_idx` по кругу `(mirror_idx + 1) % mirrors.len()` — в том числе возвращаясь с тормозящего/блокируемого зеркала обратно на стабильное:

```rust
let next_idx = (mirror_idx + 1) % mirrors.len();
let _ = active_mirror_idx.compare_exchange(
    mirror_idx,
    next_idx,
    Ordering::SeqCst,
    Ordering::Relaxed,
);
```

Последующий повторный запрос этого сегмента (и все новые сегменты у всех 8 воркеров) уходит на следующее зеркало с продолжением строго от `chunk.start + written_in_chunk`, а индикатор прогресса загрузки не показывает `100%` (ограничивается `99%`), пока все сегменты не будут дописаны и сброшены на диск. Если сервер не поддерживает `Accept-Ranges`, загрузчик прозрачно переходит в `download_single_stream` с обходом всех зеркал по кругу.

---

## 4. Обнаружение SD/USB, режимы путей и потоковая распаковка

### Кроссплатформенное обнаружение накопителей (`drives.rs`)

Функция `list_drives()` опрашивает тома через `sysinfo::Disks` и фильтрует системные разделы по правилам целевой ОС:

| ОС | Включаемые тома | Исключаемые тома | Безопасное извлечение (`eject_drive`) |
| :--- | :--- | :--- | :--- |
| **macOS** | `/Volumes/*` и `sys_removable` | `/`, `/System/`, `/private/`, `/dev`, `TimeMachine`, `devfs`, `autofs` | `diskutil eject <mount_path>` |
| **Linux** | `/run/media/*`, `/media/*`, `/mnt/*` и `sys_removable` | `tmpfs`, `squashfs`, `overlay`, `proc`, `sysfs`, `devtmpfs`, `fuse.portal` | `findmnt -n -o SOURCE` → `udisksctl unmount -b` + `udisksctl power-off -b` (фолбэк `umount`) |
| **Windows** | Съёмные и несистемные буквы дисков | Несъёмный системный том `C:\` | PowerShell COM `Shell.Application`: `Namespace(17).ParseName('<X>:').InvokeVerb('Eject')` |

Для каждого найденного тома вычисляется эвристика `is_likely_wiiu_sd`: истинна при наличии каталога `wiiu/apps` (или `wiiu/`), каталога `install/` либо файловой системы семейства FAT (`fat`, `msdos`). Список сортируется так, чтобы вероятные SD-карты Wii U с существующими маркерами всегда отображались первыми.

### Проверка места, режимы вывода и последовательная запись на SD

Перед началом локальной сборки движок `byoa/` проверяет доступное свободное место на целевом накопителе и в рабочем каталоге временных файлов, а временные файлы очищаются автоматически при отмене или ошибке.

| Выходной формат | На SD-карте Wii U | В выбранной локальной папке |
| :--- | :--- | :--- |
| **Aroma (`.wuhb`)** | `<root>/wiiu/apps/<Title>.wuhb` | `<folder>/<Title>.wuhb` |
| **WUP Installer** | `<root>/install/<wupFolderName>/` | `<folder>/<wupFolderName>/` |
| **Расшифрованная папка (Cemu)** | — | `<folder>/<Title>-Decrypted/{code,content,meta}` |

Поскольку SD-карты (особенно в FAT32) теряют скорость при случайной многопоточной записи, упаковка выполняется на локальном диске (включая `rayon`-параллельное шифрование WUP), а запись итоговых файлов на SD-карту идёт последовательно с принудительным `sync_all()` и без служебных метафайлов macOS (`._*`, `.DS_Store`).

### BYOA-сборка `v1.5.0`, расшифровка содержимого и история версий

- **Полный переход на BYOA и 4 автономных сборщика (`v1.5.0`):** прямые загрузки готовых игровых архивов WUP/WUHB полностью удалены из каталога, интерфейса лаунчера и сайта. Все 4 готовых порта (*Animal Crossing: NH*, *Minecraft: Wii U Edition*, *Buckshot Roulette*, *Slime Rancher*) собираются локально на устройстве пользователя из его собственной легальной копии игры; добавлены `.deb`-пакеты для Linux и выпущены 4 индивидуальных сборщика в [Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders).
- **Двунаправленный failover и стабильность крупных загрузок (`v1.2.5`, `downloader.rs`):** устранена ошибка `Stream interrupted: error decoding response body` при обрывах TCP на крупных файлах. Добавлены сброс счётчика сбоев при каждом успешном чанке, двунаправленное переключение зеркал `(idx + 1) % len`, `.no_gzip()` + `Accept-Encoding: identity`, таймаут чтения `12 с`, проверка `Content-Range` и ограничение прогресса `<= 99%` до завершения всех потоков.
- **Расшифровка WUP (`v1.2.4`, `decrypt.rs`):** во вкладке **Выбрать путь** можно включить **Расшифровать содержимое** — после локальной сборки пакета WUP проверяются Title ID и контрольные суммы, и расшифрованный контент раскладывается в `<название>-Decrypted/{code,content,meta}` (удобно для Cemu). Файлы консоли `otp.bin` и `seeprom.bin` не требуются; готовые папки защищены от перезаписи, а при отмене временный каталог удаляется.
- **Новый фирменный знак (`v1.2.3`):** в шапке лаунчера используется знак 03 «Складка» (`mark.svg`), адаптивный `favicon.svg` и обновлённый набор иконок приложения (`app-icon.svg` → `icon.icns` / `icon.ico`).
- **Очередь задач и SD-детект (`v1.2.2`):** на macOS физические SD-карты (включая встроенный кардридер) определяются через `diskutil list -plist physical`; у готовых строк появилась кнопка открытия папки, а интерфейс поддерживает 6 языков.

---

## 5. Динамический каталог и цепочка fallback

Файл `public/launcher-catalog.json` публикуется вместе с сайтом. Он содержит список игр, пакеты установки и ссылки на поддержку. Каждая публикация получает новый `updatedAt` в UTC.

1. Нативный лаунчер запрашивает файл с обоих доменов Parhelio параллельно. Таймаут соединения — 2 секунды, общий таймаут — 5 секунд на запрос. Размер ответа ограничен 512 КиБ.
2. Клиент проверяет структуру данных и формат ссылок. Из корректных ответов выбирается версия с самым свежим `updatedAt`. После проверки каталог сохраняется в локальном хранилище.
3. При запуске без сети лаунчер берёт последнюю сохранённую версию. Если кеш пуст, используется тот же JSON из сборки. Во время проверки текущий список остаётся доступен.
4. Обновление запускается автоматически при открытии, каждые пять минут в открытом окне и при восстановлении сети. Проверку также можно запустить кнопкой у заголовка.

---

## 6. CI-матрица и особенности подписи macOS

Сборочный конвейер описан в `.github/workflows/build-launcher.yml` (триггеры: `push` в `main` по маске `launcher/**` и ручной `workflow_dispatch`).

| Раннер GitHub Actions | Таргет Rust | Бандл Tauri | Нормализованный артефакт |
| :--- | :--- | :--- | :--- |
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.5.0-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.5.0-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage`, `deb` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`) | `Parhelio-Launcher-1.5.0-linux-x64.AppImage`, `Parhelio-Launcher-1.5.0-linux-x64.deb` + `.sha256` |

:::info Роль GitHub Actions
GitHub Actions используется **только как сборочная ферма** (артефакты хранятся 30 дней для разработчика). После сборки установщики загружаются на облачные зеркала Cloud.ru и Cloudflare R2 через `rclone`; ссылки на скачивание на сайте ведут исключительно на зеркала Parhelio.
:::

### Подпись macOS и снятие карантина Gatekeeper

У проекта отсутствует платный сертификат Apple Developer ID и нотаризация (Notarization). На Apple Silicon линкерная подпись одиночного бинарника недостаточна для целостности бандла `.app`, поэтому шаг нормализации в CI переподписывает бандл целиком глубокой ad-hoc подписью с привязкой `Info.plist` и `CodeResources`:

```bash
xattr -cr "$APP_BUNDLE"
codesign --force --deep --sign - --identifier "ru.parhelio.launcher" "$APP_BUNDLE"
codesign --verify --deep --strict --verbose=2 "$APP_BUNDLE"
```

При загрузке `.dmg` через браузер macOS добавляет на приложение расширенный атрибут `com.apple.quarantine`, из-за чего Gatekeeper блокирует ненотаризованный ad-hoc бандл. После переноса приложения в `/Applications` карантин снимается одной командой:

```bash
xattr -cr "/Applications/Parhelio Launcher.app"
```
