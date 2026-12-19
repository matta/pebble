---
name: next-pebble
description: Build one pebble task from start to finish in this repository, asking any key questions up front and then working without interruption. Use when the user wants to work on the next pebble, or on a given pebble task ID.
argument-hint: "[task-id]"
---

Build one pebble task, ending with a commit that is ready to ship.

Task: $ARGUMENTS (if empty, the one `cargo pebble next` picks).

## 1. Prepare

- If the working tree has changes you didn't make, stop and ask.
- Fetch, and start a new branch from the up-to-date `origin/main`. Then pick the task.
- Check that nobody has already built it. Task state travels with the code, so work that hasn't merged still looks `todo` on `main`. Look for commits that touch the task's file on other branches:

  ```sh
  git log --exclude='refs/remotes/*/trunk-merge/*' --all --not origin/main --oneline --decorate -- <task file>
  ```

  If a branch or open PR has the work, take the next task in `cargo pebble list --is-ready` and say so in the report. If the user named the task, stop and tell them instead.
- Read the task with `cargo pebble show <id>`, and the code and specs it touches. If it is blocked or already finished, say so and stop.
- If it is too big for one PR, apply the Adaptive Task Decomposition Policy in `AGENTS.md`, and build the first piece.

## 2. Ask once

`## Decisions` in the task is settled. Don't reopen it unless the code proves it wrong.

If key decisions are still open, ask them all now with AskUserQuestion, recommendation first, and record the answers under `## Decisions`. A key decision is costly to reverse (the CLI or JSON contract, the on-disk format, a new dependency) or changes the scope. If there are none, don't ask anything.

## 3. Build without interrupting

- Set the task to `in_progress`.
- Work test-first, as `AGENTS.md` requires. Keep specs, `--help` and `help-json` in step with the code.
- Make smaller choices yourself, and keep a list of them for the report.
- Stop to ask only if a new key decision comes up, or the task turns out to be wrong.
- File unrelated problems as new tasks, with the evidence, instead of fixing them here.

## 4. Finish

- Run the just gauntlet until it passes.
- Check off the task's checklist and set its status to `done`, in the same commit as the work. Don't leave it for after the merge. If this was the last open child of a parent task, finish the parent too. If part of the work remains, leave it `in_progress` and write the current state and next steps in the body.
- Commit on the branch. Don't push.

## 5. Report

Say what changed, the choices you made, and any tasks you filed. Then tell the user to type `/ship` to open the PR and watch it. Stop there: don't start another task.
