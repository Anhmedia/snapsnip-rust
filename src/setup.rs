//! Cài, gỡ và chạy một bản duy nhất: tất cả nằm trong chính file exe.

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;
use std::time::Duration;

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ,
};
use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_DESKTOPDIRECTORY};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MessageBoxW, PostMessageW, IDCANCEL, IDYES, MB_ICONERROR, MB_ICONINFORMATION,
    MB_ICONQUESTION, MB_OK, MB_SETFOREGROUND, MB_YESNO, MB_YESNOCANCEL, WM_CLOSE,
};

use crate::wide_null;

const APP_NAME: &str = "SnapSnip Rust";
const EXE_NAME: &str = "snapsnip-rust.exe";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "SnapSnipRust";
/// Tên bản thử nghiệm trước đây tự đăng ký; để lại thì hai bản cùng khởi động.
const OLD_RUN_VALUE: &str = "SnaplySnip";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SnapSnipRust";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub enum Launch {
    /// Chạy ở khay hệ thống.
    Run,
    /// Đã xong việc (cài, gỡ, hoặc có bản khác đang chạy).
    Exit,
}

/// `%LOCALAPPDATA%\SnapSnip Rust`: nơi cài và nơi giữ lịch sử chữ.
pub fn data_dir() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    base.is_absolute().then(|| base.join(APP_NAME))
}

pub fn prepare() -> Launch {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--uninstall" {
        uninstall();
        return Launch::Exit;
    }
    let Ok(exe) = std::env::current_exe() else {
        return Launch::Run;
    };
    let installed = data_dir().map(|d| d.join(EXE_NAME));
    let in_place = installed.as_deref().is_some_and(|p| same_file(p, &exe));
    // Có file cấu hình bên cạnh nghĩa là người dùng đang chạy bản không cài.
    let portable = arg == "--portable" || exe.with_file_name("snaply-snip.ini").exists();

    if !in_place && !portable {
        let answer = message(
            "Cài SnapSnip Rust vào máy này?\n\n\
             Yes: cài, tạo biểu tượng ở Desktop và tự chạy cùng Windows.\n\
             No: chỉ chạy thử, không cài.\n\n\
             SnapSnip Rust là phần mềm mã nguồn mở của Snaply Studio.",
            MB_YESNOCANCEL | MB_ICONQUESTION,
        );
        if answer == IDYES {
            if let Err(why) = install(&exe) {
                message(&format!("Chưa cài được.\n\n{why}"), MB_OK | MB_ICONERROR);
            }
            return Launch::Exit;
        }
        if answer == IDCANCEL || answer == 0 {
            return Launch::Exit;
        }
    }

    let running = running_window();
    if !running.is_null() {
        unsafe { PostMessageW(running, crate::WM_ALREADY_RUNNING, 0, 0) };
        return Launch::Exit;
    }
    Launch::Run
}

fn install(source: &Path) -> Result<(), String> {
    let dir = data_dir().ok_or("Không tìm thấy thư mục AppData của tài khoản Windows này.")?;
    let target = dir.join(EXE_NAME);
    close_running()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được {}: {e}", dir.display()))?;

    // Bản cũ vừa đóng có thể còn giữ file thêm một lúc.
    let mut result = std::fs::copy(source, &target);
    for _ in 0..20 {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
        result = std::fs::copy(source, &target);
    }
    result.map_err(|e| format!("Không chép được vào {}: {e}", target.display()))?;

    let exe = target.to_string_lossy().into_owned();
    let quoted = format!("\"{exe}\"");
    if !set_string(RUN_KEY, RUN_VALUE, &quoted) {
        return Err("Không đăng ký chạy cùng Windows được.".into());
    }
    delete_value(RUN_KEY, OLD_RUN_VALUE);
    set_string(UNINSTALL_KEY, "DisplayName", APP_NAME);
    set_string(UNINSTALL_KEY, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    set_string(UNINSTALL_KEY, "Publisher", "Snaply Studio");
    set_string(UNINSTALL_KEY, "DisplayIcon", &exe);
    set_string(UNINSTALL_KEY, "InstallLocation", &dir.to_string_lossy());
    set_string(UNINSTALL_KEY, "URLInfoAbout", crate::SOURCE_URL);
    set_string(UNINSTALL_KEY, "UninstallString", &format!("{quoted} --uninstall"));
    set_dword(UNINSTALL_KEY, "NoModify", 1);
    set_dword(UNINSTALL_KEY, "NoRepair", 1);
    if let Some(link) = shortcut_path() {
        unsafe { create_shortcut(&target, &dir, &link) };
    }

    Command::new(&target)
        .current_dir(&dir)
        .spawn()
        .map_err(|e| format!("Đã cài nhưng chưa mở được: {e}"))?;
    Ok(())
}

fn uninstall() {
    let answer = message(
        "Gỡ SnapSnip Rust khỏi máy này?\n\n\
         Lịch sử chữ đã copy sẽ bị xoá.\n\
         Ảnh trong Pictures\\Screenshots được giữ nguyên.",
        MB_YESNO | MB_ICONQUESTION,
    );
    if answer != IDYES {
        return;
    }
    let Some(dir) = data_dir() else {
        message("Không tìm thấy thư mục AppData của tài khoản Windows này.", MB_OK | MB_ICONERROR);
        return;
    };
    if let Err(why) = close_running() {
        message(&why, MB_OK | MB_ICONERROR);
        return;
    }
    delete_value(RUN_KEY, RUN_VALUE);
    let key = wide_null(UNINSTALL_KEY);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
    if let Some(link) = shortcut_path() {
        let _ = std::fs::remove_file(link);
    }
    let texts = dir.join("Clipboard");
    let texts_left = texts.exists() && std::fs::remove_dir_all(&texts).is_err();
    if texts_left {
        message(
            &format!("Chưa xoá được lịch sử chữ. Bạn hãy tự xoá thư mục:\n{}", texts.display()),
            MB_OK | MB_ICONERROR,
        );
    } else {
        message("Đã gỡ SnapSnip Rust.", MB_OK | MB_ICONINFORMATION);
    }
    // File exe đang chạy không tự xoá được: nhờ cmd xoá thư mục sau khi thoát.
    let _ = Command::new("cmd.exe")
        .raw_arg(format!(
            "/d /c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"",
            dir.display()
        ))
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn running_window() -> HWND {
    let class = wide_null(crate::TRAY_CLASS);
    unsafe { FindWindowW(class.as_ptr(), null_mut()) }
}

/// Đóng mọi bản đang chạy, kể cả bản trước 0.2.0 (cùng tên lớp cửa sổ).
fn close_running() -> Result<(), String> {
    for _ in 0..50 {
        let hwnd = running_window();
        if hwnd.is_null() {
            return Ok(());
        }
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("SnapSnip Rust đang mở. Bấm chuột phải vào biểu tượng ở khay hệ thống, chọn Thoát rồi thử lại.".into())
}

fn message(text: &str, flags: u32) -> i32 {
    let (text, title) = (wide_null(text), wide_null(APP_NAME));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), flags | MB_SETFOREGROUND) }
}

fn set_string(key: &str, name: &str, value: &str) -> bool {
    let (key, name, value) = (wide_null(key), wide_null(name), wide_null(value));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr() as *const c_void,
            (value.len() * 2) as u32,
        ) == 0
    }
}

fn set_dword(key: &str, name: &str, value: u32) {
    let (key, name) = (wide_null(key), wide_null(name));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_DWORD,
            &value as *const u32 as *const c_void,
            4,
        );
    }
}

fn delete_value(key: &str, name: &str) {
    let (key, name) = (wide_null(key), wide_null(name));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
}

fn shortcut_path() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let ok = unsafe {
        SHGetFolderPathW(null_mut(), CSIDL_DESKTOPDIRECTORY as i32, null_mut(), 0, buf.as_mut_ptr())
    };
    if ok != 0 {
        return None;
    }
    let len = buf.iter().position(|c| *c == 0)?;
    let desktop = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
    Some(desktop.join(format!("{APP_NAME}.lnk")))
}

const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_SHELL_LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_PERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);

/// Hàm thứ `slot` trong bảng hàm COM. windows-sys không kèm định nghĩa giao diện COM.
unsafe fn com_fn(object: *mut c_void, slot: usize) -> *const c_void {
    let table = *(object as *const *const *const c_void);
    *table.add(slot)
}

unsafe fn com_release(object: *mut c_void) {
    let release: unsafe extern "system" fn(*mut c_void) -> u32 =
        std::mem::transmute(com_fn(object, 2));
    release(object);
}

unsafe fn create_shortcut(target: &Path, dir: &Path, link: &Path) -> bool {
    type SetText = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
    type Save = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;

    let initialised = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32) >= 0;
    let mut shell: *mut c_void = null_mut();
    let mut saved = false;
    if CoCreateInstance(
        &CLSID_SHELL_LINK,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_SHELL_LINK_W,
        &mut shell,
    ) >= 0
        && !shell.is_null()
    {
        let target = wide_null(&target.to_string_lossy());
        let dir = wide_null(&dir.to_string_lossy());
        let link = wide_null(&link.to_string_lossy());
        // IShellLinkW: 9 = SetWorkingDirectory, 20 = SetPath.
        let set_dir: SetText = std::mem::transmute(com_fn(shell, 9));
        let set_path: SetText = std::mem::transmute(com_fn(shell, 20));
        set_dir(shell, dir.as_ptr());
        if set_path(shell, target.as_ptr()) >= 0 {
            let query: Query = std::mem::transmute(com_fn(shell, 0));
            let mut file: *mut c_void = null_mut();
            if query(shell, &IID_PERSIST_FILE, &mut file) >= 0 && !file.is_null() {
                // IPersistFile: 6 = Save.
                let save: Save = std::mem::transmute(com_fn(file, 6));
                saved = save(file, link.as_ptr(), 1) >= 0;
                com_release(file);
            }
        }
        com_release(shell);
    }
    if initialised {
        CoUninitialize();
    }
    saved
}
