//! Windows: the clipboard is watched by its sequence number, and the shortcut is taken with a keyboard hook, since
//! Windows keeps Win+V for itself and `RegisterHotKey` refuses it.

use std::{
    io,
    path::Path,
    process::Command,
    sync::{
        OnceLock,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

use clipboard_win::{formats, get_clipboard, is_format_avail, register_format, set_clipboard};
use futures::channel::mpsc::UnboundedSender;
use talis_shared::{install::install_dir, shortcut};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::{DataExchange::GetClipboardSequenceNumber, LibraryLoader::GetModuleHandleW},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

use super::Event;
use crate::sys::Quiet as _;

/// The shortcut in use: modifiers in the high half, virtual key in the low one.
static KEYS: AtomicU32 = AtomicU32::new(0);
static EVENTS: OnceLock<UnboundedSender<Event>> = OnceLock::new();

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "TalisFilesClipboard";

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

/// The modifiers held now, as `shortcut::keys` counts them.
fn held() -> u32 {
    [(1, down(VK_MENU)), (2, down(VK_CONTROL)), (4, down(VK_SHIFT)), (8, down(VK_LWIN) || down(VK_RWIN))].iter().filter(|m| m.1).map(|m| m.0).sum()
}

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && (wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN) {
        let key = unsafe { (*(lparam as *const KBDLLHOOKSTRUCT)).vkCode };
        let wanted = KEYS.load(Relaxed);
        if wanted != 0 && key == wanted & 0xFFFF && held() == wanted >> 16 {
            if wanted >> 16 & 8 != 0 {
                // A key in between: without it, letting Win go would open Start.
                unsafe {
                    keybd_event(0xFF, 0, 0, 0);
                    keybd_event(0xFF, 0, KEYEVENTF_KEYUP, 0);
                }
            }
            if let Some(events) = EVENTS.get() {
                let _ = events.unbounded_send(Event::Show);
            }
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

pub fn use_shortcut(text: &str) {
    if let Some((modifiers, key)) = shortcut::keys(text) {
        KEYS.store(modifiers << 16 | key, Relaxed);
    }
}

/// What is on the clipboard now, unless whoever put it there asks not to be noted (password managers do).
fn read() -> Option<Event> {
    let secret = register_format("ExcludeClipboardContentFromMonitorProcessing").is_some_and(|f| is_format_avail(f.get()));
    if secret {
        return None;
    }
    if is_format_avail(formats::CF_UNICODETEXT) {
        return clipboard_win::get_clipboard_string().ok().map(Event::Text);
    }
    get_clipboard::<Vec<u8>, _>(formats::Bitmap).ok().map(Event::Image)
}

pub fn listen(events: UnboundedSender<Event>, keys: String) {
    let _ = EVENTS.set(events.clone());
    use_shortcut(&keys);
    // A low level hook is served by the messages of the thread that sets it.
    std::thread::spawn(|| unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), GetModuleHandleW(std::ptr::null()), 0);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {}
    });
    std::thread::spawn(move || {
        let mut seen = 0;
        loop {
            let now = unsafe { GetClipboardSequenceNumber() };
            if now != seen {
                seen = now;
                // Whoever copied may still hold it open.
                std::thread::sleep(Duration::from_millis(60));
                if let Some(event) = read()
                    && events.unbounded_send(event).is_err()
                {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

/// The shortcut is heard by the resident process itself: nobody else asks it to open.
pub fn ask_to_show() -> bool {
    false
}

pub fn copy_text(text: &str) -> bool {
    clipboard_win::set_clipboard_string(text).is_ok()
}

pub fn copy_image(png: &Path) -> bool {
    let Ok(picture) = image::open(png) else { return false };
    let mut bmp = io::Cursor::new(Vec::new());
    picture.write_to(&mut bmp, image::ImageFormat::Bmp).is_ok() && set_clipboard(formats::Bitmap, bmp.get_ref()).is_ok()
}

/// Presses `Ctrl+V` where the keyboard is.
pub fn paste_keys() {
    let v = b'V';
    unsafe {
        keybd_event(VK_CONTROL as u8, 0, 0, 0);
        keybd_event(v, 0, 0, 0);
        keybd_event(v, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Ends the running one.
pub fn quit() {
    let script = "Get-CimInstance Win32_Process -Filter \"name='talis-files.exe'\" | Where-Object CommandLine -match '--clipboard' | ForEach-Object { Stop-Process -Id $_.ProcessId -Force; Wait-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }";
    let _ = Command::new("powershell.exe").args(["-NoProfile", "-Command", script]).quiet().status();
}

pub fn sync(on: bool, _shortcut: &str) -> io::Result<()> {
    let registry = |args: &[&str]| Command::new("reg").args(args).quiet().status();
    if !on {
        registry(&["delete", RUN, "/v", VALUE, "/f"])?;
        quit();
        return Ok(());
    }
    let exe = install_dir(crate::system::APP)?.join("talis-files.exe");
    registry(&["add", RUN, "/v", VALUE, "/d", &format!("\"{}\" --clipboard", exe.display()), "/f"])?;
    // If it is already running, the new one ends at once.
    Command::new(exe).arg("--clipboard").spawn().map(drop)
}
