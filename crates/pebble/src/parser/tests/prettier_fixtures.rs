use super::super::*;
use crate::models::TaskStatus;
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn test_prettier_default_json_with_trailing_commas_and_wrapped_lists() -> Result<()> {
    // Representative Prettier 3.10.3 default-option output on HEAD JSON frontmatter (Issue #349).
    let content = r#"---
{
  "id": "pebl-349",
  "title": 'Fix "quoted" title with #349: colons',
  "status": "in_progress",
  "priority": 1,
  "created_at": "2026-03-01T00:00:00+00:00",
  "needs":
    [
      "pebl-dep-very-long-identifier-one",
      "pebl-dep-very-long-identifier-two",
    ],
  "tags": ["rfc006", "yaml"],
}
---

Body stays intact.
"#;
    let node = parse_task_file(Path::new("issue-349.md"), content)?;
    assert_eq!(node.frontmatter.id, "pebl-349");
    assert_eq!(
        node.frontmatter.title,
        "Fix \"quoted\" title with #349: colons"
    );
    assert_eq!(node.frontmatter.status, TaskStatus::in_progress());
    assert_eq!(node.frontmatter.priority.map(u32::from), Some(1));
    assert_eq!(
        node.frontmatter.needs,
        BTreeSet::from(
            [
                "pebl-dep-very-long-identifier-one",
                "pebl-dep-very-long-identifier-two",
            ]
            .map(String::from)
        )
    );
    assert_eq!(
        node.frontmatter.tags,
        BTreeSet::from(["rfc006", "yaml"].map(String::from))
    );
    assert_eq!(node.body, "Body stays intact.");

    let disk = node.get_content_for_disk()?;
    let reparsed = parse_task_file(Path::new("issue-349.md"), &disk)?;
    assert_eq!(reparsed.frontmatter, node.frontmatter);
    Ok(())
}

#[test]
fn test_prettier_single_quote_keys_and_values() -> Result<()> {
    let content = r#"---
{
  'id': 'pebl-sq',
  'title': 'Single quoted ''nested'' title',
  'status': 'todo',
  'created_at': '2026-03-01T00:00:00+00:00',
  'tags': ['prettier'],
}
---

Body
"#;
    let node = parse_task_file(Path::new("sq.md"), content)?;
    assert_eq!(node.frontmatter.id, "pebl-sq");
    assert_eq!(node.frontmatter.title, "Single quoted 'nested' title");
    assert_eq!(
        node.frontmatter.tags,
        BTreeSet::from(["prettier"].map(String::from))
    );
    Ok(())
}

#[test]
fn test_prettier_prose_wrap_always_folded_titles_in_json_and_yaml() -> Result<()> {
    let yaml_folded = "---\nid: pebl-wrap-yaml\ntitle: >-\n  A very long title that Prettier wrapped\n  across multiple lines under proseWrap always\nstatus: todo\ncreated_at: 2026-03-01T00:00:00+00:00\n---\n\nBody\n";
    let n1 = parse_task_file(Path::new("wrap-yaml.md"), yaml_folded)?;
    assert_eq!(
        n1.frontmatter.title,
        "A very long title that Prettier wrapped across multiple lines under proseWrap always"
    );

    let json_folded = "---\n{\n  \"id\": \"pebl-wrap-json\",\n  \"title\": \"A very long title that Prettier\n    wrapped inside double quotes\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00+00:00\",\n}\n---\n";
    let n2 = parse_task_file(Path::new("wrap-json.md"), json_folded)?;
    assert_eq!(
        n2.frontmatter.title,
        "A very long title that Prettier wrapped inside double quotes"
    );
    Ok(())
}

#[test]
fn test_prettier_tab_width_4_and_crlf() -> Result<()> {
    let content = "---\r\nid: pebl-tw4\r\ntitle: Four space indent\r\nstatus: todo\r\ncreated_at: 2026-03-01T00:00:00+00:00\r\nneeds:\r\n    - dep-a\r\n    - dep-b\r\n---\r\n\r\nCRLF body line\r\n";
    let node = parse_task_file(Path::new("tw4.md"), content)?;
    assert_eq!(node.frontmatter.id, "pebl-tw4");
    assert_eq!(
        node.frontmatter.needs,
        BTreeSet::from(["dep-a", "dep-b"].map(String::from))
    );
    assert_eq!(node.body, "CRLF body line");
    Ok(())
}

#[test]
fn test_real_repo_json_and_historical_yaml_tasks_parse_cleanly() -> Result<()> {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let active_dir = repo_root.join("docs/pebble/active");
    let mut count = 0usize;
    for entry in fs::read_dir(&active_dir)? {
        let path = entry?.path();
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            let content = fs::read_to_string(&path)?;
            let node = parse_task_file(&path, &content)?;
            assert!(!node.frontmatter.id.is_empty());
            count += 1;
        }
    }
    assert!(count > 0, "Expected real repo tasks in docs/pebble/active");

    // Representative historical YAML task matching pre-JSON commit ad3b8bd format.
    let historical_yaml = "---\nid: pebl-n3vub0x47x\ntitle: Consider migrating task frontmatter from YAML to JSON\nstatus: todo\ncreated_at: 2026-12-18T00:12:59.744518+00:00\ntags:\n  - rfc\n  - design\n---\n\n## Summary\n\nHistorical YAML task.\n";
    let hist = parse_task_file(Path::new("hist.md"), historical_yaml)?;
    assert_eq!(hist.frontmatter.id, "pebl-n3vub0x47x");
    assert_eq!(
        hist.frontmatter.tags,
        BTreeSet::from(["rfc", "design"].map(String::from))
    );
    Ok(())
}
