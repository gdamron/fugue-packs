//! The plain words policy, `fugue.policy.plain-words`, checked against the
//! repository's real `packs/`: how an agent makes music with a person who has
//! no musical words, kept short enough to read whole and linked from the
//! skills that make a piece.

mod policy_support;

use policy_support::{
    assert_first_party_policy, assert_readme_lists, british_spellings, flat, policy_text,
};

const POLICY: &str = "fugue.policy.plain-words";
/// Short enough to read whole before a first question to the person.
const MAX_CHARACTERS: usize = 1_500;

/// The text under `## heading`, up to the next `##` heading or the end.
fn section(text: &str, heading: &str) -> String {
    let marker = format!("\n## {heading}\n");
    let start = text
        .find(&marker)
        .unwrap_or_else(|| panic!("no `## {heading}` section"))
        + marker.len();
    let rest = &text[start..];
    flat(&rest[..rest.find("\n## ").unwrap_or(rest.len())])
}

/// A first-party policy pack, under its size limit, in American English,
/// listed in the README.
#[test]
fn the_plain_words_policy_is_a_short_first_party_policy() {
    assert_first_party_policy(POLICY);
    assert_readme_lists(POLICY);
    let text = policy_text(POLICY);
    let count = text.chars().count();
    assert!(count <= MAX_CHARACTERS, "{count} characters");
    assert!(british_spellings(&text, &[]).is_empty());
}

/// Each step of the convention has its own section, in the order a first
/// conversation meets them, and says the thing a reader acts on.
#[test]
fn the_policy_asks_what_it_is_for_starts_from_a_starter_and_keeps_the_persons_words() {
    let text = policy_text(POLICY);
    for (heading, phrases) in [
        (
            "Ask what it is for",
            &[
                "one question",
                "Never ask for a key, a tempo or an instrument",
            ][..],
        ),
        (
            "Start from a starter piece",
            &["starter piece fits", "list_examples", "find"],
        ),
        (
            "Give the piece its own name",
            &[
                "`title`",
                "one-line `description`",
                "own words",
                "plain `name`",
            ],
        ),
        (
            "Name what they touch plainly",
            &["two or three controls", "everyday words"],
        ),
        (
            "Say what changed in everyday words",
            &["choose the change yourself", "what they will hear now"],
        ),
    ] {
        let body = section(&text, heading);
        for phrase in phrases {
            assert!(
                body.contains(phrase),
                "`{heading}` omits `{phrase}`: {body}"
            );
        }
    }
    let headings: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect();
    assert_eq!(
        headings,
        [
            "Ask what it is for",
            "Start from a starter piece",
            "Give the piece its own name",
            "Name what they touch plainly",
            "Say what changed in everyday words",
        ]
    );
}
