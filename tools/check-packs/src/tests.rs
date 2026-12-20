use super::*;
use fugue::invention::MAX_KEYWORDS;
use serde_json::json;
use tempfile::TempDir;

fn repository() -> TempDir {
    let root = tempfile::tempdir().expect("temp repository");
    fs::create_dir(root.path().join("packs")).expect("packs directory");
    root
}

fn write_skill(root: &Path, directory: &str, id: &str, entry: &str) {
    write_skill_requiring(root, directory, id, entry, None);
}

fn write_skill_requiring(
    root: &Path,
    directory: &str,
    id: &str,
    entry: &str,
    policies: Option<&[&str]>,
) {
    let pack = root.join("packs").join(directory);
    fs::create_dir_all(&pack).expect("pack directory");
    let mut manifest = json!({
        "id": id,
        "version": "0.1.0",
        "kind": "skill",
        "license": "CC0-1.0",
        "authors": [{"name": "Test Author"}],
        "targets": ["external-agent"],
        "entry": {"skill": entry}
    });
    let mut text =
        "---\nname: test-skill\ndescription: A test skill.\n---\n# Test skill\n".to_string();
    if let Some(policies) = policies {
        manifest["policies"] = json!(policies);
        for policy in policies {
            let id = policy.split('@').next().unwrap_or(policy);
            text.push_str(&format!(
                "\n- Before playing, read [it](policies/{id}.md).\n"
            ));
        }
    }
    fs::write(
        pack.join("fugue.pkg.json"),
        serde_json::to_vec_pretty(&manifest).expect("manifest JSON"),
    )
    .expect("manifest");
    fs::write(pack.join(entry), text).expect("entry");
}

fn write_policy(root: &Path, id: &str, entry: &str, text: &str) {
    let pack = root.join("packs").join(id);
    fs::create_dir_all(&pack).expect("pack directory");
    let manifest = json!({
        "id": id,
        "version": "0.1.0",
        "kind": "policy",
        "license": "CC0-1.0",
        "authors": [{"name": "Test Author"}],
        "targets": ["external-agent"],
        "entry": {"policy": entry}
    });
    fs::write(
        pack.join("fugue.pkg.json"),
        serde_json::to_vec_pretty(&manifest).expect("manifest JSON"),
    )
    .expect("manifest");
    fs::write(pack.join(entry), text).expect("entry");
}

#[test]
fn accepts_a_skill_requiring_a_policy_in_the_repository() {
    let root = repository();
    write_policy(root.path(), "fugue.test.rules", "POLICY.md", "# Rules\n");
    write_skill_requiring(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
        Some(&["fugue.test.rules@^0.1.0"]),
    );
    assert_eq!(check_repository(root.path()).unwrap().packs.len(), 2);
}

#[test]
fn rejects_a_policy_requirement_the_repository_cannot_resolve() {
    let root = repository();
    write_skill_requiring(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
        Some(&["fugue.test.rules@^0.1.0"]),
    );
    let error = check_repository(root.path()).unwrap_err();
    assert!(error.contains("fugue.test.rules"), "{error}");
}

#[test]
fn rejects_a_policy_entry_with_frontmatter() {
    let root = repository();
    write_policy(
        root.path(),
        "fugue.test.rules",
        "POLICY.md",
        "---\nname: rules\n---\n# Rules\n",
    );
    let error = check_repository(root.path()).unwrap_err();
    assert!(error.contains("frontmatter"), "{error}");
}

#[test]
fn a_policy_says_when_to_read_it_in_one_line() {
    let root = repository();
    write_policy(root.path(), "fugue.test.rules", "POLICY.md", "# Rules\n");
    let path = root.path().join("packs/fugue.test.rules/fugue.pkg.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["when"] = json!("When the rules apply.");
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    check_repository(root.path()).expect("one line is accepted");

    manifest["when"] = json!("When the rules\napply.");
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    let error = check_repository(root.path()).unwrap_err();
    assert!(
        error.contains("fugue.test.rules") && error.contains("one line"),
        "{error}"
    );
}

fn set_manifest_field(root: &Path, id: &str, field: &str, value: Value) {
    let path = root.join("packs").join(id).join("fugue.pkg.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest[field] = value;
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
}

#[test]
fn a_policy_names_related_policies_that_exist() {
    let root = repository();
    write_policy(root.path(), "fugue.test.rules", "POLICY.md", "# Rules\n");
    write_policy(root.path(), "fugue.test.more", "POLICY.md", "# More\n");
    set_manifest_field(
        root.path(),
        "fugue.test.rules",
        "related",
        json!(["fugue.test.more"]),
    );
    check_repository(root.path()).expect("an existing policy is accepted");

    set_manifest_field(
        root.path(),
        "fugue.test.rules",
        "related",
        json!(["fugue.test.missing"]),
    );
    let error = check_repository(root.path()).unwrap_err();
    assert!(
        error.contains("fugue.test.rules") && error.contains("fugue.test.missing"),
        "{error}"
    );
}

#[test]
fn a_policy_says_one_short_line_for_the_person() {
    let root = repository();
    write_policy(root.path(), "fugue.test.rules", "POLICY.md", "# Rules\n");
    set_manifest_field(
        root.path(),
        "fugue.test.rules",
        "for_person",
        json!("I kept the levels low so nothing clips."),
    );
    check_repository(root.path()).expect("one short line is accepted");

    set_manifest_field(
        root.path(),
        "fugue.test.rules",
        "for_person",
        json!("a".repeat(policy_help::MAX_FOR_PERSON_CHARS + 1)),
    );
    let error = check_repository(root.path()).unwrap_err();
    assert!(
        error.contains("fugue.test.rules") && error.contains("more than"),
        "{error}"
    );
}

#[test]
fn the_pulse_demos_lock_each_shared_policy_once() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    check_repository(&root).expect("repository packs validate");
    let policies = ["fugue.policy.clean-audio", "fugue.policy.musical-intent"];
    let requirers = ["fugue.demo.pulse-skill", "fugue.demo.pulse-agent"];
    let mut packs = RepositoryPacks::default();
    for id in requirers.iter().chain(&policies) {
        let manifest = pkg::parse_path(root.join("packs").join(id).join("fugue.pkg.json"))
            .expect("pulse manifest");
        packs.0.insert(id.to_string(), manifest);
    }
    let resolved = pkg::resolve_transitive(&requirers.map(|id| format!("{id}@^0.1.0")), &packs)
        .expect("pulse demos resolve");
    for policy in policies {
        let locked: Vec<_> = resolved
            .iter()
            .filter(|package| package.id == policy)
            .collect();
        assert_eq!(locked.len(), 1, "{policy} is locked once");
        let current = packs.0[policy].version.clone();
        assert_eq!(locked[0].version, current);
    }
    for requirer in requirers {
        let package = resolved
            .iter()
            .find(|package| package.id == requirer)
            .unwrap();
        assert_eq!(
            package.dependencies[..2],
            [
                format!("fugue.policy.clean-audio@{}", packs.0[policies[0]].version),
                format!(
                    "fugue.policy.musical-intent@{}",
                    packs.0[policies[1]].version
                )
            ],
            "{requirer} requires the real policies"
        );
    }
    let agent = resolved
        .iter()
        .find(|package| package.id == "fugue.demo.pulse-agent")
        .unwrap();
    assert_eq!(
        agent.dependencies[2..],
        ["fugue.demo.pulse-skill@0.1.1"],
        "the agent composes the pulse skill"
    );
}

#[test]
fn accepts_valid_repository() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
    );
    assert_eq!(check_repository(root.path()).unwrap().packs.len(), 1);
}

#[test]
fn ignores_the_lock_files_a_packages_directory_gathers() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
    );
    for lock in LOCK_FILES {
        fs::write(root.path().join("packs").join(lock), "").expect("lock file");
    }
    assert_eq!(check_repository(root.path()).unwrap().packs.len(), 1);
}

#[test]
fn rejects_manifest_id_that_differs_from_directory() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.directory",
        "fugue.test.other",
        "SKILL.md",
    );
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("must match directory name"));
}

#[test]
fn rejects_manifest_that_fugue_considers_invalid() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
    );
    let manifest = root.path().join("packs/fugue.test.skill/fugue.pkg.json");
    let invalid = fs::read_to_string(&manifest)
        .unwrap()
        .replace("\"0.1.0\"", "\"not-semver\"");
    fs::write(manifest, invalid).unwrap();
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("invalid version"));
}

#[test]
fn rejects_missing_entry() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
    );
    fs::remove_file(root.path().join("packs/fugue.test.skill/SKILL.md")).unwrap();
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("does not exist"));
}

#[test]
fn rejects_entry_that_escapes_package() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
    );
    let manifest = root.path().join("packs/fugue.test.skill/fugue.pkg.json");
    let escaped = fs::read_to_string(&manifest)
        .unwrap()
        .replace("SKILL.md", "../outside.md");
    fs::write(manifest, escaped).unwrap();
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("relative path inside the package"));
}

#[test]
fn rejects_skill_entry_with_wrong_name() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "skill.md",
    );
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("must be a SKILL.md file"));
}

fn write_sample_pack(root: &Path, id: &str, samples_json: &str) {
    let pack = root.join("packs").join(id);
    fs::create_dir_all(pack.join("samples")).expect("pack directories");
    let manifest = json!({
        "id": id,
        "version": "0.1.0",
        "kind": "sample-pack",
        "license": "CC0-1.0",
        "authors": [{"name": "Test Author"}],
        "targets": ["external-agent"],
        "requires": {"capabilities": ["fs:read:samples/"]},
        "entry": {"samples": "samples.json"}
    });
    fs::write(
        pack.join("fugue.pkg.json"),
        serde_json::to_vec_pretty(&manifest).expect("manifest JSON"),
    )
    .expect("manifest");
    fs::write(pack.join("samples.json"), samples_json).expect("entry");
    fs::write(pack.join("samples/pulse.wav"), b"RIFF").expect("sample file");
}

const VALID_SAMPLES: &str = r#"{
    "license": "CC0-1.0",
    "sample_rate": [48000],
    "files": [{ "path": "samples/pulse.wav" }]
}"#;

#[test]
fn accepts_valid_sample_pack() {
    let root = repository();
    write_sample_pack(root.path(), "fugue.test.samples", VALID_SAMPLES);
    assert_eq!(check_repository(root.path()).unwrap().packs.len(), 1);
}

#[test]
fn rejects_sample_pack_entry_failing_schema() {
    let root = repository();
    let invalid = VALID_SAMPLES.replace("[48000]", "[]");
    write_sample_pack(root.path(), "fugue.test.samples", &invalid);
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("sample_rate must declare at least one rate"));
}

#[test]
fn rejects_sample_pack_with_missing_listed_file() {
    let root = repository();
    write_sample_pack(root.path(), "fugue.test.samples", VALID_SAMPLES);
    fs::remove_file(
        root.path()
            .join("packs/fugue.test.samples/samples/pulse.wav"),
    )
    .unwrap();
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("does not exist"));
}

/// One file pinned by hash and size: published with the package, not here.
const PINNED_SAMPLES: &str = r#"{
    "license": "CC0-1.0",
    "sample_rate": [48000],
    "files": [{ "path": "samples/pulse.wav", "size": 4,
                "sha256": "0000000000000000000000000000000000000000000000000000000000000000" }]
}"#;

fn write_pinned_pack(root: &Path, samples_json: &str) -> PathBuf {
    write_sample_pack(root, "fugue.test.pinned", samples_json);
    let pack = root.join("packs/fugue.test.pinned");
    fs::remove_dir_all(pack.join("samples")).unwrap();
    pack
}

#[test]
fn accepts_a_hash_pinned_sample_pack_without_its_audio() {
    let root = repository();
    write_pinned_pack(root.path(), PINNED_SAMPLES);
    assert_eq!(check_repository(root.path()).unwrap().packs.len(), 1);
}

#[test]
fn rejects_a_hash_pinned_sample_pack_whose_audio_is_committed() {
    let root = repository();
    let pack = write_pinned_pack(root.path(), PINNED_SAMPLES);
    fs::create_dir_all(pack.join("samples")).unwrap();
    fs::write(pack.join("samples/pulse.wav"), b"RIFF").unwrap();
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("`samples/pulse.wav` is hash-pinned"));
}

#[test]
fn rejects_a_hash_pinned_sample_pack_with_a_path_a_fetch_cannot_write() {
    let root = repository();
    let unsafe_path = PINNED_SAMPLES.replace("samples/pulse.wav", "samples/D#1.wav");
    write_pinned_pack(root.path(), &unsafe_path);
    let error = check_repository(root.path()).unwrap_err();
    assert!(error.contains("fugue.test.pinned"), "{error}");
    assert!(error.contains("samples/D#1.wav"), "{error}");
}

fn write_development(root: &Path, id: &str, keywords: &[String]) {
    let pack = root.join("packs").join(id);
    fs::create_dir_all(&pack).expect("pack directory");
    let manifest = json!({
        "id": id,
        "version": "0.1.0",
        "kind": "development",
        "license": "CC0-1.0",
        "authors": [{"name": "Test Author"}],
        "targets": ["external-agent"],
        "entry": {"development": "voice.json"}
    });
    let voice = json!({
        "keywords": keywords,
        "modules": [{"id": "osc", "type": "oscillator"}],
        "connections": [],
        "outputs": [{"name": "audio", "from": "osc", "from_port": "audio"}]
    });
    fs::write(pack.join("fugue.pkg.json"), manifest.to_string()).expect("manifest");
    fs::write(pack.join("voice.json"), voice.to_string()).expect("entry");
}

fn words(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("word{n}")).collect()
}

#[test]
fn accepts_a_development_declaring_the_most_keywords() {
    let root = repository();
    write_development(root.path(), "fugue.test.voice", &words(MAX_KEYWORDS));
    assert_eq!(check_repository(root.path()).unwrap().packs.len(), 1);
}

#[test]
fn rejects_a_document_with_more_keywords_than_the_limit() {
    let root = repository();
    write_development(root.path(), "fugue.test.voice", &words(MAX_KEYWORDS + 1));
    let error = check_repository(root.path()).unwrap_err();
    assert!(error.contains("fugue.test.voice"), "{error}");
    assert!(error.contains("voice.json"), "{error}");
    assert!(error.contains("more than the 12"), "{error}");
}

#[test]
fn rejects_a_manifest_with_more_keywords_than_the_limit() {
    let root = repository();
    write_skill(
        root.path(),
        "fugue.test.skill",
        "fugue.test.skill",
        "SKILL.md",
    );
    let manifest = root.path().join("packs/fugue.test.skill/fugue.pkg.json");
    let mut value: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    value["keywords"] = json!(words(MAX_KEYWORDS + 1));
    fs::write(&manifest, value.to_string()).unwrap();
    let error = check_repository(root.path()).unwrap_err();
    assert!(error.contains("fugue.test.skill"), "{error}");
    assert!(error.contains("more than the 12"), "{error}");
}

#[test]
fn rejects_invalid_json_entry() {
    let root = repository();
    let pack = root.path().join("packs/fugue.test.agent");
    fs::create_dir_all(&pack).unwrap();
    fs::write(
        pack.join("fugue.pkg.json"),
        serde_json::to_vec_pretty(&json!({
            "id": "fugue.test.agent",
            "version": "0.1.0",
            "kind": "agent",
            "license": "CC0-1.0",
            "authors": [{"name": "Test Author"}],
            "targets": ["in-graph-agent"],
            "entry": {"definition": "agent.json"}
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(pack.join("agent.json"), "{not-json}").unwrap();
    assert!(check_repository(root.path())
        .unwrap_err()
        .contains("JSON entry"));
}
