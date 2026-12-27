<script>
  import {
    Copy,
    HardDrive,
    RefreshCw,
    RotateCcw,
    Trash2,
    X,
    CheckSquare,
  } from 'lucide-svelte';
  import { callBackend, formatBytes, formatDate } from '../lib/tauri.js';
  import ConfirmModal from './ConfirmModal.svelte';

  let { drives = [], analyzerProgress = null, onDeleted, onToast } = $props();

  let targetPath = $state('C:\\');
  let minSizeKb = $state(512);
  let isScanning = $state(false);
  let isDeleting = $state(false);
  let result = $state(null);
  let selectedPaths = $state(new Set());
  let confirmMode = $state(null);

  $effect(() => {
    if (drives.length > 0 && !targetPath) {
      targetPath = drives[0].drive;
    }
  });

  let selectedBytes = $derived.by(() => {
    if (!result) return 0;
    let sum = 0;
    for (const g of result.groups) {
      for (const f of g.files) {
        if (selectedPaths.has(f.path)) sum += g.size_bytes;
      }
    }
    return sum;
  });

  async function startScan() {
    if (!targetPath.trim() || isScanning) return;
    isScanning = true;
    selectedPaths = new Set();
    try {
      result = await callBackend('scan_duplicate_files', {
        rootPath: targetPath.trim(),
        minSizeKb: Number(minSizeKb) || 512,
      });
    } catch (err) {
      onToast?.('error', `Duplicate scan failed: ${err}`);
    } finally {
      isScanning = false;
    }
  }

  function selectAllCopiesExceptOldest() {
    if (!result) return;
    const next = new Set();
    for (const g of result.groups) {
      // Files are sorted oldest -> newest; keep index 0
      for (let i = 1; i < g.files.length; i++) {
        next.add(g.files[i].path);
      }
    }
    selectedPaths = next;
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
        label: permanent ? 'Duplicate Files (Permanent)' : 'Duplicate Files (Recycled)',
      });
      if (result) {
        const deleted = new Set(targets);
        const groups = result.groups
          .map((g) => {
            const files = g.files.filter((f) => !deleted.has(f.path));
            const wasted = files.length > 1 ? g.size_bytes * (files.length - 1) : 0;
            return {
              ...g,
              files,
              wasted_bytes: wasted,
              formatted_wasted: formatBytes(wasted),
            };
          })
          .filter((g) => g.files.length > 1);
        const totalWasted = groups.reduce((s, g) => s + g.wasted_bytes, 0);
        result = {
          ...result,
          groups,
          total_wasted_bytes: totalWasted,
          formatted_wasted: formatBytes(totalWasted),
        };
      }
      selectedPaths = new Set();
      onDeleted?.(res);
    } catch (err) {
      onToast?.('error', `Delete failed: ${err}`);
    } finally {
      isDeleting = false;
    }
  }
</script>

<div class="dup-view">
  <div class="controls-card">
    <div class="row">
      {#each drives as d}
        <button
          type="button"
          class="chip-btn {targetPath === d.drive ? 'active' : ''}"
          onclick={() => (targetPath = d.drive)}
        >
          <HardDrive size={13} />
          <span>{d.drive}</span>
        </button>
      {/each}

      <input type="text" class="path-input" bind:value={targetPath} placeholder="Path to scan" />

      <select class="size-select" bind:value={minSizeKb}>
        <option value={100}>100 KB+</option>
        <option value={512}>512 KB+</option>
        <option value={1024}>1 MB+</option>
        <option value={10240}>10 MB+</option>
      </select>

      {#if isScanning}
        <button type="button" class="btn btn-amber" onclick={() => callBackend('cancel_operation')}>
          <X size={15} />
          <span>Stop</span>
        </button>
      {:else}
        <button type="button" class="btn btn-primary" onclick={startScan}>
          <Copy size={15} />
          <span>Find Duplicates</span>
        </button>
      {/if}
    </div>
  </div>

  <div class="status-strip">
    {#if isScanning}
      <RefreshCw size={16} class="spin text-primary" />
      <div class="strip-copy">
        <strong>
          {analyzerProgress?.phase || 'Scanning'} ({analyzerProgress?.processed?.toLocaleString() || 0})
        </strong>
        <span class="sub">{analyzerProgress?.current_path || targetPath}</span>
      </div>
    {:else if result}
      <Copy size={16} class="text-cyan" />
      <div class="strip-copy">
        <strong>
          {result.groups.length} duplicate sets found — {result.formatted_wasted} wasted
        </strong>
        <span class="sub">
          Checked {result.scanned_files.toLocaleString()} files using size + 16KB header + full content hash.
        </span>
      </div>

      {#if result.groups.length > 0}
        <div class="dup-actions">
          <button type="button" class="btn btn-ghost btn-sm" onclick={selectAllCopiesExceptOldest}>
            <CheckSquare size={13} />
            <span>Select Extra Copies</span>
          </button>
          {#if selectedPaths.size > 0}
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
              <span>Delete</span>
            </button>
          {/if}
        </div>
      {/if}
    {:else}
      <Copy size={16} class="text-muted" />
      <div class="strip-copy">
        <strong>Duplicate File Finder</strong>
        <span class="sub">Locate exact duplicate files by content hash across Downloads, Documents, or any drive.</span>
      </div>
    {/if}
  </div>

  {#if result && result.groups.length > 0}
    <div class="groups-list">
      {#each result.groups as group (group.hash_key)}
        <div class="group-card">
          <div class="group-head">
            <span class="group-title">
              {group.files[0].name} ({group.files.length} identical copies)
            </span>
            <span class="group-wasted">
              {group.formatted_size} each • {group.formatted_wasted} recoverable
            </span>
          </div>
          <div class="group-files">
            {#each group.files as f, idx (f.path)}
              <label class="dup-file-row {selectedPaths.has(f.path) ? 'checked' : ''}">
                <input
                  type="checkbox"
                  checked={selectedPaths.has(f.path)}
                  onchange={() => togglePath(f.path)}
                />
                <div class="dup-file-info">
                  <span class="dup-name">
                    {f.name}
                    {#if idx === 0}
                      <span class="oldest-tag">Oldest</span>
                    {/if}
                  </span>
                  <span class="dup-dir">{f.directory}</span>
                </div>
                <span class="dup-date">{formatDate(f.modified_unix)}</span>
              </label>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {:else if result}
    <div class="empty-box">
      <Copy size={28} />
      <p>No duplicate files found matching the current threshold.</p>
    </div>
  {/if}
</div>

<ConfirmModal
  open={Boolean(confirmMode)}
  title={confirmMode === 'permanent' ? 'Permanently Delete Duplicates?' : 'Move Duplicates to Recycle Bin?'}
  message={`${selectedPaths.size} duplicate file${selectedPaths.size === 1 ? '' : 's'} totaling ${formatBytes(selectedBytes)} will be ${confirmMode === 'permanent' ? 'permanently deleted' : 'moved to the Recycle Bin'}.`}
  confirmLabel={confirmMode === 'permanent' ? 'Delete Permanently' : 'Move to Recycle Bin'}
  danger={confirmMode === 'permanent'}
  onCancel={() => (confirmMode = null)}
  onConfirm={() => executeDelete(confirmMode === 'permanent')}
/>

<style>
  .dup-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .controls-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 13px 14px;
  }

  .row {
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
    min-width: 190px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .size-select {
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
  }

  .status-strip {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 12px 15px;
    display: flex;
    align-items: center;
    gap: 11px;
    flex-wrap: wrap;
  }

  .strip-copy {
    flex: 1;
    min-width: 220px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12.5px;
  }

  .sub {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .dup-actions {
    display: flex;
    gap: 7px;
    flex-wrap: wrap;
  }

  .groups-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .group-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: hidden;
  }

  .group-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    font-size: 12.5px;
    flex-wrap: wrap;
  }

  .group-title {
    font-weight: 700;
  }

  .group-wasted {
    color: var(--cyan);
    font-weight: 700;
    font-size: 12px;
  }

  .group-files {
    display: flex;
    flex-direction: column;
  }

  .dup-file-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    cursor: pointer;
  }

  .dup-file-row:hover {
    background: var(--bg-card-hover);
  }

  .dup-file-row.checked {
    background: rgba(59, 130, 246, 0.11);
  }

  .dup-file-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .dup-name {
    font-size: 12.5px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .oldest-tag {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: var(--emerald-soft);
    color: #6ee7b7;
  }

  .dup-dir {
    font-size: 11px;
    color: var(--text-muted);
    font-family: Consolas, monospace;
    word-break: break-all;
  }

  .dup-date {
    font-size: 11px;
    color: var(--text-secondary);
    flex-shrink: 0;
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
</style>
