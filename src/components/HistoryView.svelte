<script>
  import { History, HardDrive, Trash2, CheckCircle2, FileCheck2 } from 'lucide-svelte';
  import { formatBytes, formatDate } from '../lib/tauri.js';

  let { persistedState, onClearHistory } = $props();
</script>

<div class="history-view">
  <div class="stats-grid">
    <div class="stat-card">
      <div class="stat-icon cyan">
        <HardDrive size={20} />
      </div>
      <div>
        <span class="stat-label">Total Space Recovered</span>
        <strong class="stat-val">{formatBytes(persistedState.total_bytes_freed_ever)}</strong>
      </div>
    </div>

    <div class="stat-card">
      <div class="stat-icon emerald">
        <FileCheck2 size={20} />
      </div>
      <div>
        <span class="stat-label">Total Files Cleaned</span>
        <strong class="stat-val">
          {(persistedState.total_files_removed_ever || 0).toLocaleString()}
        </strong>
      </div>
    </div>

    <div class="stat-card">
      <div class="stat-icon blue">
        <History size={20} />
      </div>
      <div>
        <span class="stat-label">Cleanup Sessions</span>
        <strong class="stat-val">{persistedState.history.length}</strong>
      </div>
    </div>
  </div>

  <div class="history-panel">
    <div class="panel-header">
      <h3>Recent Cleanup Log</h3>
      {#if persistedState.history.length > 0}
        <button type="button" class="btn btn-ghost btn-sm" onclick={onClearHistory}>
          <Trash2 size={13} />
          <span>Clear Log</span>
        </button>
      {/if}
    </div>

    {#if persistedState.history.length === 0}
      <div class="empty-history">
        <History size={28} />
        <p>No cleanup sessions recorded yet. Run a cleanup to start tracking recovered space.</p>
      </div>
    {:else}
      <div class="history-list">
        {#each persistedState.history as entry (entry.id)}
          <div class="history-row">
            <div class="row-icon">
              <CheckCircle2 size={16} />
            </div>
            <div class="row-body">
              <div class="row-top">
                <span class="row-title">{entry.action}</span>
                <span class="row-size">{entry.formatted_freed}</span>
              </div>
              <div class="row-meta">
                <span>{formatDate(entry.timestamp_unix)}</span>
                <span>•</span>
                <span>{entry.files_removed.toLocaleString()} files removed</span>
                {#if entry.files_skipped > 0}
                  <span>•</span>
                  <span>{entry.files_skipped.toLocaleString()} skipped</span>
                {/if}
              </div>
              {#if entry.items && entry.items.length > 0}
                <div class="row-tags">
                  {#each entry.items as itemName}
                    <span class="tag">{itemName}</span>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .history-view {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .stats-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 12px;
  }

  .stat-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 15px 16px;
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .stat-icon {
    width: 42px;
    height: 42px;
    border-radius: var(--radius-md);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .stat-icon.cyan {
    background: rgba(6, 182, 212, 0.14);
    color: var(--cyan);
  }

  .stat-icon.emerald {
    background: var(--emerald-soft);
    color: var(--emerald);
  }

  .stat-icon.blue {
    background: var(--primary-soft);
    color: var(--primary);
  }

  .stat-label {
    display: block;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .stat-val {
    font-size: 19px;
    font-weight: 800;
    color: var(--text-main);
  }

  .history-panel {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: hidden;
  }

  .panel-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 13px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .panel-header h3 {
    font-size: 13.5px;
    font-weight: 700;
  }

  .empty-history {
    padding: 46px 20px;
    text-align: center;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    font-size: 13px;
  }

  .history-list {
    display: flex;
    flex-direction: column;
  }

  .history-row {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 13px 16px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
  }

  .row-icon {
    margin-top: 2px;
    color: var(--emerald);
    flex-shrink: 0;
  }

  .row-body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .row-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .row-title {
    font-size: 13px;
    font-weight: 700;
  }

  .row-size {
    font-size: 13px;
    font-weight: 700;
    color: var(--cyan);
  }

  .row-meta {
    display: flex;
    gap: 8px;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .row-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 2px;
  }

  .tag {
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-secondary);
  }
</style>
