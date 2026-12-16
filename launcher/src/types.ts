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
