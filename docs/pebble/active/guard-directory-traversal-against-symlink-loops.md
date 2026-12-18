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

TaskGraph::collect_markdown_files in crates/pebble/src/graph.rs checks path.is_dir(), which follows symlinks. A directory symlink loop (e.g. active/loop -> ..) causes infinite recursion / stack overflow. Define an explicit symlink policy (file symlinks, directory symlinks, broken symlinks) and prevent traversal cycles.
