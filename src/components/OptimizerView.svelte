<script>
  import { onMount } from 'svelte';
  import {
    Zap,
    Activity,
    Server,
    Power,
    RefreshCw,
    Search,
    ShieldCheck,
    ShieldAlert,
    Scissors,
    Play,
    Square,
    XCircle,
    CheckCircle2,
    Layers,
    Wifi,
    HardDrive,
    Terminal,
  } from 'lucide-svelte';
  import { callBackend, formatBytes } from '../lib/tauri.js';

  let { isAdmin = false, drives = [], onToast, onRelaunchAdmin } = $props();

  let subTab = $state('processes'); // 'processes' | 'startup' | 'services' | 'network'
  let ramStatus = $state(null);
  let lastOptimizeResult = $state(null);
  let isOptimizingRam = $state(false);
  let isLoading = $state(false);
  let livePolling = $state(true);
  let groupByApp = $state(true);
  let loadedTabs = $state(new Set(['processes']));

  let processes = $state([]);
  let startupApps = $state([]);
  let services = $state([]);
  let networkAdapters = $state([]);
  let hideVirtualAdapters = $state(true);

  let visibleAdapters = $derived.by(() => {
    const physical = networkAdapters.filter((n) => !n.is_virtual);
    if (!hideVirtualAdapters || physical.length === 0) return networkAdapters;
    return physical;
  });

  let searchQuery = $state('');
  let serviceFilter = $state('curated');
  let toolOutput = $state('');
  let toolRunning = $state(false);

  let groupedProcesses = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!groupByApp) {
      return processes
        .filter((p) => !q || p.name.toLowerCase().includes(q) || String(p.pid).includes(q))
        .slice(0, 120)
        .map((p) => ({
          key: String(p.pid),
          name: p.name,
          pids: [p.pid],
          memory_bytes: p.memory_bytes,
          formatted_memory: p.formatted_memory,
          is_protected: p.is_protected,
        }));
    }

    const map = new Map();
    for (const p of processes) {
      const k = p.name.toLowerCase();
      if (!map.has(k)) {
        map.set(k, {
          key: k,
          name: p.name,
          pids: [p.pid],
          memory_bytes: p.memory_bytes,
          is_protected: p.is_protected,
        });
      } else {
        const entry = map.get(k);
        entry.pids.push(p.pid);
        entry.memory_bytes += p.memory_bytes;
        entry.is_protected = entry.is_protected || p.is_protected;
      }
    }

    return Array.from(map.values())
      .filter((g) => !q || g.name.toLowerCase().includes(q))
      .sort((a, b) => b.memory_bytes - a.memory_bytes)
      .slice(0, 120)
      .map((g) => ({
        ...g,
        formatted_memory: formatBytes(g.memory_bytes),
      }));
  });

  let maxProcBytes = $derived(
    groupedProcesses.length > 0 ? Math.max(1, groupedProcesses[0].memory_bytes) : 1
  );

  let filteredStartup = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return startupApps.filter(
      (s) => !q || s.name.toLowerCase().includes(q) || s.command.toLowerCase().includes(q)
    );
  });

  let filteredServices = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return services
      .filter((srv) => {
        if (serviceFilter === 'curated' && srv.category === 'System') return false;
        if (serviceFilter === 'running' && srv.state !== 'Running') return false;
        if (q) {
          const hay = `${srv.name} ${srv.display_name} ${srv.recommendation}`.toLowerCase();
          if (!hay.includes(q)) return false;
        }
        return true;
      })
      .slice(0, 180);
  });

  let procTick = 0;

  async function refreshFast(includeProcesses = true) {
    if (isLoading) return;
    isLoading = true;
    try {
      const [ram, procs] = await Promise.all([
        callBackend('get_ram_status'),
        includeProcesses ? callBackend('get_running_processes') : Promise.resolve(null),
      ]);
      if (ram) ramStatus = ram;
      if (procs) processes = procs;
    } catch (err) {
      console.warn('Optimizer poll failed:', err);
    } finally {
      isLoading = false;
    }
  }

  async function loadSubTab(tab, force = false) {
    if (!force && loadedTabs.has(tab)) return;
    isLoading = true;
    try {
      if (tab === 'startup') {
        const res = await callBackend('get_startup_apps');
        if (res) startupApps = res;
      } else if (tab === 'services') {
        const res = await callBackend('get_services_list');
        if (res) services = res;
      } else if (tab === 'network') {
        const res = await callBackend('get_network_adapters').catch(() => []);
        if (res) networkAdapters = res;
      }
      const next = new Set(loadedTabs);
      next.add(tab);
      loadedTabs = next;
    } catch (err) {
      onToast?.('error', String(err));
    } finally {
      isLoading = false;
    }
  }

  function selectSubTab(tab) {
    subTab = tab;
    if (tab !== 'processes') {
      loadSubTab(tab);
    }
  }

  async function refreshActiveTab() {
    await refreshFast();
    if (subTab !== 'processes') {
      await loadSubTab(subTab, true);
    }
  }

  async function handleOptimizeRam() {
    if (isOptimizingRam) return;
    isOptimizingRam = true;
    try {
      const res = await callBackend('optimize_ram');
      lastOptimizeResult = res;
      onToast?.(
        'success',
        `RAM optimized: trimmed ${res.processes_trimmed} processes (${res.formatted_freed} available gained)`
      );
      await refreshFast();
    } catch (err) {
      onToast?.('error', String(err));
    } finally {
      isOptimizingRam = false;
    }
  }

  async function handleTrimGroup(row) {
    const results = await Promise.allSettled(
      row.pids.map((pid) => callBackend('trim_process_memory', { pid }))
    );
    const trimmed = results.filter((r) => r.status === 'fulfilled').length;
    if (trimmed > 0) {
      onToast?.('success', `Trimmed working set for ${row.name} (${trimmed} process${trimmed > 1 ? 'es' : ''})`);
      await refreshFast();
    } else {
      onToast?.('error', `Could not trim ${row.name} (access denied)`);
    }
  }

  async function handleKillGroup(row) {
    let killed = 0;
    for (const pid of row.pids) {
      try {
        await callBackend('kill_process_by_pid', { pid, name: row.name });
        killed++;
      } catch {
        // ignore
      }
    }
    if (killed > 0) {
      onToast?.('success', `Ended ${row.name}`);
      await refreshFast();
    } else {
      onToast?.('error', `Failed to end ${row.name}`);
    }
  }

  async function handleToggleStartup(app) {
    try {
      await callBackend('set_startup_enabled', {
        scope: app.scope,
        name: app.name,
        enable: !app.enabled,
      });
      onToast?.('success', `${app.name} ${!app.enabled ? 'enabled' : 'disabled'} at startup`);
      startupApps = await callBackend('get_startup_apps');
    } catch (err) {
      onToast?.('error', String(err));
    }
  }

  async function handleServiceAction(srv, action) {
    try {
      const msg = await callBackend('set_service_action', { name: srv.name, action });
      onToast?.('success', msg);
      services = await callBackend('get_services_list');
    } catch (err) {
      onToast?.('error', String(err));
    }
  }

  async function triggerNetworkTool(action, label) {
    toolRunning = true;
    toolOutput = `Running ${label}...`;
    try {
      const res = await callBackend('run_network_action', { action });
      toolOutput = res.output;
      onToast?.(res.success ? 'success' : 'error', `${label}: ${res.success ? 'Completed' : 'Failed'}`);
      if (action === 'renew_ip') {
        networkAdapters = await callBackend('get_network_adapters').catch(() => []);
      }
    } catch (err) {
      toolOutput = String(err);
      onToast?.('error', String(err));
    } finally {
      toolRunning = false;
    }
  }

  async function triggerSsdTrim(driveLetter) {
    toolRunning = true;
    toolOutput = `Running SSD Re-TRIM on ${driveLetter}...`;
    try {
      const out = await callBackend('run_ssd_trim', { driveLetter });
      toolOutput = out;
      onToast?.('success', `SSD TRIM completed on ${driveLetter}`);
    } catch (err) {
      toolOutput = String(err);
      onToast?.('error', String(err));
    } finally {
      toolRunning = false;
    }
  }

  onMount(() => {
    refreshFast(true);
    const timer = setInterval(() => {
      if (livePolling && subTab === 'processes' && !document.hidden) {
        procTick++;
        refreshFast(procTick % 2 === 0);
      }
    }, 1000);
    return () => clearInterval(timer);
  });
</script>

<div class="optimizer-page">
  <!-- Unified Memory & System Boost Dashboard -->
  <section class="memory-dashboard">
    <div class="mem-gauge-block">
      <div class="ring-wrap">
        <svg viewBox="0 0 100 100" class="ring-svg">
          <circle cx="50" cy="50" r="42" class="ring-bg" />
          <circle
            cx="50"
            cy="50"
            r="42"
            class="ring-fg {(ramStatus?.memory_load_pct || 0) > 80 ? 'hot' : ''}"
            stroke-dasharray="263.9"
            stroke-dashoffset={263.9 - (263.9 * (ramStatus?.memory_load_pct || 0)) / 100}
          />
        </svg>
        <div class="ring-center">
          <strong>{ramStatus?.memory_load_pct ?? 0}%</strong>
          <span>Used</span>
        </div>
      </div>

      <div class="mem-stats-col">
        <div class="mem-title-row">
          <h3>Physical Memory</h3>
          <button
            type="button"
            class="live-chip"
            onclick={() => (livePolling = !livePolling)}
            title="Click to pause or resume 1s live updates"
          >
            <i class="dot {livePolling ? 'on' : ''}"></i>
            {livePolling ? '1s Live' : 'Paused'}
          </button>
        </div>

        {#if ramStatus}
          <div class="ram-kv-grid">
            <div><span>In Use</span><strong>{ramStatus.used_formatted}</strong></div>
            <div><span>Available</span><strong class="cyan">{ramStatus.avail_formatted}</strong></div>
            <div><span>Total RAM</span><strong>{ramStatus.total_formatted}</strong></div>
            <div><span>Pagefile Free</span><strong>{ramStatus.pagefile_avail_formatted}</strong></div>
          </div>
        {/if}
      </div>
    </div>

    <div class="mem-actions-block">
      <div class="action-row">
        <button
          type="button"
          class="btn btn-primary btn-sm"
          disabled={isOptimizingRam}
          onclick={handleOptimizeRam}
        >
          <Zap size={14} />
          <span>{isOptimizingRam ? 'Optimizing...' : 'Optimize RAM'}</span>
        </button>
        <button type="button" class="btn btn-ghost btn-sm" onclick={refreshActiveTab} title="Refresh">
          <RefreshCw size={13} class={isLoading ? 'spin' : ''} />
        </button>
      </div>

      {#if lastOptimizeResult}
        <div class="reclaim-banner">
          <CheckCircle2 size={14} />
          <span>
            Last trim reclaimed <strong>{lastOptimizeResult.formatted_freed}</strong> across
            {lastOptimizeResult.processes_trimmed} processes.
          </span>
        </div>
      {/if}
    </div>
  </section>

  <!-- Sub-Navigation & Controls -->
  <div class="subnav-row">
    <div class="subtabs">
      <button
        type="button"
        class="subtab-btn {subTab === 'processes' ? 'active' : ''}"
        onclick={() => selectSubTab('processes')}
      >
        <Activity size={14} />
        <span>Running Apps ({groupedProcesses.length})</span>
      </button>
      <button
        type="button"
        class="subtab-btn {subTab === 'startup' ? 'active' : ''}"
        onclick={() => selectSubTab('startup')}
      >
        <Power size={14} />
        <span>Startup{loadedTabs.has('startup') ? ` (${startupApps.length})` : ''}</span>
      </button>
      <button
        type="button"
        class="subtab-btn {subTab === 'services' ? 'active' : ''}"
        onclick={() => selectSubTab('services')}
      >
        <Server size={14} />
        <span>Services{loadedTabs.has('services') ? ` (${services.length})` : ''}</span>
      </button>
      <button
        type="button"
        class="subtab-btn {subTab === 'network' ? 'active' : ''}"
        onclick={() => selectSubTab('network')}
      >
        <Wifi size={14} />
        <span>Network &amp; Disk</span>
      </button>
    </div>

    <div class="right-controls">
      {#if subTab === 'processes'}
        <button
          type="button"
          class="btn btn-ghost btn-sm"
          onclick={() => (groupByApp = !groupByApp)}
        >
          <Layers size={13} />
          <span>{groupByApp ? 'Grouped' : 'All PIDs'}</span>
        </button>
      {/if}
      {#if subTab !== 'network'}
        <div class="search-wrap">
          <Search size={14} class="s-icon" />
          <input type="text" placeholder="Filter..." bind:value={searchQuery} />
        </div>
      {/if}
    </div>
  </div>

  <!-- Running Processes Table -->
  {#if subTab === 'processes'}
    <div class="table-panel">
      <table class="data-table">
        <thead>
          <tr>
            <th>Application</th>
            <th class="col-instances" style="width: 110px;">{groupByApp ? 'Instances' : 'PID'}</th>
            <th class="col-ram" style="width: 210px;">RAM Usage</th>
            <th class="col-actions" style="width: 165px; text-align: right;">Actions</th>
          </tr>
        </thead>
        <tbody>
          {#each groupedProcesses as row (row.key)}
            <tr>
              <td>
                <div class="proc-name-cell">
                  <span class="proc-name">{row.name}</span>
                  {#if row.is_protected}
                    <span class="prot-badge">
                      <ShieldCheck size={11} />
                      Protected
                    </span>
                  {/if}
                </div>
              </td>
              <td class="mono-dim col-instances">
                {groupByApp ? `${row.pids.length} proc${row.pids.length > 1 ? 's' : ''}` : row.pids[0]}
              </td>
              <td>
                <div class="mem-bar-cell">
                  <span class="mem-val">{row.formatted_memory}</span>
                  <div class="mem-track">
                    <div
                      class="mem-fill"
                      style="width: {Math.max(3, Math.round((row.memory_bytes / maxProcBytes) * 100))}%"
                    ></div>
                  </div>
                </div>
              </td>
              <td class="actions-cell">
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  onclick={() => handleTrimGroup(row)}
                  title="Trim working set memory"
                >
                  <Scissors size={12} />
                  <span>Trim</span>
                </button>
                {#if !row.is_protected}
                  <button
                    type="button"
                    class="btn btn-danger btn-sm"
                    onclick={() => handleKillGroup(row)}
                    title="End process"
                  >
                    <XCircle size={12} />
                    <span>End</span>
                  </button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

  <!-- Startup Apps -->
  {:else if subTab === 'startup'}
    <div class="table-panel">
      {#if filteredStartup.length === 0}
        <p class="empty-msg">No Registry startup entries found.</p>
      {:else}
        <div class="startup-list">
          {#each filteredStartup as app (app.id)}
            <div class="startup-row">
              <div class="startup-info">
                <div class="startup-top">
                  <strong>{app.name}</strong>
                  <span class="scope-badge">{app.scope}</span>
                </div>
                <code class="cmd-line">{app.command}</code>
              </div>

              <button
                type="button"
                class="btn btn-sm {app.enabled ? 'btn-primary' : 'btn-ghost'}"
                onclick={() => handleToggleStartup(app)}
              >
                <Power size={12} />
                <span>{app.enabled ? 'Enabled' : 'Disabled'}</span>
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

  <!-- Windows Services -->
  {:else if subTab === 'services'}
    <div class="services-toolbar">
      <div class="filter-chips">
        <button
          type="button"
          class="chip-btn {serviceFilter === 'curated' ? 'active' : ''}"
          onclick={() => (serviceFilter = 'curated')}
        >
          Recommended &amp; Optional
        </button>
        <button
          type="button"
          class="chip-btn {serviceFilter === 'running' ? 'active' : ''}"
          onclick={() => (serviceFilter = 'running')}
        >
          Running Only
        </button>
        <button
          type="button"
          class="chip-btn {serviceFilter === 'all' ? 'active' : ''}"
          onclick={() => (serviceFilter = 'all')}
        >
          All Services
        </button>
      </div>

      {#if !isAdmin}
        <button type="button" class="btn btn-amber btn-sm" onclick={onRelaunchAdmin}>
          <ShieldAlert size={13} />
          <span>Elevate to Modify Services</span>
        </button>
      {/if}
    </div>

    <div class="table-panel">
      <div class="services-list">
        {#each filteredServices as srv (srv.name)}
          <div class="service-row">
            <div class="service-main">
              <div class="service-top">
                <strong>{srv.display_name}</strong>
                <code class="srv-id">{srv.name}</code>
                <span class="state-badge {srv.state === 'Running' ? 'run' : 'stop'}">
                  {srv.state}
                </span>
                {#if srv.category !== 'System'}
                  <span class="cat-badge {srv.category === 'Recommended' ? 'rec' : 'opt'}">
                    {srv.category}
                  </span>
                {/if}
              </div>
              <p class="srv-desc">{srv.recommendation}</p>
            </div>

            <div class="service-actions">
              {#if srv.is_protected}
                <span class="prot-badge">
                  <ShieldCheck size={11} />
                  Core OS
                </span>
              {:else}
                {#if srv.state === 'Running'}
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    disabled={!isAdmin}
                    onclick={() => handleServiceAction(srv, 'stop')}
                  >
                    <Square size={11} />
                    <span>Stop</span>
                  </button>
                {:else}
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    disabled={!isAdmin}
                    onclick={() => handleServiceAction(srv, 'start')}
                  >
                    <Play size={11} />
                    <span>Start</span>
                  </button>
                {/if}
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  disabled={!isAdmin}
                  onclick={() => handleServiceAction(srv, 'manual')}
                >
                  <span>Manual</span>
                </button>
                <button
                  type="button"
                  class="btn btn-danger btn-sm"
                  disabled={!isAdmin}
                  onclick={() => handleServiceAction(srv, 'disable')}
                >
                  <span>Disable</span>
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>

  <!-- Network & Disk Tools (Balanced 2-Row Layout) -->
  {:else}
    <div class="net-disk-layout">
      <div class="tools-grid">
        <section class="tool-card">
          <div class="tool-head">
            <Wifi size={17} class="text-cyan" />
            <div>
              <h4>Network &amp; DNS Repair</h4>
              <p>Flush DNS cache, test latency, renew DHCP leases, or reset Winsock / TCP/IP.</p>
            </div>
          </div>
          <div class="tool-btns">
            <button
              type="button"
              class="btn btn-primary btn-sm"
              disabled={toolRunning}
              onclick={() => triggerNetworkTool('flush_dns', 'Flush DNS Cache')}
            >
              Flush DNS
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              disabled={toolRunning}
              onclick={() => triggerNetworkTool('test_connectivity', 'DNS & Latency Ping Test')}
            >
              Test Ping
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              disabled={toolRunning}
              onclick={() => triggerNetworkTool('renew_ip', 'Release & Renew IP')}
            >
              Renew IP
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              disabled={toolRunning || !isAdmin}
              onclick={() => triggerNetworkTool('clear_arp', 'Clear ARP Cache')}
            >
              Clear ARP
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              disabled={toolRunning || !isAdmin}
              onclick={() => triggerNetworkTool('reset_winsock', 'Reset Winsock')}
            >
              Reset Winsock
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              disabled={toolRunning || !isAdmin}
              onclick={() => triggerNetworkTool('reset_tcpip', 'Reset TCP/IP Stack')}
            >
              Reset TCP/IP
            </button>
          </div>
        </section>

        <section class="tool-card">
          <div class="tool-head">
            <HardDrive size={17} class="text-emerald" />
            <div>
              <h4>SSD Re-TRIM &amp; Drive Optimization</h4>
              <p>Send TRIM hints to SSD blocks to sustain write speed (Admin required).</p>
            </div>
          </div>
          <div class="tool-btns">
            {#each drives as d}
              <button
                type="button"
                class="btn btn-ghost btn-sm"
                disabled={toolRunning || !isAdmin}
                onclick={() => triggerSsdTrim(d.drive)}
              >
                <HardDrive size={13} />
                <span>Re-TRIM {d.drive}</span>
              </button>
            {/each}
          </div>
        </section>
      </div>

      {#if toolOutput}
        <div class="console-out">
          <div class="console-head">
            <Terminal size={13} />
            <span>Command Output</span>
          </div>
          <pre>{toolOutput}</pre>
        </div>
      {/if}

      {#if networkAdapters.length > 0}
        <section class="tool-card">
          <div class="tool-head net-head-row">
            <div class="net-head-left">
              <Wifi size={16} class="text-blue" />
              <div>
                <h4>Active Network Adapters ({visibleAdapters.length}/{networkAdapters.length})</h4>
                <p>Live IPv4, Gateway, DNS, and link speed for connected interfaces.</p>
              </div>
            </div>
            {#if networkAdapters.some((n) => n.is_virtual) && networkAdapters.some((n) => !n.is_virtual)}
              <button
                type="button"
                class="btn btn-ghost btn-sm"
                onclick={() => (hideVirtualAdapters = !hideVirtualAdapters)}
              >
                <span>{hideVirtualAdapters ? 'Show Virtual' : 'Hide Virtual'}</span>
              </button>
            {/if}
          </div>
          <div class="adapters-grid">
            {#each visibleAdapters as nic (nic.name + nic.mac)}
              <div class="nic-box {nic.is_virtual ? 'virtual' : 'primary'}">
                <div class="nic-top">
                  <div class="nic-title-wrap">
                    <strong>{nic.name}</strong>
                    <span class="state-badge {nic.is_virtual ? 'stop' : 'run'}">
                      {nic.is_virtual ? 'Virtual' : 'Primary'}
                    </span>
                  </div>
                  <span class="scope-badge mac-badge">{nic.mac}</span>
                </div>
                <div class="nic-grid">
                  <span>IPv4: <strong>{nic.ipv4}</strong></span>
                  <span>Gateway: <strong>{nic.gateway}</strong></span>
                  <span>DNS: <strong>{nic.dns_servers}</strong></span>
                  {#if nic.link_speed && nic.link_speed !== '-'}
                    <span>Link Speed: <strong>{nic.link_speed}</strong></span>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/if}
    </div>
  {/if}
</div>

<style>
  .optimizer-page {
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100%;
    min-height: 0;
    min-width: 0;
  }

  .memory-dashboard {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 15px 18px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    flex-wrap: wrap;
  }

  .mem-gauge-block {
    display: flex;
    align-items: center;
    gap: 16px;
    flex: 1;
    min-width: 290px;
  }

  .ring-wrap {
    position: relative;
    width: 88px;
    height: 88px;
    flex-shrink: 0;
  }

  .ring-svg {
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
  }

  .ring-bg {
    fill: none;
    stroke: var(--bg-base);
    stroke-width: 9;
  }

  .ring-fg {
    fill: none;
    stroke: var(--cyan);
    stroke-width: 9;
    stroke-linecap: round;
    transition: stroke-dashoffset 0.35s ease;
  }

  .ring-fg.hot {
    stroke: var(--rose);
  }

  .ring-center {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }

  .ring-center strong {
    font-size: 17px;
    font-weight: 800;
  }

  .ring-center span {
    font-size: 10px;
    color: var(--text-muted);
  }

  .mem-stats-col {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .mem-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .mem-title-row h3 {
    font-size: 14px;
    font-weight: 700;
  }

  .live-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-secondary);
    background: var(--bg-base);
    border: 1px solid var(--border);
    padding: 2px 8px;
    border-radius: var(--radius-full);
    cursor: pointer;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-muted);
  }

  .dot.on {
    background: var(--emerald);
    box-shadow: 0 0 7px rgba(16, 185, 129, 0.8);
  }

  .ram-kv-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 5px 16px;
    font-size: 12px;
  }

  .ram-kv-grid div {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }

  .ram-kv-grid span {
    color: var(--text-secondary);
  }

  .ram-kv-grid strong.cyan {
    color: var(--cyan);
  }

  .mem-actions-block {
    flex: 1.1;
    min-width: 290px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .action-row {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }

  .reclaim-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--emerald-soft);
    border: 1px solid rgba(16, 185, 129, 0.35);
    border-radius: var(--radius-sm);
    padding: 7px 11px;
    font-size: 12px;
    color: #6ee7b7;
  }

  .subnav-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .subtabs {
    display: flex;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 4px;
    gap: 4px;
    flex-wrap: wrap;
  }

  .subtab-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 11px;
    border-radius: var(--radius-sm);
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .subtab-btn.active {
    background: var(--primary);
    color: #fff;
  }

  .right-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .search-wrap {
    position: relative;
    min-width: 180px;
    display: flex;
    align-items: center;
  }

  .search-wrap :global(.s-icon) {
    position: absolute;
    left: 10px;
    color: var(--text-muted);
  }

  .search-wrap input {
    width: 100%;
    padding: 7px 10px 7px 30px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .table-panel {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: auto;
    flex: 1;
    min-height: 220px;
    max-height: calc(100vh - 305px);
  }

  .data-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }

  .data-table th {
    position: sticky;
    top: 0;
    background: var(--bg-surface);
    text-align: left;
    padding: 9px 14px;
    font-size: 11px;
    text-transform: uppercase;
    color: var(--text-muted);
    border-bottom: 1px solid var(--border);
    z-index: 2;
  }

  .data-table td {
    padding: 8px 14px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    vertical-align: middle;
  }

  .proc-name-cell {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .proc-name {
    font-weight: 600;
  }

  .prot-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: var(--emerald-soft);
    color: #6ee7b7;
  }

  .mono-dim {
    font-family: Consolas, monospace;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .mem-bar-cell {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .mem-val {
    width: 78px;
    font-weight: 700;
    color: var(--cyan);
    font-size: 12px;
    flex-shrink: 0;
  }

  .mem-track {
    flex: 1;
    height: 6px;
    background: var(--bg-base);
    border-radius: var(--radius-full);
    overflow: hidden;
    min-width: 50px;
  }

  .mem-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--primary), var(--cyan));
  }

  .actions-cell {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .startup-list,
  .services-list {
    display: flex;
    flex-direction: column;
  }

  .startup-row,
  .service-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 10px 15px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
    flex-wrap: wrap;
  }

  .startup-info,
  .service-main {
    flex: 1;
    min-width: 240px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .startup-top,
  .service-top {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
    font-size: 13px;
  }

  .scope-badge,
  .srv-id {
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: var(--radius-sm);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-secondary);
  }

  .cmd-line {
    font-family: Consolas, monospace;
    font-size: 11px;
    color: var(--text-muted);
    word-break: break-all;
  }

  .services-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .filter-chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .chip-btn {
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

  .state-badge {
    font-size: 10px;
    font-weight: 700;
    padding: 2px 7px;
    border-radius: var(--radius-full);
  }

  .state-badge.run {
    background: var(--emerald-soft);
    color: #6ee7b7;
  }

  .state-badge.stop {
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-muted);
  }

  .cat-badge {
    font-size: 10px;
    font-weight: 700;
    padding: 2px 7px;
    border-radius: var(--radius-full);
  }

  .cat-badge.rec {
    background: var(--primary-soft);
    color: #93c5fd;
  }

  .cat-badge.opt {
    background: var(--amber-soft);
    color: #fcd34d;
  }

  .srv-desc {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .service-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .net-disk-layout {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .tools-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
    gap: 14px;
  }

  .tool-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 15px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .tool-head {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .tool-head h4 {
    font-size: 14px;
    font-weight: 700;
  }

  .tool-head p {
    font-size: 12px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .tool-btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .adapters-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
    gap: 10px;
  }

  .nic-box {
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .nic-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
  }

  .nic-grid {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .nic-grid strong {
    color: var(--text-main);
  }

  .console-out {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .console-head {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
    text-transform: uppercase;
  }

  .console-out pre {
    font-family: Consolas, monospace;
    font-size: 11.5px;
    color: var(--text-secondary);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 160px;
    overflow-y: auto;
  }

  .empty-msg {
    padding: 30px;
    text-align: center;
    color: var(--text-muted);
    font-size: 13px;
  }

  .net-head-row {
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
  }

  .net-head-left {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .nic-title-wrap {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    flex-wrap: wrap;
  }

  .mac-badge {
    white-space: nowrap;
    flex-shrink: 0;
  }

  .nic-box.primary {
    border-color: rgba(59, 130, 246, 0.35);
  }

  .table-panel {
    overflow-x: auto;
  }

  @media (max-width: 860px) {
    .memory-dashboard {
      flex-direction: column;
      align-items: stretch;
    }

    .mem-gauge-block,
    .mem-actions-block {
      min-width: 0;
    }

    .mem-track {
      display: none;
    }

    .col-ram {
      width: 110px !important;
    }

    .col-actions {
      width: 130px !important;
    }

    .table-panel {
      max-height: calc(100vh - 360px);
    }
  }

  @media (max-width: 620px) {
    .col-instances {
      display: none;
    }

    .data-table th,
    .data-table td {
      padding: 8px 10px;
    }

    .tools-grid,
    .adapters-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
