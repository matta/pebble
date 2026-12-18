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

## Scope

- Every path that writes a file: `add`, `add --blocks`, `update`, `--blocks` and `--remove-blocks` targets, reopening an archived task, and `check --fix`.
- Note: broader multi-file write atomicity and same-target mutation ordering are tracked separately in `pebl-65f9axpt5a`.
- The Markdown body stays byte-identical on frontmatter-only edits (keep the raw suffix after the closing `---` separate from the trimmed `TaskObject.body` view so `--json` output stays unchanged).
- Fail closed on parse errors or bad known-field data in any file a command reads; unknown top-level fields are ignored and preserved outside `check`.
- `check --fix` inserts a missing `created_at` surgically.
- New tasks are block-style YAML.

## Remove

- The canonical-format comparison in `commands_diagnostics.rs` and `commands_fix.rs`, and the `uncanonical_file` code. The module's validator now catches duplicate keys; confirm that with a test before deleting the comparison.
- `JsonTaskFrontmatter`, `get_content_for_disk`, and the `extra` map. Only the names of unknown fields are needed, for findings.
- Serde derives and doctests that exist only for frontmatter. Serde stays for `--json` and config.
- `serde-saphyr` as a runtime dependency. It moves to dev-dependencies.

## Tests to reverse, not delete

- `test_parse_invalid_json_frontmatter_does_not_fallback_to_yaml` in `parser.rs`: trailing commas and `{id: issue-1}` now parse as YAML.
- `cli_check_fix_normalization.rs`, and the canonical cases in `cli_check.rs` and `cli_fix.rs`: reformatted files now pass, and `--fix` leaves them alone.

## Checklist

- [ ] All write paths use the module, with verification
- [ ] High-value fail-closed and surgical-edit end-to-end tests from RFC section 5.4 and 7.1
- [ ] End-to-end Prettier round trips (section 7.2) using the repo-guided corpus and representative option sets
- [ ] A failed verification leaves the file unchanged
- [ ] `docs/schema.md`, `docs/cli-contract.md` and `AGENTS.md` describe YAML again, and RFC 005 is marked superseded by RFC 006
- [ ] Remove the stale `serde-saphyr` exclusion from `renovate.json` (leave `yaml-edit` on default Cargo patch automerge)
- [ ] #349 can be closed once this is released
