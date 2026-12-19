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
  Copy,
  Eye,
  EyeOff,
  FileArchive,
  Folder,
  FolderOpen,
  Gamepad2,
  Gauge,
  Hammer,
  HardDrive,
  KeyRound,
  Loader2,
  PackageOpen,
  RefreshCw,
  RotateCcw,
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
  AcnhBuildState,
  AcnhCacheStatus,
  AcnhSessionDraft,
  DriveInfo,
  GameBuilderConfig,
  GameEntry,
  SwitchSourceInspection,
  TargetMode,
} from "./types";

export interface AcnhExternalBuildMeta {
  writtenDriveMount: string | null;
  destinationPreview: string;
  targetMode: TargetMode;
  runtimeOnly: boolean;
}

export interface AcnhBuilderPanelProps {
  mode: "modal" | "standalone";
  game?: GameEntry | null;
  builderConfig?: GameBuilderConfig | null;
  coverUrl?: string;
  coverBroken?: boolean;
  onCoverError?: () => void;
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
  // Optional lifted state & build controller (used in main launcher modal for background persistence)
  sessionDraft?: AcnhSessionDraft;
  onUpdateSessionDraft?: (
    updater: (prev: AcnhSessionDraft) => AcnhSessionDraft,
  ) => void;
  buildState?: AcnhBuildState;
  onStartBuildExternal?: (
    request: AcnhBuildRequest,
    meta: AcnhExternalBuildMeta,
  ) => Promise<void> | void;
  onCancelBuildExternal?: () => Promise<void> | void;
  onClearBuildFeedbackExternal?: () => void;
  otherBuildBusy?: boolean;
}

const DEFAULT_WUP_FOLDER = "ACNH_WiiU_WUP_NoLog";
const DEFAULT_UNPACKED_FOLDER = "ACNH_WiiU";
const SD_TARGET_MIN_FREE_BYTES = 8 * 1024 * 1024 * 1024;
// 1 GiB overwrite floor is ONLY used when the chosen SD card is known to hold an existing ACNH install.
const SD_FAST_UPDATE_MIN_FREE_BYTES = 1024 * 1024 * 1024;
// Full ACNH WUP size (~3.85 GiB) required upfront on a fresh SD card (or when existing install status is unknown).
const SD_FAST_UPDATE_FRESH_MIN_FREE_BYTES = Math.round(
  3.85 * 1024 * 1024 * 1024,
);
const BYTE_PROGRESS_STAGES = new Set([
  "downloading_kit",
  "extracting_switch",
  "packing_wup",
  "verifying_wup",
  "copying_sd",
  "verifying_sd",
]);
const SPEED_WINDOW_MS = 5000;
const SPEED_MIN_WINDOW_MS = 200;
const SPEED_MIN_SAMPLE_INTERVAL_MS = 100;
const TERMINAL_STAGES = new Set(["done", "cancelled", "error"]);
const HEX_COMMON_KEY_RE = /^[0-9a-fA-F]{32}$/;

function isDownloadStage(stage?: string | null): boolean {
  if (!stage) return false;
  const normalized = stage.toLowerCase();
  return (
    normalized.includes("downloading") || normalized.includes("fetching")
  );
}

const FULL_WUP_STAGES = [
  "inspecting",
  "downloading_kit",
  "extracting_switch",
  "lifting_code",
  "compiling_rpls",
  "compiling_shaders",
  "converting_romfs",
  "staging_title",
  "packing_wup",
  "verifying_wup",
  "copying_sd",
] as const;

const FULL_UNPACKED_STAGES = [
  "inspecting",
  "downloading_kit",
  "extracting_switch",
  "lifting_code",
  "compiling_rpls",
  "compiling_shaders",
  "converting_romfs",
  "staging_title",
  "copying_sd",
] as const;

const FAST_WUP_STAGES = [
  "inspecting",
  "downloading_kit",
  "staging_title",
  "packing_wup",
  "verifying_wup",
  "copying_sd",
] as const;

const FAST_UNPACKED_STAGES = [
  "inspecting",
  "downloading_kit",
  "staging_title",
  "copying_sd",
] as const;

export function createEmptyAcnhDraft(
  initialTargetMode: TargetMode = "sd_auto",
  initialDriveId = "",
  initialFolderPath = "",
): AcnhSessionDraft {
  return {
    sourcePath: "",
    prodKeysPath: "",
    inspection: null,
    inspectError: null,
    targetMode: initialTargetMode,
    targetTouched: false,
    selectedDriveId: initialDriveId,
    folderPath: initialFolderPath,
    otpMode: "file",
    otpFilePath: "",
    commonKeyHex: "",
    useCachedFastUpdate: false,
  };
}

export function createInitialAcnhBuildState(): AcnhBuildState {
  return {
    building: false,
    cancelling: false,
    progress: null,
    lastActiveStage: null,
    result: null,
    writtenDriveMount: null,
    error: null,
    errorStage: null,
    wasCancelled: false,
    startedAt: null,
    activeTargetMode: null,
    activeTargetPath: "",
    activeRuntimeOnly: false,
  };
}

export function sanitizeUserPaths(text: string): string {
  return text
    .replace(/(?:\/Users|\/home)\/[^/\r\n\s"'<>|]+\//g, "~/")
    .replace(/[A-Za-z]:\\Users\\[^\\/\r\n"'<>|]+\\/g, "~/")
    .replace(/[A-Za-z]:\/Users\/[^\\/\r\n"'<>|]+\//g, "~/");
}

export type AcnhErrorCategory =
  | "disk_space"
  | "otp_key"
  | "prod_keys"
  | "version"
  | "permission"
  | "network"
  | "python_kit"
  | "generic";

export function classifyAcnhBuildError(
  rawError: string,
  t: LauncherStrings,
): { category: AcnhErrorCategory; explanation: string } {
  const msg = rawError;
  if (
    /no space left|enospc|not enough space|insufficient space|disk full|os error 28\b|os error 112\b|недостаточно места/i.test(
      msg,
    )
  ) {
    return { category: "disk_space", explanation: t.acnhErrorExplainDiskSpace };
  }
  if (
    /otp\.bin|common[\s_-]?key|wii\s*u[\s_-]?common|ключ wii\s*u|некорректный otp|1024\s*bytes/i.test(
      msg,
    )
  ) {
    return { category: "otp_key", explanation: t.acnhErrorExplainOtpKey };
  }
  if (
    /prod\.keys|titlekek|master_key|header_key|key_area_key|проверьте ключи|расшифровки файла nintendo switch|некорректная сигнатура pfs0 в секции exefs/i.test(
      msg,
    )
  ) {
    return { category: "prod_keys", explanation: t.acnhErrorExplainProdKeys };
  }
  if (
    /sha-?256 не совпадает|sha-?256 mismatch|title id 0x|01006f8002326000|неподходящая версия|incompatible version|version mismatch|main sha-?256|sdk sha-?256|требуется.*v1\.0\.0|only v1\.0\.0/i.test(
      msg,
    )
  ) {
    return { category: "version", explanation: t.acnhErrorExplainVersion };
  }
  if (
    /permission denied|access is denied|eacces|eperm|erofs|read-only file system|os error 5\b|os error 13\b|os error 32\b|being used by another process|antivirus|quarantine|отказано в доступе|занят другим процессом|защит[аы] от записи/i.test(
      msg,
    )
  ) {
    return { category: "permission", explanation: t.acnhErrorExplainPermission };
  }
  if (
    /reqwest|\bdns\b|timed out|timeout|connection refused|connection reset|error sending request|failed to connect|http\s+[45]\d\d|\bssl\b|\btls\b|certificate|не удалось загрузить|манифест|зеркал|network error|failed to download|download failed/i.test(
      msg,
    )
  ) {
    return { category: "network", explanation: t.acnhErrorExplainNetwork };
  }
  if (
    /modulenotfounderror|no module named|importerror|syntaxerror|traceback \(most recent call last\)|\bpython3?\b|devkitppc|outdated kit|runtime_manifest|kit_manifest|сборочного комплекта/i.test(
      msg,
    )
  ) {
    return { category: "python_kit", explanation: t.acnhErrorExplainPythonKit };
  }
  return { category: "generic", explanation: t.acnhErrorExplainGeneric };
}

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

type AcnhCopyPassKind = "write" | "verify" | null;

function detectAcnhCopyPass(
  stage?: string | null,
  detail?: string | null,
): AcnhCopyPassKind {
  if (stage === "verifying_sd") return "verify";
  if (stage !== "copying_sd") return null;
  const lower = (detail ?? "").trim().toLowerCase();
  if (
    lower === "verified" ||
    lower.startsWith("verify:") ||
    lower.startsWith("verifying:") ||
    lower.startsWith("verifying on sd") ||
    lower.startsWith("verifying files") ||
    lower.startsWith("проверка на sd") ||
    lower.startsWith("проверка файлов") ||
    lower.startsWith("проверка:")
  ) {
    return "verify";
  }
  if (
    lower.startsWith("copy:") ||
    lower.startsWith("writing:") ||
    lower.startsWith("writing to sd") ||
    lower.startsWith("writing files") ||
    lower.startsWith("запись на sd") ||
    lower.startsWith("запись файлов") ||
    lower.startsWith("запись:")
  ) {
    return "write";
  }
  return null;
}

export function formatAcnhProgressDetail(rawDetail?: string | null): string {
  const sanitized = sanitizeUserPaths((rawDetail ?? "").trim());
  if (!sanitized) return "";
  const lower = sanitized.toLowerCase();
  if (
    lower === "verified" ||
    /^(?:запись на sd|запись файлов|проверка на sd|проверка файлов|writing to sd|writing files|verifying on sd|verifying files)(?:\.\.\.|…)?$/i.test(
      lower,
    )
  ) {
    return "";
  }
  return sanitized
    .replace(
      /^(?:copy|verify|writing(?:\s+(?:to\s+sd|files))?|verifying(?:\s+(?:on\s+sd|files))?|запись(?:\s+(?:на\s+sd|файлов))?|проверка(?:\s+(?:на\s+sd|файлов))?)\s*:\s*/i,
      "",
    )
    .trim();
}

function isByteProgressMetrics(
  stage: string,
  stageTotal: number,
  speedBytesPerSec: number,
): boolean {
  if (!BYTE_PROGRESS_STAGES.has(stage)) return false;
  if (!Number.isFinite(stageTotal) || stageTotal <= 0) return false;
  if (
    stage === "copying_sd" ||
    stage === "verifying_sd" ||
    stage === "packing_wup"
  ) {
    return stageTotal >= 1024;
  }
  return (
    stageTotal >= 1024 * 1024 ||
    (Number.isFinite(speedBytesPerSec) &&
      speedBytesPerSec > 0 &&
      stageTotal >= 1024)
  );
}

export function formatStageMetric(
  progress: AcnhBuildProgress,
  t: LauncherStrings,
  fallbackSpeedBps = 0,
  targetMode?: TargetMode,
): string | null {
  const safeTotal =
    Number.isFinite(progress.stageTotal) && progress.stageTotal > 0
      ? progress.stageTotal
      : 0;
  const safeCurrent =
    Number.isFinite(progress.stageCurrent) && progress.stageCurrent > 0
      ? progress.stageCurrent
      : 0;
  const isByteStage = isByteProgressMetrics(
    progress.stage,
    safeTotal,
    progress.speedBytesPerSec,
  );
  const effectiveSpeed =
    Number.isFinite(progress.speedBytesPerSec) && progress.speedBytesPerSec > 0
      ? progress.speedBytesPerSec
      : isByteStage &&
          Number.isFinite(fallbackSpeedBps) &&
          fallbackSpeedBps > 0
        ? fallbackSpeedBps
        : 0;

  if (isByteStage) {
    const clampedCurrent = Math.min(safeCurrent, safeTotal);
    const maxStagePct = isDownloadStage(progress.stage) ? 99 : 100;
    const stagePct = Math.max(
      0,
      Math.min(maxStagePct, Math.round((clampedCurrent / safeTotal) * 100)),
    );
    const copyPass = detectAcnhCopyPass(progress.stage, progress.detail);
    const isSd = targetMode === "sd_auto";
    const passLabel =
      copyPass === "write"
        ? isSd
          ? t.acnhCopyPassWritingSd
          : t.acnhCopyPassWritingFiles
        : copyPass === "verify"
          ? isSd
            ? t.acnhCopyPassVerifyingSd
            : t.acnhCopyPassVerifyingFiles
          : null;
    const rawBytesPart = `${formatBytes(clampedCurrent, t)} / ${formatBytes(safeTotal, t)} (${stagePct}%)`;
    const bytesPart = passLabel ? `${passLabel}: ${rawBytesPart}` : rawBytesPart;
    if (effectiveSpeed > 0) {
      return `${bytesPart} · ${formatSpeed(effectiveSpeed, t)}`;
    }
    return bytesPart;
  }

  if (effectiveSpeed > 0) {
    if (BYTE_PROGRESS_STAGES.has(progress.stage) && safeCurrent > 0) {
      return `${formatBytes(safeCurrent, t)} · ${formatSpeed(effectiveSpeed, t)}`;
    }
    return formatSpeed(effectiveSpeed, t);
  }

  if (safeTotal > 0) {
    return `${safeCurrent}/${safeTotal}`;
  }

  return null;
}

function getStageStepInfo(
  stage: string,
  targetMode: TargetMode,
  runtimeOnly: boolean,
): { current: number; total: number } | null {
  const normalizedStage = stage === "verifying_sd" ? "copying_sd" : stage;
  const list: readonly string[] = runtimeOnly
    ? targetMode === "decrypt"
      ? FAST_UNPACKED_STAGES
      : FAST_WUP_STAGES
    : targetMode === "decrypt"
      ? FULL_UNPACKED_STAGES
      : FULL_WUP_STAGES;
  const idx = list.indexOf(normalizedStage);
  if (idx >= 0) {
    return { current: idx + 1, total: list.length };
  }
  const fallbackIdx = (FULL_WUP_STAGES as readonly string[]).indexOf(
    normalizedStage,
  );
  if (fallbackIdx >= 0) {
    return { current: fallbackIdx + 1, total: FULL_WUP_STAGES.length };
  }
  return null;
}

function formatDetectedFormat(format: string): string {
  const normalized = format.trim().toLowerCase();
  if (!normalized || normalized === "unknown") return "FILE";
  return normalized.toUpperCase();
}

export function acnhStageLabel(
  stage: string,
  targetMode: TargetMode,
  t: LauncherStrings,
  detail?: string | null,
): string {
  const copyPass = detectAcnhCopyPass(stage, detail);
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
    case "verifying_sd":
      return targetMode === "sd_auto"
        ? t.acnhCopyPassVerifyingSd
        : t.acnhCopyPassVerifyingFiles;
    case "copying_sd":
      if (copyPass === "verify") {
        return targetMode === "sd_auto"
          ? t.acnhCopyPassVerifyingSd
          : t.acnhCopyPassVerifyingFiles;
      }
      return targetMode === "sd_auto"
        ? t.acnhStageCopyingSd
        : t.acnhStageCopyingFiles;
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

export function acnhStageDescription(
  stage: string,
  targetMode: TargetMode,
  t: LauncherStrings,
): string | null {
  switch (stage) {
    case "copying_sd":
    case "verifying_sd":
      return targetMode === "sd_auto"
        ? t.acnhStageDescCopyingSd
        : t.acnhStageDescCopyingFiles;
    case "packing_wup":
      return t.acnhStageDescPackingWup;
    case "verifying_wup":
      return t.acnhStageDescVerifyingWup;
    default:
      return null;
  }
}

async function copyTextToClipboard(text: string): Promise<boolean> {
  if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fallback below
    }
  }
  try {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "");
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}

export default function AcnhBuilderPanel({
  mode,
  game,
  builderConfig,
  coverUrl,
  coverBroken,
  onCoverError,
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
  sessionDraft,
  onUpdateSessionDraft,
  buildState,
  onStartBuildExternal,
  onCancelBuildExternal,
  onClearBuildFeedbackExternal,
  otherBuildBusy = false,
}: AcnhBuilderPanelProps) {
  const effectiveConfig = builderConfig ?? game?.builder ?? null;
  const wupFolderName = effectiveConfig?.wupFolderName || DEFAULT_WUP_FOLDER;
  const sdRequiredFreeBytes =
    effectiveConfig?.requiredFreeBytes && effectiveConfig.requiredFreeBytes > 0
      ? Math.min(effectiveConfig.requiredFreeBytes, SD_TARGET_MIN_FREE_BYTES)
      : SD_TARGET_MIN_FREE_BYTES;

  const isExternalBuild = Boolean(
    buildState && onStartBuildExternal && onCancelBuildExternal,
  );

  // Internal fallback draft (used in standalone mode when parent doesn't lift state)
  const [internalDraft, setInternalDraft] = useState<AcnhSessionDraft>(() => {
    const base = createEmptyAcnhDraft(
      initialTargetMode ?? (drives.length > 0 ? "sd_auto" : "folder"),
      initialDriveId,
      initialFolderPath,
    );
    base.targetTouched = Boolean(initialTargetMode);
    return base;
  });

  const draft = sessionDraft ?? internalDraft;
  const updateDraft = useCallback(
    (updater: (prev: AcnhSessionDraft) => AcnhSessionDraft) => {
      if (onUpdateSessionDraft) {
        onUpdateSessionDraft(updater);
      } else {
        setInternalDraft(updater);
      }
    },
    [onUpdateSessionDraft],
  );

  const {
    sourcePath,
    prodKeysPath,
    inspection,
    inspectError,
    targetMode,
    targetTouched,
    selectedDriveId,
    folderPath,
    otpMode,
    otpFilePath,
    commonKeyHex,
    useCachedFastUpdate,
  } = draft;

  // Ephemeral UI state
  const [inspecting, setInspecting] = useState<boolean>(false);
  const [isDragOver, setIsDragOver] = useState<boolean>(false);
  const [otpCandidates, setOtpCandidates] = useState<string[]>([]);
  const [showCommonKey, setShowCommonKey] = useState<boolean>(false);
  const [editingOtp, setEditingOtp] = useState<boolean>(false);
  const [standaloneCoverBroken, setStandaloneCoverBroken] =
    useState<boolean>(false);
  const [localModalCoverBroken, setLocalModalCoverBroken] =
    useState<boolean>(false);
  const [logCopied, setLogCopied] = useState<boolean>(false);

  // Cache status state
  const [cacheStatus, setCacheStatus] = useState<AcnhCacheStatus | null>(null);
  const [clearingCache, setClearingCache] = useState<boolean>(false);

  // Internal fallback build state (used in standalone mode)
  const [internalBuild, setInternalBuild] = useState<AcnhBuildState>(() =>
    createInitialAcnhBuildState(),
  );
  const activeBuildState = isExternalBuild ? buildState! : internalBuild;

  const isBuilding = activeBuildState.building;
  const cancelling = activeBuildState.cancelling;
  const buildProgress = activeBuildState.progress;
  const buildResult = activeBuildState.result;
  const writtenDriveMount = activeBuildState.writtenDriveMount;
  const buildError = activeBuildState.error;
  const buildErrorStage = activeBuildState.errorStage;
  const wasCancelled = activeBuildState.wasCancelled;
  const startedAt = activeBuildState.startedAt;
  const activeTargetMode = activeBuildState.activeTargetMode ?? targetMode;
  const activeRuntimeOnly = activeBuildState.activeRuntimeOnly;

  const [localElapsedSec, setLocalElapsedSec] = useState<number>(0);
  const [fallbackSpeed, setFallbackSpeed] = useState<{
    stage: string | null;
    pass: AcnhCopyPassKind;
    stageTotal: number;
    minBytes: number;
    bps: number;
  }>({ stage: null, pass: null, stageTotal: 0, minBytes: 0, bps: 0 });

  const mountedRef = useRef<boolean>(true);
  const speedTrackerRef = useRef<{
    stage: string | null;
    pass: AcnhCopyPassKind;
    stageTotal: number;
    lastBytes: number;
    samples: Array<{ tsMs: number; bytes: number }>;
  }>({
    stage: null,
    pass: null,
    stageTotal: 0,
    lastBytes: 0,
    samples: [],
  });
  const inspectSeqRef = useRef<number>(0);
  const otpSeqRef = useRef<number>(0);
  const prevOtpCandidatesRef = useRef<string[]>([]);
  const dropBlockedRef = useRef<boolean>(false);
  const cancelRequestedRef = useRef<boolean>(false);
  const sourcePathRef = useRef<string>(sourcePath);
  const prodKeysPathRef = useRef<string>(prodKeysPath);
  const lastActiveStageRef = useRef<string | null>(
    activeBuildState.lastActiveStage,
  );
  const errorBoxRef = useRef<HTMLDivElement | null>(null);
  const copiedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    onBuildBusyChange?.(isBuilding);
  }, [isBuilding, onBuildBusyChange]);

  useEffect(() => {
    dropBlockedRef.current = isBuilding || buildResult !== null || inspecting;
    if (isBuilding || buildResult !== null) {
      setIsDragOver(false);
    }
  }, [isBuilding, buildResult, inspecting]);

  useEffect(() => {
    sourcePathRef.current = sourcePath;
  }, [sourcePath]);

  useEffect(() => {
    prodKeysPathRef.current = prodKeysPath;
  }, [prodKeysPath]);

  useEffect(() => {
    lastActiveStageRef.current = activeBuildState.lastActiveStage;
  }, [activeBuildState.lastActiveStage]);

  const clearBuildFeedback = useCallback(() => {
    if (isExternalBuild) {
      onClearBuildFeedbackExternal?.();
    } else {
      setInternalBuild((prev) => ({
        ...prev,
        result: null,
        writtenDriveMount: null,
        error: null,
        errorStage: null,
        wasCancelled: false,
      }));
    }
  }, [isExternalBuild, onClearBuildFeedbackExternal]);

  // Keep selected drive synced when drives list changes
  useEffect(() => {
    if (drives.length === 0) {
      if (selectedDriveId) {
        updateDraft((prev) =>
          prev.selectedDriveId ? { ...prev, selectedDriveId: "" } : prev,
        );
      }
      return;
    }
    if (!targetTouched && targetMode === "folder" && !folderPath) {
      updateDraft((prev) =>
        !prev.targetTouched && prev.targetMode === "folder" && !prev.folderPath
          ? { ...prev, targetMode: "sd_auto" }
          : prev,
      );
    }
    if (selectedDriveId && drives.some((d) => d.id === selectedDriveId)) {
      return;
    }
    const preferred =
      drives.find((d) => d.isLikelyWiiuSd) ??
      drives.find((d) => d.isRemovable) ??
      drives[0];
    const nextId = preferred ? preferred.id : "";
    if (nextId !== selectedDriveId) {
      updateDraft((prev) => ({ ...prev, selectedDriveId: nextId }));
    }
  }, [drives, selectedDriveId, targetMode, folderPath, targetTouched, updateDraft]);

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
          updateDraft((prev) =>
            prev.useCachedFastUpdate
              ? { ...prev, useCachedFastUpdate: false }
              : prev,
          );
        }
      }
    } catch (err) {
      console.warn("acnh_cache_status failed:", err);
    }
  }, [inTauri, updateDraft]);

  const discoverOtpFiles = useCallback(async () => {
    if (!inTauri) return;
    const seq = ++otpSeqRef.current;
    try {
      const found = await invoke<string[]>("acnh_discover_otp");
      if (!mountedRef.current || seq !== otpSeqRef.current) return;
      const prevCandidates = prevOtpCandidatesRef.current;
      prevOtpCandidatesRef.current = found;
      setOtpCandidates(found);
      updateDraft((prev) => {
        const current = prev.otpFilePath;
        if (!current) {
          return found[0] ? { ...prev, otpFilePath: found[0] } : prev;
        }
        if (found.includes(current)) return prev;
        if (prevCandidates.includes(current)) {
          return { ...prev, otpFilePath: "" };
        }
        return prev;
      });
    } catch (err) {
      console.warn("acnh_discover_otp failed:", err);
    }
  }, [inTauri, updateDraft]);

  useEffect(() => {
    void refreshCacheStatus();
  }, [refreshCacheStatus]);

  // Refresh cache status whenever an active build finishes/cancels/fails
  const prevBuildingRef = useRef<boolean>(isBuilding);
  useEffect(() => {
    if (prevBuildingRef.current && !isBuilding) {
      void refreshCacheStatus();
    }
    prevBuildingRef.current = isBuilding;
  }, [isBuilding, refreshCacheStatus]);

  useEffect(() => {
    void discoverOtpFiles();
  }, [discoverOtpFiles, driveIdsKey]);

  // Listen to live acnh-build-progress events ONLY in standalone/internal mode
  // (In modal mode, App.tsx owns the permanently mounted listener for background persistence!)
  useEffect(() => {
    if (!inTauri || isExternalBuild) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    listen<AcnhBuildProgress>("acnh-build-progress", (event) => {
      if (!active || !mountedRef.current) return;
      const payload = event.payload;
      setInternalBuild((prev) => {
        const nextActiveStage = !TERMINAL_STAGES.has(payload.stage)
          ? payload.stage
          : prev.lastActiveStage;
        lastActiveStageRef.current = nextActiveStage;
        return {
          ...prev,
          progress: payload,
          lastActiveStage: nextActiveStage,
        };
      });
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
  }, [inTauri, isExternalBuild]);

  // Tick local elapsed seconds smoothly from lifted/internal startedAt timestamp
  useEffect(() => {
    if (!isBuilding || !startedAt) {
      setLocalElapsedSec(0);
      return;
    }
    const tick = () => {
      setLocalElapsedSec(Math.max(0, Math.floor((Date.now() - startedAt) / 1000)));
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, [isBuilding, startedAt]);

  const progressStage = buildProgress?.stage ?? null;
  const progressCopyPass = detectAcnhCopyPass(
    buildProgress?.stage,
    buildProgress?.detail,
  );
  const progressStageCurrent = buildProgress?.stageCurrent ?? 0;
  const progressStageTotal = buildProgress?.stageTotal ?? 0;
  const progressSpeedBps = buildProgress?.speedBytesPerSec ?? 0;

  // Moving-window live transfer speed fallback when backend reports speedBytesPerSec = 0
  useEffect(() => {
    const resetTracker = (
      nextStage: string | null = null,
      nextPass: AcnhCopyPassKind = null,
    ) => {
      speedTrackerRef.current = {
        stage: nextStage,
        pass: nextPass,
        stageTotal: 0,
        lastBytes: 0,
        samples: [],
      };
      setFallbackSpeed((prev) =>
        prev.stage === nextStage &&
        prev.pass === nextPass &&
        prev.stageTotal === 0 &&
        prev.minBytes === 0 &&
        prev.bps === 0
          ? prev
          : {
              stage: nextStage,
              pass: nextPass,
              stageTotal: 0,
              minBytes: 0,
              bps: 0,
            },
      );
    };

    if (!isBuilding || !progressStage) {
      resetTracker(null, null);
      return;
    }

    if (
      TERMINAL_STAGES.has(progressStage) ||
      !isByteProgressMetrics(
        progressStage,
        progressStageTotal,
        progressSpeedBps,
      ) ||
      (Number.isFinite(progressSpeedBps) && progressSpeedBps > 0)
    ) {
      resetTracker(progressStage, progressCopyPass);
      return;
    }

    const now =
      typeof performance !== "undefined" ? performance.now() : Date.now();
    const safeTotal = Math.max(0, progressStageTotal);
    const safeBytes = Math.min(
      Math.max(
        0,
        Number.isFinite(progressStageCurrent) ? progressStageCurrent : 0,
      ),
      safeTotal,
    );
    const tracker = speedTrackerRef.current;

    const needsReset =
      tracker.stage !== progressStage ||
      tracker.pass !== progressCopyPass ||
      tracker.stageTotal !== safeTotal ||
      safeBytes < tracker.lastBytes ||
      tracker.samples.length === 0;

    if (needsReset) {
      speedTrackerRef.current = {
        stage: progressStage,
        pass: progressCopyPass,
        stageTotal: safeTotal,
        lastBytes: safeBytes,
        samples: [{ tsMs: now, bytes: safeBytes }],
      };
      setFallbackSpeed((prev) =>
        prev.stage === progressStage &&
        prev.pass === progressCopyPass &&
        prev.stageTotal === safeTotal &&
        prev.minBytes === safeBytes &&
        prev.bps === 0
          ? prev
          : {
              stage: progressStage,
              pass: progressCopyPass,
              stageTotal: safeTotal,
              minBytes: safeBytes,
              bps: 0,
            },
      );
      return;
    }

    if (safeBytes === tracker.lastBytes) {
      return;
    }

    tracker.lastBytes = safeBytes;
    const samples = tracker.samples;
    if (
      samples.length >= 2 &&
      now - samples[samples.length - 2].tsMs < SPEED_MIN_SAMPLE_INTERVAL_MS
    ) {
      samples[samples.length - 1] = { tsMs: now, bytes: safeBytes };
    } else {
      samples.push({ tsMs: now, bytes: safeBytes });
    }

    while (samples.length > 2 && now - samples[1].tsMs > SPEED_WINDOW_MS) {
      samples.shift();
    }

    const oldest = samples[0];
    const dtMs = now - oldest.tsMs;
    const dBytes = safeBytes - oldest.bytes;
    if (dtMs >= SPEED_MIN_WINDOW_MS && dBytes > 0) {
      const nextBps = Math.round((dBytes * 1000) / dtMs);
      setFallbackSpeed((prev) =>
        prev.stage === progressStage &&
        prev.pass === progressCopyPass &&
        prev.stageTotal === safeTotal &&
        prev.minBytes === safeBytes &&
        prev.bps === nextBps
          ? prev
          : {
              stage: progressStage,
              pass: progressCopyPass,
              stageTotal: safeTotal,
              minBytes: safeBytes,
              bps: nextBps,
            },
      );
    }
  }, [
    isBuilding,
    progressStage,
    progressCopyPass,
    progressStageCurrent,
    progressStageTotal,
    progressSpeedBps,
  ]);

  // Auto-scroll error card into view when a build error appears
  useEffect(() => {
    if (buildError && !isBuilding && !buildResult && errorBoxRef.current) {
      errorBoxRef.current.scrollIntoView({
        behavior: "smooth",
        block: "nearest",
      });
    }
  }, [buildError, isBuilding, buildResult]);

  // Inspect selected Switch v1.0.0 source
  const inspectSwitchSource = useCallback(
    async (path: string, explicitProdKeys?: string | null) => {
      const cleanPath = path.trim();
      if (!cleanPath) return;

      const seq = ++inspectSeqRef.current;
      clearBuildFeedback();
      updateDraft((prev) => ({
        ...prev,
        useCachedFastUpdate: false,
        sourcePath: cleanPath,
        inspectError: null,
      }));

      if (!inTauri) {
        updateDraft((prev) => ({ ...prev, inspection: null }));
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

        let resolvedKeys = keysToUse;
        if (result.needsProdKeys) {
          if (result.detectedProdKeysPath) {
            resolvedKeys = result.detectedProdKeysPath;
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
                resolvedKeys = discovered;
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
        updateDraft((prev) => ({
          ...prev,
          prodKeysPath: resolvedKeys ?? prev.prodKeysPath,
          inspection: result,
          inspectError: null,
        }));
      } catch (err) {
        if (!mountedRef.current || seq !== inspectSeqRef.current) return;
        updateDraft((prev) => ({
          ...prev,
          inspection: null,
          inspectError: String(err),
        }));
      } finally {
        if (mountedRef.current && seq === inspectSeqRef.current) {
          setInspecting(false);
        }
      }
    },
    [inTauri, clearBuildFeedback, updateDraft],
  );

  // Native Tauri drag-and-drop listener (blocked while building, inspecting, or on completion screen)
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active || !mountedRef.current) return;
        if (dropBlockedRef.current) {
          setIsDragOver(false);
          return;
        }
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDragOver(true);
        } else if (payload.type === "leave") {
          setIsDragOver(false);
        } else if (payload.type === "drop") {
          setIsDragOver(false);
          if (payload.paths.length === 0) return;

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

          if (droppedProdKeys || droppedOtp) {
            if (droppedProdKeys) {
              prodKeysPathRef.current = droppedProdKeys;
            }
            updateDraft((prev) => ({
              ...prev,
              prodKeysPath: droppedProdKeys ?? prev.prodKeysPath,
              otpMode: droppedOtp ? "file" : prev.otpMode,
              otpFilePath: droppedOtp ?? prev.otpFilePath,
            }));
            if (droppedOtp) {
              setEditingOtp(false);
            }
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
              onShowToast(t.acnhToastKeysLoaded(labels.join(", ")), "success");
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
  }, [inTauri, inspectSwitchSource, onShowToast, t, updateDraft]);

  // Modal close / minimize handler — NEVER traps the user during an active background build!
  const handleRequestClose = useCallback(() => {
    if (mode !== "modal" || !onClose) return;
    onClose();
  }, [mode, onClose]);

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
        updateDraft((prev) => ({ ...prev, prodKeysPath: picked }));
        if (sourcePathRef.current) {
          void inspectSwitchSource(sourcePathRef.current, picked);
        }
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, inspectSwitchSource, onShowToast, t, updateDraft]);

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
        updateDraft((prev) => ({
          ...prev,
          targetTouched: true,
          folderPath: picked,
        }));
      }
    } catch (err) {
      onShowToast(t.toastFolderPickerFailed(String(err)), "error");
    }
  }, [inTauri, onShowToast, t, updateDraft]);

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
        updateDraft((prev) => ({
          ...prev,
          otpMode: "file",
          otpFilePath: picked,
        }));
        setEditingOtp(false);
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, onShowToast, t, updateDraft]);

  const handleClearCache = useCallback(async () => {
    if (!inTauri || isBuilding || otherBuildBusy || clearingCache) return;
    setClearingCache(true);
    try {
      await invoke<void>("acnh_clear_cache", { keepKit: true });
      if (mountedRef.current) {
        updateDraft((prev) => ({ ...prev, useCachedFastUpdate: false }));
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
  }, [
    inTauri,
    isBuilding,
    otherBuildBusy,
    clearingCache,
    onShowToast,
    refreshCacheStatus,
    t,
    updateDraft,
  ]);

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

  const sdFastUpdateRequiredFreeBytes = useMemo(() => {
    if (!selectedDrive) return SD_FAST_UPDATE_FRESH_MIN_FREE_BYTES;
    if (
      typeof selectedDrive.existingAcnhBytes === "number" &&
      Number.isFinite(selectedDrive.existingAcnhBytes) &&
      selectedDrive.existingAcnhBytes > 0
    ) {
      return Math.max(
        SD_FAST_UPDATE_MIN_FREE_BYTES,
        SD_FAST_UPDATE_FRESH_MIN_FREE_BYTES - selectedDrive.existingAcnhBytes,
      );
    }
    if (selectedDrive.hasExistingAcnhInstall === true) {
      return SD_FAST_UPDATE_MIN_FREE_BYTES;
    }
    return SD_FAST_UPDATE_FRESH_MIN_FREE_BYTES;
  }, [selectedDrive]);

  const sdFastUpdateSpaceInsufficient = useMemo(() => {
    if (targetMode !== "sd_auto" || !selectedDrive) return false;
    return (
      selectedDrive.totalBytes > 0 &&
      selectedDrive.freeBytes < sdFastUpdateRequiredFreeBytes
    );
  }, [targetMode, selectedDrive, sdFastUpdateRequiredFreeBytes]);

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
      if (nextMode === targetMode) {
        updateDraft((prev) =>
          prev.targetTouched ? prev : { ...prev, targetTouched: true },
        );
        return;
      }
      updateDraft((prev) => ({
        ...prev,
        targetTouched: true,
        targetMode: nextMode,
      }));
      clearBuildFeedback();
      if (nextMode === "sd_auto" && inTauri && !isBuilding) {
        void onRefreshDrives(true);
      }
    },
    [targetMode, inTauri, isBuilding, onRefreshDrives, updateDraft, clearBuildFeedback],
  );

  const handleResetSource = useCallback(() => {
    inspectSeqRef.current += 1;
    setInspecting(false);
    clearBuildFeedback();
    updateDraft((prev) => ({
      ...prev,
      useCachedFastUpdate: false,
      sourcePath: "",
      inspection: null,
      inspectError: null,
    }));
  }, [clearBuildFeedback, updateDraft]);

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
  const hasValidCopySource =
    Boolean(sourcePath.trim()) &&
    !inspecting &&
    Boolean(inspection?.isValidV100 || inspection?.verificationDeferred);

  const step1Complete =
    (useCachedFastUpdate && Boolean(cacheStatus?.canFastUpdateRuntime)) ||
    hasValidCopySource;

  const step2Unlocked = step1Complete;
  const step2Complete =
    step2Unlocked && hasTarget && hasValidWiiuKey && !activeSpaceInsufficient;
  const step3Unlocked = step1Complete && step2Complete;

  const canStartBuild =
    inTauri && !isBuilding && !otherBuildBusy && step3Unlocked;

  const startBuild = useCallback(
    async (runtimeOnlyUpdate: boolean) => {
      if (!inTauri) {
        onShowToast(t.acnhDesktopOnlyNotice, "info");
        return;
      }
      if (otherBuildBusy) {
        onShowToast(t.activityOtherBuildBusy, "warning");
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
                ? sdFastUpdateRequiredFreeBytes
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
        onShowToast(t.acnhOtpHint, "warning");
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

      if (isExternalBuild && onStartBuildExternal) {
        void onStartBuildExternal(request, {
          writtenDriveMount: writtenMount,
          destinationPreview: destinationPreview || resolvedTargetPath,
          targetMode,
          runtimeOnly: runtimeOnlyUpdate,
        });
        return;
      }

      cancelRequestedRef.current = false;
      lastActiveStageRef.current = "inspecting";
      const now = Date.now();
      setInternalBuild({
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
          destinationPath: destinationPreview || resolvedTargetPath,
        },
        lastActiveStage: "inspecting",
        result: null,
        writtenDriveMount: null,
        error: null,
        errorStage: null,
        wasCancelled: false,
        startedAt: now,
        activeTargetMode: targetMode,
        activeTargetPath: destinationPreview || resolvedTargetPath,
        activeRuntimeOnly: runtimeOnlyUpdate,
      });

      try {
        const result = await invoke<AcnhBuildResult>("acnh_start_build", {
          request,
        });
        if (!mountedRef.current) return;
        setInternalBuild((prev) => ({
          ...prev,
          building: false,
          cancelling: false,
          result,
          writtenDriveMount: writtenMount,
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
          setInternalBuild((prev) => ({
            ...prev,
            building: false,
            cancelling: false,
            wasCancelled: true,
          }));
          onShowToast(t.acnhToastBuildCancelled, "warning");
        } else {
          const failedStage = lastActiveStageRef.current;
          setInternalBuild((prev) => ({
            ...prev,
            building: false,
            cancelling: false,
            error: msg,
            errorStage: failedStage,
          }));
          onShowToast(t.acnhToastBuildFailed, "error");
        }
        void refreshCacheStatus();
      } finally {
        cancelRequestedRef.current = false;
      }
    },
    [
      inTauri,
      otherBuildBusy,
      hasTarget,
      sdSpaceInsufficient,
      sdFastUpdateSpaceInsufficient,
      sdFastUpdateRequiredFreeBytes,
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
      isExternalBuild,
      onStartBuildExternal,
      onShowToast,
      refreshCacheStatus,
      onRefreshDrives,
      t,
    ],
  );

  const handleCancelBuild = useCallback(async () => {
    if (!inTauri || !isBuilding || cancelling) return;
    if (isExternalBuild && onCancelBuildExternal) {
      await onCancelBuildExternal();
      return;
    }
    cancelRequestedRef.current = true;
    setInternalBuild((prev) => ({ ...prev, cancelling: true }));
    try {
      await invoke<void>("acnh_cancel_build");
    } catch (err) {
      console.error("acnh_cancel_build failed:", err);
      cancelRequestedRef.current = false;
      if (mountedRef.current) {
        setInternalBuild((prev) => ({ ...prev, cancelling: false }));
      }
    }
  }, [inTauri, isBuilding, cancelling, isExternalBuild, onCancelBuildExternal]);

  const handleClearCacheAndRetry = useCallback(async () => {
    if (!inTauri || isBuilding || otherBuildBusy || clearingCache) return;
    setClearingCache(true);
    try {
      await invoke<void>("acnh_clear_cache", { keepKit: false });
      if (!mountedRef.current) return;
      updateDraft((prev) => ({ ...prev, useCachedFastUpdate: false }));
      await refreshCacheStatus();
      if (!mountedRef.current) return;

      const canFullRetry =
        hasValidCopySource &&
        hasTarget &&
        hasValidWiiuKey &&
        !sdSpaceInsufficient &&
        !otherBuildBusy;

      clearBuildFeedback();
      if (canFullRetry) {
        void startBuild(false);
      } else {
        onShowToast(t.acnhClearCacheDone, "success");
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
  }, [
    inTauri,
    isBuilding,
    otherBuildBusy,
    clearingCache,
    updateDraft,
    refreshCacheStatus,
    hasValidCopySource,
    hasTarget,
    hasValidWiiuKey,
    sdSpaceInsufficient,
    clearBuildFeedback,
    startBuild,
    onShowToast,
    t,
  ]);

  const displayPercent = buildProgress
    ? Math.max(
        0,
        Math.min(
          isDownloadStage(buildProgress.stage) ? 99 : 100,
          Math.round(buildProgress.percent),
        ),
      )
    : 0;
  const displayElapsed = Math.max(
    localElapsedSec,
    Math.floor(buildProgress?.elapsedSeconds ?? 0),
  );

  const activeFallbackSpeedBps =
    buildProgress &&
    fallbackSpeed.stage === buildProgress.stage &&
    fallbackSpeed.pass === progressCopyPass &&
    fallbackSpeed.stageTotal === buildProgress.stageTotal &&
    buildProgress.stageCurrent >= fallbackSpeed.minBytes
      ? fallbackSpeed.bps
      : 0;
  const stageMetric = buildProgress
    ? formatStageMetric(
        buildProgress,
        t,
        activeFallbackSpeedBps,
        activeTargetMode,
      )
    : null;
  const stageDesc = buildProgress
    ? acnhStageDescription(buildProgress.stage, activeTargetMode, t)
    : null;
  const stageStepInfo = buildProgress
    ? getStageStepInfo(buildProgress.stage, activeTargetMode, activeRuntimeOnly)
    : null;
  const progressDetail = buildProgress?.detail
    ? formatAcnhProgressDetail(buildProgress.detail)
    : "";
  const activeDestPath =
    buildProgress?.destinationPath ||
    activeBuildState.activeTargetPath ||
    destinationPreview;

  // Error classification & sanitized technical details
  const errorInfo = useMemo(() => {
    if (!buildError) return null;
    const sanitized = sanitizeUserPaths(buildError);
    const classified = classifyAcnhBuildError(buildError, t);
    const rawFailedStage =
      buildErrorStage ??
      (buildProgress?.stage && !TERMINAL_STAGES.has(buildProgress.stage)
        ? buildProgress.stage
        : null);
    const failedStageLabel = rawFailedStage
      ? acnhStageLabel(rawFailedStage, activeTargetMode, t)
      : null;
    return {
      ...classified,
      sanitized,
      rawFailedStage,
      failedStageLabel,
    };
  }, [buildError, buildErrorStage, buildProgress?.stage, activeTargetMode, t]);

  const handleCopyErrorLog = useCallback(async () => {
    if (!errorInfo) return;
    const lines: string[] = [];
    if (errorInfo.failedStageLabel) {
      lines.push(
        `Stage: ${errorInfo.failedStageLabel}${
          errorInfo.rawFailedStage ? ` (${errorInfo.rawFailedStage})` : ""
        }`,
      );
    }
    lines.push(errorInfo.sanitized);
    const ok = await copyTextToClipboard(lines.join("\n\n"));
    if (ok) {
      setLogCopied(true);
      onShowToast(t.acnhErrorLogCopied, "success");
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
      copiedTimerRef.current = window.setTimeout(() => {
        setLogCopied(false);
      }, 2200);
    }
  }, [errorInfo, onShowToast, t.acnhErrorLogCopied]);

  const effectiveProdKeysDisplay =
    prodKeysPath.trim() || inspection?.detectedProdKeysPath || "";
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

  const modalCoverUrl = coverUrl || "./covers/acnh-cover.webp";
  const isModalCoverBroken = coverBroken ?? localModalCoverBroken;

  const panelBody = (
    <div className={`acnh-builder-body is-${mode}`}>
      {/* Slim Standalone Game Strip */}
      {mode === "standalone" && (
        <section className="acnh-hero-card is-compact">
          <div className="acnh-hero-cover is-compact">
            {!standaloneCoverBroken ? (
              <img
                src="./covers/acnh-cover.webp"
                alt="Animal Crossing: New Horizons"
                className="game-cover-img"
                onError={() => setStandaloneCoverBroken(true)}
              />
            ) : (
              <div className="game-cover-fallback">
                <Gamepad2 size={24} />
              </div>
            )}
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

      {/* Another build is currently active in the launcher */}
      {otherBuildBusy && !isBuilding && (
        <div className="inline-alert is-warn">
          <AlertTriangle size={15} />
          <span>{t.activityOtherBuildBusy}</span>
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
                clearBuildFeedback();
                updateDraft((prev) => ({
                  ...prev,
                  useCachedFastUpdate: !prev.useCachedFastUpdate,
                }));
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
          {stageStepInfo && (
            <div className="acnh-focus-step-counter">
              {t.acnhStageCounter(stageStepInfo.current, stageStepInfo.total)}
            </div>
          )}
          <div className="acnh-focus-stage">
            {acnhStageLabel(
              buildProgress.stage,
              activeTargetMode,
              t,
              buildProgress.detail,
            )}
          </div>
          {stageDesc && <p className="acnh-focus-desc">{stageDesc}</p>}
          <div className="acnh-focus-pct mono">{displayPercent}%</div>

          <div className="progress-track acnh-focus-track">
            <div
              className="progress-fill is-acnh"
              style={{ width: `${displayPercent}%` }}
            />
          </div>

          <div className="transfer-stats acnh-focus-stats">
            {stageMetric && (
              <div className="stat-chip">
                <Gauge size={12} />
                <span className="mono">{stageMetric}</span>
              </div>
            )}
            <div className="stat-chip">
              <Clock size={12} />
              <span className="mono">
                {t.acnhElapsedLabel}: {formatEta(displayElapsed, t)}
              </span>
            </div>
          </div>

          {progressDetail && (
            <div
              className="acnh-progress-detail mono truncate"
              title={progressDetail}
            >
              {progressDetail}
            </div>
          )}

          {activeDestPath && (
            <div
              className="acnh-focus-dest mono"
              title={sanitizeUserPaths(activeDestPath)}
            >
              <HardDrive size={12} aria-hidden="true" />
              <span className="truncate">
                {sanitizeUserPaths(activeDestPath)}
              </span>
            </div>
          )}

          <p className="acnh-focus-hint">
            {activeRuntimeOnly ? t.acnhFastRunningNote : t.acnhBuildRunningNote}
          </p>

          <div className="acnh-focus-actions">
            {mode === "modal" && onClose && (
              <button
                type="button"
                className="secondary-btn acnh-focus-btn"
                onClick={handleRequestClose}
              >
                <span>{t.modalMinimizeToBg}</span>
              </button>
            )}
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
              onClick={clearBuildFeedback}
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
                      {effectiveProdKeysDisplay && (
                        <span
                          className="acnh-keys-used mono"
                          title={sanitizeUserPaths(effectiveProdKeysDisplay)}
                        >
                          prod.keys ✓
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
                    <span>
                      {t.acnhInspectError(sanitizeUserPaths(inspectError))}
                    </span>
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
                        {sanitizeUserPaths(inspection.message)}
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
                  aria-label={t.refreshDrivesHint}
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
                                updateDraft((prev) => ({
                                  ...prev,
                                  targetTouched: true,
                                  selectedDriveId: drive.id,
                                }));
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

                {/* Unpacked package checkbox — switches destination to Folder & hides Wii U key */}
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
                            ? sdFastUpdateRequiredFreeBytes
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
                          aria-label={t.phaseDone}
                          title={t.phaseDone}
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
                        onClick={() =>
                          updateDraft((prev) => ({ ...prev, otpMode: "file" }))
                        }
                      >
                        {t.acnhOtpModeFile}
                      </button>
                      <button
                        type="button"
                        role="tab"
                        aria-selected={otpMode === "hex"}
                        className={`seg-tab ${otpMode === "hex" ? "is-active" : ""}`}
                        onClick={() => {
                          setEditingOtp(true);
                          updateDraft((prev) => ({ ...prev, otpMode: "hex" }));
                        }}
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
                                    updateDraft((prev) => ({
                                      ...prev,
                                      otpMode: "file",
                                      otpFilePath: cand,
                                    }));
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
                          onFocus={() => setEditingOtp(true)}
                          onChange={(e) => {
                            setEditingOtp(true);
                            const value = e.target.value;
                            updateDraft((prev) => ({
                              ...prev,
                              commonKeyHex: value,
                            }));
                          }}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" && isCommonKeyValid) {
                              setEditingOtp(false);
                            }
                          }}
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

      {/* Cancelled / Overhauled Error Alerts below steps */}
      {!isBuilding && !buildResult && wasCancelled && (
        <div className="inline-alert is-warn">
          <AlertTriangle size={15} />
          <span>{t.acnhBuildCancelledTitle}</span>
        </div>
      )}

      {!isBuilding && !buildResult && errorInfo && (
        <div className="acnh-error-box" role="alert" ref={errorBoxRef}>
          <div className="acnh-error-head">
            <AlertTriangle size={15} />
            <span className="acnh-error-title">{t.acnhBuildErrorTitle}</span>
            {errorInfo.failedStageLabel && (
              <span className="acnh-error-stage">
                {t.acnhErrorStageLabel(errorInfo.failedStageLabel)}
              </span>
            )}
            <button
              type="button"
              className="icon-mini-btn acnh-error-dismiss"
              onClick={clearBuildFeedback}
              aria-label={t.closeNotificationAria}
            >
              <X size={13} />
            </button>
          </div>

          <p className="acnh-error-summary">{errorInfo.explanation}</p>

          <div className="acnh-error-actions">
            <button
              type="button"
              className="secondary-btn"
              onClick={() => void startBuild(useCachedFastUpdate)}
              disabled={!canStartBuild || clearingCache}
            >
              <RotateCcw size={13} />
              <span>{t.acnhErrorRetryBtn}</span>
            </button>
            <button
              type="button"
              className="secondary-btn"
              onClick={() => void handleClearCacheAndRetry()}
              disabled={!inTauri || clearingCache || otherBuildBusy}
            >
              {clearingCache ? (
                <Loader2 size={13} className="spin" />
              ) : (
                <Trash2 size={13} />
              )}
              <span>{t.acnhErrorClearAndRetryBtn}</span>
            </button>
            <button
              type="button"
              className="secondary-btn"
              onClick={() => void handleCopyErrorLog()}
            >
              {logCopied ? <Check size={13} /> : <Copy size={13} />}
              <span>
                {logCopied ? t.acnhErrorLogCopied : t.acnhErrorCopyLogBtn}
              </span>
            </button>
            {inTauri && cacheStatus?.workspaceDir && (
              <button
                type="button"
                className="secondary-btn"
                onClick={() => void onOpenFolder(cacheStatus.workspaceDir)}
              >
                <FolderOpen size={13} />
                <span>{t.acnhErrorOpenLogsBtn}</span>
              </button>
            )}
          </div>

          <details className="acnh-error-details">
            <summary className="acnh-error-details-toggle">
              {t.acnhErrorTechnicalDetails}
            </summary>
            <pre className="acnh-error-detail mono">{errorInfo.sanitized}</pre>
          </details>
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
            disabled={clearingCache || otherBuildBusy}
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
            <div className="byoa-modal-thumb">
              {!isModalCoverBroken ? (
                <img
                  src={modalCoverUrl}
                  alt={game?.title ?? t.acnhModalTitle}
                  onError={() => {
                    if (onCoverError) onCoverError();
                    else setLocalModalCoverBroken(true);
                  }}
                />
              ) : (
                <Gamepad2 size={20} />
              )}
            </div>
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
            title={
              isBuilding ? t.modalCloseKeepRunningHint : t.acnhCloseBuilderAria
            }
          >
            <X size={16} />
          </button>
        </div>

        <div className="acnh-modal-scroll">{panelBody}</div>
      </div>
    </div>
  );
}
