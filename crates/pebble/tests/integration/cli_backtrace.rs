//! With `RUST_BACKTRACE`, an error names the pebble source line that it comes from.

use super::support::setup_test_env;
use anyhow::Result;
use std::fs;

#[test]
fn test_rust_backtrace_adds_the_source_line() -> Result<()> {
    let env = setup_test_env();

    let output = env
        .pebble()
        .env("RUST_BACKTRACE", "1")
        .args(["--dir", ".pebble/config.toml", "list"])
        .output()?;

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("Error: Tasks path"), "{stderr}");
    assert!(stderr.contains("context.rs:"), "{stderr}");
    Ok(())
}

#[test]
fn test_rust_backtrace_locates_invalid_issue_prefix_in_the_command() -> Result<()> {
    for (args, source_file) in [
        (&["add", "Title"][..], "commands_add.rs:"),
        (&["init"], "commands_init.rs:"),
    ] {
        let env = setup_test_env();
        fs::write(
            env.root.join(".pebble/config.toml"),
            "tasks-dir = \"tasks/\"\nissue-prefix = \"a_b\"\n",
        )?;

        let output = env
            .pebble()
            .env("RUST_BACKTRACE", "1")
            .args(args)
            .output()?;

        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Only the line below "Location:" counts, since a backtrace can name the file as well.
        let location = stderr
            .lines()
            .skip_while(|line| line.trim() != "Location:")
            .nth(1);
        assert!(
            location.is_some_and(|line| line.contains(source_file)),
            "{args:?}: {stderr}"
        );
    }
    Ok(())
}
