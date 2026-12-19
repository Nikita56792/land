import type { SupportLink } from "../../shared/SupportLinks";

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
  format: 'wuhb' | 'wup';
  label: string;
  fileName: string;
  sizeBytes: number;
  sizeLabel: string;
  defaultSubdir: string;
  wupFolderName?: string | null;
  installHint: string;
}

export interface GameBuilderConfig {
  engine: string;
  titleId: string;
  wupFolderName: string;
  runtimeVersion: string;
  expectedMainSha256: string;
  expectedSdkSha256: string;
  kitManifestFileName: string;
  requiredFreeBytes: number;
  acceptedInputs: string[];
}

export interface GameEntry {
  id: string;
  slug: string;
  title: string;
  subtitle: string;
  version: string;
  titleId: string;
  status: 'ready' | 'playable' | 'wip';
  statusLabel: string;
  accentHex: string;
  coverUrl: string;
  summary: string;
  packages: GamePackage[];
  builder?: GameBuilderConfig | null;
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
  hasExistingAcnhInstall?: boolean;
  existingAcnhBytes?: number;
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
  strictGameId?: boolean;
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
  otpMode: 'file' | 'hex';
  commonKeyHex: string;
  keysPath: string;
  selectedOutput: ByoaOutputFormat;
  inputNeedsDecryption?: boolean;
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
  writtenDriveMount?: string | null;
  cancelling: boolean;
  startedAt: number;
}

export interface ByoaHistoryItem {
  id: string;
  gameId: string;
  gameTitle: string;
  gameAccent: string;
  outputFormat: ByoaOutputFormat;
  targetMode?: TargetMode;
  state: 'done' | 'error' | 'cancelled';
  destinationPath?: string;
  writtenDriveMount?: string | null;
  bytesWritten?: number;
  filesWritten?: number;
  elapsedMs?: number;
  verifiedSha256?: string | null;
  warnings?: string[];
  summary?: string;
  failedPhase?: string | null;
  errorMessage?: string;
  finishedAt: number;
}

// =============================================================================
// ACNH Switch -> Wii U Builder Types
// =============================================================================

export interface SwitchSourceInspection {
  sourcePath: string;
  detectedFormat: string;
  needsProdKeys: boolean;
  detectedProdKeysPath: string | null;
  isValidV100: boolean;
  hasControlIcon: boolean;
  mainSha256: string | null;
  sdkSha256: string | null;
  estimatedRomfsBytes: number;
  message: string;
  verificationDeferred?: boolean;
}

export interface AcnhBuildRequest {
  sourcePath: string;
  prodKeysPath: string | null;
  otpOrCommonKey: string | null;
  targetMode: TargetMode;
  targetPath: string;
  wupFolderName: string | null;
  runtimeOnlyUpdate: boolean;
  localKitDir: string | null;
  jobs: number | null;
  kitManifestFile: string | null;
}

export interface AcnhBuildProgress {
  stage: string;
  percent: number;
  stageCurrent: number;
  stageTotal: number;
  speedBytesPerSec: number;
  detail: string;
  elapsedSeconds: number;
  destinationPath: string;
}

export interface AcnhBuildResult {
  destinationPath: string;
  targetMode: string;
  runtimeVersion: string;
  wasRuntimeOnlyUpdate: boolean;
  bytesWritten: number;
  filesWritten: number;
  elapsedSeconds: number;
  tmdSha256: string | null;
}

export interface AcnhCacheStatus {
  workspaceDir: string;
  hasKit: boolean;
  kitVersion: string | null;
  runtimeVersion: string | null;
  hasCachedGameBuild: boolean;
  cachedRplsCount: number;
  hasCachedShaders: boolean;
  hasCachedRomfs: boolean;
  canFastUpdateRuntime: boolean;
  workspaceBytes: number;
}

export interface AcnhSessionDraft {
  sourcePath: string;
  prodKeysPath: string;
  inspection: SwitchSourceInspection | null;
  inspectError: string | null;
  targetMode: TargetMode;
  targetTouched: boolean;
  selectedDriveId: string;
  folderPath: string;
  otpMode: 'file' | 'hex';
  otpFilePath: string;
  commonKeyHex: string;
  useCachedFastUpdate: boolean;
}

export interface AcnhBuildState {
  building: boolean;
  cancelling: boolean;
  progress: AcnhBuildProgress | null;
  lastActiveStage: string | null;
  result: AcnhBuildResult | null;
  writtenDriveMount: string | null;
  error: string | null;
  errorStage: string | null;
  wasCancelled: boolean;
  startedAt: number | null;
  activeTargetMode: TargetMode | null;
  activeTargetPath: string;
  activeRuntimeOnly: boolean;
}
