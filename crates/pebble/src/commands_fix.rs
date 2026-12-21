use crate::cli_error::{CliError, CliResult};
use crate::commands::RunContext;
use crate::commands_diagnostics::{collect_diagnostics, print_diagnostics_stderr};
use crate::graph::scan_tasks_dir;
use crate::models::TaskNode;
use crate::output::stdout;
use crate::task_io::current_task_time;
use crate::task_write::{TaskEdit, apply};
use eyre::eyre;

/// Executes repair behavior for `pebble check --fix`.
///
/// Refuses to mutate unparseable files or ambiguous duplicate-ID copies, applies deterministic
/// repairs to unambiguous valid tasks, and fails if any findings remain.
///
/// # Errors
///
/// Returns an error if `tasks-dir` is something other than a directory, writing a repaired file fails,
/// or any unresolved diagnostic findings remain after repairs.
pub fn run_fix(ctx: &RunContext) -> CliResult<()> {
    let scan = scan_tasks_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let edits = scan
        .unique_nodes
        .into_values()
        .filter_map(repair_node)
        .map(|node| TaskEdit::Replace { node })
        .collect();
    let mut modified_ids: Vec<String> = apply(edits)
        .map_err(CliError::runtime)?
        .into_iter()
        .map(|node| node.frontmatter.id)
        .collect();
    modified_ids.sort();

    let report = collect_diagnostics(ctx).map_err(CliError::runtime)?;
    let ok = report.errors.is_empty() && report.detected == report.parsed;

    if !ok {
        print_diagnostics_stderr(&report.errors);
    }

    if ctx.json {
        stdout().write_json(&serde_json::json!({
            "ok": ok,
            "detected": report.detected,
            "parsed": report.parsed,
            "fixed_tasks": modified_ids,
            "errors": report.errors,
        }))?;
    } else if modified_ids.is_empty() {
        writeln!(stdout(), "No repairs needed.")?;
    } else {
        writeln!(stdout(), "Fixed {} task(s).", modified_ids.len())?;
    }

    if ok {
        Ok(())
    } else {
        Err(CliError::runtime(eyre!(
            "Check --fix failed: unresolved findings remain."
        )))
    }
}

/// Returns `node` with deterministic repairs (a missing `created_at` backfilled), or `None` if it needs none.
fn repair_node(mut node: TaskNode) -> Option<TaskNode> {
    if node.frontmatter.created_at.is_some() {
        return None;
    }
    node.frontmatter.created_at = Some(current_task_time());
    Some(node)
}
