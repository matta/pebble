//! Tag format validation in `add`, `update`, and `check`, and deduplication in `add`.

use super::support::{TaskBuilder, TestEnv, setup_test_env, write_task_with_id};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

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
                files.insert(path.clone(), fs::read_to_string(&path)?);
            }
        }
    }
    Ok(files)
}

/// Runs `args` and asserts exit code 2, flag mention, expected suggestion, and no disk writes.
fn assert_tag_rejected(
    env: &TestEnv,
    args: &[&str],
    flag: &str,
    suggestion: Option<&str>,
) -> Result<()> {
    let before = snapshot(env)?;
    let output = env.pebble().args(args).output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(output.stdout.is_empty(), "{args:?}");
    assert!(stderr.contains(flag), "{args:?}: {stderr}");
    match suggestion {
        Some(s) => assert!(
            stderr.contains(&format!("(try '{s}')")),
            "{args:?} should suggest '{s}': {stderr}"
        ),
        None => assert!(
            !stderr.contains("(try '"),
            "{args:?} should not offer a suggestion: {stderr}"
        ),
    }
    assert_eq!(snapshot(env)?, before, "{args:?} should not write");
    Ok(())
}

#[test]
fn test_add_accepts_valid_tags() -> Result<()> {
    let env = setup_test_env();
    let tags = [
        "agent-ux", "rfc006", "2026", "0123", "true", "null", "a", "0", "a-1-b",
    ];
    let mut args = vec!["add", "Valid tags", "--json"];
    for tag in tags {
        args.extend(["--tag", tag]);
    }

    let output = env.pebble().args(&args).output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let task: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(task["tags"], serde_json::json!(tags));

    let id = task["id"].as_str().context("id should be a string")?;
    let show = env.pebble().args(["show", id, "--json"]).output()?;
    assert!(show.status.success());
    let loaded: Value = serde_json::from_slice(&show.stdout)?;
    assert_eq!(loaded["tags"], serde_json::json!(tags));
    Ok(())
}

#[test]
fn test_add_deduplicates_repeated_tags() -> Result<()> {
    let env = setup_test_env();
    let output = env
        .pebble()
        .args([
            "add",
            "Duplicate tags",
            "--tag",
            "dup",
            "--tag",
            "other",
            "--tag",
            "dup",
            "--json",
        ])
        .output()?;

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let added: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(added["tags"], serde_json::json!(["dup", "other"]));

    let id = added["id"].as_str().context("id should be a string")?;
    let show = env.pebble().args(["show", id, "--json"]).output()?;
    assert!(show.status.success());
    let loaded: Value = serde_json::from_slice(&show.stdout)?;
    assert_eq!(loaded["tags"], serde_json::json!(["dup", "other"]));
    Ok(())
}

#[test]
fn test_add_rejects_invalid_tags_with_suggestion_and_writes_nothing() -> Result<()> {
    let cases = [
        ("Agent UX", Some("agent-ux")),
        ("agent_ux", Some("agent-ux")),
        (" tag ", Some("tag")),
        ("-agent", Some("agent")),
        ("agent-", Some("agent")),
        ("agent--ux", Some("agent-ux")),
        ("agent/ux", Some("agent-ux")),
        ("café", Some("cafe")),
        ("!!!", None),
        ("---", None),
        ("___", None),
    ];

    for (raw, suggestion) in cases {
        let env = setup_test_env();
        let arg = format!("--tag={raw}");
        assert_tag_rejected(&env, &["add", "Title", &arg], "--tag", suggestion)?;
    }

    // One invalid tag among repeated values must also fail without writing.
    let env = setup_test_env();
    assert_tag_rejected(
        &env,
        &["add", "Title", "--tag", "ok", "--tag", "Bad Tag"],
        "--tag",
        Some("bad-tag"),
    )?;
    Ok(())
}

#[test]
fn test_update_add_tag_rejects_invalid_tags_and_writes_nothing() -> Result<()> {
    let cases = [
        ("Agent UX", Some("agent-ux")),
        ("self_hosted", Some("self-hosted")),
        ("!!!", None),
    ];

    for (raw, suggestion) in cases {
        let env = setup_test_env();
        write_task_with_id(&env.tasks_dir, "PROJ-1");
        let arg = format!("--add-tag={raw}");
        assert_tag_rejected(&env, &["update", "PROJ-1", &arg], "--add-tag", suggestion)?;
    }
    Ok(())
}

#[test]
fn test_check_reports_invalid_tags_in_text_json_and_fix() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    TaskBuilder::new("PROJ-1")
        .tags(&["valid-tag", "Agent UX", "agent_ux", "!!!"])
        .write(&active_dir);
    let path = active_dir.join("PROJ-1.md");
    let original = fs::read_to_string(&path)?;

    let human = env.pebble().args(["check"]).output()?;
    assert_eq!(human.status.code(), Some(1));
    assert!(human.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&human.stderr);
    for expected in [
        "Invalid tag: 'Agent UX' (try 'agent-ux')",
        "Invalid tag: 'agent_ux' (try 'agent-ux')",
        "Invalid tag: '!!!'",
        "Found 3 issue(s).",
    ] {
        assert!(stderr.contains(expected), "{expected} not in {stderr}");
    }
    assert!(!stderr.contains("valid-tag"), "{stderr}");

    let json_out = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(json_out.status.code(), Some(1));
    let payload: Value = serde_json::from_slice(&json_out.stdout)?;
    assert_eq!(payload["ok"], Value::Bool(false));
    assert_eq!(payload["detected"], 1);
    assert_eq!(payload["parsed"], 1);
    let errors = payload["errors"]
        .as_array()
        .context("errors should be an array")?;
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors.iter().all(|e| e["code"] == "invalid_tag"));
    assert!(errors.iter().all(|e| e["line"].is_null()));

    // `check --fix` must report the findings without rewriting the tags.
    let fix = env.pebble().args(["check", "--fix"]).output()?;
    assert_eq!(fix.status.code(), Some(1));
    assert_eq!(fs::read_to_string(&path)?, original);
    Ok(())
}

#[test]
fn test_check_preserves_raw_invalid_tag_in_json_and_sanitizes_in_text() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let hostile = "bad\u{1b}[31m\nFORGED";
    TaskBuilder::new("PROJ-1")
        .tags(&[hostile])
        .write(&active_dir);

    let human = env.pebble().args(["check"]).output()?;
    assert_eq!(human.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(
        stderr.contains("Invalid tag: 'bad␛[31m␊FORGED'"),
        "{stderr}"
    );
    assert!(!stderr.lines().any(|line| line.starts_with("FORGED")));

    let json_out = env.pebble().args(["check", "--json"]).output()?;
    assert_eq!(json_out.status.code(), Some(1));
    let payload: Value = serde_json::from_slice(&json_out.stdout)?;
    let message = payload["errors"][0]["message"]
        .as_str()
        .context("message should be a string")?;
    assert!(message.contains(hostile), "{message:?}");
    Ok(())
}

#[test]
fn test_other_commands_read_and_fix_tasks_with_invalid_tags() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    TaskBuilder::new("PROJ-1")
        .tags(&["Agent UX", "self_hosted"])
        .write(&active_dir);

    let list = env
        .pebble()
        .args(["list", "--tag", "Agent UX", "--json"])
        .output()?;
    assert!(list.status.success());
    let listed: Value = serde_json::from_slice(&list.stdout)?;
    assert_eq!(listed["tasks"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["tasks"][0]["id"], "PROJ-1");

    assert!(
        env.pebble()
            .args(["show", "PROJ-1"])
            .output()?
            .status
            .success()
    );
    assert!(env.pebble().args(["next"]).output()?.status.success());

    // Unrelated updates still succeed while preserving existing invalid tags.
    let touch = env
        .pebble()
        .args(["update", "PROJ-1", "--status", "in_progress", "--json"])
        .output()?;
    assert!(touch.status.success());
    let touched: Value = serde_json::from_slice(&touch.stdout)?;
    assert_eq!(
        touched["tags"],
        serde_json::json!(["Agent UX", "self_hosted"])
    );

    // `update --remove-tag` accepts invalid tags so they can be repaired.
    let update = env
        .pebble()
        .args([
            "update",
            "PROJ-1",
            "--remove-tag",
            "Agent UX",
            "--remove-tag",
            "self_hosted",
            "--add-tag",
            "agent-ux",
            "--add-tag",
            "self-hosted",
            "--json",
        ])
        .output()?;
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    let updated: Value = serde_json::from_slice(&update.stdout)?;
    assert_eq!(
        updated["tags"],
        serde_json::json!(["agent-ux", "self-hosted"])
    );

    let check = env.pebble().args(["check"]).output()?;
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    Ok(())
}
