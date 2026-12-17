import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronRight,
  Clock,
  Eye,
  EyeOff,
  FileArchive,
  Folder,
  FolderOpen,
  Gauge,
  Hammer,
  HardDrive,
  KeyRound,
  Loader2,
  PackageOpen,
  RefreshCw,
  Sparkles,
  Trash2,
  Unplug,
  Upload,
  X,
  Zap,
} from "lucide-react";
import {
  formatBytes,
  formatEta,
  formatSpeed,
  type LauncherStrings,
} from "./i18n";
import type {
  AcnhBuildProgress,
  AcnhBuildRequest,
  AcnhBuildResult,
  AcnhCacheStatus,
  DriveInfo,
  GameBuilderConfig,
  GameEntry,
  SwitchSourceInspection,
  TargetMode,
} from "./types";

export interface AcnhBuilderPanelProps {
  mode: "modal" | "standalone";
  game?: GameEntry | null;
  builderConfig?: GameBuilderConfig | null;
  t: LauncherStrings;
  inTauri: boolean;
  drives: DriveInfo[];
  loadingDrives: boolean;
  onRefreshDrives: (silent?: boolean) => Promise<void> | void;
  onEjectDrive: (drive: DriveInfo | null) => Promise<void> | void;
  ejectingDrive: boolean;
  onOpenFolder: (path: string) => Promise<void> | void;
  onShowToast: (
    text: string,
    tone?: "info" | "success" | "warning" | "error",
  ) => void;
  initialTargetMode?: TargetMode;
  initialDriveId?: string;
  initialFolderPath?: string;
  onClose?: () => void;
  onBuildBusyChange?: (busy: boolean) => void;
}

const DEFAULT_WUP_FOLDER = "ACNH_WiiU_WUP_NoLog";
const DEFAULT_UNPACKED_FOLDER = "ACNH_WiiU";
const SD_TARGET_MIN_FREE_BYTES = 8 * 1024 * 1024 * 1024;
const SD_FAST_UPDATE_MIN_FREE_BYTES = 1024 * 1024 * 1024;
const BYTE_PROGRESS_STAGES = new Set([
  "downloading_kit",
  "extracting_switch",
  "packing_wup",
  "copying_sd",
]);
const HEX_COMMON_KEY_RE = /^[0-9a-fA-F]{32}$/;

function joinDisplayPath(base: string, suffix: string): string {
  const cleanBase = base.replace(/[\\/]+$/, "");
  const sep = cleanBase.includes("\\") && !cleanBase.includes("/") ? "\\" : "/";
  const normalizedSuffix = suffix.replace(/\//g, sep).replace(/^[\\/]+/, "");
  return `${cleanBase}${sep}${normalizedSuffix}`;
}

function pathBasename(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  const parts = trimmed.split(/[\\/]/);
  return parts[parts.length - 1] || trimmed;
}

function formatOtpChipLabel(path: string, disambiguate: boolean): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  const parts = trimmed.split(/[\\/]/).filter(Boolean);
  if (parts.length === 0) return trimmed;
  const base = parts[parts.length - 1];
  if (!disambiguate || parts.length < 2) return base;
  return `${parts[parts.length - 2]}/${base}`;
}

function formatStageMetric(
  progress: AcnhBuildProgress,
  displayPercent: number,
  t: LauncherStrings,
): string {
  const isByteStage =
    BYTE_PROGRESS_STAGES.has(progress.stage) &&
    progress.stageTotal >= 1024 * 1024;
  if (progress.speedBytesPerSec > 0) {
    if (isByteStage) {
      return `${formatSpeed(progress.speedBytesPerSec, t)} · ${formatBytes(progress.stageCurrent, t)} / ${formatBytes(progress.stageTotal, t)}`;
    }
    return formatSpeed(progress.speedBytesPerSec, t);
  }
  if (progress.stageTotal > 0) {
    if (isByteStage) {
      return `${formatBytes(progress.stageCurrent, t)} / ${formatBytes(progress.stageTotal, t)}`;
    }
    return `${progress.stageCurrent}/${progress.stageTotal}`;
  }
  return `${displayPercent}%`;
}

function formatDetectedFormat(format: string): string {
  const normalized = format.trim().toLowerCase();
  if (!normalized || normalized === "unknown") return "FILE";
  return normalized.toUpperCase();
}

function stageLabel(
  stage: string,
  targetMode: TargetMode,
  t: LauncherStrings,
): string {
  switch (stage) {
    case "inspecting":
      return t.acnhStageInspecting;
    case "downloading_kit":
      return t.acnhStageDownloadingKit;
    case "extracting_switch":
      return t.acnhStageExtractingSwitch;
    case "lifting_code":
      return t.acnhStageLiftingCode;
    case "compiling_rpls":
      return t.acnhStageCompilingRpls;
    case "compiling_shaders":
      return t.acnhStageCompilingShaders;
    case "converting_romfs":
      return t.acnhStageConvertingRomfs;
    case "staging_title":
      return t.acnhStageStagingTitle;
    case "packing_wup":
      return t.acnhStagePackingWup;
    case "verifying_wup":
      return t.acnhStageVerifyingWup;
    case "copying_sd":
      return targetMode === "decrypt"
        ? t.acnhStageCopyingFiles
        : t.acnhStageCopyingSd;
    case "done":
      return t.acnhStageDone;
    case "cancelled":
      return t.acnhStageCancelled;
    case "error":
      return t.acnhStageError;
    default:
      return t.acnhStageUnknown;
  }
}

export default function AcnhBuilderPanel({
  mode,
  game,
  builderConfig,
  t,
  inTauri,
  drives,
  loadingDrives,
  onRefreshDrives,
  onEjectDrive,
  ejectingDrive,
  onOpenFolder,
  onShowToast,
  initialTargetMode,
  initialDriveId = "",
  initialFolderPath = "",
  onClose,
  onBuildBusyChange,
}: AcnhBuilderPanelProps) {
  const effectiveConfig = builderConfig ?? game?.builder ?? null;
  const wupFolderName = effectiveConfig?.wupFolderName || DEFAULT_WUP_FOLDER;
  const sdRequiredFreeBytes =
    effectiveConfig?.requiredFreeBytes && effectiveConfig.requiredFreeBytes > 0
      ? Math.min(effectiveConfig.requiredFreeBytes, SD_TARGET_MIN_FREE_BYTES)
      : SD_TARGET_MIN_FREE_BYTES;

  // Source & inspection state (Step 1)
  const [sourcePath, setSourcePath] = useState<string>("");
  const [prodKeysPath, setProdKeysPath] = useState<string>("");
  const [inspection, setInspection] = useState<SwitchSourceInspection | null>(
    null,
  );
  const [inspecting, setInspecting] = useState<boolean>(false);
  const [inspectError, setInspectError] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState<boolean>(false);
  const [useCachedFastUpdate, setUseCachedFastUpdate] =
    useState<boolean>(false);

  // Target & Wii U key state (Step 2)
  const [targetMode, setTargetMode] = useState<TargetMode>(
    () => initialTargetMode ?? (drives.length > 0 ? "sd_auto" : "folder"),
  );
  const [selectedDriveId, setSelectedDriveId] =
    useState<string>(initialDriveId);
  const [folderPath, setFolderPath] = useState<string>(initialFolderPath);

  const [otpCandidates, setOtpCandidates] = useState<string[]>([]);
  const [otpMode, setOtpMode] = useState<"file" | "hex">("file");
  const [otpFilePath, setOtpFilePath] = useState<string>("");
  const [commonKeyHex, setCommonKeyHex] = useState<string>("");
  const [showCommonKey, setShowCommonKey] = useState<boolean>(false);
  const [editingOtp, setEditingOtp] = useState<boolean>(false);

  // Cache status state
  const [cacheStatus, setCacheStatus] = useState<AcnhCacheStatus | null>(null);
  const [clearingCache, setClearingCache] = useState<boolean>(false);

  // Live build state (Step 3)
  const [isBuilding, setIsBuilding] = useState<boolean>(false);
  const [cancelling, setCancelling] = useState<boolean>(false);
  const [buildProgress, setBuildProgress] = useState<AcnhBuildProgress | null>(
    null,
  );
  const [buildResult, setBuildResult] = useState<AcnhBuildResult | null>(null);
  const [writtenDriveMount, setWrittenDriveMount] = useState<string | null>(
    null,
  );
  const [buildError, setBuildError] = useState<string | null>(null);
  const [wasCancelled, setWasCancelled] = useState<boolean>(false);
  const [localElapsedSec, setLocalElapsedSec] = useState<number>(0);

  const mountedRef = useRef<boolean>(true);
  const inspectSeqRef = useRef<number>(0);
  const otpSeqRef = useRef<number>(0);
  const prevOtpCandidatesRef = useRef<string[]>([]);
  const isBuildingRef = useRef<boolean>(false);
  const cancelRequestedRef = useRef<boolean>(false);
  const sourcePathRef = useRef<string>("");
  const prodKeysPathRef = useRef<string>("");
  const buildStartedAtRef = useRef<number>(0);
  const userTouchedTargetRef = useRef<boolean>(Boolean(initialTargetMode));

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    isBuildingRef.current = isBuilding;
    onBuildBusyChange?.(isBuilding);
  }, [isBuilding, onBuildBusyChange]);

  useEffect(() => {
    sourcePathRef.current = sourcePath;
  }, [sourcePath]);

  useEffect(() => {
    prodKeysPathRef.current = prodKeysPath;
  }, [prodKeysPath]);

  // Keep selected drive synced when drives list changes
  useEffect(() => {
    if (drives.length === 0) {
      if (selectedDriveId) setSelectedDriveId("");
      return;
    }
    if (!userTouchedTargetRef.current && targetMode === "folder" && !folderPath) {
      setTargetMode("sd_auto");
    }
    if (selectedDriveId && drives.some((d) => d.id === selectedDriveId)) {
      return;
    }
    const preferred =
      drives.find((d) => d.isLikelyWiiuSd) ??
      drives.find((d) => d.isRemovable) ??
      drives[0];
    setSelectedDriveId(preferred ? preferred.id : "");
  }, [drives, selectedDriveId, targetMode, folderPath]);

  const driveIdsKey = useMemo(
    () => drives.map((d) => `${d.id}\0${d.mountPath}`).join("\n"),
    [drives],
  );

  // Query cache status and otp.bin candidates on mount (and re-discover otp.bin on drive changes)
  const refreshCacheStatus = useCallback(async () => {
    if (!inTauri) return;
    try {
      const status = await invoke<AcnhCacheStatus>("acnh_cache_status");
      if (mountedRef.current) {
        setCacheStatus(status);
        if (!status.canFastUpdateRuntime) {
          setUseCachedFastUpdate(false);
        }
      }
    } catch (err) {
      console.warn("acnh_cache_status failed:", err);
    }
  }, [inTauri]);

  const discoverOtpFiles = useCallback(async () => {
    if (!inTauri) return;
    const seq = ++otpSeqRef.current;
    try {
      const found = await invoke<string[]>("acnh_discover_otp");
      if (!mountedRef.current || seq !== otpSeqRef.current) return;
      const prevCandidates = prevOtpCandidatesRef.current;
      prevOtpCandidatesRef.current = found;
      setOtpCandidates(found);
      setOtpFilePath((prev) => {
        if (!prev) return found[0] ?? "";
        if (found.includes(prev)) return prev;
        if (prevCandidates.includes(prev)) return "";
        return prev;
      });
    } catch (err) {
      console.warn("acnh_discover_otp failed:", err);
    }
  }, [inTauri]);

  useEffect(() => {
    void refreshCacheStatus();
  }, [refreshCacheStatus]);

  useEffect(() => {
    void discoverOtpFiles();
  }, [discoverOtpFiles, driveIdsKey]);

  // Listen to live acnh-build-progress events
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen<AcnhBuildProgress>("acnh-build-progress", (event) => {
      if (!active || !mountedRef.current) return;
      setBuildProgress(event.payload);
    })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch((err) => {
        console.error("Failed to attach acnh-build-progress listener:", err);
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri]);

  // Tick local elapsed seconds smoothly while building
  useEffect(() => {
    if (!isBuilding) return;
    buildStartedAtRef.current = Date.now();
    setLocalElapsedSec(0);
    const id = window.setInterval(() => {
      setLocalElapsedSec(
        Math.floor((Date.now() - buildStartedAtRef.current) / 1000),
      );
    }, 1000);
    return () => window.clearInterval(id);
  }, [isBuilding]);

  // Inspect selected Switch v1.0.0 source
  const inspectSwitchSource = useCallback(
    async (path: string, explicitProdKeys?: string | null) => {
      const cleanPath = path.trim();
      if (!cleanPath) return;

      const seq = ++inspectSeqRef.current;
      setUseCachedFastUpdate(false);
      setSourcePath(cleanPath);
      setBuildResult(null);
      setWrittenDriveMount(null);
      setBuildError(null);
      setWasCancelled(false);
      setInspectError(null);

      if (!inTauri) {
        setInspection(null);
        return;
      }

      setInspecting(true);
      const keysToUse =
        explicitProdKeys !== undefined
          ? explicitProdKeys
          : prodKeysPathRef.current.trim() || null;

      try {
        let result = await invoke<SwitchSourceInspection>(
          "acnh_inspect_source",
          {
            sourcePath: cleanPath,
            prodKeysPath: keysToUse,
          },
        );
        if (!mountedRef.current || seq !== inspectSeqRef.current) return;

        if (result.needsProdKeys) {
          if (result.detectedProdKeysPath) {
            setProdKeysPath(result.detectedProdKeysPath);
          } else if (!keysToUse) {
            try {
              const discovered = await invoke<string | null>(
                "acnh_discover_prod_keys",
                { sourcePath: cleanPath },
              );
              if (
                discovered &&
                mountedRef.current &&
                seq === inspectSeqRef.current
              ) {
                setProdKeysPath(discovered);
                result = await invoke<SwitchSourceInspection>(
                  "acnh_inspect_source",
                  {
                    sourcePath: cleanPath,
                    prodKeysPath: discovered,
                  },
                );
              }
            } catch {
              // Fall back to the initial inspection result.
            }
          }
        }

        if (!mountedRef.current || seq !== inspectSeqRef.current) return;
        setInspection(result);
      } catch (err) {
        if (!mountedRef.current || seq !== inspectSeqRef.current) return;
        setInspection(null);
        setInspectError(String(err));
      } finally {
        if (mountedRef.current && seq === inspectSeqRef.current) {
          setInspecting(false);
        }
      }
    },
    [inTauri],
  );

  // Native Tauri drag-and-drop listener (guarded when !inTauri)
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active || !mountedRef.current) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          if (!isBuildingRef.current) {
            setIsDragOver(true);
          }
        } else if (payload.type === "leave") {
          setIsDragOver(false);
        } else if (payload.type === "drop") {
          setIsDragOver(false);
          if (isBuildingRef.current || payload.paths.length === 0) return;

          let droppedProdKeys: string | null = null;
          let droppedOtp: string | null = null;
          let droppedSource: string | null = null;

          for (const rawPath of payload.paths) {
            const p = rawPath?.trim();
            if (!p) continue;
            const baseLower = pathBasename(p).toLowerCase();
            if (baseLower === "prod.keys") {
              droppedProdKeys = p;
            } else if (baseLower.endsWith(".keys")) {
              if (!droppedProdKeys) droppedProdKeys = p;
            } else if (baseLower === "otp.bin") {
              if (!droppedOtp) droppedOtp = p;
            } else if (!droppedSource) {
              droppedSource = p;
            }
          }

          if (droppedProdKeys) {
            prodKeysPathRef.current = droppedProdKeys;
            setProdKeysPath(droppedProdKeys);
          }
          if (droppedOtp) {
            setOtpMode("file");
            setOtpFilePath(droppedOtp);
            setEditingOtp(false);
          }

          if (droppedSource) {
            void inspectSwitchSource(
              droppedSource,
              droppedProdKeys ?? undefined,
            );
          } else {
            if (droppedProdKeys && sourcePathRef.current) {
              void inspectSwitchSource(sourcePathRef.current, droppedProdKeys);
            }
            if (droppedProdKeys || droppedOtp) {
              const labels: string[] = [];
              if (droppedProdKeys) labels.push(pathBasename(droppedProdKeys));
              if (droppedOtp) labels.push(pathBasename(droppedOtp));
              onShowToast(`${t.acnhOtpReady}: ${labels.join(", ")}`, "success");
            }
          }
        }
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch((err) => {
        console.warn("onDragDropEvent listener failed:", err);
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri, inspectSwitchSource, onShowToast, t.acnhOtpReady]);

  // Escape key closes modal when idle
  const handleRequestClose = useCallback(() => {
    if (mode !== "modal" || !onClose) return;
    if (isBuildingRef.current) {
      onShowToast(t.acnhCloseWarningActive, "warning");
      return;
    }
    onClose();
  }, [mode, onClose, onShowToast, t.acnhCloseWarningActive]);

  useEffect(() => {
    if (mode !== "modal") return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        handleRequestClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mode, handleRequestClose]);

  // Native file & folder pickers
  const handlePickSwitchFile = useCallback(async () => {
    if (!inTauri) {
      onShowToast(t.acnhDesktopOnlyNotice, "info");
      return;
    }
    try {
      const picked = await openDialog({
        multiple: false,
        directory: false,
        title: t.acnhPickFileDialogTitle,
        filters: [
          {
            name: "Switch v1.0.0",
            extensions: [
              "xci",
              "nsp",
              "nsz",
              "xcz",
              "nca",
              "ncz",
              "zip",
              "7z",
            ],
          },
        ],
      });
      if (typeof picked === "string" && picked.trim()) {
        void inspectSwitchSource(picked);
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, inspectSwitchSource, onShowToast, t]);

  const handlePickSwitchFolder = useCallback(async () => {
    if (!inTauri) {
      onShowToast(t.acnhDesktopOnlyNotice, "info");
      return;
    }
    try {
      const picked = await openDialog({
        multiple: false,
        directory: true,
        title: t.acnhPickFolderDialogTitle,
      });
      if (typeof picked === "string" && picked.trim()) {
        void inspectSwitchSource(picked);
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, inspectSwitchSource, onShowToast, t]);

  const handlePickProdKeys = useCallback(async () => {
    if (!inTauri) {
      onShowToast(t.acnhDesktopOnlyNotice, "info");
      return;
    }
    try {
      const picked = await openDialog({
        multiple: false,
        directory: false,
        title: t.acnhProdKeysDialogTitle,
        filters: [{ name: "Switch Keys", extensions: ["keys", "txt"] }],
      });
      if (typeof picked === "string" && picked.trim()) {
        setProdKeysPath(picked);
        if (sourcePathRef.current) {
          void inspectSwitchSource(sourcePathRef.current, picked);
        }
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, inspectSwitchSource, onShowToast, t]);

  const handlePickOutputFolder = useCallback(async () => {
    if (!inTauri) {
      onShowToast(t.toastFolderPickerDesktopOnly, "info");
      return;
    }
    try {
      const picked = await openDialog({
        multiple: false,
        directory: true,
        title: t.folderTitle,
      });
      if (typeof picked === "string" && picked.trim()) {
        userTouchedTargetRef.current = true;
        setFolderPath(picked);
      }
    } catch (err) {
      onShowToast(t.toastFolderPickerFailed(String(err)), "error");
    }
  }, [inTauri, onShowToast, t]);

  const handlePickOtpFile = useCallback(async () => {
    if (!inTauri) {
      onShowToast(t.acnhDesktopOnlyNotice, "info");
      return;
    }
    try {
      const picked = await openDialog({
        multiple: false,
        directory: false,
        title: t.acnhOtpDialogTitle,
        filters: [{ name: "Wii U OTP", extensions: ["bin"] }],
      });
      if (typeof picked === "string" && picked.trim()) {
        setOtpMode("file");
        setOtpFilePath(picked);
        setEditingOtp(false);
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, onShowToast, t]);

  const handleClearCache = useCallback(async () => {
    if (!inTauri || isBuilding || clearingCache) return;
    setClearingCache(true);
    try {
      await invoke<void>("acnh_clear_cache", { keepKit: true });
      if (mountedRef.current) {
        setUseCachedFastUpdate(false);
        onShowToast(t.acnhClearCacheDone, "success");
        await refreshCacheStatus();
      }
    } catch (err) {
      if (mountedRef.current) {
        onShowToast(t.acnhClearCacheFailed(String(err)), "error");
      }
    } finally {
      if (mountedRef.current) {
        setClearingCache(false);
      }
    }
  }, [inTauri, isBuilding, clearingCache, onShowToast, refreshCacheStatus, t]);

  // Derived target & key validity
  const selectedDrive = useMemo(
    () => drives.find((d) => d.id === selectedDriveId) ?? null,
    [drives, selectedDriveId],
  );

  const isUnpacked = targetMode === "decrypt";
  const resolvedTargetPath =
    targetMode === "sd_auto" ? (selectedDrive?.mountPath ?? "") : folderPath;

  const hasTarget = resolvedTargetPath.trim().length > 0;
  const needsWiiuKey = !isUnpacked;

  const normalizedCommonKey = useMemo(
    () => commonKeyHex.replace(/\s+/g, ""),
    [commonKeyHex],
  );
  const isCommonKeyValid = HEX_COMMON_KEY_RE.test(normalizedCommonKey);

  const effectiveOtpOrKey = useMemo<string | null>(() => {
    if (!needsWiiuKey) return null;
    if (otpMode === "file") {
      return otpFilePath.trim() ? otpFilePath.trim() : null;
    }
    return isCommonKeyValid ? normalizedCommonKey : null;
  }, [
    needsWiiuKey,
    otpMode,
    otpFilePath,
    isCommonKeyValid,
    normalizedCommonKey,
  ]);

  const hasValidWiiuKey = !needsWiiuKey || effectiveOtpOrKey !== null;

  const sdSpaceInsufficient = useMemo(() => {
    if (targetMode !== "sd_auto" || !selectedDrive) return false;
    return (
      selectedDrive.totalBytes > 0 &&
      selectedDrive.freeBytes < sdRequiredFreeBytes
    );
  }, [targetMode, selectedDrive, sdRequiredFreeBytes]);

  const sdFastUpdateSpaceInsufficient = useMemo(() => {
    if (targetMode !== "sd_auto" || !selectedDrive) return false;
    return (
      selectedDrive.totalBytes > 0 &&
      selectedDrive.freeBytes < SD_FAST_UPDATE_MIN_FREE_BYTES
    );
  }, [targetMode, selectedDrive]);

  const activeSpaceInsufficient = useCachedFastUpdate
    ? sdFastUpdateSpaceInsufficient
    : sdSpaceInsufficient;

  const writtenDrive = useMemo(() => {
    if (
      !buildResult ||
      buildResult.targetMode !== "sd_auto" ||
      !writtenDriveMount
    ) {
      return null;
    }
    if (selectedDrive && selectedDrive.mountPath !== writtenDriveMount) {
      return null;
    }
    const match =
      drives.find((d) => d.mountPath === writtenDriveMount) ?? null;
    return match?.isRemovable ? match : null;
  }, [buildResult, writtenDriveMount, drives, selectedDrive]);

  const handleSelectTargetMode = useCallback(
    (nextMode: TargetMode) => {
      userTouchedTargetRef.current = true;
      if (nextMode === targetMode) return;
      setTargetMode(nextMode);
      setBuildResult(null);
      setWrittenDriveMount(null);
      setBuildError(null);
      setWasCancelled(false);
      if (nextMode === "sd_auto" && inTauri && !isBuilding) {
        void onRefreshDrives(true);
      }
    },
    [targetMode, inTauri, isBuilding, onRefreshDrives],
  );

  const handleResetSource = useCallback(() => {
    inspectSeqRef.current += 1;
    setInspecting(false);
    setUseCachedFastUpdate(false);
    setSourcePath("");
    setInspection(null);
    setInspectError(null);
    setBuildError(null);
    setWasCancelled(false);
  }, []);

  const destinationPreview = useMemo(() => {
    if (!hasTarget) return "";
    if (targetMode === "sd_auto") {
      return joinDisplayPath(resolvedTargetPath, `install/${wupFolderName}/`);
    }
    if (targetMode === "folder") {
      return joinDisplayPath(resolvedTargetPath, `${wupFolderName}/`);
    }
    return joinDisplayPath(resolvedTargetPath, `${DEFAULT_UNPACKED_FOLDER}/`);
  }, [hasTarget, targetMode, resolvedTargetPath, wupFolderName]);

  // Progressive 3-step readiness
  const step1Complete =
    (useCachedFastUpdate && Boolean(cacheStatus?.canFastUpdateRuntime)) ||
    (Boolean(sourcePath.trim()) &&
      !inspecting &&
      Boolean(inspection?.isValidV100 || inspection?.verificationDeferred));

  const step2Unlocked = step1Complete;
  const step2Complete =
    step2Unlocked && hasTarget && hasValidWiiuKey && !activeSpaceInsufficient;
  const step3Unlocked = step1Complete && step2Complete;

  const canStartBuild = inTauri && !isBuilding && step3Unlocked;

  const startBuild = useCallback(
    async (runtimeOnlyUpdate: boolean) => {
      if (!inTauri) {
        onShowToast(t.acnhDesktopOnlyNotice, "info");
        return;
      }
      if (!hasTarget) {
        onShowToast(t.toastSelectTargetFirst, "warning");
        return;
      }
      const insufficientSpace = runtimeOnlyUpdate
        ? sdFastUpdateSpaceInsufficient
        : sdSpaceInsufficient;
      if (insufficientSpace) {
        onShowToast(
          t.acnhInsufficientSdSpace(
            formatBytes(
              runtimeOnlyUpdate
                ? SD_FAST_UPDATE_MIN_FREE_BYTES
                : sdRequiredFreeBytes,
              t,
            ),
            formatBytes(selectedDrive?.freeBytes ?? 0, t),
          ),
          "error",
        );
        return;
      }
      if (needsWiiuKey && !effectiveOtpOrKey) {
        onShowToast(t.acnhOtpTitle, "warning");
        return;
      }
      if (
        !runtimeOnlyUpdate &&
        (!sourcePath.trim() ||
          (!inspection?.isValidV100 && !inspection?.verificationDeferred))
      ) {
        onShowToast(t.acnhSourceInvalidBadge, "warning");
        return;
      }

      const writtenMount =
        targetMode === "sd_auto" ? resolvedTargetPath.trim() : null;

      cancelRequestedRef.current = false;
      setIsBuilding(true);
      setCancelling(false);
      setBuildResult(null);
      setWrittenDriveMount(null);
      setBuildError(null);
      setWasCancelled(false);
      setBuildProgress({
        stage: "inspecting",
        percent: 0,
        stageCurrent: 0,
        stageTotal: 0,
        speedBytesPerSec: 0,
        detail: "",
        elapsedSeconds: 0,
        destinationPath: destinationPreview || resolvedTargetPath,
      });

      const effectiveProdKeys = prodKeysPath.trim()
        ? prodKeysPath.trim()
        : inspection?.detectedProdKeysPath ?? null;

      const request: AcnhBuildRequest = {
        sourcePath: runtimeOnlyUpdate ? "" : sourcePath.trim(),
        prodKeysPath: runtimeOnlyUpdate ? null : effectiveProdKeys,
        otpOrCommonKey: needsWiiuKey ? effectiveOtpOrKey : null,
        targetMode,
        targetPath: resolvedTargetPath.trim(),
        wupFolderName:
          targetMode === "decrypt" ? DEFAULT_UNPACKED_FOLDER : wupFolderName,
        runtimeOnlyUpdate,
        localKitDir: null,
        jobs: null,
        kitManifestFile: effectiveConfig?.kitManifestFileName ?? null,
      };

      try {
        const result = await invoke<AcnhBuildResult>("acnh_start_build", {
          request,
        });
        if (!mountedRef.current) return;
        setBuildResult(result);
        setWrittenDriveMount(writtenMount);
        setBuildProgress((prev) =>
          prev
            ? {
                ...prev,
                stage: "done",
                percent: 100,
                elapsedSeconds: result.elapsedSeconds,
                destinationPath: result.destinationPath,
              }
            : null,
        );
        onShowToast(t.acnhToastBuildDone, "success");
        void refreshCacheStatus();
        if (targetMode === "sd_auto") {
          void onRefreshDrives(true);
        }
      } catch (err) {
        if (!mountedRef.current) return;
        const msg = String(err);
        const msgLower = msg.toLowerCase();
        const cancelled =
          cancelRequestedRef.current ||
          msgLower.includes("(cancelled)") ||
          msgLower.includes("operation cancelled");
        if (cancelled) {
          setWasCancelled(true);
          onShowToast(t.acnhToastBuildCancelled, "warning");
        } else {
          setBuildError(msg);
          onShowToast(t.acnhToastBuildFailed, "error");
        }
        void refreshCacheStatus();
      } finally {
        cancelRequestedRef.current = false;
        if (mountedRef.current) {
          setIsBuilding(false);
          setCancelling(false);
        }
      }
    },
    [
      inTauri,
      hasTarget,
      sdSpaceInsufficient,
      sdFastUpdateSpaceInsufficient,
      sdRequiredFreeBytes,
      selectedDrive?.freeBytes,
      needsWiiuKey,
      effectiveOtpOrKey,
      inspection,
      destinationPreview,
      resolvedTargetPath,
      prodKeysPath,
      sourcePath,
      targetMode,
      wupFolderName,
      effectiveConfig?.kitManifestFileName,
      onShowToast,
      refreshCacheStatus,
      onRefreshDrives,
      t,
    ],
  );

  const handleCancelBuild = useCallback(async () => {
    if (!inTauri || !isBuilding || cancelling) return;
    cancelRequestedRef.current = true;
    setCancelling(true);
    try {
      await invoke<void>("acnh_cancel_build");
    } catch (err) {
      console.error("acnh_cancel_build failed:", err);
    }
  }, [inTauri, isBuilding, cancelling]);

  const displayPercent = buildProgress
    ? Math.max(0, Math.min(100, Math.round(buildProgress.percent)))
    : 0;
  const displayElapsed = Math.max(
    localElapsedSec,
    Math.floor(buildProgress?.elapsedSeconds ?? 0),
  );

  const showProdKeysSection = Boolean(
    !useCachedFastUpdate && inspection?.needsProdKeys && !step1Complete,
  );
  const showOtpEditor =
    needsWiiuKey && hasTarget && (!hasValidWiiuKey || editingOtp);
  const canClearCache = Boolean(
    inTauri &&
      cacheStatus &&
      (cacheStatus.hasCachedGameBuild || cacheStatus.workspaceBytes > 0),
  );

  const primaryBuildLabel = useCachedFastUpdate
    ? t.acnhFastUpdateBtn
    : isUnpacked
      ? t.acnhStartBuildUnpackedBtn
      : t.acnhStartBuildBtn;

  const keySummaryLabel =
    otpMode === "file" && otpFilePath
      ? pathBasename(otpFilePath)
      : t.acnhOtpReady;

  const panelBody = (
    <div className={`acnh-builder-body is-${mode}`}>
      {/* Slim Standalone Game Strip */}
      {mode === "standalone" && (
        <section className="acnh-hero-card is-compact">
          <div className="acnh-hero-cover is-compact">
            <img
              src="./covers/acnh-cover.webp"
              alt="Animal Crossing: New Horizons"
              className="game-cover-img"
            />
          </div>
          <div className="acnh-hero-meta">
            <h1 className="acnh-hero-title">Animal Crossing: New Horizons</h1>
            <p className="acnh-hero-intro">{t.acnhStandaloneIntro}</p>
          </div>
        </section>
      )}

      {/* Desktop-only web preview notice */}
      {!inTauri && (
        <div className="inline-alert is-warn">
          <AlertTriangle size={15} />
          <span>{t.acnhDesktopOnlyNotice}</span>
        </div>
      )}

      {/* Optional compact Fast Cached Update Banner */}
      {!isBuilding &&
        !buildResult &&
        cacheStatus?.canFastUpdateRuntime && (
          <section className="acnh-fast-strip">
            <div className="acnh-fast-strip-left">
              <span className="acnh-fast-icon" aria-hidden="true">
                <Zap size={15} />
              </span>
              <div>
                <div className="acnh-fast-title">{t.acnhFastCardTitle}</div>
                <p className="acnh-fast-sub">{t.acnhFastCardSub}</p>
              </div>
            </div>
            <button
              type="button"
              className={
                useCachedFastUpdate ? "secondary-btn nowrap" : "acnh-fast-btn"
              }
              onClick={() => {
                setBuildError(null);
                setWasCancelled(false);
                setUseCachedFastUpdate((v) => !v);
              }}
            >
              {useCachedFastUpdate ? (
                <span>{t.acnhFastSwitchToCopyBtn}</span>
              ) : (
                <>
                  <Zap size={13} />
                  <span>{t.acnhFastUseCacheBtn}</span>
                </>
              )}
            </button>
          </section>
        )}

      {/* FOCUSED VIEW 1: Active Build Progress */}
      {isBuilding && buildProgress ? (
        <section className="panel acnh-focus-card">
          <div className="acnh-focus-icon is-active" aria-hidden="true">
            <Loader2 size={26} className="spin" />
          </div>
          <div className="acnh-focus-stage">
            {stageLabel(buildProgress.stage, targetMode, t)}
          </div>
          <div className="acnh-focus-pct mono">{displayPercent}%</div>

          <div className="progress-track acnh-focus-track">
            <div
              className="progress-fill is-acnh"
              style={{ width: `${displayPercent}%` }}
            />
          </div>

          <div className="transfer-stats acnh-focus-stats">
            <div className="stat-chip">
              <Gauge size={12} />
              <span className="mono">
                {formatStageMetric(buildProgress, displayPercent, t)}
              </span>
            </div>
            <div className="stat-chip">
              <Clock size={12} />
              <span className="mono">
                {t.acnhElapsedLabel}: {formatEta(displayElapsed, t)}
              </span>
            </div>
          </div>

          {buildProgress.detail && (
            <div
              className="acnh-progress-detail mono truncate"
              title={buildProgress.detail}
            >
              {buildProgress.detail}
            </div>
          )}

          <div className="acnh-focus-actions">
            <button
              type="button"
              className="primary-action-btn is-danger acnh-focus-btn"
              onClick={() => void handleCancelBuild()}
              disabled={cancelling}
            >
              {cancelling ? (
                <Loader2 size={15} className="spin" />
              ) : (
                <X size={15} />
              )}
              <span>
                {cancelling ? t.acnhCancellingBtn : t.acnhCancelBuildBtn}
              </span>
            </button>
          </div>
        </section>
      ) : buildResult ? (
        /* FOCUSED VIEW 2: Build Completed */
        <section className="panel acnh-focus-card is-done">
          <div className="acnh-focus-icon is-done" aria-hidden="true">
            <CheckCircle2 size={28} />
          </div>
          <div className="acnh-focus-stage">
            {buildResult.wasRuntimeOnlyUpdate
              ? t.acnhBuildDoneRuntimeUpdate
              : t.acnhBuildDoneTitle}
          </div>
          <div className="acnh-result-meta mono">
            {t.acnhBuildDoneMeta(
              buildResult.filesWritten,
              formatBytes(buildResult.bytesWritten, t),
              formatEta(buildResult.elapsedSeconds, t),
            )}
          </div>

          <div
            className="modal-path mono acnh-focus-path"
            title={buildResult.destinationPath}
          >
            {buildResult.destinationPath}
          </div>

          <div className="modal-actions-row acnh-focus-actions">
            <button
              type="button"
              className="primary-action-btn acnh-primary-btn acnh-focus-btn"
              onClick={() => void onOpenFolder(buildResult.destinationPath)}
            >
              <FolderOpen size={15} />
              <span>{t.openFolder}</span>
            </button>
            {writtenDrive && (
              <button
                type="button"
                className="secondary-btn is-emerald"
                onClick={() => void onEjectDrive(writtenDrive)}
                disabled={ejectingDrive}
              >
                {ejectingDrive ? (
                  <Loader2 size={14} className="spin" />
                ) : (
                  <Unplug size={14} />
                )}
                <span>{t.safeEjectSd}</span>
              </button>
            )}
            <button
              type="button"
              className="secondary-btn"
              onClick={() => {
                setBuildResult(null);
                setWrittenDriveMount(null);
              }}
            >
              <span>{t.acnhBuildAgainBtn}</span>
            </button>
          </div>
        </section>
      ) : (
        /* PROGRESSIVE 3-STEP FLOW */
        <div className="acnh-etcher-flow">
          {/* ===============================================================
              STEP 1: GAME COPY
             =============================================================== */}
          <section
            className={`panel acnh-step-card ${
              step1Complete ? "is-done" : "is-current"
            } ${isDragOver ? "is-drag-over" : ""}`}
          >
            <div className="acnh-step-head">
              <span
                className={`acnh-step-num ${step1Complete ? "is-done" : "is-current"}`}
              >
                {step1Complete ? <Check size={13} /> : "1"}
              </span>
              <span className="acnh-step-title">{t.acnhStep1Title}</span>
            </div>

            {step1Complete ? (
              <div className="acnh-step-center">
                <div className="acnh-step-glyph is-done" aria-hidden="true">
                  {useCachedFastUpdate ? (
                    <Zap size={24} />
                  ) : (
                    <CheckCircle2 size={24} />
                  )}
                </div>

                <div
                  className="acnh-step-selected-name"
                  title={useCachedFastUpdate ? t.acnhFastCardTitle : sourcePath}
                >
                  {useCachedFastUpdate
                    ? t.acnhFastUsingCacheBadge
                    : pathBasename(sourcePath)}
                </div>

                <div className="acnh-step-meta">
                  {useCachedFastUpdate ? (
                    <span>{t.acnhFastRunningNote}</span>
                  ) : (
                    <>
                      {inspection?.detectedFormat && (
                        <span className="mono muted">
                          {t.acnhFormatLabel(
                            formatDetectedFormat(inspection.detectedFormat),
                          )}
                        </span>
                      )}
                      {inspection && inspection.estimatedRomfsBytes > 0 && (
                        <span className="mono">
                          {t.acnhEstimatedSizeLabel(
                            formatBytes(inspection.estimatedRomfsBytes, t),
                          )}
                        </span>
                      )}
                    </>
                  )}
                </div>

                <button
                  type="button"
                  className="secondary-btn acnh-step-change-btn"
                  onClick={handleResetSource}
                >
                  <span>{t.acnhChangeSourceBtn}</span>
                </button>
              </div>
            ) : inspecting ? (
              <div className="acnh-step-center">
                <div className="acnh-step-glyph is-active" aria-hidden="true">
                  <Loader2 size={24} className="spin" />
                </div>
                <div className="acnh-step-selected-name" title={sourcePath}>
                  {pathBasename(sourcePath)}
                </div>
                <div className="acnh-step-sub">{t.acnhInspectingSource}</div>
              </div>
            ) : (
              <div className="acnh-step-center">
                <div className="acnh-step-glyph is-active" aria-hidden="true">
                  <Upload size={24} />
                </div>

                <div className="acnh-step-sub">
                  {isDragOver ? t.acnhDropTitleActive : t.acnhDropTitle}
                </div>

                <div className="acnh-step-actions">
                  <button
                    type="button"
                    className="primary-action-btn acnh-primary-btn acnh-step-btn"
                    onClick={() => void handlePickSwitchFile()}
                    disabled={inspecting}
                  >
                    <FileArchive size={15} />
                    <span>{t.acnhPickFileBtn}</span>
                  </button>
                  <button
                    type="button"
                    className="secondary-btn acnh-step-btn"
                    onClick={() => void handlePickSwitchFolder()}
                    disabled={inspecting}
                  >
                    <Folder size={14} />
                    <span>{t.acnhPickFolderBtn}</span>
                  </button>
                </div>

                <div className="acnh-step-formats mono">
                  {t.acnhDropFormats}
                </div>

                {/* Inline inspection error / invalid feedback */}
                {sourcePath && inspectError && (
                  <div className="inline-alert is-error acnh-step-alert">
                    <AlertTriangle size={14} />
                    <span>{t.acnhInspectError(inspectError)}</span>
                  </div>
                )}

                {sourcePath && !inspectError && inspection && (
                  <div className="acnh-step-feedback">
                    <span
                      className={`byoa-status-text ${
                        inspection.needsProdKeys && !prodKeysPath.trim()
                          ? "is-warn"
                          : "is-err"
                      }`}
                    >
                      {inspection.needsProdKeys && !prodKeysPath.trim()
                        ? t.acnhSourceNeedsKeysBadge
                        : t.acnhSourceInvalidBadge}
                    </span>
                    {inspection.message && (
                      <p className="acnh-inspect-msg is-warn">
                        {inspection.message}
                      </p>
                    )}
                  </div>
                )}

                {/* Progressive Switch prod.keys box — ONLY shown if needed */}
                {showProdKeysSection && (
                  <div className="acnh-key-box acnh-inline-key-box">
                    <div className="acnh-key-header">
                      <div className="acnh-key-title">
                        <KeyRound size={13} className="acnh-teal-icon" />
                        <span>{t.acnhProdKeysTitle}</span>
                      </div>
                    </div>
                    <p className="acnh-key-hint">{t.acnhProdKeysMissingHint}</p>
                    <button
                      type="button"
                      className="secondary-btn acnh-step-btn"
                      onClick={() => void handlePickProdKeys()}
                    >
                      <Folder size={13} />
                      <span>{t.acnhProdKeysBrowseBtn}</span>
                    </button>
                  </div>
                )}
              </div>
            )}
          </section>

          {/* Connector 1 -> 2 */}
          <div
            className={`acnh-step-arrow ${step1Complete ? "is-unlocked" : ""}`}
            aria-hidden="true"
          >
            <ChevronRight size={20} />
          </div>

          {/* ===============================================================
              STEP 2: TARGET DESTINATION (Locked until Step 1 completes)
             =============================================================== */}
          <section
            className={`panel acnh-step-card ${
              !step2Unlocked
                ? "is-locked"
                : step2Complete
                  ? "is-done"
                  : "is-current"
            }`}
            aria-disabled={!step2Unlocked}
          >
            <div className="acnh-step-head">
              <span
                className={`acnh-step-num ${
                  step2Complete
                    ? "is-done"
                    : step2Unlocked
                      ? "is-current"
                      : ""
                }`}
              >
                {step2Complete ? <Check size={13} /> : "2"}
              </span>
              <span className="acnh-step-title">{t.acnhStep2Title}</span>
              {step2Unlocked && targetMode === "sd_auto" && (
                <button
                  type="button"
                  className="ghost-mini-btn acnh-head-action"
                  onClick={() => void onRefreshDrives(false)}
                  disabled={!inTauri || loadingDrives}
                  title={t.refreshDrivesHint}
                >
                  <RefreshCw
                    size={12}
                    className={loadingDrives ? "spin" : ""}
                  />
                </button>
              )}
            </div>

            {!step2Unlocked ? (
              <div className="acnh-step-center">
                <div className="acnh-step-glyph" aria-hidden="true">
                  <HardDrive size={24} />
                </div>
                <button
                  type="button"
                  className="secondary-btn acnh-step-btn"
                  disabled
                >
                  <span>{t.acnhStep2LockedBtn}</span>
                </button>
                <div className="acnh-step-sub">{t.acnhStep2LockedHint}</div>
              </div>
            ) : (
              <div className="acnh-step-body">
                {/* Clean 2-Way Destination Tabs: SD Card | Folder */}
                <div
                  className="segmented-tabs"
                  role="tablist"
                  aria-label={t.acnhStep2Title}
                >
                  <button
                    type="button"
                    role="tab"
                    aria-selected={targetMode === "sd_auto"}
                    className={`seg-tab ${targetMode === "sd_auto" ? "is-active" : ""}`}
                    onClick={() => handleSelectTargetMode("sd_auto")}
                  >
                    {t.acnhTargetTabSd}
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={targetMode !== "sd_auto"}
                    className={`seg-tab ${targetMode !== "sd_auto" ? "is-active" : ""}`}
                    onClick={() => {
                      if (targetMode === "sd_auto") {
                        handleSelectTargetMode("folder");
                      }
                    }}
                  >
                    {t.acnhTargetTabFolder}
                  </button>
                </div>

                {/* SD Auto Mode */}
                {targetMode === "sd_auto" ? (
                  <div className="sd-section">
                    {drives.length === 0 ? (
                      <div className="empty-drives acnh-compact-empty">
                        <HardDrive size={16} />
                        <span>
                          {inTauri
                            ? t.emptyDrivesTitleTauri
                            : t.emptyDrivesTitleBrowser}
                        </span>
                      </div>
                    ) : (
                      <div className="drive-list acnh-compact-drives">
                        {drives.map((drive) => {
                          const isSelected = drive.id === selectedDriveId;
                          return (
                            <button
                              key={drive.id}
                              type="button"
                              className={`drive-card ${isSelected ? "is-selected" : ""}`}
                              onClick={() => {
                                userTouchedTargetRef.current = true;
                                setSelectedDriveId(drive.id);
                              }}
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
                              <div className="drive-space-row">
                                <span className="mono">
                                  {t.freeLabel(
                                    formatBytes(drive.freeBytes, t),
                                  )}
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
                  </div>
                ) : (
                  <div className="folder-section">
                    <button
                      type="button"
                      className="folder-picker-btn"
                      onClick={() => void handlePickOutputFolder()}
                      disabled={!inTauri}
                    >
                      <Folder size={14} />
                      <span>
                        {folderPath ? t.changeFolder : t.chooseFolder}
                      </span>
                    </button>

                    {folderPath ? (
                      <div className="selected-folder-box">
                        <span
                          className="mono selected-folder-path"
                          title={destinationPreview || folderPath}
                        >
                          {destinationPreview || folderPath}
                        </span>
                      </div>
                    ) : (
                      <div className="folder-empty-hint">
                        {t.folderNotSelected}
                      </div>
                    )}
                  </div>
                )}

                {/* Unpacked folder checkbox — automatically hides Wii U key */}
                <label className="decrypt-option acnh-unpacked-option">
                  <input
                    type="checkbox"
                    checked={isUnpacked}
                    onChange={(e) =>
                      handleSelectTargetMode(
                        e.target.checked ? "decrypt" : "folder",
                      )
                    }
                  />
                  <span>{t.acnhUnpackedOption}</span>
                </label>

                <p className="folder-explain acnh-step-hint">
                  {isUnpacked
                    ? t.acnhTargetUnpackedHint
                    : targetMode === "sd_auto"
                      ? t.acnhTargetSdHint(wupFolderName)
                      : t.acnhTargetFolderHint(wupFolderName)}
                </p>

                {activeSpaceInsufficient && selectedDrive && (
                  <div className="inline-alert is-error">
                    <AlertTriangle size={14} />
                    <span>
                      {t.acnhInsufficientSdSpace(
                        formatBytes(
                          useCachedFastUpdate
                            ? SD_FAST_UPDATE_MIN_FREE_BYTES
                            : sdRequiredFreeBytes,
                          t,
                        ),
                        formatBytes(selectedDrive.freeBytes, t),
                      )}
                    </span>
                  </div>
                )}

                {/* Progressive Wii U Key: ONLY shown when WUP mode AND destination selected */}
                {needsWiiuKey && hasTarget && !showOtpEditor && (
                  <div className="acnh-key-ready-row">
                    <div className="acnh-key-ready-left">
                      <KeyRound size={13} className="ok-icon" />
                      <span className="truncate" title={otpFilePath || undefined}>
                        {t.acnhOtpTitle}: {keySummaryLabel}
                      </span>
                    </div>
                    <button
                      type="button"
                      className="ghost-mini-btn"
                      onClick={() => setEditingOtp(true)}
                    >
                      <span>{t.acnhOtpEditBtn}</span>
                    </button>
                  </div>
                )}

                {showOtpEditor && (
                  <div className="acnh-key-box acnh-inline-key-box">
                    <div className="acnh-key-header">
                      <div className="acnh-key-title">
                        <KeyRound size={13} className="acnh-teal-icon" />
                        <span>{t.acnhOtpTitle}</span>
                      </div>
                      {hasValidWiiuKey && (
                        <button
                          type="button"
                          className="ghost-mini-btn"
                          onClick={() => setEditingOtp(false)}
                        >
                          <Check size={12} />
                        </button>
                      )}
                    </div>

                    <p className="acnh-key-hint">{t.acnhOtpHint}</p>

                    <div className="segmented-tabs acnh-otp-tabs" role="tablist">
                      <button
                        type="button"
                        role="tab"
                        aria-selected={otpMode === "file"}
                        className={`seg-tab ${otpMode === "file" ? "is-active" : ""}`}
                        onClick={() => setOtpMode("file")}
                      >
                        {t.acnhOtpModeFile}
                      </button>
                      <button
                        type="button"
                        role="tab"
                        aria-selected={otpMode === "hex"}
                        className={`seg-tab ${otpMode === "hex" ? "is-active" : ""}`}
                        onClick={() => setOtpMode("hex")}
                      >
                        {t.acnhOtpModeHex}
                      </button>
                    </div>

                    {otpMode === "file" ? (
                      <>
                        <button
                          type="button"
                          className="secondary-btn acnh-step-btn"
                          onClick={() => void handlePickOtpFile()}
                        >
                          <Folder size={13} />
                          <span>{t.acnhOtpBrowseBtn}</span>
                        </button>

                        {otpCandidates.length > 0 && (
                          <div className="acnh-otp-chips">
                            {otpCandidates.map((cand) => {
                              const active = otpFilePath === cand;
                              return (
                                <button
                                  key={cand}
                                  type="button"
                                  className={`acnh-otp-chip mono ${
                                    active ? "is-active" : ""
                                  }`}
                                  onClick={() => {
                                    setOtpFilePath(cand);
                                    setEditingOtp(false);
                                  }}
                                  title={cand}
                                >
                                  {formatOtpChipLabel(
                                    cand,
                                    otpCandidates.length > 1,
                                  )}
                                </button>
                              );
                            })}
                          </div>
                        )}
                      </>
                    ) : (
                      <div className="acnh-hex-input-wrap">
                        <input
                          type={showCommonKey ? "text" : "password"}
                          className={`acnh-hex-input mono ${
                            normalizedCommonKey.length > 0 && !isCommonKeyValid
                              ? "is-invalid"
                              : ""
                          }`}
                          value={commonKeyHex}
                          onChange={(e) => setCommonKeyHex(e.target.value)}
                          placeholder={t.acnhOtpHexPlaceholder}
                          autoComplete="off"
                          autoCorrect="off"
                          autoCapitalize="off"
                          spellCheck={false}
                          maxLength={64}
                        />
                        <button
                          type="button"
                          className="icon-mini-btn acnh-hex-eye"
                          onClick={() => setShowCommonKey((v) => !v)}
                          aria-label={
                            showCommonKey
                              ? t.acnhOtpHideKeyAria
                              : t.acnhOtpShowKeyAria
                          }
                        >
                          {showCommonKey ? (
                            <EyeOff size={14} />
                          ) : (
                            <Eye size={14} />
                          )}
                        </button>
                      </div>
                    )}

                    {otpMode === "hex" &&
                      normalizedCommonKey.length > 0 &&
                      !isCommonKeyValid && (
                        <span className="acnh-field-err">
                          {t.acnhOtpInvalidHex}
                        </span>
                      )}
                  </div>
                )}
              </div>
            )}
          </section>

          {/* Connector 2 -> 3 */}
          <div
            className={`acnh-step-arrow ${step2Complete ? "is-unlocked" : ""}`}
            aria-hidden="true"
          >
            <ChevronRight size={20} />
          </div>

          {/* ===============================================================
              STEP 3: BUILD (Locked until Step 1 & Step 2 complete)
             =============================================================== */}
          <section
            className={`panel acnh-step-card ${
              step3Unlocked ? "is-ready" : "is-locked"
            }`}
            aria-disabled={!step3Unlocked}
          >
            <div className="acnh-step-head">
              <span
                className={`acnh-step-num ${step3Unlocked ? "is-current" : ""}`}
              >
                3
              </span>
              <span className="acnh-step-title">{t.acnhStep3Title}</span>
            </div>

            {!step3Unlocked ? (
              <div className="acnh-step-center">
                <div className="acnh-step-glyph" aria-hidden="true">
                  <Hammer size={24} />
                </div>
                <button
                  type="button"
                  className="primary-action-btn acnh-primary-btn acnh-step-btn"
                  disabled
                >
                  <span>{t.acnhStartBuildBtn}</span>
                </button>
                <div className="acnh-step-sub">{t.acnhStep3LockedHint}</div>
              </div>
            ) : (
              <div className="acnh-step-center">
                <div className="acnh-step-glyph is-active" aria-hidden="true">
                  {useCachedFastUpdate ? (
                    <Zap size={24} />
                  ) : isUnpacked ? (
                    <PackageOpen size={24} />
                  ) : (
                    <Hammer size={24} />
                  )}
                </div>

                <div className="acnh-step-sub">
                  {isUnpacked
                    ? t.acnhPackageUnpackedLabel
                    : t.acnhPackageWupLabel}
                </div>

                <div
                  className="acnh-step-dest mono"
                  title={destinationPreview}
                >
                  {destinationPreview}
                </div>

                <button
                  type="button"
                  className="primary-action-btn acnh-primary-btn acnh-step-btn"
                  onClick={() => void startBuild(useCachedFastUpdate)}
                  disabled={!canStartBuild}
                >
                  {useCachedFastUpdate ? (
                    <Zap size={15} />
                  ) : (
                    <Hammer size={15} />
                  )}
                  <span>{primaryBuildLabel}</span>
                </button>

                <div className="acnh-step-sub">
                  {useCachedFastUpdate
                    ? t.acnhFastRunningNote
                    : t.acnhBuildRunningNote}
                </div>
              </div>
            )}
          </section>
        </div>
      )}

      {/* Cancelled / Error Alerts below steps */}
      {!isBuilding && !buildResult && wasCancelled && (
        <div className="inline-alert is-warn">
          <AlertTriangle size={15} />
          <span>{t.acnhBuildCancelledTitle}</span>
        </div>
      )}

      {!isBuilding && !buildResult && buildError && (
        <div className="acnh-error-box" role="alert">
          <div className="acnh-error-head">
            <AlertTriangle size={15} />
            <span style={{ flex: 1 }}>{t.acnhBuildErrorTitle}</span>
            <button
              type="button"
              className="icon-mini-btn"
              onClick={() => setBuildError(null)}
              aria-label={t.closeNotificationAria}
            >
              <X size={13} />
            </button>
          </div>
          <div className="acnh-error-detail mono">{buildError}</div>
        </div>
      )}

      {/* Quiet Cache Maintenance Footer */}
      {!isBuilding && canClearCache && (
        <div className="acnh-cache-footer">
          <span className="acnh-cache-footer-meta mono">
            {t.acnhCacheStatusMeta(
              formatBytes(cacheStatus?.workspaceBytes ?? 0, t),
            )}
          </span>
          <button
            type="button"
            className="ghost-mini-btn"
            onClick={() => void handleClearCache()}
            disabled={clearingCache}
          >
            {clearingCache ? (
              <Loader2 size={12} className="spin" />
            ) : (
              <Trash2 size={12} />
            )}
            <span>{t.acnhClearCacheBtn}</span>
          </button>
        </div>
      )}
    </div>
  );

  if (mode === "standalone") {
    return <div className="acnh-standalone-container">{panelBody}</div>;
  }

  return (
    <div
      className="modal-backdrop acnh-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-labelledby="acnh-builder-modal-title"
      onClick={handleRequestClose}
    >
      <div
        className="modal-card acnh-modal-card"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="acnh-modal-header">
          <div className="acnh-modal-title-group">
            <span className="acnh-modal-icon" aria-hidden="true">
              <Sparkles size={18} />
            </span>
            <div className="acnh-modal-heading-text">
              <h2 id="acnh-builder-modal-title" className="modal-title">
                {t.acnhModalTitle}
              </h2>
              <p className="acnh-modal-subtitle">{t.acnhModalSubtitle}</p>
            </div>
          </div>

          <button
            type="button"
            className="icon-mini-btn"
            onClick={handleRequestClose}
            aria-label={t.acnhCloseBuilderAria}
            title={t.acnhCloseBuilderAria}
          >
            <X size={16} />
          </button>
        </div>

        <div className="acnh-modal-scroll">{panelBody}</div>
      </div>
    </div>
  );
}
