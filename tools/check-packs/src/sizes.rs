//! `check-packs --sizes`: every policy and skill with its size, its cap and
//! what is left. The caps are the ones the tests hold the packs to
//! (`size_caps`), so there is no second copy to keep in step.

use std::fs;
use std::path::Path;

use crate::size_caps::{Kind, CAPS};

/// One pack's size beside its cap.
pub struct Row {
    pub id: &'static str,
    pub kind: Kind,
    pub size: usize,
    pub cap: Option<usize>,
}

/// The characters a policy's text holds: the whole of POLICY.md.
fn policy_size(text: &str) -> usize {
    text.chars().count()
}

/// The characters a skill's body holds: SKILL.md after its frontmatter.
fn skill_size(text: &str) -> Result<usize, String> {
    let (_, body) = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .ok_or("it does not open with frontmatter")?;
    Ok(body.chars().count())
}

/// The size of every pack `CAPS` names, in its order.
pub fn rows(root: &Path) -> Result<Vec<Row>, String> {
    CAPS.iter()
        .map(|&(id, kind, cap)| {
            let file = match kind {
                Kind::Policy => "POLICY.md",
                Kind::Skill => "SKILL.md",
            };
            let path = root.join("packs").join(id).join(file);
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            let size = match kind {
                Kind::Policy => policy_size(&text),
                Kind::Skill => skill_size(&text).map_err(|e| format!("{id}: {e}"))?,
            };
            Ok(Row {
                id,
                kind,
                size,
                cap,
            })
        })
        .collect()
}

/// A number with its thousands separated by commas.
fn grouped(number: usize) -> String {
    let digits = number.to_string().into_bytes();
    let groups: Vec<&str> = digits
        .rchunks(3)
        .rev()
        .map(|group| std::str::from_utf8(group).expect("digits are ASCII"))
        .collect();
    groups.join(",")
}

/// The table: policies, then skills, each with its size, cap and room left
/// (OVER when past it).
pub fn table(rows: &[Row]) -> String {
    let mut out = format!(
        "{:<30} {:<7} {:>8} {:>8} {:>8}\n",
        "pack", "kind", "chars", "cap", "left"
    );
    for kind in [Kind::Policy, Kind::Skill] {
        for row in rows.iter().filter(|row| row.kind == kind) {
            let (cap, left) = match row.cap {
                None => ("none".to_string(), "-".to_string()),
                Some(cap) if row.size > cap => {
                    (grouped(cap), format!("-{} OVER", grouped(row.size - cap)))
                }
                Some(cap) => (grouped(cap), grouped(cap - row.size)),
            };
            out.push_str(&format!(
                "{:<30} {:<7} {:>8} {:>8} {:>8}\n",
                row.id,
                if kind == Kind::Policy {
                    "policy"
                } else {
                    "skill"
                },
                grouped(row.size),
                cap,
                left
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
    }

    #[test]
    fn a_skill_body_is_counted_after_its_frontmatter() {
        assert_eq!(skill_size("---\nname: x\n---\nabcd\n"), Ok(5));
        assert!(skill_size("no frontmatter").is_err());
    }

    #[test]
    fn the_table_shows_room_left_and_marks_what_is_over() {
        let rows = [
            Row {
                id: "p.one",
                kind: Kind::Policy,
                size: 2_990,
                cap: Some(3_000),
            },
            Row {
                id: "p.two",
                kind: Kind::Policy,
                size: 10_528,
                cap: None,
            },
            Row {
                id: "s.one",
                kind: Kind::Skill,
                size: 5_010,
                cap: Some(5_000),
            },
        ];
        let text = table(&rows);
        assert!(text.contains("p.one") && text.contains("2,990") && text.contains(" 10\n"));
        assert!(text.contains("10,528") && text.contains("none"));
        assert!(text.contains("-10 OVER"), "{text}");
    }

    /// A new policy or skill pack is listed, or this fails, so the table
    /// never leaves one out; and every listed pack is the kind it says.
    #[test]
    fn every_policy_and_skill_pack_is_listed_with_its_kind() {
        let mut found = Vec::new();
        for entry in fs::read_dir(repository().join("packs")).unwrap() {
            let path = entry.unwrap().path();
            if path.join("POLICY.md").is_file() {
                found.push((
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    Kind::Policy,
                ));
            }
            if path.join("SKILL.md").is_file() {
                found.push((
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    Kind::Skill,
                ));
            }
        }
        let mut listed: Vec<(String, Kind)> = CAPS
            .iter()
            .map(|&(id, kind, _)| (id.to_string(), kind))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            listed, found,
            "size_caps::CAPS lists every policy and skill pack"
        );
    }

    #[test]
    fn no_pack_is_over_its_cap() {
        for row in rows(repository()).unwrap() {
            assert!(
                row.cap.is_none_or(|cap| row.size <= cap),
                "{}: {}",
                row.id,
                row.size
            );
        }
    }
}
