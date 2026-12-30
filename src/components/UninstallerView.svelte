<script>
  import { onMount, tick } from 'svelte';
  import {
    PackageMinus,
    Search,
    RefreshCw,
    Trash2,
    Folder,
    KeyRound,
    AlertTriangle,
    CheckCircle2,
  } from 'lucide-svelte';
  import { callBackend } from '../lib/tauri.js';

  let { isAdmin = false, onDeleted, onToast } = $props();

  let apps = $state([]);
  let loadingApps = $state(false);
  let searchQuery = $state('');
  let selectedAppIds = $state(new Set());
  let busyAppId = $state('');
  let busyLabel = $state('');
  let isBatchRunning = $state(false);
  let appsListEl = $state(null);

  // Right-hand panel state: list of auto-clean reports (1 or many), or a read-only preview scan
  let uninstallReports = $state([]);
  let previewSweep = $state(null);

  let filteredApps = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return apps.filter(
      (a) =>
        !q ||
        a.name.toLowerCase().includes(q) ||
        a.publisher.toLowerCase().includes(q) ||
        (a.description && a.description.toLowerCase().includes(q))
    );
  });

  let allVisibleSelected = $derived(
    filteredApps.length > 0 && filteredApps.every((a) => selectedAppIds.has(a.id))
  );

  async function loadApps() {
    if (loadingApps) return;
    const savedScroll = appsListEl ? appsListEl.scrollTop : 0;
    loadingApps = true;
    try {
      apps = (await callBackend('get_installed_apps')) || [];
      await tick();
      if (appsListEl) appsListEl.scrollTop = savedScroll;
    } catch (err) {
      onToast?.('error', `Failed to load installed apps: ${err}`);
    } finally {
      loadingApps = false;
    }
  }

  function toggleAppSelect(id) {
    const next = new Set(selectedAppIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedAppIds = next;
  }

  function toggleSelectAllVisible() {
    const next = new Set(selectedAppIds);
    if (allVisibleSelected) {
      for (const a of filteredApps) next.delete(a.id);
    } else {
      for (const a of filteredApps) next.add(a.id);
    }
    selectedAppIds = next;
  }

  async function uninstallSingleApp(app) {
    const savedScroll = appsListEl ? appsListEl.scrollTop : 0;
    const res = await callBackend('uninstall_app_and_auto_clean', {
      appId: app.id,
      uninstallString: app.uninstall_string,
      appName: app.name,
      publisher: app.publisher,
      installLocation: app.install_location,
    });

    if (res?.uninstalled) {
      // Remove in-place without reloading the entire list or resetting scroll
      apps = apps.filter((a) => a.id !== app.id);
      const nextSel = new Set(selectedAppIds);
      nextSel.delete(app.id);
      selectedAppIds = nextSel;

      if (res.files_removed > 0 || res.bytes_freed > 0) {
        onDeleted?.({
          files_removed: res.files_removed,
          bytes_freed: res.bytes_freed,
          formatted_freed: res.formatted_freed,
        });
      }
      await tick();
      if (appsListEl) appsListEl.scrollTop = savedScroll;
    }
    return res;
  }

  async function handleUninstallAndAutoClean(app) {
    if (busyAppId || isBatchRunning) return;
    busyAppId = app.id;
    busyLabel = 'Uninstalling...';
    uninstallReports = [];
    previewSweep = null;
    try {
      const res = await uninstallSingleApp(app);
      uninstallReports = res ? [res] : [];
      if (res?.uninstalled) {
        onToast?.('success', res.message);
      } else {
        onToast?.('info', res?.message || 'App was not uninstalled. No entries were deleted.');
      }
    } catch (err) {
      onToast?.('error', String(err));
    } finally {
      busyAppId = '';
      busyLabel = '';
    }
  }

  async function handleBatchUninstall() {
    if (isBatchRunning || busyAppId || selectedAppIds.size === 0) return;
    const targets = apps.filter((a) => selectedAppIds.has(a.id));
    if (targets.length === 0) return;

    isBatchRunning = true;
    uninstallReports = [];
    previewSweep = null;
    let successCount = 0;

    try {
      for (const app of targets) {
        busyAppId = app.id;
        busyLabel = 'Uninstalling...';
        try {
          const res = await uninstallSingleApp(app);
          if (res) {
            uninstallReports = [...uninstallReports, res];
            if (res.uninstalled) successCount++;
          }
        } catch (err) {
          uninstallReports = [
            ...uninstallReports,
            {
              app_name: app.name,
              uninstalled: false,
              message: String(err),
              files_removed: 0,
              bytes_freed: 0,
              formatted_freed: '0 B',
              registry_keys_removed: 0,
              removed_paths: [],
              removed_registry_keys: [],
            },
          ];
        }
      }
      onToast?.(
        successCount > 0 ? 'success' : 'info',
        `Uninstalled & cleaned ${successCount} of ${targets.length} selected app(s).`
      );
    } finally {
      busyAppId = '';
      busyLabel = '';
      isBatchRunning = false;
    }
  }

  async function handlePreviewScan(app) {
    if (busyAppId || isBatchRunning) return;
    busyAppId = app.id;
    busyLabel = 'Scanning...';
    uninstallReports = [];
    previewSweep = null;
    try {
      previewSweep = await callBackend('scan_app_deep_leftovers', {
        appId: app.id,
        appName: app.name,
        publisher: app.publisher,
        installLocation: app.install_location,
      });
    } catch (err) {
      onToast?.('error', String(err));
    } finally {
      busyAppId = '';
      busyLabel = '';
    }
  }

  onMount(() => {
    loadApps();
  });
</script>

<div class="uninstaller-page">
  <div class="controls-card">
    <div class="controls-copy">
      <PackageMinus size={18} class="icon-cyan" />
      <div>
        <strong>Deep App Uninstaller &amp; Auto-Sweeper</strong>
        <p>
          Select one or multiple apps to uninstall and automatically remove leftover files and Windows Registry entries only after uninstall succeeds.
        </p>
      </div>
    </div>

    <div class="controls-actions">
      <div class="search-box">
        <Search size={14} class="search-icon" />
        <input type="text" placeholder="Search installed apps..." bind:value={searchQuery} />
      </div>
      {#if selectedAppIds.size > 0}
        <button
          type="button"
          class="btn btn-danger btn-sm"
          disabled={isBatchRunning || Boolean(busyAppId)}
          onclick={handleBatchUninstall}
        >
          <Trash2 size={13} />
          <span>
            {isBatchRunning
              ? 'Uninstalling...'
              : `Uninstall Selected (${selectedAppIds.size})`}
          </span>
        </button>
      {/if}
      <button type="button" class="btn btn-ghost btn-sm" disabled={loadingApps} onclick={loadApps}>
        <RefreshCw size={14} class={loadingApps ? 'spin' : ''} />
        <span>Refresh</span>
      </button>
    </div>
  </div>

  {#if !isAdmin}
    <div class="warn-strip">
      <AlertTriangle size={14} />
      <span>Administrator privileges are recommended to delete HKLM registry keys and Program Files leftovers.</span>
    </div>
  {/if}

  <div class="uninstaller-layout {uninstallReports.length > 0 || previewSweep ? 'has-panel' : ''}">
    <section class="apps-panel">
      <div class="panel-head">
        <div class="panel-head-left">
          <input
            type="checkbox"
            checked={allVisibleSelected}
            disabled={filteredApps.length === 0 || isBatchRunning}
            onchange={toggleSelectAllVisible}
            title="Select or deselect all visible apps"
          />
          <strong>Installed Applications ({filteredApps.length})</strong>
        </div>
        {#if selectedAppIds.size > 0}
          <span class="sel-pill">{selectedAppIds.size} selected</span>
        {/if}
      </div>

      <div class="apps-list" bind:this={appsListEl}>
        {#if loadingApps && apps.length === 0}
          <p class="empty-msg">Reading Windows Uninstall registry &amp; app icons...</p>
        {:else if filteredApps.length === 0}
          <p class="empty-msg">No installed applications match your search.</p>
        {:else}
          {#each filteredApps as app (app.id)}
            <div class="app-row {selectedAppIds.has(app.id) ? 'checked' : ''}">
              <input
                type="checkbox"
                checked={selectedAppIds.has(app.id)}
                disabled={isBatchRunning}
                onchange={() => toggleAppSelect(app.id)}
              />

              <div class="app-logo-box">
                {#if app.icon_data_url}
                  <img src={app.icon_data_url} alt="" class="app-logo" />
                {:else}
                  <PackageMinus size={18} class="icon-muted" />
                {/if}
              </div>

              <div class="app-info">
                <div class="app-title-line">
                  <strong>{app.name}</strong>
                  {#if app.version}
                    <span class="ver-tag">v{app.version}</span>
                  {/if}
                </div>
                <span class="app-pub">{app.publisher || 'Unknown publisher'}</span>
                {#if app.description}
                  <p class="app-desc">{app.description}</p>
                {/if}
              </div>

              <div class="app-btns">
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  disabled={Boolean(busyAppId) || isBatchRunning}
                  onclick={() => handlePreviewScan(app)}
                  title="Preview files and registry keys associated with this app"
                >
                  <Search size={12} />
                  <span>{busyAppId === app.id && busyLabel === 'Scanning...' ? 'Scanning...' : 'Inspect'}</span>
                </button>
                <button
                  type="button"
                  class="btn btn-danger btn-sm"
                  disabled={Boolean(busyAppId) || isBatchRunning}
                  onclick={() => handleUninstallAndAutoClean(app)}
                >
                  <Trash2 size={12} />
                  <span>{busyAppId === app.id && busyLabel === 'Uninstalling...' ? 'Uninstalling...' : 'Uninstall'}</span>
                </button>
              </div>
            </div>
          {/each}
        {/if}
      </div>
    </section>

    {#if uninstallReports.length > 0}
      <section class="sweep-panel">
        <div class="sweep-head">
          <div class="sweep-title">
            <CheckCircle2 size={16} class="icon-emerald" />
            <div>
              <strong>Uninstall &amp; Auto-Clean Summary ({uninstallReports.length})</strong>
              <span>Entries are only deleted when the app is verified uninstalled.</span>
            </div>
          </div>
        </div>

        <div class="sweep-scroll">
          {#each uninstallReports as rep, idx (rep.app_name + idx)}
            <div class="rep-block">
              <div class="rep-header">
                {#if rep.uninstalled}
                  <CheckCircle2 size={14} class="icon-emerald" />
                {:else}
                  <AlertTriangle size={14} class="icon-amber" />
                {/if}
                <strong>{rep.app_name}</strong>
                <span class="loc-badge">{rep.uninstalled ? 'Cleaned' : 'Skipped / Not Uninstalled'}</span>
              </div>
              <p class="rep-msg">{rep.message}</p>

              {#if rep.uninstalled && rep.removed_paths.length > 0}
                <div class="sub-head">
                  <Folder size={13} />
                  <span>Removed Paths ({rep.removed_paths.length})</span>
                </div>
                <div class="sweep-list">
                  {#each rep.removed_paths as p (p)}
                    <div class="sweep-row">
                      <code>{p}</code>
                    </div>
                  {/each}
                </div>
              {/if}

              {#if rep.uninstalled && rep.removed_registry_keys.length > 0}
                <div class="sub-head">
                  <KeyRound size={13} />
                  <span>Removed Registry Keys ({rep.removed_registry_keys.length})</span>
                </div>
                <div class="sweep-list">
                  {#each rep.removed_registry_keys as rk (rk)}
                    <div class="sweep-row">
                      <code>{rk}</code>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </section>
    {:else if previewSweep}
      <section class="sweep-panel">
        <div class="sweep-head">
          <div class="sweep-title">
            <Search size={16} class="icon-cyan" />
            <div>
              <strong>Detected Entries: {previewSweep.app_name}</strong>
              <span>
                {previewSweep.leftover_folders.length} file/folder path(s) ({previewSweep.formatted_total})
                · {previewSweep.leftover_registry_keys.length} registry key(s) — auto-removed on Uninstall
              </span>
            </div>
          </div>
        </div>

        {#if previewSweep.leftover_folders.length === 0 && previewSweep.leftover_registry_keys.length === 0}
          <p class="empty-msg">No associated files or registry keys detected for {previewSweep.app_name}.</p>
        {:else}
          <div class="sweep-scroll">
            {#if previewSweep.leftover_folders.length > 0}
              <div class="sub-head">
                <Folder size={13} />
                <span>Files &amp; Folders ({previewSweep.leftover_folders.length})</span>
              </div>
              <div class="sweep-list">
                {#each previewSweep.leftover_folders as folder (folder.path)}
                  <div class="sweep-row">
                    <div class="row-main">
                      <div class="row-top">
                        <strong>{folder.name}</strong>
                        <span class="loc-badge">{folder.location}</span>
                      </div>
                      <code>{folder.path}</code>
                    </div>
                    <span class="row-size">{folder.formatted_size}</span>
                  </div>
                {/each}
              </div>
            {/if}

            {#if previewSweep.leftover_registry_keys.length > 0}
              <div class="sub-head">
                <KeyRound size={13} />
                <span>Windows Registry Keys ({previewSweep.leftover_registry_keys.length})</span>
              </div>
              <div class="sweep-list">
                {#each previewSweep.leftover_registry_keys as rk (rk.full_path)}
                  <div class="sweep-row">
                    <div class="row-main">
                      <div class="row-top">
                        <strong>{rk.hive}</strong>
                        <span class="loc-badge">{rk.reason}</span>
                      </div>
                      <code>{rk.full_path}</code>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </section>
    {/if}
  </div>
</div>

<style>
  .uninstaller-page {
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100%;
    min-height: 0;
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

  .uninstaller-page :global(.icon-cyan) {
    color: var(--cyan);
    flex-shrink: 0;
  }

  .uninstaller-page :global(.icon-emerald) {
    color: var(--emerald);
    flex-shrink: 0;
  }

  .uninstaller-page :global(.icon-amber) {
    color: var(--amber);
    flex-shrink: 0;
  }

  .uninstaller-page :global(.icon-muted) {
    color: var(--text-muted);
  }

  .controls-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
  }

  .search-box :global(.search-icon) {
    position: absolute;
    left: 10px;
    color: var(--text-muted);
    pointer-events: none;
  }

  .search-box input {
    padding: 7px 10px 7px 30px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
    min-width: 210px;
    outline: none;
  }

  .warn-strip {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--amber-soft);
    border: 1px solid rgba(245, 158, 11, 0.3);
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    font-size: 12px;
    color: #fcd34d;
  }

  .uninstaller-layout {
    display: grid;
    grid-template-columns: 1fr;
    gap: 14px;
    flex: 1;
    min-height: 0;
  }

  .uninstaller-layout.has-panel {
    grid-template-columns: minmax(300px, 1fr) minmax(340px, 1.1fr);
  }

  .sweep-panel,
  .apps-panel {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    min-height: 220px;
  }

  .sweep-head,
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 11px 15px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
    font-size: 13px;
  }

  .panel-head-left {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  .panel-head-left input[type='checkbox'],
  .app-row input[type='checkbox'] {
    width: 15px;
    height: 15px;
    accent-color: var(--primary);
    cursor: pointer;
    flex-shrink: 0;
  }

  .sel-pill {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--primary-soft);
    color: #93c5fd;
  }

  .sweep-title {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  .sweep-title span {
    display: block;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .sub-head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 15px;
    background: rgba(255, 255, 255, 0.02);
    border-bottom: 1px solid var(--border);
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-secondary);
  }

  .sweep-scroll,
  .apps-list {
    flex: 1;
    overflow-y: auto;
    max-height: calc(100vh - 290px);
  }

  .rep-block {
    border-bottom: 1px solid var(--border);
  }

  .rep-header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 15px 4px;
    font-size: 13px;
  }

  .rep-msg {
    padding: 0 15px 10px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .sweep-row,
  .app-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 11px;
    padding: 10px 15px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
  }

  .app-row.checked {
    background: rgba(59, 130, 246, 0.08);
  }

  .app-logo-box {
    width: 34px;
    height: 34px;
    border-radius: var(--radius-sm);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    overflow: hidden;
  }

  .app-logo {
    width: 24px;
    height: 24px;
    object-fit: contain;
  }

  .row-main,
  .app-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .app-title-line {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }

  .app-title-line strong {
    font-size: 13px;
  }

  .ver-tag {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .app-pub {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .app-desc {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.35;
    margin-top: 1px;
  }

  .row-top {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
    font-size: 12.5px;
  }

  .row-main code,
  .sweep-row code {
    font-family: Consolas, monospace;
    font-size: 11px;
    color: var(--text-muted);
    word-break: break-all;
  }

  .loc-badge {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .row-size {
    font-weight: 700;
    color: var(--cyan);
    font-size: 12px;
    flex-shrink: 0;
  }

  .app-btns {
    display: flex;
    gap: 7px;
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  .empty-msg {
    padding: 20px 15px;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  @media (max-width: 980px) {
    .uninstaller-layout.has-panel {
      grid-template-columns: 1fr;
    }

    .sweep-scroll,
    .apps-list {
      max-height: 340px;
    }
  }
</style>
