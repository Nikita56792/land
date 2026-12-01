import { SupportLinks } from "../shared/SupportLinks";
import { useEffect, useRef, useState } from "react";
import { BookOpen, AppWindowMac } from "lucide-react";
import { MAC_APPS, WIIU_PORTS, STUDIO_INFO } from "./data/catalog";
import { updates } from "./data/editorial";
import { noteTitles } from "./data/copy";
import { FeaturedPort, GameLibrary, MacLibrary, Journal } from "./Library";
import { PortDetail, MacDetail, Article, LauncherPage } from "./Details";

const route = () => location.hash.slice(1).replace(/^\/+|\/+$/g, "") || "home";
const sections = [
  ["games", "Порты Wii U"],
  ["apps", "Приложения Mac"],
  ["updates", "Журнал"],
];
export default function App() {
  const [path, setPath] = useState(route);
  const main = useRef<HTMLElement>(null);
  const [section, id] = path.split("/");
  const game = WIIU_PORTS.find((g) => g.slug === id);
  const app = MAC_APPS.find((a) => a.id === id);
  const note = updates.find((n) => n.slug === id);
  useEffect(() => {
    const change = () => {
      setPath(route());
      window.scrollTo(0, 0);
      main.current?.focus({ preventScroll: true });
    };
    window.addEventListener("hashchange", change);
    return () => window.removeEventListener("hashchange", change);
  }, []);
  let content, title;
  if (path === "home") {
    content = (
      <>
        <FeaturedPort />
        <GameLibrary />
        <MacLibrary />
        <Journal />
      </>
    );
    title = "Порты для Wii U и приложения для Mac";
  } else if (path === "games") {
    content = <GameLibrary standalone />;
    title = "Каталог портов";
  } else if (path === "apps") {
    content = <MacLibrary standalone />;
    title = "Приложения для Mac";
  } else if (path === "updates") {
    content = <Journal standalone />;
    title = "Журнал разработки";
  } else if (path === "launcher") {
    content = <LauncherPage />;
    title = "Лаунчер";
  } else if (game && path === "games/" + id) {
    content = <PortDetail game={game} />;
    title = game.title;
  } else if (app && path === "apps/" + id) {
    content = <MacDetail app={app} />;
    title = app.name;
  } else if (note && path === "updates/" + id) {
    content = <Article note={note} />;
    title = noteTitles[note.slug];
  } else {
    content = (
      <section className="block">
        <h1>Страница не найдена</h1>
        <a className="text-link" href="#home">
          На главную
        </a>
      </section>
    );
    title = "Страница не найдена";
  }
  useEffect(() => {
    document.title = title + " — Parhelio";
  }, [title]);
  return (
    <>
      <a
        href="#content"
        className="skip"
        onClick={(e) => {
          e.preventDefault();
          main.current?.focus();
        }}
      >
        К содержимому
      </a>
      <header className="mast">
        <div className="wrap bar">
          <a href="#home" className="brand">
            <img src="./mark.svg" alt="" />
            Parhelio
          </a>
          <nav aria-label="Разделы">
            {sections.map(([key, label]) => (
              <a
                key={key}
                href={"#" + key}
                aria-current={
                  section === key || (key === "games" && path === "home")
                    ? "page"
                    : undefined
                }
              >
                {label}
              </a>
            ))}
          </nav>
          <a href="./docs/" className="doc-link" aria-label="Документация">
            <BookOpen size={17} />
            <span>Документация</span>
          </a>
          <a className="launcher-link" href="#launcher">
            <AppWindowMac size={16} />
            Лаунчер
          </a>
        </div>
      </header>
      <main className="wrap" tabIndex={-1} ref={main} key={path} id="content">
        {content}
      </main>
      <footer>
        <div className="wrap foot">
          <a className="brand" href="#home">
            <img src="./mark.svg" alt="" />
            Parhelio
          </a>
          <SupportLinks />
          <a href={"mailto:" + STUDIO_INFO.contactEmail}>
            {STUDIO_INFO.contactEmail}
          </a>
          <a href={STUDIO_INFO.githubProfileUrl}>GitHub</a>
          <a href="./old/">Старая версия</a>
        </div>
      </footer>
    </>
  );
}
