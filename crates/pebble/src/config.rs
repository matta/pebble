use eyre::{Result, eyre};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use toml::de::DeTable;

/// Key for the issue prefix configuration.
pub const ISSUE_PREFIX_KEY: &str = "issue-prefix";
/// Key for the tasks directory configuration.
pub const TASKS_DIR_KEY: &str = "tasks-dir";
/// Key for the archive threshold days configuration.
pub const ARCHIVE_THRESHOLD_DAYS_KEY: &str = "archive-threshold-days";

/// All supported configuration keys.
pub const CONFIG_KEYS: &[&str] = &[ISSUE_PREFIX_KEY, TASKS_DIR_KEY, ARCHIVE_THRESHOLD_DAYS_KEY];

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

/// Validates that the tasks directory path is safe.
///
/// Ensures the path is relative and does not contain `..` components.
///
/// # Errors
///
/// Returns an error if:
/// * `path` is absolute.
/// * `path` contains parent directory components (`..`).
///
/// # Examples
///
/// ```
/// # use std::path::Path;
/// # use pebble::config::validate_tasks_dir;
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// assert!(validate_tasks_dir(Path::new("docs/tasks")).is_ok());
/// assert!(validate_tasks_dir(Path::new("/absolute/path")).is_err());
/// assert!(validate_tasks_dir(Path::new("docs/../tasks")).is_err());
/// # Ok(())
/// # }
/// ```
pub fn validate_tasks_dir(path: &Path) -> Result<()> {
    if path.is_absolute() {
        return Err(eyre!(
            "Configuration error: 'tasks-dir' must be a relative path to the project root. Found: {}",
            path.display()
        ));
    }

    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(eyre!(
            "Configuration error: 'tasks-dir' must not contain parent directory components ('..'). Found: {}",
            path.display()
        ));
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
            eyre!(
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

/// Validates that `prefix` is safe for generated task IDs.
///
/// # Errors
///
/// Returns an error if `prefix` is empty, does not start with an ASCII letter or digit, or
/// contains characters other than ASCII letters, digits, and `-`.
///
/// # Examples
///
/// ```
/// # use pebble::config::validate_issue_prefix;
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// assert!(validate_issue_prefix("PROJ").is_ok());
/// assert!(validate_issue_prefix("my-proj").is_ok());
/// assert!(validate_issue_prefix("my_proj").is_err());
/// assert!(validate_issue_prefix("").is_err());
/// # Ok(())
/// # }
/// ```
pub fn validate_issue_prefix(prefix: &str) -> Result<()> {
    if is_valid_issue_prefix(prefix) {
        return Ok(());
    }
    Err(eyre!(
        "Configuration error: 'issue-prefix' must start with an ASCII letter or digit and contain only ASCII letters, digits, and '-'. Found: '{prefix}'"
    ))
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
#[expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_parse_default_config() {
        let toml = "";
        let config = parse_config(toml).expect("Valid config");
        assert_eq!(config.issue_prefix, "issue");
        assert_eq!(config.tasks_dir, PathBuf::from("docs/pebble/"));
    }

    #[test]
    fn test_parse_custom_config() {
        let toml = r#"
        issue-prefix = "TKT"
        tasks-dir = "my-tasks/"
        "#;
        let config = parse_config(toml).expect("Valid config");
        assert_eq!(config.issue_prefix, "TKT");
        assert_eq!(config.tasks_dir, PathBuf::from("my-tasks/"));
    }

    #[test]
    fn test_find_unknown_config_keys() {
        let cases: [(&str, &[(usize, &str)]); 4] = [
            ("", &[]),
            (
                "issue-prefix = \"a\"\ntasks-dir = \"b\"\narchive-threshold-days = 1\n",
                &[],
            ),
            (
                "# c\nzed = 1\ntasks-dir = \"b\"\nbad = 2\n",
                &[(2, "zed"), (4, "bad")],
            ),
            ("\n[table]\ntasks-dir = \"b\"\n", &[(2, "table")]),
        ];

        for (toml, expected) in cases {
            let file = Path::new("config.toml");
            let found = find_unknown_config_keys(file, toml).expect("Valid TOML");
            let found: Vec<(usize, &str)> = found
                .iter()
                .map(|unknown| (unknown.line, unknown.key.as_str()))
                .collect();
            assert_eq!(found, expected, "{toml}");
            parse_config(toml).expect("Unknown keys are ignored");
        }
    }

    #[test]
    fn test_parse_config_rejects_absolute_tasks_dir() {
        let toml = r#"
        tasks-dir = "/absolute/path/to/tasks"
        "#;
        let err = parse_config(toml).expect_err("Should reject absolute tasks path");
        assert!(
            err.to_string().contains("must be a relative path"),
            "Error was: {}",
            err
        );
    }

    #[test]
    fn test_parse_config_rejects_parent_dir_components() {
        let cases = [
            r#"tasks-dir = "../parent/dir""#,
            r#"tasks-dir = "nested/../parent""#,
        ];

        for toml in cases {
            let err = parse_config(toml).expect_err("Should reject parent directory components");
            assert!(
                err.to_string()
                    .contains("must not contain parent directory components"),
                "Failed to reject invalid config: {}. Error was: {}",
                toml,
                err
            );
        }
    }

    #[test]
    fn test_parse_config_archive_threshold_days_range() {
        for days in [0, 1, 30, 36_500] {
            let toml = format!("archive-threshold-days = {days}");
            let config = parse_config(&toml).expect("Should accept a value in range");
            assert_eq!(config.archive_threshold_days, days);
        }

        for days in [-1, -9_999_999_999_999_999, 36_501, i64::MAX, i64::MIN] {
            let toml = format!("archive-threshold-days = {days}");
            let err = parse_config(&toml).expect_err("Should reject a value out of range");
            assert_eq!(
                err.to_string(),
                format!(
                    "Configuration error: 'archive-threshold-days' must be between 0 and 36500. Found: {days}"
                )
            );
        }
    }

    #[test]
    fn test_find_project_root() {
        let temp = tempfile::tempdir().expect("Failed to create temp dir");
        let root = temp.path();

        let pebble_dir = root.join(".pebble");
        fs::create_dir(&pebble_dir).expect("Failed to create .pebble dir");

        let deeply_nested = root.join("some").join("deep").join("path");
        fs::create_dir_all(&deeply_nested).expect("Failed to create deeply nested path");

        // Should find the root when starting from the nested directory
        let found = find_project_root(&deeply_nested).expect("Should find root");
        assert_eq!(found, root);

        // Should find the root when starting from the root itself
        let found2 = find_project_root(root).expect("Should find root");
        assert_eq!(found2, root);

        // Should return None when there is no .pebble dir
        let empty_temp = tempfile::tempdir().expect("Failed to create second temp dir");
        assert_eq!(find_project_root(empty_temp.path()), None);
    }

    #[test]
    fn test_is_valid_issue_prefix() {
        for valid in ["issue", "PROJ", "pebl", "a", "0", "my-proj-2", "A-1"] {
            assert!(
                is_valid_issue_prefix(valid),
                "expected valid prefix: {valid:?}"
            );
        }

        for invalid in [
            "",
            " ",
            "-",
            "-proj",
            "_proj",
            "a_b",
            "a b",
            "a/../b",
            "pebl\u{009b}",
            "pebl\u{0430}",
            "a\nb",
        ] {
            assert!(
                !is_valid_issue_prefix(invalid),
                "expected invalid prefix: {invalid:?}"
            );
            assert!(
                validate_issue_prefix(invalid).is_err(),
                "validate_issue_prefix should reject {invalid:?}"
            );
        }
    }

    #[test]
    fn test_find_invalid_issue_prefix() {
        let file = Path::new("config.toml");

        let valid_toml = "tasks-dir = \"tasks\"\nissue-prefix = \"PROJ\"\n";
        let valid_config = parse_config(valid_toml).expect("Valid config");
        assert_eq!(
            find_invalid_issue_prefix(file, valid_toml, &valid_config).expect("Valid TOML"),
            None
        );

        let invalid_toml = "# comment\ntasks-dir = \"tasks\"\nissue-prefix = \"a_b\"\n";
        let invalid_config = parse_config(invalid_toml).expect("Valid config");
        assert_eq!(
            find_invalid_issue_prefix(file, invalid_toml, &invalid_config).expect("Valid TOML"),
            Some(InvalidIssuePrefix {
                file: file.to_path_buf(),
                line: 3,
                value: "a_b".to_string(),
            })
        );
    }
}
