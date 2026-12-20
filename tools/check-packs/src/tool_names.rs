//! The product's tool names a pack's text may use.
//!
//! check-packs cannot see the product (fyug-product is private), so the names
//! are listed here by hand, from the product's tool design: twelve tools with
//! short verb names, the same on both servers. Add a name only after finding
//! it in the product's tool catalog, and say where it comes from.
//!
//! The names the twelve replace are listed too ([`REMOVED`]), and no pack's
//! text may name one: check-packs fails on it ([`check_pack_text`]), so a
//! skill or policy cannot point an agent at a tool that is gone.
//!
//! This file is also compiled into the tests (`tests/skill_support`).

#![allow(dead_code)]

use std::fs;
use std::path::Path;

/// The tools the local server lists, all twelve.
pub const TOOLS: &[&str] = &[
    "find", "help", "describe", "check", "install", "open", "read", "edit", "set", "play", "show",
    "keep",
];

/// The tools the hosted server lists before an in-chat player is open.
pub const HOSTED_TOOLS: &[&str] = &["find", "help", "describe", "check", "install", "open"];

/// The tools the in-chat player lists once a piece is open.
pub const PLAYER_TOOLS: &[&str] = &["read", "edit", "set", "play", "show", "keep"];

/// The tools that left the listing. Each is replaced by one of [`TOOLS`], with
/// an operation named in its arguments: the product's tool design maps every
/// one. The tools the product keeps under their own names for its own pages
/// and for developers (`read_example`, `read_document`, `set_focus`,
/// `export_request_log`) are not listed: no pack names them either way.
pub const REMOVED: &[&str] = &[
    "apply_edits",
    "check_invention",
    "create_invention",
    "describe_development",
    "describe_example",
    "describe_module",
    "describe_module_types",
    "describe_piece_view",
    "flush_session",
    "get_control",
    "get_diff",
    "get_focus",
    "get_invention",
    "get_meters",
    "get_notes",
    "get_request",
    "get_status",
    "get_summary",
    "import_score",
    "inspect_invention",
    "install_package",
    "list_changed_controls",
    "list_controls",
    "list_developments",
    "list_examples",
    "list_packages",
    "list_pending_requests",
    "list_pins",
    "load_invention",
    "pause_invention",
    "pin_controls",
    "poll_events",
    "preview_notes",
    "reload_invention",
    "resume_invention",
    "save_invention",
    "set_control",
    "set_controls",
    "show_controls",
    "show_view",
    "stop_invention",
    "unpin_controls",
    "validate_score",
    // Earlier removals.
    "add_module",
    "remove_module",
    "swap_module",
    "connect",
    "disconnect",
    "list_modules",
    "list_connections",
    "show_scope",
    "refresh_status",
];

/// The removed tools that are also `edit` ops, so a paragraph that names
/// `edit` may name them as ops.
const EDIT_OPS: &[&str] = &[
    "add_module",
    "remove_module",
    "swap_module",
    "connect",
    "disconnect",
];

/// Words that are English as well as tool names: these count only as code,
/// in backticks, quoted or called, as in `connect`, "connect" or connect(...).
const ENGLISH: &[&str] = &["connect", "disconnect"];

/// The in-graph agent's own tool ids, a namespace of its own that the
/// product's tools do not share: an agent package's `default_tools`, which the
/// engine shows and never enforces. They are not tool names a person's agent
/// calls, so a pack may list them.
const IN_GRAPH_IDS: &[&str] = &["fugue.set_control"];

/// Whether `paragraph` names `tool`: as a whole word, or, for a word that is
/// English too, only as code. A host's prefix ending in `__`, as in
/// `mcp__fugue__list_modules`, still names the tool.
fn names(paragraph: &str, tool: &str) -> bool {
    let bytes = paragraph.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let in_graph = |at: usize| {
        IN_GRAPH_IDS
            .iter()
            .any(|id| id.ends_with(tool) && paragraph[..at + tool.len()].ends_with(id))
    };
    paragraph.match_indices(tool).any(|(at, _)| {
        let end = at + tool.len();
        let prefixed = paragraph[..at].ends_with("__");
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(end).copied();
        if (!prefixed && before.is_some_and(is_word)) || after.is_some_and(is_word) {
            return false;
        }
        if in_graph(at) {
            return false;
        }
        let quoted = matches!(before, Some(b'`' | b'"' | b'\''));
        !ENGLISH.contains(&tool) || prefixed || quoted || after == Some(b'(')
    })
}

/// Whether `paragraph` names the tool `edit`: as code, in backticks or as a
/// call (`edit {"ops": ...}`), since `edit` is an English word too.
fn names_edit(paragraph: &str) -> bool {
    paragraph.contains("`edit`") || paragraph.contains("`edit {")
}

/// The removed tools `text` names, paragraph by paragraph. A paragraph that
/// names `edit` may name its ops.
pub fn removed_tools_named(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let text = text.replace("\r\n", "\n");
    for paragraph in text.split("\n\n") {
        let ops_allowed = names_edit(paragraph);
        for tool in REMOVED {
            if ops_allowed && EDIT_OPS.contains(tool) {
                continue;
            }
            if names(paragraph, tool) && !found.contains(tool) {
                found.push(*tool);
            }
        }
    }
    found
}

/// Every pack file under `packs` that names a removed tool, as `path names
/// [tools]`. A file that is not text is skipped.
pub fn check_pack_text(packs: &Path) -> Result<Vec<String>, String> {
    fn walk(dir: &Path, root: &Path, found: &mut Vec<String>) -> Result<(), String> {
        let read = |error: std::io::Error| format!("cannot read {}: {error}", dir.display());
        for entry in fs::read_dir(dir).map_err(read)? {
            let path = entry.map_err(read)?.path();
            if path.is_dir() {
                walk(&path, root, found)?;
            } else if let Ok(text) = fs::read_to_string(&path) {
                let tools = removed_tools_named(&text);
                if !tools.is_empty() {
                    let name = path.strip_prefix(root).unwrap_or(&path);
                    found.push(format!("{} names {tools:?}", name.display()));
                }
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(packs, packs, &mut found)?;
    found.sort();
    Ok(found)
}
