---
id: pebl-2lw3ak5m8gu
title: Print a missing created_at as null in JSON output
status: todo
created_at: 2026-12-20T10:56:13.368640+00:00
tags:
  - cli
  - bug
---

## Problem

A task file without `created_at` gets an empty string in the JSON output, while the other missing dates are `null`. A script that parses the value as an RFC 3339 date fails on it. `docs/cli-contract.md` says that such tasks "remain loadable for normal commands", so scripts can meet this.

Reproduced at `b17e122`, and older than that, on a file with only `id`, `title` and `status`. `pebble show nocreated --json` prints:

    "created_at":"","modified_at":null,"resolved_at":null

`TaskObject::from_node` in `crates/pebble/src/commands.rs` calls `unwrap_or_default()` on the formatted date. Every command that prints a `TaskObject` is affected.

## Suggested fix

Suggested by Claude, not decided: make `TaskObject::created_at` an `Option<String>`, like `modified_at`, and say in `docs/cli-contract.md` that it can be `null`.

`pebl-lds1hnlok6p` makes a missing `modified_at` fall back to `created_at` in the JSON. With both missing, that should give `null` too.

## How to verify

A failing test first: `show --json` on such a file prints `"created_at":null`.
