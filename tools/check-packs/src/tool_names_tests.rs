//! Tests of `tool_names`: the twelve, the removed names and how a pack's text
//! is searched for them. Compiled for the checker's own tests only.

use std::fs;

use crate::tool_names::*;

#[test]
fn the_twelve_and_the_removed_names_never_overlap() {
    for tool in TOOLS {
        assert!(!REMOVED.contains(tool), "{tool} is both");
    }
    assert!(HOSTED_TOOLS
        .iter()
        .chain(PLAYER_TOOLS)
        .all(|t| TOOLS.contains(t)));
    assert_eq!(HOSTED_TOOLS.len() + PLAYER_TOOLS.len(), TOOLS.len());
}

#[test]
fn a_removed_tool_is_found_as_a_tool_and_only_then() {
    assert_eq!(
        removed_tools_named("Keep load_invention and get_meters for small changes."),
        ["get_meters", "load_invention"]
    );
    assert_eq!(
        removed_tools_named("Read it with list_connections.\n\nOr `show_scope`."),
        ["list_connections", "show_scope"]
    );
    assert_eq!(removed_tools_named("Call `connect` first."), ["connect"]);
    assert_eq!(
        removed_tools_named("Then disconnect(a, b)."),
        ["disconnect"]
    );
    assert_eq!(
        removed_tools_named("Call mcp__fugue__list_modules or fugue.show_scope."),
        ["list_modules", "show_scope"]
    );
    assert_eq!(
        removed_tools_named("The tool is get_status\r\n\r\nand set_control."),
        ["get_status", "set_control"]
    );
}

#[test]
fn a_longer_name_an_english_word_and_an_in_graph_id_are_not_removed_tools() {
    assert!(removed_tools_named("Use describe_module_by_type or my_get_meters.").is_empty());
    assert!(removed_tools_named("Say what to connect or install.").is_empty());
    assert!(removed_tools_named(r#"{"default_tools": ["fugue.set_control"]}"#).is_empty());
    // Another namespace's name is still a name.
    assert_eq!(removed_tools_named("fugue.get_meters"), ["get_meters"]);
    assert_eq!(
        removed_tools_named("set_control and fugue.set_control"),
        ["set_control"]
    );
}

#[test]
fn the_edit_ops_may_be_named_beside_edit_and_nowhere_else() {
    assert!(removed_tools_named("`edit` takes add_module and `connect` ops.").is_empty());
    assert!(removed_tools_named("Use `edit {\"ops\": []}` with swap_module.").is_empty());
    assert_eq!(removed_tools_named("Then add_module."), ["add_module"]);
    assert_eq!(
        removed_tools_named("`edit` it.\n\nThen add_module."),
        ["add_module"]
    );
    // Only a removed tool beside edit is still found.
    assert_eq!(
        removed_tools_named("`edit` takes add_module; get_meters reads."),
        ["get_meters"]
    );
}

#[test]
fn the_packs_tree_is_scanned_file_by_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    fs::write(dir.path().join("a/b/SKILL.md"), "Call set_controls.").unwrap();
    fs::write(dir.path().join("a/ok.md"), "Call `set`.").unwrap();
    fs::write(dir.path().join("a/sound.wav"), [0xff, 0xfe, 0x00, 0xc3]).unwrap();
    let found = check_pack_text(dir.path()).unwrap();
    assert_eq!(found, [r#"a/b/SKILL.md names ["set_controls"]"#]);
}
