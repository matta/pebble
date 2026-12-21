#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{TestEnv, setup_test_env};
use pebble::config::CONFIG_KEYS;
use serde_json::Value;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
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
    assert!(stderr.contains("invalid value"), "{stderr}");
    assert!(stderr.contains("not-a-key"), "{stderr}");
    for key in CONFIG_KEYS {
        assert!(stderr.contains(key), "{stderr}");
    }
}

#[test]
fn test_config_get_unknown_key_fails_before_loading_broken_config() {
    let env = setup_test_env();
    write_config(&env, "tasks-dir = [\n");

    for args in [
        &["config", "get", "not-a-key"][..],
        &["config", "get", "not-a-key", "--json"],
    ] {
        let output = run(&env, args);

        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(
            stderr(&output).contains("not-a-key"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn test_config_flag_works_before_and_after_the_command() {
    let env = setup_test_env();
    fs::write(env.root.join("other.toml"), "issue-prefix = \"OTHER\"\n")
        .expect("config should be written");

    for args in [
        ["--config", "other.toml", "config", "get", "issue-prefix"],
        ["config", "get", "issue-prefix", "--config", "other.toml"],
        ["config", "get", "issue-prefix", "-c", "other.toml"],
    ] {
        let output = run(&env, &args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        assert_eq!(String::from_utf8_lossy(&output.stdout), "OTHER\n");
    }
}

#[test]
fn test_missing_explicit_config_is_runtime_error() {
    let env = setup_test_env();

    let output = run(&env, &["--config", "nope.toml", "list"]);

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("nope.toml"));
}

#[test]
fn test_missing_config_from_environment_is_runtime_error() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .env("PEBBLE_CONFIG", "nope.toml")
        .arg("list")
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("nope.toml"));
    assert!(stderr(&output).contains("PEBBLE_CONFIG"));
}

#[test]
fn test_directory_as_explicit_config_is_runtime_error() {
    let env = setup_test_env();

    let output = run(&env, &["--config", "tasks", "list"]);

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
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
        let stderr = stderr(&output);
        for expected in [
            ".pebble/config.toml:1: Unknown config key: 'task-dir'",
            "docs/pebble: Tasks directory does not exist",
        ] {
            assert!(stderr.contains(expected), "{args:?}: {stderr}");
        }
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

#[test]
fn test_check_escapes_control_characters_in_unknown_keys() {
    let env = setup_test_env();
    write_config(
        &env,
        "tasks-dir = \"tasks\"\n\"a\\u001b[2K\\nfake line\" = 1\n",
    );
    fs::write(
        env.tasks_dir.join("X.md"),
        "---\nid: X\ntitle: X\nstatus: todo\n\"b\\e[2K\\nfake line\": 1\n---\n",
    )
    .expect("task should be written");

    let output = run(&env, &["check"]);

    let stderr = stderr(&output);
    assert!(
        stderr.contains("Unknown config key: 'a␛[2K␊fake line'"),
        "{stderr:?}"
    );
    assert!(
        stderr.contains("Unknown frontmatter key: 'b␛[2K␊fake line'"),
        "{stderr:?}"
    );

    // JSON has the real keys.
    let output = run(&env, &["check", "--json"]);
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("output should be JSON");
    let messages: Vec<&str> = json["errors"]
        .as_array()
        .expect("errors should be an array")
        .iter()
        .filter_map(|error| error["message"].as_str())
        .collect();
    for expected in [
        "Unknown config key: 'a\u{1b}[2K\nfake line'",
        "Unknown frontmatter key: 'b\u{1b}[2K\nfake line'",
    ] {
        assert!(messages.contains(&expected), "{expected:?}: {messages:?}");
    }
}

#[test]
fn test_invalid_config_error_names_the_file() {
    let env = setup_test_env();

    for content in ["tasks-dir = ", "tasks-dir = \"/absolute\""] {
        fs::write(env.root.join("bad.toml"), content).expect("config should be written");
        let output = run(&env, &["--config", "bad.toml", "list"]);
        assert_eq!(output.status.code(), Some(1), "{content}");
        assert!(
            stderr(&output).contains("Can't load config file 'bad.toml'"),
            "{content}: {}",
            stderr(&output)
        );
    }
}

// A symlink to itself exists but can't be read, even by root.
#[cfg(unix)]
#[test]
fn test_unreadable_default_config_is_an_error() {
    let env = setup_test_env();
    let config = env.root.join(".pebble/config.toml");
    fs::remove_file(&config).expect("config should be removed");
    symlink("config.toml", &config).expect("symlink should be created");

    let output = run(&env, &["config", "get", "tasks-dir"]);

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("Can't load config file"));
    assert!(stderr(&output).contains(".pebble/config.toml"));
}

#[test]
fn test_out_of_range_archive_threshold_days_is_a_config_error() {
    let env = setup_test_env();
    write_config(
        &env,
        "tasks-dir = \"tasks\"\narchive-threshold-days = 36501\n",
    );

    for command in ["archive", "check", "list"] {
        let output = run(&env, &[command]);
        let stderr = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{command}: {stderr}");
        assert!(
            stderr.starts_with("Error: Can't load config file '"),
            "{command}: {stderr}"
        );
        assert!(
            stderr.contains("'archive-threshold-days' must be between 0 and 36500"),
            "{command}: {stderr}"
        );
    }
}
