---
id: pebl-lds1hnlok6p
title: Sort never-modified tasks sensibly in list --sort modified_at
status: todo
created_at: 2026-12-19T22:07:31.204016+00:00
tags:
  - cli
  - design
---

## Problem

`pebble add` leaves `modified_at` unset. `pebble list --sort modified_at` compares the optional dates directly (`ListSortField::ModifiedAt` in `crates/pebble/src/commands/listing.rs`), so a missing date sorts before every real one.

Seen on 2026-12-19 at `23040f3`, with two `in_progress` tasks: one last updated in March 2026, and one created just then with `pebble add "Brand new" --status in_progress`:

- `--sort modified_at` lists the new task first, as if it were the stalest.
- `--sort=-modified_at` lists it last, as if it were the least recent.

`docs/cli-contract.md` and `docs/schema.md` don't say where tasks without `modified_at` go.

## Decisions

Made by the user on 2026-12-19, while reviewing `pebble guide`:

- Don't document the current order in the guide. That would make it look intentional.
- Handle the sort here, not on the branch that adds the guide.

## Open questions

For the user: which rule should the sort follow? The agent proposed this one, and it isn't settled:

- **Proposed**: a task that was never modified was last touched when it was created. The sort falls back to `created_at`. This works for existing files, and `modified_at` stays null in the JSON.
- **Alternative**: `pebble add` writes `modified_at`. This stores the same date twice and doesn't help tasks that already exist.

## Checklist

- [ ] Settle the rule
- [ ] Write failing tests for both sort directions
- [ ] Implement it
- [ ] Specify it under `--sort` in `docs/cli-contract.md`

## Related

Direct edits to a task file don't change `modified_at` either, so a task in active use can look stale. Using git dates for that was considered and canceled in `pebl-96rg191tt2`, so this sort only has the frontmatter dates to go by.
