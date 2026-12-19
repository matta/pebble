#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
//! Blank task arguments are usage errors that leave every task file alone.

use super::support::{TestEnv, setup_test_env, write_task_with_id};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const BLANKS: [&str; 3] = ["", "  ", " \t\n"];

/// Contents of every file under the tasks directory, keyed by path.
fn snapshot(env: &TestEnv) -> BTreeMap<PathBuf, String> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![env.tasks_dir.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).expect("tasks directory should be readable") {
            let path = entry.expect("entry should be readable").path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let content = fs::read_to_string(&path).expect("task file should be readable");
                files.insert(path, content);
            }
        }
    }
    files
}

/// Runs pebble and asserts a usage error that names `arg` and writes nothing.
fn assert_rejected(args: &[&str], stdin: &str, arg: &str) {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");
    let before = snapshot(&env);

    let output = env
        .pebble()
        .args(args)
        .write_stdin(stdin)
        .output()
        .expect("pebble command should execute successfully");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(output.stdout.is_empty(), "{args:?}");
    assert!(
        stderr.contains(arg) && stderr.contains("must not be blank"),
        "{args:?} should name {arg} and the problem: {stderr}"
    );
    assert_eq!(snapshot(&env), before, "{args:?} should not write");
}

#[test]
fn test_add_rejects_blank_arguments() {
    for blank in BLANKS {
        assert_rejected(&["add", blank], "", "<TITLE>");
        for flag in ["--body", "--need", "--tag", "--blocks"] {
            assert_rejected(&["add", "Title", flag, blank], "", flag);
        }
    }
}

#[test]
fn test_update_rejects_blank_arguments() {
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
            assert_rejected(&["update", "PROJ-1", flag, blank], "", flag);
        }
    }
}

#[test]
fn test_one_blank_among_repeated_values_is_rejected() {
    assert_rejected(&["add", "Title", "--tag", "ok", "--tag", ""], "", "--tag");
}

#[test]
fn test_blank_stdin_is_rejected() {
    for blank in BLANKS {
        assert_rejected(&["add", "Title", "--body", "-"], blank, "--body");
        for flag in ["--body", "--append-body"] {
            assert_rejected(&["update", "PROJ-1", flag, "-"], blank, flag);
        }
    }
}

#[test]
fn test_values_with_surrounding_whitespace_are_kept() {
    let env = setup_test_env();
    let output = env
        .pebble()
        .args(["add", " Title ", "--body", "\n  indented\n", "--json"])
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    let task: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(task["title"], " Title ");
    assert_eq!(task["body"], "\n  indented\n");
}

#[test]
fn test_help_says_blank_values_are_rejected() {
    let env = setup_test_env();
    for command in ["add", "update"] {
        let output = env
            .pebble()
            .args([command, "--help"])
            .output()
            .expect("pebble command should execute successfully");
        let help = String::from_utf8_lossy(&output.stdout);
        assert!(
            help.contains("Blank values are usage errors"),
            "`{command} --help` should mention blank values:\n{help}"
        );
    }
}
