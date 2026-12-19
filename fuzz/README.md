# Fuzzing the task file parser

Run this by hand after changing `parser.rs`, the write path in `models.rs`, or the `serde-saphyr`
version. It is not part of `just check`, `just test` or CI. Stable builds never compile this
directory, because it is its own Cargo workspace.

The property tests in `crates/pebble/src/parser/tests/round_trip_properties.rs` check similar things
on every `just test`, using random files that are mostly valid. Fuzzing also covers input that is not
close to valid, and runs for much longer.

## Setup

```sh
rustup toolchain install nightly
cargo +nightly install cargo-fuzz
```

Build `cargo-fuzz` from source as above. On Apple Silicon, `cargo binstall` installs an Intel build
that fuzzes under Rosetta.

## Running

```sh
just fuzz
```

This takes about 10 minutes. It runs the two targets below one after the other, never at the same
time:

1. `parse_file` for 5 minutes.
2. `round_trip` for 5 minutes.

Each is a single process that keeps one core busy. The first run also compiles everything, which
takes up to a minute and uses every core. If `parse_file` finds a failure, the run stops there and
`round_trip` does not start.

To change the time or run only one target:

```sh
just fuzz 60                     # 1 minute per target, so 2 minutes in all
just fuzz-target parse_file 900  # only parse_file, for 15 minutes
```

Nothing runs in parallel unless you ask for it. Extra arguments to `fuzz-target` go to libFuzzer,
and `-fork=N` keeps N processes, and so N cores, busy:

```sh
just fuzz-target parse_file 900 -fork=2                    # stop at the first failure
just fuzz-target parse_file 900 -fork=2 -ignore_crashes=1  # keep going and collect failures
```

| Target | Input | Checks |
| --- | --- | --- |
| `parse_file` | any text, as a task file | Errors point inside the file. An accepted file can be rewritten and read back unchanged, with the same bytes after the closing fence. |
| `round_trip` | a generated valid task | Writing the task and reading it back gives the same task. |

## When it finds something

The input is saved under `fuzz/artifacts/<target>/`.

```sh
just fuzz-replay parse_file fuzz/artifacts/parse_file/crash-…
just fuzz-min parse_file fuzz/artifacts/parse_file/crash-…
```

Turn the shrunk input into an ordinary failing test under `crates/pebble/src/parser/tests/`, then fix
the bug. That test is what guards against a regression, since fuzzing does not run in CI.

## Files

- `fuzz_targets/`: the targets.
- `seeds/`: small hand-written task files that give `parse_file` a starting point. Add one when the
  parser learns new syntax. Keep them under 512 bytes, the input limit set in the `justfile`.
  Keep about as many JSON-style seeds (`json*.md`) as block-style ones: the fuzzer mostly varies what
  it starts with, so lopsided seeds or a lopsided `corpus/` leave the other style barely tested.
- `yaml.dict`: strings the fuzzer splices into inputs.
- `Cargo.lock`: copied from the main workspace by `just fuzz` and `just fuzz-target` whenever that one
  has changed, so that fuzzing tests the dependency versions Pebble uses. Commit it when it changes.
- `corpus/`, `artifacts/`: what past runs found. Ignored by Git, and safe to delete, though the next
  run then starts from the seeds again.

## Is it still working?

A quiet run can also mean the fuzzer is not reaching anything. To check, put an old bug back and see
whether it is found. In `parse_task_file_detailed`, build `raw_str` with
`lines[1..end_idx].join("\n")`, which drops the final newline. Starting without a corpus on an
Apple Silicon Mac, both targets found it within about a minute. Move `corpus/` aside first, and undo
the change afterwards.
