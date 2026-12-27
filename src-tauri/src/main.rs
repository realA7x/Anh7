#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Anh 7 — đổi thẳng desktop thật của Windows / Linux sang giao diện Win12.
//! Không có "desktop giả" trong cửa sổ: hình nền, màu, Explorer, thanh tác vụ
//! của chính hệ điều hành được thay đổi, và có thể khôi phục lại như cũ.

mod explorer_hook;
mod fs_ops;
mod linux;
mod settings;
mod shell;
mod system;
mod theme;
mod winhelper;

use tauri::Manager;

fn main() {
    // Chỉ cho chạy một bản: bản thứ hai thoát ngay, tránh hai Dock chồng nhau.
    let _single = match std::net::TcpListener::bind(("127.0.0.1", 47717)) {
        Ok(l) => l,
        Err(_) => return,
    };

    let app = tauri::Builder::default()
        .manage(winhelper::Helper::default())
        .manage(shell::ShellState::default())
        .invoke_handler(tauri::generate_handler![
            // Khởi động + giao diện hệ thống
            shell::platform_info,
            shell::boot_done,
            theme::apply_all,
            theme::set_config,
            theme::restore_system,
            settings::get_config,
            // Dock
            shell::dock_fit,
            shell::dock_state,
            shell::activate_window,
            shell::app_icon,
            shell::launch,
            // Start
            shell::start_toggle,
            shell::start_hide,
            shell::list_apps,
            shell::open_app,
            shell::power,
            shell::quit_app,
            shell::open_settings,
            shell::open_files_app,
            // Điều khiển cửa sổ
            shell::win_pos,
            shell::win_move,
            shell::win_drag,
            shell::win_minimize,
            shell::win_toggle_maximize,
            shell::win_close,
            // Tệp Anh 7 (ứng dụng tuỳ chọn)
            fs_ops::read_directory,
            fs_ops::get_home_dir,
            fs_ops::get_special_dirs,
            fs_ops::list_drives,
            fs_ops::create_folder,
            fs_ops::rename_entry,
            fs_ops::delete_entries,
            fs_ops::trash_entries,
            fs_ops::copy_entries,
            fs_ops::move_entries,
            fs_ops::get_entry_info,
            fs_ops::open_file,
            fs_ops::search_files,
            system::get_system_info,
            explorer_hook::register_as_default,
            explorer_hook::unregister_default,
            explorer_hook::is_registered,
        ])
        .on_window_event(|window, event| {
            // Màn hình khởi động bị đóng sớm (Alt+F4) thì vẫn phải hiện Dock.
            if window.label() == "boot" {
                if let tauri::WindowEvent::Destroyed = event {
                    shell::show_dock(window.app_handle());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("lỗi khởi chạy Anh 7");

    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            // Luôn trả lại thanh tác vụ Windows khi thoát.
            handle.state::<winhelper::Helper>().shutdown();
        }
    });
}
