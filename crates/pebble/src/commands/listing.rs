use crate::cli_error::{CliError, CliResult};
use crate::graph::TaskGraph;
use crate::models::{ClosedStatus, LiveStatus, Priority, TaskNode, TaskStatus};
use crate::output::{StdoutError, one_line, stderr, stdout};
use eyre::Result;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::result;

use super::{RunContext, TaskObject};

/// Filters and switches accepted by `pebble list`.
pub struct ListOptions {
    /// Filter by status values (OR logic).
    pub statuses: Vec<TaskStatus>,
    /// Filter by tags (AND logic — task must have all specified tags).
    pub tags: Vec<String>,
    /// Filter by task dependencies (OR logic).
    pub needs: Vec<String>,
    /// Filter by priority values (OR logic).
    pub priorities: Vec<Priority>,
    /// Show only tasks that are ready to start.
    pub is_ready: bool,
    /// Include closed tasks (done/canceled) in results.
    pub all: bool,
    /// Maximum number of results to return.
    pub limit: Option<usize>,
    /// Explicit sort field (prefix with '-' for descending).
    pub sort: Option<String>,
    /// Include task bodies in JSON output.
    pub with_body: bool,
}

#[derive(Copy, Clone, Debug)]
pub(super) enum ListSortField {
    Priority,
    Blocking,
    CreatedAt,
    ModifiedAt,
    Status,
    Title,
}

#[derive(Copy, Clone, Debug)]
struct SortSpec {
    field: ListSortField,
    descending: bool,
}

impl SortSpec {
    fn parse(raw: &str) -> CliResult<Self> {
        let (descending, field_str) = if let Some(stripped) = raw.strip_prefix('-') {
            (true, stripped)
        } else {
            (false, raw)
        };

        let field = match field_str {
            "priority" => ListSortField::Priority,
            "blocking" => ListSortField::Blocking,
            "created_at" => ListSortField::CreatedAt,
            "modified_at" => ListSortField::ModifiedAt,
            "status" => ListSortField::Status,
            "title" => ListSortField::Title,
            _ => {
                return Err(CliError::usage(format!(
                    "Invalid sort field '{}'. Valid fields: priority, blocking, created_at, modified_at, status, title",
                    raw
                )));
            }
        };

        Ok(Self { field, descending })
    }
}

fn filter_list_tasks<'a>(graph: &'a TaskGraph, options: &ListOptions) -> Vec<&'a TaskNode> {
    let mut tasks: Vec<&TaskNode> = graph.nodes.values().collect();

    if !options.statuses.is_empty() {
        let statuses: HashSet<TaskStatus> = options.statuses.iter().cloned().collect();
        tasks.retain(|n| statuses.contains(&n.frontmatter.status));
    } else if !options.all {
        // Default: omit done/canceled unless --all is set.
        tasks.retain(|n| !n.frontmatter.status.is_closed());
    }

    if !options.tags.is_empty() {
        tasks.retain(|n| {
            options
                .tags
                .iter()
                .all(|tag| n.frontmatter.tags.iter().any(|task_tag| task_tag == tag))
        });
    }

    if !options.needs.is_empty() {
        let filter_needs: HashSet<_> = options.needs.iter().collect();
        tasks.retain(|n| {
            n.frontmatter
                .needs
                .iter()
                .any(|need| filter_needs.contains(need))
        });
    }

    if !options.priorities.is_empty() {
        tasks.retain(|n| {
            n.frontmatter
                .priority
                .is_some_and(|p| options.priorities.contains(&p))
        });
    }

    if options.is_ready {
        tasks.retain(|n| graph.is_ready(&n.frontmatter.id));
    }

    tasks
}

fn sort_list_tasks<'a>(
    graph: &'a TaskGraph,
    mut tasks: Vec<&'a TaskNode>,
    sort: Option<SortSpec>,
) -> Result<Vec<&'a TaskNode>> {
    let Some(spec) = sort else {
        return graph.default_order(tasks);
    };

    let min_priority = Priority::MIN;
    let status_rank = |status: &TaskStatus| -> u8 {
        match status {
            TaskStatus::Live(LiveStatus::Todo) => 0,
            TaskStatus::Live(LiveStatus::InProgress) => 1,
            TaskStatus::Closed(ClosedStatus::Done) => 2,
            TaskStatus::Closed(ClosedStatus::Canceled) => 3,
        }
    };

    tasks.sort_by(|a, b| {
        let key_order = match spec.field {
            ListSortField::Priority => {
                // Unset priority always sorts after explicit priorities.
                let a_key = a
                    .frontmatter
                    .priority
                    .map(|p| (false, p))
                    .unwrap_or((true, min_priority));
                let b_key = b
                    .frontmatter
                    .priority
                    .map(|p| (false, p))
                    .unwrap_or((true, min_priority));
                a_key.cmp(&b_key)
            }
            ListSortField::Blocking => {
                let a_blocking = graph.count_blocking(&a.frontmatter.id);
                let b_blocking = graph.count_blocking(&b.frontmatter.id);
                a_blocking.cmp(&b_blocking)
            }
            ListSortField::CreatedAt => a.frontmatter.created_at.cmp(&b.frontmatter.created_at),
            ListSortField::ModifiedAt => a
                .frontmatter
                .last_modified()
                .cmp(&b.frontmatter.last_modified()),
            ListSortField::Status => {
                status_rank(&a.frontmatter.status).cmp(&status_rank(&b.frontmatter.status))
            }
            ListSortField::Title => a.frontmatter.title.cmp(&b.frontmatter.title),
        };

        let key_order = if spec.descending {
            key_order.reverse()
        } else {
            key_order
        };

        if key_order != Ordering::Equal {
            return key_order;
        }

        // Required tie-breakers under explicit --sort.
        a.frontmatter
            .created_at
            .cmp(&b.frontmatter.created_at)
            .then_with(|| a.frontmatter.id.cmp(&b.frontmatter.id))
    });

    Ok(tasks)
}

/// Formats a task as one line, such as `ID Title (todo, priority 5, blocked)`.
///
/// Priority is left out when unset, and `blocked` is only for open tasks. If the list is sorted by a
/// date, the line ends with the day, such as `modified 2026-03-02`.
fn task_line(graph: &TaskGraph, task: &TaskNode, sorted_by: Option<ListSortField>) -> String {
    let frontmatter = &task.frontmatter;
    let mut details = frontmatter.status.to_string();
    if let Some(priority) = frontmatter.priority {
        details.push_str(&format!(", priority {priority}"));
    }
    if frontmatter.status.is_actionable() && !graph.is_ready(&frontmatter.id) {
        details.push_str(", blocked");
    }
    let (label, date) = match sorted_by {
        Some(ListSortField::CreatedAt) => ("created", frontmatter.created_at),
        Some(ListSortField::ModifiedAt) => ("modified", frontmatter.last_modified()),
        _ => ("", None),
    };
    if let Some(date) = date {
        details.push_str(&format!(", {label} {}", date.date_naive()));
    }
    format!(
        "{} {} ({details})",
        one_line(&frontmatter.id),
        one_line(&frontmatter.title)
    )
}

/// Prints tasks in the given order, as JSON or as one line of text each.
///
/// `with_body` only affects JSON, and `sorted_by` only affects text. See [`task_line`].
pub(super) fn emit_task_list(
    ctx: &RunContext,
    graph: &TaskGraph,
    tasks: Vec<&TaskNode>,
    with_body: bool,
    sorted_by: Option<ListSortField>,
) -> result::Result<(), StdoutError> {
    if ctx.json {
        let objects: Vec<TaskObject> = tasks
            .into_iter()
            .map(|n| {
                let mut object = TaskObject::from_node(n, graph, &ctx.current_dir);
                if !with_body {
                    object.body = None;
                }
                object
            })
            .collect();
        stdout().write_json(&serde_json::json!({ "tasks": objects }))?;
    } else {
        let mut out = stdout();
        for task in tasks {
            writeln!(out, "{}", task_line(graph, task, sorted_by))?;
        }
    }
    Ok(())
}

/// List tasks using the default ordering, with optional filters.
///
/// # Errors
///
/// Returns [`CliError::Usage`] if the sort field is invalid, and [`CliError::Runtime`] if the tasks
/// can't be loaded.
pub fn run_list(ctx: &RunContext, options: &ListOptions) -> CliResult<()> {
    let sort = options.sort.as_deref().map(SortSpec::parse).transpose()?;
    let graph = TaskGraph::load_from_dir(&ctx.tasks_dir).map_err(CliError::runtime)?;
    let tasks = filter_list_tasks(&graph, options);
    let mut tasks = sort_list_tasks(&graph, tasks, sort).map_err(CliError::runtime)?;
    if let Some(limit) = options.limit {
        tasks.truncate(limit);
    }
    let sorted_by = sort.map(|spec| spec.field);
    emit_task_list(ctx, &graph, tasks, options.with_body, sorted_by)?;
    Ok(())
}

/// Search tasks by case-insensitive substring across title and body.
///
/// `with_body` includes the bodies in JSON output.
///
/// # Errors
///
/// Returns [`CliError::Runtime`] if the tasks can't be loaded.
pub fn run_search(ctx: &RunContext, query: &str, with_body: bool) -> CliResult<()> {
    let graph = TaskGraph::load_from_dir(&ctx.tasks_dir).map_err(CliError::runtime)?;
    let needle = query.to_lowercase();

    let tasks: Vec<&TaskNode> = graph
        .nodes
        .values()
        .filter(|n| !n.frontmatter.status.is_closed())
        .filter(|n| {
            n.frontmatter.title.to_lowercase().contains(&needle)
                || n.body.to_lowercase().contains(&needle)
        })
        .collect();

    if tasks.is_empty() && !ctx.json {
        writeln!(
            stderr(),
            "No tasks found matching query '{}'",
            one_line(query)
        );
        return Ok(());
    }

    let tasks = graph.default_order(tasks).map_err(CliError::runtime)?;
    emit_task_list(ctx, &graph, tasks, with_body, None)?;
    Ok(())
}
