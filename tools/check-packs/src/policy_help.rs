//! What a policy says about itself for a host that serves it as help: the
//! policies a reader may open next (`related`) and one optional line the
//! agent may pass on to the person (`for_person`). The engine reads a
//! manifest without these fields, so this check holds them to their rules.

use std::collections::BTreeSet;

use serde_json::Value;

/// The longest `for_person`, in characters.
pub(crate) const MAX_FOR_PERSON_CHARS: usize = 160;

/// The most policies a policy names as `related`.
pub(crate) const MAX_RELATED: usize = 5;

/// Why the `for_person` line the manifest declares cannot stand, if it
/// cannot. `is_policy` says whether the manifest is a policy's.
pub(crate) fn for_person_problem(manifest: &Value, is_policy: bool) -> Option<String> {
    let line = manifest.get("for_person")?;
    if !is_policy {
        return Some("`for_person` is declared only by a policy".to_string());
    }
    let Some(text) = line.as_str() else {
        return Some("`for_person` must be a string".to_string());
    };
    if text.trim().is_empty() {
        return Some("`for_person` is blank".to_string());
    }
    if text.chars().any(char::is_control) {
        return Some("`for_person` must be one line, with no control character".to_string());
    }
    let count = text.chars().count();
    if count > MAX_FOR_PERSON_CHARS {
        return Some(format!(
            "`for_person` is {count} characters, more than {MAX_FOR_PERSON_CHARS}"
        ));
    }
    None
}

/// The policies named as `related`, or why they cannot stand. `id` is the
/// declaring package's, `is_policy` says whether it is a policy, and
/// `policies` holds the id of every policy in the repository.
pub(crate) fn related(
    manifest: &Value,
    id: &str,
    is_policy: bool,
    policies: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let Some(related) = manifest.get("related") else {
        return Ok(Vec::new());
    };
    if !is_policy {
        return Err("`related` is declared only by a policy".to_string());
    }
    let Some(items) = related.as_array() else {
        return Err("`related` must be a list of policy ids".to_string());
    };
    if items.len() > MAX_RELATED {
        return Err(format!(
            "`related` names {} policies, more than {MAX_RELATED}",
            items.len()
        ));
    }
    let mut named = Vec::new();
    for item in items {
        let Some(other) = item.as_str() else {
            return Err("`related` must be a list of policy ids".to_string());
        };
        if other == id {
            return Err(format!("`related` names the policy itself, `{other}`"));
        }
        if !policies.contains(other) {
            return Err(format!(
                "`related` names `{other}`, which is not a policy in this repository"
            ));
        }
        if named.iter().any(|seen| seen == other) {
            return Err(format!("`related` names `{other}` twice"));
        }
        named.push(other.to_string());
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn policies() -> BTreeSet<String> {
        ["a.rules", "b.rules", "c.rules"]
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn a_policy_may_leave_out_for_person_or_declare_one_short_line() {
        assert_eq!(for_person_problem(&json!({}), true), None);
        let longest = "a".repeat(MAX_FOR_PERSON_CHARS);
        assert_eq!(
            for_person_problem(&json!({ "for_person": longest }), true),
            None
        );
    }

    #[test]
    fn refuses_a_for_person_that_is_not_one_short_line_or_not_a_policy() {
        let refused = [
            (json!({"for_person": "Hi."}), false, "only by a policy"),
            (json!({"for_person": 3}), true, "a string"),
            (json!({"for_person": " "}), true, "blank"),
            (json!({"for_person": "one\ntwo"}), true, "one line"),
            (
                json!({ "for_person": "a".repeat(MAX_FOR_PERSON_CHARS + 1) }),
                true,
                "more than",
            ),
        ];
        for (manifest, is_policy, why) in refused {
            let problem = for_person_problem(&manifest, is_policy).expect("refused");
            assert!(problem.contains(why), "{problem}");
        }
    }

    #[test]
    fn related_names_other_policies_of_the_repository() {
        let manifest = json!({"related": ["b.rules", "c.rules"]});
        assert_eq!(
            related(&manifest, "a.rules", true, &policies()).unwrap(),
            ["b.rules", "c.rules"]
        );
        assert!(related(&json!({}), "a.rules", true, &policies())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn refuses_a_related_id_that_does_not_name_another_policy_once() {
        let six: Vec<String> = (0..=MAX_RELATED).map(|n| format!("x{n}")).collect();
        let refused = [
            (json!({"related": ["b.rules"]}), false, "only by a policy"),
            (json!({"related": "b.rules"}), true, "a list"),
            (json!({"related": [3]}), true, "a list"),
            (json!({"related": ["a.rules"]}), true, "itself"),
            (json!({"related": ["d.rules"]}), true, "not a policy"),
            (json!({"related": ["b.rules", "b.rules"]}), true, "twice"),
            (json!({ "related": six }), true, "more than"),
        ];
        for (manifest, is_policy, why) in refused {
            let problem = related(&manifest, "a.rules", is_policy, &policies()).unwrap_err();
            assert!(problem.contains(why), "{problem}");
        }
    }
}
