use crate::cli_error::{CliError, CliResult};
use crate::commands::RunContext;
use crate::config::archive_threshold;
use crate::graph::TaskGraph;
use crate::models::TaskNode;
use crate::output::{StdoutError, one_line, stderr, stdout};
use crate::task_io::{archive_dir, create_task_dir, display_path_from, is_archived_path};
use crate::task_write::move_file;
use std::path::PathBuf;
use std::result;

/// Moves completed and canceled tasks into `<tasks-dir>/archive/` once they were resolved at least
/// `archive-threshold-days` ago.
///
/// Prints the tasks that moved: as a JSON object `{ "archived": [...] }` on stdout if `ctx.json` is
/// set, otherwise as a line for each on stderr.
///
/// # Errors
///
/// Stops at the first task that can't be moved. The ones before it stay archived, and are still
/// printed.
pub fn run_archive(ctx: &RunContext) -> CliResult<()> {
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

    // Print only after moving, so that a closed stdout can't stop the command halfway.
    let mut archived = Vec::new();
    let moved = eligible.into_iter().try_for_each(|node| {
        let new_path = move_file(&node.path, &archive_dir).map_err(CliError::runtime)?;
        archived.push((node.frontmatter.id.as_str(), new_path));
        Ok(())
    });
    let printed = print_archived(ctx, &archived).map_err(CliError::from);
    // If both failed, the failed move is the one to report.
    moved.and(printed)
}

/// Prints the ID and new path of each archived task.
fn print_archived(
    ctx: &RunContext,
    archived: &[(&str, PathBuf)],
) -> result::Result<(), StdoutError> {
    if ctx.json {
        let archived: Vec<_> = archived
            .iter()
            .map(|(id, new_path)| {
                serde_json::json!({
                    "id": id,
                    "moved_to": display_path_from(&ctx.current_dir, new_path)
                })
            })
            .collect();
        return stdout().write_json(&serde_json::json!({ "archived": archived }));
    }
    for (id, _) in archived {
        writeln!(stderr(), "Archived {}", one_line(id));
    }
    Ok(())
}
