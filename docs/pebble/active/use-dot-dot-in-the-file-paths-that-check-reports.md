---
id: pebl-kvv7kshhbi
title: Use .. in the file paths that check reports
status: done
created_at: 2026-12-19T18:50:41.554316+00:00
modified_at: 2026-12-20T04:39:29.930489+00:00
resolved_at: 2026-12-20T04:39:29.930461+00:00
tags:
  - cli
  - bug
---

`file` in `pebble check` findings follows a different rule from the task paths in other commands, which are relative to the current directory, with `..` where needed (`pebl-65zt2lqhr5`, "Output Paths" in `docs/cli-contract.md`).

`display_rel_path` in `crates/pebble/src/commands_diagnostics.rs` strips `ctx.current_dir`. With a malformed `docs/pebble/active/bad.md` in the project `proj/`:

- `pebble check` from `proj/` reports `docs/pebble/active/bad.md`, which is right.
- `pebble check` from `proj/src/` reports an absolute path. It opens, but other commands would print `../docs/pebble/active/bad.md`.

The contract doesn't say what `file` is relative to.

## Suggested fix

Replace `display_rel_path` with `display_path_from(&ctx.current_dir, ...)`. Add `file` to "Output Paths" in the contract.

Load errors from other commands (`crates/pebble/src/graph/loader.rs`) print absolute paths. Those always open, so they can stay.

## Result

Done as suggested. `display_path_from` needs absolute paths, and a relative `--config` path reached the finding as typed, so it is now joined to the current directory first. Tests are in `crates/pebble/tests/integration/cli_paths.rs`.
