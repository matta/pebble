#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
use predicates::prelude::*;
use serde_json::Value;
use std::fs;
use std::process::Output;

use super::support::{TestEnv, setup_test_env};

fn run_check(env: &TestEnv, json: bool) -> Output {
    let mut cmd = env.pebble();
    cmd.arg("check");
    if json {
        cmd.arg("--json");
    }
    cmd.output().expect("pebble check command should execute")
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn write_file(env: &TestEnv, name: &str, body: &str) {
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir).expect("active directory should be created");
    fs::write(active_dir.join(name), body).expect("task file should be written");
}

fn assert_issue_stderr(stderr: &str, expected_messages: &[&str], expected_issue_count: usize) {
    assert!(
        stderr.contains("Graph is unhealthy."),
        "expected overall unhealthy summary; stderr was: {}",
        stderr
    );
    for message in expected_messages {
        assert!(
            stderr.contains(message),
            "missing message '{}'; stderr was: {}",
            message,
            stderr
        );
    }
    assert!(
        stderr.contains(&format!("Found {} issue(s).", expected_issue_count)),
        "expected issue count summary; stderr was: {}",
        stderr
    );
    assert!(stderr.contains("Runtime error:"));
    assert!(stderr.contains("Check failed: graph has issues."));
}

fn parse_json_stdout(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON")
}

fn setup_healthy_graph(env: &TestEnv) {
    let a = r#"---
{
  "id": "A",
  "title": "A",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00+00:00"
}
---
"#;
    let b = r#"---
{
  "id": "B",
  "title": "B",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00+00:00",
  "needs": [
    "A"
  ]
}
---
"#;
    write_file(env, "A.md", a);
    write_file(env, "B.md", b);
}

fn setup_unknown_keys_graph(env: &TestEnv) {
    let x = r#"---
{
  "id": "issue-X",
  "title": "X",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00+00:00",
  "other_key": 123,
  "weird_key": "abc"
}
---

Body
"#;
    write_file(env, "X.md", x);
}

fn setup_dangling_need_graph(env: &TestEnv) {
    let b = r#"---
{
  "id": "B",
  "title": "B",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00+00:00",
  "needs": [
    "MISSING_TASK"
  ]
}
---
"#;
    write_file(env, "B.md", b);
}

fn setup_cycle_graph(env: &TestEnv) {
    let a = r#"---
{
  "id": "A",
  "title": "A",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00+00:00",
  "needs": [
    "B"
  ]
}
---
"#;
    let b = r#"---
{
  "id": "B",
  "title": "B",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00+00:00",
  "needs": [
    "A"
  ]
}
---
"#;
    write_file(env, "A.md", a);
    write_file(env, "B.md", b);
}

fn setup_missing_created_at_graph(env: &TestEnv) {
    let a = r#"---
{
  "id": "A",
  "title": "A",
  "status": "todo"
}
---
"#;
    write_file(env, "A.md", a);
}

#[test]
fn test_check_healthy_human_output() {
    let env = setup_test_env();
    setup_healthy_graph(&env);

    let output = run_check(&env, false);
    assert!(output.status.success());
    assert_eq!(
        stdout_text(&output),
        "Checked 2 task files. No problems found.\n"
    );
    assert_eq!(stderr_text(&output), "");
}

#[test]
fn test_check_healthy_json_output() {
    let env = setup_test_env();
    setup_healthy_graph(&env);
    let output = run_check(&env, true);

    assert!(output.status.success());
    assert_eq!(stderr_text(&output), "");

    let json = parse_json_stdout(&output);
    assert_eq!(json["ok"].as_bool(), Some(true));
    assert_eq!(json["detected"].as_u64(), Some(2));
    assert_eq!(json["parsed"].as_u64(), Some(2));
    assert_eq!(
        json["errors"]
            .as_array()
            .expect("errors should be an array")
            .len(),
        0
    );
}

#[test]
fn test_check_unknown_keys_human_output() {
    let env = setup_test_env();
    setup_unknown_keys_graph(&env);

    let output = run_check(&env, false);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout_text(&output), "");
    assert_issue_stderr(
        &stderr_text(&output),
        &[
            "Unknown frontmatter key: 'weird_key'",
            "Unknown frontmatter key: 'other_key'",
        ],
        2,
    );
}

#[test]
fn test_check_dangling_need_human_output() {
    let env = setup_test_env();
    setup_dangling_need_graph(&env);

    let output = run_check(&env, false);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout_text(&output), "");
    assert_issue_stderr(
        &stderr_text(&output),
        &["Dangling reference in 'needs': 'MISSING_TASK' not found"],
        1,
    );
}

#[test]
fn test_check_cycle_human_output() {
    let env = setup_test_env();
    setup_cycle_graph(&env);

    let output = run_check(&env, false);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout_text(&output), "");
    assert_issue_stderr(
        &stderr_text(&output),
        &["Dependency cycle detected: A, B"],
        2,
    );
}

#[test]
fn test_check_missing_created_at_human_output() {
    let env = setup_test_env();
    setup_missing_created_at_graph(&env);

    let output = run_check(&env, false);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout_text(&output), "");
    assert_issue_stderr(
        &stderr_text(&output),
        &["Missing required frontmatter key: 'created_at'"],
        1,
    );
}

#[test]
fn test_check_issue_json_payload() {
    let env = setup_test_env();
    setup_unknown_keys_graph(&env);
    let output = run_check(&env, true);

    assert_eq!(output.status.code(), Some(1));

    let json = parse_json_stdout(&output);
    assert_eq!(json["ok"].as_bool(), Some(false));
    assert_eq!(json["detected"].as_u64(), Some(1));
    assert_eq!(json["parsed"].as_u64(), Some(1));

    let errors = json["errors"]
        .as_array()
        .expect("errors should be an array");
    assert_eq!(errors.len(), 2);

    let stderr = stderr_text(&output);
    assert!(stderr.contains("Runtime error:"));
    assert!(stderr.contains("Check failed: graph has issues."));
}

#[test]
fn test_legacy_doctor_command_is_no_longer_available() {
    let env = setup_test_env();

    let mut cmd = env.pebble();
    cmd.arg("doctor")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("unrecognized subcommand 'doctor'"));
}

#[test]
fn test_legacy_fix_command_is_no_longer_available() {
    let env = setup_test_env();

    let mut cmd = env.pebble();
    cmd.arg("fix")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("unrecognized subcommand 'fix'"));
}
