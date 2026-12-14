//! A bass note fades over 16 seconds and a pad chord over 32, the
//! original's lengths, measured on a rendered note after its gate ends.

use super::*;

/// Seconds from `gate_end` until the level of `samples` falls below 1% of
/// what it is just after the gate, measured as RMS over 100 ms windows. A
/// straight-line fade gets there at 99% of its length.
fn fade_length(samples: &[f32], gate_end: f64) -> f64 {
    let window = RATE as usize / 10;
    let rms = |at: f64| {
        let start = (at * f64::from(RATE)) as usize;
        let chunk = &samples[start..start + window];
        (chunk.iter().map(|s| s * s).sum::<f32>() / window as f32).sqrt()
    };
    let start_level = rms(gate_end + 0.05);
    assert!(start_level > 1e-4, "nothing sounds after the gate");
    let mut at = gate_end + 0.05;
    while rms(at) > 0.01 * start_level {
        at += 0.1;
        assert!(
            ((at + 0.2) * f64::from(RATE)) < samples.len() as f64,
            "still sounding at the end"
        );
    }
    at - gate_end
}

/// The mixer playing only channel `channel` of the piece.
fn solo(doc: &mut Value, channel: usize) {
    let levels = module_mut(doc, "mix")["config"]["levels"]
        .as_array_mut()
        .expect("levels");
    for (i, level) in levels.iter_mut().enumerate() {
        if i != channel {
            *level = 0.0.into();
        }
    }
}

/// A clock with one pulse every `period` seconds, `gate` seconds long.
fn one_pulse(doc: &mut Value, period: f64, gate: f64) {
    let clock = json!({ "id": "once", "type": "clock",
        "config": { "bpm": 60.0 / period, "gate_length": gate / period } });
    doc["modules"].as_array_mut().expect("modules").push(clock);
}

/// Redirects what feeds `to`'s `to_port` to come from `from`'s `from_port`.
fn refeed(doc: &mut Value, to: (&str, &str), from: (&str, &str)) {
    let connections = doc["connections"].as_array_mut().expect("connections");
    let feed = connections
        .iter_mut()
        .find(|c| c["to"] == to.0 && c["to_port"] == to.1)
        .expect("a connection to refeed");
    feed["from"] = from.0.into();
    feed["from_port"] = from.1.into();
}

#[test]
fn a_bass_note_fades_over_16_seconds() {
    let mut doc = document();
    solo(&mut doc, 1);
    // One bass note at the start, its gate as long as the piece's.
    let gate = 0.005 * 4.0 * BEAT;
    one_pulse(&mut doc, 40.0, gate);
    module_mut(&mut doc, "bass_dice")["config"]["bias"] = 1.0.into();
    refeed(&mut doc, ("bass_dice", "clock"), ("once", "beat"));
    let (samples, _) = render(&doc, 1, 22.0);
    let length = fade_length(&samples, gate);
    eprintln!("a bass note fades over {length:.2} s");
    assert!(
        (length - 16.0).abs() < 1.6,
        "the bass fades over {length} s"
    );
}

#[test]
fn a_pad_chord_fades_over_32_seconds() {
    let mut doc = document();
    solo(&mut doc, 2);
    // One chord at the start, its gate as long as the piece's.
    let gate = number(&module(&doc, None, "chord_clock")["config"]["gate_length"]) * 16.0 * BEAT;
    one_pulse(&mut doc, 60.0, gate);
    refeed(&mut doc, ("pad_1", "chord"), ("once", "beat"));
    let (samples, _) = render(&doc, 1, 42.0);
    let length = fade_length(&samples, gate);
    eprintln!("a pad chord fades over {length:.2} s");
    assert!((length - 32.0).abs() < 3.2, "the pad fades over {length} s");
}
