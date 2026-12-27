# SnapSnip Rust

<p align="center">
  <img src="assets/logo.png" alt="SnapSnip Rust Logo" width="96" />
</p>

[English](#english) | [Tiếng Việt](#tiếng-việt)

> **Open source** under the [MIT License](LICENSE) · **Mã nguồn mở** theo [giấy phép MIT](LICENSE)
>
> Project by **Snaply Studio**: [https://studio.snaplyalbum.com/](https://studio.snaplyalbum.com/)

---

## English

**SnapSnip Rust** is an open-source, ultra-lightweight Windows screenshot & clipboard history utility written in **pure Rust + Win32 API** (~460 KB). It replaces Windows Snip & Sketch (`Win + Shift + S`) and Windows Clipboard History (`Win + V`) with **unlimited screenshot storage**, **direct auto-paste**, and **on-demand annotation**.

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
   - Copied text is kept in `%LOCALAPPDATA%\SnapSnip Rust\Clipboard`, separate from your pictures, as plain text files.
   - Text that password managers and browsers mark as private (`ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0`, `Clipboard Viewer Ignore`) is **never saved**. Passwords copied from apps that do not set these marks are saved like any other text.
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

#### Option 1: Download
1. Download **`snapsnip-rust.exe`** from the [latest release](https://github.com/Anhmedia/snapsnip-rust/releases/latest). It is the only file you need.
2. Double-click it and choose **Yes**. It installs to `%LOCALAPPDATA%\SnapSnip Rust`, adds a Desktop shortcut, starts with Windows and opens in the tray. Choose **No** to try it without installing.
3. To update, run the newer `snapsnip-rust.exe` and choose **Yes** again.
4. To uninstall, use Windows **Settings > Apps**. Your pictures are kept; the copied-text history is deleted.

The file is not code-signed, so Windows SmartScreen may show a warning.

#### Option 2: Build from Source
Requires [Rust](https://rustup.rs/) (Windows MSVC toolchain):

```powershell
cargo build --release
```

Output binary: `target\release\snapsnip-rust.exe`.

---

## Tiếng Việt

**SnapSnip Rust** là công cụ chụp màn hình mã nguồn mở, siêu nhẹ, viết bằng **Rust + Win32 API thuần** (~460 KB), thay thế hoàn hảo cho Snip & Sketch (`Win + Shift + S`) và Windows Clipboard History (`Win + V`) với khả năng **lưu trữ ảnh chụp không giới hạn** và **tự động dán trực tiếp** vào nơi bạn đang nhập.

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
   - Chữ đã copy nằm ở `%LOCALAPPDATA%\SnapSnip Rust\Clipboard`, tách khỏi thư mục ảnh, dạng file chữ thường.
   - Nội dung được trình quản lý mật khẩu và trình duyệt đánh dấu riêng tư thì **không lưu**. Mật khẩu copy từ nơi không đánh dấu vẫn được lưu như chữ thường.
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

1. Tải **`snapsnip-rust.exe`** ở [bản phát hành mới nhất](https://github.com/Anhmedia/snapsnip-rust/releases/latest). Chỉ cần một file này.
2. Nhấp đúp rồi chọn **Yes** để cài: tạo biểu tượng ở Desktop, tự chạy cùng Windows. Chọn **No** nếu chỉ muốn chạy thử.
3. Khi có bản mới, chạy file mới và chọn **Yes** để cài đè.
4. Muốn gỡ thì vào **Settings > Apps** của Windows. Ảnh được giữ nguyên, lịch sử chữ bị xoá.

File chưa ký số nên Windows SmartScreen có thể hiện cảnh báo.

---

## Project Info / Thông tin dự án
- **Website / Studio**: [https://studio.snaplyalbum.com/](https://studio.snaplyalbum.com/)
- **Contact / Email**: [leanhit24@gmail.com](mailto:leanhit24@gmail.com)
- **License / Giấy phép**: [MIT](LICENSE)
- **Tech Stack**: Rust (edition 2021) + `windows-sys` + `png`
- **Author**: Tuan Anh (`Anhmedia`)
