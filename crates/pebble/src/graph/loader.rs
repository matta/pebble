use crate::models::TaskNode;
use crate::output::one_line;
use crate::parser::parse_task_file_detailed;
use crate::task_io::{is_directory, is_missing};
use anyhow::{Context, Error, Result, anyhow};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A per-path I/O or parse error collected while scanning `tasks-dir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TaskLoadError {
    /// Path of the file or directory that failed to load.
    pub path: PathBuf,
    /// 1-based line number within the file, when known.
    pub line: Option<usize>,
    /// Human-readable error message.
    pub message: String,
    /// Machine-readable diagnostic error code.
    pub code: String,
}

/// Complete scan result of `tasks-dir`, preserving both parsed tasks and load errors.
#[derive(Debug, Default)]
pub(crate) struct TaskDirScan {
    /// Number of task files found, whether or not they parsed. `check` reports this as the number
    /// of files it checked.
    ///
    /// A task file has a `.md` extension in any letter case, and a name that doesn't start with a
    /// dot. Directories don't count, whatever their name. Each task file that didn't parse has an entry in `errors`.
    pub detected: usize,
    /// Number of `detected` task files that parsed cleanly (including duplicate-ID copies).
    pub parsed: usize,
    /// Unique-ID parsed task nodes keyed by task ID.
    pub unique_nodes: BTreeMap<String, TaskNode>,
    /// Duplicate task IDs mapped to all parsed copies, sorted by file path.
    pub duplicates: BTreeMap<String, Vec<TaskNode>>,
    /// Per-file and per-directory errors collected during scanning and parsing.
    pub errors: Vec<TaskLoadError>,
}

impl TaskDirScan {
    /// Iterates over every parsed task node, including all copies of duplicate IDs.
    pub(crate) fn all_parsed_nodes(&self) -> impl Iterator<Item = &TaskNode> {
        self.unique_nodes
            .values()
            .chain(self.duplicates.values().flat_map(|copies| copies.iter()))
    }
}

/// Returns `true` when `path` has a `.md` extension in any ASCII letter case.
fn is_markdown_task_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

/// Returns `true` when the last component of `path` starts with a dot.
fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

/// Loads and parses a single detected `.md` file, updating `parsed_nodes` or `errors`.
fn load_markdown_file(
    path: PathBuf,
    parsed_nodes: &mut Vec<TaskNode>,
    errors: &mut Vec<TaskLoadError>,
) {
    match fs::read_to_string(&path) {
        Ok(content) => match parse_task_file_detailed(&path, &content) {
            Ok(node) => parsed_nodes.push(node),
            Err(err) => errors.push(TaskLoadError {
                path,
                line: err.line,
                message: err.message,
                code: err.code,
            }),
        },
        Err(err) => errors.push(TaskLoadError {
            path,
            line: None,
            message: format!("Failed to read task file: {err}"),
            code: "unreadable_file".to_string(),
        }),
    }
}

/// Loads the entry at `path` if it is a task file, or scans it if it is a directory.
///
/// Adds one to `detected` for each task file, as [`TaskDirScan::detected`] defines it.
///
/// Symlinks are never followed, so a scan can't loop. One that is named like a task file is an
/// error, because a task would be missing. Anything else that isn't a task file is ignored.
fn visit_dir_entry(
    path: PathBuf,
    detected: &mut usize,
    parsed_nodes: &mut Vec<TaskNode>,
    errors: &mut Vec<TaskLoadError>,
) {
    if is_hidden(&path) {
        return;
    }

    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(err) => {
            if is_markdown_task_path(&path) {
                *detected += 1;
                errors.push(TaskLoadError {
                    path,
                    line: None,
                    message: format!("Failed to inspect task file: {err}"),
                    code: "unreadable_file".to_string(),
                });
            }
            return;
        }
    };

    if meta.is_dir() {
        scan_dir_recursive(&path, detected, parsed_nodes, errors);
        return;
    }

    if !is_markdown_task_path(&path) {
        return;
    }

    *detected += 1;
    if meta.is_symlink() {
        errors.push(TaskLoadError {
            path,
            line: None,
            message: "A task file can't be a symlink".to_string(),
            code: "symlink".to_string(),
        });
        return;
    }
    load_markdown_file(path, parsed_nodes, errors);
}

/// Recursively scans `dir` in deterministic path order, collecting all task files and errors.
fn scan_dir_recursive(
    dir: &Path,
    detected: &mut usize,
    parsed_nodes: &mut Vec<TaskNode>,
    errors: &mut Vec<TaskLoadError>,
) {
    let read_dir = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(err) => {
            errors.push(TaskLoadError {
                path: dir.to_path_buf(),
                line: None,
                message: format!("Failed to read directory: {err}"),
                code: "unreadable_directory".to_string(),
            });
            return;
        }
    };

    let mut paths = Vec::new();
    for entry_res in read_dir {
        match entry_res {
            Ok(entry) => paths.push(entry.path()),
            Err(err) => errors.push(TaskLoadError {
                path: dir.to_path_buf(),
                line: None,
                message: format!("Failed to read directory entry: {err}"),
                code: "unreadable_directory".to_string(),
            }),
        }
    }
    paths.sort();

    for path in paths {
        visit_dir_entry(path, detected, parsed_nodes, errors);
    }
}

/// Scans `tasks_dir` recursively and parses every `*.md` file without silently skipping failures.
///
/// A missing `tasks_dir` holds no tasks, because git doesn't keep empty directories.
///
/// `tasks_dir` may itself be hidden or a symlink. The rules for those cover only what is in it.
///
/// # Errors
///
/// Returns an error if `tasks_dir` is something other than a directory or can't be looked up.
/// Per-file and subdirectory read/parse failures are returned inside [`TaskDirScan::errors`].
pub(crate) fn scan_tasks_dir(tasks_dir: &Path) -> Result<TaskDirScan> {
    if is_missing(tasks_dir) {
        return Ok(TaskDirScan::default());
    }
    let is_dir = is_directory(tasks_dir).with_context(|| {
        format!(
            "Can't access tasks path '{}'",
            one_line(tasks_dir.display())
        )
    })?;
    if !is_dir {
        return Err(anyhow!(
            "Tasks path '{}' is not a directory.",
            tasks_dir.display()
        ));
    }

    let mut detected = 0usize;
    let mut parsed_nodes = Vec::new();
    let mut errors = Vec::new();
    scan_dir_recursive(tasks_dir, &mut detected, &mut parsed_nodes, &mut errors);

    let parsed = parsed_nodes.len();
    let mut grouped: BTreeMap<String, Vec<TaskNode>> = BTreeMap::new();
    for node in parsed_nodes {
        grouped
            .entry(node.frontmatter.id.clone())
            .or_default()
            .push(node);
    }

    let mut unique_nodes = BTreeMap::new();
    let mut duplicates = BTreeMap::new();

    for (id, mut copies) in grouped {
        if copies.len() > 1 {
            copies.sort_by(|a, b| a.path.cmp(&b.path));
            duplicates.insert(id, copies);
        } else if let Some(node) = copies.pop() {
            unique_nodes.insert(id, node);
        }
    }

    Ok(TaskDirScan {
        detected,
        parsed,
        unique_nodes,
        duplicates,
        errors,
    })
}

/// Formats a concise fail-closed error summary for non-`check` commands when scanning found errors
/// or duplicate IDs.
pub(crate) fn format_load_failure(scan: &TaskDirScan) -> Error {
    let mut lines = Vec::new();
    for err in &scan.errors {
        match err.line {
            Some(line) => lines.push(format!("{}:{}: {}", err.path.display(), line, err.message)),
            None => lines.push(format!("{}: {}", err.path.display(), err.message)),
        }
    }
    for (id, copies) in &scan.duplicates {
        let paths: Vec<String> = copies
            .iter()
            .map(|node| node.path.display().to_string())
            .collect();
        lines.push(format!(
            "Duplicate task ID '{}' found in files: {}",
            id,
            paths.join(", ")
        ));
    }
    let lines: Vec<String> = lines.iter().map(one_line).collect();
    anyhow!("Failed to load task files:\n{}", lines.join("\n"))
}
