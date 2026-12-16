//! The piano plays the recordings of `fugue.samples.salamander-grand`, a
//! hash-pinned pack whose audio is published with its package and never
//! committed here. These tests stand generated tones in for the recordings,
//! in a copy of the repository's packs that `FUGUE_PACKS_DIR` points at:
//! each file a sine at its zone's root note, so what they measure is the
//! instrument (its map, pitch, release and pedal), not the recordings.

use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use fugue::pkg::content::ContentRoots;
use fugue::{Invention, RenderEngine};
use serde_json::{json, Value};
use tempfile::TempDir;

const SR: u32 = 48_000;
const PIANO: &str = "fugue.instruments.piano";
const SAMPLES: &str = "fugue.samples.salamander-grand";
/// The stand-in recordings' rate, the set's own.
const TONE_RATE: u32 = 44_100;

fn repository_packs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn zones() -> Vec<Value> {
    let voice = read(&repository_packs().join(PIANO).join("voice.json"));
    let modules = voice["modules"].as_array().unwrap();
    let strings = modules.iter().find(|m| m["type"] == "sample_instrument");
    strings.expect("a sampler")["config"]["zones"]
        .as_array()
        .unwrap()
        .clone()
}

/// A 16-bit stereo WAV of a sine at `hz`, decaying by `decay` per second.
fn tone(hz: f64, seconds: f64, decay: f64) -> Vec<u8> {
    let frames = (seconds * f64::from(TONE_RATE)) as u32;
    let data = frames * 4;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    wav.extend_from_slice(&TONE_RATE.to_le_bytes());
    wav.extend_from_slice(&(TONE_RATE * 4).to_le_bytes());
    wav.extend_from_slice(b"\x04\0\x10\0data");
    wav.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        let t = f64::from(n) / f64::from(TONE_RATE);
        let sample = (0.5 * (TAU * hz * t).sin() * (-decay * t).exp() * 32767.0) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

/// Copies the repository's piano, its sample pack and the Bach starter
/// into `dir`, with a stand-in tone at every file the sample pack lists.
fn stage(dir: &Path) {
    for id in [PIANO, SAMPLES, "fugue.starter.bwv772"] {
        copy(&repository_packs().join(id), &dir.join(id));
    }
    for zone in zones() {
        let path = zone["asset"].as_str().unwrap().split_once(':').unwrap().1;
        let file = dir.join(SAMPLES).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let root = zone["root_note"].as_f64().unwrap();
        // Each dynamic's stand-in fades at its own rate, which tells them apart.
        fs::write(file, tone(hz(root), 3.0, decay(path))).unwrap();
    }
}

/// The staged packs this test binary's package cache (`FUGUE_PACKS_DIR`)
/// points at. They live in Cargo's scratch folder for integration tests,
/// replaced on each run, because a static is never dropped: a temporary
/// directory held here would leave its stand-ins behind after every run.
fn packs() -> &'static Path {
    static PACKS: OnceLock<PathBuf> = OnceLock::new();
    PACKS.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("piano-samples-packs");
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        stage(&dir);
        std::env::set_var("FUGUE_PACKS_DIR", &dir);
        dir
    })
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The stand-in's decay per second for a recording: soft, medium and loud
/// (`v4`, `v10`, `v15`) fade at 1, 2 and 4.
fn decay(path: &str) -> f64 {
    match path.rsplit_once('v').unwrap().1 {
        "4.flac" => 1.0,
        "10.flac" => 2.0,
        _ => 4.0,
    }
}

fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

fn conn(from: &str, from_port: &str, to: &str, to_port: &str) -> Value {
    json!({ "from": from, "from_port": from_port, "to": to, "to_port": to_port })
}

/// One `note` struck at `velocity` (unpatched when `None`), the key held
/// `hold` seconds and, with `pedal`, the pedal held that many seconds; the
/// left output for `seconds`.
fn strike(
    note: u8,
    velocity: Option<f64>,
    hold: f64,
    pedal: Option<f64>,
    seconds: f64,
) -> Vec<f32> {
    let period = 30.0;
    let clock = |id: &str, length: f64| {
        json!({ "id": id, "type": "clock",
                "config": { "bpm": 60.0 / period, "gate_length": length / period } })
    };
    let mut modules = vec![
        clock("key", hold),
        json!({ "id": "pitch", "type": "step_sequencer", "config": { "root_note": note,
                "step_count": 1, "pattern": [{ "note": 0, "velocity": velocity.unwrap_or(1.0) }] } }),
        json!({ "id": "piano", "type": "piano" }),
        json!({ "id": "dac", "type": "dac", "config": { "soft_clip": false } }),
    ];
    let mut connections = vec![
        conn("key", "beat", "pitch", "clock"),
        conn("pitch", "frequency", "piano", "frequency"),
        conn("key", "beat", "piano", "gate"),
        conn("piano", "audio", "dac", "audio"),
    ];
    if velocity.is_some() {
        connections.push(conn("pitch", "velocity", "piano", "velocity"));
    }
    if let Some(pedal) = pedal {
        modules.push(clock("foot", pedal));
        connections.push(conn("foot", "beat", "piano", "pedal"));
    }
    let voice = packs().join(PIANO).join("voice.json");
    let doc = json!({ "version": "1.0.0", "modules": modules, "connections": connections,
        "developments": [{ "name": "piano", "path": voice.to_string_lossy() }] });
    let mut engine = RenderEngine::new(SR);
    engine.load_json(&doc.to_string()).expect("the piano loads");
    let mut out = vec![0.0f32; 2 * (seconds * f64::from(SR)) as usize];
    for chunk in out.chunks_mut(1024) {
        engine.render_interleaved(chunk).expect("renders");
    }
    out.iter().step_by(2).copied().collect()
}

/// Frequency from rising zero crossings over `signal`.
fn frequency(signal: &[f32]) -> f64 {
    let rising: Vec<f64> = (1..signal.len())
        .filter(|&i| signal[i - 1] < 0.0 && signal[i] >= 0.0)
        .map(|i| (i - 1) as f64 + f64::from(signal[i - 1] / (signal[i - 1] - signal[i])))
        .collect();
    let cycles = (rising.len() - 1) as f64;
    cycles * f64::from(SR) / (rising[rising.len() - 1] - rising[0])
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

#[test]
fn every_zone_plays_a_file_the_pinned_sample_pack_lists() {
    let pack = read(&repository_packs().join(SAMPLES).join("fugue.pkg.json"));
    let entry = read(&repository_packs().join(SAMPLES).join("samples.json"));
    let files = entry["files"].as_array().unwrap();
    let listed: Vec<&str> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
    let requirement = format!("{SAMPLES}@={}", pack["version"].as_str().unwrap());
    let manifest = read(&repository_packs().join(PIANO).join("fugue.pkg.json"));
    assert_eq!(manifest["deps"], json!([requirement]));
    let zones = zones();
    assert_eq!(zones.len(), 90, "30 notes at three dynamics");
    for zone in &zones {
        let (package, path) = zone["asset"].as_str().unwrap().split_once(':').unwrap();
        assert_eq!(package, requirement);
        assert!(listed.contains(&path), "{path} is not in the sample pack");
        let level = zone["level"].as_f64().unwrap();
        assert!((0.0..=2.0).contains(&level), "{path} level {level}");
    }
    assert_eq!(listed.len(), zones.len(), "every listed file is played");
}

#[test]
fn keys_between_samples_are_equal_tempered_from_their_sample() {
    // Each key sits under, on and over its zone's root: 62 is D#4's sample
    // played a semitone down, 69 the A4 sample itself.
    for note in [21u8, 22, 47, 60, 61, 62, 69, 70, 100, 108] {
        let out = strike(note, Some(0.8), 1.0, None, 0.6);
        let measured = frequency(&out[SR as usize / 10..SR as usize / 2]);
        let cents = 1200.0 * (measured / hz(f64::from(note))).log2();
        assert!(cents.abs() < 5.0, "key {note} is {cents:+.1} cents off");
    }
}

#[test]
fn velocity_chooses_the_dynamic_and_every_velocity_sounds() {
    // How far a strike fades from 0.1 s to 0.6 s names its recording: soft,
    // medium and loud stand-ins fade by 1, 2 and 4 per second.
    let fade = |out: &[f32]| {
        let sr = SR as usize;
        (rms(&out[sr / 10..sr / 5]) / rms(&out[3 * sr / 5..7 * sr / 10])).ln() / 0.5
    };
    for (velocity, rate) in [
        (0.1, 1.0),
        (0.3, 1.0),
        (0.4, 2.0),
        (0.6, 2.0),
        (0.7, 4.0),
        (1.0, 4.0),
    ] {
        let out = strike(60, Some(velocity), 1.0, None, 0.8);
        assert!(
            out.iter().all(|s| s.is_finite() && s.abs() < 1.0),
            "{velocity}"
        );
        assert!(
            (fade(&out) - rate).abs() < 0.3,
            "velocity {velocity} fades at {:.2}",
            fade(&out)
        );
    }
    // An unpatched velocity strikes as 1.0 does.
    let full = strike(60, Some(1.0), 1.0, None, 0.8);
    let unpatched = strike(60, None, 1.0, None, 0.8);
    assert!(
        (rms(&unpatched) / rms(&full) - 1.0).abs() < 1e-3,
        "unpatched is not full strength"
    );
}

#[test]
fn a_released_note_fades_without_a_click_and_the_pedal_holds_it() {
    let sr = SR as usize;
    let steps = |x: &[f32]| {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max)
    };
    let free = strike(57, Some(0.3), 0.5, None, 2.0);
    let sounding = steps(&free[sr / 10..sr / 2]);
    assert!(steps(&free[sr / 2..]) <= sounding, "the release clicks");
    assert!(rms(&free[3 * sr / 2..]) < 1e-4, "the note is let go");

    let held = strike(57, Some(0.3), 0.5, Some(1.5), 2.5);
    assert!(
        rms(&held[sr..5 * sr / 4]) > 1e-2,
        "the pedal holds the note"
    );
    assert!(
        steps(&held[3 * sr / 2..]) <= sounding,
        "the pedal's release clicks"
    );
    assert!(rms(&held[9 * sr / 4..]) < 1e-4, "the pedal lets it go");
}

/// C4 then E4, half a second apart, each key held a quarter second, at
/// velocity 0.3, under a pedal that lifts at `lift` seconds; the left
/// output for `seconds`.
fn two_keys_under_the_pedal(lift: f64, seconds: f64) -> Vec<f32> {
    let step = |note: i64| json!({ "note": note, "velocity": 0.3 });
    let mut pattern = vec![step(0), step(4)];
    pattern.resize(8, Value::Null);
    let modules = vec![
        json!({ "id": "key", "type": "clock", "config": { "bpm": 120.0 } }),
        json!({ "id": "pitch", "type": "step_sequencer", "config": { "root_note": 60,
                "step_count": 8, "gate_length": 0.5, "pattern": pattern } }),
        json!({ "id": "foot", "type": "clock",
                "config": { "bpm": 2.0, "gate_length": lift / 30.0 } }),
        json!({ "id": "piano", "type": "piano" }),
        json!({ "id": "dac", "type": "dac", "config": { "soft_clip": false } }),
    ];
    let connections = vec![
        conn("key", "beat", "pitch", "clock"),
        conn("pitch", "frequency", "piano", "frequency"),
        conn("pitch", "gate", "piano", "gate"),
        conn("pitch", "velocity", "piano", "velocity"),
        conn("foot", "beat", "piano", "pedal"),
        conn("piano", "audio", "dac", "audio"),
    ];
    let voice = packs().join(PIANO).join("voice.json");
    let doc = json!({ "version": "1.0.0", "modules": modules, "connections": connections,
        "developments": [{ "name": "piano", "path": voice.to_string_lossy() }] });
    let mut engine = RenderEngine::new(SR);
    engine.load_json(&doc.to_string()).expect("the piano loads");
    let mut out = vec![0.0f32; 2 * (seconds * f64::from(SR)) as usize];
    for chunk in out.chunks_mut(1024) {
        engine.render_interleaved(chunk).expect("renders");
    }
    out.iter().step_by(2).copied().collect()
}

/// The level of `hz` in `signal`, under a Hann window.
fn level_at(signal: &[f32], hz: f64) -> f64 {
    let n = signal.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in signal.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * i as f64 / n).cos();
        let phase = TAU * hz * i as f64 / f64::from(SR);
        re += f64::from(*x) * window * phase.cos();
        im -= f64::from(*x) * window * phase.sin();
    }
    (re * re + im * im).sqrt() / n
}

#[test]
fn two_keys_under_the_pedal_both_ring_and_both_release_as_it_lifts() {
    let at = |seconds: f64| (seconds * f64::from(SR)) as usize;
    let db = |x: f64| 20.0 * x.log10();
    let level =
        |x: &[f32], from: f64, note: f64| db(level_at(&x[at(from)..at(from + 0.25)], hz(note)));
    let out = two_keys_under_the_pedal(2.0, 3.0);
    let later = two_keys_under_the_pedal(2.75, 3.0);
    // Each soft stand-in fades about 8.7 dB a second; allow 1.5 dB more.
    let fade = |seconds: f64| 8.7 * seconds + 1.5;
    let c4_alone = level(&out, 0.25, 60.0);
    let e4_struck = level(&out, 0.6, 64.0);
    assert!(
        c4_alone > -60.0 && e4_struck > -60.0,
        "both keys sound: {c4_alone}, {e4_struck}"
    );
    // Both ring up to each lift, the last window ending on it.
    for (render, lift) in [(&out, 2.0), (&later, 2.75)] {
        for t in [1.0, lift - 0.25] {
            let c4 = level(render, t, 60.0);
            let e4 = level(render, t, 64.0);
            assert!(
                c4 > c4_alone - fade(t - 0.25),
                "C4 let go by {t} s (lift {lift} s): {c4} against {c4_alone}"
            );
            assert!(
                e4 > e4_struck - fade(t - 0.6),
                "E4 let go by {t} s (lift {lift} s): {e4} against {e4_struck}"
            );
        }
    }
    // The lift lets both go: silent after it, still ringing where the
    // pedal stays down longer.
    assert!(
        rms(&out[at(2.6)..at(2.75)]) < 1e-4,
        "the pedal lets both go"
    );
    assert!(
        rms(&later[at(2.6)..at(2.75)]) > 1e-3,
        "only the lift lets them go"
    );
}

#[test]
fn any_gate_above_zero_strikes_a_key() {
    let voice = packs().join(PIANO).join("voice.json");
    for gate in [0.3, 5e-7, 0.0] {
        // The clock's beat, scaled to `gate`.
        let doc = json!({ "version": "1.0.0",
            "modules": [
                { "id": "key", "type": "clock", "config": { "bpm": 2.0, "gate_length": 0.5 / 30.0 } },
                { "id": "pitch", "type": "step_sequencer", "config": { "root_note": 60,
                  "step_count": 1, "pattern": [{ "note": 0 }] } },
                { "id": "soft", "type": "curve", "config": { "points": [[0.0, 0.0], [1.0, gate]] } },
                { "id": "piano", "type": "piano" },
                { "id": "dac", "type": "dac", "config": { "soft_clip": false } }
            ],
            "connections": [
                conn("key", "beat", "pitch", "clock"),
                conn("pitch", "frequency", "piano", "frequency"),
                conn("key", "beat", "soft", "value"),
                conn("soft", "value", "piano", "gate"),
                conn("piano", "audio", "dac", "audio")
            ],
            "developments": [{ "name": "piano", "path": voice.to_string_lossy() }] });
        let mut engine = RenderEngine::new(SR);
        engine.load_json(&doc.to_string()).expect("the piano loads");
        let mut out = vec![0.0f32; 4 * SR as usize];
        for chunk in out.chunks_mut(1024) {
            engine.render_interleaved(chunk).expect("renders");
        }
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        let sr = SR as usize;
        let sounding = rms(&left[sr / 10..sr / 2]);
        if gate > 0.0 {
            assert!(sounding > 1e-3, "a gate of {gate} strikes the key");
        } else {
            assert!(sounding < 1e-6, "a gate of 0 strikes nothing");
        }
        assert!(rms(&left[3 * sr / 2..]) < 1e-4, "a gate of {gate} lets go");
    }
}

#[test]
fn the_bach_starter_loads_and_plays_on_the_piano() {
    // Its own copy to import from: a render elsewhere in this binary may
    // touch the shared cache while the import hashes what it reads.
    packs();
    let own = TempDir::new().unwrap();
    stage(own.path());
    let roots = ContentRoots {
        packages: own.path().into(),
        workspace: TempDir::new().unwrap().path().into(),
    };
    let entry = own.path().join("fugue.starter.bwv772/invention.json");
    let mut invention = Invention::from_file(&entry.to_string_lossy()).unwrap();
    for development in &mut invention.developments {
        let reference = development.reference.take().expect("by reference");
        let definition = roots.load_development(&reference).expect("the piano");
        development.definition = Some(Box::new(definition));
    }
    let mut engine = RenderEngine::new(SR);
    engine.load_invention(invention).expect("the Bach loads");
    let mut out = vec![0.0f32; 2 * 3 * SR as usize];
    engine.render_interleaved(&mut out).expect("renders");
    assert!(rms(&out[SR as usize * 2..]) > 1e-3, "the Bach plays");
}
