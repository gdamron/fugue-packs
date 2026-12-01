//! How the piano plays: its damper, the pedal, repeated notes, rests and
//! levels, measured at its default settings.

use super::rig::*;

const C2: u8 = 36;
const C4: u8 = 60;
const C6: u8 = 84;

/// Key-up stops the strings: from C2 to C6 a note falls at least 40 dB
/// within 0.4 s of key-up, without the pedal.
#[test]
fn key_up_damps_the_strings() {
    for midi in [C2, C4, C6] {
        let x = render(&note(midi, 1.0, None), 1.5);
        let held = db(level_at(&x, 0.98));
        let damped = db(level_at(&x, 1.4));
        assert!(
            held - damped >= 40.0,
            "MIDI {midi}: {held:.1} dB held, {damped:.1} dB 0.4 s after key-up"
        );
    }
}

/// With the pedal down the note rings on after key-up as if still held.
#[test]
fn the_pedal_holds_the_dampers_off() {
    let held = render(&note(C4, 2.0, None), 1.6);
    let pedalled = render(&note(C4, 1.0, Some(4.0)), 1.6);
    let loss = db(level_at(&held, 1.5)) - db(level_at(&pedalled, 1.5));
    assert!(
        loss <= 6.0,
        "pedalled note is {loss:.1} dB under the held one"
    );
}

/// Eight repeated C4 sixteenths, each held half its step, strike evenly:
/// the strings do not build up from one strike to the next.
#[test]
fn repeated_notes_strike_evenly() {
    let x = render(&run(&[Some(0); 8], 0.5), 1.7);
    let strikes: Vec<f64> = (1..=8)
        .map(|i| db(peak(&x[i * STEP..(i + 1) * STEP])))
        .collect();
    for (i, s) in strikes.iter().enumerate() {
        assert!(
            (s - strikes[0]).abs() <= 2.0,
            "strike {} peaks {:.1} dB from the first: {strikes:.1?}",
            i + 1,
            s - strikes[0]
        );
    }
}

/// A rest right after a held note (the sequencer's pitch falls to 0 Hz
/// while the strings still ring) passes without a click.
#[test]
fn a_rest_after_a_note_does_not_click() {
    let x = render(&run(&[Some(0), None, None], 1.0), 0.75);
    let tone = max_step(&x[STEP..2 * STEP]);
    let rest = max_step(&x[2 * STEP..4 * STEP]);
    assert!(
        rest <= tone,
        "largest step in the rest {rest:.4} against {tone:.4} in the note"
    );
}

/// Single notes sit at a modest level, a fast legato run keeps headroom,
/// and the output carries no offset.
#[test]
fn levels_leave_headroom_and_no_offset() {
    for midi in [C2, 48, C4, 72, C6] {
        let x = render(&note(midi, 1.0, None), 1.0);
        let p = db(peak(&x));
        assert!((-14.0..=-6.0).contains(&p), "MIDI {midi} peaks {p:.1} dBFS");
        let mean = x.iter().map(|v| f64::from(*v)).sum::<f64>() / x.len() as f64;
        assert!(mean.abs() <= 0.001, "MIDI {midi} mean {mean}");
    }
    let scale = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21, 23, 24, 26].map(Some);
    let x = render(&run(&scale, 0.97), 3.0);
    let p = db(peak(&x));
    assert!(p < -3.0, "legato run peaks {p:.1} dBFS");
}
