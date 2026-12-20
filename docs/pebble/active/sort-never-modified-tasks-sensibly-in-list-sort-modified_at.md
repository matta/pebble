---
id: pebl-lds1hnlok6p
title: Make modified_at useful for finding stale and recent tasks
status: done
created_at: 2026-12-19T22:07:31.204016+00:00
modified_at: 2026-12-20T13:12:17.109621+00:00
resolved_at: 2026-12-20T13:12:17.109592+00:00
tags:
  - cli
  - design
---

Widened on 2026-12-19. It started as the sort problem in change 1.

## Problem

`modified_at` is there to find abandoned work. RFC 001 added it for that, and `pebble guide` uses it that way: `pebble list --status in_progress --sort modified_at`. The reverse sort finds recent work. `next` and `archive` don't use it. Three things make it less useful than it could be, seen at `2435f2a`:

1. **New tasks have no date.** `pebble add` leaves `modified_at` unset, and the sort compares the optional dates directly (`ListSortField::ModifiedAt` in `crates/pebble/src/commands/listing.rs`). With one `in_progress` task last updated in March and one created just now, `--sort modified_at` lists the new one first, as if it were the stalest. `--sort=-modified_at` lists it last.
2. **Resuming a task leaves no trace.** `pebble update <id> --status in_progress` on a task that already has that status prints "Updated task" but writes nothing. If the rest of the work is direct edits to the body, the task still looks as old as before.
3. **The sorted list shows no dates.** The order alone doesn't tell two days from nine months.

## Current state

Done on 2026-12-20, with one commit for each change. The tests are in `crates/pebble/tests/integration/cli_dates.rs`.

## Meaning

`modified_at` is when someone last worked on the task through `pebble`, and creating it counts. It follows the modification time of a POSIX file, except that `pebble` can't see a direct edit:

- Creating a file sets its modification time.
- Writing the same content again sets it too.
- Renaming a file, like `archive` does, leaves it alone.
- `touch` sets it on request.

## Decisions

Made by the user on 2026-12-19:

- **Change 1**: a missing `modified_at` counts as `created_at`, both in the sort and in the JSON output. `add` doesn't store it, because existing tasks without it (26 here) need the fallback anyway.
- **Change 2**: `pebble update <id>` always sets `modified_at`, even if nothing else changes.
    - `--status in_progress` on a resumed task sets the date, and a plain `pebble update <id>` works like `touch`.
    - `--blocks` and `--remove-blocks` alone only count for the other tasks.
    - `docs/cli-contract.md` already says that every `update` sets it.
    - Accepted cost: running the same `update` twice writes a new date twice. This reverses a choice made in `pebl-ivcb5l64vz`, that a `--body` with only different surrounding blank lines leaves the date alone.
- **Change 3**: `list` shows the date when it sorts by one, as `ls -lt` does. Details settled on 2026-12-20:
    - **Rule**: text never shows anything that the `--json` output of the same command lacks. It only goes one way. `list --json` and `search --json` leave out bodies on purpose (`pebl-9ck2tj70ej`), so JSON doesn't have to be complete.
    - A `list` line adds the date only when sorting by it: `pebl-x Title (in_progress, modified 2026-03-02)`, or `created` with `--sort created_at`. `next` and `search` don't change. No JSON field depends on the sort.
    - Because of the rule, `modified_at` in the JSON falls back to `created_at` too (change 1).
    - Text dates are the day part of the JSON value, so they are in UTC. A missing date is left out, like a missing priority.
    - The text of `show` adds the priority and the dates that are set. It doesn't add `needs`: "Blocked by" already names the open ones.
    - Rejected: ages such as "9 months ago", which don't match the JSON and change every day, and a date on every `list` line.
- Any change to the task counts, including tags and priority. Telling those apart from "real" work would need a second field.
- Don't document the current sort order in the guide. That would make it look intentional.
- Git dates are not used. See `pebl-96rg191tt2`.
- No content hash to detect hand edits. See `pebl-m68v61qratp`.

## Found on the way

`--sort blocking` sorts by the transitive count, but `blocking` in the JSON lists only the direct dependents. Neither output shows the count.

## Checklist

- [x] Change 1, with failing tests first for both sort directions and the JSON output
- [x] Change 2, with failing tests first. `update X --blocks Y` must still leave X alone (`pebl-40zkfmonlr`)
- [x] Change 3, with failing tests first
- [x] Specify all of it in `docs/cli-contract.md` ("Timestamp Rules", `--sort`, "Task Lines") and `docs/schema.md`
- [x] Bring "Find stale tasks" in `pebble guide` up to date, and say which commits to look for in `git log`
