//! Format-agnostic command output types and centralized rendering.
//!
//! Commands return [`CommandOutcome`] without seeing [`OutputFormat`], making it impossible at
//! compile time for `--json` to change a command's exit code. All formatting lives in [`render`],
//! which can fail only with [`StdoutError`].

use crate::cli::ListSortField;
use crate::commands::TaskObject;
use crate::commands_diagnostics::{DiagnosticError, DiagnosticsOutput};
use crate::config::ConfigKey;
use crate::models::{Priority, TaskStatus};
use crate::output::{ErrStream, OutStream, Stdout, StdoutError, one_line, stderr};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{io, result};

/// Output representation selected by the caller (`--json` vs human-readable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// Human-readable text output on stdout/stderr.
    Human,
    /// Machine-readable compact terminal-safe JSON on stdout.
    Json,
}

impl OutputFormat {
    /// Converts the `--json` CLI flag into an [`OutputFormat`].
    pub const fn from_json_flag(json: bool) -> Self {
        if json { Self::Json } else { Self::Human }
    }
}

/// Optional human-mode notice emitted to stderr when a query returns no tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmptyListNotice {
    /// `pebble next` found no ready tasks.
    NoReadyTasks,
    /// `pebble search <query>` matched no open tasks.
    NoSearchMatches(String),
}

/// One task moved into `archive/` by `pebble archive`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchivedTask {
    /// Task identifier.
    pub id: String,
    /// Destination file path relative to the invocation directory.
    pub moved_to: String,
}

/// Output payload for `pebble check --fix`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckFixOutput {
    /// Whether the task graph has no remaining findings after repairs.
    pub ok: bool,
    /// Total task files detected under `tasks-dir`.
    pub detected: usize,
    /// Total detected task files that parsed cleanly.
    pub parsed: usize,
    /// Sorted IDs of tasks repaired during this run.
    pub fixed_tasks: Vec<String>,
    /// Remaining diagnostic findings after repairs.
    pub errors: Vec<DiagnosticError>,
}

/// Output payload for `pebble init`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOutput {
    /// Whether `.pebble/` did not exist before this invocation.
    pub is_new_project: bool,
    /// Lossy UTF-8 string representation of the project root directory.
    pub project_root: String,
    /// Lossy UTF-8 string representation of the configured tasks directory.
    pub tasks_dir: String,
    /// Configured issue ID prefix.
    pub issue_prefix: String,
    /// Relative paths of files created by `pebble init`.
    pub created: Vec<String>,
}

/// Format-agnostic payload produced by executing a CLI command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandOutput {
    /// Ordered list of tasks from `list`, `next`, or `search`.
    TaskList {
        /// Tasks to render, in display order.
        tasks: Vec<TaskObject>,
        /// Explicit `--sort` field, used to include dates in human task lines.
        sorted_by: Option<ListSortField>,
        /// Optional human-mode stderr notice when `tasks` is empty.
        empty_notice: Option<EmptyListNotice>,
    },
    /// Full details of a single task from `show`.
    ShowTask(Box<TaskObject>),
    /// Unsanitized file path of a single task from `show --path-only`.
    TaskPath(String),
    /// Newly created task from `add`.
    CreatedTask(Box<TaskObject>),
    /// Modified task from `update`.
    UpdatedTask(Box<TaskObject>),
    /// Tasks moved into `archive/` by `archive`.
    ArchivedTasks(Vec<ArchivedTask>),
    /// Diagnostic report from `check`.
    Check(DiagnosticsOutput),
    /// Repair summary and remaining findings from `check --fix`.
    CheckFix(CheckFixOutput),
    /// Project initialization result from `init`.
    Init(InitOutput),
    /// Single configuration value from `config get`.
    ConfigValue {
        /// Configuration key that was queried.
        key: ConfigKey,
        /// Resolved configuration value.
        value: String,
    },
    /// Workflow guide markdown from `guide`.
    Guide(String),
    /// Machine-readable CLI schema from `help-json` (always rendered as JSON).
    HelpJson(serde_json::Value),
}

/// Result of executing a command, independent of [`OutputFormat`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandOutcome {
    /// Command succeeded; render `CommandOutput` and exit `0`.
    Ok(CommandOutput),
    /// Command completed with findings (e.g. `check` / `check --fix`); render `output`,
    /// report `failure` on stderr as a runtime error, and exit `1`.
    FailedWithOutput {
        /// Output payload to render before reporting `failure`.
        output: CommandOutput,
        /// Runtime failure message printed to stderr after rendering `output`.
        failure: &'static str,
    },
}

/// Renders `output` in the requested `format` to `out` (and stderr where applicable).
///
/// Exhaustively handles [`OutputFormat::Human`] and [`OutputFormat::Json`], and can fail only
/// with [`StdoutError`].
///
/// # Errors
///
/// Returns [`StdoutError`] if writing to standard output fails.
pub fn render(
    output: CommandOutput,
    format: OutputFormat,
    out: &mut Stdout,
) -> result::Result<(), StdoutError> {
    render_to(output, format, out, &mut stderr())
}

/// Does the work of [`render`], with both streams passed in so that tests can capture them.
fn render_to<O: OutStream, E: ErrStream>(
    output: CommandOutput,
    format: OutputFormat,
    out: &mut O,
    err: &mut E,
) -> result::Result<(), StdoutError> {
    match format {
        OutputFormat::Human => render_human(output, out, err),
        OutputFormat::Json => render_json(output, out, err),
    }
}

/// Renders `output` in human-readable text format.
fn render_human<O: OutStream, E: ErrStream>(
    output: CommandOutput,
    out: &mut O,
    err: &mut E,
) -> result::Result<(), StdoutError> {
    match output {
        CommandOutput::TaskList {
            tasks,
            sorted_by,
            empty_notice,
        } => render_task_list_human(&tasks, sorted_by, empty_notice, out, err)?,
        CommandOutput::ShowTask(task) => render_show_task_human(&task, out)?,
        CommandOutput::TaskPath(path) => {
            // Not sanitized, because scripts open this path directly.
            out.write_raw_line(&path)?;
        }
        CommandOutput::CreatedTask(task) => {
            writeln!(
                err,
                "Created task {} at {}",
                one_line(&task.id),
                one_line(&task.path)
            );
        }
        CommandOutput::UpdatedTask(task) => {
            writeln!(err, "Updated task {}", one_line(&task.id));
        }
        CommandOutput::ArchivedTasks(archived) => {
            for task in &archived {
                writeln!(err, "Archived {}", one_line(&task.id));
            }
        }
        CommandOutput::Check(report) => {
            if report.ok {
                writeln!(
                    out,
                    "Checked {} task files. No problems found.",
                    report.detected
                )?;
            } else {
                print_diagnostics_stderr(&report.errors, err);
            }
        }
        CommandOutput::CheckFix(report) => {
            match (report.fixed_tasks.len(), report.ok) {
                (0, true) => writeln!(out, "No repairs needed.")?,
                (0, false) => {}
                (n, _) => {
                    writeln!(out, "Fixed {n} task(s).")?;
                    out.flush()?;
                }
            }
            if !report.ok {
                print_diagnostics_stderr(&report.errors, err);
            }
        }
        CommandOutput::Init(init) => {
            let outcome = if init.is_new_project {
                "Initialized pebble project"
            } else {
                "Pebble project already exists"
            };
            writeln!(err, "{outcome} in {}", one_line(&init.project_root));
            for path in &init.created {
                writeln!(err, "Created {}", one_line(path));
            }
        }
        CommandOutput::ConfigValue { value, .. } => {
            writeln!(out, "{value}")?;
        }
        CommandOutput::Guide(guide) => {
            write!(out, "{guide}")?;
        }
        CommandOutput::HelpJson(schema) => {
            out.write_json(&schema)?;
        }
    }
    Ok(())
}

/// Renders `output` as compact terminal-safe JSON on stdout.
fn render_json<O: OutStream, E: ErrStream>(
    output: CommandOutput,
    out: &mut O,
    err: &mut E,
) -> result::Result<(), StdoutError> {
    match output {
        CommandOutput::TaskList { tasks, .. } => {
            out.write_json(&serde_json::json!({ "tasks": tasks }))?;
        }
        CommandOutput::ShowTask(task)
        | CommandOutput::CreatedTask(task)
        | CommandOutput::UpdatedTask(task) => {
            out.write_json(&*task)?;
        }
        CommandOutput::TaskPath(path) => {
            out.write_json(&serde_json::json!({ "path": path }))?;
        }
        CommandOutput::ArchivedTasks(archived) => {
            out.write_json(&serde_json::json!({ "archived": archived }))?;
        }
        CommandOutput::Check(report) => {
            out.write_json(&report)?;
        }
        CommandOutput::CheckFix(report) => {
            if !report.ok {
                print_diagnostics_stderr(&report.errors, err);
            }
            out.write_json(&report)?;
        }
        CommandOutput::Init(init) => {
            out.write_json(&serde_json::json!({
                "status": "success",
                "project_root": init.project_root,
                "tasks_dir": init.tasks_dir,
                "issue_prefix": init.issue_prefix,
                "created": init.created,
            }))?;
        }
        CommandOutput::ConfigValue { key, value } => {
            out.write_json(&serde_json::json!({ "key": key.as_str(), "value": value }))?;
        }
        CommandOutput::Guide(guide) => {
            out.write_json(&serde_json::json!({ "guide": guide }))?;
        }
        CommandOutput::HelpJson(schema) => {
            out.write_json(&schema)?;
        }
    }
    Ok(())
}

/// Renders a task list in human mode, emitting `empty_notice` on stderr when empty.
fn render_task_list_human<O: OutStream, E: ErrStream>(
    tasks: &[TaskObject],
    sorted_by: Option<ListSortField>,
    empty_notice: Option<EmptyListNotice>,
    out: &mut O,
    err: &mut E,
) -> result::Result<(), StdoutError> {
    if tasks.is_empty() {
        match empty_notice {
            Some(EmptyListNotice::NoReadyTasks) => {
                writeln!(err, "No ready tasks found.");
            }
            Some(EmptyListNotice::NoSearchMatches(query)) => {
                writeln!(err, "No tasks found matching query '{}'", one_line(query));
            }
            None => {}
        }
        return Ok(());
    }
    for task in tasks {
        writeln!(out, "{}", task_line(task, sorted_by))?;
    }
    Ok(())
}

/// Formats a task as one line, such as `ID Title (todo, priority 5, blocked)`.
///
/// Priority is left out when unset, and `blocked` is only for open tasks. If the list is sorted by a
/// date, the line ends with the day, such as `modified 2026-03-02`.
fn task_line(task: &TaskObject, sorted_by: Option<ListSortField>) -> String {
    let mut details = task.status.to_string();
    if let Some(priority) = task.priority {
        details.push_str(&format!(", priority {priority}"));
    }
    if task.status.is_actionable() && !task.is_ready {
        details.push_str(", blocked");
    }
    let (label, date) = match sorted_by {
        Some(ListSortField::CreatedAt) => ("created", task.created_at),
        Some(ListSortField::ModifiedAt) => ("modified", task.modified_at),
        _ => ("", None),
    };
    if let Some(date) = date {
        details.push_str(&format!(", {label} {}", date.date_naive()));
    }
    format!(
        "{} {} ({details})",
        one_line(&task.id),
        one_line(&task.title)
    )
}

/// The YAML that `pebble show` prints, without the keys that have no value.
#[derive(Serialize)]
struct TaskYaml<'a> {
    id: &'a str,
    title: &'a str,
    status: TaskStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<Priority>,
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolved: Option<String>,
    path: &'a str,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    tags: &'a [String],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    blocked_by: &'a [String],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    blocking: &'a [String],
    #[serde(skip_serializing_if = "str::is_empty")]
    body: &'a str,
}

/// Renders a task for `pebble show` as a YAML document.
///
/// YAML indents the lines of the body, so none of them can pass as one of Pebble's own. It also
/// escapes control characters, so they reach a parser unchanged but can't affect a terminal.
fn render_show_task_human<O: OutStream>(
    task: &TaskObject,
    out: &mut O,
) -> result::Result<(), StdoutError> {
    let day = |date: Option<DateTime<Utc>>| date.map(|date| date.date_naive().to_string());
    let task = TaskYaml {
        id: &task.id,
        title: &task.title,
        status: task.status,
        priority: task.priority,
        created: day(task.created_at),
        modified: day(task.modified_at),
        resolved: day(task.resolved_at),
        path: &task.path,
        tags: &task.tags,
        blocked_by: &task.blocked_by,
        blocking: &task.blocking,
        body: task.body.as_deref().unwrap_or_default(),
    };
    // Never wrap a long line, so that it reads as it does in the task file.
    let options = serde_saphyr::ser_options! { folded_wrap_chars: usize::MAX };
    let yaml = serde_saphyr::to_string_with_options(&task, options)
        .map_err(|err| StdoutError::new(io::Error::other(err)))?;
    // Start with a separator, so that a loop over several tasks prints valid YAML too.
    write!(out, "---\n{yaml}")
}

/// Prints diagnostic findings to stderr in human-readable form.
fn print_diagnostics_stderr<E: ErrStream>(errors: &[DiagnosticError], err: &mut E) {
    writeln!(err, "Graph is unhealthy.");
    for finding in errors {
        writeln!(err, "{}", one_line(finding));
    }
    writeln!(err, "\nFound {} issue(s).", errors.len());
}

#[cfg(test)]
mod tests;
