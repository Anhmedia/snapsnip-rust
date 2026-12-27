# SnapSnip Rust

<p align="center">
  <img src="assets/logo.png" alt="SnapSnip Rust Logo" width="96" />
</p>

[English](#english) | [Tiếng Việt](#tiếng-việt)

> Project by **Snaply Studio**: [https://studio.snaplyalbum.com/](https://studio.snaplyalbum.com/)

---

## English

**SnapSnip Rust** is an ultra-lightweight Windows screenshot & clipboard history utility written in **pure Rust + Win32 API** (~440 KB). It replaces Windows Snip & Sketch (`Win + Shift + S`) and Windows Clipboard History (`Win + V`) with **unlimited screenshot storage**, **direct auto-paste**, and **on-demand annotation**.

### Key Features

1. **Instant 1-Step Screenshot Capture**
   - Overrides **`Win + Shift + S`**, plus fallback hotkeys **`Alt + Shift + S`** and **`Ctrl + Win + S`**.
   - Supports **multi-monitor** and **Per-Monitor DPI** scaling.
   - Drag and release to **immediately copy to Clipboard** and **save as PNG** in `Pictures\Screenshots\Snaply_YYYYMMDD_HHMMSS.png`.

2. **Unlimited `Win + V` Clipboard History (Images & Text)**
   - Automatically records **every copied text (`Ctrl + C`)** and **every screenshot** in chronological order.
   - Press **`Win + V`** to open the history popup right at your **mouse cursor**.
   - **Auto-Paste (`Ctrl + V`)**: Click any item to copy it and automatically paste it directly into your active window/input.
   - **Configurable Storage Limit (MB)**: Enter a max size in MB (e.g. `200`, `500`, or **`0` = Unlimited**) and click **Lưu / Save**; oldest captures are automatically pruned when exceeded.
   - Delete individual items, **Clear All**, or open the screenshots folder in one click.

3. **Quick Annotation Editor (from `Win + V`)**
   - Click **Sửa** (Edit) on any screenshot in `Win + V` to draw shapes and arrows:
     - **`R`** (or `1`): Rectangle
     - **`O`** (or `2`): Circle / Ellipse
     - **`A`** (or `3`): Arrow
     - **`P`** (or `4`): Freehand Pen
     - **`T`** (or `5`): Text (type directly, drag box to move, drag corner handle or scroll wheel to resize)
     - **`F`**: Toggle **Outline (Hollow)** ↔ **Filled (Solid)**
     - **`C`**: Cycle colors (Red → Yellow → Green → Blue → White)
     - **`Z`**: Undo last stroke
     - **`Enter` / `Space` / `Double-Click` / `✓ Xong`**: Save edited image, copy, and **auto-paste (`Ctrl + V`)** into your active input.

### Installation

#### Option 1: One-Click Installer
1. Download the release binary (or build `target\release\snapsnip-rust.exe`).
2. Double-click **`install.bat`** — it installs to `%LOCALAPPDATA%\SnapSnip Rust\snapsnip-rust.exe`, creates a Desktop shortcut, registers Windows Startup (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), and launches the tray app.
3. Run **`uninstall.bat`** to uninstall cleanly.

#### Option 2: Build from Source
Requires [Rust](https://rustup.rs/) (Windows MSVC toolchain):

```powershell
cargo build --release
```

Output binary: `target\release\snapsnip-rust.exe`.

---

## Tiếng Việt

**SnapSnip Rust** là công cụ chụp màn hình siêu nhẹ viết bằng **Rust + Win32 API thuần** (~440 KB), thay thế hoàn hảo cho Snip & Sketch (`Win + Shift + S`) và Windows Clipboard History (`Win + V`) với khả năng **lưu trữ ảnh chụp không giới hạn** và **tự động dán trực tiếp** vào nơi bạn đang nhập.

### Tính năng nổi bật

1. **Chụp màn hình 1 bước siêu nhanh**
   - Hỗ trợ đè trực tiếp phím **`Win + Shift + S`** của Windows, kèm phím dự phòng **`Alt + Shift + S`** và **`Ctrl + Win + S`**.
   - Hỗ trợ **đa màn hình** & **Per-Monitor DPI** sắc nét.
   - Kéo chuột chọn vùng và thả tay → **tự động copy vào Clipboard** và **lưu file PNG** vào `Pictures\Screenshots\Snaply_YYYYMMDD_HHMMSS.png` ngay lập tức.

2. **Thay thế `Win + V` — Lịch sử Clipboard không giới hạn (Cả Ảnh & Chữ)**
   - Tự động lưu lại **cả chữ đã copy (`Ctrl + C`)** lẫn **ảnh chụp màn hình** theo đúng thứ tự thời gian.
   - Nhấn **`Win + V`** để mở bảng lịch sử ngay tại **vị trí con trỏ chuột**.
   - **Tự động dán (`Ctrl + V`)**: Bấm vào bất kỳ ảnh nào trong danh sách để tự động copy và dán thẳng vào cửa sổ bạn đang làm việc.
   - **Đặt giới hạn dung lượng (MB)**: Nhập số MB tối đa (ví dụ `200`, `500`, hoặc **`0` = Không giới hạn**) và bấm **Lưu**. Khi vượt ngưỡng, tool tự dọn các ảnh cũ nhất.
   - Nút **Xóa** từng ảnh, **Xóa hết** (xóa toàn bộ lịch sử + làm trống Clipboard), và **Mở thư mục**.

3. **Khoanh & vẽ chú thích khi cần (từ `Win + V`)**
   - Bấm nút **Sửa** trên ảnh bất kỳ trong `Win + V` để mở bộ công cụ vẽ nhanh:
     - **`R`** (hoặc `1`): Hình chữ nhật
     - **`O`** (hoặc `2`): Khoanh tròn / Elip
     - **`A`** (hoặc `3`): Mũi tên
     - **`P`** (hoặc `4`): Bút vẽ tự do
     - **`T`** (hoặc `5`): Gõ chữ (nhập trực tiếp, kéo khung để di chuyển, nắm góc dưới phải hoặc lăn chuột để chỉnh cỡ chữ)
     - **`F`**: Chuyển nhanh **Rỗng (viền)** ↔ **Đặc (tô màu)**
     - **`C`**: Đổi màu nhanh (Đỏ → Vàng → Xanh lá → Xanh dương → Trắng)
     - **`Z`**: Hoàn tác nét vừa vẽ (Undo)
     - **`Enter` / `Space` / `Double-Click` / `✓ Xong`**: Lưu ảnh đã sửa, copy và **tự động dán (`Ctrl + V`)** vào chỗ đang nhập.

### Cài đặt nhanh cho người dùng

1. Tải bản phát hành (hoặc build `target\release\snapsnip-rust.exe`).
2. Nhấp đúp **`install.bat`** để cài vào `%LOCALAPPDATA%\SnapSnip Rust\`, tạo shortcut Desktop, đăng ký chạy cùng Windows và khởi chạy ngay.
3. Chạy **`uninstall.bat`** nếu muốn gỡ cài đặt.

---

## Project Info / Thông tin dự án
- **Website / Studio**: [https://studio.snaplyalbum.com/](https://studio.snaplyalbum.com/)
- **Contact / Email**: [leanhit24@gmail.com](mailto:leanhit24@gmail.com)
- **Tech Stack**: Rust (edition 2021) + `windows-sys` + `png`
- **Author**: Tuan Anh (`Anhmedia`)
