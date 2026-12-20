---
id: pebl-fs52cztirv
title: Validate explicit config path and unknown config keys
status: done
created_at: 2026-12-18T21:20:38.455494+00:00
modified_at: 2026-12-19T22:49:30.117403+00:00
resolved_at: 2026-12-19T22:49:30.117395+00:00
tags:
  - bug
  - config
---

Two config-loading gaps silently fall back to defaults instead of failing:
- RunContext::load (crates/pebble/src/commands.rs) checks config_path.exists() and silently uses Config::default() when --config or PEBBLE_CONFIG names a missing file (or fails with a raw I/O error if it names a directory). Fail with a usage error (exit 2).
- Config (crates/pebble/src/config.rs) does not reject unknown keys (e.g. misspelled task-dir). Decide and enforce unknown-key validation (e.g. serde deny_unknown_fields).

## Decisions

Settled by Matt on 2026-12-19, after comparing how other command-line tools handle this. It replaces an agent's decision of 2026-12-18 to reject unknown keys in every command.

- Commands ignore unknown config keys. `pebble check` reports them and fails. This is the rule that pebble already has for unknown frontmatter keys. It follows git, which ignores unknown keys so that old and new versions can share a config file.
- A `--config` or `PEBBLE_CONFIG` path that can't be read, for example because it is missing or a directory, is a usage error (exit 2). `git config --file`, `ssh -F` and `curl -K` fail here too.
- Known gap: pebble has nothing like git's `repositoryformatversion`, so a future key that is unsafe to ignore would be ignored by the builds that exist today. Accepted for now, because pebble is 0.x, projects pin one revision, and no such key is planned.

Rejected: an error in every command (as ssh, curl, ripgrep and clippy do), because an older build could not run at all on a config with a newer key. Also rejected: only a warning (as cargo, npm and rustfmt do), because it slips through CI.
