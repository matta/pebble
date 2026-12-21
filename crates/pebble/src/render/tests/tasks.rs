use super::super::*;
use super::{render_pair, sample_task};
use serde_json::{Value, json};

#[test]
fn render_task_list_human_and_json() {
    let output = CommandOutput::TaskList {
        tasks: vec![sample_task(false)],
        sorted_by: Some(ListSortField::ModifiedAt),
        empty_notice: None,
    };

    let (out, err) = render_pair(output.clone(), OutputFormat::Human);
    assert_eq!(
        out.text(),
        "PROJ-1 Ship feature (todo, priority 2, blocked, modified 2026-03-02)\n"
    );
    assert_eq!(err.text(), "");

    let (out, err) = render_pair(output, OutputFormat::Json);
    assert_eq!(err.text(), "");
    let json = out.json();
    let tasks = json["tasks"]
        .as_array()
        .unwrap_or_else(|| panic!("tasks array"));
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["id"], "PROJ-1");
    assert_eq!(tasks[0]["modified_at"], "2026-03-02T12:00:00+00:00");
    assert!(tasks[0].get("body").is_none());
}

#[test]
fn render_task_list_created_at_sort_includes_created_date() {
    let output = CommandOutput::TaskList {
        tasks: vec![sample_task(false)],
        sorted_by: Some(ListSortField::CreatedAt),
        empty_notice: None,
    };
    let (out, err) = render_pair(output, OutputFormat::Human);
    assert_eq!(
        out.text(),
        "PROJ-1 Ship feature (todo, priority 2, blocked, created 2026-03-01)\n"
    );
    assert_eq!(err.text(), "");
}

#[test]
fn render_empty_task_list_notices_only_appear_in_human_mode() {
    let plain_empty = CommandOutput::TaskList {
        tasks: vec![],
        sorted_by: None,
        empty_notice: None,
    };
    let (out, err) = render_pair(plain_empty.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(err.text(), "");
    let (out, err) = render_pair(plain_empty, OutputFormat::Json);
    assert_eq!(out.json(), json!({ "tasks": [] }));
    assert_eq!(err.text(), "");

    let next_empty = CommandOutput::TaskList {
        tasks: vec![],
        sorted_by: None,
        empty_notice: Some(EmptyListNotice::NoReadyTasks),
    };
    let (out, err) = render_pair(next_empty.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(err.text(), "No ready tasks found.\n");
    let (out, err) = render_pair(next_empty, OutputFormat::Json);
    assert_eq!(out.json(), json!({ "tasks": [] }));
    assert_eq!(err.text(), "");

    let search_empty = CommandOutput::TaskList {
        tasks: vec![],
        sorted_by: None,
        empty_notice: Some(EmptyListNotice::NoSearchMatches("a\nb".to_string())),
    };
    let (out, err) = render_pair(search_empty.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(err.text(), "No tasks found matching query 'a␊b'\n");
    let (out, err) = render_pair(search_empty, OutputFormat::Json);
    assert_eq!(out.json(), json!({ "tasks": [] }));
    assert_eq!(err.text(), "");
}

#[test]
fn render_show_task_human_and_json() {
    let output = CommandOutput::ShowTask(Box::new(sample_task(true)));

    let (out, err) = render_pair(output.clone(), OutputFormat::Human);
    assert_eq!(err.text(), "");
    assert_eq!(
        out.text(),
        concat!(
            "Task: \u{1b}[1mShip feature\u{1b}[0m (PROJ-1)\n",
            "Status: todo\n",
            "Priority: 2\n",
            "Created: 2026-03-01\n",
            "Modified: 2026-03-02\n",
            "Path: docs/pebble/active/ship-feature.md\n",
            "Tags: [\"cli\"]\n",
            "Blocked by: [\"PROJ-0\"]\n",
            "Blocking: [\"PROJ-2\"]\n",
            "\n",
            "Task body line\n",
        )
    );

    let (out, err) = render_pair(output, OutputFormat::Json);
    assert_eq!(err.text(), "");
    let json = out.json();
    assert_eq!(json["id"], "PROJ-1");
    assert_eq!(json["body"], "Task body line");
    assert_eq!(json["resolved_at"], Value::Null);
}

#[test]
fn render_task_path_preserves_raw_bytes_in_human_and_wraps_in_json() {
    let raw_path = "docs/pebble/\u{1b}[31mred.md";
    let output = CommandOutput::TaskPath(raw_path.to_string());

    let (out, err) = render_pair(output.clone(), OutputFormat::Human);
    assert_eq!(out.text(), format!("{raw_path}\n"));
    assert_eq!(err.text(), "");

    let (out, err) = render_pair(output, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(out.json(), json!({ "path": raw_path }));
}

#[test]
fn render_created_and_updated_task_human_and_json() {
    let task = sample_task(true);

    let created = CommandOutput::CreatedTask(Box::new(task.clone()));
    let (out, err) = render_pair(created.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(
        err.text(),
        "Created task PROJ-1 at docs/pebble/active/ship-feature.md\n"
    );
    let (out, err) = render_pair(created, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(out.json()["id"], "PROJ-1");

    let updated = CommandOutput::UpdatedTask(Box::new(task));
    let (out, err) = render_pair(updated.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(err.text(), "Updated task PROJ-1\n");
    let (out, err) = render_pair(updated, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(out.json()["id"], "PROJ-1");
}
