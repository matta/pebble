---
{
  "id": "pebl-x0sqtd2ag9",
  "title": "Implement RFC 006: fail-closed YAML frontmatter",
  "status": "todo",
  "created_at": "2026-12-18T20:18:59.656617+00:00",
  "modified_at": "2026-12-18T23:57:25.574574+00:00",
  "needs": [
    "pebl-2c61kiejfl",
    "pebl-vd77ua8h6h"
  ],
  "tags": [
    "rfc006"
  ]
}
---

Tracks the implementation of RFC 006 (`docs/rfcs/006-fail-closed-yaml-frontmatter.md`), which fixes issue #349.

## Child Tasks

- `pebl-2c61kiejfl`: make `check` and file loading fail closed (`C1`–`C11`, remove `--warn-only`). Ship first, because it closes the CI hole from issue #349.
- `pebl-vd77ua8h6h`: switch to unified `serde-saphyr` v2 YAML read/write, preserve Markdown bodies byte-for-byte, and remove `uncanonical_file`. Needs `pebl-2c61kiejfl`.

Each is meant to be one PR, and updates the docs and help text it affects.

## The design in two rules

1. `check` scans the entire `tasks-dir` and fails if anything is wrong.
2. Every other command fails closed on parse errors or bad known-field data in any file it reads (never silently skipping or warn-only dropping). Commands are not required to read files they don't consult, and ergonomic defaults like absent `created_at` remain supported.

If a situation seems to need a third rule, raise it with the owner before adding one.

## Repo limits that shape the code

- Tests come first. `just check` and `just test` must pass.
- `cargo xtask check` limits each Rust file to 2,500 tokens, so plan to split modules.
- `unwrap` and `expect` are denied, and new clippy suppressions need the owner's approval.
- `just check` runs `cargo pebble check` on this repo's own tasks, so each step must keep them passing.
