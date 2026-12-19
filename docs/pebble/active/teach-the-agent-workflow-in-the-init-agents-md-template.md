---
id: pebl-nv6xovqnvv
title: Teach the agent workflow with pebble guide and a short init template
status: done
priority: 80
created_at: 2026-12-19T02:15:28.752576+00:00
modified_at: 2026-12-19T21:48:10.469698+00:00
resolved_at: 2026-12-19T21:48:10.469663+00:00
tags:
  - docs
  - agent-ux
---

Finding 6 of issue #352, plus the template item from finding 5.

## Problem

The most valuable ways agents use pebble are filing something mid-task without losing focus, handing off to a fresh session, and saving research and plans. The `.pebble/AGENTS.md` that `pebble init` writes (`run_init` in `commands_write.rs`) covers only choosing the next task and the basic commands.

It also never says when to close a task. In a project with 66 open tasks, a task whose fix had already merged was still `todo` and ranked second by `pebble next`.

Agents tend to treat a task like a ticket in a separate system, to be closed after the merge. The template doesn't correct that.

## Checklist

- [x] Add a `pebble guide` command that prints the workflow guide
- [x] Cut the `init` template down to the key rules and a pointer to `pebble guide`
- [x] Keep the key rules in one Markdown file in the crate, printed by both `init` and `pebble guide`
- [x] Add a test that this repository's `.pebble/AGENTS.md` contains those rules word for word
- [x] Say in the template that `pebble guide` wins if the two disagree
- [x] Settle how a project learns that its file is behind, and build the sync suggestion
- [x] Cover filing, handing off and closing tasks in the guide
- [x] Explain that task state travels with the code, in both the template and the guide: the branch that finishes a task also marks it done, and until it merges the task still looks `todo` on the main branch. Say "commit" and "branch", not "PR", because not every project uses GitHub. Start from the wording in this repository's `.pebble/AGENTS.md`.
- [x] Add a body outline: problem and evidence, decisions made, current state, checklist, how to verify
- [x] Add the decomposition rule from `AGENTS.md`: use a checklist by default, and split out a task only when it has its own dependencies or spans sessions
- [x] Show `pebble list --status in_progress --sort modified_at` as the way to find stale tasks
- [x] Document how existing projects switch to the pointer. One project still has an old copy that only says "See documentation for implementation details."
- [x] Mention in the docs that agents find skills in different folders. One project kept its pebble skill in `.agent/skills`, and Claude Code never loaded it.

## Decisions

Made by the user on 2026-12-18:

- The guidance lives in the binary, behind a `pebble guide` command, so it arrives with each upgrade. `.pebble/AGENTS.md` keeps only the few key rules and points to the command. Rejected: a command that refreshes the file, which someone must run in each project and which could discard local edits, and only documenting a manual update.

Made by the user on 2026-12-19:

- The key rules have one source, so `init` and `pebble guide` can't disagree. A test keeps this repository's own copy in step. Its `cargo pebble` line stays outside the shared rules.
- The file holds only rules that should rarely change, because existing projects keep the old text when one is reworded. Everything else goes in the guide.
- `.pebble/AGENTS.md` ends with a revision marker, `<!-- pebble-guidance: 1 -->`. When the number is missing or lower than the binary's, `pebble guide` suggests an update. Raise the number only when the meaning of the key rules changes. Rejected: comparing the text, which would nag projects that reword it, a standing reminder, which is easy to ignore, and a finding in `pebble check`, which would break CI after an upgrade.
- When the number is higher than the binary's, the guide says to follow the project's file and suggests updating pebble. Otherwise an old pebble would tell agents to prefer its outdated rules.

Settled by the agent:

- The file keeps the rules that matter even if an agent never runs the guide: how to find and read a task, the change that finishes a task also marks it done, and run `pebble guide` before filing or handing off a task.
- Pebble never edits an existing `.pebble/AGENTS.md`. Each project adds the pointer once, by hand.
- A project without `.pebble/AGENTS.md` gets no suggestion, because it may keep its rules elsewhere.
- The guide works outside a project and ignores a broken `config.toml`.
- The steps for existing projects and the note on skill folders are in `docs/agent-setup.md`.

## Related

The template's advice to prefer `--json` is handled with the JSON output changes, not here.

Output changes: `pebl-9ck2tj70ej`.
