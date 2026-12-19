#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
use super::support::setup_test_env;
use assert_cmd::{Command, cargo_bin};
use pebble::commands_guide::KEY_RULES;
use serde_json::Value;
use std::fs;
use std::path::Path;

const SUGGESTION: &str = "## Update this project's key rules";
const OLD_PEBBLE: &str = "## Update pebble";

/// Runs `pebble guide` in `dir` and returns its stdout.
fn guide(dir: &Path, args: &[&str]) -> String {
    let output = Command::new(cargo_bin!())
        .current_dir(dir)
        .arg("guide")
        .args(args)
        .output()
        .expect("pebble command should execute successfully");
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).expect("guide should be UTF-8")
}

#[test]
fn test_guide_prints_key_rules_and_workflow() {
    let env = setup_test_env();
    let stdout = guide(&env.root, &[]);

    assert!(stdout.contains(KEY_RULES), "{stdout}");
    for text in [
        "## File a task",
        "## Write the body",
        "## Hand off",
        "## Close a task",
        "--body - <<'EOF'",
        "`pebble list --status in_progress --sort modified_at`",
    ] {
        assert!(stdout.contains(text), "missing {text:?} in:\n{stdout}");
    }
}

#[test]
fn test_guide_works_outside_a_project() {
    let temp = tempfile::tempdir().expect("temp directory should be created");
    let stdout = guide(temp.path(), &[]);
    assert!(stdout.contains(KEY_RULES), "{stdout}");
    assert!(!stdout.contains(SUGGESTION), "{stdout}");
}

#[test]
fn test_guide_works_with_a_broken_config() {
    let env = setup_test_env();
    fs::write(env.root.join(".pebble/config.toml"), "not toml").expect("config should be written");
    assert!(guide(&env.root, &[]).contains(KEY_RULES));
}

#[test]
fn test_guide_has_no_suggestion_without_agents_md() {
    let env = setup_test_env();
    assert!(!guide(&env.root, &[]).contains(SUGGESTION));
}

#[test]
fn test_guide_has_no_suggestion_after_init() {
    let temp = tempfile::tempdir().expect("temp directory should be created");
    Command::new(cargo_bin!())
        .current_dir(temp.path())
        .arg("init")
        .assert()
        .success();
    let stdout = guide(temp.path(), &[]);
    assert!(!stdout.contains(SUGGESTION), "{stdout}");
    assert!(!stdout.contains(OLD_PEBBLE), "{stdout}");
}

#[test]
fn test_guide_defers_to_key_rules_from_a_newer_pebble() {
    let env = setup_test_env();
    fs::write(
        env.root.join(".pebble/AGENTS.md"),
        "New rules\n\n<!-- pebble-guidance: 4000000000 -->\n",
    )
    .expect("AGENTS.md should be written");

    let stdout = guide(&env.root, &[]);
    assert!(stdout.contains(OLD_PEBBLE), "{stdout}");
    assert!(
        stdout.contains("follow `.pebble/AGENTS.md`, not this guide"),
        "{stdout}"
    );
    assert!(!stdout.contains(SUGGESTION), "{stdout}");
}

#[test]
fn test_guide_suggests_updating_an_outdated_agents_md() {
    let env = setup_test_env();
    let agents_md = env.root.join(".pebble/AGENTS.md");
    let subdir = env.root.join("src");
    fs::create_dir(&subdir).expect("subdir should be created");

    for old in [
        "See documentation for implementation details.\n",
        "Old rules\n\n<!-- pebble-guidance: 0 -->\n",
    ] {
        fs::write(&agents_md, old).expect("AGENTS.md should be written");
        let stdout = guide(&subdir, &[]);
        assert!(stdout.contains(SUGGESTION), "{stdout}");
        assert!(stdout.contains("`../.pebble/AGENTS.md`"), "{stdout}");
        let after = fs::read_to_string(&agents_md).expect("AGENTS.md should be readable");
        assert_eq!(after, old, "guide should not edit the file");
    }
}

#[test]
fn test_guide_json_holds_the_same_text() {
    let env = setup_test_env();
    fs::write(env.root.join(".pebble/AGENTS.md"), "Old rules\n")
        .expect("AGENTS.md should be written");

    let json: Value =
        serde_json::from_str(&guide(&env.root, &["--json"])).expect("stdout should be valid JSON");
    assert_eq!(json["guide"].as_str(), Some(&*guide(&env.root, &[])));
}
