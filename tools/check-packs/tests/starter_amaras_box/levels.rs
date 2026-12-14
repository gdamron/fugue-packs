//! The piece's balance, and two minutes of it under three seeds: every
//! sample finite and the peak under -1 dBFS.

use super::*;

/// The arpeggio and the bass are mixed at 0.2 and 0.4; each pad at 0.33.
///
/// The piece's pad filter is a constant-gain resonator at 14 kHz, Q 1. The
/// engine's band-pass at the same cutoff and Q passes the pads' notes
/// (196 Hz to 932 Hz) about 4.1 to 4.6 dB more quietly, the same at every
/// one of them. Raising the pads from 0.2 to 0.33 (+4.35 dB) makes that
/// up, so the pads sit against the arpeggio and the bass as the piece sets
/// them, within half a decibel.
#[test]
fn the_pads_are_mixed_up_to_make_up_for_the_band_pass() {
    let doc = document();
    let levels = &module(&doc, None, "mix")["config"]["levels"];
    let levels: Vec<f64> = (0..5).map(|i| number(&levels[i])).collect();
    assert_eq!(levels, [0.2, 0.4, 0.33, 0.33, 0.33]);
}

#[test]
fn two_minutes_peak_under_minus_one_dbfs() {
    let ceiling = 10f32.powf(-1.0 / 20.0);
    let doc = document();
    for seed in 1..=3 {
        let (_, peak) = render(&doc, seed, 120.0);
        assert!(
            peak < ceiling,
            "seed {seed} peaks at {} dBFS",
            20.0 * peak.log10()
        );
    }
}
