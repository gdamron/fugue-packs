//! Amara's Box, the starter piece in `fugue.starter.amaras-box`: it loads,
//! and it plays as its document says. The notes are read through the
//! engine's note preview, the sound from offline renders.

use std::sync::OnceLock;

use fugue::{NotePreview, RenderEngine};
use serde_json::{json, Value};

mod arpeggio;
mod controls;
mod fades;
mod levels;
mod pads;
mod parts;

const RATE: u32 = 48_000;
/// One beat, in seconds: the piece's 1220 ms.
const BEAT: f64 = 1.22;
/// The bars one preview request can reach at this tempo: 300 seconds of
/// audio counted to one bar past the range, four beats a bar.
const BARS: u64 = 60;

/// The piece's document.
fn document() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs/fugue.starter.amaras-box/invention.json");
    let text = std::fs::read_to_string(&path).expect("the piece's document");
    serde_json::from_str(&text).expect("JSON")
}

/// The module `id` of `doc`'s top level, or of its development `development`.
fn module<'a>(doc: &'a Value, development: Option<&str>, id: &str) -> &'a Value {
    let modules = match development {
        None => &doc["modules"],
        Some(name) => {
            let developments = doc["developments"].as_array().expect("developments");
            let found = developments.iter().find(|d| d["name"] == name);
            &found.expect("the development")["definition"]["modules"]
        }
    };
    let modules = modules.as_array().expect("modules");
    modules
        .iter()
        .find(|m| m["id"] == id)
        .unwrap_or_else(|| panic!("no module {id}"))
}

/// The top-level module `id` of `doc`, to change.
fn module_mut<'a>(doc: &'a mut Value, id: &str) -> &'a mut Value {
    let modules = doc["modules"].as_array_mut().expect("modules");
    modules
        .iter_mut()
        .find(|m| m["id"] == id)
        .unwrap_or_else(|| panic!("no module {id}"))
}

/// The mixer playing only `channels` of the piece.
fn solo(doc: &mut Value, channels: &[usize]) {
    let levels = module_mut(doc, "mix")["config"]["levels"]
        .as_array_mut()
        .expect("levels");
    for (i, level) in levels.iter_mut().enumerate() {
        if !channels.contains(&i) {
            *level = 0.0.into();
        }
    }
}

/// The piece without its reverb: the mix straight to the output, so a
/// render measures what the parts play, with no reverb tail over a fade.
fn without_reverb(doc: &mut Value) {
    let modules = doc["modules"].as_array_mut().expect("modules");
    modules.retain(|m| m["id"] != "reverb");
    let shown = doc["shown_controls"].as_array_mut().expect("controls");
    shown.retain(|entry| entry["module"] != "reverb");
    let connections = doc["connections"].as_array_mut().expect("connections");
    connections.retain(|c| c["to"] != "reverb");
    for connection in connections.iter_mut() {
        if connection["from"] == "reverb" {
            connection["from"] = "mix".into();
        }
    }
}

/// Whether `doc` (a piece or a development's definition) connects
/// `from`'s `from_port` to `to`'s `to_port`.
fn connects(doc: &Value, from: (&str, &str), to: (&str, &str)) -> bool {
    let wanted = json!({ "from": from.0, "from_port": from.1, "to": to.0, "to_port": to.1 });
    doc["connections"]
        .as_array()
        .expect("connections")
        .contains(&wanted)
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"))
}

/// `seconds` of `doc` played under `seed`, as left-channel samples and
/// the peak over both channels; panics on a sample that is not finite.
fn render(doc: &Value, seed: u64, seconds: f64) -> (Vec<f32>, f32) {
    let mut engine = RenderEngine::new(RATE);
    engine.set_seed(Some(seed));
    engine.load_json(&doc.to_string()).expect("the piece loads");
    let mut left = Vec::new();
    let mut peak = 0.0f32;
    let mut block = vec![0.0f32; 2 * 4_800];
    let blocks = (seconds * f64::from(RATE) / 4_800.0).ceil() as usize;
    for _ in 0..blocks {
        engine.render_interleaved(&mut block).expect("renders");
        for frame in block.chunks(2) {
            assert!(
                frame.iter().all(|s| s.is_finite()),
                "a sample is not finite"
            );
            peak = frame.iter().fold(peak, |m, s| m.max(s.abs()));
            left.push(frame[0]);
        }
    }
    (left, peak)
}

/// A note the preview lists.
#[derive(Debug, Clone, PartialEq)]
struct Note {
    module_id: String,
    voice: String,
    pitch: u8,
    start_seconds: f64,
}

/// Every note the engine's note preview lists for the piece's first
/// [`BARS`] bars under `seed`, of `module_id` alone when one is named. It
/// asks for twelve bars at a time, page by page, as each request runs the
/// piece from its start to one bar past its range.
fn preview(doc: &Value, module_id: Option<&str>, seed: u64) -> Vec<Note> {
    let text = doc.to_string();
    let mut notes = Vec::new();
    for start_bar in (0..BARS).step_by(12) {
        let mut cursor: Option<String> = None;
        loop {
            let mut request = json!({ "start_bar": start_bar, "bars": 12, "seed": seed });
            if let Some(id) = module_id {
                request["module_id"] = id.into();
            }
            if let Some(cursor) = &cursor {
                request["cursor"] = cursor.as_str().into();
            }
            let answer = NotePreview::run(&text, &request.to_string(), RATE).expect("preview");
            let answer: Value = serde_json::from_str(&answer).expect("answer JSON");
            assert_eq!(
                answer["limit_reached"], false,
                "the preview ran out of time"
            );
            for note in answer["notes"].as_array().expect("notes") {
                notes.push(Note {
                    module_id: note["module_id"].as_str().expect("module").to_string(),
                    voice: note["voice"].as_str().expect("voice").to_string(),
                    pitch: note["pitch"].as_u64().expect("pitch") as u8,
                    start_seconds: number(&note["start_seconds"]),
                });
            }
            match answer["cursor"].as_str() {
                Some(next) => cursor = Some(next.to_string()),
                None => break,
            }
        }
    }
    notes
}

/// Every note of the whole piece under seed 1, previewed once for the
/// tests that read it.
fn all_notes() -> &'static [Note] {
    static NOTES: OnceLock<Vec<Note>> = OnceLock::new();
    NOTES.get_or_init(|| preview(&document(), None, 1))
}

/// `notes` of module `id`.
fn of<'a>(notes: &'a [Note], id: &str) -> Vec<&'a Note> {
    notes.iter().filter(|n| n.module_id == id).collect()
}
