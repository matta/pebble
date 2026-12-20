//! Validation of task IDs and Windows-safe generated filenames.

use super::support::{TaskBuilder, setup_test_env};
use anyhow::{Context, Result};
use serde_json::Value;
use std::fmt::Write as _;
use std::fs;

/// Quotes `value` as a YAML 1.2 double-quoted string, escaping C1 controls (such as U+009B)
/// that YAML does not allow unescaped.
fn yaml_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '"' => out.push_str(r#"\""#),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn test_check_accepts_valid_task_ids_including_uppercase_and_historical_underscore() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    for id in ["PROJ-123", "pebl-fFdi_z", "pebl--yb8d4", "a", "0", "A_B-1"] {
        TaskBuilder::new(id).write(&active_dir);
    }

    let check = env.pebble().args(["check"]).output()?;
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    Ok(())
}

#[test]
fn test_check_reports_invalid_task_ids_in_text_json_and_fix() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let bad_ids = [
        ("c1", "demo-r2s\u{009b}"),
        ("zwsp", "demo\u{200b}r2s"),
        ("nbsp", "demo\u{00a0}r2s"),
        ("cyrillic", "pebl-\u{0430}bc"),
        ("leading-dash", "-bad"),
        ("leading-underscore", "_bad"),
        ("space", "a b"),
        ("slash", "a/b"),
    ];
    let mut originals = Vec::new();
    for (filename, id) in bad_ids {
        let path = active_dir.join(format!("{filename}.md"));
        let content = format!(
            "---\nid: {}\ntitle: Bad ID\nstatus: todo\ncreated_at: 2026-03-01T00:00:00Z\n---\n",
            yaml_quote(id)
        );
        fs::write(&path, &content)?;
        originals.push((path, content));
    }

    let human = env.pebble().args(["check"]).output()?;
    assert_eq!(human.status.code(), Some(1));
    assert!(human.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains(&format!("Found {} issue(s).", bad_ids.len())),
        "{stderr}"
    );
    assert!(stderr.contains("Invalid task ID: '-bad'"), "{stderr}");
    assert!(stderr.contains("Invalid task ID: '_bad'"), "{stderr}");
    assert!(stderr.contains("Invalid task ID: 'a b'"), "{stderr}");
    assert!(stderr.contains("Invalid task ID: 'a/b'"), "{stderr}");

    let json_out = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(json_out.status.code(), Some(1));
    let payload: Value = serde_json::from_slice(&json_out.stdout)?;
    assert_eq!(payload["ok"], Value::Bool(false));
    assert_eq!(payload["detected"], bad_ids.len());
    assert_eq!(payload["parsed"], bad_ids.len());
    let errors = payload["errors"]
        .as_array()
        .context("errors should be an array")?;
    assert_eq!(errors.len(), bad_ids.len(), "{errors:?}");
    assert!(errors.iter().all(|e| e["code"] == "invalid_id"));
    assert!(errors.iter().all(|e| e["line"].is_null()));

    for (_, id) in bad_ids {
        assert!(
            errors.iter().any(|e| {
                e["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(&format!("'{id}'")))
            }),
            "missing raw id {id:?} in {errors:?}"
        );
    }

    // `check --fix` is report-only for invalid IDs and never rewrites them.
    let fix = env.pebble().args(["check", "--fix"]).output()?;
    assert_eq!(fix.status.code(), Some(1));
    for (path, original) in originals {
        assert_eq!(fs::read_to_string(&path)?, original);
    }
    Ok(())
}

#[test]
fn test_check_preserves_raw_invalid_id_in_json_and_sanitizes_in_text() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let hostile = "bad\u{1b}[31m\nFORGED";
    let content = format!(
        "---\nid: {}\ntitle: Hostile\nstatus: todo\ncreated_at: 2026-03-01T00:00:00Z\n---\n",
        yaml_quote(hostile)
    );
    fs::write(active_dir.join("hostile.md"), content)?;

    let human = env.pebble().args(["check"]).output()?;
    assert_eq!(human.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains("Invalid task ID: 'bad␛[31m␊FORGED'"),
        "{stderr}"
    );
    assert!(!stderr.lines().any(|line| line.starts_with("FORGED")));

    let json_out = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(json_out.status.code(), Some(1));
    let payload: Value = serde_json::from_slice(&json_out.stdout)?;
    let message = payload["errors"][0]["message"]
        .as_str()
        .context("message should be a string")?;
    assert!(message.contains(hostile), "{message:?}");
    Ok(())
}

#[test]
fn test_other_commands_still_work_on_tasks_with_invalid_ids() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let id = "demo-r2s\u{009b}";
    let content = format!(
        "---\nid: {}\ntitle: Hidden char\nstatus: todo\ncreated_at: 2026-03-01T00:00:00Z\n---\n\nsearchable body\n",
        yaml_quote(id)
    );
    fs::write(active_dir.join("hidden.md"), content)?;

    for args in [
        &["list", "--json"][..],
        &["next", "--json"],
        &["show", id, "--json"],
        &["search", "searchable", "--json"],
        &["update", id, "--status", "in_progress", "--json"],
    ] {
        let output = env.pebble().args(args).output()?;
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(())
}

#[test]
fn test_add_avoids_windows_reserved_filenames() -> Result<()> {
    let env = setup_test_env();
    for (title, expected_name) in [
        ("CON", "con-task.md"),
        ("nul", "nul-task.md"),
        ("PRN", "prn-task.md"),
        ("AUX", "aux-task.md"),
        ("com1", "com1-task.md"),
        ("LPT9.", "lpt9-task.md"),
    ] {
        let output = env.pebble().args(["add", title, "--json"]).output()?;
        assert!(
            output.status.success(),
            "title={title:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let task: Value = serde_json::from_slice(&output.stdout)?;
        let path = task["path"].as_str().context("path should be a string")?;
        assert!(
            path.ends_with(expected_name),
            "title={title:?} expected path ending in {expected_name:?}, got {path:?}"
        );
    }
    Ok(())
}
