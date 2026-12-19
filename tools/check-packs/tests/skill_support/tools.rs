//! The product tool names, commands and links that first-party skills name.
//!
//! check-packs cannot see the product (fyug-product is private), so only the
//! names skills use are listed, by hand: the twelve tool names are the
//! product's tool design (`src/tool_names.rs`), and the commands and the
//! install link are copied from fyug-product main at 12da546e (2026-11-16).
//! Add a name only after finding it there, and say where it comes from.

use serde_json::Value;

use crate::policy_support::tool_names;

/// The tools the local server lists, all twelve.
pub const LOCAL_TOOLS: &[&str] = tool_names::TOOLS;

/// The tools the hosted server lists before an in-chat player is open.
pub const HOSTED_TOOLS: &[&str] = tool_names::HOSTED_TOOLS;

/// The in-chat player's own tools, listed once a piece is open.
pub const PLAYER_TOOLS: &[&str] = tool_names::PLAYER_TOOLS;

/// `fyug` subcommands and the flags skills pass them, from `Command` and its
/// argument structs in `crates/cli/src/cli.rs`.
pub const COMMANDS: &[(&str, &[&str])] = &[("fyug render", &["--out", "--seconds", "--to-end"])];

/// Where to install Fyug: `INSTALL_URL` in `crates/hosted/src/server.rs`.
pub const INSTALL_URL: &str = "https://github.com/Ilusiv-media/fyug#install";

/// Whether `span` is a command line of `COMMANDS` passing only its listed
/// flags, or one of those flags alone.
pub fn is_command(span: &str) -> bool {
    COMMANDS.iter().any(|(command, flags)| {
        let flags_known = |words: &str| {
            words
                .split_whitespace()
                .filter(|word| word.starts_with("--"))
                .all(|flag| flags.contains(&flag))
        };
        match span.strip_prefix(command) {
            Some(rest) => (rest.is_empty() || rest.starts_with(' ')) && flags_known(rest),
            None => flags.contains(&span),
        }
    })
}

/// The values each tool's operation argument takes, from the product's tool
/// design: `read` `what`, `play` and `keep` `do`, `show` `view`, `describe`
/// `kind`.
const OPERATIONS: &[(&str, &str, &[&str])] = &[
    (
        "read",
        "what",
        &[
            "status",
            "document",
            "diff",
            "controls",
            "notes",
            "notes_ahead",
            "levels",
            "requests",
            "events",
            "focus",
        ],
    ),
    ("play", "do", &["pause", "resume"]),
    (
        "keep",
        "do",
        &["save", "flush", "close", "snapshot", "score", "page"],
    ),
    (
        "show",
        "view",
        &[
            "controls",
            "pinned",
            "piano-roll",
            "graph",
            "envelope",
            "audio",
            "scope",
            "meter",
        ],
    ),
    (
        "describe",
        "kind",
        &["module_type", "development", "example", "package"],
    ),
];

/// Whether `span` is a call of one of the twelve tools: its name, a space and
/// a JSON object of arguments (`read {"what":"levels"}`) whose operation, for
/// a tool that has one, is one the product has. A `help` call names a topic
/// the product serves, or none.
pub fn is_call(span: &str) -> bool {
    let Some((tool, arguments)) = span.split_once(' ') else {
        return false;
    };
    if !tool_names::TOOLS.contains(&tool) {
        return false;
    }
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(arguments) else {
        return false;
    };
    for (name, field, allowed) in OPERATIONS {
        if tool == *name {
            let operation = fields.get(*field).and_then(Value::as_str);
            if operation.is_some_and(|operation| !allowed.contains(&operation)) {
                return false;
            }
        }
    }
    match fields.get("topic") {
        Some(topic) if tool == "help" => topic
            .as_str()
            .is_some_and(crate::policy_support::help_topics::is_topic),
        Some(_) => false,
        None => true,
    }
}
