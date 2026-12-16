<script lang="ts">
  import { onMount } from 'svelte';
  import TitleBar from './lib/components/TitleBar.svelte';
  import SettingsDrawer from './lib/components/SettingsDrawer.svelte';
  import ModListModal from './lib/components/ModListModal.svelte';
  import {
    checkManifest,
    formatBytes,
    getBootstrapState,
    listInstalledMods,
    onSyncProgress,
    openGameFolder,
    pingServer,
    readLatestLog,
    saveSettings,
    syncAndLaunch,
  } from './lib/api';
  import type {
    BootstrapState,
    InstalledMod,
    LauncherSettings,
    PackManifest,
    ServerStatus,
    SyncPlan,
    SyncProgress,
  } from './lib/types';

  let bootstrap = $state<BootstrapState | null>(null);
  let manifest = $state<PackManifest | null>(null);
  let plan = $state<SyncPlan | null>(null);
  let serverStatus = $state<ServerStatus | null>(null);
  let installedMods = $state<InstalledMod[]>([]);

  let checking = $state(false);
  let busy = $state(false);
  let progress = $state<SyncProgress | null>(null);
  let notice = $state<string | null>(null);
  let errorMsg = $state<string | null>(null);

  let settingsOpen = $state(false);
  let modsOpen = $state(false);

  const isPlaceholderManifest = $derived(
    (bootstrap?.settings.manifestUrl ?? '').includes('YOUR_GITHUB_USER')
  );

  const hasUpdates = $derived(
    plan !== null && (plan.toDownload.length > 0 || plan.toDelete.length > 0)
  );

  const modeLabel = $derived(() => {
    if (!bootstrap) return '';
    return bootstrap.activeMode === 'prism' ? 'Prism · Tek Tık' : 'Resmi Launcher';
  });

  const actionLabel = $derived(() => {
    if (busy) return progress?.stage === 'fabric' ? 'HAZIRLANIYOR' : 'EŞİTLENİYOR';
    if (checking) return 'KONTROL EDİLİYOR';
    if (hasUpdates) return 'GÜNCELLE VE OYNA';
    return 'OYNA';
  });

  const statusLine = $derived(() => {
    if (busy && progress) return progress.message;
    if (errorMsg) return errorMsg;
    if (notice) return notice;
    if (checking) return 'Mod paketi kontrol ediliyor...';
    if (isPlaceholderManifest) return 'Başlamak için Ayarlar’dan GitHub manifest linkini gir.';
    if (!plan) return 'Güncelleme kontrolü bekleniyor.';
    if (plan.toDownload.length > 0 || plan.toDelete.length > 0) {
      const parts: string[] = [];
      if (plan.toDownload.length > 0) {
        parts.push(`${plan.toDownload.length} dosya indirilecek (${formatBytes(plan.totalDownloadBytes)})`);
      }
      if (plan.toDelete.length > 0) {
        parts.push(`${plan.toDelete.length} eski dosya silinecek`);
      }
      return parts.join(' · ');
    }
    return `Tüm dosyalar güncel (${plan.totalFiles} dosya)`;
  });

  async function refreshAll() {
    if (!bootstrap) return;
    errorMsg = null;
    notice = null;

    if (bootstrap.settings.manifestUrl.includes('YOUR_GITHUB_USER')) {
      installedMods = await listInstalledMods(null);
      return;
    }

    checking = true;
    try {
      const result = await checkManifest();
      manifest = result.manifest;
      plan = result.plan;
      installedMods = await listInstalledMods(manifest);

      if (manifest.serverAddress) {
        serverStatus = await pingServer(manifest.serverAddress);
      }
    } catch (e) {
      errorMsg = String(e);
    } finally {
      checking = false;
    }
  }

  async function handlePlay(launchGame = true) {
    if (busy || !bootstrap) return;
    if (isPlaceholderManifest) {
      settingsOpen = true;
      return;
    }

    busy = true;
    errorMsg = null;
    notice = null;
    progress = {
      stage: 'checking',
      message: 'Hazırlanıyor...',
      current: 0,
      total: 100,
      percent: 5,
    };

    try {
      const outcome = await syncAndLaunch(launchGame);
      notice = outcome.message;
      const refreshed = await checkManifest();
      manifest = refreshed.manifest;
      plan = refreshed.plan;
      installedMods = await listInstalledMods(manifest);
    } catch (e) {
      errorMsg = String(e);
    } finally {
      busy = false;
      setTimeout(() => {
        if (!busy) progress = null;
      }, 900);
    }
  }

  async function handleSaveSettings(next: LauncherSettings) {
    bootstrap = await saveSettings(next);
    await refreshAll();
  }

  async function handleCopyLog() {
    const content = await readLatestLog();
    await navigator.clipboard.writeText(content);
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;

    (async () => {
      unlisten = await onSyncProgress((p) => {
        progress = p;
      });
      bootstrap = await getBootstrapState();
      await refreshAll();
    })();

    return () => {
      unlisten?.();
    };
  });
</script>

<div class="shell">
  {#if manifest?.backgroundUrl}
    <div class="backdrop-img" style="background-image: url('{manifest.backgroundUrl}')"></div>
  {:else}
    <div class="backdrop-fallback"></div>
  {/if}
  <div class="scrim"></div>

  <TitleBar
    {serverStatus}
    serverConfigured={Boolean(manifest?.serverAddress)}
  />

  <main class="stage">
    <section class="hero">
      <div class="eyebrow">
        {#if manifest}
          <span>MINECRAFT {manifest.minecraftVersion}</span>
          <span class="sep">/</span>
          <span>FABRIC {manifest.fabricLoaderVersion}</span>
          <span class="sep">/</span>
          <span>JAVA {manifest.javaMajorVersion}</span>
        {:else}
          <span>MINECRAFT 26.3 · FABRIC</span>
        {/if}
      </div>

      <h1>
        {#if manifest}
          Sürüm {manifest.packVersion}
        {:else}
          Tebit:MC
        {/if}
      </h1>

      <p class="changelog">
        {#if manifest?.changelog}
          {manifest.changelog}
        {:else}
          Sunucu mod paketi bağlandığında yeni modlar, bölge müzikleri ve yapı araçları burada tek tıkla eşitlenir.
        {/if}
      </p>

      <div class="quick-links">
        <button class="text-link" onclick={() => (modsOpen = true)}>
          Modlar ({manifest ? manifest.files.filter((f) => f.path.startsWith('mods/')).length : installedMods.length})
        </button>
        <span class="sep">·</span>
        <button class="text-link" disabled={checking || busy} onclick={refreshAll}>
          {checking ? 'Kontrol ediliyor...' : 'Güncellemeleri Tara'}
        </button>
        <span class="sep">·</span>
        <button class="text-link" onclick={openGameFolder}>
          Oyun Klasörü
        </button>
      </div>
    </section>
  </main>

  <footer class="dock">
    {#if progress}
      <div class="progress-track">
        <div class="progress-fill" style="width: {Math.max(4, Math.min(100, progress.percent))}%"></div>
      </div>
    {/if}

    <div class="dock-left">
      <button class="settings-btn" onclick={() => (settingsOpen = true)}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <circle cx="12" cy="12" r="3.2" />
          <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c0 .66.39 1.26 1 1.51.16.06.34.09.51.09H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
        </svg>
        <span>Ayarlar</span>
      </button>

      {#if bootstrap}
        <span class="mode-tag">{modeLabel()}</span>
      {/if}
    </div>

    <div class="dock-right">
      <span class="status-text" class:is-error={Boolean(errorMsg)} title={statusLine()}>
        {statusLine()}
      </span>

      <button
        class="play-btn"
        disabled={busy || checking}
        onclick={() => handlePlay(true)}
      >
        {actionLabel()}
      </button>
    </div>
  </footer>
</div>

{#if bootstrap}
  <SettingsDrawer
    open={settingsOpen}
    {bootstrap}
    {busy}
    onClose={() => (settingsOpen = false)}
    onSave={handleSaveSettings}
    onSyncOnly={() => {
      settingsOpen = false;
      return handlePlay(false);
    }}
    onOpenFolder={openGameFolder}
    onCopyLog={handleCopyLog}
  />
{/if}

<ModListModal
  open={modsOpen}
  {manifest}
  {installedMods}
  onClose={() => (modsOpen = false)}
/>

<style>
  .shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }

  .backdrop-img,
  .backdrop-fallback,
  .scrim {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .backdrop-img {
    background-size: cover;
    background-position: center;
    opacity: 0.42;
    filter: saturate(0.88);
  }

  .backdrop-fallback {
    background:
      radial-gradient(circle at 78% 22%, rgba(201, 154, 82, 0.08), transparent 46%),
      linear-gradient(160deg, #1b1917 0%, #131211 65%);
  }

  .scrim {
    background: linear-gradient(
      180deg,
      rgba(19, 18, 17, 0.3) 0%,
      rgba(19, 18, 17, 0.55) 55%,
      rgba(19, 18, 17, 0.96) 100%
    );
  }

  .stage {
    position: relative;
    z-index: 10;
    flex: 1;
    padding: 28px 34px 32px;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
  }

  .hero {
    max-width: 560px;
  }

  .eyebrow {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: var(--font-mono);
    font-size: 11px;
    letter-spacing: 0.08em;
    color: var(--accent);
    margin-bottom: 10px;
  }

  .sep {
    color: var(--text-dim);
  }

  h1 {
    font-size: 32px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.12;
    color: var(--text);
    margin-bottom: 10px;
  }

  .changelog {
    font-size: 13.5px;
    line-height: 1.55;
    color: var(--text-muted);
    margin-bottom: 18px;
  }

  .quick-links {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .text-link {
    font-size: 12px;
    color: var(--text-muted);
    transition: color 0.14s ease;
  }

  .text-link:hover:not(:disabled) {
    color: var(--text);
  }

  .dock {
    position: relative;
    z-index: 15;
    height: 76px;
    padding: 0 28px;
    border-top: 1px solid var(--border);
    background: rgba(20, 19, 18, 0.94);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
  }

  .progress-track {
    position: absolute;
    top: -1px;
    left: 0;
    right: 0;
    height: 2px;
    background: rgba(237, 232, 223, 0.08);
  }

  .progress-fill {
    height: 100%;
    background: var(--accent);
    transition: width 0.2s ease;
  }

  .dock-left {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-shrink: 0;
  }

  .settings-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 11px;
    border-radius: 6px;
    border: 1px solid var(--border);
    font-size: 12px;
    color: var(--text-muted);
    transition: border-color 0.14s ease, color 0.14s ease;
  }

  .settings-btn:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .mode-tag {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-dim);
  }

  .dock-right {
    display: flex;
    align-items: center;
    gap: 18px;
    min-width: 0;
  }

  .status-text {
    font-size: 12px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 340px;
  }

  .status-text.is-error {
    color: var(--danger);
  }

  .play-btn {
    padding: 11px 26px;
    border-radius: 6px;
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.09em;
    flex-shrink: 0;
    transition: background 0.14s ease, transform 0.1s ease;
  }

  .play-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .play-btn:active:not(:disabled) {
    transform: translateY(1px);
  }
</style>
