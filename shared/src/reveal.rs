//! "Show in folder": the file manager opens on the file's folder with it selected, to send it or move it.

use std::path::Path;

/// On a thread of its own: the file manager may take a while to open.
pub fn show(path: &Path) {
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

/// Whoever is the file manager answers on the session bus; without one, the folder alone is opened.
#[cfg(not(windows))]
fn ask(path: &Path) {
    use std::process::{Command, Stdio};
    let told = Command::new("busctl")
        .args(["--user", "call", "org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems", "ass", "1", &uri(path), ""])
        .stdout(Stdio::null())
        .status();
    if !told.is_ok_and(|s| s.success()) && let Some(folder) = path.parent() {
        let _ = Command::new("xdg-open").arg(folder).status();
    }
}

#[cfg(not(windows))]
fn uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt as _;
    path.as_os_str().as_bytes().iter().fold(String::from("file://"), |mut uri, &byte| {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => uri.push(byte as char),
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
        uri
    })
}

#[cfg(all(test, not(windows)))]
mod tests {
    #[test]
    fn a_path_is_written_as_an_address() {
        assert_eq!(super::uri(std::path::Path::new("/a b/ñ#.md")), "file:///a%20b/%C3%B1%23.md");
    }
}
