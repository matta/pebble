---
name: next-pebble
description: Choose the next pebble task to work on, and keep its state right along the way. Use when the user wants to work on the next pebble, or on a given pebble task ID.
argument-hint: "[task-id]"
---

This skill covers choosing a pebble task and tracking it. How to do the work is up to you and the repository's usual workflow.

Task: $ARGUMENTS (if empty, the one `cargo pebble next` picks).

## Choose

- `cargo pebble show <id>` prints the task. `cargo pebble list --is-ready` lists the others that are ready, in order.
- Status is per branch, so a task that is under way or finished on another branch still looks `todo` here.
- `## Decisions` in a task is settled. `## Open questions` is for the user to answer.
- A task can be a question or research rather than something to build. Its result is then what you write in the task.

## Track

- Set the task to `in_progress` when you start.
- Record decisions, findings and progress in the task body, so that another session can continue from the task ID alone.
- File unrelated problems as new tasks, with the evidence.
- Mark the task `done` on the branch that finishes it, along with any parent task that this completes. If work remains, leave it `in_progress` with the current state and next steps.
