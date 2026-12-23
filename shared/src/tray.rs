//! "Icon in the tray", for a program that does not otherwise stay running: a copy of it (`--tray`) that only holds the
//! icon and starts with the session. A click opens the program; the menu has what it offers and "Quit". Whether the
//! option is on is whether that start with the session is there.
//!
//! For programs that already stay running and have their icon, [`hidden`] remembers that the person does not want it.

use std::{fs, io, path::Path, process::Command};

use crate::{i18n::tr, setup, theme::Lucide};
use crate::install::install_dir;

pub struct Tray {
    /// "Talis Notes".
    pub name: &'static str,
    /// What a click on the icon runs the program with.
    pub open: &'static [&'static str],
    /// More entries of the menu: what each says and what it runs the program with.
    pub items: Vec<(&'static str, &'static [&'static str])>,
}

impl Tray {
    fn run_program(&self, args: &[&str]) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).args(args).spawn().map(|mut child| std::thread::spawn(move || child.wait()));
        }
    }

    /// What the menu says, in order: opening, its own entries and quitting.
    fn labels(&self) -> Vec<String> {
        let open = crate::trf!("Open {}", "Abrir {}", self.name);
        std::iter::once(open).chain(self.items.iter().map(|item| item.0.to_owned())).chain([tr("Quit", "Salir").to_owned()]).collect()
    }

    /// The entry at `index` of [`Tray::labels`] was chosen. `false` for "Quit".
    fn chosen(&self, index: usize) -> bool {
        match index {
            0 => self.run_program(self.open),
            n => match self.items.get(n - 1) {
                Some(item) => self.run_program(item.1),
                None => return false,
            },
        }
        true
    }
}

/// The switch of an installer and of the settings: off unless asked for.
pub fn choice(on: bool) -> setup::Choice {
    setup::Choice {
        icon: Lucide::PanelBottom,
        title: tr("Icon in the tray", "Ícono en la bandeja").into(),
        detail: tr("Next to the clock, to open it from there.", "Junto al reloj, para abrirlo desde ahí.").into(),
        on,
    }
}

/// The person does not want the icon of a program that stays running anyway.
pub fn hidden(name: &str) -> bool {
    install_dir(name).is_ok_and(|dir| dir.join("no-icon").is_file())
}

pub fn set_hidden(name: &str, hide: bool) -> io::Result<()> {
    let dir = install_dir(name)?;
    let file = dir.join("no-icon");
    match hide {
        true => fs::create_dir_all(dir).and_then(|()| fs::write(file, "")),
        false => match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// Whether the icon is asked for.
pub fn enabled(name: &str) -> bool {
    sys::enabled(name)
}

/// Turns the icon on, from now and with every session, or off. `program` is what stays with it.
pub fn set(name: &str, program: &Path, on: bool) -> io::Result<()> {
    sys::stop(name);
    sys::set_autostart(name, program, on)?;
    if on {
        let mut command = Command::new(program);
        command.arg("--tray");
        crate::install::start_staying(command)?;
    }
    Ok(())
}

/// The `--tray` program: returns when the person quits it, or at once if it is already there.
pub fn run(tray: Tray) {
    sys::run(tray)
}

#[cfg(not(windows))]
#[path = "tray_linux.rs"]
mod sys;
#[cfg(windows)]
#[path = "tray_windows.rs"]
mod sys;
