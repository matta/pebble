---
id: pebl-z5qhkimoq6e
title: Escape control characters in the titles that list prints
status: todo
created_at: 2026-12-19T22:54:27.383491+00:00
tags:
  - bug
---

## Problem

`pebble list` prints a task title as it is, so a title with a terminal escape sequence reaches the terminal. A title from an untrusted repository could recolor or hide output. Seen on the `validate-config` branch, based on 80282c5, with this task:

    ---
    id: X
    title: "t\e[31mred"
    status: todo
    created_at: 2026-01-01T00:00:00Z
    ---

`pebble list | cat -v` prints:

    X t^[[31mred (Todo)

Only `list` was tested. Other text output that prints titles, tags or IDs, such as `show`, `next` and `search`, probably does the same.

`pebble check` had the same problem with unknown config and frontmatter keys. That branch fixes it with `escape_debug()` in `commands_diagnostics.rs`.

## Open questions

- Which text output should escape, and what? `escape_debug()` also escapes quotes, which would make ordinary titles such as `Don't leave duplicates` ugly. Escaping only control characters avoids that.
