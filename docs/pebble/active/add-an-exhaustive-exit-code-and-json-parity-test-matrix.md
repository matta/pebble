---
id: pebl-1gk2tn7o3mx
title: Add an exhaustive exit-code and --json parity test matrix
status: canceled
created_at: 2026-12-21T00:44:17.355346+00:00
modified_at: 2026-12-21T04:27:11.137561+00:00
resolved_at: 2026-12-21T04:27:11.137540+00:00
needs:
  - pebl-06wevugvi6i
  - pebl-7tqipe17w3w
  - pebl-h7wjjml46ml
tags:
  - cli
  - exit-codes
  - tests
---

## Problem

Exit-code tests are currently spread across many per-command integration test files (`cli_errors.rs`, `cli_ux.rs`, `cli_search.rs`, `cli_missing_tasks_dir.rs`, `cli_closed_output.rs`, etc.), with no single contract matrix asserting that every command obeys the `0`/`1`/`2` exit-code policy and exits identically with and without `--json`.

Historically, drift crept in through piecemeal PRs (e.g., `next --json` exiting `0` while plain `next` exited `1` from `ce8f0db` to `93a1220`, `list --sort` staying exit `1`, and `--dir <file>` vs `--dir <missing>` disagreeing).

## Approach

Add a dedicated table-driven integration test suite (e.g. `crates/pebble/tests/integration/cli_exit_codes.rs`) that exercises the full `docs/cli-contract.md` exit-code matrix across all subcommands (`list`, `next`, `search`, `show`, `add`, `update`, `archive`, `check`, `check --fix`, `init`, `config get`, `guide`, `help-json`):

1. **Format invariance**: For every command and scenario, run both plain and `--json` invocations and assert `plain.status.code() == json.status.code()`.
2. **Exact contract codes**: Assert `0` (success / empty queries), `1` (runtime errors: missing project, corrupt config, corrupt task file, duplicate IDs, missing named task ID, `check` findings, missing/unreadable/non-directory `-C`/`--config`/`--dir`), `2` (usage errors: invalid flags/values, unknown `config get` key, invalid `list --sort`, blank inline args, invalid tag, invalid `init --dir`/`--issue-prefix`), and `1 | 2` (with `plain == --json`) for borderline cases such as blank stdin via `--body -` / `--append-body -` per `docs/cli-contract.md`.
3. **Stream purity**: Assert `stdout` is empty on all non-zero exits except diagnostic JSON commands (`check --json`, `check --fix --json`), and `stderr` is non-empty on all errors (except quiet stdout `BrokenPipe`).

## Checklist

- [ ] Add table-driven exit-code & `--json` parity integration tests covering every subcommand and failure class
- [ ] Verify every row asserts both exact exit code (`0`, `1`, `2`) and `plain == --json` exit-code equality
- [ ] Verify new tests pass cleanly with `just check && just test`

## How to verify

`cargo test -p pebble --test integration cli_exit_codes && just gauntlet`

## Decisions

- Canceled by the user on 2026-12-20 at `4242d27`. The four preceding structural refactors (`pebl-06wevugvi6i`, `pebl-7tqipe17w3w`, `pebl-t6tqnve98fb`, `pebl-h7wjjml46ml`) now enforce `--json` exit-code parity and usage-vs-runtime error classification at the type level, and the existing unit (`cli_error.rs`, `cli/tests.rs`, `config/tests.rs`, `render/tests/`) and integration (281 tests, 102 `status.code()` assertions across 20 files) suites already cover the exit-code contract. An exhaustive `subcommands × failure-classes × formats` subprocess matrix has low marginal benefit relative to its implementation, maintenance, and CI runtime cost.
