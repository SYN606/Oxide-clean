use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn default_schedule_frequency() -> String {
    "WEEKLY".to_string()
}

fn default_theme() -> String {
    "cyan".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Skip files in temp directories modified within this many hours (0 = clean all)
    pub temp_min_age_hours: u64,
    /// Hide 0 B categories in the cleaner grid by default
    pub hide_empty_items: bool,
    /// Custom folder prefixes or exact paths to never scan or delete
    pub excluded_paths: Vec<String>,
    /// Minimum size in MB for the Large File Analyzer
    pub large_file_min_mb: u64,
    /// Hide window to system tray instead of exiting when closed
    #[serde(default)]
    pub minimize_to_tray: bool,
    /// Enable scheduled Windows Task Scheduler background cleanup
    #[serde(default)]
    pub scheduled_clean_enabled: bool,
    /// Schedule frequency ("DAILY" or "WEEKLY")
    #[serde(default = "default_schedule_frequency")]
    pub scheduled_clean_frequency: String,
    /// UI color theme ("cyan" | "violet" | "emerald" | "amber")
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Launch OxideClean automatically when signing in to Windows
    #[serde(default)]
    pub launch_at_startup: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            temp_min_age_hours: 24,
            hide_empty_items: false,
            excluded_paths: Vec::new(),
            large_file_min_mb: 100,
            minimize_to_tray: false,
            scheduled_clean_enabled: false,
            scheduled_clean_frequency: default_schedule_frequency(),
            theme: default_theme(),
            launch_at_startup: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupHistoryEntry {
    pub id: String,
    pub timestamp_unix: u64,
    pub action: String,
    pub files_removed: u64,
    pub files_skipped: u64,
    pub bytes_freed: u64,
    pub formatted_freed: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveSnapshot {
    pub drive: String,
    pub timestamp_unix: u64,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub entries: Vec<SnapshotEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedState {
    pub settings: AppSettings,
    pub history: Vec<CleanupHistoryEntry>,
    pub total_bytes_freed_ever: u64,
    pub total_files_removed_ever: u64,
    #[serde(default)]
    pub snapshots: Vec<DriveSnapshot>,
}

pub fn state_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("OxideClean").join("state.json")
}

pub fn load_state() -> PersistedState {
    let path = state_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<PersistedState>(&raw) {
            return parsed;
        }
    }
    PersistedState::default()
}

pub fn save_state(state: &PersistedState) -> Result<(), String> {
    let path = state_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {}", e))?;
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Failed to serialize state: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write state: {}", e))
}

pub fn record_history_entry(
    action: &str,
    files_removed: u64,
    files_skipped: u64,
    bytes_freed: u64,
    formatted_freed: String,
    items: Vec<String>,
) -> PersistedState {
    let mut state = load_state();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let entry = CleanupHistoryEntry {
        id: format!("{}-{}", now, state.history.len() + 1),
        timestamp_unix: now,
        action: action.to_string(),
        files_removed,
        files_skipped,
        bytes_freed,
        formatted_freed,
        items,
    };

    state.total_bytes_freed_ever = state.total_bytes_freed_ever.saturating_add(bytes_freed);
    state.total_files_removed_ever = state.total_files_removed_ever.saturating_add(files_removed);
    state.history.insert(0, entry);
    if state.history.len() > 100 {
        state.history.truncate(100);
    }

    if let Err(err) = save_state(&state) {
        eprintln!("OxideClean: failed to persist history: {}", err);
    }
    state
}

/// Saves the latest snapshot for `snapshot.drive` and returns the previous snapshot if one existed.
pub fn save_drive_snapshot(snapshot: DriveSnapshot) -> Option<DriveSnapshot> {
    let mut state = load_state();
    let key = snapshot.drive.to_lowercase();
    let prev = state
        .snapshots
        .iter()
        .find(|s| s.drive.to_lowercase() == key)
        .cloned();
    state.snapshots.retain(|s| s.drive.to_lowercase() != key);
    state.snapshots.push(snapshot);
    if let Err(err) = save_state(&state) {
        eprintln!("OxideClean: failed to persist snapshot: {}", err);
    }
    prev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_settings_backward_compatible_deserialization() {
        let legacy_json = r#"{
            "temp_min_age_hours": 168,
            "hide_empty_items": true,
            "excluded_paths": ["C:\\Keep"],
            "large_file_min_mb": 250
        }"#;
        let parsed: AppSettings = serde_json::from_str(legacy_json).expect("legacy settings should parse");
        assert_eq!(parsed.temp_min_age_hours, 168);
        assert!(parsed.hide_empty_items);
        assert_eq!(parsed.large_file_min_mb, 250);
        assert!(!parsed.minimize_to_tray);
        assert!(!parsed.scheduled_clean_enabled);
        assert_eq!(parsed.scheduled_clean_frequency, "WEEKLY");
    }
}
