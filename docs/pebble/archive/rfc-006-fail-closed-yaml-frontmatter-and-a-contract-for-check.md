---
id: pebl-y0kjishf6ny
title: "RFC 006: Fail-closed YAML frontmatter and a contract for check"
status: done
created_at: 2026-12-18T20:12:34Z
resolved_at: 2026-12-19T00:29:03Z
tags:
  - rfc
---

[STATUS: FROZEN]
Supersedes: RFC 005, and the JSON frontmatter decision recorded in task `pebl-n3vub0x47x`

# RFC 006: Fail-Closed YAML Frontmatter and a Contract for `check`

## 1. Summary

- Frontmatter is YAML 1.2, parsed and serialized with `serde-saphyr` (v2). Pebble reads any valid YAML style, including the JSON that current HEAD writes and Prettier's reformatted output.
- CLI writes emit clean block-style YAML for the frontmatter block and preserve the Markdown body byte-for-byte.
- `pebble check` enforces a written contract (`C1`–`C11`). Every `*.md` file under `tasks-dir` must load completely, formatting is never a finding, and every finding fails the command.
- Every other command fails closed on parse errors or invalid known-field data in any file it reads.

## 2. Motivation

### 2.1 What went wrong

[Issue #349](https://github.com/matta/pebble/issues/349): a project switched to JSON frontmatter and then ran Prettier. Prettier treats the block between `---` lines as YAML, where trailing commas are valid, and added them. Pebble parses a block starting with `{` as strict JSON, so it could no longer read any task. `pebble check` printed warnings, said the graph was healthy, and exited 0. CI passed with every task missing.

There were two separate failures:

1. **Pebble was too strict about formatting.** It rejected valid YAML formatting (like trailing commas in `{ ... }` blocks) and flagged files as "not canonical" whenever bytes differed from Pebble's serializer output.
2. **`check` and file loading were too lax about meaning.** They silently ignored files they could not read.

This RFC reverses both.

### 2.2 Why formatting fought external tools and dependency updates

`pebble check` currently compares each file byte-for-byte with `TaskNode::get_content_for_disk()` (`uncanonical_file`). Any external formatter (such as Prettier), and any minor quoting or indentation change in a YAML serializer upgrade, breaks that comparison across the entire repository. That comparison—not YAML serialization itself—drove the repeated churn between YAML, TOML, and JSON.

RFC 001 set out the principle "Permissive Writes, Strict Evaluation". This RFC applies permissiveness to frontmatter formatting (never failing on style differences) while moving parsing and validation to fail closed.

### 2.3 From repo scraper to task database

Pebble was originally imagined as a scraper across the entire repository that looked for task files among ordinary documentation. That history motivated silently skipping files that lacked frontmatter or failed to parse. Now that Pebble has a single configured `tasks-dir`, that directory is a task database, not a mixed documentation tree, so we can hold it to stricter requirements: every `*.md` file inside `tasks-dir` is a task, and broken files fail closed instead of vanishing behind warnings.

## 3. Frontmatter format

### 3.1 Reading

- Frontmatter is one YAML 1.2 mapping. The opening `---` is the first line and the closing `---` is on its own line. Both start at column 0 and may have trailing spaces (an indented `---` inside a block scalar does not end frontmatter).
- All frontmatter goes through `serde-saphyr`. There is no special case for a leading `{`.
- Known string fields use the text as written: `title: no`, `title: 123`, `id: 0123`, and `id: 3e8` are strings, not booleans or numbers. Strict YAML 1.2 read options (`strict_booleans`, `leading_zero_numbers_as_strings`, `underscored_numbers_as_strings`) also prevent silent coercion in unknown fields (`extra`).
- An absent, `null`, or blank optional field (`priority`, `modified_at`, `resolved_at`, `needs`, `tags`) means the field is absent/empty.
- Explicit post-parse validation rejects blank `id`, `id` with surrounding whitespace, blank `title`, and blank entries in `needs` or `tags`.
- Duplicate keys (both known and unknown) are errors.
- Multi-document streams and pathological YAML constructs (cyclic anchors, alias expansion bombs, merge keys `<<`, explicit YAML tags) are rejected or strictly bounded on parse without panicking, hanging, or exhausting memory.

### 3.2 JSON compatibility and Prettier policy

- **Legacy JSON compatibility:** JSON files written by earlier versions of Pebble keep working indefinitely because YAML 1.2 is a superset of JSON. Pebble does **not** keep a file in JSON format once a command writes to it; writing a task emits block YAML.
- **Prettier policy (one-way tolerance, not formatter mimicry):** Pebble promises that valid YAML produced by Prettier—under default options or common custom options (`singleQuote`, `tabWidth: 4`, `proseWrap: always`, `trailingComma: none`, `endOfLine: crlf`)—parses cleanly and passes `pebble check`. Pebble does **not** promise byte-exact idempotence with Prettier's formatter output on CLI writes. Projects that run `prettier --check` in CI with custom options can either let Prettier reformat after CLI edits or add `tasks-dir` to `.prettierignore`.

### 3.3 Writing

- Commands that write a task (`add`, `add --blocks`, `update`, reopening an archived task, and `check --fix` when backfilling `created_at`) serialize `TaskFrontmatter` as block-style YAML via `serde-saphyr` (`compact_list_indent: false`, `yaml_12: true`, `no_lang_directive: true`) in schema field order, omitting `None` fields and empty `needs`/`tags`, and preserving unknown top-level keys (`extra`) in `BTreeMap` order.
- **Markdown body preservation:** Frontmatter-only writes splice only the frontmatter slice between the `---` fences and preserve the raw suffix after the closing `---` byte-for-byte (line endings, blank lines, trailing whitespace, missing trailing newline) while keeping the trimmed `TaskNode.body` view for `--json` output. `--body` and `--append-body` replace or append to the body as documented.
- Frontmatter comments and custom frontmatter formatting (key order, quote style, inline arrays) are not preserved across CLI writes. Per RFC 001 §4.3, free-form notes belong in the Markdown body.

## 4. `check --fix` and formatting

| Command | Effect on frontmatter |
|---|---|
| `pebble check` | None |
| `pebble check --fix` | Backfills a missing `created_at` (rewriting only that file's frontmatter, leaving the Markdown body untouched); leaves all other files alone |

Non-canonical formatting is never a finding, and `uncanonical_file` is removed. Legacy JSON and hand-formatted YAML files remain valid without conversion and normalize to block YAML naturally whenever a CLI command updates them. (A bulk conversion flag such as `--canonicalize` is intentionally omitted to keep the CLI surface minimal, and can be added trivially later if needed.)

## 5. Handling problems in task files

Pebble fails closed on corrupt frontmatter:

> 1. **`check` scans the entire `tasks-dir` and fails if anything is wrong.** It has no warnings: every finding exits 1.
> 2. **Every other command fails closed on any parse error or bad known-field data in files it consults.** Commands are not required to read the entire `tasks-dir`, and so are not required to report errors in files they have not read (that is `check`'s job); they simply never silently drop or warn-only about broken files they do read.

What remains permissible outside `check` are intentional graph/layout states (dangling `needs`, cycles, directory placement) and ergonomic defaults for absent optional/backfillable fields such as missing `created_at` (which `check --fix` repairs). Unknown top-level fields fail `check` (catching typos like `depends_on`) while remaining non-fatal for other commands so an older Pebble stays usable on files written by a newer one.

### 5.1 The contract

These are the requirements enforced by `check`. Each exists to prevent a specific harm. A requirement without one does not belong here.

| # | Requirement | Harm prevented |
|---|---|---|
| C1 | Every `*.md` file under `tasks-dir` is a task, at any depth and in any letter case of the extension. There are no exempt filenames; files with other extensions are ignored. | A damaged fence or misplaced note makes a task vanish |
| C2 | Each file is readable UTF-8 and has frontmatter as defined in section 3.1. | Lost tasks and lost values |
| C3 | `id` is present, not blank, has no surrounding whitespace, and is unique. | The task can't be addressed |
| C4 | `title` is present and not blank. | The task can't be identified |
| C5 | `status` is present and is one of the four known values. | Readiness can't be decided |
| C6 | `created_at` is present and is RFC 3339. | Wrong ordering |
| C7 | Other known fields are absent, null, blank or valid: `priority` is 0 to 99, `modified_at` and `resolved_at` are RFC 3339, `needs` and `tags` are lists of non-blank strings. | Lost edges or ordering |
| C8 | There are no other top-level fields (section 5.2). | A misspelled `needs` makes a blocked task look ready |
| C9 | Every `needs` target exists, and there are no cycles. | Tasks blocked forever |
| C10 | Tasks live under `active/` or `archive/`, and unfinished tasks are not in `archive/`. | People searching `active/` miss work |
| C11 | `tasks-dir` exists as a directory, and every detected `*.md` file parses successfully (`detected == parsed`, i.e., zero invalid task files). If `tasks-dir` is missing, fail with an error explaining the problem and how to initialize it (`pebble init`). | Broken files or missing database can't be silently skipped |

C11 does **not** require at least one task: an empty `tasks-dir` (0 detected, 0 parsed, 0 invalid) passes `check`. Pass/fail is based on detectable task file counts versus successfully parsed task file counts, not on having a non-zero number of tasks.

C2 to C4 must ship with or before the removal of the canonical-format comparison. Today that comparison is the only thing that catches a blank `id`, a blank `title`, or a duplicated unknown JSON key.

### 5.2 Unknown fields

Pebble does not support custom fields. An unknown field is most likely a mistake, such as `depends_on` instead of `needs`, so `check` fails on it, as it does today. Other commands silently ignore and preserve unknown fields (via `extra: BTreeMap<String, serde_json::Value>`) so an older Pebble stays usable on files written by a newer one.

To limit compatibility problems when evolving the frontmatter schema:

- When writing frontmatter, Pebble only includes a newly introduced optional key when someone uses the feature behind it (absent/default values are omitted).
- Pebble must not introduce a new required frontmatter key without a `check --fix` repair that backfills it when rewriting frontmatter.

A list of allowed extra fields in `.pebble/config.toml` was considered. It would prevent no harm, and nobody has asked for it. It can be added later without breaking anything.

### 5.3 Output

- **Success:** `Checked 67 task files. No problems found.`
- **JSON:** adds `"detected": 67` and `"parsed": 67` to `check --json` and `check --fix --json`, so "parsed 0 of 67 files" can never look like "everything is fine".
- **Findings** name the file, with a line number where one is known (e.g., syntax/deserialization errors from `serde-saphyr`). Unreadable files and every copy of a duplicate ID are findings too.
- **`check` runs in two stages:** Stage 1 parses and validates every `*.md` file and checks for duplicate IDs. If any file fails to parse in Stage 1, `check` reports all Stage 1 findings and skips Stage 2 (dangling `needs` and cycles) so unparseable files never produce cascading false `dangling_need` reports. When all files parse cleanly, duplicate IDs must not hide other findings in their copies or trigger false dangling reports in dependents.
- **`--warn-only` is removed.** It exists to let problems through. Anyone who needs that can write `|| true`.

### 5.4 Applying the rules

| Problem | `check` | Other commands (when file is read) |
|---|---|---|
| **Unreadable or invalid YAML:** broken syntax, missing fences, non-UTF-8, duplicate keys, unsupported/pathological YAML | Fails | Fails closed |
| **Bad known field:** wrong type, shape, range, or blank required field (`id`, `title`, `status`, `priority`, `created_at` when present, `modified_at`, `resolved_at`, `needs`, `tags`) | Fails | Fails closed |
| **Duplicate `id` across multiple files** | Fails (reports every copy) | Fails closed if discovered; single-ID lookups are not required to scan the whole directory to prove uniqueness (first file wins) |
| **Unknown top-level field** (e.g., `depends_on`) | Fails | Silently ignored and preserved |
| **Absent `created_at`, or graph/location anomaly:** missing `created_at`, dangling `needs`, cycle, wrong directory | Fails | Uses the task with defaults (`check --fix` repairs missing `created_at`) |

**Examples**

| Scenario | Result | Why |
|---|---|---|
| `priority: high`, then `list` or `update` | Fails | Bad data in a known field fails closed |
| `needs: pebl-1` (scalar) or `needs: [pebl-1, {id: pebl-2}]`, then `next` | Fails | Bad shape in a known field fails closed |
| Trailing comma in JSON (after step 2) | Succeeds | Valid YAML 1.2 |
| `depends_on: [pebl-1]`, then `list` / `check` | `list` succeeds silently; `check` fails | Unknown fields are silently ignored outside `check` |
| Missing `created_at`, then `list` / `check` / `check --fix` | `list` succeeds; `check` fails; `check --fix` backfills it and rewrites the frontmatter | Ergonomic default with deterministic repair |
| `list` or `check` in a new project with an empty `tasks-dir` | Empty list / 0 detected, 0 invalid; exits 0 | No invalid task files |
| `tasks-dir` does not exist | Fails with guidance on running `pebble init` | Missing task database |

`check --fix` refuses to mutate unparseable files, repairs missing `created_at`, and fails if any findings remain.

## 6. Implementation approach

### 6.1 Unified `serde-saphyr` v2 parsing and serialization

Pebble already uses [`serde-saphyr`](https://crates.io/crates/serde-saphyr) (26M recent downloads, 880 dependent crates) for legacy YAML reads. Upgrading it from pinned `=0.0.29` to v2 and using it for both parsing and serialization gives one battle-tested YAML 1.2 engine driven directly by `TaskFrontmatter`:

- Remove the `{`-prefix `serde_json` branch in `crates/pebble/src/parser.rs` so all frontmatter parses through `serde-saphyr`.
- Configure `serde-saphyr` read options explicitly: duplicate-key rejection (verified with `#[serde(flatten)]` before removing `uncanonical_file`), `strict_booleans`, `leading_zero_numbers_as_strings`, `underscored_numbers_as_strings`, and alias/merge/budget bounds.
- Serialize frontmatter via `serde-saphyr` with `compact_list_indent: false`, `yaml_12: true`, and `no_lang_directive: true`, stripping optional `---\n` / `...\n` document markers.
- Keep `TaskNode` as the single mutable model across all commands (`add`, `update`, `archive`, `check --fix`), storing the raw suffix after the closing `---` fence alongside the trimmed `body` view so frontmatter-only writes leave the Markdown body byte-for-byte intact.
- Remove the `serde-saphyr` exclusion from `renovate.json`: without `uncanonical_file`, minor serializer output changes no longer break `pebble check`.

### 6.2 Alternatives considered

- **`yaml-edit` lossless CST surgical editing:** Initially considered when this RFC proposed lenient reading (where rewriting the full frontmatter block would have erased invalid values treated as absent). Once parsing moved to fail closed, surgical editing only preserved frontmatter comments and untouched-line formatting, at the cost of a young `0.3.x` CST library (1 maintainer, 40 dependent crates, data-damaging bugs as recently as October 2026), multiple mutation workarounds, a custom UTF-16 surrogate decoder, a second hand-written YAML emitter for Prettier-default stability, runtime read-back verification, a dual-parser dev oracle, Node/Prettier fixture scripts, and refactoring every command write path from `TaskNode` mutation to field-level patching. Not worth the complexity or corruption surface; if real users later demonstrate a concrete need for preserving frontmatter comments/style, surgical editing can be added behind this same `check` contract.
- **`serde-saphyr` read + `serde_json` write:** Avoids YAML serialization quirks, but Prettier immediately reformats JSON inside `---` fences on every run, and humans and Markdown viewers prefer block YAML.
- **Keep strict JSON and tolerate trailing commas:** Fixes only one Prettier transformation while breaking on `singleQuote`, `proseWrap`, and hand-edited YAML.

## 7. Test plan

Tests are written before the code they cover, as `AGENTS.md` requires. Focus on high-value cases that prevent real regressions without maintaining a second parser oracle or Node/Prettier tooling.

### 7.1 `serde-saphyr` v2 soundness & round-trip unit tests

- **Duplicate keys:** duplicate known key, duplicate unknown key, and duplicate key interacting with `#[serde(flatten)] extra` must fail closed (verified before removing `uncanonical_file`).
- **Coercion & round-trip safety:**
  - Known string fields: `title: no`, `title: true`, `title: 123`, `id: 0123`, `id: 3e8`, unquoted RFC 3339 timestamps, UTF-16 surrogate pairs (`"\uD83D\uDE80"`), colons, and `#349` in titles.
  - Unknown fields (`extra`): `"no"`, `"0123"`, `"1_000"`, nested objects/arrays survive `parse -> write_to_disk -> parse` without silent type corruption.
- **Null / blank semantics:** absent, `null`, `~`, `[]`, and blank optional fields vs. rejected blank required fields (`id: ""`, `id: " pebl-1 "`, `title: "   "`) and blank list entries (`needs: [""]`, `tags: [" "]`).
- **Fence boundaries:** column-0 `---` with trailing spaces closes frontmatter; indented `  ---` inside a block scalar does not; leading blank line or BOM fails.
- **Pathological / unsupported YAML:** cyclic anchors (`&a [*a]`), alias expansion bomb (billion laughs), merge keys (`<<`), explicit tags (`!!str`, `!custom`), and multi-document YAML fail cleanly without panics, hangs, or memory exhaustion.

### 7.2 Static Prettier regression fixtures & real-repo data

- Keep a small, static set (~6–8) of checked-in Prettier 3.10.3 formatted inputs directly in Rust tests (no Node dependency or regeneration script):
  - HEAD JSON under Prettier defaults (trailing commas, collapsed short lists, wrapped long lists below key, single-quoted title containing `"`)
  - `singleQuote: true` (single-quoted JSON keys `'id': 'pebl-1'`)
  - `proseWrap: always` (folded multiline titles in JSON and YAML)
  - `tabWidth: 4` and `endOfLine: crlf`
- For each fixture, assert: `parse_task_file` reads the exact expected `TaskNode`, `pebble check` exits 0, `pebble check --fix` leaves the file untouched, and `pebble update` writes valid block YAML that round-trips cleanly.
- Parse Pebble's own task files (`docs/pebble/active/` as JSON, and historical YAML at commit `ad3b8bd`) cleanly.

### 7.3 Markdown body byte-preservation tests

- Frontmatter-only writes (`update --status`, `update --add-need`, `add --blocks`, `check --fix` backfilling `created_at`) preserve the Markdown body byte-for-byte: CRLF line endings, leading/trailing blank lines, missing trailing newline, trailing spaces, and `---` inside fenced code blocks.
- `show --json` and `list --json` continue emitting the trimmed `body` view; `--body` and `--append-body` continue replacing/appending as documented.

### 7.4 Fail-closed & `check` contract

- Each requirement C1–C11 has passing and failing tests, including empty `tasks-dir` (0 detected, 0 invalid -> passes) and non-`.md` files ignored.
- High-value fail-closed tests across commands (`check`, `list`, `next`, `show`, `update`, `check --fix`) with and without `--json`: invalid YAML, missing fences, non-UTF-8, unreadable file, bad known-field types (`priority: high`, `needs: pebl-1`, `title: null`, blank `id`/`title`, duplicate keys), and breaking every file in a project.
- Duplicate IDs report every copy and do not hide other findings or trigger false dangling reports in dependents.

## 8. Rollout

Tracked by Pebble task `pebl-x0sqtd2ag9`.

1. **Make `check` and file loading fail closed (`pebl-2c61kiejfl`).** Enforce C1–C11, two-stage `check`, `"detected"`/`"parsed"` JSON counts, fail-closed reads across commands, and remove `--warn-only` using today's parser (keeping `uncanonical_file` temporarily until step 2 verifies duplicate-key rejection). This alone closes the CI hole from issue #349, so it ships first.
2. **Switch to unified `serde-saphyr` v2 YAML and remove `uncanonical_file` (`pebl-vd77ua8h6h`).** Remove the `{`-prefix strict JSON branch, upgrade and configure `serde-saphyr` v2, write block YAML with byte-exact Markdown body preservation, remove `uncanonical_file` and the `renovate.json` exclusion, update docs (`docs/schema.md`, `docs/cli-contract.md`, `AGENTS.md`), and mark RFC 005 superseded and RFC 006 `FROZEN`. Trailing commas and Prettier-formatted files then parse cleanly, closing issue #349.

## 9. Migration

Existing JSON and YAML files need no conversion.

Some projects that pass `check` today will start to fail:

| Newly failing | Fix |
|---|---|
| Files Pebble was silently skipping | Repair them; trailing commas need no repair after step 2 |
| Non-task `*.md` notes kept inside `tasks-dir` (including `README.md` / `AGENTS.md`) | Move them out of `tasks-dir` |
| CI that uses `--warn-only` | Remove the flag |
