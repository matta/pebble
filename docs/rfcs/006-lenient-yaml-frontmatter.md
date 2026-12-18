[STATUS: ACCEPTED]
Supersedes: RFC 005, and the JSON frontmatter decision recorded in task `pebl-n3vub0x47x`

# RFC 006: Lenient YAML Frontmatter, Surgical Edits, and a Contract for `check`

## 1. Summary

- Frontmatter is YAML. Pebble reads any valid YAML style, including the JSON that current HEAD writes.
- Pebble edits only the fields it is changing and leaves the rest of the file alone.
- `pebble check` enforces a written contract. Every task file must load completely, formatting is never a finding, and every finding fails the command.
- `yaml-edit` replaces `serde-saphyr` for reading and editing frontmatter.

## 2. Motivation

### 2.1 What went wrong

[Issue #349](https://github.com/matta/pebble/issues/349): a project switched to JSON frontmatter and then ran Prettier. Prettier treats the block between `---` lines as YAML, where trailing commas are valid, and added them. Pebble parses a block starting with `{` as strict JSON, so it could no longer read any task. `pebble check` printed warnings, said the graph was healthy and exited 0. CI passed with every task missing.

There were two separate failures:

1. **Pebble was too strict about formatting.** It rejected, or called "not canonical", files whose meaning had not changed.
2. **`check` was too lax about meaning.** It ignored files it could not read.

This RFC reverses both.

### 2.2 Why formatting was strict

Pebble rewrites the whole frontmatter block on every write, because preserving formatting was impractical when that code was written. `check` then compares each file with what pebble would have written. Any other formatter, and any change in a serializer's output, breaks that comparison. This caused much of the repeated churn between YAML, TOML and JSON.

RFC 001 set out the principle "Permissive Writes, Strict Evaluation". This RFC applies it to frontmatter formatting, while moving parsing and validation to fail closed.

### 2.3 From repo scraper to task database

Pebble was originally imagined as a scraper across the entire repository that looked for task files among ordinary documentation. That history motivated silently skipping files that lacked frontmatter or failed to parse. Now that Pebble has a single configured `tasks-dir`, that directory is a task database, not a mixed documentation tree, so we can hold it to stricter requirements: every `*.md` file inside `tasks-dir` is a task, and broken files fail closed instead of vanishing behind warnings.

## 3. Frontmatter format

### 3.1 Reading

- Frontmatter is one YAML mapping. The opening `---` is the first line and the closing `---` is on its own line. Both start at column 0 and may have trailing spaces.
- JSON goes through the same YAML path. There is no special case for a leading `{`.
- Known string fields use the text as written. `title: no`, `title: 123` and `id: 0123` are strings, not a boolean or numbers.
- A null or blank optional field means the field is absent.
- Duplicate keys are errors.
- YAML anchors (`&a`), aliases (`*a`), merge keys (`<<`), and explicit YAML tags (`!!str`, `!custom`) are not supported in task frontmatter and are rejected on parse.

### 3.2 JSON compatibility

JSON support exists so that files written by earlier versions keep working. Pebble promises to read them. It does **not** promise that a file stays strict JSON after an edit, only that it stays valid YAML with the right values.

### 3.3 Editing

- `update`, `add --blocks` and `check --fix` change only the fields they need to. Comments, key order, quoting, blank lines, list style and line endings on untouched lines are preserved. So are unknown fields, because pebble never touches those lines.
- The Markdown body is preserved byte-for-byte unless `--body` or `--append-body` is used (splicing only the frontmatter slice between fences while keeping the trimmed `TaskNode.body` view for `--json` output).
- Replaced scalar values do not try to mimic the previous quote style: flow/JSON mappings use double-quoted strings, and block YAML uses the new-file scalar formatter (plain when safe, double-quoted otherwise). Untouched fields keep their original quoting.
- Removing the last item of `needs` or `tags` removes the key. Comments inside that list go with it.
- Adding to or removing from a multi-line JSON array may move an item or closing bracket onto a neighbouring line. This is cosmetic and accepted.

**Every edit is verified before it is saved.** Pebble re-parses the edited text with `yaml-edit` + `Validator` and confirms that the edited known fields have their intended values, untouched known fields are unchanged, and the set of unknown top-level key names is intact. If not, it leaves the file alone and reports an error. Byte-level preservation of untouched lines and unknown values is guaranteed by golden-file, `serde-saphyr`, and fuzz tests (section 7).

### 3.4 New files

New tasks are written as block-style YAML in schema order, with two-space list indentation, and quotes only where needed. Prettier must leave this output unchanged under its default options for a realistic corpus of values guided by Pebble's own task repository (avoiding canonicalization bloat for pathological inputs). Other Prettier options, such as single quotes, may reformat it, and pebble still reads the result.

## 4. `check --fix` and `--canonicalize`

| Command | Effect on frontmatter |
|---|---|
| `pebble check` | None |
| `pebble check --fix` | Inserts a missing `created_at`; nothing else changes |
| `pebble check --fix --canonicalize` | Rewrites it as if pebble had just created the file |

`--canonicalize` is the only operation that reformats, and the supported way to convert JSON to block YAML.

- It requires `--fix`, so plain `check` stays read-only.
- It drops comments in the frontmatter. `--help` must say so.
- It fails closed if any file is unparseable or has unknown top-level fields (no per-file skip logic; anchors, aliases, and explicit YAML tags are already rejected on parse).
- It does not touch the Markdown body.
- A second run changes nothing.

Non-canonical formatting is never a finding.

## 5. Handling problems in task files

Pebble fails closed on corrupt frontmatter:

> 1. **`check` scans the entire `tasks-dir` and fails if anything is wrong.** It has no warnings: every finding exits 1.
> 2. **Every other command fails closed on any parse error or bad known-field data in files it consults.** Commands are not required to read the entire `tasks-dir`, and so are not required to report errors in files they have not read (that is `check`'s job); they simply never silently drop or warn-only about broken files they do read.

What remains permissible outside `check` are intentional graph/layout states (dangling `needs`, cycles, directory placement) and ergonomic defaults for absent optional/backfillable fields such as missing `created_at` (which `check --fix` repairs). Unknown top-level fields fail `check` (catching typos like `depends_on`) while remaining non-fatal for other commands so an older pebble stays usable on files written by a newer one.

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

C2 to C4 must ship with or before the removal of the canonical-format comparison. Today that comparison is the only thing that catches a blank `id`, a blank `title` or a duplicated unknown JSON key.

### 5.2 Unknown fields

Pebble does not support custom fields. An unknown field is most likely a mistake, such as `depends_on` instead of `needs`, so `check` fails on it, as it does today. Other commands silently ignore and preserve unknown fields so an older pebble stays usable on files written by a newer one.

To limit compatibility problems:

- Pebble writes a new field only when someone uses the feature behind it.
- Pebble must not add a required field without a `--fix` repair for it.

A list of allowed extra fields in `.pebble/config.toml` was considered. It would prevent no harm, and nobody has asked for it. It can be added later without breaking anything.

### 5.3 Output

- **Success:** `Checked 67 task files. No problems found.`
- **JSON:** adds `"detected": 67` and `"parsed": 67` to `check --json` and `check --fix --json` (with canonicalized task IDs reported in `"fixed_tasks"`), so "parsed 0 of 67 files" can never look like "everything is fine".
- **Findings** name the file, with a line number where one is known. Unreadable files and every copy of a duplicate ID are findings too.
- **`check` runs in two stages:** Stage 1 parses and validates every `*.md` file and checks for duplicate IDs. If any file fails to parse in Stage 1, `check` reports all Stage 1 findings and skips Stage 2 (dangling `needs` and cycles) so unparseable files never produce cascading false `dangling_need` reports. When all files parse cleanly, duplicate IDs must not hide other findings in their copies or trigger false dangling reports in dependents.
- **`--warn-only` is removed.** It exists to let problems through. Anyone who needs that can write `|| true`.

### 5.4 Applying the rules

| Problem | `check` | Other commands (when file is read) |
|---|---|---|
| **Unreadable or invalid YAML:** broken syntax, missing fences, non-UTF-8, duplicate keys, anchors/aliases/merge keys/tags | Fails | Fails closed |
| **Bad known field:** wrong type, shape, range, or blank required field (`id`, `title`, `status`, `priority`, `created_at` when present, `modified_at`, `resolved_at`, `needs`, `tags`) | Fails | Fails closed |
| **Duplicate `id` across multiple files** | Fails (reports every copy) | Fails closed if discovered; single-ID lookups are not required to scan the whole directory to prove uniqueness (first file wins) |
| **Unknown top-level field** (e.g., `depends_on`) | Fails | Silently ignored and preserved |
| **Absent `created_at`, or graph/location anomaly:** missing `created_at`, dangling `needs`, cycle, wrong directory | Fails | Uses the task with defaults (`check --fix` repairs missing `created_at`) |

**Examples**

| Scenario | Result | Why |
|---|---|---|
| `priority: high`, then `list` or `update` | Fails | Bad data in a known field fails closed |
| `needs: pebl-1` (scalar) or `needs: [pebl-1, {id: pebl-2}]`, then `next` | Fails | Bad shape in a known field fails closed |
| Trailing comma in JSON (after step 3) | Succeeds | Valid YAML 1.2 |
| `depends_on: [pebl-1]`, then `list` / `check` | `list` succeeds silently; `check` fails | Unknown fields are silently ignored outside `check` |
| Missing `created_at`, then `list` / `check` / `check --fix` | `list` succeeds; `check` fails; `check --fix` inserts it | Ergonomic default with deterministic repair |
| `list` or `check` in a new project with an empty `tasks-dir` | Empty list / 0 detected, 0 invalid; exits 0 | No invalid task files |
| `tasks-dir` does not exist | Fails with guidance on running `pebble init` | Missing task database |

`check --fix` refuses to mutate unparseable files, repairs missing `created_at`, and fails if any findings remain. `--canonicalize` fails closed if any file is unparseable or has unknown top-level fields.

## 6. Implementation approach

### 6.1 `yaml-edit`

[`yaml-edit`](https://crates.io/crates/yaml-edit) parses YAML into a lossless syntax tree, reads values from it and edits it in memory. Pebble still reads and writes the files.

Its track record is short: first released in August 2025, one main maintainer, and fixes for data-damaging bugs as recently as October 2026. These conditions apply:

- Keep all use of it in one module so it can be replaced. Upgrades need no special handling, because golden-file tests (not using `yaml-edit` as the correctness oracle) and `serde-saphyr` cross-checks catch regressions.
- Always run its validator. The parser alone accepts malformed input such as `title: a: b`.
- Reject YAML anchors, aliases, merge keys, and explicit YAML tags, backed by a parser fuzz test confirming cyclic/pathological inputs never panic, loop, or exhaust memory.
- Run lightweight read-back verification before saving (section 3.3).
- Write new and canonicalized files with a small emitter of our own, because its generated output is not stable under Prettier.

`serde-saphyr` is no longer a runtime dependency. `serde` stays for `--json` output and configuration.

### 6.2 Alternatives considered

Prototypes of three approaches were run against a shared set of samples. Crate data is from crates.io on 2026-12-18.

| | `yaml-edit` (chosen) | `serde-saphyr` + own edits | `saphyr` + own edits |
|---|---|---|---|
| First release | 2025-08 | 2025-09 | 2024-04 |
| Recent downloads | 0.46M | 26.0M | 2.4M |
| Dependent crates | 40 | 880 | 159 |
| Code we own, before tests | ~270 lines | ~580 lines | 500–700 lines |
| Who edits the YAML | The library | Our code | Our code |

- **`serde-saphyr` with our own edits** passed every sample and has by far the widest use. Its adoption covers only reading, though. The risky part, about 290 lines of editing code, would be new and ours alone. This is the fallback if `yaml-edit` proves unreliable.
- **`saphyr` with our own edits** needs as much code with less reliable positions. Its offsets count characters rather than bytes, and some ranges include trailing comments or omit closing brackets.
- **`oneyaml`, `ayaml`**: first released in October and November 2026, so too new.
- **`yamlpath`, `yamlpatch`**: need a C dependency.
- **Keep JSON and tolerate trailing commas:** fixes this one case, but pebble would still fight every other formatter.

## 7. Test plan

Tests are written before the code they cover, as `AGENTS.md` requires. Focus on high-value cases that prevent real regressions rather than exhaustive combinatorial matrices.

### 7.1 Golden files & surgical edit tests

Use **checked-in golden files** (guided by Pebble's own task repository) as an independent correctness oracle—never relying on `yaml-edit` to grade itself—alongside `serde-saphyr` as a dev-only cross-check parser.

**High-value edits:** replace scalar fields, insert a missing field (`created_at`, `modified_at`, `priority`), delete a field (first/middle/last), append to a list, remove items (first/middle/last/only/duplicates), create a list, canonicalize.

**High-value input styles:**

- Block YAML (indented lists, unindented lists, flow lists, comments, blank lines, single quotes, multiline titles)
- Blank, `null` and `[]` optional lists
- CRLF line endings and no trailing newline
- Non-ASCII / Unicode (including `\uD83D\uDE80` surrogate pairs)
- **JSON as current HEAD writes it** (including Pebble's own 67 task files)
- **Block YAML as pebble's new writer produces it**
- **Prettier-formatted outputs** (section 7.2)

**Each case asserts that:**

1. the edited field has the intended value;
2. every other field, known and unknown, is unchanged;
3. every line not involved in the edit is byte-identical (allowing a comma change on an adjacent line in flow/JSON input);
4. the Markdown body is byte-identical;
5. the independent oracle (golden output and/or `serde-saphyr`) agrees.

### 7.2 Prettier round trips

Scope Prettier-default stability to a realistic corpus modeled on Pebble's own repository tasks (standard titles, colons, `#349`, quotes, short and long lists). Checked-in fixtures keep Rust tests independent of Node, regenerated by a small script with a pinned Prettier version.

Focus on representative option sets that actually transform frontmatter:

- Default options on HEAD JSON (the issue #349 case: trailing commas, wrapped long lists, collapsed short lists)
- Default options on Pebble's new block YAML corpus (must remain byte-identical)
- Combined formatting options (`singleQuote`, `trailingComma: none`, `proseWrap: always`, `tabWidth: 4`, `endOfLine: crlf`) on HEAD JSON, new block YAML, and hand-written YAML

### 7.3 Parser fuzz & property tests

- **Parser fuzz test:** feed arbitrary input into the parser—seeded with disabled/pathological YAML constructs (cyclic anchors `&a [*a]`, alias expansion bombs, explicit tags, broken fences, control chars, invalid surrogates)—to confirm disabled features are rejected cleanly and the parser never panics, loops infinitely, or exhausts memory.
- **Bounded property test:** apply random sequences of valid edits strictly to the **supported** YAML/JSON subset (no anchors, aliases, merge keys, or explicit tags; includes comments and unknown fields), asserting untouched lines stay byte-identical and `serde-saphyr` agrees.

### 7.4 Failed verification

Tests force a bad edit and confirm that pebble reports an error and leaves the file unchanged.

### 7.5 Fail-closed & `check` contract

- Each requirement C1–C11 has passing and failing tests, including empty `tasks-dir` (0 detected, 0 invalid -> passes) and non-`.md` files ignored.
- High-value fail-closed tests across commands (`check`, `list`, `next`, `show`, `update`): invalid YAML, missing fences, non-UTF-8, unreadable file, bad known-field types (`priority: high`, `needs: pebl-1`, `title: null`, blank `id`/`title`, duplicate keys), and breaking every file in a project.
- Duplicate IDs report every copy and do not hide other findings or trigger false dangling reports in dependents.

## 8. Rollout

Tracked by Pebble task `pebl-x0sqtd2ag9`.

1. **Make `check` and file loading fail closed.** Enforce C1–C11 and fail-closed loading using today's parser. This alone would have failed CI in issue #349, so it ships first.
2. **Build the `yaml-edit` module** with golden, Prettier, fuzz, and edit tests, without using it yet. Steps 1 and 2 are independent.
3. **Switch every command to the module in one change:** reading, surgical editing with verification, block YAML for new tasks, and removing the canonical-format comparison. Trailing commas then parse cleanly.
4. **Add `--canonicalize`.**

Each step updates `docs/schema.md`, `docs/cli-contract.md` and the help text it affects. RFC 005 is marked as superseded in step 3.

## 9. Migration

Existing JSON and YAML files need no conversion. A prototype of the contract passed all 67 of this repository's task files without changes.

Some projects that pass `check` today will start to fail:

| Newly failing | Fix |
|---|---|
| Files pebble was silently skipping | Repair them; trailing commas need no repair after step 3 |
| Non-task `*.md` notes kept inside `tasks-dir` (including `README.md` / `AGENTS.md`) | Move them out of `tasks-dir` |
| CI that uses `--warn-only` | Remove the flag |
