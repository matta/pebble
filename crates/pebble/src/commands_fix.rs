use crate::cli_error::{CliError, CliResult};
use crate::commands::RunContext;
use crate::commands_diagnostics::collect_diagnostics;
use crate::graph::scan_tasks_dir;
use crate::models::TaskNode;
use crate::render::{CheckFixOutput, CommandOutcome, CommandOutput};
use crate::task_io::current_task_time;
use crate::task_write::{TaskEdit, apply};

/// Executes repair behavior for `pebble check --fix`.
///
/// Refuses to mutate unparseable files or ambiguous duplicate-ID copies, applies deterministic
/// repairs to unambiguous valid tasks, and returns [`CommandOutcome::FailedWithOutput`] if any
/// findings remain.
///
/// # Errors
///
/// Returns an error if `tasks-dir` is something other than a directory or writing a repaired file
/// fails.
pub fn run_fix(ctx: &RunContext) -> CliResult<CommandOutcome> {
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
    let output = CommandOutput::CheckFix(CheckFixOutput {
        ok,
        detected: report.detected,
        parsed: report.parsed,
        fixed_tasks: modified_ids,
        errors: report.errors,
    });

    if ok {
        Ok(CommandOutcome::Ok(output))
    } else {
        Ok(CommandOutcome::FailedWithOutput {
            output,
            failure: "Check --fix failed: unresolved findings remain.",
        })
    }
}

/// Returns `node` with deterministic repairs (a missing `created_at` backfilled), or `None` if it needs none.
fn repair_node(mut node: TaskNode) -> Option<TaskNode> {
    if node.frontmatter.created_at.is_some() {
        return None;
    }
    let backfilled = [node.frontmatter.modified_at, node.frontmatter.resolved_at]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or_else(current_task_time);
    node.frontmatter.created_at = Some(backfilled);
    Some(node)
}

#[cfg(test)]
mod tests {
    use super::repair_node;
    use crate::models::{TaskFrontmatter, TaskNode, TaskStatus};
    use chrono::{DateTime, Utc};
    use eyre::{OptionExt, Result};
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    fn ts(rfc3339: &str) -> Result<DateTime<Utc>> {
        Ok(DateTime::parse_from_rfc3339(rfc3339)?.with_timezone(&Utc))
    }

    fn make_node(
        created_at: Option<DateTime<Utc>>,
        modified_at: Option<DateTime<Utc>>,
        resolved_at: Option<DateTime<Utc>>,
    ) -> TaskNode {
        TaskNode::new(
            PathBuf::from("tasks/active/test.md"),
            TaskFrontmatter {
                id: "PROJ-1".to_string(),
                title: "Test task".to_string(),
                status: TaskStatus::todo(),
                priority: None,
                created_at,
                modified_at,
                resolved_at,
                needs: BTreeSet::new(),
                tags: BTreeSet::new(),
                extra: BTreeMap::new(),
            },
            String::new(),
        )
    }

    #[test]
    fn repair_node_skips_task_with_created_at() -> Result<()> {
        let created = ts("2026-01-01T00:00:00Z")?;
        let node = make_node(Some(created), Some(ts("2026-02-01T00:00:00Z")?), None);
        assert!(repair_node(node).is_none());
        Ok(())
    }

    #[test]
    fn repair_node_uses_modified_at_when_only_modified_at_is_set() -> Result<()> {
        let modified = ts("2026-03-02T00:00:00Z")?;
        let repaired = repair_node(make_node(None, Some(modified), None))
            .ok_or_eyre("missing created_at should be repaired")?;
        assert_eq!(repaired.frontmatter.created_at, Some(modified));
        assert_eq!(repaired.frontmatter.modified_at, Some(modified));
        Ok(())
    }

    #[test]
    fn repair_node_uses_resolved_at_when_only_resolved_at_is_set() -> Result<()> {
        let resolved = ts("2026-03-05T12:00:00Z")?;
        let repaired = repair_node(make_node(None, None, Some(resolved)))
            .ok_or_eyre("missing created_at should be repaired")?;
        assert_eq!(repaired.frontmatter.created_at, Some(resolved));
        assert_eq!(repaired.frontmatter.resolved_at, Some(resolved));
        Ok(())
    }

    #[test]
    fn repair_node_uses_earlier_of_modified_at_and_resolved_at() -> Result<()> {
        let earlier = ts("2026-03-02T00:00:00Z")?;
        let later = ts("2026-03-10T00:00:00Z")?;

        let mod_first = repair_node(make_node(None, Some(earlier), Some(later)))
            .ok_or_eyre("missing created_at should be repaired")?;
        assert_eq!(mod_first.frontmatter.created_at, Some(earlier));

        let res_first = repair_node(make_node(None, Some(later), Some(earlier)))
            .ok_or_eyre("missing created_at should be repaired")?;
        assert_eq!(res_first.frontmatter.created_at, Some(earlier));
        Ok(())
    }

    #[test]
    fn repair_node_falls_back_to_current_time_when_neither_timestamp_is_set() -> Result<()> {
        let before = Utc::now();
        let repaired = repair_node(make_node(None, None, None))
            .ok_or_eyre("missing created_at should be repaired")?;
        let after = Utc::now();
        let created = repaired
            .frontmatter
            .created_at
            .ok_or_eyre("created_at should be populated")?;
        assert!(
            created >= before && created <= after,
            "expected created_at {created} to fall within [{before}, {after}]"
        );
        Ok(())
    }
}
