<script>
  import { FolderTree, FolderSearch, Copy, PackageX } from 'lucide-svelte';
  import FolderAnalyzerView from './FolderAnalyzerView.svelte';
  import LargeFilesView from './LargeFilesView.svelte';
  import DuplicatesView from './DuplicatesView.svelte';
  import LeftoversView from './LeftoversView.svelte';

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
    { id: 'leftovers', label: 'App Leftovers', icon: PackageX },
  ];
</script>

<div class="storage-hub">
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
  {:else if subTab === 'duplicates'}
    <DuplicatesView
      {drives}
      {analyzerProgress}
      onDeleted={onFilesDeleted}
      {onToast}
    />
  {:else}
    <LeftoversView onDeleted={onFilesDeleted} {onToast} />
  {/if}
</div>

<style>
  .storage-hub {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .sub-nav {
    display: none;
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

  @media (max-width: 980px) {
    .sub-nav {
      display: flex;
    }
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
    box-shadow: 0 0 12px rgba(59, 130, 246, 0.25);
  }
</style>
