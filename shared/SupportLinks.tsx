import type { MouseEvent } from "react";
import { Coffee } from "lucide-react";
import "./support.css";

import catalog from "../public/launcher-catalog.json";

export interface SupportLink {
  label: string;
  url: string;
}

export function SupportLinks({
  openExternal,
  label = "На кофе и нейросети",
  links = catalog.donations,
}: {
  openExternal?: (url: string) => void;
  label?: string;
  links?: readonly SupportLink[];
}) {
  function open(event: MouseEvent<HTMLAnchorElement>) {
    if (openExternal) {
      event.preventDefault();
      openExternal(event.currentTarget.href);
    }
  }
  if (links.length === 0) return null;

  return (
    <details className="support-links">
      <summary>
        <Coffee size={16} aria-hidden="true" />
        {label}
      </summary>
      <div>
        {links.map(({ label, url }) => (
          <a
            key={label}
            href={url}
            onClick={open}
            target="_blank"
            rel="noopener noreferrer"
          >
            {label}
          </a>
        ))}
      </div>
    </details>
  );
}
