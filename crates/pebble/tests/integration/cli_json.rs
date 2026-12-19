#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{TaskBuilder, TestEnv, setup_test_env, write_task};
use serde_json::Value;

#[test]
fn test_list_json_stdout_only() {
    let env = setup_test_env();

    write_task(&env.tasks_dir, "PROJ-1", "First Task", "todo");

    let output = env
        .pebble()
        .args(["list", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert!(value.get("tasks").is_some());
}

#[test]
fn test_next_json_stdout_only() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["next", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(
        value["tasks"]
            .as_array()
            .expect("tasks should be an array")
            .len(),
        0
    );
}

#[test]
fn test_show_json_stdout_only() {
    let env = setup_test_env();

    write_task(&env.tasks_dir, "PROJ-2", "Show Task", "todo");

    let output = env
        .pebble()
        .args(["show", "PROJ-2", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(value.get("id").and_then(|v| v.as_str()), Some("PROJ-2"));

    // Verify renamed fields exist in JSON
    assert!(value.get("needs").is_some(), "JSON missing 'needs' field");
    assert!(
        value.get("blocked_by").is_some(),
        "JSON missing 'blocked_by' field"
    );
    assert!(
        value.get("blocking").is_some(),
        "JSON missing 'blocking' field"
    );
    assert!(
        value.get("deps").is_none(),
        "JSON still contains legacy 'deps' field"
    );
}

#[test]
fn test_add_json_stdout_only() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["add", "New Task", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(
        value.get("title").and_then(|v| v.as_str()),
        Some("New Task")
    );
}

#[test]
fn test_update_json_stdout_only() {
    let env = setup_test_env();

    write_task(&env.tasks_dir, "PROJ-3", "Update Task", "todo");

    let output = env
        .pebble()
        .args([
            "update", "PROJ-3", "--status", "done", "--json", "--dir", "tasks",
        ])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(value.get("status").and_then(|v| v.as_str()), Some("done"));
}

/// Runs a command that emits `{"tasks": [...]}` and returns its only task.
fn only_task(env: &TestEnv, args: &[&str]) -> Value {
    let output = env
        .pebble()
        .args(args)
        .output()
        .expect("pebble command should execute successfully");
    assert!(output.status.success(), "{args:?} should succeed");
    let mut value: Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    let tasks = value["tasks"]
        .as_array_mut()
        .expect("tasks should be an array");
    assert_eq!(tasks.len(), 1, "{args:?} should return one task");
    tasks.remove(0)
}

#[test]
fn test_browsing_commands_omit_body_unless_requested() {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1")
        .body("The details")
        .write(&env.tasks_dir);

    for args in [vec!["list", "--json"], vec!["search", "details", "--json"]] {
        let task = only_task(&env, &args);
        assert_eq!(task["id"], "PROJ-1");
        assert!(
            task.get("body").is_none(),
            "{args:?} should leave out the body key"
        );

        let with_body = [args.as_slice(), &["--with-body"]].concat();
        let task = only_task(&env, &with_body);
        assert_eq!(task["body"], "The details", "{with_body:?}");
    }
}

#[test]
fn test_with_body_keeps_an_empty_body() {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1").body("").write(&env.tasks_dir);

    let task = only_task(&env, &["list", "--json", "--with-body"]);
    assert_eq!(task["body"], "");
}

#[test]
fn test_next_and_show_always_include_body() {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1")
        .body("The details")
        .write(&env.tasks_dir);

    assert_eq!(only_task(&env, &["next", "--json"])["body"], "The details");

    let output = env
        .pebble()
        .args(["show", "PROJ-1", "--json"])
        .output()
        .expect("pebble command should execute successfully");
    let shown: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(shown["body"], "The details");
}
