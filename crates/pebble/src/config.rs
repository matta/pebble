use anyhow::{Result, anyhow};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::result;
use toml::de::DeTable;

/// Key for the issue prefix configuration.
pub const ISSUE_PREFIX_KEY: &str = "issue-prefix";
/// Key for the tasks directory configuration.
pub const TASKS_DIR_KEY: &str = "tasks-dir";
/// Key for the archive threshold days configuration.
pub const ARCHIVE_THRESHOLD_DAYS_KEY: &str = "archive-threshold-days";

/// All supported configuration keys.
pub const CONFIG_KEYS: &[&str] = &[ISSUE_PREFIX_KEY, TASKS_DIR_KEY, ARCHIVE_THRESHOLD_DAYS_KEY];

/// Configuration key supported by `pebble config get` and `.pebble/config.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub enum ConfigKey {
    /// Prefix prepended to generated task IDs.
    IssuePrefix,
    /// Path to the tasks directory, relative to the project root.
    TasksDir,
    /// Days a closed task waits before archiving.
    ArchiveThresholdDays,
}

impl ConfigKey {
    /// Returns the canonical kebab-case name of this configuration key.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IssuePrefix => ISSUE_PREFIX_KEY,
            Self::TasksDir => TASKS_DIR_KEY,
            Self::ArchiveThresholdDays => ARCHIVE_THRESHOLD_DAYS_KEY,
        }
    }
}

impl fmt::Display for ConfigKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The largest `archive-threshold-days`: 100 years, which other tools can subtract from today
/// without leaving the range of common date types.
pub const MAX_ARCHIVE_THRESHOLD_DAYS: i64 = 36_500;

/// Resolved project configuration loaded from `.pebble/config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Config {
    /// Prefix prepended to generated task IDs (e.g. `"issue"` produces `"issue-abc123"`).
    #[serde(default = "default_issue_prefix")]
    #[serde(rename = "issue-prefix")]
    pub issue_prefix: String,

    /// Path to the tasks directory, relative to the project root.
    #[serde(default = "default_tasks_dir")]
    #[serde(rename = "tasks-dir")]
    pub tasks_dir: PathBuf,

    /// Number of days a terminal task must be resolved before it is eligible for archiving.
    #[serde(default = "default_archive_threshold_days")]
    #[serde(rename = "archive-threshold-days")]
    pub archive_threshold_days: i64,
}

fn default_issue_prefix() -> String {
    "issue".to_string()
}

fn default_tasks_dir() -> PathBuf {
    PathBuf::from("docs/pebble/")
}

fn default_archive_threshold_days() -> i64 {
    30
}

impl Default for Config {
    fn default() -> Self {
        Self {
            issue_prefix: default_issue_prefix(),
            tasks_dir: default_tasks_dir(),
            archive_threshold_days: default_archive_threshold_days(),
        }
    }
}

impl Config {
    /// Returns the resolved value of `key` formatted as a string.
    pub fn get(&self, key: ConfigKey) -> String {
        match key {
            ConfigKey::IssuePrefix => self.issue_prefix.clone(),
            ConfigKey::TasksDir => self.tasks_dir.to_string_lossy().into_owned(),
            ConfigKey::ArchiveThresholdDays => self.archive_threshold_days.to_string(),
        }
    }
}

/// Resolves the project root by walking up from the given directory.
///
/// It searches until it finds a `.pebble` directory and returns `None` if it hits the filesystem root.
pub fn find_project_root(start_dir: &Path) -> Option<PathBuf> {
    for ancestor in start_dir.ancestors() {
        if ancestor.join(".pebble").is_dir() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

/// Error returned when a configured or `init`-supplied `tasks-dir` path is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TasksDirError {
    /// The path is absolute rather than relative to the project root.
    Absolute(PathBuf),
    /// The path contains parent directory components (`..`).
    ParentDir(PathBuf),
}

impl fmt::Display for TasksDirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absolute(path) => write!(
                f,
                "Configuration error: 'tasks-dir' must be a relative path to the project root. Found: {}",
                path.display()
            ),
            Self::ParentDir(path) => write!(
                f,
                "Configuration error: 'tasks-dir' must not contain parent directory components ('..'). Found: {}",
                path.display()
            ),
        }
    }
}

impl Error for TasksDirError {}

/// Validates that the tasks directory path is safe.
///
/// Ensures the path is relative and does not contain `..` components.
///
/// # Errors
///
/// Returns [`TasksDirError::Absolute`] if `path` is absolute, or [`TasksDirError::ParentDir`] if
/// `path` contains parent directory components (`..`).
///
/// # Examples
///
/// ```
/// # use std::path::Path;
/// # use pebble::config::{TasksDirError, validate_tasks_dir};
/// assert!(validate_tasks_dir(Path::new("docs/tasks")).is_ok());
/// assert!(matches!(
///     validate_tasks_dir(Path::new("/absolute/path")),
///     Err(TasksDirError::Absolute(_))
/// ));
/// assert!(matches!(
///     validate_tasks_dir(Path::new("docs/../tasks")),
///     Err(TasksDirError::ParentDir(_))
/// ));
/// ```
pub fn validate_tasks_dir(path: &Path) -> result::Result<(), TasksDirError> {
    if path.is_absolute() {
        return Err(TasksDirError::Absolute(path.to_path_buf()));
    }

    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(TasksDirError::ParentDir(path.to_path_buf()));
    }

    Ok(())
}

/// Converts `archive-threshold-days` to a duration.
///
/// # Errors
///
/// Returns an error if `days` is negative or more than [`MAX_ARCHIVE_THRESHOLD_DAYS`].
///
/// # Examples
///
/// ```
/// # use pebble::config::archive_threshold;
/// assert_eq!(archive_threshold(30).ok(), chrono::Duration::try_days(30));
/// assert!(archive_threshold(-1).is_err());
/// assert!(archive_threshold(36_501).is_err());
/// ```
pub fn archive_threshold(days: i64) -> Result<chrono::Duration> {
    chrono::Duration::try_days(days)
        .filter(|_| (0..=MAX_ARCHIVE_THRESHOLD_DAYS).contains(&days))
        .ok_or_else(|| {
            anyhow!(
                "Configuration error: '{ARCHIVE_THRESHOLD_DAYS_KEY}' must be between 0 and {MAX_ARCHIVE_THRESHOLD_DAYS}. Found: {days}"
            )
        })
}

/// Returns whether `prefix` starts with an ASCII letter or digit and contains only ASCII letters,
/// digits, and `-`.
///
/// # Examples
///
/// ```
/// # use pebble::config::is_valid_issue_prefix;
/// assert!(is_valid_issue_prefix("issue"));
/// assert!(is_valid_issue_prefix("PROJ"));
/// assert!(is_valid_issue_prefix("my-proj-2"));
/// assert!(!is_valid_issue_prefix(""));
/// assert!(!is_valid_issue_prefix("-proj"));
/// assert!(!is_valid_issue_prefix("my_proj"));
/// assert!(!is_valid_issue_prefix("a b"));
/// ```
pub fn is_valid_issue_prefix(prefix: &str) -> bool {
    let mut bytes = prefix.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_alphanumeric() && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Error returned when an `issue-prefix` value is not allowed for generated task IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuePrefixError {
    /// The rejected prefix value.
    pub prefix: String,
}

impl fmt::Display for IssuePrefixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Configuration error: 'issue-prefix' must start with an ASCII letter or digit and contain only ASCII letters, digits, and '-'. Found: '{}'",
            self.prefix
        )
    }
}

impl Error for IssuePrefixError {}

/// Validates that `prefix` is safe for generated task IDs.
///
/// # Errors
///
/// Returns [`IssuePrefixError`] if `prefix` is empty, does not start with an ASCII letter or
/// digit, or contains characters other than ASCII letters, digits, and `-`.
///
/// # Examples
///
/// ```
/// # use pebble::config::{IssuePrefixError, validate_issue_prefix};
/// assert!(validate_issue_prefix("PROJ").is_ok());
/// assert!(validate_issue_prefix("my-proj").is_ok());
/// assert_eq!(
///     validate_issue_prefix("my_proj"),
///     Err(IssuePrefixError {
///         prefix: "my_proj".to_string(),
///     })
/// );
/// assert!(validate_issue_prefix("").is_err());
/// ```
pub fn validate_issue_prefix(prefix: &str) -> result::Result<(), IssuePrefixError> {
    if is_valid_issue_prefix(prefix) {
        return Ok(());
    }
    Err(IssuePrefixError {
        prefix: prefix.to_string(),
    })
}

/// An `issue-prefix` value in a config file that isn't allowed for generated IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidIssuePrefix {
    /// The config file that holds the invalid `issue-prefix`.
    pub file: PathBuf,
    /// The 1-based line of the `issue-prefix` key.
    pub line: usize,
    /// The configured value.
    pub value: String,
}

fn line_of_offset(text: &str, byte_offset: usize) -> usize {
    1 + text
        .bytes()
        .take(byte_offset)
        .filter(|byte| *byte == b'\n')
        .count()
}

/// A key in a config file that this version of pebble doesn't know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownConfigKey {
    /// The config file that holds the key.
    pub file: PathBuf,
    /// The 1-based line of the key.
    pub line: usize,
    /// The key, such as a misspelled `task-dir`.
    pub key: String,
}

/// Returns the keys in `toml_str`, the content of `file`, that aren't in [`CONFIG_KEYS`].
///
/// [`parse_config`] ignores these keys, so that an older pebble can use a newer config file.
///
/// # Errors
///
/// Returns an error if the TOML string cannot be parsed.
pub fn find_unknown_config_keys(file: &Path, toml_str: &str) -> Result<Vec<UnknownConfigKey>> {
    let table = DeTable::parse(toml_str)?;
    let mut unknown: Vec<UnknownConfigKey> = table
        .get_ref()
        .keys()
        .filter(|key| !CONFIG_KEYS.contains(&key.get_ref().as_ref()))
        .map(|key| UnknownConfigKey {
            file: file.to_path_buf(),
            line: line_of_offset(toml_str, key.span().start),
            key: key.get_ref().to_string(),
        })
        .collect();
    unknown.sort_by_key(|unknown| unknown.line);
    Ok(unknown)
}

/// Returns the invalid `issue-prefix` entry in `toml_str`, if `config.issue_prefix` is invalid.
///
/// [`parse_config`] accepts any string for `issue-prefix` so that read commands still work;
/// `pebble check` uses this function to report invalid values with their config file line.
///
/// # Errors
///
/// Returns an error if the TOML string cannot be parsed.
pub fn find_invalid_issue_prefix(
    file: &Path,
    toml_str: &str,
    config: &Config,
) -> Result<Option<InvalidIssuePrefix>> {
    if is_valid_issue_prefix(&config.issue_prefix) {
        return Ok(None);
    }
    let table = DeTable::parse(toml_str)?;
    let line = table
        .get_ref()
        .keys()
        .find(|key| key.get_ref().as_ref() == ISSUE_PREFIX_KEY)
        .map_or(1, |key| line_of_offset(toml_str, key.span().start));
    Ok(Some(InvalidIssuePrefix {
        file: file.to_path_buf(),
        line,
        value: config.issue_prefix.clone(),
    }))
}

/// Parses configuration from a TOML string, validating path constraints.
///
/// Ensures that `tasks-dir` is a relative path and does not contain parent directory
/// components (`..`) to prevent path traversal issues. Unknown keys are ignored; see
/// [`find_unknown_config_keys`].
///
/// # Errors
///
/// Returns an error if:
/// * The TOML string cannot be parsed.
/// * `tasks-dir` is an absolute path.
/// * `tasks-dir` contains `..` components.
/// * `archive-threshold-days` is out of range; see [`archive_threshold`].
///
/// # Examples
///
/// ```
/// # use pebble::config::parse_config;
/// # use std::path::PathBuf;
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let toml = r#"
/// issue-prefix = "ticket"
/// tasks-dir = "docs/tasks/"
/// "#;
///
/// let config = parse_config(toml)?;
/// assert_eq!(config.issue_prefix, "ticket");
/// assert_eq!(config.tasks_dir, PathBuf::from("docs/tasks/"));
/// # Ok(())
/// # }
/// ```
pub fn parse_config(toml_str: &str) -> Result<Config> {
    let config: Config = if toml_str.trim().is_empty() {
        Config::default()
    } else {
        toml::from_str(toml_str)?
    };

    validate_tasks_dir(&config.tasks_dir)?;
    archive_threshold(config.archive_threshold_days)?;

    Ok(config)
}

#[cfg(test)]
mod tests;
