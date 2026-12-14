//! The arpeggio plays one of its six patterns every 8 notes,
//! picked at random, four notes to a beat.

use super::*;

/// The six patterns, in semitones above the arpeggio's C.
const PATTERNS: [[u8; 8]; 6] = [
    [0, 3, 10, 12, 0, 3, 10, 12],
    [0, 3, 12, 10, 0, 3, 10, 8],
    [3, 7, 10, 12, 14, 12, 10, 10],
    [8, 8, 5, 8, 8, 8, 5, 8],
    [0, 3, 7, 5, 3, 7, 5, 3],
    [0, 3, 3, 0, 3, 3, 0, 3],
];
const ROOT: u8 = 48;

/// Which pattern each group of 8 notes plays, failing on a group that
/// plays none of them.
fn order(notes: &[&Note]) -> Vec<usize> {
    assert_eq!(
        notes.len() as u64,
        BARS * 16,
        "four notes a beat for {BARS} bars"
    );
    notes
        .chunks(8)
        .enumerate()
        .map(|(group, chunk)| {
            let played: Vec<u8> = chunk.iter().map(|n| n.pitch - ROOT).collect();
            PATTERNS
                .iter()
                .position(|p| p[..] == played[..])
                .unwrap_or_else(|| panic!("group {group} plays {played:?}, none of the six"))
        })
        .collect()
}

#[test]
fn every_eight_notes_are_one_of_the_six_patterns_and_all_six_occur() {
    let order = order(&of(all_notes(), "arpeggio"));
    for pattern in 0..PATTERNS.len() {
        assert!(
            order.contains(&pattern),
            "pattern {pattern} never plays: {order:?}"
        );
    }
}

#[test]
fn notes_fall_four_to_a_beat() {
    let notes = of(all_notes(), "arpeggio");
    for (i, note) in notes.iter().enumerate() {
        let expected = i as f64 * BEAT / 4.0;
        assert!(
            (note.start_seconds - expected).abs() < 0.001,
            "note {i} starts at {} s, not {expected} s",
            note.start_seconds
        );
    }
}

#[test]
fn the_same_seed_plays_the_same_order_and_another_seed_another() {
    let doc = document();
    let first = order(&of(all_notes(), "arpeggio"));
    let again = preview(&doc, Some("arpeggio"), 1);
    assert_eq!(
        first,
        order(&again.iter().collect::<Vec<_>>()),
        "seed 1 twice"
    );
    let other = preview(&doc, Some("arpeggio"), 2);
    assert_ne!(
        first,
        order(&other.iter().collect::<Vec<_>>()),
        "seeds 1 and 2"
    );
}

#[test]
fn the_modules_that_pick_carry_no_seed_of_their_own() {
    let doc = document();
    for id in ["pattern_pick", "arpeggio"] {
        assert!(
            module(&doc, None, id)["config"].get("seed").is_none(),
            "{id} has a seed"
        );
    }
}

/// The pick is a uniform draw from 0 to 1 drawn every 8 notes, mapped by
/// a line onto the cell the sequencer rounds it to: each pattern must get
/// a sixth of the draws. Plain rounding of 0 to 5 would give the first and
/// last half as many as the others.
#[test]
fn each_pattern_is_equally_likely() {
    let doc = document();
    let pick = &module(&doc, None, "pattern_pick")["config"];
    assert_eq!(number(&pick["spread"]), 1.0, "draws span 0 to 1 evenly");
    assert!(connects(
        &doc,
        ("clock", "beat_d2"),
        ("pattern_pick", "clock")
    ));
    assert!(connects(
        &doc,
        ("pattern_pick", "value_3"),
        ("pattern_number", "value")
    ));
    assert!(connects(
        &doc,
        ("pattern_number", "value"),
        ("arpeggio", "select_cell")
    ));
    let points: Vec<(f64, f64)> = module(&doc, None, "pattern_number")["config"]["points"]
        .as_array()
        .expect("points")
        .iter()
        .map(|p| (number(&p[0]), number(&p[1])))
        .collect();
    // The curve: straight lines between points, held past the ends.
    let line = |x: f64| {
        let (first, last) = (points[0], points[points.len() - 1]);
        if x <= first.0 {
            return first.1;
        }
        if x >= last.0 {
            return last.1;
        }
        let i = points
            .windows(2)
            .position(|w| x <= w[1].0)
            .expect("segment");
        let ((x0, y0), (x1, y1)) = (points[i], points[i + 1]);
        y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    };
    const DRAWS: usize = 600_000;
    let mut counts = [0usize; 6];
    for i in 0..DRAWS {
        let draw = (i as f64 + 0.5) / DRAWS as f64;
        // As the sequencer reads select_cell: rounded, at least 0, at most the last cell.
        let cell = (line(draw).max(0.0).round() as usize).min(PATTERNS.len() - 1);
        counts[cell] += 1;
    }
    for (pattern, count) in counts.iter().enumerate() {
        let share = *count as f64 / DRAWS as f64;
        assert!(
            (share - 1.0 / 6.0).abs() < 1e-4,
            "pattern {pattern} gets {share} of the draws"
        );
    }
}
