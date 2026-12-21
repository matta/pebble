---
id: pebl-tz019ai6jfb
title: Reject an empty tasks-dir in the config file
status: canceled
created_at: 2026-12-21T03:15:02.392843+00:00
modified_at: 2026-12-21T15:50:55.362848+00:00
resolved_at: 2026-12-21T15:50:55.362808+00:00
tags:
  - cli
  - bug
---

## Problem

`tasks-dir = ""` in `.pebble/config.toml` is accepted, and makes the project root the tasks directory. On the command line, `pebble --dir ""` and `pebble init --dir ""` are both usage errors.

`validate_tasks_dir` in `crates/pebble/src/config.rs` rejects only absolute paths and `..`.

Found by a code review of commit `e924791`, and reproduced there. With a `README.md` in the project root, the error doesn't mention the config:

    $ pebble list
    Error: Failed to load task files:
      <root>/README.md:1: Missing or invalid frontmatter: file must start with '---'

Without any Markdown file there, `pebble add Foo` exits 0 and creates `active/foo.md` in the project root.

## Suggested fix

Suggested by Claude, not decided: add an `Empty` variant to `TasksDirError` and return it from `validate_tasks_dir` for an empty path. `load_config` then names the config file in the error.

## Open questions

- `tasks-dir = "."` also means the project root. Should it stay valid? Not tested.

## How to verify

A failing test first: with `tasks-dir = ""`, `pebble list` and `pebble add` exit 1 with an error that names the config file, and write nothing.

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). It takes an odd config value that nobody has used. Tasks are written to and read from the same directory, so none are lost.
