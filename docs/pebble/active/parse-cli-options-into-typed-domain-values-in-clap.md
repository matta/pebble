---
id: pebl-06wevugvi6i
title: Parse CLI options into typed domain values in clap
status: done
created_at: 2026-12-21T00:43:53.864580+00:00
modified_at: 2026-12-21T01:29:42.107871+00:00
resolved_at: 2026-12-21T01:29:42.107838+00:00
tags:
  - cli
  - exit-codes
  - refactor
---

## Problem

Several CLI options bypass `clap`'s type-level parsing and leak into command handlers as raw `String` values that are validated manually at runtime. Because `clap` automatically maps parse failures to exit code `2` (usage error), bypassing it makes exit-code `1`-vs-`2` regressions easy to introduce—and both `config get` (`9b05f76`) and `list --sort` (`93a1220`) had historical exit-code bugs for this exact reason.

Seen at commit `93a1220`:

- `Commands::List { sort: Option<String> }` (`crates/pebble/src/cli.rs:143`) is parsed manually inside `run_list` via `SortSpec::parse` (`crates/pebble/src/commands/listing.rs:48-73`).
- `ConfigCommands::Get { key: String }` (`crates/pebble/src/cli.rs:345`) is validated manually inside `run_config_get` by serializing `Config` to `serde_json::Value` and indexing a `BTreeMap` (`crates/pebble/src/commands.rs:176-195, 279-294`).
- `non_blank` and `valid_tag` value parsers (`crates/pebble/src/cli.rs:14-36`) return plain `String`, discarding proof of validation once values enter `RunAddInput` / `RunUpdateInput`.
- `--body` and `--append-body` use magic `"-"` strings instead of a typed enum (`BodyArg::Inline(NonBlank) | BodyArg::Stdin`), checked ad hoc in `read_stdin_if_dash` and `run_update` (`crates/pebble/src/commands.rs:27-41`, `crates/pebble/src/commands_write.rs:106-112`).

## Approach

Apply "parse, don't validate" at the `clap` boundary:

1. Define `ConfigKey` (`IssuePrefix`, `TasksDir`, `ArchiveThresholdDays`) deriving `clap::ValueEnum` with kebab-case names matching `CONFIG_KEYS`. Replace `ConfigCommands::Get { key: String }` with `key: ConfigKey`, and replace `config_values_map()` JSON reflection in `run_config_get` with an exhaustive `match`.
2. Move `SortSpec` (and `ListSortField`) into a shared type implementing `FromStr`, and change `Commands::List { sort: Option<SortSpec> }`. Invalid `--sort` fails at `clap` parse time with exit `2` before loading `RunContext` or scanning disk.
3. Introduce `NonBlank` and `ValidTag` newtypes returned by the `clap` value parsers, and `BodyArg { Inline(NonBlank), Stdin }` for `--body` / `--append-body`.

## Decisions

- Verified `pebble config get --help`, `pebble list --help`, `pebble add --help`, `pebble update --help`, `pebble help-json`, and `cli_help_completeness` tests: `ConfigKey` (`ValueEnum`) enriches `config get --help` with per-key descriptions and preserves `help-json` output; `SortSpec`, `NonBlank`, `ValidTag`, and `BodyArg` preserve help text and `help-json` output.
- Left `pebble init --issue-prefix` and `--dir` as raw options here; their flag-vs-config behavior is tracked in `pebl-7tqipe17w3w`.
- Per `pebl-z5qhkimoq6e`, `clap` continues printing its own errors with terminal ANSI styling (`err.print()`), so `clap`-parsed options (`config get`, `list --sort`) are no longer tested in `test_errors_sanitize_hostile_arguments`.

## Checklist

- [x] Add/update unit and integration tests first (TDD) for `ConfigKey`, `SortSpec::from_str`, `NonBlank`, `ValidTag`, and `BodyArg`
- [x] Replace `ConfigCommands::Get::key` with `ConfigKey` (`ValueEnum`) and simplify `run_config_get`
- [x] Implement `FromStr` for `SortSpec` and parse `List::sort` in `cli.rs`
- [x] Introduce `NonBlank`, `ValidTag`, and `BodyArg` newtypes across `cli.rs`, `commands.rs`, `commands_add.rs`, and `commands_write.rs`
- [x] Verify `--help`, `help-json`, and `docs/cli-contract.md` stay aligned

## How to verify

`just check && just test`
