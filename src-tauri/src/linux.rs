//! Linux: đổi thẳng môi trường desktop thật (GNOME, Cinnamon, MATE, KDE Plasma, XFCE)
//! bằng công cụ có sẵn của từng môi trường. Không cần quyền root.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!("{cmd}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

pub fn has(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|d| d.join(cmd).is_file()))
        .unwrap_or(false)
}

fn first_of<'a>(cmds: &[&'a str]) -> Option<&'a str> {
    cmds.iter().copied().find(|c| has(c))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Desktop {
    Gnome,
    Cinnamon,
    Mate,
    Kde,
    Xfce,
    Other,
}

pub fn desktop_name() -> String {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()
}

pub fn desktop() -> Desktop {
    let d = desktop_name().to_lowercase();
    if d.contains("cinnamon") {
        Desktop::Cinnamon
    } else if d.contains("mate") {
        Desktop::Mate
    } else if d.contains("kde") || d.contains("plasma") {
        Desktop::Kde
    } else if d.contains("xfce") {
        Desktop::Xfce
    } else if d.contains("gnome") || d.contains("unity") || d.contains("budgie") || d.contains("pop") {
        Desktop::Gnome
    } else {
        Desktop::Other
    }
}

pub fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false)
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

// ── gsettings ──────────────────────────────────────────────

fn gget(schema: &str, key: &str) -> Option<String> {
    run("gsettings", &["get", schema, key]).ok()
}

fn gset(schema: &str, key: &str, value: &str) -> Result<(), String> {
    run("gsettings", &["set", schema, key, value]).map(|_| ())
}

/// Các khoá gsettings mà Anh 7 có thể thay đổi, theo từng môi trường.
fn gsettings_keys(d: Desktop) -> Vec<(&'static str, &'static str)> {
    match d {
        Desktop::Gnome => vec![
            ("org.gnome.desktop.background", "picture-uri"),
            ("org.gnome.desktop.background", "picture-uri-dark"),
            ("org.gnome.desktop.background", "picture-options"),
            ("org.gnome.desktop.interface", "color-scheme"),
            ("org.gnome.desktop.interface", "gtk-theme"),
            ("org.gnome.desktop.interface", "icon-theme"),
            ("org.gnome.desktop.interface", "accent-color"),
        ],
        Desktop::Cinnamon => vec![
            ("org.cinnamon.desktop.background", "picture-uri"),
            ("org.cinnamon.desktop.interface", "gtk-theme"),
            ("org.cinnamon.desktop.interface", "icon-theme"),
            ("org.cinnamon.theme", "name"),
        ],
        Desktop::Mate => vec![
            ("org.mate.background", "picture-filename"),
            ("org.mate.interface", "gtk-theme"),
            ("org.mate.interface", "icon-theme"),
        ],
        _ => vec![],
    }
}

fn kde_tool(base: &str) -> Option<String> {
    [format!("{base}6"), format!("{base}5")].into_iter().find(|c| has(c))
}

fn xfce_wallpaper_props() -> Vec<String> {
    run("xfconf-query", &["-c", "xfce4-desktop", "-l"])
        .map(|s| s.lines().filter(|l| l.ends_with("last-image")).map(String::from).collect())
        .unwrap_or_default()
}

// ── Sao lưu / khôi phục ────────────────────────────────────

pub fn backup() -> Value {
    let d = desktop();
    let gs: Vec<Value> = gsettings_keys(d)
        .into_iter()
        .filter_map(|(s, k)| gget(s, k).map(|v| json!([s, k, v])))
        .collect();
    let mut kde = json!({});
    if d == Desktop::Kde {
        if let Some(rc) = kde_tool("kreadconfig") {
            kde["colorscheme"] = json!(run(&rc, &["--file", "kdeglobals", "--group", "General", "--key", "ColorScheme"]).unwrap_or_default());
            kde["wobbly"] = json!(run(&rc, &["--file", "kwinrc", "--group", "Plugins", "--key", "wobblywindowsEnabled"]).unwrap_or_default());
        }
    }
    let xfce: Vec<Value> = if d == Desktop::Xfce {
        let mut v: Vec<Value> = xfce_wallpaper_props()
            .into_iter()
            .filter_map(|p| run("xfconf-query", &["-c", "xfce4-desktop", "-p", &p]).ok().map(|val| json!(["xfce4-desktop", p, val])))
            .collect();
        if let Ok(theme) = run("xfconf-query", &["-c", "xsettings", "-p", "/Net/ThemeName"]) {
            v.push(json!(["xsettings", "/Net/ThemeName", theme]));
        }
        v
    } else {
        vec![]
    };
    let gnome_wobbly = d == Desktop::Gnome
        && run("gnome-extensions", &["list", "--enabled"]).map(|l| l.contains(GNOME_WOBBLY)).unwrap_or(false);
    json!({ "desktop": desktop_name(), "gsettings": gs, "kde": kde, "xfce": xfce, "gnome_wobbly": gnome_wobbly })
}

pub fn restore(b: &Value) -> Result<String, String> {
    let mut n = 0;
    for item in b["gsettings"].as_array().into_iter().flatten() {
        if let (Some(s), Some(k), Some(v)) = (item[0].as_str(), item[1].as_str(), item[2].as_str()) {
            if gset(s, k, v).is_ok() {
                n += 1;
            }
        }
    }
    for item in b["xfce"].as_array().into_iter().flatten() {
        if let (Some(c), Some(p), Some(v)) = (item[0].as_str(), item[1].as_str(), item[2].as_str()) {
            if run("xfconf-query", &["-c", c, "-p", p, "-s", v]).is_ok() {
                n += 1;
            }
        }
    }
    if let Some(scheme) = b["kde"]["colorscheme"].as_str().filter(|s| !s.is_empty()) {
        if run("plasma-apply-colorscheme", &[scheme]).is_ok() {
            n += 1;
        }
    }
    if let Some(w) = b["kde"]["wobbly"].as_str() {
        let _ = kde_wobbly(w == "true");
        n += 1;
    }
    if b["gnome_wobbly"].as_bool() == Some(false) && desktop() == Desktop::Gnome {
        let _ = run("gnome-extensions", &["disable", GNOME_WOBBLY]);
    }
    Ok(format!("Đã khôi phục {n} thiết lập"))
}

// ── Áp dụng ────────────────────────────────────────────────

pub fn set_wallpaper(path: &Path) -> Result<String, String> {
    let p = path.to_string_lossy().to_string();
    let uri = format!("file://{p}");
    match desktop() {
        Desktop::Gnome => {
            gset("org.gnome.desktop.background", "picture-uri", &uri)?;
            let _ = gset("org.gnome.desktop.background", "picture-uri-dark", &uri);
            let _ = gset("org.gnome.desktop.background", "picture-options", "zoom");
        }
        Desktop::Cinnamon => gset("org.cinnamon.desktop.background", "picture-uri", &uri)?,
        Desktop::Mate => gset("org.mate.background", "picture-filename", &p)?,
        Desktop::Kde => {
            run("plasma-apply-wallpaperimage", &[&p])?;
        }
        Desktop::Xfce => {
            let props = xfce_wallpaper_props();
            if props.is_empty() {
                return Err("không tìm thấy thuộc tính hình nền của XFCE".into());
            }
            for prop in props {
                run("xfconf-query", &["-c", "xfce4-desktop", "-p", &prop, "-s", &p])?;
            }
        }
        Desktop::Other => return Err(format!("chưa hỗ trợ môi trường \"{}\"", desktop_name())),
    }
    Ok("Đã đặt hình nền".into())
}

fn exists_in(dirs: &[PathBuf], name: &str) -> bool {
    dirs.iter().any(|d| d.join(name).is_dir())
}

fn theme_exists(name: &str) -> bool {
    let home = dirs::home_dir().unwrap_or_default();
    exists_in(&[PathBuf::from("/usr/share/themes"), home.join(".themes"), home.join(".local/share/themes")], name)
}

fn icon_theme_exists(name: &str) -> bool {
    let home = dirs::home_dir().unwrap_or_default();
    exists_in(&[PathBuf::from("/usr/share/icons"), home.join(".icons"), home.join(".local/share/icons")], name)
}

fn first_theme(candidates: &[&str]) -> Option<String> {
    candidates.iter().find(|t| theme_exists(t)).map(|t| t.to_string())
}

/// Giao diện sáng/tối + màu tím cho cả hệ thống. Trình quản lý tệp thật
/// (Nautilus, Nemo, Caja, Dolphin, Thunar) đổi theo vì chúng dùng theme hệ thống.
pub fn set_theme(dark: bool, accent: bool) -> Result<String, String> {
    match desktop() {
        Desktop::Gnome => {
            let iface = "org.gnome.desktop.interface";
            gset(iface, "color-scheme", if dark { "prefer-dark" } else { "default" })?;
            let gtk = if dark {
                first_theme(&["Yaru-purple-dark", "Adwaita-dark"])
            } else {
                first_theme(&["Yaru-purple", "Adwaita"])
            };
            if let Some(t) = gtk {
                let _ = gset(iface, "gtk-theme", &t);
            }
            if accent {
                let _ = gset(iface, "accent-color", "purple"); // GNOME 47 trở lên
                let icons = if dark { "Yaru-purple-dark" } else { "Yaru-purple" };
                if icon_theme_exists(icons) {
                    let _ = gset(iface, "icon-theme", icons);
                }
            }
        }
        Desktop::Cinnamon => {
            let t = if dark {
                first_theme(&["Mint-Y-Dark-Purple", "Mint-Y-Dark", "Adwaita-dark"])
            } else {
                first_theme(&["Mint-Y-Purple", "Mint-Y", "Adwaita"])
            }
            .ok_or("không tìm thấy theme GTK phù hợp")?;
            gset("org.cinnamon.desktop.interface", "gtk-theme", &t)?;
            let _ = gset("org.cinnamon.theme", "name", &t);
            if accent && icon_theme_exists("Mint-Y-Purple") {
                let _ = gset("org.cinnamon.desktop.interface", "icon-theme", "Mint-Y-Purple");
            }
        }
        Desktop::Mate => {
            let t = if dark { first_theme(&["Yaru-MATE-dark", "Adwaita-dark"]) } else { first_theme(&["Yaru-MATE-light", "Adwaita"]) }
                .ok_or("không tìm thấy theme GTK phù hợp")?;
            gset("org.mate.interface", "gtk-theme", &t)?;
        }
        Desktop::Kde => {
            run("plasma-apply-colorscheme", &[if dark { "BreezeDark" } else { "BreezeLight" }])?;
        }
        Desktop::Xfce => {
            let t = if dark { first_theme(&["Adwaita-dark", "Greybird-dark"]) } else { first_theme(&["Adwaita", "Greybird"]) }
                .ok_or("không tìm thấy theme GTK phù hợp")?;
            run("xfconf-query", &["-c", "xsettings", "-p", "/Net/ThemeName", "-s", &t])?;
        }
        Desktop::Other => return Err(format!("chưa hỗ trợ môi trường \"{}\"", desktop_name())),
    }
    Ok(if dark { "Đã bật giao diện tối" } else { "Đã bật giao diện sáng" }.into())
}

fn kde_wobbly(on: bool) -> Result<(), String> {
    let wc = kde_tool("kwriteconfig").ok_or("thiếu kwriteconfig")?;
    run(&wc, &["--file", "kwinrc", "--group", "Plugins", "--key", "wobblywindowsEnabled", if on { "true" } else { "false" }])?;
    if let Some(qdbus) = first_of(&["qdbus6", "qdbus", "qdbus-qt5"]) {
        let method = if on { "org.kde.kwin.Effects.loadEffect" } else { "org.kde.kwin.Effects.unloadEffect" };
        let _ = run(qdbus, &["org.kde.KWin", "/Effects", method, "wobblywindows"]);
        let _ = run(qdbus, &["org.kde.KWin", "/KWin", "reconfigure"]);
    }
    Ok(())
}

const GNOME_WOBBLY: &str = "compiz-windows-effect@hermes83.github.com";

/// Cửa sổ rung cho MỌI cửa sổ, do trình quản lý cửa sổ của hệ thống thực hiện.
pub fn set_wobbly(on: bool) -> Result<String, String> {
    match desktop() {
        Desktop::Kde => {
            kde_wobbly(on)?;
            Ok(if on { "Đã bật Wobbly Windows của KWin cho mọi cửa sổ" } else { "Đã tắt Wobbly Windows của KWin" }.into())
        }
        Desktop::Gnome => {
            let installed = run("gnome-extensions", &["list"]).map(|l| l.contains(GNOME_WOBBLY)).unwrap_or(false);
            if !installed {
                return Err("GNOME cần tiện ích \"Compiz windows effect\" (extensions.gnome.org/extension/3210). Cài xong hãy mở lại Anh 7".into());
            }
            run("gnome-extensions", &[if on { "enable" } else { "disable" }, GNOME_WOBBLY])?;
            Ok(if on { "Đã bật Compiz windows effect cho mọi cửa sổ" } else { "Đã tắt Compiz windows effect" }.into())
        }
        _ => Err(format!(
            "\"{}\" không có sẵn hiệu ứng rung cho mọi cửa sổ; cửa sổ của Anh 7 vẫn rung",
            desktop_name()
        )),
    }
}

fn exe_path() -> String {
    std::env::var("APPIMAGE")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| std::env::current_exe().unwrap_or_default().to_string_lossy().to_string())
}

pub fn set_autostart(on: bool) -> Result<String, String> {
    let dir = dirs::config_dir().ok_or("không tìm thấy thư mục cấu hình")?.join("autostart");
    let file = dir.join("anh7.desktop");
    if on {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let body = format!(
            "[Desktop Entry]\nType=Application\nName=Anh 7\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\nTerminal=false\n",
            exe_path()
        );
        std::fs::write(&file, body).map_err(|e| e.to_string())?;
        Ok("Anh 7 sẽ tự chạy khi đăng nhập".into())
    } else {
        let _ = std::fs::remove_file(&file);
        Ok("Đã tắt tự chạy khi đăng nhập".into())
    }
}

// ── Cửa sổ đang mở (cho Dock) ─────────────────────────────

fn parse_hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

pub fn windows() -> Vec<Value> {
    let Ok(list) = run("wmctrl", &["-lp"]) else { return vec![] };
    let active = run("xprop", &["-root", "_NET_ACTIVE_WINDOW"])
        .ok()
        .and_then(|s| s.rsplit(' ').next().and_then(parse_hex));
    let own = std::process::id().to_string();
    list.lines()
        .filter_map(|line| {
            let mut it = line.split_whitespace();
            let (id, desk, pid, _host) = (it.next()?, it.next()?, it.next()?, it.next()?);
            let title = it.collect::<Vec<_>>().join(" ");
            if desk == "-1" || pid == own || title.is_empty() {
                return None;
            }
            let exe = std::fs::read_link(format!("/proc/{pid}/exe"))
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            Some(json!({
                "id": id,
                "title": title,
                "exe": exe,
                "active": active.is_some() && parse_hex(id) == active,
                "min": false,
            }))
        })
        .collect()
}

pub fn activate(id: &str, toggle: bool) -> Result<(), String> {
    if toggle && has("xdotool") {
        if let Some(n) = parse_hex(id) {
            return run("xdotool", &["windowminimize", &n.to_string()]).map(|_| ());
        }
    }
    run("wmctrl", &["-ia", id]).map(|_| ())
}

// ── Danh sách ứng dụng (cho Start) ────────────────────────

fn app_dirs() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    vec![
        home.join(".local/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
    ]
}

struct Entry {
    name: String,
    name_vi: Option<String>,
    exec: String,
    icon: String,
    hidden: bool,
    is_app: bool,
}

fn parse_desktop(text: &str) -> Entry {
    let mut e = Entry { name: String::new(), name_vi: None, exec: String::new(), icon: String::new(), hidden: false, is_app: false };
    let mut in_main = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "Name" => e.name = v.into(),
            "Name[vi]" => e.name_vi = Some(v.into()),
            "Exec" => e.exec = v.into(),
            "Icon" => e.icon = v.into(),
            "Type" => e.is_app = v == "Application",
            "NoDisplay" | "Hidden" => e.hidden |= v == "true",
            _ => {}
        }
    }
    e
}

pub fn apps() -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for dir in app_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for f in rd.flatten() {
            let path = f.path();
            if path.extension().and_then(|x| x.to_str()) != Some("desktop") {
                continue;
            }
            let file = f.file_name().to_string_lossy().to_string();
            if !seen.insert(file) {
                continue; // bản của người dùng ghi đè bản hệ thống
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let e = parse_desktop(&text);
            if !e.is_app || e.hidden || e.name.is_empty() || e.exec.is_empty() {
                continue;
            }
            out.push(json!({
                "name": e.name_vi.unwrap_or(e.name),
                "path": path.to_string_lossy(),
                "icon": e.icon,
            }));
        }
    }
    out
}

pub fn launch_desktop_file(path: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let e = parse_desktop(&text);
    // Bỏ các mã %f %U ... theo chuẩn Desktop Entry
    let cmd: Vec<&str> = e.exec.split_whitespace().filter(|t| !(t.len() == 2 && t.starts_with('%'))).collect();
    if cmd.is_empty() {
        return Err("Tệp .desktop không có lệnh Exec".into());
    }
    Command::new("sh")
        .arg("-c")
        .arg(cmd.join(" "))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Không mở được ứng dụng: {e}"))
}

/// Tìm tệp biểu tượng theo tên trong theme hicolor và pixmaps.
pub fn icon_file(icon: &str) -> Option<PathBuf> {
    if icon.is_empty() {
        return None;
    }
    let direct = PathBuf::from(icon);
    if direct.is_absolute() {
        return direct.is_file().then_some(direct);
    }
    let home = dirs::home_dir().unwrap_or_default();
    let roots = [
        home.join(".local/share/icons/hicolor"),
        PathBuf::from("/usr/share/icons/hicolor"),
        PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"),
    ];
    for root in &roots {
        for size in ["scalable", "256x256", "128x128", "96x96", "64x64", "48x48"] {
            for ext in ["svg", "png"] {
                let p = root.join(size).join("apps").join(format!("{icon}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    for ext in ["svg", "png"] {
        let p = PathBuf::from("/usr/share/pixmaps").join(format!("{icon}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn open_terminal() -> Result<(), String> {
    let term = first_of(&["x-terminal-emulator", "gnome-terminal", "kgx", "konsole", "xfce4-terminal", "mate-terminal", "xterm"])
        .ok_or("Không tìm thấy trình giả lập terminal")?;
    Command::new(term).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn power(action: &str) -> Result<(), String> {
    match action {
        "shutdown" => run("systemctl", &["poweroff"]).map(|_| ()),
        "restart" => run("systemctl", &["reboot"]).map(|_| ()),
        "logout" => {
            if has("gnome-session-quit") && desktop() == Desktop::Gnome {
                return run("gnome-session-quit", &["--logout", "--no-prompt"]).map(|_| ());
            }
            if let Some(q) = first_of(&["qdbus6", "qdbus"]).filter(|_| desktop() == Desktop::Kde) {
                return run(q, &["org.kde.Shutdown", "/Shutdown", "logout"]).map(|_| ());
            }
            let user = std::env::var("USER").map_err(|_| "không xác định được người dùng")?;
            run("loginctl", &["terminate-user", &user]).map(|_| ())
        }
        _ => Err(format!("Lệnh không hợp lệ: {action}")),
    }
}
