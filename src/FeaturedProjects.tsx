import { useEffect, useRef, useState, type CSSProperties } from "react";
import { AppWindowMac, Gamepad2 } from "lucide-react";
import { ASIWIN_PRESENTATION } from "./data/asiwin-page";
import { useI18n } from "./i18n";

const topics = ["Wii U", "Mac", "AsiWin"] as const;
const ports = ["minecraft", "buckshot", "slime"] as const;
const apps = ["epidaurus", "kraken"] as const;
// Alternate topics each turn, advancing both collections independently.
const rotation = Array.from(
  { length: ports.length * apps.length },
  (_, round) => [
    ports[round % ports.length],
    apps[round % apps.length],
    "asiwin" as const,
  ],
).flat();
const motionPreference = "(prefers-reduced-motion: reduce)";
const intervalMs = 14_000;
const artwork = new URL("./assets/asiwin/insider-blue.webp", import.meta.url)
  .href;
const asiwinMark = new URL("./assets/asiwin/asiwin-icon.svg", import.meta.url)
  .href;

export function FeaturedProjects() {
  const { t, locale, portNote, appNote } = useI18n();
  const asiwin = ASIWIN_PRESENTATION[locale];
  const [index, setIndex] = useState(0);
  const [allowMotion, setAllowMotion] = useState(
    () => !window.matchMedia(motionPreference).matches,
  );
  const [keyboardFocus, setKeyboardFocus] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [visible, setVisible] = useState(!document.hidden);
  const [onScreen, setOnScreen] = useState(false);
  const region = useRef<HTMLElement>(null);

  useEffect(() => {
    const preference = window.matchMedia(motionPreference);
    const respectMotion = () => setAllowMotion(!preference.matches);
    const syncVisibility = () => setVisible(!document.hidden);
    const observer = new IntersectionObserver(([entry]) =>
      setOnScreen(entry.isIntersecting),
    );
    observer.observe(region.current!);
    document.addEventListener("visibilitychange", syncVisibility);
    preference.addEventListener("change", respectMotion);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", syncVisibility);
      preference.removeEventListener("change", respectMotion);
    };
  }, []);

  const rotating = allowMotion && !hovered && !keyboardFocus && visible && onScreen;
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
    epidaurus: app("epidaurus", "Epidaurus", "epidaurus-icon.png"),
    kraken: app("kraken", "Kraken", "kraken-disk-map.png"),
    asiwin: {
      title: "AsiWin",
      subtitle: "",
      note: asiwin.title,
      label: "Apple Silicon",
      action: asiwin.project,
      href: "#asiwin",
      image: artwork,
    },
  };
  const id = rotation[index];
  const project = projects[id];
  const nextImage = projects[rotation[(index + 1) % rotation.length]].image;
  useEffect(() => {
    if (allowMotion && onScreen && visible) {
      const preload = new Image();
      preload.src = nextImage;
    }
  }, [nextImage, allowMotion, onScreen, visible]);

  const topic = index % topics.length;
  return (
    <section
      className="feature"
      ref={region}
      aria-label={t.featuredProjects}
      onPointerEnter={(event) => setHovered(event.pointerType === "mouse")}
      onPointerLeave={() => setHovered(false)}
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
            inert={key !== id}
            data-active={key === id}
          >
            <div className="overline">
              {item.href.startsWith("#games/") ? (
                <Gamepad2 size={18} />
              ) : key === "asiwin" ? (
                <img src={asiwinMark} width={18} height={18} alt="" />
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
          fetchPriority={id === "minecraft" ? "high" : "auto"}
        />
      </div>
      <span className="feature-announcement" role="status">
        {!rotating &&
          [project.title, project.subtitle].filter(Boolean).join(" ")}
      </span>
    </section>
  );
}
