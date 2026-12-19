---
id: pebl-1eoahz105mi
title: Keep relative symlinks working when archive or update moves a task
status: canceled
created_at: 2026-12-19T19:10:03.309204+00:00
modified_at: 2026-12-19T22:21:20.304744+00:00
resolved_at: 2026-12-19T22:21:20.304732+00:00
tags:
  - cli
  - bug
---

When a task file is a symlink with a relative target, `archive` moves the link without changing the target. If the new location is at another depth, the link breaks, and every command that loads tasks then fails until someone repairs it by hand.

Reproduced on 2026-12-19, on `main` as well:

1. Write a task that is `done` and due for archiving to `real.txt` in the project root.
2. Link it: `ln -s ../../../real.txt tasks/active/sub/deep.md`
3. Run `pebble archive`. It succeeds, and `tasks/archive/deep.md` still points to `../../../real.txt`.
4. Run `pebble list`. It fails with "broken symlink or inaccessible target".

`update` moves a reopened task with a plain rename (`move_file` in `crates/pebble/src/task_write.rs`). It breaks the link in the same way for a task in a subdirectory of `archive/`.

A link that moves between `active/` and `archive/` at the same depth keeps working.

## Decisions

- Canceled, because `pebl-4atdnmbyy7` makes any symlink under `tasks-dir` an error. Commands fail before they move anything, so there is no link to keep working.
