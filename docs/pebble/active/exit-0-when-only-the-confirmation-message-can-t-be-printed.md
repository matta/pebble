---
id: pebl-juv4z1kvbto
title: Exit 0 when only the confirmation message can't be printed
status: done
created_at: 2026-12-20T03:09:41.820208+00:00
modified_at: 2026-12-20T19:29:10.889553+00:00
resolved_at: 2026-12-20T19:29:10.889501+00:00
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

The writes are at the end of `run_add` in `crates/pebble/src/commands_add.rs`, and of `run_update` in `crates/pebble/src/commands_write.rs`, and of `run_init` in `crates/pebble/src/commands_init.rs`. This is older than the sanitizing writer: the `eprintln!` it replaced panicked instead.

`archive` did the same. It moved every task first, so a retry did no harm.

## Decisions

The user settled these on 2026-12-20. `docs/cli-contract.md` states the first two under Exit Codes.

- What a command prints on stdout is part of its result. If it can't be written, the command exits non-zero, whether or not it has changed files, and the change stays. A broken pipe ends it quietly with exit 1, and other errors are reported on stderr. This is how `git commit` and `mkdir -v` behave. GNU `mktemp` goes further and removes the file it created.
- What a command prints on stderr is best effort. A failure to write it never changes the exit code. The `Stderr` writer in `crates/pebble/src/output.rs` ignores errors, so a `?` on a diagnostic doesn't compile.
- No special cases: `--json` changes only where the result goes, and the error for a failed print doesn't name the task that was changed. Every stdout error goes to the one handler in `main`, which also flushes stdout at the end, because Rust's flush at exit ignores errors.
- A failed write to stdout, other than a broken pipe, prints one line in the traditional style, such as `can't write to stdout: No space left on device (os error 28)`. Every place that writes to stdout passes its error through `stdout_failed` in `crates/pebble/src/output.rs`: the `Stdout` writer, `emit_json`, `show --path-only`, clap's `--help` and `--version`, and the final flush in `main`. The user chose to keep Rust's `(os error N)` suffix.
- Tests must be portable. A real stdout can only be made to fail portably by closing the pipe, which is quiet, so unit tests check the message (`output.rs`, `main.rs`) and closed-pipe tests check each command's exit code. Nothing checks that every place that writes to stdout labels its error; review has to catch that. Rejected: `/dev/full`, which only Linux has, and an injectable stdout in `RunContext`, which would change every command.
- Rejected, in order:
  - Exit 1 only with `--json`. The user found a rule about `--json` convoluted.
  - Exit 0 once the change is made, whatever happens to the output. `add --json` would succeed without printing the ID, and commands that only read would differ from those that write.
  - A separate exit code for a failed print after a change, and removing the change as `mktemp` does. Both add cases to the spec.

## How to verify

`cargo test -p pebble --test integration cli_closed_output`
