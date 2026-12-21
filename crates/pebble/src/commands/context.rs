//! The paths and settings that a command runs with.

use crate::cli_error::{CliError, CliResult};
use crate::config::{
    Config, InvalidIssuePrefix, UnknownConfigKey, find_invalid_issue_prefix, find_project_root,
    find_unknown_config_keys, parse_config,
};
use crate::output::{one_line, warn};
use crate::task_io::{display_path_from, is_missing};
use eyre::{Report, WrapErr, eyre};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Parsed config together with non-fatal diagnostics reported by `pebble check`.
pub(crate) struct LoadedConfig {
    /// Resolved project configuration.
    pub config: Config,
    /// Keys in the config file that were ignored.
    pub unknown_config_keys: Vec<UnknownConfigKey>,
    /// Invalid `issue-prefix` in the config file, if any.
    pub invalid_issue_prefix: Option<InvalidIssuePrefix>,
}

/// Loads the config file at `path`, along with non-fatal diagnostics for `pebble check`.
///
/// `is_explicit` is for a file from `--config` or `PEBBLE_CONFIG`. Any other may be missing, and
/// then the defaults apply.
///
/// # Errors
///
/// Returns an error that names the file if it can't be read or isn't valid. For an explicit file
/// that can't be read, it is [`CliError::Usage`].
pub(crate) fn load_config(path: &Path, is_explicit: bool) -> CliResult<LoadedConfig> {
    let load_error = || format!("Can't load config file '{}'", path.display());

    let toml_str = match fs::read_to_string(path) {
        Ok(toml_str) => toml_str,
        Err(e) if is_explicit => {
            return Err(CliError::usage(format!(
                "{} (from --config or PEBBLE_CONFIG): {e}",
                load_error()
            )));
        }
        // An empty config has the defaults.
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(CliError::runtime(Report::new(e).wrap_err(load_error()))),
    };
    let config = parse_config(&toml_str)
        .wrap_err_with(load_error)
        .map_err(CliError::runtime)?;
    let unknown_config_keys =
        find_unknown_config_keys(path, &toml_str).map_err(CliError::runtime)?;
    let invalid_issue_prefix =
        find_invalid_issue_prefix(path, &toml_str, &config).map_err(CliError::runtime)?;
    Ok(LoadedConfig {
        config,
        unknown_config_keys,
        invalid_issue_prefix,
    })
}

/// Resolved runtime configuration and paths for command execution.
pub struct RunContext {
    /// The directory that pebble runs in, after `-C`. Output paths are relative to this.
    pub current_dir: PathBuf,
    pub project_root: Option<PathBuf>,
    pub config: Config,
    /// Keys in the config file that were ignored. Only `pebble check` reports them.
    pub unknown_config_keys: Vec<UnknownConfigKey>,
    /// Invalid `issue-prefix` in the config file, if any. Only `pebble check` reports it.
    pub invalid_issue_prefix: Option<InvalidIssuePrefix>,
    pub tasks_dir: PathBuf,
    /// Whether `tasks_dir` comes from `--dir`, not from the config.
    pub is_tasks_dir_from_flag: bool,
    pub json: bool,
}

impl RunContext {
    /// Load configuration and resolve paths based on CLI overrides and the current directory.
    pub fn load(
        current_dir: PathBuf,
        cli_dir_override: Option<PathBuf>,
        cli_config_override: Option<PathBuf>,
        json: bool,
    ) -> CliResult<Self> {
        let project_root = find_project_root(&current_dir);

        let is_explicit = cli_config_override.is_some();
        let config_path = cli_config_override.unwrap_or_else(|| {
            project_root
                .as_ref()
                .map(|r| r.join(".pebble").join("config.toml"))
                .unwrap_or_else(|| PathBuf::from(".pebble/config.toml"))
        });
        let LoadedConfig {
            config,
            unknown_config_keys,
            invalid_issue_prefix,
        } = load_config(&config_path, is_explicit)?;

        // Resolve tasks_dir
        let is_tasks_dir_from_flag = cli_dir_override.is_some();
        let tasks_dir = if let Some(dir_override) = cli_dir_override {
            if dir_override.is_absolute() {
                dir_override
            } else {
                current_dir.join(dir_override)
            }
        } else if let Some(root) = &project_root {
            root.join(&config.tasks_dir)
        } else {
            current_dir.join(&config.tasks_dir)
        };

        Ok(Self {
            current_dir,
            project_root,
            config,
            unknown_config_keys,
            invalid_issue_prefix,
            tasks_dir,
            is_tasks_dir_from_flag,
            json,
        })
    }

    /// Checks that there is a project or a tasks directory to work with.
    ///
    /// In a project, the tasks directory may be missing. See [`Self::warn_if_tasks_dir_is_missing`].
    ///
    /// # Errors
    ///
    /// Returns [`CliError::Runtime`] if there is neither, and [`CliError::Usage`] if `--dir` names
    /// a missing path.
    pub fn ensure_project(&self) -> CliResult<()> {
        if !is_missing(&self.tasks_dir) {
            return Ok(());
        }
        if self.is_tasks_dir_from_flag {
            return Err(CliError::usage(format!(
                "Tasks directory '{}' (from --dir) does not exist",
                one_line(display_path_from(&self.current_dir, &self.tasks_dir))
            )));
        }
        if self.project_root.is_none() {
            return Err(CliError::runtime(eyre!(
                "No pebble project found. Run 'pebble init' to create one, or use '--dir' to specify a tasks directory."
            )));
        }
        Ok(())
    }

    /// Warns if the tasks directory is missing, since a wrong `tasks-dir` looks the same as one
    /// that git dropped for being empty.
    pub fn warn_if_tasks_dir_is_missing(&self) {
        if is_missing(&self.tasks_dir) {
            warn(format!(
                "tasks directory '{}' does not exist. {}",
                display_path_from(&self.current_dir, &self.tasks_dir),
                self.init_hint()
            ));
        }
    }

    /// Says how to create a missing tasks directory.
    ///
    /// In a subdirectory, plain `pebble init` would create another project there.
    pub(crate) fn init_hint(&self) -> String {
        let root = self.project_root.as_ref().unwrap_or(&self.current_dir);
        match display_path_from(&self.current_dir, root).as_str() {
            "" => "Run 'pebble init' to create it.".to_string(),
            root => format!("Run 'pebble -C {root} init' to create it."),
        }
    }
}
