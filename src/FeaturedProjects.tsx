import { useEffect, useRef, useState, type CSSProperties } from "react";
import { Gamepad2 } from "lucide-react";
import { useI18n } from "./i18n";

const ports = ["buckshot", "minecraft", "slime", "acnh"] as const;
const intervalMs = 14_000;

export function FeaturedProjects() {
  const { t, portNote } = useI18n();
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
      () => setIndex((i) => (i + 1) % ports.length),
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
  const projects = {
    buckshot: port("buckshot", "Buckshot", "Roulette"),
    minecraft: port("minecraft", "Minecraft", "Wii U Edition"),
    slime: port("slime", "Slime", "Rancher"),
    acnh: {
      ...port("acnh", "Animal Crossing", "New Horizons"),
      image: "./media/art/acnh-cover.webp",
    },
  };
  const id = ports[index];
  const project = projects[id];
  const nextImage = projects[ports[(index + 1) % ports.length]].image;
  useEffect(() => {
    if (onScreen && visible) {
      const preload = new Image();
      preload.src = nextImage;
    }
  }, [nextImage, onScreen, visible]);

  return (
    <section
      className="feature"
      ref={region}
      aria-label={t.featuredProjects}
      onFocus={(event) => {
        setKeyboardFocus(event.target.matches(":focus-visible"));
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget))
          setKeyboardFocus(false);
      }}
    >
      <div className="feature-panels">
        {ports.map((key) => {
          const item = projects[key];
          return (
            <div
              className="feature-copy"
              key={key}
              data-project={key}
              inert={key !== id}
              data-active={key === id}
            >
              <div className="overline">
                <Gamepad2 size={18} />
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
          );
        })}
        <div
          className="feature-dots"
          role="group"
          aria-label={t.featuredProjects}
          style={{ "--active-topic": index } as CSSProperties}
        >
          {ports.map((key, i) => {
            const name = [projects[key].title, projects[key].subtitle]
              .filter(Boolean)
              .join(" ");
            return (
              <button
                type="button"
                key={key}
                title={name}
                aria-label={name}
                aria-pressed={i === index}
                onClick={() => setIndex(i)}
              />
            );
          })}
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
