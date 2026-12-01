import { GameMedia } from "./GameMedia";
import {
  Download,
  MonitorDown,
  BookOpen,
  Monitor,
  Gamepad2,
} from "lucide-react";
import { type MacApp, type GamePort } from "./data/catalog";
import { type PortUpdate, stories, formatDate } from "./data/editorial";
import { appNotes, noteTitles, portNotes } from "./data/copy";
import { useEffect, useState, type MouseEvent } from "react";
import {
  cachedReleaseUrl,
  defaultReleaseUrl,
  resolveReleaseUrl,
} from "./lib/mirrors";
import { AppIcon, GameFacts } from "./Library";

type FileEntry = { name: string; meta: string; file: string; path?: string };
function DownloadFile({ item }: { item: FileEntry }) {
  const [href, setHref] = useState(
    () => cachedReleaseUrl(item.file) || defaultReleaseUrl(item.file),
  );
  const [unavailable, setUnavailable] = useState(false);
  useEffect(() => {
    let mounted = true;
    void resolveReleaseUrl(item.file).then((url) => {
      if (mounted && url) setHref(url);
    });
    return () => {
      mounted = false;
    };
  }, [item.file]);

  async function download(event: MouseEvent<HTMLAnchorElement>) {
    if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey)
      return;
    if (cachedReleaseUrl(item.file) === href) return;
    event.preventDefault();
    const route = location.href;
    const url = await resolveReleaseUrl(item.file);
    if (location.href !== route) return;
    setUnavailable(!url);
    if (url) {
      setHref(url);
      location.assign(url);
    }
  }

  return (
    <>
      <a className="file" href={href} download={item.file} onClick={download}>
        <Download size={19} />
        <div>
          <strong>{item.name}</strong>
          <small>{item.path || item.file}</small>
        </div>
        <span className="mono">{item.meta}</span>
      </a>
      {unavailable && (
        <p role="status">
          Файл временно недоступен. Попробуйте скачать его позже.
        </p>
      )}
    </>
  );
}

function Downloads({ files }: { files: FileEntry[] }) {
  return (
    <section className="file-box">
      <div className="section-head">
        <h2>Файлы</h2>
      </div>
      {files.map((item) => (
        <DownloadFile key={item.file} item={item} />
      ))}
    </section>
  );
}
function Specs({ rows }: { rows: { label: string; value: string }[] }) {
  return (
    <dl className="specs">
      {rows.map((row) => (
        <div key={row.label}>
          <dt>{row.label}</dt>
          <dd>{row.value}</dd>
        </div>
      ))}
    </dl>
  );
}
const wikiGame: Record<string, string> = {
  minecraft: "minecraft",
  buckshot: "buckshot-roulette",
  slime: "slime-rancher",
  acnh: "animal-crossing",
  subnautica: "subnautica",
};
export function PortDetail({ game }: { game: GamePort }) {
  const story = stories[game.slug];
  const packages = game.mirrors.packages || [];
  return (
    <article className={"detail port-page port-" + game.slug}>
      <a className="back" href="#games">
        Каталог портов
      </a>
      <header className="port-cover">
        <img
          className="port-art"
          src={"./media/art/" + game.slug + "-cover.webp"}
          alt=""
          fetchPriority="high"
        />
        <div className="cover-copy">
          <div className="port-platform">
            <Gamepad2 size={18} /> Nintendo Wii U <span> / </span>
            {packages.length ? "Доступен" : "В разработке"}
          </div>
          <h1>
            <img
              src={"./media/art/" + game.slug + "-logo.webp"}
              alt={game.title}
            />
          </h1>
          <p>{portNotes[game.slug]}</p>
        </div>
      </header>
      <div className="port-record">
        <GameFacts slug={game.slug} />
        <span className="record-version">
          Сборка <b>{game.mirrors.releaseTag}</b>
        </span>
      </div>
      <div className="port-spread">
        <GameMedia game={game} />
        <aside className="port-release">
          {packages.length ? (
            <Downloads
              files={packages.map((p) => ({
                name: p.shortTag,
                meta: p.sizeLabel,
                file: p.fileName,
                path: p.installPath,
              }))}
            />
          ) : (
            <div className="file-box">
              <h2>Статус порта</h2>
              <p>В разработке. Публичной сборки пока нет.</p>
            </div>
          )}
          {game.notice && <p className="release-note">{game.notice}</p>}
          <a
            className="text-link"
            href={"./docs/games/" + wikiGame[game.slug] + "/"}
          >
            <BookOpen size={16} />
            Документация порта
          </a>
        </aside>
      </div>
      <section className="screen-roles">
        <h2>Два экрана Wii U</h2>
        <div>
          <section>
            <h3>
              <Monitor size={21} />
              Телевизор
            </h3>
            <p>{game.tvRole}</p>
          </section>
          <section>
            <h3>
              <Gamepad2 size={21} />
              GamePad
            </h3>
            <p>{game.gamepadRole}</p>
          </section>
        </div>
      </section>
      <div className="port-spread port-reference">
        <section>
          <h2>О сборке</h2>
          <Specs rows={game.telemetry} />
        </section>
        <section>
          <h2>Вопросы об игре</h2>
          {story.faq.map((item) => (
            <details key={item.q}>
              <summary>{item.q}</summary>
              <p>{item.a}</p>
            </details>
          ))}
        </section>
      </div>
      <p className="port-credit">{story.developerCredit}</p>
    </article>
  );
}

export function MacDetail({ app }: { app: MacApp }) {
  return (
    <article className="detail block">
      <a className="back" href="#apps">
        Приложения для Mac
      </a>
      <div className="app-intro">
        <AppIcon app={app} />
        <div className="overline">
          {app.platform} · {app.version}
        </div>
      </div>
      <h1>{app.name}</h1>
      <p className="lead">{appNotes[app.id]}</p>
      <div className="detail-columns">
        <div>
          <Downloads
            files={[
              {
                name: "macOS · Apple Silicon",
                file: app.mirrors.cloudFileName || app.mirrors.serverFileName,
                meta: app.mirrors.sizeLabel,
              },
            ]}
          />
          <p className="detail-links">
            <a className="text-link" href={"./docs/mac/" + app.id + "/"}>
              Документация
            </a>
            {app.mirrors.githubRepoUrl && (
              <a className="text-link" href={app.mirrors.githubRepoUrl}>
                Исходный код
              </a>
            )}
          </p>
        </div>
        <div>
          <h2>Возможности</h2>
          <Specs rows={app.specs} />
        </div>
      </div>
      {app.screenshots?.length ? (
        <section>
          <h2>Интерфейс</h2>
          <div className="gallery">
            {app.screenshots.map((shot) => (
              <figure key={shot.src}>
                <img className="still" src={shot.src} alt={shot.caption} />
                <figcaption>{shot.caption}</figcaption>
              </figure>
            ))}
          </div>
        </section>
      ) : null}
    </article>
  );
}
export function Article({ note }: { note: PortUpdate }) {
  return (
    <article className="reading block">
      <a className="back" href="#updates">
        Журнал разработки
      </a>
      <p className="overline">{formatDate(note.date)}</p>
      <h1>{noteTitles[note.slug]}</h1>
      <p className="lead">{note.intro}</p>
      <img
        className="still"
        alt={stories[note.game].name}
        src={note.heroImage}
      />
      {note.sections.map((s) => (
        <section key={s.heading}>
          <h2>{s.heading}</h2>
          <p>{s.body}</p>
        </section>
      ))}
      {note.changelog && (
        <details>
          <summary>Изменения в сборке</summary>
          <ul>
            {note.changelog.map((c) => (
              <li key={c}>{c}</li>
            ))}
          </ul>
        </details>
      )}
      <a className="text-link" href={"#games/" + note.game}>
        Страница порта
      </a>
    </article>
  );
}
export function LauncherPage() {
  const systems = [
    ["macOS", "arm64", ".dmg", "macos-arm64.dmg"],
    ["Windows", "x64", ".exe", "windows-x64.exe"],
    ["Linux", "x64", ".AppImage", "linux-x64.AppImage"],
  ];
  return (
    <article className="reading block">
      <div className="overline">
        <MonitorDown size={18} /> Nintendo Wii U
      </div>
      <h1>Parhelio Launcher</h1>
      <p className="lead">
        Выберите игру и формат пакета. Лаунчер скачает файлы и разложит их по
        папкам на SD-карте.
      </p>
      <a href="./launcher/" className="solid-link">
        Открыть локальный интерфейс
      </a>
      <h2>Опубликованная версия 1.1.0</h2>
      <Downloads
        files={systems.map(([name, arch, ext, suffix]) => ({
          name: name + " · " + arch,
          meta: ext,
          file: "Parhelio-Launcher-1.1.0-" + suffix,
        }))}
      />
      <a className="text-link" href="./docs/infrastructure/parhelio-launcher/">
        Инструкция по установке
      </a>
    </article>
  );
}
