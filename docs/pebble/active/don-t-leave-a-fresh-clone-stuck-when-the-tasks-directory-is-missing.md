---
id: pebl-s8rv1o1a05v
title: Don't leave a fresh clone stuck when the tasks directory is missing
status: done
priority: 13
created_at: 2026-12-20T03:29:03.931125+00:00
modified_at: 2026-12-20T04:26:04.633501+00:00
resolved_at: 2026-12-20T04:26:04.633489+00:00
tags:
  - bug
  - cli
---

## Problem

A project whose tasks directory is missing is stuck. Every command says to run `pebble init`, and `pebble init` says `Project already initialized`. The message comes from `scan_tasks_dir` in `crates/pebble/src/graph/loader.rs`.

Git only stores files, so it removes directories that become empty. Reproduced at 75d0252, all without a mistake by the user:

- `git clone` or `git worktree add` of a project that was committed before its first task
- `git clean -fd` right after `pebble init`
- `git switch` from the branch with the first task back to `main`
- `git stash -u` of the first task
- `git rm` of the only task

`active/` and `archive/` don't have this problem, because commands create them when needed and read a missing one as empty. Only `tasks-dir` itself is treated differently.

## Decisions

All from 2026-12-19, approved by the user after going through the scenarios and similar tools. They replace the decision of 2026-12-18 that a missing tasks directory is an error in every command.

1. **A missing tasks directory holds no tasks.** Commands that use tasks warn and carry on. Commands that write a task create the directories they need.
2. **`check` reports a missing tasks directory and fails**, so that CI notices it.
3. **`init` creates what is missing and never changes what is there**, like `git init`. It prints each path it creates, so a misspelled `tasks-dir` is visible. If nothing is missing, it says so and exits 0.
4. **`init` writes a first task**, "Initialize pebble" with status `done`, unless there are tasks already. Git would drop an empty directory. The user prefers this to a `.gitkeep`, because it means something and shows how pebble works.
5. **A directory named with `--dir` must exist.** It is a usage error otherwise, as for a file named with `--config`.

In a project that has a config file, `init` ignores `--issue-prefix` and `--dir` with a warning, as `git init` does for `--initial-branch`.

Not handled on purpose: `init` inside another project creates a nested one without a word, as `git init` does.

This is pebble's first warning. It fits because it isn't the only signal: `check` fails for the same reason. Unknown keys stay silent outside `check`, because a newer pebble may have written them.

Only a path where nothing exists counts as missing. A file, a dangling symlink or a directory that can't be read stays an error.

### When the config is there but the tasks directory isn't

| Command | Warns | What happens | Creates the directory | Exit |
|---|---|---|---|---|
| `list`, `archive`, `next --json` | yes | Same as without tasks | no | 0 |
| `next`, `search` | yes | Finds nothing | no | 1, until pebl-2ji8xlme6g4 |
| `show`, `update` | yes | Task not found | no | 1 |
| `add` | yes | Creates the task | yes | 0 |
| `add --blocks <id>` | yes | No such task to block | no | 2 |
| `check`, `check --fix` | no | Reports the missing directory | no | 1 |
| `init` | no | Writes the first task | yes | 0 |
| `config get`, `guide`, `help`, `help-json` | no | Don't read tasks | no | 0 |

The warning goes to `stderr`, also with `--json`:

    Warning: tasks directory 'docs/pebble' does not exist. Run 'pebble init' to create it.

### What `init` prints

New project:

    Initialized pebble project in /home/me/app
    Created .pebble/config.toml
    Created .pebble/AGENTS.md
    Created docs/pebble/active/initialize-pebble.md

Fresh clone without the tasks directory:

    Pebble project already exists in /home/me/app
    Created docs/pebble/active/initialize-pebble.md

Nothing missing, with a flag that is ignored:

    Warning: ignored --dir, because .pebble/config.toml already exists
    Pebble project already exists in /home/me/app

All exit 0 and print to `stderr`. `--json` lists the same paths in a new `created` field.

## Similar tools

The user asked for tools of any kind that have an init step and then keep files in a directory. From their source code, read on 2026-12-19:

| Tool | Read with the directory missing | Write with it missing | What `init` leaves in it |
|---|---|---|---|
| towncrier | same as empty | creates it | |
| Alembic (`versions/`) | same as empty | creates it | nothing |
| dstask | same as empty | creates it | |
| adr-tools | error | creates it | a real first record, "Record architecture decisions" |
| sqlx | error | creates it | |
| dbmate | error | creates it | |
| changie | error | creates it | `.gitkeep` |
| goose | error | | a first migration, "initial" |
| Diesel | | | `.keep` |
| changesets | error | | `README.md` and `config.json` |

- Nearly every tool creates the directory when it writes. Reading is where they differ.
- The tools that fail on reading mostly have `init` leave a file behind. Two of them leave a real first entry.
- towncrier's `build` used to fail on a missing directory. Its issue #538 reported that as a bug, and 24.7.0 made missing the same as empty.

## Current state

Built on the branch `missing-tasks-dir` on 2026-12-19. `init` is in `crates/pebble/src/commands_init.rs`, and the warning and the `--dir` error are in `crates/pebble/src/commands/context.rs`.

Claude chose these while building. The decisions above don't cover them:

- In a subdirectory, the warning and `check` say `Run 'pebble -C .. init'`, with the path to the project. Plain `pebble init` would create a nested project there.
- `init` uses the config file from `--config` or `PEBBLE_CONFIG`, as other commands do, and then doesn't create `.pebble/config.toml`. Before, it ignored both. Otherwise `init` would not create the directory that the warning is about.
- `init` checks the config, `--dir` and the tasks directory before it writes anything. A task file that doesn't load counts as a task, so `init` doesn't add a first one next to it.
- The first task has a short body that points to `pebble guide`.
- `init --dir <path>` still creates the path. Rule 5 is for the commands that use tasks.

## Notes

Found while reading the code at 75d0252, before this was built.

- `dispatch_command` in `main.rs` calls `ctx.ensure_project()` before every command that uses tasks. That is one place for both the warning and the `--dir` error. `RunContext` doesn't record yet whether `tasks_dir` came from `--dir`.
- `scan_tasks_dir` in `graph/loader.rs` can return an empty scan when nothing is at the path. Strip a trailing slash before looking: with the default `docs/pebble/`, a file or a dangling symlink there is reported as "does not exist" today.
- `check` and `check --fix` both go through `collect_diagnostics` in `commands_diagnostics.rs`, so the new finding belongs there. `scan_for_check` adds unknown config keys as notes to the missing-directory error. Those become ordinary findings next to the new one.
- `--config` or `PEBBLE_CONFIG` can name another config file, so don't write `.pebble/config.toml` in messages that could be about that one.
- `add` already creates the whole path, through `create_task_dir`.
- `run_init` creates `.pebble/` before it validates `--dir`, so a rejected `--dir` leaves an empty `.pebble/` behind. With rule 3 it should validate first.
- `run_add` builds its ID and frontmatter inline. `init` needs the same for the first task, so extract that.

Tests that expect the old behavior:

- `test_scan_missing_tasks_dir_fails_with_init_guidance` in `graph/tests/load.rs`
- `test_check_missing_tasks_dir_and_file_dir_fail_with_guidance` in `cli_check_contract.rs`
- `test_check_names_unknown_config_key_when_tasks_dir_is_missing` in `cli_config.rs`
- `test_init_generates_useful_agents_md` in `cli_init.rs`, which expects no `active/` after `init`

Docs to change: File Scanning, `pebble init` and the checks of `pebble check` in `docs/cli-contract.md`, and the help for `init` in `cli.rs`. The contract should also say when pebble may warn.

## Checklist

- [x] Go through the scenarios and compare similar tools
- [x] Agree on the design with the user
- [x] Write the failing tests first
- [x] Build it
- [x] Update `docs/cli-contract.md` and the help for `init`
