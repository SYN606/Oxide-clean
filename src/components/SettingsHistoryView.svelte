<script>
  import { Settings, History } from 'lucide-svelte';
  import SettingsView from './SettingsView.svelte';
  import HistoryView from './HistoryView.svelte';
  import { formatBytes } from '../lib/tauri.js';

  let {
    persistedState,
    isAdmin = false,
    onSaveSettings,
    onRelaunchAdmin,
    onClearHistory,
  } = $props();

  let subTab = $state('settings'); // 'settings' | 'history'
</script>

<div class="settings-history-hub">
  <div class="sub-nav" role="tablist">
    <button
      type="button"
      class="sub-pill {subTab === 'settings' ? 'active' : ''}"
      onclick={() => (subTab = 'settings')}
    >
      <Settings size={14} />
      <span>Settings &amp; Tools</span>
    </button>
    <button
      type="button"
      class="sub-pill {subTab === 'history' ? 'active' : ''}"
      onclick={() => (subTab = 'history')}
    >
      <History size={14} />
      <span>Cleanup History ({persistedState.history.length})</span>
      {#if persistedState.total_bytes_freed_ever > 0}
        <span class="mini-badge">{formatBytes(persistedState.total_bytes_freed_ever)}</span>
      {/if}
    </button>
  </div>

  {#if subTab === 'settings'}
    <SettingsView
      settings={persistedState.settings}
      {isAdmin}
      {onSaveSettings}
      {onRelaunchAdmin}
    />
  {:else}
    <HistoryView {persistedState} {onClearHistory} />
  {/if}
</div>

<style>
  .settings-history-hub {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .sub-nav {
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 5px;
    width: fit-content;
    max-width: 100%;
    overflow-x: auto;
  }

  .sub-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 14px;
    border-radius: var(--radius-sm);
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.15s ease;
  }

  .sub-pill:hover {
    color: var(--text-main);
    background: rgba(255, 255, 255, 0.04);
  }

  .sub-pill.active {
    background: var(--primary);
    color: #fff;
  }

  .mini-badge {
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.18);
  }
</style>
