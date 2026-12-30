import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export const isTauriEnv = () =>
  typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__ !== 'undefined';

export async function callBackend(cmd, args = {}) {
  if (isTauriEnv()) {
    return invoke(cmd, args);
  }
  return mockInvoke(cmd, args);
}

export async function onBackendEvent(eventName, handler) {
  if (isTauriEnv()) {
    return listen(eventName, (event) => handler(event.payload));
  }
  return () => {};
}

export function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(2))} ${sizes[i]}`;
}

export function formatDate(unixSeconds) {
  if (!unixSeconds) return 'Unknown';
  const d = new Date(unixSeconds * 1000);
  return d.toLocaleString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

// Browser preview fallback
async function mockInvoke(cmd, args) {
  await new Promise((r) => setTimeout(r, 150));
  switch (cmd) {
    case 'get_drives_info':
      return [
        {
          drive: 'C:\\',
          total_bytes: 160400000000,
          free_bytes: 91400000000,
          total_formatted: '149.39 GB',
          free_formatted: '85.12 GB',
          percent_free: 57.0,
          is_system: true,
        },
        {
          drive: 'D:\\',
          total_bytes: 349300000000,
          free_bytes: 176400000000,
          total_formatted: '325.34 GB',
          free_formatted: '164.34 GB',
          percent_free: 50.5,
          is_system: false,
        },
      ];
    case 'get_system_status':
      return {
        is_admin: false,
        os_arch: 'x86_64',
        computer_name: 'PREVIEW-PC',
        running_apps: ['firefox.exe'],
      };
    case 'get_persisted_state':
      return {
        settings: {
          temp_min_age_hours: 24,
          hide_empty_items: false,
          excluded_paths: [],
          large_file_min_mb: 100,
          minimize_to_tray: false,
          scheduled_clean_enabled: false,
          scheduled_clean_frequency: 'WEEKLY',
        },
        history: [],
        total_bytes_freed_ever: 0,
        total_files_removed_ever: 0,
      };
    case 'scan_disk':
      return [
        {
          id: 'sys_recycle_bin',
          name: 'Windows Recycle Bin',
          category: 'System',
          description: 'Deleted files across all local drives awaiting permanent removal',
          paths: ['All Local Drives ($Recycle.Bin)'],
          file_count: 12,
          total_bytes: 145000000,
          formatted_size: '138.28 MB',
          default_selected: false,
          requires_admin: false,
          is_special: true,
          respects_age_filter: false,
          running_process: null,
        },
        {
          id: 'sys_user_temp',
          name: 'User Temporary Files',
          category: 'System',
          description: 'Temporary files and logs created by user applications (%TEMP%)',
          paths: ['C:\\Users\\User\\AppData\\Local\\Temp'],
          file_count: 184,
          total_bytes: 340000000,
          formatted_size: '324.25 MB',
          default_selected: true,
          requires_admin: false,
          is_special: false,
          respects_age_filter: true,
          running_process: null,
        },
        {
          id: 'browser_firefox',
          name: 'Mozilla Firefox Web Cache',
          category: 'Browsers',
          description: 'Cached web pages and media across all Firefox profiles',
          paths: ['C:\\Users\\User\\AppData\\Local\\Mozilla\\Firefox\\Profiles\\default\\cache2'],
          file_count: 4210,
          total_bytes: 512000000,
          formatted_size: '488.28 MB',
          default_selected: true,
          requires_admin: false,
          is_special: false,
          respects_age_filter: false,
          running_process: 'firefox.exe',
        },
      ];
    case 'save_settings':
      return {
        settings: args.settings,
        history: [],
        total_bytes_freed_ever: 0,
        total_files_removed_ever: 0,
      };
    case 'get_ram_status':
      return {
        total_bytes: 16_000_000_000,
        avail_bytes: 8_500_000_000,
        used_bytes: 7_500_000_000,
        memory_load_pct: 47,
        total_formatted: '14.90 GB',
        avail_formatted: '7.92 GB',
        used_formatted: '6.98 GB',
        pagefile_total_formatted: '4.00 GB',
        pagefile_avail_formatted: '3.50 GB',
      };
    case 'get_running_processes':
      return [
        { pid: 1024, name: 'firefox.exe', memory_bytes: 640_000_000, formatted_memory: '610.35 MB', is_protected: false },
        { pid: 2048, name: 'explorer.exe', memory_bytes: 145_000_000, formatted_memory: '138.28 MB', is_protected: true },
      ];
    case 'get_startup_apps':
      return [];
    case 'get_services_list':
      return [];
    case 'get_network_adapters':
      return [
        {
          name: 'WiFi',
          description: 'Preview Wi-Fi Adapter',
          ipv4: '192.168.1.10',
          gateway: '192.168.1.1',
          dns_servers: '1.1.1.1',
          mac: '00-11-22-33-44-55',
          link_speed: '866.7 Mbps',
          is_virtual: false,
        },
      ];
    case 'get_system_telemetry':
      return {
        cpu_name: 'Preview x86_64 Processor',
        cpu_cores: 8,
        cpu_usage_pct: 14.5,
        ram_usage_pct: 47,
        ram_used_formatted: '6.98 GB',
        ram_total_formatted: '14.90 GB',
        uptime_formatted: '2h 15m',
        gpu_name: 'Preview GPU',
        gpu_temp_c: 42,
        gpu_usage_pct: 8,
        gpu_vram_used_mb: 512,
        gpu_vram_total_mb: 4096,
        thermal_zones: [{ name: 'NVMe SSD', temp_c: 39.0, source: 'Storage SMART' }],
        thermal_note: null,
        net_rx_kbps: 12.4,
        net_tx_kbps: 3.1,
        net_rx_formatted: '12.4 KB/s',
        net_tx_formatted: '3.1 KB/s',
        timestamp_unix: Math.floor(Date.now() / 1000),
      };
    default:
      return null;
  }
}
