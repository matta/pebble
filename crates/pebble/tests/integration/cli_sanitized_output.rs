//! Text output must not pass on control characters from tasks, file names or arguments.

use crate::integration::support::{TaskBuilder, TestEnv, setup_test_env};
use anyhow::Result;
use std::fs;
use std::process::Output;

/// Colors the text, then forges a line, then hides and reorders text.
const HOSTILE: &str = "x\u{1b}[31m\nFORGED\rover\u{202e}";
/// The same, for a body, where a newline is allowed.
const HOSTILE_BODY: &str = "x\u{1b}[31m\nbody\rover\u{202e}";

/// `HOSTILE`, as it should look in output.
const HOSTILE_SHOWN: &str = "x␛[31m␊FORGED␍over\u{fffd}";

/// The ID of a closed task.
const HOSTILE_DONE: &str = "done\u{1b}[31m\nFORGED";

/// Writes tasks that have hostile text in every field, and in their file names.
fn write_hostile_tasks(env: &TestEnv) -> Result<()> {
    TaskBuilder::new(HOSTILE)
        .title(HOSTILE)
        .needs(&[HOSTILE_DONE])
        .tags(&[HOSTILE])
        .body(HOSTILE_BODY)
        .write(&env.tasks_dir);
    let done = serde_json::json!({
        "id": HOSTILE_DONE,
        "title": HOSTILE,
        "status": "done",
        "created_at": "2024-01-01T00:00:00Z",
        "resolved_at": "2024-01-01T00:00:00Z",
        "needs": [format!("dangling{HOSTILE}")],
        format!("key{HOSTILE}"): 1,
    });
    let name = format!("done{HOSTILE}.md");
    fs::write(env.tasks_dir.join(name), format!("---\n{done}\n---\n"))?;
    Ok(())
}

fn assert_sanitized(args: &[&str], output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}{stderr}");
    assert!(!text.is_empty(), "{args:?} should print something");
    for line in text.lines() {
        assert!(
            !line.contains(|c: char| c.is_control() || c == '\u{202e}'),
            "{args:?} printed a control character: {line:?}"
        );
        assert!(
            !line.starts_with("FORGED"),
            "{args:?} forged a line: {text}"
        );
    }
    text
}

fn run_with_hostile_tasks(args: &[&str]) -> Result<Output> {
    let env = setup_test_env();
    write_hostile_tasks(&env)?;
    Ok(env.pebble().args(args).output()?)
}

#[test]
fn test_commands_sanitize_hostile_tasks() -> Result<()> {
    for args in [
        &["list"][..],
        &["list", "--all"],
        &["next"],
        &["search", "body"],
        &["show", HOSTILE],
        &["show", HOSTILE_DONE],
        &["update", HOSTILE, "--priority", "1"],
        &["archive"],
        &["add", HOSTILE],
    ] {
        assert_sanitized(args, &run_with_hostile_tasks(args)?);
    }
    Ok(())
}

#[test]
fn test_list_shows_hostile_text_on_one_line() -> Result<()> {
    let output = run_with_hostile_tasks(&["list"])?;
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{HOSTILE_SHOWN} {HOSTILE_SHOWN} (Todo)\n")
    );
    Ok(())
}

#[test]
fn test_show_keeps_line_breaks_and_tabs_in_the_body() -> Result<()> {
    let env = setup_test_env();
    let body = "Don't \"escape\"\n\n\tthis\r\nor this";
    TaskBuilder::new("T-1").body(body).write(&env.tasks_dir);

    let output = env.pebble().args(["show", "T-1"]).output()?;

    assert!(
        String::from_utf8_lossy(&output.stdout).ends_with(&format!("\n\n{body}\n")),
        "{output:?}"
    );
    Ok(())
}

#[test]
fn test_show_path_only_prints_the_raw_path() -> Result<()> {
    let output = run_with_hostile_tasks(&["show", HOSTILE, "--path-only"])?;
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("tasks/{HOSTILE}.md\n")
    );
    Ok(())
}

#[test]
fn test_hostile_issue_prefix_is_sanitized() -> Result<()> {
    let env = setup_test_env();
    let config = format!(
        "tasks-dir = \"tasks\"\nissue-prefix = {}\n",
        serde_json::json!(HOSTILE)
    );
    fs::write(env.root.join(".pebble/config.toml"), config)?;

    let args = &["add", "Title"];
    let output = env.pebble().args(args).output()?;
    assert_sanitized(args, &output);

    let output = env
        .pebble()
        .args(["config", "get", "issue-prefix"])
        .output()?;
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "x␛[31m\nFORGED␍over\u{fffd}\n"
    );
    Ok(())
}

#[test]
fn test_init_sanitizes_the_project_directory() -> Result<()> {
    let env = setup_test_env();
    let dir = env.root.join(HOSTILE);
    fs::create_dir(&dir)?;

    let args = &["init"];
    let output = env.pebble().current_dir(dir).args(args).output()?;
    assert_sanitized(args, &output);
    Ok(())
}

// `CLICOLOR_FORCE` stands in for a terminal.
#[test]
fn test_color_is_added_after_sanitizing() -> Result<()> {
    let env = setup_test_env();
    write_hostile_tasks(&env)?;

    let output = env
        .pebble()
        .env("CLICOLOR_FORCE", "1")
        .args(["show", HOSTILE])
        .output()?;

    let first_line = format!("Task: \u{1b}[1m{HOSTILE_SHOWN}\u{1b}[0m ({HOSTILE_SHOWN})\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with(&first_line), "{stdout:?}");
    assert_eq!(stdout.matches('\u{1b}').count(), 2, "{stdout:?}");
    Ok(())
}
