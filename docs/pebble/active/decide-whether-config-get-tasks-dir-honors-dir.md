---
id: pebl-yzjndv07elt
title: Decide whether config get tasks-dir honors --dir
status: canceled
created_at: 2026-12-21T03:15:02.660147+00:00
modified_at: 2026-12-21T15:50:55.755638+00:00
resolved_at: 2026-12-21T15:50:55.755597+00:00
tags:
  - cli
  - bug
---

## Problem

`pebble --dir other config get tasks-dir` prints the value from the config file, not the directory that other commands use with the same flag.

`run_config_get` in `crates/pebble/src/commands.rs` reads only `ctx.config`, and ignores `ctx.tasks_dir_source`. `docs/cli-contract.md` says that `config get` reads an "active configuration value", that `--dir` can be used on any command to override `tasks-dir`, and that `--dir` has precedence.

Found by a code review of commit `e924791`, and reproduced there:

    $ pebble --dir other config get tasks-dir
    docs/pebble/

It exits 0. A script that finds the task files this way reads a different directory from the one that `pebble --dir other list` uses.

## Open questions

For the operator to decide:

- Print the `--dir` path. The printed config value is relative to the project root, but `--dir` is relative to the current directory, so the output would need a rule for what it is relative to.
- Keep the behavior, and say in the contract that `config get` reads the config file and ignores `--dir`.

## How to verify

A test runs `config get tasks-dir` with `--dir`, and the contract describes the result.

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). The specification now says that `config get` prints a value from the config file, which is what the code does. Nobody met this in real use.
