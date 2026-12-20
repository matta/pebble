---
id: pebl-cqf0kx7vc59
title: Ignore hidden files and links to other files in the tasks directory
status: done
priority: 11
created_at: 2026-12-20T03:29:04.259856+00:00
modified_at: 2026-12-20T03:49:20.281458+00:00
resolved_at: 2026-12-20T03:49:20.281448+00:00
tags:
  - bug
  - cli
---

## Problem

Files that have nothing to do with tasks stop every command. Reproduced at 3494586, each time with `pebble list` exiting 1:

| File in `active/` | Where it comes from | Error |
|---|---|---|
| `.#one.md`, a dangling symlink | Emacs, while `one.md` has unsaved changes | Symlinks are not allowed |
| `pic.png`, a symlink | Someone links an image | Symlinks are not allowed |
| `._one.md` | macOS, when copying to some filesystems | Missing or invalid frontmatter |

## Decisions

Approved by the user on 2026-12-19. This replaces the decision in `pebl-4atdnmbyy7` to reject all symlinks.

> Every `*.md` file in the tasks directory is a task, and must load. Pebble ignores everything else, including names that start with a dot. It never follows symlinks.

- Not following symlinks is what prevents loops. An error has another purpose: to keep a task from going missing unnoticed.
- So a symlink named `*.md` is an error, and any other symlink is ignored, whatever it points to. The result doesn't depend on whether the target exists.
- A task named `.foo.md` is skipped.
- Accepted cost: tasks in a symlinked directory are silently absent. `find`, ripgrep and fd don't follow links by default either.
- Rejected: an error for symlinks to directories as well, which was built first. It mixed the two purposes, and depended on the target. Also rejected: an error for every symlink, which needs a rule of its own.

Approved by the user on 2026-12-19, after a review:

- Pebble doesn't write through symlinks either. `add`, `archive` and reopening a task fail if the `active/` or `archive/` they would write to is a symlink, because the next scan wouldn't find the task. Rejected: a scan error when either one is a symlink, which needs a rule for two names.

Settled by the agent:

- A symlink named `*.md` counts in `detected`, like any other task file that doesn't load. Its error code is still `symlink`.

## Notes

- The code is `visit_dir_entry` in `crates/pebble/src/graph/loader.rs`. The dot rule covers entries inside the tasks directory only, because `tasks-dir` itself may be under a hidden directory.
- `create_task_dir` in `crates/pebble/src/task_io.rs` refuses the writes.
- The comment on `TaskDirScan::detected` defines what counts as a task file.

## Checklist

- [x] Write the failing tests first
- [x] Change the scan
- [x] Update `docs/cli-contract.md`: the first bullet and the symlink bullet under File Scanning, and Symlinks under `pebble check`. Keep them short.
