---
id: pebl-nv6xovqnvv
title: Teach the agent workflow in the init AGENTS.md template
status: todo
priority: 80
created_at: 2026-12-19T02:15:28.752576+00:00
modified_at: 2026-12-19T02:27:54.701715+00:00
tags:
  - docs
  - agent-ux
---

Finding 6 of issue #352, plus the template item from finding 5.

## Problem

The most valuable ways agents use pebble are filing something mid-task without losing focus, handing off to a fresh session, and saving research and plans. The `.pebble/AGENTS.md` that `pebble init` writes (`run_init` in `commands_write.rs`) covers only choosing the next task and the basic commands.

It also never says when to close a task. In a project with 66 open tasks, a task whose fix had already merged was still `todo` and ranked second by `pebble next`.

## Checklist

- [ ] Add short guidance for filing, handing off and closing tasks
- [ ] Say that the change that finishes a task also marks it done
- [ ] Add a body outline: problem and evidence, decisions made, current state, checklist, how to verify
- [ ] Add the decomposition rule from `.agents/workflows/next-pebble.md`: use a checklist by default, and split out a task only when it has its own dependencies or spans sessions
- [ ] Offer a way to refresh `.pebble/AGENTS.md` in existing projects. One project still has an old copy that only says "See documentation for implementation details."
- [ ] Mention in the docs that agents find skills in different folders. One project kept its pebble skill in `.agent/skills`, and Claude Code never loaded it.

## Open question

How to refresh an existing `.pebble/AGENTS.md` without silently discarding local edits.

## Related

The template's advice to prefer `--json` is handled with the JSON output changes, not here.

Output changes: `pebl-9ck2tj70ej`. Finding stale tasks: `pebl-2ygpgifelm`.
