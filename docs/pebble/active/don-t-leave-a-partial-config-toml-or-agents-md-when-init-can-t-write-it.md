---
id: pebl-7bt3kjtek45
title: Don't leave a partial config.toml or AGENTS.md when init can't write it
status: canceled
created_at: 2026-12-21T01:08:51.327179+00:00
modified_at: 2026-12-21T15:50:53.787778+00:00
resolved_at: 2026-12-21T15:50:53.787736+00:00
tags:
  - cli
  - bug
---

## Problem

If `pebble init` fails while writing a file, it leaves an empty or partial file at the final path. The next `init` treats that file as finished.

`create_file` in `crates/pebble/src/commands_init.rs` creates the final path with `File::create_new`, then writes to it, and doesn't clean up if the write fails. Task files don't have this problem, because `task_write.rs` writes a temporary file and renames it into place.

Found by a code review at commit `a7d1907`. Reproduced by limiting the file size to 0, as a stand-in for a full disk:

    $ (ulimit -f 0; trap '' XFSZ; pebble init --issue-prefix PROJ --dir tasks) 2>&1 | cat
    Error: Cannot create .../.pebble/config.toml
      Caused by: File too large (os error 27)
    $ ls -l .pebble
    -rw-r--r--  0  config.toml
    $ pebble init --issue-prefix PROJ --dir tasks
    Warning: ignored --issue-prefix and --dir, because .pebble/config.toml already exists
    Pebble project already exists in ...
    Created .pebble/AGENTS.md
    Created docs/pebble/active/initialize-pebble.md
    $ pebble config get issue-prefix
    issue

The second `init` exits 0, with the wrong prefix and the wrong tasks directory. An `AGENTS.md` that is cut short is never completed either.

## Approach

Write to a temporary file in `.pebble/` and rename it into place without overwriting, as `rename_to_new` in `task_write.rs` does. Reuse that code instead of writing a second version.

## Checklist

- [ ] Write a failing test first. The size limit above works only in a Unix shell, so find a portable way to make the write fail, or test the shared helper
- [ ] Write both files through the shared helper

## How to verify

`just check && just test`

## Result

Canceled on 2026-12-21, because it falls below the bar in "What is worth doing" in `AGENTS.md` (`pebl-bcy9uneidqn`). It takes a full disk or something like it, which isn't ordinary use. The failing `init` reports its error, and no task is lost.
