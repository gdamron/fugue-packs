//! A skill's links to its policies. An agent opens a linked policy from disk
//! only when the skill tells it the moment the policy applies, so every link
//! sits in a sentence that opens with when to read it ("Before opening the
//! in-chat player, read ..."), not only with what the policy is about. A
//! skill links exactly the policies its manifest requires.
//!
//! A skill also points at the product's help topics, as `help {"topic": "<id>"}`
//! in a code span. The id must be one the product serves (`help_topics`),
//! and a pointer under `## Required policies` opens its sentence the same way
//! a policy link does. A skill that points at help topics is for external
//! agents only: an in-graph agent gets the skill folded into its prompt with
//! no `help` tool to follow the pointer.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::help_topics;

/// The words a pointer's sentence may open with, each naming a moment.
pub const TRIGGER_WORDS: [&str; 7] = ["Before", "When", "While", "Whenever", "After", "Once", "If"];

/// The marker every policy link starts with: `[name](policies/<id>.md)`.
const LINK: &str = "](policies/";

/// The heading the pointers to what a skill reads sit under.
const REQUIRED: &str = "Required policies";

/// Whether the skill's text points at a help topic anywhere outside its
/// frontmatter and fenced code.
pub fn points_at_help(text: &str) -> bool {
    sectioned_blocks(text)
        .iter()
        .any(|(_, block)| !help_pointers(block).is_empty())
}

/// What is wrong with the policy links and help pointers of a skill's text,
/// given the ids its manifest requires (version ranges already removed).
/// Empty when nothing is.
pub fn problems(text: &str, required: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut linked = BTreeSet::new();
    for (heading, block) in sectioned_blocks(text) {
        for (topic, at) in help_pointers(&block) {
            let Some(topic) = topic else {
                problems.push(format!(
                    "a help pointer has no topic: `{}`",
                    excerpt(&block)
                ));
                continue;
            };
            if !help_topics::is_topic(&topic) {
                problems.push(format!(
                    "points at the help topic `{topic}`, which the product does not serve"
                ));
            }
            if heading == REQUIRED && !opens_with_trigger(sentence_before(&block, at)) {
                problems.push(format!(
                    "points at the help topic `{topic}` without saying when to read it: start \
                     the sentence with one of {}, not `{}`",
                    TRIGGER_WORDS.join(", "),
                    excerpt(sentence_before(&block, at))
                ));
            }
        }
        let mut rest = block.as_str();
        let mut offset = 0;
        while let Some(found) = rest.find(LINK) {
            let at = offset + found;
            let after = &block[at + LINK.len()..];
            let Some(id) = link_id(after) else {
                let what = if after.contains(')') {
                    "does not end in .md"
                } else {
                    "is not closed"
                };
                problems.push(format!("a policy link {what}: `{}`", excerpt(&block)));
                break;
            };
            if !required.contains(&id) {
                problems.push(format!(
                    "links {id}, which its manifest's `policies` does not require"
                ));
            }
            if !opens_with_trigger(sentence_before(&block, at)) {
                problems.push(format!(
                    "links {id} without saying when to open it: start the sentence \
                     with one of {} (\"Before opening a .fyug file, read ...\"), not \
                     `{}`",
                    TRIGGER_WORDS.join(", "),
                    excerpt(sentence_before(&block, at))
                ));
            }
            linked.insert(id);
            offset = at + LINK.len();
            rest = &block[offset..];
        }
    }
    for id in required {
        if !linked.contains(id) {
            problems.push(format!("requires {id} but never links it"));
        }
    }
    problems
}

/// The policy id of a link target, given the text after `](policies/`: up
/// to the link's closing `)`, without a title, an `#anchor` or `.md`.
fn link_id(after: &str) -> Option<String> {
    let (target, _) = after.split_once(')')?;
    let target = target.split([' ', '#']).next().unwrap_or_default();
    target.strip_suffix(".md").map(str::to_string)
}

/// The text's headings, paragraphs and list items outside its frontmatter
/// and fenced code, each with its line breaks and indents collapsed to single
/// spaces and its list or heading marker removed, and the `##` heading it
/// sits under (empty before the first).
fn sectioned_blocks(text: &str) -> Vec<(String, String)> {
    let body = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or(text, |(_, body)| body);
    let mut blocks: Vec<(String, String)> = Vec::new();
    let mut heading = String::new();
    let mut current: Option<String> = None;
    let mut fenced = false;
    fn flush(blocks: &mut Vec<(String, String)>, current: &mut Option<String>, heading: &str) {
        if let Some(block) = current.take() {
            blocks.push((heading.to_string(), block));
        }
    }
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            flush(&mut blocks, &mut current, &heading);
            continue;
        }
        if fenced || trimmed.is_empty() {
            flush(&mut blocks, &mut current, &heading);
            continue;
        }
        if trimmed.starts_with('#') {
            flush(&mut blocks, &mut current, &heading);
            let title = trimmed.trim_start_matches('#').trim().to_string();
            if trimmed.starts_with("## ") {
                heading = title.clone();
            }
            blocks.push((heading.clone(), title));
            continue;
        }
        match list_item(trimmed) {
            Some(item) => {
                flush(&mut blocks, &mut current, &heading);
                current = Some(item.to_string());
            }
            None => match current.as_mut() {
                Some(block) => {
                    block.push(' ');
                    block.push_str(trimmed);
                }
                None => current = Some(trimmed.to_string()),
            },
        }
    }
    flush(&mut blocks, &mut current, &heading);
    blocks
}

/// The help pointers in `block`: each code span that opens `help {`, with
/// the topic its object names (none when it names no string) and the byte
/// offset of the span's opening backtick, which the sentence before it ends
/// at. `help {}` asks for the index and names no topic: it is no pointer.
fn help_pointers(block: &str) -> Vec<(Option<String>, usize)> {
    let mut found = Vec::new();
    let mut offset = 0;
    for (n, part) in block.split('`').enumerate() {
        // Odd parts sit between backticks.
        if n % 2 == 1 {
            if let Some(object) = part.strip_prefix("help ") {
                match serde_json::from_str::<Value>(object) {
                    Ok(Value::Object(fields)) if fields.is_empty() => {}
                    Ok(Value::Object(fields)) => {
                        let topic = fields
                            .get("topic")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        found.push((topic, offset - 1));
                    }
                    // A call that is not a JSON object names no topic anyone
                    // could check: it is a pointer with no topic.
                    _ => found.push((None, offset - 1)),
                }
            }
        }
        offset += part.len() + 1;
    }
    found
}

/// The item's text when `line` starts a list item (`- `, `* ` or `12. `).
fn list_item(line: &str) -> Option<&str> {
    if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some(item);
    }
    let (number, item) = line.split_once(". ")?;
    (!number.is_empty() && number.chars().all(|c| c.is_ascii_digit())).then_some(item)
}

/// The sentence of `block` that the byte offset `at` falls in, up to `at`.
fn sentence_before(block: &str, at: usize) -> &str {
    let before = &block[..at];
    let start = [". ", "! ", "? "]
        .iter()
        .filter_map(|end| before.rfind(end).map(|i| i + end.len()))
        .max()
        .unwrap_or(0);
    &before[start..]
}

/// Whether the sentence's first word, past any bold or italic markers,
/// names a moment.
fn opens_with_trigger(sentence: &str) -> bool {
    let word = sentence
        .trim_start_matches(['*', '_', ' '])
        .split(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or_default();
    TRIGGER_WORDS.contains(&word)
}

fn excerpt(text: &str) -> String {
    let short: String = text.chars().take(80).collect();
    if short.len() < text.len() {
        format!("{short}...")
    } else {
        short
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn required(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    const FRONT: &str = "---\nname: t\ndescription: A test.\n---\n# T\n\n";

    #[test]
    fn accepts_a_link_whose_sentence_says_when() {
        let text = format!(
            "{FRONT}## Required policies\n\n- Before opening a file, read\n  \
             [files](policies/fugue.test.files.md).\n- When it plays, read \
             [a](policies/fugue.test.a.md) and [b](policies/fugue.test.b.md).\n"
        );
        let found = problems(
            &text,
            &required(&["fugue.test.files", "fugue.test.a", "fugue.test.b"]),
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn rejects_a_link_that_says_only_what_the_policy_is_about() {
        let text = format!("{FRONT}- [Files](policies/fugue.test.files.md): keeping a piece.\n");
        let found = problems(&text, &required(&["fugue.test.files"]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("without saying when"), "{found:?}");
    }

    #[test]
    fn the_trigger_must_open_the_sentence_holding_the_link() {
        let text = format!(
            "{FRONT}Before you start, look around. Then follow \
             [files](policies/fugue.test.files.md) throughout.\n"
        );
        let found = problems(&text, &required(&["fugue.test.files"]));
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn rejects_a_link_to_a_policy_the_manifest_does_not_require() {
        let text = format!("{FRONT}- Before playing, read [x](policies/fugue.test.x.md).\n");
        let found = problems(&text, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("does not require"), "{found:?}");
    }

    #[test]
    fn rejects_a_required_policy_the_skill_never_links() {
        let found = problems(FRONT, &required(&["fugue.test.x"]));
        assert_eq!(found, ["requires fugue.test.x but never links it"]);
    }

    #[test]
    fn reads_the_id_past_an_anchor_or_a_title() {
        let text = format!(
            "{FRONT}- Before playing, read [a](policies/fugue.test.a.md#keep).\n\
             - When it ends, read [b](policies/fugue.test.b.md \"Rules\").\n"
        );
        let found = problems(&text, &required(&["fugue.test.a", "fugue.test.b"]));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn checks_a_link_in_a_heading() {
        let text = format!("{FRONT}## [Rules](policies/fugue.test.x.md)\n");
        let found = problems(&text, &required(&["fugue.test.x"]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("without saying when"), "{found:?}");
    }

    #[test]
    fn names_a_link_that_does_not_end_in_md() {
        let text = format!("{FRONT}- Before playing, read [x](policies/fugue.test.x).\n");
        let found = problems(&text, &required(&["fugue.test.x"]));
        assert!(found[0].contains("does not end in .md"), "{found:?}");
    }

    #[test]
    fn ignores_links_in_fenced_code() {
        let text = format!("{FRONT}```\n[x](policies/fugue.test.x.md)\n```\n");
        assert!(problems(&text, &[]).is_empty());
    }

    #[test]
    fn accepts_a_help_pointer_that_says_when_and_names_a_served_topic() {
        let text = format!(
            "{FRONT}## Required policies\n\n- Before writing a piece, call\n  \
             `help {{\"topic\": \"first-piece\"}}`.\n- When it clicks, read the \
             `clean-audio/headroom` section with `help {{\"topic\":\"clean-audio/headroom\"}}`.\n"
        );
        let found = problems(&text, &[]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn rejects_a_help_pointer_to_a_topic_the_product_does_not_serve() {
        let text = format!("{FRONT}- Before playing, call `help {{\"topic\":\"made-up\"}}`.\n");
        let found = problems(&text, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("made-up"), "{found:?}");
    }

    #[test]
    fn a_required_help_pointer_must_say_when_to_read_it() {
        let text = format!(
            "{FRONT}## Required policies\n\n- The editing topic is `help {{\"topic\":\"edit\"}}`.\n"
        );
        let found = problems(&text, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("without saying when"), "{found:?}");
        // Outside the required section only the topic is held.
        let text = format!("{FRONT}## Procedure\n\n1. See `help {{\"topic\":\"edit\"}}`.\n");
        assert!(problems(&text, &[]).is_empty());
    }

    #[test]
    fn a_help_pointer_without_a_topic_is_named_and_the_bare_index_call_is_not() {
        let text = format!("{FRONT}- Before playing, call `help {{\"section\":\"x\"}}`.\n");
        assert_eq!(problems(&text, &[]).len(), 1);
        let text = format!("{FRONT}- Before playing, call `help {{}}`.\n");
        assert!(problems(&text, &[]).is_empty());
    }

    #[test]
    fn a_help_call_that_is_not_a_json_object_is_a_pointer_with_no_topic() {
        let text = format!("{FRONT}- Before playing, call `help {{topic: \"edit\"}}`.\n");
        let found = problems(&text, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("no topic"), "{found:?}");
    }
}
