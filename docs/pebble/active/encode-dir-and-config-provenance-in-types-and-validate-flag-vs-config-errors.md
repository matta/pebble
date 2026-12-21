---
id: pebl-7tqipe17w3w
title: Encode --dir and --config provenance in types and validate flag vs config errors
status: todo
created_at: 2026-12-21T00:43:54.242443+00:00
tags:
  - cli
  - exit-codes
  - bug
---

## Problem

Pebble's exit-code contract distinguishes flag-supplied errors (usage error, exit `2`) from config-file/runtime errors (exit `1`), but `RunContext` and config validation use booleans and untyped `eyre::Result<()>` that lose provenance.

Seen at commit `93a1220`:

1. **Inconsistent exit code for `--dir <file>`**: `RunContext` stores `tasks_dir: PathBuf` alongside `is_tasks_dir_from_flag: bool` (`crates/pebble/src/commands/context.rs:60-71`). `ensure_project()` only checks `is_missing(&self.tasks_dir)` when `is_tasks_dir_from_flag` is true (exiting `2`). If `--dir` points to an existing non-directory file (e.g. `--dir .pebble/config.toml`), `ensure_project()` returns `Ok(())`, provenance is lost, and `scan_tasks_dir()` returns a generic `eyre!` error (exit `1`). See `test_rust_backtrace_adds_the_source_line` in `crates/pebble/tests/integration/cli_errors.rs:368-382`.
2. **Untyped config validators require manual wrapping**: `validate_issue_prefix` and `validate_tasks_dir` (`crates/pebble/src/config.rs:95-110, 179-186`) return `eyre::Result<()>`. `commands_init.rs:117-118` must manually `.map_err(|err| UsageError(err.to_string()))` to produce exit `2`, while `commands_add.rs:112` relies on *not* wrapping so an invalid prefix in `config.toml` exits `1`.
3. **Boolean flag on `load_config`**: `load_config(path: &Path, is_explicit: bool)` (`crates/pebble/src/commands/context.rs:34`) uses a boolean instead of an enum capturing `Explicit(PathBuf)` vs `ProjectDefault(PathBuf)`.

## Approach

1. Replace booleans with provenance-carrying enums:
   - `ConfigSource::Explicit(PathBuf) | ConfigSource::ProjectDefault(PathBuf)`
   - `TasksDirSource::Flag(PathBuf) | TasksDirSource::Config { path: PathBuf, project_root: Option<PathBuf> }`
2. Validate `TasksDirSource::Flag(path)` in one place: if nothing exists at `path` **or** it is not a directory (e.g., regular file or broken symlink), return a usage error (exit `2`). Keep `TasksDirSource::Config` missing = warn + empty for normal commands (finding for `check`) and non-directory = runtime error (exit `1`).
3. Give `validate_issue_prefix` and `validate_tasks_dir` concrete domain error types (not `eyre::Report`) so callers explicitly classify them as usage (`init` flags) vs runtime (`config.toml` / `add`).

## Open questions

- **For the user**: Confirm that `--dir <existing-file>` (e.g. `--dir .pebble/config.toml list`) should exit `2` (usage error) rather than `1` (runtime error). Note that `test_rust_backtrace_adds_the_source_line` in `crates/pebble/tests/integration/cli_errors.rs:368-382` currently uses `--dir .pebble/config.toml` as its runtime-error trigger and would need a different runtime error fixture (e.g. a non-directory `tasks-dir` in `config.toml`).
- **For the user**: Should `pebble init --issue-prefix` / `--dir` on a project with an existing config file continue ignoring invalid values with a warning (current contract), or reject invalid values as usage errors?

## Checklist

- [ ] Settle open questions with the user and update `docs/cli-contract.md` if `--dir <file>` behavior is clarified
- [ ] Write failing tests first (TDD) for `--dir <file>` and typed validator error mapping
- [ ] Replace `is_explicit` / `is_tasks_dir_from_flag` with `ConfigSource` and `TasksDirSource` enums
- [ ] Return typed domain error types from `validate_issue_prefix` and `validate_tasks_dir`
- [ ] Update `test_rust_backtrace_adds_the_source_line` if `--dir <file>` changes to exit `2`

## How to verify

`just check && just test`
