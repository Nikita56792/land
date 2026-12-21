import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronRight,
  Clock,
  Coffee,
  Copy,
  ExternalLink,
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
  Package,
  PackageOpen,
  RefreshCw,
  RotateCcw,
  Unplug,
  Upload,
  X,
  Zap,
} from "lucide-react";
import type { SupportLink } from "../../shared/SupportLinks";
import {
  formatBytes,
  formatEta,
  formatSpeed,
  type LauncherStrings,
} from "./i18n";
import type {
  ActiveByoaBuild,
  ByoaBuildProgress,
  ByoaGameDraft,
  ByoaGameInfo,
  ByoaHistoryItem,
  ByoaInputInspection,
  ByoaInputKind,
  ByoaInspectRequest,
  ByoaOutputFormat,
  DriveInfo,
  GameEntry,
  TargetMode,
} from "./types";

export const TERMINAL_BYOA_PHASES = new Set(["done", "cancelled", "error"]);
export const HEX_COMMON_KEY_RE = /^[0-9a-fA-F]{32}$/;
export const KEYLESS_BYOA_GAME_IDS = new Set([
  "slime-rancher",
  "buckshot-roulette",
]);

export function isKeylessByoaGame(gameId: string): boolean {
  return KEYLESS_BYOA_GAME_IDS.has(gameId);
}

export function isDownloadPhase(phase?: string | null): boolean {
  if (!phase) return false;
  const normalized = phase.toLowerCase();
  return (
    normalized.includes("downloading") || normalized.includes("fetching")
  );
}

const BYOA_BYTE_PHASES = new Set([
  "downloading_patch",
  "extracting",
  "packing_wuhb",
  "packing_wup",
  "copying",
  "verifying",
]);

const BYOA_SPEED_PHASES = new Set([
  "downloading_patch",
  "packing_wuhb",
  "packing_wup",
  "copying",
  "verifying",
]);

// Matches backend `byoa::DISK_SPACE_MARGIN_BYTES` (32 MiB) so UI preflight agrees with `check_disk_space_budget`.
const BYOA_DISK_SPACE_MARGIN_BYTES = 32 * 1024 * 1024;

export function sanitizeUserPaths(text: string): string {
  return text
    .replace(/(?:\/Users|\/home)\/[^/\r\n\s"'<>|]+\//g, "~/")
    .replace(/[A-Za-z]:\\Users\\[^\\/\r\n"'<>|]+\\/g, "~/")
    .replace(/[A-Za-z]:\/Users\/[^\\/\r\n"'<>|]+\//g, "~/");
}

export type ByoaErrorCategory =
  | "disk_space"
  | "wiiu_key"
  | "wrong_copy"
  | "permission"
  | "network"
  | "generic";

export function classifyByoaError(
  rawError: string,
  t: LauncherStrings,
  supportedOutputs?: readonly ByoaOutputFormat[],
): { category: ByoaErrorCategory; explanation: string } {
  const msg = rawError;
  if (
    /no space left|enospc|not enough space|insufficient (?:free )?space|disk full|os error 28\b|os error 112\b|недостаточно места/i.test(
      msg,
    )
  ) {
    return { category: "disk_space", explanation: t.byoaErrorExplainDiskSpace };
  }
  if (
    /otp\.bin|keys\.txt|common[\s_-]?key|wii\s*u[\s_-]?common|needs_wiiu_common_key|needs_disc_key|ключ wii\s*u|32-character hex|32 hex/i.test(
      msg,
    )
  ) {
    const supportsWuhb =
      !supportedOutputs || supportedOutputs.includes("wuhb");
    return {
      category: "wiiu_key",
      explanation: supportsWuhb
        ? t.byoaErrorExplainWiiuKey
        : t.byoaErrorExplainWiiuKeyNoWuhb,
    };
  }
  if (
    /version mismatch|incompatible|not a recognized|does not match|missing.*update|update v688|title id|sha-?256 mismatch|corrupt|неподходящ|не распознан|не совпадает/i.test(
      msg,
    )
  ) {
    return { category: "wrong_copy", explanation: t.byoaErrorExplainWrongCopy };
  }
  if (
    /permission denied|access is denied|eacces|eperm|erofs|read-only file system|os error 5\b|os error 13\b|os error 32\b|being used by another process|antivirus|quarantine|отказано в доступе|занят другим процессом|защит[аы] от записи/i.test(
      msg,
    )
  ) {
    return {
      category: "permission",
      explanation: t.acnhErrorExplainPermission,
    };
  }
  if (
    /reqwest|\bdns\b|timed out|timeout|connection refused|connection reset|error sending request|failed to connect|http\s+[45]\d\d|\bssl\b|\btls\b|certificate|mirror|patch pack|\.ppack|не удалось загрузить|зеркал|network error|failed to download|download failed/i.test(
      msg,
    )
  ) {
    return { category: "network", explanation: t.byoaErrorExplainNetwork };
  }
  return { category: "generic", explanation: t.byoaErrorExplainGeneric };
}

export function isEncryptedWiiuInputKind(kind?: ByoaInputKind | null): boolean {
  return kind === "encrypted_wup" || kind === "wud" || kind === "wux";
}

function isEncryptedPathHint(path: string): boolean {
  const lower = path.trim().toLowerCase();
  return lower.endsWith(".wud") || lower.endsWith(".wux");
}

export function createEmptyByoaDraft(
  byoaInfo: ByoaGameInfo | null,
): ByoaGameDraft {
  return {
    inputPath: "",
    extraInputs: [],
    patchPackPath: "",
    otpMode: "file",
    commonKeyHex: "",
    keysPath: "",
    selectedOutput: byoaInfo?.supportedOutputs[0] ?? "wuhb",
    inputNeedsDecryption: false,
    inspection: null,
    inspectError: null,
  };
}

export function resolveByoaKeyPayload(
  gameId: string,
  outputFormat: ByoaOutputFormat,
  draft: ByoaGameDraft,
): { wiiuCommonKeyHex: string | null; keysPath: string | null } {
  if (isKeylessByoaGame(gameId)) {
    return { wiiuCommonKeyHex: null, keysPath: null };
  }
  const needsWupKey = outputFormat === "wup";
  const needsDecryptKey =
    Boolean(draft.inputNeedsDecryption) ||
    isEncryptedWiiuInputKind(draft.inspection?.inputKind);

  if (!needsWupKey && !needsDecryptKey) {
    return { wiiuCommonKeyHex: null, keysPath: null };
  }

  const normalizedHex = draft.commonKeyHex.replace(/\s+/g, "");
  const validHex = HEX_COMMON_KEY_RE.test(normalizedHex) ? normalizedHex : null;
  const cleanKeysPath = draft.keysPath.trim() || null;

  if (draft.otpMode === "hex") {
    return { wiiuCommonKeyHex: validHex, keysPath: null };
  }
  return { wiiuCommonKeyHex: null, keysPath: cleanKeysPath };
}

type ByoaCopyPassKind = "prepare" | "write" | "verify" | null;

function detectByoaCopyPass(
  phase: string,
  currentFile?: string | null,
): ByoaCopyPassKind {
  const lower = (currentFile ?? "").trim().toLowerCase();
  if (phase === "verifying") return "verify";
  if (phase === "packing_wup") {
    if (lower.startsWith("подготовка wup") || lower.startsWith("hash:")) {
      return "prepare";
    }
    if (lower.startsWith("запись wup") || lower.startsWith("pack:")) {
      return "write";
    }
    return null;
  }
  if (phase !== "copying") return null;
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

export function formatByoaCurrentFile(rawFile?: string | null): string {
  const sanitized = sanitizeUserPaths((rawFile ?? "").trim());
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

export function byoaPhaseLabel(
  phase: string,
  t: LauncherStrings,
  targetMode?: TargetMode,
  currentFile?: string | null,
): string {
  const isSd = targetMode === "sd_auto";
  const effectivePhase =
    phase === "copying" && detectByoaCopyPass(phase, currentFile) === "verify"
      ? "verifying"
      : phase;
  switch (effectivePhase) {
    case "inspecting":
      return t.byoaPhaseInspecting;
    case "downloading_patch":
      return t.byoaPhaseDownloadingPatch;
    case "extracting":
      return t.byoaPhaseExtracting;
    case "converting":
      return t.byoaPhaseConverting;
    case "patching":
      return t.byoaPhasePatching;
    case "packing_wuhb":
      return isSd ? t.byoaPhasePackingWuhbSd : t.byoaPhasePackingWuhb;
    case "packing_wup":
      return isSd ? t.byoaPhasePackingWupSd : t.byoaPhasePackingWup;
    case "copying":
      return isSd ? t.byoaPhaseCopyingSd : t.byoaPhaseCopying;
    case "verifying":
      return isSd ? t.byoaPhaseVerifyingSd : t.byoaPhaseVerifying;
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

export function byoaPhaseDescription(
  phase: string,
  targetMode: TargetMode | undefined,
  t: LauncherStrings,
  currentFile?: string | null,
): string | null {
  const isSd = targetMode === "sd_auto";
  const effectivePhase =
    phase === "copying" && detectByoaCopyPass(phase, currentFile) === "verify"
      ? "verifying"
      : phase;
  switch (effectivePhase) {
    case "inspecting":
      return t.byoaPhaseDescInspecting;
    case "downloading_patch":
      return t.byoaPhaseDescDownloadingPatch;
    case "extracting":
      return t.byoaPhaseDescExtracting;
    case "converting":
      return t.byoaPhaseDescConverting;
    case "patching":
      return t.byoaPhaseDescPatching;
    case "packing_wuhb":
      return isSd ? t.byoaPhaseDescPackingWuhbSd : t.byoaPhaseDescPackingWuhb;
    case "packing_wup":
      return isSd ? t.byoaPhaseDescPackingWupSd : t.byoaPhaseDescPackingWup;
    case "copying":
      return isSd ? t.byoaPhaseDescCopyingSd : t.byoaPhaseDescCopying;
    case "verifying":
      return isSd ? t.byoaPhaseDescVerifyingSd : t.byoaPhaseDescVerifying;
    default:
      return null;
  }
}

export function formatByoaMetric(
  progress: ByoaBuildProgress,
  t: LauncherStrings,
): string | null {
  if (!Number.isFinite(progress.bytesTotal) || progress.bytesTotal <= 0) {
    return null;
  }
  const isBytePhase =
    BYOA_BYTE_PHASES.has(progress.phase) && progress.bytesTotal >= 4096;
  if (isBytePhase) {
    const clampedDone = Math.max(
      0,
      Math.min(progress.bytesDone, progress.bytesTotal),
    );
    const maxStagePct = isDownloadPhase(progress.phase) ? 99 : 100;
    const stagePct = Math.min(
      maxStagePct,
      Math.max(0, Math.round((clampedDone / progress.bytesTotal) * 100)),
    );
    return `${formatBytes(clampedDone, t)} / ${formatBytes(progress.bytesTotal, t)} (${stagePct}%)`;
  }
  return `${progress.bytesDone}/${progress.bytesTotal}`;
}

export function buildByoaDestinationPreview(
  gameSlug: string,
  byoaInfo: ByoaGameInfo | null,
  format: ByoaOutputFormat,
  targetMode: TargetMode,
  resolvedTargetPath: string,
): string {
  const base = resolvedTargetPath.trim();
  if (!base) return "";
  const cleanWuhb = byoaInfo?.defaultWuhbFilename || `${gameSlug}.wuhb`;
  const cleanWup = byoaInfo?.defaultWupFolderName || `${gameSlug}_WiiU`;
  const cleanDec = byoaInfo?.defaultDecryptedFolderName || `${gameSlug}_WiiU`;

  if (targetMode === "sd_auto") {
    if (format === "wuhb") {
      return joinDisplayPath(base, `wiiu/apps/${cleanWuhb}`);
    }
    if (format === "wup") {
      return joinDisplayPath(base, `install/${cleanWup}/`);
    }
    return joinDisplayPath(base, `${cleanDec}/`);
  }

  if (format === "wuhb") {
    return joinDisplayPath(base, cleanWuhb);
  }
  if (format === "wup") {
    return joinDisplayPath(base, `${cleanWup}/`);
  }
  return joinDisplayPath(base, `${cleanDec}/`);
}

function joinDisplayPath(base: string, suffix: string): string {
  const cleanBase = base.replace(/[\\/]+$/, "");
  const sep = cleanBase.includes("\\") && !cleanBase.includes("/") ? "\\" : "/";
  const normalizedSuffix = suffix.replace(/\//g, sep).replace(/^[\\/]+/, "");
  return `${cleanBase}${sep}${normalizedSuffix}`;
}

function formatOutputLabel(fmt: ByoaOutputFormat, t: LauncherStrings): string {
  switch (fmt) {
    case "wuhb":
      return t.byoaFormatWuhb;
    case "wup":
      return t.byoaFormatWup;
    case "decrypted":
      return t.byoaFormatDecrypted;
  }
}

function statusMeta(
  status: ByoaInputInspection["status"],
  t: LauncherStrings,
): { label: string; tone: "ok" | "warn" | "blocked" | "err" } {
  switch (status) {
    case "ready":
      return { label: t.byoaStatusReady, tone: "ok" };
    case "needs_extra_input":
      return { label: t.byoaStatusNeedsExtra, tone: "warn" };
    case "needs_common_key":
      return { label: t.byoaStatusNeedsKey, tone: "warn" };
    case "version_mismatch":
      return { label: t.byoaStatusVersionMismatch, tone: "warn" };
    case "incomplete":
      return { label: t.byoaStatusIncomplete, tone: "warn" };
    case "blocked_by_proprietary_sdk":
      return { label: t.byoaStatusBlocked, tone: "blocked" };
    default:
      return { label: t.byoaStatusUnsupported, tone: "err" };
  }
}

function baseName(p: string): string {
  const clean = p.replace(/[\\/]+$/, "");
  const parts = clean.split(/[\\/]/);
  return parts[parts.length - 1] || p;
}

function formatOtpChipLabel(path: string, disambiguate: boolean): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  const parts = trimmed.split(/[\\/]/).filter(Boolean);
  if (parts.length === 0) return trimmed;
  const base = parts[parts.length - 1];
  if (!disambiguate || parts.length < 2) return base;
  return `${parts[parts.length - 2]}/${base}`;
}

function isWiiuKeyFile(path: string): boolean {
  const lower = baseName(path).toLowerCase();
  return (
    lower === "otp.bin" || lower === "keys.txt" || lower.endsWith("_keys.txt")
  );
}

function dialogTitle(label: string): string {
  return label.replace(/(?:\.\.\.|…)+$/u, "").trim();
}

function formatDisplayRegion(region?: string | null): string | null {
  const trimmed = (region ?? "").trim();
  if (!trimmed) return null;
  if (/^region[-\s]*free(?:\s*\(pc\))?$/i.test(trimmed)) return null;
  return trimmed;
}

async function copyTextToClipboard(text: string): Promise<boolean> {
  if (
    navigator.clipboard &&
    typeof navigator.clipboard.writeText === "function"
  ) {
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

function localizedInspectionHint(
  gameId: string,
  gameTitle: string,
  inspection: ByoaInputInspection,
  isWrongGameMismatch: boolean,
  t: LauncherStrings,
): string {
  if (isWrongGameMismatch) {
    return t.byoaWrongGameMismatch(
      gameTitle,
      inspection.matchedGameTitle || inspection.matchedGameId || "?",
    );
  }
  switch (inspection.status) {
    case "needs_extra_input":
      if (gameId === "minecraft-wiiu") {
        const missing = (
          inspection.extraDetails as { missing?: string } | undefined
        )?.missing;
        return missing === "base_game"
          ? t.byoaMinecraftNeedsBaseHint
          : t.byoaMinecraftNeedsUpdateHint;
      }
      return t.byoaNeedsExtraHint;
    case "needs_common_key":
      return t.byoaNeedsCommonKeyHint;
    case "version_mismatch":
      return gameId === "minecraft-wiiu"
        ? t.byoaMinecraftVersionHint
        : t.byoaVersionMismatchHint;
    case "incomplete":
      return t.byoaIncompleteHint;
    case "blocked_by_proprietary_sdk":
      return t.byoaBlockedHint;
    case "unsupported":
      if (gameId === "minecraft-wiiu") return t.byoaUnsupportedMinecraft;
      if (gameId === "buckshot-roulette") return t.byoaUnsupportedBuckshot;
      if (gameId === "slime-rancher") return t.byoaUnsupportedSlime;
      return t.byoaUnsupportedGeneric;
    default:
      return "";
  }
}

export interface ByoaModalProps {
  mode?: "modal" | "standalone";
  game: GameEntry;
  byoaInfo: ByoaGameInfo | null;
  coverUrl: string;
  coverBroken: boolean;
  onCoverError: () => void;
  inTauri: boolean;
  t: LauncherStrings;
  drives: DriveInfo[];
  loadingDrives: boolean;
  onRefreshDrives: (silent?: boolean) => Promise<void> | void;
  targetMode: TargetMode;
  onTargetModeChange?: (mode: TargetMode) => void;
  selectedDriveId: string;
  onSelectDrive: (driveId: string) => void;
  folderPath: string;
  resolvedTargetPath: string;
  selectedDrive: DriveInfo | null;
  onPickTargetFolder: () => void;
  draft: ByoaGameDraft;
  onUpdateDraft: (updater: (prev: ByoaGameDraft) => ByoaGameDraft) => void;
  activeBuild: ActiveByoaBuild | null;
  buildProgress: ByoaBuildProgress | null;
  latestCompleted: ByoaHistoryItem | null;
  onDismissCompleted: () => void;
  donations: SupportLink[];
  ejectingDrive: boolean;
  escapeDisabled?: boolean;
  onStartBuild: (
    game: GameEntry,
    byoaInfo: ByoaGameInfo,
    format: ByoaOutputFormat,
    targetMode: TargetMode,
  ) => void;
  onCancelBuild: () => void;
  onClose: () => void;
  onOpenFolder: (path: string) => void;
  onEjectDrive: (drive: DriveInfo) => void;
  onOpenExternalUrl: (url: string) => void;
  onShowToast: (
    text: string,
    tone: "info" | "success" | "warning" | "error",
  ) => void;
}

export default function ByoaModal({
  mode = "modal",
  game,
  byoaInfo,
  coverUrl,
  coverBroken,
  onCoverError,
  inTauri,
  t,
  drives,
  loadingDrives,
  onRefreshDrives,
  targetMode,
  onTargetModeChange,
  selectedDriveId,
  onSelectDrive,
  folderPath,
  resolvedTargetPath,
  selectedDrive,
  onPickTargetFolder,
  draft,
  onUpdateDraft,
  activeBuild,
  buildProgress,
  latestCompleted,
  onDismissCompleted,
  donations,
  ejectingDrive,
  escapeDisabled = false,
  onStartBuild,
  onCancelBuild,
  onClose,
  onOpenFolder,
  onEjectDrive,
  onOpenExternalUrl,
  onShowToast,
}: ByoaModalProps) {
  const [localTargetMode, setLocalTargetMode] = useState<TargetMode>(() => {
    const initialOutputs =
      draft.inspection && draft.inspection.supportedOutputs.length > 0
        ? draft.inspection.supportedOutputs
        : byoaInfo && byoaInfo.supportedOutputs.length > 0
          ? byoaInfo.supportedOutputs
          : (["wuhb", "wup", "decrypted"] as ByoaOutputFormat[]);
    const initialFmt = initialOutputs.includes(draft.selectedOutput)
      ? draft.selectedOutput
      : initialOutputs[0];
    return initialFmt === "decrypted" ? "folder" : targetMode;
  });
  const [isDragging, setIsDragging] = useState(false);
  const [inspecting, setInspecting] = useState(false);
  const [otpCandidates, setOtpCandidates] = useState<string[]>([]);
  const [editingWiiuKey, setEditingWiiuKey] = useState(false);
  const [showCommonKey, setShowCommonKey] = useState(false);
  const [logCopied, setLogCopied] = useState(false);
  const [localElapsedSec, setLocalElapsedSec] = useState(0);
  const [liveSpeedBps, setLiveSpeedBps] = useState(0);

  const mountedRef = useRef(true);
  const inspectSeqRef = useRef(0);
  const otpSeqRef = useRef(0);
  const prevOtpCandidatesRef = useRef<string[]>([]);
  const errorBoxRef = useRef<HTMLDivElement | null>(null);
  const copiedTimerRef = useRef<number | null>(null);
  const speedWindowRef = useRef<{
    phase: string;
    pass: ByoaCopyPassKind;
    bytesTotal: number;
    samples: Array<{ bytes: number; time: number }>;
    lastBytes: number;
  }>({ phase: "", pass: null, bytesTotal: 0, samples: [], lastBytes: 0 });

  const onUpdateDraftRef = useRef(onUpdateDraft);
  onUpdateDraftRef.current = onUpdateDraft;
  const onShowToastRef = useRef(onShowToast);
  onShowToastRef.current = onShowToast;
  const tRef = useRef(t);
  tRef.current = t;

  const isStandalone = mode === "standalone";
  const effectiveTargetMode: TargetMode = isStandalone
    ? targetMode
    : localTargetMode;
  const setEffectiveTargetMode = useCallback(
    (nextMode: TargetMode) => {
      if (isStandalone) {
        onTargetModeChange?.(nextMode);
      } else {
        setLocalTargetMode(nextMode);
      }
    },
    [isStandalone, onTargetModeChange],
  );
  const effectiveResolvedTargetPath = useMemo(() => {
    if (isStandalone) return resolvedTargetPath;
    return effectiveTargetMode === "sd_auto"
      ? (selectedDrive?.mountPath ?? "")
      : folderPath;
  }, [
    isStandalone,
    resolvedTargetPath,
    effectiveTargetMode,
    selectedDrive,
    folderPath,
  ]);
  const isKeylessGame = isKeylessByoaGame(game.id);
  const isThisGameBuilding = activeBuild?.gameId === game.id;
  const isOtherGameBuilding = Boolean(
    activeBuild && activeBuild.gameId !== game.id,
  );
  const isBusyForThisGame = isThisGameBuilding || inspecting;
  const isDoneView = latestCompleted?.state === "done";

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
    };
  }, []);

  const driveIdsKey = useMemo(
    () => drives.map((d) => `${d.id}\0${d.mountPath}`).join("\n"),
    [drives],
  );

  // Re-discover otp.bin / keys.txt candidates on open AND whenever drives change; clear stale auto-discovered path on SD eject!
  // Skip entirely for keyless games (Slime Rancher, Buckshot Roulette) so keysPath is never auto-populated.
  useEffect(() => {
    if (!inTauri || isKeylessGame) {
      if (isKeylessGame) {
        prevOtpCandidatesRef.current = [];
        setOtpCandidates([]);
      }
      return;
    }
    const seq = ++otpSeqRef.current;
    invoke<string[]>("byoa_discover_wiiu_keys")
      .then((found) => {
        if (
          !mountedRef.current ||
          seq !== otpSeqRef.current ||
          !Array.isArray(found)
        ) {
          return;
        }
        const prevCandidates = prevOtpCandidatesRef.current;
        prevOtpCandidatesRef.current = found;
        setOtpCandidates(found);
        onUpdateDraftRef.current((prev) => {
          const current = prev.keysPath.trim();
          if (!current) {
            if (!prev.commonKeyHex.trim() && found[0]) {
              return { ...prev, otpMode: "file", keysPath: found[0] };
            }
            return prev;
          }
          if (found.includes(current)) {
            return prev;
          }
          if (prevCandidates.includes(current)) {
            return { ...prev, keysPath: "" };
          }
          return prev;
        });
      })
      .catch(() => {
        // Ignore cleanly if byoa_discover_wiiu_keys is unavailable
      });
  }, [inTauri, isKeylessGame, game.id, driveIdsKey]);

  useEffect(() => {
    if (isBusyForThisGame || isDoneView) {
      setIsDragging(false);
    }
  }, [isBusyForThisGame, isDoneView]);

  // Tick elapsed seconds smoothly during active build
  useEffect(() => {
    if (!isThisGameBuilding || !activeBuild?.startedAt) {
      setLocalElapsedSec(0);
      return;
    }
    const tick = () => {
      setLocalElapsedSec(
        Math.max(0, Math.floor((Date.now() - activeBuild.startedAt) / 1000)),
      );
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, [isThisGameBuilding, activeBuild?.startedAt]);

  // Moving-window live transfer speed during byte-progress phases
  const progressCopyPass =
    isThisGameBuilding && buildProgress
      ? detectByoaCopyPass(buildProgress.phase, buildProgress.currentFile)
      : null;

  useEffect(() => {
    if (
      !isThisGameBuilding ||
      !buildProgress ||
      !BYOA_SPEED_PHASES.has(buildProgress.phase) ||
      !Number.isFinite(buildProgress.bytesTotal) ||
      buildProgress.bytesTotal < 4096
    ) {
      speedWindowRef.current = {
        phase: "",
        pass: null,
        bytesTotal: 0,
        samples: [],
        lastBytes: 0,
      };
      setLiveSpeedBps(0);
      return;
    }

    const { phase, bytesDone, bytesTotal } = buildProgress;
    const now = Date.now();
    const win = speedWindowRef.current;

    if (
      phase !== win.phase ||
      progressCopyPass !== win.pass ||
      bytesTotal !== win.bytesTotal ||
      bytesDone < win.lastBytes
    ) {
      speedWindowRef.current = {
        phase,
        pass: progressCopyPass,
        bytesTotal,
        samples: [{ bytes: bytesDone, time: now }],
        lastBytes: bytesDone,
      };
      setLiveSpeedBps(0);
      return;
    }

    if (bytesDone === win.lastBytes) {
      return;
    }

    win.samples.push({ bytes: bytesDone, time: now });
    win.lastBytes = bytesDone;

    while (win.samples.length > 2 && now - win.samples[0].time > 4000) {
      win.samples.shift();
    }

    const oldest = win.samples[0];
    const dtSec = (now - oldest.time) / 1000;
    const dBytes = bytesDone - oldest.bytes;
    if (dtSec >= 0.25 && dBytes > 0) {
      setLiveSpeedBps(dBytes / dtSec);
    }
  }, [
    isThisGameBuilding,
    progressCopyPass,
    buildProgress?.phase,
    buildProgress?.bytesDone,
    buildProgress?.bytesTotal,
  ]);

  // Auto-scroll error card into view when an error appears
  useEffect(() => {
    if (
      latestCompleted?.state === "error" &&
      !isThisGameBuilding &&
      errorBoxRef.current
    ) {
      errorBoxRef.current.scrollIntoView({
        behavior: "smooth",
        block: "nearest",
      });
    }
  }, [latestCompleted, isThisGameBuilding]);

  // Close modal on Escape WITHOUT cancelling active build (respecting stacked completionModal!)
  useEffect(() => {
    if (isStandalone || escapeDisabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isStandalone, escapeDisabled, onClose]);

  const runInspect = useCallback(
    async (
      primary: string,
      extras: string[],
      ckHex: string,
      kPath: string,
      otpMode: "file" | "hex",
      options?: { includeKeys?: boolean },
    ) => {
      const cleanPrimary = primary.trim();
      if (!cleanPrimary) return;
      if (!inTauri) {
        onShowToastRef.current(tRef.current.byoaDesktopOnly, "info");
        return;
      }
      const seq = ++inspectSeqRef.current;
      setInspecting(true);
      onDismissCompleted();
      onUpdateDraftRef.current((prev) => ({ ...prev, inspectError: null }));

      const normalizedHex = ckHex.replace(/\s+/g, "");
      const validHex = HEX_COMMON_KEY_RE.test(normalizedHex)
        ? normalizedHex
        : null;
      const cleanKeysPath = kPath.trim() || null;
      const wantsKeyInitially =
        !isKeylessGame &&
        (Boolean(options?.includeKeys) || isEncryptedPathHint(cleanPrimary));

      const makeRequest = (withKeys: boolean): ByoaInspectRequest => ({
        inputPath: cleanPrimary,
        extraInputPaths: extras,
        preferredGameId: game.id,
        strictGameId: true,
        wiiuCommonKeyHex:
          !isKeylessGame && withKeys && otpMode === "hex" ? validHex : null,
        keysPath:
          !isKeylessGame && withKeys && otpMode === "file"
            ? cleanKeysPath
            : null,
      });

      try {
        let res = await invoke<ByoaInputInspection>("byoa_inspect_input", {
          request: makeRequest(wantsKeyInitially),
        });
        if (!mountedRef.current || seq !== inspectSeqRef.current) return;

        let usedKeys = wantsKeyInitially;

        // If encrypted Wii U copy was detected on a clean keyless probe AND user already has a valid key,
        // automatically retry once with the key so they don't need an extra click.
        const hasCandidateKey =
          !isKeylessGame &&
          ((otpMode === "hex" && validHex !== null) ||
            (otpMode === "file" && cleanKeysPath !== null));

        if (
          !isKeylessGame &&
          res.status === "needs_common_key" &&
          !wantsKeyInitially &&
          hasCandidateKey
        ) {
          try {
            const retryRes = await invoke<ByoaInputInspection>(
              "byoa_inspect_input",
              { request: makeRequest(true) },
            );
            if (!mountedRef.current || seq !== inspectSeqRef.current) return;
            res = retryRes;
            usedKeys = true;
          } catch {
            // Keep the friendly needs_common_key prompt if the auto-picked key failed
          }
        }

        if (!mountedRef.current || seq !== inspectSeqRef.current) return;
        const needsDecryption =
          !isKeylessGame &&
          (res.status === "needs_common_key" ||
            isEncryptedWiiuInputKind(res.inputKind) ||
            usedKeys);

        onUpdateDraftRef.current((prev) => {
          const nextOutput =
            res.supportedOutputs.length > 0 &&
            !res.supportedOutputs.includes(prev.selectedOutput)
              ? res.supportedOutputs[0]
              : prev.selectedOutput;
          return {
            ...prev,
            inspection: res,
            inspectError: null,
            selectedOutput: nextOutput,
            inputNeedsDecryption: needsDecryption,
          };
        });
      } catch (err) {
        if (!mountedRef.current || seq !== inspectSeqRef.current) return;
        onUpdateDraftRef.current((prev) => ({
          ...prev,
          inspection: null,
          inspectError: sanitizeUserPaths(String(err)),
        }));
      } finally {
        if (mountedRef.current && seq === inspectSeqRef.current) {
          setInspecting(false);
        }
      }
    },
    [inTauri, isKeylessGame, game.id, onDismissCompleted],
  );

  const dropStateRef = useRef({
    blocked: false,
    isKeylessGame,
    inputPath: draft.inputPath,
    extraInputs: draft.extraInputs,
    otpMode: draft.otpMode,
    commonKeyHex: draft.commonKeyHex,
    keysPath: draft.keysPath,
    inspectionStatus: draft.inspection?.status ?? null,
    inputNeedsDecryption: Boolean(draft.inputNeedsDecryption),
    runInspect,
  });
  dropStateRef.current = {
    blocked: isBusyForThisGame || isDoneView,
    isKeylessGame,
    inputPath: draft.inputPath,
    extraInputs: draft.extraInputs,
    otpMode: draft.otpMode,
    commonKeyHex: draft.commonKeyHex,
    keysPath: draft.keysPath,
    inspectionStatus: draft.inspection?.status ?? null,
    inputNeedsDecryption: Boolean(draft.inputNeedsDecryption),
    runInspect,
  };

  // Native Tauri v2 OS Drag & Drop
  useEffect(() => {
    if (!inTauri || !byoaInfo) return;
    let unlisten: (() => void) | null = null;
    let active = true;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        const current = dropStateRef.current;
        if (!active || !mountedRef.current || current.blocked) {
          setIsDragging(false);
          return;
        }
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDragging(true);
        } else if (payload.type === "leave") {
          setIsDragging(false);
        } else if (payload.type === "drop") {
          setIsDragging(false);
          const rawPaths = payload.paths ?? [];
          if (rawPaths.length === 0) return;

          let droppedKeys: string | null = null;
          const gamePaths: string[] = [];

          for (const raw of rawPaths) {
            const p = raw?.trim();
            if (!p) continue;
            if (!current.isKeylessGame && isWiiuKeyFile(p)) {
              if (!droppedKeys) droppedKeys = p;
            } else {
              gamePaths.push(p);
            }
          }

          const effectiveKeys = droppedKeys ?? current.keysPath;
          const effectiveOtpMode: "file" | "hex" = droppedKeys
            ? "file"
            : current.otpMode;

          if (droppedKeys) {
            setEditingWiiuKey(false);
          }

          if (gamePaths.length > 0) {
            // Secondary drag-and-drop: append to extraInputs when awaiting extra input!
            if (
              current.inspectionStatus === "needs_extra_input" &&
              current.inputPath.trim()
            ) {
              const mergedExtras = [
                ...current.extraInputs,
                ...gamePaths.filter(
                  (p) =>
                    p !== current.inputPath && !current.extraInputs.includes(p),
                ),
              ];
              onUpdateDraftRef.current((prev) => ({
                ...prev,
                extraInputs: mergedExtras,
                otpMode: droppedKeys ? "file" : prev.otpMode,
                keysPath: droppedKeys ?? prev.keysPath,
              }));
              void current.runInspect(
                current.inputPath,
                mergedExtras,
                current.commonKeyHex,
                effectiveKeys,
                effectiveOtpMode,
                {
                  includeKeys:
                    Boolean(droppedKeys) || current.inputNeedsDecryption,
                },
              );
            } else {
              const [first, ...rest] = gamePaths;
              onUpdateDraftRef.current((prev) => ({
                ...prev,
                inputPath: first,
                extraInputs: rest,
                inputNeedsDecryption: false,
                otpMode: droppedKeys ? "file" : prev.otpMode,
                keysPath: droppedKeys ?? prev.keysPath,
              }));
              void current.runInspect(
                first,
                rest,
                current.commonKeyHex,
                effectiveKeys,
                effectiveOtpMode,
                { includeKeys: Boolean(droppedKeys) },
              );
            }
          } else if (droppedKeys) {
            onUpdateDraftRef.current((prev) => ({
              ...prev,
              otpMode: "file",
              keysPath: droppedKeys!,
            }));
            onShowToastRef.current(
              tRef.current.acnhToastKeysLoaded(baseName(droppedKeys)),
              "success",
            );
            if (
              current.inputPath.trim() &&
              (current.inspectionStatus === "needs_common_key" ||
                current.inputNeedsDecryption)
            ) {
              void current.runInspect(
                current.inputPath,
                current.extraInputs,
                current.commonKeyHex,
                droppedKeys,
                "file",
                { includeKeys: true },
              );
            }
          }
        }
      })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch((err) => console.warn("drag-drop listener unavailable:", err));

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri, byoaInfo]);

  const pickPrimary = useCallback(
    async (directory: boolean) => {
      if (!inTauri) {
        onShowToast(t.byoaDesktopOnly, "info");
        return;
      }
      try {
        const picked = await openDialog({
          directory,
          multiple: false,
          title: dialogTitle(directory ? t.byoaPickFolder : t.byoaPickFile),
        });
        if (typeof picked === "string" && picked.trim()) {
          onUpdateDraft((prev) => ({
            ...prev,
            inputPath: picked,
            extraInputs: [],
            inputNeedsDecryption: false,
          }));
          void runInspect(
            picked,
            [],
            draft.commonKeyHex,
            draft.keysPath,
            draft.otpMode,
            { includeKeys: false },
          );
        }
      } catch (err) {
        onShowToast(t.acnhToastPickFailed(String(err)), "error");
      }
    },
    [
      inTauri,
      onShowToast,
      t,
      draft.commonKeyHex,
      draft.keysPath,
      draft.otpMode,
      onUpdateDraft,
      runInspect,
    ],
  );

  const pickSecondary = useCallback(
    async (directory: boolean) => {
      if (!inTauri) {
        onShowToast(t.byoaDesktopOnly, "info");
        return;
      }
      try {
        const picked = await openDialog({
          directory,
          multiple: false,
          title: dialogTitle(
            directory ? t.byoaAddSecondaryFolder : t.byoaAddSecondaryFile,
          ),
        });
        if (typeof picked === "string" && picked.trim()) {
          const next = [
            ...draft.extraInputs.filter((p) => p !== picked),
            picked,
          ];
          onUpdateDraft((prev) => ({ ...prev, extraInputs: next }));
          if (draft.inputPath) {
            void runInspect(
              draft.inputPath,
              next,
              draft.commonKeyHex,
              draft.keysPath,
              draft.otpMode,
              { includeKeys: Boolean(draft.inputNeedsDecryption) },
            );
          }
        }
      } catch (err) {
        onShowToast(t.acnhToastPickFailed(String(err)), "error");
      }
    },
    [
      inTauri,
      onShowToast,
      t,
      draft.extraInputs,
      draft.inputPath,
      draft.commonKeyHex,
      draft.keysPath,
      draft.otpMode,
      draft.inputNeedsDecryption,
      onUpdateDraft,
      runInspect,
    ],
  );

  const pickPatchPack = useCallback(async () => {
    if (!inTauri) return;
    try {
      const picked = await openDialog({
        directory: false,
        multiple: false,
        title: dialogTitle(t.byoaPickPatchPack),
        filters: [
          { name: "Parhelio Patch Pack", extensions: ["ppack", "zip", "wuhb"] },
        ],
      });
      if (typeof picked === "string" && picked.trim()) {
        onUpdateDraft((prev) => ({ ...prev, patchPackPath: picked }));
      }
    } catch (err) {
      onShowToast(t.acnhToastPickFailed(String(err)), "error");
    }
  }, [inTauri, onShowToast, t, onUpdateDraft]);

  const pickKeysFile = useCallback(
    async (reinspectIfEncrypted: boolean) => {
      if (!inTauri) {
        onShowToast(t.byoaDesktopOnly, "info");
        return;
      }
      try {
        const picked = await openDialog({
          directory: false,
          multiple: false,
          title: dialogTitle(t.byoaPickKeysFile),
          filters: [{ name: "Wii U Keys", extensions: ["bin", "txt"] }],
        });
        if (typeof picked === "string" && picked.trim()) {
          onUpdateDraft((prev) => ({
            ...prev,
            otpMode: "file",
            keysPath: picked,
          }));
          setEditingWiiuKey(false);
          if (reinspectIfEncrypted && draft.inputPath.trim()) {
            void runInspect(
              draft.inputPath,
              draft.extraInputs,
              draft.commonKeyHex,
              picked,
              "file",
              { includeKeys: true },
            );
          }
        }
      } catch (err) {
        onShowToast(t.acnhToastPickFailed(String(err)), "error");
      }
    },
    [
      inTauri,
      onShowToast,
      t,
      draft.inputPath,
      draft.extraInputs,
      draft.commonKeyHex,
      onUpdateDraft,
      runInspect,
    ],
  );

  const handleSelectOtpCandidate = useCallback(
    (cand: string, reinspectIfEncrypted: boolean) => {
      onUpdateDraft((prev) => ({
        ...prev,
        otpMode: "file",
        keysPath: cand,
      }));
      setEditingWiiuKey(false);
      if (reinspectIfEncrypted && draft.inputPath.trim()) {
        void runInspect(
          draft.inputPath,
          draft.extraInputs,
          draft.commonKeyHex,
          cand,
          "file",
          { includeKeys: true },
        );
      }
    },
    [
      onUpdateDraft,
      draft.inputPath,
      draft.extraInputs,
      draft.commonKeyHex,
      runInspect,
    ],
  );

  const handleClearDraft = useCallback(() => {
    if (isThisGameBuilding) return;
    inspectSeqRef.current += 1;
    setInspecting(false);
    onDismissCompleted();
    onUpdateDraft((prev) => ({
      ...prev,
      inputPath: "",
      extraInputs: [],
      inputNeedsDecryption: false,
      inspection: null,
      inspectError: null,
    }));
  }, [isThisGameBuilding, onDismissCompleted, onUpdateDraft]);

  const inspection = draft.inspection;
  const isWrongGameMismatch = Boolean(
    inspection &&
      inspection.matchedGameId &&
      inspection.matchedGameId !== game.id,
  );
  const statusInfo = inspection
    ? isWrongGameMismatch
      ? { label: t.byoaStatusUnsupported, tone: "err" as const }
      : statusMeta(inspection.status, t)
    : null;

  const supportedOutputs: ByoaOutputFormat[] = useMemo(() => {
    if (inspection && inspection.supportedOutputs.length > 0) {
      return inspection.supportedOutputs;
    }
    if (byoaInfo && byoaInfo.supportedOutputs.length > 0) {
      return byoaInfo.supportedOutputs;
    }
    return ["wuhb", "wup", "decrypted"];
  }, [inspection, byoaInfo]);

  const effectiveFormat: ByoaOutputFormat = useMemo(() => {
    return supportedOutputs.includes(draft.selectedOutput)
      ? draft.selectedOutput
      : supportedOutputs[0];
  }, [supportedOutputs, draft.selectedOutput]);

  const handleSelectFormat = useCallback(
    (fmt: ByoaOutputFormat) => {
      onDismissCompleted();
      onUpdateDraft((prev) => ({ ...prev, selectedOutput: fmt }));
      // Auto-switch to Folder mode locally if unpacked package is chosen while SD Card is active
      if (fmt === "decrypted" && effectiveTargetMode === "sd_auto") {
        setEffectiveTargetMode("folder");
      }
    },
    [
      onDismissCompleted,
      onUpdateDraft,
      effectiveTargetMode,
      setEffectiveTargetMode,
    ],
  );

  const handleSelectDestinationTab = useCallback(
    (nextMode: "sd_auto" | "folder") => {
      onDismissCompleted();
      if (nextMode === "sd_auto") {
        // Keep unpacked packages off SD root by switching to the first SD-ready format
        if (effectiveFormat === "decrypted") {
          const sdFmt =
            supportedOutputs.find((f) => f !== "decrypted") ??
            supportedOutputs[0];
          if (sdFmt && sdFmt !== "decrypted") {
            onUpdateDraft((prev) => ({ ...prev, selectedOutput: sdFmt }));
          }
        }
        setEffectiveTargetMode("sd_auto");
        if (inTauri && !isThisGameBuilding) {
          void onRefreshDrives(true);
        }
      } else {
        setEffectiveTargetMode("folder");
      }
    },
    [
      onDismissCompleted,
      effectiveFormat,
      supportedOutputs,
      onUpdateDraft,
      setEffectiveTargetMode,
      inTauri,
      isThisGameBuilding,
      onRefreshDrives,
    ],
  );

  // Derived target, key & progressive 3-step readiness
  const hasTarget = effectiveResolvedTargetPath.trim().length > 0;
  const needsWupKey = Boolean(
    byoaInfo?.buildAvailable && effectiveFormat === "wup" && !isKeylessGame,
  );
  const normalizedCommonKey = useMemo(
    () => draft.commonKeyHex.replace(/\s+/g, ""),
    [draft.commonKeyHex],
  );
  const isCommonKeyValid = HEX_COMMON_KEY_RE.test(normalizedCommonKey);
  const hasValidWiiuKey =
    draft.otpMode === "hex"
      ? isCommonKeyValid
      : Boolean(draft.keysPath.trim());

  const estimatedBytes = useMemo(() => {
    const byFormat = inspection?.extraDetails?.estimatedOutputBytesByFormat as
      | Partial<Record<ByoaOutputFormat, unknown>>
      | undefined;
    const formatSpecific = byFormat?.[effectiveFormat];
    if (
      typeof formatSpecific === "number" &&
      Number.isFinite(formatSpecific) &&
      formatSpecific > 0
    ) {
      return formatSpecific;
    }
    return inspection?.estimatedOutputBytes ?? 0;
  }, [inspection, effectiveFormat]);
  const sdRequiredBytes =
    estimatedBytes > 0 ? estimatedBytes + BYOA_DISK_SPACE_MARGIN_BYTES : 0;
  const sdSpaceInsufficient = useMemo(() => {
    if (
      effectiveTargetMode !== "sd_auto" ||
      !selectedDrive ||
      sdRequiredBytes <= 0
    ) {
      return false;
    }
    return (
      selectedDrive.totalBytes > 0 && selectedDrive.freeBytes < sdRequiredBytes
    );
  }, [effectiveTargetMode, selectedDrive, sdRequiredBytes]);

  const step1Complete =
    Boolean(draft.inputPath.trim()) &&
    !inspecting &&
    Boolean(inspection) &&
    !isWrongGameMismatch &&
    inspection?.status === "ready" &&
    Boolean(inspection?.buildAvailable) &&
    inspection?.matchedGameId === game.id;

  const step2Unlocked = step1Complete;

  useEffect(() => {
    if (
      !step2Unlocked ||
      effectiveFormat !== "decrypted" ||
      effectiveTargetMode !== "sd_auto"
    ) {
      return;
    }
    const sdFormat = supportedOutputs.find((f) => f !== "decrypted");
    if (sdFormat) {
      onUpdateDraftRef.current((prev) =>
        prev.selectedOutput === sdFormat
          ? prev
          : { ...prev, selectedOutput: sdFormat },
      );
    } else {
      setEffectiveTargetMode("folder");
    }
  }, [
    step2Unlocked,
    effectiveFormat,
    effectiveTargetMode,
    supportedOutputs,
    setEffectiveTargetMode,
  ]);
  const step2Complete =
    step2Unlocked &&
    hasTarget &&
    (!needsWupKey || hasValidWiiuKey) &&
    !sdSpaceInsufficient;
  const step3Unlocked = step1Complete && step2Complete;

  const canStartBuild =
    inTauri &&
    Boolean(byoaInfo) &&
    !isThisGameBuilding &&
    !isOtherGameBuilding &&
    !inspecting &&
    step3Unlocked;

  const destinationPreview = useMemo(
    () =>
      buildByoaDestinationPreview(
        game.slug,
        byoaInfo,
        effectiveFormat,
        effectiveTargetMode,
        effectiveResolvedTargetPath,
      ),
    [
      game.slug,
      byoaInfo,
      effectiveFormat,
      effectiveTargetMode,
      effectiveResolvedTargetPath,
    ],
  );

  const destinationShortHint = useMemo(() => {
    const cleanWuhb = byoaInfo?.defaultWuhbFilename || `${game.slug}.wuhb`;
    const cleanWup = byoaInfo?.defaultWupFolderName || `${game.slug}_WiiU`;
    if (effectiveFormat === "decrypted") {
      return isKeylessGame ? t.byoaUnpackedFolderHint : t.acnhTargetUnpackedHint;
    }
    if (effectiveTargetMode === "sd_auto") {
      return effectiveFormat === "wuhb"
        ? t.byoaTargetSdWuhbHint(cleanWuhb)
        : t.acnhTargetSdHint(cleanWup);
    }
    return effectiveFormat === "wuhb"
      ? t.byoaTargetFolderFileHint(cleanWuhb)
      : t.acnhTargetFolderHint(cleanWup);
  }, [byoaInfo, game.slug, effectiveFormat, effectiveTargetMode, isKeylessGame, t]);

  // Safe Eject drive strictly bound to the recorded writtenDriveMount!
  const writtenDrive = useMemo(() => {
    if (
      !latestCompleted ||
      latestCompleted.state !== "done" ||
      !latestCompleted.writtenDriveMount
    ) {
      return null;
    }
    const match =
      drives.find((d) => d.mountPath === latestCompleted.writtenDriveMount) ??
      null;
    return match?.isRemovable ? match : null;
  }, [latestCompleted, drives]);

  // Error classification & sanitized technical details
  const errorInfo = useMemo(() => {
    if (!latestCompleted || latestCompleted.state !== "error") return null;
    const raw = latestCompleted.errorMessage || t.byoaBuildErrorToast;
    const sanitized = sanitizeUserPaths(raw);
    const classified = classifyByoaError(raw, t, supportedOutputs);
    const failedPhase = latestCompleted.failedPhase ?? null;
    const failedPhaseLabel =
      failedPhase && !TERMINAL_BYOA_PHASES.has(failedPhase)
        ? byoaPhaseLabel(failedPhase, t, latestCompleted.targetMode)
        : null;
    return {
      ...classified,
      sanitized,
      failedPhase,
      failedPhaseLabel,
    };
  }, [latestCompleted, supportedOutputs, t]);

  const handleCopyErrorLog = useCallback(async () => {
    if (!errorInfo) return;
    const lines: string[] = [`Game: ${game.title}`];
    if (errorInfo.failedPhaseLabel) {
      lines.push(
        `Stage: ${errorInfo.failedPhaseLabel}${
          errorInfo.failedPhase ? ` (${errorInfo.failedPhase})` : ""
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
  }, [errorInfo, game.title, onShowToast, t.acnhErrorLogCopied]);

  const progressPct =
    isThisGameBuilding && buildProgress
      ? Math.min(
          isDownloadPhase(buildProgress.phase) ? 99 : 100,
          Math.max(0, Math.round(buildProgress.percent)),
        )
      : 0;
  const stageMetric =
    isThisGameBuilding && buildProgress
      ? formatByoaMetric(buildProgress, t)
      : null;
  const activeTargetMode = activeBuild?.targetMode ?? effectiveTargetMode;
  const phaseDesc =
    isThisGameBuilding && buildProgress
      ? byoaPhaseDescription(
          buildProgress.phase,
          activeTargetMode,
          t,
          buildProgress.currentFile,
        )
      : null;
  const displayCurrentFile =
    isThisGameBuilding && buildProgress
      ? formatByoaCurrentFile(buildProgress.currentFile)
      : "";

  const keySummaryLabel =
    draft.otpMode === "file" && draft.keysPath
      ? baseName(draft.keysPath)
      : t.acnhOtpReady;

  const showStep2WupKey =
    needsWupKey && hasTarget && inspection?.status !== "needs_common_key";
  const showStep2KeyEditor =
    showStep2WupKey && (!hasValidWiiuKey || editingWiiuKey);

  const acceptedFormatsSubtitle =
    t.byoaAcceptedFormatsShort[game.id] ??
    t.byoaGameGuides[game.id]?.formats ??
    t.byoaDropSub;

  const introSubtitle =
    t.byoaStandaloneIntros[game.id] ??
    t.gameSummaries[game.id] ??
    game.subtitle;

  const displayRegion = formatDisplayRegion(inspection?.detectedRegion);

  const themeClass =
    game.slug === "minecraft" ||
    game.slug === "buckshot" ||
    game.slug === "slime"
      ? `byoa-etcher-root byoa-theme-${game.slug}`
      : "byoa-etcher-root";

  const renderWiiuKeyBox = (context: "decrypt" | "wup") => {
    const isDecrypt = context === "decrypt";
    return (
      <div className="acnh-key-box acnh-inline-key-box">
        <div className="acnh-key-header">
          <div className="acnh-key-title">
            <KeyRound size={13} className="acnh-teal-icon" />
            <span>{t.acnhOtpTitle}</span>
          </div>
          {!isDecrypt && hasValidWiiuKey && (
            <button
              type="button"
              className="ghost-mini-btn"
              onClick={() => setEditingWiiuKey(false)}
              aria-label={t.phaseDone}
              title={t.phaseDone}
            >
              <Check size={12} />
            </button>
          )}
        </div>

        <p className="acnh-key-hint">{t.byoaWiiuKeyHint}</p>

        <div className="segmented-tabs acnh-otp-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={draft.otpMode === "file"}
            className={`seg-tab ${draft.otpMode === "file" ? "is-active" : ""}`}
            disabled={isBusyForThisGame}
            onClick={() =>
              onUpdateDraft((prev) => ({ ...prev, otpMode: "file" }))
            }
          >
            {t.byoaWiiuKeyModeFile}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={draft.otpMode === "hex"}
            className={`seg-tab ${draft.otpMode === "hex" ? "is-active" : ""}`}
            disabled={isBusyForThisGame}
            onClick={() => {
              if (!isDecrypt) setEditingWiiuKey(true);
              onUpdateDraft((prev) => ({ ...prev, otpMode: "hex" }));
            }}
          >
            {t.acnhOtpModeHex}
          </button>
        </div>

        {draft.otpMode === "file" ? (
          <>
            <button
              type="button"
              className="secondary-btn acnh-step-btn"
              disabled={isBusyForThisGame}
              onClick={() => void pickKeysFile(isDecrypt)}
            >
              <Folder size={13} />
              <span>{t.byoaPickKeysFile}</span>
            </button>

            {otpCandidates.length > 0 && (
              <div className="acnh-otp-chips">
                {otpCandidates.map((cand) => {
                  const active = draft.keysPath === cand;
                  return (
                    <button
                      key={cand}
                      type="button"
                      className={`acnh-otp-chip mono ${
                        active ? "is-active" : ""
                      }`}
                      disabled={isBusyForThisGame}
                      onClick={() => handleSelectOtpCandidate(cand, isDecrypt)}
                      title={sanitizeUserPaths(cand)}
                    >
                      {formatOtpChipLabel(cand, otpCandidates.length > 1)}
                    </button>
                  );
                })}
              </div>
            )}

            {draft.keysPath && !otpCandidates.includes(draft.keysPath) && (
              <div className="byoa-chip-list">
                <span
                  className="byoa-path-chip mono"
                  title={sanitizeUserPaths(draft.keysPath)}
                >
                  <span>{baseName(draft.keysPath)}</span>
                  <button
                    type="button"
                    className="icon-mini-btn"
                    disabled={isBusyForThisGame}
                    aria-label={t.byoaClearInput}
                    onClick={() =>
                      onUpdateDraft((prev) => ({ ...prev, keysPath: "" }))
                    }
                  >
                    <X size={11} />
                  </button>
                </span>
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
              value={draft.commonKeyHex}
              disabled={isBusyForThisGame}
              onFocus={() => {
                if (!isDecrypt) setEditingWiiuKey(true);
              }}
              onChange={(e) => {
                if (!isDecrypt) setEditingWiiuKey(true);
                const val = e.target.value;
                onUpdateDraft((prev) => ({ ...prev, commonKeyHex: val }));
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter" && isCommonKeyValid) {
                  if (isDecrypt && draft.inputPath.trim()) {
                    void runInspect(
                      draft.inputPath,
                      draft.extraInputs,
                      draft.commonKeyHex,
                      draft.keysPath,
                      "hex",
                      { includeKeys: true },
                    );
                  } else if (!isDecrypt) {
                    setEditingWiiuKey(false);
                  }
                }
              }}
              placeholder={t.byoaCommonKeyPlaceholder}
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
                showCommonKey ? t.acnhOtpHideKeyAria : t.acnhOtpShowKeyAria
              }
            >
              {showCommonKey ? <EyeOff size={14} /> : <Eye size={14} />}
            </button>
          </div>
        )}

        {draft.otpMode === "hex" &&
          normalizedCommonKey.length > 0 &&
          !isCommonKeyValid && (
            <span className="acnh-field-err">{t.acnhOtpInvalidHex}</span>
          )}

        {isDecrypt && (
          <button
            type="button"
            className="primary-action-btn acnh-primary-btn acnh-step-btn"
            disabled={isBusyForThisGame || !hasValidWiiuKey}
            onClick={() =>
              void runInspect(
                draft.inputPath,
                draft.extraInputs,
                draft.commonKeyHex,
                draft.keysPath,
                draft.otpMode,
                { includeKeys: true },
              )
            }
          >
            <RefreshCw size={13} />
            <span>{t.byoaReinspect}</span>
          </button>
        )}
      </div>
    );
  };

  const panelBody = (
    <div className={`acnh-builder-body is-${mode} ${themeClass}`}>
      {/* Slim Standalone Game Strip (matching StandaloneAcnhApp) */}
      {isStandalone && (
        <section className="acnh-hero-card is-compact">
          <div className="acnh-hero-cover is-compact">
            {!coverBroken ? (
              <img
                src={coverUrl}
                alt={game.title}
                className="game-cover-img"
                onError={onCoverError}
              />
            ) : (
              <div className="game-cover-fallback">
                <Gamepad2 size={24} />
              </div>
            )}
          </div>
          <div className="acnh-hero-meta">
            <h1 className="acnh-hero-title">{game.title}</h1>
            <p className="acnh-hero-intro">{introSubtitle}</p>
          </div>
        </section>
      )}

      {/* Desktop-only web preview notice */}
      {!inTauri && (
        <div className="inline-alert is-warn">
          <AlertTriangle size={15} />
          <span>{t.byoaDesktopOnly}</span>
        </div>
      )}

      {/* Another build is currently active */}
      {isOtherGameBuilding && (
        <div className="inline-alert is-warn">
          <AlertTriangle size={15} />
          <span>{t.activityOtherBuildBusy}</span>
        </div>
      )}

      {/* CASE A: Game has no registered builder yet */}
      {!byoaInfo ? (
        <section className="byoa-coming-soon-box">
          <h3>{t.modalComingSoonTitle}</h3>
          <p>{t.gameSummaries[game.id] ?? game.summary}</p>
        </section>
      ) : isThisGameBuilding && buildProgress ? (
        /* FOCUSED VIEW 1: Active Build Progress */
        <section className="panel acnh-focus-card">
          <div className="acnh-focus-icon is-active" aria-hidden="true">
            <Loader2 size={26} className="spin" />
          </div>

          {buildProgress.totalSteps > 0 && buildProgress.currentStep > 0 && (
            <div className="acnh-focus-step-counter">
              {t.acnhStageCounter(
                Math.min(buildProgress.currentStep, buildProgress.totalSteps),
                buildProgress.totalSteps,
              )}
            </div>
          )}

          <div className="acnh-focus-stage">
            {byoaPhaseLabel(
              buildProgress.phase,
              t,
              activeTargetMode,
              buildProgress.currentFile,
            )}
          </div>

          {phaseDesc && <p className="acnh-focus-desc">{phaseDesc}</p>}

          <div className="acnh-focus-pct mono">{progressPct}%</div>

          <div className="progress-track acnh-focus-track">
            <div
              className="progress-fill is-acnh"
              style={{ width: `${progressPct}%` }}
            />
          </div>

          <div className="transfer-stats acnh-focus-stats">
            {stageMetric && (
              <div className="stat-chip">
                <Gauge size={12} />
                <span className="mono">{stageMetric}</span>
              </div>
            )}
            {liveSpeedBps > 0 && (
              <div className="stat-chip">
                <Zap size={12} />
                <span className="mono">{formatSpeed(liveSpeedBps, t)}</span>
              </div>
            )}
            <div className="stat-chip">
              <Clock size={12} />
              <span className="mono">
                {t.acnhElapsedLabel}: {formatEta(localElapsedSec, t)}
              </span>
            </div>
          </div>

          {displayCurrentFile && (
            <div
              className="acnh-progress-detail mono truncate"
              title={displayCurrentFile}
            >
              {displayCurrentFile}
            </div>
          )}

          {activeBuild?.targetPath && (
            <div
              className="acnh-focus-dest mono"
              title={sanitizeUserPaths(activeBuild.targetPath)}
            >
              <HardDrive size={12} aria-hidden="true" />
              <span className="truncate">
                {sanitizeUserPaths(activeBuild.targetPath)}
              </span>
            </div>
          )}

          <p className="acnh-focus-hint">{t.byoaBuildRunningNote}</p>

          <div className="acnh-focus-actions">
            {!isStandalone && (
              <button
                type="button"
                className="secondary-btn acnh-focus-btn"
                onClick={onClose}
              >
                <span>{t.modalMinimizeToBg}</span>
              </button>
            )}
            <button
              type="button"
              className="primary-action-btn is-danger acnh-focus-btn"
              onClick={onCancelBuild}
              disabled={activeBuild?.cancelling}
            >
              {activeBuild?.cancelling ? (
                <Loader2 size={15} className="spin" />
              ) : (
                <X size={15} />
              )}
              <span>
                {activeBuild?.cancelling
                  ? t.acnhCancellingBtn
                  : t.byoaCancelBuild}
              </span>
            </button>
          </div>
        </section>
      ) : latestCompleted && latestCompleted.state === "done" ? (
        /* FOCUSED VIEW 2: Build Completed */
        <section className="panel acnh-focus-card is-done">
          <div className="acnh-focus-icon is-done" aria-hidden="true">
            <CheckCircle2 size={28} />
          </div>

          <div className="acnh-focus-stage">{t.acnhBuildDoneTitle}</div>

          {latestCompleted.filesWritten != null &&
          latestCompleted.bytesWritten != null &&
          latestCompleted.elapsedMs != null ? (
            <div className="acnh-result-meta mono">
              {t.acnhBuildDoneMeta(
                latestCompleted.filesWritten,
                formatBytes(latestCompleted.bytesWritten, t),
                formatEta(Math.max(1, Math.round(latestCompleted.elapsedMs / 1000)), t),
              )}
            </div>
          ) : (
            latestCompleted.elapsedMs != null && (
              <div className="acnh-result-meta mono">
                {t.modalElapsedSec((latestCompleted.elapsedMs / 1000).toFixed(1))}
              </div>
            )
          )}

          {latestCompleted.destinationPath && (
            <div
              className="modal-path mono acnh-focus-path"
              title={latestCompleted.destinationPath}
            >
              {latestCompleted.destinationPath}
            </div>
          )}

          {latestCompleted.warnings && latestCompleted.warnings.length > 0 && (
            <div className="inline-alert is-warn byoa-done-warnings">
              <AlertTriangle size={14} />
              <ul className="byoa-warning-list">
                {latestCompleted.warnings.map((w, idx) => (
                  <li key={idx}>{sanitizeUserPaths(w)}</li>
                ))}
              </ul>
            </div>
          )}

          <div className="modal-actions-row acnh-focus-actions">
            {latestCompleted.destinationPath && (
              <button
                type="button"
                className="primary-action-btn acnh-primary-btn acnh-focus-btn"
                onClick={() => onOpenFolder(latestCompleted.destinationPath!)}
              >
                <FolderOpen size={15} />
                <span>{t.openFolder}</span>
              </button>
            )}
            {writtenDrive && (
              <button
                type="button"
                className="secondary-btn is-emerald"
                disabled={ejectingDrive}
                onClick={() => onEjectDrive(writtenDrive)}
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
              onClick={onDismissCompleted}
            >
              <span>{t.acnhBuildAgainBtn}</span>
            </button>
          </div>

          {!isStandalone && donations.length > 0 && (
            <div className="byoa-done-support">
              <div className="modal-divider" />
              <div className="modal-support">
                <p className="modal-support-text">
                  <Coffee size={13} aria-hidden="true" />
                  <span>{t.modalSupportText}</span>
                </p>
                <div className="modal-support-links">
                  {donations.map((item) => (
                    <button
                      key={item.url}
                      type="button"
                      className="modal-donate-btn"
                      onClick={() => onOpenExternalUrl(item.url)}
                    >
                      <span>{item.label}</span>
                      <ExternalLink size={12} aria-hidden="true" />
                    </button>
                  ))}
                </div>
              </div>
            </div>
          )}
        </section>
      ) : (
        /* PROGRESSIVE 3-STEP BALENAETCHER FLOW */
        <>
          <div className="acnh-etcher-flow">
            {/* ===============================================================
                STEP 1: GAME COPY
               =============================================================== */}
            <section
              className={`panel acnh-step-card ${
                step1Complete ? "is-done" : "is-current"
              } ${isDragging ? "is-drag-over" : ""}`}
              onDragOver={(e) => {
                e.preventDefault();
                if (!isBusyForThisGame && !isDoneView) setIsDragging(true);
              }}
              onDragLeave={() => setIsDragging(false)}
              onDrop={(e) => {
                e.preventDefault();
                setIsDragging(false);
              }}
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
                    <CheckCircle2 size={24} />
                  </div>

                  <div
                    className="acnh-step-selected-name"
                    title={sanitizeUserPaths(draft.inputPath)}
                  >
                    {baseName(draft.inputPath)}
                  </div>

                  <div className="acnh-step-meta">
                    <span className="byoa-status-text is-ok">
                      {t.byoaStatusReady}
                    </span>
                    {inspection?.detectedVersion && (
                      <span
                        className="byoa-step-version mono muted"
                        title={inspection.detectedVersion}
                      >
                        {inspection.detectedVersion}
                      </span>
                    )}
                    {displayRegion && (
                      <span
                        className="byoa-step-version mono muted"
                        title={displayRegion}
                      >
                        {displayRegion}
                      </span>
                    )}
                    {estimatedBytes > 0 && (
                      <span className="mono">
                        {t.acnhEstimatedSizeLabel(
                          formatBytes(estimatedBytes, t),
                        )}
                      </span>
                    )}
                    {draft.extraInputs.length > 0 && (
                      <span className="acnh-keys-used mono">
                        {t.byoaExtraAttachedLabel(draft.extraInputs.length)}
                      </span>
                    )}
                  </div>

                  <button
                    type="button"
                    className="secondary-btn acnh-step-change-btn"
                    onClick={handleClearDraft}
                  >
                    <span>{t.acnhChangeSourceBtn}</span>
                  </button>
                </div>
              ) : inspecting ? (
                <div className="acnh-step-center">
                  <div className="acnh-step-glyph is-active" aria-hidden="true">
                    <Loader2 size={24} className="spin" />
                  </div>
                  <div
                    className="acnh-step-selected-name"
                    title={sanitizeUserPaths(draft.inputPath)}
                  >
                    {baseName(draft.inputPath)}
                  </div>
                  <div className="acnh-step-sub">{t.byoaInspecting}</div>
                </div>
              ) : (
                <div className="acnh-step-center">
                  <div className="acnh-step-glyph is-active" aria-hidden="true">
                    <Upload size={24} />
                  </div>

                  <div className="acnh-step-sub">
                    {isDragging
                      ? t.acnhDropTitleActive
                      : game.id === "minecraft-wiiu"
                        ? t.byoaMinecraftDropTitle
                        : t.acnhDropTitle}
                  </div>

                  <div className="acnh-step-actions">
                    <button
                      type="button"
                      className="primary-action-btn acnh-primary-btn acnh-step-btn"
                      onClick={() => void pickPrimary(false)}
                      disabled={isBusyForThisGame}
                    >
                      <FileArchive size={15} />
                      <span>{t.acnhPickFileBtn}</span>
                    </button>
                    <button
                      type="button"
                      className="secondary-btn acnh-step-btn"
                      onClick={() => void pickPrimary(true)}
                      disabled={isBusyForThisGame}
                    >
                      <Folder size={14} />
                      <span>{t.acnhPickFolderBtn}</span>
                    </button>
                  </div>

                  <div className="acnh-step-formats mono">
                    {acceptedFormatsSubtitle}
                  </div>

                  {/* Inline inspect error */}
                  {draft.inputPath && draft.inspectError && (
                    <div className="inline-alert is-error acnh-step-alert">
                      <AlertTriangle size={14} />
                      <span>
                        {t.acnhInspectError(
                          sanitizeUserPaths(draft.inspectError),
                        )}
                      </span>
                    </div>
                  )}

                  {/* Inline localized inspection status & follow-up */}
                  {draft.inputPath &&
                    !draft.inspectError &&
                    inspection &&
                    statusInfo && (
                      <div className="acnh-step-feedback">
                        <span
                          className={`byoa-status-text is-${statusInfo.tone}`}
                        >
                          {statusInfo.label}
                        </span>
                        <p
                          className={`acnh-inspect-msg ${
                            statusInfo.tone === "warn" ? "is-warn" : ""
                          }`}
                        >
                          {localizedInspectionHint(
                            game.id,
                            game.title,
                            inspection,
                            isWrongGameMismatch,
                            t,
                          )}
                        </p>

                        {/* Follow-up A: Secondary input (e.g. Minecraft Update v688) */}
                        {!isWrongGameMismatch &&
                          inspection.status === "needs_extra_input" && (
                            <div className="acnh-key-box acnh-inline-key-box">
                              <div className="byoa-adv-row">
                                <button
                                  type="button"
                                  className="primary-action-btn acnh-primary-btn acnh-step-btn"
                                  disabled={isBusyForThisGame}
                                  onClick={() => void pickSecondary(true)}
                                >
                                  <FolderOpen size={13} />
                                  <span>{t.byoaAddSecondaryFolder}</span>
                                </button>
                                <button
                                  type="button"
                                  className="secondary-btn acnh-step-btn"
                                  disabled={isBusyForThisGame}
                                  onClick={() => void pickSecondary(false)}
                                >
                                  <FileArchive size={13} />
                                  <span>{t.byoaAddSecondaryFile}</span>
                                </button>
                              </div>

                              {draft.extraInputs.length > 0 && (
                                <div className="byoa-chip-list">
                                  {draft.extraInputs.map((ep) => (
                                    <span
                                      key={ep}
                                      className="byoa-path-chip mono"
                                      title={sanitizeUserPaths(ep)}
                                    >
                                      <span>{baseName(ep)}</span>
                                      <button
                                        type="button"
                                        className="icon-mini-btn"
                                        disabled={isBusyForThisGame}
                                        aria-label={t.byoaClearInput}
                                        onClick={() => {
                                          const next =
                                            draft.extraInputs.filter(
                                              (p) => p !== ep,
                                            );
                                          onUpdateDraft((prev) => ({
                                            ...prev,
                                            extraInputs: next,
                                          }));
                                          if (draft.inputPath) {
                                            void runInspect(
                                              draft.inputPath,
                                              next,
                                              draft.commonKeyHex,
                                              draft.keysPath,
                                              draft.otpMode,
                                              {
                                                includeKeys: Boolean(
                                                  draft.inputNeedsDecryption,
                                                ),
                                              },
                                            );
                                          }
                                        }}
                                      >
                                        <X size={11} />
                                      </button>
                                    </span>
                                  ))}
                                </div>
                              )}
                            </div>
                          )}

                        {/* Follow-up B: Encrypted Wii U copy needing decryption key */}
                        {!isWrongGameMismatch &&
                          inspection.status === "needs_common_key" &&
                          renderWiiuKeyBox("decrypt")}

                        <button
                          type="button"
                          className="ghost-mini-btn"
                          onClick={handleClearDraft}
                        >
                          <X size={12} />
                          <span>{t.byoaClearInput}</span>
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
                STEP 2: DESTINATION & FORMAT (Locked until Step 1 completes)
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
                {step2Unlocked && effectiveTargetMode === "sd_auto" && (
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
                  {/* Inline SD Card / Folder segmented toggle */}
                  <div
                    className="segmented-tabs"
                    role="tablist"
                    aria-label={t.acnhStep2Title}
                  >
                    <button
                      type="button"
                      role="tab"
                      aria-selected={effectiveTargetMode === "sd_auto"}
                      className={`seg-tab ${effectiveTargetMode === "sd_auto" ? "is-active" : ""}`}
                      onClick={() => handleSelectDestinationTab("sd_auto")}
                    >
                      {t.acnhTargetTabSd}
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={effectiveTargetMode !== "sd_auto"}
                      className={`seg-tab ${effectiveTargetMode !== "sd_auto" ? "is-active" : ""}`}
                      onClick={() => handleSelectDestinationTab("folder")}
                    >
                      {t.acnhTargetTabFolder}
                    </button>
                  </div>

                  {/* Inline SD Drive Picker OR Folder Picker */}
                  {effectiveTargetMode === "sd_auto" ? (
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
                                onClick={() => onSelectDrive(drive.id)}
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
                        onClick={onPickTargetFolder}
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

                  {/* Output Format Selector */}
                  <div className="byoa-format-block">
                    <span className="byoa-field-label">
                      {t.byoaOutputFormat}
                    </span>
                    <div className="byoa-format-grid" role="group">
                      {supportedOutputs.map((fmt) => {
                        const active = effectiveFormat === fmt;
                        return (
                          <button
                            key={fmt}
                            type="button"
                            aria-pressed={active}
                            className={`byoa-format-pill ${active ? "is-active" : ""}`}
                            onClick={() => handleSelectFormat(fmt)}
                          >
                            <span>{formatOutputLabel(fmt, t)}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <p className="folder-explain acnh-step-hint">
                    {destinationShortHint}
                  </p>

                  {sdSpaceInsufficient && selectedDrive && (
                    <div className="inline-alert is-error">
                      <AlertTriangle size={14} />
                      <span>
                        {t.acnhInsufficientSdSpace(
                          formatBytes(sdRequiredBytes, t),
                          formatBytes(selectedDrive.freeBytes, t),
                        )}
                      </span>
                    </div>
                  )}

                  {/* Conditional Wii U Key: visible ONLY when effectiveFormat === "wup" (and never duplicated) */}
                  {showStep2WupKey && !showStep2KeyEditor && (
                    <div className="acnh-key-ready-row">
                      <div className="acnh-key-ready-left">
                        <KeyRound size={13} className="ok-icon" />
                        <span
                          className="truncate"
                          title={
                            draft.keysPath
                              ? sanitizeUserPaths(draft.keysPath)
                              : undefined
                          }
                        >
                          {t.acnhOtpTitle}: {keySummaryLabel}
                        </span>
                      </div>
                      <button
                        type="button"
                        className="ghost-mini-btn"
                        onClick={() => setEditingWiiuKey(true)}
                      >
                        <span>{t.acnhOtpEditBtn}</span>
                      </button>
                    </div>
                  )}

                  {showStep2KeyEditor && renderWiiuKeyBox("wup")}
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
                    {effectiveFormat === "decrypted" ? (
                      <PackageOpen size={24} />
                    ) : (
                      <Hammer size={24} />
                    )}
                  </div>

                  <div className="acnh-step-sub">
                    {formatOutputLabel(effectiveFormat, t)}
                  </div>

                  {destinationPreview && (
                    <div
                      className="acnh-step-dest mono"
                      title={sanitizeUserPaths(destinationPreview)}
                    >
                      {sanitizeUserPaths(destinationPreview)}
                    </div>
                  )}

                  {estimatedBytes > 0 && (
                    <div className="acnh-step-meta">
                      <span className="mono muted">
                        {t.byoaEstimatedSize}:{" "}
                        {formatBytes(estimatedBytes, t)}
                      </span>
                    </div>
                  )}

                  <button
                    type="button"
                    className="primary-action-btn acnh-primary-btn acnh-step-btn"
                    onClick={() =>
                      onStartBuild(
                        game,
                        byoaInfo,
                        effectiveFormat,
                        effectiveTargetMode,
                      )
                    }
                    disabled={!canStartBuild}
                  >
                    <Hammer size={15} />
                    <span>
                      {effectiveTargetMode === "sd_auto" && selectedDrive
                        ? t.byoaBuildToSd
                        : t.byoaBuildToFolder}
                    </span>
                  </button>

                  <div className="acnh-step-sub">{t.byoaBuildRunningNote}</div>
                </div>
              )}
            </section>
          </div>

          {/* Cancelled notice */}
          {latestCompleted?.state === "cancelled" && (
            <div className="inline-alert is-warn">
              <AlertTriangle size={15} />
              <span>{t.acnhBuildCancelledTitle}</span>
            </div>
          )}

          {/* Classified Error Card + Sanitized Log */}
          {errorInfo && (
            <div className="acnh-error-box" role="alert" ref={errorBoxRef}>
              <div className="acnh-error-head">
                <AlertTriangle size={15} />
                <span className="acnh-error-title">
                  {t.acnhBuildErrorTitle}
                </span>
                {errorInfo.failedPhaseLabel && (
                  <span className="acnh-error-stage">
                    {t.acnhErrorStageLabel(errorInfo.failedPhaseLabel)}
                  </span>
                )}
                <button
                  type="button"
                  className="icon-mini-btn acnh-error-dismiss"
                  onClick={onDismissCompleted}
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
                  onClick={() =>
                    onStartBuild(
                      game,
                      byoaInfo,
                      effectiveFormat,
                      effectiveTargetMode,
                    )
                  }
                  disabled={!canStartBuild}
                >
                  <RotateCcw size={13} />
                  <span>{t.acnhErrorRetryBtn}</span>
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
              </div>

              <details className="acnh-error-details">
                <summary className="acnh-error-details-toggle">
                  {t.acnhErrorTechnicalDetails}
                </summary>
                <pre className="acnh-error-detail mono">
                  {errorInfo.sanitized}
                </pre>
              </details>
            </div>
          )}

          {/* Quiet collapsed power-user section for local .ppack / extra sources */}
          <details className="byoa-quiet-advanced">
            <summary className="byoa-quiet-advanced-summary">
              <Package size={12} />
              <span>{t.byoaAdvancedToggle}</span>
            </summary>
            <div className="byoa-quiet-advanced-body">
              <div className="byoa-adv-field">
                <div className="byoa-field-label">{t.byoaPatchPackLabel}</div>
                <div className="byoa-adv-row">
                  <button
                    type="button"
                    className="secondary-btn"
                    disabled={isBusyForThisGame}
                    onClick={() => void pickPatchPack()}
                  >
                    <Package size={13} />
                    <span>{t.byoaPickPatchPack}</span>
                  </button>
                  {draft.patchPackPath && (
                    <span
                      className="byoa-path-chip mono"
                      title={sanitizeUserPaths(draft.patchPackPath)}
                    >
                      <span>{baseName(draft.patchPackPath)}</span>
                      <button
                        type="button"
                        className="icon-mini-btn"
                        disabled={isBusyForThisGame}
                        aria-label={t.byoaClearInput}
                        onClick={() =>
                          onUpdateDraft((prev) => ({
                            ...prev,
                            patchPackPath: "",
                          }))
                        }
                      >
                        <X size={11} />
                      </button>
                    </span>
                  )}
                </div>
              </div>

              {game.id === "minecraft-wiiu" && (
                <div className="byoa-adv-field">
                  <div className="byoa-field-label">{t.byoaSecondaryLabel}</div>
                  <div className="byoa-adv-row">
                    <button
                      type="button"
                      className="secondary-btn"
                      disabled={isBusyForThisGame}
                      onClick={() => void pickSecondary(true)}
                    >
                      <FolderOpen size={13} />
                      <span>{t.byoaAddSecondaryFolder}</span>
                    </button>
                    <button
                      type="button"
                      className="secondary-btn"
                      disabled={isBusyForThisGame}
                      onClick={() => void pickSecondary(false)}
                    >
                      <FileArchive size={13} />
                      <span>{t.byoaAddSecondaryFile}</span>
                    </button>
                  </div>
                  {draft.extraInputs.length > 0 && (
                    <div className="byoa-chip-list">
                      {draft.extraInputs.map((ep) => (
                        <span
                          key={ep}
                          className="byoa-path-chip mono"
                          title={sanitizeUserPaths(ep)}
                        >
                          <span>{baseName(ep)}</span>
                          <button
                            type="button"
                            className="icon-mini-btn"
                            disabled={isBusyForThisGame}
                            aria-label={t.byoaClearInput}
                            onClick={() => {
                              const next = draft.extraInputs.filter(
                                (p) => p !== ep,
                              );
                              onUpdateDraft((prev) => ({
                                ...prev,
                                extraInputs: next,
                              }));
                              if (draft.inputPath) {
                                void runInspect(
                                  draft.inputPath,
                                  next,
                                  draft.commonKeyHex,
                                  draft.keysPath,
                                  draft.otpMode,
                                  {
                                    includeKeys: Boolean(
                                      draft.inputNeedsDecryption,
                                    ),
                                  },
                                );
                              }
                            }}
                          >
                            <X size={11} />
                          </button>
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>
          </details>
        </>
      )}
    </div>
  );

  if (isStandalone) {
    return <div className="acnh-standalone-container">{panelBody}</div>;
  }

  return (
    <div
      className="modal-backdrop acnh-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-labelledby="byoa-modal-title"
      onClick={onClose}
    >
      <div
        className={`modal-card acnh-modal-card ${themeClass}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="acnh-modal-header">
          <div className="acnh-modal-title-group">
            <div className="byoa-modal-thumb">
              {!coverBroken ? (
                <img src={coverUrl} alt={game.title} onError={onCoverError} />
              ) : (
                <Gamepad2 size={20} />
              )}
            </div>
            <div className="acnh-modal-heading-text">
              <h2 id="byoa-modal-title" className="modal-title">
                {game.title}
              </h2>
              <p className="acnh-modal-subtitle">{introSubtitle}</p>
            </div>
          </div>

          <button
            type="button"
            className="icon-mini-btn"
            onClick={onClose}
            aria-label={t.modalClose}
            title={
              isThisGameBuilding ? t.modalCloseKeepRunningHint : t.modalClose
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
