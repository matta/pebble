---
id: pebl-f3gn8jq5o6l
title: Let bidirectional controls through in text output
status: todo
created_at: 2026-12-20T23:18:05.907967+00:00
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

