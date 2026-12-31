//! "Show in folder": the file manager opens on the file's folder with it selected, to send it or move it.

use std::path::Path;

/// Through the desktop's portal, which asks whoever is the file manager and hands it the permission to come to the
/// front, taken from the click that led here. Without a file manager, the folder alone is opened.
#[cfg(not(windows))]
pub fn show(path: &Path, cx: &gpui::App) {
    cx.reveal_path(path);
}

/// On a thread of its own: the file manager may take a while to open.
#[cfg(windows)]
pub fn show(path: &Path, _: &gpui::App) {
    let path = path.to_owned();
    std::thread::spawn(move || ask(&path));
}

/// Asked of the shell and not of `explorer.exe`, so that the default explorer is the one that opens.
#[cfg(windows)]
fn ask(path: &Path) {
    use std::os::windows::ffi::OsStrExt as _;
    use windows::{
        Win32::{
            System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems},
        },
        core::PCWSTR,
    };
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let item = ILCreateFromPathW(PCWSTR(name.as_ptr()));
        if !item.is_null() {
            let _ = SHOpenFolderAndSelectItems(item, None, 0);
            ILFree(Some(item));
        }
        if com.is_ok() {
            CoUninitialize();
        }
    }
}
