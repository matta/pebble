use super::*;
use color_eyre::eyre::Result;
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
fn test_scan_missing_tasks_dir_fails_with_init_guidance() -> Result<()> {
    let temp = tempdir()?;
    let missing = temp.path().join("does-not-exist");

    let Err(err) = scan_tasks_dir(&missing) else {
        panic!("Missing tasks-dir must fail");
    };
    assert!(
        err.to_string().contains("pebble init"),
        "Error should mention pebble init, got: {err}"
    );
    assert!(TaskGraph::load_from_dir(&missing).is_err());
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
fn test_scan_detects_broken_md_symlink_as_error() -> Result<()> {
    let temp = tempdir()?;
    let active = temp.path().join("active");
    fs::create_dir_all(&active)?;

    symlink(
        temp.path().join("missing-target.md"),
        active.join("broken.md"),
    )?;
    // Non-.md broken symlink is ignored per C1.
    symlink(temp.path().join("missing.txt"), active.join("broken.txt"))?;

    let scan = scan_tasks_dir(temp.path())?;
    assert_eq!(scan.detected, 1);
    assert_eq!(scan.parsed, 0);
    assert_eq!(scan.errors.len(), 1);
    assert!(scan.errors[0].path.ends_with("broken.md"));
    assert!(TaskGraph::load_from_dir(temp.path()).is_err());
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
