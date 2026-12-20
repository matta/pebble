---
id: pebl-kz0x2y3qerg
title: Don't panic on an out-of-range archive-threshold-days
status: todo
created_at: 2026-12-20T03:09:42.381496+00:00
tags:
  - cli
  - bug
---

## Problem

`run_archive` in `crates/pebble/src/commands_archive.rs` passes `archive-threshold-days` to `chrono::Duration::days`, which panics if the value is out of range. Someone could set a huge value to mean "never archive".

Reproduced at cf4ccfa with `archive-threshold-days = 999999999999999`, and with `-9999999999999999`:

    $ pebble check
    Checked 5 task files. No problems found.
    $ pebble archive
    thread 'main' panicked at .../chrono-0.4.46/src/lib.rs:730:17:
    TimeDelta::days out of bounds

`archive` exits 101. `docs/cli-contract.md` gives the key as an integer, without a limit, and says that the error for a config file that isn't valid names the file.

## Suggested fix

Suggested by Claude, not decided: reject the value when the config is loaded, so that `check` fails too and the error names the file. `chrono::Duration::try_days` does the range check without a panic.

## Open questions

- Should negative values be rejected as well? They have no clear meaning.
