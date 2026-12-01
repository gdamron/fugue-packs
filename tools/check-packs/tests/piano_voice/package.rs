//! The package and its interface, and the starter that plays it.

use std::fs;

use serde_json::Value;

use super::rig::*;

const VERSION: &str = "2026.12.0";

fn json(path: std::path::PathBuf) -> Value {
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn names(list: &Value) -> Vec<&str> {
    let mut names: Vec<&str> = list
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item["name"].as_str().expect("named"))
        .collect();
    names.dedup();
    names
}

/// The voice keeps the bundled voices' ports and exposes only brightness,
/// release and level, each with a range (the loader checks that it lies
/// inside the inner control's own).
#[test]
fn the_voice_shares_the_bundled_interface() {
    let voice = json(pack_dir(PIANO).join("voice.json"));
    assert_eq!(names(&voice["inputs"]), ["frequency", "gate", "pedal"]);
    assert_eq!(names(&voice["outputs"]), ["audio"]);
    assert_eq!(
        names(&voice["controls"]),
        ["brightness", "release", "level"]
    );

    let manifest = json(pack_dir(PIANO).join("fugue.pkg.json"));
    assert_eq!(manifest["version"], VERSION);

    for control in voice["controls"].as_array().unwrap() {
        let range = &control["range"];
        let (min, max) = (range["min"].as_f64(), range["max"].as_f64());
        let (Some(min), Some(max)) = (min, max) else {
            panic!("{} has a range", control["name"]);
        };
        assert!(min < max, "{} range {min}..{max}", control["name"]);
    }
}

/// The Bach starter names the new piano version in its manifest and its
/// document, and raises its own version.
#[test]
fn the_bach_starter_plays_the_new_piano() {
    let dir = pack_dir("fugue.starter.bwv772");
    let manifest = json(dir.join("fugue.pkg.json"));
    assert_eq!(manifest["deps"][0], format!("{PIANO}@={VERSION}"));
    assert_ne!(manifest["version"], "2026.11.0");
    let invention = json(dir.join("invention.json"));
    let piano = &invention["developments"][0]["ref"];
    assert_eq!(piano["package"], PIANO);
    assert_eq!(piano["version"], VERSION);
}

/// The starter's mix, played on this voice, keeps 6 dB of headroom over
/// its first 45 seconds.
#[test]
fn the_bach_starter_mix_keeps_headroom() {
    let dir = pack_dir("fugue.starter.bwv772");
    let mut doc = json(dir.join("invention.json"));
    doc["developments"][0] = serde_json::json!({ "name": "piano", "path": voice_path() });
    let score = &mut doc["assets"]["score"]["path"];
    *score = dir.join(score.as_str().unwrap()).to_string_lossy().into();
    for module in doc["modules"].as_array_mut().unwrap() {
        if module["type"] == "dac" {
            module["config"]["soft_clip"] = false.into();
        }
    }
    let x = render(&doc, 45.0);
    let p = db(peak(&x));
    assert!(p < -6.0, "the starter peaks {p:.1} dBFS");
}
