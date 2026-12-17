/// <reference types="vite/client" />

import { openUrl } from "@tauri-apps/plugin-opener";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Folder,
  FolderOpen,
  Globe,
  HardDrive,
  Loader2,
  Moon,
  RefreshCw,
  Sun,
  Unplug,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { SupportLinks } from "../../shared/SupportLinks";
import ByoaModal from "./ByoaModal";
import { catalogRefreshMs, fetchLatestCatalog, initialCatalog } from "./catalog";
import {
  detectInitialLocale,
  formatBytes,
  LOCALE_OPTIONS,
  saveLocale,
  TRANSLATIONS,
  type Locale,
} from "./i18n";
import {
  isTauriRuntime,
  type ActiveByoaBuild,
  type ByoaBuildProgress,
  type ByoaBuildRequest,
  type ByoaBuildResult,
  type ByoaGameDraft,
  type ByoaGameInfo,
  type ByoaHistoryItem,
  type ByoaOutputFormat,
  type DriveInfo,
  type GameEntry,
  type TargetMode,
  type ThemeMode,
} from "./types";

type StandaloneGameId = "minecraft-wiiu" | "buckshot-roulette";

interface ToastMessage {
  id: number;
  tone: "info" | "success" | "warning" | "error";
  text: string;
}

const bundledCovers = new Set(["minecraft", "buckshot", "slime", "acnh"]);

const FALLBACK_BYOA_GAMES: Record<StandaloneGameId, ByoaGameInfo> = {
  "minecraft-wiiu": {
    id: "minecraft-wiiu",
    slug: "minecraft",
    title: "Minecraft: Wii U Edition",
    subtitle: "DualScreen Co-op · RedHills C++ · 1080p AMD CAS",
    portVersion: "Update v688",
    titleId: "00050000101D7500",
    accentHex: "#34D399",
    supportedOutputs: ["wuhb", "wup", "decrypted"],
    buildAvailable: true,
    legalSourceHint: "Retail Wii U copy of Minecraft (Base + Update v688)",
    acceptedFormatsHint: ".wua, folder, .zip, WUP",
    needsSecondaryInput: true,
    secondaryInputHint: "Update v688 folder/ZIP (optional for merged .wua)",
    defaultWuhbFilename: "Minecraft.WiiU.wuhb",
    defaultWupFolderName: "Minecraft_WiiU",
    defaultDecryptedFolderName: "Minecraft_WiiU-Decrypted",
    legalBlockers: [],
  },
  "buckshot-roulette": {
    id: "buckshot-roulette",
    slug: "buckshot",
    title: "Buckshot Roulette",
    subtitle: "Native C++20/GX2 · Local 1v1 · 1080p CAS",
    portVersion: "Build 127 v55",
    titleId: "000500001337B001",
    accentHex: "#F87171",
    supportedOutputs: ["wuhb", "wup", "decrypted"],
    buildAvailable: true,
    legalSourceHint: "Legal PC copy of Buckshot Roulette (Steam / itch.io)",
    acceptedFormatsHint: "Folder, .pck, .exe, macOS .app, .zip",
    needsSecondaryInput: false,
    secondaryInputHint: "Optional locally compiled .rpx",
    defaultWuhbFilename: "BuckshotRoulette.wuhb",
    defaultWupFolderName: "BuckshotRoulette_WiiU",
    defaultDecryptedFolderName: "BuckshotRoulette_WiiU-Decrypted",
    legalBlockers: [],
  },
};

const FALLBACK_GAME_ENTRIES: Record<StandaloneGameId, GameEntry> = {
  "minecraft-wiiu": {
    id: "minecraft-wiiu",
    slug: "minecraft",
    title: "Minecraft: Wii U Edition",
    subtitle: "DualScreen Co-op · RedHills C++ · 1080p AMD CAS",
    version: "Update v688",
    titleId: "00050000101D7500",
    status: "ready",
    statusLabel: "Ready",
    accentHex: "#34D399",
    coverUrl: "./covers/minecraft-cover.webp",
    summary: "",
    packages: [],
  },
  "buckshot-roulette": {
    id: "buckshot-roulette",
    slug: "buckshot",
    title: "Buckshot Roulette",
    subtitle: "Native C++20/GX2 · Local 1v1 · 1080p CAS",
    version: "Build 127 v55",
    titleId: "000500001337B001",
    status: "ready",
    statusLabel: "Ready",
    accentHex: "#F87171",
    coverUrl: "./covers/buckshot-cover.webp",
    summary: "",
    packages: [],
  },
};

const STANDALONE_TITLES: Record<StandaloneGameId, string> = {
  "minecraft-wiiu": "Minecraft Wii U Builder",
  "buckshot-roulette": "Buckshot Roulette Wii U Builder",
};

function resolveGameId(): StandaloneGameId {
  const envRaw = (import.meta.env.VITE_GAME_ID ?? "").trim().toLowerCase();
  if (envRaw === "buckshot-roulette" || envRaw === "buckshot") {
    return "buckshot-roulette";
  }
  if (envRaw === "minecraft-wiiu" || envRaw === "minecraft") {
    return "minecraft-wiiu";
  }
  if (typeof window !== "undefined") {
    const param = (
      new URLSearchParams(window.location.search).get("game") ?? ""
    )
      .trim()
      .toLowerCase();
    if (param === "buckshot-roulette" || param === "buckshot") {
      return "buckshot-roulette";
    }
  }
  return "minecraft-wiiu";
}

function createEmptyDraft(byoaInfo: ByoaGameInfo): ByoaGameDraft {
  return {
    inputPath: "",
    extraInputs: [],
    patchPackPath: "",
    commonKeyHex: "",
    keysPath: "",
    selectedOutput: byoaInfo.supportedOutputs[0] ?? "wuhb",
    inspection: null,
    inspectError: null,
  };
}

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

export default function StandaloneGameApp() {
  const inTauri = useMemo(() => isTauriRuntime(), []);
  const gameId = useMemo(() => resolveGameId(), []);
  const appTitle = STANDALONE_TITLES[gameId];

  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);
  const [locale, setLocale] = useState<Locale>(detectInitialLocale);
  const t = TRANSLATIONS[locale];

  const [catalog, setCatalog] = useState(initialCatalog);
  const catalogRef = useRef(catalog);
  const refreshInProgress = useRef(false);

  const [byoaGames, setByoaGames] = useState<ByoaGameInfo[]>([
    FALLBACK_BYOA_GAMES[gameId],
  ]);

  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [loadingDrives, setLoadingDrives] = useState<boolean>(false);
  const [targetMode, setTargetMode] = useState<TargetMode>("sd_auto");
  const [selectedDriveId, setSelectedDriveId] = useState<string>("");
  const [folderPath, setFolderPath] = useState("");
  const [ejectingDrive, setEjectingDrive] = useState<boolean>(false);
  const scanningDrives = useRef(false);

  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});
  const [draft, setDraft] = useState<ByoaGameDraft>(() =>
    createEmptyDraft(FALLBACK_BYOA_GAMES[gameId]),
  );
  const [activeBuild, setActiveBuild] = useState<ActiveByoaBuild | null>(null);
  const [buildProgress, setBuildProgress] = useState<ByoaBuildProgress | null>(
    null,
  );
  const [latestCompleted, setLatestCompleted] =
    useState<ByoaHistoryItem | null>(null);

  const [toast, setToast] = useState<ToastMessage | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const isBuilding = activeBuild !== null;
  const isBuildingRef = useRef(isBuilding);
  useEffect(() => {
    isBuildingRef.current = isBuilding;
  }, [isBuilding]);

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
    document.title = appTitle;
  }, [appTitle]);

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
    saveLocale(locale);
  }, [locale]);

  // Load registered builders from Rust
  useEffect(() => {
    if (!inTauri) return;
    invoke<ByoaGameInfo[]>("byoa_list_games")
      .then((list) => {
        if (Array.isArray(list) && list.length > 0) {
          setByoaGames(list);
        }
      })
      .catch((err) => console.warn("byoa_list_games failed:", err));
  }, [inTauri]);

  // Listen for live progress events
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen<ByoaBuildProgress>("byoa-progress", (event) => {
      if (!active) return;
      setBuildProgress(event.payload);
    })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch((err) => {
        console.error("Failed to attach byoa-progress listener:", err);
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri]);

  const loadCatalog = useCallback(async () => {
    if (refreshInProgress.current || isBuildingRef.current) return;
    refreshInProgress.current = true;
    try {
      const latest = await fetchLatestCatalog(inTauri, catalogRef.current);
      if (isBuildingRef.current) return;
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
    if (isBuilding) return;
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
  }, [isBuilding, loadCatalog]);

  const refreshDrives = useCallback(
    async (silent = false) => {
      if (scanningDrives.current) return;
      scanningDrives.current = true;
      if (!silent) setLoadingDrives(true);
      try {
        if (inTauri) {
          const list = await invoke<DriveInfo[]>("list_drives");
          setDrives(list);
          setSelectedDriveId((prev) => {
            if (prev && list.some((d) => d.id === prev)) return prev;
            const likely = list.find((d) => d.isLikelyWiiuSd);
            if (likely) return likely.id;
            const removable = list.find((d) => d.isRemovable);
            if (removable) return removable.id;
            return "";
          });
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
    if (!inTauri || targetMode !== "sd_auto" || isBuilding || ejectingDrive) {
      return;
    }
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
  }, [inTauri, targetMode, isBuilding, ejectingDrive, refreshDrives]);

  const selectedDrive = useMemo(
    () => drives.find((d) => d.id === selectedDriveId) ?? null,
    [drives, selectedDriveId],
  );

  const resolvedTargetPath =
    targetMode === "sd_auto" ? selectedDrive?.mountPath ?? "" : folderPath;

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

  const handlePickFolder = useCallback(
    async (switchToFolderMode = false) => {
      if (!inTauri) {
        showToast(t.toastFolderPickerDesktopOnly, "info");
        return;
      }
      try {
        const picked = await openDialog({
          directory: true,
          multiple: false,
          title: t.folderTitle,
        });
        if (typeof picked === "string" && picked.trim()) {
          setFolderPath(picked);
          if (switchToFolderMode) {
            setTargetMode("folder");
          }
        }
      } catch (err) {
        showToast(t.toastFolderPickerFailed(String(err)), "error");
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
      if (isBuilding) {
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
    [inTauri, isBuilding, refreshDrives, showToast, t],
  );

  const handleStartBuild = useCallback(
    async (
      targetGame: GameEntry,
      info: ByoaGameInfo,
      outputFormat: ByoaOutputFormat,
    ) => {
      if (!inTauri) {
        showToast(t.byoaDesktopOnly, "info");
        return;
      }
      if (activeBuild) return;
      if (!resolvedTargetPath.trim()) {
        showToast(t.toastSelectTargetFirst, "warning");
        return;
      }
      if (!draft.inputPath.trim()) return;

      const buildTargetMode = targetMode;
      const buildTargetPath = resolvedTargetPath;

      setLatestCompleted(null);
      setActiveBuild({
        gameId: targetGame.id,
        gameTitle: targetGame.title,
        gameAccent: targetGame.accentHex,
        outputFormat,
        targetMode: buildTargetMode,
        targetPath: buildTargetPath,
        startedAt: Date.now(),
      });
      setBuildProgress({
        gameId: targetGame.id,
        phase: "inspecting",
        percent: 1,
        currentStep: 1,
        totalSteps: 4,
        bytesDone: 0,
        bytesTotal: draft.inspection?.estimatedOutputBytes ?? 0,
        currentFile: "",
        message: "",
      });

      const request: ByoaBuildRequest = {
        gameId: info.id,
        inputPath: draft.inputPath,
        extraInputPaths: draft.extraInputs,
        outputFormat,
        targetMode: buildTargetMode,
        targetPath: buildTargetPath,
        patchPackPath: draft.patchPackPath.trim() || null,
        wiiuCommonKeyHex: draft.commonKeyHex.trim() || null,
        keysPath: draft.keysPath.trim() || null,
      };

      try {
        const result = await invoke<ByoaBuildResult>("byoa_build_and_install", {
          request,
        });
        setLatestCompleted({
          id: `${targetGame.id}-${Date.now()}`,
          gameId: targetGame.id,
          gameTitle: targetGame.title,
          gameAccent: targetGame.accentHex,
          outputFormat: result.outputFormat,
          state: "done",
          destinationPath: result.destinationPath,
          bytesWritten: result.bytesWritten,
          filesWritten: result.filesWritten,
          elapsedMs: result.elapsedMs,
          verifiedSha256: result.verifiedSha256,
          summary: result.summary,
          finishedAt: Date.now(),
        });
        showToast(t.byoaBuildSuccessToast, "success");
        if (buildTargetMode === "sd_auto") {
          void refreshDrives(true);
        }
      } catch (err) {
        const msg = String(err);
        const cancelled = msg.toLowerCase().includes("cancel");
        if (cancelled) {
          showToast(t.byoaBuildCancelledToast, "warning");
        } else {
          setLatestCompleted({
            id: `${targetGame.id}-${Date.now()}`,
            gameId: targetGame.id,
            gameTitle: targetGame.title,
            gameAccent: targetGame.accentHex,
            outputFormat,
            state: "error",
            errorMessage: msg,
            finishedAt: Date.now(),
          });
          showToast(`${t.byoaBuildErrorToast}: ${msg}`, "error");
        }
      } finally {
        setActiveBuild(null);
        setBuildProgress(null);
      }
    },
    [
      inTauri,
      activeBuild,
      resolvedTargetPath,
      draft,
      targetMode,
      showToast,
      t,
      refreshDrives,
    ],
  );

  const handleCancelBuild = useCallback(async () => {
    if (!inTauri || !activeBuild) return;
    try {
      await invoke("byoa_cancel");
    } catch (err) {
      console.error("byoa_cancel failed:", err);
    }
  }, [inTauri, activeBuild]);

  const game = useMemo(
    () =>
      catalog.games.find((g) => g.id === gameId) ??
      FALLBACK_GAME_ENTRIES[gameId],
    [catalog.games, gameId],
  );

  const byoaInfo = useMemo(
    () =>
      byoaGames.find((b) => b.id === gameId) ?? FALLBACK_BYOA_GAMES[gameId],
    [byoaGames, gameId],
  );

  const localCover = bundledCovers.has(game.slug)
    ? `./covers/${game.slug}-cover.webp`
    : "";
  const coverUrl = failedCovers[game.coverUrl] ? localCover : game.coverUrl;
  const coverBroken = !coverUrl || failedCovers[coverUrl];

  return (
    <div className="app-shell">
      <header className="topbar">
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
              <span className="brand-name">{appTitle}</span>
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

      <main className="workspace">
        <section className="catalog-pane">
          <div className="catalog-scroll">
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              {!inTauri && (
                <div className="inline-alert is-warn">
                  <AlertTriangle size={15} />
                  <span>{t.byoaDesktopOnly}</span>
                </div>
              )}

              <ByoaModal
                mode="standalone"
                game={game}
                byoaInfo={byoaInfo}
                coverUrl={coverUrl}
                coverBroken={coverBroken}
                onCoverError={() =>
                  setFailedCovers((prev) => ({
                    ...prev,
                    [coverUrl]: true,
                  }))
                }
                inTauri={inTauri}
                t={t}
                targetMode={targetMode}
                resolvedTargetPath={resolvedTargetPath}
                selectedDrive={selectedDrive}
                onPickTargetFolder={() => void handlePickFolder(true)}
                draft={draft}
                onUpdateDraft={setDraft}
                activeBuild={activeBuild}
                buildProgress={buildProgress}
                latestCompleted={latestCompleted}
                onDismissCompleted={() => setLatestCompleted(null)}
                donations={catalog.donations}
                ejectingDrive={ejectingDrive}
                onStartBuild={(g, info, fmt) =>
                  void handleStartBuild(g, info, fmt)
                }
                onCancelBuild={() => void handleCancelBuild()}
                onClose={() => {}}
                onOpenFolder={(p) => void handleOpenFolder(p)}
                onEjectDrive={(d) => void handleEjectDrive(d)}
                onOpenExternalUrl={openExternalUrl}
                onShowToast={showToast}
              />
            </div>
          </div>
        </section>

        <aside className="sidebar">
          {activeBuild ? (
            <section className="panel active-target">
              <HardDrive size={15} />
              <span className="mono truncate" title={activeBuild.targetPath}>
                {activeBuild.targetPath}
              </span>
            </section>
          ) : (
            <section className="panel target-panel">
              <div className="panel-header">
                <div className="panel-title">
                  <HardDrive size={15} />
                  <span>{t.targetPanelTitle}</span>
                </div>
                {targetMode === "sd_auto" && (
                  <button
                    type="button"
                    className="ghost-mini-btn"
                    onClick={() => void refreshDrives()}
                    disabled={!inTauri || loadingDrives || isBuilding}
                    title={t.refreshDrivesHint}
                  >
                    <RefreshCw
                      size={12}
                      className={loadingDrives ? "spin" : ""}
                    />
                    <span>{t.refreshDrives}</span>
                  </button>
                )}
              </div>

              <div
                className="segmented-tabs"
                role="tablist"
                aria-label={t.targetPanelTitle}
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={targetMode === "sd_auto"}
                  className={`seg-tab ${targetMode === "sd_auto" ? "is-active" : ""}`}
                  onClick={() => setTargetMode("sd_auto")}
                  disabled={isBuilding}
                >
                  {t.tabSdAuto}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={targetMode !== "sd_auto"}
                  className={`seg-tab ${targetMode !== "sd_auto" ? "is-active" : ""}`}
                  onClick={() => setTargetMode("folder")}
                  disabled={isBuilding}
                >
                  {t.tabFolder}
                </button>
              </div>

              {targetMode === "sd_auto" ? (
                <div className="sd-section">
                  {drives.length === 0 ? (
                    <div className="empty-drives">
                      <div className="empty-drives-icon">
                        <HardDrive size={18} />
                      </div>
                      <div className="empty-drives-text">
                        <div className="empty-drives-title">
                          {inTauri
                            ? t.emptyDrivesTitleTauri
                            : t.emptyDrivesTitleBrowser}
                        </div>
                        <div className="empty-drives-sub">
                          {inTauri
                            ? t.emptyDrivesSubTauri
                            : t.emptyDrivesSubBrowser}
                        </div>
                      </div>
                    </div>
                  ) : (
                    <div className="drive-list">
                      {drives.map((drive) => {
                        const isSelected = drive.id === selectedDriveId;
                        const usedBytes = Math.max(
                          0,
                          drive.totalBytes - drive.freeBytes,
                        );
                        const usedPct =
                          drive.totalBytes > 0
                            ? Math.min(
                                100,
                                Math.round(
                                  (usedBytes / drive.totalBytes) * 100,
                                ),
                              )
                            : 0;

                        return (
                          <button
                            key={drive.id}
                            type="button"
                            className={`drive-card ${isSelected ? "is-selected" : ""}`}
                            onClick={() => setSelectedDriveId(drive.id)}
                            disabled={isBuilding}
                          >
                            <div className="drive-row-top">
                              <div className="drive-name-wrap">
                                <span
                                  className="drive-name"
                                  title={drive.name}
                                >
                                  {drive.name}
                                </span>
                              </div>
                            </div>

                            <div
                              className="drive-mount mono"
                              title={drive.mountPath}
                            >
                              {drive.mountPath}
                            </div>

                            <div className="drive-bar-track">
                              <div
                                className={`drive-bar-fill ${usedPct > 88 ? "is-high" : ""}`}
                                style={{ width: `${usedPct}%` }}
                              />
                            </div>

                            <div className="drive-space-row">
                              <span className="mono">
                                {t.freeLabel(formatBytes(drive.freeBytes, t))}
                              </span>
                              <span className="mono muted">
                                {t.ofTotalLabel(
                                  formatBytes(drive.totalBytes, t),
                                )}
                              </span>
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  )}

                  {selectedDrive && (
                    <div className="drive-actions-row">
                      <button
                        type="button"
                        className="secondary-btn"
                        onClick={() =>
                          void handleOpenFolder(selectedDrive.mountPath)
                        }
                        disabled={isBuilding}
                      >
                        <FolderOpen size={13} />
                        <span>{t.openSd}</span>
                      </button>
                      <button
                        type="button"
                        className="secondary-btn"
                        onClick={() => void handleEjectDrive(selectedDrive)}
                        disabled={
                          isBuilding ||
                          ejectingDrive ||
                          !selectedDrive.isRemovable
                        }
                        title={
                          selectedDrive.isRemovable
                            ? t.ejectSdHint
                            : t.ejectNotRemovableHint
                        }
                      >
                        {ejectingDrive ? (
                          <Loader2 size={13} className="spin" />
                        ) : (
                          <Unplug size={13} />
                        )}
                        <span>{t.ejectSd}</span>
                      </button>
                    </div>
                  )}
                </div>
              ) : (
                <div className="folder-section">
                  <button
                    type="button"
                    className="folder-picker-btn"
                    onClick={() => void handlePickFolder(false)}
                    disabled={!inTauri || isBuilding}
                  >
                    <Folder size={15} />
                    <span>
                      {resolvedTargetPath ? t.changeFolder : t.chooseFolder}
                    </span>
                  </button>

                  {resolvedTargetPath ? (
                    <div className="selected-folder-box">
                      <span
                        className="mono selected-folder-path"
                        title={resolvedTargetPath}
                      >
                        {resolvedTargetPath}
                      </span>
                      <button
                        type="button"
                        className="icon-mini-btn"
                        onClick={() =>
                          void handleOpenFolder(resolvedTargetPath)
                        }
                        title={t.openInFileManager}
                      >
                        <FolderOpen size={13} />
                      </button>
                    </div>
                  ) : (
                    <div className="folder-empty-hint">
                      {t.folderNotSelected}
                    </div>
                  )}
                </div>
              )}
            </section>
          )}
        </aside>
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
