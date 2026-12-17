---
id: parhelio-launcher
title: "Parhelio Launcher: нативное ядро Rust + Tauri v2, движок BYOA и запись на SD"
sidebar_label: "Parhelio Launcher"
sidebar_position: 1
description: "Архитектура кроссплатформенного лаунчера Parhelio v1.4.1: встроенный чистый Rust-движок локальной сборки из пользовательских копий игр, clean-room сборщик ACNH и отдельное приложение ACNH Wii U Builder, автономные ОС-киты (macOS/Windows/Linux) с портативным Python 3.12, чистые .ppack-зеркала, 8-поточный загрузчик с failover, автодетектор SD/USB, подпись macOS и CI-матрица на ubuntu-22.04."
---

# Parhelio Launcher: нативное ядро Rust + Tauri v2, движок BYOA и запись на SD

**Parhelio Launcher** (`v1.4.1`, опубликован 17 декабря 2026 года, идентификатор пакета `ru.parhelio.launcher`) — нативное кроссплатформенное настольное приложение для локальной сборки пакетов Nintendo Wii U (`.wuhb` для Aroma, WUP Installer или распакованный каталог) из легальной копии игры пользователя с использованием чистых патч-паков `.ppack` и clean-room рантайм-комплекта ACNH, раскладки на SD-карту и опциональной расшифровки WUP.

В версии `v1.4.1` clean-room сборщик *Animal Crossing: New Horizons* (`acnh_builder/` + отдельное приложение `ACNH Wii U Builder 1.4.1`) получил полную автономность на всех трёх ОС (**macOS arm64**, **Windows x64**, **Linux x64**): встроенный портативный Python 3.12.10 с 6 модулями (`unicorn`, `etcpak`, `lz4`, `numpy`, `Pillow`, `zstandard`), автоматический preflight/самовосстановление кита, изоляцию окружения (`PYTHONNOUSERSITE=1`), поддержку `sevenz-rust2` (`bzip2`/`zstd`), `deflate64`/`zstd` ZIP, `titlekek`-ключей, длинных путей Windows `\\?\`, защиту от закрытия окна во время сборки и сворачивание сборки ACNH в фон в главном лаунчере. Сохранены полный паритет *Buckshot Roulette*, автообнаружение `otp.bin`, 6-язычная локализация, разделение CLI через `cli-bins` и совместимые `ubuntu-22.04` (`glibc 2.35`) AppImage.

---

## 1. Архитектура Rust + Tauri v2

Приложение разделено на тонкий пользовательский интерфейс на системном WebView и асинхронное системное ядро на Rust (`edition = "2021"`).

| Слой | Директория | Зависимости и параметры |
| :--- | :--- | :--- |
| **UI (WebView)** | `launcher/src/` | React `19.1`, TypeScript `5.8`, Vite `6.3`, `lucide-react`, `@tauri-apps/api` `2.5`, `@tauri-apps/plugin-dialog` `2.2`, `@tauri-apps/plugin-opener` `2.2` |
| **Ядро (Native)** | `launcher/src-tauri/` | Tauri `v2`, `tokio` (`full`), `reqwest` `0.12` (`rustls-tls`, `stream`, `gzip`, `json`), `zip` `2` (`deflate`), `sysinfo` `0.33`, `sha2` `0.10`, `serde` / `serde_json` |
| **Окно и бандл** | `launcher/src-tauri/tauri.conf.json` | `productName: "Parhelio Launcher"`, `identifier: "ru.parhelio.launcher"`, `1180×760` (`minWidth: 940`, `minHeight: 620`) |
| **Профиль сборки** | `launcher/src-tauri/Cargo.toml` | `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` |

### Размеры релизных сборок (`v1.4.1`)

Использование системного WebView (WKWebView на macOS, WebView2 на Windows) и выделение CLI-бинарников за feature-флаг `cli-bins` удерживают размер нативных установщиков `v1.4.1` в пределах `5.9–7.4 МБ` на Windows и macOS:

| Приложение и платформа | Архитектура и формат | Имя файла в `/releases/` | Точный размер | SHA-256 | Примечание |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Parhelio Launcher · macOS** | `arm64` `.dmg` (UDZO) | `Parhelio-Launcher-1.4.1-macos-arm64.dmg` | `7.4 МБ` (`7 752 855 Б`) | `08d6ffc5f8429438d11159c9f206cd340b1172a92cf362fad164c55788b80028` | Системный WKWebView, ad-hoc `codesign --deep` |
| **Parhelio Launcher · Windows** | `x86_64` MSVC NSIS `.exe` | `Parhelio-Launcher-1.4.1-windows-x64.exe` | `5.9 МБ` (`6 234 602 Б`) | `19b56f5fe2550d8e08652386e1c3fae10e013dd71ecce44d3ba0d6f38e5759c6` | Системный WebView2 |
| **Parhelio Launcher · Linux** | `x86_64` `.AppImage` (`ubuntu-22.04`) | `Parhelio-Launcher-1.4.1-linux-x64.AppImage` | `82.6 МБ` (`86 637 048 Б`) | `091fc6ea634bab52dfc0e21ed86c47a33c51f0f75d88062cc18b2cc2911d0fb9` | `glibc 2.35`, проверено в Ubuntu 24.04 LTS |
| **ACNH Wii U Builder · macOS** | `arm64` `.dmg` (UDZO) | `ACNH-WiiU-Builder-1.4.1-macos-arm64.dmg` | `7.4 МБ` (`7 774 938 Б`) | `3732614dbe9a0b7d69102180728ab897b9f08e0216c0e0a79c291c68f0ff8ec6` | Одноигровой бандл (`ru.parhelio.acnh-builder`) |
| **ACNH Wii U Builder · Windows** | `x86_64` MSVC NSIS `.exe` | `ACNH-WiiU-Builder-1.4.1-windows-x64.exe` | `5.9 МБ` (`6 221 712 Б`) | `e98c1957537c7382fea68ba9862e3607b757dbf592235ab5702c533251ab2a8f` | Одноигровой NSIS-установщик |
| **ACNH Wii U Builder · Linux** | `x86_64` `.AppImage` (`ubuntu-22.04`) | `ACNH-WiiU-Builder-1.4.1-linux-x64.AppImage` | `82.6 МБ` (`86 624 760 Б`) | `2fb93ba922336fe7b51f66e6694d4a5dae2a5fc6a0d74522dc2c2dd7797fed17` | `glibc 2.35`, проверено в Ubuntu 24.04 LTS |

### Структура модулей и IPC-интерфейс

Состояние бэкенда (`AppState` в `launcher/src-tauri/src/lib.rs`) содержит атомарный флаг отмены `cancel_flag: Arc<AtomicBool>` и мьютекс `install_lock: Arc<Mutex<()>>`, исключающий параллельный запуск двух установок (`try_lock` немедленно возвращает ошибку при занятой блокировке).

| Модуль (`launcher/src-tauri/src/`) | Ответственность |
| :--- | :--- |
| `lib.rs` | Инициализация плагинов (`dialog`, `opener`), регистрация 19 IPC-команд (12 базовых + 7 `acnh_*`), `AppState` (включая взаимную блокировку `install_lock` + `byoa_lock`) |
| `acnh_builder/` | Clean-room сборщик *Animal Crossing: New Horizons* Switch `v1.0.0` → Wii U (`switch_ingest.rs`, `wup_pack.rs`, `kit.rs`, `runner.rs`, автопоиск `otp.bin` и быстрое 10-секундное обновление рантайма) |
| `byoa/` | Чистый Rust-движок локальной сборки из пользовательских копий игр: `VirtualSource`, патчер BPS1/VCDIFF, двухзеркальный загрузчик `.ppack` с проверкой SHA-256, сборщики `minecraft-wiiu` и `buckshot-roulette`, инспектор `slime-rancher`, хук `byoa::register_external_builder`, упаковщики `wuhb.rs` и `rayon`-параллельный `wup_pack.rs` |
| `catalog.rs` | Параллельная загрузка `launcher-catalog.json` с двух доменов |
| `mirrors.rs` | Параллельный пинг `/ping.txt`, 512 КиБ тест скорости и сортировка зеркал |
| `drives.rs` | Кроссплатформенный скан дисков (`sysinfo`), эвристика Wii U SD, расчёт свободного места и `eject` |
| `downloader.rs` | 8-поточный HTTP Range загрузчик, `PositionedFile`, failover и телеметрия прогресса |
| `installer.rs` | Pre-flight проверки, копирование `.wuhb`, потоковая распаковка WUP с защитой от Zip-Slip и вызов расшифровки |
| `decrypt.rs` | Встроенная расшифровка WUP-пакетов Parhelio в `<Title>-Decrypted/{code,content,meta}` с проверкой Title ID и контрольных сумм (без `otp.bin`/`seeprom.bin`) |

Зарегистрированные IPC-команды Tauri (`invoke`):

| Команда | Сигнатура и назначение |
| :--- | :--- |
| `byoa_list_games` | Возвращает список поддерживаемых игр и метаданные встроенных/внешних сборщиков BYOA |
| `byoa_inspect_input` | Инспектирует локальную копию игры через `VirtualSource` (формат, версия/регион, состав файлов) без изменения исходников |
| `byoa_build_and_install` | Запускает локальную сборку пакета (`.wuhb`, WUP Installer или распакованный каталог) с загрузкой `.ppack` по SHA-256 и записью в целевой путь |
| `byoa_cancel` | Отменяет текущую фоновую сборку BYOA и удаляет временные файлы |
| `fetch_catalog` | Возвращает массив полученных JSON для проверки на стороне клиента |
| `probe_mirrors` | Запускает параллельный замер доступности, RTT и скорости обоих зеркал (`Vec<MirrorStatus>`) |
| `list_drives` | Выполняет сканирование подключённых накопителей в `tokio::task::spawn_blocking` (`Vec<DriveInfo>`) |
| `eject_drive(mount_path)` | Безопасно размонтирует и извлекает носитель средствами ОС |
| `install_package(request)` | Захватывает `install_lock`, скачивает пакет во временный файл и устанавливает его на носитель |
| `cancel_install()` | Устанавливает `cancel_flag` (`Ordering::SeqCst`) для немедленной остановки потоков и очистки временных файлов |
| `check_installed(target_path, target_mode)` | Сканирует выбранный каталог на наличие уже установленных пакетов из каталога |
| `open_folder(path)` | Открывает каталог назначения в системном файловом менеджере (`open`, `explorer`, `xdg-open`) |

Телеметрия передаётся во фронтенд через два push-события:
- `byoa-progress` — состояние фоновой локальной сборки и упаковки в `src-tauri/src/byoa/` (прогресс сохраняется и обновляется в фоне даже при закрытии модального окна `ByoaModal.tsx`);
- `install-progress` (`InstallProgress`) — события загрузчика/распаковщика с интервалом `120 мс` и фазами `connecting`, `downloading`, `copying`, `extracting`, `verifying`, `done`, `cancelled`, `error`.

---

## 2. Локальная сборка из копии пользователя (`v1.4.1`, `byoa/` и `acnh_builder/`)

Начиная с версии `v1.3.0`, пользовательский интерфейс лаунчера переведён на единую **Библиотеку + модальное окно игры (`ByoaModal.tsx`)**: вместо скачивания готовых WUP/WUHB с зеркал лаунчер локально собирает целевой пакет Wii U (`.wuhb` для Aroma, WUP Installer или распакованный каталог) на компьютере пользователя из его собственной легальной копии игры и чистого патч-пака `.ppack`. Активная сборка выполняется в фоне с сохранением прогресса (`byoa-progress`) при закрытии модального окна.

### Подсистемы движка `src-tauri/src/byoa/`

- **`VirtualSource`** — унифицированный чистый Rust-слой чтения исходных копий без предварительной ручной распаковки:
  - обычные каталоги, `.app`, `.zip`;
  - `.wua` (ZArchive / zstd), `.wuhb`, шифрованный WUP (с пользовательскими `keys.txt` / `otp.bin`), образы `.wud` / `.wux`;
  - архивы Godot PCK `v1–v4` (включая встроенные в исполняемый `.exe`);
  - установщики GOG Inno Setup `.exe`.
- **Патчер и загрузка `.ppack`** — встроенная реализация патчеров `BPS1` и `VCDIFF` плюс двухзеркальный загрузчик чистых `.ppack` с обоих зеркал (`/releases/byoa/`) с обязательной проверкой контрольной суммы `SHA-256`.
- **Генераторы выходных форматов** — чистый Rust-упаковщик `wuhb.rs` (создание `.wuhb` для Aroma) и `rayon`-параллельный `wup_pack.rs` (генерация шифрованного WUP Installer).
- **Точка расширения** — подготовлен программный хук `byoa::register_external_builder` для регистрации внешних модулей сборки (включая планируемый сборщик для *Animal Crossing: New Horizons*).

### Встроенные сборщики игр (`v1.4.0`)

| Идентификатор | Исходная копия пользователя | Чистый патч-пак (`/releases/`) | Результат и статус |
| :--- | :--- | :--- | :--- |
| `minecraft-wiiu` | Розничная *Minecraft: Wii U Edition* (Base + Update `v688`, регионы `EUR`/`USA`/`JPN`) | `byoa/minecraft-dualscreen-v688.ppack` (`8.95 МБ` / `9 387 174 Б`, SHA-256 `aa254bb11817bb286d00da179c25f070263e1ae1d7d08a6bcb7c7e992fe9f9a6`) | Побитово точная сборка DualScreen `v688` (`.wuhb`, WUP или распакованная папка). Также опубликован автономный CLI [`v688-byoa-1.0.0`](https://github.com/Nikita56792/minecraft-wiiu-dualscreen/releases/tag/v688-byoa-1.0.0). |
| `buckshot-roulette` | ПК-копия *Buckshot Roulette* (Steam / itch.io, Godot 4 — MP и SP, `.pck`/`.exe`/`.app`/папка) | `byoa/buckshot-wiiu-clean-v55.ppack` (`55.6 КБ` / `56 958 Б`, SHA-256 `a904c8ebbb2945c41211341f27045b168b2cb8881301b91a0224cba883c21583`) | Полный чистый Rust-конвертер ассетов Godot 4 (`meshes.pack`, `skins.pack`, `scenes/*.blayout`/`.bautoplay`, `GXT1`, `IMA-ADPCM`, `OBR8`, `BRLOC1`, `OBPK v2`, все 28 шейдеров GX2) → `.wuhb`, WUP или распакованная папка. |
| `slime-rancher` | ПК-копия *Slime Rancher* (Steam `v1.2.2` / GOG `.exe`) | — | Проверка ПК-копии (`byoa_inspect_input`); сборка в лаунчере в разработке. |
| `animal-crossing-nh` | Копия *Animal Crossing: New Horizons* Switch `v1.0.0` (`.nsp`/`.xci`/`.nsz`/`.xcz`/`.zip`/`.7z`/папка) | `acnh-builder-kit-manifest.json` + `ACNH_WiiU_Runtime_*.zip` (`4.11 МиБ`) + ОС-кит | Встроенный clean-room модуль `acnh_builder/` (WUP или распакованная папка) + отдельное приложение `ACNH Wii U Builder` и headless CLI `acnh-wiiu-builder`. |

---

## 3. Архитектура и поток данных установки

```mermaid
flowchart TD
    UI["React 19 UI (Библиотека + ByoaModal.tsx)"] -->|"invoke('byoa_inspect_input')"| VS["byoa/ VirtualSource (папки, .wua, .wuhb, WUP, PCK, Inno, .wud/.wux)"]
    UI -->|"invoke('byoa_build_and_install')"| BYOA["byoa/ Engine (BPS1/VCDIFF + Godot 4 конв. + wuhb.rs / rayon wup_pack.rs)"]
    BYOA -->|"SHA-256 .ppack (Cloud.ru / R2)"| Mir["mirrors.rs: /ping.txt + Range 512 KiB speed probe"]
    BYOA -->|"emit('byoa-progress')"| UI
    BYOA --> SD["Target SD / Folder (.wuhb, WUP install/ или распакованная папка)"]

    UI -->|"invoke('fetch_catalog')"| Cat["catalog.rs: parhelio.ru и global.parhelio.ru параллельно"]
    Cat --> Verify["catalog.ts: валидация, выбор по updatedAt, локальный кеш"]
    Verify --> UI
    UI -->|"invoke('list_drives')"| Drv["drives.rs: sysinfo + OS rules + Wii U SD heuristic"]
    UI -->|"invoke('install_package')"| Inst["installer.rs: install_lock + free space check (+32 MiB)"]
    Inst -->|"Step 1"| DL["downloader.rs: 8 workers x 8 MiB HTTP Range + failover"]
    DL -->|"Автовыбор зеркала"| Mir
    DL -->|"Cloud.ru / Cloudflare R2"| Tmp["Local temp file ($TMPDIR/parhelio-launcher/*.part)"]
    Tmp -->|"Format == wuhb / wup"| Write["4 MiB sequential write / 2-pass ZipArchive -> sync_all()"]
    Write -->|"emit('install-progress', 120ms)"| UI
    Write --> SD
```

---

## 4. 8-поточный HTTP Range загрузчик, live-бенчмарк и failover

Лаунчер загружает чистые патч-паки (`/releases/byoa/<file>`) и бинарные пакеты (`/releases/<fileName>`) исключительно с двух облачных зеркал Parhelio (`https://parhelio-dl.s3.cloud.ru/releases/` и `https://dl.parhelio.ru/releases/`).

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
| `MAX_RETRIES_PER_CHUNK` | `6` | Число попыток на один 8 МиБ сегмент с линейным backoff (`250 мс × attempt`) |
| `FAILOVER_AFTER_FAILURES` | `2` | Порог сбоев для переключения всех воркеров на резервное зеркало |
| `PROGRESS_INTERVAL` / `SPEED_WINDOW` | `120 мс` / `2500 мс` | Период событий прогресса и скользящее окно расчёта скорости и ETA |

В многопоточном режиме временный файл предварительно выделяется вызовом `file.set_len(total_bytes)`. Запись выполняется через обёртку `PositionedFile`:

- На **Unix (macOS / Linux)** используется `std::os::unix::fs::FileExt::write_all_at` (системный вызов `pwrite`), что позволяет всем 8 воркерам писать непересекающиеся диапазоны без пользовательского мьютекса.
- На **Windows** используется `Arc<std::sync::Mutex<File>>` с парой `seek` + `write_all`.

### Живой failover без потери прогресса

Если при скачивании сегмента на основном зеркале (`mirror_idx == 0`) происходит обрыв потока, таймаут чтения (`20 с`) или HTTP-ошибка, уже полученные байты в `write_buf` сбрасываются на диск, а счётчик `written_in_chunk` сохраняется. Когда число сбоев достигает `FAILOVER_AFTER_FAILURES = 2` (локально или суммарно по воркерам `primary_failures`), выполняется атомарное переключение:

```rust
let _ = active_mirror_idx.compare_exchange(
    0,
    1,
    Ordering::SeqCst,
    Ordering::Relaxed,
);
```

Последующий повторный запрос этого сегмента (и все новые сегменты у всех 8 воркеров) уходит на резервное зеркало с продолжением строго от `chunk.start + written_in_chunk`. Если сервер не поддерживает `Accept-Ranges`, загрузчик прозрачно переходит в `download_single_stream` с обходом всех зеркал по кругу.

---

## 5. Обнаружение SD/USB, режимы путей и потоковая распаковка

### Кроссплатформенное обнаружение накопителей (`drives.rs`)

Функция `list_drives()` опрашивает тома через `sysinfo::Disks` и фильтрует системные разделы по правилам целевой ОС:

| ОС | Включаемые тома | Исключаемые тома | Безопасное извлечение (`eject_drive`) |
| :--- | :--- | :--- | :--- |
| **macOS** | `/Volumes/*` и `sys_removable` | `/`, `/System/`, `/private/`, `/dev`, `TimeMachine`, `devfs`, `autofs` | `diskutil eject <mount_path>` |
| **Linux** | `/run/media/*`, `/media/*`, `/mnt/*` и `sys_removable` | `tmpfs`, `squashfs`, `overlay`, `proc`, `sysfs`, `devtmpfs`, `fuse.portal` | `findmnt -n -o SOURCE` → `udisksctl unmount -b` + `udisksctl power-off -b` (фолбэк `umount`) |
| **Windows** | Съёмные и несистемные буквы дисков | Несъёмный системный том `C:\` | PowerShell COM `Shell.Application`: `Namespace(17).ParseName('<X>:').InvokeVerb('Eject')` |

Для каждого найденного тома вычисляется эвристика `is_likely_wiiu_sd`: истинна при наличии каталога `wiiu/apps` (или `wiiu/`), каталога `install/` либо файловой системы семейства FAT (`fat`, `msdos`). Список сортируется так, чтобы вероятные SD-карты Wii U с существующими маркерами всегда отображались первыми.

### Проверка места и режимы назначения (`installer.rs`, `byoa/mod.rs`)

Перед началом загрузки или локальной сборки проверяется доступное место через `available_space_for_path()` одновременно на **целевом накопителе** и на **системном диске** (для временных файлов в `$TMPDIR/parhelio-launcher/`), требуя `size_bytes + 32 МиБ` (`SAFETY_SPACE_MARGIN_BYTES`). При обновлении существующего `.wuhb` его текущий размер вычитается из требуемого свободного места. Временные файлы защищены RAII-гардами (`TempFileGuard` / `TempDir`), гарантирующими удаление при отмене или ошибке.

Режимы назначения (`resolve_byoa_destination` и `resolve_destination`):

| Режим в UI (`TargetMode`) | Формат `.wuhb` | Формат `WUP Installer` | Распакованная папка (`decrypted`) |
| :--- | :--- | :--- | :--- |
| `sd_auto` («SD-карта») | `<root>/wiiu/apps/<fileName>` | `<root>/install/<Title>/` | `<root>/<Title>-Decrypted/` |
| `folder` («Выбрать путь») | `<folder>/<fileName>` | `<folder>/<Title>/` (или распаковка WUP в `<folder>`) | `<folder>/<Title>-Decrypted/` |

На уровне бэкенда для обратной совместимости сохранён режим `decrypt` (только для WUP/распакованной папки, вывод в `<folder>/<Title>-Decrypted/`); попытка передать в нём `.wuhb` возвращает ошибку. Функция `validate_file_name` запрещает разделители пути, `..`, `:` и нулевые байты.

### Последовательная запись `.wuhb` и безопасная распаковка WUP

Поскольку SD-карты (особенно в FAT32) резко теряют скорость при параллельной случайной записи, загрузка идёт в локальный временный файл в 8 потоков, а запись на SD всегда выполняется **последовательно в 1 поток** буфером `4 МиБ` (`IO_BUFFER_SIZE`):

- **`.wuhb` (`copy_wuhb_to_destination`):** старая копия удаляется заранее (чтобы избежать переполнения почти полной SD-карты), файл записывается во временное имя `*.wuhb.parhelio.tmp`, затем вызывается `writer.sync_all()` для сброса буферов ОС на флеш-память и выполняется атомарный `fs::rename`.
- **WUP `.zip` (`extract_wup_zip_to_destination`):** выполняется в два прохода. На первом проходе каждый элемент `ZipArchive` проверяется функцией `sanitize_zip_entry_path`:
  - **Защита от Zip-Slip:** отклоняются абсолютные пути (начинающиеся с `/`), префиксы букв дисков Windows (`C:`), переходы `..`, нулевые байты `\0` и любые компоненты пути, отличные от `Component::Normal`.
  - **Фильтрация служебного мусора:** игнорируются записи внутри `__MACOSX/`, а также `.DS_Store`, `Thumbs.db` и AppleDouble-файлы `._*`.
  - **Защита от двойного `install/install/`:** если целевая папка оканчивается на `install`, а внутри архива пути начинаются с `install/<Title>/...`, ведущий сегмент `install` автоматически отбрасывается.
  - **Оборачивание «голых» файлов:** если архив содержит файлы WUP прямо в корне без папки тайтла, они автоматически помещаются в подпапку `wup_folder_name` из каталога.
  - На втором проходе файлы извлекаются буфером `4 МиБ`, и после каждого файла вызывается `out_file.sync_all()`.

### Расшифровка содержимого и улучшения `v1.2.2–1.2.4`

- **Расшифровка WUP (`v1.2.4` → `v1.3.0`, `decrypt.rs`):** в `v1.2.4` добавлена встроенная расшифровка WUP-пакетов в `<название>-Decrypted/{code,content,meta}` с проверкой Title ID и контрольных сумм без `otp.bin` и `seeprom.bin`; в `v1.3.0` выбор выходного формата (`.wuhb`, `WUP Installer` или распакованная **Папка**) перенесён прямо в модальное окно игры `ByoaModal.tsx` с защитой от перезаписи и очисткой временного каталога при отмене.
- **Новый фирменный знак (`v1.2.3`):** в шапке лаунчера используется знак 03 «Складка» (`mark.svg`), адаптивный `favicon.svg` и обновлённый набор иконок приложения (`app-icon.svg` → `icon.icns` / `icon.ico`).
- **Очередь загрузок и SD-детект (`v1.2.2`):** на macOS физические SD-карты (включая встроенный кардридер) определяются через `diskutil list -plist physical`; у готовых строк появилась кнопка открытия папки, а при запуске очереди настройки сворачиваются с автопрокруткой к активному пакету (6 языков).

---

## 6. Динамический каталог и цепочка fallback

Файл `public/launcher-catalog.json` публикуется вместе с сайтом. Он содержит список игр, пакеты установки и ссылки на поддержку. Каждая публикация получает новый `updatedAt` в UTC.

1. Нативный лаунчер запрашивает файл с обоих доменов Parhelio параллельно. Таймаут соединения — 2 секунды, общий таймаут — 5 секунд на запрос. Размер ответа ограничен 512 КиБ.
2. Клиент проверяет структуру данных и формат ссылок. Из корректных ответов выбирается версия с самым свежим `updatedAt`. После проверки каталог сохраняется в локальном хранилище.
3. При запуске без сети лаунчер берёт последнюю сохранённую версию. Если кеш пуст, используется тот же JSON из сборки. Во время проверки текущий список остаётся доступен.
4. Обновление запускается автоматически при открытии, каждые пять минут в открытом окне и при восстановлении сети. Проверку также можно запустить кнопкой у заголовка.

---

## 7. CI-матрица и особенности подписи macOS

Сборочный конвейер описан в `.github/workflows/build-launcher.yml` (триггеры: `push` в `main` по маске `launcher/**` и ручной `workflow_dispatch`).

| Раннер GitHub Actions | Таргет Rust | Бандл Tauri | Нормализованные артефакты (`v1.4.1`) |
| :--- | :--- | :--- | :--- |
| `macos-latest` | `aarch64-apple-darwin` | `app` → `hdiutil create -format UDZO` | `Parhelio-Launcher-1.4.1-macos-arm64.dmg`, `ACNH-WiiU-Builder-1.4.1-macos-arm64.dmg` + `.sha256` |
| `windows-latest` | `x86_64-pc-windows-msvc` | `nsis` | `Parhelio-Launcher-1.4.1-windows-x64.exe`, `ACNH-WiiU-Builder-1.4.1-windows-x64.exe` + `.sha256` |
| `ubuntu-22.04` | `x86_64-unknown-linux-gnu` | `appimage` (`APPIMAGE_EXTRACT_AND_RUN=1`, `NO_STRIP=true`, `glibc 2.35`) | `Parhelio-Launcher-1.4.1-linux-x64.AppImage`, `ACNH-WiiU-Builder-1.4.1-linux-x64.AppImage` + `.sha256` |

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
