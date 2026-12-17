import React, { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Coffee,
  ExternalLink,
  FileArchive,
  Folder,
  FolderOpen,
  Gamepad2,
  HardDrive,
  KeyRound,
  Loader2,
  Package,
  RefreshCw,
  Unplug,
  Upload,
  X,
} from "lucide-react";
import type { SupportLink } from "../../shared/SupportLinks";
import { formatBytes, type LauncherStrings } from "./i18n";
import type {
  ActiveByoaBuild,
  ByoaBuildProgress,
  ByoaGameDraft,
  ByoaGameInfo,
  ByoaHistoryItem,
  ByoaInputInspection,
  ByoaInspectRequest,
  ByoaOutputFormat,
  DriveInfo,
  GameEntry,
  TargetMode,
} from "./types";

export interface ByoaModalProps {
  game: GameEntry;
  byoaInfo: ByoaGameInfo | null;
  coverUrl: string;
  coverBroken: boolean;
  onCoverError: () => void;
  inTauri: boolean;
  t: LauncherStrings;
  targetMode: TargetMode;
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
  onStartBuild: (
    game: GameEntry,
    byoaInfo: ByoaGameInfo,
    format: ByoaOutputFormat,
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

export function byoaPhaseLabel(phase: string, t: LauncherStrings): string {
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

export default function ByoaModal({
  game,
  byoaInfo,
  coverUrl,
  coverBroken,
  onCoverError,
  inTauri,
  t,
  targetMode,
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
  onStartBuild,
  onCancelBuild,
  onClose,
  onOpenFolder,
  onEjectDrive,
  onOpenExternalUrl,
  onShowToast,
}: ByoaModalProps) {
  const [isDragging, setIsDragging] = useState(false);
  const [inspecting, setInspecting] = useState(false);
  const [showAdvanced, setShowAdvanced] = useState(false);

  const isThisGameBuilding = activeBuild?.gameId === game.id;
  const isOtherGameBuilding = Boolean(activeBuild && activeBuild.gameId !== game.id);
  const isBusyForThisGame = isThisGameBuilding || inspecting;

  // Close modal on Escape WITHOUT cancelling active build!
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const runInspect = useCallback(
    async (
      primary: string,
      extras: string[],
      ckHex: string,
      kPath: string,
    ) => {
      if (!primary.trim()) return;
      if (!inTauri) {
        onShowToast(t.byoaDesktopOnly, "info");
        return;
      }
      setInspecting(true);
      onDismissCompleted();
      onUpdateDraft((prev) => ({ ...prev, inspectError: null }));
      try {
        const request: ByoaInspectRequest = {
          inputPath: primary,
          extraInputPaths: extras,
          preferredGameId: game.id,
          wiiuCommonKeyHex: ckHex.trim() || null,
          keysPath: kPath.trim() || null,
        };
        const res = await invoke<ByoaInputInspection>("byoa_inspect_input", {
          request,
        });
        onUpdateDraft((prev) => {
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
          };
        });
      } catch (err) {
        onUpdateDraft((prev) => ({
          ...prev,
          inspection: null,
          inspectError: String(err),
        }));
      } finally {
        setInspecting(false);
      }
    },
    [inTauri, game.id, onShowToast, onDismissCompleted, onUpdateDraft, t.byoaDesktopOnly],
  );

  // Native Tauri v2 OS Drag & Drop while this modal is open
  useEffect(() => {
    if (!inTauri || !byoaInfo) return;
    let unlisten: (() => void) | null = null;
    let active = true;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active || isThisGameBuilding) return;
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
          const nextExtras = rest.length > 0 ? rest : draft.extraInputs;
          onUpdateDraft((prev) => ({
            ...prev,
            inputPath: first,
            extraInputs: rest.length > 0 ? rest : prev.extraInputs,
          }));
          void runInspect(first, nextExtras, draft.commonKeyHex, draft.keysPath);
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
  }, [
    inTauri,
    byoaInfo,
    isThisGameBuilding,
    draft.extraInputs,
    draft.commonKeyHex,
    draft.keysPath,
    onUpdateDraft,
    runInspect,
  ]);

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
          onUpdateDraft((prev) => ({ ...prev, inputPath: picked }));
          void runInspect(
            picked,
            draft.extraInputs,
            draft.commonKeyHex,
            draft.keysPath,
          );
        }
      } catch (err) {
        onShowToast(String(err), "error");
      }
    },
    [
      inTauri,
      onShowToast,
      t,
      draft.extraInputs,
      draft.commonKeyHex,
      draft.keysPath,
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
          title: directory ? t.byoaAddSecondaryFolder : t.byoaAddSecondaryFile,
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
            );
          }
        }
      } catch (err) {
        onShowToast(String(err), "error");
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
        title: t.byoaPickPatchPack,
        filters: [{ name: "Parhelio Patch Pack", extensions: ["ppack", "zip"] }],
      });
      if (typeof picked === "string" && picked.trim()) {
        onUpdateDraft((prev) => ({ ...prev, patchPackPath: picked }));
      }
    } catch (err) {
      onShowToast(String(err), "error");
    }
  }, [inTauri, onShowToast, t.byoaPickPatchPack, onUpdateDraft]);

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
        onUpdateDraft((prev) => ({ ...prev, keysPath: picked }));
        if (draft.inputPath) {
          void runInspect(
            draft.inputPath,
            draft.extraInputs,
            draft.commonKeyHex,
            picked,
          );
        }
      }
    } catch (err) {
      onShowToast(String(err), "error");
    }
  }, [
    inTauri,
    onShowToast,
    t.byoaPickKeysFile,
    draft.inputPath,
    draft.extraInputs,
    draft.commonKeyHex,
    onUpdateDraft,
    runInspect,
  ]);

  const handleClearDraft = useCallback(() => {
    if (isThisGameBuilding) return;
    onDismissCompleted();
    onUpdateDraft((prev) => ({
      ...prev,
      inputPath: "",
      extraInputs: [],
      inspection: null,
      inspectError: null,
    }));
  }, [isThisGameBuilding, onDismissCompleted, onUpdateDraft]);

  const guide = t.byoaGameGuides[game.id] ?? null;
  const inspection = draft.inspection;
  const statusInfo = inspection ? statusMeta(inspection.status, t) : null;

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

  const hasTarget = resolvedTargetPath.trim().length > 0;
  const canStartBuild =
    inTauri &&
    Boolean(byoaInfo) &&
    !isThisGameBuilding &&
    !isOtherGameBuilding &&
    !inspecting &&
    hasTarget &&
    Boolean(inspection) &&
    inspection?.status === "ready" &&
    inspection.buildAvailable;

  const progressPct =
    isThisGameBuilding && buildProgress
      ? Math.min(100, Math.max(0, Math.round(buildProgress.percent)))
      : 0;

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-labelledby="byoa-modal-title"
      onClick={onClose}
    >
      <div
        className="byoa-modal-card"
        style={{ "--game-accent": game.accentHex } as React.CSSProperties}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Sticky Modal Header */}
        <div className="byoa-modal-header">
          <div className="byoa-modal-game-id">
            <div className="byoa-modal-thumb">
              {!coverBroken ? (
                <img
                  src={coverUrl}
                  alt={game.title}
                  onError={onCoverError}
                />
              ) : (
                <Gamepad2 size={20} />
              )}
            </div>
            <div className="byoa-modal-heading-text">
              <div className="byoa-modal-title-row">
                <h2 id="byoa-modal-title" className="byoa-modal-title">
                  {game.title}
                </h2>
              </div>
            </div>
          </div>

          <button
            type="button"
            className="icon-mini-btn"
            onClick={onClose}
            title={
              isThisGameBuilding ? t.modalCloseKeepRunningHint : t.modalClose
            }
            aria-label={t.modalClose}
          >
            <X size={16} />
          </button>
        </div>

        {/* Scrollable Modal Body */}
        <div className="byoa-modal-body">
          {/* Game-Specific Guide & Legal Copy Requirements */}
          <section className="byoa-guide-box">
            <div className="byoa-guide-row">
              <span className="byoa-guide-key">{t.modalLegalRequirementLabel}</span>
              <span className="byoa-guide-val">
                {guide?.requiredCopy ?? byoaInfo?.legalSourceHint ?? game.subtitle}
              </span>
            </div>
            {guide?.versions && (
              <div className="byoa-guide-row">
                <span className="byoa-guide-key">{t.modalVersionsLabel}</span>
                <span className="byoa-guide-val">{guide.versions}</span>
              </div>
            )}
            <div className="byoa-guide-row">
              <span className="byoa-guide-key">{t.modalFormatsLabel}</span>
              <span className="byoa-guide-val mono">
                {guide?.formats ?? byoaInfo?.acceptedFormatsHint ?? "—"}
              </span>
            </div>
            {guide?.notes && <p className="byoa-guide-notes">{guide.notes}</p>}
          </section>

          {/* CASE A: Game has no registered BYOA builder yet (e.g. ACNH before external registration) */}
          {!byoaInfo ? (
            <section className="byoa-coming-soon-box">
              <h3>{t.modalComingSoonTitle}</h3>
              <p>{guide?.notes ?? game.summary}</p>
            </section>
          ) : isThisGameBuilding && buildProgress ? (
            /* CASE B: Live Active Build Progress View inside Modal */
            <section className="byoa-live-view">
              <div className="byoa-live-top">
                <span className="byoa-live-phase-text">
                  {byoaPhaseLabel(buildProgress.phase, t)}
                </span>
                <span className="byoa-live-pct mono">{progressPct}%</span>
              </div>

              <div className="progress-track byoa-live-track">
                <div
                  className="progress-fill is-extracting"
                  style={{ width: `${progressPct}%` }}
                />
              </div>

              <div className="byoa-live-meta">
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

              {buildProgress.message &&
                buildProgress.message !== buildProgress.currentFile && (
                  <div className="byoa-live-submsg">{buildProgress.message}</div>
                )}

              <div className="byoa-live-target mono">
                <HardDrive size={13} />
                <span className="truncate" title={activeBuild?.targetPath}>
                  {activeBuild?.targetPath}
                </span>
              </div>
            </section>
          ) : latestCompleted && latestCompleted.state === "done" ? (
            /* CASE C: Build Succeeded Inline View */
            <section className="byoa-done-view">
              <div className="byoa-done-banner">
                <span className="modal-check-icon">
                  <CheckCircle2 size={20} />
                </span>
                <div>
                  <div className="byoa-done-title">{t.byoaBuildSuccessToast}</div>
                  {latestCompleted.elapsedMs != null && (
                    <div className="byoa-done-sub">
                      {t.modalElapsedSec(
                        (latestCompleted.elapsedMs / 1000).toFixed(1),
                      )}
                    </div>
                  )}
                </div>
              </div>

              {latestCompleted.destinationPath && (
                <div
                  className="modal-path mono"
                  title={latestCompleted.destinationPath}
                >
                  {latestCompleted.destinationPath}
                </div>
              )}

              <div className="modal-actions-row">
                {latestCompleted.destinationPath && (
                  <button
                    type="button"
                    className="secondary-btn"
                    onClick={() =>
                      onOpenFolder(latestCompleted.destinationPath!)
                    }
                  >
                    <FolderOpen size={14} />
                    <span>{t.openFolder}</span>
                  </button>
                )}
                {targetMode === "sd_auto" && selectedDrive?.isRemovable && (
                  <button
                    type="button"
                    className="secondary-btn is-emerald"
                    disabled={ejectingDrive}
                    onClick={() => onEjectDrive(selectedDrive)}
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
                  <span>{t.modalBuildAgain}</span>
                </button>
              </div>

              {donations.length > 0 && (
                <>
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
                </>
              )}
            </section>
          ) : (
            /* CASE D: Interactive Dropzone + Auto-Inspection + Format/Target + Advanced */
            <>
              {isOtherGameBuilding && (
                <div className="inline-alert is-warn">
                  <AlertTriangle size={14} />
                  <span>{t.activityOtherBuildBusy}</span>
                </div>
              )}

              {/* Universal Drag & Drop Zone */}
              <div
                className={`byoa-dropzone ${isDragging ? "is-dragging" : ""} ${draft.inputPath ? "has-input" : ""}`}
                onDragOver={(e) => {
                  e.preventDefault();
                  if (!isBusyForThisGame) setIsDragging(true);
                }}
                onDragLeave={() => setIsDragging(false)}
                onDrop={(e) => {
                  e.preventDefault();
                  setIsDragging(false);
                }}
              >
                <div className="byoa-drop-icon">
                  {inspecting ? (
                    <Loader2 size={20} className="spin" />
                  ) : (
                    <Upload size={20} />
                  )}
                </div>

                <div className="byoa-drop-copy">
                  <div className="byoa-drop-title">
                    {inspecting
                      ? t.byoaInspecting
                      : draft.inputPath
                        ? baseName(draft.inputPath)
                        : t.byoaDropTitle}
                  </div>
                  <div
                    className="byoa-drop-sub mono"
                    title={draft.inputPath || undefined}
                  >
                    {draft.inputPath || t.byoaDropSub}
                  </div>
                </div>

                <div className="byoa-drop-actions">
                  <button
                    type="button"
                    className="secondary-btn"
                    disabled={isBusyForThisGame}
                    onClick={() => void pickPrimary(false)}
                  >
                    <FileArchive size={14} />
                    <span>{t.byoaPickFile}</span>
                  </button>
                  <button
                    type="button"
                    className="secondary-btn"
                    disabled={isBusyForThisGame}
                    onClick={() => void pickPrimary(true)}
                  >
                    <FolderOpen size={14} />
                    <span>{t.byoaPickFolder}</span>
                  </button>
                  {draft.inputPath && !isBusyForThisGame && (
                    <button
                      type="button"
                      className="ghost-mini-btn"
                      onClick={handleClearDraft}
                    >
                      <X size={13} />
                      <span>{t.byoaClearInput}</span>
                    </button>
                  )}
                </div>
              </div>

              {draft.inspectError && (
                <div className="inline-alert is-error">
                  <AlertTriangle size={14} />
                  <span>{draft.inspectError}</span>
                </div>
              )}

              {/* Instant Verification & Contextual Action Card */}
              {inspection && statusInfo && (
                <section className={`byoa-inspect-card is-${statusInfo.tone}`}>
                  <div className="byoa-inspect-title-row">
                    <span className={`byoa-status-text is-${statusInfo.tone}`}>
                      {statusInfo.label}
                    </span>
                  </div>

                  <p className="byoa-inspect-message">{inspection.message}</p>

                  {inspection.fixHint && (
                    <div className="byoa-fix-hint">
                      <span>{inspection.fixHint}</span>
                    </div>
                  )}

                  {/* Auto-revealed Secondary Input Picker when needs_extra_input (e.g. Minecraft Update v688) */}
                  {inspection.status === "needs_extra_input" && (
                    <div className="byoa-inline-prompt">
                      <div className="byoa-field-label">
                        {byoaInfo.secondaryInputHint || t.byoaSecondaryLabel}
                      </div>
                      <div className="byoa-adv-row">
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() => void pickSecondary(false)}
                        >
                          <FileArchive size={13} />
                          <span>{t.byoaAddSecondaryFile}</span>
                        </button>
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() => void pickSecondary(true)}
                        >
                          <FolderOpen size={13} />
                          <span>{t.byoaAddSecondaryFolder}</span>
                        </button>
                      </div>
                    </div>
                  )}

                  {/* Auto-revealed Wii U Common Key / keys.txt / otp.bin Picker when needs_common_key */}
                  {inspection.status === "needs_common_key" && (
                    <div className="byoa-inline-prompt">
                      <div className="byoa-field-label">
                        {t.byoaCommonKeyLabel}
                      </div>
                      <div className="byoa-adv-row">
                        <input
                          type="password"
                          className="byoa-key-input mono"
                          value={draft.commonKeyHex}
                          disabled={isBusyForThisGame}
                          onChange={(e) =>
                            onUpdateDraft((prev) => ({
                              ...prev,
                              commonKeyHex: e.target.value,
                            }))
                          }
                          placeholder={t.byoaCommonKeyPlaceholder}
                          autoComplete="off"
                        />
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() => void pickKeysFile()}
                        >
                          <KeyRound size={13} />
                          <span>{t.byoaPickKeysFile}</span>
                        </button>
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() =>
                            void runInspect(
                              draft.inputPath,
                              draft.extraInputs,
                              draft.commonKeyHex,
                              draft.keysPath,
                            )
                          }
                        >
                          <RefreshCw size={13} />
                          <span>{t.byoaReinspect}</span>
                        </button>
                      </div>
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
                        <span>{t.byoaBlockersHeading}</span>
                      </div>
                      <ul>
                        {inspection.legalBlockers.map((b, idx) => (
                          <li key={idx}>{b}</li>
                        ))}
                      </ul>
                    </div>
                  )}
                </section>
              )}

              {/* Output Format & Destination Target Selector */}
              {byoaInfo.buildAvailable && (
                <section className="byoa-output-section">
                  <div className="byoa-format-row">
                    <span className="byoa-field-label">
                      {t.byoaOutputFormat}
                    </span>
                    <div className="format-switcher" role="group">
                      {supportedOutputs.map((fmt) => {
                        const active = effectiveFormat === fmt;
                        return (
                          <button
                            key={fmt}
                            type="button"
                            aria-pressed={active}
                            disabled={isBusyForThisGame}
                            className={`fmt-btn ${active ? "is-active" : ""}`}
                            onClick={() =>
                              onUpdateDraft((prev) => ({
                                ...prev,
                                selectedOutput: fmt,
                              }))
                            }
                          >
                            <span>{formatOutputLabel(fmt, t)}</span>
                          </button>
                        );
                      })}
                    </div>
                    {inspection?.estimatedOutputBytes != null &&
                      inspection.estimatedOutputBytes > 0 && (
                        <span className="byoa-est-size mono">
                          {t.byoaEstimatedSize}:{" "}
                          {formatBytes(inspection.estimatedOutputBytes, t)}
                        </span>
                      )}
                  </div>

                  <div className="byoa-target-bar">
                    <div className="byoa-target-bar-info">
                      <HardDrive size={14} />
                      <span className="byoa-target-bar-label">
                        {t.modalDestinationLabel}:
                      </span>
                      {hasTarget ? (
                        <span
                          className="mono truncate byoa-target-bar-path"
                          title={resolvedTargetPath}
                        >
                          {targetMode === "sd_auto" && selectedDrive
                            ? `${selectedDrive.name} (${selectedDrive.mountPath})`
                            : resolvedTargetPath}
                        </span>
                      ) : (
                        <span className="byoa-target-missing">
                          {t.folderNotSelected}
                        </span>
                      )}
                    </div>
                    {!hasTarget && (
                      <button
                        type="button"
                        className="secondary-btn"
                        disabled={!inTauri || isBusyForThisGame}
                        onClick={onPickTargetFolder}
                      >
                        <Folder size={13} />
                        <span>{t.modalTargetQuickPick}</span>
                      </button>
                    )}
                  </div>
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
                  {showAdvanced ? (
                    <ChevronUp size={14} />
                  ) : (
                    <ChevronDown size={14} />
                  )}
                </button>

                {showAdvanced && (
                  <div className="byoa-advanced-body">
                    <div className="byoa-adv-field">
                      <div className="byoa-field-label">
                        {byoaInfo.secondaryInputHint || t.byoaSecondaryLabel}
                      </div>
                      <div className="byoa-adv-row">
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() => void pickSecondary(false)}
                        >
                          <FileArchive size={13} />
                          <span>{t.byoaAddSecondaryFile}</span>
                        </button>
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() => void pickSecondary(true)}
                        >
                          <FolderOpen size={13} />
                          <span>{t.byoaAddSecondaryFolder}</span>
                        </button>
                      </div>
                      {draft.extraInputs.length > 0 && (
                        <div className="byoa-chip-list">
                          {draft.extraInputs.map((ep) => (
                            <span
                              key={ep}
                              className="byoa-path-chip mono"
                              title={ep}
                            >
                              <span>{baseName(ep)}</span>
                              <button
                                type="button"
                                className="icon-mini-btn"
                                disabled={isBusyForThisGame}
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

                    <div className="byoa-adv-field">
                      <div className="byoa-field-label">
                        {t.byoaPatchPackLabel}
                      </div>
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
                            title={draft.patchPackPath}
                          >
                            <span>{baseName(draft.patchPackPath)}</span>
                            <button
                              type="button"
                              className="icon-mini-btn"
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

                    <div className="byoa-adv-field">
                      <div className="byoa-field-label">
                        {t.byoaCommonKeyLabel}
                      </div>
                      <div className="byoa-adv-row">
                        <input
                          type="password"
                          className="byoa-key-input mono"
                          value={draft.commonKeyHex}
                          disabled={isBusyForThisGame}
                          onChange={(e) =>
                            onUpdateDraft((prev) => ({
                              ...prev,
                              commonKeyHex: e.target.value,
                            }))
                          }
                          placeholder={t.byoaCommonKeyPlaceholder}
                          autoComplete="off"
                        />
                        <button
                          type="button"
                          className="secondary-btn"
                          disabled={isBusyForThisGame}
                          onClick={() => void pickKeysFile()}
                        >
                          <KeyRound size={13} />
                          <span>{t.byoaPickKeysFile}</span>
                        </button>
                        {draft.inputPath && (
                          <button
                            type="button"
                            className="secondary-btn"
                            disabled={isBusyForThisGame}
                            onClick={() =>
                              void runInspect(
                                draft.inputPath,
                                draft.extraInputs,
                                draft.commonKeyHex,
                                draft.keysPath,
                              )
                            }
                          >
                            <RefreshCw size={13} />
                            <span>{t.byoaReinspect}</span>
                          </button>
                        )}
                      </div>
                      {draft.keysPath && (
                        <div className="byoa-chip-list">
                          <span
                            className="byoa-path-chip mono"
                            title={draft.keysPath}
                          >
                            <span>{baseName(draft.keysPath)}</span>
                            <button
                              type="button"
                              className="icon-mini-btn"
                              onClick={() =>
                                onUpdateDraft((prev) => ({
                                  ...prev,
                                  keysPath: "",
                                }))
                              }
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
            </>
          )}
        </div>

        {/* Sticky Modal Footer */}
        <div className="byoa-modal-footer">
          {isThisGameBuilding ? (
            <>
              <button
                type="button"
                className="secondary-btn"
                onClick={onClose}
              >
                <span>{t.modalMinimizeToBg}</span>
              </button>
              <button
                type="button"
                className="primary-action-btn is-danger byoa-modal-cta"
                onClick={onCancelBuild}
              >
                <span>{t.byoaCancelBuild}</span>
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                className="modal-close-btn"
                onClick={onClose}
              >
                {t.modalClose}
              </button>
              {byoaInfo &&
                byoaInfo.buildAvailable &&
                !(latestCompleted && latestCompleted.state === "done") && (
                  <button
                    type="button"
                    className="primary-action-btn byoa-modal-cta"
                    disabled={!canStartBuild}
                    onClick={() => onStartBuild(game, byoaInfo, effectiveFormat)}
                  >
                    <span>
                      {targetMode === "sd_auto" && selectedDrive
                        ? t.byoaBuildToSd
                        : t.byoaBuildToFolder}
                    </span>
                  </button>
                )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
