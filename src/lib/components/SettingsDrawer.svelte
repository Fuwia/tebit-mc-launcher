<script lang="ts">
  import type { BootstrapState, LauncherSettings, LaunchMode } from '../types';

  interface Props {
    open: boolean;
    bootstrap: BootstrapState;
    busy: boolean;
    onClose: () => void;
    onSave: (next: LauncherSettings) => Promise<void>;
    onSyncOnly: () => Promise<void>;
    onOpenFolder: () => Promise<void>;
    onCopyLog: () => Promise<void>;
  }

  let { open, bootstrap, busy, onClose, onSave, onSyncOnly, onOpenFolder, onCopyLog }: Props = $props();

  let manifestUrl = $state('');
  let ramMb = $state(4096);
  let launchMode = $state<LaunchMode>('auto');
  let quickPlayServer = $state(true);
  let saving = $state(false);
  let copyMessage = $state('');

  $effect(() => {
    if (open && bootstrap) {
      manifestUrl = bootstrap.settings.manifestUrl;
      ramMb = bootstrap.settings.ramMb;
      launchMode = bootstrap.settings.launchMode;
      quickPlayServer = bootstrap.settings.quickPlayServer;
      copyMessage = '';
    }
  });

  const maxRam = $derived(() => {
    const sys = bootstrap?.systemMemoryMb ?? 8192;
    const cap = Math.min(16384, Math.floor((sys * 0.75) / 512) * 512);
    return Math.max(4096, cap);
  });

  async function handleSave() {
    saving = true;
    try {
      await onSave({
        ...bootstrap.settings,
        manifestUrl: manifestUrl.trim(),
        ramMb,
        launchMode,
        quickPlayServer,
      });
      onClose();
    } finally {
      saving = false;
    }
  }

  async function handleCopyLog() {
    copyMessage = '';
    try {
      await onCopyLog();
      copyMessage = 'Son log panoya kopyalandı.';
    } catch (e) {
      copyMessage = String(e);
    }
  }
</script>

{#if open}
  <div
    class="backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <div class="drawer" role="dialog" aria-modal="true" aria-label="Ayarlar" tabindex="-1">
      <div class="drawer-head">
        <h2>Ayarlar</h2>
        <button class="icon-close" onclick={onClose} aria-label="Kapat">
          <svg width="14" height="14" viewBox="0 0 14 14" fill="none">
            <path d="M3 3L11 11M11 3L3 11" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
        </button>
      </div>

      <div class="drawer-body">
        <div class="field">
          <label for="manifest-url">Mod Paketi Manifest Adresi</label>
          <input
            id="manifest-url"
            type="text"
            bind:value={manifestUrl}
            placeholder="https://raw.githubusercontent.com/.../manifest.json"
          />
          <p class="hint">GitHub depondaki <code>manifest.json</code> raw linki veya yerel dosya yolu.</p>
        </div>

        <div class="field">
          <div class="field-row">
            <label for="ram-slider">Bellek (RAM)</label>
            <span class="mono-val">{(ramMb / 1024).toFixed(1)} GB</span>
          </div>
          <input
            id="ram-slider"
            type="range"
            min="2048"
            max={maxRam()}
            step="512"
            bind:value={ramMb}
          />
          <p class="hint">
            Sistem toplamı: {(bootstrap.systemMemoryMb / 1024).toFixed(0)} GB · Modlu 26.3 için 4–6 GB ideal.
          </p>
        </div>

        <div class="field">
          <span class="label">Başlatma Yöntemi</span>
          <div class="segmented">
            <button
              type="button"
              class:active={launchMode === 'auto'}
              onclick={() => (launchMode = 'auto')}
            >
              Otomatik
            </button>
            <button
              type="button"
              class:active={launchMode === 'prism'}
              onclick={() => (launchMode = 'prism')}
            >
              Prism
            </button>
            <button
              type="button"
              class:active={launchMode === 'official'}
              onclick={() => (launchMode = 'official')}
            >
              Resmi
            </button>
          </div>
          <p class="hint">
            {#if bootstrap.detected.prismInstalled}
              Prism Launcher algılandı (tek tıkla doğrudan başlatma desteklenir).
            {:else}
              Resmi Minecraft Launcher profil köprüsü kullanılacak.
            {/if}
          </p>
        </div>

        <label class="toggle-row">
          <div>
            <span class="toggle-title">Sunucuya doğrudan bağlan</span>
            <span class="hint">Prism ile açılırken sunucu adresini otomatik iletir.</span>
          </div>
          <input type="checkbox" bind:checked={quickPlayServer} />
        </label>

        <div class="divider"></div>

        <div class="tools">
          <button type="button" class="tool-btn" onclick={onOpenFolder}>
            Oyun Klasörünü Aç
          </button>
          <button type="button" class="tool-btn" disabled={busy} onclick={onSyncOnly}>
            Sadece Modları Eşitle
          </button>
          <button type="button" class="tool-btn" onclick={handleCopyLog}>
            Son Oyun Logunu Kopyala
          </button>
          {#if copyMessage}
            <p class="copy-note">{copyMessage}</p>
          {/if}
        </div>
      </div>

      <div class="drawer-foot">
        <button type="button" class="btn-ghost" onclick={onClose}>Vazgeç</button>
        <button type="button" class="btn-save" disabled={saving} onclick={handleSave}>
          {saving ? 'Kaydediliyor...' : 'Kaydet'}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(10, 9, 8, 0.62);
    display: flex;
    justify-content: flex-end;
  }

  .drawer {
    width: 372px;
    max-width: 92vw;
    height: 100%;
    background: var(--surface);
    border-left: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
  }

  .drawer-head {
    height: 52px;
    padding: 0 20px;
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .drawer-head h2 {
    font-size: 13.5px;
    font-weight: 600;
    letter-spacing: 0.04em;
  }

  .icon-close {
    width: 28px;
    height: 28px;
    border-radius: 5px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }

  .icon-close:hover {
    background: rgba(237, 232, 223, 0.08);
    color: var(--text);
  }

  .drawer-body {
    flex: 1;
    overflow-y: auto;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .field-row {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }

  label,
  .label {
    font-size: 12px;
    font-weight: 500;
    color: var(--text);
  }

  .mono-val {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--accent);
  }

  .hint {
    font-size: 11px;
    line-height: 1.45;
    color: var(--text-dim);
  }

  .hint code {
    font-family: var(--font-mono);
    color: var(--text-muted);
  }

  .segmented {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
    padding: 3px;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 7px;
  }

  .segmented button {
    padding: 6px 8px;
    font-size: 11.5px;
    border-radius: 5px;
    color: var(--text-muted);
    transition: background 0.14s ease, color 0.14s ease;
  }

  .segmented button.active {
    background: var(--surface-elevated);
    color: var(--text);
  }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: pointer;
  }

  .toggle-title {
    display: block;
    font-size: 12px;
    font-weight: 500;
    color: var(--text);
    margin-bottom: 2px;
  }

  .toggle-row input[type='checkbox'] {
    accent-color: var(--accent);
    width: 15px;
    height: 15px;
    cursor: pointer;
  }

  .divider {
    height: 1px;
    background: var(--border);
  }

  .tools {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .tool-btn {
    text-align: left;
    padding: 9px 12px;
    font-size: 12px;
    color: var(--text-muted);
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    transition: border-color 0.14s ease, color 0.14s ease;
  }

  .tool-btn:hover:not(:disabled) {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .copy-note {
    font-size: 11px;
    color: var(--accent);
    margin-top: 2px;
  }

  .drawer-foot {
    padding: 14px 20px;
    border-top: 1px solid var(--border);
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .btn-ghost {
    padding: 8px 14px;
    font-size: 12px;
    color: var(--text-muted);
    border-radius: 6px;
  }

  .btn-ghost:hover {
    color: var(--text);
    background: rgba(237, 232, 223, 0.06);
  }

  .btn-save {
    padding: 8px 18px;
    font-size: 12px;
    font-weight: 600;
    border-radius: 6px;
    background: var(--accent);
    color: var(--accent-ink);
    transition: background 0.14s ease;
  }

  .btn-save:hover:not(:disabled) {
    background: var(--accent-hover);
  }
</style>
