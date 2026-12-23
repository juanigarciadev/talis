//! Installing for the current user: the program in `~/.local/share/Programs`, the application menu (a `.desktop` file),
//! its icon and, if asked, the Print Screen key. Nothing here needs administrator rights. Nothing stays running unless
//! asked for: then a copy starts with the session and waits (see `linux::background`).

use std::{
    fs, io,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use talis_shared::{
    i18n::tr,
    plasma_keys::{self, plasma},
    install::{app_slug, data_home, install_dir, install_icon, installed_version, log_failure, remove_icon, replace_exe, roll_back, start_menu_link, write_version},
    setup,
    theme::Lucide,
};

const APP: &str = "Talis Shot";
const EXE: &str = "talis-shot";

/// Print Screen as Qt numbers it (`Qt::Key_Print`).
const PRINT: i32 = 0x0100_0009;

fn installed() -> bool {
    install_dir(APP).is_ok_and(|dir| dir.join(EXE).is_file())
}

/// Where it is remembered that Print Screen was taken from Spectacle, to give it back.
fn taken() -> io::Result<PathBuf> {
    Ok(data_home()?.join("Programs").join(APP).join("print-taken"))
}

/// Print Screen goes from whoever has it to this program, or comes back. The application menu entry is what Plasma runs.
fn set_print_key(on: bool) -> io::Result<()> {
    let entry = format!("{}.desktop", app_slug(APP));
    let ours = plasma_keys::Ours { component: &entry, action: "_launch", name: APP };
    match on {
        true => plasma_keys::take(PRINT, &ours, &taken()?),
        false => plasma_keys::give_back(&ours, &taken()?).and_then(|()| Ok(())),
    }
}

/// What starts the waiting copy with the session; that it is there is what says the option is on.
fn autostart() -> io::Result<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    let config = config.ok_or_else(|| io::Error::other("no HOME"))?;
    Ok(config.join("autostart").join(format!("{}.desktop", app_slug(APP))))
}

fn background_on() -> bool {
    autostart().is_ok_and(|file| file.is_file())
}

/// Ends the waiting copy, if there is one, and waits for it to be gone.
fn stop_waiting() {
    if crate::linux::tell("quit") {
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(50));
            if !crate::linux::tell("alive?") {
                break;
            }
        }
    }
}

/// Starts the waiting copy, on its own: it stays when this program ends. Returns once it answers, so that nothing
/// that comes after starts a second one.
fn start_waiting(target: &Path) -> io::Result<()> {
    Command::new(target).arg("--background").process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    for _ in 0..40 {
        if crate::linux::tell("alive?") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// A path as the `Exec` of a `.desktop` file takes it, between quotes.
fn quoted(path: &Path) -> String {
    path.display().to_string().replace('\\', r"\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`")
}

fn set_background(on: bool) -> io::Result<()> {
    let file = autostart()?;
    if !on {
        stop_waiting();
        return match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let target = install_dir(APP)?.join(EXE);
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(file, format!("[Desktop Entry]\nType=Application\nName={APP}\nExec=\"{}\" --background\nIcon={}\nTerminal=false\nNoDisplay=true\n", quoted(&target), app_slug(APP)))?;
    match crate::linux::tell("alive?") {
        true => Ok(()),
        false => start_waiting(&target),
    }
}

/// Copies this executable to its place and records the version. A running program can be replaced on Linux.
pub fn update() -> io::Result<()> {
    let source = std::env::current_exe()?;
    let dir = install_dir(APP)?;
    let target = dir.join(EXE);
    fs::create_dir_all(&dir)?;
    let old = dir.join("talis-shot.old");
    let swapped = source != target;
    let done = (|| {
        if swapped {
            replace_exe(&source, &target, &old)?;
        }
        write_version(&dir, env!("CARGO_PKG_VERSION"))?;
        // The entry of an earlier version may lack what this one asks of the desktop.
        if start_menu_link(APP)?.is_file() {
            entry(&target)?;
        }
        // The waiting copy is the earlier version: the new one takes its place.
        if background_on() {
            stop_waiting();
            start_waiting(&target)?;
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

/// The entry of the application menu: it starts a capture, which is also what Print Screen runs.
fn entry(target: &std::path::Path) -> io::Result<()> {
    let exec = quoted(target);
    let file = start_menu_link(APP)?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        file,
        format!("[Desktop Entry]\nType=Application\nName={APP}\nComment=Screenshots you can draw on\nExec=\"{exec}\" --capture\nIcon={}\nTerminal=false\nCategories=Graphics;Utility;\nStartupNotify=false\nX-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\nActions=Settings;\n\n[Desktop Action Settings]\nName=Settings\nName[es]=Ajustes\nExec=\"{exec}\" --settings\n", app_slug(APP)),
    )
}

/// Installs: the program, the application menu and, if chosen, the Print Screen key and staying in the background.
pub fn install(print_key: bool, background: bool) -> io::Result<()> {
    update()?;
    let target = install_dir(APP)?.join(EXE);
    install_icon(APP, include_bytes!("../assets/talis-shot.ico"))?;
    entry(&target)?;
    set_print_key(print_key)?;
    set_background(background)
}

/// What the switches of the installer say. Without Plasma there is no key to take, and no switch for it.
fn chosen(on: &[bool]) -> io::Result<()> {
    let key = plasma() && on.first().copied().unwrap_or(false);
    let mut rest = on.iter().copied().skip(usize::from(plasma()));
    install(key, rest.next().unwrap_or(false))?;
    talis_shared::tray::set(APP, &install_dir(APP)?.join(EXE), rest.next().unwrap_or(false))
}

/// Removes the program and gives Print Screen back to Spectacle.
pub fn uninstall() -> io::Result<()> {
    let _ = set_print_key(false);
    let _ = set_background(false);
    let _ = talis_shared::tray::set(APP, std::path::Path::new(""), false);
    let _ = fs::remove_file(start_menu_link(APP)?);
    remove_icon(APP);
    let dir = install_dir(APP)?;
    if dir.exists() {
        // Linux lets a running program be deleted.
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

fn capture() {
    if let Ok(dir) = install_dir(APP) {
        let _ = Command::new(dir.join(EXE)).arg("--capture").spawn();
    }
}

/// What is shown when the installer is opened by hand (`--setup`).
pub fn product() -> setup::Product {
    let mut choices = Vec::new();
    if plasma() {
        // The program that has the key today, by the name Plasma knows it by.
        let before = taken().ok().and_then(|file| plasma_keys::remembered(&file)).map(|s| s.component_name).or_else(|| plasma_keys::holder(PRINT, &format!("{}.desktop", app_slug(APP))).map(|s| s.component_name));
        let detail = match before {
            Some(name) => talis_shared::trf!("Captures with Talis Shot instead of {}. Turning it off gives the key back.", "Captura con Talis Shot en vez de {}. Al apagarlo se le devuelve la tecla.", name),
            None => tr("Captures with Talis Shot. Nobody else uses the key.", "Captura con Talis Shot. Nadie más usa la tecla.").to_owned(),
        };
        choices.push(setup::Choice {
            icon: Lucide::Camera,
            title: tr("Print Screen key", "Tecla Impr Pant").into(),
            detail: detail.into(),
            on: taken().is_ok_and(|file| file.exists()) || !installed(),
        });
    }
    choices.push(setup::Choice {
        icon: Lucide::Zap,
        title: tr("Stay in the background", "Quedar en segundo plano").into(),
        detail: tr("Opens at once: it starts with your session and waits, using some memory.", "Abre al instante: arranca con la sesión y espera, ocupando algo de memoria.").into(),
        on: background_on(),
    });
    choices.push(talis_shared::tray::choice(talis_shared::tray::enabled(APP)));
    setup::Product {
        name: APP,
        version: env!("CARGO_PKG_VERSION"),
        icon: Lucide::Camera,
        installed: installed() && installed_version(&install_dir(APP).unwrap_or_default()).is_some(),
        choices,
        install: chosen,
        open: || Command::new(install_dir(APP)?.join(EXE)).arg("--capture").spawn().map(drop),
        tip: plasma().then(|| setup::Tip {
            choice: 0,
            keys: vec!["Print".into()],
            text: tr("captures the screen", "captura la pantalla").into(),
            button: tr("Try it now", "Probarlo ahora").into(),
            run: capture,
        }),
    }
}
