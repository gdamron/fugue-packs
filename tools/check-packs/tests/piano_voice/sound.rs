//! How the piano plays: its damper, the pedal, repeated notes, rests and
//! levels, measured at its default settings.

use super::rig::*;

const C2: u8 = 36;
const C4: u8 = 60;
const C6: u8 = 84;
const C7: u8 = 96;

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
    // The note's steady ring, after the hammer's own transient.
    let tone = max_step(&x[STEP + STEP / 2..2 * STEP]);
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

/// Seconds from a held note's loudest 20 ms to its first 20 ms that is
/// 20 dB quieter.
fn fall_20_db(x: &[f32]) -> f64 {
    let windows: Vec<f64> = x.as_chunks::<960>().0.iter().map(|w| rms(w)).collect();
    let top = (0..windows.len())
        .max_by(|a, b| windows[*a].total_cmp(&windows[*b]))
        .unwrap();
    let below = windows[top..]
        .iter()
        .position(|w| db(*w) <= db(windows[top]) - 20.0)
        .unwrap_or(windows.len());
    below as f64 * 0.02
}

/// Low notes ring long and high notes short (a C2 that never falls within
/// the render counts as ringing long).
#[test]
fn held_notes_ring_for_their_register() {
    for (midi, min, max) in [
        (C2, 2.5, f64::INFINITY),
        (C4, 1.0, 2.5),
        (C6, 0.0, 0.8),
        (C7, 0.0, 0.4),
    ] {
        let t = fall_20_db(&render(&note(midi, 4.0, None), 3.5));
        assert!(
            (min..=max).contains(&t),
            "MIDI {midi} falls 20 dB in {t:.2} s"
        );
    }
}

/// Cents from `freq` to the strongest frequency within half an octave of
/// it: a scan in 5-cent steps over a Hann-windowed stretch of `x`, refined
/// in quarter cents around its peak.
fn cents_off(x: &[f32], freq: f64) -> f64 {
    let n = x.len() as f64;
    let power = |cents: f64| {
        let w = std::f64::consts::TAU * freq * 2f64.powf(cents / 1200.0) / f64::from(SR);
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let hann = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
            let v = f64::from(*v) * hann;
            re += v * (w * i as f64).cos();
            im += v * (w * i as f64).sin();
        }
        re * re + im * im
    };
    let strongest = |grid: Vec<f64>| {
        let powers: Vec<f64> = grid.iter().map(|c| power(*c)).collect();
        let top = (0..grid.len())
            .max_by(|a, b| powers[*a].total_cmp(&powers[*b]))
            .unwrap();
        grid[top]
    };
    let coarse = strongest((-120..=120).map(|s| f64::from(s) * 5.0).collect());
    strongest((-12..=12).map(|q| coarse + f64::from(q) / 4.0).collect())
}

/// Fundamentals sit within 5 cents of equal temperament at A 440, from E1
/// to C7.
#[test]
fn notes_are_in_tune() {
    for midi in [28, 45, C4, 69, C6, C7] {
        let x = render(&note(midi, 2.0, None), 1.3);
        let freq = 440.0 * 2f64.powf((f64::from(midi) - 69.0) / 12.0);
        let off = cents_off(&x[SR as usize * 3 / 10..], freq);
        assert!(off.abs() <= 5.0, "MIDI {midi} is {off:+.2} cents off");
    }
}
