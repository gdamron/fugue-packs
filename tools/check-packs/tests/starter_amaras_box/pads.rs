//! Three copies of the pad play, as the original started three, each
//! choosing its own chord every 16 beats from the original's chord tones,
//! through a band-pass at 14 kHz.

use super::*;

const PADS: [&str; 3] = ["pad_1", "pad_2", "pad_3"];
/// The original's bottom, middle and top chord tones, as notes.
const TONES: [&[u8]; 3] = [&[55, 60, 63], &[67, 63, 70], &[72, 75, 79, 82]];
/// The chords the first [`BARS`] bars hold: one every 16 beats.
const CHORDS: usize = (BARS / 4) as usize;
/// Where the range ends, in seconds. The chord clock's edge can land a
/// sample before the main clock's bar line, so a chord on the line is left
/// out.
const RANGE_END: f64 = BARS as f64 * 4.0 * BEAT - 0.001;

/// `pad`'s chords in order, bottom, middle and top, each starting every
/// 16 beats.
fn chords(pad: &str) -> Vec<[u8; 3]> {
    let mut notes = of(all_notes(), pad);
    notes.retain(|n| n.start_seconds < RANGE_END);
    assert_eq!(notes.len(), 3 * CHORDS, "{pad} plays three notes a chord");
    notes
        .chunks(3)
        .enumerate()
        .map(|(i, chord)| {
            let mut voices = [0u8; 3];
            for note in chord {
                let expected = i as f64 * 16.0 * BEAT;
                assert!(
                    (note.start_seconds - expected).abs() < 0.001,
                    "{pad}'s chord {i} starts at {} s, not {expected} s",
                    note.start_seconds
                );
                let voice: usize = note.voice.parse().expect("voice");
                assert!(
                    TONES[voice].contains(&note.pitch),
                    "{pad} voice {voice} plays {}",
                    note.pitch
                );
                voices[voice] = note.pitch;
            }
            voices
        })
        .collect()
}

#[test]
fn three_pads_each_choose_their_own_chord_every_16_beats() {
    let played: Vec<Vec<[u8; 3]>> = PADS.iter().map(|pad| chords(pad)).collect();
    for (pad, chords) in PADS.iter().zip(&played) {
        assert!(
            chords.windows(2).any(|w| w[0] != w[1]),
            "{pad} never changes chord"
        );
    }
    for a in 0..3 {
        for b in a + 1..3 {
            assert_ne!(
                played[a], played[b],
                "{} and {} play the same chords",
                PADS[a], PADS[b]
            );
        }
    }
}

#[test]
fn each_pad_sounds_through_a_band_pass_at_14_khz() {
    let doc = document();
    let pad = doc["developments"][0]["definition"].clone();
    let color = module(&doc, Some("pad"), "color");
    assert_eq!(color["type"], "filter");
    assert_eq!(color["config"]["filter_type"], "bandpass");
    assert_eq!(number(&color["config"]["cutoff"]), 14_000.0);
    // Q 1, as the original's: the state-variable filter's Q is 1 / (2 (1 - resonance)).
    assert_eq!(number(&color["config"]["resonance"]), 0.5);
    for voice in ["low", "middle", "top"] {
        let level = format!("{voice}_level");
        assert!(
            connects(&pad, (&level, "audio"), ("color", "audio")),
            "{voice} skips the filter"
        );
    }
    let out = &pad["outputs"].as_array().expect("outputs")[0];
    assert_eq!(
        (&out["name"], &out["from"]),
        (&json!("audio"), &json!("color"))
    );
    for pad_id in PADS {
        assert_eq!(module(&doc, None, pad_id)["type"], "pad");
    }
}

#[test]
fn chords_swell_over_four_beats_with_a_tenth_of_a_hertz_vibrato() {
    let doc = document();
    let pad = doc["developments"][0]["definition"].clone();
    for voice in ["low", "middle", "top"] {
        let swell = module(&doc, Some("pad"), &format!("{voice}_swell"));
        assert!((number(&swell["config"]["attack"]) - 4.0 * BEAT).abs() < 1e-9);
        let tone = module(&doc, Some("pad"), &format!("{voice}_tone"));
        assert_eq!(tone["config"]["waveform"], "sine");
        assert_eq!(number(&tone["config"]["frequency_mod_depth"]), 1.0);
        let inputs = pad["inputs"].as_array().expect("inputs");
        let to = json!(format!("{voice}_tone"));
        assert!(inputs
            .iter()
            .any(|i| i["name"] == "vibrato" && i["to"] == to));
    }
    let vibrato = module(&doc, None, "vibrato");
    assert_eq!(vibrato["config"]["waveform"], "sine");
    assert_eq!(number(&vibrato["config"]["rate"]), 0.1);
    for pad_id in PADS {
        assert!(connects(&doc, ("vibrato", "bipolar"), (pad_id, "vibrato")));
    }
}
