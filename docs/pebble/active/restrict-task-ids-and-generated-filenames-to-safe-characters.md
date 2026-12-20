---
id: pebl-vjg3127qe8k
title: Restrict task IDs and generated filenames to safe characters
status: todo
created_at: 2026-12-20T02:55:00.609098+00:00
tags:
  - cli
---

## Problem

An ID can hold any non-blank text. An invisible character in one makes the task hard to address: in a test with Haiku agents, four of five typed `demo-r2s` for an ID with a hidden U+009B, and got "not found". See "Can agents read it?" in `pebl-z5qhkimoq6e`.

Tested at 533ef96:

- `pebble check` passes IDs with U+009B, a zero-width space, a no-break space or a Cyrillic `а`.
- `init --issue-prefix` accepts anything, and `add` then builds IDs from it: `a b-fk2xa4if`, `a/../b-wxpxklr4`, and `-hkpwq2e0` for an empty prefix. A hand-edited `config.toml` has the same effect.

Generated filenames are nearly right already. `slugify` gave only `a-z`, `0-9`, `-` and `_`, with no leading `-`, for every Unicode character. The gap is names that Windows reserves: the titles `CON`, `nul`, `com1` and `LPT9.` give `con.md`, `nul.md`, `com1.md` and `lpt9.md`, though `docs/cli-contract.md` promises cross-platform safety.

## Decisions

Made by the user on 2026-12-19:

- Hardening tags, IDs and the filenames that Pebble chooses is enough for now. Tags are `pebl-n4rgzy0laoc`. Other invisible text in output is deferred to its own task.

## Open questions

- Which characters may an ID have? Claude suggests ASCII letters, digits, `-` and `_`, starting with a letter or digit. Uppercase has to stay, because the help for `init` uses `PROJ` as an example. Every ID in this repository fits.
- What happens to a bad ID in a file? Claude suggests the same as for tags: `check` fails, and other commands still work.
- What happens to a bad `issue-prefix`? Claude suggests that `init` and `add` refuse it with an error, and `check` reports it.

## Checklist

- [ ] Get the user's answers
- [ ] Write the failing tests first
- [ ] Report bad IDs in `pebble check`
- [ ] Refuse a bad `issue-prefix`
- [ ] Avoid names that Windows reserves in `slugify`
- [ ] Specify the rule in `docs/schema.md` and `docs/cli-contract.md`
- [ ] Raise the version in `crates/pebble/Cargo.toml`, because `check` can now fail on a project that used to pass
