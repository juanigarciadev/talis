//! The screens, as the desktop's portal hands them over: PipeWire streams. The first time the desktop asks which
//! ones to share; the answer is remembered and it asks again only for a monitor chosen in the settings that was not
//! among them.

use std::{
    os::fd::OwnedFd,
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use ashpd::desktop::{
    PersistMode,
    screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType, Stream},
};

use crate::config::{Place, around};

pub struct Screen {
    /// What is captured: one stream, or one for each monitor.
    pub shown: Vec<Shown>,
    /// The size of the picture that holds them all.
    pub size: (u32, u32),
    /// Ends the sharing when dropped.
    _sharing: Sharing,
}

pub struct Shown {
    /// The connection to PipeWire and the stream in it.
    pub fd: OwnedFd,
    pub node: u32,
    /// Where it goes in the picture.
    pub place: Place,
}

/// What the desktop agreed to hand over.
struct Sharing {
    streams: Vec<Stream>,
    session: ashpd::desktop::Session<Screencast>,
    proxy: Screencast,
}

/// Left open, the desktop would go on capturing for a recorder that starts over.
impl Drop for Sharing {
    fn drop(&mut self) {
        let _ = futures::executor::block_on(self.session.close());
    }
}

/// Where the permission given is kept.
fn token_file() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join(".config/Talis Replay/screen-token"))
}

/// Asks the desktop for the screens. With `token`, what was given before is given again without asking.
async fn share(cursor: bool, token: Option<&str>) -> ashpd::Result<Sharing> {
    let proxy = Screencast::new().await?;
    let session = proxy.create_session(Default::default()).await?;
    let options = SelectSourcesOptions::default()
        .set_cursor_mode(if cursor { CursorMode::Embedded } else { CursorMode::Hidden })
        .set_sources(ashpd::enumflags2::BitFlags::from(SourceType::Monitor))
        .set_multiple(true)
        .set_persist_mode(PersistMode::ExplicitlyRevoked)
        .set_restore_token(token);
    proxy.select_sources(&session, options).await?;
    let shared = proxy.start(&session, None, Default::default()).await?.response()?;
    // Each token is good once: the new one takes its place.
    if let (Some(file), Some(token)) = (token_file(), shared.restore_token()) {
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, token);
    }
    Ok(Sharing { streams: shared.streams().to_vec(), session, proxy })
}

/// Where each stream is on the desktop. One that does not say goes to the right of the others.
fn places_of(streams: &[Stream]) -> Vec<Place> {
    let mut right = 0;
    streams
        .iter()
        .map(|stream| {
            let (w, h) = stream.size().map_or((1920, 1080), |(w, h)| (w as u32, h as u32));
            let (x, y) = stream.position().unwrap_or((right, 0));
            right = right.max(x + w as i32);
            (x, y, w, h)
        })
        .collect()
}

/// Which of `shared` is each of the monitors in `wanted`, if all of them are there. A screen that is scaled is
/// listed smaller and nearer to the corner than it is shared; all of them together in one stream is none of them.
fn matching(shared: &[Place], wanted: &[Place]) -> Option<Vec<usize>> {
    wanted
        .iter()
        .map(|&(x, y, w, h)| {
            shared.iter().position(|&(sx, sy, sw, sh)| {
                let at = (1..=3).any(|k| (sx - x * k).abs() <= 2 && (sy - y * k).abs() <= 2);
                let fits = |is: u32, listed: u32| is + 2 >= listed && is * 10 <= listed * 17;
                at && fits(sw, w) && fits(sh, h)
            })
        })
        .collect()
}

/// The selection already asked for: one that cannot be met, as with a monitor unplugged, is not asked for again and
/// again each time the capture starts over.
static ASKED: Mutex<Vec<Place>> = Mutex::new(Vec::new());

/// Shares the monitors in `wanted`, or whatever the desktop's dialog gave when none is named. `ask` is called when
/// that dialog is about to open for one that was not given before.
pub fn open(cursor: bool, wanted: &[Place], ask: impl Fn()) -> Result<Screen, String> {
    futures::executor::block_on(async {
        let token = token_file().and_then(|f| std::fs::read_to_string(f).ok());
        let mut sharing = share(cursor, token.as_deref().map(str::trim)).await.map_err(|e| e.to_string())?;
        let mut picked = matching(&places_of(&sharing.streams), wanted);
        let first_time = std::mem::replace(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner), wanted.to_vec()) != wanted;
        if picked.is_none() && token.is_some() && first_time {
            ask();
            // Turned down: what there was goes on.
            if let Ok(again) = share(cursor, None).await {
                sharing = again;
                picked = matching(&places_of(&sharing.streams), wanted);
            }
        }
        let all = places_of(&sharing.streams);
        let picked = picked.filter(|p| !p.is_empty()).unwrap_or_else(|| (0..sharing.streams.len()).collect());
        let (left, top, width, height) = around(&picked.iter().map(|&i| all[i]).collect::<Vec<_>>()).ok_or("no screen was shared")?;
        let mut shown = Vec::new();
        for &i in &picked {
            // A connection for each: a stream reader takes its own.
            let fd = sharing.proxy.open_pipe_wire_remote(&sharing.session, Default::default()).await.map_err(|e| e.to_string())?;
            let (x, y, w, h) = all[i];
            shown.push(Shown { fd, node: sharing.streams[i].pipe_wire_node_id(), place: (x - left, y - top, w, h) });
        }
        Ok(Screen { shown, size: (width, height), _sharing: sharing })
    })
}

#[cfg(test)]
mod tests {
    use super::matching;

    #[test]
    fn monitors_are_found_among_what_was_shared() {
        let (left, right) = ((0, 0, 1920, 1080), (1920, 0, 1920, 1080));
        assert_eq!(matching(&[left, right], &[right]), Some(vec![1]));
        assert_eq!(matching(&[right, left], &[left, right]), Some(vec![1, 0]));
        // The whole workspace in one stream is not one of them.
        assert_eq!(matching(&[(0, 0, 3840, 1080)], &[left]), None);
        assert_eq!(matching(&[(0, 0, 3840, 1080)], &[right]), None);
        // A screen at twice the scale is listed at half its place.
        assert_eq!(matching(&[(1920, 0, 1920, 1080)], &[(960, 0, 1920, 1080)]), Some(vec![0]));
        assert_eq!(matching(&[left], &[]), Some(vec![]));
    }
}
