//! Talis Replay on Linux. A recorder that stays running (`--background`) with its icon and shortcuts, and the same
//! windows of the clips and the settings as on Windows. What is told to the recorder goes through a socket:
//!
//!   talis-replay [--library | --settings]   opens the window, starting the recorder if it is not running
//!   talis-replay --save [secs] | --record | --pause | --quit
//!   talis-replay --setup | --update | --uninstall

mod apps;
mod desktop;
mod engine;
pub mod export;
pub mod install;
mod portal;
pub mod system;
mod toast;

use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    io::{BufRead as _, BufReader, Write as _},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use talis_shared::i18n::tr;

use crate::{config, save::free_name};

/// What the icon and its menu show.
static RECORDING: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU32 = AtomicU32::new(1);

fn socket() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("talis-replay.sock"))
}

pub fn main() {
    talis_shared::gpu::lean_vulkan();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let order = match args.first().map(String::as_str) {
        Some("--background") => return background(),
        None | Some("--library") => return window(false),
        Some("--settings") => return window(true),
        Some("--toast") => {
            let mut rest = args.into_iter().skip(1);
            let (title, detail) = (rest.next().unwrap_or_default(), rest.next().unwrap_or_default());
            return toast::run(title, detail, rest.next().map(PathBuf::from));
        }
        Some("--setup") => return talis_shared::setup::run(install::product()),
        Some("--update") => return done(install::update()),
        Some("--uninstall") => return done(install::uninstall()),
        Some("--save") => format!("save {}", args.get(1).map_or("", String::as_str)),
        Some("--record") => "record".into(),
        Some("--pause") => "pause".into(),
        Some("--quit") => "quit".into(),
        _ => {
            eprintln!("usage: talis-replay [--library | --settings | --background | --save [seconds] | --record | --pause | --quit | --setup | --update | --uninstall]");
            std::process::exit(2);
        }
    };
    match tell(&order) {
        Some(answer) => println!("{answer}"),
        None => {
            eprintln!("Talis Replay is not recording: start it with --background.");
            std::process::exit(1);
        }
    }
}

fn done(result: std::io::Result<()>) {
    match result {
        Ok(()) => println!("Done."),
        Err(e) => {
            eprintln!("Failed: {e}");
            std::process::exit(1);
        }
    }
}

/// The window of the clips or of the settings. Replay is for having it there: opening it starts the recorder.
fn window(settings: bool) {
    if tell("alive?").is_none()
        && let Ok(program) = install::program()
    {
        let _ = install::start_recorder(&program);
    }
    crate::settings::run(settings);
}

/// Ends the recorder, if there is one, and waits for it to be gone.
pub fn stop_recorder() -> bool {
    let was = tell("quit").is_some();
    if was {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            if tell("alive?").is_none() {
                break;
            }
        }
    }
    was
}

/// Downloads the newer version and installs it.
fn update_now() {
    let folder = talis_shared::fsx::private_temp().join(format!("talis-replay-update-{}", std::process::id()));
    let done = talis_shared::update::latest(&crate::RELEASES).and_then(|found| {
        let release = found.ok_or_else(|| std::io::Error::other("no newer version"))?;
        let file = talis_shared::update::download(&release, &folder, |_| {})?;
        std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(&file)?.permissions(), 0o700);
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        Command::new(file).arg("--update").status().map(drop)
    });
    if let Err(e) = done {
        card(tr("Could not update", "No se pudo actualizar"), &e.to_string(), None);
    }
    let _ = std::fs::remove_dir_all(folder);
}

/// Asks the recorder for something and returns what it says.
fn tell(order: &str) -> Option<String> {
    let mut stream = UnixStream::connect(socket()?).ok()?;
    writeln!(stream, "{order}").ok()?;
    // Writing a long clip takes a while.
    stream.set_read_timeout(Some(Duration::from_secs(120))).ok()?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer).ok()?;
    Some(answer.trim().to_owned())
}

/// Two soft rising notes, as a WAV file: "done", not "something went wrong". Far below full volume.
fn note() -> Vec<u8> {
    const RATE: u32 = 48_000;
    // G5 and then D6, a fifth up, the second over the tail of the first.
    let voice = |t: f64, pitch: f64| {
        if t < 0.0 {
            return 0.0;
        }
        // Comes in over 6 ms so that it does not click.
        let envelope = (t / 0.006).min(1.0) * (-t * 14.0).exp();
        let wave = |times: f64| (t * pitch * times * std::f64::consts::TAU).sin();
        (wave(1.0) + 0.2 * wave(2.0)) * envelope
    };
    let samples: Vec<i16> = (0..RATE * 2 / 5)
        .map(|i| {
            let t = f64::from(i) / f64::from(RATE);
            ((voice(t, 783.99) + voice(t - 0.09, 1174.66)) * 0.05 * f64::from(i16::MAX)) as i16
        })
        .collect();
    let data = samples.len() as u32 * 2;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    // PCM, one channel.
    wav.extend([1u16, 1].map(u16::to_le_bytes).concat());
    wav.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
    wav.extend([2u16, 16].map(u16::to_le_bytes).concat());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    wav
}

fn chime() {
    let Some(file) = socket().map(|s| s.with_file_name("talis-replay-note.wav")) else { return };
    if file.exists() || std::fs::write(&file, note()).is_ok() {
        let _ = Command::new("pw-play").arg(file).spawn().map(|mut child| std::thread::spawn(move || child.wait()));
    }
}

/// Says it on screen: the shortcut has no terminal to read.
fn card(title: &str, detail: &str, file: Option<&Path>) {
    let c = config::current();
    if c.sound && file.is_some() {
        chime();
    }
    if !c.card {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut command = Command::new(exe);
        command.arg("--toast").arg(title).arg(detail);
        if let Some(file) = file {
            command.arg(file);
        }
        // Waited for, not to leave it half gone.
        let _ = command.spawn().map(|mut child| std::thread::spawn(move || child.wait()));
    }
}

/// `<Videos>/Talis Clips`, unless another folder was chosen.
pub fn clips_folder() -> std::io::Result<PathBuf> {
    let chosen = config::current().folder;
    let folder = match chosen.is_empty() {
        false => PathBuf::from(chosen),
        true => {
            let videos = Command::new("xdg-user-dir").arg("VIDEOS").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| PathBuf::from(s.trim_end()));
            let home = std::env::home_dir().unwrap_or_default();
            videos.filter(|v| v.is_absolute() && *v != home).unwrap_or_else(|| home.join("Videos")).join("Talis Clips")
        }
    };
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// `Replay 2026-12-18 14.30.05.mp4` in the clips folder, by local time; saving twice in a second does not overwrite.
fn new_file(kind: &str) -> std::io::Result<PathBuf> {
    let mut now: libc::tm = unsafe { std::mem::zeroed() };
    // Both only write what they are given.
    unsafe {
        let seconds = libc::time(std::ptr::null_mut());
        libc::localtime_r(&seconds, &mut now);
    }
    let name = format!("{kind} {}-{:02}-{:02} {:02}.{:02}.{:02}", now.tm_year + 1900, now.tm_mon + 1, now.tm_mday, now.tm_hour, now.tm_min, now.tm_sec);
    Ok(free_name(&clips_folder()?, &name))
}

fn background() {
    let Some(path) = socket() else { return };
    if UnixStream::connect(&path).is_ok() {
        eprintln!("Talis Replay is already recording.");
        return;
    }
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_file_name("talis-replay-note.wav"));
    let mut engine = match engine::Engine::start(config::current(), Default::default()) {
        Ok(engine) => engine,
        Err(e) => {
            eprintln!("Talis Replay could not start: {e}");
            card(tr("It could not start recording", "No se pudo empezar a grabar"), &e, None);
            std::process::exit(1);
        }
    };
    let Ok(listener) = UnixListener::bind(&path) else { return };
    desktop::listen_shortcuts();
    let show = || config::current().tray.then(|| desktop::icon().inspect_err(|e| eprintln!("No tray icon: {e}")).ok()).flatten();
    let mut icon = show();
    let mut shown = (false, false);
    eprintln!("Recording. Folder: {:?}", clips_folder().unwrap_or_default());
    let _ = listener.set_nonblocking(true);
    let mut checked = Instant::now();
    loop {
        RECORDING.store(engine.recording(), Relaxed);
        if !engine.recording() {
            PAUSED.store(false, Relaxed);
        }
        let now = (RECORDING.load(Relaxed), PAUSED.load(Relaxed));
        if now != shown {
            shown = now;
            if let Some(icon) = &icon {
                desktop::changed(icon);
            }
        }
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(50));
            if checked.elapsed() > Duration::from_secs(1) {
                checked = Instant::now();
                if let Some(problem) = engine.broken() {
                    eprintln!("The capture stopped: {problem}");
                    engine = restart(engine);
                }
            }
            continue;
        };
        let mut line = String::new();
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
        if BufReader::new(&stream).read_line(&mut line).is_err() {
            continue;
        }
        let mut words = line.split_whitespace();
        let answer = match words.next() {
            Some("save") => {
                let seconds = words.next().and_then(|s| s.parse().ok()).unwrap_or(config::current().seconds);
                let done = new_file("Replay").map_err(|e| e.to_string()).and_then(|file| engine.save(&file, seconds).map(|()| file));
                said(done, tr("Clip saved", "Clip guardado"))
            }
            Some("record") if engine.recording() => said(engine.stop_recording(), tr("Recording saved", "Grabación guardada")),
            Some("record") => {
                let done = new_file("Recording").map_err(|e| e.to_string()).and_then(|file| engine.record(&file).map(|()| file));
                match done {
                    // Its card opens nothing: the file is not finished yet.
                    Ok(file) => {
                        card(tr("Recording", "Grabando"), &file.file_name().unwrap_or_default().to_string_lossy(), None);
                        format!("{}: {}", tr("Recording", "Grabando"), file.display())
                    }
                    Err(e) => said(Err(e), ""),
                }
            }
            Some("pause") if engine.recording() => {
                let held = !PAUSED.load(Relaxed);
                engine.pause(held);
                PAUSED.store(held, Relaxed);
                let text = if held { tr("Recording paused", "Grabación en pausa") } else { tr("Recording", "Grabando") };
                card(text, "", None);
                text.into()
            }
            // The numbers the window knows: not recording, recording, paused; then the file.
            Some("state") => match engine.writing() {
                Some(file) => format!("{} {}", if PAUSED.load(Relaxed) { crate::HELD } else { crate::ROLLING }, file.display()),
                None => crate::IDLE.to_string(),
            },
            Some("size") => format!("{} {}", engine.size().0, engine.size().1),
            Some("pid") => std::process::id().to_string(),
            Some("alive?") => "yes".into(),
            Some("quit") => {
                let last = engine.recording().then(|| engine.stop_recording());
                let _ = writeln!(stream, "{}", last.map_or_else(|| "bye".into(), |r| said(r, tr("Recording saved", "Grabación guardada"))));
                break;
            }
            // The settings changed.
            Some("reload") => {
                let before = captured(config::current());
                config::reload();
                // Starting the capture again takes seconds and nothing is recorded meanwhile: a sound or a
                // shortcut does not ask for it.
                if captured(config::current()) != before {
                    engine = restart(engine);
                }
                // The shortcuts are asked for again with the new keys.
                desktop::apply_keys();
                if config::current().tray != icon.is_some() {
                    // Dropping the connection takes the icon away.
                    icon = show();
                }
                "reloaded".into()
            }
            _ => "?".into(),
        };
        let _ = writeln!(stream, "{answer}");
        keep_within_limit();
    }
    let _ = std::fs::remove_file(path);
}

/// The settings the capture is built from: the others can change while it runs.
fn captured(config: config::Config) -> config::Config {
    config::Config {
        card: false,
        sound: false,
        corner: 0,
        tray: false,
        discord_mb: 0,
        limit_gb: 0,
        folder: String::new(),
        shortcut: String::new(),
        record_shortcut: String::new(),
        // Whether there is a second length does change what is kept in memory.
        shortcut2: if config.shortcut2.is_empty() { String::new() } else { "on".into() },
        seconds2: if config.shortcut2.is_empty() { 0 } else { config.seconds2 },
        ..config
    }
}

/// Builds the capture again, keeping what is in memory, and trying until there is a screen to capture. A recording
/// going on is closed first.
fn restart(mut engine: engine::Engine) -> engine::Engine {
    if engine.recording() {
        said(engine.stop_recording(), tr("Recording saved", "Grabación guardada"));
    }
    let kept = engine.kept();
    drop(engine);
    let mut told = false;
    loop {
        match engine::Engine::start(config::current(), kept.clone()) {
            Ok(engine) => return engine,
            Err(e) if !told => {
                told = true;
                card(tr("The capture stopped; it will try again", "La captura se cortó; se volverá a intentar"), &e, None);
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Removes the oldest clips of the program's own naming when all of them weigh more than allowed.
fn keep_within_limit() {
    let limit = u64::from(config::current().limit_gb) * 1_000_000_000;
    let Ok(folder) = clips_folder() else { return };
    if limit > 0 {
        std::thread::spawn(move || {
            for clip in crate::library::over_limit(&crate::library::scan(&folder), limit) {
                talis_shared::recycle::recycle(&clip);
            }
        });
    }
}

fn said(done: Result<PathBuf, String>, what: &str) -> String {
    match done {
        Ok(file) => {
            card(what, &file.file_name().unwrap_or_default().to_string_lossy(), Some(&file));
            format!("{what}: {}", file.display())
        }
        Err(e) => {
            card(tr("It failed", "Falló"), &e, None);
            format!("{}: {e}", tr("It failed", "Falló"))
        }
    }
}
