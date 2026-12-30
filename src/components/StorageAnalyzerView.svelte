<script>
  import { FolderTree, FolderSearch, Copy, HardDrive } from 'lucide-svelte';
  import { formatBytes } from '../lib/tauri.js';
  import FolderAnalyzerView from './FolderAnalyzerView.svelte';
  import LargeFilesView from './LargeFilesView.svelte';
  import DuplicatesView from './DuplicatesView.svelte';

  let {
    subTab = 'folders',
    onSelectSubTab,
    drives = [],
    defaultMinMb = 100,
    largeScanProgress = null,
    analyzerProgress = null,
    onFilesDeleted,
    onToast,
  } = $props();

  const subMenus = [
    { id: 'folders', label: 'Folder Analyzer', icon: FolderTree },
    { id: 'large', label: 'Large Files', icon: FolderSearch },
    { id: 'duplicates', label: 'Duplicate Files', icon: Copy },
  ];

  let storageSummary = $derived.by(() => {
    const total = drives.reduce((s, d) => s + (d.total_bytes || 0), 0);
    const free = drives.reduce((s, d) => s + (d.free_bytes || 0), 0);
    const used = Math.max(0, total - free);
    const usedPct = total > 0 ? Math.round((used / total) * 100) : 0;
    return { total, free, used, usedPct };
  });
</script>

<div class="storage-hub">
  {#if drives.length > 0}
    <div class="storage-overview">
      <div class="ov-left">
        <HardDrive size={16} class="ov-icon" />
        <span>
          <strong>{drives.length} Drive{drives.length > 1 ? 's' : ''}</strong> ·
          {formatBytes(storageSummary.used)} used of {formatBytes(storageSummary.total)}
          (<strong class="ov-free">{formatBytes(storageSummary.free)} free</strong>)
        </span>
      </div>
      <div class="ov-bar-wrap" title="{storageSummary.usedPct}% used across all fixed drives">
        <div class="ov-bar-fill" style="width: {storageSummary.usedPct}%"></div>
      </div>
    </div>
  {/if}

  <div class="sub-nav" role="tablist" aria-label="Storage Analyzer Sub-menu">
    {#each subMenus as m}
      {@const Icon = m.icon}
      <button
        type="button"
        class="sub-pill {subTab === m.id ? 'active' : ''}"
        onclick={() => onSelectSubTab(m.id)}
      >
        <Icon size={14} />
        <span>{m.label}</span>
      </button>
    {/each}
  </div>

  {#if subTab === 'folders'}
    <FolderAnalyzerView {drives} {analyzerProgress} {onToast} />
  {:else if subTab === 'large'}
    <LargeFilesView
      {drives}
      {defaultMinMb}
      {largeScanProgress}
      {onFilesDeleted}
      {onToast}
    />
  {:else}
    <DuplicatesView
      {drives}
      {analyzerProgress}
      onDeleted={onFilesDeleted}
      {onToast}
    />
  {/if}
</div>

<style>
  .storage-hub {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .storage-overview {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 10px 15px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    font-size: 12.5px;
  }

  .ov-left {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--text-secondary);
  }

  .ov-left strong {
    color: var(--text-main);
  }

  .ov-left strong.ov-free {
    color: var(--cyan);
  }

  .storage-hub :global(.ov-icon) {
    color: var(--cyan);
    flex-shrink: 0;
  }

  .ov-bar-wrap {
    width: 180px;
    height: 7px;
    border-radius: var(--radius-full);
    background: var(--bg-base);
    overflow: hidden;
  }

  .ov-bar-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--primary), var(--cyan));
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
    box-shadow: 0 0 12px var(--accent-glow);
  }
</style>
