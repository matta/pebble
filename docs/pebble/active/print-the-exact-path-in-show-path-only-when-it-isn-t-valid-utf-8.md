---
id: pebl-u0n6ycqtzut
title: Print the exact path in show --path-only when it isn't valid UTF-8
status: canceled
created_at: 2026-12-21T01:08:52.601088+00:00
modified_at: 2026-12-21T15:50:54.958169+00:00
resolved_at: 2026-12-21T15:50:54.958130+00:00
tags:
  - cli
  - bug
---

## Problem

`pebble show --path-only` prints a path that doesn't exist if a file or directory name in it isn't valid UTF-8. `docs/cli-contract.md` says that it "prints the real path, so that scripts can open it".

`run_show` in `crates/pebble/src/commands.rs` gets the path from `display_path_from`, which converts it with `display()`. That replaces invalid bytes with U+FFFD before `write_raw_line` in `output.rs` sees them.

Found by a code review at commit `a7d1907`, from reading the code. **Not reproduced**, because macOS doesn't allow such names. On Linux, for a task file named with the byte 0xFF, such as `active/a\xff.md`, this should fail with "No such file or directory":

    cat "$(pebble show ID --path-only)"

## Approach

- Split the part of `display_path_from` that builds the relative path into a helper that returns a `PathBuf`.
- Have `write_raw_line` write the bytes of the path's `OsStr`. Windows paths have no such bytes, so decide what to do there.
- Leave `--json` as it is, because JSON strings can't hold invalid UTF-8.

## Open questions

- **For the user**: how to test this. Tests here should be portable, but a name like this can be created only on some systems.

## Checklist

- [ ] Reproduce it on Linux
- [ ] Settle the test approach with the user, and write a failing test first
- [ ] Print the exact bytes

## How to verify

`just check && just test`

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). Names that aren't UTF-8 aren't ordinary use, and this was never reproduced.
