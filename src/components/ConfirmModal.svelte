<script>
  import { AlertTriangle, Trash2, X } from 'lucide-svelte';
  import { formatBytes } from '../lib/tauri.js';

  let {
    open = false,
    selectedItems = [],
    title = 'Confirm Cleanup',
    message = '',
    confirmLabel = 'Confirm',
    danger = true,
    onCancel,
    onConfirm,
  } = $props();

  let totalBytes = $derived(selectedItems.reduce((acc, i) => acc + i.total_bytes, 0));
  let totalFiles = $derived(selectedItems.reduce((acc, i) => acc + i.file_count, 0));
  let hasSpecial = $derived(selectedItems.some((i) => i.is_special));
</script>

{#if open}
  <div class="modal-backdrop" onclick={onCancel} role="presentation">
    <div
      class="modal-dialog"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && onCancel()}
      role="dialog"
      aria-modal="true"
    >
      <div class="modal-header">
        <div class="modal-title-wrap">
          {#if danger}
            <AlertTriangle size={18} class="text-rose" />
          {:else}
            <Trash2 size={18} class="text-primary" />
          {/if}
          <h2>{title}</h2>
        </div>
        <button type="button" class="close-btn" onclick={onCancel} aria-label="Close">
          <X size={18} />
        </button>
      </div>

      <div class="modal-body">
        {#if selectedItems.length > 0}
          <p class="modal-lead">
            You are about to remove <strong>{totalFiles.toLocaleString()}</strong> files (~<strong>{formatBytes(totalBytes)}</strong>) across {selectedItems.length} categories:
          </p>

          <div class="modal-list">
            {#each selectedItems as item (item.id)}
              <div class="modal-row">
                <span>{item.name} ({item.file_count.toLocaleString()} items)</span>
                <strong>{item.formatted_size}</strong>
              </div>
            {/each}
          </div>

          {#if hasSpecial}
            <div class="modal-warning">
              <AlertTriangle size={15} />
              <span>
                Special items (such as Recycle Bin or Windows.old) are selected and will be permanently emptied.
              </span>
            </div>
          {/if}

          <p class="modal-note">
            Bookmarks, saved logins, and personal documents are untouched. Files locked by open apps will be safely skipped.
          </p>
        {:else}
          <p class="modal-lead">{message}</p>
        {/if}
      </div>

      <div class="modal-footer">
        <button type="button" class="btn btn-ghost" onclick={onCancel}>Cancel</button>
        <button
          type="button"
          class="btn {danger ? 'btn-danger' : 'btn-primary'}"
          onclick={onConfirm}
        >
          <Trash2 size={14} />
          <span>
            {selectedItems.length > 0 ? `Delete Selected (${formatBytes(totalBytes)})` : confirmLabel}
          </span>
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(5, 9, 18, 0.78);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 200;
    padding: 20px;
  }

  .modal-dialog {
    width: 100%;
    max-width: 500px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: 0 22px 50px rgba(0, 0, 0, 0.55);
    overflow: hidden;
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 15px 18px;
    border-bottom: 1px solid var(--border);
  }

  .modal-title-wrap {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  .modal-title-wrap :global(.text-rose) {
    color: var(--rose);
  }

  .modal-title-wrap :global(.text-primary) {
    color: var(--primary);
  }

  .modal-title-wrap h2 {
    font-size: 15.5px;
    font-weight: 700;
  }

  .close-btn {
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
  }

  .close-btn:hover {
    color: var(--text-main);
  }

  .modal-body {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .modal-lead {
    font-size: 13px;
    color: var(--text-secondary);
    line-height: 1.5;
  }

  .modal-list {
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 6px;
    max-height: 220px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .modal-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    background: rgba(255, 255, 255, 0.02);
    font-size: 12px;
  }

  .modal-row strong {
    color: var(--cyan);
    flex-shrink: 0;
  }

  .modal-warning {
    display: flex;
    align-items: center;
    gap: 9px;
    background: var(--rose-soft);
    border: 1px solid rgba(244, 63, 94, 0.35);
    border-radius: var(--radius-sm);
    padding: 9px 12px;
    font-size: 12px;
    color: #fda4af;
  }

  .modal-note {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .modal-footer {
    padding: 13px 18px;
    border-top: 1px solid var(--border);
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
