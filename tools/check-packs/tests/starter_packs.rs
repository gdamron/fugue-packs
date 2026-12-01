//! Every `fugue.starter.*` pack is a piece a person can ask for and play at
//! once: its invention loads in the pinned core with its instruments taken
//! from this repository's packs, and it sounds, with headroom. Every starter
//! but the Bach arrangement names three controls to show in its description:
//! ones the piece has, on modules it gives plain names.

use std::fs;
use std::path::{Path, PathBuf};

use fugue::pkg::content::ContentRoots;
use fugue::pkg::parse_path;
use fugue::{Invention, RenderEngine};
use tempfile::TempDir;

const SR: u32 = 48_000;
/// How long each starter is rendered for.
const SECONDS: usize = 90;
/// What a description opens its list of controls with: `module.key (what
/// it does)`, comma-separated.
const CONTROLS: &str = "Controls to show: ";
/// A piece's own one-line description is read on screen beside its title.
const MAX_DESCRIPTION: usize = 140;
/// The Bach arrangement, the one starter whose description names no controls.
const BACH: &str = "fugue.starter.bwv772";

fn packs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

/// The starter packs, by directory.
fn starters() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(packs())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("fugue.starter.")
        })
        .collect();
    found.sort();
    found
}

/// The invention at `entry` loaded as a host with this repository's packs
/// installed loads it: seeded, and with each development it takes by
/// reference read from that exact pack version. Or why it does not load.
fn load(entry: &Path) -> Result<RenderEngine, String> {
    let mut invention =
        Invention::from_file(&entry.to_string_lossy()).map_err(|e| e.to_string())?;
    let workspace = TempDir::new().unwrap();
    let roots = ContentRoots {
        packages: packs(),
        workspace: workspace.path().into(),
    };
    for development in &mut invention.developments {
        if let Some(reference) = development.reference.take() {
            let definition = roots
                .load_development(&reference)
                .map_err(|e| e.to_string())?;
            development.definition = Some(Box::new(definition));
        }
    }
    let mut engine = RenderEngine::new(SR);
    engine.set_seed(Some(1));
    engine
        .load_invention(invention)
        .map_err(|e| e.to_string())?;
    match engine.load_warnings() {
        warnings if warnings.is_empty() => Ok(engine),
        warnings => Err(format!("loads with {warnings:?}")),
    }
}

fn entry(pack: &Path) -> PathBuf {
    let manifest = parse_path(pack.join("fugue.pkg.json")).unwrap();
    pack.join(manifest.entry.path())
}

#[test]
fn every_starter_loads_and_plays_with_headroom() {
    let starters = starters();
    assert!(starters.len() > 1, "found only {starters:?}");
    // Side by side, since a slow sweep or an echo takes the whole render to
    // show itself. A piece that fails panics its thread, and so the test.
    std::thread::scope(|scope| {
        for pack in &starters {
            scope.spawn(move || plays_with_headroom(pack));
        }
    });
}

fn plays_with_headroom(pack: &Path) {
    let name = pack.file_name().unwrap().to_string_lossy().into_owned();
    let mut engine = load(&entry(pack)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut second = vec![0.0f32; 2 * SR as usize];
    let mut peak = 0.0f32;
    for at in 0..SECONDS {
        engine.render_interleaved(&mut second).expect("renders");
        assert!(second.iter().all(|s| s.is_finite()), "{name}: not finite");
        peak = second.iter().fold(peak, |peak, s| peak.max(s.abs()));
        for side in 0..2 {
            let power: f32 = second.iter().skip(side).step_by(2).map(|s| s * s).sum();
            let rms = (power / SR as f32).sqrt();
            assert!(
                at < 5 || rms > 0.003,
                "{name}: side {side} is silent in second {at}"
            );
        }
    }
    // From -12 dBFS up to under the ceiling a safety limiter holds, so
    // leaning on one fails.
    assert!((0.25..0.6).contains(&peak), "{name} peaks at {peak}");
}

#[test]
fn a_starter_that_does_not_load_is_refused_by_name() {
    let pack = packs().join("fugue.starter.rainy-window");
    let broken = TempDir::new().unwrap();
    // A port the bell does not have, then a vibraphone version no pack is.
    for (from, to, names) in [
        ("\"to_port\": \"gate\"", "\"to_port\": \"gait\"", "gait"),
        (
            "\"fugue.instruments.vibraphone\", \"version\": \"2026.11.0\"",
            "\"fugue.instruments.vibraphone\", \"version\": \"2026.10.1\"",
            "fugue.instruments.vibraphone",
        ),
    ] {
        let text = fs::read_to_string(entry(&pack)).unwrap();
        assert!(text.contains(from));
        let path = broken.path().join("invention.json");
        fs::write(&path, text.replace(from, to)).unwrap();
        let refusal = load(&path).err().expect("a broken starter does not load");
        assert!(refusal.contains(names), "{refusal}");
    }
}

#[test]
fn the_controls_a_description_names_are_plainly_named_in_the_piece() {
    for pack in starters() {
        let manifest = parse_path(pack.join("fugue.pkg.json")).unwrap();
        let summary = manifest.description.unwrap_or_default();
        let Some((_, list)) = summary.split_once(CONTROLS) else {
            assert_eq!(manifest.id, BACH, "names no controls to show");
            continue;
        };
        let text = fs::read_to_string(entry(&pack)).unwrap();
        let document: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(document["title"].is_string(), "{}: no title", manifest.id);
        let description = document["description"].as_str().unwrap_or_default();
        let length = description.chars().count();
        assert!(
            (1..=MAX_DESCRIPTION).contains(&length),
            "{}: {length} characters",
            manifest.id
        );
        let engine = load(&entry(&pack)).unwrap();
        let controls: Vec<&str> = list
            .split("), ")
            .filter_map(|c| c.split(" (").next())
            .collect();
        assert_eq!(controls.len(), 3, "{}: names {controls:?}", manifest.id);
        for control in controls {
            let (module, key) = control.split_once('.').expect("module.key");
            assert!(
                engine.get_control(module, key).is_ok(),
                "{}: no {control}",
                manifest.id
            );
            let named = document["modules"].as_array().unwrap().iter().any(|m| {
                m["id"] == module && m["name"].as_str().is_some_and(|n| !n.trim().is_empty())
            });
            assert!(named, "{}: {module} has no name", manifest.id);
        }
    }
}
