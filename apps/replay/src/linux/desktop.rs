//! The recorder's place in the desktop: the global shortcuts (from the desktop's portal) and the icon next to the
//! clock (StatusNotifierItem). Everything they do is an order to the recorder's own socket.

use std::{collections::HashMap, time::Duration};

use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use futures::StreamExt as _;
use talis_shared::{i18n::tr, plasma_keys, shortcut};
use zbus::zvariant::Value;

use super::{install::APP_ID, tell};
use crate::config::{self, Config};

/// Each shortcut: its name, what it says, the keys chosen and the order it gives.
fn wanted(c: &Config) -> [(&'static str, &'static str, String, String); 3] {
    [
        ("save", tr("Save clip", "Guardar clip"), c.shortcut.clone(), "save".into()),
        ("save-long", tr("Save long clip", "Guardar clip largo"), c.shortcut2.clone(), format!("save {}", c.seconds2)),
        ("record", tr("Start or finish recording", "Empezar o terminar de grabar"), c.record_shortcut.clone(), "record".into()),
    ]
}

/// The keys as Qt numbers them, which is what Plasma takes.
fn qt_key(written: &str) -> Option<i32> {
    let (modifiers, key) = shortcut::keys(written)?;
    let mut qt = match key {
        0x2C => 0x0100_0009,
        0x70..=0x87 => 0x0100_0030 + (key - 0x70) as i32,
        _ => key as i32,
    };
    for (bit, flag) in [(1, 0x0800_0000), (2, 0x0400_0000), (4, 0x0200_0000), (8, 0x1000_0000)] {
        if modifiers & bit != 0 {
            qt |= flag;
        }
    }
    Some(qt)
}

/// The keys as the portal writes them: `CTRL+ALT+s`.
fn trigger(written: &str) -> String {
    let parts: Vec<String> = written.split('+').map(|part| match part {
        "Ctrl" => "CTRL".into(),
        "Alt" => "ALT".into(),
        "Shift" => "SHIFT".into(),
        "Win" => "LOGO".into(),
        "PrintScreen" => "Print".into(),
        key if key.len() == 1 => key.to_lowercase(),
        key => key.into(),
    }).collect();
    parts.join("+")
}

async fn shortcuts() -> Result<(), ashpd::Error> {
    // A program that is not in a sandbox has to say who it is, or the portal does not know it.
    let _ = ashpd::register_host_app(ashpd::AppID::try_from(APP_ID)?).await;
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let c = config::current();
    let list: Vec<NewShortcut> = wanted(&c)
        .iter()
        .filter(|w| !w.2.is_empty())
        .map(|w| NewShortcut::new(w.0, w.1).preferred_trigger(trigger(&w.2).as_str()))
        .collect();
    portal.bind_shortcuts(&session, &list, None, BindShortcutsOptions::default()).await?.response()?;
    apply_keys();
    let mut activated = portal.receive_activated().await?;
    while let Some(event) = activated.next().await {
        if let Some(order) = wanted(&config::current()).into_iter().find(|w| w.0 == event.shortcut_id()).map(|w| w.3) {
            std::thread::spawn(move || tell(&order));
        }
    }
    Ok(())
}

/// Plasma keeps what was proposed only as the default: the keys chosen here are given to it.
pub fn apply_keys() {
    if !plasma_keys::plasma() {
        return;
    }
    for (name, label, written, _) in wanted(&config::current()) {
        let keys: Vec<i32> = qt_key(&written).into_iter().collect();
        // Registered before under the name of whatever opened the recorder: a key has one owner, so it is freed.
        for &key in &keys {
            // One at a time: there may be several.
            for _ in 0..8 {
                let Some(other) = plasma_keys::holder(key, APP_ID).filter(|h| h.action == name && h.action_name == label) else { break };
                plasma_keys::set_keys(&other.component, &other.action, &other.component_name, &other.action_name, &[]);
            }
        }
        if !plasma_keys::set_keys(APP_ID, name, super::install::APP, label, &keys) {
            eprintln!("The shortcut {written} could not be taken.");
        }
    }
}

const MENU_PATH: &str = "/MenuBar";
const SAVE: i32 = 1;
const RECORD: i32 = 2;
const PAUSE: i32 = 3;
const OPEN: i32 = 4;
const SETTINGS: i32 = 5;
const QUIT: i32 = 6;
const SEPARATOR: i32 = 7;

fn open(page: &str) {
    if let Ok(exe) = super::install::program() {
        let _ = std::process::Command::new(exe).arg(page).spawn();
    }
}

struct Icon;

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Icon {
    fn activate(&self, _x: i32, _y: i32) {
        open("--library");
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        std::thread::spawn(|| tell("save"));
    }

    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        "talis-replay"
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        "Talis Replay"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> u32 {
        0
    }

    /// The icon `--setup` put in the icon theme; while recording, the desktop's own red dot.
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        match super::RECORDING.load(std::sync::atomic::Ordering::Relaxed) {
            true => "media-record",
            false => "talis-replay",
        }
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> zbus::zvariant::ObjectPath<'_> {
        zbus::zvariant::ObjectPath::from_static_str_unchecked(MENU_PATH)
    }

    #[zbus(signal)]
    async fn new_icon(emitter: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
}

struct Menu;

type Properties = HashMap<String, Value<'static>>;
type Entry = (i32, Properties, Vec<Value<'static>>);

fn entries() -> Vec<i32> {
    let mut all = vec![SAVE, RECORD, PAUSE, SEPARATOR, OPEN, SETTINGS, QUIT];
    all.retain(|id| *id != PAUSE || super::RECORDING.load(std::sync::atomic::Ordering::Relaxed));
    all
}

fn properties(id: i32) -> Properties {
    let recording = super::RECORDING.load(std::sync::atomic::Ordering::Relaxed);
    let paused = super::PAUSED.load(std::sync::atomic::Ordering::Relaxed);
    let (key, value) = match id {
        0 => ("children-display", "submenu"),
        SAVE => ("label", tr("Save clip", "Guardar clip")),
        RECORD if recording => ("label", tr("Finish recording", "Terminar la grabación")),
        RECORD => ("label", tr("Record", "Grabar")),
        PAUSE if paused => ("label", tr("Resume", "Reanudar")),
        PAUSE => ("label", tr("Pause", "Pausar")),
        SEPARATOR => ("type", "separator"),
        OPEN => ("label", tr("Open Talis Replay", "Abrir Talis Replay")),
        SETTINGS => ("label", tr("Settings", "Ajustes")),
        QUIT => ("label", tr("Quit", "Salir")),
        _ => return Properties::new(),
    };
    Properties::from([(key.to_owned(), Value::from(value.to_owned()))])
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, Entry) {
        let children = if parent == 0 { entries() } else { Vec::new() };
        let children = children.into_iter().map(|id| Value::from((id, properties(id), Vec::<Value>::new()))).collect();
        (super::REVISION.load(std::sync::atomic::Ordering::Relaxed), (parent, properties(parent), children))
    }

    fn get_group_properties(&self, ids: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Properties)> {
        let ids = if ids.is_empty() { entries() } else { ids };
        ids.into_iter().map(|id| (id, properties(id))).collect()
    }

    fn get_property(&self, id: i32, name: &str) -> zbus::fdo::Result<Value<'static>> {
        properties(id).remove(name).ok_or_else(|| zbus::fdo::Error::InvalidArgs(name.to_owned()))
    }

    fn event(&self, id: i32, event: &str, _data: Value<'_>, _timestamp: u32) {
        if event != "clicked" {
            return;
        }
        match id {
            SAVE | RECORD | PAUSE | QUIT => {
                let order = match id {
                    SAVE => "save",
                    RECORD => "record",
                    PAUSE => "pause",
                    _ => "quit",
                };
                // The recorder is what serves this: it is not kept waiting for its own answer.
                std::thread::spawn(move || tell(order));
            }
            OPEN => open("--library"),
            SETTINGS => open("--settings"),
            _ => {}
        }
    }

    fn about_to_show(&self, _id: i32) -> bool {
        true
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    #[zbus(signal)]
    async fn layout_updated(emitter: &zbus::object_server::SignalEmitter<'_>, revision: u32, parent: i32) -> zbus::Result<()>;
}

pub fn icon() -> zbus::Result<zbus::blocking::Connection> {
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    let connection = zbus::blocking::connection::Builder::session()?.name(name.as_str())?.serve_at("/StatusNotifierItem", Icon)?.serve_at(MENU_PATH, Menu)?.build()?;
    connection.call_method(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", Some("org.kde.StatusNotifierWatcher"), "RegisterStatusNotifierItem", &name.as_str())?;
    Ok(connection)
}

/// Tells the desktop that the icon and its menu changed.
pub fn changed(connection: &zbus::blocking::Connection) {
    let revision = super::REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let server = connection.object_server();
    if let Ok(icon) = server.interface::<_, Icon>("/StatusNotifierItem") {
        let _ = zbus::block_on(Icon::new_icon(icon.signal_emitter()));
    }
    if let Ok(menu) = server.interface::<_, Menu>(MENU_PATH) {
        let _ = zbus::block_on(Menu::layout_updated(menu.signal_emitter(), revision, 0));
    }
}

/// Binds the shortcuts in a thread of its own, again every time the session with the portal ends.
pub fn listen_shortcuts() {
    std::thread::spawn(|| {
        loop {
            if let Err(e) = futures::executor::block_on(shortcuts()) {
                eprintln!("Global shortcuts: {e}");
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_as_the_desktop_writes_them() {
        assert_eq!(qt_key("Ctrl+Alt+S"), Some(0x0C00_0000 | 0x53));
        assert_eq!(qt_key("F9"), Some(0x0100_0038));
        assert_eq!(trigger("Ctrl+Win+S"), "CTRL+LOGO+s");
    }
}
