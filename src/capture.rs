use std::fs::{self, File};
use std::io::BufWriter;
use std::path::PathBuf;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::slice;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GdiFlush,
    GetDC, GetStockObject, IntersectClipRect, InvalidateRect, LineTo, MoveToEx, Polygon,
    Rectangle, ReleaseDC, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, DT_CALCRECT,
    DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_TOP, DT_VCENTER, HBITMAP, HBRUSH, HDC,
    HFONT, HPEN, NULL_BRUSH, OPAQUE, PAINTSTRUCT, PS_DASH, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_CONTROL, VK_DELETE, VK_ESCAPE, VK_RETURN,
    VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, IsWindow, LoadCursorW, PostMessageW, RegisterClassExW,
    SetCursor, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TranslateMessage, CREATESTRUCTW,
    CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_CROSS, IDC_HAND, IDC_SIZEALL,
    IDC_SIZENWSE, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_SHOW, WM_CHAR, WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_RBUTTONUP, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CF_DIB: u32 = 8;

const PALETTE: [COLORREF; 5] = [
    0x002222FF, // Red (BGR)
    0x0000DDFF, // Yellow
    0x0033CC33, // Green
    0x00FF9900, // Blue/Cyan
    0x00FFFFFF, // White
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Selecting,
    Annotating,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Rect,
    Ellipse,
    Arrow,
    Pen,
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextDrag {
    None,
    Move { offset_x: i32, offset_y: i32 },
    Resize { start_y: i32, start_size: i32 },
}

#[derive(Clone)]
enum Shape {
    Rect {
        a: POINT,
        b: POINT,
        color: COLORREF,
        filled: bool,
    },
    Ellipse {
        a: POINT,
        b: POINT,
        color: COLORREF,
        filled: bool,
    },
    Arrow {
        a: POINT,
        b: POINT,
        color: COLORREF,
        filled: bool,
    },
    Pen {
        pts: Vec<POINT>,
        color: COLORREF,
    },
    Text {
        pos: POINT,
        text: String,
        font_size: i32,
        color: COLORREF,
    },
}

struct OverlayState {
    width: i32,
    height: i32,
    bg_dc: HDC,
    bg_bmp: HBITMAP,
    bg_bits: *mut u8,
    dim_dc: HDC,
    dim_bmp: HBITMAP,
    paint_dc: HDC,
    paint_bmp: HBITMAP,
    phase: Phase,
    dragging: bool,
    start: POINT,
    current: POINT,
    sel_rect: Option<RECT>,
    confirmed: bool,
    tool: Tool,
    filled: bool,
    color_idx: usize,
    shapes: Vec<Shape>,
    active_shape: Option<Shape>,
    editing_text_idx: Option<usize>,
    text_drag: TextDrag,
    hovered_tb_btn: Option<usize>,
    font: HFONT,
    border_pen: HPEN,
}

impl OverlayState {
    unsafe fn release_gdi(&mut self) {
        if !self.bg_dc.is_null() {
            DeleteDC(self.bg_dc);
        }
        if !self.bg_bmp.is_null() {
            DeleteObject(self.bg_bmp as _);
        }
        if !self.dim_dc.is_null() {
            DeleteDC(self.dim_dc);
        }
        if !self.dim_bmp.is_null() {
            DeleteObject(self.dim_bmp as _);
        }
        if !self.paint_dc.is_null() {
            DeleteDC(self.paint_dc);
        }
        if !self.paint_bmp.is_null() {
            DeleteObject(self.paint_bmp as _);
        }
        if !self.font.is_null() {
            DeleteObject(self.font as _);
        }
        if !self.border_pen.is_null() {
            DeleteObject(self.border_pen as _);
        }
    }

    fn current_color(&self) -> COLORREF {
        PALETTE[self.color_idx % PALETTE.len()]
    }

    fn toolbar_rect(&self) -> Option<RECT> {
        let r = self.sel_rect?;
        let tb_w = 820;
        let tb_h = 40;
        let center_x = (r.left + r.right) / 2 - tb_w / 2;
        let left = center_x.clamp(8, (self.width - tb_w - 8).max(8));
        let top = if r.bottom + tb_h + 14 <= self.height {
            r.bottom + 10
        } else if r.top - tb_h - 14 >= 0 {
            r.top - tb_h - 10
        } else {
            (self.height - tb_h - 10).max(8)
        };
        Some(RECT {
            left,
            top,
            right: left + tb_w,
            bottom: top + tb_h,
        })
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn normalized_rect(a: POINT, b: POINT) -> RECT {
    RECT {
        left: a.x.min(b.x),
        top: a.y.min(b.y),
        right: a.x.max(b.x),
        bottom: a.y.max(b.y),
    }
}

fn pt_in_rect(pt: POINT, r: RECT) -> bool {
    pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom
}

unsafe fn create_top_down_dib(hdc: HDC, width: i32, height: i32) -> (HBITMAP, *mut u8) {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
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
    let mut bits: *mut std::ffi::c_void = null_mut();
    let bmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (bmp, bits as *mut u8)
}

pub fn screenshots_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Pictures").join("Screenshots")
}

unsafe fn draw_shape(hdc: HDC, shape: &Shape) {
    match shape {
        Shape::Rect {
            a,
            b,
            color,
            filled,
        } => {
            let r = normalized_rect(*a, *b);
            let pen = CreatePen(PS_SOLID, 3, *color);
            let old_pen = SelectObject(hdc, pen as _);
            let brush: HBRUSH = if *filled {
                CreateSolidBrush(*color)
            } else {
                GetStockObject(NULL_BRUSH) as HBRUSH
            };
            let old_brush = SelectObject(hdc, brush as _);
            Rectangle(hdc, r.left, r.top, r.right, r.bottom);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            if *filled {
                DeleteObject(brush as _);
            }
            DeleteObject(pen as _);
        }
        Shape::Ellipse {
            a,
            b,
            color,
            filled,
        } => {
            let r = normalized_rect(*a, *b);
            let pen = CreatePen(PS_SOLID, 3, *color);
            let old_pen = SelectObject(hdc, pen as _);
            let brush: HBRUSH = if *filled {
                CreateSolidBrush(*color)
            } else {
                GetStockObject(NULL_BRUSH) as HBRUSH
            };
            let old_brush = SelectObject(hdc, brush as _);
            Ellipse(hdc, r.left, r.top, r.right, r.bottom);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            if *filled {
                DeleteObject(brush as _);
            }
            DeleteObject(pen as _);
        }
        Shape::Arrow {
            a,
            b,
            color,
            filled,
        } => {
            let dx = (b.x - a.x) as f64;
            let dy = (b.y - a.y) as f64;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 2.0 {
                return;
            }
            let pen = CreatePen(PS_SOLID, 3, *color);
            let old_pen = SelectObject(hdc, pen as _);

            let angle = dy.atan2(dx);
            let head_len = 16.0_f64.min(len * 0.45);
            let head_ang = 0.48_f64;

            let p1 = POINT {
                x: (b.x as f64 - head_len * (angle - head_ang).cos()).round() as i32,
                y: (b.y as f64 - head_len * (angle - head_ang).sin()).round() as i32,
            };
            let p2 = POINT {
                x: (b.x as f64 - head_len * (angle + head_ang).cos()).round() as i32,
                y: (b.y as f64 - head_len * (angle + head_ang).sin()).round() as i32,
            };
            let mid = POINT {
                x: (p1.x + p2.x) / 2,
                y: (p1.y + p2.y) / 2,
            };

            MoveToEx(hdc, a.x, a.y, null_mut());
            LineTo(hdc, mid.x, mid.y);

            let tri = [*b, p1, p2];
            let brush: HBRUSH = if *filled {
                CreateSolidBrush(*color)
            } else {
                GetStockObject(NULL_BRUSH) as HBRUSH
            };
            let old_brush = SelectObject(hdc, brush as _);
            Polygon(hdc, tri.as_ptr(), 3);
            SelectObject(hdc, old_brush);
            if *filled {
                DeleteObject(brush as _);
            }
            SelectObject(hdc, old_pen);
            DeleteObject(pen as _);
        }
        Shape::Pen { pts, color } => {
            if pts.len() < 2 {
                return;
            }
            let pen = CreatePen(PS_SOLID, 3, *color);
            let old_pen = SelectObject(hdc, pen as _);
            MoveToEx(hdc, pts[0].x, pts[0].y, null_mut());
            for p in &pts[1..] {
                LineTo(hdc, p.x, p.y);
            }
            SelectObject(hdc, old_pen);
            DeleteObject(pen as _);
        }
        Shape::Text {
            pos,
            text,
            font_size,
            color,
        } => {
            let display = if text.is_empty() { " " } else { text.as_str() };
            let font_name = wide_null("Segoe UI");
            let f = CreateFontW(
                *font_size,
                0,
                0,
                0,
                700,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                font_name.as_ptr(),
            );
            let old_font = SelectObject(hdc, f as _);
            SetBkMode(hdc, TRANSPARENT as i32);
            SetTextColor(hdc, *color);
            let mut wtxt = wide_null(display);
            let mut rc = RECT {
                left: pos.x,
                top: pos.y,
                right: pos.x + 2000,
                bottom: pos.y + 500,
            };
            DrawTextW(
                hdc,
                wtxt.as_mut_ptr(),
                -1,
                &mut rc,
                DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font);
            DeleteObject(f as _);
        }
    }
}

unsafe fn text_bounds(hdc: HDC, pos: POINT, text: &str, font_size: i32) -> RECT {
    let display = if text.is_empty() { "Chữ" } else { text };
    let font_name = wide_null("Segoe UI");
    let f = CreateFontW(
        font_size,
        0,
        0,
        0,
        700,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        font_name.as_ptr(),
    );
    let old_font = SelectObject(hdc, f as _);
    let mut wtxt = wide_null(display);
    let mut rc = RECT {
        left: pos.x,
        top: pos.y,
        right: pos.x + 2000,
        bottom: pos.y + 500,
    };
    DrawTextW(
        hdc,
        wtxt.as_mut_ptr(),
        -1,
        &mut rc,
        DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT,
    );
    SelectObject(hdc, old_font);
    DeleteObject(f as _);
    RECT {
        left: (rc.left - 4),
        top: (rc.top - 2),
        right: (rc.right + 8).max(rc.left + 28),
        bottom: (rc.bottom + 2).max(rc.top + font_size + 4),
    }
}

/// Captures the screen via a fullscreen overlay with quick annotation tools,
/// copies the selection to Clipboard, and saves a PNG to `Pictures\Screenshots`.
pub fn run_capture() -> Option<(i32, i32, PathBuf)> {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if width <= 0 || height <= 0 {
            return None;
        }

        let screen_dc = GetDC(null_mut());
        let bg_dc = CreateCompatibleDC(screen_dc);
        let (bg_bmp, bg_bits) = create_top_down_dib(screen_dc, width, height);
        SelectObject(bg_dc, bg_bmp as _);
        BitBlt(
            bg_dc,
            0,
            0,
            width,
            height,
            screen_dc,
            vx,
            vy,
            SRCCOPY | CAPTUREBLT,
        );

        let dim_dc = CreateCompatibleDC(screen_dc);
        let (dim_bmp, dim_bits) = create_top_down_dib(screen_dc, width, height);
        SelectObject(dim_dc, dim_bmp as _);

        let total_bytes = (width as usize) * (height as usize) * 4;
        if !bg_bits.is_null() && !dim_bits.is_null() {
            let src = slice::from_raw_parts(bg_bits, total_bytes);
            let dst = slice::from_raw_parts_mut(dim_bits, total_bytes);
            for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[0] >> 1;
                d[1] = s[1] >> 1;
                d[2] = s[2] >> 1;
                d[3] = 255;
            }
        }

        let paint_dc = CreateCompatibleDC(screen_dc);
        let (paint_bmp, _) = create_top_down_dib(screen_dc, width, height);
        SelectObject(paint_dc, paint_bmp as _);
        ReleaseDC(null_mut(), screen_dc);

        let font_name = wide_null("Segoe UI");
        let font = CreateFontW(16, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let border_pen = CreatePen(PS_SOLID, 2, 0x00FFAE00 as COLORREF);

        let mut state = Box::new(OverlayState {
            width,
            height,
            bg_dc,
            bg_bmp,
            bg_bits,
            dim_dc,
            dim_bmp,
            paint_dc,
            paint_bmp,
            phase: Phase::Selecting,
            dragging: false,
            start: POINT { x: 0, y: 0 },
            current: POINT { x: 0, y: 0 },
            sel_rect: None,
            confirmed: false,
            tool: Tool::Rect,
            filled: false,
            color_idx: 0,
            shapes: Vec::new(),
            active_shape: None,
            editing_text_idx: None,
            text_drag: TextDrag::None,
            hovered_tb_btn: None,
            font,
            border_pen,
        });

        let hinstance = GetModuleHandleW(null_mut());
        let class_name = wide_null("SnaplySnipOverlay");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: std::mem::size_of::<isize>() as i32,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let state_ptr: *mut OverlayState = &mut *state;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            class_name.as_ptr(),
            WS_POPUP,
            vx,
            vy,
            width,
            height,
            null_mut(),
            null_mut(),
            hinstance,
            state_ptr as *const _,
        );

        if hwnd.is_null() {
            state.release_gdi();
            return None;
        }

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

        let out = if state.confirmed {
            if let Some(rect) = state.sel_rect {
                let sw = rect.right - rect.left;
                let sh = rect.bottom - rect.top;
                if sw >= 4 && sh >= 4 && !state.bg_bits.is_null() {
                    // Render all annotations directly into bg_dc (clipped to sel_rect)
                    let saved = SaveDC(state.bg_dc);
                    IntersectClipRect(state.bg_dc, rect.left, rect.top, rect.right, rect.bottom);
                    for s in &state.shapes {
                        draw_shape(state.bg_dc, s);
                    }
                    RestoreDC(state.bg_dc, saved);
                    GdiFlush();

                    copy_region_to_clipboard(state.bg_bits, state.width, rect.left, rect.top, sw, sh);
                    let path = save_region_png(state.bg_bits, state.width, rect.left, rect.top, sw, sh);
                    if path.is_some() {
                        crate::history::enforce_storage_limit();
                    }
                    path.map(|p| (sw, sh, p))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        state.release_gdi();
        out
    }
}

unsafe fn draw_round_box(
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

fn tb_button_index(rel_x: i32) -> Option<usize> {
    let ranges = [
        (8, 104),
        (108, 184),
        (188, 282),
        (286, 356),
        (360, 436),
        (440, 536),
        (540, 634),
        (638, 724),
        (728, 812),
    ];
    ranges
        .iter()
        .position(|&(x0, x1)| rel_x >= x0 && rel_x <= x1)
}

unsafe fn handle_toolbar_click(hwnd: HWND, state: &mut OverlayState, pt: POINT, tb: RECT) {
    let rel_x = pt.x - tb.left;
    // Commit active text editing when clicking another tool
    state.editing_text_idx = None;
    state.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text.is_empty()));

    // 9 buttons across 820px
    if rel_x < 106 {
        state.tool = Tool::Rect;
    } else if rel_x < 186 {
        state.tool = Tool::Ellipse;
    } else if rel_x < 284 {
        state.tool = Tool::Arrow;
    } else if rel_x < 358 {
        state.tool = Tool::Pen;
    } else if rel_x < 438 {
        state.tool = Tool::Text;
    } else if rel_x < 538 {
        state.filled = !state.filled;
    } else if rel_x < 636 {
        state.color_idx = (state.color_idx + 1) % PALETTE.len();
    } else if rel_x < 726 {
        state.shapes.pop();
    } else {
        state.confirmed = true;
        DestroyWindow(hwnd);
        return;
    }
    InvalidateRect(hwnd, null_mut(), 0);
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_CHAR => {
            if state.phase == Phase::Annotating {
                if let Some(idx) = state.editing_text_idx {
                    if let Some(Shape::Text { text, .. }) = state.shapes.get_mut(idx) {
                        if let Some(ch) = char::from_u32(wparam as u32) {
                            if ch == '\x08' {
                                text.pop();
                            } else if !ch.is_control() {
                                text.push(ch);
                            }
                            InvalidateRect(hwnd, null_mut(), 0);
                        }
                    }
                }
            }
            0
        }
        WM_KEYDOWN => {
            let vk = wparam as u32;
            let ctrl = GetAsyncKeyState(VK_CONTROL as i32) < 0;

            if let Some(idx) = state.editing_text_idx {
                if vk == VK_RETURN as u32 || vk == VK_ESCAPE as u32 {
                    state.editing_text_idx = None;
                    state.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text.is_empty()));
                    InvalidateRect(hwnd, null_mut(), 0);
                    return 0;
                } else if vk == VK_DELETE as u32 {
                    if idx < state.shapes.len() {
                        state.shapes.remove(idx);
                    }
                    state.editing_text_idx = None;
                    InvalidateRect(hwnd, null_mut(), 0);
                    return 0;
                } else if vk == b'Z' as u32 && ctrl {
                    state.shapes.pop();
                    state.editing_text_idx = None;
                    InvalidateRect(hwnd, null_mut(), 0);
                    return 0;
                }
                return 0; // Let TranslateMessage -> WM_CHAR handle typing
            }

            if vk == VK_ESCAPE as u32 {
                state.confirmed = false;
                DestroyWindow(hwnd);
            } else if state.phase == Phase::Annotating {
                match vk {
                    x if x == VK_RETURN as u32 || x == VK_SPACE as u32 => {
                        state.confirmed = true;
                        DestroyWindow(hwnd);
                    }
                    x if x == b'R' as u32 || x == b'1' as u32 => state.tool = Tool::Rect,
                    x if x == b'O' as u32 || x == b'2' as u32 => state.tool = Tool::Ellipse,
                    x if x == b'A' as u32 || x == b'3' as u32 => state.tool = Tool::Arrow,
                    x if x == b'P' as u32 || x == b'4' as u32 => state.tool = Tool::Pen,
                    x if x == b'T' as u32 || x == b'5' as u32 => state.tool = Tool::Text,
                    x if x == b'F' as u32 => state.filled = !state.filled,
                    x if x == b'C' as u32 && !ctrl => {
                        state.color_idx = (state.color_idx + 1) % PALETTE.len();
                    }
                    x if x == b'C' as u32 && ctrl => {
                        state.confirmed = true;
                        DestroyWindow(hwnd);
                        return 0;
                    }
                    x if x == b'Z' as u32 => {
                        state.shapes.pop();
                    }
                    _ => {}
                }
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            if state.phase == Phase::Annotating {
                if let Some(idx) = state.editing_text_idx {
                    if let Some(Shape::Text { font_size, .. }) = state.shapes.get_mut(idx) {
                        let delta = ((wparam >> 16) as i16) as i32;
                        let step = if delta > 0 { 2 } else { -2 };
                        *font_size = (*font_size + step).clamp(12, 120);
                        InvalidateRect(hwnd, null_mut(), 0);
                    }
                }
            }
            0
        }
        WM_RBUTTONUP => {
            state.confirmed = false;
            DestroyWindow(hwnd);
            0
        }
        WM_LBUTTONDBLCLK => {
            if state.phase == Phase::Annotating {
                state.confirmed = true;
                DestroyWindow(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let pt = POINT { x, y };

            if state.phase == Phase::Selecting {
                state.dragging = true;
                state.start = pt;
                state.current = pt;
                SetCapture(hwnd);
                InvalidateRect(hwnd, null_mut(), 0);
            } else if state.phase == Phase::Annotating {
                if let Some(tb) = state.toolbar_rect() {
                    if pt_in_rect(pt, tb) {
                        handle_toolbar_click(hwnd, state, pt, tb);
                        return 0;
                    }
                }
                if let Some(sel) = state.sel_rect {
                    if pt_in_rect(pt, sel) {
                        // Check if clicking an existing text box or its resize handle
                        let mut hit_idx: Option<usize> = None;
                        let mut hit_resize = false;
                        for (i, s) in state.shapes.iter().enumerate().rev() {
                            if let Shape::Text {
                                pos,
                                text,
                                font_size,
                                ..
                            } = s
                            {
                                let b = text_bounds(state.paint_dc, *pos, text, *font_size);
                                let handle = RECT {
                                    left: b.right - 10,
                                    top: b.bottom - 10,
                                    right: b.right + 10,
                                    bottom: b.bottom + 10,
                                };
                                if pt_in_rect(pt, handle) {
                                    hit_idx = Some(i);
                                    hit_resize = true;
                                    break;
                                } else if pt_in_rect(pt, b) {
                                    hit_idx = Some(i);
                                    break;
                                }
                            }
                        }

                        if let Some(idx) = hit_idx {
                            state.editing_text_idx = Some(idx);
                            state.dragging = true;
                            SetCapture(hwnd);
                            if let Shape::Text { pos, font_size, .. } = state.shapes[idx] {
                                state.text_drag = if hit_resize {
                                    TextDrag::Resize {
                                        start_y: pt.y,
                                        start_size: font_size,
                                    }
                                } else {
                                    TextDrag::Move {
                                        offset_x: pt.x - pos.x,
                                        offset_y: pt.y - pos.y,
                                    }
                                };
                            }
                            InvalidateRect(hwnd, null_mut(), 0);
                            return 0;
                        }

                        // Commit previous empty text if clicking elsewhere
                        state.editing_text_idx = None;
                        state.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text.is_empty()));

                        if state.tool == Tool::Text {
                            let color = state.current_color();
                            state.shapes.push(Shape::Text {
                                pos: pt,
                                text: String::new(),
                                font_size: 24,
                                color,
                            });
                            state.editing_text_idx = Some(state.shapes.len() - 1);
                            state.text_drag = TextDrag::None;
                            InvalidateRect(hwnd, null_mut(), 0);
                            return 0;
                        }

                        state.dragging = true;
                        SetCapture(hwnd);
                        let color = state.current_color();
                        let filled = state.filled;
                        state.active_shape = Some(match state.tool {
                            Tool::Rect => Shape::Rect {
                                a: pt,
                                b: pt,
                                color,
                                filled,
                            },
                            Tool::Ellipse => Shape::Ellipse {
                                a: pt,
                                b: pt,
                                color,
                                filled,
                            },
                            Tool::Arrow => Shape::Arrow {
                                a: pt,
                                b: pt,
                                color,
                                filled,
                            },
                            Tool::Pen => Shape::Pen {
                                pts: vec![pt],
                                color,
                            },
                            Tool::Text => unreachable!(),
                        });
                        InvalidateRect(hwnd, null_mut(), 0);
                    }
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = ((lparam & 0xFFFF) as i16 as i32).clamp(0, state.width);
            let y = (((lparam >> 16) & 0xFFFF) as i16 as i32).clamp(0, state.height);
            let cur_pt = POINT { x, y };

            if state.phase == Phase::Annotating && !state.dragging {
                let mut next_hover = None;
                let mut cursor_id = IDC_CROSS;
                if let Some(tb) = state.toolbar_rect() {
                    if pt_in_rect(cur_pt, tb) {
                        next_hover = tb_button_index(cur_pt.x - tb.left);
                        if next_hover.is_some() {
                            cursor_id = IDC_HAND;
                        }
                    }
                }
                if next_hover.is_none() {
                    for s in state.shapes.iter().rev() {
                        if let Shape::Text {
                            pos,
                            text,
                            font_size,
                            ..
                        } = s
                        {
                            let b = text_bounds(state.paint_dc, *pos, text, *font_size);
                            let handle = RECT {
                                left: b.right - 10,
                                top: b.bottom - 10,
                                right: b.right + 10,
                                bottom: b.bottom + 10,
                            };
                            if pt_in_rect(cur_pt, handle) {
                                cursor_id = IDC_SIZENWSE;
                                break;
                            } else if pt_in_rect(cur_pt, b) {
                                cursor_id = IDC_SIZEALL;
                                break;
                            }
                        }
                    }
                }
                SetCursor(LoadCursorW(null_mut(), cursor_id));
                if next_hover != state.hovered_tb_btn {
                    state.hovered_tb_btn = next_hover;
                    InvalidateRect(hwnd, null_mut(), 0);
                }
            }

            if state.dragging {
                if state.phase == Phase::Selecting {
                    state.current = POINT { x, y };
                } else if let Some(sel) = state.sel_rect {
                    let pt = POINT {
                        x: x.clamp(sel.left, sel.right),
                        y: y.clamp(sel.top, sel.bottom),
                    };
                    if state.text_drag != TextDrag::None {
                        if let Some(idx) = state.editing_text_idx {
                            if let Some(Shape::Text { pos, font_size, .. }) =
                                state.shapes.get_mut(idx)
                            {
                                match state.text_drag {
                                    TextDrag::Move { offset_x, offset_y } => {
                                        pos.x = (pt.x - offset_x).clamp(sel.left, sel.right - 20);
                                        pos.y = (pt.y - offset_y).clamp(sel.top, sel.bottom - 20);
                                    }
                                    TextDrag::Resize {
                                        start_y,
                                        start_size,
                                    } => {
                                        *font_size =
                                            (start_size + (pt.y - start_y)).clamp(12, 120);
                                    }
                                    TextDrag::None => {}
                                }
                            }
                        }
                    } else if let Some(ref mut shape) = state.active_shape {
                        match shape {
                            Shape::Rect { b, .. }
                            | Shape::Ellipse { b, .. }
                            | Shape::Arrow { b, .. } => *b = pt,
                            Shape::Pen { pts, .. } => pts.push(pt),
                            Shape::Text { .. } => {}
                        }
                    }
                }
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            if state.dragging {
                state.dragging = false;
                ReleaseCapture();
                let x = ((lparam & 0xFFFF) as i16 as i32).clamp(0, state.width);
                let y = (((lparam >> 16) & 0xFFFF) as i16 as i32).clamp(0, state.height);

                if state.phase == Phase::Selecting {
                    state.current = POINT { x, y };
                    let r = normalized_rect(state.start, state.current);
                    if r.right - r.left >= 8 && r.bottom - r.top >= 8 {
                        state.sel_rect = Some(r);
                        state.confirmed = true;
                        DestroyWindow(hwnd);
                        return 0;
                    } else {
                        state.confirmed = false;
                        DestroyWindow(hwnd);
                        return 0;
                    }
                } else {
                    state.text_drag = TextDrag::None;
                    if let Some(shape) = state.active_shape.take() {
                        state.shapes.push(shape);
                    }
                }
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            BitBlt(
                state.paint_dc,
                0,
                0,
                state.width,
                state.height,
                state.dim_dc,
                0,
                0,
                SRCCOPY,
            );

            let active_rect = if state.phase == Phase::Selecting && state.dragging {
                Some(normalized_rect(state.start, state.current))
            } else {
                state.sel_rect
            };

            if let Some(r) = active_rect {
                let sw = r.right - r.left;
                let sh = r.bottom - r.top;
                if sw > 0 && sh > 0 {
                    BitBlt(
                        state.paint_dc,
                        r.left,
                        r.top,
                        sw,
                        sh,
                        state.bg_dc,
                        r.left,
                        r.top,
                        SRCCOPY,
                    );

                    // Draw annotations clipped to selection
                    let saved = SaveDC(state.paint_dc);
                    IntersectClipRect(state.paint_dc, r.left, r.top, r.right, r.bottom);
                    for s in &state.shapes {
                        draw_shape(state.paint_dc, s);
                    }
                    if let Some(ref s) = state.active_shape {
                        draw_shape(state.paint_dc, s);
                    }
                    if let Some(idx) = state.editing_text_idx {
                        if let Some(Shape::Text {
                            pos,
                            text,
                            font_size,
                            ..
                        }) = state.shapes.get(idx)
                        {
                            let b = text_bounds(state.paint_dc, *pos, text, *font_size);
                            let dash_pen = CreatePen(PS_DASH, 1, 0x00FFAE00);
                            let old_p = SelectObject(state.paint_dc, dash_pen as _);
                            let old_b = SelectObject(state.paint_dc, GetStockObject(NULL_BRUSH));
                            Rectangle(state.paint_dc, b.left, b.top, b.right, b.bottom);
                            SelectObject(state.paint_dc, old_b);
                            SelectObject(state.paint_dc, old_p);
                            DeleteObject(dash_pen as _);

                            // Bottom-right resize handle
                            let hrc = RECT {
                                left: b.right - 5,
                                top: b.bottom - 5,
                                right: b.right + 5,
                                bottom: b.bottom + 5,
                            };
                            let hbr = CreateSolidBrush(0x00FFAE00);
                            FillRect(state.paint_dc, &hrc, hbr);
                            DeleteObject(hbr as _);
                        }
                    }
                    RestoreDC(state.paint_dc, saved);

                    // Selection border
                    let old_pen = SelectObject(state.paint_dc, state.border_pen as _);
                    let null_brush = GetStockObject(NULL_BRUSH);
                    let old_brush = SelectObject(state.paint_dc, null_brush);
                    Rectangle(state.paint_dc, r.left, r.top, r.right, r.bottom);
                    SelectObject(state.paint_dc, old_brush);
                    SelectObject(state.paint_dc, old_pen);

                    // Dimension badge
                    let label = format!(" {} x {} ", sw, sh);
                    let mut wide = wide_null(&label);
                    let badge_w = 104;
                    let badge_h = 22;
                    let bx = r.left;
                    let by = if r.top >= badge_h + 6 {
                        r.top - badge_h - 4
                    } else {
                        r.top + 4
                    };
                    let mut badge_rect = RECT {
                        left: bx,
                        top: by,
                        right: bx + badge_w,
                        bottom: by + badge_h,
                    };
                    let bg_brush: HBRUSH = CreateSolidBrush(0x00222222);
                    FillRect(state.paint_dc, &badge_rect, bg_brush);
                    DeleteObject(bg_brush as _);

                    let old_font = SelectObject(state.paint_dc, state.font as _);
                    SetBkMode(state.paint_dc, TRANSPARENT as i32);
                    SetBkColor(state.paint_dc, 0x00222222);
                    SetTextColor(state.paint_dc, 0x00FFFFFF);
                    DrawTextW(
                        state.paint_dc,
                        wide.as_mut_ptr(),
                        -1,
                        &mut badge_rect,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    SelectObject(state.paint_dc, old_font);
                    SetBkMode(state.paint_dc, OPAQUE as i32);
                }
            }

            // Floating Fluent dark annotation toolbar
            if state.phase == Phase::Annotating {
                if let Some(tb) = state.toolbar_rect() {
                    draw_round_box(state.paint_dc, tb, 0x00241D18, 0x00544034, 12);

                    let fill_lbl = if state.filled { "[F] Đặc" } else { "[F] Rỗng" };
                    let buttons: [(&str, bool, i32, i32); 9] = [
                        ("[R] Chữ nhật", state.tool == Tool::Rect, 8, 104),
                        ("[O] Tròn", state.tool == Tool::Ellipse, 108, 184),
                        ("[A] Mũi tên", state.tool == Tool::Arrow, 188, 282),
                        ("[P] Bút", state.tool == Tool::Pen, 286, 356),
                        ("[T] Chữ", state.tool == Tool::Text, 360, 436),
                        (fill_lbl, state.filled, 440, 536),
                        ("[C] Màu", false, 540, 634),
                        ("[Z] Undo", false, 638, 724),
                        ("✓ Xong", false, 728, 812),
                    ];

                    let old_font = SelectObject(state.paint_dc, state.font as _);
                    SetBkMode(state.paint_dc, TRANSPARENT as i32);

                    for (idx, (txt, active, x0, x1)) in buttons.iter().enumerate() {
                        let hovered = state.hovered_tb_btn == Some(idx);
                        let mut brc = RECT {
                            left: tb.left + x0,
                            top: tb.top + 5,
                            right: tb.left + x1,
                            bottom: tb.bottom - 5,
                        };
                        let (fill, border) = if *active {
                            (0x009E6B00, 0x00D8A020)
                        } else if idx == 8 {
                            if hovered {
                                (0x003B9E40, 0x0052C457)
                            } else {
                                (0x002E7D32, 0x0043A047)
                            }
                        } else if hovered {
                            (0x0048392E, 0x006A5445)
                        } else {
                            (0x00342922, 0x0048392E)
                        };
                        draw_round_box(state.paint_dc, brc, fill, border, 8);
                        if idx == 6 {
                            let sw_rc = RECT {
                                left: brc.left + 8,
                                top: brc.top + 8,
                                right: brc.left + 20,
                                bottom: brc.bottom - 8,
                            };
                            draw_round_box(
                                state.paint_dc,
                                sw_rc,
                                state.current_color(),
                                0x00FFFFFF,
                                4,
                            );
                            brc.left += 16;
                        }
                        SetTextColor(state.paint_dc, 0x00FFFFFF);
                        let mut wtxt = wide_null(txt);
                        DrawTextW(
                            state.paint_dc,
                            wtxt.as_mut_ptr(),
                            -1,
                            &mut brc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                    SelectObject(state.paint_dc, old_font);
                    SetBkMode(state.paint_dc, OPAQUE as i32);
                }
            }

            BitBlt(
                hdc,
                0,
                0,
                state.width,
                state.height,
                state.paint_dc,
                0,
                0,
                SRCCOPY,
            );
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

unsafe fn copy_region_to_clipboard(
    bg_bits: *const u8,
    full_width: i32,
    x: i32,
    y: i32,
    sw: i32,
    sh: i32,
) {
    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let row_bytes = (sw as usize) * 4;
    let pixel_bytes = row_bytes * (sh as usize);
    let total_size = header_size + pixel_bytes;

    let hmem = GlobalAlloc(GMEM_MOVEABLE, total_size);
    if hmem.is_null() {
        return;
    }
    let ptr = GlobalLock(hmem) as *mut u8;
    if ptr.is_null() {
        return;
    }

    let header = BITMAPINFOHEADER {
        biSize: header_size as u32,
        biWidth: sw,
        biHeight: sh,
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

    let dst_pixels = ptr.add(header_size);
    let full_stride = (full_width as usize) * 4;
    for row in 0..(sh as usize) {
        let src_y = (y as usize) + (sh as usize - 1 - row);
        let src_row = bg_bits.add(src_y * full_stride + (x as usize) * 4);
        let dst_row = dst_pixels.add(row * row_bytes);
        copy_nonoverlapping(src_row, dst_row, row_bytes);
    }

    GlobalUnlock(hmem);

    if OpenClipboard(null_mut()) != 0 {
        EmptyClipboard();
        SetClipboardData(CF_DIB, hmem);
        CloseClipboard();
    }
}

unsafe fn save_region_png(
    bg_bits: *const u8,
    full_width: i32,
    x: i32,
    y: i32,
    sw: i32,
    sh: i32,
) -> Option<PathBuf> {
    let dir = screenshots_dir();
    fs::create_dir_all(&dir).ok()?;

    let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
    GetLocalTime(&mut st);
    let filename = format!(
        "Snaply_{:04}{:02}{:02}_{:02}{:02}{:02}.png",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    );
    let path = dir.join(filename);
    write_bgra_png(&path, bg_bits, full_width, x, y, sw, sh).then_some(path)
}

unsafe fn write_bgra_png(
    path: &std::path::Path,
    bg_bits: *const u8,
    full_width: i32,
    x: i32,
    y: i32,
    sw: i32,
    sh: i32,
) -> bool {
    let Ok(file) = File::create(path) else {
        return false;
    };
    let w = BufWriter::new(file);

    let mut encoder = png::Encoder::new(w, sw as u32, sh as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let Ok(mut writer) = encoder.write_header() else {
        return false;
    };

    let mut rgba = Vec::with_capacity((sw as usize) * (sh as usize) * 4);
    let full_stride = (full_width as usize) * 4;
    for row in 0..(sh as usize) {
        let src_row = slice::from_raw_parts(
            bg_bits.add(((y as usize) + row) * full_stride + (x as usize) * 4),
            (sw as usize) * 4,
        );
        for px in src_row.chunks_exact(4) {
            rgba.push(px[2]);
            rgba.push(px[1]);
            rgba.push(px[0]);
            rgba.push(255);
        }
    }
    writer.write_image_data(&rgba).is_ok()
}

/// Opens an existing PNG in the annotation overlay so the user can draw shapes/arrows,
/// then saves it and copies the updated image to the Clipboard.
pub fn edit_png_file(path: &std::path::Path) -> Option<(i32, i32, PathBuf)> {
    let (img_w_u, img_h_u, rgba) = crate::history::decode_png_rgba(path)?;
    let img_w = img_w_u as i32;
    let img_h = img_h_u as i32;
    if img_w <= 0 || img_h <= 0 {
        return None;
    }

    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if width <= 0 || height <= 0 {
            return None;
        }

        let screen_dc = GetDC(null_mut());
        let bg_dc = CreateCompatibleDC(screen_dc);
        let (bg_bmp, bg_bits) = create_top_down_dib(screen_dc, width, height);
        SelectObject(bg_dc, bg_bmp as _);

        let dim_dc = CreateCompatibleDC(screen_dc);
        let (dim_bmp, dim_bits) = create_top_down_dib(screen_dc, width, height);
        SelectObject(dim_dc, dim_bmp as _);

        // Fill dim_bits with dark backdrop
        let total_bytes = (width as usize) * (height as usize) * 4;
        if !dim_bits.is_null() {
            let dst = slice::from_raw_parts_mut(dim_bits, total_bytes);
            for px in dst.chunks_exact_mut(4) {
                px[0] = 24;
                px[1] = 24;
                px[2] = 24;
                px[3] = 255;
            }
        }

        // Center image on primary screen, leaving room below for the toolbar
        let ox = ((width - img_w) / 2).max(0);
        let oy = ((height - img_h - 52) / 2).max(8);
        let copy_w = img_w.min(width);
        let copy_h = img_h.min((height - 56).max(100));

        if !bg_bits.is_null() {
            let dst = slice::from_raw_parts_mut(bg_bits, total_bytes);
            let full_stride = (width as usize) * 4;
            let src_stride = (img_w as usize) * 4;
            for row in 0..(copy_h as usize) {
                let srow = &rgba[row * src_stride..row * src_stride + (copy_w as usize) * 4];
                let drow = &mut dst[(oy as usize + row) * full_stride + (ox as usize) * 4
                    ..(oy as usize + row) * full_stride + (ox as usize + copy_w as usize) * 4];
                for (s, d) in srow.chunks_exact(4).zip(drow.chunks_exact_mut(4)) {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = 255;
                }
            }
        }

        let paint_dc = CreateCompatibleDC(screen_dc);
        let (paint_bmp, _) = create_top_down_dib(screen_dc, width, height);
        SelectObject(paint_dc, paint_bmp as _);
        ReleaseDC(null_mut(), screen_dc);

        let font_name = wide_null("Segoe UI");
        let font = CreateFontW(16, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let border_pen = CreatePen(PS_SOLID, 2, 0x00FFAE00 as COLORREF);

        let sel_rect = RECT {
            left: ox,
            top: oy,
            right: ox + copy_w,
            bottom: oy + copy_h,
        };

        let mut state = Box::new(OverlayState {
            width,
            height,
            bg_dc,
            bg_bmp,
            bg_bits,
            dim_dc,
            dim_bmp,
            paint_dc,
            paint_bmp,
            phase: Phase::Annotating,
            dragging: false,
            start: POINT { x: 0, y: 0 },
            current: POINT { x: 0, y: 0 },
            sel_rect: Some(sel_rect),
            confirmed: false,
            tool: Tool::Rect,
            filled: false,
            color_idx: 0,
            shapes: Vec::new(),
            active_shape: None,
            editing_text_idx: None,
            text_drag: TextDrag::None,
            hovered_tb_btn: None,
            font,
            border_pen,
        });

        let hinstance = GetModuleHandleW(null_mut());
        let class_name = wide_null("SnaplySnipOverlay");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: std::mem::size_of::<isize>() as i32,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let state_ptr: *mut OverlayState = &mut *state;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            class_name.as_ptr(),
            WS_POPUP,
            vx,
            vy,
            width,
            height,
            null_mut(),
            null_mut(),
            hinstance,
            state_ptr as *const _,
        );

        if hwnd.is_null() {
            state.release_gdi();
            return None;
        }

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

        let out = if state.confirmed && !state.bg_bits.is_null() {
            let saved = SaveDC(state.bg_dc);
            IntersectClipRect(
                state.bg_dc,
                sel_rect.left,
                sel_rect.top,
                sel_rect.right,
                sel_rect.bottom,
            );
            for s in &state.shapes {
                draw_shape(state.bg_dc, s);
            }
            RestoreDC(state.bg_dc, saved);
            GdiFlush();

            copy_region_to_clipboard(state.bg_bits, state.width, ox, oy, copy_w, copy_h);
            if write_bgra_png(path, state.bg_bits, state.width, ox, oy, copy_w, copy_h) {
                crate::history::enforce_storage_limit();
                Some((copy_w, copy_h, path.to_path_buf()))
            } else {
                None
            }
        } else {
            None
        };

        state.release_gdi();
        out
    }
}
