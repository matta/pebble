use crate::cli_error::{CliError, CliResult};
use crate::commands::RunContext;
use crate::config::archive_threshold;
use crate::graph::TaskGraph;
use crate::models::TaskNode;
use crate::render::{ArchivedTask, CommandOutcome, CommandOutput};
use crate::task_io::{archive_dir, create_task_dir, display_path_from, is_archived_path};
use crate::task_write::move_file;

/// Moves completed and canceled tasks into `<tasks-dir>/archive/` once they were resolved at least
/// `archive-threshold-days` ago.
///
/// # Errors
///
/// Stops at the first task that can't be moved. Tasks moved before the failure stay archived and
/// are returned in [`CliError::PartialArchive`] so the caller can still render them before
/// reporting the move failure.
pub fn run_archive(ctx: &RunContext) -> CliResult<CommandOutcome> {
    let graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let archive_dir = archive_dir(ctx.tasks_dir());

    let now = chrono::Utc::now();
    let threshold_days =
        archive_threshold(ctx.config.archive_threshold_days).map_err(CliError::runtime)?;

    let mut eligible: Vec<&TaskNode> = graph
        .nodes
        .values()
        .filter(|node| {
            !is_archived_path(ctx.tasks_dir(), &node.path)
                && node.frontmatter.status.is_closed()
                && node.frontmatter.resolved_at.is_some_and(|resolved_at| {
                    now.signed_duration_since(resolved_at) >= threshold_days
                })
        })
        .collect();
    eligible.sort_by(|a, b| a.frontmatter.id.cmp(&b.frontmatter.id));

    if !eligible.is_empty() {
        create_task_dir(&archive_dir).map_err(CliError::runtime)?;
    }

    let mut archived = Vec::new();
    for node in eligible {
        match move_file(&node.path, &archive_dir) {
            Ok(new_path) => archived.push(ArchivedTask {
                id: node.frontmatter.id.clone(),
                moved_to: display_path_from(&ctx.current_dir, &new_path),
            }),
            Err(cause) => return Err(CliError::partial_archive(archived, cause)),
        }
    }

    Ok(CommandOutcome::Ok(CommandOutput::ArchivedTasks(archived)))
}
