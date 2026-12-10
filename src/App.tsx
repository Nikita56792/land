import { SupportLinks } from "../shared/SupportLinks";
import { ContactEmail } from "../shared/ContactEmail";
import { useEffect, useRef, useState } from "react";
import { BookOpen, AppWindowMac } from "lucide-react";
import { MAC_APPS, WIIU_PORTS, STUDIO_INFO } from "./data/catalog";
import { updates } from "./data/editorial";
import { FeaturedProjects } from "./FeaturedProjects";
import { GameLibrary, MacLibrary, Journal } from "./Library";
import { PortDetail, MacDetail, Article, LauncherPage } from "./Details";
import { AsiWinHomeBanner, AsiWinPage, asiwinIcon } from "./AsiWinPage";
import { ASIWIN_PRESENTATION } from "./data/asiwin-page";
import { LOCALE_OPTIONS, useI18n, type Locale } from "./i18n";

const defaultRoute = () =>
  location.hostname === "asiwin.parhelio.ru" ? "asiwin" : "home";
const route = () =>
  location.hash.slice(1).replace(/^\/+|\/+$/g, "") || defaultRoute();

export default function App() {
  const { locale, setLocale, t, articleTitle } = useI18n();
  const [path, setPath] = useState(route);
  const main = useRef<HTMLElement>(null);
  const [section, id] = path.split("/");
  const game = WIIU_PORTS.find((g) => g.slug === id);
  const app = MAC_APPS.find((a) => a.id === id);
  const note = updates.find((n) => n.slug === id);

  const sections: readonly [string, string][] = [
    ["games", t.navGames],
    ["apps", t.navApps],
    ["asiwin", "AsiWin"],
    ["updates", t.navUpdates],
  ];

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
        <FeaturedProjects />
        <MacLibrary />
        <div className="asiwin-entry">
          <AsiWinHomeBanner />
        </div>
        <GameLibrary />
        <Journal />
      </>
    );
    title = t.titleHome;
  } else if (path === "games") {
    content = <GameLibrary standalone />;
    title = t.titleGames;
  } else if (path === "apps") {
    content = <MacLibrary standalone />;
    title = t.titleApps;
  } else if (path === "asiwin") {
    content = <AsiWinPage />;
    title = ASIWIN_PRESENTATION[locale].title;
  } else if (path === "updates") {
    content = <Journal standalone />;
    title = t.titleUpdates;
  } else if (path === "launcher") {
    content = <LauncherPage />;
    title = t.titleLauncher;
  } else if (game && path === "games/" + id) {
    content = <PortDetail game={game} />;
    title = game.title;
  } else if (app && path === "apps/" + id) {
    content = <MacDetail app={app} />;
    title = app.name;
  } else if (note && path === "updates/" + id) {
    content = <Article note={note} />;
    title = articleTitle(note.slug);
  } else {
    content = (
      <section className="block">
        <h1>{t.notFoundTitle}</h1>
        <a className="text-link" href="#home">
          {t.backHome}
        </a>
      </section>
    );
    title = t.notFoundTitle;
  }

  useEffect(() => {
    document.title = title + " — Parhelio";
    const favicon = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
    if (favicon) favicon.href = path === "asiwin" ? asiwinIcon : "./mark.svg";
  }, [path, title]);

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
        {t.skipToContent}
      </a>
      <header className="mast">
        <div className="wrap bar">
          <a href="#home" className="brand">
            <img src="./mark.svg" alt="" />
            Parhelio
          </a>
          <nav aria-label={t.navAria}>
            {sections.map(([key, label]) => (
              <a
                key={key}
                href={"#" + key}
                aria-current={section === key ? "page" : undefined}
              >
                {label}
              </a>
            ))}
          </nav>
          <a href="./docs/" className="doc-link" aria-label={t.docs}>
            <BookOpen size={17} />
            <span>{t.docs}</span>
          </a>
          <select
            className="lang-select"
            aria-label={t.languageLabel}
            value={locale}
            onChange={(e) => setLocale(e.target.value as Locale)}
          >
            {LOCALE_OPTIONS.map((opt) => (
              <option key={opt.code} value={opt.code} lang={opt.code}>
                {opt.shortLabel}
              </option>
            ))}
          </select>
          <a className="launcher-link" href="#launcher">
            <AppWindowMac size={16} />
            {t.launcher}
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
          <SupportLinks label={t.supportLabel} />
          <ContactEmail
            email={STUDIO_INFO.contactEmail}
            copiedLabel={t.emailCopied}
            openMailLabel={t.openInMail}
            mailAppLabel={t.mailAppLabel}
          />
          <a href={STUDIO_INFO.githubProfileUrl}>GitHub</a>
        </div>
      </footer>
    </>
  );
}
