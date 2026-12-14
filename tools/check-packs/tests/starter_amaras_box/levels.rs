//! The piece's balance, and two minutes of it under three seeds: every
//! sample finite and the peak under -1 dBFS.

use super::*;

/// The mean power of `doc`'s mixer channels `channels` alone over two
/// minutes, summed over seeds 1 to 3.
fn power(doc: &Value, channels: &[usize]) -> f64 {
    let mut doc = doc.clone();
    solo(&mut doc, channels);
    (1..=3)
        .map(|seed| {
            let (left, _) = render(&doc, seed, 120.0);
            left.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / left.len() as f64
        })
        .sum()
}

/// The pads are mixed to sit about 9 dB under the arpeggio, and the bass
/// about 2.5 dB under it, as RMS over two minutes of three performances.
/// The pads' band-pass at 14 kHz takes most of their level, so they are
/// mixed well above the arpeggio to sit there.
#[test]
fn the_pads_sit_about_9_db_and_the_bass_about_2_5_db_under_the_arpeggio() {
    let doc = document();
    let arpeggio = power(&doc, &[0]);
    let bass = 10.0 * (power(&doc, &[1]) / arpeggio).log10();
    let pads = 10.0 * (power(&doc, &[2, 3, 4]) / arpeggio).log10();
    eprintln!("pads {pads:.2} dB and bass {bass:.2} dB against the arpeggio");
    assert!((-10.0..-8.0).contains(&pads), "the pads sit {pads} dB");
    assert!((-3.5..-1.5).contains(&bass), "the bass sits {bass} dB");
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
