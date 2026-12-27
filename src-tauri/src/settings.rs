//! Cấu hình người dùng + bản sao lưu trạng thái gốc của máy.
//! Lưu ở thư mục cấu hình của hệ điều hành: <config>/anh7/
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Giao diện tối cho toàn hệ thống
    pub dark: bool,
    /// Hình nền: "neon" | "day" | "keep" (giữ hình nền của người dùng)
    pub wallpaper: String,
    /// Màu nhấn tím neon cho hệ thống
    pub accent: bool,
    /// Viền neon + nền mờ cho cửa sổ Explorer thật (Windows)
    pub skin_explorer: bool,
    /// Ẩn thanh tác vụ Windows, thay bằng Anh 7 Dock
    pub hide_taskbar: bool,
    /// Cửa sổ rung kiểu Linux khi kéo
    pub wobbly: bool,
    /// Thời lượng màn hình khởi động (giây)
    pub boot_seconds: u32,
    /// Tự chạy khi đăng nhập
    pub autostart: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dark: true,
            wallpaper: "neon".into(),
            accent: true,
            skin_explorer: true,
            hide_taskbar: true,
            wobbly: true,
            boot_seconds: 60,
            autostart: false,
        }
    }
}

pub fn dir() -> PathBuf {
    let d = dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("anh7");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn load() -> Config {
    std::fs::read_to_string(dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(cfg: &Config) -> Result<(), String> {
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(dir().join("config.json"), text).map_err(|e| format!("Không lưu được cấu hình: {e}"))
}

pub fn backup_path() -> PathBuf {
    dir().join("backup.json")
}

pub fn load_backup() -> Option<serde_json::Value> {
    std::fs::read_to_string(backup_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

/// Chỉ ghi bản sao lưu lần đầu tiên, để không bao giờ ghi đè trạng thái gốc
/// bằng trạng thái đã bị Anh 7 thay đổi.
pub fn save_backup_once(value: &serde_json::Value) -> Result<bool, String> {
    if backup_path().exists() {
        return Ok(false);
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(backup_path(), text).map_err(|e| format!("Không ghi được bản sao lưu: {e}"))?;
    Ok(true)
}

pub fn clear_backup() {
    let _ = std::fs::remove_file(backup_path());
}

#[tauri::command]
pub fn get_config() -> Config {
    load()
}
