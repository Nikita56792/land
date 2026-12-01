import type { MouseEvent } from "react";
import { Coffee } from "lucide-react";
import "./support.css";

const services = [
  ["ЮMoney", "https://yoomoney.ru/to/4100119696403242"],
  ["Boosty", "https://boosty.to/parhelios/donate"],
] as const;

export function SupportLinks({
  openExternal,
  label = "На кофе и нейросети",
}: {
  openExternal?: (url: string) => void;
  label?: string;
}) {
  function open(event: MouseEvent<HTMLAnchorElement>) {
    if (openExternal) {
      event.preventDefault();
      openExternal(event.currentTarget.href);
    }
  }
  return (
    <details className="support-links">
      <summary>
        <Coffee size={16} aria-hidden="true" />
        {label}
      </summary>
      <div>
        {services.map(([label, url]) => (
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
