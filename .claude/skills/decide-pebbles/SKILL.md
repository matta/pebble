---
name: decide-pebbles
description: Interview the user about the unsettled design choices in this repository's open pebble tasks, and record the answers in the tasks so they can be built without interruption. Use when the user wants to make decisions on pebbles, plan ahead, or unblock tasks.
argument-hint: "[task-id ...]"
---

Settle the open decisions in pebble tasks, so a later session can build each task without asking.

Tasks to cover: $ARGUMENTS (if empty, all ready tasks, in `cargo pebble list --is-ready` order).

This session only decides and records. Don't implement anything.

## 1. Find the decisions

Read each task with `cargo pebble show <id>`, then the code, specs and older tasks it refers to.

A decision belongs to the user when it:

- changes something costly to reverse: the CLI or JSON contract, the on-disk format, a new dependency
- changes the scope, or cancels a task
- is a matter of taste with no clear winner

Think each build through far enough to see what it needs. An approach that you settle can hide a decision: "write to a temporary file, then rename it" may mean a new dependency.

Settle everything else yourself. If the specs, the code or a project invariant already answers a question, don't ask it.

## 2. Ask

Use AskUserQuestion, up to four questions at a time, in task order. Each question must make sense to someone who hasn't read the task:

- Say which command, what happens today, and what would change.
- Put your recommendation first. Give each option its real cost.
- Offer canceling the task when that is a serious option.

If an answer raises a new question, ask it in the next batch.

If the user wants research before deciding, don't press for an answer. Turn the task into that research, ending with a recommendation for them to decide on.

## 3. Record

Write the result into each task body:

- Add a `## Decisions` section: what was decided, why, and what was rejected. Mark which ones the user made and which you settled.
- Update the checklist to match, and remove open questions that are now answered.
- If the user leaves something open, list it under `## Open questions`.
- If the user cancels a task, record why, then set its status to `canceled`.

Replace sections by editing the Markdown body directly. Use `cargo pebble update` for frontmatter. Then run `cargo pebble check`.

## 4. Report

List the decisions by task, what is still open, and which task `cargo pebble next` picks. Offer to commit.
