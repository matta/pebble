---
id: pebl-n4rgzy0laoc
title: Reject tags that aren't lowercase words joined by hyphens
status: done
created_at: 2026-12-19T23:32:32.526144+00:00
modified_at: 2026-12-20T16:52:17.750120+00:00
resolved_at: 2026-12-20T16:52:17.750056+00:00
tags:
  - cli
---

## Problem

Pebble accepts any non-blank text as a tag, so `Agent UX`, `agent_ux` and `agent-ux` are three different tags. The rule is now specified under Tags in `docs/schema.md`, but nothing enforces it.

## Decisions

Made by the user on 2026-12-19. The survey and the reasons are in `pebl-24e4udrr5m`.

- A tag is lowercase ASCII letters and digits, in words joined by single hyphens. Underscores, `/` namespaces and Obsidian's wider rule were rejected.
- `pebble check` reports a bad tag in a file and exits non-zero. Other commands still read the task, so `update --remove-tag` can fix it. Failing in the parser was rejected, because one old tag would stop every command.
- `add --tag` and `update --add-tag` fail with a usage error (exit code 2) that suggests the valid spelling. Converting the tag silently was rejected.

Confirmed on 2026-12-20 after auditing `matta/mydoo` (160 tasks, 13 distinct tags—all single-word `[a-z0-9]+`, so zero impact under either hyphen or underscore rules):

- Stay with kebab-case (`this-form`).
- `pebble check --fix` is report-only for invalid tags (`code: "invalid_tag"`), leaving existing files untouched.
- Unrelated `pebble update` operations on a task that still has an invalid tag succeed and preserve the existing tag until removed.
- `pebble check` remains permissive on existing files with duplicate tags; `add --tag` deduplicates on write.
- Migrate this repository's 28 closed tasks in place so their `modified_at` timestamps and frontmatter format stay untouched.

## Notes for the implementation

- The per-file checks are in `check_node_stage1_diagnostics` in `commands_diagnostics.rs`. `unknown_key` there is the closest example. Put the real tag in the message: text output sanitizes it, and JSON needs it as it is.
- `--tag` and `--add-tag` use the `non_blank` value parser in `cli.rs`. Clap turns a value parser's error into exit code 2.
- `list --tag` and `update --remove-tag` must keep accepting any text, so that bad tags can be found and removed.
- `slugify` in `commands_add.rs` is close to what the suggestion needs, but it keeps `_` and returns `task` when nothing is left. A tag such as `!!!` should get no suggestion.
- `add --tag dup --tag dup` stores `dup` twice. `update --add-tag` already stores a tag once, so make `add` do the same.

## Checklist

- [x] Write the failing tests first
- [x] Reject bad tags in `add --tag` and `update --add-tag`, with a suggestion
- [x] Report bad tags in `pebble check`
- [x] Store a repeated `--tag` once in `add`
- [x] Replace `self_hosted` with `self-hosted` and `review_followup` with `review-followup` in this repository's 28 closed tasks. CI runs `check`, so this has to land with the check.
- [x] Remove the "not enforced yet" line from `docs/schema.md`
