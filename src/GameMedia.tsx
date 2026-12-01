import { useState } from "react";
import { Play } from "lucide-react";
import type { GamePort } from "./data/catalog";
import { stories } from "./data/editorial";

export function GameMedia({ game }: { game: GamePort }) {
  const shots = stories[game.slug].gallery;
  const [active, select] = useState(0);
  const shot = shots[active];
  return (
    <section className="port-gallery" aria-label="Снимки и видео">
      <h2>В игре</h2>
      <figure>
        {shot ? (
          <img className="screen" src={shot.src} alt={shot.caption} />
        ) : (
          <video
            className="screen"
            controls
            src={game.videoUrl}
            poster={shots[0].src}
            preload="metadata"
            aria-label={"Игровой процесс " + game.title}
          />
        )}
        <figcaption aria-live="polite">
          {shot?.caption ?? "Видео игрового процесса"}
        </figcaption>
      </figure>
      <div className="filmstrip" role="group" aria-label="Выбрать кадр">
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
            aria-label="Показать видео"
          >
            <Play size={15} />
            Видео
          </button>
        )}
      </div>
    </section>
  );
}
