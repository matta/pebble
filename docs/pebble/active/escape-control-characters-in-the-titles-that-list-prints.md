---
id: pebl-z5qhkimoq6e
title: Escape control characters in task data that text output prints
status: todo
created_at: 2026-12-19T22:54:27.383491+00:00
modified_at: 2026-12-19T23:33:19.648876+00:00
tags:
  - bug
---

## Problem

Pebble reads tasks with odd or invalid values, then prints them to the terminal as they are. A task file from an untrusted repository can recolor, hide or forge output.

Tested at 80ef004 with escape sequences in every field, piped through `cat -v`:

| Output | Printed raw |
|---|---|
| `list`, `next`, `search` | ID, title |
| `show` | ID, title, body |
| `check` | IDs in "Dangling reference in 'needs'", file names |
| `update`, `archive` | ID, in "Updated task" and "Archived" |
| Errors from loading the tasks | File names |
| `show` with an unknown ID | The ID from the command line |

A newline in a title also splits the line, so a title can forge a second task in `list`:

    Y t^[[31mred
    line2 (Todo)

Already escaped: the tags and the blocking lists in `show`, which are printed with `{:?}`, and unknown keys in `check`, which use `escape_debug()`.

The table is what was tested, not a full audit. `check --fix` and the other error messages that include a task ID, such as those in `validate_task_references`, were not.

## Decisions

Made by the user on 2026-12-19:

- Because Pebble accepts and works on invalid tasks, it must escape their values when it prints them in any form other than JSON. JSON already escapes control characters.

## Suggested approach

Not decided by the user:

- Escape only control characters, in one shared helper that all text output uses. `escape_debug()` also escapes quotes, which would make ordinary titles such as `Don't leave duplicates` ugly.
- In a title, ID, tag or file name, escape newlines and tabs too. In a body, keep them.
- Check Unicode's bidirectional controls as well. They can reorder the text on a line, and `char::is_control` doesn't match them.

## Open questions

- Should `show --path-only` escape? The contract says that it prints a raw path, and scripts pass that path to other commands, so an escaped one would not open. Suggestion: leave it raw.

## Checklist

- [ ] Write the failing tests first, covering each row of the table
- [ ] Find the remaining places that print task data or command-line values as text, including errors
- [ ] Add the helper and use it in all of them
- [ ] Specify the escaping in `docs/cli-contract.md`
