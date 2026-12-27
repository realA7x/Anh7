/**
 * ipc.js — gọi lệnh Rust. Mọi cửa sổ của Anh 7 dùng chung tệp này.
 * Mở tệp .html bằng trình duyệt thường (không có Tauri) thì dùng dữ liệu giả để xem thử giao diện.
 */
const IPC = (() => {
  const real = () => window.__TAURI_INTERNALS__?.invoke ?? window.__TAURI__?.core?.invoke;
  const wait = ms => new Promise(r => setTimeout(r, ms));

  const mockConfig = { dark: true, wallpaper: "neon", accent: true, skin_explorer: true, hide_taskbar: true, wobbly: true, boot_seconds: 60, autostart: false };
  const mock = {
    platform_info: async () => ({ os: "windows", wayland: false, desktop: "Windows", user: "anh7", wobbly: true, boot_seconds: Number(new URLSearchParams(location.search).get("s") || 60), dark: true }),
    apply_all: async () => { await wait(1500); return [
      { ok: true, text: "Đã sao lưu thiết lập gốc của máy" },
      { ok: true, text: "Đã đặt hình nền" },
      { ok: true, text: "Đã bật giao diện tối + màu nhấn tím" },
      { ok: true, text: "Explorer: viền neon, góc bo, nền mờ" },
    ]; },
    set_config: async () => { await wait(500); return [{ ok: true, text: "Đã đặt hình nền" }, { ok: false, text: "Cửa sổ rung: ví dụ một bước lỗi" }]; },
    restore_system: async () => [{ ok: true, text: "Đã khôi phục hình nền, màu và giao diện Windows" }],
    get_config: async () => mockConfig,
    dock_state: async () => [
      { id: "1", title: "Tài liệu - File Explorer", exe: "C:\\Windows\\explorer.exe", active: true, min: false },
      { id: "2", title: "Visual Studio Code", exe: "C:\\Code.exe", active: false, min: false },
      { id: "3", title: "Máy tính", exe: "", active: false, min: true },
    ],
    list_apps: async () => ["Bảng tính", "Calculator", "Google Chrome", "Notepad", "Paint", "Photos", "Visual Studio Code", "Windows Terminal", "Word"].map(n => ({ name: n, path: n, icon: "" })),
    app_icon: async () => "",
    win_pos: async () => [100, 100],
    win_toggle_maximize: async () => false,
  };

  async function invoke(cmd, args) {
    const fn = real();
    if (fn) return fn(cmd, args);
    if (mock[cmd]) return mock[cmd](args);
    console.log("[ipc giả]", cmd, args || "");
    return null;
  }

  return { invoke, isTauri: () => !!real() };
})();
