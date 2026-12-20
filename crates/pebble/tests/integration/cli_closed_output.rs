//! What commands do when nobody reads their output.

use super::cli_archive::write_resolved_task;
use super::support::{TestEnv, setup_test_env, write_task_with_id};
use anyhow::Result;
use assert_cmd::cargo_bin;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Output};

/// Which output a test closes.
#[derive(Clone, Copy, Debug)]
enum Closed {
    Stdout,
    Stderr,
}

/// Runs pebble in `root` with one output closed, as if the reader had exited.
fn run_with_closed(root: &Path, args: &[&str], closed: Closed) -> Result<Output> {
    let (reader, writer) = io::pipe()?;
    drop(reader);
    let mut cmd = Command::new(cargo_bin!());
    cmd.current_dir(root).args(args);
    match closed {
        Closed::Stdout => cmd.stdout(writer),
        Closed::Stderr => cmd.stderr(writer),
    };
    Ok(cmd.output()?)
}

/// Returns a project with the task `PROJ-1`, and `PROJ-2`, which `check --fix` gives a
/// `created_at`.
fn project() -> Result<TestEnv> {
    let env = setup_test_env();
    // Outside `active/`, a task would be a finding that `check --fix` can't repair.
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir(&active_dir)?;
    write_task_with_id(&active_dir, "PROJ-1");
    fs::write(
        active_dir.join("PROJ-2.md"),
        "---\nid: PROJ-2\ntitle: PROJ-2\nstatus: todo\n---\n",
    )?;
    Ok(env)
}

/// Asserts that `file` in `env` contains `expected`.
fn assert_changed(env: &TestEnv, (file, expected): (&str, &str)) -> Result<()> {
    let content = fs::read_to_string(env.root.join(file))?;
    assert!(content.contains(expected), "{file}: {content}");
    Ok(())
}

// What a command prints on stdout is part of its result, so it fails, as when `head` has read
// enough. A change that it made stays.
#[test]
fn test_closed_stdout_fails_quietly() -> Result<()> {
    for (args, change) in [
        (&["show", "PROJ-1"][..], None),
        (&["show", "PROJ-1", "--path-only"], None),
        (&["show", "PROJ-1", "--json"], None),
        (&["list"], None),
        (&["check", "--json"], None),
        (&["guide"], None),
        (
            &["add", "New", "--json"],
            Some(("tasks/active/new.md", "New")),
        ),
        (
            &["update", "PROJ-1", "--title", "Changed", "--json"],
            Some(("tasks/active/PROJ-1.md", "Changed")),
        ),
        (&["init", "--json"], Some((".pebble/AGENTS.md", "pebble"))),
        (
            &["check", "--fix"],
            Some(("tasks/active/PROJ-2.md", "created_at")),
        ),
        (
            &["check", "--fix", "--json"],
            Some(("tasks/active/PROJ-2.md", "created_at")),
        ),
    ] {
        let env = project()?;

        let output = run_with_closed(&env.root, args, Closed::Stdout)?;

        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
        if let Some(change) = change {
            assert_changed(&env, change)?;
        }
    }
    Ok(())
}

// Diagnostics are best effort. Otherwise a script that retries a failed `add` creates a second
// task.
#[test]
fn test_closed_stderr_changes_no_exit_code() -> Result<()> {
    for (args, code, change) in [
        (&["add", "New"][..], 0, Some(("tasks/active/new.md", "New"))),
        (
            &["update", "PROJ-1", "--title", "Changed"],
            0,
            Some(("tasks/active/PROJ-1.md", "Changed")),
        ),
        (&["init"], 0, Some((".pebble/AGENTS.md", "pebble"))),
        (&["show", "PROJ-404"], 1, None),
    ] {
        let env = project()?;

        let output = run_with_closed(&env.root, args, Closed::Stderr)?;

        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        if let Some(change) = change {
            assert_changed(&env, change)?;
        }
    }
    Ok(())
}

#[test]
fn test_archive_moves_every_task_when_output_is_closed() -> Result<()> {
    for (args, closed, code) in [
        (&["archive"][..], Closed::Stderr, 0),
        (&["archive", "--json"], Closed::Stdout, 1),
    ] {
        let env = setup_test_env();
        for id in ["PROJ-1", "PROJ-2", "PROJ-3"] {
            write_resolved_task(&env.tasks_dir, id, "done", Some("2024-01-01T00:00:00Z"));
        }

        let output = run_with_closed(&env.root, args, closed)?;

        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        for id in ["PROJ-1", "PROJ-2", "PROJ-3"] {
            assert!(env.tasks_dir.join(format!("archive/{id}.md")).is_file());
        }
    }
    Ok(())
}
