---
id: pebl-o3c306yisov
title: Keep an existing resolved_at when update closes a task
status: todo
created_at: 2026-12-21T01:08:51.754708+00:00
tags:
  - cli
  - bug
---

## Problem

`pebble update --status done` overwrites a `resolved_at` that the task already has. `docs/cli-contract.md` says that it is set on the transition to `done` or `canceled` only "if not already set".

`apply_update_mutations` in `crates/pebble/src/commands_write.rs` always assigns the current time when an open task is closed.

Found by a code review at commit `a7d1907`, and reproduced. An open task can have the field after a hand edit, and `check` accepts it:

    $ grep -E 'status|resolved_at' docs/pebble/active/b.md
    status: todo
    resolved_at: 2026-02-02T00:00:00Z
    $ pebble check
    Checked 2 task files. No problems found.
    $ pebble update P-b --status done
    $ grep resolved_at docs/pebble/active/b.md
    resolved_at: 2026-12-21T01:07:56.596442+00:00

The recorded date is lost, and `archive` waits another 30 days.

## Approach

Follow the contract: use `get_or_insert_with(current_task_time)`. Reopening a task already clears the field, so this affects only an open task that has a date.

## Checklist

- [ ] Write a failing test first
- [ ] Keep the existing date

## How to verify

`just check && just test`
