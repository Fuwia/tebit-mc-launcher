<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import type { ServerStatus } from '../types';

  interface Props {
    serverStatus: ServerStatus | null;
    serverConfigured: boolean;
  }

  let { serverStatus, serverConfigured }: Props = $props();

  const appWindow = getCurrentWindow();

  function minimize() {
    appWindow.minimize();
  }

  function close() {
    appWindow.close();
  }
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <span class="mark" aria-hidden="true"></span>
    <span class="wordmark">TEBİT:MC</span>
  </div>

  <div class="right" data-tauri-drag-region>
    {#if serverConfigured}
      <div class="status-pill" title={serverStatus?.motd ?? ''}>
        <span class="dot" class:online={serverStatus?.online}></span>
        {#if serverStatus?.online}
          <span>Çevrimiçi · {serverStatus.playersOnline}/{serverStatus.playersMax}</span>
          <span class="ping">{serverStatus.latencyMs} ms</span>
        {:else if serverStatus}
          <span>Çevrimdışı</span>
        {:else}
          <span>Kontrol ediliyor</span>
        {/if}
      </div>
    {/if}

    <div class="win-controls">
      <button class="win-btn" onclick={minimize} aria-label="Küçült" title="Küçült">
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none">
          <path d="M2 6.5H10" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
        </svg>
      </button>
      <button class="win-btn close" onclick={close} aria-label="Kapat" title="Kapat">
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none">
          <path d="M2.5 2.5L9.5 9.5M9.5 2.5L2.5 9.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
        </svg>
      </button>
    </div>
  </div>
</header>

<style>
  .titlebar {
    position: relative;
    z-index: 20;
    height: 46px;
    padding: 0 14px 0 22px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--border);
    background: rgba(19, 18, 17, 0.72);
    backdrop-filter: blur(8px);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .mark {
    width: 7px;
    height: 7px;
    background: var(--accent);
    display: inline-block;
  }

  .wordmark {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.16em;
    color: var(--text);
  }

  .right {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 11.5px;
    font-family: var(--font-mono);
    color: var(--text-muted);
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-dim);
  }

  .dot.online {
    background: var(--online);
  }

  .ping {
    color: var(--text-dim);
  }

  .win-controls {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .win-btn {
    width: 30px;
    height: 28px;
    border-radius: 5px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    transition: background 0.12s ease, color 0.12s ease;
  }

  .win-btn:hover {
    background: rgba(237, 232, 223, 0.08);
    color: var(--text);
  }

  .win-btn.close:hover {
    background: rgba(198, 104, 91, 0.22);
    color: #f2b7ae;
  }
</style>
