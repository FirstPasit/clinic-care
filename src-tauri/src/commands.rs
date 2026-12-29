use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri_plugin_updater::UpdaterExt;

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

// Data file path helper
fn get_data_dir() -> PathBuf {
    let data_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ClinicCare");

    // Create directory if it doesn't exist
    if !data_dir.exists() {
        let _ = fs::create_dir_all(&data_dir);
    }

    data_dir
}

fn get_data_file_path() -> PathBuf {
    get_data_dir().join("clinic_data.json")
}

// Backup directory
fn get_backup_dir() -> PathBuf {
    let backup_dir = get_data_dir().join("backups");
    if !backup_dir.exists() {
        let _ = fs::create_dir_all(&backup_dir);
    }
    backup_dir
}

// Validate that backup_name is strictly a single safe .json filename (prevents path traversal)
fn resolve_safe_backup_path(backup_name: &str) -> Result<PathBuf, String> {
    let trimmed = backup_name.trim();
    if trimmed.is_empty() || !trimmed.ends_with(".json") {
        return Err("Invalid backup filename".to_string());
    }

    let path = Path::new(trimmed);
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(file_name)), None) => {
            let backup_dir = get_backup_dir();
            let candidate = backup_dir.join(file_name);

            // Double-check parent matches backup_dir
            if candidate.parent() != Some(backup_dir.as_path()) {
                return Err("Invalid backup path".to_string());
            }

            // Reject symlinks to avoid escaping backup_dir
            if let Ok(meta) = fs::symlink_metadata(&candidate) {
                if meta.file_type().is_symlink() {
                    return Err("Invalid backup path".to_string());
                }
                if let (Ok(canon_dir), Ok(canon_file)) = (backup_dir.canonicalize(), candidate.canonicalize()) {
                    if canon_file.parent() != Some(canon_dir.as_path()) {
                        return Err("Invalid backup path".to_string());
                    }
                }
            }

            Ok(candidate)
        }
        _ => Err("Invalid backup filename".to_string()),
    }
}

// Atomically write validated JSON to disk via temp file + sync + rename
fn atomic_write_json(target_path: &Path, data: &str) -> Result<(), String> {
    // Validate JSON structure before overwriting the live database file
    serde_json::from_str::<serde_json::Value>(data)
        .map_err(|e| format!("Invalid JSON data: {}", e))?;

    let parent = target_path
        .parent()
        .ok_or_else(|| "Invalid data file path".to_string())?;
    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("clinic_data.json");
    let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_path = parent.join(format!("{}.{}.{}.tmp", file_name, std::process::id(), seq));

    {
        let mut temp_file =
            File::create(&temp_path).map_err(|e| format!("Failed to create temp file: {}", e))?;
        temp_file
            .write_all(data.as_bytes())
            .map_err(|e| format!("Failed to write temp file: {}", e))?;
        temp_file
            .sync_all()
            .map_err(|e| format!("Failed to sync temp file: {}", e))?;
    }

    fs::rename(&temp_path, target_path).map_err(|e| {
        let _ = fs::remove_file(&temp_path);
        format!("Failed to finalize data file: {}", e)
    })?;

    Ok(())
}

// ============ Tauri Commands ============

/// Load all clinic data from file
#[tauri::command]
pub fn load_clinic_data() -> Result<String, String> {
    let file_path = get_data_file_path();

    if file_path.exists() {
        fs::read_to_string(&file_path).map_err(|e| format!("Failed to read data file: {}", e))
    } else {
        // Return empty object if file doesn't exist yet
        Ok("{}".to_string())
    }
}

/// Save all clinic data to file (validated & atomic)
#[tauri::command]
pub fn save_clinic_data(data: String) -> Result<(), String> {
    let file_path = get_data_file_path();
    atomic_write_json(&file_path, &data)?;

    log::info!("Data saved atomically to {:?}", file_path);
    Ok(())
}

/// Get the data file path for display
#[tauri::command]
pub fn get_data_path() -> String {
    get_data_file_path().to_string_lossy().to_string()
}

/// Create a backup with timestamp
#[tauri::command]
pub fn create_backup() -> Result<String, String> {
    let source = get_data_file_path();

    if !source.exists() {
        return Err("No data file to backup".to_string());
    }

    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let backup_path = get_backup_dir().join(format!("backup_{}.json", timestamp));

    fs::copy(&source, &backup_path).map_err(|e| format!("Failed to create backup: {}", e))?;

    Ok(backup_path.to_string_lossy().to_string())
}

/// List available backups
#[tauri::command]
pub fn list_backups() -> Result<Vec<String>, String> {
    let backup_dir = get_backup_dir();

    let mut backups: Vec<String> = fs::read_dir(&backup_dir)
        .map_err(|e| format!("Failed to read backup directory: {}", e))?
        .filter_map(|entry| {
            entry.ok().and_then(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.ends_with(".json") {
                    Some(name)
                } else {
                    None
                }
            })
        })
        .collect();

    backups.sort();
    backups.reverse(); // Most recent first

    Ok(backups)
}

/// Restore from a backup file (safe path validation + pre-restore safety backup)
#[tauri::command]
pub fn restore_backup(backup_name: String) -> Result<String, String> {
    let backup_path = resolve_safe_backup_path(&backup_name)?;

    if !backup_path.exists() {
        return Err("Backup file not found".to_string());
    }

    let data =
        fs::read_to_string(&backup_path).map_err(|e| format!("Failed to read backup: {}", e))?;

    // Validate JSON before touching current data
    serde_json::from_str::<serde_json::Value>(&data)
        .map_err(|e| format!("Backup file contains invalid JSON: {}", e))?;

    // Create a safety backup of the current live file before overwriting
    let live_path = get_data_file_path();
    if live_path.exists() {
        let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let safety_path = get_backup_dir().join(format!("pre_restore_{}.json", timestamp));
        let _ = fs::copy(&live_path, &safety_path);
    }

    // Save atomically as current data
    save_clinic_data(data.clone())?;

    Ok(data)
}

/// Open data folder in file explorer
#[tauri::command]
pub fn open_data_folder() -> Result<(), String> {
    let data_dir = get_data_dir();

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&data_dir)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {}", e))?;
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&data_dir)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {}", e))?;
    }

    Ok(())
}

/// Check for updates and install if available
#[tauri::command]
pub async fn check_for_updates(app: tauri::AppHandle) -> Result<String, String> {
    log::info!("Checking for updates...");

    match app.updater().map_err(|e| e.to_string())?.check().await {
        Ok(Some(update)) => {
            let version = update.version.to_string();
            log::info!("Update found: {}", version);

            // Download and install
            if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
                return Err(format!("Failed to install update: {}", e));
            }

            Ok(format!(
                "✅ อัปเดตเป็นเวอร์ชัน {} เรียบร้อยแล้ว! กรุณาปิดแล้วเปิดแอปใหม่",
                version
            ))
        }
        Ok(None) => {
            log::info!("No updates found");
            Ok("✅ คุณใช้เวอร์ชันล่าสุดแล้ว".to_string())
        }
        Err(e) => {
            log::error!("Failed to check for updates: {}", e);
            Err(format!("เกิดข้อผิดพลาดในการตรวจสอบอัปเดต: {}", e))
        }
    }
}

/// Trigger native print dialog for the current window
#[tauri::command]
pub fn print_document(window: tauri::WebviewWindow) -> Result<(), String> {
    log::info!("Triggering native print dialog via Tauri WebviewWindow");
    window
        .print()
        .map_err(|e| format!("Failed to open print dialog: {}", e))
}
