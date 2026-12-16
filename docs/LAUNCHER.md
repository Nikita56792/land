# Parhelio Launcher — Архитектура, сборка и публикация релизов

**Parhelio Launcher** — кроссплатформенный нативный лаунчер и установщик игр Nintendo Wii U на **Rust + Tauri v2** (macOS Apple Silicon, Windows x64, Linux x64).

## Установка игры
1. **Выбор игры** из динамического каталога `launcher-catalog.json` (`.wuhb` для Aroma и/или `WUP Installer .zip`).
2. **Выбор SD-карты Wii U** (автоопределение съёмного накопителя) или любой локальной папки вручную.
3. **Загрузка и установка** в 8 параллельных потоков с автопереключением между зеркалами **Cloud.ru (РФ / СНГ)** и **Cloudflare R2 (Мир)**, автоматической раскладкой по путям Wii U и безопасным извлечением SD-карты.

---

## 1. Архитектура (`launcher/`)

| Слой | Технологии | Ответственность |
| :--- | :--- | :--- |
| **Фронтенд (`launcher/src/`)** | React 19 + TypeScript + Vite + Lucide | Минималистичный UI в стиле Parhelio, 3-шаговый пайплайн, отображение скорости/потоков/зеркал, выбор SD-карты или произвольной папки |
| **Бэкенд (`launcher/src-tauri/`)** | Rust 2021 + Tauri v2 (`tokio`, `reqwest` с `rustls-tls`, `zip`, `sysinfo`, `sha2`, `tauri-plugin-dialog`, `tauri-plugin-opener`) | Пинг зеркал, 8-поточный HTTP Range-загрузчик с failover, распаковка WUP `.zip` и раскладка `.wuhb`, детект и безопасное извлечение SD-карт |
| **Динамический каталог** | `public/launcher-catalog.json` | Список зеркал, портов, размеров, Title ID, форматов `.wuhb` / `WUP` и подсказок по установке — обновляется на сайте без пересборки лаунчера |

Конфигурация приложения (`launcher/src-tauri/tauri.conf.json`):
- `productName`: `Parhelio Launcher`
- `identifier`: `ru.parhelio.launcher`
- `version`: `1.2.4`
- Release-профиль Rust (`Cargo.toml`): `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` — компактный и быстрый нативный бинарник.

---

## 2. Многопоточный загрузчик (8 потоков) и SmartMirror Failover

Лаунчер **не использует GitHub** для скачивания игр. Все бинарники загружаются напрямую с двух независимых облачных зеркал Parhelio:
- **РФ / СНГ (Cloud.ru Evolution):** `https://parhelio-dl.s3.cloud.ru/releases/<fileName>`
- **Мир (Cloudflare R2):** `https://dl.parhelio.ru/releases/<fileName>`

Принцип работы загрузчика:
1. **Проба задержки (`/ping.txt`):** при запуске лаунчер параллельно опрашивает `/ping.txt` на обоих зеркалах (ожидается ответ `ok`) и выбирает ближайшее рабочее зеркало. Пользователь может в любой момент зафиксировать `Авто`, `РФ (Cloud.ru)` или `Мир (Cloudflare R2)`.
2. **8 параллельных HTTP Range-потоков:** при поддержке сервером `Accept-Ranges: bytes` файл разбивается на диапазоны и качается в 8 потоков через `reqwest` (`rustls-tls`), насыщая канал без ограничений одного TCP-соединения.
3. **Автопереключение (Failover):** при обрыве соединения, 5xx-ошибке, таймауте или недоступности активного зеркала сегмент автоматически перенаправляется на резервное зеркало без потери уже загруженных частей.
4. **Контроль целостности:** по завершении проверяется ожидаемый размер `sizeBytes` (и при наличии SHA-256), после чего выполняется установка на целевой носитель.

---

## 3. Динамический каталог (`public/launcher-catalog.json`)

Файл каталога публикуется вместе со статическим сайтом по адресам:
- `https://parhelio.ru/launcher-catalog.json`
- `https://global.parhelio.ru/launcher-catalog.json`

Файл используется и как встроенный каталог новой сборки. Обновляйте его перед публикацией на обоих доменах.

- `schemaVersion` задаёт формат. Текущая версия — `1`. При каждом изменении повышайте `updatedAt`, используя дату и время UTC в ISO 8601.
- `games` содержит игры, статус, обложки и пакеты установки. Идентификаторы игр и пакетов должны быть уникальными. Новые пакеты сначала разместите на обоих файловых зеркалах. Для сборки без пакетов используйте `packages: []`.
- `donations` содержит подписи и HTTPS-ссылки. Эти данные выводятся в подвале и окне завершения установки. Пустой массив скрывает оба блока. Пустой `games` скрывает все игры.
- `mirrors` сохраняет метаданные зеркал. Нативный загрузчик настраивает выбор файлового зеркала отдельно от обновления каталога.

Настольный лаунчер запрашивает оба домена параллельно при запуске, затем каждые пять минут в активном окне, при возвращении в окно и восстановлении сети. Кнопка у заголовка каталога запускает проверку вручную. Веб-превью читает тот же файл с домена, где открыто. Лаунчер проверяет формат и выбирает корректный ответ с наибольшим `updatedAt`. Офлайн открывается последняя проверенная версия из локального хранилища, а на первом запуске — каталог из сборки.

Если на одном домене ещё доступен каталог прежнего формата, лаунчер учитывает его дату и может принять список игр, сохранив текущие ссылки на поддержку. Для обновления и игр, и ссылок опубликуйте `dist/launcher-catalog.json` на обоих доменах через `./scripts/deploy-site.sh`. Установленные лаунчеры с поддержкой этого формата получат изменения при следующей проверке. Для отката опубликуйте предыдущее содержимое с новым `updatedAt`.

Для локальной проверки соберите лаунчер командой `npm --prefix launcher run build` и откройте его через `npm exec -- vite preview` из каталога `launcher` либо запустите `npm run dev` в этом же каталоге.

---

## 4. Автоопределение SD-карты Wii U и раскладка файлов

Лаунчер сканирует смонтированные диски через `sysinfo` и платформенные механизмы:

| ОС | Обнаружение SD-карты | Безопасное извлечение |
| :--- | :--- | :--- |
| **macOS** | Физические диски из `diskutil list -plist physical`. Встроенный кардридер может отмечать карту как `Internal`. Для такого устройства проверяются шина SD и признак съёмного носителя. | `diskutil eject <mount_point>` |
| **Windows** | Съёмные диски (`DRIVE_REMOVABLE`, `D:\`, `E:\`, …) + проверка маркеров Wii U и свободного места | PowerShell `Shell.Application` / безопасное извлечение тома |
| **Linux** | Съёмные точки монтирования в `/media/*`, `/run/media/*`, `/mnt/*` (`sysinfo` + `/sys/block/*/removable`) | `udisksctl unmount` + `udisksctl power-off` (фолбэк `umount`) |

### Логотип в версии 1.2.3

В шапке лаунчера используется белый знак 03 «Складка» без подложки из `launcher/public/mark.svg`. Иконка вкладки `launcher/public/favicon.svg` меняет цвет в зависимости от темы системы. Для Dock, панели задач и установщиков используется `launcher/app-icon.svg` с сине-фиолетовой подложкой. Команда `npm --prefix launcher run icons` обновляет набор `launcher/src-tauri/icons/` и добавляет поля для macOS. После этого пересоберите приложение. Привязка в `launcher/src-tauri/build.rs` обновляет встроенные значки при изменении файлов.

### Очередь загрузок в версии 1.2.2

Статус «Загружено» относится к выбранному формату и месту сохранения в текущем сеансе. У каждой готовой строки есть кнопка открытия папки. При загрузке настройки сворачиваются, а список прокручивается до текущего пакета. Для нескольких пакетов итоговое окно показывает общую папку. Сообщения обновлены на шести языках в `launcher/src/i18n.ts`, логика и стили находятся в `launcher/src/App.tsx` и `launcher/src/styles.css`.

### Куда сохранить файлы

Вкладка **SD-карта** показывает съёмные носители и пути для обоих форматов. Пока окно видно и загрузка не идёт, лаунчер повторяет поиск каждые пять секунд и при возвращении в окно. Для SD-карты лаунчер создаёт недостающие папки автоматически.

- **Aroma (`.wuhb`):** копируется напрямую в `<target>/wiiu/apps/<FileName>.wuhb`.
- **WUP Installer (`.zip`):** архив (упакованный в store-режиме без сжатия) распаковывается в `<target>/install/<wupFolderName>/` с защитой от zip-slip и созданием промежуточных директорий.

Во вкладке **Выбрать путь** пользователь указывает папку через системный диалог. Лаунчер сохраняет файлы `.wuhb` прямо в неё, а пакеты WUP распаковывает по папкам игр. Выбранный путь сохраняется при включении и отключении расшифровки.

### Расшифровка содержимого в версии 1.2.4

Во вкладке **Выбрать путь** укажите папку и включите **Расшифровать содержимое**. Для каждой игры в очереди выбирается один пакет WUP. Снятие галочки или возврат на SD восстанавливает исходные форматы ожидающих пакетов. Лаунчер скачает обычный WUP из каталога, проверит Title ID и контрольные суммы, затем создаст `<название>-Decrypted/{code,content,meta}`. Папки из предыдущих версий сохраняют свои имена. При ошибке или отмене временная папка удаляется. Готовая папка игры защищена от перезаписи.

Режим рассчитан на сборки Parhelio со стандартным ключом содержимого NUSPacker. При подготовке новых релизов сохраняйте этот формат. Файлы консоли `otp.bin` и `seeprom.bin` для этого режима не нужны. Не включайте их в репозиторий, приложение или раздачу.

Обработка WUP находится в `launcher/src-tauri/src/decrypt.rs`, вызов и прогресс в `installer.rs`, выбор режима и очередь в `launcher/src/App.tsx`. Для проверки из корня проекта положите ZIP из каталога в `downloads/staged-zips/`. Команда оставит распакованные игры в указанной временной папке.

```bash
export WUP_TEST_DIR="$(mktemp -d)"
cargo test --release --manifest-path launcher/src-tauri/Cargo.toml --lib staged_releases -- --ignored --nocapture
```

---

## 5. Локальная разработка и сборка

### Требования
- **Node.js 22+** и **npm**
- **Rust (stable)** + `cargo`
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Windows:** Visual Studio Build Tools (C++ workload) + WebView2 (предустановлен в Windows 10/11)
- **Linux (Ubuntu/Debian):**
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libssl-dev pkg-config
  ```

### Команды
```bash
cd launcher
npm ci

# Запуск в режиме разработки (Vite + Tauri hot-reload)
npm run tauri dev

# Продакшн-сборка под текущую платформу
npm run tauri build
```

Готовые установщики появляются в `launcher/src-tauri/target/release/bundle/`:
- macOS: `dmg/Parhelio Launcher_1.2.4_aarch64.dmg`
- Windows: `nsis/Parhelio Launcher_1.2.4_x64-setup.exe`
- Linux: `appimage/Parhelio Launcher_1.2.4_amd64.AppImage`

---

## 6. Сборка под 3 ОС в CI и публикация на Cloud.ru и Cloudflare R2

### Автоматическая сборка через GitHub Actions
Workflow [`.github/workflows/build-launcher.yml`](../.github/workflows/build-launcher.yml) запускается при пуше в `main` с изменениями в `launcher/**` или вручную через `workflow_dispatch`.

Матрица собирает и нормализует три артефакта (+ файлы `.sha256`):
- `Parhelio-Launcher-1.2.4-macos-arm64.dmg` (`macos-latest`, `aarch64-apple-darwin`)
- `Parhelio-Launcher-1.2.4-windows-x64.exe` (`windows-latest`, `x86_64-pc-windows-msvc`)
- `Parhelio-Launcher-1.2.4-linux-x64.AppImage` (`ubuntu-latest`, `x86_64-unknown-linux-gnu`)

> **Важно:** GitHub Actions используется **только как сборочный конвейер** (артефакты для скачивания разработчиком). На сайте `parhelio.ru` и `global.parhelio.ru` ссылки на скачивание лаунчера ведут **исключительно на Cloud.ru и Cloudflare R2** через `useSmartMirror().getReleaseUrl(...)`.

### Локальные сборки 1.2.4

Установщики и контрольные суммы лежат в `launcher/dist-release/`. DMG для Apple Silicon подписан локальной подписью ad hoc. Windows x64 собран на Mac через MinGW и NSIS с включённым `WebView2Loader.dll`. Linux x64 собран в Docker на Debian 12. Публикация выполняется отдельно.

### Публикация собранных установщиков на зеркала Parhelio

1. Скачайте 3 артефакта из запуска `Build Parhelio Launcher` (или возьмите локально собранный `.dmg` на Mac) в локальную папку, например `~/Downloads/parhelio-launcher-1.2.4/`.
2. Загрузите файлы на оба зеркала через настроенный `rclone` (см. [DEPLOYMENT.md](./DEPLOYMENT.md)):

```bash
RELEASE_DIR="$HOME/Downloads/parhelio-launcher-1.2.4"

for FILE in \
  Parhelio-Launcher-1.2.4-macos-arm64.dmg \
  Parhelio-Launcher-1.2.4-windows-x64.exe \
  Parhelio-Launcher-1.2.4-linux-x64.AppImage
do
  rclone copyto "$RELEASE_DIR/$FILE" "cloudru:parhelio-ru-storage/releases/$FILE" \
    --s3-no-check-bucket --s3-chunk-size 16M --s3-upload-concurrency 4 \
    --header-upload "Cache-Control: public, max-age=31536000, immutable"

  rclone copyto "$RELEASE_DIR/$FILE" "r2:parhelio-wstorage/releases/$FILE" \
    --s3-no-check-bucket --s3-chunk-size 16M --s3-upload-concurrency 4 \
    --header-upload "Cache-Control: public, max-age=31536000, immutable"
done
```

3. Проверьте доступность с обоих зеркал:
```bash
for FILE in \
  Parhelio-Launcher-1.2.4-macos-arm64.dmg \
  Parhelio-Launcher-1.2.4-windows-x64.exe \
  Parhelio-Launcher-1.2.4-linux-x64.AppImage
do
  curl -sI "https://parhelio-dl.s3.cloud.ru/releases/$FILE" | head -n 1
  curl -sI "https://dl.parhelio.ru/releases/$FILE" | head -n 1
done
```

4. При выпуске новой версии
   - Обновите версию в `launcher/package.json`, `launcher/src/App.tsx`, `launcher/src-tauri/tauri.conf.json`, `launcher/src-tauri/Cargo.toml` и файлах блокировки зависимостей.
   - Обновите имена файлов в `.github/workflows/build-launcher.yml`. После загрузки на оба зеркала обновите ссылки в `src/Details.tsx` и заголовки версий в `src/i18n.tsx`.
   - Залейте новые артефакты на Cloud.ru и Cloudflare R2 и выложите сайт командой `./scripts/deploy-site.sh`.
