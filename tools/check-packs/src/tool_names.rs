//! The product's tool names a pack's text may use.
//!
//! check-packs cannot see the product (fyug-product is private), so the names
//! are listed here by hand, from the product's tool design: twelve tools with
//! short verb names, the same on both servers. Add a name only after finding
//! it in the product's tool catalog, and say where it comes from.
//!
//! This file is also compiled into the tests (`tests/skill_support`).

#![allow(dead_code)]

/// The tools the local server lists, all twelve.
pub const TOOLS: &[&str] = &[
    "find", "help", "describe", "check", "install", "open", "read", "edit", "set", "play", "show",
    "keep",
];

/// The tools the hosted server lists before an in-chat player is open.
pub const HOSTED_TOOLS: &[&str] = &["find", "help", "describe", "check", "install", "open"];

/// The tools the in-chat player lists once a piece is open.
pub const PLAYER_TOOLS: &[&str] = &["read", "edit", "set", "play", "show", "keep"];
