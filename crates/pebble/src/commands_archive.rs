use crate::commands::{RunContext, emit_json};
use crate::graph::TaskGraph;
use crate::models::TaskNode;
use crate::task_io::{archive_dir, is_archived_path, next_available_destination_path};
use color_eyre::eyre::Result;
use std::fs;

/// Moves non-archived completed or canceled tasks older than the configured threshold into `<tasks-dir>/archive/`.
///
/// Reads the graph from the configured tasks directory, skips tasks already under `archive/`,
/// and moves any eligible task whose `resolved_at` timestamp is at least the configured threshold
/// in the past. Creates `<tasks-dir>/archive/` lazily only when at least one task is archived,
/// making repeated invocations idempotent.
///
/// Outputs a JSON object `{ "archived": [...] }` when `ctx.json` is set; otherwise prints each
/// archived task ID to `stderr`.
pub fn run_archive(ctx: &RunContext) -> Result<()> {
    let graph = TaskGraph::load_from_dir(&ctx.tasks_dir)?;
    let archive_dir = archive_dir(&ctx.tasks_dir);

    let now = chrono::Utc::now();
    let threshold_days = chrono::Duration::days(ctx.config.archive_threshold_days);

    let mut eligible: Vec<&TaskNode> = graph
        .nodes
        .values()
        .filter(|node| {
            !is_archived_path(&ctx.tasks_dir, &node.path)
                && node.frontmatter.status.is_closed()
                && node.frontmatter.resolved_at.is_some_and(|resolved_at| {
                    now.signed_duration_since(resolved_at) >= threshold_days
                })
        })
        .collect();
    eligible.sort_by(|a, b| a.frontmatter.id.cmp(&b.frontmatter.id));

    let mut archived = vec![];
    let mut created_archive_dir = false;

    for node in eligible {
        if !created_archive_dir {
            fs::create_dir_all(&archive_dir)?;
            created_archive_dir = true;
        }

        let new_path = next_available_destination_path(&archive_dir, &node.path, |p| p.exists())?;
        fs::rename(&node.path, &new_path)?;

        if ctx.json {
            archived.push(serde_json::json!({
                "id": node.frontmatter.id,
                "moved_to": new_path.strip_prefix(&ctx.tasks_dir).unwrap_or(&new_path).display().to_string()
            }));
        } else {
            eprintln!("Archived {}", node.frontmatter.id);
        }
    }

    if ctx.json {
        emit_json(&serde_json::json!({ "archived": archived }))?;
    }

    Ok(())
}
