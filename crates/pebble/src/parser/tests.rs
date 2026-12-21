use super::*;
use crate::models::TaskStatus;
use anyhow::Result;
use std::path::PathBuf;

mod prettier_fixtures;
mod round_trip_properties;
mod yaml_soundness;

#[test]
fn test_parse_valid_yaml_task() -> Result<()> {
    let content = r#"---
id: issue-1
title: Test
status: todo
created_at: "2026-02-21T17:00:00Z"
---

# Body
This is the body.
"#;
    let node = parse_task_file(Path::new("issue-1.md"), content)?;
    assert_eq!(node.frontmatter.id, "issue-1");
    assert_eq!(node.frontmatter.title, "Test");
    assert_eq!(node.frontmatter.status, TaskStatus::todo());
    assert_eq!(node.body, "# Body\nThis is the body.");
    Ok(())
}

#[test]
fn test_parse_missing_frontmatter() {
    let content = "# Just a markdown file";
    let Err(err) = parse_task_file(Path::new("file.md"), content) else {
        panic!("Should fail when frontmatter is missing");
    };
    assert!(err.to_string().contains("must start with '---'"));
}

#[test]
fn test_parse_unclosed_yaml_frontmatter() {
    let content = r#"---
id: issue-1
title: Test
status: todo
created_at: "2026-02-21T17:00:00Z"
"#;
    let Err(err) = parse_task_file(Path::new("file.md"), content) else {
        panic!("Should fail when frontmatter is unclosed");
    };
    assert!(err.to_string().contains("Missing closing '---'"));
}

#[test]
fn test_parse_invalid_yaml_frontmatter() {
    let content = r#"---
id: issue-1
title: Test
status: invalid_status
created_at: "2026-02-21T17:00:00Z"
---"#;
    let Err(err) = parse_task_file(Path::new("file.md"), content) else {
        panic!("Should fail when frontmatter is invalid YAML");
    };
    assert!(err.to_string().contains("Failed to parse YAML frontmatter"));
}

#[test]
fn test_parse_legacy_toml_frontmatter_treated_as_missing_yaml() {
    let content = r#"+++
id = "issue-1"
title = "Test"
status = "todo"
created_at = 2026-02-21T17:00:00Z
+++"#;
    let Err(err) = parse_task_file(Path::new("file.md"), content) else {
        panic!("Legacy TOML frontmatter should be treated as missing YAML frontmatter");
    };
    assert!(err.to_string().contains("must start with '---'"));
}

#[test]
fn test_parse_yaml_delimiters_with_trailing_spaces() -> Result<()> {
    let content = "---   \n\
id: issue-1\n\
title: Test\n\
status: todo\n\
created_at: \"2026-02-21T17:00:00Z\"\n\
---   \n\
\n\
# Body\n\
This is the body.\n";

    let node = parse_task_file(Path::new("issue-1.md"), content)?;
    assert_eq!(node.frontmatter.id, "issue-1");
    assert_eq!(node.body, "# Body\nThis is the body.");
    Ok(())
}

#[test]
fn test_parse_valid_json_task() -> Result<()> {
    let content = r#"---
{
  "id": "issue-json-1",
  "title": "JSON task",
  "status": "in_progress",
  "priority": 2,
  "created_at": "2026-03-01T00:00:00Z",
  "modified_at": "2026-03-02T00:00:00Z",
  "resolved_at": null,
  "needs": ["dep-1"],
  "tags": ["json", "rfc"],
  "custom_flag": "no",
  "custom_num": "0123"
}
---

# Body
This is the JSON body.
"#;
    let node = parse_task_file(Path::new("issue-json-1.md"), content)?;
    assert_eq!(node.frontmatter.id, "issue-json-1");
    assert_eq!(node.frontmatter.title, "JSON task");
    assert_eq!(node.frontmatter.status, TaskStatus::in_progress());
    assert_eq!(node.frontmatter.priority.map(u32::from), Some(2));
    assert!(node.frontmatter.created_at.is_some());
    assert!(node.frontmatter.modified_at.is_some());
    assert!(node.frontmatter.resolved_at.is_none());
    assert_eq!(
        node.frontmatter.needs,
        BTreeSet::from(["dep-1"].map(String::from))
    );
    assert_eq!(
        node.frontmatter.tags,
        BTreeSet::from(["json", "rfc"].map(String::from))
    );
    assert_eq!(
        node.frontmatter.extra.get("custom_flag"),
        Some(&serde_json::json!("no"))
    );
    assert_eq!(
        node.frontmatter.extra.get("custom_num"),
        Some(&serde_json::json!("0123"))
    );
    assert_eq!(node.body, "# Body\nThis is the JSON body.");
    Ok(())
}

#[test]
fn test_parse_json_with_leading_whitespace_before_brace() -> Result<()> {
    let content = "---\n\n   {\n  \"id\": \"issue-ws\",\n  \"title\": \"Whitespace JSON\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00Z\"\n}\n---\n";
    let node = parse_task_file(Path::new("issue-ws.md"), content)?;
    assert_eq!(node.frontmatter.id, "issue-ws");
    assert_eq!(node.body, "");
    Ok(())
}

#[test]
fn test_parse_json_null_collections() -> Result<()> {
    let content = r#"---
{
  "id": "issue-null-cols",
  "title": "Null collections",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00Z",
  "needs": null,
  "tags": null
}
---
"#;
    let node = parse_task_file(Path::new("issue-null-cols.md"), content)?;
    assert!(node.frontmatter.needs.is_empty());
    assert!(node.frontmatter.tags.is_empty());
    Ok(())
}

#[test]
fn test_parse_trailing_comma_json_and_flow_yaml_succeed() -> Result<()> {
    let trailing = parse_task_file(
        Path::new("trailing.md"),
        "---\n{\"id\": \"issue-1\", \"title\": \"T\", \"status\": \"todo\",}\n---\n",
    )?;
    assert_eq!(trailing.frontmatter.id, "issue-1");

    let flow = parse_task_file(
        Path::new("flow.md"),
        "---\n{id: issue-1, title: Flow, status: todo}\n---\n",
    )?;
    assert_eq!(flow.frontmatter.id, "issue-1");
    assert_eq!(flow.frontmatter.title, "Flow");
    Ok(())
}

#[test]
fn test_parse_json_delimiters_with_trailing_spaces() -> Result<()> {
    let content = "---   \n{\"id\":\"issue-1\",\"title\":\"Test\",\"status\":\"todo\",\"created_at\":\"2026-02-21T17:00:00Z\"}\n---   \n\nBody\n";
    let node = parse_task_file(Path::new("issue-1.md"), content)?;
    assert_eq!(node.frontmatter.id, "issue-1");
    assert_eq!(node.body, "Body");
    Ok(())
}

#[test]
fn test_parse_round_trips_canonical_json_with_extra_values() -> Result<()> {
    let mut extra = BTreeMap::new();
    extra.insert("z_flag".to_string(), serde_json::json!("no"));
    extra.insert("a_code".to_string(), serde_json::json!("0123"));
    let node = TaskNode::new(
        PathBuf::from("docs/pebble/task.md"),
        TaskFrontmatter {
            id: "issue-rt".to_string(),
            title: "Round trip".to_string(),
            status: TaskStatus::todo(),
            priority: Priority::new(5),
            created_at: Some(
                DateTime::parse_from_rfc3339("2026-03-01T00:00:00Z")?.with_timezone(&Utc),
            ),
            modified_at: None,
            resolved_at: None,
            needs: BTreeSet::from(["dep-1".to_string()]),
            tags: BTreeSet::from(["tag-1".to_string()]),
            extra,
        },
        "Body line",
    );
    let disk = node.get_content_for_disk()?;
    let parsed = parse_task_file(&node.path, &disk)?;
    assert_eq!(parsed, node);
    Ok(())
}

#[test]
fn test_parse_rejects_bom_and_indented_opening_fence() {
    let bom = "\u{FEFF}---\n{\"id\":\"a\",\"title\":\"b\",\"status\":\"todo\"}\n---\n";
    assert!(parse_task_file(Path::new("bom.md"), bom).is_err());

    let indented = " ---\n{\"id\":\"a\",\"title\":\"b\",\"status\":\"todo\"}\n---\n";
    assert!(parse_task_file(Path::new("indented.md"), indented).is_err());

    let leading_blank = "\n---\n{\"id\":\"a\",\"title\":\"b\",\"status\":\"todo\"}\n---\n";
    assert!(parse_task_file(Path::new("blank.md"), leading_blank).is_err());
}

#[test]
fn test_parse_ignores_indented_dashes_inside_yaml_block_scalar() -> Result<()> {
    let content = "---\nid: issue-1\ntitle: |\n  line one\n  ---\n  line two\nstatus: todo\ncreated_at: \"2026-03-01T00:00:00Z\"\n---\n\nBody text\n";
    let node = parse_task_file(Path::new("block.md"), content)?;
    assert!(node.frontmatter.title.contains("---"));
    assert_eq!(node.body, "Body text");
    Ok(())
}

#[test]
fn test_parse_rejects_blank_or_untrimmed_id_and_blank_title() {
    let cases = [
        r#"---
{"id": "", "title": "Valid", "status": "todo"}
---
"#,
        r#"---
{"id": "   ", "title": "Valid", "status": "todo"}
---
"#,
        r#"---
{"id": " issue-1", "title": "Valid", "status": "todo"}
---
"#,
        r#"---
{"id": "issue-1 ", "title": "Valid", "status": "todo"}
---
"#,
        r#"---
{"id": "issue-1", "title": "", "status": "todo"}
---
"#,
        r#"---
{"id": "issue-1", "title": "   ", "status": "todo"}
---
"#,
    ];

    for case in cases {
        assert!(
            parse_task_file(Path::new("bad.md"), case).is_err(),
            "Expected error for input:\n{case}"
        );
    }
}

#[test]
fn test_parse_rejects_blank_entries_in_needs_and_tags() {
    let blank_need =
        "---\n{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"needs\":[\"ok\",\"  \"]}\n---\n";
    assert!(parse_task_file(Path::new("need.md"), blank_need).is_err());

    let blank_tag =
        "---\n{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"tags\":[\"\"]}\n---\n";
    assert!(parse_task_file(Path::new("tag.md"), blank_tag).is_err());
}

#[test]
fn test_parse_rejects_explicit_empty_strings_for_priority_and_datetimes() {
    for case in [
        "---\n{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"priority\":\"\"}\n---\n",
        "---\n{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"created_at\":\"\"}\n---\n",
        "---\n{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"modified_at\":\"   \"}\n---\n",
        "---\n{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"resolved_at\":\"\"}\n---\n",
        "---\nid: a\ntitle: t\nstatus: todo\ncreated_at: not-a-date\n---\n",
        "---\nid: a\ntitle: t\nstatus: todo\nmodified_at: bad\n---\n",
        "---\nid: a\ntitle: t\nstatus: todo\nresolved_at: bad\n---\n",
    ] {
        assert!(
            parse_task_file(Path::new("opt.md"), case).is_err(),
            "Explicit empty/invalid value must fail closed:\n{case}"
        );
    }
}

#[test]
fn test_parse_priority_boundaries_and_invalid_values() -> Result<()> {
    let p0 = parse_task_file(
        Path::new("p0.md"),
        "---\nid: a\ntitle: t\nstatus: todo\npriority: 0\n---\n",
    )?;
    assert_eq!(p0.frontmatter.priority.map(u32::from), Some(0));

    let p99 = parse_task_file(
        Path::new("p99.md"),
        "---\nid: a\ntitle: t\nstatus: todo\npriority: 99\n---\n",
    )?;
    assert_eq!(p99.frontmatter.priority.map(u32::from), Some(99));

    for raw in ["\"high\"", "\"\"", "100", "-1", "true", "1.5"] {
        let content = format!(
            "---\n{{\"id\":\"a\",\"title\":\"t\",\"status\":\"todo\",\"priority\":{raw}}}\n---\n"
        );
        assert!(
            parse_task_file(Path::new("prio.md"), &content).is_err(),
            "Expected error for priority {raw}"
        );
    }
    Ok(())
}

#[test]
fn test_parse_rejects_null_required_fields_and_bad_needs_element_types() {
    for case in [
        "---\nid: null\ntitle: t\nstatus: todo\n---\n",
        "---\nid: a\ntitle: null\nstatus: todo\n---\n",
        "---\nid: a\ntitle: t\nstatus: null\n---\n",
        "---\nid: a\ntitle: t\nstatus: todo\nneeds: [ok, null]\n---\n",
        "---\nid: a\ntitle: t\nstatus: todo\nneeds: [ok, {id: b}]\n---\n",
    ] {
        assert!(
            parse_task_file(Path::new("null-bad.md"), case).is_err(),
            "Expected failure for:\n{case}"
        );
    }
}

#[test]
fn test_parse_and_rewrite_closing_fence_at_eof_without_trailing_newline() -> Result<()> {
    let original = "---\nid: eof-1\ntitle: EOF fence\nstatus: todo\n---";
    let mut node = parse_task_file(Path::new("eof.md"), original)?;
    assert_eq!(node.body, "");
    node.frontmatter.status = TaskStatus::done();
    let rewritten = node.get_content_for_disk()?;
    assert!(rewritten.ends_with("---"));
    let reparsed = parse_task_file(Path::new("eof.md"), &rewritten)?;
    assert_eq!(reparsed.frontmatter.status, TaskStatus::done());
    assert_eq!(reparsed.body, "");
    Ok(())
}

#[test]
fn test_parse_detailed_reports_file_line_number_on_yaml_syntax_error() {
    let content = "---\nid: a\ntitle: [unclosed\nstatus: todo\n---\n";
    let Err(err) = parse_task_file_detailed(Path::new("bad.md"), content) else {
        panic!("Malformed YAML should fail");
    };
    assert!(
        err.line.is_some(),
        "Expected line number on YAML syntax error, got: {err:?}"
    );
}
