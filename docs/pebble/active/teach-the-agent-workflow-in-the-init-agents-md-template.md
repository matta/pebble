---
id: pebl-nv6xovqnvv
title: Teach the agent workflow with pebble guide and a short init template
status: todo
priority: 80
created_at: 2026-12-19T02:15:28.752576+00:00
modified_at: 2026-12-19T02:41:36.970318+00:00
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

- [ ] Add a `pebble guide` command that prints the workflow guide
- [ ] Cut the `init` template down to the key rules and a pointer to `pebble guide`
- [ ] Cover filing, handing off and closing tasks in the guide
- [ ] Explain that task state travels with the code, in both the template and the guide: the PR that finishes a task also marks it done, and a task in an open PR still looks `todo` on the main branch. Start from the wording in this repository's `.pebble/AGENTS.md`.
- [ ] Add a body outline: problem and evidence, decisions made, current state, checklist, how to verify
- [ ] Add the decomposition rule from `AGENTS.md`: use a checklist by default, and split out a task only when it has its own dependencies or spans sessions
- [ ] Show `pebble list --status in_progress --sort modified_at` as the way to find stale tasks
- [ ] Document how existing projects switch to the pointer. One project still has an old copy that only says "See documentation for implementation details."
- [ ] Mention in the docs that agents find skills in different folders. One project kept its pebble skill in `.agent/skills`, and Claude Code never loaded it.

## Decisions

Made by the user on 2026-12-18:

- The guidance lives in the binary, behind a `pebble guide` command, so it arrives with each upgrade. `.pebble/AGENTS.md` keeps only the few key rules and points to the command. Rejected: a command that refreshes the file, which someone must run in each project and which could discard local edits, and only documenting a manual update.

Settled by the agent:

- The file keeps the rules that matter even if an agent never runs the guide: how to find and read a task, the change that finishes a task also marks it done, and run `pebble guide` before filing or handing off a task.
- Pebble never edits an existing `.pebble/AGENTS.md`. Each project adds the pointer once, by hand.

## Related

The template's advice to prefer `--json` is handled with the JSON output changes, not here.

Output changes: `pebl-9ck2tj70ej`.
