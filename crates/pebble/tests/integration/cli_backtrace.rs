//! With `RUST_BACKTRACE`, an error names the pebble source line that it comes from.

use super::support::setup_test_env;
use anyhow::Result;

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
