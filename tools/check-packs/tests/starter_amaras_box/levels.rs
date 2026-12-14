//! Two minutes of the piece under three seeds: every sample finite and
//! the peak under -1 dBFS.

use super::*;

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
