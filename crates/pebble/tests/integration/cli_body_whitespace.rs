#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{TestEnv, setup_test_env};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

/// What editors and shells tend to add around a body that starts with an indented code block.
const PADDED_CODE: &str = "\n  \n    let x = 1;\n    let y = 2;\n\n";
const CODE: &str = "    let x = 1;\n    let y = 2;";

/// Writes a task by hand, as `T-1`, with `body` right after the blank line that ends the frontmatter.
fn write_by_hand(env: &TestEnv, body: &str) -> PathBuf {
    let path = env.tasks_dir.join("T-1.md");
    let content = format!("---\nid: T-1\ntitle: T\nstatus: todo\n---\n\n{body}");
    fs::write(&path, content).expect("task file should be written");
    path
}

/// Runs a command with `stdin`, and returns its stdout.
fn run(env: &TestEnv, args: &[&str], stdin: &str) -> String {
    let output = env
        .pebble()
        .args(args)
        .write_stdin(stdin)
        .output()
        .expect("pebble should run");
    assert!(output.status.success(), "pebble {args:?} failed");
    String::from_utf8(output.stdout).expect("stdout should be valid UTF-8")
}

fn json_body(stdout: &str) -> String {
    let json: Value = serde_json::from_str(stdout).expect("stdout should be valid JSON");
    json["body"].as_str().expect("body").to_string()
}

#[test]
fn test_add_body_keeps_first_line_indentation() {
    let env = setup_test_env();
    let stdout = run(&env, &["add", "Code", "--body", "-", "--json"], PADDED_CODE);

    let content = fs::read_to_string(env.tasks_dir.join("active/code.md")).expect("task file");
    assert!(
        content.ends_with(&format!("\n---\n\n{CODE}\n")),
        "{content}"
    );
    assert_eq!(json_body(&stdout), CODE);
}

#[test]
fn test_update_body_keeps_first_line_indentation() {
    let env = setup_test_env();
    let path = write_by_hand(&env, "Old\n");
    let args = ["update", "T-1", "--body", "-", "--json"];
    let stdout = run(&env, &args, PADDED_CODE);

    let content = fs::read_to_string(path).expect("task file");
    assert!(
        content.ends_with(&format!("\n---\n\n{CODE}\n")),
        "{content}"
    );
    assert_eq!(json_body(&stdout), CODE);
}

#[test]
fn test_append_body_keeps_indentation_of_existing_and_appended_text() {
    let env = setup_test_env();
    let path = write_by_hand(&env, "    existing\n");
    let args = ["update", "T-1", "--append-body", "-", "--json"];
    let stdout = run(&env, &args, "    appended\n");

    let expected = "    existing\n\n    appended";
    let content = fs::read_to_string(path).expect("task file");
    assert!(
        content.ends_with(&format!("\n---\n\n{expected}\n")),
        "{content}"
    );
    assert_eq!(json_body(&stdout), expected);
}

#[test]
fn test_append_body_to_empty_body_keeps_first_line_indentation() {
    let env = setup_test_env();
    let path = write_by_hand(&env, "");
    let args = ["update", "T-1", "--append-body", "-", "--json"];
    let stdout = run(&env, &args, PADDED_CODE);

    let content = fs::read_to_string(path).expect("task file");
    assert!(
        content.ends_with(&format!("\n---\n\n{CODE}\n")),
        "{content}"
    );
    assert_eq!(json_body(&stdout), CODE);
}

#[test]
fn test_show_keeps_first_line_indentation() {
    let env = setup_test_env();
    write_by_hand(&env, PADDED_CODE);

    let text = run(&env, &["show", "T-1"], "");
    // The 2 says how many of the spaces are YAML's, so that the rest belong to the body.
    let expected = "\nbody: |2-\n      let x = 1;\n      let y = 2;\n";
    assert!(text.ends_with(expected), "{text}");
    assert_eq!(json_body(&run(&env, &["show", "T-1", "--json"], "")), CODE);
}
