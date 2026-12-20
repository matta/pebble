//! Every path that a command reports opens as it is from the current directory, as `-C` sets it.

use super::support::{TaskBuilder, TestEnv, setup_test_env};
use anyhow::{Context, Result};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Creates `src/deep/` to run from, an active task PROJ-1, and PROJ-OLD, which is due for archiving.
fn setup() -> Result<TestEnv> {
    let env = setup_test_env();
    fs::create_dir_all(env.root.join("src/deep"))?;
    let active_dir = env.tasks_dir.join("active");
    fs::create_dir(&active_dir)?;
    TaskBuilder::new("PROJ-1").write(&active_dir);
    fs::write(
        active_dir.join("PROJ-OLD.md"),
        "---\nid: PROJ-OLD\ntitle: Old\nstatus: done\ncreated_at: 2024-01-01T00:00:00Z\nresolved_at: 2024-01-02T00:00:00Z\n---\n",
    )?;
    Ok(env)
}

/// Runs pebble in `cwd` and returns its stdout and stderr.
fn run(env: &TestEnv, cwd: &Path, global_args: &[&str], args: &[&str]) -> Result<(String, String)> {
    let assert = env
        .pebble()
        .current_dir(cwd)
        .args(global_args)
        .args(args)
        .assert()
        .success();
    let output = assert.get_output();
    Ok((
        String::from_utf8(output.stdout.clone())?,
        String::from_utf8(output.stderr.clone())?,
    ))
}

/// Runs each command that reports a path, from `cwd` under the project root.
///
/// Checks that the paths start with `tasks_prefix` and open from `cwd`.
fn assert_paths_open(cwd: &str, global_args: &[&str], tasks_prefix: &str) -> Result<()> {
    assert_paths_open_from(cwd, cwd, global_args, tasks_prefix)
}

/// Like [`assert_paths_open`], but the paths must open from `base`, which a `-C` flag names.
fn assert_paths_open_from(
    base: &str,
    cwd: &str,
    global_args: &[&str],
    tasks_prefix: &str,
) -> Result<()> {
    let env = setup()?;
    let cwd = env.root.join(cwd);
    let base = env.root.join(base);
    let check = |args: &[&str], path: &str, file: &str| {
        assert_eq!(path, format!("{tasks_prefix}{file}"), "{args:?}");
        assert!(base.join(path).is_file(), "{args:?}: {path} does not open");
    };

    let json_commands: [(&[&str], &str, &str); 8] = [
        (&["list", "--json"], "/tasks/0/path", "active/PROJ-1.md"),
        (&["next", "--json"], "/tasks/0/path", "active/PROJ-1.md"),
        (
            &["search", "PROJ-1", "--json"],
            "/tasks/0/path",
            "active/PROJ-1.md",
        ),
        (&["show", "PROJ-1", "--json"], "/path", "active/PROJ-1.md"),
        (
            &["show", "PROJ-1", "--path-only", "--json"],
            "/path",
            "active/PROJ-1.md",
        ),
        (
            &["update", "PROJ-1", "--add-tag", "x", "--json"],
            "/path",
            "active/PROJ-1.md",
        ),
        (&["add", "New", "--json"], "/path", "active/new.md"),
        (
            &["archive", "--json"],
            "/archived/0/moved_to",
            "archive/PROJ-OLD.md",
        ),
    ];
    for (args, pointer, file) in json_commands {
        let (stdout, _) = run(&env, &cwd, global_args, args)?;
        let json: Value = serde_json::from_str(&stdout)?;
        let path = json
            .pointer(pointer)
            .and_then(Value::as_str)
            .with_context(|| format!("no {pointer} in {stdout}"))?;
        check(args, path, file);
    }

    let args = ["show", "PROJ-1", "--path-only"];
    let (stdout, _) = run(&env, &cwd, global_args, &args)?;
    check(&args, stdout.trim_end(), "active/PROJ-1.md");

    let args = ["show", "PROJ-1"];
    let (stdout, _) = run(&env, &cwd, global_args, &args)?;
    let path = stdout.lines().find_map(|line| line.strip_prefix("Path: "));
    check(&args, path.context("no Path line")?, "active/PROJ-1.md");

    let args = ["add", "Other"];
    let (_, stderr) = run(&env, &cwd, global_args, &args)?;
    let (_, path) = stderr.trim_end().split_once(" at ").context("no path")?;
    check(&args, path, "active/other.md");
    Ok(())
}

#[test]
fn test_paths_from_project_root() -> Result<()> {
    assert_paths_open("", &[], "tasks/")
}

#[test]
fn test_paths_from_subdirectory() -> Result<()> {
    assert_paths_open("src/deep", &[], "../../tasks/")
}

#[test]
fn test_paths_from_inside_tasks_dir() -> Result<()> {
    assert_paths_open("tasks", &[], "")
}

#[test]
fn test_paths_with_directory_flag_are_relative_to_the_directory_it_names() -> Result<()> {
    assert_paths_open_from("src/deep", "", &["-C", "src/deep"], "../../tasks/")?;
    assert_paths_open_from("", "src/deep", &["-C", "../.."], "tasks/")
}

#[test]
fn test_paths_with_dir_flag() -> Result<()> {
    assert_paths_open("", &["--dir", "tasks"], "tasks/")?;
    assert_paths_open("", &["--dir", "./tasks/"], "tasks/")?;
    assert_paths_open("src/deep", &["--dir", "../../tasks"], "../../tasks/")
}

#[test]
fn test_paths_with_both_directory_and_dir_flags() -> Result<()> {
    assert_paths_open_from("src", "", &["-C", "src", "--dir", "../tasks"], "../tasks/")
}

/// A symlink in `--dir` must not be resolved by cancelling a `..` against its name.
#[cfg(unix)]
#[test]
fn test_path_with_dir_flag_through_symlink_opens() -> Result<()> {
    use std::os::unix::fs::symlink;

    let env = setup()?;
    let cwd = env.root.join("src");
    symlink(env.tasks_dir.join("active"), cwd.join("link"))?;

    let args = ["show", "PROJ-1", "--path-only"];
    let (stdout, _) = run(&env, &cwd, &["--dir", "link/.."], &args)?;
    let path = stdout.trim_end();
    assert!(cwd.join(path).is_file(), "{path} does not open");
    Ok(())
}

#[test]
fn test_path_with_absolute_dir_flag_opens() -> Result<()> {
    let env = setup()?;
    let cwd = env.root.join("src");
    let dir = env.tasks_dir.display().to_string();

    let args = ["show", "PROJ-1", "--path-only"];
    let (stdout, _) = run(&env, &cwd, &["--dir", &dir], &args)?;
    let path = stdout.trim_end();
    assert!(Path::new(path).is_relative(), "{path} is absolute");
    assert!(cwd.join(path).is_file(), "{path} does not open");
    Ok(())
}

/// Runs `pebble check`, with and without `--fix`, and checks which files the findings name.
///
/// The files must open from `cwd`, which is under the project root.
fn assert_check_files(
    env: &TestEnv,
    cwd: &str,
    global_args: &[&str],
    expected: &[&str],
) -> Result<()> {
    let cwd = env.root.join(cwd);
    for args in [&["check", "--json"][..], &["check", "--fix", "--json"]] {
        let assert = env
            .pebble()
            .current_dir(&cwd)
            .args(global_args)
            .args(args)
            .assert()
            .code(1);
        let json: Value = serde_json::from_slice(&assert.get_output().stdout)?;
        let files: Vec<&str> = json["errors"]
            .as_array()
            .context("no errors")?
            .iter()
            .filter_map(|error| error["file"].as_str())
            .collect();
        assert_eq!(files, expected, "{args:?}");
        for file in files {
            assert!(cwd.join(file).is_file(), "{args:?}: {file} does not open");
        }
    }
    Ok(())
}

#[test]
fn test_check_files_are_relative_to_current_directory() -> Result<()> {
    let env = setup()?;
    // A file that doesn't load, one in the wrong place, and a config file with an unknown key.
    fs::write(env.tasks_dir.join("active/bad.md"), "no frontmatter")?;
    TaskBuilder::new("PROJ-2").write(&env.tasks_dir);
    fs::write(
        env.root.join(".pebble/config.toml"),
        "tasks-dir = \"tasks\"\ntask-dir = \"x\"\n",
    )?;

    assert_check_files(
        &env,
        "",
        &[],
        &[
            ".pebble/config.toml",
            "tasks/PROJ-2.md",
            "tasks/active/bad.md",
        ],
    )?;
    assert_check_files(
        &env,
        "src/deep",
        &[],
        &[
            "../../.pebble/config.toml",
            "../../tasks/PROJ-2.md",
            "../../tasks/active/bad.md",
        ],
    )?;
    assert_check_files(
        &env,
        "tasks",
        &[],
        &["../.pebble/config.toml", "PROJ-2.md", "active/bad.md"],
    )
}

#[test]
fn test_check_files_with_config_flag() -> Result<()> {
    let env = setup()?;
    fs::write(
        env.root.join("src/other.toml"),
        "tasks-dir = \"tasks\"\ntask-dir = \"x\"\n",
    )?;
    let absolute = env.root.join("src/other.toml").canonicalize()?;
    let absolute = absolute.display().to_string();

    assert_check_files(&env, "src", &["--config", "other.toml"], &["other.toml"])?;
    assert_check_files(
        &env,
        "src/deep",
        &["--config", "../other.toml"],
        &["../other.toml"],
    )?;
    assert_check_files(
        &env,
        "src/deep",
        &["--config", &absolute],
        &["../other.toml"],
    )
}
