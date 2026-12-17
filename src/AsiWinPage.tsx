import {
  ArrowRight,
  BookOpen,
  Check,
  ChevronDown,
  Code2,
  ExternalLink,
  Minus,
} from "lucide-react";
import { useI18n } from "./i18n";
import { ASIWIN_COPY } from "./data/asiwin";
import { ASIWIN_PRESENTATION, ASIWIN_REPO_URL } from "./data/asiwin-page";
import "./asiwin.css";

export const asiwinIcon = new URL(
  "./assets/asiwin/asiwin-icon.svg",
  import.meta.url,
).href;
const wallpaper = new URL("./assets/asiwin/insider-blue.webp", import.meta.url)
  .href;
const artworkSource = "https://microsoft.design/wallpapers/";

function RepositoryLink({ label }: { label: string }) {
  return (
    <a
      className="asiwin-download"
      href={ASIWIN_REPO_URL}
      target="_blank"
      rel="noopener noreferrer"
    >
      <Code2 size={18} aria-hidden="true" />
      {label}
      <ExternalLink size={15} aria-hidden="true" />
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
        <span>{copy.homeLead}</span>
      </span>
      <span className="asiwin-home-link">
        {copy.project}
        <ArrowRight size={15} aria-hidden="true" />
      </span>
    </a>
  );
}

export function AsiWinPage() {
  const { locale, docsUrl } = useI18n();
  const documentationUrl = docsUrl("macwin/architecture/");
  const copy = ASIWIN_PRESENTATION[locale];
  const technical = ASIWIN_COPY[locale];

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
          <div className="asiwin-hero-actions">
            <RepositoryLink label={copy.repository} />
            <a className="asiwin-doc-link" href={documentationUrl}>
              <BookOpen size={18} aria-hidden="true" />
              {copy.documentation}
            </a>
          </div>
        </div>
        <a
          className="asiwin-art-credit"
          href={artworkSource}
          target="_blank"
          rel="noopener noreferrer"
        >
          {copy.photoCredit}
        </a>
      </header>

      <section
        className="asiwin-section"
        aria-labelledby="asiwin-compatibility"
      >
        <h2 id="asiwin-compatibility">{copy.compatibility}</h2>
        <p className="asiwin-section-lead">{copy.compatibilityNote}</p>
        <div className="asiwin-compatibility">
          <div className="asiwin-compat-item">
            <h3 className="asiwin-compat-heading asiwin-compat-works">
              {copy.works}
            </h3>
            <ul className="asiwin-list asiwin-list-works">
              {copy.worksList.map((item) => (
                <li key={item}>
                  <Check size={17} aria-hidden="true" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
          </div>
          <div className="asiwin-compat-item">
            <h3 className="asiwin-compat-heading asiwin-compat-limits">
              {copy.limitations}
            </h3>
            <ul className="asiwin-list asiwin-list-limits">
              {copy.limitationsList.map((item) => (
                <li key={item}>
                  <Minus size={17} aria-hidden="true" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
          </div>
        </div>
      </section>

      <section
        className="asiwin-installer asiwin-source"
        aria-labelledby="asiwin-source-title"
      >
        <div className="asiwin-package">
          <img src={asiwinIcon} width={66} height={66} alt="" />
          <h2 id="asiwin-source-title">{copy.sourceTitle}</h2>
          <p className="asiwin-source-intro">{copy.sourceIntro}</p>
          <RepositoryLink label={copy.repository} />
        </div>
        <div className="asiwin-setup">
          <dl className="asiwin-facts">
            {copy.sourceFacts.map(({ label, value }) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        </div>
      </section>

      <section className="asiwin-section" aria-labelledby="asiwin-technical">
        <h2 id="asiwin-technical">{copy.detailsTitle}</h2>
        <p className="asiwin-section-lead">{copy.detailsLead}</p>
        <details className="asiwin-disclosure">
          <summary>
            <span>{technical.layersHeading}</span>
            <ChevronDown size={18} aria-hidden="true" />
          </summary>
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
          <summary>
            <span>{technical.matrixHeading}</span>
            <ChevronDown size={18} aria-hidden="true" />
          </summary>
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
          <summary>
            <span>{technical.socHeading}</span>
            <ChevronDown size={18} aria-hidden="true" />
          </summary>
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
          <summary>
            <span>{technical.limitsHeading}</span>
            <ChevronDown size={18} aria-hidden="true" />
          </summary>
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
