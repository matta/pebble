---
id: pebl-h7wjjml46ml
title: Separate command execution from rendering so --json cannot affect exit codes
status: done
created_at: 2026-12-21T00:44:06.052469+00:00
modified_at: 2026-12-21T03:42:41.144495+00:00
resolved_at: 2026-12-21T03:42:41.144467+00:00
needs:
  - pebl-t6tqnve98fb
tags:
  - cli
  - exit-codes
  - refactor
---

## Problem

Every command handler currently receives `ctx.json: bool` (via `RunContext` or directly) and mixes domain execution, formatting, stdout/stderr writes, and exit-code decisions (`Ok(())` vs `Err(...)`) inside the same function.

That coupling directly caused a 9-month exit-code bug: commit `ce8f0db` (2026-03-03) moved `if ctx.json { ... return Ok(()); }` ahead of `if tasks.is_empty() { return Err(...); }` in `run_next`, silently making `pebble next --json` exit `0` while plain `pebble next` exited `1`. Commit `3f1b893` (2026-12-19) preserved it as `if tasks.is_empty() && !ctx.json`, and it wasn't fixed until `93a1220` (`pebl-2ji8xlme6g4`).

Other symptoms visible at commit `93a1220`:

- `run_next` (`crates/pebble/src/commands.rs:115-123`) and `run_search` (`crates/pebble/src/commands/listing.rs:265-291`) still branch on `if ... && !ctx.json { ... return Ok(()); }` inside execution logic.
- `run_check` (`crates/pebble/src/commands_diagnostics.rs:73-80`) and `run_fix` (`crates/pebble/src/commands_fix.rs:54-58`) emit stdout/stderr first and then fabricate `Err(eyre!("Check failed..."))` solely to exit `1`.
- `run_archive` (`crates/pebble/src/commands_archive.rs:46-55`) has to manually coordinate `moved.and(printed)` so partial moves are still printed before returning an error.

## Approach

Make "`--json` changes the exit code" unrepresentable at compile time by splitting execution from rendering:

1. Remove `json: bool` from `RunContext` and all `run_*` command functions.
2. Have commands return `Result<CommandOutcome, CliError>` where:
   - `CommandOutcome::Ok(CommandOutput)` exits `0` after rendering.
   - `CommandOutcome::FailedWithOutput(CommandOutput)` renders `output` (e.g. `check` / `check --fix` findings) and then exits `1`.
   - Partial archive failures use an explicit `CliError` variant (e.g. `CliError::PartialArchive { archived, cause }`) so the top-level runner renders the moved entries and then reports `cause`.
3. Centralize all output formatting in a single `render(output: CommandOutput, format: OutputFormat, out: &mut Stdout) -> Result<(), StdoutError>` function that exhaustively handles `OutputFormat::Human | OutputFormat::Json` and can *only* fail with `StdoutError` (never domain/usage errors).

Because execution never sees `OutputFormat`, a command cannot branch its success/failure on `--json`.

## Decisions

- Preserve the trailing `Error: Check failed: graph has issues.` / `Error: Check --fix failed: unresolved findings remain.` stderr line when `CommandOutcome::FailedWithOutput` reports `check` / `check --fix` findings, keeping the refactor strictly behavior-preserving, leaving `cli_check.rs` untouched, and keeping `stderr` non-empty on `check --json` failures.

## Checklist

- [x] Settle `check` / `check --fix` trailing stderr message question with the user
- [x] Define `OutputFormat`, `CommandOutput`, and `CommandOutcome`
- [x] Write unit tests (TDD) verifying `render` produces identical text/JSON output for each `CommandOutput` variant
- [x] Refactor command handlers (`list`, `next`, `search`, `show`, `add`, `update`, `archive`, `check`, `fix`, `init`, `config get`, `guide`, `help-json`) to return `Result<CommandOutcome, CliError>` without seeing `OutputFormat`
- [x] Remove `json: bool` from `RunContext` and route all stdout rendering through `render(..., &mut Stdout)` in `main.rs`

## How to verify

`just check && just test`
