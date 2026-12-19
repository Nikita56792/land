/// <reference types="vite/client" />

import { openUrl } from "@tauri-apps/plugin-opener";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Globe, Moon, Sun, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { SupportLinks } from "../../shared/SupportLinks";
import ByoaModal, {
  buildByoaDestinationPreview,
  createEmptyByoaDraft,
  isKeylessByoaGame,
  resolveByoaKeyPayload,
  sanitizeUserPaths,
  TERMINAL_BYOA_PHASES,
} from "./ByoaModal";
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

type StandaloneGameId = "minecraft-wiiu" | "buckshot-roulette" | "slime-rancher";

interface ToastMessage {
  id: number;
  tone: "info" | "success" | "warning" | "error";
  text: string;
}

const FALLBACK_BYOA_GAMES: Record<StandaloneGameId, ByoaGameInfo> = {
  "minecraft-wiiu": {
    id: "minecraft-wiiu",
    slug: "minecraft",
    title: "Minecraft: Wii U Edition",
    subtitle: "DualScreen Co-op · 1080p",
    portVersion: "Update v688",
    titleId: "00050000101D7500",
    accentHex: "#34D399",
    supportedOutputs: ["wuhb", "wup", "decrypted"],
    buildAvailable: true,
    legalSourceHint: "Retail Wii U copy of Minecraft (Base + Update v688)",
    acceptedFormatsHint: ".wua, folder, .zip, WUP",
    needsSecondaryInput: true,
    secondaryInputHint: null,
    defaultWuhbFilename: "Minecraft.WiiU.wuhb",
    defaultWupFolderName: "Minecraft_WiiU",
    defaultDecryptedFolderName: "Minecraft_WiiU",
    legalBlockers: [],
  },
  "buckshot-roulette": {
    id: "buckshot-roulette",
    slug: "buckshot",
    title: "Buckshot Roulette",
    subtitle: "Wii U Port · Local 1v1 · 1080p",
    portVersion: "Build 127 v55",
    titleId: "000500001337B001",
    accentHex: "#F87171",
    supportedOutputs: ["wuhb", "wup", "decrypted"],
    buildAvailable: true,
    legalSourceHint: "Legal PC copy of Buckshot Roulette (Steam / itch.io, SP or MP)",
    acceptedFormatsHint: "Folder, .pck, .exe, .app, .zip, .7z",
    needsSecondaryInput: false,
    secondaryInputHint: null,
    defaultWuhbFilename: "BuckshotRoulette.wuhb",
    defaultWupFolderName: "BuckshotRoulette_WiiU",
    defaultDecryptedFolderName: "BuckshotRoulette_WiiU",
    legalBlockers: [],
  },
  "slime-rancher": {
    id: "slime-rancher",
    slug: "slime",
    title: "Slime Rancher",
    subtitle: "v45",
    portVersion: "v45",
    titleId: "0005000021000002",
    accentHex: "#db2777",
    supportedOutputs: ["wup", "decrypted"],
    buildAvailable: true,
    legalSourceHint: "PC copy of Slime Rancher (any version, Steam / GOG / Epic)",
    acceptedFormatsHint: "Folder, .zip, .7z, macOS .app, or PC/GOG .exe",
    needsSecondaryInput: false,
    secondaryInputHint: null,
    defaultWuhbFilename: null,
    defaultWupFolderName: "SlimeRancher_WiiU",
    defaultDecryptedFolderName: "SlimeRancher_WiiU",
    legalBlockers: [],
  },
};

const FALLBACK_GAME_ENTRIES: Record<StandaloneGameId, GameEntry> = {
  "minecraft-wiiu": {
    id: "minecraft-wiiu",
    slug: "minecraft",
    title: "Minecraft: Wii U Edition",
    subtitle: "DualScreen Co-op · 1080p",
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
    subtitle: "Wii U Port · Local 1v1 · 1080p",
    version: "Build 127 v55",
    titleId: "000500001337B001",
    status: "ready",
    statusLabel: "Ready",
    accentHex: "#F87171",
    coverUrl: "./covers/buckshot-cover.webp",
    summary: "",
    packages: [],
  },
  "slime-rancher": {
    id: "slime-rancher",
    slug: "slime",
    title: "Slime Rancher",
    subtitle: "v45",
    version: "v45",
    titleId: "0005000021000002",
    status: "ready",
    statusLabel: "Ready",
    accentHex: "#db2777",
    coverUrl: "./covers/slime-cover.webp",
    summary: "",
    packages: [],
  },
};

const STANDALONE_TITLES: Record<StandaloneGameId, string> = {
  "minecraft-wiiu": "Minecraft Wii U Builder",
  "buckshot-roulette": "Buckshot Roulette Wii U Builder",
  "slime-rancher": "Slime Rancher Wii U Builder",
};

function parseStandaloneGameId(raw: string): StandaloneGameId | null {
  const normalized = raw.trim().toLowerCase();
  if (normalized === "slime-rancher" || normalized === "slime") {
    return "slime-rancher";
  }
  if (normalized === "buckshot-roulette" || normalized === "buckshot") {
    return "buckshot-roulette";
  }
  if (normalized === "minecraft-wiiu" || normalized === "minecraft") {
    return "minecraft-wiiu";
  }
  return null;
}

function resolveGameId(): StandaloneGameId {
  const fromEnv = parseStandaloneGameId(import.meta.env.VITE_GAME_ID ?? "");
  if (fromEnv) return fromEnv;
  if (typeof window !== "undefined") {
    const fromParam = parseStandaloneGameId(
      new URLSearchParams(window.location.search).get("game") ?? "",
    );
    if (fromParam) return fromParam;
  }
  return "minecraft-wiiu";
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
  const tRef = useRef(t);
  useEffect(() => {
    tRef.current = t;
  }, [t]);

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

  const [coverBroken, setCoverBroken] = useState<boolean>(false);
  const [draft, setDraft] = useState<ByoaGameDraft>(() =>
    createEmptyByoaDraft(FALLBACK_BYOA_GAMES[gameId]),
  );
  const [activeBuild, setActiveBuild] = useState<ActiveByoaBuild | null>(null);
  const [buildProgress, setBuildProgress] = useState<ByoaBuildProgress | null>(
    null,
  );
  const [latestCompleted, setLatestCompleted] =
    useState<ByoaHistoryItem | null>(null);

  const [toast, setToast] = useState<ToastMessage | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  // Synchronous build mutex & async event tracking refs
  const buildLockRef = useRef<boolean>(false);
  const activeBuildGameIdRef = useRef<string | null>(null);
  const byoaLastActivePhaseRef = useRef<string | null>(null);
  const byoaCancelRequestedRef = useRef<boolean>(false);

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
          showToast(tRef.current.toastExternalLinkFailed, "error"),
        );
      } else {
        window.open(url, "_blank", "noopener,noreferrer");
      }
    },
    [inTauri, showToast],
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

  // Notify user when OS window close is blocked during an active build
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen("parhelio-close-blocked", () => {
      if (!active) return;
      showToast(tRef.current.toastFinishBeforeClose, "warning");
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

  // Listen for live progress events (filtered to the active build's gameId)
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen<ByoaBuildProgress>("byoa-progress", (event) => {
      if (!active) return;
      const expectedId = activeBuildGameIdRef.current;
      if (!expectedId || event.payload.gameId !== expectedId) return;
      if (!TERMINAL_BYOA_PHASES.has(event.payload.phase)) {
        byoaLastActivePhaseRef.current = event.payload.phase;
      }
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
            return list[0]?.id ?? "";
          });
        } else {
          setDrives([]);
        }
      } catch (err) {
        console.error("list_drives failed:", err);
        if (!silent) {
          showToast(tRef.current.toastDrivesFailed, "warning");
        }
      } finally {
        scanningDrives.current = false;
        setLoadingDrives(false);
      }
    },
    [inTauri, showToast],
  );

  // Poll drives like StandaloneAcnhApp so SD changes & otp.bin auto-discovery stay live
  useEffect(() => {
    if (!inTauri || isBuilding || ejectingDrive) return;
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
  }, [inTauri, isBuilding, ejectingDrive, refreshDrives]);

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
        showToast(tRef.current.toastOpenFolderDesktopOnly(path), "info");
        return;
      }
      try {
        await invoke("open_folder", { path });
      } catch (err) {
        showToast(tRef.current.toastOpenFolderFailed(String(err)), "error");
      }
    },
    [inTauri, showToast],
  );

  const handlePickFolder = useCallback(async () => {
    if (!inTauri) {
      showToast(tRef.current.toastFolderPickerDesktopOnly, "info");
      return;
    }
    try {
      const picked = await openDialog({
        directory: true,
        multiple: false,
        title: tRef.current.folderTitle,
      });
      if (typeof picked === "string" && picked.trim()) {
        setFolderPath(picked);
        setTargetMode("folder");
      }
    } catch (err) {
      showToast(tRef.current.toastFolderPickerFailed(String(err)), "error");
    }
  }, [inTauri, showToast]);

  const handleEjectDrive = useCallback(
    async (drive: DriveInfo | null) => {
      if (!drive) return;
      if (!inTauri) {
        showToast(tRef.current.toastEjectDesktopOnly, "info");
        return;
      }
      if (isBuildingRef.current) {
        showToast(tRef.current.toastFinishBeforeEject, "warning");
        return;
      }
      setEjectingDrive(true);
      try {
        const ejectedLabel = await invoke<string>("eject_drive", {
          mountPath: drive.mountPath,
        });
        showToast(
          tRef.current.toastEjected(ejectedLabel || drive.name),
          "success",
        );
        await refreshDrives(true);
      } catch (err) {
        showToast(tRef.current.toastEjectFailed(String(err)), "error");
      } finally {
        setEjectingDrive(false);
      }
    },
    [inTauri, refreshDrives, showToast],
  );

  const handleStartBuild = useCallback(
    async (
      targetGame: GameEntry,
      info: ByoaGameInfo,
      outputFormat: ByoaOutputFormat,
      overrideTargetMode?: TargetMode,
    ) => {
      if (!inTauri) {
        showToast(tRef.current.byoaDesktopOnly, "info");
        return;
      }
      if (buildLockRef.current || isBuildingRef.current) return;
      const buildTargetMode = overrideTargetMode ?? targetMode;
      const buildTargetPath = (
        buildTargetMode === "sd_auto"
          ? selectedDrive?.mountPath ?? ""
          : folderPath
      ).trim();
      if (!buildTargetPath) {
        showToast(tRef.current.toastSelectTargetFirst, "warning");
        return;
      }
      if (!draft.inputPath.trim()) return;

      const keyPayload = resolveByoaKeyPayload(info.id, outputFormat, draft);
      if (
        outputFormat === "wup" &&
        !isKeylessByoaGame(info.id) &&
        !keyPayload.keysPath &&
        !keyPayload.wiiuCommonKeyHex
      ) {
        showToast(tRef.current.byoaWiiuKeyHint, "warning");
        return;
      }

      buildLockRef.current = true;
      const writtenDriveMount =
        buildTargetMode === "sd_auto" ? buildTargetPath : null;
      const previewDest =
        buildByoaDestinationPreview(
          targetGame.slug,
          info,
          outputFormat,
          buildTargetMode,
          buildTargetPath,
        ) || buildTargetPath;

      byoaCancelRequestedRef.current = false;
      activeBuildGameIdRef.current = targetGame.id;
      byoaLastActivePhaseRef.current = "inspecting";

      setLatestCompleted(null);
      setActiveBuild({
        gameId: targetGame.id,
        gameTitle: targetGame.title,
        gameAccent: targetGame.accentHex,
        outputFormat,
        targetMode: buildTargetMode,
        targetPath: previewDest,
        writtenDriveMount,
        cancelling: false,
        startedAt: Date.now(),
      });
      setBuildProgress({
        gameId: targetGame.id,
        phase: "inspecting",
        percent: 1,
        currentStep: 1,
        totalSteps: 4,
        bytesDone: 0,
        bytesTotal: 0,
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
        wiiuCommonKeyHex: keyPayload.wiiuCommonKeyHex,
        keysPath: keyPayload.keysPath,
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
          targetMode: buildTargetMode,
          state: "done",
          destinationPath: result.destinationPath,
          writtenDriveMount,
          bytesWritten: result.bytesWritten,
          filesWritten: result.filesWritten,
          elapsedMs: result.elapsedMs,
          verifiedSha256: result.verifiedSha256,
          warnings: result.warnings,
          summary: result.summary,
          finishedAt: Date.now(),
        });
        showToast(tRef.current.byoaBuildSuccessToast, "success");
        if (buildTargetMode === "sd_auto") {
          void refreshDrives(true);
        }
      } catch (err) {
        const msg = String(err);
        const msgLower = msg.toLowerCase();
        const cancelled =
          byoaCancelRequestedRef.current ||
          msgLower.includes("(cancelled)") ||
          msgLower.includes("operation cancelled");
        if (cancelled) {
          setLatestCompleted({
            id: `${targetGame.id}-${Date.now()}`,
            gameId: targetGame.id,
            gameTitle: targetGame.title,
            gameAccent: targetGame.accentHex,
            outputFormat,
            targetMode: buildTargetMode,
            state: "cancelled",
            finishedAt: Date.now(),
          });
          showToast(tRef.current.byoaBuildCancelledToast, "warning");
        } else {
          setLatestCompleted({
            id: `${targetGame.id}-${Date.now()}`,
            gameId: targetGame.id,
            gameTitle: targetGame.title,
            gameAccent: targetGame.accentHex,
            outputFormat,
            targetMode: buildTargetMode,
            state: "error",
            failedPhase: byoaLastActivePhaseRef.current,
            errorMessage: sanitizeUserPaths(msg),
            finishedAt: Date.now(),
          });
          showToast(tRef.current.byoaBuildErrorToast, "error");
        }
      } finally {
        buildLockRef.current = false;
        activeBuildGameIdRef.current = null;
        byoaCancelRequestedRef.current = false;
        setActiveBuild(null);
        setBuildProgress(null);
      }
    },
    [
      inTauri,
      selectedDrive,
      folderPath,
      draft,
      targetMode,
      showToast,
      refreshDrives,
    ],
  );

  const handleCancelBuild = useCallback(async () => {
    if (!inTauri || !activeBuild || activeBuild.cancelling) return;
    byoaCancelRequestedRef.current = true;
    setActiveBuild((prev) => (prev ? { ...prev, cancelling: true } : null));
    try {
      await invoke("byoa_cancel");
    } catch (err) {
      console.error("byoa_cancel failed:", err);
      byoaCancelRequestedRef.current = false;
      setActiveBuild((prev) => (prev ? { ...prev, cancelling: false } : null));
    }
  }, [inTauri, activeBuild]);

  const game = useMemo(() => {
    const found =
      catalog.games.find((g) => g.id === gameId) ??
      FALLBACK_GAME_ENTRIES[gameId];
    if (found.id !== "slime-rancher") return found;
    const cleanVersion = found.version.trim().split(/[\s_-]+/)[0] || "v45";
    const cleanSubtitle = found.subtitle
      .split("·")
      .map((part) => {
        const trimmed = part.trim();
        return /^v\d+\s+/i.test(trimmed) ? trimmed.split(/\s+/)[0] : trimmed;
      })
      .filter(Boolean)
      .join(" · ");
    return {
      ...found,
      version: cleanVersion,
      subtitle: cleanSubtitle || cleanVersion,
      accentHex: "#db2777",
    };
  }, [catalog.games, gameId]);

  const byoaInfo = useMemo(
    () =>
      byoaGames.find((b) => b.id === gameId) ?? FALLBACK_BYOA_GAMES[gameId],
    [byoaGames, gameId],
  );

  // Always use the local bundled cover directly — zero remote image flash!
  const bundledCoverUrl = `./covers/${game.slug}-cover.webp`;

  return (
    <div
      className={`app-shell acnh-standalone-shell byoa-etcher-root byoa-theme-${game.slug}`}
    >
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

      <main className="acnh-standalone-main">
        <ByoaModal
          mode="standalone"
          game={game}
          byoaInfo={byoaInfo}
          coverUrl={bundledCoverUrl}
          coverBroken={coverBroken}
          onCoverError={() => setCoverBroken(true)}
          inTauri={inTauri}
          t={t}
          drives={drives}
          loadingDrives={loadingDrives}
          onRefreshDrives={refreshDrives}
          targetMode={targetMode}
          onTargetModeChange={setTargetMode}
          selectedDriveId={selectedDriveId}
          onSelectDrive={setSelectedDriveId}
          folderPath={folderPath}
          resolvedTargetPath={resolvedTargetPath}
          selectedDrive={selectedDrive}
          onPickTargetFolder={() => void handlePickFolder()}
          draft={draft}
          onUpdateDraft={setDraft}
          activeBuild={activeBuild}
          buildProgress={buildProgress}
          latestCompleted={latestCompleted}
          onDismissCompleted={() => setLatestCompleted(null)}
          donations={catalog.donations}
          ejectingDrive={ejectingDrive}
          onStartBuild={(g, info, fmt, mode) =>
            void handleStartBuild(g, info, fmt, mode)
          }
          onCancelBuild={() => void handleCancelBuild()}
          onClose={() => {}}
          onOpenFolder={(p) => void handleOpenFolder(p)}
          onEjectDrive={(d) => void handleEjectDrive(d)}
          onOpenExternalUrl={openExternalUrl}
          onShowToast={showToast}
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
