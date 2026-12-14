<script>
  import {
    Monitor,
    Globe,
    Gamepad2,
    Code2,
    Trash2,
    Search,
    RefreshCw,
    Sparkles,
    CheckCircle2,
    AlertTriangle,
    ShieldAlert,
    ChevronDown,
    ChevronUp,
    X,
    Clock,
    Layers,
    EyeOff,
    Eye,
    Power,
  } from 'lucide-svelte';
  import { formatBytes } from '../lib/tauri.js';

  let {
    items = [],
    selectedIds = new Set(),
    isScanning = false,
    isCleaning = false,
    scanProgress = null,
    cleanProgress = null,
    lastCleanResult = null,
    hideEmpty = false,
    tempAgeHours = 24,
    onToggleSelect,
    onSelectVisible,
    onScan,
    onCancel,
    onRequestClean,
    onCloseProcess,
    onToggleHideEmpty,
  } = $props();

  let activeCategory = $state('All');
  let searchQuery = $state('');
  let sortBy = $state('size'); // 'size' | 'name' | 'files'
  let expandedPaths = $state(new Set());
  let collapsedGroups = $state(new Set());
  let showEmptyGroup = $state(false);
  let closingProc = $state('');

  const categories = [
    { id: 'All', label: 'All', icon: Layers },
    { id: 'System', label: 'System', icon: Monitor },
    { id: 'Browsers', label: 'Browsers', icon: Globe },
    { id: 'Applications', label: 'Apps & Games', icon: Gamepad2 },
    { id: 'Development', label: 'Dev Tools', icon: Code2 },
  ];

  const groupOrder = [
    { id: 'Browsers', label: 'Browsers', icon: Globe },
    { id: 'System', label: 'System & Windows', icon: Monitor },
    { id: 'Applications', label: 'Apps & Games', icon: Gamepad2 },
    { id: 'Development', label: 'Dev Tools', icon: Code2 },
  ];

  let totalJunkBytes = $derived(
    items.reduce((acc, item) => acc + (item.total_bytes || 0), 0)
  );

  let selectedStats = $derived.by(() => {
    let bytes = 0;
    let count = 0;
    for (const item of items) {
      if (selectedIds.has(item.id) && item.total_bytes > 0) {
        bytes += item.total_bytes;
        count++;
      }
    }
    return { bytes, count };
  });

  let filteredItems = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return items
      .filter((item) => {
        if (activeCategory !== 'All' && item.category !== activeCategory) return false;
        if (hideEmpty && item.total_bytes === 0 && item.file_count === 0) return false;
        if (q) {
          const hay = `${item.name} ${item.description} ${item.category}`.toLowerCase();
          if (!hay.includes(q)) return false;
        }
        return true;
      })
      .sort((a, b) => {
        if (sortBy === 'name') return a.name.localeCompare(b.name);
        if (sortBy === 'files') return b.file_count - a.file_count;
        return b.total_bytes - a.total_bytes;
      });
  });

  let cleanableVisible = $derived(filteredItems.filter((i) => i.total_bytes > 0));
  let allVisibleSelected = $derived(
    cleanableVisible.length > 0 && cleanableVisible.every((i) => selectedIds.has(i.id))
  );

  let activeFilteredItems = $derived(
    filteredItems.filter((i) => i.total_bytes > 0 || i.file_count > 0)
  );
  let emptyFilteredItems = $derived(
    filteredItems.filter((i) => i.total_bytes === 0 && i.file_count === 0)
  );

  let groupedActiveSections = $derived.by(() => {
    const byCat = new Map();
    for (const item of activeFilteredItems) {
      const key = item.category || 'Other';
      if (!byCat.has(key)) byCat.set(key, []);
      byCat.get(key).push(item);
    }

    const sections = [];
    for (const def of groupOrder) {
      const list = byCat.get(def.id);
      if (list && list.length > 0) {
        const totalBytes = list.reduce((sum, i) => sum + (i.total_bytes || 0), 0);
        sections.push({ ...def, items: list, totalBytes });
        byCat.delete(def.id);
      }
    }
    for (const [id, list] of byCat.entries()) {
      const totalBytes = list.reduce((sum, i) => sum + (i.total_bytes || 0), 0);
      sections.push({ id, label: id, icon: Layers, items: list, totalBytes });
    }
    return sections;
  });

  function toggleGroupCollapse(groupId) {
    const next = new Set(collapsedGroups);
    if (next.has(groupId)) next.delete(groupId);
    else next.add(groupId);
    collapsedGroups = next;
  }

  function getCategoryIcon(category, id) {
    if (id === 'sys_recycle_bin') return Trash2;
    switch (category) {
      case 'System':
        return Monitor;
      case 'Browsers':
        return Globe;
      case 'Applications':
        return Gamepad2;
      case 'Development':
        return Code2;
      default:
        return Layers;
    }
  }

  function toggleExpand(id, e) {
    e.stopPropagation();
    const next = new Set(expandedPaths);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    expandedPaths = next;
  }

  async function handleKillProc(exeName, e) {
    e.stopPropagation();
    closingProc = exeName;
    try {
      await onCloseProcess(exeName);
    } finally {
      closingProc = '';
    }
  }
</script>

<div class="cleaner-view">
  <!-- Action & Filter Controls -->
  <div class="controls-bar">
    <div class="category-pills" role="tablist">
      {#each categories as cat}
        {@const Icon = cat.icon}
        <button
          type="button"
          class="pill-btn {activeCategory === cat.id ? 'active' : ''}"
          onclick={() => (activeCategory = cat.id)}
        >
          <Icon size={14} />
          <span>{cat.label}</span>
        </button>
      {/each}
    </div>

    <div class="primary-actions">
      <button
        type="button"
        class="btn btn-ghost"
        disabled={cleanableVisible.length === 0 || isScanning || isCleaning}
        onclick={() => onSelectVisible(cleanableVisible, !allVisibleSelected)}
      >
        <span>{allVisibleSelected ? 'Deselect All' : 'Select All'}</span>
      </button>

      {#if isScanning || isCleaning}
        <button type="button" class="btn btn-amber" onclick={onCancel}>
          <X size={15} />
          <span>Cancel</span>
        </button>
      {:else}
        <button type="button" class="btn btn-primary" onclick={onScan}>
          <RefreshCw size={15} />
          <span>Scan System</span>
        </button>
      {/if}

      <button
        type="button"
        class="btn btn-danger"
        disabled={isScanning || isCleaning || selectedStats.count === 0}
        onclick={onRequestClean}
      >
        <Trash2 size={15} />
        <span>
          {isCleaning ? 'Cleaning...' : `Clean (${formatBytes(selectedStats.bytes)})`}
        </span>
      </button>
    </div>
  </div>

  <!-- Search & Secondary Controls -->
  <div class="sub-toolbar">
    <div class="search-box">
      <Search size={14} class="search-icon" />
      <input
        type="text"
        placeholder="Filter cleaners by name, browser, or path..."
        bind:value={searchQuery}
      />
      {#if searchQuery}
        <button type="button" class="clear-search" onclick={() => (searchQuery = '')}>
          <X size={13} />
        </button>
      {/if}
    </div>

    <div class="sub-actions">
      <button
        type="button"
        class="btn btn-ghost btn-sm"
        onclick={onToggleHideEmpty}
        title="Toggle visibility of 0 B items"
      >
        {#if hideEmpty}
          <Eye size={13} />
          <span>Show Empty</span>
        {:else}
          <EyeOff size={13} />
          <span>Hide 0 B</span>
        {/if}
      </button>

      <select class="sort-select" bind:value={sortBy} aria-label="Sort cleaners">
        <option value="size">Sort: Largest First</option>
        <option value="files">Sort: Most Items</option>
        <option value="name">Sort: Name (A-Z)</option>
      </select>
    </div>
  </div>

  <!-- Live Status / Progress Banner -->
  <div class="status-banner {isScanning || isCleaning ? 'active' : ''}">
    <div class="banner-left">
      <div class="banner-icon-wrap {isScanning || isCleaning ? 'pulsing' : ''}">
        {#if isScanning}
          <RefreshCw size={20} class="spin" />
        {:else if isCleaning}
          <Trash2 size={20} />
        {:else if lastCleanResult}
          <CheckCircle2 size={20} class="text-emerald" />
        {:else if totalJunkBytes > 0}
          <Sparkles size={20} class="text-cyan" />
        {:else}
          <CheckCircle2 size={20} class="text-emerald" />
        {/if}
      </div>

      <div class="banner-copy">
        {#if isScanning}
          <h3>
            Scanning Windows caches
            {#if scanProgress}
              ({scanProgress.completed}/{scanProgress.total})
            {/if}
          </h3>
          <p>{scanProgress ? scanProgress.current_item : 'Inspecting directories concurrently...'}</p>
        {:else if isCleaning}
          <h3>
            Cleaning selected files
            {#if cleanProgress}
              ({cleanProgress.completed}/{cleanProgress.total} — {formatBytes(cleanProgress.bytes_freed_so_far)} freed)
            {/if}
          </h3>
          <p>{cleanProgress ? cleanProgress.current_item : 'Removing temporary and cached items...'}</p>
        {:else if lastCleanResult}
          <h3>
            {lastCleanResult.cancelled ? 'Cleanup Stopped — ' : 'Cleanup Complete — '}
            Freed {lastCleanResult.formatted_freed}
          </h3>
          <p>
            Removed {lastCleanResult.files_removed.toLocaleString()} items across {lastCleanResult.cleaned_items.length} categories
            {#if lastCleanResult.files_skipped > 0}
              ({lastCleanResult.files_skipped.toLocaleString()} locked or protected files safely skipped)
            {/if}.
          </p>
        {:else if totalJunkBytes > 0}
          <h3>Found {formatBytes(totalJunkBytes)} of safe-to-clean system &amp; app caches</h3>
          <p>
            Checked {items.length} Windows rules. Select categories or inspect exact folders below before cleaning.
          </p>
        {:else}
          <h3>System is clean</h3>
          <p>No significant temporary files or browser caches detected right now.</p>
        {/if}
      </div>
    </div>

    {#if isScanning && scanProgress}
      <div class="banner-progress">
        <div
          class="banner-progress-fill"
          style="width: {Math.round((scanProgress.completed / Math.max(1, scanProgress.total)) * 100)}%"
        ></div>
      </div>
    {:else if isCleaning && cleanProgress}
      <div class="banner-progress">
        <div
          class="banner-progress-fill danger"
          style="width: {Math.round((cleanProgress.completed / Math.max(1, cleanProgress.total)) * 100)}%"
        ></div>
      </div>
    {/if}
  </div>

  <!-- Cleaner Cards (Grouped in All view, flat in specific category) -->
  {#snippet cleanerCard(item)}
    {@const isEmpty = item.total_bytes === 0 && item.file_count === 0}
    {@const isChecked = !isEmpty && selectedIds.has(item.id)}
    {@const isExpanded = expandedPaths.has(item.id)}
    {@const CatIcon = getCategoryIcon(item.category, item.id)}

    <div
      class="cleaner-card {isChecked ? 'selected' : ''} {isEmpty ? 'empty' : ''} {item.is_special ? 'special' : ''}"
      role="button"
      tabindex="0"
      onclick={(e) => {
        if (!isEmpty && !e.target.closest('.paths-box')) onToggleSelect(item.id);
      }}
      onkeydown={(e) => {
        if ((e.key === 'Enter' || e.key === ' ') && !isEmpty) {
          e.preventDefault();
          onToggleSelect(item.id);
        }
      }}
    >
      <div class="card-header">
        <div class="card-check-title">
          <input
            type="checkbox"
            checked={isChecked}
            disabled={isEmpty}
            onclick={(e) => {
              e.stopPropagation();
              if (!isEmpty) onToggleSelect(item.id);
            }}
          />
          <div class="cat-icon-box">
            <CatIcon size={15} />
          </div>
          <span class="card-name">{item.name}</span>
        </div>

        <span class="card-size {isEmpty ? 'zero' : ''}">{item.formatted_size}</span>
      </div>

      <p class="card-desc">{item.description}</p>

      <div class="card-meta-row">
        <div class="badges">
          <span class="badge badge-neutral">{item.category}</span>
          {#if item.requires_admin}
            <span class="badge badge-amber" title="Administrator access recommended for protected files">
              <ShieldAlert size={11} />
              Admin
            </span>
          {/if}
          {#if item.is_special}
            <span class="badge badge-rose" title="Unchecked by default for safety">
              <AlertTriangle size={11} />
              Confirm
            </span>
          {/if}
          {#if item.respects_age_filter && tempAgeHours > 0}
            <span class="badge badge-blue" title="Skips files modified within the last {tempAgeHours} hours">
              <Clock size={11} />
              {tempAgeHours}h+
            </span>
          {/if}
          {#if item.running_process}
            <button
              type="button"
              class="badge badge-proc"
              title="Click to close {item.running_process} so locked caches can be cleaned"
              disabled={closingProc === item.running_process}
              onclick={(e) => handleKillProc(item.running_process, e)}
            >
              <Power size={10} />
              <span>
                {closingProc === item.running_process
                  ? `Closing ${item.running_process}...`
                  : `Running: ${item.running_process} (Close)`}
              </span>
            </button>
          {/if}
        </div>

        <span class="file-count">{item.file_count.toLocaleString()} items</span>
      </div>

      {#if item.paths && item.paths.length > 0}
        <div class="paths-section">
          <button type="button" class="paths-btn" onclick={(e) => toggleExpand(item.id, e)}>
            {#if isExpanded}
              <ChevronUp size={13} />
              <span>Hide paths</span>
            {:else}
              <ChevronDown size={13} />
              <span>View {item.paths.length} detected path{item.paths.length > 1 ? 's' : ''}</span>
            {/if}
          </button>

          {#if isExpanded}
            <div class="paths-box" role="region" aria-label="Detected paths">
              {#each item.paths as p}
                <code>{p}</code>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/snippet}

  {#if filteredItems.length === 0}
    <div class="empty-state">
      <Search size={28} />
      <p>No cleaner categories match your current filter.</p>
    </div>
  {:else}
    {#if activeCategory === 'All'}
      <div class="grouped-sections">
        {#each groupedActiveSections as section (section.id)}
          {@const GroupIcon = section.icon}
          {@const isCollapsed = collapsedGroups.has(section.id)}
          {@const groupCleanable = section.items.filter((i) => i.total_bytes > 0)}
          {@const groupAllSelected =
            groupCleanable.length > 0 && groupCleanable.every((i) => selectedIds.has(i.id))}

          <section class="category-group">
            <div class="group-header">
              <button
                type="button"
                class="group-toggle"
                onclick={() => toggleGroupCollapse(section.id)}
              >
                {#if isCollapsed}
                  <ChevronDown size={15} />
                {:else}
                  <ChevronUp size={15} />
                {/if}
                <GroupIcon size={15} class="group-icon" />
                <span class="group-title">{section.label}</span>
                <span class="group-count">{section.items.length}</span>
                <span class="group-size">{formatBytes(section.totalBytes)}</span>
              </button>

              {#if groupCleanable.length > 0}
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  disabled={isScanning || isCleaning}
                  onclick={() => onSelectVisible(groupCleanable, !groupAllSelected)}
                >
                  <span>{groupAllSelected ? 'Deselect group' : 'Select group'}</span>
                </button>
              {/if}
            </div>

            {#if !isCollapsed}
              <div class="cards-grid">
                {#each section.items as item (item.id)}
                  {@render cleanerCard(item)}
                {/each}
              </div>
            {/if}
          </section>
        {/each}
      </div>
    {:else if activeFilteredItems.length > 0}
      <div class="cards-grid">
        {#each activeFilteredItems as item (item.id)}
          {@render cleanerCard(item)}
        {/each}
      </div>
    {/if}

    {#if emptyFilteredItems.length > 0}
      <section class="category-group empty-group">
        <div class="group-header">
          <button
            type="button"
            class="group-toggle"
            onclick={() => (showEmptyGroup = !showEmptyGroup)}
          >
            {#if showEmptyGroup}
              <ChevronUp size={15} />
            {:else}
              <ChevronDown size={15} />
            {/if}
            <EyeOff size={14} class="group-icon muted" />
            <span class="group-title muted">Nothing found (0 B)</span>
            <span class="group-count">{emptyFilteredItems.length} rules</span>
          </button>
        </div>

        {#if showEmptyGroup}
          <div class="cards-grid">
            {#each emptyFilteredItems as item (item.id)}
              {@render cleanerCard(item)}
            {/each}
          </div>
        {/if}
      </section>
    {/if}
  {/if}
</div>

<style>
  .cleaner-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .controls-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .category-pills {
    display: flex;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 4px;
    gap: 4px;
    flex-wrap: wrap;
  }

  .pill-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .pill-btn:hover {
    color: var(--text-main);
    background: rgba(255, 255, 255, 0.04);
  }

  .pill-btn.active {
    background: var(--primary);
    color: #fff;
    box-shadow: 0 0 12px rgba(59, 130, 246, 0.28);
  }

  .primary-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .sub-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .search-box {
    position: relative;
    flex: 1;
    min-width: 220px;
    max-width: 380px;
    display: flex;
    align-items: center;
  }

  .search-box :global(.search-icon) {
    position: absolute;
    left: 11px;
    color: var(--text-muted);
    pointer-events: none;
  }

  .search-box input {
    width: 100%;
    padding: 7px 30px 7px 32px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .search-box input:focus {
    border-color: var(--primary);
  }

  .clear-search {
    position: absolute;
    right: 8px;
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
  }

  .sub-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .sort-select {
    background: var(--bg-card);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    border-radius: var(--radius-sm);
    padding: 5px 10px;
    font-size: 12px;
    outline: none;
    cursor: pointer;
  }

  .status-banner {
    background: linear-gradient(90deg, rgba(23, 33, 51, 0.9), rgba(15, 22, 35, 0.9));
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 13px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .status-banner.active {
    border-color: rgba(59, 130, 246, 0.45);
  }

  .banner-left {
    display: flex;
    align-items: center;
    gap: 13px;
  }

  .banner-icon-wrap {
    width: 38px;
    height: 38px;
    border-radius: var(--radius-md);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    color: var(--primary);
  }

  .banner-icon-wrap :global(.text-emerald) {
    color: var(--emerald);
  }

  .banner-icon-wrap :global(.text-cyan) {
    color: var(--cyan);
  }

  .banner-copy h3 {
    font-size: 13.5px;
    font-weight: 700;
    margin-bottom: 2px;
  }

  .banner-copy p {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .banner-progress {
    width: 100%;
    height: 5px;
    background: var(--bg-base);
    border-radius: var(--radius-full);
    overflow: hidden;
  }

  .banner-progress-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--primary), var(--cyan));
    transition: width 0.2s ease;
  }

  .banner-progress-fill.danger {
    background: linear-gradient(90deg, var(--amber), var(--rose));
  }

  .grouped-sections {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .category-group {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .group-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 7px 12px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }

  .group-toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    background: none;
    border: none;
    color: var(--text-main);
    cursor: pointer;
    padding: 2px 0;
    font-size: 13px;
    font-weight: 700;
  }

  .group-toggle :global(.group-icon) {
    color: var(--cyan);
  }

  .group-toggle :global(.group-icon.muted),
  .group-title.muted {
    color: var(--text-muted);
    font-weight: 600;
  }

  .group-count {
    font-size: 11px;
    font-weight: 600;
    padding: 1px 7px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .group-size {
    font-size: 12px;
    font-weight: 700;
    color: var(--cyan);
  }

  .cards-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 290px), 1fr));
    gap: 12px;
  }

  .cleaner-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 13px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    cursor: pointer;
    transition: all 0.16s ease;
  }

  .cleaner-card.special:not(.empty) {
    border-color: rgba(244, 63, 94, 0.35);
  }

  .cleaner-card:hover:not(.empty) {
    background: var(--bg-card-hover);
    border-color: rgba(59, 130, 246, 0.45);
  }

  .cleaner-card.selected {
    border-color: var(--primary);
    background: rgba(26, 38, 60, 0.95);
  }

  .cleaner-card.empty {
    opacity: 0.6;
    cursor: default;
  }

  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }

  .card-check-title {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .card-check-title input[type='checkbox'] {
    width: 16px;
    height: 16px;
    accent-color: var(--primary);
    cursor: pointer;
    flex-shrink: 0;
  }

  .cat-icon-box {
    width: 26px;
    height: 26px;
    border-radius: var(--radius-sm);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .card-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--text-main);
    line-height: 1.3;
  }

  .card-size {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--cyan);
    flex-shrink: 0;
  }

  .card-size.zero {
    color: var(--text-muted);
  }

  .card-desc {
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .card-meta-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.05);
  }

  .badges {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }

  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    border: none;
  }

  .badge-neutral {
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .badge-amber {
    background: var(--amber-soft);
    color: #fbbf24;
  }

  .badge-rose {
    background: var(--rose-soft);
    color: #fb7185;
  }

  .badge-blue {
    background: var(--primary-soft);
    color: #60a5fa;
  }

  .badge-proc {
    background: var(--amber-soft);
    color: #fcd34d;
    cursor: pointer;
    transition: background 0.15s ease;
  }

  .badge-proc:hover:not(:disabled) {
    background: rgba(245, 158, 11, 0.3);
  }

  .file-count {
    font-size: 11px;
    color: var(--text-muted);
  }

  .paths-section {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .paths-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: none;
    border: none;
    color: var(--cyan);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    align-self: flex-start;
  }

  .paths-btn:hover {
    text-decoration: underline;
  }

  .paths-box {
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 6px 8px;
    max-height: 110px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
    user-select: text;
    cursor: text;
  }

  .paths-box code {
    font-family: Consolas, "Courier New", monospace;
    font-size: 10.5px;
    color: var(--text-secondary);
    word-break: break-all;
  }

  .empty-state {
    padding: 50px 20px;
    text-align: center;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
</style>
