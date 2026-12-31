//! Generated tones that stand in for the piano's recordings, which are
//! published with their package and never committed here: each file a sine at
//! its zone's root note.

use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub const PIANO: &str = "fugue.instruments.piano";
pub const SAMPLES: &str = "fugue.samples.salamander-grand";
/// The stand-in recordings' rate, the set's own.
const TONE_RATE: u32 = 44_100;

pub fn repository_packs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

pub fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

pub fn zones() -> Vec<Value> {
    let voice = read(&repository_packs().join(PIANO).join("voice.json"));
    let modules = voice["modules"].as_array().unwrap();
    let strings = modules.iter().find(|m| m["type"] == "sample_instrument");
    strings.expect("a sampler")["config"]["zones"]
        .as_array()
        .unwrap()
        .clone()
}

/// A 16-bit stereo WAV of a sine at `hz`, from `peak`, decaying by `decay` per
/// second.
fn tone(hz: f64, peak: f64, seconds: f64, decay: f64) -> Vec<u8> {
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
        let sample = (peak * (TAU * hz * t).sin() * (-decay * t).exp() * 32767.0) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

/// Copies the repository's piano, its sample pack and `starter` into `dir`,
/// with a stand-in tone, as loud as `peak`, at every file the sample pack lists.
pub fn stage(dir: &Path, starter: &str, peak: f64) {
    for id in [PIANO, SAMPLES, starter] {
        copy(&repository_packs().join(id), &dir.join(id));
    }
    for zone in zones() {
        let path = zone["asset"].as_str().unwrap().split_once(':').unwrap().1;
        let file = dir.join(SAMPLES).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let root = zone["root_note"].as_f64().unwrap();
        // Each dynamic's stand-in fades at its own rate, which tells them apart.
        fs::write(file, tone(hz(root), peak, 3.0, decay(path))).unwrap();
    }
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

pub fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}
