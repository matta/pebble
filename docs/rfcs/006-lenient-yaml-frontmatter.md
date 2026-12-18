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

RFC 001 set out the principle "Permissive Writes, Strict Evaluation". This RFC applies it to frontmatter.

## 3. Frontmatter format

### 3.1 Reading

- Frontmatter is one YAML mapping. The opening `---` is the first line and the closing `---` is on its own line. Both start at column 0 and may have trailing spaces.
- JSON goes through the same YAML path. There is no special case for a leading `{`.
- Known string fields use the text as written. `title: no`, `title: 123` and `id: 0123` are strings, not a boolean or numbers.
- A null or blank optional field means the field is absent.
- Duplicate keys are errors.

### 3.2 JSON compatibility

JSON support exists so that files written by earlier versions keep working. Pebble promises to read them. It does **not** promise that a file stays strict JSON after an edit, only that it stays valid YAML with the right values.

### 3.3 Editing

- `update`, `add --blocks` and `check --fix` change only the fields they need to. Comments, key order, quoting, blank lines, list style and line endings are otherwise preserved. So are unknown fields, because pebble never touches those lines.
- The Markdown body is preserved exactly unless `--body` or `--append-body` is used.
- A replaced value keeps its old quoting style where the new value allows it.
- Removing the last item of `needs` or `tags` removes the key. Comments inside that list go with it.
- Adding to a multi-line JSON array may put the new item on the previous item's line. This is cosmetic and accepted.

**Every edit is verified before it is saved.** Pebble parses the edited text and confirms that the intended fields have their new values and that every other field, known or unknown, is unchanged. If not, it leaves the file alone and reports an error. A command that edits several files verifies all of them before writing any.

### 3.4 New files

New tasks are written as block-style YAML in schema order, with two-space list indentation, and quotes only where needed. Prettier must leave this output unchanged under its default options. Other options, such as single quotes, may reformat it, and pebble still reads the result.

## 4. `check --fix` and `--canonicalize`

| Command | Effect on frontmatter |
|---|---|
| `pebble check` | None |
| `pebble check --fix` | Inserts a missing `created_at`; nothing else changes |
| `pebble check --fix --canonicalize` | Rewrites it as if pebble had just created the file |

`--canonicalize` is the only operation that reformats, and the supported way to convert JSON to block YAML.

- It requires `--fix`, so plain `check` stays read-only.
- It drops comments in the frontmatter and expands YAML aliases. `--help` must say so.
- It skips a file it cannot rewrite faithfully, and reports why. That covers files with unknown fields or explicit YAML tags.
- It does not touch the Markdown body.
- A second run changes nothing.

Non-canonical formatting is never a finding.

## 5. Handling problems in task files

Two rules decide what every command does:

> 1. **`check` fails if anything is wrong.**
> 2. **Every other command uses what it can read, warns about what it can't, and fails only if it can't do what was asked.**

So if `pebble check` exits 0, every task file was loaded and pebble understood every field in it. `check` has no warnings: every finding exits 1.

### 5.1 The contract

These are the requirements behind the first rule. Each exists to prevent a specific harm. A requirement without one does not belong here.

| # | Requirement | Harm prevented |
|---|---|---|
| C1 | Every `*.md` file under `tasks-dir` is a task, at any depth and in any letter case of the extension. Dot-names, `README.md`, `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`, matched exactly, are ignored and listed in the output. | A damaged fence makes a task vanish |
| C2 | Each file is readable UTF-8 and has frontmatter as defined in section 3.1. | Lost tasks and lost values |
| C3 | `id` is present, not blank, has no surrounding whitespace, and is unique. | The task can't be addressed |
| C4 | `title` is present and not blank. | The task can't be identified |
| C5 | `status` is present and is one of the four known values. | Readiness can't be decided |
| C6 | `created_at` is present and is RFC 3339. | Wrong ordering |
| C7 | Other known fields are absent, null, blank or valid: `priority` is 0 to 99, `modified_at` and `resolved_at` are RFC 3339, `needs` and `tags` are lists of non-blank strings. | Lost edges or ordering |
| C8 | There are no other top-level fields (section 5.2). | A misspelled `needs` makes a blocked task look ready |
| C9 | Every `needs` target exists, and there are no cycles. | Tasks blocked forever |
| C10 | Tasks live under `active/` or `archive/`, and unfinished tasks are not in `archive/`. | People searching `active/` miss work |
| C11 | `tasks-dir` exists and contains at least one task. | A wrong path looks healthy |

C11 means a new project fails until its first task exists. Git does not track empty directories, so in CI an empty directory and a wrong path look the same.

C2 to C4 must ship with or before the removal of the canonical-format comparison. Today that comparison is the only thing that catches a blank `id`, a blank `title` or a duplicated unknown JSON key.

### 5.2 Unknown fields

Pebble does not support custom fields. An unknown field is most likely a mistake, such as `depends_on` instead of `needs`, so `check` fails on it, as it does today. Under the second rule, other commands ignore the field and warn. That also keeps an older pebble usable on files written by a newer one.

To limit compatibility problems:

- Pebble writes a new field only when someone uses the feature behind it.
- Pebble must not add a required field without a `--fix` repair for it.

A list of allowed extra fields in `.pebble/config.toml` was considered. It would prevent no harm, and nobody has asked for it. It can be added later without breaking anything.

### 5.3 Output

- **Success:** `Checked 67 task files. No problems found.`, followed by any ignored files.
- **JSON:** adds `"checked": 67` and `"ignored": [...]`, so "checked nothing" can't look like "everything is fine".
- **Findings** name the file, with a line number where one is known. Unreadable files and every copy of a duplicate ID are findings too.
- A faulty or duplicated file must not hide other findings or cause false "dangling" reports in its dependents.
- **`--warn-only` is removed.** It exists to let problems through. Anyone who needs that can write `|| true`.

### 5.4 Applying the rules

| Problem | `check` | Other commands |
|---|---|---|
| **Bad field:** unknown, or an invalid value in any field except `id`, `title` and `status` | Fails | Use the task without that field, and warn |
| **Unreadable task:** broken YAML, or `id`, `title` or `status` missing, invalid or duplicated | Fails | Leave the task out, and warn |
| **Bad graph or location:** dangling `needs`, cycle, wrong directory, missing `created_at` | Fails | Use the task as normal |

A warning is one summary line on stderr, with or without `--json`. `list`, `next` and `search` also list unreadable files as `skipped` in their JSON. An entry in `needs` that pebble can't read counts as a task that doesn't exist, so it blocks readiness like any other dangling reference.

**Examples**

| Scenario | Result | Why |
|---|---|---|
| `priority: high`, then `list` | Task listed with no priority; warns | Uses what it can read |
| `depends_on: [pebl-1]`, then `next` | May offer the task; warns | Uses what it can read |
| `needs: [pebl-1, {id: pebl-2}]`, then `next` | Never offers the task; warns | A need it can't read is not met |
| `priority: high`, then `update --status done` | Status changes, `priority: high` stays; warns | Uses what it can read |
| `priority: high`, then `update --priority 3` | Field repaired | It can do what was asked |
| `show` or `update` on an unreadable task | Fails and mentions skipped files | It can't do what was asked |
| `update --add-need` when `needs` is malformed | Fails; file unchanged | It can't do what was asked |
| `next` when every file is unreadable | Fails | It can't do what was asked |
| `list` in a new project with no tasks | Empty list, exits 0 | Nothing is wrong |
| `--config` names a missing file | Usage error | It can't do what was asked |

`check --fix` makes its repairs and then fails if anything is still wrong. `--canonicalize` rewrites only files with no bad fields and no unreadable parts.

## 6. Implementation approach

### 6.1 `yaml-edit`

[`yaml-edit`](https://crates.io/crates/yaml-edit) parses YAML into a lossless syntax tree, reads values from it and edits it in memory. Pebble still reads and writes the files.

Its track record is short: first released in August 2025, one main maintainer, and fixes for data-damaging bugs as recently as October 2026. These conditions apply:

- Keep all use of it in one module so it can be replaced. Upgrades need no special handling, because the test suite (section 7) catches regressions.
- Always run its validator. The parser alone accepts malformed input such as `title: a: b`.
- Always verify edits before saving (section 3.3).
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

Tests are written before the code they cover, as `AGENTS.md` requires.

### 7.1 Edit matrix

Every edit runs against every input style where it applies.

**Edits:** replace each scalar field; insert a missing field; delete a field, including the first, a middle and the last one; append to a list; remove the first, a middle, the last and the only item; create a list; canonicalize.

**Input styles:**

- Block YAML with indented lists, unindented lists and flow lists
- Comments on their own line, after values and between list items; blank lines; single quotes
- Blank, `null` and `[]` lists
- CRLF line endings, and no newline at the end of the file
- Non-ASCII text before the edited field
- **JSON exactly as current HEAD writes it**
- **Block YAML as pebble's new writer produces it**
- **Each starting format in section 7.2 after Prettier**, under every option set listed there, with lists both short enough to collapse and long enough to wrap
- Compact single-line JSON, and tab-indented JSON

**Each case asserts that:**

1. the edited field has the intended value;
2. every other field, known and unknown, is unchanged;
3. every line not involved in the edit is byte-identical;
4. the Markdown body is byte-identical;
5. an independent parser agrees. `serde-saphyr` serves as a dev-only dependency for this.

Assertion 3 allows for a comma added or removed on a neighbouring line in JSON-style input.

### 7.2 Prettier round trips

Every starting format is combined with every Prettier option set below.

**Starting formats:**

1. JSON exactly as current HEAD writes it (the issue #349 case)
2. Block YAML as pebble's new writer produces it
3. Hand-written YAML, with comments, flow lists, unindented lists and mixed quotes

**Steps:**

1. Prettier formats the file.
2. Pebble reads the same values as before, and `check` passes.
3. Every kind of edit passes the assertions in section 7.1. `list`, `show`, `next`, `check --fix` and `--canonicalize` work.
4. Prettier formats pebble's edited output with the same options, and pebble still reads the same values.

Prettier's inputs and outputs are checked in as fixtures, so the Rust tests need no Node. The option sets are the ones that change frontmatter:

- default options
- `singleQuote`
- `trailingComma: none`
- `proseWrap: always`, which folds long titles over several lines
- `tabWidth: 4`
- a wide `printWidth`
- `endOfLine: crlf`
- `singleQuote`, `trailingComma: none`, `proseWrap: always` and `tabWidth: 4` together

A small script regenerates the fixtures with a pinned Prettier version and fails if:

- Prettier with default options would change a newly created or canonicalized file; or
- the checked-in fixtures are out of date.

### 7.3 Random edits

A property test applies random sequences of edits to random valid frontmatter in both YAML and JSON styles, with the same five assertions. The prototype's 500,000 random edits did not check untouched lines, so this closes that gap.

### 7.4 Failed verification

Tests force a bad edit and confirm that pebble reports an error and leaves every file involved unchanged.

### 7.5 `check` contract

- Every row of the problem table in section 5.4 is tested against every command, with and without `--json`. Each test asserts the exit code, whether a warning was printed, whether the task appears in the output, and whether the file changed.
- Each example in section 5.4 is a test.
- Each requirement in section 5.1 has at least one passing and one failing test.
- Every known way past `check` today has a regression test. These include unreadable and non-UTF-8 files, broken symlinks, missing fences, a byte-order mark, merge conflict markers, `.MD` files, and missing or empty directories.
- One test breaks **every** file in a project and confirms that `check` fails.

## 8. Rollout

Tracked by Pebble task `pebl-x0sqtd2ag9`.

1. **Make `check` honest.** Add the contract using today's parser. This alone would have failed CI in issue #349, so it ships first.
2. **Build the `yaml-edit` module** with its full test suite, without using it yet. Steps 1 and 2 are independent.
3. **Switch every command to the module in one change:** reading, editing with verification, and block YAML for new tasks. Trailing commas then parse, one bad optional field no longer costs the whole task, and the canonical-format comparison is removed.
4. **Add `--canonicalize`.**

Reading must not switch before editing. Until editing is surgical, `update` rebuilds the whole file from what was read, so it would erase any value that lenient reading had treated as absent.

Each step updates `docs/schema.md`, `docs/cli-contract.md` and the help text it affects. RFC 005 is marked as superseded in step 3.

## 9. Migration

Existing JSON and YAML files need no conversion. A prototype of the contract passed all 67 of this repository's task files without changes.

Some projects that pass `check` today will start to fail:

| Newly failing | Fix |
|---|---|
| Files pebble was silently skipping | Repair them; trailing commas need no repair after step 3 |
| Notes kept among tasks | Move them out, or use an exempt filename |
| No tasks yet | Add one |
| CI that uses `--warn-only` | Remove the flag |
