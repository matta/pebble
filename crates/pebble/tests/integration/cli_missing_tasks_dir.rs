//! A project whose tasks directory is missing, as in a fresh clone, since git drops empty ones.

use super::support::{TestEnv, setup_test_env};
use anyhow::Result;
use serde_json::{Value, json};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::process::Output;

const WARNING: &str =
    "Warning: tasks directory 'tasks' does not exist. Run 'pebble init' to create it.\n";

fn env_without_tasks_dir() -> Result<TestEnv> {
    let env = setup_test_env();
    fs::remove_dir(&env.tasks_dir)?;
    Ok(env)
}

fn run(env: &TestEnv, args: &[&str]) -> Result<Output> {
    Ok(env.pebble().args(args).output()?)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn test_commands_warn_and_treat_it_as_empty() -> Result<()> {
    for (args, exit_code) in [
        (&["list"][..], 0),
        (&["list", "--json"], 0),
        (&["archive"], 0),
        (&["next", "--json"], 0),
        (&["next"], 0),
        (&["search", "x"], 0),
        (&["search", "x", "--json"], 0),
        (&["show", "PROJ-1"], 1),
        (&["update", "PROJ-1", "--status", "done"], 1),
        (&["add", "New", "--blocks", "PROJ-1"], 1),
    ] {
        let env = env_without_tasks_dir()?;
        let output = run(&env, args)?;
        let stderr = stderr(&output);
        assert_eq!(output.status.code(), Some(exit_code), "{args:?}: {stderr}");
        assert!(stderr.starts_with(WARNING), "{args:?}: {stderr}");
        assert!(!env.tasks_dir.exists(), "{args:?}");
    }
    Ok(())
}

#[test]
fn test_json_output_is_the_same_as_without_tasks() -> Result<()> {
    let env = env_without_tasks_dir()?;
    for args in [
        &["list", "--json"][..],
        &["next", "--json"],
        &["search", "x", "--json"],
    ] {
        let output = run(&env, args)?;
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout)?,
            json!({ "tasks": [] }),
            "{args:?}"
        );
        assert_eq!(stderr(&output), WARNING, "{args:?}");
    }
    Ok(())
}

#[test]
fn test_add_warns_and_creates_it() -> Result<()> {
    let env = env_without_tasks_dir()?;
    let output = run(&env, &["add", "New"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).starts_with(WARNING), "{}", stderr(&output));
    assert!(env.tasks_dir.join("active/new.md").is_file());

    let output = run(&env, &["list"])?;
    assert_eq!(stderr(&output), "");
    Ok(())
}

#[test]
fn test_commands_that_need_no_tasks_do_not_warn() -> Result<()> {
    let env = env_without_tasks_dir()?;
    for args in [
        &["config", "get", "tasks-dir"][..],
        &["guide"],
        &["help-json"],
    ] {
        let output = run(&env, args)?;
        assert!(output.status.success(), "{args:?}");
        assert_eq!(stderr(&output), "", "{args:?}");
    }
    Ok(())
}

// Plain `pebble init` would create a second project in the subdirectory.
#[test]
fn test_warning_in_a_subdirectory_names_the_command_for_the_project() -> Result<()> {
    let env = env_without_tasks_dir()?;
    let subdir = env.root.join("src/deep");
    fs::create_dir_all(&subdir)?;

    let output = env.pebble().current_dir(&subdir).arg("list").output()?;
    assert_eq!(
        stderr(&output),
        "Warning: tasks directory '../../tasks' does not exist. Run 'pebble -C ../.. init' to create it.\n"
    );

    let args = ["-C", "../..", "init"];
    let output = env.pebble().current_dir(&subdir).args(args).output()?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(env.tasks_dir.is_dir());
    Ok(())
}

#[test]
fn test_check_reports_it() -> Result<()> {
    let env = env_without_tasks_dir()?;

    let output = run(&env, &["check"])?;
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(
        text.contains("tasks: Tasks directory does not exist. Run 'pebble init' to create it.\n"),
        "{text}"
    );
    assert!(!text.contains("Warning"), "{text}");

    for args in [&["check", "--json"][..], &["check", "--fix", "--json"]] {
        let output = run(&env, args)?;
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["ok"], false, "{args:?}");
        assert_eq!(
            value["errors"],
            json!([{
                "file": "tasks",
                "line": null,
                "message": "Tasks directory does not exist. Run 'pebble init' to create it.",
                "code": "missing_tasks_dir",
            }]),
            "{args:?}"
        );
        assert!(!env.tasks_dir.exists(), "{args:?}");
    }
    Ok(())
}

#[test]
fn test_directory_from_flag_must_exist() -> Result<()> {
    let env = setup_test_env();
    for args in [
        &["--dir", "nope", "list"][..],
        &["--dir", "nope", "add", "New"],
        &["--dir", "nope", "check"],
    ] {
        let output = run(&env, args)?;
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert_eq!(
            stderr(&output),
            "Error: Tasks directory 'nope' (from --dir) does not exist\n",
            "{args:?}"
        );
        assert!(!env.root.join("nope").exists(), "{args:?}");
    }
    Ok(())
}

#[test]
fn test_directory_from_flag_must_be_a_directory() -> Result<()> {
    let env = setup_test_env();
    let file_path = env.root.join("not-a-dir");
    fs::write(&file_path, "hello")?;

    for args in [
        &["--dir", "not-a-dir", "list"][..],
        &["--dir", "not-a-dir", "add", "New"],
        &["--dir", "not-a-dir", "check"],
    ] {
        let output = run(&env, args)?;
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert_eq!(
            stderr(&output),
            "Error: Tasks path 'not-a-dir' (from --dir) is not a directory\n",
            "{args:?}"
        );
    }

    #[cfg(unix)]
    {
        let dangling = env.root.join("dangling-dir");
        symlink("nowhere", &dangling)?;
        for args in [
            &["--dir", "dangling-dir", "list"][..],
            &["--dir", "dangling-dir", "add", "New"],
            &["--dir", "dangling-dir", "check"],
        ] {
            let output = run(&env, args)?;
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            assert_eq!(
                stderr(&output),
                "Error: Tasks path 'dangling-dir' (from --dir) is not a directory\n",
                "{args:?}"
            );
        }
    }

    Ok(())
}

// The trailing slash matters: the system calls report such a path as missing.
#[cfg(unix)]
#[test]
fn test_file_or_dangling_symlink_is_not_missing() -> Result<()> {
    for is_symlink in [false, true] {
        let env = env_without_tasks_dir()?;
        fs::write(
            env.root.join(".pebble/config.toml"),
            "tasks-dir = \"tasks/\"\n",
        )?;
        if is_symlink {
            symlink("nowhere", &env.tasks_dir)?;
        } else {
            fs::write(&env.tasks_dir, "")?;
        }

        for args in [&["list"][..], &["add", "New"], &["check"], &["init"]] {
            let output = run(&env, args)?;
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            let stderr = stderr(&output);
            assert!(
                stderr.starts_with("Error: ") && stderr.contains("is not a directory"),
                "{args:?}: {stderr}"
            );
        }
        assert!(!env.root.join(".pebble/AGENTS.md").exists());
    }
    Ok(())
}
