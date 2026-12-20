#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
use assert_cmd::Command;
use assert_cmd::cargo_bin;
use pebble::commands_guide::KEY_RULES;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

// These tests cannot use the shared `TestEnv` fixture from `support.rs`
// because `TestEnv::setup_test_env()` creates an already-initialized project
// (with `.pebble/config.toml` and a tasks directory). The `init` command
// requires an un-initialized directory to test against.

#[test]
fn test_init_generates_useful_agents_md() {
    let temp = tempfile::tempdir().expect("temp directory should be created");
    let root = temp.path();

    let mut cmd = Command::new(cargo_bin!());
    cmd.current_dir(root).args(["init"]).assert().success();

    let agents_content =
        fs::read_to_string(root.join(".pebble/AGENTS.md")).expect("AGENTS.md should exist");

    assert!(
        agents_content.contains(KEY_RULES),
        "AGENTS.md should hold the key rules. Got: {agents_content}"
    );
    assert!(
        agents_content.contains("docs/pebble/"),
        "AGENTS.md should mention configured task storage path. Got: {agents_content}"
    );
    assert!(
        agents_content.contains("docs/pebble/active/"),
        "AGENTS.md should mention active/ subdirectory. Got: {agents_content}"
    );
    assert!(
        agents_content.contains("docs/pebble/archive/"),
        "AGENTS.md should mention archive/ subdirectory. Got: {agents_content}"
    );
}

#[test]
fn test_init_path_traversal_prevention() {
    let temp = tempfile::tempdir().expect("temp directory should be created");
    let root = temp.path();
    let subdir = root.join("project");
    fs::create_dir(&subdir).expect("subdir should be created");

    // Try to init inside 'project' but point tasks dir to '../outside'
    // 'outside' would be a sibling of 'project', i.e. directly under 'root'.
    let mut cmd = Command::new(cargo_bin!());
    let output = cmd
        .current_dir(&subdir)
        .args(["init", "--dir", "../outside"])
        .output()
        .expect("pebble command should execute successfully");

    // Must NOT succeed
    assert!(
        !output.status.success(),
        "Command should have failed due to path traversal attempt"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("tasks-dir") && stderr.contains("parent directory components"),
        "Error message should mention invalid path components. Got: {}",
        stderr
    );

    assert!(
        !subdir.join(".pebble").exists(),
        "A rejected --dir should leave nothing behind"
    );

    // Verify the directory was NOT created
    assert!(
        !root.join("outside").exists(),
        "Directory should NOT have been created via traversal"
    );
}

fn pebble(dir: &Path, args: &[&str]) -> Output {
    Command::new(cargo_bin!())
        .current_dir(dir)
        .env_remove("PEBBLE_CONFIG")
        .args(args)
        .output()
        .expect("pebble should run")
}

/// Runs pebble, which must succeed, and returns its stderr.
fn stderr_of(dir: &Path, args: &[&str]) -> String {
    let output = pebble(dir, args);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{args:?}: {stderr}");
    stderr
}

/// Creates a temp directory, and returns it with the path that pebble shows for it.
fn temp_root() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().expect("temp directory should be created");
    let root = temp.path().canonicalize().expect("path should resolve");
    (temp, root)
}

#[test]
fn test_init_creates_a_project_with_a_first_task() {
    let (_temp, root) = temp_root();

    assert_eq!(
        stderr_of(&root, &["init"]),
        format!(
            "Initialized pebble project in {}\n\
             Created .pebble/config.toml\n\
             Created .pebble/AGENTS.md\n\
             Created docs/pebble/active/initialize-pebble.md\n",
            root.display()
        )
    );

    assert_eq!(stderr_of(&root, &["check"]), "");
    let output = pebble(&root, &["list", "--all", "--json"]);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be JSON");
    let tasks = value["tasks"].as_array().expect("tasks should be an array");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["title"], "Initialize pebble");
    assert_eq!(tasks[0]["status"], "done");
    assert!(tasks[0]["resolved_at"].is_string());
}

#[test]
fn test_init_restores_only_what_is_missing() {
    let (_temp, root) = temp_root();
    stderr_of(&root, &["init", "--issue-prefix", "PROJ", "--dir", "tasks"]);
    let exists = format!("Pebble project already exists in {}\n", root.display());
    let config = root.join(".pebble/config.toml");
    let agents = root.join(".pebble/AGENTS.md");

    // As in a fresh clone, if there was no task to commit.
    fs::remove_dir_all(root.join("tasks")).expect("tasks should be removed");
    fs::write(&agents, "ours").expect("AGENTS.md should be written");
    let config_before = fs::read_to_string(&config).expect("config should be readable");
    assert_eq!(
        stderr_of(&root, &["init"]),
        format!("{exists}Created tasks/active/initialize-pebble.md\n")
    );
    let task = fs::read_to_string(root.join("tasks/active/initialize-pebble.md"))
        .expect("task should be readable");
    assert!(task.contains("id: PROJ-"), "{task}");

    assert_eq!(stderr_of(&root, &["init"]), exists);
    assert_eq!(
        fs::read_to_string(&config).expect("config should be readable"),
        config_before
    );
    assert_eq!(
        fs::read_to_string(&agents).expect("AGENTS.md should be readable"),
        "ours"
    );

    fs::remove_file(&agents).expect("AGENTS.md should be removed");
    assert_eq!(
        stderr_of(&root, &["init"]),
        format!("{exists}Created .pebble/AGENTS.md\n")
    );
    let text = fs::read_to_string(&agents).expect("AGENTS.md should be readable");
    assert!(text.contains("`tasks/active/`"), "{text}");
}

// Even a task that doesn't load is one.
#[test]
fn test_init_writes_no_first_task_beside_other_tasks() {
    let (_temp, root) = temp_root();
    let archive = root.join("docs/pebble/archive");
    fs::create_dir_all(&archive).expect("directory should be created");
    fs::write(archive.join("bad.md"), "no frontmatter").expect("task should be written");

    let stderr = stderr_of(&root, &["init"]);
    assert!(stderr.contains("Created .pebble/config.toml"), "{stderr}");
    assert!(!root.join("docs/pebble/active").exists());
}

#[test]
fn test_init_ignores_settings_if_there_is_a_config_file() {
    let (_temp, root) = temp_root();
    stderr_of(&root, &["init"]);
    let exists = format!("Pebble project already exists in {}\n", root.display());

    for (args, flags) in [
        (&["init", "--dir", "other"][..], "--dir"),
        (&["--dir", "/abs", "init"], "--dir"),
        (&["init", "--issue-prefix", "X"], "--issue-prefix"),
        (
            &["init", "--issue-prefix", "X", "--dir", "other"],
            "--issue-prefix and --dir",
        ),
    ] {
        assert_eq!(
            stderr_of(&root, args),
            format!(
                "Warning: ignored {flags}, because .pebble/config.toml already exists\n{exists}"
            )
        );
    }
    assert!(!root.join("other").exists());
}

// Otherwise `init` would not create the directory that the other commands miss.
#[test]
fn test_init_uses_the_config_file_from_the_flag() {
    let (_temp, root) = temp_root();
    fs::write(root.join("other.toml"), "tasks-dir = \"elsewhere\"\n")
        .expect("config should be written");

    let stderr = stderr_of(&root, &["--config", "other.toml", "init", "--dir", "x"]);
    assert!(
        stderr.starts_with("Warning: ignored --dir, because other.toml already exists\n"),
        "{stderr}"
    );
    assert!(
        stderr.ends_with("Created elsewhere/active/initialize-pebble.md\n"),
        "{stderr}"
    );
    assert!(!root.join(".pebble/config.toml").exists());

    let output = pebble(&root, &["--config", "missing.toml", "init"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn test_init_json_lists_created_paths() {
    let (_temp, root) = temp_root();
    for created in [
        json!([
            ".pebble/config.toml",
            ".pebble/AGENTS.md",
            "docs/pebble/active/initialize-pebble.md"
        ]),
        json!([]),
    ] {
        let output = pebble(&root, &["init", "--json"]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let value: Value = serde_json::from_slice(&output.stdout).expect("stdout should be JSON");
        assert_eq!(value["status"], "success");
        assert_eq!(value["tasks_dir"], "docs/pebble/");
        assert_eq!(value["issue_prefix"], "issue");
        assert_eq!(value["created"], created);
    }
}

#[test]
fn test_init_escapes_special_characters_in_config_toml() {
    for prefix in [r#"a"b"#, r#"a\b"#, "a\nb", r#"a"b\c"#] {
        let (_temp, root) = temp_root();
        stderr_of(&root, &["init", "--issue-prefix", prefix]);

        let output = pebble(&root, &["config", "get", "issue-prefix"]);
        assert!(
            output.status.success(),
            "prefix {prefix:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            format!("{prefix}\n"),
            "prefix {prefix:?}"
        );
        assert_eq!(stderr_of(&root, &["check"]), "", "prefix {prefix:?}");
    }

    #[cfg(unix)]
    for dir in [r#"ta"sks"#, r#"ta\sks"#, "ta\nsks"] {
        let (_temp, root) = temp_root();
        stderr_of(&root, &["init", "--dir", dir]);

        let output = pebble(&root, &["config", "get", "tasks-dir"]);
        assert!(
            output.status.success(),
            "dir {dir:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            format!("{dir}\n"),
            "dir {dir:?}"
        );
        assert_eq!(stderr_of(&root, &["check"]), "", "dir {dir:?}");
    }
}

#[cfg(unix)]
#[test]
fn test_init_rejects_non_utf8_dir_without_writing() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let (_temp, root) = temp_root();
    let bad_dir = OsStr::from_bytes(b"tasks-\xff");
    let output = Command::new(cargo_bin!())
        .current_dir(&root)
        .env_remove("PEBBLE_CONFIG")
        .arg("init")
        .arg("--dir")
        .arg(bad_dir)
        .output()
        .expect("pebble should run");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("UTF-8"), "{stderr}");
    assert!(
        !root.join(".pebble").exists(),
        "A rejected --dir should leave nothing behind"
    );
}
