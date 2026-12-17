import { openUrl } from "@tauri-apps/plugin-opener";
import { SupportLinks } from "../../shared/SupportLinks";
import ByoaModal, {
  byoaPhaseLabel,
  formatByoaOutputShort,
} from "./ByoaModal";
import { catalogRefreshMs, fetchLatestCatalog, initialCatalog } from "./catalog";
import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  AlertTriangle,
  Check,
  CheckCircle2,
  Clock,
  Coffee,
  Copy,
  ExternalLink,
  Folder,
  FolderOpen,
  Gamepad2,
  Globe,
  Hammer,
  HardDrive,
  Loader2,
  Moon,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Sun,
  Trash2,
  Unplug,
  X,
} from "lucide-react";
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

type CatalogFilter = "all" | "ready" | "wip";

interface ToastMessage {
  id: number;
  tone: "info" | "success" | "warning" | "error";
  text: string;
}

interface CompletionModalState {
  title: string;
  path: string;
  summary: string;
  sha256?: string | null;
  canEject: boolean;
}

const APP_VERSION = "1.3.0";
const bundledCovers = new Set(["minecraft", "buckshot", "slime", "acnh"]);

const PREVIEW_BYOA_GAMES: ByoaGameInfo[] = [
  {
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
    acceptedFormatsHint: ".wua, Loadiine folder, .zip, WUP",
    needsSecondaryInput: true,
    secondaryInputHint: "Update v688 folder/ZIP (optional for merged .wua)",
    defaultWuhbFilename: "Minecraft.WiiU.wuhb",
    defaultWupFolderName: "Minecraft_WiiU",
    defaultDecryptedFolderName: "Minecraft_WiiU-Decrypted",
    legalBlockers: [],
  },
  {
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
    secondaryInputHint: "Optional locally compiled clean-room .rpx",
    defaultWuhbFilename: "BuckshotRoulette.wuhb",
    defaultWupFolderName: "BuckshotRoulette_WiiU",
    defaultDecryptedFolderName: "BuckshotRoulette_WiiU-Decrypted",
    legalBlockers: [],
  },
  {
    id: "slime-rancher",
    slug: "slime",
    title: "Slime Rancher",
    subtitle: "v45 NoLog · Unity 5.6.5p4 · Core 2 SIMD",
    portVersion: "v45 NoLog",
    titleId: "0005000021000002",
    accentHex: "#FB7185",
    supportedOutputs: ["wup", "decrypted"],
    buildAvailable: false,
    legalSourceHint: "Legal PC copy of Slime Rancher v1.2.2 (Steam / GOG)",
    acceptedFormatsHint: "Folder, SlimeRancher_Data, .zip, GOG .exe",
    needsSecondaryInput: false,
    secondaryInputHint: "Optional retail Wii U Unity 5.6.5p4 donor dump",
    defaultWuhbFilename: null,
    defaultWupFolderName: "SlimeRancher_WiiU_NoLog",
    defaultDecryptedFolderName: "SlimeRancher_WiiU_NoLog-Decrypted",
    legalBlockers: [
      "Proprietary Unity 5.6.5p4 Wii U / Nintendo Cafe SDK runtime & GX2 shader compiler cannot be hosted.",
    ],
  },
];

function createEmptyDraft(byoaInfo: ByoaGameInfo | null): ByoaGameDraft {
  return {
    inputPath: "",
    extraInputs: [],
    patchPackPath: "",
    commonKeyHex: "",
    keysPath: "",
    selectedOutput: byoaInfo?.supportedOutputs[0] ?? "wuhb",
    inspection: null,
    inspectError: null,
  };
}

function joinDisplayPath(base: string, suffix: string): string {
  const cleanBase = base.replace(/[\\/]+$/, "");
  const sep = cleanBase.includes("\\") && !cleanBase.includes("/") ? "\\" : "/";
  const normalizedSuffix = suffix.replace(/\//g, sep).replace(/^[\\/]+/, "");
  return `${cleanBase}${sep}${normalizedSuffix}`;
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

export default function App() {
  const inTauri = useMemo(() => isTauriRuntime(), []);

  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);
  const [locale, setLocale] = useState<Locale>(detectInitialLocale);
  const t = TRANSLATIONS[locale];

  const [catalog, setCatalog] = useState(initialCatalog);
  const catalogRef = useRef(catalog);
  const refreshInProgress = useRef(false);
  const [catalogLoading, setCatalogLoading] = useState(false);

  const [byoaGames, setByoaGames] = useState<ByoaGameInfo[]>(
    inTauri ? [] : PREVIEW_BYOA_GAMES,
  );

  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [loadingDrives, setLoadingDrives] = useState<boolean>(false);
  const [targetMode, setTargetMode] = useState<TargetMode>("sd_auto");
  const [selectedDriveId, setSelectedDriveId] = useState<string>("");
  const [folderPath, setFolderPath] = useState("");
  const scanningDrives = useRef(false);

  const [filter, setFilter] = useState<CatalogFilter>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});
  const [copiedTitleId, setCopiedTitleId] = useState<string | null>(null);
  const [installedPkgIds, setInstalledPkgIds] = useState<Set<string>>(
    () => new Set(),
  );

  // Persistent BYOA state lifted into App.tsx so closing the modal NEVER loses files or background builds!
  const [openModalGameId, setOpenModalGameId] = useState<string | null>(null);
  const openModalGameIdRef = useRef<string | null>(null);
  useEffect(() => {
    openModalGameIdRef.current = openModalGameId;
  }, [openModalGameId]);

  const [draftsByGame, setDraftsByGame] = useState<
    Record<string, ByoaGameDraft>
  >({});
  const [activeBuild, setActiveBuild] = useState<ActiveByoaBuild | null>(null);
  const [buildProgress, setBuildProgress] = useState<ByoaBuildProgress | null>(
    null,
  );
  const [buildHistory, setBuildHistory] = useState<ByoaHistoryItem[]>([]);
  const [modalCompletedByGame, setModalCompletedByGame] = useState<
    Record<string, ByoaHistoryItem | null>
  >({});

  const [completionModal, setCompletionModal] =
    useState<CompletionModalState | null>(null);
  const [ejectingDrive, setEjectingDrive] = useState<boolean>(false);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const toastTimerRef = useRef<number | null>(null);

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
      // ignore
    }
  }, [theme]);

  useEffect(() => {
    document.documentElement.lang = locale;
    saveLocale(locale);
  }, [locale]);

  useEffect(() => {
    if (!completionModal) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setCompletionModal(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [completionModal]);

  // Load registered BYOA builders from Rust (automatically includes any external builder like ACNH!)
  useEffect(() => {
    if (!inTauri) return;
    invoke<ByoaGameInfo[]>("byoa_list_games")
      .then((list) => {
        if (Array.isArray(list)) {
          setByoaGames(list);
        }
      })
      .catch((err) => console.warn("byoa_list_games failed:", err));
  }, [inTauri]);

  const byoaMap = useMemo(() => {
    const map = new Map<string, ByoaGameInfo>();
    for (const info of byoaGames) {
      map.set(info.id, info);
    }
    return map;
  }, [byoaGames]);

  // Permanently mounted global BYOA progress listener so background builds stay live even when modal is closed!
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
    if (refreshInProgress.current) return;
    refreshInProgress.current = true;
    setCatalogLoading(true);
    try {
      const latest = await fetchLatestCatalog(inTauri, catalogRef.current);
      if (latest && latest !== catalogRef.current) {
        catalogRef.current = latest;
        setCatalog(latest);
      }
      return Boolean(latest);
    } catch (err) {
      console.warn("Catalog refresh failed:", err);
      return false;
    } finally {
      refreshInProgress.current = false;
      setCatalogLoading(false);
    }
  }, [inTauri]);

  useEffect(() => {
    const refresh = () => {
      void loadCatalog();
    };
    const refreshWhileVisible = () => {
      if (!document.hidden) refresh();
    };
    refresh();
    const timer = window.setInterval(refreshWhileVisible, catalogRefreshMs);
    window.addEventListener("online", refresh);
    window.addEventListener("focus", refreshWhileVisible);
    document.addEventListener("visibilitychange", refreshWhileVisible);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("online", refresh);
      window.removeEventListener("focus", refreshWhileVisible);
      document.removeEventListener("visibilitychange", refreshWhileVisible);
    };
  }, [loadCatalog]);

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

  const isBuilding = activeBuild !== null;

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

  const refreshInstalled = useCallback(async () => {
    if (!inTauri || !resolvedTargetPath.trim()) {
      setInstalledPkgIds(new Set());
      return;
    }
    try {
      const ids = await invoke<string[]>("check_installed", {
        targetPath: resolvedTargetPath,
        targetMode,
      });
      setInstalledPkgIds(new Set(ids));
    } catch {
      setInstalledPkgIds(new Set());
    }
  }, [inTauri, resolvedTargetPath, targetMode]);

  useEffect(() => {
    void refreshInstalled();
  }, [refreshInstalled]);

  // Catalog filtering
  const catalogCounts = useMemo(() => {
    const ready = catalog.games.filter((g) => {
      const info = byoaMap.get(g.id);
      return info ? info.buildAvailable : false;
    }).length;
    const wip = catalog.games.length - ready;
    return { all: catalog.games.length, ready, wip };
  }, [catalog.games, byoaMap]);

  const filteredGames = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return catalog.games.filter((game) => {
      const info = byoaMap.get(game.id);
      const isReady = info ? info.buildAvailable : false;
      if (filter === "ready" && !isReady) return false;
      if (filter === "wip" && isReady) return false;
      if (!q) return true;
      return (
        game.title.toLowerCase().includes(q) ||
        game.subtitle.toLowerCase().includes(q) ||
        game.titleId.toLowerCase().includes(q) ||
        game.summary.toLowerCase().includes(q) ||
        game.version.toLowerCase().includes(q)
      );
    });
  }, [catalog.games, byoaMap, filter, searchQuery]);

  // Host OS actions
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
          if (switchToFolderMode && targetMode === "sd_auto") {
            setTargetMode("folder");
          }
        }
      } catch (err) {
        showToast(t.toastFolderPickerFailed(String(err)), "error");
      }
    },
    [inTauri, showToast, t, targetMode],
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
        setCompletionModal((prev) =>
          prev ? { ...prev, canEject: false } : null,
        );
        await refreshDrives(true);
      } catch (err) {
        showToast(t.toastEjectFailed(String(err)), "error");
      } finally {
        setEjectingDrive(false);
      }
    },
    [inTauri, isBuilding, refreshDrives, showToast, t],
  );

  const handleCopyTitleId = useCallback((titleId: string) => {
    if (navigator.clipboard) {
      navigator.clipboard.writeText(titleId).catch(() => {});
    }
    setCopiedTitleId(titleId);
    window.setTimeout(() => {
      setCopiedTitleId((prev) => (prev === titleId ? null : prev));
    }, 1500);
  }, []);

  // Lifted BYOA draft updater
  const updateDraftForGame = useCallback(
    (gameId: string, updater: (prev: ByoaGameDraft) => ByoaGameDraft) => {
      setDraftsByGame((prev) => {
        const current =
          prev[gameId] ?? createEmptyDraft(byoaMap.get(gameId) ?? null);
        return {
          ...prev,
          [gameId]: updater(current),
        };
      });
    },
    [byoaMap],
  );

  // Start a persistent BYOA build (runs cleanly even if the user closes/minimizes the modal!)
  const handleStartBuild = useCallback(
    async (
      game: GameEntry,
      byoaInfo: ByoaGameInfo,
      outputFormat: ByoaOutputFormat,
    ) => {
      if (!inTauri) {
        showToast(t.byoaDesktopOnly, "info");
        return;
      }
      if (activeBuild) {
        showToast(t.activityOtherBuildBusy, "warning");
        return;
      }
      if (!resolvedTargetPath.trim()) {
        showToast(t.toastSelectTargetFirst, "warning");
        return;
      }
      const draft = draftsByGame[game.id] ?? createEmptyDraft(byoaInfo);
      if (!draft.inputPath.trim()) return;

      const buildTargetMode = targetMode;
      const buildTargetPath = resolvedTargetPath;
      const canEjectAfter =
        buildTargetMode === "sd_auto" && Boolean(selectedDrive?.isRemovable);

      setModalCompletedByGame((prev) => ({ ...prev, [game.id]: null }));
      setCompletionModal(null);
      setActiveBuild({
        gameId: game.id,
        gameTitle: game.title,
        gameAccent: game.accentHex,
        outputFormat,
        targetMode: buildTargetMode,
        targetPath: buildTargetPath,
        startedAt: Date.now(),
      });
      setBuildProgress({
        gameId: game.id,
        phase: "inspecting",
        percent: 1,
        currentStep: 1,
        totalSteps: 4,
        bytesDone: 0,
        bytesTotal: draft.inspection?.estimatedOutputBytes ?? 0,
        currentFile: "",
        message: t.byoaPhaseInspecting,
      });

      const request: ByoaBuildRequest = {
        gameId: byoaInfo.id,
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
        const historyItem: ByoaHistoryItem = {
          id: `${game.id}-${Date.now()}`,
          gameId: game.id,
          gameTitle: game.title,
          gameAccent: game.accentHex,
          outputFormat: result.outputFormat,
          state: "done",
          destinationPath: result.destinationPath,
          bytesWritten: result.bytesWritten,
          filesWritten: result.filesWritten,
          elapsedMs: result.elapsedMs,
          verifiedSha256: result.verifiedSha256,
          summary: result.summary,
          finishedAt: Date.now(),
        };
        setBuildHistory((prev) => [historyItem, ...prev.slice(0, 14)]);
        showToast(t.byoaBuildSuccessToast, "success");

        if (openModalGameIdRef.current === game.id) {
          setModalCompletedByGame((prev) => ({
            ...prev,
            [game.id]: historyItem,
          }));
        } else {
          setCompletionModal({
            title: game.title,
            path: result.destinationPath,
            summary: result.summary,
            sha256: result.verifiedSha256,
            canEject: canEjectAfter,
          });
        }

        void refreshInstalled();
        if (buildTargetMode === "sd_auto") {
          void refreshDrives(true);
        }
      } catch (err) {
        const msg = String(err);
        const cancelled = msg.toLowerCase().includes("cancel");
        const historyItem: ByoaHistoryItem = {
          id: `${game.id}-${Date.now()}`,
          gameId: game.id,
          gameTitle: game.title,
          gameAccent: game.accentHex,
          outputFormat,
          state: cancelled ? "cancelled" : "error",
          errorMessage: cancelled ? undefined : msg,
          finishedAt: Date.now(),
        };
        setBuildHistory((prev) => [historyItem, ...prev.slice(0, 14)]);
        if (cancelled) {
          showToast(t.byoaBuildCancelledToast, "warning");
        } else {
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
      draftsByGame,
      targetMode,
      selectedDrive,
      showToast,
      t,
      refreshInstalled,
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

  const activeModalGame = useMemo(
    () =>
      openModalGameId
        ? catalog.games.find((g) => g.id === openModalGameId) ?? null
        : null,
    [catalog.games, openModalGameId],
  );

  const activePercent = buildProgress
    ? Math.min(100, Math.max(0, Math.round(buildProgress.percent)))
    : 0;

  return (
    <div className="app-shell">
      {/* Clean Top Toolbar (NO extra BYOA tab!) */}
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
              <span className="brand-name">Parhelio Launcher</span>
              <span className="version-pill">v{APP_VERSION}</span>
              {!inTauri && (
                <span className="preview-pill">{t.browserPreview}</span>
              )}
            </div>
            <span className="brand-sub">{t.byoaEyebrow}</span>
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

      {/* Main Two-Column Workspace */}
      <main className="workspace">
        {/* LEFT/PRIMARY COLUMN: Unified Game Library */}
        <section className="catalog-pane">
          <div className="catalog-heading-row">
            <div className="library-heading">
              <span>{t.libraryEyebrow}</span>
              <h1>{t.libraryHeading}</h1>
            </div>
            <button
              type="button"
              className="icon-btn"
              aria-label={t.refreshCatalog}
              title={t.refreshCatalog}
              disabled={catalogLoading}
              onClick={async () => {
                if ((await loadCatalog()) === false) {
                  showToast(t.catalogRefreshFailed, "warning");
                }
              }}
            >
              <RefreshCw
                size={16}
                className={catalogLoading ? "spin" : undefined}
              />
            </button>
          </div>

          <div className="catalog-toolbar">
            <div
              className="filter-pills"
              role="tablist"
              aria-label={t.filterAria}
            >
              <button
                type="button"
                role="tab"
                aria-selected={filter === "all"}
                className={`filter-pill ${filter === "all" ? "is-active" : ""}`}
                onClick={() => setFilter("all")}
              >
                <span>{t.filterAll}</span>
                <span className="pill-num">{catalogCounts.all}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={filter === "ready"}
                className={`filter-pill ${filter === "ready" ? "is-active" : ""}`}
                onClick={() => setFilter("ready")}
              >
                <span>{t.filterReady}</span>
                <span className="pill-num">{catalogCounts.ready}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={filter === "wip"}
                className={`filter-pill ${filter === "wip" ? "is-active" : ""}`}
                onClick={() => setFilter("wip")}
              >
                <span>{t.filterWip}</span>
                <span className="pill-num">{catalogCounts.wip}</span>
              </button>
            </div>

            <div className="search-wrap">
              <Search size={14} className="search-icon" aria-hidden="true" />
              <input
                type="text"
                aria-label={t.searchAria}
                className={`search-input ${searchQuery ? "has-value" : ""}`}
                placeholder={t.searchPlaceholder}
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
              />
              {searchQuery && (
                <button
                  type="button"
                  className="search-clear"
                  onClick={() => setSearchQuery("")}
                  aria-label={t.clearSearchAria}
                >
                  <X size={13} />
                </button>
              )}
            </div>
          </div>

          <div className="catalog-scroll">
            {filteredGames.length === 0 ? (
              <div className="catalog-empty">
                <Gamepad2 size={22} />
                <span>{t.noSearchResults(searchQuery)}</span>
              </div>
            ) : (
              <div className="game-list">
                {filteredGames.map((game) => {
                  const byoaInfo = byoaMap.get(game.id) ?? null;
                  const isThisBuilding = activeBuild?.gameId === game.id;
                  const isInstalled = game.packages.some((p) =>
                    installedPkgIds.has(p.id),
                  );
                  const builtInSession = buildHistory.some(
                    (h) => h.gameId === game.id && h.state === "done",
                  );

                  const localCover = bundledCovers.has(game.slug)
                    ? "./covers/" + game.slug + "-cover.webp"
                    : "";
                  const coverUrl = failedCovers[game.coverUrl]
                    ? localCover
                    : game.coverUrl;
                  const coverBroken = !coverUrl || failedCovers[coverUrl];

                  return (
                    <article
                      key={game.id}
                      className={`game-card ${isThisBuilding ? "is-queued" : ""}`}
                      style={
                        {
                          "--game-accent": game.accentHex,
                        } as React.CSSProperties
                      }
                    >
                      {/* Cover Art */}
                      <div className="game-cover-wrap">
                        {!coverBroken ? (
                          <img
                            src={coverUrl}
                            alt={game.title}
                            className="game-cover-img"
                            loading="lazy"
                            onError={() =>
                              setFailedCovers((prev) => ({
                                ...prev,
                                [coverUrl]: true,
                              }))
                            }
                          />
                        ) : (
                          <div className="game-cover-fallback">
                            <Gamepad2 size={28} />
                            <span>{game.title}</span>
                          </div>
                        )}
                      </div>

                      {/* Card Body */}
                      <div className="game-body">
                        <div className="game-header-row">
                          <div className="game-title-group">
                            <h2 className="game-title">{game.title}</h2>
                            <span className="game-version-pill">
                              {game.version}
                            </span>
                          </div>

                          <button
                            type="button"
                            className="title-id-pill mono"
                            onClick={() => handleCopyTitleId(game.titleId)}
                            title={t.copyTitleIdHint}
                          >
                            <span>{game.titleId}</span>
                            {copiedTitleId === game.titleId ? (
                              <Check size={11} className="ok-icon" />
                            ) : (
                              <Copy size={11} />
                            )}
                          </button>
                        </div>

                        <p className="game-byoa-sub">{game.subtitle}</p>

                        {/* Inline Live Build Progress inside Card when running in background */}
                        {isThisBuilding && buildProgress ? (
                          <div className="card-live-row">
                            <div className="card-live-progress">
                              <div className="card-live-top">
                                <span className="card-live-phase">
                                  <Loader2 size={11} className="spin" />
                                  <span>
                                    {byoaPhaseLabel(buildProgress.phase, t)}
                                  </span>
                                </span>
                                <span className="mono card-live-pct">
                                  {activePercent}%
                                </span>
                              </div>
                              <div className="progress-track">
                                <div
                                  className="progress-fill is-extracting"
                                  style={{ width: `${activePercent}%` }}
                                />
                              </div>
                            </div>

                            <button
                              type="button"
                              className="install-now-btn"
                              onClick={() => setOpenModalGameId(game.id)}
                            >
                              <Loader2 size={14} className="spin" />
                              <span>{t.cardBuildingBtn(activePercent)}</span>
                            </button>
                          </div>
                        ) : (
                          <div className="game-footer">
                            <div className="format-col">
                              <div className="byoa-card-pills">
                                {byoaInfo ? (
                                  <>
                                    <span
                                      className={`byoa-tile-badge ${byoaInfo.buildAvailable ? "is-ready" : "is-blocked"}`}
                                    >
                                      {byoaInfo.buildAvailable
                                        ? t.byoaBadgeReady
                                        : t.byoaBadgeBlocked}
                                    </span>
                                    {byoaInfo.supportedOutputs.map((fmt) => (
                                      <span
                                        key={fmt}
                                        className={`fmt-chip is-${fmt}`}
                                      >
                                        {formatByoaOutputShort(fmt)}
                                      </span>
                                    ))}
                                  </>
                                ) : (
                                  <span className="byoa-tile-badge is-soon">
                                    <Clock size={10} />
                                    <span>{t.cardComingSoon}</span>
                                  </span>
                                )}
                              </div>

                              <small
                                className="install-hint mono"
                                title={
                                  byoaInfo?.acceptedFormatsHint ?? game.summary
                                }
                              >
                                {byoaInfo?.acceptedFormatsHint ??
                                  t.byoaGameGuides[game.id]?.versions ??
                                  game.summary}
                              </small>
                            </div>

                            <div className="game-actions">
                              {(builtInSession || isInstalled) && (
                                <span className="downloaded-label">
                                  <CheckCircle2 size={14} />
                                  {builtInSession
                                    ? t.cardBuiltBadge
                                    : t.cardInstalledBadge}
                                </span>
                              )}

                              <button
                                type="button"
                                className={
                                  byoaInfo?.buildAvailable
                                    ? "install-now-btn"
                                    : "queue-toggle-btn"
                                }
                                onClick={() => setOpenModalGameId(game.id)}
                              >
                                {byoaInfo?.buildAvailable ? (
                                  <>
                                    <Hammer size={14} />
                                    <span>{t.cardBuildFromCopy}</span>
                                  </>
                                ) : byoaInfo ? (
                                  <>
                                    <ShieldAlert size={14} />
                                    <span>{t.cardInspectCopy}</span>
                                  </>
                                ) : (
                                  <>
                                    <Clock size={14} />
                                    <span>{t.cardComingSoon}</span>
                                  </>
                                )}
                              </button>
                            </div>
                          </div>
                        )}
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </div>
        </section>

        {/* RIGHT/SIDEBAR COLUMN: Target SD/Folder + Persistent Build Activity */}
        <aside className="sidebar">
          {/* Card 1: Target SD / Folder */}
          {isBuilding ? (
            <section className="panel active-target">
              <HardDrive size={15} />
              <span className="mono truncate" title={resolvedTargetPath}>
                {resolvedTargetPath}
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
                  onClick={() =>
                    targetMode === "sd_auto" && setTargetMode("folder")
                  }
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
                                  className={`drive-radio ${isSelected ? "is-checked" : ""}`}
                                />
                                <span
                                  className="drive-name"
                                  title={drive.name}
                                >
                                  {drive.name}
                                </span>
                              </div>
                              <div className="drive-badges">
                                {drive.isLikelyWiiuSd && (
                                  <span className="badge-wiiu-sd">
                                    <ShieldCheck size={11} />
                                    {t.wiiuSdBadge}
                                  </span>
                                )}
                                {drive.fsType && (
                                  <span className="badge-fs">
                                    {drive.fsType}
                                  </span>
                                )}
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
                    <>
                      <div className="resolved-paths">
                        <div className="resolved-path-row">
                          <span className="path-tag is-wuhb">.wuhb</span>
                          <span
                            className="mono path-val"
                            title={joinDisplayPath(
                              selectedDrive.mountPath,
                              "wiiu/apps/",
                            )}
                          >
                            {joinDisplayPath(
                              selectedDrive.mountPath,
                              "wiiu/apps/",
                            )}
                          </span>
                        </div>
                        <div className="resolved-path-row">
                          <span className="path-tag is-wup">WUP</span>
                          <span
                            className="mono path-val"
                            title={joinDisplayPath(
                              selectedDrive.mountPath,
                              t.installGamePlaceholder,
                            )}
                          >
                            {joinDisplayPath(
                              selectedDrive.mountPath,
                              t.installGamePlaceholder,
                            )}
                          </span>
                        </div>
                      </div>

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
                    </>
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

                  <label className="decrypt-option">
                    <input
                      type="checkbox"
                      checked={targetMode === "decrypt"}
                      disabled={isBuilding}
                      aria-describedby="folder-output"
                      onChange={(event) =>
                        setTargetMode(
                          event.target.checked ? "decrypt" : "folder",
                        )
                      }
                    />
                    {t.decryptOption}
                  </label>
                  <p className="folder-explain" id="folder-output">
                    {targetMode === "decrypt"
                      ? t.decryptExplain
                      : t.folderExplain}
                  </p>
                </div>
              )}
            </section>
          )}

          {/* Card 2: Persistent Build Activity & History */}
          <section className="panel queue-panel">
            <div className="panel-header">
              <div className="panel-title">
                <Activity size={15} />
                <span>{t.activityPanelTitle}</span>
                {buildHistory.length > 0 && (
                  <span className="count-pill">{buildHistory.length}</span>
                )}
              </div>
              {buildHistory.length > 0 && !isBuilding && (
                <button
                  type="button"
                  className="ghost-mini-btn"
                  onClick={() => setBuildHistory([])}
                >
                  <Trash2 size={12} />
                  <span>{t.activityClearHistory}</span>
                </button>
              )}
            </div>

            {/* Active Background Build Card */}
            {activeBuild && buildProgress && (
              <div className="transfer-box is-extracting activity-live-card">
                <div className="activity-live-head">
                  <span
                    className="queue-dot"
                    style={{ backgroundColor: activeBuild.gameAccent }}
                  />
                  <strong className="truncate activity-live-title">
                    {activeBuild.gameTitle}
                  </strong>
                  <span className={`fmt-chip is-${activeBuild.outputFormat}`}>
                    {formatByoaOutputShort(activeBuild.outputFormat)}
                  </span>
                </div>

                <div className="transfer-top">
                  <span className="phase-pill is-extracting">
                    <Loader2 size={11} className="spin" />
                    <span>{byoaPhaseLabel(buildProgress.phase, t)}</span>
                  </span>
                  <span className="transfer-pct mono">{activePercent}%</span>
                </div>

                <div className="progress-track">
                  <div
                    className="progress-fill is-extracting"
                    style={{ width: `${activePercent}%` }}
                  />
                </div>

                <div className="transfer-file-line">
                  <span
                    className="mono truncate"
                    title={buildProgress.currentFile || buildProgress.message}
                  >
                    {buildProgress.currentFile || buildProgress.message}
                  </span>
                  {buildProgress.bytesTotal > 0 && (
                    <span className="mono muted nowrap">
                      {formatBytes(buildProgress.bytesDone, t)} /{" "}
                      {formatBytes(buildProgress.bytesTotal, t)}
                    </span>
                  )}
                </div>

                <div className="activity-live-actions">
                  <button
                    type="button"
                    className="secondary-btn"
                    onClick={() => setOpenModalGameId(activeBuild.gameId)}
                  >
                    <Hammer size={13} />
                    <span>{t.activityOpenProgress}</span>
                  </button>
                  <button
                    type="button"
                    className="secondary-btn is-danger-ghost"
                    onClick={() => void handleCancelBuild()}
                  >
                    <X size={13} />
                    <span>{t.activityCancel}</span>
                  </button>
                </div>
              </div>
            )}

            {/* History List or Empty State */}
            {buildHistory.length === 0 && !activeBuild ? (
              <div className="empty-queue">
                <span>{t.activityEmpty}</span>
              </div>
            ) : buildHistory.length > 0 ? (
              <div className="queue-list">
                {buildHistory.map((item) => (
                  <div
                    key={item.id}
                    className={`queue-item is-${item.state}`}
                  >
                    <span
                      className="queue-dot"
                      style={{ backgroundColor: item.gameAccent }}
                    />
                    <div className="queue-item-body">
                      <div className="queue-item-title" title={item.gameTitle}>
                        {item.gameTitle}
                      </div>
                      <div className="queue-item-meta">
                        <span className={`fmt-chip is-${item.outputFormat}`}>
                          {formatByoaOutputShort(item.outputFormat)}
                        </span>
                        {item.elapsedMs != null && (
                          <span className="mono">
                            {(item.elapsedMs / 1000).toFixed(1)}s
                          </span>
                        )}
                        {item.bytesWritten != null && item.bytesWritten > 0 && (
                          <span className="mono">
                            {formatBytes(item.bytesWritten, t)}
                          </span>
                        )}
                      </div>
                      {item.errorMessage && (
                        <div
                          className="queue-item-err"
                          title={item.errorMessage}
                        >
                          {item.errorMessage}
                        </div>
                      )}
                    </div>

                    <div className="queue-item-right">
                      {item.state === "done" && (
                        <CheckCircle2
                          size={15}
                          className="ok-icon"
                          aria-label={t.statusDone}
                        />
                      )}
                      {item.state === "done" && item.destinationPath && (
                        <button
                          type="button"
                          className="icon-mini-btn"
                          title={t.openFolder}
                          aria-label={t.openFolder}
                          onClick={() =>
                            void handleOpenFolder(item.destinationPath!)
                          }
                        >
                          <FolderOpen size={15} />
                        </button>
                      )}
                      {item.state === "error" && (
                        <AlertTriangle size={15} className="err-icon" />
                      )}
                    </div>
                  </div>
                ))}
              </div>
            ) : null}
          </section>
        </aside>
      </main>

      <footer className="preview-foot">
        {!inTauri && <a href="../#launcher">{t.backToLauncherPage}</a>}
        <SupportLinks
          label={t.supportLabel}
          links={catalog.donations}
          openExternal={inTauri ? openExternalUrl : undefined}
        />
      </footer>

      {/* Per-Game BYOA Build Modal */}
      {activeModalGame && (() => {
        const byoaInfo = byoaMap.get(activeModalGame.id) ?? null;
        const localCover = bundledCovers.has(activeModalGame.slug)
          ? "./covers/" + activeModalGame.slug + "-cover.webp"
          : "";
        const coverUrl = failedCovers[activeModalGame.coverUrl]
          ? localCover
          : activeModalGame.coverUrl;
        const coverBroken = !coverUrl || failedCovers[coverUrl];
        const draft =
          draftsByGame[activeModalGame.id] ?? createEmptyDraft(byoaInfo);

        return (
          <ByoaModal
            game={activeModalGame}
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
            onUpdateDraft={(updater) =>
              updateDraftForGame(activeModalGame.id, updater)
            }
            activeBuild={activeBuild}
            buildProgress={buildProgress}
            latestCompleted={modalCompletedByGame[activeModalGame.id] ?? null}
            onDismissCompleted={() =>
              setModalCompletedByGame((prev) => ({
                ...prev,
                [activeModalGame.id]: null,
              }))
            }
            donations={catalog.donations}
            ejectingDrive={ejectingDrive}
            onStartBuild={(g, info, fmt) => void handleStartBuild(g, info, fmt)}
            onCancelBuild={() => void handleCancelBuild()}
            onClose={() => setOpenModalGameId(null)}
            onOpenFolder={(p) => void handleOpenFolder(p)}
            onEjectDrive={(d) => void handleEjectDrive(d)}
            onOpenExternalUrl={openExternalUrl}
            onShowToast={showToast}
          />
        );
      })()}

      {/* Minimalist Background Build Completion Modal (shown when build completes while minimized) */}
      {completionModal && (
        <div
          className="modal-backdrop"
          role="dialog"
          aria-modal="true"
          aria-labelledby="completion-modal-title"
          onClick={() => setCompletionModal(null)}
        >
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <div className="modal-title-wrap">
                <span className="modal-check-icon" aria-hidden="true">
                  <CheckCircle2 size={20} />
                </span>
                <h2 id="completion-modal-title" className="modal-title">
                  {t.byoaBuildSuccessToast}
                </h2>
              </div>
              <button
                type="button"
                className="icon-mini-btn"
                onClick={() => setCompletionModal(null)}
                aria-label={t.modalClose}
              >
                <X size={15} />
              </button>
            </div>

            <p className="modal-summary">
              <strong>{completionModal.title}</strong> — {completionModal.summary}
            </p>
            <div className="modal-path mono" title={completionModal.path}>
              {completionModal.path}
            </div>
            {completionModal.sha256 && (
              <div className="byoa-sha-row mono">
                <ShieldCheck size={13} />
                <span>SHA-256: {completionModal.sha256}</span>
              </div>
            )}

            <div className="modal-actions-row">
              <button
                type="button"
                className="secondary-btn"
                onClick={() => void handleOpenFolder(completionModal.path)}
              >
                <FolderOpen size={14} />
                <span>{t.openFolder}</span>
              </button>
              {completionModal.canEject && selectedDrive && (
                <button
                  type="button"
                  className="secondary-btn is-emerald"
                  onClick={() => void handleEjectDrive(selectedDrive)}
                  disabled={ejectingDrive || !selectedDrive.isRemovable}
                >
                  {ejectingDrive ? (
                    <Loader2 size={14} className="spin" />
                  ) : (
                    <Unplug size={14} />
                  )}
                  <span>{t.safeEjectSd}</span>
                </button>
              )}
            </div>

            {catalog.donations.length > 0 && (
              <>
                <div className="modal-divider" />
                <div className="modal-support">
                  <p className="modal-support-text">
                    <Coffee size={13} aria-hidden="true" />
                    <span>{t.modalSupportText}</span>
                  </p>
                  <div className="modal-support-links">
                    {catalog.donations.map((item) => (
                      <button
                        key={item.url}
                        type="button"
                        className="modal-donate-btn"
                        onClick={() => openExternalUrl(item.url)}
                      >
                        <span>{item.label}</span>
                        <ExternalLink size={12} aria-hidden="true" />
                      </button>
                    ))}
                  </div>
                </div>
              </>
            )}

            <div className="modal-footer">
              <button
                type="button"
                className="modal-close-btn"
                onClick={() => setCompletionModal(null)}
              >
                {t.modalClose}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Floating Toast */}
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
