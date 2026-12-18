//! The most characters each skill's body and each policy's text may hold.
//! The tests that hold a pack to its cap and `check-packs --sizes`, which
//! prints where each stands, read the numbers here, so a cap is written once.
//! This file is also compiled into those tests (`tests/policy_support`).
//!
//! A policy is included whole in an in-graph agent's prompt, and a skill's
//! body is what an agent reads when it picks the skill up, so growth is a
//! decision, not a drift: never raise a cap to fit more words; free room in
//! the same change.

#![allow(dead_code)]

/// What a pack's size is held to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The whole of POLICY.md.
    Policy,
    /// SKILL.md after its frontmatter.
    Skill,
}

/// A policy that sits whole in a prompt, unless it has its own cap below.
pub const POLICY: usize = 3_000;
/// The three core policies (clean audio, listening, musical intent).
pub const CORE_POLICY: usize = 2_500;
/// The surfaces policy, and the ceiling for the two it was split from.
pub const SURFACES: usize = 4_600;
/// A skill's body, unless it has its own cap below.
pub const SKILL: usize = 5_000;
/// The entry skill's body.
pub const ENTRY_SKILL: usize = 4_000;

/// The cap on the pack `id`, which the tests that hold it to one read, so a
/// pack's cap is looked up by what the pack is, not wired in by hand.
pub fn cap(id: &str) -> usize {
    CAPS.iter()
        .find(|(pack, _, _)| *pack == id)
        .and_then(|(_, _, cap)| *cap)
        .unwrap_or_else(|| panic!("{id} has no cap in size_caps::CAPS"))
}

/// Every policy and skill pack, with its cap (none: uncapped).
pub const CAPS: &[(&str, Kind, Option<usize>)] = &[
    ("fugue.policy.authoring", Kind::Policy, None),
    ("fugue.policy.clean-audio", Kind::Policy, Some(CORE_POLICY)),
    ("fugue.policy.files", Kind::Policy, Some(POLICY)),
    ("fugue.policy.harmony", Kind::Policy, Some(POLICY)),
    ("fugue.policy.listening", Kind::Policy, Some(CORE_POLICY)),
    (
        "fugue.policy.musical-intent",
        Kind::Policy,
        Some(CORE_POLICY),
    ),
    ("fugue.policy.player", Kind::Policy, Some(POLICY)),
    ("fugue.policy.rhythm", Kind::Policy, Some(POLICY)),
    ("fugue.policy.surfaces", Kind::Policy, Some(SURFACES)),
    ("fugue.policy.theory", Kind::Policy, Some(POLICY)),
    ("fugue.demo.pulse-skill", Kind::Skill, None),
    ("fugue.development.author", Kind::Skill, Some(SKILL)),
    ("fugue.invention.author", Kind::Skill, Some(SKILL)),
    ("fugue.review.listener", Kind::Skill, Some(SKILL)),
    ("fugue.skill.entry", Kind::Skill, Some(ENTRY_SKILL)),
];
