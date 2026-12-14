//! What the piece sets: its tempo, the arpeggio filter's slow sweep, and
//! the bass's odds and notes.

use super::*;

#[test]
fn the_beat_is_1220_ms() {
    let doc = document();
    let bpm = number(&module(&doc, None, "clock")["config"]["bpm"]);
    assert!(
        (60.0 / bpm - BEAT).abs() < 1e-9,
        "a beat lasts {} s",
        60.0 / bpm
    );
    assert_eq!(doc["main_clock"], "clock");
    assert!(connects(&doc, ("clock", "beat_x4"), ("arpeggio", "clock")));
}

#[test]
fn the_arpeggio_filter_sweeps_210_hz_to_4_2_khz_and_back_in_about_100_seconds() {
    let doc = document();
    let sweep = &module(&doc, None, "arpeggio_sweep")["config"];
    assert_eq!(sweep["waveform"], "triangle");
    // The sweep is counted from the beat: one cycle is a whole note at the
    // main clock's tempo scaled by the sweep tempo curve, so a tempo change
    // carries it along.
    assert_eq!(sweep["division"], "whole_note");
    assert!(connects(&doc, ("clock", "bpm"), ("sweep_tempo", "value")));
    assert!(connects(
        &doc,
        ("sweep_tempo", "value"),
        ("arpeggio_sweep", "bpm")
    ));
    let points = &module(&doc, None, "sweep_tempo")["config"]["points"];
    assert_eq!(number(&points[0][0]), 0.0);
    assert_eq!(number(&points[0][1]), 0.0);
    let scale = number(&points[1][1]) / number(&points[1][0]);
    let beats = 4.0 / scale;
    let period = beats * BEAT;
    assert!((95.0..110.0).contains(&period), "a sweep takes {period} s");
    let filter = &module(&doc, None, "arpeggio_filter")["config"];
    assert_eq!(filter["filter_type"], "lowpass");
    let (cutoff, depth) = (
        number(&filter["cutoff"]),
        number(&filter["cutoff_mod_depth"]),
    );
    assert!(
        (150.0..250.0).contains(&(cutoff - depth)),
        "lowest {}",
        cutoff - depth
    );
    assert!(
        (4_000.0..4_400.0).contains(&(cutoff + depth)),
        "highest {}",
        cutoff + depth
    );
    assert!(connects(
        &doc,
        ("arpeggio_sweep", "bipolar"),
        ("arpeggio_filter", "cutoff_mod")
    ));
}

#[test]
fn every_four_beats_a_fifth_of_a_chance_of_c_or_a_flat_twice_as_likely() {
    let doc = document();
    let dice = &module(&doc, None, "bass_dice")["config"];
    assert_eq!(
        (&dice["mode"], number(&dice["bias"])),
        (&json!("independent"), 0.2)
    );
    assert!(connects(&doc, ("clock", "beat_d4"), ("bass_dice", "clock")));
    assert!(connects(
        &doc,
        ("bass_dice", "gate_1"),
        ("bass_notes", "gate")
    ));
    let notes = &module(&doc, None, "bass_notes")["config"];
    assert_eq!(notes["root_note"], 24);
    assert_eq!(
        (&notes["degrees"], &notes["note_weights"]),
        (&json!([0, 8]), &json!([1, 2]))
    );
    // A gentle low cut (12 dB an octave from 23 Hz, no resonance) before
    // the bass filter softens the lowest notes' fundamental against their
    // overtones.
    let low_cut = &module(&doc, None, "bass_low_cut")["config"];
    assert_eq!(low_cut["filter_type"], "highpass");
    assert_eq!(number(&low_cut["cutoff"]), 23.0);
    assert_eq!(number(&low_cut["resonance"]), 0.0);
    assert!(connects(
        &doc,
        ("bass_saw", "audio"),
        ("bass_low_cut", "audio")
    ));
    assert!(connects(
        &doc,
        ("bass_low_cut", "audio"),
        ("bass_filter", "audio")
    ));
    let played = of(all_notes(), "bass_notes");
    assert!(!played.is_empty(), "no bass note in {BARS} bars");
    for note in played {
        assert!(
            [24, 32].contains(&note.pitch),
            "the bass plays {}",
            note.pitch
        );
        let beats = note.start_seconds / BEAT;
        assert!(
            (beats / 4.0 - (beats / 4.0).round()).abs() < 0.001,
            "off the 4-beat grid: {beats}"
        );
    }
}
