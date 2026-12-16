//! Files as they were at an earlier revision of the repository, read with
//! git, so the index can be held to what it listed before.

use std::path::Path;
use std::process::Command;

/// The contents of `name` (relative to `root`, `/`-separated) at revision
/// `base`, or `None` when neither it nor any folder on its path existed
/// there. Fails closed: when `base` is not one commit of the repository at
/// `root`, when something other than a folder stood on the path or other
/// than a plain file at it (a link could hide the file from this read), or
/// when git cannot read what it lists, so a failure never passes as "empty".
pub(crate) fn file_at(root: &Path, base: &str, name: &str) -> Result<Option<Vec<u8>>, String> {
    let commit = commit(root, base)?;
    let segments: Vec<&str> = name.split('/').collect();
    for depth in 1..=segments.len() {
        let path = segments[..depth].join("/");
        let Some((mode, kind, object)) = entry(root, &commit, &path)? else {
            return Ok(None);
        };
        let last = depth == segments.len();
        let expected = if last {
            matches!(mode.as_str(), "100644" | "100755") && kind == "blob"
        } else {
            mode == "040000" && kind == "tree"
        };
        if !expected {
            return Err(format!(
                "{path} at {base} is not a plain {} (mode {mode}); the index there cannot be read",
                if last { "file" } else { "folder" }
            ));
        }
        if last {
            return git(root, &["cat-file", "blob", &object])
                .map(Some)
                .map_err(|error| format!("cannot read {name} at {base}: {error}"));
        }
    }
    unreachable!("a name has at least one segment")
}

/// Whether a commit in the history of `base` that changed the pack `id`
/// holds `version` of it (its `packs/<id>/fugue.pkg.json` names that id and
/// version). The base's history is what a merged change keeps, squashed or
/// not, and the walk is the publisher's: every commit that changed the
/// pack's folder, following every merge parent.
pub(crate) fn version_committed(
    root: &Path,
    base: &str,
    id: &str,
    version: &str,
) -> Result<bool, String> {
    let base = commit(root, base)?;
    let folder = format!("packs/{id}");
    let commits = git(
        root,
        &[
            "rev-list",
            "--full-history",
            &base,
            "--",
            &format!("./{folder}"),
        ],
    )
    .map_err(|error| format!("cannot read the history of {folder}: {error}"))?;
    for commit in String::from_utf8_lossy(&commits).split_whitespace() {
        let object = format!("{commit}:./{folder}/fugue.pkg.json");
        let Ok(bytes) = git(root, &["cat-file", "blob", &object]) else {
            continue; // no manifest in this commit
        };
        let named = serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .map(|value| (value.get("id").cloned(), value.get("version").cloned()));
        if named == Some((Some(id.into()), Some(version.into()))) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The one full commit id `base` names.
fn commit(root: &Path, base: &str) -> Result<String, String> {
    let not_a_commit = || {
        format!(
            "`{base}` is not a commit of the repository at {}",
            root.display()
        )
    };
    if base.is_empty() || base.starts_with(['-', '^']) {
        return Err(not_a_commit());
    }
    let out = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{base}^{{commit}}"),
        ],
    )
    .map_err(|_| not_a_commit())?;
    let id = String::from_utf8(out).map_err(|_| not_a_commit())?;
    let id = id.trim();
    let hex = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    if matches!(id.len(), 40 | 64) && hex(id) {
        Ok(id.to_string())
    } else {
        Err(not_a_commit())
    }
}

/// The tree entry at `path` of `commit` (relative to `root`): its mode, type
/// and object, or `None` when the commit has nothing there.
fn entry(
    root: &Path,
    commit: &str,
    path: &str,
) -> Result<Option<(String, String, String)>, String> {
    // A `./`-relative path names it from `root`, wherever the repository's
    // top level is; the listing names only that path.
    let out = git(root, &["ls-tree", "-z", commit, "--", &format!("./{path}")])
        .map_err(|error| format!("cannot list {path} at {commit}: {error}"))?;
    let listing = String::from_utf8(out).map_err(|_| format!("cannot list {path} at {commit}"))?;
    let mut entries = listing.split('\0').filter(|line| !line.is_empty());
    let Some(line) = entries.next() else {
        return Ok(None);
    };
    let (meta, _) = line
        .split_once('\t')
        .ok_or_else(|| format!("cannot read the listing of {path} at {commit}"))?;
    let mut fields = meta.split(' ');
    match (fields.next(), fields.next(), fields.next(), entries.next()) {
        (Some(mode), Some(kind), Some(object), None) => {
            Ok(Some((mode.into(), kind.into(), object.into())))
        }
        _ => Err(format!("cannot read the listing of {path} at {commit}")),
    }
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}
