<script>
  import { onMount } from 'svelte';
  import {
    Sparkles,
    Trash2,
    FolderSearch,
    FolderTree,
    Copy,
    PackageX,
    PackageMinus,
    Zap,
    Thermometer,
    Settings,
    HardDrive,
    ShieldCheck,
    ShieldAlert,
    Cpu,
    CheckCircle2,
    AlertCircle,
    ChevronDown,
    ChevronRight,
    Info,
    PanelLeftClose,
    PanelLeftOpen,
    X,
  } from 'lucide-svelte';
  import { callBackend, onBackendEvent, formatBytes } from './lib/tauri.js';
  import CleanerView from './components/CleanerView.svelte';
  import StorageAnalyzerView from './components/StorageAnalyzerView.svelte';
  import AppsHubView from './components/AppsHubView.svelte';
  import OptimizerView from './components/OptimizerView.svelte';
  import MonitorView from './components/MonitorView.svelte';
  import SettingsHistoryView from './components/SettingsHistoryView.svelte';
  import AboutView from './components/AboutView.svelte';
  import ConfirmModal from './components/ConfirmModal.svelte';

  // Main menu: 'cleaner' | 'optimizer' | 'monitor' | 'storage' | 'settings'
  let activeTab = $state('cleaner');
  let storageSubTab = $state('folders'); // 'folders' | 'large' | 'duplicates' | 'leftovers'
  let storageMenuOpen = $state(true);
  let sidebarCollapsed = $state(false);

  let drives = $state([]);
  let systemStatus = $state({
    is_admin: false,
    os_arch: 'x86_64',
    computer_name: 'Windows PC',
    running_apps: [],
  });
  let persistedState = $state({
    settings: {
      temp_min_age_hours: 24,
      hide_empty_items: false,
      excluded_paths: [],
      large_file_min_mb: 100,
      minimize_to_tray: false,
      scheduled_clean_enabled: false,
      scheduled_clean_frequency: 'WEEKLY',
      theme: 'cyan',
      launch_at_startup: false,
    },
    history: [],
    total_bytes_freed_ever: 0,
    total_files_removed_ever: 0,
  });

  let scanItems = $state([]);
  let selectedIds = $state(new Set());
  let isScanning = $state(false);
  let isCleaning = $state(false);
  let scanProgress = $state(null);
  let cleanProgress = $state(null);
  let largeScanProgress = $state(null);
  let analyzerProgress = $state(null);
  let lastCleanResult = $state(null);
  let confirmModalOpen = $state(false);
  let toast = $state(null);

  let recoverableBytes = $derived(
    scanItems.reduce((acc, i) => acc + (i.total_bytes || 0), 0)
  );

  let selectedCleanerItems = $derived(
    scanItems.filter((i) => selectedIds.has(i.id) && i.total_bytes > 0)
  );

  let toastTimer = null;

  function showToast(type, message) {
    toast = { type, message };
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      if (toast?.message === message) toast = null;
      toastTimer = null;
    }, 4500);
  }

  async function refreshMetadata() {
    const [d, s, p] = await Promise.all([
      callBackend('get_drives_info'),
      callBackend('get_system_status'),
      callBackend('get_persisted_state'),
    ]);
    if (d) drives = d;
    if (s) systemStatus = s;
    if (p) persistedState = p;
  }

  async function runScan(preserveCleanBanner = false) {
    if (isScanning || isCleaning) return;
    isScanning = true;
    scanProgress = null;
    if (!preserveCleanBanner) lastCleanResult = null;

    try {
      const results = await callBackend('scan_disk');
      scanItems = results || [];
      const next = new Set();
      for (const item of scanItems) {
        if (item.total_bytes > 0 && item.default_selected) {
          next.add(item.id);
        }
      }
      selectedIds = next;
    } catch (err) {
      showToast('error', `Scan failed: ${err}`);
    } finally {
      isScanning = false;
      scanProgress = null;
    }
  }

  async function runClean() {
    confirmModalOpen = false;
    const ids = Array.from(selectedIds);
    if (ids.length === 0 || isCleaning) return;

    isCleaning = true;
    cleanProgress = null;
    try {
      const res = await callBackend('clean_disk', { selectedIds: ids });
      lastCleanResult = res;
      showToast('success', `Freed ${res.formatted_freed} (${res.files_removed.toLocaleString()} files)`);
      await refreshMetadata();
      await runScan(true);
    } catch (err) {
      showToast('error', `Cleanup failed: ${err}`);
    } finally {
      isCleaning = false;
      cleanProgress = null;
    }
  }

  async function cancelCurrentOperation() {
    await callBackend('cancel_operation');
    showToast('info', 'Cancellation requested...');
  }

  function toggleSelect(id) {
    const next = new Set(selectedIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedIds = next;
  }

  function selectVisible(visibleItems, selectAll) {
    const next = new Set(selectedIds);
    for (const item of visibleItems) {
      if (selectAll) next.add(item.id);
      else next.delete(item.id);
    }
    selectedIds = next;
  }

  async function handleCloseProcess(exeName) {
    try {
      await callBackend('close_app_process', { exeName });
      showToast('success', `Closed ${exeName}. Re-scanning...`);
      await refreshMetadata();
      await runScan(true);
    } catch (err) {
      showToast('error', String(err));
    }
  }

  async function handleRelaunchAdmin() {
    try {
      await callBackend('relaunch_as_admin');
    } catch (err) {
      showToast('error', String(err));
    }
  }

  async function handleSaveSettings(newSettings) {
    const prevAge = persistedState.settings.temp_min_age_hours;
    try {
      const updated = await callBackend('save_settings', { settings: newSettings });
      if (updated) persistedState = updated;
      showToast('success', 'Settings saved');
      if (newSettings.temp_min_age_hours !== prevAge) {
        await runScan(true);
      }
    } catch (err) {
      showToast('error', String(err));
    }
  }

  async function handleToggleHideEmpty() {
    await handleSaveSettings({
      ...persistedState.settings,
      hide_empty_items: !persistedState.settings.hide_empty_items,
    });
  }

  async function handleClearHistory() {
    try {
      const updated = await callBackend('clear_history');
      if (updated) persistedState = updated;
      showToast('info', 'Cleanup history cleared');
    } catch (err) {
      showToast('error', String(err));
    }
  }

  async function handleLargeFilesDeleted(res) {
    showToast('success', `Removed ${res.files_removed} files (${res.formatted_freed})`);
    await refreshMetadata();
  }

  function openStorageSub(sub) {
    activeTab = 'storage';
    storageSubTab = sub;
    storageMenuOpen = true;
  }

  onMount(() => {
    let cancelled = false;
    let unsubs = [];
    (async () => {
      const listeners = await Promise.all([
        onBackendEvent('scan-progress', (p) => (scanProgress = p)),
        onBackendEvent('clean-progress', (p) => (cleanProgress = p)),
        onBackendEvent('large-scan-progress', (p) => (largeScanProgress = p)),
        onBackendEvent('analyzer-progress', (p) => (analyzerProgress = p)),
      ]);
      if (cancelled) {
        for (const unsub of listeners) {
          if (typeof unsub === 'function') unsub();
        }
        return;
      }
      unsubs = listeners;
      await refreshMetadata();
      await runScan();
    })();

    return () => {
      cancelled = true;
      if (toastTimer) clearTimeout(toastTimer);
      for (const unsub of unsubs) {
        if (typeof unsub === 'function') unsub();
      }
    };
  });

  const storageSubItems = [
    { id: 'folders', label: 'Folder Analyzer', icon: FolderTree },
    { id: 'large', label: 'Large Files', icon: FolderSearch },
    { id: 'duplicates', label: 'Duplicate Files', icon: Copy },
  ];

  $effect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-theme', persistedState.settings.theme || 'cyan');
    }
  });
</script>

<div class="shell {sidebarCollapsed ? 'sidebar-collapsed' : ''}">
  <!-- Sidebar -->
  {#if !sidebarCollapsed}
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-mark">
        <Sparkles size={20} />
      </div>
      <div class="brand-text">
        <h1>OxideClean</h1>
        <span>Windows Utility</span>
      </div>
      <button
        type="button"
        class="sidebar-toggle-btn"
        onclick={() => (sidebarCollapsed = true)}
        title="Collapse sidebar"
        aria-label="Collapse sidebar"
      >
        <PanelLeftClose size={16} />
      </button>
    </div>

    <nav class="nav-list" aria-label="Main Navigation">
      <span class="nav-section">Clean &amp; Boost</span>
      <button
        type="button"
        class="nav-item {activeTab === 'cleaner' ? 'active' : ''}"
        title="System Cleaner"
        onclick={() => (activeTab = 'cleaner')}
      >
        <Trash2 size={16} />
        <span class="nav-label">System Cleaner</span>
        {#if recoverableBytes > 0}
          <span class="nav-badge">{formatBytes(recoverableBytes)}</span>
        {/if}
      </button>

      <button
        type="button"
        class="nav-item {activeTab === 'optimizer' ? 'active' : ''}"
        title="RAM & Optimizer"
        onclick={() => (activeTab = 'optimizer')}
      >
        <Zap size={16} />
        <span class="nav-label">RAM &amp; Optimizer</span>
      </button>

      <button
        type="button"
        class="nav-item {activeTab === 'monitor' ? 'active' : ''}"
        title="Temp & Load"
        onclick={() => (activeTab = 'monitor')}
      >
        <Thermometer size={16} />
        <span class="nav-label">Temp &amp; Load</span>
      </button>

      <span class="nav-section">Storage &amp; Apps</span>
      <!-- Storage Analyzer Main Menu + Sub-Menu -->
      <div class="nav-group">
        <button
          type="button"
          class="nav-item {activeTab === 'storage' ? 'active' : ''}"
          title="Storage Analyzer"
          onclick={() => {
            if (activeTab === 'storage') {
              storageMenuOpen = !storageMenuOpen;
            } else {
              activeTab = 'storage';
              storageMenuOpen = true;
            }
          }}
        >
          <FolderTree size={16} />
          <span class="nav-label">Storage Analyzer</span>
          <span class="nav-chevron">
            {#if storageMenuOpen}
              <ChevronDown size={14} />
            {:else}
              <ChevronRight size={14} />
            {/if}
          </span>
        </button>

        {#if storageMenuOpen}
          <div class="submenu-list">
            {#each storageSubItems as sub}
              {@const SubIcon = sub.icon}
              <button
                type="button"
                class="submenu-item {activeTab === 'storage' && storageSubTab === sub.id ? 'active' : ''}"
                title={sub.label}
                onclick={() => openStorageSub(sub.id)}
              >
                <SubIcon size={13} />
                <span>{sub.label}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <button
        type="button"
        class="nav-item {activeTab === 'apps' ? 'active' : ''}"
        title="Apps & Leftovers"
        onclick={() => (activeTab = 'apps')}
      >
        <PackageMinus size={16} />
        <span class="nav-label">Apps &amp; Leftovers</span>
      </button>

      <span class="nav-section">System</span>
      <button
        type="button"
        class="nav-item {activeTab === 'settings' ? 'active' : ''}"
        title="Settings & History"
        onclick={() => (activeTab = 'settings')}
      >
        <Settings size={16} />
        <span class="nav-label">Settings &amp; History</span>
      </button>

      <button
        type="button"
        class="nav-item {activeTab === 'about' ? 'active' : ''}"
        title="About OxideClean"
        onclick={() => (activeTab = 'about')}
      >
        <Info size={16} />
        <span class="nav-label">About</span>
      </button>
    </nav>

    <div class="sidebar-drives">
      <div class="sidebar-section-title">
        <HardDrive size={12} />
        <span>Local Drives</span>
      </div>
      <div class="drives-list">
        {#each drives as d}
          {@const usedPct = Math.max(0, Math.min(100, 100 - d.percent_free)).toFixed(1)}
          <div class="drive-mini {d.is_system ? 'sys' : ''}" title="{d.drive} — {d.free_formatted} free of {d.total_formatted}">
            <div class="drive-mini-top">
              <strong>{d.drive}</strong>
              <span>{d.free_formatted} free</span>
            </div>
            <div class="drive-bar">
              <div
                class="drive-bar-fill {d.percent_free < 15 ? 'low' : ''}"
                style="width: {usedPct}%"
              ></div>
            </div>
          </div>
        {/each}
      </div>
    </div>
  </aside>
  {/if}

  <!-- Main Workspace -->
  <div class="workspace">
    <header class="topbar">
      <div class="topbar-left">
        {#if sidebarCollapsed}
          <button
            type="button"
            class="sidebar-toggle-btn open"
            onclick={() => (sidebarCollapsed = false)}
            title="Show sidebar"
            aria-label="Show sidebar"
          >
            <PanelLeftOpen size={17} />
          </button>
        {/if}
        <div class="topbar-title">
        {#if activeTab === 'cleaner'}
          <h2>System &amp; Cache Cleaner</h2>
          <p>Universal cleanup across Windows temp files, browsers, apps, and dev caches</p>
        {:else if activeTab === 'optimizer'}
          <h2>RAM, Running Apps &amp; Services Optimizer</h2>
          <p>Live 1s memory telemetry, working-set trim, startup apps, and Windows services</p>
        {:else if activeTab === 'monitor'}
          <h2>Temperature &amp; System Load Monitor</h2>
          <p>Live 1s CPU load, memory pressure, NVIDIA GPU thermals, and ACPI sensors</p>
        {:else if activeTab === 'storage'}
          <h2>Storage Analyzer</h2>
          <p>Inspect folder sizes, treemap breakdown, oversized files, and duplicates</p>
        {:else if activeTab === 'apps'}
          <h2>Apps &amp; Leftovers</h2>
          <p>Uninstall programs with auto-sweep or clean orphaned app leftovers &amp; old installers</p>
        {:else if activeTab === 'about'}
          <h2>About OxideClean</h2>
          <p>Version 1.6.0 · Open-source Windows Disk Cleaner &amp; System Optimizer</p>
        {:else}
          <h2>Settings &amp; Cleanup History</h2>
          <p>Configure safety filters, exclusions, DISM cleanup, and review recovered storage</p>
        {/if}
        </div>
      </div>

      <div class="topbar-status">
        <div class="stat-pill" title="Total space recovered across all sessions">
          <Cpu size={14} />
          <span>Recovered: <strong>{formatBytes(persistedState.total_bytes_freed_ever)}</strong></span>
        </div>

        {#if systemStatus.is_admin}
          <div class="priv-pill admin">
            <ShieldCheck size={14} />
            <span>Administrator</span>
          </div>
        {:else}
          <button
            type="button"
            class="priv-pill standard"
            onclick={handleRelaunchAdmin}
            title="Restart OxideClean with Administrator privileges for Windows Update & system files"
          >
            <ShieldAlert size={14} />
            <span>Standard User — Elevate</span>
          </button>
        {/if}
      </div>
    </header>

    <main class="content-scroll">
      {#if activeTab === 'cleaner'}
        <CleanerView
          items={scanItems}
          {selectedIds}
          {isScanning}
          {isCleaning}
          {scanProgress}
          {cleanProgress}
          {lastCleanResult}
          hideEmpty={persistedState.settings.hide_empty_items}
          tempAgeHours={persistedState.settings.temp_min_age_hours}
          onToggleSelect={toggleSelect}
          onSelectVisible={selectVisible}
          onScan={() => runScan(false)}
          onCancel={cancelCurrentOperation}
          onRequestClean={() => (confirmModalOpen = true)}
          onCloseProcess={handleCloseProcess}
          onToggleHideEmpty={handleToggleHideEmpty}
        />
      {:else if activeTab === 'optimizer'}
        <OptimizerView
          isAdmin={systemStatus.is_admin}
          {drives}
          onToast={showToast}
          onRelaunchAdmin={handleRelaunchAdmin}
        />
      {:else if activeTab === 'monitor'}
        <MonitorView
          isAdmin={systemStatus.is_admin}
          onRelaunchAdmin={handleRelaunchAdmin}
          onOpenOptimizer={() => (activeTab = 'optimizer')}
        />
      {:else if activeTab === 'storage'}
        <StorageAnalyzerView
          subTab={storageSubTab}
          onSelectSubTab={(id) => (storageSubTab = id)}
          {drives}
          defaultMinMb={persistedState.settings.large_file_min_mb}
          {largeScanProgress}
          {analyzerProgress}
          onFilesDeleted={handleLargeFilesDeleted}
          onToast={showToast}
        />
      {:else if activeTab === 'apps'}
        <AppsHubView
          isAdmin={systemStatus.is_admin}
          onDeleted={handleLargeFilesDeleted}
          onToast={showToast}
          onStateUpdated={(nextState) => {
            persistedState = nextState;
          }}
        />
      {:else if activeTab === 'about'}
        <AboutView {systemStatus} />
      {:else}
        <SettingsHistoryView
          {persistedState}
          isAdmin={systemStatus.is_admin}
          onSaveSettings={handleSaveSettings}
          onRelaunchAdmin={handleRelaunchAdmin}
          onClearHistory={handleClearHistory}
        />
      {/if}
    </main>

    <footer class="statusbar">
      <span>{systemStatus.computer_name} ({systemStatus.os_arch})</span>
      <span>Engine: Rust Multi-Threaded</span>
    </footer>
  </div>
</div>

<ConfirmModal
  open={confirmModalOpen}
  selectedItems={selectedCleanerItems}
  onCancel={() => (confirmModalOpen = false)}
  onConfirm={runClean}
/>

{#if toast}
  <div class="toast {toast.type}" role="status">
    {#if toast.type === 'success'}
      <CheckCircle2 size={16} />
    {:else}
      <AlertCircle size={16} />
    {/if}
    <span>{toast.message}</span>
    <button type="button" class="toast-x" onclick={() => (toast = null)}>
      <X size={14} />
    </button>
  </div>
{/if}

<style>
  .shell {
    display: flex;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
  }

  /* Sidebar */
  .sidebar {
    width: 245px;
    background: var(--bg-surface);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 16px 14px;
    gap: 16px;
    flex-shrink: 0;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 2px 4px;
  }

  .brand-mark {
    width: 38px;
    height: 38px;
    border-radius: var(--radius-md);
    background: linear-gradient(135deg, var(--cyan), var(--primary));
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 0 14px rgba(59, 130, 246, 0.3);
    flex-shrink: 0;
  }

  .brand-text h1 {
    font-size: 16.5px;
    font-weight: 800;
    letter-spacing: -0.3px;
  }

  .brand-text {
    flex: 1;
    min-width: 0;
  }

  .brand-text span {
    font-size: 11px;
    color: var(--text-muted);
  }

  .sidebar-toggle-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text-secondary);
    cursor: pointer;
    flex-shrink: 0;
    transition: all 0.15s ease;
  }

  .sidebar-toggle-btn:hover {
    color: var(--text-main);
    border-color: var(--border-strong);
    background: var(--bg-card-hover);
  }

  .topbar-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
  }

  .nav-section {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.7px;
    text-transform: uppercase;
    color: var(--text-muted);
    padding: 8px 10px 2px;
  }

  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .nav-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 11px;
    border-radius: var(--radius-md);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    text-align: left;
    transition: all 0.15s ease;
  }

  .nav-item:hover {
    background: rgba(255, 255, 255, 0.04);
    color: var(--text-main);
  }

  .nav-item.active {
    background: var(--primary-soft);
    border-color: rgba(59, 130, 246, 0.32);
    color: #93c5fd;
  }

  .nav-label {
    flex: 1;
  }

  .nav-chevron {
    display: flex;
    opacity: 0.75;
  }

  .nav-badge {
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: var(--radius-full);
    background: rgba(6, 182, 212, 0.16);
    color: var(--cyan);
  }

  /* Sidebar Sub-Menu */
  .submenu-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-left: 16px;
    margin-left: 12px;
    border-left: 1px solid var(--border);
  }

  .submenu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    text-align: left;
    transition: all 0.14s ease;
  }

  .submenu-item:hover {
    color: var(--text-main);
    background: rgba(255, 255, 255, 0.03);
  }

  .submenu-item.active {
    color: var(--cyan);
    background: rgba(6, 182, 212, 0.1);
  }

  /* Drives Sidebar Section */
  .sidebar-drives {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }

  .sidebar-section-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.4px;
    color: var(--text-muted);
    padding: 0 4px;
  }

  .drives-list {
    display: flex;
    flex-direction: column;
    gap: 7px;
    max-height: 200px;
    overflow-y: auto;
  }

  .drive-mini {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .drive-mini.sys {
    border-color: rgba(6, 182, 212, 0.4);
  }

  .drive-mini-top {
    display: flex;
    justify-content: space-between;
    font-size: 11.5px;
  }

  .drive-mini-top span {
    color: var(--cyan);
    font-weight: 600;
  }

  .drive-bar {
    height: 5px;
    background: var(--bg-base);
    border-radius: var(--radius-full);
    overflow: hidden;
  }

  .drive-bar-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--primary), var(--cyan));
  }

  .drive-bar-fill.low {
    background: linear-gradient(90deg, var(--amber), var(--rose));
  }

  .drive-mini-sub {
    display: flex;
    justify-content: space-between;
    font-size: 10px;
    color: var(--text-muted);
  }

  /* Workspace */
  .workspace {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .topbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    padding: 15px 24px;
    border-bottom: 1px solid var(--border);
    background: rgba(15, 22, 35, 0.75);
    flex-wrap: wrap;
  }

  .topbar-title h2 {
    font-size: 17px;
    font-weight: 800;
  }

  .topbar-title p {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .topbar-status {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .stat-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 11px;
    border-radius: var(--radius-full);
    background: var(--bg-card);
    border: 1px solid var(--border);
    font-size: 12px;
    color: var(--text-secondary);
  }

  .stat-pill strong {
    color: var(--cyan);
  }

  .priv-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 11px;
    border-radius: var(--radius-full);
    font-size: 12px;
    font-weight: 600;
    border: 1px solid transparent;
  }

  .priv-pill.admin {
    background: var(--emerald-soft);
    border-color: rgba(16, 185, 129, 0.35);
    color: #6ee7b7;
  }

  .priv-pill.standard {
    background: var(--amber-soft);
    border-color: rgba(245, 158, 11, 0.35);
    color: #fcd34d;
    cursor: pointer;
  }

  .priv-pill.standard:hover {
    background: rgba(245, 158, 11, 0.25);
  }

  .content-scroll {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 18px 24px;
  }

  .statusbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 24px;
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
    font-size: 11px;
    color: var(--text-muted);
  }

  /* Toast */
  .toast {
    position: fixed;
    bottom: 44px;
    right: 22px;
    max-width: calc(100vw - 32px);
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.45);
    font-size: 12.5px;
    font-weight: 600;
    z-index: 300;
  }

  .toast.success {
    border-color: rgba(16, 185, 129, 0.5);
    color: #6ee7b7;
  }

  .toast.error {
    border-color: rgba(244, 63, 94, 0.5);
    color: #fda4af;
  }

  .toast.info {
    border-color: rgba(59, 130, 246, 0.5);
    color: #93c5fd;
  }

  .toast-x {
    background: none;
    border: none;
    color: inherit;
    opacity: 0.7;
    cursor: pointer;
    display: flex;
  }

  /* Medium screens: compact 68px icon rail */
  @media (max-width: 980px) {
    .sidebar {
      width: 68px;
      padding: 14px 10px;
      align-items: center;
    }

    .brand-text,
    .nav-label,
    .nav-chevron,
    .nav-badge,
    .submenu-list,
    .sidebar-drives {
      display: none;
    }

    .nav-list {
      width: 100%;
      align-items: center;
    }

    .nav-item {
      width: 44px;
      height: 42px;
      padding: 0;
      justify-content: center;
    }
  }

  /* Narrow screens: top bar with scrollable nav */
  @media (max-width: 680px) {
    .shell {
      flex-direction: column;
    }

    .sidebar {
      width: 100%;
      flex-direction: row;
      align-items: center;
      justify-content: flex-start;
      border-right: none;
      border-bottom: 1px solid var(--border);
      padding: 8px 12px;
      gap: 10px;
    }

    .nav-list {
      flex: 1;
      flex-direction: row;
      overflow-x: auto;
      scrollbar-width: none;
      gap: 6px;
    }

    .nav-list::-webkit-scrollbar {
      display: none;
    }

    .nav-item {
      width: auto;
      height: auto;
      padding: 7px 11px;
      flex-shrink: 0;
    }

    .nav-label {
      display: inline;
      font-size: 12px;
    }

    .content-scroll {
      padding: 14px;
    }

    .topbar {
      padding: 12px 14px;
    }
  }
</style>
