//! Typed errors and exit codes at the CLI and command boundary.

use crate::output::StdoutError;
use crate::render::ArchivedTask;
use clap::error::ErrorKind as ClapErrorKind;
use eyre::Report;
use std::error::Error;
use std::fmt::{self, Display};
use std::process::ExitCode;
use std::result;

/// Result alias for CLI and command-layer operations.
pub type CliResult<T = ()> = result::Result<T, CliError>;

/// Process exit codes for the Pebble CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliExit {
    /// Command succeeded (exit code `0`).
    Success,
    /// Command failed due to a runtime, domain, or output error (exit code `1`).
    RuntimeError,
    /// Command failed due to invalid CLI arguments or usage (exit code `2`).
    UsageError,
}

impl CliExit {
    /// Returns the numeric exit code for this outcome.
    pub const fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::RuntimeError => 1,
            Self::UsageError => 2,
        }
    }
}

impl From<CliExit> for ExitCode {
    fn from(exit: CliExit) -> Self {
        Self::from(exit.code())
    }
}

/// Typed error returned by CLI parsing and command handlers.
///
/// Intentionally does not implement `From<eyre::Report>` so command handlers classify runtime
/// errors explicitly instead of silently defaulting to exit `1`.
#[derive(Debug)]
pub enum CliError {
    /// Argument parsing, `--help`, or `--version` output from `clap`.
    Clap(clap::Error),
    /// Invalid user invocation or flag value (exit `2`).
    Usage(String),
    /// A requested task ID was not found (exit `1`, plain message).
    NotFound(String),
    /// Writing or flushing standard output failed (exit `1`; silent on broken pipe).
    Stdout(StdoutError),
    /// Unexpected runtime, I/O, config parse, or domain failure (exit `1`).
    Runtime(Report),
    /// `pebble archive` stopped at a task that it couldn't move (exit `1`).
    ///
    /// The top-level runner renders `archived` before reporting `cause`.
    PartialArchive {
        /// Tasks moved into `archive/` before the failure, if any.
        archived: Vec<ArchivedTask>,
        /// The move failure that stopped archiving.
        cause: Report,
    },
}

impl CliError {
    /// Constructs a usage error (exit code `2`).
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    /// Constructs a not-found error (exit code `1`, plain message).
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    /// Constructs a runtime error (exit code `1`).
    ///
    /// Takes only a [`Report`], so that a [`CliError`] or [`StdoutError`] can't be reclassified by
    /// mistake. Turn other errors into one where they occur, to record that source line for
    /// `RUST_BACKTRACE`: with `wrap_err` to say what failed, or with `eyre!(err)` if the error
    /// already says it.
    pub fn runtime(report: Report) -> Self {
        Self::Runtime(report)
    }

    /// Constructs a partial-archive error (exit code `1`) carrying the tasks moved before `cause`.
    pub fn partial_archive(archived: Vec<ArchivedTask>, cause: Report) -> Self {
        Self::PartialArchive { archived, cause }
    }

    /// Returns the [`CliExit`] corresponding to this error.
    pub fn exit_code(&self) -> CliExit {
        match self {
            Self::Clap(err)
                if matches!(
                    err.kind(),
                    ClapErrorKind::DisplayHelp | ClapErrorKind::DisplayVersion
                ) =>
            {
                CliExit::Success
            }
            Self::Clap(_) | Self::Usage(_) => CliExit::UsageError,
            Self::NotFound(_)
            | Self::Stdout(_)
            | Self::Runtime(_)
            | Self::PartialArchive { .. } => CliExit::RuntimeError,
        }
    }

    /// Formats a non-`clap` error for stderr, or returns `None` when it should be silent.
    pub fn format_message(&self, include_backtrace: bool) -> Option<ErrorMessage> {
        match self {
            Self::Clap(_) => None,
            Self::Usage(message) => Some(ErrorMessage::Plain(format!(
                "Usage error: {}",
                indent_after_first(message, "  ")
            ))),
            Self::NotFound(message) => Some(ErrorMessage::Plain(indent_after_first(message, "  "))),
            Self::Stdout(err) => {
                if err.is_broken_pipe() {
                    None
                } else {
                    Some(ErrorMessage::Plain(indent_after_first(err, "  ")))
                }
            }
            Self::Runtime(report) | Self::PartialArchive { cause: report, .. } => {
                if include_backtrace {
                    Some(ErrorMessage::Runtime {
                        headline: indent_after_first(format!("{report:?}"), "  "),
                        causes: Vec::new(),
                    })
                } else {
                    Some(ErrorMessage::Runtime {
                        headline: indent_after_first(report, "  "),
                        causes: report
                            .chain()
                            .skip(1)
                            .map(|cause| indent_after_first(cause, "    "))
                            .collect(),
                    })
                }
            }
        }
    }
}

impl Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clap(err) => Display::fmt(err, f),
            Self::Usage(msg) | Self::NotFound(msg) => f.write_str(msg),
            Self::Stdout(err) => Display::fmt(err, f),
            Self::Runtime(report) | Self::PartialArchive { cause: report, .. } => {
                Display::fmt(report, f)
            }
        }
    }
}

impl Error for CliError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Clap(err) => Some(err),
            Self::Usage(_) | Self::NotFound(_) => None,
            Self::Stdout(err) => Some(err),
            Self::Runtime(report) | Self::PartialArchive { cause: report, .. } => {
                Some(report.as_ref())
            }
        }
    }
}

impl From<clap::Error> for CliError {
    fn from(err: clap::Error) -> Self {
        Self::Clap(err)
    }
}

impl From<StdoutError> for CliError {
    fn from(err: StdoutError) -> Self {
        Self::Stdout(err)
    }
}

/// Formatted stderr payload for a non-`clap` [`CliError`].
#[derive(Debug, PartialEq, Eq)]
pub enum ErrorMessage {
    /// Printed as-is to stderr without an `"Error:"` prefix.
    Plain(String),
    /// Printed to stderr prefixed with a styled `"Error:"` label.
    Runtime {
        /// Primary error line (with continuation lines indented).
        headline: String,
        /// Cause chain entries (empty when backtrace formatting is active).
        causes: Vec<String>,
    },
}

/// Indents every line of `message` but the first, so that none of them looks like a new message.
fn indent_after_first(message: impl Display, indent: &str) -> String {
    let message = message.to_string();
    message.trim_end().replace('\n', &format!("\n{indent}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Command;
    use eyre::eyre;
    use std::io;

    #[test]
    fn cli_exit_codes_match_contract() {
        assert_eq!(CliExit::Success.code(), 0);
        assert_eq!(CliExit::RuntimeError.code(), 1);
        assert_eq!(CliExit::UsageError.code(), 2);
        let _ = ExitCode::from(CliExit::Success);
        let _ = ExitCode::from(CliExit::RuntimeError);
        let _ = ExitCode::from(CliExit::UsageError);
    }

    #[test]
    fn usage_error_exits_2_and_indents_multiline_message() {
        let err = CliError::usage("bad flag\nsecond line\n");
        assert_eq!(err.exit_code(), CliExit::UsageError);
        assert_eq!(
            err.format_message(false),
            Some(ErrorMessage::Plain(
                "Usage error: bad flag\n  second line".to_string()
            ))
        );
    }

    #[test]
    fn not_found_error_exits_1_with_plain_message() {
        let err = CliError::not_found("Task 'PROJ-404' not found");
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert_eq!(
            err.format_message(false),
            Some(ErrorMessage::Plain("Task 'PROJ-404' not found".to_string()))
        );
    }

    #[test]
    fn stdout_broken_pipe_is_silent_with_exit_1() {
        let err = CliError::from(StdoutError::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert_eq!(err.format_message(false), None);
    }

    #[test]
    fn stdout_non_broken_pipe_is_one_plain_line() {
        let cause = io::Error::from(io::ErrorKind::StorageFull);
        let err = CliError::from(StdoutError::new(io::Error::from(
            io::ErrorKind::StorageFull,
        )));
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert_eq!(
            err.format_message(false),
            Some(ErrorMessage::Plain(format!(
                "can't write to stdout: {cause}"
            )))
        );
    }

    #[test]
    fn non_stdout_broken_pipe_is_not_silenced() {
        let cause = io::Error::from(io::ErrorKind::BrokenPipe);
        let err = CliError::runtime(eyre!(io::Error::from(io::ErrorKind::BrokenPipe)));
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert_eq!(
            err.format_message(false),
            Some(ErrorMessage::Runtime {
                headline: cause.to_string(),
                causes: Vec::new(),
            })
        );
    }

    #[test]
    fn runtime_error_formats_cause_chain_with_indentation() {
        let report = eyre!("inner line 1\ninner line 2").wrap_err("outer line 1\nouter line 2");
        let err = CliError::runtime(report);
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert_eq!(
            err.format_message(false),
            Some(ErrorMessage::Runtime {
                headline: "outer line 1\n  outer line 2".to_string(),
                causes: vec!["inner line 1\n    inner line 2".to_string()],
            })
        );
    }

    #[test]
    fn runtime_error_with_backtrace_formats_debug_report() {
        let report = eyre!("inner").wrap_err("outer");
        let expected_headline = format!("{report:?}").trim_end().replace('\n', "\n  ");
        let err = CliError::runtime(report);
        assert_eq!(
            err.format_message(true),
            Some(ErrorMessage::Runtime {
                headline: expected_headline,
                causes: Vec::new(),
            })
        );
    }

    #[test]
    fn clap_help_and_version_exit_0_while_clap_errors_exit_2() {
        let cmd = Command::new("pebble").version("0.1.0");
        let Err(help_err) = cmd.clone().try_get_matches_from(["pebble", "--help"]) else {
            panic!("--help should return a clap DisplayHelp error");
        };
        let Err(version_err) = cmd.clone().try_get_matches_from(["pebble", "--version"]) else {
            panic!("--version should return a clap DisplayVersion error");
        };
        let Err(bad_arg_err) = cmd.try_get_matches_from(["pebble", "--not-a-flag"]) else {
            panic!("unknown flag should return a clap error");
        };

        assert_eq!(CliError::from(help_err).exit_code(), CliExit::Success);
        assert_eq!(CliError::from(version_err).exit_code(), CliExit::Success);
        assert_eq!(CliError::from(bad_arg_err).exit_code(), CliExit::UsageError);
    }

    #[test]
    fn partial_archive_exits_1_and_formats_cause_like_runtime_error() {
        let report = eyre!("permission denied").wrap_err("cannot move PROJ-2.md");
        let err = CliError::partial_archive(
            vec![ArchivedTask {
                id: "PROJ-1".to_string(),
                moved_to: "docs/pebble/archive/PROJ-1.md".to_string(),
            }],
            report,
        );
        assert_eq!(err.exit_code(), CliExit::RuntimeError);
        assert_eq!(
            err.format_message(false),
            Some(ErrorMessage::Runtime {
                headline: "cannot move PROJ-2.md".to_string(),
                causes: vec!["permission denied".to_string()],
            })
        );
    }
}
