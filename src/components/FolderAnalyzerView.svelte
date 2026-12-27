<script>
  import {
    FolderTree,
    Folder,
    File,
    HardDrive,
    ArrowLeft,
    RefreshCw,
    X,
    ChevronRight,
    Camera,
    Layers,
    Sparkles,
  } from 'lucide-svelte';
  import { callBackend, formatDate } from '../lib/tauri.js';

  let { drives = [], analyzerProgress = null, onToast } = $props();

  let currentPath = $state('C:\\');
  let historyStack = $state([]);
  let isScanning = $state(false);
  let result = $state(null);

  let isSnapshotting = $state(false);
  let snapshotDiff = $state(null);
  let isLoadingFootprint = $state(false);
  let systemFootprint = $state(null);
  let isRunningDism = $state(false);
  let dismMessage = $state('');

  $effect(() => {
    if (drives.length > 0 && !currentPath) {
      currentPath = drives[0].drive;
    }
  });

  async function scanPath(target, pushHistory = false) {
    if (!target || isScanning) return;
    if (pushHistory && currentPath && currentPath !== target) {
      historyStack = [...historyStack, currentPath];
    }
    currentPath = target;
    isScanning = true;
    try {
      result = await callBackend('scan_folder_sizes', { rootPath: target });
    } catch (err) {
      onToast?.('error', `Folder scan failed: ${err}`);
    } finally {
      isScanning = false;
    }
  }

  function goBack() {
    if (historyStack.length === 0 || isScanning) return;
    const prev = historyStack[historyStack.length - 1];
    historyStack = historyStack.slice(0, -1);
    scanPath(prev, false);
  }

  function selectDrive(driveRoot) {
    historyStack = [];
    scanPath(driveRoot, false);
  }

  async function cancelScan() {
    await callBackend('cancel_operation');
  }

  async function runSnapshotDiff() {
    if (isSnapshotting) return;
    isSnapshotting = true;
    try {
      const targetDrive = (currentPath && currentPath.slice(0, 3)) || (drives[0]?.drive ?? 'C:\\');
      snapshotDiff = await callBackend('capture_and_compare_snapshot', { driveRoot: targetDrive });
    } catch (err) {
      onToast?.('error', `Snapshot failed: ${err}`);
    } finally {
      isSnapshotting = false;
    }
  }

  async function loadSystemFootprint() {
    if (isLoadingFootprint) return;
    isLoadingFootprint = true;
    dismMessage = '';
    try {
      systemFootprint = await callBackend('get_system_footprint');
    } catch (err) {
      onToast?.('error', `System footprint check failed: ${err}`);
    } finally {
      isLoadingFootprint = false;
    }
  }

  async function handleDismCleanup() {
    if (isRunningDism) return;
    isRunningDism = true;
    dismMessage = 'Running DISM WinSxS Component Cleanup...';
    try {
      const out = await callBackend('run_dism_cleanup');
      dismMessage = out || 'DISM WinSxS cleanup completed.';
      await loadSystemFootprint();
    } catch (err) {
      dismMessage = `${err}`;
    } finally {
      isRunningDism = false;
    }
  }
</script>

<div class="folder-view">
  <div class="toolbar-card">
    <div class="drive-row">
      {#each drives as d}
        <button
          type="button"
          class="chip-btn {currentPath.toLowerCase().startsWith(d.drive.toLowerCase()) ? 'active' : ''}"
          onclick={() => selectDrive(d.drive)}
        >
          <HardDrive size={13} />
          <span>{d.drive}</span>
        </button>
      {/each}

      {#if historyStack.length > 0}
        <button type="button" class="btn btn-ghost btn-sm" onclick={goBack} disabled={isScanning}>
          <ArrowLeft size={13} />
          <span>Back</span>
        </button>
      {/if}

      <input
        type="text"
        class="path-input"
        bind:value={currentPath}
        placeholder="Enter folder or drive path (e.g. C:\Users)"
        onkeydown={(e) => e.key === 'Enter' && scanPath(currentPath, false)}
      />

      {#if isScanning}
        <button type="button" class="btn btn-amber" onclick={cancelScan}>
          <X size={15} />
          <span>Stop</span>
        </button>
      {:else}
        <button type="button" class="btn btn-primary" onclick={() => scanPath(currentPath, false)}>
          <FolderTree size={15} />
          <span>Analyze Folders</span>
        </button>
      {/if}

      <button type="button" class="btn btn-ghost btn-sm" onclick={runSnapshotDiff} disabled={isSnapshotting}>
        <Camera size={14} />
        <span>{isSnapshotting ? 'Snapshotting...' : 'Snapshot & Diff'}</span>
      </button>

      <button type="button" class="btn btn-ghost btn-sm" onclick={loadSystemFootprint} disabled={isLoadingFootprint}>
        <Layers size={14} />
        <span>{isLoadingFootprint ? 'Inspecting...' : 'System Footprint'}</span>
      </button>
    </div>
  </div>

  <div class="status-strip">
    {#if isScanning}
      <RefreshCw size={16} class="spin text-primary" />
      <div class="strip-copy">
        <strong>
          {analyzerProgress?.phase || 'Analyzing folders'} ({analyzerProgress?.processed || 0} folders)
        </strong>
        <span class="sub">{analyzerProgress?.current_path || currentPath}</span>
      </div>
    {:else if result}
      <FolderTree size={16} class="text-cyan" />
      <div class="strip-copy">
        <strong>{result.root_path} — {result.formatted_total} across {result.entries.length} entries</strong>
        <span class="sub">Click any folder row below to drill down into its subdirectories.</span>
      </div>
    {:else}
      <FolderTree size={16} class="text-muted" />
      <div class="strip-copy">
        <strong>Folder Space Analyzer</strong>
        <span class="sub">See exactly which folders consume the most space on any drive.</span>
      </div>
    {/if}
  </div>

  {#if snapshotDiff}
    <div class="insight-card">
      <div class="insight-head">
        <div>
          <strong>Drive Snapshot Diff ({snapshotDiff.drive})</strong>
          {#if snapshotDiff.has_previous}
            <span class="sub">
              Free space: {snapshotDiff.previous_free_formatted} → {snapshotDiff.current_free_formatted}
              ({snapshotDiff.free_delta_formatted}) · vs. {formatDate(snapshotDiff.previous_timestamp_unix)}
            </span>
          {:else}
            <span class="sub">
              Baseline snapshot saved ({snapshotDiff.current_free_formatted} free). Run again later to see what grew or shrank.
            </span>
          {/if}
        </div>
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => (snapshotDiff = null)}>
          <X size={13} />
        </button>
      </div>
      {#if snapshotDiff.has_previous}
        {#if snapshotDiff.changes.length === 0}
          <p class="sub">No folders or system files changed by more than 5 MB since the previous snapshot.</p>
        {:else}
          <div class="delta-list">
            {#each snapshotDiff.changes as c (c.path)}
              <div class="delta-row">
                <span class="delta-name" title={c.path}>{c.name}</span>
                <span class="delta-sizes">{c.previous_formatted} → {c.current_formatted}</span>
                <span class="delta-badge {c.delta_bytes > 0 ? 'grew' : 'shrank'}">{c.delta_formatted}</span>
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    </div>
  {/if}

  {#if systemFootprint}
    <div class="insight-card">
      <div class="insight-head">
        <div>
          <strong>System & Virtual Memory Footprint ({systemFootprint.formatted_total})</strong>
          <span class="sub">
            Hidden system files & Windows Component Store · Hibernation: {systemFootprint.hibernation_enabled ? 'Enabled' : 'Disabled'}
          </span>
        </div>
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => (systemFootprint = null)}>
          <X size={13} />
        </button>
      </div>
      <div class="delta-list">
        {#each systemFootprint.items as item (item.id)}
          <div class="delta-row">
            <div class="fp-info">
              <span class="delta-name">{item.name}</span>
              <span class="sub">{item.description}</span>
            </div>
            <span class="row-size">{item.formatted_size}</span>
            {#if item.can_clean_dism}
              <button type="button" class="btn btn-primary btn-sm" onclick={handleDismCleanup} disabled={isRunningDism}>
                <Sparkles size={13} />
                <span>{isRunningDism ? 'Cleaning...' : 'Clean WinSxS (DISM)'}</span>
              </button>
            {/if}
          </div>
        {/each}
      </div>
      {#if dismMessage}
        <p class="dism-msg">{dismMessage}</p>
      {/if}
    </div>
  {/if}

  {#if result && result.entries.length > 0}
    {@const topEntries = result.entries.slice(0, 12)}
    {@const palette = ['#3b82f6', '#06b6d4', '#10b981', '#f59e0b', '#8b5cf6', '#ec4899']}
    <div class="treemap-card">
      <div class="treemap-head">
        <strong>Storage Treemap (Top {topEntries.length} in {result.root_path})</strong>
        <span class="sub">Click any folder block to drill down</span>
      </div>
      <div class="stacked-bar" aria-label="Proportional storage breakdown">
        {#each topEntries as entry, idx (entry.path + entry.name)}
          {#if entry.percent_of_parent > 0}
            <div
              class="stacked-seg"
              style="width: {Math.max(1, entry.percent_of_parent)}%; background: {palette[idx % palette.length]}"
              title="{entry.name} — {entry.formatted_size} ({entry.percent_of_parent}%)"
            ></div>
          {/if}
        {/each}
      </div>
      <div class="treemap-grid">
        {#each topEntries as entry, idx (entry.path + entry.name)}
          <button
            type="button"
            class="treemap-block {entry.is_dir ? 'clickable' : ''}"
            style="flex-grow: {Math.max(6, Math.round(entry.percent_of_parent * 10))}; border-top-color: {palette[idx % palette.length]}"
            disabled={!entry.is_dir || isScanning}
            onclick={() => entry.is_dir && scanPath(entry.path, true)}
            title="{entry.path} — {entry.formatted_size}"
          >
            <span class="tm-name">{entry.name}</span>
            <span class="tm-meta">{entry.formatted_size} · {entry.percent_of_parent}%</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="folder-list">
      {#each result.entries as entry (entry.path + entry.name)}
        <button
          type="button"
          class="folder-row {entry.is_dir ? 'clickable' : ''}"
          disabled={!entry.is_dir || isScanning}
          onclick={() => entry.is_dir && scanPath(entry.path, true)}
        >
          <div class="row-icon">
            {#if entry.is_dir}
              <Folder size={16} class="text-cyan" />
            {:else}
              <File size={16} class="text-muted" />
            {/if}
          </div>

          <div class="row-main">
            <div class="row-top">
              <span class="row-name">{entry.name}</span>
              <span class="row-size">{entry.formatted_size} ({entry.percent_of_parent}%)</span>
            </div>
            <div class="pct-track">
              <div class="pct-fill" style="width: {Math.max(1, entry.percent_of_parent)}%"></div>
            </div>
            <div class="row-sub">
              <span>{entry.file_count.toLocaleString()} files</span>
              {#if entry.is_dir}
                <span class="drill-hint">
                  Inspect <ChevronRight size={12} />
                </span>
              {/if}
            </div>
          </div>
        </button>
      {/each}
    </div>
  {:else if result}
    <div class="empty-box">
      <FolderTree size={28} />
      <p>No accessible subfolders or files found in {result.root_path}.</p>
    </div>
  {/if}
</div>

<style>
  .folder-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .treemap-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 13px 15px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .treemap-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 13px;
  }

  .stacked-bar {
    height: 10px;
    border-radius: var(--radius-full);
    background: var(--bg-base);
    overflow: hidden;
    display: flex;
    gap: 1px;
  }

  .stacked-seg {
    height: 100%;
    min-width: 3px;
  }

  .treemap-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .treemap-block {
    min-width: 125px;
    flex-basis: 130px;
    padding: 9px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    border-top: 3px solid var(--primary);
    background: var(--bg-surface);
    color: var(--text-main);
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 3px;
    cursor: default;
    transition: background 0.15s ease, border-color 0.15s ease;
  }

  .treemap-block.clickable {
    cursor: pointer;
  }

  .treemap-block.clickable:hover:not(:disabled) {
    background: var(--bg-card-hover);
    border-color: rgba(59, 130, 246, 0.5);
  }

  .tm-name {
    font-size: 12px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tm-meta {
    font-size: 11px;
    color: var(--cyan);
    font-weight: 600;
  }

  .toolbar-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 13px 14px;
  }

  .drive-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .chip-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .chip-btn.active {
    border-color: var(--primary);
    background: var(--primary-soft);
    color: #93c5fd;
  }

  .path-input {
    flex: 1;
    min-width: 220px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .status-strip {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 12px 15px;
    display: flex;
    align-items: center;
    gap: 11px;
  }

  .strip-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12.5px;
    min-width: 0;
  }

  .sub {
    font-size: 11.5px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .folder-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .folder-row {
    width: 100%;
    text-align: left;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 11px 14px;
    display: flex;
    align-items: center;
    gap: 12px;
    color: inherit;
    cursor: default;
  }

  .folder-row.clickable {
    cursor: pointer;
  }

  .folder-row.clickable:hover {
    background: var(--bg-card-hover);
    border-color: rgba(59, 130, 246, 0.45);
  }

  .row-icon {
    flex-shrink: 0;
  }

  .row-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .row-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }

  .row-name {
    font-size: 13px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .row-size {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--cyan);
    flex-shrink: 0;
  }

  .pct-track {
    height: 6px;
    background: var(--bg-base);
    border-radius: var(--radius-full);
    overflow: hidden;
  }

  .pct-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--primary), var(--cyan));
  }

  .row-sub {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--text-muted);
  }

  .drill-hint {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    color: var(--primary);
    font-weight: 600;
  }

  .empty-box {
    padding: 46px 20px;
    text-align: center;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }

  .insight-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 13px 15px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .insight-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .insight-head strong {
    display: block;
    font-size: 13.5px;
  }

  .delta-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .delta-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    font-size: 12.5px;
  }

  .fp-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }

  .delta-name {
    font-weight: 600;
    color: var(--text-main);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .delta-sizes {
    color: var(--text-muted);
    font-size: 11.5px;
    white-space: nowrap;
  }

  .delta-badge {
    padding: 2px 8px;
    border-radius: var(--radius-full);
    font-size: 11.5px;
    font-weight: 700;
    white-space: nowrap;
  }

  .delta-badge.grew {
    background: rgba(245, 158, 11, 0.16);
    color: #fbbf24;
  }

  .delta-badge.shrank {
    background: rgba(16, 185, 129, 0.16);
    color: #34d399;
  }

  .dism-msg {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
    background: var(--bg-base);
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
  }
</style>
