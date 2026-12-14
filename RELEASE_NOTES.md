# OxideClean v1.0.0 — Release Notes

**Release Date:** December 14, 2026  
**Platform:** Windows 10 / 11 (`x86_64`)  
**Packages:** `OxideClean-Setup.exe` (Installer) · `oxide-clean.exe` (Portable)

---

## Highlights

- **Grouped System & App Cleaner:** Concurrent multi-threaded scanning and cleaning across Windows caches, browsers, apps/games, and developer tools—organized into collapsible category sections with per-group selection controls and a collapsed `Nothing found (0 B)` section.
- **Automatic Administrator Elevation:** Release builds embed a Windows UAC `requireAdministrator` manifest so protected system caches, Windows Services, Scheduled Tasks, SSD Re-TRIM, and memory list operations work immediately on launch.
- **Fast Multi-Threaded RAM Optimizer:** Enables `SeDebugPrivilege` and `SeProfileSingleProcessPrivilege`, trims process working sets concurrently across worker threads, and flushes modified and low-priority standby memory lists via `NtSetSystemInformation`.
- **Storage Analyzer Suite:** Includes Folder Size Analyzer, Large File Finder, Duplicate File Finder, App Leftovers scanner, System Footprint overview, and Snapshot comparison.
- **System Optimizer & Network/Disk Tools:** Instant-loading Running Apps manager (with grouped per-app Trim & End actions), lazy-loaded Startup Apps, Windows Services, Scheduled Tasks, Network & DNS Repair (`Flush DNS`, `Renew IP`, `Clear ARP`, `Reset Winsock`, `Reset TCP/IP`), active adapter inspection, and SSD Re-TRIM.
- **Real-Time Hardware & Thermal Monitor:** Live 1-second telemetry charts for CPU, RAM, GPU temperature, uptime, and top memory-consuming processes.
- **Safety Controls & Persistent History:** Configurable temp file age filter, custom path exclusions, Recycle Bin confirmation, and cleanup history saved in `%APPDATA%\OxideClean\state.json`.

---

## Key Improvements & Fixes in v1.0.0

- **UI & Performance:**
  - Grouped Cleaner cards by category (**Browsers**, **System & Windows**, **Apps & Games**, **Dev Tools**) and collapsed `0 B` rules by default.
  - Optimized Optimizer view startup by loading only physical memory status and running processes immediately, lazy-loading Startup, Services, Tasks, and Network & Disk tabs on demand.
  - Removed redundant dashboard counters and overlapping boost/purge buttons.
- **Reliability & Bug Fixes:**
  - Fixed `optimize_ram` process handle permissions (`PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA`) so trimmed process counts report accurately.
  - Fixed `get_network_adapters` null/empty field handling and removed redundant `Get-NetAdapter` calls.
  - Fixed `renew_ip` and `reset_tcpip` false-failure reporting when disconnected virtual adapters or locked Windows subkeys return non-zero exit codes.
  - Added listener and timer cleanup guards in `App.svelte` to prevent leaked subscriptions on unmount.
  - Removed dead backend commands and eliminated all Rust compiler warnings.

---

## Downloads & Installation

- **Installer:** Run `OxideClean-Setup.exe` to install OxideClean to `%LOCALAPPDATA%\Programs\OxideClean` with Start Menu and Desktop shortcuts and Add/Remove Programs uninstaller support.
- **Portable:** Run `oxide-clean.exe` (keep `WebView2Loader.dll` alongside it if WebView2 requires it on older setups).
