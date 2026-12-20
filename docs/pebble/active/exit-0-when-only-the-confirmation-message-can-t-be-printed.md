---
id: pebl-juv4z1kvbto
title: Exit 0 when only the confirmation message can't be printed
status: todo
created_at: 2026-12-20T03:09:41.820208+00:00
tags:
  - cli
  - bug
---

## Problem

`add`, `update` and `init` print a confirmation to stderr after their change is on disk, with a `?` on the write. If stderr is closed, they exit 1 without a message, though the change was made. A script that retries a failed `pebble add` then creates a duplicate task.

Reproduced at cf4ccfa, with stderr connected to a pipe that nobody reads:

```python
import os, subprocess
r, w = os.pipe(); os.close(r)
print(subprocess.run(["pebble", "add", "New"], stderr=w).returncode)
```

| Command | Exit code | What happened |
|---|---|---|
| `add New` | 1 | `active/new.md` was created |
| `update a2 --title changed` | 1 | The title was changed |
| `init` | 1 | `.pebble/` was created |
| `add New --json` | 0 | Nothing is printed to stderr |

The writes are at the end of `run_add` in `crates/pebble/src/commands_add.rs`, and of `run_update` and `run_init` in `crates/pebble/src/commands_write.rs`. This is older than the sanitizing writer: the `eprintln!` it replaced panicked instead.

## Suggested fix

Suggested by Claude, not decided: ignore errors from writing these confirmations.

## Open questions

- `docs/cli-contract.md` says under Streams that a command stops with exit code 1 if the reader closes the stream early. Should that cover only `stdout`, where the output is the point of the command?
- `add --json` with a closed `stdout` also creates the task and exits 1. Should that stay, because the caller didn't get the result?
