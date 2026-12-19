use anyhow::Result;
use predicates::prelude::*;
use std::fs;

use super::support::{TestEnv, setup_test_env};
use std::path::PathBuf;

#[test]
fn test_check_fix_normalizes_frontmatter() -> Result<()> {
    let env = setup_test_env();

    // Create a "dirty" task file manually:
    // - empty needs/tags lists
    // - no trailing newline
    let dirty_content = "---
id: pebl-dirty
title: Dirty Task
status: todo
created_at: 2026-03-01T00:00:00+00:00
needs: []
tags: []
---
Body content"; // No trailing newline here

    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let task_path = active_dir.join("dirty-task.md");
    fs::write(&task_path, dirty_content)?;

    // 1. pebble check should fail
    env.pebble()
        .arg("check")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Task file is not canonical"));

    // 2. pebble check --fix should succeed
    env.pebble()
        .args(["check", "--fix"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fixed 1 task(s)"));

    // 3. Verify file content is now normalized
    let normalized_content = fs::read_to_string(&task_path)?;
    assert!(!normalized_content.contains("needs: []"));
    assert!(!normalized_content.contains("tags: []"));
    assert!(
        normalized_content.ends_with('\n'),
        "file should end with exactly one newline"
    );
    assert!(
        !normalized_content.ends_with("\n\n"),
        "file should not end with multiple newlines"
    );
    assert!(normalized_content.contains("---"));

    // 4. pebble check should now pass
    env.pebble()
        .arg("check")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Checked 1 task files. No problems found.",
        ));

    Ok(())
}

#[test]
fn test_check_fix_normalizes_missing_newline() -> Result<()> {
    let env = setup_test_env();

    // Create a task file with correct frontmatter but missing trailing newline
    let content = "---
id: pebl-nonl
title: No Newline
status: todo
created_at: 2026-03-01T00:00:00+00:00
---
Body without newline";

    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let task_path = active_dir.join("nonl.md");
    fs::write(&task_path, content)?;

    // 1. pebble check should fail due to missing newline
    env.pebble()
        .arg("check")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Task file is not canonical"));

    // 2. pebble check --fix should succeed
    env.pebble().args(["check", "--fix"]).assert().success();

    // 3. Verify file content now has a newline and is trimmed
    let normalized_content = fs::read_to_string(&task_path)?;
    assert!(
        normalized_content.ends_with('\n'),
        "file should have a trailing newline"
    );
    // The canonical output will have the body trimmed and separated by a blank line.
    assert!(
        normalized_content.contains("---\n\nBody without newline\n"),
        "body should be separated by a blank line and followed by a newline"
    );

    Ok(())
}

#[test]
fn test_check_fix_normalizes_extra_newlines() -> Result<()> {
    let env = setup_test_env();

    // Create a task file with multiple trailing newlines
    let content = "---
id: pebl-extra-nl
title: Extra Newlines
status: todo
created_at: 2026-03-01T00:00:00+00:00
---
Body with extra newlines\n\n\n";

    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let task_path = active_dir.join("extra-nl.md");
    fs::write(&task_path, content)?;

    // Verify written content is actually dirty
    let written = fs::read_to_string(&task_path)?;
    assert!(
        written.ends_with("\n\n\n"),
        "test setup should create extra newlines"
    );

    // 1. pebble check should fail
    env.pebble()
        .arg("check")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Task file is not canonical"));

    // 2. pebble check --fix should succeed
    env.pebble().args(["check", "--fix"]).assert().success();

    // 3. Verify file content now has exactly one newline
    let normalized_content = fs::read_to_string(&task_path)?;
    assert!(
        normalized_content.ends_with('\n'),
        "file should end with exactly one newline"
    );
    assert!(
        !normalized_content.ends_with("\n\n"),
        "file should not have extra newlines"
    );

    Ok(())
}

fn seed_legacy_yaml_env() -> Result<(TestEnv, PathBuf, PathBuf)> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    let archive_dir = env.tasks_dir.join("archive");
    fs::create_dir_all(&active_dir)?;
    fs::create_dir_all(&archive_dir)?;

    let archive_path = archive_dir.join("legacy-done.md");
    let active_path = active_dir.join("legacy-todo.md");
    fs::write(
        &archive_path,
        "---\nid: PROJ-OLD-DONE\ntitle: Legacy Archived YAML\nstatus: done\npriority: 3\ncreated_at: 2026-01-01T00:00:00+00:00\nresolved_at: 2026-01-02T00:00:00+00:00\ntags:\n  - legacy\n---\n\nArchived YAML body\n",
    )?;
    fs::write(
        &active_path,
        "---\nid: PROJ-OLD-TODO\ntitle: Legacy Active YAML\nstatus: todo\npriority: 1\ncreated_at: 2026-01-03T00:00:00+00:00\nneeds:\n  - PROJ-OLD-DONE\ntags:\n  - yaml\n  - migration\n---\n\nActive YAML body\n",
    )?;

    Ok((env, archive_path, active_path))
}

#[test]
fn test_legacy_yaml_active_and_archive_read_and_fix_migration() -> Result<()> {
    let (env, archive_path, active_path) = seed_legacy_yaml_env()?;

    // 1. Read commands seamlessly handle legacy YAML files
    let before_list = env.pebble().args(["list", "--all", "--json"]).output()?;
    assert!(before_list.status.success());
    let before_list_json: serde_json::Value = serde_json::from_slice(&before_list.stdout)?;
    assert_eq!(before_list_json["tasks"].as_array().map(Vec::len), Some(2));

    let next_out = env.pebble().args(["next", "--json"]).output()?;
    assert!(next_out.status.success());
    let next_json: serde_json::Value = serde_json::from_slice(&next_out.stdout)?;
    assert_eq!(next_json["tasks"][0]["id"], "PROJ-OLD-TODO");

    env.pebble()
        .args(["show", "PROJ-OLD-DONE"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Archived YAML body"));

    env.pebble()
        .args(["search", "Legacy Active", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("PROJ-OLD-TODO"));

    // 2. pebble check flags legacy YAML files as uncanonical_file
    let check_out = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(check_out.status.code(), Some(1));
    let check_json: serde_json::Value = serde_json::from_slice(&check_out.stdout)?;
    let errors = check_json["errors"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("errors should be an array"))?;
    assert_eq!(errors.len(), 2);
    assert!(errors.iter().all(|e| e["code"] == "uncanonical_file"));

    // 3. pebble check --fix converts both active/ and archive/ tasks to canonical JSON
    env.pebble()
        .args(["check", "--fix"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fixed 2 task(s)."));

    for path in [&archive_path, &active_path] {
        let content = fs::read_to_string(path)?;
        assert!(content.starts_with("---\n{\n"), "expected JSON in {path:?}");
        assert!(
            content.contains("\n}\n---\n"),
            "expected closing --- in {path:?}"
        );
    }

    // 4. Graph JSON output is identical before and after conversion, and check now passes
    let after_list = env.pebble().args(["list", "--all", "--json"]).output()?;
    assert!(after_list.status.success());
    let after_list_json: serde_json::Value = serde_json::from_slice(&after_list.stdout)?;
    assert_eq!(before_list_json, after_list_json);

    env.pebble()
        .arg("check")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Checked 2 task files. No problems found.",
        ));

    Ok(())
}
