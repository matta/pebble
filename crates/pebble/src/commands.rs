use crate::cli::{BodyArg, NonBlank};
use crate::cli_error::{CliError, CliResult};
use crate::config::ConfigKey;
use crate::graph::TaskGraph;
use crate::models::{Priority, TaskNode, TaskStatus};
use crate::output::{TITLE, one_line, stderr, stdout};
use crate::task_io::{current_task_time, display_path_from};
use crate::task_write::TaskEdit;
use eyre::{WrapErr, eyre};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read};
use std::path::Path;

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

/// Serialized version of a TaskObject as expected by the JSON API contract.
#[derive(Serialize)]
pub struct TaskObject<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub status: TaskStatus,
    pub priority: Option<Priority>,
    pub created_at: Option<String>,
    pub modified_at: Option<String>,
    pub resolved_at: Option<String>,
    pub needs: &'a Vec<String>,
    pub tags: &'a Vec<String>,
    pub is_ready: bool,
    pub blocked_by: Vec<String>,
    pub blocking: Vec<String>,
    /// `None` leaves the key out, so that it can't be mistaken for an empty body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<&'a str>,
    pub path: String,
}

impl<'a> TaskObject<'a> {
    /// Build a serializable task view from a graph node, with its path relative to `current_dir`.
    pub fn from_node(node: &'a TaskNode, graph: &TaskGraph, current_dir: &Path) -> Self {
        let is_ready = graph.is_ready(&node.frontmatter.id);
        let blocked_by = graph.blocked_by(&node.frontmatter.id);
        let blocking = graph.blocking(&node.frontmatter.id);

        TaskObject {
            id: &node.frontmatter.id,
            title: &node.frontmatter.title,
            status: node.frontmatter.status,
            priority: node.frontmatter.priority,
            created_at: node.frontmatter.created_at.map(|dt| dt.to_rfc3339()),
            modified_at: node.frontmatter.last_modified().map(|dt| dt.to_rfc3339()),
            resolved_at: node
                .frontmatter
                .resolved_at
                .as_ref()
                .map(|dt| dt.to_rfc3339()),
            needs: &node.frontmatter.needs,
            tags: &node.frontmatter.tags,
            is_ready,
            blocked_by,
            blocking,
            body: Some(&node.body),
            path: display_path_from(current_dir, &node.path),
        }
    }
}

/// Emit the highest-scoring ready tasks according to the default ranking.
///
/// # Errors
///
/// Returns [`CliError::Runtime`] if the tasks can't be loaded.
pub fn run_next(ctx: &RunContext, limit: usize) -> CliResult<()> {
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let next_tasks = graph.get_next_tasks();
    if next_tasks.is_empty() && !ctx.json {
        writeln!(stderr(), "No ready tasks found.");
        return Ok(());
    }
    let tasks: Vec<&TaskNode> = next_tasks.into_iter().take(limit).collect();

    listing::emit_task_list(ctx, &graph, tasks, true, None)?;
    Ok(())
}

/// Show a task by ID, or just its path when `path_only` is set.
///
/// # Errors
///
/// Returns [`CliError::NotFound`] if there is no such task, and [`CliError::Runtime`] if the tasks
/// can't be loaded.
pub fn run_show(ctx: &RunContext, id: &str, path_only: bool) -> CliResult<()> {
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let node = graph
        .nodes
        .get(id)
        .ok_or_else(|| CliError::not_found(format!("Task '{}' not found", id)))?;

    if path_only {
        let path = display_path_from(&ctx.current_dir, &node.path);
        if ctx.json {
            stdout().write_json(&serde_json::json!({ "path": path }))?;
        } else {
            // Not sanitized, because scripts open this path.
            stdout().write_raw_line(&path)?;
        }
    } else if ctx.json {
        let obj = TaskObject::from_node(node, &graph, &ctx.current_dir);
        stdout().write_json(&obj)?;
    } else {
        let obj = TaskObject::from_node(node, &graph, &ctx.current_dir);
        let mut out = stdout();
        write!(out, "Task: ")?;
        out.write_styled(TITLE, one_line(obj.title))?;
        writeln!(out, " ({})", one_line(obj.id))?;
        writeln!(out, "Status: {}", obj.status)?;
        if let Some(priority) = obj.priority {
            writeln!(out, "Priority: {priority}")?;
        }
        for (label, date) in [
            ("Created", node.frontmatter.created_at),
            ("Modified", node.frontmatter.last_modified()),
            ("Resolved", node.frontmatter.resolved_at),
        ] {
            if let Some(date) = date {
                writeln!(out, "{label}: {}", date.date_naive())?;
            }
        }
        writeln!(out, "Path: {}", one_line(&obj.path))?;
        if !obj.tags.is_empty() {
            writeln!(out, "Tags: {:?}", obj.tags)?;
        }
        writeln!(out, "Blocked by: {:?}", obj.blocked_by)?;
        writeln!(out, "Blocking: {:?}", obj.blocking)?;
        writeln!(out, "\n{}", node.body)?;
    }
    Ok(())
}

/// Read a resolved configuration value by key.
pub fn run_config_get(ctx: &RunContext, key: ConfigKey) -> CliResult<()> {
    let value = ctx.config.get(key);

    if ctx.json {
        stdout().write_json(&serde_json::json!({ "key": key.as_str(), "value": value }))?;
    } else {
        writeln!(stdout(), "{value}")?;
    }

    Ok(())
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
