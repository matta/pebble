---
id: pebl-x0sd8i02fb0
title: Include --config in the hint for a missing tasks directory
status: canceled
created_at: 2026-12-21T03:15:02.918350+00:00
modified_at: 2026-12-21T15:50:56.142348+00:00
resolved_at: 2026-12-21T15:50:56.142304+00:00
tags:
  - cli
  - bug
---

## Problem

If the config comes from `--config` or `PEBBLE_CONFIG`, the warning about a missing tasks directory suggests a command that doesn't create it.

`init_hint` in `crates/pebble/src/commands/context.rs` always prints `pebble init` or `pebble -C <root> init`. `RunContext` doesn't keep the `ConfigSource`, so the hint can't know about the other file.

Found by a code review of commit `e924791`, and reproduced there, in a directory with an empty `.pebble/` and a `c.toml` that holds `tasks-dir = "custom"`:

    $ pebble --config c.toml list
    Warning: tasks directory 'custom' does not exist. Run 'pebble init' to create it.
    $ pebble init
    Created .pebble/config.toml
    Created .pebble/AGENTS.md
    Created docs/pebble/active/initialize-pebble.md
    $ pebble --config c.toml list
    Warning: tasks directory 'custom' does not exist. Run 'pebble init' to create it.

`pebble --config c.toml init` does create `custom/`.

## Suggested fix

Suggested by Claude, not decided: keep the `ConfigSource` in `RunContext`, and add `--config <path>` to the hint when it is `Explicit`.

The hint can also contain `-C <root>`. Check which directory a relative `--config` path is resolved against then, so that the suggested command works from where the user is.

## How to verify

A failing test first: running the command from the hint creates the directory, and the warning is gone. Cover a run from a subdirectory too.

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). Only a hint in a warning is wrong, in a rare setup, and nobody met this in real use.
