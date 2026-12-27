# SnapSnip Rust

**SnapSnip Rust** là công cụ chụp màn hình siêu nhẹ viết bằng **Rust + Win32 API thuần** (~440 KB), thay thế hoàn hảo cho Snip & Sketch (`Win + Shift + S`) và Windows Clipboard History (`Win + V`) với khả năng **lưu trữ ảnh chụp không giới hạn** và **tự động dán trực tiếp** vào nơi bạn đang nhập.

> Dự án thuộc hệ sinh thái **Snaply Studio**: [https://studio.snaplyalbum.com/](https://studio.snaplyalbum.com/)

---

## Tính năng nổi bật

1. **Chụp màn hình 1 bước siêu nhanh**
   - Hỗ trợ đè trực tiếp phím **`Win + Shift + S`** của Windows, kèm phím dự phòng **`Alt + Shift + S`** và **`Ctrl + Win + S`**.
   - Hỗ trợ **đa màn hình** & **Per-Monitor DPI** sắc nét.
   - Kéo chuột chọn vùng và thả tay → **tự động copy vào Clipboard** và **lưu file PNG** vào `Pictures\Screenshots\Snaply_YYYYMMDD_HHMMSS.png` ngay lập tức.

2. **Thay thế `Win + V` — Lịch sử ảnh chụp không giới hạn**
   - Nhấn **`Win + V`** để mở bảng lịch sử ngay tại vị trí con trỏ chuột.
   - **Tự động dán (`Ctrl + V`)**: Bấm vào bất kỳ ảnh nào trong danh sách để tự động copy và dán thẳng vào cửa sổ bạn đang làm việc.
   - **Đặt giới hạn dung lượng (MB)**: Nhập số MB tối đa (ví dụ `200`, `500`, hoặc **`0` = Không giới hạn**) và bấm **Lưu**. Khi vượt ngưỡng, tool tự dọn các ảnh cũ nhất.
   - Nút **Xóa** từng ảnh, **Xóa hết** (xóa toàn bộ lịch sử + làm trống Clipboard), và **Mở thư mục**.

3. **Khoanh & vẽ chú thích khi cần (từ `Win + V`)**
   - Bấm nút **Sửa** trên ảnh bất kỳ trong `Win + V` để mở bộ công cụ vẽ nhanh:
     - **`R`** (hoặc `1`): Hình chữ nhật
     - **`O`** (hoặc `2`): Khoanh tròn / Elip
     - **`A`** (hoặc `3`): Mũi tên
     - **`P`** (hoặc `4`): Bút vẽ tự do
     - **`F`**: Chuyển nhanh **Rỗng (viền)** ↔ **Đặc (tô màu)**
     - **`C`**: Đổi màu nhanh (Đỏ → Vàng → Xanh lá → Xanh dương → Trắng)
     - **`Z`**: Hoàn tác nét vừa vẽ (Undo)
     - **`Enter` / `Space` / `Double-Click` / `✓ Xong`**: Lưu ảnh đã sửa, copy và **tự động dán (`Ctrl + V`)** vào chỗ đang nhập.

---

## Cài đặt nhanh cho người dùng

### Cách 1: Chạy file cài đặt tự động
1. Tải bản phát hành (hoặc build `target\release\snapsnip-rust.exe`).
2. Nhấp đúp **`install.bat`** — script sẽ:
   - Cài đặt ứng dụng vào `%LOCALAPPDATA%\SnapSnip Rust\snapsnip-rust.exe`
   - Tạo shortcut trên Desktop & Start Menu
   - Đăng ký tự động **chạy cùng Windows** (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)
   - Khởi chạy ngay ứng dụng ở khay hệ thống.
3. Để gỡ cài đặt, chạy **`uninstall.bat`**.

### Cách 2: Tự build từ mã nguồn (Rust)
Yêu cầu đã cài [Rust](https://rustup.rs/) (MSVC toolchain trên Windows):

```powershell
cargo build --release
```

File thực thi sau khi build nằm tại `target\release\snapsnip-rust.exe`.

---

## Thông tin dự án
- **Trang chủ / Studio**: [https://studio.snaplyalbum.com/](https://studio.snaplyalbum.com/)
- **Ngôn ngữ**: Rust (edition 2021) + `windows-sys` + `png`
- **Tác giả**: Tuan Anh (`Anhmedia`)
