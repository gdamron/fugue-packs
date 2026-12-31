//! A Piano to Play, the starter piece in `fugue.starter.piano-to-play`:
//! silent until somebody presses a key, then a piano that stays clean
//! however it is played. Generated tones stand in for the piano's
//! recordings, which are never committed here.

mod piano_support;

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use fugue::rpc::{ControlTiming, ControlWhen};
use fugue::{ControlValue, ControlWrite, RenderEngine};
use serde_json::{json, Value};

use piano_support::{read, repository_packs, stage};

const RATE: u32 = 48_000;
const STARTER: &str = "fugue.starter.piano-to-play";
/// The stand-ins' peak. The loudest of the hard, fast playing below then
/// peaks at 0.91, as the loudest of it does with the real recordings.
const STAND_INS: f64 = 0.665;
/// Where the output starts to round off a peak, so nothing under it is bent.
const KNEE: f32 = 0.95;

fn document() -> Value {
    read(&repository_packs().join(STARTER).join("invention.json"))
}

/// Points this test binary's packages at the piece, its piano and the
/// stand-ins, staged once in Cargo's scratch folder for integration tests.
fn stage_packs() {
    static STAGED: OnceLock<()> = OnceLock::new();
    STAGED.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("piano-to-play-packs");
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("the last run's packs");
        }
        stage(&dir, STARTER, STAND_INS);
        std::env::set_var("FUGUE_PACKS_DIR", &dir);
    });
}

/// What is done by hand: when, on which module and control, and the value.
struct Hands(Vec<(f64, &'static str, &'static str, f32)>);

impl Hands {
    fn set(mut self, at: f64, module: &'static str, control: &'static str, value: f32) -> Self {
        self.0.push((at, module, control, value));
        self
    }

    fn press(self, at: f64, long: f64, note: u8) -> Self {
        self.set(at, "keys", "note_on", f32::from(note)).set(
            at + long,
            "keys",
            "note_off",
            f32::from(note),
        )
    }
}

fn piece() -> RenderEngine {
    stage_packs();
    let mut engine = RenderEngine::new(RATE);
    engine
        .load_json(&document().to_string())
        .expect("the piece loads");
    assert_eq!(engine.load_warnings(), Vec::<String>::new());
    engine.follow_notes();
    engine
}

/// Plays `hands` on `engine`, for `seconds`: interleaved stereo.
fn played(engine: &mut RenderEngine, mut hands: Hands, seconds: f64) -> Vec<f32> {
    hands.0.sort_by(|a, b| a.0.total_cmp(&b.0));
    let writes: Vec<ControlWrite> = (hands.0.iter())
        .map(|&(at, module, control, value)| ControlWrite {
            timing: ControlTiming {
                when: Some(ControlWhen::AtSample {
                    sample: (at * f64::from(RATE)) as u64,
                }),
                ttl_ms: None,
            },
            ..ControlWrite::new(module, control, ControlValue::Number(value))
        })
        .collect();
    for some in writes.chunks(64) {
        engine.write_controls(some).expect("the piece takes them");
    }
    let mut out = vec![0.0; (seconds * f64::from(RATE)) as usize * 2];
    engine.render_interleaved(&mut out).expect("renders");
    assert!(out.iter().all(|sample| sample.is_finite()));
    out
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

fn at(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize * 2
}

/// The keys fill a box, and the two knobs share another: they are the
/// piece's own, so neither sits under the module it moves.
#[test]
fn it_shows_its_keys_first_then_touch_and_space() {
    let shown = document()["shown_controls"].clone();
    let names: Vec<_> = (shown.as_array().expect("shown controls").iter())
        .map(|shown| [&shown["module"], &shown["control"], &shown["label"]].map(Value::as_str))
        .collect();
    assert_eq!(
        names,
        [
            [Some("keys"), Some("note_on"), None],
            [None, Some("touch"), Some("Touch")],
            [None, Some("space"), Some("Space")],
        ]
    );
}

/// Each knob starts where the piece starts, and says what it does by the
/// setting's own numbers.
#[test]
fn its_knobs_stand_where_the_piece_starts() {
    let document = document();
    for knob in &document["shown_controls"].as_array().expect("shown")[1..] {
        let [setting] = knob["moves"].as_array().expect("moves").as_slice() else {
            panic!("one setting each: {knob}");
        };
        let module = (document["modules"].as_array().expect("modules").iter())
            .find(|module| module["id"] == setting["module"])
            .expect("the module it moves");
        let control = setting["control"].as_str().expect("its control");
        assert_eq!(module["config"][control], knob["value"], "{knob}");
        assert_eq!(setting["target_range"], knob["range"], "{knob}");
    }
}

/// A piece that plays by itself would get in the way of who is playing.
#[test]
fn it_waits_in_silence_for_a_key() {
    let out = played(&mut piece(), Hands(Vec::new()), 10.0);
    assert_eq!(peak(&out), 0.0);
}

#[test]
fn a_key_sounds_at_once_and_fades_once_it_is_let_go() {
    // Softly: the soft stand-in rings longest, as a soft note does.
    let key = |held: f64| {
        let softly = Hands(Vec::new()).set(0.1, "keys", "velocity", 0.1);
        played(&mut piece(), softly.press(1.0, held, 60), 6.0)
    };
    let (held, tapped) = (key(1.0), key(0.1));
    assert_eq!(peak(&held[..at(1.0)]), 0.0, "before the press");
    assert!(peak(&held[at(1.0)..at(1.03)]) > 0.01, "within 30 ms of it");
    let later = at(1.6)..at(2.0);
    let (held_on, let_go) = (peak(&held[later.clone()]), peak(&tapped[later]));
    assert!(held_on > 2.5 * let_go, "held {held_on}, let go {let_go}");
    assert!(peak(&held[at(5.0)..]) < 0.001, "three seconds after");
}

/// A chord sounds until its keys come up, and one of them alone ends one
/// note: what is left is what the others play without it.
#[test]
fn each_key_of_a_chord_ends_its_own_note() {
    let chord = |keys: &[(u8, f64)]| {
        let hands = Hands(Vec::new()).set(0.1, "keys", "velocity", 0.1);
        let hands = keys
            .iter()
            .fold(hands, |hands, &(key, held)| hands.press(0.5, held, key));
        played(&mut piece(), hands, 5.0)
    };
    let without = |out: &[f32], less: &[f32], part: std::ops::Range<usize>| {
        let pairs = out[part.clone()].iter().zip(&less[part]);
        pairs.fold(0.0, |most: f32, (a, b)| most.max((a - b).abs()))
    };
    let [all, one_let_go, two] = [
        chord(&[(60, 2.5), (64, 2.5), (67, 2.5)]),
        chord(&[(60, 2.5), (64, 1.0), (67, 2.5)]),
        chord(&[(60, 2.5), (67, 2.5)]),
    ];
    let (held, over) = (at(0.6)..at(1.4), at(2.7)..at(2.9));
    assert_eq!(peak(&all[held.clone()]), peak(&one_let_go[held.clone()]));
    let (third, left) = (
        without(&all, &two, held),
        without(&one_let_go, &two, over.clone()),
    );
    assert!(third > 0.01, "the third sounds: {third}");
    assert!(
        left < 0.05 * third,
        "and is gone once let go: {left} of {third}"
    );
    assert!(peak(&one_let_go[over]) > 0.01, "the others are held on");
}

/// An agent reads what was played, in beats, to build on it.
#[test]
fn what_was_played_reads_back_in_beats() {
    let mut engine = piece();
    // A beat lasts two thirds of a second at 90 a minute.
    let beat = 60.0 / 90.0;
    let hands = Hands(Vec::new())
        .press(3.0 * beat, beat, 64)
        .press(4.0 * beat, 2.0 * beat, 67);
    played(&mut engine, hands, 6.0);
    let heard: Vec<Value> = (engine.take_notes().notes.iter())
        .filter(|note| note.end.is_some())
        .map(|note| {
            let note = note.listed(RATE);
            let beats = |beats: Option<f64>| (beats.expect("beats") * 100.0).round() / 100.0;
            json!([note.pitch, beats(note.start_beats), beats(note.end_beats)])
        })
        .collect();
    assert_eq!(heard, [json!([64, 3.0, 4.0]), json!([67, 4.0, 6.0])]);
}

/// Softest to hardest, every step up is louder, and even the softest is
/// there to be heard.
#[test]
fn touch_goes_from_soft_to_loud() {
    let range = document()["shown_controls"][1]["range"].clone();
    let end = |end: &str| range[end].as_f64().expect("a range") as f32;
    let middle = 0.5 * (end("min") + end("max"));
    let loud = [end("min"), middle, end("max")].map(|touch| {
        let hands = Hands(Vec::new())
            .set(0.1, "piece", "touch", touch)
            .press(0.5, 1.0, 60);
        peak(&played(&mut piece(), hands, 2.0))
    });
    assert!(loud[0] > 0.03, "{loud:?}");
    assert!(loud.windows(2).all(|two| two[1] > 1.2 * two[0]), "{loud:?}");
}

/// As hard and in as much room as the panel allows: twelve keys a second up
/// and down a chord, the loudest found among them, and one key struck again
/// before its strings have stopped.
#[test]
fn hard_fast_playing_stays_clean() {
    let most = |at: usize| {
        let most = &document()["shown_controls"][at]["range"]["max"];
        most.as_f64().expect("a range") as f32
    };
    let chord = |low: u8, third: u8| (12.0, [0, third, 7, 12, 7, third].map(|up| low + up));
    let one = |rate: f64, key: u8| (rate, [key; 6]);
    let ways = [
        chord(36, 4),
        chord(58, 3),
        chord(60, 4),
        chord(84, 4),
        one(8.0, 33),
        one(12.0, 48),
        one(12.0, 60),
    ];
    for (rate, keys) in ways {
        let mut hands = Hands(Vec::new()).set(0.1, "piece", "touch", most(1)).set(
            0.1,
            "piece",
            "space",
            most(2),
        );
        for (press, key) in keys.iter().cycle().take(40).enumerate() {
            hands = hands.press(0.5 + press as f64 / rate, 0.8 / rate, *key);
        }
        let peak = peak(&played(&mut piece(), hands, 6.0));
        assert!(peak < KNEE, "{keys:?}, {rate} a second: {peak}");
        assert!(peak > 0.3, "{keys:?}, {rate} a second: {peak}");
    }
}

/// Ten fingers down at once, as hard and in as much room as the panel allows,
/// low, spread and high, held and struck again.
#[test]
fn ten_hard_notes_stay_clean() {
    let most = |at: usize| {
        let most = &document()["shown_controls"][at]["range"]["max"];
        most.as_f64().expect("a range") as f32
    };
    let spread = [36, 43, 48, 52, 55, 60, 64, 67, 72, 76];
    let ways = [
        spread,
        spread.map(|key| key - 12),
        spread.map(|key| key + 12),
    ];
    for keys in ways {
        let hands = Hands(Vec::new());
        let mut hands =
            hands
                .set(0.1, "piece", "touch", most(1))
                .set(0.1, "piece", "space", most(2));
        for again in 0..4 {
            for key in keys {
                hands = hands.press(0.5 + 0.7 * f64::from(again), 0.6, key);
            }
        }
        let mut engine = piece();
        let peak = peak(&played(&mut engine, hands, 5.0));
        assert!(peak < KNEE, "{keys:?}: {peak}");
        assert!(peak > 0.5, "{keys:?}: {peak}");
        let notes = engine.take_notes().notes;
        assert_eq!(notes.iter().filter(|note| note.end.is_some()).count(), 40);
    }
}
