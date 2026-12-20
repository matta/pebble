#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::*;
use crate::models::{TaskFrontmatter, TaskStatus};
use chrono::{DateTime, Utc};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::PathBuf;

fn make_test_node(id: &str, status: TaskStatus, needs: Vec<&str>) -> TaskNode {
    TaskNode::new(
        PathBuf::from(format!("{id}.md")),
        TaskFrontmatter {
            id: id.to_string(),
            title: id.to_string(),
            status,
            priority: None,
            created_at: Some(
                DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
                    .expect("datetime should be valid ISO 8601")
                    .with_timezone(&Utc),
            ),
            modified_at: None,
            resolved_at: None,
            needs: needs.into_iter().map(|s| s.to_string()).collect(),
            tags: vec![],
            extra: BTreeMap::new(),
        },
        String::new(),
    )
}

#[test]
fn test_blocking_list_excludes_terminal_dependents() {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "A".to_string(),
        make_test_node("A", TaskStatus::todo(), vec![]),
    );
    nodes.insert(
        "B".to_string(),
        make_test_node("B", TaskStatus::todo(), vec!["A"]),
    );
    nodes.insert(
        "C".to_string(),
        make_test_node("C", TaskStatus::done(), vec!["A"]),
    );

    let graph = TaskGraph::new(nodes);
    let node = graph.nodes.get("A").expect("test node 'A' should exist");
    let obj = TaskObject::from_node(node, &graph, Path::new("."));

    assert_eq!(obj.blocking, vec!["B"]);
}

#[test]
fn test_config_values_map_matches_serialized_config_keys() {
    let config = Config::default();
    let extracted = config_values_map(&config).expect("Should extract config values");
    let serialized = serde_json::to_value(&config).expect("Should serialize config");
    let serialized_keys = serialized
        .as_object()
        .expect("Serialized config should be an object")
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    let extracted_keys = extracted.keys().cloned().collect::<BTreeSet<_>>();

    assert_eq!(extracted_keys, serialized_keys);
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken pipe"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_emit_json_to_writes_compact_json_with_trailing_newline() -> Result<()> {
    let value = serde_json::json!({ "id": "pebble-1", "count": 2 });
    let mut buf = Vec::new();
    emit_json_to(&mut buf, &value)?;

    let output = String::from_utf8(buf)?;
    let expected = format!("{}\n", serde_json::to_string(&value)?);
    assert_eq!(output, expected);
    Ok(())
}

#[test]
fn test_emit_json_to_escapes_what_could_control_a_terminal() -> Result<()> {
    let text = "a\u{1b}b\u{7f}c\u{9b}d\u{202e}e\u{2069}";
    let value = serde_json::json!({ text: [text] });
    let mut buf = Vec::new();
    emit_json_to(&mut buf, &value)?;

    // Bidirectional controls only order the text, so they stay as they are.
    let escaped = "\"a\\u001bb\\u007fc\\u009bd\u{202e}e\u{2069}\"";
    assert_eq!(
        String::from_utf8(buf.clone())?,
        format!("{{{escaped}:[{escaped}]}}\n")
    );
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&buf)?, value);
    Ok(())
}

#[test]
fn test_emit_json_to_keeps_other_text_as_it_is() -> Result<()> {
    // The last one is a literal backslash, not an escape.
    for text in ["naïve 日本語 👩‍💻 ␛ \u{a0}", "\"quoted\"\n\ttab", r"\u009b"] {
        let mut buf = Vec::new();
        emit_json_to(&mut buf, &text)?;
        assert_eq!(
            String::from_utf8(buf)?,
            format!("{}\n", serde_json::to_string(text)?)
        );
    }
    Ok(())
}

#[test]
fn test_emit_json_to_propagates_write_errors() {
    let value = serde_json::json!({ "ok": true });
    let mut writer = FailingWriter;
    assert!(emit_json_to(&mut writer, &value).is_err());
}

/// Runs [`edit_blocked_tasks`] for task A, and returns the IDs of the edits and the final `needs` of each task.
fn edit_blocked_by_a(
    add: &[&str],
    remove: &[&str],
) -> (Vec<String>, BTreeMap<String, Vec<String>>) {
    let mut nodes: BTreeMap<String, TaskNode> = [
        make_test_node("A", TaskStatus::todo(), vec![]),
        make_test_node("LINKED", TaskStatus::todo(), vec!["A", "X"]),
        make_test_node("UNLINKED", TaskStatus::todo(), vec!["X"]),
    ]
    .into_iter()
    .map(|node| (node.frontmatter.id.clone(), node))
    .collect();
    let owned = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| id.to_string()).collect() };

    let edits = edit_blocked_tasks(&mut nodes, "A", &owned(add), &owned(remove));

    let edited_ids = edits
        .into_iter()
        .map(|edit| match edit {
            TaskEdit::Replace { node } => {
                assert!(node.frontmatter.modified_at.is_some());
                assert_eq!(nodes.get(&node.frontmatter.id), Some(&node));
                node.frontmatter.id
            }
            other => panic!("unexpected edit: {other:?}"),
        })
        .collect();
    let needs = nodes
        .into_iter()
        .map(|(id, node)| (id, node.frontmatter.needs))
        .collect();
    (edited_ids, needs)
}

#[test]
fn test_edit_blocked_tasks_adds_and_removes() {
    let (edited, needs) = edit_blocked_by_a(&["UNLINKED"], &["LINKED"]);
    assert_eq!(edited, ["UNLINKED", "LINKED"]);
    assert_eq!(needs["UNLINKED"], ["X", "A"]);
    assert_eq!(needs["LINKED"], ["X"]);
}

#[test]
fn test_edit_blocked_tasks_skips_tasks_that_do_not_change() {
    let (edited, _) = edit_blocked_by_a(&["LINKED"], &["UNLINKED"]);
    assert!(edited.is_empty());
}

#[test]
fn test_edit_blocked_tasks_removal_wins() {
    let both = ["LINKED", "UNLINKED"];
    let (edited, needs) = edit_blocked_by_a(&both, &both);
    assert_eq!(edited, ["LINKED"]);
    assert_eq!(needs["LINKED"], ["X"]);
    assert_eq!(needs["UNLINKED"], ["X"]);
}

#[test]
fn test_edit_blocked_tasks_leaves_writing_the_task_itself_to_the_caller() {
    let (edited, needs) = edit_blocked_by_a(&["A"], &[]);
    assert!(edited.is_empty());
    assert_eq!(needs["A"], ["A"]);
}
