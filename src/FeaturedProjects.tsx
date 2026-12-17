import { useEffect, useRef, useState, type CSSProperties } from "react";
import { AppWindowMac, Gamepad2 } from "lucide-react";
import { ASIWIN_PRESENTATION } from "./data/asiwin-page";
import { useI18n } from "./i18n";

const asiwinIcon = new URL(
  "./assets/asiwin/asiwin-icon.svg",
  import.meta.url,
).href;
const asiwinArt = new URL(
  "./assets/asiwin/insider-blue.webp",
  import.meta.url,
).href;

const topics = ["Wii U", "Mac", "AsiWin"] as const;
const ports = ["buckshot", "minecraft", "slime", "acnh"] as const;
const apps = ["epidaurus", "kraken"] as const;
const rounds = ports.length;
// Alternate topics each turn, advancing each collection independently.
const rotation = Array.from(
  { length: rounds },
  (_, round) =>
    [
      ports[round % ports.length],
      apps[round % apps.length],
      "asiwin",
    ] as const,
).flat();
const intervalMs = 14_000;

export function FeaturedProjects() {
  const { locale, t, portNote, appNote } = useI18n();
  const asiwin = ASIWIN_PRESENTATION[locale];
  const [index, setIndex] = useState(0);
  const [keyboardFocus, setKeyboardFocus] = useState(false);
  const [visible, setVisible] = useState(!document.hidden);
  const [onScreen, setOnScreen] = useState(true);
  const region = useRef<HTMLElement>(null);

  useEffect(() => {
    const syncVisibility = () => setVisible(!document.hidden);
    const observer = new IntersectionObserver(
      ([entry]) => setOnScreen(entry.isIntersecting),
      { threshold: 0.05 },
    );
    if (region.current) observer.observe(region.current);
    document.addEventListener("visibilitychange", syncVisibility);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", syncVisibility);
    };
  }, []);

  const rotating = !keyboardFocus && visible && onScreen;
  useEffect(() => {
    if (!rotating) return;
    const timer = window.setTimeout(
      () => setIndex((i) => (i + 1) % rotation.length),
      intervalMs,
    );
    return () => window.clearTimeout(timer);
  }, [rotating, index]);

  const port = (
    slug: (typeof ports)[number],
    title: string,
    subtitle = "",
  ) => ({
    title,
    subtitle,
    note: portNote(slug),
    label: "Nintendo Wii U",
    action: t.featuredAction,
    href: "#games/" + slug,
    image: "./media/art/" + slug + "-scene.webp",
  });
  const app = (id: (typeof apps)[number], title: string, image: string) => ({
    title,
    subtitle: "",
    note: appNote(id),
    label: t.navApps,
    action: t.featuredAppAction,
    href: "#apps/" + id,
    image: "./media/apps/" + image,
  });
  const projects = {
    minecraft: port("minecraft", "Minecraft", "Wii U Edition"),
    buckshot: port("buckshot", "Buckshot", "Roulette"),
    slime: port("slime", "Slime", "Rancher"),
    acnh: { ...port("acnh", "Animal Crossing", "New Horizons"), image: "./media/art/acnh-cover.webp" },
    epidaurus: app("epidaurus", "Epidaurus", "epidaurus-icon.png"),
    kraken: app("kraken", "Kraken", "kraken-disk-map.png"),
    asiwin: {
      title: "AsiWin",
      subtitle: "",
      note: asiwin.homeLead,
      label: asiwin.title,
      action: asiwin.project,
      href: "#asiwin",
      image: asiwinArt,
    },
  };
  const id = rotation[index];
  const project = projects[id];
  const nextImage = projects[rotation[(index + 1) % rotation.length]].image;
  useEffect(() => {
    if (onScreen && visible) {
      const preload = new Image();
      preload.src = nextImage;
    }
  }, [nextImage, onScreen, visible]);

  const topic = index % topics.length;
  return (
    <section
      className="feature"
      ref={region}
      aria-label={t.featuredProjects}
      onFocus={(event) => {
        setKeyboardFocus(event.target.matches(":focus-visible"));
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setKeyboardFocus(false);
      }}
    >
      <div className="feature-panels">
        {Object.entries(projects).map(([key, item]) => (
          <div
            className="feature-copy"
            key={key}
            data-project={key}
            inert={key !== id}
            data-active={key === id}
          >
            <div className="overline">
              {item.href.startsWith("#games/") ? (
                <Gamepad2 size={18} />
              ) : item.href === "#asiwin" ? (
                <img src={asiwinIcon} width={18} height={18} alt="" />
              ) : (
                <AppWindowMac size={18} />
              )}
              {item.label}
            </div>
            <h1>
              {item.title}
              {item.subtitle && <span> {item.subtitle}</span>}
            </h1>
            <p>{item.note}</p>
            <a className="feature-link" href={item.href}>
              {item.action}
            </a>
          </div>
        ))}
        <div
          className="feature-dots"
          role="group"
          aria-label={t.navAria}
          style={{ "--active-topic": topic } as CSSProperties}
        >
          {topics.map((name, i) => (
            <button
              type="button"
              key={name}
              title={name}
              aria-label={name}
              aria-pressed={i === topic}
              onClick={() => {
                const offset = (i - topic + topics.length) % topics.length;
                setIndex((index + offset) % rotation.length);
              }}
            />
          ))}
        </div>
      </div>
      <div className={"feature-media feature-media-" + id}>
        <img
          key={id}
          className="feature-scene"
          src={project.image}
          alt={id === "minecraft" ? t.featuredSceneAlt : ""}
          fetchPriority={id === "buckshot" ? "high" : "auto"}
        />
      </div>
      <span className="feature-announcement" role="status">
        {!rotating &&
          [project.title, project.subtitle].filter(Boolean).join(" ")}
      </span>
    </section>
  );
}
