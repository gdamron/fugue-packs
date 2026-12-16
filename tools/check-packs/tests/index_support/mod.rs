//! A registry index for a temporary repository: check-packs refuses a pack
//! whose current version has no entry, so tests about other checks list
//! every pack before they run it.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

/// Writes `registry/index.json` listing every pack under `root/packs` at its
/// version as a `packs:` entry. Leaves the shipped repository alone, whose
/// index is real.
pub fn list_every_pack(root: &Path) {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if root.canonicalize().ok() == shipped.canonicalize().ok() {
        return;
    }
    let mut entries = Vec::new();
    for pack in fs::read_dir(root.join("packs"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let Ok(bytes) = fs::read(pack.path().join("fugue.pkg.json")) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if let (Some(id), Some(version)) = (manifest["id"].as_str(), manifest["version"].as_str()) {
            entries.push(
                json!({"id": id, "version": version, "source": format!("packs:{id}@{version}")}),
            );
        }
    }
    let registry = root.join("registry");
    fs::create_dir_all(&registry).unwrap();
    fs::write(
        registry.join("index.json"),
        json!({ "packages": entries }).to_string(),
    )
    .unwrap();
}
