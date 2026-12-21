---
id: pebl-2ji8xlme6g4
title: Make --json change only the format, not the exit code
status: done
created_at: 2026-12-20T04:14:15.217535+00:00
modified_at: 2026-12-21T00:12:31.300211+00:00
resolved_at: 2026-12-21T00:12:31.300183+00:00
tags:
  - cli
---

## Problem

When a command finds no tasks, its exit code depends on the command and on `--json`. Seen at 75d0252 in a project without tasks:

| Command | Plain | `--json` |
|---|---|---|
| `list` | exit 0 | exit 0, `{"tasks":[]}` |
| `next` | exit 1, `No ready tasks found.` | exit 0, `{"tasks":[]}` |
| `search x` | exit 1, `No tasks found matching query 'x'` | exit 1, nothing on `stdout` |

The code is `run_next` in `crates/pebble/src/commands.rs` and `run_search` in `crates/pebble/src/commands/listing.rs`.

The difference in `next` looks like an accident:

- 8250463 (2026-02-23) made an empty `next` exit 1 in both modes, so that scripts can loop on it.
- ce8f0db (2026-03-03) moved the JSON output ahead of the check for an empty result. The commit message doesn't mention exit codes.
- 3f1b893 (2026-12-19) kept that as `tasks.is_empty() && !ctx.json`.

## Decisions

Approved by the user on 2026-12-19, as proposed by Claude:

- `--json` changes the format, never the exit code.
- Finding nothing is not an error. `list`, `next` and `search` exit 0, and with `--json` they print `{"tasks":[]}`. Without it, `next` and `search` still say on `stderr` that they found nothing.
- `show` and `update` still exit 1 for an unknown ID, because the user named something that doesn't exist.

Accepted cost: a script that runs plain `pebble next` until it fails no longer stops. Rejected: exit 1 for an empty `next` and `search` in both modes, as `grep` does, because agents tend to take that for a broken command.

Expanded scope approved on 2026-12-20 to make exit codes consistent across all commands:

- Missing target task IDs in `--blocks` and `--remove-blocks` exit 1 (`NotFoundError`), matching `show` and `update`.
- Invalid `list --sort` field exits 2 (`UsageError`), matching other invalid option values.
- Unenterable `-C` directory exits 2 (`UsageError`), matching `--config` and `--dir`.
- `next --limit 0` checks whether ready tasks exist before truncating to `limit`, so it doesn't falsely print `No ready tasks found.`.

## Checklist

- [x] Write the failing tests first. `test_next_stdout_is_clean_when_no_tasks` in `cli_ux.rs` and the no-match tests in `cli_search.rs` expect exit 1 today.
- [x] Change `next` and `search`
- [x] Look for other commands whose exit code depends on `--json` (audited all commands; also aligned `--blocks`/`--remove-blocks`, `list --sort`, and `-C`)
- [x] State the rule in `docs/cli-contract.md`, under Exit Codes
