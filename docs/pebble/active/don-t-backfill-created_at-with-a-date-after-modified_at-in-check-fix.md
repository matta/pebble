---
id: pebl-ycki4tr2loz
title: Don't backfill created_at with a date after modified_at in check --fix
status: done
created_at: 2026-12-20T05:11:42.318870+00:00
modified_at: 2026-12-21T04:31:46.443713+00:00
resolved_at: 2026-12-21T04:31:46.443691+00:00
tags:
  - cli
  - bug
---

## Problem

`pebble check --fix` fills in a missing `created_at` with the current time (`repair_node` in `crates/pebble/src/commands_fix.rs`), even if the task has an older `modified_at` or `resolved_at`. The task then looks like it was modified before it was created, and it loses its place in the default sort, which breaks ties by `created_at`.

Seen on 2026-12-19 at `2435f2a`, with a task whose `created_at` line was deleted:

    $ pebble check --fix
    Fixed 1 task(s).
    $ grep _at <file>
    created_at: 2026-12-20T05:04:28.317078+00:00
    modified_at: 2026-03-02T00:00:00+00:00

## Suggested fix

Use the earlier of `modified_at` and `resolved_at` if the task has either, and the current time only if it has neither. Say so under "Timestamp Rules" in `docs/cli-contract.md`, in `docs/schema.md` and in the `check --fix` help.
