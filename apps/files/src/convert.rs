//! Converting from the right click menu. Pictures are converted here (`ops`); sound and video with `ffmpeg`, and
//! documents, tables and presentations with LibreOffice, when the computer has them: nothing is bundled.

use crate::{
    i18n::tr,
    ops::{self, Progress},
    sys::Quiet as _,
};
use std::{
    fs,
    io::{BufRead as _, BufReader, Read as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{OnceLock, atomic::Ordering::Relaxed},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Picture,
    Audio,
    Video,
    Document,
    Table,
    Slides,
}

/// (name in the menu, extension of the result).
type Format = (&'static str, &'static str);

const AUDIO: &[Format] = &[("MP3", "mp3"), ("M4A", "m4a"), ("OGG", "ogg"), ("Opus", "opus"), ("FLAC", "flac"), ("WAV", "wav")];
const VIDEO: &[Format] = &[("MP4", "mp4"), ("MKV", "mkv"), ("WebM", "webm"), ("GIF", "gif"), ("MP3", "mp3"), ("WAV", "wav")];
const DOCUMENT: &[Format] = &[("PDF", "pdf"), ("Word (DOCX)", "docx"), ("OpenDocument (ODT)", "odt"), ("TXT", "txt")];
const TABLE: &[Format] = &[("Excel (XLSX)", "xlsx"), ("OpenDocument (ODS)", "ods"), ("CSV", "csv"), ("PDF", "pdf")];
const SLIDES: &[Format] = &[("PDF", "pdf"), ("PowerPoint (PPTX)", "pptx"), ("OpenDocument (ODP)", "odp")];

fn extension(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

pub fn family(path: &Path) -> Option<Family> {
    if ops::is_image(path) {
        return Some(Family::Picture);
    }
    Some(match extension(path).as_str() {
        "mp3" | "m4a" | "aac" | "ogg" | "oga" | "opus" | "flac" | "wav" | "wma" | "aif" | "aiff" => Family::Audio,
        "mp4" | "m4v" | "mkv" | "webm" | "mov" | "avi" | "wmv" | "flv" | "mpg" | "mpeg" | "3gp" | "m2ts" => Family::Video,
        "doc" | "docx" | "odt" | "rtf" => Family::Document,
        "xls" | "xlsx" | "xlsm" | "ods" | "csv" => Family::Table,
        "ppt" | "pptx" | "odp" => Family::Slides,
        _ => return None,
    })
}

/// A program on the `PATH`.
fn on_the_path(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|dir| dir.is_absolute()).map(|dir| dir.join(&file)).find(|p| p.is_file())
}

fn ffmpeg() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND.get_or_init(|| on_the_path("ffmpeg")).as_deref()
}

fn office() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            // Its installer for Windows does not add it to the PATH.
            let installed = || ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join(r"LibreOffice\program\soffice.exe")).find(|p| p.is_file());
            on_the_path("soffice").or_else(installed)
        })
        .as_deref()
}

/// What the selection can be converted to: nothing if the files are of different families or the program that
/// does it is not installed. A format all of them already have is not offered.
pub fn formats(files: &[PathBuf]) -> Option<(Family, Vec<Format>)> {
    let kind = family(files.first()?)?;
    if files.iter().any(|f| family(f) != Some(kind)) {
        return None;
    }
    let (all, can): (&[Format], bool) = match kind {
        Family::Picture => (&ops::CONVERSIONS, true),
        Family::Audio => (AUDIO, ffmpeg().is_some()),
        Family::Video => (VIDEO, ffmpeg().is_some()),
        Family::Document => (DOCUMENT, office().is_some()),
        Family::Table => (TABLE, office().is_some()),
        Family::Slides => (SLIDES, office().is_some()),
    };
    // Pictures keep all of theirs: converting a JPEG into JPEG also turns it upright.
    let left: Vec<Format> = all.iter().copied().filter(|(_, ext)| kind == Family::Picture || files.iter().any(|f| extension(f) != *ext)).collect();
    (can && !left.is_empty()).then_some((kind, left))
}

/// Saves next to `source` a copy in the `ext` format, without overwriting anything. `done` is told how much of the
/// file has been gone through, from 0 to 1.
pub fn convert(source: &Path, ext: &str, progress: &Progress, done: &dyn Fn(f32)) -> Result<(), String> {
    match family(source) {
        Some(Family::Picture) => ops::convert_image(source, ext).map(drop),
        Some(Family::Audio | Family::Video) => media(source, ext, progress, done),
        Some(_) => document(source, ext, progress),
        None => Err(tr("This file cannot be converted", "Este archivo no se puede convertir").to_owned()),
    }
}

fn target(source: &Path, ext: &str) -> PathBuf {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    ops::free_name(source.parent().unwrap_or(Path::new(".")), &format!("{stem}.{ext}"), false)
}

/// Runs to the end unless cancelled, giving each line of its output to `line`. The error is what it said last.
fn run(mut command: Command, progress: &Progress, mut line: impl FnMut(&str) + Send) -> Result<(), String> {
    let mut child = command.quiet().stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let out = child.stdout.take();
    let mut err = child.stderr.take();
    let (status, said) = std::thread::scope(|scope| {
        let said = scope.spawn(move || {
            let mut said = Vec::new();
            if let Some(err) = &mut err {
                let _ = err.read_to_end(&mut said);
            }
            String::from_utf8_lossy(&said).into_owned()
        });
        scope.spawn(move || {
            if let Some(out) = out {
                BufReader::new(out).lines().map_while(Result::ok).for_each(|l| line(&l));
            }
        });
        let status = loop {
            if progress.cancel.load(Relaxed) {
                let _ = child.kill();
            }
            match child.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                other => break other,
            }
        };
        (status, said.join().unwrap_or_default())
    });
    match status {
        Ok(Some(status)) if status.success() => Ok(()),
        _ => Err(said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("?").trim().to_owned()),
    }
}

/// The length in seconds and the codecs, as `ffprobe` says them.
fn probe(source: &Path) -> (f32, Vec<(String, String)>) {
    let Some(ffprobe) = ffmpeg().map(|f| f.with_file_name(format!("ffprobe{}", std::env::consts::EXE_SUFFIX))) else { return (0.0, Vec::new()) };
    let out = Command::new(ffprobe)
        .quiet()
        .args(["-v", "error", "-show_entries", "format=duration:stream=codec_type,codec_name", "-of", "compact=nk=0"])
        .arg(source)
        .stdin(Stdio::null())
        .output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let value = |line: &str, key: &str| line.split('|').find_map(|part| part.strip_prefix(key)?.strip_prefix('=')).map(str::to_owned);
    let length = text.lines().find_map(|l| value(l, "duration")?.parse().ok()).unwrap_or(0.0);
    let streams = text.lines().filter_map(|l| Some((value(l, "codec_type")?, value(l, "codec_name")?))).collect();
    (length, streams)
}

/// The ways of asking `ffmpeg` for a format, the best first: what goes before the input and what goes after it.
/// Which encoders there are depends on how it was built and on the graphics card, so the next one is tried.
fn recipes(ext: &str, streams: &[(String, String)]) -> Vec<(Vec<String>, Vec<String>)> {
    let words = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let plain = |after: &str| vec![(Vec::new(), words(after))];
    // Every sound track is kept (a clip of Talis Replay has the computer, Discord and the microphone apart).
    let tracks = "-map 0:V:0 -map 0:a?";
    match ext {
        "mp3" => plain("-vn -c:a libmp3lame -q:a 2"),
        "m4a" => plain("-vn -c:a aac -b:a 192k"),
        "ogg" => plain("-vn -c:a libvorbis -q:a 5"),
        "opus" => plain("-vn -c:a libopus -b:a 128k"),
        "flac" => plain("-vn -c:a flac"),
        "wav" => plain("-vn -c:a pcm_s16le"),
        "gif" => plain("-an -vf fps=12,scale=min(640\\,iw):-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"),
        "webm" => plain(&format!("{tracks} -c:v libvpx-vp9 -crf 32 -b:v 0 -row-mt 1 -cpu-used 4 -pix_fmt yuv420p -c:a libopus -b:a 128k")),
        "mkv" => {
            let mut ways = plain("-map 0:V? -map 0:a? -c copy");
            ways.extend(plain("-map 0:V? -map 0:a? -c:v copy -c:a aac -b:a 192k"));
            ways
        }
        "mp4" => {
            let all = |kind: &str, fit: &[&str]| streams.iter().filter(|(k, _)| k == kind).all(|(_, codec)| fit.contains(&codec.as_str()));
            let mut ways = Vec::new();
            // What an MP4 can hold as it is goes over without encoding: at once and with nothing lost.
            let picture = all("video", &["h264", "hevc", "av1", "png", "mjpeg"]);
            if picture && all("audio", &["aac", "mp3"]) {
                ways.extend(plain(&format!("{tracks} -c copy -movflags +faststart")));
            }
            if picture {
                ways.extend(plain(&format!("{tracks} -c:v copy -c:a aac -b:a 192k -movflags +faststart")));
            }
            let sound = "-c:a aac -b:a 192k -movflags +faststart";
            let even = "pad=ceil(iw/2)*2:ceil(ih/2)*2";
            ways.extend(plain(&format!("{tracks} -vf {even} -c:v libx264 -crf 20 -pix_fmt yuv420p {sound}")));
            // Linux: the graphics card, whichever of them encodes.
            #[cfg(not(windows))]
            for card in 128..132 {
                ways.push((words(&format!("-vaapi_device /dev/dri/renderD{card}")), words(&format!("{tracks} -vf {even},format=nv12,hwupload -c:v h264_vaapi -qp 22 {sound}"))));
            }
            ways.extend(plain(&format!("{tracks} -vf {even} -c:v h264_nvenc -cq 22 -pix_fmt yuv420p {sound}")));
            #[cfg(windows)]
            ways.extend(plain(&format!("{tracks} -vf {even} -c:v h264_mf -b:v 10M -pix_fmt yuv420p {sound}")));
            ways.extend(plain(&format!("{tracks} -vf {even} -c:v libopenh264 -b:v 10M -pix_fmt yuv420p {sound}")));
            // Without an H.264 encoder (Fedora ships none) the picture goes in AV1.
            #[cfg(not(windows))]
            for card in 128..132 {
                ways.push((words(&format!("-vaapi_device /dev/dri/renderD{card}")), words(&format!("{tracks} -vf {even},format=nv12,hwupload -c:v av1_vaapi -global_quality 100 {sound}"))));
            }
            ways.extend(plain(&format!("{tracks} -vf {even} -c:v libsvtav1 -crf 32 -preset 8 -pix_fmt yuv420p {sound}")));
            ways
        }
        _ => Vec::new(),
    }
}

fn media(source: &Path, ext: &str, progress: &Progress, done: &dyn Fn(f32)) -> Result<(), String> {
    let program = ffmpeg().ok_or_else(|| tr("ffmpeg is not installed", "ffmpeg no está instalado").to_owned())?;
    let (length, streams) = probe(source);
    let target = target(source, ext);
    let mut last = String::new();
    for (before, after) in recipes(ext, &streams) {
        let mut command = Command::new(program);
        command.args(["-nostdin", "-n", "-v", "error", "-nostats", "-progress", "pipe:1"]).args(&before).arg("-i").arg(source).args(&after).arg(&target);
        let (sender, seconds) = std::sync::mpsc::channel::<f32>();
        let result = std::thread::scope(|scope| {
            // `done` stays on this thread: the reader only sends the moment reached.
            let running = scope.spawn(|| {
                run(command, progress, move |line| {
                    if let Some(at) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<f32>().ok()) {
                        let _ = sender.send(at / 1e6);
                    }
                })
            });
            for at in seconds {
                if length > 0.0 {
                    done((at / length).clamp(0.0, 1.0));
                }
            }
            running.join().unwrap_or_else(|_| Err("ffmpeg".to_owned()))
        });
        match result {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
        // What was left half done is ours: the name was free.
        let _ = fs::remove_file(&target);
        if progress.cancel.load(Relaxed) {
            return Ok(());
        }
    }
    Err(last)
}

fn document(source: &Path, ext: &str, progress: &Progress) -> Result<(), String> {
    let program = office().ok_or_else(|| tr("LibreOffice is not installed", "LibreOffice no está instalado").to_owned())?;
    let parent = source.parent().unwrap_or(Path::new("."));
    // LibreOffice names the result itself and overwrites: it writes in a new folder and the file is moved out.
    let work = ops::free_name(parent, ".talis-convert", true);
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    // With a profile of its own it also works while LibreOffice is open.
    let profile = std::env::temp_dir().join(format!("talis-office-{}", std::process::id()));
    let filter = match ext {
        // UTF-8, comma and quotes.
        "csv" => "csv:Text - txt - csv (StarCalc):44,34,76",
        "txt" => "txt:Text (encoded):UTF8",
        other => other,
    };
    let mut command = Command::new(program);
    command.arg(format!("-env:UserInstallation={}", crate::convert::address(&profile))).args(["--headless", "--convert-to", filter, "--outdir"]).arg(&work).arg(source);
    let result = run(command, progress, |_| {});
    let made = fs::read_dir(&work).ok().and_then(|mut files| files.next()).and_then(Result::ok).map(|f| f.path());
    let result = match made {
        _ if progress.cancel.load(Relaxed) => Ok(()),
        Some(made) => result.and_then(|()| fs::rename(made, target(source, ext)).map_err(|e| e.to_string())),
        None => result.and(Err(tr("LibreOffice could not convert it", "LibreOffice no pudo convertirlo").to_owned())),
    };
    let _ = fs::remove_dir_all(work);
    let _ = fs::remove_dir_all(profile);
    result
}

/// A folder as the `file://` address LibreOffice asks for.
fn address(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => out.push(char::from(byte)),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_formats_of_one_family_at_a_time() {
        assert_eq!(family(Path::new("a.MP4")), Some(Family::Video));
        assert_eq!(family(Path::new("a.ogg")), Some(Family::Audio));
        assert_eq!(family(Path::new("a.zip")), None);
        assert!(formats(&["a.png".into(), "b.mp4".into()]).is_none());
        let (kind, list) = formats(&["a.jpg".into()]).unwrap();
        assert!(kind == Family::Picture && list.len() == 3);
    }

    /// Needs `ffmpeg` and LibreOffice: `cargo test -p talis-files -- --ignored converts_with`.
    #[test]
    #[ignore]
    fn converts_with_the_programs_of_the_computer() {
        let root = std::env::temp_dir().join(format!("talis-converting-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let clip = root.join("my clip.mkv");
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=321x241:rate=30:duration=2", "-f", "lavfi", "-i", "sine=duration=2", "-f", "lavfi", "-i", "sine=frequency=800:duration=2"])
            .args(["-map", "0", "-map", "1", "-map", "2", "-c:v", "ffv1", "-c:a", "flac"])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(made.success());
        let progress = Progress::default();
        let check = |source: &Path, ext: &str| {
            convert(source, ext, &progress, &|_| {}).unwrap_or_else(|e| panic!("{ext}: {e}"));
            let out = source.with_extension(ext);
            assert!(fs::metadata(&out).unwrap().len() > 0, "{ext}");
            out
        };
        let mp4 = check(&clip, "mp4");
        assert_eq!(probe(&mp4).1.iter().filter(|(k, _)| k == "audio").count(), 2);
        for (_, ext) in VIDEO.iter().filter(|(_, e)| !["mp4", "mkv"].contains(e)) {
            check(&clip, ext);
        }
        let wav = root.join("my clip.wav");
        for (_, ext) in AUDIO.iter().filter(|(_, e)| *e != "wav") {
            check(&wav, ext);
        }
        let table = root.join("sheet.csv");
        fs::write(&table, "a,b\n1,ñ\n").unwrap();
        for (_, ext) in TABLE.iter().filter(|(_, e)| *e != "csv") {
            check(&table, ext);
        }
        let text = root.join("doc.rtf");
        fs::write(&text, r"{\rtf1 hello}").unwrap();
        for (_, ext) in DOCUMENT {
            check(&text, ext);
        }
        let _ = fs::remove_dir_all(root);
    }
}
