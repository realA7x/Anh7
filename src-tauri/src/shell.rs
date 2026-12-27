//! Vỏ desktop của Anh 7: Dock (thay thanh tác vụ), Start, cửa sổ Cài đặt,
//! và các lệnh điều khiển cửa sổ dùng chung cho giao diện.
use crate::settings::{self, Config};
use crate::winhelper::Helper;
use crate::linux;
use base64::Engine;
use serde_json::{json, Value};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const DOCK_MARGIN: f64 = 8.0;
const START_W: f64 = 600.0;
const START_H: f64 = 640.0;

pub struct ShellState {
    cfg: Mutex<Config>,
    dock_size: Mutex<(f64, f64)>,
    start_hidden_at: Mutex<Option<Instant>>,
    dock_shown: Mutex<bool>,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            cfg: Mutex::new(settings::load()),
            dock_size: Mutex::new((420.0, 64.0)),
            start_hidden_at: Mutex::new(None),
            dock_shown: Mutex::new(false),
        }
    }
}

impl ShellState {
    pub fn config(&self) -> Config {
        self.cfg.lock().map(|c| c.clone()).unwrap_or_default()
    }
    pub fn set_config(&self, cfg: Config) {
        if let Ok(mut c) = self.cfg.lock() {
            *c = cfg;
        }
    }
}

fn is_windows() -> bool {
    cfg!(target_os = "windows")
}

/// (x, y, rộng, cao, tỉ lệ) của màn hình chính, đơn vị logic.
fn monitor_rect(win: &WebviewWindow) -> Option<(f64, f64, f64, f64, f64)> {
    let m = win.primary_monitor().ok().flatten()?;
    let s = m.scale_factor();
    Some((
        m.position().x as f64 / s,
        m.position().y as f64 / s,
        m.size().width as f64 / s,
        m.size().height as f64 / s,
        s,
    ))
}

fn place_dock(app: &AppHandle) {
    let Some(dock) = app.get_webview_window("dock") else { return };
    let (w, h) = *app.state::<ShellState>().dock_size.lock().unwrap();
    if let Some((mx, my, mw, mh, _)) = monitor_rect(&dock) {
        let _ = dock.set_size(LogicalSize::new(w, h));
        let _ = dock.set_position(LogicalPosition::new(mx + (mw - w) / 2.0, my + mh - h - DOCK_MARGIN));
    }
}

/// Ẩn/hiện thanh tác vụ Windows theo cấu hình. Chỉ ẩn khi Dock đã hiện.
pub fn apply_taskbar(app: &AppHandle) {
    if !is_windows() {
        return;
    }
    let state = app.state::<ShellState>();
    let shown = *state.dock_shown.lock().unwrap();
    let hide = shown && state.config().hide_taskbar;
    let (_, h) = *state.dock_size.lock().unwrap();
    let scale = app
        .get_webview_window("dock")
        .and_then(|d| monitor_rect(&d))
        .map(|r| r.4)
        .unwrap_or(1.0);
    let reserve = ((h + DOCK_MARGIN) * scale).round() as i64;
    let _ = app
        .state::<Helper>()
        .call(json!({ "cmd": "taskbar", "hide": hide, "reserve": reserve }));
}

pub fn show_dock(app: &AppHandle) {
    {
        let state = app.state::<ShellState>();
        let mut shown = state.dock_shown.lock().unwrap();
        if *shown {
            return;
        }
        *shown = true;
    }
    place_dock(app);
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.show();
    }
    apply_taskbar(app);
}

// ── Khởi động ─────────────────────────────────────────────

#[tauri::command]
pub fn platform_info(state: State<'_, ShellState>) -> Value {
    let cfg = state.config();
    json!({
        "os": if is_windows() { "windows" } else { "linux" },
        "wayland": !is_windows() && linux::is_wayland(),
        "desktop": if is_windows() { "Windows".to_string() } else { linux::desktop_name() },
        "user": std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "Người dùng".into()),
        "wobbly": cfg.wobbly,
        "boot_seconds": cfg.boot_seconds,
        "dark": cfg.dark,
    })
}

/// Màn hình khởi động gọi khi chạy xong: hiện Dock rồi đóng màn hình khởi động.
#[tauri::command(async)]
pub fn boot_done(app: AppHandle) {
    show_dock(&app);
    if let Some(boot) = app.get_webview_window("boot") {
        let _ = boot.close();
    }
}

// ── Dock ──────────────────────────────────────────────────

#[tauri::command(async)]
pub fn dock_fit(app: AppHandle, state: State<'_, ShellState>, width: f64, height: f64) {
    let size = (width.clamp(200.0, 1600.0).ceil(), height.clamp(40.0, 120.0).ceil());
    let changed = {
        let mut cur = state.dock_size.lock().unwrap();
        let changed = *cur != size;
        *cur = size;
        changed
    };
    if changed {
        place_dock(&app);
    }
}

#[tauri::command(async)]
pub fn dock_state(helper: State<'_, Helper>, state: State<'_, ShellState>) -> Value {
    if is_windows() {
        let cfg = state.config();
        helper
            .call(json!({ "cmd": "windows", "skin": cfg.skin_explorer, "dark": cfg.dark }))
            .unwrap_or_else(|_| json!([]))
    } else {
        Value::Array(linux::windows())
    }
}

#[tauri::command(async)]
pub fn activate_window(helper: State<'_, Helper>, id: String, toggle: bool) -> Result<(), String> {
    if is_windows() {
        helper.call(json!({ "cmd": "activate", "id": id, "toggle": toggle })).map(|_| ())
    } else {
        linux::activate(&id, toggle)
    }
}

/// Biểu tượng của một ứng dụng dưới dạng data URL ("" nếu không lấy được).
#[tauri::command(async)]
pub fn app_icon(helper: State<'_, Helper>, path: String) -> String {
    if path.is_empty() {
        return String::new();
    }
    if is_windows() {
        return helper
            .call(json!({ "cmd": "icon", "path": path }))
            .ok()
            .and_then(|v| v.as_str().filter(|s| !s.is_empty()).map(|s| format!("data:image/png;base64,{s}")))
            .unwrap_or_default();
    }
    let Some(file) = linux::icon_file(&path) else { return String::new() };
    let Ok(bytes) = std::fs::read(&file) else { return String::new() };
    if bytes.len() > 512 * 1024 {
        return String::new();
    }
    let mime = if file.extension().and_then(|e| e.to_str()) == Some("svg") { "image/svg+xml" } else { "image/png" };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[tauri::command(async)]
pub fn launch(kind: String) -> Result<(), String> {
    match kind.as_str() {
        // Trình quản lý tệp THẬT của hệ thống (Explorer / Nautilus / Dolphin ...)
        "files" => {
            let home = dirs::home_dir().ok_or("Không tìm thấy thư mục người dùng")?;
            open::that(home).map_err(|e| e.to_string())
        }
        "browser" => open::that("https://www.google.com").map_err(|e| e.to_string()),
        "terminal" => {
            if is_windows() {
                Command::new("wt.exe")
                    .spawn()
                    .or_else(|_| Command::new("cmd.exe").args(["/C", "start", "cmd.exe"]).spawn())
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            } else {
                linux::open_terminal()
            }
        }
        other => Err(format!("Không rõ mục: {other}")),
    }
}

// ── Start ─────────────────────────────────────────────────

fn hide_start(app: &AppHandle) {
    if let Some(start) = app.get_webview_window("start") {
        if start.is_visible().unwrap_or(false) {
            let _ = start.hide();
            *app.state::<ShellState>().start_hidden_at.lock().unwrap() = Some(Instant::now());
        }
    }
}

#[tauri::command(async)]
pub fn start_toggle(app: AppHandle, state: State<'_, ShellState>) {
    let Some(start) = app.get_webview_window("start") else { return };
    if start.is_visible().unwrap_or(false) {
        hide_start(&app);
        return;
    }
    // Bấm nút Start khi menu đang mở: menu mất tiêu điểm nên vừa tự ẩn, không mở lại ngay.
    let just_hidden = state
        .start_hidden_at
        .lock()
        .unwrap()
        .map(|t| t.elapsed() < Duration::from_millis(350))
        .unwrap_or(false);
    if just_hidden {
        return;
    }
    let (_, dock_h) = *state.dock_size.lock().unwrap();
    if let Some((mx, my, mw, mh, _)) = monitor_rect(&start) {
        let h = START_H.min(mh - dock_h - DOCK_MARGIN * 3.0);
        let _ = start.set_size(LogicalSize::new(START_W, h));
        let _ = start.set_position(LogicalPosition::new(
            mx + (mw - START_W) / 2.0,
            my + mh - dock_h - DOCK_MARGIN * 2.0 - h,
        ));
    }
    let _ = start.show();
    let _ = start.set_focus();
}

#[tauri::command(async)]
pub fn start_hide(app: AppHandle) {
    hide_start(&app);
}

#[tauri::command(async)]
pub fn list_apps(helper: State<'_, Helper>) -> Value {
    if is_windows() {
        helper.call(json!({ "cmd": "apps" })).unwrap_or_else(|_| json!([]))
    } else {
        Value::Array(linux::apps())
    }
}

#[tauri::command(async)]
pub fn open_app(path: String) -> Result<(), String> {
    if !is_windows() && path.ends_with(".desktop") {
        return linux::launch_desktop_file(&path);
    }
    open::that(&path).map_err(|e| format!("Không mở được: {e}"))
}

#[tauri::command(async)]
pub fn power(helper: State<'_, Helper>, action: String) -> Result<(), String> {
    if !is_windows() {
        return linux::power(&action);
    }
    let args: &[&str] = match action.as_str() {
        "shutdown" => &["/s", "/t", "0"],
        "restart" => &["/r", "/t", "0"],
        "logout" => &["/l"],
        _ => return Err(format!("Lệnh không hợp lệ: {action}")),
    };
    helper.shutdown(); // hiện lại thanh tác vụ trước khi rời phiên
    Command::new("shutdown.exe").args(args).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn quit_app(app: AppHandle, helper: State<'_, Helper>) {
    helper.shutdown();
    app.exit(0);
}

// ── Cửa sổ phụ ────────────────────────────────────────────

fn open_or_focus(app: &AppHandle, label: &str, url: &str, title: &str, w: f64, h: f64, resizable: bool) -> Result<(), String> {
    hide_start(app);
    if let Some(win) = app.get_webview_window(label) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(w, h)
        .resizable(resizable)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .center()
        .build()
        .map(|_| ())
        .map_err(|e| format!("Không mở được cửa sổ: {e}"))
}

#[tauri::command(async)]
pub fn open_settings(app: AppHandle) -> Result<(), String> {
    open_or_focus(&app, "settings", "settings.html", "Cài đặt Anh 7", 600.0, 720.0, false)
}

/// Tệp Anh 7: trình quản lý tệp riêng, là ứng dụng tuỳ chọn trong Start.
#[tauri::command(async)]
pub fn open_files_app(app: AppHandle) -> Result<(), String> {
    open_or_focus(&app, "files", "index.html", "Tệp Anh 7", 1180.0, 760.0, true)
}

// ── Điều khiển cửa sổ (dùng cho thanh tiêu đề tự vẽ + hiệu ứng rung) ──

#[tauri::command]
pub fn win_pos(window: WebviewWindow) -> Result<(f64, f64), String> {
    let p = window.outer_position().map_err(|e| e.to_string())?;
    let s = window.scale_factor().map_err(|e| e.to_string())?;
    Ok((p.x as f64 / s, p.y as f64 / s))
}

#[tauri::command]
pub fn win_move(window: WebviewWindow, x: f64, y: f64) {
    let _ = window.set_position(LogicalPosition::new(x, y));
}

#[tauri::command]
pub fn win_drag(window: WebviewWindow) {
    let _ = window.start_dragging();
}

#[tauri::command]
pub fn win_minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn win_toggle_maximize(window: WebviewWindow) -> bool {
    let max = window.is_maximized().unwrap_or(false);
    let _ = if max { window.unmaximize() } else { window.maximize() };
    !max
}

#[tauri::command]
pub fn win_close(window: WebviewWindow) {
    let _ = window.close();
}
