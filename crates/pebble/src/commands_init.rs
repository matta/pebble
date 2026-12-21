//! The `pebble init` command.

use crate::cli_error::{CliError, CliResult};
use crate::commands::{ConfigSource, load_config};
use crate::commands_add::new_task;
use crate::commands_guide::KEY_RULES;
use crate::config::{Config, validate_issue_prefix, validate_tasks_dir};
use crate::graph::loader::format_load_failure;
use crate::graph::scan_tasks_dir;
use crate::models::TaskStatus;
use crate::output::{one_line, stderr, stdout, warn};
use crate::task_io::{display_path_from, is_missing};
use crate::task_write::{TaskEdit, apply};
use eyre::{Report, Result, WrapErr};
use serde::Serialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Git drops empty directories, so `init` leaves a task in the tasks directory.
const FIRST_TASK_TITLE: &str = "Initialize pebble";
const FIRST_TASK_BODY: &str = "Every task is a Markdown file like this one. \
    Run `pebble guide` to learn how to work with them.";

/// Options of `pebble init`.
pub struct RunInitInput {
    /// Value of `--issue-prefix`.
    pub issue_prefix: Option<String>,
    /// Value of `--dir`, relative to the project root.
    pub dir: Option<PathBuf>,
    /// Config file from `--config` or `PEBBLE_CONFIG`, to use instead of `.pebble/config.toml`.
    pub config_file: Option<PathBuf>,
}

/// Creates what a project in `current_dir` is missing, and leaves alone what is there.
///
/// # Errors
///
/// Returns an error if the options or the config file are invalid, if the tasks directory can't be
/// read, or if a file can't be written. Nothing has been written in the first two cases.
pub fn run_init(current_dir: &Path, input: RunInitInput, json: bool) -> CliResult<()> {
    let pebble_dir = current_dir.join(".pebble");
    let default_config_path = pebble_dir.join("config.toml");
    let is_new_project = is_missing(&pebble_dir);
    let is_new_config = input.config_file.is_none() && is_missing(&default_config_path);

    let config = if is_new_config {
        new_config(input.issue_prefix, input.dir)?
    } else {
        existing_config(current_dir, input, &default_config_path)?
    };

    let config_content = is_new_config
        .then(|| config_toml(&config))
        .transpose()
        .map_err(CliError::runtime)?;

    let tasks_dir = current_dir.join(&config.tasks_dir);
    let scan = scan_tasks_dir(&tasks_dir).map_err(CliError::runtime)?;
    let has_tasks = scan.detected > 0;
    if !has_tasks && !scan.errors.is_empty() {
        return Err(CliError::runtime(format_load_failure(&scan)));
    }
    if !has_tasks {
        validate_issue_prefix(&config.issue_prefix)
            .map_err(Report::new)
            .map_err(CliError::runtime)?;
    }

    let mut created = Vec::new();
    fs::create_dir_all(&pebble_dir)
        .wrap_err_with(|| format!("Cannot create {}", pebble_dir.display()))
        .map_err(CliError::runtime)?;
    if let Some(content) = config_content {
        create_file(&default_config_path, &content).map_err(CliError::runtime)?;
        created.push(default_config_path);
    }
    let agents_path = pebble_dir.join("AGENTS.md");
    if is_missing(&agents_path) {
        create_file(&agents_path, &agents_md(&config)).map_err(CliError::runtime)?;
        created.push(agents_path);
    }
    if !has_tasks {
        let mut node = new_task(&tasks_dir, &config, 0, FIRST_TASK_TITLE, TaskStatus::done());
        node.set_body(FIRST_TASK_BODY);
        let written = apply(vec![TaskEdit::Create { node }]).map_err(CliError::runtime)?;
        created.extend(written.into_iter().map(|node| node.path));
    }

    let created: Vec<String> = created
        .iter()
        .map(|path| display_path_from(current_dir, path))
        .collect();
    if json {
        stdout().write_json(&serde_json::json!({
            "status": "success",
            "project_root": path_to_lossy_json_string(current_dir),
            "tasks_dir": path_to_lossy_json_string(&config.tasks_dir),
            "issue_prefix": config.issue_prefix,
            "created": created,
        }))?;
        return Ok(());
    }
    let outcome = if is_new_project {
        "Initialized pebble project"
    } else {
        "Pebble project already exists"
    };
    let mut out = stderr();
    writeln!(out, "{outcome} in {}", one_line(current_dir.display()));
    for path in created {
        writeln!(out, "Created {}", one_line(path));
    }
    Ok(())
}

/// Returns the settings for a project that has no config file yet.
fn new_config(issue_prefix: Option<String>, dir: Option<PathBuf>) -> CliResult<Config> {
    let defaults = Config::default();
    let config = Config {
        issue_prefix: issue_prefix.unwrap_or(defaults.issue_prefix),
        tasks_dir: dir.unwrap_or(defaults.tasks_dir),
        ..defaults
    };
    validate_issue_prefix(&config.issue_prefix).map_err(|err| CliError::usage(err.to_string()))?;
    validate_tasks_dir(&config.tasks_dir).map_err(|err| CliError::usage(err.to_string()))?;
    if config.tasks_dir.to_str().is_none() {
        return Err(CliError::usage(format!(
            "Configuration error: 'tasks-dir' must be valid UTF-8. Found: {}",
            config.tasks_dir.display()
        )));
    }
    Ok(config)
}

/// Loads the settings of a project that has a config file, and warns about options that it overrules.
fn existing_config(
    current_dir: &Path,
    input: RunInitInput,
    default_path: &Path,
) -> CliResult<Config> {
    let source = match input.config_file {
        Some(path) => ConfigSource::Explicit(path),
        None => ConfigSource::ProjectDefault(default_path.to_path_buf()),
    };
    let loaded = load_config(&source)?;
    let config = loaded.config;

    let ignored: Vec<&str> = [
        input.issue_prefix.map(|_| "--issue-prefix"),
        input.dir.map(|_| "--dir"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !ignored.is_empty() {
        warn(format!(
            "ignored {}, because {} already exists",
            ignored.join(" and "),
            display_path_from(current_dir, &current_dir.join(source.path()))
        ));
    }
    Ok(config)
}

#[derive(Serialize)]
struct InitialConfig<'a> {
    #[serde(rename = "issue-prefix")]
    issue_prefix: &'a str,
    #[serde(rename = "tasks-dir")]
    tasks_dir: &'a Path,
}

fn config_toml(config: &Config) -> Result<String> {
    let initial = InitialConfig {
        issue_prefix: &config.issue_prefix,
        tasks_dir: &config.tasks_dir,
    };
    toml::to_string(&initial).wrap_err("Cannot serialize config.toml")
}

/// Returns the text of `.pebble/AGENTS.md`.
fn agents_md(config: &Config) -> String {
    let tasks_dir = config.tasks_dir.display().to_string();
    let base = match tasks_dir.trim_end_matches('/') {
        "" => String::new(),
        base => format!("{base}/"),
    };
    format!(
        "# Pebble Task Tracker

This project uses `pebble` for task tracking.
Tasks are stored as Markdown files under `{tasks_dir}`:
- Active tasks (safe to grep directly): `{base}active/`
- Archived tasks: `{base}archive/`

{KEY_RULES}"
    )
}

/// Writes a new file. Fails if there is one at `path`.
fn create_file(path: &Path, content: &str) -> Result<()> {
    File::create_new(path)
        .and_then(|mut file| file.write_all(content.as_bytes()))
        .wrap_err_with(|| format!("Cannot create {}", path.display()))
}

fn path_to_lossy_json_string(path: &Path) -> String {
    path.as_os_str().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::config_toml;
    use crate::config::Config;
    use eyre::Result;
    #[cfg(unix)]
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    #[cfg(unix)]
    #[test]
    fn path_to_json_string_lossy_replaces_invalid_utf8() {
        use std::os::unix::ffi::OsStringExt;

        let path = PathBuf::from(OsString::from_vec(vec![b'd', b'i', b'r', b'-', 0xFF]));
        assert_eq!(
            super::path_to_lossy_json_string(path.as_path()),
            "dir-\u{FFFD}"
        );
    }

    #[test]
    fn path_to_json_string_lossy_preserves_utf8() {
        let path = Path::new("docs/pebble");
        assert_eq!(super::path_to_lossy_json_string(path), "docs/pebble");
    }

    #[test]
    fn config_toml_writes_expected_keys_for_defaults() -> Result<()> {
        let rendered = config_toml(&Config::default())?;
        assert_eq!(
            rendered,
            "issue-prefix = \"issue\"\ntasks-dir = \"docs/pebble/\"\n"
        );
        Ok(())
    }

    #[test]
    fn config_toml_escapes_special_characters() -> Result<()> {
        let config = Config {
            issue_prefix: "a\"b\\c\nd\r\t\u{001b}".to_string(),
            tasks_dir: PathBuf::from("ta\"sk\\s\ndir"),
            ..Config::default()
        };

        let rendered = config_toml(&config)?;
        let parsed: toml::Table = toml::from_str(&rendered)?;
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed.get("issue-prefix").and_then(toml::Value::as_str),
            Some(config.issue_prefix.as_str())
        );
        assert_eq!(
            parsed.get("tasks-dir").and_then(toml::Value::as_str),
            config.tasks_dir.to_str()
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn config_toml_rejects_non_utf8_tasks_dir() {
        use std::os::unix::ffi::OsStringExt;

        let config = Config {
            tasks_dir: PathBuf::from(OsString::from_vec(vec![b't', b'a', b's', b'k', 0xFF])),
            ..Config::default()
        };

        assert!(config_toml(&config).is_err());
    }
}
