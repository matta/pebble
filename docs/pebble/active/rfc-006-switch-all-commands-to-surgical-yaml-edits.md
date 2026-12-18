---
{
  "id": "pebl-vd77ua8h6h",
  "title": "RFC 006: Switch all commands to surgical YAML edits",
  "status": "todo",
  "created_at": "2026-12-18T20:18:59.113538+00:00",
  "needs": [
    "pebl-2c61kiejfl",
    "pebl-mdfwef73bt"
  ],
  "tags": [
    "rfc006"
  ]
}
---

Implements RFC 006 (`docs/rfcs/006-lenient-yaml-frontmatter.md`) sections 3.3, 3.4, 5.4, 7.2 and 7.4.

## Why this is one change

**Reading, editing and writing must switch together.** Today `TaskNode::write_to_disk` rebuilds the whole file from the parsed struct. If reading became lenient first, `update` would erase whatever was read as absent, such as `priority: high`.

## Scope

- Every path that writes a file: `add`, `add --blocks`, `update`, `--blocks` and `--remove-blocks` targets, reopening an archived task, and `check --fix`.
- **Verify all edits before writing any.** `apply_reverse_update` currently writes targets one at a time inside its loop, before the main task is saved.
- The Markdown body stays byte-identical unless `--body` or `--append-body` is used. `extract_body_after_frontmatter` trims it today.
- A bad optional field costs only that field. An unreadable `needs` entry counts as a missing task, so the task is never ready.
- `update` can replace a bad scalar (`--priority 3`). Adding to or removing from a malformed list fails and leaves the file unchanged.
- `check --fix` only inserts a missing `created_at`. It never overwrites an invalid one.
- New tasks are block-style YAML.

## Remove

- The canonical-format comparison in `commands_diagnostics.rs` and `commands_fix.rs`, and the `uncanonical_file` code. The module's validator now catches duplicate keys; confirm that with a test before deleting the comparison.
- `JsonTaskFrontmatter`, `get_content_for_disk`, and the `extra` map. Only the names of unknown fields are needed, for findings.
- Serde derives and doctests that exist only for frontmatter. Serde stays for `--json` and config.
- `serde-saphyr` as a runtime dependency. It moves to dev-dependencies, and its Renovate rule stays.

## Tests to reverse, not delete

- `test_parse_invalid_json_frontmatter_does_not_fallback_to_yaml` in `parser.rs`: trailing commas and `{id: issue-1}` now parse as YAML.
- `cli_check_fix_normalization.rs`, and the canonical cases in `cli_check.rs` and `cli_fix.rs`: reformatted files now pass, and `--fix` leaves them alone.

## Checklist

- [ ] All write paths use the module, with verification
- [ ] Every example in RFC section 5.4 is a test
- [ ] End-to-end #349 tests (section 7.2): HEAD's JSON, then Prettier, then every command; then Prettier again on pebble's output
- [ ] A failed verification leaves every file involved unchanged, including with `--blocks`
- [ ] `docs/schema.md`, `docs/cli-contract.md` and `AGENTS.md` describe YAML again, and RFC 005 is marked superseded by RFC 006
- [ ] #349 can be closed once this is released
