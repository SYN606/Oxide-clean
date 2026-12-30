<script>
  import {
    SlidersHorizontal,
    Plus,
    Trash2,
    Terminal,
    ShieldAlert,
    CheckCircle2,
    RefreshCw,
  } from 'lucide-svelte';
  import { callBackend } from '../lib/tauri.js';

  let { settings, isAdmin = false, onSaveSettings, onRelaunchAdmin } = $props();

  let newExclusion = $state('');
  let dismRunning = $state(false);
  let dismOutput = $state('');
  let dismError = $state('');
  let scheduleMsg = $state('');
  let scheduleErr = $state('');

  const themes = [
    { id: 'cyan', label: 'Obsidian Cyan', color: '#3b82f6' },
    { id: 'violet', label: 'Midnight Violet', color: '#8b5cf6' },
    { id: 'emerald', label: 'Emerald Matrix', color: '#10b981' },
    { id: 'amber', label: 'Amber Oxide', color: '#f59e0b' },
  ];

  function updateTheme(themeId) {
    onSaveSettings({ ...settings, theme: themeId });
  }

  function updateAge(hours) {
    onSaveSettings({ ...settings, temp_min_age_hours: Number(hours) });
  }

  function updateLargeMin(mb) {
    onSaveSettings({ ...settings, large_file_min_mb: Number(mb) });
  }

  function toggleHideEmpty() {
    onSaveSettings({ ...settings, hide_empty_items: !settings.hide_empty_items });
  }

  function toggleMinimizeToTray() {
    onSaveSettings({ ...settings, minimize_to_tray: !settings.minimize_to_tray });
  }

  async function toggleLaunchAtStartup() {
    const next = !settings.launch_at_startup;
    scheduleMsg = '';
    scheduleErr = '';
    try {
      const msg = await callBackend('set_launch_at_startup', { enabled: next });
      scheduleMsg = msg;
      onSaveSettings({ ...settings, launch_at_startup: next });
    } catch (err) {
      scheduleErr = String(err);
    }
  }

  async function updateSchedule(enabled, frequency) {
    scheduleMsg = '';
    scheduleErr = '';
    try {
      const msg = await callBackend('set_cleanup_schedule', { enabled, frequency });
      scheduleMsg = msg;
      onSaveSettings({
        ...settings,
        scheduled_clean_enabled: enabled,
        scheduled_clean_frequency: frequency,
      });
    } catch (err) {
      scheduleErr = String(err);
    }
  }

  function addExclusion() {
    const trimmed = newExclusion.trim();
    if (!trimmed) return;
    if (!settings.excluded_paths.includes(trimmed)) {
      onSaveSettings({
        ...settings,
        excluded_paths: [...settings.excluded_paths, trimmed],
      });
    }
    newExclusion = '';
  }

  function removeExclusion(path) {
    onSaveSettings({
      ...settings,
      excluded_paths: settings.excluded_paths.filter((p) => p !== path),
    });
  }

  async function triggerDism() {
    dismRunning = true;
    dismOutput = '';
    dismError = '';
    try {
      const out = await callBackend('run_dism_cleanup');
      dismOutput = out;
    } catch (err) {
      dismError = String(err);
    } finally {
      dismRunning = false;
    }
  }
</script>

<div class="settings-view">
  <!-- Safety & Filtering -->
  <section class="settings-card">
    <div class="card-head">
      <SlidersHorizontal size={17} />
      <div>
        <h3>Cleaning Safety &amp; Filters</h3>
        <p>Control how temporary directories and UI defaults behave across all drives.</p>
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Color Theme</strong>
        <span>Customize the accent and surface palette across the entire app.</span>
      </div>
      <div class="theme-pills">
        {#each themes as t}
          <button
            type="button"
            class="theme-pill {(settings.theme || 'cyan') === t.id ? 'active' : ''}"
            onclick={() => updateTheme(t.id)}
          >
            <i class="theme-dot" style="background: {t.color}"></i>
            <span>{t.label}</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Temporary File Age Guard</strong>
        <span>Skip recent files in User Temp and Windows Temp to protect active installers.</span>
      </div>
      <select
        class="setting-select"
        value={settings.temp_min_age_hours}
        onchange={(e) => updateAge(e.target.value)}
      >
        <option value={0}>Clean all files (0 hours)</option>
        <option value={24}>Older than 24 hours (Recommended)</option>
        <option value={168}>Older than 7 days</option>
      </select>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Hide Empty (0 B) Cleaner Rules</strong>
        <span>Collapse rules with no detected junk out of the main cleaner grid by default.</span>
      </div>
      <button
        type="button"
        class="btn {settings.hide_empty_items ? 'btn-primary' : 'btn-ghost'}"
        onclick={toggleHideEmpty}
      >
        {settings.hide_empty_items ? 'Hidden' : 'Visible'}
      </button>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Default Large File Threshold</strong>
        <span>Minimum file size pre-selected in the Large File Analyzer.</span>
      </div>
      <select
        class="setting-select"
        value={settings.large_file_min_mb}
        onchange={(e) => updateLargeMin(e.target.value)}
      >
        <option value={50}>50 MB+</option>
        <option value={100}>100 MB+ (Recommended)</option>
        <option value={250}>250 MB+</option>
        <option value={500}>500 MB+</option>
        <option value={1024}>1 GB+</option>
      </select>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Launch at Windows Startup</strong>
        <span>Automatically start OxideClean when you sign in to Windows.</span>
      </div>
      <button
        type="button"
        class="btn {settings.launch_at_startup ? 'btn-primary' : 'btn-ghost'}"
        onclick={toggleLaunchAtStartup}
      >
        {settings.launch_at_startup ? 'Enabled' : 'Disabled'}
      </button>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Minimize to System Tray on Close</strong>
        <span>Keep OxideClean running in the Windows tray for quick Clean &amp; RAM Optimize access.</span>
      </div>
      <button
        type="button"
        class="btn {settings.minimize_to_tray ? 'btn-primary' : 'btn-ghost'}"
        onclick={toggleMinimizeToTray}
      >
        {settings.minimize_to_tray ? 'Enabled' : 'Disabled'}
      </button>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <strong>Scheduled Background Cleanup</strong>
        <span>Run silent safe-cache cleanup automatically via Windows Task Scheduler (03:00 AM).</span>
      </div>
      <div class="schedule-controls">
        <select
          class="setting-select"
          value={settings.scheduled_clean_frequency || 'WEEKLY'}
          onchange={(e) => updateSchedule(Boolean(settings.scheduled_clean_enabled), e.target.value)}
        >
          <option value="WEEKLY">Weekly (Sundays)</option>
          <option value="DAILY">Daily</option>
        </select>
        <button
          type="button"
          class="btn {settings.scheduled_clean_enabled ? 'btn-primary' : 'btn-ghost'}"
          disabled={!isAdmin}
          onclick={() =>
            updateSchedule(!settings.scheduled_clean_enabled, settings.scheduled_clean_frequency || 'WEEKLY')}
        >
          {settings.scheduled_clean_enabled ? 'Scheduled' : 'Enable Schedule'}
        </button>
      </div>
    </div>

    {#if scheduleMsg}
      <p class="sched-msg ok">{scheduleMsg}</p>
    {/if}
    {#if scheduleErr}
      <p class="sched-msg err">{scheduleErr}</p>
    {/if}
  </section>

  <!-- Exclusions -->
  <section class="settings-card">
    <div class="card-head">
      <ShieldAlert size={17} />
      <div>
        <h3>Protected Folder Exclusions</h3>
        <p>Paths added here are always skipped during both System Cleaner and Large File scans.</p>
      </div>
    </div>

    <div class="exclusion-input-row">
      <input
        type="text"
        bind:value={newExclusion}
        placeholder="Paste folder path to exclude (e.g. C:\Users\Name\AppData\Local\Temp\MyApp)"
        onkeydown={(e) => e.key === 'Enter' && addExclusion()}
      />
      <button type="button" class="btn btn-primary" onclick={addExclusion}>
        <Plus size={14} />
        <span>Add Exclusion</span>
      </button>
    </div>

    {#if settings.excluded_paths.length === 0}
      <p class="no-exclusions">No excluded paths configured.</p>
    {:else}
      <div class="exclusions-list">
        {#each settings.excluded_paths as p}
          <div class="excl-item">
            <code>{p}</code>
            <button type="button" class="remove-btn" onclick={() => removeExclusion(p)} title="Remove">
              <Trash2 size={13} />
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  <!-- Windows Component Store (DISM) -->
  <section class="settings-card">
    <div class="card-head">
      <Terminal size={17} />
      <div>
        <h3>Windows Component Store Cleanup (WinSxS / DISM)</h3>
        <p>
          Runs <code>Dism.exe /Online /Cleanup-Image /StartComponentCleanup</code> to remove superseded Windows update backups (often frees 1–5 GB).
        </p>
      </div>
    </div>

    <div class="dism-actions">
      {#if !isAdmin}
        <button type="button" class="btn btn-amber" onclick={onRelaunchAdmin}>
          <ShieldAlert size={15} />
          <span>Restart as Administrator to Run DISM</span>
        </button>
      {:else}
        <button type="button" class="btn btn-primary" disabled={dismRunning} onclick={triggerDism}>
          {#if dismRunning}
            <RefreshCw size={15} class="spin" />
            <span>Running DISM Component Cleanup...</span>
          {:else}
            <Terminal size={15} />
            <span>Run Component Store Cleanup</span>
          {/if}
        </button>
      {/if}
    </div>

    {#if dismOutput}
      <div class="dism-result success">
        <CheckCircle2 size={15} />
        <pre>{dismOutput}</pre>
      </div>
    {/if}

    {#if dismError}
      <div class="dism-result error">
        <ShieldAlert size={15} />
        <pre>{dismError}</pre>
      </div>
    {/if}
  </section>
</div>

<style>
  .settings-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .settings-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .card-head {
    display: flex;
    align-items: flex-start;
    gap: 11px;
    color: var(--cyan);
  }

  .card-head h3 {
    font-size: 14px;
    font-weight: 700;
    color: var(--text-main);
    margin-bottom: 2px;
  }

  .schedule-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .theme-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }

  .theme-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .theme-pill.active {
    border-color: var(--primary);
    background: var(--primary-soft);
    color: var(--text-main);
  }

  .theme-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    display: inline-block;
  }

  .sched-msg {
    font-size: 12px;
    margin: 0;
  }

  .sched-msg.ok {
    color: var(--emerald);
  }

  .sched-msg.err {
    color: var(--rose);
  }

  .card-head p {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .setting-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding-top: 12px;
    border-top: 1px solid rgba(255, 255, 255, 0.05);
    flex-wrap: wrap;
  }

  .setting-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .setting-info strong {
    font-size: 13px;
  }

  .setting-info span {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .setting-select {
    background: var(--bg-base);
    border: 1px solid var(--border);
    color: var(--text-main);
    border-radius: var(--radius-sm);
    padding: 7px 10px;
    font-size: 12.5px;
    outline: none;
  }

  .exclusion-input-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .exclusion-input-row input {
    flex: 1;
    min-width: 240px;
    padding: 8px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-base);
    color: var(--text-main);
    font-size: 12.5px;
    outline: none;
  }

  .no-exclusions {
    font-size: 12px;
    color: var(--text-muted);
  }

  .exclusions-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .excl-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: var(--bg-base);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 7px 10px;
  }

  .excl-item code {
    font-family: Consolas, monospace;
    font-size: 11.5px;
    color: var(--text-secondary);
    word-break: break-all;
  }

  .remove-btn {
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
  }

  .remove-btn:hover {
    color: var(--rose);
  }

  .dism-actions {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .dism-result {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    font-size: 12px;
  }

  .dism-result.success {
    background: var(--emerald-soft);
    border: 1px solid rgba(16, 185, 129, 0.35);
    color: #6ee7b7;
  }

  .dism-result.error {
    background: var(--rose-soft);
    border: 1px solid rgba(244, 63, 94, 0.35);
    color: #fda4af;
  }

  .dism-result pre {
    font-family: Consolas, monospace;
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
