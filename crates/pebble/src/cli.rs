//! Command-line interface definition for Pebble.
//!
//! This module defines the `Cli` parser and its subcommands using `clap`.
//! It serves as the primary entry point for parsing arguments and dispatching
//! to command handlers.

use crate::config::{ARCHIVE_THRESHOLD_DAYS_KEY, ISSUE_PREFIX_KEY, TASKS_DIR_KEY};
use crate::models::{Priority, TaskStatus, is_valid_tag, suggest_tag};
use clap::{Parser, Subcommand};
use const_format::formatcp;
use std::path::PathBuf;

/// Rejects empty and whitespace-only values. Anything else is kept as given, untrimmed.
fn non_blank(value: &str) -> Result<String, &'static str> {
    if value.trim().is_empty() {
        Err("must not be blank")
    } else {
        Ok(value.to_string())
    }
}

/// Rejects blank or malformed tags, suggesting a valid spelling when one can be derived.
fn valid_tag(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        return Err("must not be blank".to_string());
    }
    if is_valid_tag(value) {
        return Ok(value.to_string());
    }
    match suggest_tag(value) {
        Some(suggested) => Err(format!(
            "must be lowercase letters and digits joined by single hyphens (try '{suggested}')"
        )),
        None => Err("must be lowercase letters and digits joined by single hyphens".to_string()),
    }
}

/// Suggests the right `pebble` command for common guessed subcommands.
///
/// `args` must exclude the program name (i.e. `argv[1..]`).
pub fn suggested_command(args: &[String], invalid: &str) -> Option<String> {
    let (pos, cmd) = next_positional(args)?;
    if cmd != invalid {
        return None;
    }

    match cmd {
        "ready" => Some("pebble list --is-ready".to_string()),
        "fix" => Some("pebble check --fix".to_string()),
        "done" => {
            let id = next_positional(&args[pos + 1..])
                .map(|(_, value)| value)
                .unwrap_or("<id>");
            Some(format!("pebble update {id} --status done"))
        }
        _ => None,
    }
}

fn next_positional(args: &[String]) -> Option<(usize, &str)> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if matches!(arg, "-C" | "--directory" | "-c" | "--config" | "--dir") {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        return Some((i, arg));
    }
    None
}

/// Top-level command-line argument parser.
#[derive(Parser)]
#[command(
    name = "pebble",
    version = env!("PEBBLE_VERSION"),
    about = "A markdown-native task tracker with graph semantics."
)]
pub struct Cli {
    /// Change to the given directory before doing anything
    #[arg(short = 'C', long, value_name = "PATH")]
    pub directory: Option<PathBuf>,

    /// Path to configuration file, which must exist [default: .pebble/config.toml if there is one]
    #[arg(
        short,
        long,
        global = true,
        env = "PEBBLE_CONFIG",
        hide_env_values = true,
        value_name = "PATH"
    )]
    pub config: Option<PathBuf>,

    /// Output in JSON format
    #[arg(long, global = true)]
    pub json: bool,

    /// Path to the tasks directory (overrides config)
    #[arg(long, global = true, value_name = "PATH")]
    pub dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

/// Top-level Pebble subcommands accepted by the CLI.
#[derive(Subcommand)]
pub enum Commands {
    /// List tasks matching specified filters.
    #[command(alias = "ls")]
    #[command(
        about = "List tasks from the graph.",
        long_about = "List tasks from the markdown task graph. By default, list omits closed (done/canceled) tasks. Filters can be combined: status/need/priority are OR (match any), tag is AND (match all). Results use dependency-aware ordering unless --sort is specified. Text output is one line per task with its status, priority and whether it is blocked. JSON output leaves out task bodies unless --with-body is passed.",
        after_help = "Examples:\n  pebble list\n  pebble list --status todo --status in_progress --tag backend --is-ready\n  pebble list --sort -created_at --limit 20\n  pebble list --tag backend --json --with-body"
    )]
    List {
        /// Filter by status (OR). Repeat for multiple.
        #[arg(long = "status", value_enum, value_name = "STATUS")]
        statuses: Vec<TaskStatus>,
        /// Filter by tag (AND). Repeat to require multiple tags.
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
        /// Show tasks that have this ID as a prerequisite (OR; repeatable).
        #[arg(long = "need", value_name = "ID")]
        needs: Vec<String>,
        /// Filter by priority (OR). Repeat for multiple. Valid range: 0..99.
        #[arg(long = "priority", value_name = "PRIORITY")]
        priorities: Vec<Priority>,
        /// Return only tasks whose dependencies are all terminal (done/canceled).
        #[arg(long)]
        is_ready: bool,
        /// Include done/canceled tasks (default omits closed tasks).
        #[arg(long)]
        all: bool,
        /// Limit number of results returned after filtering and ordering.
        #[arg(long, value_name = "COUNT")]
        limit: Option<usize>,
        /// Sort by field. Prefix with '-' for descending. Ties broken by created_at, then id.
        /// Text output shows the date if it sorts by one.
        #[arg(long, allow_hyphen_values = true, value_name = "SORT_KEY")]
        sort: Option<String>,
        /// Include each task's body in --json output. Text output never shows bodies.
        #[arg(long)]
        with_body: bool,
    },
    #[command(
        about = "Return the next task to work on.",
        long_about = "Return the highest-ranked ready tasks using Pebble's default scoring: (effective_priority ASC, base_priority ASC, transitive_blocking_count DESC, created_at ASC, id ASC). effective_priority is min(base_priority, downstream_min_priority). Text output is one line per task, as in `pebble list`. JSON output includes the task bodies.",
        after_help = "Examples:\n  pebble next\n  pebble next --limit 5\n  pebble next --json"
    )]
    /// Return the highest-priority task(s) that are ready to work on.
    Next {
        /// Limit the number of tasks returned (default: 1).
        #[arg(long, short, value_name = "COUNT", default_value = "1")]
        limit: usize,
    },
    #[command(
        about = "Search tasks by text.",
        long_about = "Search title and body content using case-insensitive substring matching. Results follow the default list ordering. Default omits closed tasks. Text output is one line per task, as in `pebble list`. JSON output leaves out task bodies unless --with-body is passed.",
        after_help = "Examples:\n  pebble search bug\n  pebble search \"database timeout\" --json"
    )]
    /// Search for tasks using primitive text matching.
    Search {
        /// Search query string (case-insensitive substring over title + body).
        #[arg(value_name = "TEXT")]
        query: String,
        /// Include each task's body in --json output. Text output never shows bodies.
        #[arg(long)]
        with_body: bool,
    },
    #[command(aliases = ["new", "create"])]
    #[command(
        about = "Create a new task.",
        long_about = "Create a new task file in <tasks-dir>/active/ (created lazily) with generated ID and frontmatter. Filename is slugified from the title. ID suffix length scales with task count to avoid collisions.",
        after_help = "Examples:\n  pebble add \"Implement file scanning\"\n  pebble add \"Fix bug\" --priority 5 --need PEBL-123 --tag urgent --json\n  pebble add \"Build foundation\" --blocks PEBL-456 --json\n\nThe quoted 'EOF' keeps the shell from expanding `...` and $... in the body:\n  pebble add \"Handle empty input\" --body - <<'EOF'\nRun `pebble list` with $HOME unset.\nEOF"
    )]
    /// Create a new task file in the tasks directory.
    Add {
        /// Task title.
        #[arg(value_name = "TITLE", value_parser = non_blank)]
        title: String,
        /// Initial status (defaults to todo).
        #[arg(long, value_enum, value_name = "STATUS")]
        status: Option<TaskStatus>,
        /// Priority (0..99, lower is higher).
        #[arg(long, value_name = "PRIORITY")]
        priority: Option<Priority>,
        /// Initial markdown body content. Use `-` to read it from stdin.
        #[arg(long, value_name = "TEXT", value_parser = non_blank)]
        body: Option<String>,
        /// Add the task with this ID as a prerequisite of the new task (repeatable).
        #[arg(long = "need", value_name = "ID", value_parser = non_blank)]
        needs: Vec<String>,
        /// Add a tag (repeatable).
        #[arg(long = "tag", value_name = "TAG", value_parser = valid_tag)]
        tags: Vec<String>,
        /// Make the new task a prerequisite of the task with this ID (repeatable).
        #[arg(long = "blocks", value_name = "ID", value_parser = non_blank)]
        blocks: Vec<String>,
    },
    #[command(
        about = "Update an existing task.",
        long_about = "Update mutable fields and body content. Immutable id is preserved. modified_at is set on every update, so `pebble update <id>` alone marks a task as recently worked on; --blocks and --remove-blocks alone only set it on the other tasks they change. resolved_at is set/cleared based on status transitions. Archived tasks are edited in place, and automatically moved to <tasks-dir>/active/ when reopened to todo or in_progress.",
        after_help = "Examples:\n  pebble update PEBL-1 --status in_progress\n  pebble update PEBL-1 --add-tag docs --remove-need PEBL-0 --append-body \"See RFC 001\" --json\n  pebble update PEBL-1 --blocks PEBL-2 --json\n\nThe quoted 'EOF' keeps the shell from expanding `...` and $... in the body:\n  pebble update PEBL-1 --append-body - <<'EOF'\nRun `pebble list` with $HOME unset.\nEOF"
    )]
    /// Update an existing task's frontmatter or body.
    Update {
        /// Task ID to update.
        #[arg(value_name = "ID")]
        id: String,
        /// Replace task title.
        #[arg(long, value_name = "TITLE", value_parser = non_blank)]
        title: Option<String>,
        /// Set task status. Terminal transitions manage resolved_at.
        #[arg(long, value_enum, value_name = "STATUS")]
        status: Option<TaskStatus>,
        /// Set task priority (0..99).
        #[arg(long, value_name = "PRIORITY")]
        priority: Option<Priority>,
        /// Clear existing priority (sets to None).
        #[arg(long)]
        clear_priority: bool,
        /// Replace the entire markdown body. Use `-` to read it from stdin.
        #[arg(long, value_name = "TEXT", value_parser = non_blank)]
        body: Option<String>,
        /// Append content to the end of the markdown body. Use `-` to read it from stdin.
        #[arg(long, value_name = "TEXT", value_parser = non_blank)]
        append_body: Option<String>,
        /// Add a tag (repeatable).
        #[arg(long = "add-tag", value_name = "TAG", value_parser = valid_tag)]
        add_tags: Vec<String>,
        /// Remove a tag (repeatable).
        #[arg(long = "remove-tag", value_name = "TAG", value_parser = non_blank)]
        remove_tags: Vec<String>,
        /// Add the task with this ID as a prerequisite of this task (repeatable).
        #[arg(long = "add-need", value_name = "ID", value_parser = non_blank)]
        add_needs: Vec<String>,
        /// Remove the task with this ID as a prerequisite of this task (repeatable).
        #[arg(long = "remove-need", value_name = "ID", value_parser = non_blank)]
        remove_needs: Vec<String>,
        /// Make this task a prerequisite of the task with this ID (repeatable).
        #[arg(long = "blocks", value_name = "ID", value_parser = non_blank)]
        blocks: Vec<String>,
        /// Remove this task as a prerequisite of the task with this ID (repeatable).
        #[arg(long = "remove-blocks", value_name = "ID", value_parser = non_blank)]
        remove_blocks: Vec<String>,
    },
    #[command(
        about = "Archive old closed tasks.",
        long_about = "Sweep non-archived done/canceled tasks older than the configured threshold into <tasks-dir>/archive/ (created lazily). Idempotent; resolves filename collisions with numeric suffixes.",
        after_help = "Examples:\n  pebble archive\n  pebble archive --json"
    )]
    /// Archive terminal tasks older than the configured threshold.
    Archive,
    #[command(
        about = "Perform a strict health check on the graph.",
        long_about = "Performs a read-only strict health check of the config file and every *.md task file under tasks-dir. Reports findings to stderr and exits with status code 1 if any file fails to load or any contract issue is found (unreadable/unparseable files, symlinked task files, blank/invalid required fields, invalid task IDs, missing created_at, invalid tags, invalid issue-prefix, unknown frontmatter or config keys, duplicate IDs, dangling dependencies, dependency cycles, actionable tasks in archive/, or task files outside active/ and archive/). With --fix, backfills missing created_at on unambiguous valid files without moving files, rewriting dependency edges, removing unknown keys, or mutating unparseable files; still reports remaining findings to stderr and exits with status code 1 if any findings remain.",
        after_help = "Examples:\n  pebble check\n  pebble check --fix\n  pebble check --json"
    )]
    /// Perform a health check on the graph.
    Check {
        /// Apply deterministic repairs before reporting remaining findings.
        #[arg(long)]
        fix: bool,
    },
    #[command(
        about = "Show one task by ID.",
        long_about = "Show full task details or only its file path. Exit code 1 if task is not found.",
        after_help = "Examples:\n  pebble show PEBL-1\n  pebble show PEBL-1 --path-only --json"
    )]
    /// Display full details of a single task.
    Show {
        /// Task ID to show.
        #[arg(value_name = "ID")]
        id: String,
        /// Output only the file path, relative to the current directory.
        #[arg(long)]
        path_only: bool,
    },
    #[command(
        about = "Initialize a Pebble project.",
        long_about = "Create a project in the current directory: .pebble/config.toml, the key workflow rules in .pebble/AGENTS.md (`pebble guide` has the rest), and a first task. In an existing project, create only what is missing, such as a tasks directory that git dropped for being empty, and never change what is there.",
        after_help = "Examples:\n  pebble init\n  pebble init --issue-prefix PROJ --dir tasks"
    )]
    /// Initialize a new Pebble project.
    Init {
        /// Initial issue-prefix for generated IDs. Ignored if there is a config file.
        #[arg(long, value_name = "PREFIX")]
        issue_prefix: Option<String>,
        /// Initial tasks-dir relative to project root. Ignored if there is a config file.
        #[arg(long, value_name = "RELATIVE_PATH")]
        dir: Option<PathBuf>,
    },
    #[command(
        about = "Read configuration values.",
        long_about = formatcp!(
            "Read resolved configuration values ({ISSUE_PREFIX_KEY}, {TASKS_DIR_KEY}, or {ARCHIVE_THRESHOLD_DAYS_KEY}) by key.",
        ),
        after_help = formatcp!(
            "Examples:\n  pebble config get {ISSUE_PREFIX_KEY}\n  pebble config get {TASKS_DIR_KEY} --json",
        )
    )]
    /// View or modify Pebble configuration.
    Config {
        #[command(subcommand)]
        cmd: ConfigCommands,
    },
    #[command(
        about = "Explain how to work with tasks.",
        long_about = "Print the workflow guide as Markdown: how to find, file, split, hand off and close tasks, and what to write in them. It starts with the key rules that `pebble init` writes to .pebble/AGENTS.md. If the project's copy of those rules is older or newer than this version of pebble, the guide ends with a suggestion to update the older one. Works outside a project too, and never changes a file.",
        after_help = "Examples:\n  pebble guide\n  pebble guide --json"
    )]
    /// Print the workflow guide.
    Guide,
    #[command(
        about = "Emit machine-readable help schema.",
        long_about = "Print a machine-readable JSON schema of all commands, flags, and output shapes for tool integration.",
        after_help = "Examples:\n  pebble help-json"
    )]
    /// Output the CLI structure in a machine-readable JSON format.
    HelpJson,
}

/// Configuration-related subcommands.
#[derive(Subcommand)]
pub enum ConfigCommands {
    #[command(
        about = "Get one resolved config value.",
        long_about = formatcp!(
            "Get one resolved configuration value by key ({ISSUE_PREFIX_KEY}, {TASKS_DIR_KEY}, or {ARCHIVE_THRESHOLD_DAYS_KEY}). Output for unknown keys is a usage error.",
        ),
        after_help = formatcp!(
            "Examples:\n  pebble config get {ISSUE_PREFIX_KEY}\n  pebble config get {TASKS_DIR_KEY} --json",
        )
    )]
    /// Retrieve the value of a specific configuration key.
    Get {
        /// Configuration key to fetch (issue-prefix, tasks-dir, or archive-threshold-days).
        #[arg(value_name = "KEY", help = formatcp!("Configuration key to fetch ({ISSUE_PREFIX_KEY}, {TASKS_DIR_KEY}, or {ARCHIVE_THRESHOLD_DAYS_KEY})."))]
        key: String,
    },
}
