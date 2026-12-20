use crate::config::Config;
use crate::graph::TaskGraph;
use crate::models::{NotFoundError, Priority, TaskNode, TaskStatus, UsageError};
use crate::output::{TITLE, TerminalSafeJson, one_line, stdout};
use crate::task_io::{current_task_time, display_path_from};
use crate::task_write::TaskEdit;
use eyre::{Result, eyre};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::Path;

mod context;
mod listing;
pub use context::RunContext;
pub(crate) use context::load_config;
pub use listing::{ListOptions, run_list, run_search};

/// Replaces a `-` value with the contents of standard input. Other values pass through.
///
/// `flag_name` is the flag that supplied the value, for error messages.
///
/// # Errors
///
/// Returns a [`UsageError`] if standard input is blank, so that a failed command piped into
/// pebble does not erase a body. Also fails if standard input cannot be read.
pub fn read_stdin_if_dash(value: Option<String>, flag_name: &str) -> Result<Option<String>> {
    match value {
        Some(s) if s == "-" => {
            let mut buffer = String::new();
            io::stdin().read_to_string(&mut buffer)?;
            if buffer.trim().is_empty() {
                return Err(UsageError(format!(
                    "Text read from stdin for {flag_name} must not be blank"
                ))
                .into());
            }
            Ok(Some(buffer))
        }
        _ => Ok(value),
    }
}

/// Serializes `data` as compact JSON and writes it with a trailing newline to `stdout`.
///
/// Writes directly to a locked `stdout` handle to avoid allocating an intermediate JSON `String`.
///
/// # Errors
///
/// Returns an error if serialization fails or writing to `stdout` fails.
pub fn emit_json<T: Serialize>(data: &T) -> Result<()> {
    emit_json_to(&mut io::stdout().lock(), data)
}

fn emit_json_to<W: Write, T: Serialize>(writer: &mut W, data: &T) -> Result<()> {
    let mut serializer = serde_json::Serializer::with_formatter(&mut *writer, TerminalSafeJson);
    // As an `io::Error`, so that `main` recognizes a broken pipe.
    data.serialize(&mut serializer).map_err(io::Error::from)?;
    writeln!(writer)?;
    Ok(())
}

/// Serialized version of a TaskObject as expected by the JSON API contract.
#[derive(Serialize)]
pub struct TaskObject<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub status: TaskStatus,
    pub priority: Option<Priority>,
    pub created_at: String,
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

        let blocked_by: Vec<String> = node
            .frontmatter
            .needs
            .iter()
            .filter_map(|dep_id| {
                if let Some(dep_node) = graph.nodes.get(dep_id) {
                    if !dep_node.frontmatter.status.is_closed() {
                        return Some(dep_id.clone());
                    }
                } else {
                    return Some(dep_id.clone()); // Dangling pointers block
                }
                None
            })
            .collect();

        let blocking: Vec<String> = graph
            .blocking
            .get(&node.frontmatter.id)
            .into_iter()
            .flat_map(|ids| ids.iter())
            .filter(|dep_id| {
                graph
                    .nodes
                    .get(*dep_id)
                    .is_some_and(|dep_node| dep_node.frontmatter.status.is_actionable())
            })
            .cloned()
            .collect();

        TaskObject {
            id: &node.frontmatter.id,
            title: &node.frontmatter.title,
            status: node.frontmatter.status,
            priority: node.frontmatter.priority,
            created_at: node
                .frontmatter
                .created_at
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_default(),
            modified_at: node
                .frontmatter
                .modified_at
                .as_ref()
                .map(|dt| dt.to_rfc3339()),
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
pub fn run_next(ctx: &RunContext, limit: usize) -> Result<()> {
    let graph = TaskGraph::load_from_dir(&ctx.tasks_dir)?;
    let next_tasks = graph.get_next_tasks();
    let tasks: Vec<&TaskNode> = next_tasks.into_iter().take(limit).collect();

    if tasks.is_empty() && !ctx.json {
        return Err(NotFoundError("No ready tasks found.".to_string()).into());
    }

    listing::emit_task_list(ctx, &graph, tasks, true)
}

/// Show a task by ID, or just its path when `path_only` is set.
pub fn run_show(ctx: &RunContext, id: &str, path_only: bool) -> Result<()> {
    let graph = TaskGraph::load_from_dir(&ctx.tasks_dir)?;
    let node = graph
        .nodes
        .get(id)
        .ok_or_else(|| NotFoundError(format!("Task '{}' not found", id)))?;

    if path_only {
        let path = display_path_from(&ctx.current_dir, &node.path);
        if ctx.json {
            emit_json(&serde_json::json!({ "path": path }))?;
        } else {
            // Not sanitized, because scripts open this path.
            writeln!(io::stdout(), "{path}")?;
        }
    } else if ctx.json {
        let obj = TaskObject::from_node(node, &graph, &ctx.current_dir);
        emit_json(&obj)?;
    } else {
        let obj = TaskObject::from_node(node, &graph, &ctx.current_dir);
        let mut out = stdout();
        write!(out, "Task: ")?;
        write!(out.styled(TITLE), "{}", one_line(obj.title))?;
        writeln!(out, " ({})", one_line(obj.id))?;
        writeln!(out, "Status: {}", obj.status)?;
        writeln!(out, "Path: {}", one_line(&obj.path))?;
        if !obj.tags.is_empty() {
            writeln!(out, "Tags: {:?}", obj.tags)?;
        }
        writeln!(out, "Blocked by: {:?}", obj.blocked_by)?;
        writeln!(out, "Blocking: {:?}", obj.blocking)?;
        writeln!(out, "\n{}", node.body.trim())?;
    }
    Ok(())
}

/// Read a resolved configuration value by key.
pub fn run_config_get(ctx: &RunContext, key: &str) -> Result<()> {
    let config_values = config_values_map(&ctx.config)?;
    let value = config_values.get(key).cloned().ok_or_else(|| {
        let supported_keys = config_values.keys().cloned().collect::<Vec<_>>().join(", ");
        UsageError(format!(
            "Unknown config key '{}'. Supported keys: {}",
            key, supported_keys
        ))
    })?;

    if ctx.json {
        emit_json(&serde_json::json!({ "key": key, "value": value }))?;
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
    targets: Vec<String>,
    flag_name: &str,
) -> Result<Vec<String>> {
    let mut deduped = Vec::new();
    let mut seen = HashSet::new();

    for target_id in targets {
        if !seen.insert(target_id.clone()) {
            continue;
        }

        if graph.is_duplicate_id(&target_id) {
            return Err(eyre!(
                "Duplicate task ID '{}' found in multiple files; cannot safely target this ID.",
                target_id
            ));
        }

        if !graph.nodes.contains_key(&target_id) {
            return Err(
                UsageError(format!("Task '{}' not found for {}", target_id, flag_name)).into(),
            );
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
    nodes: &mut HashMap<String, TaskNode>,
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

fn config_values_map(config: &Config) -> Result<BTreeMap<String, String>> {
    let serialized = serde_json::to_value(config)?;
    let object = serialized
        .as_object()
        .ok_or_else(|| eyre!("Internal error: serialized config should be a JSON object"))?;

    Ok(object
        .iter()
        .map(|(key, value)| {
            let rendered = value
                .as_str()
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| value.to_string());
            (key.clone(), rendered)
        })
        .collect())
}

#[cfg(test)]
mod tests;
