---
id: pebl-0cyf3pn67f5
title: Don't say "No repairs needed" when check --fix leaves problems
status: done
created_at: 2026-12-21T01:08:53.054119+00:00
modified_at: 2026-12-21T19:11:59.060706+00:00
resolved_at: 2026-12-21T19:11:59.060699+00:00
tags:
  - bug
  - cli
---

## Problem

`pebble check --fix` prints "No repairs needed." when it found problems that it can't repair. `run_fix` in `crates/pebble/src/commands_fix.rs` chooses the text only by whether any task was modified, not by whether problems remain.

Found by a code review at commit `a7d1907`, and reproduced:

    $ pebble add T --need P-missing
    $ pebble check --fix
    Graph is unhealthy.
    docs/pebble/active/t.md: Dangling reference in 'needs': 'P-missing' not found

    Found 1 issue(s).
    No repairs needed.
    Error: Check --fix failed: unresolved findings remain.

The exit code is 1, which is correct. Only the text is wrong.

## Approach

If problems remain and nothing was modified, print something like "Nothing could be repaired automatically." The JSON output doesn't change.

pebl-h7wjjml46ml plans to move this output into a separate rendering step. Neither task has to wait for the other.

## Checklist

- [x] Write a failing test first
- [x] Change the text

## How to verify

`just check && just test`

## Decisions

Made by the user on 2026-12-21:

- When `check --fix` fixes nothing and problems remain, print nothing to `stdout` (matching `pebble check` on failure), letting the `stderr` diagnostics and final `Error:` line speak for themselves.
- Print the `Fixed N task(s).` summary (and flush `stdout`) before printing remaining diagnostics to `stderr`, matching the order work happens.

## Progress

- 2026-12-21: weighed against "What is worth doing" in `AGENTS.md`. Only the text is misleading, so it is below the bar. The user chose to leave this task open.
- 2026-12-21: done. The user picked this as the one leftover fix of a session. Updated `CommandOutput::CheckFix` human rendering in `crates/pebble/src/render.rs` with `match (report.fixed_tasks.len(), report.ok)`, printing `"No repairs needed."` only when `(0, true)`, nothing to `stdout` on `(0, false)`, and `"Fixed N task(s)."` (flushed) before remaining `stderr` diagnostics when `n > 0`. Covered all four cases in `crates/pebble/src/render/tests/commands.rs`.
