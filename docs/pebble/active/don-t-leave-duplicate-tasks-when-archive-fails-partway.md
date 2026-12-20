---
id: pebl-h1j26okf4or
title: Don't leave duplicate tasks when archive fails partway
status: done
created_at: 2026-12-19T19:10:03.342213+00:00
modified_at: 2026-12-20T13:01:19.304924+00:00
resolved_at: 2026-12-20T13:01:19.304882+00:00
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

## Result

- `archive` moves files with `move_file` in `crates/pebble/src/task_write.rs`, as `update` does when it reopens a task. It is a single rename, so a failure leaves the file where it was. The code that linked or copied is gone.
- `archive` stops at the first task that it can't move and exits 1. It still prints the ones that moved, also with `--json`.

Approved by the user on 2026-12-20:

- This drops the protection against overwriting that the hard link gave. It was added in #345 (commit 4629659), which replaced a security bot's #285. `move_file` looks for a free name and then renames, so a file created under that name in between would be overwritten. `update` already accepts that. The hard link prevented that, but needed the second step that could leave duplicates. The bot called the race a vulnerability, but exploiting it takes write access to the tasks, which is already enough to change or delete them. A comment on `move_file` explains the choice.
- It also drops the copy that was used if `archive/` is on another filesystem. `archive` now fails there, and changes nothing.
- `docs/cli-contract.md` doesn't promise the output after a failure, because new promises need the user's approval.
