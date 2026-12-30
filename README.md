# OxideClean v1.6.0 — Universal Windows Disk & System Optimizer

**OxideClean** is a fast, lightweight Windows disk cleaner, storage analyzer, and system optimizer built with **Rust**, **Tauri v2**, **Svelte 5**, and **Lucide Icons**, cross-compiled for Windows (`x86_64-pc-windows-gnu`) from WSL.

---

## Key Features

- **Grouped System & App Cleaner:**
  - Multi-threaded scanning with live progress events (`scan-progress`, `clean-progress`) and instant cancellation (`AtomicBool`).
  - Rules organized into collapsible category sections (**Browsers**, **System & Windows**, **Apps & Games**, **Dev Tools**) with a collapsed `Nothing found (0 B)` section.
  - Opt-in browser privacy rules (**Cookies & Site Storage**, **History & Session Tabs**) that preserve bookmarks and saved passwords.
- **Automatic Admin Elevation & System Tray:**
  - Release builds embed a Windows UAC `requireAdministrator` manifest for full access to protected system caches, services, SSD TRIM, and kernel memory lists.
  - System tray icon with **Open OxideClean**, **Quick Clean (Safe Caches)**, **Optimize RAM**, and **Quit**, plus **Minimize to Tray** and **Scheduled Background Cleanup** (`--silent-clean` via Windows Task Scheduler).
- **Unified Apps & Leftovers Hub:**
  - **App Uninstaller & Auto-Sweep:** Displays installed apps with icons and descriptions, supports multi-app uninstall queues, and automatically sweeps leftover files and registry entries after uninstallation.
  - **Smart App Leftovers & Old Installers:** Scans `AppData\Local`, `AppData\LocalLow`, `AppData\Roaming`, and `ProgramData`, cross-checking against Uninstall registry keys, running processes, Startup apps, `App Paths`, and Start Menu shortcuts (with reverse-DNS/hyphenated token splitting). Also detects broken Desktop/Start Menu `.lnk` shortcuts, orphaned `HKCU\Software` / `HKLM\SOFTWARE` registry keys, 90+ day untouched folders, and supports one-click **Ignore** into exclusions.
- **Storage Analyzer Suite:**
  - **Folder Analyzer & Visual Treemap:** Interactive proportional treemap, multi-drive storage summary bar, drill-down folder sizing (`jwalk`), **Snapshot & Diff**, and **System Footprint** (including DISM WinSxS cleanup).
  - **Large File Finder:** Scan any drive or directory for oversized files (`50 MB`–`1 GB+`) with configurable default threshold and move to Recycle Bin or permanently delete.
  - **Duplicate File Finder:** Size + partial-hash + full-hash deduplication.
- **RAM, Services & Network/Disk Optimizer:**
  - Parallel working-set trimming (`SeDebugPrivilege`) + kernel memory list flushing (`NtSetSystemInformation`).
  - Responsive **Running Apps** manager, **Startup Apps**, **Windows Services**, **Network & DNS Repair** (including `Flush DNS`, `Test Ping`, `Renew IP`, `Clear ARP`, `Reset Winsock`, `Reset TCP/IP`), active adapter inspection (with physical-first sorting & virtual adapter toggle), and **SSD Re-TRIM**.
- **Live Hardware & Thermal Monitor:**
  - Real-time 1-second telemetry for CPU load, RAM usage, NVIDIA NVML GPU thermals & VRAM, Storage SMART / NVMe drive temperatures, LibreHardwareMonitor/OpenHardwareMonitor WMI sensors, network I/O, and top memory consumers.
- **Themes, Settings & History:**
  - 4 selectable UI themes (**Cyan**, **Violet**, **Emerald**, **Amber**), collapsible grouped sidebar, configurable temp file age guard (`0h` / `24h` / `7d`), hide empty `0 B` toggle, default large-file threshold, custom path exclusions, launch at Windows startup, and persistent cleanup history in `%APPDATA%\OxideClean\state.json`.

---

## Project Structure

```text
Disk-Cleaner/
├── index.html               # Vite entry HTML
├── vite.config.js           # Vite + Svelte configuration (outputs to dist-ui/)
├── installer.nsi            # NSIS Windows installer script (v1.6.0 with component selection)
├── LICENSE                  # Apache License 2.0
├── README.md                # Project documentation
├── RELEASE_NOTES.md         # Release notes
├── src/                     # Svelte 5 Frontend
│   ├── App.svelte           # Responsive sidebar layout, drive monitor & router
│   ├── app.css              # Theme tokens & shared styles
│   ├── main.js              # Svelte mount entry
│   ├── lib/tauri.js         # Tauri IPC & event listener wrapper
│   └── components/          # Cleaner, StorageAnalyzer, AppsHub, Optimizer, Monitor, Settings, About views
├── src-tauri/               # Native Rust Backend
│   ├── src/
│   │   ├── main.rs          # Windows GUI entry point
│   │   ├── lib.rs           # Async Tauri commands, system tray & --silent-clean
│   │   ├── cleaner.rs       # Universal & opt-in cleaner rules, Win32 FFI & tests
│   │   ├── analyzer.rs      # Folder/treemap, large files, duplicates, leftovers & uninstaller
│   │   ├── optimizer.rs     # Parallel RAM trim, processes, startup & services
│   │   ├── monitor.rs       # Real-time CPU/RAM/GPU/thermal telemetry
│   │   ├── tools.rs         # Network tools, SSD TRIM & scheduled cleanup
│   │   ├── config.rs        # Persistent settings, snapshots & cleanup history
│   │   └── win_util.rs      # Shared Win32 privilege, registry & memory helpers
│   ├── build.rs             # Release-profile UAC requireAdministrator manifest
│   └── icons/               # OxideClean PNG & ICO assets
└── dist/                    # Portable executable + NSIS installer output
```

---

## Build & Package (via WSL)

```bash
# 1. Build Svelte frontend
bun run build

# 2. Run Rust unit tests (Windows target via WSL interop)
cd src-tauri && cargo test --lib --target x86_64-pc-windows-gnu

# 3. Compile optimized Windows release binary with embedded UI
cd src-tauri && cargo build --release --target x86_64-pc-windows-gnu --features tauri/custom-protocol

# 4. Copy release binary and build NSIS Windows installer (dist/OxideClean-Setup.exe)
cp -f target/x86_64-pc-windows-gnu/release/oxide-clean.exe ../dist/oxide-clean.exe
cd .. && makensis installer.nsi
```

---

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
