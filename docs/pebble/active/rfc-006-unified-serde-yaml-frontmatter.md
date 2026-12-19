---
{
  "id": "pebl-vd77ua8h6h",
  "title": "RFC 006: Unified serde-saphyr YAML read/write and drop uncanonical_file",
  "status": "todo",
  "created_at": "2026-12-18T20:18:59.113538+00:00",
  "modified_at": "2026-12-18T23:57:25.842811+00:00",
  "needs": [
    "pebl-2c61kiejfl"
  ],
  "tags": [
    "rfc006"
  ]
}
---

Implements RFC 006 (`docs/rfcs/006-fail-closed-yaml-frontmatter.md`) sections 3, 4, 6, and 7.1–7.3.

## Starting point

Reverting most of commit `9e94700` is a convenient mechanical starting point for restoring `YamlTaskFrontmatter`, YAML docs/test fixtures, and unpinning `serde-saphyr`—while keeping `Option<Vec<String>>` for `needs`/`tags` and the valid-JSON parsing tests in `parser.rs`, and leaving `713180e` and `05b5cca` alone.

## Scope

- Upgrade `serde-saphyr` from pinned `=0.0.29` to v2 and remove the `serde-saphyr` exclusion from `renovate.json`.
- Remove the `{`-prefix strict `serde_json` dispatch in `parser.rs` so all frontmatter (block YAML, flow YAML, legacy JSON, Prettier-reformatted JSON with trailing commas) parses through `serde-saphyr`.
- Configure `serde-saphyr` v2 read options explicitly:
  - Duplicate-key rejection (explicitly test duplicate known keys, duplicate unknown keys, and duplicate keys interacting with `#[serde(flatten)] extra` *before* removing `uncanonical_file`).
  - Strict YAML 1.2 scalar handling (`strict_booleans`, `leading_zero_numbers_as_strings`, `underscored_numbers_as_strings`) so known strings (`title: no`, `id: 0123`, `id: 3e8`) and `extra` values round-trip without silent coercion.
  - Safe handling/rejection of multi-document streams and pathological YAML constructs (cyclic anchors, alias expansion bombs, merge keys `<<`, explicit tags).
  - Explicit post-parse validation for non-blank `id` (no surrounding whitespace), non-blank `title`, and non-blank entries in `needs`/`tags`; absent/null/blank optional fields map to `None`/empty.
- Serialize frontmatter as clean block YAML via `serde-saphyr` (`compact_list_indent: false`, `yaml_12: true`, `no_lang_directive: true`, stripping optional `---\n` / `...\n` document markers) in `models.rs`.
- Preserve the Markdown body byte-for-byte on frontmatter-only writes (`update`, `add --blocks`, `--blocks`/`--remove-blocks` targets, reopening an archived task, and `check --fix` backfilling `created_at`) by storing the raw suffix after the closing `---` alongside the trimmed `TaskNode.body` view used for `--json` output.
- Note: broader multi-file write atomicity and same-target mutation ordering are tracked separately in `pebl-65f9axpt5a`.

## Remove

- The `{`-prefix `serde_json` frontmatter branch in `parser.rs`.
- `JsonTaskFrontmatter` (replaced with YAML serialization in `models.rs`).
- The canonical-format comparison in `commands_diagnostics.rs` and `commands_fix.rs`, and the `uncanonical_file` diagnostic code. Confirm duplicate-key rejection with a test before deleting the comparison.
- The `serde-saphyr` exclusion in `renovate.json`.

## Tests to reverse, not delete

- `test_parse_invalid_json_frontmatter_does_not_fallback_to_yaml` in `parser.rs`: trailing commas and `{id: issue-1}` now parse cleanly as YAML.
- `cli_check_fix_normalization.rs`, and the canonical cases in `cli_check.rs` and `cli_fix.rs`: reformatted valid YAML/JSON files now pass `check`, and `check --fix` leaves them alone.

## Checklist

- [ ] `serde-saphyr` v2 upgraded, configured, and unexcluded in `renovate.json`
- [ ] Soundness & round-trip unit tests (RFC section 7.1): duplicate keys (including with `#[serde(flatten)]`), coercion & `extra` round-trips, null/blank handling, column-0 fence boundaries, and pathological/unsupported YAML inputs
- [ ] Static Prettier 3.10.3 regression fixtures (RFC section 7.2: defaults with trailing commas, `singleQuote`, `proseWrap: always`, `tabWidth: 4`, `endOfLine: crlf`) plus real-repo JSON (`docs/pebble/active/`) and historical YAML (`ad3b8bd`) parsing tests
- [ ] Markdown body byte-preservation tests across frontmatter-only write paths while keeping `--json` `body` output unchanged (RFC section 7.3)
- [ ] `uncanonical_file` removed and normalization tests reversed
- [ ] `docs/schema.md`, `docs/cli-contract.md`, and `AGENTS.md` updated for YAML frontmatter; RFC 005 marked superseded by RFC 006 and RFC 006 marked `FROZEN`
- [ ] #349 can be closed once this is released
