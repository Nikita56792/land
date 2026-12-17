import {
  BookOpen,
  CheckCircle2,
  Code2,
  Download,
  FlaskConical,
} from "lucide-react";
import { useI18n } from "./i18n";
import { ASIWIN_COPY } from "./data/asiwin";
import { ASIWIN_PRESENTATION } from "./data/asiwin-page";
import "./asiwin.css";

const installer = {
  fileName: "AsiWin-Installer-Dev-arm64.dmg",
  url: new URL(
    "./assets/asiwin/AsiWin-Installer-Dev-arm64.dmg",
    import.meta.url,
  ).href,
  version: "1.0.0-dev.1",
  bytes: 4_140_403,
  sha256: "ddd621d0d96280f31ab5b8a31920db52f6541a1c6190f6d2f49ae7140e9d7dd0",
};
export const asiwinIcon = new URL(
  "./assets/asiwin/asiwin-icon.svg",
  import.meta.url,
).href;
const wallpaper = new URL("./assets/asiwin/insider-blue.webp", import.meta.url)
  .href;
const artworkSource = "https://microsoft.design/wallpapers/";
const windowsImageUrl =
  "https://www.microsoft.com/software-download/windows11arm64";

function InstallerDownload({ label }: { label: string }) {
  return (
    <a
      className="asiwin-download"
      href={installer.url}
      download={installer.fileName}
    >
      <Download size={19} aria-hidden="true" />
      {label}
    </a>
  );
}

export function AsiWinHomeBanner() {
  const { locale } = useI18n();
  const copy = ASIWIN_PRESENTATION[locale];

  return (
    <a className="asiwin-home" href="#asiwin">
      <img src={asiwinIcon} width={44} height={44} alt="" loading="lazy" />
      <span className="asiwin-home-copy">
        <strong>AsiWin</strong>
        <span>{copy.title}</span>
      </span>
      <span className="asiwin-home-link">{copy.project}</span>
    </a>
  );
}

export function AsiWinPage() {
  const { locale, docsUrl } = useI18n();
  const documentationUrl = docsUrl("macwin/architecture/");
  const copy = ASIWIN_PRESENTATION[locale];
  const technical = ASIWIN_COPY[locale];
  const size = new Intl.NumberFormat(locale, {
    style: "unit",
    unit: "megabyte",
    maximumFractionDigits: 1,
  }).format(installer.bytes / 1_000_000);
  const compatibility = [
    {
      label: copy.tested,
      name: "MacBook Air M2",
      text: copy.testedBody,
      Icon: CheckCircle2,
    },
    {
      label: copy.emulated,
      name: "M4 Max",
      text: copy.emulatedBody,
      Icon: FlaskConical,
    },
    {
      label: copy.development,
      name: copy.pendingTitle,
      text: copy.developmentBody,
      Icon: Code2,
    },
  ];

  return (
    <article className="asiwin-page">
      <header className="asiwin-hero">
        <img
          className="asiwin-art"
          src={wallpaper}
          width={1360}
          height={1120}
          alt=""
          fetchPriority="high"
        />
        <div className="asiwin-hero-copy">
          <div className="asiwin-identity">
            <img src={asiwinIcon} width={54} height={54} alt="" />
            <strong>AsiWin</strong>
          </div>
          <h1>{copy.title}</h1>
          <p>{copy.lead}</p>
          <div className="asiwin-actions">
            <InstallerDownload label={copy.download} />
            <a className="asiwin-doc-link" href={documentationUrl}>
              <BookOpen size={18} aria-hidden="true" />
              {copy.documentation}
            </a>
          </div>
          <p className="asiwin-meta">
            {copy.preview} <span>·</span> macOS 14+ <span>·</span> ARM64
          </p>
        </div>
        <a className="asiwin-art-credit" href={artworkSource}>
          Microsoft Design
        </a>
      </header>

      <section
        className="asiwin-section"
        aria-labelledby="asiwin-compatibility"
      >
        <h2 id="asiwin-compatibility">{copy.compatibility}</h2>
        <div className="asiwin-compatibility">
          {compatibility.map(({ label, name, text, Icon }) => (
            <div className="asiwin-compat-item" key={label}>
              <span className="asiwin-status">
                <Icon size={17} aria-hidden="true" />
                {label}
              </span>
              <h3>{name}</h3>
              <p>{text}</p>
            </div>
          ))}
        </div>
      </section>

      <section
        className="asiwin-installer"
        aria-labelledby="asiwin-installer-title"
      >
        <div className="asiwin-package">
          <img src={asiwinIcon} width={66} height={66} alt="" />
          <h2 id="asiwin-installer-title">{copy.installer}</h2>
          <p className="asiwin-package-version">
            {installer.version} · DMG · {size}
          </p>
          <InstallerDownload label={copy.download} />
          <p className="asiwin-signature">{copy.signing}</p>
          <details className="asiwin-checksum">
            <summary>SHA-256</summary>
            <code>{installer.sha256}</code>
          </details>
        </div>
        <div className="asiwin-setup">
          <h3>{copy.setupTitle}</h3>
          <p>{copy.installIntro}</p>
          <ol>
            {copy.installSteps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
          <a className="asiwin-inline-link" href={windowsImageUrl}>
            {copy.windowsImage}
          </a>
        </div>
      </section>

      <section className="asiwin-section" aria-labelledby="asiwin-technical">
        <h2 id="asiwin-technical">{copy.technical}</h2>
        <details className="asiwin-disclosure">
          <summary>{technical.layersHeading}</summary>
          <div className="asiwin-layers">
            {technical.layers.map((layer) => (
              <div key={layer.tag}>
                <span>{layer.tag}</span>
                <h3>{layer.title}</h3>
                <p>{layer.body}</p>
              </div>
            ))}
          </div>
        </details>
        <details className="asiwin-disclosure">
          <summary>{technical.matrixHeading}</summary>
          <div
            className="asiwin-table-wrap"
            tabIndex={0}
            role="region"
            aria-label={technical.matrixHeading}
          >
            <table className="asiwin-table">
              <thead>
                <tr>
                  {technical.matrixCols.map((column) => (
                    <th key={column} scope="col">
                      {column}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {technical.matrixRows.map(([name, component, status]) => (
                  <tr key={name}>
                    <th scope="row">{name}</th>
                    <td>{component}</td>
                    <td>{status}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
        <details className="asiwin-disclosure">
          <summary>{technical.socHeading}</summary>
          <dl className="specs">
            {technical.socRows.map(({ label, value }) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        </details>
        <details className="asiwin-disclosure">
          <summary>{technical.limitsHeading}</summary>
          <div className="asiwin-faq">
            {technical.limits.map(({ q, a }) => (
              <div key={q}>
                <h3>{q}</h3>
                <p>{a}</p>
              </div>
            ))}
          </div>
        </details>
      </section>
      <p className="asiwin-credit">{technical.trademark}</p>
    </article>
  );
}
