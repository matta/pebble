---
id: pebl-65f9axpt5a
title: Make multi-file writes atomic and compose same-target edits
status: done
priority: 30
created_at: 2026-12-18T21:20:37.478881+00:00
modified_at: 2026-12-19T03:57:45.520170+00:00
resolved_at: 2026-12-19T03:57:45.520156+00:00
tags:
  - bug
---

Multi-file mutation paths currently write files incrementally before validating/preparing all edits:
- run_add --blocks (crates/pebble/src/commands_add.rs) creates the new task file before updating --blocks targets, leaving an orphaned file if a target update fails.
- apply_reverse_update (crates/pebble/src/commands_write.rs) writes target files inside its loop before persisting the source node.
- Passing the same target to both --blocks and --remove-blocks should compose edits cleanly rather than overwriting stale disk state.
- Reopening an archived task writes in archive/ before renaming into active/.

## Decisions

Settled by the agent on 2026-12-18:

- Validate and prepare every edit in memory, merged into one edit per file, before writing anything. Write each file to a temporary file in the same directory, then rename it.
- Don't add a journal or rollback. A crash between two renames can still leave some files updated, but never a half-written one.
- When the same ID is passed to `--blocks` and `--remove-blocks`, the removal wins. `--add-need` with `--remove-need` already works that way.

Settled by Matt on 2026-12-18:

- Use the `tempfile` crate, until now only a test dependency, for the temporary files.

## Result

- `add`, `update` and `check --fix` describe their changes as a list of `TaskEdit`s. `apply` in `task_write.rs` stages them all, then commits them.
- Reopening an archived task moves the file first, then replaces its content. A crash in between leaves a closed task in `active/`, which is valid.
