//! The registry index: what `fyug install <id>@<version>` can fetch.
//!
//! `registry/index.json` is the index as it is edited and reviewed; it is
//! published to `https://assets.fyug.fm/index.json`. It holds a `packages`
//! array of entries, each exactly `{"id", "version", "source"}`, where the
//! source names the entry's own package: `samples:<id>@<version>` for a
//! sample package (a pack with a `tools/sample-sets/<id>.json` descriptor,
//! published from its recordings) and `packs:<id>@<version>` for any other
//! pack (published from its files here).
//!
//! An entry is permanent once published, so the index only grows: every pack
//! at its current version has an entry, earlier versions keep theirs, and
//! [`check_kept`] refuses a change that removes or edits an entry of the
//! base revision.
//!
//! The root `index.json` is read by fyug releases that look the index up on
//! GitHub. Those releases cannot install a `packs:` source and resolve any
//! id the index lists from it, so the root file holds only `samples:`
//! entries the registry index also lists.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use fugue::pkg::{PackageKind, PackageManifest};
use semver::Version;
use serde_json::Value;

use crate::history;

/// The index as it is edited and published.
pub(crate) const REGISTRY: &str = "registry/index.json";
/// The index fyug releases read from GitHub.
pub(crate) const ROOT: &str = "index.json";

/// The packs retired from this repository. A retired pack has no files here
/// but its entries stay, since an entry is permanent and a piece pinned to one
/// of its versions still installs; it gets no new version.
pub(crate) const RETIRED: &[&str] = &[
    "fugue.policy.authoring",
    "fugue.policy.files",
    "fugue.policy.player",
    "fugue.policy.surfaces",
];

const PACKS: &str = "packs:";
const SAMPLES: &str = "samples:";
const KEYS: [&str; 3] = ["id", "version", "source"];

/// One index entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Entry {
    id: String,
    version: String,
    source: String,
}

impl Entry {
    fn named(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
}

/// Checks both index files against the repository's packs and, given a
/// `base` revision, against their contents at that revision.
pub(crate) fn check_indexes(
    root: &Path,
    packs: &BTreeMap<String, PackageManifest>,
    base: Option<&str>,
) -> Result<(), String> {
    let registry = read(root, REGISTRY)?;
    let held = read(root, ROOT)?;
    check_registry(root, packs, &registry)?;
    check_root(&held, &registry)?;
    if let Some(base) = base {
        for (name, now) in [(REGISTRY, &registry), (ROOT, &held)] {
            let before = match history::file_at(root, base, name)? {
                Some(bytes) => parse(&bytes, &format!("{name} at {base}"))?,
                None => Vec::new(),
            };
            check_kept(&before, now, &format!("{name} at {base}"))?;
            if name == REGISTRY {
                check_added_were_held(root, base, packs, &before, now)?;
            }
        }
    }
    Ok(())
}

/// An entry added for a version other than the pack's current one must be a
/// version a commit of the base's history held: it is published from that
/// commit's files, and once listed it can never be removed.
fn check_added_were_held(
    root: &Path,
    base: &str,
    packs: &BTreeMap<String, PackageManifest>,
    before: &[Entry],
    now: &[Entry],
) -> Result<(), String> {
    for entry in now.iter().filter(|entry| !before.contains(entry)) {
        let current = packs
            .get(&entry.id)
            .map(|manifest| manifest.version.as_str());
        if current != Some(entry.version.as_str())
            && !history::version_committed(root, base, &entry.id, &entry.version)?
        {
            return Err(format!(
                "{REGISTRY}: {}: no commit of the base's history holds this version of the pack, so it could never be published",
                entry.named()
            ));
        }
    }
    Ok(())
}

fn read(root: &Path, name: &str) -> Result<Vec<Entry>, String> {
    // A link could point the check at one file and the history read (which
    // does not follow links) at nothing, emptying the next change's base.
    let mut on_path = root.to_path_buf();
    for segment in name.split('/') {
        on_path.push(segment);
        if fs::symlink_metadata(&on_path).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(format!(
                "{name}: {} is a link; the index is a plain file",
                on_path.display()
            ));
        }
    }
    let path = root.join(name);
    let bytes =
        fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse(&bytes, name)
}

/// The entries of an index file, each exactly an id, a version and a source.
pub(crate) fn parse(bytes: &[u8], name: &str) -> Result<Vec<Entry>, String> {
    let index: Value = serde_json::from_slice(bytes)
        .map_err(|error| format!("{name} is not valid JSON: {error}"))?;
    let Some(packages) = index.get("packages").and_then(Value::as_array) else {
        return Err(format!("{name} must contain a top-level `packages` array"));
    };
    packages
        .iter()
        .enumerate()
        .map(|(n, entry)| {
            let fields = entry
                .as_object()
                .filter(|fields| fields.len() == KEYS.len())
                .and_then(|fields| {
                    let text = |key| fields.get(key).and_then(Value::as_str).map(str::to_string);
                    Some(Entry {
                        id: text("id")?,
                        version: text("version")?,
                        source: text("source")?,
                    })
                });
            fields.ok_or_else(|| {
                format!("{name} packages[{n}] must be exactly a string id, version and source")
            })
        })
        .collect()
}

/// The registry index lists every pack at its current version, never the
/// same version twice, and nothing the repository does not describe, except
/// the entries of a retired pack.
fn check_registry(
    root: &Path,
    packs: &BTreeMap<String, PackageManifest>,
    entries: &[Entry],
) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let named = entry.named();
        let refuse = |why: String| Err(format!("{REGISTRY}: {named}: {why}"));
        if !seen.insert((&entry.id, &entry.version)) {
            return refuse("is listed twice".into());
        }
        if !is_package_id(&entry.id) {
            return refuse("is not a package id".into());
        }
        let Some(version) = exact(&entry.version) else {
            return refuse(format!(
                "`{}` is not an exact version (three numbers, no range or build)",
                entry.version
            ));
        };
        let sample_package = is_sample_package(root, &entry.id);
        let prefix = if sample_package { SAMPLES } else { PACKS };
        let wanted = format!("{prefix}{named}");
        if entry.source != wanted {
            return refuse(format!(
                "source `{}` must be `{wanted}`, the entry's own package{}",
                entry.source,
                if sample_package {
                    " (it is a sample package)"
                } else {
                    ""
                }
            ));
        }
        match packs.get(&entry.id) {
            Some(manifest) => {
                // A sample pack whose audio is in this repository (the demo
                // kits) is published as `packs:`; only a descriptor's pack is
                // published apart, as `samples:`.
                if sample_package && manifest.kind != PackageKind::SamplePack {
                    return refuse(
                        "has a sample-set descriptor but its pack is not a sample-pack".into(),
                    );
                }
                let current = Version::parse(&manifest.version)
                    .map_err(|error| format!("{}: {error}", entry.id))?;
                if version > current {
                    return refuse(format!("is newer than the repository's version, {current}"));
                }
            }
            None if RETIRED.contains(&entry.id.as_str()) => {}
            None => return refuse("names a pack this repository does not hold".into()),
        }
    }
    for id in RETIRED {
        if packs.contains_key(*id) {
            return Err(format!(
                "{REGISTRY}: {id} is retired (its entries stay) but this repository holds it again"
            ));
        }
    }
    for manifest in packs.values() {
        let listed = entries
            .iter()
            .any(|entry| entry.id == manifest.id && entry.version == manifest.version);
        if !listed {
            return Err(format!(
                "{REGISTRY}: {}@{} has no entry; add one for the pack's current version",
                manifest.id, manifest.version
            ));
        }
    }
    Ok(())
}

/// The root index holds only sample package entries the registry lists.
fn check_root(held: &[Entry], registry: &[Entry]) -> Result<(), String> {
    for entry in held {
        if !entry.source.starts_with(SAMPLES) {
            return Err(format!(
                "{ROOT}: {}: only `{SAMPLES}` entries belong here; fyug releases that read \
                 this file cannot install `{}`",
                entry.named(),
                entry.source
            ));
        }
        if !registry.contains(entry) {
            return Err(format!(
                "{ROOT}: {}: is not in {REGISTRY} as it is here",
                entry.named()
            ));
        }
    }
    Ok(())
}

/// Every entry of `before` is still in `now`, unchanged.
pub(crate) fn check_kept(before: &[Entry], now: &[Entry], was: &str) -> Result<(), String> {
    for entry in before {
        if now.contains(entry) {
            continue;
        }
        let edited = now
            .iter()
            .find(|other| other.id == entry.id && other.version == entry.version);
        return Err(match edited {
            Some(other) => format!(
                "{} changes its entry in {was}: source `{}` became `{}`; an entry never \
                 changes, so a fix is a new version",
                entry.named(),
                entry.source,
                other.source
            ),
            None => format!(
                "{} is listed in {was} and gone now; an entry is never removed",
                entry.named()
            ),
        });
    }
    Ok(())
}

/// A version as a manifest writes it: SemVer, no build metadata, nothing
/// around it.
fn exact(text: &str) -> Option<Version> {
    Version::parse(text)
        .ok()
        .filter(|version| version.build.is_empty() && version.to_string() == text)
}

/// Core's package id rule: lowercase ASCII, at least three dot-separated
/// parts, each starting with a letter or digit and holding only letters,
/// digits, `_` and `-`.
fn is_package_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 3
        && parts.iter().all(|part| {
            part.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && part.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                })
        })
}

/// Whether `id` is published as a sample package, from recordings named by
/// its descriptor rather than from files in this repository.
fn is_sample_package(root: &Path, id: &str) -> bool {
    root.join("tools/sample-sets")
        .join(format!("{id}.json"))
        .is_file()
}

#[cfg(test)]
mod tests;
