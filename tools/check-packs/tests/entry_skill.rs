//! The entry skill, `fugue.skill.entry`, checked against the repository's
//! real `packs/`: the `/fugue` skill that recognizes the surface, names the
//! route, has the piece authored and plays it through that route, leaving
//! every rule to the policies it requires and the help topics it points at,
//! each read when its task comes up.

mod policy_support;
mod skill_support;

use std::process::Command;

use policy_support::{code_spans, flat, pack, repository};
use skill_support::{
    assert_body_fits, assert_first_party_skill, assert_names_exist, assert_pointers_say_when,
    assert_requires_policies, assert_restates_no_policy, assert_thin_shape, help_pointer,
    help_topics_named, section, skill, HOSTED_TOOLS, INSTALL_URL, LOCAL_TOOLS,
};

const SKILL: &str = "fugue.skill.entry";
const POLICIES: [&str; 2] = ["fugue.policy.clean-audio", "fugue.policy.musical-intent"];
/// The command the plain chat step runs, from the skill's folder.
const PREVIEW_COMMAND: &str = "python3 scripts/write_preview.py --player fyug-player.html \
    --modules fyug-player-modules.json --invention piece.json --out piece-preview.html";
/// The pack is a first-party skill for external agents, named `fugue`, and
/// the repository passes check-packs with it, warning about nothing.
#[test]
fn the_entry_skill_is_a_first_party_skill_named_fugue() {
    assert_first_party_skill(SKILL, &["external-agent"]);
    let skill = skill(SKILL);
    assert_eq!(skill.name, "fugue");
    let description = skill.description.to_lowercase();
    for word in [
        "make",
        "play",
        "change",
        "keep or share",
        "fugue",
        "fyug",
        "/fugue",
        "not for",
    ] {
        assert!(description.contains(word), "the description omits `{word}`");
    }

    let output = Command::new(env!("CARGO_BIN_EXE_check-packs"))
        .arg(repository())
        .output()
        .expect("check-packs runs");
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "check-packs failed:\n{printed}");
    assert!(!printed.contains(SKILL), "check-packs warns:\n{printed}");
}

/// The policies are required and linked, and the help topics pointed at,
/// each by a pointer that says when to read it, and none is restated.
#[test]
fn the_entry_skill_requires_its_policies_and_topics_without_restating_them() {
    let skill = skill(SKILL);
    assert_requires_policies(&skill, &POLICIES);
    assert_pointers_say_when(&skill);
    assert_restates_no_policy(&skill);
    assert!(help_pointer(&skill, "surfaces").starts_with("Before anything else"));
    let files = help_pointer(&skill, "files");
    assert!(files.contains(".fyug"), "{files}");
    assert!(help_pointer(&skill, "player").contains("in-chat player"));
    let documents = help_pointer(&skill, "documents");
    assert!(
        documents.contains("adding or editing a script module"),
        "{documents}"
    );
    help_pointer(&skill, "first-piece");
    for topic in help_topics_named(&skill) {
        assert!(
            policy_support::help_topics::is_topic(&topic),
            "{topic} is not a topic the product serves"
        );
    }
}

/// Thin shape, within the issue's size limit, naming only real things.
#[test]
fn the_entry_skill_is_thin_short_and_names_only_what_exists() {
    let skill = skill(SKILL);
    assert_thin_shape(&skill, 5);
    assert_body_fits(&skill, SKILL);
    assert_names_exist(
        &skill,
        &["/fugue", "fugue.invention.author", PREVIEW_COMMAND],
    );
}

/// Recognize the surface, name the route, author, then play, in that order.
#[test]
fn the_procedure_recognizes_names_authors_and_plays() {
    let skill = skill(SKILL);
    let procedure = flat(section(&skill.body, "Procedure"));
    let at = |needle: &str| {
        procedure
            .find(needle)
            .unwrap_or_else(|| panic!("the procedure should say `{needle}`"))
    };
    let steps = [
        at("1. Recognize the surface as the surfaces topic says"),
        at("2. Tell the user which route"),
        at("3. Author or change the piece as the first-piece topic says"),
        at("4. Play it through the route"),
    ];
    assert!(
        steps.windows(2).all(|pair| pair[0] < pair[1]),
        "{procedure}"
    );
    assert!(procedure.contains("`fugue.invention.author` skill is present"));
}

/// Each of the five surfaces has its step here, carried out by the right
/// server's tools.
#[test]
fn each_surface_has_its_step() {
    let labels = [
        "Local",
        "Shell on the user's machine",
        "Shell in a cloud session",
        "Hosted",
        "Plain chat",
    ];
    let skill = skill(SKILL);
    let procedure = section(&skill.body, "Procedure");
    let step = |label: &str| -> String {
        procedure
            .split("\n   - **")
            .find(|bullet| bullet.starts_with(&format!("{label}:**")))
            .map(flat)
            .unwrap_or_else(|| panic!("no step for `{label}`"))
    };
    for label in labels {
        step(label);
    }

    let local = step("Local");
    let spans = code_spans(&local);
    assert!(!spans.is_empty() && spans.iter().all(|s| LOCAL_TOOLS.contains(&s.as_str())));
    let machine = step("Shell on the user's machine");
    assert!(machine.contains("native install offer") && machine.contains("ask first"));
    assert!(
        machine.contains(INSTALL_URL),
        "the install link is the product's"
    );
    assert!(
        machine.contains("use the local route"),
        "then plays locally"
    );
    let cloud = step("Shell in a cloud session");
    assert!(cloud.contains("`fyug render ") && cloud.contains("--out"));
    assert!(cloud.contains("WAV file"), "the render reaches the user");
    assert!(cloud.contains("Otherwise the preview file"));
    let hosted = step("Hosted");
    let spans = code_spans(&hosted);
    assert_eq!(spans, ["check", "open"]);
    assert!(spans.iter().all(|s| HOSTED_TOOLS.contains(&s.as_str())));
    assert!(hosted.contains("in-chat player, as the player topic says"));
    assert!(hosted.contains("player's own tools"));
    for words in [
        "On a phone they may come a message or more later",
        "say levels are unread, and never call them missing",
        "Asked how to keep it, point to Download piece or Download recording",
        "else Share link where there is one",
        "Offer the desktop app only for something it adds",
        "name what it adds",
    ] {
        assert!(hosted.contains(words), "the hosted step omits `{words}`");
    }
    let whole = flat(&skill.body);
    for words in ["something the player lacks", "name what it lacks"] {
        assert!(!whole.contains(words), "the skill says `{words}`");
    }
    let plain = step("Plain chat");
    for words in [
        "preview file",
        "host can run this skill's script and show an HTML file",
        "limited preview",
        INSTALL_URL,
        "Never retype, edit or regenerate the player",
        "say so and what to connect or install",
    ] {
        assert!(plain.contains(words), "the plain chat step omits `{words}`");
    }
    assert!(!plain.contains("has not shipped"), "no placeholder is left");
    assert!(plain.contains(&format!("`{PREVIEW_COMMAND}`")));
    let script = PREVIEW_COMMAND.split(' ').nth(1).unwrap();
    assert!(
        pack(SKILL).join(script).is_file(),
        "{script} ships in the pack"
    );
}

/// Each stop says what the user can do next and never changes route
/// silently.
#[test]
fn the_stop_conditions_cover_the_three_dead_ends() {
    let skill = skill(SKILL);
    let stops = flat(section(&skill.body, "Stop conditions"));
    assert!(stops.contains("what the user can do next"));
    assert!(stops.contains("Never move to another route without telling the user"));
    // Each stop, and what it offers the user next.
    for (stop, next) in [
        ("The user declines the install.", "They can connect"),
        (
            "The piece uses a module type the player or preview does not support.",
            "Rework the piece without it",
        ),
        (
            "No route on this surface can play the piece.",
            "what to connect or install",
        ),
    ] {
        let bullet = stops
            .split("- **")
            .find(|bullet| bullet.starts_with(stop))
            .unwrap_or_else(|| panic!("no stop for `{stop}`"));
        assert!(bullet.contains(next), "`{stop}` should offer `{next}`");
    }
    assert!(stops.contains("`open` refuses it by name, and so does the script"));
    assert!(
        !skill.body.contains("play_preview"),
        "the hosted tool's old name"
    );
}
