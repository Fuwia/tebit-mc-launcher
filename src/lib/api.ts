import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  BootstrapState,
  InstalledMod,
  LauncherSettings,
  LaunchOutcome,
  ManifestCheckResult,
  PackManifest,
  ServerStatus,
  SyncProgress,
} from './types';

export function getBootstrapState(): Promise<BootstrapState> {
  return invoke('get_bootstrap_state');
}

export function saveSettings(settings: LauncherSettings): Promise<BootstrapState> {
  return invoke('save_settings', { settings });
}

export function checkManifest(manifestUrl?: string): Promise<ManifestCheckResult> {
  return invoke('check_manifest', { manifestUrl: manifestUrl ?? null });
}

export function syncAndLaunch(launchGame: boolean): Promise<LaunchOutcome> {
  return invoke('sync_and_launch', { launchGame });
}

export function pingServer(address: string): Promise<ServerStatus> {
  return invoke('ping_server', { address });
}

export function listInstalledMods(manifest: PackManifest | null): Promise<InstalledMod[]> {
  return invoke('list_installed_mods', { manifest });
}

export function openGameFolder(): Promise<void> {
  return invoke('open_game_folder');
}

export function readLatestLog(): Promise<string> {
  return invoke('read_latest_log');
}

export function onSyncProgress(cb: (progress: SyncProgress) => void): Promise<UnlistenFn> {
  return listen<SyncProgress>('sync-progress', (event) => cb(event.payload));
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(1)} MB`;
}
