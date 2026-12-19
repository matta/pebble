---
id: pebl-65zt2lqhr5
title: Reconcile TaskObject.path relativity between add --json and cli-contract
status: todo
priority: 60
created_at: 2026-12-18T21:20:38.948322+00:00
modified_at: 2026-12-19T02:27:54.674236+00:00
tags:
  - docs
  - cli
---

docs/cli-contract.md defines TaskObject.path as relative to tasks-dir (matching list, next, show, and update), whereas run_add (crates/pebble/src/commands_add.rs) overrides obj.path to be relative to current_dir (per pebl-8jx5o6vhe2). Align either the contract doc or the implementation so TaskObject.path has one documented rule.

## Decisions

Made by the user on 2026-12-18:

- `TaskObject.path` is relative to the current directory in every command, so an agent can open it as it is. `add` already works this way (`pebl-8jx5o6vhe2`). Rejected: relative to the tasks directory, which the contract says today, and relative to the project root.

Settled by the agent:

- From a subdirectory, or with `-C` or `--dir`, use `..` components as needed. The path must open from the directory where the user ran pebble.
- The path in the text output of `show` follows the same rule.

## Checklist

- [ ] Return the path relative to the current directory from `list`, `next`, `search`, `show`, `add` and `update`
- [ ] Test from the project root, from a subdirectory, and with `-C` and `--dir`
- [ ] Update `docs/cli-contract.md`
- [ ] Release together with `pebl-9ck2tj70ej`, so the JSON contract breaks only once
