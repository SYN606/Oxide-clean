use crate::cleaner::format_bytes;
pub use crate::win_util::RamStatus;
use crate::win_util::{read_memory_status, to_wide};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RamOptimizeResult {
    pub before_avail_bytes: u64,
    pub after_avail_bytes: u64,
    pub freed_bytes: u64,
    pub formatted_freed: String,
    pub processes_trimmed: u32,
    pub processes_skipped: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub formatted_memory: String,
    pub is_protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupAppEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub scope: String, // "User (HKCU)" | "System (HKLM)"
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceEntry {
    pub name: String,
    pub display_name: String,
    pub state: String, // "Running" | "Stopped" | "Paused" | "Other"
    pub pid: u32,
    pub category: String, // "Recommended" | "Optional" | "System"
    pub recommendation: String,
    pub is_protected: bool,
}

pub fn is_protected_process_name(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "" | "system"
            | "[system process]"
            | "system idle process"
            | "registry"
            | "memory compression"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "lsm.exe"
            | "svchost.exe"
            | "dwm.exe"
            | "winlogon.exe"
            | "explorer.exe"
            | "fontdrvhost.exe"
            | "sihost.exe"
            | "taskhostw.exe"
            | "ctfmon.exe"
            | "securityhealthservice.exe"
            | "msmpeng.exe"
            | "nissrv.exe"
            | "audiodg.exe"
            | "oxide-clean.exe"
    )
}

pub fn classify_service(name: &str) -> (&'static str, &'static str, bool) {
    let lower = name.trim().to_lowercase();
    match lower.as_str() {
        "diagtrack" => (
            "Recommended",
            "Windows Telemetry & diagnostics tracking — safe to stop/disable for privacy & RAM",
            false,
        ),
        "retaildemo" => (
            "Recommended",
            "Retail store demo mode — unnecessary on personal PCs",
            false,
        ),
        "fax" => (
            "Recommended",
            "Windows Fax service — safe to disable unless sending faxes",
            false,
        ),
        "mapsbroker" => (
            "Recommended",
            "Downloaded Maps Manager — safe to set Manual unless using offline Windows Maps",
            false,
        ),
        "remoteregistry" => (
            "Recommended",
            "Allows remote registry edits — recommended Disabled for security",
            false,
        ),
        "wersvc" => (
            "Optional",
            "Windows Error Reporting — safe to set Manual/Disabled",
            false,
        ),
        "sysmain" => (
            "Optional",
            "Superfetch preloading — can reduce disk/RAM usage on SSD systems",
            false,
        ),
        "wsearch" => (
            "Optional",
            "Windows Search indexer — stopping saves CPU/disk I/O, slows Start search",
            false,
        ),
        "spooler" => (
            "Optional",
            "Print Spooler — safe to stop if you do not use printers or PDF printing",
            false,
        ),
        "xblauthmanager" | "xblgamesave" | "xboxnetapisvc" | "xboxgipsvc" => (
            "Optional",
            "Xbox Live background service — safe to set Manual if not using Xbox/Game Pass",
            false,
        ),
        "bthserv" => (
            "Optional",
            "Bluetooth Support — only stop if you do not use Bluetooth devices",
            false,
        ),
        "rpcss" | "dcomlaunch" | "dhcp" | "dnscache" | "eventlog" | "plugplay" | "power"
        | "profsvc" | "samss" | "schedule" | "sens" | "shellhwdetection" | "themes"
        | "trustedinstaller" | "userManager" | "winmgmt" | "wuauserv" | "windefend" | "mpssvc"
        | "bfe" | "nsi" | "netprofm" | "lanmanworkstation" | "audioendpointbuilder" | "audiosrv" => {
            ("System", "Core Windows service (protected)", true)
        }
        _ => ("System", "Standard Windows or third-party service", false),
    }
}

#[cfg(target_os = "windows")]
mod win32_opt {
    use super::*;
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    #[repr(C)]
    struct PROCESSENTRY32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    #[derive(Default)]
    struct PROCESS_MEMORY_COUNTERS {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[repr(C)]
    struct SERVICE_STATUS_PROCESS {
        dw_service_type: u32,
        dw_current_state: u32,
        dw_controls_accepted: u32,
        dw_win32_exit_code: u32,
        dw_service_specific_exit_code: u32,
        dw_check_point: u32,
        dw_wait_hint: u32,
        dw_process_id: u32,
        dw_service_flags: u32,
    }

    #[repr(C)]
    struct ENUM_SERVICE_STATUS_PROCESSW {
        lp_service_name: *mut u16,
        lp_display_name: *mut u16,
        service_status_process: SERVICE_STATUS_PROCESS,
    }

    type HANDLE = *mut core::ffi::c_void;
    type HKEY = *mut core::ffi::c_void;
    type ScHandle = *mut core::ffi::c_void;

    const TH32CS_SNAPPROCESS: u32 = 0x00000002;
    const INVALID_HANDLE_VALUE: isize = -1;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const PROCESS_SET_QUOTA: u32 = 0x0100;

    const SC_MANAGER_ENUMERATE_SERVICE: u32 = 0x0004;
    const SC_ENUM_PROCESS_INFO: u32 = 0;
    const SERVICE_WIN32: u32 = 0x00000030;
    const SERVICE_STATE_ALL: u32 = 0x00000003;

    const HKEY_CURRENT_USER: HKEY = 0x80000001usize as HKEY;
    const HKEY_LOCAL_MACHINE: HKEY = 0x80000002usize as HKEY;
    const KEY_READ: u32 = 0x20019;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_BINARY: u32 = 3;
    const ERROR_SUCCESS: i32 = 0;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> HANDLE;
        fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
        fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
        fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> HANDLE;
        fn CloseHandle(hObject: HANDLE) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn K32GetProcessMemoryInfo(
            hProcess: HANDLE,
            ppsmemCounters: *mut PROCESS_MEMORY_COUNTERS,
            cb: u32,
        ) -> i32;
        fn K32EmptyWorkingSet(hProcess: HANDLE) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenSCManagerW(
            lpMachineName: *const u16,
            lpDatabaseName: *const u16,
            dwDesiredAccess: u32,
        ) -> ScHandle;
        fn CloseServiceHandle(hSCObject: ScHandle) -> i32;
        fn EnumServicesStatusExW(
            hSCManager: ScHandle,
            InfoLevel: u32,
            dwServiceType: u32,
            dwServiceState: u32,
            lpServices: *mut u8,
            cbBufSize: u32,
            pcbBytesNeeded: *mut u32,
            lpServicesReturned: *mut u32,
            lpResumeHandle: *mut u32,
            pszGroupName: *const u16,
        ) -> i32;
        fn RegOpenKeyExW(
            hKey: HKEY,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut HKEY,
        ) -> i32;
        fn RegCreateKeyExW(
            hKey: HKEY,
            lpSubKey: *const u16,
            Reserved: u32,
            lpClass: *const u16,
            dwOptions: u32,
            samDesired: u32,
            lpSecurityAttributes: *const u8,
            phkResult: *mut HKEY,
            lpdwDisposition: *mut u32,
        ) -> i32;
        fn RegEnumValueW(
            hKey: HKEY,
            dwIndex: u32,
            lpValueName: *mut u16,
            lpcchValueName: *mut u32,
            lpReserved: *mut u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;
        fn RegQueryValueExW(
            hKey: HKEY,
            lpValueName: *const u16,
            lpReserved: *mut u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hKey: HKEY,
            lpValueName: *const u16,
            Reserved: u32,
            dwType: u32,
            lpData: *const u8,
            cbData: u32,
        ) -> i32;
        fn RegCloseKey(hKey: HKEY) -> i32;
    }

    unsafe fn ptr_to_string(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
            if len > 1024 {
                break;
            }
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }

    pub fn get_running_processes() -> Vec<ProcessEntry> {
        let mut list = Vec::new();
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap as isize == INVALID_HANDLE_VALUE || snap.is_null() {
            return list;
        }

        let mut entry = PROCESSENTRY32W {
            dw_size: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };

        let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
        while ok != 0 {
            let len = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
            let pid = entry.th32_process_id;

            if pid > 4 && !name.is_empty() {
                let mut mem_bytes = 0u64;
                let h_proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
                if !h_proc.is_null() {
                    let mut pmc = PROCESS_MEMORY_COUNTERS {
                        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                        ..Default::default()
                    };
                    if unsafe {
                        K32GetProcessMemoryInfo(
                            h_proc,
                            &mut pmc,
                            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                        )
                    } != 0
                    {
                        mem_bytes = pmc.working_set_size as u64;
                    }
                    unsafe {
                        CloseHandle(h_proc);
                    }
                }

                list.push(ProcessEntry {
                    pid,
                    is_protected: is_protected_process_name(&name),
                    name,
                    memory_bytes: mem_bytes,
                    formatted_memory: format_bytes(mem_bytes),
                });
            }

            ok = unsafe { Process32NextW(snap, &mut entry) };
        }

        unsafe {
            CloseHandle(snap);
        }
        list.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
        list
    }

    fn get_trimmable_pids() -> Vec<u32> {
        let mut pids = Vec::with_capacity(256);
        let self_pid = unsafe { GetCurrentProcessId() };
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap as isize == INVALID_HANDLE_VALUE || snap.is_null() {
            return pids;
        }

        let mut entry = PROCESSENTRY32W {
            dw_size: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };

        let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
        while ok != 0 {
            let pid = entry.th32_process_id;
            if pid > 4 && pid != self_pid {
                pids.push(pid);
            }
            ok = unsafe { Process32NextW(snap, &mut entry) };
        }

        unsafe {
            CloseHandle(snap);
        }
        pids
    }

    pub fn trim_process_working_set(pid: u32) -> bool {
        let h_proc = unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
            if h.is_null() {
                OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid)
            } else {
                h
            }
        };
        if h_proc.is_null() {
            return false;
        }
        let ok = unsafe { K32EmptyWorkingSet(h_proc) } != 0;
        unsafe {
            CloseHandle(h_proc);
        }
        ok
    }

    pub fn optimize_ram() -> RamOptimizeResult {
        use crate::win_util::{
            enable_privilege, nt_memory_list_command, MEMORY_EMPTY_WORKING_SETS,
            MEMORY_FLUSH_MODIFIED_LIST, MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST,
        };
        use std::sync::atomic::{AtomicU32, Ordering};

        let before = read_memory_status().avail_bytes;

        // Enable privileges so we can trim protected services and flush kernel memory lists.
        enable_privilege("SeDebugPrivilege");
        let has_mem_list_priv = enable_privilege("SeProfileSingleProcessPrivilege");

        let pids = get_trimmable_pids();
        let trimmed = AtomicU32::new(0);
        let skipped = AtomicU32::new(0);

        if !pids.is_empty() {
            let workers = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .clamp(2, 8);
            let chunk_size = (pids.len() + workers - 1) / workers;

            std::thread::scope(|s| {
                for chunk in pids.chunks(chunk_size.max(1)) {
                    let trimmed_ref = &trimmed;
                    let skipped_ref = &skipped;
                    s.spawn(move || {
                        let mut local_ok = 0u32;
                        let mut local_skip = 0u32;
                        for &pid in chunk {
                            if trim_process_working_set(pid) {
                                local_ok += 1;
                            } else {
                                local_skip += 1;
                            }
                        }
                        trimmed_ref.fetch_add(local_ok, Ordering::Relaxed);
                        skipped_ref.fetch_add(local_skip, Ordering::Relaxed);
                    });
                }
            });
        }

        if has_mem_list_priv {
            let _ = nt_memory_list_command(MEMORY_EMPTY_WORKING_SETS);
            let _ = nt_memory_list_command(MEMORY_FLUSH_MODIFIED_LIST);
            let _ = nt_memory_list_command(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST);
        }

        // Brief settle so Windows updates global memory counters
        std::thread::sleep(std::time::Duration::from_millis(30));
        let after = read_memory_status().avail_bytes;
        let freed = after.saturating_sub(before);

        RamOptimizeResult {
            before_avail_bytes: before,
            after_avail_bytes: after,
            freed_bytes: freed,
            formatted_freed: format_bytes(freed),
            processes_trimmed: trimmed.load(Ordering::Relaxed),
            processes_skipped: skipped.load(Ordering::Relaxed),
        }
    }

    pub fn kill_process_pid(pid: u32) -> Result<(), String> {
        let pid_str = pid.to_string();
        let output = std::process::Command::new("taskkill")
            .args(["/PID", &pid_str, "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to invoke taskkill: {}", e))?;

        if output.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("Could not terminate PID {}", pid)
            } else {
                err
            })
        }
    }

    pub fn get_startup_apps() -> Vec<StartupAppEntry> {
        let mut items = Vec::new();
        let scopes = [
            (
                HKEY_CURRENT_USER,
                "User (HKCU)",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
            ),
            (
                HKEY_LOCAL_MACHINE,
                "System (HKLM)",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
            ),
        ];

        for (root, scope_label, run_key, approved_key) in scopes {
            let mut approved_map: HashMap<String, bool> = HashMap::new();
            let app_w = to_wide(approved_key);
            let mut h_app: HKEY = std::ptr::null_mut();
            if unsafe { RegOpenKeyExW(root, app_w.as_ptr(), 0, KEY_READ, &mut h_app) }
                == ERROR_SUCCESS
            {
                let mut idx = 0u32;
                loop {
                    let mut vname = [0u16; 256];
                    let mut vlen = vname.len() as u32;
                    let mut data = [0u8; 32];
                    let mut dlen = data.len() as u32;
                    let mut rtype = 0u32;
                    let rc = unsafe {
                        RegEnumValueW(
                            h_app,
                            idx,
                            vname.as_mut_ptr(),
                            &mut vlen,
                            std::ptr::null_mut(),
                            &mut rtype,
                            data.as_mut_ptr(),
                            &mut dlen,
                        )
                    };
                    if rc != ERROR_SUCCESS {
                        break;
                    }
                    idx += 1;
                    let name = String::from_utf16_lossy(&vname[..vlen as usize]);
                    // Windows StartupApproved: 0x02 or 0x06 = enabled; 0x03 or odd = disabled
                    let is_enabled = dlen > 0 && (data[0] % 2 == 0);
                    approved_map.insert(name.to_lowercase(), is_enabled);
                }
                unsafe {
                    RegCloseKey(h_app);
                }
            }

            let run_w = to_wide(run_key);
            let mut h_run: HKEY = std::ptr::null_mut();
            if unsafe { RegOpenKeyExW(root, run_w.as_ptr(), 0, KEY_READ, &mut h_run) }
                == ERROR_SUCCESS
            {
                let mut idx = 0u32;
                loop {
                    let mut vname = [0u16; 256];
                    let mut vlen = vname.len() as u32;
                    let mut data = vec![0u8; 2048];
                    let mut dlen = data.len() as u32;
                    let mut rtype = 0u32;
                    let rc = unsafe {
                        RegEnumValueW(
                            h_run,
                            idx,
                            vname.as_mut_ptr(),
                            &mut vlen,
                            std::ptr::null_mut(),
                            &mut rtype,
                            data.as_mut_ptr(),
                            &mut dlen,
                        )
                    };
                    if rc != ERROR_SUCCESS {
                        break;
                    }
                    idx += 1;
                    let name = String::from_utf16_lossy(&vname[..vlen as usize]);
                    let char_len = (dlen as usize / 2).min(1024);
                    let u16_slice = unsafe {
                        std::slice::from_raw_parts(data.as_ptr() as *const u16, char_len)
                    };
                    let command = String::from_utf16_lossy(u16_slice)
                        .trim_end_matches('\0')
                        .to_string();
                    let enabled = *approved_map.get(&name.to_lowercase()).unwrap_or(&true);

                    items.push(StartupAppEntry {
                        id: format!("{}:{}", scope_label, name),
                        name,
                        command,
                        scope: scope_label.to_string(),
                        enabled,
                    });
                }
                unsafe {
                    RegCloseKey(h_run);
                }
            }
        }

        items
    }

    pub fn set_startup_enabled(scope: &str, name: &str, enable: bool) -> Result<(), String> {
        let root = if scope.contains("HKLM") {
            HKEY_LOCAL_MACHINE
        } else {
            HKEY_CURRENT_USER
        };
        let sub_w = to_wide("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
        let mut h_key: HKEY = std::ptr::null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                root,
                sub_w.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_READ | KEY_SET_VALUE,
                std::ptr::null(),
                &mut h_key,
                std::ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS {
            return Err("Access denied. Administrator privileges may be required for system-wide startup entries.".to_string());
        }

        let val_w = to_wide(name);
        let mut payload = [0u8; 12];
        let mut plen = payload.len() as u32;
        let mut rtype = 0u32;
        let qrc = unsafe {
            RegQueryValueExW(
                h_key,
                val_w.as_ptr(),
                std::ptr::null_mut(),
                &mut rtype,
                payload.as_mut_ptr(),
                &mut plen,
            )
        };
        if qrc != ERROR_SUCCESS {
            payload = [0u8; 12];
        }
        payload[0] = if enable { 0x02 } else { 0x03 };

        let src = unsafe {
            RegSetValueExW(
                h_key,
                val_w.as_ptr(),
                0,
                REG_BINARY,
                payload.as_ptr(),
                payload.len() as u32,
            )
        };
        unsafe {
            RegCloseKey(h_key);
        }
        if src == ERROR_SUCCESS {
            Ok(())
        } else {
            Err("Failed to update startup entry in Registry.".to_string())
        }
    }

    pub fn get_services_list() -> Vec<ServiceEntry> {
        let mut services = Vec::new();
        let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ENUMERATE_SERVICE) };
        if scm.is_null() {
            return services;
        }

        let mut bytes_needed = 0u32;
        let mut count = 0u32;
        let mut resume = 0u32;

        unsafe {
            EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                std::ptr::null_mut(),
                0,
                &mut bytes_needed,
                &mut count,
                &mut resume,
                std::ptr::null(),
            );
        }

        if bytes_needed > 0 {
            let mut buf = vec![0u8; bytes_needed as usize + 4096];
            let mut returned = 0u32;
            let mut resume2 = 0u32;
            let ok = unsafe {
                EnumServicesStatusExW(
                    scm,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut bytes_needed,
                    &mut returned,
                    &mut resume2,
                    std::ptr::null(),
                )
            };

            if ok != 0 {
                let ptr = buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW;
                for i in 0..returned as usize {
                    let item = unsafe { &*ptr.add(i) };
                    let name = unsafe { ptr_to_string(item.lp_service_name) };
                    let display_name = unsafe { ptr_to_string(item.lp_display_name) };
                    let state = match item.service_status_process.dw_current_state {
                        4 => "Running",
                        1 => "Stopped",
                        7 => "Paused",
                        _ => "Other",
                    };
                    let (category, recommendation, is_protected) = classify_service(&name);
                    services.push(ServiceEntry {
                        name,
                        display_name,
                        state: state.to_string(),
                        pid: item.service_status_process.dw_process_id,
                        category: category.to_string(),
                        recommendation: recommendation.to_string(),
                        is_protected,
                    });
                }
            }
        }

        unsafe {
            CloseServiceHandle(scm);
        }

        services.sort_by(|a, b| {
            let rank = |c: &str| match c {
                "Recommended" => 0,
                "Optional" => 1,
                _ => 2,
            };
            rank(&a.category)
                .cmp(&rank(&b.category))
                .then_with(|| b.state.cmp(&a.state))
                .then_with(|| a.display_name.cmp(&b.display_name))
        });

        services
    }

    pub fn set_service_action(name: &str, action: &str) -> Result<String, String> {
        let args: Vec<&str> = match action {
            "stop" => vec!["stop", name],
            "start" => vec!["start", name],
            "disable" => vec!["config", name, "start=", "disabled"],
            "manual" => vec!["config", name, "start=", "demand"],
            "auto" => vec!["config", name, "start=", "auto"],
            _ => return Err(format!("Unsupported service action: {}", action)),
        };

        let output = std::process::Command::new("sc.exe")
            .args(&args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to invoke sc.exe: {}", e))?;

        if output.status.success() {
            Ok(format!("Service '{}' updated ({})", name, action))
        } else {
            let out = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let msg = if !err.is_empty() { err } else { out };
            Err(if msg.is_empty() {
                "Service change failed. Ensure OxideClean is running as Administrator.".to_string()
            } else {
                msg
            })
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win32_opt {
    use super::*;
    pub fn get_running_processes() -> Vec<ProcessEntry> {
        vec![]
    }
    pub fn trim_process_working_set(_pid: u32) -> bool {
        false
    }
    pub fn optimize_ram() -> RamOptimizeResult {
        RamOptimizeResult {
            before_avail_bytes: 0,
            after_avail_bytes: 0,
            freed_bytes: 0,
            formatted_freed: "0 B".to_string(),
            processes_trimmed: 0,
            processes_skipped: 0,
        }
    }
    pub fn kill_process_pid(_pid: u32) -> Result<(), String> {
        Err("Only supported on Windows".to_string())
    }
    pub fn get_startup_apps() -> Vec<StartupAppEntry> {
        vec![]
    }
    pub fn set_startup_enabled(_scope: &str, _name: &str, _enable: bool) -> Result<(), String> {
        Err("Only supported on Windows".to_string())
    }
    pub fn get_services_list() -> Vec<ServiceEntry> {
        vec![]
    }
    pub fn set_service_action(_name: &str, _action: &str) -> Result<String, String> {
        Err("Only supported on Windows".to_string())
    }
}

pub fn get_ram_status() -> RamStatus {
    read_memory_status()
}

pub fn optimize_ram() -> RamOptimizeResult {
    win32_opt::optimize_ram()
}

pub fn trim_single_process(pid: u32) -> Result<(), String> {
    if win32_opt::trim_process_working_set(pid) {
        Ok(())
    } else {
        Err(format!("Could not trim memory for PID {} (access denied or exited).", pid))
    }
}

pub fn get_running_processes() -> Vec<ProcessEntry> {
    win32_opt::get_running_processes()
}

pub fn kill_process_by_pid(pid: u32, name: &str) -> Result<(), String> {
    if is_protected_process_name(name) {
        return Err(format!("Refusing to terminate protected Windows process '{}'.", name));
    }
    win32_opt::kill_process_pid(pid)
}

pub fn get_startup_apps() -> Vec<StartupAppEntry> {
    win32_opt::get_startup_apps()
}

pub fn set_startup_enabled(scope: &str, name: &str, enable: bool) -> Result<(), String> {
    win32_opt::set_startup_enabled(scope, name, enable)
}

pub fn get_services_list() -> Vec<ServiceEntry> {
    win32_opt::get_services_list()
}

pub fn set_service_action(name: &str, action: &str) -> Result<String, String> {
    let (_, _, is_protected) = classify_service(name);
    if is_protected && (action == "stop" || action == "disable") {
        return Err(format!("Refusing to {} core Windows service '{}'.", action, name));
    }
    win32_opt::set_service_action(name, action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protected_process_list() {
        assert!(is_protected_process_name("svchost.exe"));
        assert!(is_protected_process_name("EXPLORER.EXE"));
        assert!(is_protected_process_name("oxide-clean.exe"));
        assert!(!is_protected_process_name("chrome.exe"));
        assert!(!is_protected_process_name("discord.exe"));
    }

    #[test]
    fn test_curated_service_classification() {
        let (cat, _, prot) = classify_service("DiagTrack");
        assert_eq!(cat, "Recommended");
        assert!(!prot);

        let (cat2, _, prot2) = classify_service("RpcSs");
        assert_eq!(cat2, "System");
        assert!(prot2);
    }

    #[test]
    fn test_ram_status_valid() {
        let status = get_ram_status();
        assert!(status.total_bytes > 0);
    }
}
