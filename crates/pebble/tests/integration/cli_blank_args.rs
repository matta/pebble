//! Blank task arguments are rejected and leave every task file alone. The exit code is 2, or
//! either 1 or 2 for text read from stdin.

use super::support::{TestEnv, setup_test_env, write_task_with_id};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// The last one holds a no-break space and an ideographic space.
const BLANKS: [&str; 4] = ["", "  ", " \t\n", "\u{a0}\u{3000}"];

/// Contents of every file under the tasks directory, keyed by path.
fn snapshot(env: &TestEnv) -> Result<BTreeMap<PathBuf, String>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![env.tasks_dir.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let content = fs::read_to_string(&path)?;
                files.insert(path, content);
            }
        }
    }
    Ok(files)
}

/// Runs pebble and asserts an error with an exit code accepted by `expected_codes` that names
/// `arg` and writes nothing.
fn assert_rejected_with_codes(
    args: &[&str],
    stdin: &str,
    arg: &str,
    expected_codes: &[i32],
) -> Result<()> {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");
    let before = snapshot(&env)?;

    let output = env.pebble().args(args).write_stdin(stdin).output()?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output
            .status
            .code()
            .is_some_and(|code| expected_codes.contains(&code)),
        "{args:?}: expected exit code in {expected_codes:?}, got {:?}: {stderr}",
        output.status.code()
    );
    assert!(output.stdout.is_empty(), "{args:?}");
    assert!(
        stderr.contains(arg) && stderr.contains("must not be blank"),
        "{args:?} should name {arg} and the problem: {stderr}"
    );
    assert_eq!(snapshot(&env)?, before, "{args:?} should not write");
    Ok(())
}

/// Runs pebble and asserts a usage error that names `arg` and writes nothing.
fn assert_rejected(args: &[&str], stdin: &str, arg: &str) -> Result<()> {
    assert_rejected_with_codes(args, stdin, arg, &[2])
}

#[test]
fn test_add_rejects_blank_arguments() -> Result<()> {
    for blank in BLANKS {
        assert_rejected(&["add", blank], "", "<TITLE>")?;
        for flag in ["--body", "--need", "--tag", "--blocks"] {
            assert_rejected(&["add", "Title", flag, blank], "", flag)?;
        }
    }
    Ok(())
}

#[test]
fn test_update_rejects_blank_arguments() -> Result<()> {
    for blank in BLANKS {
        for flag in [
            "--title",
            "--body",
            "--append-body",
            "--add-tag",
            "--remove-tag",
            "--add-need",
            "--remove-need",
            "--blocks",
            "--remove-blocks",
        ] {
            assert_rejected(&["update", "PROJ-1", flag, blank], "", flag)?;
        }
    }
    Ok(())
}

#[test]
fn test_one_blank_among_repeated_values_is_rejected() -> Result<()> {
    assert_rejected(&["add", "Title", "--tag", "ok", "--tag", ""], "", "--tag")?;
    Ok(())
}

#[test]
fn test_blank_stdin_is_rejected() -> Result<()> {
    for blank in BLANKS {
        assert_rejected_with_codes(&["add", "Title", "--body", "-"], blank, "--body", &[1, 2])?;
        for flag in ["--body", "--append-body"] {
            assert_rejected_with_codes(&["update", "PROJ-1", flag, "-"], blank, flag, &[1, 2])?;
        }
    }
    Ok(())
}

#[test]
fn test_other_values_are_stored_untrimmed() -> Result<()> {
    let env = setup_test_env();
    let output = env
        .pebble()
        .args(["add", " Title ", "--need", " id ", "--json"])
        .output()?;
    assert!(output.status.success());
    let added: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let id = added["id"].as_str().context("id should be a string")?;

    // Read the task back from disk instead of trusting what `add` printed.
    let output = env.pebble().args(["show", id, "--json"]).output()?;
    assert!(output.status.success());
    let task: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(task["title"], " Title ");
    assert_eq!(task["needs"], serde_json::json!([" id "]));
    Ok(())
}
