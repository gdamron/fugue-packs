//! Wording no pack may ship, and the one-home rules, checked across every
//! Markdown and JSON file under `packs/`: no format conversion, no default for
//! `get_notes`' bars, no claim that scripts never run on the hosted server and
//! the `.fyug` rule stated only in the files policy. Also the authoring
//! policy's one Scripts section with the hosted facts, and instrument and
//! effect descriptions that open with what you hear.

mod policy_support;

use std::fs;
use std::path::Path;

use policy_support::{flat, policy_text, repository};

/// Every Markdown and JSON file under `packs/`, as (path relative to
/// `packs/`, text). A preview script is code, and a word in its code is no
/// claim to a person.
fn all_pack_text() -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, out);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("md" | "json")
            ) {
                let name = path.strip_prefix(root).unwrap().display().to_string();
                out.push((name, fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let root = repository().join("packs");
    let mut out = Vec::new();
    walk(&root, &root, &mut out);
    out
}

fn lower(text: &str) -> String {
    flat(text).to_lowercase()
}

/// The sentences of `text`, its lines joined, split after ". ", "! " or "? ".
fn sentences(text: &str) -> Vec<String> {
    let text = flat(text);
    let mut out = Vec::new();
    let mut start = 0;
    for (i, _) in text.match_indices(['.', '!', '?']) {
        if text[i + 1..].starts_with(' ') {
            out.push(text[start..=i].to_string());
            start = i + 2;
        }
    }
    out.push(text[start.min(text.len())..].to_string());
    out
}

#[test]
fn no_pack_text_talks_of_converting_formats_or_ffmpeg() {
    for (path, text) in all_pack_text() {
        let text = text.to_lowercase();
        for word in ["ffmpeg", "convert"] {
            assert!(!text.contains(word), "{path} says `{word}`");
        }
    }
}

#[test]
fn the_retuned_together_example_is_gone_from_every_pack() {
    for (path, text) in all_pack_text() {
        assert!(
            !lower(&text).contains("several starting values retuned together"),
            "{path} still has the phrase"
        );
    }
}

/// The text's paragraphs and list items, each on one line.
fn blocks(text: &str) -> Vec<String> {
    text.split("\n\n")
        .flat_map(|paragraph| paragraph.split("\n- "))
        .map(flat)
        .collect()
}

#[test]
fn no_pack_claims_get_notes_has_a_default_number_of_bars() {
    for (path, text) in all_pack_text() {
        for block in blocks(&text).iter().filter(|b| b.contains("get_notes")) {
            for sentence in sentences(block) {
                let sentence = sentence.to_lowercase();
                assert!(
                    !(sentence.contains("default")
                        && (sentence.contains("bar") || sentence.contains("get_notes"))),
                    "{path} claims a default for get_notes: {sentence}"
                );
            }
        }
    }
}

#[test]
fn no_pack_says_scripts_never_run_on_the_hosted_server() {
    for (path, text) in all_pack_text() {
        let text = lower(&text);
        for claim in [
            "scripts never run",
            "scripts do not run",
            "scripts don't run",
            "script modules never run",
            "script modules do not run",
            "script modules don't run",
        ] {
            assert!(!text.contains(claim), "{path} says `{claim}`");
        }
    }
}

#[test]
fn no_policy_but_the_files_policy_states_the_fyug_rule() {
    for (path, text) in all_pack_text() {
        if !path.ends_with("POLICY.md") || path.starts_with("fugue.policy.files/") {
            continue;
        }
        let text = lower(&text);
        assert!(
            !(text.contains(".fyug") && text.contains("never read")),
            "{path} restates the .fyug rule"
        );
    }
    let files = lower(&policy_text("fugue.policy.files"));
    assert!(files.contains(".fyug") && files.contains("never read"));
}

/// The `## ` section `heading` of `text`, to the next `## ` heading.
fn section(text: &str, heading: &str) -> String {
    let marker = format!(
        "## {heading}
"
    );
    let start = text
        .find(&marker)
        .unwrap_or_else(|| panic!("no `## {heading}` section"));
    let rest = &text[start + marker.len()..];
    rest[..rest
        .find(
            "
## ",
        )
        .unwrap_or(rest.len())]
        .to_string()
}

#[test]
fn authoring_has_one_scripts_section_with_the_hosted_limits() {
    let text = policy_text("fugue.policy.authoring");
    assert_eq!(
        text.lines().filter(|l| *l == "## Scripts").count(),
        1,
        "one `## Scripts` section"
    );
    let scripts = lower(&section(&text, "Scripts"));
    for needle in [
        "in-chat player",
        "hosted",
        "sandbox",
        "no network",
        "saved",
        "shared",
        "downloaded",
        "script or agent module",
        "5 s",
        "1 s per tick",
        "overrun",
        "throw",
        "stopped",
        "loaded again",
        "64 kib",
        "addition",
        "runs_in_player",
    ] {
        assert!(
            scripts.contains(needle),
            "the Scripts section omits `{needle}`"
        );
    }
    assert!(
        sentences(&scripts)
            .iter()
            .any(|s| s.contains("agent module") && s.contains("hosted server")),
        "the Scripts section never says agent modules do not run on the hosted server"
    );
}

/// Builder words a person with no music background would not use for what
/// they hear. They belong after the first sentence of a description.
const BUILDER_WORDS: [&str; 16] = [
    "atom",
    "atoms",
    "bandpass",
    "db",
    "envelope",
    "eq",
    "feedback",
    "filter",
    "lfo",
    "lowpass",
    "oscillator",
    "parametric",
    "sawtooth",
    "sidechain",
    "sine",
    "stereo",
];

/// An instrument or effect is chosen for someone by what it sounds like, so
/// its description opens with one sentence about that in everyday words,
/// and the builder's sentence follows.
#[test]
fn an_instrument_or_effect_description_opens_with_what_you_hear() {
    let mut checked = 0;
    for entry in fs::read_dir(repository().join("packs")).unwrap().flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        if !(id.starts_with("fugue.instruments.") || id.starts_with("fugue.effects.")) {
            continue;
        }
        let manifest = fugue::pkg::parse_path(entry.path().join("fugue.pkg.json")).unwrap();
        let description = manifest.description.unwrap_or_default();
        let all = sentences(&description);
        assert!(all.len() >= 2, "{id}: a plain sentence, then the builder's");
        let words: Vec<String> = all[0]
            .split(|c: char| !c.is_alphanumeric())
            .map(str::to_lowercase)
            .collect();
        // A plural ("filters") or a number fused to a unit ("24dB") is the
        // same builder word.
        let stems: Vec<&str> = words
            .iter()
            .map(|w| w.trim_start_matches(|c: char| c.is_ascii_digit()))
            .map(|w| w.strip_suffix('s').unwrap_or(w))
            .collect();
        for word in BUILDER_WORDS {
            assert!(
                !words.iter().any(|w| w == word) && !stems.contains(&word),
                "{id} opens with `{word}`: {}",
                all[0]
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 13, "five instruments and eight effects");
}
