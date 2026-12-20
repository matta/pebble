---
id: pebl-9qpf83q2z79
title: Use eyre instead of anyhow in tests and xtask
status: todo
created_at: 2026-12-20T13:12:36.678602+00:00
---

## Problem

The code uses `eyre`, but most integration tests use `anyhow`. There is no reason for the difference, and it makes whoever writes a new test file choose between the two. Seen at `0876fb5`:

- `crates/pebble/src` uses only `eyre`.
- 11 files in `crates/pebble/tests/integration` use `anyhow`, and `cli_missing_tasks_dir.rs` uses `eyre`. `anyhow` is a dev-dependency of `crates/pebble` just for this.
- `xtask/src/main.rs` imports `anyhow::Result as AnyhowResult` and uses `color_eyre` for everything else. `xtask/Cargo.toml` sets the version itself instead of using the workspace dependency.

## Decisions

Made by the user on 2026-12-20: it should be consistent, as a separate task with a low priority. It came up while writing `cli_dates.rs` for `pebl-lds1hnlok6p`.

## Suggested fix

Suggested by Claude, not decided: use `eyre` everywhere. The tests only use `Result`, `Context`, `anyhow!` and `ensure!`, and `eyre` has an equivalent for each (`WrapErr`, `eyre!`, `ensure!`). Then remove `anyhow` from the three `Cargo.toml` files. Nothing else in the workspace depends on it, so it also leaves `Cargo.lock`.

## How to verify

`grep -rn anyhow crates xtask Cargo.toml` finds nothing, and `just gauntlet` passes.
