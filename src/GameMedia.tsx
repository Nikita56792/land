import { useState } from "react";
import { ExternalLink, Play } from "lucide-react";
import type { GamePort } from "./data/catalog";
import { useI18n } from "./i18n";

export function GameMedia({ game }: { game: GamePort }) {
  const { t, portDetail } = useI18n();
  const shots = portDetail(game).gallery;
  const [active, select] = useState(0);
  const shot = shots[active];
  return (
    <section className="port-gallery" aria-label={t.mediaSectionAria}>
      <h2>{t.inGameHeading}</h2>
      <figure>
        {shot ? (
          <img className="screen" src={shot.src} alt={shot.caption} />
        ) : (
          <video
            className="screen"
            controls
            src={game.videoUrl}
            poster={shots[0]?.src}
            preload="metadata"
            aria-label={t.gameplayVideoAria(game.title)}
          />
        )}
        <figcaption aria-live="polite">
          {shot?.caption ?? t.gameplayVideoCaption}
        </figcaption>
      </figure>
      <div className="filmstrip" role="group" aria-label={t.selectFrameAria}>
        {shots.map((image, i) => (
          <button
            key={image.src}
            type="button"
            onClick={() => select(i)}
            aria-label={image.caption}
            aria-pressed={i === active}
          >
            <img src={image.src} alt="" loading="lazy" />
          </button>
        ))}
        {game.videoUrl && (
          <button
            type="button"
            onClick={() => select(shots.length)}
            aria-pressed={!shot}
            aria-label={t.showVideoAria}
          >
            <Play size={15} />
            {t.videoLabel}
          </button>
        )}
      </div>
      {game.youtubeUrl && (
        <a
          className="youtube-gameplay"
          href={game.youtubeUrl}
          target="_blank"
          rel="noopener noreferrer"
        >
          <span className="youtube-gameplay-badge" aria-hidden="true">
            <Play size={15} fill="currentColor" />
          </span>
          <span className="youtube-gameplay-copy">
            <strong>{t.gameplayYoutubeTitle}</strong>
            <small>{t.gameplayYoutubeSubtitle}</small>
          </span>
          <ExternalLink
            className="youtube-gameplay-ext"
            size={16}
            aria-hidden="true"
          />
        </a>
      )}
    </section>
  );
}
