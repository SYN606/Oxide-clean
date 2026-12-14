mod analyzer;
mod cleaner;
mod config;
mod monitor;
mod optimizer;
mod tools;
mod win_util;

use analyzer::{
    DuplicateScanResult, FolderSizeResult, LeftoversScanResult, SnapshotDiffResult,
    SystemFootprintResult,
};
use cleaner::{
    CleanResult, DriveInfo, LargeFileScanResult, ScanResultItem, SystemStatus,
};
use config::{AppSettings, PersistedState};
use monitor::{MonitorState, SystemTelemetry};
use optimizer::{ProcessEntry, RamOptimizeResult, RamStatus, ServiceEntry, StartupAppEntry};
use tools::{NetworkAdapterInfo, NetworkToolResult, ScheduledTaskEntry};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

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
async fn get_scheduled_tasks() -> Result<Vec<ScheduledTaskEntry>, String> {
    tauri::async_runtime::spawn_blocking(tools::get_scheduled_tasks)
        .await
        .map_err(|e| format!("Scheduled task query failed: {}", e))?
}

#[tauri::command]
async fn set_scheduled_task_enabled(
    task_path: String,
    task_name: String,
    enable: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        tools::set_scheduled_task_enabled(&task_path, &task_name, enable)
    })
    .await
    .map_err(|e| format!("Scheduled task update failed: {}", e))?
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(CancelState {
            flag: Arc::new(AtomicBool::new(false)),
        })
        .manage(Arc::new(MonitorState::default()))
        .plugin(tauri_plugin_opener::init())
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
            get_scheduled_tasks,
            set_scheduled_task_enabled,
            get_system_footprint,
            capture_and_compare_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
