import { BookOpen, Cpu, ShieldCheck } from "lucide-react";
import { useI18n } from "./i18n";
import { ASIWIN_COPY } from "./data/asiwin";

export function AsiWinHomeBanner() {
  const { locale } = useI18n();
  const c = ASIWIN_COPY[locale];
  return (
    <section className="block asiwin-banner-wrap">
      <a className="asiwin-home-card" href="#asiwin">
        <div>
          <div className="overline">
            <Cpu size={16} /> {c.homeCardTag}
          </div>
          <h2>{c.title}</h2>
          <p>{c.homeCardLead}</p>
        </div>
        <span className="asiwin-home-cta">{c.homeCardAction}</span>
      </a>
    </section>
  );
}

export function AsiWinPage() {
  const { locale } = useI18n();
  const c = ASIWIN_COPY[locale];
  return (
    <article className="detail block asiwin-page">
      <header className="asiwin-hero">
        <div className="overline">
          <Cpu size={17} /> {c.overline}
        </div>
        <h1>{c.title}</h1>
        <p className="lead">{c.lead}</p>
        <div className="asiwin-status-box">
          <strong>
            <ShieldCheck size={17} /> {c.statusTitle}
          </strong>
          <p>{c.statusBody}</p>
        </div>
        <div className="port-links" style={{ marginTop: "16px" }}>
          <a className="text-link" href="./docs/macwin/architecture/">
            <BookOpen size={16} />
            {c.docsLink}
          </a>
        </div>
      </header>

      <section className="asiwin-section">
        <h2>{c.layersHeading}</h2>
        <div className="asiwin-layers-grid">
          {c.layers.map((layer) => (
            <div className="asiwin-layer-card" key={layer.tag}>
              <span className="mono asiwin-tag">{layer.tag}</span>
              <h3>{layer.title}</h3>
              <p>{layer.body}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="asiwin-section">
        <h2>{c.matrixHeading}</h2>
        <div className="asiwin-table-wrap">
          <table className="asiwin-table">
            <thead>
              <tr>
                <th>{c.matrixCols[0]}</th>
                <th>{c.matrixCols[1]}</th>
                <th>{c.matrixCols[2]}</th>
              </tr>
            </thead>
            <tbody>
              {c.matrixRows.map(([sub, comp, st]) => (
                <tr key={sub}>
                  <td>
                    <strong>{sub}</strong>
                  </td>
                  <td>{comp}</td>
                  <td>{st}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <div className="port-spread port-reference">
        <section>
          <h2>{c.socHeading}</h2>
          <dl className="specs">
            {c.socRows.map((row) => (
              <div key={row.label}>
                <dt>{row.label}</dt>
                <dd>{row.value}</dd>
              </div>
            ))}
          </dl>
        </section>
        <section>
          <h2>{c.limitsHeading}</h2>
          {c.limits.map((item) => (
            <details key={item.q}>
              <summary>{item.q}</summary>
              <p>{item.a}</p>
            </details>
          ))}
        </section>
      </div>

      <p className="port-credit">{c.trademark}</p>
    </article>
  );
}
