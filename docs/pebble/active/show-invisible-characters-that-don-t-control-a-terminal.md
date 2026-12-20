---
id: pebl-743pc69gobh
title: Show invisible characters that don't control a terminal
status: todo
created_at: 2026-12-20T02:55:00.878017+00:00
modified_at: 2026-12-20T19:25:59.527851+00:00
tags:
  - cli
  - passed-over
---

## Problem

Output shows control and bidirectional characters, but not other invisible ones. Agents read tokens and tend to miss these, and tag characters can hide whole sentences from a reviewer.

Tested at 533ef96. These come out raw in `list`, `--json` and the body in `show`: zero-width space (U+200B), joiners (U+200C, U+200D), word joiner (U+2060), BOM (U+FEFF), soft hyphen (U+00AD), no-break space (U+00A0), line separator (U+2028), tag characters (such as U+E0041), variation selectors (U+FE0F, U+E0100) and Hangul filler (U+3164). The tags in `show` are printed with `{:?}`, which escapes them.

## Decisions

- The user deferred this on 2026-12-19. Hardening tags, IDs and generated filenames is enough for now.

## Open questions

Ideas from Claude, not decided:

- Escape them in JSON, which keeps the values. Some are legitimate: emoji such as 👩‍💻 contain a joiner, and so does Persian text.
- In text, show the code, such as `<U+202E>`, instead of `�`, which doesn't say which character it was. This would change a decision in `pebl-z5qhkimoq6e`.
- In a "not found" error, suggest the ID that matches once invisible characters are ignored.
