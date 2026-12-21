use anyhow::Result;
use predicates::prelude::*;
use std::fs;
use std::path::PathBuf;

use super::support::{TestEnv, setup_test_env};

#[test]
fn test_check_and_fix_accept_non_canonical_frontmatter_and_newlines_untouched() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;

    let cases = [
        (
            "dirty-task.md",
            "---\nid: pebl-dirty\ntitle: Dirty Task\nstatus: todo\ncreated_at: 2026-03-01T00:00:00+00:00\nneeds: []\ntags: []\n---\nBody content",
        ),
        (
            "extra-nl.md",
            "---\nid: pebl-extra-nl\ntitle: Extra Newlines\nstatus: todo\ncreated_at: 2026-03-01T00:00:00+00:00\n---\nBody with extra newlines\n\n\n",
        ),
        (
            "prettier-json.md",
            "---\n{\n  \"id\": \"pebl-prettier\",\n  \"title\": 'Prettier \"quoted\" task',\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00+00:00\",\n  \"tags\": [\"rfc006\",],\n}\n---\n\nPrettier body\n",
        ),
    ];

    for (name, content) in cases {
        fs::write(active_dir.join(name), content)?;
    }

    // Formatting differences are never findings.
    env.pebble()
        .arg("check")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Checked 3 task files. No problems found.",
        ));

    // check --fix leaves every file byte-identical when nothing needs repair.
    env.pebble()
        .args(["check", "--fix"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No repairs needed."));

    for (name, expected) in cases {
        let on_disk = fs::read_to_string(active_dir.join(name))?;
        assert_eq!(on_disk, expected, "{name} should not be rewritten by --fix");
    }

    Ok(())
}

fn seed_mixed_json_and_yaml_env() -> Result<(TestEnv, PathBuf, PathBuf)> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    let archive_dir = env.tasks_dir.join("archive");
    fs::create_dir_all(&active_dir)?;
    fs::create_dir_all(&archive_dir)?;

    let archive_path = archive_dir.join("legacy-done.md");
    let active_path = active_dir.join("legacy-todo.md");
    fs::write(
        &archive_path,
        "---\n{\n  \"id\": \"PROJ-OLD-DONE\",\n  \"title\": \"Legacy Archived JSON\",\n  \"status\": \"done\",\n  \"priority\": 3,\n  \"created_at\": \"2026-01-01T00:00:00+00:00\",\n  \"resolved_at\": \"2026-01-02T00:00:00+00:00\",\n  \"tags\": [\"legacy\",],\n}\n---\n\nArchived JSON body\n",
    )?;
    fs::write(
        &active_path,
        "---\nid: PROJ-OLD-TODO\ntitle: Legacy Active YAML\nstatus: todo\npriority: 1\ncreated_at: 2026-01-03T00:00:00+00:00\nneeds:\n  - PROJ-OLD-DONE\ntags:\n  - yaml\n  - migration\n---\r\n\r\nActive YAML body   \r\n```md\r\n---\r\n```\r\nNo final newline",
    )?;

    Ok((env, archive_path, active_path))
}

#[test]
fn test_mixed_prettier_json_and_yaml_pass_check_and_preserve_body_on_update() -> Result<()> {
    let (env, archive_path, active_path) = seed_mixed_json_and_yaml_env()?;

    // Read commands seamlessly handle mixed Prettier-JSON and YAML files.
    let list_out = env.pebble().args(["list", "--all", "--json"]).output()?;
    assert!(list_out.status.success());
    let list_json: serde_json::Value = serde_json::from_slice(&list_out.stdout)?;
    assert_eq!(list_json["tasks"].as_array().map(Vec::len), Some(2));

    let next_out = env.pebble().args(["next", "--json"]).output()?;
    assert!(next_out.status.success());
    let next_json: serde_json::Value = serde_json::from_slice(&next_out.stdout)?;
    assert_eq!(next_json["tasks"][0]["id"], "PROJ-OLD-TODO");

    // check passes with zero findings on both Prettier JSON and YAML.
    env.pebble()
        .arg("check")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Checked 2 task files. No problems found.",
        ));

    // Updating status rewrites frontmatter to block YAML while preserving body bytes verbatim.
    env.pebble()
        .args(["update", "PROJ-OLD-TODO", "--status", "in_progress"])
        .assert()
        .success();

    let updated = fs::read_to_string(&active_path)?;
    assert!(updated.contains("status: in_progress\n"));
    assert!(
        updated
            .ends_with("---\r\n\r\nActive YAML body   \r\n```md\r\n---\r\n```\r\nNo final newline"),
        "Markdown body bytes must remain identical on frontmatter-only update:\n{updated:?}"
    );

    // show --json still emits the trimmed body view.
    let show_out = env
        .pebble()
        .args(["show", "PROJ-OLD-TODO", "--json"])
        .output()?;
    assert!(show_out.status.success());
    let show_json: serde_json::Value = serde_json::from_slice(&show_out.stdout)?;
    assert_eq!(
        show_json["body"],
        "Active YAML body   \r\n```md\r\n---\r\n```\r\nNo final newline"
    );

    // Untouched archived Prettier JSON file stays completely unmodified.
    let archive_after = fs::read_to_string(&archive_path)?;
    assert!(archive_after.contains("\"tags\": [\"legacy\",],"));
    Ok(())
}

#[test]
fn test_check_fix_backfill_preserves_body_bytes() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;
    let path = active_dir.join("missing-created.md");
    fs::write(
        &path,
        "---\nid: BODY-FIX\ntitle: Fix me\nstatus: todo\n---\r\n\r\nUntouched CRLF body   ",
    )?;

    env.pebble()
        .args(["check", "--fix"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fixed 1 task(s)."));

    let updated = fs::read_to_string(&path)?;
    assert!(updated.contains("created_at: "));
    assert!(
        updated.ends_with("---\r\n\r\nUntouched CRLF body   "),
        "check --fix must preserve body bytes verbatim:\n{updated:?}"
    );
    Ok(())
}

#[test]
fn test_prettier_variants_and_add_blocks_reopen_preserve_body_bytes() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    let archive_dir = env.tasks_dir.join("archive");
    fs::create_dir_all(&active_dir)?;
    fs::create_dir_all(&archive_dir)?;

    let sq_path = active_dir.join("single-quote.md");
    fs::write(
        &sq_path,
        "---\n{\n  'id': 'PR-SQ',\n  'title': 'Single quoted title',\n  'status': 'todo',\n  'created_at': '2026-03-01T00:00:00+00:00',\n}\n---\n\n  Indented body   \n\n",
    )?;
    let wrap_path = active_dir.join("wrapped.md");
    fs::write(
        &wrap_path,
        "---\r\nid: PR-WRAP\r\ntitle: >-\r\n    Folded title across\r\n    two lines\r\nstatus: todo\r\ncreated_at: 2026-03-01T00:00:00+00:00\r\ntags:\r\n    - prettier\r\n---\r\n\r\nCRLF wrapped body   ",
    )?;
    let arch_path = archive_dir.join("reopen-me.md");
    fs::write(
        &arch_path,
        "---\nid: PR-ARCH\ntitle: Archived task\nstatus: done\ncreated_at: 2026-03-01T00:00:00+00:00\nresolved_at: 2026-03-02T00:00:00+00:00\n---\r\n\r\nArchived body untouched  ",
    )?;

    // All three Prettier/CRLF files pass check cleanly.
    env.pebble()
        .arg("check")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Checked 3 task files. No problems found.",
        ));

    // add --blocks updates PR-SQ's frontmatter while keeping its body byte-identical.
    env.pebble()
        .args(["add", "Blocker task", "--blocks", "PR-SQ"])
        .assert()
        .success();
    let sq_after = fs::read_to_string(&sq_path)?;
    assert!(sq_after.ends_with("---\n\n  Indented body   \n\n"));

    // Reopening an archived task moves it to active/ while preserving its body byte-identical.
    env.pebble()
        .args(["update", "PR-ARCH", "--status", "todo"])
        .assert()
        .success();
    let reopened = fs::read_to_string(active_dir.join("reopen-me.md"))?;
    assert!(reopened.ends_with("---\r\n\r\nArchived body untouched  "));
    Ok(())
}

#[test]
fn test_check_fix_backfills_created_at_from_earlier_existing_timestamp() -> Result<()> {
    let env = setup_test_env();
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir_all(&active_dir)?;

    fs::write(
        active_dir.join("only-modified.md"),
        "---\nid: BF-MOD\ntitle: Only modified\nstatus: todo\nmodified_at: 2026-03-02T00:00:00Z\n---\n",
    )?;
    fs::write(
        active_dir.join("only-resolved.md"),
        "---\nid: BF-RES\ntitle: Only resolved\nstatus: done\nresolved_at: 2026-03-04T00:00:00Z\n---\n",
    )?;
    fs::write(
        active_dir.join("both-timestamps.md"),
        "---\nid: BF-BOTH\ntitle: Both timestamps\nstatus: done\nmodified_at: 2026-03-08T00:00:00Z\nresolved_at: 2026-03-03T00:00:00Z\n---\n",
    )?;

    env.pebble()
        .args(["check", "--fix"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fixed 3 task(s)."));

    for (id, expected_created) in [
        ("BF-MOD", "2026-03-02T00:00:00+00:00"),
        ("BF-RES", "2026-03-04T00:00:00+00:00"),
        ("BF-BOTH", "2026-03-03T00:00:00+00:00"),
    ] {
        let show = env.pebble().args(["show", id, "--json"]).output()?;
        assert!(show.status.success());
        let task: serde_json::Value = serde_json::from_slice(&show.stdout)?;
        assert_eq!(task["created_at"], expected_created, "task {id}");
    }

    Ok(())
}
