//! What the windows ask of the system, on Linux.

use std::{path::PathBuf, process::Command};

use super::{install, tell};
use crate::Order;

pub fn autostarts() -> bool {
    install::autostart().is_ok_and(|file| file.is_file())
}

pub fn set_autostart(on: bool) -> std::io::Result<()> {
    install::set_autostart(on)
}

/// MB the recorder is using right now.
pub fn using_now() -> Option<f64> {
    let pid: u32 = tell("pid")?.parse().ok()?;
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kb: f64 = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.split_whitespace().next()?.parse().ok()?;
    Some(kb * 1024.0 / 1e6)
}

/// What the recorder is doing; nothing if it is not running.
pub fn recording_state() -> Option<isize> {
    tell("state")?.split_whitespace().next()?.parse().ok()
}

/// The file the recorder is writing, if it is writing one.
pub fn being_written() -> Option<PathBuf> {
    tell("state")?.split_once(' ').map(|(_, file)| PathBuf::from(file))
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

/// Each microphone: what it is asked for by, and what it is called.
pub fn microphones() -> Vec<(String, String)> {
    let out = Command::new("pactl").args(["-f", "json", "list", "sources"]).env("LC_ALL", "C.UTF-8").output().ok();
    let list: serde_json::Value = out.and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let name = s["name"].as_str()?;
            (!name.ends_with(".monitor")).then(|| (name.to_owned(), s["description"].as_str().unwrap_or(name).to_owned()))
        })
        .collect()
}

/// The size of the screen being recorded, as the recorder says; 1080p if it is not running.
pub fn screen_size() -> (u32, u32) {
    let said = tell("size").unwrap_or_default();
    let mut numbers = said.split_whitespace().filter_map(|n| n.parse().ok());
    match (numbers.next(), numbers.next()) {
        (Some(w), Some(h)) => (w, h),
        _ => (1920, 1080),
    }
}
