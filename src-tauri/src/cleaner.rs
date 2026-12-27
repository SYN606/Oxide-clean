use crate::config::AppSettings;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResultItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub paths: Vec<String>,
    pub file_count: u64,
    pub total_bytes: u64,
    pub formatted_size: String,
    pub default_selected: bool,
    pub requires_admin: bool,
    pub is_special: bool,
    pub respects_age_filter: bool,
    pub running_process: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgressPayload {
    pub completed: usize,
    pub total: usize,
    pub current_item: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanProgressPayload {
    pub completed: usize,
    pub total: usize,
    pub current_item: String,
    pub bytes_freed_so_far: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanResult {
    pub files_removed: u64,
    pub files_skipped: u64,
    pub bytes_freed: u64,
    pub formatted_freed: String,
    pub cleaned_items: Vec<String>,
    pub skipped_items: Vec<String>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub drive: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub total_formatted: String,
    pub free_formatted: String,
    pub percent_free: f64,
    pub is_system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStatus {
    pub is_admin: bool,
    pub os_arch: String,
    pub computer_name: String,
    pub running_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileEntry {
    pub path: String,
    pub name: String,
    pub directory: String,
    pub extension: String,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub modified_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileProgressPayload {
    pub scanned_dirs: u64,
    pub scanned_files: u64,
    pub matches_found: usize,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileScanResult {
    pub files: Vec<LargeFileEntry>,
    pub scanned_files: u64,
    pub total_matched_bytes: u64,
    pub formatted_total: String,
    pub cancelled: bool,
}

pub struct CleanerRule {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub default_selected: bool,
    pub requires_admin: bool,
    pub is_special: bool,
    pub respects_age_filter: bool,
    pub process_names: &'static [&'static str],
    pub path_resolver: fn() -> Vec<PathBuf>,
    pub file_filter: Option<&'static [&'static str]>,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    const TB: u64 = 1024 * GB;

    if bytes >= TB {
        format!("{:.2} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub fn deduplicate_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for p in paths {
        let key = p.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            out.push(p);
        }
    }
    out
}

pub fn is_path_excluded(path: &Path, excluded_paths: &[String]) -> bool {
    if excluded_paths.is_empty() {
        return false;
    }
    let normalized = path
        .to_string_lossy()
        .to_lowercase()
        .replace('/', "\\");
    excluded_paths.iter().any(|ex| {
        let ex_norm = ex.trim().to_lowercase().replace('/', "\\");
        !ex_norm.is_empty()
            && (normalized == ex_norm || normalized.starts_with(&format!("{}\\", ex_norm.trim_end_matches('\\'))))
    })
}

fn expand_wildcard_subdirs(parent: &Path, sub_pattern: &str) -> Vec<PathBuf> {
    let mut resolved = Vec::new();
    if !parent.is_dir() {
        return resolved;
    }

    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let candidate = path.join(sub_pattern);
                if candidate.exists() {
                    resolved.push(candidate);
                }
            }
        }
    }
    resolved
}

fn collect_chromium_subpaths(user_data_dir: &Path, subs: &[&str]) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if !user_data_dir.is_dir() {
        return v;
    }
    for sub in subs {
        v.extend(expand_wildcard_subdirs(user_data_dir, sub));
    }
    v
}

fn collect_all_chromium_user_data() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let l = PathBuf::from(local);
        dirs.push(l.join("Google").join("Chrome").join("User Data"));
        dirs.push(l.join("Microsoft").join("Edge").join("User Data"));
        dirs.push(l.join("BraveSoftware").join("Brave-Browser").join("User Data"));
        dirs.push(l.join("Vivaldi").join("User Data"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let a = PathBuf::from(appdata).join("Opera Software");
        dirs.push(a.join("Opera Stable"));
        dirs.push(a.join("Opera GX Stable"));
    }
    dirs
}

fn collect_chromium_caches(user_data_dir: &Path) -> Vec<PathBuf> {
    let mut v = collect_chromium_subpaths(
        user_data_dir,
        &[
            "Cache",
            "Code Cache",
            "GPUCache",
            "DawnGraphiteCache",
            "DawnWebGPUCache",
            "Service Worker/CacheStorage",
        ],
    );

    for root_sub in ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"] {
        let p = user_data_dir.join(root_sub);
        if p.exists() {
            v.push(p);
        }
    }

    v
}

fn collect_updater_caches() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(&local);
        for known in ["SquirrelTemp", "Downloaded Installations"] {
            let p = base.join(known);
            if p.exists() {
                v.push(p);
            }
        }

        if let Ok(entries) = fs::read_dir(&base) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if name.ends_with("-updater") {
                        let pending = path.join("pending");
                        if pending.exists() {
                            v.push(pending);
                        }
                        let installer = path.join("installer.exe");
                        if installer.is_file() {
                            v.push(installer);
                        }
                    }
                }
            }
        }
    }
    v
}

pub fn get_rules() -> Vec<CleanerRule> {
    vec![
        // ================= SYSTEM & OS =================
        CleanerRule {
            id: "sys_user_temp",
            name: "User Temporary Files",
            category: "System",
            description: "Temporary files and logs created by user applications (%TEMP%)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: true,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(p) = std::env::var("TEMP") {
                    v.push(PathBuf::from(p));
                }
                if let Ok(p) = std::env::var("TMP") {
                    v.push(PathBuf::from(p));
                }
                if let Ok(p) = std::env::var("LOCALAPPDATA") {
                    v.push(PathBuf::from(p).join("Temp"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_win_temp",
            name: "Windows System Temp",
            category: "System",
            description: "Temporary files created by Windows services (%SYSTEMROOT%\\Temp)",
            default_selected: true,
            requires_admin: true,
            is_special: false,
            respects_age_filter: true,
            process_names: &[],
            path_resolver: || {
                let sysroot = std::env::var("SYSTEMROOT").unwrap_or_else(|_| "C:\\Windows".into());
                vec![PathBuf::from(sysroot).join("Temp")]
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_win_update",
            name: "Windows Update Download Cache",
            category: "System",
            description: "Downloaded Windows Update packages in SoftwareDistribution\\Download",
            default_selected: false,
            requires_admin: true,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let sysroot = std::env::var("SYSTEMROOT").unwrap_or_else(|_| "C:\\Windows".into());
                vec![PathBuf::from(sysroot)
                    .join("SoftwareDistribution")
                    .join("Download")]
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_delivery_opt",
            name: "Delivery Optimization Cache",
            category: "System",
            description: "Windows Update peer-to-peer delivery cache files",
            default_selected: false,
            requires_admin: true,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                let sysroot = std::env::var("SYSTEMROOT").unwrap_or_else(|_| "C:\\Windows".into());
                v.push(
                    PathBuf::from(&sysroot)
                        .join("ServiceProfiles")
                        .join("NetworkService")
                        .join("AppData")
                        .join("Local")
                        .join("Microsoft")
                        .join("Windows")
                        .join("DeliveryOptimization")
                        .join("Cache"),
                );
                if let Ok(pd) = std::env::var("PROGRAMDATA") {
                    v.push(
                        PathBuf::from(pd)
                            .join("Microsoft")
                            .join("Windows")
                            .join("DeliveryOptimization")
                            .join("Cache"),
                    );
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_crash_dumps",
            name: "Crash Dumps & Error Reports",
            category: "System",
            description: "Application dumps, kernel Minidumps, MEMORY.DMP, and WER reports",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut paths = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    paths.push(PathBuf::from(&local).join("CrashDumps"));
                    paths.push(
                        PathBuf::from(&local)
                            .join("Microsoft")
                            .join("Windows")
                            .join("WER"),
                    );
                }
                let sysroot = std::env::var("SYSTEMROOT").unwrap_or_else(|_| "C:\\Windows".into());
                paths.push(PathBuf::from(&sysroot).join("Minidump"));
                paths.push(PathBuf::from(&sysroot).join("MEMORY.DMP"));
                if let Ok(progdata) = std::env::var("PROGRAMDATA") {
                    paths.push(
                        PathBuf::from(&progdata)
                            .join("Microsoft")
                            .join("Windows")
                            .join("WER")
                            .join("ReportArchive"),
                    );
                    paths.push(
                        PathBuf::from(&progdata)
                            .join("Microsoft")
                            .join("Windows")
                            .join("WER")
                            .join("ReportQueue"),
                    );
                }
                deduplicate_paths(paths)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_win_logs",
            name: "Windows CBS & Upgrade Logs",
            category: "System",
            description: "Archived servicing logs in Windows\\Logs\\CBS and Panther",
            default_selected: false,
            requires_admin: true,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let sysroot = std::env::var("SYSTEMROOT").unwrap_or_else(|_| "C:\\Windows".into());
                vec![
                    PathBuf::from(&sysroot).join("Logs").join("CBS"),
                    PathBuf::from(&sysroot).join("Panther"),
                ]
            },
            file_filter: Some(&["log", "cab"]),
        },
        CleanerRule {
            id: "sys_win_old",
            name: "Previous Windows Installations",
            category: "System",
            description: "Old Windows.old or $Windows.~BT upgrade backup directories",
            default_selected: false,
            requires_admin: true,
            is_special: true,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
                let root = PathBuf::from(format!("{}\\", sys_drive));
                vec![
                    root.join("Windows.old"),
                    root.join("$Windows.~BT"),
                    root.join("$Windows.~WS"),
                ]
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_thumbnails",
            name: "Windows Thumbnail Cache",
            category: "System",
            description: "File Explorer thumbnail database files (*.db), rebuilt automatically",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    vec![PathBuf::from(local)
                        .join("Microsoft")
                        .join("Windows")
                        .join("Explorer")]
                } else {
                    vec![]
                }
            },
            file_filter: Some(&["db"]),
        },
        CleanerRule {
            id: "sys_inet_cache",
            name: "Windows Internet Cache (INetCache)",
            category: "System",
            description: "Cached web assets and temporary files from Windows components",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    vec![PathBuf::from(local)
                        .join("Microsoft")
                        .join("Windows")
                        .join("INetCache")]
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_uwp_packages",
            name: "Microsoft Store & UWP App Caches",
            category: "System",
            description: "Temporary and INetCache folders inside Store/UWP apps (Photos, Xbox, Store)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let pkg = PathBuf::from(local).join("Packages");
                    v.extend(expand_wildcard_subdirs(&pkg, "AC\\Temp"));
                    v.extend(expand_wildcard_subdirs(&pkg, "AC\\INetCache"));
                    v.extend(expand_wildcard_subdirs(&pkg, "TempState"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "sys_defender_logs",
            name: "Windows Defender Scan History",
            category: "System",
            description: "Old scan history results and support logs from Windows Security",
            default_selected: false,
            requires_admin: true,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(pd) = std::env::var("PROGRAMDATA") {
                    let base = PathBuf::from(pd).join("Microsoft").join("Windows Defender");
                    v.push(base.join("Scans").join("History").join("Results"));
                    v.push(base.join("Support"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },

        // ================= BROWSERS =================
        CleanerRule {
            id: "browser_firefox",
            name: "Mozilla Firefox Web Cache",
            category: "Browsers",
            description: "Cached web pages and media across all Firefox profiles (bookmarks & logins kept)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["firefox.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let profiles = PathBuf::from(local)
                        .join("Mozilla")
                        .join("Firefox")
                        .join("Profiles");
                    v.extend(expand_wildcard_subdirs(&profiles, "cache2"));
                    v.extend(expand_wildcard_subdirs(&profiles, "startupCache"));
                    v.extend(expand_wildcard_subdirs(&profiles, "jumpListCache"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_chrome",
            name: "Google Chrome Cache",
            category: "Browsers",
            description: "Web cache, GPU cache, and shader caches across all Chrome profiles",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["chrome.exe"],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let ud = PathBuf::from(local)
                        .join("Google")
                        .join("Chrome")
                        .join("User Data");
                    deduplicate_paths(collect_chromium_caches(&ud))
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_edge",
            name: "Microsoft Edge Cache",
            category: "Browsers",
            description: "Web cache, GPU cache, and shader caches across all Edge profiles",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["msedge.exe"],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let ud = PathBuf::from(local)
                        .join("Microsoft")
                        .join("Edge")
                        .join("User Data");
                    deduplicate_paths(collect_chromium_caches(&ud))
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_brave",
            name: "Brave Browser Cache",
            category: "Browsers",
            description: "Web cache, GPU cache, and code cache across all Brave profiles",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["brave.exe"],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let ud = PathBuf::from(local)
                        .join("BraveSoftware")
                        .join("Brave-Browser")
                        .join("User Data");
                    deduplicate_paths(collect_chromium_caches(&ud))
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_opera",
            name: "Opera & Opera GX Cache",
            category: "Browsers",
            description: "Cached web assets from Opera Stable and Opera GX",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["opera.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let op = PathBuf::from(local).join("Opera Software");
                    for flavor in ["Opera Stable", "Opera GX Stable"] {
                        let base = op.join(flavor);
                        v.push(base.join("Cache"));
                        v.push(base.join("System Cache"));
                    }
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_vivaldi",
            name: "Vivaldi Browser Cache",
            category: "Browsers",
            description: "Web cache and GPU cache across all Vivaldi profiles",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["vivaldi.exe"],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let ud = PathBuf::from(local).join("Vivaldi").join("User Data");
                    deduplicate_paths(collect_chromium_caches(&ud))
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_cookies_storage",
            name: "Browser Cookies & Site Storage",
            category: "Browsers",
            description: "Opt-in: Clears cookies, Local Storage, and IndexedDB across Chrome, Edge, Firefox, Brave, Opera & Vivaldi (signs out of websites; keeps bookmarks & passwords)",
            default_selected: false,
            requires_admin: false,
            is_special: true,
            respects_age_filter: false,
            process_names: &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                for ud in collect_all_chromium_user_data() {
                    v.extend(collect_chromium_subpaths(
                        &ud,
                        &["Network/Cookies", "Cookies", "Local Storage", "IndexedDB", "Session Storage"],
                    ));
                }
                if let Ok(appdata) = std::env::var("APPDATA") {
                    let ff = PathBuf::from(appdata).join("Mozilla").join("Firefox").join("Profiles");
                    v.extend(expand_wildcard_subdirs(&ff, "cookies.sqlite"));
                    v.extend(expand_wildcard_subdirs(&ff, "webappsstore.sqlite"));
                    v.extend(expand_wildcard_subdirs(&ff, "storage/default"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "browser_history_sessions",
            name: "Browser History & Session Tabs",
            category: "Browsers",
            description: "Opt-in: Clears browsing history, visited links, and open session tabs across browsers (bookmarks preserved)",
            default_selected: false,
            requires_admin: false,
            is_special: true,
            respects_age_filter: false,
            process_names: &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                for ud in collect_all_chromium_user_data() {
                    v.extend(collect_chromium_subpaths(
                        &ud,
                        &["History", "History-journal", "Visited Links", "Top Sites", "Sessions"],
                    ));
                }
                if let Ok(appdata) = std::env::var("APPDATA") {
                    let ff = PathBuf::from(appdata).join("Mozilla").join("Firefox").join("Profiles");
                    v.extend(expand_wildcard_subdirs(&ff, "formhistory.sqlite"));
                    v.extend(expand_wildcard_subdirs(&ff, "sessionstore-backups"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },

        // ================= APPS & GAMING =================
        CleanerRule {
            id: "app_discord_cache",
            name: "Discord Media & Web Cache",
            category: "Applications",
            description: "Discord web cache, code cache, and GPU cache (keeps login & settings)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["discord.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(roaming) = std::env::var("APPDATA") {
                    let disc = PathBuf::from(roaming).join("discord");
                    v.push(disc.join("Cache"));
                    v.push(disc.join("Code Cache"));
                    v.push(disc.join("GPUCache"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_discord_pkgs",
            name: "Discord Old Setup Packages",
            category: "Applications",
            description: "Leftover Discord installer archives (*.nupkg) kept after updates",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["discord.exe"],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    vec![PathBuf::from(local).join("Discord").join("packages")]
                } else {
                    vec![]
                }
            },
            file_filter: Some(&["nupkg"]),
        },
        CleanerRule {
            id: "app_steam_cache",
            name: "Steam Client Web Cache",
            category: "Applications",
            description: "Embedded browser cache from the Steam client (htmlcache)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["steam.exe"],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    vec![PathBuf::from(local).join("Steam").join("htmlcache")]
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_epic_cache",
            name: "Epic Games Launcher Cache",
            category: "Applications",
            description: "Web cache and logs from the Epic Games Launcher",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["epicgameslauncher.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let saved = PathBuf::from(local).join("EpicGamesLauncher").join("Saved");
                    if saved.is_dir() {
                        if let Ok(entries) = fs::read_dir(&saved) {
                            for entry in entries.flatten() {
                                let name = entry.file_name().to_string_lossy().to_lowercase();
                                if name.starts_with("webcache") {
                                    v.push(entry.path());
                                }
                            }
                        }
                        v.push(saved.join("Logs"));
                    }
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_spotify",
            name: "Spotify Streaming Cache",
            category: "Applications",
            description: "Locally cached streaming data from Spotify desktop",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["spotify.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let sp = PathBuf::from(local).join("Spotify");
                    v.push(sp.join("Storage"));
                    v.push(sp.join("Data"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_gpu_shaders",
            name: "DirectX, NVIDIA & AMD Shader Caches",
            category: "Applications",
            description: "Precompiled graphics shaders (D3DSCache, NVIDIA DXCache/GLCache, AMD DxCache)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let base = PathBuf::from(&local);
                    v.push(base.join("D3DSCache"));
                    v.push(base.join("NVIDIA").join("DXCache"));
                    v.push(base.join("NVIDIA").join("GLCache"));
                    v.push(base.join("NVIDIA Corporation").join("NV_Cache"));
                    v.push(base.join("AMD").join("DxCache"));
                    v.push(base.join("AMD").join("GLCache"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_updater_caches",
            name: "App Updater & Installer Leftovers",
            category: "Applications",
            description: "Pending update installers (*-updater), SquirrelTemp, and Downloaded Installations",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || deduplicate_paths(collect_updater_caches()),
            file_filter: None,
        },

        // ================= DEVELOPER TOOLS =================
        CleanerRule {
            id: "dev_npm_cache",
            name: "npm, Yarn & Bun Caches",
            category: "Development",
            description: "JavaScript package manager tarballs and download caches",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(roaming) = std::env::var("APPDATA") {
                    v.push(PathBuf::from(&roaming).join("npm-cache"));
                }
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    v.push(PathBuf::from(&local).join("npm-cache"));
                    v.push(PathBuf::from(&local).join("Yarn").join("Cache"));
                }
                if let Ok(home) = std::env::var("USERPROFILE") {
                    v.push(PathBuf::from(&home).join(".bun").join("install").join("cache"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "dev_pip_cache",
            name: "Python pip Cache",
            category: "Development",
            description: "Cached Python wheel packages and HTTP downloads",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    vec![PathBuf::from(local).join("pip").join("cache")]
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "dev_nuget_cache",
            name: "NuGet HTTP & Temp Cache",
            category: "Development",
            description: ".NET NuGet v3 HTTP response cache",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    vec![PathBuf::from(local).join("NuGet").join("v3-cache")]
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "dev_vscode_cache",
            name: "VS Code Editor Cache",
            category: "Development",
            description: "Cached Electron data, logs, and extension caches in VS Code",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["code.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(roaming) = std::env::var("APPDATA") {
                    let code = PathBuf::from(roaming).join("Code");
                    v.push(code.join("Cache"));
                    v.push(code.join("CachedData"));
                    v.push(code.join("CachedExtensions"));
                    v.push(code.join("CachedExtensionVSIXs"));
                    v.push(code.join("logs"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_comm_caches",
            name: "Teams, Slack & Zoom Caches",
            category: "Applications",
            description: "Web, GPU, and media caches for Microsoft Teams, Slack, and Zoom",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["slack.exe", "zoom.exe", "ms-teams.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(roaming) = std::env::var("APPDATA") {
                    let r = PathBuf::from(&roaming);
                    for sub in ["Cache", "Code Cache", "GPUCache"] {
                        v.push(r.join("Slack").join(sub));
                        v.push(r.join("Microsoft").join("Teams").join(sub));
                    }
                    v.push(r.join("Zoom").join("data"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_telegram_cache",
            name: "Telegram Desktop Media Cache",
            category: "Applications",
            description: "Cached media previews from Telegram Desktop (keeps chats & login)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["telegram.exe"],
            path_resolver: || {
                if let Ok(roaming) = std::env::var("APPDATA") {
                    vec![PathBuf::from(roaming)
                        .join("Telegram Desktop")
                        .join("tdata")
                        .join("user_data")
                        .join("cache")]
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_media_tools",
            name: "VLC & OBS Studio Caches",
            category: "Applications",
            description: "VLC artwork cache and OBS Studio session logs",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["vlc.exe", "obs64.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(roaming) = std::env::var("APPDATA") {
                    let r = PathBuf::from(roaming);
                    v.push(r.join("vlc").join("art"));
                    v.push(r.join("obs-studio").join("logs"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "app_other_launchers",
            name: "Battle.net, EA, Ubisoft & Riot Caches",
            category: "Applications",
            description: "Launcher web caches and logs (keeps installed games & saves)",
            default_selected: true,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &["battle.net.exe", "riotclientservices.exe"],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let l = PathBuf::from(&local);
                    v.push(l.join("Battle.net").join("Cache"));
                    v.push(l.join("Electronic Arts").join("EA Desktop").join("Logs"));
                    v.push(l.join("Ubisoft Game Launcher").join("cache"));
                    v.push(l.join("Riot Games").join("Riot Client").join("Data").join("Cache"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
        CleanerRule {
            id: "dev_cargo_cache",
            name: "Rust Cargo Registry Cache",
            category: "Development",
            description: "Downloaded .crate archives in %USERPROFILE%\\.cargo\\registry\\cache",
            default_selected: false,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                if let Ok(home) = std::env::var("USERPROFILE") {
                    vec![PathBuf::from(home)
                        .join(".cargo")
                        .join("registry")
                        .join("cache")]
                } else {
                    vec![]
                }
            },
            file_filter: None,
        },
        CleanerRule {
            id: "dev_lang_caches",
            name: "Go, Gradle & Python uv Caches",
            category: "Development",
            description: "Build and package caches for Go, Gradle, and uv",
            default_selected: false,
            requires_admin: false,
            is_special: false,
            respects_age_filter: false,
            process_names: &[],
            path_resolver: || {
                let mut v = Vec::new();
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let l = PathBuf::from(&local);
                    v.push(l.join("go-build"));
                    v.push(l.join("uv").join("cache"));
                }
                if let Ok(home) = std::env::var("USERPROFILE") {
                    v.push(PathBuf::from(home).join(".gradle").join("caches"));
                }
                deduplicate_paths(v)
            },
            file_filter: None,
        },
    ]
}

fn is_older_than_hours(meta: &fs::Metadata, min_age_hours: u64) -> bool {
    if min_age_hours == 0 {
        return true;
    }
    let Ok(modified) = meta.modified() else {
        return true;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    elapsed >= Duration::from_secs(min_age_hours * 3600)
}

fn matches_extension_filter(path: &Path, filter: Option<&[&str]>) -> bool {
    let Some(exts) = filter else {
        return true;
    };
    path.extension()
        .and_then(|s| s.to_str())
        .map(|ext| exts.iter().any(|&e| e.eq_ignore_ascii_case(ext)))
        .unwrap_or(false)
}

pub fn scan_path_filtered(
    path: &Path,
    filter: Option<&[&str]>,
    min_age_hours: u64,
    excluded_paths: &[String],
    cancel: &AtomicBool,
) -> (u64, u64) {
    if !path.exists() || is_path_excluded(path, excluded_paths) || cancel.load(Ordering::Relaxed) {
        return (0, 0);
    }

    if path.is_file() {
        if !matches_extension_filter(path, filter) {
            return (0, 0);
        }
        if let Ok(meta) = path.metadata() {
            if is_older_than_hours(&meta, min_age_hours) {
                return (1, meta.len());
            }
        }
        return (0, 0);
    }

    let mut count = 0u64;
    let mut total_bytes = 0u64;

    for entry in WalkDir::new(path).min_depth(1).into_iter().filter_map(|e| e.ok()) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let p = entry.path();
        if is_path_excluded(p, excluded_paths) {
            continue;
        }
        if entry.file_type().is_file() {
            if !matches_extension_filter(p, filter) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if is_older_than_hours(&meta, min_age_hours) {
                    count += 1;
                    total_bytes += meta.len();
                }
            }
        }
    }

    (count, total_bytes)
}

pub fn clean_path_filtered(
    path: &Path,
    filter: Option<&[&str]>,
    min_age_hours: u64,
    excluded_paths: &[String],
    cancel: &AtomicBool,
) -> (u64, u64, u64) {
    if !path.exists() || is_path_excluded(path, excluded_paths) || cancel.load(Ordering::Relaxed) {
        return (0, 0, 0);
    }

    if path.is_file() {
        if !matches_extension_filter(path, filter) {
            return (0, 0, 0);
        }
        let Ok(meta) = path.metadata() else {
            return (0, 0, 0);
        };
        if !is_older_than_hours(&meta, min_age_hours) {
            return (0, 0, 0);
        }
        let size = meta.len();
        return if fs::remove_file(path).is_ok() {
            (1, 0, size)
        } else {
            (0, 1, 0)
        };
    }

    let mut removed = 0u64;
    let mut skipped = 0u64;
    let mut freed_bytes = 0u64;

    for entry in WalkDir::new(path)
        .min_depth(1)
        .contents_first(true)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let p = entry.path();
        if is_path_excluded(p, excluded_paths) {
            continue;
        }
        if entry.file_type().is_file() {
            if !matches_extension_filter(p, filter) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !is_older_than_hours(&meta, min_age_hours) {
                continue;
            }
            let file_size = meta.len();
            if fs::remove_file(p).is_ok() {
                removed += 1;
                freed_bytes += file_size;
            } else {
                skipped += 1;
            }
        } else if entry.file_type().is_dir() && filter.is_none() && min_age_hours == 0 {
            let _ = fs::remove_dir(p);
        } else if entry.file_type().is_dir() && filter.is_none() {
            // Only removes directory if completely empty
            let _ = fs::remove_dir(p);
        }
    }

    (removed, skipped, freed_bytes)
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;

    pub const CREATE_NO_WINDOW: u32 = 0x08000000;

    #[repr(C)]
    struct SHQUERYRBINFO {
        cb_size: u32,
        i64_size: i64,
        i64_num_items: i64,
    }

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
    struct SHFILEOPSTRUCTW {
        hwnd: *mut core::ffi::c_void,
        w_func: u32,
        p_from: *const u16,
        p_to: *const u16,
        f_flags: u16,
        f_any_operations_aborted: i32,
        h_name_mappings: *mut core::ffi::c_void,
        lpsz_progress_title: *const u16,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHQueryRecycleBinW(pszRootPath: *const u16, pSHQueryRBInfo: *mut SHQUERYRBINFO) -> i32;
        fn SHEmptyRecycleBinW(
            hwnd: *mut core::ffi::c_void,
            pszRootPath: *const u16,
            dwFlags: u32,
        ) -> i32;
        fn IsUserAnAdmin() -> i32;
        fn ShellExecuteW(
            hwnd: *mut core::ffi::c_void,
            lpOperation: *const u16,
            lpFile: *const u16,
            lpParameters: *const u16,
            lpDirectory: *const u16,
            nShowCmd: i32,
        ) -> isize;
        fn SHFileOperationW(lpFileOp: *mut SHFILEOPSTRUCTW) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> *mut core::ffi::c_void;
        fn Process32FirstW(hSnapshot: *mut core::ffi::c_void, lppe: *mut PROCESSENTRY32W) -> i32;
        fn Process32NextW(hSnapshot: *mut core::ffi::c_void, lppe: *mut PROCESSENTRY32W) -> i32;
        fn CloseHandle(hObject: *mut core::ffi::c_void) -> i32;
    }

    const SHERB_NOCONFIRMATION: u32 = 0x00000001;
    const SHERB_NOPROGRESSUI: u32 = 0x00000002;
    const SHERB_NOSOUND: u32 = 0x00000004;
    const TH32CS_SNAPPROCESS: u32 = 0x00000002;
    const INVALID_HANDLE_VALUE: isize = -1;
    const FO_DELETE: u32 = 3;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    use crate::win_util::to_wide;

    pub fn query_recycle_bin() -> (u64, u64) {
        let mut info = SHQUERYRBINFO {
            cb_size: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            i64_size: 0,
            i64_num_items: 0,
        };
        let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
        if hr == 0 {
            (
                info.i64_num_items.max(0) as u64,
                info.i64_size.max(0) as u64,
            )
        } else {
            (0, 0)
        }
    }

    pub fn empty_recycle_bin() -> (u64, u64, u64) {
        let (items, size) = query_recycle_bin();
        if items == 0 && size == 0 {
            return (0, 0, 0);
        }
        let hr = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        if hr == 0 {
            (items, 0, size)
        } else {
            (0, items.max(1), 0)
        }
    }

    pub fn is_admin() -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    pub fn relaunch_as_admin() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("Cannot locate executable: {}", e))?;
        let op = to_wide("runas");
        let file = to_wide(&exe.to_string_lossy());
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if res > 32 {
            Ok(())
        } else {
            Err("UAC elevation was cancelled or failed.".to_string())
        }
    }

    pub fn running_process_names() -> Vec<String> {
        let mut names = Vec::new();
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap as isize == INVALID_HANDLE_VALUE || snap.is_null() {
            return names;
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
            let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]).to_lowercase();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
            ok = unsafe { Process32NextW(snap, &mut entry) };
        }

        unsafe {
            CloseHandle(snap);
        }
        names
    }

    pub fn close_process(exe_name: &str) -> Result<(), String> {
        let output = std::process::Command::new("taskkill")
            .args(["/IM", exe_name, "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to invoke taskkill: {}", e))?;

        if output.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("Could not terminate {}", exe_name)
            } else {
                err
            })
        }
    }

    pub fn move_file_to_recycle_bin(path: &str) -> Result<(), String> {
        let mut wide: Vec<u16> = OsStr::new(path).encode_wide().collect();
        wide.push(0);
        wide.push(0); // double null-terminated

        let mut op = SHFILEOPSTRUCTW {
            hwnd: std::ptr::null_mut(),
            w_func: FO_DELETE,
            p_from: wide.as_ptr(),
            p_to: std::ptr::null(),
            f_flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI,
            f_any_operations_aborted: 0,
            h_name_mappings: std::ptr::null_mut(),
            lpsz_progress_title: std::ptr::null(),
        };

        let rc = unsafe { SHFileOperationW(&mut op) };
        if rc == 0 && op.f_any_operations_aborted == 0 {
            Ok(())
        } else {
            Err(format!("Shell recycle failed (code {})", rc))
        }
    }

    pub fn run_dism() -> Result<String, String> {
        let output = std::process::Command::new("Dism.exe")
            .args(["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to run DISM: {}", e))?;

        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        if output.status.success() {
            Ok(if stdout.is_empty() {
                "Windows Component Store cleanup completed successfully.".to_string()
            } else {
                stdout
            })
        } else {
            Err(if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                "DISM failed. Ensure OxideClean is running as Administrator.".to_string()
            })
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win32 {
    pub fn query_recycle_bin() -> (u64, u64) {
        (0, 0)
    }
    pub fn empty_recycle_bin() -> (u64, u64, u64) {
        (0, 0, 0)
    }
    pub fn is_admin() -> bool {
        false
    }
    pub fn relaunch_as_admin() -> Result<(), String> {
        Err("Elevation is only supported on Windows.".to_string())
    }
    pub fn running_process_names() -> Vec<String> {
        vec![]
    }
    pub fn close_process(_exe_name: &str) -> Result<(), String> {
        Err("Process termination is only supported on Windows.".to_string())
    }
    pub fn move_file_to_recycle_bin(path: &str) -> Result<(), String> {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
    pub fn run_dism() -> Result<String, String> {
        Err("DISM is only supported on Windows.".to_string())
    }
}

const WATCHED_PROCESSES: &[&str] = &[
    "firefox.exe",
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "discord.exe",
    "steam.exe",
    "spotify.exe",
    "epicgameslauncher.exe",
    "code.exe",
    "slack.exe",
    "zoom.exe",
    "ms-teams.exe",
    "telegram.exe",
    "vlc.exe",
    "obs64.exe",
    "battle.net.exe",
    "riotclientservices.exe",
];

pub fn get_system_status() -> SystemStatus {
    let running = win32::running_process_names();
    let running_apps = WATCHED_PROCESSES
        .iter()
        .filter(|&&w| running.iter().any(|r| r == w))
        .map(|s| s.to_string())
        .collect();

    SystemStatus {
        is_admin: win32::is_admin(),
        os_arch: std::env::consts::ARCH.to_string(),
        computer_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_string()),
        running_apps,
    }
}

pub fn relaunch_as_admin() -> Result<(), String> {
    win32::relaunch_as_admin()
}

pub fn close_supported_process(exe_name: &str) -> Result<(), String> {
    let lower = exe_name.trim().to_lowercase();
    if !WATCHED_PROCESSES.contains(&lower.as_str()) {
        return Err(format!("Unsupported process target: {}", exe_name));
    }
    win32::close_process(&lower)
}

pub fn run_dism_cleanup() -> Result<String, String> {
    win32::run_dism()
}

pub fn scan_all_rules_with_progress<F>(
    settings: &AppSettings,
    cancel: &AtomicBool,
    on_progress: F,
) -> Vec<ScanResultItem>
where
    F: Fn(ScanProgressPayload) + Sync,
{
    let rules = get_rules();
    let total = rules.len() + 1;
    let completed = AtomicUsize::new(0);
    let running_procs = win32::running_process_names();

    let mut results: Vec<ScanResultItem> = std::thread::scope(|s| {
        let handles: Vec<_> = rules
            .iter()
            .map(|rule| {
                let proc_ref = &running_procs;
                let prog_ref = &on_progress;
                let done_ref = &completed;
                s.spawn(move || {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    let paths = (rule.path_resolver)();
                    let mut file_count = 0u64;
                    let mut total_bytes = 0u64;
                    let mut existing_paths = Vec::new();
                    let min_age = if rule.respects_age_filter {
                        settings.temp_min_age_hours
                    } else {
                        0
                    };

                    for p in paths {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        if p.exists() && !is_path_excluded(&p, &settings.excluded_paths) {
                            existing_paths.push(p.to_string_lossy().to_string());
                            let (c, b) = scan_path_filtered(
                                &p,
                                rule.file_filter,
                                min_age,
                                &settings.excluded_paths,
                                cancel,
                            );
                            file_count += c;
                            total_bytes += b;
                        }
                    }

                    let active_proc = rule
                        .process_names
                        .iter()
                        .find(|&&pn| proc_ref.iter().any(|r| r == pn))
                        .map(|s| s.to_string());

                    let done_now = done_ref.fetch_add(1, Ordering::Relaxed) + 1;
                    prog_ref(ScanProgressPayload {
                        completed: done_now,
                        total,
                        current_item: rule.name.to_string(),
                    });

                    Some(ScanResultItem {
                        id: rule.id.to_string(),
                        name: rule.name.to_string(),
                        category: rule.category.to_string(),
                        description: rule.description.to_string(),
                        paths: existing_paths,
                        file_count,
                        total_bytes,
                        formatted_size: format_bytes(total_bytes),
                        default_selected: rule.default_selected,
                        requires_admin: rule.requires_admin,
                        is_special: rule.is_special,
                        respects_age_filter: rule.respects_age_filter,
                        running_process: active_proc,
                    })
                })
            })
            .collect();

        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });

    if !cancel.load(Ordering::Relaxed) {
        let (rb_count, rb_bytes) = win32::query_recycle_bin();
        let done_now = completed.fetch_add(1, Ordering::Relaxed) + 1;
        on_progress(ScanProgressPayload {
            completed: done_now,
            total,
            current_item: "Windows Recycle Bin".to_string(),
        });

        results.insert(
            0,
            ScanResultItem {
                id: "sys_recycle_bin".to_string(),
                name: "Windows Recycle Bin".to_string(),
                category: "System".to_string(),
                description: "Deleted files across all local drives awaiting permanent removal"
                    .to_string(),
                paths: vec!["All Local Drives ($Recycle.Bin)".to_string()],
                file_count: rb_count,
                total_bytes: rb_bytes,
                formatted_size: format_bytes(rb_bytes),
                default_selected: false,
                requires_admin: false,
                is_special: true,
                respects_age_filter: false,
                running_process: None,
            },
        );
    }

    results
}

pub fn clean_selected_rules_with_progress<F>(
    selected_ids: &[String],
    settings: &AppSettings,
    cancel: &AtomicBool,
    on_progress: F,
) -> CleanResult
where
    F: Fn(CleanProgressPayload),
{
    let rules = get_rules();
    let mut files_removed = 0u64;
    let mut files_skipped = 0u64;
    let mut bytes_freed = 0u64;
    let mut cleaned_items = Vec::new();
    let mut skipped_items = Vec::new();

    let total = selected_ids.len().max(1);
    let mut completed = 0usize;

    if selected_ids.iter().any(|id| id == "sys_recycle_bin") && !cancel.load(Ordering::Relaxed) {
        let (rem, skip, freed) = win32::empty_recycle_bin();
        files_removed += rem;
        files_skipped += skip;
        bytes_freed += freed;
        if rem > 0 {
            cleaned_items.push("Windows Recycle Bin".to_string());
        } else if skip > 0 {
            skipped_items.push("Windows Recycle Bin".to_string());
        }
        completed += 1;
        on_progress(CleanProgressPayload {
            completed,
            total,
            current_item: "Windows Recycle Bin".to_string(),
            bytes_freed_so_far: bytes_freed,
        });
    }

    for rule in rules {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if selected_ids.iter().any(|id| id == rule.id) {
            let paths = (rule.path_resolver)();
            let min_age = if rule.respects_age_filter {
                settings.temp_min_age_hours
            } else {
                0
            };
            let mut item_removed = 0u64;
            let mut item_skipped = 0u64;
            let mut item_bytes = 0u64;

            for p in paths {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let (rem, skip, b) = clean_path_filtered(
                    &p,
                    rule.file_filter,
                    min_age,
                    &settings.excluded_paths,
                    cancel,
                );
                item_removed += rem;
                item_skipped += skip;
                item_bytes += b;
            }

            files_removed += item_removed;
            files_skipped += item_skipped;
            bytes_freed += item_bytes;

            if item_removed > 0 {
                cleaned_items.push(rule.name.to_string());
            }
            if item_skipped > 0 {
                skipped_items.push(rule.name.to_string());
            }

            completed += 1;
            on_progress(CleanProgressPayload {
                completed,
                total,
                current_item: rule.name.to_string(),
                bytes_freed_so_far: bytes_freed,
            });
        }
    }

    CleanResult {
        files_removed,
        files_skipped,
        bytes_freed,
        formatted_freed: format_bytes(bytes_freed),
        cleaned_items,
        skipped_items,
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

pub fn recycle_path(path: &str) -> Result<(), String> {
    win32::move_file_to_recycle_bin(path)
}

pub fn should_skip_large_scan_dir(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "windows"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "$recycle.bin"
            | "system volume information"
            | "winsxs"
            | "recovery"
            | "node_modules"
            | ".git"
    )
}

pub fn scan_large_files_with_progress<F>(
    root_path: &str,
    min_size_mb: u64,
    excluded_paths: &[String],
    cancel: &AtomicBool,
    on_progress: F,
) -> LargeFileScanResult
where
    F: Fn(LargeFileProgressPayload),
{
    let root = PathBuf::from(root_path);
    let min_bytes = min_size_mb.max(1) * 1024 * 1024;
    let mut matches: Vec<LargeFileEntry> = Vec::new();
    let mut scanned_files = 0u64;
    let mut scanned_dirs = 0u64;

    if root.exists() {
        let excluded_clone = excluded_paths.to_vec();
        let walker = jwalk::WalkDir::new(&root)
            .skip_hidden(false)
            .process_read_dir(move |_depth, _path, _state, children| {
                children.retain(|res| {
                    let Ok(e) = res else { return false };
                    let p = e.path();
                    if is_path_excluded(&p, &excluded_clone) {
                        return false;
                    }
                    if e.file_type().is_dir() && should_skip_large_scan_dir(&p) {
                        return false;
                    }
                    true
                });
            });

        for entry in walker.into_iter().filter_map(|e| e.ok()) {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if entry.file_type().is_dir() {
                scanned_dirs += 1;
                if scanned_dirs % 150 == 0 {
                    on_progress(LargeFileProgressPayload {
                        scanned_dirs,
                        scanned_files,
                        matches_found: matches.len(),
                        current_path: entry.path().to_string_lossy().to_string(),
                    });
                }
                continue;
            }

            if entry.file_type().is_file() {
                scanned_files += 1;
                if let Ok(meta) = entry.metadata() {
                    let len = meta.len();
                    if len >= min_bytes {
                        let p = entry.path();
                        let name = p
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let directory = p
                            .parent()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let extension = p
                            .extension()
                            .map(|s| s.to_string_lossy().to_uppercase())
                            .unwrap_or_else(|| "FILE".to_string());
                        let modified_unix = meta
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);

                        matches.push(LargeFileEntry {
                            path: p.to_string_lossy().to_string(),
                            name,
                            directory,
                            extension,
                            size_bytes: len,
                            formatted_size: format_bytes(len),
                            modified_unix,
                        });
                    }
                }
            }
        }
    }

    matches.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    if matches.len() > 250 {
        matches.truncate(250);
    }

    let total_matched_bytes: u64 = matches.iter().map(|f| f.size_bytes).sum();

    LargeFileScanResult {
        files: matches,
        scanned_files,
        total_matched_bytes,
        formatted_total: format_bytes(total_matched_bytes),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

pub fn delete_large_files(paths: &[String], permanent: bool) -> CleanResult {
    let mut files_removed = 0u64;
    let mut files_skipped = 0u64;
    let mut bytes_freed = 0u64;
    let mut cleaned_items = Vec::new();
    let mut skipped_items = Vec::new();

    for path_str in paths {
        let p = Path::new(path_str);
        if !p.is_file() {
            files_skipped += 1;
            skipped_items.push(path_str.clone());
            continue;
        }
        let size = p.metadata().map(|m| m.len()).unwrap_or(0);
        let result = if permanent {
            fs::remove_file(p).map_err(|e| e.to_string())
        } else {
            win32::move_file_to_recycle_bin(path_str)
        };

        if result.is_ok() {
            files_removed += 1;
            bytes_freed += size;
            cleaned_items.push(
                p.file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| path_str.clone()),
            );
        } else {
            files_skipped += 1;
            skipped_items.push(path_str.clone());
        }
    }

    CleanResult {
        files_removed,
        files_skipped,
        bytes_freed,
        formatted_freed: format_bytes(bytes_freed),
        cleaned_items,
        skipped_items,
        cancelled: false,
    }
}

pub fn get_all_drives_info() -> Vec<DriveInfo> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "kernel32")]
        extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
            fn GetDiskFreeSpaceExW(
                lpDirectoryName: *const u16,
                lpFreeBytesAvailableToCaller: *mut u64,
                lpTotalNumberOfBytes: *mut u64,
                lpTotalNumberOfFreeBytes: *mut u64,
            ) -> i32;
        }

        const DRIVE_FIXED: u32 = 3;
        let sys_drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".into())
            .to_uppercase();

        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();

        for i in 0..26u8 {
            if (mask & (1 << i)) != 0 {
                let letter = (b'A' + i) as char;
                let root = format!("{}:\\", letter);
                let wide: Vec<u16> = OsStr::new(&root)
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();

                if unsafe { GetDriveTypeW(wide.as_ptr()) } == DRIVE_FIXED {
                    let mut free_avail: u64 = 0;
                    let mut total: u64 = 0;
                    let mut total_free: u64 = 0;

                    let ok = unsafe {
                        GetDiskFreeSpaceExW(
                            wide.as_ptr(),
                            &mut free_avail,
                            &mut total,
                            &mut total_free,
                        )
                    };

                    if ok != 0 && total > 0 {
                        let percent_free = (total_free as f64 / total as f64) * 100.0;
                        let is_system = root.to_uppercase().starts_with(&sys_drive);
                        drives.push(DriveInfo {
                            drive: root,
                            total_bytes: total,
                            free_bytes: total_free,
                            total_formatted: format_bytes(total),
                            free_formatted: format_bytes(total_free),
                            percent_free: (percent_free * 10.0).round() / 10.0,
                            is_system,
                        });
                    }
                }
            }
        }

        if !drives.is_empty() {
            return drives;
        }
    }

    vec![DriveInfo {
        drive: "C:\\".to_string(),
        total_bytes: 160_000_000_000,
        free_bytes: 85_000_000_000,
        total_formatted: "149.01 GB".to_string(),
        free_formatted: "79.16 GB".to_string(),
        percent_free: 53.1,
        is_system: true,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_test_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("oxide_clean_test_{}_{}", name, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(1024 * 1024 * 5), "5.00 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024 * 2), "2.00 GB");
    }

    #[test]
    fn test_deduplicate_paths() {
        let paths = vec![
            PathBuf::from("C:\\Users\\Test\\Cache"),
            PathBuf::from("c:\\users\\test\\cache"),
            PathBuf::from("C:\\Users\\Test\\Other"),
        ];
        let deduped = deduplicate_paths(paths);
        assert_eq!(deduped.len(), 2);
    }

    #[test]
    fn test_path_exclusions() {
        let exclusions = vec!["C:\\Users\\Test\\AppData\\Local\\Temp\\KeepMe".to_string()];
        assert!(is_path_excluded(
            Path::new("C:\\Users\\Test\\AppData\\Local\\Temp\\KeepMe\\file.tmp"),
            &exclusions
        ));
        assert!(!is_path_excluded(
            Path::new("C:\\Users\\Test\\AppData\\Local\\Temp\\Other\\file.tmp"),
            &exclusions
        ));
    }

    #[test]
    fn test_scan_and_clean_with_filter_and_age() {
        let dir = make_temp_test_dir("filter");
        let db_file = dir.join("thumbcache_256.db");
        let keep_file = dir.join("important.txt");
        fs::write(&db_file, vec![0u8; 2048]).unwrap();
        fs::write(&keep_file, vec![1u8; 1024]).unwrap();

        let cancel = AtomicBool::new(false);

        // Freshly created file should be skipped if min_age_hours = 24
        let (age_count, _) = scan_path_filtered(&dir, Some(&["db"]), 24, &[], &cancel);
        assert_eq!(age_count, 0);

        // min_age_hours = 0 picks it up and cleans only .db
        let (count, bytes) = scan_path_filtered(&dir, Some(&["db"]), 0, &[], &cancel);
        assert_eq!(count, 1);
        assert_eq!(bytes, 2048);

        let (removed, skipped, freed) =
            clean_path_filtered(&dir, Some(&["db"]), 0, &[], &cancel);
        assert_eq!(removed, 1);
        assert_eq!(skipped, 0);
        assert_eq!(freed, 2048);
        assert!(!db_file.exists());
        assert!(keep_file.exists());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_large_file_scanner() {
        let dir = make_temp_test_dir("large");
        let big = dir.join("big.bin");
        let small = dir.join("small.txt");
        fs::write(&big, vec![0u8; 2 * 1024 * 1024]).unwrap();
        fs::write(&small, vec![1u8; 1024]).unwrap();

        let cancel = AtomicBool::new(false);
        let res = scan_large_files_with_progress(
            &dir.to_string_lossy(),
            1,
            &[],
            &cancel,
            |_| {},
        );
        assert_eq!(res.files.len(), 1);
        assert_eq!(res.files[0].name, "big.bin");

        fs::remove_dir_all(&dir).unwrap();
    }
}
