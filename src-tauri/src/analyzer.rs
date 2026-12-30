use crate::cleaner::{
    format_bytes, get_all_drives_info, is_path_excluded, recycle_path,
    should_skip_large_scan_dir, CleanResult,
};
use crate::config::{save_drive_snapshot, DriveSnapshot, SnapshotEntry};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAppEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub description: String,
    pub icon_data_url: Option<String>,
    pub uninstall_string: String,
    pub install_location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUninstallResult {
    pub app_name: String,
    pub uninstalled: bool,
    pub message: String,
    pub files_removed: u64,
    pub bytes_freed: u64,
    pub formatted_freed: String,
    pub registry_keys_removed: usize,
    pub removed_paths: Vec<String>,
    pub removed_registry_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeftoverRegistryKey {
    pub hive: String,
    pub subkey: String,
    pub full_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppDeepSweepResult {
    pub app_name: String,
    pub leftover_folders: Vec<OrphanedAppFolder>,
    pub leftover_registry_keys: Vec<LeftoverRegistryKey>,
    pub total_bytes: u64,
    pub formatted_total: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderSizeEntry {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub file_count: u64,
    pub percent_of_parent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderSizeResult {
    pub root_path: String,
    pub entries: Vec<FolderSizeEntry>,
    pub total_bytes: u64,
    pub formatted_total: String,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateFileItem {
    pub path: String,
    pub name: String,
    pub directory: String,
    pub modified_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash_key: String,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub wasted_bytes: u64,
    pub formatted_wasted: String,
    pub files: Vec<DuplicateFileItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateScanResult {
    pub groups: Vec<DuplicateGroup>,
    pub total_wasted_bytes: u64,
    pub formatted_wasted: String,
    pub scanned_files: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaleDownloadItem {
    pub path: String,
    pub name: String,
    pub extension: String,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub age_days: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrphanedAppFolder {
    pub path: String,
    pub name: String,
    pub location: String,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub file_count: u64,
    pub last_modified_unix: u64,
    pub confidence: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeftoversScanResult {
    pub installed_apps_count: usize,
    pub orphaned_folders: Vec<OrphanedAppFolder>,
    pub stale_downloads: Vec<StaleDownloadItem>,
    #[serde(default)]
    pub broken_shortcuts: Vec<OrphanedAppFolder>,
    #[serde(default)]
    pub orphaned_registry_keys: Vec<LeftoverRegistryKey>,
    pub total_orphaned_bytes: u64,
    pub formatted_orphaned: String,
    pub total_stale_bytes: u64,
    pub formatted_stale: String,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzerProgressPayload {
    pub phase: String,
    pub processed: u64,
    pub current_path: String,
}

// ================= FOLDER SPACE ANALYZER =================

pub fn scan_folder_sizes_with_progress<F>(
    root_path: &str,
    excluded_paths: &[String],
    cancel: &AtomicBool,
    on_progress: F,
) -> FolderSizeResult
where
    F: Fn(AnalyzerProgressPayload),
{
    let root = PathBuf::from(root_path);
    let mut entries = Vec::new();
    let mut loose_bytes = 0u64;
    let mut loose_count = 0u64;
    let mut processed = 0u64;

    if let Ok(read_dir) = fs::read_dir(&root) {
        let children: Vec<_> = read_dir.flatten().collect();
        for child in children {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let p = child.path();
            if is_path_excluded(&p, excluded_paths) {
                continue;
            }
            let name = child.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            if lower == "$recycle.bin" || lower == "system volume information" {
                continue;
            }

            if p.is_dir() {
                processed += 1;
                on_progress(AnalyzerProgressPayload {
                    phase: "Scanning folders".to_string(),
                    processed,
                    current_path: p.to_string_lossy().to_string(),
                });

                let mut dir_bytes = 0u64;
                let mut dir_files = 0u64;
                for entry in jwalk::WalkDir::new(&p)
                    .skip_hidden(false)
                    .min_depth(1)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    if entry.file_type().is_file() {
                        if let Ok(meta) = entry.metadata() {
                            dir_bytes += meta.len();
                            dir_files += 1;
                        }
                    }
                }

                entries.push(FolderSizeEntry {
                    path: p.to_string_lossy().to_string(),
                    name,
                    is_dir: true,
                    size_bytes: dir_bytes,
                    formatted_size: format_bytes(dir_bytes),
                    file_count: dir_files,
                    percent_of_parent: 0.0,
                });
            } else if p.is_file() {
                if let Ok(meta) = child.metadata() {
                    loose_bytes += meta.len();
                    loose_count += 1;
                }
            }
        }
    }

    if loose_count > 0 {
        entries.push(FolderSizeEntry {
            path: root.to_string_lossy().to_string(),
            name: "[Files in this folder]".to_string(),
            is_dir: false,
            size_bytes: loose_bytes,
            formatted_size: format_bytes(loose_bytes),
            file_count: loose_count,
            percent_of_parent: 0.0,
        });
    }

    let total_bytes: u64 = entries.iter().map(|e| e.size_bytes).sum();
    for entry in &mut entries {
        if total_bytes > 0 {
            let pct = (entry.size_bytes as f64 / total_bytes as f64) * 100.0;
            entry.percent_of_parent = (pct * 10.0).round() / 10.0;
        }
    }

    entries.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    FolderSizeResult {
        root_path: root.to_string_lossy().to_string(),
        entries,
        total_bytes,
        formatted_total: format_bytes(total_bytes),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

// ================= DUPLICATE FILE FINDER =================

fn fnv1a_hash_prefix(path: &Path, max_bytes: Option<usize>) -> Option<u64> {
    let mut file = File::open(path).ok()?;
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut buf = [0u8; 16384];
    let mut remaining = max_bytes;

    loop {
        let to_read = match remaining {
            Some(0) => break,
            Some(r) => r.min(buf.len()),
            None => buf.len(),
        };
        let n = file.read(&mut buf[..to_read]).ok()?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        if let Some(ref mut r) = remaining {
            *r -= n;
        }
    }

    Some(hash)
}

pub fn scan_duplicates_with_progress<F>(
    root_path: &str,
    min_size_kb: u64,
    excluded_paths: &[String],
    cancel: &AtomicBool,
    on_progress: F,
) -> DuplicateScanResult
where
    F: Fn(AnalyzerProgressPayload),
{
    let root = PathBuf::from(root_path);
    let min_bytes = min_size_kb.max(1) * 1024;
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned_files = 0u64;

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
            if entry.file_type().is_file() {
                scanned_files += 1;
                if scanned_files % 400 == 0 {
                    on_progress(AnalyzerProgressPayload {
                        phase: "Indexing file sizes".to_string(),
                        processed: scanned_files,
                        current_path: entry.path().to_string_lossy().to_string(),
                    });
                }
                if let Ok(meta) = entry.metadata() {
                    let len = meta.len();
                    if len >= min_bytes {
                        by_size.entry(len).or_default().push(entry.path());
                    }
                }
            }
        }
    }

    // Stage 2: Partial 16KB hash for size collisions
    let mut by_head: HashMap<(u64, u64), Vec<PathBuf>> = HashMap::new();
    let mut hashed_count = 0u64;
    for (size, paths) in by_size {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if paths.len() < 2 {
            continue;
        }
        for p in paths {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            hashed_count += 1;
            if hashed_count % 100 == 0 {
                on_progress(AnalyzerProgressPayload {
                    phase: "Comparing file headers".to_string(),
                    processed: hashed_count,
                    current_path: p.to_string_lossy().to_string(),
                });
            }
            if let Some(h) = fnv1a_hash_prefix(&p, Some(16384)) {
                by_head.entry((size, h)).or_default().push(p);
            }
        }
    }

    // Stage 3: Full-file hash for header collisions
    let mut by_full: HashMap<(u64, u64), Vec<PathBuf>> = HashMap::new();
    for ((size, _), paths) in by_head {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if paths.len() < 2 {
            continue;
        }
        for p in paths {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if let Some(full_h) = fnv1a_hash_prefix(&p, None) {
                by_full.entry((size, full_h)).or_default().push(p);
            }
        }
    }

    let mut groups = Vec::new();
    for ((size, full_h), paths) in by_full {
        if paths.len() < 2 {
            continue;
        }
        let mut items: Vec<DuplicateFileItem> = paths
            .into_iter()
            .map(|p| {
                let name = p
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let directory = p
                    .parent()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let modified_unix = p
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                DuplicateFileItem {
                    path: p.to_string_lossy().to_string(),
                    name,
                    directory,
                    modified_unix,
                }
            })
            .collect();

        items.sort_by(|a, b| a.modified_unix.cmp(&b.modified_unix));
        let wasted = size * (items.len() as u64 - 1);
        groups.push(DuplicateGroup {
            hash_key: format!("{:x}-{}", full_h, size),
            size_bytes: size,
            formatted_size: format_bytes(size),
            wasted_bytes: wasted,
            formatted_wasted: format_bytes(wasted),
            files: items,
        });
    }

    groups.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    if groups.len() > 150 {
        groups.truncate(150);
    }

    let total_wasted_bytes: u64 = groups.iter().map(|g| g.wasted_bytes).sum();

    DuplicateScanResult {
        groups,
        total_wasted_bytes,
        formatted_wasted: format_bytes(total_wasted_bytes),
        scanned_files,
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

// ================= ORPHANED APP LEFTOVERS & STALE DOWNLOADS =================

fn normalize_app_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn is_safelisted_folder(normalized_name: &str) -> bool {
    const SAFE_VENDORS_AND_SYSTEM: &[&str] = &[
        "microsoft",
        "windows",
        "windowsapps",
        "windowspowershell",
        "windowsnt",
        "windowssecurity",
        "windowsdefender",
        "windowsmasterstore",
        "windowsoobeapphost",
        "commonfiles",
        "internetexplorer",
        "msbuild",
        "referenceassemblies",
        "dotnet",
        "nvidia",
        "nvidiacorporation",
        "intel",
        "amd",
        "ati",
        "realtek",
        "lenovo",
        "dell",
        "hp",
        "hewlettpackard",
        "asus",
        "acer",
        "google",
        "mozilla",
        "temp",
        "tmp",
        "crashdumps",
        "d3dscache",
        "packages",
        "programs",
        "virtualstore",
        "history",
        "applicationdata",
        "comms",
        "backup",
        "publishers",
        "speech",
        "squirreltemp",
        "downloadedinstallations",
        "packagemanagement",
        "peerdistrepub",
        "placeholdertilelogofolder",
        "toastnotificationmanagercompat",
        "connecteddevicesplatform",
        "uninstallui",
        "vedetector",
        "wsl",
        "cache",
        "local",
        "roaming",
        "locallow",
        "oxideclean",
        "antigravity",
        "antigravityupdater",
        "cloudflare",
        "packagecache",
        "usosaved",
        "usoprivate",
        "ssh",
        "git",
        "vscode",
        "steam",
        "discord",
        "spotify",
        "cloudflarewarp",
        "battleye",
    ];
    SAFE_VENDORS_AND_SYSTEM.contains(&normalized_name)
}

#[cfg(target_os = "windows")]
fn collect_installed_app_tokens() -> (usize, Vec<String>) {
    use crate::win_util::to_wide;
    use crate::win_util::win32_reg::*;

    let mut tokens: HashSet<String> = HashSet::new();
    let mut app_count = 0usize;

    let roots = [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ];

    for (root, subkey) in roots {
        let sub_w = to_wide(subkey);
        let mut h_uninstall: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut h_uninstall) }
            != ERROR_SUCCESS
        {
            continue;
        }

        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h_uninstall,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            idx += 1;

            let mut h_app: HKEY = std::ptr::null_mut();
            if unsafe { RegOpenKeyExW(h_uninstall, name_buf.as_ptr(), 0, KEY_READ, &mut h_app) }
                == ERROR_SUCCESS
            {
                if let Some(dn) = read_reg_string(h_app, "DisplayName") {
                    app_count += 1;
                    let norm = normalize_app_token(&dn);
                    if norm.len() >= 3 {
                        tokens.insert(norm);
                    }
                    for word in dn.split_whitespace() {
                        let w = normalize_app_token(word);
                        if w.len() >= 4 {
                            tokens.insert(w);
                        }
                    }
                }
                if let Some(pub_name) = read_reg_string(h_app, "Publisher") {
                    let norm = normalize_app_token(&pub_name);
                    if norm.len() >= 3 {
                        tokens.insert(norm);
                    }
                }
                if let Some(loc) = read_reg_string(h_app, "InstallLocation") {
                    if let Some(base) = Path::new(&loc).file_name() {
                        let norm = normalize_app_token(&base.to_string_lossy());
                        if norm.len() >= 3 {
                            tokens.insert(norm);
                        }
                    }
                }
                unsafe {
                    RegCloseKey(h_app);
                }
            }
        }

        unsafe {
            RegCloseKey(h_uninstall);
        }
    }

    // Also include installed Program Files & UWP Packages folders
    for pf_var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(pf) = std::env::var(pf_var) {
            if let Ok(entries) = fs::read_dir(pf) {
                for entry in entries.flatten() {
                    if entry.path().is_dir() {
                        let norm = normalize_app_token(&entry.file_name().to_string_lossy());
                        if norm.len() >= 3 {
                            tokens.insert(norm);
                        }
                    }
                }
            }
        }
    }

    // Include HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths .exe names
    let app_paths_w = to_wide("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths");
    let mut h_app_paths: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, app_paths_w.as_ptr(), 0, KEY_READ, &mut h_app_paths) }
        == ERROR_SUCCESS
    {
        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h_app_paths,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            idx += 1;
            let exe_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let stem = exe_name.trim_end_matches(".exe").trim_end_matches(".EXE");
            let norm = normalize_app_token(stem);
            if norm.len() >= 3 {
                tokens.insert(norm);
            }
        }
        unsafe {
            RegCloseKey(h_app_paths);
        }
    }

    // Include currently running processes to avoid false positives on portable/background apps
    for proc in crate::optimizer::get_running_processes() {
        let stem = proc.name.trim_end_matches(".exe").trim_end_matches(".EXE");
        let norm = normalize_app_token(stem);
        if norm.len() >= 3 {
            tokens.insert(norm);
        }
    }

    // Include Windows Startup entries
    for entry in crate::optimizer::get_startup_apps() {
        let norm_name = normalize_app_token(&entry.name);
        if norm_name.len() >= 3 {
            tokens.insert(norm_name);
        }
        let cmd_trimmed = entry.command.trim();
        let exe_part = if let Some(rest) = cmd_trimmed.strip_prefix('"') {
            rest.split('"').next().unwrap_or("")
        } else {
            cmd_trimmed.split_whitespace().next().unwrap_or("")
        };
        if let Some(stem) = Path::new(exe_part).file_stem() {
            let norm_stem = normalize_app_token(&stem.to_string_lossy());
            if norm_stem.len() >= 3 {
                tokens.insert(norm_stem);
            }
        }
    }

    // Include Start Menu shortcut names (handles portable apps & custom launchers)
    let mut sm_roots = Vec::new();
    if let Ok(roaming) = std::env::var("APPDATA") {
        sm_roots.push(PathBuf::from(roaming).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        sm_roots.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    for sm in sm_roots {
        if sm.is_dir() {
            for entry in WalkDir::new(&sm).max_depth(3).into_iter().flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                    if let Some(stem) = p.file_stem() {
                        let norm = normalize_app_token(&stem.to_string_lossy());
                        if norm.len() >= 3 {
                            tokens.insert(norm);
                        }
                    }
                }
            }
        }
    }

    (app_count, tokens.into_iter().collect())
}

#[cfg(not(target_os = "windows"))]
fn collect_installed_app_tokens() -> (usize, Vec<String>) {
    (0, vec![])
}

pub fn folder_matches_installed(folder_name: &str, installed_tokens: &[String]) -> bool {
    let norm = normalize_app_token(folder_name);
    if norm.len() < 3 || is_safelisted_folder(&norm) {
        return true;
    }
    // Strip common "-updater" suffix when matching
    let base = norm.strip_suffix("updater").unwrap_or(&norm);
    if installed_tokens.iter().any(|tok| {
        tok == &norm || tok == base || (base.len() >= 4 && (tok.contains(base) || base.contains(tok.as_str())))
    }) {
        return true;
    }

    // Split reverse-DNS and hyphenated/underscored folder names (e.g. app.concat.editor, com.squirrel.Discord)
    const GENERIC_SEGMENTS: &[&str] = &[
        "app", "com", "org", "net", "io", "dev", "www", "editor", "client", "desktop",
        "server", "helper", "service", "updater", "update", "setup", "installer",
        "win32", "win64", "x64", "x86", "v1", "v2", "squirrel", "electron",
    ];
    for seg in folder_name.split(['.', '-', '_']) {
        let seg_norm = normalize_app_token(seg);
        if seg_norm.len() < 3 || GENERIC_SEGMENTS.contains(&seg_norm.as_str()) {
            continue;
        }
        if is_safelisted_folder(&seg_norm) {
            return true;
        }
        if installed_tokens.iter().any(|tok| {
            tok == &seg_norm
                || (seg_norm.len() >= 4 && (tok.contains(&seg_norm) || seg_norm.contains(tok.as_str())))
        }) {
            return true;
        }
    }

    false
}

fn collect_app_data_roots() -> Vec<(&'static str, PathBuf)> {
    let mut roots = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let l = PathBuf::from(&local);
        roots.push(("AppData\\Local", l.clone()));
        if let Some(parent) = l.parent() {
            let low = parent.join("LocalLow");
            if low.is_dir() {
                roots.push(("AppData\\LocalLow", low));
            }
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(("AppData\\Roaming", PathBuf::from(appdata)));
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        roots.push(("ProgramData", PathBuf::from(pd)));
    }
    roots
}

fn dir_size_stats(path: &Path) -> (u64, u64, u64) {
    let mut size_bytes = 0u64;
    let mut file_count = 0u64;
    let mut latest_mod = 0u64;

    for entry in jwalk::WalkDir::new(path)
        .skip_hidden(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                size_bytes += meta.len();
                file_count += 1;
                if let Ok(m) = meta.modified() {
                    if let Ok(d) = m.duration_since(SystemTime::UNIX_EPOCH) {
                        latest_mod = latest_mod.max(d.as_secs());
                    }
                }
            }
        }
    }
    (size_bytes, file_count, latest_mod)
}

pub fn scan_leftovers_and_stale_downloads(
    stale_days: u64,
    excluded_paths: &[String],
    cancel: &AtomicBool,
) -> LeftoversScanResult {
    let (installed_apps_count, installed_tokens) = collect_installed_app_tokens();
    let mut orphaned_folders = Vec::new();

    let mut scan_roots: Vec<(&str, PathBuf)> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let l = PathBuf::from(&local);
        scan_roots.push(("AppData\\Local", l.clone()));
        scan_roots.push(("AppData\\Local\\Programs", l.join("Programs")));
        if let Some(app_data) = l.parent() {
            scan_roots.push(("AppData\\LocalLow", app_data.join("LocalLow")));
        }
    }
    if let Ok(roaming) = std::env::var("APPDATA") {
        scan_roots.push(("AppData\\Roaming", PathBuf::from(roaming)));
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        scan_roots.push(("ProgramData", PathBuf::from(pd)));
    }

    for (label, root) in scan_roots {
        if cancel.load(Ordering::Relaxed) || !root.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let p = entry.path();
                if !p.is_dir() || is_path_excluded(&p, excluded_paths) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if folder_matches_installed(&name, &installed_tokens) {
                    continue;
                }

                let (size_bytes, file_count, latest_mod) = dir_size_stats(&p);
                let now_unix = SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let age_days = if latest_mod > 0 && now_unix > latest_mod {
                    (now_unix - latest_mod) / 86400
                } else {
                    0
                };

                let lower = name.to_lowercase();
                let (confidence, reason) = if file_count == 0 {
                    ("High".to_string(), "Empty directory with no matching installed app".to_string())
                } else if lower.ends_with("-updater")
                    || lower.contains("squirreltemp")
                    || lower.contains("crashdumps")
                    || lower.contains("cache")
                    || lower.contains("temp")
                {
                    ("High".to_string(), "Updater/cache/crashdump directory with no matching installed app".to_string())
                } else if age_days >= 90 {
                    (
                        "High".to_string(),
                        format!("Untouched for {} days with no matching installed app", age_days),
                    )
                } else {
                    ("Medium".to_string(), "No matching app found in Windows Uninstall registry".to_string())
                };

                orphaned_folders.push(OrphanedAppFolder {
                    path: p.to_string_lossy().to_string(),
                    name,
                    location: label.to_string(),
                    size_bytes,
                    formatted_size: format_bytes(size_bytes),
                    file_count,
                    last_modified_unix: latest_mod,
                    confidence,
                    reason,
                });
            }
        }
    }

    orphaned_folders.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    // Scan stale installers & archives in Downloads
    let mut stale_downloads = Vec::new();
    let min_age = Duration::from_secs(stale_days.max(1) * 86400);
    let installer_exts = ["exe", "msi", "msix", "iso", "zip", "7z", "rar", "cab"];

    if let Ok(home) = std::env::var("USERPROFILE") {
        let downloads = PathBuf::from(home).join("Downloads");
        if downloads.is_dir() && !is_path_excluded(&downloads, excluded_paths) {
            if let Ok(entries) = fs::read_dir(&downloads) {
                for entry in entries.flatten() {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let p = entry.path();
                    if !p.is_file() || is_path_excluded(&p, excluded_paths) {
                        continue;
                    }
                    let ext = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_lowercase())
                        .unwrap_or_default();
                    if !installer_exts.contains(&ext.as_str()) {
                        continue;
                    }
                    if let Ok(meta) = p.metadata() {
                        if let Ok(modified) = meta.modified() {
                            if let Ok(elapsed) = SystemTime::now().duration_since(modified) {
                                if elapsed >= min_age {
                                    let len = meta.len();
                                    stale_downloads.push(StaleDownloadItem {
                                        path: p.to_string_lossy().to_string(),
                                        name: entry.file_name().to_string_lossy().to_string(),
                                        extension: ext.to_uppercase(),
                                        size_bytes: len,
                                        formatted_size: format_bytes(len),
                                        age_days: elapsed.as_secs() / 86400,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    stale_downloads.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    let broken_shortcuts = if !cancel.load(Ordering::Relaxed) {
        scan_broken_shortcuts(excluded_paths, cancel)
    } else {
        Vec::new()
    };

    let orphaned_registry_keys = if !cancel.load(Ordering::Relaxed) {
        scan_orphaned_registry_keys(&installed_tokens)
    } else {
        Vec::new()
    };

    let total_orphaned_bytes: u64 = orphaned_folders.iter().map(|f| f.size_bytes).sum();
    let total_stale_bytes: u64 = stale_downloads.iter().map(|f| f.size_bytes).sum();

    LeftoversScanResult {
        installed_apps_count,
        orphaned_folders,
        stale_downloads,
        broken_shortcuts,
        orphaned_registry_keys,
        total_orphaned_bytes,
        formatted_orphaned: format_bytes(total_orphaned_bytes),
        total_stale_bytes,
        formatted_stale: format_bytes(total_stale_bytes),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

#[cfg(target_os = "windows")]
fn scan_broken_shortcuts(excluded_paths: &[String], cancel: &AtomicBool) -> Vec<OrphanedAppFolder> {
    let mut shortcut_roots: Vec<(&str, PathBuf)> = Vec::new();
    if let Ok(home) = std::env::var("USERPROFILE") {
        shortcut_roots.push(("Desktop", PathBuf::from(&home).join("Desktop")));
    }
    if let Ok(public) = std::env::var("PUBLIC") {
        shortcut_roots.push(("Public Desktop", PathBuf::from(&public).join("Desktop")));
    }
    if let Ok(roaming) = std::env::var("APPDATA") {
        shortcut_roots.push((
            "Start Menu (User)",
            PathBuf::from(&roaming).join("Microsoft\\Windows\\Start Menu\\Programs"),
        ));
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        shortcut_roots.push((
            "Start Menu (All Users)",
            PathBuf::from(&pd).join("Microsoft\\Windows\\Start Menu\\Programs"),
        ));
    }

    let mut lnk_entries: Vec<(String, PathBuf)> = Vec::new();
    for (label, root) in shortcut_roots {
        if cancel.load(Ordering::Relaxed) || !root.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&root).max_depth(3).into_iter().flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("lnk"))
                    .unwrap_or(false)
                && !is_path_excluded(p, excluded_paths)
            {
                lnk_entries.push((label.to_string(), p.to_path_buf()));
                if lnk_entries.len() >= 250 {
                    break;
                }
            }
        }
    }

    if lnk_entries.is_empty() || cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }

    // Resolve .lnk TargetPath values in a single PowerShell WScript.Shell batch
    let paths_joined: String = lnk_entries
        .iter()
        .map(|(_, p)| p.to_string_lossy().replace('\'', "''"))
        .collect::<Vec<_>>()
        .join("','");
    let ps_script = format!(
        "$sh = New-Object -ComObject WScript.Shell; @('{}') | ForEach-Object {{ try {{ $sc = $sh.CreateShortcut($_); if ($sc.TargetPath) {{ Write-Output ($_ + '|' + $sc.TargetPath) }} }} catch {{}} }}",
        paths_joined
    );

    let mut broken = Vec::new();
    if let Ok(output) = crate::win_util::run_cmd_hidden(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", &ps_script],
    ) {
        let loc_map: std::collections::HashMap<String, String> = lnk_entries
            .into_iter()
            .map(|(lbl, p)| (p.to_string_lossy().to_string(), lbl))
            .collect();

        for line in output.lines() {
            let Some((lnk_path, target)) = line.split_once('|') else {
                continue;
            };
            let target = target.trim();
            if target.len() < 3 || target.as_bytes().get(1) != Some(&b':') {
                continue;
            }
            let target_lower = target.to_lowercase();
            if target_lower.starts_with("c:\\windows\\") {
                continue;
            }
            if !Path::new(target).exists() {
                let p = Path::new(lnk_path);
                let meta = p.metadata().ok();
                let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let last_modified_unix = meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let name = p
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| lnk_path.to_string());
                let location = loc_map
                    .get(lnk_path)
                    .cloned()
                    .unwrap_or_else(|| "Shortcut".to_string());
                broken.push(OrphanedAppFolder {
                    path: lnk_path.to_string(),
                    name,
                    location,
                    size_bytes,
                    formatted_size: format_bytes(size_bytes),
                    file_count: 1,
                    last_modified_unix,
                    confidence: "High".to_string(),
                    reason: format!("Broken shortcut — target missing: {}", target),
                });
            }
        }
    }

    broken
}

#[cfg(not(target_os = "windows"))]
fn scan_broken_shortcuts(_excluded_paths: &[String], _cancel: &AtomicBool) -> Vec<OrphanedAppFolder> {
    Vec::new()
}

#[cfg(target_os = "windows")]
fn scan_orphaned_registry_keys(installed_tokens: &[String]) -> Vec<LeftoverRegistryKey> {
    use crate::win_util::to_wide;
    use crate::win_util::win32_reg::*;

    const REG_SAFE_KEYS: &[&str] = &[
        "classes", "clients", "policies", "registeredapplications", "wow6432node",
        "installedcomponents", "odbc", "khronos", "vulkan", "directx", "dotnet",
        "windows", "systemcertificates", "appdatalow", "microsoft", "google",
        "mozilla", "intel", "amd", "nvidia", "realtek", "qualcomm", "adobe",
        "oracle", "java", "javasoft", "python", "nodejs", "rustlang", "git",
        "valve", "steam", "epicgames",
    ];

    let mut keys = Vec::new();
    let roots = [
        (HKEY_CURRENT_USER, "Software", "HKCU"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE", "HKLM"),
    ];

    for (root, base_subkey, hive_label) in roots {
        let sub_w = to_wide(base_subkey);
        let mut h_root: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut h_root) } != ERROR_SUCCESS {
            continue;
        }
        let mut idx = 0u32;
        loop {
            if keys.len() >= 60 {
                break;
            }
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h_root,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            idx += 1;
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let norm = normalize_app_token(&name);
            if norm.len() < 3 || REG_SAFE_KEYS.contains(&norm.as_str()) {
                continue;
            }
            if !folder_matches_installed(&name, installed_tokens) {
                let subkey = format!("{}\\{}", base_subkey, name);
                keys.push(LeftoverRegistryKey {
                    hive: hive_label.to_string(),
                    subkey: subkey.clone(),
                    full_path: format!("{}\\{}", hive_label, subkey),
                    reason: "No matching installed app or running process".to_string(),
                });
            }
        }
        unsafe {
            RegCloseKey(h_root);
        }
    }

    keys
}

#[cfg(not(target_os = "windows"))]
fn scan_orphaned_registry_keys(_installed_tokens: &[String]) -> Vec<LeftoverRegistryKey> {
    Vec::new()
}

#[cfg(target_os = "windows")]
pub fn get_installed_apps() -> Vec<InstalledAppEntry> {
    use crate::win_util::to_wide;
    use crate::win_util::win32_reg::*;

    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    let roots = [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKLM",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKLM32",
        ),
        (
            HKEY_CURRENT_USER,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKCU",
        ),
    ];

    for (root, subkey, scope) in roots {
        let sub_w = to_wide(subkey);
        let mut h_uninstall: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut h_uninstall) }
            != ERROR_SUCCESS
        {
            continue;
        }

        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h_uninstall,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            idx += 1;
            let key_id = String::from_utf16_lossy(&name_buf[..name_len as usize]);

            let mut h_app: HKEY = std::ptr::null_mut();
            if unsafe { RegOpenKeyExW(h_uninstall, name_buf.as_ptr(), 0, KEY_READ, &mut h_app) }
                == ERROR_SUCCESS
            {
                let display_name = read_reg_string(h_app, "DisplayName");
                let uninstall = read_reg_string(h_app, "UninstallString");
                let sys_comp = read_reg_string(h_app, "SystemComponent");
                let version = read_reg_string(h_app, "DisplayVersion").unwrap_or_default();
                let publisher = read_reg_string(h_app, "Publisher").unwrap_or_default();
                let description = read_reg_string(h_app, "Comments").unwrap_or_default();
                let display_icon = read_reg_string(h_app, "DisplayIcon").unwrap_or_default();
                let install_location = read_reg_string(h_app, "InstallLocation").unwrap_or_default();

                unsafe {
                    RegCloseKey(h_app);
                }

                if sys_comp.as_deref() == Some("1") {
                    continue;
                }

                if let (Some(name), Some(uninst)) = (display_name, uninstall) {
                    let name = name.trim().to_string();
                    let uninst = uninst.trim().to_string();
                    if name.is_empty() || uninst.is_empty() {
                        continue;
                    }
                    let dedup_key = format!("{}|{}", name.to_lowercase(), version.to_lowercase());
                    if seen.insert(dedup_key) {
                        let icon_data_url = crate::win_util::extract_icon_data_url(&display_icon)
                            .or_else(|| {
                                parse_uninstall_command(&uninst).and_then(|(exe, _)| {
                                    if exe.to_ascii_lowercase().contains("msiexec") {
                                        None
                                    } else {
                                        crate::win_util::extract_icon_data_url(&exe)
                                    }
                                })
                            });

                        apps.push(InstalledAppEntry {
                            id: format!("{}:{}", scope, key_id),
                            name,
                            version,
                            publisher,
                            description,
                            icon_data_url,
                            uninstall_string: uninst,
                            install_location,
                        });
                    }
                }
            }
        }

        unsafe {
            RegCloseKey(h_uninstall);
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

#[cfg(not(target_os = "windows"))]
pub fn get_installed_apps() -> Vec<InstalledAppEntry> {
    Vec::new()
}

/// Split a Windows `UninstallString` into `(executable, args)` safely without shell metacharacter issues.
pub fn parse_uninstall_command(raw: &str) -> Option<(String, Vec<String>)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let (exe, rest) = if let Some(stripped) = s.strip_prefix('"') {
        let end = stripped.find('"')?;
        (stripped[..end].trim().to_string(), stripped[end + 1..].trim())
    } else if let Some(idx) = s.to_ascii_lowercase().find(".exe") {
        let end = idx + 4;
        (s[..end].trim().to_string(), s[end..].trim())
    } else {
        let mut parts = s.splitn(2, char::is_whitespace);
        let first = parts.next()?.trim().to_string();
        let tail = parts.next().unwrap_or("").trim();
        (first, tail)
    };

    if exe.is_empty() {
        return None;
    }

    let mut args = Vec::new();
    let mut chars = rest.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        let mut tok = String::new();
        if ch == '"' {
            chars.next();
            for c in chars.by_ref() {
                if c == '"' {
                    break;
                }
                tok.push(c);
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                tok.push(c);
                chars.next();
            }
        }
        if !tok.is_empty() {
            args.push(tok);
        }
    }

    Some((exe, args))
}

fn build_app_match_tokens(app_name: &str, publisher: &str) -> HashSet<String> {
    let mut match_tokens = HashSet::new();
    let app_norm = normalize_app_token(app_name);
    if app_norm.len() >= 3 {
        match_tokens.insert(app_norm);
    }
    for w in app_name.split_whitespace() {
        let wn = normalize_app_token(w);
        if wn.len() >= 4 {
            match_tokens.insert(wn);
        }
    }
    let pub_norm = normalize_app_token(publisher);
    if pub_norm.len() >= 4 {
        match_tokens.insert(pub_norm);
    }
    match_tokens
}

fn token_matches_name(name: &str, match_tokens: &HashSet<String>) -> bool {
    let norm = normalize_app_token(name);
    if norm.len() < 3 || is_safelisted_folder(&norm) {
        return false;
    }
    match_tokens
        .iter()
        .any(|t| norm == *t || (t.len() >= 5 && norm.contains(t)))
}

#[cfg(target_os = "windows")]
fn collect_deep_scan_roots() -> Vec<(String, PathBuf)> {
    let mut roots: Vec<(String, PathBuf)> = collect_app_data_roots()
        .into_iter()
        .map(|(l, p)| (l.to_string(), p))
        .collect();

    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let prog = PathBuf::from(&local).join("Programs");
        if prog.is_dir() {
            roots.push(("AppData\\Local\\Programs".to_string(), prog));
        }
    }
    if let Ok(user) = std::env::var("USERPROFILE") {
        let u = PathBuf::from(&user);
        roots.push(("UserProfile".to_string(), u.clone()));
        for sub in ["Documents", "Desktop", "Downloads"] {
            let p = u.join(sub);
            if p.is_dir() {
                roots.push((format!("User\\{}", sub), p));
            }
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let sm = PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs");
        if sm.is_dir() {
            roots.push(("Start Menu (User)".to_string(), sm));
        }
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        let sm = PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs");
        if sm.is_dir() {
            roots.push(("Start Menu (All Users)".to_string(), sm));
        }
    }
    for pf_var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(pf) = std::env::var(pf_var) {
            let p = PathBuf::from(pf);
            if p.is_dir() {
                roots.push((pf_var.to_string(), p));
            }
        }
    }
    if let Ok(tmp) = std::env::var("TEMP") {
        let p = PathBuf::from(tmp);
        if p.is_dir() {
            roots.push(("Temp".to_string(), p));
        }
    }
    for d in get_all_drives_info() {
        let root_p = PathBuf::from(&d.drive);
        if root_p.is_dir() {
            roots.push((format!("Drive {}", d.drive), root_p.clone()));
            let sw = root_p.join("software");
            if sw.is_dir() {
                roots.push((format!("{}software", d.drive), sw));
            }
        }
    }
    roots
}

#[cfg(not(target_os = "windows"))]
fn collect_deep_scan_roots() -> Vec<(String, PathBuf)> {
    collect_app_data_roots()
        .into_iter()
        .map(|(l, p)| (l.to_string(), p))
        .collect()
}

#[cfg(target_os = "windows")]
fn scan_app_registry_leftovers(
    app_id: &str,
    app_name: &str,
    match_tokens: &HashSet<String>,
) -> Vec<LeftoverRegistryKey> {
    use crate::win_util::to_wide;
    use crate::win_util::win32_reg::*;

    let mut found = Vec::new();
    let mut seen = HashSet::new();

    // Check if the Uninstall entry itself is still present
    if let Some((scope, key_id)) = app_id.split_once(':') {
        let (hive_root, base_sub) = match scope {
            "HKLM" => (
                HKEY_LOCAL_MACHINE,
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            ),
            "HKLM32" => (
                HKEY_LOCAL_MACHINE,
                "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            ),
            "HKCU" => (
                HKEY_CURRENT_USER,
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            ),
            _ => (std::ptr::null_mut(), ""),
        };
        if !hive_root.is_null() {
            let subkey = format!("{}\\{}", base_sub, key_id);
            let sub_w = to_wide(&subkey);
            let mut h_key: HKEY = std::ptr::null_mut();
            if unsafe { RegOpenKeyExW(hive_root, sub_w.as_ptr(), 0, KEY_READ, &mut h_key) }
                == ERROR_SUCCESS
            {
                unsafe { RegCloseKey(h_key) };
                let full_path = format!("{}\\{}", scope, subkey);
                if seen.insert(full_path.to_lowercase()) {
                    found.push(LeftoverRegistryKey {
                        hive: scope.to_string(),
                        subkey,
                        full_path,
                        reason: format!("Uninstall registry entry for {}", app_name),
                    });
                }
            }
        }
    }

    let reg_roots = [
        ("HKCU", HKEY_CURRENT_USER, "Software"),
        ("HKLM", HKEY_LOCAL_MACHINE, "SOFTWARE"),
        ("HKLM", HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node"),
    ];

    for (hive_name, root, base_sub) in reg_roots {
        let sub_w = to_wide(base_sub);
        let mut h_parent: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut h_parent) }
            != ERROR_SUCCESS
        {
            continue;
        }

        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h_parent,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != ERROR_SUCCESS {
                break;
            }
            idx += 1;
            let key_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if !token_matches_name(&key_name, match_tokens) {
                continue;
            }
            let subkey = format!("{}\\{}", base_sub, key_name);
            let full_path = format!("{}\\{}", hive_name, subkey);
            if seen.insert(full_path.to_lowercase()) {
                found.push(LeftoverRegistryKey {
                    hive: hive_name.to_string(),
                    subkey,
                    full_path,
                    reason: format!("Registry key matching {}", app_name),
                });
            }
        }

        unsafe {
            RegCloseKey(h_parent);
        }
    }

    found
}

#[cfg(not(target_os = "windows"))]
fn scan_app_registry_leftovers(
    _app_id: &str,
    _app_name: &str,
    _match_tokens: &HashSet<String>,
) -> Vec<LeftoverRegistryKey> {
    Vec::new()
}

pub fn scan_app_deep_leftovers(
    app_id: &str,
    app_name: &str,
    publisher: &str,
    install_location: &str,
) -> AppDeepSweepResult {
    let match_tokens = build_app_match_tokens(app_name, publisher);
    let mut leftovers = Vec::new();
    let mut seen_paths = HashSet::new();

    if !install_location.trim().is_empty() {
        let loc_path = PathBuf::from(install_location.trim());
        if loc_path.is_dir() {
            let key = loc_path
                .to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_lowercase();
            if seen_paths.insert(key) {
                let (size_bytes, file_count, latest_mod) = dir_size_stats(&loc_path);
                if size_bytes > 0 || file_count > 0 {
                    leftovers.push(OrphanedAppFolder {
                        path: loc_path.to_string_lossy().to_string(),
                        name: loc_path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| app_name.to_string()),
                        location: "InstallLocation".to_string(),
                        size_bytes,
                        formatted_size: format_bytes(size_bytes),
                        file_count,
                        last_modified_unix: latest_mod,
                        confidence: "High".to_string(),
                        reason: format!("Install directory for {}", app_name),
                    });
                }
            }
        }
    }

    for (label, root) in collect_deep_scan_roots() {
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let is_dir = p.is_dir();
                let is_lnk = !is_dir
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("lnk"))
                        .unwrap_or(false);

                if !is_dir && !is_lnk {
                    continue;
                }
                let match_name = if is_lnk {
                    p.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&name)
                } else {
                    &name
                };
                if !token_matches_name(match_name, &match_tokens) {
                    continue;
                }
                let key = p
                    .to_string_lossy()
                    .trim_end_matches(['\\', '/'])
                    .to_lowercase();
                if !seen_paths.insert(key) {
                    continue;
                }

                let (size_bytes, file_count, latest_mod) = if is_dir {
                    dir_size_stats(&p)
                } else {
                    let meta = fs::metadata(&p).ok();
                    let sz = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                    let mtime = meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|m| m.duration_since(SystemTime::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    (sz, 1, mtime)
                };
                if size_bytes == 0 && file_count == 0 {
                    continue;
                }
                leftovers.push(OrphanedAppFolder {
                    path: p.to_string_lossy().to_string(),
                    name,
                    location: label.clone(),
                    size_bytes,
                    formatted_size: format_bytes(size_bytes),
                    file_count,
                    last_modified_unix: latest_mod,
                    confidence: "High".to_string(),
                    reason: if is_lnk {
                        format!("Shortcut matching {}", app_name)
                    } else {
                        format!("Leftover folder matching {}", app_name)
                    },
                });
            }
        }
    }

    leftovers.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    let total_bytes: u64 = leftovers.iter().map(|f| f.size_bytes).sum();
    let leftover_registry_keys = scan_app_registry_leftovers(app_id, app_name, &match_tokens);

    AppDeepSweepResult {
        app_name: app_name.to_string(),
        leftover_folders: leftovers,
        leftover_registry_keys,
        total_bytes,
        formatted_total: format_bytes(total_bytes),
    }
}

#[cfg(target_os = "windows")]
fn is_uninstall_entry_present(app_id: &str) -> bool {
    use crate::win_util::to_wide;
    use crate::win_util::win32_reg::*;

    let Some((scope, key_id)) = app_id.split_once(':') else {
        return false;
    };
    let (hive_root, base_sub) = match scope {
        "HKLM" => (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        "HKLM32" => (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        "HKCU" => (
            HKEY_CURRENT_USER,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        _ => return false,
    };

    let subkey = format!("{}\\{}", base_sub, key_id);
    let sub_w = to_wide(&subkey);
    let mut h_key: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(hive_root, sub_w.as_ptr(), 0, KEY_READ, &mut h_key) } == ERROR_SUCCESS
    {
        unsafe { RegCloseKey(h_key) };
        true
    } else {
        false
    }
}

#[cfg(not(target_os = "windows"))]
fn is_uninstall_entry_present(_app_id: &str) -> bool {
    false
}

pub fn uninstall_app_and_auto_clean(
    app_id: &str,
    uninstall_string: &str,
    app_name: &str,
    publisher: &str,
    install_location: &str,
) -> Result<AppUninstallResult, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let status = if let Some((exe, args)) = parse_uninstall_command(uninstall_string) {
            std::process::Command::new(exe)
                .args(args)
                .creation_flags(CREATE_NO_WINDOW)
                .status()
        } else {
            std::process::Command::new("cmd")
                .args(["/S", "/C", uninstall_string])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
        }
        .map_err(|e| format!("Failed to launch uninstaller: {}", e))?;

        // Give Windows a brief moment to flush uninstall registry updates
        std::thread::sleep(Duration::from_millis(350));

        // Do NOT delete any entries if the app was not actually uninstalled
        if is_uninstall_entry_present(app_id) || !status.success() {
            return Ok(AppUninstallResult {
                app_name: app_name.to_string(),
                uninstalled: false,
                message: format!(
                    "{} was not uninstalled (cancelled or still installed). No leftover files or registry entries were deleted.",
                    app_name
                ),
                files_removed: 0,
                bytes_freed: 0,
                formatted_freed: "0 B".to_string(),
                registry_keys_removed: 0,
                removed_paths: vec![],
                removed_registry_keys: vec![],
            });
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (uninstall_string, app_id);
        return Err("Only supported on Windows".to_string());
    }

    let sweep = scan_app_deep_leftovers(app_id, app_name, publisher, install_location);
    let paths: Vec<String> = sweep.leftover_folders.iter().map(|f| f.path.clone()).collect();
    let reg_names: Vec<String> = sweep
        .leftover_registry_keys
        .iter()
        .map(|k| k.full_path.clone())
        .collect();

    let clean_res = if !paths.is_empty() {
        delete_paths_generic(&paths, true)
    } else {
        CleanResult {
            files_removed: 0,
            files_skipped: 0,
            bytes_freed: 0,
            formatted_freed: "0 B".to_string(),
            cleaned_items: vec![],
            skipped_items: vec![],
            cancelled: false,
        }
    };

    let reg_removed = if !sweep.leftover_registry_keys.is_empty() {
        delete_registry_keys(&sweep.leftover_registry_keys).unwrap_or(0)
    } else {
        0
    };

    Ok(AppUninstallResult {
        app_name: app_name.to_string(),
        uninstalled: true,
        message: format!(
            "Uninstalled {} and automatically removed {} leftover path(s) ({}) and {} registry key(s).",
            app_name, clean_res.files_removed, clean_res.formatted_freed, reg_removed
        ),
        files_removed: clean_res.files_removed,
        bytes_freed: clean_res.bytes_freed,
        formatted_freed: clean_res.formatted_freed,
        registry_keys_removed: reg_removed,
        removed_paths: paths,
        removed_registry_keys: reg_names,
    })
}

#[cfg(target_os = "windows")]
pub fn delete_registry_keys(keys: &[LeftoverRegistryKey]) -> Result<usize, String> {
    use crate::win_util::win32_reg::delete_reg_tree;
    let mut removed = 0usize;
    let mut errors = Vec::new();
    for k in keys {
        match delete_reg_tree(&k.hive, &k.subkey) {
            Ok(()) => removed += 1,
            Err(e) => errors.push(e),
        }
    }
    if removed == 0 && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(removed)
}

#[cfg(not(target_os = "windows"))]
pub fn delete_registry_keys(_keys: &[LeftoverRegistryKey]) -> Result<usize, String> {
    Err("Only supported on Windows".to_string())
}

pub fn delete_paths_generic(paths: &[String], permanent: bool) -> CleanResult {
    let mut files_removed = 0u64;
    let mut files_skipped = 0u64;
    let mut bytes_freed = 0u64;
    let mut cleaned_items = Vec::new();
    let mut skipped_items = Vec::new();

    for path_str in paths {
        let p = Path::new(path_str);
        if !p.exists() {
            continue;
        }
        let size = if p.is_file() {
            p.metadata().map(|m| m.len()).unwrap_or(0)
        } else {
            WalkDir::new(p)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum()
        };

        let res = if permanent {
            if p.is_dir() {
                fs::remove_dir_all(p).map_err(|e| e.to_string())
            } else {
                fs::remove_file(p).map_err(|e| e.to_string())
            }
        } else {
            recycle_path(path_str)
        };

        if res.is_ok() {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemFootprintItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub description: String,
    pub can_clean_dism: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemFootprintResult {
    pub items: Vec<SystemFootprintItem>,
    pub total_bytes: u64,
    pub formatted_total: String,
    pub hibernation_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotFolderDelta {
    pub name: String,
    pub path: String,
    pub previous_bytes: u64,
    pub current_bytes: u64,
    pub delta_bytes: i64,
    pub previous_formatted: String,
    pub current_formatted: String,
    pub delta_formatted: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotDiffResult {
    pub drive: String,
    pub has_previous: bool,
    pub previous_timestamp_unix: u64,
    pub current_timestamp_unix: u64,
    pub previous_free_formatted: String,
    pub current_free_formatted: String,
    pub free_delta_bytes: i64,
    pub free_delta_formatted: String,
    pub changes: Vec<SnapshotFolderDelta>,
}

pub fn format_signed_bytes(delta: i64) -> String {
    if delta > 0 {
        format!("+{}", format_bytes(delta as u64))
    } else if delta < 0 {
        format!("-{}", format_bytes(delta.unsigned_abs()))
    } else {
        "0 B".to_string()
    }
}

fn measure_dir_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    if path.is_file() {
        return fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    }
    WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn get_system_footprint() -> SystemFootprintResult {
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let sys_root = format!("{}\\", sys_drive.trim_end_matches('\\'));
    let win_root = std::env::var("SystemRoot").unwrap_or_else(|_| format!("{}Windows", sys_root));

    let mut items = Vec::new();
    let mut hibernation_enabled = false;

    let sys_files = [
        (
            "pagefile",
            "Windows Page File (pagefile.sys)",
            format!("{}pagefile.sys", sys_root),
            "Virtual memory paging file managed by Windows",
        ),
        (
            "hiberfil",
            "Hibernation File (hiberfil.sys)",
            format!("{}hiberfil.sys", sys_root),
            "Reserved disk space for Windows Hibernation / Fast Startup",
        ),
        (
            "swapfile",
            "UWP Swap File (swapfile.sys)",
            format!("{}swapfile.sys", sys_root),
            "Virtual memory swap file for modern Windows Store apps",
        ),
    ];

    for (id, name, path_str, desc) in sys_files {
        let p = Path::new(&path_str);
        let size = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if id == "hiberfil" && size > 0 {
            hibernation_enabled = true;
        }
        if size > 0 {
            items.push(SystemFootprintItem {
                id: id.to_string(),
                name: name.to_string(),
                path: path_str,
                size_bytes: size,
                formatted_size: format_bytes(size),
                description: desc.to_string(),
                can_clean_dism: false,
            });
        }
    }

    let winsxs_path = Path::new(&win_root).join("WinSxS");
    let winsxs_size = measure_dir_bytes(&winsxs_path);
    if winsxs_size > 0 {
        items.push(SystemFootprintItem {
            id: "winsxs".to_string(),
            name: "Windows Component Store (WinSxS)".to_string(),
            path: winsxs_path.to_string_lossy().to_string(),
            size_bytes: winsxs_size,
            formatted_size: format_bytes(winsxs_size),
            description: "Windows updates and side-by-side assemblies (clean safely via DISM)".to_string(),
            can_clean_dism: true,
        });
    }

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    SystemFootprintResult {
        items,
        total_bytes,
        formatted_total: format_bytes(total_bytes),
        hibernation_enabled,
    }
}

pub fn compute_snapshot_deltas(
    prev_entries: &[SnapshotEntry],
    curr_entries: &[SnapshotEntry],
    min_abs_delta: u64,
) -> Vec<SnapshotFolderDelta> {
    let prev_map: HashMap<String, &SnapshotEntry> = prev_entries
        .iter()
        .map(|e| (e.path.to_lowercase(), e))
        .collect();
    let curr_map: HashMap<String, &SnapshotEntry> = curr_entries
        .iter()
        .map(|e| (e.path.to_lowercase(), e))
        .collect();

    let mut all_keys: HashSet<String> = HashSet::new();
    all_keys.extend(prev_map.keys().cloned());
    all_keys.extend(curr_map.keys().cloned());

    let mut deltas = Vec::new();
    for key in all_keys {
        let prev = prev_map.get(&key).copied();
        let curr = curr_map.get(&key).copied();
        let prev_bytes = prev.map(|e| e.size_bytes).unwrap_or(0);
        let curr_bytes = curr.map(|e| e.size_bytes).unwrap_or(0);
        let delta = curr_bytes as i64 - prev_bytes as i64;
        if delta.unsigned_abs() < min_abs_delta {
            continue;
        }
        let name = curr
            .or(prev)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| key.clone());
        let path = curr
            .or(prev)
            .map(|e| e.path.clone())
            .unwrap_or_else(|| key.clone());

        deltas.push(SnapshotFolderDelta {
            name,
            path,
            previous_bytes: prev_bytes,
            current_bytes: curr_bytes,
            delta_bytes: delta,
            previous_formatted: format_bytes(prev_bytes),
            current_formatted: format_bytes(curr_bytes),
            delta_formatted: format_signed_bytes(delta),
        });
    }

    deltas.sort_by(|a, b| b.delta_bytes.abs().cmp(&a.delta_bytes.abs()));
    deltas.truncate(20);
    deltas
}

pub fn capture_and_compare_snapshot(drive_root: &str) -> Result<SnapshotDiffResult, String> {
    let drives = get_all_drives_info();
    let normalized = drive_root.trim_end_matches('\\').to_lowercase();
    let drive_info = drives
        .into_iter()
        .find(|d| d.drive.trim_end_matches('\\').to_lowercase() == normalized)
        .ok_or_else(|| format!("Drive {} not found", drive_root))?;

    let root_path = Path::new(&drive_info.drive);
    let mut entries = Vec::new();

    // 1. Root system files
    for fname in ["pagefile.sys", "hiberfil.sys", "swapfile.sys"] {
        let p = root_path.join(fname);
        if let Ok(meta) = fs::metadata(&p) {
            entries.push(SnapshotEntry {
                name: fname.to_string(),
                path: p.to_string_lossy().to_string(),
                size_bytes: meta.len(),
            });
        }
    }

    // 2. Top-level directories (skipping protected system folders and Users, which we inspect in detail below)
    if let Ok(read_dir) = fs::read_dir(root_path) {
        for entry in read_dir.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            if lower == "system volume information" || lower == "$recycle.bin" || lower == "users" {
                continue;
            }
            let size = measure_dir_bytes(&p);
            if size >= 10 * 1024 * 1024 {
                entries.push(SnapshotEntry {
                    name,
                    path: p.to_string_lossy().to_string(),
                    size_bytes: size,
                });
            }
        }
    }

    // 3. If this is the system drive, also track %LOCALAPPDATA% and %USERPROFILE% top folders
    if drive_info.is_system {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if let Ok(read_dir) = fs::read_dir(&local) {
                for entry in read_dir.flatten() {
                    let p = entry.path();
                    if !p.is_dir() {
                        continue;
                    }
                    let name = format!("AppData\\Local\\{}", entry.file_name().to_string_lossy());
                    let size = measure_dir_bytes(&p);
                    if size >= 25 * 1024 * 1024 {
                        entries.push(SnapshotEntry {
                            name,
                            path: p.to_string_lossy().to_string(),
                            size_bytes: size,
                        });
                    }
                }
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if let Ok(read_dir) = fs::read_dir(&profile) {
                for entry in read_dir.flatten() {
                    let p = entry.path();
                    if !p.is_dir() {
                        continue;
                    }
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.eq_ignore_ascii_case("AppData") {
                        continue;
                    }
                    let size = measure_dir_bytes(&p);
                    if size >= 25 * 1024 * 1024 {
                        entries.push(SnapshotEntry {
                            name: format!("User\\{}", fname),
                            path: p.to_string_lossy().to_string(),
                            size_bytes: size,
                        });
                    }
                }
            }
        }
    }

    let now = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let used_bytes = drive_info.total_bytes.saturating_sub(drive_info.free_bytes);

    let snapshot = DriveSnapshot {
        drive: drive_info.drive.clone(),
        timestamp_unix: now,
        total_bytes: drive_info.total_bytes,
        free_bytes: drive_info.free_bytes,
        used_bytes,
        entries: entries.clone(),
    };

    let prev_opt = save_drive_snapshot(snapshot);
    if let Some(prev) = prev_opt {
        let free_delta = drive_info.free_bytes as i64 - prev.free_bytes as i64;
        let changes = compute_snapshot_deltas(&prev.entries, &entries, 5 * 1024 * 1024);
        Ok(SnapshotDiffResult {
            drive: drive_info.drive,
            has_previous: true,
            previous_timestamp_unix: prev.timestamp_unix,
            current_timestamp_unix: now,
            previous_free_formatted: format_bytes(prev.free_bytes),
            current_free_formatted: format_bytes(drive_info.free_bytes),
            free_delta_bytes: free_delta,
            free_delta_formatted: format_signed_bytes(free_delta),
            changes,
        })
    } else {
        Ok(SnapshotDiffResult {
            drive: drive_info.drive,
            has_previous: false,
            previous_timestamp_unix: 0,
            current_timestamp_unix: now,
            previous_free_formatted: format_bytes(drive_info.free_bytes),
            current_free_formatted: format_bytes(drive_info.free_bytes),
            free_delta_bytes: 0,
            free_delta_formatted: "0 B".to_string(),
            changes: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn make_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("oxide_analyzer_test_{}_{}", name, nanos));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn test_folder_analyzer() {
        let root = make_temp_dir("folders");
        let a = root.join("Alpha");
        let b = root.join("Beta");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("f1.bin"), vec![1u8; 4000]).unwrap();
        fs::write(b.join("f2.bin"), vec![2u8; 1000]).unwrap();

        let cancel = AtomicBool::new(false);
        let res = scan_folder_sizes_with_progress(&root.to_string_lossy(), &[], &cancel, |_| {});
        assert_eq!(res.entries.len(), 2);
        assert_eq!(res.entries[0].name, "Alpha");
        assert_eq!(res.entries[0].size_bytes, 4000);
        assert_eq!(res.entries[0].percent_of_parent, 80.0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn test_duplicate_finder() {
        let root = make_temp_dir("dups");
        let payload = vec![42u8; 4096];
        fs::write(root.join("copy1.dat"), &payload).unwrap();
        fs::write(root.join("copy2.dat"), &payload).unwrap();
        fs::write(root.join("unique.dat"), vec![7u8; 4096]).unwrap();

        let cancel = AtomicBool::new(false);
        let res = scan_duplicates_with_progress(&root.to_string_lossy(), 1, &[], &cancel, |_| {});
        assert_eq!(res.groups.len(), 1);
        assert_eq!(res.groups[0].files.len(), 2);
        assert_eq!(res.groups[0].wasted_bytes, 4096);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn test_orphaned_matching_and_safelist() {
        let installed = vec![
            "mozillafirefox".to_string(),
            "vscode".to_string(),
            "concat".to_string(),
            "discord".to_string(),
        ];
        assert!(folder_matches_installed("Microsoft", &installed));
        assert!(folder_matches_installed("Mozilla", &installed));
        assert!(folder_matches_installed("app.concat.editor", &installed));
        assert!(folder_matches_installed("com.squirrel.Discord", &installed));
        assert!(!folder_matches_installed("UninstalledAppXYZ", &installed));
        assert!(!folder_matches_installed("com.example.GhostAppXYZ", &installed));
    }

    #[test]
    fn test_snapshot_deltas_and_formatting() {
        assert_eq!(format_signed_bytes(0), "0 B");
        assert_eq!(format_signed_bytes(2048), "+2.00 KB");
        assert_eq!(format_signed_bytes(-1024), "-1.00 KB");

        let prev = vec![
            SnapshotEntry {
                name: "pagefile.sys".to_string(),
                path: "C:\\pagefile.sys".to_string(),
                size_bytes: 4 * 1024 * 1024 * 1024,
            },
            SnapshotEntry {
                name: "Temp".to_string(),
                path: "C:\\Temp".to_string(),
                size_bytes: 100 * 1024 * 1024,
            },
        ];
        let curr = vec![
            SnapshotEntry {
                name: "pagefile.sys".to_string(),
                path: "C:\\pagefile.sys".to_string(),
                size_bytes: 6 * 1024 * 1024 * 1024,
            },
            SnapshotEntry {
                name: "Temp".to_string(),
                path: "C:\\Temp".to_string(),
                size_bytes: 101 * 1024 * 1024, // < 5 MB threshold, filtered out
            },
        ];
        let deltas = compute_snapshot_deltas(&prev, &curr, 5 * 1024 * 1024);
        assert_eq!(deltas.len(), 1);
        assert_eq!(deltas[0].name, "pagefile.sys");
        assert_eq!(deltas[0].delta_formatted, "+2.00 GB");
    }

    #[test]
    fn test_parse_uninstall_command() {
        let (exe, args) =
            parse_uninstall_command(r#""C:\Program Files\My App\unins000.exe" /SILENT /NORESTART"#)
                .unwrap();
        assert_eq!(exe, r"C:\Program Files\My App\unins000.exe");
        assert_eq!(args, vec!["/SILENT", "/NORESTART"]);

        let (exe2, args2) =
            parse_uninstall_command(r"C:\Program Files\Foo & Bar\uninstall.exe /S").unwrap();
        assert_eq!(exe2, r"C:\Program Files\Foo & Bar\uninstall.exe");
        assert_eq!(args2, vec!["/S"]);

        let (msi, msi_args) = parse_uninstall_command("MsiExec.exe /X{1234-5678}").unwrap();
        assert_eq!(msi, "MsiExec.exe");
        assert_eq!(msi_args, vec!["/X{1234-5678}"]);
    }
}
