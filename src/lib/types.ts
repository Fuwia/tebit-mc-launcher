export type LaunchMode = 'auto' | 'prism' | 'official';

export interface LauncherSettings {
  manifestUrl: string;
  ramMb: number;
  launchMode: LaunchMode;
  quickPlayServer: boolean;
  customMinecraftDir: string | null;
  customPrismInstancesDir: string | null;
  lastSyncedVersion: string | null;
}

export interface DetectedLaunchers {
  prismInstalled: boolean;
  prismCommand: string | null;
  prismInstancesDir: string | null;
  officialInstalled: boolean;
  officialCommand: string | null;
  minecraftDir: string;
  tebitDataDir: string;
  tebitInstanceDir: string;
}

export interface BootstrapState {
  settings: LauncherSettings;
  detected: DetectedLaunchers;
  activeMode: LaunchMode;
  activeGameDir: string;
  systemMemoryMb: number;
}

export interface ManifestFile {
  path: string;
  sha256: string;
  size: number;
  url: string;
  name?: string | null;
  category?: string | null;
}

export interface PackManifest {
  packVersion: string;
  changelog: string;
  backgroundUrl?: string | null;
  serverAddress?: string | null;
  minecraftVersion: string;
  fabricLoaderVersion: string;
  javaMajorVersion: number;
  managedDirs: string[];
  preservedPaths: string[];
  files: ManifestFile[];
}

export interface SyncPlan {
  toDownload: ManifestFile[];
  toDelete: string[];
  upToDateCount: number;
  totalFiles: number;
  totalDownloadBytes: number;
}

export interface ManifestCheckResult {
  manifest: PackManifest;
  plan: SyncPlan;
}

export interface SyncProgress {
  stage: string;
  message: string;
  current: number;
  total: number;
  percent: number;
}

export interface LaunchOutcome {
  usedMode: string;
  message: string;
  gameDir: string;
}

export interface ServerStatus {
  online: boolean;
  playersOnline: number;
  playersMax: number;
  latencyMs: number;
  version?: string | null;
  motd?: string | null;
}

export interface InstalledMod {
  fileName: string;
  relPath: string;
  size: number;
  managed: boolean;
}
