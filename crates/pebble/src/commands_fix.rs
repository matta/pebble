use crate::commands::RunContext;
use crate::commands_diagnostics::{collect_diagnostics, print_diagnostics_stderr};
use crate::graph::scan_tasks_dir;
use crate::models::TaskNode;
use crate::task_io::current_task_time;
use color_eyre::eyre::{Result, eyre};
use std::fs;

/// Executes repair behavior for `pebble check --fix`.
///
/// Refuses to mutate unparseable files or ambiguous duplicate-ID copies, applies deterministic
/// repairs to unambiguous valid tasks, and fails if any findings remain.
pub fn run_fix(ctx: &RunContext) -> Result<()> {
    let mut scan = scan_tasks_dir(&ctx.tasks_dir)?;
    let mut modified_ids = Vec::new();

    for (id, node) in scan.unique_nodes.iter_mut() {
        if repair_node(node)? && !modified_ids.contains(id) {
            modified_ids.push(id.clone());
        }
    }

    modified_ids.sort();

    let report = collect_diagnostics(ctx)?;
    let ok = report.errors.is_empty() && report.detected == report.parsed;

    if !ok {
        print_diagnostics_stderr(&report.errors);
    }

    if ctx.json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "ok": ok,
                "detected": report.detected,
                "parsed": report.parsed,
                "fixed_tasks": modified_ids,
                "errors": report.errors,
            }))?
        );
    } else if modified_ids.is_empty() {
        println!("No repairs needed.");
    } else {
        println!("Fixed {} task(s).", modified_ids.len());
    }

    if ok {
        Ok(())
    } else {
        Err(eyre!("Check --fix failed: unresolved findings remain."))
    }
}

/// Applies deterministic repairs (missing `created_at` and Step 1 canonical normalization) to `node`.
fn repair_node(node: &mut TaskNode) -> Result<bool> {
    let mut modified = false;

    if node.frontmatter.created_at.is_none() {
        node.frontmatter.created_at = Some(current_task_time());
        modified = true;
    }

    if let Ok(disk_content) = fs::read_to_string(&node.path)
        && let Ok(canonical_content) = node.get_content_for_disk()
        && disk_content != canonical_content
    {
        modified = true;
    }

    if modified {
        node.write_to_disk()?;
    }

    Ok(modified)
}
