---
id: pebl-5u22h18my4f
title: Keep needs order in filtered lists when a middle task is hidden
status: todo
created_at: 2026-12-20T10:56:13.319593+00:00
tags:
  - cli
  - bug
---

## Problem

`docs/cli-contract.md` says of the default order: "if B depends on A, A appears before B". A filtered list breaks that when the dependency runs through a task that the filter hides. Reproduced at `b17e122`, and older than that:

    pebble add "A" --tag x
    pebble add "B" --need <A>
    pebble add "C" --tag x --priority 0 --need <B>

- `pebble list` prints A, B, C.
- `pebble list --tag x` prints C, then A, although C can't start until A is done.
- `pebble list --status todo` does the same once B is `in_progress`.

`build_adjacency` in `crates/pebble/src/graph/ordering.rs` keeps only the edges between listed tasks. With B hidden, A and C count as unrelated and sort by priority.

## Suggested fix

Suggested by Claude, not decided. Either of these:

- Order the whole graph, then pick out the listed tasks. This is simpler, but hidden tasks then also affect the order of unrelated ones.
- Link two listed tasks when one reaches the other through hidden tasks.

## How to verify

- A failing test first, with the three tasks above.
- `default_order_respects_topology_and_cycle_grouping` in `crates/pebble/src/graph/tests/properties/ordering_props.rs` checks only direct `needs` between listed tasks. Extend it to indirect ones.
