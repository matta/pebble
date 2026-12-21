use crate::cli::{BodyArg, NonBlank};
use crate::cli_error::{CliError, CliResult};
use crate::config::ConfigKey;
use crate::graph::TaskGraph;
use crate::models::{Priority, TaskNode, TaskStatus};
use crate::render::{CommandOutcome, CommandOutput, EmptyListNotice};
use crate::task_io::{current_task_time, display_path_from};
use crate::task_write::TaskEdit;
use chrono::{DateTime, Utc};
use eyre::{WrapErr, eyre};
use serde::{Serialize, Serializer};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read};
use std::path::Path;
use std::result;

mod context;
mod listing;
pub(crate) use context::{ConfigSource, load_config};
pub use context::{RunContext, TasksDirSource};
pub use listing::{ListOptions, run_list, run_search};

/// Resolves a [`BodyArg`] into non-blank text, reading standard input for [`BodyArg::Stdin`].
///
/// `flag_name` is the flag that supplied the value, for error messages.
///
/// # Errors
///
/// Returns [`CliError::Usage`] if standard input is blank, so that a failed command piped into
/// pebble does not erase a body. Returns [`CliError::Runtime`] if standard input cannot be read.
pub fn resolve_body_arg(value: BodyArg, flag_name: &str) -> CliResult<NonBlank> {
    match value {
        BodyArg::Inline(text) => Ok(text),
        BodyArg::Stdin => {
            let mut buffer = String::new();
            io::stdin()
                .read_to_string(&mut buffer)
                .wrap_err_with(|| format!("Can't read stdin for {flag_name}"))
                .map_err(CliError::runtime)?;
            NonBlank::try_from(buffer).map_err(|_| {
                CliError::usage(format!(
                    "Text read from stdin for {flag_name} must not be blank"
                ))
            })
        }
    }
}

fn serialize_opt_rfc3339<S: Serializer>(
    value: &Option<DateTime<Utc>>,
    serializer: S,
) -> result::Result<S::Ok, S::Error> {
    match value {
        Some(dt) => serializer.serialize_str(&dt.to_rfc3339()),
        None => serializer.serialize_none(),
    }
}

/// Serialized version of a `TaskObject` as expected by the JSON API contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskObject {
    /// Immutable task identifier.
    pub id: String,
    /// Human-readable task title.
    pub title: String,
    /// Current workflow status.
    pub status: TaskStatus,
    /// Optional task priority (`0..=99`).
    pub priority: Option<Priority>,
    /// Creation timestamp (serialized as RFC 3339).
    #[serde(serialize_with = "serialize_opt_rfc3339")]
    pub created_at: Option<DateTime<Utc>>,
    /// Effective last-modified timestamp (falls back to `created_at` when never modified).
    #[serde(serialize_with = "serialize_opt_rfc3339")]
    pub modified_at: Option<DateTime<Utc>>,
    /// Resolution timestamp when closed, if set.
    #[serde(serialize_with = "serialize_opt_rfc3339")]
    pub resolved_at: Option<DateTime<Utc>>,
    /// Prerequisite task IDs.
    pub needs: Vec<String>,
    /// Tags attached to the task.
    pub tags: Vec<String>,
    /// Whether the task is actionable and all prerequisites are satisfied.
    pub is_ready: bool,
    /// Prerequisite IDs currently blocking this task.
    pub blocked_by: Vec<String>,
    /// Direct non-terminal dependents whose `needs` include this task.
    pub blocking: Vec<String>,
    /// Markdown body; `None` omits the key in JSON so it is never confused with an empty body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// File path relative to the invocation directory.
    pub path: String,
}

impl TaskObject {
    /// Build a serializable task view from a graph node, with its path relative to `current_dir`.
    pub fn from_node(node: &TaskNode, graph: &TaskGraph, current_dir: &Path) -> Self {
        let is_ready = graph.is_ready(&node.frontmatter.id);
        let blocked_by = graph.blocked_by(&node.frontmatter.id);
        let blocking = graph.blocking(&node.frontmatter.id);

        TaskObject {
            id: node.frontmatter.id.clone(),
            title: node.frontmatter.title.clone(),
            status: node.frontmatter.status,
            priority: node.frontmatter.priority,
            created_at: node.frontmatter.created_at,
            modified_at: node.frontmatter.last_modified(),
            resolved_at: node.frontmatter.resolved_at,
            needs: node.frontmatter.needs.clone(),
            tags: node.frontmatter.tags.clone(),
            is_ready,
            blocked_by,
            blocking,
            body: Some(node.body.clone()),
            path: display_path_from(current_dir, &node.path),
        }
    }
}

/// Return the highest-scoring ready tasks according to the default ranking.
///
/// # Errors
///
/// Returns [`CliError::Runtime`] if the tasks can't be loaded.
pub fn run_next(ctx: &RunContext, limit: usize) -> CliResult<CommandOutcome> {
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let next_tasks = graph.get_next_tasks();
    let empty_notice = next_tasks
        .is_empty()
        .then_some(EmptyListNotice::NoReadyTasks);
    let tasks: Vec<&TaskNode> = next_tasks.into_iter().take(limit).collect();
    let tasks = listing::build_task_objects(ctx, &graph, tasks, true);
    Ok(CommandOutcome::Ok(CommandOutput::TaskList {
        tasks,
        sorted_by: None,
        empty_notice,
    }))
}

/// Show a task by ID, or just its path when `path_only` is set.
///
/// # Errors
///
/// Returns [`CliError::NotFound`] if there is no such task, and [`CliError::Runtime`] if the tasks
/// can't be loaded.
pub fn run_show(ctx: &RunContext, id: &str, path_only: bool) -> CliResult<CommandOutcome> {
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let node = graph
        .nodes
        .get(id)
        .ok_or_else(|| CliError::not_found(format!("Task '{}' not found", id)))?;

    let output = if path_only {
        CommandOutput::TaskPath(display_path_from(&ctx.current_dir, &node.path))
    } else {
        CommandOutput::ShowTask(Box::new(TaskObject::from_node(
            node,
            &graph,
            &ctx.current_dir,
        )))
    };
    Ok(CommandOutcome::Ok(output))
}

/// Read a resolved configuration value by key.
pub fn run_config_get(ctx: &RunContext, key: ConfigKey) -> CliResult<CommandOutcome> {
    let value = ctx.config.get(key);
    Ok(CommandOutcome::Ok(CommandOutput::ConfigValue {
        key,
        value,
    }))
}

/// Validates and deduplicates a list of task IDs against the graph.
///
/// Ensures that:
/// 1. Referenced tasks exist in the graph.
/// 2. Referenced tasks are not marked as duplicates (ambiguous).
/// 3. The returned list contains unique IDs.
///
/// # Arguments
///
/// * `graph` - The task graph to validate against.
/// * `targets` - A list of task IDs to validate.
/// * `flag_name` - The name of the CLI flag that provided the targets, used for error message context.
///
/// # Errors
///
/// Returns an error if a target ID is marked as duplicate in the graph or if it is not found.
pub fn validate_task_references(
    graph: &TaskGraph,
    targets: Vec<NonBlank>,
    flag_name: &str,
) -> CliResult<Vec<String>> {
    let mut deduped = Vec::new();
    let mut seen = HashSet::new();

    for target_id in targets {
        let target_id = target_id.into_inner();
        if !seen.insert(target_id.clone()) {
            continue;
        }

        if graph.is_duplicate_id(&target_id) {
            return Err(CliError::runtime(eyre!(
                "Duplicate task ID '{}' found in multiple files; cannot safely target this ID.",
                target_id
            )));
        }

        if !graph.nodes.contains_key(&target_id) {
            return Err(CliError::not_found(format!(
                "Task '{}' not found for {}",
                target_id, flag_name
            )));
        }

        deduped.push(target_id);
    }

    Ok(deduped)
}

/// Adds `id` to the `needs` of each `add` task and takes it out of each `remove` task, in memory.
///
/// A task in both lists is only removed from. Returns an edit for each task that changed, except
/// `id` itself, which the caller writes along with its other changes. The targets must be in `nodes`.
pub(crate) fn edit_blocked_tasks(
    nodes: &mut BTreeMap<String, TaskNode>,
    id: &str,
    add: &[String],
    remove: &[String],
) -> Vec<TaskEdit> {
    let mut edits = Vec::new();
    for target_id in add.iter().chain(remove) {
        let node = nodes
            .get_mut(target_id)
            .unwrap_or_else(|| panic!("BUG: validated task ID should exist in graph"));
        let needs = &mut node.frontmatter.needs;
        let is_needed = needs.iter().any(|need| need == id);
        let should_be_needed = !remove.contains(target_id);
        if is_needed == should_be_needed {
            continue;
        }
        if should_be_needed {
            needs.push(id.to_string());
        } else {
            needs.retain(|need| need != id);
        }
        if target_id != id {
            node.frontmatter.modified_at = Some(current_task_time());
            edits.push(TaskEdit::Replace { node: node.clone() });
        }
    }
    edits
}

#[cfg(test)]
mod tests;
