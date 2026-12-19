---
id: pebl-2ygpgifelm
title: Consider a way to find stale in-progress tasks
status: todo
priority: 90
created_at: 2026-12-19T02:15:28.829769+00:00
modified_at: 2026-12-19T02:31:29.956552+00:00
tags:
  - cli
  - design
  - agent-ux
---

Finding 5 of issue #352. Its other item, saying in the `init` template when to close a task, is part of the template task.

## Problem

Finished or abandoned work stays open, which makes `pebble next` less trustworthy. In a project with 66 open tasks, two had been `in_progress` for over nine months.

## Checklist

- [ ] Decide whether pebble should help find stale tasks, for example with a `list` filter for `in_progress` tasks not modified in N days. Cancel this task if not.
- [ ] If so, specify it in `docs/cli-contract.md`, including how tasks without `modified_at` are treated
- [ ] Implement it with tests

Template task: `pebl-nv6xovqnvv`.

## Hand edits don't update `modified_at`

`docs/schema.md` calls `modified_at` a "clear, deterministic indicator of stale or neglected tasks", but only the CLI sets it. An agent that edits a task body directly leaves it unchanged, so a filter based on `modified_at` alone would report active tasks as stale.

**Likely answer: git dates.** Use the later of `modified_at` and the file's last commit date. This needs no new field and no repair step. Catches:

- It needs a git checkout with full history.
- Uncommitted edits need separate handling.
- Bulk reformatting commits make every task look fresh.

**Considered: a content hash in the frontmatter**, to detect when `modified_at` should be updated. Reasons against:

- It shows that a file changed, not when. `modified_at` would get the date of detection.
- Something has to act on a mismatch. If `check` fails, every hand edit breaks CI until someone runs a fix. If `check` only warns, it gets ignored. If read commands repair it, `pebble list` writes files.
- Branches that update different parts of one task would conflict on the hash line, and a clean merge of two body edits leaves a wrong hash.
- `docs/schema.md` leaves audit trails to git history, to avoid "write contention, metadata bloat, and manual synchronization effort".

Reconsider the hash if pebble has to work without git, or has to detect edits that bypass the CLI for their own sake.
