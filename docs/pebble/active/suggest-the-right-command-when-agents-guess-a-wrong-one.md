---
id: pebl-k56ntc3jex
title: Suggest the right command when agents guess a wrong one
status: todo
priority: 40
created_at: 2026-12-19T02:15:28.728979+00:00
modified_at: 2026-12-19T02:27:54.646380+00:00
tags:
  - cli
  - agent-ux
---

Finding 3 of issue #352.

## Problem

Agents tried `new`, `create`, `ready`, `done`, `issue` and `fix`. `ready` came up in three separate sessions. Except for close spellings, the error only says `unrecognized subcommand`, so the agent has to go back to `--help`.

## Checklist

- [ ] Suggest the right command in the error:
  - `new`, `create` -> `add`
  - `ready` -> `list --is-ready`
  - `done <id>` -> `update <id> --status done`
  - `fix` -> `check --fix`
- [ ] Decide whether `new` and `create` should be real aliases of `add` instead, since `list` already has `ls`
- [ ] Update `docs/cli-contract.md` to match

## Verify

A test runs each guessed command and checks the suggestion. The exit code is still that of a usage error, unless the command became an alias.
