#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
use crate::cli::{BodyArg, NonBlank, ValidTag};
use crate::commands::{RunContext, TasksDirSource};
use crate::commands_add::{RunAddInput, run_add};
use crate::commands_write::{RunUpdateInput, run_update};
use crate::config::Config;
use crate::graph::TaskGraph;
use crate::models::{Priority, TaskStatus};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::str::FromStr;
use tempfile::tempdir;

fn non_blank(value: &str) -> NonBlank {
    NonBlank::from_str(value).expect("test input should be non-blank")
}

fn valid_tag(value: &str) -> ValidTag {
    ValidTag::from_str(value).expect("test tag should be valid")
}

fn assert_yaml_frontmatter(content: &str) {
    assert!(
        content.starts_with("---\n"),
        "task file should start with --- delimiter"
    );
    assert!(
        !content.starts_with("---\n{"),
        "frontmatter should be block YAML, not JSON"
    );
    assert!(
        content.contains("\n---\n"),
        "task file should include closing --- delimiter"
    );
    assert!(
        content.contains("id: "),
        "frontmatter should use YAML key syntax for id"
    );
    assert!(
        content.contains("title: "),
        "frontmatter should include title in YAML syntax"
    );
    assert!(
        content.contains("status: "),
        "frontmatter should include status in YAML syntax"
    );
    assert!(
        !content.contains("+++"),
        "task file should not use TOML frontmatter delimiters"
    );
}

fn add_task(ctx: &RunContext, title: &str) {
    run_add(
        ctx,
        RunAddInput {
            title: non_blank(title),
            status: None,
            priority: None,
            body: None,
            needs: vec![],
            tags: vec![],
            blocks: vec![],
        },
    )
    .expect("command should execute successfully");
}

#[test]
fn test_init_and_add() {
    let dir = tempdir().expect("temp directory should be created");
    let current_dir = dir.path();
    fs::create_dir_all(current_dir.join("docs/pebble")).expect("tasks dir should be created");

    let ctx = RunContext {
        current_dir: current_dir.to_path_buf(),
        config: Config {
            issue_prefix: "TEST".to_string(),
            tasks_dir: PathBuf::from("docs/pebble"),
            ..Config::default()
        },
        unknown_config_keys: Vec::new(),
        invalid_issue_prefix: None,
        tasks_dir_source: TasksDirSource::Config {
            path: current_dir.join("docs/pebble"),
            project_root: Some(current_dir.to_path_buf()),
        },
    };

    run_add(
        &ctx,
        RunAddInput {
            title: non_blank("My First Task"),
            status: None,
            priority: Some(Priority::try_from(5).expect("priority should be valid")),
            body: Some(BodyArg::Inline(non_blank("Body text"))),
            needs: vec![],
            tags: vec![valid_tag("urgent")],
            blocks: vec![],
        },
    )
    .expect("command should execute successfully");

    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).expect("graph should load successfully");
    assert_eq!(graph.nodes.len(), 1);
    let node = graph
        .nodes
        .values()
        .next()
        .expect("at least one node should exist");

    assert_eq!(node.frontmatter.title, "My First Task");
    assert_eq!(node.frontmatter.status, TaskStatus::todo());
    assert_eq!(
        node.frontmatter.priority,
        Some(Priority::try_from(5).expect("priority should be valid"))
    );
    assert_eq!(
        node.frontmatter.tags,
        BTreeSet::from(["urgent"].map(String::from))
    );
    assert_eq!(node.body, "Body text");

    let id = node.frontmatter.id.clone();

    run_update(
        &ctx,
        RunUpdateInput {
            id: id.clone(),
            title: Some(non_blank("Updated Title")),
            status: Some(TaskStatus::in_progress()),
            priority: None,
            clear_priority: true,
            body: None,
            append_body: Some(BodyArg::Inline(non_blank("Appended body"))),
            add_tags: vec![valid_tag("new-tag")],
            remove_tags: vec![non_blank("urgent")],
            add_needs: vec![],
            remove_needs: vec![],
            blocks: vec![],
            remove_blocks: vec![],
        },
    )
    .expect("command should execute successfully");

    let graph2 = TaskGraph::load_from_dir(ctx.tasks_dir()).expect("graph should load successfully");
    let updated_node = graph2.nodes.get(&id).expect("updated node should exist");

    assert_eq!(updated_node.frontmatter.title, "Updated Title");
    assert_eq!(updated_node.frontmatter.status, TaskStatus::in_progress());
    assert_eq!(updated_node.frontmatter.priority, None);
    assert_eq!(
        updated_node.frontmatter.tags,
        BTreeSet::from(["new-tag"].map(String::from))
    );
    assert_eq!(updated_node.body, "Body text\n\nAppended body");
}

#[test]
fn test_add_slug_filename() {
    let dir = tempdir().expect("temp directory should be created");
    let current_dir = dir.path();
    let tasks_dir = current_dir.join("docs/pebble");
    fs::create_dir_all(&tasks_dir).expect("tasks dir should be created");

    let ctx = RunContext {
        current_dir: current_dir.to_path_buf(),
        config: Config {
            issue_prefix: "TEST".to_string(),
            tasks_dir: PathBuf::from("docs/pebble"),
            ..Config::default()
        },
        unknown_config_keys: Vec::new(),
        invalid_issue_prefix: None,
        tasks_dir_source: TasksDirSource::Config {
            path: tasks_dir.clone(),
            project_root: Some(current_dir.to_path_buf()),
        },
    };

    let active_dir = tasks_dir.join("active");

    // 1. Basic slugification
    add_task(&ctx, "Implement Task Node");
    assert!(active_dir.join("implement-task-node.md").exists());

    // 2. Collision handling
    add_task(&ctx, "Implement Task Node");
    assert!(active_dir.join("implement-task-node-2.md").exists());

    // 3. Punctuation and spaces
    add_task(&ctx, "Fix: Bug #123! (now)");
    assert!(active_dir.join("fix-bug-123-now.md").exists());

    // 4. Empty slug fallback
    add_task(&ctx, "!!!");
    assert!(active_dir.join("task.md").exists());

    // 5. Long title is truncated
    let long_title = "a ".repeat(100); // 200 chars of "a " -> slug would be "a-a-a-..."
    run_add(
        &ctx,
        RunAddInput {
            title: non_blank(&long_title),
            status: None,
            priority: None,
            body: None,
            needs: vec![],
            tags: vec![],
            blocks: vec![],
        },
    )
    .expect("command should execute successfully");
    let entries: Vec<_> = fs::read_dir(&active_dir)
        .expect("active tasks directory should be readable")
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.starts_with("a-a-a")
        })
        .collect();
    assert_eq!(entries.len(), 1);
    let stem = entries[0]
        .path()
        .file_stem()
        .expect("file stem should be present")
        .to_string_lossy()
        .to_string();
    assert!(stem.len() <= 80, "slug was {} chars", stem.len());
}

#[test]
fn test_add_writes_yaml_frontmatter() {
    let dir = tempdir().expect("temp directory should be created");
    let current_dir = dir.path();
    let tasks_dir = current_dir.join("docs/pebble");
    fs::create_dir_all(&tasks_dir).expect("tasks dir should be created");

    let ctx = RunContext {
        current_dir: current_dir.to_path_buf(),
        config: Config {
            issue_prefix: "TEST".to_string(),
            tasks_dir: PathBuf::from("docs/pebble"),
            ..Config::default()
        },
        unknown_config_keys: Vec::new(),
        invalid_issue_prefix: None,
        tasks_dir_source: TasksDirSource::Config {
            path: tasks_dir.clone(),
            project_root: Some(current_dir.to_path_buf()),
        },
    };

    add_task(&ctx, "YAML frontmatter from add");

    let task_file = fs::read_dir(tasks_dir.join("active"))
        .expect("active tasks directory should be readable")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "md"))
        .expect("add should create one markdown task file");

    let content = fs::read_to_string(task_file).expect("task file should be readable");
    assert_yaml_frontmatter(&content);
}

#[test]
fn test_update_migrates_legacy_json_to_yaml_frontmatter() {
    let dir = tempdir().expect("temp directory should be created");
    let current_dir = dir.path();
    let tasks_dir = current_dir.join("docs/pebble");
    fs::create_dir_all(&tasks_dir).expect("tasks directory should be created");

    let ctx = RunContext {
        current_dir: current_dir.to_path_buf(),
        config: Config {
            issue_prefix: "TEST".to_string(),
            tasks_dir: PathBuf::from("docs/pebble"),
            ..Config::default()
        },
        unknown_config_keys: Vec::new(),
        invalid_issue_prefix: None,
        tasks_dir_source: TasksDirSource::Config {
            path: tasks_dir.clone(),
            project_root: Some(current_dir.to_path_buf()),
        },
    };

    let task_path = tasks_dir.join("task-1.md");
    fs::write(
        &task_path,
        r#"---
{
  "id": "TEST-1",
  "title": "Existing task",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00Z"
}
---
Body
"#,
    )
    .expect("seed task should be written");

    run_update(
        &ctx,
        RunUpdateInput {
            id: "TEST-1".to_string(),
            title: Some(non_blank("Updated task")),
            status: None,
            priority: None,
            clear_priority: false,
            body: None,
            append_body: None,
            add_tags: vec![],
            remove_tags: vec![],
            add_needs: vec![],
            remove_needs: vec![],
            blocks: vec![],
            remove_blocks: vec![],
        },
    )
    .expect("update should execute successfully");

    let content = fs::read_to_string(task_path).expect("updated task file should be readable");
    assert_yaml_frontmatter(&content);
    assert!(content.contains("title: Updated task"));
}
