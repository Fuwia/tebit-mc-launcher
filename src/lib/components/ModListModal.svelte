<script lang="ts">
  import { formatBytes } from '../api';
  import type { InstalledMod, PackManifest } from '../types';

  interface Props {
    open: boolean;
    manifest: PackManifest | null;
    installedMods: InstalledMod[];
    onClose: () => void;
  }

  let { open, manifest, installedMods, onClose }: Props = $props();

  const manifestMods = $derived(
    (manifest?.files ?? []).filter((f) => f.path.startsWith('mods/') && f.path.endsWith('.jar'))
  );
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
    <div class="modal" role="dialog" aria-modal="true" aria-label="Mod Listesi" tabindex="-1">
      <div class="head">
        <div>
          <h2>Mod Listesi</h2>
          <p class="sub">
            Pakette {manifestMods.length} mod · Bilgisayarında {installedMods.length} mod kurulu
          </p>
        </div>
        <button class="icon-close" onclick={onClose} aria-label="Kapat">
          <svg width="14" height="14" viewBox="0 0 14 14" fill="none">
            <path d="M3 3L11 11M11 3L3 11" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
        </button>
      </div>

      <div class="list">
        {#if manifestMods.length === 0 && installedMods.length === 0}
          <p class="empty">Henüz listelenecek mod bulunamadı.</p>
        {:else if manifestMods.length > 0}
          {#each manifestMods as file}
            {@const installed = installedMods.some((m) => m.relPath === file.path)}
            <div class="row">
              <div class="name">
                <span class="state-dot" class:ready={installed}></span>
                <span>{file.name ?? file.path.replace(/^mods\//, '')}</span>
              </div>
              <span class="size">{formatBytes(file.size)}</span>
            </div>
          {/each}
        {:else}
          {#each installedMods as mod}
            <div class="row">
              <div class="name">
                <span class="state-dot ready"></span>
                <span>{mod.fileName}</span>
              </div>
              <span class="size">{formatBytes(mod.size)}</span>
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(10, 9, 8, 0.68);
    display: grid;
    place-items: center;
    padding: 24px;
  }

  .modal {
    width: 540px;
    max-width: 100%;
    max-height: 76vh;
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .head {
    padding: 16px 20px;
    border-bottom: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }

  .head h2 {
    font-size: 14px;
    font-weight: 600;
  }

  .sub {
    margin-top: 3px;
    font-size: 11.5px;
    color: var(--text-muted);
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

  .list {
    overflow-y: auto;
    padding: 8px 0;
  }

  .row {
    padding: 8px 20px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    font-size: 12.5px;
  }

  .row:hover {
    background: rgba(237, 232, 223, 0.03);
  }

  .name {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }

  .name span:last-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .state-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }

  .state-dot.ready {
    background: var(--online);
  }

  .size {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-dim);
    flex-shrink: 0;
  }

  .empty {
    padding: 28px 20px;
    font-size: 12.5px;
    color: var(--text-muted);
    text-align: center;
  }
</style>
