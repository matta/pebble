---
{
  "id": "pebl-4atdnmbyy7",
  "title": "Guard directory traversal against symlink loops",
  "status": "todo",
  "created_at": "2026-12-18T21:20:36.971083+00:00",
  "tags": [
    "bug"
  ]
}
---

`visit_dir_entry` in `crates/pebble/src/graph/loader.rs` follows directory symlinks via `fs::metadata(&path)` and recurses with `scan_dir_recursive` without tracking visited directories. A directory symlink loop (e.g. active/loop -> ..) causes infinite recursion / stack overflow. Define an explicit symlink policy (file symlinks, directory symlinks, broken symlinks) and prevent traversal cycles.

## Decisions

Made by the user on 2026-12-18:

- Any symlink under `tasks-dir` is an error that names the path, so loops are impossible and nothing is skipped silently. Rejected: following symlinks to files only, and following everything with loop detection.

Settled by the agent:

- This covers symlinks to files, to directories and to nothing, whatever their extension. That changes today's behavior for broken symlinks that aren't `.md` files, which are ignored (`test_scan_detects_broken_md_symlink_as_error`).
- `tasks-dir` itself, and the directories above it, may be symlinks.
