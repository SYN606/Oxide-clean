use crate::cleaner::format_bytes;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalZoneReading {
    pub name: String,
    pub temp_c: f32,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemTelemetry {
    pub cpu_name: String,
    pub cpu_cores: u32,
    pub cpu_usage_pct: f32,
    pub ram_usage_pct: u32,
    pub ram_used_formatted: String,
    pub ram_total_formatted: String,
    pub uptime_formatted: String,
    pub gpu_name: Option<String>,
    pub gpu_temp_c: Option<u32>,
    pub gpu_usage_pct: Option<u32>,
    pub gpu_vram_used_mb: Option<u64>,
    pub gpu_vram_total_mb: Option<u64>,
    pub thermal_zones: Vec<ThermalZoneReading>,
    pub thermal_note: Option<String>,
    pub net_rx_kbps: f64,
    pub net_tx_kbps: f64,
    pub net_rx_formatted: String,
    pub net_tx_formatted: String,
    pub timestamp_unix: u64,
}

#[derive(Default)]
pub struct MonitorState {
    pub prev_cpu_times: Mutex<Option<(u64, u64, u64)>>,
    pub prev_net_bytes: Mutex<Option<(Instant, u64, u64)>>,
    pub cached_acpi: Mutex<Option<(Instant, Vec<ThermalZoneReading>, Option<String>)>>,
    pub acpi_refreshing: AtomicBool,
}

pub fn compute_cpu_usage_pct(prev: (u64, u64, u64), curr: (u64, u64, u64)) -> f32 {
    let idle_delta = curr.0.saturating_sub(prev.0);
    let kernel_delta = curr.1.saturating_sub(prev.1);
    let user_delta = curr.2.saturating_sub(prev.2);
    let total = kernel_delta.saturating_add(user_delta);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(idle_delta);
    let pct = (busy as f64 / total as f64) * 100.0;
    ((pct * 10.0).round() / 10.0).clamp(0.0, 100.0) as f32
}

pub fn format_uptime(total_seconds: u64) -> String {
    let days = total_seconds / 86400;
    let hours = (total_seconds % 86400) / 3600;
    let mins = (total_seconds % 3600) / 60;
    if days > 0 {
        format!("{}d {}h {}m", days, hours, mins)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}

pub fn tenths_kelvin_to_celsius(tenths_k: u32) -> f32 {
    let c = (tenths_k as f32 - 2732.0) / 10.0;
    (c * 10.0).round() / 10.0
}

#[cfg(target_os = "windows")]
mod win32_mon {
    use super::*;
    use crate::win_util::win32_reg::*;
    use crate::win_util::to_wide;
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct FILETIME {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    #[repr(C)]
    struct SYSTEM_INFO {
        w_processor_architecture: u16,
        w_reserved: u16,
        dw_page_size: u32,
        lp_minimum_application_address: *mut core::ffi::c_void,
        lp_maximum_application_address: *mut core::ffi::c_void,
        dw_active_processor_mask: usize,
        dw_number_of_processors: u32,
        dw_processor_type: u32,
        dw_allocation_granularity: u32,
        w_processor_level: u16,
        w_processor_revision: u16,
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

    type HMODULE = *mut core::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(
            lpIdleTime: *mut FILETIME,
            lpKernelTime: *mut FILETIME,
            lpUserTime: *mut FILETIME,
        ) -> i32;
        fn GetSystemInfo(lpSystemInfo: *mut SYSTEM_INFO);
        fn GetTickCount64() -> u64;
        fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> i32;
        fn LoadLibraryW(lpLibFileName: *const u16) -> HMODULE;
        fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const core::ffi::c_void;
        fn FreeLibrary(hLibModule: HMODULE) -> i32;
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *const core::ffi::c_void,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: *mut core::ffi::c_void,
        ) -> *mut core::ffi::c_void;
        fn DeviceIoControl(
            hDevice: *mut core::ffi::c_void,
            dwIoControlCode: u32,
            lpInBuffer: *const core::ffi::c_void,
            nInBufferSize: u32,
            lpOutBuffer: *mut core::ffi::c_void,
            nOutBufferSize: u32,
            lpBytesReturned: *mut u32,
            lpOverlapped: *mut core::ffi::c_void,
        ) -> i32;
        fn CloseHandle(hObject: *mut core::ffi::c_void) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
    }

    fn ft_to_u64(ft: FILETIME) -> u64 {
        ((ft.dw_high_date_time as u64) << 32) | (ft.dw_low_date_time as u64)
    }

    pub fn read_system_times() -> Option<(u64, u64, u64)> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok != 0 {
            Some((ft_to_u64(idle), ft_to_u64(kernel), ft_to_u64(user)))
        } else {
            None
        }
    }

    pub fn read_cpu_info() -> (String, u32) {
        let mut si: SYSTEM_INFO = unsafe { std::mem::zeroed() };
        unsafe { GetSystemInfo(&mut si) };
        let cores = si.dw_number_of_processors.max(1);

        let sub = to_wide("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0");
        let mut hkey: HKEY = std::ptr::null_mut();
        let mut cpu_name = "Windows Processor".to_string();

        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, sub.as_ptr(), 0, KEY_READ, &mut hkey) }
            == ERROR_SUCCESS
        {
            if let Some(s) = read_reg_string(hkey, "ProcessorNameString") {
                cpu_name = s;
            }
            unsafe {
                RegCloseKey(hkey);
            }
        }

        (cpu_name, cores)
    }

    pub fn read_ram_and_uptime() -> (u32, String, String, String) {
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
        let ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
        let uptime_secs = unsafe { GetTickCount64() } / 1000;
        let uptime_str = format_uptime(uptime_secs);

        if ok != 0 {
            let used = mem.ull_total_phys.saturating_sub(mem.ull_avail_phys);
            (
                mem.dw_memory_load,
                format_bytes(used),
                format_bytes(mem.ull_total_phys),
                uptime_str,
            )
        } else {
            (0, "0 B".to_string(), "0 B".to_string(), uptime_str)
        }
    }

    #[repr(C)]
    struct NvmlUtilization {
        gpu: u32,
        memory: u32,
    }

    #[repr(C)]
    struct NvmlMemory {
        total: u64,
        free: u64,
        used: u64,
    }

    pub struct GpuTelemetry {
        pub name: Option<String>,
        pub temp_c: Option<u32>,
        pub usage_pct: Option<u32>,
        pub vram_used_mb: Option<u64>,
        pub vram_total_mb: Option<u64>,
    }

    struct NvmlApi {
        dev: *mut core::ffi::c_void,
        gpu_name: Option<String>,
        get_temp: Option<extern "C" fn(*mut core::ffi::c_void, u32, *mut u32) -> i32>,
        get_util: Option<extern "C" fn(*mut core::ffi::c_void, *mut NvmlUtilization) -> i32>,
        get_mem: Option<extern "C" fn(*mut core::ffi::c_void, *mut NvmlMemory) -> i32>,
    }

    unsafe impl Send for NvmlApi {}
    unsafe impl Sync for NvmlApi {}

    static NVML_CACHE: std::sync::OnceLock<Option<NvmlApi>> = std::sync::OnceLock::new();

    fn init_nvml() -> Option<NvmlApi> {
        let mut h_mod = unsafe { LoadLibraryW(to_wide("nvml.dll").as_ptr()) };
        if h_mod.is_null() {
            h_mod = unsafe {
                LoadLibraryW(
                    to_wide("C:\\Program Files\\NVIDIA Corporation\\NVSMI\\nvml.dll").as_ptr(),
                )
            };
        }
        if h_mod.is_null() {
            return None;
        }

        unsafe {
            let init_ptr = GetProcAddress(h_mod, b"nvmlInit_v2\0".as_ptr());
            let get_handle_ptr = GetProcAddress(h_mod, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr());
            if init_ptr.is_null() || get_handle_ptr.is_null() {
                FreeLibrary(h_mod);
                return None;
            }

            let init: extern "C" fn() -> i32 = std::mem::transmute(init_ptr);
            if init() != 0 {
                FreeLibrary(h_mod);
                return None;
            }

            let get_handle: extern "C" fn(u32, *mut *mut core::ffi::c_void) -> i32 =
                std::mem::transmute(get_handle_ptr);
            let mut dev: *mut core::ffi::c_void = std::ptr::null_mut();
            if get_handle(0, &mut dev) != 0 || dev.is_null() {
                FreeLibrary(h_mod);
                return None;
            }

            let get_name_ptr = GetProcAddress(h_mod, b"nvmlDeviceGetName\0".as_ptr());
            let gpu_name = if !get_name_ptr.is_null() {
                let get_name: extern "C" fn(*mut core::ffi::c_void, *mut u8, u32) -> i32 =
                    std::mem::transmute(get_name_ptr);
                let mut buf = [0u8; 96];
                if get_name(dev, buf.as_mut_ptr(), buf.len() as u32) == 0 {
                    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                    Some(String::from_utf8_lossy(&buf[..len]).to_string())
                } else {
                    None
                }
            } else {
                None
            };

            let get_temp_ptr = GetProcAddress(h_mod, b"nvmlDeviceGetTemperature\0".as_ptr());
            let get_util_ptr = GetProcAddress(h_mod, b"nvmlDeviceGetUtilizationRates\0".as_ptr());
            let get_mem_ptr = GetProcAddress(h_mod, b"nvmlDeviceGetMemoryInfo\0".as_ptr());

            Some(NvmlApi {
                dev,
                gpu_name,
                get_temp: (!get_temp_ptr.is_null()).then(|| std::mem::transmute(get_temp_ptr)),
                get_util: (!get_util_ptr.is_null()).then(|| std::mem::transmute(get_util_ptr)),
                get_mem: (!get_mem_ptr.is_null()).then(|| std::mem::transmute(get_mem_ptr)),
            })
        }
    }

    pub fn read_nvidia_gpu() -> GpuTelemetry {
        let mut out = GpuTelemetry {
            name: None,
            temp_c: None,
            usage_pct: None,
            vram_used_mb: None,
            vram_total_mb: None,
        };

        let Some(api) = NVML_CACHE.get_or_init(init_nvml) else {
            return out;
        };

        out.name = api.gpu_name.clone();
        if let Some(get_temp) = api.get_temp {
            let mut t = 0u32;
            if get_temp(api.dev, 0, &mut t) == 0 {
                out.temp_c = Some(t);
            }
        }
        if let Some(get_util) = api.get_util {
            let mut util = NvmlUtilization { gpu: 0, memory: 0 };
            if get_util(api.dev, &mut util) == 0 {
                out.usage_pct = Some(util.gpu);
            }
        }
        if let Some(get_mem) = api.get_mem {
            let mut mem = NvmlMemory {
                total: 0,
                free: 0,
                used: 0,
            };
            if get_mem(api.dev, &mut mem) == 0 {
                out.vram_used_mb = Some(mem.used / (1024 * 1024));
                out.vram_total_mb = Some(mem.total / (1024 * 1024));
            }
        }
        out
    }

    /// Fast (<2ms) native Win32 NVMe/SSD temperature query via `IOCTL_STORAGE_QUERY_PROPERTY`.
    pub fn read_nvme_drive_temps() -> Vec<ThermalZoneReading> {
        const FILE_SHARE_READ_WRITE: u32 = 0x00000003;
        const OPEN_EXISTING: u32 = 3;
        const INVALID_HANDLE_VALUE: isize = -1;
        const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D1400;
        const STORAGE_DEVICE_PROPERTY: u32 = 0;
        const STORAGE_DEVICE_TEMPERATURE_PROPERTY: u32 = 50;

        #[repr(C)]
        struct StoragePropertyQuery {
            property_id: u32,
            query_type: u32,
            additional_parameters: [u8; 4],
        }

        #[repr(C)]
        #[derive(Default, Copy, Clone)]
        struct StorageTemperatureInfo {
            index: u16,
            temperature: i16,
            over_threshold: i16,
            under_threshold: i16,
            over_threshold_changable: u8,
            under_threshold_changable: u8,
            event_generated: u8,
            reserved0: u8,
            reserved1: u32,
        }

        #[repr(C)]
        #[derive(Default)]
        struct StorageTemperatureDataDescriptor {
            version: u32,
            size: u32,
            critical_temperature: i16,
            warning_temperature: i16,
            info_count: u16,
            reserved0: [u8; 2],
            reserved1: [u32; 2],
            temperature_info: [StorageTemperatureInfo; 4],
        }

        #[repr(C)]
        struct StorageDeviceDescriptorHeader {
            version: u32,
            size: u32,
            device_type: u8,
            device_type_modifier: u8,
            removable_media: u8,
            command_queueing: u8,
            vendor_id_offset: u32,
            product_id_offset: u32,
            product_revision_offset: u32,
            serial_number_offset: u32,
            bus_type: u32,
            raw_properties_length: u32,
        }

        let mut readings = Vec::new();
        for idx in 0..8u32 {
            let path = format!("\\\\.\\PhysicalDrive{}", idx);
            let wide = to_wide(&path);
            let h_dev = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    0,
                    FILE_SHARE_READ_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if h_dev.is_null() || h_dev as isize == INVALID_HANDLE_VALUE {
                continue;
            }

            let temp_query = StoragePropertyQuery {
                property_id: STORAGE_DEVICE_TEMPERATURE_PROPERTY,
                query_type: 0,
                additional_parameters: [0; 4],
            };
            let mut temp_desc = StorageTemperatureDataDescriptor::default();
            let mut bytes_ret: u32 = 0;
            let ok_temp = unsafe {
                DeviceIoControl(
                    h_dev,
                    IOCTL_STORAGE_QUERY_PROPERTY,
                    &temp_query as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<StoragePropertyQuery>() as u32,
                    &mut temp_desc as *mut _ as *mut core::ffi::c_void,
                    std::mem::size_of::<StorageTemperatureDataDescriptor>() as u32,
                    &mut bytes_ret,
                    std::ptr::null_mut(),
                )
            };

            if ok_temp != 0 && temp_desc.info_count > 0 {
                let t = temp_desc.temperature_info[0].temperature;
                if t > 5 && t < 120 {
                    let mut drive_name = format!("Drive #{}", idx);
                    let dev_query = StoragePropertyQuery {
                        property_id: STORAGE_DEVICE_PROPERTY,
                        query_type: 0,
                        additional_parameters: [0; 4],
                    };
                    let mut dev_buf = vec![0u8; 512];
                    let mut dev_ret: u32 = 0;
                    let ok_dev = unsafe {
                        DeviceIoControl(
                            h_dev,
                            IOCTL_STORAGE_QUERY_PROPERTY,
                            &dev_query as *const _ as *const core::ffi::c_void,
                            std::mem::size_of::<StoragePropertyQuery>() as u32,
                            dev_buf.as_mut_ptr() as *mut core::ffi::c_void,
                            dev_buf.len() as u32,
                            &mut dev_ret,
                            std::ptr::null_mut(),
                        )
                    };
                    if ok_dev != 0 && dev_ret as usize >= std::mem::size_of::<StorageDeviceDescriptorHeader>() {
                        let hdr = unsafe { &*(dev_buf.as_ptr() as *const StorageDeviceDescriptorHeader) };
                        let off = hdr.product_id_offset as usize;
                        if off > 0 && off < dev_buf.len() {
                            let end = dev_buf[off..]
                                .iter()
                                .position(|&b| b == 0)
                                .map(|p| off + p)
                                .unwrap_or(dev_buf.len());
                            let model = String::from_utf8_lossy(&dev_buf[off..end]).trim().to_string();
                            if !model.is_empty() {
                                drive_name = format!("{} (SSD/NVMe)", model);
                            }
                        }
                    }

                    readings.push(ThermalZoneReading {
                        name: drive_name,
                        temp_c: t as f32,
                        source: "Native SMART".to_string(),
                    });
                }
            }

            unsafe {
                CloseHandle(h_dev);
            }
        }
        readings
    }

    pub fn read_acpi_thermal_zones() -> (Vec<ThermalZoneReading>, Option<String>) {
        let is_admin = unsafe { IsUserAnAdmin() != 0 };
        if !is_admin {
            return (
                vec![],
                Some("Run as Administrator to query Windows CPU & ACPI thermal sensors.".to_string()),
            );
        }

        // Query WMI hardware & thermal zone sensors (NVMe/SSD is already queried natively in <2ms)
        let ps_cmd = r#"
$ErrorActionPreference = 'SilentlyContinue'
foreach ($ns in @('root/LibreHardwareMonitor', 'root/OpenHardwareMonitor')) {
  Get-CimInstance -Namespace $ns -ClassName Sensor | Where-Object { $_.SensorType -eq 'Temperature' -and $_.Value -gt 0 -and $_.Value -lt 130 } | ForEach-Object {
    "LHM|$($_.Name)|$([math]::Round($_.Value, 1))"
  }
}
Get-CimInstance -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation | ForEach-Object {
  $t = if ($_.HighPrecisionTemperature -gt 2000) { [math]::Round(($_.HighPrecisionTemperature - 2732) / 10, 1) } elseif ($_.Temperature -gt 200) { [math]::Round($_.Temperature - 273.15, 1) } else { 0 }
  if ($t -gt 5 -and $t -lt 130) { "TZINFO|$($_.Name)|$t" }
}
Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature | ForEach-Object {
  "ACPI|$($_.InstanceName)|$($_.CurrentTemperature)"
}
"#;
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", ps_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        let Ok(out) = output else {
            return (vec![], Some("Unable to query hardware thermal sensors.".to_string()));
        };

        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut real_zones: Vec<ThermalZoneReading> = Vec::new();
        let mut acpi_zones: Vec<ThermalZoneReading> = Vec::new();

        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut parts = trimmed.splitn(3, '|');
            let (Some(kind), Some(raw_name), Some(raw_val)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };

            match kind {
                "LHM" => {
                    if let Ok(temp_c) = raw_val.trim().parse::<f32>() {
                        real_zones.push(ThermalZoneReading {
                            name: raw_name.trim().to_string(),
                            temp_c,
                            source: "Hardware Sensor".to_string(),
                        });
                    }
                }
                "TZINFO" => {
                    if let Ok(temp_c) = raw_val.trim().parse::<f32>() {
                        let clean = raw_name
                            .split('\\')
                            .last()
                            .unwrap_or("Thermal Zone")
                            .trim()
                            .to_string();
                        let reading = ThermalZoneReading {
                            name: clean,
                            temp_c,
                            source: "Windows Thermal".to_string(),
                        };
                        if (temp_c - 27.8).abs() <= 0.2 {
                            acpi_zones.push(reading);
                        } else {
                            real_zones.push(reading);
                        }
                    }
                }
                "DISK" => {
                    if let Ok(temp_c) = raw_val.trim().parse::<f32>() {
                        real_zones.push(ThermalZoneReading {
                            name: format!("{} (SSD/NVMe)", raw_name.trim()),
                            temp_c,
                            source: "Storage SMART".to_string(),
                        });
                    }
                }
                "ACPI" => {
                    if let Ok(tenths_k) = raw_val.trim().parse::<u32>() {
                        if tenths_k > 2000 && tenths_k < 4500 {
                            let temp_c = tenths_kelvin_to_celsius(tenths_k);
                            let clean_name = raw_name
                                .split('\\')
                                .last()
                                .unwrap_or("Thermal Zone")
                                .split('_')
                                .next()
                                .unwrap_or("Thermal Zone")
                                .to_string();
                            acpi_zones.push(ThermalZoneReading {
                                name: format!("{} #{}", clean_name, acpi_zones.len() + 1),
                                temp_c,
                                source: "Windows ACPI".to_string(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        // Prefer real hardware/thermal/SMART sensors; only fall back to ACPI if no real sensors exist,
        // or append non-stub ACPI readings. (3010 tenths-K = 27.8°C is a common static BIOS ACPI stub.)
        if real_zones.is_empty() {
            real_zones.extend(acpi_zones);
        } else {
            for z in acpi_zones {
                if (z.temp_c - 27.8).abs() > 0.2 {
                    real_zones.push(z);
                }
            }
        }

        let note = if real_zones.is_empty() {
            Some("No thermal sensors exposed by firmware (install LibreHardwareMonitor for per-core CPU temps).".to_string())
        } else {
            None
        };
        (real_zones, note)
    }

    #[repr(C)]
    struct MIB_IFROW {
        wsz_name: [u16; 256],
        dw_index: u32,
        dw_type: u32,
        dw_mtu: u32,
        dw_speed: u32,
        dw_phys_addr_len: u32,
        b_phys_addr: [u8; 8],
        dw_admin_status: u32,
        dw_oper_status: u32,
        dw_last_change: u32,
        dw_in_octets: u32,
        dw_in_ucast_pkts: u32,
        dw_in_nucast_pkts: u32,
        dw_in_discards: u32,
        dw_in_errors: u32,
        dw_in_unknown_protos: u32,
        dw_out_octets: u32,
        dw_out_ucast_pkts: u32,
        dw_out_nucast_pkts: u32,
        dw_out_discards: u32,
        dw_out_errors: u32,
        dw_out_qlen: u32,
        dw_descr_len: u32,
        b_descr: [u8; 256],
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetIfTable(pIfTable: *mut u8, pdwSize: *mut u32, bOrder: i32) -> u32;
    }

    pub fn read_network_totals() -> (u64, u64) {
        let mut size: u32 = 0;
        unsafe { GetIfTable(std::ptr::null_mut(), &mut size, 0) };
        if size == 0 {
            return (0, 0);
        }
        let mut buf = vec![0u8; size as usize + 64];
        let rc = unsafe { GetIfTable(buf.as_mut_ptr(), &mut size, 0) };
        if rc != 0 {
            return (0, 0);
        }

        let num_entries = unsafe { *(buf.as_ptr() as *const u32) } as usize;
        let rows_ptr = unsafe { buf.as_ptr().add(4) as *const MIB_IFROW };
        let mut total_in = 0u64;
        let mut total_out = 0u64;

        for i in 0..num_entries {
            let row = unsafe { &*rows_ptr.add(i) };
            // Skip loopback (24) and only count operational interfaces (5)
            if row.dw_type != 24 && row.dw_oper_status == 5 {
                total_in = total_in.saturating_add(row.dw_in_octets as u64);
                total_out = total_out.saturating_add(row.dw_out_octets as u64);
            }
        }
        (total_in, total_out)
    }
}

#[cfg(not(target_os = "windows"))]
mod win32_mon {
    use super::*;
    pub struct GpuTelemetry {
        pub name: Option<String>,
        pub temp_c: Option<u32>,
        pub usage_pct: Option<u32>,
        pub vram_used_mb: Option<u64>,
        pub vram_total_mb: Option<u64>,
    }
    pub fn read_system_times() -> Option<(u64, u64, u64)> {
        None
    }
    pub fn read_cpu_info() -> (String, u32) {
        ("Preview CPU".to_string(), 8)
    }
    pub fn read_ram_and_uptime() -> (u32, String, String, String) {
        (45, "7.20 GB".to_string(), "16.00 GB".to_string(), "2h 15m".to_string())
    }
    pub fn read_nvidia_gpu() -> GpuTelemetry {
        GpuTelemetry {
            name: None,
            temp_c: None,
            usage_pct: None,
            vram_used_mb: None,
            vram_total_mb: None,
        }
    }
    pub fn read_nvme_drive_temps() -> Vec<ThermalZoneReading> {
        vec![]
    }
    pub fn read_acpi_thermal_zones() -> (Vec<ThermalZoneReading>, Option<String>) {
        (vec![], Some("Thermal monitoring requires Windows.".to_string()))
    }
    pub fn read_network_totals() -> (u64, u64) {
        (0, 0)
    }
}

pub fn collect_telemetry(state: &Arc<MonitorState>) -> SystemTelemetry {
    let cpu_usage_pct = if let Some(curr) = win32_mon::read_system_times() {
        let mut guard = state.prev_cpu_times.lock().unwrap();
        let pct = if let Some(prev) = *guard {
            compute_cpu_usage_pct(prev, curr)
        } else {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if let Some(curr2) = win32_mon::read_system_times() {
                let p = compute_cpu_usage_pct(curr, curr2);
                *guard = Some(curr2);
                return build_telemetry(state, p);
            }
            0.0
        };
        *guard = Some(curr);
        pct
    } else {
        0.0
    };

    build_telemetry(state, cpu_usage_pct)
}

fn build_telemetry(state: &Arc<MonitorState>, cpu_usage_pct: f32) -> SystemTelemetry {
    let (cpu_name, cpu_cores) = win32_mon::read_cpu_info();
    let (ram_usage_pct, ram_used_formatted, ram_total_formatted, uptime_formatted) =
        win32_mon::read_ram_and_uptime();
    let gpu = win32_mon::read_nvidia_gpu();

    // Instant (<2ms) native NVMe/SSD SMART temperatures on every tick
    let mut thermal_zones = win32_mon::read_nvme_drive_temps();

    // Refresh WMI/LHM sensors asynchronously in the background every 10s so UI polling never blocks
    let (wmi_zones, thermal_note) = {
        let cache = state.cached_acpi.lock().unwrap();
        let needs_refresh = match &*cache {
            Some((ts, _, _)) => ts.elapsed().as_secs() >= 10,
            None => true,
        };
        if needs_refresh && !state.acpi_refreshing.swap(true, Ordering::AcqRel) {
            let st = Arc::clone(state);
            std::thread::spawn(move || {
                let (zones, note) = win32_mon::read_acpi_thermal_zones();
                {
                    let mut c = st.cached_acpi.lock().unwrap();
                    *c = Some((Instant::now(), zones, note));
                }
                st.acpi_refreshing.store(false, Ordering::Release);
            });
        }
        if let Some((_, zones, note)) = &*cache {
            (zones.clone(), note.clone())
        } else {
            (vec![], None)
        }
    };

    for z in wmi_zones {
        if thermal_zones.is_empty() || (z.temp_c - 27.8).abs() > 0.2 {
            thermal_zones.push(z);
        }
    }
    let thermal_note = if thermal_zones.is_empty() {
        thermal_note
    } else {
        None
    };

    let (net_rx_kbps, net_tx_kbps) = {
        let (curr_in, curr_out) = win32_mon::read_network_totals();
        let now = Instant::now();
        let mut net_guard = state.prev_net_bytes.lock().unwrap();
        let rates = if let Some((prev_ts, prev_in, prev_out)) = *net_guard {
            let dt = now.duration_since(prev_ts).as_secs_f64();
            if dt > 0.05 && curr_in >= prev_in && curr_out >= prev_out {
                let rx = ((curr_in - prev_in) as f64 / 1024.0) / dt;
                let tx = ((curr_out - prev_out) as f64 / 1024.0) / dt;
                ((rx * 10.0).round() / 10.0, (tx * 10.0).round() / 10.0)
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };
        *net_guard = Some((now, curr_in, curr_out));
        rates
    };

    let format_rate = |kbps: f64| -> String {
        if kbps >= 1024.0 {
            format!("{:.2} MB/s", kbps / 1024.0)
        } else {
            format!("{:.1} KB/s", kbps)
        }
    };

    let timestamp_unix = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    SystemTelemetry {
        cpu_name,
        cpu_cores,
        cpu_usage_pct,
        ram_usage_pct,
        ram_used_formatted,
        ram_total_formatted,
        uptime_formatted,
        gpu_name: gpu.name,
        gpu_temp_c: gpu.temp_c,
        gpu_usage_pct: gpu.usage_pct,
        gpu_vram_used_mb: gpu.vram_used_mb,
        gpu_vram_total_mb: gpu.vram_total_mb,
        thermal_zones,
        thermal_note,
        net_rx_kbps,
        net_tx_kbps,
        net_rx_formatted: format_rate(net_rx_kbps),
        net_tx_formatted: format_rate(net_tx_kbps),
        timestamp_unix,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_delta_calculation() {
        // 25% busy: total = 1000, idle = 750
        let pct = compute_cpu_usage_pct((1000, 2000, 1000), (1750, 2500, 1500));
        assert!((pct - 25.0).abs() < 0.2);
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(300), "5m");
        assert_eq!(format_uptime(3720), "1h 2m");
        assert_eq!(format_uptime(90060), "1d 1h 1m");
    }

    #[test]
    fn test_kelvin_tenths_to_celsius() {
        // 3232 tenths of Kelvin = 323.2 K = 50.0 C
        assert!((tenths_kelvin_to_celsius(3232) - 50.0).abs() < 0.1);
    }
}
