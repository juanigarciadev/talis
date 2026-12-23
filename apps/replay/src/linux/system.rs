//! What the windows ask of the system, on Linux.

use std::{path::PathBuf, process::Command};

use super::{install, tell};
use crate::{Order, config::Place};
use talis_shared::screens::Screen;

pub fn autostarts() -> bool {
    install::autostart().is_ok_and(|file| file.is_file())
}

pub fn set_autostart(on: bool) -> std::io::Result<()> {
    install::set_autostart(on)
}

/// What the recorder and the sound server last answered. The window draws from here: asking can take seconds while
/// the recorder restarts or writes a long clip, so [`poll`] does it apart.
#[derive(Default)]
struct Seen {
    mb: Option<f64>,
    state: Option<String>,
    size: Option<(u32, u32)>,
    microphones: Vec<(String, String)>,
    asked: u32,
}

static SEEN: std::sync::Mutex<Seen> = std::sync::Mutex::new(Seen { mb: None, state: None, size: None, microphones: Vec::new(), asked: 0 });

fn seen() -> std::sync::MutexGuard<'static, Seen> {
    SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Asks again. Call off the window thread.
pub fn poll() {
    let state = tell("state");
    let size = tell("size").and_then(|said| {
        let mut numbers = said.split_whitespace().filter_map(|n| n.parse().ok());
        Some((numbers.next()?, numbers.next()?))
    });
    let mb = memory_of_recorder();
    // The microphones change rarely and listing them starts a program: one time in four.
    let asked = seen().asked;
    let microphones = (asked % 4 == 0).then(list_microphones);
    let mut seen = seen();
    (seen.state, seen.size, seen.mb, seen.asked) = (state, size, mb, asked.wrapping_add(1));
    if let Some(microphones) = microphones {
        seen.microphones = microphones;
    }
}

fn memory_of_recorder() -> Option<f64> {
    let pid: u32 = tell("pid")?.parse().ok()?;
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kb: f64 = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.split_whitespace().next()?.parse().ok()?;
    Some(kb * 1024.0 / 1e6)
}

/// MB the recorder is using.
pub fn using_now() -> Option<f64> {
    seen().mb
}

/// What the recorder is doing; nothing if it is not running.
pub fn recording_state() -> Option<isize> {
    seen().state.as_ref()?.split_whitespace().next()?.parse().ok()
}

/// The file the recorder is writing, if it is writing one.
pub fn being_written() -> Option<PathBuf> {
    seen().state.as_ref()?.split_once(' ').map(|(_, file)| PathBuf::from(file))
}

/// Asked from a thread of its own: saving a long clip takes a while.
pub fn tell_recorder(order: Order) {
    std::thread::spawn(move || match order {
        Order::Save => drop(tell("save")),
        Order::Record => drop(tell("record")),
        Order::Pause => drop(tell("pause")),
        Order::Update => super::update_now(),
    });
}

/// The settings changed: the recorder takes them up. `false` if it could not take a shortcut.
pub fn reload() -> bool {
    std::thread::spawn(|| drop(tell("reload")));
    true
}

pub fn installed_mb() -> f64 {
    let info = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb: f64 = info.lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|l| l.split_whitespace().next()?.parse().ok()).unwrap_or(0.0);
    kb * 1024.0 / 1e6
}

pub fn microphones() -> Vec<(String, String)> {
    seen().microphones.clone()
}

/// Each microphone: what it is asked for by, and what it is called.
fn list_microphones() -> Vec<(String, String)> {
    // Not its JSON: there, a name with an accent in it comes out as "(null)".
    let out = Command::new("pactl").args(["list", "sources"]).env("LC_ALL", "C.UTF-8").output().ok();
    out.map(|o| microphones_in(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// Name and description of each source that is not what an output plays.
fn microphones_in(list: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut name = None;
    for line in list.lines() {
        if let Some(value) = line.strip_prefix("\tName: ") {
            name = Some(value);
        } else if let (Some(value), Some(of)) = (line.strip_prefix("\tDescription: "), name.take())
            && !of.ends_with(".monitor")
        {
            found.push((of.to_owned(), value.to_owned()));
        }
    }
    found
}

/// The monitors that can be recorded, from left to right. Each is known by where it is and how big, which is all the
/// system's sharing says of what it hands over.
pub fn screens(cx: &gpui::App) -> Vec<Screen> {
    let titles = talis_shared::screens::titles();
    let mut found: Vec<(Place, Screen)> = cx
        .displays()
        .iter()
        .map(|d| {
            let b = d.bounds();
            let place = (f32::from(b.origin.x) as i32, f32::from(b.origin.y) as i32, f32::from(b.size.width) as u32, f32::from(b.size.height) as u32);
            // GPUI identifies a monitor by its connector, and so does the list of their names.
            let title = d.uuid().ok().and_then(|id| titles.iter().find(|(output, _)| uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_DNS, output.as_bytes()) == id)).map(|(_, title)| title.clone()).unwrap_or_default();
            (place, Screen { name: id_of(place), title, width: place.2, height: place.3, main: false })
        })
        .collect();
    found.sort_by_key(|(place, _)| (place.0, place.1));
    found.into_iter().map(|(_, screen)| screen).collect()
}

/// How a monitor is kept in the settings.
fn id_of((x, y, w, h): Place) -> String {
    format!("{x},{y},{w}x{h}")
}

pub fn place_of(id: &str) -> Option<Place> {
    let (x, rest) = id.split_once(',')?;
    let (y, size) = rest.split_once(',')?;
    let (w, h) = size.split_once('x')?;
    Some((x.parse().ok()?, y.parse().ok()?, w.parse().ok()?, h.parse().ok()?))
}

/// Where each of the chosen monitors is.
pub fn places(chosen: &[&str]) -> Vec<Place> {
    chosen.iter().filter_map(|id| place_of(id)).collect()
}

/// The size of the screen being recorded, as the recorder says; 1080p if it is not running.
pub fn screen_size() -> (u32, u32) {
    seen().size.unwrap_or((1920, 1080))
}

#[cfg(test)]
mod tests {
    #[test]
    fn microphones_keep_their_accents_and_outputs_are_left_out() {
        let list = "Source #1\n\tName: a.monitor\n\tDescription: Monitor of A\nSource #2\n\tName: mic\n\tDescription: Estéreo analógico\n\t\tdevice.description = \"x\"\n";
        assert_eq!(super::microphones_in(list), [("mic".to_owned(), "Estéreo analógico".to_owned())]);
    }
}
