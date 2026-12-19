//! What a skill's code span may call: one of the twelve tools with an
//! operation the product has, and a `help` topic the product serves.

mod policy_support;
mod skill_support;

use skill_support::is_call;

#[test]
fn a_call_of_a_tool_with_an_operation_the_product_has_is_accepted() {
    for span in [
        r#"read {"what":"levels"}"#,
        r#"read {"what":"controls","module_id":"<module id>"}"#,
        r#"play {"do":"pause"}"#,
        r#"keep {"do":"close"}"#,
        r#"show {"view":"scope"}"#,
        r#"describe {"kind":"development"}"#,
        r#"edit {"ops":[]}"#,
        r#"help {"topic":"clean-audio/headroom"}"#,
        "help {}",
    ] {
        assert!(is_call(span), "{span}");
    }
}

#[test]
fn a_wrong_tool_operation_topic_or_shape_is_refused() {
    for span in [
        r#"read {"what":"nonsense"}"#,
        r#"play {"do":"stop"}"#,
        r#"show {"view":"scopes"}"#,
        r#"describe {"kind":"module"}"#,
        r#"keep {"do":"snapshots"}"#,
        r#"help {"topic":"made-up"}"#,
        r#"set {"topic":"edit"}"#,
        r#"load_invention {}"#,
        "read what=levels",
        "read",
    ] {
        assert!(!is_call(span), "{span}");
    }
}
