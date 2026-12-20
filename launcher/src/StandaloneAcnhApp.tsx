import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Globe, Moon, Sun, X } from "lucide-react";
import { SupportLinks } from "../../shared/SupportLinks";
import AcnhBuilderPanel from "./AcnhBuilderPanel";
import { catalogRefreshMs, fetchLatestCatalog, initialCatalog } from "./catalog";
import {
  detectInitialLocale,
  LOCALE_OPTIONS,
  saveLocale,
  TRANSLATIONS,
  type Locale,
} from "./i18n";
import {
  isTauriRuntime,
  type DriveInfo,
  type GameBuilderConfig,
  type ThemeMode,
} from "./types";

interface ToastMessage {
  id: number;
  tone: "info" | "success" | "warning" | "error";
  text: string;
}

const FALLBACK_ACNH_BUILDER: GameBuilderConfig = {
  engine: "acnh-wiiu-v1",
  titleId: "0005000021AC0001",
  wupFolderName: "ACNH_WiiU_WUP_NoLog",
  runtimeVersion: "W.10.5-safe-nolog",
  expectedMainSha256:
    "f8d248109ff72999b4600ae3749f8c7397fb960f7ad3ab8dee3018ae9e14e900",
  expectedSdkSha256:
    "31ce67e8701584ba812dceeae9b590d7a6ad642bcb5aa74d2fe3ea5c5474250d",
  kitManifestFileName: "acnh-builder-kit-manifest.json",
  requiredFreeBytes: 16106127360,
  acceptedInputs: ["xci", "nsp", "nsz", "xcz", "nca", "folder", "zip", "7z"],
};

function getInitialTheme(): ThemeMode {
  try {
    const saved = window.localStorage.getItem("parhelio-launcher-theme");
    if (saved === "dark" || saved === "light") return saved;
  } catch {
    // ignore storage errors
  }
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

export default function StandaloneAcnhApp() {
  const inTauri = useMemo(() => isTauriRuntime(), []);

  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);
  const [locale, setLocale] = useState<Locale>(detectInitialLocale);
  const t = TRANSLATIONS[locale];

  const [catalog, setCatalog] = useState(initialCatalog);
  const catalogRef = useRef(catalog);
  const refreshInProgress = useRef(false);

  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [loadingDrives, setLoadingDrives] = useState<boolean>(false);
  const [ejectingDrive, setEjectingDrive] = useState<boolean>(false);
  const [buildBusy, setBuildBusy] = useState<boolean>(false);
  const buildBusyRef = useRef<boolean>(false);
  useEffect(() => {
    buildBusyRef.current = buildBusy;
  }, [buildBusy]);
  const [toast, setToast] = useState<ToastMessage | null>(null);

  const scanningDrives = useRef(false);
  const toastTimerRef = useRef<number | null>(null);
  const closeBlockedMsgRef = useRef(t.toastFinishBeforeClose);
  useEffect(() => {
    closeBlockedMsgRef.current = t.toastFinishBeforeClose;
  }, [t.toastFinishBeforeClose]);

  const showToast = useCallback(
    (text: string, tone: ToastMessage["tone"] = "info") => {
      const id = Date.now();
      setToast({ id, tone, text });
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
      toastTimerRef.current = window.setTimeout(() => {
        setToast((prev) => (prev && prev.id === id ? null : prev));
      }, 4200);
    },
    [],
  );

  const openExternalUrl = useCallback(
    (url: string) => {
      if (inTauri) {
        void openUrl(url).catch(() =>
          showToast(t.toastExternalLinkFailed, "error"),
        );
      } else {
        window.open(url, "_blank", "noopener,noreferrer");
      }
    },
    [inTauri, showToast, t.toastExternalLinkFailed],
  );

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    try {
      window.localStorage.setItem("parhelio-launcher-theme", theme);
    } catch {
      // ignore storage errors
    }
  }, [theme]);

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = t.acnhStandaloneTitle;
    saveLocale(locale);
  }, [locale, t.acnhStandaloneTitle]);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen("parhelio-close-blocked", () => {
      if (!active) return;
      showToast(closeBlockedMsgRef.current, "warning");
    })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch((err) => {
        console.warn("Failed to attach parhelio-close-blocked listener:", err);
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri, showToast]);

  const loadCatalog = useCallback(async () => {
    if (refreshInProgress.current || buildBusyRef.current) return;
    refreshInProgress.current = true;
    try {
      const latest = await fetchLatestCatalog(inTauri, catalogRef.current);
      if (buildBusyRef.current) return;
      if (latest && latest !== catalogRef.current) {
        catalogRef.current = latest;
        setCatalog(latest);
      }
    } catch (err) {
      console.warn("Catalog refresh failed:", err);
    } finally {
      refreshInProgress.current = false;
    }
  }, [inTauri]);

  useEffect(() => {
    if (buildBusy) return;
    const refresh = () => {
      void loadCatalog();
    };
    const refreshWhileVisible = () => {
      if (!document.hidden) refresh();
    };
    refresh();
    const timer = window.setInterval(refreshWhileVisible, catalogRefreshMs);
    window.addEventListener("online", refresh);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("online", refresh);
    };
  }, [buildBusy, loadCatalog]);

  const refreshDrives = useCallback(
    async (silent = false) => {
      if (scanningDrives.current) return;
      scanningDrives.current = true;
      if (!silent) setLoadingDrives(true);
      try {
        if (inTauri) {
          const list = await invoke<DriveInfo[]>("list_drives");
          setDrives(list);
        } else {
          setDrives([]);
        }
      } catch (err) {
        console.error("list_drives failed:", err);
        if (!silent) {
          showToast(t.toastDrivesFailed, "warning");
        }
      } finally {
        scanningDrives.current = false;
        setLoadingDrives(false);
      }
    },
    [inTauri, showToast, t.toastDrivesFailed],
  );

  useEffect(() => {
    if (!inTauri || buildBusy || ejectingDrive) return;
    const scan = () => {
      if (!document.hidden) void refreshDrives(true);
    };
    scan();
    const timer = window.setInterval(scan, 5000);
    window.addEventListener("focus", scan);
    document.addEventListener("visibilitychange", scan);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", scan);
      document.removeEventListener("visibilitychange", scan);
    };
  }, [inTauri, buildBusy, ejectingDrive, refreshDrives]);

  const handleOpenFolder = useCallback(
    async (path: string) => {
      if (!path) return;
      if (!inTauri) {
        showToast(t.toastOpenFolderDesktopOnly(path), "info");
        return;
      }
      try {
        await invoke("open_folder", { path });
      } catch (err) {
        showToast(t.toastOpenFolderFailed(String(err)), "error");
      }
    },
    [inTauri, showToast, t],
  );

  const handleEjectDrive = useCallback(
    async (drive: DriveInfo | null) => {
      if (!drive) return;
      if (!inTauri) {
        showToast(t.toastEjectDesktopOnly, "info");
        return;
      }
      if (buildBusy) {
        showToast(t.toastFinishBeforeEject, "warning");
        return;
      }
      setEjectingDrive(true);
      try {
        const ejectedLabel = await invoke<string>("eject_drive", {
          mountPath: drive.mountPath,
        });
        showToast(t.toastEjected(ejectedLabel || drive.name), "success");
        await refreshDrives(true);
      } catch (err) {
        showToast(t.toastEjectFailed(String(err)), "error");
      } finally {
        setEjectingDrive(false);
      }
    },
    [inTauri, buildBusy, refreshDrives, showToast, t],
  );

  const acnhGame = useMemo(
    () =>
      catalog.games.find(
        (g) => g.id === "animal-crossing-nh" || g.slug === "acnh",
      ) ?? null,
    [catalog.games],
  );

  const builderConfig = acnhGame?.builder ?? FALLBACK_ACNH_BUILDER;

  return (
    <div className="app-shell acnh-standalone-shell">
      <header className="topbar acnh-standalone-topbar">
        <div className="topbar-brand">
          <img
            src="./mark.svg"
            alt=""
            className="brand-mark"
            width={30}
            height={30}
          />
          <div className="brand-text">
            <div className="brand-title-row">
              <span className="brand-name">{t.acnhStandaloneTitle}</span>
            </div>
          </div>
        </div>

        <div className="topbar-controls">
          <div className="lang-select-wrap">
            <Globe size={14} className="lang-icon" aria-hidden="true" />
            <select
              className="lang-select"
              value={locale}
              onChange={(e) => setLocale(e.target.value as Locale)}
              aria-label={t.languageAria}
            >
              {LOCALE_OPTIONS.map((opt) => (
                <option key={opt.code} value={opt.code}>
                  {opt.short} · {opt.label}
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            className="icon-btn theme-btn"
            onClick={() =>
              setTheme((prev) => (prev === "light" ? "dark" : "light"))
            }
            title={theme === "light" ? t.switchToDark : t.switchToLight}
            aria-label={t.toggleThemeAria}
          >
            {theme === "light" ? <Moon size={15} /> : <Sun size={15} />}
          </button>
        </div>
      </header>

      <main className="acnh-standalone-main">
        <AcnhBuilderPanel
          mode="standalone"
          game={acnhGame}
          builderConfig={builderConfig}
          t={t}
          inTauri={inTauri}
          drives={drives}
          loadingDrives={loadingDrives}
          onRefreshDrives={refreshDrives}
          onEjectDrive={handleEjectDrive}
          ejectingDrive={ejectingDrive}
          onOpenFolder={handleOpenFolder}
          onShowToast={showToast}
          onBuildBusyChange={setBuildBusy}
        />
      </main>

      <footer className="preview-foot">
        <SupportLinks
          label={t.supportLabel}
          links={catalog.donations}
          openExternal={inTauri ? openExternalUrl : undefined}
        />
      </footer>

      {toast && (
        <div
          className={`toast is-${toast.tone}`}
          role="status"
          aria-live="polite"
        >
          <span>{toast.text}</span>
          <button
            type="button"
            className="toast-close"
            onClick={() => setToast(null)}
            aria-label={t.closeNotificationAria}
          >
            <X size={13} />
          </button>
        </div>
      )}
    </div>
  );
}
