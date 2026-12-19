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
- [ ] Keep the key rules in one Markdown file in the crate, printed by both `init` and `pebble guide`
- [ ] Add a test that this repository's `.pebble/AGENTS.md` contains those rules word for word
- [ ] Say in the template that `pebble guide` wins if the two disagree
- [ ] Settle the open question below, and build the sync suggestion if it is wanted
- [ ] Cover filing, handing off and closing tasks in the guide
- [ ] Explain that task state travels with the code, in both the template and the guide: the branch that finishes a task also marks it done, and until it merges the task still looks `todo` on the main branch. Say "commit" and "branch", not "PR", because not every project uses GitHub. Start from the wording in this repository's `.pebble/AGENTS.md`.
- [ ] Add a body outline: problem and evidence, decisions made, current state, checklist, how to verify
- [ ] Add the decomposition rule from `AGENTS.md`: use a checklist by default, and split out a task only when it has its own dependencies or spans sessions
- [ ] Show `pebble list --status in_progress --sort modified_at` as the way to find stale tasks
- [ ] Document how existing projects switch to the pointer. One project still has an old copy that only says "See documentation for implementation details."
- [ ] Mention in the docs that agents find skills in different folders. One project kept its pebble skill in `.agent/skills`, and Claude Code never loaded it.

## Decisions

Made by the user on 2026-12-18:

- The guidance lives in the binary, behind a `pebble guide` command, so it arrives with each upgrade. `.pebble/AGENTS.md` keeps only the few key rules and points to the command. Rejected: a command that refreshes the file, which someone must run in each project and which could discard local edits, and only documenting a manual update.

Made by the user on 2026-12-19:

- The key rules have one source, so `init` and `pebble guide` can't disagree. A test keeps this repository's own copy in step. Its `cargo pebble` line stays outside the shared rules.
- The file holds only rules that should rarely change, because existing projects keep the old text when one is reworded. Everything else goes in the guide.

Settled by the agent:

- The file keeps the rules that matter even if an agent never runs the guide: how to find and read a task, the change that finishes a task also marks it done, and run `pebble guide` before filing or handing off a task.
- Pebble never edits an existing `.pebble/AGENTS.md`. Each project adds the pointer once, by hand.

## Open questions

How should an existing project learn that its `.pebble/AGENTS.md` is behind? The user suggested a health check or a line in the guide, perhaps triggered by a version or date embedded in the file. It should be an optional suggestion, not an error.

- **Recommended: a revision number in the file, compared by `pebble guide`.** The template ends with a marker such as `<!-- pebble-guidance: 1 -->`. When the file's number is lower than the binary's, or missing, `pebble guide` adds a line suggesting a sync and prints the current rules to copy. Raise the number only when the key rules change, so an upgrade alone never triggers it. A date or the pebble version would work too, but a version changes far more often than the rules do.
- **Only a standing line in the guide:** "compare `.pebble/AGENTS.md` with these rules once in a while". This needs no marker, but it shows when nothing has changed, so it is easy to ignore.
- **A health check:** there is no `doctor` command now, only `pebble check`, which fails on every problem it reports. An outdated file would then break CI after an upgrade, and a warning that still passes goes against how `check` is meant to work. This would need a separate command for advice.

## Related

The template's advice to prefer `--json` is handled with the JSON output changes, not here.

Output changes: `pebl-9ck2tj70ej`.
