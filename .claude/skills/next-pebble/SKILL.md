---
name: next-pebble
description: Move the next pebble task forward, whether it needs building, research, planning or a decision, and keep its state right along the way. Use when the user wants to work on the next pebble, or on a given pebble task ID.
argument-hint: "[task-id]"
---

This skill covers picking up a pebble task and tracking it. How to do the work is up to you and the repository's usual workflow.

Task: $ARGUMENTS (if empty, pick one as described below).

## Pick up

- `cargo pebble next --limit 5` lists the top tasks in order, and `cargo pebble show <id>` prints one. Take the first unless another is a better use of this session, for example because it is more urgent or makes the first one easier.
- **Don't let the first task starve.** To take another task, run `cargo pebble update <id> --add-tag passed-over` on the first one, commit the tag with your work, and tell the user why.
- If the first task already has the `passed-over` tag, work on it unless you can show that it isn't starving. Find the commit that tagged it and what has happened to it since with `git log -p --follow -- <file>`, and which other tasks were finished in that time with `git log <commit>.. -G '^status: done' --oneline -- docs/pebble`. It is starving if other work keeps landing while it stands still. `modified_at` alone proves nothing, because adding the tag changes it. Give the user the evidence if you pass it over again. If in doubt, work on it.
- Being vague, hard or "just an idea" is not a reason to pass a task over. Don't change priorities to get around this either. They are the user's to set.
- A task doesn't have to be well defined. It can be a rough idea, a question or a plan to make, and then the work is to move it forward: research it, weigh the options, and write the findings and a recommendation or plan in the task. Whether to build it or cancel it is for the user to decide, so ask.
- Status is per branch, so a task that is under way or finished on another branch still looks `todo` here. Leave it out when you pick, without tagging it, and tell the user.
- Before you build anything, weigh the task against "What is worth doing" in `AGENTS.md`. If it falls below that bar, stop, tell the user what it would cost and what it would gain, and recommend canceling it. That is a normal result of this skill. It doesn't count as passing the task over, so don't tag it.
- `## Decisions` in a task is settled. `## Open questions` is for the user to answer.

## Track

- Set the task to `in_progress` when you start, and remove its `passed-over` tag if it has one.
- Record decisions, findings and progress in the task body, so that another session can continue from the task ID alone.
- File an unrelated problem as a new task, with the evidence, only if it meets the same bar. Otherwise mention it in one line of your report.
- Mark the task `done` on the branch that finishes it, along with any parent task that this completes. If work remains, leave it `in_progress` with the current state and next steps.
