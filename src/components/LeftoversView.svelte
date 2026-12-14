<script>
  import {
    PackageX,
    Download,
    RefreshCw,
    RotateCcw,
    Trash2,
    ShieldCheck,
    AlertTriangle,
    Folder,
  } from 'lucide-svelte';
  import { callBackend, formatBytes, formatDate } from '../lib/tauri.js';
  import ConfirmModal from './ConfirmModal.svelte';

  let { onDeleted } = $props();

  let staleDays = $state(30);
  let isScanning = $state(false);
  let isDeleting = $state(false);
  let result = $state(null);
  let selectedPaths = $state(new Set());
  let confirmMode = $state(null);

  let selectedBytes = $derived.by(() => {
    if (!result) return 0;
    let total = 0;
    for (const f of result.orphaned_folders) {
      if (selectedPaths.has(f.path)) total += f.size_bytes;
    }
    for (const d of result.stale_downloads) {
      if (selectedPaths.has(d.path)) total += d.size_bytes;
    }
    return total;
  });

  async function startScan() {
    if (isScanning) return;
    isScanning = true;
    selectedPaths = new Set();
    try {
      result = await callBackend('scan_leftovers', { staleDays: Number(staleDays) || 30 });
    } finally {
      isScanning = false;
    }
  }

  function togglePath(path) {
    const next = new Set(selectedPaths);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    selectedPaths = next;
  }

  async function executeDelete(permanent) {
    confirmMode = null;
    const targets = Array.from(selectedPaths);
    if (targets.length === 0) return;

    isDeleting = true;
    try {
      const res = await callBackend('delete_analyzed_paths', {
        paths: targets,
        permanent,
        label: permanent ? 'App Leftovers (Permanent)' : 'App Leftovers (Recycled)',
      });
      onDeleted?.(res);
      await startScan();
    } finally {
      isDeleting = false;
    }
  }
</script>

<div class="leftovers-view">
  <div class="controls-card">
    <div class="controls-copy">
      <PackageX size={18} class="text-cyan" />
      <div>
        <strong>Uninstalled App Leftovers &amp; Old Installers</strong>
        <p>
          Cross-checks Windows Registry installed apps against AppData &amp; ProgramData, and finds stale installers in Downloads.
        </p>
      </div>
    </div>

    <div class="controls-actions">
      <select class="days-select" bind:value={staleDays}>
        <option value={14}>Downloads older than 14 days</option>
        <option value={30}>Downloads older than 30 days</option>
        <option value={60}>Downloads older than 60 days</option>
      </select>

      <button type="button" class="btn btn-primary" disabled={isScanning} onclick={startScan}>
        <RefreshCw size={15} class={isScanning ? 'spin' : ''} />
        <span>{isScanning ? 'Scanning Registry & Folders...' : 'Scan for Leftovers'}</span>
      </button>
    </div>
  </div>

  {#if result}
    <div class="summary-bar">
      <div class="summary-info">
        <ShieldCheck size={16} class="text-emerald" />
        <span>
          Matched against <strong>{result.installed_apps_count}</strong> installed Registry entries.
          Found <strong>{result.orphaned_folders.length}</strong> unmatched folders ({result.formatted_orphaned})
          and <strong>{result.stale_downloads.length}</strong> old installers ({result.formatted_stale}).
        </span>
      </div>

      {#if selectedPaths.size > 0}
        <div class="action-btns">
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            disabled={isDeleting}
            onclick={() => (confirmMode = 'recycle')}
          >
            <RotateCcw size={13} />
            <span>Recycle ({formatBytes(selectedBytes)})</span>
          </button>
          <button
            type="button"
            class="btn btn-danger btn-sm"
            disabled={isDeleting}
            onclick={() => (confirmMode = 'permanent')}
          >
            <Trash2 size={13} />
            <span>Delete Permanently</span>
          </button>
        </div>
      {/if}
    </div>

    <div class="safety-note">
      <AlertTriangle size={14} />
      <span>
        Items below are unchecked by default. Portable apps without an installer may appear here — always verify folder names before removing.
      </span>
    </div>

    <!-- Orphaned Folders -->
    <section class="panel">
      <div class="panel-head">
        <Folder size={15} />
        <h3>Unmatched AppData / ProgramData Folders ({result.orphaned_folders.length})</h3>
      </div>

      {#if result.orphaned_folders.length === 0}
        <p class="empty-msg">No unmatched application leftover folders detected.</p>
      {:else}
        <div class="list">
          {#each result.orphaned_folders as item (item.path)}
            <label class="item-row {selectedPaths.has(item.path) ? 'selected' : ''}">
              <input
                type="checkbox"
                checked={selectedPaths.has(item.path)}
                onchange={() => togglePath(item.path)}
              />
              <div class="item-main">
                <div class="item-top">
                  <span class="item-name">{item.name}</span>
                  <span class="badge {item.confidence === 'High' ? 'high' : 'med'}">
                    {item.confidence} Confidence
                  </span>
                  <span class="badge loc">{item.location}</span>
                </div>
                <span class="item-reason">{item.reason} • {item.file_count} files • Modified {formatDate(item.last_modified_unix)}</span>
                <code class="item-path">{item.path}</code>
              </div>
              <span class="item-size">{item.formatted_size}</span>
            </label>
          {/each}
        </div>
      {/if}
    </section>

    <!-- Stale Downloads -->
    <section class="panel">
      <div class="panel-head">
        <Download size={15} />
        <h3>Old Installers &amp; Archives in Downloads ({result.stale_downloads.length})</h3>
      </div>

      {#if result.stale_downloads.length === 0}
        <p class="empty-msg">No stale installers or archives older than {staleDays} days in Downloads.</p>
      {:else}
        <div class="list">
          {#each result.stale_downloads as dl (dl.path)}
            <label class="item-row {selectedPaths.has(dl.path) ? 'selected' : ''}">
              <input
                type="checkbox"
                checked={selectedPaths.has(dl.path)}
                onchange={() => togglePath(dl.path)}
              />
              <div class="item-main">
                <div class="item-top">
                  <span class="item-name">{dl.name}</span>
                  <span class="badge loc">{dl.extension}</span>
                </div>
                <span class="item-reason">{dl.age_days} days old</span>
              </div>
              <span class="item-size">{dl.formatted_size}</span>
            </label>
          {/each}
        </div>
      {/if}
    </section>
  {/if}
</div>

<ConfirmModal
  open={Boolean(confirmMode)}
  title={confirmMode === 'permanent' ? 'Permanently Delete Selected Items?' : 'Move Selected Items to Recycle Bin?'}
  message={`${selectedPaths.size} item${selectedPaths.size === 1 ? '' : 's'} totaling ${formatBytes(selectedBytes)} will be ${confirmMode === 'permanent' ? 'permanently deleted' : 'moved to the Recycle Bin'}.`}
  confirmLabel={confirmMode === 'permanent' ? 'Delete Permanently' : 'Move to Recycle Bin'}
  danger={confirmMode === 'permanent'}
  onCancel={() => (confirmMode = null)}
  onConfirm={() => executeDelete(confirmMode === 'permanent')}
/>

<style>
  .leftovers-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .controls-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 14px 16px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }

  .controls-copy {
    display: flex;
    align-items: flex-start;
    gap: 11px;
    flex: 1;
    min-width: 240px;
  }

  .controls-copy p {
    font-size: 12px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .controls-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .days-select {
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
  }

  .summary-bar {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 12px 15px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .summary-info {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 12.5px;
  }

  .action-btns {
    display: flex;
    gap: 8px;
  }

  .safety-note {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--amber-soft);
    border: 1px solid rgba(245, 158, 11, 0.3);
    border-radius: var(--radius-sm);
    padding: 9px 12px;
    font-size: 12px;
    color: #fcd34d;
  }

  .panel {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: hidden;
  }

  .panel-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 11px 15px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    font-size: 13px;
  }

  .panel-head h3 {
    font-size: 13px;
    font-weight: 700;
  }

  .empty-msg {
    padding: 20px 15px;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .list {
    display: flex;
    flex-direction: column;
  }

  .item-row {
    display: flex;
    align-items: flex-start;
    gap: 11px;
    padding: 10px 15px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    cursor: pointer;
  }

  .item-row:hover {
    background: var(--bg-card-hover);
  }

  .item-row.selected {
    background: rgba(59, 130, 246, 0.12);
  }

  .item-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .item-top {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }

  .item-name {
    font-size: 13px;
    font-weight: 700;
  }

  .badge {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: var(--radius-full);
  }

  .badge.high {
    background: var(--emerald-soft);
    color: #6ee7b7;
  }

  .badge.med {
    background: var(--amber-soft);
    color: #fcd34d;
  }

  .badge.loc {
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .item-reason {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .item-path {
    font-family: Consolas, monospace;
    font-size: 10.5px;
    color: var(--text-muted);
    word-break: break-all;
  }

  .item-size {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--cyan);
    flex-shrink: 0;
  }
</style>
