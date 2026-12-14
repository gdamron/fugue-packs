//! The piece's balance, its reverb, and two minutes of it under three
//! seeds: every sample finite and the peak under -1 dBFS.

use super::*;

/// The seeds the balance is measured over. A part's level against the
/// arpeggio moves by several dB from one performance to the next (the
/// bass's by up to 7), so twelve keep the sum steady if the engine's random
/// draws ever change.
const BALANCE_SEEDS: std::ops::RangeInclusive<u64> = 1..=12;

/// The mean power of `doc`'s mixer channels `channels` alone over two
/// minutes, summed over [`BALANCE_SEEDS`], measured before the reverb.
fn power(doc: &Value, channels: &[usize]) -> f64 {
    let mut doc = doc.clone();
    without_reverb(&mut doc);
    solo(&mut doc, channels);
    BALANCE_SEEDS
        .map(|seed| {
            let (left, _) = render(&doc, seed, 120.0);
            left.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / left.len() as f64
        })
        .sum()
}

/// The pads are mixed to sit about 9 dB under the arpeggio, and the bass
/// about 2.5 dB under it, as RMS over two minutes of twelve performances.
/// The pads' band-pass at 14 kHz takes most of their level, so they are
/// mixed well above the arpeggio to sit there. The bass's band is wider,
/// about 2 dB either side of where it sits over many performances: how
/// often it plays is left to chance, so its level varies most.
#[test]
fn the_pads_sit_about_9_db_and_the_bass_about_2_5_db_under_the_arpeggio() {
    let doc = document();
    // The three parts render side by side, as each takes a while.
    let [arpeggio, bass, pads] = std::thread::scope(|scope| {
        let parts: [&[usize]; 3] = [&[0], &[1], &[2, 3, 4]];
        let renders = parts.map(|channels| scope.spawn(|| power(&doc, channels)));
        renders.map(|render| render.join().expect("a part renders"))
    });
    let bass = 10.0 * (bass / arpeggio).log10();
    let pads = 10.0 * (pads / arpeggio).log10();
    eprintln!("pads {pads:.2} dB and bass {bass:.2} dB against the arpeggio");
    assert!((-10.0..-8.0).contains(&pads), "the pads sit {pads} dB");
    assert!((-4.5..-0.5).contains(&bass), "the bass sits {bass} dB");
}

/// The whole mix goes through one reverb on its way out: a large, fairly
/// dark room, mostly dry.
#[test]
fn the_mix_plays_through_the_reverb() {
    let doc = document();
    let reverb = module(&doc, None, "reverb");
    assert_eq!(reverb["type"], "reverb");
    let config = &reverb["config"];
    for (key, value) in [
        ("room_size", 0.85),
        ("decay", 0.8),
        ("wet", 0.3),
        ("dry", 0.85),
        ("damping", 0.6),
    ] {
        assert_eq!(number(&config[key]), value, "the reverb's {key}");
    }
    for side in ["audio_left", "audio_right"] {
        assert!(connects(&doc, ("mix", side), ("reverb", side)));
        assert!(connects(&doc, ("reverb", side), ("out", side)));
    }
    let feeds_out = doc["connections"]
        .as_array()
        .expect("connections")
        .iter()
        .filter(|c| c["to"] == "out")
        .count();
    assert_eq!(feeds_out, 2, "only the reverb feeds the output");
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
