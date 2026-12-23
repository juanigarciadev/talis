//! What the windows ask of the system, on Windows.

use std::os::windows::process::CommandExt as _;

use talis_shared::install::{run_registry, words};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::{ProcessStatus::*, SystemInformation::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

use crate::Order;
use crate::settings::AUTOSTART;

pub const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostarts() -> bool {
    std::process::Command::new("reg.exe").args(["query", RUN, "/v", AUTOSTART]).creation_flags(0x0800_0000).output().is_ok_and(|out| out.status.success())
}

pub fn set_autostart(on: bool) -> std::io::Result<()> {
    if !on {
        return run_registry(vec![words(&["delete", RUN, "/v", AUTOSTART, "/f"])], true);
    }
    let command = format!("\"{}\"", std::env::current_exe()?.display());
    run_registry(vec![words(&["add", RUN, "/v", AUTOSTART, "/d", &command, "/f"])], false)
}

/// MB the recording program is using right now.
pub fn using_now() -> Option<f64> {
    unsafe {
        let window = FindWindowW(crate::CLASS, None).ok()?;
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let done = GetProcessMemoryInfo(process, &mut m as *mut _ as *mut _, size_of_val(&m) as u32);
        let _ = windows::Win32::Foundation::CloseHandle(process);
        done.ok().map(|()| m.PrivateUsage as f64 / 1e6)
    }
}

pub fn recording_state() -> Option<isize> {
    unsafe {
        let window = FindWindowW(crate::CLASS, None).ok()?;
        let mut state = 0;
        let sent = SendMessageTimeoutW(window, crate::WM_STATE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut state));
        (sent.0 != 0).then_some(state as isize)
    }
}

/// Posted, not sent: the other program makes calls of its own to answer.
pub fn tell_recorder(order: Order) {
    let (message, wparam) = match order {
        Order::Save => (WM_HOTKEY, crate::HOTKEY),
        Order::Record => (WM_HOTKEY, crate::HOTKEY_RECORD),
        Order::Pause => (crate::WM_PAUSE, 0),
        Order::Update => (crate::WM_UPDATE, 0),
    };
    unsafe {
        if let Ok(window) = FindWindowW(crate::CLASS, None) {
            let _ = PostMessageW(Some(window), message, WPARAM(wparam as usize), LPARAM(0));
        }
    }
}

pub fn installed_mb() -> f64 {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut status);
    }
    status.ullTotalPhys as f64 / 1e6
}

/// The settings changed: the recorder takes them up. `false` if it could not take a shortcut.
pub fn reload() -> bool {
    !unsafe { FindWindowW(crate::CLASS, None).is_ok_and(|w| SendMessageW(w, crate::WM_RELOAD, None, None).0 == 0) }
}

/// Windows answers at once: nothing is asked apart.
pub fn poll() {}

/// The monitors that can be recorded.
pub fn screens(_: &gpui::App) -> Vec<talis_shared::screens::Screen> {
    crate::engine::screens()
}

/// Where each of the chosen monitors that are connected is.
pub fn places(chosen: &[&str]) -> Vec<crate::config::Place> {
    crate::engine::places().into_iter().filter(|(name, _)| chosen.contains(&name.as_str())).map(|(_, place)| place).collect()
}

pub fn screen_size() -> (u32, u32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN) as u32, GetSystemMetrics(SM_CYSCREEN) as u32) }
}
