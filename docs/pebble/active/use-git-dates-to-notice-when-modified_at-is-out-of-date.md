---
id: pebl-96rg191tt2
title: Use git dates to notice when modified_at is out of date
status: todo
created_at: 2026-12-19T02:41:36.919515+00:00
modified_at: 2026-12-20T04:52:59.389119+00:00
tags:
  - idea
---

Work out whether this idea is worth building, and how. It was moved here from `pebl-2ygpgifelm` when that was canceled.

`docs/schema.md` calls `modified_at` a "clear, deterministic indicator of stale or neglected tasks", but only the CLI sets it. Editing a task body directly leaves it unchanged.

Git knows when each file last changed, including hand edits. Pebble could compare the file's last commit date with `modified_at`, and use the later one. This needs no new field. Catches:

- It needs a git checkout with full history.
- Uncommitted edits need separate handling.
- Bulk reformatting commits make every task look fresh.

## Considered: a content hash in the frontmatter

- It shows that a file changed, not when.
- Something has to act on a mismatch. If `check` fails, every hand edit breaks CI until someone runs a fix. If `check` only warns, it gets ignored. If read commands repair it, `pebble list` writes files.
- Branches that update different parts of one task would conflict on the hash line, and a clean merge of two body edits leaves a wrong hash.
- `docs/schema.md` leaves audit trails to git history.

Reconsider the hash if pebble has to work without git, or has to detect edits that bypass the CLI for their own sake.
