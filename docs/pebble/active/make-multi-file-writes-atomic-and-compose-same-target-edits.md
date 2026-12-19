---
id: pebl-65f9axpt5a
title: Make multi-file writes atomic and compose same-target edits
status: todo
priority: 30
created_at: 2026-12-18T21:20:37.478881+00:00
modified_at: 2026-12-19T02:27:54.631505+00:00
tags:
  - bug
---

Multi-file mutation paths currently write files incrementally before validating/preparing all edits:
- run_add --blocks (crates/pebble/src/commands_add.rs) creates the new task file before updating --blocks targets, leaving an orphaned file if a target update fails.
- apply_reverse_update (crates/pebble/src/commands_write.rs) writes target files inside its loop before persisting the source node.
- Passing the same target to both --blocks and --remove-blocks should compose edits cleanly rather than overwriting stale disk state.
- Reopening an archived task writes in archive/ before renaming into active/.
