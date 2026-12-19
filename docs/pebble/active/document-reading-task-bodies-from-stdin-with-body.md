---
id: pebl-ptxyyft94h
title: Document reading task bodies from stdin with --body -
status: done
priority: 10
created_at: 2026-12-19T02:15:28.699155+00:00
modified_at: 2026-12-19T02:48:02.625514+00:00
resolved_at: 2026-12-19T02:48:02.625499+00:00
tags:
  - docs
  - agent-ux
---

Finding 1 of issue #352.

## Problem

`add --body -`, `update --body -` and `update --append-body -` already read stdin (`read_stdin_if_dash` in `commands.rs`, planned in `pebl-vtz46af5jv`). `--help`, `help-json` and `docs/cli-contract.md` never say so.

Agents therefore write a temp file and pass `--body "$(cat file)"`. In one session, a backticked word inside a double-quoted `--append-body` ran as a shell command. The word was dropped from the task, and the update still exited 0.

## Checklist

- [x] Document `-` in the `--help` text of all three flags
- [x] Document `-` in `help-json`
- [x] Document `-` in `docs/cli-contract.md`
- [x] Add a quoted heredoc example (`--body - <<'EOF'`) to the help for `add` and `update`

## Verify

Tests assert that the help text and `help-json` mention stdin for each flag. Body text containing backticks and `$` survives a quoted heredoc unchanged.
