---
{
  "id": "pebl-n3vub0x47x",
  "title": "Consider migrating task frontmatter from YAML to JSON",
  "status": "done",
  "created_at": "2026-12-18T00:12:59.744518+00:00",
  "modified_at": "2026-12-18T00:38:09.494313+00:00",
  "resolved_at": "2026-12-18T00:38:09.494298+00:00",
  "tags": [
    "rfc",
    "design"
  ]
}
---

## Summary

Strongly consider replacing YAML frontmatter with JSON frontmatter to eliminate YAML specification warts, implicit coercion pitfalls, and `serde-saphyr` serializer churn.

## Frontmatter Format History in This Repo

Pebble has already moved through three storage/frontmatter eras:

1. **JSONL on a hidden Git worktree -> YAML frontmatter (`---`)** (`docs/rfcs/001-reimagining-pebble.md`)
   - Pivoted from a single JSONL file to one Markdown file per task for clean Git diffs, native rendering in GitHub/IDEs, and a shared human/agent representation.
   - YAML itself was not deeply debated; it was adopted as the default Markdown frontmatter convention.

2. **YAML (`---`) -> TOML (`+++`)** (`docs/rfcs/004-toml-frontmatter.md`, `conductor/archive/toml_frontmatter_20260222/spec.md`)
   - Dropped `serde_yaml` (deprecated, `unsafe-libyaml`, fragmented forks) in favor of the `toml` crate already used for `.pebble/config.toml`.
   - Cited YAML's implicit type coercion ("Norway problem"), TOML's strict typing, native RFC 3339 datetimes, and Rust ecosystem alignment.
   - Explicitly rejected JSON in RFC 004 section 5.3: *"JSON lacks comments, multiline strings, and native datetime support. It is excessively strict for human-authored metadata."*
   - `docs/ux-for-agents.md` was written during this period and still argues for Markdown + TOML over JSON on diffs, readability, and token efficiency.

3. **TOML (`+++`) -> YAML (`---`) via `serde-saphyr`** (`docs/rfcs/005-yaml-frontmatter.md`, `docs/pebble/plan-rfc-005-yaml-frontmatter-migration.md`)
   - Reverted to YAML because TOML multiline strings (`"""` / `'''`) can legally contain `\n+++`, making naive line-based frontmatter boundary detection unsound without a lexer or backtracking parser.
   - Adopted `serde-saphyr` to avoid `unsafe-libyaml`.
   - Recent `serde-saphyr` upgrades (`5f501f3` for `0.0.29`, `fe1ce35` for `2.0.0`) demonstrate ongoing friction in `crates/pebble/src/models.rs`: having to pin `compact_list_indent: false`, `yaml_12: true`, `no_lang_directive: true`, and manually strip `---\n` / `...\n` document markers to keep canonical output stable.

## Technical Gotchas, Churn, and Cognitive Overhead of YAML

Concrete evidence collected during PR #346 (`serde-saphyr` `0.0.29` -> `2.2.0`, 2026-12-17) showing why YAML imposes a recurring engineering and cognitive tax far beyond its surface simplicity:

### 1. Recurring Canonicalization Churn on Routine Dependency Bumps
- Pebble enforces byte-exact canonical frontmatter (`disk_content != canonical_content` in `crates/pebble/src/commands_diagnostics.rs`), so *any* formatting heuristic change in the YAML serializer breaks `pebble check` across the entire repository.
- **Two breakages in a single day (2026-12-17):**
  - `5f501f3` (`serde-saphyr` `0.0.29`): default sequence indentation changed, requiring `compact_list_indent: false` to restore canonical output.
  - PR #346 / `fe1ce35` (`serde-saphyr` `2.2.0`): `yaml_12: false` expanded from quoting only YAML 1.1 booleans (`yes`/`no`/`on`/`off`/`y`/`n`) to quoting *all* YAML 1.1-ambiguous scalars—including RFC 3339 timestamps (`created_at: "2026-03-01T00:00:00+00:00"`). That broke `cargo pebble check` on all 65 task files in `docs/pebble/` and 6 integration tests in `crates/pebble/tests/integration/cli_check.rs`.

### 2. The Unsolvable YAML 1.1 vs. YAML 1.2 Interoperability Trap
Because real-world Markdown/YAML ecosystems split across YAML 1.1 (`PyYAML`, `python-frontmatter`, Ruby `Psych`, older Go tools), hybrid resolvers (`gray-matter`/`js-yaml` uses YAML 1.2 booleans but still coerces unquoted ISO timestamps into JS `Date` objects), and YAML 1.2 (`serde-saphyr`), there is no single "clean and universally safe" YAML output:
- **YAML 1.2 quoting (`yaml_12: true`, `no_lang_directive: true`):** Keeps timestamps unquoted and diffs clean, *but stops quoting `no`/`yes`/`on`/`off`/`y`/`n`*. Any external YAML 1.1 reader immediately hits the "Norway problem" (`no` -> `false`) and coerces unquoted timestamps into native date/time objects.
- **YAML 1.1-safe quoting (`yaml_12: false`):** Protects external YAML 1.1 and 1.2 readers, *but forces quotes around every timestamp*, sexagesimal (`"12:30"`), and YAML 1.1 boolean word—requiring a repo-wide re-canonicalization whenever quoting heuristics evolve.
- **Quote everything (`quote_all: true`):** Eliminates ambiguity across all YAML versions, *but turns YAML into noisier pseudo-JSON* while still paying YAML's parser complexity, spec edge cases, and serializer dependency churn. Once you have to quote strings to make YAML safe, you have already given up YAML's primary aesthetic advantage.

### 3. Subtle Reader/Writer Asymmetries & Silent Round-Trip Bugs (Even Within One Crate)
Even when Pebble uses `serde-saphyr` for both reading and writing, the serializer and deserializer defaults do not form a clean round-trip contract without careful multi-flag coordination:
- **Silent data corruption in `extra` (`BTreeMap<String, serde_json::Value>`):** `serde_saphyr::from_str` defaults to `strict_booleans: false` (accepting YAML 1.1 booleans during untyped `deserialize_any`), `leading_zero_numbers_as_strings: false`, and `underscored_numbers_as_strings: false`. Paired with `yaml_12: true` on write (`fe1ce35`), a string `"no"` in an unknown frontmatter key serializes unquoted (`key: no`) and deserializes back as `serde_json::Value::Bool(false)`.
- **Silent breaking changes for agent-written YAML (`serde-saphyr` v2.1+ #233):** Blank or null sequences (`needs:` or `tags: null`), which humans and LLMs routinely write when editing frontmatter by hand, changed from deserializing as `vec![]` in `0.0.29` to returning a **hard parse error** in `2.1+` unless every sequence field is wrapped in `Option<Vec<String>>` + `unwrap_or_default()`.
- **Six knobs just to approximate "boring, predictable key-value data":** Making YAML merely *robust* for both external tools and agent edits required coordinating:
  1. `compact_list_indent: false` (write)
  2. `yaml_12` + `no_lang_directive` tradeoff (write)
  3. Manual `---\n` and `...\n` document marker stripping (write)
  4. `strict_booleans: true` (read)
  5. `leading_zero_numbers_as_strings: true` + `underscored_numbers_as_strings: true` (read)
  6. `Option<Vec<String>>` null-sequence tolerance for `needs` / `tags` (read)
- With JSON (`serde_json`), **zero of these knobs exist**: strings are always quoted, booleans are only `true`/`false`, numbers have one grammar, `[]` vs `null` is explicit, and `serde_json::to_string_pretty` has been byte-stable for a decade.

### 4. Agent Authoring Hazards & Conversational Cognitive Overhead
- **Disproportionate cognitive tax:** A single routine Renovate dependency bump (`serde-saphyr` v2) derailed into debugging 65 broken files, auditing `serde-saphyr` internal `quoting.rs` / `options.rs` / `deserializer.rs` source across `0.0.29` and `2.2.0`, and running a 5-question design interview (`/grill-me`) just to decide quoting, read-side coercion flags, null-sequence handling, and migration rollout.
- **Recurring mental model burden:** Every contributor, coding agent, and third-party tool author interacting with Pebble files has to understand *which* YAML dialect Pebble emits vs. accepts, why timestamps are or aren't quoted, and why hand-edits like `title: foo: bar`, `#` comments, `needs:`, or `country: NO` behave subtly differently across parsers.
- **Agent reliability:** Coding agents know JSON's single, context-free grammar cold; YAML invites silent syntax and coercion bugs whenever agents hand-edit frontmatter (unquoted colons in titles, indentation drift, blank `needs:`, YAML 1.1 boolean/octal/timestamp surprises).

## Why Previous Objections to JSON No Longer Hold

Re-evaluating the arguments from RFC 004 and RFC 005 against Pebble's actual codebase:

- **Boundary detection (RFC 005's main reason for leaving TOML):** Not an issue for JSON.
  - JSON forbids unescaped newlines inside strings, so a `---` delimiter (or closing `}` at column 0) can never appear inside a JSON string.
  - Furthermore, a top-level `{ ... }` object is self-delimiting: `serde_json::Deserializer::from_str(content).into_iter::<...>()` exposes `byte_offset()` directly, enabling Hugo-style bare `{ ... }` frontmatter with zero custom delimiter scanning (or `---`-fenced JSON if preferred).
- **Native datetimes (RFC 004 section 5.3):** Pebble already dropped native datetimes in RFC 005. `crates/pebble/src/parser.rs` deserializes `created_at`, `modified_at`, and `resolved_at` as `Option<String>` and parses RFC 3339 explicitly via `chrono`.
- **Multiline strings (RFC 004 section 5.3):** None of Pebble's frontmatter fields are multiline; prose lives in the Markdown body.
- **Comments (RFC 004 section 5.3):** Pebble already discards comments on any CLI write (`pebble update`, `pebble fix`) because `TaskNode::get_content_for_disk` re-serializes the struct from scratch without an AST.
- **Dependency & code simplicity:** `serde_json` is already a workspace dependency (`Cargo.toml`) for `--json` output, and `TaskFrontmatter.extra` is already `BTreeMap<String, serde_json::Value>` in `crates/pebble/src/models.rs`. Moving to JSON allows dropping `serde-saphyr` entirely and relying on `serde_json::to_string_pretty`'s decade-stable output.

## Remaining Tradeoffs Favoring YAML

There is no remaining technical advantage for YAML over JSON; the tradeoff is purely ergonomic/ecosystem:

1. **Markdown renderer ecosystem:** GitHub, Obsidian, and Markdown editors natively recognize `---` YAML frontmatter (e.g., GitHub renders it as a metadata table). Bare `{ ... }` JSON frontmatter does not get that rendering.
   - *Note:* Because YAML 1.2 is a strict superset of JSON, JSON wrapped in `---` delimiters is technically valid YAML 1.2, though some simpler Markdown viewers still expect block-style `key: value` lines.
2. **Human reading/editing & diffs:** JSON adds quotes, braces, and commas; adding/removing the last field or array entry touches two lines in Git diffs due to trailing-comma rules.
   - *Counterpoint:* Pebble's own Direct File Access Contract (`docs/rfcs/001-reimagining-pebble.md` section 4.3) directs humans and agents to edit the **Markdown body** directly while using the CLI (`pebble add` / `pebble update`) for frontmatter mutations.
3. **Migration cost:** This would be the third frontmatter migration, though the code surface is well-isolated (`parser.rs`, `models.rs`, `graph.rs`, tests, docs, and `docs/pebble/*.md`).

## Resolved Decisions & Implementation Summary

> **Superseded:** The JSON frontmatter decision below (shipped in `ae5932c`) was superseded by [RFC 006](../../rfcs/006-fail-closed-yaml-frontmatter.md) (`pebl-vd77ua8h6h`, PR #350), which returned to YAML 1.2 frontmatter parsed and written with `serde-saphyr` v2 while keeping read compatibility for legacy JSON frontmatter.

- [x] **Delimiter convention:** `---`-wrapped JSON (`---\n{ ... }\n---\n\nbody`), retaining `---` task discovery and YAML 1.2 compatibility while keeping `serde_json` boundary detection sound.
- [x] **Read-path compatibility:** Indefinite read-only legacy YAML support retained via `serde-saphyr` pinned at `=0.0.29` (Renovate regular updates disabled, vulnerability alerts kept); parser dispatches strictly to `serde_json` when trimmed payload starts with `{`, otherwise `serde_saphyr`, and tolerates `null` for `needs`/`tags`.
- [x] **Canonical JSON serialization:** `serde_json::to_string_pretty` (2-space indent, multi-line arrays), struct field order, `dt.to_rfc3339()` strings, omitting `None` fields and empty `needs`/`tags`, preserving `extra` in `BTreeMap` order.
- [x] **Migration & docs:** Formal RFC 006 skipped (rationale kept here); live docs (`docs/schema.md`, `docs/cli-contract.md`, `AGENTS.md`) and Rustdocs updated; `pebble check` flags legacy YAML via `uncanonical_file` and `pebble check --fix` / `pebble update` / `pebble add` write canonical JSON. All 67 existing repository tasks converted in an isolated commit with identical `list --all --json` and `next --json` output.
