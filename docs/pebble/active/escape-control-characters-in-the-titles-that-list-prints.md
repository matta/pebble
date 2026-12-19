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

## Open questions

All for the user. The research below feeds the first two.

- Which approach should text output use? None of the options is decided.
- Should Clippy's `print_stdout` and `print_stderr` lints enforce it? Changing the Clippy configuration needs the user's approval.
- Which characters are escaped, and how are they shown? See "What to escape".
- Should `show --path-only` escape? The contract says that it prints a raw path, and scripts pass that path to other commands, so an escaped one would not open. Suggestion: leave it raw.
- Should `main.rs` stop printing errors through `color-eyre`'s report? See "Errors".

## Research

By Claude on 2026-12-19, at 42b755e. Open: these are findings and options, not decisions.

### Why the current code invites mistakes

- There are 27 `print!`, `println!` and `eprintln!` calls in `crates/pebble/src`, two of which print JSON. Each text one has to remember to escape, and nothing fails when one forgets.
- Errors are the larger source. Messages are built with `format!` and `eyre!` throughout the code, from IDs, paths and command-line values, and printed much later in `main.rs`.
- Escaping while building a message is the wrong layer, because the same message can go to JSON. `check` escapes unknown keys that way, so `check --json` reports the key `k<ESC>[31m` as the literal text `k\u{1b}[31m`. In the same output, the ID in a dangling `needs` comes through correctly:

      "message":"Dangling reference in 'needs': 'n\u001b[32m' not found"
      "message":"Unknown frontmatter key: 'k\\u{1b}[31m'"

- Pebble's own text has no control characters except newlines. The colors come only from `color-eyre` and clap. So any other control character in a finished line came from data, and it can be escaped without knowing which part of the line was data.

### Options

1. **One output module.** All text goes through a few functions, such as `line(...)`, which escapes everything including newlines, and `block(body)`, which keeps newlines and tabs. One `line` call prints exactly one line.
    - For: small, no dependency, and it covers strings built with `format!` elsewhere, including errors if `main.rs` uses it.
    - Against: a stray `println!` bypasses it, unless the Clippy lints forbid that. Colors added later would need a way to be marked.
2. **A template library**, with an escaper that runs on every `{{ value }}`. Candidates are `minijinja` 3.1.0 and `askama` 0.16.1, with about 21 million recent downloads each, and `tera` 2.4.0, with 9 million.
    - For: values are escaped by default, and the layout is in one place.
    - Against: errors don't go through templates. It adds a dependency and templates for about 15 simple lines. These libraries solve keeping the template's markup while escaping the data, and Pebble has no markup.
    - Not checked: that `minijinja` and `askama` accept a custom escaper. This is believed to be true but wasn't tested or looked up.
3. **Types that can't be printed raw.** Wrap `id`, `title`, `needs` and `tags` in a type without `Display`, so that `{title}` doesn't compile and the caller has to pick an escaped form.
    - For: the compiler enforces it, in errors too.
    - Against: it touches most of the code and the structs in `docs/schema.md`. Paths stay easy to print raw through `.display()`.
    - A variant whose `Display` escapes would change less code, but `to_string()` would then return an escaped ID, which could end up in a lookup or a file.
4. **Filter the stream.** `anstream` 1.0.1, already in `Cargo.lock` through clap, can strip ANSI sequences from everything written.
    - For: nothing to remember at each call.
    - Against: it removes sequences instead of showing them, and a newline in a title still forges a line.

`os_display` 0.1.4 also came up. It quotes file names and arguments for display, so it fits paths better than titles.

Claude recommended option 1. The user asked for the options to be recorded as open research instead.

### What to escape

- `escape_debug()` also escapes quotes, which would make ordinary titles such as `Don't leave duplicates` ugly. Escaping only control characters avoids that.
- In a title, ID, tag or file name, newlines and tabs need escaping too. A body keeps them.
- Unicode's bidirectional controls can reorder the text on a line, and `char::is_control` doesn't match them.

### Errors

`main.rs` prints most errors with `{:?}`, which is `color-eyre`'s report. It adds a `Location:` with a Pebble source line, and color codes even when piped. Printing the error chain ourselves would remove both and give one place to escape. Two things to handle:

- `scan_for_check` in `commands_diagnostics.rs` attaches notes about unknown config keys with `.note()`. Only the report shows them.
- Some messages have several lines on purpose, such as TOML parse errors that quote the file, so each can't simply be one escaped line.

### Related: `init` writes invalid TOML

The same habit of pasting values into text, on the input side. Not filed as a task of its own. `run_init` in `commands_write.rs` builds `config.toml` with `format!`, so `pebble init --issue-prefix 'a"b'` exits 0 and writes:

    issue-prefix = "a"b"

`pebble list` then fails with a TOML parse error. Escaping output doesn't fix this. Writing the file with a TOML serializer would.

## Checklist

- [x] Research the options
- [ ] Get the user's decisions on the open questions
- [ ] Write the failing tests first, covering each row of the table
- [ ] Find the remaining places that print task data or command-line values as text, including errors
- [ ] Escape all of them, using the chosen approach
- [ ] Make `check --json` report unknown keys without double escaping
- [ ] Specify the escaping in `docs/cli-contract.md`
