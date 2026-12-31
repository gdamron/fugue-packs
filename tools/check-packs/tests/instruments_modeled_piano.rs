//! The modeled piano, `fugue.instruments.modeled-piano`: an instrument made of
//! core's struck strings, with no oscillator voice and no recordings. It keeps
//! the interface pieces wire (`frequency`, `gate`, `pedal` in, `audio` out),
//! takes `velocity`, lists its gestures with ranges and descriptions, and
//! the Bach starter's score plays on it to the end. Notes are played through
//! the pinned core's offline renderer.

use std::path::PathBuf;

use fugue::{ControlKind, RenderEngine};
use serde_json::{json, Value};

const SR: u32 = 48_000;
const PIANO: &str = "fugue.instruments.modeled-piano";
const STARTER: &str = "fugue.starter.bwv772";
/// The test pieces' grid: 150 bpm, eight steps a beat, 50 ms a step.
const STEP: f64 = 0.05;

fn pack(id: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(id);
    (path.canonicalize()).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn read(path: PathBuf) -> Value {
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    serde_json::from_str(&text).expect("JSON")
}

fn voice_path() -> String {
    pack(PIANO)
        .join("voice.json")
        .to_string_lossy()
        .into_owned()
}

/// Every module type in `doc` and in the developments it defines.
fn types(doc: &Value, found: &mut Vec<String>) {
    for module in doc["modules"].as_array().expect("modules") {
        found.push(module["type"].as_str().expect("type").to_string());
    }
    for development in doc["developments"].as_array().into_iter().flatten() {
        types(&development["definition"], found);
    }
}

#[test]
fn the_piano_is_struck_strings_and_core_modules_with_no_recordings() {
    let voice = read(pack(PIANO).join("voice.json"));
    let defined: Vec<&str> = (voice["developments"].as_array().expect("developments"))
        .iter()
        .map(|d| d["name"].as_str().expect("name"))
        .collect();
    let mut found = Vec::new();
    types(&voice, &mut found);
    assert!(found.iter().any(|t| t == "struck_string"), "{found:?}");
    let core = [
        "struck_string",
        "sustain",
        "curve",
        "vca",
        "gain",
        "filter",
        "mixer",
    ];
    for t in &found {
        assert!(
            core.contains(&t.as_str()) || defined.contains(&t.as_str()),
            "the piano uses {t}"
        );
    }
    let mut files: Vec<String> = (std::fs::read_dir(pack(PIANO)).expect("pack dir"))
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files, ["LICENSE", "fugue.pkg.json", "voice.json"]);
}

#[test]
fn the_piano_keeps_its_interface_and_lists_its_gestures() {
    let voice = read(pack(PIANO).join("voice.json"));
    let names = |key: &str| -> Vec<String> {
        let mut names: Vec<String> = (voice[key].as_array().expect(key))
            .iter()
            .map(|e| e["name"].as_str().expect("name").to_string())
            .collect();
        names.dedup();
        names
    };
    let inputs = ["frequency", "gate", "velocity", "pedal", "note_off"];
    assert_eq!(names("inputs"), inputs);
    assert_eq!(names("outputs"), ["audio"]);

    let engine = engine(&piece(&[], 10, json!({}), false));
    let controls = engine
        .list_controls(Some("piano"))
        .expect("lists")
        .remove(0)
        .1;
    for key in ["hardness", "detune", "decay", "brightness", "mute"] {
        let meta = (controls.iter().find(|c| c.key == key)).unwrap_or_else(|| panic!("no {key}"));
        let ControlKind::Number { min, max, .. } = meta.kind else {
            panic!("{key} is not a number");
        };
        assert!(min < max, "{key}: {min} to {max}");
        assert!(meta.description.len() > 20, "{key}: {}", meta.description);
    }
}

/// One piano, `piano`, playing `notes` (start step, end step, key,
/// velocity) on one line, with the pedal held over `pedal` steps if any.
fn piece(notes: &[(usize, usize, i32, f64)], steps: usize, config: Value, pedal: bool) -> Value {
    let mut cells = vec![Value::Null; steps];
    for &(on, off, key, velocity) in notes {
        cells[on] = json!({ "note": key - 60, "velocity": velocity });
        for cell in &mut cells[on + 1..off] {
            *cell = json!({ "held": true });
        }
    }
    let line = |cells: Vec<Value>| {
        json!({ "root_note": 60, "step_count": steps, "gate_length": 1.0,
                "mode": "one_shot", "cells": [cells] })
    };
    let wire = |from: &str, from_port: &str, to: &str, to_port: &str| json!({ "from": from, "from_port": from_port, "to": to, "to_port": to_port });
    let mut modules = vec![
        json!({ "id": "clock", "type": "clock", "config": { "bpm": 150.0 } }),
        json!({ "id": "keys", "type": "cell_sequencer", "config": line(cells) }),
        json!({ "id": "piano", "type": "piano", "config": config }),
        json!({ "id": "out", "type": "dac", "config": { "soft_clip": false } }),
    ];
    let mut connections = vec![
        wire("clock", "beat_x8", "keys", "clock"),
        wire("keys", "frequency", "piano", "frequency"),
        wire("keys", "gate", "piano", "gate"),
        wire("keys", "velocity", "piano", "velocity"),
        wire("piano", "audio", "out", "audio_left"),
    ];
    if pedal {
        let held = (0..steps).map(|s| {
            if s == 0 {
                json!({ "note": 0 })
            } else {
                json!({ "held": true })
            }
        });
        modules.push(
            json!({ "id": "pedal", "type": "cell_sequencer", "config": line(held.collect()) }),
        );
        connections.push(wire("clock", "beat_x8", "pedal", "clock"));
        connections.push(wire("pedal", "gate", "piano", "pedal"));
    }
    json!({
        "version": "1.0.0",
        "developments": [{ "name": "piano", "path": voice_path() }],
        "modules": modules,
        "connections": connections
    })
}

fn engine(doc: &Value) -> RenderEngine {
    let mut engine = RenderEngine::new(SR);
    (engine.load_json(&doc.to_string())).unwrap_or_else(|err| panic!("loads: {err}"));
    engine
}

/// `seconds` of `doc`'s left channel.
fn render(doc: &Value, seconds: f64) -> Vec<f32> {
    let mut engine = engine(doc);
    let mut out = vec![0.0f32; (seconds * f64::from(SR)) as usize * 2];
    engine.render_interleaved(&mut out).expect("renders");
    out.iter().step_by(2).copied().collect()
}

/// The RMS level in dB of the 50 ms around `seconds`.
fn level_at(x: &[f32], seconds: f64) -> f64 {
    let at = (seconds * f64::from(SR)) as usize;
    let window = &x[at - 1_200..at + 1_200];
    let power = window.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / window.len() as f64;
    10.0 * power.max(1e-30).log10()
}

#[test]
fn key_up_damps_and_the_pedal_holds_a_released_key() {
    // Struck at step 1, key up at 1 s.
    let released = render(&piece(&[(1, 21, 60, 0.6)], 60, json!({}), false), 2.5);
    let key_up = 21.0 * STEP;
    let fall = level_at(&released, key_up - 0.03) - level_at(&released, key_up + 0.4);
    assert!(fall >= 40.0, "falls {fall} dB in 0.4 s");

    let held = render(&piece(&[(1, 50, 60, 0.6)], 60, json!({}), false), 2.5);
    let pedaled = render(&piece(&[(1, 21, 60, 0.6)], 60, json!({}), true), 2.5);
    for tenth in 1..=10 {
        let at = key_up + 0.1 * f64::from(tenth);
        let apart = (level_at(&held, at) - level_at(&pedaled, at)).abs();
        assert!(apart <= 1.0, "{at} s: {apart} dB from the held key");
    }
}

#[test]
fn a_harder_strike_is_louder() {
    let peak = |velocity: f64| {
        let x = render(&piece(&[(1, 20, 60, velocity)], 24, json!({}), false), 0.6);
        x.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    };
    let (soft, loud) = (peak(0.2), peak(1.0));
    assert!(20.0 * (loud / soft).log10() >= 12.0, "{soft} to {loud}");
}

#[test]
fn the_bach_starter_plays_the_modeled_piano_to_the_end() {
    let mut doc = read(pack(STARTER).join("invention.json"));
    // The starter's mixer is balanced for the recorded piano. Its score is
    // played here on the modeled piano, a quieter voice, with the mixer
    // balanced as it was when the starter played this voice.
    let mixer = (doc["modules"].as_array_mut().expect("modules"))
        .iter_mut()
        .find(|m| m["type"] == "mixer")
        .expect("the starter's mixer");
    mixer["config"]["levels"] = json!([1.86, 1.11, 1.11, 1.86, 1.11]);
    mixer["config"]["master"] = json!(1.83);

    // Which of the recorded piano's dynamics each voice loads is no
    // setting of the modeled piano's.
    for module in (doc["modules"].as_array_mut().expect("modules")).iter_mut() {
        if let Some(config) = module.get_mut("config").and_then(|c| c.as_object_mut()) {
            config.remove("dynamics");
        }
    }
    // Played from the pack's files: the voice by path, the score in place.
    doc["developments"][0] = json!({ "name": "piano", "path": voice_path() });
    let score = pack(STARTER).join(doc["assets"]["score"]["path"].as_str().expect("score"));
    doc["assets"]["score"]["path"] = json!(score.to_string_lossy());
    // 704 steps at eight a beat and 90 bpm: 58.7 s.
    let mut engine = engine(&doc);
    let mut out = vec![0.0f32; (59.0 * f64::from(SR)) as usize * 2];
    engine.render_interleaved(&mut out).expect("renders");
    // What the voices put out, before the device silences or clamps it.
    let levels = engine.take_levels().expect("levels");
    assert_eq!(levels.non_finite_samples, 0, "{levels:?}");
    assert_eq!(levels.left_overs + levels.right_overs, 0, "{levels:?}");
    let under = 10f32.powf(-1.0 / 20.0);
    assert!(
        levels.left_peak.max(levels.right_peak) < under,
        "{levels:?}"
    );
    let x: Vec<f32> = out.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    for second in 1..58 {
        let level = level_at(&x, f64::from(second));
        assert!(level > -60.0, "{second} s: {level} dB");
    }
    // The closing chord, struck at step 672 (56 s), sounds.
    let chord = level_at(&x, 672.0 / 12.0 + 0.1) - level_at(&x, 672.0 / 12.0 - 0.05);
    assert!(chord > 3.0, "the closing chord adds {chord} dB");
}
