import { useState } from "react";
import { ExternalLink, Play } from "lucide-react";
import type { GamePort } from "./data/catalog";
import { useI18n } from "./i18n";

type MediaSlot = "youtube" | "video" | number;

function extractYoutubeId(url?: string): string | null {
  if (!url) return null;
  const match = url.match(
    /(?:youtube\.com\/(?:watch\?.*?v=|embed\/)|youtu\.be\/)([A-Za-z0-9_-]{11})/,
  );
  return match ? match[1] : null;
}

export function GameMedia({ game }: { game: GamePort }) {
  const { t, portDetail } = useI18n();
  const shots = portDetail(game).gallery;
  const youtubeId = extractYoutubeId(game.youtubeUrl);
  const [active, setActive] = useState<MediaSlot>(() =>
    youtubeId ? "youtube" : 0,
  );
  const [playing, setPlaying] = useState(false);

  const shot = typeof active === "number" ? shots[active] : undefined;
  const isYoutube = active === "youtube" && Boolean(youtubeId);
  const posterSrc = shots[0]?.src;

  const caption = isYoutube
    ? t.gameplayYoutubeTitle
    : (shot?.caption ?? t.gameplayVideoCaption);

  return (
    <section className="port-gallery" aria-label={t.mediaSectionAria}>
      <h2>{t.inGameHeading}</h2>
      <figure>
        {isYoutube && youtubeId ? (
          playing ? (
            <iframe
              key={youtubeId}
              className="screen youtube-iframe"
              src={`https://www.youtube.com/embed/${youtubeId}?autoplay=1&rel=0&playsinline=1`}
              title={t.gameplayVideoAria(game.title)}
              allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
              referrerPolicy="strict-origin-when-cross-origin"
              allowFullScreen
            />
          ) : (
            <button
              type="button"
              className="screen youtube-stage"
              onClick={() => setPlaying(true)}
              aria-label={t.playYoutubeAria(game.title)}
            >
              {posterSrc && <img src={posterSrc} alt="" />}
              <span className="youtube-stage-scrim" aria-hidden="true" />
              <span className="youtube-stage-play" aria-hidden="true">
                <Play size={24} fill="currentColor" />
              </span>
              <span className="youtube-stage-pill" aria-hidden="true">
                {t.gameplayYoutubeTitle} · YouTube
              </span>
            </button>
          )
        ) : shot ? (
          <img className="screen" src={shot.src} alt={shot.caption} />
        ) : (
          <video
            className="screen"
            controls
            src={game.videoUrl}
            poster={posterSrc}
            preload="metadata"
            aria-label={t.gameplayVideoAria(game.title)}
          />
        )}
        <figcaption className="gallery-caption" aria-live="polite">
          <span>{caption}</span>
          {game.youtubeUrl && (
            <a
              className="gallery-yt-link"
              href={game.youtubeUrl}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t.openOnYoutube}
              <ExternalLink size={13} aria-hidden="true" />
            </a>
          )}
        </figcaption>
      </figure>
      <div className="filmstrip" role="group" aria-label={t.selectFrameAria}>
        {youtubeId && (
          <button
            type="button"
            className="filmstrip-video"
            onClick={() => {
              setActive("youtube");
              setPlaying(true);
            }}
            aria-pressed={isYoutube}
            aria-label={t.playYoutubeAria(game.title)}
          >
            {posterSrc && <img src={posterSrc} alt="" loading="lazy" />}
            <span className="filmstrip-play" aria-hidden="true">
              <Play size={13} fill="currentColor" />
            </span>
          </button>
        )}
        {shots.map((image, i) => (
          <button
            key={image.src}
            type="button"
            onClick={() => {
              setActive(i);
              setPlaying(false);
            }}
            aria-label={image.caption}
            aria-pressed={active === i}
          >
            <img src={image.src} alt="" loading="lazy" />
          </button>
        ))}
        {!youtubeId && game.videoUrl && (
          <button
            type="button"
            onClick={() => {
              setActive("video");
              setPlaying(false);
            }}
            aria-pressed={active === "video"}
            aria-label={t.showVideoAria}
          >
            <Play size={15} />
            {t.videoLabel}
          </button>
        )}
      </div>
    </section>
  );
}
