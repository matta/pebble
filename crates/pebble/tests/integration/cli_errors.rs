#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{pebble, setup_test_env, write_task_with_id};
use anyhow::Result;
use std::fs;

#[test]
fn test_show_json_missing_id_reports_error_on_stderr() {
    let env = setup_test_env();

    write_task_with_id(&env.tasks_dir, "PROJ-1");

    let output = env
        .pebble()
        .args(["show", "PROJ-404", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_add_invalid_status_is_usage_error() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args([
            "add",
            "Bad Status",
            "--status",
            "not-a-status",
            "--json",
            "--dir",
            "tasks",
        ])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_add_priority_above_99_is_usage_error() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["add", "Bad Priority", "--priority", "100", "--json"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_update_priority_above_99_is_usage_error() {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");

    let output = env
        .pebble()
        .args(["update", "PROJ-1", "--priority", "100", "--json"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

// The following tests intentionally use bare tempdirs (not `TestEnv`) because
// they verify behavior when no pebble project exists.

#[test]
fn test_list_fails_when_no_project_found() {
    let temp = tempfile::tempdir().expect("Failed to create temp dir");
    let root = temp.path();

    let output = pebble()
        .current_dir(root)
        .args(["list"])
        .output()
        .expect("Failed to execute pebble list");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("No pebble project found"));
}

#[test]
fn test_add_fails_when_no_project_found() {
    let temp = tempfile::tempdir().expect("Failed to create temp dir");
    let root = temp.path();

    let output = pebble()
        .current_dir(root)
        .args(["add", "New Task"])
        .output()
        .expect("Failed to execute pebble add");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("No pebble project found"));
}

#[test]
fn test_update_invalid_status_is_usage_error() {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");

    let output = env
        .pebble()
        .args([
            "update",
            "PROJ-1",
            "--status",
            "not-a-status",
            "--json",
            "--dir",
            "tasks",
        ])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_list_invalid_sort_field_is_usage_error() {
    let env = setup_test_env();

    for args in [
        &["list", "--sort", "not-a-field", "--dir", "tasks"][..],
        &["list", "--sort", "not-a-field", "--json", "--dir", "tasks"],
    ] {
        let output = env
            .pebble()
            .args(args)
            .output()
            .expect("pebble command should execute successfully");

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("Invalid sort field"), "{args:?}: {stderr}");
    }
}

#[test]
fn test_list_invalid_sort_field_fails_before_loading_project() {
    let temp = tempfile::tempdir().expect("Failed to create temp dir");

    for args in [
        &["list", "--sort", "not-a-field"][..],
        &["list", "--sort", "not-a-field", "--json"],
    ] {
        let output = pebble()
            .current_dir(temp.path())
            .args(args)
            .output()
            .expect("pebble command should execute successfully");

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("Invalid sort field"), "{args:?}: {stderr}");
    }
}

#[test]
fn test_blocks_missing_target_is_runtime_error() {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");

    for args in [
        &["add", "New", "--blocks", "PROJ-404"][..],
        &["add", "New", "--blocks", "PROJ-404", "--json"],
        &["update", "PROJ-1", "--blocks", "PROJ-404"],
        &["update", "PROJ-1", "--blocks", "PROJ-404", "--json"],
        &["update", "PROJ-1", "--remove-blocks", "PROJ-404"],
        &["update", "PROJ-1", "--remove-blocks", "PROJ-404", "--json"],
    ] {
        let output = env
            .pebble()
            .args(args)
            .output()
            .expect("pebble command should execute successfully");

        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("not found"), "{args:?}: {stderr}");
    }
}

#[test]
fn test_directory_flag_missing_path_is_runtime_error() {
    let env = setup_test_env();

    for args in [
        &["-C", "no-such-dir", "list"][..],
        &["-C", "no-such-dir", "list", "--json"],
    ] {
        let output = env
            .pebble()
            .args(args)
            .output()
            .expect("pebble command should execute successfully");

        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("no-such-dir"), "{args:?}: {stderr}");
    }
}

#[test]
fn test_update_missing_id_is_runtime_error() {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");

    let output = env
        .pebble()
        .args([
            "update", "PROJ-404", "--status", "done", "--json", "--dir", "tasks",
        ])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_search_missing_query_is_usage_error() {
    let output = pebble()
        .args(["search"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_show_missing_id_arg_is_usage_error() {
    let output = pebble()
        .args(["show"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_init_absolute_dir_is_usage_error() {
    let temp = tempfile::tempdir().expect("Failed to create temp dir");

    let output = pebble()
        .current_dir(temp.path())
        .args(["init", "--dir", "/absolute/path"])
        .output()
        .expect("pebble command should execute successfully");

    // validate_tasks_dir wraps in UsageError, so exit code is 2.
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn test_guessed_subcommands_suggest_right_command() {
    let cases: &[(&[&str], &str)] = &[
        (&["ready"], "list --is-ready"),
        (&["done"], "update <id> --status done"),
        (&["done", "PROJ-123"], "update PROJ-123 --status done"),
        (
            &["--json", "done", "PROJ-123"],
            "update PROJ-123 --status done",
        ),
        (&["fix"], "check --fix"),
    ];

    for (args, expected_suggestion) in cases {
        let output = pebble()
            .args(*args)
            .output()
            .expect("pebble command should execute successfully");

        assert_eq!(
            output.status.code(),
            Some(2),
            "expected usage error exit code for {args:?}"
        );
        assert!(
            output.stdout.is_empty(),
            "expected empty stdout for {args:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(expected_suggestion),
            "expected stderr for {args:?} to contain '{expected_suggestion}', got:\n{stderr}"
        );
        assert!(
            !stderr.contains("similar subcommand"),
            "expected no misleading similar-subcommand tip for {args:?}, got:\n{stderr}"
        );
    }
}

#[test]
fn test_issue_subcommand_has_no_suggestion() {
    let output = pebble()
        .args(["issue"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unrecognized subcommand 'issue'"),
        "expected unrecognized subcommand error, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("tip:"),
        "expected no suggestion for 'issue', got:\n{stderr}"
    );
}

#[test]
fn test_global_flag_value_named_done_does_not_steal_suggestion() {
    let output = pebble()
        .args(["--dir", "done", "ready"])
        .output()
        .expect("pebble command should execute successfully");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("list --is-ready"),
        "expected suggestion for 'ready', got:\n{stderr}"
    );
    assert!(
        !stderr.contains("--status done"),
        "expected '--dir done' not to be treated as subcommand, got:\n{stderr}"
    );
}

#[test]
fn test_runtime_error_prints_its_causes() -> Result<()> {
    let env = setup_test_env();
    fs::write(env.root.join(".pebble/config.toml"), "tasks-dir = [\n")?;

    let output = env.pebble().arg("list").output()?;

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = stderr.lines().collect();
    assert!(
        lines[0].starts_with("Error: Can't load config file '"),
        "{stderr}"
    );
    assert!(
        lines[1].starts_with("  Caused by: TOML parse error at line 1"),
        "{stderr}"
    );
    // The cause has several lines, which stay aligned under it.
    assert!(lines.contains(&"    1 | tasks-dir = ["), "{stderr}");
    assert!(lines.iter().all(|line| !line.trim().is_empty()), "{stderr}");
    assert!(!stderr.contains(".rs"), "{stderr}");
    Ok(())
}

#[test]
fn test_rust_backtrace_adds_the_source_line() -> Result<()> {
    let env = setup_test_env();

    let output = env
        .pebble()
        .env("RUST_BACKTRACE", "1")
        .args(["--dir", ".pebble/config.toml", "list"])
        .output()?;

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("Error: Tasks path"), "{stderr}");
    assert!(stderr.contains("context.rs:"), "{stderr}");
    Ok(())
}
