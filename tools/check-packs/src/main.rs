use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Component, Path, PathBuf};

use fugue::invention::Invention;
use fugue::pkg::{self, sample_pack, EntrySpec, PackageManifest, PackageProvider};
use semver::Version;
use serde_json::Value;

mod help_topics;
mod history;
mod index;
mod policy_help;
mod policy_when;
mod size_caps;
mod sizes;
mod skill_links;
mod tool_names;
#[cfg(test)]
mod tool_names_tests;

const USAGE: &str = "usage: check-packs [repository-root] [--base <git revision>]
       check-packs --sizes [repository-root]

--sizes prints every policy and skill with its size, its cap and what is left,
and checks nothing else. example: check-packs --sizes .";

fn main() {
    let mut args: Vec<String> = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let show_sizes = args.iter().any(|arg| arg == "--sizes");
    args.retain(|arg| arg != "--sizes");
    let (root, base) = match arguments(args.into_iter()) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            std::process::exit(2);
        }
    };

    if show_sizes {
        match sizes::rows(&root) {
            Ok(rows) => print!("{}", sizes::table(&rows)),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }

    let checked = check_repository(&root).and_then(|checked| {
        index::check_indexes(&root, &checked.packs, base.as_deref()).map(|()| checked)
    });
    match checked {
        Ok(checked) => {
            for warning in &checked.warnings {
                eprintln!("warning: {warning}");
            }
            println!("validated {} pack manifests", checked.packs.len());
        }
        Err(error) => {
            eprintln!("pack check failed: {error}");
            std::process::exit(1);
        }
    }
}

/// The repository root (default `.`) and, with `--base <revision>`, the
/// revision whose index entries must all still be listed, unchanged.
fn arguments(args: impl Iterator<Item = String>) -> Result<(PathBuf, Option<String>), String> {
    let (mut root, mut base) = (None, None);
    let mut args = args;
    while let Some(arg) = args.next() {
        if arg == "--base" {
            let revision = args.next().ok_or("--base needs a revision")?;
            if base.replace(revision).is_some() {
                return Err("--base is given twice".into());
            }
        } else if let Some(revision) = arg.strip_prefix("--base=") {
            if base.replace(revision.to_string()).is_some() {
                return Err("--base is given twice".into());
            }
        } else if root.is_none() && !arg.starts_with("--") {
            root = Some(PathBuf::from(arg));
        } else {
            return Err(format!("unexpected argument `{arg}`"));
        }
    }
    Ok((root.unwrap_or_else(|| ".".into()), base))
}

/// The lock files readers and the installer of a packages directory hold
/// while they work in it; the resolver leaves them in `packs/` when
/// `FUGUE_PACKS_DIR` points there.
const LOCK_FILES: [&str; 2] = [".catalog.lock", ".install.lock"];

/// A repository that passed: how many packs it holds, and problems worth
/// fixing that do not fail the check.
#[derive(Debug)]
struct Checked {
    packs: BTreeMap<String, PackageManifest>,
    warnings: Vec<String>,
}

fn check_repository(root: &Path) -> Result<Checked, String> {
    let packs_dir = root.join("packs");
    let mut directories = fs::read_dir(&packs_dir)
        .map_err(|error| format!("cannot read {}: {error}", packs_dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("cannot enumerate {}: {error}", packs_dir.display()))?;
    directories.sort_by_key(|entry| entry.file_name());

    let mut packs = RepositoryPacks::default();
    let mut raw_manifests = BTreeMap::new();
    let mut warnings = Vec::new();
    for directory in directories {
        // Readers of a packages directory (this check's agent resolution
        // among them) and installers lock these files; they are not packs.
        if LOCK_FILES.iter().any(|lock| directory.file_name() == *lock) {
            continue;
        }
        let file_type = directory
            .file_type()
            .map_err(|error| format!("cannot inspect {}: {error}", directory.path().display()))?;
        if !file_type.is_dir() {
            return Err(format!(
                "{} must contain only package directories",
                packs_dir.display()
            ));
        }

        let pack_root = directory.path();
        let manifest_path = pack_root.join("fugue.pkg.json");
        let manifest = pkg::parse_path(&manifest_path)
            .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
        let directory_name = directory.file_name();
        let directory_name = directory_name.to_string_lossy();
        if manifest.id != directory_name {
            return Err(format!(
                "{}: manifest id `{}` must match directory name `{directory_name}`",
                manifest_path.display(),
                manifest.id
            ));
        }
        raw_manifests.insert(
            manifest.id.clone(),
            check_policy_fields(&manifest_path, &manifest)?,
        );
        warnings.extend(check_entry(&pack_root, &manifest)?);
        if packs.0.insert(manifest.id.clone(), manifest).is_some() {
            return Err(format!("duplicate package id `{directory_name}`"));
        }
    }

    if packs.0.is_empty() {
        return Err("packs directory contains no packages".to_string());
    }
    check_related(&packs.0, &raw_manifests)?;
    let named = tool_names::check_pack_text(&packs_dir)?;
    if !named.is_empty() {
        return Err(format!(
            "a pack names a tool the twelve replaced (see `tool_names::REMOVED`): {}",
            named.join("; ")
        ));
    }
    for manifest in packs.0.values() {
        pkg::resolve_package(manifest, &packs).map_err(|error| {
            format!("{}: cannot resolve its requirements: {error}", manifest.id)
        })?;
        if matches!(manifest.entry, EntrySpec::Agent { .. }) {
            pkg::resolve_agent_package(&packs_dir.join(&manifest.id), &packs_dir)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(Checked {
        packs: packs.0,
        warnings,
    })
}

/// The repository's own packs, keyed by id, as a resolution source: every
/// `deps`, `policies` and `skills` requirement must resolve within the
/// repository.
#[derive(Default)]
struct RepositoryPacks(BTreeMap<String, PackageManifest>);

impl PackageProvider for RepositoryPacks {
    type Acquired = ();

    fn available_versions(&self, id: &str) -> Result<Vec<Version>, Box<dyn Error>> {
        self.0
            .get(id)
            .map(|manifest| Version::parse(&manifest.version).map(|version| vec![version]))
            .transpose()
            .map(Option::unwrap_or_default)
            .map_err(Into::into)
    }

    fn acquire(
        &self,
        id: &str,
        _version: &Version,
    ) -> Result<(PackageManifest, ()), Box<dyn Error>> {
        let manifest = self.0.get(id).ok_or_else(|| format!("no pack `{id}`"))?;
        Ok((manifest.clone(), ()))
    }
}

/// Check a pack's entry, returning warnings that do not fail the check.
fn check_entry(pack_root: &Path, manifest: &PackageManifest) -> Result<Vec<String>, String> {
    let entry = manifest.entry.path();
    let relative = Path::new(entry);
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!(
            "{}: entry `{entry}` must be a relative path inside the package",
            manifest.id
        ));
    }

    let entry_path = pack_root.join(relative);
    let canonical_root = pack_root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", pack_root.display()))?;
    let canonical_entry = entry_path.canonicalize().map_err(|error| {
        format!(
            "{}: entry `{}` does not exist or cannot be read: {error}",
            manifest.id,
            entry_path.display()
        )
    })?;
    if !canonical_entry.starts_with(&canonical_root) || !canonical_entry.is_file() {
        return Err(format!(
            "{}: entry `{}` must be a file inside the package",
            manifest.id,
            entry_path.display()
        ));
    }
    if canonical_entry
        .extension()
        .and_then(|extension| extension.to_str())
        == Some("json")
    {
        let bytes = fs::read(&canonical_entry)
            .map_err(|error| format!("cannot read {}: {error}", entry_path.display()))?;
        serde_json::from_slice::<Value>(&bytes).map_err(|error| {
            format!(
                "{}: JSON entry `{}` is invalid: {error}",
                manifest.id,
                entry_path.display()
            )
        })?;
        if matches!(
            manifest.entry,
            EntrySpec::Development { .. } | EntrySpec::Invention { .. }
        ) {
            check_document(&bytes, manifest, entry)?;
        }
    }
    if matches!(manifest.entry, EntrySpec::SamplePack { .. }) {
        check_sample_pack_entry(pack_root, &canonical_root, &canonical_entry, manifest)?;
    }
    if matches!(manifest.entry, EntrySpec::Agent { .. }) {
        pkg::check_agent_package(pack_root, manifest)
            .map_err(|error| format!("{}: {error}", manifest.id))?;
    }
    if matches!(manifest.entry, EntrySpec::Policy { .. }) {
        pkg::check_policy_entry(pack_root, manifest)
            .map_err(|error| format!("{}: {error}", manifest.id))?;
    }
    if matches!(manifest.entry, EntrySpec::Skill { .. }) {
        let checked = pkg::check_skill_package(pack_root, manifest)
            .map_err(|error| format!("{}: {error}", manifest.id))?;
        check_policy_links(&checked.entry, manifest)?;
        return Ok(checked
            .warnings
            .iter()
            .map(|warning| format!("{}: {warning}", manifest.id))
            .collect());
    }
    Ok(Vec::new())
}

/// A development's or an invention's entry reads as an engine document, so
/// what it declares about itself, its `keywords` among them (at most
/// [`fugue::invention::MAX_KEYWORDS`]), is held to the engine's rules.
fn check_document(bytes: &[u8], manifest: &PackageManifest, entry: &str) -> Result<(), String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| format!("{}: entry `{entry}` is not UTF-8: {error}", manifest.id))?;
    Invention::from_json(text)
        .map(|_| ())
        .map_err(|error| format!("{}: entry `{entry}`: {error}", manifest.id))
}

/// What a policy declares about itself that the engine does not read: its
/// one line on when to read it (see `policy_when`) and its one line for the
/// person (see `policy_help`). Returns the manifest as written, for the
/// checks that need the whole repository.
fn check_policy_fields(manifest_path: &Path, manifest: &PackageManifest) -> Result<Value, String> {
    let bytes = fs::read(manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let raw: Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let is_policy = matches!(manifest.entry, EntrySpec::Policy { .. });
    let problem = policy_when::problem(&raw, is_policy)
        .or_else(|| policy_help::for_person_problem(&raw, is_policy));
    match problem {
        Some(why) => Err(format!("{}: {why}", manifest.id)),
        None => Ok(raw),
    }
}

/// Each policy's `related` names other policies of this repository (see
/// `policy_help`).
fn check_related(
    packs: &BTreeMap<String, PackageManifest>,
    raw_manifests: &BTreeMap<String, Value>,
) -> Result<(), String> {
    let policies: BTreeSet<String> = packs
        .values()
        .filter(|manifest| matches!(manifest.entry, EntrySpec::Policy { .. }))
        .map(|manifest| manifest.id.clone())
        .collect();
    for (id, raw) in raw_manifests {
        let is_policy = policies.contains(id);
        policy_help::related(raw, id, is_policy, &policies)
            .map_err(|why| format!("{id}: {why}"))?;
    }
    Ok(())
}

/// A skill links each policy its manifest requires, and no other, each in a
/// sentence that says when to open it (see `skill_links`).
fn check_policy_links(entry: &Path, manifest: &PackageManifest) -> Result<(), String> {
    let text = fs::read_to_string(entry)
        .map_err(|error| format!("cannot read {}: {error}", entry.display()))?;
    let required: Vec<String> = manifest
        .policies
        .iter()
        .flatten()
        .map(|policy| policy.split('@').next().unwrap_or_default().to_string())
        .collect();
    let mut problems = skill_links::problems(&text, &required);
    if manifest.targets.contains(&pkg::Target::InGraphAgent) && skill_links::points_at_help(&text) {
        problems.push(
            "targets in-graph-agent but points at help topics, which an in-graph agent \
             (with no help tool) cannot follow: target external-agent only"
                .to_string(),
        );
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("{}: {}", manifest.id, problems.join("; ")))
}

fn check_sample_pack_entry(
    pack_root: &Path,
    canonical_root: &Path,
    entry_path: &Path,
    manifest: &PackageManifest,
) -> Result<(), String> {
    let samples = sample_pack::parse_path(entry_path)
        .map_err(|error| format!("{}: {}: {error}", manifest.id, entry_path.display()))?;
    // A hash-pinned pack is published as its own package and downloaded
    // from wherever that package is served; its audio lives there and never
    // in this repository.
    if sample_pack::pinned::pinned(&samples) {
        sample_pack::pinned::check(&samples, manifest.entry.path())
            .map_err(|error| format!("{}: {error}", manifest.id))?;
        if let Some(file) = samples
            .files
            .iter()
            .find(|file| pack_root.join(&file.path).exists())
        {
            return Err(format!(
                "{}: sample `{}` is hash-pinned and published with the package; it must not be in the repository",
                manifest.id, file.path
            ));
        }
        return Ok(());
    }
    for file in &samples.files {
        let file_path = pack_root.join(&file.path);
        let canonical_file = file_path.canonicalize().map_err(|error| {
            format!(
                "{}: sample `{}` does not exist or cannot be read: {error}",
                manifest.id, file.path
            )
        })?;
        if !canonical_file.starts_with(canonical_root) || !canonical_file.is_file() {
            return Err(format!(
                "{}: sample `{}` must be a file inside the package",
                manifest.id, file.path
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
