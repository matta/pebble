use super::support::setup_test_env;
use anyhow::Result;
use serde_json::Value;
use std::fs;
use std::path::Path;

fn write_archived_done_task(archive_dir: &Path, id: &str) -> Result<()> {
    fs::create_dir_all(archive_dir)?;
    let content = format!(
        "---\n\
         id: \"{id}\"\n\
         title: \"Archived {id}\"\n\
         status: \"done\"\n\
         created_at: \"2024-01-01T00:00:00Z\"\n\
         resolved_at: \"2024-01-02T00:00:00Z\"\n\
         ---\n\
         Body\n"
    );
    fs::write(archive_dir.join(format!("{id}.md")), content)?;
    Ok(())
}

#[test]
fn test_update_archived_metadata_keeps_file_in_archive() -> Result<()> {
    let env = setup_test_env();
    let archive_dir = env.tasks_dir.join("archive");
    write_archived_done_task(&archive_dir, "PROJ-OLD")?;

    let output = env
        .pebble()
        .args(["update", "PROJ-OLD", "--add-tag", "retro", "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(json["path"], "archive/PROJ-OLD.md");
    assert_eq!(json["status"], "done");
    assert!(archive_dir.join("PROJ-OLD.md").is_file());
    assert!(!env.tasks_dir.join("active").exists());

    let disk = fs::read_to_string(archive_dir.join("PROJ-OLD.md"))?;
    assert!(disk.contains("retro"));

    Ok(())
}

#[test]
fn test_update_reopening_archived_task_to_todo_moves_to_active() -> Result<()> {
    let env = setup_test_env();
    let archive_dir = env.tasks_dir.join("archive");
    let active_dir = env.tasks_dir.join("active");
    write_archived_done_task(&archive_dir, "PROJ-OLD")?;
    assert!(!active_dir.exists());

    let output = env
        .pebble()
        .args(["update", "PROJ-OLD", "--status", "todo", "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(json["status"], "todo");
    assert_eq!(json["path"], "active/PROJ-OLD.md");
    assert!(json["resolved_at"].is_null());
    assert!(json["modified_at"].is_string());

    assert!(!archive_dir.join("PROJ-OLD.md").exists());
    assert!(active_dir.join("PROJ-OLD.md").is_file());

    Ok(())
}

#[test]
fn test_update_reopening_archived_task_to_in_progress_moves_to_active() -> Result<()> {
    let env = setup_test_env();
    let archive_dir = env.tasks_dir.join("archive");
    let active_dir = env.tasks_dir.join("active");
    write_archived_done_task(&archive_dir, "PROJ-OLD")?;

    let output = env
        .pebble()
        .args(["update", "PROJ-OLD", "--status", "in_progress", "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(json["status"], "in_progress");
    assert_eq!(json["path"], "active/PROJ-OLD.md");
    assert!(json["resolved_at"].is_null());
    assert!(json["modified_at"].is_string());

    assert!(!archive_dir.join("PROJ-OLD.md").exists());
    assert!(active_dir.join("PROJ-OLD.md").is_file());

    Ok(())
}

#[test]
fn test_update_reopening_archived_task_handles_active_filename_collision() -> Result<()> {
    let env = setup_test_env();
    let archive_dir = env.tasks_dir.join("archive");
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;

    let existing_active = "---\n\
        id: \"PROJ-EXISTING\"\n\
        title: \"Existing\"\n\
        status: \"todo\"\n\
        created_at: \"2024-01-01T00:00:00Z\"\n\
        ---\n\
        Keep me untouched\n";
    fs::write(active_dir.join("PROJ-OLD.md"), existing_active)?;
    write_archived_done_task(&archive_dir, "PROJ-OLD")?;

    let output = env
        .pebble()
        .args(["update", "PROJ-OLD", "--status", "todo", "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(json["path"], "active/PROJ-OLD-2.md");

    assert!(!archive_dir.join("PROJ-OLD.md").exists());
    assert!(active_dir.join("PROJ-OLD-2.md").is_file());
    assert_eq!(
        fs::read_to_string(active_dir.join("PROJ-OLD.md"))?,
        existing_active
    );

    Ok(())
}

#[test]
fn test_check_healthy_with_active_subfolders_and_archived_dependency() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    let active_sub_dir = active_dir.join("sub");
    let archive_dir = env.tasks_dir.join("archive");
    fs::create_dir_all(&active_sub_dir)?;
    fs::create_dir_all(&archive_dir)?;

    let archived = r#"---
{
  "id": "PROJ-DONE",
  "title": "Done Archived",
  "status": "done",
  "created_at": "2024-01-01T00:00:00+00:00",
  "resolved_at": "2024-01-02T00:00:00+00:00"
}
---
"#;
    let active_root = r#"---
{
  "id": "PROJ-ACT",
  "title": "Active Task",
  "status": "todo",
  "created_at": "2024-01-03T00:00:00+00:00",
  "needs": [
    "PROJ-DONE"
  ]
}
---
"#;
    let active_sub = r#"---
{
  "id": "PROJ-SUB",
  "title": "Subfolder Active",
  "status": "in_progress",
  "created_at": "2024-01-04T00:00:00+00:00"
}
---
"#;

    fs::write(archive_dir.join("PROJ-DONE.md"), archived)?;
    fs::write(active_dir.join("PROJ-ACT.md"), active_root)?;
    fs::write(active_sub_dir.join("PROJ-SUB.md"), active_sub)?;

    for args in [
        vec!["check"],
        vec!["check", "--warn-only"],
        vec!["check", "--json"],
        vec!["check", "--warn-only", "--json"],
    ] {
        let output = env.pebble().args(&args).output()?;
        assert!(
            output.status.success(),
            "args {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        if args.contains(&"--json") {
            let json: Value = serde_json::from_slice(&output.stdout)?;
            assert_eq!(json["ok"], true);
            assert_eq!(
                json["errors"]
                    .as_array()
                    .ok_or_else(|| anyhow::anyhow!("errors array"))?
                    .len(),
                0
            );
        } else {
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                "Graph is healthy. No issues found.\n"
            );
        }
    }

    Ok(())
}

#[test]
fn test_check_flags_actionable_tasks_in_archive_without_moving_on_fix() -> Result<()> {
    for status in ["todo", "in_progress"] {
        let env = setup_test_env();
        let archive_dir = env.tasks_dir.join("archive");
        fs::create_dir_all(&archive_dir)?;

        let content = format!(
            "---\n\
             {{\n\
             \x20 \"id\": \"PROJ-ACT-ARCH\",\n\
             \x20 \"title\": \"Actionable in Archive\",\n\
             \x20 \"status\": \"{status}\",\n\
             \x20 \"created_at\": \"2024-01-01T00:00:00+00:00\"\n\
             }}\n\
             ---\n"
        );
        let archived_path = archive_dir.join("PROJ-ACT-ARCH.md");
        fs::write(&archived_path, content)?;

        // Strict check fails with actionable_in_archive
        let strict = env.pebble().args(["check", "--json"]).output()?;
        assert_eq!(strict.status.code(), Some(1));
        let strict_json: Value = serde_json::from_slice(&strict.stdout)?;
        assert_eq!(strict_json["ok"], false);
        let errors = strict_json["errors"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("errors array"))?;
        assert!(
            errors.iter().any(|e| e["code"] == "actionable_in_archive"),
            "expected actionable_in_archive in {errors:?}"
        );

        // Warn-only exits 0 with same diagnostic
        let warn = env
            .pebble()
            .args(["check", "--warn-only", "--json"])
            .output()?;
        assert!(warn.status.success());
        let warn_json: Value = serde_json::from_slice(&warn.stdout)?;
        assert_eq!(warn_json, strict_json);

        // --fix does not move file and still exits 1 with finding
        let fix = env.pebble().args(["check", "--fix", "--json"]).output()?;
        assert_eq!(fix.status.code(), Some(1));
        let fix_json: Value = serde_json::from_slice(&fix.stdout)?;
        assert_eq!(fix_json["ok"], false);
        let fix_errors = fix_json["errors"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("errors array"))?;
        assert!(
            fix_errors
                .iter()
                .any(|e| e["code"] == "actionable_in_archive")
        );
        assert!(archived_path.is_file());
        assert!(!env.tasks_dir.join("active/PROJ-ACT-ARCH.md").exists());
    }

    Ok(())
}

#[test]
fn test_check_flags_misplaced_tasks_outside_active_and_archive() -> Result<()> {
    let env = setup_test_env();
    let other_dir = env.tasks_dir.join("other");
    fs::create_dir_all(&other_dir)?;

    let stray_root = env.tasks_dir.join("stray.md");
    let stray_other = other_dir.join("other-stray.md");

    // stray_root is missing created_at to verify --fix repairs in place without moving
    fs::write(
        &stray_root,
        "---\n{\n  \"id\": \"PROJ-STRAY1\",\n  \"title\": \"Stray Root\",\n  \"status\": \"todo\"\n}\n---\n",
    )?;
    fs::write(
        &stray_other,
        "---\n{\n  \"id\": \"PROJ-STRAY2\",\n  \"title\": \"Stray Other\",\n  \"status\": \"todo\",\n  \"created_at\": \"2024-01-01T00:00:00+00:00\"\n}\n---\n",
    )?;

    let check = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(check.status.code(), Some(1));
    let check_json: Value = serde_json::from_slice(&check.stdout)?;
    let errors = check_json["errors"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("errors array"))?;
    let misplaced_count = errors
        .iter()
        .filter(|e| e["code"] == "misplaced_task")
        .count();
    assert_eq!(misplaced_count, 2, "errors were: {errors:?}");

    // --fix backfills created_at in place, does not move files, and still reports misplaced_task
    let fix = env.pebble().args(["check", "--fix", "--json"]).output()?;
    assert_eq!(fix.status.code(), Some(1));
    let fix_json: Value = serde_json::from_slice(&fix.stdout)?;
    assert_eq!(fix_json["ok"], false);
    assert_eq!(fix_json["fixed_tasks"], serde_json::json!(["PROJ-STRAY1"]));
    let fix_errors = fix_json["errors"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("errors array"))?;
    assert_eq!(
        fix_errors
            .iter()
            .filter(|e| e["code"] == "misplaced_task")
            .count(),
        2
    );
    assert!(stray_root.is_file());
    assert!(stray_other.is_file());
    assert!(fs::read_to_string(&stray_root)?.contains("\"created_at\":"));
    assert!(!env.tasks_dir.join("active/stray.md").exists());

    Ok(())
}

#[test]
fn test_check_flags_duplicate_id_across_active_and_archive() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    let archive_dir = env.tasks_dir.join("archive");
    fs::create_dir_all(&active_dir)?;
    fs::create_dir_all(&archive_dir)?;

    let content = "---\n\
        id: PROJ-DUP\n\
        title: Duplicate Task\n\
        status: done\n\
        created_at: 2024-01-01T00:00:00+00:00\n\
        ---\n";
    fs::write(active_dir.join("PROJ-DUP.md"), content)?;
    fs::write(archive_dir.join("PROJ-DUP.md"), content)?;

    let output = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(output.status.code(), Some(1));
    let json: Value = serde_json::from_slice(&output.stdout)?;
    let errors = json["errors"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("errors array"))?;
    assert!(errors.iter().any(|e| e["code"] == "duplicate_id"));

    Ok(())
}
