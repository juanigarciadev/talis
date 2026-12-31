//! "Open in terminal": the terminal the user has chosen, started in a folder.

use std::{
    path::Path,
    process::Command,
};
#[cfg(not(windows))]
use std::process::Stdio;

#[cfg(not(windows))]
fn quiet(mut command: Command) -> bool {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}

/// Windows Terminal if it is there, and the command prompt if not. Which window a command prompt opens in is the
/// terminal chosen in the system's settings.
#[cfg(windows)]
pub fn open(dir: &Path) -> bool {
    use std::os::windows::process::CommandExt as _;
    let mut windows_terminal = Command::new("wt.exe");
    windows_terminal.arg("-d").arg(dir);
    if windows_terminal.spawn().is_ok() {
        return true;
    }
    const NEW_CONSOLE: u32 = 0x10;
    Command::new("cmd.exe").current_dir(dir).creation_flags(NEW_CONSOLE).spawn().is_ok()
}

#[cfg(not(windows))]
pub use linux::{icon, open};

#[cfg(not(windows))]
mod linux {
    use super::*;
    use crate::desktop_linux;
    use std::path::PathBuf;

    /// Looked for when the desktop says nothing, the most likely first.
    const KNOWN: [&str; 9] = ["konsole", "ptyxis", "kgx", "gnome-terminal", "xfce4-terminal", "alacritty", "kitty", "foot", "xterm"];

    fn output(program: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    }

    fn installed(name: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
    }

    /// The program of the chosen terminal: what Plasma or GNOME have set, `$TERMINAL`, or the first one installed.
    fn chosen() -> Option<String> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
        let set = if desktop.contains("kde") {
            output("kreadconfig6", &["--file", "kdeglobals", "--group", "General", "--key", "TerminalApplication"])
        } else if desktop.contains("gnome") {
            output("gsettings", &["get", "org.gnome.desktop.default-applications.terminal", "exec"])
        } else {
            None
        };
        // Plasma writes the whole command; only the program is of use here.
        let program = |text: String| desktop_linux::words(&text).into_iter().next();
        set.and_then(program)
            .or_else(|| std::env::var("TERMINAL").ok().and_then(program))
            .filter(|p| installed(p))
            .or_else(|| KNOWN.iter().find(|p| installed(p)).map(|p| (*p).to_owned()))
    }

    /// The icon of the chosen terminal, if its theme has one.
    pub fn icon() -> Option<PathBuf> {
        let chosen = chosen()?;
        let program = Path::new(&chosen).file_name()?;
        desktop_linux::programs()
            .into_iter()
            .find(|entry| entry.target.as_deref().and_then(Path::file_name) == Some(program))
            .and_then(|entry| desktop_linux::icon_of(&entry.file))
    }

    pub fn open(dir: &Path) -> bool {
        let Some(program) = chosen() else { return false };
        let mut command = Command::new(&program);
        // These are served by a process that is already running, or have a folder of their own set: they are told.
        match Path::new(&program).file_name().and_then(|n| n.to_str()).unwrap_or_default() {
            "konsole" => _ = command.arg("--workdir").arg(dir),
            "gnome-terminal" | "xfce4-terminal" => _ = command.arg("--working-directory").arg(dir),
            "ptyxis" => _ = command.arg("--new-window").arg("--working-directory").arg(dir),
            _ => {}
        }
        command.current_dir(dir);
        quiet(command)
    }
}
