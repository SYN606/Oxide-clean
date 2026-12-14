<script>
  import { onMount } from 'svelte';
  import {
    Cpu,
    Thermometer,
    Activity,
    Clock,
    Monitor,
    RefreshCw,
    Pause,
    Play,
    ShieldAlert,
    Zap,
    Server,
    Wifi,
    ArrowDown,
    ArrowUp,
  } from 'lucide-svelte';
  import { callBackend } from '../lib/tauri.js';

  let { isAdmin = false, onRelaunchAdmin, onOpenOptimizer } = $props();

  let telemetry = $state(null);
  let topProcesses = $state([]);
  let cpuHistory = $state([]);
  let ramHistory = $state([]);
  let gpuTempHistory = $state([]);
  let livePolling = $state(true);
  let isFetching = $state(false);
  let tickCount = 0;

  async function pollOnce() {
    if (isFetching) return;
    isFetching = true;
    try {
      const shouldFetchProcs = tickCount % 3 === 0;
      tickCount++;
      const [data, procs] = await Promise.all([
        callBackend('get_system_telemetry'),
        shouldFetchProcs ? callBackend('get_running_processes') : Promise.resolve(null),
      ]);
      if (data) {
        telemetry = data;
        cpuHistory = [...cpuHistory.slice(-44), data.cpu_usage_pct];
        ramHistory = [...ramHistory.slice(-44), data.ram_usage_pct];
        if (data.gpu_temp_c !== null && data.gpu_temp_c !== undefined) {
          gpuTempHistory = [...gpuTempHistory.slice(-44), data.gpu_temp_c];
        }
      }
      if (procs) {
        topProcesses = procs.slice(0, 6);
      }
    } finally {
      isFetching = false;
    }
  }

  function buildLinePoints(values, maxVal = 100, w = 420, h = 130) {
    if (!values || values.length < 2) return '';
    const step = w / Math.max(1, values.length - 1);
    return values
      .map((v, i) => {
        const clamped = Math.max(0, Math.min(maxVal, v));
        const x = (i * step).toFixed(1);
        const y = (h - (clamped / maxVal) * (h - 14) - 7).toFixed(1);
        return `${x},${y}`;
      })
      .join(' ');
  }

  function buildAreaPath(values, maxVal = 100, w = 420, h = 130) {
    const pts = buildLinePoints(values, maxVal, w, h);
    if (!pts) return '';
    return `M 0,${h} L ${pts.split(' ').join(' L ')} L ${w},${h} Z`;
  }

  function tempLevel(tempC) {
    if (tempC >= 80) return { label: 'Hot', cls: 'hot' };
    if (tempC >= 60) return { label: 'Warm', cls: 'warm' };
    return { label: 'Cool', cls: 'cool' };
  }

  function peakOf(arr) {
    if (!arr || arr.length === 0) return 0;
    return Math.max(...arr);
  }

  function avgOf(arr) {
    if (!arr || arr.length === 0) return 0;
    return arr.reduce((a, b) => a + b, 0) / arr.length;
  }

  onMount(() => {
    pollOnce();
    const timer = setInterval(() => {
      if (livePolling) pollOnce();
    }, 1000);
    return () => clearInterval(timer);
  });
</script>

<div class="monitor-page">
  <!-- Top Control Bar -->
  <div class="top-strip">
    <div class="strip-left">
      <span class="live-dot {livePolling ? 'active' : ''}"></span>
      <div>
        <strong>Real-Time Hardware &amp; Thermal Telemetry</strong>
        <span>Sampling every 1 second while active</span>
      </div>
    </div>

    <div class="strip-actions">
      <button
        type="button"
        class="btn btn-ghost btn-sm"
        onclick={() => (livePolling = !livePolling)}
      >
        {#if livePolling}
          <Pause size={13} />
          <span>Pause (1s)</span>
        {:else}
          <Play size={13} />
          <span>Resume (1s)</span>
        {/if}
      </button>
      <button type="button" class="btn btn-primary btn-sm" disabled={isFetching} onclick={pollOnce}>
        <RefreshCw size={13} class={isFetching ? 'spin' : ''} />
        <span>Sample</span>
      </button>
    </div>
  </div>

  {#if telemetry}
    <!-- Row 1: 4 KPI Summary Cards -->
    <div class="kpi-grid">
      <div class="kpi-card">
        <div class="kpi-top">
          <span class="kpi-label">CPU Load</span>
          <Cpu size={16} class="text-blue" />
        </div>
        <strong class="kpi-val">{telemetry.cpu_usage_pct.toFixed(1)}%</strong>
        <div class="kpi-bar">
          <div
            class="kpi-fill blue {telemetry.cpu_usage_pct > 85 ? 'hot' : ''}"
            style="width: {telemetry.cpu_usage_pct}%"
          ></div>
        </div>
        <span class="kpi-sub">{telemetry.cpu_cores} Logical Cores</span>
      </div>

      <div class="kpi-card">
        <div class="kpi-top">
          <span class="kpi-label">Memory Load</span>
          <Activity size={16} class="text-cyan" />
        </div>
        <strong class="kpi-val">{telemetry.ram_usage_pct}%</strong>
        <div class="kpi-bar">
          <div
            class="kpi-fill cyan {telemetry.ram_usage_pct > 85 ? 'hot' : ''}"
            style="width: {telemetry.ram_usage_pct}%"
          ></div>
        </div>
        <span class="kpi-sub">{telemetry.ram_used_formatted} / {telemetry.ram_total_formatted}</span>
      </div>

      <div class="kpi-card">
        <div class="kpi-top">
          <span class="kpi-label">GPU Thermals</span>
          <Monitor size={16} class="text-amber" />
        </div>
        {#if telemetry.gpu_temp_c !== null && telemetry.gpu_temp_c !== undefined}
          {@const lvl = tempLevel(telemetry.gpu_temp_c)}
          <div class="kpi-val-row">
            <strong class="kpi-val">{telemetry.gpu_temp_c}°C</strong>
            <span class="temp-pill {lvl.cls}">{lvl.label}</span>
          </div>
          <div class="kpi-bar">
            <div class="kpi-fill amber" style="width: {telemetry.gpu_usage_pct ?? 0}%"></div>
          </div>
          <span class="kpi-sub">Core Load: {telemetry.gpu_usage_pct ?? 0}%</span>
        {:else}
          <strong class="kpi-val muted">N/A</strong>
          <span class="kpi-sub">No NVIDIA NVML GPU</span>
        {/if}
      </div>

      <div class="kpi-card">
        <div class="kpi-top">
          <span class="kpi-label">ACPI Thermal / Uptime</span>
          <Thermometer size={16} class="text-emerald" />
        </div>
        {#if telemetry.thermal_zones.length > 0}
          {@const mainZone = telemetry.thermal_zones[0]}
          {@const lvl = tempLevel(mainZone.temp_c)}
          <div class="kpi-val-row">
            <strong class="kpi-val">{mainZone.temp_c.toFixed(1)}°C</strong>
            <span class="temp-pill {lvl.cls}">{lvl.label}</span>
          </div>
        {:else}
          <strong class="kpi-val">{telemetry.uptime_formatted}</strong>
        {/if}
        <div class="uptime-mini">
          <Clock size={12} />
          <span>Uptime: <strong>{telemetry.uptime_formatted}</strong></span>
        </div>
      </div>

      <div class="kpi-card">
        <div class="kpi-top">
          <span class="kpi-label">Network I/O</span>
          <Wifi size={16} class="text-cyan" />
        </div>
        <div class="net-rates">
          <div class="net-line">
            <ArrowDown size={13} class="text-emerald" />
            <span>Down</span>
            <strong>{telemetry.net_rx_formatted}</strong>
          </div>
          <div class="net-line">
            <ArrowUp size={13} class="text-blue" />
            <span>Up</span>
            <strong>{telemetry.net_tx_formatted}</strong>
          </div>
        </div>
        <span class="kpi-sub">Active Interfaces</span>
      </div>
    </div>

    <!-- Row 2: Large Live Charts (2 Columns) -->
    <div class="charts-grid">
      <section class="panel-card">
        <div class="panel-head">
          <div>
            <h3>CPU &amp; Memory Load History</h3>
            <p title={telemetry.cpu_name}>{telemetry.cpu_name}</p>
          </div>
          <div class="chart-stats">
            <span>Avg: <strong>{avgOf(cpuHistory).toFixed(1)}%</strong></span>
            <span>Peak: <strong>{peakOf(cpuHistory).toFixed(1)}%</strong></span>
          </div>
        </div>

        <div class="chart-box">
          <svg viewBox="0 0 420 130" preserveAspectRatio="none">
            <line x1="0" y1="32" x2="420" y2="32" stroke="rgba(255,255,255,0.05)" />
            <line x1="0" y1="65" x2="420" y2="65" stroke="rgba(255,255,255,0.05)" />
            <line x1="0" y1="98" x2="420" y2="98" stroke="rgba(255,255,255,0.05)" />
            {#if ramHistory.length >= 2}
              <polyline
                fill="none"
                stroke="rgba(6, 182, 212, 0.55)"
                stroke-width="1.6"
                stroke-dasharray="4 3"
                points={buildLinePoints(ramHistory, 100)}
              />
            {/if}
            {#if cpuHistory.length >= 2}
              <path d={buildAreaPath(cpuHistory, 100)} fill="rgba(59, 130, 246, 0.16)" />
              <polyline
                fill="none"
                stroke="var(--primary)"
                stroke-width="2.2"
                points={buildLinePoints(cpuHistory, 100)}
              />
            {/if}
          </svg>
          <div class="legend-row">
            <span><i class="dot blue"></i> CPU Load ({telemetry.cpu_usage_pct.toFixed(1)}%)</span>
            <span><i class="dot cyan"></i> RAM Load ({telemetry.ram_usage_pct}%)</span>
          </div>
        </div>
      </section>

      <section class="panel-card">
        <div class="panel-head">
          <div>
            <h3>GPU Thermal &amp; VRAM Telemetry</h3>
            <p>{telemetry.gpu_name || 'No NVIDIA NVML sensor detected'}</p>
          </div>
          {#if gpuTempHistory.length > 0}
            <div class="chart-stats">
              <span>Now: <strong>{telemetry.gpu_temp_c}°C</strong></span>
              <span>Peak: <strong>{peakOf(gpuTempHistory)}°C</strong></span>
            </div>
          {/if}
        </div>

        <div class="chart-box">
          {#if gpuTempHistory.length >= 2}
            <svg viewBox="0 0 420 130" preserveAspectRatio="none">
              <line x1="0" y1="32" x2="420" y2="32" stroke="rgba(255,255,255,0.05)" />
              <line x1="0" y1="65" x2="420" y2="65" stroke="rgba(255,255,255,0.05)" />
              <line x1="0" y1="98" x2="420" y2="98" stroke="rgba(255,255,255,0.05)" />
              <path d={buildAreaPath(gpuTempHistory, 100)} fill="rgba(245, 158, 11, 0.16)" />
              <polyline
                fill="none"
                stroke="var(--amber)"
                stroke-width="2.2"
                points={buildLinePoints(gpuTempHistory, 100)}
              />
            </svg>
          {:else}
            <div class="chart-placeholder">
              <Thermometer size={22} />
              <span>{telemetry.gpu_name ? 'Collecting GPU temperature samples...' : 'NVIDIA NVML GPU not detected on this system'}</span>
            </div>
          {/if}

          {#if telemetry.gpu_vram_total_mb}
            <div class="vram-strip">
              <span>VRAM: <strong>{telemetry.gpu_vram_used_mb} MB / {telemetry.gpu_vram_total_mb} MB</strong></span>
              <div class="vram-track">
                <div
                  class="vram-fill"
                  style="width: {Math.round(((telemetry.gpu_vram_used_mb || 0) / telemetry.gpu_vram_total_mb) * 100)}%"
                ></div>
              </div>
            </div>
          {/if}
        </div>
      </section>
    </div>

    <!-- Row 3: Bottom Detail Panels (ACPI Sensors + Top Resource Consumers) -->
    <div class="details-grid">
      <section class="panel-card">
        <div class="panel-head">
          <div>
            <h3>Motherboard &amp; ACPI Thermal Zones</h3>
            <p>Windows WMI ACPI (`MSAcpi_ThermalZoneTemperature`)</p>
          </div>
          <Thermometer size={17} class="text-rose" />
        </div>

        {#if telemetry.thermal_zones.length > 0}
          <div class="zones-list">
            {#each telemetry.thermal_zones as z}
              {@const lvl = tempLevel(z.temp_c)}
              <div class="zone-row">
                <div>
                  <strong>{z.name}</strong>
                  <span>{z.source}</span>
                </div>
                <span class="temp-pill {lvl.cls}">{z.temp_c.toFixed(1)}°C • {lvl.label}</span>
              </div>
            {/each}
          </div>
        {:else}
          <div class="acpi-empty">
            <p>{telemetry.thermal_note || 'No ACPI thermal sensors exposed.'}</p>
            {#if !isAdmin}
              <button type="button" class="btn btn-amber btn-sm" onclick={onRelaunchAdmin}>
                <ShieldAlert size={13} />
                <span>Restart as Administrator</span>
              </button>
            {/if}
          </div>
        {/if}
      </section>

      <section class="panel-card">
        <div class="panel-head">
          <div>
            <h3>Top Memory Consumers</h3>
            <p>Live active processes consuming physical RAM</p>
          </div>
          {#if onOpenOptimizer}
            <button type="button" class="btn btn-ghost btn-sm" onclick={onOpenOptimizer}>
              <Zap size={13} />
              <span>Open Optimizer</span>
            </button>
          {/if}
        </div>

        <div class="top-procs-list">
          {#each topProcesses as proc (proc.pid)}
            <div class="top-proc-row">
              <div class="proc-left">
                <Server size={13} class="text-muted" />
                <span class="proc-name">{proc.name}</span>
                <span class="proc-pid">PID {proc.pid}</span>
              </div>
              <strong class="proc-mem">{proc.formatted_memory}</strong>
            </div>
          {/each}
        </div>
      </section>
    </div>
  {:else}
    <div class="loading-box">
      <RefreshCw size={22} class="spin" />
      <span>Initializing hardware telemetry...</span>
    </div>
  {/if}
</div>

<style>
  .monitor-page {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 100%;
  }

  .top-strip {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 11px 16px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .strip-left {
    display: flex;
    align-items: center;
    gap: 11px;
  }

  .live-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--text-muted);
    flex-shrink: 0;
  }

  .live-dot.active {
    background: var(--emerald);
    box-shadow: 0 0 8px rgba(16, 185, 129, 0.8);
  }

  .strip-left div {
    display: flex;
    flex-direction: column;
    font-size: 13px;
  }

  .strip-left span {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .strip-actions {
    display: flex;
    gap: 8px;
  }

  /* Row 1: KPI Cards */
  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 12px;
  }

  .kpi-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .kpi-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .kpi-label {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.3px;
  }

  .kpi-val-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .kpi-val {
    font-size: 24px;
    font-weight: 800;
    color: var(--text-main);
    line-height: 1.1;
  }

  .kpi-val.muted {
    color: var(--text-muted);
  }

  .kpi-bar {
    height: 6px;
    background: var(--bg-base);
    border-radius: var(--radius-full);
    overflow: hidden;
  }

  .kpi-fill {
    height: 100%;
    transition: width 0.3s ease;
  }

  .kpi-fill.blue {
    background: var(--primary);
  }

  .kpi-fill.cyan {
    background: var(--cyan);
  }

  .kpi-fill.amber {
    background: var(--amber);
  }

  .kpi-fill.hot {
    background: var(--rose);
  }

  .kpi-sub {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .uptime-mini {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
    margin-top: auto;
  }

  .net-rates {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .net-line {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
  }

  .net-line span {
    color: var(--text-secondary);
    flex: 1;
  }

  .net-line strong {
    color: var(--cyan);
  }

  /* Row 2: Charts */
  .charts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 360px), 1fr));
    gap: 14px;
  }

  .details-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 14px;
  }

  .panel-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 15px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 10px;
  }

  .panel-head h3 {
    font-size: 14px;
    font-weight: 700;
  }

  .panel-head p {
    font-size: 11.5px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .chart-stats {
    display: flex;
    gap: 12px;
    font-size: 11.5px;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .chart-stats strong {
    color: var(--text-main);
  }

  .chart-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .chart-box svg {
    width: 100%;
    height: 135px;
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }

  .chart-placeholder {
    height: 135px;
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--text-muted);
    font-size: 12px;
    text-align: center;
    padding: 12px;
  }

  .legend-row {
    display: flex;
    gap: 16px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .legend-row span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }

  .dot.blue {
    background: var(--primary);
  }

  .dot.cyan {
    background: var(--cyan);
  }

  .vram-strip {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .vram-track {
    flex: 1;
    height: 6px;
    background: var(--bg-base);
    border-radius: var(--radius-full);
    overflow: hidden;
  }

  .vram-fill {
    height: 100%;
    background: var(--amber);
  }

  .temp-pill {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: var(--radius-full);
  }

  .temp-pill.cool {
    background: var(--emerald-soft);
    color: #6ee7b7;
  }

  .temp-pill.warm {
    background: var(--amber-soft);
    color: #fcd34d;
  }

  .temp-pill.hot {
    background: var(--rose-soft);
    color: #fda4af;
  }

  .zones-list,
  .top-procs-list {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .zone-row,
  .top-proc-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 9px 12px;
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    font-size: 12.5px;
  }

  .zone-row span {
    display: block;
    font-size: 10.5px;
    color: var(--text-muted);
  }

  .proc-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .proc-name {
    font-weight: 600;
  }

  .proc-pid {
    font-size: 11px;
    color: var(--text-muted);
    font-family: Consolas, monospace;
  }

  .proc-mem {
    color: var(--cyan);
    font-size: 12.5px;
  }

  .acpi-empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .loading-box {
    padding: 60px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--text-secondary);
  }
</style>
