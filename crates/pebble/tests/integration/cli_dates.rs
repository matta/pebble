//! Tests for the dates of a task.

use super::support::{TestEnv, setup_test_env};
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
