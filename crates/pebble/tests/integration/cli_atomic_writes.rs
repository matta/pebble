//! A command that edits several task files changes all of them or, if any edit is refused, none.

use super::support::{TaskBuilder, TestEnv, setup_test_env};
use anyhow::Result;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Reads every file under `dir`, so that stray files show up as well as changed ones.
fn snapshot(dir: &Path) -> Result<BTreeMap<PathBuf, String>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(snapshot(&path)?);
        } else {
            files.insert(path.clone(), fs::read_to_string(&path)?);
        }
    }
    Ok(files)
}

fn set_read_only(path: &Path) -> Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

fn assert_fails_without_changes(env: &TestEnv, args: &[&str]) -> Result<()> {
    let before = snapshot(&env.tasks_dir)?;
    env.pebble().args(args).assert().failure().code(1);
    assert_eq!(snapshot(&env.tasks_dir)?, before);
    Ok(())
}

#[test]
fn test_add_changes_nothing_when_a_blocks_target_is_read_only() -> Result<()> {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-A").write(&env.tasks_dir);
    TaskBuilder::new("PROJ-B").write(&env.tasks_dir);
    set_read_only(&env.tasks_dir.join("PROJ-B.md"))?;

    assert_fails_without_changes(
        &env,
        &["add", "New", "--blocks", "PROJ-A", "--blocks", "PROJ-B"],
    )
}

#[test]
fn test_update_changes_nothing_when_a_blocks_target_is_read_only() -> Result<()> {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1").write(&env.tasks_dir);
    TaskBuilder::new("PROJ-A").write(&env.tasks_dir);
    TaskBuilder::new("PROJ-B")
        .needs(&["PROJ-1"])
        .write(&env.tasks_dir);
    set_read_only(&env.tasks_dir.join("PROJ-B.md"))?;

    assert_fails_without_changes(
        &env,
        &[
            "update",
            "PROJ-1",
            "--title",
            "Renamed",
            "--blocks",
            "PROJ-A",
            "--remove-blocks",
            "PROJ-B",
        ],
    )
}

#[test]
fn test_update_changes_nothing_when_the_task_itself_is_read_only() -> Result<()> {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1").write(&env.tasks_dir);
    TaskBuilder::new("PROJ-A").write(&env.tasks_dir);
    set_read_only(&env.tasks_dir.join("PROJ-1.md"))?;

    assert_fails_without_changes(
        &env,
        &[
            "update", "PROJ-1", "--title", "Renamed", "--blocks", "PROJ-A",
        ],
    )
}

#[test]
fn test_check_fix_changes_nothing_when_a_file_is_read_only() -> Result<()> {
    let env = setup_test_env();
    let active = env.tasks_dir.join("active");
    fs::create_dir(&active)?;
    for n in 0..8 {
        fs::write(
            active.join(format!("{n}.md")),
            format!("---\nid: PROJ-{n}\ntitle: Task\nstatus: todo\n---\n"),
        )?;
    }
    set_read_only(&active.join("4.md"))?;

    assert_fails_without_changes(&env, &["check", "--fix"])
}

#[cfg(unix)]
#[test]
fn test_reopen_changes_nothing_when_active_is_not_writable() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let env = setup_test_env();
    let active = env.tasks_dir.join("active");
    let archive = env.tasks_dir.join("archive");
    fs::create_dir(&active)?;
    fs::create_dir(&archive)?;
    TaskBuilder::new("PROJ-1").status("done").write(&archive);
    fs::set_permissions(&active, fs::Permissions::from_mode(0o555))?;

    let result = assert_fails_without_changes(&env, &["update", "PROJ-1", "--status", "todo"]);

    fs::set_permissions(&active, fs::Permissions::from_mode(0o755))?;
    result
}

#[test]
fn test_reopen_leaves_only_the_active_file() -> Result<()> {
    let env = setup_test_env();
    let archive = env.tasks_dir.join("archive");
    fs::create_dir(&archive)?;
    TaskBuilder::new("PROJ-1").status("done").write(&archive);

    env.pebble()
        .args(["update", "PROJ-1", "--status", "todo"])
        .assert()
        .success();

    let files = snapshot(&env.tasks_dir)?;
    let paths: Vec<_> = files.keys().cloned().collect();
    assert_eq!(paths, [env.tasks_dir.join("active/PROJ-1.md")]);
    assert!(files.values().all(|text| text.contains("status: todo")));
    Ok(())
}

#[test]
fn test_remove_blocks_wins_over_blocks_for_the_same_target() -> Result<()> {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1").write(&env.tasks_dir);
    TaskBuilder::new("PROJ-LINKED")
        .needs(&["PROJ-1", "PROJ-X"])
        .write(&env.tasks_dir);
    TaskBuilder::new("PROJ-UNLINKED").write(&env.tasks_dir);
    let before = snapshot(&env.tasks_dir)?;

    for target in ["PROJ-LINKED", "PROJ-UNLINKED"] {
        env.pebble()
            .args([
                "update",
                "PROJ-1",
                "--remove-blocks",
                target,
                "--blocks",
                target,
            ])
            .assert()
            .success();
    }

    let after = snapshot(&env.tasks_dir)?;
    let linked = &after[&env.tasks_dir.join("PROJ-LINKED.md")];
    assert!(linked.contains("- PROJ-X\n"), "got: {linked}");
    assert!(!linked.contains("- PROJ-1\n"), "got: {linked}");
    // The edits cancel out, so the file isn't rewritten at all.
    let unlinked = env.tasks_dir.join("PROJ-UNLINKED.md");
    assert_eq!(after[&unlinked], before[&unlinked]);
    Ok(())
}

/// A scan doesn't follow symlinks, so a task written through one would be lost.
#[cfg(unix)]
#[test]
fn test_commands_refuse_to_write_through_symlinked_directories() -> Result<()> {
    use std::os::unix::fs::symlink;

    let cases: [(&str, &[&str]); 3] = [
        ("active", &["add", "New", "--blocks", "PROJ-A"]),
        ("active", &["update", "PROJ-OLD", "--status", "todo"]),
        ("archive", &["archive"]),
    ];
    for (linked, args) in cases {
        let env = setup_test_env();
        let real = if linked == "active" {
            "archive"
        } else {
            "active"
        };
        fs::create_dir(env.root.join("elsewhere"))?;
        fs::create_dir(env.tasks_dir.join(real))?;
        symlink("../elsewhere", env.tasks_dir.join(linked))?;
        TaskBuilder::new("PROJ-A").write(&env.tasks_dir);
        fs::write(
            env.tasks_dir.join(real).join("old.md"),
            "---\nid: PROJ-OLD\ntitle: Old\nstatus: done\ncreated_at: 2020-01-01T00:00:00Z\nresolved_at: 2020-01-01T00:00:00Z\n---\n",
        )?;

        assert_fails_without_changes(&env, args)?;

        let output = env.pebble().args(args).output()?;
        let stderr = String::from_utf8(output.stderr)?;
        assert!(
            stderr.contains(&format!("tasks/{linked}")) && stderr.contains("symlink"),
            "{args:?}: {stderr}"
        );
    }
    Ok(())
}
