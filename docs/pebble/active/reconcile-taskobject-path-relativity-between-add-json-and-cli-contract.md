---
id: pebl-65zt2lqhr5
title: Reconcile TaskObject.path relativity between add --json and cli-contract
status: todo
priority: 10
created_at: 2026-12-18T21:20:38.948322+00:00
modified_at: 2026-12-19T18:30:16.750467+00:00
tags:
  - docs
  - cli
  - bug
---

docs/cli-contract.md defines TaskObject.path as relative to tasks-dir (matching list, next, show, and update), whereas run_add (crates/pebble/src/commands_add.rs) overrides obj.path to be relative to current_dir (per pebl-8jx5o6vhe2). Align either the contract doc or the implementation so TaskObject.path has one documented rule.

A path such as `active/foo.md` doesn't open from the repository root. It also makes `git log -- <path>` find nothing without an error, which breaks the check for unmerged work in `.claude/skills/next-pebble/SKILL.md`.

## Decisions

Made by the user on 2026-12-18:

- `TaskObject.path` is relative to the current directory in every command, so an agent can open it as it is. `add` already works this way (`pebl-8jx5o6vhe2`). Rejected: relative to the tasks directory, which the contract says today, and relative to the project root.

Made by the user on 2026-12-19:

- Build this next, without waiting for `pebl-9ck2tj70ej`. Pebble has no releases yet, so a second change to the JSON contract costs little.

Settled by the agent:

- From a subdirectory, or with `-C` or `--dir`, use `..` components as needed. The path must open from the directory where the user ran pebble.
- The path in the text output of `show` follows the same rule, and so do `show --path-only` and `moved_to` in `archive --json`.

## Checklist

- [ ] Return the path relative to the current directory from `list`, `next`, `search`, `show`, `add` and `update`
- [ ] Do the same for `show --path-only`, with and without `--json`, and for `moved_to` in `archive --json`
- [ ] Use `..` in `add` too, which prints an absolute path from a subdirectory today
- [ ] Update the help for `show --path-only`, which says the path is relative to tasks-dir
- [ ] Test from the project root, from a subdirectory, and with `-C` and `--dir`
- [ ] Update `docs/cli-contract.md`
- [ ] Check that the `git log` command in the `next-pebble` skill finds an unmerged branch when given the printed path
