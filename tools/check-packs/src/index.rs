//! The registry index: `index.json` holds a `packages` array. An entry whose
//! `source` starts with `samples:` names a sample pack served apart from the
//! repository, as `samples:<id>@<version>`. It must name its own entry's
//! package, and the repository must hold that sample pack at that version, so
//! the index never points at a package this repository does not describe.

use std::fs;
use std::path::Path;

use serde_json::Value;

const SAMPLES: &str = "samples:";

pub(crate) fn check_index(root: &Path) -> Result<(), String> {
    let path = root.join("index.json");
    let bytes =
        fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let index: Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("{} is not valid JSON: {error}", path.display()))?;
    let Some(entries) = index.get("packages").and_then(Value::as_array) else {
        return Err(format!(
            "{} must contain a top-level `packages` array",
            path.display()
        ));
    };
    for (n, entry) in entries.iter().enumerate() {
        let source = entry.get("source").and_then(Value::as_str);
        if let Some(named) = source.and_then(|source| source.strip_prefix(SAMPLES)) {
            check_sample_entry(root, entry, named)
                .map_err(|error| format!("index.json packages[{n}]: {error}"))?;
        }
    }
    Ok(())
}

fn check_sample_entry(root: &Path, entry: &Value, named: &str) -> Result<(), String> {
    let field = |name: &str| {
        entry
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("`{name}` must be a string"))
    };
    let (id, version) = (field("id")?, field("version")?);
    if named != format!("{id}@{version}") {
        return Err(format!(
            "source `{SAMPLES}{named}` must be `{SAMPLES}{id}@{version}`, the entry's own package"
        ));
    }
    let manifest = root.join("packs").join(id).join("fugue.pkg.json");
    let held: Value = fs::read(&manifest)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(|| format!("{id} is not a package in this repository"))?;
    if held.get("kind").and_then(Value::as_str) != Some("sample-pack") {
        return Err(format!("{id} is not a sample pack in this repository"));
    }
    match held.get("version").and_then(Value::as_str) {
        Some(current) if current == version => Ok(()),
        current => Err(format!(
            "{id}@{version} is not the repository's version ({})",
            current.unwrap_or("none")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repository(kind: &str, entry: Value) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let pack = root.path().join("packs/fugue.test.samples");
        fs::create_dir_all(&pack).unwrap();
        let manifest = json!({ "id": "fugue.test.samples", "version": "2026.1.0", "kind": kind });
        fs::write(pack.join("fugue.pkg.json"), manifest.to_string()).unwrap();
        let index = json!({ "packages": [entry] });
        fs::write(root.path().join("index.json"), index.to_string()).unwrap();
        root
    }

    fn entry(id: &str, version: &str, source: &str) -> Value {
        json!({ "id": id, "version": version, "source": source })
    }

    fn refusal(kind: &str, entry: Value) -> String {
        check_index(repository(kind, entry).path()).unwrap_err()
    }

    #[test]
    fn accepts_a_sample_pack_at_its_version() {
        let entry = entry(
            "fugue.test.samples",
            "2026.1.0",
            "samples:fugue.test.samples@2026.1.0",
        );
        check_index(repository("sample-pack", entry).path()).unwrap();
    }

    #[test]
    fn refuses_a_version_the_repository_does_not_hold() {
        let source = "samples:fugue.test.samples@2026.2.0";
        let error = refusal(
            "sample-pack",
            entry("fugue.test.samples", "2026.2.0", source),
        );
        assert!(
            error.contains("not the repository's version (2026.1.0)"),
            "{error}"
        );
    }

    #[test]
    fn refuses_a_source_naming_another_package() {
        let source = "samples:fugue.test.other@2026.1.0";
        let error = refusal(
            "sample-pack",
            entry("fugue.test.samples", "2026.1.0", source),
        );
        assert!(error.contains("the entry's own package"), "{error}");
    }

    #[test]
    fn refuses_a_package_the_repository_does_not_hold() {
        let source = "samples:fugue.test.missing@2026.1.0";
        let error = refusal(
            "sample-pack",
            entry("fugue.test.missing", "2026.1.0", source),
        );
        assert!(
            error.contains("not a package in this repository"),
            "{error}"
        );
    }

    #[test]
    fn refuses_a_package_that_is_not_a_sample_pack() {
        let source = "samples:fugue.test.samples@2026.1.0";
        let error = refusal("skill", entry("fugue.test.samples", "2026.1.0", source));
        assert!(error.contains("not a sample pack"), "{error}");
    }
}
