---
id: pebl-cqf0kx7vc59
title: Ignore hidden files and links to other files in the tasks directory
status: todo
priority: 11
created_at: 2026-12-20T03:29:04.259856+00:00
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

Approved by the user on 2026-12-19. This narrows the decision in `pebl-4atdnmbyy7` to reject all symlinks. An agent, not the user, had extended that to every file extension.

- Ignore files and directories whose name starts with a dot, as ripgrep and fd do. A task named `.foo.md` is then skipped, which was accepted.
- Ignore symlinks to files that aren't `.md`, like any other file that isn't `.md`.
- Still reject symlinks to directories, and symlinks named `*.md`.

Left to the implementation: dangling symlinks without a `.md` name.

## Notes

- The code is `visit_dir_entry` and `scan_dir_recursive` in `crates/pebble/src/graph/loader.rs`. Apply the dot rule to entries inside the tasks directory only, because `tasks-dir` itself may be under a hidden directory.
- `test_scan_rejects_every_symlink` in `crates/pebble/src/graph/tests/load.rs` expects the old behavior for `broken.txt` and `file.txt`.
- The comment on `TaskDirScan::detected` defines what counts as a task file.

## Checklist

- [ ] Write the failing tests first
- [ ] Change the scan
- [ ] Update `docs/cli-contract.md`: the first bullet and the symlink bullet under File Scanning, and Symlinks under `pebble check`. Keep them short.
