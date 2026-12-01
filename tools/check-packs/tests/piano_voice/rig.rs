//! Pieces around the piano voice, rendered through fugue's `RenderEngine`.

use std::path::PathBuf;

use fugue::RenderEngine;
use serde_json::{json, Value};

pub const SR: u32 = 48_000;
pub const PIANO: &str = "fugue.instruments.piano";

pub fn pack_dir(id: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(id)
}

/// The voice's development file, as an absolute path.
pub fn voice_path() -> String {
    let path = pack_dir(PIANO).join("voice.json");
    let path = path
        .canonicalize()
        .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    path.to_string_lossy().into_owned()
}

fn conn(from: &str, from_port: &str, to: &str, to_port: &str) -> Value {
    json!({ "from": from, "from_port": from_port, "to": to, "to_port": to_port })
}

fn piece(mut modules: Vec<Value>, mut connections: Vec<Value>) -> Value {
    modules.push(json!({ "id": "piano", "type": "piano" }));
    modules.push(json!({ "id": "dac", "type": "dac", "config": { "soft_clip": false } }));
    connections.push(conn("piano", "audio", "dac", "audio"));
    json!({
        "version": "1.0.0",
        "developments": [{ "name": "piano", "path": voice_path() }],
        "modules": modules,
        "connections": connections
    })
}

/// One note at MIDI `note`, the key down from 0 for `hold` seconds; with
/// `pedal`, the pedal down from 0 for that many seconds.
pub fn note(note: u8, hold: f64, pedal: Option<f64>) -> Value {
    let period = 30.0;
    let clock = |id: &str, length: f64| {
        json!({ "id": id, "type": "clock",
                "config": { "bpm": 60.0 / period, "gate_length": length / period } })
    };
    let mut modules = vec![
        clock("key", hold),
        json!({ "id": "pitch", "type": "step_sequencer",
                "config": { "root_note": note, "step_count": 1, "pattern": [{ "note": 0 }] } }),
    ];
    let mut connections = vec![
        conn("key", "beat", "pitch", "clock"),
        conn("pitch", "frequency", "piano", "frequency"),
        conn("key", "beat", "piano", "gate"),
    ];
    if let Some(pedal) = pedal {
        modules.push(clock("foot", pedal));
        connections.push(conn("foot", "beat", "piano", "pedal"));
    }
    piece(modules, connections)
}

/// Sixteenth notes at 96 bpm from C4 (semitone offsets; `None` rests),
/// each held for `gate` of its step, after one silent step.
pub fn run(notes: &[Option<i32>], gate: f64) -> Value {
    let mut pattern = vec![json!({ "note": null })];
    pattern.extend(
        notes
            .iter()
            .map(|n| json!({ "note": n, "gate_length": gate })),
    );
    let modules = vec![
        json!({ "id": "clock", "type": "clock", "config": { "bpm": 96.0 } }),
        json!({ "id": "notes", "type": "step_sequencer",
                "config": { "root_note": 60, "step_count": pattern.len(),
                            "pattern": pattern, "mode": "one_shot" } }),
    ];
    let connections = vec![
        conn("clock", "beat_x4", "notes", "clock"),
        conn("notes", "frequency", "piano", "frequency"),
        conn("notes", "gate", "piano", "gate"),
    ];
    piece(modules, connections)
}

/// One sixteenth at 96 bpm, in samples.
pub const STEP: usize = SR as usize * 60 / 96 / 4;

/// Renders `seconds` of `doc` and returns the left output.
pub fn render(doc: &Value, seconds: f64) -> Vec<f32> {
    let mut engine = RenderEngine::new(SR);
    engine
        .load_json(&doc.to_string())
        .unwrap_or_else(|err| panic!("the piece loads: {err}"));
    let frames = (seconds * f64::from(SR)) as usize;
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(1024) {
        engine.render_interleaved(chunk).expect("renders");
    }
    out.iter().step_by(2).copied().collect()
}

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}

pub fn peak(x: &[f32]) -> f64 {
    f64::from(x.iter().fold(0.0f32, |m, v| m.max(v.abs())))
}

pub fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

/// RMS of the 20 ms around `seconds`.
pub fn level_at(x: &[f32], seconds: f64) -> f64 {
    let at = (seconds * f64::from(SR)) as usize;
    rms(&x[at - 480..at + 480])
}

/// Largest one-sample change.
pub fn max_step(x: &[f32]) -> f64 {
    f64::from(
        x.iter()
            .zip(&x[1..])
            .fold(0.0f32, |m, (a, b)| m.max((b - a).abs())),
    )
}
