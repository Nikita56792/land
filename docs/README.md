# Parhelio (`parhelio.ru`) — Документация проекта

Полная техническая документация лендинга **Parhelio** — витрины нативных портов для Nintendo Wii U и приложений для macOS (Apple Silicon) с отказоустойчивой двухрегиональной инфраструктурой и прямой публикацией без зависимости от GitHub.

## Содержание `docs/`

| Файл | Что внутри |
| :--- | :--- |
| [ARCHITECTURE.md](./ARCHITECTURE.md) | Архитектура доменов, DNS в Cloudflare, схема РФ (`parhelio.ru`) ↔ Мир (`global.parhelio.ru`), SmartMirror (`parhelio-dl.s3.cloud.ru` ↔ `dl.parhelio.ru`), SSL и защита от блокировок ТСПУ |
| [DEPLOYMENT.md](./DEPLOYMENT.md) | Прямой деплой сайта и файлов с Mac **без GitHub** (`scripts/deploy-site.sh`, `scripts/sync-mirrors.sh`, `wrangler.jsonc`, `rclone`), настройка секретов и план восстановления, если GitHub-репозиторий будет удалён |
| [RELEASES_AND_MIRRORS.md](./RELEASES_AND_MIRRORS.md) | Реестр настольных релизов (`Parhelio Launcher 1.5.0`, 4 автономных сборщиков Wii U `1.5.0` и приложений Mac), политика BYOA, URL зеркал и лимиты Free Tier |
| [LAUNCHER.md](./LAUNCHER.md) | Архитектура **Parhelio Launcher 1.5.0** и **4 автономных сборщиков** (Rust + Tauri v2, BYOA), 8-поточный загрузчик патч-паков и failover Cloud.ru ↔ R2, автоопределение SD-карт (macOS/Windows/Linux) и публикация релизов |
| [CONTENT_AND_TECH_NOTES.md](./CONTENT_AND_TECH_NOTES.md) | Фактические инженерные спецификации всех 5 портов Wii U (Minecraft, Buckshot Roulette, Slime Rancher, Subnautica, Animal Crossing: New Horizons) и 4 приложений Mac |

## Быстрые команды (с Mac, без GitHub)

```bash
# 1. Собрать и выложить сайт сразу на Yandex (parhelio.ru) + Cloudflare Worker (global.parhelio.ru)
./scripts/deploy-site.sh

# 2. Обновить только РФ-зеркало сайта (Yandex Object Storage -> parhelio.ru)
./scripts/deploy-site.sh --yandex

# 3. Обновить только мировое зеркало сайта (Cloudflare Worker -> global.parhelio.ru)
./scripts/deploy-site.sh --cf

# 4. Синхронизировать настольные установщики приложений и сборщиков + ping.txt в Cloud.ru и Cloudflare R2
./scripts/sync-mirrors.sh --files

# 5. Настроить профили rclone из локального ~/.parhelio-keys.env (chmod 600)
./scripts/setup-rclone.sh
```

## Английский перевод wiki

Русские статьи находятся в `wiki/docs/`. Английские версии добавляйте в `wiki/i18n/en/docusaurus-plugin-content-docs/current/` под теми же относительными путями. Например, для `wiki/docs/mac/kraken.md` нужен `current/mac/kraken.md`. Сохраните `id`, `slug` и явные идентификаторы разделов, переведите заголовок, описание, подпись в меню и текст статьи.

Команда `npm run build` собирает сайт с документацией. Когда у каждой статьи есть английский файл, сборка автоматически создаёт `/docs/en/` и добавляет RU / EN в шапку и мобильное меню. Критерий сборки — наличие соответствующих файлов. Полноту текста проверяет редактор.

Ссылки на `/docs/` и вложенные статьи учитывают ручной выбор языка на сайте, затем основной язык браузера. Русскому соответствует RU, всем остальным языкам — EN. Переключатель сохраняет предпочтение для сайта и документации. Прямая ссылка на `/docs/en/` открывает английское издание. Подписи меню, боковой панели и подвала для него хранятся в `wiki/i18n/en/`.
