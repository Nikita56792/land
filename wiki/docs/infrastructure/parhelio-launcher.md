---
id: parhelio-launcher
title: "Parhelio Launcher: нативное ядро Rust + Tauri v2, HTTP Range и запись на SD"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Архитектура кроссплатформенного лаунчера Parhelio v1.2.5: 8-поточный загрузчик с двунаправленным failover, автодетектор SD/USB, потоковая распаковка и расшифровка WUP, подпись macOS и CI-матрица."
---

# Parhelio Launcher: нативное ядро Rust + Tauri v2, HTTP Range и запись на SD

**Parhelio Launcher** (`v1.2.5`, идентификатор пакета `ru.parhelio.launcher`) — нативное кроссплатформенное настольное приложение для автоматизированной загрузки портов Nintendo Wii U с зеркал Parhelio, их раскладки на SD-карту и опциональной расшифровки WUP в локальную папку.

Лаунчер устраняет типовые ошибки ручной установки (выбор неверного каталога `wiiu/apps` vs `install`, двойную вложенность `install/install/`, недозаписанные кэши SD-карты, мусорные метафайлы macOS) и заменяет однопоточную загрузку браузера на 8-поточный HTTP Range клиент с автоматическим переключением зеркал.

**Исходный код:** [github.com/Nikita56792/parhelio-launcher](https://github.com/Nikita56792/parhelio-launcher) (лицензия MIT).

---

## 1. Архитектура Rust + Tauri v2

Приложение разделено на тонкий пользовательский интерфейс на системном WebView и асинхронное системное ядро на Rust (`edition = "2021"`).

| Слой | Директория | Зависимости и параметры |
| :--- | :--- | :--- |
| **UI (WebView)** | `launcher/src/` | React `19.1`, TypeScript `5.8`, Vite `6.3`, `lucide-react`, `@tauri-apps/api` `2.5`, `@tauri-apps/plugin-dialog` `2.2`, `@tauri-apps/plugin-opener` `2.2` |
| **Ядро (Native)** | `launcher/src-tauri/` | Tauri `v2`, `tokio` (`full`), `reqwest` `0.12` (`rustls-tls`, `stream`, `gzip`, `json`), `zip` `2` (`deflate`), `sysinfo` `0.33`, `sha2` `0.10`, `serde` / `serde_json` |
| **Окно и бандл** | `launcher/src-tauri/tauri.conf.json` | `productName: "Parhelio Launcher"`, `identifier: "ru.parhelio.launcher"`, `1180×760` (`minWidth: 940`, `minHeight: 620`) |
| **Профиль сборки** | `launcher/src-tauri/Cargo.toml` | `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` |

### Размеры релизных сборок (`v1.2.5`)

Использование системного WebView (WKWebView на macOS, WebView2 на Windows) вместо встроенного Chromium позволило удержать размер нативных установщиков в единицах мегабайт:

| Платформа | Архитектура и формат | Имя файла в `/releases/` | Точный размер | SHA-256 | Примечание |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **macOS** | `aarch64` `.dmg` (UDZO) | `Parhelio-Launcher-1.2.5-macos-arm64.dmg` | `4.65 МБ` (`4 876 958 Б`) | `f08759e2ef7c208384aaad70e674675c6300bf5e8be83ab7521d8e3735fd545d` | Системный WKWebView, ad-hoc `codesign --deep` |
| **Windows** | `x86_64` NSIS `.exe` | `Parhelio-Launcher-1.2.5-windows-x64.exe` | `3.72 МБ` (`3 902 105 Б`) | `9d6ed355e6fb37003442d1036bf77b90dc691f018bd2a777ed22a8389b97362b` | Системный WebView2 |
| **Linux** | `x86_64` `.AppImage` | `Parhelio-Launcher-1.2.5-linux-x64.AppImage` | `79.8 МБ` (`83 716 600 Б`) | `3476a028f31fc63083ab8a24d52c4577018e369764c5726e83cf473e112493ff` | Автономный контейнер со вложенными библиотеками WebKitGTK / GTK |

### Структура модулей и IPC-интерфейс

Состояние бэкенда (`AppState` в `launcher/src-tauri/src/lib.rs`) содержит атомарный флаг отмены `cancel_flag: Arc<AtomicBool>` и мьютекс `install_lock: Arc<Mutex<()>>`, исключающий параллельный запуск двух установок (`try_lock` немедленно возвращает ошибку при занятой блокировке).

| Модуль (`launcher/src-tauri/src/`) | Ответственность |
| :--- | :--- |
| `lib.rs` | Инициализация плагинов (`dialog`, `opener`), регистрация 8 IPC-команд, `AppState` |
| `catalog.rs` | Параллельная загрузка `launcher-catalog.json` с двух доменов |
| `mirrors.rs` | Параллельный пинг `/ping.txt`, 512 КиБ тест скорости и сортировка зеркал |
| `drives.rs` | Кроссплатформенный скан дисков (`sysinfo`), эвристика Wii U SD, расчёт свободного места и `eject` |
| `downloader.rs` | 8-поточный HTTP Range загрузчик, `PositionedFile`, failover и телеметрия прогресса |
| `installer.rs` | Pre-flight проверки, копирование `.wuhb`, потоковая распаковка WUP с защитой от Zip-Slip и вызов расшифровки |
| `decrypt.rs` | Встроенная расшифровка WUP-пакетов Parhelio в `<Title>-Decrypted/{code,content,meta}` с проверкой Title ID и контрольных сумм (без `otp.bin`/`seeprom.bin`) |

Зарегистрированные IPC-команды Tauri (`invoke`):

| Команда | Сигнатура и назначение |
| :--- | :--- |
| `fetch_catalog` | Возвращает массив полученных JSON для проверки на стороне клиента |
| `probe_mirrors` | Запускает параллельный замер доступности, RTT и скорости обоих зеркал (`Vec<MirrorStatus>`) |
| `list_drives` | Выполняет сканирование подключённых накопителей в `tokio::task::spawn_blocking` (`Vec<DriveInfo>`) |
| `eject_drive(mount_path)` | Безопасно размонтирует и извлекает носитель средствами ОС |
| `install_package(request)` | Захватывает `install_lock`, скачивает пакет во временный файл и устанавливает его на носитель |
| `cancel_install()` | Устанавливает `cancel_flag` (`Ordering::SeqCst`) для немедленной остановки потоков и очистки временных файлов |
| `check_installed(target_path, target_mode)` | Сканирует выбранный каталог на наличие уже установленных пакетов из каталога |
| `open_folder(path)` | Открывает каталог назначения в системном файловом менеджере (`open`, `explorer`, `xdg-open`) |

Прогресс передаётся во фронтенд через push-событие `install-progress` (`InstallProgress`) с интервалом `120 мс` и фазами `connecting`, `downloading`, `copying`, `extracting`, `verifying`, `done`, `cancelled`, `error`.

---

## 2. Архитектура и поток данных установки

```mermaid
flowchart TD
    UI["React 19 UI (launcher/src/App.tsx)"] -->|"invoke('fetch_catalog')"| Cat["catalog.rs: parhelio.ru и global.parhelio.ru параллельно"]
    Cat --> Verify["catalog.ts: валидация, выбор по updatedAt, локальный кеш"]
    Verify --> UI
    DL -->|"Автовыбор зеркала"| Mir["mirrors.rs: /ping.txt + Range 512 KiB speed probe"]
    UI -->|"invoke('list_drives')"| Drv["drives.rs: sysinfo + OS rules + Wii U SD heuristic"]
    UI -->|"invoke('install_package')"| Inst["installer.rs: install_lock + free space check (+32 MiB)"]
    Inst -->|"Step 1"| DL["downloader.rs: 8 workers x 8 MiB HTTP Range + failover"]
    DL -->|"Cloud.ru / Cloudflare R2"| Tmp["Local temp file ($TMPDIR/parhelio-launcher/*.part)"]
    Tmp -->|"Format == wuhb"| Copy["4 MiB sequential copy -> .tmp -> sync_all() -> rename"]
    Tmp -->|"Format == wup"| Unzip["2-pass ZipArchive -> Zip-Slip & junk filter -> 4 MiB extract -> sync_all()"]
    Copy -->|"emit('install-progress', 120ms)"| UI
    Unzip -->|"emit('install-progress', 120ms)"| UI
    Copy --> SD["Target SD / Folder (wiiu/apps/ or install/)"]
    Unzip --> SD
```

---

## 3. 8-поточный HTTP Range загрузчик, live-бенчмарк и failover

Лаунчер загружает бинарники исключительно с двух облачных зеркал Parhelio (`https://parhelio-dl.s3.cloud.ru/releases/<fileName>` и `https://dl.parhelio.ru/releases/<fileName>`).

### Live-бенчмарк зеркал (`mirrors.rs`)

Функция `probe_all_mirrors()` параллельно (`join_all`) тестирует каждое зеркало в два шага:

1. **Проверка доступности и RTT:** запрос `GET /ping.txt` (`PING_TIMEOUT = 2500 мс`, `connect_timeout = 2000 мс`). Зеркало считается доступным только при HTTP 2xx и теле ответа, начинающемся с `ok`.
2. **Замер пропускной способности:** если пинг пройден, выполняется запрос с заголовком `Range: bytes=0-524287` (`512 КиБ`, `SPEED_PROBE_TIMEOUT = 3500 мс`) к одному из эталонных объектов (`/releases/Kraken-0.4.0.pkg` или `/releases/BuckshotRoulette.wuhb`). При получении не менее `16 384 Б` вычисляется `speed_mbps` с округлением до `0.1 Мбит/с`.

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

### Проверка места и три режима пути (`installer.rs`)

Перед началом загрузки `install_package()` проверяет доступное место через `available_space_for_path()` одновременно на **целевом накопителе** и на **системном диске** (для временного файла в `$TMPDIR/parhelio-launcher/*.part`), требуя `size_bytes + 32 МиБ` (`SAFETY_SPACE_MARGIN_BYTES`). При обновлении существующего `.wuhb` его текущий размер вычитается из требуемого свободного места. Временный файл защищён RAII-гардом `TempFileGuard`, гарантирующим удаление при отмене или ошибке.

Режимы назначения (`resolve_destination`):

| Режим в UI (`TargetMode`) | Формат `.wuhb` | Формат `WUP (.zip)` |
| :--- | :--- | :--- |
| `sd_auto` («Авто SD») | `<root>/wiiu/apps/<fileName>` | Распаковка в `<root>/install/` |
| `custom_apps` (`wiiu/apps`) | `<folder>/<fileName>` | Распаковка в `<folder>` (переопределение) |
| `custom_install` (`install`) | `<folder>/<fileName>` (переопределение) | Распаковка в `<folder>` |

На уровне Rust также поддержаны строгие режимы `custom_wuhb_dir` и `custom_wup_dir`, возвращающие ошибку при несоответствии формата, а `validate_file_name` запрещает разделители пути, `..` и нулевые байты.

### Последовательная запись `.wuhb` и безопасная распаковка WUP

Поскольку SD-карты (особенно в FAT32) резко теряют скорость при параллельной случайной записи, загрузка идёт в локальный временный файл в 8 потоков, а запись на SD всегда выполняется **последовательно в 1 поток** буфером `4 МиБ` (`IO_BUFFER_SIZE`):

- **`.wuhb` (`copy_wuhb_to_destination`):** старая копия удаляется заранее (чтобы избежать переполнения почти полной SD-карты), файл записывается во временное имя `*.wuhb.parhelio.tmp`, затем вызывается `writer.sync_all()` для сброса буферов ОС на флеш-память и выполняется атомарный `fs::rename`.
- **WUP `.zip` (`extract_wup_zip_to_destination`):** выполняется в два прохода. На первом проходе каждый элемент `ZipArchive` проверяется функцией `sanitize_zip_entry_path`:
  - **Защита от Zip-Slip:** отклоняются абсолютные пути (начинающиеся с `/`), префиксы букв дисков Windows (`C:`), переходы `..`, нулевые байты `\0` и любые компоненты пути, отличные от `Component::Normal`.
  - **Фильтрация служебного мусора:** игнорируются записи внутри `__MACOSX/`, а также `.DS_Store`, `Thumbs.db` и AppleDouble-файлы `._*`.
  - **Защита от двойного `install/install/`:** если целевая папка оканчивается на `install`, а внутри архива пути начинаются с `install/<Title>/...`, ведущий сегмент `install` автоматически отбрасывается.
  - **Оборачивание «голых» файлов:** если архив содержит файлы WUP прямо в корне без папки тайтла, они автоматически помещаются в подпапку `wup_folder_name` из каталога.
  - На втором проходе файлы извлекаются буфером `4 МиБ`, и после каждого файла вызывается `out_file.sync_all()`.

### Расшифровка содержимого и улучшения `v1.2.2–1.2.5`

- **Двунаправленный failover и стабильность крупных загрузок (`v1.2.5`, `downloader.rs`):** исправлена ошибка `Stream interrupted: error decoding response body` в конце многогигабайтных архивов (например, 3.54 ГБ WUP Animal Crossing). Добавлены сброс счётчика сбоев при каждом успешном чанке, двунаправленное переключение зеркал `(idx + 1) % len`, `.no_gzip()` + `Accept-Encoding: identity`, таймаут чтения `12 с`, проверка `Content-Range` и ограничение прогресса `<= 99%` до завершения всех потоков.
- **Расшифровка WUP (`v1.2.4`, `decrypt.rs`):** во вкладке **Выбрать путь** можно включить **Расшифровать содержимое** — лаунчер скачивает стандартный WUP-архив из каталога, проверяет Title ID и контрольные суммы и раскладывает расшифрованный контент в `<название>-Decrypted/{code,content,meta}` (удобно для Cemu). Файлы консоли `otp.bin` и `seeprom.bin` не требуются; готовые папки защищены от перезаписи, а при отмене временный каталог удаляется.
- **Новый фирменный знак (`v1.2.3`):** в шапке лаунчера используется знак 03 «Складка» (`mark.svg`), адаптивный `favicon.svg` и обновлённый набор иконок приложения (`app-icon.svg` → `icon.icns` / `icon.ico`).
- **Очередь загрузок и SD-детект (`v1.2.2`):** на macOS физические SD-карты (включая встроенный кардридер) определяются через `diskutil list -plist physical`; у готовых строк появилась кнопка открытия папки, а при запуске очереди настройки сворачиваются с автопрокруткой к активному пакету (6 языков).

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
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.2.5-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.2.5-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`) | `Parhelio-Launcher-1.2.5-linux-x64.AppImage` + `.sha256` |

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
