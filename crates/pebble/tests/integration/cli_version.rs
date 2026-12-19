use anyhow::{Context, Result};
use assert_cmd::cargo_bin;
use std::path::Path;
use std::process::Command;

/// The commit this source tree is at, or `None` when it has no git metadata.
fn source_revision() -> Result<Option<String>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !root.join(".git").exists() {
        return Ok(None);
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD"])
        .env_remove("GIT_DIR")
        .output()
        .context("run git")?;
    anyhow::ensure!(output.status.success(), "git rev-parse failed");
    Ok(Some(String::from_utf8(output.stdout)?.trim().to_string()))
}

#[test]
fn version_names_the_git_revision() -> Result<()> {
    let expected = match source_revision()? {
        Some(revision) => format!(
            "pebble {} ({})\n",
            env!("CARGO_PKG_VERSION"),
            &revision[..12]
        ),
        None => format!("pebble {}\n", env!("CARGO_PKG_VERSION")),
    };

    for flag in ["--version", "-V"] {
        let output = Command::new(cargo_bin!()).arg(flag).output()?;
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout)?, expected);
    }
    Ok(())
}
