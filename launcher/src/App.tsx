import { openUrl } from "@tauri-apps/plugin-opener";
import { SupportLinks } from "../../shared/SupportLinks";
import AcnhBuilderPanel, {
  acnhStageLabel,
  createEmptyAcnhDraft,
  createInitialAcnhBuildState,
  formatAcnhProgressDetail,
  sanitizeUserPaths,
  type AcnhExternalBuildMeta,
} from "./AcnhBuilderPanel";
import ByoaModal, {
  buildByoaDestinationPreview,
  byoaPhaseLabel,
  createEmptyByoaDraft,
  formatByoaCurrentFile,
  formatByoaMetric,
  isDownloadPhase,
  isKeylessByoaGame,
  resolveByoaKeyPayload,
  TERMINAL_BYOA_PHASES,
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
  AlertTriangle,
  CheckCircle2,
  Coffee,
  ExternalLink,
  Folder,
  FolderOpen,
  Gamepad2,
  Globe,
  HardDrive,
  Loader2,
  Moon,
  RefreshCw,
  Search,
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
  type AcnhBuildProgress,
  type AcnhBuildRequest,
  type AcnhBuildResult,
  type AcnhBuildState,
  type AcnhSessionDraft,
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
  canEject: boolean;
  ejectDriveMount?: string | null;
}

const bundledCovers = new Set(["minecraft", "buckshot", "slime", "acnh"]);

const PREVIEW_BYOA_GAMES: ByoaGameInfo[] = [
  {
    id: "minecraft-wiiu",
    slug: "minecraft",
    title: "Minecraft: Wii U Edition",
    subtitle: "DualScreen Co-op · 1080p",
    portVersion: "Update v688",
    titleId: "00050000101D7500",
    accentHex: "#34D399",
    supportedOutputs: ["wuhb", "wup", "decrypted"],
    buildAvailable: true,
    legalSourceHint: "Retail Wii U copy of Minecraft (Game + Update v688)",
    acceptedFormatsHint: "Game + Update · folder, .wua, .zip, WUP",
    needsSecondaryInput: true,
    secondaryInputHint: null,
    defaultWuhbFilename: "Minecraft.WiiU.wuhb",
    defaultWupFolderName: "Minecraft_WiiU",
    defaultDecryptedFolderName: "Minecraft_WiiU",
    legalBlockers: [],
  },
  {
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
  {
    id: "slime-rancher",
    slug: "slime",
    title: "Slime Rancher",
    subtitle: "v46",
    portVersion: "v46",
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
];

function normalizeCatalogGame(game: GameEntry): GameEntry {
  if (game.id !== "slime-rancher") return game;
  const cleanVersion = game.version.trim().split(/[\s_-]+/)[0] || "v46";
  const cleanSubtitle = game.subtitle
    .split("·")
    .map((part) => {
      const trimmed = part.trim();
      return /^v\d+\s+/i.test(trimmed) ? trimmed.split(/\s+/)[0] : trimmed;
    })
    .filter(Boolean)
    .join(" · ");
  return {
    ...game,
    version: cleanVersion,
    subtitle: cleanSubtitle || cleanVersion,
    accentHex: "#db2777",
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

export default function App() {
  const inTauri = useMemo(() => isTauriRuntime(), []);

  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);
  const [locale, setLocale] = useState<Locale>(detectInitialLocale);
  const t = TRANSLATIONS[locale];

  const [catalog, setCatalog] = useState(initialCatalog);
  const catalogRef = useRef(catalog);
  const refreshInProgress = useRef(false);
  const [catalogLoading, setCatalogLoading] = useState(false);

  const [byoaGames, setByoaGames] = useState<ByoaGameInfo[]>(PREVIEW_BYOA_GAMES);

  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [loadingDrives, setLoadingDrives] = useState<boolean>(false);
  const [targetMode, setTargetMode] = useState<TargetMode>("sd_auto");
  const [selectedDriveId, setSelectedDriveId] = useState<string>("");
  const [folderPath, setFolderPath] = useState("");
  const scanningDrives = useRef(false);

  const [filter, setFilter] = useState<CatalogFilter>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});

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

  // Persistent ACNH state lifted into App.tsx so minimizing the modal keeps draft & background build live!
  const [acnhDraft, setAcnhDraft] = useState<AcnhSessionDraft>(() =>
    createEmptyAcnhDraft("sd_auto", "", ""),
  );
  const [acnhBuild, setAcnhBuild] = useState<AcnhBuildState>(() =>
    createInitialAcnhBuildState(),
  );
  const buildLockRef = useRef<boolean>(false);
  const activeBuildGameIdRef = useRef<string | null>(null);
  const byoaLastActivePhaseRef = useRef<string | null>(null);
  const byoaCancelRequestedRef = useRef<boolean>(false);
  const acnhCancelRequestedRef = useRef<boolean>(false);
  const acnhLastActiveStageRef = useRef<string | null>(null);
  const tRef = useRef(t);
  useEffect(() => {
    tRef.current = t;
  }, [t]);

  const acnhBuildBusy = acnhBuild.building;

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

  // Capture-phase Escape so completionModal always closes first before any underlying game modal
  useEffect(() => {
    if (!completionModal) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        setCompletionModal(null);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [completionModal]);

  // Load registered BYOA builders from Rust (automatically includes any external builder like ACNH!)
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

  const byoaMap = useMemo(() => {
    const map = new Map<string, ByoaGameInfo>();
    for (const info of byoaGames) {
      map.set(info.id, info);
    }
    return map;
  }, [byoaGames]);

  // Permanently mounted global BYOA progress listener (filtered by activeBuildGameIdRef!)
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

  // Permanently mounted global ACNH progress listener so background builds stay live when modal is minimized!
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen<AcnhBuildProgress>("acnh-build-progress", (event) => {
      if (!active) return;
      const payload = event.payload;
      const isTerminal =
        payload.stage === "done" ||
        payload.stage === "cancelled" ||
        payload.stage === "error";
      if (!isTerminal) {
        acnhLastActiveStageRef.current = payload.stage;
      }
      setAcnhBuild((prev) => ({
        ...prev,
        progress: payload,
        lastActiveStage: isTerminal ? prev.lastActiveStage : payload.stage,
      }));
    })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch((err) => {
        console.error("Failed to attach acnh-build-progress listener:", err);
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri]);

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

  // Keep untouched ACNH target draft aligned with sidebar target selection
  useEffect(() => {
    if (acnhBuildBusy) return;
    setAcnhDraft((prev) => {
      if (prev.targetTouched) return prev;
      if (
        prev.targetMode === targetMode &&
        prev.selectedDriveId === selectedDriveId &&
        prev.folderPath === folderPath
      ) {
        return prev;
      }
      return {
        ...prev,
        targetMode,
        selectedDriveId,
        folderPath,
      };
    });
  }, [acnhBuildBusy, targetMode, selectedDriveId, folderPath]);

  const normalizedGames = useMemo(
    () => catalog.games.map(normalizeCatalogGame),
    [catalog.games],
  );

  const acnhGame = useMemo(
    () =>
      normalizedGames.find(
        (g) =>
          g.builder?.engine === "acnh-wiiu-v1" || g.id === "animal-crossing-nh",
      ) ?? null,
    [normalizedGames],
  );

  const isBuilding = activeBuild !== null || acnhBuildBusy;
  const isBuildingRef = useRef(isBuilding);
  useEffect(() => {
    isBuildingRef.current = isBuilding;
  }, [isBuilding]);

  const activeModalGame = useMemo(
    () =>
      openModalGameId
        ? normalizedGames.find((g) => g.id === openModalGameId) ?? null
        : null,
    [normalizedGames, openModalGameId],
  );

  const loadCatalog = useCallback(async () => {
    if (refreshInProgress.current || isBuildingRef.current) return;
    refreshInProgress.current = true;
    setCatalogLoading(true);
    try {
      const latest = await fetchLatestCatalog(inTauri, catalogRef.current);
      if (isBuildingRef.current) return;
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
    window.addEventListener("focus", refreshWhileVisible);
    document.addEventListener("visibilitychange", refreshWhileVisible);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("online", refresh);
      window.removeEventListener("focus", refreshWhileVisible);
      document.removeEventListener("visibilitychange", refreshWhileVisible);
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
          showToast(t.toastDrivesFailed, "warning");
        }
      } finally {
        scanningDrives.current = false;
        setLoadingDrives(false);
      }
    },
    [inTauri, showToast, t.toastDrivesFailed],
  );

  const shouldPollDrives =
    targetMode === "sd_auto" || Boolean(activeModalGame);

  useEffect(() => {
    if (!inTauri || !shouldPollDrives || isBuilding || ejectingDrive) {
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
  }, [inTauri, shouldPollDrives, isBuilding, ejectingDrive, refreshDrives]);

  const selectedDrive = useMemo(
    () => drives.find((d) => d.id === selectedDriveId) ?? null,
    [drives, selectedDriveId],
  );

  const resolvedTargetPath =
    targetMode === "sd_auto" ? selectedDrive?.mountPath ?? "" : folderPath;

  const filteredGames = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return normalizedGames.filter((game) => {
      const info = byoaMap.get(game.id);
      const isReady =
        game.builder?.engine === "acnh-wiiu-v1" ||
        (info ? info.buildAvailable : false);
      if (filter === "ready" && !isReady) return false;
      if (filter === "wip" && isReady) return false;
      if (!q) return true;
      return (
        game.title.toLowerCase().includes(q) ||
        game.subtitle.toLowerCase().includes(q) ||
        game.titleId.toLowerCase().includes(q) ||
        (t.gameSummaries[game.id] ?? game.summary).toLowerCase().includes(q) ||
        game.version.toLowerCase().includes(q)
      );
    });
  }, [normalizedGames, byoaMap, filter, searchQuery, t.gameSummaries]);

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

  // Lifted BYOA draft updater
  const updateDraftForGame = useCallback(
    (gameId: string, updater: (prev: ByoaGameDraft) => ByoaGameDraft) => {
      setDraftsByGame((prev) => {
        const current =
          prev[gameId] ?? createEmptyByoaDraft(byoaMap.get(gameId) ?? null);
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
      overrideTargetMode?: TargetMode,
    ) => {
      if (!inTauri) {
        showToast(tRef.current.byoaDesktopOnly, "info");
        return;
      }
      if (buildLockRef.current || activeBuild || acnhBuildBusy) {
        showToast(tRef.current.activityOtherBuildBusy, "warning");
        return;
      }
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
      const draft = draftsByGame[game.id] ?? createEmptyByoaDraft(byoaInfo);
      if (!draft.inputPath.trim()) return;

      const keyPayload = resolveByoaKeyPayload(
        byoaInfo.id,
        outputFormat,
        draft,
      );
      if (
        outputFormat === "wup" &&
        !isKeylessByoaGame(byoaInfo.id) &&
        !keyPayload.keysPath &&
        !keyPayload.wiiuCommonKeyHex
      ) {
        showToast(tRef.current.byoaWiiuKeyHint, "warning");
        return;
      }

      buildLockRef.current = true;
      const writtenDriveMount =
        buildTargetMode === "sd_auto" ? buildTargetPath : null;
      const canEjectAfter =
        buildTargetMode === "sd_auto" && Boolean(selectedDrive?.isRemovable);
      const previewDest =
        buildByoaDestinationPreview(
          game.slug,
          byoaInfo,
          outputFormat,
          buildTargetMode,
          buildTargetPath,
        ) || buildTargetPath;

      byoaCancelRequestedRef.current = false;
      activeBuildGameIdRef.current = game.id;
      byoaLastActivePhaseRef.current = "inspecting";

      setModalCompletedByGame((prev) => ({ ...prev, [game.id]: null }));
      setCompletionModal(null);
      setActiveBuild({
        gameId: game.id,
        gameTitle: game.title,
        gameAccent: game.accentHex,
        outputFormat,
        targetMode: buildTargetMode,
        targetPath: previewDest,
        writtenDriveMount,
        cancelling: false,
        startedAt: Date.now(),
      });
      setBuildProgress({
        gameId: game.id,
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
        gameId: byoaInfo.id,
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
        const historyItem: ByoaHistoryItem = {
          id: `${game.id}-${Date.now()}`,
          gameId: game.id,
          gameTitle: game.title,
          gameAccent: game.accentHex,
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
        };
        setBuildHistory((prev) => [historyItem, ...prev.slice(0, 14)]);
        showToast(tRef.current.byoaBuildSuccessToast, "success");

        if (openModalGameIdRef.current === game.id) {
          setModalCompletedByGame((prev) => ({
            ...prev,
            [game.id]: historyItem,
          }));
        } else {
          setCompletionModal({
            title: game.title,
            path: result.destinationPath,
            canEject: canEjectAfter,
            ejectDriveMount: writtenDriveMount,
          });
        }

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
        const sanitizedError = cancelled ? undefined : sanitizeUserPaths(msg);
        const historyItem: ByoaHistoryItem = {
          id: `${game.id}-${Date.now()}`,
          gameId: game.id,
          gameTitle: game.title,
          gameAccent: game.accentHex,
          outputFormat,
          targetMode: buildTargetMode,
          state: cancelled ? "cancelled" : "error",
          failedPhase: cancelled ? undefined : byoaLastActivePhaseRef.current,
          errorMessage: sanitizedError,
          finishedAt: Date.now(),
        };
        setBuildHistory((prev) => [historyItem, ...prev.slice(0, 14)]);
        if (cancelled) {
          if (openModalGameIdRef.current === game.id) {
            setModalCompletedByGame((prev) => ({
              ...prev,
              [game.id]: historyItem,
            }));
          }
          showToast(tRef.current.byoaBuildCancelledToast, "warning");
        } else {
          setModalCompletedByGame((prev) => ({
            ...prev,
            [game.id]: historyItem,
          }));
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
      activeBuild,
      acnhBuildBusy,
      folderPath,
      draftsByGame,
      targetMode,
      selectedDrive,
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

  const handleStartAcnhBuild = useCallback(
    async (request: AcnhBuildRequest, meta: AcnhExternalBuildMeta) => {
      if (!inTauri) {
        showToast(tRef.current.acnhDesktopOnlyNotice, "info");
        return;
      }
      if (buildLockRef.current || activeBuild || acnhBuild.building) {
        showToast(tRef.current.activityOtherBuildBusy, "warning");
        return;
      }

      buildLockRef.current = true;
      const acnhGameId = acnhGame?.id ?? "animal-crossing-nh";
      const acnhTitle = acnhGame?.title ?? "Animal Crossing: New Horizons";
      const acnhAccent = acnhGame?.accentHex ?? "#1bb59b";
      const acnhOutputFmt: ByoaOutputFormat =
        meta.targetMode === "decrypt" ? "decrypted" : "wup";
      const canEjectAfter =
        meta.targetMode === "sd_auto" &&
        Boolean(
          drives.find((d) => d.mountPath === meta.writtenDriveMount)
            ?.isRemovable,
        );

      acnhCancelRequestedRef.current = false;
      acnhLastActiveStageRef.current = "inspecting";
      setCompletionModal(null);
      setAcnhBuild({
        building: true,
        cancelling: false,
        progress: {
          stage: "inspecting",
          percent: 0,
          stageCurrent: 0,
          stageTotal: 0,
          speedBytesPerSec: 0,
          detail: "",
          elapsedSeconds: 0,
          destinationPath: meta.destinationPreview,
        },
        lastActiveStage: "inspecting",
        result: null,
        writtenDriveMount: null,
        error: null,
        errorStage: null,
        wasCancelled: false,
        startedAt: Date.now(),
        activeTargetMode: meta.targetMode,
        activeTargetPath: meta.destinationPreview,
        activeRuntimeOnly: meta.runtimeOnly,
      });

      try {
        const result = await invoke<AcnhBuildResult>("acnh_start_build", {
          request,
        });
        setAcnhBuild((prev) => ({
          ...prev,
          building: false,
          cancelling: false,
          result,
          writtenDriveMount: meta.writtenDriveMount,
          progress: prev.progress
            ? {
                ...prev.progress,
                stage: "done",
                percent: 100,
                elapsedSeconds: result.elapsedSeconds,
                destinationPath: result.destinationPath,
              }
            : null,
        }));

        const historyItem: ByoaHistoryItem = {
          id: `${acnhGameId}-${Date.now()}`,
          gameId: acnhGameId,
          gameTitle: acnhTitle,
          gameAccent: acnhAccent,
          outputFormat: acnhOutputFmt,
          targetMode: meta.targetMode,
          state: "done",
          destinationPath: result.destinationPath,
          writtenDriveMount: meta.writtenDriveMount,
          bytesWritten: result.bytesWritten,
          filesWritten: result.filesWritten,
          elapsedMs: Math.round(result.elapsedSeconds * 1000),
          finishedAt: Date.now(),
        };
        setBuildHistory((prev) => [historyItem, ...prev.slice(0, 14)]);
        showToast(tRef.current.acnhToastBuildDone, "success");

        if (openModalGameIdRef.current !== acnhGameId) {
          setCompletionModal({
            title: acnhTitle,
            path: result.destinationPath,
            canEject: canEjectAfter,
            ejectDriveMount: meta.writtenDriveMount,
          });
        }

        if (meta.targetMode === "sd_auto") {
          void refreshDrives(true);
        }
      } catch (err) {
        const msg = String(err);
        const msgLower = msg.toLowerCase();
        const cancelled =
          acnhCancelRequestedRef.current ||
          msgLower.includes("(cancelled)") ||
          msgLower.includes("operation cancelled");
        const historyItem: ByoaHistoryItem = {
          id: `${acnhGameId}-${Date.now()}`,
          gameId: acnhGameId,
          gameTitle: acnhTitle,
          gameAccent: acnhAccent,
          outputFormat: acnhOutputFmt,
          targetMode: meta.targetMode,
          state: cancelled ? "cancelled" : "error",
          failedPhase: cancelled ? undefined : acnhLastActiveStageRef.current,
          errorMessage: cancelled ? undefined : sanitizeUserPaths(msg),
          finishedAt: Date.now(),
        };
        setBuildHistory((prev) => [historyItem, ...prev.slice(0, 14)]);

        if (cancelled) {
          setAcnhBuild((prev) => ({
            ...prev,
            building: false,
            cancelling: false,
            wasCancelled: true,
          }));
          showToast(tRef.current.acnhToastBuildCancelled, "warning");
        } else {
          const failedStage = acnhLastActiveStageRef.current;
          setAcnhBuild((prev) => ({
            ...prev,
            building: false,
            cancelling: false,
            error: msg,
            errorStage: failedStage,
          }));
          showToast(tRef.current.acnhToastBuildFailed, "error");
        }
      } finally {
        buildLockRef.current = false;
        acnhCancelRequestedRef.current = false;
      }
    },
    [inTauri, activeBuild, acnhBuild.building, acnhGame, drives, showToast, refreshDrives],
  );

  const handleCancelAcnhBuild = useCallback(async () => {
    if (!inTauri || !acnhBuild.building || acnhBuild.cancelling) return;
    acnhCancelRequestedRef.current = true;
    setAcnhBuild((prev) => ({ ...prev, cancelling: true }));
    try {
      await invoke<void>("acnh_cancel_build");
    } catch (err) {
      console.error("acnh_cancel_build failed:", err);
      acnhCancelRequestedRef.current = false;
      setAcnhBuild((prev) => ({ ...prev, cancelling: false }));
    }
  }, [inTauri, acnhBuild.building, acnhBuild.cancelling]);

  const handleClearAcnhFeedback = useCallback(() => {
    setAcnhBuild((prev) => ({
      ...prev,
      result: null,
      writtenDriveMount: null,
      error: null,
      errorStage: null,
      wasCancelled: false,
    }));
  }, []);

  const activePercent = buildProgress
    ? Math.min(
        isDownloadPhase(buildProgress.phase) ? 99 : 100,
        Math.max(0, Math.round(buildProgress.percent)),
      )
    : 0;

  const acnhPercent = acnhBuild.progress
    ? Math.min(
        isDownloadPhase(acnhBuild.progress.stage) ? 99 : 100,
        Math.max(0, Math.round(acnhBuild.progress.percent)),
      )
    : 0;

  const effectiveByoaActiveBuild: ActiveByoaBuild | null =
    activeBuild ??
    (acnhBuild.building
      ? {
          gameId: acnhGame?.id ?? "animal-crossing-nh",
          gameTitle: acnhGame?.title ?? "Animal Crossing: New Horizons",
          gameAccent: acnhGame?.accentHex ?? "#1bb59b",
          outputFormat:
            acnhBuild.activeTargetMode === "decrypt" ? "decrypted" : "wup",
          targetMode: acnhBuild.activeTargetMode ?? acnhDraft.targetMode,
          targetPath: acnhBuild.activeTargetPath,
          writtenDriveMount: acnhBuild.writtenDriveMount,
          cancelling: acnhBuild.cancelling,
          startedAt: acnhBuild.startedAt ?? Date.now(),
        }
      : null);

  const completionEjectDrive = completionModal?.ejectDriveMount
    ? (drives.find((d) => d.mountPath === completionModal.ejectDriveMount) ??
      null)
    : null;

  const activeByoaMetric = buildProgress
    ? formatByoaMetric(buildProgress, t)
    : null;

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

      {/* Main Two-Column Workspace */}
      <main className="workspace">
        {/* LEFT/PRIMARY COLUMN: Unified Game Library */}
        <section className="catalog-pane">
          <div className="catalog-heading-row">
            <div className="library-heading">
              <h1>{t.libraryHeading}</h1>
            </div>
            <button
              type="button"
              className="icon-btn"
              aria-label={t.refreshCatalog}
              title={t.refreshCatalog}
              disabled={catalogLoading || isBuilding}
              onClick={async () => {
                const res = await loadCatalog();
                if (res === false) {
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
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={filter === "ready"}
                className={`filter-pill ${filter === "ready" ? "is-active" : ""}`}
                onClick={() => setFilter("ready")}
              >
                <span>{t.filterReady}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={filter === "wip"}
                className={`filter-pill ${filter === "wip" ? "is-active" : ""}`}
                onClick={() => setFilter("wip")}
              >
                <span>{t.filterWip}</span>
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
                  const isAcnhBuilder = game.builder?.engine === "acnh-wiiu-v1";
                  const isDownloadable =
                    isAcnhBuilder || Boolean(byoaInfo?.buildAvailable);
                  const isThisByoaBuilding = activeBuild?.gameId === game.id;
                  const isThisAcnhBuilding = isAcnhBuilder && acnhBuild.building;
                  const isThisBuilding =
                    isThisByoaBuilding || isThisAcnhBuilding;
                  const isThisAcnhDone =
                    isAcnhBuilder &&
                    !acnhBuild.building &&
                    acnhBuild.result !== null;
                  const isThisByoaDone =
                    !isAcnhBuilder &&
                    !isThisByoaBuilding &&
                    (modalCompletedByGame[game.id]?.state === "done" ||
                      buildHistory.some(
                        (h) => h.gameId === game.id && h.state === "done",
                      ));
                  const isThisDone = isThisAcnhDone || isThisByoaDone;

                  const localCover = bundledCovers.has(game.slug)
                    ? `./covers/${game.slug}-cover.webp`
                    : "";
                  const coverUrl =
                    localCover && !failedCovers[localCover]
                      ? localCover
                      : game.coverUrl;
                  const coverBroken = !coverUrl || Boolean(failedCovers[coverUrl]);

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
                          </div>
                        </div>

                        <p className="game-byoa-sub">
                          {t.gameSummaries[game.id] ?? game.summary}
                        </p>

                        {/* Inline Live Build Progress inside Card when running in background */}
                        {isThisByoaBuilding && buildProgress ? (
                          <div className="card-live-row">
                            <div className="card-live-progress">
                              <div className="card-live-top">
                                <span className="card-live-phase">
                                  <span>
                                    {byoaPhaseLabel(
                                      buildProgress.phase,
                                      t,
                                      activeBuild?.targetMode,
                                      buildProgress.currentFile,
                                    )}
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
                              <span>{t.cardBuildingBtn(activePercent)}</span>
                            </button>
                          </div>
                        ) : isThisAcnhBuilding && acnhBuild.progress ? (
                          <div className="card-live-row">
                            <div className="card-live-progress">
                              <div className="card-live-top">
                                <span className="card-live-phase is-acnh">
                                  <span>
                                    {acnhStageLabel(
                                      acnhBuild.progress.stage,
                                      acnhBuild.activeTargetMode ??
                                        acnhDraft.targetMode,
                                      t,
                                      acnhBuild.progress.detail,
                                    )}
                                  </span>
                                </span>
                                <span className="mono card-live-pct">
                                  {acnhPercent}%
                                </span>
                              </div>
                              <div className="progress-track">
                                <div
                                  className="progress-fill is-acnh"
                                  style={{ width: `${acnhPercent}%` }}
                                />
                              </div>
                            </div>

                            <button
                              type="button"
                              className="install-now-btn"
                              onClick={() => setOpenModalGameId(game.id)}
                            >
                              <span>{t.cardBuildingBtn(acnhPercent)}</span>
                            </button>
                          </div>
                        ) : (
                          <div className="game-footer">
                            {isThisDone && (
                              <span className="downloaded-label">
                                <CheckCircle2 size={14} />
                                <span>{t.phaseDone}</span>
                              </span>
                            )}
                            <div className="game-actions" style={{ marginLeft: "auto" }}>
                              <button
                                type="button"
                                className={
                                  isDownloadable
                                    ? "install-now-btn"
                                    : "queue-toggle-btn"
                                }
                                onClick={() => setOpenModalGameId(game.id)}
                              >
                                <span>
                                  {isAcnhBuilder
                                    ? t.acnhOpenBuilderBtn
                                    : isDownloadable
                                      ? t.cardBuildFromCopy
                                      : byoaInfo
                                        ? t.cardInspectCopy
                                        : t.cardComingSoon}
                                </span>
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
          {activeBuild || acnhBuildBusy ? (
            <section className="panel active-target">
              <HardDrive size={15} />
              <span
                className="mono truncate"
                title={
                  activeBuild
                    ? activeBuild.targetPath
                    : acnhBuild.activeTargetPath
                }
              >
                {activeBuild
                  ? activeBuild.targetPath
                  : acnhBuild.activeTargetPath}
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

          {/* Card 2: Persistent Build Progress & History (shown only when active or has items) */}
          {(activeBuild || acnhBuildBusy || buildHistory.length > 0) && (
            <section className="panel queue-panel">
              <div className="panel-header">
                <div className="panel-title">
                  <span>{t.activityPanelTitle}</span>
                </div>
                {buildHistory.length > 0 && !isBuilding && (
                  <button
                    type="button"
                    className="ghost-mini-btn"
                    onClick={() => {
                      setBuildHistory([]);
                      setModalCompletedByGame((prev) => {
                        const next = { ...prev };
                        for (const key of Object.keys(next)) {
                          if (next[key]?.state === "error") next[key] = null;
                        }
                        return next;
                      });
                    }}
                  >
                    <Trash2 size={12} />
                    <span>{t.activityClearHistory}</span>
                  </button>
                )}
              </div>

              {/* Active Background BYOA Build Card */}
              {activeBuild && buildProgress && (
                <div className="transfer-box is-extracting activity-live-card">
                  <div className="activity-live-head">
                    <strong className="truncate activity-live-title">
                      {activeBuild.gameTitle}
                    </strong>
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
                      className="truncate"
                      title={
                        formatByoaCurrentFile(buildProgress.currentFile) ||
                        byoaPhaseLabel(
                          buildProgress.phase,
                          t,
                          activeBuild.targetMode,
                          buildProgress.currentFile,
                        )
                      }
                    >
                      {byoaPhaseLabel(
                        buildProgress.phase,
                        t,
                        activeBuild.targetMode,
                        buildProgress.currentFile,
                      )}
                    </span>
                    {activeByoaMetric && (
                      <span className="mono muted nowrap">
                        {activeByoaMetric}
                      </span>
                    )}
                  </div>

                  <div className="activity-live-actions">
                    <button
                      type="button"
                      className="secondary-btn"
                      onClick={() => setOpenModalGameId(activeBuild.gameId)}
                    >
                      <span>{t.activityOpenProgress}</span>
                    </button>
                    <button
                      type="button"
                      className="secondary-btn is-danger-ghost"
                      onClick={() => void handleCancelBuild()}
                      disabled={activeBuild.cancelling}
                    >
                      <span>
                        {activeBuild.cancelling
                          ? t.acnhCancellingBtn
                          : t.activityCancel}
                      </span>
                    </button>
                  </div>
                </div>
              )}

              {/* Active Background ACNH Build Card */}
              {acnhBuild.building && acnhBuild.progress && (
                <div className="transfer-box is-extracting activity-live-card">
                  <div className="activity-live-head">
                    <strong className="truncate activity-live-title">
                      {acnhGame?.title ?? "Animal Crossing: New Horizons"}
                    </strong>
                    <span className="transfer-pct mono">{acnhPercent}%</span>
                  </div>

                  <div className="progress-track">
                    <div
                      className="progress-fill is-acnh"
                      style={{ width: `${acnhPercent}%` }}
                    />
                  </div>

                  <div className="transfer-file-line">
                    <span
                      className="truncate"
                      title={
                        formatAcnhProgressDetail(acnhBuild.progress.detail) ||
                        acnhStageLabel(
                          acnhBuild.progress.stage,
                          acnhBuild.activeTargetMode ?? acnhDraft.targetMode,
                          t,
                          acnhBuild.progress.detail,
                        )
                      }
                    >
                      {acnhStageLabel(
                        acnhBuild.progress.stage,
                        acnhBuild.activeTargetMode ?? acnhDraft.targetMode,
                        t,
                        acnhBuild.progress.detail,
                      )}
                    </span>
                  </div>

                  <div className="activity-live-actions">
                    <button
                      type="button"
                      className="secondary-btn"
                      onClick={() =>
                        setOpenModalGameId(acnhGame?.id ?? "animal-crossing-nh")
                      }
                    >
                      <span>{t.activityOpenProgress}</span>
                    </button>
                    <button
                      type="button"
                      className="secondary-btn is-danger-ghost"
                      onClick={() => void handleCancelAcnhBuild()}
                      disabled={acnhBuild.cancelling}
                    >
                      <span>
                        {acnhBuild.cancelling
                          ? t.acnhCancellingBtn
                          : t.activityCancel}
                      </span>
                    </button>
                  </div>
                </div>
              )}

              {/* History List */}
              {buildHistory.length > 0 && (
                <div className="queue-list">
                  {buildHistory.map((item) => {
                    const isErrorItem = item.state === "error";
                    const reopenErrorModal = () => {
                      if (!isErrorItem) return;
                      if (
                        item.gameId !==
                        (acnhGame?.id ?? "animal-crossing-nh")
                      ) {
                        setModalCompletedByGame((prev) => ({
                          ...prev,
                          [item.gameId]: prev[item.gameId] ?? item,
                        }));
                      }
                      setOpenModalGameId(item.gameId);
                    };

                    return (
                      <div
                        key={item.id}
                        className={`queue-item is-${item.state}${
                          isErrorItem ? " is-clickable" : ""
                        }`}
                        role={isErrorItem ? "button" : undefined}
                        tabIndex={isErrorItem ? 0 : undefined}
                        onClick={isErrorItem ? reopenErrorModal : undefined}
                        onKeyDown={
                          isErrorItem
                            ? (e) => {
                                if (e.key === "Enter" || e.key === " ") {
                                  e.preventDefault();
                                  reopenErrorModal();
                                }
                              }
                            : undefined
                        }
                        title={
                          isErrorItem
                            ? `${item.gameTitle} — ${t.activityOpenProgress}`
                            : undefined
                        }
                      >
                        <div className="queue-item-body">
                          <div
                            className="queue-item-title"
                            title={item.gameTitle}
                          >
                            {item.gameTitle}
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
                          {isErrorItem && (
                            <AlertTriangle size={15} className="err-icon" />
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>
          )}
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

      {/* Per-Game Build Modal (ACNH uses dedicated 3-step builder; other games use ByoaModal) */}
      {activeModalGame &&
        (activeModalGame.builder?.engine === "acnh-wiiu-v1" ? (
          (() => {
            const localCover = bundledCovers.has(activeModalGame.slug)
              ? `./covers/${activeModalGame.slug}-cover.webp`
              : "";
            const coverUrl =
              localCover && !failedCovers[localCover]
                ? localCover
                : activeModalGame.coverUrl;
            const coverBroken = !coverUrl || Boolean(failedCovers[coverUrl]);

            return (
              <AcnhBuilderPanel
                key={activeModalGame.id}
                mode="modal"
                game={activeModalGame}
                builderConfig={activeModalGame.builder}
                coverUrl={coverUrl}
                coverBroken={coverBroken}
                onCoverError={() =>
                  setFailedCovers((prev) => ({
                    ...prev,
                    [coverUrl]: true,
                  }))
                }
                t={t}
                inTauri={inTauri}
                drives={drives}
                loadingDrives={loadingDrives}
                onRefreshDrives={refreshDrives}
                onEjectDrive={handleEjectDrive}
                ejectingDrive={ejectingDrive}
                onOpenFolder={handleOpenFolder}
                onShowToast={showToast}
                onClose={() => setOpenModalGameId(null)}
                sessionDraft={acnhDraft}
                onUpdateSessionDraft={setAcnhDraft}
                buildState={acnhBuild}
                onStartBuildExternal={handleStartAcnhBuild}
                onCancelBuildExternal={handleCancelAcnhBuild}
                onClearBuildFeedbackExternal={handleClearAcnhFeedback}
                otherBuildBusy={activeBuild !== null}
              />
            );
          })()
        ) : (
          (() => {
            const byoaInfo = byoaMap.get(activeModalGame.id) ?? null;
            const localCover = bundledCovers.has(activeModalGame.slug)
              ? `./covers/${activeModalGame.slug}-cover.webp`
              : "";
            const coverUrl =
              localCover && !failedCovers[localCover]
                ? localCover
                : activeModalGame.coverUrl;
            const coverBroken = !coverUrl || Boolean(failedCovers[coverUrl]);
            const draft =
              draftsByGame[activeModalGame.id] ?? createEmptyByoaDraft(byoaInfo);

            return (
              <ByoaModal
                key={activeModalGame.id}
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
                drives={drives}
                loadingDrives={loadingDrives}
                onRefreshDrives={refreshDrives}
                targetMode={targetMode}
                selectedDriveId={selectedDriveId}
                onSelectDrive={setSelectedDriveId}
                folderPath={folderPath}
                resolvedTargetPath={resolvedTargetPath}
                selectedDrive={selectedDrive}
                onPickTargetFolder={() => void handlePickFolder(false)}
                draft={draft}
                onUpdateDraft={(updater) =>
                  updateDraftForGame(activeModalGame.id, updater)
                }
                activeBuild={effectiveByoaActiveBuild}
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
                escapeDisabled={Boolean(completionModal)}
                onStartBuild={(g, info, fmt, mode) =>
                  void handleStartBuild(g, info, fmt, mode)
                }
                onCancelBuild={() => void handleCancelBuild()}
                onClose={() => setOpenModalGameId(null)}
                onOpenFolder={(p) => void handleOpenFolder(p)}
                onEjectDrive={(d) => void handleEjectDrive(d)}
                onOpenExternalUrl={openExternalUrl}
                onShowToast={showToast}
              />
            );
          })()
        ))}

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
              <strong>{completionModal.title}</strong>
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
              {completionModal.canEject && completionEjectDrive && (
                <button
                  type="button"
                  className="secondary-btn is-emerald"
                  onClick={() => void handleEjectDrive(completionEjectDrive)}
                  disabled={ejectingDrive || !completionEjectDrive.isRemovable}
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
