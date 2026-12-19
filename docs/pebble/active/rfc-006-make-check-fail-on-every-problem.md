---
{
  "id": "pebl-2c61kiejfl",
  "title": "RFC 006: Make check fail on every problem",
  "status": "done",
  "created_at": "2026-12-18T20:18:58.433417+00:00",
  "modified_at": "2026-12-19T00:22:39.207948+00:00",
  "resolved_at": "2026-12-19T00:22:39.207941+00:00",
  "tags": [
    "rfc006"
  ]
}
---

Implements RFC 006 (`docs/rfcs/006-fail-closed-yaml-frontmatter.md`) sections 5.1, 5.3 and 5.4, using today's parser. Ships first to close the CI hole from issue #349.

## Why

In another repo, Prettier added trailing commas to every task file. Pebble skipped them all, and `pebble check` printed warnings and exited 0, so CI passed (issue #349). `TaskGraph::load_from_dir` only warns on stderr about files it skips, so diagnostics never sees them.

## Approach

- `load_from_dir` scans all `*.md` files under `tasks-dir` (any extension case; no exempt filenames; other extensions ignored) and collects every file/parse error alongside loaded tasks. One source of truth, no second directory walk with its own rules.
- `check` runs in two stages: Stage 1 reports every file/parse/schema/duplicate-ID finding and stops before Stage 2 (dangling `needs` and cycles) if any file failed to parse, avoiding cascading false `dangling_need` reports. Pass/fail is based on detected vs. successfully parsed task file counts (`invalid == 0`); an empty `tasks-dir` passes, and a missing `tasks-dir` fails with a clear error explaining the problem and how to run `pebble init`.
- Every other command that reads files via the loader fails closed if any read file has a parse error, bad known-field data, or a discovered duplicate `id` (single-ID lookups are not required to scan the whole directory to prove uniqueness; first file wins). Unknown top-level fields stay silent outside `check`, and ergonomic defaults like absent `created_at` remain loadable.
- `check --fix` refuses to mutate unparseable files.
- Implement requirements C1 to C11 and the fail-closed rules from RFC section 5.
- Note: config-path / unknown-config-key validation is tracked separately in `pebl-fs52cztirv`, and symlink-loop traversal in `pebl-4atdnmbyy7`.

## High-value regression cases

Exit 0 and print nothing today (must fail closed):
- no opening `---`, leading blank line, byte-order mark, `+++` fences, empty file
- stray `README.md` or `AGENTS.md` inside `tasks-dir` (no exempt filenames)
- broken symlink (`is_file()` is false), `.MD`
- missing `tasks-dir` or `--dir` naming a file

Exit 0 with only a warning today (must fail closed):
- trailing commas (until step 2 switches to unified YAML), merge conflict markers, no closing `---`
- missing or null `id`, `title` or `status`; unknown status; bad priority or date; scalar `needs`
- every file in the project failing to parse

Exit 1, but with a raw error that has no filename and no JSON:
- one non-UTF-8 file, an unreadable file or directory

Also wrong today:
- A duplicate ID hides other faults in its copies, and makes its dependents look dangling.
- `next --json` returns `{"tasks":[]}` with exit 0 when every file failed to parse.
- `check --fix` says "No repairs needed" and exits 0 in the same situation.

Non-`.md` file extensions (`.markdown`, `.mdx`, `.txt`, `.gitkeep`) are ignored per RFC C1.

## Traps

- **Keep the canonical-format comparison in this task.** It is the only thing that catches duplicate unknown JSON keys, which `serde_json` silently collapses. Step 2 (`pebl-vd77ua8h6h`) removes it once `serde-saphyr` duplicate-key rejection is verified.
- `parse_task_file` matches fences with `line.trim() == "---"`, so an indented `---` inside a block scalar ends the frontmatter. Require column 0; trailing spaces stay allowed.
- A blank `id` or `title` is only caught by the canonical comparison today. Check for them explicitly.
- An empty `tasks-dir` (0 detected, 0 parsed, 0 invalid) must pass `check` and return an empty list on `list`.

## Checklist

- [x] Loader collects all file/parse errors; C1 to C11 enforced with passing and failing tests
- [x] All commands fail closed on parse errors and bad known-field data in files they read
- [x] High-value regression tests from the list above, with and without `--json`
- [x] Output: `Checked N task files. No problems found.`, plus `"detected"` and `"parsed"` counts in JSON (`help_json.rs` updated too)
- [x] `--warn-only` removed from `cli.rs`, `main.rs`, `commands_diagnostics.rs`, the `models.rs` comment, tests (`cli_check`, `cli_help`, `cli_help_json`, `cli_layout`), and `docs/{schema,cli-contract,graph-semantics}.md`
- [x] One test breaks every file in a project and confirms `check` fails (e.g. the 42 TOML task files at commit `015b3c9`)
