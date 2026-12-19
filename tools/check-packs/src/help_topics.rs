//! The `help` topic ids a skill may point at.
//!
//! check-packs cannot see the product (fyug-product is private), so the ids
//! are listed here by hand, from the product's design for `help`: one topic
//! for each tool, the product topics about working the tools, and one for
//! each craft policy in this repository (its package id without
//! `fugue.policy.`). A skill points at a topic as `help {"topic": "<id>"}`,
//! or `<id>/<section>` for one section. Add an id only after finding it in
//! the product's topics, and say where it comes from.
//!
//! This file is also compiled into the tests (`tests/skill_support`).

#![allow(dead_code)]

/// The topic ids the product serves about the tools and how to work them,
/// from `crates/answers/help/` in fyug-product.
pub const PRODUCT_TOPICS: &[&str] = &[
    // One for each tool that takes arguments.
    "find",
    "describe",
    "check",
    "install",
    "open",
    "read",
    "edit",
    "set",
    "play",
    "show",
    "keep",
    // How to work.
    "first-piece",
    "documents",
    "controls",
    "starting-values",
    "timing",
    "revisions",
    "recovery",
    "person-plays",
    "views",
    "scores",
    "files",
    "player",
    "surfaces",
];

/// The topics this repository's craft policies serve: each policy pack's
/// id after `fugue.policy.`.
pub const CRAFT_TOPICS: &[&str] = &[
    "clean-audio",
    "harmony",
    "listening",
    "musical-intent",
    "rhythm",
    "theory",
];

/// Whether `address` names a topic, or a section of one (`topic/section`).
pub fn is_topic(address: &str) -> bool {
    let topic = address.split('/').next().unwrap_or_default();
    PRODUCT_TOPICS.contains(&topic) || CRAFT_TOPICS.contains(&topic)
}
