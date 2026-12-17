import { openUrl } from "@tauri-apps/plugin-opener";
import { SupportLinks } from "../../shared/SupportLinks";
import ByoaPanel from "./ByoaPanel";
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
  AlertTriangle,
  ArrowDownToLine,
  Check,
  CheckCircle2,
  Clock,
  Coffee,
  Copy,
  Download,
  ExternalLink,
  Folder,
  FolderOpen,
  Gamepad2,
  Gauge,
  Globe,
  Hammer,
  HardDrive,
  Layers,
  Loader2,
  Moon,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Sun,
  Trash2,
  Unplug,
  X,
} from "lucide-react";
import {
  detectInitialLocale,
  formatBytes,
  formatEta,
  formatSpeed,
  LOCALE_OPTIONS,
  saveLocale,
  TRANSLATIONS,
  type LauncherStrings,
  type Locale,
} from "./i18n";
import {
  isTauriRuntime,
  type ByoaBuildResult,
  type DriveInfo,
  type GameEntry,
  type GamePackage,
  type InstallProgress,
  type InstallRequest,
  type InstallResult,
  type PackageFormat,
  type QueueItem,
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
  count: number;
  path: string;
  canEject: boolean;
}

const APP_VERSION = "1.3.0";
const bundledCovers = new Set(["minecraft", "buckshot", "slime", "acnh"]);

function joinDisplayPath(base: string, suffix: string): string {
  const cleanBase = base.replace(/[\\/]+$/, "");
  const sep = cleanBase.includes("\\") && !cleanBase.includes("/") ? "\\" : "/";
  const normalizedSuffix = suffix.replace(/\//g, sep).replace(/^[\\/]+/, "");
  return `${cleanBase}${sep}${normalizedSuffix}`;
}

function phaseLabel(progress: InstallProgress, t: LauncherStrings): string {
  switch (progress.phase) {
    case "connecting":
      return t.phaseConnecting;
    case "downloading":
      return progress.activeStreams > 1
        ? t.phaseDownloadingStreams(progress.activeStreams)
        : t.phaseDownloadingSingle;
    case "decrypting":
      return t.phaseDecrypting;
    case "extracting":
      return t.phaseExtracting;
    case "copying":
      return t.phaseCopying;
    case "verifying":
      return t.phaseVerifying;
    case "done":
      return t.phaseDone;
    case "cancelled":
      return t.phaseCancelled;
    case "error":
      return t.phaseError;
    default:
      return t.phaseProcessing;
  }
}

function progressPercent(progress: InstallProgress): number {
  if (progress.phase === "done") return 100;
  if (progress.phase === "extracting" && progress.extractTotal > 0) {
    return Math.min(
      100,
      Math.round((progress.extractCurrent / progress.extractTotal) * 100),
    );
  }
  if (progress.totalBytes > 0) {
    return Math.min(
      100,
      Math.round((progress.downloadedBytes / progress.totalBytes) * 100),
    );
  }
  return 0;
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
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [loadingDrives, setLoadingDrives] = useState<boolean>(false);
  const [targetMode, setTargetMode] = useState<TargetMode>("sd_auto");
  const [selectedDriveId, setSelectedDriveId] = useState<string>("");
  const [folderPath, setFolderPath] = useState("");
  const scanningDrives = useRef(false);

  const [filter, setFilter] = useState<CatalogFilter>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [selectedFormatByGame, setSelectedFormatByGame] = useState<
    Record<string, PackageFormat>
  >({});
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});
  const [copiedTitleId, setCopiedTitleId] = useState<string | null>(null);

  const [queue, setQueue] = useState<QueueItem[]>([]);
  const [downloadedPkgIds, setDownloadedPkgIds] = useState<
    Record<string, string>
  >({});

  const [isInstalling, setIsInstalling] = useState<boolean>(false);
  const [isByoaBuilding, setIsByoaBuilding] = useState<boolean>(false);
  const [activeMode, setActiveMode] = useState<"catalog" | "byoa">("catalog");
  const isBusy = isInstalling || isByoaBuilding;
  const [activeProgress, setActiveProgress] = useState<InstallProgress | null>(
    null,
  );
  const [completionModal, setCompletionModal] =
    useState<CompletionModalState | null>(null);

  const [ejectingDrive, setEjectingDrive] = useState<boolean>(false);
  const [toast, setToast] = useState<ToastMessage | null>(null);

  const queueListRef = useRef<HTMLDivElement>(null);
  const currentPackage = activeProgress?.packageId;
  useEffect(() => {
    if (!currentPackage) return;
    queueListRef.current?.querySelector(".is-installing")?.scrollIntoView({ block: "nearest" });
  }, [currentPackage]);

  const cancelRequestedRef = useRef<boolean>(false);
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

  // Helper to get active package for a game
  const getSelectedPackage = useCallback(
    (game: GameEntry): GamePackage | null => {
      if (game.packages.length === 0) return null;
      if (targetMode === "decrypt") return game.packages.find((p) => p.format === "wup") ?? null;
      const chosenFmt = selectedFormatByGame[game.id];
      if (chosenFmt) {
        const match = game.packages.find((p) => p.format === chosenFmt);
        if (match) return match;
      }
      return game.packages[0];
    },
    [selectedFormatByGame, targetMode],
  );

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

  // Refresh drives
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

  // Detect cards inserted or removed while the window is open.
  useEffect(() => {
    if (!inTauri || targetMode !== "sd_auto" || isInstalling || ejectingDrive) return;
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
  }, [inTauri, targetMode, isInstalling, ejectingDrive, refreshDrives]);

  // Listen to Tauri live install-progress events
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen<InstallProgress>("install-progress", (event) => {
      if (!active) return;
      const progress = event.payload;
      setActiveProgress((current) =>
        current?.packageId === progress.packageId ? progress : current,
      );
    })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch((err) => {
        console.error("Failed to attach install-progress listener:", err);
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri]);

  // Derived selections
  const selectedDrive = useMemo(
    () => drives.find((d) => d.id === selectedDriveId) ?? null,
    [drives, selectedDriveId],
  );

  const resolvedTargetPath =
    targetMode === "sd_auto" ? selectedDrive?.mountPath ?? "" : folderPath;

  useEffect(() => {
    // Completed rows belong to the folder or card that received the download.
    setQueue((items) => items.some((item) => item.state === "done")
      ? items.filter((item) => item.state !== "done")
      : items);
  }, [resolvedTargetPath]);

  function selectTarget(mode: TargetMode) {
    if (mode === targetMode) return;
    setTargetMode(mode);
    setActiveProgress(null);
    // Decryption requires WUP. Keep the original queue so switching back to
    // SD or clearing the checkbox restores even a mixed WUHB + WUP selection.
    setQueue((items) => {
      const pending = items.filter((item) => item.state !== "done");
      if (mode !== "decrypt") {
        return pending.flatMap(({ originalPackages, ...item }) =>
          (originalPackages ?? [item.pkg]).map((pkg) => ({
            ...item, pkg, state: "queued" as const, errorMessage: undefined,
          })),
        );
      }
      const converted = new Map<string, QueueItem>();
      for (const item of pending) {
        const game = catalog.games.find((entry) => entry.id === item.gameId);
        const wup = game?.packages.find((pkg) => pkg.format === "wup");
        if (game && wup && game.status !== "wip") {
          const previous = converted.get(wup.id)?.originalPackages ?? [];
          converted.set(wup.id, {
            ...item,
            titleId: game.titleId,
            pkg: wup,
            originalPackages: [...previous, item.pkg],
            state: "queued",
            errorMessage: undefined,
          });
        } else {
          converted.set(item.pkg.id, item);
        }
      }
      return [...converted.values()];
    });
  }

  const hasTarget = resolvedTargetPath.trim().length > 0;

  const pendingQueueItems = useMemo(
    () =>
      queue.filter(
        (item) => item.state !== "done",
      ),
    [queue],
  );

  const totalQueueBytes = useMemo(
    () => pendingQueueItems.reduce((sum, item) => sum + item.pkg.sizeBytes, 0),
    [pendingQueueItems],
  );

  const hasWupInQueue = useMemo(
    () => pendingQueueItems.some((item) => item.pkg.format === "wup"),
    [pendingQueueItems],
  );

  const hasWuhbInQueue = useMemo(
    () => pendingQueueItems.some((item) => item.pkg.format === "wuhb"),
    [pendingQueueItems],
  );

  const freeSpaceStatus = useMemo<
    "ok" | "tight" | "insufficient" | "unknown"
  >(() => {
    if (targetMode !== "sd_auto" || !selectedDrive) return "unknown";
    if (totalQueueBytes === 0) return "ok";
    if (totalQueueBytes > selectedDrive.freeBytes) return "insufficient";
    if (hasWupInQueue && totalQueueBytes * 1.15 > selectedDrive.freeBytes)
      return "tight";
    return "ok";
  }, [targetMode, selectedDrive, totalQueueBytes, hasWupInQueue]);

  const folderModeWarning = targetMode === "decrypt" && hasWuhbInQueue ? t.decryptWupOnly : null;

  // Filtered games
  const catalogCounts = useMemo(() => {
    const ready = catalog.games.filter((g) => g.status !== "wip").length;
    const wip = catalog.games.filter((g) => g.status === "wip").length;
    return { all: catalog.games.length, ready, wip };
  }, [catalog.games]);

  const filteredGames = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return catalog.games.filter((game) => {
      if (filter === "ready" && game.status === "wip") return false;
      if (filter === "wip" && game.status !== "wip") return false;
      if (!q) return true;
      return (
        game.title.toLowerCase().includes(q) ||
        game.subtitle.toLowerCase().includes(q) ||
        game.titleId.toLowerCase().includes(q) ||
        game.summary.toLowerCase().includes(q) ||
        game.version.toLowerCase().includes(q)
      );
    });
  }, [catalog.games, filter, searchQuery]);

  // Actions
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
    async () => {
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
          setActiveProgress(null);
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
      if (isInstalling) {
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
    [inTauri, isInstalling, refreshDrives, showToast, t],
  );

  const toggleQueueItem = useCallback((game: GameEntry, pkg: GamePackage) => {
    setQueue((prev) => {
      const exists = prev.some(
        (item) => item.pkg.id === pkg.id && item.state !== "done",
      );
      if (exists) {
        return prev.filter(
          (item) => item.pkg.id !== pkg.id || item.state === "installing",
        );
      }
      return [
        ...prev.filter((item) => item.pkg.id !== pkg.id),
        {
          gameId: game.id,
          gameTitle: game.title,
          titleId: game.titleId,
          gameAccent: game.accentHex,
          pkg,
          state: "queued",
        },
      ];
    });
  }, []);

  const removeQueueItem = useCallback((packageId: string) => {
    setQueue((prev) =>
      prev.filter(
        (item) => item.pkg.id !== packageId || item.state === "installing",
      ),
    );
  }, []);

  const clearQueue = useCallback(() => {
    if (isInstalling) return;
    setQueue([]);
    setActiveProgress(null);
  }, [isInstalling]);

  // Execute installation for an explicit list of QueueItems
  const runInstallBatch = useCallback(
    async (itemsToInstall: QueueItem[]) => {
      if (itemsToInstall.length === 0) return;

      if (!inTauri) {
        showToast(t.toastInstallDesktopOnly, "info");
        return;
      }

      if (!hasTarget) {
        showToast(t.toastSelectTargetFirst, "warning");
        return;
      }

      if (targetMode === "decrypt" && itemsToInstall.some((item) => item.pkg.format !== "wup")) {
        showToast(t.decryptWupOnly, "warning");
        return;
      }
      if (freeSpaceStatus === "insufficient") {
        showToast(t.toastInsufficientSpace, "error");
        return;
      }

      cancelRequestedRef.current = false;
      setIsInstalling(true);
      setCompletionModal(null);

      let completedCount = 0;
      let lastPath: string | null = null;
      let encounteredError: string | null = null;

      for (const item of itemsToInstall) {
        if (cancelRequestedRef.current) {
          setQueue((prev) =>
            prev.map((q) =>
              q.pkg.id === item.pkg.id ? { ...q, state: "cancelled" } : q,
            ),
          );
          continue;
        }

        setQueue((prev) =>
          prev.map((q) =>
            q.pkg.id === item.pkg.id
              ? { ...q, state: "installing", errorMessage: undefined }
              : q,
          ),
        );

        setActiveProgress({
          packageId: item.pkg.id,
          phase: "connecting",
          mirrorId: "",
          mirrorName: "",
          downloadedBytes: 0,
          totalBytes: item.pkg.sizeBytes,
          speedBytesPerSec: 0,
          etaSeconds: null,
          activeStreams: 0,
          extractCurrent: 0,
          extractTotal: 0,
          currentFile: item.pkg.fileName,
          destinationPath: resolvedTargetPath,
          message: "",
        });

        const request: InstallRequest = {
          gameId: item.gameId,
          gameTitle: item.gameTitle,
          titleId: item.titleId,
          packageId: item.pkg.id,
          format: item.pkg.format,
          fileName: item.pkg.fileName,
          sizeBytes: item.pkg.sizeBytes,
          wupFolderName: item.pkg.wupFolderName ?? null,
          targetMode,
          targetPath: resolvedTargetPath,
        };

        try {
          const result = await invoke<InstallResult>("install_package", {
            request,
          });
          completedCount += 1;
          lastPath = result.destinationPath;
          setDownloadedPkgIds((prev) => ({
            ...prev,
            [JSON.stringify([targetMode, resolvedTargetPath, item.pkg.id])]: result.destinationPath,
          }));
          setQueue((prev) =>
            prev.map((q) =>
              q.pkg.id === item.pkg.id
                ? {
                    ...q,
                    state: "done",
                    destinationPath: result.destinationPath,
                  }
                : q,
            ),
          );
        } catch (err) {
          const msg = String(err);
          const wasCancelled =
            cancelRequestedRef.current || msg.toLowerCase().includes("cancel");

          if (wasCancelled) {
            cancelRequestedRef.current = true;
            setQueue((prev) =>
              prev.map((q) =>
                q.pkg.id === item.pkg.id ? { ...q, state: "cancelled" } : q,
              ),
            );
            break;
          } else {
            encounteredError = msg;
            setQueue((prev) =>
              prev.map((q) =>
                q.pkg.id === item.pkg.id
                  ? { ...q, state: "error", errorMessage: msg }
                  : q,
              ),
            );
            break;
          }
        }
      }

      setActiveProgress(null);
      setIsInstalling(false);

      if (cancelRequestedRef.current) {
        showToast(t.toastInstallCancelled, "warning");
      } else if (encounteredError) {
        showToast(t.toastInstallError, "error");
      } else if (completedCount > 0) {
        const finalPath = completedCount > 1 ? resolvedTargetPath : lastPath || resolvedTargetPath;
        setCompletionModal({
          count: completedCount,
          path: finalPath,
          canEject:
            targetMode === "sd_auto" && Boolean(selectedDrive?.isRemovable),
        });
      }
    },
    [
      inTauri,
      hasTarget,
      freeSpaceStatus,
      resolvedTargetPath,
      targetMode,
      selectedDrive,
      showToast,
      t,
    ],
  );

  const handleStartQueueInstall = useCallback(() => {
    const items = queue.filter(
      (q) =>
        q.state === "queued" || q.state === "error" || q.state === "cancelled",
    );
    if (items.length === 0) return;
    setQueue((prev) =>
      prev.map((q) =>
        q.state === "error" || q.state === "cancelled"
          ? { ...q, state: "queued", errorMessage: undefined }
          : q,
      ),
    );
    void runInstallBatch(items.map((q) => ({ ...q, state: "queued" })));
  }, [queue, runInstallBatch]);

  const handleQuickInstall = useCallback(
    (game: GameEntry, pkg: GamePackage) => {
      if (isInstalling) return;

      const item: QueueItem = {
        gameId: game.id,
        gameTitle: game.title,
        titleId: game.titleId,
        gameAccent: game.accentHex,
        pkg,
        state: "queued",
      };

      setQueue((prev) => {
        const without = prev.filter((q) => q.pkg.id !== pkg.id);
        return [...without, item];
      });

      if (!inTauri) {
        showToast(t.toastAddedBrowserOnly, "info");
        return;
      }

      if (!hasTarget) {
        showToast(t.toastAddedSelectTarget, "warning");
        return;
      }

      void runInstallBatch([item]);
    },
    [
      isInstalling,
      inTauri,
      hasTarget,
      runInstallBatch,
      showToast,
      t.toastAddedBrowserOnly,
      t.toastAddedSelectTarget,
    ],
  );

  const handleCancelInstall = useCallback(async () => {
    if (!isInstalling) return;
    cancelRequestedRef.current = true;
    try {
      if (inTauri) {
        await invoke("cancel_install");
      }
    } catch (err) {
      console.error("cancel_install failed:", err);
    }
  }, [inTauri, isInstalling]);

  const handleCopyTitleId = useCallback((titleId: string) => {
    if (navigator.clipboard) {
      navigator.clipboard.writeText(titleId).catch(() => {});
    }
    setCopiedTitleId(titleId);
    window.setTimeout(() => {
      setCopiedTitleId((prev) => (prev === titleId ? null : prev));
    }, 1500);
  }, []);

  const canStartInstall =
    !isInstalling &&
    queue.some(
      (q) =>
        q.state === "queued" || q.state === "error" || q.state === "cancelled",
    ) &&
    hasTarget &&
    !(targetMode === "decrypt" && hasWuhbInQueue) &&
    freeSpaceStatus !== "insufficient";

  const activePercent = activeProgress ? progressPercent(activeProgress) : 0;

  return (
    <div className="app-shell">
      {/* Top Toolbar */}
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
            <span className="brand-sub">{t.brandSub}</span>
          </div>
        </div>

        <div className="topbar-controls">
          <div className="mode-switcher" role="tablist" aria-label={t.modeByoa}>
            <button
              type="button"
              role="tab"
              aria-selected={activeMode === "catalog"}
              className={`mode-tab ${activeMode === "catalog" ? "is-active" : ""}`}
              disabled={isBusy}
              onClick={() => setActiveMode("catalog")}
            >
              <Gamepad2 size={13} />
              <span>{t.modeCatalog}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={activeMode === "byoa"}
              className={`mode-tab ${activeMode === "byoa" ? "is-active" : ""}`}
              disabled={isBusy}
              onClick={() => setActiveMode("byoa")}
            >
              <Hammer size={13} />
              <span>{t.modeByoa}</span>
            </button>
          </div>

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
        {/* LEFT/PRIMARY COLUMN: Game Catalog or BYOA Builder */}
        <section className="catalog-pane">
          {activeMode === "byoa" ? (
            <>
              <div className="catalog-heading-row">
                <div className="library-heading">
                  <span>{t.byoaEyebrow}</span>
                  <h1>{t.byoaHeading}</h1>
                </div>
              </div>
              <ByoaPanel
                inTauri={inTauri}
                t={t}
                targetMode={targetMode}
                resolvedTargetPath={resolvedTargetPath}
                selectedDrive={selectedDrive}
                onBusyChange={setIsByoaBuilding}
                onShowToast={showToast}
                onOpenFolder={(p) => void handleOpenFolder(p)}
                onBuildSuccess={(result: ByoaBuildResult) => {
                  setCompletionModal({
                    count: 1,
                    path: result.destinationPath,
                    canEject:
                      targetMode === "sd_auto" &&
                      Boolean(selectedDrive?.isRemovable),
                  });
                }}
              />
            </>
          ) : (
            <>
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
              <RefreshCw size={16} className={catalogLoading ? "spin" : undefined} />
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
                  const activePkg = getSelectedPackage(game);
                  const isWip =
                    game.status === "wip" || game.packages.length === 0;
                  const inQueue = activePkg
                    ? queue.some(
                        (q) => q.pkg.id === activePkg.id && q.state !== "done",
                      )
                    : false;
                  const isDownloaded = activePkg
                    ? Boolean(downloadedPkgIds[JSON.stringify([targetMode, resolvedTargetPath, activePkg.id])])
                    : false;
                  const localCover = bundledCovers.has(game.slug)
                    ? "./covers/" + game.slug + "-cover.webp"
                    : "";
                  const coverUrl = failedCovers[game.coverUrl] ? localCover : game.coverUrl;
                  const coverBroken = !coverUrl || failedCovers[coverUrl];

                  return (
                    <article
                      key={game.id}
                      className={`game-card ${isWip ? "is-wip" : ""} ${inQueue ? "is-queued" : ""}`}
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

                        {!isWip && activePkg ? (
                          <div className="game-footer">
                            <div className="format-col">
                              {game.packages.length > 1 && targetMode !== "decrypt" ? (
                                <div
                                  className="format-switcher"
                                  role="group"
                                  aria-label={t.packageFormatAria}
                                >
                                  {game.packages.map((pkg) => {
                                    const active = pkg.id === activePkg.id;
                                    const sizeText =
                                      pkg.sizeBytes > 0
                                        ? formatBytes(pkg.sizeBytes, t)
                                        : pkg.sizeLabel;
                                    return (
                                      <button
                                        key={pkg.id}
                                        type="button"
                                        aria-pressed={active}
                                        className={`fmt-btn ${active ? "is-active" : ""}`}
                                        onClick={() =>
                                          setSelectedFormatByGame((prev) => ({
                                            ...prev,
                                            [game.id]: pkg.format,
                                          }))
                                        }
                                      >
                                        <span>
                                          {pkg.format === "wuhb"
                                            ? t.formatWuhb
                                            : t.formatWup}
                                        </span>
                                        <span className="fmt-size mono">
                                          {sizeText}
                                        </span>
                                      </button>
                                    );
                                  })}
                                </div>
                              ) : (
                                <div className="single-format-row">
                                  <span className="single-fmt-pill">
                                    <span>
                                      {activePkg.format === "wuhb"
                                        ? t.formatWuhb
                                        : targetMode === "decrypt" ? "WUP" : t.formatWup}
                                    </span>
                                    <span className="fmt-size mono">
                                      {activePkg.sizeBytes > 0
                                        ? formatBytes(activePkg.sizeBytes, t)
                                        : activePkg.sizeLabel}
                                    </span>
                                  </span>
                                  {targetMode !== "decrypt" && activePkg.format === "wup" && (
                                    <span className="cfw-note">{t.wupOnlyCfwNote}</span>
                                  )}
                                </div>
                              )}

                              <small
                                className="install-hint mono"
                                title={activePkg.fileName}
                              >
                                {activePkg.fileName}
                              </small>
                            </div>

                            <div className="game-actions">
                              <button
                                type="button"
                                className={`queue-toggle-btn ${inQueue ? "is-in-queue" : ""}`}
                                disabled={isInstalling}
                                onClick={() => toggleQueueItem(game, activePkg)}
                              >
                                {inQueue ? (
                                  <>
                                    <Check size={14} />
                                    <span>{t.inQueue}</span>
                                  </>
                                ) : (
                                  <>
                                    <Plus size={14} />
                                    <span>{t.addToQueue}</span>
                                  </>
                                )}
                              </button>

                              {inTauri && (
                                <button
                                  type="button"
                                  className="install-now-btn"
                                  onClick={() =>
                                    handleQuickInstall(game, activePkg)
                                  }
                                  disabled={isInstalling}
                                  title={t.installNowHint}
                                >
                                  <Download size={14} />
                                  <span>{t.installNow}</span>
                                </button>
                              )}
                              {isDownloaded && !inQueue && (
                                <span className="downloaded-label">
                                  <CheckCircle2 size={14} />
                                  {t.downloaded}
                                </span>
                              )}
                            </div>
                          </div>
                        ) : (
                          <span className="development-label">
                            {!isWip && targetMode === "decrypt" ? t.decryptWupOnly : t.wipNoFiles}
                          </span>
                        )}
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </div>
            </>
          )}
        </section>

        {/* RIGHT/SIDEBAR COLUMN: Target + Queue/Transfer */}
        <aside className="sidebar">
          {/* Card 1: Target SD / Folder */}
          {isBusy ? (
            <section className="panel active-target">
              <HardDrive size={15} />
              <span className="mono truncate" title={resolvedTargetPath}>{resolvedTargetPath}</span>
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
                    disabled={!inTauri || loadingDrives || isInstalling}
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

              {/* Segmented Mode Tabs */}
              <div className="segmented-tabs" role="tablist" aria-label={t.targetPanelTitle}>
                <button
                  type="button"
                  role="tab"
                  aria-selected={targetMode === "sd_auto"}
                  className={`seg-tab ${targetMode === "sd_auto" ? "is-active" : ""}`}
                  onClick={() => selectTarget("sd_auto")}
                  disabled={isInstalling}
                >
                  {t.tabSdAuto}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={targetMode !== "sd_auto"}
                  className={`seg-tab ${targetMode !== "sd_auto" ? "is-active" : ""}`}
                  onClick={() => targetMode === "sd_auto" && selectTarget("folder")}
                  disabled={isInstalling}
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
                                Math.round((usedBytes / drive.totalBytes) * 100),
                              )
                            : 0;

                        return (
                          <button
                            key={drive.id}
                            type="button"
                            className={`drive-card ${isSelected ? "is-selected" : ""}`}
                            onClick={() => setSelectedDriveId(drive.id)}
                            disabled={isInstalling}
                          >
                            <div className="drive-row-top">
                              <div className="drive-name-wrap">
                                <span
                                  className={`drive-radio ${isSelected ? "is-checked" : ""}`}
                                />
                                <span className="drive-name" title={drive.name}>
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
                                  <span className="badge-fs">{drive.fsType}</span>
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
                                {t.ofTotalLabel(formatBytes(drive.totalBytes, t))}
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
                          disabled={isInstalling}
                        >
                          <FolderOpen size={13} />
                          <span>{t.openSd}</span>
                        </button>
                        <button
                          type="button"
                          className="secondary-btn"
                          onClick={() => void handleEjectDrive(selectedDrive)}
                          disabled={
                            isInstalling ||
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
                    onClick={() => void handlePickFolder()}
                    disabled={!inTauri || isInstalling}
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
                        onClick={() => void handleOpenFolder(resolvedTargetPath)}
                        title={t.openInFileManager}
                      >
                        <FolderOpen size={13} />
                      </button>
                    </div>
                  ) : (
                    <div className="folder-empty-hint">{t.folderNotSelected}</div>
                  )}
                  <label className="decrypt-option">
                    <input
                      type="checkbox"
                      checked={targetMode === "decrypt"}
                      disabled={isInstalling}
                      aria-describedby="folder-output"
                      onChange={(event) => selectTarget(event.target.checked ? "decrypt" : "folder")}
                    />
                    {t.decryptOption}
                  </label>
                  <p className="folder-explain" id="folder-output">
                    {targetMode === "decrypt" ? t.decryptExplain : t.folderExplain}
                  </p>
                </div>
              )}
            </section>
          )}

          {/* Card 2: Download Queue & Active Transfer */}
          <section className="panel queue-panel">
            <div className="panel-header">
              <div className="panel-title">
                <Layers size={15} />
                <span>{t.queuePanelTitle}</span>
                {queue.length > 0 && (
                  <span className="count-pill">{queue.length}</span>
                )}
              </div>
              {queue.length > 0 && !isInstalling && (
                <button
                  type="button"
                  className="ghost-mini-btn"
                  onClick={clearQueue}
                >
                  <Trash2 size={12} />
                  <span>{t.clearQueue}</span>
                </button>
              )}
            </div>

            {queue.length === 0 ? (
              <div className="empty-queue">
                <span>{t.emptyQueuePrefix}</span>
                <strong>{t.emptyQueueAction}</strong>
              </div>
            ) : (
              <div className="queue-list" ref={queueListRef}>
                {queue.map((item) => {
                  const destination = item.destinationPath;
                  const sizeText =
                    item.pkg.sizeBytes > 0
                      ? formatBytes(item.pkg.sizeBytes, t)
                      : item.pkg.sizeLabel;
                  return (
                    <div
                      key={item.pkg.id}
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
                          <span className={`fmt-chip is-${item.pkg.format}`}>
                            {item.pkg.format === "wuhb"
                              ? ".wuhb Aroma"
                              : targetMode === "decrypt" ? "WUP" : "WUP GX2"}
                          </span>
                          <span className="mono">{sizeText}</span>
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
                        {item.state === "installing" && (
                          <Loader2 size={14} className="spin accent-icon" />
                        )}
                        {item.state === "done" && (
                          <CheckCircle2 size={15} className="ok-icon" aria-label={t.downloaded} />
                        )}
                        {item.state === "done" && destination && (
                          <button
                            type="button"
                            className="icon-mini-btn"
                            title={t.openFolder}
                            aria-label={t.openFolder}
                            onClick={() => void handleOpenFolder(destination)}
                          >
                            <FolderOpen size={15} />
                          </button>
                        )}
                        {item.state === "error" && (
                          <AlertTriangle size={15} className="err-icon" />
                        )}
                        {!isInstalling && (
                          <button
                            type="button"
                            className="icon-mini-btn"
                            onClick={() => removeQueueItem(item.pkg.id)}
                            aria-label={t.removeFromQueueAria(item.gameTitle)}
                          >
                            <X size={13} />
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}

            {/* Space summary & warnings */}
            {!isInstalling && pendingQueueItems.length > 0 && (
              <div className="queue-summary">
                <div className="summary-row">
                  <span>{t.totalSize}</span>
                  <strong className="mono">
                    {formatBytes(totalQueueBytes, t)}
                  </strong>
                </div>
              </div>
            )}

            {freeSpaceStatus === "insufficient" && (
              <div className="inline-alert is-error">
                <AlertTriangle size={14} />
                <span>{t.insufficientSpaceAlert}</span>
              </div>
            )}

            {!isInstalling && freeSpaceStatus === "tight" && (
              <div className="inline-alert is-warn">
                <AlertTriangle size={14} />
                <span>{t.tightSpaceAlert}</span>
              </div>
            )}

            {folderModeWarning && (
              <div className="inline-alert is-warn">
                <AlertTriangle size={14} />
                <span>{folderModeWarning}</span>
              </div>
            )}

            {/* Current transfer */}
            {isInstalling && activeProgress && (
              <div className={`transfer-box is-${activeProgress.phase}`}>
                <div className="transfer-top">
                  <span className={`phase-pill is-${activeProgress.phase}`}>
                    {isInstalling && <Loader2 size={11} className="spin" />}
                    {activeProgress.phase === "done" && (
                      <CheckCircle2 size={11} />
                    )}
                    {activeProgress.phase === "error" && (
                      <AlertTriangle size={11} />
                    )}
                    <span>{phaseLabel(activeProgress, t)}</span>
                  </span>
                  <span className="transfer-pct mono">{activePercent}%</span>
                </div>

                <div className="progress-track">
                  <div
                    className={`progress-fill is-${activeProgress.phase}`}
                    style={{ width: `${activePercent}%` }}
                  />
                </div>

                <div className="transfer-stats">
                  <div className="stat-chip">
                    <Gauge size={12} />
                    <span className="mono">
                      {activeProgress.phase === "downloading"
                        ? formatSpeed(activeProgress.speedBytesPerSec, t)
                        : activeProgress.phase === "extracting" &&
                            activeProgress.extractTotal > 0
                          ? t.filesProgress(
                              activeProgress.extractCurrent,
                              activeProgress.extractTotal,
                            )
                          : formatBytes(activeProgress.downloadedBytes, t)}
                    </span>
                  </div>
                  <div className="stat-chip">
                    <Clock size={12} />
                    <span className="mono">
                      {activeProgress.phase === "done"
                        ? t.statusDone
                        : `ETA ${formatEta(activeProgress.etaSeconds, t)}`}
                    </span>
                  </div>
                </div>

                <div className="transfer-file-line">
                  <span
                    className="mono truncate"
                    title={
                      activeProgress.phase === "error"
                        ? activeProgress.message || activeProgress.currentFile
                        : activeProgress.currentFile
                    }
                  >
                    {activeProgress.phase === "error"
                      ? activeProgress.message || activeProgress.currentFile
                      : activeProgress.currentFile}
                  </span>
                  {activeProgress.totalBytes > 0 &&
                    activeProgress.phase === "downloading" && (
                      <span className="mono muted nowrap">
                        {formatBytes(activeProgress.downloadedBytes, t)} /{" "}
                        {formatBytes(activeProgress.totalBytes, t)}
                      </span>
                    )}
                </div>
              </div>
            )}

            {/* Main Primary Action Button */}
            {isInstalling ? (
              <button
                type="button"
                className="primary-action-btn is-danger"
                onClick={() => void handleCancelInstall()}
              >
                <X size={16} />
                <span>{t.cancelInstall}</span>
              </button>
            ) : pendingQueueItems.length > 0 || !queue.length ? (
              <button
                type="button"
                className="primary-action-btn"
                onClick={handleStartQueueInstall}
                disabled={!canStartInstall}
              >
                <ArrowDownToLine size={16} />
                <span>
                  {targetMode === "decrypt" ? t.downloadAndDecrypt : targetMode === "sd_auto" ? t.installToSd : t.installToFolder}
                </span>
              </button>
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

      {/* Minimalist Queue-Complete Success Modal */}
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
                  {t.modalTitle}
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
              {t.modalSummary(completionModal.count)}
              {targetMode === "decrypt" && ` ${t.decryptComplete}`}
            </p>
            <div className="modal-path mono" title={completionModal.path}>
              {completionModal.path}
            </div>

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
