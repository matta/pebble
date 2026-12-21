use crate::cli_error::{CliError, CliResult};
use crate::commands::RunContext;
use crate::config::{InvalidIssuePrefix, UnknownConfigKey};
use crate::graph::loader::TaskDirScan;
use crate::graph::{TaskGraph, scan_tasks_dir};
use crate::models::{TaskNode, is_valid_id, is_valid_tag, suggest_tag};
use crate::output::{StdoutError, one_line, stderr, stdout};
use crate::task_io::{TaskLocation, classify_task_location, display_path_from, is_missing};
use eyre::{Result, eyre};
use serde::Serialize;
use std::collections::HashSet;
use std::fmt;
use std::result;

/// A standard error shape emitted by diagnostics checks (suitable for JSON).
/// Contains a human-readable message, an identifier for the file (if applicable),
/// an optional 1-based line number, and an optional machine-readable error code.
#[derive(Serialize)]
pub struct DiagnosticError {
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl fmt::Display for DiagnosticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{}: {}", self.file, line, self.message),
            None => write!(f, "{}: {}", self.file, self.message),
        }
    }
}

/// Represents the JSON payload containing diagnostics results.
/// Includes an overall health indicator, detected/parsed file counts, and individual findings.
#[derive(Serialize)]
pub struct DiagnosticsOutput {
    pub ok: bool,
    pub detected: usize,
    pub parsed: usize,
    pub errors: Vec<DiagnosticError>,
}

/// Internal result of running two-stage diagnostics over `tasks-dir`.
pub(crate) struct DiagnosticsReport {
    /// Number of task files found, whether or not they parsed. See [`TaskDirScan::detected`].
    pub detected: usize,
    /// Total detected task files that parsed cleanly.
    pub parsed: usize,
    /// All diagnostic findings collected.
    pub errors: Vec<DiagnosticError>,
}

/// Prints diagnostic findings to stderr in human-readable form.
pub(crate) fn print_diagnostics_stderr(errors: &[DiagnosticError]) {
    let mut out = stderr();
    writeln!(out, "Graph is unhealthy.");
    for err in errors {
        writeln!(out, "{}", one_line(err));
    }
    writeln!(out, "\nFound {} issue(s).", errors.len());
}

/// Executes a strict health check for `pebble check`.
///
/// Fails with exit code 1 if any file cannot be parsed or any contract finding is present.
///
/// # Errors
///
/// Returns an error if `tasks-dir` is something other than a directory, JSON serialization fails,
/// or any diagnostic finding is present.
pub fn run_check(ctx: &RunContext) -> CliResult<()> {
    let report = collect_diagnostics(ctx).map_err(CliError::runtime)?;
    let ok = report_diagnostics(ctx, report)?;

    if !ok {
        return Err(CliError::runtime(eyre!("Check failed: graph has issues.")));
    }

    Ok(())
}

/// Reports diagnostic results to the user based on the requested output format.
fn report_diagnostics(
    ctx: &RunContext,
    report: DiagnosticsReport,
) -> result::Result<bool, StdoutError> {
    let ok = report.errors.is_empty() && report.detected == report.parsed;

    if ctx.json {
        let out = DiagnosticsOutput {
            ok,
            detected: report.detected,
            parsed: report.parsed,
            errors: report.errors,
        };
        stdout().write_json(&out)?;
    } else if ok {
        writeln!(
            stdout(),
            "Checked {} task files. No problems found.",
            report.detected
        )?;
    } else {
        print_diagnostics_stderr(&report.errors);
    }

    Ok(ok)
}

fn unknown_config_key_diagnostic(ctx: &RunContext, unknown: &UnknownConfigKey) -> DiagnosticError {
    // A path from `--config` may be relative.
    let file = ctx.current_dir.join(&unknown.file);
    DiagnosticError {
        file: display_path_from(&ctx.current_dir, &file),
        line: Some(unknown.line),
        message: format!("Unknown config key: '{}'", unknown.key),
        code: Some("unknown_config_key".to_string()),
    }
}

fn invalid_issue_prefix_diagnostic(
    ctx: &RunContext,
    invalid: &InvalidIssuePrefix,
) -> DiagnosticError {
    // A path from `--config` may be relative.
    let file = ctx.current_dir.join(&invalid.file);
    DiagnosticError {
        file: display_path_from(&ctx.current_dir, &file),
        line: Some(invalid.line),
        message: format!(
            "Invalid 'issue-prefix': '{}' (must start with an ASCII letter or digit and contain only ASCII letters, digits, and '-')",
            invalid.value
        ),
        code: Some("invalid_issue_prefix".to_string()),
    }
}

/// Collects diagnostic findings for the config file, a missing `tasks-dir` and, in two stages, across `tasks-dir`.
///
/// Stage 1 scans and parses every `*.md` file and validates per-file schema, location, and
/// duplicate-ID invariants. If any file fails to load or parse in Stage 1, Stage 2 (dangling
/// `needs` and dependency cycles) is skipped to avoid cascading false reports.
///
/// # Errors
///
/// Returns an error if `tasks-dir` is something other than a directory.
pub(crate) fn collect_diagnostics(ctx: &RunContext) -> Result<DiagnosticsReport> {
    let scan = scan_tasks_dir(ctx.tasks_dir())?;
    let detected = scan.detected;
    let parsed = scan.parsed;
    let mut errors: Vec<DiagnosticError> = ctx
        .unknown_config_keys
        .iter()
        .map(|unknown| unknown_config_key_diagnostic(ctx, unknown))
        .collect();
    if let Some(invalid) = &ctx.invalid_issue_prefix {
        errors.push(invalid_issue_prefix_diagnostic(ctx, invalid));
    }
    if is_missing(ctx.tasks_dir()) {
        errors.push(DiagnosticError {
            file: display_path_from(&ctx.current_dir, ctx.tasks_dir()),
            line: None,
            message: format!("Tasks directory does not exist. {}", ctx.init_hint()),
            code: Some("missing_tasks_dir".to_string()),
        });
    }

    collect_stage1_diagnostics(&scan, ctx, &mut errors);

    if scan.errors.is_empty() && detected == parsed {
        collect_stage2_diagnostics(&scan, ctx, &mut errors);
    }

    sort_diagnostics(&mut errors);

    Ok(DiagnosticsReport {
        detected,
        parsed,
        errors,
    })
}

/// Collects Stage 1 findings: load/parse errors, duplicate IDs, and per-node schema/location checks.
fn collect_stage1_diagnostics(
    scan: &TaskDirScan,
    ctx: &RunContext,
    errors: &mut Vec<DiagnosticError>,
) {
    for err in &scan.errors {
        errors.push(DiagnosticError {
            file: display_path_from(&ctx.current_dir, &err.path),
            line: err.line,
            message: err.message.clone(),
            code: Some(err.code.clone()),
        });
    }

    for (id, copies) in &scan.duplicates {
        for copy in copies {
            errors.push(DiagnosticError {
                file: display_path_from(&ctx.current_dir, &copy.path),
                line: None,
                message: format!("Duplicate task ID found: '{id}'"),
                code: Some("duplicate_id".to_string()),
            });
        }
    }

    for node in scan.all_parsed_nodes() {
        check_node_stage1_diagnostics(node, ctx, errors);
    }
}

/// Collects Stage 2 findings: dangling `needs` and dependency cycles (including duplicate-ID nodes).
fn collect_stage2_diagnostics(
    scan: &TaskDirScan,
    ctx: &RunContext,
    errors: &mut Vec<DiagnosticError>,
) {
    let known_ids: HashSet<String> = scan
        .unique_nodes
        .keys()
        .chain(scan.duplicates.keys())
        .cloned()
        .collect();

    for node in scan.all_parsed_nodes() {
        let rel_path = display_path_from(&ctx.current_dir, &node.path);
        for need in &node.frontmatter.needs {
            if !known_ids.contains(need) {
                errors.push(DiagnosticError {
                    file: rel_path.clone(),
                    line: None,
                    message: format!("Dangling reference in 'needs': '{need}' not found"),
                    code: Some("dangling_need".to_string()),
                });
            }
        }
    }

    check_dependency_cycles(scan, ctx, errors);
}

/// Sorts diagnostic findings deterministically by file, line, code, and message.
fn sort_diagnostics(errors: &mut [DiagnosticError]) {
    errors.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then(a.line.cmp(&b.line))
            .then(a.code.cmp(&b.code))
            .then(a.message.cmp(&b.message))
    });
}

/// Validates per-node Stage 1 invariants (location, required `created_at`, tags, and unknown keys).
fn check_node_stage1_diagnostics(
    node: &TaskNode,
    ctx: &RunContext,
    errors: &mut Vec<DiagnosticError>,
) {
    let rel_path = display_path_from(&ctx.current_dir, &node.path);

    let location = classify_task_location(ctx.tasks_dir(), &node.path);
    if location == TaskLocation::Archive && node.frontmatter.status.is_actionable() {
        errors.push(DiagnosticError {
            file: rel_path.clone(),
            line: None,
            message: "Actionable task located in 'archive/' directory".to_string(),
            code: Some("actionable_in_archive".to_string()),
        });
    } else if location == TaskLocation::Outside {
        errors.push(DiagnosticError {
            file: rel_path.clone(),
            line: None,
            message: "Task file is outside 'active/' and 'archive/' directories".to_string(),
            code: Some("misplaced_task".to_string()),
        });
    }

    if !is_valid_id(&node.frontmatter.id) {
        errors.push(DiagnosticError {
            file: rel_path.clone(),
            line: None,
            message: format!(
                "Invalid task ID: '{}' (must start with an ASCII letter or digit and contain only ASCII letters, digits, '-', and '_')",
                node.frontmatter.id
            ),
            code: Some("invalid_id".to_string()),
        });
    }

    if node.frontmatter.created_at.is_none() {
        errors.push(DiagnosticError {
            file: rel_path.clone(),
            line: None,
            message: "Missing required frontmatter key: 'created_at'".to_string(),
            code: Some("missing_created_at".to_string()),
        });
    }

    for tag in &node.frontmatter.tags {
        if !is_valid_tag(tag) {
            let message = match suggest_tag(tag) {
                Some(suggested) => format!("Invalid tag: '{tag}' (try '{suggested}')"),
                None => format!("Invalid tag: '{tag}'"),
            };
            errors.push(DiagnosticError {
                file: rel_path.clone(),
                line: None,
                message,
                code: Some("invalid_tag".to_string()),
            });
        }
    }

    for key in node.frontmatter.extra.keys() {
        errors.push(DiagnosticError {
            file: rel_path.clone(),
            line: None,
            message: format!("Unknown frontmatter key: '{key}'"),
            code: Some("unknown_key".to_string()),
        });
    }
}

/// Detects dependency cycles across all parsed nodes (including duplicate-ID copies).
fn check_dependency_cycles(
    scan: &TaskDirScan,
    ctx: &RunContext,
    errors: &mut Vec<DiagnosticError>,
) {
    let scc_data = TaskGraph::compute_sccs_for_nodes(scan.all_parsed_nodes());
    for scc in &scc_data.sccs {
        if scc_data.is_cycle(scc) {
            let mut cycle_ids = scc.clone();
            cycle_ids.sort();
            let message = format!("Dependency cycle detected: {}", cycle_ids.join(", "));

            for id in scc {
                if let Some(node) = scan.unique_nodes.get(id) {
                    errors.push(DiagnosticError {
                        file: display_path_from(&ctx.current_dir, &node.path),
                        line: None,
                        message: message.clone(),
                        code: Some("dependency_cycle".to_string()),
                    });
                }
                if let Some(copies) = scan.duplicates.get(id) {
                    for copy in copies {
                        errors.push(DiagnosticError {
                            file: display_path_from(&ctx.current_dir, &copy.path),
                            line: None,
                            message: message.clone(),
                            code: Some("dependency_cycle".to_string()),
                        });
                    }
                }
            }
        }
    }
}
