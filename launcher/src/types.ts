import type { SupportLink } from "../../shared/SupportLinks";

export type PackageFormat = 'wuhb' | 'wup';

export type GameStatus = 'ready' | 'playable' | 'wip';

export type TargetMode = 'sd_auto' | 'folder' | 'decrypt';

export type ThemeMode = 'light' | 'dark';

export interface MirrorDef {
  id: string;
  name: string;
  region: string;
  baseUrl: string;
  pingPath: string;
}

export interface GamePackage {
  id: string;
  format: PackageFormat;
  label: string;
  fileName: string;
  sizeBytes: number;
  sizeLabel: string;
  defaultSubdir: string;
  wupFolderName?: string | null;
  installHint: string;
}

export interface GameEntry {
  id: string;
  slug: string;
  title: string;
  subtitle: string;
  version: string;
  titleId: string;
  status: GameStatus;
  statusLabel: string;
  accentHex: string;
  coverUrl: string;
  summary: string;
  packages: GamePackage[];
}

export interface Catalog {
  schemaVersion: number;
  updatedAt: string;
  mirrors: MirrorDef[];
  games: GameEntry[];
  donations: SupportLink[];
}

export interface DriveInfo {
  id: string;
  name: string;
  mountPath: string;
  fsType: string;
  totalBytes: number;
  freeBytes: number;
  isRemovable: boolean;
  hasWiiuApps: boolean;
  hasInstallDir: boolean;
  isLikelyWiiuSd: boolean;
}

export interface InstallRequest {
  gameId: string;
  gameTitle: string;
  titleId: string;
  packageId: string;
  format: PackageFormat;
  fileName: string;
  sizeBytes: number;
  wupFolderName?: string | null;
  targetMode: TargetMode;
  targetPath: string;
}

export interface InstallResult {
  packageId: string;
  destinationPath: string;
  mirrorId: string;
  mirrorName: string;
  bytesWritten: number;
  filesExtracted: number;
  elapsedSeconds: number;
}

export type InstallPhase =
  | 'connecting'
  | 'downloading'
  | 'decrypting'
  | 'extracting'
  | 'copying'
  | 'verifying'
  | 'done'
  | 'cancelled'
  | 'error'
  | string;

export interface InstallProgress {
  packageId: string;
  phase: InstallPhase;
  mirrorId: string;
  mirrorName: string;
  downloadedBytes: number;
  totalBytes: number;
  speedBytesPerSec: number;
  etaSeconds: number | null;
  activeStreams: number;
  extractCurrent: number;
  extractTotal: number;
  currentFile: string;
  destinationPath: string;
  message: string;
}

export interface QueueItem {
  gameId: string;
  gameTitle: string;
  titleId: string;
  gameAccent: string;
  pkg: GamePackage;
  originalPackages?: GamePackage[];
  state: 'queued' | 'installing' | 'done' | 'error' | 'cancelled';
  destinationPath?: string;
  errorMessage?: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

// =============================================================================
// Parhelio BYOA (Bring Your Own Copy) Types
// =============================================================================

export type ByoaOutputFormat = 'wuhb' | 'wup' | 'decrypted';

export type ByoaInputKind =
  | 'directory'
  | 'zip'
  | 'wua'
  | 'wud'
  | 'wux'
  | 'wuhb'
  | 'encrypted_wup'
  | 'godot_pck'
  | 'inno_setup_exe'
  | 'windows_exe'
  | 'mac_app_bundle'
  | 'rpx'
  | 'single_file'
  | 'unknown';

export type ByoaInspectionStatus =
  | 'ready'
  | 'needs_extra_input'
  | 'version_mismatch'
  | 'incomplete'
  | 'needs_common_key'
  | 'blocked_by_proprietary_sdk'
  | 'unsupported';

export interface ByoaGameInfo {
  id: string;
  slug: string;
  title: string;
  subtitle: string;
  portVersion: string;
  titleId: string;
  accentHex: string;
  supportedOutputs: ByoaOutputFormat[];
  buildAvailable: boolean;
  legalSourceHint: string;
  acceptedFormatsHint: string;
  needsSecondaryInput: boolean;
  secondaryInputHint?: string | null;
  defaultWuhbFilename?: string | null;
  defaultWupFolderName?: string | null;
  defaultDecryptedFolderName?: string | null;
  legalBlockers: string[];
}

export interface ByoaInputInspection {
  inputPath: string;
  inputKind: ByoaInputKind;
  matchedGameId?: string | null;
  matchedGameTitle?: string | null;
  detectedVersion?: string | null;
  detectedRegion?: string | null;
  status: ByoaInspectionStatus;
  compatible: boolean;
  buildAvailable: boolean;
  verifiedSha256?: string | null;
  message: string;
  fixHint?: string | null;
  warnings: string[];
  legalBlockers: string[];
  supportedOutputs: ByoaOutputFormat[];
  estimatedOutputBytes?: number | null;
  needsPatchPack: boolean;
  patchPackName?: string | null;
  patchPackSizeBytes?: number | null;
  extraDetails: Record<string, unknown>;
}

export interface ByoaInspectRequest {
  inputPath: string;
  extraInputPaths?: string[];
  preferredGameId?: string | null;
  wiiuCommonKeyHex?: string | null;
  keysPath?: string | null;
}

export interface ByoaBuildRequest {
  gameId: string;
  inputPath: string;
  extraInputPaths?: string[];
  outputFormat: ByoaOutputFormat;
  targetMode: TargetMode;
  targetPath: string;
  patchPackPath?: string | null;
  wiiuCommonKeyHex?: string | null;
  keysPath?: string | null;
}

export interface ByoaBuildProgress {
  gameId: string;
  phase: string;
  percent: number;
  currentStep: number;
  totalSteps: number;
  bytesDone: number;
  bytesTotal: number;
  currentFile: string;
  message: string;
}

export interface ByoaBuildResult {
  gameId: string;
  outputFormat: ByoaOutputFormat;
  destinationPath: string;
  bytesWritten: number;
  filesWritten: number;
  elapsedMs: number;
  verifiedSha256?: string | null;
  warnings: string[];
  summary: string;
}

export interface ByoaGameDraft {
  inputPath: string;
  extraInputs: string[];
  patchPackPath: string;
  commonKeyHex: string;
  keysPath: string;
  selectedOutput: ByoaOutputFormat;
  inspection: ByoaInputInspection | null;
  inspectError: string | null;
}

export interface ActiveByoaBuild {
  gameId: string;
  gameTitle: string;
  gameAccent: string;
  outputFormat: ByoaOutputFormat;
  targetMode: TargetMode;
  targetPath: string;
  startedAt: number;
}

export interface ByoaHistoryItem {
  id: string;
  gameId: string;
  gameTitle: string;
  gameAccent: string;
  outputFormat: ByoaOutputFormat;
  state: 'done' | 'error' | 'cancelled';
  destinationPath?: string;
  bytesWritten?: number;
  filesWritten?: number;
  elapsedMs?: number;
  verifiedSha256?: string | null;
  summary?: string;
  errorMessage?: string;
  finishedAt: number;
}
