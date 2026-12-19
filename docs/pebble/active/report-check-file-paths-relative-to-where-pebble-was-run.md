---
id: pebl-kvv7kshhbi
title: Report check file paths relative to where pebble was run
status: todo
created_at: 2026-12-19T18:50:41.554316+00:00
tags:
  - cli
  - bug
---

`file` in `pebble check` findings follows a different rule from the task paths in other commands, which are relative to the directory where the user ran pebble (`pebl-65zt2lqhr5`, "Output Paths" in `docs/cli-contract.md`).

`display_rel_path` in `crates/pebble/src/commands_diagnostics.rs` strips `ctx.current_dir`. With a malformed `docs/pebble/active/bad.md` in the project `proj/`:

- `pebble check` from `proj/` reports `docs/pebble/active/bad.md`, which is right.
- `pebble check` from `proj/src/` reports an absolute path. It opens, but other commands would print `../docs/pebble/active/bad.md`.
- `pebble -C proj check` from the parent of `proj/` reports `docs/pebble/active/bad.md`, which doesn't open from there.

The contract doesn't say what `file` is relative to.

## Suggested fix

Replace `display_rel_path` with `display_path_from(&ctx.invocation_dir, ...)`, which also leaves `RunContext::current_dir` unused outside `load`. Add `file` to "Output Paths" in the contract.

Load errors from other commands (`crates/pebble/src/graph/loader.rs`) print absolute paths. Those always open, so they can stay.
