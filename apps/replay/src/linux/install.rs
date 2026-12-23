//! Installing for the current user: the program in `~/.local/share/Programs`, the application menu, its icon and the
//! start with the session. Nothing here needs administrator rights.

use std::{fs, io, os::unix::process::CommandExt as _, path::{Path, PathBuf}, process::{Command, Stdio}};

use talis_shared::{i18n::tr, setup, theme::Lucide};
use crate::config;
use talis_shared::install::{app_slug, installed_version, install_dir, install_icon, log_failure, remove_icon, replace_exe, roll_back, start_menu_link, write_version};

pub const APP: &str = "Talis Replay";
const EXE: &str = "talis-replay";
/// What the desktop calls this program: its shortcuts are kept under this name.
pub const APP_ID: &str = "dev.talis.Replay";

fn config_home() -> io::Result<PathBuf> {
    let set = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
    set.or_else(|| std::env::home_dir().map(|home| home.join(".config"))).ok_or_else(|| io::Error::other("no HOME"))
}

pub fn autostart() -> io::Result<PathBuf> {
    Ok(config_home()?.join("autostart").join(format!("{}.desktop", app_slug(APP))))
}

/// The installed program, or this one if it is not installed.
pub fn program() -> io::Result<PathBuf> {
    let installed = install_dir(APP)?.join(EXE);
    match installed.is_file() {
        true => Ok(installed),
        false => std::env::current_exe(),
    }
}

/// A path as the `Exec` of a `.desktop` file takes it, between quotes.
fn quoted(path: &Path) -> String {
    path.display().to_string().replace('\\', r"\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`")
}

pub fn set_autostart(on: bool) -> io::Result<()> {
    let file = autostart()?;
    if !on {
        return match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(file, format!("[Desktop Entry]\nType=Application\nName={APP}\nExec=\"{}\" --background\nIcon={}\nTerminal=false\nNoDisplay=true\n", quoted(&program()?), app_slug(APP)))
}

/// The entry of the application menu, and the one the desktop knows the program by (for its shortcuts).
fn entries(target: &Path) -> io::Result<()> {
    let exec = quoted(target);
    let file = start_menu_link(APP)?;
    let folder = file.parent().ok_or_else(|| io::Error::other("no folder"))?;
    fs::create_dir_all(folder)?;
    let icon = app_slug(APP);
    fs::write(&file, format!("[Desktop Entry]\nType=Application\nName={APP}\nComment=Save the last seconds of the screen\nExec=\"{exec}\"\nIcon={icon}\nTerminal=false\nCategories=AudioVideo;Video;\nStartupWMClass={APP_ID}\nActions=Save;Record;\n\n[Desktop Action Save]\nName=Save clip\nName[es]=Guardar clip\nExec=\"{exec}\" --save\n\n[Desktop Action Record]\nName=Record\nName[es]=Grabar\nExec=\"{exec}\" --record\n"))?;
    fs::write(folder.join(format!("{APP_ID}.desktop")), format!("[Desktop Entry]\nType=Application\nName={APP}\nExec=\"{exec}\"\nIcon={icon}\nTerminal=false\nNoDisplay=true\n"))
}

/// Copies this executable to its place, records the version and starts the new recorder in place of the old.
pub fn update() -> io::Result<()> {
    let source = std::env::current_exe()?;
    let dir = install_dir(APP)?;
    let target = dir.join(EXE);
    fs::create_dir_all(&dir)?;
    let old = dir.join("talis-replay.old");
    let swapped = source != target;
    let done = (|| {
        if swapped {
            replace_exe(&source, &target, &old)?;
        }
        write_version(&dir, env!("CARGO_PKG_VERSION"))?;
        entries(&target)?;
        install_icon(APP, include_bytes!("../../assets/talis-replay.ico"))?;
        if super::stop_recorder() {
            start_recorder(&target)?;
        }
        Ok(())
    })();
    if let Err(e) = &done {
        let restored = swapped && roll_back(&target, &old);
        log_failure(&dir, env!("CARGO_PKG_VERSION"), e, restored);
    }
    let _ = fs::remove_file(old);
    done
}

pub fn start_recorder(target: &Path) -> io::Result<()> {
    Command::new(target).arg("--background").process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(drop)
}

pub fn install(at_login: bool) -> io::Result<()> {
    update()?;
    set_autostart(at_login)?;
    start_recorder(&program()?)
}

fn set_tray(on: bool) {
    let mut chosen = config::current();
    chosen.tray = on;
    config::save(&chosen);
    config::reload();
}

/// What the installer's window shows (`--setup`).
pub fn product() -> setup::Product {
    let installed = install_dir(APP).is_ok_and(|dir| dir.join(EXE).is_file() && installed_version(&dir).is_some());
    let at_login = setup::Choice {
        icon: Lucide::Zap,
        title: tr("Record from the start", "Grabar desde el inicio").into(),
        detail: tr("Starts with your session and keeps the last seconds in memory.", "Arranca con la sesión y guarda en memoria los últimos segundos.").into(),
        on: !installed || autostart().is_ok_and(|file| file.is_file()),
    };
    setup::Product {
        name: APP,
        version: env!("CARGO_PKG_VERSION"),
        icon: Lucide::Clapperboard,
        installed,
        choices: vec![at_login, talis_shared::tray::choice(installed && config::current().tray)],
        install: |on| {
            set_tray(on.get(1).copied().unwrap_or(false));
            install(on.first().copied().unwrap_or(false))
        },
        open: || Command::new(program()?).spawn().map(drop),
        tip: None,
    }
}

pub fn uninstall() -> io::Result<()> {
    super::stop_recorder();
    set_autostart(false)?;
    let link = start_menu_link(APP)?;
    if let Some(folder) = link.parent() {
        let _ = fs::remove_file(folder.join(format!("{APP_ID}.desktop")));
    }
    let _ = fs::remove_file(link);
    remove_icon(APP);
    let dir = install_dir(APP)?;
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}
