---
id: pebl-kz0x2y3qerg
title: Don't panic on an out-of-range archive-threshold-days
status: done
created_at: 2026-12-20T03:09:42.381496+00:00
modified_at: 2026-12-20T22:51:29.882310+00:00
resolved_at: 2026-12-20T22:51:29.882275+00:00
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

## Decisions

- The user decided on 2026-12-20 to reject negative values when the config is loaded. A negative value acted like 0, and also archived tasks with a `resolved_at` in the future. 0 stays valid and archives closed tasks right away.
- The user decided on 2026-12-20 that the upper limit is 36500 days (100 years). Chrono's own limit, 106751991167 days, was rejected: the public config shouldn't follow chrono, and other tools (JavaScript, Python) should be able to handle any valid value. Python's `datetime` can't go back more than about 739,000 days from now. 100000 and 1000000 were the other options.
- The value is checked in `parse_config`, so every command, `check` included, fails with an error that names the config file. `config::archive_threshold` holds the rule, and `archive` uses it too.
