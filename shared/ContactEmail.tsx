import { useEffect, useState } from "react";
import { Check, Copy, Mail } from "lucide-react";
import "./support.css";

interface ContactEmailProps {
  email: string;
  copiedLabel: string;
  openMailLabel: string;
  mailAppLabel: string;
}

export function ContactEmail({
  email,
  copiedLabel,
  openMailLabel,
  mailAppLabel,
}: ContactEmailProps) {
  const [copied, setCopied] = useState(false);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 2200);
    return () => window.clearTimeout(timer);
  }, [copied]);

  async function copyEmail() {
    let ok = false;
    try {
      await navigator.clipboard.writeText(email);
      ok = true;
    } catch {
      try {
        const ta = document.createElement("textarea");
        ta.value = email;
        ta.setAttribute("readonly", "");
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        ok = document.execCommand("copy");
        document.body.removeChild(ta);
      } catch {
        ok = false;
      }
    }
    if (ok) setCopied(true);
    setOpen((prev) => !prev);
  }

  const encoded = encodeURIComponent(email);
  const providers = [
    { label: mailAppLabel, href: `mailto:${email}`, external: false },
    {
      label: "Gmail",
      href: `https://mail.google.com/mail/?view=cm&to=${encoded}`,
      external: true,
    },
    {
      label: "Яндекс Почта",
      href: `https://mail.yandex.ru/compose?mailto=${encoded}`,
      external: true,
    },
    {
      label: "Mail.ru",
      href: `https://e.mail.ru/compose/?to=${encoded}`,
      external: true,
    },
  ];

  return (
    <div className="contact-email">
      <button
        type="button"
        className="contact-email-trigger"
        onClick={copyEmail}
        aria-expanded={open}
        title={email}
      >
        {copied ? (
          <Check size={15} aria-hidden="true" />
        ) : (
          <Mail size={15} aria-hidden="true" />
        )}
        <span>{email}</span>
        <Copy size={13} className="contact-copy-icon" aria-hidden="true" />
        {copied && (
          <span className="contact-copied" role="status">
            {copiedLabel}
          </span>
        )}
      </button>
      {open && (
        <div className="contact-email-panel" aria-label={openMailLabel}>
          <span className="contact-email-hint">{openMailLabel}:</span>
          {providers.map((p) => (
            <a
              key={p.label}
              href={p.href}
              target={p.external ? "_blank" : undefined}
              rel={p.external ? "noopener noreferrer" : undefined}
            >
              {p.label}
            </a>
          ))}
        </div>
      )}
    </div>
  );
}
