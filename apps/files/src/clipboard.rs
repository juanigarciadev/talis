//! The clipboard history: a resident process (`--clipboard`) that notes what is copied and, with its shortcut
//! (Win+V by default), opens a list of it where the mouse is. It is on unless the settings say otherwise.

mod history;
#[cfg(not(windows))]
#[path = "clipboard/linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "clipboard/windows.rs"]
mod platform;
mod view;

use std::{cell::RefCell, io, rc::Rc, time::Duration};

use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui::{App, QuitMode};

pub use history::History;
pub use platform::quit;

use crate::{config, system, theme};

/// What reaches the resident process.
pub enum Event {
    Text(String),
    Image(Vec<u8>),
    /// The shortcut, or another process asking to open it.
    Show,
}

/// The history the process works on and the window may show.
pub type Shared = Rc<RefCell<History>>;

fn folder() -> std::path::PathBuf {
    config::folder().join("clipboard")
}

fn settings() -> config::ClipboardConfig {
    config::Config::load(&config::file()).0.clipboard
}

/// Starts it, or stops it, as the settings say: its start with the session, its shortcut and the process.
pub fn sync() -> io::Result<()> {
    let settings = settings();
    platform::sync(settings.enabled, &settings.shortcut)
}

/// Uninstalling: removes everything that makes it start, gives the shortcut back and deletes the history.
pub fn stop() -> io::Result<()> {
    platform::sync(false, "")?;
    match std::fs::remove_dir_all(folder()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// `--clipboard-show`, what the shortcut runs: asks the resident process to open, or starts it open.
pub fn show() {
    if !platform::ask_to_show() {
        run(true);
    }
}

/// The resident process. With `open` it starts with the list in sight.
pub fn run(open: bool) {
    // Only one.
    if !system::claim("Talis Files-clipboard") {
        return;
    }
    gpui_platform::application().with_assets(gpui_kit_assets::Assets).with_quit_mode(QuitMode::Explicit).run(move |cx: &mut App| {
        gpui_component::init(cx);
        talis_shared::controls::paste_with_shift_insert(cx);
        theme::load_fonts(cx);
        let (send, mut events) = unbounded::<Event>();
        if open {
            let _ = send.unbounded_send(Event::Show);
        }
        let history: Shared = Rc::new(RefCell::new(History::load(folder())));
        platform::listen(send, settings().shortcut);
        #[cfg(not(windows))]
        if !open {
            view::warm_up(cx);
        }
        let window = view::Window::default();
        cx.spawn(async move |cx| {
            while let Some(event) = events.next().await {
                match event {
                    Event::Text(text) => history.borrow_mut().add_text(text),
                    Event::Image(data) => history.borrow_mut().add_image(&data),
                    Event::Show => {
                        cx.update(|cx| view::toggle(&window, &history, cx));
                        continue;
                    }
                }
                cx.update(|cx| view::refresh(&window, cx));
            }
        })
        .detach();
        // Turned off in Settings: nothing is left running. On Windows a new shortcut is also picked up here.
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let now = settings();
                if !now.enabled {
                    cx.update(|cx| cx.quit());
                    break;
                }
                platform::use_shortcut(&now.shortcut);
            }
        })
        .detach();
    });
}
