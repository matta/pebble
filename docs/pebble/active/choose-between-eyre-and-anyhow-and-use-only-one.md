---
id: pebl-9qpf83q2z79
title: Choose between eyre and anyhow, and use only one
status: done
created_at: 2026-12-20T13:12:36.678602+00:00
modified_at: 2026-12-21T18:54:29.603466+00:00
resolved_at: 2026-12-21T18:54:29.603458+00:00
---

## Problem

The code uses `eyre`, but most integration tests use `anyhow`. There is no reason for the difference, and it makes whoever writes a new test file choose between the two. Seen at `0876fb5`:

- `crates/pebble/src` uses only `eyre`.
- 11 files in `crates/pebble/tests/integration` use `anyhow`, and `cli_missing_tasks_dir.rs` uses `eyre`. `anyhow` is a dev-dependency of `crates/pebble` just for this.
- `xtask/src/main.rs` imports `anyhow::Result as AnyhowResult` and uses `color_eyre` for everything else. `xtask/Cargo.toml` sets the version itself instead of using the workspace dependency.

## Decisions

Made by the user on 2026-12-20:

- It should be consistent, as a separate task with a low priority. It came up while writing `cli_dates.rs` for `pebl-lds1hnlok6p`.
- Which crate to use is not settled. Discuss it with the user on its merits before changing anything.

Made by the user on 2026-12-21:

- Standardize on `anyhow` across the workspace (dropping `eyre` and `color-eyre`, and removing the `eyre::Report::new` entry from `clippy.toml`).

## How to verify

Only the chosen crate is left in the code and the `Cargo.toml` files, and `just gauntlet` passes.

## Findings

Researched at `c2c3ee9`:

### Current footprint

- `crates/pebble/src/`: 21 files use `eyre`, 0 use `anyhow`.
- `crates/pebble/tests/integration/`: 17 files use `anyhow` (up from 11 at `0876fb5`), 1 (`cli_missing_tasks_dir.rs`) uses `eyre`.
- `xtask/`: `main.rs` and `forbidden_words.rs` use `color-eyre`; `main.rs` also has one `anyhow::Result as AnyhowResult` on `count_tokens`, and `xtask/Cargo.toml` specifies `anyhow = "1.0"` directly instead of `anyhow.workspace = true`.
- `clippy.toml`: disallows `eyre::Report::new` (added in `df3414c` so `eyre`'s `#[track_caller]` location points at pebble code rather than stdlib).
- `crates/pebble/tests/integration/cli_backtrace.rs`: `test_rust_backtrace_locates_invalid_issue_prefix_in_the_command` (added in `df3414c`) checks `eyre`'s `Location:` section specifically.

### Comparison

- **What each offers that Pebble uses or wants**:
  - `eyre`'s main differentiator is pluggable `EyreHandler` (e.g., `color-eyre`, `tracing` spantraces). `crates/pebble` stopped using `color-eyre` in `6604666` because it formats errors itself through `pebble::output`.
  - The one `eyre`-specific feature `crates/pebble` relies on today is `eyre::DefaultHandler`'s `Location:` section (`#[track_caller]`), which records the compile-time source `file:line:col` of error creation even in stripped release binaries. Its flip side is the `map_err(Report::new)` footgun guarded in `clippy.toml`.
  - `anyhow` has no `Location:` section; with `RUST_BACKTRACE=1`, `{err:?}` prints the message, `Caused by:` chain, and `std::backtrace::Backtrace` (which includes `file:line` in debug/unstripped builds, but not stripped release binaries).
  - `anyhow::Context` works uniformly on both `Result` and `Option` (`.context(...)`), whereas `eyre` splits them into `WrapErr` (or `Context`) for `Result` and `OptionExt::ok_or_eyre` for `Option`.
  - Dependency footprint: `anyhow` (`1.0.105`) has 0 dependencies; `eyre` (`0.6.14`) pulls in 2 (`indenter`, `once_cell`); `color-eyre` (`0.6.5`, currently only in `xtask`) pulls in ~20 transitive crates (`backtrace`, `gimli`, `object`, `tracing`, `tracing-subscriber`, `owo-colors`, etc.).
- **Ecosystem adoption & maintenance**:
  - `anyhow`: `1.0` stability, maintained by David Tolnay, de facto Rust standard for application errors, mature low-churn maintenance.
  - `eyre`: pre-`1.0` (`0.6`), fork of `anyhow` maintained by the `eyre-rs` community team in a monorepo, active but low-velocity maintenance mode, widely used mostly via `color-eyre`.

### What each switch changes

- **Standardize on `anyhow`** (drops `eyre` and `color-eyre`):
  - `Cargo.toml`, `crates/pebble/Cargo.toml`, `xtask/Cargo.toml`: remove `eyre` and `color-eyre`; move `anyhow` to `[dependencies]` in `crates/pebble` and `anyhow.workspace = true` in `xtask`.
  - `crates/pebble/src/`: mechanical rename across 21 files (`Report` -> `Error`, `eyre!` -> `anyhow!`, `WrapErr`/`wrap_err` -> `Context`/`context`, `ok_or_eyre` -> `context`). `cli_error.rs`'s `format_message` (`{err:?}` and `err.chain()`) maps 1-to-1.
  - `crates/pebble/tests/integration/`: update `cli_missing_tasks_dir.rs` to `anyhow`; update `cli_backtrace.rs` since `anyhow` has no `Location:` section (either assert against backtrace frames or drop the `Location:`-specific check).
  - `xtask/src/`: replace `color_eyre` with `anyhow` in `main.rs` and `forbidden_words.rs` (remove `color_eyre::install()?`).
  - `clippy.toml`: remove `eyre::Report::new` from `disallowed-methods` (requires operator approval).
- **Standardize on `eyre`** (drops `anyhow`):
  - `Cargo.toml`, `crates/pebble/Cargo.toml`, `xtask/Cargo.toml`: remove `anyhow`.
  - `crates/pebble/src/`, `clippy.toml`, `cli_backtrace.rs`: no changes.
  - `crates/pebble/tests/integration/`: update 17 test files from `anyhow` to `eyre` (converting `Option::context` calls to `OptionExt::ok_or_eyre` or `ok_or_else`).
  - `xtask/src/main.rs`: change `count_tokens` from `AnyhowResult<usize>` to `Result<usize>` (open sub-question: keep `color-eyre` in `xtask`, or switch `xtask` to plain `eyre` too to drop ~20 workspace crates).

### Recommendation

Lean toward `anyhow` unless keeping `eyre`'s compile-time `Location:` line (which works even in stripped binaries and was explicitly tested in `df3414c`) is important. `crates/pebble` no longer uses `color-eyre` or a custom `EyreHandler`, and `anyhow` is zero-dep, `1.0`, and what contributors/agents naturally reach for (17 of 18 integration test files).

## Progress

- 2026-12-21: marked `in_progress`, gathered current usage/dependency/ecosystem comparison at `c2c3ee9`, and presented options to the user for a decision before changing code.
- 2026-12-21: user chose `anyhow`. Migrated `crates/pebble/src/`, `cli_missing_tasks_dir.rs`, `cli_backtrace.rs`, `xtask/`, `Cargo.toml` manifests, and `clippy.toml` from `eyre`/`color-eyre` to `anyhow`. Verified `just gauntlet` passes cleanly.
