---
id: pebl-t6tqnve98fb
title: >-
  Replace eyre downcasting with typed CliError, CliExit, and StdoutError and seal
  io::stdout()
status: done
created_at: 2026-12-21T00:43:54.609642+00:00
modified_at: 2026-12-21T00:54:06.969012+00:00
resolved_at: 2026-12-21T00:54:06.968972+00:00
tags:
  - cli
  - exit-codes
  - refactor
---

## Problem

Every command currently returns opaque `eyre::Result<()>`, and `main.rs` reconstructs exit codes and formatting after the fact via dynamic downcasting (`crates/pebble/src/main.rs:169-222`). This has caused repeated regressions (e.g., `b81727d` misusing `UsageError` to suppress stack traces and changing `--blocks` exit code from `1` to `2`) and leaves fragile invariants enforced only by code review:

Seen at commit `93a1220`:

1. **Silent default to exit `1`**: Any unclassified `eyre!(...)` or `?` exits `1`; getting exit `2` depends on remembering `UsageError` and never erasing it with `eyre!("{err}")`.
2. **Double dynamic downcasting for stdout failures**: `stdout_failed` wraps a private `StdoutFailed` inside `io::Error` (`crates/pebble/src/output.rs:50-72`), which is boxed into `eyre::Report`, and `main.rs:190-195` downcasts `Report` -> `io::Error` -> `StdoutFailed`.
3. **Latent bug in `is_broken_pipe`**: `crates/pebble/src/main.rs:218-221` checks *any* `io::Error` with `ErrorKind::BrokenPipe` without checking `is_stdout_failure`. A `BrokenPipe` from non-stdout I/O (e.g. a FIFO or stdin) would silently exit `1` with no message.
4. **Unenforced stdout error labeling**: As noted in `pebl-juv4z1kvbto`, nothing prevents a direct `io::stdout()` write (such as `show --path-only` at `crates/pebble/src/commands.rs:141`) from forgetting `.map_err(stdout_failed)`.
5. **Scattered numeric exit codes**: `ExitCode::from(1)` and `ExitCode::from(2)` are constructed directly in multiple branches of `main.rs`.

Related open task: `pebl-9qpf83q2z79` ("Choose between eyre and anyhow, and use only one"). This task does not depend on `pebl-9qpf83q2z79`—wrapping the error-chain crate inside `CliError::Runtime(...)` isolates it to one variant and makes any future switch smaller.

## Approach

1. Define a closed `CliExit` enum (`Success`, `RuntimeError`, `UsageError`) with the single `From<CliExit> for ExitCode` mapping (`0`, `1`, `2`).
2. Define a typed `CliError` enum at the CLI/command boundary:
   - `Clap(clap::Error)` (exit `0` for help/version, `2` otherwise)
   - `Usage(String)` (exit `2`)
   - `NotFound(String)` (exit `1`, plain message)
   - `Stdout(StdoutError)` (exit `1`, quiet on `BrokenPipe`, single plain line otherwise)
   - `Runtime(eyre::Report)` (exit `1`, `"Error: ..."` + cause chain / backtrace)
   Avoid blanket `From<eyre::Report> for CliError` in CLI-facing validation code so callers explicitly classify errors.
3. Introduce a dedicated `StdoutError(io::Error)` type in `crates/pebble/src/output.rs` (mirroring how `6ef630f` made `Stderr` infallible at the type level):
   - `Stdout::write_fmt`, `Stdout::write_styled`, `Stdout::write_raw_line` (for `show --path-only`), `Stdout::write_json`, and `Stdout::flush` all return `Result<(), StdoutError>`.
   - Eliminate all direct `io::stdout()` calls outside `output.rs` (and `clap`'s help/version printing in `main.rs`, which maps into `StdoutError`).
   - Remove `stdout_failed`, `is_stdout_failure`, and `is_broken_pipe` downcasting from `main.rs` and `output.rs`.

## Decisions

- **Clippy enforcement**: Operator approved adding `std::io::stdout` and `anstream::stdout` to `disallowed-methods` in `clippy.toml`, with `#[expect(clippy::disallowed_methods, reason = "...")]` restricted to `crates/pebble/src/output.rs`.

## Checklist

- [x] Write failing unit tests first (TDD) covering `CliExit` mapping, `CliError` formatting, and non-stdout `BrokenPipe` NOT being silenced
- [x] Introduce `StdoutError` and seal stdout operations (`write_raw_line`, `write_json`, `flush`) inside `crates/pebble/src/output.rs`
- [x] Introduce `CliExit` and `CliError` and update `main.rs` to match exhaustively without `eyre::Report` downcasting
- [x] Update command signatures and call sites to return `Result<_, CliError>` with explicit classification
- [x] Remove `UsageError`/`NotFoundError` ad-hoc report structs (or convert them into `CliError` variants)

## Progress

- Added `crates/pebble/src/cli_error.rs` with `CliExit`, `CliError`, `CliResult`, and `ErrorMessage` (no blanket `From<eyre::Report>`).
- Sealed stdout operations in `crates/pebble/src/output.rs` (`StdoutError`, `Stdout::write_raw_line`, `Stdout::write_json`, `Stdout::flush`), removed `stdout_failed`/`is_stdout_failure`, and enforced via `clippy.toml` `disallowed-methods`.
- Migrated all command handlers and `crates/pebble/src/main.rs` to `CliResult`, removing `UsageError`/`NotFoundError` from `crates/pebble/src/models.rs` and eliminating `eyre::Report` downcasting.
- Verified with `just gauntlet` (fmt, clippy, xtask, pebble check, unit/integration/doc tests).

## How to verify

`just check && just test`
