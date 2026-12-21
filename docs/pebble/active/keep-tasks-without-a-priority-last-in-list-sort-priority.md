---
id: pebl-bunvz0866wx
title: Keep tasks without a priority last in list --sort -priority
status: canceled
created_at: 2026-12-20T10:56:13.346840+00:00
modified_at: 2026-12-21T15:50:53.386756+00:00
resolved_at: 2026-12-21T15:50:53.386716+00:00
tags:
  - cli
  - bug
---

## Problem

`docs/cli-contract.md` says of `--sort priority`: "tasks with no `priority` sort after all prioritized tasks". The descending sort puts them first. Reproduced at `b17e122`, and older than that, with tasks P0 (priority 0), P9 (priority 9), and U1 and U2 without a priority:

- `pebble list --sort priority` prints P0, P9, U1, U2.
- `pebble list --sort -priority` prints U1, U2, P9, P0.
- `pebble list --sort -priority --limit 2` prints only U1 and U2.

`sort_list_tasks` in `crates/pebble/src/commands/listing.rs` reverses the whole comparison for a descending sort, including the part that puts unset priorities last. The comment there says "Unset priority always sorts after explicit priorities".

## Suggested fix

Suggested by Claude, not decided: reverse only the comparison between two set priorities. If the current order is wanted instead, say so in the contract and correct the comment.

`pebl-lds1hnlok6p` changes the `modified_at` sort in the same function.

## How to verify

A failing test first: `--sort -priority` prints P9, P0, U1, U2.

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). The specification now says only that a leading `-` reverses the sort, which is what the code does. Nobody met this in real use.
