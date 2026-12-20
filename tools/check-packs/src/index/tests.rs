use super::*;

fn entry(id: &str, version: &str, source: &str) -> Entry {
    Entry {
        id: id.into(),
        version: version.into(),
        source: source.into(),
    }
}

#[test]
fn parses_entries_of_exactly_three_strings() {
    let text = br#"{"packages": [{"id": "fugue.a.b", "version": "1.0.0", "source": "packs:fugue.a.b@1.0.0"}]}"#;
    let entries = parse(text, "index.json").unwrap();
    assert_eq!(
        entries,
        [entry("fugue.a.b", "1.0.0", "packs:fugue.a.b@1.0.0")]
    );

    for bad in [
        r#"{"packages": {}}"#,
        r#"{"packages": [{"id": "fugue.a.b", "version": "1.0.0"}]}"#,
        r#"{"packages": [{"id": "fugue.a.b", "version": 1, "source": "x"}]}"#,
    ] {
        assert!(parse(bad.as_bytes(), "index.json").is_err(), "{bad}");
    }
}

#[test]
fn an_exact_version_is_written_as_semver_writes_it() {
    for good in ["2026.12.0", "0.1.0", "2026.12.0-beta.1"] {
        assert!(exact(good).is_some(), "{good}");
    }
    for bad in [
        "2026.12",
        "=2026.12.0",
        "v2026.12.0",
        "2026.12.0+b1",
        " 2026.12.0",
    ] {
        assert!(exact(bad).is_none(), "{bad}");
    }
}

#[test]
fn kept_entries_may_be_joined_but_never_removed_or_edited() {
    let a = entry("fugue.a.b", "1.0.0", "packs:fugue.a.b@1.0.0");
    let b = entry("fugue.a.b", "1.0.1", "packs:fugue.a.b@1.0.1");
    check_kept(std::slice::from_ref(&a), &[b.clone(), a.clone()], "base").unwrap();

    let removed =
        check_kept(&[a.clone(), b.clone()], std::slice::from_ref(&b), "base").unwrap_err();
    assert!(
        removed.contains("fugue.a.b@1.0.0 is listed in base and gone"),
        "{removed}"
    );

    let edited = entry("fugue.a.b", "1.0.0", "samples:fugue.a.b@1.0.0");
    let changed = check_kept(&[a], &[edited, b], "base").unwrap_err();
    assert!(changed.contains("changes its entry"), "{changed}");
}

#[test]
fn the_root_index_holds_only_listed_sample_packages() {
    let sample = entry("fugue.s.t", "1.0.0", "samples:fugue.s.t@1.0.0");
    let pack = entry("fugue.a.b", "1.0.0", "packs:fugue.a.b@1.0.0");
    let registry = [sample.clone(), pack.clone()];
    check_root(std::slice::from_ref(&sample), &registry).unwrap();
    assert!(check_root(std::slice::from_ref(&pack), &registry)
        .unwrap_err()
        .contains("only `samples:` entries"));
    assert!(check_root(&[sample], &[pack])
        .unwrap_err()
        .contains("is not in registry/index.json"));
}

#[test]
fn a_retired_pack_keeps_its_entries_and_any_other_missing_pack_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let packs = BTreeMap::new();
    let kept = entry(
        "fugue.policy.authoring",
        "2026.11.3",
        "packs:fugue.policy.authoring@2026.11.3",
    );
    check_registry(dir.path(), &packs, &[kept]).unwrap();
    let unknown = entry("fugue.a.b", "1.0.0", "packs:fugue.a.b@1.0.0");
    assert!(check_registry(dir.path(), &packs, &[unknown])
        .unwrap_err()
        .contains("names a pack this repository does not hold"));
}

#[test]
fn a_retired_pack_that_comes_back_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let pack = dir.path().join("fugue.policy.authoring");
    fs::create_dir_all(&pack).unwrap();
    fs::write(pack.join("POLICY.md"), "# Authoring\n").unwrap();
    fs::write(
        pack.join("fugue.pkg.json"),
        r#"{"id": "fugue.policy.authoring", "version": "2026.12.9", "kind": "policy",
            "license": "MIT", "authors": [{"name": "A"}], "targets": ["external-agent"],
            "entry": {"policy": "POLICY.md"}}"#,
    )
    .unwrap();
    let manifest = fugue::pkg::parse_path(pack.join("fugue.pkg.json")).unwrap();
    let packs = BTreeMap::from([(manifest.id.clone(), manifest)]);
    let listed = entry(
        "fugue.policy.authoring",
        "2026.12.9",
        "packs:fugue.policy.authoring@2026.12.9",
    );
    assert!(check_registry(dir.path(), &packs, &[listed])
        .unwrap_err()
        .contains("is retired"));
}
