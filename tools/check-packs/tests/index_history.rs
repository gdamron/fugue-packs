//! `check-packs <root> --base <revision>` holds the registry index to the
//! entries it had at that revision: an entry may be joined by others but
//! never removed or edited, and a base that is not a commit fails the check.

mod index_support;

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::json;

const PACK: &str = "fugue.test.history";

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(root)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn set_version(root: &Path, version: &str) {
    let manifest = json!({
        "id": PACK, "version": version, "kind": "policy", "license": "CC0-1.0",
        "authors": [{"name": "Test Author"}], "targets": ["external-agent"],
        "entry": {"policy": "POLICY.md"},
    });
    fs::write(
        root.join("packs").join(PACK).join("fugue.pkg.json"),
        manifest.to_string(),
    )
    .unwrap();
}

fn check(root: &Path, base: &str) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_check-packs"))
        .arg(root)
        .args(["--base", base])
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A repository with one pack at 1.0.0, listed, committed.
fn committed(repo: &Path) {
    let pack = repo.join("packs").join(PACK);
    fs::create_dir_all(&pack).unwrap();
    fs::write(pack.join("POLICY.md"), "# History\n\nKeep every entry.\n").unwrap();
    fs::write(repo.join("index.json"), r#"{"packages":[]}"#).unwrap();
    set_version(repo, "1.0.0");
    index_support::list_every_pack(repo);
    git(repo, &["init", "-q"]);
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", "first"]);
}

#[test]
fn entries_at_the_base_stay_listed_unchanged() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    committed(root);

    // A raised version joins the earlier entry.
    set_version(root, "1.0.1");
    let both = json!({"packages": [
        {"id": PACK, "version": "1.0.0", "source": format!("packs:{PACK}@1.0.0")},
        {"id": PACK, "version": "1.0.1", "source": format!("packs:{PACK}@1.0.1")},
    ]});
    fs::write(root.join("registry/index.json"), both.to_string()).unwrap();
    let (passed, stderr) = check(root, "HEAD");
    assert!(passed, "{stderr}");

    // Listing only the new version drops the base's entry.
    index_support::list_every_pack(root);
    let (passed, stderr) = check(root, "HEAD");
    assert!(!passed);
    assert!(
        stderr.contains(&format!(
            "{PACK}@1.0.0 is listed in registry/index.json at HEAD and gone now"
        )),
        "{stderr}"
    );

    let (passed, stderr) = check(root, "no-such-revision");
    assert!(!passed);
    assert!(stderr.contains("is not a commit"), "{stderr}");
}

#[test]
fn a_base_that_is_not_one_commit_fails_closed() {
    let repo = tempfile::tempdir().unwrap();
    committed(repo.path());
    for base in ["^HEAD", "-HEAD", "", "HEAD..HEAD"] {
        let (passed, stderr) = check(repo.path(), base);
        assert!(!passed, "--base {base:?} passed");
        assert!(stderr.contains("is not a commit"), "{base:?}: {stderr}");
    }
}

#[cfg(unix)]
#[test]
fn a_linked_registry_is_refused_now_and_at_the_base() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    committed(root);
    // Moving the registry behind a link would hide it from the next
    // change's history read, emptying its base.
    fs::rename(root.join("registry"), root.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink("elsewhere", root.join("registry")).unwrap();
    let (passed, stderr) = check(root, "HEAD");
    assert!(!passed);
    assert!(stderr.contains("is a link"), "{stderr}");

    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "linked"]);
    fs::remove_file(root.join("registry")).unwrap();
    fs::rename(root.join("elsewhere"), root.join("registry")).unwrap();
    let (passed, stderr) = check(root, "HEAD");
    assert!(!passed);
    assert!(stderr.contains("is not a plain folder"), "{stderr}");
}

fn registry_of(versions: &[&str]) -> String {
    let packages: Vec<_> = versions
        .iter()
        .map(|v| json!({"id": PACK, "version": v, "source": format!("packs:{PACK}@{v}")}))
        .collect();
    json!({ "packages": packages }).to_string()
}

#[test]
fn an_earlier_version_is_added_only_if_the_bases_history_held_it() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    committed(root);
    // 1.0.0 is held by the base's history but was never listed.
    fs::write(root.join("registry/index.json"), r#"{"packages":[]}"#).unwrap();
    set_version(root, "1.1.0");
    git(root, &["commit", "-qam", "raised, unlisted"]);
    git(root, &["tag", "base"]);
    let base = "base";

    // Listing it later, with the current version, passes.
    fs::write(
        root.join("registry/index.json"),
        registry_of(&["1.0.0", "1.1.0"]),
    )
    .unwrap();
    let (passed, stderr) = check(root, base);
    assert!(passed, "{stderr}");

    // A version held only by a commit after the base (one a squash merge
    // would drop) fails, and so does one no commit held.
    set_version(root, "1.2.0");
    git(root, &["commit", "-qam", "on the branch"]);
    set_version(root, "1.3.0");
    for listed in [
        &["1.0.0", "1.2.0", "1.3.0"][..],
        &["0.9.0", "1.0.0", "1.3.0"][..],
    ] {
        fs::write(root.join("registry/index.json"), registry_of(listed)).unwrap();
        let (passed, stderr) = check(root, base);
        assert!(!passed, "{listed:?}");
        assert!(
            stderr.contains("no commit of the base's history holds this version"),
            "{stderr}"
        );
    }
}
