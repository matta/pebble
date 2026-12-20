#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::setup_test_env;
use assert_cmd::cargo_bin;
use chrono::{Duration, Utc};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

/// Write a task file with an explicit `resolved_at` field.
fn write_resolved_task(tasks_dir: &Path, id: &str, status: &str, resolved_at: Option<&str>) {
    let resolved_line = match resolved_at {
        Some(ts) => format!("resolved_at: \"{ts}\"\n"),
        None => String::new(),
    };
    let content = format!(
        "---\n\
         id: \"{id}\"\n\
         title: \"{id}\"\n\
         status: \"{status}\"\n\
         created_at: \"2024-01-01T00:00:00Z\"\n\
         {resolved_line}\
         ---\n\
         Body\n"
    );
    fs::write(tasks_dir.join(format!("{id}.md")), content).expect("task file should be written");
}

#[test]
fn test_archive_moves_old_resolved_task() {
    let env = setup_test_env();
    write_resolved_task(
        &env.tasks_dir,
        "PROJ-OLD",
        "done",
        Some("2024-01-01T00:00:00Z"),
    );

    let output = env
        .pebble()
        .args(["archive", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    let archived = json["archived"]
        .as_array()
        .expect("archived should be an array");
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0]["id"], "PROJ-OLD");

    assert!(!env.tasks_dir.join("PROJ-OLD.md").exists());
    assert!(env.tasks_dir.join("archive/PROJ-OLD.md").exists());
}

#[test]
fn test_archive_skips_recently_resolved_task() {
    let env = setup_test_env();
    // Relative to now, so the task never ages past the archive threshold.
    let yesterday = (Utc::now() - Duration::days(1)).to_rfc3339();
    write_resolved_task(&env.tasks_dir, "PROJ-RECENT", "done", Some(&yesterday));

    let output = env
        .pebble()
        .args(["archive", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    let archived = json["archived"]
        .as_array()
        .expect("archived should be an array");
    assert!(archived.is_empty());

    assert!(env.tasks_dir.join("PROJ-RECENT.md").exists());
    assert!(
        !env.tasks_dir.join("archive").exists(),
        "archive/ should not be created when nothing is archived"
    );
}

#[test]
fn test_archive_skips_non_terminal_task() {
    let env = setup_test_env();
    write_resolved_task(&env.tasks_dir, "PROJ-TODO", "todo", None);

    let output = env
        .pebble()
        .args(["archive", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    let archived = json["archived"]
        .as_array()
        .expect("archived should be an array");
    assert!(archived.is_empty());

    assert!(env.tasks_dir.join("PROJ-TODO.md").exists());
    assert!(
        !env.tasks_dir.join("archive").exists(),
        "archive/ should not be created when nothing is archived"
    );
}

#[test]
fn test_archive_collision_appends_numeric_suffix() {
    let env = setup_test_env();
    write_resolved_task(
        &env.tasks_dir,
        "PROJ-COLL",
        "done",
        Some("2024-01-01T00:00:00Z"),
    );

    let archive_dir = env.tasks_dir.join("archive");
    fs::create_dir_all(&archive_dir).expect("archive directory should be created");
    fs::write(
        archive_dir.join("PROJ-COLL.md"),
        "---\n{\n  \"id\": \"PROJ-COLL-EXISTING\",\n  \"title\": \"Existing Archive\",\n  \"status\": \"done\",\n  \"created_at\": \"2024-01-01T00:00:00+00:00\",\n  \"resolved_at\": \"2024-01-01T00:00:00+00:00\"\n}\n---\n",
    )
    .expect("archive file should be written");

    let output = env
        .pebble()
        .args(["archive", "--json", "--dir", "tasks"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    let archived = json["archived"]
        .as_array()
        .expect("archived should be an array");
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0]["id"], "PROJ-COLL");

    let moved_to = archived[0]["moved_to"]
        .as_str()
        .expect("moved_to should be a string");
    assert!(
        moved_to.contains("-2"),
        "Expected moved_to to contain '-2', got: {moved_to}"
    );

    assert!(!env.tasks_dir.join("PROJ-COLL.md").exists());
    assert!(archive_dir.join("PROJ-COLL-2.md").exists());
}

#[test]
fn test_archive_moves_from_active_and_is_idempotent() -> anyhow::Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;

    write_resolved_task(
        &active_dir,
        "PROJ-OLD",
        "done",
        Some("2024-01-01T00:00:00Z"),
    );

    let first_output = env.pebble().args(["archive", "--json"]).output()?;
    assert!(first_output.status.success());
    let first_json: Value = serde_json::from_slice(&first_output.stdout)?;
    let archived = first_json["archived"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("archived should be an array"))?;
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0]["id"], "PROJ-OLD");
    assert_eq!(archived[0]["moved_to"], "tasks/archive/PROJ-OLD.md");

    assert!(!active_dir.join("PROJ-OLD.md").exists());
    assert!(env.tasks_dir.join("archive/PROJ-OLD.md").is_file());

    // Second run must be idempotent and not re-archive or create -2 suffix.
    let second_output = env.pebble().args(["archive", "--json"]).output()?;
    assert!(second_output.status.success());
    let second_json: Value = serde_json::from_slice(&second_output.stdout)?;
    let second_archived = second_json["archived"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("archived should be an array"))?;
    assert!(second_archived.is_empty());
    assert!(env.tasks_dir.join("archive/PROJ-OLD.md").is_file());
    assert!(!env.tasks_dir.join("archive/PROJ-OLD-2.md").exists());

    Ok(())
}

#[test]
fn test_archive_preserves_graph_and_query_semantics() -> anyhow::Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;

    write_resolved_task(
        &active_dir,
        "PROJ-OLD",
        "done",
        Some("2024-01-01T00:00:00Z"),
    );
    let dependent = r#"---
id: "PROJ-DEP"
title: "Dependent Task"
status: "todo"
created_at: "2024-01-02T00:00:00Z"
needs: ["PROJ-OLD"]
---
Body
"#;
    fs::write(active_dir.join("PROJ-DEP.md"), dependent)?;

    let archive_output = env.pebble().args(["archive", "--json"]).output()?;
    assert!(archive_output.status.success());

    // show finds archived task with path relative to the current directory
    let show_old = env.pebble().args(["show", "PROJ-OLD", "--json"]).output()?;
    assert!(show_old.status.success());
    let show_old_json: Value = serde_json::from_slice(&show_old.stdout)?;
    assert_eq!(show_old_json["path"], "tasks/archive/PROJ-OLD.md");

    // Dependent active task remains ready because archived dependency is in graph
    let show_dep = env.pebble().args(["show", "PROJ-DEP", "--json"]).output()?;
    assert!(show_dep.status.success());
    let show_dep_json: Value = serde_json::from_slice(&show_dep.stdout)?;
    assert_eq!(show_dep_json["is_ready"], true);

    // Default list omits archived closed task; --all and --status done include it
    let default_list = env.pebble().args(["list", "--json"]).output()?;
    assert!(default_list.status.success());
    let default_json: Value = serde_json::from_slice(&default_list.stdout)?;
    let default_ids: Vec<&str> = default_json["tasks"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("tasks array"))?
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    assert_eq!(default_ids, vec!["PROJ-DEP"]);

    let all_list = env.pebble().args(["list", "--all", "--json"]).output()?;
    assert!(all_list.status.success());
    let all_json: Value = serde_json::from_slice(&all_list.stdout)?;
    let all_ids: Vec<&str> = all_json["tasks"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("tasks array"))?
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    assert!(all_ids.contains(&"PROJ-OLD"));
    assert!(all_ids.contains(&"PROJ-DEP"));

    let done_list = env
        .pebble()
        .args(["list", "--status", "done", "--json"])
        .output()?;
    assert!(done_list.status.success());
    let done_json: Value = serde_json::from_slice(&done_list.stdout)?;
    let done_ids: Vec<&str> = done_json["tasks"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("tasks array"))?
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    assert_eq!(done_ids, vec!["PROJ-OLD"]);

    Ok(())
}

#[cfg(unix)]
#[test]
fn test_archive_reports_what_moved_before_a_failure() -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    for json in [true, false] {
        let env = setup_test_env();
        let read_only = env.tasks_dir.join("active/sub");
        fs::create_dir_all(&read_only)?;
        let resolved_at = Some("2024-01-01T00:00:00Z");
        write_resolved_task(&env.tasks_dir.join("active"), "PROJ-1", "done", resolved_at);
        write_resolved_task(&read_only, "PROJ-2", "done", resolved_at);
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555))?;

        let flags = json.then_some("--json");
        let output = env.pebble().arg("archive").args(flags).output();
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o755))?;
        let output = output?;

        let stderr = String::from_utf8(output.stderr)?;
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(stderr.contains("PROJ-2.md"), "{stderr}");
        assert!(env.tasks_dir.join("archive/PROJ-1.md").is_file());
        assert!(read_only.join("PROJ-2.md").is_file());
        assert!(!env.tasks_dir.join("archive/PROJ-2.md").exists());
        if json {
            let reported: Value = serde_json::from_slice(&output.stdout)?;
            let expected = serde_json::json!({
                "archived": [{"id": "PROJ-1", "moved_to": "tasks/archive/PROJ-1.md"}]
            });
            assert_eq!(reported, expected);
        } else {
            assert!(stderr.contains("Archived PROJ-1\n"), "{stderr}");
        }
    }
    Ok(())
}

#[test]
fn test_archive_moves_every_task_when_stderr_is_closed() -> anyhow::Result<()> {
    let env = setup_test_env();
    for id in ["PROJ-1", "PROJ-2", "PROJ-3"] {
        write_resolved_task(&env.tasks_dir, id, "done", Some("2024-01-01T00:00:00Z"));
    }

    let (reader, writer) = io::pipe()?;
    drop(reader);
    Command::new(cargo_bin!())
        .current_dir(&env.root)
        .arg("archive")
        .stderr(writer)
        .status()?;

    for id in ["PROJ-1", "PROJ-2", "PROJ-3"] {
        assert!(env.tasks_dir.join(format!("archive/{id}.md")).is_file());
    }
    Ok(())
}
