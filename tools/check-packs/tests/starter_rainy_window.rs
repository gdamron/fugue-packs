//! Rainy Window, the starter piece in `fugue.starter.rainy-window`: its
//! strings keep the harmony's rules, and it renders cleanly with the
//! instrument and effect packs in this repository.

use std::path::{Path, PathBuf};

use fugue::RenderEngine;
use serde_json::{json, Value};

const RATE: u32 = 48_000;
/// Chords in one round of the harmony.
const CHORDS: usize = 8;
/// The parts that play every chord.
const ALWAYS: [&str; 5] = [
    "basses",
    "cellos",
    "violas",
    "second_violins",
    "first_violins",
];
/// The parts that sit some chords out.
const SOMETIMES: [&str; 3] = ["inner_violins", "high_violins", "leaning_violin"];

fn packs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

fn document() -> Value {
    let path = packs().join("fugue.starter.rainy-window/invention.json");
    let text = std::fs::read_to_string(&path).expect("the piece's document");
    serde_json::from_str(&text).expect("JSON")
}

/// The configuration of the module that writes `part`'s notes.
fn part<'a>(doc: &'a Value, part: &str) -> &'a Value {
    let id = format!("{part}_notes");
    let modules = doc["modules"].as_array().expect("modules");
    let found = modules.iter().find(|m| m["id"] == id.as_str());
    &found.unwrap_or_else(|| panic!("no module {id}"))["config"]
}

/// The notes `name` plays in the two halves of each chord of its `version`
/// line: a new one in each half, or one held through both.
fn chords(doc: &Value, name: &str, version: &str) -> Vec<[i64; 2]> {
    let line = part(doc, name)[version].as_str().expect("a line of notes");
    let steps: Vec<Value> = serde_json::from_str(line).expect("a pattern");
    assert_eq!(steps.len(), 2 * CHORDS, "{name}'s {version}");
    steps
        .chunks(2)
        .map(|chord| {
            let note = |step: &Value| {
                step.as_i64()
                    .unwrap_or_else(|| panic!("{name}'s {version}: {step} is not a note"))
            };
            let first = note(&chord[0]);
            match chord[1] == json!({"held": true}) {
                true => [first, first],
                false => [first, note(&chord[1])],
            }
        })
        .collect()
}

#[test]
fn every_string_part_follows_the_same_choice() {
    let doc = document();
    let wires = doc["connections"].as_array().expect("connections");
    for name in ALWAYS.iter().chain(&SOMETIMES) {
        let id = format!("{name}_notes");
        let sources: Vec<_> = wires
            .iter()
            .filter(|wire| wire["to"] == id.as_str() && wire["to_port"] == "choice")
            .map(|wire| (wire["from"].as_str(), wire["from_port"].as_str()))
            .collect();
        assert_eq!(sources, [(Some("harmony"), Some("value_3"))], "{name}");
    }
}

#[test]
fn every_chord_is_full_and_has_no_minor_ninth_on_top() {
    let doc = document();
    for name in ALWAYS {
        assert_eq!(part(&doc, name)["sits_out"], 0, "{name} plays every chord");
    }
    for version in ["settled_notes", "leaning_notes"] {
        let always = ALWAYS.map(|name| chords(&doc, name, version));
        let sometimes = SOMETIMES.map(|name| chords(&doc, name, version));
        for (chord, half) in (0..CHORDS).flat_map(|chord| [(chord, 0), (chord, 1)]) {
            let sounding = |line: &Vec<[i64; 2]>| line[chord][half];
            let mut core = always.each_ref().map(sounding).to_vec();
            core.sort_unstable();
            core.dedup();
            let place = format!("{version}, chord {}", chord + 1);
            assert_eq!(core.len(), 5, "{place}: {core:?}");

            // An added part may rest, so any note over the core can be on top.
            let highest = core[4];
            let mut notes = core;
            notes.extend(sometimes.each_ref().map(sounding));
            for top in notes.iter().filter(|note| **note >= highest) {
                for low in notes.iter().filter(|low| *low < top) {
                    assert_ne!((top - low) % 12, 1, "{place}: {top} over {low}");
                }
            }
            assert!(
                notes.iter().all(|note| note % 12 != 3),
                "{place}: a D sharp"
            );
        }
    }
}

/// `seconds` of the piece under `seed`, both channels interleaved.
fn render(seed: u64, seconds: usize) -> Vec<f32> {
    let mut engine = RenderEngine::new(RATE);
    engine.set_seed(Some(seed));
    engine
        .load_json(&document().to_string())
        .expect("the piece loads");
    let mut samples = vec![0.0f32; 2 * RATE as usize * seconds];
    for block in samples.chunks_mut(9_600) {
        engine.render_interleaved(block).expect("renders");
    }
    samples
}

#[test]
fn it_renders_cleanly_and_varies_by_seed() {
    // The packs the piece uses come from here, not from the ones installed.
    std::env::set_var("FUGUE_PACKS_DIR", packs());
    let first = render(1, 120);
    assert!(first.iter().all(|s| s.is_finite()));
    let peak = first.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    assert!((0.1..0.891).contains(&peak), "the peak is {peak}");

    let start = &first[..2 * RATE as usize * 20];
    assert!(render(1, 20) == start, "seed 1 plays the same again");
    assert!(render(2, 20) != start, "seed 2 plays something else");
}
