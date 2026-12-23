//! The sound of single programs, for the tracks kept apart: two silent outputs of our own that nobody sees in the
//! volume settings, and a thread that links to them what each program plays, Discord to one and everything else to the
//! other. What is linked stays linked to where it was already going: nothing of the person's sound changes.


use std::{
    collections::{HashMap, HashSet},
    io::Write as _,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

use serde_json::Value;

pub const PC: &str = "pc";
pub const VOICE: &str = "voice";

fn node_name(track: &str) -> String {
    format!("talis-replay-{track}")
}

/// The start of a pipeline for one of the two: what reaches its silent output.
pub fn source(track: &str) -> String {
    format!(
        "pipewiresrc target-object={} do-timestamp=true stream-properties=\"props,stream.capture.sink=(boolean)true\" ! audio/x-raw,rate=48000,channels=2",
        node_name(track)
    )
}

/// One of the silent outputs. It lasts as long as the program that asked for it: ours, ended when dropped.
fn output(track: &str) -> Option<Child> {
    let mut child = Command::new("pw-cli").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    writeln!(
        child.stdin.as_mut()?,
        "create-node adapter {{ factory.name=support.null-audio-sink node.name={} media.class=Audio/Sink/Internal audio.position=[FL FR] object.linger=false }}",
        node_name(track)
    )
    .ok()?;
    Some(child)
}

/// Which programs are Discord. The variable is for trying it with another.
fn is_voice(props: &Value) -> bool {
    let wanted = std::env::var("TALIS_VOICE_APP").ok();
    let names: &[&str] = match &wanted {
        Some(name) => &[name.as_str()],
        None => &["discord", "vesktop"],
    };
    ["application.process.binary", "application.name", "node.name"]
        .iter()
        .filter_map(|key| props[*key].as_str())
        .any(|value| names.iter().any(|name| value.to_lowercase().contains(&name.to_lowercase())))
}

#[derive(Debug, PartialEq)]
struct Change {
    link: bool,
    from: u64,
    to: u64,
}

/// What has to be linked and unlinked, from what `pw-dump` says there is.
fn changes(dump: &Value) -> Vec<Change> {
    let objects = dump.as_array().map(Vec::as_slice).unwrap_or_default();
    let of = |kind: &'static str| objects.iter().filter(move |o| o["type"].as_str().is_some_and(|t| t.ends_with(kind)));
    let number = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok());
    let nodes: HashMap<u64, &Value> = of(":Node").filter_map(|o| Some((o["id"].as_u64()?, &o["info"]["props"]))).collect();
    let links: Vec<(u64, u64, u64, u64)> = of(":Link")
        .filter_map(|o| {
            let i = &o["info"];
            Some((number(&i["output-node-id"])?, number(&i["output-port-id"])?, number(&i["input-node-id"])?, number(&i["input-port-id"])?))
        })
        .collect();
    // Heard by the person: linked to a real device. A program that plays into an effect is not; the effect's output is.
    let device = |id: u64| nodes.get(&id).is_some_and(|p| p["media.class"] == "Audio/Sink" && !p["device.id"].is_null());
    let heard: HashSet<u64> = links.iter().filter(|l| device(l.2)).map(|l| l.0).collect();
    // (node, channel, port)
    let ports = |direction: &str| {
        of(":Port")
            .filter(|o| o["info"]["direction"] == direction && o["info"]["props"]["port.monitor"].as_str() != Some("true") && o["info"]["props"]["port.monitor"] != true)
            .filter_map(|o| Some((number(&o["info"]["props"]["node.id"])?, o["info"]["props"]["audio.channel"].as_str().unwrap_or("MONO").to_owned(), o["id"].as_u64()?)))
            .collect::<Vec<_>>()
    };
    let (outputs, inputs) = (ports("output"), ports("input"));
    let mut wanted = HashSet::new();
    let mut ours = HashSet::new();
    for track in [PC, VOICE] {
        let Some(&capture) = nodes.iter().find(|(_, p)| p["node.name"] == node_name(track).as_str()).map(|(id, _)| id) else { continue };
        ours.insert(capture);
        for (node, channel, port) in &outputs {
            let props = nodes.get(node).copied().unwrap_or(&Value::Null);
            if props["media.class"] != "Stream/Output/Audio" || !heard.contains(node) || is_voice(props) != (track == VOICE) {
                continue;
            }
            for (_, side, input) in inputs.iter().filter(|i| i.0 == capture) {
                if channel == side || channel == "MONO" {
                    wanted.insert((*port, *input));
                }
            }
        }
    }
    let there: HashSet<(u64, u64)> = links.iter().filter(|l| ours.contains(&l.2)).map(|l| (l.1, l.3)).collect();
    let mut changes: Vec<Change> = wanted.difference(&there).map(|&(from, to)| Change { link: true, from, to }).collect();
    changes.extend(there.difference(&wanted).map(|&(from, to)| Change { link: false, from, to }));
    changes
}

/// Keeps the two outputs there, and linked to what is playing, until dropped.
pub struct Linker {
    stop: Arc<AtomicBool>,
    outputs: Vec<Child>,
}

impl Linker {
    pub fn start() -> Linker {
        let outputs = [PC, VOICE].into_iter().filter_map(output).collect();
        // They have to be there before anything asks for what reaches them.
        std::thread::sleep(Duration::from_millis(300));
        let stop = Arc::new(AtomicBool::new(false));
        let ended = stop.clone();
        std::thread::spawn(move || {
            while !ended.load(Relaxed) {
                let dump = Command::new("pw-dump").output().ok().and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok());
                for change in dump.as_ref().map(changes).unwrap_or_default() {
                    let mut command = Command::new("pw-link");
                    if !change.link {
                        command.arg("-d");
                    }
                    let _ = command.args([change.from.to_string(), change.to.to_string()]).output();
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        Linker { stop, outputs }
    }
}

impl Drop for Linker {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        for child in &mut self.outputs {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn discord_goes_to_one_track_and_what_is_heard_to_the_other() {
        let node = |id, props| json!({"id": id, "type": "PipeWire:Interface:Node", "info": {"props": props}});
        let port = |id, node, direction: &str| json!({"id": id, "type": "PipeWire:Interface:Port", "info": {"direction": direction, "props": {"node.id": node, "audio.channel": "FL"}}});
        let link = |from_node, from, to_node, to| json!({"type": "PipeWire:Interface:Link", "info": {"output-node-id": from_node, "output-port-id": from, "input-node-id": to_node, "input-port-id": to}});
        let dump = json!([
            node(1, json!({"media.class": "Audio/Sink", "device.id": 9, "node.name": "speakers"})),
            node(2, json!({"media.class": "Stream/Output/Audio", "application.process.binary": "Discord"})),
            node(3, json!({"media.class": "Stream/Output/Audio", "application.name": "game"})),
            // Plays into an effect, not into a device.
            node(4, json!({"media.class": "Stream/Output/Audio", "application.name": "music"})),
            node(5, json!({"node.name": "talis-replay-pc"})),
            node(6, json!({"node.name": "talis-replay-voice"})),
            port(10, 1, "input"), port(20, 2, "output"), port(30, 3, "output"), port(40, 4, "output"), port(50, 5, "input"), port(60, 6, "input"),
            link(2, 20, 1, 10), link(3, 30, 1, 10),
        ]);
        let mut made: Vec<(u64, u64)> = changes(&dump).iter().filter(|c| c.link).map(|c| (c.from, c.to)).collect();
        made.sort_unstable();
        assert_eq!(made, [(20, 60), (30, 50)]);
    }
}
