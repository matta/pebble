---
id: pebl-f3gn8jq5o6l
title: Let bidirectional controls through in text output
status: done
created_at: 2026-12-20T23:18:05.907967+00:00
modified_at: 2026-12-20T23:20:14.647689+00:00
resolved_at: 2026-12-20T23:20:14.647655+00:00
tags:
  - cli
---

## Problem

Text output replaces the bidirectional controls (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069) with `�`. Hebrew, Arabic and Persian text mixed with English uses LRM and RLM to come out in the right order, so correct titles and bodies are damaged.

Tested at 0592f7b:

    $ pebble add "$(printf 'שלום\u200f (v2)')"
    $ pebble list
    issue-1hm7kmb4 שלום� (v2) (todo)

## Decisions

- The user decided on 2026-12-20 to let them through, which reverses that part of pebl-z5qhkimoq6e. The analysis is in pebl-743pc69gobh: in a task title nothing is executed, so reordering only changes how the text looks, and it stops at the end of the line.
- Identifiers stay restricted: IDs and tags can't contain these characters, and `check` reports them.

## Result

- Text output and JSON treat only Unicode control characters (C0, DEL, C1) as controlling the terminal. JSON stops escaping bidirectional controls too, since they were escaped only because they were on the same list.
- `docs/cli-contract.md` says so under Text Output.
- The hostile fixtures in `cli_sanitized_output.rs` no longer use U+202E. A new test there checks that `list`, `show` and `list --json` keep U+200F and the isolates.
- Where text is reordered, as in VTE terminals and in browsers showing CI logs, an unclosed override in a title can reorder the rest of its line, such as the `(todo)` after it. That is only appearance, as the decision above accepts. Wrapping each value in isolates would add invisible characters to output that scripts match on.
