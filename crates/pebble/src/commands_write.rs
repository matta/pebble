use crate::cli::{BodyArg, NonBlank, ValidTag};
use crate::cli_error::{CliError, CliResult};
use crate::commands::{
    RunContext, TaskObject, edit_blocked_tasks, resolve_body_arg, validate_task_references,
};
use crate::graph::TaskGraph;
use crate::models::{Priority, TaskNode, TaskStatus};
use crate::output::{one_line, stderr, stdout};
use crate::task_io::{active_dir, current_task_time, is_archived_path};
use crate::task_write::{TaskEdit, apply};
use std::collections::HashSet;

#[derive(Default, PartialEq)]
struct UpdateMutations {
    title: Option<NonBlank>,
    status: Option<TaskStatus>,
    priority: Option<Priority>,
    clear_priority: bool,
    body: Option<NonBlank>,
    append_body: Option<NonBlank>,
    add_tags: Vec<ValidTag>,
    remove_tags: Vec<NonBlank>,
    add_needs: Vec<NonBlank>,
    remove_needs: Vec<NonBlank>,
}

/// Input parameters for modifying an existing task via [`run_update`].
pub struct RunUpdateInput {
    /// ID of the task to update.
    pub id: String,
    /// Optional replacement title.
    pub title: Option<NonBlank>,
    /// Optional replacement status.
    pub status: Option<TaskStatus>,
    /// Optional replacement priority (`0..=99`).
    pub priority: Option<Priority>,
    /// Whether to clear any existing priority.
    pub clear_priority: bool,
    /// Optional replacement body content (inline or read from stdin).
    pub body: Option<BodyArg>,
    /// Optional content to append to the body (inline or read from stdin).
    pub append_body: Option<BodyArg>,
    /// Validated tags to add.
    pub add_tags: Vec<ValidTag>,
    /// Tags to remove (allows invalid tags so existing tasks can be repaired).
    pub remove_tags: Vec<NonBlank>,
    /// Prerequisite task IDs to add.
    pub add_needs: Vec<NonBlank>,
    /// Prerequisite task IDs to remove.
    pub remove_needs: Vec<NonBlank>,
    /// Task IDs that should gain this task as a prerequisite.
    pub blocks: Vec<NonBlank>,
    /// Task IDs that should drop this task as a prerequisite.
    pub remove_blocks: Vec<NonBlank>,
}

fn apply_update_mutations(node: &mut TaskNode, mutations: UpdateMutations) {
    if let Some(t) = mutations.title {
        node.frontmatter.title = t.into_inner();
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
        let t = t.into_inner();
        if existing_tags.insert(t.clone()) {
            node.frontmatter.tags.push(t);
        }
    }
    for t in mutations.remove_tags {
        node.frontmatter.tags.retain(|tag| tag != t.as_str());
    }

    let mut existing_needs: HashSet<_> = node.frontmatter.needs.iter().cloned().collect();
    for d in mutations.add_needs {
        let d = d.into_inner();
        if existing_needs.insert(d.clone()) {
            node.frontmatter.needs.push(d);
        }
    }
    for d in mutations.remove_needs {
        node.frontmatter.needs.retain(|dep| dep != d.as_str());
    }

    if let Some(b) = mutations.body {
        node.set_body(b.as_str());
    }
    if let Some(a) = mutations.append_body {
        // `set_body` drops the separator if the body was empty.
        node.set_body(&format!("{}\n\n{}", node.body, a.as_str()));
    }
}

/// Returns the edit that writes `node` with a new `modified_at`.
///
/// A task in `archive/` that the command reopens moves back to `active/`.
fn edit_for_update(ctx: &RunContext, mut node: TaskNode, status_requested: bool) -> TaskEdit {
    node.frontmatter.modified_at = Some(current_task_time());
    let reopened = status_requested
        && node.frontmatter.status.is_actionable()
        && is_archived_path(ctx.tasks_dir(), &node.path);
    if reopened {
        let to_dir = active_dir(ctx.tasks_dir());
        TaskEdit::Move { node, to_dir }
    } else {
        TaskEdit::Replace { node }
    }
}

/// Changes a task, and adds it to or removes it from the `needs` of other tasks.
///
/// A task in `archive/` that this reopens moves back to `active/`.
///
/// # Errors
///
/// Returns [`CliError::Usage`] if text read from stdin is blank, [`CliError::NotFound`] if the task
/// or one that it should block doesn't exist, and [`CliError::Runtime`] if stdin or the tasks can't
/// be read, or a file can't be written.
pub fn run_update(ctx: &RunContext, input: RunUpdateInput) -> CliResult<()> {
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

    // Stdin can only be read once. If both flags ask for it, `--body` gets it.
    let append_body = match (&body, append_body) {
        (Some(BodyArg::Stdin), Some(BodyArg::Stdin)) => None,
        (_, append_body) => append_body,
    };
    let body = body
        .map(|arg| resolve_body_arg(arg, "--body"))
        .transpose()?;
    let append_body = append_body
        .map(|arg| resolve_body_arg(arg, "--append-body"))
        .transpose()?;
    let mut graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let original = graph
        .nodes
        .get(&id)
        .cloned()
        .ok_or_else(|| CliError::not_found(format!("Task '{}' not found", id)))?;
    let status_requested = status.is_some();

    let blocks = validate_task_references(&graph, blocks, "--blocks")?;
    let remove_blocks = validate_task_references(&graph, remove_blocks, "--remove-blocks")?;

    let mutations = UpdateMutations {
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
    };
    let only_for_other_tasks =
        mutations == UpdateMutations::default() && !(blocks.is_empty() && remove_blocks.is_empty());

    let mut node = original.clone();
    apply_update_mutations(&mut node, mutations);
    graph.nodes.insert(id.clone(), node);
    let blocked_edits = edit_blocked_tasks(&mut graph.nodes, &id, &blocks, &remove_blocks);

    let node = graph.nodes[&id].clone();
    let mut edits = blocked_edits;
    // Any other update sets `modified_at`, even if nothing else changes, so that resuming a task
    // counts as working on it. With only `--blocks`, this task changes if it was told to block itself.
    if !only_for_other_tasks || node != original {
        edits.push(edit_for_update(ctx, node, status_requested));
    }
    let updated_graph = graph.with_written(apply(edits).map_err(CliError::runtime)?);

    if ctx.json {
        let node = &updated_graph.nodes[&id];
        stdout().write_json(&TaskObject::from_node(
            node,
            &updated_graph,
            &ctx.current_dir,
        ))?;
    } else {
        writeln!(stderr(), "Updated task {}", one_line(&id));
    }

    Ok(())
}
