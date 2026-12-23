//! PipeWire -> the graphics card's encoder (VA-API) -> a ring in memory, with GStreamer. The picture stays in the card.
//!
//! The clips are one pipeline that always runs: video and sound, encoded, kept in memory. A clip is those packets
//! written to an MP4 as they are. A recording writes the same packets as they arrive; with settings of its own it has
//! a second pipeline, encoding its own video, for as long as it lasts.
//!
//! The sound is its own pipeline. With tracks apart there is the mix and then one track for each source, marked at the end
//! of the file the way the Windows recorder does it.

use std::{
    collections::VecDeque,
    os::fd::AsRawFd as _,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSinkCallbacks, AppSrc};

use super::{apps, portal, system};
use crate::config::{Config, Place};
use talis_shared::i18n::tr;

/// An encoded piece, stamped with the time of the computer's clock, which every pipeline shares.
#[derive(Clone)]
struct Packet {
    buffer: gst::Buffer,
    time: gst::ClockTime,
}

impl Packet {
    fn key(&self) -> bool {
        !self.buffer.flags().contains(gst::BufferFlags::DELTA_UNIT)
    }
}

/// The last seconds of one stream, and the recording that is taking it, if any.
#[derive(Default)]
struct Track {
    ring: VecDeque<Packet>,
    caps: Option<gst::Caps>,
    /// Each new packet is also pushed here.
    out: Option<Out>,
}

/// A file being written: where a stream goes, and since when.
#[derive(Clone)]
struct Out {
    source: AppSrc,
    start: Arc<Mutex<Clock>>,
    video: bool,
}

/// The time of the file being written, the same for all its streams.
#[derive(Default)]
struct Clock {
    start: Option<gst::ClockTime>,
    paused: Option<gst::ClockTime>,
    /// Waiting for a whole picture to go on after a pause.
    resuming: bool,
    /// The time spent paused, taken out of the file.
    cut: gst::ClockTime,
}

impl Out {
    /// The file begins with a whole picture; what came before it is left out. So does it go on after a pause.
    fn push(&self, packet: &Packet) {
        let mut clock = self.start.lock().unwrap_or_else(PoisonError::into_inner);
        if clock.start.is_none() && self.video && packet.key() {
            clock.start = Some(packet.time);
        }
        if let Some(since) = clock.paused {
            if !(clock.resuming && self.video && packet.key()) {
                return;
            }
            clock.cut += packet.time.saturating_sub(since);
            (clock.paused, clock.resuming) = (None, false);
        }
        let Some(from) = clock.start else { return };
        let Some(at) = packet.time.checked_sub(from + clock.cut) else { return };
        drop(clock);
        let mut buffer = packet.buffer.copy();
        let writable = buffer.make_mut();
        writable.set_pts(at);
        // There are no pictures that depend on later ones: they are decoded in the order they are shown.
        writable.set_dts(at);
        let _ = self.source.push_buffer(buffer);
    }
}

type Shared = Arc<Mutex<Track>>;

fn lock(track: &Shared) -> std::sync::MutexGuard<'_, Track> {
    track.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps what `appsink` delivers: the last `keep`, starting at a whole picture.
fn keep(pipeline: &gst::Pipeline, name: &str, track: &Shared, keep: gst::ClockTime) -> Result<(), String> {
    let sink = pipeline.by_name(name).and_then(|e| e.downcast::<AppSink>().ok()).ok_or_else(|| format!("no {name}"))?;
    let track = track.clone();
    sink.set_callbacks(
        AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let Some(buffer) = sample.buffer_owned() else { return Ok(gst::FlowSuccess::Ok) };
                // With the start at zero and the clock as base, the running time is the clock's.
                let time = sample.segment().and_then(|s| s.downcast_ref::<gst::ClockTime>()).and_then(|s| s.to_running_time(buffer.pts()));
                let Some(time) = time else { return Ok(gst::FlowSuccess::Ok) };
                let packet = Packet { buffer, time };
                let mut track = lock(&track);
                // After a restart the screen may have another size: what came before cannot go in the same file.
                let caps = sample.caps().map(|c| c.to_owned());
                if track.caps != caps {
                    track.ring.clear();
                    track.caps = caps;
                }
                if let Some(out) = &track.out {
                    out.push(&packet);
                }
                track.ring.push_back(packet);
                trim(&mut track.ring, keep);
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    Ok(())
}

/// Drops whole groups from the front while what remains still covers `keep`.
fn trim(ring: &mut VecDeque<Packet>, keep: gst::ClockTime) {
    let Some(newest) = ring.back().map(|p| p.time) else { return };
    while let Some(next) = ring.iter().skip(1).position(Packet::key).map(|i| i + 1) {
        if newest.saturating_sub(ring[next].time) < keep {
            break;
        }
        ring.drain(..next);
    }
}

/// The encoder to use and what goes after it. H.264 plays anywhere; a system without it (Fedora as it comes) has AV1.
fn encoder(bitrate: u32, fps: u32) -> Result<String, String> {
    // Variable: a still picture takes a fiftieth of the room, and a busy one looks the same as with a constant rate.
    let kbps = bitrate / 1000;
    let gop = fps * 2;
    let has = |name: &str| gst::ElementFactory::find(name).is_some();
    if has("vah264enc") {
        return Ok(format!("vah264enc rate-control=vbr bitrate={kbps} key-int-max={gop} target-usage=1 b-frames=0 ! h264parse ! video/x-h264,stream-format=avc,alignment=au"));
    }
    if has("vaav1enc") {
        return Ok(format!("vaav1enc rate-control=vbr bitrate={kbps} key-int-max={gop} target-usage=1 ! av1parse ! video/x-av1,stream-format=obu-stream,alignment=tu"));
    }
    Err("this graphics card does not encode H.264 or AV1".into())
}

/// Where the pictures come from.
enum Picture {
    Screen(portal::Screen),
    /// Moving patterns, as many as screens, to try everything else without sharing one.
    #[cfg(test)]
    Pattern(u32),
}

impl Picture {
    fn size(&self) -> (u32, u32) {
        match self {
            Picture::Screen(screen) => screen.size,
            #[cfg(test)]
            Picture::Pattern(screens) => (1920 * screens, 1080),
        }
    }

    fn source(&self, fps: u32) -> String {
        match self {
            // The desktop sends a picture when something changes: `keepalive-time` repeats the last one so the pace holds.
            Picture::Screen(screen) => {
                let shown: Vec<(String, Place)> = screen.shown.iter().map(|s| (format!("pipewiresrc fd={} path={} do-timestamp=true keepalive-time={} resend-last=true", s.fd.as_raw_fd(), s.node, 1000 / fps), s.place)).collect();
                compose(&shown, screen.size)
            }
            #[cfg(test)]
            Picture::Pattern(screens) => {
                let shown: Vec<(String, Place)> = (0..*screens).map(|i| (format!("videotestsrc is-live=true do-timestamp=true pattern={} ! video/x-raw,format=BGRx,width=1920,height=1080,framerate={fps}/1", if i == 0 { "ball" } else { "smpte" }), (1920 * i as i32, 0, 1920, 1080))).collect();
                compose(&shown, self.size())
            }
        }
    }
}

/// One source as it is; several drawn into one picture of `size` by the graphics card, each at its place.
fn compose(sources: &[(String, Place)], (width, height): (u32, u32)) -> String {
    if let [(only, _)] = sources {
        return only.clone();
    }
    // It starts at the first picture, not at the zero of the clock.
    let mut description = "vacompositor name=screens start-time-selection=first latency=100000000".to_owned();
    for (i, (_, (x, y, w, h))) in sources.iter().enumerate() {
        description += &format!(" sink_{i}::xpos={x} sink_{i}::ypos={y} sink_{i}::width={w} sink_{i}::height={h}");
    }
    for (i, (source, _)) in sources.iter().enumerate() {
        description += &format!(" {source} ! queue max-size-buffers=4 leaky=downstream ! vapostproc ! video/x-raw(memory:VAMemory),format=NV12 ! screens.sink_{i}");
    }
    description + &format!(" screens. ! video/x-raw(memory:VAMemory),width={width},height={height}")
}

/// The screen, encoded, into an `appsink` called `video`.
fn video(picture: &Picture, config: &Config) -> Result<String, String> {
    let (width, height) = config.size(picture.size().0, picture.size().1);
    let fps = config.fps;
    Ok(format!(
        // Converted before the pace is evened out: a repeated picture is not converted again.
        "{} ! queue max-size-buffers=4 leaky=downstream \
         ! vapostproc ! video/x-raw(memory:VAMemory),format=NV12,width={width},height={height} \
         ! videorate skip-to-first=true ! video/x-raw(memory:VAMemory),framerate={fps}/1 \
         ! {} ! appsink name=video sync=false",
        picture.source(fps),
        encoder(config.bitrate(width, height), fps)?,
    ))
}

const RAW: &str = "audio/x-raw,format=S16LE,rate=48000,channels=2";

/// Each source to be recorded, named as the Windows recorder names it, with the start of its pipeline.
fn sources(config: &Config) -> Vec<(&'static str, String)> {
    let convert = format!("queue ! audioconvert ! audioresample ! {RAW}");
    let mut found = Vec::new();
    if config.audio && config.tracks {
        for name in [apps::PC, apps::VOICE] {
            found.push((name, format!("{} ! {convert}", apps::source(name))));
        }
    } else if config.audio {
        found.push((apps::PC, format!("pulsesrc device=@DEFAULT_MONITOR@ ! {convert}")));
    }
    if config.mic {
        let device = if config.mic_device.is_empty() { String::new() } else { format!("device=\"{}\" ", config.mic_device.replace(['"', '\\'], "")) };
        let volume = f64::from(config.mic_volume) / 100.0;
        found.push(("mic", format!("pulsesrc {device}! queue ! volume volume={volume} ! audioconvert ! audioresample ! {RAW}")));
    }
    found
}

/// The sound pipeline, with an `appsink` for each track: `sound0` is the mix, the others the sources kept apart.
/// Returns it with the names of those.
fn sound(config: &Config) -> Option<(String, Vec<&'static str>)> {
    let sources = sources(config);
    if sources.is_empty() {
        return None;
    }
    let aac = |i: usize| format!("audioconvert ! {RAW} ! fdkaacenc bitrate=192000 ! aacparse ! appsink name=sound{i} sync=false");
    let apart = config.tracks && sources.len() > 1;
    // From the first sound that arrives, not from the zero of the clock; and some slack for a source that is late.
    let mut description = format!("audiomixer name=mix start-time-selection=first latency=200000000 ! {}", aac(0));
    let mut names = Vec::new();
    for (i, (name, source)) in sources.iter().enumerate() {
        if apart {
            names.push(*name);
            description += &format!(" {source} ! tee name=t{i} ! queue ! mix.  t{i}. ! queue ! {}", aac(names.len()));
        } else {
            description += &format!(" {source} ! mix.");
        }
    }
    Some((description, names))
}

/// Builds and starts a pipeline on the computer's clock, so that times from two of them can be compared.
fn run(description: &str) -> Result<gst::Pipeline, String> {
    let pipeline = gst::parse::launch(description).map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline")?;
    pipeline.use_clock(Some(&gst::SystemClock::obtain()));
    pipeline.set_start_time(gst::ClockTime::NONE);
    pipeline.set_base_time(gst::ClockTime::ZERO);
    Ok(pipeline)
}

fn play(pipeline: &gst::Pipeline) -> Result<(), String> {
    let failed = |pipeline: &gst::Pipeline| {
        let told = pipeline.bus().and_then(|bus| bus.pop_filtered(&[gst::MessageType::Error]));
        match told.as_ref().map(|m| m.view()) {
            Some(gst::MessageView::Error(e)) => format!("{} ({})", e.error(), e.debug().unwrap_or_default()),
            _ => "the capture did not start".into(),
        }
    };
    if pipeline.set_state(gst::State::Playing).is_err() {
        return Err(failed(pipeline));
    }
    match pipeline.state(gst::ClockTime::from_seconds(10)).0 {
        Ok(_) => Ok(()),
        Err(_) => Err(failed(pipeline)),
    }
}

/// An MP4 being written from packets that are already encoded.
struct File {
    pipeline: gst::Pipeline,
    path: PathBuf,
    video: Out,
    sounds: Vec<Out>,
    /// What each source kept apart is called.
    names: Vec<&'static str>,
}

impl File {
    fn create(path: &Path, video: &gst::Caps, sounds: &[gst::Caps], names: &[&'static str]) -> Result<File, String> {
        // Which entry of the muxer is which is said: left to guess, the video may get one for sound.
        let mut description = "appsrc name=video format=time ! queue ! mux.video_0 mp4mux name=mux ! filesink name=file".to_owned();
        for i in 0..sounds.len() {
            description += &format!(" appsrc name=sound{i} format=time ! queue ! mux.audio_{i}");
        }
        let pipeline = gst::parse::launch(&description).map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline")?;
        pipeline.by_name("file").ok_or("no file")?.set_property("location", path.to_str().ok_or("a folder with a name that cannot be written")?);
        let start = Arc::new(Mutex::new(Clock::default()));
        let source = |name: &str, caps: &gst::Caps, is_video: bool| -> Result<Out, String> {
            let source = pipeline.by_name(name).and_then(|e| e.downcast::<AppSrc>().ok()).ok_or_else(|| format!("no {name}"))?;
            source.set_caps(Some(caps));
            // Everything is handed over at once.
            source.set_max_bytes(0);
            Ok(Out { source, start: start.clone(), video: is_video })
        };
        let video = source("video", video, true)?;
        let sounds = sounds.iter().enumerate().map(|(i, caps)| source(&format!("sound{i}"), caps, false)).collect::<Result<_, _>>()?;
        pipeline.set_state(gst::State::Playing).map_err(|e| e.to_string())?;
        Ok(File { pipeline, path: path.to_owned(), video, sounds, names: names.to_vec() })
    }

    /// Writes the index of the file and closes it.
    fn finish(self) -> Result<(), String> {
        for out in self.sounds.iter().chain([&self.video]) {
            let _ = out.source.end_of_stream();
        }
        let bus = self.pipeline.bus().ok_or("no bus")?;
        let told = bus.timed_pop_filtered(gst::ClockTime::from_seconds(60), &[gst::MessageType::Eos, gst::MessageType::Error]);
        let result = match told.as_ref().map(|m| m.view()) {
            Some(gst::MessageView::Eos(_)) => Ok(()),
            Some(gst::MessageView::Error(e)) => Err(e.error().to_string()),
            _ => Err("writing the file did not end".into()),
        };
        let _ = self.pipeline.set_state(gst::State::Null);
        if result.is_ok() && !self.names.is_empty() {
            crate::mark::mark(&self.path, &self.names).map_err(|e| e.to_string())?;
        }
        result
    }
}

struct Recording {
    file: File,
    /// Only with settings of its own: the pipeline that encodes them, and its video.
    own: Option<(gst::Pipeline, Shared)>,
}

/// What is kept of the streams, which outlives a pipeline that has to be built again.
#[derive(Default, Clone)]
pub struct Kept {
    video: Shared,
    sounds: Vec<Shared>,
}

pub struct Engine {
    config: Config,
    picture: Picture,
    clips: gst::Pipeline,
    sound: Option<gst::Pipeline>,
    kept: Kept,
    names: Vec<&'static str>,
    recording: Option<Recording>,
    /// Links the programs' sound to the tracks apart, while it lives.
    _apps: Option<apps::Linker>,
}

impl Engine {
    pub fn start(config: Config, kept: Kept) -> Result<Engine, String> {
        gst::init().map_err(|e| e.to_string())?;
        let screen = portal::open(config.cursor, &system::places(&config.monitors()), || {
            super::card(tr("Share the screens to record", "Comparte las pantallas a grabar"), tr("Tick each of the chosen ones in the system dialog", "Marca cada una de las elegidas en el diálogo del sistema"), None)
        })?;
        Engine::with(config, Picture::Screen(screen), kept)
    }

    fn with(config: Config, picture: Picture, mut kept: Kept) -> Result<Engine, String> {
        let clips = run(&video(&picture, &config)?)?;
        // A little over what is asked for: a clip starts at a whole picture, and there is one every two seconds.
        let span = gst::ClockTime::from_seconds(u64::from(config.keep()) + 2);
        keep(&clips, "video", &kept.video, span)?;
        let (sound, names) = match sound(&config) {
            Some((description, names)) => {
                let pipeline = run(&description)?;
                kept.sounds.resize_with(names.len() + 1, Shared::default);
                for (i, track) in kept.sounds.iter().enumerate() {
                    keep(&pipeline, &format!("sound{i}"), track, span)?;
                }
                (Some(pipeline), names)
            }
            None => {
                kept.sounds.clear();
                (None, Vec::new())
            }
        };
        play(&clips)?;
        // The outputs the tracks apart listen to have to exist first.
        let linker = (config.audio && config.tracks).then(apps::Linker::start);
        if let Some(sound) = &sound {
            play(sound)?;
        }
        Ok(Engine { config, picture, clips, sound, kept, names, recording: None, _apps: linker })
    }

    pub fn kept(&self) -> Kept {
        self.kept.clone()
    }

    /// What went wrong, if the capture is no longer running.
    pub fn broken(&self) -> Option<String> {
        for pipeline in [Some(&self.clips), self.sound.as_ref(), self.recording.as_ref().and_then(|r| r.own.as_ref()).map(|own| &own.0)].into_iter().flatten() {
            if let Some(told) = pipeline.bus().and_then(|bus| bus.pop_filtered(&[gst::MessageType::Error, gst::MessageType::Eos])) {
                return Some(match told.view() {
                    gst::MessageView::Error(e) => e.error().to_string(),
                    _ => "the capture ended".into(),
                });
            }
        }
        // The last picture is repeated when the screen is still: none for a while means none will come.
        let last = lock(&self.kept.video).ring.back().map(|p| p.time)?;
        let now = gst::SystemClock::obtain().time();
        (now.saturating_sub(last) > gst::ClockTime::from_seconds(5)).then(|| "no more pictures".into())
    }

    /// The last `seconds` to `path`.
    pub fn save(&self, path: &Path, seconds: u32) -> Result<(), String> {
        // Taken at once, so that what arrives while writing does not wait.
        let copy = |track: &Shared| {
            let track = lock(track);
            (track.ring.clone(), track.caps.clone())
        };
        let (video, video_caps) = copy(&self.kept.video);
        let sounds: Vec<_> = self.kept.sounds.iter().map(copy).collect();
        let nothing = "nothing has been captured yet";
        let newest = video.back().ok_or(nothing)?.time;
        let from = newest.saturating_sub(gst::ClockTime::from_seconds(u64::from(seconds)));
        // The last whole picture at or before that moment; with less in memory, the first there is.
        let first = video.iter().rposition(|p| p.key() && p.time <= from).or_else(|| video.iter().position(Packet::key)).ok_or(nothing)?;
        let caps: Vec<gst::Caps> = sounds.iter().filter_map(|(_, caps)| caps.clone()).collect();
        let names = if caps.len() == self.names.len() + 1 { &self.names[..] } else { &[] };
        let file = File::create(path, video_caps.as_ref().ok_or(nothing)?, &caps, names)?;
        video.range(first..).for_each(|p| file.video.push(p));
        for (out, (ring, _)) in file.sounds.iter().zip(sounds.iter().filter(|(_, caps)| caps.is_some())) {
            ring.iter().filter(|p| p.time <= newest).for_each(|p| out.push(p));
        }
        file.finish()
    }

    /// Holds the recording or lets it go on.
    pub fn pause(&mut self, held: bool) {
        let Some(recording) = &self.recording else { return };
        {
            let mut clock = recording.file.video.start.lock().unwrap_or_else(PoisonError::into_inner);
            match held {
                true => (clock.paused, clock.resuming) = (Some(clock.paused.unwrap_or_else(|| gst::SystemClock::obtain().time())), false),
                false => clock.resuming = clock.paused.is_some(),
            }
        }
        if !held {
            // Not to wait up to two seconds for the next whole picture.
            let pipeline = recording.own.as_ref().map_or(&self.clips, |own| &own.0);
            if let Some(sink) = pipeline.by_name("video") {
                let wanted = gst::Structure::builder("GstForceKeyUnit").field("all-headers", true).build();
                sink.send_event(gst::event::CustomUpstream::new(wanted));
            }
        }
    }

    /// The file being recorded.
    pub fn writing(&self) -> Option<&Path> {
        self.recording.as_ref().map(|r| r.file.path.as_path())
    }

    pub fn size(&self) -> (u32, u32) {
        self.picture.size()
    }

    pub fn recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn record(&mut self, path: &Path) -> Result<(), String> {
        let wanted = self.config.recording();
        let own = match self.config.records_like(&wanted) {
            true => None,
            false => {
                // Its own connection to the screen: the portal gives as many as are asked for.
                let pipeline = run(&video(&self.picture, &wanted)?)?;
                let track = Shared::default();
                keep(&pipeline, "video", &track, gst::ClockTime::from_seconds(2))?;
                play(&pipeline)?;
                Some((pipeline, track))
            }
        };
        let track = own.as_ref().map_or(&self.kept.video, |own| &own.1).clone();
        // The first packets tell what the file holds.
        let video_caps = (0..100).find_map(|_| lock(&track).caps.clone().or_else(|| {
            std::thread::sleep(Duration::from_millis(30));
            None
        }));
        let caps: Vec<gst::Caps> = self.kept.sounds.iter().filter_map(|t| lock(t).caps.clone()).collect();
        let names = if caps.len() == self.names.len() + 1 { &self.names[..] } else { &[] };
        let file = File::create(path, &video_caps.ok_or("nothing is being captured")?, &caps, names)?;
        {
            // From the last whole picture on, so that it starts at once.
            let mut track = lock(&track);
            if let Some(key) = track.ring.iter().rposition(Packet::key) {
                track.ring.range(key..).for_each(|p| file.video.push(p));
            }
            track.out = Some(file.video.clone());
        }
        for (track, out) in self.kept.sounds.iter().filter(|t| lock(t).caps.is_some()).zip(&file.sounds) {
            // The sound of those first pictures goes too; what is from before them is left out.
            let mut track = lock(track);
            track.ring.iter().for_each(|p| out.push(p));
            track.out = Some(out.clone());
        }
        self.recording = Some(Recording { file, own });
        Ok(())
    }

    pub fn stop_recording(&mut self) -> Result<PathBuf, String> {
        let recording = self.recording.take().ok_or("nothing is being recorded")?;
        for track in self.kept.sounds.iter().chain([&self.kept.video]) {
            lock(track).out = None;
        }
        if let Some((pipeline, track)) = &recording.own {
            lock(track).out = None;
            let _ = pipeline.set_state(gst::State::Null);
        }
        let path = recording.file.path.clone();
        recording.file.finish()?;
        Ok(path)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.clips.set_state(gst::State::Null);
        if let Some(sound) = &self.sound {
            let _ = sound.set_state(gst::State::Null);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the graphics card: `cargo test -p talis-replay -- --ignored --nocapture`.
    #[test]
    #[ignore = "uses the graphics card and the sound server"]
    fn saves_a_clip_and_a_recording_with_its_own_settings() {
        gst::init().unwrap();
        let folder = std::env::var_os("TALIS_TEST_OUT").map_or_else(std::env::temp_dir, PathBuf::from);
        let config = Config { seconds: 30, fps: 60, record_same: false, record_height: 720, record_fps: 30, record_quality: crate::config::LOW, mic: true, tracks: true, ..Default::default() };
        let mut engine = Engine::with(config, Picture::Pattern(1), Kept::default()).unwrap();
        std::thread::sleep(Duration::from_secs(12));
        let clip = folder.join("test-clip.mp4");
        engine.save(&clip, 5).unwrap();
        engine.record(&folder.join("test-recording.mp4")).unwrap();
        std::thread::sleep(Duration::from_secs(6));
        engine.stop_recording().unwrap();
        assert!(std::fs::metadata(&clip).unwrap().len() > 10_000);
    }

    #[test]
    #[ignore = "uses the graphics card"]
    fn two_screens_are_recorded_as_one_picture() {
        gst::init().unwrap();
        let folder = std::env::var_os("TALIS_TEST_OUT").map_or_else(std::env::temp_dir, PathBuf::from);
        let config = Config { seconds: 30, fps: 60, height: 0, audio: false, mic: false, ..Default::default() };
        let engine = Engine::with(config, Picture::Pattern(2), Kept::default()).unwrap();
        std::thread::sleep(Duration::from_secs(6));
        assert_eq!(engine.broken(), None);
        let clip = folder.join("test-screens.mp4");
        engine.save(&clip, 5).unwrap();
        assert!(std::fs::metadata(&clip).unwrap().len() > 10_000);
    }

    #[test]
    fn trim_keeps_at_least_the_wanted_span_from_a_whole_picture() {
        gst::init().unwrap();
        let mut ring: VecDeque<Packet> = (0..100)
            .map(|i| {
                let mut buffer = gst::Buffer::new();
                if i % 10 != 0 {
                    buffer.make_mut().set_flags(gst::BufferFlags::DELTA_UNIT);
                }
                Packet { buffer, time: gst::ClockTime::from_seconds(i) }
            })
            .collect();
        trim(&mut ring, gst::ClockTime::from_seconds(30));
        assert!(ring[0].key());
        assert_eq!(ring[0].time, gst::ClockTime::from_seconds(60));
    }
}
