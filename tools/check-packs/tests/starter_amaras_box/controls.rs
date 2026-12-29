//! The controls the piece shows: four, in a listener's words. Brightness
//! and Space are narrowed to where the piece still sounds as it should.

use super::*;

/// The piece with each shown control at the value `at` picks from its two
/// ends. Without a range of its own a control runs from 0 to 1, as its
/// module's does.
fn moved(at: impl Fn(&str, [f64; 2]) -> Option<f64>) -> Value {
    let mut doc = document();
    for entry in doc["shown_controls"].clone().as_array().expect("controls") {
        let text = |key: &str| entry[key].as_str().expect("text");
        let end = |key: &str, whole: f64| entry["range"][key].as_f64().unwrap_or(whole);
        if let Some(value) = at(text("label"), [end("min", 0.0), end("max", 1.0)]) {
            module_mut(&mut doc, text("module"))["config"][text("control")] = value.into();
        }
    }
    doc
}

#[test]
fn it_shows_brightness_bass_variety_and_space() {
    let doc = document();
    let shown: Vec<_> = doc["shown_controls"]
        .as_array()
        .expect("shown controls")
        .iter()
        .map(|entry| ["label", "module", "control"].map(|key| entry[key].as_str().expect(key)))
        .collect();
    assert_eq!(
        shown,
        [
            ["Brightness", "arpeggio_filter", "cutoff"],
            ["Bass", "bass_dice", "bias"],
            ["Variety", "pattern_pick", "spread"],
            ["Space", "reverb", "wet"],
        ]
    );
}

/// The arpeggio's filter sweeps by itself, about 2 kHz either side of the
/// cutoff, and from a low cutoff the sweep shuts it for part of every cycle:
/// 5 seconds at 1800 Hz and 40 at 400. Brightness starts at 1800, where the
/// arpeggio sinks away for a moment under the bass and the chords. It ends
/// at 5000, past which the sound hardly changes.
#[test]
fn the_arpeggio_sinks_away_only_briefly_at_the_lowest_brightness() {
    let mut doc = moved(|label, [low, _]| (label == "Brightness").then_some(low));
    solo(&mut doc, &[0]);
    // One whole sweep, a second at a time.
    let (left, _) = render(&doc, 1, 120.0);
    let level = |second: &[f32]| {
        10.0 * (second.iter().map(|s| s * s).sum::<f32>() / second.len() as f32).log10()
    };
    let gone: Vec<_> = left
        .chunks(RATE as usize)
        .map(|second| level(second) < -45.0)
        .collect();
    let longest = gone.split(|gone| !gone).map(<[bool]>::len).max();
    eprintln!("the arpeggio is gone for {longest:?} s at most");
    assert!(longest <= Some(8), "it is gone for {longest:?} s");
}

/// Everything turned up, the mix peaks a little over full scale now and
/// then, and the output's soft clip rounds those peaks off. With Space at
/// 0.6 it would peak at 1.5 dB over, and at 1 at more than 4, clipped most
/// of the time, so Space ends at 0.5.
#[test]
fn all_four_turned_up_peak_less_than_1_db_over_full_scale() {
    let mut doc = moved(|_, [_, high]| Some(high));
    // Measured 20 dB down, under the soft clip, which would hide the peaks.
    let master = &mut module_mut(&mut doc, "mix")["config"]["master"];
    *master = (number(master) / 10.0).into();
    let peaks = std::thread::scope(|scope| {
        let doc = &doc;
        let renders = [1, 2, 3].map(|seed| scope.spawn(move || render(doc, seed, 120.0).1));
        renders.map(|render| 20.0 * (10.0 * render.join().expect("it renders")).log10())
    });
    eprintln!("peaks {peaks:.2?} dBFS");
    assert!(peaks.iter().all(|peak| *peak < 1.0), "peaks {peaks:?} dBFS");
}
