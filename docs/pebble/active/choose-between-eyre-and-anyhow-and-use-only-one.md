---
id: pebl-9qpf83q2z79
title: Choose between eyre and anyhow, and use only one
status: todo
created_at: 2026-12-20T13:12:36.678602+00:00
modified_at: 2026-12-20T13:13:20.065134+00:00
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

## Open questions

For the user: `eyre` or `anyhow`? That `crates/pebble/src` uses `eyre` today makes one switch smaller than the other, but doesn't decide it. Prepare the discussion by comparing what each offers that this project uses or wants, how widely used and maintained each is, and what each switch would change.

Two facts that bear on it, seen at `0876fb5`:

- `crates/pebble` has used plain `eyre`, without `color-eyre` or a report handler of its own, since `6604666`. `xtask` still uses `color-eyre`.
- With `RUST_BACKTRACE` set, `print_runtime_error` in `crates/pebble/src/main.rs` prints `eyre`'s full report. It has a "Location" section with the source line where the error was created, before the backtrace. `test_rust_backtrace_adds_the_source_line` looks for a source file name in that output.

## How to verify

Only the chosen crate is left in the code and the `Cargo.toml` files, and `just gauntlet` passes.
