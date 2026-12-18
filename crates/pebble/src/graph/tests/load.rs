#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
use super::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_load_from_dir_loads_mixed_json_and_legacy_yaml_and_skips_others() {
    let temp = tempdir().expect("tempdir should be created");

    let json_task = r#"---
{
  "id": "JSON-1",
  "title": "JSON task",
  "status": "todo",
  "created_at": "2026-02-21T17:00:00Z"
}
---

JSON body
"#;
    fs::write(temp.path().join("json.md"), json_task).expect("json task should be written");

    let yaml_task = r#"---
id: YAML-1
title: YAML task
status: todo
created_at: "2026-02-21T17:00:00Z"
---

YAML body
"#;
    fs::write(temp.path().join("yaml.md"), yaml_task).expect("yaml task should be written");

    let legacy_toml_task = r#"+++
id = "TOML-1"
title = "Legacy TOML task"
status = "todo"
created_at = 2026-02-21T17:00:00Z
+++
Body
"#;
    fs::write(temp.path().join("legacy.md"), legacy_toml_task)
        .expect("legacy task should be written");

    fs::write(temp.path().join("notes.md"), "# Plain markdown\n")
        .expect("plain markdown file should be written");

    let graph = TaskGraph::load_from_dir(temp.path()).expect("graph should load");

    assert!(
        graph.nodes.contains_key("JSON-1"),
        "valid JSON frontmatter should be loaded"
    );
    assert!(
        graph.nodes.contains_key("YAML-1"),
        "valid legacy YAML frontmatter should be loaded"
    );
    assert!(
        !graph.nodes.contains_key("TOML-1"),
        "legacy TOML frontmatter should be skipped"
    );
    assert_eq!(graph.nodes.len(), 2);
}
