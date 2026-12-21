use crate::cli_error::{CliError, CliResult};
use crate::commands::{
    RunContext, TaskObject, edit_blocked_tasks, read_stdin_if_dash, validate_task_references,
};
use crate::graph::TaskGraph;
use crate::models::{Priority, TaskNode, TaskStatus};
use crate::output::{one_line, stderr, stdout};
use crate::task_io::{active_dir, current_task_time, is_archived_path};
use crate::task_write::{TaskEdit, apply};
use std::collections::HashSet;

#[derive(Default, PartialEq)]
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

fn apply_update_mutations(node: &mut TaskNode, mutations: UpdateMutations) {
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
        node.set_body(&b);
    }
    if let Some(a) = mutations.append_body {
        // `set_body` drops the separator if the body was empty.
        node.set_body(&format!("{}\n\n{a}", node.body));
    }
}

/// Returns the edit that writes `node` with a new `modified_at`.
///
/// A task in `archive/` that the command reopens moves back to `active/`.
fn edit_for_update(ctx: &RunContext, mut node: TaskNode, status_requested: bool) -> TaskEdit {
    node.frontmatter.modified_at = Some(current_task_time());
    let reopened = status_requested
        && node.frontmatter.status.is_actionable()
        && is_archived_path(&ctx.tasks_dir, &node.path);
    if reopened {
        let to_dir = active_dir(&ctx.tasks_dir);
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
pub fn run_update(ctx: &RunContext, mut input: RunUpdateInput) -> CliResult<()> {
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
    let mut graph = TaskGraph::load_from_dir(&ctx.tasks_dir).map_err(CliError::runtime)?;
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
