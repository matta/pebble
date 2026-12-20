---
id: pebl-2lw3ak5m8gu
title: Print a missing created_at as null in JSON output
status: done
created_at: 2026-12-20T10:56:13.368640+00:00
modified_at: 2026-12-20T13:10:06.177284+00:00
resolved_at: 2026-12-20T13:10:06.177258+00:00
tags:
  - cli
  - bug
---

## Problem

A task file without `created_at` gets an empty string in the JSON output, while the other missing dates are `null`. A script that parses the value as an RFC 3339 date fails on it. `docs/cli-contract.md` says that such tasks "remain loadable for normal commands", so scripts can meet this.

Reproduced at `b17e122`, and older than that, on a file with only `id`, `title` and `status`. `pebble show nocreated --json` prints:

    "created_at":"","modified_at":null,"resolved_at":null

`TaskObject::from_node` in `crates/pebble/src/commands.rs` calls `unwrap_or_default()` on the formatted date. Every command that prints a `TaskObject` is affected.

## Decision

Made by the user on 2026-12-20: print `null`, as for the other dates. `TaskObject::created_at` is now an `Option<String>`, and `docs/cli-contract.md` says that a priority or date that isn't set is `null`.

## How to verify

A failing test first: `show --json` on such a file prints `"created_at":null`.
