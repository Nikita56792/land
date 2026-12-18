import { GameMedia } from "./GameMedia";
import {
  Download,
  MonitorDown,
  Maximize2,
  X,
  BookOpen,
  Code2,
  Monitor,
  Gamepad2,
} from "lucide-react";
import {
  BUILDERS_REPO_URL,
  LAUNCHER_REPO_URL,
  LAUNCHER_VERSION,
  WIIU_PORTS,
  makeDesktopArtifacts,
  type MacApp,
  type GamePort,
} from "./data/catalog";
import { type PortUpdate, stories } from "./data/editorial";
import {
  useEffect,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from "react";
import {
  cachedReleaseUrl,
  defaultReleaseUrl,
  resolveReleaseUrl,
} from "./lib/mirrors";
import { AppIcon, GameFacts } from "./Library";
import { useI18n } from "./i18n";

type FileEntry = { name: string; meta: string; file: string; subtitle?: string };
function DownloadFile({ item }: { item: FileEntry }) {
  const { t, formatSize } = useI18n();
  const [href, setHref] = useState(
    () => cachedReleaseUrl(item.file) || defaultReleaseUrl(item.file),
  );
  const [unavailable, setUnavailable] = useState(false);
  useEffect(() => {
    let mounted = true;
    void resolveReleaseUrl(item.file).then((url) => {
      if (mounted && url) setHref(url);
    });
    return () => {
      mounted = false;
    };
  }, [item.file]);

  async function download(event: MouseEvent<HTMLAnchorElement>) {
    if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey)
      return;
    if (cachedReleaseUrl(item.file) === href) return;
    event.preventDefault();
    const route = location.href;
    const url = await resolveReleaseUrl(item.file);
    if (location.href !== route) return;
    setUnavailable(!url);
    if (url) {
      setHref(url);
      location.assign(url);
    }
  }

  return (
    <>
      <a className="file" href={href} download={item.file} onClick={download}>
        <Download size={19} />
        <div>
          <strong>{item.name}</strong>
          {item.subtitle && <small>{item.subtitle}</small>}
        </div>
        <span className="mono">{formatSize(item.meta)}</span>
      </a>
      {unavailable && <p role="status">{t.fileUnavailable}</p>}
    </>
  );
}

function Downloads({
  files,
  heading,
  description,
  action,
}: {
  files: FileEntry[];
  heading?: string;
  description?: string;
  action?: ReactNode;
}) {
  const { t } = useI18n();
  return (
    <section className="file-box">
      <div className="section-head">
        <h2>{heading ?? t.filesHeading}</h2>
        {action}
      </div>
      {description && <p className="release-note">{description}</p>}
      {files.map((item) => (
        <DownloadFile key={item.file} item={item} />
      ))}
    </section>
  );
}

function Specs({ rows }: { rows: { label: string; value: string }[] }) {
  return (
    <dl className="specs">
      {rows.map((row) => (
        <div key={row.label}>
          <dt>{row.label}</dt>
          <dd>{row.value}</dd>
        </div>
      ))}
    </dl>
  );
}

const wikiGame: Record<string, string> = {
  minecraft: "minecraft",
  buckshot: "buckshot-roulette",
  slime: "slime-rancher",
  acnh: "animal-crossing",
  subnautica: "subnautica",
};

export function PortDetail({ game }: { game: GamePort }) {
  const { t, docsUrl, portDetail } = useI18n();
  const detail = portDetail(game);
  const builderDownloads = game.mirrors.builderPackages || [];
  const isAvailable = game.statusTone !== "wip";
  return (
    <article className={"detail port-page port-" + game.slug}>
      <a className="back" href="#games">
        {t.portsHeading}
      </a>
      <header className="port-cover">
        <img
          className="port-art"
          src={"./media/art/" + game.slug + "-cover.webp"}
          alt=""
          fetchPriority="high"
        />
        <div className="cover-copy">
          <div className="port-platform">
            <Gamepad2 size={18} /> Nintendo Wii U <span> / </span>
            {isAvailable ? t.statusAvailable : t.statusWip}
          </div>
          <h1>
            <img
              src={"./media/art/" + game.slug + "-logo.webp"}
              alt={game.title}
            />
          </h1>
          <p>{detail.note}</p>
        </div>
      </header>
      <div className="port-record">
        <GameFacts players={detail.players} genre={detail.genre} />
        <span className="record-version">
          {t.buildLabel} <b>{game.mirrors.releaseTag}</b>
        </span>
      </div>
      <div className="port-spread">
        <GameMedia key={game.slug} game={game} />
        <aside className="port-release">
          {builderDownloads.length ? (
            <Downloads
              heading={t.builderHeading}
              description={t.builderHint}
              files={builderDownloads.map((b) => ({
                name: b.label,
                meta: b.meta,
                file: b.fileName,
                subtitle: b.fileName,
              }))}
            />
          ) : (
            <div className="file-box">
              <h2>{t.portStatusHeading}</h2>
              <p>{t.portWipNotice}</p>
            </div>
          )}
          {detail.notice && <p className="release-note">{detail.notice}</p>}
          <div className="port-links">
            {game.mirrors.launcherHref && (
              <a className="text-link" href={game.mirrors.launcherHref}>
                <MonitorDown size={16} />
                {t.portLauncherLink}
              </a>
            )}
            {game.mirrors.builderRepoUrl && (
              <a
                className="text-link"
                href={game.mirrors.builderRepoUrl}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Code2 size={16} />
                {t.buildersRepoLink}
              </a>
            )}
            <a
              className="text-link"
              href={docsUrl("games/" + wikiGame[game.slug] + "/")}
            >
              <BookOpen size={16} />
              {t.portDocsLink}
            </a>
            {game.mirrors.githubRepoUrl && (
              <a
                className="text-link"
                href={game.mirrors.githubRepoUrl}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Code2 size={16} />
                {t.sourceCodeLink}
              </a>
            )}
            {game.mirrors.extraRepos?.map((repo) => (
              <a
                key={repo.url}
                className="text-link"
                href={repo.url}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Code2 size={16} />
                {repo.label}
              </a>
            ))}
          </div>
        </aside>
      </div>
      <section className="screen-roles">
        <h2>{t.dualScreenHeading}</h2>
        <div>
          <section>
            <h3>
              <Monitor size={21} />
              {t.tvHeading}
            </h3>
            <p>{detail.tvRole}</p>
          </section>
          <section>
            <h3>
              <Gamepad2 size={21} />
              {t.gamepadHeading}
            </h3>
            <p>{detail.gamepadRole}</p>
          </section>
        </div>
      </section>
      <div className="port-spread port-reference">
        <section>
          <h2>{t.aboutBuildHeading}</h2>
          <Specs rows={detail.telemetry} />
        </section>
        <section>
          <h2>{t.faqHeading}</h2>
          {detail.faq.map((item) => (
            <details key={item.q}>
              <summary>{item.q}</summary>
              <p>{item.a}</p>
            </details>
          ))}
        </section>
      </div>
      {detail.plan && (
        <div className="port-spread port-reference release-status">
          {detail.issues && (
            <section>
              <h2>{t.issuesHeading}</h2>
              <ul>{detail.issues.map((issue) => <li key={issue}>{issue}</li>)}</ul>
            </section>
          )}
          <section>
            <h2>{t.planHeading}</h2>
            <p>{detail.plan}</p>
          </section>
        </div>
      )}
      <p className="port-credit">
        {detail.developerCredit} · {t.portDisclaimer}
      </p>
    </article>
  );
}

function InterfaceGallery({ shots }: { shots: { src: string; caption: string }[] }) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const shot = selected === null ? undefined : shots[selected];

  return (
    <section className="interface-section">
      <h2>{t.interfaceHeading}</h2>
      <div className="interface-gallery">
        {shots.map((item, index) => (
          <button
            key={item.src}
            className="interface-shot"
            type="button"
            aria-haspopup="dialog"
            onClick={() => {
              setSelected(index);
              dialog.current?.showModal();
            }}
          >
            <span className="interface-preview">
              <img src={item.src} alt="" loading="lazy" />
            </span>
            <span className="interface-caption">
              {item.caption}
              <Maximize2 size={15} aria-hidden="true" />
            </span>
          </button>
        ))}
      </div>
      <dialog
        ref={dialog}
        className="interface-dialog"
        aria-label={shot?.caption ?? t.interfaceHeading}
        onClose={() => setSelected(null)}
        onClick={(event) => {
          if (event.target === event.currentTarget) dialog.current?.close();
        }}
      >
        {shot && (
          <figure>
            <div className="dialog-toolbar">
              <figcaption>{shot.caption}</figcaption>
              <button type="button" aria-label={t.closeLabel} onClick={() => dialog.current?.close()}>
                <X size={20} aria-hidden="true" />
              </button>
            </div>
            <img src={shot.src} alt={shot.caption} />
          </figure>
        )}
      </dialog>
    </section>
  );
}

export function MacDetail({ app }: { app: MacApp }) {
  const { t, docsUrl, appDetail } = useI18n();
  const detail = appDetail(app);
  const cover = app.id === "kraken" ? detail.screenshots[0] : undefined;
  const gallery = cover ? detail.screenshots.slice(1) : detail.screenshots;
  return (
    <article className="detail block">
      <a className="back" href="#apps">
        {t.appsHeading}
      </a>
      <header className={cover ? "app-overview" : undefined}>
        <div>
          <div className="app-intro">
            <AppIcon app={app} />
            <div className="overline">
              {app.platform} · {app.version}
            </div>
          </div>
          <h1>{app.name}</h1>
          <p className="lead">{detail.note}</p>
        </div>
        {cover && (
          <figure>
            <img className="still" src={cover.src} alt={cover.caption} />
            <figcaption>{cover.caption}</figcaption>
          </figure>
        )}
      </header>
      <div className="detail-columns">
        <div>
          <Downloads
            files={[
              {
                name: "macOS · Apple Silicon",
                file: app.mirrors.cloudFileName || app.mirrors.serverFileName,
                subtitle: app.mirrors.cloudFileName || app.mirrors.serverFileName,
                meta: app.mirrors.sizeLabel,
              },
            ]}
          />
          <p className="detail-links">
            <a className="text-link" href={docsUrl("mac/" + app.id + "/")}>
              {t.documentationLink}
            </a>
            {app.mirrors.githubRepoUrl && (
              <a className="text-link" href={app.mirrors.githubRepoUrl}>
                {t.sourceCodeLink}
              </a>
            )}
          </p>
        </div>
        <div>
          <h2>{detail.measurementNote ? t.measuresHeading : t.featuresHeading}</h2>
          {detail.measurementNote && <p className="measure-context">{detail.measurementNote}</p>}
          <Specs rows={detail.specs} />
        </div>
      </div>
      {gallery.length > 0 && <InterfaceGallery key={app.id} shots={gallery} />}
    </article>
  );
}

export function Article({ note }: { note: PortUpdate }) {
  const { t, formatDate, articleContent } = useI18n();
  const content = articleContent(note);
  return (
    <article className="reading block">
      <a className="back" href="#updates">
        {t.journalHeading}
      </a>
      <p className="overline">{formatDate(note.date)}</p>
      <h1>{content.title}</h1>
      <p className="lead">{content.intro}</p>
      <img
        className="still"
        alt={note.subjectLabel ?? (note.game ? stories[note.game].name : content.title)}
        src={note.heroImage}
      />
      {content.sections.map((s) => (
        <section key={s.heading}>
          <h2>{s.heading}</h2>
          <p>{s.body}</p>
        </section>
      ))}
      {content.changelog && (
        <details>
          <summary>{t.buildChangesSummary}</summary>
          <ul>
            {content.changelog.map((c) => (
              <li key={c}>{c}</li>
            ))}
          </ul>
        </details>
      )}
      <a className="text-link" href={note.href ?? "#games/" + note.game}>
        {note.href ? t.featuredAppAction : t.portPageLink}
      </a>
    </article>
  );
}

// Populated with final SHA-256 digests once v1.5.0 release binaries are published.
export const LAUNCHER_CHECKSUMS: Record<string, string> = {};

export function LauncherPage() {
  const { t, docsUrl } = useI18n();
  const launcherSystems = makeDesktopArtifacts(
    "Parhelio-Launcher",
    LAUNCHER_VERSION,
  );
  const standaloneBuilders = WIIU_PORTS.filter(
    (g) => (g.mirrors.builderPackages?.length ?? 0) > 0,
  );
  const launcherHashes = launcherSystems.filter(
    (item) => Boolean(LAUNCHER_CHECKSUMS[item.fileName]),
  );

  return (
    <article className="reading block">
      <div className="overline">
        <MonitorDown size={18} /> Nintendo Wii U · BYOA
      </div>
      <h1>Parhelio Launcher</h1>
      <p className="lead">{t.launcherLead}</p>
      <h2>{t.launcherVersionHeading}</h2>
      <Downloads
        files={launcherSystems.map(({ label, meta, fileName }) => ({
          name: label,
          meta,
          file: fileName,
          subtitle: fileName,
        }))}
      />
      <section className="launcher-sha">
        <h2>SHA-256</h2>
        {launcherHashes.length > 0 ? (
          <dl className="specs launcher-sha-list">
            {launcherHashes.map(({ label, fileName }) => (
              <div key={fileName}>
                <dt title={fileName}>{label}</dt>
                <dd>
                  <code className="mono">{LAUNCHER_CHECKSUMS[fileName]}</code>
                </dd>
              </div>
            ))}
          </dl>
        ) : (
          <>
            <p className="notice">{t.checksumsPendingNote}</p>
            <div className="detail-links">
              <a
                className="text-link"
                href={`${LAUNCHER_REPO_URL}/releases`}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Code2 size={16} />
                Parhelio Launcher · SHA256SUMS.txt
              </a>
              <a
                className="text-link"
                href={`${BUILDERS_REPO_URL}/releases`}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Code2 size={16} />
                Parhelio Builders · SHA256SUMS.txt
              </a>
            </div>
          </>
        )}
      </section>
      <h2>{t.standaloneBuildersHeading}</h2>
      <p className="release-note">{t.standaloneBuildersLead}</p>
      {standaloneBuilders.map((game) => (
        <Downloads
          key={game.slug}
          heading={`${game.title} (${game.mirrors.releaseTag ?? LAUNCHER_VERSION})`}
          action={
            <a className="text-link" href={"#games/" + game.slug}>
              {t.portPageLink}
            </a>
          }
          files={(game.mirrors.builderPackages ?? []).map(
            ({ label, meta, fileName }) => ({
              name: label,
              meta,
              file: fileName,
              subtitle: fileName,
            }),
          )}
        />
      ))}
      <div className="detail-links">
        <a
          className="text-link"
          href={docsUrl("infrastructure/parhelio-launcher/")}
        >
          <BookOpen size={16} />
          {t.installGuideLink}
        </a>
        <a
          className="text-link"
          href={LAUNCHER_REPO_URL}
          target="_blank"
          rel="noopener noreferrer"
        >
          <Code2 size={16} />
          {t.launcherRepoLink}
        </a>
        <a
          className="text-link"
          href={BUILDERS_REPO_URL}
          target="_blank"
          rel="noopener noreferrer"
        >
          <Code2 size={16} />
          {t.buildersRepoLink}
        </a>
      </div>
    </article>
  );
}
