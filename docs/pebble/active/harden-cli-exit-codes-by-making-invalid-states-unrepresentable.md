---
id: pebl-2jas5mytuew
title: Harden CLI exit codes by making invalid states unrepresentable
status: done
created_at: 2026-12-21T00:44:27.853455+00:00
modified_at: 2026-12-21T04:27:11.393874+00:00
resolved_at: 2026-12-21T04:27:11.393845+00:00
needs:
  - pebl-06wevugvi6i
  - pebl-7tqipe17w3w
  - pebl-t6tqnve98fb
  - pebl-h7wjjml46ml
  - pebl-1gk2tn7o3mx
tags:
  - cli
  - exit-codes
  - refactor
---

## Problem

An audit of Pebble's git and task history (through commit `93a1220`) showed recurring exit-code regressions, reversals, and inconsistencies:

- **Empty queries & `--json` divergence**: `8250463` / `0a42fdd` / `e23100c` flipped `next` and `search` to exit `1`; `ce8f0db` accidentally made `next --json` exit `0` while plain `next` exited `1` for 9 months (`3f1b893` preserved it); `93a1220` (`pebl-2ji8xlme6g4`) reversed empty queries back to `0` across both modes.
- **Usage (`2`) vs runtime (`1`) drift**: `config get` (`9b05f76`), `--blocks` (`b81727d` -> `93a1220`), `list --sort` (`93a1220`), `-C` (`93a1220`), `--config` (`2d5e9b9`), and `--dir` (`c60cf01`) all had to be patched piecemeal. Even at `93a1220`, `--dir <file>` exits `1` while `--dir <missing>` exits `2`.
- **Stream/error handling fragility**: `6604666` accidentally broke closed-stderr exits on mutations (fixed in `6ef630f` by making `Stderr` infallible at the type level). Today `main.rs` still relies on dynamic downcasting of `eyre::Report` (double-downcasting `stdout_failed`), `is_broken_pipe` suppresses *any* `BrokenPipe` even outside stdout, and direct `io::stdout()` calls rely on code review to label errors.

The root cause is structural: opaque `eyre::Result<()>` everywhere, `ctx.json: bool` mixed into command execution, unparsed CLI strings leaking past `clap`, and boolean provenance flags (`is_tasks_dir_from_flag`, `is_explicit`).

## Approach

Apply type-driven design ("make invalid states unrepresentable") across the CLI boundary, following the precedent `6ef630f` set for `Stderr`:

1. Push CLI syntax/domain validation (`ConfigKey`, `SortSpec`, `NonBlank`, `ValidTag`, `BodyArg`) into `clap` so invalid options cannot bypass exit `2`.
2. Replace provenance booleans and untyped config validators with enums (`ConfigSource`, `TasksDirSource`) and typed domain errors so flag vs. config errors cannot be misrouted.
3. Replace `eyre::Report` downcasting with closed `CliExit` + `CliError` + `StdoutError` enums and seal `io::stdout()` inside `output.rs`.
4. Split format-agnostic command execution (`execute -> Result<CommandOutcome, CliError>`) from rendering (`render(output, OutputFormat, &mut Stdout) -> Result<(), StdoutError>`) so `--json` can never affect exit codes.
5. Lock down the contract with a single table-driven exit-code and `--json` parity integration test matrix.

## Child Tasks

- [x] `pebl-06wevugvi6i`: Parse CLI options into typed domain values in clap
- [x] `pebl-7tqipe17w3w`: Encode --dir and --config provenance in types and validate flag vs config errors
- [x] `pebl-t6tqnve98fb`: Replace eyre downcasting with typed CliError, CliExit, and StdoutError and seal io::stdout()
- [x] `pebl-h7wjjml46ml`: Separate command execution from rendering so --json cannot affect exit codes (needs `pebl-t6tqnve98fb`)
- [x] `pebl-1gk2tn7o3mx`: Add an exhaustive exit-code and --json parity test matrix (canceled on 2026-12-20 — structural guarantees and existing unit/integration tests already cover the contract)

## How to verify

All child tasks are `done` (or `canceled` by decision), `cargo pebble check` passes, and `just gauntlet` passes.
