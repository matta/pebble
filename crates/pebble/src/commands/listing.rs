use crate::cli::{ListSortField, SortSpec};
use crate::cli_error::{CliError, CliResult};
use crate::graph::TaskGraph;
use crate::models::{ClosedStatus, LiveStatus, Priority, TaskNode, TaskStatus};
use crate::render::{CommandOutcome, CommandOutput, EmptyListNotice};
use eyre::Result;
use std::cmp::Ordering;
use std::collections::HashSet;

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
    /// Explicit sort specification (prefix field with '-' for descending).
    pub sort: Option<SortSpec>,
    /// Include task bodies in JSON output.
    pub with_body: bool,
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
                // Sort an unset priority as 100, after every real one. A descending sort puts it first.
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

/// Builds owned [`TaskObject`] views for the given task nodes, omitting `body` unless `with_body`
/// is set.
pub(super) fn build_task_objects(
    ctx: &RunContext,
    graph: &TaskGraph,
    tasks: Vec<&TaskNode>,
    with_body: bool,
) -> Vec<TaskObject> {
    tasks
        .into_iter()
        .map(|node| {
            let mut object = TaskObject::from_node(node, graph, &ctx.current_dir);
            if !with_body {
                object.body = None;
            }
            object
        })
        .collect()
}

/// List tasks using the default ordering, with optional filters.
///
/// # Errors
///
/// Returns [`CliError::Runtime`] if the tasks can't be loaded.
pub fn run_list(ctx: &RunContext, options: &ListOptions) -> CliResult<CommandOutcome> {
    let sort = options.sort;
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let tasks = filter_list_tasks(&graph, options);
    let mut tasks = sort_list_tasks(&graph, tasks, sort).map_err(CliError::runtime)?;
    if let Some(limit) = options.limit {
        tasks.truncate(limit);
    }
    let sorted_by = sort.map(|spec| spec.field);
    let tasks = build_task_objects(ctx, &graph, tasks, options.with_body);
    Ok(CommandOutcome::Ok(CommandOutput::TaskList {
        tasks,
        sorted_by,
        empty_notice: None,
    }))
}

/// Search tasks by case-insensitive substring across title and body.
///
/// `with_body` includes the bodies in JSON output.
///
/// # Errors
///
/// Returns [`CliError::Runtime`] if the tasks can't be loaded.
pub fn run_search(ctx: &RunContext, query: &str, with_body: bool) -> CliResult<CommandOutcome> {
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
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

    let empty_notice = tasks
        .is_empty()
        .then(|| EmptyListNotice::NoSearchMatches(query.to_string()));
    let tasks = graph.default_order(tasks).map_err(CliError::runtime)?;
    let tasks = build_task_objects(ctx, &graph, tasks, with_body);
    Ok(CommandOutcome::Ok(CommandOutput::TaskList {
        tasks,
        sorted_by: None,
        empty_notice,
    }))
}
