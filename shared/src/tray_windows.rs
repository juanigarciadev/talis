//! The icon next to the clock on Windows: a hidden window of its own class, named after the program, so that there is
//! one, and it can be ended.

use std::{io, path::Path, ptr::null_mut, sync::OnceLock};

use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};

use super::Tray;
use crate::install::{run_registry, words};

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const WM_TRAY: u32 = WM_APP + 2;

static TRAY: OnceLock<Tray> = OnceLock::new();
/// The message Windows sends when the taskbar is created again.
static TASKBAR: OnceLock<u32> = OnceLock::new();

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn value(name: &str) -> String {
    format!("{name} tray")
}

pub fn enabled(name: &str) -> bool {
    use std::os::windows::process::CommandExt as _;
    std::process::Command::new("reg.exe").args(["query", RUN, "/v", &value(name)]).creation_flags(0x0800_0000).output().is_ok_and(|out| out.status.success())
}

pub fn set_autostart(name: &str, program: &Path, on: bool) -> io::Result<()> {
    if !on {
        return run_registry(vec![words(&["delete", RUN, "/v", &value(name), "/f"])], true);
    }
    let command = format!("\"{}\" --tray", program.display());
    run_registry(vec![words(&["add", RUN, "/v", &value(name), "/d", &command, "/f"])], false)
}

fn class(name: &str) -> Vec<u16> {
    wide(&format!("TalisTray {name}"))
}

pub fn stop(name: &str) {
    unsafe {
        let window = FindWindowW(class(name).as_ptr(), std::ptr::null());
        if !window.is_null() {
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    // Zeroes are valid for every field.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data
}

fn show(window: HWND) {
    let Some(tray) = TRAY.get() else { return };
    let mut data = data(window);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    // Resource 1 of the .exe, at the small icon size.
    data.hIcon = unsafe { LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0) };
    for (to, from) in data.szTip.iter_mut().zip(tray.name.encode_utf16().take(127)) {
        *to = from;
    }
    unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

fn menu(window: HWND) {
    let Some(tray) = TRAY.get() else { return };
    unsafe {
        let menu = CreatePopupMenu();
        for (i, label) in tray.labels().iter().enumerate() {
            AppendMenuW(menu, MF_STRING, i + 1, wide(label).as_ptr());
        }
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Without it the menu stays open on a click elsewhere.
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, window, std::ptr::null());
        DestroyMenu(menu);
        if chosen > 0 && !tray.chosen(chosen as usize - 1) {
            DestroyWindow(window);
        }
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_TRAY if lparam as u32 == WM_LBUTTONUP => {
            TRAY.get().map(|tray| tray.chosen(0));
        }
        WM_TRAY if lparam as u32 == WM_RBUTTONUP => menu(window),
        WM_DESTROY => unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data(window));
            PostQuitMessage(0);
        },
        m if TASKBAR.get() == Some(&m) => show(window),
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

pub fn run(tray: Tray) {
    let class = class(tray.name);
    unsafe {
        if !FindWindowW(class.as_ptr(), std::ptr::null()).is_null() {
            return;
        }
        let _ = TRAY.set(tray);
        let _ = TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let instance = GetModuleHandleW(std::ptr::null());
        let mut about: WNDCLASSW = std::mem::zeroed();
        about.lpfnWndProc = Some(procedure);
        about.hInstance = instance;
        about.lpszClassName = class.as_ptr();
        RegisterClassW(&about);
        let window = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, null_mut(), null_mut(), instance, std::ptr::null());
        if window.is_null() {
            return;
        }
        show(window);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
