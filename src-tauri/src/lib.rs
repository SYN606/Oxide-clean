mod analyzer;
mod cleaner;
mod config;
mod monitor;
mod optimizer;
mod tools;
mod win_util;

use analyzer::{
    AppDeepSweepResult, AppUninstallResult, DuplicateScanResult, FolderSizeResult,
    InstalledAppEntry, LeftoverRegistryKey, LeftoversScanResult, SnapshotDiffResult,
    SystemFootprintResult,
};
use cleaner::{
    CleanResult, DriveInfo, LargeFileScanResult, ScanResultItem, SystemStatus,
};
use config::{AppSettings, PersistedState};
use monitor::{MonitorState, SystemTelemetry};
use optimizer::{ProcessEntry, RamOptimizeResult, RamStatus, ServiceEntry, StartupAppEntry};
use tools::{NetworkAdapterInfo, NetworkToolResult};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

pub struct CancelState {
    pub flag: Arc<AtomicBool>,
}

#[tauri::command]
async fn get_drives_info() -> Result<Vec<DriveInfo>, String> {
    tauri::async_runtime::spawn_blocking(cleaner::get_all_drives_info)
        .await
        .map_err(|e| format!("Drive query failed: {}", e))
}

#[tauri::command]
async fn get_system_status() -> Result<SystemStatus, String> {
    tauri::async_runtime::spawn_blocking(cleaner::get_system_status)
        .await
        .map_err(|e| format!("System status query failed: {}", e))
}

#[tauri::command]
async fn relaunch_as_admin(app: AppHandle) -> Result<(), String> {
    cleaner::relaunch_as_admin()?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn close_app_process(exe_name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || cleaner::close_supported_process(&exe_name))
        .await
        .map_err(|e| format!("Process termination failed: {}", e))?
}

#[tauri::command]
fn cancel_operation(cancel_state: State<'_, CancelState>) {
    cancel_state.flag.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn scan_disk(
    app: AppHandle,
    cancel_state: State<'_, CancelState>,
) -> Result<Vec<ScanResultItem>, String> {
    cancel_state.flag.store(false, Ordering::Relaxed);
    let cancel_flag = cancel_state.flag.clone();
    let settings = config::load_state().settings;

    tauri::async_runtime::spawn_blocking(move || {
        cleaner::scan_all_rules_with_progress(&settings, &cancel_flag, |payload| {
            let _ = app.emit("scan-progress", payload);
        })
    })
    .await
    .map_err(|e| format!("Scan task failed: {}", e))
}

#[tauri::command]
async fn clean_disk(
    app: AppHandle,
    cancel_state: State<'_, CancelState>,
    selected_ids: Vec<String>,
) -> Result<CleanResult, String> {
    cancel_state.flag.store(false, Ordering::Relaxed);
    let cancel_flag = cancel_state.flag.clone();
    let settings = config::load_state().settings;

    let result = tauri::async_runtime::spawn_blocking(move || {
        cleaner::clean_selected_rules_with_progress(&selected_ids, &settings, &cancel_flag, |payload| {
            let _ = app.emit("clean-progress", payload);
        })
    })
    .await
    .map_err(|e| format!("Clean task failed: {}", e))?;

    if result.files_removed > 0 || result.bytes_freed > 0 {
        config::record_history_entry(
            "System & Cache Cleanup",
            result.files_removed,
            result.files_skipped,
            result.bytes_freed,
            result.formatted_freed.clone(),
            result.cleaned_items.clone(),
        );
    }

    Ok(result)
}

#[tauri::command]
async fn scan_large_files(
    app: AppHandle,
    cancel_state: State<'_, CancelState>,
    root_path: String,
    min_size_mb: u64,
) -> Result<LargeFileScanResult, String> {
    cancel_state.flag.store(false, Ordering::Relaxed);
    let cancel_flag = cancel_state.flag.clone();
    let settings = config::load_state().settings;

    tauri::async_runtime::spawn_blocking(move || {
        cleaner::scan_large_files_with_progress(
            &root_path,
            min_size_mb,
            &settings.excluded_paths,
            &cancel_flag,
            |payload| {
                let _ = app.emit("large-scan-progress", payload);
            },
        )
    })
    .await
    .map_err(|e| format!("Large file scan failed: {}", e))
}

#[tauri::command]
async fn delete_large_files(paths: Vec<String>, permanent: bool) -> Result<CleanResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        cleaner::delete_large_files(&paths, permanent)
    })
    .await
    .map_err(|e| format!("Large file delete failed: {}", e))?;

    if result.files_removed > 0 || result.bytes_freed > 0 {
        let action = if permanent {
            "Large Files (Permanent Delete)"
        } else {
            "Large Files (Moved to Recycle Bin)"
        };
        config::record_history_entry(
            action,
            result.files_removed,
            result.files_skipped,
            result.bytes_freed,
            result.formatted_freed.clone(),
            result.cleaned_items.clone(),
        );
    }

    Ok(result)
}

#[tauri::command]
async fn scan_folder_sizes(
    app: AppHandle,
    cancel_state: State<'_, CancelState>,
    root_path: String,
) -> Result<FolderSizeResult, String> {
    cancel_state.flag.store(false, Ordering::Relaxed);
    let cancel_flag = cancel_state.flag.clone();
    let settings = config::load_state().settings;

    tauri::async_runtime::spawn_blocking(move || {
        analyzer::scan_folder_sizes_with_progress(
            &root_path,
            &settings.excluded_paths,
            &cancel_flag,
            |payload| {
                let _ = app.emit("analyzer-progress", payload);
            },
        )
    })
    .await
    .map_err(|e| format!("Folder scan failed: {}", e))
}

#[tauri::command]
async fn scan_duplicate_files(
    app: AppHandle,
    cancel_state: State<'_, CancelState>,
    root_path: String,
    min_size_kb: u64,
) -> Result<DuplicateScanResult, String> {
    cancel_state.flag.store(false, Ordering::Relaxed);
    let cancel_flag = cancel_state.flag.clone();
    let settings = config::load_state().settings;

    tauri::async_runtime::spawn_blocking(move || {
        analyzer::scan_duplicates_with_progress(
            &root_path,
            min_size_kb,
            &settings.excluded_paths,
            &cancel_flag,
            |payload| {
                let _ = app.emit("analyzer-progress", payload);
            },
        )
    })
    .await
    .map_err(|e| format!("Duplicate scan failed: {}", e))
}

#[tauri::command]
async fn scan_leftovers(
    cancel_state: State<'_, CancelState>,
    stale_days: u64,
) -> Result<LeftoversScanResult, String> {
    cancel_state.flag.store(false, Ordering::Relaxed);
    let cancel_flag = cancel_state.flag.clone();
    let settings = config::load_state().settings;

    tauri::async_runtime::spawn_blocking(move || {
        analyzer::scan_leftovers_and_stale_downloads(
            stale_days,
            &settings.excluded_paths,
            &cancel_flag,
        )
    })
    .await
    .map_err(|e| format!("Leftovers scan failed: {}", e))
}

#[tauri::command]
async fn delete_analyzed_paths(
    paths: Vec<String>,
    permanent: bool,
    label: String,
) -> Result<CleanResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        analyzer::delete_paths_generic(&paths, permanent)
    })
    .await
    .map_err(|e| format!("Delete operation failed: {}", e))?;

    if result.files_removed > 0 || result.bytes_freed > 0 {
        config::record_history_entry(
            &label,
            result.files_removed,
            result.files_skipped,
            result.bytes_freed,
            result.formatted_freed.clone(),
            result.cleaned_items.clone(),
        );
    }

    Ok(result)
}

#[tauri::command]
async fn run_dism_cleanup() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(cleaner::run_dism_cleanup)
        .await
        .map_err(|e| format!("DISM execution failed: {}", e))?
}

#[tauri::command]
fn get_persisted_state() -> PersistedState {
    config::load_state()
}

#[tauri::command]
fn save_settings(settings: AppSettings) -> Result<PersistedState, String> {
    let mut state = config::load_state();
    state.settings = settings;
    config::save_state(&state)?;
    Ok(state)
}

#[tauri::command]
fn clear_history() -> Result<PersistedState, String> {
    let mut state = config::load_state();
    state.history.clear();
    config::save_state(&state)?;
    Ok(state)
}

#[tauri::command]
async fn get_ram_status() -> Result<RamStatus, String> {
    tauri::async_runtime::spawn_blocking(optimizer::get_ram_status)
        .await
        .map_err(|e| format!("RAM query failed: {}", e))
}

#[tauri::command]
async fn optimize_ram() -> Result<RamOptimizeResult, String> {
    tauri::async_runtime::spawn_blocking(optimizer::optimize_ram)
        .await
        .map_err(|e| format!("RAM optimization failed: {}", e))
}

#[tauri::command]
async fn trim_process_memory(pid: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || optimizer::trim_single_process(pid))
        .await
        .map_err(|e| format!("Trim failed: {}", e))?
}

#[tauri::command]
async fn get_running_processes() -> Result<Vec<ProcessEntry>, String> {
    tauri::async_runtime::spawn_blocking(optimizer::get_running_processes)
        .await
        .map_err(|e| format!("Process query failed: {}", e))
}

#[tauri::command]
async fn kill_process_by_pid(pid: u32, name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || optimizer::kill_process_by_pid(pid, &name))
        .await
        .map_err(|e| format!("Process termination failed: {}", e))?
}

#[tauri::command]
async fn get_startup_apps() -> Result<Vec<StartupAppEntry>, String> {
    tauri::async_runtime::spawn_blocking(optimizer::get_startup_apps)
        .await
        .map_err(|e| format!("Startup query failed: {}", e))
}

#[tauri::command]
async fn set_startup_enabled(scope: String, name: String, enable: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || optimizer::set_startup_enabled(&scope, &name, enable))
        .await
        .map_err(|e| format!("Startup update failed: {}", e))?
}

#[tauri::command]
async fn get_services_list() -> Result<Vec<ServiceEntry>, String> {
    tauri::async_runtime::spawn_blocking(optimizer::get_services_list)
        .await
        .map_err(|e| format!("Service query failed: {}", e))
}

#[tauri::command]
async fn set_service_action(name: String, action: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || optimizer::set_service_action(&name, &action))
        .await
        .map_err(|e| format!("Service update failed: {}", e))?
}

#[tauri::command]
async fn get_system_telemetry(
    monitor_state: State<'_, Arc<MonitorState>>,
) -> Result<SystemTelemetry, String> {
    let state = monitor_state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || monitor::collect_telemetry(&state))
        .await
        .map_err(|e| format!("Telemetry query failed: {}", e))
}

#[tauri::command]
async fn get_network_adapters() -> Result<Vec<NetworkAdapterInfo>, String> {
    tauri::async_runtime::spawn_blocking(tools::get_network_adapters)
        .await
        .map_err(|e| format!("Network adapter query failed: {}", e))?
}

#[tauri::command]
async fn run_network_action(action: String) -> Result<NetworkToolResult, String> {
    tauri::async_runtime::spawn_blocking(move || tools::run_network_action(&action))
        .await
        .map_err(|e| format!("Network action failed: {}", e))?
}

#[tauri::command]
async fn run_ssd_trim(drive_letter: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tools::run_ssd_trim(&drive_letter))
        .await
        .map_err(|e| format!("SSD TRIM failed: {}", e))?
}

#[tauri::command]
async fn set_cleanup_schedule(enabled: bool, frequency: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tools::set_cleanup_schedule(enabled, &frequency))
        .await
        .map_err(|e| format!("Schedule update failed: {}", e))?
}

#[tauri::command]
async fn set_launch_at_startup(enabled: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tools::set_launch_at_startup(enabled))
        .await
        .map_err(|e| format!("Startup update failed: {}", e))?
}

#[tauri::command]
async fn get_installed_apps() -> Result<Vec<InstalledAppEntry>, String> {
    tauri::async_runtime::spawn_blocking(analyzer::get_installed_apps)
        .await
        .map_err(|e| format!("Installed apps query failed: {}", e))
}

#[tauri::command]
async fn scan_app_deep_leftovers(
    app_id: String,
    app_name: String,
    publisher: String,
    install_location: String,
) -> Result<AppDeepSweepResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        analyzer::scan_app_deep_leftovers(&app_id, &app_name, &publisher, &install_location)
    })
    .await
    .map_err(|e| format!("Deep sweep failed: {}", e))
}

#[tauri::command]
async fn uninstall_app_and_auto_clean(
    app_id: String,
    uninstall_string: String,
    app_name: String,
    publisher: String,
    install_location: String,
) -> Result<AppUninstallResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        analyzer::uninstall_app_and_auto_clean(
            &app_id,
            &uninstall_string,
            &app_name,
            &publisher,
            &install_location,
        )
    })
    .await
    .map_err(|e| format!("Uninstaller failed: {}", e))??;

    if result.uninstalled && (result.files_removed > 0 || result.bytes_freed > 0) {
        config::record_history_entry(
            &format!("App Uninstaller ({})", result.app_name),
            result.files_removed,
            0,
            result.bytes_freed,
            result.formatted_freed.clone(),
            result.removed_paths.clone(),
        );
    }

    Ok(result)
}

#[tauri::command]
async fn delete_registry_keys(keys: Vec<LeftoverRegistryKey>) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || analyzer::delete_registry_keys(&keys))
        .await
        .map_err(|e| format!("Registry cleanup failed: {}", e))?
}

#[tauri::command]
async fn ignore_leftover_path(path: String) -> Result<config::PersistedState, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut state = config::load_state();
        let trimmed = path.trim().to_string();
        if !trimmed.is_empty()
            && !state
                .settings
                .excluded_paths
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&trimmed))
        {
            state.settings.excluded_paths.push(trimmed);
            config::save_state(&state)?;
        }
        Ok(state)
    })
    .await
    .map_err(|e| format!("Failed to ignore path: {}", e))?
}

#[tauri::command]
async fn get_system_footprint() -> Result<SystemFootprintResult, String> {
    tauri::async_runtime::spawn_blocking(analyzer::get_system_footprint)
        .await
        .map_err(|e| format!("System footprint query failed: {}", e))
}

#[tauri::command]
async fn capture_and_compare_snapshot(drive_root: String) -> Result<SnapshotDiffResult, String> {
    tauri::async_runtime::spawn_blocking(move || analyzer::capture_and_compare_snapshot(&drive_root))
        .await
        .map_err(|e| format!("Snapshot failed: {}", e))?
}

fn run_silent_cleanup() {
    let settings = config::load_state().settings;
    let cancel_flag = AtomicBool::new(false);
    let scan_results = cleaner::scan_all_rules_with_progress(&settings, &cancel_flag, |_| {});
    let selected_ids: Vec<String> = scan_results
        .into_iter()
        .filter(|r| r.default_selected && r.total_bytes > 0)
        .map(|r| r.id)
        .collect();

    if selected_ids.is_empty() {
        return;
    }

    let result =
        cleaner::clean_selected_rules_with_progress(&selected_ids, &settings, &cancel_flag, |_| {});
    if result.files_removed > 0 || result.bytes_freed > 0 {
        config::record_history_entry(
            "Scheduled Auto-Clean",
            result.files_removed,
            result.files_skipped,
            result.bytes_freed,
            result.formatted_freed,
            result.cleaned_items,
        );
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if std::env::args().any(|a| a == "--silent-clean") {
        run_silent_cleanup();
        return;
    }

    tauri::Builder::default()
        .manage(CancelState {
            flag: Arc::new(AtomicBool::new(false)),
        })
        .manage(Arc::new(MonitorState::default()))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "Open OxideClean", true, None::<&str>)?;
            let clean_i = MenuItem::with_id(
                app,
                "quick_clean",
                "Quick Clean (Safe Caches)",
                true,
                None::<&str>,
            )?;
            let ram_i = MenuItem::with_id(app, "optimize_ram", "Optimize RAM", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &clean_i, &ram_i, &quit_i])?;

            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("OxideClean — Windows Disk & RAM Optimizer")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "quick_clean" => {
                        tauri::async_runtime::spawn_blocking(run_silent_cleanup);
                    }
                    "optimize_ram" => {
                        tauri::async_runtime::spawn_blocking(optimizer::optimize_ram);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if config::load_state().settings.minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_drives_info,
            get_system_status,
            relaunch_as_admin,
            close_app_process,
            cancel_operation,
            scan_disk,
            clean_disk,
            scan_large_files,
            delete_large_files,
            scan_folder_sizes,
            scan_duplicate_files,
            scan_leftovers,
            get_installed_apps,
            scan_app_deep_leftovers,
            uninstall_app_and_auto_clean,
            delete_registry_keys,
            ignore_leftover_path,
            delete_analyzed_paths,
            run_dism_cleanup,
            get_persisted_state,
            save_settings,
            clear_history,
            get_ram_status,
            optimize_ram,
            trim_process_memory,
            get_running_processes,
            kill_process_by_pid,
            get_startup_apps,
            set_startup_enabled,
            get_services_list,
            set_service_action,
            get_system_telemetry,
            get_network_adapters,
            run_network_action,
            run_ssd_trim,
            set_cleanup_schedule,
            set_launch_at_startup,
            get_system_footprint,
            capture_and_compare_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
