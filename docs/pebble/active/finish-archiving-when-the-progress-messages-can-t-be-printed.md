---
id: pebl-zm915iualou
title: Finish archiving when the progress messages can't be printed
status: done
created_at: 2026-12-20T03:09:42.120841+00:00
modified_at: 2026-12-20T13:01:19.564628+00:00
resolved_at: 2026-12-20T13:01:19.564591+00:00
tags:
  - cli
  - bug
---

## Problem

`pebble archive` prints `Archived <id>` inside the loop that moves the files, with a `?` on the write (`run_archive` in `crates/pebble/src/commands_archive.rs`). If stderr is closed, the first message fails and the remaining tasks stay in `active/`.

Reproduced at cf4ccfa with four closed tasks that were due, and stderr connected to a pipe that nobody reads:

```python
import os, subprocess
r, w = os.pipe(); os.close(r)
print(subprocess.run(["pebble", "archive"], stderr=w).returncode)
```

It exits 1 without a message. `a1.md` is in `archive/`, and `a2.md`, `a3.md` and `a4.md` are still in `active/`. `pebble archive 2>&1 | head -1` could do the same.

This is older than the sanitizing writer: the `eprintln!` it replaced panicked at the same point.

## Suggested fix

Suggested by Claude, not decided:

- Move every file first, then print. Or ignore errors from writing progress messages.
- `pebl-h1j26okf4or` changes the same loop, for a file operation that fails. Doing both together may be simplest.

`pebl-juv4z1kvbto` is the related problem in `add`, `update` and `init`.

## Result

Fixed together with `pebl-h1j26okf4or`: `archive` moves every file first, then prints. With stderr closed it still exits 1, but all the tasks are archived.
