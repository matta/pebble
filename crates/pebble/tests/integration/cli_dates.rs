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
