#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{
    pebble, remove_env_vars_that_change_output, setup_test_env, write_task_with_id,
};
use assert_cmd::cargo_bin;
use serde_json::Value;
use std::process::Command;

/// The flags that read stdin when given `-`, with the command each belongs to.
const STDIN_FLAGS: [(&str, &str); 3] = [
    ("add", "--body"),
    ("update", "--body"),
    ("update", "--append-body"),
];

fn pebble_stdout(args: &[&str]) -> String {
    let output = pebble()
        .args(args)
        .output()
        .expect("pebble command should execute successfully");
    assert!(output.status.success(), "pebble {args:?} failed");
    String::from_utf8(output.stdout).expect("stdout should be valid UTF-8")
}

#[test]
fn test_help_documents_stdin_for_each_body_flag() {
    for (command, flag) in STDIN_FLAGS {
        let help = pebble_stdout(&[command, "--help"]);
        // Each entry is the flag line, then its description, up to a blank line.
        let entry = help
            .split("\n\n")
            .find(|entry| entry.trim_start().starts_with(&format!("{flag} <TEXT>")))
            .expect("flag should be listed in help");
        assert!(
            entry.contains("`-`") && entry.contains("stdin"),
            "`{command} {flag}` help should explain `-`:\n{entry}"
        );
    }
}

#[test]
fn test_help_json_documents_stdin_for_each_body_flag() {
    let schema: Value =
        serde_json::from_str(&pebble_stdout(&["help-json"])).expect("stdout should be valid JSON");
    for (command, flag) in STDIN_FLAGS {
        let description = schema["commands"]
            .as_array()
            .expect("commands should be an array")
            .iter()
            .find(|entry| entry["name"] == command)
            .and_then(|entry| entry["options"].as_array())
            .expect("command should list its options")
            .iter()
            .find(|option| option["name"] == flag)
            .and_then(|option| option["description"].as_str())
            .expect("flag should have a description");
        assert!(
            description.contains("`-`") && description.contains("stdin"),
            "`{command} {flag}` description should explain `-`: {description}"
        );
    }
}

/// Runs the heredoc examples from `--help` in a shell, so that they stay safe to copy.
#[cfg(unix)]
#[test]
fn test_help_heredoc_examples_preserve_shell_metacharacters() {
    let env = setup_test_env();
    let output = env
        .pebble()
        .args(["add", "Target", "--json"])
        .output()
        .expect("pebble add should succeed");
    let target: Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    let target_id = target["id"].as_str().expect("id exists");

    let bin_dir = cargo_bin!().parent().expect("binary has a parent dir");

    for command in ["add", "update"] {
        let help = pebble_stdout(&[command, "--help"]);
        let start = help
            .lines()
            .position(|line| line.contains("- <<'EOF'"))
            .expect("help should have a quoted heredoc example");
        let example: Vec<&str> = help.lines().skip(start).collect();
        let end = example
            .iter()
            .position(|line| *line == "EOF")
            .expect("heredoc terminator should be at column 0");
        let body = example[1..end].join("\n");
        assert!(
            body.contains('`') && body.contains('$'),
            "example body should show shell metacharacters: {body}"
        );

        let script = format!("PATH=\"$BIN_DIR:$PATH\"\n{}\n", example[..=end].join("\n"))
            .replace("PEBL-1", target_id)
            .replace("<<'EOF'", "--json <<'EOF'");
        let output = remove_env_vars_that_change_output(&mut Command::new("sh"))
            .args(["-c", &script])
            .env("BIN_DIR", bin_dir)
            .current_dir(&env.root)
            .output()
            .expect("sh should run the example");
        assert!(
            output.status.success(),
            "example failed: {script}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let task: Value =
            serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
        assert_eq!(
            task["body"].as_str().map(str::trim_end),
            Some(body.as_str()),
            "`{command}` heredoc body should be stored unchanged"
        );
    }
}

#[test]
fn test_add_body_from_stdin() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .args(["add", "Task from Stdin", "--body", "-", "--json"])
        .write_stdin("This is body content from stdin")
        .output()
        .expect("pebble command should execute successfully");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let json: Value = serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    assert_eq!(
        json["body"], "This is body content from stdin",
        "Body should be read from stdin when '-' is provided"
    );
}

#[test]
fn test_update_append_body_from_stdin() {
    let env = setup_test_env();

    // Create initial task
    let output = env
        .pebble()
        .args(["add", "Initial Task", "--body", "Initial body", "--json"])
        .output()
        .expect("pebble add should succeed");
    let json: Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid json");
    let id = json["id"].as_str().expect("id exists");

    // Update with append-body from stdin
    let output = env
        .pebble()
        .args(["update", id, "--append-body", "-", "--json"])
        .write_stdin("Appended from stdin")
        .output()
        .expect("pebble update should succeed");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let json: Value = serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    assert_eq!(
        json["body"], "Initial body\n\nAppended from stdin",
        "Body should have content appended from stdin when '-' is provided"
    );
}

#[test]
fn test_update_body_and_append_body_both_stdin() {
    let env = setup_test_env();

    // Create initial task
    let output = env
        .pebble()
        .args(["add", "Initial Task", "--body", "Initial body", "--json"])
        .output()
        .expect("pebble add should succeed");
    let json: Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid json");
    let id = json["id"].as_str().expect("id exists");

    // Update with both from stdin. body takes precedence in logic,
    // and stdin can only be read once.
    let output = env
        .pebble()
        .args(["update", id, "--body", "-", "--append-body", "-", "--json"])
        .write_stdin("New body from stdin")
        .output()
        .expect("pebble update should succeed");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout should be valid UTF-8");
    let json: Value = serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    // mutations.body should win
    assert_eq!(
        json["body"], "New body from stdin",
        "Body from stdin should win and consume stdin"
    );
}

#[test]
fn test_unreadable_stdin_error_names_the_flag() {
    let env = setup_test_env();
    write_task_with_id(&env.tasks_dir, "PROJ-1");

    for (args, flag) in [
        (["add", "Title", "--body", "-"], "--body"),
        (["update", "PROJ-1", "--body", "-"], "--body"),
        (["update", "PROJ-1", "--append-body", "-"], "--append-body"),
    ] {
        let output = env
            .pebble()
            .args(args)
            .write_stdin(b"not UTF-8: \xff".as_slice())
            .output()
            .expect("pebble command should execute");

        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.starts_with(&format!(
                "Error: Can't read stdin for {flag}\n  Caused by: "
            )),
            "{stderr}"
        );
    }
}

#[test]
fn test_rust_backtrace_locates_an_unreadable_stdin() {
    let env = setup_test_env();

    let output = env
        .pebble()
        .env("RUST_BACKTRACE", "1")
        .args(["add", "Title", "--body", "-"])
        .write_stdin(b"\xff".as_slice())
        .output()
        .expect("pebble command should execute");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("commands.rs:"), "{stderr}");
    assert!(!stderr.contains("cli_error.rs:"), "{stderr}");
}
