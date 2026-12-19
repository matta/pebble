---
{
  "id": "pebl-fs52cztirv",
  "title": "Validate explicit config path and unknown config keys",
  "status": "todo",
  "created_at": "2026-12-18T21:20:38.455494+00:00",
  "tags": [
    "bug",
    "config"
  ]
}
---

Two config-loading gaps silently fall back to defaults instead of failing:
- RunContext::load (crates/pebble/src/commands.rs) checks config_path.exists() and silently uses Config::default() when --config or PEBBLE_CONFIG names a missing file (or fails with a raw I/O error if it names a directory). Fail with a usage error (exit 2).
- Config (crates/pebble/src/config.rs) does not reject unknown keys (e.g. misspelled task-dir). Decide and enforce unknown-key validation (e.g. serde deny_unknown_fields).

## Decisions

Settled by the agent on 2026-12-18:

- Reject unknown config keys with an error that names the key, in every command. That matches how pebble treats unreadable task files. The cost is that an older build fails on a config with a newer key, but it says which one.
- A `--config` or `PEBBLE_CONFIG` path that names a directory is also a usage error (exit 2).
