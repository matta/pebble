//! The paths and settings that a command runs with.

use crate::cli_error::{CliError, CliResult};
use crate::config::{
    Config, InvalidIssuePrefix, UnknownConfigKey, find_invalid_issue_prefix, find_project_root,
    find_unknown_config_keys, parse_config,
};
use crate::output::{one_line, warn};
use crate::task_io::{display_path_from, is_directory, is_missing};
use eyre::{Report, WrapErr, eyre};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Provenance of the configuration file path to load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConfigSource {
    /// Explicitly supplied via `--config` or `PEBBLE_CONFIG`. Must exist and be readable.
    Explicit(PathBuf),
    /// Default project config path (`.pebble/config.toml`). Missing file falls back to defaults.
    ProjectDefault(PathBuf),
}

impl ConfigSource {
    /// Returns the filesystem path of this configuration source.
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Explicit(path) | Self::ProjectDefault(path) => path,
        }
    }
}

/// Provenance of the resolved tasks directory path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TasksDirSource {
    /// Explicitly supplied via `--dir`. Must exist and be a directory.
    Flag(PathBuf),
    /// Resolved from `.pebble/config.toml` (or defaults) against the project root, if any.
    Config {
        /// Resolved path to the tasks directory.
        path: PathBuf,
        /// Nearest ancestor directory containing `.pebble/`, if one was found.
        project_root: Option<PathBuf>,
    },
}

impl TasksDirSource {
    /// Returns the resolved tasks directory path regardless of provenance.
    pub fn path(&self) -> &Path {
        match self {
            Self::Flag(path) | Self::Config { path, .. } => path,
        }
    }
}

/// Parsed config together with non-fatal diagnostics reported by `pebble check`.
pub(crate) struct LoadedConfig {
    /// Resolved project configuration.
    pub config: Config,
    /// Keys in the config file that were ignored.
    pub unknown_config_keys: Vec<UnknownConfigKey>,
    /// Invalid `issue-prefix` in the config file, if any.
    pub invalid_issue_prefix: Option<InvalidIssuePrefix>,
}

/// Loads the config file described by `source`, along with non-fatal diagnostics for `pebble check`.
///
/// An [`ConfigSource::Explicit`] file must exist and be readable. A missing
/// [`ConfigSource::ProjectDefault`] file falls back to [`Config::default`].
///
/// # Errors
///
/// Returns [`CliError::Runtime`] naming the file if it can't be read or isn't valid.
pub(crate) fn load_config(source: &ConfigSource) -> CliResult<LoadedConfig> {
    let path = source.path();
    let load_error = || format!("Can't load config file '{}'", one_line(path.display()));

    let toml_str = match fs::read_to_string(path) {
        Ok(toml_str) => toml_str,
        Err(e) => match source {
            ConfigSource::Explicit(_) => {
                return Err(CliError::runtime(Report::new(e).wrap_err(format!(
                    "{} (from --config or PEBBLE_CONFIG)",
                    load_error()
                ))));
            }
            // An empty config has the defaults.
            ConfigSource::ProjectDefault(_) if e.kind() == ErrorKind::NotFound => String::new(),
            ConfigSource::ProjectDefault(_) => {
                return Err(CliError::runtime(Report::new(e).wrap_err(load_error())));
            }
        },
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
    /// Resolved project configuration.
    pub config: Config,
    /// Keys in the config file that were ignored. Only `pebble check` reports them.
    pub unknown_config_keys: Vec<UnknownConfigKey>,
    /// Invalid `issue-prefix` in the config file, if any. Only `pebble check` reports it.
    pub invalid_issue_prefix: Option<InvalidIssuePrefix>,
    /// Resolved tasks directory together with whether it came from `--dir` or config.
    pub tasks_dir_source: TasksDirSource,
    /// Whether structured JSON output was requested.
    pub json: bool,
}

impl RunContext {
    /// Load configuration and resolve paths based on CLI overrides and the current directory.
    ///
    /// # Errors
    ///
    /// Returns [`CliError::Runtime`] if the configuration file cannot be read or parsed.
    pub fn load(
        current_dir: PathBuf,
        cli_dir_override: Option<PathBuf>,
        cli_config_override: Option<PathBuf>,
        json: bool,
    ) -> CliResult<Self> {
        let project_root = find_project_root(&current_dir);

        let config_source = match cli_config_override {
            Some(path) => ConfigSource::Explicit(path),
            None => ConfigSource::ProjectDefault(
                project_root
                    .as_ref()
                    .map(|r| r.join(".pebble").join("config.toml"))
                    .unwrap_or_else(|| PathBuf::from(".pebble/config.toml")),
            ),
        };
        let LoadedConfig {
            config,
            unknown_config_keys,
            invalid_issue_prefix,
        } = load_config(&config_source)?;

        let tasks_dir_source = if let Some(dir_override) = cli_dir_override {
            let path = if dir_override.is_absolute() {
                dir_override
            } else {
                current_dir.join(dir_override)
            };
            TasksDirSource::Flag(path)
        } else {
            let path = match &project_root {
                Some(root) => root.join(&config.tasks_dir),
                None => current_dir.join(&config.tasks_dir),
            };
            TasksDirSource::Config { path, project_root }
        };

        Ok(Self {
            current_dir,
            config,
            unknown_config_keys,
            invalid_issue_prefix,
            tasks_dir_source,
            json,
        })
    }

    /// Returns the resolved tasks directory path.
    pub fn tasks_dir(&self) -> &Path {
        self.tasks_dir_source.path()
    }

    /// Checks that there is a project or a valid tasks directory to work with.
    ///
    /// In a project, a configured tasks directory may be missing. See
    /// [`Self::warn_if_tasks_dir_is_missing`]. A directory supplied via `--dir` must exist and be
    /// a directory.
    ///
    /// # Errors
    ///
    /// Returns [`CliError::Runtime`] if `--dir` names a path that is missing, not a directory or
    /// can't be looked up, or if no project was found and the default tasks directory does not
    /// exist.
    pub fn ensure_project(&self) -> CliResult<()> {
        match &self.tasks_dir_source {
            TasksDirSource::Flag(path) => {
                if is_missing(path) {
                    return Err(CliError::runtime(eyre!(
                        "Tasks directory '{}' (from --dir) does not exist",
                        one_line(display_path_from(&self.current_dir, path))
                    )));
                }
                let is_dir = is_directory(path)
                    .wrap_err_with(|| {
                        format!(
                            "Can't access tasks path '{}' (from --dir)",
                            one_line(display_path_from(&self.current_dir, path))
                        )
                    })
                    .map_err(CliError::runtime)?;
                if !is_dir {
                    return Err(CliError::runtime(eyre!(
                        "Tasks path '{}' (from --dir) is not a directory",
                        one_line(display_path_from(&self.current_dir, path))
                    )));
                }
                Ok(())
            }
            TasksDirSource::Config { path, project_root } => {
                if is_missing(path) && project_root.is_none() {
                    return Err(CliError::runtime(eyre!(
                        "No pebble project found. Run 'pebble init' to create one, or use '--dir' to specify a tasks directory."
                    )));
                }
                Ok(())
            }
        }
    }

    /// Warns if the configured tasks directory is missing, since a wrong `tasks-dir` looks the
    /// same as one that git dropped for being empty.
    pub fn warn_if_tasks_dir_is_missing(&self) {
        if let TasksDirSource::Config { path, .. } = &self.tasks_dir_source
            && is_missing(path)
        {
            warn(format!(
                "tasks directory '{}' does not exist. {}",
                display_path_from(&self.current_dir, path),
                self.init_hint()
            ));
        }
    }

    /// Says how to create a missing tasks directory.
    ///
    /// In a subdirectory, plain `pebble init` would create another project there.
    pub(crate) fn init_hint(&self) -> String {
        let root = match &self.tasks_dir_source {
            TasksDirSource::Config {
                project_root: Some(root),
                ..
            } => root,
            _ => &self.current_dir,
        };
        match display_path_from(&self.current_dir, root).as_str() {
            "" => "Run 'pebble init' to create it.".to_string(),
            root => format!("Run 'pebble -C {root} init' to create it."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli_error::CliExit;
    use eyre::Result;
    use tempfile::tempdir;

    #[test]
    fn load_config_missing_project_default_returns_defaults() -> Result<()> {
        let temp = tempdir()?;
        let source = ConfigSource::ProjectDefault(temp.path().join(".pebble/config.toml"));
        let loaded = load_config(&source)?;
        assert_eq!(loaded.config, Config::default());
        Ok(())
    }

    #[test]
    fn load_config_missing_or_dir_explicit_returns_runtime_error() -> Result<()> {
        let temp = tempdir()?;

        let missing = ConfigSource::Explicit(temp.path().join("missing.toml"));
        let Err(err) = load_config(&missing) else {
            panic!("explicit missing config should fail");
        };
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert!(err.to_string().contains("--config or PEBBLE_CONFIG"));

        let dir = ConfigSource::Explicit(temp.path().to_path_buf());
        let Err(err) = load_config(&dir) else {
            panic!("explicit directory config should fail");
        };
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert!(err.to_string().contains("--config or PEBBLE_CONFIG"));
        Ok(())
    }

    #[test]
    fn ensure_project_validates_flag_source_existence_and_directory_type() -> Result<()> {
        let temp = tempdir()?;
        let root = temp.path().to_path_buf();
        let file = root.join("not-a-dir");
        fs::write(&file, "x")?;
        let dir = root.join("tasks");
        fs::create_dir(&dir)?;

        let make_ctx = |source: TasksDirSource| RunContext {
            current_dir: root.clone(),
            config: Config::default(),
            unknown_config_keys: Vec::new(),
            invalid_issue_prefix: None,
            tasks_dir_source: source,
            json: false,
        };

        let missing_ctx = make_ctx(TasksDirSource::Flag(root.join("missing")));
        let Err(err) = missing_ctx.ensure_project() else {
            panic!("missing --dir should fail");
        };
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert!(err.to_string().contains("does not exist"));

        let file_ctx = make_ctx(TasksDirSource::Flag(file));
        let Err(err) = file_ctx.ensure_project() else {
            panic!("non-directory --dir should fail");
        };
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert!(err.to_string().contains("is not a directory"));

        // Looking up a path with a NUL byte fails on every platform.
        let inaccessible_ctx = make_ctx(TasksDirSource::Flag(root.join("nul\0byte")));
        let Err(err) = inaccessible_ctx.ensure_project() else {
            panic!("--dir that can't be looked up should fail");
        };
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        let message = err.to_string();
        assert!(message.starts_with("Can't access tasks path"), "{message}");
        assert!(message.contains("(from --dir)"), "{message}");
        let CliError::Runtime(report) = err else {
            panic!("--dir that can't be looked up should be a runtime error");
        };
        assert_eq!(report.chain().count(), 2, "should keep the I/O cause");

        let ok_ctx = make_ctx(TasksDirSource::Flag(dir));
        assert!(ok_ctx.ensure_project().is_ok());

        let config_no_project = make_ctx(TasksDirSource::Config {
            path: root.join("docs/pebble"),
            project_root: None,
        });
        let Err(err) = config_no_project.ensure_project() else {
            panic!("missing project and tasks dir should fail");
        };
        assert_eq!(err.exit_code(), CliExit::RuntimeError);

        let config_with_project = make_ctx(TasksDirSource::Config {
            path: root.join("docs/pebble"),
            project_root: Some(root.clone()),
        });
        assert!(config_with_project.ensure_project().is_ok());
        Ok(())
    }
}
