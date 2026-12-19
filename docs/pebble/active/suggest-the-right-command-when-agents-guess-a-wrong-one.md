---
id: pebl-k56ntc3jex
title: Suggest the right command when agents guess a wrong one
status: done
priority: 40
created_at: 2026-12-19T02:15:28.728979+00:00
modified_at: 2026-12-19T19:04:23.196354+00:00
resolved_at: 2026-12-19T19:04:23.196340+00:00
tags:
  - cli
  - agent-ux
---

Finding 3 of issue #352.

## Problem

Agents tried `new`, `create`, `ready`, `done`, `issue` and `fix`. `ready` came up in three separate sessions. Except for close spellings, the error only says `unrecognized subcommand`, so the agent has to go back to `--help`.

## Checklist

- [x] Suggest the right command in the error:
  - `ready` -> `list --is-ready`
  - `done <id>` -> `update <id> --status done`
  - `fix` -> `check --fix`
- [x] Make `new` and `create` aliases of `add`
- [x] Update `docs/cli-contract.md` to match

## Notes

- Adding the `create` alias caused clap to suggest `'create'` for `ready`, so `main.rs` replaces clap's output for matched guesses with a single targeted tip.
- `done <id>` skips global flags and their values (including `--dir done ready`) and falls back to `<id>` when no ID argument is provided.

## Verify

A test runs each guessed command and checks the suggestion. Those commands still exit with a usage error. `new` and `create` behave exactly like `add`.

## Decisions

Made by the user on 2026-12-18:

- `new` and `create` are real aliases of `add`, because their meaning is obvious and an alias saves a retry. Rejected: only suggesting `add` in the error.

Settled by the agent:

- `ready`, `done` and `fix` only get a suggestion, because each maps to a command with flags.
- `issue` gets neither, because it's unclear what it should do.
- List the aliases in `docs/cli-contract.md`, as `ls` is.
