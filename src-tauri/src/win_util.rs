use crate::cleaner::format_bytes;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RamStatus {
    pub total_bytes: u64,
    pub avail_bytes: u64,
    pub used_bytes: u64,
    pub memory_load_pct: u32,
    pub total_formatted: String,
    pub avail_formatted: String,
    pub used_formatted: String,
    pub pagefile_total_formatted: String,
    pub pagefile_avail_formatted: String,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;

    pub const CREATE_NO_WINDOW: u32 = 0x08000000;
    pub const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
    pub const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
    pub const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

    const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
    const TOKEN_QUERY: u32 = 0x0008;
    const SE_PRIVILEGE_ENABLED: u32 = 0x00000002;
    const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;

    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct LUID {
        low_part: u32,
        high_part: i32,
    }

    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct LUID_AND_ATTRIBUTES {
        luid: LUID,
        attributes: u32,
    }

    #[repr(C)]
    struct TOKEN_PRIVILEGES {
        privilege_count: u32,
        privileges: [LUID_AND_ATTRIBUTES; 1],
    }

    #[repr(C)]
    struct MEMORYSTATUSEX {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> i32;
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn CloseHandle(hObject: *mut core::ffi::c_void) -> i32;
        fn GetLastError() -> u32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(
            ProcessHandle: *mut core::ffi::c_void,
            DesiredAccess: u32,
            TokenHandle: *mut *mut core::ffi::c_void,
        ) -> i32;
        fn LookupPrivilegeValueW(
            lpSystemName: *const u16,
            lpName: *const u16,
            lpLuid: *mut LUID,
        ) -> i32;
        fn AdjustTokenPrivileges(
            TokenHandle: *mut core::ffi::c_void,
            DisableAllPrivileges: i32,
            NewState: *const TOKEN_PRIVILEGES,
            BufferLength: u32,
            PreviousState: *mut core::ffi::c_void,
            ReturnLength: *mut u32,
        ) -> i32;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSetSystemInformation(
            SystemInformationClass: u32,
            SystemInformation: *mut core::ffi::c_void,
            SystemInformationLength: u32,
        ) -> i32;
    }

    /// Enable a Windows token privilege (e.g. `SeDebugPrivilege`) on the current process.
    pub fn enable_privilege(priv_name: &str) -> bool {
        let mut token: *mut core::ffi::c_void = std::ptr::null_mut();
        let ok_tok = unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            )
        };
        if ok_tok == 0 || token.is_null() {
            return false;
        }

        let mut luid = LUID::default();
        let wide = to_wide(priv_name);
        let ok_luid = unsafe { LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid) };
        if ok_luid == 0 {
            unsafe { CloseHandle(token) };
            return false;
        }

        let tp = TOKEN_PRIVILEGES {
            privilege_count: 1,
            privileges: [LUID_AND_ATTRIBUTES {
                luid,
                attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let ok_adj = unsafe {
            AdjustTokenPrivileges(
                token,
                0,
                &tp,
                std::mem::size_of::<TOKEN_PRIVILEGES>() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        let err = unsafe { GetLastError() };
        unsafe { CloseHandle(token) };
        // ERROR_SUCCESS == 0; AdjustTokenPrivileges returns non-zero even on ERROR_NOT_ALL_ASSIGNED (1300)
        ok_adj != 0 && err == 0
    }

    /// Execute a `SystemMemoryListInformation` command via `NtSetSystemInformation`.
    pub fn nt_memory_list_command(mut cmd: u32) -> Result<(), i32> {
        let status = unsafe {
            NtSetSystemInformation(
                SYSTEM_MEMORY_LIST_INFORMATION,
                &mut cmd as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(status)
        }
    }

    pub fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn run_cmd_hidden(prog: &str, args: &[&str]) -> Result<String, String> {
        let output = std::process::Command::new(prog)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to execute {}: {}", prog, e))?;

        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        if output.status.success() {
            Ok(if stdout.is_empty() {
                "Command completed successfully.".to_string()
            } else {
                stdout
            })
        } else {
            let msg = if !stderr.is_empty() { stderr } else { stdout };
            Err(if msg.is_empty() {
                format!("{} failed (Administrator privileges may be required).", prog)
            } else {
                msg
            })
        }
    }

    pub fn read_memory_status() -> RamStatus {
        let mut mem = MEMORYSTATUSEX {
            dw_length: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };
        if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
            let used = mem.ull_total_phys.saturating_sub(mem.ull_avail_phys);
            RamStatus {
                total_bytes: mem.ull_total_phys,
                avail_bytes: mem.ull_avail_phys,
                used_bytes: used,
                memory_load_pct: mem.dw_memory_load,
                total_formatted: format_bytes(mem.ull_total_phys),
                avail_formatted: format_bytes(mem.ull_avail_phys),
                used_formatted: format_bytes(used),
                pagefile_total_formatted: format_bytes(mem.ull_total_page_file),
                pagefile_avail_formatted: format_bytes(mem.ull_avail_page_file),
            }
        } else {
            RamStatus {
                total_bytes: 0,
                avail_bytes: 0,
                used_bytes: 0,
                memory_load_pct: 0,
                total_formatted: "0 B".to_string(),
                avail_formatted: "0 B".to_string(),
                used_formatted: "0 B".to_string(),
                pagefile_total_formatted: "0 B".to_string(),
                pagefile_avail_formatted: "0 B".to_string(),
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;
    pub const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
    pub const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
    pub const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

    pub fn enable_privilege(_priv_name: &str) -> bool {
        false
    }
    pub fn nt_memory_list_command(_cmd: u32) -> Result<(), i32> {
        Err(-1)
    }
    pub fn to_wide(_s: &str) -> Vec<u16> {
        vec![0]
    }
    pub fn run_cmd_hidden(_prog: &str, _args: &[&str]) -> Result<String, String> {
        Err("Only supported on Windows".to_string())
    }
    pub fn read_memory_status() -> RamStatus {
        RamStatus {
            total_bytes: 16_000_000_000,
            avail_bytes: 8_000_000_000,
            used_bytes: 8_000_000_000,
            memory_load_pct: 50,
            total_formatted: "14.90 GB".to_string(),
            avail_formatted: "7.45 GB".to_string(),
            used_formatted: "7.45 GB".to_string(),
            pagefile_total_formatted: "4.00 GB".to_string(),
            pagefile_avail_formatted: "3.50 GB".to_string(),
        }
    }
}

#[cfg(target_os = "windows")]
pub mod win32_reg {
    use super::to_wide;

    pub type HKEY = *mut core::ffi::c_void;
    pub const HKEY_LOCAL_MACHINE: HKEY = 0x80000002usize as HKEY;
    pub const KEY_READ: u32 = 0x20019;
    pub const ERROR_SUCCESS: i32 = 0;

    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegOpenKeyExW(
            hKey: HKEY,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut HKEY,
        ) -> i32;
        pub fn RegEnumKeyExW(
            hKey: HKEY,
            dwIndex: u32,
            lpName: *mut u16,
            lpcchName: *mut u32,
            lpReserved: *mut u32,
            lpClass: *mut u16,
            lpcchClass: *mut u32,
            lpftLastWriteTime: *mut u8,
        ) -> i32;
        pub fn RegQueryValueExW(
            hKey: HKEY,
            lpValueName: *const u16,
            lpReserved: *mut u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;
        pub fn RegCloseKey(hKey: HKEY) -> i32;
    }

    pub fn read_reg_string(hkey: HKEY, value_name: &str) -> Option<String> {
        let name_w = to_wide(value_name);
        let mut buf = vec![0u16; 512];
        let mut byte_len = (buf.len() * 2) as u32;
        let mut rtype: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut rtype,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            )
        };
        if rc == ERROR_SUCCESS && byte_len >= 2 {
            let char_len = (byte_len as usize / 2).min(buf.len());
            let s = String::from_utf16_lossy(&buf[..char_len])
                .trim_end_matches('\0')
                .trim()
                .to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}

pub use imp::{
    enable_privilege, nt_memory_list_command, read_memory_status, run_cmd_hidden, to_wide,
    MEMORY_EMPTY_WORKING_SETS, MEMORY_FLUSH_MODIFIED_LIST, MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST,
};
