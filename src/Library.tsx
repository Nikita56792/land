import { useState } from "react";
import { Gamepad2, UsersRound, Disc3, Layers3, Eye } from "lucide-react";
import { MAC_APPS, WIIU_PORTS, type MacApp } from "./data/catalog";
import { stories, updates, formatDate } from "./data/editorial";
import { appNotes, portNotes, noteTitles } from "./data/copy";

export function FeaturedPort() {
  return (
    <section className="feature">
      <div className="feature-copy">
        <div className="overline">
          <Gamepad2 size={18} /> Nintendo Wii U
        </div>
        <h1>
          Minecraft<span>Wii U Edition</span>
        </h1>
        <p>{portNotes.minecraft}</p>
        <a className="feature-link" href="#games/minecraft">
          Открыть страницу порта
        </a>
      </div>
      <img
        className="feature-scene"
        src="./media/art/minecraft-scene.webp"
        alt="Игроки Minecraft на берегу реки между лесом и горами"
        fetchPriority="high"
      />
    </section>
  );
}

const filters = ["Все", "Доступны", "В разработке"] as const;
export function GameLibrary({ standalone = false }: { standalone?: boolean }) {
  const [filter, setFilter] = useState<number>(0);
  const Heading = standalone ? "h1" : "h2";
  const visible = WIIU_PORTS.filter(
    (g) => filter === 0 || (filter === 2) === (g.statusTone === "wip"),
  );
  return (
    <section className="library block">
      <div className="section-head">
        <Heading>Каталог портов</Heading>
        <div className="tabs" role="group" aria-label="Статус порта">
          {filters.map((f, i) => (
            <button
              key={f}
              aria-pressed={filter === i}
              onClick={() => setFilter(i)}
            >
              {f}
            </button>
          ))}
        </div>
      </div>
      <div className="games-grid">
        {visible.map((game) => (
          <a className="game" href={"#games/" + game.slug} key={game.slug}>
            <div className="cover">
              <img src={"./media/art/" + game.slug + "-cover.webp"} alt="" />
            </div>
            <div className="card-meta">
              <span
                className={"status " + (game.statusTone === "wip" ? "wip" : "")}
              >
                {game.statusTone === "wip" ? "В разработке" : "Доступен"}
              </span>
              <span className="mono">{game.mirrors.releaseTag}</span>
            </div>
            <h3>{game.title}</h3>
            <p>{portNotes[game.slug]}</p>
          </a>
        ))}
      </div>
    </section>
  );
}

export function AppIcon({ app }: { app: MacApp }) {
  return app.iconUrl ? (
    <img className="app-icon" src={app.iconUrl} alt="" />
  ) : (
    <span className={"app-icon icon-" + app.id}>
      {app.id === "kraken" ? <Layers3 /> : <Eye />}
    </span>
  );
}
export function MacLibrary({ standalone = false }: { standalone?: boolean }) {
  const Heading = standalone ? "h1" : "h2";
  return (
    <section className="block">
      <div className="section-head">
        <Heading>Приложения для Mac</Heading>
      </div>
      <div className="app-list">
        {MAC_APPS.map((app) => (
          <a className="app-row" key={app.id} href={"#apps/" + app.id}>
            <AppIcon app={app} />
            <div>
              <h3>{app.name}</h3>
              <p>{appNotes[app.id]}</p>
            </div>
            <span className="mono">{app.version}</span>
          </a>
        ))}
      </div>
    </section>
  );
}
export function Journal({ standalone = false }: { standalone?: boolean }) {
  const Heading = standalone ? "h1" : "h2";
  return (
    <section className="block">
      <div className="section-head">
        <Heading>Журнал разработки</Heading>
        {!standalone && (
          <a className="text-link" href="#updates">
            Все записи
          </a>
        )}
      </div>
      <div className="notes">
        {(standalone ? updates : updates.slice(0, 3)).map((note) => (
          <a href={"#updates/" + note.slug} key={note.slug}>
            <img loading="lazy" alt="" src={note.heroImage} />
            <div>
              <time dateTime={note.date}>{formatDate(note.date)}</time>
              <h3>{noteTitles[note.slug]}</h3>
            </div>
          </a>
        ))}
      </div>
    </section>
  );
}

export function GameFacts({ slug }: { slug: string }) {
  const story = stories[slug];
  return (
    <div className="facts">
      <span>
        <UsersRound size={16} />
        {story.players}
      </span>
      <span>
        <Disc3 size={16} />
        {story.genre}
      </span>
    </div>
  );
}
