---
id: pebl-2oid2dviswn
title: Keep the caller's environment out of the integration tests
status: done
created_at: 2026-12-20T03:09:42.650796+00:00
modified_at: 2026-12-20T22:56:56.109212+00:00
resolved_at: 2026-12-20T22:56:56.109202+00:00
---

## Problem

`TestEnv::pebble()` in `crates/pebble/tests/integration/support.rs` clears `CLICOLOR_FORCE`, `NO_COLOR` and `RUST_BACKTRACE`. Two gaps remain, both older than that.

Tests that build their own `Command::new(cargo_bin!())` still get the caller's environment. `CLICOLOR_FORCE=1 cargo test --workspace` fails four of them, because clap colors its output:

- `cli_errors::test_issue_subcommand_has_no_suggestion`
- `cli_help::test_config_help_commands_have_one_line_summaries`
- `cli_help::test_top_level_help_commands_have_one_line_summaries`
- `cli_stdin::test_help_documents_stdin_for_each_body_flag`

Nothing clears `PEBBLE_CONFIG`, so `PEBBLE_CONFIG=/nope.toml cargo test --workspace` fails 163 of the 221 integration tests.

## Suggested fix

Suggested by Claude, not decided: add a function to `support.rs` that returns a command with all of these variables cleared. Use it in `TestEnv::pebble()` and in place of every `Command::new(cargo_bin!())`.

## How to verify

`cargo test --workspace` passes with each of `CLICOLOR_FORCE=1`, `NO_COLOR=1`, `RUST_BACKTRACE=1` and `PEBBLE_CONFIG=/nope.toml` set.

## Outcome

- `support::pebble()` returns a command with `CLICOLOR_FORCE`, `NO_COLOR`, `PEBBLE_CONFIG` and `RUST_BACKTRACE` removed. `TestEnv::pebble()` and every test that built `Command::new(cargo_bin!())` itself now use it. The `sh` that runs the heredoc examples in `cli_stdin` has them removed too, through `support::remove_env_vars_that_change_output`.
- `support::test_pebble_removes_env_vars_that_change_output` checks the list with `Command::get_envs`. It failed on `PEBBLE_CONFIG` before the fix.
- Verified on 2026-12-20: `cargo test --workspace` passes, 440 tests, with none of the variables set and with each of `CLICOLOR_FORCE=1`, `NO_COLOR=1`, `RUST_BACKTRACE=1` and `PEBBLE_CONFIG=/nope.toml`.
- Nothing stops a new test from building its own `Command::new(cargo_bin!())` again.
