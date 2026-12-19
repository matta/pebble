---
id: pebl-65zt2lqhr5
title: Reconcile TaskObject.path relativity between add --json and cli-contract
status: done
priority: 10
created_at: 2026-12-18T21:20:38.948322+00:00
modified_at: 2026-12-19T18:50:41.968082+00:00
resolved_at: 2026-12-19T18:50:41.968046+00:00
tags:
  - docs
  - cli
  - bug
---

docs/cli-contract.md defines TaskObject.path as relative to tasks-dir (matching list, next, show, and update), whereas run_add (crates/pebble/src/commands_add.rs) overrides obj.path to be relative to current_dir (per pebl-8jx5o6vhe2). Align either the contract doc or the implementation so TaskObject.path has one documented rule.

A path such as `active/foo.md` doesn't open from the repository root. It also makes `git log -- <path>` find nothing, without an error.

## Decisions

Made by the user on 2026-12-18:

- `TaskObject.path` is relative to the current directory in every command, so an agent can open it as it is. `add` already works this way (`pebl-8jx5o6vhe2`). Rejected: relative to the tasks directory, which the contract says today, and relative to the project root.

Made by the user on 2026-12-19:

- Build this next, without waiting for `pebl-9ck2tj70ej`. Pebble has no releases yet, so a second change to the JSON contract costs little.

Settled by the agent:

- From a subdirectory, or with `-C` or `--dir`, use `..` components as needed. The path must open from the directory where the user ran pebble.
- The path in the text output of `show` follows the same rule, and so do `show --path-only` and `moved_to` in `archive --json`.

## Checklist

- [x] Return the path relative to the current directory from `list`, `next`, `search`, `show`, `add` and `update`
- [x] Do the same for `show --path-only`, with and without `--json`, and for `moved_to` in `archive --json`
- [x] Use `..` in `add` too, which prints an absolute path from a subdirectory today
- [x] Update the help for `show --path-only`, which says the path is relative to tasks-dir
- [x] Test from the project root, from a subdirectory, and with `-C` and `--dir`
- [x] Update `docs/cli-contract.md`

## Outcome

- `display_path_from` in `crates/pebble/src/task_io.rs` formats every path, relative to the new `RunContext::invocation_dir`, which is recorded before `-C` takes effect.
- It keeps a `..` that the user typed in `--dir`, because the directory before it may be a symlink. So `-C src --dir ../tasks` gives `src/../tasks/...`, which opens.
- `pebble check` still has its own rule for `file`. Filed as `pebl-kvv7kshhbi`.
