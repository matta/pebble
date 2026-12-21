---
id: pebl-q1rxj8w8w1x
title: Report a dangling config.toml symlink instead of using the defaults
status: canceled
created_at: 2026-12-21T01:08:52.170634+00:00
modified_at: 2026-12-21T15:50:54.563048+00:00
resolved_at: 2026-12-21T15:50:54.563009+00:00
tags:
  - cli
  - bug
---

## Problem

If `.pebble/config.toml` is a symlink whose target is missing, pebble silently uses the default settings, and `pebble check` passes. `docs/cli-contract.md` says that a config that exists but can't be read is an error that names it.

`load_config` in `crates/pebble/src/commands/context.rs` takes any `NotFound` error to mean that there is no config file. `is_missing` in `task_io.rs` counts a dangling symlink as existing, which is why `init` disagrees with the other commands.

Found by a code review at commit `a7d1907`, and reproduced:

    $ ln -s ../../nowhere/config.toml .pebble/config.toml
    $ pebble config get issue-prefix
    issue
    $ pebble init --issue-prefix PROJ
    Warning: ignored --issue-prefix, because .pebble/config.toml already exists
    ...
    $ pebble check
    Checked 1 task files. No problems found.

All three exit 0. `add` would create tasks with the wrong prefix, and possibly in the wrong directory.

## Approach

Apply the defaults only if `is_missing(path)` is true. Otherwise return the runtime error that names the file.

pebl-7tqipe17w3w plans to replace the `is_explicit` parameter of `load_config`. Neither task has to wait for the other, but whichever comes second has to fit in with the first.

## Checklist

- [ ] Write a failing test first
- [ ] Apply the defaults only if nothing exists at the path

## How to verify

`just check && just test`

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). A broken symlink isn't ordinary use. The specification no longer promises an error for it.
