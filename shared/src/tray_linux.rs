//! The icon as the desktop's tray takes it (StatusNotifierItem), over D-Bus. A name on the session bus says which
//! program's icon it is, so that there is one, and it can be ended.

use std::{collections::HashMap, fs, io, path::{Path, PathBuf}, sync::mpsc};

use zbus::zvariant::Value;

use super::Tray;
use crate::install::app_slug;

fn autostart(name: &str) -> io::Result<PathBuf> {
    let set = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
    let config = set.or_else(|| std::env::home_dir().map(|home| home.join(".config"))).ok_or_else(|| io::Error::other("no HOME"))?;
    Ok(config.join("autostart").join(format!("{}-tray.desktop", app_slug(name))))
}

pub fn enabled(name: &str) -> bool {
    autostart(name).is_ok_and(|file| file.is_file())
}

pub fn set_autostart(name: &str, program: &Path, on: bool) -> io::Result<()> {
    let file = autostart(name)?;
    if !on {
        return match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let program = program.display().to_string().replace('\\', r"\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`");
    fs::write(file, format!("[Desktop Entry]\nType=Application\nName={name}\nExec=\"{program}\" --tray\nIcon={}\nTerminal=false\nNoDisplay=true\n", app_slug(name)))
}

fn bus_name(name: &str) -> String {
    format!("dev.talis.Tray.{}", app_slug(name).replace('-', "_"))
}

/// Ends the icon that is there, if any.
pub fn stop(name: &str) {
    let _ = (|| -> zbus::Result<()> {
        let connection = zbus::blocking::Connection::session()?;
        let dbus = |method: &str| connection.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), method, &bus_name(name).as_str());
        let pid: u32 = dbus("GetConnectionUnixProcessID")?.body().deserialize()?;
        if pid != std::process::id() {
            // SAFETY: a signal to a process of ours; nothing is shared with it.
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
            // Until it is gone, a new one could not take the name.
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(25));
                if dbus("GetConnectionUnixProcessID").is_err() {
                    break;
                }
            }
        }
        Ok(())
    })();
}

struct Icon {
    tray: std::sync::Arc<Tray>,
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Icon {
    fn activate(&self, _x: i32, _y: i32) {
        self.tray.chosen(0);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        self.tray.chosen(0);
    }

    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> String {
        app_slug(self.tray.name)
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        self.tray.name
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> u32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        app_slug(self.tray.name)
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> zbus::zvariant::ObjectPath<'_> {
        zbus::zvariant::ObjectPath::from_static_str_unchecked(MENU_PATH)
    }
}

const MENU_PATH: &str = "/MenuBar";

/// The desktop draws the menu from this (`com.canonical.dbusmenu`). Entries are numbered from 1.
struct Menu {
    tray: std::sync::Arc<Tray>,
    quit: mpsc::Sender<()>,
}

type Properties = HashMap<String, Value<'static>>;
type Entry = (i32, Properties, Vec<Value<'static>>);

impl Menu {
    fn properties(&self, id: i32) -> Properties {
        let found = match id {
            0 => Some(("children-display", "submenu".to_owned())),
            n => self.tray.labels().get(n as usize - 1).map(|label| ("label", label.clone())),
        };
        found.map(|(key, value)| (key.to_owned(), Value::from(value))).into_iter().collect()
    }

    fn ids(&self) -> std::ops::RangeInclusive<i32> {
        1..=self.tray.labels().len() as i32
    }
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, Entry) {
        let children = if parent == 0 { self.ids().map(|id| Value::from((id, self.properties(id), Vec::<Value>::new()))).collect() } else { Vec::new() };
        (1, (parent, self.properties(parent), children))
    }

    fn get_group_properties(&self, ids: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Properties)> {
        let ids = if ids.is_empty() { self.ids().collect() } else { ids };
        ids.into_iter().map(|id| (id, self.properties(id))).collect()
    }

    fn get_property(&self, id: i32, name: &str) -> zbus::fdo::Result<Value<'static>> {
        self.properties(id).remove(name).ok_or_else(|| zbus::fdo::Error::InvalidArgs(name.to_owned()))
    }

    fn event(&self, id: i32, event: &str, _data: Value<'_>, _timestamp: u32) {
        if event == "clicked" && id > 0 && !self.tray.chosen(id as usize - 1) {
            let _ = self.quit.send(());
        }
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
}

pub fn run(tray: Tray) {
    let name = bus_name(tray.name);
    let tray = std::sync::Arc::new(tray);
    let (quit, asked) = mpsc::channel();
    let shown = (|| -> zbus::Result<zbus::blocking::Connection> {
        // Another copy holding the name makes this fail: one icon is enough.
        let connection = zbus::blocking::connection::Builder::session()?
            .serve_at("/StatusNotifierItem", Icon { tray: tray.clone() })?
            .serve_at(MENU_PATH, Menu { tray: tray.clone(), quit })?
            .build()?;
        connection.request_name_with_flags(name.as_str(), zbus::fdo::RequestNameFlags::DoNotQueue.into())?;
        let item = connection.unique_name().map(|n| n.to_string()).unwrap_or_default();
        connection.call_method(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", Some("org.kde.StatusNotifierWatcher"), "RegisterStatusNotifierItem", &item.as_str())?;
        Ok(connection)
    })();
    match shown {
        // Waits doing nothing until "Quit".
        Ok(_connection) => drop(asked.recv()),
        Err(e) => eprintln!("No tray icon: {e}"),
    }
}
