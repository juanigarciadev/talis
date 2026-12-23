//! The screen, as the desktop's portal hands it over: a PipeWire stream. The first time the desktop asks which screen
//! to share; the answer is remembered and it does not ask again.

use std::{os::fd::OwnedFd, path::PathBuf};

use ashpd::desktop::{
    PersistMode,
    screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType},
};

pub struct Screen {
    /// The connection to PipeWire and the stream in it.
    pub fd: OwnedFd,
    pub node: u32,
    pub size: (u32, u32),
    /// Ends the sharing when dropped.
    _session: ashpd::desktop::Session<Screencast>,
    _proxy: Screencast,
}

/// Where the permission given is kept.
fn token_file() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join(".config/Talis Replay/screen-token"))
}

pub fn open(cursor: bool) -> Result<Screen, String> {
    futures::executor::block_on(async {
        let proxy = Screencast::new().await?;
        let session = proxy.create_session(Default::default()).await?;
        let token = token_file().and_then(|f| std::fs::read_to_string(f).ok());
        let options = SelectSourcesOptions::default()
            .set_cursor_mode(if cursor { CursorMode::Embedded } else { CursorMode::Hidden })
            .set_sources(ashpd::enumflags2::BitFlags::from(SourceType::Monitor))
            .set_multiple(false)
            .set_persist_mode(PersistMode::ExplicitlyRevoked)
            .set_restore_token(token.as_deref().map(str::trim));
        proxy.select_sources(&session, options).await?;
        let shared = proxy.start(&session, None, Default::default()).await?.response()?;
        // Each token is good once: the new one takes its place.
        if let (Some(file), Some(token)) = (token_file(), shared.restore_token()) {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, token);
        }
        let stream = shared.streams().first().cloned();
        let fd = proxy.open_pipe_wire_remote(&session, Default::default()).await?;
        Ok::<_, ashpd::Error>((proxy, session, fd, stream))
    })
    .map_err(|e| e.to_string())
    .and_then(|(proxy, session, fd, stream)| {
        let stream = stream.ok_or("no screen was shared")?;
        let (width, height) = stream.size().ok_or("the screen did not say its size")?;
        Ok(Screen { fd, node: stream.pipe_wire_node_id(), size: (width as u32, height as u32), _session: session, _proxy: proxy })
    })
}
