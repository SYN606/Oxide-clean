<script>
  import { PackageMinus, PackageX } from 'lucide-svelte';
  import UninstallerView from './UninstallerView.svelte';
  import LeftoversView from './LeftoversView.svelte';

  let { isAdmin = false, onDeleted, onToast, onStateUpdated } = $props();
  let activeSub = $state('uninstaller'); // 'uninstaller' | 'leftovers'
</script>

<div class="apps-hub">
  <div class="hub-tabs">
    <button
      type="button"
      class="hub-tab {activeSub === 'uninstaller' ? 'active' : ''}"
      onclick={() => (activeSub = 'uninstaller')}
    >
      <PackageMinus size={14} />
      <span>App Uninstaller &amp; Auto-Sweep</span>
    </button>
    <button
      type="button"
      class="hub-tab {activeSub === 'leftovers' ? 'active' : ''}"
      onclick={() => (activeSub = 'leftovers')}
    >
      <PackageX size={14} />
      <span>Orphaned Leftovers &amp; Old Installers</span>
    </button>
  </div>

  {#if activeSub === 'uninstaller'}
    <UninstallerView {isAdmin} {onDeleted} {onToast} />
  {:else}
    <LeftoversView {onDeleted} {onToast} {onStateUpdated} />
  {/if}
</div>

<style>
  .apps-hub {
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100%;
    min-height: 0;
  }

  .hub-tabs {
    display: inline-flex;
    gap: 6px;
    padding: 4px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    align-self: flex-start;
    flex-wrap: wrap;
  }

  .hub-tab {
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
    transition: all 0.15s ease;
  }

  .hub-tab:hover {
    color: var(--text-main);
    background: rgba(255, 255, 255, 0.04);
  }

  .hub-tab.active {
    background: var(--primary);
    color: #fff;
    box-shadow: 0 0 12px var(--accent-glow);
  }
</style>
