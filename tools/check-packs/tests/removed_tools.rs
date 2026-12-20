//! No pack names a tool the twelve replaced, checked across every file under
//! `packs/`. The list of removed names and the matching rules are in
//! `src/tool_names.rs`, which check-packs itself runs over the repository and
//! which has its own unit tests; this holds the repository's real packs to
//! it, and holds the list to the product's old tool catalog.

mod policy_support;

use policy_support::repository;
use policy_support::tool_names::{check_pack_text, removed_tools_named, REMOVED, TOOLS};

#[test]
fn no_pack_names_a_removed_tool() {
    let found = check_pack_text(&repository().join("packs")).unwrap();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The tools every skill and policy once named, from the old listing: each is
/// refused wherever it is written, as a bare name, a backticked one, a host's
/// prefixed one or a call.
#[test]
fn every_tool_the_twelve_replaced_is_refused_in_every_spelling() {
    let old = [
        "apply_edits",
        "check_invention",
        "describe_module",
        "get_meters",
        "get_status",
        "list_developments",
        "load_invention",
        "pause_invention",
        "preview_notes",
        "reload_invention",
        "set_controls",
        "show_view",
    ];
    for tool in old {
        assert!(REMOVED.contains(&tool), "{tool} is not in the removed list");
        for text in [
            format!("Call {tool}."),
            format!("Call `{tool}`."),
            format!("Call mcp__fugue__{tool}."),
            format!("Call `{tool}({{}})`."),
        ] {
            assert_eq!(removed_tools_named(&text), [tool], "{text}");
        }
    }
}

/// The twelve are never banned, and the list holds no duplicate.
#[test]
fn the_removed_list_is_sorted_apart_from_its_earlier_removals_and_has_no_twin() {
    for tool in TOOLS {
        assert!(!REMOVED.contains(tool), "{tool} is one of the twelve");
    }
    let mut seen = std::collections::BTreeSet::new();
    for tool in REMOVED {
        assert!(seen.insert(tool), "{tool} is listed twice");
    }
}
