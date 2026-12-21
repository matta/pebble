---
id: pebl-457uapuuael
title: Drop repeated --need and --tag values in add
status: done
created_at: 2026-12-20T10:56:13.390527+00:00
modified_at: 2026-12-21T18:08:03.385125+00:00
resolved_at: 2026-12-21T18:08:03.385103+00:00
tags:
  - cli
  - bug
---

## Problem

`pebble add` stores a repeated `--need` or `--tag` value twice. Reproduced at `b17e122`:

    pebble add T --need <B> --need <B> --tag x --tag x --json

It writes both values twice and prints `"needs":[B,B]`, `"tags":["x","x"]` and `"blocked_by":[B]`. `pebble check` finds no problem with the file.

`run_add` in `crates/pebble/src/commands_add.rs` assigns both lists as given. `apply_update_mutations` in `crates/pebble/src/commands_write.rs` skips values that are already there, and `add --blocks` removes repeats too.

Storing the repeat is an old bug. The `graph-proptest` branch made `blocked_by` drop repeats, so `needs` and `blocked_by` now disagree for such a task.

## Decisions

Made by the user on 2026-12-21:

- `needs` and `tags` are sets, so `TaskFrontmatter` stores them as `BTreeSet`. No code or test has to remove repeats any more, whether they come from the command line or from a file edited by hand.
- Keeping the written order is a non-goal. Commands print both fields sorted, and write them sorted when they change a file. `IndexSet` would keep the order, but needs a new dependency.

## Suggested fix

Superseded by the decisions above. Suggested by Claude: remove repeats from `needs` and `tags` in `run_add`, and keep the order of first use.

## How to verify

A failing test first: the command above stores and prints each value once.

## Progress

- 2026-12-21, at `06ce66b`: `add` now stores a repeated `--tag` once. Only a repeated `--need` is still stored twice. It is harmless, because `blocked_by` lists the ID once. The user chose to leave this task open.
- 2026-12-21: done. The user picked this as the one leftover fix of a session.
