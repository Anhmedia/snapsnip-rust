#![windows_subsystem = "windows"]

mod capture;
mod history;
mod setup;

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, LoadIconW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetWindowsHookExW,
    TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx, HHOOK, IDI_APPLICATION, KBDLLHOOKSTRUCT,
    MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WH_KEYBOARD_LL, WM_APP,
    WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONUP, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WNDCLASSEXW,
};

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_TRIGGER_CAPTURE: u32 = WM_APP + 2;
const WM_OPEN_HISTORY: u32 = WM_APP + 3;
pub(crate) const WM_ALREADY_RUNNING: u32 = WM_APP + 4;
pub(crate) const TRAY_CLASS: &str = "SnaplySnipTrayWnd";
pub(crate) const SOURCE_URL: &str = "https://github.com/Anhmedia/snapsnip-rust";
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
const HOTKEY_CTRL_WIN_S: i32 = 1;
const HOTKEY_ALT_SHIFT_S: i32 = 2;

const CMD_CAPTURE: usize = 1001;
const CMD_HISTORY: usize = 1002;
const CMD_OPEN_DIR: usize = 1003;
const CMD_EXIT: usize = 1004;
const CMD_SOURCE: usize = 1005;

static CAPTURING: AtomicBool = AtomicBool::new(false);
static HISTORY_OPEN: AtomicBool = AtomicBool::new(false);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static KB_HOOK: AtomicIsize = AtomicIsize::new(0);

pub(crate) fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide_into(dst: &mut [u16], s: &str) {
    dst.fill(0);
    for (d, c) in dst.iter_mut().zip(s.encode_utf16()) {
        *d = c;
    }
    if let Some(last) = dst.last_mut() {
        *last = 0;
    }
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    let hinst = GetModuleHandleW(null_mut());
    let custom_icon = LoadIconW(hinst, 1 as *const u16);
    nid.hIcon = if !custom_icon.is_null() {
        custom_icon
    } else {
        LoadIconW(null_mut(), IDI_APPLICATION)
    };
    copy_wide_into(&mut nid.szTip, "SnapSnip Rust - Win+Shift+S / Win+V");
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn show_tray_balloon(hwnd: HWND, title: &str, body: &str) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    copy_wide_into(&mut nid.szInfoTitle, title);
    copy_wide_into(&mut nid.szInfo, body);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn show_running_balloon(hwnd: HWND) {
    show_tray_balloon(
        hwnd,
        "SnapSnip Rust đang chạy",
        "Chụp: Win+Shift+S / Alt+Shift+S • Lịch sử (∞): Win+V",
    );
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn trigger_capture(hwnd: HWND) {
    if CAPTURING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    if let Some((w, h, path)) = capture::run_capture() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        show_tray_balloon(
            hwnd,
            "Đã chụp màn hình!",
            &format!("{}x{} px — Đã copy vào Clipboard & lưu {}", w, h, name),
        );
    }
    CAPTURING.store(false, Ordering::SeqCst);
}

unsafe fn trigger_history(hwnd: HWND) {
    if HISTORY_OPEN
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    let prev_hwnd = GetForegroundWindow();
    match history::open_history_window(prev_hwnd) {
        history::HistoryAction::Paste(path) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            show_tray_balloon(hwnd, "Đã dán ảnh!", &format!("Đã copy & Ctrl+V: {}", name));
        }
        history::HistoryAction::Edit(path) => {
            if let Some((w, h, saved)) = capture::edit_png_file(&path) {
                history::paste_to_window(prev_hwnd);
                let name = saved
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                show_tray_balloon(
                    hwnd,
                    "Đã lưu & dán ảnh đã sửa!",
                    &format!("{}x{} px — {}", w, h, name),
                );
            }
        }
        history::HistoryAction::None => {}
    }
    HISTORY_OPEN.store(false, Ordering::SeqCst);
}

unsafe fn show_context_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    let label_cap = wide_null("Chụp màn hình (Win+Shift+S / Alt+Shift+S)");
    let label_hist = wide_null("Lịch sử ảnh & Giới hạn MB (Win + V)");
    let label_dir = wide_null("Mở thư mục ảnh");
    let label_source = wide_null("Mã nguồn mở trên GitHub");
    let label_exit = wide_null("Thoát");

    AppendMenuW(menu, MF_STRING, CMD_CAPTURE, label_cap.as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_HISTORY, label_hist.as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_OPEN_DIR, label_dir.as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_SOURCE, label_source.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(menu, MF_STRING, CMD_EXIT, label_exit.as_ptr());

    let mut pt: POINT = std::mem::zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        null_mut(),
    );
    DestroyMenu(menu);
}

unsafe extern "system" fn low_level_kb_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && (wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN) {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        if kb.vkCode == b'S' as u32 {
            let win_held =
                GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0;
            let shift_held = GetAsyncKeyState(VK_SHIFT as i32) < 0;
            let ctrl_held = GetAsyncKeyState(VK_CONTROL as i32) < 0;
            let alt_held = GetAsyncKeyState(VK_MENU as i32) < 0;

            if win_held && shift_held && !ctrl_held && !alt_held {
                let hwnd = MAIN_HWND.load(Ordering::SeqCst) as HWND;
                if !hwnd.is_null() {
                    PostMessageW(hwnd, WM_TRIGGER_CAPTURE, 0, 0);
                }
                return 1; // Swallow Win+Shift+S so Windows Snip & Sketch doesn't intercept
            }
        } else if kb.vkCode == b'V' as u32 {
            let win_held =
                GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0;
            let shift_held = GetAsyncKeyState(VK_SHIFT as i32) < 0;
            let ctrl_held = GetAsyncKeyState(VK_CONTROL as i32) < 0;
            let alt_held = GetAsyncKeyState(VK_MENU as i32) < 0;

            if win_held && !shift_held && !ctrl_held && !alt_held {
                let hwnd = MAIN_HWND.load(Ordering::SeqCst) as HWND;
                if !hwnd.is_null() {
                    PostMessageW(hwnd, WM_OPEN_HISTORY, 0, 0);
                }
                return 1; // Swallow Win+V so Windows Clipboard History doesn't open
            }
        }
    }
    let hook = KB_HOOK.load(Ordering::SeqCst) as HHOOK;
    CallNextHookEx(hook, code, wparam, lparam)
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if wparam == HOTKEY_CTRL_WIN_S as usize || wparam == HOTKEY_ALT_SHIFT_S as usize {
                trigger_capture(hwnd);
            }
            0
        }
        WM_TRIGGER_CAPTURE => {
            trigger_capture(hwnd);
            0
        }
        WM_OPEN_HISTORY => {
            trigger_history(hwnd);
            0
        }
        WM_ALREADY_RUNNING => {
            show_running_balloon(hwnd);
            0
        }
        WM_TRAYICON => {
            match lparam as u32 {
                WM_LBUTTONUP => trigger_capture(hwnd),
                WM_RBUTTONUP => show_context_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            match cmd {
                CMD_CAPTURE => trigger_capture(hwnd),
                CMD_HISTORY => trigger_history(hwnd),
                CMD_OPEN_DIR => {
                    let dir = capture::screenshots_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let verb = wide_null("open");
                    let path_w = wide_null(&dir.to_string_lossy());
                    ShellExecuteW(null_mut(), verb.as_ptr(), path_w.as_ptr(), null_mut(), null_mut(), 1);
                }
                CMD_SOURCE => {
                    let verb = wide_null("open");
                    let url = wide_null(SOURCE_URL);
                    ShellExecuteW(null_mut(), verb.as_ptr(), url.as_ptr(), null_mut(), null_mut(), 1);
                }
                CMD_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLIPBOARDUPDATE => {
            history::capture_clipboard_text();
            0
        }
        WM_DESTROY => {
            RemoveClipboardFormatListener(hwnd);
            let hook = KB_HOOK.swap(0, Ordering::SeqCst) as HHOOK;
            if !hook.is_null() {
                UnhookWindowsHookEx(hook);
            }
            UnregisterHotKey(hwnd, HOTKEY_CTRL_WIN_S);
            UnregisterHotKey(hwnd, HOTKEY_ALT_SHIFT_S);
            remove_tray_icon(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if matches!(setup::prepare(), setup::Launch::Exit) {
            return;
        }
        history::move_old_text_clips();

        let hinstance = GetModuleHandleW(null_mut());
        let class_name = wide_null(TRAY_CLASS);

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(main_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        MAIN_HWND.store(hwnd as isize, Ordering::SeqCst);
        AddClipboardFormatListener(hwnd);
        add_tray_icon(hwnd);

        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_kb_proc), hinstance, 0);
        KB_HOOK.store(hook as isize, Ordering::SeqCst);

        let _ = RegisterHotKey(
            hwnd,
            HOTKEY_CTRL_WIN_S,
            MOD_CONTROL | MOD_WIN | MOD_NOREPEAT,
            b'S' as u32,
        );
        let _ = RegisterHotKey(
            hwnd,
            HOTKEY_ALT_SHIFT_S,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'S' as u32,
        );

        show_running_balloon(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
