//! Linux: `wl-clipboard` watches and fills the clipboard (the compositor must offer data control: Plasma, Sway and
//! Hyprland do). On Plasma the shortcut is this process's own, told by a signal: nothing is started on each press. On
//! another desktop the user binds `--clipboard-show` by hand.

use std::{
    fs,
    io::{self, BufRead as _, BufReader, Read, Write},
    os::unix::{
        net::{UnixListener, UnixStream},
        process::CommandExt as _,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use futures::channel::mpsc::UnboundedSender;
use talis_shared::{
    install::{data_home, install_dir},
    plasma_keys, shortcut,
};

use super::{Event, history};

/// The name of its desktop entries.
const ID: &str = "dev.talis.Clipboard";
const NAME: &str = "Talis Clipboard";
/// What Plasma's shortcut service knows it as. Not the name of a desktop entry: those are run instead of told.
const COMPONENT: &str = "talis-clipboard";
const ACTION: &str = "show";

fn ours() -> plasma_keys::Ours<'static> {
    plasma_keys::Ours { component: COMPONENT, action: ACTION, name: NAME }
}

fn shortcut_service(method: &str, signature: &[&str]) {
    let _ = Command::new("busctl").args(["--user", "call", "org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel", method]).args(signature).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Says the action is here, so that its key is watched, with whatever key is saved for it.
fn attend(shortcut: &str) {
    let Some(key) = qt_key(shortcut).filter(|_| plasma_keys::plasma() && super::folder().join("key-taken").exists()) else { return };
    let key = key.to_string();
    shortcut_service("doRegister", &["as", "4", COMPONENT, ACTION, NAME, NAME]);
    // 2: it is present. Without 4, a key changed in the system's settings stays.
    shortcut_service("setShortcut", &["asaiu", "4", COMPONENT, ACTION, NAME, NAME, "1", &key, "2"]);
}

/// Tells each press of the shortcut.
fn pressed(events: UnboundedSender<Event>) -> zbus::Result<()> {
    let connection = zbus::blocking::Connection::session()?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.kde.kglobalaccel.Component")?
        .member("globalShortcutPressed")?
        .path("/component/talis_clipboard")?
        .build();
    for message in zbus::blocking::MessageIterator::for_match_rule(rule, &connection, None)? {
        message?;
        if events.unbounded_send(Event::Show).is_err() {
            break;
        }
    }
    Ok(())
}

fn socket() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from).join("talis-files-clipboard.sock")
}

fn send(word: &str) -> bool {
    UnixStream::connect(socket()).and_then(|mut stream| stream.write_all(word.as_bytes())).is_ok()
}

pub fn ask_to_show() -> bool {
    send("show")
}

fn paste(args: &[&str]) -> Option<Vec<u8>> {
    let mut child = Command::new("wl-paste").args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut data = Vec::new();
    // One more than the largest taken: whatever is longer is cut here and then refused.
    let read = child.stdout.take()?.take(history::IMAGE_LIMIT as u64 + 1).read_to_end(&mut data);
    let _ = child.kill();
    let done = child.wait().ok()?;
    (read.is_ok() && (done.success() || data.len() > history::IMAGE_LIMIT)).then_some(data)
}

/// What is on the clipboard now, unless it is a password.
fn read() -> Option<Event> {
    let types = String::from_utf8(paste(&["--list-types"])?).ok()?;
    let has = |wanted: &str| types.lines().any(|t| t == wanted);
    // Password managers say so; KDE's convention.
    if has("x-kde-passwordManagerHint") && paste(&["--type", "x-kde-passwordManagerHint"]).is_some_and(|v| v == b"secret") {
        return None;
    }
    // Text wins: an office program offers a picture of the cells next to them.
    if let Some(kind) = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"].into_iter().find(|k| has(k)) {
        return Some(Event::Text(String::from_utf8(paste(&["--no-newline", "--type", kind])?).ok()?));
    }
    let image = types.lines().find(|t| *t == "image/png").or_else(|| types.lines().find(|t| t.starts_with("image/")))?;
    paste(&["--type", image]).map(Event::Image)
}

/// `wl-paste --watch` says when something is copied.
fn watch(events: UnboundedSender<Event>) {
    let mut command = Command::new("wl-paste");
    command.args(["--watch", "echo"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // It goes when this process goes.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let Ok(mut child) = command.spawn() else { return };
    let Some(out) = child.stdout.take() else { return };
    for line in BufReader::new(out).lines() {
        if line.is_err() {
            break;
        }
        if let Some(event) = read()
            && events.unbounded_send(event).is_err()
        {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn listen(events: UnboundedSender<Event>, shortcut: String) {
    let keys = events.clone();
    std::thread::spawn(move || pressed(keys));
    std::thread::spawn(move || attend(&shortcut));
    let path = socket();
    let _ = fs::remove_file(&path);
    if let Ok(listener) = UnixListener::bind(&path) {
        let events = events.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut word = String::new();
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                if stream.take(64).read_to_string(&mut word).is_ok() {
                    match word.trim() {
                        "show" => drop(events.unbounded_send(Event::Show)),
                        "quit" => std::process::exit(0),
                        _ => {}
                    }
                }
            }
        });
    }
    // The watcher must be started by a thread that lives as long as the process (see `pre_exec`).
    std::thread::spawn(move || watch(events));
}

/// The desktop keeps the shortcut, not this process.
pub fn use_shortcut(_shortcut: &str) {}

/// Both the clipboard and the selection: `Shift+Insert`, which pastes, takes one or the other depending on the program.
fn copy(kind: &str, data: &[u8]) -> bool {
    // A desktop without a selection still has the clipboard.
    give(&["--primary", "--type", kind], data);
    give(&["--type", kind], data)
}

fn give(args: &[&str], data: &[u8]) -> bool {
    let child = Command::new("wl-copy").args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = child else { return false };
    let written = child.stdin.take().is_some_and(|mut input| input.write_all(data).is_ok());
    child.wait().is_ok_and(|s| s.success()) && written
}

pub fn copy_text(text: &str) -> bool {
    copy("text/plain;charset=utf-8", text.as_bytes())
}

pub fn copy_image(png: &Path) -> bool {
    fs::read(png).is_ok_and(|data| copy("image/png", &data))
}

/// Presses `Shift+Insert` where the keyboard is. `Ctrl+V` would not paste in a terminal. Only Plasma lets a program
/// do this without asking each time; elsewhere what was chosen is on the clipboard, to be pasted by hand.
pub fn paste_keys() {
    let _ = press(&[42, 110]);
}

/// Presses the keys, numbered as Linux does, and lets them go the other way round.
fn press(keys: &[u32]) -> Option<()> {
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, globals::{GlobalListContents, registry_queue_init}, protocol::wl_registry};
    use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput;

    struct State;
    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<OrgKdeKwinFakeInput, ()> for State {
        fn event(_: &mut Self, _: &OrgKdeKwinFakeInput, _: <OrgKdeKwinFakeInput as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    let connection = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection).ok()?;
    // Version 4 is the first with keys.
    let input: OrgKdeKwinFakeInput = globals.bind(&queue.handle(), 4..=5, ()).ok()?;
    input.authenticate(NAME.into(), "Paste what was chosen".into());
    for &key in keys {
        input.keyboard_key(key, 1);
    }
    for &key in keys.iter().rev() {
        input.keyboard_key(key, 0);
    }
    queue.roundtrip(&mut State).ok()?;
    Some(())
}

/// The key as Qt numbers it: the modifiers and the key added together.
fn qt_key(text: &str) -> Option<i32> {
    let (modifiers, key) = shortcut::keys(text)?;
    let modifiers: i32 = [(8, 0x1000_0000), (1, 0x0800_0000), (2, 0x0400_0000), (4, 0x0200_0000)].iter().filter(|(bit, _)| modifiers & bit != 0).map(|(_, qt)| qt).sum();
    let key = match key {
        0x2C => 0x0100_0009,
        0x70..=0x87 => 0x0100_0030 + (key as i32 - 0x70),
        _ => key as i32,
    };
    Some(modifiers | key)
}

fn quoted(path: &Path) -> String {
    path.display().to_string().replace('\\', r"\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`")
}

fn entry(exe: &Path, argument: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={NAME}\nExec=\"{}\" {argument}\nIcon=edit-paste\nTerminal=false\nNoDisplay=true\n", quoted(exe))
}

/// The key goes to this program, or back to whoever had it (Klipper, for Meta+V). Only on Plasma.
fn set_key(wanted: Option<&str>) -> io::Result<()> {
    let ours = ours();
    let taken = super::folder().join("key-taken");
    // Which one was asked for last: taking it again would undo what the user changed in the system's settings.
    let asked = super::folder().join("key");
    if !plasma_keys::plasma() || (wanted.is_some() && fs::read_to_string(&asked).ok().as_deref() == wanted && taken.exists()) {
        return Ok(());
    }
    if taken.exists() {
        plasma_keys::give_back(&ours, &taken)?;
    }
    let _ = fs::remove_file(&asked);
    if let Some((text, key)) = wanted.and_then(|w| Some((w, qt_key(w)?))) {
        plasma_keys::take(key, &ours, &taken)?;
        fs::create_dir_all(super::folder())?;
        fs::write(asked, text)?;
    }
    Ok(())
}

pub fn sync(on: bool, shortcut: &str) -> io::Result<()> {
    let autostart = talis_shared::theme::config_dir().join("autostart").join(format!("{ID}.desktop"));
    let menu = data_home()?.join("applications").join(format!("{ID}.desktop"));
    if !on {
        set_key(None)?;
        send("quit");
        for file in [autostart, menu] {
            match fs::remove_file(file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        return Ok(());
    }
    let exe = install_dir(crate::system::APP)?.join("talis-files");
    let start = format!("{}X-GNOME-Autostart-enabled=true\n", entry(&exe, "--clipboard"));
    for (file, text) in [(menu, entry(&exe, "--clipboard-show")), (autostart, start)] {
        fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
        fs::write(file, text)?;
    }
    set_key(Some(shortcut))?;
    if UnixStream::connect(socket()).is_err() {
        Command::new(exe).arg("--clipboard").process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    }
    Ok(())
}

/// Ends the running one, for an update to start the new one.
pub fn quit() {
    send("quit");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_numbered_as_qt_does() {
        assert_eq!(qt_key("Win+V"), Some(0x1000_0056));
        assert_eq!(qt_key("Ctrl+Alt+F2"), Some(0x0400_0000 | 0x0800_0000 | 0x0100_0031));
        assert_eq!(qt_key("V"), None);
    }
}
