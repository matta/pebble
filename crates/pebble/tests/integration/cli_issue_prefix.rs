//! Validation of `issue-prefix` in `init`, `add`, `check`, and read commands.

use super::support::{TaskBuilder, TestEnv, setup_test_env};
use anyhow::{Context, Result};
use assert_cmd::Command;
use assert_cmd::cargo_bin;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Output;

fn run_init(dir: &Path, args: &[&str]) -> Result<Output> {
    Ok(Command::new(cargo_bin!())
        .current_dir(dir)
        .env_remove("PEBBLE_CONFIG")
        .args(args)
        .output()?)
}

fn write_config(env: &TestEnv, content: &str) -> Result<()> {
    fs::write(env.root.join(".pebble/config.toml"), content)?;
    Ok(())
}

#[test]
fn test_init_rejects_invalid_issue_prefix_and_writes_nothing() -> Result<()> {
    let invalid = [
        "",
        " ",
        "-bad",
        "_bad",
        "a_b",
        "a b",
        "a/../b",
        r#"a"b"#,
        r#"a\b"#,
        "a\nb",
        "pebl\u{009b}",
        "pebl\u{0430}",
    ];
    for prefix in invalid {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let arg = format!("--issue-prefix={prefix}");
        let output = run_init(root, &["init", &arg])?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "prefix={prefix:?}: {stderr}");
        assert!(output.stdout.is_empty(), "prefix={prefix:?}");
        assert!(
            stderr.contains("issue-prefix"),
            "prefix={prefix:?}: {stderr}"
        );
        assert!(
            !root.join(".pebble").exists(),
            "prefix={prefix:?} should not create .pebble"
        );
        assert!(
            !root.join("docs").exists(),
            "prefix={prefix:?} should not create docs"
        );
    }
    Ok(())
}

#[test]
fn test_init_accepts_valid_issue_prefix() -> Result<()> {
    for prefix in ["PROJ", "pebl", "my-proj-2", "0abc"] {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let arg = format!("--issue-prefix={prefix}");
        let output = run_init(root, &["init", &arg])?;
        assert!(
            output.status.success(),
            "prefix={prefix:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let check = run_init(root, &["check"])?;
        assert!(
            check.status.success(),
            "prefix={prefix:?}: {}",
            String::from_utf8_lossy(&check.stderr)
        );
    }
    Ok(())
}

#[test]
fn test_bad_issue_prefix_in_config_refused_by_add_reported_by_check_read_ok() -> Result<()> {
    let invalid = ["", "a_b", "a b", "a/../b", "-bad", "pebl\u{009b}"];
    for prefix in invalid {
        let env = setup_test_env();
        let active_dir = env.tasks_dir.join("active");
        fs::create_dir_all(&active_dir)?;
        TaskBuilder::new("PROJ-1")
            .body("searchable")
            .write(&active_dir);
        write_config(
            &env,
            &format!(
                "tasks-dir = \"tasks\"\nissue-prefix = {}\n",
                serde_json::json!(prefix)
            ),
        )?;

        // `add` refuses a bad issue-prefix and writes no new task file.
        let before_count = fs::read_dir(&active_dir)?.count();
        let add = env.pebble().args(["add", "New task"]).output()?;
        assert_eq!(add.status.code(), Some(1), "prefix={prefix:?}");
        assert!(add.stdout.is_empty(), "prefix={prefix:?}");
        let add_err = String::from_utf8_lossy(&add.stderr);
        assert!(
            add_err.contains("issue-prefix"),
            "prefix={prefix:?}: {add_err}"
        );
        assert_eq!(fs::read_dir(&active_dir)?.count(), before_count);

        // `check` reports it as a finding with line number and code.
        let check = env.pebble().args(["check"]).output()?;
        assert_eq!(check.status.code(), Some(1), "prefix={prefix:?}");
        let check_err = String::from_utf8_lossy(&check.stderr);
        assert!(
            check_err.contains(".pebble/config.toml:2: Invalid 'issue-prefix':"),
            "prefix={prefix:?}: {check_err}"
        );

        for args in [&["check", "--json"][..], &["check", "--fix", "--json"]] {
            let out = env.pebble().args(args).output()?;
            assert_eq!(out.status.code(), Some(1), "{args:?} prefix={prefix:?}");
            let payload: Value = serde_json::from_slice(&out.stdout)?;
            assert_eq!(payload["ok"], Value::Bool(false));
            let errors = payload["errors"]
                .as_array()
                .context("errors should be an array")?;
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0]["file"], ".pebble/config.toml");
            assert_eq!(errors[0]["line"], 2);
            assert_eq!(errors[0]["code"], "invalid_issue_prefix");
            assert!(
                errors[0]["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(&format!("'{prefix}'"))),
                "{errors:?}"
            );
        }

        // Read/other commands still work.
        for args in [
            &["list"][..],
            &["next"],
            &["show", "PROJ-1"],
            &["search", "searchable"],
            &["update", "PROJ-1", "--priority", "1"],
            &["config", "get", "issue-prefix"],
        ] {
            let out = env.pebble().args(args).output()?;
            assert!(
                out.status.success(),
                "{args:?} prefix={prefix:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
    Ok(())
}

#[test]
fn test_init_with_existing_config_refuses_bad_issue_prefix_when_creating_first_task() -> Result<()>
{
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::create_dir_all(root.join(".pebble"))?;
    fs::write(
        root.join(".pebble/config.toml"),
        "tasks-dir = \"tasks\"\nissue-prefix = \"a_b\"\n",
    )?;

    let output = run_init(root, &["init"])?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("issue-prefix"), "{stderr}");
    assert!(
        !root.join("tasks").exists(),
        "should not create tasks dir on bad issue-prefix"
    );
    assert!(
        !root.join(".pebble/AGENTS.md").exists(),
        "should not write AGENTS.md when refusing init"
    );
    Ok(())
}

#[test]
fn test_check_reports_invalid_issue_prefix_in_explicit_config_and_sanitizes_text() -> Result<()> {
    let env = setup_test_env();
    let hostile = "bad\u{1b}[31m\nFORGED";
    fs::write(
        env.root.join("other.toml"),
        format!(
            "tasks-dir = \"tasks\"\nissue-prefix = {}\n",
            serde_json::json!(hostile)
        ),
    )?;

    let human = env
        .pebble()
        .args(["--config", "other.toml", "check"])
        .output()?;
    assert_eq!(human.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains("other.toml:2: Invalid 'issue-prefix': 'bad␛[31m␊FORGED'"),
        "{stderr}"
    );
    assert!(!stderr.lines().any(|line| line.starts_with("FORGED")));

    let json_out = env
        .pebble()
        .args(["--config", "other.toml", "check", "--json"])
        .output()?;
    assert_eq!(json_out.status.code(), Some(1));
    let payload: Value = serde_json::from_slice(&json_out.stdout)?;
    assert_eq!(payload["errors"][0]["file"], "other.toml");
    assert_eq!(payload["errors"][0]["line"], 2);
    assert_eq!(payload["errors"][0]["code"], "invalid_issue_prefix");
    let message = payload["errors"][0]["message"]
        .as_str()
        .context("message should be a string")?;
    assert!(message.contains(hostile), "{message:?}");
    Ok(())
}
