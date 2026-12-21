use super::*;
use anyhow::Result;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use tempfile::tempdir;

fn valid_json_task(id: &str, title: &str) -> String {
    format!(
        "---\n{{\n  \"id\": \"{id}\",\n  \"title\": \"{title}\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-02-21T17:00:00+00:00\"\n}}\n---\n\nBody\n"
    )
}

#[test]
fn test_scan_and_load_valid_mixed_json_yaml_and_ignores_non_md() -> Result<()> {
    let temp = tempdir()?;
    let active = temp.path().join("active");
    fs::create_dir_all(&active)?;

    fs::write(
        active.join("json.md"),
        valid_json_task("JSON-1", "JSON task"),
    )?;

    let yaml_task = "---\nid: YAML-1\ntitle: YAML task\nstatus: todo\ncreated_at: \"2026-02-21T17:00:00Z\"\n---\n\nYAML body\n";
    fs::write(active.join("UPPER.MD"), yaml_task)?;

    // Non-.md files must be ignored per C1.
    fs::write(active.join("notes.txt"), "plain text")?;
    fs::write(active.join("doc.markdown"), "# Not a .md file")?;
    fs::write(active.join("page.mdx"), "# MDX")?;
    fs::write(active.join(".gitkeep"), "")?;

    let scan = scan_tasks_dir(temp.path())?;
    assert_eq!(scan.detected, 2);
    assert_eq!(scan.parsed, 2);
    assert!(scan.errors.is_empty());
    assert!(scan.duplicates.is_empty());

    let graph = TaskGraph::load_from_dir(temp.path())?;
    assert_eq!(graph.nodes.len(), 2);
    assert!(graph.nodes.contains_key("JSON-1"));
    assert!(graph.nodes.contains_key("YAML-1"));
    Ok(())
}

#[test]
fn test_scan_empty_tasks_dir_succeeds_with_zero_counts() -> Result<()> {
    let temp = tempdir()?;
    let scan = scan_tasks_dir(temp.path())?;
    assert_eq!(scan.detected, 0);
    assert_eq!(scan.parsed, 0);
    assert!(scan.errors.is_empty());

    let graph = TaskGraph::load_from_dir(temp.path())?;
    assert!(graph.nodes.is_empty());
    Ok(())
}

#[test]
fn test_scan_missing_tasks_dir_is_empty() -> Result<()> {
    let temp = tempdir()?;
    let missing = temp.path().join("does-not-exist");

    let scan = scan_tasks_dir(&missing)?;
    assert_eq!((scan.detected, scan.parsed), (0, 0));
    assert!(scan.errors.is_empty());
    assert!(TaskGraph::load_from_dir(&missing)?.nodes.is_empty());
    Ok(())
}

#[test]
fn test_scan_tasks_dir_pointing_to_file_fails() -> Result<()> {
    let temp = tempdir()?;
    let file_path = temp.path().join("not-a-dir.txt");
    fs::write(&file_path, "hello")?;

    let Err(err) = scan_tasks_dir(&file_path) else {
        panic!("tasks-dir pointing to a regular file must fail");
    };
    assert!(
        err.to_string().contains("not a directory"),
        "Expected not-a-directory error, got: {err}"
    );
    Ok(())
}

#[test]
fn test_scan_tasks_dir_that_cannot_be_looked_up_reports_the_cause() -> Result<()> {
    let temp = tempdir()?;
    // Looking up a path with a NUL byte fails on every platform.
    let path = temp.path().join("nul\0byte");

    let Err(err) = scan_tasks_dir(&path) else {
        panic!("tasks-dir that can't be looked up must fail");
    };
    let message = err.to_string();
    assert!(message.starts_with("Can't access tasks path"), "{message}");
    assert_eq!(err.chain().count(), 2, "should keep the I/O cause: {err:?}");
    Ok(())
}

#[test]
fn test_scan_collects_errors_for_stray_md_toml_non_utf8_and_agents_md() -> Result<()> {
    let temp = tempdir()?;
    let active = temp.path().join("active");
    fs::create_dir_all(&active)?;

    fs::write(active.join("valid.md"), valid_json_task("OK-1", "Valid"))?;
    fs::write(active.join("AGENTS.md"), "# Agent instructions\n")?;
    fs::write(active.join("README.md"), "# Notes\n")?;
    fs::write(
        active.join("legacy.md"),
        "+++\nid = \"TOML-1\"\ntitle = \"TOML\"\nstatus = \"todo\"\n+++\n",
    )?;
    fs::write(active.join("invalid-utf8.md"), [0xff, 0xfe, 0x00])?;

    let scan = scan_tasks_dir(temp.path())?;
    assert_eq!(scan.detected, 5);
    assert_eq!(scan.parsed, 1);
    assert_eq!(scan.errors.len(), 4);

    // Fail-closed load_from_dir must reject when any file failed to load.
    assert!(TaskGraph::load_from_dir(temp.path()).is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn test_scan_rejects_symlinks_named_as_tasks() -> Result<()> {
    let temp = tempdir()?;
    let outside = temp.path().join("outside");
    let tasks = temp.path().join("tasks");
    fs::create_dir_all(&outside)?;
    fs::create_dir_all(&tasks)?;
    fs::write(outside.join("task.md"), valid_json_task("OUT-1", "Outside"))?;
    fs::write(tasks.join("ok.md"), valid_json_task("OK-1", "Regular"))?;

    symlink(outside.join("missing.md"), tasks.join("broken.md"))?;
    symlink(&outside, tasks.join("dir.MD"))?;
    symlink(outside.join("task.md"), tasks.join("task.md"))?;

    let scan = scan_tasks_dir(&tasks)?;
    let found: Vec<_> = scan
        .errors
        .iter()
        .map(|err| (err.path.clone(), err.code.as_str()))
        .collect();
    let expected = ["broken.md", "dir.MD", "task.md"].map(|name| (tasks.join(name), "symlink"));
    assert_eq!(found, expected);
    assert_eq!((scan.detected, scan.parsed), (4, 1));
    assert!(TaskGraph::load_from_dir(&tasks).is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn test_scan_ignores_other_symlinks() -> Result<()> {
    let temp = tempdir()?;
    let outside = temp.path().join("outside");
    let tasks = temp.path().join("tasks");
    fs::create_dir_all(&outside)?;
    fs::create_dir_all(&tasks)?;
    fs::write(outside.join("task.md"), valid_json_task("OUT-1", "Outside"))?;
    fs::write(tasks.join("ok.md"), valid_json_task("OK-1", "Regular"))?;

    symlink(outside.join("missing.png"), tasks.join("broken.png"))?;
    symlink(&outside, tasks.join("dir"))?;
    symlink(".", tasks.join("loop"))?;
    symlink(outside.join("task.md"), tasks.join("task.txt"))?;

    let scan = scan_tasks_dir(&tasks)?;
    assert_eq!(scan.errors, []);
    assert_eq!((scan.detected, scan.parsed), (1, 1));
    assert!(scan.unique_nodes.contains_key("OK-1"));
    Ok(())
}

#[test]
fn test_scan_ignores_hidden_files_and_directories() -> Result<()> {
    let temp = tempdir()?;
    // The rule must not apply to the tasks directory itself, or to the ones above it.
    let tasks = temp.path().join(".hidden/.tasks");
    let active = tasks.join("active");
    fs::create_dir_all(active.join(".obsidian"))?;
    fs::write(active.join("ok.md"), valid_json_task("OK-1", "Regular"))?;

    fs::write(active.join("._ok.md"), [0x00, 0x05, 0x16, 0x07])?;
    fs::write(active.join(".md"), "not a task")?;
    fs::write(active.join(".foo.md"), valid_json_task("HID-1", "Hidden"))?;
    fs::write(active.join(".obsidian/note.md"), "not a task")?;
    #[cfg(unix)]
    {
        symlink("me@host.123:456", active.join(".#ok.md"))?;
        symlink("..", active.join(".loop"))?;
    }

    let scan = scan_tasks_dir(&tasks)?;
    assert_eq!(scan.errors, []);
    assert_eq!((scan.detected, scan.parsed), (1, 1));
    assert!(scan.unique_nodes.contains_key("OK-1"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn test_scan_allows_symlinks_to_and_above_tasks_dir() -> Result<()> {
    let temp = tempdir()?;
    let tasks = temp.path().join("real/tasks");
    fs::create_dir_all(&tasks)?;
    fs::write(tasks.join("ok.md"), valid_json_task("OK-1", "Regular"))?;
    symlink(&tasks, temp.path().join("tasks-link"))?;
    symlink(temp.path().join("real"), temp.path().join("parent-link"))?;

    for dir in ["tasks-link", "parent-link/tasks"] {
        let graph = TaskGraph::load_from_dir(&temp.path().join(dir))?;
        assert!(graph.nodes.contains_key("OK-1"), "{dir}");
    }
    Ok(())
}

#[test]
fn test_scan_preserves_all_duplicate_id_copies_and_load_fails_closed() -> Result<()> {
    let temp = tempdir()?;
    let active = temp.path().join("active");
    fs::create_dir_all(&active)?;

    fs::write(active.join("a.md"), valid_json_task("DUP-1", "First"))?;
    fs::write(active.join("b.md"), valid_json_task("DUP-1", "Second"))?;
    fs::write(active.join("c.md"), valid_json_task("OK-1", "Unique"))?;

    let scan = scan_tasks_dir(temp.path())?;
    assert_eq!(scan.detected, 3);
    assert_eq!(scan.parsed, 3);
    assert!(scan.errors.is_empty());
    assert_eq!(scan.unique_nodes.len(), 1);
    assert_eq!(scan.duplicates.get("DUP-1").map(Vec::len), Some(2));

    let Err(err) = TaskGraph::load_from_dir(temp.path()) else {
        panic!("load_from_dir must fail closed on duplicate IDs");
    };
    assert!(err.to_string().contains("DUP-1"));
    Ok(())
}
