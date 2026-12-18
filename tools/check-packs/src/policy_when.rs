//! A policy's `when`: one line in its manifest saying when an agent should
//! read it, which a host shows beside the policy's text. The engine reads a
//! manifest without this field, so this check holds it to its rules: only a
//! policy declares it, and it is one short line of text.

use serde_json::Value;

/// The longest `when`, in characters.
pub(crate) const MAX_WHEN_CHARS: usize = 200;

/// Why the `when` the manifest `manifest` declares cannot stand, if it
/// cannot. `is_policy` says whether the manifest is a policy's.
pub(crate) fn problem(manifest: &Value, is_policy: bool) -> Option<String> {
    let when = manifest.get("when")?;
    if !is_policy {
        return Some("`when` is declared only by a policy".to_string());
    }
    let Some(text) = when.as_str() else {
        return Some("`when` must be a string".to_string());
    };
    if text.trim().is_empty() {
        return Some("`when` is blank".to_string());
    }
    if text.chars().any(char::is_control) {
        return Some("`when` must be one line, with no control character".to_string());
    }
    let count = text.chars().count();
    if count > MAX_WHEN_CHARS {
        return Some(format!(
            "`when` is {count} characters, more than {MAX_WHEN_CHARS}"
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_policy_may_leave_it_out_or_declare_one_line() {
        assert_eq!(problem(&json!({}), true), None);
        assert_eq!(
            problem(&json!({"when": "When a sound clicks."}), true),
            None
        );
        let longest = "a".repeat(MAX_WHEN_CHARS);
        assert_eq!(problem(&json!({ "when": longest }), true), None);
    }

    #[test]
    fn refuses_what_is_not_one_short_line_or_not_a_policy() {
        let refused = [
            (json!({"when": "When."}), false, "only by a policy"),
            (json!({"when": 3}), true, "a string"),
            (json!({"when": "  "}), true, "blank"),
            (json!({"when": "one\ntwo"}), true, "one line"),
            (
                json!({ "when": "a".repeat(MAX_WHEN_CHARS + 1) }),
                true,
                "more than",
            ),
        ];
        for (manifest, is_policy, why) in refused {
            let problem = problem(&manifest, is_policy).expect("refused");
            assert!(problem.contains(why), "{problem}");
        }
    }
}
