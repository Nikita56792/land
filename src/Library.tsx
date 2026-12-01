import { useState } from "react";
import { Gamepad2, UsersRound, Disc3, Layers3 } from "lucide-react";
import { MAC_APPS, WIIU_PORTS, type MacApp } from "./data/catalog";
import { updates } from "./data/editorial";
import { useI18n } from "./i18n";

export function FeaturedPort() {
  const { t, portNote } = useI18n();
  return (
    <section className="feature">
      <div className="feature-copy">
        <div className="overline">
          <Gamepad2 size={18} /> Nintendo Wii U
        </div>
        <h1>
          Minecraft<span>Wii U Edition</span>
        </h1>
        <p>{portNote("minecraft")}</p>
        <a className="feature-link" href="#games/minecraft">
          {t.featuredAction}
        </a>
      </div>
      <img
        className="feature-scene"
        src="./media/art/minecraft-scene.webp"
        alt={t.featuredSceneAlt}
        fetchPriority="high"
      />
    </section>
  );
}

export function GameLibrary({ standalone = false }: { standalone?: boolean }) {
  const { t, portNote } = useI18n();
  const [filter, setFilter] = useState<number>(0);
  const Heading = standalone ? "h1" : "h2";
  const filters = [t.filterAll, t.filterAvailable, t.filterWip];
  const visible = WIIU_PORTS.filter(
    (g) => filter === 0 || (filter === 2) === (g.statusTone === "wip"),
  );
  return (
    <section className="library block">
      <div className="section-head">
        <Heading>{t.portsHeading}</Heading>
        <div className="tabs" role="group" aria-label={t.portStatusAria}>
          {filters.map((f, i) => (
            <button
              key={i}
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
                {game.statusTone === "wip" ? t.statusWip : t.statusAvailable}
              </span>
              <span className="mono">{game.mirrors.releaseTag}</span>
            </div>
            <h3>{game.title}</h3>
            <p>{portNote(game.slug)}</p>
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
      <Layers3 />
    </span>
  );
}

export function MacLibrary({ standalone = false }: { standalone?: boolean }) {
  const { t, appNote } = useI18n();
  const Heading = standalone ? "h1" : "h2";
  return (
    <section className="block">
      <div className="section-head">
        <Heading>{t.appsHeading}</Heading>
      </div>
      <div className="app-list">
        {MAC_APPS.map((app) => (
          <a className="app-row" key={app.id} href={"#apps/" + app.id}>
            <AppIcon app={app} />
            <div>
              <h3>{app.name}</h3>
              <p>{appNote(app.id)}</p>
            </div>
            <span className="mono">{app.version}</span>
          </a>
        ))}
      </div>
    </section>
  );
}

export function Journal({ standalone = false }: { standalone?: boolean }) {
  const { t, formatDate, articleTitle } = useI18n();
  const Heading = standalone ? "h1" : "h2";
  return (
    <section className="block">
      <div className="section-head">
        <Heading>{t.journalHeading}</Heading>
        {!standalone && (
          <a className="text-link" href="#updates">
            {t.allEntries}
          </a>
        )}
      </div>
      <div className="notes">
        {(standalone ? updates : updates.slice(0, 3)).map((note) => (
          <a href={"#updates/" + note.slug} key={note.slug}>
            <img loading="lazy" alt="" src={note.heroImage} />
            <div>
              <time dateTime={note.date}>{formatDate(note.date)}</time>
              <h3>{articleTitle(note.slug)}</h3>
            </div>
          </a>
        ))}
      </div>
    </section>
  );
}

export function GameFacts({
  players,
  genre,
}: {
  players: string;
  genre: string;
}) {
  return (
    <div className="facts">
      <span>
        <UsersRound size={16} />
        {players}
      </span>
      <span>
        <Disc3 size={16} />
        {genre}
      </span>
    </div>
  );
}
