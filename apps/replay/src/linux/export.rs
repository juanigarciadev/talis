//! What the editor does to a clip, on Linux: with the `ffmpeg` and `ffprobe` programs. The same names as on Windows.

use std::{
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{mark, save};

fn run(args: &mut Command, out: &Path) -> Result<(), String> {
    let done = args.stdin(Stdio::null()).output().map_err(|e| format!("ffmpeg: {e}"))?;
    if done.status.success() {
        return Ok(());
    }
    let _ = std::fs::remove_file(out);
    Err(String::from_utf8_lossy(&done.stderr).lines().last().unwrap_or("ffmpeg failed").to_owned())
}

fn ffmpeg() -> Command {
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-nostdin", "-y"]);
    command
}

/// How long a clip is, in seconds.
pub fn seconds(clip: &Path) -> Option<f64> {
    let out = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(clip).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Writes to `to` a copy of `clip` with each source at its percent of volume in `levels` (one for each of
/// [`mark::sources`], 0 leaves it out). The picture is copied as it is.
pub fn remix(clip: &Path, levels: &[u32], to: &Path) -> Result<(), String> {
    // The first sound is the mix of them all: the sources follow it.
    let kept: Vec<(usize, u32)> = levels.iter().enumerate().filter(|(_, level)| **level > 0).map(|(i, level)| (i + 1, *level)).collect();
    let mut command = ffmpeg();
    command.arg("-i").arg(clip).args(["-map", "0:v:0", "-c:v", "copy"]);
    if !kept.is_empty() {
        let mut graph: String = kept.iter().map(|(track, level)| format!("[0:a:{track}]volume={}[s{track}];", f64::from(*level) / 100.0)).collect();
        graph.extend(kept.iter().map(|(track, _)| format!("[s{track}]")));
        graph += &format!("amix=inputs={}:normalize=0[mix]", kept.len());
        command.args(["-filter_complex", &graph, "-map", "[mix]", "-c:a", "aac", "-b:a", "192k"]);
    }
    command.arg(to);
    run(&mut command, to)
}

/// Writes to `out` the part between `from` and `to` seconds. From the start of the clip nothing is compressed again;
/// cut further in, the picture is, because a copy could only begin at a whole one, up to two seconds earlier.
pub fn trim(clip: &Path, from: f64, to: f64, out: &Path) -> Result<(), String> {
    let mut command = ffmpeg();
    let exact = (from > 0.05).then(|| encoder(codec(clip))).flatten();
    if let Some((card, _)) = &exact {
        command.args(["-vaapi_device", card]);
    }
    command.args(["-ss", &format!("{from:.3}"), "-to", &format!("{to:.3}"), "-i"]).arg(clip);
    match &exact {
        None => {
            command.args(["-map", "0", "-c", "copy", "-avoid_negative_ts", "make_zero"]);
        }
        Some((_, codec)) => {
            // A little above what the clip has, so that it does not look worse.
            let rate = (video_rate(clip).unwrap_or(12_000_000) * 5 / 4).to_string();
            // Some cards write 1080 lines of AV1 as 1082: cut again from that, the padding would pile up.
            let lines = if *codec == "av1_vaapi" && video_value(clip, "stream=height").as_deref() == Some("1082") { "crop=iw:1080:0:0," } else { "" };
            command.args(["-map", "0", "-vf", &format!("{lines}format=nv12,hwupload"), "-c:v", codec, "-rc_mode", "VBR", "-b:v", &rate, "-maxrate", &rate, "-c:a", "aac", "-b:a", "192k"]);
        }
    }
    // Under another name until it is whole: the list would read half a file and keep what it saw.
    let part = out.with_extension("part");
    command.args(["-f", "mp4"]).arg(&part);
    run(&mut command, &part)?;
    std::fs::rename(&part, out).map_err(|e| e.to_string())?;
    // The sources stay apart in the copy too.
    let apart = mark::sources(clip);
    if !apart.is_empty() {
        let names: Vec<&str> = apart.iter().map(String::as_str).collect();
        let _ = mark::mark(out, &names);
    }
    Ok(())
}

/// How wide the pictures of the cards are.
pub const CARD: u32 = 384;
/// How wide the pictures along the timeline are.
pub const STRIP: u32 = 160;

/// The whole picture at or before `at` seconds, BGRA, `width` wide: nothing between two of them is decoded, which
/// is several times faster than the exact moment and enough for a thumbnail.
pub fn still(clip: &Path, at: f64, width: u32) -> Option<(u32, u32, Vec<u8>)> {
    // Near the end there may be none from there on: then from a little before.
    [0.0, 1.0, 2.0, 4.0].into_iter().find_map(|back| whole_picture(clip, (at - back).max(0.0), width))
}

fn whole_picture(clip: &Path, at: f64, width: u32) -> Option<(u32, u32, Vec<u8>)> {
    let mut command = ffmpeg();
    command.args(["-threads", "1", "-skip_frame", "nokey", "-noaccurate_seek", "-ss", &format!("{at:.3}"), "-i"]).arg(clip);
    command.args(["-an", "-frames:v", "1", "-vf", &format!("scale={width}:-2"), "-f", "rawvideo", "-pix_fmt", "bgra", "-"]);
    let pixels = command.output().ok()?.stdout;
    let height = pixels.len() as u32 / (width * 4);
    (height > 0).then_some((width, height, pixels))
}

/// The length and the picture of a clip, read once and kept in the cache folder until the file changes.
pub fn card(clip: &Path) -> (f64, Option<(u32, u32, Vec<u8>)>) {
    let kept = cached(clip);
    if let Some(found) = kept.as_ref().and_then(|file| std::fs::read(file).ok()).and_then(unpack) {
        return found;
    }
    let long = seconds(clip).unwrap_or(0.0);
    let picture = still(clip, (long / 3.0).min(2.0), CARD);
    if let (Some(file), Some((width, height, pixels))) = (kept, &picture) {
        let mut bytes = [long.to_le_bytes().as_slice(), &width.to_le_bytes(), &height.to_le_bytes()].concat();
        bytes.extend_from_slice(pixels);
        // Whole or not at all: another window may be reading it.
        let part = file.with_extension(format!("part{}", std::process::id()));
        if std::fs::write(&part, bytes).is_ok() {
            let _ = std::fs::rename(part, file);
        }
    }
    (long, picture)
}

fn unpack(mut bytes: Vec<u8>) -> Option<(f64, Option<(u32, u32, Vec<u8>)>)> {
    let long = f64::from_le_bytes(bytes.get(..8)?.try_into().ok()?);
    let width = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?);
    let height = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?);
    bytes.drain(..16);
    (bytes.len() == width as usize * height as usize * 4).then_some((long, Some((width, height, bytes))))
}

/// Where the picture of `clip` is kept: the name says which file, of what size and date.
fn cached(clip: &Path) -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let data = std::fs::metadata(clip).ok()?;
    let mut hash = DefaultHasher::new();
    (clip, data.len(), data.modified().ok()?).hash(&mut hash);
    let base = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".cache")))?;
    let folder = base.join("talis-replay/pictures");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join(format!("{:016x}", hash.finish())))
}

/// Video bits a second, height and frames a second that fit `seconds` into `bytes`.
pub fn plan(seconds: f64, bytes: u64) -> (u32, u32, u32) {
    // A tenth is left for the container and for an encoder that overshoots; the sound takes 96 kbps.
    let video = (bytes as f64 * 8.0 * 0.9 / seconds.max(1.0) - 96_000.0).max(150_000.0) as u32;
    let height = match video {
        7_000_000.. => 1080,
        1_800_000.. => 720,
        _ => 480,
    };
    (video, height, if video >= 5_000_000 { 60 } else { 30 })
}

/// What `ffprobe` says of one value of the video.
fn video_value(clip: &Path, entry: &str) -> Option<String> {
    let out = Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", entry, "-of", "csv=p=0"]).arg(clip).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn codec(clip: &Path) -> &'static str {
    match video_value(clip, "stream=codec_name").as_deref() {
        Some("av1") => "av1_vaapi",
        _ => "h264_vaapi",
    }
}

fn video_rate(clip: &Path) -> Option<u64> {
    video_value(clip, "stream=bit_rate")?.parse().ok()
}

/// The graphics card that encodes, and with which of ffmpeg's encoders: `wanted` if one can.
fn encoder(wanted: &str) -> Option<(String, &'static str)> {
    let cards: Vec<String> = std::fs::read_dir("/dev/dri").ok()?.flatten().map(|e| e.path().display().to_string()).filter(|p| p.contains("renderD")).collect();
    let mut codecs = ["h264_vaapi", "av1_vaapi"];
    codecs.sort_by_key(|codec| *codec != wanted);
    codecs.into_iter().find_map(|codec| {
        cards.iter().find(|card| {
            let mut test = ffmpeg();
            test.args(["-vaapi_device", card, "-f", "lavfi", "-i", "color=s=640x480:d=0.1", "-vf", "format=nv12,hwupload", "-c:v", codec, "-f", "null", "-"]);
            test.stderr(Stdio::null()).status().is_ok_and(|s| s.success())
        })
        .map(|card| (card.clone(), codec))
    })
}

/// The clip itself if it already fits; else "name (Discord).mp4" next to it.
pub fn fit(clip: &Path, limit_mb: u32) -> Result<PathBuf, String> {
    let limit = u64::from(limit_mb) * 1_000_000;
    let size = std::fs::metadata(clip).map_or(0, |m| m.len());
    if size <= limit {
        return Ok(clip.to_path_buf());
    }
    let folder = clip.parent().ok_or("no folder")?;
    let name = format!("{} (Discord)", clip.file_stem().unwrap_or_default().to_string_lossy());
    let to = save::free_name(folder, &name);
    let long = seconds(clip).ok_or("the length of the clip could not be read")?;
    let (card, codec) = encoder("h264_vaapi").ok_or("this computer has no video encoder ffmpeg can use")?;
    let mut aim = limit;
    // Encoders aim at a rate without promising it: once more, lower, if it came out too big.
    for _ in 0..2 {
        let (bitrate, height, fps) = plan(long, aim);
        let mut command = ffmpeg();
        command.args(["-vaapi_device", &card, "-i"]).arg(clip);
        command.args(["-map", "0:v:0", "-map", "0:a:0?", "-vf", &format!("fps={fps},format=nv12,hwupload,scale_vaapi=w=-2:h='min({height},ih)'")]);
        command.args(["-c:v", codec, "-rc_mode", "VBR", "-b:v", &bitrate.to_string(), "-maxrate", &bitrate.to_string(), "-c:a", "aac", "-b:a", "96k"]).arg(&to);
        run(&mut command, &to)?;
        let came = std::fs::metadata(&to).map_or(0, |m| m.len());
        if came <= limit {
            return Ok(to);
        }
        aim = aim * limit / came.max(1) * 95 / 100;
    }
    let _ = std::fs::remove_file(&to);
    Err("it does not fit in that size".into())
}

/// Puts the files on the clipboard, to paste them in a chat or in a folder.
pub fn copy(files: &[PathBuf]) -> Result<(), String> {
    let list: String = files
        .iter()
        .map(|file| {
            let escaped: String = file.as_os_str().as_encoded_bytes().iter().map(|&b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
            format!("file://{escaped}\r\n")
        })
        .collect();
    let mut child = Command::new("wl-copy").args(["--type", "text/uri-list"]).stdin(Stdio::piped()).spawn().map_err(|e| format!("wl-copy (wl-clipboard): {e}"))?;
    child.stdin.take().ok_or("wl-copy")?.write_all(list.as_bytes()).map_err(|e| e.to_string())?;
    child.wait().map_err(|e| e.to_string())?.success().then_some(()).ok_or_else(|| "wl-copy failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs ffmpeg and a graphics card that encodes: `TALIS_TEST_OUT=<folder with test-clip.mp4>`, after the
    /// recorder's own test.
    #[test]
    #[ignore = "needs a clip with its sources apart"]
    fn edits_a_clip() {
        let folder = PathBuf::from(std::env::var_os("TALIS_TEST_OUT").expect("TALIS_TEST_OUT"));
        let clip = folder.join("test-clip.mp4");
        let sources = mark::sources(&clip);
        assert!(!sources.is_empty());
        let (width, height, pixels) = still(&clip, 2.0, STRIP).unwrap();
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        let cut = folder.join("cut.mp4");
        trim(&clip, 2.0, 5.0, &cut).unwrap();
        assert!(seconds(&cut).unwrap() < seconds(&clip).unwrap());
        assert_eq!(mark::sources(&cut), sources);
        let mixed = folder.join("mixed.mp4");
        remix(&clip, &vec![100; sources.len()], &mixed).unwrap();
        assert!(mark::sources(&mixed).is_empty());
        let small = fit(&clip, 1).unwrap();
        assert!(std::fs::metadata(small).unwrap().len() <= 1_000_000);
    }
}
