---
id: pebl-hyctcnemr48
title: Write valid TOML in init when a value has a quote or backslash
status: done
created_at: 2026-12-20T00:17:05.167021+00:00
modified_at: 2026-12-20T17:21:37.610379+00:00
resolved_at: 2026-12-20T17:21:37.610335+00:00
tags:
  - bug
---

## Problem

`config_toml` in `crates/pebble/src/commands_init.rs` builds `config.toml` with `format!`, so a quote in `--issue-prefix` or `--dir` makes a file that pebble can't read. Seen at 6e28134:

    $ pebble init --issue-prefix 'a"b'
    Initialized Pebble repository in /tmp/x
    $ cat .pebble/config.toml
    issue-prefix = "a"b"
    tasks-dir = "docs/pebble/"
    $ pebble list
    Error: Can't load config file '/tmp/x/.pebble/config.toml'
      Caused by: TOML parse error at line 1, column 19

`init` exits 0. `pebble init --dir 'ta"sks'` writes a broken `tasks-dir` the same way. Both values are pasted in as they are, so a backslash or a newline should break it too, but that wasn't tested.

Writing the file with the `toml` crate, which pebble already uses to read it, would fix this. Found while working on `pebl-z5qhkimoq6e`.

## Checklist

- [x] Write a failing test that runs `init` with such values, then reads them back with `config get`
- [x] Write `config.toml` with a TOML serializer
