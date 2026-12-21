//! Text output must not pass on control characters from tasks, file names or arguments.

use crate::integration::support::{TaskBuilder, TestEnv, setup_test_env};
use anyhow::Result;
use std::fs;
use std::process::Output;

/// Colors the text, then forges a line, then overwrites it.
const HOSTILE: &str = "x\u{1b}[31m\nFORGED\rover";
/// The same, for a body, where a newline is allowed.
const HOSTILE_BODY: &str = "x\u{1b}[31m\nbody\rover";

/// `HOSTILE`, as it should look in output.
const HOSTILE_SHOWN: &str = "x␛[31m␊FORGED␍over";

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
            !line.contains(char::is_control),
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
        &["check"],
        &["check", "--fix"],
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
        format!("{HOSTILE_SHOWN} {HOSTILE_SHOWN} (todo)\n")
    );
    Ok(())
}

#[test]
fn test_check_shows_hostile_findings_on_one_line_each() -> Result<()> {
    let args = &["check"];
    let text = assert_sanitized(args, &run_with_hostile_tasks(args)?);
    for expected in [
        format!("tasks/done{HOSTILE_SHOWN}.md: "),
        format!("Dangling reference in 'needs': 'dangling{HOSTILE_SHOWN}' not found\n"),
    ] {
        assert!(text.contains(&expected), "{expected:?} not in {text}");
    }
    Ok(())
}

#[test]
fn test_errors_sanitize_hostile_arguments() -> Result<()> {
    for args in [
        &["show", "T-1\n\u{1b}[31m\nFORGED"][..],
        &["update", HOSTILE, "--priority", "1"],
        &["list", "--sort", HOSTILE],
        &["add", "Title", "--blocks", HOSTILE],
        &["config", "get", HOSTILE],
        &["--config", HOSTILE, "list"],
        &["--dir", HOSTILE, "list"],
        &["--dir", HOSTILE, "check"],
        &["-C", HOSTILE, "list"],
    ] {
        let env = setup_test_env();
        for backtrace in ["0", "1"] {
            let output = env
                .pebble()
                .env("RUST_BACKTRACE", backtrace)
                .args(args)
                .output()?;
            assert!(!output.status.success(), "{args:?} should fail");
            assert_sanitized(args, &output);
        }
    }
    Ok(())
}

#[test]
fn test_empty_search_sanitizes_hostile_query() -> Result<()> {
    let env = setup_test_env();
    let args = &["search", "T-1\n\u{1b}[31m\nFORGED"];
    let output = env.pebble().args(args).output()?;
    assert!(output.status.success(), "{args:?} should succeed");
    assert!(output.stdout.is_empty());
    let text = assert_sanitized(args, &output);
    assert_eq!(text.lines().count(), 1, "{text}");
    Ok(())
}

#[test]
fn test_load_failure_is_one_line_per_hostile_file() -> Result<()> {
    let env = setup_test_env();
    let duplicate = "id: \"x\\e[31m\\nFORGED\"\ntitle: x\nstatus: todo";
    for (name, yaml) in [
        ("1", "title: No ID"),
        ("2", "id: x\ntitle: x\nstatus: \"x\\e[31m\\nFORGED\""),
        ("3", duplicate),
        ("4", duplicate),
    ] {
        let path = env.tasks_dir.join(format!("{name}{HOSTILE}.md"));
        fs::write(path, format!("---\n{yaml}\n---\n"))?;
    }

    let args = &["list"];
    let output = env.pebble().args(args).output()?;

    let text = assert_sanitized(args, &output);
    // The heading, two files that don't load, and one duplicate ID.
    assert_eq!(text.lines().count(), 4, "{text}");
    assert!(
        text.starts_with("Error: Failed to load task files:\n  "),
        "{text}"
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
fn test_json_escapes_hostile_text_but_keeps_its_value() -> Result<()> {
    // JSON encoders don't have to escape these, but they can control a terminal.
    let id = "x\u{9b}31m\u{7f}";
    // YAML doesn't allow them unescaped either.
    let yaml_id = r"x\u009b31m\u007f";
    for args in [
        &["list", "--json"][..],
        &["next", "--json"],
        &["search", "x", "--json"],
        &["show", id, "--json"],
        &["show", id, "--path-only", "--json"],
        &["update", id, "--priority", "1", "--json"],
        &["check", "--json"],
    ] {
        let env = setup_test_env();
        for (name, yaml) in [
            (
                id,
                format!("id: \"{yaml_id}\"\ntitle: \"{yaml_id}\"\nstatus: todo"),
            ),
            (
                "T-2",
                format!("id: T-2\ntitle: x\nstatus: todo\nneeds: [\"no{yaml_id}\"]"),
            ),
        ] {
            let path = env.tasks_dir.join(format!("{name}.md"));
            fs::write(path, format!("---\n{yaml}\n---\n{id}\n"))?;
        }

        let output = env.pebble().args(args).output()?;

        let stdout = String::from_utf8(output.stdout)?;
        assert!(
            !stdout.trim_end().contains(char::is_control),
            "{args:?} printed a control character: {stdout:?}"
        );
        let json: serde_json::Value = serde_json::from_str(&stdout)?;
        assert!(contains_text(&json, id), "{args:?} lost {id:?}: {json}");
    }
    Ok(())
}

/// Returns whether a string in `json` contains `text`.
fn contains_text(json: &serde_json::Value, text: &str) -> bool {
    match json {
        serde_json::Value::String(string) => string.contains(text),
        serde_json::Value::Array(values) => values.iter().any(|value| contains_text(value, text)),
        serde_json::Value::Object(fields) => {
            fields.values().any(|value| contains_text(value, text))
        }
        _ => false,
    }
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
        "x␛[31m\nFORGED␍over\n"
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

    fs::write(env.root.join(HOSTILE), "not a directory")?;
    let output = env
        .pebble()
        .env("CLICOLOR_FORCE", "1")
        .args(["--dir", HOSTILE, "list"])
        .output()?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Error:\u{1b}[0m Tasks"), "{stderr:?}");
    assert!(stderr.contains("x␛[31m"), "{stderr:?}");
    Ok(())
}

#[test]
fn test_bidirectional_controls_are_shown_as_they_are() -> Result<()> {
    // The right-to-left mark keeps the "!" with the Hebrew word, and the isolate keeps "isolated"
    // from changing the order of the text around it.
    let text = "שלום!\u{200f} (v2) \u{2067}isolated\u{2069}";
    let env = setup_test_env();
    TaskBuilder::new("T-1")
        .title(text)
        .body(text)
        .write(&env.tasks_dir);

    let output = env.pebble().args(["list"]).output()?;
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!("T-1 {text} (todo)\n")
    );

    let output = env.pebble().args(["show", "T-1"]).output()?;
    let stdout = String::from_utf8(output.stdout)?;
    assert!(
        stdout.starts_with(&format!("Task: {text} (T-1)\n")),
        "{stdout}"
    );
    assert!(stdout.ends_with(&format!("\n{text}\n")), "{stdout}");

    let output = env.pebble().args(["list", "--json"]).output()?;
    let stdout = String::from_utf8(output.stdout)?;
    assert!(
        stdout.contains(&format!("\"title\":\"{text}\"")),
        "{stdout}"
    );
    Ok(())
}
