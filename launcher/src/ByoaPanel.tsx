import React, { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  FileArchive,
  FolderOpen,
  Hammer,
  KeyRound,
  Loader2,
  Package,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Upload,
  X,
} from "lucide-react";
import { formatBytes, type LauncherStrings } from "./i18n";
import type {
  ByoaBuildProgress,
  ByoaBuildRequest,
  ByoaBuildResult,
  ByoaGameInfo,
  ByoaInputInspection,
  ByoaInspectRequest,
  ByoaOutputFormat,
  DriveInfo,
  TargetMode,
} from "./types";

interface ByoaPanelProps {
  inTauri: boolean;
  t: LauncherStrings;
  targetMode: TargetMode;
  resolvedTargetPath: string;
  selectedDrive: DriveInfo | null;
  onBusyChange: (busy: boolean) => void;
  onBuildSuccess: (result: ByoaBuildResult) => void;
  onShowToast: (text: string, tone: "info" | "success" | "warning" | "error") => void;
  onOpenFolder: (path: string) => void;
}

const PREVIEW_GAMES: ByoaGameInfo[] = [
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
    legalSourceHint: "Your legal Wii U copy of Minecraft (Base + Update v688)",
    acceptedFormatsHint: ".wua, Loadiine folder, .zip, WUP",
    needsSecondaryInput: true,
    secondaryInputHint: "Optional Update v688 folder/ZIP (not needed for merged .wua)",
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
    legalSourceHint: "Your legal PC copy of Buckshot Roulette (Steam / itch.io)",
    acceptedFormatsHint: "Steam/itch.io folder, .pck, .exe, .app, .zip",
    needsSecondaryInput: false,
    secondaryInputHint: null,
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
    legalSourceHint: "Your legal PC copy of Slime Rancher v1.2.2 (Steam / GOG)",
    acceptedFormatsHint: "Game folder, SlimeRancher_Data, .zip, GOG .exe",
    needsSecondaryInput: false,
    secondaryInputHint: "Optional retail Wii U Unity 5.6.5p4 donor dump",
    defaultWuhbFilename: null,
    defaultWupFolderName: "SlimeRancher_WiiU_NoLog",
    defaultDecryptedFolderName: "SlimeRancher_WiiU_NoLog-Decrypted",
    legalBlockers: [
      "Requires proprietary Unity 5.6.5p4 Wii U runtime & Cafe SDK shaders (cannot be hosted by Parhelio).",
    ],
  },
];

function formatKindBadge(kind: string): string {
  switch (kind) {
    case "directory":
      return "Folder";
    case "zip":
      return ".zip";
    case "wua":
      return ".wua (Cemu)";
    case "wuhb":
      return ".wuhb";
    case "encrypted_wup":
      return "WUP";
    case "godot_pck":
      return "Godot .pck";
    case "inno_setup_exe":
      return "GOG InnoSetup .exe";
    case "windows_exe":
      return ".exe";
    case "mac_app_bundle":
      return "macOS .app";
    case "wud":
      return ".wud";
    case "wux":
      return ".wux";
    case "rpx":
      return ".rpx";
    default:
      return kind;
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

function byoaPhaseLabel(phase: string, t: LauncherStrings): string {
  switch (phase) {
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
      return t.byoaPhasePackingWuhb;
    case "packing_wup":
      return t.byoaPhasePackingWup;
    case "copying":
      return t.byoaPhaseCopying;
    case "verifying":
      return t.byoaPhaseVerifying;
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

function baseName(p: string): string {
  const clean = p.replace(/[\\/]+$/, "");
  const parts = clean.split(/[\\/]/);
  return parts[parts.length - 1] || p;
}

export default function ByoaPanel({
  inTauri,
  t,
  targetMode,
  resolvedTargetPath,
  selectedDrive,
  onBusyChange,
  onBuildSuccess,
  onShowToast,
  onOpenFolder,
}: ByoaPanelProps) {
  const [games, setGames] = useState<ByoaGameInfo[]>(PREVIEW_GAMES);
  const [preferredGameId, setPreferredGameId] = useState<string | null>(null);
  const [inputPath, setInputPath] = useState<string>("");
  const [extraInputs, setExtraInputs] = useState<string[]>([]);
  const [patchPackPath, setPatchPackPath] = useState<string>("");
  const [commonKeyHex, setCommonKeyHex] = useState<string>("");
  const [keysPath, setKeysPath] = useState<string>("");
  const [showAdvanced, setShowAdvanced] = useState<boolean>(false);

  const [isDragging, setIsDragging] = useState<boolean>(false);
  const [inspecting, setInspecting] = useState<boolean>(false);
  const [inspection, setInspection] = useState<ByoaInputInspection | null>(null);
  const [inspectError, setInspectError] = useState<string | null>(null);
  const [selectedOutput, setSelectedOutput] = useState<ByoaOutputFormat>("wuhb");

  const [isBuilding, setIsBuilding] = useState<boolean>(false);
  const [buildProgress, setBuildProgress] = useState<ByoaBuildProgress | null>(null);
  const [lastResult, setLastResult] = useState<ByoaBuildResult | null>(null);

  useEffect(() => {
    onBusyChange(isBuilding);
  }, [isBuilding, onBusyChange]);

  // Load registered BYOA games from Rust backend (dynamically includes ACNH if registered!)
  useEffect(() => {
    if (!inTauri) return;
    invoke<ByoaGameInfo[]>("byoa_list_games")
      .then((list) => {
        if (Array.isArray(list) && list.length > 0) {
          setGames(list);
        }
      })
      .catch((err) => console.warn("byoa_list_games failed:", err));
  }, [inTauri]);

  // Listen to live BYOA build progress events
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
      .catch((err) => console.error("byoa-progress listener failed:", err));

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [inTauri]);

  const runInspect = useCallback(
    async (
      primary: string,
      extras: string[],
      prefGame: string | null,
      ckHex: string,
      kPath: string,
    ) => {
      if (!primary.trim()) return;
      if (!inTauri) {
        onShowToast(t.byoaDesktopOnly, "info");
        return;
      }
      setInspecting(true);
      setInspectError(null);
      setLastResult(null);
      try {
        const request: ByoaInspectRequest = {
          inputPath: primary,
          extraInputPaths: extras,
          preferredGameId: prefGame,
          wiiuCommonKeyHex: ckHex.trim() || null,
          keysPath: kPath.trim() || null,
        };
        const res = await invoke<ByoaInputInspection>("byoa_inspect_input", { request });
        setInspection(res);
        if (res.supportedOutputs.length > 0) {
          setSelectedOutput((prev) =>
            res.supportedOutputs.includes(prev) ? prev : res.supportedOutputs[0],
          );
        }
        if (
          res.status === "needs_extra_input" ||
          res.status === "needs_common_key"
        ) {
          setShowAdvanced(true);
        }
      } catch (err) {
        setInspection(null);
        setInspectError(String(err));
      } finally {
        setInspecting(false);
      }
    },
    [inTauri, onShowToast, t.byoaDesktopOnly],
  );

  // Native Tauri v2 OS drag-and-drop listener
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: UnlistenFn | null = null;
    let active = true;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active || isBuilding) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDragging(true);
        } else if (payload.type === "leave") {
          setIsDragging(false);
        } else if (payload.type === "drop") {
          setIsDragging(false);
          const paths = payload.paths ?? [];
          if (paths.length === 0) return;
          const [first, ...rest] = paths;
          setInputPath(first);
          const nextExtras = rest.length > 0 ? rest : extraInputs;
          if (rest.length > 0) setExtraInputs(rest);
          void runInspect(first, nextExtras, preferredGameId, commonKeyHex, keysPath);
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
  }, [inTauri, isBuilding, extraInputs, preferredGameId, commonKeyHex, keysPath, runInspect]);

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
          title: directory ? t.byoaPickFolder : t.byoaPickFile,
        });
        if (typeof picked === "string" && picked.trim()) {
          setInputPath(picked);
          void runInspect(picked, extraInputs, preferredGameId, commonKeyHex, keysPath);
        }
      } catch (err) {
        onShowToast(String(err), "error");
      }
    },
    [inTauri, onShowToast, t, extraInputs, preferredGameId, commonKeyHex, keysPath, runInspect],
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
          title: directory ? t.byoaAddSecondaryFolder : t.byoaAddSecondaryFile,
        });
        if (typeof picked === "string" && picked.trim()) {
          const next = [...extraInputs.filter((p) => p !== picked), picked];
          setExtraInputs(next);
          if (inputPath) {
            void runInspect(inputPath, next, preferredGameId, commonKeyHex, keysPath);
          }
        }
      } catch (err) {
        onShowToast(String(err), "error");
      }
    },
    [inTauri, onShowToast, t, extraInputs, inputPath, preferredGameId, commonKeyHex, keysPath, runInspect],
  );

  const pickPatchPack = useCallback(async () => {
    if (!inTauri) return;
    try {
      const picked = await openDialog({
        directory: false,
        multiple: false,
        title: t.byoaPickPatchPack,
        filters: [{ name: "Parhelio Patch Pack", extensions: ["ppack", "zip"] }],
      });
      if (typeof picked === "string" && picked.trim()) {
        setPatchPackPath(picked);
      }
    } catch (err) {
      onShowToast(String(err), "error");
    }
  }, [inTauri, onShowToast, t.byoaPickPatchPack]);

  const pickKeysFile = useCallback(async () => {
    if (!inTauri) return;
    try {
      const picked = await openDialog({
        directory: false,
        multiple: false,
        title: t.byoaPickKeysFile,
        filters: [{ name: "Wii U Keys", extensions: ["txt", "bin"] }],
      });
      if (typeof picked === "string" && picked.trim()) {
        setKeysPath(picked);
        if (inputPath) {
          void runInspect(inputPath, extraInputs, preferredGameId, commonKeyHex, picked);
        }
      }
    } catch (err) {
      onShowToast(String(err), "error");
    }
  }, [inTauri, onShowToast, t.byoaPickKeysFile, inputPath, extraInputs, preferredGameId, commonKeyHex, runInspect]);

  const handleClear = useCallback(() => {
    if (isBuilding) return;
    setInputPath("");
    setExtraInputs([]);
    setInspection(null);
    setInspectError(null);
    setLastResult(null);
    setBuildProgress(null);
  }, [isBuilding]);

  // Synchronize output format when user selects Decrypt mode in the target sidebar
  const effectiveFormat: ByoaOutputFormat = useMemo(() => {
    if (targetMode === "decrypt") return "decrypted";
    return selectedOutput;
  }, [targetMode, selectedOutput]);

  const hasTarget = resolvedTargetPath.trim().length > 0;
  const canBuild =
    inTauri &&
    !isBuilding &&
    !inspecting &&
    hasTarget &&
    Boolean(inspection) &&
    inspection?.status === "ready" &&
    inspection.buildAvailable &&
    Boolean(inspection.matchedGameId);

  const handleBuild = useCallback(async () => {
    if (!canBuild || !inspection?.matchedGameId) return;

    setIsBuilding(true);
    setLastResult(null);
    setBuildProgress({
      gameId: inspection.matchedGameId,
      phase: "inspecting",
      percent: 1,
      currentStep: 1,
      totalSteps: 4,
      bytesDone: 0,
      bytesTotal: inspection.estimatedOutputBytes ?? 0,
      currentFile: baseName(inputPath),
      message: t.byoaPhaseInspecting,
    });

    const request: ByoaBuildRequest = {
      gameId: inspection.matchedGameId,
      inputPath,
      extraInputPaths: extraInputs,
      outputFormat: effectiveFormat,
      targetMode,
      targetPath: resolvedTargetPath,
      patchPackPath: patchPackPath.trim() || null,
      wiiuCommonKeyHex: commonKeyHex.trim() || null,
      keysPath: keysPath.trim() || null,
    };

    try {
      const result = await invoke<ByoaBuildResult>("byoa_build_and_install", { request });
      setLastResult(result);
      onShowToast(t.byoaBuildSuccessToast, "success");
      onBuildSuccess(result);
    } catch (err) {
      const msg = String(err);
      if (msg.toLowerCase().includes("cancel")) {
        onShowToast(t.byoaBuildCancelledToast, "warning");
      } else {
        onShowToast(`${t.byoaBuildErrorToast}: ${msg}`, "error");
      }
    } finally {
      setIsBuilding(false);
    }
  }, [
    canBuild,
    inspection,
    inputPath,
    extraInputs,
    effectiveFormat,
    targetMode,
    resolvedTargetPath,
    patchPackPath,
    commonKeyHex,
    keysPath,
    t,
    onShowToast,
    onBuildSuccess,
  ]);

  const handleCancelBuild = useCallback(async () => {
    if (!inTauri || !isBuilding) return;
    try {
      await invoke("byoa_cancel");
    } catch (err) {
      console.error("byoa_cancel failed:", err);
    }
  }, [inTauri, isBuilding]);

  const statusInfo = inspection ? statusMeta(inspection.status, t) : null;

  return (
    <div className="byoa-scroll">
      <div className="byoa-intro">
        <p className="byoa-subtitle">{t.byoaSubtitle}</p>
      </div>

      {/* Universal Drag & Drop Zone */}
      <div
        className={`byoa-dropzone ${isDragging ? "is-dragging" : ""} ${inputPath ? "has-input" : ""}`}
        onDragOver={(e) => {
          e.preventDefault();
          if (!isBuilding) setIsDragging(true);
        }}
        onDragLeave={() => setIsDragging(false)}
        onDrop={(e) => {
          e.preventDefault();
          setIsDragging(false);
        }}
      >
        <div className="byoa-drop-icon">
          {inspecting ? <Loader2 size={22} className="spin" /> : <Upload size={22} />}
        </div>

        <div className="byoa-drop-copy">
          <div className="byoa-drop-title">
            {inspecting
              ? t.byoaInspecting
              : inputPath
                ? baseName(inputPath)
                : t.byoaDropTitle}
          </div>
          <div className="byoa-drop-sub mono" title={inputPath || undefined}>
            {inputPath || t.byoaDropSub}
          </div>
        </div>

        <div className="byoa-drop-actions">
          <button
            type="button"
            className="secondary-btn"
            disabled={isBuilding || inspecting}
            onClick={() => void pickPrimary(false)}
          >
            <FileArchive size={14} />
            <span>{t.byoaPickFile}</span>
          </button>
          <button
            type="button"
            className="secondary-btn"
            disabled={isBuilding || inspecting}
            onClick={() => void pickPrimary(true)}
          >
            <FolderOpen size={14} />
            <span>{t.byoaPickFolder}</span>
          </button>
          {inputPath && !isBuilding && (
            <button
              type="button"
              className="ghost-mini-btn"
              onClick={handleClear}
            >
              <X size={13} />
              <span>{t.byoaClearInput}</span>
            </button>
          )}
        </div>
      </div>

      {/* Inspection Error */}
      {inspectError && (
        <div className="inline-alert is-error">
          <AlertTriangle size={15} />
          <span>{inspectError}</span>
        </div>
      )}

      {/* Instant Verification & Diagnostic Card */}
      {inspection && statusInfo && (
        <section className={`byoa-inspect-card is-${statusInfo.tone}`}>
          <div className="byoa-inspect-top">
            <div className="byoa-inspect-title-row">
              <span className={`byoa-status-badge is-${statusInfo.tone}`}>
                {statusInfo.tone === "ok" && <CheckCircle2 size={13} />}
                {statusInfo.tone === "warn" && <AlertTriangle size={13} />}
                {statusInfo.tone === "blocked" && <ShieldAlert size={13} />}
                {statusInfo.tone === "err" && <AlertTriangle size={13} />}
                <span>{statusInfo.label}</span>
              </span>

              <span className="byoa-kind-chip mono">
                {formatKindBadge(inspection.inputKind)}
              </span>

              {inspection.detectedVersion && (
                <span className="byoa-meta-chip mono">{inspection.detectedVersion}</span>
              )}
              {inspection.detectedRegion && (
                <span className="byoa-meta-chip mono">{inspection.detectedRegion}</span>
              )}
            </div>

            {inspection.matchedGameTitle && (
              <h2 className="byoa-matched-title">{inspection.matchedGameTitle}</h2>
            )}
          </div>

          <p className="byoa-inspect-message">{inspection.message}</p>

          {inspection.fixHint && (
            <div className="byoa-fix-hint">
              <AlertTriangle size={13} />
              <span>{inspection.fixHint}</span>
            </div>
          )}

          {inspection.verifiedSha256 && (
            <div className="byoa-sha-row mono">
              <ShieldCheck size={13} />
              <span>SHA-256: {inspection.verifiedSha256}</span>
            </div>
          )}

          {inspection.warnings.length > 0 && (
            <ul className="byoa-warning-list">
              {inspection.warnings.map((w, idx) => (
                <li key={idx}>{w}</li>
              ))}
            </ul>
          )}

          {inspection.legalBlockers.length > 0 && (
            <div className="byoa-blockers-box">
              <div className="byoa-blockers-heading">
                <ShieldAlert size={14} />
                <span>{t.byoaBlockersHeading}</span>
              </div>
              <ul>
                {inspection.legalBlockers.map((b, idx) => (
                  <li key={idx}>{b}</li>
                ))}
              </ul>
            </div>
          )}

          {/* Output Format Picker & Build Controls (when ready) */}
          {inspection.status === "ready" && inspection.buildAvailable && (
            <div className="byoa-build-controls">
              <div className="byoa-format-row">
                <span className="byoa-field-label">{t.byoaOutputFormat}</span>
                <div className="format-switcher" role="group">
                  {inspection.supportedOutputs.map((fmt) => {
                    const active = effectiveFormat === fmt;
                    return (
                      <button
                        key={fmt}
                        type="button"
                        aria-pressed={active}
                        disabled={isBuilding || (targetMode === "decrypt" && fmt !== "decrypted")}
                        className={`fmt-btn ${active ? "is-active" : ""}`}
                        onClick={() => setSelectedOutput(fmt)}
                      >
                        <span>{formatOutputLabel(fmt, t)}</span>
                      </button>
                    );
                  })}
                </div>
                {inspection.estimatedOutputBytes != null &&
                  inspection.estimatedOutputBytes > 0 && (
                    <span className="byoa-est-size mono">
                      {t.byoaEstimatedSize}: {formatBytes(inspection.estimatedOutputBytes, t)}
                    </span>
                  )}
              </div>

              {!hasTarget && (
                <div className="inline-alert is-warn">
                  <AlertTriangle size={14} />
                  <span>{t.byoaSelectTargetHint}</span>
                </div>
              )}

              {/* Live Build Progress */}
              {isBuilding && buildProgress && (
                <div className="transfer-box is-extracting">
                  <div className="transfer-top">
                    <span className="phase-pill is-extracting">
                      <Loader2 size={11} className="spin" />
                      <span>{byoaPhaseLabel(buildProgress.phase, t)}</span>
                    </span>
                    <span className="transfer-pct mono">
                      {Math.round(buildProgress.percent)}%
                    </span>
                  </div>
                  <div className="progress-track">
                    <div
                      className="progress-fill is-extracting"
                      style={{ width: `${Math.min(100, Math.round(buildProgress.percent))}%` }}
                    />
                  </div>
                  <div className="transfer-file-line">
                    <span className="mono truncate" title={buildProgress.currentFile || buildProgress.message}>
                      {buildProgress.currentFile || buildProgress.message}
                    </span>
                    {buildProgress.bytesTotal > 0 && (
                      <span className="mono muted nowrap">
                        {formatBytes(buildProgress.bytesDone, t)} /{" "}
                        {formatBytes(buildProgress.bytesTotal, t)}
                      </span>
                    )}
                  </div>
                </div>
              )}

              {/* Last Completed Build Summary */}
              {!isBuilding && lastResult && (
                <div className="byoa-result-banner">
                  <CheckCircle2 size={16} />
                  <div className="byoa-result-body">
                    <div className="byoa-result-summary">{lastResult.summary}</div>
                    <div className="byoa-result-path mono">{lastResult.destinationPath}</div>
                  </div>
                  <button
                    type="button"
                    className="secondary-btn"
                    onClick={() => onOpenFolder(lastResult.destinationPath)}
                  >
                    <FolderOpen size={13} />
                    <span>{t.openFolder}</span>
                  </button>
                </div>
              )}

              {/* Primary Build / Cancel CTA */}
              {isBuilding ? (
                <button
                  type="button"
                  className="primary-action-btn is-danger"
                  onClick={() => void handleCancelBuild()}
                >
                  <X size={16} />
                  <span>{t.byoaCancelBuild}</span>
                </button>
              ) : (
                <button
                  type="button"
                  className="primary-action-btn"
                  disabled={!canBuild}
                  onClick={() => void handleBuild()}
                >
                  <Hammer size={16} />
                  <span>
                    {targetMode === "sd_auto" && selectedDrive
                      ? t.byoaBuildToSd
                      : t.byoaBuildToFolder}
                  </span>
                </button>
              )}
            </div>
          )}
        </section>
      )}

      {/* Collapsible Advanced Inputs & Keys */}
      <div className="byoa-advanced">
        <button
          type="button"
          className="byoa-advanced-toggle"
          onClick={() => setShowAdvanced((v) => !v)}
        >
          <span className="byoa-advanced-label">
            <KeyRound size={13} />
            <span>{t.byoaAdvancedToggle}</span>
          </span>
          {showAdvanced ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
        </button>

        {showAdvanced && (
          <div className="byoa-advanced-body">
            {/* Secondary inputs (e.g. Minecraft Update v688 or optional RPX/donor) */}
            <div className="byoa-adv-field">
              <div className="byoa-field-label">{t.byoaSecondaryLabel}</div>
              <div className="byoa-adv-row">
                <button
                  type="button"
                  className="secondary-btn"
                  disabled={isBuilding}
                  onClick={() => void pickSecondary(false)}
                >
                  <FileArchive size={13} />
                  <span>{t.byoaAddSecondaryFile}</span>
                </button>
                <button
                  type="button"
                  className="secondary-btn"
                  disabled={isBuilding}
                  onClick={() => void pickSecondary(true)}
                >
                  <FolderOpen size={13} />
                  <span>{t.byoaAddSecondaryFolder}</span>
                </button>
              </div>
              {extraInputs.length > 0 && (
                <div className="byoa-chip-list">
                  {extraInputs.map((ep) => (
                    <span key={ep} className="byoa-path-chip mono" title={ep}>
                      <span>{baseName(ep)}</span>
                      <button
                        type="button"
                        className="icon-mini-btn"
                        disabled={isBuilding}
                        onClick={() => {
                          const next = extraInputs.filter((p) => p !== ep);
                          setExtraInputs(next);
                          if (inputPath) {
                            void runInspect(inputPath, next, preferredGameId, commonKeyHex, keysPath);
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

            {/* Optional Local .ppack Override */}
            <div className="byoa-adv-field">
              <div className="byoa-field-label">{t.byoaPatchPackLabel}</div>
              <div className="byoa-adv-row">
                <button
                  type="button"
                  className="secondary-btn"
                  disabled={isBuilding}
                  onClick={() => void pickPatchPack()}
                >
                  <Package size={13} />
                  <span>{t.byoaPickPatchPack}</span>
                </button>
                {patchPackPath && (
                  <span className="byoa-path-chip mono" title={patchPackPath}>
                    <span>{baseName(patchPackPath)}</span>
                    <button
                      type="button"
                      className="icon-mini-btn"
                      onClick={() => setPatchPackPath("")}
                    >
                      <X size={11} />
                    </button>
                  </span>
                )}
              </div>
            </div>

            {/* Optional User-Supplied Wii U Common Key or keys.txt/otp.bin */}
            <div className="byoa-adv-field">
              <div className="byoa-field-label">{t.byoaCommonKeyLabel}</div>
              <div className="byoa-adv-row">
                <input
                  type="password"
                  className="byoa-key-input mono"
                  value={commonKeyHex}
                  disabled={isBuilding}
                  onChange={(e) => setCommonKeyHex(e.target.value)}
                  placeholder={t.byoaCommonKeyPlaceholder}
                  autoComplete="off"
                />
                <button
                  type="button"
                  className="secondary-btn"
                  disabled={isBuilding}
                  onClick={() => void pickKeysFile()}
                >
                  <KeyRound size={13} />
                  <span>{t.byoaPickKeysFile}</span>
                </button>
                {inputPath && (
                  <button
                    type="button"
                    className="secondary-btn"
                    disabled={isBuilding || inspecting}
                    onClick={() =>
                      void runInspect(inputPath, extraInputs, preferredGameId, commonKeyHex, keysPath)
                    }
                  >
                    <RefreshCw size={13} />
                    <span>{t.byoaReinspect}</span>
                  </button>
                )}
              </div>
              {keysPath && (
                <div className="byoa-chip-list">
                  <span className="byoa-path-chip mono" title={keysPath}>
                    <span>{baseName(keysPath)}</span>
                    <button
                      type="button"
                      className="icon-mini-btn"
                      onClick={() => setKeysPath("")}
                    >
                      <X size={11} />
                    </button>
                  </span>
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      {/* Supported BYOA Games Strip */}
      <div className="byoa-games-section">
        <div className="byoa-section-title">{t.byoaSupportedGames}</div>
        <div className="byoa-games-grid">
          {games.map((g) => {
            const selected = preferredGameId === g.id || inspection?.matchedGameId === g.id;
            return (
              <button
                key={g.id}
                type="button"
                className={`byoa-game-tile ${selected ? "is-selected" : ""}`}
                style={{ "--game-accent": g.accentHex } as React.CSSProperties}
                onClick={() => {
                  const next = preferredGameId === g.id ? null : g.id;
                  setPreferredGameId(next);
                  if (inputPath) {
                    void runInspect(inputPath, extraInputs, next, commonKeyHex, keysPath);
                  }
                }}
              >
                <div className="byoa-tile-head">
                  <span className="byoa-tile-dot" />
                  <strong className="byoa-tile-title truncate">{g.title}</strong>
                  <span
                    className={`byoa-tile-badge ${g.buildAvailable ? "is-ready" : "is-blocked"}`}
                  >
                    {g.buildAvailable ? t.byoaBadgeReady : t.byoaBadgeBlocked}
                  </span>
                </div>
                <div className="byoa-tile-hint">{g.legalSourceHint}</div>
                <div className="byoa-tile-formats mono">{g.acceptedFormatsHint}</div>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
