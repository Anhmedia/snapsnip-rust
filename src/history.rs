use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::ptr::{copy_nonoverlapping, null_mut};

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC,
    IntersectClipRect, InvalidateRect, ReleaseDC, RoundRect, SelectObject, SetBkColor, SetBkMode, SetStretchBltMode,
    SetTextColor, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, HALFTONE,
    HBITMAP, HBRUSH, HDC, HFONT, HPEN, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::SetScrollInfo;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, TrackMouseEvent, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_ESCAPE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowTextW, IsWindow, LoadCursorW,
    PostMessageW, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_HREDRAW,
    CS_VREDRAW, ES_CENTER, ES_NUMBER, GWLP_USERDATA, IDC_ARROW, IDC_HAND, MSG, SB_LINEDOWN,
    SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBTRACK, SB_VERT, SCROLLINFO, SIF_PAGE, SIF_POS,
    SIF_RANGE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_SHOW, WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETFONT, WM_VSCROLL,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *const std::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;
}

use crate::capture::screenshots_dir;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const ID_EDIT_MB: usize = 2001;

const HEADER_H: i32 = 86;
const CARD_H: i32 = 94;
const WIN_W: i32 = 500;
const WIN_H: i32 = 620;
const THUMB_W: i32 = 128;
const THUMB_H: i32 = 72;

#[derive(Clone, Copy, PartialEq, Eq)]
enum HoverTarget {
    None,
    SaveBtn,
    FolderBtn,
    ClearBtn,
    Card(usize),
    EditBtn(usize),
    DelBtn(usize),
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("snaply-snip.ini")))
        .unwrap_or_else(|| PathBuf::from("snaply-snip.ini"))
}

pub fn load_max_mb() -> u64 {
    let path = config_path();
    let Ok(text) = fs::read_to_string(path) else {
        return 0; // 0 = unlimited
    };
    for line in text.lines() {
        if let Some(val) = line.strip_prefix("max_mb=") {
            if let Ok(mb) = val.trim().parse::<u64>() {
                return mb;
            }
        }
    }
    0
}

pub fn save_max_mb(mb: u64) {
    let _ = fs::write(config_path(), format!("max_mb={}\n", mb));
}

/// Lịch sử chữ nằm riêng, không lẫn với ảnh trong Pictures\Screenshots
/// (thư mục đó hay được mở ra xem hoặc đồng bộ lên đám mây).
fn text_dir() -> Option<PathBuf> {
    crate::setup::data_dir().map(|d| d.join("Clipboard"))
}

/// Đúng dạng `Clip_YYYYMMDD_HHMMSS_mmm.txt` do phần mềm này tạo.
fn is_text_clip(name: &str) -> bool {
    let Some(stamp) = name.strip_prefix("Clip_").and_then(|n| n.strip_suffix(".txt")) else {
        return false;
    };
    stamp.len() == 19
        && stamp.bytes().enumerate().all(|(i, b)| match i {
            8 | 15 => b == b'_',
            _ => b.is_ascii_digit(),
        })
}

/// Bản 0.1.0 để file chữ chung với ảnh: chuyển sang thư mục riêng.
pub fn move_old_text_clips() {
    let (Some(dir), Ok(entries)) = (text_dir(), fs::read_dir(screenshots_dir())) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(is_text_clip) || fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let (from, to) = (entry.path(), dir.join(&name));
        if to.exists() {
            continue;
        }
        // Khác ổ đĩa thì không đổi tên được, phải chép rồi xoá.
        if fs::rename(&from, &to).is_err() && fs::copy(&from, &to).is_ok() {
            let _ = fs::remove_file(&from);
        }
    }
}

fn list_history_files() -> Vec<(PathBuf, u64, std::time::SystemTime)> {
    let mut items: Vec<(PathBuf, u64, std::time::SystemTime)> = [Some(screenshots_dir()), text_dir()]
        .into_iter()
        .flatten()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?;
            let is_img = name.starts_with("Snaply_") && name.ends_with(".png");
            let is_txt = is_text_clip(name);
            if is_img || is_txt {
                let meta = e.metadata().ok()?;
                let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                Some((path, meta.len(), mtime))
            } else {
                None
            }
        })
        .collect();
    // Sort newest-first by modification time, breaking ties by filename
    items.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.0.file_name().cmp(&a.0.file_name())));
    items
}

pub fn enforce_storage_limit() {
    let max_mb = load_max_mb();
    if max_mb == 0 {
        return;
    }
    let max_bytes = max_mb.saturating_mul(1024 * 1024);
    let mut files = list_history_files();
    // list_history_files is newest-first; reverse to delete oldest first
    files.reverse();

    let mut total: u64 = files.iter().map(|(_, sz, _)| *sz).sum();
    for (path, sz, _) in files.iter().take(files.len().saturating_sub(1)) {
        if total <= max_bytes {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total = total.saturating_sub(*sz);
        }
    }
}

unsafe fn clipboard_format(name: &str) -> u32 {
    RegisterClipboardFormatW(wide_null(name).as_ptr())
}

/// Trình quản lý mật khẩu và trình duyệt gắn các dấu này khi copy mật khẩu,
/// để báo rằng nội dung không được đưa vào lịch sử. Gọi khi clipboard đang mở.
unsafe fn clipboard_is_private() -> bool {
    for name in ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"] {
        if IsClipboardFormatAvailable(clipboard_format(name)) != 0 {
            return true;
        }
    }
    let format = clipboard_format("CanIncludeInClipboardHistory");
    if IsClipboardFormatAvailable(format) == 0 {
        return false;
    }
    // Giá trị DWORD: khác 0 là cho phép lưu. Không đọc được thì coi là không cho.
    let handle = GetClipboardData(format);
    if handle.is_null() || GlobalSize(handle) < 4 {
        return true;
    }
    let ptr = GlobalLock(handle) as *const u32;
    if ptr.is_null() {
        return true;
    }
    let allowed = ptr.read_unaligned() != 0;
    GlobalUnlock(handle);
    !allowed
}

pub fn capture_clipboard_text() {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return;
        }
        if OpenClipboard(null_mut()) == 0 {
            return;
        }
        if clipboard_is_private() {
            CloseClipboard();
            return;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let text = if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                GlobalUnlock(handle);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        CloseClipboard();

        let Some(text) = text else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }

        // Deduplicate if identical to the latest text clip
        for (path, _, _) in list_history_files().into_iter().take(5) {
            if path.extension().and_then(|e| e.to_str()) == Some("txt") {
                if let Ok(existing) = fs::read_to_string(&path) {
                    if existing == text {
                        return;
                    }
                }
                break;
            }
        }

        let Some(dir) = text_dir() else {
            return;
        };
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        let filename = format!(
            "Clip_{:04}{:02}{:02}_{:02}{:02}{:02}_{:03}.txt",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
        );
        if fs::write(dir.join(filename), text.as_bytes()).is_ok() {
            enforce_storage_limit();
        }
    }
}

pub fn copy_text_to_clipboard(text: &str) -> bool {
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            return false;
        }
        copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(hmem);

        if OpenClipboard(null_mut()) != 0 {
            EmptyClipboard();
            SetClipboardData(CF_UNICODETEXT, hmem);
            CloseClipboard();
            return true;
        }
        false
    }
}

pub(crate) fn decode_png_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let file = File::open(path).ok()?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for c in bytes.chunks_exact(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

pub fn copy_png_to_clipboard(path: &Path) -> bool {
    let Some((w, h, rgba)) = decode_png_rgba(path) else {
        return false;
    };
    unsafe {
        let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
        let row_bytes = (w as usize) * 4;
        let pixel_bytes = row_bytes * (h as usize);
        let hmem = GlobalAlloc(GMEM_MOVEABLE, header_size + pixel_bytes);
        if hmem.is_null() {
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            return false;
        }

        let header = BITMAPINFOHEADER {
            biSize: header_size as u32,
            biWidth: w as i32,
            biHeight: h as i32, // bottom-up for CF_DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: pixel_bytes as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        copy_nonoverlapping(&header as *const _ as *const u8, ptr, header_size);

        let dst = ptr.add(header_size);
        for row in 0..(h as usize) {
            let src_y = (h as usize - 1) - row;
            let src_row = &rgba[src_y * row_bytes..(src_y + 1) * row_bytes];
            let dst_row = std::slice::from_raw_parts_mut(dst.add(row * row_bytes), row_bytes);
            for (s, d) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
                d[0] = s[2]; // B
                d[1] = s[1]; // G
                d[2] = s[0]; // R
                d[3] = s[3]; // A
            }
        }
        GlobalUnlock(hmem);

        if OpenClipboard(null_mut()) != 0 {
            EmptyClipboard();
            SetClipboardData(CF_DIB, hmem);
            CloseClipboard();
            return true;
        }
        false
    }
}

/// Vị trí và cỡ ảnh khi thu vừa khung nhỏ: giữ tỉ lệ, canh giữa, không phóng to.
fn fit_thumb(w: u32, h: u32) -> (i32, i32, i32, i32) {
    let (w, h) = (w.max(1) as f64, h.max(1) as f64);
    let scale = (THUMB_W as f64 / w).min(THUMB_H as f64 / h).min(1.0);
    let tw = ((w * scale).round() as i32).clamp(1, THUMB_W);
    let th = ((h * scale).round() as i32).clamp(1, THUMB_H);
    ((THUMB_W - tw) / 2, (THUMB_H - th) / 2, tw, th)
}

unsafe fn create_thumb_bmp(hdc: HDC, path: &Path) -> Option<(HBITMAP, u32, u32)> {
    let (w, h, rgba) = decode_png_rgba(path)?;
    let bmi_src = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed()],
    };
    let mut src_bits: *mut std::ffi::c_void = null_mut();
    let src_bmp = CreateDIBSection(hdc, &bmi_src, DIB_RGB_COLORS, &mut src_bits, null_mut(), 0);
    if src_bmp.is_null() || src_bits.is_null() {
        return None;
    }
    let dst = std::slice::from_raw_parts_mut(src_bits as *mut u8, (w * h * 4) as usize);
    for (s, d) in rgba.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }

    let bmi_thumb = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: THUMB_W,
            biHeight: -THUMB_H,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed()],
    };
    let mut thumb_bits: *mut std::ffi::c_void = null_mut();
    let thumb_bmp =
        CreateDIBSection(hdc, &bmi_thumb, DIB_RGB_COLORS, &mut thumb_bits, null_mut(), 0);

    let src_dc = CreateCompatibleDC(hdc);
    let dst_dc = CreateCompatibleDC(hdc);
    SelectObject(src_dc, src_bmp as _);
    SelectObject(dst_dc, thumb_bmp as _);
    let frame = RECT { left: 0, top: 0, right: THUMB_W, bottom: THUMB_H };
    let frame_br = CreateSolidBrush(0x00201814);
    FillRect(dst_dc, &frame, frame_br);
    DeleteObject(frame_br as _);
    let (tx, ty, tw, th) = fit_thumb(w, h);
    SetStretchBltMode(dst_dc, HALFTONE as i32);
    StretchBlt(
        dst_dc,
        tx,
        ty,
        tw,
        th,
        src_dc,
        0,
        0,
        w as i32,
        h as i32,
        SRCCOPY,
    );
    DeleteDC(src_dc);
    DeleteDC(dst_dc);
    DeleteObject(src_bmp as _);

    Some((thumb_bmp, w, h))
}

enum ItemKind {
    Image {
        dims: Option<(u32, u32)>,
        thumb: Option<HBITMAP>,
    },
    Text {
        content: String,
    },
}

struct HistoryItem {
    path: PathBuf,
    name: String,
    size_bytes: u64,
    kind: ItemKind,
}

pub enum HistoryAction {
    None,
    Paste(PathBuf),
    Edit(PathBuf),
}

struct HistoryState {
    items: Vec<HistoryItem>,
    total_bytes: u64,
    max_mb: u64,
    scroll_y: i32,
    edit_hwnd: HWND,
    hover: HoverTarget,
    tracking_mouse: bool,
    font: HFONT,
    font_small: HFONT,
    bg_brush: HBRUSH,
    header_brush: HBRUSH,
    edit_bg_brush: HBRUSH,
    card_brush: HBRUSH,
    card_hover_brush: HBRUSH,
    edit_brush: HBRUSH,
    del_brush: HBRUSH,
    border_pen: HPEN,
    action: HistoryAction,
}

impl HistoryState {
    unsafe fn load_items(&mut self, hdc: HDC) {
        for it in &self.items {
            if let ItemKind::Image { thumb: Some(bmp), .. } = it.kind {
                DeleteObject(bmp as _);
            }
        }
        let files = list_history_files();
        self.total_bytes = files.iter().map(|(_, s, _)| *s).sum();
        let mut img_idx = 0usize;
        self.items = files
            .into_iter()
            .filter_map(|(path, size_bytes, _)| {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if name.ends_with(".png") {
                    let (thumb, dims) = if img_idx < 40 {
                        match create_thumb_bmp(hdc, &path) {
                            Some((bmp, w, h)) => (Some(bmp), Some((w, h))),
                            None => (None, None),
                        }
                    } else {
                        (None, None)
                    };
                    img_idx += 1;
                    Some(HistoryItem {
                        path,
                        name,
                        size_bytes,
                        kind: ItemKind::Image { dims, thumb },
                    })
                } else {
                    let content = fs::read_to_string(&path).ok()?;
                    Some(HistoryItem {
                        path,
                        name,
                        size_bytes,
                        kind: ItemKind::Text { content },
                    })
                }
            })
            .collect();
    }

    unsafe fn release(&mut self) {
        for it in &self.items {
            if let ItemKind::Image { thumb: Some(bmp), .. } = it.kind {
                DeleteObject(bmp as _);
            }
        }
        DeleteObject(self.font as _);
        DeleteObject(self.font_small as _);
        DeleteObject(self.bg_brush as _);
        DeleteObject(self.header_brush as _);
        DeleteObject(self.edit_bg_brush as _);
        DeleteObject(self.card_brush as _);
        DeleteObject(self.card_hover_brush as _);
        DeleteObject(self.edit_brush as _);
        DeleteObject(self.del_brush as _);
        DeleteObject(self.border_pen as _);
    }
}

pub fn open_history_window(prev_hwnd: HWND) -> HistoryAction {
    unsafe {
        let hinstance = GetModuleHandleW(null_mut());
        let class_name = wide_null("SnaplyHistoryWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(history_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: std::mem::size_of::<isize>() as i32,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let screen_dc = GetDC(null_mut());
        let font_name = wide_null("Segoe UI");
        let font = CreateFontW(17, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let font_small = CreateFontW(15, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());

        let mut state = Box::new(HistoryState {
            items: Vec::new(),
            total_bytes: 0,
            max_mb: load_max_mb(),
            scroll_y: 0,
            edit_hwnd: null_mut(),
            hover: HoverTarget::None,
            tracking_mouse: false,
            font,
            font_small,
            bg_brush: CreateSolidBrush(0x00201814),         // #141820
            header_brush: CreateSolidBrush(0x002C211B),     // #1B212C
            edit_bg_brush: CreateSolidBrush(0x00201814),    // #141820
            card_brush: CreateSolidBrush(0x00362922),       // #222936
            card_hover_brush: CreateSolidBrush(0x0044332A), // #2A3344
            edit_brush: CreateSolidBrush(0x008C5B1D),       // #1D5B8C
            del_brush: CreateSolidBrush(0x0032285C),        // #5C2832
            border_pen: CreatePen(PS_SOLID, 1, 0x004D3A2F as COLORREF),
            action: HistoryAction::None,
        });
        state.load_items(screen_dc);
        ReleaseDC(null_mut(), screen_dc);

        let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let wx = pt.x.clamp(vx + 8, (vx + vw - WIN_W - 8).max(vx + 8));
        let wy = pt.y.clamp(vy + 8, (vy + vh - WIN_H - 48).max(vy + 8));

        let title = wide_null("SnapSnip Rust (Win + V) — Lưu không giới hạn");
        let state_ptr: *mut HistoryState = &mut *state;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VSCROLL,
            wx,
            wy,
            WIN_W,
            WIN_H,
            null_mut(),
            null_mut(),
            hinstance,
            state_ptr as *const _,
        );
        if hwnd.is_null() {
            state.release();
            return HistoryAction::None;
        }

        // Enable Windows 10/11 immersive dark titlebar & rounded corners
        let dark_mode: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            20, // DWMWA_USE_IMMERSIVE_DARK_MODE
            &dark_mode as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let corner_round: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            33, // DWMWA_WINDOW_CORNER_PREFERENCE
            &corner_round as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if IsWindow(hwnd) == 0 {
                break;
            }
        }

        let action = std::mem::replace(&mut state.action, HistoryAction::None);
        state.release();

        if matches!(action, HistoryAction::Paste(_)) {
            paste_to_window(prev_hwnd);
        }
        action
    }
}

pub(crate) unsafe fn paste_to_window(prev_hwnd: HWND) {
    if !prev_hwnd.is_null() && IsWindow(prev_hwnd) != 0 {
        SetForegroundWindow(prev_hwnd);
        std::thread::sleep(std::time::Duration::from_millis(60));
        send_ctrl_v();
    }
}

unsafe fn send_ctrl_v() {
    let make_key = |vk: u16, flags: u32| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make_key(VK_CONTROL, 0),
        make_key(b'V' as u16, 0),
        make_key(b'V' as u16, KEYEVENTF_KEYUP),
        make_key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
}

unsafe fn update_scrollbar(hwnd: HWND, state: &mut HistoryState) {
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let view_h = (rc.bottom - HEADER_H).max(1);
    let content_h = (state.items.len() as i32) * CARD_H;
    let max_scroll = (content_h - view_h).max(0);
    state.scroll_y = state.scroll_y.clamp(0, max_scroll);

    let si = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
        nMin: 0,
        nMax: content_h.max(view_h),
        nPage: view_h as u32,
        nPos: state.scroll_y,
        nTrackPos: 0,
    };
    SetScrollInfo(hwnd, SB_VERT, &si, 1);
}

unsafe fn draw_pill(
    hdc: HDC,
    rc: RECT,
    fill: COLORREF,
    border: COLORREF,
    radius: i32,
) {
    let br = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_b = SelectObject(hdc, br as _);
    let old_p = SelectObject(hdc, pen as _);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, old_p);
    SelectObject(hdc, old_b);
    DeleteObject(pen as _);
    DeleteObject(br as _);
}

unsafe fn hit_test_history(hwnd: HWND, state: &HistoryState, x: i32, y: i32) -> HoverTarget {
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    if y >= 10 && y <= 40 {
        if x >= 216 && x <= 274 {
            return HoverTarget::SaveBtn;
        } else if x >= 282 && x <= 376 {
            return HoverTarget::FolderBtn;
        } else if x >= 384 && x <= rc.right - 12 {
            return HoverTarget::ClearBtn;
        }
    }
    if y >= HEADER_H {
        let rel_y = y - HEADER_H + state.scroll_y;
        let idx = (rel_y / CARD_H) as usize;
        let in_card_y = rel_y % CARD_H;
        if idx < state.items.len() && in_card_y < CARD_H - 8 && x >= 12 && x <= rc.right - 12 {
            let btn_top = 26;
            let btn_bot = 58;
            if in_card_y >= btn_top && in_card_y <= btn_bot {
                if x >= rc.right - 66 && x <= rc.right - 20 {
                    return HoverTarget::DelBtn(idx);
                }
                if matches!(state.items[idx].kind, ItemKind::Image { .. })
                    && x >= rc.right - 138
                    && x <= rc.right - 72
                {
                    return HoverTarget::EditBtn(idx);
                }
            }
            return HoverTarget::Card(idx);
        }
    }
    HoverTarget::None
}

unsafe extern "system" fn history_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        let state_ptr = cs.lpCreateParams as *mut HistoryState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let state = &mut *state_ptr;

        let hinstance = GetModuleHandleW(null_mut());
        let edit_cls = wide_null("EDIT");
        let mb_str = wide_null(&state.max_mb.to_string());

        let edit_hwnd = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            mb_str.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | ES_NUMBER as u32 | ES_CENTER as u32,
            148,
            12,
            60,
            26,
            hwnd,
            ID_EDIT_MB as _,
            hinstance,
            null_mut(),
        );
        SendMessageW(edit_hwnd, WM_SETFONT, state.font as usize, 1);
        state.edit_hwnd = edit_hwnd;

        update_scrollbar(hwnd, state);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HistoryState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, 0x00FFFFFF);
            SetBkColor(hdc, 0x00201814);
            state.edit_bg_brush as isize
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE as usize {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_COMMAND => 0,
        WM_MOUSEMOVE => {
            if !state.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                state.tracking_mouse = true;
            }
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let next_hover = hit_test_history(hwnd, state, x, y);
            SetCursor(LoadCursorW(
                null_mut(),
                if next_hover != HoverTarget::None {
                    IDC_HAND
                } else {
                    IDC_ARROW
                },
            ));
            if next_hover != state.hover {
                state.hover = next_hover;
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse = false;
            if state.hover != HoverTarget::None {
                state.hover = HoverTarget::None;
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as i16) as i32;
            state.scroll_y -= (delta / 120) * 60;
            update_scrollbar(hwnd, state);
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_VSCROLL => {
            let action = (wparam & 0xFFFF) as i32;
            match action {
                x if x == SB_LINEUP as i32 => state.scroll_y -= 40,
                x if x == SB_LINEDOWN as i32 => state.scroll_y += 40,
                x if x == SB_PAGEUP as i32 => state.scroll_y -= 240,
                x if x == SB_PAGEDOWN as i32 => state.scroll_y += 240,
                x if x == SB_THUMBTRACK as i32 => {
                    state.scroll_y = ((wparam >> 16) & 0xFFFF) as i32;
                }
                _ => {}
            }
            update_scrollbar(hwnd, state);
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            match hit_test_history(hwnd, state, x, y) {
                HoverTarget::SaveBtn => {
                    let mut buf = [0u16; 32];
                    let len = GetWindowTextW(state.edit_hwnd, buf.as_mut_ptr(), buf.len() as i32);
                    let txt = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
                    if let Ok(mb) = txt.trim().parse::<u64>() {
                        state.max_mb = mb;
                        save_max_mb(mb);
                        enforce_storage_limit();
                        let hdc = GetDC(hwnd);
                        state.load_items(hdc);
                        ReleaseDC(hwnd, hdc);
                        update_scrollbar(hwnd, state);
                        let new_txt = wide_null(&mb.to_string());
                        SetWindowTextW(state.edit_hwnd, new_txt.as_ptr());
                        InvalidateRect(hwnd, null_mut(), 0);
                    }
                }
                HoverTarget::FolderBtn => {
                    let dir = screenshots_dir();
                    let _ = fs::create_dir_all(&dir);
                    let verb = wide_null("open");
                    let path_w = wide_null(&dir.to_string_lossy());
                    ShellExecuteW(
                        null_mut(),
                        verb.as_ptr(),
                        path_w.as_ptr(),
                        null_mut(),
                        null_mut(),
                        1,
                    );
                }
                HoverTarget::ClearBtn => {
                    for (path, _, _) in list_history_files() {
                        let _ = fs::remove_file(path);
                    }
                    if OpenClipboard(null_mut()) != 0 {
                        EmptyClipboard();
                        CloseClipboard();
                    }
                    let hdc = GetDC(hwnd);
                    state.load_items(hdc);
                    ReleaseDC(hwnd, hdc);
                    update_scrollbar(hwnd, state);
                    InvalidateRect(hwnd, null_mut(), 0);
                }
                HoverTarget::DelBtn(idx) => {
                    let path = state.items[idx].path.clone();
                    let _ = fs::remove_file(&path);
                    let hdc = GetDC(hwnd);
                    state.load_items(hdc);
                    ReleaseDC(hwnd, hdc);
                    update_scrollbar(hwnd, state);
                    InvalidateRect(hwnd, null_mut(), 0);
                }
                HoverTarget::EditBtn(idx) => {
                    let path = state.items[idx].path.clone();
                    state.action = HistoryAction::Edit(path);
                    DestroyWindow(hwnd);
                }
                HoverTarget::Card(idx) => {
                    let path = state.items[idx].path.clone();
                    let ok = match &state.items[idx].kind {
                        ItemKind::Image { .. } => copy_png_to_clipboard(&path),
                        ItemKind::Text { content } => copy_text_to_clipboard(content),
                    };
                    if ok {
                        state.action = HistoryAction::Paste(path);
                    }
                    DestroyWindow(hwnd);
                }
                HoverTarget::None => {}
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);

            FillRect(hdc, &rc, state.bg_brush);
            let header_rc = RECT {
                left: 0,
                top: 0,
                right: rc.right,
                bottom: HEADER_H - 6,
            };
            FillRect(hdc, &header_rc, state.header_brush);
            let div_rc = RECT {
                left: 0,
                top: HEADER_H - 6,
                right: rc.right,
                bottom: HEADER_H - 5,
            };
            let div_br = CreateSolidBrush(0x0042332A);
            FillRect(hdc, &div_rc, div_br);
            DeleteObject(div_br as _);

            SetBkMode(hdc, TRANSPARENT as i32);

            let old_font = SelectObject(hdc, state.font as _);
            SetTextColor(hdc, 0x00E8ECEF);
            let mut lbl_rc = RECT {
                left: 12,
                top: 12,
                right: 146,
                bottom: 38,
            };
            let mut lbl = wide_null("Giới hạn (MB,0=∞):");
            DrawTextW(hdc, lbl.as_mut_ptr(), -1, &mut lbl_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

            // Top pill buttons: Lưu, Thư mục, Xóa hết
            let top_btns = [
                (
                    RECT { left: 216, top: 10, right: 274, bottom: 38 },
                    "Lưu",
                    if state.hover == HoverTarget::SaveBtn { 0x00C88A00 } else { 0x009E6B00 },
                    0x00D8A020,
                ),
                (
                    RECT { left: 282, top: 10, right: 376, bottom: 38 },
                    "Thư mục",
                    if state.hover == HoverTarget::FolderBtn { 0x0048392E } else { 0x00382B23 },
                    0x005C493C,
                ),
                (
                    RECT { left: 384, top: 10, right: rc.right - 12, bottom: 38 },
                    "Xóa hết",
                    if state.hover == HoverTarget::ClearBtn { 0x0044348C } else { 0x0032285C },
                    0x0055409E,
                ),
            ];
            SelectObject(hdc, state.font_small as _);
            for (mut brc, txt, fill, border) in top_btns {
                draw_pill(hdc, brc, fill, border, 8);
                SetTextColor(hdc, 0x00FFFFFF);
                let mut w = wide_null(txt);
                DrawTextW(
                    hdc,
                    w.as_mut_ptr(),
                    -1,
                    &mut brc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }

            // Stats line
            SetTextColor(hdc, 0x00B8A89A);
            let total_mb = (state.total_bytes as f64) / (1024.0 * 1024.0);
            let limit_txt = if state.max_mb == 0 {
                "Không giới hạn".to_string()
            } else {
                format!("{} MB", state.max_mb)
            };
            let img_count = state
                .items
                .iter()
                .filter(|i| matches!(i.kind, ItemKind::Image { .. }))
                .count();
            let txt_count = state.items.len() - img_count;
            let stats = format!(
                "{} ảnh • {} chữ ({:.2} MB / {}) — Bấm để dán ngay",
                img_count, txt_count, total_mb, limit_txt
            );
            let mut stats_rc = RECT {
                left: 12,
                top: 46,
                right: rc.right - 12,
                bottom: 72,
            };
            let mut stats_w = wide_null(&stats);
            DrawTextW(
                hdc,
                stats_w.as_mut_ptr(),
                -1,
                &mut stats_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            // Cards: chỉ vẽ dưới thanh đầu, để thẻ đang cuộn không đè lên dòng thống kê
            IntersectClipRect(hdc, 0, HEADER_H - 5, rc.right, rc.bottom);
            let mem_dc = CreateCompatibleDC(hdc);
            for (i, item) in state.items.iter_mut().enumerate() {
                let top = HEADER_H + (i as i32) * CARD_H - state.scroll_y;
                let bottom = top + CARD_H - 8;
                if bottom < HEADER_H || top > rc.bottom {
                    continue;
                }
                let is_hovered = matches!(
                    state.hover,
                    HoverTarget::Card(idx) | HoverTarget::EditBtn(idx) | HoverTarget::DelBtn(idx) if idx == i
                );
                let card_rc = RECT {
                    left: 12,
                    top,
                    right: rc.right - 12,
                    bottom,
                };
                draw_pill(
                    hdc,
                    card_rc,
                    if is_hovered { 0x0044332A } else { 0x00362922 },
                    if is_hovered { 0x00D8B400 } else { 0x004D3A2F },
                    10,
                );

                match &mut item.kind {
                    ItemKind::Image { dims, thumb } => {
                        if thumb.is_none() {
                            if let Some((bmp, w, h)) = create_thumb_bmp(hdc, &item.path) {
                                *thumb = Some(bmp);
                                *dims = Some((w, h));
                            }
                        }
                        if let Some(bmp) = *thumb {
                            SelectObject(mem_dc, bmp as _);
                            BitBlt(hdc, 22, top + 7, THUMB_W, THUMB_H, mem_dc, 0, 0, SRCCOPY);
                        }

                        SelectObject(hdc, state.font as _);
                        SetTextColor(hdc, 0x00F8FAFC);
                        let mut name_rc = RECT {
                            left: 162,
                            top: top + 14,
                            right: rc.right - 144,
                            bottom: top + 40,
                        };
                        let mut name_w = wide_null(&item.name);
                        DrawTextW(
                            hdc,
                            name_w.as_mut_ptr(),
                            -1,
                            &mut name_rc,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );

                        SelectObject(hdc, state.font_small as _);
                        SetTextColor(hdc, 0x00B8A89A);
                        let kb = (item.size_bytes as f64) / 1024.0;
                        let dims_txt = match *dims {
                            Some((w, h)) => format!("{}×{} px • {:.0} KB", w, h, kb),
                            None => format!("{:.0} KB", kb),
                        };
                        let mut info_rc = RECT {
                            left: 162,
                            top: top + 42,
                            right: rc.right - 144,
                            bottom: top + 66,
                        };
                        let mut info_w = wide_null(&dims_txt);
                        DrawTextW(
                            hdc,
                            info_w.as_mut_ptr(),
                            -1,
                            &mut info_rc,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                        );

                        let mut edit_rc = RECT {
                            left: rc.right - 138,
                            top: top + 26,
                            right: rc.right - 72,
                            bottom: top + 58,
                        };
                        draw_pill(
                            hdc,
                            edit_rc,
                            if state.hover == HoverTarget::EditBtn(i) { 0x00B07325 } else { 0x008C5B1D },
                            0x00D89030,
                            8,
                        );
                        SetTextColor(hdc, 0x00FFFFFF);
                        let mut edit_w = wide_null("Vẽ/Sửa");
                        DrawTextW(
                            hdc,
                            edit_w.as_mut_ptr(),
                            -1,
                            &mut edit_rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                    ItemKind::Text { content } => {
                        let mut badge_rc = RECT {
                            left: 22,
                            top: top + 14,
                            right: 72,
                            bottom: top + 36,
                        };
                        draw_pill(hdc, badge_rc, 0x00142833, 0x00306080, 6);

                        SelectObject(hdc, state.font_small as _);
                        SetTextColor(hdc, 0x004FC8FF);
                        let mut btxt = wide_null("CHỮ");
                        DrawTextW(
                            hdc,
                            btxt.as_mut_ptr(),
                            -1,
                            &mut badge_rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );

                        SelectObject(hdc, state.font as _);
                        SetTextColor(hdc, 0x00F1F5F9);
                        let preview: String = content.chars().take(240).collect();
                        let mut txt_rc = RECT {
                            left: 84,
                            top: top + 12,
                            right: rc.right - 74,
                            bottom: bottom - 10,
                        };
                        let mut txt_w = wide_null(&preview);
                        DrawTextW(
                            hdc,
                            txt_w.as_mut_ptr(),
                            -1,
                            &mut txt_rc,
                            DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
                        );
                    }
                }

                let mut del_rc = RECT {
                    left: rc.right - 66,
                    top: top + 26,
                    right: rc.right - 20,
                    bottom: top + 58,
                };
                draw_pill(
                    hdc,
                    del_rc,
                    if state.hover == HoverTarget::DelBtn(i) { 0x0044348C } else { 0x0032285C },
                    0x0055409E,
                    8,
                );
                SelectObject(hdc, state.font_small as _);
                SetTextColor(hdc, 0x00FFFFFF);
                let mut del_w = wide_null("Xóa");
                DrawTextW(
                    hdc,
                    del_w.as_mut_ptr(),
                    -1,
                    &mut del_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            DeleteDC(mem_dc);
            SelectObject(hdc, old_font);

            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            PostMessageW(hwnd, 0, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_keeps_ratio_and_stays_inside() {
        assert_eq!(fit_thumb(1920, 1080), (0, 0, 128, 72));
        assert_eq!(fit_thumb(649, 693), (30, 0, 67, 72));
        assert_eq!(fit_thumb(40, 20), (44, 26, 40, 20));
        for (w, h) in [(4000, 10), (10, 4000), (1, 1), (0, 0)] {
            let (x, y, tw, th) = fit_thumb(w, h);
            assert!(x >= 0 && y >= 0 && tw >= 1 && th >= 1);
            assert!(x + tw <= THUMB_W && y + th <= THUMB_H);
        }
    }
}
