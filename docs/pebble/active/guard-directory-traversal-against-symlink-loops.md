---
id: pebl-4atdnmbyy7
title: Guard directory traversal against symlink loops
status: done
created_at: 2026-12-18T21:20:36.971083+00:00
modified_at: 2026-12-19T22:21:19.982883+00:00
resolved_at: 2026-12-19T22:21:19.982872+00:00
tags:
  - bug
---

`visit_dir_entry` in `crates/pebble/src/graph/loader.rs` follows directory symlinks via `fs::metadata(&path)` and recurses with `scan_dir_recursive` without tracking visited directories. A directory symlink loop (e.g. active/loop -> ..) causes infinite recursion / stack overflow. Define an explicit symlink policy (file symlinks, directory symlinks, broken symlinks) and prevent traversal cycles.

## Decisions

Made by the user on 2026-12-18:

- Any symlink under `tasks-dir` is an error that names the path, so loops are impossible and nothing is skipped silently. Rejected: following symlinks to files only, and following everything with loop detection.

Made by the user on 2026-12-19, in review:

- A symlink makes `pebble check` skip its second stage (dangling `needs` and cycles), like anything else that fails to load, because it could be hiding tasks. Rejected: skipping only for symlinks that could hide tasks, which needs a second rule.

Settled by the agent:

- This covers symlinks to files, to directories and to nothing, whatever their extension. Broken symlinks that aren't `.md` files used to be ignored.
- `tasks-dir` itself, and the directories above it, may be symlinks.
- Symlinks don't count in `detected`, which is the number of task files that `check` looked at.
- The error code in `pebble check --json` is `symlink`. Symlinks used to be loaded or reported as `unreadable_file`.
- The version goes to 0.4.0, because projects with symlinked tasks stop loading.

## Findings

- A loop didn't overflow the stack. On macOS the operating system refused the path after 32 links, so pebble reported the same files again at each level (`active/loop/active/loop/...`).
- Symlinked task files can't load any more, so `task_write.rs` no longer needs to write through them. That also settles `pebl-1eoahz105mi`.
