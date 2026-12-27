//! Áp giao diện Anh 7 lên máy thật, và khôi phục lại trạng thái gốc.
use crate::settings::{self, Config};
use crate::winhelper::Helper;
use crate::{linux, shell};
use serde::Serialize;
use serde_json::json;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

const WALL_NEON: &[u8] = include_bytes!("../wallpapers/neon.jpg");
const WALL_DAY: &[u8] = include_bytes!("../wallpapers/day.jpg");

#[derive(Serialize, Clone)]
pub struct Step {
    pub ok: bool,
    pub text: String,
}

fn step(label: &str, r: Result<String, String>) -> Step {
    match r {
        Ok(msg) => Step { ok: true, text: if msg.is_empty() { label.to_string() } else { msg } },
        Err(e) => Step { ok: false, text: format!("{label}: {e}") },
    }
}

fn is_windows() -> bool {
    cfg!(target_os = "windows")
}

/// Ghi hình nền kèm theo app ra đĩa (hệ điều hành cần đường dẫn tệp thật).
fn wallpaper_file(name: &str) -> Result<PathBuf, String> {
    let bytes = match name {
        "neon" => WALL_NEON,
        "day" => WALL_DAY,
        other => return Err(format!("không có hình nền \"{other}\"")),
    };
    let dir = dirs::data_dir().unwrap_or_else(settings::dir).join("anh7").join("wallpapers");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("anh7-{name}.jpg"));
    let fresh = std::fs::metadata(&path).map(|m| m.len() == bytes.len() as u64).unwrap_or(false);
    if !fresh {
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

fn exe_path() -> String {
    std::env::current_exe().unwrap_or_default().to_string_lossy().to_string()
}

pub fn apply(helper: &Helper, cfg: &Config) -> Vec<Step> {
    let mut steps = vec![];

    // 1. Sao lưu trạng thái gốc (chỉ lần đầu)
    let backup = if is_windows() { helper.call(json!({ "cmd": "backup" })) } else { Ok(linux::backup()) };
    steps.push(step(
        "Sao lưu thiết lập gốc",
        backup.and_then(|b| settings::save_backup_once(&b)).map(|new| {
            if new { "Đã sao lưu thiết lập gốc của máy".into() } else { "Bản sao lưu thiết lập gốc đã có sẵn".into() }
        }),
    ));

    // 2. Hình nền
    if cfg.wallpaper != "keep" {
        let r = wallpaper_file(&cfg.wallpaper).and_then(|p| {
            if is_windows() {
                helper
                    .call(json!({ "cmd": "wallpaper", "path": p.to_string_lossy() }))
                    .map(|_| "Đã đặt hình nền".to_string())
            } else {
                linux::set_wallpaper(&p)
            }
        });
        steps.push(step("Đặt hình nền", r));
    }

    // 3. Giao diện sáng/tối + màu nhấn
    let r = if is_windows() {
        helper
            .call(json!({ "cmd": "theme", "dark": cfg.dark, "accent": cfg.accent }))
            .map(|_| if cfg.dark { "Đã bật giao diện tối + màu nhấn tím".to_string() } else { "Đã bật giao diện sáng + màu nhấn tím".to_string() })
    } else {
        linux::set_theme(cfg.dark, cfg.accent)
    };
    steps.push(step("Đổi giao diện hệ thống", r));

    // 4. Explorer thật
    if is_windows() {
        if cfg.skin_explorer {
            let r = helper
                .call(json!({ "cmd": "windows", "skin": true, "dark": cfg.dark }))
                .map(|_| "Explorer: viền neon, góc bo, nền mờ (áp cho mọi cửa sổ Explorer đang mở và mở sau này)".to_string());
            steps.push(step("Đổi giao diện Explorer", r));
        } else {
            let _ = helper.call(json!({ "cmd": "unskin" }));
        }
    } else {
        steps.push(Step { ok: true, text: "Trình quản lý tệp dùng theme hệ thống vừa đổi".into() });
    }

    // 5. Cửa sổ rung
    if is_windows() {
        steps.push(Step {
            ok: true,
            text: if cfg.wobbly { "Cửa sổ rung: bật cho các cửa sổ của Anh 7".into() } else { "Cửa sổ rung: tắt".into() },
        });
    } else {
        steps.push(step("Cửa sổ rung", linux::set_wobbly(cfg.wobbly)));
    }

    // 6. Tự chạy khi đăng nhập
    let r = if is_windows() {
        helper
            .call(json!({ "cmd": "autostart", "enable": cfg.autostart, "exe": exe_path() }))
            .map(|_| String::new())
    } else {
        linux::set_autostart(cfg.autostart).map(|_| String::new())
    };
    if cfg.autostart || r.is_err() {
        steps.push(step("Tự chạy khi đăng nhập", r));
    }

    steps
}

#[tauri::command(async)]
pub fn apply_all(helper: State<'_, Helper>, state: State<'_, shell::ShellState>) -> Vec<Step> {
    let cfg = state.config();
    apply(&helper, &cfg)
}

#[tauri::command(async)]
pub fn set_config(
    app: AppHandle,
    helper: State<'_, Helper>,
    state: State<'_, shell::ShellState>,
    config: Config,
) -> Result<Vec<Step>, String> {
    settings::save(&config)?;
    state.set_config(config.clone());
    let steps = apply(&helper, &config);
    shell::apply_taskbar(&app);
    Ok(steps)
}

/// Trả máy về đúng trạng thái trước khi cài Anh 7.
#[tauri::command(async)]
pub fn restore_system(app: AppHandle, helper: State<'_, Helper>) -> Vec<Step> {
    let mut steps = vec![];
    match settings::load_backup() {
        Some(b) => {
            let r = if is_windows() {
                helper
                    .call(json!({ "cmd": "restore", "backup": b }))
                    .map(|_| "Đã khôi phục hình nền, màu và giao diện Windows".to_string())
            } else {
                linux::restore(&b)
            };
            let ok = r.is_ok();
            steps.push(step("Khôi phục thiết lập gốc", r));
            if ok {
                settings::clear_backup();
            }
        }
        None => steps.push(Step { ok: false, text: "Không có bản sao lưu để khôi phục".into() }),
    }
    let r = if is_windows() {
        helper.call(json!({ "cmd": "autostart", "enable": false, "exe": "" })).map(|_| String::new())
    } else {
        linux::set_autostart(false).map(|_| String::new())
    };
    steps.push(step("Tắt tự chạy khi đăng nhập", r.map(|_| "Đã tắt tự chạy khi đăng nhập".into())));

    let state = app.state::<shell::ShellState>();
    let mut cfg = state.config();
    cfg.autostart = false;
    let _ = settings::save(&cfg);
    state.set_config(cfg);

    if is_windows() {
        let _ = helper.call(json!({ "cmd": "taskbar", "hide": false }));
        steps.push(Step { ok: true, text: "Đã hiện lại thanh tác vụ Windows".into() });
    }
    steps
}
