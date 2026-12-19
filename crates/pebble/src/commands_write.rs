use crate::commands::{
    RunContext, TaskObject, emit_json, read_stdin_if_dash, validate_task_references,
};
use crate::config::{Config, validate_tasks_dir};
use crate::graph::TaskGraph;
use crate::models::{NotFoundError, Priority, TaskNode, TaskStatus, UsageError};
use crate::task_io::{
    active_dir, current_task_time, is_archived_path, next_available_destination_path,
};
use crate::task_write::{StagedEdit, commit_all};
use color_eyre::eyre::{Result, eyre};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn path_to_lossy_json_string(path: &Path) -> String {
    path.as_os_str().to_string_lossy().into_owned()
}

/// Adds `source_node` to the `needs` of each add target and takes it out of each remove target.
///
/// A target in both lists is only removed from. Returns the staged edits of the targets that changed;
/// a change to `source_node` itself is left for the caller to write.
fn apply_reverse_update(
    graph: &mut TaskGraph,
    source_node: &mut TaskNode,
    add_targets: Vec<String>,
    remove_targets: Vec<String>,
) -> Result<Vec<StagedEdit>> {
    let source_id = source_node.frontmatter.id.clone();
    let mut staged = Vec::new();

    for target_id in add_targets {
        if remove_targets.contains(&target_id) {
            continue;
        }
        if target_id == source_id {
            if !source_node
                .frontmatter
                .needs
                .iter()
                .any(|need| need == &source_id)
            {
                source_node.frontmatter.needs.push(source_id.clone());
            }
            continue;
        }
        let mut target_node = graph
            .nodes
            .get(&target_id)
            .cloned()
            .unwrap_or_else(|| panic!("BUG: validated task ID should exist in graph"));
        if target_node
            .frontmatter
            .needs
            .iter()
            .any(|need| need == &source_id)
        {
            continue;
        }
        target_node.frontmatter.needs.push(source_id.clone());
        target_node.frontmatter.modified_at = Some(current_task_time());
        staged.push(StagedEdit::new(&target_node)?);
        graph.nodes.insert(target_id, target_node);
    }

    for target_id in remove_targets {
        if target_id == source_id {
            source_node
                .frontmatter
                .needs
                .retain(|need| need != &source_id);
            continue;
        }
        let mut target_node = graph
            .nodes
            .get(&target_id)
            .cloned()
            .unwrap_or_else(|| panic!("BUG: validated task ID should exist in graph"));
        let before_len = target_node.frontmatter.needs.len();
        target_node
            .frontmatter
            .needs
            .retain(|need| need != &source_id);
        if target_node.frontmatter.needs.len() == before_len {
            continue;
        }
        target_node.frontmatter.modified_at = Some(current_task_time());
        staged.push(StagedEdit::new(&target_node)?);
        graph.nodes.insert(target_id, target_node);
    }

    Ok(staged)
}

struct UpdateMutations {
    title: Option<String>,
    status: Option<TaskStatus>,
    priority: Option<Priority>,
    clear_priority: bool,
    body: Option<String>,
    append_body: Option<String>,
    add_tags: Vec<String>,
    remove_tags: Vec<String>,
    add_needs: Vec<String>,
    remove_needs: Vec<String>,
}

pub struct RunUpdateInput {
    pub id: String,
    pub title: Option<String>,
    pub status: Option<TaskStatus>,
    pub priority: Option<Priority>,
    pub clear_priority: bool,
    pub body: Option<String>,
    pub append_body: Option<String>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
    pub add_needs: Vec<String>,
    pub remove_needs: Vec<String>,
    pub blocks: Vec<String>,
    pub remove_blocks: Vec<String>,
}

fn apply_update_mutations(node: &mut TaskNode, mutations: UpdateMutations) -> Result<()> {
    if let Some(t) = mutations.title {
        node.frontmatter.title = t;
    }
    if let Some(new_status) = mutations.status {
        if !node.frontmatter.status.is_closed() && new_status.is_closed() {
            node.frontmatter.resolved_at = Some(current_task_time());
        } else if node.frontmatter.status.is_closed() && !new_status.is_closed() {
            node.frontmatter.resolved_at = None;
        }
        node.frontmatter.status = new_status;
    }
    if let Some(p) = mutations.priority {
        node.frontmatter.priority = Some(p);
    }
    if mutations.clear_priority {
        node.frontmatter.priority = None;
    }

    let mut existing_tags: HashSet<_> = node.frontmatter.tags.iter().cloned().collect();
    for t in mutations.add_tags {
        if existing_tags.insert(t.clone()) {
            node.frontmatter.tags.push(t);
        }
    }
    for t in mutations.remove_tags {
        node.frontmatter.tags.retain(|tag| tag != &t);
    }

    let mut existing_needs: HashSet<_> = node.frontmatter.needs.iter().cloned().collect();
    for d in mutations.add_needs {
        if existing_needs.insert(d.clone()) {
            node.frontmatter.needs.push(d);
        }
    }
    for d in mutations.remove_needs {
        node.frontmatter.needs.retain(|dep| dep != &d);
    }

    if let Some(b) = mutations.body {
        node.body = b;
        node.raw_body_suffix = None;
    }
    if let Some(a) = mutations.append_body {
        if node.body.trim().is_empty() {
            node.body = a;
        } else {
            node.body = node.body.trim_end().to_string();
            node.body.push_str("\n\n");
            node.body.push_str(&a);
        }
        node.raw_body_suffix = None;
    }

    Ok(())
}

pub fn run_init(
    current_dir: PathBuf,
    cli_dir_override: Option<PathBuf>,
    issue_prefix: Option<String>,
    json: bool,
) -> Result<()> {
    let pebble_dir = current_dir.join(".pebble");

    if pebble_dir.exists() {
        return Err(eyre!(
            "Project already initialized at {}",
            current_dir.display()
        ));
    }

    fs::create_dir_all(&pebble_dir)?;

    let prefix = issue_prefix.unwrap_or_else(|| Config::default().issue_prefix);
    let tasks_dir_path = if let Some(dir) = cli_dir_override {
        if let Err(e) = validate_tasks_dir(&dir) {
            return Err(UsageError(e.to_string()).into());
        }
        dir
    } else {
        Config::default().tasks_dir
    };

    let config_toml = format!(
        r#"issue-prefix = "{prefix}"
tasks-dir = "{tasks_dir_path}"
"#,
        tasks_dir_path = tasks_dir_path.display()
    );
    fs::write(pebble_dir.join("config.toml"), config_toml)?;

    let tasks_dir_display = tasks_dir_path.display().to_string();
    let tasks_dir_base = tasks_dir_display.trim_end_matches('/');
    let (active_display, archive_display) = if tasks_dir_base.is_empty() {
        ("active/".to_string(), "archive/".to_string())
    } else {
        (
            format!("{tasks_dir_base}/active/"),
            format!("{tasks_dir_base}/archive/"),
        )
    };

    let agents_md = format!(
        "# Pebble Task Tracker

This project uses `pebble` for task tracking.
Tasks are stored as Markdown files under `{tasks_dir_display}`:
- Active tasks (safe to grep directly): `{active_display}`
- Archived tasks: `{archive_display}`

## Quick Reference

All commands support `--json` for structured output. Prefer `--json` for agent workflows.

- What should I work on next? `pebble next --json`
- List ready tasks: `pebble list --is-ready --json`
- View a task: `pebble show <id> --json`
- Create a task: `pebble add \"title\" --json`
- Update a task status: `pebble update <id> --status in_progress --json`
- Full CLI schema: `pebble help-json`
- Command help: `pebble <command> --help`
"
    );
    fs::write(pebble_dir.join("AGENTS.md"), agents_md)?;

    fs::create_dir_all(current_dir.join(&tasks_dir_path))?;

    if json {
        emit_json(&serde_json::json!({
            "status": "success",
            "project_root": path_to_lossy_json_string(current_dir.as_path()),
            "tasks_dir": path_to_lossy_json_string(tasks_dir_path.as_path()),
            "issue_prefix": prefix,
        }))?;
    } else {
        eprintln!("Initialized Pebble repository in {}", current_dir.display());
    }

    Ok(())
}

/// Persists an updated task to disk, moving reopened archived tasks back to `active/`.
fn persist_updated_node(
    ctx: &RunContext,
    node: &mut TaskNode,
    original_node: &TaskNode,
    was_archived: bool,
    status_requested: bool,
) -> Result<()> {
    let should_unarchive =
        was_archived && status_requested && node.frontmatter.status.is_actionable();

    if should_unarchive {
        let dest_dir = active_dir(&ctx.tasks_dir);
        fs::create_dir_all(&dest_dir)?;
        let old_path = node.path.clone();
        let new_path = next_available_destination_path(&dest_dir, &old_path, |p| p.exists())?;
        node.frontmatter.modified_at = Some(current_task_time());
        StagedEdit::new(node)?.commit_with_move(&old_path, &new_path)?;
        node.path = new_path;
    } else if node != original_node {
        node.frontmatter.modified_at = Some(current_task_time());
        StagedEdit::new(node)?.commit()?;
    }

    Ok(())
}

pub fn run_update(ctx: &RunContext, mut input: RunUpdateInput) -> Result<()> {
    // Stdin can only be read once. If both flags ask for it, `--body` gets it.
    if input.body.as_deref() == Some("-") && input.append_body.as_deref() == Some("-") {
        input.append_body = None;
    }
    input.body = read_stdin_if_dash(input.body, "--body")?;
    input.append_body = read_stdin_if_dash(input.append_body, "--append-body")?;

    let RunUpdateInput {
        id,
        title,
        status,
        priority,
        clear_priority,
        body,
        append_body,
        add_tags,
        remove_tags,
        add_needs,
        remove_needs,
        blocks,
        remove_blocks,
    } = input;
    let mut graph = TaskGraph::load_from_dir(&ctx.tasks_dir)?;
    let mut node = graph
        .nodes
        .remove(&id)
        .ok_or_else(|| NotFoundError(format!("Task '{}' not found", id)))?;

    let original_node = node.clone();
    let was_archived = is_archived_path(&ctx.tasks_dir, &node.path);
    let status_requested = status.is_some();

    let add_blocks_targets =
        validate_task_references(&graph, blocks, Some(id.as_str()), "--blocks")?;
    let remove_blocks_targets =
        validate_task_references(&graph, remove_blocks, Some(id.as_str()), "--remove-blocks")?;

    apply_update_mutations(
        &mut node,
        UpdateMutations {
            title,
            status,
            priority,
            clear_priority,
            body,
            append_body,
            add_tags,
            remove_tags,
            add_needs,
            remove_needs,
        },
    )?;
    let staged_targets = apply_reverse_update(
        &mut graph,
        &mut node,
        add_blocks_targets,
        remove_blocks_targets,
    )?;

    // This stages the task's own file before it commits it, so everything is staged by then.
    persist_updated_node(
        ctx,
        &mut node,
        &original_node,
        was_archived,
        status_requested,
    )?;
    commit_all(staged_targets)?;

    if ctx.json {
        graph
            .nodes
            .insert(node.frontmatter.id.clone(), node.clone());
        let updated_graph = TaskGraph::new(graph.nodes);
        let obj = TaskObject::from_node(&node, &updated_graph, &ctx.tasks_dir);
        emit_json(&obj)?;
    } else {
        eprintln!("Updated task {}", node.frontmatter.id);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::ffi::OsString;
    use std::path::Path;
    #[cfg(unix)]
    use std::path::PathBuf;

    #[cfg(unix)]
    #[test]
    fn path_to_json_string_lossy_replaces_invalid_utf8() {
        use std::os::unix::ffi::OsStringExt;

        let path = PathBuf::from(OsString::from_vec(vec![b'd', b'i', b'r', b'-', 0xFF]));
        assert_eq!(
            super::path_to_lossy_json_string(path.as_path()),
            "dir-\u{FFFD}"
        );
    }

    #[test]
    fn path_to_json_string_lossy_preserves_utf8() {
        let path = Path::new("docs/pebble");
        assert_eq!(super::path_to_lossy_json_string(path), "docs/pebble");
    }
}
