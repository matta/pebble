---
id: pebl-s8rv1o1a05v
title: Don't leave a fresh clone stuck when the tasks directory is missing
status: todo
priority: 13
created_at: 2026-12-20T03:29:03.931125+00:00
modified_at: 2026-12-20T03:29:13.130295+00:00
tags:
  - bug
  - cli
---

## Problem

Git doesn't keep empty directories. If a project is committed after `pebble init` but before its first task, a fresh clone has `.pebble/` and no tasks directory. Reproduced at 3494586:

| Command in the clone | Result |
|---|---|
| `list`, `check`, `add First` | Exit 1: `Tasks directory '…/docs/pebble/' does not exist. Run 'pebble init' to initialize this project.` |
| `pebble init`, as the error says | Exit 1: `Project already initialized at …` |

The message comes from `scan_tasks_dir` in `crates/pebble/src/graph/loader.rs`. When it appears, the project normally has a `.pebble/` already, because `ensure_project` in `commands.rs` runs first and has its own message for a missing project. So the advice to run `init` is wrong there.

## Decisions

Made by the user:

- 2026-12-18: a missing tasks directory is an error that says what is wrong and how to fix it.
- 2026-12-19: correct the error message. `.gitkeep` was approved too, but in the same message the user said that they weren't sure about it and wanted to discuss it again. **Don't build it before that discussion.**

## Open questions

For the user: how should a clone without tasks work? Ideas from Claude, not decided:

1. **`init` writes a `.gitkeep`** in the tasks directory. A common convention, and it keeps the rule above as it is. It adds a file that means nothing to pebble, and doesn't help projects that exist already.
2. **`init` can be run again**, as `git init` can: it creates what is missing and changes nothing else. The current error message would then be right. The user has to run a command in each such clone.
3. **`add` creates the directory**, and the other commands still fail. A misspelled `tasks-dir` would then get a new directory without a word.
4. **A missing directory counts as empty.** The simplest to use, but it reverses the decision of 2026-12-18 and hides a misspelled `tasks-dir`.

The right error message depends on the choice.

## Notes

- `test_scan_missing_tasks_dir_fails_with_init_guidance` in `crates/pebble/src/graph/tests/load.rs` and `crates/pebble/tests/integration/cli_check_contract.rs` expect the message to mention `pebble init`.
- `docs/cli-contract.md`, under File Scanning, says that commands fail "with guidance to run `pebble init`".

## Checklist

- [ ] Discuss the options with the user
- [ ] Write the failing tests first, including one for a project without its tasks directory
- [ ] Build the choice and correct the message
- [ ] Update the line in `docs/cli-contract.md` if it is no longer true
