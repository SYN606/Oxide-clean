# OxideClean — Universal Windows Disk & Cache Cleaner

**OxideClean** is a lightweight, responsive Windows disk cleaning & storage utility built with **Rust**, **Tauri v2**, **Svelte 5**, and **Lucide Icons**, cross-compiled for Windows (`x86_64-pc-windows-gnu`) from WSL.

---

## Key Features

- **Multi-Threaded Rust Engine:** Concurrent directory scanning with live progress events (`scan-progress`, `clean-progress`, `large-scan-progress`) and instant cancellation (`AtomicBool`).
- **Universal Windows Compatibility:** Dynamically resolves `%TEMP%`, `%TMP%`, `%LOCALAPPDATA%`, `%APPDATA%`, `%PROGRAMDATA%`, `%SYSTEMROOT%`, and `%USERPROFILE%`, discovers multi-profile browser directories, and detects `*-updater` folders on any Windows 10/11 PC.
- **Native Win32 Integration:**
  - **All Fixed Drives:** Queries `GetLogicalDrives`, `GetDriveTypeW`, and `GetDiskFreeSpaceExW` (`kernel32`) for live storage monitoring across every local drive.
  - **Recycle Bin:** Queries and empties the Windows Recycle Bin (`SHQueryRecycleBinW` / `SHEmptyRecycleBinW`).
  - **Administrator Elevation:** Detects privilege level (`IsUserAnAdmin`) and offers one-click **Restart as Administrator** (`ShellExecuteW` `"runas"`).
  - **Running Process Detection:** Detects open browsers/apps (`CreateToolhelp32Snapshot`) and lets you close them directly from a card before cleaning locked caches.
  - **DISM Component Store Cleanup:** Built-in trigger for `Dism.exe /Online /Cleanup-Image /StartComponentCleanup`.
- **Large File Finder:** Scan any local drive or folder for oversized files (`50 MB`–`1 GB+`) and safely move them to the Recycle Bin (`SHFileOperationW`) or permanently delete them.
- **Safety Controls & History:** Configurable Temp file age filter (`0h` / `24h` / `7d`), custom folder exclusions, and persistent cleanup history stored in `%APPDATA%\OxideClean\state.json`.

---

## Project Structure

```
Disk-Cleaner/
├── index.html               # Vite entry HTML
├── vite.config.js           # Vite + Svelte configuration (outputs to dist-ui/)
├── installer.nsi            # NSIS Windows installer script
├── src/                     # Svelte 5 Frontend (Icon-only UI via lucide-svelte)
│   ├── App.svelte           # Responsive sidebar layout, drive monitor & router
│   ├── app.css              # Theme tokens & shared styles
│   ├── main.js              # Svelte mount entry
│   ├── lib/tauri.js         # Tauri IPC & event listener wrapper
│   └── components/          # CleanerView, LargeFilesView, HistoryView, SettingsView, ConfirmModal
├── src-tauri/               # Native Rust Backend
│   ├── src/
│   │   ├── main.rs          # Windows GUI entry point
│   │   ├── lib.rs           # Async Tauri commands & event emission
│   │   ├── cleaner.rs       # Universal cleaner rules, Win32 FFI, large file scanner & tests
│   │   └── config.rs        # Persistent settings & cleanup history state
│   └── icons/               # Custom OxideClean PNG & ICO assets
└── dist/                    # Portable executable + NSIS installer output
```

---

## Build & Package (via WSL)

```bash
# 1. Build Svelte frontend
bun run build

# 2. Run Rust unit tests (Windows target via WSL interop)
cd src-tauri && cargo test --lib --target x86_64-pc-windows-gnu

# 3. Compile optimized Windows release binary
cd src-tauri && cargo build --release --target x86_64-pc-windows-gnu

# 4. Build NSIS Windows installer (dist/OxideClean-Setup.exe)
makensis installer.nsi
```
