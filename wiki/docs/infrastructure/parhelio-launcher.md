---
id: parhelio-launcher
title: "Parhelio Launcher 1.5.3 и автономные сборщики: BYOA-движок Rust + Tauri v2 и запись на SD"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Архитектура Parhelio Launcher 1.5.3 и 4 автономных сборщиков Wii U: локальная сборка из копий пользователя (BYOA), загрузка чистых патч-паков с failover, автодетектор SD/USB, упаковка и расшифровка WUP, подпись macOS и CI-матрица."
---

# Parhelio Launcher 1.5.3 и автономные сборщики: BYOA-движок Rust + Tauri v2 и запись на SD

**Parhelio Launcher** (`v1.5.3`, идентификатор пакета `ru.parhelio.launcher`) — нативное кроссплатформенное настольное приложение для **локальной сборки портов Nintendo Wii U из легальной копии игры пользователя (BYOA)**, их корректной раскладки на SD-карту Wii U и опциональной расшифровки WUP для Cemu.

Для пользователей, которым нужен только один конкретный порт, параллельно выпускаются **4 отдельных автономных сборщика `1.5.3`** (для *Animal Crossing: New Horizons*, *Minecraft: Wii U Edition*, *Buckshot Roulette* и *Slime Rancher*), построенные на том же Rust-ядре. Ни лаунчер, ни сайт **не распространяют готовые игровые архивы WUP/WUHB** — с зеркал загружаются только чистые патч-паки и компоненты рантайма без оригинальных ассетов игр.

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

### Релизные артефакты (`v1.5.3`)

Использование системного WebView (WKWebView на macOS, WebView2 на Windows) вместо встроенного Chromium позволяет выпускать компактные нативные установщики под все 3 настольные ОС. Ниже приведены верифицированные размеры и контрольные суммы `SHA-256` всех 20 установщиков `v1.5.3` (также публикуются в `SHA256SUMS.txt` в релизах GitHub: [parhelio-launcher `v1.5.3`](https://github.com/Nikita56792/parhelio-launcher/releases/tag/v1.5.3) и [parhelio-builders `v1.5.3`](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.3)).

#### Parhelio Launcher (`v1.5.3` — все порты в одном приложении)

| Платформа | Имя файла в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- | :--- |
| **macOS** (`arm64` `.dmg`, ad-hoc `codesign --deep`) | `Parhelio-Launcher-1.5.3-macos-arm64.dmg` | `6.22 МиБ` (`6 517 118 Б`) | `f46898be9d61652df0aed1b04149ce491ce031e5dd3ed93c2b9c4fba645c581c` |
| **Windows** (`x64` NSIS `.exe`) | `Parhelio-Launcher-1.5.3-windows-x64.exe` | `5.04 МиБ` (`5 287 099 Б`) | `3d54d2986fbb375f672575df61e50ac1196d97ccc48413d30dbd1b1b003ca7dc` |
| **Linux (AppImage)** (`x64` `.AppImage`) | `Parhelio-Launcher-1.5.3-linux-x64.AppImage` | `81.46 МиБ` (`85 416 440 Б`) | `5eaad5791c236d10e1a45a82d46b6b15b3c4f187b6b1c35bd26e475eea06c370` |
| **Linux (Debian/Ubuntu)** (`x64` `.deb`) | `Parhelio-Launcher-1.5.3-linux-x64.deb` | `6.99 МиБ` (`7 331 324 Б`) | `4bc36d89a49e9bc07ddebbdf9313c544fe1912fd448d9ed80d161d606a862026` |

#### 4 автономных сборщика (`v1.5.3` — [Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders/releases/tag/v1.5.3))

| Игра | Платформа | Имя файла в `/releases/` | Размер | SHA-256 |
| :--- | :--- | :--- | :--- | :--- |
| **Animal Crossing: NH** | macOS (`arm64`) | `ACNH-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 506 645 Б`) | `ecfca0c0e872bc4734d36a0ed70dcd6ecd2d5a9354ee9628aee35cb1c68dda1d` |
| **Animal Crossing: NH** | Windows (`x64`) | `ACNH-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 276 320 Б`) | `40383493adfc65fe942fadcccc68d7135fc0cf88027ac1c890312838048953f7` |
| **Animal Crossing: NH** | Linux (`.AppImage`) | `ACNH-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 395 960 Б`) | `87304501856cd4bb83555228c3ec64466b69fa912ab3d8f507b1e135c4dfb84e` |
| **Animal Crossing: NH** | Linux (`.deb`) | `ACNH-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 319 456 Б`) | `7ebe6f18c671a86c705169e5a6526efd25aac7b666fdbf0ec131aac1970577d5` |
| **Minecraft: Wii U Edition** | macOS (`arm64`) | `Minecraft-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 509 016 Б`) | `4b401224bd73a8ba3e0d547fd7d0ab4033cc94444a63f23e9dc3624d8392a138` |
| **Minecraft: Wii U Edition** | Windows (`x64`) | `Minecraft-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 277 552 Б`) | `588c2a6ea6352d8cbcd776b409c61271aaf178f5ed57a7fb587be171cf457871` |
| **Minecraft: Wii U Edition** | Linux (`.AppImage`) | `Minecraft-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 400 056 Б`) | `98efbc25273189f5a08803ab0c7622e772abf49c2f42fe79ce68260e6542931b` |
| **Minecraft: Wii U Edition** | Linux (`.deb`) | `Minecraft-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 322 170 Б`) | `9b2ec8bd4c8554f7c95c4a353fa2e021eaa8c056199daa1cc5067639d6e62082` |
| **Buckshot Roulette** | macOS (`arm64`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 508 869 Б`) | `13fad2d7dfece31d15ce33d072d560b53c3ebeff42e5be2972b0c28e34e6aa7d` |
| **Buckshot Roulette** | Windows (`x64`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 276 932 Б`) | `e675882fd1938a6fdb56be7ad6e80ad0142bab0f9f46684006109c7664b17c3b` |
| **Buckshot Roulette** | Linux (`.AppImage`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 400 056 Б`) | `105bc280b5683219beb33c45181454143e5e5064a40ea225032e0a24b15bc85f` |
| **Buckshot Roulette** | Linux (`.deb`) | `Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 322 000 Б`) | `311a5860bfe86c815b08ff5e3b377d257dd705bb80ad56a4695b5b12e02107e2` |
| **Slime Rancher** | macOS (`arm64`) | `Slime-Rancher-WiiU-Builder-1.5.3-macos-arm64.dmg` | `6.21 МиБ` (`6 509 026 Б`) | `d12f170dffffda28890c2e210d36deec8ff861f1f3b48bd7195df97b02ad6714` |
| **Slime Rancher** | Windows (`x64`) | `Slime-Rancher-WiiU-Builder-1.5.3-windows-x64.exe` | `5.03 МиБ` (`5 276 466 Б`) | `d81f61b54444b75fc0dec8b69caea199b732b3f79f0cf74c357d1cfcc531ad2c` |
| **Slime Rancher** | Linux (`.AppImage`) | `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.AppImage` | `81.44 МиБ` (`85 400 056 Б`) | `67c5a3b744429ffb0338fc8c1469c4af491efc629c123a77f9499337e3ef0bab` |
| **Slime Rancher** | Linux (`.deb`) | `Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.deb` | `6.98 МиБ` (`7 322 204 Б`) | `47a49da26366a8c679099c9f4d6bc6bb686538d651bae6d2fe29b6ef459e20d1` |

### Структура модулей и IPC-интерфейс

Состояние бэкенда (`AppState` в `launcher/src-tauri/src/lib.rs`) содержит атомарный флаг отмены `cancel_flag: Arc<AtomicBool>` и мьютекс `install_lock: Arc<Mutex<()>>`, исключающий параллельный запуск двух установок (`try_lock` немедленно возвращает ошибку при занятой блокировке).

| Модуль (`launcher/src-tauri/src/`) | Ответственность |
| :--- | :--- |
| `lib.rs` | Инициализация плагинов (`dialog`, `opener`), регистрация IPC-команд, `AppState` |
| `catalog.rs` | Параллельная загрузка `launcher-catalog.json` с двух доменов |
| `mirrors.rs` | Параллельный пинг `/ping.txt`, 512 КиБ тест скорости и сортировка зеркал |
| `drives.rs` | Кроссплатформенный скан дисков (`sysinfo`), эвристика Wii U SD, расчёт свободного места и `eject` |
| `byoa/` | Чистый Rust-движок локальной сборки из пользовательских копий игр (`VirtualSource`, BPS1/VCDIFF патчер, загрузка чистых `.ppack`, упаковщики `wuhb.rs` и `wup_pack.rs`, сборщики `minecraft`, `buckshot`, `slime_rancher`) |
| `acnh_builder/` | Локальный сборщик *Animal Crossing: New Horizons* из копии Switch `v1.0.0` (`kit.rs`, `runner.rs`; ACNH Kit `1.5.2` / `W.10.5` со встроенным статическим `ffmpeg`/`ffprobe`, исправленным `bootMovie.h264` без ошибки `157-9999` и поддержкой SD-карт на 8 ГБ) |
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
2. **Замер пропускной способности:** если пинг пройден, выполняется запрос с заголовком `Range: bytes=0-524287` (`512 КиБ`, `SPEED_PROBE_TIMEOUT = 3500 мс`) к эталонному объекту (`/releases/byoa/buckshot-wiiu-clean-v55.ppack` или `/releases/byoa/minecraft-dualscreen-v688.ppack`). При получении не менее `16 384 Б` вычисляется `speed_mbps` с округлением до `0.1 Мбит/с`.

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

### BYOA-сборка `v1.5.3`, расшифровка содержимого и история версий

- **Slime Rancher `v46` и обновление метаданных (`v1.5.3`):** в *Slime Rancher* `v46` (`962 473 700` Б / `917.9 МиБ`, SHA-256 `689e5550dec6df1a79d957f883085ed529e6e8f1d5b9f1d6e325ec7da1044c94`) исправлено периодическое бесконечное зависание после логотипа Monomi Park на реальной Wii U (`0/0 = NaN` в `CompanyLogoScene::Update()` State 5 при `splashFadeInWaitTime = 0.0f` и `Time.deltaTime == 0`) и возвращён логотип «Slime Rancher» на экране загрузки (ожидание 3 VSync-кадров в `StandaloneStart` до синхронной загрузки `MainMenu`); лаунчер и все 4 автономных сборщика обновлены до `v1.5.3` с сохранением всех исправлений `v1.5.2`.
- **Исправления WUP, верификация чтения и ACNH Kit `1.5.2` (`v1.5.2`):** в ACNH Kit `1.5.2` (`W.10.5`) исправлен `bootMovie.h264`, вызывавший ошибку Wii U `157-9999` при запуске, и добавлена поддержка SD-карт объёмом 8 ГБ; в сборщике *Minecraft* исправлен детерминированный порядок записей FST и добавлена криптографическая проверка обратного чтения без кеша; в *Buckshot Roulette* и *Slime Rancher* добавлены некешируемая проверка обратного чтения и очистка служебных файлов macOS `._*`.
- **Усиление надёжности BYOA и 4 автономных сборщика (`v1.5.1`):** прямые загрузки готовых игровых архивов WUP/WUHB полностью удалены из каталога, интерфейса лаунчера и сайта; все 4 готовых порта (*Animal Crossing: NH*, *Minecraft: Wii U Edition*, *Buckshot Roulette*, *Slime Rancher*) собираются локально в едином лаунчере или 4 индивидуальных автономных сборщиках ([Nikita56792/parhelio-builders](https://github.com/Nikita56792/parhelio-builders), включая `.deb` для Linux) с встроенным статическим `ffmpeg`, строгой проверкой кеша и чекпоинтов Fast Runtime Update, защитой ключей WUP, точным расчётом прогресса `1×` и изолированным выбором каталога назначения.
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
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.5.3-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.5.3-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage`, `deb` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`) | `Parhelio-Launcher-1.5.3-linux-x64.AppImage`, `Parhelio-Launcher-1.5.3-linux-x64.deb` + `.sha256` |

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
