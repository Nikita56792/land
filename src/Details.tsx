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

// Verified v1.5.2 release installer sizes (MiB) and SHA-256 digests.
export const LAUNCHER_SIZES: Record<string, string> = {
  "Parhelio-Launcher-1.5.2-macos-arm64.dmg": "6.21 MiB",
  "Parhelio-Launcher-1.5.2-windows-x64.exe": "5.04 MiB",
  "Parhelio-Launcher-1.5.2-linux-x64.AppImage": "81.46 MiB",
  "Parhelio-Launcher-1.5.2-linux-x64.deb": "6.99 MiB",
  "ACNH-WiiU-Builder-1.5.2-macos-arm64.dmg": "6.21 MiB",
  "ACNH-WiiU-Builder-1.5.2-windows-x64.exe": "5.03 MiB",
  "ACNH-WiiU-Builder-1.5.2-linux-x64.AppImage": "81.44 MiB",
  "ACNH-WiiU-Builder-1.5.2-linux-x64.deb": "6.98 MiB",
  "Minecraft-WiiU-Builder-1.5.2-macos-arm64.dmg": "6.24 MiB",
  "Minecraft-WiiU-Builder-1.5.2-windows-x64.exe": "5.03 MiB",
  "Minecraft-WiiU-Builder-1.5.2-linux-x64.AppImage": "81.44 MiB",
  "Minecraft-WiiU-Builder-1.5.2-linux-x64.deb": "6.98 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-macos-arm64.dmg": "6.24 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-windows-x64.exe": "5.04 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-linux-x64.AppImage": "81.44 MiB",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-linux-x64.deb": "6.98 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.2-macos-arm64.dmg": "6.24 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.2-windows-x64.exe": "5.03 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.2-linux-x64.AppImage": "81.44 MiB",
  "Slime-Rancher-WiiU-Builder-1.5.2-linux-x64.deb": "6.98 MiB",
};

export const LAUNCHER_CHECKSUMS: Record<string, string> = {
  "Parhelio-Launcher-1.5.2-macos-arm64.dmg":
    "797176bd22f156f626c97e2059adaded758c624ab6fd847a91b20032dda651d5",
  "Parhelio-Launcher-1.5.2-windows-x64.exe":
    "f59a58ee4a6d920033347ff107ad9644674e664fb59aa18c1a3d8f4ab381ae76",
  "Parhelio-Launcher-1.5.2-linux-x64.AppImage":
    "a8036f952d1f1e8ffd68c298c2434eae6e7193daaad906e249fd8b3bc450e42e",
  "Parhelio-Launcher-1.5.2-linux-x64.deb":
    "efd0b34b69772b18b77b1f774c78739a2aedca8538299c54bf91da5aeabdab29",
  "ACNH-WiiU-Builder-1.5.2-macos-arm64.dmg":
    "1702bc9e1a91a7d7df3b620d911a3e8554ed07ffec1d0f6ad3ce38b89d048e00",
  "ACNH-WiiU-Builder-1.5.2-windows-x64.exe":
    "9d9d68f678570ff49cdc612357e74e2b12f091300359b2b9b5279ec2dbb6078c",
  "ACNH-WiiU-Builder-1.5.2-linux-x64.AppImage":
    "8fa08c444ab910ad3f1ed5e4883ab516a97fd1bbb5285a2b7bfb864904d636b5",
  "ACNH-WiiU-Builder-1.5.2-linux-x64.deb":
    "f226071a756691ea4c0cc84d24fcd8b79ee9fb1d3d253c1301541a70a466e259",
  "Minecraft-WiiU-Builder-1.5.2-macos-arm64.dmg":
    "71cb4896aa745aa4d597ff12441fd4a6bf3b2886f1b1f60a6ef8ffe085394757",
  "Minecraft-WiiU-Builder-1.5.2-windows-x64.exe":
    "fd87dfb55ede8e6c0af758fa2d58b5c9af5261d232bbe027085d2d29d5f44bd8",
  "Minecraft-WiiU-Builder-1.5.2-linux-x64.AppImage":
    "19042204cf60cdf7a87e7f155dc1f16931f6e73cd7fd29a38136737c65fb8f0e",
  "Minecraft-WiiU-Builder-1.5.2-linux-x64.deb":
    "506fb8da9df9d069d007a898339f90fc4de624c71a938831bbdfd5761efc3f3b",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-macos-arm64.dmg":
    "9f29a6e840e843fa4e054483b7f0aa938679833e53a157fc7e8a3ea712131b01",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-windows-x64.exe":
    "4a84898407c4cbb94fa4ae9db830c053228ee3496a3d2d156849498fcc195b72",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-linux-x64.AppImage":
    "a1c69a9341749ebd92a3c7f2c5e732cad326fdb593a4dd139c31b4555052644b",
  "Buckshot-Roulette-WiiU-Builder-1.5.2-linux-x64.deb":
    "a9ea11ef98fab7c588c5049e566e38adb3fe0f8e3e563f77cbd47f0970453e07",
  "Slime-Rancher-WiiU-Builder-1.5.2-macos-arm64.dmg":
    "b8ab2e57f6d6997542b5254c4f6b54221bd9aea1f97e79659feecb4c3af1a666",
  "Slime-Rancher-WiiU-Builder-1.5.2-windows-x64.exe":
    "b5c49cd5f073bc922cbffdb5762284c69598e776c503b68033b652ae4fd9d98c",
  "Slime-Rancher-WiiU-Builder-1.5.2-linux-x64.AppImage":
    "f6b70a2c9f274a63514afa10e151eadce44fe8e8372df41431cd876ae10dd1d0",
  "Slime-Rancher-WiiU-Builder-1.5.2-linux-x64.deb":
    "a356266725896fe04d4f838b4472a150fedd0a6a2de327d756be69ce715d7a5b",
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
