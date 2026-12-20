---
id: pebl-vjg3127qe8k
title: Restrict task IDs and generated filenames to safe characters
status: done
created_at: 2026-12-20T02:55:00.609098+00:00
modified_at: 2026-12-20T17:39:18.983017+00:00
resolved_at: 2026-12-20T17:39:18.982967+00:00
tags:
  - cli
---

## Problem

An ID can hold any non-blank text. An invisible character in one makes the task hard to address: in a test with Haiku agents, four of five typed `demo-r2s` for an ID with a hidden U+009B, and got "not found". See "Can agents read it?" in `pebl-z5qhkimoq6e`.

Tested at 533ef96:

- `pebble check` passes IDs with U+009B, a zero-width space, a no-break space or a Cyrillic `а`.
- `init --issue-prefix` accepts anything, and `add` then builds IDs from it: `a b-fk2xa4if`, `a/../b-wxpxklr4`, and `-hkpwq2e0` for an empty prefix. A hand-edited `config.toml` has the same effect.

Generated filenames are nearly right already. `slugify` gave only `a-z`, `0-9`, `-` and `_`, with no leading `-`, for every Unicode character. The gap is names that Windows reserves: the titles `CON`, `nul`, `com1` and `LPT9.` give `con.md`, `nul.md`, `com1.md` and `lpt9.md`, though `docs/cli-contract.md` promises cross-platform safety.

## Decisions

Made by the user on 2026-12-19:

- Hardening tags, IDs and the filenames that Pebble chooses is enough for now. Tags are `pebl-n4rgzy0laoc`. Other invisible text in output is deferred to its own task.

Made by the user on 2026-12-20:

- Task IDs must start with an ASCII letter or digit and contain only ASCII letters, digits, `-`, and `_` (`[A-Za-z0-9][A-Za-z0-9_-]*`). Underscore is kept for task IDs so historical nanoid IDs such as `pebl-fFdi_z` remain valid.
- `issue-prefix` must start with an ASCII letter or digit and contain only ASCII letters, digits, and `-` (`[A-Za-z0-9][A-Za-z0-9-]*`, no `_`).
- A bad non-blank ID in an existing task file is reported by `pebble check` (exit 1; `check --fix` is report-only and never rewrites IDs), while other commands still load and work on the task. Blank IDs remain load errors.
- A bad `issue-prefix` is rejected by `init --issue-prefix` with a usage error (exit 2), refused by `add` and by `init` when creating a first task from an existing config, and reported as a finding by `pebble check` (exit 1). Read commands still work.
- Windows reserved device names in `slugify` (`con`, `prn`, `aux`, `nul`, `com0`–`com9`, `lpt0`–`lpt9`) append `-task` (e.g. `con` -> `con-task`).

## Checklist

- [x] Get the user's answers
- [x] Write the failing tests first
- [x] Report bad IDs in `pebble check`
- [x] Refuse a bad `issue-prefix`
- [x] Avoid names that Windows reserves in `slugify`
- [x] Specify the rule in `docs/schema.md` and `docs/cli-contract.md`
