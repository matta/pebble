//! Sets `PEBBLE_VERSION`: the package version, plus the git revision when there is one.

use std::env;
use std::path::Path;
use std::process::Command;

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    let version = match git_revision() {
        Some(revision) => format!("{version} ({revision})"),
        None => version.to_string(),
    };
    println!("cargo::rustc-env=PEBBLE_VERSION={version}");
}

fn git_revision() -> Option<String> {
    let root = Path::new(&env::var_os("CARGO_MANIFEST_DIR")?).join("../..");
    // Without this check, git would report on any repository that a plain copy of the source
    // happens to sit in.
    if !root.join(".git").exists() {
        return None;
    }

    // The reflog changes on every commit and checkout, unlike `.git/HEAD`. In a repository without
    // one, Cargo reruns this script on every build, which is slower but never out of date.
    let reflog = root.join(git(&root, &["rev-parse", "--git-path", "logs/HEAD"])?);
    println!("cargo::rerun-if-changed={}", reflog.display());

    // A fixed length, because git's default grows with the repository and differs between clones.
    git(&root, &["rev-parse", "--short=12", "HEAD"])
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        // Git hooks set this, and it would override the directory given above.
        .env_remove("GIT_DIR")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_string())
}
