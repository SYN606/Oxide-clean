<script>
  import {
    FolderSearch,
    HardDrive,
    Trash2,
    RotateCcw,
    FileArchive,
    X,
    RefreshCw,
  } from 'lucide-svelte';
  import { callBackend, formatBytes, formatDate } from '../lib/tauri.js';
  import ConfirmModal from './ConfirmModal.svelte';

  let {
    drives = [],
    defaultMinMb = 100,
    largeScanProgress = null,
    onFilesDeleted,
    onToast,
  } = $props();

  let targetPath = $state('C:\\');
  let minSizeMb = $state(100);
  let isScanning = $state(false);
  let isDeleting = $state(false);
  let scanResult = $state(null);
  let selectedPaths = $state(new Set());
  let confirmDeleteMode = $state(null); // null | 'recycle' | 'permanent'

  $effect(() => {
    if (drives.length > 0 && !targetPath) {
      targetPath = drives[0].drive;
    }
  });

  $effect(() => {
    if (defaultMinMb) {
      minSizeMb = defaultMinMb;
    }
  });

  let selectedBytes = $derived.by(() => {
    if (!scanResult) return 0;
    return scanResult.files
      .filter((f) => selectedPaths.has(f.path))
      .reduce((acc, f) => acc + f.size_bytes, 0);
  });

  async function startLargeScan() {
    if (!targetPath.trim() || isScanning) return;
    isScanning = true;
    selectedPaths = new Set();
    try {
      const res = await callBackend('scan_large_files', {
        rootPath: targetPath.trim(),
        minSizeMb: Number(minSizeMb) || 100,
      });
      scanResult = res;
    } catch (err) {
      onToast?.('error', `Large file scan failed: ${err}`);
    } finally {
      isScanning = false;
    }
  }

  async function cancelScan() {
    await callBackend('cancel_operation');
  }

  function toggleFile(path) {
    const next = new Set(selectedPaths);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    selectedPaths = next;
  }

  async function executeDelete(permanent) {
    confirmDeleteMode = null;
    const targets = Array.from(selectedPaths);
    if (targets.length === 0) return;

    isDeleting = true;
    try {
      const res = await callBackend('delete_large_files', {
        paths: targets,
        permanent,
      });
      if (scanResult) {
        const deletedSet = new Set(targets);
        const remaining = scanResult.files.filter((f) => !deletedSet.has(f.path));
        scanResult = {
          ...scanResult,
          files: remaining,
          total_matched_bytes: remaining.reduce((s, f) => s + f.size_bytes, 0),
          formatted_total: formatBytes(remaining.reduce((s, f) => s + f.size_bytes, 0)),
        };
      }
      selectedPaths = new Set();
      onFilesDeleted?.(res);
    } catch (err) {
      onToast?.('error', `Delete failed: ${err}`);
    } finally {
      isDeleting = false;
    }
  }
</script>

<div class="large-view">
  <!-- Controls -->
  <div class="finder-bar">
    <div class="drive-picker">
      <span class="field-label">Target Drive or Path</span>
      <div class="drive-chips">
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
        <input
          type="text"
          class="path-input"
          bind:value={targetPath}
          placeholder="e.g. C:\Users\Name\Downloads"
        />
      </div>
    </div>

    <div class="threshold-box">
      <span class="field-label">Min Size</span>
      <select class="size-select" bind:value={minSizeMb}>
        <option value={50}>50 MB+</option>
        <option value={100}>100 MB+</option>
        <option value={250}>250 MB+</option>
        <option value={500}>500 MB+</option>
        <option value={1024}>1 GB+</option>
      </select>
    </div>

    <div class="scan-action">
      {#if isScanning}
        <button type="button" class="btn btn-amber" onclick={cancelScan}>
          <X size={15} />
          <span>Stop Scan</span>
        </button>
      {:else}
        <button type="button" class="btn btn-primary" onclick={startLargeScan}>
          <FolderSearch size={15} />
          <span>Find Large Files</span>
        </button>
      {/if}
    </div>
  </div>

  <!-- Info / Progress Strip -->
  <div class="info-strip">
    {#if isScanning}
      <RefreshCw size={16} class="spin text-primary" />
      <div class="strip-text">
        <strong>
          Scanning {targetPath}
          {#if largeScanProgress}
            — {largeScanProgress.scanned_files.toLocaleString()} files checked ({largeScanProgress.matches_found} large files found)
          {/if}
        </strong>
        {#if largeScanProgress?.current_path}
          <span class="sub-path">{largeScanProgress.current_path}</span>
        {/if}
      </div>
    {:else if scanResult}
      <FileArchive size={16} class="text-cyan" />
      <div class="strip-text">
        <strong>
          Found {scanResult.files.length} large files totaling {scanResult.formatted_total}
        </strong>
        <span class="sub-path">
          Scanned {scanResult.scanned_files.toLocaleString()} user files (OS &amp; Program Files folders safely excluded).
        </span>
      </div>

      {#if selectedPaths.size > 0}
        <div class="delete-actions">
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            disabled={isDeleting}
            onclick={() => (confirmDeleteMode = 'recycle')}
          >
            <RotateCcw size={13} />
            <span>Recycle ({formatBytes(selectedBytes)})</span>
          </button>
          <button
            type="button"
            class="btn btn-danger btn-sm"
            disabled={isDeleting}
            onclick={() => (confirmDeleteMode = 'permanent')}
          >
            <Trash2 size={13} />
            <span>Delete Permanently</span>
          </button>
        </div>
      {/if}
    {:else}
      <FolderSearch size={16} class="text-muted" />
      <div class="strip-text">
        <strong>Large File Analyzer</strong>
        <span class="sub-path">
          Locate oversized installers, ISOs, archives, and recordings across any Windows drive.
        </span>
      </div>
    {/if}
  </div>

  <!-- Results Table -->
  {#if scanResult && scanResult.files.length > 0}
    <div class="files-table-wrap">
      <table class="files-table">
        <thead>
          <tr>
            <th style="width: 36px;"></th>
            <th>File Name &amp; Directory</th>
            <th style="width: 90px;">Type</th>
            <th style="width: 165px;">Modified</th>
            <th style="width: 105px; text-align: right;">Size</th>
          </tr>
        </thead>
        <tbody>
          {#each scanResult.files as file (file.path)}
            <tr
              class={selectedPaths.has(file.path) ? 'selected-row' : ''}
              onclick={() => toggleFile(file.path)}
            >
              <td>
                <input
                  type="checkbox"
                  checked={selectedPaths.has(file.path)}
                  onclick={(e) => {
                    e.stopPropagation();
                    toggleFile(file.path);
                  }}
                />
              </td>
              <td>
                <div class="file-name">{file.name}</div>
                <div class="file-dir">{file.directory}</div>
              </td>
              <td><span class="ext-pill">{file.extension}</span></td>
              <td class="date-cell">{formatDate(file.modified_unix)}</td>
              <td class="size-cell">{file.formatted_size}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else if scanResult && scanResult.files.length === 0}
    <div class="empty-large">
      <FileArchive size={28} />
      <p>No files larger than {minSizeMb} MB were found in {targetPath}.</p>
    </div>
  {/if}
</div>

<ConfirmModal
  open={Boolean(confirmDeleteMode)}
  title={confirmDeleteMode === 'permanent' ? 'Permanently Delete Selected Files?' : 'Move Selected Files to Recycle Bin?'}
  message={`${selectedPaths.size} file${selectedPaths.size === 1 ? '' : 's'} totaling ${formatBytes(selectedBytes)} will be ${confirmDeleteMode === 'permanent' ? 'permanently removed from disk' : 'moved to the Windows Recycle Bin'}.`}
  confirmLabel={confirmDeleteMode === 'permanent' ? 'Delete Permanently' : 'Move to Recycle Bin'}
  danger={confirmDeleteMode === 'permanent'}
  onCancel={() => (confirmDeleteMode = null)}
  onConfirm={() => executeDelete(confirmDeleteMode === 'permanent')}
/>

<style>
  .large-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .finder-bar {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 14px;
    display: flex;
    align-items: flex-end;
    gap: 12px;
    flex-wrap: wrap;
  }

  .drive-picker {
    flex: 1;
    min-width: 260px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.4px;
    color: var(--text-muted);
  }

  .drive-chips {
    display: flex;
    align-items: center;
    gap: 6px;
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
    min-width: 180px;
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .path-input:focus {
    border-color: var(--primary);
  }

  .threshold-box {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .size-select {
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .info-strip {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .strip-text {
    flex: 1;
    min-width: 220px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12.5px;
  }

  .sub-path {
    font-size: 11.5px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 520px;
  }

  .delete-actions {
    display: flex;
    gap: 8px;
  }

  .files-table-wrap {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: auto;
    max-height: clamp(220px, 55vh, 660px);
  }

  .files-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }

  .files-table th {
    position: sticky;
    top: 0;
    background: var(--bg-surface);
    text-align: left;
    padding: 10px 12px;
    font-size: 11px;
    text-transform: uppercase;
    color: var(--text-muted);
    border-bottom: 1px solid var(--border);
  }

  .files-table td {
    padding: 9px 12px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    vertical-align: middle;
  }

  .files-table tbody tr {
    cursor: pointer;
  }

  .files-table tbody tr:hover {
    background: var(--bg-card-hover);
  }

  .files-table tbody tr.selected-row {
    background: rgba(59, 130, 246, 0.12);
  }

  .file-name {
    font-weight: 600;
    color: var(--text-main);
  }

  .file-dir {
    font-size: 11px;
    color: var(--text-muted);
    font-family: Consolas, monospace;
    word-break: break-all;
  }

  .ext-pill {
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .date-cell {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .size-cell {
    text-align: right;
    font-weight: 700;
    color: var(--cyan);
  }

  .empty-large {
    padding: 50px 20px;
    text-align: center;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
</style>
