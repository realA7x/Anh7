# Anh 7 — biến Windows và Linux thành giao diện Win12

Anh 7 **đổi thẳng desktop thật** của máy, không phải một cửa sổ giả lập:

| Thành phần | Windows 10/11 | Linux (GNOME, Cinnamon, MATE, KDE Plasma, XFCE) |
|---|---|---|
| Hình nền | Đặt hình nền Win12 của Anh 7 | Như Windows |
| Giao diện hệ thống | Chế độ tối/sáng, màu nhấn tím, trong suốt | Theme GTK/Plasma tối/sáng, màu nhấn và icon tím nếu có |
| Trình quản lý tệp thật | File Explorer: viền neon, góc bo, nền mờ (thuộc tính DWM, **không vá file hệ thống**) | Nautilus/Nemo/Caja/Dolphin/Thunar đổi theo theme hệ thống |
| Thanh tác vụ | Ẩn thanh tác vụ Windows, thay bằng **Anh 7 Dock** | Dock nổi ở đáy màn hình (thanh của hệ thống giữ nguyên) |
| Start | **Anh 7 Start**: tìm kiếm, ứng dụng đã cài, nguồn | Như Windows |
| Cửa sổ rung khi kéo | Cửa sổ của Anh 7 | **Mọi cửa sổ**: Wobbly Windows của KWin, hoặc tiện ích *Compiz windows effect* trên GNOME |
| Khởi động | Màn hình "viết code" 60 giây (chỉnh được 3 đến 180 giây) | Như Windows |

Mọi thay đổi đều được **sao lưu trước** và khôi phục được: *Cài đặt Anh 7 → Khôi phục máy như cũ và thoát*.
Thoát Anh 7 (hoặc Anh 7 bị tắt đột ngột) thì thanh tác vụ Windows tự hiện lại.

## Tải về

> **[⬇ Tải bản mới nhất](../../releases)**

| Windows | Linux |
|---|---|
| `Anh 7_3.0.0_x64-setup.exe` | `.AppImage`, `.deb` hoặc `.rpm` |

Linux: nên cài thêm `wmctrl` và `xdotool` để Dock hiện các cửa sổ đang mở.

## Giới hạn cần biết

- **Windows**: hệ điều hành không cho phép bóp méo cửa sổ của ứng dụng khác, nên hiệu ứng rung chỉ áp cho cửa sổ của Anh 7 (Cài đặt, Tệp Anh 7). Nền mờ của Explorer cần Windows 11 22H2 trở lên; Windows 10 chỉ nhận chế độ tối và màu nhấn.
- **Linux + Wayland**: ứng dụng không được tự đặt vị trí cửa sổ, nên Dock có thể không nằm đúng đáy màn hình. Phiên X11 hoạt động đầy đủ.
- **GNOME**: cửa sổ rung cần cài tiện ích [Compiz windows effect](https://extensions.gnome.org/extension/3210/compiz-windows-effect/) trước; Anh 7 sẽ tự bật.
- Nếu tiến trình trợ lý bị tắt cưỡng bức bằng Task Manager mà thanh tác vụ chưa hiện lại: mở Anh 7 rồi chọn **Thoát Anh 7**.

## Cấu trúc

```
frontend/
├── boot.html        # Màn hình khởi động viết code
├── dock.html        # Anh 7 Dock
├── start.html       # Anh 7 Start
├── settings.html    # Cài đặt + khôi phục
├── index.html       # Tệp Anh 7 (trình quản lý tệp riêng, tuỳ chọn)
├── js/ipc.js        # Gọi lệnh Rust; có dữ liệu giả để mở thử bằng trình duyệt
└── js/wobbly.js     # Cửa sổ rung
src-tauri/
├── resources/helper.ps1   # Trợ lý Windows: PowerShell + C# P/Invoke
├── wallpapers/            # Hình nền kèm theo app
└── src/
    ├── main.rs        # Khởi tạo, một bản chạy duy nhất
    ├── shell.rs       # Dock, Start, cửa sổ
    ├── theme.rs       # Áp giao diện + khôi phục
    ├── winhelper.rs   # Điều khiển helper.ps1
    ├── linux.rs       # gsettings / Plasma / xfconf / wmctrl
    └── settings.rs    # Cấu hình + bản sao lưu
```

Cấu hình, bản sao lưu và `helper.log` nằm ở `%APPDATA%\anh7` (Windows) hoặc `~/.config/anh7` (Linux).

<details>
<summary><b>Dành cho developer</b></summary>

```bash
git clone https://github.com/realA7x/Anh7.git
cd Anh7/src-tauri
cargo install tauri-cli --version "^2" --locked
cargo tauri dev      # chạy thử
cargo tauri build    # đóng gói vào target/release/bundle/
```

Linux cần: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf`

Xem thử giao diện không cần build: mở `frontend/boot.html?s=8`, `dock.html`, `start.html`, `settings.html` bằng trình duyệt.

</details>

## Giấy phép

EPL-2.0
