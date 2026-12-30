<script>
  import {
    Sparkles,
    ShieldCheck,
    Trash2,
    Zap,
    Thermometer,
    PackageMinus,
    ExternalLink,
    Globe,
    Scale,
  } from 'lucide-svelte';

  let { systemStatus = { is_admin: false, os_arch: 'x86_64', computer_name: 'Windows PC' } } =
    $props();
</script>

<div class="about-view">
  <section class="hero-card">
    <div class="hero-left">
      <div class="hero-logo">
        <Sparkles size={26} />
      </div>
      <div>
        <div class="hero-title-row">
          <h3>OxideClean</h3>
          <span class="ver-badge">v1.6.0</span>
          <span class="lic-badge">
            <Scale size={11} />
            Apache-2.0
          </span>
        </div>
        <p class="hero-sub">
          An all-in-one Windows maintenance suite designed to reclaim wasted disk space, speed up
          memory and network performance, remove apps completely, and monitor system health without
          bloat.
        </p>
      </div>
    </div>

    <div class="hero-links">
      <a
        class="btn btn-primary btn-sm"
        href="https://syn606.wtf"
        target="_blank"
        rel="noreferrer"
      >
        <Globe size={13} />
        <span>SYN606 Portfolio</span>
      </a>
      <a
        class="btn btn-ghost btn-sm"
        href="https://github.com/SYN606/Oxide-clean"
        target="_blank"
        rel="noreferrer"
      >
        <ExternalLink size={13} />
        <span>GitHub</span>
      </a>
    </div>
  </section>

  <section class="meta-grid">
    <div class="meta-card">
      <span class="meta-label">Product</span>
      <strong class="meta-val">OxideClean v1.6.0</strong>
    </div>
    <div class="meta-card">
      <span class="meta-label">Developer</span>
      <a class="meta-link" href="https://syn606.wtf" target="_blank" rel="noreferrer">
        SYN606 (syn606.wtf)
      </a>
    </div>
    <div class="meta-card">
      <span class="meta-label">This PC</span>
      <strong class="meta-val">{systemStatus.computer_name}</strong>
    </div>
    <div class="meta-card">
      <span class="meta-label">Access Level</span>
      <strong class="meta-val {systemStatus.is_admin ? 'emerald' : 'amber'}">
        {systemStatus.is_admin ? 'Administrator' : 'Standard User'}
      </strong>
    </div>
  </section>

  <section class="features-card">
    <h4>What OxideClean Does</h4>
    <div class="features-grid">
      <div class="feat-item">
        <Trash2 size={16} class="text-cyan" />
        <div>
          <strong>Smart Junk &amp; Privacy Cleaner</strong>
          <p>
            Safely clears Windows temporary files, browser caches, app caches, and Recycle Bin—with
            opt-in privacy cleaning and scheduled background cleanups.
          </p>
        </div>
      </div>

      <div class="feat-item">
        <PackageMinus size={16} class="text-amber" />
        <div>
          <strong>Deep App Uninstaller &amp; Storage Analyzer</strong>
          <p>
            Uninstalls programs and sweeps leftover folders, shortcuts, and registry entries across
            your PC, plus finds large files, duplicates, and storage hogs.
          </p>
        </div>
      </div>

      <div class="feat-item">
        <Zap size={16} class="text-blue" />
        <div>
          <strong>RAM, Startup &amp; Network Optimizer</strong>
          <p>
            Frees up idle memory, manages startup programs and background services, optimizes SSDs,
            and troubleshoots DNS or network connection issues.
          </p>
        </div>
      </div>

      <div class="feat-item">
        <Thermometer size={16} class="text-emerald" />
        <div>
          <strong>Live Hardware &amp; Thermal Monitor</strong>
          <p>
            Tracks real-time CPU and memory load, GPU and SSD temperatures, network speeds, and
            top resource-using apps at a glance.
          </p>
        </div>
      </div>
    </div>
  </section>

  <section class="license-card">
    <div class="lic-head">
      <ShieldCheck size={16} class="text-emerald" />
      <strong>Developed by SYN606</strong>
    </div>
    <p>
      Built by <strong>SYN606</strong> — explore more projects at
      <a class="inline-link" href="https://syn606.wtf" target="_blank" rel="noreferrer">
        https://syn606.wtf
      </a>.
      Released under the <strong>Apache License, Version 2.0</strong>. All settings and cleanup
      history stay private and local on your PC.
    </p>
  </section>
</div>

<style>
  .about-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hero-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 18px 20px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .hero-left {
    display: flex;
    align-items: center;
    gap: 14px;
    flex: 1;
    min-width: 240px;
  }

  .hero-logo {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-md);
    background: linear-gradient(135deg, var(--cyan), var(--primary));
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    box-shadow: 0 0 18px rgba(59, 130, 246, 0.3);
  }

  .hero-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .hero-title-row h3 {
    font-size: 18px;
    font-weight: 800;
  }

  .ver-badge {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--primary-soft);
    color: #93c5fd;
  }

  .lic-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--emerald-soft);
    color: #6ee7b7;
  }

  .hero-sub {
    font-size: 12.5px;
    color: var(--text-secondary);
    margin-top: 4px;
    line-height: 1.45;
  }

  .hero-links {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .hero-links a {
    text-decoration: none;
  }

  .meta-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 12px;
  }

  .meta-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 12px 15px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .meta-label {
    font-size: 11px;
    color: var(--text-muted);
    text-transform: uppercase;
    font-weight: 700;
  }

  .meta-val {
    font-size: 13.5px;
    color: var(--text-main);
  }

  .meta-link,
  .inline-link {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--cyan);
    text-decoration: none;
  }

  .inline-link {
    font-size: inherit;
  }

  .meta-link:hover,
  .inline-link:hover {
    text-decoration: underline;
  }

  .meta-val.emerald {
    color: #6ee7b7;
  }

  .meta-val.amber {
    color: #fcd34d;
  }

  .features-card,
  .license-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .features-card h4 {
    font-size: 13.5px;
    font-weight: 700;
  }

  .features-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 12px;
  }

  .feat-item {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 12px 14px;
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .feat-item strong {
    display: block;
    font-size: 12.5px;
    margin-bottom: 3px;
  }

  .feat-item p,
  .license-card p {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .lic-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }

  .about-view :global(.text-cyan) {
    color: var(--cyan);
    flex-shrink: 0;
  }

  .about-view :global(.text-blue) {
    color: #60a5fa;
    flex-shrink: 0;
  }

  .about-view :global(.text-emerald) {
    color: var(--emerald);
    flex-shrink: 0;
  }

  .about-view :global(.text-amber) {
    color: var(--amber);
    flex-shrink: 0;
  }
</style>
