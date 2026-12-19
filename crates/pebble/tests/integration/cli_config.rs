#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{TestEnv, setup_test_env};
use serde_json::Value;
use std::fs;
use std::process::Output;

const CONFIG_WITH_UNKNOWN_KEY: &str = "tasks-dir = \"tasks\"\ntask-dir = \"elsewhere\"\n";

fn write_config(env: &TestEnv, content: &str) {
    fs::write(env.root.join(".pebble/config.toml"), content).expect("config should be written");
}

fn run(env: &TestEnv, args: &[&str]) -> Output {
    env.pebble()
        .args(args)
        .output()
        .expect("pebble command should execute successfully")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn test_config_get_issue_prefix_human_output() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["config", "get", "issue-prefix"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "PROJ\n");
}

#[test]
fn test_config_get_tasks_dir_json_shape() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["config", "get", "tasks-dir", "--json"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(value["key"].as_str(), Some("tasks-dir"));
    assert_eq!(value["value"].as_str(), Some("tasks"));
}

#[test]
fn test_config_get_unknown_key_is_usage_error() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["config", "get", "not-a-key", "--json"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Unknown config key"));
    assert!(stderr.contains("not-a-key"));
}

#[test]
fn test_missing_explicit_config_is_usage_error() {
    let env = setup_test_env();

    let output = run(&env, &["--config", "nope.toml", "list"]);

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("nope.toml"));
}

#[test]
fn test_missing_config_from_environment_is_usage_error() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .env("PEBBLE_CONFIG", "nope.toml")
        .arg("list")
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("nope.toml"));
    assert!(stderr(&output).contains("PEBBLE_CONFIG"));
}

#[test]
fn test_directory_as_explicit_config_is_usage_error() {
    let env = setup_test_env();

    let output = run(&env, &["--config", "tasks", "list"]);

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("'tasks'"));
}

#[test]
fn test_missing_default_config_uses_defaults() {
    let env = setup_test_env();
    fs::remove_file(env.root.join(".pebble/config.toml")).expect("config should be removed");

    let output = run(&env, &["config", "get", "tasks-dir"]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "docs/pebble/\n");
}

#[test]
fn test_commands_ignore_unknown_config_keys() {
    let env = setup_test_env();
    write_config(&env, CONFIG_WITH_UNKNOWN_KEY);

    for args in [
        &["add", "New"][..],
        &["list"],
        &["next"],
        &["config", "get", "tasks-dir"],
    ] {
        let output = run(&env, args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        assert!(!stderr(&output).contains("task-dir"), "{args:?}");
    }
}

#[test]
fn test_check_reports_unknown_config_keys() {
    let env = setup_test_env();
    write_config(&env, CONFIG_WITH_UNKNOWN_KEY);

    let output = run(&env, &["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(".pebble/config.toml:2: Unknown config key: 'task-dir'"),
        "{}",
        stderr(&output)
    );

    for args in [&["check", "--json"][..], &["check", "--fix", "--json"]] {
        let output = run(&env, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let value: Value =
            serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
        assert_eq!(value["ok"], false, "{args:?}");
        assert_eq!(
            value["errors"],
            serde_json::json!([{
                "file": ".pebble/config.toml",
                "line": 2,
                "message": "Unknown config key: 'task-dir'",
                "code": "unknown_config_key",
            }]),
            "{args:?}"
        );
    }
}

#[test]
fn test_check_reports_unknown_config_keys_beside_unparseable_task() {
    let env = setup_test_env();
    write_config(&env, CONFIG_WITH_UNKNOWN_KEY);
    fs::write(env.tasks_dir.join("bad.md"), "no frontmatter").expect("task should be written");

    let output = run(&env, &["check"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("Unknown config key: 'task-dir'"));
    assert!(stderr(&output).contains("bad.md"));
}

// A misspelled tasks-dir points pebble at the default directory, which often doesn't exist.
#[test]
fn test_check_names_unknown_config_key_when_tasks_dir_is_missing() {
    let env = setup_test_env();
    write_config(&env, "task-dir = \"tasks\"\n");

    for args in [&["check"][..], &["check", "--fix"]] {
        let output = run(&env, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(
            stderr(&output).contains("Unknown config key: 'task-dir'"),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(stderr(&output).contains("does not exist"), "{args:?}");
    }
}

#[test]
fn test_check_reports_unknown_keys_in_explicit_config() {
    let env = setup_test_env();
    fs::write(env.root.join("other.toml"), CONFIG_WITH_UNKNOWN_KEY)
        .expect("config should be written");

    let output = run(&env, &["--config", "other.toml", "check"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("other.toml:2: Unknown config key: 'task-dir'"),
        "{}",
        stderr(&output)
    );
}
