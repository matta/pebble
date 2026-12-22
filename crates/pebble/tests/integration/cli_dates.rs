//! Tests for the dates of a task.

use super::support::{TaskBuilder, TestEnv, setup_test_env};
use anyhow::{Result, ensure};
use serde_json::Value;
use std::fs;

/// Runs pebble with `--json` and returns what it prints.
fn pebble_json(env: &TestEnv, args: &[&str]) -> Result<Value> {
    let output = env.pebble().args(args).arg("--json").output()?;
    ensure!(output.status.success(), "{args:?} failed: {output:?}");
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[test]
fn missing_dates_are_null_in_json() -> Result<()> {
    let env = setup_test_env();
    fs::write(
        env.tasks_dir.join("PROJ-1.md"),
        "---\nid: PROJ-1\ntitle: Undated\nstatus: todo\n---\n",
    )?;

    let task = pebble_json(&env, &["show", "PROJ-1"])?;
    for key in ["created_at", "modified_at", "resolved_at"] {
        assert_eq!(task.get(key), Some(&Value::Null), "{key}");
    }
    Ok(())
}

/// Runs pebble and returns the text it prints.
fn pebble_text(env: &TestEnv, args: &[&str]) -> Result<String> {
    let output = env.pebble().args(args).output()?;
    ensure!(output.status.success(), "{args:?} failed: {output:?}");
    Ok(String::from_utf8(output.stdout)?)
}

/// Writes a task last updated in March, and a newer one that was never updated.
fn write_updated_and_new_task(env: &TestEnv) {
    TaskBuilder::new("PROJ-UPDATED")
        .created_at("2024-01-01T00:00:00Z")
        .modified_at("2024-03-02T10:00:00Z")
        .write(&env.tasks_dir);
    TaskBuilder::new("PROJ-NEW")
        .created_at("2024-12-19T10:00:00Z")
        .write(&env.tasks_dir);
}

#[test]
fn creating_a_task_counts_as_modifying_it() -> Result<()> {
    let env = setup_test_env();
    write_updated_and_new_task(&env);

    for (sort, expected) in [
        ("modified_at", ["PROJ-UPDATED", "PROJ-NEW"]),
        ("-modified_at", ["PROJ-NEW", "PROJ-UPDATED"]),
    ] {
        let list = pebble_json(&env, &["list", "--sort", sort])?;
        let ids = list["tasks"].as_array().into_iter().flatten();
        let ids: Vec<&str> = ids.filter_map(|task| task["id"].as_str()).collect();
        assert_eq!(ids, expected, "--sort {sort}");
    }

    let new = pebble_json(&env, &["show", "PROJ-NEW"])?;
    assert_eq!(new["modified_at"], "2024-12-19T10:00:00+00:00");
    let updated = pebble_json(&env, &["show", "PROJ-UPDATED"])?;
    assert_eq!(updated["modified_at"], "2024-03-02T10:00:00+00:00");
    Ok(())
}

#[test]
fn update_sets_modified_at_even_if_nothing_else_changes() -> Result<()> {
    const OLD: &str = "2024-03-02T10:00:00+00:00";
    let env = setup_test_env();
    for (args, sets_date) in [
        (vec![], true),
        (vec!["--status", "in_progress"], true),
        (vec!["--add-tag", "cli"], true),
        (vec!["--remove-tag", "gone"], true),
        (vec!["--clear-priority"], true),
        (vec!["--body", "Body"], true),
        (vec!["--status", "in_progress", "--blocks", "PROJ-2"], true),
        // These only change the other task.
        (vec!["--blocks", "PROJ-2"], false),
        (vec!["--remove-blocks", "PROJ-2"], false),
    ] {
        TaskBuilder::new("PROJ-1")
            .status("in_progress")
            .modified_at(OLD)
            .tags(&["cli"])
            .write(&env.tasks_dir);
        TaskBuilder::new("PROJ-2").write(&env.tasks_dir);

        pebble_json(&env, &[&["update", "PROJ-1"], args.as_slice()].concat())?;
        let task = pebble_json(&env, &["show", "PROJ-1"])?;
        assert_eq!(task["modified_at"] != OLD, sets_date, "update {args:?}");
    }
    Ok(())
}

#[test]
fn list_shows_the_date_it_sorts_by() -> Result<()> {
    let env = setup_test_env();
    write_updated_and_new_task(&env);
    fs::write(
        env.tasks_dir.join("PROJ-UNDATED.md"),
        "---\nid: PROJ-UNDATED\ntitle: Undated\nstatus: todo\n---\n",
    )?;

    for (sort, expected) in [
        (
            "modified_at",
            "PROJ-UNDATED Undated (todo)\n\
             PROJ-UPDATED PROJ-UPDATED (todo, modified 2024-03-02)\n\
             PROJ-NEW PROJ-NEW (todo, modified 2024-12-19)\n",
        ),
        (
            "-created_at",
            "PROJ-NEW PROJ-NEW (todo, created 2024-12-19)\n\
             PROJ-UPDATED PROJ-UPDATED (todo, created 2024-01-01)\n\
             PROJ-UNDATED Undated (todo)\n",
        ),
        (
            "title",
            "PROJ-NEW PROJ-NEW (todo)\n\
             PROJ-UPDATED PROJ-UPDATED (todo)\n\
             PROJ-UNDATED Undated (todo)\n",
        ),
    ] {
        assert_eq!(pebble_text(&env, &["list", "--sort", sort])?, expected);
    }
    Ok(())
}

#[test]
fn show_prints_the_priority_and_dates_that_are_set() -> Result<()> {
    let env = setup_test_env();
    fs::write(
        env.tasks_dir.join("PROJ-1.md"),
        "---\nid: PROJ-1\ntitle: Full\nstatus: done\npriority: 5\n\
         created_at: 2024-01-01T23:30:00-02:00\nmodified_at: 2024-03-02T10:00:00Z\n\
         resolved_at: 2024-03-01T10:00:00Z\n---\n",
    )?;
    fs::write(
        env.tasks_dir.join("PROJ-2.md"),
        "---\nid: PROJ-2\ntitle: Bare\nstatus: todo\n---\n",
    )?;

    let full = pebble_text(&env, &["show", "PROJ-1"])?;
    // The day is in UTC, as in the JSON output.
    let details = "status: done\npriority: 5\ncreated: \"2024-01-02\"\n\
                   modified: \"2024-03-02\"\nresolved: \"2024-03-01\"\npath: ";
    assert!(full.contains(details), "{full}");

    let bare = pebble_text(&env, &["show", "PROJ-2"])?;
    assert!(bare.contains("status: todo\npath: "), "{bare}");
    Ok(())
}
