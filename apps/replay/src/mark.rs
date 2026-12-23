//! The names of the sounds kept apart in an MP4, written at its end.

use std::{
    io::{Read as _, Seek as _, SeekFrom, Write as _},
    path::Path,
};

/// What a file with its sources apart says at its end: a box players skip.
const MARK: &str = "talis-tracks:";

pub fn mark(path: &Path, names: &[&str]) -> std::io::Result<()> {
    let text = format!("{MARK}{};", names.join(","));
    let mut box_ = (text.len() as u32 + 8).to_be_bytes().to_vec();
    box_.extend_from_slice(b"free");
    box_.extend_from_slice(text.as_bytes());
    std::fs::OpenOptions::new().append(true).open(path)?.write_all(&box_)
}

/// The sources kept apart after the mix, in the order of their tracks; empty for any other file.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn sources(path: &Path) -> Vec<String> {
    let mut tail = Vec::new();
    let read = std::fs::File::open(path).and_then(|mut f| {
        let length = f.metadata()?.len();
        f.seek(SeekFrom::Start(length.saturating_sub(64)))?;
        f.read_to_end(&mut tail)
    });
    let text = String::from_utf8_lossy(&tail);
    let names = read.ok().and_then(|_| text.rsplit_once(MARK)?.1.strip_suffix(';').map(str::to_owned));
    names.map_or_else(Vec::new, |n| n.split(',').map(str::to_owned).collect())
}
