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
            <>
              <Downloads
                heading={t.builderHeading}
                description={t.builderHint}
                files={builderDownloads.map((b) => ({
                  name: b.label,
                  meta: LAUNCHER_SIZES[b.fileName] ?? b.meta,
                  file: b.fileName,
                  subtitle: b.fileName,
                }))}
              />
              <ChecksumList items={builderDownloads} collapsible defaultOpen />
            </>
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

// Verified v1.5.3 release installer sizes (MiB) and SHA-256 digests.
export const LAUNCHER_SIZES: Record<string, string> = {
  "Parhelio-Launcher-1.5.3-macos-arm64.dmg": "6.22 MiB",
  "Parhelio-Launcher-1.5.3-windows-x64.exe": "5.04 MiB",
  "Parhelio-Launcher-1.5.3-linux-x64.AppImage": "81.46 MiB",
  "Parhelio-Launcher-1.5.3-linux-x64.deb": "6.99 MiB",
  "ACNH-WiiU-Builder-1.5.3-macos-arm64.dmg": "6.21 MiB",
  "ACNH-WiiU-Builder-1.5.3-windows-x64.exe": "5.03 MiB",
  "ACNH-WiiU-Builder-1.5.3-linux-x64.AppImage": "81.44 MiB",
  "ACNH-WiiU-Builder-1.5.3-linux-x64.deb": "6.98 MiB",
  "Minecraft-WiiU-Builder-1.5.3-macos-arm64.dmg": "6.21 MiB",
  "Minecraft-WiiU-Builder-1.5.3-windows-x64.exe": "5.03 MiB",
  "Minecraft-WiiU-Builder-1.5.3-linux-x64.AppImage": "81.44 MiB",
  "Minecraft-WiiU-Builder-1.5.3-linux-x64.deb": "6.98 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-macos-arm64.dmg": "6.21 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-windows-x64.exe": "5.03 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.AppImage": "81.44 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.deb": "6.98 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.3-macos-arm64.dmg": "6.21 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.3-windows-x64.exe": "5.03 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.AppImage": "81.44 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.deb": "6.98 MiB",
};

export const LAUNCHER_CHECKSUMS: Record<string, string> = {
  "Parhelio-Launcher-1.5.3-macos-arm64.dmg":
    "f46898be9d61652df0aed1b04149ce491ce031e5dd3ed93c2b9c4fba645c581c",
  "Parhelio-Launcher-1.5.3-windows-x64.exe":
    "3d54d2986fbb375f672575df61e50ac1196d97ccc48413d30dbd1b1b003ca7dc",
  "Parhelio-Launcher-1.5.3-linux-x64.AppImage":
    "5eaad5791c236d10e1a45a82d46b6b15b3c4f187b6b1c35bd26e475eea06c370",
  "Parhelio-Launcher-1.5.3-linux-x64.deb":
    "4bc36d89a49e9bc07ddebbdf9313c544fe1912fd448d9ed80d161d606a862026",
  "ACNH-WiiU-Builder-1.5.3-macos-arm64.dmg":
    "ecfca0c0e872bc4734d36a0ed70dcd6ecd2d5a9354ee9628aee35cb1c68dda1d",
  "ACNH-WiiU-Builder-1.5.3-windows-x64.exe":
    "40383493adfc65fe942fadcccc68d7135fc0cf88027ac1c890312838048953f7",
  "ACNH-WiiU-Builder-1.5.3-linux-x64.AppImage":
    "87304501856cd4bb83555228c3ec64466b69fa912ab3d8f507b1e135c4dfb84e",
  "ACNH-WiiU-Builder-1.5.3-linux-x64.deb":
    "7ebe6f18c671a86c705169e5a6526efd25aac7b666fdbf0ec131aac1970577d5",
  "Minecraft-WiiU-Builder-1.5.3-macos-arm64.dmg":
    "4b401224bd73a8ba3e0d547fd7d0ab4033cc94444a63f23e9dc3624d8392a138",
  "Minecraft-WiiU-Builder-1.5.3-windows-x64.exe":
    "588c2a6ea6352d8cbcd776b409c61271aaf178f5ed57a7fb587be171cf457871",
  "Minecraft-WiiU-Builder-1.5.3-linux-x64.AppImage":
    "98efbc25273189f5a08803ab0c7622e772abf49c2f42fe79ce68260e6542931b",
  "Minecraft-WiiU-Builder-1.5.3-linux-x64.deb":
    "9b2ec8bd4c8554f7c95c4a353fa2e021eaa8c056199daa1cc5067639d6e62082",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-macos-arm64.dmg":
    "13fad2d7dfece31d15ce33d072d560b53c3ebeff42e5be2972b0c28e34e6aa7d",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-windows-x64.exe":
    "e675882fd1938a6fdb56be7ad6e80ad0142bab0f9f46684006109c7664b17c3b",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.AppImage":
    "105bc280b5683219beb33c45181454143e5e5064a40ea225032e0a24b15bc85f",
  "Buckshot-Roulette-WiiU-Builder-1.5.3-linux-x64.deb":
    "311a5860bfe86c815b08ff5e3b377d257dd705bb80ad56a4695b5b12e02107e2",
  "Slime-Rancher-WiiU-Builder-1.5.3-macos-arm64.dmg":
    "d12f170dffffda28890c2e210d36deec8ff861f1f3b48bd7195df97b02ad6714",
  "Slime-Rancher-WiiU-Builder-1.5.3-windows-x64.exe":
    "d81f61b54444b75fc0dec8b69caea199b732b3f79f0cf74c357d1cfcc531ad2c",
  "Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.AppImage":
    "67c5a3b744429ffb0338fc8c1469c4af491efc629c123a77f9499337e3ef0bab",
  "Slime-Rancher-WiiU-Builder-1.5.3-linux-x64.deb":
    "47a49da26366a8c679099c9f4d6bc6bb686538d651bae6d2fe29b6ef459e20d1",
};

function ChecksumList({
  items,
  collapsible = false,
  defaultOpen = false,
}: {
  items: { label: string; fileName: string }[];
  collapsible?: boolean;
  defaultOpen?: boolean;
}) {
  const hashed = items.filter((item) => Boolean(LAUNCHER_CHECKSUMS[item.fileName]));
  if (hashed.length === 0) return null;
  const list = (
    <dl className="specs launcher-sha-list">
      {hashed.map(({ label, fileName }) => (
        <div key={fileName}>
          <dt title={fileName}>{label}</dt>
          <dd>
            <code className="mono">{LAUNCHER_CHECKSUMS[fileName]}</code>
          </dd>
        </div>
      ))}
    </dl>
  );
  if (collapsible) {
    return (
      <details className="launcher-sha" open={defaultOpen}>
        <summary>SHA-256</summary>
        {list}
      </details>
    );
  }
  return (
    <section className="launcher-sha">
      <h2>SHA-256</h2>
      {list}
    </section>
  );
}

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
          meta: LAUNCHER_SIZES[fileName] ?? meta,
          file: fileName,
          subtitle: fileName,
        }))}
      />
      {launcherHashes.length > 0 ? (
        <ChecksumList items={launcherHashes} />
      ) : (
        <section className="launcher-sha">
          <h2>SHA-256</h2>
          <p className="notice">{t.checksumsPendingNote}</p>
          <div className="detail-links">
            <a
              className="text-link"
              href={`${LAUNCHER_REPO_URL}/releases/tag/v${LAUNCHER_VERSION}`}
              target="_blank"
              rel="noopener noreferrer"
            >
              <Code2 size={16} />
              Parhelio Launcher · SHA256SUMS.txt
            </a>
            <a
              className="text-link"
              href={`${BUILDERS_REPO_URL}/releases/tag/v${LAUNCHER_VERSION}`}
              target="_blank"
              rel="noopener noreferrer"
            >
              <Code2 size={16} />
              Parhelio Builders · SHA256SUMS.txt
            </a>
          </div>
        </section>
      )}
      <h2>{t.standaloneBuildersHeading}</h2>
      <p className="release-note">{t.standaloneBuildersLead}</p>
      {standaloneBuilders.map((game) => {
        const packages = game.mirrors.builderPackages ?? [];
        return (
          <div key={game.slug}>
            <Downloads
              heading={`${game.title} (${game.mirrors.releaseTag ?? LAUNCHER_VERSION})`}
              action={
                <a className="text-link" href={"#games/" + game.slug}>
                  {t.portPageLink}
                </a>
              }
              files={packages.map(({ label, meta, fileName }) => ({
                name: label,
                meta: LAUNCHER_SIZES[fileName] ?? meta,
                file: fileName,
                subtitle: fileName,
              }))}
            />
            <ChecksumList items={packages} />
          </div>
        );
      })}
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
