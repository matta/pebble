---
{
  "id": "pebl-2c61kiejfl",
  "title": "RFC 006: Make check fail on every problem",
  "status": "todo",
  "created_at": "2026-12-18T20:18:58.433417+00:00",
  "tags": [
    "rfc006"
  ]
}
---

Implements RFC 006 (`docs/rfcs/006-lenient-yaml-frontmatter.md`) sections 5.1, 5.3 and 5.4, using today's parser. Independent of `yaml-edit`.

## Why

In another repo, Prettier added trailing commas to every task file. Pebble skipped them all, and `pebble check` printed warnings and exited 0, so CI passed (issue #349). `TaskGraph::load_from_dir` only warns on stderr about files it skips, so diagnostics never sees them.

## Approach

- `load_from_dir` returns the problems it met alongside the tasks. `check` turns them into findings, other commands turn them into one warning line plus `skipped` in JSON. One source of truth, no second directory walk with its own rules.
- Implement requirements C1 to C11 and the two rules from RFC section 5.

## Known ways past `check` at ae5932c (each needs a regression test)

Exit 0 and print nothing:
- no opening `---`, leading blank line, byte-order mark, `+++` fences, empty file
- stray `README.md`, and a real task inside `AGENTS.md`
- broken symlink (`is_file()` is false), `.MD`
- missing or empty tasks directory, wrong `--dir`, `--config` naming a missing file, misspelled `tasks-dir` key in the config

Exit 0 with only a warning:
- trailing commas, merge conflict markers, no closing `---`
- missing or null `id`, `title` or `status`; unknown status; bad priority or date; scalar `needs`
- every file in the project failing to parse

Exit 1, but with a raw error that has no filename and no JSON, and which also stops every other command:
- one non-UTF-8 file, an unreadable file or directory, `--dir` naming a file

Also wrong today:
- A duplicate ID hides other faults in its copies, and makes its dependents look dangling.
- `next --json` returns `{"tasks":[]}` with exit 0 when every file was skipped, which reads as "no work left".
- `check --fix` says "No repairs needed" and exits 0 in the same situation.

`.markdown` and `.mdx` files stay out of scope: RFC C1 covers `*.md` only.

## Traps

- **Keep the canonical-format comparison in this task.** It is the only thing that catches duplicate unknown JSON keys, which `serde_json` silently collapses. The switch-over task removes it.
- `parse_task_file` matches fences with `line.trim() == "---"`, so an indented `---` inside a block scalar ends the frontmatter. Require column 0; trailing spaces stay allowed.
- A blank `id` or `title` is only caught by the canonical comparison today. Check for them explicitly.
- A bad optional field still makes the whole task unreadable until the switch-over task. `check` fails either way, so do not build partial loading here.
- C11 breaks existing tests that run `check` on an empty project. Give them a task.
- Exempt names match exactly by case: `pebble add "README"` creates `readme.md`, which is a task.

## Checklist

- [ ] Loader reports problems; C1 to C11 enforced, one passing and one failing test each
- [ ] Regression tests for the list above, with and without `--json`
- [ ] Other commands follow the second rule, and one bad file never stops them
- [ ] Output: `Checked N task files. No problems found.`, `checked`, `ignored`, `skipped`
- [ ] `--warn-only` removed from `cli.rs`, `main.rs`, `commands_diagnostics.rs`, the `models.rs` comment, tests (`cli_check`, `cli_help`, `cli_help_json`, `cli_layout`), and `docs/{schema,cli-contract,graph-semantics}.md`
- [ ] One test breaks every file in a project and confirms `check` fails. The 42 TOML task files at commit `015b3c9` are a real example.
