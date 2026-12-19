---
id: pebl-h1j26okf4or
title: Don't leave duplicate tasks when archive fails partway
status: todo
created_at: 2026-12-19T19:10:03.342213+00:00
tags:
  - cli
  - bug
---

`archive` hard-links (or copies) each file into `archive/`, then removes the original (`archive_file_with` in `crates/pebble/src/commands_archive.rs`). If the removal fails, both copies stay. Every command that loads tasks then fails with "Duplicate task ID" until someone deletes one of them.

Reproduced on 2026-12-19, on `main` as well: put a task that is due for archiving in a subdirectory of `tasks-dir`, run `chmod 555` on that subdirectory, then run `pebble archive`. It exits 1 with "Permission denied", and the task is in both places.

Tasks archived before the failure stay archived, but with `--json` nothing is printed, so the caller doesn't learn which ones moved.

## Suggested fix

- Remove the new copy if the original can't be removed.
- Consider moving files through `crates/pebble/src/task_write.rs`, as `update` does when it reopens a task, instead of keeping a second way to move files.
- Report the tasks that did move, even when a later one fails.
